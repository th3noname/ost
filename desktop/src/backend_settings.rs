// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The Settings domain (docs/desktop-backend.md): this device's settings
//! and the account's (Teams' settings service), the organization's
//! policies, the theme, read receipts, translation and Editor's settings,
//! and the app's updates. QML: `settingsBackend` (Main.qml).

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        /// Settings' synced values: {props, mt, loaded}.
        #[qproperty(QString, settings_json)]
        /// The last setting that failed to save, or "".
        #[qproperty(QString, settings_error)]
        /// Your RSVP flags as ECS last gave them (api::rsvp_settings_json),
        /// set again as ECS loads: what the Meetings card's layout follows
        /// (TASK-0931; Codex on #839).
        #[qproperty(QString, rsvp_flags_json)]
        /// Your messaging policy turns link previews off (Teams'
        /// allowUrlPreviews false).
        #[qproperty(bool, url_previews_blocked)]
        /// About OST's update line: {state: checking|latest|available|error,
        /// checkedAt (ms), latest, url}.
        #[qproperty(QString, update_json)]
        /// Settings > Appearance > Theme: "system", "light" or "dark".
        #[qproperty(QString, theme_mode)]
        /// Settings > Chats and channels > Read receipts (Teams' own
        /// per-user setting).
        #[qproperty(bool, read_receipts)]
        /// How many times Teams' live settings (ECS) loaded this run.
        /// Bindings that read backend.ecsSetting read this too, so they
        /// follow a load that lands after them (a first sign-in: Settings
        /// > General's window cards, TASK-0675).
        #[qproperty(i32, ecs_loads)]
        type SettingsBackend = super::SettingsRust;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        /// Settings ▸ General ▸ Editor spellcheck: {loaded, languages,
        /// dictionary, supported: [{code, native, english}], max}; reading
        /// them (editor_settings_changed follows).
        #[qinvokable]
        fn editor_settings_json(self: Pin<&mut SettingsBackend>) -> QString;
        #[qinvokable]
        fn editor_read_settings(self: Pin<&mut SettingsBackend>);
        /// Editor's options for a language (JSON [{id, name, priority,
        /// critiques: [{id, name, binary, default, priority}]}]); empty until
        /// they load (editor_settings_changed follows).
        #[qinvokable]
        fn editor_categories_json(self: Pin<&mut SettingsBackend>, language: &QString) -> QString;
        /// Manage spellcheck languages: the new list (JSON, preferred first).
        #[qinvokable]
        fn editor_set_languages(self: Pin<&mut SettingsBackend>, languages_json: &QString);
        /// Settings ▸ Notifications and activity ▸ Meetings: the meeting-chat
        /// controls Teams shows for your RSVP flags and what each shows
        /// (api::meeting_chat_card_json; TASK-0931). `flags_json` ("" for
        /// your own) overrides flags, for the harness: {chatNotifications,
        /// rsvpDropdowns, v2, v2Declined, v2FollowFallback}.
        #[qinvokable]
        fn meeting_chat_card_json(self: &SettingsBackend, flags_json: &QString) -> QString;
        /// Settings ▸ Find in Settings: what `query` finds, as JSON
        /// [{id, category, section, focus, label, accessible, title,
        /// sectionTitle}] in Teams' order; `context` is the page's
        /// settings_search::Context as JSON.
        #[qinvokable]
        fn settings_search(self: &SettingsBackend, query: &QString, context: &QString) -> QString;
        /// Whether this desktop has the system settings page Teams' "Manage
        /// Windows settings" links open ("timezone" or "region").
        #[qinvokable]
        fn has_os_settings(self: &SettingsBackend, kind: &QString) -> bool;
        /// Open that page (the desktop's date and time, or region settings).
        #[qinvokable]
        fn open_os_settings(self: &SettingsBackend, kind: &QString);
        /// Settings ▸ General ▸ Translation: your settings as JSON
        /// {target, mode, known} (Teams' defaults until you change them).
        #[qinvokable]
        fn translation_settings_json(self: Pin<&mut SettingsBackend>) -> QString;
        /// Teams' translation languages as JSON [{code, name, native,
        /// english}] (native and English names of the language's usual
        /// locale, for "Translate messages into this language"); empty
        /// until they load (translation_languages_ready).
        #[qinvokable]
        fn translation_languages_json(self: Pin<&mut SettingsBackend>) -> QString;
        /// A saved app setting ("" when unset).
        #[qinvokable]
        fn setting(self: Pin<&mut SettingsBackend>, name: &QString) -> QString;
        /// What the organization's policy manages (teams_cli::policy
        /// ui_json): {managed, locked: {setting: value}, account: [...],
        /// updateCheck, betterTogether, teamsRooms, copilot, ...}.
        #[qinvokable]
        fn managed_policy_json(self: &SettingsBackend) -> QString;
        /// Save an app setting.
        #[qinvokable]
        fn set_setting(self: Pin<&mut SettingsBackend>, name: &QString, value: &QString);
        /// Settings ▸ Notifications ▸ Test notification: Teams' sample.
        #[qinvokable]
        fn test_notification(self: Pin<&mut SettingsBackend>);
        /// Check OST's release channel for a newer version (update_json).
        #[qinvokable]
        fn check_for_updates(self: Pin<&mut SettingsBackend>);
        /// Read whether your messaging policy allows link previews.
        #[qinvokable]
        fn load_url_preview_policy(self: Pin<&mut SettingsBackend>);
        /// Load Settings' synced values (into settings_json): {props: your
        /// user properties, JSON ones parsed; mt: the middle tier's
        /// settings}.
        #[qinvokable]
        fn load_settings(self: Pin<&mut SettingsBackend>);
        /// Change a synced setting: kind "prop" (a user property; value is
        /// a JSON patch for object properties or a JSON string) or "mt" (a
        /// middle-tier setting; value "true"/"false"). The outcome goes to
        /// settings_json (and settings_error on failure).
        #[qinvokable]
        fn change_setting(
            self: Pin<&mut SettingsBackend>,
            kind: &QString,
            name: &QString,
            value_json: &QString,
        );
        /// Load the read receipts setting from Teams (into read_receipts).
        #[qinvokable]
        fn load_read_receipts(self: Pin<&mut SettingsBackend>);
        /// Turn read receipts on or off in Teams.
        #[qinvokable]
        fn change_read_receipts(self: Pin<&mut SettingsBackend>, on: bool);
        /// Teams' translation languages arrived.
        #[qsignal]
        fn translation_languages_ready(self: Pin<&mut SettingsBackend>);
        /// Your proofing settings arrived or changed.
        #[qsignal]
        fn editor_settings_changed(self: Pin<&mut SettingsBackend>);
        /// A change_setting save finished: its name and the value it was
        /// given (as passed), so a caller can tell its own save apart.
        #[qsignal]
        fn setting_saved(self: Pin<&mut SettingsBackend>, name: QString, value_json: QString);
        /// A change_setting save failed (it also sets settings_error).
        #[qsignal]
        fn setting_failed(self: Pin<&mut SettingsBackend>, name: QString, value_json: QString);
    }

    impl cxx_qt::Threading for SettingsBackend {}
    impl cxx_qt::Constructor<()> for SettingsBackend {}
}

