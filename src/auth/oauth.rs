// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Sign-in (device code, or Teams on the web's browser sign-in) and the
//! Skype token exchange.

use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result};

use super::aad::{AadClient, DeviceCode, TokenSet};
use super::skype::{AuthzKind, exchange_skype_token};
use super::{AuthConfig, TokenStore};
use crate::config::Config;

/// Audience scopes, each paired with `offline_access` so a refresh token is kept.
const SKYPE_SCOPE: &str = "https://api.spaces.skype.com/.default offline_access";
const GRAPH_SCOPE: &str = "https://graph.microsoft.com/.default offline_access";
const IC3_SCOPE: &str = "https://ic3.teams.office.com/.default offline_access";
const RECORDER_SCOPE: &str = "4580fd1d-e5a3-4f56-9ad1-aab0e3bf8f76/.default offline_access";

/// Build the Azure AD client from an AuthConfig
fn build_client(auth_config: &AuthConfig) -> AadClient {
    AadClient::new(
        crate::auth::token_hosts::http_client(),
        auth_config.client_id,
        auth_config.tenant,
    )
    .with_origin(auth_config.origin)
}

/// The client the stored refresh token belongs to.
fn stored_client(config: &Config) -> AadClient {
    build_client(&AuthConfig::for_flow(config.auth_flow.as_deref()))
}

/// Mint a token for another audience from the refresh token.
async fn acquire_token(
    client: &AadClient,
    refresh_token_str: &str,
    scope: &str,
    what: &str,
) -> Result<(String, Option<u64>)> {
    let tokens = crate::net::timed(
        &format!("token minted for {what}"),
        client.refresh(refresh_token_str, scope),
    )
    .await
    .with_context(|| format!("Failed to acquire {what} token"))?;
    Ok((tokens.access_token, tokens.expires_in))
}

/// Acquire an IC3 token by exchanging the refresh token with IC3 scope.
async fn acquire_ic3_token(client: &AadClient, rt: &str) -> Result<(String, Option<u64>)> {
    acquire_token(client, rt, IC3_SCOPE, "IC3").await
}

/// Acquire a recorder service AAD token (audience: 4580fd1d-e5a3-4f56-9ad1-aab0e3bf8f76).
async fn acquire_recorder_token(client: &AadClient, rt: &str) -> Result<(String, Option<u64>)> {
    acquire_token(client, rt, RECORDER_SCOPE, "recorder").await
}

/// Acquire a Graph API token by exchanging the refresh token with Graph scope.
async fn acquire_graph_token(client: &AadClient, rt: &str) -> Result<(String, Option<u64>)> {
    acquire_token(client, rt, GRAPH_SCOPE, "Graph").await
}

/// Mint a short-lived access token for another audience from the stored
/// refresh token, without storing it (for services used now and then).
pub async fn access_token_for(scope: &str) -> Result<String> {
    Ok(access_token_expiring(scope).await?.0)
}

/// Tokens minted by [`access_token_expiring`], kept until they near expiry.
static MINTED: super::token_cache::TokenCache<String> = super::token_cache::TokenCache::new();

/// Tokens minted by [`brokered_tokens`] (the access and OpenID tokens).
static BROKERED: super::token_cache::TokenCache<(String, Option<String>)> =
    super::token_cache::TokenCache::new();

/// Forget every token minted from the stored sign-in (sign-out, a new
/// sign-in).
pub fn forget_minted() {
    MINTED.clear();
    BROKERED.clear();
}

/// Forget everything kept from the stored sign-in: minted tokens, the
/// broker's embedded-app tokens and Loop's, and what the API kept of the
/// account in memory (Teams free's picture cookie, the licence details,
/// the chat syncs' state, your apps for link previews).
fn forget_session_tokens() {
    super::broker::clear();
    forget_minted();
    crate::api::loop_page::clear();
    forget_account_caches();
}

/// What the API kept of the account in memory, process-wide: Teams free's
/// picture cookie, the licence details, the chat syncs' state and your
/// apps for link previews (they'd be another account's after a sign-in).
pub(crate) fn forget_account_caches() {
    // Tests sign in and out on many threads at once, and these caches
    // aren't per thread: only a test that asks for it clears them.
    #[cfg(any(test, feature = "test-support"))]
    if crate::config::test_config::isolated() && !CLEAR_ACCOUNT_CACHES.with(std::cell::Cell::get) {
        return;
    }
    crate::api::directory::forget_picture_cookie();
    crate::api::ecs::forget_fetched_license();
    crate::api::chat_sync::forget();
    crate::api::link_unfurl::forget_entitlements();
}

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    /// This test thread's sign-ins and sign-outs clear the account caches
    /// ([`forget_account_caches`]).
    pub(crate) static CLEAR_ACCOUNT_CACHES: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

/// Who a minted token is for: the profile, how it signed in (the client
/// the refresh token belongs to) and the account.
fn identity_key(config: &Config) -> String {
    let me = config.identity();
    let key = format!(
        "{}\n{}\n{}\n{}",
        crate::config::profile().unwrap_or_default(),
        config.auth_flow.as_deref().unwrap_or_default(),
        config.tenant_id().unwrap_or_default(),
        me.map(|m| m.mri.as_str()).unwrap_or_default(),
    );
    // Tests sign the same test account in on many threads at once, each
    // against its own server: each thread is its own "profile".
    #[cfg(any(test, feature = "test-support"))]
    let key = if crate::config::test_config::isolated() {
        format!("{key}\n{:?}", std::thread::current().id())
    } else {
        key
    };
    key
}

/// [`access_token_for`] with the token's lifetime in seconds (when Azure AD
/// gave one; for a kept token, what it has left), for callers that keep
/// it until it nears expiry. A token minted earlier for this scope and
/// account is reused until five minutes before it expires.
pub async fn access_token_expiring(scope: &str) -> Result<(String, Option<u64>)> {
    access_token_with(scope, false).await
}

/// [`access_token_expiring`], minting a new token even when one is kept
/// (the caller's service refused it, or an embedded page asked for a fresh
/// one, as Loop's `forceRefresh`); the new one replaces the kept one.
pub async fn access_token_fresh(scope: &str) -> Result<(String, Option<u64>)> {
    access_token_with(scope, true).await
}

async fn access_token_with(scope: &str, force: bool) -> Result<(String, Option<u64>)> {
    // (read before the config: a sign-out or new sign-in after it ends
    // this request's session)
    let started = SESSION.current();
    let config = Config::shared()?;
    let rt = config
        .get_refresh_token()
        .context("Not signed in (no refresh token)")?;
    let key = format!("{}\n{scope}", identity_key(&config));
    let personal = super::is_personal_flow(config.auth_flow.as_deref());
    MINTED
        .get(&key, force, || async {
            let full_scope = format!("{scope} offline_access");
            if personal {
                return mint_rotating(&full_scope, scope, started).await;
            }
            let client = stored_client(&config);
            acquire_token(&client, &rt, &full_scope, scope).await
        })
        .await
}

/// A personal account's token for another audience. Its refresh token
/// rotates with each use, so the mint runs in turn with the refreshes
/// ([`REFRESHING`]) from the refresh token stored now, and the new refresh
/// token is saved (review H3.1: it was dropped), unless the account signed
/// out meanwhile. `started`: the session the caller asked in; a request
/// queued behind a sign-out or another account's sign-in is refused, not
/// answered with the new account's token.
async fn mint_rotating(
    full_scope: &str,
    what: &str,
    started: u64,
) -> Result<(String, Option<u64>)> {
    let _one = REFRESHING.lock().await;
    anyhow::ensure!(
        SESSION.current() == started,
        "Signed out or signed in again before the {what} token was minted"
    );
    let mut config = Config::load()?;
    let client = stored_client(&config);
    let t = crate::net::timed(
        &format!("token minted for {what}"),
        mint_personal(&client, &mut config, full_scope),
    )
    .await
    .with_context(|| format!("Failed to acquire {what} token"))?;
    if t.refresh_token.is_some() {
        match SESSION.commit(started, || config.save()) {
            Ok(true) => {}
            Ok(false) => anyhow::bail!("Signed out while the {what} token was minted"),
            Err(e) => tracing::warn!("Couldn't keep the rotated refresh token: {e:#}"),
        }
    }
    Ok((t.access_token, t.expires_in))
}

/// Store the primary (Skype-audience) AAD tokens.
fn store_primary(config: &mut Config, tokens: &TokenSet) {
    config.set_access_token(tokens.access_token.clone(), tokens.expires_in);
    if let Some(rt) = &tokens.refresh_token {
        config.set_refresh_token(rt.clone());
        note_refresh_token_life(config, tokens);
    }
}

