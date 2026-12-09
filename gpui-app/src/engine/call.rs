//! Calls and meetings: the engine's calling stack behind [`Cmd`]/[`Event`].
//!
//! One [`CallSession`] per app. It owns the single call we may be in (an
//! `OutgoingCall`: a call we placed or a meeting we joined, or an
//! `ActiveCall`: an incoming call we answered), the call that rings, and
//! the model `Meeting` the UI shows. It is a trimmed port of what the Qt
//! app's `desktop/src/backend*.rs` does around `teams_cli::calling`:
//!
//! - placing and joining: `outgoing::place_call`, `start_group_call`,
//!   `join_meeting` (backend_qobject.rs:1349 `start_call_with`, :1865
//!   `start_group_call_as`, :3858 `start_meeting_join`);
//! - answering: `incoming::CallAuth::answer` / `decline`
//!   (backend_qobject.rs:1052 `answer_rung`);
//! - the pushed call events, read from `event_hub` like backend.rs:13245
//!   `on_call_event` does (roster, speakers, lobby, re-offers, end);
//! - mute, camera, share, hand, leave (backend_qobject.rs:6807 `toggle_mute`,
//!   :6682 `toggle_camera`, backend.rs:5585 `offer_screen`, :4217 `hang_up`).
//!
//! Left out on purpose: call waiting, transfer/park/consult, breakout rooms,
//! captions, recording consent, Teams Rooms mode, town halls, phone audio.
//!
//! Everything runs on the engine's tokio runtime. State sits behind one
//! `tokio::sync::Mutex`; the network waits of placing and answering happen
//! *outside* it so a ringing call never blocks mute or leave.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use anyhow::{Result, anyhow};
use futures::channel::mpsc::UnboundedSender;
use teams_cli::calling::incoming::{self, ActiveCall, CallAuth, IncomingCall};
use teams_cli::calling::outgoing::{self, OutgoingCall};
use teams_cli::calling::ringtone::Ringtone;
use teams_cli::calling::roster;
use teams_cli::calling::screencast::{ScreenCapture, Source};
use teams_cli::calling::webrtc_audio::Reoffer;
use teams_cli::calling::{camera, frames};
use teams_cli::event_hub::{self, EventKind};
use tokio::sync::{Mutex, oneshot};
use tokio::task::AbortHandle;

use super::{Cmd, Event, map};
use crate::model::*;

type Ev = UnboundedSender<Event>;
type Titles = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;
type Capture = (ScreenCapture, std::sync::mpsc::Receiver<camera::YuvFrame>);

/// An unanswered call stops ringing (and counts as missed) after this long.
const RING_TIMEOUT: Duration = Duration::from_secs(45);
/// Housekeeping tick of a running call (share ended, 1:1 video appeared).
const TICK: Duration = Duration::from_millis(700);
/// The width we ask for a participant's camera (their tile's width).
const VIDEO_WIDTH: u32 = 960;
/// Frame key of the other person's camera / screen in a 1:1 call, and of
/// our own camera preview (`calling::webrtc_audio` / `webrtc_video`).
const KEY_REMOTE: &str = "remote";
const KEY_SHARE: &str = "share";
const KEY_SELF: &str = "self";

fn emit(ev: &Ev, e: Event) {
    let _ = ev.unbounded_send(e);
}

fn say(ev: &Ev, text: impl Into<String>) {
    emit(ev, Event::Error(text.into()));
}

fn now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

/// The call we are in, whichever way it came about.
enum Leg {
    /// Placed by us, or a meeting we joined.
    Out(OutgoingCall),
    /// An incoming call we answered.
    In(ActiveCall),
}

macro_rules! either {
    ($leg:expr, $c:ident => $e:expr) => {
        match $leg {
            Leg::Out($c) => $e,
            Leg::In($c) => $e,
        }
    };
}

impl Leg {
    fn describes_media(&self) -> bool {
        match self {
            Leg::Out(c) => c.describes_media(),
            Leg::In(c) => c.describes_media(),
        }
    }
    fn is_sharing(&self) -> bool {
        either!(self, c => c.is_sharing())
    }
    fn share_ended(&self) -> bool {
        either!(self, c => c.share_ended())
    }
    fn can_share(&self) -> bool {
        either!(self, c => c.can_share())
    }
    fn can_reoffer(&self) -> bool {
        either!(self, c => c.can_reoffer())
    }
    fn reoffer_pending(&self) -> bool {
        either!(self, c => c.reoffer_pending())
    }
    fn set_camera(&mut self, on: bool, device: Option<String>) -> Result<()> {
        either!(self, c => c.set_camera(on, device))
    }
    fn stop_share(&mut self) {
        either!(self, c => c.stop_share())
    }
    fn start_share(&mut self, (capture, frames): Capture) -> Result<()> {
        either!(self, c => c.start_share(capture, frames))
    }
    fn show_videos(&self, sources: &[(i64, u32)]) -> HashMap<i64, String> {
        either!(self, c => c.show_videos(sources))
    }
    fn show_share(&self, source: Option<i64>) {
        either!(self, c => c.show_share(source))
    }
    fn control_video(&self, source: i64, params: &str) {
        either!(self, c => c.control_video(source, params))
    }

    async fn describe_media(&self, camera: bool, sharing: bool) -> Result<()> {
        match self {
            Leg::Out(c) => c.describe_media(camera, sharing).await,
            Leg::In(c) => match c.media_descriptions_request() {
                Some((link, body)) => incoming::post_media_descriptions(&CallAuth::load().await?, &link, &body).await,
                None => Ok(()),
            },
        }
    }

    async fn offer_media(&mut self, change: Reoffer) -> Result<()> {
        match self {
            Leg::Out(c) => c.offer_media(change).await,
            Leg::In(c) => c.offer_media(&CallAuth::load().await?, change).await,
        }
    }

    async fn acknowledge(&self, link: &str) -> Result<()> {
        match self {
            Leg::Out(c) => c.acknowledge_answer(link).await,
            Leg::In(c) => c.acknowledge_answer(&CallAuth::load().await?, link).await,
        }
    }

    async fn answer_renegotiation(&mut self, event: &serde_json::Value) -> Result<bool> {
        match self {
            Leg::Out(c) => c.answer_renegotiation(event).await,
            Leg::In(c) => c.answer_renegotiation(&CallAuth::load().await?, event).await,
        }
    }

