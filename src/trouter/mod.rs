// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Trouter v4 WebSocket push notification client
//!
//! Connects to Microsoft Teams' Trouter service to receive real-time
//! push notifications (messages, presence, calls, etc.).

pub mod registrar;
pub mod session;
pub mod v4c;
pub mod websocket;

use anyhow::{Context, Result};
use std::time::{Duration, Instant};
use tokio::time;

use crate::auth::tokens::TokenStore;
use crate::calling;
use crate::config::Config;

/// How a Trouter session behaves for its host.
#[derive(Debug, Clone, Copy)]
pub struct ListenOptions {
    /// Print frames and status to stdout (the CLI's `trouter` command).
    pub console: bool,
    /// Answer incoming calls automatically (the CLI's echo-test mode).
    /// Embedders that show an incoming-call UI leave this off.
    pub auto_answer: bool,
    /// Register a Better Together endpoint (Teams desktop does; the CLI
    /// has no use for paired phones).
    pub better_together: bool,
}

impl ListenOptions {
    /// The CLI: print everything; calls ring unanswered unless
    /// `teams-cli trouter --auto-answer` asks (it answers with the
    /// microphone).
    pub const CLI: Self = Self {
        console: true,
        auto_answer: false,
        better_together: false,
    };
    /// A library host: quiet, events only via [`crate::event_hub`].
    pub const EMBEDDED: Self = Self {
        console: false,
        auto_answer: false,
        better_together: true,
    };
}

/// The live Trouter endpoint: (`surl`, `epid`). Call signalling needs it to
/// build callback URLs that reach this socket.
static CURRENT_ENDPOINT: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

/// Woken each time an endpoint is published (in tests, also when a
/// thread's [`test_endpoint`] is set), for [`wait_for_endpoint`].
static ENDPOINT_PUBLISHED: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// How long call signalling waits for the push channel when it isn't
/// connected yet (OST has just started, or the socket is reconnecting)
/// before the call fails (TASK-0803). Teams never fails a call for this:
/// each of its call requests first waits for the Trouter URL
/// (calling-pluginless's `[waitForTrouter]` step,
/// `ensureMessageChannelReady` → `getTrouterUrlAsync`, a promise settled
/// only when Trouter connects or stops), with no limit of its own; its
/// connection attempts give up after 20 s (`trouterConnectTimeoutInMs`),
/// as ours do ([`websocket::CONNECT_TIMEOUT`]). OST bounds the wait so a
/// push channel that can't connect ends the call with a reason: long
/// enough for one attempt that hangs to its timeout and the retry after
/// it.
pub const ENDPOINT_WAIT: Duration = Duration::from_secs(30);
const _: () = assert!(ENDPOINT_WAIT.as_secs() > websocket::CONNECT_TIMEOUT.as_secs());

/// Each call endpoint published, newest last (TASK-0914): a call joined
/// before a new session registered still names the old one's address, so
/// its conversation's callbacks are registered again with the new one.
fn endpoint_changes_tx() -> &'static tokio::sync::watch::Sender<Option<(String, String)>> {
    static TX: std::sync::OnceLock<tokio::sync::watch::Sender<Option<(String, String)>>> =
        std::sync::OnceLock::new();
    TX.get_or_init(|| tokio::sync::watch::Sender::new(None))
}

/// The call endpoints published from now on: (`surl`, `epid`) of each
/// session once it is registered (a withdrawn one isn't sent).
pub fn endpoint_changes() -> tokio::sync::watch::Receiver<Option<(String, String)>> {
    endpoint_changes_tx().subscribe()
}

/// Tests: as if a session registered with `endpoint` ([`endpoint_changes`]).
#[cfg(any(test, feature = "test-support"))]
#[cfg_attr(ost_coverage, coverage(off))]
#[doc(hidden)]
pub fn announce_endpoint_for_test(endpoint: (String, String)) {
    endpoint_changes_tx().send_replace(Some(endpoint));
}

