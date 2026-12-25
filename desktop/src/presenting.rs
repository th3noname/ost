// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Presenting as Teams (TASK-0210; docs/spec/call-and-meeting-window.md
//! §9–10): presenter modes and Add background, Give control and Take
//! control, and what the Sharing control bar does (Share sound, Optimize,
//! Layout). The call window shows it from `call_presenting_json`:
//!
//! `{mode, background, optimize, control: {capable, deniedBySharer,
//! state, controller, request, controllable}}`, where `state` is "none",
//! "requested" (we asked), "controlling" (we control their screen) or
//! "controlled" (someone controls ours), and the people are MRIs.

use super::*;
use teams_cli::calling::meeting_media::ControlCommand;
use teams_cli::calling::presenter_mode::{Background, Mode, Published};

/// What the call window shows of presenting.
#[derive(Default)]
pub struct Presenting {
    /// Our presenter mode (chosen in the tray before sharing, or with
    /// the bar's Layout while sharing).
    pub mode: Mode,
    /// Add background's picture for Side-by-side and Reporter.
    pub background: Option<Background>,
    /// Optimize for video content.
    pub optimize: bool,
    /// What we shared (the remote control portal offers the same).
    pub kind: Option<teams_cli::calling::screencast::Source>,
    /// The mode published for this share.
    pub published: Mode,
    pub control: Control,
}

#[derive(Default, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Control {
    pub capable: bool,
    pub denied_by_sharer: bool,
    pub state: String,
    pub controller: String,
    pub request: String,
    /// The data source of the request shown (`request`): Allow grants
    /// control to it alone.
    #[serde(skip)]
    pub request_source: Option<u32>,
    pub controllable: Vec<String>,
    /// A 1:1 call's other side's data source (its data line's SSRC): the
    /// call's roster names no data sources there (TASK-0503).
    #[serde(skip)]
    pub peer_source: Option<u32>,
    /// A 1:1 call on Teams' mixer (after a hold): the other side's roster
    /// entry there, with its mixer data sources (the window keeps no
    /// roster for a 1:1 call), TASK-0504.
    #[serde(skip)]
    pub peer_roster: Vec<teams_cli::calling::roster::Participant>,
}

// Its decisions, apart from the QObject's invokables, the remote control
// portal and the Qt-thread glue below, so they're measured and
// unit-tested.
#[path = "presenting_logic.rs"]
mod logic;
use logic::*;
pub(crate) use logic::{control_input, set_control_granted, share_screen, stop_injector};

/// Start the injector (the portal asks the person once) unless running.
fn start_injector(kind: teams_cli::calling::screencast::Source) {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut slot = injector().lock().unwrap_or_else(|e| e.into_inner());
    if slot.is_some() {
        return;
    }
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
    *slot = Some((id, tx));
    runtime().spawn(async move {
        let mut inj = match teams_cli::calling::remote_input::Injector::start(kind).await {
            Ok(i) => i,
            Err(e) => {
                tracing::warn!("remote control: {}", short_error(&e));
                let mut slot = injector().lock().unwrap_or_else(|e| e.into_inner());
                if slot.as_ref().is_some_and(|(i, _)| *i == id) {
                    *slot = None;
                    drop(slot);
                    // The desktop refused (the portal was denied or
                    // closed): the controller can't move anything, so end
                    // their control rather than leave them "in control".
                    CONTROL_GRANTED.store(false, std::sync::atomic::Ordering::SeqCst);
                    command(ControlCommand::Terminate);
                }
                return;
            }
        };
        // What came while the desktop asked isn't played late.
        let mut stale = 0usize;
        while rx.try_recv().is_ok() {
            stale += 1;
        }
        if stale > 0 {
            tracing::info!(
                stale,
                "remote control: input before the desktop allowed it dropped"
            );
        }
        while let Some(bytes) = rx.recv().await {
            if let Err(e) = inj.inject(&bytes).await {
                tracing::debug!("remote control input: {}", short_error(&e));
            }
        }
        inj.stop().await;
        tracing::info!("remote control session ended");
    });
}

/// The screen being shared, as the call window's Screen reports it:
/// logical width, full and work-area heights, and its device pixel ratio
/// (Teams' annotationWindowSize and Annotate's shared screen size).
#[derive(Debug, Clone, Copy, Default)]
pub struct ShareScreen {
    pub width: f64,
    pub full_height: f64,
    pub work_height: f64,
    pub dpr: f64,
}