    /// Ends the call for everyone (a 1:1 call) or leaves the meeting.
    async fn hang_up(self) -> Result<()> {
        match self {
            Leg::Out(c) => c.hang_up().await,
            Leg::In(c) => CallAuth::load().await?.hang_up(c).await,
        }
    }
}

#[derive(Default)]
struct Inner {
    /// Counts calls; tasks of an older call must not touch the current one.
    gen_id: u64,
    /// A call is being placed or joined (`cancel` withdraws it).
    placing: bool,
    cancel: Option<oneshot::Sender<()>>,
    /// The ringback tone while a call we placed rings.
    ringback: Option<super::ringback::Ringback>,
    leg: Option<Leg>,
    ringing: Option<IncomingCall>,
    ringtone: Option<Ringtone>,
    /// Our MRI, lowercase (roster ids are).
    me: String,
    me_name: String,
    /// The roster of a meeting or group call, in join order.
    roster: Vec<roster::Participant>,
    /// 1:1 calls: the other person (the roster is not needed there).
    peer: Option<(Mri, String)>,
    /// Audio sources that speak now / the dominant one.
    speaking: Vec<i64>,
    dominant: Option<i64>,
    /// Camera frame key per participant id, from the last `show_videos`.
    keys: HashMap<String, String>,
    share_key: Option<(String, String)>,
    /// The screen picked for a re-offer that waits for its answer.
    share_pending: Option<Capture>,
    /// Unmuting asked of a meeting that had muted us.
    unmute_pending: bool,
    /// What the UI shows now, and what was last sent to it.
    view: Meeting,
    emitted: Option<Meeting>,
    tick: Option<AbortHandle>,
}

/// The app's one call session. `Default` so it can live in the live
/// backend's shared state.
#[derive(Default)]
pub struct CallSession {
    inner: Mutex<Inner>,
    titles: StdMutex<Option<Titles>>,
    seq: AtomicU64,
}

impl CallSession {
    /// Begins listening to the engine's pushed call events (the invitations
    /// and everything a running call says). `titles` names a chat by id.
    /// Returns the listener's handle (abort it on sign-out).
    pub fn start(self: &Arc<Self>, ev: Ev, me: Mri, me_name: String, titles: Titles) -> AbortHandle {
        *self.titles.lock().unwrap_or_else(|e| e.into_inner()) = Some(titles);
        devices::apply_saved();
        let this = self.clone();
        // Subscribe before returning so no invitation is missed.
        let mut rx = event_hub::subscribe();
        let task = tokio::spawn(async move {
            {
                let mut g = this.inner.lock().await;
                g.me = me.to_ascii_lowercase();
                g.me_name = me_name;
            }
            use tokio::sync::broadcast::error::RecvError;
            loop {
                match rx.recv().await {
                    Ok(e) if e.kind == EventKind::Call => this.on_event(&ev, &e.json).await,
                    Ok(_) => {}
                    Err(RecvError::Lagged(n)) => tracing::warn!("call events: missed {n}"),
                    Err(RecvError::Closed) => return,
                }
            }
        });
        task.abort_handle()
    }

    fn title_of(&self, conv: &str) -> Option<String> {
        let f = self.titles.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
        f(conv)
    }

    /// One UI command about calls. Returns false if `cmd` is not one.
    pub async fn handle(self: &Arc<Self>, cmd: Cmd, ev: &Ev) -> bool {
        match cmd {
            Cmd::Call { conv } => self.place(conv, ev).await,
            Cmd::TestCall => self.test_call(ev).await,
            Cmd::Answer { video } => self.answer(video, ev).await,
            Cmd::Decline => self.decline(ev).await,
            Cmd::JoinMeeting { join_url } => self.join(join_url, ev).await,
            Cmd::LeaveMeeting => self.leave(ev).await,
            Cmd::SetMuted(m) => self.set_muted(m, ev).await,
            Cmd::SetCamera(on) => self.set_camera(on, ev).await,
            Cmd::SetSharing(on) => self.set_sharing(on, ev).await,
            Cmd::RaiseHand(up) => self.raise_hand(up, ev).await,
            _ => return false,
        }
        true
    }

    // ------------------------------------------------------------- placing