/// The connected Trouter endpoint, if any: (`surl`, `epid`).
pub fn current_endpoint() -> Option<(String, String)> {
    #[cfg(any(test, feature = "test-support"))]
    if let Some(e) = test_endpoint::get() {
        return e;
    }
    CURRENT_ENDPOINT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// The connected Trouter endpoint, as soon as there is one: waits up to
/// `timeout` for the push channel to connect when it hasn't yet, then
/// fails with "Push channel didn't connect in time".
pub async fn wait_for_endpoint(timeout: Duration) -> Result<(String, String)> {
    let deadline = time::Instant::now() + timeout;
    let mut waiting_since: Option<Instant> = None;
    loop {
        // Listening before looking, so an endpoint published in between
        // still wakes the wait (`notify_waiters` wakes every `Notified`
        // made before it, polled yet or not).
        let published = ENDPOINT_PUBLISHED.notified();
        if let Some(endpoint) = current_endpoint() {
            if let Some(since) = waiting_since {
                tracing::info!(
                    waited = ?since.elapsed(),
                    "push channel connected; the call goes on"
                );
            }
            return Ok(endpoint);
        }
        if waiting_since.is_none() {
            tracing::info!("waiting for the push channel to connect");
            waiting_since = Some(Instant::now());
        }
        if time::timeout_at(deadline, published).await.is_err() {
            tracing::warn!(
                timeout_s = timeout.as_secs(),
                "the push channel didn't connect in time"
            );
            return current_endpoint().context("Push channel didn't connect in time");
        }
    }
}

/// [`wait_for_endpoint`] for call signalling (placing, joining, answering,
/// watching a call): up to [`ENDPOINT_WAIT`].
pub async fn endpoint_for_call() -> Result<(String, String)> {
    #[cfg(any(test, feature = "test-support"))]
    if let Some(wait) = test_endpoint::wait() {
        return wait_for_endpoint(wait).await;
    }
    wait_for_endpoint(ENDPOINT_WAIT).await
}

/// Tests: a Trouter endpoint for this thread only, in place of a connected
/// socket's (call signalling builds its callback URLs from it).
#[cfg(any(test, feature = "test-support"))]
#[cfg_attr(ost_coverage, coverage(off))]
#[doc(hidden)]
pub mod test_endpoint {
    use std::cell::{Cell, RefCell};
    use std::time::Duration;

    thread_local! {
        /// `None`: the real endpoint (a connected socket's, process-wide);
        /// `Some(e)`: `e` for this thread, `Some(None)` meaning none at all.
        static ENDPOINT: RefCell<Option<Option<(String, String)>>> = const { RefCell::new(None) };
        static WAIT: Cell<Option<Duration>> = const { Cell::new(None) };
    }

    /// Sets this thread's endpoint; `None` is none at all, whatever another
    /// test (on another thread) published as the real one meanwhile. A call
    /// waiting for one on this thread (a task of the test's runtime) goes
    /// on.
    pub fn set(endpoint: Option<(String, String)>) {
        ENDPOINT.with(|e| *e.borrow_mut() = Some(endpoint));
        super::ENDPOINT_PUBLISHED.notify_waiters();
    }

    /// Back to the real endpoint on this thread (what a test sees before
    /// any [`set`]).
    pub fn use_real() {
        ENDPOINT.with(|e| *e.borrow_mut() = None);
    }

    /// This thread's endpoint, if a test set one (`Some(None)`: none).
    pub(super) fn get() -> Option<Option<(String, String)>> {
        ENDPOINT.with(|e| e.borrow().clone())
    }

    /// How long call signalling on this thread waits for an endpoint
    /// ([`super::endpoint_for_call`]) in place of [`super::ENDPOINT_WAIT`]
    /// (`None`: that), so a test of a call with no push channel needn't
    /// wait it out.
    pub fn set_wait(wait: Option<Duration>) {
        WAIT.with(|w| w.set(wait));
    }

    pub(super) fn wait() -> Option<Duration> {
        WAIT.with(Cell::get)
    }
}

/// How long a socket may bring in nothing (no frame, no ping) before it is
/// taken for half-open and reconnected. We heartbeat (`2::`) every 30 s and
/// the server answers each with `8::` (seen live 2026-12-03), so this is
/// three missed rounds.
const READ_IDLE: Duration = Duration::from_secs(90);

/// How long a session runs before it is replaced by a fresh one (new
/// session, new registrations, current tokens).
const SESSION_MAX_AGE: Duration = Duration::from_secs(3600);

/// This session's endpoints, published for call signalling and Better
/// Together once the socket is registered, and withdrawn when the session
/// ends (unless a newer session has replaced them): a call placed while the
/// socket reconnects must not name a callback nobody listens on.
struct PublishedEndpoints {
    call: Option<(String, String)>,
    better_together: Option<(String, String)>,
}

type EndpointSlot = std::sync::Mutex<Option<(String, String)>>;

impl PublishedEndpoints {
    fn publish(call: Option<(String, String)>, better_together: Option<(String, String)>) -> Self {
        if let Some(c) = &call {
            *CURRENT_ENDPOINT.lock().unwrap_or_else(|e| e.into_inner()) = Some(c.clone());
            // A call waiting for the push channel goes on now.
            ENDPOINT_PUBLISHED.notify_waiters();
            // Calls joined on an older session move their links here.
            endpoint_changes_tx().send_replace(Some(c.clone()));
            // Calls can come now: the media relays' token is fetched (if
            // not kept already), so the first call doesn't wait for it.
            crate::calling::relays::prefetch();
        }
        if let Some(b) = &better_together {
            *BETTER_TOGETHER.lock().unwrap_or_else(|e| e.into_inner()) = Some(b.clone());
        }
        Self {
            call,
            better_together,
        }
    }
}

impl Drop for PublishedEndpoints {
    fn drop(&mut self) {
        fn withdraw(slot: &EndpointSlot, ours: &Option<(String, String)>) {
            let mut cur = slot.lock().unwrap_or_else(|e| e.into_inner());
            if ours.is_some() && *cur == *ours {
                *cur = None;
            }
        }
        withdraw(&CURRENT_ENDPOINT, &self.call);
        withdraw(&BETTER_TOGETHER, &self.better_together);
    }
}

/// Whether `text` is the socket.io ack of our event `id` (`6:::<id>` or
/// `6:::<id>+[...]`; `6:::<id>0+...` acks another event).
fn is_ack_of(text: &str, id: u32) -> bool {
    text.strip_prefix("6:::")
        .and_then(|r| r.strip_prefix(id.to_string().as_str()))
        .is_some_and(|r| r.is_empty() || r.starts_with('+'))
}

/// The config to connect with, its Skype token renewed first when it has
/// lapsed or is missing and a refresh token can renew it.
async fn config_with_live_token() -> Result<Config> {
    let config = Config::load().context("Failed to load config")?;
    if config.get_skype_token().is_none_or(|t| t.is_expired())
        && config.get_refresh_token().is_some()
    {
        tracing::info!("Skype token expired or missing; refreshing before connecting");
        // (a personal account renews just its 8-hour Skype token)
        crate::auth::oauth::refresh_expired()
            .await
            .context("Token refresh failed")?;
        return Config::load().context("Failed to load config");
    }
    Ok(config)
}

/// The stored Skype token as it is now (renewed when it has lapsed), for
/// work a long session does well after it connected: its own token (taken
/// at connect) can have expired by then, above all while a call holds the
/// session past its hourly rotation. The session's token when no live one
/// can be had.
async fn current_skype_token(session_token: &str) -> String {
    match config_with_live_token().await {
        Ok(c) => c
            .get_skype_token()
            .filter(|t| !t.is_expired())
            .map(|t| t.token)
            .unwrap_or_else(|| session_token.to_string()),
        Err(e) => {
            tracing::warn!("Trouter: no renewed Skype token ({e:#}); using the session's");
            session_token.to_string()
        }
    }
}

/// Waits before each re-registration attempt: at once, then twice more
/// before the registration (renewed 30 s before its TTL) has long lapsed.
const RE_REGISTER_WAITS: [Duration; 3] = [
    Duration::ZERO,
    Duration::from_secs(10),
    Duration::from_secs(30),
];

/// Renew a registration before its TTL runs out: `register` with the
/// current Skype token, tried again after a failure. The last error when
/// every attempt failed (the caller reconnects, or tries again later while
/// a call holds the session).
async fn renew_registration<F, Fut>(session_token: String, register: F) -> Result<()>
where
    F: Fn(String) -> Fut,
    Fut: std::future::Future<Output = Result<()>>,
{
    let mut last = None;
    for wait in RE_REGISTER_WAITS {
        time::sleep(wait).await;
        let token = current_skype_token(&session_token).await;
        match register(token).await {
            Ok(()) => return Ok(()),
            Err(e) => {
                tracing::warn!("Re-registration failed: {:#}", e);
                last = Some(e);
            }
        }
    }
    Err(last.unwrap_or_else(|| anyhow::anyhow!("Re-registration failed")))
}

/// After every re-registration attempt failed: reconnect (a new session
/// registers afresh), unless a call holds the session (its events come to
/// this socket's address), then try again in a minute.
fn after_failed_re_register() -> Option<Duration> {
    defer_rotation().then_some(Duration::from_secs(60))
}

/// Register this socket at its registrar so chat pushes and calls reach
/// it: a personal account at Teams free's, a work account at the one the
/// session names (with the Better Together transport when asked).
async fn register_endpoint(
    http: &reqwest::Client,
    skype_token: &str,
    personal: bool,
    registrar_url: Option<&str>,
    surl: &str,
    epid: &str,
    better_together: bool,
) -> Result<()> {
    if personal {
        return registrar::register_personal(http, skype_token, surl, epid).await;
    }
    let registrar_url = registrar_url.unwrap_or_else(|| {
        tracing::warn!("Trouter session named no registrar; using the default one");
        crate::api::better_together::REGISTRAR_URL
    });
    registrar::register_all(
        http,
        skype_token,
        registrar_url,
        surl,
        Some(epid),
        better_together.then_some(surl),
    )
    .await
}

/// Reason the inner connection loop exited.
enum DisconnectReason {
    /// Clean shutdown (Ctrl+C). Do not reconnect.
    Shutdown,
    /// Error or server-initiated close. Should reconnect.
    Error(anyhow::Error),
}

/// Run the Trouter connection with automatic reconnection.
///
/// On transient errors or server-initiated disconnects, reconnects with
/// exponential backoff (1s, 2s, 4s, ... capped at 64s). On clean shutdown
/// (Ctrl+C), exits immediately.
pub async fn connect_and_run(auto_answer: bool) -> Result<()> {
    let opts = ListenOptions {
        auto_answer,
        ..ListenOptions::CLI
    };
    listen(opts, || async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await
}

/// Run Trouter until `shutdown()` resolves, reconnecting with backoff.
/// Every chat and call event is published to [`crate::event_hub`].
/// `shutdown` is called once per wait, so it must build a fresh future.
pub async fn listen<S, F>(opts: ListenOptions, shutdown: S) -> Result<()>
where
    S: Fn() -> F,
    F: std::future::Future<Output = ()>,
{
    // A personal account runs a second socket for its calls, as Teams for
    // personal use does.
    let personal = Config::load()
        .ok()
        .is_some_and(|c| crate::auth::is_personal_flow(c.auth_flow.as_deref()));
    if personal {
        let (chat, calls) = tokio::join!(
            listen_chat(opts, &shutdown),
            listen_calling(opts, &shutdown)
        );
        return chat.and(calls);
    }
    listen_chat(opts, &shutdown).await
}

/// Wakes a push socket waiting out its reconnect backoff (TASK-0944).
static RECONNECT_NOW: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// Connect again now, not after the backoff: for a socket that started
/// before what it needed was ready (the desktop's, alongside the chat
/// list's load, TASK-0944) and has failed meanwhile. A socket that's
/// connected or connecting isn't touched (only a backoff wait is woken).
pub fn reconnect_now() {
    RECONNECT_NOW.notify_waiters();
}

/// Wait out a reconnect backoff of `secs`, or less when [`reconnect_now`]
/// is asked meanwhile. True when `shutdown` came first.
async fn backoff_wait<S, F>(secs: u64, shutdown: &S, what: &str) -> bool
where
    S: Fn() -> F,
    F: std::future::Future<Output = ()>,
{
    backoff_wait_on(&RECONNECT_NOW, secs, shutdown, what).await
}

/// [`backoff_wait`], woken by `now` (the tests' own, not the process's).
async fn backoff_wait_on<S, F>(
    now: &tokio::sync::Notify,
    secs: u64,
    shutdown: &S,
    what: &str,
) -> bool
where
    S: Fn() -> F,
    F: std::future::Future<Output = ()>,
{
    tokio::select! {
        _ = time::sleep(Duration::from_secs(secs)) => false,
        _ = now.notified() => {
            tracing::info!("{what}: reconnecting now, not after the backoff");
            false
        }
        _ = shutdown() => true,
    }
}

async fn listen_chat<S, F>(opts: ListenOptions, shutdown: &S) -> Result<()>
where
    S: Fn() -> F,
    F: std::future::Future<Output = ()>,
{
    let mut backoff = 1u64;

    loop {
        match connect_and_run_inner(opts, shutdown).await {
            Ok(DisconnectReason::Shutdown) => {
                return Ok(());
            }
            Ok(DisconnectReason::Error(e)) => {
                // Connection was stable (>60s), reset backoff before reconnecting.
                backoff = 1;
                tracing::warn!(
                    "Trouter disconnected after stable session: {:#}. Reconnecting in 1s...",
                    e,
                );

                tokio::select! {
                    _ = time::sleep(Duration::from_secs(1)) => {}
                    _ = shutdown() => {
                        if opts.console { println!("Shutting down..."); }
                        return Ok(());
                    }
                }
            }
            Err(e) => {
                tracing::warn!(
                    "Trouter disconnected: {:#}. Reconnecting in {}s...",
                    e,
                    backoff
                );

                if backoff_wait(backoff, shutdown, "Trouter").await {
                    if opts.console {
                        println!("Shutting down...");
                    }
                    return Ok(());
                }

                backoff = (backoff * 2).min(64);
            }
        }
    }
}

/// A personal account's calling socket, reconnecting with backoff like the
/// chat one.
async fn listen_calling<S, F>(opts: ListenOptions, shutdown: &S) -> Result<()>
where
    S: Fn() -> F,
    F: std::future::Future<Output = ()>,
{
    let mut backoff = 1u64;
    loop {
        let started = Instant::now();
        // (the session withdraws its call endpoint when it ends)
        match calling_session(opts, shutdown).await {
            Ok(DisconnectReason::Shutdown) => return Ok(()),
            Ok(DisconnectReason::Error(e)) | Err(e) => {
                if started.elapsed() >= Duration::from_secs(60) {
                    backoff = 1;
                }
                tracing::warn!(
                    "Calling Trouter disconnected: {:#}. Reconnecting in {}s...",
                    e,
                    backoff
                );
                if backoff_wait(backoff, shutdown, "Calling Trouter").await {
                    return Ok(());
                }
                backoff = (backoff * 2).min(64);
            }
        }
    }
}

/// One session of a personal account's calling socket, as Teams for
/// personal use keeps it (2026-11-28 capture): a socket on
/// `go.trouter.teams.microsoft.com` authenticated with the Skype token
/// alone and registered at Teams' calling registrar as `SkypeSpacesWeb` /
/// `TFLSkypeSpacesWeb_2.0` (transport context `TFL`, ttl 3600) under its
/// endpoint id. Incoming calls and every call callback come here; it
/// reports no activity and publishes no presence (the chat socket does).
async fn calling_session<S, F>(opts: ListenOptions, shutdown: &S) -> Result<DisconnectReason>
where
    S: Fn() -> F,
    F: std::future::Future<Output = ()>,
{
    let config = config_with_live_token().await?;
    let token = config
        .get_skype_token()
        .filter(|t| !t.is_expired())
        .context("No usable Skype token for the calling socket")?
        .token;
    // The shared https-only client: its redirects stay on Microsoft's
    // services, so the Skype token in Teams' own header can't follow one off.
    let http = crate::auth::token_hosts::http_client();
    let (session, epid) = session::negotiate_at(&http, &token, session::WORK_HOST).await?;
    let session_id = session::get_session_id(&session, &token, &epid).await?;
    let mut ws = websocket::TrouterSocket::connect(&session, &session_id, &epid).await?;
    let frame = ws
        .recv_live(READ_IDLE)
        .await?
        .context("Connection closed before handshake")?;
    if !frame.text.starts_with("1::") {
        tracing::warn!("Calling socket: expected 1:: handshake");
    }
    registrar::register_personal_calling(&http, &token, &session.surl, &epid)
        .await
        .context("Calling registration failed")?;
    let _published = PublishedEndpoints::publish(Some((session.surl.clone(), epid.clone())), None);
    tracing::info!("Calling Trouter connected (personal)");

    let mut heartbeat = time::interval(Duration::from_secs(30));
    heartbeat.tick().await;
    let re_register = Duration::from_secs(registrar::PERSONAL_TTL_SECS.saturating_sub(30));
    let mut re_register_deadline = Box::pin(time::sleep(re_register));
    // A renewal in progress, aborted when the session ends (also when its
    // future is dropped), so a retry can't register a dead socket's
    // address over the next session's.
    let mut re_registering: Option<crate::calling::task_guard::AbortOnDrop<Result<()>>> = None;
    let mut session_deadline = Box::pin(time::sleep(SESSION_MAX_AGE));
    let reason = loop {
        tokio::select! {
            frame = ws.recv_live(READ_IDLE) => match frame {
                Ok(Some(frame)) => handle_frame(&frame, &http, &token, opts).await,
                Ok(None) => break DisconnectReason::Error(anyhow::anyhow!("WebSocket closed by server")),
                Err(e) => break DisconnectReason::Error(e.context("WebSocket recv error")),
            },
            _ = heartbeat.tick() => {
                if let Err(e) = ws.send_text("2::").await {
                    break DisconnectReason::Error(e.context("Heartbeat send failed"));
                }
            }
            _ = &mut re_register_deadline => {
                let (h, tok, surl, ep) = (http.clone(), token.clone(), session.surl.clone(), epid.clone());
                re_registering = Some(crate::calling::task_guard::AbortOnDrop::spawn(renew_registration(tok, move |t| {
                    let (h, surl, ep) = (h.clone(), surl.clone(), ep.clone());
                    async move { registrar::register_personal_calling(&h, &t, &surl, &ep).await }
                })));
                re_register_deadline = Box::pin(time::sleep(re_register));
            }
            done = async { re_registering.as_mut().expect("guarded").await }, if re_registering.is_some() => {
                re_registering = None;
                if !matches!(done, Ok(Ok(()))) {
                    match after_failed_re_register() {
                        Some(retry) => re_register_deadline = Box::pin(time::sleep(retry)),
                        None => break DisconnectReason::Error(anyhow::anyhow!("Calling re-registration failed")),
                    }
                }
            }
            _ = &mut session_deadline => {
                if defer_rotation() {
                    session_deadline = Box::pin(time::sleep(ROTATION_RETRY));
                    continue;
                }
                break DisconnectReason::Error(anyhow::anyhow!("Session max age reached"));
            }
            _ = shutdown() => break DisconnectReason::Shutdown,
        }
    };
    Ok(reason)
}

/// The chat socket on the socket.io path: negotiate as the endpoint
/// `epid` at `host`, the socket.io session, the socket, and its `1::`.
async fn open_socketio(
    http: &reqwest::Client,
    skype_token: &str,
    host: &str,
    epid: &str,
) -> Result<(session::SessionResponse, websocket::TrouterSocket)> {
    let (session, epid) = session::negotiate_with(http, skype_token, host, epid).await?;
    // The socket.io session id (authenticated via X-Skypetoken header).
    let session_id = session::get_session_id(&session, skype_token, &epid).await?;
    // The WebSocket (auth is via the session id in its URL).
    let mut ws = websocket::TrouterSocket::connect(&session, &session_id, &epid).await?;
    let frame = ws
        .recv_live(READ_IDLE)
        .await?
        .context("Connection closed before handshake")?;
    if !frame.text.starts_with("1::") {
        tracing::warn!("Expected 1:: handshake, got: {}", frame.text);
    } else {
        tracing::info!("Received handshake frame");
    }
    Ok((session, ws))
}

/// Run one full Trouter session: negotiate, connect, event loop.
///
/// Returns `DisconnectReason::Shutdown` on clean Ctrl+C, or
/// `DisconnectReason::Error` when the connection should be retried.
async fn connect_and_run_inner<S, F>(opts: ListenOptions, shutdown: &S) -> Result<DisconnectReason>
where
    S: Fn() -> F,
    F: std::future::Future<Output = ()>,
{
    // Reload config each attempt so we pick up refreshed tokens; renew them
    // first if the Skype token has lapsed (long-running hosts outlive it).
    let config = config_with_live_token().await?;

    let skype_token = config.get_skype_token().with_context(|| {
        if crate::api::client::desktop_wording() {
            format!(
                "No skype token found. {}",
                crate::api::client::sign_in_first()
            )
        } else {
            "No skype token found. Run `teams-cli login` first.".to_string()
        }
    })?;
    if skype_token.is_expired() {
        if crate::api::client::desktop_wording() {
            anyhow::bail!(
                "Skype token expired. {}",
                crate::api::client::sign_in_again()
            );
        }
        anyhow::bail!("Skype token expired. Run `teams-cli login` to refresh.");
    }

    let skype_token_str = &skype_token.token;
    // The shared https-only client (see `calling_session`).
    let http = crate::auth::token_hosts::http_client();
    // A personal account's pushes come over the Skype Trouter and its own
    // registrar, as Teams free's web client gets them.
    let personal = crate::auth::is_personal_flow(config.auth_flow.as_deref());
    // (paired phones are a work feature, and the organization's policy
    // may turn them off: then no Better Together endpoint is registered)
    let opts = ListenOptions {
        better_together: opts.better_together
            && !personal
            && crate::policy::current().better_together_allowed(),
        ..opts
    };

    // 1. Open the chat socket as the kept endpoint
    //    (registrar::messaging_endpoint_id), so what Trouter stored while OST
    //    was away is delivered now: on v4/c as Teams does (TASK-0823), else
    //    (asked for, or v4/c failing, as Teams' client falls back) on the
    //    socket.io path.
    let host = if personal {
        session::PERSONAL_HOST
    } else {
        session::WORK_HOST
    };
    let epid = registrar::messaging_endpoint_id().to_string();
    let wire = v4c::attempts().wire();
    let opened = match wire {
        v4c::Wire::V4c => match v4c::open(&http, skype_token_str, host, &epid).await {
            Ok(o) => Some(o),
            Err(v4c::OpenError::Check {
                fall_back: true,
                error,
            }) => {
                tracing::warn!("Trouter check failed again; connecting on socket.io: {error:#}");
                None
            }
            Err(e) => return Err(e.into_inner()),
        },
        v4c::Wire::SocketIo => None,
    };
    let (mut ws, surl, registrar_url, connected_ttl) = match opened {
        Some(o) => {
            let mut ws = o.ws;
            // (Read before trouter.connected: handled once registered.)
            ws.requeue(o.early);
            (
                ws,
                o.connected.surl,
                o.connected.registrar_url,
                Some(o.connected.ttl),
            )
        }
        None => {
            let (s, ws) = open_socketio(&http, skype_token_str, host, &epid).await?;
            (ws, s.surl, s.registrar_url, None)
        }
    };
    let v4c_wire = ws.wire() == v4c::Wire::V4c;

    // 5. Register with registrar. Nothing is pushed to an unregistered
    //    socket, so a failure ends the session and the caller reconnects
    //    with backoff (instead of reporting a deaf socket as connected).
    let registrar_ttl_secs: u64 = if personal {
        registrar::PERSONAL_TTL_SECS
    } else {
        86400
    };
    // (A v4/c socket's own ttl bounds its registrations, as in Teams.)
    let registrar_ttl_secs =
        connected_ttl.map_or(registrar_ttl_secs, |t| registrar_ttl_secs.min(t.max(60)));
    register_endpoint(
        &http,
        skype_token_str,
        personal,
        registrar_url.as_deref(),
        &surl,
        &epid,
        opts.better_together,
    )
    .await
    .context("Initial registrar registration failed")?;
    // Registered: call signalling may name this socket now (until the
    // session ends). A personal account's calls come to its calling socket
    // ([`calling_session`]), whose endpoint call signalling names instead.
    let _published = PublishedEndpoints::publish(
        (!personal).then(|| (surl.clone(), epid.clone())),
        opts.better_together
            .then(|| (surl.clone(), registrar_url.clone().unwrap_or_default())),
    );
    // Publish the endpoint to the presence service: users with no active
    // endpoint show as Offline and are never rung.
    if let Err(e) = crate::api::presence::publish_endpoint(&http, &epid).await {
        tracing::warn!("Presence endpoint publish failed: {:#}", e);
    }
    // Have your presence (and the people you follow) pushed here, as
    // Teams' presenceUpdateEvent, instead of waiting for a poll.
    let me = crate::config::Config::load()
        .ok()
        .and_then(|c| c.self_mri());
    // (Beside the session: its retries never hold up the socket's own
    // start.)
    crate::api::presence::pushes_started(&surl, &epid);
    let _pushes = {
        let (http, surl, epid) = (http.clone(), surl.clone(), epid.clone());
        PresencePushes(tokio::spawn(async move {
            crate::api::presence::subscribe_pushes(&http, &surl, &epid, me.as_deref()).await;
        }))
    };
    // Report the user's activity as Teams does (docs/spec/presence.md):
    // `active` unless the machine is locked, sent twice on connect (the
    // second 10 s later), then on each lock change; chat pushes only flow
    // to active endpoints. (eisbaw/ost#88) Each report asks for an ack; none
    // within 10 s means the connection is broken.
    let cv_base = uuid::Uuid::new_v4().simple().to_string();
    let mut cv_n: u32 = 0;
    let mut msg_id: u32 = 0;
    let mut awaiting_ack: Option<(u32, Instant)> = None;
    let mut presence = crate::api::presence::changes();
    let mut reported_locked = presence.borrow().locked;
    awaiting_ack = report_activity(&mut ws, &cv_base, reported_locked, &mut msg_id, &mut cv_n)
        .await
        .or(awaiting_ack);
    let mut second_report = Box::pin(time::sleep(Duration::from_secs(10)));
    let mut second_sent = false;
    let mut unlock_debounce: Option<std::pin::Pin<Box<time::Sleep>>> = None;

    // 6. Event loop: recv frames, send heartbeat, re-register before TTL,
    //    force reconnect after session max age.
    let connected_at = Instant::now();
    // socket.io: our `2::` every 30 s. v4/c: Teams' ping every 40 s, which
    // must be acknowledged in 5 s.
    let mut heartbeat = time::interval(if v4c_wire {
        v4c::PING_INTERVAL
    } else {
        Duration::from_secs(30)
    });
    let read_idle = if v4c_wire { v4c::READ_IDLE } else { READ_IDLE };
    let mut ping_awaiting: Option<(u32, Instant)> = None;
    // Teams' presence heartbeat (reportmyactivity) is hourly.
    let mut presence_heartbeat = time::interval(Duration::from_secs(3600));
    presence_heartbeat.tick().await; // the first tick is immediate
    heartbeat.tick().await; // skip first immediate tick

    // Force full reconnect after 1 hour to refresh the session.
    // The session TTL is typically ~589000s but rotating more frequently
    // keeps tokens and registrations fresh.
    let mut session_deadline = Box::pin(time::sleep(SESSION_MAX_AGE));

    // Re-register 30s before TTL expires. Usually the hourly rotation
    // re-registers first, but it waits while a call is on
    // ([`defer_rotation`]), so a session can outlive its registrations.
    let re_register_interval = Duration::from_secs(registrar_ttl_secs.saturating_sub(30));
    let mut re_register_deadline = Box::pin(time::sleep(re_register_interval));
    // A renewal in progress, aborted when the session ends (also when its
    // future is dropped), so a retry can't register a dead socket's
    // address over the next session's.
    let mut re_registering: Option<crate::calling::task_guard::AbortOnDrop<Result<()>>> = None;

    // Stability threshold: reset backoff after 60s of successful connection.
    // We communicate this via the return value — the caller checks timing.
    let stability_threshold = Duration::from_secs(60);

    if opts.console {
        println!("Trouter connected. Listening for events... (Ctrl-C to stop)");
    } else {
        tracing::info!("Trouter connected");
    }
    crate::event_hub::publish(crate::event_hub::EventKind::Connected, String::new());

    let mut cdl_reregistered = false;
    // The message losses this socket has told and acknowledged
    // (`<tag>-<etag>`), as Teams' Trouter manager keeps them.
    let mut losses_seen = std::collections::HashSet::<String>::new();
    let disconnect_reason = loop {
        tokio::select! {
            frame = ws.recv_live(read_idle) => {
                match frame {
                    Ok(Some(frame)) => {
                        // On the first message_loss after connect, re-register
                        // the chat (CDL) entry with the 1.9 template, as the
                        // Teams clients do. (eisbaw/ost#88)
                        if !personal && !cdl_reregistered && frame.text.contains("trouter.message_loss") {
                            cdl_reregistered = true;
                            if let Some(ref reg_url) = registrar_url {
                                let (h, tok, reg, surl, ep) = (
                                    http.clone(),
                                    skype_token_str.to_string(),
                                    reg_url.clone(),
                                    surl.clone(),
                                    epid.clone(),
                                );
                                tokio::spawn(async move {
                                    if let Err(e) = registrar::register_cdl(
                                        &h, &tok, &reg, &surl, &ep, "TeamsCDLWebWorker_1.9",
                                    )
                                    .await
                                    {
                                        tracing::warn!("CDL re-registration failed: {:#}", e);
                                    }
                                });
                            }
                        }
                        // Pushes lost while away (TASK-0707): told once per
                        // flow tag (the app reads those flows again), then
                        // acknowledged as Teams does
                        // (`trouter.processed_message_loss`), or Trouter
                        // keeps saying it.
                        if frame.text.contains("trouter.message_loss") {
                            let dropped = dropped_indicators(&frame.text);
                            if !dropped.is_empty() {
                                let new: Vec<&str> = dropped
                                    .iter()
                                    .filter(|(tag, etag)| losses_seen.insert(format!("{tag}-{etag}")))
                                    .map(|(tag, _)| tag.as_str())
                                    .collect();
                                if !new.is_empty() {
                                    tracing::info!(tags = ?new, "pushes may have been lost while away");
                                    crate::event_hub::publish(
                                        crate::event_hub::EventKind::MessageLoss,
                                        serde_json::json!({ "tags": new }).to_string(),
                                    );
                                }
                                if let Err(e) = ws.send_text(&processed_message_loss(&dropped)).await {
                                    tracing::warn!("message loss acknowledgement failed: {:#}", e);
                                }
                            }
                        }
                        // socket.io ack of a user.activity report: "6:::<id>+[...]".
                        if let Some((id, _)) = awaiting_ack
                            && is_ack_of(&frame.text, id)
                        {
                            awaiting_ack = None;
                        }
                        if let Some((id, _)) = ping_awaiting
                            && is_ack_of(&frame.text, id)
                        {
                            ping_awaiting = None;
                        }
                        if v4c_wire {
                            // The server's disconnect, and its ask to connect
                            // again (elsewhere: the saved parameters go).
                            if let Some(reason) = v4c::disconnect_reason(&frame.text) {
                                v4c::attempts().disconnected(&reason);
                                break DisconnectReason::Error(anyhow::anyhow!("Trouter closed the socket ({reason})"));
                            }
                            if let Some((name, arg)) = v4c::event(&frame.text)
                                && name == "trouter.reconnect"
                            {
                                if arg.get("target").and_then(|t| t.as_str()) != Some("self") {
                                    v4c::attempts().drop_saved();
                                }
                                break DisconnectReason::Error(anyhow::anyhow!("Trouter asked for a reconnect"));
                            }
                        }
                        handle_frame(&frame, &http, skype_token_str, opts).await
                    }
                    Ok(None) => {
                        break DisconnectReason::Error(anyhow::anyhow!("WebSocket closed by server"));
                    }
                    Err(e) => {
                        break DisconnectReason::Error(e.context("WebSocket recv error"));
                    }
                }
            }
            _ = presence_heartbeat.tick() => {
                let h = http.clone();
                tokio::spawn(async move {
                    if let Err(e) = crate::api::presence::heartbeat(&h).await {
                        tracing::warn!("Presence heartbeat failed: {:#}", e);
                    }
                });
            }
            _ = &mut second_report, if !second_sent => {
                second_sent = true;
                awaiting_ack = report_activity(&mut ws, &cv_base, reported_locked, &mut msg_id, &mut cv_n).await.or(awaiting_ack);
            }
            changed = presence.changed() => {
                if changed.is_err() { continue; }
                let locked = presence.borrow().locked;
                if locked != reported_locked {
                    if locked {
                        // Locking is reported at once.
                        unlock_debounce = None;
                        reported_locked = true;
                        awaiting_ack = report_activity(&mut ws, &cv_base, true, &mut msg_id, &mut cv_n).await.or(awaiting_ack);
                    } else {
                        unlock_debounce = Some(Box::pin(time::sleep(Duration::from_secs(1))));
                    }
                }
            }
            _ = async { unlock_debounce.as_mut().unwrap().await }, if unlock_debounce.is_some() => {
                unlock_debounce = None;
                if !presence.borrow().locked && reported_locked {
                    reported_locked = false;
                    awaiting_ack = report_activity(&mut ws, &cv_base, false, &mut msg_id, &mut cv_n).await.or(awaiting_ack);
                    // Unlocked: Teams' state-change publish of the current pair.
                    let h = http.clone();
                    tokio::spawn(async move {
                        if let Err(e) = crate::api::presence::publish_state(&h).await {
                            tracing::warn!("Presence publish failed: {:#}", e);
                        }
                    });
                }
            }
            _ = async {
                let (_, at) = awaiting_ack.expect("guarded");
                time::sleep_until((at + Duration::from_secs(10)).into()).await
            }, if awaiting_ack.is_some() => {
                break DisconnectReason::Error(anyhow::anyhow!("user.activity not acknowledged in 10 s"));
            }
            _ = heartbeat.tick() => {
                if !v4c_wire {
                    if let Err(e) = ws.send_text("2::").await {
                        break DisconnectReason::Error(e.context("Heartbeat send failed"));
                    }
                } else if ping_awaiting.is_none() {
                    msg_id += 1;
                    if let Err(e) = ws.send_text(&v4c::ping_frame(msg_id)).await {
                        break DisconnectReason::Error(e.context("Ping send failed"));
                    }
                    ping_awaiting = Some((msg_id, Instant::now()));
                }
            }
            _ = async {
                let (_, at) = ping_awaiting.expect("guarded");
                time::sleep_until((at + v4c::PONG_TIMEOUT).into()).await
            }, if ping_awaiting.is_some() => {
                break DisconnectReason::Error(anyhow::anyhow!("ping not acknowledged in {} s", v4c::PONG_TIMEOUT.as_secs()));
            }
            _ = &mut re_register_deadline => {
                tracing::info!("Re-registering with registrar (TTL refresh)");
                let (h, tok, reg, surl, ep, btt) = (
                    http.clone(),
                    skype_token_str.to_string(),
                    registrar_url.clone(),
                    surl.clone(),
                    epid.clone(),
                    opts.better_together,
                );
                re_registering = Some(crate::calling::task_guard::AbortOnDrop::spawn(renew_registration(tok, move |t| {
                    let (h, reg, surl, ep) = (h.clone(), reg.clone(), surl.clone(), ep.clone());
                    async move {
                        register_endpoint(&h, &t, personal, reg.as_deref(), &surl, &ep, btt).await
                    }
                })));
                // Reset the timer for another cycle.
                re_register_deadline = Box::pin(time::sleep(re_register_interval));
            }
            done = async { re_registering.as_mut().expect("guarded").await }, if re_registering.is_some() => {
                re_registering = None;
                if !matches!(done, Ok(Ok(()))) {
                    match after_failed_re_register() {
                        Some(retry) => re_register_deadline = Box::pin(time::sleep(retry)),
                        None => break DisconnectReason::Error(anyhow::anyhow!("Re-registration failed")),
                    }
                }
            }
            _ = &mut session_deadline => {
                if defer_rotation() {
                    session_deadline = Box::pin(time::sleep(ROTATION_RETRY));
                    continue;
                }
                tracing::info!("Session max age reached (1h), forcing reconnect for fresh session");
                break DisconnectReason::Error(anyhow::anyhow!("Session max age reached"));
            }
            _ = shutdown() => {
                if opts.console { println!("Shutting down..."); }
                break DisconnectReason::Shutdown;
            }
        }
    };

    // If we were connected long enough, signal stability so caller resets backoff.
    // We do this by returning Ok (the caller pattern-matches on it).
    if connected_at.elapsed() >= stability_threshold {
        // Reset backoff indirectly: caller sees Ok and resets.
        // But we still need to convey the reason.
        // Use Ok for both shutdown and stable-error cases.
        return Ok(disconnect_reason);
    }

    match disconnect_reason {
        DisconnectReason::Shutdown => Ok(DisconnectReason::Shutdown),
        DisconnectReason::Error(e) => Err(e),
    }
}

/// A `trouter.message_loss` frame's dropped indicators: (`tag`, `etag`)
/// for each flow whose pushes may be lost ("" is presence's).
fn dropped_indicators(frame: &str) -> Vec<(String, String)> {
    let Some(json) = frame
        .strip_prefix("5:")
        .and_then(|rest| rest.find("::").map(|i| &rest[i + 2..]))
    else {
        return Vec::new();
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    v.pointer("/args/0/droppedIndicators")
        .and_then(|d| d.as_array())
        .into_iter()
        .flatten()
        .filter_map(|d| {
            Some((
                d.get("tag")?.as_str()?.to_string(),
                d.get("etag")?.as_str().unwrap_or_default().to_string(),
            ))
        })
        .collect()
}

/// Teams' acknowledgement of a message loss once it has read the flows
/// again (its Trouter manager's `sendProcessedDroppedIndicators`).
fn processed_message_loss(dropped: &[(String, String)]) -> String {
    let indicators: Vec<serde_json::Value> = dropped
        .iter()
        .map(|(tag, etag)| serde_json::json!({ "tag": tag, "etag": etag }))
        .collect();
    format!(
        "5:::{}",
        serde_json::json!({
            "name": "trouter.processed_message_loss",
            "args": [{ "droppedIndicators": indicators }]
        })
    )
}

/// This socket's Better Together endpoint, once registered: (the
/// session's `url`, the registrar's URL).
static BETTER_TOGETHER: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

/// This process's Better Together endpoint (its calling registration id
/// and `<url>bettertogether/send`) and the registrar that lists the
/// user's others, once the socket is up.
pub fn better_together_endpoint() -> Option<(crate::api::better_together::Endpoint, String)> {
    let (surl, registrar) = BETTER_TOGETHER
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()?;
    let ep = crate::api::better_together::Endpoint::from_surl(
        registrar::calling_registration_id(),
        &surl,
    );
    let registrar = if registrar.is_empty() {
        crate::api::better_together::REGISTRAR_URL.to_string()
    } else {
        registrar
    };
    Some((ep, registrar))
}

/// Developer aid: with `OST_TROUTER_DUMP_DIR` set, every frame is written
/// there (one file each, owner-only). Frames carry message text and call
/// links, so this is for local protocol work only and is off by default.
fn dump_frame(frame: &str) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let Some(dir) = crate::dev_env("OST_TROUTER_DUMP_DIR") else {
        return;
    };
    let n = N.fetch_add(1, Ordering::Relaxed);
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default();
    let path = std::path::Path::new(&dir).join(format!("{ts}-{n:05}.txt"));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    if let Ok(mut f) = opts.open(path) {
        use std::io::Write;
        let _ = f.write_all(frame.as_bytes());
    }
}

/// Handle an incoming socket.io frame.
async fn handle_frame(
    frame: &websocket::Frame,
    http: &reqwest::Client,
    skype_token: &str,
    opts: ListenOptions,
) {
    use crate::event_hub::{EventKind, publish};
    // Stdout output belongs to the CLI only.
    macro_rules! say {
        ($($t:tt)*) => { if opts.console { println!($($t)*); } };
    }
    let text = frame.text.as_str();
    dump_frame(text);
    // socket.io framing:
    // 1:: — handshake (handled above)
    // 2:: — heartbeat ping (server)
    // 3::: — ephemeral message
    // 5:X::{json} — event
    // 6:X+::{json} — ack event

    if text.starts_with("2::") {
        tracing::debug!("Heartbeat ping from server");
        return;
    }

    if let Some(after_5) = text.strip_prefix("5:") {
        // Socket.IO v1 event frame: 5:ACK_ID:ENDPOINT:JSON
        // Ack (6:ID::) is sent automatically by recv() in websocket.rs.
        // Here we just extract the JSON payload after the `::` separator.
        let json_str = after_5
            .find("::")
            .map(|pos| &after_5[pos + 2..])
            .filter(|s| s.starts_with('{'));

        if let Some(json_str) = json_str {
            let is_call = text.contains("NGCallManagerWin");
            let prefix = if is_call {
                "[CALL]"
            } else if text.contains("SkypeSpacesWeb") {
                "[CALL-INFO]"
            } else {
                "[MSG]"
            };
            say!("{} Event: {}", prefix, json_str);

            if is_call {
                let (body, internal) = socket_call_event(json_str);
                if internal {
                    tracing::warn!("dropped a pushed call event on one of OST's own paths");
                    return;
                }
                publish(EventKind::Call, body.clone());
                if opts.auto_answer {
                    handle_call_event(&body, http, skype_token).await;
                }
            } else if let Some(ev) = chat_event_json(json_str) {
                publish(EventKind::Chat, ev);
            }
        } else {
            say!("Frame: {}", text);
        }
        return;
    }

    if text.starts_with("6:") {
        if let Some(json_start) = text.find(":::{") {
            let json_str = &text[json_start + 3..];
            say!("Ack: {}", json_str);
        } else {
            say!("Ack frame: {}", text);
        }
        return;
    }

    // Chat-service pushes, call callbacks, room remote and Better Together
    // messages arrive as HTTP-over-WebSocket data frames, decoded once by
    // the socket.
    if let Some(data) = &frame.data {
        // Room remote session messages (to the links a session was accepted
        // or started with), acknowledged at once.
        if let Some((url, body)) = room_remote_frame(data) {
            tracing::info!("room remote message received");
            publish(
                EventKind::RoomRemote,
                serde_json::json!({ "url": url, "body": body }).to_string(),
            );
            return;
        }

        // Better Together commands from the user's other Teams devices, once
        // acknowledged (the socket answered them already).
        if let Some((status, _)) = better_together_ack(data) {
            if status == crate::api::better_together::STATUS_OK
                && let Some(body) = &data.body
            {
                tracing::info!("Better Together command received");
                publish(EventKind::BetterTogether, body.clone());
            } else {
                tracing::info!(status, "Better Together command turned down");
            }
            return;
        }

        // Presence pushes (the people this socket follows), already
        // acknowledged.
        if crate::api::presence::is_push_path(&data.url) {
            if let Some(body) = &data.body {
                publish(EventKind::Presence, body.clone());
            }
            return;
        }

        if let Some((body, internal)) = data_frame_call(data) {
            if internal {
                tracing::warn!("dropped a pushed call event on one of OST's own paths");
                return;
            }
            say!("[CALL] Event: {}", body);
            publish(EventKind::Call, body.clone());
            if opts.auto_answer {
                handle_call_event(&body, http, skype_token).await;
            }
            return;
        }
        if let Some(ev) = data_frame_event(data) {
            say!("[CHAT] Event: {}", ev);
            publish(EventKind::Chat, ev);
            return;
        }
        if let Some(ev) = calendar_push(data) {
            say!("[CALENDAR] Event: {}", ev);
            publish(EventKind::Calendar, ev);
            return;
        }
        // Unrecognised push: log only where it was sent, never its body.
        if data.body.is_some() {
            tracing::info!(url = %data.url, "unhandled data frame");
        }
    }
    say!("Frame: {}", text);
}

/// While alive, the presence service pushes to this session's socket;
/// dropped with the session, so a follow change waits for the next one.
/// The socket's presence subscription (running beside it): stopped, and
/// nothing more pushed here, when the socket goes.
struct PresencePushes(tokio::task::JoinHandle<()>);

impl Drop for PresencePushes {
    fn drop(&mut self) {
        self.0.abort();
        crate::api::presence::pushes_stopped();
    }
}

/// A `3:::` data frame: Trouter's HTTP-over-WebSocket request (`{id,
/// method, url, headers, body}`), parsed and decoded once when it arrives.
pub(crate) struct DataFrame {
    /// The request id our reply names.
    pub(crate) id: Option<i64>,
    /// Where the request was sent (empty when it names nowhere).
    pub(crate) url: String,
    /// The decoded body text. `body` sits top-level or under `data`
    /// depending on the Trouter version; it is an object, plain JSON text,
    /// or base64 + gzip (`X-Microsoft-Skype-Content-Encoding: gzip`, also
    /// tried when the plain body isn't JSON).
    pub(crate) body: Option<String>,
    /// `body` parsed, when it is JSON.
    pub(crate) json: Option<serde_json::Value>,
    /// The headers a `v4/c` reply carries back, as Teams' Trouter client
    /// writes them: `MS-CV` extended with `.0`, `trouter-request` and
    /// `trouter-is-broadcast` echoed (TASK-0823).
    pub(crate) reply_headers: Vec<(String, String)>,
}

impl DataFrame {
    /// Decode a data frame's payload (the text after `3:::`); None when it
    /// isn't a JSON object.
    pub(crate) fn parse(payload: &str) -> Option<Self> {
        use serde_json::{Map, Value};
        fn take(m: &mut Map<String, Value>, name: &str) -> Option<Value> {
            let key = m.keys().find(|k| k.eq_ignore_ascii_case(name))?.clone();
            m.remove(&key)
        }
        let Value::Object(mut obj) = parse_json(payload)? else {
            return None;
        };
        let id = obj.get("id").and_then(|i| i.as_i64());
        let mut data = match take(&mut obj, "data") {
            Some(Value::Object(d)) => Some(d),
            _ => None,
        };
        let body_val =
            take(&mut obj, "body").or_else(|| data.as_mut().and_then(|d| take(d, "body")));
        let url = take(&mut obj, "url")
            .or_else(|| data.as_mut().and_then(|d| take(d, "url")))
            .and_then(|u| match u {
                Value::String(s) => Some(s),
                _ => None,
            })
            .unwrap_or_default();
        let headers = obj
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("headers"))
            .and_then(|(_, h)| h.as_object());
        let reply_headers = headers.map(reply_headers).unwrap_or_default();
        let gzip_header = headers.is_some_and(|h| {
            h.iter().any(|(k, v)| {
                k.eq_ignore_ascii_case("X-Microsoft-Skype-Content-Encoding")
                    && v.as_str()
                        .is_some_and(|s| s.to_ascii_lowercase().contains("gzip"))
            })
        });
        let (body, json) = match body_val {
            Some(Value::Object(o)) => {
                let v = Value::Object(o);
                (Some(v.to_string()), Some(v))
            }
            Some(Value::String(s)) => decode_body(s, gzip_header),
            _ => (None, None),
        };
        Some(Self {
            id,
            url,
            body,
            json,
            reply_headers,
        })
    }
}

/// A request's headers a `v4/c` reply carries back ([`DataFrame::reply_headers`]).
fn reply_headers(h: &serde_json::Map<String, serde_json::Value>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (k, v) in h {
        let Some(v) = v.as_str() else { continue };
        if k.eq_ignore_ascii_case("MS-CV") {
            out.push(("MS-CV".to_string(), format!("{v}.0")));
        } else if k.eq_ignore_ascii_case("trouter-request")
            || k.eq_ignore_ascii_case("trouter-is-broadcast")
        {
            out.push((k.to_ascii_lowercase(), v.to_string()));
        }
    }
    out
}

/// A data frame's string body as text and JSON: plain JSON as it is,
/// otherwise (or when the header says so) base64 + gzip, inflated once.
fn decode_body(body: String, gzip_header: bool) -> (Option<String>, Option<serde_json::Value>) {
    if !gzip_header && let Some(v) = parse_json(&body) {
        return (Some(body), Some(v));
    }
    match gunzip_base64(&body) {
        Some(text) => {
            let json = parse_json(&text);
            (Some(text), json)
        }
        None => (None, None),
    }
}

/// Every JSON parse of pushed text goes through here (tests count them).
fn parse_json(text: &str) -> Option<serde_json::Value> {
    #[cfg(test)]
    test_counts::PARSES.with(|c| c.set(c.get() + 1));
    serde_json::from_str(text).ok()
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod test_counts {
    use std::cell::Cell;
    thread_local! {
        pub(super) static PARSES: Cell<usize> = const { Cell::new(0) };
        pub(super) static GUNZIPS: Cell<usize> = const { Cell::new(0) };
    }
}

/// The `callAgentPath` prefix of the call events OST publishes itself
/// from the meeting's data channel (`ost/controlInput/`,
/// `ost/screenControl/`, `ost/transcript/`…). The desktop dispatches on
/// these paths, so a push from the network must never carry one.
const INTERNAL_PATH_PREFIX: &str = "ost/";

/// How long the hourly session rotation waits while a call is on.
const ROTATION_RETRY: Duration = Duration::from_secs(300);

/// Whether the hourly session rotation waits: a call's events (its roster,
/// screen sharing, control, the lobby) are pushed to the Trouter address
/// the call was set up with, and a new session has a new one, so rotating
/// mid-call would cut the call off from its own updates until it ends.
fn defer_rotation() -> bool {
    let in_call = rotation_waits_for(crate::api::presence::changes().borrow().call);
    if in_call {
        tracing::info!("Trouter session rotation deferred: a call is on");
    }
    in_call
}

fn rotation_waits_for(call: crate::api::presence::CallState) -> bool {
    call != crate::api::presence::CallState::NotInCall
}

/// The text names an internal path anywhere (the desktop matches the path
/// as text).
fn names_internal_path(text: &str) -> bool {
    text.contains(&format!("\"callAgentPath\":\"{INTERNAL_PATH_PREFIX}"))
}

fn is_internal_path(path: &str) -> bool {
    path.trim_start_matches('/')
        .starts_with(INTERNAL_PATH_PREFIX)
}

/// [`is_internal_call_event`] for an event already parsed.
fn is_internal_value(text: &str, v: &serde_json::Value) -> bool {
    names_internal_path(text)
        || v.get("callAgentPath")
            .and_then(|p| p.as_str())
            .is_some_and(is_internal_path)
}

/// A pushed call event that would pass for one of OST's own: its
/// `callAgentPath` (top level, as `data_frame_call` builds it or a `5:`
/// frame carries it) is under `ost/`, or the text names such a path
/// anywhere (the desktop matches the path as text).
pub(crate) fn is_internal_call_event(body: &str) -> bool {
    names_internal_path(body) || parse_json(body).is_some_and(|v| is_internal_value(body, &v))
}

/// A `5:` frame's call event, unwrapped ([`unwrap_call_payload`]), and
/// whether it is on one of OST's own paths.
fn socket_call_event(json: &str) -> (String, bool) {
    let Some(v) = parse_json(json) else {
        return (json.to_string(), names_internal_path(json));
    };
    match unwrap_call_value(&v) {
        Some(inner) => {
            let internal = is_internal_call_event(&inner);
            (inner, internal)
        }
        None => (json.to_string(), is_internal_value(json, &v)),
    }
}

/// The pushed chat-service event JSON a data frame carries. Only
/// chat-service events (`resourceType` / `resource` / `eventMessages`) are
/// returned; anything else is None.
pub(crate) fn data_frame_event(data: &DataFrame) -> Option<String> {
    chat_event_in(data.json.as_ref()?, data.body.as_deref()?, 0)
}

/// A calendar change pushed to Teams' `/tpsUpdate` listener (its CDL
/// worker's DesktopCalendar and TPS sync engines): `…/tpsUpdate/calendar`
/// with a `CalendarScenario` body, e.g. `{"eventType":"CalendarScenario",
/// "rawPayload":"{\"ActionType\":\"Create\",…,\"EventInfo\":{…}}"}`
/// (seen on OST's socket and Teams' for OST Test 2, 2026-12-09: Create,
/// Update and Delete, about 1.5 s after the change). The body, as is.
pub(crate) fn calendar_push(data: &DataFrame) -> Option<String> {
    let path = data.url.split('?').next().unwrap_or_default();
    if !path.contains("/tpsUpdate/calendar") {
        return None;
    }
    let body = data.body.as_deref()?;
    let kind = data
        .json
        .as_ref()
        .and_then(|j| j.get("eventType"))
        .and_then(|k| k.as_str())
        .unwrap_or_default();
    (kind == "CalendarScenario").then(|| body.to_string())
}

/// The call event a data frame carries (an invitation or another
/// call-controller callback, unwrapped), and whether it is on one of OST's
/// own paths.
pub(crate) fn data_frame_call(data: &DataFrame) -> Option<(String, bool)> {
    let body = data.body.as_deref()?;
    let url = data.url.as_str();
    // Callbacks we registered for a call (`…/callAgent/<ep>/<id>/call/end/`
    // and friends) carry call-state changes; tag them with their path.
    if let Some(i) = url.find("/callAgent/") {
        let path = url[i + "/callAgent/".len()..]
            .splitn(3, '/')
            .nth(2)
            .unwrap_or_default();
        // A placed call's callbacks carry its tag (`…/x<tag>/callAgent/…`).
        let tag = url[..i]
            .rsplit('/')
            .next()
            .and_then(|seg| seg.strip_prefix('x'))
            .filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_hexdigit()));
        // The body as its parsed value serializes (compact, keys sorted),
        // in the event's sorted key order: the desktop matches this text
        // (`"code":487` for a missed call), so whitespace in the pushed
        // body must not reach it. Serialized from the value parsed once,
        // not parsed again.
        let body_json = data
            .json
            .as_ref()
            .map_or_else(|| "null".to_string(), |v| v.to_string());
        let mut v = format!(
            "{{\"body\":{body_json},\"callAgentPath\":{}",
            serde_json::Value::from(path)
        );
        if let Some(t) = tag {
            v.push_str(&format!(",\"callTag\":\"{t}\""));
        }
        v.push('}');
        let internal = is_internal_path(path) || names_internal_path(&v);
        return Some((v, internal));
    }
    let json = data.json.as_ref();
    let is_call = url.contains("NGCallManagerWin")
        || body.contains("\"callInvitation\"")
        || json.is_some_and(is_call_controller_event);
    if !is_call {
        return None;
    }
    Some(match json {
        Some(v) => match unwrap_call_value(v) {
            Some(inner) => {
                let internal = is_internal_call_event(&inner);
                (inner, internal)
            }
            None => (body.to_string(), is_internal_value(body, v)),
        },
        None => (body.to_string(), names_internal_path(body)),
    })
}

