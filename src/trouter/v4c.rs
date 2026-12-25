// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The chat socket on Trouter's `v4/c` protocol, as Teams' own Trouter
//! client (2026.42.01.1, the TeamsCDL web worker of Teams 26334) opens it
//! (TASK-0823).
//!
//! On `v4/c` with the kept endpoint id ([`super::registrar::messaging_endpoint_id`])
//! and the connection parameters the last `trouter.connected` gave, Trouter
//! takes a start for the same endpoint coming back and delivers what it
//! stored while OST was away (`"mstore":true` requests, about 0.5 s after
//! connect). The older socket.io path (`/v4/a` negotiate, `/socket.io/1/`)
//! gets a `trouter.message_loss` for every flow instead, and every start
//! then reads its chats again (TASK-0707).
//!
//! A connect: a check request (`GET <go>/?check=…`, answered `Trouter`),
//! the socket at the saved `reconnectUrl` (else the go host's `/v4/c`),
//! the server's `1::`, our `user.authenticate` (the Skype token and the
//! saved connection parameters), then the server's `trouter.connected`:
//! the socket's `surl` (registrations and call callbacks name it), its
//! `ttl`, `ccid`, `reconnectUrl` and new connection parameters, kept for
//! the next connect. The saved parameters are a credential (they carry a
//! signature): an owner-only file, never logged, gone on sign-out.
//!
//! Teams falls back to the older path when `v4/c` can't be used (its fourth
//! failed check in a row, or a socket that fails while connecting), and so
//! does OST ([`Attempts`]). `OST_TROUTER_SOCKETIO=1` keeps OST on the older
//! path.

use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::websocket::{Frame, TrouterSocket};

/// The Trouter client library version Teams' web client reports as `cv`.
pub const TROUTER_CV: &str = "2026.42.01.1";
/// What OST reports as its version (`v`), as in its registrations.
pub const CLIENT_VERSION: &str = "49/1.0.0";
/// How long the check request may take (Teams' 3 s).
pub const CHECK_TIMEOUT: Duration = Duration::from_secs(3);
/// Failed checks in a row that are retried on `v4/c`; the next falls back.
pub const CHECK_FAILURES_RETRIED: u32 = 3;
/// From opening the socket to `trouter.connected` (Teams' 30 s).
pub const CONNECTED_TIMEOUT: Duration = Duration::from_secs(30);
/// Teams pings every 40 s ...
pub const PING_INTERVAL: Duration = Duration::from_secs(40);
/// ... and reconnects when a ping isn't acknowledged in 5 s.
pub const PONG_TIMEOUT: Duration = Duration::from_secs(5);
/// A socket that brings in nothing for this long is closed (Teams' 70 + 2 s).
pub const READ_IDLE: Duration = Duration::from_secs(72);
/// Connection errors in a row after which the saved parameters are dropped.
const ERRORS_BEFORE_DROP: u32 = 3;
/// Saved parameters that expire within this are dropped (Teams' hour).
const EXPIRY_MARGIN_MS: i64 = 3_600_000;
/// Two "dup" disconnects this close drop the saved parameters.
const DUP_WINDOW: Duration = Duration::from_secs(10);
/// The profile files the saved parameters are kept in, one per endpoint
/// id: `chat-trouter-connection-<endpoint id>` ([`cache_file_name`]), so a
/// second instance of the profile (`OST_CHAT_ENDPOINT_ID`) keeps its own.
pub const CACHE_FILE: &str = "chat-trouter-connection";

/// Whether this attempt goes on `v4/c` or the older socket.io path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wire {
    V4c,
    SocketIo,
}