/// A browser sign-in's refresh token lasts this long from sign-in (a
/// single-page app's; Azure AD's `refresh_token_expires_in` says so too).
pub const BROWSER_SESSION_SECS: u64 = 24 * 3600;
/// The web view renews a browser sign-in this long before its refresh
/// token ends (TASK-0492): until then the HTTPS refresh-token grant renews
/// the tokens, as Teams on the web's MSAL.js does.
pub const RENEW_AHEAD_SECS: u64 = 3600;

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Keep when a new refresh token ends, as its response says (a refresh's
/// keeps the sign-in's end: redeeming doesn't extend it).
fn note_refresh_token_life(config: &mut Config, tokens: &TokenSet) {
    if let Some(left) = tokens.refresh_token_expires_in {
        config.refresh_token_ends = Some(now_secs().saturating_add(left));
    }
}

/// A browser sign-in's refresh token was just issued (a sign-in or a
/// silent renewal): it ends 24 hours from now unless its response said.
fn note_browser_sign_in(config: &mut Config, tokens: &TokenSet) {
    config.refresh_token_ends = Some(
        now_secs().saturating_add(
            tokens
                .refresh_token_expires_in
                .unwrap_or(BROWSER_SESSION_SECS),
        ),
    );
}

/// Whether the stored browser sign-in should be renewed in the web view
/// now: its refresh token ends within [`RENEW_AHEAD_SECS`], has ended, or
/// its end isn't known (a sign-in kept from before it was recorded).
/// False for a sign-in that doesn't renew in a browser.
pub fn browser_renewal_due() -> bool {
    let Ok(config) = Config::load() else {
        return false;
    };
    renewal_due_in(&config, now_secs())
}

/// Whether `config`'s browser sign-in is due its renewal at `now`. Also
/// once a refused refresh token signed it out (its sign-in method stays,
/// its end goes): the desktop's ten-minute check then still tries a silent
/// renewal, as after one whose page never answered (TASK-1123).
pub(crate) fn renewal_due_in(config: &Config, now: u64) -> bool {
    super::is_browser_flow(config.auth_flow.as_deref())
        && renewal_due(config.refresh_token_ends, now)
}

/// Whether the browser sign-in's renewal comes within `lead_secs` (it is
/// due, or will be by then): Qt WebEngine is loaded ahead of it, off the UI
/// thread (TASK-0492).
pub fn browser_renewal_due_within(lead_secs: u64) -> bool {
    let Ok(config) = Config::load() else {
        return false;
    };
    super::is_browser_flow(config.auth_flow.as_deref())
        && renewal_due(
            config.refresh_token_ends,
            now_secs().saturating_add(lead_secs),
        )
}

fn renewal_due(ends: Option<u64>, now: u64) -> bool {
    ends.is_none_or(|end| end <= now.saturating_add(RENEW_AHEAD_SECS))
}

/// One token refresh or sign-in at a time in this process: a personal
/// account's refresh token rotates with each use, and two refreshes racing
/// would each keep a different one.
static REFRESHING: Refreshes = Refreshes::new();

/// The stored sign-in was signed out because Azure AD refused its refresh
/// token (not by the user): [`take_sign_in_refused`].
static SIGN_IN_REFUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the stored sign-in ended because its refresh token was refused
/// since this was last asked (the app then tries a silent sign-in in the
/// web view before showing the sign-in page, TASK-0492).
pub fn take_sign_in_refused() -> bool {
    SIGN_IN_REFUSED.swap(false, Ordering::AcqRel)
}

/// The refresh lock, and a count of the refreshes it has run, so callers
/// that find a token refused at once share one refresh (review H3.2: each
/// ran a full one, one after the other).
struct Refreshes {
    lock: tokio::sync::Mutex<()>,
    done: AtomicU64,
}

impl Refreshes {
    const fn new() -> Self {
        Self {
            lock: tokio::sync::Mutex::const_new(()),
            done: AtomicU64::new(0),
        }
    }

    async fn lock(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.lock.lock().await
    }

    /// Count a refresh that renewed all the stored tokens.
    fn renewed(&self) {
        self.done.fetch_add(1, Ordering::SeqCst);
    }

    /// Run `refresh` with the lock held, unless a refresh finished while
    /// this caller waited for the lock: its tokens are this caller's too.
    /// A refresh that gives `Ok(true)` counts.
    async fn coalesced<F, Fut>(&self, refresh: F) -> Result<bool>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<bool>>,
    {
        let seen = self.done.load(Ordering::SeqCst);
        let _one = self.lock().await;
        if self.done.load(Ordering::SeqCst) != seen {
            tracing::debug!("token refresh shared with the one that just finished");
            return Ok(true);
        }
        let renewed = refresh().await;
        if matches!(renewed, Ok(true)) {
            self.renewed();
        }
        renewed
    }
}

/// The stored sign-in's session: a number that each sign-out and new
/// sign-in moves on, under a lock that is also held while a refresh saves
/// its tokens. A refresh (or a mint that rotates the refresh token) saves
/// only when the session is still the one it started in, so one that
/// finishes after Sign Out doesn't sign the account back in (review H3.3).
/// A plain lock, not [`REFRESHING`]: sign-out runs on the GUI thread and
/// mustn't wait for a refresh's network requests.
struct Session(std::sync::Mutex<u64>);

impl Session {
    const fn new() -> Self {
        Self(std::sync::Mutex::new(0))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, u64> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The session now. Read before the config a refresh starts from.
    fn current(&self) -> u64 {
        *self.lock()
    }

    /// Run `save` if the session is still `started`; `Ok(false)` without
    /// running it when the account signed out or signed in again since.
    fn commit(&self, started: u64, save: impl FnOnce() -> Result<()>) -> Result<bool> {
        let session = self.lock();
        if *session != started {
            tracing::info!("signed out during a token refresh: its tokens aren't kept");
            return Ok(false);
        }
        save()?;
        Ok(true)
    }

    /// Start a new session (sign-out, a new sign-in) and run `f` before
    /// any refresh of the old one can save.
    fn renew<T>(&self, f: impl FnOnce() -> Result<T>) -> Result<T> {
        let mut session = self.lock();
        *session = session.wrapping_add(1);
        f()
    }

    /// [`Session::renew`] only while the session is still `started` (a
    /// refresh that found the sign-in ended); `Ok(false)` otherwise.
    fn renew_if(&self, started: u64, f: impl FnOnce() -> Result<()>) -> Result<bool> {
        let mut session = self.lock();
        if *session != started {
            return Ok(false);
        }
        *session = session.wrapping_add(1);
        f()?;
        Ok(true)
    }
}

static SESSION: Session = Session::new();

/// Which of a personal account's tokens to renew.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Renew {
    /// All of them (sign-in, or an explicit refresh).
    All,
    /// Only those missing or about to expire, each on its own lifetime, as
    /// Teams on the web for personal use renews them: the Skype token
    /// lasts 8 hours (28,799 s), the middle tier's token as long, Graph's
    /// 1 hour.
    Expired,
}

/// Whether a stored token should be renewed now (missing, or less than
/// five minutes left).
fn lapsed(token: Option<super::StoredToken>) -> bool {
    token.is_none_or(|t| t.is_expired())
}

/// Which stored tokens [`refresh_expired`] would renew: (Skype, primary
/// access token, Graph).
fn lapsed_tokens(config: &Config) -> (bool, bool, bool) {
    (
        lapsed(config.get_skype_token()),
        lapsed(config.get_access_token()),
        lapsed(config.get_graph_token()),
    )
}

/// Whether the stored sign-in needs [`refresh_expired`]: a token it renews
/// is missing or about to expire. A work account's Skype token only
/// counts once it has one (a device-code sign-in can lack it).
pub fn needs_refresh(config: &Config) -> bool {
    let (skype, access, graph) = lapsed_tokens(config);
    let personal = super::is_personal_flow(config.auth_flow.as_deref());
    access
        || graph
        || if personal {
            skype
        } else {
            config.get_skype_token().is_some_and(|t| t.is_expired())
        }
}

/// Renew the stored tokens that are missing or about to expire. A
/// personal account renews each of its tokens on its own expiry (the
/// 8-hour Skype token from the consumer authz, the middle tier's token,
/// Graph's); a work account refreshes them all ([`refresh`]). Waits for a
/// refresh already running in this process and then only renews what is
/// still lapsed, under the same lock (review H3.2: a work account's
/// dropped it first, so each waiting caller refreshed again). `Ok(false)`
/// when there is no refresh token, or the account signed out meanwhile.
pub async fn refresh_expired() -> Result<bool> {
    let _one = REFRESHING.lock().await;
    let started = SESSION.current();
    let mut config = Config::load()?;
    if config.get_refresh_token().is_none() {
        return Ok(false);
    }
    if !needs_refresh(&config) {
        return Ok(true);
    }
    // A personal account renews only its lapsed tokens here: not the full
    // refresh a waiting `refresh()` asked for, so not shared with it.
    let full = !super::is_personal_flow(config.auth_flow.as_deref());
    let renewed = renew_locked(&mut config, started, Renew::Expired).await?;
    if renewed && full {
        REFRESHING.renewed();
    }
    Ok(renewed)
}

/// Refresh the AAD access token using a stored refresh_token, then
/// re-exchange for a Skype token. Returns Ok(true) if refresh succeeded.
/// Callers asking at once (each found a token refused) share one refresh:
/// one that finished while a caller waited is that caller's too.
/// `Ok(false)` when there is no refresh token, or the account signed out
/// meanwhile.
pub async fn refresh() -> Result<bool> {
    REFRESHING
        .coalesced(|| async {
            let started = SESSION.current();
            let mut config = Config::load()?;
            if config.get_refresh_token().is_none() {
                return Ok(false);
            }
            renew_locked(&mut config, started, Renew::All).await
        })
        .await
}

/// Renew the stored sign-in's tokens ([`REFRESHING`] held) and save them
/// if the session is still `started`.
///
/// - A refresh token Azure AD refuses (the session ended:
///   [`super::spa::needs_renewal`]) signs the profile out, as Teams asks to
///   sign in again then, instead of every caller retrying a dead token
///   (review H3.1).
/// - Any other failure still saves a personal account's rotated refresh
///   token (the one used is spent), and the tokens renewed before it.
async fn renew_locked(config: &mut Config, started: u64, renew: Renew) -> Result<bool> {
    let before = config.get_refresh_token();
    let client = stored_client(config);
    let result = if super::is_personal_flow(config.auth_flow.as_deref()) {
        if renew == Renew::All {
            tracing::info!("Refreshing the personal account's tokens...");
        }
        // (a middle tier or Graph token that couldn't be had is logged; the
        // services that need it say so)
        personal_tokens(&client, config, renew).await.map(|_| ())
    } else {
        work_tokens(&client, config).await
    };
    match result {
        Ok(()) => {
            let saved = SESSION.commit(started, || config.save())?;
            if saved {
                tracing::info!("Token refresh complete");
            }
            Ok(saved)
        }
        Err(e) if super::spa::needs_renewal(&e) => {
            if SESSION.renew_if(started, end_stored_sign_in)? {
                tracing::warn!("The sign-in ended (its refresh token was refused): signed out");
                SIGN_IN_REFUSED.store(true, Ordering::Release);
            }
            Err(e)
        }
        Err(e) => {
            if config.get_refresh_token() != before
                && let Err(se) = SESSION.commit(started, || config.save())
            {
                tracing::warn!("Couldn't keep the rotated refresh token: {se:#}");
            }
            Err(e)
        }
    }
}

/// A work account's tokens from its refresh token: the primary (Skype
/// audience) token, which must succeed, then the Skype token, Graph, IC3
/// and the recorder's, each logged when it can't be had.
async fn work_tokens(client: &AadClient, config: &mut Config) -> Result<()> {
    let refresh_token_str = config
        .get_refresh_token()
        .context("Not signed in (no refresh token)")?;

    tracing::info!("Refreshing AAD token...");

    let tokens = client
        .refresh(&refresh_token_str, SKYPE_SCOPE)
        .await
        .context("Failed to refresh AAD token")?;
    store_primary(config, &tokens);

    // Exchange for Skype token
    match exchange_skype_token(&tokens.access_token, false).await {
        Ok(x) => {
            config.set_skype_token(x.skype_token, x.expires_in);
            if let Some(gtms) = x.region_gtms {
                config.set_region_gtms(gtms);
            }
            if let Some(l) = x.license_details {
                config.set_license_details(l);
            }
            tracing::info!("Skype token refreshed");
        }
        Err(e) => {
            tracing::warn!("Skype token exchange failed during refresh: {:#}", e);
        }
    }

    // Acquire Graph API token (separate audience)
    let rt_for_graph = config.get_refresh_token().unwrap_or_default();
    if !rt_for_graph.is_empty() {
        match acquire_graph_token(client, &rt_for_graph).await {
            Ok((graph_tok, expires_in)) => {
                config.set_graph_token(graph_tok, expires_in);
                tracing::info!("Graph token acquired");
            }
            Err(e) => {
                tracing::warn!("Graph token acquisition failed: {:#}", e);
            }
        }
    }

    // Acquire IC3 token (for Trouter WebSocket auth)
    let rt_for_ic3 = config.get_refresh_token().unwrap_or_default();
    if !rt_for_ic3.is_empty() {
        match acquire_ic3_token(client, &rt_for_ic3).await {
            Ok((ic3_tok, expires_in)) => {
                config.set_ic3_token(ic3_tok, expires_in);
                tracing::info!("IC3 token acquired");
            }
            Err(e) => {
                tracing::warn!("IC3 token acquisition failed: {:#}", e);
            }
        }
    }

    // Acquire recorder service token (for call recording)
    let rt_for_recorder = config.get_refresh_token().unwrap_or_default();
    if !rt_for_recorder.is_empty() {
        match acquire_recorder_token(client, &rt_for_recorder).await {
            Ok((rec_tok, expires_in)) => {
                config.set_recorder_token(rec_tok, expires_in);
                tracing::info!("Recorder token acquired");
            }
            Err(e) => {
                tracing::warn!("Recorder token acquisition failed: {:#}", e);
            }
        }
    }
    Ok(())
}

/// Why `teams-cli login` won't start this device-code sign-in for this
/// profile. A work profile that uses OST desktop's browser sign-in (the
/// only one whose tokens broker embedded apps' tokens) is only switched to
/// a device code with `--device-code` (`device_code`). A personal
/// account's profile signs in again as a personal account (`--personal`),
/// and a work account's profile doesn't become a personal one: each
/// account has its own profile (`OST_PROFILE`).
fn device_code_refusal(
    auth_flow: Option<&str>,
    work_identity: bool,
    device_code: bool,
    personal: bool,
) -> Option<&'static str> {
    if personal {
        return (work_identity || auth_flow == Some(super::TEAMS_WEB_FLOW)).then_some(
            "This profile holds a work or school account. Sign the personal account in under its own profile:              OST_PROFILE=<name> teams-cli login --personal",
        );
    }
    if super::is_personal_flow(auth_flow) {
        return Some(
            "This profile holds a personal Microsoft account. Run `teams-cli login --personal` to sign it in again.",
        );
    }
    (auth_flow == Some(super::TEAMS_WEB_FLOW) && !device_code).then_some(
        "This profile signs in through OST desktop's browser sign-in, which the desktop's embedded apps need. \
         Run ost-desktop to sign in again, or run `teams-cli login --device-code` to switch this profile to a device-code sign-in.",
    )
}