/// A call controller's wrapped notification (`{evt, gp}` or `{evt, cp}`):
/// how an incoming call reaches a personal account's calling socket (posted
/// to the socket's own path, `…/v4/f/<id>/`, for its `SkypeSpacesWeb`
/// registration; captured from Teams for personal use 2026-11-28).
fn is_call_controller_event(v: &serde_json::Value) -> bool {
    v.get("evt").is_some_and(|e| e.is_u64())
        && (v.get("gp").is_some_and(|p| p.is_string())
            || v.get("cp").is_some_and(|p| p.is_string()))
}

/// Call-controller events wrap the notification as `{callId, callerId,
/// evt, cp}` with `cp` = base64 + gzip JSON (or `gp` = base64 JSON).
/// Return the inner notification, or the input unchanged.
pub fn unwrap_call_payload(json: &str) -> String {
    parse_json(json)
        .and_then(|v| unwrap_call_value(&v))
        .unwrap_or_else(|| json.to_string())
}

/// [`unwrap_call_payload`] for an event already parsed: the inner
/// notification, if it is wrapped.
fn unwrap_call_value(v: &serde_json::Value) -> Option<String> {
    if let Some(cp) = v.get("cp").and_then(|c| c.as_str())
        && let Some(inner) = gunzip_base64(cp)
    {
        return Some(inner);
    }
    let gp = v.get("gp").and_then(|c| c.as_str())?;
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(gp.trim())
        .ok()
        .and_then(|raw| String::from_utf8(raw).ok())
}

