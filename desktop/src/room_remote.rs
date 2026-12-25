// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Teams' room remote ("Control Room System") on the desktop
//! (`teams_cli::api::room_remote`): the room's side, as Teams Rooms does
//! it (RemoteControllerSessionManager, RemoteControllerConnectionHandler,
//! the RemoteControllerIncomingCommandFactory's commands and
//! RemoteControllerCallState).
//!
//! - A session for the meeting the room is in is accepted (only while
//!   it's in that meeting), and lasts only while the room stays in that
//!   meeting: when the call ends or the room is in another meeting, its
//!   sessions are dropped and their commands refused.
//! - `pair` is taken when it carries one of the room's recent beacon salts;
//!   the answer names the room, what a remote may do and the room's state.
//!   A session that sends a wrong salt [`MAX_BAD_SALTS`] times is dropped,
//!   and once a meeting's sessions have sent [`MAX_MEETING_BAD_SALTS`]
//!   wrong ones the room takes no more pairing for it. The room keeps at
//!   most [`MAX_SESSIONS`] sessions.
//! - A paired remote's commands work the room's own controls: mic, camera,
//!   captions, speaker volume (steps of 10; the lowest step mutes the
//!   speaker), the stage layout and leaving the meeting.
//! - The room tells its remotes when its state or its controls change.
//!
//! And the controller's side (Teams' CallRoomRemoteWrapper and
//! RemoteControllerSessionManager.createSession): Control Room System scans
//! for the room's beacon, starts a session with the room's account, waits
//! for the room to accept, pairs with the beacon's salt and shows the
//! room's remote; its buttons send the room commands, the room's updates
//! redraw it, and closing it ends the session (DELETE on the session).
//! Messages go through the call controller: each side posts to the active
//! session's `broadcast` link, which relays them to the other side's
//! `receive` link.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use cxx_qt_lib::QString;
use teams_cli::api::better_together::{self as bt, Message};
use teams_cli::api::client::TeamsClient;
use teams_cli::api::room_remote::{self as rr, Capabilities, RoomState, command, layout};
use teams_cli::event_hub::EventKind;

use crate::backend::{calling::qobject, runtime};

type Qt = cxx_qt::CxxQtThread<qobject::CallBackend>;

static QT: std::sync::OnceLock<Qt> = std::sync::OnceLock::new();

/// One remote session the room accepted.
#[derive(Debug, Clone, Default)]
struct RoomSession {
    /// The controller's endpoint id.
    controller: String,
    /// Where our messages go: the session's broadcast link at the
    /// service, which relays them to the controller.
    url: String,
    /// The controller's chain id for the session.
    chain: String,
    /// The meeting's chat the session was accepted for: it lasts only
    /// while the room is in that meeting.
    thread: String,
    /// Wrong salts sent to `pair` so far.
    bad_salts: u8,

    paired: bool,
}

/// Wrong pairing salts a session may send before it's dropped (a salt is
/// 16 bits: guessing needs many tries).
const MAX_BAD_SALTS: u8 = 3;

/// Wrong pairing salts one meeting's sessions may send, together, before
/// the room takes no more pairing for that meeting: a new session would
/// otherwise get [`MAX_BAD_SALTS`] fresh tries each time.
const MAX_MEETING_BAD_SALTS: u8 = 10;

/// Remote sessions the room keeps at once.
const MAX_SESSIONS: usize = 8;

/// A `pair` request's salt: a 16-bit number other than 0 (no salt, one
/// that isn't a number or one out of range is none).
fn pair_salt(details: &serde_json::Value) -> Option<u16> {
    details
        .get("salt")
        .and_then(|s| s.as_array())
        .and_then(|a| a.first())
        .and_then(|v| v.as_u64())
        .and_then(|s| u16::try_from(s).ok())
        .filter(|s| *s != 0)
}

impl RoomSession {
    /// Count a wrong salt; true when the session has used up its tries.
    fn bad_salt(&mut self) -> bool {
        self.bad_salts = self.bad_salts.saturating_add(1);
        self.bad_salts >= MAX_BAD_SALTS
    }
}

/// Whether a session may still work the room: the room is in a call
/// (`state` connected, or connecting again as on a rejoin) and it's the
/// session's meeting (`thread`). Commands also need the call connected
/// (`run_command`).
fn in_meeting(s: &RoomSession, state: &str, thread: &str) -> bool {
    matches!(state, "connected" | "connecting") && !s.thread.is_empty() && s.thread == thread
}

/// Drop the sessions that are no longer for the meeting the room is in;
/// how many were dropped.
fn keep_meeting_sessions(
    sessions: &mut HashMap<String, RoomSession>,
    state: &str,
    thread: &str,
) -> usize {
    let before = sessions.len();
    sessions.retain(|_, s| in_meeting(s, state, thread));
    before - sessions.len()
}

/// Drop the sessions of a meeting the room has left.
async fn prune_sessions(h: &impl RoomCall) {
    let Some((state, thread)) = h.call().await else {
        return;
    };
    let mut r = h.side();
    let dropped = keep_meeting_sessions(&mut r.sessions, &state, &thread);
    if dropped > 0 {
        tracing::info!(dropped, "room remote: sessions ended with their meeting");
    }
    if r.sessions.is_empty() {
        r.told_state = None;
        r.told_caps = None;
    }
}

#[derive(Default)]
struct RoomSide {
    /// By session id.
    sessions: HashMap<String, RoomSession>,
    seq: u64,
    /// What the paired remotes were last told.
    told_state: Option<RoomState>,
    told_caps: Option<Capabilities>,
    /// Wrong pairing salts so far, by meeting (its chat's thread id), for
    /// the meeting the room is in.
    meeting_bad_salts: HashMap<String, u8>,
}

impl RoomSide {
    /// Whether the room takes a new session for meeting `thread`: not
    /// once that meeting's sessions have sent too many wrong salts, nor
    /// with [`MAX_SESSIONS`] sessions already.
    fn takes_session(&self, thread: &str) -> bool {
        !self.pairing_closed(thread) && self.sessions.len() < MAX_SESSIONS
    }

    /// Whether meeting `thread`'s sessions have used up its wrong salts.
    fn pairing_closed(&self, thread: &str) -> bool {
        self.meeting_bad_salts
            .get(thread)
            .is_some_and(|n| *n >= MAX_MEETING_BAD_SALTS)
    }