    /// Marks the session busy and shows the call's window; `Err` when busy.
    async fn begin(&self, ev: &Ev, title: String, conv: Option<ConvId>, phase: CallPhase, is_call: bool) -> Option<(u64, oneshot::Receiver<()>)> {
        let mut g = self.inner.lock().await;
        if g.placing || g.leg.is_some() || g.ringing.is_some() {
            say(ev, "Du bist bereits in einem Anruf");
            return None;
        }
        g.placing = true;
        g.gen_id = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, rx) = oneshot::channel();
        g.cancel = Some(tx);
        g.roster.clear();
        g.peer = None;
        g.speaking.clear();
        g.dominant = None;
        g.keys.clear();
        g.share_key = None;
        g.unmute_pending = false;
        g.view = Meeting {
            id: format!("call-{}", g.gen_id),
            title,
            conv,
            phase,
            is_call,
            ..Default::default()
        };
        let id = g.gen_id;
        self.show(&mut g, ev);
        Some((id, rx))
    }

    async fn place(self: &Arc<Self>, conv: ConvId, ev: &Ev) {
        let title = self.title_of(&conv).unwrap_or_else(|| "Anruf".into());
        let group = outgoing::is_group_chat(&conv) && !teams_cli::api::known_one_on_one_thread(&conv);
        let my_oid = teams_cli::config::Config::load().ok().and_then(|c| c.object_id()).unwrap_or_default();
        // A 1:1 chat with a thread's id ("" below): place_call finds the
        // other person from the chat's members.
        let callee = if group {
            None
        } else if teams_cli::api::known_one_on_one_thread(&conv) {
            Some(String::new())
        } else {
            match outgoing::callee_mri_for_chat(&conv, &my_oid) {
                Some(c) => Some(c),
                None => return say(ev, "Anrufe gibt es nur in 1:1- und Gruppenchats"),
            }
        };
        let Some((id, cancel)) = self.begin(ev, title.clone(), Some(conv.clone()), CallPhase::Calling, true).await else { return };
        self.inner.lock().await.ringback = super::ringback::Ringback::start();
        let result = match &callee {
            None => outgoing::start_group_call(&conv, teams_cli::calling::signaling::GroupCallKind::Ring, cancel).await,
            Some(callee) => outgoing::place_call(&conv, callee, false, cancel).await,
        };
        let peer = callee.map(|c| {
            let mri = if c.is_empty() { map::peer_from_id(&conv, &my_oid).unwrap_or_default() } else { c };
            (mri, title.clone())
        });
        self.placed(id, result, peer, false, ev).await;
    }

    /// Teams' test call (Settings ▸ Devices ▸ Make a test call).
    async fn test_call(self: &Arc<Self>, ev: &Ev) {
        let Some((id, cancel)) = self.begin(ev, "Testanruf".into(), None, CallPhase::Calling, true).await else { return };
        self.inner.lock().await.ringback = super::ringback::Ringback::start();
        let result = outgoing::start_test_call(cancel).await;
        self.placed(id, result, None, false, ev).await;
    }

    async fn join(self: &Arc<Self>, join_url: String, ev: &Ev) {
        let Some(link) = outgoing::MeetingLink::parse_join(&join_url) else {
            return say(ev, "Der Meeting-Link ist ungültig");
        };
        let Some((id, cancel)) = self.begin(ev, "Meeting".into(), None, CallPhase::Connecting, false).await else { return };
        let tag = outgoing::new_call_tag();
        let result = outgoing::join_meeting(&link, &tag, cancel).await;
        self.placed(id, result, None, false, ev).await;
    }

    /// The outcome of placing or joining: stores the call and shows it.
    async fn placed(self: &Arc<Self>, id: u64, result: Result<OutgoingCall>, peer: Option<(Mri, String)>, video: bool, ev: &Ev) {
        let mut g = self.inner.lock().await;
        // Answered, refused or withdrawn: the ringback stops either way.
        g.ringback = None;
        if g.gen_id != id || !g.placing {
            // Left or replaced meanwhile: whatever connected goes away.
            drop(g);
            if let Ok(call) = result {
                let _ = call.hang_up().await;
            }
            return;
        }
        g.placing = false;
        g.cancel = None;
        match result {
            Err(e) => {
                let text = format!("{e:#}");
                g.view = Meeting::default();
                g.emitted = None;
        emit(ev, Event::Meeting(None));
                if !text.contains("Call cancelled") {
                    say(ev, format!("Anruf nicht möglich: {}", map::short_error(&e)));
                }
            }
            Ok(mut call) => {
                let lobby = call.in_lobby();
                g.view.phase = if lobby { CallPhase::Lobby } else { CallPhase::Connected };
                g.view.started_ms = now_ms();
                g.view.muted = false;
                g.view.can_video = call.can_send_video();
                g.view.can_share = call.can_share();
                if let Some(info) = call.meeting_info().filter(|i| !i.title.is_empty()) {
                    g.view.title = info.title;
                }
                tracing::info!(lobby, audio = call.has_audio(), video = g.view.can_video, share = g.view.can_share, "call connected");
                g.peer = peer;
                g.roster = call.joined_roster();
                if video && call.can_send_video() {
                    match call.set_camera(true, devices::camera_device()) {
                        Ok(()) => g.view.camera_on = true,
                        Err(e) => tracing::info!("camera: {e:#}"),
                    }
                }
                // Everyone already there (roster updates only carry changes).
                if let Ok(request) = call.participants_request() {
                    let (this, ev2) = (self.clone(), ev.clone());
                    tokio::spawn(async move {
                        match request.await {
                            Ok(list) => this.merge_roster(id, list, &ev2).await,
                            Err(e) => tracing::info!("participants: {e:#}"),
                        }
                    });
                }
                g.leg = Some(Leg::Out(call));
                self.start_tick(&mut g, ev);
                self.refresh(&mut g, ev);
            }
        }
    }

    /// The full participant list: those not yet known are added.
    async fn merge_roster(&self, id: u64, list: Vec<roster::Participant>, ev: &Ev) {
        let mut g = self.inner.lock().await;
        if g.gen_id != id || g.leg.is_none() {
            return;
        }
        let known: Vec<String> = g.roster.iter().map(|p| p.id.clone()).collect();
        let new: Vec<_> = list.into_iter().filter(|p| !known.contains(&p.id)).collect();
        if !new.is_empty() {
            roster::apply(&mut g.roster, new);
            self.refresh(&mut g, ev);
        }
    }

    // ------------------------------------------------------------ incoming

    async fn on_invitation(self: &Arc<Self>, call: IncomingCall, ev: &Ev) {
        let mut g = self.inner.lock().await;
        // Call waiting is not ported: a second call while busy is ignored
        // (the other device or the missed-call activity item shows it).
        if g.placing || g.leg.is_some() {
            tracing::info!("incoming call while busy: not shown");
            return;
        }
        if g.ringing.as_ref().is_some_and(|r| r.call_id() == call.call_id()) {
            return; // the same invitation delivered again
        }
        let model = incoming_model(&call, |c| self.title_of(c));
        tracing::info!(video = model.video, group = model.group.is_some(), "incoming call");
        g.ringing = Some(call);
        g.gen_id = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        let ring_id = g.gen_id;
        g.view = ringing_view(g.gen_id, model);
        self.show(&mut g, ev);
        // The ringtone plays on the call speaker (and the secondary ringer
        // when one is chosen); opening the device may block.
        match tokio::task::spawn_blocking(Ringtone::start).await {
            Ok(r) => g.ringtone = r,
            Err(e) => tracing::warn!("ringtone: {e}"),
        }
        // Forked (Teams web) invitations only say they carry video once
        // attached: ask while ringing, as the Qt app does.
        if !g.ringing.as_ref().is_some_and(|r| r.has_video()) {
            let (this, ev2) = (self.clone(), ev.clone());
            let call_id = g.ringing.as_ref().and_then(|r| r.call_id());
            drop(g);
            tokio::spawn(async move { this.probe_video(call_id, ev2).await });
        } else {
            drop(g);
        }
        let (this, ev2) = (self.clone(), ev.clone());
        tokio::spawn(async move {
            tokio::time::sleep(RING_TIMEOUT).await;
            this.ring_over(ring_id, &ev2, true).await;
        });
    }

    async fn probe_video(self: &Arc<Self>, call_id: Option<String>, ev: Ev) {
        let Ok(auth) = CallAuth::load().await else { return };
        let request = {
            let g = self.inner.lock().await;
            let Some(call) = g.ringing.as_ref().filter(|c| c.call_id() == call_id) else { return };
            auth.probe_video_request(call)
        };
        let Some(request) = request else { return };
        let answer = request.await;
        let mut g = self.inner.lock().await;
        let Some(call) = g.ringing.as_mut().filter(|c| c.call_id() == call_id) else { return };
        call.probed(answer);
        if call.has_video() {
            let model = incoming_model(call, |c| self.title_of(c));
            g.view = ringing_view(g.gen_id, model);
            self.show(&mut g, &ev);
        }
    }

    /// The ringing stops: nobody answered (`missed`) or the caller hung up.
    async fn ring_over(&self, ring_id: u64, ev: &Ev, timeout: bool) {
        let mut g = self.inner.lock().await;
        if g.gen_id != ring_id {
            return;
        }
        let Some(call) = g.ringing.take() else { return };
        g.ringtone = None;
        self.clear(&mut g, ev);
        let name = call.caller_name();
        tracing::info!(timeout, "call missed");
        emit(
            ev,
            Event::Notify { title: "Verpasster Anruf".into(), body: name, target: Some(PaneItem::Activity) },
        );
    }

    async fn answer(self: &Arc<Self>, video: bool, ev: &Ev) {
        let (call, id) = {
            let mut g = self.inner.lock().await;
            let Some(call) = g.ringing.take() else { return };
            g.ringtone = None;
            g.placing = true;
            g.gen_id = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
            (call, g.gen_id)
        };
        let name = call.caller_name();
        // A group chat's call: join its conversation (as the Qt app does,
        // backend_qobject.rs:1085) rather than answering the invitation.
        if let Some(thread) = call.group_thread().map(str::to_string) {
            let title = self.title_of(&thread).unwrap_or(name);
            {
                let mut g = self.inner.lock().await;
                g.placing = false; // begin() takes it again
            }
            let Some((id, cancel)) = self.begin(ev, title, Some(thread.clone()), CallPhase::Connecting, true).await else { return };
            let result = outgoing::start_group_call(&thread, teams_cli::calling::signaling::GroupCallKind::Join, cancel).await;
            self.placed(id, result, None, video, ev).await;
            return;
        }
        let peer = (call.caller_id().unwrap_or_default(), name.clone());
        let initial = call.initial_roster_event();
        {
            let mut g = self.inner.lock().await;
            g.roster.clear();
            g.keys.clear();
            g.share_key = None;
            g.peer = Some(peer.clone());
            g.view = Meeting {
                id: format!("call-{id}"),
                title: name.clone(),
                phase: CallPhase::Connecting,
                is_call: !call.is_conference(),
                ..Default::default()
            };
            self.show(&mut g, ev);
        }
        let answered = async {
            let auth = CallAuth::load().await?;
            auth.answer(call, video, true).await
        }
        .await;
        let mut g = self.inner.lock().await;
        if g.gen_id != id {
            return;
        }
        g.placing = false;
        match answered {
            Err(e) => {
                g.view = Meeting::default();
                g.emitted = None;
        emit(ev, Event::Meeting(None));
                say(ev, format!("Anruf konnte nicht angenommen werden: {}", map::short_error(&e)));
            }
            Ok(mut active) => {
                g.view.phase = CallPhase::Connected;
                g.view.started_ms = now_ms();
                g.view.can_video = active.can_send_video();
                g.view.can_share = active.can_share();
                if video && active.can_send_video() {
                    match active.set_camera(true, devices::camera_device()) {
                        Ok(()) => g.view.camera_on = true,
                        Err(e) => tracing::info!("camera: {e:#}"),
                    }
                }
                // Invited into a meeting: tell it what our lines do.
                if let Some((link, body)) = active.media_descriptions_request() {
                    tokio::spawn(async move {
                        let r = async { incoming::post_media_descriptions(&CallAuth::load().await?, &link, &body).await }.await;
                        if let Err(e) = r {
                            tracing::warn!("media descriptions: {e:#}");
                        }
                    });
                }
                g.leg = Some(Leg::In(active));
                self.start_tick(&mut g, ev);
                if let Some(initial) = initial {
                    self.apply_event(&mut g, &initial.to_string(), ev).await;
                }
                self.refresh(&mut g, ev);
            }
        }
    }

    async fn decline(&self, ev: &Ev) {
        let mut g = self.inner.lock().await;
        let Some(call) = g.ringing.take() else { return };
        g.ringtone = None;
        self.clear(&mut g, ev);
        drop(g);
        let r = async { CallAuth::load().await?.decline(&call).await }.await;
        if let Err(e) = r {
            tracing::warn!("decline: {e:#}");
        }
    }

    // ------------------------------------------------------------ controls

    async fn leave(&self, ev: &Ev) {
        let mut g = self.inner.lock().await;
        g.ringback = None;
        if g.placing {
            // Placing, joining or answering: withdraw it.
            if let Some(c) = g.cancel.take() {
                let _ = c.send(());
            }
            g.placing = false;
            g.gen_id = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
            g.view = Meeting::default();
            g.emitted = None;
        emit(ev, Event::Meeting(None));
            return;
        }
        let Some(leg) = self.end_locked(&mut g, ev) else { return };
        drop(g);
        if let Err(e) = leg.hang_up().await {
            tracing::warn!("hang up: {e:#}");
        }
    }

    /// Removes the call and tells the UI; the caller hangs up (or drops).
    fn end_locked(&self, g: &mut Inner, ev: &Ev) -> Option<Leg> {
        let leg = g.leg.take()?;
        if let Some(t) = g.tick.take() {
            t.abort();
        }
        g.gen_id = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        g.roster.clear();
        g.peer = None;
        g.share_pending = None;
        g.view = Meeting::default();
        frames::clear(KEY_SELF);
        frames::clear(KEY_SHARE);
        frames::clear(KEY_REMOTE);
        g.emitted = None;
        emit(ev, Event::Meeting(None));
        Some(leg)
    }

    async fn set_muted(&self, muted: bool, ev: &Ev) {
        let mut g = self.inner.lock().await;
        // A meeting that muted us is asked first; the roster says when it
        // lets us (apply_event).
        let server_muted = matches!(g.leg.as_ref(), Some(Leg::Out(c)) if c.is_server_muted());
        if !muted && server_muted {
            g.unmute_pending = true;
        }
        let ask = !muted && server_muted;
        let publish = match g.leg.as_ref() {
            None => return,
            Some(Leg::In(c)) => {
                c.set_muted(muted);
                None
            }
            Some(Leg::Out(c)) => {
                if !ask {
                    c.set_muted(muted);
                }
                Some(c.publish_mute_request(muted))
            }
        };
        g.view.muted = if ask { false } else { muted };
        self.refresh(&mut g, ev);
        drop(g);
        if let Some(p) = publish
            && let Err(e) = p.await
        {
            tracing::warn!("mute state: {e:#}");
        }
    }

    async fn raise_hand(&self, up: bool, ev: &Ev) {
        let mut g = self.inner.lock().await;
        let r = match g.leg.as_mut() {
            Some(Leg::Out(c)) => c.raise_hand(up).await,
            Some(Leg::In(_)) => Err(anyhow!("Handheben gibt es nur in Meetings")),
            None => return,
        };
        match r {
            Ok(()) => {
                g.view.hand_raised = up;
                self.refresh(&mut g, ev);
            }
            Err(e) => say(ev, format!("Hand heben fehlgeschlagen: {}", map::short_error(&e))),
        }
    }

    async fn set_camera(&self, on: bool, ev: &Ev) {
        let mut g = self.inner.lock().await;
        let id = g.gen_id;
        let device = devices::camera_device();
        let Some(leg) = g.leg.as_mut() else { return };
        let r: Result<bool> = async {
            if leg.describes_media() {
                // A meeting: start or stop, then tell it.
                leg.set_camera(on, device)?;
                let sharing = leg.is_sharing();
                if let Err(e) = leg.describe_media(on, sharing).await {
                    if on {
                        let _ = leg.set_camera(false, None);
                    }
                    return Err(e);
                }
                Ok(on)
            } else if leg.can_reoffer() {
                // A 1:1 call: the camera line is renegotiated; sending
                // starts when the answer arrives (reoffer_reply).
                if !on {
                    leg.set_camera(false, None)?;
                }
                leg.offer_media(Reoffer::Camera(on)).await?;
                Ok(false)
            } else {
                leg.set_camera(on, device)?;
                Ok(on)
            }
        }
        .await;
        if g.gen_id != id {
            return;
        }
        match r {
            Ok(shown) => {
                g.view.camera_on = shown;
                self.refresh(&mut g, ev);
            }
            Err(e) => {
                g.view.camera_on = false;
                self.refresh(&mut g, ev);
                say(ev, format!("Kamera fehlgeschlagen: {}", map::short_error(&e)));
            }
        }
    }

    async fn set_sharing(self: &Arc<Self>, on: bool, ev: &Ev) {
        if on {
            {
                let g = self.inner.lock().await;
                match g.leg.as_ref() {
                    None => return,
                    Some(l) if !l.can_share() => return say(ev, "In diesem Anruf kann kein Bildschirm geteilt werden"),
                    Some(l) if l.is_sharing() => return,
                    _ => {}
                }
            }
            // The desktop portal's picker: awaited without the lock (the
            // person may take a while), and a cancelled pick is no error.
            let picked = ScreenCapture::start_kind(Source::Any).await;
            let mut g = self.inner.lock().await;
            let id = g.gen_id;
            let capture = match picked {
                Ok(c) => c,
                Err(e) => {
                    g.view.sharing = false;
                    self.refresh(&mut g, ev);
                    return say(ev, format!("Bildschirm teilen nicht möglich: {}", map::short_error(&e)));
                }
            };
            let camera = g.view.camera_on;
            let meeting = match g.leg.as_ref() {
                Some(l) => l.describes_media(),
                None => return,
            };
            let r: Result<bool> = if meeting {
                // A meeting: sending starts at once, then it is told.
                let Some(leg) = g.leg.as_mut() else { return };
                async {
                    leg.start_share(capture)?;
                    if let Err(e) = leg.describe_media(camera, true).await {
                        leg.stop_share();
                        return Err(e);
                    }
                    Ok(true)
                }
                .await
            } else {
                // A 1:1 call: offered; the share starts when the answer arrives.
                g.share_pending = Some(capture);
                let Some(leg) = g.leg.as_mut() else { return };
                leg.offer_media(Reoffer::Share(true)).await.map(|()| false)
            };
            if g.gen_id != id {
                return;
            }
            match r {
                Ok(shown) => g.view.sharing = shown,
                Err(e) => {
                    g.share_pending = None;
                    g.view.sharing = false;
                    say(ev, format!("Bildschirm teilen fehlgeschlagen: {}", map::short_error(&e)));
                }
            }
            self.refresh(&mut g, ev);
        } else {
            let mut g = self.inner.lock().await;
            self.stop_share_locked(&mut g, ev).await;
        }
    }

    async fn stop_share_locked(&self, g: &mut Inner, ev: &Ev) {
        let camera = g.view.camera_on;
        let Some(leg) = g.leg.as_mut() else { return };
        let r: Result<()> = async {
            if leg.describes_media() {
                leg.stop_share();
                leg.describe_media(camera, false).await
            } else {
                leg.offer_media(Reoffer::Share(false)).await
            }
        }
        .await;
        g.view.sharing = false;
        if let Err(e) = r {
            say(ev, format!("Teilen beenden fehlgeschlagen: {}", map::short_error(&e)));
        }
        self.refresh(g, ev);
    }

    // -------------------------------------------------------------- events

    async fn on_event(self: &Arc<Self>, ev: &Ev, json: &str) {
        // An invitation (when we are free).
        if let Some(call) = IncomingCall::parse(json) {
            return self.on_invitation(call, ev).await;
        }
        let mut g = self.inner.lock().await;
        if g.leg.is_none() {
            // Not in a call: the caller hanging up while it rings.
            if g.ringing.is_some() && incoming::is_call_end_event(json) {
                let id = g.gen_id;
                drop(g);
                self.ring_over(id, ev, false).await;
            }
            return;
        }
        self.apply_event(&mut g, json, ev).await;
    }

    /// What a call event means for the call we are in.
    async fn apply_event(&self, g: &mut Inner, json: &str, ev: &Ev) {
        // Events carry the callback tag of the call they belong to.
        let tag = serde_json::from_str::<serde_json::Value>(json).ok().and_then(|v| v["callTag"].as_str().map(str::to_string));
        if let (Some(t), Some(Leg::Out(c))) = (tag.as_deref(), g.leg.as_ref())
            && c.call_tag() != t
        {
            return;
        }
        if incoming::is_call_end_event(json) {
            // A placed call's own end carries its tag; an untagged end is
            // some other call's (an unanswered invitation timing out).
            if matches!(g.leg, Some(Leg::Out(_))) && tag.is_none() {
                return;
            }
            let reason = incoming::end_reason(json);
            if let Some(leg) = self.end_locked(g, ev) {
                tracing::info!(?reason, "the call ended");
                drop(leg); // dropping stops the media; the other side ended it
            }
            use incoming::EndReason::*;
            let text = match reason {
                Some(DeniedInLobby) => Some("Der Zutritt zum Meeting wurde abgelehnt"),
                Some(TimedOutInLobby) => Some("Niemand hat dich rechtzeitig aus der Lobby eingelassen"),
                Some(Removed) => Some("Du wurdest aus dem Anruf entfernt"),
                Some(Transferred) => Some("Der Anruf wurde auf ein anderes Gerät übertragen"),
                None => None,
            };
            if let Some(t) = text {
                say(ev, t);
            }
            return;
        }
        // A reply to a camera or screen re-offer of ours.
        if let Some(reply) = incoming::reoffer_reply(json)
            && g.leg.as_ref().is_some_and(|l| l.reoffer_pending())
        {
            return self.reoffer_reply(g, reply, ev).await;
        }
        // The other side renegotiates (hold, resume, its camera): answer
        // it, or Teams drops the call.
        if incoming::is_renegotiation_event(json) {
            if let Ok(event) = serde_json::from_str::<serde_json::Value>(json)
                && let Some(leg) = g.leg.as_mut()
            {
                match leg.answer_renegotiation(&event).await {
                    Ok(held) => tracing::info!(held, "re-offer answered"),
                    Err(e) => tracing::warn!("re-offer not answered: {e:#}"),
                }
                let moved = event.pointer("/body/mediaNegotiation/mediaContent/newOffer").and_then(|v| v.as_bool()) == Some(true);
                if moved {
                    self.refresh(g, ev); // a new session: ask for the videos again
                }
            }
            return;
        }
        if let Some(delta) = roster::roster_delta(json) {
            let me = g.me.clone();
            // Our own hand and mute as the meeting sees them.
            if let Some(p) = delta.iter().find(|p| p.id == me) {
                g.view.hand_raised = p.hand.is_some();
                if g.unmute_pending && !p.server_muted {
                    g.unmute_pending = false;
                    if let Some(Leg::Out(c)) = g.leg.as_ref() {
                        c.set_muted(false);
                    }
                    g.view.muted = false;
                }
                if let Some(Leg::Out(c)) = g.leg.as_ref() {
                    c.set_server_muted(p.server_muted);
                }
            }
            roster::apply(&mut g.roster, delta);
            return self.refresh(g, ev);
        }
        // Who speaks now: the people whose audio sources are in the mix.
        if let Some(ids) = source_ids(json, "ost/activeSpeakers/") {
            if g.speaking != ids {
                g.speaking = ids;
                self.refresh(g, ev);
            }
            return;
        }
        if let Some(ids) = source_ids(json, "ost/dominantSpeakers/") {
            let first = ids.first().copied();
            if g.dominant != first {
                g.dominant = first;
                self.refresh(g, ev);
            }
            return;
        }
        // The media processor asks for a stream we send (someone watches).
        let requests = teams_cli::calling::meeting_media::video_control_requests(json);
        if !requests.is_empty() {
            if let Some(leg) = g.leg.as_ref() {
                for (source, params) in &requests {
                    leg.control_video(*source, params);
                }
            }
            return;
        }
        // The call leg moved (a meeting's lobby): describe our media again.
        if let Some(links) = outgoing::leg_retarget(json)
            && let Some(Leg::Out(c)) = g.leg.as_mut()
            && c.retarget(links)
        {
            let (cam, sharing) = (c.camera_on(), c.is_sharing());
            if let Err(e) = c.describe_media(cam, sharing).await {
                tracing::warn!("media descriptions (moved leg): {e:#}");
            }
        }
        // Let in from the lobby.
        if let Some(update) = outgoing::lobby_admission(json)
            && let Some(Leg::Out(c)) = g.leg.as_mut()
            && c.in_lobby()
        {
            c.admit_from_lobby(&update);
            g.view.can_video = c.can_send_video();
            g.view.can_share = c.can_share();
            g.view.phase = CallPhase::Connected;
            g.view.started_ms = now_ms();
            self.refresh(g, ev);
        }
    }

    /// Teams' answer to a re-offer of ours (camera or screen), as
    /// backend.rs:5825 `reoffer_reply`.
    async fn reoffer_reply(&self, g: &mut Inner, reply: Result<incoming::ReofferAnswer>, ev: &Ev) {
        let pending = g.share_pending.take();
        let Some(leg) = g.leg.as_mut() else { return };
        let mut ack = None;
        let outcome = match reply {
            Ok(answer) => {
                ack = answer.ack.clone();
                match leg {
                    Leg::Out(c) => c.take_reoffer_answer(&answer.sdp),
                    Leg::In(c) => c.take_reoffer_answer(&answer.sdp),
                }
            }
            Err(e) => {
                either!(&*leg, c => c.cancel_reoffer());
                Err(e)
            }
        };
        let device = devices::camera_device();
        // (camera, sharing) as they now are, when they change.
        let result: Result<(Option<bool>, Option<bool>)> = match (outcome, pending) {
            (Ok((Reoffer::Share(true), true)), Some(capture)) => leg.start_share(capture).map(|()| (None, Some(true))),
            (Ok((Reoffer::Share(true), _)), _) => Err(anyhow!("Der Anruf hat den Bildschirm nicht angenommen")),
            (Ok((Reoffer::Share(false), _)), _) => Ok((None, Some(false))),
            (Ok((Reoffer::Camera(true), true)), _) => leg.set_camera(true, device).map(|()| (Some(true), None)),
            (Ok((Reoffer::Camera(true), false)), _) => Err(anyhow!("Der Anruf hat die Kamera nicht angenommen")),
            (Ok((Reoffer::Camera(false), _)), _) => Ok((Some(false), None)),
            (Ok((Reoffer::Unmixed(_), _)), _) => Ok((None, None)),
            (Err(e), _) => Err(e),
        };
        match result {
            Ok((camera, sharing)) => {
                if let Some(c) = camera {
                    g.view.camera_on = c;
                }
                if let Some(s) = sharing {
                    g.view.sharing = s;
                }
            }
            Err(e) => {
                g.view.sharing = false;
                say(ev, map::short_error(&e));
            }
        }
        if let (Some(link), Some(leg)) = (ack, g.leg.as_ref())
            && let Err(e) = leg.acknowledge(&link).await
        {
            tracing::warn!("re-offer acknowledgement: {e:#}");
        }
        self.refresh(g, ev);
    }

    // ---------------------------------------------------------------- view

    /// Housekeeping while a call runs: a screen share that ended by itself,
    /// and 1:1 video, which has no roster entry saying a camera started.
    fn start_tick(self: &Arc<Self>, g: &mut Inner, ev: &Ev) {
        if let Some(t) = g.tick.take() {
            t.abort();
        }
        let (this, ev) = (self.clone(), ev.clone());
        let id = g.gen_id;
        let task = tokio::spawn(async move {
            let mut every = tokio::time::interval(TICK);
            loop {
                every.tick().await;
                let mut g = this.inner.lock().await;
                if g.gen_id != id || g.leg.is_none() {
                    return;
                }
                if g.view.sharing && g.leg.as_ref().is_some_and(|l| l.share_ended()) {
                    this.stop_share_locked(&mut g, &ev).await;
                }
                this.refresh(&mut g, &ev);
            }
        });
        g.tick = Some(task.abort_handle());
    }

    /// Recomputes what the UI shows and emits it when it changed. Also
    /// (re)assigns the receive slots of the cameras and the share.
    fn refresh(&self, g: &mut Inner, ev: &Ev) {
        let me = g.me.clone();
        let one_to_one = g.view.is_call && g.peer.is_some() && !g.leg.as_ref().is_some_and(|l| l.describes_media());
        let mut participants = Vec::new();
        let mut share = None;
        if one_to_one {
            // Peer to peer: the other person's camera and screen are the
            // "remote" and "share" frames.
            let (mri, name) = g.peer.clone().unwrap_or_default();
            let remote = frames::latest(KEY_REMOTE).is_some();
            if frames::latest(KEY_SHARE).is_some() {
                share = Some((name.clone(), KEY_SHARE.to_string()));
            }
            let held_peer = g.roster.iter().find(|p| p.id != me && p.id.starts_with("8:"));
            participants.push(Participant {
                id: mri,
                name,
                muted: held_peer.is_some_and(|p| p.muted),
                video_on: remote,
                video_key: remote.then(|| KEY_REMOTE.to_string()),
                speaking: !g.speaking.is_empty(),
                ..Default::default()
            });
        } else {
            let others: Vec<&roster::Participant> = g.roster.iter().filter(|p| p.id != me && p.active).collect();
            let wanted: Vec<(i64, u32)> = others.iter().filter(|p| !p.in_lobby).filter_map(|p| p.video_source.map(|s| (s, VIDEO_WIDTH))).collect();
            let presenter = others.iter().find(|p| p.share_source.is_some());
            let shown = match g.leg.as_ref() {
                Some(l) => {
                    l.show_share(presenter.and_then(|p| p.share_source));
                    l.show_videos(&wanted)
                }
                None => HashMap::new(),
            };
            g.keys = others.iter().filter_map(|p| Some((p.id.clone(), shown.get(&p.video_source?)?.clone()))).collect();
            share = presenter.map(|p| (p.name.clone(), KEY_SHARE.to_string()));
            for p in &g.roster {
                if p.id == me || !p.active {
                    continue;
                }
                let key = g.keys.get(&p.id).cloned();
                participants.push(Participant {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    muted: p.muted,
                    hand_raised: p.hand.is_some(),
                    video_on: key.is_some(),
                    speaking: p.audio_source.is_some_and(|a| g.speaking.contains(&a) || g.dominant == Some(a)),
                    in_lobby: p.in_lobby,
                    video_key: key,
                });
            }
        }
        // Ourselves, last: a tile with our own preview while the camera is on.
        let cam = g.view.camera_on;
        participants.push(Participant {
            id: "me".into(),
            name: "Du".into(),
            muted: g.view.muted,
            hand_raised: g.view.hand_raised,
            video_on: cam,
            video_key: cam.then(|| KEY_SELF.to_string()),
            ..Default::default()
        });
        g.share_key = share.clone();
        g.view.participants = participants;
        g.view.share = share;
        self.show(g, ev);
    }

    /// No call, no ringing: the UI shows nothing.
    fn clear(&self, g: &mut Inner, ev: &Ev) {
        g.view = Meeting::default();
        g.emitted = None;
        emit(ev, Event::Meeting(None));
    }

    /// Emits the meeting when it differs from what was last emitted.
    fn show(&self, g: &mut Inner, ev: &Ev) {
        if g.emitted.as_ref() == Some(&g.view) {
            return;
        }
        g.emitted = Some(g.view.clone());
        emit(ev, Event::Meeting(Some(g.view.clone())));
    }
}