/// Teams' client info (`tc`), its fields in Teams' order.
pub fn tc() -> String {
    format!(r#"{{"cv":"{TROUTER_CV}","ua":"TeamsCDL","hr":"","v":"{CLIENT_VERSION}"}}"#)
}

/// Percent-encode `s`, keeping ASCII letters, digits and `keep`.
fn pct(s: &str, keep: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || keep.as_bytes().contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// JavaScript's `encodeURIComponent`.
fn encode_component(s: &str) -> String {
    pct(s, "-_.!~*'()")
}

/// JavaScript's `encodeURI` (Teams writes the socket's `tc` with it).
fn encode_uri(s: &str) -> String {
    pct(s, "-_.!~*'();,/?:@&=+$#")
}

/// The go host's socket address, which is also what saved parameters
/// belong to (`serviceUrl`).
pub fn service_url(go_host: &str) -> String {
    format!("wss://{go_host}/v4/c")
}

/// The check request Teams sends before each connect: no token.
pub fn check_url(go_host: &str, epid: &str, cor_id: &str, now_ms: i64) -> String {
    format!(
        "https://{go_host}/?check={now_ms}&cor_id={}&epid={}&tc={}",
        encode_component(cor_id),
        encode_component(epid),
        encode_component(&tc())
    )
}

/// A socket address as Teams normalises it: `wss`, and the `/v4/c` path
/// (`/v4/a` becomes `/v4/c`; an empty path gets it). None when it isn't a
/// URL.
pub fn normalise(url: &str) -> Option<String> {
    let mut u = url::Url::parse(url).ok()?;
    match u.scheme() {
        "https" | "wss" => {}
        _ => return None,
    }
    u.set_scheme("wss").ok()?;
    let path = u.path().trim_end_matches('/').to_string();
    let path = if path.is_empty() {
        "/v4/c".to_string()
    } else if let Some(base) = path.strip_suffix("/v4/a") {
        format!("{base}/v4/c")
    } else {
        path
    };
    u.set_path(&path);
    u.set_query(None);
    u.set_fragment(None);
    Some(u.to_string())
}

/// The socket's address: `base` (normalised) with Teams' parameters.
pub fn ws_url(base: &str, epid: &str, ccid: &str, cor_id: &str, con_num: &str) -> String {
    format!(
        "{base}?tc={}&timeout={}&epid={}&ccid={}&cor_id={}&con_num={}",
        encode_uri(&tc()),
        PING_TIMEOUT_SECS,
        encode_component(epid),
        encode_component(ccid),
        encode_component(cor_id),
        encode_component(con_num)
    )
}

/// The `timeout` parameter: Teams' ping timeout in seconds.
const PING_TIMEOUT_SECS: u64 = PING_INTERVAL.as_secs();

/// The parameters a `trouter.connected` gave, kept for the next connect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    /// The go host's socket address they belong to ([`service_url`]).
    pub service_url: String,
    /// The endpoint id they were given to (a second instance of the
    /// profile, `OST_CHAT_ENDPOINT_ID`, has its own).
    #[serde(default)]
    pub epid: String,
    /// Where to connect next.
    #[serde(default)]
    pub reconnect_url: Option<String>,
    /// Opaque: sent back as they came.
    pub connectparams: Map<String, Value>,
}

impl Saved {
    /// When they expire (`se`), in ms since the epoch, if they say.
    fn expires_ms(&self) -> Option<i64> {
        let se = self.connectparams.get("se")?;
        let n = match se {
            Value::String(s) => s.trim().parse::<i64>().ok()?,
            Value::Number(n) => n.as_i64()?,
            _ => return None,
        };
        // (seconds or milliseconds)
        Some(if n < 100_000_000_000 { n * 1000 } else { n })
    }

    /// Usable for the go host's socket as the endpoint `epid` at `now_ms`:
    /// the same service and endpoint, and not expiring within the hour.
    pub fn usable(&self, go_host: &str, epid: &str, now_ms: i64) -> bool {
        self.service_url == service_url(go_host)
            && self.epid == epid
            && self
                .expires_ms()
                .is_none_or(|se| se > now_ms + EXPIRY_MARGIN_MS)
    }
}

/// The server's `trouter.connected`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Connected {
    #[serde(default)]
    pub ccid: Option<String>,
    pub surl: String,
    #[serde(deserialize_with = "super::session::string_or_u64")]
    pub ttl: u64,
    #[serde(default)]
    pub reconnect_url: Option<String>,
    #[serde(default)]
    pub registrar_url: Option<String>,
    #[serde(default)]
    pub connectparams: Option<Map<String, Value>>,
}

