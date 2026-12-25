// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Teams' Better Together on the desktop (its TransportConnectionHandler
//! and incoming command classes): the Teams phones paired with this PC,
//! listed on Settings ▸ Devices ▸ Manage devices.
//!
//! - A phone's `broadcast` is answered with this PC's name once the phone
//!   is heard nearby over Bluetooth. A phone's own claim to be wired is not
//!   taken as proof: the message comes through the service, not a cable.
//! - Its `pair` is taken when it carries the salt last heard from it (never
//!   0, the salt before any beacon was heard), or once it's heard nearby;
//!   then Teams asks the user (Connect / Cancel, 50 s) and on Connect keeps
//!   it as Connected and answers `{accepted, salt}`.
//! - A connected phone gets a `keepalive` every 30 s while it's near; two
//!   misses (or not heard) disconnect it (`lock`), and hearing it again
//!   reconnects it (`keepalive`, `unlock`).
//! - Disconnect (Teams' unpairDevice) sends `unpair` and forgets it; a
//!   phone's own `unpair` forgets it too.
//!
//! The list is kept as Teams keeps it (`BTPairedDevices`, without the
//! connection status: every phone starts disconnected).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use teams_cli::api::better_together::{self as bt, Endpoint, Message, PairedDevice, command};
use teams_cli::api::client::TeamsClient;

use crate::backend::{calling::qobject, runtime};

// Its decisions, apart from the commands sent over the service, the phone
// scans and the Qt-thread glue below, so they're measured and unit-tested.
#[path = "better_together_logic.rs"]
mod logic;
use logic::*;

type Qt = cxx_qt::CxxQtThread<qobject::CallBackend>;

/// Teams' local storage key for the list.
const STORE_KEY: &str = "BTPairedDevices";

struct State {
    devices: Vec<PairedDevice>,
    /// The salt last heard from a phone (Teams' currentSalt; 0 at first).
    salt: u16,
    /// Each phone's Better Together URL, from its commands or the registrar.
    urls: HashMap<String, String>,
    seq: u64,
    /// The pairing waiting for the user.
    prompt: Option<tokio::sync::oneshot::Sender<bool>>,
    /// Responses awaited, by the command's cause id.
    waiting: HashMap<String, tokio::sync::oneshot::Sender<serde_json::Value>>,
    /// Keep-alive misses in a row per phone.
    misses: HashMap<String, u8>,
}

static STATE: std::sync::LazyLock<Mutex<State>> = std::sync::LazyLock::new(|| {
    Mutex::new(State {
        devices: Vec::new(),
        salt: 0,
        urls: HashMap::new(),
        seq: 0,
        prompt: None,
        waiting: HashMap::new(),
        misses: HashMap::new(),
    })
});
static QT: std::sync::OnceLock<Qt> = std::sync::OnceLock::new();

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// This PC as Better Together's commands use it: its phones and what it
/// knows of them, its endpoint, the Bluetooth scan, the pairing prompt and
/// the kept list ([`Desktop`]); a trait, so tests stand in for it.
trait ThisPc: Sync {
    /// The paired phones and what this PC knows of them.
    fn state(&self) -> std::sync::MutexGuard<'_, State>;
    /// This PC's Better Together endpoint and the registrar that lists the
    /// user's others, once its Trouter socket is up.
    fn endpoint(&self) -> Option<(Endpoint, String)>;
    /// The user's (`oid`) phone `id` heard nearby (its beacon matching the
    /// endpoint or `signature`) within the scan's time.
    fn hear(
        &self,
        oid: &str,
        id: &str,
        signature: Option<i64>,
    ) -> impl Future<Output = Option<bt::Companion>> + Send;
    /// Ask the user about pairing phone `name` (Connect / Cancel); None
    /// takes the question away.
    fn prompt(&self, name: Option<&str>);
    /// The list changed: keep it and show it.
    fn changed(&self);
}

/// This PC: the app's list, its Trouter socket, Bluetooth and the Qt thread.
struct Desktop;

