// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Call waiting (TASK-0502), as Teams desktop does it (measured 2026-12-03
//! on testpc2, OST Test 2 in a 1:1 call and then in a Meet now meeting,
//! called by a second person): the second call rings with the usual
//! incoming-call toast ("<name> is calling you": Accept with video, Accept
//! with audio, Decline call) over the call, which goes on as it was.
//! - Accept puts the call on hold (the other side hears its hold; a meeting
//!   shows "On hold" and Resume) and answers the second call.
//! - Decline ends only the second call (its caller reaches voicemail).
//! - Unanswered, it rings out: the call is untouched and Activity has the
//!   missed call.
//! - When the second call ends, the first stays on hold, with Resume.
//!
//! Teams opens the second call in a window of its own; OST's call window
//! turns to it and comes back to the held call when it ends.

use super::*;

// Its decisions, apart from the QObject's invokables, the live calls and
// the Qt-thread glue below, so they're measured and unit-tested.
#[path = "call_waiting_logic.rs"]
mod logic;
pub(super) use logic::waiting_key;
use logic::*;

/// The call or meeting put on hold to answer a waiting call.
pub(super) struct Held {
    active: Option<ActiveCall>,
    outgoing: Option<OutgoingCall>,
    ui: Ui,
    /// The second call's id: once it's over, its ends are its own.
    second: Option<String>,
    /// The call slot's `superseded_untagged` for the held call (a
    /// transfer's replacement): the second call's untagged ends are its own.
    superseded_untagged: bool,
    /// When it was put on hold (ms since the epoch): the held-call bar's
    /// "On hold" clock.
    since_ms: i64,
}

/// How many calls can be on hold at once (Teams desktop: up to three held
/// calls, docs/parity/calls.md §8).
pub(super) const MAX_HELD: usize = 3;

/// How many calls are held for waiting ones.
pub(super) fn held_count(slot: &CallSlot) -> usize {
    usize::from(slot.waiting_held.is_some()) + slot.held_more.len()
}

/// Every held call, the newest first.
pub(super) fn held_calls(slot: &CallSlot) -> impl Iterator<Item = &Held> {
    slot.waiting_held.iter().chain(slot.held_more.iter().rev())
}

/// Every held call, the newest first (an operation's reply applies to the
/// one it was for wherever it is: [`super::outgoing_by_queue`]).
pub(super) fn held_calls_mut(slot: &mut CallSlot) -> impl Iterator<Item = &mut Held> {
    slot.waiting_held
        .iter_mut()
        .chain(slot.held_more.iter_mut().rev())
}

/// A recorder lookup's answer (`found`) for held call `call` (its
/// compliance key: tag, else id): kept with it, filling only what its
/// roster hasn't said, so it shows when the call comes back (Codex).
/// Whether `call` is held.
pub(super) fn compliance_answer_for_held(
    slot: &mut CallSlot,
    call: &str,
    found: &[teams_cli::calling::compliance::ComplianceRecording],
) -> bool {
    use teams_cli::calling::compliance;
    for h in held_calls_mut(slot) {
        if h.tag().or_else(|| h.call_id()).as_deref() == Some(call) {
            let kept = compliance::window_json(&compliance::filled(
                &compliance::bots_from_window_json(&h.ui.compliance.to_string()),
                found,
            ));
            h.ui.compliance = QString::from(kept.as_str());
            return true;
        }
    }
    false
}

/// The held calls' ids (the other-device banner isn't for them).
pub(super) fn held_ids(slot: &CallSlot) -> Vec<String> {
    held_calls(slot).filter_map(Held::call_id).collect()
}

/// Take the held call `call_id` out of the slot, wherever it is; the next
/// newest becomes the one on top (whose events and Merge Calls come
/// first).
fn take_held(slot: &mut CallSlot, call_id: &str) -> Option<Held> {
    if slot
        .waiting_held
        .as_ref()
        .is_some_and(|h| h.call_id().as_deref() == Some(call_id))
    {
        let held = slot.waiting_held.take();
        slot.waiting_held = slot.held_more.pop();
        return held;
    }
    let i = slot
        .held_more
        .iter()
        .position(|h| h.call_id().as_deref() == Some(call_id))?;
    Some(slot.held_more.remove(i))
}

/// A newly held call goes on top; the one there joins the others.
fn push_held(slot: &mut CallSlot, held: Held) {
    if let Some(top) = slot.waiting_held.take() {
        slot.held_more.push(top);
    }
    slot.waiting_held = Some(held);
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or_default()
}

/// Leave the call held for a waiting call, if it's `call_id` (Leave on all
/// devices asked of it before the switch): it's taken out of the slot, its
/// ends noted as not the call shown's, and hung up without the slot.
/// Whether it was.
pub(super) fn leave_held(slot: &mut CallSlot, call_id: &str) -> bool {
    let Some(held) = take_held(slot, call_id) else {
        return false;
    };
    forget_held_content(Some(call_id.to_string()));
    repair_second(slot, &held);
    slot.left_calls.push(call_id.to_string());
    // Its late events (placed or answered: their callback tag) aren't
    // the call shown's.
    slot.left_tags.extend(held.tag());
    if let Some(c) = &held.outgoing {
        c.supersede_media();
    }
    if let Some(c) = &held.active {
        c.supersede_media();
    }
    let Held {
        active, outgoing, ..
    } = held;
    runtime().spawn(async move {
        if let Some(call) = outgoing
            && let Err(e) = call.hang_up().await
        {
            tracing::warn!("call waiting: leaving the held call: {}", short_error(&e));
        }
        if let Some(call) = active
            && let Ok(auth) = CallAuth::load().await
            && let Err(e) = auth.hang_up(call).await
        {
            tracing::warn!("call waiting: leaving the held call: {}", short_error(&e));
        }
    });
    tracing::info!("call waiting: the held call left");
    republish_held(slot);
    true
}

/// The person in the call held for a waiting call (Merge Calls): their
/// MRI, name, and their leg in the held call (with it the service moves
/// them into the merged call silently; without it they're invited).
pub(super) fn held_person(
    slot: &CallSlot,
    call_id: Option<&str>,
) -> Option<(String, String, Option<serde_json::Value>)> {
    // (the call chosen in "Choose a call to merge", or the newest; the held
    // calls keep their order)
    let held = match call_id {
        Some(id) => held_calls(slot).find(|h| h.call_id().as_deref() == Some(id))?,
        None => slot.waiting_held.as_ref()?,
    };
    let id = held.ui.peer_id.to_string();
    if id.is_empty() {
        return None;
    }
    let mri = if id.contains(':') {
        id
    } else {
        teams_cli::identity::user_mri(&id)
    };
    let leg = held
        .active
        .as_ref()
        .and_then(|c| c.remote_leg(&mri))
        .or_else(|| held.outgoing.as_ref().and_then(|c| c.remote_leg(&mri)));
    Some((mri, held.ui.peer.to_string(), leg))
}

/// Merge Calls is about to ask the service to add the held person (the
/// one on top) to the call shown (Teams' mergeParticipants): the call
/// merged and the guard are set now, before the request, so nothing that
/// changes the held calls (another merge, a Resume) runs while it's out.
/// The guard holds through the request ([`merge_requested`] then waits
/// [`MERGE_OUTCOME_WAIT`] for the outcome; [`merge_abandoned`] if it fails).
pub(super) fn begin_merge(
    slot: &mut CallSlot,
    person: String,
    me: Option<String>,
    title: String,
    call_id: Option<String>,
) -> MergeToken {
    let at = std::time::Instant::now();
    let call_id = call_id.or_else(|| slot.waiting_held.as_ref().and_then(Held::call_id));
    let into = slot_call_id(slot);
    slot.merging = Some(PendingMerge {
        person,
        me,
        shown: (title, String::new()),
        call_id,
        into,
        at,
    });
    MergeToken(at)
}

/// The id of the call shown (answered or placed).
fn slot_call_id(slot: &CallSlot) -> Option<String> {
    slot.active
        .as_ref()
        .and_then(|c| c.call_id())
        .or_else(|| slot.outgoing.as_ref().map(|c| c.call_id().to_string()))
}

/// Whether the merge `token` names is still out and the call it merges
/// into still the one shown (checked before the request goes out).
pub(super) fn merge_still_for_shown(slot: &CallSlot, token: MergeToken) -> bool {
    slot.merging
        .as_ref()
        .is_some_and(|m| m.at == token.0 && m.into == slot_call_id(slot))
}

/// Which merge a request's completion is for (a later merge, asked once
/// this one's outcome came before its request's reply, isn't touched).
#[derive(Clone, Copy)]
pub(super) struct MergeToken(std::time::Instant);

/// The pending merge, if it's still the one `token` names.
fn pending_for(slot: &mut CallSlot, token: MergeToken) -> Option<&mut PendingMerge> {
    slot.merging.as_mut().filter(|m| m.at == token.0)
}

/// The merged call's chat, created before the request (a success may
/// come before the request's reply).
pub(super) fn merge_thread(slot: &mut CallSlot, token: MergeToken, thread: &str) {
    if let Some(pending) = pending_for(slot, token) {
        thread.clone_into(&mut pending.shown.1);
    }
}

/// The merge request failed: nothing is pending.
pub(super) fn merge_abandoned(slot: &mut CallSlot, token: MergeToken) {
    if pending_for(slot, token).is_some() {
        slot.merging = None;
    }
}