/// A socket.io event frame's name and first argument: `5:<id>[+]:<endpoint>:<json>`.
pub fn event(frame: &str) -> Option<(String, Value)> {
    let rest = frame.strip_prefix("5:")?;
    let mut parts = rest.splitn(3, ':');
    let (_id, _endpoint, json) = (parts.next()?, parts.next()?, parts.next()?);
    let v: Value = serde_json::from_str(json).ok()?;
    let name = v.get("name")?.as_str()?.to_string();
    let arg = v
        .get("args")
        .and_then(|a| a.as_array())
        .and_then(|a| a.first())
        .cloned()
        .unwrap_or(Value::Null);
    Some((name, arg))
}

/// A `trouter.connected` frame's payload.
pub fn connected(frame: &str) -> Option<Connected> {
    match event(frame)? {
        (name, arg) if name == "trouter.connected" => serde_json::from_value(arg).ok(),
        _ => None,
    }
}

/// A server disconnect (`0::{reason,…}`)'s reason.
pub fn disconnect_reason(frame: &str) -> Option<String> {
    let json = frame.strip_prefix("0::")?;
    let v: Value = serde_json::from_str(json).ok()?;
    Some(v.get("reason")?.as_str()?.to_string())
}

/// Our `user.authenticate`: the Skype token and the saved parameters.
/// It holds credentials: sent with [`TrouterSocket::send_secret`], never
/// logged.
pub fn authenticate_frame(skype_token: &str, saved: Option<&Saved>) -> String {
    let mut arg = serde_json::json!({
        "headers": {
            "X-Ms-Test-User": "False",
            "X-Skypetoken": skype_token,
            "X-MS-Migration": "True",
        }
    });
    if let Some(s) = saved {
        arg["connectparams"] = Value::Object(s.connectparams.clone());
    }
    format!(
        "5:::{}",
        serde_json::json!({"name": "user.authenticate", "args": [arg]})
    )
}