/// The body the Teams client returns in its Trouter reply to a pushed
/// call acceptance (its "synchronous Trouter response"). The Call
/// Controller waits for this acknowledgement in the reply itself and ends
/// the call with 408/10056 after 30 s without it, even when the same
/// acknowledgement is also POSTed to the acceptance's link.
pub(crate) fn sync_reply(data: &DataFrame) -> Option<(u16, String)> {
    if let Some(ack) = better_together_ack(data) {
        return Some(ack);
    }
    sync_reply_body(data).map(|b| (200, b))
}

/// A message to one of our room remote session links (SlimCore's
/// session callbacks): its path and JSON body.
fn room_remote_frame(data: &DataFrame) -> Option<(String, serde_json::Value)> {
    let body = data.body.as_deref()?;
    let url = data.url.as_str();
    let ours = crate::api::room_remote::is_session_path(url)
        || (crate::api::better_together::is_trouter_url(url)
            && crate::api::room_remote::is_session_message(body));
    if !ours {
        return None;
    }
    let body = data
        .json
        .clone()
        .unwrap_or_else(|| serde_json::Value::String(body.to_string()));
    Some((url.to_string(), body))
}

/// Teams' acknowledgement of a Better Together command, sent in the
/// Trouter reply (SlimCore's sendIncomingCommandResponse).
fn better_together_ack(data: &DataFrame) -> Option<(u16, String)> {
    let body = data.body.as_deref()?;
    let url = data.url.as_str();
    if crate::api::room_remote::is_session_path(url)
        || (crate::api::better_together::is_trouter_url(url)
            && crate::api::room_remote::is_session_message(body))
    {
        return Some(crate::api::room_remote::acknowledgement(url, body));
    }
    if !crate::api::better_together::is_trouter_url(url) {
        return None;
    }
    let own = Some(registrar::calling_registration_id().to_string());
    Some(crate::api::better_together::acknowledgement(
        body,
        own.as_deref(),
    ))
}

