// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The QML-facing invokables of the desktop backend's QObject (the cxx-qt
//! `impl qobject::Backend` block), moved here unchanged from backend.rs.
//! They run on the Qt thread against the signed-in account, so unit tests
//! can't run them; docs/testing/coverage.md leaves this file out of the
//! coverage figure. Helpers they call stay in backend.rs, where they're
//! tested.

use super::*;

/// What follows a silent renewal that didn't renew (the branches after it in
/// sign_in_navigated): a personal account with its refresh token carries on
/// with it; otherwise the sign-in page (TASK-0838's outcome line).
fn renewal_then() -> super::renewal_log::Then {
    if teams_cli::auth::personal_session() && teams_cli::auth::has_credentials() {
        super::renewal_log::Then::KeepsRefreshToken
    } else {
        super::renewal_log::Then::SignInPage
    }
}

/// Qt WebEngine's libraries were opened ahead of a web page (TASK-0492).
static WEBENGINE_PRELOADED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

impl qobject::Backend {
    pub fn start(mut self: Pin<&mut Self>) {
        let _ = QT_THREAD.set(self.qt_thread());
        let _ = GUI_THREAD.set(std::thread::current().id());
        if cfg!(feature = "test-harness") && std::env::var_os("OST_GUI_STALL_WATCH").is_some() {
            spawn_gui_stall_watch(self.qt_thread());
        }
        // Teams' regional formats for text the engine formats.
        api::regional::set_current(regional_in_effect().1.clone());
        // The machine's lock state feeds presence, as Teams' host does.
        // Teams reads "Turn off my camera and mic when my screen locks" when
        // it starts ("Restart Teams to apply this setting").
        LOCK_MEDIA_OFF.store(
            load_settings()
                .get("turnOffMediaOnDeviceLock")
                .and_then(|v| v.as_str())
                == Some("true"),
            std::sync::atomic::Ordering::SeqCst,
        );
        runtime().spawn(crate::lock_watch::run());
        // The network's state, for Teams' offline banner.
        runtime().spawn(crate::net_state::watch(|offline| {
            BACKEND.queue(move |mut b| {
                if *b.network_offline() != offline {
                    tracing::info!(offline, "network state");
                    b.as_mut().set_network_offline(offline);
                }
            });
        }));
        // The desktop's Do not disturb, when notifications are to follow it.
        if desktop_dnd_wanted() {
            runtime().spawn(crate::desktop_dnd::watch());
        }
        // Teams' headset call controls (HID telephony): its buttons come
        // back here.
        teams_cli::calling::hid_telephony::start(|action| {
            CALL.queue(move |call| call.on_headset_action(action));
        });
        // A Bluetooth (HFP) headset: its answer and hang-up come through
        // PipeWire's audio gateway to OST's calls, its mute as its
        // microphone gain going to zero and back (TASK-0223).
        crate::hfp_calls::start(|action| {
            CALL.queue(move |call| call.on_headset_action(action));
        });
        teams_cli::calling::hfp::start(Box::new(|mic, muted| {
            let ctx = teams_cli::calling::hfp::context();
            if ctx.mic.as_deref() != Some(mic.as_str()) {
                return;
            }
            if let Err(why) = ctx.gate() {
                tracing::info!(%mic, muted, "hfp: headset mute ignored: {why}");
                return;
            }
            tracing::info!(%mic, muted, "hfp: headset mute");
            CALL.queue(move |call| {
                // Teams' mute from the device acts on a call only.
                let state = call.call_state().to_string();
                if matches!(
                    state.as_str(),
                    "calling" | "connecting" | "connected" | "lobby"
                ) {
                    call.on_headset_action(teams_cli::calling::hid_telephony::Action::SetMuted(
                        muted,
                    ));
                }
            });
        }));
        let frame = std::env::var_os("OST_SYSTEM_FRAME").is_some_and(|v| v != "0");
        self.as_mut().set_system_frame(frame);
        // Teams' default theme is "Follow operating system theme".
        let theme = load_settings()
            .get("theme")
            .and_then(|t| t.as_str())
            .filter(|t| ["system", "light", "dark", "classic", "highContrast"].contains(t))
            .unwrap_or("system")
            .to_string();
        SETTINGS_BACKEND.with(|s| s.set_theme_mode(QString::from(theme.as_str())));
        apply_audio_devices(&load_settings());
        crate::video_effects::apply(&load_settings());
        // (Another account's sends and drafts kept here go first: 0.6.1.)
        forget_another_accounts_state();
        // (Then what nothing names any more, off the GUI thread so the
        // first paint never waits on it: TASK-0995/0996. Only files an
        // hour old or more go, so a box filling meanwhile is safe.)
        let qt = self.qt_thread();
        if let Err(e) = std::thread::Builder::new()
            .name("ost-cleanup".into())
            .spawn(move || {
                // (Documents earlier versions copied to open them, moved to
                // Downloads: the person is told where, TASK-0998.)
                let mut notices = Vec::new();
                if let Some(to) = clean_up_account_files() {
                    notices.push((
                        tr("Documents you opened in their app with an earlier OST were moved to %1.")
                            .replace("%1", &to.display().to_string()),
                        "success",
                    ));
                }
                // (And where a sign-out put edited documents: OST quit or
                // restarted then, before a notice could be seen. One toast:
                // a second would replace the first.)
                notices.extend(take_sign_out_notices());
                if let Some((msg, intent)) = one_toast(notices) {
                    let _ = qt.queue(move |_| core_folder_toast(&msg, intent));
                }
            })
        {
            tracing::warn!("account files clean-up not started: {e}");
        }
        CHAT.with(|c| c.publish_drafts());
        let stored = teams_cli::auth::has_credentials();
        self.as_mut().set_has_credentials(stored);
        self.as_mut().set_personal_account(
            teams_cli::config::Config::load()
                .ok()
                .and_then(|c| c.identity().map(|i| i.is_personal()))
                .unwrap_or(false),
        );
        self.as_mut().load_meeting_limits();
        // The browser sign-in's refresh token was refused as the app
        // started (the start's chat-list load renews expired tokens before
        // the window is made): first a silent sign-in in the web view with
        // the Microsoft session, as MSAL.js falls back to its hidden frame;
        // the sign-in page only if that needs the user (TASK-0492).
        if !stored
            && teams_cli::auth::browser_session().is_some()
            && teams_cli::auth::take_sign_in_refused()
        {
            tracing::info!("the refresh token was refused: renewing the sign-in silently");
            // (That load failed on the refused token.)
            OVERVIEW_PREFETCH
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
            self.as_mut().rust_mut().renewed_after_refusal = true;
            self.as_mut().set_has_credentials(true);
            self.as_mut().rust_mut().renew_refused = true;
            self.as_mut().renew_sign_in();
            self.as_mut().rust_mut().renew_refused = false;
            if !self.rust().renewal.under_way() {
                self.as_mut().set_has_credentials(false);
                self.as_mut().begin_sign_in();
            }
            return;
        }
        // The first account signed out while others stayed signed in (as
        // Teams, its window closed): a plain start opens another
        // account's window instead of the sign-in.
        if !stored
            && teams_cli::config::profile().is_none()
            && std::env::args().len() <= 1
            && let Some(other) = teams_cli::config::accounts()
                .into_iter()
                .find(|a| !a.profile.is_empty() && !a.upn.is_empty())
        {
            tracing::info!("first account signed out: opening another account's window");
            launch_profile(&other.profile);
            // (once the event loop runs: this is before it starts)
            let _ = self.qt_thread().queue(|_| quit_application());
            return;
        }
        if stored && teams_cli::auth::browser_session().is_some() {
            // A browser sign-in's refresh token lasts 24 hours. While it
            // has more than an hour left, the tokens are renewed with it
            // over HTTPS (as MSAL.js in Teams on the web), without a web
            // view: Qt WebEngine and its helper processes aren't started
            // (TASK-0492). Near its end, renew it silently (work or
            // personal, see renew_sign_in), and meanwhile load with the
            // tokens stored: the chat list doesn't wait for the web view
            // (half a minute on a slow machine). Should they have ended,
            // the load is done again once the renewal is in.
            // (Held back 3 s: the start's first frame and reads come first.)
            self.as_mut()
                .renew_sign_in_if_due_after(std::time::Duration::from_secs(3));
            self.refresh();
        } else if stored {
            self.refresh();
        } else {
            self.begin_sign_in();
        }
    }

    pub fn begin_sign_in(mut self: Pin<&mut Self>) {
        if *self.has_credentials() {
            return;
        }
        // As Teams: Microsoft's sign-in page (Teams on the web's sign-in, in
        // OST's web view), whose tokens can broker embedded apps' (TASK-0196).
        // An existing device-code session keeps refreshing with its own
        // client until the account signs in this way.
        let pending = teams_cli::auth::spa::BrowserSignIn::new(None, false);
        let url = pending.url.clone();
        self.as_mut().rust_mut().browser_sign_in = Some(pending);
        self.as_mut().set_status_text(QString::default());
        self.as_mut().set_sign_in_page(QString::from(url.as_str()));
    }

    /// Finish the sign-in in the user's own browser (issue #402): Teams
    /// desktop's device-code sign-in, so a passkey in the browser or a
    /// password manager (which OST's web view can't reach) can be used.
    /// Its code and Microsoft's page show in `deviceSignInJson`; Microsoft's
    /// page in OST stays underneath for "Sign in here instead".
    pub fn begin_device_sign_in(mut self: Pin<&mut Self>) {
        if *self.has_credentials() {
            return;
        }
        self.as_mut().stop_device_sign_in();
        let generation = DEVICE_SIGN_IN.fetch_add(1, AtomicOrdering::SeqCst) + 1;
        // (Only the latest one changes the screen.)
        let current = move || DEVICE_SIGN_IN.load(AtomicOrdering::SeqCst) == generation;
        // A personal account's sign-in (Microsoft's work page handed the
        // address over to the personal one) goes on as a personal account's
        // device-code sign-in: Teams' native client for personal accounts,
        // its code at microsoft.com/link (Codex review).
        let personal = self
            .rust()
            .browser_sign_in
            .as_ref()
            .is_some_and(|b| b.is_personal());
        tracing::info!(personal, "device sign-in: starting");
        self.as_mut().set_device_sign_in_json(QString::from(
            serde_json::json!({ "state": "starting" })
                .to_string()
                .as_str(),
        ));
        let qt = self.qt_thread();
        let task = runtime().spawn(async move {
            // What the card shows when it stops (never a token: the
            // error's first line only).
            let failed = |e: &anyhow::Error| {
                serde_json::json!({
                    "state": "failed",
                    "failure": teams_cli::auth::device_sign_in_failure(&format!("{e:#}")).name(),
                    "detail": short_error(e),
                })
                .to_string()
            };
            let begun = if personal {
                teams_cli::auth::begin_personal_sign_in().await
            } else {
                teams_cli::auth::begin_sign_in().await
            };
            let pending = match begun {
                Ok(p) => p,
                Err(e) => {
                    tracing::warn!("device sign-in: {}", short_error(&e));
                    let v = failed(&e);
                    let _ = qt.queue(move |mut this| {
                        if current() {
                            this.as_mut().rust_mut().device_sign_in = None;
                            this.as_mut()
                                .set_device_sign_in_json(QString::from(v.as_str()));
                        }
                    });
                    return;
                }
            };
            let v = serde_json::json!({
                "state": "waiting",
                "code": pending.user_code(),
                "url": pending.verification_uri(),
            })
            .to_string();
            let _ = qt.queue(move |mut this| {
                if current() {
                    this.as_mut()
                        .set_device_sign_in_json(QString::from(v.as_str()));
                }
            });
            let result = teams_cli::auth::finish_sign_in(pending).await.map_err(|e| {
                tracing::warn!("device sign-in failed: {}", short_error(&e));
                failed(&e)
            });
            let _ = qt.queue(move |mut this| {
                if !current() {
                    return;
                }
                this.as_mut().rust_mut().device_sign_in = None;
                match result {
                    Ok(missing) => {
                        if !missing.is_empty() {
                            tracing::warn!("signed in without: {}", missing.join(", "));
                        }
                        tracing::info!("device sign-in complete");
                        this.as_mut().set_device_sign_in_json(QString::default());
                        // Microsoft's page in OST isn't needed any more.
                        this.as_mut().rust_mut().browser_sign_in = None;
                        this.as_mut().set_sign_in_page(QString::default());
                        // The same checks as the sign-in in OST: one
                        // personal account at a time (Teams' rule), then
                        // the organization's policy (Codex review).
                        if this.as_mut().refuse_second_personal() {
                            return;
                        }
                        if this.as_mut().refuse_by_policy() {
                            return;
                        }
                        // Another account's sends and drafts kept here go
                        // before this one's load (0.6.1).
                        forget_another_accounts_state();
                        show_sign_out_notices();
                        this.as_mut().set_has_credentials(true);
                        this.as_mut().refresh();
                    }
                    Err(v) => this
                        .as_mut()
                        .set_device_sign_in_json(QString::from(v.as_str())),
                }
            });
        });
        self.as_mut().rust_mut().device_sign_in = Some(task.abort_handle());
    }

    /// Back to Microsoft's page in OST: the browser sign-in stops (its
    /// code goes unused, and expires).
    pub fn cancel_device_sign_in(mut self: Pin<&mut Self>) {
        tracing::info!("device sign-in: cancelled");
        self.as_mut().stop_device_sign_in();
        self.as_mut().set_device_sign_in_json(QString::default());
    }

    fn stop_device_sign_in(mut self: Pin<&mut Self>) {
        DEVICE_SIGN_IN.fetch_add(1, AtomicOrdering::SeqCst);
        if let Some(task) = self.as_mut().rust_mut().device_sign_in.take() {
            task.abort();
        }
    }

    /// A work sign-in is showing Microsoft's page (one a personal
    /// address may hand off from).
    pub(super) fn work_sign_in_pending(&self) -> bool {
        self.rust()
            .browser_sign_in
            .as_ref()
            .is_some_and(|p| !p.is_personal())
    }