use super::*;

domain::domain_slot!(SETTINGS_BACKEND, qobject::SettingsBackend);

/// The account's settings (settings_json), for code outside the domain on
/// the Qt thread; "" when there's no Settings object.
pub(crate) fn settings_json() -> String {
    SETTINGS_BACKEND
        .with(|s| s.settings_json().to_string())
        .unwrap_or_default()
}

/// One of this device's settings, as QML's setting() reads it ("" when
/// unset).
pub(crate) fn setting(name: &str) -> String {
    SETTINGS_BACKEND
        .with(|s| s.setting(&QString::from(name)).to_string())
        .unwrap_or_default()
}

/// Teams' live settings (ECS) loaded (from any thread): ecs_loads counts
/// it, for the bindings that read them (TASK-0675).
pub(crate) fn ecs_loaded() {
    SETTINGS_BACKEND.queue(|mut s| {
        let n = *s.as_ref().ecs_loads();
        s.as_mut().set_ecs_loads(n.wrapping_add(1));
    });
}

/// Save one of this device's settings, as QML's setSetting does.
pub(crate) fn set_setting(name: &QString, value: &QString) {
    SETTINGS_BACKEND.with(|s| s.set_setting(name, value));
}

#[derive(Default)]
pub struct SettingsRust {
    settings_json: QString,
    settings_error: QString,
    rsvp_flags_json: QString,
    url_previews_blocked: bool,
    update_json: QString,
    theme_mode: QString,
    read_receipts: bool,
    /// Read receipts as the service last confirmed them (loaded or saved),
    /// and the toggles since: a failed save puts the toggle back to that
    /// (TASK-1013).
    read_receipts_saved: crate::failed_actions::Confirmed<bool>,
    ecs_loads: i32,
}

impl Drop for SettingsRust {
    fn drop(&mut self) {
        SETTINGS_BACKEND.unregister();
    }
}

impl cxx_qt::Constructor<()> for qobject::SettingsBackend {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = ();

    fn route_arguments(_: ()) -> ((), (), ()) {
        ((), (), ())
    }

    fn new(_: ()) -> SettingsRust {
        SettingsRust::default()
    }

    fn initialize(mut self: Pin<&mut Self>, _: ()) {
        // The RSVP flags as ECS has them now (set again as it loads).
        self.as_mut().set_rsvp_flags_json(QString::from(
            api::rsvp_settings_json().to_string().as_str(),
        ));
        // Your meeting-chat notification settings go to the chat list's
        // mute as they load or change (TASK-0924).
        self.as_mut()
            .on_settings_json_changed(|s| {
                hand_over_meeting_chat_settings(&s.settings_json().to_string())
            })
            .release();
        SETTINGS_BACKEND.register(self);
    }
}

/// Your RSVP flags (api::rsvp_settings), each one `overrides` (JSON, for
/// the harness) names replaced: chatNotifications, rsvpDropdowns, v2,
/// v2Declined, v2FollowFallback.
fn rsvp_flags(overrides: &str) -> api::RsvpSettings {
    let mut s = api::rsvp_settings();
    let o: serde_json::Value = serde_json::from_str(overrides).unwrap_or_default();
    for (key, flag) in [
        ("chatNotifications", &mut s.chat_notifications),
        ("rsvpDropdowns", &mut s.rsvp_dropdowns),
        ("v2", &mut s.v2),
        ("v2Declined", &mut s.v2_declined),
        ("v2FollowFallback", &mut s.v2_follow_fallback),
    ] {
        if let Some(b) = o[key].as_bool() {
            *flag = b;
        }
    }
    s
}