fn ringing_view(id: u64, call: crate::model::IncomingCall) -> Meeting {
    Meeting { id: format!("ring-{id}"), title: call.caller.clone(), phase: CallPhase::Ringing, is_call: true, incoming: Some(call), ..Default::default() }
}

/// `{callAgentPath: path, body: {sourceIds: [..]}}` events.
fn source_ids(json: &str, path: &str) -> Option<Vec<i64>> {
    let v = serde_json::from_str::<serde_json::Value>(json).ok()?;
    (v["callAgentPath"] == path)
        .then(|| v["body"]["sourceIds"].as_array().map(|a| a.iter().filter_map(serde_json::Value::as_i64).collect()).unwrap_or_default())
}

fn incoming_model(call: &IncomingCall, title: impl Fn(&str) -> Option<String>) -> crate::model::IncomingCall {
    let group = call.group_thread().map(str::to_string);
    let caller = match &group {
        Some(g) => match title(g) {
            Some(t) => format!("{} · {t}", call.caller_name()),
            None => call.caller_name(),
        },
        None => call.caller_name(),
    };
    crate::model::IncomingCall {
        id: call.call_id().unwrap_or_default(),
        caller,
        caller_mri: call.caller_id().unwrap_or_default(),
        video: call.has_video(),
        group,
    }
}

