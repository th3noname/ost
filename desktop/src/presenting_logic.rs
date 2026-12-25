// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Presenting's decisions (presenting.rs), apart from the CallBackend
//! QObject's invokables, the remote control portal and the Qt-thread glue
//! that run them, so they're measured and unit-tested: what the call
//! window shows, who give / take control names, what a control action or
//! a control plane event does to the control state, which input reaches
//! our screen, and how control commands wait for their call.

use super::*;

/// The injector's input channel, numbered so a session that failed to
/// start clears only its own slot.
pub(super) type InjectorSlot = Option<(u64, tokio::sync::mpsc::UnboundedSender<Vec<u8>>)>;

/// The remote control portal's session while someone controls our screen:
/// the controller's events, in order.
pub(super) fn injector() -> &'static std::sync::Mutex<InjectorSlot> {
    static I: std::sync::Mutex<InjectorSlot> = std::sync::Mutex::new(None);
    &I
}

/// Someone controls our screen now (the control plane's "changed" with
/// them in control): only then is input played. Cleared at once on take
/// back, when they release it and when sharing stops.
pub(super) static CONTROL_GRANTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Note whether control of our screen is granted; when it isn't, the
/// injector stops, letting go of any key or button the controller held.
pub(crate) fn set_control_granted(granted: bool) {
    CONTROL_GRANTED.store(granted, std::sync::atomic::Ordering::SeqCst);
    if !granted {
        stop_injector();
    }
}

/// End the injector's session: its channel closes, and the session lets
/// go of anything held before it ends (`Injector::stop`).
pub(crate) fn stop_injector() {
    *injector().lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The controller's event for the injector: played only while control of
/// our screen is granted (dropped before the injector is ready, and after
/// take back or release).
pub(crate) fn control_input(bytes: Vec<u8>) {
    if !CONTROL_GRANTED.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    if let Some((_, tx)) = injector()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
    {
        let _ = tx.send(bytes);
    }
}

/// The keys we hold down on the presenter's screen (virtual-key codes),
/// let go of when the picture loses the focus.
pub(super) fn held_keys<T>(f: impl FnOnce(&mut Vec<u8>) -> T) -> T {
    static HELD: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new());
    f(&mut HELD.lock().unwrap_or_else(|e| e.into_inner()))
}

/// A key went down or up on the presenter's screen: what we hold.
pub(super) fn note_key(held: &mut Vec<u8>, code: u8, up: bool) {
    if up {
        held.retain(|k| *k != code);
    } else if !held.contains(&code) {
        held.push(code);
    }
}

/// What to let go of on blur: Teams' four (Ctrl, Shift, Alt, Win), then
/// anything else still held.
pub(super) fn release_on_blur(held: &[u8]) -> Vec<u8> {
    const TEAMS_SYNC: [u8; 4] = [0x11, 0x10, 0x12, 0x5b];
    let mut out = TEAMS_SYNC.to_vec();
    out.extend(held.iter().copied().filter(|k| !TEAMS_SYNC.contains(k)));
    out
}

/// The viewer's mouse over the shared screen, as the control plane sends
/// it: `kind` 0 move, 1 wheel, 2 button; `x`, `y` from 0 to 1 over the
/// picture (clamped), the wheel to one notch.
pub(super) fn mouse_input(
    kind: i32,
    button: i32,
    down: bool,
    x: f64,
    y: f64,
    wheel: i32,
) -> Vec<u8> {
    teams_cli::calling::screen_control::MouseEvent {
        kind: kind as u8,
        button: button as u8,
        down,
        x: (x.clamp(0.0, 1.0) * 65535.0).round() as u16,
        y: (y.clamp(0.0, 1.0) * 65535.0).round() as u16,
        wheel: wheel.clamp(-120, 120) as i8,
    }
    .encode()
}

static SHARE_SCREEN: std::sync::Mutex<ShareScreen> = std::sync::Mutex::new(ShareScreen {
    width: 0.0,
    full_height: 0.0,
    work_height: 0.0,
    dpr: 1.0,
});