/// ECS loaded (or loaded again): Settings' RSVP flags as they now are, for
/// the Meetings card (TASK-0931; Codex on #839).
pub(crate) fn rsvp_flags_loaded() {
    SETTINGS_BACKEND.queue(|s| {
        s.set_rsvp_flags_json(QString::from(
            api::rsvp_settings_json().to_string().as_str(),
        ))
    });
}

/// Hand your chatSettings (from the settings JSON's
/// props.userPersonalSettings) to the chat list's meeting-chat mute; the
/// rows it mutes follow when they change. None loaded: Teams' defaults.
fn hand_over_meeting_chat_settings(settings_json: &str) {
    let all: serde_json::Value = serde_json::from_str(settings_json).unwrap_or_default();
    if api::set_meeting_chat_settings(&all["props"]["userPersonalSettings"]["chatSettings"]) {
        super::chat::meeting_chat_settings_changed();
    }
}

impl qobject::SettingsBackend {
    pub fn meeting_chat_card_json(&self, flags_json: &QString) -> QString {
        let all: serde_json::Value =
            serde_json::from_str(&self.settings_json().to_string()).unwrap_or_default();
        let card = api::meeting_chat_card(&rsvp_flags(&flags_json.to_string()));
        let v = api::meeting_chat_card_json(
            card,
            &all["props"]["userPersonalSettings"]["chatSettings"],
        );
        QString::from(v.to_string().as_str())
    }

    pub fn editor_settings_json(self: Pin<&mut Self>) -> QString {
        let s = proofing_settings().lock().unwrap().clone();
        let supported: Vec<_> = api::editor::supported_languages()
            .iter()
            .map(|(c, n, e)| serde_json::json!({"code": c, "native": n, "english": e}))
            .collect();
        let map = load_settings();
        // With no spellcheck languages saved, Teams' Editor checks (and its
        // Settings list) your app language.
        let mut languages = s.as_ref().map(|s| s.languages.clone()).unwrap_or_default();
        // (Teams 26304's Editor spellcheck card lists only the languages
        // you saved: none until you add one, TASK-0680.)
        let saved = languages.clone();
        if languages.is_empty() {
            languages.push(app_locale().to_lowercase());
        }
        QString::from(
            serde_json::json!({"loaded": s.is_some(), "languages": languages, "saved": saved, "dictionary": s.map(|s| s.dictionary).unwrap_or_default(),
                "supported": supported, "max": api::editor::MAX_LANGUAGES, "uiLanguage": app_locale().to_lowercase(),
                "critiques": editor_critique_values(&map), "autocorrect": editor_autocorrect_languages(&map, &languages)})
            .to_string()
            .as_str(),
        )
    }

    pub fn editor_read_settings(self: Pin<&mut Self>) {
        editor().read_settings();
    }

    pub fn editor_categories_json(self: Pin<&mut Self>, language: &QString) -> QString {
        let lang = language.to_string().to_lowercase();
        let cached = editor_categories().lock().unwrap().get(&lang).cloned();
        match cached {
            Some(c) => QString::from(
                serde_json::to_string(&c)
                    .unwrap_or_else(|_| "[]".into())
                    .as_str(),
            ),
            None => {
                load_editor_categories(&lang);
                QString::from("[]")
            }
        }
    }

    pub fn editor_set_languages(self: Pin<&mut Self>, languages_json: &QString) {
        let Ok(l) = serde_json::from_str::<Vec<String>>(&languages_json.to_string()) else {
            return;
        };
        let l: Vec<String> = l.into_iter().take(api::editor::MAX_LANGUAGES).collect();
        if let Some(s) = proofing_settings().lock().unwrap().as_mut() {
            s.languages = l.clone();
        }
        editor().set_languages(l);
        SETTINGS_BACKEND.queue(|s| s.editor_settings_changed());
    }

    pub fn has_os_settings(&self, kind: &QString) -> bool {
        os_settings_command(&kind.to_string()).is_some()
    }

    pub fn open_os_settings(&self, kind: &QString) {
        if let Some((program, args)) = os_settings_command(&kind.to_string())
            && let Err(e) = spawn_reaped({
                let mut c = std::process::Command::new(program);
                c.args(args);
                c
            })
        {
            tracing::warn!("system settings ({program}): {e}");
        }
    }

    pub fn settings_search(&self, query: &QString, context: &QString) -> QString {
        QString::from(
            crate::settings_search::search_json(&query.to_string(), &context.to_string()).as_str(),
        )
    }

    pub fn translation_settings_json(self: Pin<&mut Self>) -> QString {
        let s = translation_settings();
        QString::from(
            serde_json::json!({"target": s.target, "mode": s.mode.name(), "known": s.known})
                .to_string()
                .as_str(),
        )
    }