pub(crate) fn sync_reply_body(data: &DataFrame) -> Option<String> {
    let url = data.url.as_str();
    if !url.trim_end_matches('/').ends_with("call/acceptance") {
        return None;
    }
    data.json.as_ref()?.get("callAcceptance")?;
    let endpoint_id = url.split("/callAgent/").nth(1)?.split('/').next()?;
    let (surl, _) = current_endpoint()?;
    Some(acceptance_ack_body(&tagged_base(&surl, url), endpoint_id).to_string())
}

/// The callback base a pushed request came to: ours, plus the call's own
/// tag segment (`…/x<tag>/callAgent/…`) when it has one, so the links we
/// hand back reach that call (as Teams' acknowledgement links share its
/// callbacks' base).
fn tagged_base(surl: &str, url: &str) -> String {
    let before = url.split("/callAgent/").next().unwrap_or_default();
    let tag = before.rsplit('/').next().filter(|s| {
        s.len() > 1 && s.starts_with('x') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
    });
    match tag {
        Some(t) => format!("{}/{t}/", surl.trim_end_matches('/')),
        None => surl.to_string(),
    }
}

/// `callAcceptanceAcknowledgement` with the links Teams sends back.
pub(crate) fn acceptance_ack_body(surl: &str, endpoint_id: &str) -> serde_json::Value {
    let tc = |path: &str| crate::calling::signaling::trouter_callback(surl, endpoint_id, path);
    serde_json::json!({
        "callAcceptanceAcknowledgement": {
            "links": {
                "mediaRenegotiation": tc("call/mediaRenegotiation/"),
                "transfer": tc("call/transfer/"),
                "replacement": tc("call/replacement/"),
                "balanceUpdate": tc("call/balanceUpdate/"),
                "retargetCompletion": tc("call/retargetCompletion/"),
                "controlVideoStreaming": tc("call/controlVideoStreaming/"),
                "updateMediaDescriptions": tc("call/updateMediaDescriptions")
            }
        }
    })
}