/// The service took the merge request. As Teams, the held call is left
/// only once the add succeeds (`conversation/addParticipantSuccess` for
/// them: Teams' mergeCallAndLeave); leaving it first loses the person
/// ("Replacement call was not found", live 2026-12-10). A merge that
/// doesn't move a leg (`silent` false) is done at once.
pub(super) fn merge_requested(
    slot: &mut CallSlot,
    token: MergeToken,
    silent: bool,
    thread: String,
) {
    let Some(pending) = pending_for(slot, token) else {
        return;
    };
    pending.shown.1 = thread;
    // Its outcome is waited for from now (the request was taken): no
    // answer within MERGE_OUTCOME_WAIT is a failed merge.
    let at = pending.at;
    runtime().spawn(async move {
        tokio::time::sleep(MERGE_OUTCOME_WAIT).await;
        let mut slot = call_slot().lock().await;
        if slot.merging.as_ref().is_some_and(|m| m.at == at) {
            slot.merging = None;
            tracing::warn!("call waiting: the merge got no answer; the held call stays");
            merge_failed_status();
        }
    });
    if !silent && let Some(pending) = slot.merging.take() {
        merged(slot, pending.me, pending.shown, pending.call_id.as_deref());
    }
}

/// A held call gone (its end, Leave, a merge): a call held for it is now
/// held for the call it was held for (its `second`), so that call's end
/// (not the gone one's) is the one noted when it comes back.
fn repair_second(slot: &mut CallSlot, gone: &Held) {
    let Some(id) = gone.call_id() else {
        return;
    };
    for h in held_calls_mut(slot) {
        if h.second.as_deref() == Some(id.as_str()) {
            h.second.clone_from(&gone.second);
        }
    }
}

/// A held call gone (its end, Leave, a merge): its saved content sharing
/// goes too.
fn forget_held_content(call_id: Option<String>) {
    let Some(id) = call_id else {
        return;
    };
    if let Some(qt) = HELD_QT.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        let _ = qt.queue(move |mut this| {
            this.as_mut()
                .rust_mut()
                .held_content
                .retain(|c| c.held_for != id);
        });
    }
}

/// Whether a merge is still waiting for its outcome.
pub(super) fn merge_pending(slot: &CallSlot) -> bool {
    slot.merging.is_some()
}

/// An add-participant outcome on the call shown for a pending merge's
/// person: Some(true) when they were added (the held call is then left),
/// Some(false) when they couldn't be (it stays), None when it isn't the
/// merge's.
pub(super) fn merge_outcome(slot: &mut CallSlot, v: &serde_json::Value) -> Option<bool> {
    let person = slot.merging.as_ref()?.person.clone();
    let outcome = teams_cli::calling::phone_audio::call_me_back_result(v, &person)?;
    let pending = slot.merging.take()?;
    match outcome {
        Ok(()) => {
            tracing::info!("call waiting: the merge added the held call's person");
            merged(slot, pending.me, pending.shown, pending.call_id.as_deref());
            Some(true)
        }
        Err(text) => {
            tracing::warn!(%text, "call waiting: the merge couldn't add the held call's person; it stays");
            merge_failed_status();
            Some(false)
        }
    }
}

/// The window's status line: the merge failed (Teams' merge failed alert).
fn merge_failed_status() {
    if let Some(qt) = HELD_QT.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        let _ = qt.queue(|_| core_status(QString::from(tr("Couldn't merge calls"))));
    }
}

/// The held person is in the call shown: leave the held call (Teams'
/// leaveCall of the call merged), its ends from now on its own; the
/// window shows the merged call (`shown`: its title and chat).
fn merged(slot: &mut CallSlot, me: Option<String>, shown: (String, String), call_id: Option<&str>) {
    if let Some(qt) = HELD_QT.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        let (names, thread) = shown;
        let _ = qt.queue(move |_| {
            calling::set_call_peer(QString::from(names.as_str()));
            // (its chat, once the request said it; a success may come first)
            if !thread.is_empty() {
                calling::set_call_thread_id(QString::from(thread.as_str()));
            }
            core_status(QString::from(tr("Calls merged")));
        });
    }
    // The call merged, wherever it is now (another may have come on top
    // since); the next newest comes on top.
    let held = match call_id {
        Some(id) => take_held(slot, id),
        None => {
            let top = slot.waiting_held.take();
            slot.waiting_held = slot.held_more.pop();
            top
        }
    };
    let Some(held) = held else {
        return;
    };
    forget_held_content(held.call_id());
    repair_second(slot, &held);
    // The service ends its old leg once the merge takes it (untagged, with
    // no call id, sent by its other side or by no one), and our leaving
    // it ends it too: those ends aren't the call shown's.
    slot.merged_away = Some(MergedAway {
        owner: held.owner(),
        me,
        at: std::time::Instant::now(),
    });
    if let Some(id) = held.call_id() {
        slot.left_calls.push(id);
    }
    // Its late events (placed or answered: their callback tag) aren't
    // the call shown's.
    slot.left_tags.extend(held.tag());
    if let Some(c) = &held.outgoing {
        c.supersede_media();
    }
    if let Some(c) = &held.active {
        c.supersede_media();
    }
    republish_held(slot);
    let Held {
        active, outgoing, ..
    } = held;
    runtime().spawn(async move {
        if let Some(call) = outgoing {
            let _ = call.hang_up().await;
        }
        if let Some(call) = active
            && let Ok(auth) = CallAuth::load().await
        {
            let _ = auth.hang_up(call).await;
        }
        tracing::info!("call waiting: left the held call after the merge");
    });
}

/// The call backend's Qt thread, kept by [`publish_held`] so the places
/// that drop the held call without one (its end, Leave on all devices) can
/// say so too.
static HELD_QT: std::sync::Mutex<Option<cxx_qt::CxxQtThread<calling::qobject::CallBackend>>> =
    std::sync::Mutex::new(None);

/// What the call window shows of the call held for a waiting call (its
/// person: Merge Calls and its "Choose a call to merge"), or "" with none.
pub(super) fn publish_held(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    slot: &CallSlot,
) {
    *HELD_QT.lock().unwrap_or_else(|e| e.into_inner()) = Some(qt.clone());
    republish_held(slot);
}

fn republish_held(slot: &CallSlot) {
    let Some(qt) = HELD_QT.lock().unwrap_or_else(|e| e.into_inner()).clone() else {
        return;
    };
    let entry = |h: &Held| {
        serde_json::json!({
            "name": h.ui.peer.to_string(),
            "peerId": h.ui.peer_id.to_string(),
            "callId": h.call_id().unwrap_or_default(),
            "since": h.since_ms,
            "meeting": h.ui.meeting,
        })
    };
    let json = slot
        .waiting_held
        .as_ref()
        .map(|h| entry(h).to_string())
        .unwrap_or_default();
    let all: Vec<_> = held_calls(slot).map(entry).collect();
    let list = if all.is_empty() {
        String::new()
    } else {
        serde_json::Value::from(all).to_string()
    };
    let _ = qt.queue(move |_| {
        calling::set_call_held_call_json(QString::from(json.as_str()));
        calling::set_call_held_calls_json(QString::from(list.as_str()));
    });
}

/// The call held for a waiting call stays held (nothing of it is sent or
/// played) whatever an operation's reply just applied to it did (a Resume
/// that was out as the waiting call was taken): called under the same
/// lock, after each reply is applied ([`super::queued_op`],
/// [`super::media_op`]).
pub(super) fn keep_held(slot: &mut CallSlot) {
    for held in held_calls(slot) {
        if let Some(c) = &held.active {
            c.set_held(true);
        }
        if let Some(c) = &held.outgoing {
            c.set_held(true);
        }
    }
}

/// After a held call's re-offer, answered or not: a new media session it
/// started took call health's slot once its path worked
/// (`call_health::adopt`), so the call shown, whichever
/// it is by now, is watched on its own session's counts again (a held
/// call's session keeps its own, read once it's shown). During a consult,
/// it's the consult call's session that's watched.
async fn watch_shown_call() {
    let slot = call_slot().lock().await;
    let health = match &slot.consult {
        Some(consult) => consult.media_health(),
        None => shown_media_health(&slot),
    };
    if let Some(health) = health {
        teams_cli::calling::call_health::select(health);
    }
}

impl Held {
    /// The held call (an operation that was out as it was put on hold
    /// applies its reply to it: [`super::outgoing_by_queue`]).
    pub(super) fn outgoing(&self) -> Option<&OutgoingCall> {
        self.outgoing.as_ref()
    }

    pub(super) fn outgoing_mut(&mut self) -> Option<&mut OutgoingCall> {
        self.outgoing.as_mut()
    }

    pub(super) fn active(&self) -> Option<&ActiveCall> {
        self.active.as_ref()
    }

    pub(super) fn active_mut(&mut self) -> Option<&mut ActiveCall> {
        self.active.as_mut()
    }

    /// Its callback tag: a placed call's, or an answered one's (TASK-0661).
    pub(super) fn tag(&self) -> Option<String> {
        self.outgoing
            .as_ref()
            .map(|c| c.call_tag().to_string())
            .or_else(|| {
                self.active
                    .as_ref()
                    .and_then(|c| c.call_tag())
                    .map(str::to_string)
            })
    }