/// Perform OAuth2 login flow. A profile that uses the browser sign-in is
/// only switched to the device code with `device_code`; `personal` signs
/// in a personal Microsoft account.
pub async fn login(force: bool, device_code: bool, personal: bool) -> Result<()> {
    {
        let config = Config::load()?;

        // Check for existing valid token
        if !force && let Some(token) = config.get_access_token() {
            let stored_personal = super::is_personal_flow(config.auth_flow.as_deref());
            if !token.is_expired() && !needs_refresh(&config) {
                // Check if any derived tokens are missing; if so, refresh to acquire them
                let missing_tokens = !stored_personal
                    && (config.get_recorder_token().is_none() || config.get_ic3_token().is_none());
                if missing_tokens && config.get_refresh_token().is_some() {
                    tracing::info!(
                        "AAD token valid but some derived tokens missing, refreshing..."
                    );
                    if let Ok(true) = refresh().await {
                        println!("Tokens refreshed (acquired missing derived tokens).");
                        return Ok(());
                    }
                }
                println!("Already logged in (AAD token valid). Use --force to re-authenticate.");
                return Ok(());
            }
            // Try refresh before falling through to device code
            if config.get_refresh_token().is_some() {
                tracing::info!("Tokens expired, attempting refresh...");
                match refresh_expired().await {
                    Ok(true) => {
                        println!("Token refreshed successfully.");
                        return Ok(());
                    }
                    Ok(false) => {}
                    Err(e) => {
                        tracing::warn!("Refresh failed, falling back to device code: {:#}", e);
                    }
                }
            }
        }
        let work_identity = config.identity().is_some_and(|i| !i.is_personal());
        if let Some(why) = device_code_refusal(
            config.auth_flow.as_deref(),
            work_identity,
            device_code,
            personal,
        ) {
            anyhow::bail!(why);
        }
    }

    let pending = if personal {
        begin_personal_sign_in().await?
    } else {
        begin_sign_in().await?
    };

    println!();
    println!("To sign in, visit: {}", pending.verification_uri());
    println!("Enter code:        {}", pending.user_code());
    println!();

    tracing::info!("Waiting for authentication...");
    let missing = finish_sign_in(pending).await?;
    if missing.is_empty() {
        println!("Login successful.");
    } else {
        for what in &missing {
            eprintln!("Warning: {what} token acquisition failed; some features may not work.");
        }
        println!(
            "Login partially successful (missing: {}).",
            missing.join(", ")
        );
    }
    Ok(())
}