impl ThisPc for Desktop {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        state()
    }

    fn endpoint(&self) -> Option<(Endpoint, String)> {
        teams_cli::trouter::better_together_endpoint()
    }

    async fn hear(&self, oid: &str, id: &str, signature: Option<i64>) -> Option<bt::Companion> {
        let since = Instant::now();
        // (Stopped when the check ends or is dropped midway, review M7a.)
        let _scan = crate::room_ble::ScanGuard::start(crate::room_ble::ScanFor::Companion);
        let deadline = since + Duration::from_secs(bt::PROXIMITY_SCAN_SECS);
        loop {
            if let Some(c) = crate::room_ble::companions()
                .into_iter()
                .find(|(c, at)| *at >= since && c.oid == oid && c.matches(id, signature))
                .map(|(c, _)| c)
            {
                return Some(c);
            }
            if Instant::now() >= deadline {
                return None;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }

    fn prompt(&self, name: Option<&str>) {
        if let Some(qt) = QT.get() {
            let n = name.unwrap_or_default().to_string();
            let _ = qt.queue(move |mut this| {
                this.as_mut()
                    .better_together_pair_request(cxx_qt_lib::QString::from(n.as_str()))
            });
        }
    }

    fn changed(&self) {
        let s = state();
        bt::set_paired_ids(s.devices.iter().map(|d| d.end_point_id.clone()).collect());
        let stored = bt::store_devices(&s.devices);
        drop(s);
        if let Err(e) = crate::backend::update_settings(|map| {
            map.insert(STORE_KEY.into(), serde_json::Value::String(stored));
        }) {
            tracing::warn!("Better Together: saving the paired devices: {e:#}");
        }
        if let Some(qt) = QT.get() {
            let _ = qt.queue(|mut this| this.as_mut().better_together_changed());
        }
    }
}

/// The paired phones for Manage devices: [{endPointId, deviceName,
/// clientType, clientVersion, connectionType, connectionStatus}].
pub fn devices_json() -> String {
    devices_json_of(&state().devices)
}

fn set_status(pc: &impl ThisPc, id: &str, status: u8) -> bool {
    let Some(was) = set_status_in(&mut pc.state().devices, id, status) else {
        return false;
    };
    if was != status {
        tracing::info!(status, "Better Together: phone status changed");
        pc.changed();
    }
    true
}

/// Start: the stored list (all disconnected), the commands from Trouter
/// and the reconnection of phones heard nearby.
pub fn start(qt: Qt) {
    if QT.set(qt).is_err() {
        return;
    }
    let stored = crate::backend::load_settings()
        .get(STORE_KEY)
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    state().devices = bt::load_devices(&stored);
    bt::set_paired_ids(
        state()
            .devices
            .iter()
            .map(|d| d.end_point_id.clone())
            .collect(),
    );
    let mut events = teams_cli::event_hub::subscribe();
    runtime().spawn(async move {
        use tokio::sync::broadcast::error::RecvError;
        loop {
            match events.recv().await {
                Ok(ev) if ev.kind == teams_cli::event_hub::EventKind::BetterTogether => {
                    match serde_json::from_str::<Message>(&ev.json) {
                        Ok(m) => {
                            tokio::spawn(on_command(&Desktop, m));
                        }
                        Err(e) => tracing::info!("Better Together: unreadable command: {e}"),
                    }
                }
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return,
            }
        }
    });
    // Teams' keep-alive and its continuous scan for paired phones.
    runtime().spawn(async {
        loop {
            tokio::time::sleep(Duration::from_secs(bt::KEEP_ALIVE_SECS)).await;
            keep_alive_round(&Desktop).await;
        }
    });
}

/// This PC's endpoint, once its Trouter socket is up.
fn me(pc: &impl ThisPc) -> Option<Endpoint> {
    pc.endpoint().map(|(ep, _)| ep)
}

fn response_salt(pc: &impl ThisPc) -> serde_json::Value {
    salt_answer(pc.state().salt, None)
}

/// The salt answer with an error code.
fn refusal(pc: &impl ThisPc, code: &str) -> serde_json::Value {
    salt_answer(pc.state().salt, Some(code))
}

async fn client() -> Option<(reqwest::Client, String)> {
    let c = TeamsClient::new().await.ok()?;
    let token = c.skype_token_value().ok()?;
    Some((c.http().clone(), token))
}

/// A phone's URL: the one its commands came from, else the registrar's.
async fn url_of(pc: &impl ThisPc, id: &str) -> Option<String> {
    let known = pc.state().urls.get(id).cloned();
    if let Some(u) = known {
        return Some(u);
    }
    let (http, token) = client().await?;
    let registrar = pc.endpoint().map(|(_, r)| r)?;
    let peers = bt::discover(&http, &token, &registrar).await.ok()?;
    let mut s = pc.state();
    for p in &peers {
        s.urls.insert(p.id.clone(), p.url.clone());
    }
    s.urls.get(id).cloned()
}

/// Send a command to a phone; with `wait`, the phone's response.
async fn send(
    pc: &impl ThisPc,
    id: &str,
    name: &str,
    details: serde_json::Value,
    wait: Option<Duration>,
) -> Result<serde_json::Value, String> {
    let me = me(pc).ok_or("not connected")?;
    let url = url_of(pc, id).await.ok_or("the phone isn't reachable")?;
    let (http, token) = client().await.ok_or("not signed in")?;
    let details = outgoing_details(details, id, name);
    let seq = {
        let mut s = pc.state();
        s.seq += 1;
        s.seq
    };
    let msg = me.message(name, &details, seq);
    let rx = wait.map(|_| {
        let (tx, rx) = tokio::sync::oneshot::channel();
        pc.state().waiting.insert(msg.cause_id().to_string(), tx);
        rx
    });
    let (status, body) = bt::send(&http, &token, &url, &msg)
        .await
        .map_err(|e| format!("{e:#}"))?;
    tracing::info!(command = name, status, "Better Together: command sent");
    if !(200..300).contains(&status) {
        pc.state().waiting.remove(msg.cause_id());
        return Err(format!("{status} {body}"));
    }
    match (rx, wait) {
        (Some(rx), Some(w)) => {
            let r = tokio::time::timeout(w, rx).await;
            pc.state().waiting.remove(msg.cause_id());
            match r {
                Ok(Ok(v)) => response_result(v),
                _ => Err("no response".into()),
            }
        }
        _ => Ok(serde_json::json!({})),
    }
}

async fn respond(pc: &impl ThisPc, to: &Message, ok: bool, result: serde_json::Value) {
    let Some(me) = me(pc) else { return };
    let url = if to.transport_details.url.is_empty() {
        url_of(pc, &to.registration_id).await.unwrap_or_default()
    } else {
        to.transport_details.url.clone()
    };
    let Some((http, token)) = client().await else {
        return;
    };
    let seq = {
        let mut s = pc.state();
        s.seq += 1;
        s.seq
    };
    let msg = me.message(
        command::RESPONSE,
        &bt::response_details(to, ok, result),
        seq,
    );
    match bt::send(&http, &token, &url, &msg).await {
        Ok((status, _)) => {
            tracing::info!(to = %to.command, ok, status, "Better Together: response sent")
        }
        Err(e) => tracing::info!("Better Together: response to {}: {e:#}", to.command),
    }
}

/// Teams' checkProximity: hear the phone (the user's beacon matching its
/// endpoint) within 15 s, and learn its salt. A phone that says it's wired
/// is scanned for like any other: the claim is its own, carried over the
/// service.
async fn check_proximity(pc: &impl ThisPc, id: &str, signature: Option<i64>) -> bool {
    let oid = match TeamsClient::new().await.ok().and_then(|c| c.object_id()) {
        Some(o) => o.to_ascii_lowercase(),
        None => return false,
    };
    match pc.hear(&oid, id, signature).await {
        Some(c) => {
            if let Some(salt) = c.salt {
                let mut s = pc.state();
                if s.salt != salt {
                    tracing::info!("Better Together: salt updated");
                    s.salt = salt;
                }
            }
            tracing::info!(rssi = c.rssi, "Better Together: phone nearby");
            true
        }
        None => {
            tracing::info!("Better Together: phone not heard nearby");
            false
        }
    }
}

async fn on_command(pc: &impl ThisPc, m: Message) {
    let details = m.details();
    let id = m.registration_id.clone();
    // Where a phone's commands come from is kept for the phones paired
    // here only: an unpaired sender naming a paired phone's id can't
    // redirect what goes to that phone (answers go to the sender's own
    // address, `respond`).
    if !m.transport_details.url.is_empty() {
        let mut s = pc.state();
        if s.devices.iter().any(|d| d.end_point_id == id) {
            s.urls.insert(id.clone(), m.transport_details.url.clone());
        }
    }
    let signature = details.get("endpointSignature").and_then(|v| v.as_i64());
    tracing::info!(command = %m.command, "Better Together: command");
    match m.name().as_str() {
        command::RESPONSE => {
            let cause = details
                .get("requestCauseId")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let waiting = pc.state().waiting.remove(&cause);
            if let Some(tx) = waiting {
                let _ = tx.send(details);
            }
        }
        command::BROADCAST => {
            if check_proximity(pc, &id, signature).await {
                let mut r = response_salt(pc);
                r["deviceName"] = bt::os_name().into();
                respond(pc, &m, true, r).await;
            } else {
                respond(pc, &m, false, refusal(pc, bt::ERROR_NOT_IN_PROXIMITY)).await;
            }
        }
        command::PAIR => on_pair(pc, m, details, signature).await,
        command::UNPAIR => {
            let known = forget(pc, &id);
            let r = if known {
                response_salt(pc)
            } else {
                refusal(pc, bt::ERROR_NOT_PAIRED)
            };
            respond(pc, &m, known, r).await;
        }
        command::AUTOPAIR => {
            if check_proximity(pc, &id, signature).await
                && set_status(pc, &id, bt::STATUS_CONNECTED)
            {
                pc.state().misses.remove(&id);
                respond(pc, &m, true, response_salt(pc)).await;
            } else {
                respond(pc, &m, false, refusal(pc, bt::ERROR_NOT_IN_PROXIMITY)).await;
            }
        }
        command::LOCKED | command::UNLOCKED => {
            let ok = set_status(pc, &id, lock_status(m.name() == command::LOCKED));
            let r = if ok {
                response_salt(pc)
            } else {
                refusal(pc, bt::ERROR_NOT_PAIRED)
            };
            respond(pc, &m, ok, r).await;
        }
        command::UPDATE_ENDPOINT => {
            let prev = details
                .get("previousEndpointId")
                .and_then(|v| v.as_str())
                .unwrap_or(&id)
                .to_string();
            let new_id = details
                .get("newEndpointId")
                .and_then(|v| v.as_str())
                .unwrap_or(&id)
                .to_string();
            // Only the phone itself moves its pairing: the sender is the
            // paired endpoint, or the new one heard nearby (as autopair
            // asks); never onto another paired phone's id.
            let allowed = endpoint_update_allowed(&id, &prev, &new_id)
                && (prev == id || check_proximity(pc, &id, signature).await);
            let ok = allowed
                && move_pairing(
                    &mut pc.state().devices,
                    &prev,
                    &new_id,
                    details.get("newEndpointDetails"),
                );
            if ok {
                pc.changed();
            }
            respond(pc, &m, ok, response_salt(pc)).await;
        }
        _ => {
            respond(pc, &m, false, refusal(pc, "INVALID_COMMAND")).await;
        }
    }
}

/// Teams' pair command (V9e): proximity, then the user's answer.
async fn on_pair(pc: &impl ThisPc, m: Message, details: serde_json::Value, signature: Option<i64>) {
    let id = m.registration_id.clone();
    let current = pc.state().salt;
    let near = salt_proves_near(&details, current) || check_proximity(pc, &id, signature).await;
    if !near {
        respond(pc, &m, false, refusal(pc, bt::ERROR_NOT_IN_PROXIMITY)).await;
        return;
    }
    let name = details
        .get("deviceName")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let (tx, rx) = tokio::sync::oneshot::channel();
    let busy = {
        let mut s = pc.state();
        let busy = s.prompt.is_some();
        if !busy {
            s.prompt = Some(tx);
        }
        busy
    };
    if busy {
        respond(
            pc,
            &m,
            false,
            refusal(pc, "Pairing request already pending"),
        )
        .await;
        return;
    }
    pc.prompt(Some(&name));
    let answer = tokio::time::timeout(Duration::from_secs(bt::PAIR_PROMPT_SECS), rx).await;
    pc.state().prompt = None;
    let outcome = pair_outcome(answer);
    pc.prompt(None);
    let mut r = response_salt(pc);
    match outcome {
        None => {
            let device = PairedDevice::from_pair(&id, &details);
            keep_paired(&mut pc.state(), device, &m.transport_details.url);
            tracing::info!("Better Together: phone paired");
            pc.changed();
            r["accepted"] = true.into();
            respond(pc, &m, true, r).await;
        }
        Some(why) => {
            tracing::info!(why, "Better Together: pairing turned down");
            r["accepted"] = false.into();
            r["errorCode"] = why.into();
            respond(pc, &m, false, r).await;
        }
    }
}

/// The user's answer to the pairing prompt (Connect / Cancel).
pub fn answer(accept: bool) {
    if let Some(tx) = state().prompt.take() {
        let _ = tx.send(accept);
    }
}

/// Teams' onDeviceUnpaired.
fn forget(pc: &impl ThisPc, id: &str) -> bool {
    let known = forget_in(&mut pc.state(), id);
    if known {
        tracing::info!("Better Together: phone unpaired");
        pc.changed();
    }
    known
}

/// Manage devices' Disconnect (Teams' unpairDevice): tell the phone and
/// forget it at once.
pub fn unpair(id: String) {
    let Some(salt) = disconnect(&Desktop, &id) else {
        return;
    };
    runtime().spawn(async move { tell_unpaired(&Desktop, &id, salt).await });
}

/// Manage devices' Disconnect here: phone `id` forgotten, if it was
/// paired; the salt answer the phone is then told.
fn disconnect(pc: &impl ThisPc, id: &str) -> Option<serde_json::Value> {
    if !pc.state().devices.iter().any(|d| d.end_point_id == id) {
        return None;
    }
    let salt = response_salt(pc);
    forget(pc, id);
    Some(salt)
}

/// Tell phone `id` it's unpaired (with `salt`, the answer it gets).
async fn tell_unpaired(pc: &impl ThisPc, id: &str, salt: serde_json::Value) {
    if let Err(e) = send(pc, id, command::UNPAIR, salt, None).await {
        tracing::info!("Better Together: unpair: {e}");
    }
}

/// Every 30 s: a keep-alive to each connected phone that's near (two
/// misses disconnect it, Teams' onProximityLost); a paired phone that's
/// disconnected and heard again is reconnected (keepalive, unlock).
async fn keep_alive_round(pc: &impl ThisPc) {
    let devices = pc.state().devices.clone();
    for d in devices {
        let near = check_proximity(pc, &d.end_point_id, d.endpoint_signature).await;
        let reply = if near {
            send(
                pc,
                &d.end_point_id,
                command::KEEP_ALIVE,
                response_salt(pc),
                Some(Duration::from_secs(60)),
            )
            .await
        } else {
            Err("not near".into())
        };
        // The phone no longer knows this PC (Teams' remove-out-of-sync
        // pairing): forget it here too.
        if let Err(e) = &reply
            && not_paired_answer(e)
        {
            forget(pc, &d.end_point_id);
            continue;
        }
        let alive = reply.is_ok();
        if d.connected() {
            let kept = keep_alive(&mut pc.state(), &d.end_point_id, alive);
            if kept == KeepAlive::Lost {
                tracing::info!("Better Together: proximity lost");
                // Teams' disconnect: a lock command, Locked once the phone
                // has it.
                let locked = send(pc, &d.end_point_id, command::LOCK, response_salt(pc), None)
                    .await
                    .is_ok();
                set_status(pc, &d.end_point_id, lost_status(locked));
            }
        } else if alive
            && send(
                pc,
                &d.end_point_id,
                command::UNLOCK,
                response_salt(pc),
                Some(Duration::from_secs(60)),
            )
            .await
            .is_ok()
        {
            tracing::info!("Better Together: reconnected");
            set_status(pc, &d.end_point_id, bt::STATUS_CONNECTED);
        }
    }
}

#[cfg(test)]
#[path = "better_together_commands_tests.rs"]
mod commands_tests;

#[cfg(test)]
#[path = "better_together_phone_tests.rs"]
mod phone_tests;