    pub fn translation_languages_json(self: Pin<&mut Self>) -> QString {
        let list = translation_languages().lock().unwrap().0.clone();
        if list.is_empty() {
            load_translation_languages();
        }
        let out: Vec<serde_json::Value> = list
            .iter()
            .map(|(code, name)| {
                let (native, english) = language_display(code).unwrap_or_else(|| (name.clone(), name.clone()));
                serde_json::json!({"code": code, "name": name, "native": native, "english": english})
            })
            .collect();
        QString::from(serde_json::Value::Array(out).to_string().as_str())
    }

    pub fn managed_policy_json(&self) -> QString {
        QString::from(teams_cli::policy::current().ui_json().to_string().as_str())
    }

    pub fn setting(self: Pin<&mut Self>, name: &QString) -> QString {
        let value = with_settings(|m| {
            m.get(&name.to_string())
                .map(|v| match v {
                    serde_json::Value::String(s) => s.clone(),
                    other => other.to_string(),
                })
                .unwrap_or_default()
        });
        QString::from(value.as_str())
    }

    pub fn set_setting(mut self: Pin<&mut Self>, name: &QString, value: &QString) {
        let name = name.to_string();
        let value = value.to_string();
        if setting_locked(&name) {
            tracing::info!(setting = name, "not changed: managed by your organization");
            return;
        }
        if let Err(e) = update_settings(|map| {
            map.insert(name.clone(), serde_json::Value::String(value.clone()));
        }) {
            tracing::warn!("saving settings failed: {}", short_error(&e));
        }
        // (The settings as just written, from the cache; with the new
        // value even if it couldn't be saved.)
        let mut map = load_settings();
        map.insert(name.clone(), serde_json::Value::String(value.clone()));
        // Following the desktop's Do not disturb from the moment it's asked
        // for, so the first banner after it already knows.
        if name == "osDndBlock" && value == "true" {
            runtime().spawn(crate::desktop_dnd::watch());
        }
        let effects = settings_logic::setting_effects(&name);
        if effects.theme {
            self.as_mut().set_theme_mode(QString::from(value.as_str()));
        }
        if effects.audio_devices {
            apply_audio_devices(&map);
        }
        // Spatial audio turned on or off (or a speaker chosen that can or
        // can't play it) mid-meeting: renegotiate the meeting's audio, as
        // Teams does, so each speaker comes on their own (x-much2) or as
        // the mix again.
        if effects.unmixed_audio {
            runtime().spawn(sync_unmixed_audio());
        }
        if effects.video_effects {
            crate::video_effects::apply(&map);
        }
        if effects.editor {
            apply_editor_overrides();
            self.as_mut().editor_settings_changed();
        }
        if effects.translation {
            *translation_cache().write().unwrap() = Some(translation_settings_in(&map));
            CHAT.with(|c| c.refresh_lies());
        }
        if effects.autostart
            && let Err(e) = set_autostart(value == "true")
        {
            tracing::warn!("auto-start: {}", short_error(&e));
        }
    }

    pub fn test_notification(self: Pin<&mut Self>) {
        let prefs = notify_prefs(&self.rust().settings_json.to_string(), &load_settings());
        let body = if prefs.previews {
            tr("Message preview.")
        } else {
            tr("Message preview hidden")
        };
        let timeout = prefs.seconds * 1000;
        let silent = !prefs.sound;
        if banners_available() {
            // Teams' test banner (id "testNotification"): its bell picture,
            // no actions.
            let banner = serde_json::json!({
                "id": "testNotification",
                "kind": "test",
                "title": tr("This is a test notification"), "text": body,
                "seconds": prefs.seconds,
                "silent": silent,
                "sound": prefs.sound_file,
            });
            // identity_mask: the test banner names nobody
            with_core(|b| b.banner_requested(QString::from(banner.to_string().as_str())));
            return;
        }
        let mut toast = crate::notify_bus::Toast::new(tr("This is a test notification"), body);
        toast.category = Some("im.received");
        toast.suppress_sound = Some(silent);
        toast.timeout_ms = i32::try_from(timeout).unwrap_or(-1);
        crate::notify_bus::spawn_show(toast, None);
    }