    pub fn sign_in_address_refused(self: Pin<&mut Self>, address: &QString) {
        let address = address.to_string().trim().to_string();
        if address.is_empty() || !self.work_sign_in_pending() {
            return;
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let personal = teams_cli::auth::spa::is_personal_address(
                &teams_cli::auth::token_hosts::http_client(),
                &address,
            )
            .await;
            match personal {
                Ok(true) => {
                    let _ = qt.queue(move |mut this| {
                        // (only while that work sign-in is still the one shown)
                        if !this.work_sign_in_pending() {
                            return;
                        }
                        tracing::info!("browser sign-in: a personal account");
                        let pending =
                            teams_cli::auth::spa::BrowserSignIn::personal(Some(&address), false);
                        let next = pending.url.clone();
                        this.as_mut().rust_mut().browser_sign_in = Some(pending);
                        this.as_mut().set_sign_in_page(QString::from(next.as_str()));
                    });
                }
                Ok(false) => {}
                Err(e) => tracing::warn!("sign-in realm discovery: {}", short_error(&e)),
            }
        });
    }

    pub fn sign_in_return_address(&self, url: &QString) -> bool {
        teams_cli::auth::spa::BrowserSignIn::is_redirect(&url.to_string())
    }

    pub fn sign_in_navigated(mut self: Pin<&mut Self>, url: &QString, silent: bool) -> bool {
        let url = url.to_string();
        // Where the sign-in page goes, by address alone (no query or
        // fragment, which can carry hints and codes): which of Microsoft's
        // steps a sign-in is waiting at, e.g. a passkey prompt (issue #402).
        if !silent {
            tracing::info!(page = %sign_in_page_address(&url), "sign-in page");
        }
        // A personal address on Microsoft's work sign-in page, handed on to
        // login.live.com: Teams' sign-in goes on with the personal account
        // (Teams on the web for personal use's sign-in) for that address,
        // not as a guest of a work tenant.
        if !silent
            && self.work_sign_in_pending()
            && let Some(hint) = teams_cli::auth::spa::personal_hand_off(&url)
        {
            tracing::info!("browser sign-in: a personal account");
            let pending = teams_cli::auth::spa::BrowserSignIn::personal(
                Some(hint.as_str()).filter(|h| !h.is_empty()),
                false,
            );
            let next = pending.url.clone();
            self.as_mut().rust_mut().browser_sign_in = Some(pending);
            // (not from inside this navigation request: see below)
            let qt = self.qt_thread();
            let _ = qt.queue(move |mut this| {
                this.as_mut().set_sign_in_page(QString::from(next.as_str()));
            });
            return true;
        }
        if !teams_cli::auth::spa::BrowserSignIn::is_redirect(&url) {
            return false;
        }
        let pending = if silent {
            // (None once the renewal ended unanswered: a late answer is
            // ignored, TASK-1123.)
            let p = self.as_mut().rust_mut().renew_sign_in_pending.take();
            if p.is_some() {
                self.as_mut().rust_mut().renewal.answered();
            }
            p
        } else {
            self.as_mut().rust_mut().browser_sign_in.take()
        };
        let Some(pending) = pending else {
            return true;
        };
        // Close the sign-in views after this navigation has been refused:
        // changing a WebEngineView's url from inside its navigation request
        // crashes Chromium.
        let qt = self.qt_thread();
        let _ = qt.queue(move |mut this| {
            if silent {
                this.as_mut().set_renew_page(QString::default());
            } else {
                this.as_mut().set_sign_in_page(QString::default());
            }
        });
        let code = match pending.code_from(&url) {
            Ok(c) => c,
            Err(e) => {
                // (A silent renewal's outcome is its one WARN line, its
                // detail INFO: TASK-0838.)
                if silent {
                    tracing::info!("browser sign-in: {}", short_error(&e));
                } else {
                    tracing::warn!("browser sign-in: {}", short_error(&e));
                }
                if silent {
                    self.as_mut().rust_mut().renewal.ended();
                    tracing::warn!(
                        "{}",
                        super::renewal_log::not_renewed_line(
                            &format!("{e:#}"),
                            super::renewal_log::Stage::Answer,
                            renewal_then(),
                        )
                    );
                }
                // A silent renewal that needs the user (no Microsoft session):
                // back to the sign-in screen, as Teams on the web. A
                // personal account keeps its refresh token until that ends
                // (refresh then opens the sign-in page), unless it was
                // already refused (the renewal answered that refusal).
                if silent
                    && teams_cli::auth::personal_session()
                    && teams_cli::auth::has_credentials()
                {
                    self.as_mut().refresh();
                } else if silent {
                    self.as_mut().set_has_credentials(false);
                    self.as_mut().set_signed_in(false);
                } else {
                    self.as_mut()
                        .set_status_text(QString::from(short_error(&e).as_str()));
                }
                return true;
            }
        };
        // (A silent renewal leaves busy to the load it may run beside.)
        if !silent {
            self.as_mut().set_busy(true);
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = teams_cli::auth::finish_browser_sign_in(&pending, &code).await;
            let _ = qt.queue(move |mut this| {
                if !silent {
                    this.as_mut().set_busy(false);
                }
                if silent {
                    this.as_mut().rust_mut().renewal.ended();
                }
                match result {
                    Ok(missing) => {
                        if !missing.is_empty() {
                            tracing::warn!("signed in without: {}", missing.join(", "));
                        }
                        tracing::info!(
                            "browser sign-in {}",
                            if silent { "renewed" } else { "complete" }
                        );
                        if silent {
                            tracing::warn!("{}", super::renewal_log::RENEWED);
                        }
                        if !silent && this.as_mut().refuse_second_personal() {
                            return;
                        }
                        if this.as_mut().refuse_by_policy() {
                            return;
                        }
                        // Another account's sends and drafts kept here go
                        // before this one's load (0.6.1).
                        forget_another_accounts_state();
                        show_sign_out_notices();
                        this.as_mut().set_has_credentials(true);
                        // The start's load still reading: it carries on (and
                        // is done again should it fail on the old tokens).
                        if silent && this.rust().busy {
                            this.as_mut().rust_mut().reload_after_renewal = true;
                            return;
                        }
                        this.as_mut().refresh();
                    }
                    Err(e) => {
                        if silent {
                            tracing::info!("browser sign-in failed: {}", short_error(&e));
                            tracing::warn!(
                                "{}",
                                super::renewal_log::not_renewed_line(
                                    &format!("{e:#}"),
                                    super::renewal_log::Stage::Redeem,
                                    renewal_then(),
                                )
                            );
                        } else {
                            tracing::warn!("browser sign-in failed: {}", short_error(&e));
                        }
                        if silent
                            && teams_cli::auth::personal_session()
                            && teams_cli::auth::has_credentials()
                        {
                            this.as_mut().refresh();
                        } else if silent {
                            this.as_mut().set_has_credentials(false);
                            this.as_mut().set_signed_in(false);
                        } else {
                            this.as_mut()
                                .set_status_text(QString::from(short_error(&e).as_str()));
                        }
                    }
                }
            });
        });
        true
    }

    /// An account the organization's policy doesn't allow (a personal one
    /// where only work accounts may sign in, or a tenant not on its list)
    /// is signed out before anything is read with it: its tokens go, and
    /// the sign-in screen says why. True when refused.
    pub(super) fn refuse_by_policy(mut self: Pin<&mut Self>) -> bool {
        let Some(why) = account_policy_refusal() else {
            return false;
        };
        tracing::info!("sign-in refused by the organization's policy");
        if let Err(e) = teams_cli::auth::sign_out() {
            tracing::warn!("couldn't drop the refused sign-in: {}", short_error(&e));
        }
        self.as_mut().set_busy(false);
        self.as_mut().set_has_credentials(false);
        self.as_mut().set_signed_in(false);
        self.as_mut().set_status_text(QString::from(why.as_str()));
        true
    }

    /// After a sign-in: a personal account when another profile already
    /// has one is refused as Teams refuses it (its dialog, `personal_refused`)
    /// and its tokens are dropped. True when refused.
    pub(super) fn refuse_second_personal(mut self: Pin<&mut Self>) -> bool {
        let Some(me) = teams_cli::config::Config::load()
            .ok()
            .and_then(|c| c.identity().cloned())
            .filter(|i| i.is_personal())
        else {
            return false;
        };
        let mine = teams_cli::config::profile().unwrap_or_default();
        if teams_cli::config::other_personal_account(&teams_cli::config::accounts(), &mine)
            .is_none()
        {
            return false;
        }
        tracing::info!("a second personal account signed in: refused, as Teams");
        if let Err(e) = teams_cli::auth::sign_out() {
            tracing::warn!("couldn't drop the refused sign-in: {}", short_error(&e));
        }
        let refused = json!({
            "name": me.display_name.unwrap_or_default(),
            "upn": me.upn.unwrap_or_default(),
        });
        self.as_mut()
            .set_personal_refused(QString::from(refused.to_string().as_str()));
        true
    }

    pub fn dismiss_personal_refused(mut self: Pin<&mut Self>, open_web: bool) {
        if open_web {
            let _ = self.open_external(&QString::from(TEAMS_PERSONAL_WEB));
        }
        self.as_mut().set_personal_refused(QString::default());
        // The personal account's Microsoft session is in this profile's web
        // storage: it goes, with the profile when it was a new one (Add
        // another account's window closes, as Teams' sign-in dialog does).
        if teams_cli::config::profile().is_some() {
            REMOVE_PROFILE.store(true, std::sync::atomic::Ordering::SeqCst);
            quit_application();
        } else if let Some(marker) = web_wipe_marker() {
            if let Some(dir) = marker.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if std::fs::write(&marker, b"").is_ok() {
                RESTART.store(true, std::sync::atomic::Ordering::SeqCst);
                quit_application();
            } else {
                self.as_mut().begin_sign_in();
            }
        }
    }

    pub fn renew_sign_in_if_due(self: Pin<&mut Self>) {
        self.renew_sign_in_if_due_after(std::time::Duration::ZERO);
    }

    /// The renewal's page imports Qt WebEngine on the UI thread, which
    /// read and relocated its libraries there (30-50 ms) unless they were
    /// already open: they're opened first on a thread of their own, ahead
    /// of the renewal when it's near (this is checked every 10 minutes) and
    /// before it when it's already due (TASK-0492). Then the page and the
    /// web profile's files are compiled, also off the UI thread (Main.qml's
    /// onWebEnginePreloaded), and a due renewal starts once they are.
    /// `delay` holds that back at start-up, so it doesn't compete with the
    /// first frame.
    pub fn renew_sign_in_if_due_after(self: Pin<&mut Self>, delay: std::time::Duration) {
        use std::sync::atomic::Ordering::SeqCst;
        if teams_cli::auth::browser_renewal_due() {
            tracing::info!("the browser sign-in's refresh token ends soon: renewing it");
            if WEBENGINE_PRELOADED.load(SeqCst) {
                self.renew_sign_in();
                return;
            }
            let qt = self.qt_thread();
            crate::preload_webengine(delay, move || {
                WEBENGINE_PRELOADED.store(true, SeqCst);
                let _ = qt.queue(|b| b.web_engine_preloaded(true));
            });
        } else if teams_cli::auth::browser_renewal_due_within(15 * 60)
            && !WEBENGINE_PRELOADED.swap(true, SeqCst)
        {
            let qt = self.qt_thread();
            crate::preload_webengine(delay, move || {
                let _ = qt.queue(|b| b.web_engine_preloaded(false));
            });
        }
    }

    pub fn watch_ctrl(self: Pin<&mut Self>, on: bool) {
        // SAFETY: an atomic store (src/native.cpp).
        unsafe { crate::ost_watch_ctrl(on) };
    }

    pub fn preload_web_engine(self: Pin<&mut Self>) {
        if !WEBENGINE_PRELOADED.swap(true, std::sync::atomic::Ordering::SeqCst) {
            let qt = self.qt_thread();
            crate::preload_webengine(std::time::Duration::ZERO, move || {
                let _ = qt.queue(|b| b.web_engine_preloaded(false));
            });
        }
    }

    pub fn renew_sign_in(mut self: Pin<&mut Self>) {
        // A browser sign-in renews silently (prompt=none) with the web
        // profile's Microsoft session, as MSAL.js does in Teams on the web
        // once its 24-hour refresh token ends. A personal account's comes
        // from login.live.com's persistent "Stay signed in" cookie
        // (`__Host-MSAAUTHP`, checked live 2026-11-28, TASK-0292); when
        // login.live.com wants the user (that cookie is gone, or the device
        // isn't trusted), the account carries on with its refresh token
        // and signs in again once that ends (see signInNavigated).
        let Some(personal) = teams_cli::auth::browser_session() else {
            return;
        };
        // (One at a time: the page open, or its answer being redeemed.)
        let why = if std::mem::take(&mut self.as_mut().rust_mut().renew_refused) {
            super::renewal_log::Why::Refused
        } else {
            super::renewal_log::Why::EndsSoon
        };
        let Some(attempt) = self.as_mut().rust_mut().renewal.start(why) else {
            return;
        };
        let hint = teams_cli::config::Config::load()
            .ok()
            .and_then(|c| c.user_principal_name());
        let pending = if personal {
            teams_cli::auth::spa::BrowserSignIn::personal(hint.as_deref(), true)
        } else {
            teams_cli::auth::spa::BrowserSignIn::new(hint.as_deref(), true)
        };
        let url = pending.url.clone();
        self.as_mut().rust_mut().renew_sign_in_pending = Some(pending);
        tracing::warn!("{}", super::renewal_log::start_line(why));
        self.as_mut().set_renew_page(QString::from(url.as_str()));
        // A page that loads and never answers (a Wi-Fi's own sign-in page,
        // say) ends after the time limit (TASK-1123).
        let qt = self.qt_thread();
        runtime().spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(
                super::renewal_log::NO_ANSWER_SECS,
            ))
            .await;
            let _ = qt.queue(move |this| this.renewal_unanswered(Some(attempt), None));
        });
    }

    pub fn renew_page_failed(self: Pin<&mut Self>, error_code: i32) {
        // (Not from inside the view's own signal: its url changes.)
        let qt = self.qt_thread();
        let _ = qt.queue(move |this| this.renewal_unanswered(None, Some(error_code)));
    }

    /// The renewal's page never answered: its load failed (`load_error`),
    /// or `attempt`'s time limit ran out. The renewal ends, its page and
    /// pending sign-in go, the credentials stay (being offline never signs
    /// anybody out), and the next ten-minute check tries again. A refused
    /// refresh token's renewal says so on the status line, and the next
    /// refusal may try again too. (Before, nothing ended it: every later
    /// renewal returned early until OST restarted, TASK-1123.)
    fn renewal_unanswered(mut self: Pin<&mut Self>, attempt: Option<u64>, load_error: Option<i32>) {
        let Some(why) = self.as_mut().rust_mut().renewal.unanswered(attempt) else {
            return;
        };
        self.as_mut().rust_mut().renew_sign_in_pending = None;
        self.as_mut().set_renew_page(QString::default());
        tracing::warn!("{}", super::renewal_log::unanswered_line(load_error));
        if why == super::renewal_log::Why::Refused {
            self.as_mut().rust_mut().renewed_after_refusal = false;
            self.as_mut().set_status_text(QString::from(tr(
                "Couldn't reach Microsoft to renew your sign-in. Trying again in a few minutes.",
            )));
        }
    }

    pub fn other_accounts_json(self: Pin<&mut Self>) -> QString {
        let me = teams_cli::config::profile().unwrap_or_default();
        let all = teams_cli::config::accounts();
        // Teams lists accounts in the order they were added: "before" marks
        // those added before this one.
        let mine = all
            .iter()
            .position(|a| a.profile == me)
            .unwrap_or(usize::MAX);
        // One entry per account (Teams lists users, not OST's profiles): a
        // second profile of the same account isn't listed.
        let my_upn = all
            .get(mine)
            .map(|a| a.upn.to_lowercase())
            .unwrap_or_default();
        let mut seen = std::collections::HashSet::from([my_upn]);
        // (an account's organisation as any of its profiles recorded it)
        let org_of = |upn: &str| {
            all.iter()
                .find(|x| x.upn.eq_ignore_ascii_case(upn) && !x.org.is_empty())
                .map(|x| x.org.clone())
                .unwrap_or_default()
        };
        let list: Vec<serde_json::Value> = all
            .iter()
            .enumerate()
            .filter(|(_, a)| a.profile != me && !a.upn.is_empty() && seen.insert(a.upn.to_lowercase()))
            .map(|(i, a)| json!({ "profile": a.profile, "upn": a.upn, "name": a.name, "objectId": a.object_id, "availability": a.availability, "org": if a.org.is_empty() { org_of(&a.upn) } else { a.org.clone() }, "before": i < mine, "personal": a.kind == teams_cli::identity::AccountKind::Personal }))
            .collect();
        QString::from(serde_json::Value::Array(list).to_string().as_str())
    }

    pub fn other_accounts_hub_json(mut self: Pin<&mut Self>) -> QString {
        let list: Vec<serde_json::Value> =
            serde_json::from_str(&self.as_mut().other_accounts_json().to_string())
                .unwrap_or_default();
        let all = teams_cli::config::accounts();
        let pins = teams_cli::config::hub_pins();
        let out: Vec<serde_json::Value> = list
            .into_iter()
            .map(|mut a| {
                // An account can have more than one profile on the device:
                // the one whose window is running, else the freshest summary.
                let upn = a["upn"].as_str().unwrap_or_default().to_lowercase();
                let mut cands: Vec<(bool, String, serde_json::Value)> = all
                    .iter()
                    .filter(|x| x.upn.to_lowercase() == upn)
                    .map(|x| {
                        let hub =
                            teams_cli::config::hub_summary(&x.profile).unwrap_or_else(|| json!({}));
                        (profile_socket(&x.profile).is_some(), x.profile.clone(), hub)
                    })
                    .collect();
                cands.sort_by(|p, q| {
                    (q.0, q.2["updated"].as_str().unwrap_or_default())
                        .cmp(&(p.0, p.2["updated"].as_str().unwrap_or_default()))
                });
                let (running, profile, hub) = cands.into_iter().next().unwrap_or((
                    false,
                    a["profile"].as_str().unwrap_or_default().to_string(),
                    json!({}),
                ));
                a["profile"] = json!(profile);
                a["running"] = json!(running);
                a["missed"] = hub.get("missed").cloned().unwrap_or(json!(0));
                a["items"] = hub.get("items").cloned().unwrap_or(json!([]));
                a["updated"] = hub.get("updated").cloned().unwrap_or(json!(""));
                a["pinned"] = json!(pins.contains(&upn));
                a
            })
            .collect();
        QString::from(serde_json::Value::Array(out).to_string().as_str())
    }

    pub fn hub_stamp(&self) -> QString {
        let time = |p: &std::path::Path| {
            std::fs::metadata(p)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or_default()
        };
        let mut stamp: Vec<String> = teams_cli::config::hub_files()
            .iter()
            .map(|p| time(p).to_string())
            .collect();
        // (A window's instance socket, there while it runs.)
        stamp.extend(teams_cli::config::accounts().iter().map(|a| {
            instance_socket_for(&a.profile)
                .map(|s| time(&s).to_string())
                .unwrap_or_default()
        }));
        QString::from(stamp.join(",").as_str())
    }

    pub fn pinned_orgs_json(mut self: Pin<&mut Self>) -> QString {
        let others: Vec<serde_json::Value> =
            serde_json::from_str(&self.as_mut().other_accounts_hub_json().to_string())
                .unwrap_or_default();
        let me = teams_cli::config::profile().unwrap_or_default();
        let all = teams_cli::config::accounts();
        let mine = all.iter().find(|a| a.profile == me);
        let out: Vec<serde_json::Value> = teams_cli::config::hub_pins()
            .into_iter()
            .filter_map(|upn| {
                if let Some(a) = others.iter().find(|a| a["upn"].as_str().is_some_and(|u| u.eq_ignore_ascii_case(&upn))) {
                    return Some(a.clone());
                }
                // This account's own org: Teams' "Current org" tile.
                let m = mine.filter(|m| m.upn.eq_ignore_ascii_case(&upn))?;
                let org = if m.org.is_empty() {
                    all.iter().find(|x| x.upn.eq_ignore_ascii_case(&upn) && !x.org.is_empty()).map(|x| x.org.clone()).unwrap_or_default()
                } else {
                    m.org.clone()
                };
                Some(json!({ "current": true, "profile": m.profile, "upn": m.upn, "name": m.name, "org": org, "objectId": m.object_id, "missed": 0, "items": [] }))
            })
            .collect();
        QString::from(serde_json::Value::Array(out).to_string().as_str())
    }

    pub fn set_org_pinned(self: Pin<&mut Self>, upn: &QString, on: bool) -> bool {
        let upn = upn.to_string();
        let pins = teams_cli::config::hub_pins();
        if on
            && pins.len() >= teams_cli::config::MAX_PINNED_ORGS
            && !pins.contains(&upn.to_lowercase())
        {
            return false;
        }
        match teams_cli::config::set_hub_pin(&upn, on) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!("couldn't save the pinned orgs: {e}");
                false
            }
        }
    }

    pub fn publish_hub(self: Pin<&mut Self>, json: &QString) {
        if let Err(e) = teams_cli::config::write_hub_summary(&json.to_string()) {
            tracing::warn!("couldn't publish the hub summary: {e}");
        }
    }

    pub fn open_in_account(
        self: Pin<&mut Self>,
        profile: &QString,
        thread_id: &QString,
        name: &QString,
    ) {
        use std::io::Write;
        let profile = profile.to_string();
        // The instance socket's protocol is one line; tabs and newlines
        // can't be in a thread id or chat name sent on it.
        let clean = |s: String| s.replace(['\t', '\n', '\r'], " ");
        match profile_socket(&profile) {
            Some(mut s) => {
                let line = format!(
                    "open\t{}\t{}\n",
                    clean(thread_id.to_string()),
                    clean(name.to_string())
                );
                if let Err(e) = s.write_all(line.as_bytes()) {
                    tracing::warn!("couldn't reach the other account's window: {e}");
                }
            }
            None => launch_profile(&profile),
        }
    }

    pub fn open_link_in_account(self: Pin<&mut Self>, profile: &QString, link: &QString) {
        use std::io::Write;
        let profile = profile.to_string();
        let link = link.to_string().replace(['\t', '\n', '\r'], "");
        if crate::teams_link::parse(&link).is_none() {
            tracing::warn!("links: not a Teams link; not passed on");
            return;
        }
        match profile_socket(&profile) {
            Some(mut s) => {
                if let Err(e) = s.write_all(format!("link\t{link}\n").as_bytes()) {
                    tracing::warn!("couldn't reach the other account's window: {e}");
                }
            }
            None => launch_profile_with(&profile, Some(&link)),
        }
    }

    /// The account's meeting limits for the call window and the meeting
    /// form ([`teams_cli::calling::consumer::meeting_limits`]).
    pub(super) fn load_meeting_limits(mut self: Pin<&mut Self>) {
        let license = teams_cli::config::Config::load()
            .ok()
            .and_then(|c| c.get_license_details());
        let (minutes, people) = teams_cli::calling::consumer::meeting_limits(license.as_ref());
        self.as_mut()
            .set_meeting_minutes_limit(i32::try_from(minutes).unwrap_or(i32::MAX));
        self.as_mut()
            .set_meeting_people_limit(i32::try_from(people).unwrap_or(i32::MAX));
    }

    pub fn personal_account_profile(self: Pin<&mut Self>) -> QString {
        let me = teams_cli::config::profile().unwrap_or_default();
        let profile = teams_cli::config::accounts()
            .into_iter()
            .find(|a| a.profile != me && a.kind == teams_cli::identity::AccountKind::Personal)
            .map(|a| a.profile);
        QString::from(
            json!({ "found": profile.is_some(), "profile": profile.unwrap_or_default() })
                .to_string()
                .as_str(),
        )
    }

    pub fn add_account(self: Pin<&mut Self>) {
        let list = teams_cli::config::accounts();
        let profile =
            teams_cli::config::new_profile_name(&list, &teams_cli::config::profile_folders());
        launch_profile(&profile);
    }

    pub fn switch_account(self: Pin<&mut Self>, profile: &QString) {
        launch_profile(&profile.to_string());
    }

    pub fn note_account_presence(self: Pin<&mut Self>, availability: &QString) {
        let avail = availability.to_string();
        let mine = teams_cli::config::accounts()
            .into_iter()
            .find(|a| a.profile == teams_cli::config::profile().unwrap_or_default());
        if let Some(a) = mine.filter(|a| a.availability != avail) {
            let _ = teams_cli::config::record_account(Some(teams_cli::config::Account {
                availability: avail,
                ..a
            }));
        }
    }

    pub fn test_harness(&self) -> bool {
        cfg!(feature = "test-harness")
    }

    pub fn perf_enabled(&self) -> bool {
        crate::open_timing::enabled()
    }

    pub fn perf_click(&self) {
        crate::open_timing::click();
    }

    pub fn trim_memory(&self, why: &QString) {
        crate::mem_trim::trim(&why.to_string());
    }

    pub fn trim_working_set(&self, why: &QString) {
        crate::mem_trim::trim_working_set(&why.to_string());
    }

    pub fn trim_working_set_if_grown(&self, why: &QString, grown_mb: f64) -> bool {
        crate::mem_trim::trim_working_set_if_grown(&why.to_string(), grown_mb)
    }

    pub fn ms_since_input(&self) -> f64 {
        crate::mem_trim::ms_since_input() as f64
    }

    pub fn heap_in_use_mb(&self) -> f64 {
        if !cfg!(feature = "test-harness") {
            return -1.0;
        }
        crate::mem_trim::heap_in_use_mb()
    }

    pub fn clock_us(&self) -> f64 {
        if !cfg!(feature = "test-harness") {
            return -1.0;
        }
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        START
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_secs_f64()
            * 1e6
    }

    pub fn perf_mark(&self, stage: &QString, took_ms: f64, count: i32) {
        crate::open_timing::mark(&stage.to_string(), took_ms, i64::from(count));
    }

    pub fn harness_masked_meeting(self: Pin<&mut Self>) -> QString {
        #[cfg(feature = "test-harness")]
        {
            QString::from(super::identity_mask_walk::stand_in(self).as_str())
        }
        #[cfg(not(feature = "test-harness"))]
        {
            let _ = self;
            QString::default()
        }
    }

    pub fn accounts_cmd_file(&self) -> QString {
        if !cfg!(feature = "test-harness") {
            return QString::default();
        }
        QString::from(
            std::env::var("OST_ACCOUNTS_CMD")
                .unwrap_or_default()
                .as_str(),
        )
    }

    pub fn web_storage_name(&self) -> QString {
        QString::from(web_storage_name().as_str())
    }

    pub fn token_storage_json(&self) -> QString {
        let opt_in = teams_cli::config::Config::load()
            .map(|c| c.allow_token_file)
            .unwrap_or(false);
        QString::from(
            json!({
                "storage": teams_cli::config::token_storage(),
                "optIn": opt_in,
                "forced": teams_cli::config::keyring_disabled(),
            })
            .to_string()
            .as_str(),
        )
    }

    pub fn set_allow_token_file(self: Pin<&mut Self>, on: bool) {
        if let Err(e) = teams_cli::config::set_allow_token_file(on) {
            tracing::warn!(
                "couldn't change where the sign-in is kept: {}",
                short_error(&e)
            );
        }
    }

    pub fn dismiss_status(mut self: Pin<&mut Self>) {
        if !self.rust().status_text.is_empty() {
            self.as_mut().set_status_text(QString::default());
        }
    }

    pub fn sign_out(mut self: Pin<&mut Self>) {
        // (Its address first: signing out clears it, and its org pin goes
        // with it below.)
        let upn = teams_cli::config::Config::load()
            .ok()
            .and_then(|c| c.identity().and_then(|i| i.upn.clone()));
        let _ = teams_cli::config::record_account(None);
        // As Teams: remove this presence endpoint before the tokens go
        // (the request needs them).
        let _ = runtime().block_on(async {
            tokio::time::timeout(
                std::time::Duration::from_secs(5),
                teams_cli::api::presence::delete_endpoint(
                    &teams_cli::auth::token_hosts::http_client(),
                ),
            )
            .await
        });
        if let Err(e) = teams_cli::auth::sign_out() {
            self.as_mut()
                .set_status_text(QString::from(short_error(&e).as_str()));
            return;
        }
        // The kept OneDrive and channel Files listings go with the account,
        // on disk too, on every way out below (TASK-0511).
        forget_kept_listings_everywhere();
        // So do the timelines kept on disk (TASK-0493).
        crate::timeline_cache::clear();
        // And the organization's backgrounds (TASK-0641).
        crate::video_effects::forget_tenant();
        // And the queued sends, drafts and answered chat requests, of the
        // first account too (its profile stays for the next sign-in).
        forget_signed_out_account_state(upn.as_deref());
        // The drafts in memory too, before the window leaves its chat
        // (below): its box's save then writes nothing (Codex on #870).
        chat::seal_signed_out_drafts();
        // (The kept chat list and group chats' names went with the sign-in:
        // teams_cli::auth::sign_out.)
        // Other accounts stay signed in, as Teams: this account's window
        // closes (an added account's profile is removed once it has; the
        // first account's web storage goes at its next start).
        let others = teams_cli::config::accounts()
            .into_iter()
            .any(|a| !a.upn.is_empty());
        if others {
            tracing::info!("signed out of this account; the others stay signed in");
            if teams_cli::config::profile().is_some() {
                REMOVE_PROFILE.store(true, std::sync::atomic::Ordering::SeqCst);
            } else if let Some(marker) = web_wipe_marker() {
                if let Some(dir) = marker.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = std::fs::write(&marker, b"");
            }
            quit_application();
            return;
        }
        // The embedded pages' cookies and site data go too: Qt WebEngine
        // can't delete a profile's storage while it is open, so OST
        // restarts (as Teams does after signing out) and removes it before
        // the web profile opens again; the next sign-in starts clean.
        if let Some(marker) = web_wipe_marker() {
            if let Some(dir) = marker.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            match std::fs::write(&marker, b"") {
                Ok(()) => {
                    RESTART.store(true, std::sync::atomic::Ordering::SeqCst);
                    tracing::info!("signed out; restarting to clear web storage");
                    quit_application();
                }
                Err(e) => tracing::warn!("couldn't note the web storage to clear: {e}"),
            }
        }
        self.as_mut().set_has_credentials(false);
        self.as_mut().set_signed_in(false);
        self.as_mut().set_user_name(QString::default());
        chat::set_chats_json(QString::from("[]"));
        chat::set_messages_json(QString::from("[]"));
        // No meeting's masking carries over to the next account (TASK-0642).
        identity_mask::forget();
        chat::set_messages_cached(false);
        // The messages kept from chats' last visits (shown again when one
        // reopens) go with the account.
        server_timelines().lock().unwrap().clear();
        pushed_messages().lock().unwrap().clear();
        kept_pages().lock().unwrap().clear();
        older_pages().lock().unwrap().clear();
        read_at_open().lock().unwrap().clear();
        chat::set_current_chat_id(QString::default());
        chat::set_current_chat_name(QString::default());
        CHAT.with(|mut c| {
            c.as_mut().rust_mut().unread.clear();
            c.as_mut().rust_mut().chats.clear();
        });
    }

    /// The push socket alongside the chat list's load (TASK-0944): asked
    /// at a signed-in start's first load, once the window's backends are
    /// made, so Trouter's check and connect run while the list is read, not
    /// after it's shown. What it brings before the list is shown waits in
    /// its subscription for start_push.
    pub(super) fn start_push_early(self: Pin<&mut Self>) {
        // (Not while the browser sign-in waits for its renewal: the socket
        // would fail and back off; start_push connects once the list is in.)
        if teams_cli::auth::browser_renewal_due() {
            return;
        }
        // (Once the event loop runs: the call domain, which Better Together
        // and the room remote answer through, is made with the window.)
        let _ = self.qt_thread().queue(|_| {
            if CALL.thread().is_none() {
                return;
            }
            if let Some(events) = start_push_socket() {
                tracing::info!("push channel: connecting alongside the chat list's load");
                *EARLY_PUSHES.lock().unwrap_or_else(|e| e.into_inner()) = Some(events);
            }
        });
    }

    /// React to pushed chat events once the chat list is shown: reload the
    /// open chat, mark others unread, and refresh the list order. The
    /// socket connects here if start_push_early didn't connect it.
    pub(super) fn start_push(mut self: Pin<&mut Self>) {
        static STARTED: AtomicBool = AtomicBool::new(false);
        if STARTED.swap(true, Ordering::SeqCst) {
            return;
        }
        // Started alongside the load: its pushes so far, then the rest.
        // (One that failed meanwhile, a sign-in the list's load renewed,
        // connects again now, not after its backoff.)
        let early = EARLY_PUSHES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        let mut events = match early {
            Some(events) => {
                teams_cli::trouter::reconnect_now();
                events
            }
            None => match start_push_socket() {
                Some(events) => events,
                // (Started early, but its subscription was taken: never.)
                None => teams_cli::event_hub::subscribe(),
            },
        };
        self.as_mut().load_recent_reactions();
        // The outbox: redraw the open chat whenever a send changes state, and
        // replay queued sends at startup and every 10 minutes (Teams'
        // OfflineActionsSyncStrategy); Trouter connects replay too (below).
        if let Some(qt) = CHAT.thread() {
            let mut changes = outbox().changes();
            runtime().spawn(async move {
                while changes.changed().await.is_ok() {
                    let _ = qt.queue(|mut this| this.as_mut().refresh_lies());
                }
            });
            runtime().spawn(async {
                loop {
                    outbox().replay();
                    tokio::time::sleep(api::outbox::REPLAY_INTERVAL).await;
                }
            });
        }
        // A new push address moves the calls' callbacks there (TASK-0914).
        if let Some(call) = CALL.thread() {
            start_links_update(call);
        }
        // A meeting chat that Teams' answer to a send, a join, a mention or
        // the menu's unmute unmuted or listed again: shown at once, as
        // Teams' own store has it (TASK-0894).
        if let Some(qt) = CHAT.thread() {
            let mut woken = api::meeting_wake::woken();
            runtime().spawn(async move {
                use tokio::sync::broadcast::error::RecvError;
                loop {
                    match woken.recv().await {
                        Ok(w) => {
                            let _ =
                                qt.queue(move |mut this| this.as_mut().show_woken_meeting_chat(&w));
                        }
                        Err(RecvError::Lagged(_)) => continue,
                        Err(RecvError::Closed) => return,
                    }
                }
            });
        }
        // The chat domain takes the chat pushes (the call domain the calls').
        let Some(qt) = CHAT.thread() else {
            return;
        };
        // Whose messages make nothing unread (yours, from another device).
        let me = self.rust().my_mri.clone().unwrap_or_default();
        runtime().spawn(async move {
            use teams_cli::event_hub::EventKind;
            use tokio::sync::broadcast::error::RecvError;
            loop {
                let ev = match events.recv().await {
                    Ok(ev) => ev,
                    Err(RecvError::Lagged(n)) => {
                        tracing::warn!("missed {n} push events; reloading");
                        // A missed call push can't leave the other-device
                        // banner stale (TASK-0910).
                        tracing::info!("calls on other devices read again: pushes were missed");
                        CALL.queue(|mut call| call.as_mut().other_device_calls_changed());
                        // (What answered 404 may exist now: a missed push
                        // can't say so; TASK-0916.)
                        teams_cli::api::missing::forget_all();
                        let _ = qt.queue(|mut this| {
                            this.as_mut().reload_messages();
                            this.as_mut().reload_chats_soon(true);
                        });
                        continue;
                    }
                    Err(RecvError::Closed) => return,
                };
                if ev.kind == EventKind::Connected {
                    // Teams replays its offline queue when Trouter connects.
                    outbox().replay();
                    // Connected again: a call push may have come while away,
                    // so the other-device banner reads the call store again
                    // (TASK-0910: no timer reads it any more).
                    tracing::info!("calls on other devices read again: the push channel connected");
                    CALL.queue(|mut call| call.as_mut().other_device_calls_changed());
                    continue;
                }
                // Pushes lost while away (TASK-0707): each flow read again
                // as Teams' Trouter listeners do on `trouter.message_loss`.
                if ev.kind == EventKind::MessageLoss {
                    // (Nor can a lost one: what was kept as missing is asked
                    // for again; TASK-0916.)
                    teams_cli::api::missing::forget_all();
                    // A call push may be among the lost ones: the other-device
                    // banner reads the call store again (TASK-0910).
                    tracing::info!("calls on other devices read again: pushes may have been lost");
                    CALL.queue(|mut call| call.as_mut().other_device_calls_changed());
                    let tags: Vec<String> = serde_json::from_str::<serde_json::Value>(&ev.json)
                        .ok()
                        .and_then(|v| v["tags"].as_array().cloned())
                        .unwrap_or_default()
                        .iter()
                        .filter_map(|t| t.as_str().map(str::to_string))
                        .collect();
                    // "messaging": the delta sync, and the chats it names
                    // as new read as their pushes would have been.
                    if tags.iter().any(|t| t == "messaging") {
                        runtime().spawn(resync_lost_chats());
                    }
                    // "": presence (TrouterPresenceListener).
                    if tags.iter().any(String::is_empty) {
                        super::chat::poll_presence_now();
                    }
                    // "tps": the tpsUpdate pushes, of which OST takes the
                    // calendar's: the calendar reloads as on its push.
                    if tags.iter().any(|t| t == "tps") {
                        teams_cli::event_hub::publish(EventKind::Calendar, "{}".to_string());
                    }
                    // "messagingsync" and "pinnedchannel": no Teams listener
                    // reads anything again for them (Teams' worker bundles,
                    // 2026-12-15); they're only acknowledged.
                    continue;
                }
                if ev.kind == EventKind::Call {
                    if let Some(call) = CALL.thread() {
                        on_call_event(&call, &ev.json).await;
                    }
                    continue;
                }
                if ev.kind == EventKind::Presence {
                    // Pushed presence (yours, and the people you follow).
                    let list =
                        api::presence::parse_push(&ev.json, api::presence::signed_in_personal());
                    if !list.is_empty() {
                        let _ = qt.queue(move |mut this| this.as_mut().apply_presences(list, true));
                    }
                    continue;
                }
                if matches!(ev.kind, EventKind::BetterTogether | EventKind::RoomRemote) {
                    continue;
                }
                // A message read back after a message loss (TASK-0707) is
                // history, not news: it notifies nothing, and whether its
                // chat is unread is read back from the chat's read horizon
                // (it may have been read on another device meanwhile). One
                // read back for a sign-in that has ended since is dropped:
                // nothing of it is kept after the sign-out (Codex on #486).
                let recovered_in = api::messages::recovered_push_session(&ev.json);
                if recovered_in.is_some_and(|s| s != teams_cli::auth::session()) {
                    continue;
                }
                let recovered = recovered_in.is_some();
                // (parsed once for everything read from it below)
                let push = teams_cli::event_hub::ChatPush::parse(&ev.json);
                // A call started or ended in one of our chats: maybe on
                // another device of ours (the banner).
                if push.call_activity() {
                    CALL.queue(|mut call| call.as_mut().other_device_calls_changed());
                }
                for m in push.message_events().into_iter().filter(|_| !recovered) {
                    let qt2 = qt.clone();
                    let _ = qt.queue(move |mut this| {
                        this.as_mut().typer_posted(&m);
                        this.as_mut().maybe_chat_bubble(&m);
                        this.as_mut().maybe_notify(m, qt2)
                    });
                }
                for t in push.typing_events() {
                    let _ = qt.queue(move |mut this| this.as_mut().on_typing(t));
                }
                // (Suggested replies a conversation update carried: the
                // open chat's shown from it, with no read; TASK-0879.)
                for (id, set) in push.suggested_replies() {
                    let _ = qt
                        .queue(move |mut this| this.as_mut().on_pushed_suggested_replies(id, set));
                }
                // A personal account's Activity thread, first named by the
                // push that makes it.
                for id in push.notification_streams() {
                    api::activity::note_personal_stream(&id);
                }
                let ids = push.conversation_ids();
                if ids.is_empty() {
                    continue;
                }
                // A group chat made for you holds only its AddMember, which
                // the chat service's lists leave out: kept, so it still
                // reads unread after a restart, as in Teams (TASK-0707).
                // (For the sign-in it came in, or the read-back's: not one
                // that has ended since it was published.)
                for (id, m) in push.quiet_messages() {
                    let session = recovered_in.unwrap_or(ev.session);
                    api::quiet_chats::note_pushed_in(&id, &m, &me, session);
                }
                let unread = if recovered {
                    // (Its check reads past the latest hundred chats.)
                    if let Ok(mut s) = unread_check_beyond_latest().lock() {
                        s.extend(ids.iter().cloned());
                    }
                    Vec::new()
                } else {
                    push.unread_conversation_ids(&me)
                };
                tracing::info!(chats = ids.len(), new = unread.len(), "chat push");
                // (Its new messages for the list's rows, files too, and the
                // edits, deletes and reactions rows settle from: TASK-0882.)
                let rows: Vec<_> = push
                    .row_messages()
                    .into_iter()
                    .filter(|w| !w.messages.is_empty())
                    .collect();
                let edits = push.message_changes();
                let arrived = std::time::Instant::now();
                // (What it changed of each conversation: whether the chat
                // list needs a read, TASK-0849.)
                let changes = push.list_changes();
                let horizons = push.conversation_horizons();
                // (What it says of each chat's messages: the open chat's are
                // applied in place, TASK-0849.)
                let events = push.chat_events();
                let _ = qt.queue(move |mut this| {
                    this.as_mut().on_chat_push(
                        ids,
                        unread,
                        (events, rows, edits),
                        changes,
                        horizons,
                        arrived,
                    )
                });
            }
        });
    }

    /// Once signed in: run as a Teams Rooms device when the account is a
    /// room's (`room_host::wanted`): the beacon, the auto-join check and
    /// the front-of-room home.
    pub(super) fn start_room_mode(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let license = match TeamsClient::new().await {
                Ok(c) => api::ecs::license(&c).await,
                Err(_) => None,
            };
            if !crate::room_host::wanted(license.as_ref()) {
                return;
            }
            let config = teams_cli::config::Config::load().ok();
            let Some((oid, me)) = config
                .as_ref()
                .and_then(|c| c.object_id().zip(c.self_mri()))
            else {
                return;
            };
            let tenant = config
                .as_ref()
                .and_then(|c| c.tenant_id())
                .unwrap_or_default();
            let name = config.and_then(|c| c.display_name()).unwrap_or_default();
            let (mri, qr_name, qr_qt) = (me, name.clone(), qt.clone());
            crate::room_host::start(oid, move |salt| {
                let rows = crate::room_host::qr_rows(&crate::room_host::qr_link(
                    &mri, &tenant, salt, &qr_name,
                ));
                let _ = qr_qt
                    .queue(move |mut this| this.as_mut().set_room_qr(QString::from(rows.as_str())));
            });
            let _ = qt.queue(move |mut this| {
                this.as_mut().set_room_name(QString::from(name.as_str()));
                this.as_mut().set_room_mode(true);
            });
        });
    }

    pub fn random_token(&self) -> QString {
        QString::from(random_token_string().as_str())
    }

    pub fn render_clip(self: Pin<&mut Self>, spec_json: &QString) {
        let spec: serde_json::Value =
            serde_json::from_str(&spec_json.to_string()).unwrap_or_default();
        let qt = self.qt_thread();
        // Which clip this is (its first recording), told back with the
        // result: several boxes' clips can render at once.
        let source = spec["segments"][0]["path"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let out = self
            .recorder_file(&QString::from(
                format!("clip-{}.mp4", teams_cli::clock::now_ms()).as_str(),
            ))
            .to_string();
        runtime().spawn_blocking(move || {
            let result = (|| {
                let local = crate::link_gate::file_url_to_path_string;
                let segments: Vec<api::video_clips::Segment> = spec["segments"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|s| {
                        Some(api::video_clips::Segment {
                            path: local(s["path"].as_str()?),
                            start_ms: s["start_ms"].as_f64()?.max(0.0) as u64,
                            end_ms: s["end_ms"].as_f64()?.max(0.0) as u64,
                        })
                    })
                    .collect();
                anyhow::ensure!(!segments.is_empty(), "Nothing to render");
                let music = spec["music"]["path"]
                    .as_str()
                    .map(|p| api::video_clips::Music {
                        path: local(p),
                        level: spec["music"]["level"].as_f64().unwrap_or(0.15),
                    });
                let graph = api::video_clips::edit_graph(&segments, music.as_ref(), 1280, 720);
                crate::clip_edit::render(&graph, &out, 1280, 720)?;
                teams_cli::private_fs::make_private(std::path::Path::new(&out));
                let duration: u64 = segments
                    .iter()
                    .map(|s| s.end_ms.saturating_sub(s.start_ms))
                    .sum();
                anyhow::Ok(json!({ "path": format!("file://{out}"), "duration": duration }))
            })();
            let mut v = result.unwrap_or_else(|e| json!({ "error": short_error(&e) }));
            v["source"] = source.into();
            let v = v.to_string();
            let _ =
                qt.queue(move |mut this| this.as_mut().clip_rendered(QString::from(v.as_str())));
        });
    }

    pub fn video_frame_stats(&self, key: &QString) -> QString {
        let Some(f) = teams_cli::calling::frames::latest(&key.to_string()) else {
            return QString::default();
        };
        // Every 97th byte is enough to tell two pictures apart.
        let sum = f
            .rgba()
            .iter()
            .step_by(97)
            .fold(0u64, |a, &b| a.wrapping_mul(31).wrapping_add(u64::from(b)));
        QString::from(
            serde_json::json!({ "seq": f.seq, "width": f.width, "height": f.height, "sum": sum })
                .to_string()
                .as_str(),
        )
    }

    pub fn save_video_frame(&self, key: &QString, path: &QString) -> bool {
        // A test harness helper (it writes where it is told).
        if !cfg!(feature = "test-harness") {
            return false;
        }
        let Some(f) = teams_cli::calling::frames::latest(&key.to_string()) else {
            return false;
        };
        // A quarter-size picture, written off the GUI thread: test runs save
        // several a second during a call without loading the machine.
        let path = path.to_string();
        std::thread::spawn(move || {
            let rgba = f.rgba();
            if rgba.len() < f.width as usize * f.height as usize * 4 {
                return;
            }
            let (w, h) = ((f.width / 4).max(1), (f.height / 4).max(1));
            let mut small = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                let row = ((y * 4) * f.width) as usize * 4;
                for x in 0..w {
                    let i = row + (x * 4) as usize * 4;
                    small.extend_from_slice(&rgba[i..i + 4]);
                }
            }
            let write = || -> anyhow::Result<()> {
                let file = std::fs::File::create(&path)?;
                let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                enc.set_compression(png::Compression::Fast);
                enc.write_header()?.write_image_data(&small)?;
                Ok(())
            };
            if let Err(e) = write() {
                tracing::warn!("saving a video frame failed: {e}");
            }
        });
        true
    }

    pub fn time_zone_name(self: Pin<&mut Self>) -> QString {
        QString::from(system_time_zone().as_str())
    }

    pub fn set_green_screen_picking(self: Pin<&mut Self>, on: bool) {
        ost_vfx::set_picking(on);
    }

    pub fn preview_color_at(self: Pin<&mut Self>, fx: f64, fy: f64) -> QString {
        QString::from(
            crate::video_effects::preview_colour_at(fx, fy)
                .map(crate::video_effects::hex)
                .unwrap_or_default()
                .as_str(),
        )
    }

    pub fn green_screen_detected(self: Pin<&mut Self>) -> QString {
        QString::from(
            ost_vfx::detected_backdrop()
                .map(crate::video_effects::hex)
                .unwrap_or_default()
                .as_str(),
        )
    }

    pub fn hubble_search(self: Pin<&mut Self>, tag: &QString, searches_json: &QString) {
        let tag = tag.to_string();
        let list: Vec<serde_json::Value> =
            serde_json::from_str(&searches_json.to_string()).unwrap_or_default();
        let searches: Vec<api::hubble::Search> = list
            .iter()
            .map(|s| api::hubble::Search {
                query: s["query"].as_str().unwrap_or_default().to_string(),
                pivot: match s["pivot"].as_str().unwrap_or_default() {
                    "videos" => api::hubble::STOCK_VIDEOS,
                    "stickers" => api::hubble::EMOJI,
                    _ => api::hubble::STOCK_IMAGES,
                }
                .to_string(),
                category: s["category"].as_str().map(str::to_string),
                page_size: s["pageSize"].as_u64().unwrap_or(50).clamp(1, 50) as u32,
                page_offset: s["pageOffset"].as_u64().unwrap_or(0) as u32,
            })
            .collect();
        let qt = self.qt_thread();
        let lang = app_locale().to_lowercase();
        runtime().spawn(async move {
            let results = match api::hubble::search(&searches, &lang).await {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!("hubble: {}", short_error(&e));
                    vec![Vec::new(); searches.len()]
                }
            };
            let v = serde_json::to_string(&results).unwrap_or_else(|_| "[]".into());
            let _ = qt.queue(move |mut this| {
                this.as_mut()
                    .hubble_results(QString::from(tag.as_str()), QString::from(v.as_str()))
            });
        });
    }

    pub fn load_ddv(self: Pin<&mut Self>) {
        let mut v = serde_json::to_value(api::ddv::state()).unwrap_or_else(|_| json!({}));
        v["events"] = json!(api::ddv::events());
        calling::set_ddv_json(QString::from(v.to_string().as_str()));
    }

    pub fn set_ddv_enabled(mut self: Pin<&mut Self>, on: bool) {
        api::ddv::set_enabled(on);
        self.as_mut().load_ddv();
    }

    pub fn connect_ddv(self: Pin<&mut Self>, connection: &QString) {
        let conn = connection.to_string();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let _ = api::ddv::connect(&conn).await;
            let _ = qt.queue(|mut this| this.as_mut().load_ddv());
        });
        // Teams shows "Attempting to establish connection..." meanwhile.
        let mut v = serde_json::to_value(api::ddv::state()).unwrap_or_else(|_| json!({}));
        v["state"] = json!("connecting");
        v["connectionString"] = json!(connection.to_string().trim());
        calling::set_ddv_json(QString::from(v.to_string().as_str()));
    }

    pub fn remove_my_other_devices(self: Pin<&mut Self>) {
        runtime().spawn(async move {
            match outgoing_request(|call| call.remove_my_other_devices_request()).await {
                Some(Ok(())) => tracing::info!("transferred: our other devices leave the call"),
                Some(Err(e)) => tracing::warn!("transfer to this device: {}", short_error(&e)),
                None => tracing::info!("transfer to this device: not in a call"),
            }
        });
    }

    pub fn update_tray(
        self: Pin<&mut Self>,
        kind: &QString,
        status_label: &QString,
        name_line: &QString,
    ) {
        let (kind, label, name) = (
            kind.to_string(),
            status_label.to_string(),
            name_line.to_string(),
        );
        static TRAY: std::sync::OnceLock<
            tokio::sync::OnceCell<Option<ksni::Handle<crate::tray::OstTray>>>,
        > = std::sync::OnceLock::new();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let cell = TRAY.get_or_init(tokio::sync::OnceCell::new);
            let handle = cell
                .get_or_init(|| async {
                    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                    let handle = crate::tray::spawn(crate::tray::OstTray::new(tx)).await;
                    // (No tray host: closing the window quits instead.)
                    let missing = handle.is_none();
                    let _ = qt.queue(move |this| this.set_tray_missing(missing));
                    // The tray's requests, done on the Qt thread.
                    tokio::spawn(async move {
                        while let Some(action) = rx.recv().await {
                            let _ = qt.queue(move |mut this| match action {
                                crate::tray::Action::Show => this.as_mut().tray_show(),
                                crate::tray::Action::Quit => this.as_mut().tray_quit(),
                                crate::tray::Action::CollectSupportFiles => {
                                    this.collect_support_files()
                                }
                                crate::tray::Action::Status(key) => {
                                    this.as_mut().set_my_status(&QString::from(key))
                                }
                            });
                        }
                    });
                    handle
                })
                .await;
            if let Some(h) = handle {
                h.update(|t| {
                    t.kind = kind;
                    t.status_label = label;
                    t.name_line = name;
                })
                .await;
            }
        });
    }

    /// Teams 26304's status-note editor (async-entry `rC`, TASK-0439):
    /// "@" alone asks its top-N people (`zeroStateSuggestions`), anything
    /// longer its people search with the query as typed, "@" included
    /// (`searchPeoplePickerSuggestionsInSubstrate`, the statusNote
    /// scenario: middle-tier searchV2 `source=statusNote`).
    pub fn note_mention_people(mut self: Pin<&mut Self>, query: &QString) {
        let q = query.to_string();
        let generation = self.rust().note_people_generation + 1;
        self.as_mut().rust_mut().note_people_generation = generation;
        let (my_mail, my_name) = (
            self.rust().user_mail.to_string(),
            self.rust().user_name.to_string(),
        );
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let people: Vec<serde_json::Value> = if client.is_personal() {
                    // (A personal account's note searches the directory
                    // from two characters, as before.)
                    let term = q.trim_start_matches(['@', '\u{FF20}']).trim().to_string();
                    if term.chars().count() < 2 {
                        Vec::new()
                    } else {
                        api::directory::search_directory(&client, &term, true)
                            .await?
                            .into_iter()
                            .map(|p| json!({ "mri": teams_cli::identity::work_user_mri(&p.id), "name": p.name, "mail": p.mail }))
                            .collect()
                    }
                } else if q == "@" || q == "\u{FF20}" {
                    let me = client.object_id().unwrap_or_default();
                    api::search::zero_state_mentions(&me, &my_mail, &my_name)
                        .await?
                        .into_iter()
                        .map(|p| json!({ "mri": teams_cli::identity::work_user_mri(p["oid"].as_str().unwrap_or_default()), "name": p["name"], "mail": p["mail"] }))
                        .collect()
                } else {
                    api::contacts::status_note_people(&client, &q)
                        .await?
                        .into_iter()
                        .map(|c| json!({ "mri": c.mri, "name": c.name, "mail": c.mail }))
                        .collect()
                };
                anyhow::Ok(people)
            }
            .await;
            let _ = qt.queue(move |mut this| {
                // A newer query has been typed since.
                if this.rust().note_people_generation != generation {
                    return;
                }
                let people = match result {
                    Ok(p) => p,
                    Err(e) => {
                        tracing::warn!("status note people failed: {}", short_error(&e));
                        Vec::new()
                    }
                };
                let v = json!({ "query": q, "people": people });
                this.as_mut()
                    .set_note_people_json(QString::from(v.to_string().as_str()));
            });
        });
    }

    pub fn refresh(mut self: Pin<&mut Self>) {
        // (Also at start: an account signed in before the policy came is
        // refused now, before anything is read.)
        if self.as_mut().refuse_by_policy() {
            return;
        }
        self.as_mut().set_busy(true);
        self.as_mut().set_status_text(QString::from(tr("Loading…")));
        // The chat list as last shown, until the overview's is in.
        if CHAT.with(|c| c.rust().chats.is_empty()).unwrap_or(true)
            && let Some(path) = kept_chat_list_path()
            && let Some(me) = config_self_mri()
            && let Some(kept) = read_kept_chat_list(&path, &me)
        {
            chat::set_chats_json(QString::from(kept.as_str()));
        }
        // The push socket connects while the list is read (TASK-0944).
        if teams_cli::auth::has_credentials() {
            self.as_mut().start_push_early();
        }
        let qt = self.qt_thread();
        // The start's first load, begun before the window was made
        // (prefetch_overview), when there is one.
        let prefetched = OVERVIEW_PREFETCH
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        runtime().spawn(async move {
            let started = std::time::Instant::now();
            let result = match prefetched {
                Some(load) => load
                    .await
                    .unwrap_or_else(|e| Err(anyhow::anyhow!("overview load: {e}"))),
                None => load_overview().await,
            };
            tracing::info!(
                ok = result.is_ok(),
                read_ms = started.elapsed().as_millis() as u64,
                "overview loaded"
            );
            // Your End-to-end encrypted calls setting (Teams reads it at
            // start): 1:1 calls ask for E2EE while it is on.
            runtime().spawn(async {
                if let Ok(client) = TeamsClient::new().await
                    && let Ok(on) = api::preferences::e2ee_calls_enabled(&client).await
                {
                    tracing::info!(on, "end-to-end encrypted calls setting");
                    teams_cli::calling::webrtc_audio::set_prefer_e2ee(on);
                }
            });
            if let Err(e) = &result {
                tracing::warn!("overview failed: {}", short_error(e));
            }
            let _ = qt.queue(move |mut this| {
                this.as_mut().set_busy(false);
                match result {
                    Ok((name, chats)) => {
                        this.as_mut().rust_mut().reload_after_renewal = false;
                        this.as_mut().rust_mut().renewed_after_refusal = false;
                        // Signed out meanwhile (the start's silent renewal
                        // found the browser session ended, or the user
                        // signed out): this load is of no use any more.
                        if !this.rust().has_credentials {
                            tracing::info!("overview dropped: signed out while it read");
                            return;
                        }
                        this.as_mut().set_signed_in(true);
                        chat::unseal_drafts_signed_in();
                        chat::set_chats_failed(false);
                        // (Untitled chats a throttle left unnamed: named by
                        // a later list read, TASK-0868.)
                        if api::chat_names_left() {
                            CHAT.with(|c| c.reload_chats_soon(false));
                        }
                        let personal = teams_cli::config::Config::load()
                            .ok()
                            .and_then(|c| c.identity().map(|i| i.is_personal()))
                            .unwrap_or(false);
                        this.as_mut().set_personal_account(personal);
                        this.as_mut().load_meeting_limits();
                        this.as_mut().set_user_name(QString::from(name.as_str()));
                        this.as_mut().load_profile();
                        this.as_mut().load_engagement();
                        // Your read receipts setting, as Teams reads it at
                        // start: on every signed-in start, so also after a
                        // sign-in from a signed-out start (the one asked
                        // before it failed, TASK-0685).
                        SETTINGS_BACKEND.with(|s| s.load_read_receipts());
                        let cfg = teams_cli::config::Config::load().ok();
                        // This device's accounts (Teams' Accounts and orgs).
                        if let Some(c) = &cfg
                            && let Some(upn) = c.user_principal_name()
                        {
                            let me = teams_cli::config::profile().unwrap_or_default();
                            let org = teams_cli::config::accounts()
                                .into_iter()
                                .find(|a| a.profile == me)
                                .map(|a| a.org)
                                .unwrap_or_default();
                            let _ = teams_cli::config::record_account(Some(
                                teams_cli::config::Account {
                                    upn,
                                    name: c.display_name().unwrap_or_default(),
                                    object_id: c.object_id().unwrap_or_default(),
                                    org,
                                    kind: c.identity().map(|i| i.kind).unwrap_or_default(),
                                    ..Default::default()
                                },
                            ));
                        }
                        let oid = cfg
                            .as_ref()
                            .and_then(|c| c.object_id())
                            .unwrap_or_default()
                            .to_ascii_lowercase();
                        this.as_mut().set_user_oid(QString::from(oid.as_str()));
                        this.as_mut().rust_mut().my_mri = cfg
                            .and_then(|c| c.self_mri())
                            .map(|m| m.to_ascii_lowercase());
                        let mri = this.rust().my_mri.clone().unwrap_or_default();
                        this.as_mut().set_user_mri(QString::from(mri.as_str()));
                        // (Its copy for code off the Qt thread.)
                        *crate::backend::USER_MRI_ANY_THREAD
                            .lock()
                            .unwrap_or_else(|e| e.into_inner()) = mri.clone();
                        let shown = std::time::Instant::now();
                        CHAT.with(|mut c| {
                            c.as_mut().rust_mut().chats = chats;
                            c.as_mut().publish_chats();
                        });
                        tracing::info!(
                            publish_ms = shown.elapsed().as_millis() as u64,
                            "chat list shown"
                        );
                        this.as_mut().set_status_text(QString::default());
                        this.as_mut().start_push();
                        this.as_mut().start_room_mode();
                        CHAT.with(|mut c| {
                            c.as_mut().start_presence();
                            c.as_mut().load_server_unread();
                            c.as_mut().load_teams();
                            c.as_mut().folders_load();
                            c.as_mut().load_activity();
                        });
                        // Teams' jump list "Up next": today's meetings in
                        // the launcher's actions.
                        runtime().spawn(crate::launcher_badge::keep_up_next());
                        // Teams' live settings (ECS), as Teams loads them
                        // at start.
                        runtime().spawn(async {
                            let r = async {
                                let client = TeamsClient::new().await?;
                                api::ecs::load(&client, &cache_base()).await
                            }
                            .await;
                            match r {
                                Ok(()) => {
                                    tracing::info!(
                                        "ECS settings loaded (ring {})",
                                        api::ecs::segment("TeamsRing").unwrap_or_default()
                                    );
                                    // What it makes the organization enforce
                                    // on your background (TASK-0641).
                                    crate::video_effects::ecs_loaded();
                                    // Settings' Meetings card follows the
                                    // RSVP flags (TASK-0931).
                                    super::settings::rsvp_flags_loaded();
                                    // Settings' bindings on ECS read it
                                    // again (Settings > General's window
                                    // cards on a first sign-in, TASK-0675).
                                    super::settings::ecs_loaded();
                                    // The chat list again when its meeting
                                    // chats' RSVP flags were decided
                                    // without these (a first sign-in, or
                                    // a change since the kept reply: Codex
                                    // on #823).
                                    if api::rsvp_settings_changed_since_list()
                                        && let Some(qt) = QT_THREAD.get()
                                    {
                                        tracing::info!(
                                            "RSVP flags changed with ECS: the chat list again"
                                        );
                                        let _ = qt.queue(|_| {
                                            CHAT.with(|c| c.reload_chats());
                                        });
                                    }
                                }
                                Err(e) => tracing::warn!("ECS settings: {}", short_error(&e)),
                            }
                            // Write with Copilot needs the licence and the
                            // settings.
                            if let Ok(client) = TeamsClient::new().await {
                                if let Some(t) = client.tenant_id() {
                                    let _ = TENANT_ID.set(t.to_string());
                                }
                                let license = api::ecs::license(&client).await;
                                let state = compose_copilot_state(license.as_ref()).to_string();
                                tracing::info!("compose Copilot: {state}");
                                if let Some(qt) = QT_THREAD.get() {
                                    let _ = qt.queue(move |_| {
                                        chat::set_compose_copilot_json(QString::from(
                                            state.as_str(),
                                        ))
                                    });
                                }
                            }
                            // The apps that unfurl links (app link cards).
                            let r = async {
                                let client = TeamsClient::new().await?;
                                api::link_unfurl::load_index(&client, &cache_base()).await
                            }
                            .await;
                            if let Err(e) = r {
                                tracing::warn!("app link index: {}", short_error(&e));
                            }
                        });
                    }
                    Err(e) => {
                        // The browser sign-in's renewal is under way (its
                        // tokens may be what this lacked): it loads again
                        // once it's in; or it came in while this read.
                        if this.rust().renewal.under_way() {
                            tracing::info!("overview waits for the sign-in renewal");
                            return;
                        }
                        if std::mem::take(&mut this.as_mut().rust_mut().reload_after_renewal) {
                            this.as_mut().refresh();
                            return;
                        }
                        // A browser sign-in's refresh token refused (it
                        // ended, or Azure AD wants an interaction): first a
                        // silent sign-in in the web view with the Microsoft
                        // session, as MSAL.js falls back to its hidden frame
                        // (TASK-0492); the sign-in page only if that needs
                        // the user.
                        if teams_cli::auth::spa::needs_renewal(&e)
                            && teams_cli::auth::browser_session().is_some()
                            && !std::mem::replace(
                                &mut this.as_mut().rust_mut().renewed_after_refusal,
                                true,
                            )
                        {
                            tracing::info!(
                                "the refresh token was refused: renewing the sign-in silently"
                            );
                            this.as_mut().rust_mut().renew_refused = true;
                            this.as_mut().renew_sign_in();
                            this.as_mut().rust_mut().renew_refused = false;
                            if this.rust().renewal.under_way() {
                                return;
                            }
                        }
                        this.as_mut().set_signed_in(false);
                        // A personal account's ended 24-hour session (its
                        // refresh token refused): Microsoft's sign-in page
                        // again, as Teams on the web for personal use asks.
                        // A work account's too: the refused refresh signed
                        // the profile out (TASK-0471).
                        if teams_cli::auth::spa::needs_renewal(&e)
                            && (teams_cli::auth::personal_session()
                                || !teams_cli::auth::has_credentials())
                        {
                            tracing::info!("the account's session ended: signing in again");
                            this.as_mut().set_has_credentials(false);
                            // (The list kept from the last run isn't shown
                            // behind the sign-in: it may be another account's
                            // next.)
                            if CHAT.with(|c| c.rust().chats.is_empty()).unwrap_or(true) {
                                chat::set_chats_json(QString::from("[]"));
                            }
                            this.as_mut().begin_sign_in();
                            return;
                        }
                        this.as_mut()
                            .set_status_text(QString::from(short_error(&e).as_str()));
                        // Nothing to show (no list kept from the last run):
                        // Teams' "We ran into a problem getting your chats
                        // and channels." with Retry, which loads again.
                        if CHAT.with(|c| c.rust().chats.is_empty()).unwrap_or(true) {
                            chat::set_chats_failed(true);
                        }
                    }
                }
            });
        });
    }

    pub fn feedback_issue_url(self: Pin<&mut Self>, report_json: &QString) -> QString {
        // Feedback turned off by the organization's policy: no report is
        // written and no form opens.
        if !teams_cli::policy::current().feedback_allowed() {
            return QString::default();
        }
        let text = report_json.to_string();
        let mut report: teams_cli::feedback::Report =
            serde_json::from_str(&text).unwrap_or_default();
        let v = serde_json::from_str::<serde_json::Value>(&text).unwrap_or_default();
        let dir = v["dir"]
            .as_str()
            .map(std::path::PathBuf::from)
            .filter(|d| is_feedback_dir(d));
        // Copy text and open a blank form: GitHub gets nothing typed until
        // the reporter pastes it and submits.
        let blank = v["blank"].as_bool().unwrap_or(false);
        // The report goes to GitHub in English, whatever the app language:
        // where it was sent from, as OST's English.
        report.area = teams_cli::i18n::english(&report.area);
        report.context = teams_cli::i18n::english(&report.context);
        let logs = if report.share_logs {
            // Only the log's end is read (a long session's log is big, and
            // this runs on the GUI thread).
            teams_cli::feedback::read_tail(&crate::log_path(), teams_cli::feedback::LOG_TAIL_BYTES)
                .map(|l| teams_cli::feedback::masked_tail(&l, 400))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let version = format!("OST desktop {}", env!("CARGO_PKG_VERSION"));
        let details = teams_cli::feedback::details_text(
            &report,
            &version,
            &teams_cli::feedback::os_name(),
            &logs,
        );
        let saved = dir.as_ref().is_some_and(|d| {
            save_feedback_details(d, &details)
                .inspect_err(|e| tracing::warn!("saving the report details failed: {e}"))
                .is_ok()
        });
        let url = if blank {
            teams_cli::feedback::blank_issue_url(&report)
        } else {
            teams_cli::feedback::issue_url(&report)
        };
        // The diagnostic data a report carries (View Diagnostic Data).
        api::ddv::record(
            "Ost.Feedback.Report",
            json!({
                "kind": report.kind, "area": report.area, "version": version, "os": teams_cli::feedback::os_name(),
                "logsSavedForReview": saved && !logs.is_empty(), "contact": report.contact, "files": report.files.len(),
                "destination": teams_cli::feedback::repo(), "url": url, "prefilled": !blank,
            }),
        );
        if blank {
            if let Ok(t) = std::ffi::CString::new(report.text.as_str()) {
                // SAFETY: NUL-terminated strings, copied by Qt before
                // returning.
                unsafe { ost_set_clipboard(t.as_ptr(), c"".as_ptr()) };
            }
            return QString::from(url.as_str());
        }
        // GitHub takes pictures by paste: the first one goes on the clipboard.
        let picture = report.files.iter().find(|f| {
            let f = f.to_ascii_lowercase();
            [".png", ".jpg", ".jpeg", ".gif", ".bmp", ".webp"]
                .iter()
                .any(|e| f.ends_with(e))
        });
        if let Some(Ok(p)) = picture.map(|p| std::ffi::CString::new(p.as_str())) {
            // SAFETY: a NUL-terminated path, read by Qt before returning.
            unsafe { ost_set_clipboard_image(p.as_ptr()) };
        }
        QString::from(url.as_str())
    }

    pub fn feedback_issue_title(&self, report_json: &QString) -> QString {
        let report: teams_cli::feedback::Report =
            serde_json::from_str(&report_json.to_string()).unwrap_or_default();
        QString::from(teams_cli::feedback::title(&report).as_str())
    }

    pub fn duration_text(&self, kind: &QString, seconds: i64) -> QString {
        QString::from(api::messages::duration_text(&kind.to_string(), seconds).as_str())
    }

    pub fn english_text(&self, text: &QString) -> QString {
        QString::from(teams_cli::i18n::english(&text.to_string()).as_str())
    }

    pub fn feedback_repo(&self) -> QString {
        QString::from(teams_cli::feedback::repo())
    }

    pub fn smart_reply_feedback_categories(&self, kinds_json: &QString) -> QString {
        let kinds: Vec<String> = serde_json::from_str(&kinds_json.to_string()).unwrap_or_default();
        QString::from(
            serde_json::to_string(&api::smart_replies::feedback_categories(&kinds))
                .unwrap_or_else(|_| "[]".into())
                .as_str(),
        )
    }

    pub fn smart_reply_feedback_url(&self, json: &QString) -> QString {
        // Feedback turned off by the organization's policy: no report.
        if !teams_cli::policy::current().feedback_allowed() {
            return QString::default();
        }
        let v: serde_json::Value = serde_json::from_str(&json.to_string()).unwrap_or_default();
        let list = |k: &str| -> Vec<String> {
            v[k].as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        };
        let suggestions = list("suggestions");
        let last = v["last_message"].as_str().unwrap_or_default().to_string();
        let attach = v["attach"].as_bool().unwrap_or(false);
        let report = api::smart_replies::feedback_report(
            &list("categories"),
            v["comment"].as_str().unwrap_or_default(),
            &list("kinds"),
            attach.then_some((suggestions.as_slice(), last.as_str())),
        );
        let version = format!("OST desktop {}", env!("CARGO_PKG_VERSION"));
        let url = teams_cli::feedback::issue_url(&report);
        let details = teams_cli::feedback::details_text(
            &report,
            &version,
            &teams_cli::feedback::os_name(),
            "",
        );
        let folder = new_feedback_dir()
            .and_then(|dir| {
                save_feedback_details(&dir, &details)
                    .inspect_err(|e| tracing::warn!("saving the feedback details failed: {e}"))
                    .ok()
                    .map(|_| dir.display().to_string())
            })
            .unwrap_or_default();
        api::ddv::record(
            "Ost.Feedback.SuggestedReplies",
            json!({
                "categories": list("categories"), "kinds": list("kinds"), "messageSavedForReview": attach,
                "version": version, "os": teams_cli::feedback::os_name(), "destination": teams_cli::feedback::repo(), "url": url,
            }),
        );
        QString::from(json!({ "url": url, "folder": folder }).to_string().as_str())
    }

    pub fn feedback_link(&self, which: &QString) -> QString {
        let url = match which.to_string().as_str() {
            "ideas" => teams_cli::feedback::ideas_url(),
            "privacy" => teams_cli::feedback::privacy_url(""),
            "privacy-feedback" => teams_cli::feedback::privacy_url("feedback"),
            "docs" => teams_cli::feedback::docs_url(),
            _ => teams_cli::feedback::repo_url(),
        };
        QString::from(url.as_str())
    }

    pub fn request_feedback(
        self: Pin<&mut Self>,
        kind: &QString,
        area: &QString,
        context: &QString,
    ) {
        self.feedback_requested(kind.clone(), area.clone(), context.clone());
    }

    pub fn help_library(&self) -> QString {
        let lib = teams_cli::help::library(crate::help_bundle::FILES);
        QString::from(
            serde_json::to_string(&lib)
                .unwrap_or_else(|_| "[]".into())
                .as_str(),
        )
    }

    pub fn help_search(&self, query: &QString) -> QString {
        let lib = teams_cli::help::library(crate::help_bundle::FILES);
        let found = teams_cli::help::search(&lib, &query.to_string());
        QString::from(
            serde_json::to_string(&found)
                .unwrap_or_else(|_| "[]".into())
                .as_str(),
        )
    }

    pub fn feedback_dir(&self) -> QString {
        // (Empty when no owner-only folder can be made: the form then
        // keeps nothing on the device.)
        QString::from(
            new_feedback_dir()
                .map(|d| d.display().to_string())
                .unwrap_or_default()
                .as_str(),
        )
    }

    pub fn file_size(&self, path: &QString) -> i64 {
        // (A path or a file URL, review M3a.)
        std::fs::metadata(crate::link_gate::file_url_to_path(&path.to_string()))
            .map(|m| m.len() as i64)
            .unwrap_or(-1)
    }

    pub fn copy_text(mut self: Pin<&mut Self>, text: &QString) {
        if let Ok(t) = std::ffi::CString::new(text.to_string()) {
            // SAFETY: a NUL-terminated string (and an empty one), copied by
            // Qt before returning.
            unsafe { ost_set_clipboard(t.as_ptr(), c"".as_ptr()) };
            self.as_mut().toast(&tr("Copied to clipboard"), "success");
        }
    }

    pub fn copy_picture(mut self: Pin<&mut Self>, path: &QString) {
        // Only a file in OST's own cache (as the file system resolves it).
        let Some(file) = file_inside(&path.to_string(), Some(cache_base())) else {
            return;
        };
        let Ok(p) = std::ffi::CString::new(file.to_string_lossy().as_bytes()) else {
            return;
        };
        // SAFETY: a NUL-terminated path, read by Qt before returning.
        if unsafe { ost_set_clipboard_image(p.as_ptr()) } {
            self.as_mut().toast(&tr("Copied to clipboard"), "success");
        }
    }

    pub fn show_toast(self: Pin<&mut Self>, text: &QString, intent: &QString) {
        self.toast(&text.to_string(), &intent.to_string());
    }

    pub fn copy_html(self: Pin<&mut Self>, html: &QString, text: &QString) {
        if let (Ok(t), Ok(h)) = (
            std::ffi::CString::new(text.to_string()),
            std::ffi::CString::new(html.to_string()),
        ) {
            // SAFETY: NUL-terminated strings, copied by Qt before returning.
            unsafe { ost_set_clipboard(t.as_ptr(), h.as_ptr()) };
        }
    }

    /// Show Teams' in-app toast.
    pub(super) fn toast(mut self: Pin<&mut Self>, text: &str, intent: &str) {
        let id = teams_cli::clock::now_ms();
        let v = json!({ "id": id, "text": text, "intent": intent }).to_string();
        self.as_mut().set_toast_json(QString::from(v.as_str()));
    }

    /// [`Self::toast`] shown `ms` long: a text that names a folder, to be
    /// read (the card has its close button).
    pub(super) fn toast_for(mut self: Pin<&mut Self>, text: &str, intent: &str, ms: u64) {
        let id = teams_cli::clock::now_ms();
        let v = json!({ "id": id, "text": text, "intent": intent, "duration": ms }).to_string();
        self.as_mut().set_toast_json(QString::from(v.as_str()));
    }

    /// A toast with a second line and/or an action the window runs
    /// (`view`: "reminders" opens Chat ▸ Reminders).
    pub(super) fn toast_with(
        mut self: Pin<&mut Self>,
        text: &str,
        body: &str,
        intent: &str,
        view: &str,
    ) {
        let id = teams_cli::clock::now_ms();
        let v = json!({ "id": id, "text": text, "body": body, "intent": intent, "view": view })
            .to_string();
        self.as_mut().set_toast_json(QString::from(v.as_str()));
    }

    pub fn set_work_location_detection(self: Pin<&mut Self>, mode: &QString) {
        use crate::work_location::Mode;
        let m = match mode.to_string().as_str() {
            "on" => Mode::On,
            "ask" => Mode::Ask,
            _ => Mode::Off,
        };
        let qt = std::sync::Mutex::new(self.qt_thread());
        let sink: crate::work_location::Sink =
            Box::new(move |kind: &str, data: serde_json::Value| {
                let (kind, json) = (kind.to_string(), data.to_string());
                let Ok(qt) = qt.lock() else { return };
                let _ = qt.queue(move |mut this| {
                    this.as_mut().work_location_banner(
                        QString::from(kind.as_str()),
                        QString::from(json.as_str()),
                    )
                });
            });
        crate::work_location::set_mode(m, runtime(), sink);
    }

    pub fn set_work_location_today(mut self: Pin<&mut Self>, location: &QString) {
        let location = location.to_string();
        let before = self.rust().my_work_location.clone();
        let before_detail = self.rust().my_work_location_detail.clone();
        self.as_mut()
            .set_my_work_location(QString::from(location.as_str()));
        // Set by hand: no check-in's building any more.
        self.as_mut().set_my_work_location_detail(QString::from(
            json!({ "building": "", "source": "ForcedLocation" })
                .to_string()
                .as_str(),
        ));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let http = teams_cli::auth::token_hosts::http_client();
            let loc = (!location.is_empty()).then_some(location.as_str());
            if let Err(e) = teams_cli::api::presence::set_work_location(&http, loc).await {
                tracing::warn!("set work location failed: {}", short_error(&e));
                let _ = qt.queue(move |mut this| {
                    this.as_mut().set_my_work_location(before);
                    this.as_mut().set_my_work_location_detail(before_detail);
                });
            }
        });
    }

    pub fn third_party_notices_url(&self) -> QString {
        const NOTICES: &str = include_str!("../THIRD-PARTY-NOTICES.md");
        let dir = std::env::var_os("XDG_CACHE_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache"))
            })
            .unwrap_or_else(std::env::temp_dir)
            .join("ost");
        let path = dir.join("THIRD-PARTY-NOTICES.md");
        match std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, NOTICES)) {
            Ok(()) => QString::from(format!("file://{}", path.display()).as_str()),
            Err(e) => {
                tracing::warn!("third-party notices: {e}");
                QString::default()
            }
        }
    }

    pub fn rsvp_settings_json(&self) -> QString {
        QString::from(api::rsvp_settings_json().to_string().as_str())
    }

    pub fn ecs_setting(&self, area: &QString, key: &QString) -> QString {
        api::ecs::setting(&area.to_string(), &key.to_string())
            .map(|v| QString::from(v.to_string().as_str()))
            .unwrap_or_default()
    }

    pub fn update_staged(&self) -> bool {
        binary_replaced()
    }

    pub fn restart_app(self: Pin<&mut Self>) {
        RESTART.store(true, std::sync::atomic::Ordering::SeqCst);
        tracing::info!("restarting (Refresh license and restart)");
        quit_application();
    }

    pub fn rtl_flip_icons_json(self: Pin<&mut Self>) -> QString {
        QString::from(include_str!("../i18n/rtl_flip_icons.json"))
    }

    pub fn numeric_date(&self, ms: f64) -> QString {
        let Ok(t) = jiff::Timestamp::from_millisecond(ms as i64) else {
            return QString::default();
        };
        let date = t.to_zoned_datetime(jiff::tz::TimeZone::system()).date();
        QString::from(api::regional::numeric_date(&regional_in_effect().0, date).as_str())
    }

    pub fn regional_formats_json(self: Pin<&mut Self>) -> QString {
        use teams_cli::api::regional::{to_qt, without_year};
        let (culture, f) = regional_in_effect();
        QString::from(
            serde_json::json!({
                "culture": culture,
                "shortDate": to_qt(&f.short_date),
                "shortDateNoYear": to_qt(&without_year(&f.short_date, culture)),
                "longDate": to_qt(&f.long_date),
                "longDateNoYear": to_qt(&without_year(&f.long_date, culture)),
                "shortTime": to_qt(&f.short_time),
                "longTime": to_qt(&f.long_time),
                "firstDayOfWeek": f.first_day_of_week,
            })
            .to_string()
            .as_str(),
        )
    }

    pub fn regional_options_json(self: Pin<&mut Self>) -> QString {
        use teams_cli::api::regional as r;
        let c = regional_choice(&load_settings());
        let os = r::resolve(
            &r::Choice {
                follow_os: true,
                ..Default::default()
            },
            &app_locale(),
        );
        let os_language = app_locale().to_lowercase();
        let time_formats: Vec<_> = r::TIME_FORMATS
            .iter()
            .map(|(s, l)| serde_json::json!({"short": s, "long": l}))
            .collect();
        QString::from(
            serde_json::json!({
                "followOs": c.follow_os,
                "appLanguage": c.app_language,
                "dateFormat": c.date_format,
                "timeFormat": c.time_format,
                "languages": r::available_app_languages(),
                "dateFormats": r::DATE_FORMATS,
                "timeFormats": time_formats,
                "os": {"appLanguage": os_language, "dateFormat": os.short_date, "timeFormat": os.short_time},
            })
            .to_string()
            .as_str(),
        )
    }

    pub fn save_regional_and_restart(
        self: Pin<&mut Self>,
        follow_os: bool,
        app_language: &QString,
        date_format: &QString,
        time_format: &QString,
    ) {
        let saved = update_settings(|map| {
            map.insert(
                "regionalFollowOs".into(),
                serde_json::Value::String(follow_os.to_string()),
            );
            if !follow_os {
                map.insert(
                    "appLanguage".into(),
                    serde_json::Value::String(app_language.to_string()),
                );
                map.insert(
                    "regionalDateFormat".into(),
                    serde_json::Value::String(date_format.to_string()),
                );
                map.insert(
                    "regionalTimeFormat".into(),
                    serde_json::Value::String(time_format.to_string()),
                );
            }
        });
        if let Err(e) = saved {
            tracing::warn!("saving settings failed: {}", short_error(&e));
            return;
        }
        RESTART.store(true, std::sync::atomic::Ordering::SeqCst);
        tracing::info!("restarting for language and regional formats");
        quit_application();
    }

    /// A custom emoji's picture as a file URL, fetched (and cached) on
    /// first use; "" until then (emoticonsVersion changes when it lands).
    pub(super) fn custom_emoji_picture(self: Pin<&mut Self>, document_id: &str) -> QString {
        let key = format!("custom:{document_id}");
        match emoticon_files().begin(&key) {
            api::disk_cache::Fetch::Ready(f) => return QString::from(f.as_str()),
            api::disk_cache::Fetch::Wait => return QString::default(),
            api::disk_cache::Fetch::Start => {}
        }
        if let Some(path) = custom_emoji_cached(document_id) {
            let url = format!("file://{}", path.display());
            emoticon_files().done(&key, url.clone());
            return QString::from(url.as_str());
        }
        let doc = document_id.to_string();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                custom_emoji_file(&client, &doc).await
            }
            .await;
            match result {
                Ok(path) => {
                    emoticon_files().done(&key, format!("file://{}", path.display()));
                    emoticon_landed(&qt);
                }
                Err(e) => {
                    emoticon_files().failed(&key);
                    tracing::warn!("custom emoji picture failed: {}", short_error(&e))
                }
            }
        });
        QString::default()
    }

    pub fn emoticon_unicode(&self, key: &QString) -> QString {
        emoticon_catalog()
            .read()
            .unwrap()
            .as_ref()
            .map(|c| QString::from(c.unicode(&key.to_string()).as_str()))
            .unwrap_or_default()
    }

    pub fn emoticon_url(self: Pin<&mut Self>, key: &QString, size: i32) -> QString {
        // A custom emoji ("{name};{documentId}"): its cached picture.
        if let Some(e) = api::custom_emoji::CustomEmoji::from_id(&key.to_string()) {
            return self.custom_emoji_picture(&e.document_id);
        }
        let catalog = emoticon_catalog().read().unwrap().clone();
        let qt = self.qt_thread();
        let Some(catalog) = catalog else {
            static LOADING: AtomicBool = AtomicBool::new(false);
            if !LOADING.swap(true, Ordering::SeqCst) {
                runtime().spawn(async move {
                    match api::emoticons::load_catalog(&cache_base(), "en-us").await {
                        Ok(c) => {
                            *emoticon_catalog().write().unwrap() = Some(std::sync::Arc::new(c));
                            let _ = qt.queue(|mut this| {
                                let v = this.rust().emoticons_version + 1;
                                this.as_mut().set_emoticons_version(v);
                            });
                        }
                        Err(e) => {
                            tracing::warn!("emoticons unavailable: {}", short_error(&e));
                            LOADING.store(false, Ordering::SeqCst);
                        }
                    }
                });
            }
            return QString::default();
        };
        let Some(url) = catalog.image_url(&key.to_string(), size.max(16) as u32, false) else {
            return QString::default();
        };
        match emoticon_files().begin(&url) {
            api::disk_cache::Fetch::Ready(f) => return QString::from(f.as_str()),
            api::disk_cache::Fetch::Wait => return QString::default(),
            api::disk_cache::Fetch::Start => {}
        }
        runtime().spawn(async move {
            match api::emoticons::image_file(&url, &cache_base()).await {
                Ok(path) => {
                    emoticon_files().done(&url, format!("file://{}", path.display()));
                    emoticon_landed(&qt);
                }
                Err(e) => {
                    emoticon_files().failed(&url);
                    tracing::warn!("emoticon image failed: {}", short_error(&e))
                }
            }
        });
        QString::default()
    }

    pub fn set_taskbar_badge(&self, count: i32, kind: &QString) {
        if let Ok(k) = std::ffi::CString::new(kind.to_string()) {
            // SAFETY: a NUL-terminated string read during the call, on the
            // GUI thread (QML calls this).
            unsafe { ost_set_taskbar_badge(count, k.as_ptr()) };
        }
        runtime().spawn(crate::launcher_badge::update(i64::from(count)));
    }

    pub fn ubar_arrange(
        &self,
        facts: &QString,
        widths: &QString,
        divider: f64,
        available: f64,
    ) -> QString {
        use teams_cli::calling::ubar;
        let facts: ubar::Facts = serde_json::from_str(&facts.to_string()).unwrap_or_default();
        let widths: HashMap<String, f64> =
            serde_json::from_str(&widths.to_string()).unwrap_or_default();
        // "default": every other control's slot (56, or 36 on the compact bar).
        let other = widths.get("default").copied().unwrap_or(56.0);
        let arranged = ubar::arrange(
            &facts,
            &|n| widths.get(n).copied().unwrap_or(other),
            divider,
            available,
        );
        QString::from(
            serde_json::to_string(&arranged)
                .unwrap_or_default()
                .as_str(),
        )
    }

    pub fn share_gate(&self, facts: &QString) -> QString {
        use teams_cli::calling::share_gate;
        let mut facts: share_gate::ShareFacts =
            serde_json::from_str(&facts.to_string()).unwrap_or_default();
        facts.flags = share_gate::ecs_flags();
        QString::from(
            serde_json::to_string(&share_gate::gate(&facts))
                .unwrap_or_default()
                .as_str(),
        )
    }

    pub fn call_monitor_minimized(&self, sharing: bool, lightweight: bool) -> bool {
        use teams_cli::calling::call_monitor;
        if !call_monitor::counts(call_monitor::enabled(), sharing, lightweight) {
            return false;
        }
        let user = super::my_mri().unwrap_or_default();
        let Some((count, show)) =
            call_monitor::after_click(super::call_monitor_clicks(&user), call_monitor::threshold())
        else {
            return false;
        };
        super::save_call_monitor_clicks(&user, count);
        tracing::info!(count, show, "call monitor minimized");
        show
    }

    pub fn share_minimizes(&self, x: f64, y: f64, width: f64, height: f64, window: bool) -> bool {
        use teams_cli::calling::call_monitor::{self, Rect, ShareMinimize};
        // (The portal says where a shared screen is; a shared window's
        // place it doesn't.)
        let shared = if window {
            None
        } else {
            teams_cli::calling::screencast::shared_geometry().and_then(|g| {
                let ((x, y), (w, h)) = (g.position?, g.size?);
                Some(Rect {
                    x: f64::from(x),
                    y: f64::from(y),
                    width: f64::from(w),
                    height: f64::from(h),
                })
            })
        };
        // (A width of 0: the window's place isn't known, as on Wayland.)
        let stage = (width > 0.0).then_some(Rect {
            x,
            y,
            width,
            height,
        });
        let minimize =
            call_monitor::minimize_on_share(&ShareMinimize::from_ecs(), window, shared, stage);
        tracing::info!(
            window,
            ?shared,
            ?stage,
            minimize,
            "sharing: minimize the call window?"
        );
        minimize
    }

    pub fn call_monitor_suggestion_handled(&self) {
        use teams_cli::calling::call_monitor;
        let user = super::my_mri().unwrap_or_default();
        super::save_call_monitor_clicks(&user, call_monitor::handled(call_monitor::threshold()));
    }

    pub fn pin_fun_image(&self, url: &QString, on: bool) {
        let url = url.to_string();
        if api::emoticons::fun_media_host(&url) {
            api::emoticons::pin_fun_media(&url, on);
            // One going may make room for a GIF that was waiting for it:
            // the pictures are asked for again (Codex on #275).
            if !on && api::emoticons::take_fun_media_waiting() {
                emoticon_landed(&self.qt_thread());
            }
        }
    }

    pub fn fun_image(self: Pin<&mut Self>, url: &QString) -> QString {
        let url = url.to_string();
        if !api::emoticons::fun_media_host(&url) {
            return QString::default();
        }
        // (Its own key: the same address as a card picture is another file.)
        let key = format!("fun\u{1f}{url}");
        match emoticon_files().begin(&key) {
            api::disk_cache::Fetch::Ready(f) => return QString::from(f.as_str()),
            api::disk_cache::Fetch::Wait => return QString::default(),
            api::disk_cache::Fetch::Start => {}
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            match api::emoticons::fun_media_file(&url, &cache_base()).await {
                Ok(path) => {
                    emoticon_files().done(&key, format!("file://{}", path.display()));
                    emoticon_landed(&qt);
                }
                // No room while the GIFs on screen fill the folder: not a
                // failure (no back-off); it's asked for again when one goes.
                Err(e) if e.is::<api::emoticons::FunMediaNoRoom>() => {
                    emoticon_files().forget(&key);
                    tracing::debug!("GIF or sticker waits for room");
                }
                Err(e) => {
                    emoticon_files().failed(&key);
                    tracing::warn!("GIF or sticker failed: {}", short_error(&e))
                }
            }
        });
        QString::default()
    }

    pub fn card_image(self: Pin<&mut Self>, url: &QString) -> QString {
        let url = url.to_string();
        // An inline picture only as a base64 raster image: an SVG (Qt's
        // own loader) or anything else is not shown.
        if url
            .get(..5)
            .is_some_and(|p| p.eq_ignore_ascii_case("data:"))
        {
            if api::emoticons::raster_data_url(&url) {
                return QString::from(url.as_str());
            }
            return QString::default();
        }
        // https only: Teams doesn't load a card's plain-http pictures
        // (mixed content), and nothing goes over plain http.
        if !url.starts_with("https://") {
            return QString::default();
        }
        self.remote_picture(url, false)
    }

    pub fn picture(self: Pin<&mut Self>, url: &QString) -> QString {
        match picture_source(&url.to_string()) {
            PictureSource::Remote(u) => self.remote_picture(u, false),
            PictureSource::Refused => QString::default(),
            PictureSource::Local => url.clone(),
        }
    }

    pub fn app_picture(self: Pin<&mut Self>, url: &QString) -> QString {
        match picture_source(&url.to_string()) {
            // Microsoft's app catalog icons may be SVG (as a bot's icon).
            PictureSource::Remote(u) => self.remote_picture(u, true),
            PictureSource::Refused => QString::default(),
            PictureSource::Local => url.clone(),
        }
    }

    /// An https picture through the engine's checked fetch (no credentials
    /// but for Teams' own picture services, public addresses only, a size
    /// and time cap, raster formats or an SVG where `svg` or Microsoft's
    /// static content allows one), kept in the disk cache: its file URL,
    /// or "" until it lands (emoticonsVersion then changes). A copy kept
    /// by an earlier run is found at once, without waiting a turn.
    fn remote_picture(self: Pin<&mut Self>, url: String, svg: bool) -> QString {
        // (Its own key with `svg`: the same address may be kept as an SVG
        // for an app icon and refused as one for a card.)
        let key = if svg {
            format!("app\u{1f}{url}")
        } else {
            url.clone()
        };
        match emoticon_files().begin(&key) {
            api::disk_cache::Fetch::Ready(f) => return QString::from(f.as_str()),
            api::disk_cache::Fetch::Wait => return QString::default(),
            api::disk_cache::Fetch::Start => {}
        }
        if let Some(path) = api::emoticons::kept_remote_image(&url, &cache_base(), svg) {
            let file = format!("file://{}", path.display());
            emoticon_files().done(&key, file.clone());
            return QString::from(file.as_str());
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let client = TeamsClient::new().await.ok();
            match api::emoticons::remote_image_file(&url, &cache_base(), client.as_ref(), svg).await
            {
                Ok(path) => {
                    emoticon_files().done(&key, format!("file://{}", path.display()));
                    emoticon_landed(&qt);
                }
                Err(e) => {
                    emoticon_files().failed(&key);
                    tracing::warn!("picture failed: {}", short_error(&e))
                }
            }
        });
        QString::default()
    }

    pub fn emoticon_category_icon(self: Pin<&mut Self>, category_id: &QString) -> QString {
        let id: String = category_id
            .to_string()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        if id.is_empty() {
            return QString::default();
        }
        let url = format!(
            "{}/evergreen-assets/personal-expressions/v2/assets/categories/{id}/thumbnail.svg",
            api::emoticons::STATICS
        );
        match emoticon_files().begin(&url) {
            api::disk_cache::Fetch::Ready(f) => return QString::from(f.as_str()),
            api::disk_cache::Fetch::Wait => return QString::default(),
            api::disk_cache::Fetch::Start => {}
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let file = cache_base()
                .join("emoticons")
                .join(format!("category-{id}.svg"));
            let result = async {
                if !file.exists() {
                    let bytes = reqwest::get(&url)
                        .await?
                        .error_for_status()?
                        .bytes()
                        .await?;
                    std::fs::create_dir_all(file.parent().unwrap())?;
                    std::fs::write(&file, &bytes)?;
                }
                anyhow::Ok(())
            }
            .await;
            match result {
                Ok(()) => {
                    emoticon_files().done(&url, format!("file://{}", file.display()));
                    emoticon_landed(&qt);
                }
                Err(e) => {
                    emoticon_files().failed(&url);
                    tracing::warn!("emoticon category icon failed: {}", short_error(&e))
                }
            }
        });
        QString::default()
    }

    pub fn emoticon_catalog_json(self: Pin<&mut Self>) -> QString {
        let Some(c) = emoticon_catalog().read().unwrap().clone() else {
            // Starts the download; emoticonsVersion changes when it lands.
            let _ = self.emoticon_url(&QString::from("yes"), 20);
            return QString::default();
        };
        let list: Vec<_> = c
            .categories
            .iter()
            .map(|cat| {
                json!({
                    "id": cat.id,
                    "title": cat.title,
                    "emoticons": cat.emoticons.iter().map(|e| json!({"id": e.id, "description": e.description, "diverse": e.diverse, "keywords": e.keywords, "shortcuts": e.shortcuts})).collect::<Vec<_>>(),
                })
            })
            .collect();
        QString::from(serde_json::to_string(&list).unwrap_or_default().as_str())
    }

    /// Load the Recent emoticons (roamed, else Teams' defaults).
    pub(super) fn load_recent_reactions(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let prefs = match TeamsClient::new().await {
                Ok(c) => api::emoticons::reaction_prefs(&c).await,
                Err(_) => api::emoticons::ReactionPrefs::from_properties(&serde_json::Value::Null),
            };
            let recent = serde_json::to_string(&prefs.recent).unwrap_or_default();
            let quick = serde_json::to_string(&prefs.quick).unwrap_or_default();
            let _ = qt.queue(move |mut this| {
                this.as_mut()
                    .set_recent_reactions_json(QString::from(recent.as_str()));
                this.as_mut()
                    .set_quick_reactions_json(QString::from(quick.as_str()));
                this.as_mut().set_skin_tone(prefs.tone as i32);
            });
            if let Ok(c) = TeamsClient::new().await
                && let Ok(settings) = api::preferences::personal_settings(&c).await
            {
                let video = api::preferences::header_call_is_video(&settings);
                let _ = qt.queue(move |_| calling::set_header_call_video(video));
            }
            if let Ok(c) = TeamsClient::new().await
                && let Ok(bottom) = api::channels::new_posts_at_bottom(&c).await
            {
                let _ = qt.queue(move |_| chat::set_channel_posts_at_top(!bottom));
            }
        });
    }

    pub fn emoticon_in_tone(&self, key: &QString, tone: i32) -> QString {
        let out = api::emoticons::with_tone(
            emoticon_catalog().read().unwrap().as_deref(),
            &key.to_string(),
            tone.clamp(0, 5) as u8,
        );
        QString::from(out.as_str())
    }

    pub fn save_reaction_prefs(mut self: Pin<&mut Self>, slots_json: &QString, tone: i32) {
        let slots: Vec<String> = serde_json::from_str(&slots_json.to_string()).unwrap_or_default();
        let tone = tone.clamp(0, 5) as u8;
        let tone_changed = tone as i32 != self.rust().skin_tone;
        self.as_mut()
            .set_reaction_prefs_result(QString::from("saving"));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::emoticons::set_default_reactions(&client, &slots).await?;
                if tone_changed {
                    api::emoticons::set_skin_tone(&client, tone).await?;
                }
                anyhow::Ok(())
            }
            .await;
            let _ = qt.queue(move |mut this| match result {
                Ok(()) => {
                    let quick = serde_json::to_string(&slots).unwrap_or_default();
                    this.as_mut()
                        .set_quick_reactions_json(QString::from(quick.as_str()));
                    this.as_mut().set_skin_tone(tone as i32);
                    this.as_mut().set_reaction_prefs_result(QString::from("ok"));
                }
                Err(e) => {
                    tracing::warn!("reaction preferences not saved: {}", short_error(&e));
                    this.as_mut()
                        .set_reaction_prefs_result(QString::from("error"));
                }
            });
        });
    }

    pub fn emoji_shortcodes(&self, query: &QString, exact: bool, recent: &QString) -> QString {
        let recent: Vec<String> = serde_json::from_str(&recent.to_string()).unwrap_or_default();
        let tone = self.rust().skin_tone.clamp(0, 5) as u8;
        let catalog = emoticon_catalog().read().unwrap();
        let hits = match catalog.as_ref() {
            Some(c) => c.shortcode_search(&query.to_string(), exact, &recent),
            None => Vec::new(),
        };
        // Each with its key in your skin tone (what the row shows and
        // inserts).
        let rows: Vec<serde_json::Value> = hits
            .iter()
            .map(|h| {
                let mut v = serde_json::to_value(h).unwrap_or_default();
                v["key"] = serde_json::Value::String(api::emoticons::with_tone(
                    catalog.as_deref(),
                    &h.id,
                    tone,
                ));
                v
            })
            .collect();
        QString::from(
            serde_json::to_string(&rows)
                .unwrap_or_else(|_| "[]".into())
                .as_str(),
        )
    }

    pub fn text_emoticon(&self, typed: &QString) -> QString {
        let id = emoticon_catalog()
            .read()
            .unwrap()
            .as_ref()
            .and_then(|c| c.text_emoticon(&typed.to_string()).map(|e| e.id.clone()))
            .unwrap_or_default();
        QString::from(id.as_str())
    }

    pub fn emoticon_toned(&self, key: &QString) -> QString {
        let tone = self.rust().skin_tone.clamp(0, 5) as u8;
        let out = api::emoticons::with_tone(
            emoticon_catalog().read().unwrap().as_deref(),
            &key.to_string(),
            tone,
        );
        QString::from(out.as_str())
    }

    pub fn emoticon_name(&self, key: &QString) -> QString {
        let key = key.to_string();
        // A custom emoji's name is its shortcut (763654 `vt`).
        if let Some(e) = api::custom_emoji::CustomEmoji::from_id(&key) {
            return QString::from(e.shortcut.as_str());
        }
        let name = match emoticon_catalog().read().unwrap().as_ref() {
            Some(c) => c.reaction_name(&key),
            None => api::emoticons::parse_key(&key).0,
        };
        QString::from(name.as_str())
    }

    pub fn emoticon_size(&self, named: &QString, hidpi: bool) -> i32 {
        api::emoticons::asset_size(&named.to_string(), hidpi) as i32
    }

    /// Forget a picture (memory and disk) so the next photo_for fetches it
    /// again, and tell the views (a team picture changed from OST).
    /// A group chat's thread was read: its cached picture is dropped when
    /// it shows another picture than the thread names now (or is not known
    /// to show it), so a change made elsewhere, even while OST was closed,
    /// shows.
    pub(super) fn check_chat_picture(self: Pin<&mut Self>, chat: &str) {
        // (A fetch on its way read the thread first: it brings the picture
        // the thread names now, and notes it.)
        let fetching = format!("chat:{chat}\u{1f}");
        if self
            .rust()
            .photo_fetching
            .iter()
            .any(|k| k.starts_with(&fetching))
        {
            return;
        }
        let Some(note) = chat_picture_note(chat) else {
            return;
        };
        let now = api::thread_picture(chat).unwrap_or_default();
        match std::fs::read_to_string(&note) {
            Ok(was) if was == now => {}
            _ => self.forget_photos(&format!("chat:{chat}")),
        }
    }

    pub(super) fn forget_photos(mut self: Pin<&mut Self>, id: &str) {
        if let Some(chat) = id.strip_prefix("chat:") {
            bump_chat_picture_gen(chat);
        }
        let prefix = format!("{id}\u{1f}");
        self.as_mut()
            .rust_mut()
            .photos
            .retain(|k, _| !k.starts_with(&prefix));
        if let Some((owner, oid)) = photo_target(id, None)
            && let Some(dir) = photo_dir()
            && let Ok(entries) = std::fs::read_dir(&dir)
        {
            let hash = |src: &str| {
                format!(
                    "{:08x}",
                    src.bytes().fold(0x811c9dc5u32, |h, b| (h ^ b as u32)
                        .wrapping_mul(0x01000193))
                )
            };
            let oid_key = if matches!(
                owner,
                api::directory::PhotoOwner::Chat
                    | api::directory::PhotoOwner::Mail
                    | api::directory::PhotoOwner::Consumer
                    | api::directory::PhotoOwner::SharePoint
            ) {
                hash(&oid)
            } else {
                oid.clone()
            };
            let lead = format!(
                "{}-{oid_key}-",
                match owner {
                    api::directory::PhotoOwner::Team => "team",
                    api::directory::PhotoOwner::Named => "named",
                    api::directory::PhotoOwner::User => "user",
                    api::directory::PhotoOwner::Chat => "chat",
                    api::directory::PhotoOwner::Mail => "mail",
                    api::directory::PhotoOwner::Consumer => "tfl",
                    api::directory::PhotoOwner::SharePoint => "sp",
                }
            );
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with(&lead) {
                    // (Each picture's files go under its store lock, so a
                    // store or a rounding under way finishes first; the
                    // key is the name up to its first dot.)
                    let key = name.split('.').next().unwrap_or_default();
                    let _one_at_a_time = photo_store_lock(key);
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        self.as_mut().photo_ready(QString::from(id));
    }

    /// The pictures the cache's sweep removed (TASK-0887): forgotten here,
    /// and their avatars asked to ask again. An avatar keeps the picture it
    /// shows until the new one comes (Avatar.qml's ask), so none shows ?
    /// or a broken image meanwhile.
    pub(super) fn forget_swept_photos(mut self: Pin<&mut Self>, keys: &[String]) {
        let gone = swept_entries(&self.rust().photos, keys);
        let mut ids = HashSet::new();
        for id_key in gone {
            self.as_mut().rust_mut().photos.remove(&id_key);
            if let Some((id, _)) = id_key.split_once('\u{1f}') {
                ids.insert(id.to_string());
            }
        }
        for id in ids {
            self.as_mut().photo_ready(QString::from(id.as_str()));
        }
    }

    pub fn photo_absent(&self, id: &QString, name: &QString) -> bool {
        // A person the meeting masks for you has no photo (TASK-0642).
        if crate::backend::identity_mask::current().identity_hidden(&id.to_string()) {
            return true;
        }
        let key = format!("{}\u{1f}{}", String::from(id), String::from(name));
        matches!(self.rust().photos.get(&key), Some(None))
    }

    pub fn photo_for(mut self: Pin<&mut Self>, id: &QString, name: &QString) -> QString {
        let id = id.to_string();
        let name = name.to_string();
        // A person the meeting masks for you shows no photo, wherever they
        // show (TASK-0642): the meeting's masking decides, not the view.
        if crate::backend::identity_mask::current().identity_hidden(&id) {
            return QString::default();
        }
        let id_key = format!("{id}\u{1f}{name}");
        // (Its file gone, removed by another profile's sign-out: fetched
        // again, TASK-0995.)
        if let Some(known) = remembered_url(&mut self.as_mut().rust_mut().photos, &id_key) {
            return QString::from(with_picture_mark(&id, known.as_deref().unwrap_or("")).as_str());
        }
        // A bot (28:…): Teams shows its app's icon.
        if id.starts_with("28:") {
            if self
                .as_mut()
                .rust_mut()
                .photo_fetching
                .insert(id_key.clone())
            {
                let qt = self.qt_thread();
                let id2 = id.clone();
                runtime().spawn(async move {
                    let result = async {
                        let client = TeamsClient::new().await?;
                        // "28:<bot>#<app>": a bot speaking for an app of its
                        // own (a Channel Agent): Teams reads that app's
                        // definition (its fromAppMetadata.id) for the icon.
                        let (bot, app) = id2.split_once('#').unwrap_or((id2.as_str(), ""));
                        let own = if app.is_empty() {
                            None
                        } else {
                            api::app_details::definition(&client, app)
                                .await
                                .ok()
                                .map(|d| {
                                    d.get("largeImageUrl")
                                        .and_then(|v| v.as_str())
                                        .filter(|u| u.starts_with("https://"))
                                        .unwrap_or_default()
                                        .to_string()
                                })
                        };
                        let icon = match own.filter(|i| !i.is_empty()) {
                            Some(i) => i,
                            None => {
                                api::app_details::app_for_bot(&client, bot)
                                    .await
                                    .ok_or_else(|| anyhow::anyhow!("no app for {bot}"))?
                                    .2
                            }
                        };
                        let icon = api::app_details::evergreen_asset_url(&icon);
                        anyhow::ensure!(!icon.is_empty(), "no icon");
                        // Microsoft's app catalog icons may be SVG.
                        let path =
                            api::emoticons::remote_image_file(&icon, &cache_base(), None, true)
                                .await?;
                        anyhow::Ok(format!("file://{}", path.display()))
                    }
                    .await;
                    let _ = qt.queue(move |mut this| {
                        this.as_mut().rust_mut().photo_fetching.remove(&id_key);
                        let url = result
                            .map_err(|e| {
                                tracing::debug!("bot icon unavailable: {}", short_error(&e))
                            })
                            .ok();
                        this.as_mut().rust_mut().photos.insert(id_key, url);
                        this.as_mut().photo_ready(QString::from(id2.as_str()));
                    });
                });
            }
            return QString::default();
        }
        let my_oid = Some(self.rust().user_oid.to_string())
            .filter(|o| !o.is_empty())
            .or_else(|| {
                teams_cli::config::Config::load()
                    .ok()
                    .and_then(|c| c.object_id())
            });
        let Some((owner, oid)) = photo_target(&id, my_oid.as_deref()) else {
            self.as_mut().rust_mut().photos.insert(id_key, None);
            return QString::default();
        };
        // No name yet (an avatar whose person isn't named yet: a profile
        // card opening, a list before its names load): the person's newest
        // cached picture at once, whatever name it was asked with; it's
        // asked for again once the name is known (TASK-0853).
        if name.trim().is_empty() {
            if owner != api::directory::PhotoOwner::User {
                return QString::default();
            }
            let found = photo_by_id_from_disk(&format!("user-{oid}-"));
            if found.is_some() {
                self.as_mut()
                    .rust_mut()
                    .photos
                    .insert(id_key, found.clone());
            }
            return QString::from(found.as_deref().unwrap_or(""));
        }
        let key = photo_key(owner, &oid, &name);
        let (cached, fresh) = photo_from_disk(&key);
        if let Some(c) = &cached {
            self.as_mut()
                .rust_mut()
                .photos
                .insert(id_key.clone(), c.clone());
        }
        if !fresh
            && self
                .as_mut()
                .rust_mut()
                .photo_fetching
                .insert(id_key.clone())
        {
            let qt = self.qt_thread();
            let id2 = id.clone();
            // (A group chat's picture dropped while this one is on its way
            // makes it stale: see the generation when it lands.)
            let started = chat_fetch_start(owner, &oid);
            runtime().spawn(async move {
                let result = fetch_photo(owner, &oid, &name, &key).await;
                let _ = qt.queue(move |mut this| {
                    this.as_mut().rust_mut().photo_fetching.remove(&id_key);
                    if !chat_fetch_landed(started.as_ref(), &key, result.is_ok()) {
                        // (The views ask again: a fresh fetch, the
                        // generation as is.)
                        this.as_mut().photo_ready(QString::from(id2.as_str()));
                        return;
                    }
                    match result {
                        Ok(fetched) => {
                            // (A background refresh that found the cached
                            // picture unchanged leaves the avatars alone.)
                            let before = this
                                .as_mut()
                                .rust_mut()
                                .photos
                                .insert(id_key, fetched.url.clone());
                            if fetched.changed || before != Some(fetched.url) {
                                this.as_mut().photo_ready(QString::from(id2.as_str()));
                            }
                        }
                        Err(e) => tracing::debug!("photo unavailable: {}", short_error(&e)),
                    }
                });
            });
        }
        QString::from(with_picture_mark(&id, cached.flatten().as_deref().unwrap_or("")).as_str())
    }

    pub fn person_name(mut self: Pin<&mut Self>, id: &QString) -> QString {
        let asked = id.to_string();
        let Some(mri) = person_mri(&asked) else {
            return QString::default();
        };
        // No name for a person the meeting masks for you (TASK-0642): an
        // avatar's lookup by id is refused as their card and photo are.
        if crate::backend::identity_mask::current().identity_hidden(&mri) {
            return QString::default();
        }
        if let Some(n) = api::messages::cached_name(&mri) {
            return QString::from(n.as_str());
        }
        if name_lookup_asked(&mut self.as_mut().rust_mut().name_lookups, &mri, &asked) {
            let qt = self.qt_thread();
            runtime().spawn(async move {
                let name = async {
                    api::messages::person_name(&TeamsClient::new().await.ok()?, &mri).await
                }
                .await;
                let _ = qt.queue(move |mut this| {
                    // (Found: asked again later reads the session's cache.
                    // Not found: not asked again this session.)
                    // (Every id it was asked by: avatars match their own.)
                    if let Some(n) = name {
                        let waiting = this
                            .as_mut()
                            .rust_mut()
                            .name_lookups
                            .remove(&mri)
                            .unwrap_or_default();
                        for id in waiting {
                            // identity_mask: person_name refuses a hidden person
                            this.as_mut().person_name_ready(
                                QString::from(id.as_str()),
                                QString::from(n.as_str()),
                            );
                        }
                    }
                });
            });
        }
        QString::default()
    }

    pub fn known_person_name(&self, id: &QString) -> QString {
        person_mri(&id.to_string())
            .filter(|mri| !crate::backend::identity_mask::current().identity_hidden(mri))
            .and_then(|mri| api::messages::cached_name(&mri))
            .map(|n| QString::from(n.as_str()))
            .unwrap_or_default()
    }

    pub fn remember_person_name(&self, id: &QString, name: &QString) {
        let name = name.to_string();
        if let Some(mri) = person_mri(&id.to_string())
            && !name.trim().is_empty()
            && name.trim() != "?"
        {
            api::messages::remember_name(&mri, name.trim());
        }
    }

    pub fn file_thumbnail(mut self: Pin<&mut Self>, url: &QString) -> QString {
        let url = url.to_string();
        // (Its file gone, removed by another profile's sign-out: fetched
        // again, TASK-0995.)
        if let Some(known) = remembered_url(&mut self.as_mut().rust_mut().thumbnails, &url) {
            return QString::from(known.as_deref().unwrap_or(""));
        }
        if url.is_empty()
            || !self
                .as_mut()
                .rust_mut()
                .thumbnail_fetching
                .insert(url.clone())
        {
            return QString::default();
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let Some(bytes) = api::files::thumbnail(&client, &url).await? else {
                    return anyhow::Ok(None);
                };
                let dir = photo_dir()
                    .ok_or_else(|| anyhow::anyhow!("No cache directory"))?
                    .with_file_name("thumbnails");
                std::fs::create_dir_all(&dir)?;
                let name = url.bytes().fold(0xcbf29ce484222325u64, |h, b| {
                    (h ^ b as u64).wrapping_mul(0x100000001b3)
                });
                let path = dir.join(format!("{name:016x}.jpg"));
                write_private(&path, &bytes)?;
                anyhow::Ok(Some(format!("file://{}", path.display())))
            }
            .await;
            let _ = qt.queue(move |mut this| {
                this.as_mut().rust_mut().thumbnail_fetching.remove(&url);
                let found = result.unwrap_or_else(|e| {
                    tracing::debug!("thumbnail unavailable: {}", short_error(&e));
                    None
                });
                this.as_mut()
                    .rust_mut()
                    .thumbnails
                    .insert(url.clone(), found);
                this.as_mut().thumbnail_ready(QString::from(url.as_str()));
            });
        });
        QString::default()
    }

    pub fn tenant_id(&self) -> QString {
        QString::from(
            teams_cli::config::Config::load()
                .ok()
                .and_then(|c| c.tenant_id())
                .unwrap_or_default()
                .as_str(),
        )
    }

    /// Which of Teams' engagement actions you've done.
    pub(super) fn load_engagement(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result =
                async { api::engagement::load_completed_actions(&TeamsClient::new().await?).await }
                    .await;
            match result {
                Ok(list) => {
                    let text = json!(list).to_string();
                    let _ = qt.queue(move |mut this| {
                        this.as_mut()
                            .set_esp_actions_json(QString::from(text.as_str()))
                    });
                }
                Err(e) => tracing::info!("engagement state: {}", short_error(&e)),
            }
        });
    }

    pub fn record_engagement_action(mut self: Pin<&mut Self>, action: &QString) {
        let action = action.to_string();
        let mut done: Vec<String> =
            serde_json::from_str(&self.rust().esp_actions_json.to_string()).unwrap_or_default();
        if done.contains(&action) {
            return;
        }
        done.push(action.clone());
        self.as_mut()
            .set_esp_actions_json(QString::from(json!(done).to_string().as_str()));
        runtime().spawn(async move {
            let result =
                async { api::engagement::record_action(&TeamsClient::new().await?, &action).await }
                    .await;
            if let Err(e) = result {
                tracing::warn!("engagement action {action}: {}", short_error(&e));
            }
        });
    }

    /// Your e-mail and organisation name, for the profile menu.
    pub(super) fn load_profile(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let me = api::whoami_data(&client).await?;
                let org = match client.graph_get("/organization?$select=displayName").await {
                    Ok(r) => r
                        .json::<serde_json::Value>()
                        .await
                        .ok()
                        .and_then(|v| {
                            v.pointer("/value/0/displayName")
                                .and_then(|n| n.as_str())
                                .map(str::to_string)
                        })
                        .unwrap_or_default(),
                    Err(_) => String::new(),
                };
                anyhow::Ok((me.mail.unwrap_or_default(), org))
            }
            .await;
            if let Ok((mail, org)) = result {
                let _ = qt.queue(move |mut this| {
                    this.as_mut().set_user_mail(QString::from(mail.as_str()));
                    this.as_mut().set_org_name(QString::from(org.as_str()));
                    // Kept with this account in the device's list (other
                    // accounts' Accounts and orgs show it).
                    let me = teams_cli::config::profile().unwrap_or_default();
                    if !org.is_empty()
                        && let Some(a) = teams_cli::config::accounts()
                            .into_iter()
                            .find(|a| a.profile == me)
                        && a.org != org
                    {
                        let _ =
                            teams_cli::config::record_account(Some(teams_cli::config::Account {
                                org: org.clone(),
                                ..a
                            }));
                    }
                });
            }
        });
    }

    pub fn script_json(&self, json: &QString) -> QString {
        let v: serde_json::Value = serde_json::from_str(&json.to_string()).unwrap_or_default();
        QString::from(api::app_host::script_json(&v).as_str())
    }

    pub fn loop_clipboard_allowed(&self, origin: &QString) -> bool {
        teams_cli::auth::token_hosts::loop_clipboard_allowed(&origin.to_string())
    }

    pub fn sync_call_presence(&self) {
        use teams_cli::api::presence::CallState;
        let state = match (
            calling::call_state().to_string().as_str(),
            calling::call_sharing(),
        ) {
            ("connected", true) => CallState::Presenting,
            ("connected", false) => CallState::InCall,
            _ => CallState::NotInCall,
        };
        runtime().spawn(async move {
            let http = teams_cli::auth::token_hosts::http_client();
            teams_cli::api::presence::set_call_state(&http, state).await;
        });
    }

    pub fn collect_support_files(&self) {
        // Off the GUI thread (review H-4): the xdg-user-dir lookup and the
        // log copies (large with extended diagnostics).
        runtime().spawn_blocking(collect_support_files_now);
    }

    pub fn meeting_tab_moves(
        &self,
        count: i32,
        shown: &QString,
        active: i32,
        index: i32,
    ) -> QString {
        let shown: Vec<usize> = serde_json::from_str::<Vec<i64>>(&shown.to_string())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|i| usize::try_from(i).ok())
            .collect();
        let (left, right) = match (usize::try_from(count), usize::try_from(index)) {
            (Ok(count), Ok(index)) => {
                api::tab_add::meeting_tab_moves(count, &shown, usize::try_from(active).ok(), index)
            }
            _ => (None, None),
        };
        QString::from(json!({ "left": left, "right": right }).to_string().as_str())
    }

    pub fn meeting_board_frame_url(&self, stored: &QString, params: &QString) -> QString {
        let p: serde_json::Value = serde_json::from_str(&params.to_string()).unwrap_or_default();
        let s = |k: &str| {
            p.get(k)
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string()
        };
        let url = api::app_host::board_frame_url(
            &stored.to_string(),
            p.get("tabStart")
                .and_then(|v| v.as_i64())
                .unwrap_or_else(teams_cli::clock::now_ms),
            &s("correlation"),
            p.get("initiator")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            &s("meetingId"),
            &s("user"),
            &s("tenant"),
        );
        QString::from(url.unwrap_or_else(|| stored.to_string()).as_str())
    }

    pub fn events_request(self: Pin<&mut Self>, kind: &QString, id: &QString, payload: &QString) {
        let (kind, id, payload) = (kind.to_string(), id.to_string(), payload.to_string());
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let p: serde_json::Value = serde_json::from_str(&payload).unwrap_or_default();
            let s = |k: &str| p.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
            let r = async {
                let client = TeamsClient::new().await?;
                match kind.as_str() {
                    "discover" => {
                        let f = api::events::DiscoverFilter {
                            my_events: p.get("myEvents").and_then(|v| v.as_bool()).unwrap_or(false),
                            from: s("from"),
                            to: s("to"),
                        };
                        api::events::discover(&client, &f).await
                    }
                    "manage" => api::events::manage(&client).await,
                    "features" => api::events::feature_details(&client).await,
                    "create" => {
                        let e: api::events::NewEvent = serde_json::from_value(p.clone()).unwrap_or_default();
                        let r = api::events::create_draft(&client, &e).await?;
                        tracing::info!(state = %r["state"], "events: draft saved");
                        Ok(r)
                    }
                    "overview" => api::events::overview(&client, &s("id")).await,
                    // A town hall's Manage apps card and its Uninstall.
                    // The Store's quick-start dialog: your Teams meetings as
                    // places to use an app.
                    "appPlaceMeetings" => {
                        Ok(json!({ "meetings": api::app_places::meetings(&client).await? }))
                    }
                    // Its chats' external access marks (Teams offers no app
                    // in a `cfet` thread; the chat list doesn't carry it).
                    "appPlaceChats" => {
                        let ids: Vec<String> = p["chats"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|c| c.as_str().map(str::to_string))
                            .take(200)
                            .collect();
                        Ok(json!({ "cfet": api::cfet_threads(&client, &ids).await }))
                    }
                    // Its search (more than three letters): the chats and
                    // people Teams' powerbar suggests, which the dialog adds
                    // to its chats as Teams does.
                    "appPlaceSearch" => {
                        let me = api::autosuggest::Me { oid: client.object_id().unwrap_or_default(), ..Default::default() };
                        let tenant = client.tenant_id().unwrap_or_default();
                        let reply = api::autosuggest::app_places_fetch(&s("query"), &me, &tenant).await?;
                        let (people, chats) = api::autosuggest::app_place_hits(&reply);
                        Ok(json!({ "query": s("query"), "people": people, "chats": chats }))
                    }
                    // Its meeting search (any text): the meetings
                    // Substrate's search finds, which the dialog adds as
                    // Teams' `searchMeetings` step does.
                    "appPlaceMeetingSearch" => {
                        let (oid, tenant) = (client.object_id().unwrap_or_default(), client.tenant_id().unwrap_or_default());
                        let anchor = if oid.is_empty() || tenant.is_empty() { String::new() } else { format!("OID:{oid}@{tenant}") };
                        let hits = api::app_places::meeting_search(&s("query"), &anchor).await?;
                        Ok(json!({ "query": s("query"), "meetings": hits }))
                    }
                    "townhallApps" => api::events::townhall_apps(&client, &s("thread")).await,
                    "townhallAppInstall" => api::events::townhall_app_install(&client, &s("thread"), &s("app")).await,
                    "townhallAppRemove" => api::events::townhall_app_remove(&client, &s("thread"), &s("app")).await,
                    "people" => api::events::people(&client, &s("id")).await,
                    "publish" => {
                        let r = api::events::publish(&client, &s("id")).await?;
                        tracing::info!(state = %r["state"], "events: event published");
                        Ok(r)
                    }
                    "cancel" => {
                        api::events::cancel(&client, &s("id")).await?;
                        tracing::info!("events: event cancelled");
                        Ok(json!({ "ok": true }))
                    }
                    "discoverable" => {
                        let on = p.get("on").and_then(|v| v.as_bool()).unwrap_or(false);
                        let now = api::events::set_discoverable(&client, &s("id"), on).await?;
                        tracing::info!(discoverable = now, "events: Show event in Events app");
                        Ok(json!({ "isDiscoverable": now }))
                    }
                    // Discover's Register (Teams' registration dialog): your
                    // names and email as the dialog shows them, the local
                    // time zone, the form's answers (`values` by question
                    // id, sent as Teams sends them) and, where the
                    // organizer set terms of use, whether you accepted
                    // them.
                    "register" => {
                        let iana = std::env::var("TZ").ok().filter(|z| z.contains('/')).or_else(|| {
                            std::fs::read_link("/etc/localtime").ok().and_then(|p| p.to_string_lossy().split("zoneinfo/").nth(1).map(str::to_string))
                        });
                        let iana = iana.unwrap_or_else(|| "UTC".into());
                        let offset = teams_cli::clock::local_offset_seconds() as i64 / 60;
                        let questions: Vec<serde_json::Value> = p.get("questions").and_then(|q| q.as_array()).cloned().unwrap_or_default();
                        let answers = api::events::registration_answers(&questions, p.get("values").unwrap_or(&serde_json::Value::Null));
                        let terms = (!s("termsUrl").is_empty()).then(|| p.get("terms").and_then(|v| v.as_bool()).unwrap_or(false));
                        let body = api::events::register_body(&iana, offset, &s("firstName"), &s("lastName"), &s("email"), &answers, terms);
                        tracing::info!(answers = answers.len(), "events: registering");
                        let r = api::events::register(&client, &s("id"), &body).await?;
                        tracing::info!(status = %r["status"], "events: registered");
                        Ok(r)
                    }
                    // The registration dialog's names and email (your
                    // profile, as Teams fills them in).
                    "me" => {
                        let v: serde_json::Value = client.graph_get("/me?$select=givenName,surname,mail,userPrincipalName").await?.json().await?;
                        Ok(json!({
                            "firstName": v["givenName"], "lastName": v["surname"],
                            "email": v["mail"].as_str().filter(|m| !m.is_empty()).or(v["userPrincipalName"].as_str()).unwrap_or_default(),
                        }))
                    }
                    "unregister" => {
                        let reg = api::events::my_registration(&client, &s("id")).await?;
                        let rid = reg.get("registrationId").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                        api::events::unregister(&client, &s("id"), &rid).await?;
                        tracing::info!("events: registration cancelled");
                        Ok(json!({ "ok": true }))
                    }
                    // Share's Copy embed code for a published town hall.
                    "embedCode" => Ok(json!({ "code": api::events::embed_code(&s("id")) })),
                    "seeMore" => api::events::see_more(&client, &s("section"), &s("skip")).await,
                    "event" => api::events::event_form(&client, &s("id")).await,
                    "update" => {
                        let e: api::events::NewEvent = serde_json::from_value(p.clone()).unwrap_or_default();
                        api::events::update(&client, &s("id"), &e).await?;
                        tracing::info!("events: event updated");
                        Ok(json!({ "ok": true }))
                    }
                    "patch" => {
                        api::events::patch(&client, &s("id"), &p["body"]).await?;
                        Ok(json!({ "ok": true }))
                    }
                    "duplicate" => {
                        let e: api::events::NewEvent = serde_json::from_value(p.clone()).unwrap_or_default();
                        let r = api::events::duplicate(&client, &s("sourceId"), &e).await?;
                        tracing::info!(state = %r["state"], "events: event duplicated");
                        Ok(r)
                    }
                    "saveTemplate" => {
                        let e: api::events::NewEvent = serde_json::from_value(p["event"].clone()).unwrap_or_default();
                        let r = api::events::save_as_template(&client, &s("id"), &e, &s("name"), &s("templateDescription")).await?;
                        tracing::info!("events: template saved");
                        Ok(r)
                    }
                    "updateTemplate" => {
                        let e: api::events::NewEvent = serde_json::from_value(p["event"].clone()).unwrap_or_default();
                        api::events::update_template(&client, &s("id"), &e, &s("name"), &s("templateDescription")).await?;
                        Ok(json!({ "ok": true }))
                    }
                    "templates" => api::events::templates(&client).await,
                    "deleteTemplate" => {
                        api::events::delete_template(&client, &s("id")).await?;
                        tracing::info!("events: template deleted");
                        Ok(json!({ "ok": true }))
                    }
                    "options" => api::events::template_options(&client, p.get("townHall").and_then(|v| v.as_bool()).unwrap_or(false)).await,
                    "searchPeople" => Ok(json!({ "query": s("query"), "kind": s("kind"),
                                                 "people": api::events::search_people(&client, &s("kind"), &s("query")).await? })),
                    "searchRooms" => Ok(json!({ "query": s("query"),
                                                "rooms": api::events::search_rooms(&client, &s("query"), &s("start"), &s("end"), &s("zone")).await? })),
                    "joinDetails" => Ok(json!({ "html": api::events::join_details(&s("link")).await? })),
                    "integrations" => Ok(json!({ "items": api::events::integrations() })),
                    "zones" => Ok(json!({ "zones": api::events::zones(), "local": api::events::local_zone_key() })),
                    "pinned" => Ok(json!({ "pinned": api::events::is_pinned(&client).await? })),
                    "pin" => {
                        let on = p.get("on").and_then(|v| v.as_bool()).unwrap_or(false);
                        api::events::set_pinned(&client, on).await?;
                        tracing::info!(on, "events: app bar pin synced");
                        Ok(json!({ "pinned": on }))
                    }
                    "emailTemplates" => api::events::email_templates(&client, &s("id")).await,
                    "emailTemplate" => api::events::email_template(&client, &s("id"), &s("templateId")).await,
                    "saveEmailTemplate" => {
                        api::events::update_email_template(&client, &s("id"), &s("templateId"), p.get("template").unwrap_or(&json!({}))).await
                    }
                    // Your events policy and Events' ECS gates (email
                    // editing, immersive collections).
                    "policy" => {
                        let pol = api::custom_emoji::effective_policies(&client, &["teamsEventsPolicy"]).await.unwrap_or_default();
                        let find = |k: &str| -> Option<serde_json::Value> {
                            fn walk(v: &serde_json::Value, k: &str) -> Option<serde_json::Value> {
                                match v {
                                    serde_json::Value::Object(o) => o.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, x)| x.clone())
                                        .or_else(|| o.values().find_map(|x| walk(x, k))),
                                    serde_json::Value::Array(a) => a.iter().find_map(|x| walk(x, k)),
                                    _ => None,
                                }
                            }
                            walk(&pol, k)
                        };
                        let flag = api::ecs::setting("virtualEvents", "enableImmersiveContentManagementInMeetApp");
                        let immersive = find("immersiveEvents");
                        let editing = find("allowEmailEditing");
                        tracing::info!(?flag, ?immersive, ?editing, "events: policy");
                        Ok(json!({ "immersiveCollections": api::immersive::management_enabled(flag.as_ref(), immersive.as_ref()),
                                   "emailEditing": editing.as_ref().and_then(|v| v.as_str()).is_some_and(|v| v.eq_ignore_ascii_case("enabled")) }))
                    }
                    "theme" => api::events::theme(&client, &s("id")).await,
                    "setThemeColor" => api::events::set_theme_color(&client, &s("id"), &s("eTag"), &s("color")).await,
                    "setThemeImage" => {
                        let path = s("path");
                        let path = crate::link_gate::file_url_to_path_string(&path);
                        let bytes = std::fs::read(&path).context("The image")?;
                        api::events::set_theme_image(&client, &s("id"), &s("eTag"), &s("which"), &s("current"), &bytes).await
                    }
                    "collections" => api::immersive::list(&client).await,
                    "collection" => api::immersive::get(&s("id")).await,
                    "createCollection" => api::immersive::create(&s("name"), &s("description")).await,
                    "updateCollection" => api::immersive::update(&s("id"), &s("name"), &s("description")).await,
                    "deleteCollection" => api::immersive::delete(&s("id")).await.map(|_| json!({ "deleted": true })),
                    "collectionPeople" => api::immersive::people(&client, &s("id")).await,
                    "addCollectionPeople" => {
                        let ids = |k: &str| -> Vec<String> {
                            p.get(k).and_then(|v| v.as_array()).into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect()
                        };
                        api::immersive::add_people(&s("id"), &ids("owners"), &ids("members")).await.map(|_| json!({ "added": true }))
                    }
                    "changeCollectionPerson" => {
                        api::immersive::change_person(&s("id"), &s("user"), &s("what")).await.map(|_| json!({ "changed": true }))
                    }
                    // Meeting Recaps (Events' View audio recaps).
                    "podcasts" => api::recaps::podcasts(&notes_region(&client)).await,
                    "recapMeetings" => {
                        let from = p.get("from").and_then(|v| v.as_i64()).unwrap_or(0);
                        let days = p.get("days").and_then(|v| v.as_i64()).unwrap_or(14).clamp(1, 14);
                        api::recaps::meetings(&notes_region(&client), from, days).await
                    }
                    // An audio recap's transcript: its caption file read with
                    // the file's own site token (Teams' useTranscriptData).
                    "podcastCaptions" => {
                        let url = s("url");
                        let origin = teams_cli::auth::token_hosts::ensure_sharepoint(&url).context("Not a file address")?;
                        let u = reqwest::Url::parse(url.trim())?;
                        let token = teams_cli::auth::oauth::access_token_for(&format!("{origin}/.default")).await?;
                        let r = teams_cli::auth::token_hosts::http_client().get(u).bearer_auth(token).send().await?;
                        anyhow::ensure!(r.status().is_success(), "The transcript answered {}", r.status());
                        Ok(json!({ "text": r.text().await? }))
                    }
                    // Listen on mobile's QR code (Teams' audio recap
                    // dialog: qrcode-svg of the recap's meetingpodcast link,
                    // error correction L, 4 modules of quiet zone).
                    "podcastQr" => {
                        let id = s("id");
                        anyhow::ensure!(!id.is_empty(), "No audio recap");
                        let link = api::podcast::mobile_link(&id);
                        Ok(json!({ "link": link, "rows": crate::room_host::qr_rows_at(&link, qrcode::EcLevel::L) }))
                    }
                    // Whether you have Copilot (Teams' recapEntitlement
                    // COPILOT): Home's checkboxes and audio recaps.
                    "recapEntitlement" => {
                        let copilot = api::ecs::license(&client).await.and_then(|l| l["isCopilot"].as_bool()).unwrap_or(false);
                        Ok(json!({ "copilot": copilot }))
                    }
                    // How many attendance reports a meeting has (a recap
                    // window's Shared files list Attendance when it has
                    // one; Teams' meetingThreadProperties.hasAttendanceReport).
                    "recapAttendance" => {
                        let reports = api::attendance::history(&client, &s("thread"), &s("organizer"), None).await?;
                        Ok(json!({ "reports": reports.len() }))
                    }
                    // A meeting chat's meeting for a chat shown in a window
                    // of its own (the main window's chat_meeting_json is
                    // the chat shown there): null when the thread has none.
                    "chatMeeting" => {
                        let thread = s("thread");
                        anyhow::ensure!(thread.starts_with("19:meeting_"), "Not a meeting chat");
                        let m = retry_throttled(|| async { api::chat_meeting(&client, &thread).await }).await?;
                        Ok(serde_json::to_value(m)?)
                    }
                    // Its members with their presence (as chat_members_json
                    // for the main window's chat): the header's roster count.
                    "chatMembers" => {
                        let thread = s("thread");
                        anyhow::ensure!(thread.starts_with("19:") && !thread.ends_with("@thread.tacv2"), "Not a chat");
                        let text = retry_throttled(|| members_with_presence(&thread)).await?;
                        Ok(serde_json::from_str(&text)?)
                    }
                    // The people a channel's @ suggests (TASK-0413): its
                    // roster thread's first members with nothing typed,
                    // else the profile service's search of it.
                    "mentionPeople" => {
                        let (thread, query) = (s("thread"), s("query"));
                        let people = retry_throttled(|| api::channels::mention_people(&client, &thread, &query)).await?;
                        Ok(json!({ "thread": thread, "query": query, "people": people }))
                    }
                    // The team and channels a channel's @ offers (TASK-0416):
                    // from the team's thread (a private or shared channel's
                    // own), whether you may mention them and its channels.
                    "mentionChannels" => {
                        let thread = s("thread");
                        let owner = p.get("owner").and_then(|v| v.as_bool()).unwrap_or(false);
                        let v = retry_throttled(|| api::channels::mention_channels(&client, &thread, owner)).await?;
                        Ok(json!({ "thread": thread, "result": v }))
                    }
                    // The team's bots a channel's @ offers (TASK-0422,
                    // TASK-0426), or a group chat's (`chat`, TASK-0427), in
                    // Teams' order with their states and commands, and their
                    // pictures as local files (the app CDN's octet-stream
                    // icons).
                    "mentionBots" => {
                        let thread = s("thread");
                        let chat = p.get("chat").and_then(|v| v.as_bool()).unwrap_or(false);
                        let preconsented = p.get("preconsented").and_then(|v| v.as_bool()).unwrap_or(true);
                        let bots = if chat {
                            retry_throttled(|| api::store_content::mention_chat_bots(&client, &thread, preconsented)).await?
                        } else {
                            retry_throttled(|| api::store_content::mention_bots(&client, &thread)).await?
                        };
                        let mut out = Vec::new();
                        // Bots whose app the organization's policy blocks,
                        // and Copilot's chat agents while it turns Copilot
                        // off, aren't offered.
                        let policy = teams_cli::policy::current();
                        let copilot_agents = api::store_content::chat_agent_copilot_ids();
                        let is_copilot = |b: &api::store_content::MentionBot| {
                            copilot_agents.iter().any(|c| c.eq_ignore_ascii_case(&b.app_id) || c.eq_ignore_ascii_case(&b.bot_id))
                        };
                        for mut b in bots.into_iter().filter(|b| policy.app_allowed(&b.app_id, false) && (policy.copilot_allowed() || !is_copilot(b))) {
                            // (As the channel's agents: https only.)
                            b.icon = https_icon(&b.icon);
                            if !b.icon.is_empty()
                                && let Ok(path) = public_image_file(&client, &b.icon).await
                            {
                                b.icon = format!("file://{}", path.display());
                            }
                            out.push(mention_bot_json(&b));
                        }
                        Ok(json!({ "thread": thread, "bots": out }))
                    }
                    // A recording's 126 x 72 thumbnail (Teams' Graph
                    // `drives/{d}/items/{i}/thumbnails/0/c126x72/content`),
                    // cached; its local path.
                    "recordingThumb" => {
                        let (d, i) = (s("driveId"), s("itemId"));
                        let ok = |x: &str| !x.is_empty() && x.chars().all(|c| c.is_ascii_alphanumeric() || "!-_".contains(c));
                        anyhow::ensure!(ok(&d) && ok(&i), "Not a drive file");
                        let base = std::env::var_os("XDG_CACHE_HOME")
                            .map(std::path::PathBuf::from)
                            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))
                            .ok_or_else(|| anyhow::anyhow!("No cache directory"))?;
                        let dir = base.join("ost").join("images");
                        let path = dir.join(format!("recthumb-{}.jpg", i.replace('!', "_")));
                        if !path.exists() {
                            let r = client.graph_get(&format!("/drives/{d}/items/{i}/thumbnails/0/c126x72/content")).await?;
                            anyhow::ensure!(r.status().is_success(), "The thumbnail answered {}", r.status());
                            let bytes = r.bytes().await?;
                            std::fs::create_dir_all(&dir)?;
                            std::fs::write(&path, &bytes)?;
                        }
                        Ok(json!({ "path": path.display().to_string() }))
                    }
                    // A recap card's recap: the meeting it belongs to, the
                    // recording's player and its transcript.
                    "recapOpen" => {
                        let mut r: api::recaps::RecapRef = serde_json::from_value(p.get("recap").cloned().unwrap_or_default()).unwrap_or_default();
                        if r.tenant_id.is_empty() {
                            r.tenant_id = client.tenant_id().unwrap_or_default();
                        }
                        // (A meeting with only a transcript: its recap is the
                        // transcript's file, which the artifacts service names.)
                        if (r.thread_id.is_empty() || r.organizer_id.is_empty() || (r.item_id.is_empty() && r.recap_id.is_empty()))
                            && let Err(e) = api::recaps::resolve(&notes_region(&client), &mut r).await
                        {
                            tracing::warn!("recap's meeting: {}", short_error(&e));
                        }
                        r.recap_id = r.recap_id();
                        // What the card didn't carry (a transcript-only
                        // recap's card has no organizer or times): Teams reads
                        // the organizer, subject and times from the catch-up.
                        if (r.organizer_id.is_empty() || r.start_ms == 0 || r.subject.is_empty()) && !r.recap_id.is_empty() {
                            let oid = client.object_id().unwrap_or_default();
                            if let Ok(v) = api::recaps::catch_up(&oid, &r.tenant_id, &r.recap_id).await {
                                api::recaps::fill_from_catch_up(&mut r, &v);
                            }
                        }
                        let recording = api::recaps::has_recording(&r);
                        tracing::info!(recording, file = !r.item_id.is_empty(), recap_id = !r.recap_id.is_empty(), "recap opened");
                        // A transcript-only recap has no player (Teams shows
                        // no recording card then).
                        let player = if recording { api::recaps::player_url(&client, &r.drive_id, &r.item_id).await } else { Err(anyhow::anyhow!("No recording")) };
                        let transcript = api::recaps::transcript(&client, &r.drive_id, &r.item_id).await.unwrap_or_default();
                        // Teams' Audio recap button (991291 AudioRecapButton):
                        // podcasts on (ECS calling enablePodcastEntry and a
                        // Copilot licence), a recording-and-transcript or
                        // ODSP-transcript recap with its meeting and transcripts.
                        let podcasts_on = api::ecs::setting("calling", "enablePodcastEntry").and_then(|v| v.as_bool()).unwrap_or(false)
                            && !api::ecs::setting("meetingRecap", "forceDisableIntelligentRecap").and_then(|v| v.as_bool()).unwrap_or(false)
                            && api::ecs::license(&client).await.and_then(|l| l["isCopilot"].as_bool()).unwrap_or(false);
                        let audio = podcasts_on
                            && matches!(r.recap_type.as_str(), "RecordingAndTranscript" | "ODSPTranscript" | "Transcript")
                            && (!r.ical_uid.is_empty() || !r.call_id.is_empty())
                            && !transcript.is_empty();
                        // The meeting's notes, when it has them (Teams' Notes
                        // shows them; otherwise its Add notes).
                        let notes = api::meeting_notes::read_notes(&notes_region(&client), &r.organizer_id, &r.tenant_id, &r.ical_uid, &r.thread_id).await.unwrap_or_else(|e| {
                            tracing::info!("recap notes: {}", short_error(&e));
                            String::new()
                        });
                        let mut out = json!({
                            "recap": r, "link": api::recaps::recap_link(&r), "recording": recording, "audioRecap": audio, "notesUrl": notes,
                            "player": player.as_ref().map(String::as_str).unwrap_or_default(),
                            "playerError": player.as_ref().err().map(short_error).unwrap_or_default(),
                            "transcript": transcript,
                        });
                        // A meeting that hid attendees' names (this session):
                        // its transcript's speakers as it allowed (TASK-0642).
                        if let Some(mask) = crate::backend::identity_mask::for_chat(&r.thread_id) {
                            mask.scrub(&mut out, false);
                            if let Some(list) = out["transcript"].as_array_mut() {
                                list.iter_mut().for_each(|e| mask.bare_name(e, "speaker"));
                            }
                        }
                        Ok(out)
                    }
                    // Audio recap (Teams' AudioRecapButton): an audio recap
                    // of the meeting already made for these transcripts, or a
                    // new one made over AugLoop; answers once it's done or
                    // failed.
                    "recapAudio" => {
                        let mut r: api::recaps::RecapRef = serde_json::from_value(p.get("recap").cloned().unwrap_or_default()).unwrap_or_default();
                        let region = notes_region(&client);
                        let (_, found) = api::recaps::resolve_contents(&region, &mut r).await?;
                        let c = found.ok_or_else(|| anyhow::anyhow!("The meeting's artifacts weren't found"))?;
                        let event_id = api::calendar::event_id_by_ical_uid(&client, &r.ical_uid).await.unwrap_or_default();
                        let m = api::podcast::Meeting {
                            event_id, subject: r.subject.clone(), organizer_name: c.organizer_name.clone(), organizer_id: r.organizer_id.clone(),
                            thread_id: r.thread_id.clone(), ical_uid: r.ical_uid.clone(), start_ms: r.start_ms, end_ms: r.end_ms, transcripts: c.transcripts.clone(),
                        };
                        anyhow::ensure!(!m.transcripts.is_empty(), "No transcripts");
                        if let Some(existing) = api::recaps::podcast_consume(&region, &api::podcast::consume_query(&m, "en-US", "formal")).await? {
                            tracing::info!("audio recap: existing");
                            return Ok(json!({ "status": "COMPLETED", "message": "", "podcast": existing, "existing": true }));
                        }
                        let g = api::podcast::generate(&m, &app_locale()).await?;
                        tracing::info!(status = %g.status, message = %g.message, "audio recap generated");
                        Ok(json!({ "status": g.status, "message": g.message, "noInsight": api::podcast::no_insight(&g.message), "podcast": g.podcast }))
                    }
                    // The event page's Highlights (api::event_highlights): the
                    // meeting's recordings and highlights file; with
                    // "create", the highlights file made when it has none
                    // (Teams' createHighlights on opening the tab).
                    "highlights" => {
                        let region = notes_region(&client);
                        let (oid, tid) = (client.object_id().unwrap_or_default(), client.tenant_id().unwrap_or_default());
                        let thread = s("threadId");
                        let start_ms = teams_cli::clock::parse_instant(&s("start")).map(teams_cli::clock::millis).unwrap_or_else(teams_cli::clock::now_ms);
                        // The recordings from the day's contents; the
                        // highlights file from the meeting's own (V3) list.
                        let read = || async {
                            let mut v = api::event_highlights::artifacts(&region, start_ms).await?;
                            // The meeting's iCalUid and organizer as the day's
                            // contents name them (the V3 list wants both).
                            let info = v["value"].as_array().into_iter().flatten().find(|m| m.pointer("/threadInfo/threadId").and_then(|t| t.as_str()) == Some(thread.as_str())).map(|m| m["threadInfo"].clone()).unwrap_or_default();
                            let ical = info["iCalUid"].as_str().unwrap_or_default().to_string();
                            let org = info.pointer("/organizer/id").or_else(|| info.pointer("/organizerId")).and_then(|o| o.as_str()).unwrap_or(&oid).split('@').next().unwrap_or_default().to_string();
                            match api::event_highlights::artifacts_v3(&region, &thread, &ical, &org, &tid).await {
                                Ok(v3) => {
                                    if let (Some(list), Some(extra)) = (v.get_mut("value").and_then(|l| l.as_array_mut()), v3["value"].as_array()) {
                                        // Only its Highlights: the recordings are already there.
                                        for e in extra {
                                            let hl: Vec<serde_json::Value> = e["resources"].as_array().into_iter().flatten().filter(|r| r["type"].as_str().is_some_and(|t| t.eq_ignore_ascii_case("highlights"))).cloned().collect();
                                            list.push(json!({ "threadInfo": e["threadInfo"].clone(), "resources": hl }));
                                        }
                                    }
                                }
                                Err(e) => tracing::info!("event highlights: meeting contents: {}", short_error(&e)),
                            }
                            anyhow::Ok(v)
                        };
                        let mut v = read().await?;
                        let (mut recs, mut lf, mut transcripts) = api::event_highlights::artifacts_with_transcripts(&v, &thread);
                        let mut created = 0u16;
                        if lf.is_none() && p.get("create").and_then(|c| c.as_bool()).unwrap_or(false) {
                            created = api::event_highlights::create(&region, &thread, &format!("{oid}@{tid}"), &s("title")).await?;
                            tracing::info!(created, "event highlights: file made");
                            v = read().await?;
                            (recs, lf, transcripts) = api::event_highlights::artifacts_with_transcripts(&v, &thread);
                        }
                        tracing::info!(recordings = recs.len(), highlights = lf.is_some(), loop_location = %lf.as_ref().map(|l| l.location.split('?').next().unwrap_or_default().to_string()).unwrap_or_default(), "event highlights: artifacts");
                        // The picked recording's player (Teams' OnePlayer
                        // preview of the file), else the latest one's.
                        let want = s("recordingItem");
                        // A video picked from OneDrive (not one of the
                        // meeting's recordings) plays as itself.
                        let picked_file = (!want.is_empty() && !s("recordingDrive").is_empty() && !recs.iter().any(|r| r.item_id == want))
                            .then(|| api::event_highlights::Recording { drive_id: s("recordingDrive"), item_id: want.clone(), ..Default::default() });
                        let pick = picked_file.as_ref().or_else(|| recs.iter().find(|r| !want.is_empty() && r.item_id == want)).or(recs.first());
                        let player = match pick {
                            Some(r) => api::recaps::player_url(&client, &r.drive_id, &r.item_id).await.unwrap_or_else(|e| {
                                tracing::info!("event highlights player: {}", short_error(&e));
                                String::new()
                            }),
                            None => String::new(),
                        };
                        // The highlights page's link as Loop opens it: the
                        // file's organization edit link with its nav.
                        let loop_url = match &lf {
                            // A highlights file is kept in Teams' own storage
                            // and named by its sharing link (`/:fl:/g/
                            // contentstorage/…`): Loop opens that as it is.
                            Some(l) if l.location.contains("/:fl:/") => l.location.clone(),
                            Some(l) if !l.drive_id.is_empty() => {
                                let edit = api::meeting_notes::edit_link(&client, &l.drive_id, &l.item_id).await.unwrap_or_default();
                                if edit.is_empty() { l.location.clone() } else { api::meeting_notes::shared_link(&edit, &l.location) }
                            }
                            _ => String::new(),
                        };
                        // The session's published (or draft) recording, as
                        // Teams' HighlightsOrganizerSessionsQuery reads it.
                        let (session, active) = match s("eventId") {
                            id if id.is_empty() => (String::new(), None),
                            id => match api::events::sessions(&client, &id).await {
                                Ok(v) => api::event_highlights::active_recording(&v),
                                Err(e) => {
                                    tracing::info!("event highlights: sessions: {}", short_error(&e));
                                    (String::new(), None)
                                }
                            },
                        };
                        tracing::info!(session = !session.is_empty(), active = %active.as_ref().and_then(|a| a.pointer("/publishProgress/status")).and_then(|x| x.as_str()).unwrap_or("none"), "event highlights: session recording");
                        Ok(json!({ "recordings": recs, "loop": lf, "created": created, "player": player, "loopUrl": loop_url, "transcripts": transcripts,
                                   "sessionId": session, "active": active }))
                    }
                    // Highlights' draft and Publish (Teams' saveDraft and
                    // addVirtualEventSessionRecording): the picked file
                    // `{id, driveId, name, objectUrl}` sent to the event's
                    // session, a draft or published (with the Loop page's
                    // serialized content when the highlights go with it).
                    // "highlightsReset" is Remove highlights / Cancel publish
                    // (Teams' resetVirtualEventSessionRecordingToDraft: the
                    // recording deleted and added again as a draft).
                    "highlightsSaveDraft" | "highlightsPublish" | "highlightsReset" => {
                        let mut f = p.get("file").cloned().unwrap_or_default();
                        if (f["id"].as_str().unwrap_or_default().is_empty() || f["driveId"].as_str().unwrap_or_default().is_empty())
                            && let Some(url) = f["objectUrl"].as_str().filter(|u| !u.is_empty()).map(str::to_string)
                        {
                            let (drive, item) = api::event_highlights::resolve_file(&client, &url).await?;
                            f["driveId"] = json!(drive);
                            f["id"] = json!(item);
                        }
                        let g = |k: &str| f[k].as_str().unwrap_or_default().to_string();
                        let (event, session) = (s("eventId"), s("sessionId"));
                        anyhow::ensure!(!session.is_empty(), "The event has no session");
                        let duration = api::event_highlights::video_duration(&g("objectUrl"), &g("driveId"), &g("id")).await.unwrap_or_else(|e| {
                            tracing::warn!("event highlights: video length: {}", short_error(&e));
                            None
                        });
                        if kind == "highlightsReset" {
                            api::events::delete_session_recording(&client, &event, &session, &s("recordingId")).await?;
                        }
                        let content = p.get("content").and_then(|c| c.as_str()).filter(|_| kind == "highlightsPublish");
                        let body = api::event_highlights::recording_body(&g("name"), &g("objectUrl"), duration, &g("driveId"), &g("id"), content, kind != "highlightsPublish");
                        tracing::warn!(kind = %kind, has_url = !g("objectUrl").is_empty(), drive = !g("driveId").is_empty(), item = !g("id").is_empty(), duration = ?duration, "event highlights: sending recording");
                        let v = api::events::add_session_recording(&client, &event, &session, &body).await?;
                        tracing::info!(kind = %kind, content = content.map(str::len).unwrap_or(0), status = %v.pointer("/publishProgress/status").and_then(|x| x.as_str()).unwrap_or_default(), "event highlights: recording sent");
                        Ok(json!({ "recording": v, "file": f }))
                    }
                    "highlightsExtend" => {
                        let v = api::events::extend_session_recording(&client, &s("eventId"), &s("sessionId"), &s("recordingId"), api::event_highlights::EXTENSION_DAYS).await?;
                        Ok(json!({ "recording": v }))
                    }
                    // Highlights' Download: the recording's video, or its
                    // transcript as a Word document, into Downloads.
                    "highlightsDownload" => {
                        let dir = download_dir().ok_or_else(|| anyhow::anyhow!("No Downloads folder"))?;
                        let docx = p.get("docx").and_then(|d| d.as_bool()).unwrap_or(false);
                        let path = api::event_highlights::download(&s("location"), docx, &s("name"), &dir).await?;
                        tracing::info!("event highlights: downloaded");
                        Ok(json!({ "path": path.display().to_string() }))
                    }
                    "highlightsGenerate" => {
                        let r = p.get("recording").cloned().unwrap_or_default();
                        let l = p.get("loop").cloned().unwrap_or_default();
                        let g = |v: &serde_json::Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
                        let site = api::event_highlights::site_url(&g(&l, "location"));
                        let sig = api::event_highlights::signal(&s("eventId"), &s("threadId"), &s("language"), (&g(&r, "drive_id"), &g(&r, "item_id")), (&g(&l, "drive_id"), &g(&l, "item_id"), &site));
                        let out = api::event_highlights::generate(sig, &app_locale()).await?;
                        tracing::info!(succeeded = out.succeeded, error = %out.error_code, steps = ?out.steps, "event highlights: generated");
                        Ok(serde_json::to_value(out)?)
                    }
                    // Generate audio recap's Generate (Teams' RecapHome
                    // generateAndPopoutPodcast): the picked meetings (rows of
                    // recapMeetings), the style and language, made over
                    // AugLoop; answers once it's done or failed.
                    "podcastGenerate" => {
                        let rows = p.get("meetings").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                        let ms = |r: &serde_json::Value, k: &str| r[k].as_str().and_then(teams_cli::clock::parse_instant).map(teams_cli::clock::millis).unwrap_or_default();
                        let mut meetings = Vec::new();
                        for r in &rows {
                            let ical = r["iCalUid"].as_str().unwrap_or_default().to_string();
                            let event_id = if ical.is_empty() { String::new() } else { api::calendar::event_id_by_ical_uid(&client, &ical).await.unwrap_or_default() };
                            meetings.push(api::podcast::Meeting {
                                event_id, subject: r["subject"].as_str().unwrap_or_default().into(), organizer_name: r["organizer"].as_str().unwrap_or_default().into(),
                                organizer_id: r["organizerId"].as_str().unwrap_or_default().into(), thread_id: r["threadId"].as_str().unwrap_or_default().into(), ical_uid: ical,
                                start_ms: ms(r, "start"), end_ms: ms(r, "end"),
                                transcripts: serde_json::from_value(r["transcripts"].clone()).unwrap_or_default(),
                            });
                        }
                        anyhow::ensure!(meetings.iter().all(|m| !m.transcripts.is_empty()), "No transcripts");
                        tracing::info!(meetings = meetings.len(), style = %s("style"), "audio recap: generate");
                        let language = Some(s("language")).filter(|l| !l.is_empty()).unwrap_or_else(|| "en-US".into());
                        // Each update while it's made goes to the view (its
                        // chapters, with their audio, come one by one).
                        let (progress_qt, progress_id) = (qt.clone(), format!("{id}:progress"));
                        let progress = move |g: &api::podcast::Generation| {
                            let answer = json!({ "status": g.status, "podcast": g.podcast, "hasChapters": api::podcast::has_chapters(&g.podcast) }).to_string();
                            let id = progress_id.clone();
                            // identity_mask: an audio recap's progress (status and chapters of your recaps, not a meeting's views)
                            let _ = progress_qt.queue(move |mut this| this.as_mut().events_reply(QString::from(id.as_str()), QString::from(answer.as_str())));
                        };
                        let g = api::podcast::generate_multi(&meetings, &s("style"), &language, &app_locale(), &progress).await?;
                        tracing::info!(status = %g.status, message = %g.message, "audio recap generated");
                        Ok(json!({ "status": g.status, "message": g.message, "noInsight": api::podcast::no_insight(&g.message), "podcast": g.podcast }))
                    }
                    // The harness's clean-up (--podcast-cleanup): your audio
                    // recaps made from "OST TEST …" meetings deleted as Teams'
                    // deletePodcasts does.
                    // ··· ▸ Delete (Teams' deletePodcasts of the one recap).
                    "podcastDelete" => {
                        let ids: Vec<String> = p.get("ids").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
                        anyhow::ensure!(!ids.is_empty(), "No audio recap");
                        let deleted = api::podcast::delete(&ids, &app_locale()).await?;
                        anyhow::ensure!(deleted.len() == ids.len(), "Couldn't delete the audio recap");
                        Ok(json!({ "deleted": deleted.len() }))
                    }
                    "podcastCleanup" => {
                        let list = api::recaps::podcasts(&notes_region(&client)).await?;
                        let ids: Vec<String> = list["items"].as_array().into_iter().flatten()
                            // (A meeting can be named "Recording of OST TEST … is now available".)
                            .filter(|p| p.pointer("/params/eventsWithTranscripts/0/event/subject").and_then(|s| s.as_str()).is_some_and(|s| s.starts_with("OST TEST") || s.starts_with("Recording of OST TEST")))
                            .filter_map(|p| p["id"].as_str().map(str::to_string))
                            .collect();
                        let deleted = if ids.is_empty() { Vec::new() } else { api::podcast::delete(&ids, &app_locale()).await? };
                        Ok(json!({ "found": ids.len(), "deleted": deleted.len() }))
                    }
                    // An audio recap's audio (its fullAudioFile, an ODSP
                    // `…/drives/{d}/items/{i}/…/content` address) as a
                    // short-lived download address the player can stream.
                    // An audio recap chapter's audio (an HLS stream of the
                    // recap's file, growing while the chapter is made), served
                    // to the player through a loopback proxy that adds the
                    // site's token as Teams' HLS loader does.
                    "recapChapterAudio" => {
                        let proxy = teams_cli::calling::live_stream::StreamProxy::site(&s("url")).await?;
                        let url = proxy.url.clone();
                        if let Ok(mut p) = RECAP_AUDIO_PROXY.lock() {
                            *p = Some(proxy);
                        }
                        Ok(json!({ "url": url }))
                    }
                    "driveStreamUrl" => {
                        let u = s("url");
                        let part = |k: &str| u.split(k).nth(1).and_then(|r| r.split('/').next()).unwrap_or_default().to_string();
                        let (d, i) = (part("/drives/"), part("/items/"));
                        let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "!-_".contains(c));
                        anyhow::ensure!(ok(&d) && ok(&i), "Not a drive file");
                        // (Graph leaves the download address out under $select.)
                        let r = client.graph_get(&format!("/drives/{d}/items/{i}")).await?;
                        let status = r.status();
                        let v: serde_json::Value = r.json().await.unwrap_or_default();
                        let url = v.get("@microsoft.graph.downloadUrl").and_then(|x| x.as_str()).unwrap_or_default();
                        anyhow::ensure!(!url.is_empty(), "The audio answered {status}");
                        Ok(json!({ "url": url }))
                    }
                    // The recap window's extras: the recording's file facts
                    // (Open in Clipchamp's address, Manage's download and
                    // expiration) and whether Copilot is offered.
                    "recapExtras" => {
                        let r: api::recaps::RecapRef = serde_json::from_value(p.get("recap").cloned().unwrap_or_default()).unwrap_or_default();
                        let info = api::recaps::file_info(&client, &r.drive_id, &r.item_id).await?;
                        let web = info["webUrl"].as_str().unwrap_or_default();
                        let days = api::recaps::remaining_days(info["expiration"].as_str().unwrap_or_default(), jiff::Timestamp::now());
                        let copilot = api::ecs::license(&client).await.and_then(|l| l["isCopilot"].as_bool()).unwrap_or(false);
                        Ok(json!({
                            "file": info, "clipchamp": if web.is_empty() { String::new() } else { api::recaps::clipchamp_url(web) },
                            "remainingDays": days, "copilot": copilot,
                        }))
                    }
                    // Manage ▸ Expires in ▸ Extend by 60 days (from the
                    // current expiration) / Remove expiration.
                    "recapExpiry" => {
                        let site = s("site");
                        let path = s("path");
                        let date = if p.get("remove").and_then(|v| v.as_bool()).unwrap_or(false) {
                            None
                        } else {
                            let from = teams_cli::clock::parse_instant(&s("expiration")).unwrap_or_else(jiff::Timestamp::now);
                            Some(teams_cli::clock::iso_ms(from + teams_cli::clock::days(60)))
                        };
                        api::recaps::set_expiration(&site, &path, date.as_deref()).await?;
                        Ok(json!({ "expiration": date }))
                    }
                    // Mentions: the catch-up service's mentions of you.
                    "recapMentions" => {
                        let r: api::recaps::RecapRef = serde_json::from_value(p.get("recap").cloned().unwrap_or_default()).unwrap_or_default();
                        let oid = client.object_id().unwrap_or_default();
                        let tid = client.tenant_id().unwrap_or_default();
                        // Teams' EntityId: the recap id.
                        api::recaps::mentions(&oid, &tid, &r.recap_id()).await
                    }
                    // AI summary: the catch-up service's meeting notes and
                    // follow-up tasks.
                    "recapAINotes" => {
                        let r: api::recaps::RecapRef = serde_json::from_value(p.get("recap").cloned().unwrap_or_default()).unwrap_or_default();
                        let oid = client.object_id().unwrap_or_default();
                        let tid = client.tenant_id().unwrap_or_default();
                        api::recaps::ai_notes(&oid, &tid, &r.recap_id()).await
                    }
                    // Custom summary: your templates ({id, name}), and a
                    // summary in a template's format: a built-in's key, one
                    // of yours (`templateId`: its text, fetched as Teams
                    // does, in Teams' recap prompt), or Create template's
                    // Preview (`text`, put in the same prompt).
                    // ECS meetingRecap: Teams hides Project update
                    // (hideCustomSummaryProjectUpdate) and offers Create
                    // template (enableCreateTemplateInRecap).
                    "recapTemplates" => {
                        let flag = |k: &str| api::ecs::setting("meetingRecap", k).and_then(|v| v.as_bool());
                        Ok(json!({ "templates": api::recaps::summary_templates(&client).await?,
                                   "hideProjectUpdate": flag("hideCustomSummaryProjectUpdate").unwrap_or(false),
                                   "createTemplate": flag("enableCreateTemplateInRecap").unwrap_or(true) }))
                    }
                    "recapSummary" => {
                        let mut r: api::recaps::RecapRef = serde_json::from_value(p.get("recap").cloned().unwrap_or_default()).unwrap_or_default();
                        if r.tenant_id.is_empty() {
                            r.tenant_id = client.tenant_id().unwrap_or_default();
                        }
                        let oid = client.object_id().unwrap_or_default();
                        let recap_id = r.recap_id();
                        // The meeting summary's language (Teams reads it from
                        // the recap's catch-up), for the prompts and the locale.
                        let language = match api::recaps::catch_up(&oid, &r.tenant_id, &recap_id).await {
                            Ok(v) => api::recaps::summary_language(&v),
                            Err(_) => String::new(),
                        };
                        let message = if !s("templateId").is_empty() {
                            let t = api::recaps::template_content(&client, &s("templateId")).await?;
                            anyhow::ensure!(!t.is_empty(), "The template is empty");
                            api::recaps::saved_template_prompt(&t)
                        } else if p.get("text").and_then(|v| v.as_str()).is_some() {
                            api::recaps::saved_template_prompt(&s("text"))
                        } else {
                            api::recaps::catalyst_message(&s("key"), &language)
                        };
                        // ECS meetingRecap enableCustomSummaryCurrentCallGrounding:
                        // no iCalUid (grounded on the call); else it in capitals.
                        let current_call = api::ecs::setting("meetingRecap", "enableCustomSummaryCurrentCallGrounding").and_then(|v| v.as_bool()).unwrap_or(false);
                        let ical = if current_call { String::new() } else { r.ical_uid.to_uppercase() };
                        // Teams' vroomId: the recap id.
                        let text = api::recaps::custom_summary(&r, &recap_id, &ical, &message, &language, &oid, &r.tenant_id).await?;
                        Ok(json!({ "text": text }))
                    }
                    // Your templates' Edit, Share, Save and Apply, Rename and
                    // Delete (Teams' OneDrive template calls).
                    "recapTemplateContent" => Ok(json!({ "content": api::recaps::template_content(&client, &s("id")).await? })),
                    "recapTemplateCreate" => Ok(json!({ "id": api::recaps::create_template(&client, &s("name"), &s("template")).await? })),
                    "recapTemplateUpdate" => {
                        let name = p.get("name").and_then(|v| v.as_str());
                        let template = p.get("template").and_then(|v| v.as_str());
                        api::recaps::update_template(&client, &s("id"), name, template).await?;
                        Ok(json!({ "updated": true }))
                    }
                    "recapTemplateDelete" => api::recaps::delete_template(&client, &s("id")).await.map(|_| json!({ "deleted": true })),
                    // Notes ▸ Add notes: Teams' meeting-notes service makes
                    // (or gives) the meeting's Loop notes.
                    "recapNotes" => {
                        let r: api::recaps::RecapRef = serde_json::from_value(p.get("recap").cloned().unwrap_or_default()).unwrap_or_default();
                        let tid = if r.tenant_id.is_empty() { client.tenant_id().unwrap_or_default() } else { r.tenant_id.clone() };
                        let mut m = api::meeting_notes::Meeting {
                            thread_id: r.thread_id.clone(),
                            organizer: if r.organizer_id.is_empty() { String::new() } else { format!("{}@{tid}", r.organizer_id) },
                            meeting_title: r.subject.clone(),
                            meeting_url: String::new(),
                            i_cal_uid: r.ical_uid.clone(),
                        };
                        api::meeting_notes::fill_from_chat(&client, &mut m).await;
                        let url = api::meeting_notes::get_or_create(&m).await?;
                        Ok(json!({ "url": url }))
                    }
                    // Copilot asked from search ("Ask Copilot about …"): the
                    // Microsoft 365 Copilot app in the results' right pane,
                    // with the query as its prompt (TASK-0165).
                    // People ▸ Add contact: Teams' picker (the directory's
                    // people, and the number the text reads as).
                    "contactsSearch" => {
                        let q = s("q");
                        let people = api::contacts::search_people(&client, &q).await?;
                        Ok(json!({ "q": q, "people": people, "number": api::contacts::typed_number(&q) }))
                    }
                    // A call's People picker: the Teams user the typed
                    // number belongs to, shown in the number's place as
                    // Teams' pstnLookupHelper does (TASK-0568); none when
                    // it's no one's.
                    "pickerNumberPerson" => {
                        let (q, mri) = (s("q"), s("mri"));
                        let person = match mri.strip_prefix("4:").filter(|n| is_e164(n)) {
                            Some(number) => api::directory::phone_person(&client, number).await?,
                            None => None,
                        };
                        Ok(json!({ "q": q, "mri": mri, "person": person }))
                    }
                    // OneDrive ▸ For you ▸ Summarize: the file as OneDrive's
                    // Copilot pane takes it (updateDataSources), and where
                    // its chat page is (your OneDrive's site).
                    "odspChatSource" => {
                        // OneDrive's Copilot pane: not while the
                        // organization's policy turns Copilot off.
                        anyhow::ensure!(
                            teams_cli::policy::current().copilot_allowed(),
                            tr("Copilot is turned off by your organization.")
                        );
                        let site = api::app_host::sharepoint_host(&client).await;
                        let my_site = site.strip_suffix(".sharepoint.com").map(|t| format!("{t}-my.sharepoint.com")).unwrap_or_default();
                        // (No item: the folder header's Copilot ▸ Ask a
                        // question, a chat about your files with none picked.)
                        let source = if s("item_id").is_empty() {
                            serde_json::Value::Null
                        } else {
                            api::drive::copilot_source(&client, &s("drive_id"), &s("item_id")).await?
                        };
                        let web_url = api::drive::personal_web_url(&client).await.unwrap_or_default();
                        // Teams' OneDrive's configure options for the page
                        // (its chat settings and Fluent theme, captured on
                        // winpc 2026-11-26), and what the pane needs to host
                        // OneDrive's knowledge agent (TASK-0379) when the
                        // chat page's context turns it on (the pane then
                        // sets chatConfig.isKnowledgeAgent, as Teams' host).
                        let configure: serde_json::Value = serde_json::from_str(include_str!("odsp_chat_configure.json")).unwrap_or_default();
                        let ka = odsp_ka_setup(&client).await;
                        Ok(json!({ "my_site": my_site, "source": source, "web_url": web_url, "configure": configure, "ka": ka }))
                    }
                    // OneDrive's knowledge agent (TASK-0379): its state and
                    // the tools to register; and Copilot's execute_plan, run in the
                    // sandbox (progress goes out as `{id}#progress`).
                    "odspKaSetup" => Ok(odsp_ka_setup(&client).await),
                    "odspKaRun" => odsp_ka_run(&client, &id, &s("args"), &s("conversationId"), qt.clone()).await,
                    "searchCopilot" => {
                        let oid = client.object_id().unwrap_or_default();
                        let tid = client.tenant_id().unwrap_or_default();
                        let site = api::app_host::sharepoint_host(&client).await;
                        let m = api::meeting_copilot::Meeting {
                            user_oid: oid,
                            tenant_id: tid,
                            my_site: site.strip_suffix(".sharepoint.com").map(|t| format!("{t}-my.sharepoint.com")).unwrap_or_default(),
                            culture: "en-us".into(),
                            theme: s("theme"),
                            app_session: uuid::Uuid::new_v4().to_string(),
                            host_session: uuid::Uuid::new_v4().to_string(),
                            ..Default::default()
                        };
                        let cmmid = api::ecs::setting("Copilot", "copilotEntryPointsCMMIds")
                            .and_then(|v| v.get("searchAutosuggestAskCopilot").and_then(|x| x.as_str()).map(str::to_string))
                            .unwrap_or_else(|| "cmmi7lmhneb".into());
                        Ok(api::meeting_copilot::launch_search(&m, &s("session"), &s("query"), &cmmid))
                    }
                    // Open Copilot in a chat's or a channel thread's header
                    // (TASK-0260): the Microsoft 365 Copilot app beside the
                    // conversation, told the chat, the thread or (a meeting
                    // chat) the meeting.
                    "chatCopilot" => {
                        let oid = client.object_id().unwrap_or_default();
                        let tid = client.tenant_id().unwrap_or_default();
                        let site = api::app_host::sharepoint_host(&client).await;
                        let mut m = api::meeting_copilot::Meeting {
                            user_oid: oid.clone(),
                            tenant_id: tid.clone(),
                            my_site: site.strip_suffix(".sharepoint.com").map(|t| format!("{t}-my.sharepoint.com")).unwrap_or_default(),
                            culture: "en-us".into(),
                            theme: s("theme"),
                            app_session: uuid::Uuid::new_v4().to_string(),
                            host_session: uuid::Uuid::new_v4().to_string(),
                            ..Default::default()
                        };
                        let cmm = |key: &str, dflt: &str| {
                            ["copilot", "Copilot"]
                                .iter()
                                .find_map(|ns| api::ecs::setting(ns, "copilotEntryPointsCMMIds"))
                                .and_then(|v| v.get(key).and_then(|x| x.as_str()).map(str::to_string))
                                .unwrap_or_else(|| dflt.to_string())
                        };
                        let variants = |key: &str| -> Vec<String> {
                            api::ecs::setting("copilot", key)
                                .and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()))
                                .unwrap_or_default()
                        };
                        match s("kind").as_str() {
                            "channel" => {
                                let mut t: api::meeting_copilot::ChannelThread =
                                    serde_json::from_value(p.get("thread").cloned().unwrap_or_default()).unwrap_or_default();
                                if t.tenant_id.is_empty() {
                                    t.tenant_id = tid;
                                }
                                Ok(api::meeting_copilot::launch_channel(
                                    &m,
                                    &t,
                                    &cmm("channelL2", api::meeting_copilot::CHANNEL_L2_CMMID),
                                    &variants("sydneyChannelVariants"),
                                ))
                            }
                            // (A call's Copilot from the Calls app's History
                            // details, "call", reads its meeting the same way.)
                            kind @ ("meeting" | "call") => {
                                let mut r: api::recaps::RecapRef = serde_json::from_value(p.get("recap").cloned().unwrap_or_default()).unwrap_or_default();
                                let transcript = p.get("transcript").and_then(|v| v.as_bool()).unwrap_or(false);
                                let live = p.get("live").and_then(|v| v.as_bool()).unwrap_or(false);
                                // (A meeting with only a transcript: its recap,
                                // Copilot's vroomId, is the transcript's file,
                                // which the artifacts service names.)
                                if r.start_ms > 0
                                    && r.item_id.is_empty()
                                    && r.recap_id.is_empty()
                                    && let Err(e) = api::recaps::resolve(&notes_region(&client), &mut r).await
                                {
                                    tracing::info!("meeting chat Copilot's recap: {}", short_error(&e));
                                }
                                m.thread_id = if r.thread_id.is_empty() { s("chat") } else { r.thread_id.clone() };
                                // (Teams falls back on the thread for a meeting
                                // it has no call of.)
                                m.call_id = if r.call_id.is_empty() { m.thread_id.clone() } else { r.call_id.clone() };
                                m.organizer_id = if r.organizer_id.is_empty() { oid } else { r.organizer_id.clone() };
                                m.organizer_tenant = if r.tenant_id.is_empty() { tid } else { r.tenant_id.clone() };
                                m.ical_uid = r.ical_uid.clone();
                                m.subject = r.subject.clone();
                                let vroom = r.recap_id();
                                if kind == "call" {
                                    let cmmid = cmm("meetingCallsApp", api::meeting_copilot::CALLS_APP_CMMID);
                                    Ok(api::meeting_copilot::launch_calls_app(&m, &vroom, &cmmid))
                                } else {
                                    let cmmid = if transcript {
                                        cmm("meetingChatPanel", api::meeting_copilot::MEETING_CHAT_PANEL_CMMID)
                                    } else {
                                        cmm("chatMeetingChatNoTranscript", api::meeting_copilot::MEETING_CHAT_NO_TRANSCRIPT_CMMID)
                                    };
                                    Ok(api::meeting_copilot::launch_meeting_chat(&m, &vroom, live, transcript, &cmmid, &[]))
                                }
                            }
                            _ => {
                                let unread = p.get("unread").and_then(|v| v.as_i64());
                                Ok(api::meeting_copilot::launch_chat(
                                    &m,
                                    &s("chat"),
                                    unread,
                                    &cmm("chatChatPanel", api::meeting_copilot::CHAT_PANEL_CMMID),
                                    &variants("sydneyChatVariants"),
                                ))
                            }
                        }
                    }
                    // Copilot in the recap: the Microsoft 365 Copilot app as
                    // a side pane (Teams' bizChat variant from a recap card:
                    // entryPoint "Recap", session "Recap").
                    "recapCopilot" => {
                        let r: api::recaps::RecapRef = serde_json::from_value(p.get("recap").cloned().unwrap_or_default()).unwrap_or_default();
                        let oid = client.object_id().unwrap_or_default();
                        let tid = client.tenant_id().unwrap_or_default();
                        let site = api::app_host::sharepoint_host(&client).await;
                        let m = api::meeting_copilot::Meeting {
                            call_id: r.call_id.clone(),
                            thread_id: r.thread_id.clone(),
                            organizer_id: r.organizer_id.clone(),
                            organizer_tenant: if r.tenant_id.is_empty() { tid.clone() } else { r.tenant_id.clone() },
                            ical_uid: r.ical_uid.clone(),
                            message_id: "0".into(),
                            subject: r.subject.clone(),
                            transcript_running: false,
                            user_oid: oid,
                            tenant_id: tid,
                            my_site: site.strip_suffix(".sharepoint.com").map(|t| format!("{t}-my.sharepoint.com")).unwrap_or_default(),
                            culture: "en-us".into(),
                            theme: s("theme"),
                            app_session: uuid::Uuid::new_v4().to_string(),
                            host_session: uuid::Uuid::new_v4().to_string(),
                        };
                        let cmmid = api::ecs::setting("Copilot", "copilotEntryPointsCMMIds")
                            .and_then(|v| v.get("meetingRecap").and_then(|x| x.as_str()).map(str::to_string))
                            .unwrap_or_default();
                        Ok(api::meeting_copilot::launch_recap(&m, &r.item_id, &cmmid))
                    }
                    // A Loop page's See who has access (people, groups and the
                    // widest link of the component's file).
                    "loopAccess" => api::loop_page::access(&client, &s("url")).await,
                    // Shared locations (Teams' Loop control): where the
                    // component was shared, and Add to Loop workspace's page.
                    "loopPlaces" => {
                        let mut v = api::loop_page::shared_locations(&client, &s("url")).await.unwrap_or_else(|e| {
                            tracing::info!("loop shared locations: {}", short_error(&e));
                            json!({ "places": [] })
                        });
                        v["workspace"] = json!(api::loop_page::add_to_workspace_url(&s("url")));
                        Ok(v)
                    }
                    // Share > Copy link: Teams' recap link.
                    "recapLink" => {
                        let mut r: api::recaps::RecapRef = serde_json::from_value(p.get("recap").cloned().unwrap_or_default()).unwrap_or_default();
                        if r.tenant_id.is_empty() {
                            r.tenant_id = client.tenant_id().unwrap_or_default();
                        }
                        if (r.thread_id.is_empty() || r.organizer_id.is_empty())
                            && let Err(e) = api::recaps::resolve(&notes_region(&client), &mut r).await
                        {
                            tracing::warn!("recap's meeting: {}", short_error(&e));
                        }
                        Ok(json!({ "link": api::recaps::recap_link(&r), "recap": r }))
                    }
                    // Share recap access's Give access, and (Notify them in
                    // chat) the message in each one's 1:1 chat.
                    "recapShare" => {
                        let mut r: api::recaps::RecapRef = serde_json::from_value(p.get("recap").cloned().unwrap_or_default()).unwrap_or_default();
                        if r.tenant_id.is_empty() {
                            r.tenant_id = client.tenant_id().unwrap_or_default();
                        }
                        if r.thread_id.is_empty() || r.organizer_id.is_empty() {
                            api::recaps::resolve(&notes_region(&client), &mut r).await?;
                        }
                        let oids: Vec<String> = p.get("people").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
                        let given = api::recaps::share_access(&notes_region(&client), &r, &oids).await?;
                        if p.get("notify").and_then(|v| v.as_bool()).unwrap_or(false) {
                            let me = client.object_id().unwrap_or_default();
                            let (content, links) = api::recaps::share_message(&r, &s("day"), &s("when"));
                            for oid in &given {
                                let mut pair = [me.clone(), oid.clone()];
                                pair.sort();
                                let chat = format!("19:{}_{}@unq.gbl.spaces", pair[0], pair[1]);
                                let url = format!("{}/v1/users/ME/conversations/{}/messages", client.chat_service_url(), chat);
                                let body = json!({
                                    "type": "Message", "conversationid": chat, "content": content,
                                    "messagetype": "RichText/Html", "contenttype": "Text",
                                    "imdisplayname": client.display_name().unwrap_or_default(),
                                    "clientmessageid": api::outbox::new_client_message_id(),
                                    "properties": { "importance": "", "subject": "", "title": "", "cards": "[]", "links": links, "mentions": "[]", "files": "[]", "formatVariant": "TEAMS" },
                                });
                                if let Err(e) = client.chat_post(&url, &body).await {
                                    tracing::warn!("recap share message: {}", short_error(&e));
                                }
                            }
                        }
                        Ok(json!({ "given": given }))
                    }
                    // A personal account's Your profile ▸ Change profile
                    // picture ▸ Save (Teams free's "Profile picture"
                    // dialog): the chosen PNG or JPEG, or Remove's DELETE.
                    "tflSetPicture" => {
                        // (A file URL, its escapes decoded: "My%20Pictures".)
                        let path = crate::link_gate::file_url_to_path(&s("path"));
                        let bytes = std::fs::read(&path).context("The image")?;
                        if let Err(e) = api::personal_settings::picture_check(&bytes) {
                            let code = if bytes.len() > api::personal_settings::PICTURE_MAX_BYTES { "tooBig" } else { "format" };
                            return Ok(json!({ "error": e.to_string(), "code": code }));
                        }
                        api::personal_settings::set_picture(&client, &bytes).await?;
                        Ok(json!({ "ok": true, "me": client.self_mri().unwrap_or_default(), "oid": client.object_id().unwrap_or_default() }))
                    }
                    "tflRemovePicture" => {
                        api::personal_settings::remove_picture(&client).await?;
                        Ok(json!({ "ok": true, "me": client.self_mri().unwrap_or_default(), "oid": client.object_id().unwrap_or_default() }))
                    }
                    // A picture's size and type before it's shown (Teams
                    // says so as soon as it's chosen).
                    "tflCheckPicture" => {
                        // (A file URL, its escapes decoded: "My%20Pictures".)
                        let path = crate::link_gate::file_url_to_path(&s("path"));
                        let bytes = std::fs::read(&path).context("The image")?;
                        Ok(match api::personal_settings::picture_check(&bytes) {
                            Ok(()) => json!({ "ok": true }),
                            Err(_) if bytes.len() > api::personal_settings::PICTURE_MAX_BYTES => json!({ "code": "tooBig" }),
                            Err(_) => json!({ "code": "format" }),
                        })
                    }
                    // The card's More options ▸ Report a concern ▸ Send
                    // (someone on Teams free).
                    "tflReportUser" => {
                        api::tfl_people::report_user(&client, &s("mri"), &s("category"), &s("notes")).await?;
                        Ok(json!({ "ok": true }))
                    }
                    // Synced contacts ▸ From your mobile device: the
                    // contact-sync link and its QR code (Teams'
                    // qrcode.react: error correction Q, 4 modules of quiet
                    // zone; the dialog draws it 213 px in #5B5FC7 with
                    // Teams' logo over the middle).
                    "tflContactSyncQr" => {
                        let v = api::personal_settings::contact_sync_link(&client).await?;
                        let link = v["link"].as_str().unwrap_or_default().to_string();
                        let qr = format!("{link}&laEntry=qrcodeauth");
                        Ok(json!({ "link": format!("{link}&laEntry=copyLink"), "rows": crate::room_host::qr_rows_at(&qr, qrcode::EcLevel::Q) }))
                    }
                    _ => anyhow::bail!("unknown"),
                }
            }
            .await;
            let answer = match r {
                Ok(v) => v.to_string(),
                Err(e) => {
                    tracing::warn!("events {kind}: {}", short_error(&e));
                    json!({ "error": short_error(&e) }).to_string()
                }
            };
            // A reply about a meeting's chat (its thread in the request:
            // `thread`, `threadId`, or a recap's `thread_id`) is masked as
            // that chat is, whatever it holds (TASK-0642): the events
            // channel's one place. A chat's members drop the hidden people.
            let about = ["thread", "threadId"]
                .into_iter()
                .map(s)
                .chain(p.pointer("/recap/thread_id").and_then(|v| v.as_str()).map(str::to_string))
                .find(|t| t.starts_with("19:"));
            let members = kind == "chatMembers";
            let _ = qt.queue(move |mut this| {
                let answer = match &about {
                    // (With the chat's size, hidden people counted: a
                    // pop-out's Everyone; Codex.)
                    Some(thread) if members => identity_mask::members_json(identity_mask::for_chat(thread).as_ref(), &answer),
                    Some(thread) => identity_mask::scrub_chat_json(thread, &answer),
                    None => answer,
                };
                // Meeting Recaps' list: each meeting by its own masking
                // (its speakers by object id, its mentions), not one for the
                // whole list (Codex).
                let answer = if kind == "recapMeetings" {
                    identity_mask::recap_meetings(&answer)
                } else {
                    answer
                };
                // An audio recap (its list and its narration's captions)
                // names a meeting's people with no meeting to go by: the
                // hidden names this session's masks know are taken out
                // (the manual sweep, TASK-0642).
                let answer = if matches!(kind.as_str(), "podcasts" | "podcastCaptions") {
                    identity_mask::scrub_with_every_mask(&answer)
                } else {
                    answer
                };
                // A recap names some people only by name (its transcript's
                // speakers, its tasks' owners): their pass too, with the
                // masking as it is now (Codex).
                let answer = match &about {
                    Some(thread) if kind.starts_with("recap") => identity_mask::recap_bare_names(thread, &answer),
                    _ => answer,
                };
                // Your new picture everywhere it shows.
                if matches!(kind.as_str(), "tflSetPicture" | "tflRemovePicture")
                    && let Ok(v) = serde_json::from_str::<serde_json::Value>(&answer)
                    && let Some(me) = v["me"].as_str().filter(|m| !m.is_empty())
                {
                    this.as_mut().forget_photos(me);
                    // (The title bar asks for "me", cached by your object ID.)
                    if let Some(oid) = v["oid"].as_str().filter(|o| !o.is_empty()) {
                        this.as_mut().forget_photos(oid);
                    }
                    this.as_mut().forget_photos("me");
                }
                // identity_mask: masked above when it is about a meeting's chat
                this.as_mut().events_reply(QString::from(id.as_str()), QString::from(answer.as_str()))
            });
        });
    }

    pub fn call_notes_request(
        self: Pin<&mut Self>,
        kind: &QString,
        id: &QString,
        payload: &QString,
    ) {
        let (kind, id, payload) = (kind.to_string(), id.to_string(), payload.to_string());
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let p: serde_json::Value = serde_json::from_str(&payload).unwrap_or_default();
            let s = |k: &str| p.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
            let r: anyhow::Result<serde_json::Value> = async {
                match kind.as_str() {
                    "resolve" => {
                        NOTES_OPEN.store(true, Ordering::Relaxed);
                        // 1. A link the call already shares.
                        let (shared, leader, ctx) = {
                            let slot = call_slot().lock().await;
                            let call = slot.outgoing.as_ref().context("Not in a call")?;
                            (call.notes().resource_uri.clone(), call.notes().leader, call.notes_context())
                        };
                        if !shared.is_empty() {
                            return Ok(json!({ "url": shared, "source": "call" }));
                        }
                        // The meeting (its chat thread, organizer, title, calendar id).
                        let mut m: api::meeting_notes::Meeting = serde_json::from_value(ctx.clone()).unwrap_or_default();
                        let titled = !m.meeting_title.is_empty();
                        if let Ok(client) = TeamsClient::new().await {
                            api::meeting_notes::fill_from_chat(&client, &mut m).await;
                        }
                        tracing::info!(from_join = titled, titled = !m.meeting_title.is_empty(), "meeting notes: the meeting's title");
                        // 2. A scheduled meeting (it has a calendar id): Teams'
                        // collab object service gives the notes made, or the
                        // claim to make them.
                        if !m.i_cal_uid.is_empty()
                            && let Ok(client) = TeamsClient::new().await {
                                let region = notes_region(&client);
                                let caller = api::meeting_notes::CollabCaller {
                                    user: format!("{}@{}", client.object_id().unwrap_or_default(), client.tenant_id().unwrap_or_default()),
                                    organizer_upn: api::meeting_notes::organizer_upn(&client, &m.organizer).await,
                                };
                                match api::meeting_notes::reserve(&region, &m, &caller, api::meeting_notes::Host::InMeeting).await {
                                    Ok(r) if !r.location.is_empty() => return Ok(json!({ "url": r.location, "source": "collab" })),
                                    Ok(r) if r.is_leader => {
                                        *notes_claim().lock().await = Some((m.clone(), caller, r.secret, region));
                                        return Ok(json!({ "create": true, "title": m.meeting_title, "via": "collab" }));
                                    }
                                    Ok(r) => {
                                        tracing::info!(state = %r.state, "meeting notes: someone else is making them");
                                        return Ok(json!({ "waiting": true }));
                                    }
                                    Err(e) => tracing::info!("meeting notes collab: {}", short_error(&e)),
                                }
                            }
                        // 3. A Meet now (no calendar id): as Teams does (its
                        // meeting-notes service only answers its Copilot bot's
                        // ping and the meeting chat's notes), claim making
                        // them, unless someone already did; the page made is
                        // then shared with the call (collabResources.notes).
                        if m.i_cal_uid.is_empty() {
                            // Teams' createFlow: the call elects who makes
                            // them (collabDetails.collabLeaders); you
                            // acknowledge when nobody is or you were picked,
                            // make them once elected, else wait for the link.
                            let step = {
                                let slot = call_slot().lock().await;
                                let call = slot.outgoing.as_ref().context("Not in a call")?;
                                let me = call.my_endpoint().0;
                                let step = call.notes().meet_now_step(&me);
                                tracing::info!(?step, leaders = ?call.notes().leaders, claimed = leader, "meeting notes: meet now");
                                step
                            };
                            use teams_cli::calling::meeting_notes::MeetNowStep;
                            match step {
                                MeetNowStep::Wait if s("force").is_empty() => return Ok(json!({ "waiting": true })),
                                MeetNowStep::Make => return Ok(json!({ "create": true, "title": m.meeting_title })),
                                _ => {}
                            }
                            let claimed = outgoing_request(|call| call.publish_meeting_states_request(call.notes().claim(), "Meeting notes claim"))
                                .await
                                .unwrap_or_else(|| Err(anyhow::anyhow!("Not in a call")));
                            match claimed {
                                Ok(()) => return Ok(json!({ "create": true, "title": m.meeting_title })),
                                Err(e) => tracing::info!("meeting notes claim: {}", short_error(&e)),
                            }
                        }
                        // 4. Teams' meeting-notes service.
                        match api::meeting_notes::get_or_create(&m).await {
                            Ok(url) => Ok(json!({ "url": url, "source": "service" })),
                            Err(e) => {
                                tracing::info!("meeting notes service: {}", short_error(&e));
                                Err(e)
                            }
                        }
                    }
                    "made" => {
                        let client = TeamsClient::new().await?;
                        let link = api::meeting_notes::edit_link(&client, &s("driveId"), &s("itemId")).await?;
                        let uri = api::meeting_notes::shared_link(&link, &s("componentUrl"));
                        // A scheduled meeting's notes: commit them to the
                        // collab object (Teams' commitresource).
                        if let Some((m, caller, secret, region)) = notes_claim().lock().await.take() {
                            api::meeting_notes::commit(&region, &m, &caller, &secret, &uri, api::meeting_notes::Host::InMeeting).await?;
                            tracing::info!("meeting notes: committed to the collab object");
                            // As Teams: the call refreshes its collab
                            // details, so every participant's meeting
                            // details carry the notes.
                            match outgoing_op(|call| call.update_meeting_settings_op(teams_cli::calling::meeting_notes::refresh_collab_details())).await {
                                Some(Ok(())) => tracing::info!("meeting notes: collab details refresh sent"),
                                Some(Err(e)) => tracing::warn!("meeting notes: collab details refresh: {}", short_error(&e)),
                                None => {}
                            }
                            return Ok(json!({ "url": uri, "source": "made" }));
                        }
                        outgoing_request(|call| {
                            // As Teams' compose container: no secret (OST_NOTES_SECRET=1
                            // adds the call's id, as its leader-ack helper does).
                            let secret = (std::env::var("OST_NOTES_SECRET").as_deref() == Ok("1")).then(|| call.call_id().to_string());
                            call.publish_meeting_states_request(call.notes().share(&uri, secret.as_deref()), "Meeting notes link")
                        })
                        .await
                        .context("Not in a call")??;
                        Ok(json!({ "url": uri, "source": "made" }))
                    }
                    // An invitation's page (TASK-0936): the meeting's notes
                    // from its collab object; with "make", Add an agenda as
                    // Teams' calendar does (reserve them: the notes already
                    // made, or {create, title} to make them, or someone else
                    // is making them).
                    "meetingNotes" => {
                        let client = TeamsClient::new().await?;
                        let region = notes_region(&client);
                        let m = api::meeting_notes::Meeting {
                            thread_id: s("threadId"),
                            organizer: s("organizer"),
                            meeting_title: s("title"),
                            meeting_url: s("joinUrl"),
                            i_cal_uid: s("iCalUid"),
                        };
                        let (oid, tenant) = m.organizer.split_once('@').unwrap_or_default();
                        if s("make").is_empty() {
                            let url = api::meeting_notes::read_notes(&region, oid, tenant, &m.i_cal_uid, &m.thread_id).await?;
                            return Ok(json!({ "url": url, "source": "collab", "iCalUid": m.i_cal_uid }));
                        }
                        let caller = api::meeting_notes::CollabCaller {
                            user: format!("{}@{}", client.object_id().unwrap_or_default(), client.tenant_id().unwrap_or_default()),
                            organizer_upn: api::meeting_notes::organizer_upn(&client, &m.organizer).await,
                        };
                        let r = api::meeting_notes::reserve(&region, &m, &caller, api::meeting_notes::Host::CalendarDetails).await?;
                        if !r.location.is_empty() {
                            Ok(json!({ "url": r.location, "source": "collab", "iCalUid": m.i_cal_uid }))
                        } else if r.is_leader {
                            let key = m.i_cal_uid.clone();
                            let title = m.meeting_title.clone();
                            meeting_notes_claims().lock().await.insert(key.clone(), (m, caller, r.secret, region));
                            Ok(json!({ "create": true, "title": title, "iCalUid": key }))
                        } else {
                            tracing::info!(state = %r.state, "invitation notes: someone else is making them");
                            Ok(json!({ "waiting": true, "iCalUid": m.i_cal_uid }))
                        }
                    }
                    // The page made for it: its organization link committed
                    // to the meeting's collab object, as Teams' calendar
                    // details page commits it.
                    "meetingNotesMade" => {
                        let client = TeamsClient::new().await?;
                        let link = api::meeting_notes::edit_link(&client, &s("driveId"), &s("itemId")).await?;
                        let uri = api::meeting_notes::shared_link(&link, &s("componentUrl"));
                        // (The claim stays until the commit goes through, so
                        // a failed one is asked again with the same page:
                        // Codex on #843.)
                        let key = s("iCalUid");
                        let (m, caller, secret, region) = meeting_notes_claims()
                            .lock()
                            .await
                            .get(&key)
                            .cloned()
                            .context("The meeting's notes weren't reserved")?;
                        api::meeting_notes::commit(&region, &m, &caller, &secret, &uri, api::meeting_notes::Host::CalendarDetails).await?;
                        meeting_notes_claims().lock().await.remove(&key);
                        tracing::info!("invitation notes: committed to the collab object");
                        Ok(json!({ "url": uri, "source": "made", "iCalUid": m.i_cal_uid }))
                    }
                    // More actions: See who has access needs the file's ids;
                    // Add to Loop workspace opens Loop's page for it.
                    "item" => {
                        let client = TeamsClient::new().await?;
                        api::meeting_notes::notes_item(&client, &s("url")).await
                    }
                    "workspace" => Ok(json!({ "url": api::meeting_notes::add_to_workspace_url(&s("url")) })),
                    // The harness's cleanup of the notes it made.
                    "cleanup" => {
                        let client = TeamsClient::new().await?;
                        Ok(json!({ "deleted": api::meeting_notes::delete_test_notes(&client, &s("prefix")).await? }))
                    }
                    _ => anyhow::bail!("unknown"),
                }
            }
            .await;
            let answer = match r {
                Ok(v) => v.to_string(),
                Err(e) => {
                    tracing::warn!("meeting notes {kind}: {}", short_error(&e));
                    json!({ "error": short_error(&e) }).to_string()
                }
            };
            let _ = qt.queue(move |mut this| this.as_mut().call_notes_reply(QString::from(id.as_str()), QString::from(answer.as_str())));
        });
    }

    pub fn website_url_error(&self, url: &QString) -> QString {
        QString::from(api::tab_add::website_url_error(&url.to_string()).unwrap_or_default())
    }

    pub fn open_web_link(&self, url: &cxx_qt_lib::QUrl) {
        let url = url.to_string();
        match crate::link_gate::classify(&url) {
            Some(crate::link_gate::LinkKind::Web) => open_web_address(&url),
            _ => tracing::warn!("links: {}", crate::link_gate::refusal_note(&url)),
        }
    }

    pub fn take_teams_link(&self) -> QString {
        let link = TEAMS_LINK.lock().ok().and_then(|mut p| p.take());
        let Some(link) = link else {
            return QString::default();
        };
        match crate::teams_link::parse(&link) {
            Some(l) => {
                let json = l.to_json();
                tracing::info!(kind = %json["kind"], "links: opening a Teams link");
                QString::from(json.to_string().as_str())
            }
            None => {
                tracing::warn!("links: {}", crate::link_gate::refusal_note(&link));
                QString::default()
            }
        }
    }

    pub fn deliver_teams_link(self: Pin<&mut Self>) {
        if TEAMS_LINK.lock().map(|p| p.is_none()).unwrap_or(true) {
            return;
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            for _ in 0..TEAMS_LINK_PUSH_WAIT_STEPS {
                if teams_cli::trouter::current_endpoint().is_some() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }
            let _ = qt.queue(|mut this| this.as_mut().teams_link_requested());
        });
    }

    pub fn teams_link_json(&self, url: &QString) -> QString {
        crate::teams_link::parse(&url.to_string())
            .map(|l| QString::from(l.to_json().to_string().as_str()))
            .unwrap_or_default()
    }

    pub fn refuse_link(&self, url: &cxx_qt_lib::QUrl) {
        tracing::warn!(
            "links: {} (desktop handler)",
            crate::link_gate::refusal_note(&url.to_string())
        );
    }

    pub fn install_link_handler(mut self: Pin<&mut Self>) {
        let refused = crate::link_gate::desktop_schemes().join("\n");
        let refused = std::ffi::CString::new(refused).unwrap_or_default();
        // SAFETY: only the address is taken; nothing moves out of the pin.
        let ptr =
            unsafe { self.as_mut().get_unchecked_mut() } as *mut Self as *mut core::ffi::c_void;
        // SAFETY: Backend's QObject base is its primary base, at its address
        // (cxx-qt: `class Backend : public QObject, ...`), so native.cpp's
        // QObject * is this live Backend, on the GUI thread (QML calls
        // this). Qt calls the invokables it registers by name through the
        // QObject, and drops the handler when that object is destroyed;
        // the Backend lives as long as the app. `refused` is copied during
        // the call.
        unsafe { ost_install_link_handler(ptr, refused.as_ptr()) };
    }

    pub fn open_external(&self, url: &QString) -> bool {
        let url = url.to_string();
        let url = url.trim();
        match crate::link_gate::classify(url) {
            Some(crate::link_gate::LinkKind::Web) => open_web_address(url),
            Some(crate::link_gate::LinkKind::System) => {
                let _ = open_with("xdg-open", url);
            }
            None => {
                tracing::warn!("links: {}", crate::link_gate::refusal_note(url));
                return false;
            }
        }
        true
    }

    pub fn link_href(&self, url: &QString) -> QString {
        QString::from(crate::link_gate::link_href(&url.to_string()).as_str())
    }

    pub fn preview_picture_allowed(&self, url: &QString) -> bool {
        api::url_preview::thumbnail_allowed(&url.to_string())
    }

    pub fn safe_card_html(&self, html: &QString) -> QString {
        QString::from(teams_cli::html_safe::sanitize_card(&html.to_string()).as_str())
    }

    pub fn safe_rich_html(&self, html: &QString) -> QString {
        QString::from(teams_cli::html_safe::sanitize(&html.to_string()).as_str())
    }

    pub fn open_local_path(&self, path: &QString) -> bool {
        let Some(p) = crate::link_gate::local_path(&path.to_string(), &local_open_roots()) else {
            tracing::warn!("links: refused a local path outside OST's folders");
            return false;
        };
        open_with("xdg-open", p).is_ok()
    }

    pub fn web_browsers(&self) -> QString {
        let mut list = vec![json!({ "key": "default", "label": tr("Default browser") })];
        if edge_command().is_some() {
            list.push(json!({ "key": "edge", "label": "Microsoft Edge" }));
        }
        QString::from(json!(list).to_string().as_str())
    }

    pub fn update_event(
        mut self: Pin<&mut Self>,
        id: &QString,
        subject: &QString,
        start_utc: &QString,
        end_utc: &QString,
    ) {
        let (id, subject, start, end) = (
            id.to_string(),
            subject.to_string(),
            start_utc.to_string(),
            end_utc.to_string(),
        );
        self.as_mut().set_status_text(QString::from(tr("Saving…")));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::calendar::update_event(&client, &id, &subject, &start, &end).await
            }
            .await;
            let _ = qt.queue(move |mut this| match result {
                Ok(()) => {
                    this.as_mut().set_status_text(QString::default());
                    calendar::refresh();
                }
                Err(e) => this
                    .as_mut()
                    .set_status_text(QString::from(short_error(&e).as_str())),
            });
        });
    }

    pub fn delete_event(mut self: Pin<&mut Self>, id: &QString) {
        let id = id.to_string();
        self.as_mut()
            .set_status_text(QString::from(tr("Deleting…")));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::calendar::delete_event(&client, &id).await
            }
            .await;
            let _ = qt.queue(move |mut this| match result {
                Ok(()) => {
                    this.as_mut().set_status_text(QString::default());
                    // (An event just made and deleted before a read had it
                    // mustn't come back with the next read, TASK-0768.)
                    calendar::forget_created(&id);
                    calendar::refresh();
                }
                Err(e) => this
                    .as_mut()
                    .set_status_text(QString::from(short_error(&e).as_str())),
            });
        });
    }

    pub fn create_event(
        mut self: Pin<&mut Self>,
        subject: &QString,
        start_utc: &QString,
        end_utc: &QString,
        attendees: &QString,
        teams_meeting: bool,
    ) {
        let (subject, start, end) = (
            subject.to_string(),
            start_utc.to_string(),
            end_utc.to_string(),
        );
        let attendees: Vec<String> = attendees
            .to_string()
            .split([',', ';'])
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty())
            .collect();
        self.as_mut()
            .set_status_text(QString::from(tr("Scheduling...")));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::calendar::create_event(
                    &client,
                    &subject,
                    &start,
                    &end,
                    &attendees,
                    teams_meeting,
                )
                .await
            }
            .await;
            let _ = qt.queue(move |mut this| match result {
                Ok(ev) => {
                    this.as_mut().set_status_text(QString::from(
                        tr("Scheduled %1").replace("%1", &ev.subject).as_str(),
                    ));
                    calendar::refresh();
                }
                Err(e) => this
                    .as_mut()
                    .set_status_text(QString::from(short_error(&e).as_str())),
            });
        });
    }

    pub fn set_my_status(self: Pin<&mut Self>, status: &QString) {
        // Teams' default duration is Today (Reset has none).
        self.set_my_status_until(status, &QString::from("Today"), &QString::default());
    }

    /// Set your status as Teams does (forceavailability with
    /// desiredExpirationTime from the Duration choice; Custom takes an ISO
    /// local time), dropping repeats as Teams' manager does.
    pub fn set_my_status_until(
        mut self: Pin<&mut Self>,
        status: &QString,
        duration: &QString,
        custom: &QString,
    ) {
        use std::sync::Mutex;
        // The last request (cleared when it failed).
        static LAST: Mutex<Option<StatusRequest>> = Mutex::new(None);
        let status = status.to_string();
        let duration = duration.to_string();
        let custom = custom.to_string();
        // A custom end is part of the choice (Pause notifications' 10
        // minutes twice is two different ends).
        let choice = format!("{duration}|{custom}");
        {
            let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
            if status_request_dropped(last.as_ref(), &status, &choice, std::time::Instant::now()) {
                return;
            }
            *last = Some(StatusRequest {
                status: status.clone(),
                choice,
                at: std::time::Instant::now(),
                pending: true,
            });
        }
        let forced = (status != "Reset").then(|| status.clone());
        let mut mine: serde_json::Value =
            serde_json::from_str(&self.rust().my_presence_json.to_string()).unwrap_or(json!({}));
        // Teams' order: outside a call a more available status than the one
        // worked out for you doesn't take over; the service's answer (pushed,
        // and read back below) shows what holds.
        let in_call = teams_cli::api::presence::changes().borrow().call
            != teams_cli::api::presence::CallState::NotInCall;
        let shows = forced.as_deref().is_some_and(|f| {
            teams_cli::api::presence::pick_shows(
                mine["availability"].as_str().unwrap_or_default(),
                mine["activity"].as_str().unwrap_or_default(),
                f,
                in_call,
            )
        });
        if let (Some(f), Some(me), true) = (forced.clone(), self.rust().my_mri.clone(), shows) {
            // Shown at once, as the service will push it: the status you
            // picked, its own activity (Appear offline is OffWork).
            mine["availability"] = json!(f);
            mine["activity"] = json!(if f == "Offline" {
                "OffWork"
            } else {
                f.as_str()
            });
            self.as_mut()
                .set_my_presence_json(QString::from(mine.to_string().as_str()));
            CHAT.with(|mut c| {
                c.as_mut().rust_mut().presence.insert(me, f);
                c.as_mut().publish_chats();
            });
        }
        let until = if duration == "Custom" {
            teams_cli::clock::parse_instant(&custom).map(teams_cli::clock::local)
        } else {
            teams_cli::api::presence::expiry_for(&duration, &teams_cli::clock::local_now())
        };
        let until = forced.as_ref().and(until);
        let until_iso = until
            .as_ref()
            .map(|t| teams_cli::clock::iso_ms(t.timestamp()))
            .unwrap_or_default();
        // (A pick held back keeps what shows, and its end; the service's
        // answer, read back below, says what holds.)
        if shows || forced.is_none() {
            self.as_mut()
                .set_my_status_ends(QString::from(until_iso.as_str()));
        }
        let me = self.rust().my_mri.clone();
        runtime().spawn(async move {
            let http = teams_cli::auth::token_hosts::http_client();
            let sent =
                teams_cli::api::presence::force_availability_until(&http, forced.as_deref(), until)
                    .await;
            {
                let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
                match &sent {
                    // Not set: choosing it again sends it again.
                    Err(e) => {
                        tracing::warn!("set status failed: {}", short_error(e));
                        *last = None;
                    }
                    Ok(_) => {
                        if let Some(l) = last.as_mut() {
                            l.pending = false;
                        }
                    }
                }
            }
            // Your status as the service now works it out (Reset: what your
            // activity says; failed: what it was; a more available pick
            // outside a call: what still holds), read back now in case its
            // push is late.
            if let Some(me) = me
                && let Ok(list) =
                    teams_cli::api::presence::get_presences(&http, std::slice::from_ref(&me)).await
                && let Some(p) = list.into_iter().next()
            {
                // (The chat domain applies it, your end and status included.)
                let _ = CHAT.queue(move |mut c| c.as_mut().apply_presences(vec![p], false));
            }
        });
    }

    /// Set your status message (Teams' publishnote): `message`, shown when
    /// people message you if `pinned`, cleared after `clear_after` (Never,
    /// Today, OneHour, FourHours, ThisWeek, or Custom with `custom`).
    pub fn set_status_note(
        self: Pin<&mut Self>,
        message: &QString,
        pinned: bool,
        clear_after: &QString,
        custom: &QString,
    ) {
        let (message, choice, custom) = (
            message.to_string(),
            clear_after.to_string(),
            custom.to_string(),
        );
        let until = if choice == "Custom" {
            teams_cli::clock::parse_instant(&custom).map(teams_cli::clock::local)
        } else {
            teams_cli::api::presence::expiry_for(&choice, &teams_cli::clock::local_now())
        };
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let http = teams_cli::auth::token_hosts::http_client();
            let result =
                teams_cli::api::presence::publish_note(&http, &message, pinned, until.clone()).await;
            let _ = qt.queue(move |mut this| {
                // Yours as the presence service will now say (Never is the
                // year 9999).
                if result.is_ok() {
                    let cleared = message.trim().is_empty();
                    let note = json!({
                        "text": if cleared { String::new() } else { teams_cli::api::presence::note_plain(&message) },
                        "html": if cleared { String::new() } else { teams_cli::api::messages::sanitize_note_html(&teams_cli::api::presence::note_html_any(&message)) },
                        "pinned": pinned && !cleared,
                        "expiry": if cleared { String::new() } else { until.map(|t| teams_cli::clock::iso_ms(t.timestamp())).unwrap_or_else(|| "9999-12-31T23:59:59.999Z".into()) },
                    })
                    .to_string();
                    this.as_mut().set_my_note_json(QString::from(note.as_str()));
                }
                let text = match &result {
                    Ok(()) => json!({
                        "ok": true,
                        "message": teams_cli::api::presence::note_plain(&message),
                        "html": if message.trim().is_empty() { String::new() } else { teams_cli::api::messages::sanitize_note_html(&teams_cli::api::presence::note_html_any(&message)) },
                        "pinned": pinned,
                    }),
                    Err(e) => json!({ "ok": false, "error": short_error(e) }),
                };
                this.as_mut()
                    .set_status_note_result(QString::from(text.to_string().as_str()));
            });
        });
    }

    pub fn request_profile(
        self: Pin<&mut Self>,
        mri: &QString,
        name: &QString,
        presence: &QString,
    ) {
        // No profile for a person the meeting masks for you (TASK-0642).
        if crate::backend::identity_mask::current().identity_hidden(&mri.to_string()) {
            return;
        }
        // (The session knows their name from here on, as it would once the
        // card loaded.)
        self.as_ref().remember_person_name(mri, name);
        self.profile_requested(mri.clone(), name.clone(), presence.clone());
    }

    pub fn load_profile_card(mut self: Pin<&mut Self>, who: &QString) {
        let who = who.to_string();
        // A person the meeting masks for you has no card: nothing is looked
        // up, and the card says only that their identity is hidden.
        if crate::backend::identity_mask::current().identity_hidden(&who) {
            PROFILE_CARD_GENERATION.fetch_add(1, Ordering::SeqCst);
            // identity_mask: the hidden person's card
            self.as_mut().set_profile_card_json(QString::from(
                masked_profile_card(&who).to_string().as_str(),
            ));
            return;
        }
        let mri = teams_cli::identity::user_mri(&who);
        let oid = teams_cli::identity::mri_id(&mri).to_string();
        let generation = PROFILE_CARD_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        // identity_mask: not hidden (above); only an id while it loads
        self.as_mut().set_profile_card_json(QString::from(
            json!({ "id": oid, "for": who, "loading": true })
                .to_string()
                .as_str(),
        ));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                // Someone on Teams free (8:live:…): Teams' consumer card,
                // from their short profile and presence.
                // (A personal account reads work users' too: Graph's
                // /users isn't open to it; Teams free's fetchFederated is.)
                if teams_cli::identity::is_consumer_mri(&mri) || client.is_personal() {
                    return tfl_profile_card(&client, &mri).await;
                }
                let mut card = api::profile::profile_card(&client, &oid).await?;
                let http = teams_cli::auth::token_hosts::http_client();
                if let Ok(list) = teams_cli::api::presence::get_presences(&http, &[mri]).await
                    && let Some(p) = list.into_iter().next()
                {
                    card["presence"] = json!({
                        "availability": p.availability, "activity": p.activity, "lastActive": p.last_active,
                        "note": p.note_text, "noteHtml": p.note_html, "outOfOffice": p.out_of_office, "workLocation": p.work_location,
                    });
                }
                // Teams' org chart (Loki); the Graph manager and reports stay
                // for Overview when Loki can't answer.
                let smtp = card["mail"].as_str().or(card["userPrincipalName"].as_str()).unwrap_or_default().to_string();
                // Its schedule (Loki, as Teams' card reads it) alongside.
                let (org, loki) = tokio::join!(api::profile::org_chart(&client, &oid, &smtp), api::profile::loki_schedule(&client, &oid, &smtp));
                match org {
                    Ok(org) => card["org"] = org,
                    Err(e) => tracing::warn!("org chart: {}", short_error(&e)),
                }
                if let Some(start) = card["schedule"]["start"].as_str().and_then(teams_cli::clock::parse_instant)
                    && let Some(view) = card["schedule"]["view"].as_str()
                {
                    card["schedule"]["nextFree"] = json!(api::profile::next_free(view, start).map(teams_cli::clock::rfc3339));
                }
                match loki {
                    Ok(s) => {
                        let ooo = card["presence"]["outOfOffice"].as_bool().unwrap_or(false);
                        let now = teams_cli::clock::local_now();
                        if let Some((kind, at)) = api::profile::next_availability(&now, &s, ooo) {
                            card["schedule"]["next"] = json!({ "kind": kind, "at": at.map(teams_cli::clock::rfc3339) });
                        }
                        let wh = &s["workingHoursCalendar"];
                        if wh["startTime"].is_string() {
                            card["schedule"]["workingHours"] = wh.clone();
                        }
                        // Their offset from yours, in hours (Teams' "Same
                        // time zone as you" when 0).
                        if let Some(o) = wh["timeZone"]["offset"].as_f64() {
                            card["schedule"]["offset"] = json!(o);
                            card["schedule"]["myOffset"] = json!(f64::from(now.offset().seconds()) / 3600.0);
                        }
                    }
                    Err(e) => tracing::warn!("schedule: {}", short_error(&e)),
                }
                anyhow::Ok(card)
            }
            .await;
            let _ = qt.queue(move |mut this| {
                let Some(v) = profile_card_answer(result.map_err(|e| short_error(&e)), &oid, &who, generation)
                else {
                    tracing::info!("profile card: a late answer for an earlier card dropped");
                    return;
                };
                // identity_mask: profile_card_answer masks a person hidden meanwhile
                this.as_mut().set_profile_card_json(QString::from(v.to_string().as_str()));
            });
        });
    }

    pub fn window_alpha_bits(&self, title: &QString) -> i32 {
        let t = std::ffi::CString::new(title.to_string()).unwrap_or_default();
        // SAFETY: on the Qt thread; the title is a C string.
        unsafe { ost_window_alpha_bits(t.as_ptr()) }
    }

    pub fn banner_support(&self) -> i32 {
        if banners_available() {
            // SAFETY: on the Qt thread.
            unsafe { ost_banner_support() }
        } else {
            0
        }
    }

    pub fn prepare_banner_window(&self) -> bool {
        // SAFETY: on the Qt thread; the title is a C string.
        unsafe { ost_banner_prepare(BANNER_WINDOW_TITLE.as_ptr()) }
    }

    pub fn banner_window_keys(&self, on: bool, exclusive: bool) {
        // SAFETY: on the Qt thread; the title is a C string.
        unsafe { ost_banner_keys(BANNER_WINDOW_TITLE.as_ptr(), on, exclusive) }
    }

    pub fn prepare_annotation_overlay(&self, title: &QString) -> bool {
        let t = std::ffi::CString::new(title.to_string()).unwrap_or_default();
        // SAFETY: on the Qt thread; the title is a C string.
        unsafe { ost_overlay_prepare(t.as_ptr()) }
    }

    pub fn set_window_input_region(&self, title: &QString, x: i32, y: i32, w: i32, h: i32) {
        let t = std::ffi::CString::new(title.to_string()).unwrap_or_default();
        // SAFETY: on the Qt thread; the title is a C string.
        unsafe { ost_window_input_region(t.as_ptr(), x, y, w, h) }
    }

    pub fn shared_source_type(&self) -> QString {
        QString::from(teams_cli::calling::screencast::shared_source().unwrap_or_default())
    }

    pub fn exclude_surface_from_capture(&self, x: i32, y: i32, width: i32, height: i32) {
        if in_flatpak() {
            return;
        }
        runtime().spawn(async move {
            match super::exclude_surface_from_capture(x, y, width, height).await {
                Ok(()) => tracing::info!(x, y, width, height, "surface kept out of screen shares"),
                Err(e) => tracing::warn!(
                    "keeping a surface out of screen shares: {}",
                    short_error(&e)
                ),
            }
        });
    }

    pub fn shared_screen_json(&self) -> QString {
        let Some(g) = teams_cli::calling::screencast::shared_geometry() else {
            return QString::default();
        };
        let (Some((x, y)), Some((w, h))) = (g.position, g.size) else {
            return QString::default();
        };
        QString::from(
            serde_json::json!({ "x": x, "y": y, "width": w, "height": h })
                .to_string()
                .as_str(),
        )
    }

    pub fn track_shared_window(self: Pin<&mut Self>) {
        let Some(shared) = teams_cli::calling::screencast::shared_window() else {
            tracing::info!("share border: the portal didn't name the shared window");
            return;
        };
        if in_flatpak() {
            return;
        }
        let stop = std::sync::Arc::new(tokio::sync::Notify::new());
        if let Ok(mut f) = super::SHARED_WINDOW_FOLLOW.lock()
            && let Some(old) = f.replace(stop.clone())
        {
            old.notify_one();
        }
        let generation =
            super::SHARED_WINDOW_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let out = move |v: serde_json::Value| {
                let json = v.to_string();
                let _ = qt.queue(move |mut this| {
                    // (A stopped follower's frames, queued before it
                    // stopped, aren't the share's now.)
                    if super::SHARED_WINDOW_GEN.load(std::sync::atomic::Ordering::SeqCst)
                        != generation
                    {
                        return;
                    }
                    this.as_mut()
                        .shared_window_moved(QString::from(json.as_str()));
                });
            };
            if let Err(e) = super::follow_shared_window(shared, stop, out).await {
                tracing::warn!("share border: {}", short_error(&e));
            }
        });
    }

    pub fn untrack_shared_window(self: Pin<&mut Self>) {
        super::SHARED_WINDOW_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if let Ok(mut f) = super::SHARED_WINDOW_FOLLOW.lock()
            && let Some(stop) = f.take()
        {
            stop.notify_one();
        }
    }

    pub fn exclude_window_from_capture(&self, title: &QString) {
        let title = title.to_string();
        // Not from inside the Flatpak: it has no KWin access (no
        // --talk-name=org.kde.KWin, so the sandbox can't run scripts in the
        // compositor), and a script path in the sandbox's runtime folder
        // isn't one KWin, outside it, would read.
        if in_flatpak() {
            tracing::info!(%title, "in the Flatpak: not asking KWin to keep it out of screen shares");
            return;
        }
        runtime().spawn(async move {
            match exclude_from_capture(&title).await {
                Ok(()) => tracing::info!(%title, "kept out of screen shares"),
                Err(e) => {
                    tracing::warn!("keeping {title} out of screen shares: {}", short_error(&e))
                }
            }
        });
    }

    pub fn place_banner_window(&self, corner: &QString) {
        let corner = match corner.to_string().as_str() {
            c @ ("BR" | "TR" | "BL" | "TL") => std::ffi::CString::new(c).unwrap_or_default(),
            _ => c"BR".to_owned(),
        };
        // The output Settings ▸ Notifications pins the banner to where the
        // desktop has no primary output (desktop.json `bannerOutput`, an
        // output's name; empty: the compositor's choice).
        let output = with_settings(|m| {
            m.get("bannerOutput")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string()
        });
        let output = std::ffi::CString::new(output).unwrap_or_default();
        // SAFETY: on the Qt thread; all three are C strings.
        unsafe {
            ost_banner_place(
                BANNER_WINDOW_TITLE.as_ptr(),
                corner.as_ptr(),
                BANNER_EDGE_MARGIN,
                output.as_ptr(),
            )
        }
    }

    pub fn banner_output(&self) -> QString {
        // SAFETY: on the Qt thread; native.cpp's line stays valid until the
        // next placement, and is copied here at once.
        let line = unsafe { ost_banner_output() };
        if line.is_null() {
            return QString::default();
        }
        // SAFETY: a NUL-terminated string from native.cpp (see above).
        QString::from(&*unsafe { std::ffi::CStr::from_ptr(line) }.to_string_lossy())
    }

    pub fn banner_has_primary(&self) -> bool {
        // SAFETY: on the Qt thread.
        unsafe { ost_banner_has_primary() }
    }

    pub fn open_from_notification(
        mut self: Pin<&mut Self>,
        chat_id: &QString,
        chat_name: &QString,
    ) {
        if chat_id.is_empty() {
            return;
        }
        if load_settings()
            .get("openContentIn")
            .and_then(|v| v.as_str())
            == Some("popout")
        {
            self.as_mut()
                .open_chat_window_requested(chat_id.clone(), chat_name.clone());
            return;
        }
        CHAT.with(|c| c.select_chat(chat_id, chat_name));
        self.as_mut().activate_requested();
    }

    pub fn join_from_notification(
        mut self: Pin<&mut Self>,
        chat_id: &QString,
        chat_name: &QString,
    ) {
        if chat_id.is_empty() {
            return;
        }
        CHAT.with(|c| c.select_chat(chat_id, chat_name));
        self.as_mut().activate_requested();
        CALL.with(|call| call.join_group_call());
    }

    /// Voice isolation's voice profile (TASK-0181): with a voice profile in
    /// Teams' Recognition service, its recording (the service's voice
    /// export) becomes the embedding OST's isolator holds the mic to; the
    /// choice (Teams' device-local noiseSuppressionMode: "Pns" for Voice
    /// isolation, "Auto" for Background noise only; unset means Voice
    /// isolation once there is a profile) applies with noise suppression on.
    /// OST_VOICE_PROFILE_WAV=<file> uses that recording as the profile
    /// instead (tests).
    pub fn load_voice_isolation(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                if let Some(path) = std::env::var_os("OST_VOICE_PROFILE_WAV")
                    .filter(|p| cfg!(feature = "test-harness") && !p.is_empty())
                {
                    return anyhow::Ok(Some(std::fs::read(path)?));
                }
                let client = TeamsClient::new().await?;
                let bio = api::biometric::Biometric::new(&client).await?;
                if !bio.status().await?.voice {
                    return anyhow::Ok(None);
                }
                let zip = bio.export("voice").await?;
                let wav = teams_cli::calling::voice_isolation::profile_recording_from_export(&zip)?;
                anyhow::Ok(Some(wav))
            }
            .await;
            let profile = match result {
                Ok(p) => p,
                Err(e) => {
                    tracing::warn!("voice isolation profile: {}", short_error(&e));
                    None
                }
            };
            tracing::info!(profile = profile.is_some(), "voice isolation profile");
            teams_cli::calling::voice_isolation::set_profile_recording(profile);
            let _ = qt.queue(|mut this| this.as_mut().apply_voice_isolation());
        });
    }

    pub fn voice_isolation_stats(&self) -> QString {
        match teams_cli::calling::voice_isolation::stats() {
            Some(s) => QString::from(format!("{s:?}").as_str()),
            None => QString::default(),
        }
    }

    /// Settings' noise suppression choice → the isolator. Voice isolation
    /// chosen with a profile gets its model ready first (downloaded on
    /// first need, as Teams downloads its own); meanwhile calls get
    /// standard noise suppression.
    pub fn apply_voice_isolation(self: Pin<&mut Self>) {
        use teams_cli::calling::voice_isolation as vi;
        let has = vi::has_profile();
        let noise = settings::setting("noiseSuppression") != "off";
        let mode = settings::setting("noiseSuppressionMode");
        let on = has && noise && (mode == "Pns" || mode.is_empty());
        vi::set_enabled(on);
        let ready = vi::ready();
        if on && !ready {
            let qt = self.qt_thread();
            runtime().spawn(async move {
                match vi::prepare(&cache_base()).await {
                    Ok(()) => {
                        let _ = qt.queue(|mut this| this.as_mut().apply_voice_isolation());
                    }
                    Err(e) => {
                        tracing::warn!(
                            "voice isolation not ready, standard noise suppression: {}",
                            short_error(&e)
                        );
                        // A recording the model can't use is no profile.
                        if !vi::has_profile() {
                            let _ = qt.queue(|mut this| this.as_mut().apply_voice_isolation());
                        }
                    }
                }
            });
        }
        let v = json!({ "profile": has, "on": on, "ready": ready, "mode": if mode.is_empty() { if has { "Pns" } else { "Auto" } } else { mode.as_str() } });
        calling::set_voice_isolation_json(QString::from(v.to_string().as_str()));
    }

    pub fn load_work_location_policy(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let Ok(client) = TeamsClient::new().await else {
                return;
            };
            let policy = api::custom_emoji::effective_policies(
                &client,
                &["teamsWorkLocationDetectionPolicy"],
            )
            .await
            .unwrap_or_default();
            let p = &policy["teamsWorkLocationDetectionPolicy"]["value"];
            let v = json!({
                "detection": p["enableWorkLocationDetection"].as_bool().unwrap_or(false),
                "userDefault": p["userSettingsDefault"].as_str().unwrap_or_default(),
            });
            let _ = qt.queue(move |mut this| {
                this.as_mut()
                    .set_work_location_policy_json(QString::from(v.to_string().as_str()))
            });
        });
    }

    pub fn load_buildings(mut self: Pin<&mut Self>, suggested_id: &QString) {
        self.as_mut().set_buildings_json(QString::from(
            json!({ "loading": true, "buildings": [], "suggested": null })
                .to_string()
                .as_str(),
        ));
        let suggested_id = suggested_id.to_string();
        // Teams' places worker: getBuildings with the flight, else
        // findPlaces; the banner's building by id (buildingById).
        let new_api = api::ecs::setting("places", "enableNewGetBuildingsAPIInMeControl")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let qt = self.qt_thread();
        runtime().spawn(async move {
            // --stationary-test's --stationary-fixture=<file>: Places
            // records (a JSON array) in place of the tenant's.
            if let Some(path) = std::env::args()
                .filter(|_| cfg!(feature = "test-harness"))
                .find_map(|a| a.strip_prefix("--stationary-fixture=").map(String::from))
            {
                let places: Vec<serde_json::Value> = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
                let list = api::places::sorted(places.iter().filter_map(api::places::building_from).collect());
                let suggested = list.iter().find(|b| b.id == suggested_id).cloned();
                let v = json!({ "loading": false, "buildings": list, "suggested": suggested.as_ref().map(|s| json!({ "id": s.id, "name": s.name })) });
                let _ = qt.queue(move |mut this| {
                    this.as_mut().rust_mut().buildings = list;
                    this.as_mut().rust_mut().buildings_suggested = suggested;
                    this.as_mut().set_buildings_json(QString::from(v.to_string().as_str()))
                });
                return;
            }
            let result = async {
                let client = TeamsClient::new().await?;
                let list = api::places::buildings(&client, new_api).await?;
                let suggested = if suggested_id.is_empty() {
                    None
                } else {
                    api::places::building_by_id(&client, &suggested_id).await.unwrap_or_else(|e| {
                        tracing::warn!("building by id: {}", short_error(&e));
                        None
                    })
                };
                anyhow::Ok((list, suggested))
            }
            .await;
            let (list, suggested, v) = match result {
                Ok((b, s)) => {
                    tracing::info!("buildings: {} (getBuildings {new_api}), suggested {:?}", b.len(), s.as_ref().map(|s| &s.name));
                    let v = json!({ "loading": false, "buildings": b, "suggested": s.as_ref().map(|s| json!({ "id": s.id, "name": s.name })) });
                    (b, s, v)
                }
                Err(e) => {
                    tracing::warn!("buildings: {}", short_error(&e));
                    (Vec::new(), None, json!({ "loading": false, "buildings": [], "suggested": null, "error": short_error(&e) }))
                }
            };
            let _ = qt.queue(move |mut this| {
                this.as_mut().rust_mut().buildings = list;
                this.as_mut().rust_mut().buildings_suggested = suggested;
                this.as_mut().set_buildings_json(QString::from(v.to_string().as_str()))
            });
        });
    }

    pub fn building_options(
        &self,
        query: &QString,
        office_id: &QString,
        office_name: &QString,
    ) -> QString {
        use teams_cli::api::places::{Building, matching, suggested};
        let all = matching(&query.to_string(), &self.rust().buildings);
        let office = Building {
            id: office_id.to_string(),
            name: office_name.to_string(),
            ..Default::default()
        };
        let pick = |b: &&Building| json!({ "id": b.id, "name": b.name });
        let sug: Vec<_> = suggested(
            self.rust().buildings_suggested.as_ref(),
            Some(&office),
            &all,
        )
        .iter()
        .map(pick)
        .collect();
        QString::from(
            json!({ "suggested": sug, "all": all.iter().map(pick).collect::<Vec<_>>() })
                .to_string()
                .as_str(),
        )
    }

    pub fn load_premium(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let (v, user, marks) = premium_view(&teams_cli::auth::token_hosts::http_client()).await;
            let _ = qt.queue(move |mut this| {
                this.as_mut().keep_premium_marks(user, marks);
                this.as_mut()
                    .set_premium_json(QString::from(v.to_string().as_str()))
            });
        });
    }

    /// The marks Teams would write for the pill now computed: kept once
    /// QML shows the pill (Teams' TeamsPremiumTitleBar writes them when it
    /// renders, which it doesn't in a narrow window or in its first two
    /// minutes).
    pub(super) fn keep_premium_marks(
        mut self: Pin<&mut Self>,
        user: String,
        marks: api::premium::EntryMarks,
    ) {
        let pending = (!user.is_empty() && marks != premium_marks(&user)).then_some((user, marks));
        self.as_mut().rust_mut().premium_pending_marks = pending;
    }

    pub fn premium_pill_shown(mut self: Pin<&mut Self>) {
        if let Some((user, mut marks)) = self.as_mut().rust_mut().premium_pending_marks.take() {
            // A promo's first view is when the pill shows (Teams writes it
            // as it renders), not when the entry was read.
            let saved = premium_marks(&user);
            let now = jiff::Timestamp::now().to_string();
            if saved.first_view_post.is_none() && marks.first_view_post.is_some() {
                marks.first_view_post = Some(now.clone());
            }
            if saved.first_view_pre.is_none() && marks.first_view_pre.is_some() {
                marks.first_view_pre = Some(now);
            }
            save_premium_marks(&user, &marks);
        }
    }

    pub fn start_premium_trial(mut self: Pin<&mut Self>) {
        let mut v: serde_json::Value = serde_json::from_str(&self.rust().premium_json.to_string())
            .unwrap_or_else(|_| json!({}));
        v["starting"] = json!(true);
        v["error"] = serde_json::Value::Null;
        self.as_mut()
            .set_premium_json(QString::from(v.to_string().as_str()));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let http = teams_cli::auth::token_hosts::http_client();
            // Teams: acquire (the trial comes back setting up, state 0),
            // then ask for it until it is active (state 1), then refresh
            // the licence (authz).
            let result = async {
                let first = api::premium::acquire(&http).await?;
                let mut entity = first
                    .get("lowFrictionEntityDetails")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null);
                for _ in 0..60 {
                    if api::premium::entity_state(&entity) == Some(1) {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                    if let Some(e) = api::premium::entity(&http).await? {
                        entity = e;
                    }
                }
                anyhow::ensure!(
                    api::premium::entity_state(&entity) == Some(1),
                    "The trial didn't become active"
                );
                let _ = api::ecs::refresh_license().await;
                // (Style my room's licence check reads it again.)
                crate::video_effects::licence_refreshed();
                anyhow::Ok(premium_view(&http).await)
            }
            .await;
            let _ = qt.queue(move |mut this| {
                let mut v: serde_json::Value =
                    serde_json::from_str(&this.rust().premium_json.to_string())
                        .unwrap_or_else(|_| json!({}));
                v["starting"] = json!(false);
                match result {
                    Ok((view, user, marks)) => {
                        this.as_mut().keep_premium_marks(user, marks);
                        v = view;
                        v["started"] = json!(true);
                    }
                    Err(e) => v["error"] = json!(short_error(&e)),
                }
                this.as_mut()
                    .set_premium_json(QString::from(v.to_string().as_str()));
            });
        });
    }

    pub fn cancel_premium_trial(mut self: Pin<&mut Self>) {
        let mut v: serde_json::Value = serde_json::from_str(&self.rust().premium_json.to_string())
            .unwrap_or_else(|_| json!({}));
        v["canceling"] = json!(true);
        v["error"] = serde_json::Value::Null;
        self.as_mut()
            .set_premium_json(QString::from(v.to_string().as_str()));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let http = teams_cli::auth::token_hosts::http_client();
            // Then Teams' entry as it now stands (the licence asked again).
            let result = match api::premium::cancel(&http).await {
                Ok(()) => {
                    let _ = api::ecs::refresh_license().await;
                    crate::video_effects::licence_refreshed();
                    Ok(premium_view(&http).await)
                }
                Err(e) => Err(e),
            };
            let _ = qt.queue(move |mut this| {
                let mut v: serde_json::Value =
                    serde_json::from_str(&this.rust().premium_json.to_string())
                        .unwrap_or_else(|_| json!({}));
                v["canceling"] = json!(false);
                match result {
                    Ok((view, user, marks)) => {
                        this.as_mut().keep_premium_marks(user, marks);
                        v = view;
                        v["canceled"] = json!(true);
                    }
                    Err(e) => v["cancelError"] = json!(short_error(&e)),
                }
                this.as_mut()
                    .set_premium_json(QString::from(v.to_string().as_str()));
            });
        });
    }

    pub fn capture_path(&self, name: &QString) -> QString {
        let name = name.to_string();
        if name.contains('/') || name.starts_with('.') {
            return QString::default();
        }
        capture_dir()
            .map(|d| QString::from(d.join(name).to_string_lossy().as_ref()))
            .unwrap_or_default()
    }

    pub fn office_app_name(self: Pin<&mut Self>) -> QString {
        QString::from(
            office_app()
                .map(|(_, name)| name)
                .unwrap_or_default()
                .as_str(),
        )
    }

    pub fn resolve_names(self: Pin<&mut Self>, mris_json: &QString) {
        let known: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(&core_people_names_json()).unwrap_or_default();
        let mris: Vec<String> = serde_json::from_str::<Vec<String>>(&mris_json.to_string())
            .unwrap_or_default()
            .into_iter()
            .filter(|m| !known.contains_key(m))
            .collect();
        if mris.is_empty() {
            return;
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let found = async {
                let client = TeamsClient::new().await?;
                api::directory::short_profiles(&client, &mris).await
            }
            .await;
            match found {
                Ok(found) if !found.is_empty() => {
                    let _ = qt.queue(move |mut this| {
                        let mut map: serde_json::Map<String, serde_json::Value> =
                            serde_json::from_str(&core_people_names_json()).unwrap_or_default();
                        for (mri, name) in found {
                            map.insert(mri, json!(name));
                        }
                        let text = serde_json::Value::Object(map).to_string();
                        this.as_mut()
                            .set_people_names_json(QString::from(text.as_str()));
                        // A recording's starter who isn't in the meeting.
                        CALL.with(|mut c| {
                            if !c.rust().processing.indicator_state().is_empty() {
                                c.as_mut().show_recording_indicator();
                            }
                        });
                    });
                }
                Ok(_) => {}
                Err(e) => tracing::warn!("names: {}", short_error(&e)),
            }
        });
    }

    pub fn recorder_file(self: Pin<&mut Self>, name: &QString) -> QString {
        let name = name.to_string();
        let safe = std::path::Path::new(&name)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("recording")
            .to_string();
        // This profile's own folder, owner-only and never through a link
        // (TASK-0995): another account's recordings never share it.
        let Some(dir) = recordings_dir() else {
            return QString::default();
        };
        QString::from(dir.join(safe).display().to_string().as_str())
    }

    pub fn remove_recorder_file(self: Pin<&mut Self>, path: &QString) {
        // Only the recorder's own files (as the file system resolves the
        // path: no `..` or link out of its folder).
        if let Some(path) = file_inside(&path.to_string(), recordings_dir()) {
            let _ = std::fs::remove_file(path);
        }
    }

    pub fn save_recording(self: Pin<&mut Self>, path: &QString) {
        // Only a recording of the recorder's own.
        let Some(src) = file_inside(&path.to_string(), recordings_dir()) else {
            tracing::warn!("save recording: not one of the recorder's files");
            return;
        };
        let Some(dir) = download_dir() else { return };
        // Opened here, read and written on a worker (review H-4: tens of
        // MB on the GUI thread): the recorder may remove its file right
        // after this call, and the open file stays readable.
        let file = std::fs::File::open(&src);
        let qt = self.qt_thread();
        runtime().spawn_blocking(move || {
            let msg = match file
                .and_then(|mut f| {
                    let mut b = Vec::new();
                    std::io::Read::read_to_end(&mut f, &mut b).map(|_| b)
                })
                .map_err(anyhow::Error::from)
                .and_then(|b| api::files::save_unique(&dir, RECORDING_DOWNLOAD_NAME, &b))
            {
                Ok(p) => tr("Saved %1 to %2")
                    .replace(
                        "%1",
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(RECORDING_DOWNLOAD_NAME),
                    )
                    .replace("%2", &dir.display().to_string()),
                Err(e) => short_error(&e),
            };
            let _ = qt.queue(move |_| core_status(QString::from(msg.as_str())));
        });
    }
}