/// Tell the call's data channel (a meeting's media control plane or a 1:1
/// call's channel), in order (keys and clicks
/// must reach the presenter as they were made).
fn command(c: ControlCommand) {
    type Queued = (tokio::time::Instant, ControlCommand);
    static QUEUE: std::sync::OnceLock<tokio::sync::mpsc::UnboundedSender<Queued>> =
        std::sync::OnceLock::new();
    let tx = QUEUE.get_or_init(|| {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Queued>();
        runtime().spawn(run_commands(rx, |cmd| async move {
            let slot = call_slot().lock().await;
            // A call we placed or joined, or one we answered (1:1 calls run
            // control on their own data channel, TASK-0503).
            match (slot.outgoing.as_ref(), slot.active.as_ref()) {
                (Some(call), _) => {
                    call.screen_control(cmd);
                    Ok(())
                }
                (None, Some(call)) => {
                    call.screen_control(cmd);
                    Ok(())
                }
                (None, None) => Err(cmd),
            }
        }));
        tx
    });
    let _ = tx.send((tokio::time::Instant::now(), c));
}

/// Publish (or take back) our presenter mode for this share.
fn publish(mode: Mode, background: Option<Background>) {
    ost_vfx::set_presenter_mask(mode.cuts_background());
    runtime().spawn(async move {
        let layout = (mode != Mode::ContentOnly).then(|| {
            serde_json::to_value(Published::initial(mode, background)).unwrap_or_default()
        });
        match outgoing_op(|call| call.weather_person_op(layout)).await {
            Some(Err(e)) => tracing::warn!("presenter mode: {}", short_error(&e)),
            Some(Ok(())) => tracing::info!(?mode, "presenter mode published"),
            None => {}
        }
    });
}

impl calling::qobject::CallBackend {
    pub(super) fn show_presenting(self: Pin<&mut Self>) {
        let json = presenting_json(&self.rust().presenting);
        if calling::call_presenting_json().to_string() != json {
            calling::set_call_presenting_json(QString::from(json.as_str()));
        }
    }

    /// The call window's screen (logical size, work-area height, DPR).
    pub fn set_share_screen(
        self: Pin<&mut Self>,
        width: f64,
        height: f64,
        work_height: f64,
        dpr: f64,
    ) {
        store_share_screen(width, height, work_height, dpr);
    }

    /// Tray Presenter mode, or the bar's Layout: Teams' setSharingLayoutMode.
    pub fn set_presenter_mode(mut self: Pin<&mut Self>, mode: &QString) {
        let mode = Mode::parse(&mode.to_string());
        self.as_mut().rust_mut().presenting.mode = mode;
        if calling::call_sharing() && self.rust().presenting.published != mode {
            self.as_mut().rust_mut().presenting.published = mode;
            let bg = self.rust().presenting.background.clone();
            publish(mode, bg);
            // Side-by-side and Reporter can't be controlled (Teams:
            // "Unavailable with this layout.").
        }
        self.show_presenting();
    }

    /// Add background: `{id, url, name}` (or empty for none).
    pub fn set_presenter_background(mut self: Pin<&mut Self>, json: &QString) {
        let bg: Option<Background> = serde_json::from_str(&json.to_string())
            .ok()
            .filter(|b: &Background| !b.id.is_empty());
        self.as_mut().rust_mut().presenting.background = bg.clone();
        let mode = self.rust().presenting.published;
        if calling::call_sharing() && mode.takes_background() {
            publish(mode, bg);
        }
        self.show_presenting();
    }

    /// Optimize for video content: the screen at a video's frame rate.
    pub fn set_share_optimize(mut self: Pin<&mut Self>, on: bool) {
        self.as_mut().rust_mut().presenting.optimize = on;
        teams_cli::calling::webrtc_video::set_screen_motion(on);
        self.show_presenting();
    }