/// How many `cp` / `gp` wrappers a pushed chat event may come in (Teams
/// wraps once; more is a payload built to nest).
const MAX_WRAPPING: usize = 2;

fn chat_event_json(text: &str) -> Option<String> {
    chat_event_json_at(text, 0)
}

fn chat_event_json_at(text: &str, depth: usize) -> Option<String> {
    chat_event_in(&parse_json(text)?, text, depth)
}

/// The chat-service event in `text` (already parsed as `v`), unwrapping
/// `cp` / `gp` wrappers up to [`MAX_WRAPPING`] deep.
fn chat_event_in(v: &serde_json::Value, text: &str, depth: usize) -> Option<String> {
    // Wrapped payloads (as the Teams clients unwrap them): `cp` = base64 +
    // gzip JSON, `gp` = base64 JSON.
    if let Some(cp) = v.get("cp").and_then(|c| c.as_str()) {
        if depth >= MAX_WRAPPING {
            return None;
        }
        return gunzip_base64(cp).and_then(|t| chat_event_json_at(&t, depth + 1));
    }
    if let Some(gp) = v.get("gp").and_then(|c| c.as_str()) {
        if depth >= MAX_WRAPPING {
            return None;
        }
        use base64::Engine;
        let raw = base64::engine::general_purpose::STANDARD
            .decode(gp.trim())
            .ok()?;
        return chat_event_json_at(&String::from_utf8(raw).ok()?, depth + 1);
    }
    let is_chat = v.as_object()?.keys().any(|k| {
        k.eq_ignore_ascii_case("resourceType")
            || k.eq_ignore_ascii_case("resource")
            || k.eq_ignore_ascii_case("eventMessages")
    });
    is_chat.then(|| text.to_string())
}

/// The most a gzipped push may inflate to. Teams' largest pushes (a big
/// meeting's roster) are a few hundred kilobytes; a small gzip stream can
/// inflate to gigabytes.
const MAX_GUNZIPPED: u64 = 16 * 1024 * 1024;

fn gunzip_base64(body: &str) -> Option<String> {
    use base64::Engine;
    use std::io::Read;
    #[cfg(test)]
    test_counts::GUNZIPS.with(|c| c.set(c.get() + 1));
    let raw = base64::engine::general_purpose::STANDARD
        .decode(body.trim())
        .ok()?;
    let mut out = String::new();
    // One byte past the cap tells a payload that fits from one cut short.
    flate2::read::GzDecoder::new(&raw[..])
        .take(MAX_GUNZIPPED + 1)
        .read_to_string(&mut out)
        .ok()?;
    if out.len() as u64 > MAX_GUNZIPPED {
        tracing::warn!("dropped a push that inflates past {MAX_GUNZIPPED} bytes");
        return None;
    }
    Some(out)
}

/// Handle a call event from Trouter: print the invitation and auto-answer
/// (the CLI's test mode). The call stays up, logging media statistics,
/// until the process exits.
async fn handle_call_event(json_str: &str, http: &reqwest::Client, skype_token: &str) {
    let Some(call) = calling::incoming::IncomingCall::parse(json_str) else {
        tracing::debug!("Call event is not an invitation");
        return;
    };
    println!(
        "  Incoming call from: {} ({})",
        call.caller_name(),
        call.caller_id().as_deref().unwrap_or("?")
    );
    if let Some(id) = call.call_id() {
        println!("  Call ID: {}", id);
    }
    let video = call.has_video();
    println!("  Auto-answering call (video: {video})...");
    match calling::incoming::answer(http, skype_token, call, video, true).await {
        Ok(active) => {
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    if let Some(s) = active.audio_stats().await {
                        tracing::info!(
                            "Audio stats: sent={}, recv={} ({} bytes)",
                            s.packets_sent,
                            s.packets_received,
                            s.bytes_received
                        );
                    }
                    if let Some(v) = active.video_stats().await {
                        tracing::info!(
                            "Video stats: sent={} pkts/{} frames, recv={} pkts/{} frames",
                            v.packets_sent,
                            v.frames_sent,
                            v.packets_received,
                            v.frames_received
                        );
                    }
                }
            });
        }
        Err(e) => tracing::warn!("Failed to answer call: {:#}", e),
    }
}

/// Send Teams' `user.activity` report (`active` unless the machine is
/// locked) asking for an ack; the id and send time to wait on.
async fn report_activity(
    ws: &mut websocket::TrouterSocket,
    cv_base: &str,
    locked: bool,
    msg_id: &mut u32,
    cv_n: &mut u32,
) -> Option<(u32, Instant)> {
    *msg_id += 1;
    *cv_n += 1;
    let activity = serde_json::json!({
        "name": "user.activity",
        "args": [{"state": if locked { "inactive" } else { "active" }, "cv": format!("{cv_base}.0.{cv_n}")}],
    });
    match ws.send_text(&format!("5:{}+::{}", msg_id, activity)).await {
        Ok(()) => Some((*msg_id, Instant::now())),
        Err(e) => {
            tracing::warn!("user.activity send failed: {:#}", e);
            None
        }
    }
}

/// The frame decoders as the socket feeds them, for the fuzzers in `fuzz/`
/// only (the `fuzzing` feature; never in a normal build).
#[cfg(feature = "fuzzing")]
#[cfg_attr(ost_coverage, coverage(off))]
#[doc(hidden)]
pub mod fuzzing {
    /// One text frame from the socket: the `3:::` data frame decoded once
    /// (`DataFrame::parse`: the body, its gzip and base64 layers), then
    /// what each handler reads from it.
    pub fn frame(text: &str) {
        let frame = super::websocket::Frame::new(text.to_string());
        if let Some(d) = &frame.data {
            let _ = super::data_frame_event(d);
            let _ = super::data_frame_call(d);
            let _ = super::room_remote_frame(d);
            // sync_reply also names our calling registration, which writes
            // its id into the config folder the first time: left out.
            let _ = super::sync_reply_body(d);
        }
        let _ = super::is_internal_call_event(text);
    }

    /// A decoded body as the chat handler reads it (`cp`/`gp` wrappers).
    pub fn chat_event(text: &str) {
        let _ = super::chat_event_json(text);
    }