    /// Count a wrong salt from session `id`, for it and for its meeting;
    /// true when the session is to be dropped (its tries or its meeting's
    /// are used up).
    fn wrong_salt(&mut self, id: &str) -> bool {
        let Some(s) = self.sessions.get_mut(id) else {
            return false;
        };
        s.paired = false;
        let spent = s.bad_salt();
        let n = self.meeting_bad_salts.entry(s.thread.clone()).or_default();
        *n = n.saturating_add(1);
        spent || *n >= MAX_MEETING_BAD_SALTS
    }

    /// Take session `id`, pushed as `s`, for its meeting (only that
    /// meeting's wrong salts are kept), unless the room takes no more
    /// sessions for it.
    fn add_session(&mut self, id: String, s: &rr::IncomingSession) -> bool {
        // Only this meeting's wrong salts are kept.
        self.meeting_bad_salts.retain(|t, _| *t == s.thread_id);
        if !self.takes_session(&s.thread_id) {
            tracing::info!(
                sessions = self.sessions.len(),
                "room remote: no more sessions for this meeting, session ignored"
            );
            return false;
        }
        self.sessions.insert(
            id,
            RoomSession {
                controller: s.controller_endpoint.clone(),
                chain: s.chain_id.clone(),
                thread: s.thread_id.clone(),
                ..Default::default()
            },
        );
        true
    }

    /// Session `id`'s acceptance answered (`reply`): taken, its messages
    /// go to the session's broadcast link; turned down or failed, the
    /// session is dropped.
    fn accepted(&mut self, id: &str, reply: anyhow::Result<(u16, String)>) {
        match reply {
            Ok((status, reply)) if (200..300).contains(&status) => {
                tracing::info!(status, "room remote: session accepted");
                tracing::debug!(%reply, "room remote: acceptance reply");
                let links = serde_json::from_str(&reply)
                    .ok()
                    .and_then(|v| rr::active_links(&v));
                if let (Some(sess), Some((broadcast, _))) = (self.sessions.get_mut(id), links) {
                    sess.url = broadcast;
                }
            }
            Ok((status, reply)) => {
                tracing::info!(status, "room remote: acceptance turned down");
                tracing::debug!(%reply, "room remote: acceptance reply");
                self.sessions.remove(id);
            }
            Err(e) => {
                tracing::info!("room remote: accepting failed: {e:#}");
                self.sessions.remove(id);
            }
        }
    }

    /// What command `m` on session `id` comes to, the room's call being in
    /// `state` in meeting `thread`: only while the room is still in the
    /// session's meeting (else the session is dropped); a paired session's
    /// controls only. The command's chain id becomes the session's.
    fn command_gate(&mut self, id: &str, m: &Message, state: &str, thread: &str) -> Gate {
        if !self
            .sessions
            .get(id)
            .is_some_and(|s| in_meeting(s, state, thread))
        {
            self.sessions.remove(id);
            tracing::info!(command = %m.command, "room remote: the session's meeting is over, command refused");
            return Gate::Refused;
        }
        if let Some(s) = self.sessions.get_mut(id)
            && !m.debug_content.chain_id.is_empty()
        {
            s.chain = m.debug_content.chain_id.clone();
        }
        let name = m.name();
        if name == command::RESPONSE {
            return Gate::Response;
        }
        if name == command::PAIR {
            return Gate::Pair;
        }
        if name == command::UNPAIR {
            if let Some(s) = self.sessions.get_mut(id) {
                s.paired = false;
            }
            return Gate::Unpaired;
        }
        if !self.sessions.get(id).is_some_and(|s| s.paired) {
            return Gate::NotPaired;
        }
        Gate::Run(name)
    }

    /// Whether session `id`'s pairing (its `details`) is taken: not once
    /// the meeting's sessions have used up their wrong salts, and only with
    /// a salt `salt_valid` takes. A wrong one is counted: Err(true) when
    /// the session is to be dropped.
    fn pairing(
        &mut self,
        id: &str,
        details: &serde_json::Value,
        salt_valid: impl Fn(u32) -> bool,
    ) -> Result<(), bool> {
        // Not once the meeting's sessions have used up their wrong salts.
        let closed = self
            .sessions
            .get(id)
            .is_some_and(|s| self.pairing_closed(&s.thread));
        let valid = !closed && pair_salt(details).is_some_and(|s| salt_valid(u32::from(s)));
        tracing::info!(valid, closed, "room remote: pairing");
        if valid {
            Ok(())
        } else {
            Err(self.wrong_salt(id))
        }
    }

    /// Session `id` paired: the room's `state` and `caps` are what its
    /// remotes were told.
    fn paired(&mut self, id: &str, state: &RoomState, caps: &Capabilities) {
        if let Some(s) = self.sessions.get_mut(id) {
            s.paired = true;
        }
        self.told_state = Some(state.clone());
        self.told_caps = Some(caps.clone());
    }

    /// The paired sessions.
    fn paired_ids(&self) -> Vec<String> {
        self.sessions
            .iter()
            .filter(|(_, s)| s.paired)
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// The next message to session `id`: its sequence number, and where it
    /// goes (the session's broadcast link and chain) when it has a link.
    fn next_message(&mut self, id: &str) -> Option<(String, u64, String)> {
        self.seq += 1;
        let seq = self.seq;
        match self.sessions.get(id) {
            Some(s) if !s.url.is_empty() => Some((s.url.clone(), seq, s.chain.clone())),
            _ => None,
        }
    }

    /// What the paired remotes are to be told of the room now (`state`,
    /// `caps`): once something changed since they were last told, the
    /// capabilities' update (if they changed) and the paired sessions; it
    /// is then what they were told.
    fn changes_to_tell(
        &mut self,
        state: &RoomState,
        caps: &Capabilities,
    ) -> Option<(Option<serde_json::Value>, Vec<String>)> {
        let caps_update = self.told_caps.as_ref().and_then(|c| caps.update_from(c));
        let state_changed = self.told_state.as_ref() != Some(state);
        if caps_update.is_none() && !state_changed {
            return None;
        }
        self.told_caps = Some(caps.clone());
        self.told_state = Some(state.clone());
        Some((caps_update, self.paired_ids()))
    }
}

/// Whether the room takes a session for meeting `wanted`: its call is
/// connected (`state`) in that very meeting (`thread`).
fn in_that_meeting(state: &str, thread: &str, wanted: &str) -> bool {
    state == "connected" && !thread.is_empty() && thread == wanted
}

static ROOM: std::sync::LazyLock<Mutex<RoomSide>> = std::sync::LazyLock::new(Default::default);

fn room() -> std::sync::MutexGuard<'static, RoomSide> {
    ROOM.lock().unwrap_or_else(|e| e.into_inner())
}