/// Note the call window's screen (logical size, work-area height, DPR;
/// a DPR the window couldn't tell is 1).
pub(super) fn store_share_screen(width: f64, height: f64, work_height: f64, dpr: f64) {
    *SHARE_SCREEN.lock().unwrap_or_else(|e| e.into_inner()) = ShareScreen {
        width,
        full_height: height,
        work_height,
        dpr: if dpr > 0.0 { dpr } else { 1.0 },
    };
}

pub(crate) fn share_screen() -> ShareScreen {
    *SHARE_SCREEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// What a share tells the meeting about itself (Teams' screen sharer
/// attributes): a screen (1) with its logical size, its work area's
/// height and its full height (viewers size Annotate to it), or a window
/// (2) with none.
pub(super) fn sharer_attributes(
    whole_screen: bool,
    s: ShareScreen,
) -> (u8, Option<(u32, u32, u32)>) {
    let size = (whole_screen && s.width > 0.0).then_some((
        s.width.round() as u32,
        s.work_height.round() as u32,
        s.full_height.round() as u32,
    ));
    (if whole_screen { 1 } else { 2 }, size)
}

/// How long a control command waits for its call to be in place.
pub(super) const COMMAND_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// Until when a command made at `queued` may wait for its call. The
/// join's first commands (a share already on: watch it) come before the
/// call is in its slot, so they wait up to [`COMMAND_WAIT`] from when they
/// were made, not from when the queue reaches them: commands queued while
/// there is no call all expire together instead of 10 s each (review
/// M-5). Our own mouse and keyboard events never wait: with no call they
/// are dropped at once rather than reach a later call.
fn command_deadline(c: &ControlCommand, queued: tokio::time::Instant) -> tokio::time::Instant {
    match c {
        ControlCommand::Input(_) => queued,
        _ => queued + COMMAND_WAIT,
    }
}

/// Deliver queued commands in order through `send`, which gives a command
/// back while there is no call; a command waits for its call until its
/// deadline and is then dropped. Returns when the queue closes.
pub(super) async fn run_commands<F, Fut>(
    mut rx: tokio::sync::mpsc::UnboundedReceiver<(tokio::time::Instant, ControlCommand)>,
    mut send: F,
) where
    F: FnMut(ControlCommand) -> Fut,
    Fut: std::future::Future<Output = Result<(), ControlCommand>>,
{
    while let Some((queued, c)) = rx.recv().await {
        let deadline = command_deadline(&c, queued);
        let mut c = c;
        loop {
            match send(c).await {
                Ok(()) => break,
                Err(back) if tokio::time::Instant::now() < deadline => {
                    c = back;
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                }
                Err(_) => {
                    // (Not the command: input may be typed secrets.)
                    tracing::debug!("screen control: no call for a command");
                    break;
                }
            }
        }
    }
}

/// What the call window shows of presenting (`call_presenting_json`).
pub(super) fn presenting_json(p: &Presenting) -> String {
    let mode = match p.mode {
        Mode::ContentOnly => "ContentOnly",
        Mode::Weatherperson => "Weatherperson",
        Mode::SideBySide => "SideBySide",
        Mode::NewsAnchor => "NewsAnchor",
    };
    serde_json::json!({
        "mode": mode,
        "background": p.background,
        "optimize": p.optimize,
        "control": p.control,
        // What the share started as: "screen", "window", "any" (the
        // picker's choice), or "" (Content from camera, or none), whichever
        // way it was started (the share tray, Cast, a chat, Present an app).
        "source": p.kind.map(super::super::share_source_name).unwrap_or(""),
    })
    .to_string()
}

/// The mode a share starts with: the one chosen, while the camera is on
/// (the presenter modes are the camera's); otherwise Content only.
pub(super) fn sharing_mode(chosen: Mode, camera_on: bool) -> Mode {
    if camera_on { chosen } else { Mode::ContentOnly }
}

/// Sharing stopped: back to Content only, not optimized, and nobody
/// controls our screen or may (what was controllable, and a request,
/// go). Whether a presenter mode was published (to take back).
pub(super) fn stop_sharing(p: &mut Presenting) -> bool {
    let published = p.published != Mode::ContentOnly;
    p.published = Mode::ContentOnly;
    p.mode = Mode::ContentOnly;
    p.optimize = false;
    let c = &mut p.control;
    c.controllable.clear();
    c.request.clear();
    if c.state == "controlled" {
        c.state = "none".into();
        c.controller.clear();
    }
    published
}

/// Whose data sources (in a meeting, from the roster; in a 1:1 call, the
/// other side's own, `peer`: their data source and MRI, as a 1:1 call's
/// roster names no data sources) give / take control talks to.
pub(super) struct Sources<'a> {
    pub(super) roster: &'a [teams_cli::calling::roster::Participant],
    pub(super) peer: Option<(u32, String)>,
}