    pub fn load_url_preview_policy(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let Ok(client) = TeamsClient::new().await else {
                return;
            };
            let policy = api::custom_emoji::messaging_policy(&client)
                .await
                .unwrap_or_default();
            let blocked = api::custom_emoji::find_bool(&policy, "allowUrlPreviews") == Some(false)
                || !teams_cli::policy::current().connected_experiences_allowed();
            let _ = qt.queue(move |mut this| this.as_mut().set_url_previews_blocked(blocked));
        });
    }

    pub fn check_for_updates(mut self: Pin<&mut Self>) {
        // Turned off by the organization's policy: About says so, and
        // nothing is asked (not GitHub, not the update policy).
        if !teams_cli::policy::current().update_check_allowed() {
            self.as_mut().set_update_json(QString::from(
                json!({ "state": "managed" }).to_string().as_str(),
            ));
            return;
        }
        let checked: i64 = load_settings()
            .get("updateCheckedAt")
            .and_then(|v| v.as_str())
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        self.as_mut().set_update_json(QString::from(
            json!({ "state": "checking", "checkedAt": checked })
                .to_string()
                .as_str(),
        ));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let http = teams_cli::auth::token_hosts::http_client();
            // Early access ▸ Public preview (where the tenant's update policy
            // allows it): the pre-release channel.
            let preview_allowed = match TeamsClient::new().await {
                Ok(c) => api::custom_emoji::effective_policies(&c, &["teamsUpdateManagementPolicy"]).await.map(|p| api::updates::public_preview_allowed(&p)).unwrap_or(false),
                Err(_) => false,
            };
            let preview = preview_allowed && load_settings().get("publicPreview").and_then(|v| v.as_str()) == Some("true");
            let result = api::updates::check(teams_cli::policy::current(), &http, preview).await.unwrap_or(Ok(None));
            let now = teams_cli::clock::now_ms();
            let v = match result {
                Ok(release) => {
                    let _ = update_settings(|map| {
                        map.insert("updateCheckedAt".into(), serde_json::Value::String(now.to_string()));
                    });
                    match release {
                        Some(r) if api::updates::is_newer(&r.version, env!("CARGO_PKG_VERSION")) => {
                            json!({ "state": "available", "checkedAt": now, "latest": r.version, "url": r.url, "previewAllowed": preview_allowed, "preview": preview })
                        }
                        _ => json!({ "state": "latest", "checkedAt": now, "previewAllowed": preview_allowed, "preview": preview }),
                    }
                }
                Err(e) => {
                    tracing::warn!("update check: {}", short_error(&e));
                    json!({ "state": "error", "checkedAt": checked, "previewAllowed": preview_allowed, "preview": preview })
                }
            };
            // About's "Early Access through Targeted release" line.
            let mut v = v;
            if let Some((text, url)) = api::ecs::about_ring() {
                v["ring"] = json!({ "text": text, "url": url });
            }
            let _ = qt.queue(move |mut this| this.as_mut().set_update_json(QString::from(v.to_string().as_str())));
        });
    }

    pub fn load_settings(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let props = api::preferences::all_properties(&client).await?;
                if client.is_personal() {
                    // Teams for personal use has none of the work
                    // account's middle-tier settings (calling, out of
                    // office, delegation, apps); its own pages read these.
                    let mut personal = api::personal_settings::load_all(&client).await;
                    personal["license"] = client.license_details().unwrap_or_default();
                    return anyhow::Ok(json!({ "props": props, "mt": {}, "personal": personal, "loaded": true }));
                }
                let mut mt = api::preferences::middle_tier_settings(&client).await.unwrap_or_else(|_| json!({}));
                if let Ok(oof) = api::preferences::automatic_replies(&client).await {
                    mt["oof"] = oof;
                }
                if let Ok(voice) = api::preferences::voice_settings(&client).await {
                    mt["voice"] = voice;
                }
                // Teams' voice settings store: the ringtone and the
                // voicemail settings (electedSettings).
                // (The meeting policy kept in the cache: TASK-0642.)
                let cache = crate::backend::cache_base();
                if let Ok(admin) = api::preferences::voice_admin_settings(&client).await {
                    mt["voice"]["ringtoneSettings"] = admin["ringtoneSettings"].clone();
                    mt["vm"] = api::preferences::voicemail_settings_of(&admin);
                    mt["callingPolicy"] = api::preferences::calling_policy(&client, &admin, &cache).await;
                    // Manage delegates and Intelligent call delegation
                    // read the same store (Teams' voiceAdminSettings).
                    mt["delegation"] = admin["delegationSettings"].clone();
                    mt["attendant"] = admin["personalAttendantSettings"].clone();
                } else {
                    // Without them, still the meeting policy's call gates
                    // (a call reads them from here).
                    mt["callingPolicy"] = api::preferences::meeting_gates(&client, &cache).await;
                }
                // The video effects follow the meeting policy's video
                // filters mode (TASK-0721).
                crate::video_effects::set_filters_policy(mt["callingPolicy"]["videoFiltersMode"].as_str());
                // And blur is mandatory with the branding policy's
                // requireBackgroundEffect (TASK-0934).
                crate::video_effects::set_require_background_effect(mt["callingPolicy"]["requireBackgroundEffect"].as_bool() == Some(true));
                // Teams Phone lines (TASK-0631): the Calls app's line and
                // delegator tabs and the numbers to call from, from your
                // numbers (teamsUserPhoneNumbers) and the people you take
                // calls for (the voice admin settings' delegationSettings),
                // as Teams' Calls app makes them. A line's tab and the
                // choice of number need multi-line calling (ECS calling
                // enableMultilineCalling); delegators' tabs
                // enableBossLineTabs (on unless ECS says otherwise).
                {
                    use teams_cli::calling::phone_lines;
                    let numbers = api::preferences::user_phone_numbers(&client).await.unwrap_or_default();
                    // (ECS loads beside this at sign-in: without its cache
                    // it can come later; wait for it a little rather than
                    // take its flags as off.)
                    if !api::ecs::loaded() {
                        api::ecs::wait_loaded(std::time::Duration::from_secs(20)).await;
                    }
                    let flag = |k: &str, d: bool| api::ecs::setting("calling", k).and_then(|v| v.as_bool()).unwrap_or(d);
                    let (multiline, boss) = (flag("enableMultilineCalling", false), flag("enableBossLineTabs", true));
                    let tabs: Vec<_> = phone_lines::tabs(&numbers, &mt["delegation"])
                        .into_iter()
                        .filter(|t| match t.tab_type {
                            "PHONELINE" => multiline,
                            "SLA" => boss,
                            _ => true,
                        })
                        .collect();
                    let lines = if multiline { phone_lines::lines(&numbers) } else { Vec::new() };
                    mt["phoneLines"] = json!({ "tabs": tabs, "lines": lines });
                }
                // Notifications ▸ Apps (api::app_notifications): the apps
                // from your feed and saved settings, with their rows.
                {
                    use api::app_notifications as an;
                    let custom = an::effective_customizations();
                    let url = format!("{}/v1/users/ME/conversations/48:notifications/messages?pageSize=200&view=msnp24Equivalent", client.chat_service_url());
                    let feed: serde_json::Value = match client.chat_get(&url).await {
                        Ok(r) => r.json().await.unwrap_or_default(),
                        Err(_) => json!({}),
                    };
                    let ids = an::app_ids(&feed["messages"], props.get("userGraphSettings").unwrap_or(&serde_json::Value::Null), &custom);
                    let defs = if ids.is_empty() { Vec::new() } else { api::app_details::definitions(&client, &ids).await.unwrap_or_default() };
                    let apps: Vec<serde_json::Value> = ids
                        .iter()
                        .filter_map(|id| defs.iter().find(|d| d["id"].as_str().map(str::to_lowercase).as_deref() == Some(id.as_str())))
                        .filter_map(|d| {
                            let (rows, toast) = an::app_rows(d, &custom);
                            (!rows.is_empty()).then(|| json!({ "id": d["id"], "name": d["name"], "icon": https_icon(d["largeImageUrl"].as_str().unwrap_or_default()), "toastDefault": toast, "rows": rows }))
                        })
                        .collect();
                    mt["appNotifications"] = json!(apps);
                }
                // Intelligent call delegation: ECS calling.
                // enablePersonalAttendant and the effective
                // teamsPersonalAttendantPolicy.
                if api::ecs::setting("calling", "enablePersonalAttendant").and_then(|v| v.as_bool()).unwrap_or(false) {
                    let p = api::custom_emoji::effective_policies(&client, &["teamsPersonalAttendantPolicy"]).await.unwrap_or_default();
                    mt["attendantPolicy"] = p.pointer("/teamsPersonalAttendantPolicy/value").cloned().unwrap_or_default();
                    // The Calls app offers it with a Copilot licence (Teams'
                    // isUserPAEligible, unless ECS disablePALicenseCheck).
                    mt["copilot"] = json!(api::ecs::license(&client).await.and_then(|l| l["isCopilot"].as_bool()).unwrap_or(false));
                }
                anyhow::Ok(json!({ "props": props, "mt": mt, "loaded": true }))
            }
            .await;
            let _ = qt.queue(move |mut this| match result {
                Ok(mut v) => {
                    // Account settings the organization's policy locks show
                    // as it sets them.
                    with_policy_account_settings(&mut v["props"], &teams_cli::policy::current().locked_account_settings());
                    this.as_mut().set_settings_json(QString::from(v.to_string().as_str()));
                    // The meeting policy is known now: a call's camera or
                    // share it doesn't allow stops (TASK-0642).
                    calling::enforce_media_policy();
                }
                Err(e) => {
                    tracing::warn!("settings unavailable: {}", short_error(&e));
                    this.as_mut().set_settings_error(QString::from(short_error(&e).as_str()));
                }
            });
        });
    }

    pub fn change_setting(
        mut self: Pin<&mut Self>,
        kind: &QString,
        name: &QString,
        value_json: &QString,
    ) {
        let (kind, name) = (kind.to_string(), name.to_string());
        let raw_value = value_json.to_string();
        let value: serde_json::Value =
            serde_json::from_str(&raw_value).unwrap_or(serde_json::Value::Null);
        if kind == "prop"
            && account_setting_locked(
                &teams_cli::policy::current().locked_account_settings(),
                &name,
                &value,
            )
        {
            tracing::info!(setting = name, "not changed: managed by your organization");
            return;
        }
        // Shown at once; put back if the save fails.
        let before = self.rust().settings_json.to_string();
        let all = settings_logic::settings_shown(&before, &kind, &name, &value);
        self.as_mut()
            .set_settings_json(QString::from(all.to_string().as_str()));
        self.as_mut().set_settings_error(QString::default());
        let qt = self.qt_thread();
        let load_qt = qt.clone();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                if kind == "personal" {
                    use api::personal_settings as ps;
                    let address = value["address"].as_str().unwrap_or_default();
                    let on = value["on"].as_bool().unwrap_or(false);
                    match name.as_str() {
                        "nameSearchable" => ps::set_name_searchable(&client, on).await?,
                        "emailSearchable" => ps::set_email_searchable(&client, address, on).await?,
                        "emailVisible" => ps::set_email_visible(&client, address, on).await?,
                        "analyzeContent" => ps::set_analyze_content(&client, on).await?,
                        "unblock" => {
                            ps::unblock(&client, value["mri"].as_str().unwrap_or_default()).await?
                        }
                        "insider" => ps::set_insider(&client, on).await?,
                        // People ▸ Synced contacts' Remove and Sync.
                        "contactSync" => {
                            ps::set_contact_sync(
                                &client,
                                value["id"].as_str().unwrap_or_default(),
                                value["source"].as_str().unwrap_or_default(),
                                value["owner"].as_str().unwrap_or_default(),
                                on,
                            )
                            .await?
                        }
                        // Plans and upgrades' Verify subscription: the
                        // licence again (with a new Skype token).
                        "verify" => {
                            api::ecs::refresh_license()
                                .await
                                .context("licence not refreshed")?;
                            crate::video_effects::licence_refreshed();
                        }
                        _ => anyhow::bail!("Not a setting: {name}"),
                    }
                    anyhow::Ok(None)
                } else if kind == "mt" && name == "oof" {
                    api::preferences::set_automatic_replies(&client, &value).await?;
                    anyhow::Ok(None)
                } else if kind == "mt" && name == "redirection" {
                    let b = api::preferences::call_redirection_body(
                        value["forwardAll"].as_bool().unwrap_or(false),
                        value["unansweredToVoicemail"].as_bool().unwrap_or(true),
                        value["delay"].as_u64().unwrap_or(20) as u32,
                    );
                    api::preferences::set_voice_setting(&client, "redirection", &b).await?;
                    anyhow::Ok(None)
                } else if kind == "mt" && name == "ringtone" {
                    let current: serde_json::Value =
                        serde_json::from_str(&before).unwrap_or_default();
                    let (kind, rname) = ringtone_choice(&value);
                    let body = api::preferences::ringtone_body_for(
                        &current["mt"]["voice"]["ringtoneSettings"],
                        &kind,
                        &rname,
                    );
                    api::preferences::set_voice_setting(&client, "ringtone", &body).await?;
                    anyhow::Ok(None)
                } else if kind == "mt" && name == "forwarding" {
                    let current: serde_json::Value =
                        serde_json::from_str(&before).unwrap_or_default();
                    let vm = current["mt"]["callingPolicy"]["allowVoicemail"].as_str()
                        != Some("AlwaysDisabled");
                    let body = forwarding_change(
                        &current["mt"]["voice"]["callRedirectionSettings"],
                        &value,
                        vm,
                    );
                    api::preferences::set_voice_setting(&client, "redirection", &body).await?;
                    anyhow::Ok(None)
                } else if kind == "mt" && name == "callGroup" {
                    let current: serde_json::Value =
                        serde_json::from_str(&before).unwrap_or_default();
                    match call_group_change(
                        &current["mt"]["voice"]["callRedirectionSettings"],
                        &value,
                    ) {
                        Some(body) => {
                            api::preferences::set_voice_setting(&client, "redirection", &body)
                                .await?
                        }
                        None => anyhow::bail!("call group full"),
                    }
                    anyhow::Ok(None)
                } else if kind == "mt" && name == "delegate" {
                    use api::call_delegation as cd;
                    let mri = value["mri"].as_str().unwrap_or_default().to_string();
                    match value["op"].as_str().unwrap_or_default() {
                        "add" => cd::add_delegate(&client, &mri).await?,
                        "remove" => cd::remove_delegate(&client, &mri).await?,
                        "tone" => {
                            cd::set_warning_tone(&client, value["on"].as_bool().unwrap_or(false))
                                .await?
                        }
                        "action" => {
                            let current: serde_json::Value =
                                serde_json::from_str(&before).unwrap_or_default();
                            let actions = cd::delegates_of(
                                &json!({ "delegationSettings": current["mt"]["delegation"] }),
                            )
                            .into_iter()
                            .find(|d| d["userMri"].as_str() == Some(mri.as_str()))
                            .map(|d| d["allowedActions"].clone())
                            .unwrap_or_default();
                            let body = cd::edit_body(
                                &actions,
                                value["action"].as_str().unwrap_or_default(),
                                value["on"].as_bool().unwrap_or(false),
                            );
                            cd::edit_delegate(&client, &mri, &body).await?
                        }
                        _ => {}
                    }
                    anyhow::Ok(None)
                } else if kind == "mt" && name == "attendant" {
                    // Teams PUTs the whole settings; the first turn-on
                    // where Bookings is allowed also makes the follow-up
                    // booking page and saves its ids.
                    use api::call_delegation as cd;
                    let current: serde_json::Value =
                        serde_json::from_str(&before).unwrap_or_default();
                    let base = current["mt"]["attendant"].clone();
                    let mut next = api::preferences::merged(
                        if base.is_object() {
                            base.clone()
                        } else {
                            json!({})
                        },
                        &value,
                    );
                    let first_on =
                        cd::wants_bookings(
                            &current["mt"]["attendantPolicy"],
                            &base,
                            value["isEnabled"].as_bool() == Some(true),
                        ) && api::ecs::setting("calling", "enableBookingsByDefaultForPA")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(true);
                    if first_on {
                        next["enableBookingCalendar"] = json!(true);
                    }
                    cd::set_attendant(&client, &next).await?;
                    if first_on {
                        let email = client.user_principal_name().unwrap_or_default();
                        match cd::create_bookings_service(&client, &email).await {
                            Ok((service, code)) => {
                                next["bookingServiceId"] = json!(service);
                                next["bookingCode"] = json!(code);
                                cd::set_attendant(&client, &next).await?;
                            }
                            Err(e) => tracing::warn!(
                                "follow-up booking page not made: {}",
                                short_error(&e)
                            ),
                        }
                    }
                    anyhow::Ok(None)
                } else if kind == "mt" && name == "bookings" {
                    // Teams' bookingCalendarDetails / updateBookingService
                    // for the page the intelligent call delegation keeps.
                    use api::call_delegation as cd;
                    let current: serde_json::Value =
                        serde_json::from_str(&before).unwrap_or_default();
                    let s = &current["mt"]["attendant"];
                    let (service, code) = (
                        s["bookingServiceId"]
                            .as_str()
                            .unwrap_or_default()
                            .to_string(),
                        s["bookingCode"].as_str().unwrap_or_default().to_string(),
                    );
                    let email = client.user_principal_name().unwrap_or_default();
                    if service.is_empty() || code.is_empty() {
                        anyhow::bail!("no follow-up booking page yet");
                    }
                    if value["op"].as_str() == Some("load") {
                        let details =
                            cd::bookings_service(&client, &email, &service, &code).await?;
                        let _ = load_qt.queue(move |mut this| {
                            let mut all: serde_json::Value =
                                serde_json::from_str(&this.rust().settings_json.to_string())
                                    .unwrap_or_else(|_| json!({ "props": {}, "mt": {} }));
                            all["mt"]["bookings"] = details;
                            this.as_mut()
                                .set_settings_json(QString::from(all.to_string().as_str()));
                        });
                    } else {
                        let mut next = current["mt"]["bookings"].clone();
                        for (k, v) in value.as_object().cloned().unwrap_or_default() {
                            next[&k] = v;
                        }
                        cd::update_bookings_service(&client, &email, &service, &code, &next)
                            .await?;
                    }
                    anyhow::Ok(None)
                } else if kind == "mt" && name == "voicemail" {
                    let current: serde_json::Value =
                        serde_json::from_str(&before).unwrap_or_default();
                    let base = current["mt"]["vm"].clone();
                    let body = api::preferences::merged(
                        if base.is_object() { base } else { json!({}) },
                        &value,
                    );
                    api::preferences::set_voice_setting(&client, "voicemail", &body).await?;
                    anyhow::Ok(None)
                } else if kind == "mt" {
                    api::preferences::set_middle_tier_setting(
                        &client,
                        &name,
                        value.as_bool().unwrap_or(false),
                    )
                    .await?;
                    if name == "useEndToEndEncryption" {
                        teams_cli::calling::webrtc_audio::set_prefer_e2ee(
                            value.as_bool().unwrap_or(false),
                        );
                    }
                    anyhow::Ok(None)
                } else {
                    Ok(Some(
                        api::preferences::set_property(&client, &name, &value).await?,
                    ))
                }
            }
            .await;
            let _ = qt.queue(move |mut this| match result {
                Ok(Some(saved)) => {
                    let mut all: serde_json::Value =
                        serde_json::from_str(&this.rust().settings_json.to_string())
                            .unwrap_or_else(|_| json!({ "props": {}, "mt": {} }));
                    all["props"][&name] = saved;
                    this.as_mut()
                        .set_settings_json(QString::from(all.to_string().as_str()));
                    this.as_mut().setting_saved(
                        QString::from(name.as_str()),
                        QString::from(raw_value.as_str()),
                    );
                }
                Ok(None) => {
                    if kind == "personal" && name == "verify" {
                        this.as_mut().load_settings();
                    }
                    this.as_mut().setting_saved(
                        QString::from(name.as_str()),
                        QString::from(raw_value.as_str()),
                    );
                }
                Err(e) => {
                    tracing::warn!("setting {name} not saved: {}", short_error(&e));
                    this.as_mut().setting_failed(
                        QString::from(name.as_str()),
                        QString::from(raw_value.as_str()),
                    );
                    this.as_mut()
                        .set_settings_json(QString::from(before.as_str()));
                    this.as_mut()
                        .set_settings_error(QString::from(name.as_str()));
                }
            });
        });
    }

    pub fn load_read_receipts(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::messages::read_receipts_enabled(&client).await
            }
            .await;
            match result {
                Ok(on) => {
                    let _ = qt.queue(move |mut this| {
                        this.as_mut().rust_mut().read_receipts_saved.loaded(on);
                        this.as_mut().set_read_receipts(on)
                    });
                }
                Err(e) => tracing::warn!("read receipts setting: {}", short_error(&e)),
            }
        });
    }

    pub fn change_read_receipts(mut self: Pin<&mut Self>, on: bool) {
        self.as_mut().set_read_receipts(on);
        let n = self.as_mut().rust_mut().read_receipts_saved.change();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::messages::set_read_receipts_enabled(&client, on).await
            }
            .await;
            if let Err(e) = &result {
                tracing::warn!("saving read receipts failed: {}", short_error(e));
            }
            // (Not saved: the toggle goes back to what the service has, as
            // Teams' settings app does, and settings_error names it as for
            // change_setting, TASK-1013.)
            let saved = result.is_ok();
            let _ = qt.queue(move |mut this| {
                let show = (this.as_mut().rust_mut().read_receipts_saved).settled(n, on, saved);
                if let Some(show) = show {
                    this.as_mut().set_read_receipts(show);
                }
                if !saved {
                    this.as_mut()
                        .set_settings_error(QString::from("readReceiptsEnabled"));
                }
            });
        });
    }
}