/// Run `f` on the Qt thread and wait for its result.
async fn on_qt<T: Send + 'static>(
    f: impl FnOnce(std::pin::Pin<&mut qobject::CallBackend>) -> T + Send + 'static,
) -> Option<T> {
    let qt = QT.get()?;
    let (tx, rx) = tokio::sync::oneshot::channel();
    qt.queue(move |this| {
        let _ = tx.send(f(this));
    })
    .ok()?;
    rx.await.ok()
}

async fn client() -> Option<(reqwest::Client, String)> {
    let c = TeamsClient::new().await.ok()?;
    let token = c.skype_token_value().ok()?;
    Some((c.http().clone(), token))
}

/// The room as its side reads and works it: its sessions, and its call
/// window on the Qt thread ([`QtRoom`]); a trait, so tests stand in for
/// the room.
trait RoomCall: Sync {
    /// The room's sessions and what its remotes were told.
    fn side(&self) -> std::sync::MutexGuard<'_, RoomSide>;
    /// Room mode is on.
    fn is_room(&self) -> bool;
    /// Whether `token` is one of the room's recent beacon salts.
    fn salt_valid(&self, token: u32) -> bool;
    /// The room's call: its state and its meeting's chat.
    fn call(&self) -> impl Future<Output = Option<(String, String)>> + Send;
    /// The room's controls as a remote sees them, and its call's state.
    fn now(&self) -> impl Future<Output = Option<(RoomState, Capabilities, String)>> + Send;
    /// Work one of the room's controls.
    fn act(&self, act: RoomAct) -> impl Future<Output = ()> + Send;
}

/// This room: the call window on the Qt thread.
struct QtRoom;

impl RoomCall for QtRoom {
    fn side(&self) -> std::sync::MutexGuard<'_, RoomSide> {
        room()
    }

    fn is_room(&self) -> bool {
        teams_cli::calling::room_mode::is_active()
    }

    fn salt_valid(&self, token: u32) -> bool {
        crate::room_host::salt_valid(token)
    }

    async fn call(&self) -> Option<(String, String)> {
        on_qt(|_| {
            (
                crate::backend::calling::call_state().to_string(),
                crate::backend::calling::call_thread_id().to_string(),
            )
        })
        .await
    }

    async fn now(&self) -> Option<(RoomState, Capabilities, String)> {
        let captions = crate::backend::call_has_captions().await;
        on_qt(move |_| {
            let sharing = crate::backend::calling::room_remote_content();
            let current = crate::backend::calling::room_remote_layout().to_string();
            let video_allowed = crate::room_host::settings().video_allowed;
            let (layouts, shown) = room_layouts(sharing, &current);
            let state = RoomState {
                muted: crate::backend::calling::call_muted()
                    || !crate::backend::calling::call_has_audio(),
                camera: crate::backend::calling::call_camera_on(),
                captions: crate::backend::calling::call_captions_on(),
                layout: shown.to_string(),
            };
            let caps = Capabilities {
                mute: true,
                camera: video_allowed,
                captions,
                layouts,
            };
            (
                state,
                caps,
                crate::backend::calling::call_state().to_string(),
            )
        })
        .await
    }

    async fn act(&self, act: RoomAct) {
        match act {
            RoomAct::Mute(mute) => {
                on_qt(move |this| this.room_remote_set_muted(mute)).await;
            }
            RoomAct::ToggleCamera => {
                on_qt(|this| this.toggle_camera()).await;
            }
            RoomAct::Captions(on) => {
                on_qt(move |this| this.set_captions(on)).await;
            }
            RoomAct::Volume(up) => {
                on_qt(move |this| this.room_remote_volume(up)).await;
            }
            RoomAct::Leave => {
                on_qt(|this| this.hang_up()).await;
            }
            RoomAct::Layout(view) => {
                on_qt(move |this| this.room_remote_layout_requested(QString::from(view))).await;
            }
        }
    }
}

/// Start listening for room remote sessions and their messages.
pub fn start(qt: Qt) {
    if QT.set(qt).is_err() {
        return;
    }
    let mut events = teams_cli::event_hub::subscribe();
    runtime().spawn(async move {
        use tokio::sync::broadcast::error::RecvError;
        loop {
            match events.recv().await {
                Ok(ev)
                    if ev.kind == EventKind::Call
                        && ev.json.contains("\"sessionNotification\"") =>
                {
                    if let Some(s) = rr::incoming_session(&ev.json) {
                        tokio::spawn(on_incoming_session(&QtRoom, s));
                    }
                }
                Ok(ev) if ev.kind == EventKind::RoomRemote => {
                    tokio::spawn(on_message(&QtRoom, ev.json));
                }
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return,
            }
        }
    });
    // The room tells its remotes of changes (Teams Rooms sends them as its
    // controls change).
    runtime().spawn(async {
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            if room().sessions.is_empty() {
                continue;
            }
            prune_sessions(&QtRoom).await;
            if room().sessions.values().any(|s| s.paired) {
                tell_changes(&QtRoom).await;
            }
        }
    });
}

// ---- The room's side ----

/// The stage layouts a remote may pick (the content ones while something
/// is shared) and the one shown, from the call window's view (`current`).
fn room_layouts(sharing: bool, current: &str) -> (Vec<String>, &'static str) {
    let mut layouts = vec![layout::GALLERY.to_string()];
    if sharing {
        layouts.push(layout::CONTENT.to_string());
        layouts.push(layout::CONTENT_AND_GALLERY.to_string());
    }
    let shown = match (current, sharing) {
        ("focus", true) => layout::CONTENT,
        (_, true) => layout::CONTENT_AND_GALLERY,
        _ => layout::GALLERY,
    };
    (layouts, shown)
}

/// The room's side (Teams Rooms' onProxiedPushNotificaton and
/// RemoteControllerSessionManager.addSession): a session for the meeting
/// the room is in is accepted.
async fn on_incoming_session(h: &impl RoomCall, s: rr::IncomingSession) {
    tracing::info!(command = %s.command, "room remote: incoming session");
    if !h.is_room() {
        tracing::info!("room remote: not a room, session ignored");
        return;
    }
    let Some((state, thread)) = h.call().await else {
        return;
    };
    if !in_that_meeting(&state, &thread, &s.thread_id) {
        tracing::info!(%state, same_meeting = (thread == s.thread_id), "room remote: not in that meeting, session ignored");
        return;
    }
    let Some((surl, _)) = teams_cli::trouter::current_endpoint() else {
        return;
    };
    let Some(session) = rr::session_id_of(&s.accept) else {
        tracing::info!("room remote: no session id in the accept link");
        return;
    };
    let Some((http, token)) = client().await else {
        return;
    };
    let debug = rr::Debug {
        chain_id: s.chain_id.clone(),
        cause_id: rr::teams_id(),
    };
    let me = teams_cli::trouter::registrar::calling_registration_id();
    let body = rr::acceptance_body(
        &rr::session_link(&surl, &session, "receive"),
        &rr::session_link(&surl, &session, "end"),
        me,
        &debug,
    );
    let taken = h.side().add_session(session.clone(), &s);
    if !taken {
        return;
    }
    let reply = rr::post(&http, &token, &s.accept, &body, &s.chain_id).await;
    h.side().accepted(&session, reply);
}