    /// The call window saw sharing start or stop: tell the control plane,
    /// publish the chosen mode (Teams' startSharing with its layout), and
    /// take it all back when it stops.
    pub fn presenting_sharing_changed(mut self: Pin<&mut Self>) {
        let on = calling::call_sharing();
        if on {
            let mode = sharing_mode(self.rust().presenting.mode, calling::call_camera_on());
            self.as_mut().rust_mut().presenting.published = mode;
            if mode != Mode::ContentOnly {
                publish(mode, self.rust().presenting.background.clone());
            }
            // A screen can be controlled. A window can't: the
            // desktop's remote control portal moves the pointer over the
            // whole screen, and nothing tells an app where the shared
            // window is, so the controller's clicks would land elsewhere.
            let whole_screen =
                self.rust().presenting.kind == Some(teams_cli::calling::screencast::Source::Screen);
            // What we share, with the screen's size (viewers size Annotate to it).
            runtime().spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                // Teams: the screen's logical size, its work area's height and
                // its full height (taskbar adjustment).
                let (source, size) = sharer_attributes(whole_screen, share_screen());
                if let Some(Err(e)) =
                    outgoing_request(|call| call.screen_sharer_attributes_request(source, size))
                        .await
                {
                    tracing::warn!("screen sharer attributes: {}", short_error(&e));
                }
            });
            runtime().spawn(async move {
                let enabled = whole_screen && teams_cli::calling::remote_input::available().await;
                tracing::info!(enabled, "sharing: give control");
                command(ControlCommand::Sharing { on: true, enabled });
            });
        } else {
            if stop_sharing(&mut self.as_mut().rust_mut().presenting) {
                publish(Mode::ContentOnly, None);
            }
            ost_vfx::set_presenter_mask(false);
            command(ControlCommand::Sharing {
                on: false,
                enabled: false,
            });
            set_control_granted(false);
            teams_cli::calling::webrtc_video::set_screen_motion(false);
        }
        self.show_presenting();
    }

    /// The camera went off: the camera modes stop (Teams' "presenter video
    /// stopped": back to Content only).
    pub fn presenting_camera_changed(mut self: Pin<&mut Self>) {
        if !calling::call_camera_on() && self.rust().presenting.mode != Mode::ContentOnly {
            let mode = QString::from("ContentOnly");
            self.as_mut().set_presenter_mode(&mode);
        }
    }

    /// Give / take control from the call window: "request", "cancel",
    /// "release" (viewer); "accept", "deny" (`arg`: the MRI of the
    /// requester the alert showed), "give" (`arg`: their MRI), "takeBack"
    /// (sharer).
    pub fn screen_control(mut self: Pin<&mut Self>, action: &QString, arg: &QString) {
        let roster = self.control_roster();
        let sources = Sources {
            roster: &roster,
            peer: self.call_peer_source(),
        };
        let kind = self.rust().presenting.kind;
        let step = control_action(
            &mut self.as_mut().rust_mut().presenting.control,
            &action.to_string(),
            &arg.to_string(),
            &sources,
        );
        match step {
            ControlStep::Send {
                command: c,
                inject,
                ungrant,
            } => {
                if ungrant {
                    set_control_granted(false);
                }
                if inject && let Some(kind) = kind {
                    start_injector(kind);
                }
                command(c);
                self.show_presenting();
            }
            ControlStep::ShowRequest => self.as_mut().show_control_request(),
            ControlStep::Nothing => {}
        }
    }

    /// A 1:1 call's other side, as give / take control names them.
    fn call_peer_source(&self) -> Option<(u32, String)> {
        control_peer(
            calling::call_meeting(),
            self.rust().presenting.control.peer_source,
            &calling::call_peer_id().to_string(),
        )
    }

    /// The viewer's mouse over the shared screen while in control: `kind`
    /// 0 move, 1 wheel, 2 button; `x`, `y` from 0 to 1 over the picture.
    pub fn control_mouse(
        self: Pin<&mut Self>,
        kind: i32,
        button: i32,
        down: bool,
        x: f64,
        y: f64,
        wheel: i32,
    ) {
        if self.rust().presenting.control.state != "controlling" {
            return;
        }
        command(ControlCommand::Input(mouse_input(
            kind, button, down, x, y, wheel,
        )));
    }

    /// The viewer's key while in control (Qt key and native scan code).
    pub fn control_key(self: Pin<&mut Self>, key: i32, scan_code: u32, up: bool, repeat: bool) {
        if self.rust().presenting.control.state != "controlling" {
            return;
        }
        let Some(code) = teams_cli::calling::screen_control::keys::vk_from_qt(key, scan_code)
        else {
            return;
        };
        held_keys(|held| note_key(held, code, up));
        let e = teams_cli::calling::screen_control::KeyEvent { code, up, repeat };
        command(ControlCommand::Input(e.encode()));
    }

    /// The picture lost the keyboard focus while in control: let go of
    /// what we hold on the presenter's screen, as Teams' capturer does on
    /// blur (Ctrl, Shift, Alt and Win up), and of any other key still down.
    pub fn control_release_keys(self: Pin<&mut Self>) {
        let held = held_keys(std::mem::take);
        if self.rust().presenting.control.state != "controlling" {
            return;
        }
        for code in release_on_blur(&held) {
            let e = teams_cli::calling::screen_control::KeyEvent {
                code,
                up: true,
                repeat: false,
            };
            command(ControlCommand::Input(e.encode()));
        }
    }

    /// Where a receiver draws a presenter's mode: Teams' compositor
    /// arithmetic for the published `layout` on a `w` x `h` stage.
    pub fn presenter_layout(
        &self,
        layout: &QString,
        w: f64,
        h: f64,
        content_aspect: f64,
        presenter_aspect: f64,
    ) -> QString {
        QString::from(
            layout_json(&layout.to_string(), w, h, content_aspect, presenter_aspect).as_str(),
        )
    }

    /// Whom give / take control can name: the call's roster, or a 1:1
    /// call's other side on Teams' mixer.
    fn control_roster(&self) -> Vec<teams_cli::calling::roster::Participant> {
        control_roster(
            &self.rust().roster,
            &self.rust().presenting.control.peer_roster,
            calling::call_meeting(),
        )
    }

    /// A give / take control event from the control plane
    /// (`ost/screenControl/`'s body).
    pub(super) fn screen_control_event(mut self: Pin<&mut Self>, body: serde_json::Value) {
        let roster = self.control_roster();
        let share_kind = self.rust().presenting.kind;
        let sources = Sources {
            roster: &roster,
            peer: self.call_peer_source(),
        };
        let Some(fx) = apply_control_event(
            &mut self.as_mut().rust_mut().presenting.control,
            &body,
            &sources,
        ) else {
            return;
        };
        if fx.release_held {
            held_keys(Vec::clear);
        }
        if let Some(granted) = fx.grant {
            set_control_granted(granted);
        }
        if fx.inject
            && let Some(kind) = share_kind
        {
            start_injector(kind);
        }
        self.as_mut().show_presenting();
        if let Some((kind, mri)) = fx.notice {
            self.as_mut().control_notice(&kind, &mri);
        }
    }

    /// A control alert for QML, with the person's name.
    fn control_notice(mut self: Pin<&mut Self>, kind: &str, mri: &str) {
        let name = notice_name(
            &self.control_roster(),
            self.call_peer_source().as_ref(),
            mri,
            &calling::call_peer().to_string(),
        );
        // Named as the meeting allows (TASK-0642); the MRI stays, as the
        // alert's answer goes to it.
        let name = identity_mask::person_in_call(mri, &name, "").1;
        self.as_mut().screen_control_notice(
            // identity_mask: person_in_call above
            QString::from(kind),
            QString::from(mri),
            QString::from(name.as_str()),
        );
    }

    /// The pending request's alert again (Allow was clicked on an older
    /// one).
    fn show_control_request(mut self: Pin<&mut Self>) {
        if self.rust().presenting.control.request_source.is_none() {
            return;
        }
        let mri = self.rust().presenting.control.request.clone();
        self.as_mut().control_notice("request", &mri);
    }

    /// The roster changed: every data source in it (only they can be
    /// viewers who ask for control), who we watch (the presenter's data
    /// source), who left, and whose camera carries an implicit mask.
    pub(super) fn presenting_roster(
        mut self: Pin<&mut Self>,
        roster: &[teams_cli::calling::roster::Participant],
        left: &[teams_cli::calling::roster::Participant],
        presenter: Option<&teams_cli::calling::roster::Participant>,
    ) {
        if let Some(known) = roster_to_tell(&self.rust().presenting_known, roster) {
            self.as_mut().rust_mut().presenting_known = known.clone();
            // Kept for a data channel that isn't up yet, too.
            teams_cli::calling::meeting_media::remember_control_role(&ControlCommand::Roster(
                known.clone(),
            ));
            command(ControlCommand::Roster(known));
        }
        let (gone, viewing) = roster_sources(left, presenter);
        if !gone.is_empty() {
            command(ControlCommand::Left(gone));
        }
        if self.rust().presenting_viewing != viewing {
            self.rust_mut().presenting_viewing = viewing;
            tracing::info!(?viewing, "screen control: watching");
            command(ControlCommand::Viewing(viewing));
        }
    }
}