impl Sources<'_> {
    /// The MRIs whose data sources are in `sources`.
    pub(super) fn mris(&self, sources: &[u32]) -> Vec<String> {
        let mut out: Vec<String> = self
            .roster
            .iter()
            .filter(|p| {
                p.data_sources
                    .iter()
                    .chain(p.share_data_source.iter())
                    .any(|d| sources.contains(&(*d as u32)))
            })
            .map(|p| p.id.clone())
            .collect();
        if let Some((source, mri)) = &self.peer
            && sources.contains(source)
            && !out.contains(mri)
        {
            out.push(mri.clone());
        }
        out
    }

    /// A participant's data source.
    pub(super) fn source_of(&self, mri: &str) -> Option<u32> {
        self.roster
            .iter()
            .find(|p| p.id.eq_ignore_ascii_case(mri))
            .and_then(|p| {
                p.share_data_source
                    .or_else(|| p.data_sources.first().copied())
            })
            .map(|s| s as u32)
            .or_else(|| {
                self.peer
                    .as_ref()
                    .filter(|(_, m)| m.eq_ignore_ascii_case(mri))
                    .map(|(s, _)| *s)
            })
    }

    /// Whom a source is (none: nobody).
    fn who(&self, s: Option<u32>) -> String {
        s.map(|s| self.mris(&[s]).into_iter().next().unwrap_or_default())
            .unwrap_or_default()
    }
}

/// A 1:1 call's other side as give / take control names them: their data
/// source (from the call's data line) and MRI (the call's peer id, an
/// MRI or a bare object id).
pub(super) fn control_peer(
    meeting: bool,
    source: Option<u32>,
    peer_id: &str,
) -> Option<(u32, String)> {
    let source = source.filter(|_| !meeting)?;
    let id = peer_id.trim();
    if id.is_empty() {
        return None;
    }
    let mri = if id.contains(':') {
        id.to_ascii_lowercase()
    } else {
        format!("8:orgid:{}", id.to_ascii_lowercase())
    };
    Some((source, mri))
}

/// Whom give / take control can name: the call's roster, or a 1:1 call's
/// other side on Teams' mixer (the window keeps no roster for a 1:1 call).
pub(super) fn control_roster(
    roster: &[teams_cli::calling::roster::Participant],
    peer_roster: &[teams_cli::calling::roster::Participant],
    meeting: bool,
) -> Vec<teams_cli::calling::roster::Participant> {
    if roster.is_empty() && !meeting {
        peer_roster.to_vec()
    } else {
        roster.to_vec()
    }
}

/// A control alert's name for `mri`: from the roster, or a 1:1 call's
/// other side (`call_peer`, the window's name for them).
pub(super) fn notice_name(
    roster: &[teams_cli::calling::roster::Participant],
    peer: Option<&(u32, String)>,
    mri: &str,
    call_peer: &str,
) -> String {
    roster
        .iter()
        .find(|p| p.id == mri)
        .map(|p| p.name.clone())
        .or_else(|| {
            peer.filter(|(_, m)| *m == mri)
                .map(|_| call_peer.to_string())
        })
        .unwrap_or_default()
}

/// What a give / take control action from the call window comes to.
#[derive(Debug, PartialEq)]
pub(super) enum ControlStep {
    /// Tell the control plane. `inject`: our screen's injector starts
    /// (Allow, Give control); `ungrant`: no more of their input, and
    /// nothing left held (Stop control, Take back).
    Send {
        command: ControlCommand,
        inject: bool,
        ungrant: bool,
    },
    /// The request the alert showed is no longer pending: the one that is
    /// shows again instead.
    ShowRequest,
    /// Nothing (no data source for them, or an unknown action).
    Nothing,
}