    pub(super) fn call_id(&self) -> Option<String> {
        self.active
            .as_ref()
            .and_then(|c| c.call_id())
            .or_else(|| self.outgoing.as_ref().map(|c| c.call_id().to_string()))
    }
}

/// The call brought back from hold when the second call ended.
pub(super) struct Restored {
    at: std::time::Instant,
    /// Its call id.
    call: Option<String>,
    /// Its other side (`8:orgid:…`, lowercase), for a 1:1 call.
    peer: String,
}

/// What a held meeting's Interpreter played: the interpreter's sources and
/// the balance ([`teams_cli::calling::ai_interpreter::listening_state`]).
type Listening = (Vec<u32>, f32);

/// What the call window showed for the held call.
#[derive(Default)]
pub(super) struct Ui {
    peer: QString,
    peer_id: QString,
    meeting: bool,
    scheduled: bool,
    meet_now: bool,
    adhoc: bool,
    group: bool,
    has_audio: bool,
    muted: bool,
    can_video: bool,
    can_dtmf: bool,
    can_share: bool,
    thread: QString,
    roster: Vec<teams_cli::calling::roster::Participant>,
    /// A 1:1 call's other side's data source (give / take control), and
    /// its roster entry on Teams' mixer.
    peer_source: Option<u32>,
    peer_roster: Vec<teams_cli::calling::roster::Participant>,
    /// Recording and transcription of the held call, as it stands when it
    /// comes back.
    processing: teams_cli::calling::roster::Processing,
    /// Where its 1:1 camera is shown from (`call_remote_frame`).
    remote_frame: QString,
    /// The held meeting's recording consent, as it stands when it comes
    /// back (its gate on mic, camera and sharing holds again).
    recording_consent: (
        teams_cli::calling::recording_consent::Details,
        teams_cli::calling::recording_consent::Consent,
    ),
    /// The held meeting has us muted (Teams' "muted by the meeting").
    muted_by_meeting: bool,
    /// Its invitation link (Copy meeting link).
    invite_url: QString,
    /// The held meeting's Interpreter state (our language group, its
    /// sources) and what we listened to, as they were.
    interp: Option<(Interp, Option<Listening>)>,
    /// A town hall's stream the window plays (call_stream_json): it stops
    /// while the call is held and comes back with it.
    stream_json: QString,
    /// The held meeting's lock and attendee restrictions, as they stand
    /// when it comes back.
    capability: Option<teams_cli::calling::meeting_options::MeetingCapability>,
    /// A meeting's window as its call now is ([`JoinedView`]), and whether
    /// it's in its lobby.
    joined: Option<(JoinedView, bool)>,
    /// Its end-to-end encryption and verification numbers.
    e2ee: bool,
    e2ee_numbers: String,
    /// Its content-sharing events (a presenter taking over, a session
    /// starting or ending) while it was held, replayed on the way back.
    content_events: Vec<String>,
    /// What the held meeting says about sharing (call_share_meeting) and
    /// whether it server-muted ours: Share's rules, kept out of the second
    /// call and back with the meeting.
    share_meeting: QString,
    sharing_server_muted: bool,
    /// Its call id: the content sharing saved with it
    /// (`ContentShare::held_for`).
    held_for: String,
    /// When it connected: its clock carries on when it comes back.
    connected_at_ms: f64,
    /// Its compliance recorders (callComplianceJson, TASK-0642): kept with
    /// it, updated by its own roster while it's held, and back with it.
    compliance: QString,
    /// Recorders its roster named only in reduced form while it was held
    /// (no state): asked about once it's the call shown again, as the
    /// call shown's are (fetch_compliance_of; Codex).
    reduced_bots: Vec<String>,
}

/// A call came while we're busy: ring it as the waiting call (Teams' toast
/// over the call), when one can wait. Its end is already noted as not ours.
pub(super) fn ring(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    slot: &mut CallSlot,
    call: IncomingCall,
) {
    if !can_wait(slot) {
        return;
    }
    let (name, id, video, call_id) = (
        call.caller_name(),
        call.caller_id().unwrap_or_default(),
        call.has_video(),
        call.call_id(),
    );
    tracing::info!(video, "call waiting: a second call rings");
    let lines = super::incoming_toast_json(&call);
    slot.waiting = Some(call);
    let toast = toast_json(&name, &id, video, &lines);
    let _ = qt.queue(move |_| calling::set_call_waiting_json(QString::from(toast.as_str())));
    // Unanswered, it rings out (the service sends it to voicemail and
    // Activity gets the missed call): the toast goes.
    let qt = qt.clone();
    runtime().spawn(async move {
        tokio::time::sleep(RING_TIMEOUT).await;
        let mut slot = call_slot().lock().await;
        if slot.waiting.as_ref().map(|c| c.call_id()) == Some(call_id) {
            slot.waiting = None;
            drop(slot);
            tracing::info!("call waiting: the second call rang out");
            let _ = qt.queue(|_| calling::set_call_waiting_json(QString::default()));
        }
    });
}

/// A call ended that isn't the one in the window, nor the held one (the
/// held call's events, its end included, go to [`held_event`] first): the
/// waiting call's (its caller gave up, or it was answered on another
/// device) takes its toast down; the second call's late conversation end,
/// just after going back to the held call, is its own. Whether it was
/// either.
pub(super) fn ended(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    slot: &mut CallSlot,
    ended_id: Option<&str>,
    tag: Option<&str>,
    sender: Option<&str>,
) -> bool {
    match ended_call(slot, ended_id, tag, sender) {
        Ended::SecondCall => {
            tracing::info!("call waiting: the second call's conversation ended");
            true
        }
        Ended::Waiting => {
            tracing::info!("call waiting: the second call ended before it was answered");
            let _ = qt.queue(|_| calling::set_call_waiting_json(QString::default()));
            true
        }
        Ended::Other => false,
    }
}

/// How long after a merge the held call's old leg may still end.
const MERGED_LEG_ENDS: std::time::Duration = std::time::Duration::from_secs(60);
/// How long Merge Calls waits for the service's answer to adding the held
/// person before it counts as failed.
const MERGE_OUTCOME_WAIT: std::time::Duration = std::time::Duration::from_secs(60);

/// A merge asked for, not yet answered: the held person being added.
pub(super) struct PendingMerge {
    person: String,
    me: Option<String>,
    /// The merged call's title and chat, shown once it's done.
    shown: (String, String),
    /// The held call being merged (left once its person is added).
    call_id: Option<String>,
    /// The call shown it merges into: the request goes only to it (one
    /// that ended while the chat was made, another held call shown in its
    /// place, isn't merged into).
    into: Option<String>,
    at: std::time::Instant,
}

/// The held call merged into the call shown (Merge Calls): what tells its
/// events, and when.
pub(super) struct MergedAway {
    owner: Owner,
    /// Us (our leaving the old leg ends it, sent by us).
    me: Option<String>,
    at: std::time::Instant,
}

impl MergedAway {
    /// Its old call's id (the other-device banner isn't for it).
    pub(super) fn call_id(&self) -> Option<String> {
        self.owner.call_id.clone()
    }
}

/// Whether an event is the end of a held call's old leg, shortly after
/// Merge Calls took it into the call shown (only its end: the roster of
/// the merged call names its person too).
fn merged_leg_ended(
    slot: &mut CallSlot,
    json: &str,
    tag: Option<&str>,
    shown_placed: bool,
) -> bool {
    let Some(m) = slot.merged_away.as_ref() else {
        return false;
    };
    if m.at.elapsed() > MERGED_LEG_ENDS {
        slot.merged_away = None;
        return false;
    }
    if !teams_cli::calling::incoming::is_call_end_event(json) {
        return false;
    }
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return false;
    };
    if owns(&m.owner, &v, tag, shown_placed) {
        return true;
    }
    // Live (2026-12-10): its conversation ends with no tag, call id or
    // sender ("only one participant was remaining", subCode 5010), then
    // its call/end likewise; our leaving it ends it sent by us. The call
    // shown's own end names its other side.
    tag.is_none()
        && event_call_id(&v).is_none()
        && teams_cli::calling::incoming::end_sender(json)
            .is_none_or(|s| m.me.as_deref().is_some_and(|me| s.eq_ignore_ascii_case(me)))
}

/// Whether a signaling event is the held call's. The one owner check for
/// everything the held call gets (call waiting):
/// - a callback tag decides alone: the held placed call's or meeting's
///   (never the call shown's, nor anyone else's);
/// - untagged, a call id decides alone: the held call's;
/// - untagged with neither, only for a held answered 1:1 call: its end
///   sent by its other side, or a roster update naming only them;
/// - and a meeting's recording consent with neither, when the call shown
///   (a 1:1 call answered) has none of its own.
fn held_owns(held: &Held, v: &serde_json::Value, tag: Option<&str>, shown_placed: bool) -> bool {
    owns(&held.owner(), v, tag, shown_placed)
}

impl Held {
    fn owner(&self) -> Owner {
        Owner {
            tag: self.tag(),
            call_id: self.call_id(),
            answered_peer: self
                .active
                .as_ref()
                .map(|_| self.ui.peer_id.to_string())
                .filter(|p| !p.is_empty()),
            placed: self.outgoing.is_some(),
        }
    }
}