/// A message on one of our session links, or a session command on the
/// Better Together path.
async fn on_message(h: &impl RoomCall, json: String) {
    let (our_session, room_endpoint) = {
        let r = remote();
        (r.session.clone(), r.room_endpoint.clone())
    };
    match route_message(&json, &our_session, &room_endpoint) {
        Routed::Controller(path, body) => controller_message(&path, body).await,
        Routed::End(id) => {
            h.side().sessions.remove(&id);
        }
        Routed::Room(session, m) => {
            if h.is_room() {
                room_command(h, session, m).await;
            }
        }
        Routed::Nothing => {}
    }
}

/// Where a message on one of our session links (or a Better Together
/// session command) goes.
#[derive(Debug)]
enum Routed {
    /// Ours as the controller (our session's links, or the paired room):
    /// its path and body.
    Controller(String, serde_json::Value),
    /// A room session ended.
    End(String),
    /// A command to the room, on a session's link (or none).
    Room(Option<String>, Message),
    Nothing,
}

/// Route a message (`{url, body}`): ours as the controller when it's on our
/// session (`our_session`) or, with no session, from the paired room
/// (`room_endpoint`); else a room session's end, or a command to the room.
fn route_message(json: &str, our_session: &str, room_endpoint: &str) -> Routed {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let url = v
        .get("url")
        .and_then(|u| u.as_str())
        .unwrap_or_default()
        .to_string();
    let body = v.get("body").cloned().unwrap_or_default();
    let path = url
        .split("/bettertogether")
        .nth(1)
        .unwrap_or_default()
        .to_string();
    tracing::info!(%path, command = ?body.get("command"), "room remote: message");
    tracing::debug!(%body, "room remote: message body");
    let session = path
        .strip_prefix("/session/")
        .and_then(|p| p.split('/').next())
        .map(str::to_string);
    // Ours as the controller: our session's links, or the paired room.
    let ours = {
        let from = body
            .get("registrationId")
            .and_then(|f| f.as_str())
            .unwrap_or_default();
        (!our_session.is_empty() && session.as_deref() == Some(our_session))
            || (session.is_none() && !room_endpoint.is_empty() && from == room_endpoint)
    };
    if ours {
        return Routed::Controller(path, body);
    }
    if path.ends_with("/end") {
        return match session {
            Some(id) => {
                tracing::info!("room remote: session ended");
                Routed::End(id)
            }
            None => Routed::Nothing,
        };
    }
    match serde_json::from_value::<Message>(body) {
        Ok(m) => Routed::Room(session, m),
        Err(_) => Routed::Nothing,
    }
}

/// The session a command belongs to: the link it came to, else the one
/// with its sender. A session's link takes its own controller's commands
/// only: another sender's are refused there.
fn session_of(r: &RoomSide, link: Option<String>, m: &Message) -> Option<String> {
    if let Some(s) = link.as_ref().and_then(|id| r.sessions.get(id)) {
        return (s.controller == m.registration_id)
            .then(|| link.clone())
            .flatten();
    }
    r.sessions
        .iter()
        .find(|(_, s)| s.controller == m.registration_id)
        .map(|(id, _)| id.clone())
}

async fn room_command(h: &impl RoomCall, link: Option<String>, m: Message) {
    let found = session_of(&h.side(), link, &m);
    let Some(id) = found else {
        tracing::info!(command = %m.command, "room remote: command outside a session");
        return;
    };
    // Only while the room is still in the session's meeting.
    let Some((state, thread)) = h.call().await else {
        return;
    };
    let gate = h.side().command_gate(&id, &m, &state, &thread);
    match gate {
        Gate::Refused | Gate::Response => {}
        Gate::Pair => pair(h, &id, &m).await,
        Gate::Unpaired => respond(h, &id, &m, Ok(serde_json::json!({}))).await,
        Gate::NotPaired => {
            respond(
                h,
                &id,
                &m,
                Err((bt::ERROR_NOT_PAIRED, "Device is not paired".to_string())),
            )
            .await;
        }
        Gate::Run(name) => {
            let result = run_command(h, &name).await;
            respond(h, &id, &m, result).await;
        }
    }
}

/// What a command on a room session comes to ([`RoomSide::command_gate`]).
#[derive(Debug, PartialEq, Eq)]
enum Gate {
    /// The session's meeting is over: the session is dropped, the command
    /// refused.
    Refused,
    /// A response to one of ours: nothing to do.
    Response,
    Pair,
    /// Unpaired: answered.
    Unpaired,
    /// A control from a session that isn't paired: refused.
    NotPaired,
    /// A paired session's control.
    Run(String),
}

/// Teams Rooms' RemoteControllerPairCommand.
async fn pair(h: &impl RoomCall, id: &str, m: &Message) {
    let details = m.details();
    let checked = h.side().pairing(id, &details, |t| h.salt_valid(t));
    if let Err(spent) = checked {
        respond(
            h,
            id,
            m,
            Err(("INVALID_SALT", "Invalid salt received".to_string())),
        )
        .await;
        if spent {
            tracing::info!("room remote: too many wrong salts, session dropped");
            h.side().sessions.remove(id);
        }
        return;
    }
    let Some((state, caps, _)) = h.now().await else {
        return;
    };
    let config = teams_cli::config::Config::load().ok();
    let name = config
        .as_ref()
        .and_then(|c| c.display_name())
        .unwrap_or_default();
    let info = rr::RoomInfo {
        client_type: "desktop".into(),
        client_version: format!(
            "{}/{}",
            env!("CARGO_PKG_VERSION"),
            env!("CARGO_PKG_VERSION")
        ),
        device_name: hostname(),
        endpoint_id: teams_cli::trouter::registrar::calling_registration_id().to_string(),
        user_display_name: name,
        user_object_id: config.and_then(|c| c.object_id()).unwrap_or_default(),
    };
    h.side().paired(id, &state, &caps);
    respond(h, id, m, Ok(rr::pair_result(&info, &caps, &state))).await;
}