/// The sign-in in the user's own browser (a device code) shown: one that
/// was cancelled, or replaced by another, no longer changes the screen.
static DEVICE_SIGN_IN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// The pushes since the socket started alongside the chat list's load
/// (TASK-0944), until start_push handles them once the list is shown. (The
/// hub keeps 1024 per subscriber; more is a lag, which reads everything
/// again.)
static EARLY_PUSHES: std::sync::Mutex<
    Option<tokio::sync::broadcast::Receiver<teams_cli::event_hub::Event>>,
> = std::sync::Mutex::new(None);

/// Connect to Trouter, once per process: the pushes' subscription first,
/// Better Together's and the room remote's too, so nothing the socket
/// brings is missed (unless the organization's policy turns them off: then
/// they don't listen at all). None once started.
fn start_push_socket() -> Option<tokio::sync::broadcast::Receiver<teams_cli::event_hub::Event>> {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::SeqCst) {
        return None;
    }
    let events = teams_cli::event_hub::subscribe();
    let policy = teams_cli::policy::current();
    if policy.better_together_allowed()
        && let Some(call) = CALL.thread()
    {
        crate::better_together::start(call);
    }
    if policy.teams_rooms_allowed()
        && let Some(call) = CALL.thread()
    {
        crate::room_remote::start(call);
    }
    runtime().spawn(async {
        let opts = teams_cli::trouter::ListenOptions::EMBEDDED;
        if let Err(e) = teams_cli::trouter::listen(opts, std::future::pending).await {
            tracing::warn!("push channel stopped: {}", short_error(&e));
        }
    });
    Some(events)
}