/// Call waiting: a signaling event of the held call goes to the held call
/// and its saved window state, never to the call shown. Checked once, at
/// the top of the call event handler, before any handler for the call
/// shown. What the held call takes:
/// - re-offers (hold, resume, a share, the mixer's move): answered by its
///   own media;
/// - its end: it's gone (the call shown keeps the echo canceller);
/// - roster updates: its roster, recorder state (recording, transcript)
///   and our server mute (muted by the meeting);
/// - recording consent: its consent state (its gate holds again when it
///   comes back).
///
/// Anything else of it (a held call does nothing) is dropped. The held
/// call's media events (captions, real-time text, control input, video)
/// are held at the media itself (`set_held`). Whether it was the held
/// call's.
pub(super) async fn held_event(json: &str, tag: Option<&str>) -> bool {
    let mut guard = call_slot().lock().await;
    let slot = &mut *guard;
    let shown_placed = slot.outgoing.is_some();
    if merged_leg_ended(slot, json, tag, shown_placed) {
        tracing::info!("call waiting: the merged call's old leg ended");
        return true;
    }
    if held_count(slot) == 0 {
        return false;
    }
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return false;
    };
    // The newest held call first (an untagged end told by its sender may
    // fit more than one only if they're with the same person).
    let at = if slot
        .waiting_held
        .as_ref()
        .is_some_and(|h| held_owns(h, &v, tag, shown_placed))
    {
        None
    } else if let Some(i) = slot
        .held_more
        .iter()
        .rposition(|h| held_owns(h, &v, tag, shown_placed))
    {
        Some(i)
    } else {
        return false;
    };
    let held = match at {
        None => slot.waiting_held.as_mut(),
        Some(i) => slot.held_more.get_mut(i),
    };
    let Some(held) = held else {
        return false;
    };
    if teams_cli::calling::incoming::is_renegotiation_event(json) {
        // Answered in the held call's queue, without the slot: found by
        // its queue wherever it is by then (shown again, if the window went
        // back to it while a token refresh was awaited).
        let answered = held.active.is_some();
        let queue = match (&held.active, &held.outgoing) {
            (Some(c), _) => c.queue().clone(),
            (None, Some(c)) => c.queue().clone(),
            (None, None) => return true,
        };
        drop(guard);
        let result = if answered {
            let auth = Some(CallAuth::load().await);
            queued_op_on(
                &queue,
                active_by_queue,
                |call: &mut ActiveCall| match loaded_auth(&auth) {
                    Ok(auth) => call.answer_renegotiation_op(auth, &v),
                    Err(e) => Op::fail(e),
                },
            )
            .await
        } else {
            queued_op_on(&queue, outgoing_by_queue, |call: &mut OutgoingCall| {
                call.answer_renegotiation_op(&v)
            })
            .await
        };
        // (whatever came of it: the call shown is watched on its own)
        watch_shown_call().await;
        match result {
            Some(Ok(_)) => tracing::info!("call waiting: the held call's re-offer answered"),
            Some(Err(e)) => tracing::warn!(
                "call waiting: the held call's re-offer: {}",
                short_error(&e)
            ),
            None => {}
        }
        return true;
    }
    if teams_cli::calling::incoming::is_call_end_event(json) {
        let ended = match at {
            None => {
                let top = slot.waiting_held.take();
                slot.waiting_held = slot.held_more.pop();
                top
            }
            Some(i) => Some(slot.held_more.remove(i)),
        };
        if let Some(held) = ended {
            forget_held_content(held.call_id());
            repair_second(slot, &held);
            republish_held(slot);
            // Its other ends (call/end, then the conversation's) are its
            // own too, not the call shown's.
            if let Some(id) = held.call_id() {
                slot.left_calls.push(id);
            }
            slot.left_tags.extend(held.tag());
            // The call on now keeps the echo canceller and send estimate.
            if let Some(c) = &held.active {
                c.supersede_media();
            }
            if let Some(c) = &held.outgoing {
                c.supersede_media();
            }
        }
        tracing::info!("call waiting: the held call ended");
        return true;
    }
    let mut kept = false;
    // The mixer taking a held 1:1 call over names its media descriptions
    // link: kept with the call, so its camera and share are described
    // after the way back.
    if let Some(link) = teams_cli::calling::outgoing::processor_media_descriptions(json) {
        match (held.outgoing.as_mut(), held.active.as_mut()) {
            (Some(c), _) => {
                c.adopt_media_descriptions(link);
            }
            (None, Some(c)) => {
                c.adopt_media_descriptions(link);
            }
            _ => {}
        }
        kept = true;
    }
    // Its content sharing (PowerPoint Live, Whiteboard...): kept for the
    // way back, where it's handled as it would have been.
    if is_content_event(json) {
        held.ui.content_events.push(json.to_string());
        kept = true;
    }
    // Its lock and attendee restrictions (a conversation update).
    if let Some(c) = held.outgoing.as_mut()
        && c.apply_capability(&v)
    {
        tracing::info!("call waiting: the held meeting's capability changed");
        kept = true;
    }
    // Its compliance recorders' newest states, kept with it (TASK-0642).
    let recorders = teams_cli::calling::compliance::compliance_recordings(&v);
    if !recorders.is_empty() {
        use teams_cli::calling::compliance;
        let kept = compliance::window_json(&compliance::merged(
            &compliance::bots_from_window_json(&held.ui.compliance.to_string()),
            &recorders,
        ));
        held.ui.compliance = QString::from(kept.as_str());
    }
    // Recorders named only in reduced form: asked about when it comes back
    // (one that has since said its state, or left, no longer). One back
    // after leaving loses its departure state first, as the call shown's
    // does (Codex).
    let reduced = teams_cli::calling::compliance::reduced_bots(&v);
    if let Some(kept) = held_compliance_rejoins(
        tag.unwrap_or_default(),
        &recorders,
        &reduced,
        &held.ui.compliance.to_string(),
    ) {
        held.ui.compliance = QString::from(kept.as_str());
    }
    for b in reduced {
        if !held.ui.reduced_bots.contains(&b) {
            held.ui.reduced_bots.push(b);
        }
    }
    held.ui
        .reduced_bots
        .retain(|b| !recorders.iter().any(|r| &r.bot == b));
    if let Some(delta) = teams_cli::calling::roster::roster_delta(json) {
        // (This runs on the runtime: the account's MRI from its copy for
        // any thread, not the Qt thread's core, which is empty here; Codex.)
        let viewer = crate::backend::user_mri_any_thread();
        let before = teams_cli::calling::roster::role_of(&held.ui.roster, &viewer);
        teams_cli::calling::roster::apply(&mut held.ui.roster, delta);
        // Demoted while held: the real names given before go now, before
        // the role it had is lost (TASK-0642, Codex).
        teams_cli::calling::roster::drop_unmasked_if_demoted(&before, &mut held.ui.roster, &viewer);
        // Its people's merge legs, kept with it (Merge Calls of it later).
        if let Some(c) = held.active.as_mut() {
            c.note_roster_legs(json);
        }
        if let Some(c) = held.outgoing.as_mut() {
            c.note_roster_legs(json);
        }
        kept = true;
    }
    if json.contains("conversation/rosterUpdate") {
        if let Some(c) = held.outgoing.as_mut() {
            c.apply_processing(&v);
        } else if let Some(c) = held.active.as_mut() {
            c.apply_processing(&v);
        }
        if let Some(c) = held.outgoing.as_ref()
            && let Some(muted) = c
                .endpoint_id()
                .and_then(|id| teams_cli::calling::roster::own_server_muted(json, id))
        {
            c.set_server_muted(muted);
            held.ui.muted_by_meeting = muted;
            // Muted by the meeting: the mic is muted (as the call shown's
            // would be), so it stays so on Resume whatever the meeting
            // does meanwhile.
            if muted {
                held.ui.muted = true;
                c.set_muted(true);
            }
            tracing::info!(muted, "call waiting: the held meeting changed our mute");
        }
        // Our sharing's server mute (Share's rules) as the held meeting
        // now has it, for when it comes back.
        if let Some(muted) = held
            .outgoing
            .as_ref()
            .and_then(|c| c.endpoint_id())
            .and_then(|id| teams_cli::calling::share_gate::own_sharing_server_muted(&v, id))
        {
            held.ui.sharing_server_muted = muted;
        }
        kept = true;
    }
    if is_consent_event(json)
        && let Some(c) = held.outgoing.as_mut()
        && c.apply_recording_consent(&v)
    {
        tracing::info!("call waiting: the held meeting's recording consent changed");
        kept = true;
    }
    if !kept {
        tracing::debug!(
            event = %json.chars().take(200).collect::<String>(),
            "call waiting: a held call's event, not shown"
        );
    }
    true
}

/// The call in the window ended: back to the held one, still on hold
/// (Teams keeps it so, with Resume). Whether there was one.
pub(super) fn restore(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    slot: &mut CallSlot,
) -> bool {
    let Some(held) = slot.waiting_held.take() else {
        return false;
    };
    // A merge into the call that ended is off (its request, if still to
    // go, isn't sent to the call coming back: [`merge_still_for_shown`]).
    if slot.merging.take().is_some() {
        tracing::info!("call waiting: the call a merge was for ended; no merge");
    }
    // (the others stay held; the newest of them comes on top)
    slot.waiting_held = slot.held_more.pop();
    bring_back(qt, slot, held, false);
    true
}