/// A device-code sign-in waiting for the user to approve it in a browser.
pub struct PendingSignIn {
    client: AadClient,
    code: DeviceCode,
    /// A personal account's sign-in ([`begin_personal_sign_in`]).
    personal: bool,
}

impl PendingSignIn {
    /// The code the user types at the verification page.
    pub fn user_code(&self) -> &str {
        &self.code.user_code
    }

    /// The page where the user enters the code.
    pub fn verification_uri(&self) -> &str {
        &self.code.verification_uri
    }
}

/// Start a device-code sign-in. Show the user its code and page, then call
/// [`finish_sign_in`].
pub async fn begin_sign_in() -> Result<PendingSignIn> {
    let client = build_client(&AuthConfig::default());
    tracing::info!("Initiating device code flow...");
    let code = client
        .request_device_code(SKYPE_SCOPE)
        .await
        .context("Failed to request device code")?;
    Ok(PendingSignIn {
        client,
        code,
        personal: false,
    })
}

/// Start a personal account's device-code sign-in (`teams-cli login
/// --personal`), with Teams' native client for personal accounts (see
/// [`AuthConfig::teams_live_device`]). Microsoft's page for the code is
/// microsoft.com/link.
pub async fn begin_personal_sign_in() -> Result<PendingSignIn> {
    let config = AuthConfig::teams_live_device();
    let client = build_client(&config);
    tracing::info!("Initiating a personal account's device code flow...");
    let code = client
        .request_device_code(config.scope)
        .await
        .context("Failed to request device code")?;
    Ok(PendingSignIn {
        client,
        code,
        personal: true,
    })
}

/// Teams' broker for embedded apps (nested app authentication): a token
/// for `app_client_id` with `scope` (space-separated), asked by a page
/// served from `app_origin`, minted from the stored browser sign-in, as
/// Teams on the web answers an app's GetToken. The hub's refresh token is
/// left as it is.
pub async fn brokered_token(
    app_client_id: &str,
    app_origin: &str,
    scope: &str,
    claims: Option<&str>,
) -> Result<(String, Option<u64>)> {
    let tokens = brokered_tokens(app_client_id, app_origin, scope, claims).await?;
    Ok((tokens.access_token, tokens.expires_in))
}

/// [`brokered_token`] with the whole answer (the app's OpenID token too, for
/// the account Teams returns with it; never a refresh token). A token
/// minted earlier for this app, origin, scope, claims and account is
/// reused until five minutes before it expires (`expires_in` is then what
/// it has left).
pub async fn brokered_tokens(
    app_client_id: &str,
    app_origin: &str,
    scope: &str,
    claims: Option<&str>,
) -> Result<TokenSet> {
    brokered_tokens_with(app_client_id, app_origin, scope, claims, false).await
}

/// [`brokered_tokens`], minting a new token even when one is kept (an app
/// asked for a fresh one, `forceRefresh`).
pub async fn brokered_tokens_fresh(
    app_client_id: &str,
    app_origin: &str,
    scope: &str,
    claims: Option<&str>,
) -> Result<TokenSet> {
    brokered_tokens_with(app_client_id, app_origin, scope, claims, true).await
}

async fn brokered_tokens_with(
    app_client_id: &str,
    app_origin: &str,
    scope: &str,
    claims: Option<&str>,
    force: bool,
) -> Result<TokenSet> {
    let config = Config::shared()?;
    let key = format!(
        "{}\n{app_client_id}\n{app_origin}\n{scope}\n{}",
        identity_key(&config),
        claims.unwrap_or_default()
    );
    let ((access_token, id_token), expires_in) = BROKERED
        .get(&key, force, || async {
            let t = mint_brokered(&config, app_client_id, app_origin, scope, claims).await?;
            Ok(((t.access_token, t.id_token), t.expires_in))
        })
        .await?;
    Ok(TokenSet {
        access_token,
        refresh_token: None,
        id_token,
        expires_in,
        refresh_token_expires_in: None,
    })
}

/// One brokered token from Azure AD.
async fn mint_brokered(
    config: &Config,
    app_client_id: &str,
    app_origin: &str,
    scope: &str,
    claims: Option<&str>,
) -> Result<TokenSet> {
    // The hub that brokers: Teams on the web's client for the browser
    // sign-in; Teams desktop's own client (its native return address) for a
    // work account's device-code sign-in, as Teams desktop's host brokers
    // (issue #402: measured against Azure AD, 2026-12-13). A personal
    // account's device-code sign-in brokers nothing.
    let (hub_client, hub_redirect) = match config.auth_flow.as_deref() {
        Some(super::TEAMS_WEB_FLOW) => (super::spa::CLIENT_ID, super::spa::REDIRECT_URI),
        None => {
            let work = super::AuthConfig::work();
            (work.client_id, work.redirect_uri)
        }
        _ => anyhow::bail!("Embedded apps' tokens need a work account's sign-in"),
    };
    let rt = config
        .get_refresh_token()
        .context("Not signed in (no refresh token)")?;
    let tenant = config
        .tenant_id
        .clone()
        .unwrap_or_else(|| "organizations".into());
    let client = AadClient::new(
        crate::auth::token_hosts::http_client(),
        app_client_id,
        &tenant,
    )
    .with_origin(Some(super::spa::ORIGIN));
    let full_scope = if scope.contains("openid") {
        scope.to_string()
    } else {
        format!("{scope} openid profile offline_access")
    };
    let tokens = crate::net::timed(
        &format!("brokered token minted for {scope}"),
        client.broker_refresh(
            app_client_id,
            &rt,
            &full_scope,
            hub_client,
            hub_redirect,
            &super::spa::app_redirect_uri(app_origin),
            claims,
        ),
    )
    .await?;
    Ok(tokens)
}

/// Whether the stored sign-in is Teams on the web's browser sign-in (its
/// refresh token then lasts 24 hours and is renewed through the web view).
pub fn browser_sign_in() -> bool {
    Config::load().ok().and_then(|c| c.auth_flow).as_deref() == Some(super::TEAMS_WEB_FLOW)
}

/// Whether the stored sign-in is a browser sign-in whose 24-hour refresh
/// token is renewed through the web view: Teams on the web's, or a personal
/// account's (Teams on the web for personal use's). `Some(true)` for the
/// personal one.
pub fn browser_session() -> Option<bool> {
    Config::load().ok().and_then(|c| browser_session_of(&c))
}

/// [`browser_session`] for `config`.
pub(crate) fn browser_session_of(config: &Config) -> Option<bool> {
    // (a personal account's device-code sign-in renews from its own,
    // longer-lived refresh token: None)
    match config.auth_flow.as_deref() {
        Some(super::TEAMS_WEB_FLOW) => Some(false),
        Some(super::TEAMS_LIVE_FLOW) => Some(true),
        _ => None,
    }
}

/// Whether the stored sign-in is a personal account's (in OST's web view
/// or with `teams-cli login --personal`).
pub fn personal_session() -> bool {
    Config::load()
        .ok()
        .is_some_and(|c| super::is_personal_flow(c.auth_flow.as_deref()))
}

/// Wait for the user to approve the sign-in, then store every token OST
/// needs. Returns the names of the secondary tokens that could not be
/// acquired (empty on full success); fails if sign-in itself failed.
/// Why a device-code sign-in didn't finish, as OST desktop's sign-in card
/// tells it (issue #402's "Use a passkey from your browser or password
/// manager"), from the error [`begin_sign_in`] or [`finish_sign_in`] gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceSignInFailure {
    /// "This wasn't me" on Microsoft's page, or the sign-in declined there.
    Declined,
    /// The code ran out before the sign-in finished.
    Expired,
    /// The organization doesn't allow it: Conditional Access (its
    /// authentication flows, a compliant device, an approved app).
    Blocked,
    /// Anything else.
    Failed,
}

impl DeviceSignInFailure {
    /// Its name for the sign-in card.
    pub fn name(self) -> &'static str {
        match self {
            Self::Declined => "declined",
            Self::Expired => "expired",
            Self::Blocked => "blocked",
            Self::Failed => "failed",
        }
    }
}