/// Teams' ping, asking for an ack.
pub fn ping_frame(id: u32) -> String {
    format!(r#"5:{id}+::{{"name":"ping"}}"#)
}

/// What this process connects with and keeps between attempts: the
/// correlation id and connection number Teams makes once per client, the
/// `ccid` the last `trouter.connected` gave, the saved parameters, and the
/// counts that decide the fallback and dropping the parameters.
#[derive(Debug)]
pub struct Attempts {
    pub cor_id: String,
    pub con_num: String,
    pub ccid: String,
    /// Loaded from the profile once; None when there are none.
    saved: Option<Option<Saved>>,
    /// The endpoint id whose file `saved` is (its own file in the profile).
    epid: Option<String>,
    /// Failed checks in a row.
    check_failures: u32,
    /// Connection errors in a row (not the check).
    errors: u32,
    /// The last attempt's `v4/c` socket failed while connecting: the next
    /// goes on socket.io, as Teams' does.
    socketio_next: bool,
    /// When the last "dup" disconnect came.
    last_dup: Option<std::time::Instant>,
}

impl Attempts {
    fn new() -> Self {
        let now = now_ms();
        Self {
            cor_id: uuid::Uuid::new_v4().to_string(),
            con_num: format!("{now}_0"),
            ccid: String::new(),
            saved: None,
            epid: None,
            check_failures: 0,
            errors: 0,
            socketio_next: false,
            last_dup: None,
        }
    }

    /// The wire for the next attempt: socket.io when asked for, or once
    /// after a `v4/c` socket failed while connecting; else `v4/c`.
    pub fn wire(&mut self) -> Wire {
        if !v4c_enabled() || std::mem::take(&mut self.socketio_next) {
            return Wire::SocketIo;
        }
        Wire::V4c
    }

    /// The saved parameters usable for `go_host`'s socket as the endpoint
    /// `epid` now (loaded from the profile the first time).
    pub fn saved(&mut self, go_host: &str, epid: &str) -> Option<Saved> {
        if self.epid.as_deref() != Some(epid) {
            // (Another endpoint's file, if any was loaded: read this one's.)
            self.saved = None;
            self.epid = Some(epid.to_string());
        }
        let found = self
            .saved
            .get_or_insert_with(|| cache_path(epid).and_then(|p| load(&p)))
            .clone();
        match found {
            Some(s) if s.usable(go_host, epid, now_ms()) => Some(s),
            // Another instance's (its own endpoint id): left to it.
            Some(s) if s.epid != epid => None,
            Some(_) => {
                tracing::info!(
                    "Dropping saved Trouter connection parameters (expired or another service)"
                );
                self.drop_saved();
                None
            }
            None => None,
        }
    }

    /// Forget the saved parameters, here and in the profile.
    pub fn drop_saved(&mut self) {
        self.saved = Some(None);
        if let Some(p) = self.epid.as_deref().and_then(cache_path) {
            remove(&p);
        }
    }

    /// A check failed: true when this attempt falls back to socket.io now
    /// (the fourth failure in a row; the count starts again).
    pub fn check_failed(&mut self) -> bool {
        self.check_failures += 1;
        if self.check_failures > CHECK_FAILURES_RETRIED {
            self.check_failures = 0;
            return true;
        }
        false
    }

    /// The socket failed before `trouter.connected`: the next attempt goes
    /// on socket.io, and enough of these in a row drop the saved
    /// parameters.
    pub fn connect_failed(&mut self) {
        self.socketio_next = true;
        self.errors += 1;
        if self.errors >= ERRORS_BEFORE_DROP {
            self.errors = 0;
            self.drop_saved();
        }
    }

    /// `trouter.connected` came: keep its parameters (here and in the
    /// profile) and its `ccid`.
    pub fn connected(&mut self, go_host: &str, epid: &str, c: &Connected) {
        self.check_failures = 0;
        self.errors = 0;
        if let Some(ccid) = &c.ccid {
            self.ccid = ccid.clone();
        }
        if let Some(cp) = &c.connectparams {
            let saved = Saved {
                service_url: service_url(go_host),
                epid: epid.to_string(),
                reconnect_url: c.reconnect_url.clone(),
                connectparams: cp.clone(),
            };
            if let Some(p) = cache_path(epid) {
                save(&p, &saved);
            }
            self.epid = Some(epid.to_string());
            self.saved = Some(Some(saved));
        }
    }

    /// The server closed the socket with `reason`: a second "dup" within
    /// 10 s drops the saved parameters.
    pub fn disconnected(&mut self, reason: &str) {
        if reason != "dup" {
            return;
        }
        let now = std::time::Instant::now();
        if self
            .last_dup
            .is_some_and(|t| now.duration_since(t) < DUP_WINDOW)
        {
            self.last_dup = None;
            self.drop_saved();
        } else {
            self.last_dup = Some(now);
        }
    }
}

/// This process's attempts (one chat socket at a time).
pub fn attempts() -> std::sync::MutexGuard<'static, Attempts> {
    static A: LazyLock<Mutex<Attempts>> = LazyLock::new(|| Mutex::new(Attempts::new()));
    A.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Whether the chat socket tries `v4/c` first: unless
/// `OST_TROUTER_SOCKETIO=1`.
#[cfg(not(any(test, feature = "test-support")))]
fn v4c_enabled() -> bool {
    std::env::var("OST_TROUTER_SOCKETIO").ok().as_deref() != Some("1")
}

/// Tests take the socket.io path unless they ask for `v4/c`
/// ([`test_wire::set_v4c`]).
#[cfg(any(test, feature = "test-support"))]
#[cfg_attr(ost_coverage, coverage(off))]
fn v4c_enabled() -> bool {
    test_wire::v4c()
}

#[cfg(any(test, feature = "test-support"))]
#[cfg_attr(ost_coverage, coverage(off))]
pub mod test_wire {
    use std::cell::Cell;
    thread_local! {
        pub(super) static V4C: Cell<bool> = const { Cell::new(false) };
    }
    /// This thread's chat sockets try `v4/c` first (else socket.io).
    pub fn set_v4c(on: bool) {
        V4C.with(|c| c.set(on));
        // (A fresh start: no failures, no saved parameters.)
        *super::attempts() = super::Attempts::new();
        super::attempts().saved = Some(None);
    }
    pub(super) fn v4c() -> bool {
        V4C.with(|c| c.get())
    }
}

/// The file name the endpoint `epid`'s saved parameters are kept under:
/// [`CACHE_FILE`] and the id, only its letters, digits and `-` (an id from
/// the environment names no other folder).
pub fn cache_file_name(epid: &str) -> String {
    let id: String = epid
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    format!("{CACHE_FILE}-{id}")
}

/// Where the endpoint `epid`'s saved parameters are kept: the profile's
/// [`cache_file_name`], next to the endpoint ids. None in tests.
pub fn cache_path(epid: &str) -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    #[cfg(feature = "test-support")]
    if crate::config::test_config::isolated() {
        return None;
    }
    crate::config::Config::config_dir()
        .ok()
        .map(|d| d.join(cache_file_name(epid)))
}