/// A give / take control action from the call window: "request",
/// "cancel", "release" (viewer); "accept", "deny" (`arg`: the MRI of the
/// requester the alert showed), "give" (`arg`: their MRI), "takeBack"
/// (sharer). Its state changes now.
pub(super) fn control_action(
    c: &mut Control,
    action: &str,
    arg: &str,
    sources: &Sources,
) -> ControlStep {
    let send = |command| ControlStep::Send {
        command,
        inject: false,
        ungrant: false,
    };
    match action {
        "request" => {
            c.state = "requested".into();
            send(ControlCommand::Request)
        }
        "cancel" => {
            c.state = "none".into();
            send(ControlCommand::CancelRequest)
        }
        "release" | "takeBack" => ControlStep::Send {
            command: ControlCommand::Terminate,
            inject: false,
            ungrant: true,
        },
        "accept" => {
            // Only the request the alert showed (`arg`: its MRI): if it
            // was withdrawn and another came in, that one is shown again
            // instead of being granted.
            let Some(from) = c.request_source.filter(|_| c.request == arg) else {
                tracing::info!("allow control: the request shown is no longer pending");
                return ControlStep::ShowRequest;
            };
            c.request.clear();
            c.request_source = None;
            ControlStep::Send {
                command: ControlCommand::Accept(from),
                inject: true,
                ungrant: false,
            }
        }
        "deny" => {
            // As Allow: only the request the alert showed.
            if c.request != arg {
                tracing::info!("deny control: the request shown is no longer pending");
                return ControlStep::ShowRequest;
            }
            c.request.clear();
            c.request_source = None;
            send(ControlCommand::Deny)
        }
        "give" => {
            let Some(to) = sources.source_of(arg) else {
                tracing::warn!("give control: no data source for them");
                return ControlStep::Nothing;
            };
            ControlStep::Send {
                command: ControlCommand::Give(to),
                inject: true,
                ungrant: false,
            }
        }
        other => {
            tracing::warn!(other, "screen control: unknown action");
            ControlStep::Nothing
        }
    }
}

/// What a control plane event comes to, besides the control state.
#[derive(Debug, Default, PartialEq)]
pub(super) struct ControlEffects {
    /// The alert to show: its kind and whom it's about.
    pub(super) notice: Option<(String, String)>,
    /// Our control of their screen changed: what we held there is let go.
    pub(super) release_held: bool,
    /// Someone's control of our screen, granted or not now.
    pub(super) grant: Option<bool>,
    /// Their input needs our screen's injector (a no-op while one runs).
    pub(super) inject: bool,
}