    /// A base64 + gzip body.
    pub fn gunzip(body: &str) {
        let _ = super::gunzip_base64(body);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod data_frame_tests {
    use super::acceptance_ack_body;
    use super::websocket::Frame;

    // The decoders as the socket feeds them: one data frame payload.
    fn data_frame_event(payload: &str) -> Option<String> {
        super::DataFrame::parse(payload).and_then(|d| super::data_frame_event(&d))
    }
    fn data_frame_call(payload: &str) -> Option<String> {
        super::DataFrame::parse(payload).and_then(|d| super::data_frame_call(&d).map(|(b, _)| b))
    }
    fn sync_reply_body(frame: &str) -> Option<String> {
        super::DataFrame::parse(frame.strip_prefix("3:::")?)
            .and_then(|d| super::sync_reply_body(&d))
    }

    fn frame(body: &str, headers: serde_json::Value) -> String {
        serde_json::json!({"id": 7, "method": "POST", "url": "/v4/f/x/messaging",
            "headers": headers, "body": body})
        .to_string()
    }

    #[test]
    fn data_frame_plain_chat_event_is_published() {
        let ev = r#"{"resourceType":"NewMessage","resource":{"id":"1","clientmessageid":"9"}}"#;
        let got = data_frame_event(&frame(ev, serde_json::json!({}))).unwrap();
        assert_eq!(got, ev);
    }

    #[test]
    fn data_frame_gzip_body_is_decoded() {
        use base64::Engine;
        use std::io::Write;
        let ev = r#"{"eventMessages":[{"resourceType":"NewMessage","resource":{"id":"2"}}]}"#;
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(ev.as_bytes()).unwrap();
        let b64 = base64::engine::general_purpose::STANDARD.encode(enc.finish().unwrap());
        let hdr = serde_json::json!({"X-Microsoft-Skype-Content-Encoding": "gzip"});
        assert_eq!(data_frame_event(&frame(&b64, hdr)).as_deref(), Some(ev));
        // Header missing: the base64+gzip fallback still decodes.
        assert_eq!(
            data_frame_event(&frame(&b64, serde_json::json!({}))).as_deref(),
            Some(ev)
        );
    }

    #[test]
    fn data_frame_body_under_data_or_as_object() {
        let ev = r#"{"resourceType":"NewMessage","resource":{"id":"3"}}"#;
        let nested = serde_json::json!({"id": 9, "data": {"body": ev}}).to_string();
        assert_eq!(data_frame_event(&nested).as_deref(), Some(ev));
        let obj = serde_json::json!({"id": 9, "body": {"resourceType": "NewMessage"}}).to_string();
        assert!(data_frame_event(&obj).unwrap().contains("NewMessage"));
    }

    #[test]
    fn data_frame_cp_and_gp_wrappers_are_unwrapped() {
        use base64::Engine;
        use std::io::Write;
        let ev = r#"{"type":"EventMessage","resourceType":"NewMessage","resource":{"id":"4"}}"#;
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(ev.as_bytes()).unwrap();
        let cp = base64::engine::general_purpose::STANDARD.encode(enc.finish().unwrap());
        let body = serde_json::json!({"cp": cp}).to_string();
        assert_eq!(
            data_frame_event(&frame(&body, serde_json::json!({}))).as_deref(),
            Some(ev)
        );
        let gp = base64::engine::general_purpose::STANDARD.encode(ev);
        let body = serde_json::json!({"gp": gp}).to_string();
        assert_eq!(
            data_frame_event(&frame(&body, serde_json::json!({}))).as_deref(),
            Some(ev)
        );
    }

    #[test]
    fn data_frame_non_chat_payloads_are_skipped() {
        assert!(
            data_frame_event(&frame(r#"{"callNotification":{}}"#, serde_json::json!({}))).is_none()
        );
        assert!(data_frame_event("not json").is_none());
        assert!(data_frame_event(r#"{"id":1,"status":200}"#).is_none());
    }

    #[test]
    fn acceptance_ack_links_point_back_at_us() {
        let b = acceptance_ack_body("https://t.example/v4/f/abc/", "ep-1");
        let link = b
            .pointer("/callAcceptanceAcknowledgement/links/mediaRenegotiation")
            .and_then(|l| l.as_str())
            .unwrap();
        assert!(link.starts_with("https://t.example/v4/f/abc/callAgent/ep-1/"));
        assert!(link.ends_with("/call/mediaRenegotiation/"));
        // A tagged call's acknowledgement links keep its tag.
        assert_eq!(
            super::tagged_base(
                "https://t.example/v4/f/abc/",
                "/v4/f/abc/x996a465debe3/callAgent/ep-1/h/call/acceptance/"
            ),
            "https://t.example/v4/f/abc/x996a465debe3/"
        );
        assert_eq!(
            super::tagged_base(
                "https://t.example/v4/f/abc/",
                "/v4/f/abc/callAgent/ep-1/h/call/acceptance/"
            ),
            "https://t.example/v4/f/abc/"
        );
        // Only call acceptances get a reply body.
        let other = r#"3:::{"id":3,"url":"/v4/f/abc/callAgent/ep-1/h/call/progress/","body":"{}"}"#;
        assert!(sync_reply_body(other).is_none());
    }

    #[test]
    fn data_frame_call_invitations_are_recognised() {
        let inv = r#"{"callInvitation":{"links":{"acceptance":"https://cc/a"}}}"#;
        let by_url = serde_json::json!({"id": 3, "method": "POST",
            "url": "/v4/f/x/NGCallManagerWin", "headers": {}, "body": inv})
        .to_string();
        assert_eq!(data_frame_call(&by_url).as_deref(), Some(inv));
        // A chat event is not a call.
        let chat = frame(r#"{"resourceType":"NewMessage"}"#, serde_json::json!({}));
        assert!(data_frame_call(&chat).is_none());
    }

    #[test]
    fn call_payload_cp_wrapper_is_unwrapped() {
        use super::unwrap_call_payload;
        use base64::Engine;
        use std::io::Write;
        let inv = r#"{"callInvitation":{"links":{"acceptance":"https://cc/a"}}}"#;
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(inv.as_bytes()).unwrap();
        let cp = base64::engine::general_purpose::STANDARD.encode(enc.finish().unwrap());
        let wrapped =
            serde_json::json!({"callId": "c", "callerId": "8:x", "evt": 107, "cp": cp}).to_string();
        assert_eq!(unwrap_call_payload(&wrapped), inv);
        assert_eq!(unwrap_call_payload(inv), inv);
    }

    #[test]
    fn a_placed_calls_callbacks_carry_its_tag() {
        let f = serde_json::json!({"id": 5, "method": "POST",
            "url": "/v4/f/abc/x0f3a9b2c4d5e/callAgent/ep-1/0a1b2c3d/conversation/conversationEnd/", "headers": {},
            "body": r#"{"code":0,"subCode":5012}"#})
        .to_string();
        let v: serde_json::Value = serde_json::from_str(&data_frame_call(&f).unwrap()).unwrap();
        assert_eq!(v["callAgentPath"], "conversation/conversationEnd/");
        assert_eq!(v["callTag"], "0f3a9b2c4d5e");
        // Untagged callbacks (answered calls) have none.
        let g = serde_json::json!({"id": 6, "method": "POST",
            "url": "/v4/f/abc/callAgent/ep-1/0a1b2c3d/call/end/", "headers": {}, "body": "{}"})
        .to_string();
        let w: serde_json::Value = serde_json::from_str(&data_frame_call(&g).unwrap()).unwrap();
        assert!(w.get("callTag").is_none());
    }

    #[test]
    fn call_agent_callbacks_are_tagged_with_their_path() {
        let f = serde_json::json!({"id": 4, "method": "POST",
            "url": "/v4/f/abc/callAgent/ep-1/0a1b2c3d/call/end/", "headers": {},
            "body": r#"{"callEnd":{"code":0}}"#})
        .to_string();
        let v: serde_json::Value = serde_json::from_str(&data_frame_call(&f).unwrap()).unwrap();
        assert_eq!(v["callAgentPath"], "call/end/");
        assert_eq!(v["body"]["callEnd"]["code"], 0);
    }

    /// The desktop matches a callback's text (`"code":487` is a missed
    /// call), so the event is the normalized JSON it always was, whatever
    /// whitespace the pushed body had.
    #[test]
    fn call_agent_callbacks_are_normalized_json() {
        let body = "{ \"callEnd\" : { \"code\": 487,\n \"subCode\": 0 } }";
        let f = serde_json::json!({"id": 4, "method": "POST",
            "url": "/v4/f/abc/x0f3a/callAgent/ep-1/0a1b2c3d/call/end/", "headers": {},
            "body": body})
        .to_string();
        let got = data_frame_call(&f).unwrap();
        assert!(got.contains("\"code\":487"), "{got}");
        let parsed: serde_json::Value = serde_json::from_str(body).unwrap();
        let before = serde_json::json!({
            "callAgentPath": "call/end/", "body": parsed, "callTag": "0f3a"
        })
        .to_string();
        assert_eq!(got, before);
    }

    /// A push on one of OST's own event paths (`ost/controlInput/`, which
    /// the desktop plays as keys and clicks) never reaches the event hub;
    /// a real callback does.
    #[tokio::test]
    async fn pushes_on_internal_paths_are_dropped() {
        let marker = uuid::Uuid::new_v4().to_string();
        let opts = super::ListenOptions {
            console: false,
            auto_answer: false,
            better_together: false,
        };
        let http = reqwest::Client::new();
        let data = |url: &str, body: serde_json::Value| {
            format!(
                "3:::{}",
                serde_json::json!({"id": 7, "method": "POST", "url": url, "headers": {}, "body": body.to_string()})
            )
        };
        let frames = [
            // A data frame posted to …/callAgent/<ep>/<id>/ost/controlInput/.
            data(
                "/v4/f/abc/callAgent/ep-1/0a1b2c3d/ost/controlInput/",
                serde_json::json!({"bytes": [0, 65, 0], "m": marker}),
            ),
            // The same under a placed call's tag.
            data(
                "/v4/f/abc/x0f3a/callAgent/ep-1/0a1b2c3d/ost/screenControl/",
                serde_json::json!({"type": "changed", "m": marker}),
            ),
            // A real path whose body names an internal one (the desktop
            // matches the path as text).
            data(
                "/v4/f/abc/callAgent/ep-1/0a1b2c3d/call/end/",
                serde_json::json!({"x": {"callAgentPath": "ost/controlInput/", "body": {"bytes": [0, 65, 0]}}, "m": marker}),
            ),
            // A socket.io event carrying the path at its top level.
            format!(
                "5:::{}",
                serde_json::json!({"callAgentPath": "ost/controlInput/", "body": {"bytes": [0, 65, 0]}, "via": "NGCallManagerWin", "m": marker})
            ),
            format!(
                "5:::{}",
                serde_json::json!({"callAgentPath": "/ost/transcript/", "via": "NGCallManagerWin", "m": marker})
            ),
        ];
        let mut rx = crate::event_hub::subscribe();
        for f in &frames {
            super::handle_frame(&Frame::new(f.clone()), &http, "tok", opts).await;
        }
        let real = data(
            "/v4/f/abc/callAgent/ep-1/0a1b2c3d/call/end/",
            serde_json::json!({"callEnd": {"code": 0}, "m": marker}),
        );
        super::handle_frame(&Frame::new(real), &http, "tok", opts).await;
        let mut ours = Vec::new();
        loop {
            match rx.try_recv() {
                Ok(ev) if ev.json.contains(&marker) => ours.push(ev.json),
                Ok(_) | Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) => {}
                Err(_) => break,
            }
        }
        assert_eq!(ours.len(), 1, "{ours:?}");
        assert!(ours[0].contains("\"callAgentPath\":\"call/end/\""));
    }

    #[test]
    fn internal_paths_are_recognized() {
        use super::is_internal_call_event;
        assert!(is_internal_call_event(
            r#"{"callAgentPath":"ost/controlInput/","body":{}}"#
        ));
        assert!(is_internal_call_event(
            r#"{ "callAgentPath" : "ost/rtt/" }"#
        ));
        assert!(!is_internal_call_event(
            r#"{"callAgentPath":"call/end/","body":{"text":"ost/x"}}"#
        ));
        assert!(!is_internal_call_event(r#"{"callInvitation":{}}"#));
    }

    fn gzip_base64(text: &[u8]) -> String {
        use base64::Engine;
        use std::io::Write;
        let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        z.write_all(text).unwrap();
        base64::engine::general_purpose::STANDARD.encode(z.finish().unwrap())
    }

    #[test]
    fn gunzip_is_capped() {
        assert_eq!(
            super::gunzip_base64(&gzip_base64(b"{\"a\":1}")).as_deref(),
            Some("{\"a\":1}")
        );
        let fits = vec![b' '; super::MAX_GUNZIPPED as usize];
        assert_eq!(
            super::gunzip_base64(&gzip_base64(&fits)).map(|s| s.len()),
            Some(fits.len())
        );
        let bomb = vec![b' '; super::MAX_GUNZIPPED as usize + 1];
        assert!(super::gunzip_base64(&gzip_base64(&bomb)).is_none());
    }

    #[test]
    fn chat_event_wrapping_is_depth_limited() {
        use base64::Engine;
        let gp = |inner: &str| {
            serde_json::json!({"gp": base64::engine::general_purpose::STANDARD.encode(inner)})
                .to_string()
        };
        let cp = |inner: &str| serde_json::json!({"cp": gzip_base64(inner.as_bytes())}).to_string();
        let ev = r#"{"resourceType":"NewMessage","resource":{}}"#;
        assert_eq!(super::chat_event_json(ev).as_deref(), Some(ev));
        assert_eq!(super::chat_event_json(&gp(ev)).as_deref(), Some(ev));
        assert_eq!(super::chat_event_json(&cp(ev)).as_deref(), Some(ev));
        assert_eq!(super::chat_event_json(&gp(&cp(ev))).as_deref(), Some(ev));
        assert!(super::chat_event_json(&gp(&gp(&gp(ev)))).is_none());
        assert!(super::chat_event_json(&cp(&cp(&cp(ev)))).is_none());
    }

    fn reset_counts() {
        super::test_counts::PARSES.with(|c| c.set(0));
        super::test_counts::GUNZIPS.with(|c| c.set(0));
    }

    fn counts() -> (usize, usize) {
        (
            super::test_counts::PARSES.with(|c| c.get()),
            super::test_counts::GUNZIPS.with(|c| c.get()),
        )
    }

    /// A pushed data frame is parsed once and inflated once on its way in
    /// (the socket's reply, then every handler): its payload and its
    /// gzipped body, one JSON parse each, for a chat push and a call
    /// callback alike. The socket still answers the request.
    #[tokio::test]
    async fn a_data_frame_is_parsed_once() {
        use futures::{SinkExt, StreamExt};
        use tokio_tungstenite::tungstenite::Message;
        let marker = uuid::Uuid::new_v4().to_string();
        let gzip = serde_json::json!({"X-Microsoft-Skype-Content-Encoding": "gzip"});
        let chat = serde_json::json!({"id": 41, "method": "POST", "url": "/v4/f/abc/messaging",
            "headers": gzip, "body": gzip_base64(serde_json::json!({"eventMessages": [
                {"resourceType": "NewMessage", "resource": {"id": "1", "content": marker}}
            ]}).to_string().as_bytes())});
        let call = serde_json::json!({"id": 42, "method": "POST",
            "url": "/v4/f/abc/callAgent/ep-1/0a1b2c3d/call/rosterUpdate/",
            "headers": gzip, "body": gzip_base64(serde_json::json!({
                "participants": [{"id": "8:orgid:a"}], "m": marker
            }).to_string().as_bytes())});
        let frames = [format!("3:::{chat}"), format!("3:::{call}")];
        let (replies_tx, mut replies) = tokio::sync::mpsc::unbounded_channel();
        let to_send = frames.clone();
        let url = super::websocket::tests::local_server(move |mut ws| async move {
            for f in to_send {
                ws.send(Message::text(f)).await.unwrap();
                if let Some(Ok(Message::Text(reply))) = ws.next().await {
                    let _ = replies_tx.send(reply.to_string());
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        })
        .await;
        let mut sock = super::websocket::tests::connect_local(&url).await;
        let mut rx = crate::event_hub::subscribe();
        let http = reqwest::Client::new();
        let opts = super::ListenOptions {
            console: false,
            auto_answer: false,
            better_together: false,
        };
        for id in [41, 42] {
            reset_counts();
            let frame = sock.recv().await.unwrap().unwrap();
            super::handle_frame(&frame, &http, "tok", opts).await;
            assert_eq!(counts(), (2, 1), "frame {id}: (JSON parses, gunzips)");
            assert_eq!(
                replies.recv().await.unwrap(),
                format!("3:::{{\"id\":{id},\"status\":200}}")
            );
        }
        let mut got = Vec::new();
        loop {
            match rx.try_recv() {
                Ok(ev) if ev.json.contains(&marker) => got.push(ev),
                Ok(_) | Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) => {}
                Err(_) => break,
            }
        }
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(got[0].kind, crate::event_hub::EventKind::Chat);
        assert_eq!(got[1].kind, crate::event_hub::EventKind::Call);
        let call: serde_json::Value = serde_json::from_str(&got[1].json).unwrap();
        assert_eq!(call["callAgentPath"], "call/rosterUpdate/");
        assert_eq!(call["body"]["m"], marker.as_str());
    }

    #[test]
    fn activity_acks_match_their_own_id_only() {
        assert!(super::is_ack_of("6:::1", 1));
        assert!(super::is_ack_of("6:::1+[{\"ok\":true}]", 1));
        assert!(!super::is_ack_of("6:::10+[]", 1));
        assert!(!super::is_ack_of("6:::12", 1));
        assert!(!super::is_ack_of("5:1+::{}", 1));
        assert!(super::is_ack_of("6:::10+[]", 10));
    }

    /// A session's endpoints are withdrawn when it ends, but never a newer
    /// session's.
    #[test]
    fn endpoints_are_withdrawn_with_their_session() {
        let _endpoints = super::net_tests::ENDPOINTS.blocking_lock();
        // (The real endpoint, even where a test before on this thread set none.)
        crate::trouter::test_endpoint::use_real();
        let ep = |n: &str| Some((format!("https://t.example/v4/f/{n}/"), format!("epid-{n}")));
        let current = || super::current_endpoint();
        let bt = || {
            super::BETTER_TOGETHER
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
        };
        let first = super::PublishedEndpoints::publish(ep("a"), ep("a"));
        assert_eq!(current(), ep("a"));
        assert_eq!(bt(), ep("a"));
        drop(first);
        assert_eq!(current(), None);
        assert_eq!(bt(), None);
        // A reconnect published its own before the old session let go.
        let old = super::PublishedEndpoints::publish(ep("b"), None);
        let new = super::PublishedEndpoints::publish(ep("c"), None);
        drop(old);
        assert_eq!(current(), ep("c"));
        drop(new);
        assert_eq!(current(), None);
    }

    /// The registration a session starts with reports its failure (the
    /// session then ends and reconnects) instead of swallowing it: here a
    /// registrar the Skype token may not go to, so nothing is sent. (A
    /// registrar turning the registration down is the registrar module's
    /// `a_refused_registration_is_an_error`.)
    #[tokio::test]
    async fn a_failed_registration_reaches_the_session() {
        let (url, hits) = super::registrar::tests::http_server(201).await;
        let http = reqwest::Client::new();
        let surl = "https://t.example/v4/f/a/";
        let err = super::register_endpoint(&http, "tok", false, Some(&url), surl, "ep", false)
            .await
            .unwrap_err();
        assert!(format!("{err:#}").contains("registrar"), "{err:#}");
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 0);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod message_loss_tests {
    use super::{dropped_indicators, processed_message_loss};

    /// Trouter's loss report (as OST's socket gets it, 2026-12-15) and the
    /// acknowledgement Teams sends back for it.
    #[test]
    fn a_message_loss_is_read_and_acknowledged_as_teams_does() {
        let frame = r#"5:2::{"name":"trouter.message_loss","args":[{"droppedIndicators":[{"tag":"","etag":"2026-12-15T08:28:26.1003448Z"},{"tag":"messaging","etag":"2026-12-15T08:28:26.1004133Z"},{"tag":"tps","etag":"2026-12-15T08:28:26.1004500Z"}]}]}"#;
        let d = dropped_indicators(frame);
        assert_eq!(
            d.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(),
            ["", "messaging", "tps"]
        );
        assert_eq!(d[1].1, "2026-12-15T08:28:26.1004133Z");
        let ack = processed_message_loss(&d);
        let body: serde_json::Value =
            serde_json::from_str(ack.strip_prefix("5:::").unwrap()).unwrap();
        assert_eq!(body["name"], "trouter.processed_message_loss");
        assert_eq!(body["args"][0]["droppedIndicators"][1]["tag"], "messaging");
        assert_eq!(
            body["args"][0]["droppedIndicators"][1]["etag"],
            "2026-12-15T08:28:26.1004133Z"
        );
        // Nothing to read in a report without indicators, or another event.
        assert!(dropped_indicators(r#"5:9::{"name":"trouter.message_loss"}"#).is_empty());
        assert!(
            dropped_indicators(r#"5:1::{"name":"trouter.connected","args":[{"ttl":1}]}"#)
                .is_empty()
        );
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod rotation_tests {
    use super::rotation_waits_for;
    use crate::api::presence::CallState;

    /// The hourly rotation waits during a call (its pushes go to this
    /// session's address) and goes ahead otherwise.
    #[test]
    fn session_rotation_waits_for_a_call() {
        assert!(rotation_waits_for(CallState::InCall));
        assert!(rotation_waits_for(CallState::Presenting));
        assert!(!rotation_waits_for(CallState::NotInCall));
    }

    /// A registration is renewed with the stored token as it is then, not
    /// the one the session connected with (expired by then in a session a
    /// call held past its rotation), and a failed attempt is tried again.
    #[tokio::test(start_paused = true)]
    async fn re_registration_uses_the_current_token_and_tries_again() {
        let server = crate::test_support::MockServer::start();
        server.sign_in();
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let s = seen.clone();
        let r = super::renew_registration("connect-time".into(), move |t| {
            let s = s.clone();
            async move {
                let mut v = s.lock().unwrap();
                v.push(t);
                if v.len() < 2 {
                    anyhow::bail!("503")
                }
                Ok(())
            }
        })
        .await;
        assert!(r.is_ok());
        assert_eq!(*seen.lock().unwrap(), ["test-skype", "test-skype"]);
        // Every attempt failing ends in the last error.
        let r = super::renew_registration("connect-time".into(), |_| async {
            anyhow::bail!("refused")
        })
        .await;
        assert_eq!(r.unwrap_err().to_string(), "refused");
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod endpoint_wait_tests {
    //! A call placed before the push channel has connected waits for it
    //! (TASK-0803). Paused time: the waits pass at once.
    use super::{
        ENDPOINT_WAIT, PublishedEndpoints, current_endpoint, endpoint_for_call, test_endpoint,
        wait_for_endpoint,
    };
    use std::time::Duration;
    use tokio::time::{Instant, sleep};

    fn endpoint(n: &str) -> (String, String) {
        (format!("https://t.example/v4/f/{n}/"), format!("epid-{n}"))
    }

    /// Whether `d` has passed since `started`, and not much more (the
    /// timers' millisecond ticks).
    fn took(started: Instant, d: Duration) -> bool {
        let e = started.elapsed();
        e >= d && e < d + Duration::from_millis(5)
    }

    /// The wait ends as the socket publishes its endpoint (2 s after the
    /// call), with that endpoint; one already there comes at once.
    #[tokio::test(start_paused = true)]
    async fn the_wait_ends_when_the_socket_publishes_its_endpoint() {
        let _endpoints = super::net_tests::ENDPOINTS.lock().await;
        // (The real endpoint, even where a test before on this thread set none.)
        crate::trouter::test_endpoint::use_real();
        assert_eq!(current_endpoint(), None);
        let started = Instant::now();
        let socket = tokio::spawn(async {
            sleep(Duration::from_secs(2)).await;
            PublishedEndpoints::publish(Some(endpoint("a")), None)
        });
        assert_eq!(endpoint_for_call().await.unwrap(), endpoint("a"));
        assert!(took(started, Duration::from_secs(2)));
        assert_eq!(
            wait_for_endpoint(Duration::ZERO).await.unwrap(),
            endpoint("a")
        );
        drop(socket.await.unwrap());
        assert_eq!(current_endpoint(), None);
    }

    /// No push channel: the call fails once the wait is over, not before,
    /// and says why.
    #[tokio::test(start_paused = true)]
    async fn without_a_push_channel_the_wait_ends_in_an_error_after_its_time() {
        let _endpoints = super::net_tests::ENDPOINTS.lock().await;
        // (The real endpoint, even where a test before on this thread set none.)
        crate::trouter::test_endpoint::use_real();
        let started = Instant::now();
        let e = endpoint_for_call().await.unwrap_err();
        assert_eq!(e.to_string(), "Push channel didn't connect in time");
        assert!(took(started, ENDPOINT_WAIT));
        // A reconnect that published and withdrew its endpoint meanwhile
        // doesn't end the wait early.
        let started = Instant::now();
        let blip = tokio::spawn(async {
            sleep(Duration::from_secs(1)).await;
            drop(PublishedEndpoints::publish(Some(endpoint("b")), None));
        });
        assert!(wait_for_endpoint(Duration::from_secs(5)).await.is_err());
        assert!(took(started, Duration::from_secs(5)));
        blip.await.unwrap();
    }

    /// A test's endpoint for its thread ends the wait too, and a test may
    /// wait less than [`ENDPOINT_WAIT`].
    #[tokio::test(start_paused = true)]
    async fn a_threads_test_endpoint_ends_the_wait_and_tests_may_wait_less() {
        let _endpoints = super::net_tests::ENDPOINTS.lock().await;
        // (The real endpoint, even where a test before on this thread set none.)
        crate::trouter::test_endpoint::use_real();
        let started = Instant::now();
        let set = tokio::spawn(async {
            sleep(Duration::from_millis(300)).await;
            test_endpoint::set(Some(endpoint("t")));
        });
        assert_eq!(endpoint_for_call().await.unwrap(), endpoint("t"));
        assert!(took(started, Duration::from_millis(300)));
        set.await.unwrap();
        test_endpoint::set(None);
        test_endpoint::set_wait(Some(Duration::from_millis(50)));
        let started = Instant::now();
        assert!(endpoint_for_call().await.is_err());
        assert!(took(started, Duration::from_millis(50)));
        test_endpoint::set_wait(None);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod backoff_wait_tests {
    //! A socket waiting out its reconnect backoff connects again at once
    //! when asked (TASK-0944: the desktop's socket, started alongside the
    //! chat list's load, once the list is in). Paused time.
    use super::backoff_wait_on;
    use std::time::Duration;
    use tokio::sync::Notify;
    use tokio::time::Instant;

    fn never() -> std::future::Pending<()> {
        std::future::pending()
    }

    #[tokio::test(start_paused = true)]
    async fn a_backoff_is_cut_short_when_asked() {
        let now = std::sync::Arc::new(Notify::new());
        let started = Instant::now();
        let wait = tokio::spawn({
            let now = now.clone();
            async move { backoff_wait_on(&now, 64, &never, "test").await }
        });
        // (Asked once the wait is waiting: a notify_waiters before it is lost.)
        tokio::time::sleep(Duration::from_millis(100)).await;
        now.notify_waiters();
        assert!(!wait.await.unwrap(), "not a shutdown");
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "{:?}",
            started.elapsed()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn unasked_the_backoff_is_waited_out() {
        let now = Notify::new();
        let started = Instant::now();
        assert!(!backoff_wait_on(&now, 8, &never, "test").await);
        assert!(started.elapsed() >= Duration::from_secs(8));
    }

    // An ask with nothing waiting isn't kept for a later backoff: that one
    // is waited out (a socket that connected, or is connecting, isn't cut
    // short later by an old ask).
    #[tokio::test(start_paused = true)]
    async fn an_ask_before_the_backoff_is_not_kept() {
        let now = Notify::new();
        now.notify_waiters();
        let started = Instant::now();
        assert!(!backoff_wait_on(&now, 4, &never, "test").await);
        assert!(started.elapsed() >= Duration::from_secs(4));
    }

    #[tokio::test(start_paused = true)]
    async fn a_shutdown_ends_the_backoff() {
        let now = Notify::new();
        let stop = || tokio::time::sleep(Duration::from_secs(2));
        let started = Instant::now();
        assert!(backoff_wait_on(&now, 64, &stop, "test").await);
        assert!(started.elapsed() < Duration::from_secs(3));
    }
}

#[cfg(test)]
#[path = "mod_net_tests.rs"]
mod net_tests;