/// [`DeviceSignInFailure`] for a device-code sign-in's error text (its
/// OAuth error and the AADSTS line Azure AD answered).
pub fn device_sign_in_failure(error: &str) -> DeviceSignInFailure {
    // AADSTS53000-53003: a Conditional Access policy refused it (not a
    // compliant device, not an approved app, blocked, which includes the
    // authentication flows condition that blocks device code).
    let blocked = ["AADSTS53000", "AADSTS53001", "AADSTS53002", "AADSTS53003"];
    if blocked.iter().any(|c| error.contains(c)) {
        DeviceSignInFailure::Blocked
    } else if error.contains("authorization_declined") || error.contains("access_denied") {
        DeviceSignInFailure::Declined
    } else if error.contains("expired_token")
        || error.contains("AADSTS70020")
        || error.contains("Device code expired")
    {
        DeviceSignInFailure::Expired
    } else {
        DeviceSignInFailure::Failed
    }
}

pub async fn finish_sign_in(pending: PendingSignIn) -> Result<Vec<&'static str>> {
    let PendingSignIn {
        client,
        code,
        personal,
    } = pending;
    let tokens = client
        .poll_device_token(&code)
        .await
        .context("Failed to exchange device code for token")?;
    if personal {
        return store_personal_sign_in(&client, tokens, super::TEAMS_LIVE_DEVICE_FLOW).await;
    }
    store_sign_in(&client, &tokens, None).await
}

/// Redeem a browser sign-in's code (Teams on the web's sign-in, see
/// [`super::spa`]) and store every token OST needs, as [`finish_sign_in`].
pub async fn finish_browser_sign_in(
    pending: &super::spa::BrowserSignIn,
    code: &str,
) -> Result<Vec<&'static str>> {
    if pending.is_personal() {
        return finish_personal_sign_in(pending, code).await;
    }
    let client = build_client(&AuthConfig::teams_web());
    let tokens = client
        .redeem_code(
            code,
            pending.verifier(),
            super::spa::REDIRECT_URI,
            super::spa::SIGN_IN_SCOPE,
        )
        .await
        .context("Failed to redeem the sign-in")?;
    store_sign_in(&client, &tokens, Some(super::TEAMS_WEB_FLOW)).await
}

/// The Graph scope Teams free's client asks for: its token can reach the
/// user's OneDrive only (`Files.ReadWrite`).
const PERSONAL_GRAPH_SCOPE: &str = "https://graph.microsoft.com/.default offline_access";
/// Teams free's middle tier, the personal account's primary token.
const PERSONAL_MT_SCOPE: &str =
    "https://mtsvc.fl.teams.microsoft.com/teams.mt.readwrite offline_access";

/// Redeem a personal account's sign-in (Teams on the web for personal
/// use's, see [`super::spa`]): the account's identity from the OpenID
/// token, then its service tokens ([`personal_tokens`]).
async fn finish_personal_sign_in(
    pending: &super::spa::BrowserSignIn,
    code: &str,
) -> Result<Vec<&'static str>> {
    let client = build_client(&AuthConfig::teams_live());
    let tokens = client
        .redeem_code(
            code,
            pending.verifier(),
            super::spa::PERSONAL_REDIRECT_URI,
            super::spa::PERSONAL_SIGN_IN_SCOPE,
        )
        .await
        .context("Failed to redeem the sign-in")?;
    store_personal_sign_in(&client, tokens, super::TEAMS_LIVE_FLOW).await
}

/// Store a personal account's sign-in (`flow`: in OST's web view, or a
/// device code): the account's identity from the OpenID token, its
/// refresh token, then its service tokens ([`personal_tokens`]).
async fn store_personal_sign_in(
    client: &AadClient,
    tokens: TokenSet,
    flow: &str,
) -> Result<Vec<&'static str>> {
    // A refresh running meanwhile (it loaded the earlier session) must not
    // save over the new sign-in.
    let _one = REFRESHING.lock().await;
    let identity = tokens
        .id_token
        .as_deref()
        .and_then(crate::identity::AccountIdentity::from_personal_id_token)
        .context("The sign-in didn't name a personal Microsoft account")?;
    let mut config = Config::load()?;
    drop_earlier_sign_in(&mut config);
    config.auth_flow = Some(flow.to_string());
    if super::is_browser_flow(Some(flow)) {
        note_browser_sign_in(&mut config, &tokens);
    }
    config.set_refresh_token(
        tokens
            .refresh_token
            .context("The sign-in gave no refresh token")?,
    );
    config.set_identity(identity);
    let missing = personal_tokens(client, &mut config, Renew::All).await?;
    commit_sign_in(&config)?;
    Ok(missing)
}

/// A new sign-in: none of an earlier sign-in's tokens are kept (review
/// H3.4: a work sign-in whose Skype, Graph, IC3 or recorder token couldn't
/// be had kept the earlier account's), nor what came with them.
fn drop_earlier_sign_in(config: &mut Config) {
    config.refresh_token = None;
    config.refresh_token_ends = None;
    config.skype_token = None;
    config.access_token = None;
    config.graph_token = None;
    config.ic3_token = None;
    config.recorder_token = None;
    config.region_gtms = None;
    config.license_details = None;
}

/// Save a new sign-in as a new session (a refresh or mint of the earlier
/// one saves nothing after it), then forget every token kept from the
/// earlier one: minted, the broker's embedded-app tokens (another
/// account's, review H3.4) and Loop's. Called with [`REFRESHING`] held: a
/// `refresh()` that waited behind the sign-in (its service refused an
/// earlier session's token) uses the sign-in's new tokens instead of
/// refreshing them again.
fn commit_sign_in(config: &Config) -> Result<()> {
    // (Before anything is loaded: the chat list and names set aside when an
    // earlier sign-in ended come back for the same account within 15
    // minutes, and go for anyone else; TASK-0886.)
    super::kept_aside::signed_in(config.self_mri().as_deref());
    let saved = SESSION.renew(|| config.save());
    forget_session_tokens();
    if saved.is_ok() {
        REFRESHING.renewed();
    }
    saved
}

/// A token for `scope` from a personal account's refresh token, keeping
/// the rotated refresh token that comes with it.
async fn mint_personal(client: &AadClient, config: &mut Config, scope: &str) -> Result<TokenSet> {
    let rt = config
        .get_refresh_token()
        .context("Not signed in (no refresh token)")?;
    let t = client.refresh(&rt, scope).await?;
    if let Some(new_rt) = &t.refresh_token {
        config.set_refresh_token(new_rt.clone());
        note_refresh_token_life(config, &t);
    }
    Ok(t)
}

/// A personal account's tokens from its refresh token (rotated with each
/// use, so each new one is kept): the consumer authz token for the Skype
/// token and regional URLs (which also give the account's `skypeid`), the
/// middle tier's as the primary token, and Graph. With [`Renew::Expired`]
/// only the ones missing or about to expire. Fails when the Skype token
/// can't be had (nothing works without it).
async fn personal_tokens(
    client: &AadClient,
    config: &mut Config,
    renew: Renew,
) -> Result<Vec<&'static str>> {
    let (skype, access, graph) = match renew {
        Renew::All => (true, true, true),
        Renew::Expired => lapsed_tokens(config),
    };
    let mut missing = Vec::new();
    if skype {
        let authz = mint_personal(
            client,
            config,
            &format!("{} offline_access", super::skype::PERSONAL_AUTHZ_SCOPE),
        )
        .await
        .context("Failed to get the personal account's authz token")?;
        // Teams on the web for personal use names a renewal TokenRefresh,
        // a sign-in ExplicitLogin.
        let kind = if config.get_skype_token().is_some() {
            AuthzKind::TokenRefresh
        } else {
            AuthzKind::ExplicitLogin
        };
        let x = super::skype::exchange_personal_skype_token(&authz.access_token, kind).await?;
        config.set_skype_token(x.skype_token, x.expires_in);
        if let Some(gtms) = x.region_gtms {
            config.set_region_gtms(gtms);
        }
        if let Some(l) = x.license_details {
            config.set_license_details(l);
        }
        if let (Some(me), Some(id)) = (config.identity().cloned(), x.skype_id.as_deref()) {
            config.set_identity(me.with_skype_id(id));
        }
        tracing::info!("Personal account's Skype token renewed");
    }
    // An ended session (the refresh token refused) is the caller's error,
    // as when the Skype token is renewed, so the app can sign in again; any
    // other failure leaves that one token out.
    if access {
        match mint_personal(client, config, PERSONAL_MT_SCOPE).await {
            Ok(t) => config.set_access_token(t.access_token, t.expires_in),
            Err(e) if super::spa::needs_renewal(&e) => {
                return Err(e.context("Failed to renew the personal account's middle tier token"));
            }
            Err(e) => {
                tracing::warn!("Middle tier token acquisition failed: {:#}", e);
                missing.push("Middle tier");
            }
        }
    }
    if graph {
        match mint_personal(client, config, PERSONAL_GRAPH_SCOPE).await {
            Ok(t) => config.set_graph_token(t.access_token, t.expires_in),
            Err(e) if super::spa::needs_renewal(&e) => {
                return Err(e.context("Failed to renew the personal account's Graph token"));
            }
            Err(e) => {
                tracing::warn!("Graph token acquisition failed: {:#}", e);
                missing.push("Graph");
            }
        }
    }
    Ok(missing)
}