/// The saved parameters at `path`, if readable.
pub fn load(path: &Path) -> Option<Saved> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// Keep `saved` at `path`, owner-only. Its content is never logged.
pub fn save(path: &Path, saved: &Saved) {
    let Ok(bytes) = serde_json::to_vec(saved) else {
        return;
    };
    if let Err(e) = crate::private_fs::write_private(path, &bytes) {
        tracing::warn!("couldn't keep the Trouter connection parameters: {e}");
    }
}

/// Remove the file at `path` (gone already is fine).
pub fn remove(path: &Path) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => tracing::warn!("couldn't remove {}: {e}", path.display()),
    }
}

/// Why a `v4/c` attempt failed, for the caller's fallback.
#[derive(Debug)]
pub enum OpenError {
    /// The check wasn't answered `Trouter`; `fall_back`: the fourth time in
    /// a row, so this attempt goes on socket.io.
    Check {
        error: anyhow::Error,
        fall_back: bool,
    },
    /// The socket failed before `trouter.connected` (the next attempt goes
    /// on socket.io).
    Connect(anyhow::Error),
}

impl OpenError {
    pub fn into_inner(self) -> anyhow::Error {
        match self {
            OpenError::Check { error, .. } | OpenError::Connect(error) => error,
        }
    }
}

/// An opened `v4/c` socket: its `trouter.connected`, and the frames that
/// came before it (handled once the socket is registered).
pub struct Opened {
    pub ws: TrouterSocket,
    pub connected: Connected,
    pub early: Vec<Frame>,
}

/// The check request: 200 and `Trouter`.
pub async fn check(http: &reqwest::Client, go_host: &str, epid: &str, cor_id: &str) -> Result<()> {
    let url = check_url(go_host, epid, cor_id, now_ms());
    let resp = http
        .get(&url)
        .header("Accept", "text/plain")
        .timeout(CHECK_TIMEOUT)
        .send()
        .await
        .context("Trouter check request")?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if status.as_u16() == 200 && body == "Trouter" {
        Ok(())
    } else {
        anyhow::bail!("Trouter check answered {status} ({} bytes)", body.len())
    }
}