/// Show the held call `held` in the window again, on hold. `swapped`: the
/// call that was shown didn't end but was just held in its place (Resume
/// of a held call), so its ends are still its own.
fn bring_back(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    slot: &mut CallSlot,
    held: Held,
    swapped: bool,
) {
    republish_held(slot);
    tracing::info!(
        meeting = held.ui.meeting,
        swapped,
        others = held_count(slot),
        "call waiting: back to the held call"
    );
    slot.active = held.active;
    slot.outgoing = held.outgoing;
    slot.superseded_untagged = held.superseded_untagged;
    // Its mute and audio as its window showed them when it was held
    // (TASK-1126, TASK-1131; a mute only, never an unmute): the window and
    // the call agree again whatever the second call chose. (It stays held:
    // its resume is the hold's, apart.)
    if let Some(call) = slot.outgoing.as_ref() {
        call.shown_again(
            held.ui.muted.then_some(true),
            Some(held.ui.has_audio),
            false,
        );
    }
    if let Some(call) = slot.active.as_ref() {
        call.shown_again(held.ui.muted.then_some(true), Some(held.ui.has_audio));
    }
    // A meeting's push watch ended when it left the window: watched again
    // (TASK-0876), its push address only, as a resumed meeting's (a hold
    // may bring no push; Codex).
    if let Some(call) = slot.outgoing.as_ref() {
        watch_meeting_pushes(qt, call, roster_push_watch::PushWatch::resumed());
    }
    // The second call's media may have taken the echo canceller with it
    // (a session that ends stops it): the held call gets it back.
    if teams_cli::calling::apm::current().is_none() {
        let _ = teams_cli::calling::apm::start();
    }
    // The reconnect watch read the other call's media path: it reads this
    // one's own session's again (the other's, still running while it ends
    // or waits on hold, keeps updating its own); with none (an operation
    // has it out), nothing it could judge.
    watch_shown_media(slot);
    // The second call's end (and its conversation's) still to come is not
    // the held call's (unless the second call is only held, not over).
    // Calls held for it are now held for the one coming back.
    if !swapped && let Some(id) = held.second.clone() {
        // (the call coming back is in the slot by now)
        let back = slot_call_id(slot);
        for h in held_calls_mut(slot) {
            if h.second.as_deref() == Some(id.as_str()) {
                h.second.clone_from(&back);
            }
        }
        slot.left_calls.push(id);
    }
    slot.waiting_restored = (!swapped).then(|| Restored {
        at: std::time::Instant::now(),
        call: slot_call_id(slot),
        peer: held.ui.peer_id.to_string().to_ascii_lowercase(),
    });
    // Invitations still on their way were for the second call.
    CALL_GENERATION.fetch_add(1, Ordering::SeqCst);
    let _ = qt.queue(|mut this| this.as_mut().forget_invites());
    let mut ui = held.ui;
    ui.recording_consent = slot
        .outgoing
        .as_ref()
        .map(|c| c.recording_consent())
        .unwrap_or_default();
    ui.capability = slot.outgoing.as_ref().map(|c| c.capability());
    // A meeting's window comes back as a joined one's is made: from the
    // meeting itself (its invitation link, capability, timers, recorder,
    // recording consent, phone audio, town hall...), not from what the
    // window showed.
    ui.joined = slot.outgoing.as_ref().filter(|_| ui.meeting).map(|c| {
        let mut view = JoinedView::of(c);
        view.resumed = true;
        (view, c.in_lobby())
    });
    (ui.e2ee, ui.e2ee_numbers) = match (slot.active.as_ref(), slot.outgoing.as_ref()) {
        (Some(c), _) => (c.is_e2ee(), c.e2ee_numbers().join(" ")),
        (None, Some(c)) => (c.is_e2ee(), c.e2ee_numbers().join(" ")),
        _ => (false, String::new()),
    };
    ui.processing = match (slot.active.as_ref(), slot.outgoing.as_ref()) {
        (Some(c), _) => c.processing(),
        (None, Some(c)) => c.processing(),
        _ => Default::default(),
    };
    // Its mute and audio as the call has them now (after shown_again, and
    // a click since reaches the call, not this older ui): decided here,
    // under the slot's lock; the window follows (TASK-1131).
    let now = match (slot.active.as_ref(), slot.outgoing.as_ref()) {
        (Some(c), _) => Some((c.is_muted(), c.audio_on())),
        // (A meeting with no media of its own has no mute but the window's.)
        (None, Some(c)) => Some((
            if c.mute_flag().is_some() {
                c.is_muted()
            } else {
                ui.muted
            },
            c.audio_on(),
        )),
        _ => None,
    };
    (ui.muted, ui.has_audio) = back_as_the_call_is(now, (ui.muted, ui.has_audio));
    window_shows_muted(ui.muted);
    window_shows_audio(ui.has_audio);
    // The recorders it named only in reduced form while held: asked about
    // once it's the call shown again (from the Qt thread, after every
    // generation change queued above), the answer filling only what the
    // roster hasn't said since (Codex).
    let reduced = std::mem::take(&mut ui.reduced_bots);
    let _ = qt.queue(move |this| {
        let qt = this.qt_thread();
        this.restore_held_call(ui);
        if !reduced.is_empty() {
            runtime().spawn(async move { fetch_compliance_of_call(&qt, reduced, None).await });
        }
    });
}

/// A held call brought back shows the mute and audio the call has (a
/// click between the hold and now set the call's), its held window's only
/// with no call in the slot (TASK-1131).
fn back_as_the_call_is(call: Option<(bool, bool)>, held_window: (bool, bool)) -> (bool, bool) {
    call.unwrap_or(held_window)
}

/// What the window shows of the call shown, kept with it while it's held.
fn shown_ui(r: &calling::CallRust) -> Ui {
    Ui {
        peer: calling::call_peer().clone(),
        peer_id: calling::call_peer_id().clone(),
        meeting: calling::call_meeting(),
        scheduled: calling::call_scheduled(),
        meet_now: calling::call_meet_now(),
        adhoc: calling::call_adhoc_meeting(),
        group: calling::call_group(),
        has_audio: calling::call_has_audio(),
        muted: calling::call_muted(),
        can_video: calling::call_can_video(),
        can_dtmf: calling::call_can_dtmf(),
        can_share: calling::call_can_share(),
        thread: calling::call_thread_id().clone(),
        roster: r.roster.clone(),
        peer_source: r.presenting.control.peer_source,
        peer_roster: r.presenting.control.peer_roster.clone(),
        processing: Default::default(),
        remote_frame: calling::call_remote_frame().clone(),
        recording_consent: Default::default(),
        muted_by_meeting: calling::call_muted_by_meeting(),
        invite_url: calling::call_invite_url().clone(),
        interp: None,
        stream_json: calling::call_stream_json().clone(),
        capability: None,
        joined: None,
        e2ee: false,
        e2ee_numbers: String::new(),
        content_events: Vec::new(),
        held_for: String::new(),
        share_meeting: calling::call_share_meeting().clone(),
        sharing_server_muted: calling::call_sharing_server_muted(),
        connected_at_ms: calling::call_connected_at_ms(),
        compliance: calling::call_compliance_json().clone(),
        reduced_bots: Vec::new(),
    }
}