use std::sync::atomic::Ordering as AtomicOrdering;

/// A remembered `file://` URL whose file is gone (another profile's
/// sign-out removed the shared caches): to be fetched again. A cached
/// picture's URL ends in `#<write time>` (photo_url, TASK-0853): the file is
/// the part before that mark. A path whose own name holds a '#' (an URL
/// without a mark) still counts as there; it costs a second look only when
/// the first finds nothing.
fn file_url_gone(url: Option<&str>) -> bool {
    let Some(path) = url.and_then(|u| u.strip_prefix("file://")) else {
        return false;
    };
    let file = path.rsplit_once('#').map_or(path, |(file, _)| file);
    !std::path::Path::new(file).exists()
        && (file.len() == path.len() || !std::path::Path::new(path).exists())
}

/// The URL remembered for `key`, while its file is there; one whose file is
/// gone is forgotten (None), so the caller fetches it again (TASK-0995).
fn remembered_url(
    known: &mut HashMap<String, Option<String>>,
    key: &str,
) -> Option<Option<String>> {
    let url = known.get(key)?;
    if file_url_gone(url.as_deref()) {
        known.remove(key);
        return None;
    }
    Some(url.clone())
}

/// A sign-in page's address without its query or fragment (for the log).
fn sign_in_page_address(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or_default()
}