/// Open the chat socket on `v4/c` as the endpoint `epid`.
pub async fn open(
    http: &reqwest::Client,
    skype_token: &str,
    go_host: &str,
    epid: &str,
) -> std::result::Result<Opened, OpenError> {
    // (The sign-in this connect is for: a sign-out while it waits keeps
    // nothing it brings; Codex.)
    let session = crate::auth::session();
    let (cor_id, con_num, ccid, saved) = {
        let mut a = attempts();
        #[cfg(feature = "dev-hooks")]
        forget_saved_on_request(
            &mut a,
            crate::dev_env("OST_TROUTER_FORGET_SAVED")
                .as_deref()
                .map(Path::new),
        );
        let saved = a.saved(go_host, epid);
        (a.cor_id.clone(), a.con_num.clone(), a.ccid.clone(), saved)
    };
    if let Err(error) = check(http, go_host, epid, &cor_id).await {
        let fall_back = attempts().check_failed();
        tracing::warn!(fall_back, "Trouter check failed: {error:#}");
        return Err(OpenError::Check { error, fall_back });
    }
    let base = saved
        .as_ref()
        .and_then(|s| s.reconnect_url.as_deref())
        .and_then(normalise)
        .unwrap_or_else(|| service_url(go_host));
    let url = ws_url(&base, epid, &ccid, &cor_id, &con_num);
    match tokio::time::timeout(
        CONNECTED_TIMEOUT,
        handshake(&url, skype_token, saved.as_ref()),
    )
    .await
    {
        Ok(Ok((ws, connected, early))) => {
            if !crate::auth::save_in_session(session, || {
                attempts().connected(go_host, epid, &connected)
            }) {
                tracing::info!(
                    "signed out while connecting: the connection parameters aren't kept"
                );
            }
            tracing::info!(
                saved = saved.is_some(),
                early = early.len(),
                "Trouter connected (v4/c)"
            );
            Ok(Opened {
                ws,
                connected,
                early,
            })
        }
        Ok(Err(e)) => {
            attempts().connect_failed();
            Err(OpenError::Connect(e))
        }
        Err(_) => {
            attempts().connect_failed();
            Err(OpenError::Connect(anyhow::anyhow!(
                "no trouter.connected within {} s",
                CONNECTED_TIMEOUT.as_secs()
            )))
        }
    }
}

/// Open the socket at `url`, wait for `1::`, authenticate, and read up to
/// `trouter.connected`.
async fn handshake(
    url: &str,
    skype_token: &str,
    saved: Option<&Saved>,
) -> Result<(TrouterSocket, Connected, Vec<Frame>)> {
    let mut ws = TrouterSocket::connect_v4c(url).await?;
    let mut early = Vec::new();
    let mut authenticated = false;
    loop {
        let frame = ws
            .recv_live(READ_IDLE)
            .await?
            .context("the Trouter socket closed before it connected")?;
        if !authenticated && frame.text.starts_with("1::") {
            ws.send_secret(&authenticate_frame(skype_token, saved))
                .await
                .context("user.authenticate")?;
            authenticated = true;
            continue;
        }
        if let Some(reason) = disconnect_reason(&frame.text) {
            attempts().disconnected(&reason);
            anyhow::bail!("Trouter closed the socket while connecting ({reason})");
        }
        if let Some(c) = connected(&frame.text) {
            ws.start_replying();
            return Ok((ws, c, early));
        }
        // A request before trouter.connected went unanswered (the socket
        // answers none yet): it isn't kept, Trouter delivers it again.
        if frame.data.is_some() {
            tracing::debug!(
                "a request before trouter.connected: left for Trouter to deliver again"
            );
            continue;
        }
        if frame.text != "2::" {
            early.push(frame);
        }
    }
}

/// Test harness builds only (the `dev-hooks` feature; release builds hold
/// none of this, CI's release-harness-off job checks): when the file
/// `OST_TROUTER_FORGET_SAVED` names is there, this connect forgets the saved
/// parameters and removes the file, so Trouter gives the socket a new
/// address, as 0.6.x's socket.io path did on every reconnect. A live check
/// then cuts the socket during a meeting to see what a call does when its
/// pushes go to an address that's gone (TASK-0876).
#[cfg(feature = "dev-hooks")]
#[cfg_attr(ost_coverage, coverage(off))]
fn forget_saved_on_request(a: &mut Attempts, trigger: Option<&Path>) {
    let Some(trigger) = trigger else {
        return;
    };
    if std::fs::remove_file(trigger).is_ok() {
        tracing::info!(
            "Trouter (test harness): forgetting the saved connection parameters, as asked"
        );
        a.drop_saved();
    }
}

/// Forget this account's Trouter state on sign-out: the saved connection
/// parameters (also this process's copy).
pub fn forget() {
    let mut a = attempts();
    a.drop_saved();
    a.ccid.clear();
}

#[cfg(test)]
#[path = "v4c_tests.rs"]
mod tests;