/// Put the call shown on hold here (call waiting, or Resume of another
/// held call): nothing of it is sent or played, our camera and screen
/// stop, a meeting lets go of its videos, give/take control ends, its
/// Interpreter is saved with it. `first`: there is a call shown. Returns
/// its window state with its mic and Interpreter as they are now.
fn hold_shown(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    slot: &mut CallSlot,
    mut ui: Ui,
    first: bool,
) -> Ui {
    // Its recorders whose state is still to come (a lookup out as it goes
    // on hold, whose answer would be for a call no longer shown): asked
    // about again on its way back (Codex).
    for b in unresolved_of_shown(slot) {
        if !ui.reduced_bots.contains(&b) {
            ui.reduced_bots.push(b);
        }
    }
    // The first call's mic as it is now (before its hold below
    // touches it): it may have been muted or unmuted while the hold
    // was out, after the window's state was saved.
    let mic_muted = slot
        .active
        .as_ref()
        .map(|c| c.is_muted())
        .or_else(|| slot.outgoing.as_ref().map(|c| c.is_muted()));
    // Whatever the service said, nothing of the first call is sent
    // or played while the second is on (its media's own hold); our
    // camera and screen stop now, before the second call's media
    // exists; a meeting's videos and presentation stop coming.
    if let Some(c) = slot.active.as_mut() {
        c.set_held(true);
        // A Resume of it still out doesn't unhold it.
        c.queue().force_hold();
        if let Err(e) = c.set_camera(false, None) {
            tracing::debug!("call waiting: camera: {}", short_error(&e));
        }
        c.stop_share();
        // A camera or share change still waiting for its answer is
        // let go (the answer goes nowhere while it's held), and one
        // dropped by glare doesn't go again (TASK-0906).
        c.cancel_reoffer();
        let _ = c.take_glare_resend();
    }
    if let Some(c) = slot.outgoing.as_mut() {
        c.set_held(true);
        c.queue().force_hold();
        if let Err(e) = c.set_camera(false, None) {
            tracing::debug!("call waiting: camera: {}", short_error(&e));
        }
        c.stop_share();
        // A camera or share change still waiting for its answer is
        // let go (the answer goes nowhere while it's held), and one
        // dropped by glare doesn't go again (TASK-0906).
        c.cancel_reoffer();
        let _ = c.take_glare_resend();
        // A meeting lets go of its videos and presentation (asked
        // again from its roster on the way back). A 1:1 call on the
        // mixer keeps its subscriptions (its roster isn't kept to
        // ask again); while held its received video isn't shown
        // anywhere (the media's hold drops it).
        if ui.meeting {
            c.show_share(None);
            let _ = c.show_videos(&[]);
        }
    }
    // Give / take control ends there: nobody of the first call
    // controls our screen (or is controlled by us) from now on.
    if first {
        use teams_cli::calling::meeting_media::ControlCommand;
        for c in [
            ControlCommand::Sharing {
                on: false,
                enabled: false,
            },
            ControlCommand::Viewing(None),
        ] {
            if let Some(call) = slot.active.as_ref() {
                call.screen_control(c.clone());
            }
            if let Some(call) = slot.outgoing.as_ref() {
                call.screen_control(c);
            }
        }
        super::presenting::set_control_granted(false);
        super::presenting::stop_injector();
        teams_cli::calling::meeting_media::clear_control_role();
        // The second call's roster is told to its media in full.
        let _ = qt.queue(|mut this| this.as_mut().rust_mut().presenting_known.clear());
    }
    // Invitations still on their way were for the first call.
    CALL_GENERATION.fetch_add(1, Ordering::SeqCst);
    let _ = qt.queue(|mut this| this.as_mut().forget_invites());
    // The held meeting's Interpreter stays with it; the second call
    // starts with none.
    let mut ui = ui;
    if first && let Some(muted) = mic_muted {
        ui.muted = muted;
    }
    if first {
        let saved = std::mem::take(&mut *interp().lock().unwrap_or_else(|e| e.into_inner()));
        ui.interp = Some((saved, teams_cli::calling::ai_interpreter::listening_state()));
        teams_cli::calling::ai_interpreter::set_listening(None);
        emit_interpreter(qt);
    }
    ui
}

impl calling::qobject::CallBackend {
    /// Answer the waiting call: the call or meeting goes on hold (a 1:1
    /// call with the service's hold, so the other side hears it; a meeting
    /// locally, as the service's hold is for 1:1 calls) and the window
    /// turns to the second call.
    pub fn accept_waiting_call(self: Pin<&mut Self>, with_video: bool) {
        let ui = shown_ui(self.rust());
        // (the call shown's Transferring state stays with it: no switch)
        let transferring = calling::call_transfer() == "transferring";
        calling::set_call_waiting_json(QString::default());
        let qt = self.qt_thread();
        runtime().spawn(async move {
            // A 1:1 first call's hold (the service's) goes out before the
            // switch, in that call's queue without the slot (TASK-0490);
            // taken back if the switch doesn't happen after all.
            // The waiting call accepted and the first call held for it: the
            // switch goes on only with these two (while the hold is out, the
            // waiting call may hang up and another ring in its place).
            let (hold_first, accepted, first_id) = {
                let mut slot = call_slot().lock().await;
                let accepted = slot.waiting.as_ref().map(waiting_key);
                let first_id = MediaCall::of(&mut slot).and_then(|c| media_call_id(&c));
                (
                    holds_first(
                        accept_blocked(&slot, transferring).is_some(),
                        accepted.is_some(),
                        first_id.is_some(),
                        ui.meeting,
                    ),
                    accepted,
                    first_id,
                )
            };
            let first_held = if hold_first {
                Some(set_first_held_in(first_id.as_deref(), true).await)
            } else {
                None
            };
            let undo_hold = |slot: &CallSlot| {
                // Not if a consult started meanwhile needs the first call held.
                if undoes_hold(matches!(first_held, Some(Ok(()))), &slot.consult_state) {
                    let Some(first_id) = first_id.clone() else {
                        return;
                    };
                    // Prepared only while no consult holds it (one may begin
                    // before this resume's turn).
                    runtime().spawn(async move {
                        match resume_if_idle(&first_id).await {
                            Some(Err(e)) => {
                                tracing::warn!("call waiting: resume: {}", short_error(&e))
                            }
                            None => tracing::info!(
                                "call waiting: not resumed (the call changed, or a consult holds it)"
                            ),
                            Some(Ok(())) => {}
                        }
                    });
                }
            };
            let mut slot = call_slot().lock().await;
            // Something began after it rang that the switch would break:
            // it goes on ringing.
            if let Some(why) = accept_blocked(&slot, transferring) {
                undo_hold(&slot);
                if let Some(c) = slot.waiting.as_ref() {
                    tracing::info!(why, "call waiting: not now");
                    let toast = toast_json(
                        &c.caller_name(),
                        &c.caller_id().unwrap_or_default(),
                        c.has_video(),
                        &super::incoming_toast_json(c),
                    );
                    let _ = qt.queue(move |_| {
                        calling::set_call_waiting_json(QString::from(toast.as_str()));
                    });
                }
                return;
            }
            // Only the call that was accepted (not one that rang after it
            // hung up), and only while the first call is still the one
            // held for it.
            let first_now = MediaCall::of(&mut slot).and_then(|c| media_call_id(&c));
            if first_changed(&first_now, &first_id) {
                tracing::info!("call waiting: the first call changed; not switched");
                undo_hold(&slot);
                return;
            }
            let Some(call) = slot
                .waiting
                .take_if(|c| accepted.as_ref() == Some(&waiting_key(c)))
            else {
                tracing::info!("call waiting: the accepted call isn't waiting any more");
                undo_hold(&slot);
                return;
            };
            // The call ended while this one rang: it's answered as any call.
            let first = slot.active.is_some() || slot.outgoing.is_some();
            let held = if !first {
                Ok(())
            } else if ui.meeting {
                if let Some(c) = slot.outgoing.as_ref() {
                    c.set_held(true);
                }
                Ok(())
            } else {
                first_held.unwrap_or_else(|| Err(anyhow::anyhow!("the first call changed")))
            };
            if let Err(e) = held {
                tracing::warn!("call waiting: hold: {}", short_error(&e));
            }
            let mut ui = hold_shown(&qt, &mut slot, ui, first);
            ui.held_for = first_id.clone().unwrap_or_default();
            let id = call.call_id();
            let (peer, peer_id, video, thread) = (
                call.caller_name(),
                call.caller_id().unwrap_or_default(),
                call.has_video(),
                call.thread_id().unwrap_or_default(),
            );
            if first {
                let held = Held {
                    active: slot.active.take(),
                    outgoing: slot.outgoing.take(),
                    ui,
                    second: id.clone(),
                    superseded_untagged: std::mem::take(&mut slot.superseded_untagged),
                    since_ms: now_ms(),
                };
                push_held(&mut slot, held);
                publish_held(&qt, &slot);
            }
            // Noted as not ours while it rang: it's ours now.
            if let Some(id) = &id {
                slot.unanswered_while_busy.retain(|u| u != id);
            }
            slot.ringing = Some(call);
            drop(slot);
            tracing::info!(
                video = with_video,
                "call waiting: answering the second call"
            );
            // The meeting its content is saved with (content_share's
            // content_of finds it there by this).
            let held_for = first_id.clone().unwrap_or_default();
            let _ = qt.queue(move |mut this| {
                // The held call's content sharing (Whiteboard, PowerPoint
                // Live, Excel Live, Annotate) waits with it; the second
                // call starts with none.
                if first {
                    let recent = this.rust().content.recent.clone();
                    let mut content = std::mem::take(&mut this.as_mut().rust_mut().content);
                    content.held_for = held_for;
                    this.as_mut().rust_mut().held_content.push(content);
                    this.as_mut().rust_mut().content.recent = recent;
                    this.as_mut().show_content();
                }
                calling::set_call_camera_on(false);
                calling::set_call_sharing(false);
                // The held meeting's sharing rules aren't the second call's.
                calling::set_call_share_meeting(QString::default());
                calling::set_call_sharing_server_muted(false);
                // A town hall's stream player stops (it plays on its own,
                // apart from the call's media).
                calling::set_call_stream_json(QString::default());
                calling::set_call_peer(QString::from(peer.as_str()));
                calling::set_call_peer_id(QString::from(peer_id.as_str()));
                calling::set_call_video_offered(video);
                calling::set_call_meeting(false);
                calling::set_call_scheduled(false);
                calling::set_call_meet_now(false);
                calling::set_call_adhoc_meeting(false);
                calling::set_call_group(false);
                calling::set_call_held(false);
                calling::set_call_held_by_peer(false);
                calling::set_call_remote_frame(QString::default());
                // The second call's chat (bubbles); the first's is kept in
                // its Ui for the way back.
                calling::set_call_thread_id(QString::from(thread.as_str()));
                this.as_mut().rust_mut().roster.clear();
                calling::set_call_roster_json(QString::from("[]"));
                this.as_mut().answer_rung(with_video);
            });
        });
    }