/// Store a sign-in's tokens and mint the other audiences from it.
async fn store_sign_in(
    client: &AadClient,
    tokens: &TokenSet,
    flow: Option<&str>,
) -> Result<Vec<&'static str>> {
    // A refresh running meanwhile (it loaded the earlier session, such as
    // the start's chat-list load beside a silent renewal, TASK-0455) must
    // not save over the new sign-in (review H3.4). One queued behind this
    // sign-in reads the new session and config once it has the lock; one
    // that read the session before saves nothing after it (SESSION).
    // (Minted tokens are forgotten once the sign-in is saved:
    // commit_sign_in.)
    let _one = REFRESHING.lock().await;
    // Single load-mutate-save, so a partial failure never leaves half a login.
    let mut config = Config::load()?;
    drop_earlier_sign_in(&mut config);
    config.auth_flow = flow.map(str::to_string);
    store_primary(&mut config, tokens);
    if super::is_browser_flow(flow) {
        note_browser_sign_in(&mut config, tokens);
    }
    let mut missing = Vec::new();

    match exchange_skype_token(&tokens.access_token, false).await {
        Ok(x) => {
            config.set_skype_token(x.skype_token, x.expires_in);
            if let Some(gtms) = x.region_gtms {
                config.set_region_gtms(gtms);
            }
            if let Some(l) = x.license_details {
                config.set_license_details(l);
            }
        }
        Err(e) => {
            tracing::warn!("Skype token exchange failed: {:#}", e);
            missing.push("Skype");
        }
    }

    if let Some(rt) = config.get_refresh_token() {
        match acquire_graph_token(client, &rt).await {
            Ok((tok, exp)) => config.set_graph_token(tok, exp),
            Err(e) => {
                tracing::warn!("Graph token acquisition failed: {:#}", e);
                missing.push("Graph");
            }
        }
        match acquire_ic3_token(client, &rt).await {
            Ok((tok, exp)) => config.set_ic3_token(tok, exp),
            Err(e) => {
                tracing::warn!("IC3 token acquisition failed: {:#}", e);
                missing.push("IC3");
            }
        }
        match acquire_recorder_token(client, &rt).await {
            Ok((tok, exp)) => config.set_recorder_token(tok, exp),
            Err(e) => {
                tracing::warn!("Recorder token acquisition failed: {:#}", e);
                missing.push("Recorder");
            }
        }
    } else {
        missing.extend(["Graph", "IC3", "Recorder"]);
    }

    commit_sign_in(&config)?;
    Ok(missing)
}

/// Keep licence details fetched apart from a refresh (an authz exchange of
/// its own) in the stored sign-in, as a refresh keeps them: under the
/// refresh lock, read from the config as it is then, and only while the
/// session is still `started`. So a refresh that rotated the refresh token
/// meanwhile isn't written back over with the spent one, and a sign-out
/// isn't undone by tokens read before it. `Ok(false)` when the account
/// signed out or in again since `started`.
pub async fn save_license_details(started: u64, details: serde_json::Value) -> Result<bool> {
    let _one = REFRESHING.lock().await;
    SESSION.commit(started, || {
        let mut config = Config::load()?;
        config.set_license_details(details);
        config.save()
    })
}

/// Whether credentials are stored (they may still need a refresh).
pub fn has_credentials() -> bool {
    Config::load()
        .map(|c| c.get_refresh_token().is_some())
        .unwrap_or(false)
}

/// The sign-in session now. Work that keeps account data on disk (the
/// desktop's kept chat list and chat names) takes it when it starts and
/// saves through [`save_in_session`].
pub fn session() -> u64 {
    SESSION.current() + signed_out_on_this_thread()
}