fn hostname() -> String {
    std::fs::read_to_string("/etc/hostname")
        .map(|h| h.trim().to_string())
        .unwrap_or_default()
}

/// What one of the room's controls does (`room_command_act`).
#[derive(Debug, PartialEq, Eq)]
enum RoomAct {
    Mute(bool),
    ToggleCamera,
    Captions(bool),
    Volume(bool),
    Leave,
    /// The call window's view: "focus" or "gallery".
    Layout(&'static str),
}

/// Teams Rooms' command classes' checks: what command `name` does to the
/// room in `state` with `caps` while its call is `call`, or why not.
fn room_command_act(
    name: &str,
    state: &RoomState,
    caps: &Capabilities,
    call: &str,
) -> Result<RoomAct, (&'static str, String)> {
    if call != "connected" {
        return Err(("NO_ACTIVE_CALL", "No active call going on.".into()));
    }
    fn lower(s: &str) -> String {
        s.to_ascii_lowercase()
    }
    let already = |what: &str| Err(("STATE_ALREADY_SET", format!("State already set {what}")));
    let not_allowed = || {
        Err((
            "ACTION_NOT_ALLOWED",
            format!("Action is disabled for current command={name}."),
        ))
    };
    if name == lower(command::MUTE) || name == lower(command::UNMUTE) {
        if !caps.mute {
            return not_allowed();
        }
        let mute = name == lower(command::MUTE);
        if state.muted == mute {
            return already("mute");
        }
        return Ok(RoomAct::Mute(mute));
    }
    if name == lower(command::CAMERA_ON) || name == lower(command::CAMERA_OFF) {
        if !caps.camera {
            return not_allowed();
        }
        let on = name == lower(command::CAMERA_ON);
        if state.camera == on {
            return already("camera");
        }
        return Ok(RoomAct::ToggleCamera);
    }
    if name == lower(command::CAPTIONS_ON) || name == lower(command::CAPTIONS_OFF) {
        if !caps.captions {
            return not_allowed();
        }
        let on = name == lower(command::CAPTIONS_ON);
        if state.captions == on {
            return already("captions");
        }
        return Ok(RoomAct::Captions(on));
    }
    if name == lower(command::VOLUME_UP) || name == lower(command::VOLUME_DOWN) {
        return Ok(RoomAct::Volume(name == lower(command::VOLUME_UP)));
    }
    if name == lower(command::LEAVE_MEETING) {
        return Ok(RoomAct::Leave);
    }
    if let Some(l) = layout::ALL.iter().find(|l| lower(l) == name) {
        if *l != layout::GALLERY && !caps.layouts.iter().any(|x| x == l) {
            return not_allowed();
        }
        return Ok(RoomAct::Layout(match *l {
            layout::CONTENT => "focus",
            _ => "gallery",
        }));
    }
    Err((
        "INVALID_COMMAND_REQUEST",
        format!("Received unexpected command subtype on this command: {name}"),
    ))
}

/// Work one of the room's controls (Teams Rooms' command classes).
async fn run_command(
    h: &impl RoomCall,
    name: &str,
) -> Result<serde_json::Value, (&'static str, String)> {
    let Some((state, caps, call)) = h.now().await else {
        return Err(("OPERATION_FAILED", "No room".into()));
    };
    let act = room_command_act(name, &state, &caps, &call)?;
    if act == RoomAct::Leave {
        // Teams Rooms unpairs its remotes, then leaves.
        let ids = h.side().paired_ids();
        for id in ids {
            send(h, &id, command::UNPAIR, serde_json::json!({})).await;
            if let Some(s) = h.side().sessions.get_mut(&id) {
                s.paired = false;
            }
        }
    }
    h.act(act).await;
    Ok(serde_json::json!({}))
}

/// Answer a command with Teams' `response` (its result, `requestCauseId`
/// and `statusCode`; a failure carries `errorCode` and `errorDetails`).
async fn respond(
    h: &impl RoomCall,
    id: &str,
    m: &Message,
    result: Result<serde_json::Value, (&str, String)>,
) {
    let details = match result {
        Ok(r) => bt::response_details(m, true, r),
        Err((code, why)) => {
            tracing::info!(command = %m.command, code, "room remote: command failed");
            bt::response_details(
                m,
                false,
                serde_json::json!({ "errorCode": code, "errorDetails": why }),
            )
        }
    };
    send(h, id, command::RESPONSE, details).await;
}

/// Send a session's controller one message.
async fn send(h: &impl RoomCall, id: &str, name: &str, details: serde_json::Value) -> bool {
    let next = h.side().next_message(id);
    let Some((url, seq, chain)) = next else {
        tracing::info!(name, "room remote: no link to the controller");
        return false;
    };
    let Some((http, token)) = client().await else {
        return false;
    };
    let me = teams_cli::trouter::registrar::calling_registration_id();
    let msg = rr::session_message(me, name, &details, seq, &chain);
    tracing::debug!(%msg, "room remote: sending");
    match rr::post(&http, &token, &url, &msg, &chain).await {
        Ok((status, body)) => {
            tracing::info!(name, status, "room remote: sent");
            tracing::debug!(%body, "room remote: send reply");
            (200..300).contains(&status)
        }
        Err(e) => {
            tracing::info!(name, "room remote: sending failed: {e:#}");
            false
        }
    }
}

/// Tell the paired remotes what changed (Teams Rooms' capabilityUpdate,
/// then stateUpdate).
async fn tell_changes(h: &impl RoomCall) {
    let Some((state, caps, _)) = h.now().await else {
        return;
    };
    let changes = h.side().changes_to_tell(&state, &caps);
    let Some((caps_update, ids)) = changes else {
        return;
    };
    for id in ids {
        if let Some(u) = &caps_update {
            send(h, &id, command::CAPABILITY_UPDATE, u.clone()).await;
        }
        send(h, &id, command::STATE_UPDATE, state.to_json()).await;
    }
}

// ---- The controller's side ----

/// The remote this OST controls (Teams' CallRoomRemoteWrapper state).
#[derive(Default)]
struct Remote {
    /// Bumped per Control Room System and on close, so a late answer of an
    /// older one is dropped.
    generation: u64,
    /// Our session id (its links' segment).
    session: String,
    /// The session's chain id (Teams' session id: `t` + a GUID).
    chain: String,
    /// The meeting's chat.
    thread: String,
    /// The service's link for the session (cancel before it's accepted,
    /// then the active session: its end).
    outgoing: String,
    /// The active session's broadcast link: our messages to the room.
    broadcast: String,
    /// The room's endpoint id.
    room_endpoint: String,
    caps: Capabilities,
    state: RoomState,
    room_name: String,
    seq: u64,
    /// The session's acceptance, once pushed.
    accepted: Option<tokio::sync::oneshot::Sender<serde_json::Value>>,
    /// Responses awaited, by the command's cause id.
    waiting: HashMap<String, tokio::sync::oneshot::Sender<serde_json::Value>>,
}

static REMOTE: std::sync::LazyLock<Mutex<Remote>> = std::sync::LazyLock::new(Default::default);

fn remote() -> std::sync::MutexGuard<'static, Remote> {
    REMOTE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Teams' roomRemoteTimeout when ECS sets none (120 s), and its
/// roomRemoteScanTimeout (15 s).
const REMOTE_TIMEOUT: Duration = Duration::from_secs(120);
const SCAN_TIMEOUT: Duration = Duration::from_secs(15);

/// What the Room Remote pane shows (JSON): {view: "loading" | "remote" |
/// "error" | "left", error, roomName, caps: {mediaControls,
/// stageLayoutControls, meetingControls}, state: {toggleMute, toggleCamera,
/// toggleCaptions, stageLayout}}.
fn publish(view: &str, error: Option<u8>) {
    let json = {
        let r = remote();
        serde_json::json!({
            "view": view,
            "error": error.map(i64::from).unwrap_or(-1),
            "roomName": r.room_name,
            "caps": r.caps.to_json(),
            "state": r.state.to_json(),
        })
        .to_string()
    };
    if let Some(qt) = QT.get() {
        let _ = qt.queue(move |_| {
            crate::backend::calling::set_room_remote_json(QString::from(json.as_str()))
        });
    }
}

/// Teams' checkRoomProximity: scan (up to 15 s) for the room's beacon and
/// take its proximity code as the salt.
async fn room_salt(room_mri: &str) -> Option<u16> {
    // (Stopped when this ends, or when it's dropped midway: the connect
    // timed out, review M7a.)
    let _scan = crate::room_ble::ScanGuard::start(crate::room_ble::ScanFor::Remote);
    let started = std::time::Instant::now();
    loop {
        let (_, rooms) = crate::room_ble::snapshot();
        if let Some(code) = rooms
            .iter()
            .find(|b| b.mri.eq_ignore_ascii_case(room_mri))
            .and_then(|b| b.code)
        {
            return Some(code);
        }
        if started.elapsed() >= SCAN_TIMEOUT {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

/// Control Room System (Teams' createRoomRemoteSession): reach the room
/// over a session, pair with it, show its remote.
pub fn open(room_mri: String, room_name: String, thread_id: String) {
    let generation = {
        let mut r = remote();
        r.generation += 1;
        r.room_name = room_name;
        r.thread = thread_id.clone();
        r.caps = Capabilities::default();
        r.state = RoomState::default();
        r.room_endpoint.clear();
        r.outgoing.clear();
        r.broadcast.clear();
        r.generation
    };
    publish("loading", None);
    runtime().spawn(async move {
        let result =
            tokio::time::timeout(REMOTE_TIMEOUT, connect(room_mri, thread_id, generation)).await;
        if remote().generation != generation {
            return;
        }
        match result {
            Ok(Ok(())) => publish("remote", None),
            Ok(Err(code)) => {
                end_session(generation).await;
                publish("error", Some(code));
            }
            Err(_) => {
                tracing::info!("room remote: timed out");
                end_session(generation).await;
                publish("error", Some(rr::error::CONNECTION_FAILED));
            }
        }
    });
}

async fn connect(room_mri: String, thread_id: String, generation: u64) -> Result<(), u8> {
    if room_salt(&room_mri).await.is_none() {
        tracing::info!("room remote: the room isn't nearby");
        return Err(rr::error::OUT_OF_PROXIMITY);
    }
    let Some((surl, _)) = teams_cli::trouter::current_endpoint() else {
        return Err(rr::error::CONNECTION_FAILED);
    };
    let Some((http, token)) = client().await else {
        return Err(rr::error::CONNECTION_FAILED);
    };
    let config = teams_cli::config::Config::load().ok();
    let me = config
        .as_ref()
        .and_then(|c| c.self_mri())
        .unwrap_or_default();
    let my_name = config
        .as_ref()
        .and_then(|c| c.display_name())
        .unwrap_or_default();
    let my_endpoint = teams_cli::trouter::registrar::calling_registration_id().to_string();
    let session = uuid::Uuid::new_v4().to_string();
    let chain = rr::teams_id();
    let links = rr::SessionLinks::on(&surl, &session);
    let (tx, rx) = tokio::sync::oneshot::channel();
    {
        let mut r = remote();
        r.session = session.clone();
        r.chain = chain.clone();
        r.accepted = Some(tx);
    }
    let debug = rr::Debug {
        chain_id: chain.clone(),
        cause_id: rr::teams_id(),
    };
    let body = rr::invitation_body(
        &me,
        &my_name,
        &my_endpoint,
        &room_mri,
        &links,
        &thread_id,
        &debug,
    );
    match rr::post(&http, &token, rr::SESSIONS_URL, &body, &debug.chain_id).await {
        Ok((status, reply)) if (200..300).contains(&status) => {
            tracing::info!(status, "room remote: session started");
            tracing::debug!(%reply, "room remote: session reply");
            if let Some(link) = rr::outgoing_link_in(&reply) {
                remote().outgoing = link;
            }
        }
        Ok((status, reply)) => {
            tracing::info!(status, "room remote: session refused");
            tracing::debug!(%reply, "room remote: session reply");
            return Err(rr::error::CONNECTION_FAILED);
        }
        Err(e) => {
            tracing::info!("room remote: starting the session failed: {e:#}");
            return Err(rr::error::CONNECTION_FAILED);
        }
    }
    // The room's acceptance: its endpoint and link.
    let accepted = rx.await.map_err(|_| rr::error::CONNECTION_FAILED)?;
    tracing::debug!(%accepted, "room remote: acceptance");
    let endpoint = rr::acceptance_of(&accepted).ok_or(rr::error::CONNECTION_FAILED)?;
    tracing::info!("room remote: the room accepted");
    {
        let mut r = remote();
        if r.generation != generation {
            return Err(rr::error::CONNECTION_FAILED);
        }
        r.room_endpoint = endpoint.clone();
        // From here the active session's links at the service carry our
        // messages (broadcast) and its end (session).
        if let Some((broadcast, session)) = rr::active_links(&accepted) {
            r.broadcast = broadcast;
            r.outgoing = session;
        }
    }
    // Teams checks the room is still near, then pairs with its salt.
    // (Not near any more: Teams' out-of-proximity error, not the salt heard
    // before, review M7a.)
    let Some(salt) = room_salt(&room_mri).await else {
        return Err(rr::error::OUT_OF_PROXIMITY);
    };
    let details = serde_json::json!({
        "causeId": rr::teams_id(),
        "commandName": command::PAIR,
        "sessionId": chain,
        "targetEndpointId": endpoint,
        "companionResponseRequired": true,
        "sequenceNumber": 1,
        "controllerEndpointInfo": {
            "endpointId": my_endpoint,
            "deviceName": hostname(),
            "clientType": "default",
            "clientVersion": env!("CARGO_PKG_VERSION"),
        },
        "meetingInfo": { "threadId": thread_id },
        "salt": [salt],
    });
    let reply = command_to_room(command::PAIR, details)
        .await
        .ok_or(rr::error::PAIRING_FAILED)?;
    if reply.get("statusCode").and_then(|s| s.as_u64()) != Some(200)
        || reply.get("accepted").and_then(|a| a.as_bool()) == Some(false)
    {
        tracing::info!(code = ?reply.get("errorCode"), "room remote: pairing refused");
        return Err(rr::error::PAIRING_FAILED);
    }
    let mut r = remote();
    r.caps = Capabilities::from_json(
        reply
            .get("supportedCapabilities")
            .unwrap_or(&serde_json::Value::Null),
    );
    r.state = RoomState::from_json(
        reply
            .get("initialState")
            .unwrap_or(&serde_json::Value::Null),
    );
    if let Some(n) = reply
        .pointer("/roomEndpointInfo/userDisplayName")
        .and_then(|n| n.as_str())
        .filter(|n| !n.is_empty())
    {
        r.room_name = n.to_string();
    }
    tracing::info!("room remote: paired");
    Ok(())
}

/// Send the room a command and wait (20 s) for its response.
async fn command_to_room(name: &str, details: serde_json::Value) -> Option<serde_json::Value> {
    let (url, seq, chain) = {
        let mut r = remote();
        r.seq += 1;
        // The session's broadcast link at the service relays to the room.
        (r.broadcast.clone(), r.seq, r.chain.clone())
    };
    if url.is_empty() {
        return None;
    }
    let (http, token) = client().await?;
    let me = teams_cli::trouter::registrar::calling_registration_id();
    let msg = rr::session_message(me, name, &details, seq, &chain);
    let cause = msg
        .pointer("/debugContent/causeId")
        .and_then(|c| c.as_str())
        .unwrap_or_default()
        .to_string();
    let (tx, rx) = tokio::sync::oneshot::channel();
    remote().waiting.insert(cause.clone(), tx);
    let sent = match rr::post(&http, &token, &url, &msg, &chain).await {
        Ok((status, body)) => {
            tracing::info!(name, status, "room remote: command sent");
            tracing::debug!(%body, "room remote: command ack");
            (200..300).contains(&status)
        }
        Err(e) => {
            tracing::info!(name, "room remote: sending failed: {e:#}");
            false
        }
    };
    let reply = if sent {
        tokio::time::timeout(Duration::from_secs(20), rx)
            .await
            .ok()
            .and_then(|r| r.ok())
    } else {
        None
    };
    if reply.is_none() {
        remote().waiting.remove(&cause);
    }
    reply
}

/// A button on the remote (Teams' sendCommandToPairedMeetingRoom).
pub fn command(name: String) {
    let generation = remote().generation;
    runtime().spawn(async move {
        // As Teams sends them (its RemoteControllerOutgoingCommand).
        let details = {
            let r = remote();
            serde_json::json!({
                "callId": "",
                "companionResponseRequired": true,
                "conversationId": r.thread,
                "endpointId": "",
                "targetEndpointId": r.room_endpoint,
            })
        };
        let reply = command_to_room(&name, details).await;
        if remote().generation != generation {
            return;
        }
        match reply {
            Some(r) if r.get("statusCode").and_then(|s| s.as_u64()) == Some(200) => {
                if name == command::LEAVE_MEETING {
                    // The room left: Teams closes the panel.
                    end_session(generation).await;
                    publish("left", None);
                } else {
                    publish("remote", None);
                }
            }
            other => {
                tracing::info!(name = %name, code = ?other.as_ref().and_then(|r| r.get("errorCode").cloned()), "room remote: command failed");
                publish("error", Some(rr::error::COMMAND_FAILED));
            }
        }
    });
}

/// End the session (Teams' endRoomRemoteSession).
async fn end_session(generation: u64) {
    let outgoing = {
        let mut r = remote();
        if r.generation != generation {
            return;
        }
        r.broadcast.clear();
        std::mem::take(&mut r.outgoing)
    };
    if outgoing.is_empty() {
        return;
    }
    let Some((http, token)) = client().await else {
        return;
    };
    let (seq, chain) = {
        let mut r = remote();
        r.seq += 1;
        (r.seq, r.chain.clone())
    };
    let debug = rr::Debug {
        chain_id: chain,
        cause_id: rr::teams_id(),
    };
    let me = teams_cli::trouter::registrar::calling_registration_id();
    let body = rr::end_body(me, seq, &debug);
    // DELETE on the session (live: the room's `end` link got it relayed;
    // a POST to the session was taken and went nowhere).
    match rr::send(
        &http,
        reqwest::Method::DELETE,
        &token,
        &outgoing,
        &body,
        &debug.chain_id,
    )
    .await
    {
        Ok((status, reply)) => {
            tracing::info!(status, "room remote: session ended");
            tracing::debug!(%reply, "room remote: end reply");
        }
        Err(e) => tracing::info!("room remote: ending the session failed: {e:#}"),
    }
}

/// The pane closed: end the session, and drop what's still on its way.
pub fn close() {
    let generation = remote().generation;
    runtime().spawn(async move {
        end_session(generation).await;
        let mut r = remote();
        if r.generation == generation {
            r.generation += 1;
            r.waiting.clear();
            r.accepted = None;
        }
    });
}

/// A message to one of our controller links (acceptance, rejection,
/// receive, end).
async fn controller_message(path: &str, body: serde_json::Value) {
    if path.ends_with("/acceptance") {
        if let Some(tx) = remote().accepted.take() {
            let _ = tx.send(body);
        }
        return;
    }
    if path.ends_with("/rejection") || path.ends_with("/end") {
        tracing::info!(%path, "room remote: the session ended on the room's side");
        remote().accepted.take();
        return;
    }
    let Ok(m) = serde_json::from_value::<Message>(body) else {
        return;
    };
    let name = m.name();
    let d = m.details();
    if name == command::RESPONSE {
        let cause = d
            .get("requestCauseId")
            .and_then(|c| c.as_str())
            .unwrap_or_default()
            .to_string();
        if let Some(tx) = remote().waiting.remove(&cause) {
            let _ = tx.send(d);
        }
        return;
    }
    if name == command::STATE_UPDATE.to_ascii_lowercase() {
        {
            let mut r = remote();
            let mut merged = r.state.to_json();
            if let (Some(o), Some(n)) = (merged.as_object_mut(), d.as_object()) {
                for (k, v) in n {
                    o.insert(k.clone(), v.clone());
                }
            }
            r.state = RoomState::from_json(&merged);
        }
        publish("remote", None);
    } else if name == command::CAPABILITY_UPDATE.to_ascii_lowercase() {
        remote().caps.apply(&d);
        publish("remote", None);
    } else if name == command::UNPAIR {
        // The room ended the pairing (it leaves, or its remote control was
        // turned off): the panel closes.
        tracing::info!("room remote: the room unpaired");
        publish("left", None);
    }
    // Teams answers an update with its response.
    let ok = bt::response_details(&m, true, serde_json::json!({}));
    let (url, seq, chain) = {
        let mut r = remote();
        r.seq += 1;
        (r.broadcast.clone(), r.seq, r.chain.clone())
    };
    if url.is_empty() {
        return;
    }
    if let Some((http, token)) = client().await {
        let me = teams_cli::trouter::registrar::calling_registration_id();
        let _ = rr::post(
            &http,
            &token,
            &url,
            &rr::session_message(me, command::RESPONSE, &ok, seq, &chain),
            &chain,
        )
        .await;
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    fn session(thread: &str) -> RoomSession {
        RoomSession {
            controller: "ctrl".into(),
            thread: thread.into(),
            paired: true,
            ..Default::default()
        }
    }

    #[test]
    fn sessions_last_only_while_the_room_is_in_their_meeting() {
        let s = session("19:meeting_a@thread.v2");
        assert!(in_meeting(&s, "connected", "19:meeting_a@thread.v2"));
        assert!(!in_meeting(&s, "connected", "19:meeting_b@thread.v2"));
        assert!(in_meeting(&s, "connecting", "19:meeting_a@thread.v2"));
        assert!(!in_meeting(&s, "idle", "19:meeting_a@thread.v2"));
        assert!(!in_meeting(&s, "ended", "19:meeting_a@thread.v2"));
        assert!(!in_meeting(&s, "parked", "19:meeting_a@thread.v2"));
        assert!(!in_meeting(&s, "", ""));
        // A session without a meeting never works the room.
        assert!(!in_meeting(&session(""), "connected", ""));

        let mut all: HashMap<String, RoomSession> = [
            ("1".to_string(), session("19:meeting_a@thread.v2")),
            ("2".to_string(), session("19:meeting_b@thread.v2")),
        ]
        .into();
        assert_eq!(
            keep_meeting_sessions(&mut all, "connected", "19:meeting_a@thread.v2"),
            1
        );
        assert!(all.contains_key("1") && !all.contains_key("2"));
        // The call ends: every session goes.
        assert_eq!(keep_meeting_sessions(&mut all, "idle", ""), 1);
        assert!(all.is_empty());
    }

    #[test]
    fn a_session_is_dropped_after_too_many_wrong_salts() {
        let mut s = session("19:meeting_a@thread.v2");
        for _ in 1..MAX_BAD_SALTS {
            assert!(!s.bad_salt());
        }
        assert!(s.bad_salt());
        assert!(s.bad_salt());
    }

    /// New sessions don't bring new tries: once one meeting's sessions have
    /// sent [`MAX_MEETING_BAD_SALTS`] wrong salts between them, the room
    /// takes no more sessions or pairing for it; another meeting's are
    /// counted apart.
    #[test]
    fn a_meeting_stops_pairing_after_too_many_wrong_salts() {
        const A: &str = "19:meeting_a@thread.v2";
        let mut r = RoomSide::default();
        let mut wrong = 0u32;
        let mut n = 0;
        while !r.pairing_closed(A) {
            assert!(r.takes_session(A));
            n += 1;
            let id = format!("s{n}");
            r.sessions.insert(id.clone(), session(A));
            // Each session tries until it's dropped (or the meeting closes).
            loop {
                wrong += 1;
                if r.wrong_salt(&id) {
                    r.sessions.remove(&id);
                    break;
                }
            }
        }
        assert_eq!(wrong, u32::from(MAX_MEETING_BAD_SALTS));
        assert!(!r.takes_session(A));
        assert!(r.takes_session("19:meeting_b@thread.v2"));
        // A session not (or no longer) kept counts nothing.
        assert!(!r.wrong_salt("gone"));
    }

    #[test]
    fn the_room_keeps_a_few_sessions_at_most() {
        const A: &str = "19:meeting_a@thread.v2";
        let mut r = RoomSide::default();
        for i in 0..MAX_SESSIONS {
            assert!(r.takes_session(A));
            r.sessions.insert(i.to_string(), session(A));
        }
        assert!(!r.takes_session(A));
    }

    /// A pairing salt is a 16-bit number other than 0: missing, not a
    /// number, 0 or out of range is no salt (never read as 0 or cut down).
    #[test]
    fn pairing_salts_are_read_strictly() {
        use serde_json::json;
        assert_eq!(pair_salt(&json!({"salt": [4242]})), Some(4242));
        assert_eq!(pair_salt(&json!({"salt": [65535]})), Some(65535));
        for bad in [
            json!({}),
            json!({"salt": []}),
            json!({"salt": ["4242"]}),
            json!({"salt": [0]}),
            json!({"salt": [-1]}),
            json!({"salt": [65536 + 4242]}),
            json!({"salt": 4242}),
            json!({"salt": [1.5]}),
        ] {
            assert_eq!(pair_salt(&bad), None, "{bad}");
        }
    }
}

#[cfg(test)]
#[path = "room_remote_command_tests.rs"]
mod command_tests;

#[cfg(test)]
#[path = "room_remote_controller_tests.rs"]
mod controller_tests;

#[cfg(test)]
#[path = "room_remote_session_tests.rs"]
mod session_tests;

#[cfg(test)]
#[path = "room_remote_room_tests.rs"]
mod room_tests;