/// How many times each group chat's picture was dropped (forget_photos):
/// its URL carries this, so a new picture loads anew although its file
/// keeps the chat's name (Qt's image cache keys by URL).
static CHAT_PICTURE_GEN: std::sync::Mutex<Option<std::collections::HashMap<String, u32>>> =
    std::sync::Mutex::new(None);

/// A group chat's picture dropped: its generation moves on.
fn bump_chat_picture_gen(chat: &str) {
    *CHAT_PICTURE_GEN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(Default::default)
        .entry(chat.to_string())
        .or_default() += 1;
}

fn chat_picture_gen(chat: &str) -> u32 {
    CHAT_PICTURE_GEN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|m| m.get(chat).copied())
        .unwrap_or(0)
}

/// A group chat's picture fetch as it starts (TASK-0853): the chat and its
/// picture's generation, for [`chat_fetch_landed`] to check when it lands;
/// None for any other picture (nothing to check).
pub(super) fn chat_fetch_start(
    owner: api::directory::PhotoOwner,
    oid: &str,
) -> Option<(String, u32)> {
    (owner == api::directory::PhotoOwner::Chat && !oid.ends_with(api::directory::MERGED_ONLY))
        .then(|| (oid.to_string(), chat_picture_gen(oid)))
}

/// Whether a fetched picture stands, for every fetch of one (an avatar's,
/// or a prefetch's): false when its group chat's picture was dropped while
/// it was on its way (forget_photos), when its files go, as they may show
/// the old picture, so no avatar takes them for fresh; else, after a fetch
/// that worked, the chat's note says which picture its file now shows.
pub(super) fn chat_fetch_landed(started: Option<&(String, u32)>, key: &str, ok: bool) -> bool {
    chat_fetch_landed_in(photo_dir().as_deref(), started, key, ok)
}