#[cfg(test)]
thread_local! {
    /// Sign-outs on this test's thread alone ([`sign_out_on_this_thread`]),
    /// so tests running alongside keep their sessions.
    static THREAD_SIGN_OUTS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
fn signed_out_on_this_thread() -> u64 {
    THREAD_SIGN_OUTS.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn signed_out_on_this_thread() -> u64 {
    0
}

/// A test's sign-out, for this thread's work only: the session moves on as
/// [`sign_out`] moves it, and work begun before keeps nothing.
#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
pub(crate) fn sign_out_on_this_thread() {
    THREAD_SIGN_OUTS.with(|n| n.set(n.get() + 1));
}

/// Run `save` only while the sign-in session is still `started`, holding
/// it, so a sign-out can't clear the account's files in between and work
/// begun before it can't write them back; false (not run) when the account
/// signed out or in again since.
pub fn save_in_session(started: u64, save: impl FnOnce()) -> bool {
    let session = SESSION.lock();
    if *session + signed_out_on_this_thread() != started {
        return false;
    }
    save();
    true
}

/// Forget all stored credentials. A new session: a refresh or mint still
/// running saves nothing after this (review H3.3).
pub fn sign_out() -> Result<()> {
    SESSION.renew(clear_stored_sign_in)
}

/// The stored sign-in ended without the user signing out (its refresh token
/// was refused): its tokens go as on a sign-out, but the chat list and
/// names kept for the next start are set aside for the same account's
/// sign-in within 15 minutes (TASK-0886, `kept_aside`).
fn end_stored_sign_in() -> Result<()> {
    let mri = Config::load().ok().and_then(|c| c.self_mri());
    let cleared = clear_tokens();
    super::kept_aside::set_aside(mri.as_deref());
    cleared
}

/// The stored sign-in's tokens removed (the keyring entry goes with them),
/// then every token kept from it forgotten, also when the save failed.
fn clear_tokens() -> Result<()> {
    let cleared = Config::load().and_then(|mut config| {
        config.clear_tokens();
        config.save()
    });
    forget_session_tokens();
    cleared
}

/// Remove the stored sign-in's tokens (the keyring entry goes with them),
/// then forget every token kept from it, also when the save failed.
fn clear_stored_sign_in() -> Result<()> {
    let cleared = clear_tokens();
    // What the desktop keeps of the account for its next start (the chat
    // list and group chats' names) goes with the sign-in, from the CLI's
    // logout too.
    crate::api::forget_kept_names();
    crate::api::quiet_chats::forget();
    if let Some(path) = crate::config::kept_chat_list_path() {
        let _ = std::fs::remove_file(path);
    }
    // (And whatever an earlier involuntary end set aside: TASK-0886.)
    super::kept_aside::sign_out();
    // The account's kept Trouter endpoint: its ids and the chat socket's
    // saved connection parameters (TASK-0823).
    crate::trouter::registrar::forget_kept_endpoint();
    cleared
}

/// Clear stored credentials
pub async fn logout() -> Result<()> {
    let signed_out = sign_out();
    // The desktop app's web storage (the embedded pages' Microsoft
    // session) goes too, at its next start, as its own sign-out does.
    if let Err(e) = crate::config::request_web_storage_wipe() {
        tracing::warn!("couldn't leave the web storage wipe marker: {e}");
    }
    // And what the desktop keeps of the account on disk goes now, as its
    // own sign-out removes it: the kept timelines, the queued sends, the
    // drafts and the answered chat requests.
    if let (Some(cache), Some(state)) = (
        crate::api::disk_cache::base(),
        crate::private_fs::state_dir(),
    ) {
        remove_desktop_account_files(&cache, &state, crate::config::profile().as_deref());
    }
    signed_out?;
    println!("Logged out.");
    Ok(())
}

/// The desktop app's per-account files (its `timeline_cache` folder and
/// its `state_file`s), named as the desktop names them: under the cache
/// folder `cache` (`…/ost`) and the state folder `state`, for `profile`
/// (None: the first account). Another profile's stay.
fn remove_desktop_account_files(
    cache: &std::path::Path,
    state: &std::path::Path,
    profile: Option<&str>,
) {
    let suffix = profile.map(|p| format!("-{p}")).unwrap_or_default();
    let timelines = cache.join(format!("timelines{suffix}"));
    match std::fs::remove_dir_all(&timelines) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => tracing::warn!("couldn't remove {}: {e}", timelines.display()),
    }
    for stem in ["outbox", "drafts", "chat-requests"] {
        let f = state.join(format!("{stem}{suffix}.json"));
        match std::fs::remove_file(&f) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => tracing::warn!("couldn't remove {}: {e}", f.display()),
        }
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod device_sign_in_failure_tests {
    use super::{DeviceSignInFailure as F, device_sign_in_failure as kind};

    /// What OST's sign-in card says when a device-code sign-in stops, from
    /// Azure AD's answers (their OAuth error and first AADSTS line).
    #[test]
    fn the_card_says_why_the_code_sign_in_stopped() {
        assert_eq!(
            kind("authorization_declined: AADSTS70000: The user declined."),
            F::Declined
        );
        assert_eq!(kind("access_denied: AADSTS70000"), F::Declined);
        assert_eq!(
            kind("expired_token: AADSTS70020: The provided value has expired."),
            F::Expired
        );
        assert_eq!(
            kind("Device code expired before sign-in was completed"),
            F::Expired
        );
        assert_eq!(
            kind(
                "invalid_grant: AADSTS53003: Access has been blocked by Conditional Access policies."
            ),
            F::Blocked
        );
        assert_eq!(
            kind("invalid_grant: AADSTS53000: Device is not in required device state"),
            F::Blocked
        );
        assert_eq!(
            kind("Failed to request device code: connection refused"),
            F::Failed
        );
        assert_eq!(
            [F::Declined, F::Expired, F::Blocked, F::Failed].map(F::name),
            ["declined", "expired", "blocked", "failed"]
        );
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod logout_tests {
    use super::*;

    /// `teams-cli logout` removes the desktop's files of this account
    /// only: its timelines and state files, not another profile's.
    #[test]
    fn logout_removes_this_accounts_desktop_files() {
        let root = std::env::temp_dir().join(format!(
            "ost-logout-files-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let (cache, state) = (root.join("cache/ost"), root.join("state/ost"));
        for d in ["timelines", "timelines-test2"] {
            std::fs::create_dir_all(cache.join(d)).unwrap();
            std::fs::write(cache.join(d).join("x"), b"t").unwrap();
        }
        std::fs::create_dir_all(&state).unwrap();
        for f in [
            "outbox.json",
            "drafts.json",
            "chat-requests.json",
            "outbox-test2.json",
            "drafts-test2.json",
            "ddv.json",
        ] {
            std::fs::write(state.join(f), b"[]").unwrap();
        }
        remove_desktop_account_files(&cache, &state, None);
        assert!(!cache.join("timelines").exists());
        assert!(cache.join("timelines-test2/x").exists());
        let mut left: Vec<String> = std::fs::read_dir(&state)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["ddv.json", "drafts-test2.json", "outbox-test2.json"]);
        // A profile's own go the same way; nothing left is fine.
        remove_desktop_account_files(&cache, &state, Some("test2"));
        remove_desktop_account_files(&cache, &state, Some("test2"));
        assert!(!cache.join("timelines-test2").exists());
        assert!(!state.join("outbox-test2.json").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}

/// Display current auth status
pub async fn status() -> Result<()> {
    let config = Config::load()?;

    // AAD token status
    match config.get_access_token() {
        Some(token) if !token.is_expired() => {
            println!("AAD token:   valid");
            if let Some(exp) = token.expires_at {
                println!("  expires_at: {}", exp);
            }
        }
        Some(_) => {
            println!("AAD token:   expired");
        }
        None => {
            println!("AAD token:   none");
        }
    }

    // Refresh token
    match config.get_refresh_token() {
        Some(_) => println!("Refresh tok: present"),
        None => println!("Refresh tok: none"),
    }

    // Graph token status
    match config.get_graph_token() {
        Some(token) if !token.is_expired() => {
            println!("Graph token: valid");
            if let Some(exp) = token.expires_at {
                println!("  expires_at: {}", exp);
            }
        }
        Some(_) => {
            println!("Graph token: expired");
        }
        None => {
            println!("Graph token: none");
        }
    }

    // IC3 token status
    match config.get_ic3_token() {
        Some(token) if !token.is_expired() => {
            println!("IC3 token:   valid");
            if let Some(exp) = token.expires_at {
                println!("  expires_at: {}", exp);
            }
        }
        Some(_) => {
            println!("IC3 token:   expired");
        }
        None => {
            println!("IC3 token:   none");
        }
    }

    // Recorder token status
    match config.get_recorder_token() {
        Some(token) if !token.is_expired() => {
            println!("Recorder tk: valid");
            if let Some(exp) = token.expires_at {
                println!("  expires_at: {}", exp);
            }
        }
        Some(_) => {
            println!("Recorder tk: expired");
        }
        None => {
            println!("Recorder tk: none");
        }
    }

    // Skype token status
    match config.get_skype_token() {
        Some(token) if !token.is_expired() => {
            println!("Skype token: valid");
            if let Some(exp) = token.expires_at {
                println!("  expires_at: {}", exp);
            }
        }
        Some(_) => {
            println!("Skype token: expired");
        }
        None => {
            println!("Skype token: none");
        }
    }

    // Region GTMs
    if config.region_gtms.is_some() {
        println!("Region GTMs: present");
    } else {
        println!("Region GTMs: none");
    }

    if config.get_access_token().is_none() {
        println!("\nRun 'teams-cli login' to authenticate.");
    }

    Ok(())
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod serialization_tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;
    use std::time::Duration;

    /// Review H3.2: callers that find a token refused at once share one
    /// refresh instead of each running one after the other.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn callers_at_once_share_one_refresh() {
        let refreshes = Arc::new(Refreshes::new());
        let calls = Arc::new(AtomicUsize::new(0));
        let run = |refreshes: Arc<Refreshes>, calls: Arc<AtomicUsize>, ok: bool| async move {
            refreshes
                .coalesced(|| async {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    calls.fetch_add(1, Ordering::SeqCst);
                    Ok(ok)
                })
                .await
        };
        let tasks: Vec<_> = (0..8)
            .map(|_| tokio::spawn(run(refreshes.clone(), calls.clone(), true)))
            .collect();
        for t in tasks {
            assert!(t.await.unwrap().unwrap());
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1, "each caller refreshed");
        // A caller after that refresh finished refreshes again (its token
        // may be the one that refresh gave).
        assert!(run(refreshes.clone(), calls.clone(), true).await.unwrap());
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        // A refresh that renewed nothing (signed out, no refresh token)
        // isn't shared: the next waiter runs its own.
        let tasks: Vec<_> = (0..2)
            .map(|_| tokio::spawn(run(refreshes.clone(), calls.clone(), false)))
            .collect();
        for t in tasks {
            assert!(!t.await.unwrap().unwrap());
        }
        assert_eq!(calls.load(Ordering::SeqCst), 4);
    }

    /// Review H3.3: a refresh that finishes after Sign Out saves nothing,
    /// so the account stays signed out; one started after it saves.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_refresh_finishing_after_sign_out_saves_nothing() {
        let session = Arc::new(Session::new());
        let saved = Arc::new(AtomicUsize::new(0));
        let (go, wait) = tokio::sync::oneshot::channel::<()>();
        let refresh = {
            let (session, saved) = (session.clone(), saved.clone());
            tokio::spawn(async move {
                let started = session.current();
                // (the network requests)
                wait.await.unwrap();
                session.commit(started, || {
                    saved.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })
            })
        };
        tokio::time::sleep(Duration::from_millis(50)).await;
        // Sign Out while the refresh is under way.
        let mut cleared = false;
        session
            .renew(|| {
                cleared = true;
                Ok(())
            })
            .unwrap();
        assert!(cleared);
        go.send(()).unwrap();
        assert!(!refresh.await.unwrap().unwrap(), "the refresh saved");
        assert_eq!(saved.load(Ordering::SeqCst), 0);
        // The next sign-in's refresh saves.
        let started = session.current();
        assert!(
            session
                .commit(started, || {
                    saved.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })
                .unwrap()
        );
        assert_eq!(saved.load(Ordering::SeqCst), 1);
    }

    /// TASK-0455/#171 with review H3.4: the start's chat-list load runs
    /// beside the browser sign-in's silent renewal, which stores its tokens
    /// under the refresh lock as a new session. While the sign-in holds
    /// the lock:
    /// - a `refresh()` queued behind it uses the sign-in's tokens (no
    ///   second refresh);
    /// - a renewal queued behind it reads the new session, so it saves;
    /// - a mint that asked in the earlier session is refused, and a
    ///   refresh of the earlier session saves nothing over the sign-in.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn work_queued_behind_a_sign_in_keeps_to_the_new_session() {
        let refreshes = Arc::new(Refreshes::new());
        let session = Arc::new(Session::new());
        let calls = Arc::new(AtomicUsize::new(0));
        let earlier = session.current();
        let (signed_in, sign_in_done) = tokio::sync::oneshot::channel::<()>();
        let sign_in = {
            let (refreshes, session) = (refreshes.clone(), session.clone());
            tokio::spawn(async move {
                let _one = refreshes.lock().await;
                // (redeeming the code, minting the other audiences)
                tokio::time::sleep(Duration::from_millis(150)).await;
                // commit_sign_in
                session.renew(|| Ok(())).unwrap();
                refreshes.renewed();
                signed_in.send(()).unwrap();
            })
        };
        tokio::time::sleep(Duration::from_millis(30)).await;
        // A service refused the earlier session's token: refresh().
        let forced = {
            let (refreshes, calls) = (refreshes.clone(), calls.clone());
            tokio::spawn(async move {
                refreshes
                    .coalesced(|| async move {
                        calls.fetch_add(1, Ordering::SeqCst);
                        Ok(true)
                    })
                    .await
            })
        };
        // refresh_expired: the session is read once it has the lock.
        let expired = {
            let (refreshes, session) = (refreshes.clone(), session.clone());
            tokio::spawn(async move {
                let _one = refreshes.lock().await;
                let started = session.current();
                session.commit(started, || Ok(()))
            })
        };
        // A rotating mint that asked before the sign-in (mint_rotating).
        let mint = {
            let (refreshes, session) = (refreshes.clone(), session.clone());
            tokio::spawn(async move {
                let _one = refreshes.lock().await;
                session.current() == earlier
            })
        };
        sign_in.await.unwrap();
        sign_in_done.await.unwrap();
        assert!(forced.await.unwrap().unwrap());
        assert_eq!(
            calls.load(Ordering::SeqCst),
            0,
            "refreshed the new sign-in again"
        );
        assert!(
            expired.await.unwrap().unwrap(),
            "the queued renewal didn't save"
        );
        assert!(
            !mint.await.unwrap(),
            "the earlier session's mint went ahead"
        );
        // A refresh of the earlier session finishing now saves nothing.
        assert!(!session.commit(earlier, || Ok(())).unwrap());
    }

    /// A refresh that finds the sign-in ended signs out only the session it
    /// started in: not a new sign-in made meanwhile.
    #[test]
    fn an_ended_sign_in_signs_out_only_its_own_session() {
        let session = Session::new();
        let started = session.current();
        let mut signed_out = 0;
        assert!(
            session
                .renew_if(started, || {
                    signed_out += 1;
                    Ok(())
                })
                .unwrap()
        );
        // A second refresh of that session, after a new sign-in.
        session.renew(|| Ok(())).unwrap();
        assert!(
            !session
                .renew_if(started, || {
                    signed_out += 1;
                    Ok(())
                })
                .unwrap()
        );
        assert_eq!(signed_out, 1);
    }

    /// Review H3.4: a new sign-in keeps none of the earlier one's tokens.
    #[test]
    fn a_new_sign_in_drops_the_earlier_tokens() {
        let t = || Some(crate::auth::StoredToken::new("t".into(), Some(3600)));
        let mut c = Config {
            refresh_token: Some("r".into()),
            access_token: t(),
            skype_token: t(),
            graph_token: t(),
            ic3_token: t(),
            recorder_token: t(),
            region_gtms: Some("{}".into()),
            license_details: Some("{}".into()),
            auth_flow: Some(crate::auth::TEAMS_WEB_FLOW.into()),
            ..Default::default()
        };
        drop_earlier_sign_in(&mut c);
        assert!(c.refresh_token.is_none() && c.access_token.is_none());
        assert!(c.skype_token.is_none() && c.graph_token.is_none());
        assert!(c.ic3_token.is_none() && c.recorder_token.is_none());
        assert!(c.region_gtms.is_none() && c.license_details.is_none());
        // (how the profile signs in is the new sign-in's to set)
        assert!(c.auth_flow.is_some());
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod login_tests {
    use super::*;

    /// TASK-0492: a browser sign-in renews in the web view only near its
    /// refresh token's end (or when that isn't known); before then the
    /// HTTPS refresh does, and a refresh keeps the sign-in's end.
    #[test]
    fn browser_renewal_waits_for_the_refresh_tokens_end() {
        let now = 1_800_000_000;
        assert!(renewal_due(None, now));
        assert!(renewal_due(Some(now - 1), now));
        assert!(renewal_due(Some(now + RENEW_AHEAD_SECS), now));
        assert!(!renewal_due(Some(now + RENEW_AHEAD_SECS + 1), now));
        assert!(!renewal_due(Some(now + 20 * 3600), now));

        let mut config = Config::default();
        let tokens = |left: Option<u64>| TokenSet {
            access_token: "a".into(),
            refresh_token: Some("r".into()),
            id_token: None,
            expires_in: Some(3600),
            refresh_token_expires_in: left,
        };
        // A sign-in without the lifetime: 24 hours.
        note_browser_sign_in(&mut config, &tokens(None));
        let ends = config.refresh_token_ends.expect("noted");
        assert!(ends.abs_diff(now_secs() + BROWSER_SESSION_SECS) <= 5);
        // A refresh without it keeps the end; with it, takes what's left.
        note_refresh_token_life(&mut config, &tokens(None));
        assert_eq!(config.refresh_token_ends, Some(ends));
        note_refresh_token_life(&mut config, &tokens(Some(600)));
        assert!(
            config
                .refresh_token_ends
                .expect("noted")
                .abs_diff(now_secs() + 600)
                <= 5
        );
        // Device-code sign-ins aren't renewed in the web view.
        assert!(crate::auth::is_browser_flow(Some(
            crate::auth::TEAMS_WEB_FLOW
        )));
        assert!(crate::auth::is_browser_flow(Some(
            crate::auth::TEAMS_LIVE_FLOW
        )));
        assert!(!crate::auth::is_browser_flow(None));
    }

    #[test]
    fn device_code_login_needs_the_flag_on_a_browser_profile() {
        let web = Some(crate::auth::TEAMS_WEB_FLOW);
        let why = device_code_refusal(web, true, false, false).expect("refused");
        assert!(why.contains("ost-desktop") && why.contains("--device-code"));
        assert_eq!(device_code_refusal(web, true, true, false), None);
        assert_eq!(device_code_refusal(None, false, false, false), None);
    }

    #[test]
    fn a_personal_account_signs_in_under_its_own_profile() {
        let live = Some(crate::auth::TEAMS_LIVE_FLOW);
        let device = Some(crate::auth::TEAMS_LIVE_DEVICE_FLOW);
        // A fresh profile, or a personal account's (either sign-in).
        assert_eq!(device_code_refusal(None, false, false, true), None);
        assert_eq!(device_code_refusal(live, false, false, true), None);
        assert_eq!(device_code_refusal(device, false, false, true), None);
        // A personal profile isn't turned into a work one...
        let why = device_code_refusal(live, false, true, false).expect("refused");
        assert!(why.contains("--personal"));
        assert!(device_code_refusal(device, false, false, false).is_some());
        // ...nor a work profile into a personal one.
        let why = device_code_refusal(None, true, false, true).expect("refused");
        assert!(why.contains("OST_PROFILE"));
        assert!(
            device_code_refusal(Some(crate::auth::TEAMS_WEB_FLOW), false, false, true).is_some()
        );
    }

    #[test]
    fn personal_tokens_renew_on_their_own_expiry() {
        let fresh = |s: u64| Some(crate::auth::StoredToken::new("t".into(), Some(s)));
        let mut c = Config {
            auth_flow: Some(crate::auth::TEAMS_LIVE_FLOW.into()),
            refresh_token: Some("r".into()),
            access_token: fresh(28_799),
            graph_token: fresh(3_599),
            skype_token: fresh(28_799),
            ..Default::default()
        };
        assert!(!needs_refresh(&c));
        // The 8-hour Skype token lapses by itself: only it is renewed.
        c.skype_token = fresh(60);
        assert!(needs_refresh(&c));
        assert_eq!(lapsed_tokens(&c), (true, false, false));
        // A personal account can't work without it.
        c.skype_token = None;
        assert!(needs_refresh(&c));
        // A work account's device-code sign-in may lack one.
        c.auth_flow = None;
        assert!(!needs_refresh(&c));
        c.skype_token = fresh(60);
        assert!(needs_refresh(&c));
        c.skype_token = fresh(28_799);
        c.graph_token = fresh(10);
        assert_eq!(lapsed_tokens(&c), (false, false, true));
    }
}

#[cfg(test)]
#[path = "oauth_net_tests.rs"]
pub(crate) mod net_tests;

#[cfg(test)]
#[path = "oauth_status_tests.rs"]
mod status_tests;

#[cfg(test)]
#[path = "oauth_renew_net_tests.rs"]
mod renew_net_tests;