/// Audio, camera and background choices for calls.
///
/// The Qt app keeps them in its own settings file (`$XDG_CONFIG_HOME/ost/
/// desktop.json`: `micDevice`, `speakerDevice`, `cameraDevice`,
/// `secondaryRinger`, `videoBackground`, `videoBlur`, …; backend.rs:16246
/// `load_settings`) and hands them to the engine's process-wide setters
/// (backend.rs:16474 `apply_audio_devices`). This module reads the same
/// file (read-only) at start so both clients agree, and re-exports the
/// engine's list and select functions for the coming settings view.
pub mod devices {
    use teams_cli::calling::{audio, camera, ringtone};

    fn file() -> Option<serde_json::Map<String, serde_json::Value>> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
        let text = std::fs::read_to_string(base.join("ost").join("desktop.json")).ok()?;
        serde_json::from_str(&text).ok()
    }

    fn text(m: &serde_json::Map<String, serde_json::Value>, k: &str) -> Option<String> {
        m.get(k).and_then(|v| v.as_str()).filter(|v| !v.is_empty() && *v != "default" && *v != "none").map(str::to_string)
    }

    /// Hands the saved microphone, speaker and secondary ringer to the
    /// engine (`OST_MIC_DEVICE` / `OST_SPEAKER_DEVICE` override).
    pub fn apply_saved() {
        let m = file().unwrap_or_default();
        let mic = std::env::var("OST_MIC_DEVICE").ok().filter(|d| !d.is_empty()).or_else(|| text(&m, "micDevice"));
        let speaker = std::env::var("OST_SPEAKER_DEVICE").ok().filter(|d| !d.is_empty()).or_else(|| text(&m, "speakerDevice"));
        audio::set_preferred_devices(mic, speaker);
        ringtone::set_secondary(text(&m, "secondaryRinger"));
        crate::engine::effects::apply(&m);
    }

    /// The camera for the next call: `OST_CAMERA_DEVICE`, else the saved
    /// `cameraDevice`, else None (the engine takes the first camera).
    pub fn camera_device() -> Option<String> {
        std::env::var("OST_CAMERA_DEVICE")
            .ok()
            .filter(|d| camera::is_camera_id(d))
            .or_else(|| file().and_then(|m| text(&m, "cameraDevice")).filter(|d| camera::is_camera_id(d)))
    }
}