/// [`chat_fetch_landed`] with the picture cache in `dir`.
fn chat_fetch_landed_in(
    dir: Option<&std::path::Path>,
    started: Option<&(String, u32)>,
    key: &str,
    ok: bool,
) -> bool {
    let Some((chat, gen0)) = started else {
        return true;
    };
    // (Under the picture's store lock: a stale file goes, or the note is
    // written, between stores, never in the middle of one.)
    let _one_at_a_time = photo_store_lock(key);
    if chat_picture_gen(chat) != *gen0 {
        if let Some(dir) = dir {
            let _ = std::fs::remove_file(dir.join(format!("{key}.jpg")));
            let _ = std::fs::remove_file(dir.join(format!("{key}.none")));
        }
        return false;
    }
    if ok && let Some(note) = chat_picture_note(chat) {
        let _ = std::fs::write(note, api::thread_picture(chat).unwrap_or_default());
    }
    true
}

/// A group chat's picture URL with its generation mark ("#g{n}") once its
/// picture has been dropped; other pictures as they are.
fn with_picture_mark(id: &str, url: &str) -> String {
    let n = id.strip_prefix("chat:").map(chat_picture_gen).unwrap_or(0);
    if url.is_empty() || n == 0 {
        return url.to_string();
    }
    format!("{url}#g{n}")
}