    /// Resume a held call (the held-call bar's Resume; Teams' Resume on a
    /// held call's window): the call shown goes on hold in its place, as
    /// for a waiting call (a 1:1 call with the service's hold), and the
    /// held one comes back and is resumed.
    pub fn resume_held_call(self: Pin<&mut Self>, call_id: &QString) {
        let target = call_id.to_string();
        let ui = shown_ui(self.rust());
        let transferring = calling::call_transfer() == "transferring";
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let shown_id = {
                let mut slot = call_slot().lock().await;
                if !held_calls(&slot).any(|h| h.call_id().as_deref() == Some(target.as_str())) {
                    tracing::info!("call waiting: resume: that call isn't held");
                    return;
                }
                if let Some(why) = accept_blocked(&slot, transferring) {
                    tracing::info!(why, "call waiting: resume: not now");
                    return;
                }
                MediaCall::of(&mut slot).and_then(|c| media_call_id(&c))
            };
            let first = shown_id.is_some();
            // The call shown's hold (the service's) goes out first, in its
            // queue without the slot; taken back if the switch doesn't
            // happen after all.
            let first_held = if first && !ui.meeting {
                Some(set_first_held_in(shown_id.as_deref(), true).await)
            } else {
                None
            };
            let undo_hold = |first_held: &Option<anyhow::Result<()>>| {
                if let (Some(Ok(())), Some(id)) = (first_held, shown_id.clone()) {
                    runtime().spawn(async move {
                        if let Some(Err(e)) = resume_if_idle(&id).await {
                            tracing::warn!("call waiting: resume: {}", short_error(&e));
                        }
                    });
                }
            };
            let mut slot = call_slot().lock().await;
            let now = MediaCall::of(&mut slot).and_then(|c| media_call_id(&c));
            // (a merge asked while the hold was out waits for its outcome)
            if now != shown_id || accept_blocked(&slot, transferring).is_some() {
                tracing::info!("call waiting: resume: the call shown changed; not switched");
                undo_hold(&first_held);
                return;
            }
            let Some(back) = take_held(&mut slot, &target) else {
                tracing::info!("call waiting: resume: the held call is gone");
                undo_hold(&first_held);
                return;
            };
            if let Some(Err(e)) = &first_held {
                tracing::warn!("call waiting: hold: {}", short_error(e));
            }
            if first
                && ui.meeting
                && let Some(c) = slot.outgoing.as_ref()
            {
                c.set_held(true);
            }
            let mut ui = hold_shown(&qt, &mut slot, ui, first);
            let held_for = shown_id.clone().unwrap_or_default();
            ui.held_for = held_for.clone();
            if first {
                let held = Held {
                    active: slot.active.take(),
                    outgoing: slot.outgoing.take(),
                    ui,
                    second: Some(target.clone()),
                    superseded_untagged: std::mem::take(&mut slot.superseded_untagged),
                    since_ms: now_ms(),
                };
                push_held(&mut slot, held);
                // Its content sharing waits with it (before the other's
                // comes back: queued in order).
                let _ = qt.queue(move |mut this| {
                    let recent = this.rust().content.recent.clone();
                    let mut content = std::mem::take(&mut this.as_mut().rust_mut().content);
                    content.held_for = held_for;
                    this.as_mut().rust_mut().held_content.push(content);
                    this.as_mut().rust_mut().content.recent = recent;
                    this.as_mut().show_content();
                });
            }
            // The call shown's town hall stream player stops (it plays on
            // its own, apart from the call's media); the held call's comes
            // back with it.
            let _ = qt.queue(|_| calling::set_call_stream_json(QString::default()));
            tracing::info!(
                held = held_count(&slot),
                "call waiting: resuming a held call"
            );
            bring_back(&qt, &mut slot, back, true);
            drop(slot);
            // It's resumed as Resume on it does (toggle_hold): shown resumed
            // only once the service took it; refused, it stays on hold with
            // its Resume, and the status line says why.
            let resumed = set_first_held_in(Some(&target), false).await;
            let _ = qt.queue(move |this| {
                if shown_call_id(this.rust()).as_deref() != Some(target.as_str()) {
                    return;
                }
                match resumed {
                    Ok(()) => calling::set_call_held(false),
                    Err(e) => {
                        tracing::warn!("call waiting: resume: {}", short_error(&e));
                        core_status(QString::from(
                            tr("Hold: %1").replace("%1", &short_error(&e)).as_str(),
                        ));
                    }
                }
            });
        });
    }

    /// Decline the waiting call; the call goes on.
    pub fn decline_waiting_call(self: Pin<&mut Self>) {
        calling::set_call_waiting_json(QString::default());
        runtime().spawn(async {
            let Some(call) = call_slot().lock().await.waiting.take() else {
                return;
            };
            tracing::info!("call waiting: declined the second call");
            let result = async { CallAuth::load().await?.decline(&call).await }.await;
            if let Err(e) = result {
                tracing::warn!("call waiting: decline failed: {}", short_error(&e));
            }
        });
    }

    /// The window shows the held call again, on hold.
    fn restore_held_call(mut self: Pin<&mut Self>, mut ui: Ui) {
        // Share's rules as the call coming back had them (a 1:1 call has
        // none).
        calling::set_call_share_meeting(if ui.meeting {
            ui.share_meeting.clone()
        } else {
            QString::default()
        });
        calling::set_call_sharing_server_muted(ui.meeting && ui.sharing_server_muted);
        // Its compliance recorders, as they stand now (the second call's
        // were its own).
        calling::set_call_compliance_json(ui.compliance.clone());
        // The other call's meeting capabilities go before this call's
        // thread and roster come back: a 1:1 call has none, and a meeting's
        // own are restored with it (show_capability, below). Hidden names
        // in particular would otherwise be taken as this call's, and its
        // chat kept masked for the session (Codex).
        calling::set_call_reactions_off(false);
        calling::set_call_presenter_limited(false);
        calling::set_call_identities_masked(false);
        // Its clock, from when it connected (the window stays "connected").
        if ui.connected_at_ms > 0.0 {
            calling::set_call_connected_at_ms(ui.connected_at_ms);
        }
        // What was the second call's goes with it (its transfer too).
        teams_cli::calling::meeting_media::clear_control_role();
        calling::set_call_transfer("");
        self.as_mut().rust_mut().presenting_viewing = None;
        self.as_mut().rust_mut().presenting_known.clear();
        self.as_mut().rust_mut().presenting.control = Default::default();
        self.as_mut().rust_mut().presenting.control.peer_source = ui.peer_source;
        self.as_mut().rust_mut().presenting.control.peer_roster = ui.peer_roster;
        // Its content sharing, as it was.
        let saved = self
            .rust()
            .held_content
            .iter()
            .position(|c| c.held_for == ui.held_for);
        if let Some(mut content) = saved.map(|i| self.as_mut().rust_mut().held_content.remove(i)) {
            content.recent = std::mem::take(&mut self.as_mut().rust_mut().content.recent);
            self.as_mut().rust_mut().content = content;
            self.as_mut().show_content();
        }
        // What happened to it meanwhile, in order.
        if !ui.content_events.is_empty() {
            let events = std::mem::take(&mut ui.content_events);
            let qt = self.qt_thread();
            runtime().spawn(async move {
                for e in events {
                    super::content_share::content_event(&e, &qt).await;
                }
            });
        }
        // Captions and real-time text were the second call's (its words,
        // and a composer that would go to the held call).
        self.as_mut().reset_captions();
        calling::set_call_held_by_peer(false);
        calling::set_call_e2ee(ui.e2ee);
        calling::set_call_e2ee_numbers(QString::from(ui.e2ee_numbers.as_str()));
        calling::set_call_camera_on(false);
        calling::set_call_sharing(false);
        calling::set_call_peer(ui.peer);
        let peer = ui.peer_id.to_string().to_ascii_lowercase();
        calling::set_call_peer_id(ui.peer_id);
        calling::set_call_meeting(ui.meeting);
        calling::set_call_scheduled(ui.scheduled);
        calling::set_call_meet_now(ui.meet_now);
        calling::set_call_adhoc_meeting(ui.adhoc);
        calling::set_call_group(ui.group);
        // (Decided and mirrored by bring_back, under the slot's lock.)
        calling::set_call_has_audio_shown(ui.has_audio);
        // The held call's own microphone (the second call's mute was its).
        calling::set_call_muted_shown(ui.muted);
        calling::set_call_muted_by_meeting(ui.muted_by_meeting);
        calling::set_call_invite_url(ui.invite_url);
        calling::set_call_can_video(ui.can_video);
        calling::set_call_can_dtmf(ui.can_dtmf);
        calling::set_call_can_share(ui.can_share);
        calling::set_call_thread_id(ui.thread);
        // A 1:1 call keeps no roster in the window: what its roster said
        // while held is only for its other side's streams (below).
        let (roster, one_to_one_peer) = held_roster(ui.roster, &peer, ui.meeting);
        let json = serde_json::to_string(&roster).unwrap_or_else(|_| "[]".into());
        self.as_mut().rust_mut().roster = roster;
        calling::set_call_roster_json(QString::from(json.as_str()));
        // A meeting asks for its videos and presentation again (they were
        // let go while it was held).
        self.as_mut().show_processing(ui.processing);
        calling::set_call_remote_frame(ui.remote_frame);
        if ui.meeting {
            self.as_mut().apply_roster(Vec::new());
            if let Some((view, in_lobby)) = ui.joined {
                self.as_mut().show_joined(view, in_lobby);
                // The held call's audio as it's brought back with (decided
                // by bring_back; the view's may be older).
                calling::set_call_has_audio_shown(ui.has_audio);
            } else if let Some(cap) = ui.capability {
                self.as_mut().show_capability(cap, false);
            }
            // Its Interpreter as it was (our language group and balance).
            if let Some((i, listening)) = ui.interp {
                *interp().lock().unwrap_or_else(|e| e.into_inner()) = i;
                teams_cli::calling::ai_interpreter::set_listening(listening);
                emit_interpreter(&self.qt_thread());
            }
            // The town hall's stream as it was playing.
            if !ui.stream_json.is_empty() {
                calling::set_call_stream_json(ui.stream_json);
            }
            // Our raised hand as its roster has it.
            calling::set_call_hand_raised(hand_raised(&self.rust().roster, &core_user_mri()));
            // Its lobby (who waits there changed, or the second call's
            // showed).
            self.as_mut().rust_mut().lobby_people.clear();
            runtime().spawn(refresh_lobby(self.qt_thread()));
        } else if let Some(p) = one_to_one_peer {
            // A 1:1 call on Teams' mixer: its other side's streams as its
            // roster last named them (moved there, or changed, while it
            // was held), asked for again.
            self.as_mut().one_to_one_streams(p);
        }
        // The second call's transcript isn't this one's (its own history
        // loads again when the pane opens).
        self.as_mut().show_transcript(Vec::new(), true);
        calling::set_call_held(true);
        calling::set_call_state(QString::from("connected"));
        // Its recording consent: while still needed, its mic, camera and
        // sharing stay off (after the mute state above, so the gate wins).
        self.as_mut().show_recording_consent(ui.recording_consent);
        self.as_mut().call_switched();
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    // TASK-1131: a held call brought back shows the mute and audio the call
    // has now, not its held window's: a click since (on the second call's
    // window) reached the call.
    #[test]
    fn a_call_brought_back_shows_the_mute_it_has_now() {
        // Held muted, the second call unmuted, a click unmuted it before the
        // restore ran.
        assert_eq!(
            back_as_the_call_is(Some((false, true)), (true, true)),
            (false, true),
            "the held window's older mute was shown over the call's"
        );
        // Held unmuted, a click muted it.
        assert_eq!(
            back_as_the_call_is(Some((true, true)), (false, true)),
            (true, true)
        );
        // Its audio the same way.
        assert_eq!(
            back_as_the_call_is(Some((false, false)), (false, true)),
            (false, false)
        );
        assert_eq!(back_as_the_call_is(None, (true, false)), (true, false));
    }

    /// Merge Calls: the server ends the held call's old leg (sent by its
    /// other side) after the merge took it; that's not the merged call's
    /// end, for a while.
    #[test]
    fn a_merged_calls_old_leg_end_is_its_own_for_a_while() {
        let end = |sender: &str| {
            serde_json::json!({
                "callAgentPath": "conversation/conversationEnd",
                "body": {"code": 0, "callControllerTransactionEnd": {"sender": {"id": sender}}}
            })
            .to_string()
        };
        let mut slot = CallSlot::default();
        assert!(!merged_leg_ended(
            &mut slot,
            &end("8:orgid:aaa"),
            None,
            false
        ));
        slot.merged_away = Some(MergedAway {
            owner: Owner {
                call_id: Some("held-call".into()),
                answered_peer: Some("8:orgid:AAA".into()),
                ..Default::default()
            },
            me: Some("8:orgid:me".into()),
            at: std::time::Instant::now(),
        });
        assert!(merged_leg_ended(
            &mut slot,
            &end("8:orgid:aaa"),
            None,
            false
        ));
        assert!(
            !merged_leg_ended(&mut slot, &end("8:orgid:bbb"), None, false),
            "the merged call's own end (its other side hung up)"
        );
        // Live: its conversation's end, then its call/end, with no sender.
        let conversation_end = serde_json::json!({
            "callAgentPath": "conversation/conversationEnd/",
            "body": {"code": 0, "subCode": 5010, "sender": null,
                "phrase": "This conversation has ended as only one participant was remaining in the conversation"}
        })
        .to_string();
        let call_end = serde_json::json!({
            "callAgentPath": "call/end/",
            "body": {"callEnd": {"code": 0, "subCode": 5003, "sender": null}, "debugContent": null}
        })
        .to_string();
        assert!(merged_leg_ended(&mut slot, &conversation_end, None, false));
        assert!(merged_leg_ended(&mut slot, &call_end, None, false));
        assert!(
            merged_leg_ended(&mut slot, &end("8:orgid:ME"), None, false),
            "our leaving it"
        );
        assert!(
            !merged_leg_ended(&mut slot, &call_end, Some("tag-of-another"), false),
            "a tagged end is its tag's"
        );
        let roster = serde_json::json!({"participants": {"8:orgid:aaa": {}}}).to_string();
        assert!(
            !merged_leg_ended(&mut slot, &roster, None, false),
            "only its end"
        );
        if let Some(m) = slot.merged_away.as_mut()
            && let Some(at) = std::time::Instant::now().checked_sub(MERGED_LEG_ENDS * 2)
        {
            m.at = at;
        }
        assert!(!merged_leg_ended(
            &mut slot,
            &end("8:orgid:aaa"),
            None,
            false
        ));
        assert!(slot.merged_away.is_none(), "forgotten once past");
    }

    /// Merge Calls waits for the service's add of the held person, as
    /// Teams (it leaves the held call only then): their success or failure
    /// on the call shown answers it; anyone else's add doesn't.
    #[test]
    fn a_merge_is_answered_by_the_held_persons_add() {
        let pending = || PendingMerge {
            person: "8:orgid:AAA".into(),
            me: None,
            shown: Default::default(),
            call_id: None,
            into: None,
            at: std::time::Instant::now(),
        };
        let ok = |id: &str| {
            serde_json::json!({
                "callAgentPath": "conversation/addParticipantSuccess/",
                "body": {"participants": [id]}
            })
        };
        let mut slot = CallSlot::default();
        assert_eq!(
            merge_outcome(&mut slot, &ok("8:orgid:aaa")),
            None,
            "no merge asked"
        );
        slot.merging = Some(pending());
        assert_eq!(merge_outcome(&mut slot, &ok("8:orgid:bbb")), None);
        assert!(slot.merging.is_some(), "someone else's add");
        assert_eq!(merge_outcome(&mut slot, &ok("8:orgid:aaa")), Some(true));
        assert!(slot.merging.is_none());
        // Live (2026-12-10): leaving the held call first.
        slot.merging = Some(pending());
        let failed = serde_json::json!({
            "callAgentPath": "conversation/addParticipantFailure/",
            "body": {"participantInfos": [{
                "participant": {"id": "8:orgid:aaa"},
                "transactionEnd": {"code": 404, "subCode": 10202, "phrase": "Replacement call was not found."}
            }]}
        });
        assert_eq!(merge_outcome(&mut slot, &failed), Some(false));
        assert!(slot.merging.is_none());
    }

    /// A merge's request goes only to the call shown when it was asked:
    /// not once that call ended and another came back in its place, nor
    /// for a merge since abandoned (Codex on #382).
    #[test]
    fn a_merge_goes_only_to_the_call_it_was_asked_for() {
        let mut slot = CallSlot::default();
        let token = begin_merge(&mut slot, "8:orgid:aaa".into(), None, "B, A".into(), None);
        assert!(merge_still_for_shown(&slot, token));
        // (the call shown changed while the chat was made)
        if let Some(m) = slot.merging.as_mut() {
            m.into = Some("call-b".into());
        }
        assert!(!merge_still_for_shown(&slot, token));
        merge_abandoned(&mut slot, token);
        assert!(slot.merging.is_none());
        assert!(!merge_still_for_shown(&slot, token));
        // A later merge isn't the earlier one's.
        std::thread::sleep(std::time::Duration::from_millis(2));
        let later = begin_merge(&mut slot, "8:orgid:aaa".into(), None, "B, A".into(), None);
        assert!(merge_still_for_shown(&slot, later));
        assert!(!merge_still_for_shown(&slot, token));
    }

    /// Up to three held calls (Teams desktop): the newest on top, then
    /// the others newest first; a waiting call rings only while fewer are
    /// held.
    #[test]
    fn held_calls_stack_newest_first_up_to_three() {
        let held = |name: &str| Held {
            active: None,
            outgoing: None,
            ui: Ui {
                peer: QString::from(name),
                ..Default::default()
            },
            second: None,
            superseded_untagged: false,
            since_ms: 0,
        };
        let names = |slot: &CallSlot| {
            held_calls(slot)
                .map(|h| h.ui.peer.to_string())
                .collect::<Vec<_>>()
        };
        let mut slot = CallSlot::default();
        assert_eq!(held_count(&slot), 0);
        for n in ["A", "B", "C"] {
            push_held(&mut slot, held(n));
        }
        assert_eq!(held_count(&slot), MAX_HELD);
        assert_eq!(names(&slot), ["C", "B", "A"]);
        // The shown call ended: the newest comes back (restore), the next
        // newest goes on top.
        let back = slot.waiting_held.take();
        slot.waiting_held = slot.held_more.pop();
        assert_eq!(back.map(|h| h.ui.peer.to_string()).as_deref(), Some("C"));
        assert_eq!(names(&slot), ["B", "A"]);
    }
}