#[cfg(test)]
mod tests {
    use super::{CallPhase, CallSession, Event, Meeting, Titles, ringing_view, source_ids};
    use crate::engine::Cmd;
    use futures::StreamExt;
    use futures::channel::mpsc::unbounded;
    use std::sync::Arc;

    #[test]
    fn speaker_events_name_their_sources() {
        let json = r#"{"callAgentPath":"ost/activeSpeakers/","body":{"sourceIds":[7,9]}}"#;
        assert_eq!(source_ids(json, "ost/activeSpeakers/"), Some(vec![7, 9]));
        assert_eq!(source_ids(json, "ost/dominantSpeakers/"), None);
        assert_eq!(source_ids("not json", "ost/activeSpeakers/"), None);
    }

    #[test]
    fn a_ringing_call_is_a_meeting_in_the_ringing_phase() {
        let call = crate::model::IncomingCall { id: "c".into(), caller: "Mara".into(), video: true, ..Default::default() };
        let m = ringing_view(3, call);
        assert_eq!(m.phase, CallPhase::Ringing);
        assert_eq!(m.title, "Mara");
        assert!(m.incoming.is_some_and(|c| c.video));
    }

    #[tokio::test]
    async fn a_second_call_is_refused_and_leaving_withdraws_the_first() {
        let (tx, mut rx) = unbounded();
        let session = Arc::new(CallSession::default());
        let names: Titles = Arc::new(|c| (c == "19:a").then(|| "Anna".to_string()));
        *session.titles.lock().unwrap() = Some(names);
        // The first call shows its window at once (placing)...
        let (id, _cancel) = session.begin(&tx, "Anna".into(), Some("19:a".into()), CallPhase::Calling, true).await.expect("free");
        match rx.next().await {
            Some(Event::Meeting(Some(m))) => {
                assert_eq!((m.title.as_str(), m.phase, m.is_call), ("Anna", CallPhase::Calling, true));
                assert_eq!(m.id, format!("call-{id}"));
            }
            other => panic!("unexpected {other:?}"),
        }
        // ...a second one is refused with a message...
        assert!(session.begin(&tx, "Ben".into(), None, CallPhase::Calling, true).await.is_none());
        match rx.next().await {
            Some(Event::Error(m)) => assert_eq!(m, "Du bist bereits in einem Anruf"),
            other => panic!("unexpected {other:?}"),
        }
        // ...and leave withdraws the first, closing its window.
        assert!(session.handle(Cmd::LeaveMeeting, &tx).await);
        match rx.next().await {
            Some(Event::Meeting(None)) => {}
            other => panic!("unexpected {other:?}"),
        }
        // Unrelated commands are not ours.
        assert!(!session.handle(Cmd::LoadChats, &tx).await);
    }

    #[tokio::test]
    async fn a_one_to_one_call_shows_the_peer_and_us() {
        let (tx, mut rx) = unbounded();
        let session = Arc::new(CallSession::default());
        let mut g = session.inner.lock().await;
        g.view = Meeting { id: "call-1".into(), title: "Anna".into(), is_call: true, camera_on: true, ..Default::default() };
        g.peer = Some(("8:orgid:anna".into(), "Anna".into()));
        session.refresh(&mut g, &tx);
        match rx.next().await {
            Some(Event::Meeting(Some(m))) => {
                let names: Vec<_> = m.participants.iter().map(|p| p.name.as_str()).collect();
                assert_eq!(names, ["Anna", "Du"]);
                // Our own preview is the "self" frame while the camera is on.
                assert_eq!(m.participants[1].video_key.as_deref(), Some("self"));
            }
            other => panic!("unexpected {other:?}"),
        }
        // Nothing changed: nothing is sent again.
        session.refresh(&mut g, &tx);
        assert!(rx.try_next().is_err());
    }
}