/// The file noting which picture of its own a group chat's cached picture
/// shows (its thread's picture address, or empty for the merged one).
fn chat_picture_note(chat: &str) -> Option<std::path::PathBuf> {
    let h = chat.bytes().fold(0x811c9dc5u32, |h, b| {
        (h ^ b as u32).wrapping_mul(0x01000193)
    });
    Some(photo_dir()?.join(format!("chat-{h:08x}.pic")))
}

/// Trouter said chat pushes may have been lost while OST was away: reads
/// the delta after the kept sync token, and for each chat it names as new
/// (one someone added you to meanwhile), the chat's first page, handed to
/// the push handling as the `NewMessage` pushes Trouter would have brought
/// (Teams reads `conversations/<id>` and its `/messages` for a chat it learns
/// of so, captured 2026-12-15). TASK-0707's cold case.
async fn resync_lost_chats() {
    let Ok(client) = TeamsClient::new().await else {
        return;
    };
    if client.is_personal() {
        return;
    }
    // (The sign-in this is for: what it reads is kept only while it holds.)
    let session = client.session();
    for id in api::new_chats_after_loss(&client).await {
        let page = api::messages::first_page(&client, &id).await;
        if teams_cli::auth::session() != session {
            return;
        }
        match page {
            Ok(messages) => {
                tracing::info!(
                    messages = messages.len(),
                    "a chat made while away: read as its pushes"
                );
                // (Oldest first, as they were pushed. Marked as recovered:
                // whether they're unread is the chat's read horizon's to
                // say, not theirs, as the chat may have been read elsewhere.
                // Its AddMember is kept before it stops being pending.)
                let me = client.self_mri().unwrap_or_default();
                for push in api::messages::recovered_pushes(&id, &messages, &me, session) {
                    teams_cli::event_hub::publish(teams_cli::event_hub::EventKind::Chat, push);
                }
                api::chat_recovered(&client, &id, session);
            }
            Err(e) => {
                tracing::warn!("reading a chat made while away failed: {}", short_error(&e));
                // Still pending, read at the next loss report; unless the
                // chat is gone or no longer yours, which no retry mends.
                if e.chain()
                    .find_map(|c| c.downcast_ref::<teams_cli::api::client::HttpError>())
                    .is_some_and(|h| matches!(h.status, 403 | 404))
                {
                    api::chat_recovered(&client, &id, session);
                }
            }
        }
    }
}