/// A give / take control event from the control plane
/// (`ost/screenControl/`'s body) applied to the control state. None for a
/// 1:1 call's other side named by its data line (noted, nothing shown).
pub(super) fn apply_control_event(
    c: &mut Control,
    body: &serde_json::Value,
    sources: &Sources,
) -> Option<ControlEffects> {
    let src = |v: &serde_json::Value| v.as_u64().map(|s| s as u32);
    let kind = body
        .get("type")
        .and_then(|t| t.as_str())
        .unwrap_or_default();
    let mut fx = ControlEffects::default();
    match kind {
        "peer" => {
            c.peer_source = src(&body["source"]);
            return None;
        }
        "capable" => {
            c.capable = body["capable"].as_bool().unwrap_or(false);
            c.denied_by_sharer = body["deniedBySharer"].as_bool().unwrap_or(false);
        }
        "controllable" => {
            let list: Vec<u32> = body["sources"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(src)
                .collect();
            c.controllable = sources.mris(&list);
        }
        "request" => {
            c.request_source = src(&body["source"]);
            c.request = sources.who(c.request_source);
            fx.notice = Some(("request".into(), c.request.clone()));
        }
        "withdrawn" => {
            let s = src(&body["source"]);
            let w = sources.who(s);
            if c.request_source == s {
                c.request.clear();
                c.request_source = None;
            }
            fx.notice = Some(("withdrawn".into(), w));
        }
        "changed" => {
            let in_control = body["inControl"].as_bool().unwrap_or(false);
            let reason = body["reason"].as_u64().unwrap_or(0) as u8;
            let controller = sources.who(src(&body["controller"]));
            let was = c.state.clone();
            if body["controller"].is_null() {
                // Ours: we control the presenter's screen, or not (their
                // side lets go of what we held).
                fx.release_held = true;
                c.state = if in_control { "controlling" } else { "none" }.into();
                let n = if in_control {
                    "given"
                } else if reason == teams_cli::calling::screen_control::reason::SHARER_TERMINATED {
                    "takenBack"
                } else {
                    "stopped"
                };
                // Our own Stop control already said so.
                if was == "controlling" || in_control {
                    fx.notice = Some((n.into(), String::new()));
                }
            } else {
                // Handing control from one viewer to another ends the
                // first's grant (and its injector session) before the
                // second's: one starts for the new controller.
                fx.grant = Some(in_control);
                fx.inject = in_control;
                c.state = if in_control { "controlled" } else { "none" }.into();
                c.controller = if in_control {
                    controller.clone()
                } else {
                    String::new()
                };
                let n = if in_control {
                    "hasControl"
                } else {
                    "controlEnded"
                };
                fx.notice = Some((n.into(), controller));
            }
            tracing::info!(was, now = %c.state, reason, "screen control changed");
        }
        "failed" => {
            let reason = body["reason"].as_u64().unwrap_or(0) as u8;
            c.state = "none".into();
            if reason != teams_cli::calling::screen_control::reason::VIEWER_CANCELLED {
                fx.notice = Some(("denied".into(), String::new()));
            }
        }
        _ => {}
    }
    Some(fx)
}

/// Every data source of the roster's participants (their own and their
/// share's), sorted, once each.
pub(super) fn all_data_sources(roster: &[teams_cli::calling::roster::Participant]) -> Vec<u32> {
    let all: std::collections::BTreeSet<u32> = roster
        .iter()
        .flat_map(|p| p.data_sources.iter().chain(p.share_data_source.iter()))
        .map(|d| *d as u32)
        .collect();
    all.into_iter().collect()
}

/// The data sources to tell the call's media, if not what it was told last
/// (`told`: nothing after a call or held call comes into the window, so
/// its whole roster is told again then).
pub(super) fn roster_to_tell(
    told: &[u32],
    roster: &[teams_cli::calling::roster::Participant],
) -> Option<Vec<u32>> {
    let known = all_data_sources(roster);
    (known != told).then_some(known)
}

/// The roster changed: the data sources of those who left (their control
/// ends), and the presenter's we watch (its share's, or its first).
pub(super) fn roster_sources(
    left: &[teams_cli::calling::roster::Participant],
    presenter: Option<&teams_cli::calling::roster::Participant>,
) -> (Vec<u32>, Option<u32>) {
    let gone = left
        .iter()
        .flat_map(|p| p.data_sources.iter().map(|d| *d as u32))
        .collect();
    let viewing = presenter
        .and_then(|p| {
            p.share_data_source
                .or_else(|| p.data_sources.first().copied())
        })
        .map(|s| s as u32);
    (gone, viewing)
}

/// Where a receiver draws a presenter's mode: Teams' compositor
/// arithmetic for the published `layout` on a `w` x `h` stage (empty for
/// a layout it can't read).
pub(super) fn layout_json(
    layout: &str,
    w: f64,
    h: f64,
    content_aspect: f64,
    presenter_aspect: f64,
) -> String {
    let Ok(p) = serde_json::from_str::<Published>(layout) else {
        return String::new();
    };
    let c = teams_cli::calling::presenter_mode::composite(
        &p,
        (w.max(1.0), h.max(1.0)),
        (content_aspect > 0.0).then_some(content_aspect),
        (presenter_aspect > 0.0).then_some(presenter_aspect),
    );
    serde_json::to_string(&c).unwrap_or_default()
}

#[cfg(test)]
#[path = "presenting_logic_tests.rs"]
mod tests;