// A group chat's picture fetched while the chat's picture was dropped (an
// avatar's fetch or a prefetch, TASK-0853 / Codex on #703) doesn't stand:
// its file goes, so no avatar takes the old picture for a fresh one.
#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod chat_fetch_tests {
    use super::*;

    #[test]
    fn a_picture_dropped_while_on_its_way_goes() {
        let dir = std::env::temp_dir().join(format!("ost-chat-fetch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let chat = "19:chat-fetch-test@thread.v2";
        let started = chat_fetch_start(api::directory::PhotoOwner::Chat, chat);
        assert!(started.is_some());
        std::fs::write(dir.join("k.jpg"), b"old").unwrap();
        // the generation as it was: it stands, the file stays
        assert!(chat_fetch_landed_in(
            Some(&dir),
            started.as_ref(),
            "k",
            false
        ));
        assert!(dir.join("k.jpg").exists());
        // dropped meanwhile: it goes, with its file
        bump_chat_picture_gen(chat);
        assert!(!chat_fetch_landed_in(
            Some(&dir),
            started.as_ref(),
            "k",
            true
        ));
        assert!(!dir.join("k.jpg").exists());
        // a person's picture: nothing to check
        assert!(chat_fetch_start(api::directory::PhotoOwner::User, "abc").is_none());
        // and a landing waits for a store of its picture under way
        let held = photo_store_lock("k2");
        let started2 = started.clone();
        let (dir2, done) = (
            dir.clone(),
            std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        );
        let worker = {
            let done = done.clone();
            std::thread::spawn(move || {
                let r = chat_fetch_landed_in(Some(&dir2), started2.as_ref(), "k2", false);
                done.store(true, std::sync::atomic::Ordering::SeqCst);
                r
            })
        };
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(
            !done.load(std::sync::atomic::Ordering::SeqCst),
            "the landing waits for the store"
        );
        drop(held);
        assert!(!worker.join().unwrap());
        assert!(chat_fetch_landed_in(Some(&dir), None, "k", true));
        let _ = std::fs::remove_dir(&dir);
    }
}

// A remembered picture or thumbnail whose file another profile's sign-out
// removed is fetched again (TASK-0995); one whose file is there, its URL
// marked with the write time as main's photo_url makes it (TASK-0853), is
// answered from memory (the merge-back of 0.6.3 counted every marked one as
// gone).
#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod file_url_gone_tests {
    use super::{file_url_gone, remembered_url};
    use std::collections::HashMap;

    struct Dir(std::path::PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn dir(name: &str) -> Dir {
        let d =
            std::env::temp_dir().join(format!("ost-file-url-gone-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    #[test]
    fn a_marked_url_is_there_while_its_file_is() {
        let d = dir("marked");
        let jpg = d.0.join("abc.jpg");
        std::fs::write(&jpg, b"x").unwrap();
        let url = format!("file://{}#1797000000000", jpg.display());
        assert!(!file_url_gone(Some(&url)));
        std::fs::remove_file(&jpg).unwrap();
        assert!(file_url_gone(Some(&url)));
    }

    #[test]
    fn an_unmarked_url_is_there_while_its_file_is() {
        let d = dir("unmarked");
        let png = d.0.join("thumb.png");
        std::fs::write(&png, b"x").unwrap();
        let url = format!("file://{}", png.display());
        assert!(!file_url_gone(Some(&url)));
        std::fs::remove_file(&png).unwrap();
        assert!(file_url_gone(Some(&url)));
    }

    #[test]
    fn a_hash_in_the_files_own_name_isnt_a_mark() {
        let d = dir("hash");
        let named = d.0.join("C#notes.png");
        std::fs::write(&named, b"x").unwrap();
        let url = format!("file://{}", named.display());
        assert!(!file_url_gone(Some(&url)));
        // and with a mark after it
        assert!(!file_url_gone(Some(&format!("{url}#5"))));
        std::fs::remove_file(&named).unwrap();
        assert!(file_url_gone(Some(&url)));
    }

    #[test]
    fn nothing_or_no_file_url_is_never_gone() {
        assert!(!file_url_gone(None));
        assert!(!file_url_gone(Some("")));
        assert!(!file_url_gone(Some("https://example.com/a.png#1")));
        assert!(!file_url_gone(Some("image://fluent/person")));
    }

    #[test]
    fn a_marked_picture_is_answered_from_memory_until_its_file_goes() {
        let d = dir("memory");
        let jpg = d.0.join("8_orgid_x.jpg");
        std::fs::write(&jpg, b"x").unwrap();
        let url = format!("file://{}#1797000000000", jpg.display());
        let mut known = HashMap::from([("8:orgid:x\u{1f}Ann".to_string(), Some(url.clone()))]);
        let key = "8:orgid:x\u{1f}Ann";
        // asked twice: both from memory, the entry kept
        assert_eq!(remembered_url(&mut known, key), Some(Some(url.clone())));
        assert_eq!(remembered_url(&mut known, key), Some(Some(url.clone())));
        assert!(known.contains_key(key));
        // a remembered "no picture" stays too
        known.insert("none".into(), None);
        assert_eq!(remembered_url(&mut known, "none"), Some(None));
        // its file gone: forgotten, to be fetched again
        std::fs::remove_file(&jpg).unwrap();
        assert_eq!(remembered_url(&mut known, key), None);
        assert!(!known.contains_key(key));
        assert_eq!(remembered_url(&mut known, "never-asked"), None);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod sign_in_page_address_tests {
    #[test]
    fn keeps_the_host_and_path_only() {
        assert_eq!(
            super::sign_in_page_address(
                "https://login.microsoftonline.com/common/oauth2/v2.0/authorize?client_id=x&login_hint=a%40b.c#frag"
            ),
            "https://login.microsoftonline.com/common/oauth2/v2.0/authorize"
        );
        assert_eq!(
            super::sign_in_page_address("https://login.microsoft.com/x/fido/get"),
            "https://login.microsoft.com/x/fido/get"
        );
        assert_eq!(super::sign_in_page_address("about:blank"), "about:blank");
    }
}
