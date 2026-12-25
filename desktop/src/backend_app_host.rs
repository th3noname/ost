// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The App host domain (docs/desktop-backend.md): apps hosted in OST's
//! pages (the TeamsJS host, Loop's host and their scripts, the media gate),
//! the Store and Add agent, apps' details, reviews and permissions, tabs,
//! and cards' invokes. Moved as it was: the host's checks are unchanged.
//! QML: `appHostBackend` (Main.qml).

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
        /// The Planner view last loaded: {view, plan, tasks, plans, error}.
        #[qproperty(QString, store_json)]
        /// A channel's tabs: {channel, tabs: [{id, name, app, url}], error}.
        #[qproperty(QString, channel_tabs_json)]
        /// The call window's meeting conversation's tabs, as
        /// channel_tabs_json (its own: loading them never replaces the
        /// main window's).
        #[qproperty(QString, meeting_tabs_json)]
        /// The last tab change's outcome: {op, tab, ok} (its dialog shows
        /// Teams' failure text, or closes).
        #[qproperty(QString, channel_tab_result)]
        /// A pasted Loop link for Add an existing page: {link, page:
        /// {name, edited_by, web_url, …}} or {link, error}.
        #[qproperty(QString, page_link_json)]
        /// About this tab: {app, about} once loaded.
        #[qproperty(QString, app_about_json)]
        /// Teams' About dialog for an app: {app, details} or {app, error}.
        #[qproperty(QString, app_details_json)]
        /// Its reviews: {app, sort, count, reviews[], next, more} or {app, error}.
        #[qproperty(QString, app_reviews_json)]
        /// Its "More like this": {app, apps[]}.
        #[qproperty(QString, app_similar_json)]
        /// Teams' "Add agent" Store for a conversation: {conversation,
        /// loading, installed: [app], collections: [{id, title, apps}],
        /// error}.
        #[qproperty(QString, agent_store_json)]
        /// A Store page (See all, a menu entry): {id, loading | title,
        /// description, apps, sections | error}.
        #[qproperty(QString, store_page_json)]
        /// An app's App permissions (Teams' device permissions dialog):
        /// {app, name, icon, preapproved, items: [{kind, title, subtitle,
        /// on}]}.
        #[qproperty(QString, app_permissions_json)]
        #[qproperty(QString, permission_apps_json)]
        /// The Store's search: {query, loading | results}.
        #[qproperty(QString, store_search_json)]
        /// The agent Store's search: {query, results: [app], loading}.
        #[qproperty(QString, agent_search_json)]
        /// The last Add: {app, conversation, busy | ok, name, bot,
        /// notificationOnly | error}.
        #[qproperty(QString, app_added_json)]
        /// A blocked app's request to your admins (TASK-0640): {app,
        /// busy | request: {id, status, createdDateTime, …} | null, sent,
        /// error}.
        #[qproperty(QString, app_request_json)]
        /// Apps' privacy and terms links for shared app cards:
        /// {appId: {privacy, terms, name}}.
        #[qproperty(QString, app_links_json)]
        #[qproperty(bool, store_busy)]
        /// Bumped when an app's definition (its valid domains) has been
        /// read for a page's device permission request.
        #[qproperty(i32, app_facts_version)]
        type AppHostBackend = super::AppHostRust;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        /// The script for a video app's frames (WebView2's texture
        /// streams, as Teams desktop gives them).
        #[qinvokable]
        fn video_app_frame_script(self: &AppHostBackend) -> QString;
        /// Store: load the app catalog into store_json.
        #[qinvokable]
        fn store_load(self: Pin<&mut AppHostBackend>);
        /// Load a Store page (a collection's See all, or a menu entry).
        #[qinvokable]
        fn store_page_load(self: Pin<&mut AppHostBackend>, id: &QString);
        /// The Store's other data, answered by store_reply with `id`:
        /// `devices` ({key}: a Devices page), `device` ({id}: its details),
        /// `manageApps` ({sort}: Manage your apps' list), `uninstall` ({app,
        /// thread}: Remove an app from you or a team), `submitApp` ({file}:
        /// an app package for your admin), `appBar` (your personal apps for
        /// the app bar and View more apps), `appBarChange` ({app, op: pin |
        /// unpin | move, target}: Teams' pinned apps).
        #[qinvokable]
        fn store_request(
            self: Pin<&mut AppHostBackend>,
            kind: &QString,
            id: &QString,
            payload: &QString,
        );
        /// Settings ▸ App permissions' apps (api::app_details::permission_apps)
        /// for your teams (thread ids, JSON array), into permission_apps_json.
        #[qinvokable]
        fn load_permission_apps(self: Pin<&mut AppHostBackend>, team_threads_json: &QString);
        /// Load an app's App permissions into app_permissions_json.
        #[qinvokable]
        fn app_permissions_load(self: Pin<&mut AppHostBackend>, app_id: &QString);
        /// Whether `kind` (media, geolocation, …) is allowed for an app,
        /// as App permissions has it.
        #[qinvokable]
        fn app_permission(self: Pin<&mut AppHostBackend>, app_id: &QString, kind: &QString)
        -> bool;
        /// A page's request for one of an app's device permissions
        /// (`kind`: media, geolocation, notifications) from `origin`:
        /// "grant" when the app's App permissions allow it and the page is
        /// one of the app's own (its valid domains), "deny", or "pending"
        /// while the app's definition is read (app_facts_version is bumped
        /// then; ask again).
        #[qinvokable]
        fn app_permission_for(
            self: Pin<&mut AppHostBackend>,
            app_id: &QString,
            kind: &QString,
            origin: &QString,
        ) -> QString;
        /// Turn one of an app's device permissions on or off (kept on this
        /// device, as Teams keeps it).
        #[qinvokable]
        fn set_app_permission(
            self: Pin<&mut AppHostBackend>,
            app_id: &QString,
            kind: &QString,
            on: bool,
        );
        /// Search the Store.
        #[qinvokable]
        fn store_search(self: Pin<&mut AppHostBackend>, query: &QString);
        /// A channel's tabs (Page, Notes, apps) into channel_tabs_json.
        #[qinvokable]
        fn channel_tabs_load(
            self: Pin<&mut AppHostBackend>,
            team_id: &QString,
            channel_id: &QString,
            channel_name: &QString,
        );
        /// About this tab: load the app's About (Teams' app definition).
        #[qinvokable]
        fn app_about_load(self: Pin<&mut AppHostBackend>, app_id: &QString);
        /// The TeamsJS host page (docs/spec/app-host.md), loaded with
        /// Teams' origin; its script runs in an isolated world.
        #[qinvokable]
        fn app_host_page(self: &AppHostBackend, title: &QString) -> QString;
        /// Teams' app caching limits for the main window's hosted apps
        /// (api::app_caching::Limits as JSON).
        #[qinvokable]
        fn app_caching_limits(self: &AppHostBackend) -> QString;
        #[qinvokable]
        fn app_host_script(self: &AppHostBackend) -> QString;
        /// The script every embedded page gets: no camera device is
        /// touched before the page holds the camera or microphone
        /// (src/media_gate.js).
        #[qinvokable]
        fn media_gate_script(self: &AppHostBackend) -> QString;
        /// In a harness run, the script every embedded page also gets: it
        /// can't change a calendar (src/harness_web_guard.js, TASK-0841);
        /// "" otherwise.
        #[qinvokable]
        fn harness_guard_script(self: &AppHostBackend) -> QString;
        /// Whether an embedded page's guard may ask OST about a change
        /// (TASK-0844): in a test-harness build's harness run only; the
        /// host relays nothing otherwise.
        #[qinvokable]
        fn harness_guard_on(self: &AppHostBackend) -> bool;
        /// The script a view whose app has its Media permission on adds
        /// for its own frames: it opens the media gate for video, with
        /// this run's key, which the page never sees (review L-03), in
        /// frames on the app's own pages only (Q25): the origins OST's
        /// permission handler would let have the camera, none while the
        /// app's definition is being read.
        #[qinvokable]
        fn media_allow_script(self: Pin<&mut AppHostBackend>, app_id: &QString) -> QString;
        /// Whether the app's definition has been read (or its read
        /// failed); starts reading it if not, and app_facts_version is
        /// bumped when that ends.
        #[qinvokable]
        fn app_facts_ready(self: Pin<&mut AppHostBackend>, app_id: &QString) -> bool;
        /// A native call from the TeamsJS host of `app_id` (a tab of
        /// `thread`, in the team `team_thread`): `kind` context, naa, sso
        /// or saveTab; answered by app_host_reply with the same `id`.
        #[qinvokable]
        fn app_host_request(
            self: Pin<&mut AppHostBackend>,
            app_id: &QString,
            thread: &QString,
            team_thread: &QString,
            tab_id: &QString,
            kind: &QString,
            id: &QString,
            payload: &QString,
        );
        /// Load an app's details for Teams' About dialog.
        #[qinvokable]
        fn app_details_load(self: Pin<&mut AppHostBackend>, app_id: &QString);
        /// Load an app's reviews: `sort` "recent", "highest" or "lowest",
        /// `first` of them; `append` adds the next page to what's shown.
        #[qinvokable]
        fn app_reviews_load(
            self: Pin<&mut AppHostBackend>,
            app_id: &QString,
            sort: &QString,
            first: i32,
            append: bool,
        );
        /// Look up an app's privacy and terms links (shared app cards).
        #[qinvokable]
        fn app_links_load(self: Pin<&mut AppHostBackend>, app_id: &QString);
        /// Load an app's "More like this".
        #[qinvokable]
        fn app_similar_load(self: Pin<&mut AppHostBackend>, app_id: &QString);
        /// Load Teams' "Add agent to the chat/channel" Store for a
        /// conversation (a channel when `channel`).
        #[qinvokable]
        fn agent_store_load(
            self: Pin<&mut AppHostBackend>,
            conversation_id: &QString,
            channel: bool,
        );
        /// Search the agent Store for a conversation.
        #[qinvokable]
        fn agent_store_search(
            self: Pin<&mut AppHostBackend>,
            conversation_id: &QString,
            channel: bool,
            query: &QString,
        );
        /// Add an app as Teams' Add does: for you, and to a conversation
        /// when `conversation_id` isn't empty.
        #[qinvokable]
        fn add_app(
            self: Pin<&mut AppHostBackend>,
            app_id: &QString,
            conversation_id: &QString,
            channel: bool,
        );
        /// Ask your admins for a blocked app, as Teams' Request does
        /// (`reason` may be empty); the answer lands in app_request_json.
        #[qinvokable]
        fn request_app(self: Pin<&mut AppHostBackend>, app_id: &QString, reason: &QString);
        /// Read your request for a blocked app, if any, into
        /// app_request_json.
        #[qinvokable]
        fn load_app_request(self: Pin<&mut AppHostBackend>, app_id: &QString);
        /// Report a review of an app (Teams' Report review).
        #[qinvokable]
        fn report_app_review(
            self: Pin<&mut AppHostBackend>,
            app_id: &QString,
            review_id: &QString,
            reason: &QString,
            comment: &QString,
        );
        /// Post a review of an app (Teams' Write a review).
        #[qinvokable]
        fn post_app_review(
            self: Pin<&mut AppHostBackend>,
            app_id: &QString,
            rating: i32,
            title: &QString,
            content: &QString,
            anonymous: bool,
        );
        /// Copy link to tab: Teams' deep link, as rich text with the tab's
        /// name (`tab_json` is the tab as channelTabsJson gives it).
        #[qinvokable]
        fn copy_tab_link(
            self: &AppHostBackend,
            team_id: &QString,
            channel_id: &QString,
            tab_json: &QString,
        );
        #[qinvokable]
        fn channel_tab_change(
            self: Pin<&mut AppHostBackend>,
            op: &QString,
            team_id: &QString,
            channel_id: &QString,
            tab_id: &QString,
            arg: &QString,
        );
        /// A chat's own tabs (its `tab::` thread properties) into
        /// channel_tabs_json, keyed by the chat.
        #[qinvokable]
        fn chat_tabs_load(self: Pin<&mut AppHostBackend>, chat_id: &QString);
        /// The same for the call window into meeting_tabs_json.
        #[qinvokable]
        fn meeting_tabs_load(self: Pin<&mut AppHostBackend>, chat_id: &QString);
        /// The call window emptied its meeting's tabs (another meeting, or
        /// the call over): its next load is a first one again.
        #[qinvokable]
        fn meeting_tabs_forget(self: Pin<&mut AppHostBackend>);
        /// Teams' Add a tab picker for a conversation into agent_store_json
        /// (with `mode: "tab"`): `kind` "chat", "meeting" or "channel";
        /// `team_thread` is a channel's team (its General thread).
        #[qinvokable]
        fn tab_store_load(
            self: Pin<&mut AppHostBackend>,
            conversation_id: &QString,
            team_thread: &QString,
            kind: &QString,
        );
        /// Search the Add a tab picker (agent_search_json, `mode: "tab"`).
        #[qinvokable]
        fn tab_store_search(
            self: Pin<&mut AppHostBackend>,
            conversation_id: &QString,
            kind: &QString,
            query: &QString,
        );
        /// Save another app's tab once its configuration page saved
        /// (`settings` what the page set: contentUrl, entityId,
        /// websiteUrl, removeUrl, suggestedDisplayName); a channel when
        /// `team_id` is set. Outcome as add_website_tab's.
        #[qinvokable]
        fn add_app_tab(
            self: Pin<&mut AppHostBackend>,
            team_id: &QString,
            conversation_id: &QString,
            app_id: &QString,
            app_name: &QString,
            settings: &QString,
            post: bool,
        );
        /// A channel's New list (`existing` false) or Existing list tab.
        #[qinvokable]
        fn add_list_tab(
            self: Pin<&mut AppHostBackend>,
            team_id: &QString,
            channel_id: &QString,
            existing: bool,
        );
        /// A channel's New page: the "Untitled page" tab, which Loop's page
        /// container then makes the page for (docs/spec/loop-host.md).
        #[qinvokable]
        fn add_new_page_tab(
            self: Pin<&mut AppHostBackend>,
            team_id: &QString,
            channel_id: &QString,
        );
        /// The Loop page host's page (loaded with Teams' origin) and its
        /// scripts: the main world's (the Fluid loader and OST's host) and
        /// the isolated world's bridge.
        #[qinvokable]
        fn loop_host_page(self: &AppHostBackend) -> QString;
        #[qinvokable]
        fn loop_host_script(self: &AppHostBackend) -> QString;
        #[qinvokable]
        fn loop_bridge_script(self: &AppHostBackend) -> QString;
        /// A native call from the Loop page host: `kind` config, token,
        /// pageName or saveComponentUrl; answered by loop_host_reply with
        /// the same `id`.
        #[qinvokable]
        fn loop_host_request(
            self: Pin<&mut AppHostBackend>,
            kind: &QString,
            id: &QString,
            payload: &QString,
        );
        /// Installed apps' compose actions ("+"): `kind` "list" (your apps
        /// with compose commands) or "invoke" ({bot, appId, kind
        /// fetchTask | submitAction | query | fetchCommands, command, args,
        /// conversation}); answered by compose_app_reply with the same `id`.
        #[qinvokable]
        fn compose_app_request(
            self: Pin<&mut AppHostBackend>,
            kind: &QString,
            id: &QString,
            payload: &QString,
        );
        /// Look a pasted Loop link up for Add an existing page (to
        /// pageLinkJson).
        #[qinvokable]
        fn resolve_page_link(self: Pin<&mut AppHostBackend>, link: &QString);
        /// Add an existing Loop page as a channel tab (Confirm).
        #[qinvokable]
        fn add_existing_page(
            self: Pin<&mut AppHostBackend>,
            team_id: &QString,
            channel_id: &QString,
            link: &QString,
        );
        /// Save a website tab as Teams' Website configuration does (a
        /// channel when `team_id` is set); the outcome goes to
        /// channelTabResult as op "add", and the tabs reload.
        #[qinvokable]
        fn add_website_tab(
            self: Pin<&mut AppHostBackend>,
            team_id: &QString,
            conversation_id: &QString,
            name: &QString,
            url: &QString,
            post: bool,
        );
        /// A TeamsJS host's native call answered (tokens may be in `json`:
        /// pass it on, never log it).
        #[qsignal]
        fn app_host_reply(self: Pin<&mut AppHostBackend>, id: QString, json: QString);
        /// A Store request (store_request) answered: {…} or {error}.
        #[qsignal]
        fn store_reply(self: Pin<&mut AppHostBackend>, id: QString, json: QString);
        /// The Loop page host's native call answered (a token may be in
        /// `json`: pass it on, never log it).
        #[qsignal]
        fn loop_host_reply(self: Pin<&mut AppHostBackend>, id: QString, json: QString);
        /// An installed app's compose action answered (compose_app_request).
        #[qsignal]
        fn compose_app_reply(self: Pin<&mut AppHostBackend>, id: QString, json: QString);
    }

    impl cxx_qt::Threading for AppHostBackend {}
    impl cxx_qt::Constructor<()> for AppHostBackend {}
}

use super::*;

domain::domain_slot!(APP_HOST, qobject::AppHostBackend);

/// Where a conversation's tabs are answered: the conversation's strip
/// (channel_tabs_json) or the call window's (meeting_tabs_json).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TabSlot {
    Conversation = 0,
    Meeting = 1,
}

/// The latest load asked for in each tab slot (TASK-1092): an answer to an
/// earlier one, which comes after a later one's (a meeting chat's middle
/// tier is slow), mustn't replace it. And the account and conversation each
/// slot last had a whole answer for: a refresh of it gets no early
/// (thread-only) answer, which would take its middle-tier tabs away, and an
/// open app's page with them, until the whole one comes.
#[derive(Default, Debug)]
pub(crate) struct TabAnswers {
    asked: [u64; 2],
    whole: [(String, String); 2],
}

/// One answer for a tab slot: the account and conversation it's for,
/// whether it's the early one (the thread's tabs before the middle tier's)
/// or an error, and its JSON.
pub(crate) struct TabAnswer {
    pub(crate) account: String,
    pub(crate) conversation: String,
    pub(crate) early: bool,
    pub(crate) failed: bool,
    pub(crate) text: String,
}

impl TabAnswers {
    /// A new load into `slot`: its ticket.
    pub(crate) fn ask(&mut self, slot: TabSlot) -> u64 {
        self.asked[slot as usize] += 1;
        self.asked[slot as usize]
    }
    /// `ticket`'s answer's text, if it goes into `slot`: not when a later
    /// load's answer is there or coming, nor an early one for the account's
    /// conversation the slot already has a whole answer for.
    pub(crate) fn take(&mut self, slot: TabSlot, ticket: u64, answer: TabAnswer) -> Option<String> {
        let i = slot as usize;
        if self.asked[i] != ticket {
            return None;
        }
        let whose = (answer.account, answer.conversation);
        if answer.early {
            if self.whole[i] == whose {
                return None;
            }
        } else if answer.failed {
            // (An error shows no tabs: the next load's early answer goes in.)
            self.whole[i] = Default::default();
        } else {
            self.whole[i] = whose;
        }
        Some(answer.text)
    }
    /// `slot` shows no tabs any more: its next load is a first one.
    pub(crate) fn forget(&mut self, slot: TabSlot) {
        self.whole[slot as usize] = Default::default();
    }
}

/// The signed-in account, as teams-cli names it for a chat's tabs.
fn tab_account() -> String {
    teams_cli::config::Config::load()
        .map(|c| {
            api::tab_add::account_name(
                &c.tenant_id().unwrap_or_default(),
                &c.user_principal_name().unwrap_or_default(),
            )
        })
        .unwrap_or_default()
}

#[derive(Default)]
pub struct AppHostRust {
    store_json: QString,
    channel_tabs_json: QString,
    meeting_tabs_json: QString,
    /// The conversation whose tabs the call window loads
    /// (meeting_tabs_load): a tab added there reloads into its answer.
    meeting_conversation: String,
    /// Each picker kind's latest store search ("agent" for Add agents, else
    /// a tab picker's kind): an answer to an older one of that kind is
    /// dropped (each picker searches its own kind).
    tab_search_latest: std::collections::HashMap<String, String>,
    /// The latest tabs load of each answer slot: an older one's answers
    /// (a meeting chat's come twice, the middle tier's late) are dropped.
    tab_answers: TabAnswers,
    channel_tab_result: QString,
    page_link_json: QString,
    app_about_json: QString,
    app_details_json: QString,
    app_reviews_json: QString,
    app_similar_json: QString,
    agent_store_json: QString,
    store_page_json: QString,
    app_permissions_json: QString,
    permission_apps_json: QString,
    store_search_json: QString,
    agent_search_json: QString,
    app_added_json: QString,
    app_request_json: QString,
    /// The newest app_request call: an older one's answer isn't published.
    app_request_seq: u64,
    app_links_json: QString,
    /// Apps whose links were asked for already.
    app_links_asked: std::collections::HashSet<String>,
    /// The channel name channel_tabs_load was last given (reloads reuse it).
    channel_tabs_name: String,
    store_busy: bool,
    app_facts_version: i32,
}

impl Drop for AppHostRust {
    fn drop(&mut self) {
        APP_HOST.unregister();
    }
}

impl cxx_qt::Constructor<()> for qobject::AppHostBackend {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = ();

    fn route_arguments(_: ()) -> ((), (), ()) {
        ((), (), ())
    }

    fn new(_: ()) -> AppHostRust {
        AppHostRust::default()
    }

    fn initialize(self: Pin<&mut Self>, _: ()) {
        APP_HOST.register(self);
    }
}

impl qobject::AppHostBackend {
    pub fn video_app_frame_script(&self) -> QString {
        QString::from(include_str!("video_app_frame.js"))
    }

    pub fn store_load(mut self: Pin<&mut Self>) {
        if self.rust().store_busy {
            return;
        }
        self.as_mut().set_store_busy(true);
        let qt = self.qt_thread();
        runtime().spawn(async move {
            // Teams' Store home: its feed and header menus (the store
            // content doc over the ranked catalog).
            let result =
                async { api::store_content::store_home(&TeamsClient::new().await?).await }.await;
            let _ = qt.queue(move |mut this| {
                this.as_mut().set_store_busy(false);
                let text = match result {
                    Ok(home) => json!(home).to_string(),
                    Err(e) => json!({ "error": short_error(&e) }).to_string(),
                };
                this.as_mut().set_store_json(QString::from(text.as_str()));
            });
        });
    }

    pub fn load_permission_apps(mut self: Pin<&mut Self>, team_threads_json: &QString) {
        let teams: Vec<String> =
            serde_json::from_str(&team_threads_json.to_string()).unwrap_or_default();
        let changed: Vec<String> = self
            .as_mut()
            .saved_app_permissions()
            .as_object()
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default();
        self.as_mut().set_permission_apps_json(QString::from(
            json!({ "loading": true, "apps": [] }).to_string().as_str(),
        ));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async { api::app_details::permission_apps(&TeamsClient::new().await?, &teams, &changed).await }.await;
            let _ = qt.queue(move |mut this| {
                let v = match result {
                    Ok(apps) => {
                        let apps: Vec<serde_json::Value> = apps
                            .into_iter()
                            .map(|a| {
                                let pre = api::app_details::device_permissions_preapproved(&a.id);
                                json!({ "id": a.id, "name": a.name, "icon": https_icon(&a.icon), "preapproved": pre, "permissions": a.permissions })
                            })
                            .collect();
                        json!({ "loading": false, "apps": apps })
                    }
                    Err(e) => json!({ "loading": false, "apps": [], "error": short_error(&e) }),
                };
                this.as_mut().set_permission_apps_json(QString::from(v.to_string().as_str()));
            });
        });
    }

    pub fn app_permissions_load(mut self: Pin<&mut Self>, app_id: &QString) {
        let app = app_id.to_string();
        self.as_mut().set_app_permissions_json(QString::from(
            json!({ "app": app, "loading": true }).to_string().as_str(),
        ));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async { api::app_details::definition(&TeamsClient::new().await?, &app).await }.await;
            let _ = qt.queue(move |mut this| {
                let v = match result {
                    Ok(def) => {
                        let pre = api::app_details::device_permissions_preapproved(&app);
                        let saved = this.as_mut().saved_app_permissions();
                        let items: Vec<serde_json::Value> = api::app_details::device_permissions(&def)
                            .into_iter()
                            .map(|d| {
                                let on = saved.pointer(&format!("/{}/{}", app.to_lowercase(), d.kind)).and_then(|b| b.as_bool()).unwrap_or(pre);
                                json!({ "kind": d.kind, "title": d.title, "subtitle": d.subtitle, "on": on })
                            })
                            .collect();
                        json!({
                            "app": app,
                            "name": def.get("name").and_then(|n| n.as_str()).unwrap_or_default(),
                            "icon": https_icon(def.get("largeImageUrl").and_then(|n| n.as_str()).unwrap_or_default()),
                            "preapproved": pre,
                            "items": items,
                        })
                    }
                    Err(e) => json!({ "app": app, "error": short_error(&e) }),
                };
                this.as_mut().set_app_permissions_json(QString::from(v.to_string().as_str()));
            });
        });
    }

    /// App permissions changed on this device: {appId: {kind: bool}}.
    pub(super) fn saved_app_permissions(self: Pin<&mut Self>) -> serde_json::Value {
        let raw = settings::setting("appDevicePermissions");
        serde_json::from_str(&raw).unwrap_or_else(|_| json!({}))
    }

    pub fn app_permission(mut self: Pin<&mut Self>, app_id: &QString, kind: &QString) -> bool {
        let (app, kind) = (app_id.to_string().to_lowercase(), kind.to_string());
        if !web_permission_allowed_by_policy(&app, &kind) {
            return false;
        }
        let saved = self.as_mut().saved_app_permissions();
        saved
            .pointer(&format!("/{app}/{kind}"))
            .and_then(|b| b.as_bool())
            .unwrap_or_else(|| api::app_details::device_permissions_preapproved(&app))
    }

    pub fn app_permission_for(
        mut self: Pin<&mut Self>,
        app_id: &QString,
        kind: &QString,
        origin: &QString,
    ) -> QString {
        let app = app_id.to_string();
        let k = kind.to_string();
        if app.is_empty()
            || !["media", "geolocation", "notifications"].contains(&k.as_str())
            || !web_permission_allowed_by_policy(&app, &k)
        {
            return QString::from("deny");
        }
        let origin_ok = match self.as_mut().app_facts_lookup(&app) {
            FactsLookup::Known(f) => api::app_host::device_origin_allowed(&origin.to_string(), &f),
            FactsLookup::Failed => {
                tracing::info!(app = %app, "device permission refused: the app's definition is unknown");
                return QString::from("deny");
            }
            FactsLookup::Pending => return QString::from("pending"),
        };
        if !origin_ok {
            tracing::info!(app = %app_id, kind = %k, "device permission refused: the page isn't one of the app's");
            return QString::from("deny");
        }
        let ok = self.as_mut().app_permission(app_id, kind);
        QString::from(if ok { "grant" } else { "deny" })
    }

    /// An app's facts (its definition) if read this run. Otherwise its
    /// definition is read, once: "pending" while that runs (the caller
    /// asks again when app_facts_version is bumped), "failed" once it
    /// failed.
    pub(super) fn app_facts_lookup(self: Pin<&mut Self>, app: &str) -> FactsLookup {
        if let Some(f) = api::app_host::cached_facts(app) {
            return FactsLookup::Known(f);
        }
        static LOOKUPS: std::sync::Mutex<Vec<(String, bool)>> = std::sync::Mutex::new(Vec::new());
        let state = {
            let mut l = LOOKUPS.lock().unwrap_or_else(|e| e.into_inner());
            let state = l.iter().find(|(a, _)| a == app).map(|(_, failed)| *failed);
            if state.is_none() {
                l.push((app.to_string(), false));
            }
            state
        };
        match state {
            Some(true) => return FactsLookup::Failed,
            Some(false) => return FactsLookup::Pending,
            None => {}
        }
        let qt = self.qt_thread();
        let app = app.to_string();
        runtime().spawn(async move {
            let r = async { api::app_host::facts(&TeamsClient::new().await?, &app).await }.await;
            let failed = r.is_err();
            if let Err(e) = r {
                tracing::warn!("app definition for device permissions: {}", short_error(&e));
            }
            {
                let mut l = LOOKUPS.lock().unwrap_or_else(|e| e.into_inner());
                l.retain(|(a, _)| *a != app);
                if failed {
                    l.push((app, true));
                }
            }
            let _ = qt.queue(|mut this| {
                let v = this.rust().app_facts_version + 1;
                this.as_mut().set_app_facts_version(v);
            });
        });
        FactsLookup::Pending
    }

    pub fn app_facts_ready(self: Pin<&mut Self>, app_id: &QString) -> bool {
        !matches!(
            self.app_facts_lookup(&app_id.to_string()),
            FactsLookup::Pending
        )
    }

    pub fn set_app_permission(
        mut self: Pin<&mut Self>,
        app_id: &QString,
        kind: &QString,
        on: bool,
    ) {
        let (app, kind) = (app_id.to_string().to_lowercase(), kind.to_string());
        let mut saved = self.as_mut().saved_app_permissions();
        if !saved.get(&app).is_some_and(|v| v.is_object()) {
            saved[&app] = json!({});
        }
        saved[&app][&kind] = json!(on);
        let text = saved.to_string();
        settings::set_setting(
            &QString::from("appDevicePermissions"),
            &QString::from(text.as_str()),
        );
        // Show the change.
        let current: serde_json::Value =
            serde_json::from_str(&self.rust().app_permissions_json.to_string()).unwrap_or_default();
        if current
            .get("app")
            .and_then(|a| a.as_str())
            .is_some_and(|a| a.eq_ignore_ascii_case(&app))
        {
            let mut c = current;
            if let Some(items) = c.get_mut("items").and_then(|i| i.as_array_mut()) {
                for it in items
                    .iter_mut()
                    .filter(|it| it.get("kind").and_then(|k| k.as_str()) == Some(kind.as_str()))
                {
                    it["on"] = json!(on);
                }
            }
            self.as_mut()
                .set_app_permissions_json(QString::from(c.to_string().as_str()));
        }
    }

    pub fn store_page_load(mut self: Pin<&mut Self>, id: &QString) {
        let id = id.to_string();
        self.as_mut().set_store_page_json(QString::from(
            json!({ "id": id, "loading": true }).to_string().as_str(),
        ));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result =
                async { api::store_content::store_page(&TeamsClient::new().await?, &id).await }
                    .await;
            let _ = qt.queue(move |mut this| {
                let v = match result {
                    Ok(p) => json!(p),
                    Err(e) => json!({ "id": id, "error": short_error(&e) }),
                };
                this.as_mut()
                    .set_store_page_json(QString::from(v.to_string().as_str()));
            });
        });
    }

    pub fn store_request(self: Pin<&mut Self>, kind: &QString, id: &QString, payload: &QString) {
        let (kind, id, payload) = (kind.to_string(), id.to_string(), payload.to_string());
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let p: serde_json::Value = serde_json::from_str(&payload).unwrap_or_default();
            let s = |k: &str| p.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
            let result: anyhow::Result<serde_json::Value> = async {
                let c = TeamsClient::new().await?;
                Ok(match kind.as_str() {
                    "devices" => json!(api::devices::collection(&c, &s("key")).await?),
                    "device" => json!(api::devices::details(&c, &s("id")).await?),
                    "manageApps" => json!({ "sort": s("sort"), "apps": api::manage_apps::installed(&c, &s("sort")).await? }),
                    "appBar" | "appBarChange" => {
                        let mut apps = if kind == "appBar" {
                            api::app_bar::load(&c).await?
                        } else {
                            let target = p.get("target").and_then(|t| t.as_i64()).unwrap_or(0);
                            api::app_bar::change(&c, &s("app"), &s("op"), target).await?
                        };
                        // Apps the organization's policy blocks aren't shown.
                        let policy = teams_cli::policy::current();
                        apps.retain(|a| policy.app_allowed(&a.id, a.core));
                        // The app CDN sends icons as application/octet-stream,
                        // which Qt's image loader won't decode: the bar's and
                        // the flyout's icons come from the private image cache.
                        let shown: Vec<usize> = apps.iter().enumerate().filter(|(_, a)| !a.core && (a.flyout || a.order.is_some())).map(|(i, _)| i).collect();
                        let fetches = shown.iter().map(|&i| {
                            let (icon, outline) = (apps[i].icon.clone(), apps[i].outline.clone());
                            let c = &c;
                            async move {
                                // Only an https icon, from the cache: any other
                                // (or one that won't load) shows none.
                                let f = |u: String| async move {
                                    if https_icon(&u).is_empty() {
                                        return String::new();
                                    }
                                    public_image_file(c, &u).await.map(|p| format!("file://{}", p.display())).unwrap_or_default()
                                };
                                (f(icon).await, f(outline).await)
                            }
                        });
                        let files = futures::future::join_all(fetches).await;
                        for (&i, (icon, outline)) in shown.iter().zip(files) {
                            apps[i].icon = icon;
                            apps[i].outline = outline;
                        }
                        // Bots you have a chat with get Teams' Block / Unblock
                        // bot conversation.
                        let bots: Vec<usize> = shown.iter().copied().filter(|&i| !apps[i].bot_id.is_empty()).collect();
                        let chats = futures::future::join_all(bots.iter().map(|&i| api::bot_chat(&c, &apps[i].bot_id))).await;
                        for (&i, chat) in bots.iter().zip(chats) {
                            if let Some((id, blocked)) = chat {
                                apps[i].bot_chat = id;
                                apps[i].bot_blocked = blocked;
                            }
                        }
                        json!({ "apps": apps })
                    }
                    // Teams' Block / Unblock bot conversation (the app bar
                    // menu of a bot you have a chat with).
                    "blockBotChat" => {
                        let block = p.get("block").and_then(|b| b.as_bool()).unwrap_or(true);
                        api::set_messaging_disabled(&c, &s("chat"), block).await?;
                        json!({ "chat": s("chat"), "blocked": block })
                    }
                    "uninstall" => {
                        api::manage_apps::uninstall(&c, &s("app"), &s("thread")).await?;
                        json!({ "ok": true })
                    }
                    "submitApp" => {
                        let path = crate::link_gate::file_url_to_path(&s("file"));
                        json!({ "ok": true, "id": api::manage_apps::submit_app(&c, &path).await? })
                    }
                    _ => anyhow::bail!("unknown"),
                })
            }
            .await;
            let answer = match result {
                Ok(v) => v.to_string(),
                Err(e) => {
                    tracing::warn!("store {kind} failed: {}", short_error(&e));
                    json!({ "error": short_error(&e) }).to_string()
                }
            };
            let blocked = kind == "blockBotChat" && !answer.contains("\"error\"");
            let _ = qt.queue(move |mut this| {
                if blocked {
                    CHAT.with(|c| c.reload_chats());
                }
                this.as_mut().store_reply(QString::from(id.as_str()), QString::from(answer.as_str()))
            });
        });
    }

    pub fn store_search(mut self: Pin<&mut Self>, query: &QString) {
        let q = query.to_string();
        self.as_mut().set_store_search_json(QString::from(
            json!({ "query": q, "loading": true }).to_string().as_str(),
        ));
        if q.trim().is_empty() {
            return;
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                api::store_content::search_store(&TeamsClient::new().await?, q.trim()).await
            }
            .await;
            let _ = qt.queue(move |mut this| {
                let current: serde_json::Value =
                    serde_json::from_str(&this.rust().store_search_json.to_string())
                        .unwrap_or_default();
                if current.get("query").and_then(|x| x.as_str()) != Some(q.as_str()) {
                    return;
                }
                let v = match result {
                    Ok(r) => json!({ "query": q, "results": r }),
                    Err(e) => json!({ "query": q, "results": [], "error": short_error(&e) }),
                };
                this.as_mut()
                    .set_store_search_json(QString::from(v.to_string().as_str()));
            });
        });
    }

    pub fn channel_tabs_load(
        mut self: Pin<&mut Self>,
        team_id: &QString,
        channel_id: &QString,
        channel_name: &QString,
    ) {
        let (team, channel, name) = (
            team_id.to_string(),
            channel_id.to_string(),
            channel_name.to_string(),
        );
        // Only a channel has a channel's tabs (Posts, Shared, its own): a
        // load asked for a chat (the conversation switching from a channel
        // to a chat) would give the chat those.
        if !(channel.ends_with("@thread.tacv2") || channel.ends_with("@thread.skype")) {
            return;
        }
        self.as_mut().rust_mut().channel_tabs_name = name.clone();
        // (A chat's answer still to come mustn't replace the channel's, nor
        // this one a later load's.)
        let ticket = self
            .as_mut()
            .rust_mut()
            .tab_answers
            .ask(TabSlot::Conversation);
        let account = tab_account();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                api::tabs::channel_tabs(&TeamsClient::new().await?, &team, &channel, &name).await
            }
            .await;
            let _ = qt.queue(move |this| {
                let failed = result.is_err();
                let text = match result {
                    Ok(tabs) => {
                        json!({ "channel": channel, "kind": "channel", "tabs": allowed_tabs(tabs) })
                            .to_string()
                    }
                    Err(e) => {
                        json!({ "channel": channel, "kind": "channel", "error": short_error(&e) })
                            .to_string()
                    }
                };
                this.put_tabs(
                    TabSlot::Conversation,
                    ticket,
                    TabAnswer {
                        account,
                        conversation: channel,
                        early: false,
                        failed,
                        text,
                    },
                );
            });
        });
    }

    pub fn app_caching_limits(&self) -> QString {
        // A Microsoft 365 Copilot licence (as the config keeps it; off when
        // the organization's policy turns Copilot off) changes the limits.
        let copilot = teams_cli::config::Config::load()
            .ok()
            .and_then(|c| c.get_license_details())
            .and_then(|l| l["isCopilot"].as_bool())
            .unwrap_or(false)
            && teams_cli::policy::current().copilot_allowed();
        let l = api::app_caching::limits(|k| api::ecs::setting("extensibility", k), copilot);
        QString::from(serde_json::to_string(&l).unwrap_or_default().as_str())
    }

    pub fn app_host_page(&self, title: &QString) -> QString {
        let esc = |t: &str| {
            t.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
        };
        QString::from(
            format!(
                "<!doctype html><html lang=\"en-us\"><head><meta charset=\"utf-8\"><title>{}</title>\
                 <style>html,body{{margin:0;padding:0;width:100%;height:100%;overflow:hidden;background:transparent}} iframe{{display:block}}</style>\
                 </head><body></body></html>",
                esc(&title.to_string())
            )
            .as_str(),
        )
    }

    pub fn app_host_script(&self) -> QString {
        QString::from(include_str!("app_host.js"))
    }

    pub fn media_gate_script(&self) -> QString {
        QString::from(media_gate_source(media_gate_key()).as_str())
    }

    pub fn harness_guard_script(&self) -> QString {
        QString::from(
            harness_guard_source(
                teams_cli::api::harness_guard::harness_run(),
                teams_cli::api::harness_guard::extra_test_accounts(),
                teams_cli::api::harness_guard::page_key(),
            )
            .as_str(),
        )
    }

    pub fn harness_guard_on(&self) -> bool {
        cfg!(feature = "test-harness") && teams_cli::api::harness_guard::harness_run()
    }

    pub fn media_allow_script(self: Pin<&mut Self>, app_id: &QString) -> QString {
        // The pages OST's permission handler would let have the camera
        // (app_host::device_origin_allowed): none until the app's
        // definition has been read.
        let rules = match self.app_facts_lookup(&app_id.to_string()) {
            FactsLookup::Known(f) => media_origin_rules(&f),
            FactsLookup::Pending | FactsLookup::Failed => json!({ "domains": [] }),
        };
        QString::from(media_allow_source(media_gate_key(), &rules).as_str())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn app_host_request(
        self: Pin<&mut Self>,
        app_id: &QString,
        thread: &QString,
        team_thread: &QString,
        tab_id: &QString,
        kind: &QString,
        id: &QString,
        payload: &QString,
    ) {
        let (app, thread, team, tab, kind, id, payload) = (
            app_id.to_string(),
            thread.to_string(),
            team_thread.to_string(),
            tab_id.to_string(),
            kind.to_string(),
            id.to_string(),
            payload.to_string(),
        );
        // A channel meeting's tab lives on the meeting's post
        // ("<channel>;messageid=<post>", api::tab_add::meeting_post): its
        // app sees the channel; its tab property is the post's.
        let home = thread.clone();
        let thread =
            api::tab_add::meeting_post(&home).map_or_else(|| home.clone(), |(c, _)| c.to_string());
        let qt = self.qt_thread();
        runtime().spawn(async move {
            // An app the organization's policy blocks gets nothing from its
            // host (no context, no tokens, no personal tab): it doesn't run.
            // Teams' own core apps (Calendar's forms…) aren't governed by
            // the app lists.
            if !app_host_allowed(&app).await {
                tracing::info!(app, "app blocked by your organization");
                let answer = json!({ "error": tr("This app is blocked by your organization."), "blocked": true })
                    .to_string();
                let _ = qt.queue(move |mut this| {
                    this.as_mut()
                        .app_host_reply(QString::from(id.as_str()), QString::from(answer.as_str()))
                });
                return;
            }
            let p: serde_json::Value = serde_json::from_str(&payload).unwrap_or_default();
            let s = |k: &str| p.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
            // The asking page's sites and a Microsoft-owned launch's own
            // valid domains, as the host passes them (for origin checks).
            let app_sites = || api::app_host::HostSites { team_site_domain: s("teamSiteDomain"), my_site_domain: s("mySiteDomain"), ..Default::default() };
            let app_launch_domains = || -> Vec<String> {
                p.get("launchDomains")
                    .and_then(|a| a.as_array())
                    .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                    .unwrap_or_default()
            };
            let answer = match kind.as_str() {
                "context" => match TeamsClient::new().await {
                    Ok(c) => match api::app_host::context(&c, &app, &thread, &team).await {
                        Ok(mut v) => {
                            // Copilot's context also names your OneDrive site.
                            if p.get("mySite").and_then(|b| b.as_bool()).unwrap_or(false)
                                && let Some((domain, path)) = api::app_host::my_site(&c).await
                            {
                                v["mySiteDomain"] = json!(domain);
                                v["mySitePath"] = json!(path);
                            }
                            json!({ "context": v, "deepNaa": api::app_host::deep_naa(&app) }).to_string()
                        }
                        Err(e) => json!({ "error": short_error(&e) }).to_string(),
                    },
                    Err(e) => json!({ "error": short_error(&e) }).to_string(),
                },
                // A personal app from the app bar: its personal tab (Teams'
                // address with placeholders, entity id) and whether Teams
                // hides its header.
                "personalTab" => {
                    let r = async {
                        let c = TeamsClient::new().await?;
                        let f = api::app_host::facts(&c, &app).await?;
                        let tab = api::app_host::personal_tab(&f, &s("entity")).cloned().context("The app has no personal tab")?;
                        anyhow::Ok(json!({ "tab": tab, "fullScreen": f.full_screen }))
                    }
                    .await;
                    match r {
                        Ok(v) => v.to_string(),
                        Err(e) => {
                            tracing::warn!("personal tab of {app}: {}", short_error(&e));
                            json!({ "error": short_error(&e) }).to_string()
                        }
                    }
                }
                // The app's valid domains (its frame may load only those),
                // and whether it gets teams.fullTrust in the runtime answer
                // (full-trust and Microsoft's own apps only).
                "validDomains" => {
                    let facts = match TeamsClient::new().await {
                        Ok(c) => api::app_host::facts(&c, &app).await.unwrap_or_default(),
                        Err(_) => Default::default(),
                    };
                    // Filled from the app's context, as Teams checks them.
                    let sites = api::app_host::HostSites { team_site_domain: s("teamSiteDomain"), my_site_domain: s("mySiteDomain"), ..Default::default() };
                    let mut domains = api::app_host::app_domains(&facts, &sites);
                    // Outlook's hosted calendar (OST's frame of Teams' Calendar).
                    if app.eq_ignore_ascii_case(api::app_bar::CALENDAR) {
                        domains.extend(api::app_host::hosted_calendar_domains());
                    }
                    json!({ "domains": domains, "fullTrust": api::app_host::joined_teams_allowed(&facts) }).to_string()
                }
                // teams.fullTrust.joinedTeams.getUserJoinedTeams (Shifts):
                // every team you're in, for Teams' full-trust and
                // Microsoft's own apps only (review M-02.3); any other app
                // gets an empty list.
                "joinedTeams" => {
                    let r = async {
                        let c = TeamsClient::new().await?;
                        let f = api::app_host::facts(&c, &app).await?;
                        if !api::app_host::joined_teams_allowed(&f) {
                            tracing::warn!("joinedTeams refused for {app}: not a full-trust or Microsoft app");
                            return anyhow::Ok(Vec::new());
                        }
                        // Only for the app's own pages.
                        if !api::app_host::page_may_read_account(&s("origin"), &f, &app_sites(), &app_launch_domains()) {
                            tracing::warn!("joinedTeams refused for {app}: the asking page isn't one of the app's");
                            return anyhow::Ok(Vec::new());
                        }
                        api::teams::list_teams_csa(&c).await
                    }
                    .await;
                    api::app_host::joined_teams_from(&r.unwrap_or_default()).to_string()
                }
                // The page guard's question about a hosted page's change
                // to an existing event, in a harness run (TASK-0844): the
                // same check as OST's own requests', answered for that
                // question only and signed with this run's key, so only the
                // guard that asked can take it. Nothing is sent from here.
                // Only in a test-harness build: elsewhere the name is
                // unknown, as any other.
                #[cfg(feature = "test-harness")]
                "harnessCheck" => {
                    let q = s("id");
                    use teams_cli::api::harness_guard as guard;
                    let r: guard::PageRequest = serde_json::from_value(p.clone()).unwrap_or_default();
                    // (Outside a harness run, a no at once, nothing kept; an
                    // id asked before is a no: one answer per question.)
                    let ok = guard::harness_run() && !q.is_empty() && q.len() <= 64 && guard::page_question_first(&q) && guard::check_page(&r).await.is_ok();
                    let sig = guard::page_answer_sig(guard::page_key(), &q, ok, &r);
                    json!({ "id": q, "ok": ok, "sig": sig }).to_string()
                }
                // The token Teams posts with a server-rendered app's first
                // page (Copilot): brokered for the app's own Azure AD app
                // and resource, as for the page's NAA GetToken. Never logged.
                "ssrToken" => {
                    let r = async {
                        let c = TeamsClient::new().await?;
                        let f = api::app_host::facts(&c, &app).await?;
                        anyhow::ensure!(!f.web_app_id.is_empty() && f.web_app_resource.starts_with("https://"), "No web application for the app");
                        // Only for a page of the app's own (TASK-0353).
                        let sites = api::app_host::HostSites { team_site_domain: s("teamSiteDomain"), my_site_domain: s("mySiteDomain"), ..Default::default() };
                        anyhow::ensure!(api::app_host::sso_origin_allowed(&s("origin"), &f, &sites, &[]), "The page is not one of the app's");
                        let scope = format!("{}/.default", f.web_app_resource.trim_end_matches('/'));
                        teams_cli::auth::oauth::brokered_token(&f.web_app_id, &s("origin"), &scope, None).await
                    }
                    .await;
                    match r {
                        Ok((t, _)) => json!({ "token": t }).to_string(),
                        Err(e) => {
                            tracing::warn!("server-rendering token for {app} failed: {}", short_error(&e));
                            json!({ "error": short_error(&e) }).to_string()
                        }
                    }
                }
                // Teams' NAA broker: trusted when the asking frame is one
                // of the app's valid domains, or one the app added.
                "naa" => {
                    let origin = s("origin");
                    let facts = match TeamsClient::new().await {
                        Ok(c) => api::app_host::facts(&c, &app).await.unwrap_or_default(),
                        Err(_) => Default::default(),
                    };
                    // Origins an app adds count only for Microsoft's own
                    // apps that Teams offers deeply nested NAA to (Teams'
                    // isRestrictedToMicrosoftOwnedApps and
                    // canParentManageNAATrustedOrigins).
                    let asked = p.get("requestedTrust").and_then(|v| v.as_bool()).unwrap_or(false);
                    let requested = api::app_host::naa_added_origin_trusted(&app, &facts, asked);
                    // A Microsoft-owned launch's own valid domains (Teams'
                    // launch input for the workflow suggestion's dialog).
                    let launch: Vec<String> = p
                        .get("launchDomains")
                        .and_then(|a| a.as_array())
                        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                        .unwrap_or_default();
                    let sites = api::app_host::HostSites { team_site_domain: s("teamSiteDomain"), my_site_domain: s("mySiteDomain"), ..Default::default() };
                    let trusted = requested || api::app_host::sso_origin_allowed(&origin, &facts, &sites, &launch);
                    // A frame nested in the app's frame (deeply nested NAA)
                    // gets tokens only from a trusted origin (review H-01).
                    let nested = p.get("nested").and_then(|v| v.as_bool()).unwrap_or(false);
                    let may_mint = api::app_host::nested_naa_tokens_allowed(&origin, &facts, trusted, nested);
                    teams_cli::auth::broker::execute(&s("request"), &origin, trusted, may_mint).await
                }
                // OneDrive's Copilot pane (chat.aspx) asks its host for
                // tokens (fetchAuthToken {type, resource}); OST answers
                // as Teams' OneDrive does, for the tenant's own SharePoint
                // sites and the services the pane names by type only
                // (review H-08.e). Never logged.
                "odspToken" => {
                    let r = async {
                        // (Only OneDrive's Copilot pane asks: off with
                        // Copilot by the organization's policy.)
                        anyhow::ensure!(
                            teams_cli::policy::current().copilot_allowed(),
                            tr("Copilot is turned off by your organization.")
                        );
                        let c = TeamsClient::new().await?;
                        let hosts = api::app_host::tenant_sharepoint_hosts(&api::app_host::sharepoint_host(&c).await);
                        let resource = api::app_host::odsp_token_resource(&s("type"), &s("resource"), &hosts)?;
                        teams_cli::auth::oauth::access_token_for(&format!("{resource}/.default")).await
                    }
                    .await;
                    match r {
                        Ok(t) => json!({ "token": t }).to_string(),
                        Err(e) => {
                            // (The resource's host only: never a token.)
                            let host = reqwest::Url::parse(&s("resource")).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
                            tracing::warn!(kind = %s("type"), host = %host, "OneDrive Copilot token failed: {}", short_error(&e));
                            json!({ "error": short_error(&e) }).to_string()
                        }
                    }
                }
                "sso" => {
                    let asked: Vec<String> = p
                        .get("resources")
                        .and_then(|a| a.as_array())
                        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                        .unwrap_or_default();
                    // The page that asked (TASK-0353): only the app's own
                    // pages get its tokens, as Teams answers only them.
                    let origin = s("origin");
                    let r = async {
                        let c = TeamsClient::new().await?;
                        let calendar = app.eq_ignore_ascii_case(api::app_bar::CALENDAR);
                        let f = match api::app_host::facts(&c, &app).await {
                            Ok(f) => f,
                            // Outlook's hosted calendar is OST's own frame of
                            // Teams' Calendar: its pages are Outlook's.
                            Err(_) if calendar => Default::default(),
                            Err(e) => return Err(e),
                        };
                        let sites = api::app_host::HostSites {
                            team_site_domain: s("teamSiteDomain"),
                            my_site_domain: s("mySiteDomain"),
                            tid: c.tenant_id().unwrap_or_default(),
                            ..Default::default()
                        };
                        let sites = if f.full_trust { sites.with_tenant_host(&api::app_host::sharepoint_host(&c).await) } else { sites };
                        let launch: Vec<String> = p
                            .get("launchDomains")
                            .and_then(|a| a.as_array())
                            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                            .unwrap_or_default();
                        let own = api::app_host::sso_origin_allowed(&origin, &f, &sites, &launch)
                            || (calendar && api::app_host::origin_valid_for_app(&origin, &api::app_host::hosted_calendar_domains()));
                        anyhow::ensure!(own, "The asking page is not one of the app's");
                        // Teams' calendar (Outlook's hosted calendar): its own
                        // app's token through Teams' broker, for Outlook, and
                        // only for the resources Teams lists for it.
                        if calendar {
                            let resource = asked.first().cloned().unwrap_or_else(|| "https://outlook.office.com".into());
                            anyhow::ensure!(
                                resource.starts_with("https://") && api::app_host::resource_listed(&resource, &api::app_host::calendar_resources(), &origin, &sites),
                                "Invalid resource"
                            );
                            // Teams' own services (the calling stack's ic3,
                            // for the form's Teams meeting): Teams' token.
                            if !(resource.starts_with("https://outlook.office.com") || resource.starts_with("https://outlook.office365.com")) {
                                return teams_cli::auth::oauth::access_token_for(&format!("{}/.default", resource.trim_end_matches('/'))).await;
                            }
                            let (t, _) = teams_cli::auth::oauth::brokered_token(
                                api::calendar::HOSTED_CALENDAR_APP,
                                "https://outlook.office.com",
                                &format!("{}/.default", resource.trim_end_matches('/')),
                                None,
                            )
                            .await?;
                            return Ok(t);
                        }
                        let overrides = api::app_host::full_trust_override(&app);
                        let resource = api::app_host::sso_resource(&f, &origin, &sites, p.get("resources"), overrides.as_deref())?;
                        teams_cli::auth::oauth::access_token_for(&format!("{}/.default", resource.trim_end_matches('/'))).await
                    }
                    .await;
                    match r {
                        Ok(t) => {
                            // The resources only, never the token.
                            tracing::info!(?asked, origin = %origin, "getAuthToken for {app}");
                            json!({ "token": t }).to_string()
                        }
                        Err(e) => {
                            tracing::warn!(?asked, origin = %origin, "getAuthToken for {app} failed: {}", short_error(&e));
                            json!({ "error": "FailedToGetToken" }).to_string()
                        }
                    }
                }
                // Share to Outlook: the draft Teams' middle tier makes of
                // the conversation, and the compose page Teams frames.
                // Not from a meeting chat that hides attendees' names: the
                // draft Microsoft makes names everyone in it (TASK-0642).
                "stoCreate" if crate::backend::identity_mask::for_chat(&thread).is_some() => {
                    json!({ "error": crate::backend::tr("This meeting hides attendees' names, so its chat can't be shared to Outlook.") }).to_string()
                }
                "stoCreate" => {
                    let r = async { api::app_host::share_to_outlook_email(&TeamsClient::new().await?, &thread, &s("messageId"), &s("bodyType")).await }.await;
                    match r {
                        Ok(id) => json!({ "emailId": id, "url": api::app_host::share_to_outlook_compose_url(&id, "en-us") }).to_string(),
                        Err(e) => {
                            tracing::warn!("share to Outlook draft failed: {}", short_error(&e));
                            json!({ "error": short_error(&e) }).to_string()
                        }
                    }
                }
                // Closed without sending: Teams discards the draft.
                "stoDiscard" => {
                    let r = async { api::app_host::share_to_outlook_discard(&TeamsClient::new().await?, &s("emailId")).await }.await;
                    if let Err(e) = &r {
                        tracing::warn!("discarding the share to Outlook draft failed: {}", short_error(e));
                    }
                    json!({ "ok": r.is_ok() }).to_string()
                }
                // Immersive Reader: Teams' own token for the reader service
                // (immersiveReaderServiceUrlV2). Never logged.
                "irToken" => match teams_cli::auth::oauth::access_token_for("https://immersivereader.cloud.microsoft/.default").await {
                    Ok(t) => json!({ "token": t }).to_string(),
                    Err(e) => {
                        tracing::warn!("Immersive Reader token failed: {}", short_error(&e));
                        // Teams falls back to "anonymous".
                        json!({ "token": "anonymous" }).to_string()
                    }
                },
                // A Word, Excel or PowerPoint file in Office for the web,
                // as Teams' "Teams" choice opens it: the Office app and the
                // file's subEntityId.
                "officeOpen" => {
                    let r = async {
                        let c = TeamsClient::new().await?;
                        api::office_open::open_info(&c, &s("url"), &s("driveId"), &s("itemId"), &s("caller")).await
                    }
                    .await;
                    match r {
                        Ok(v) => v.to_string(),
                        Err(e) => {
                            tracing::warn!("opening the file in OST failed: {}", short_error(&e));
                            json!({ "error": short_error(&e) }).to_string()
                        }
                    }
                }
                // getChatMembers: the chat's members' sign-in names, for
                // the app's own pages only.
                "chatMembers" => {
                    let r = async {
                        let c = TeamsClient::new().await?;
                        let f = api::app_host::facts(&c, &app).await?;
                        if !api::app_host::page_may_read_account(&s("origin"), &f, &app_sites(), &app_launch_domains()) {
                            tracing::warn!("chatMembers refused for {app}: the asking page isn't one of the app's");
                            return anyhow::Ok(Vec::new());
                        }
                        api::tab_add::chat_member_upns(&c, &thread).await
                    }
                    .await;
                    json!({ "upns": r.unwrap_or_default() }).to_string()
                }
                // A meeting chat's Whiteboard: the meeting's own board
                // (Teams' fluidboard), and keeping the board Whiteboard
                // reports (changeWhiteboardUrl).
                "board" => {
                    let r = async { api::app_host::meeting_board(&TeamsClient::new().await?, &thread, &s("message"), &s("organizer"), &s("title")).await }.await;
                    match r {
                        Ok(u) => json!({ "url": u }).to_string(),
                        Err(e) => {
                            tracing::warn!("meeting board for {thread} failed: {}", short_error(&e));
                            json!({ "error": short_error(&e) }).to_string()
                        }
                    }
                }
                "saveBoard" => {
                    let r = async { api::app_host::save_meeting_board(&TeamsClient::new().await?, &thread, &s("message"), &s("organizer"), &s("url")).await }.await;
                    if let Err(e) = &r {
                        tracing::warn!("saving the meeting board for {thread} failed: {}", short_error(e));
                    }
                    json!({ "ok": r.is_ok() }).to_string()
                }
                "saveTab" => {
                    let settings = p.get("settings").cloned().unwrap_or_default();
                    let r = async {
                        let c = TeamsClient::new().await?;
                        // The address must be one of the app's valid
                        // domains, as Teams checks it (review M-02.2c): it
                        // is saved for the channel, and every member's OST
                        // then frames it as the app's own page.
                        let url = settings.get("contentUrl").and_then(|v| v.as_str()).unwrap_or_default();
                        api::tab_add::ensure_app_content_url(&c, &app, url, &s("teamSiteDomain"), &s("mySiteDomain")).await?;
                        api::tab_add::set_settings(&c, &home, &tab, &settings).await
                    }
                    .await;
                    match r {
                        Ok(()) => json!({ "ok": true }).to_string(),
                        Err(e) => {
                            tracing::warn!("saving tab {tab} settings failed: {}", short_error(&e));
                            json!({ "ok": false, "error": short_error(&e) }).to_string()
                        }
                    }
                }
                _ => json!({ "error": "unknown" }).to_string(),
            };
            let _ = qt.queue(move |mut this| this.as_mut().app_host_reply(QString::from(id.as_str()), QString::from(answer.as_str())));
        });
    }

    pub fn app_about_load(self: Pin<&mut Self>, app_id: &QString) {
        let app = app_id.to_string();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result =
                async { api::tabs::app_about(&TeamsClient::new().await?, &app).await }.await;
            let _ = qt.queue(move |mut this| {
                let text = match result {
                    Ok(about) => json!({ "app": app, "about": about }).to_string(),
                    Err(e) => json!({ "app": app, "error": short_error(&e) }).to_string(),
                };
                this.as_mut()
                    .set_app_about_json(QString::from(text.as_str()));
            });
        });
    }

    pub fn app_details_load(mut self: Pin<&mut Self>, app_id: &QString) {
        let app = app_id.to_string();
        self.as_mut().set_app_details_json(QString::from(
            json!({ "app": app, "loading": true }).to_string().as_str(),
        ));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result =
                async { api::app_details::details(&TeamsClient::new().await?, &app).await }.await;
            let _ = qt.queue(move |mut this| {
                let text = match result {
                    Ok(d) => {
                        let card = api::app_details::share_card(&d);
                        json!({ "app": app, "details": d, "card": card }).to_string()
                    }
                    Err(e) => json!({ "app": app, "error": short_error(&e) }).to_string(),
                };
                this.as_mut()
                    .set_app_details_json(QString::from(text.as_str()));
            });
        });
    }

    pub fn app_reviews_load(
        self: Pin<&mut Self>,
        app_id: &QString,
        sort: &QString,
        first: i32,
        append: bool,
    ) {
        let app = app_id.to_string();
        let sort = sort.to_string();
        // The next page continues what's shown, for the same app and order.
        let shown: serde_json::Value =
            serde_json::from_str(&self.rust().app_reviews_json.to_string()).unwrap_or_default();
        let next = (append && shown["app"] == app.as_str() && shown["sort"] == sort.as_str())
            .then(|| shown["next"].as_str().unwrap_or_default().to_string())
            .filter(|n| !n.is_empty());
        if append && next.is_none() {
            return;
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::app_details::reviews(
                    &client,
                    &app,
                    api::app_details::ReviewSort::parse(&sort),
                    first.max(1) as usize,
                    next.as_deref(),
                )
                .await
            }
            .await;
            let _ = qt.queue(move |mut this| {
                let text = match result {
                    Ok(page) => {
                        let mut reviews = Vec::new();
                        if append {
                            let shown: serde_json::Value =
                                serde_json::from_str(&this.rust().app_reviews_json.to_string())
                                    .unwrap_or_default();
                            if shown["app"] == app.as_str() && shown["sort"] == sort.as_str() {
                                reviews = shown["reviews"].as_array().cloned().unwrap_or_default();
                            }
                        }
                        reviews.extend(page.reviews.iter().map(|r| json!(r)));
                        json!({ "app": app, "sort": sort, "count": page.count, "reviews": reviews,
                                "next": page.next, "more": !page.next.is_empty() })
                        .to_string()
                    }
                    Err(e) => {
                        json!({ "app": app, "sort": sort, "error": short_error(&e) }).to_string()
                    }
                };
                this.as_mut()
                    .set_app_reviews_json(QString::from(text.as_str()));
            });
        });
    }

    pub fn app_links_load(mut self: Pin<&mut Self>, app_id: &QString) {
        let app = app_id.to_string();
        if app.is_empty() || !self.as_mut().rust_mut().app_links_asked.insert(app.clone()) {
            return;
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result =
                async { api::app_details::definition(&TeamsClient::new().await?, &app).await }
                    .await;
            let Ok(def) = result else { return };
            let s = |k: &str| {
                def.get(k)
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string()
            };
            let entry = json!({
                "privacy": api::tabs::https_url(&s("privacyUrl")),
                "terms": api::tabs::https_url(&s("termsOfUseUrl")),
                "name": s("name"),
            });
            let _ = qt.queue(move |mut this| {
                let mut map: serde_json::Map<String, serde_json::Value> =
                    serde_json::from_str(&this.rust().app_links_json.to_string())
                        .unwrap_or_default();
                map.insert(app, entry);
                this.as_mut().set_app_links_json(QString::from(
                    serde_json::Value::Object(map).to_string().as_str(),
                ));
            });
        });
    }

    pub fn app_similar_load(mut self: Pin<&mut Self>, app_id: &QString) {
        let app = app_id.to_string();
        self.as_mut().set_app_similar_json(QString::from(
            json!({ "app": app, "apps": [] }).to_string().as_str(),
        ));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result =
                async { api::app_details::similar(&TeamsClient::new().await?, &app).await }.await;
            let _ = qt.queue(move |mut this| {
                let apps = result.unwrap_or_else(|e| {
                    tracing::info!("more like this: {}", short_error(&e));
                    Vec::new()
                });
                this.as_mut().set_app_similar_json(QString::from(
                    json!({ "app": app, "apps": apps }).to_string().as_str(),
                ));
            });
        });
    }

    pub fn agent_store_load(mut self: Pin<&mut Self>, conversation_id: &QString, channel: bool) {
        let conv = conversation_id.to_string();
        self.as_mut().set_agent_store_json(QString::from(
            json!({ "conversation": conv, "loading": true })
                .to_string()
                .as_str(),
        ));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let apps = if channel {
                    api::store_content::channel_apps(&client, &conv).await.unwrap_or_default()
                } else {
                    api::store_content::chat_apps(&client, &conv).await.unwrap_or_default()
                };
                api::store_content::in_context(&client, channel, &apps).await
            }
            .await;
            let _ = qt.queue(move |mut this| {
                let v = match result {
                    Ok(ic) => json!({ "conversation": conv, "installed": ic.installed, "collections": ic.collections }),
                    Err(e) => {
                        tracing::warn!("agent store: {}", short_error(&e));
                        json!({ "conversation": conv, "error": short_error(&e) })
                    }
                };
                this.as_mut().set_agent_store_json(QString::from(v.to_string().as_str()));
            });
        });
    }

    pub fn agent_store_search(
        mut self: Pin<&mut Self>,
        conversation_id: &QString,
        channel: bool,
        query: &QString,
    ) {
        let conv = conversation_id.to_string();
        let q = query.to_string();
        // (The agents picker's searches are its own: the call's Apps pane
        // searching in between doesn't drop its answer.)
        self.as_mut()
            .rust_mut()
            .tab_search_latest
            .insert("agent".to_string(), q.clone());
        self.as_mut().set_agent_search_json(QString::from(
            json!({ "query": q, "loading": true }).to_string().as_str(),
        ));
        if q.trim().is_empty() {
            return;
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let apps = if channel {
                    api::store_content::channel_apps(&client, &conv)
                        .await
                        .unwrap_or_default()
                } else {
                    api::store_content::chat_apps(&client, &conv)
                        .await
                        .unwrap_or_default()
                };
                api::store_content::search_agents(&client, q.trim(), channel, &apps).await
            }
            .await;
            let _ = qt.queue(move |mut this| {
                // Only the agents picker's newest query's answer shows.
                if this.rust().tab_search_latest.get("agent") != Some(&q) {
                    return;
                }
                let v = match result {
                    Ok(r) => json!({ "query": q, "results": r }),
                    Err(e) => json!({ "query": q, "results": [], "error": short_error(&e) }),
                };
                this.as_mut()
                    .set_agent_search_json(QString::from(v.to_string().as_str()));
            });
        });
    }

    pub fn add_app(
        mut self: Pin<&mut Self>,
        app_id: &QString,
        conversation_id: &QString,
        channel: bool,
    ) {
        let app = app_id.to_string();
        let conv = conversation_id.to_string();
        if !teams_cli::policy::current().app_allowed(&app, false) {
            core_toast(&tr("This app is blocked by your organization."), "error");
            return;
        }
        // A channel's app goes to its team: Teams names the team by its
        // thread id (the teams list has it).
        let team_thread = if channel {
            let teams: serde_json::Value =
                serde_json::from_str(&chat::teams_json().to_string()).unwrap_or_default();
            teams
                .as_array()
                .into_iter()
                .flatten()
                .find(|t| {
                    t["channels"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|c| c["id"].as_str() == Some(conv.as_str()))
                })
                .and_then(|t| t["thread_id"].as_str())
                .unwrap_or_default()
                .to_string()
        } else {
            String::new()
        };
        self.as_mut().set_app_added_json(QString::from(
            json!({ "app": app, "conversation": conv, "busy": true })
                .to_string()
                .as_str(),
        ));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                use api::store_content::AddTarget;
                let target = match (conv.is_empty(), channel) {
                    (true, _) => None,
                    (false, false) => Some(AddTarget::Chat(&conv)),
                    (false, true) if team_thread.is_empty() => anyhow::bail!("The channel's team isn't known"),
                    (false, true) => Some(AddTarget::Channel { channel: &conv, team_thread: &team_thread }),
                };
                api::store_content::add_app(&client, &app, target).await
            }
            .await;
            let _ = qt.queue(move |mut this| {
                let v = match result {
                    Ok(a) => json!({ "app": app, "conversation": conv, "ok": true, "name": a.name, "bot": a.bot, "notificationOnly": a.notification_only }),
                    Err(e) => {
                        tracing::warn!("add app: {}", short_error(&e));
                        json!({ "app": app, "conversation": conv, "error": short_error(&e) })
                    }
                };
                this.as_mut().set_app_added_json(QString::from(v.to_string().as_str()));
            });
        });
    }

    pub fn request_app(mut self: Pin<&mut Self>, app_id: &QString, reason: &QString) {
        self.as_mut()
            .app_request(app_id.to_string(), Some(reason.to_string()));
    }

    pub fn load_app_request(mut self: Pin<&mut Self>, app_id: &QString) {
        self.as_mut().app_request(app_id.to_string(), None);
    }

    /// Send (`reason` given) or read a blocked app's request, then publish
    /// {app, request, sent} or {app, error} in app_request_json.
    fn app_request(mut self: Pin<&mut Self>, app: String, reason: Option<String>) {
        let sending = reason.is_some();
        let seq = {
            let mut r = self.as_mut().rust_mut();
            r.app_request_seq += 1;
            r.app_request_seq
        };
        self.as_mut().set_app_request_json(QString::from(
            json!({ "app": app, "busy": true, "sending": sending })
                .to_string()
                .as_str(),
        ));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let Some(r) = &reason else {
                    return api::store_content::app_request(&client, &app).await;
                };
                api::store_content::request_app(&client, &app, r).await?;
                // Sent: the request is there even when reading it back fails
                // or isn't visible yet, so it shows as pending.
                // (An earlier, closed request read back is the new one not
                // showing yet.)
                let closed = |v: &serde_json::Value| {
                    matches!(
                        v["status"]
                            .as_str()
                            .unwrap_or_default()
                            .to_ascii_lowercase()
                            .as_str(),
                        "denied" | "failed" | "rejected"
                    )
                };
                let read = api::store_content::app_request(&client, &app).await;
                Ok(read.ok().flatten().filter(|v| !closed(v)).or_else(|| {
                    Some(json!({ "id": app, "status": "Pending", "reasonForRequest": r }))
                }))
            }
            .await;
            let _ = qt.queue(move |mut this| {
                if this.rust().app_request_seq != seq {
                    return;
                }
                let v = match result {
                    Ok(r) => json!({ "app": app, "request": r, "sent": sending }),
                    Err(e) => {
                        tracing::warn!("app request: {}", short_error(&e));
                        json!({ "app": app, "error": short_error(&e), "sent": false })
                    }
                };
                this.as_mut()
                    .set_app_request_json(QString::from(v.to_string().as_str()));
            });
        });
    }

    pub fn report_app_review(
        self: Pin<&mut Self>,
        app_id: &QString,
        review_id: &QString,
        reason: &QString,
        comment: &QString,
    ) {
        let (app, review, reason, comment) = (
            app_id.to_string(),
            review_id.to_string(),
            reason.to_string(),
            comment.to_string(),
        );
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::app_details::report_review(&client, &app, &review, &reason, &comment).await
            }
            .await;
            let _ = qt.queue(move |_| match result {
                Ok(()) => {}
                Err(e) => {
                    tracing::warn!("report review failed: {}", short_error(&e));
                    core_toast(&tr("Couldn't report the review"), "error");
                }
            });
        });
    }

    pub fn post_app_review(
        self: Pin<&mut Self>,
        app_id: &QString,
        rating: i32,
        title: &QString,
        content: &QString,
        anonymous: bool,
    ) {
        let (app, title, content) = (app_id.to_string(), title.to_string(), content.to_string());
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::app_details::post_review(
                    &client,
                    &app,
                    rating.clamp(1, 5) as u8,
                    &title,
                    &content,
                    anonymous,
                )
                .await
            }
            .await;
            let _ = qt.queue(move |mut this| match result {
                Ok(()) => {
                    core_toast(&tr("Review posted"), "success");
                    let id = QString::from(app.as_str());
                    this.as_mut().app_details_load(&id);
                }
                Err(e) => {
                    tracing::warn!("post review failed: {}", short_error(&e));
                    core_toast(&tr("Couldn't post your review"), "error");
                }
            });
        });
    }

    pub fn copy_tab_link(&self, team_id: &QString, channel_id: &QString, tab_json: &QString) {
        let Ok(tab) = serde_json::from_str::<serde_json::Value>(&tab_json.to_string()) else {
            return;
        };
        let s = |k: &str| {
            tab.get(k)
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string()
        };
        let t = api::tabs::Tab {
            id: s("id"),
            name: s("name"),
            app_id: s("app_id"),
            kind: api::tabs::Kind::Extension,
            entity_id: s("entity_id"),
            content_url: String::new(),
            content_template: String::new(),
            website_url: String::new(),
            order: 0.0,
            draggable: true,
            opens_in_browser: false,
            menu: Vec::new(),
            context_menu: Vec::new(),
            can_converse: false,
            conversation: String::new(),
            icon: String::new(),
            config_url: String::new(),
            creator: String::new(),
            lie: false,
            meeting_side_panel: false,
        };
        let tenant = teams_cli::config::Config::load()
            .ok()
            .and_then(|c| c.tenant_id())
            .unwrap_or_default();
        // A chat's tab (no team) links as a chat's.
        let (link, html) = api::tabs::copy_link_in(
            &t,
            &channel_id.to_string(),
            team_id.to_string().is_empty(),
            &tenant,
        );
        let (Ok(link), Ok(html)) = (std::ffi::CString::new(link), std::ffi::CString::new(html))
        else {
            return;
        };
        // SAFETY: two NUL-terminated strings, copied by Qt before returning.
        unsafe { ost_set_clipboard(link.as_ptr(), html.as_ptr()) };
    }

    pub fn channel_tab_change(
        self: Pin<&mut Self>,
        op: &QString,
        team_id: &QString,
        channel_id: &QString,
        tab_id: &QString,
        arg: &QString,
    ) {
        let (op, team, channel, tab, arg) = (
            op.to_string(),
            team_id.to_string(),
            channel_id.to_string(),
            tab_id.to_string(),
            arg.to_string(),
        );
        let qt = self.qt_thread();
        let tabs_name = self.rust().channel_tabs_name.clone();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                // A chat's tabs (no team) are its thread properties, or
                // the middle tier's (TASK-1092).
                if team.is_empty() {
                    return match op.as_str() {
                        "rename" => api::tab_add::rename_property(&client, &channel, &tab, &arg)
                            .await
                            .map(|_| String::new()),
                        "remove" => api::tab_add::remove_chat_tab(&client, &channel, &tab)
                            .await
                            .map(|_| String::new()),
                        _ => Err(anyhow::anyhow!("Unknown tab change")),
                    };
                }
                // Teams' stand-in Page isn't stored anywhere yet: moving it
                // changes nothing.
                if matches!(op.as_str(), "left" | "right" | "to")
                    && api::tabs::is_lie_page(&channel, &tab)
                {
                    return Ok(String::new());
                }
                match op.as_str() {
                    "rename" => api::tabs::rename(&client, &channel, &tab, &arg)
                        .await
                        .map(|_| String::new()),
                    "remove" => api::tabs::remove(&client, &channel, &tab)
                        .await
                        .map(|_| String::new()),
                    "left" | "right" => api::tabs::move_tab(&client, &channel, &tab, op == "right")
                        .await
                        .map(|_| String::new()),
                    // A drag and drop: arg is the place among the movable tabs.
                    "to" => {
                        let to: usize = arg.parse().context("No such place")?;
                        api::tabs::move_tab_to(&client, &channel, &tab, to)
                            .await
                            .map(|_| String::new())
                    }
                    "converse" => {
                        let tabs =
                            api::tabs::channel_tabs(&client, &team, &channel, &tabs_name).await?;
                        let t = tabs
                            .iter()
                            .find(|t| t.id == tab)
                            .context("The tab is gone")?;
                        api::tabs::start_conversation(&client, &channel, t).await
                    }
                    _ => Err(anyhow::anyhow!("Unknown tab change")),
                }
            }
            .await;
            let _ = qt.queue(move |mut this| {
                if let Err(e) = &result {
                    tracing::warn!("tab {op} failed: {e:#}");
                }
                let root = result.as_ref().map(|r| r.clone()).unwrap_or_default();
                let outcome =
                    json!({ "op": op, "tab": tab, "ok": result.is_ok(), "root": root }).to_string();
                this.as_mut()
                    .set_channel_tab_result(QString::from(outcome.as_str()));
                this.as_mut().reload_tabs(&team, &channel);
            });
        });
    }

    /// Load a conversation's tabs again (a channel's when `team` is set).
    pub(super) fn reload_tabs(mut self: Pin<&mut Self>, team: &str, conversation: &str) {
        // (A channel meeting's page reads its post's tabs itself: the
        // calendar's "meetingTabs".)
        if api::tab_add::meeting_post(conversation).is_some() {
            return;
        }
        if team.is_empty() {
            // The call window's meeting: its own answer. The main window's
            // only when it shows that conversation (or it isn't the
            // meeting's): a tab added from the call doesn't replace the
            // main window's tabs of another conversation.
            let meeting = self.rust().meeting_conversation == conversation;
            if meeting {
                self.as_mut()
                    .meeting_tabs_load(&QString::from(conversation));
            }
            let shown: serde_json::Value =
                serde_json::from_str(&self.rust().channel_tabs_json.to_string())
                    .unwrap_or_default();
            if !meeting || shown.get("channel").and_then(|c| c.as_str()) == Some(conversation) {
                self.as_mut().chat_tabs_load(&QString::from(conversation));
            }
        } else {
            let name = QString::from(self.rust().channel_tabs_name.as_str());
            self.as_mut().channel_tabs_load(
                &QString::from(team),
                &QString::from(conversation),
                &name,
            );
        }
    }

    pub fn chat_tabs_load(self: Pin<&mut Self>, chat_id: &QString) {
        self.tabs_load_into(chat_id, false);
    }

    pub fn meeting_tabs_load(mut self: Pin<&mut Self>, chat_id: &QString) {
        self.as_mut().rust_mut().meeting_conversation = chat_id.to_string();
        self.tabs_load_into(chat_id, true);
    }

    pub fn meeting_tabs_forget(mut self: Pin<&mut Self>) {
        self.as_mut()
            .rust_mut()
            .tab_answers
            .forget(TabSlot::Meeting);
    }

    /// Every tabs answer is written here: into its slot's property, only if
    /// its load is still that slot's latest (TabAnswers::take).
    fn put_tabs(mut self: Pin<&mut Self>, slot: TabSlot, ticket: u64, answer: TabAnswer) {
        let Some(text) = self
            .as_mut()
            .rust_mut()
            .tab_answers
            .take(slot, ticket, answer)
        else {
            return;
        };
        match slot {
            TabSlot::Meeting => self
                .as_mut()
                .set_meeting_tabs_json(QString::from(text.as_str())),
            TabSlot::Conversation => self
                .as_mut()
                .set_channel_tabs_json(QString::from(text.as_str())),
        }
    }

    fn tabs_load_into(mut self: Pin<&mut Self>, chat_id: &QString, meeting: bool) {
        let chat = chat_id.to_string();
        // (The call window's answer changes with each load, the same tabs
        // again too: it shows them only once their answer comes.)
        if meeting && !chat.ends_with("@thread.tacv2") {
            self.as_mut().set_meeting_tabs_json(QString::from(
                json!({ "channel": chat, "kind": "chat", "loading": true })
                    .to_string()
                    .as_str(),
            ));
        }
        // A channel's tabs come from channel_tabs_load (with their moves and
        // conversations); a chat load racing it while the conversation
        // isn't yet known to be a channel must not replace them.
        if chat.ends_with("@thread.tacv2") {
            return;
        }
        let slot = if meeting {
            TabSlot::Meeting
        } else {
            TabSlot::Conversation
        };
        let ticket = self.as_mut().rust_mut().tab_answers.ask(slot);
        let account = tab_account();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            // The thread's own tabs as soon as they're read, where the
            // middle tier's come later (TASK-1092).
            let early = {
                let (qt, account, chat) = (qt.clone(), account.clone(), chat.clone());
                move |tabs: Vec<api::tabs::Tab>| {
                    let text = json!({ "channel": chat, "kind": "chat", "tabs": allowed_tabs(tabs) }).to_string();
                    let answer = TabAnswer {
                        account,
                        conversation: chat,
                        early: true,
                        failed: false,
                        text,
                    };
                    let _ = qt.queue(move |this| this.put_tabs(slot, ticket, answer));
                }
            };
            let result = async { api::tab_add::chat_tabs_then(&TeamsClient::new().await?, &chat, early).await }.await;
            let _ = qt.queue(move |this| {
                let failed = result.is_err();
                let text = match result {
                    Ok(tabs) => json!({ "channel": chat, "kind": "chat", "tabs": allowed_tabs(tabs) }).to_string(),
                    Err(e) => json!({ "channel": chat, "kind": "chat", "tabs": [], "error": short_error(&e) }).to_string(),
                };
                this.put_tabs(
                    slot,
                    ticket,
                    TabAnswer {
                        account,
                        conversation: chat,
                        early: false,
                        failed,
                        text,
                    },
                );
            });
        });
    }

    pub fn tab_store_load(
        mut self: Pin<&mut Self>,
        conversation_id: &QString,
        team_thread: &QString,
        kind: &QString,
    ) {
        let (conv, team, kind_s) = (
            conversation_id.to_string(),
            team_thread.to_string(),
            kind.to_string(),
        );
        self.as_mut().set_agent_store_json(QString::from(
            json!({ "conversation": conv, "mode": "tab", "kind": kind_s, "loading": true })
                .to_string()
                .as_str(),
        ));
        let qt = self.qt_thread();
        let conv2 = conv.clone();
        // (Its kind is in the answer: the call's Apps pane and the main
        // window's Add a tab ask for different kinds of the same chat.)
        let kind_r = kind_s.clone();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let team = (!team.is_empty()).then_some(team.as_str());
                api::tab_add::tab_store(&client, Self::tab_kind(&kind_s), &conv2, team).await
            }
            .await;
            let _ = qt.queue(move |mut this| {
                let v = match result {
                    Ok(ic) => json!({ "conversation": conv, "mode": "tab", "kind": kind_r, "installed": ic.installed, "collections": ic.collections }),
                    Err(e) => {
                        tracing::warn!("tab store: {}", short_error(&e));
                        json!({ "conversation": conv, "mode": "tab", "kind": kind_r, "error": short_error(&e) })
                    }
                };
                this.as_mut().set_agent_store_json(QString::from(v.to_string().as_str()));
            });
        });
    }

    pub fn tab_store_search(
        mut self: Pin<&mut Self>,
        _conversation_id: &QString,
        kind: &QString,
        query: &QString,
    ) {
        let (kind_s, q) = (kind.to_string(), query.to_string());
        self.as_mut()
            .rust_mut()
            .tab_search_latest
            .insert(kind_s.clone(), q.clone());
        self.as_mut().set_agent_search_json(QString::from(
            json!({ "query": q, "mode": "tab", "kind": kind_s, "loading": true })
                .to_string()
                .as_str(),
        ));
        if q.trim().is_empty() {
            return;
        }
        let qt = self.qt_thread();
        let kind_r = kind_s.clone();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::tab_add::tab_store_search(&client, Self::tab_kind(&kind_s), q.trim()).await
            }
            .await;
            let _ = qt.queue(move |mut this| {
                // (Only this kind's latest search: the other picker's searches
                // don't cancel it.)
                if this.rust().tab_search_latest.get(&kind_r) != Some(&q) {
                    return;
                }
                let v = match result {
                    Ok(r) => json!({ "query": q, "mode": "tab", "kind": kind_r, "results": r }),
                    Err(e) => json!({ "query": q, "mode": "tab", "kind": kind_r, "results": [], "error": short_error(&e) }),
                };
                this.as_mut().set_agent_search_json(QString::from(v.to_string().as_str()));
            });
        });
    }

    pub fn add_app_tab(
        self: Pin<&mut Self>,
        team_id: &QString,
        conversation_id: &QString,
        app_id: &QString,
        app_name: &QString,
        settings: &QString,
        post: bool,
    ) {
        let (team, conv, app, app_name) = (
            team_id.to_string(),
            conversation_id.to_string(),
            app_id.to_string(),
            app_name.to_string(),
        );
        let settings: serde_json::Value =
            serde_json::from_str(&settings.to_string()).unwrap_or_default();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                anyhow::ensure!(
                    teams_cli::policy::current().app_allowed(&app, false),
                    tr("This app is blocked by your organization.")
                );
                let client = TeamsClient::new().await?;
                api::tab_add::add_app_tab(
                    &client,
                    &conv,
                    !team.is_empty(),
                    &app,
                    &app_name,
                    &settings,
                    post,
                )
                .await
            }
            .await;
            let _ = qt.queue(move |mut this| this.as_mut().tab_added(&team, &conv, result));
        });
    }

    pub fn add_list_tab(
        self: Pin<&mut Self>,
        team_id: &QString,
        channel_id: &QString,
        existing: bool,
    ) {
        let (team, conv) = (team_id.to_string(), channel_id.to_string());
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                api::tab_add::add_list_tab(&TeamsClient::new().await?, &conv, existing).await
            }
            .await;
            let _ = qt.queue(move |mut this| this.as_mut().tab_added(&team, &conv, result));
        });
    }

    pub fn add_new_page_tab(self: Pin<&mut Self>, team_id: &QString, channel_id: &QString) {
        let (team, conv) = (team_id.to_string(), channel_id.to_string());
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result =
                async { api::tab_add::add_new_page_tab(&TeamsClient::new().await?, &conv).await }
                    .await;
            let _ = qt.queue(move |mut this| this.as_mut().tab_added(&team, &conv, result));
        });
    }

    pub fn loop_host_page(&self) -> QString {
        QString::from(
            "<!doctype html><html lang=\"en-us\"><head><meta charset=\"utf-8\"><title>Loop</title>\
             <style>html,body{margin:0;padding:0;width:100%;height:100%;overflow:hidden;background:transparent} iframe{display:block}</style>\
             </head><body></body></html>",
        )
    }

    pub fn loop_host_script(&self) -> QString {
        // Teams' light theme as its StylingProvider hands it to Loop
        // (docs/spec/loop-host.md), then the loader and OST's host.
        QString::from(concat!(
            "window.__ostLoopTeamsTheme = ",
            include_str!("loop_theme_light.json"),
            ";\nwindow.__ostLoopTeamsThemes = { dark: ",
            include_str!("loop_theme_dark.json"),
            ", contrast: ",
            include_str!("loop_theme_contrast.json"),
            " };\n",
            include_str!("../vendor/fluid-loader/fluid-loader.js"),
            "\n",
            include_str!("loop_host.js")
        ))
    }

    pub fn loop_bridge_script(&self) -> QString {
        QString::from(include_str!("loop_bridge.js"))
    }

    pub fn loop_host_request(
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
            let answer = match kind.as_str() {
                // The host's settings for this page; a new page also gets
                // where it is made.
                "config" => {
                    let r = async {
                        let client = TeamsClient::new().await?;
                        let page_kind = api::loop_page::Kind::parse(&s("kind"));
                        let mut cfg = api::loop_page::host_config(&client, page_kind);
                        if s("mode") == "create"
                            && matches!(page_kind, api::loop_page::Kind::MeetingNotes | api::loop_page::Kind::CalendarNotes)
                        {
                            // A meeting's notes: Loop's meeting blueprint in
                            // your OneDrive's Meetings folder, no share link
                            // yet (Teams makes the organization link after).
                            let t = api::meeting_notes::meetings_target(&client).await?;
                            cfg["create"] = json!({ "siteUrl": t.site_url, "driveId": t.drive_id, "filePath": t.file_path,
                                                    "fileName": api::meeting_notes::file_name(&s("title")), "blueprintId": "meeting",
                                                    "noShareLink": true });
                        } else if s("mode") == "create" && page_kind == api::loop_page::Kind::Compose {
                            // A compose Loop component (Teams' "Loop
                            // components"): Loop's paragraph in the chat's
                            // files folder (a channel's folder in a
                            // channel), no share link yet; Teams makes the
                            // organization link once it exists.
                            let channel = s("channel");
                            if let Some(subject) = channel.strip_prefix("event:") {
                                // Outlook's event form (Insert Loop
                                // component, captured 2026-11-24): your
                                // OneDrive's Attachments folder, the file
                                // named after the event.
                                let t = api::loop_page::compose_target(&client, "").await?;
                                let name: String = subject.chars().filter(|c| !"\\/:*?\"<>|#%".contains(*c)).collect::<String>().trim().to_string();
                                let name = if name.is_empty() { "Loop component".to_string() } else { name };
                                cfg["create"] = json!({ "siteUrl": t.site_url, "driveId": t.drive_id, "filePath": "Attachments",
                                                        "fileName": format!("{name}.loop"), "blueprintId": "paragraph", "noShareLink": true });
                            } else {
                                let t = api::loop_page::compose_target(&client, &channel).await?;
                                cfg["create"] = json!({ "siteUrl": t.site_url, "driveId": t.drive_id, "filePath": t.file_path,
                                                        "fileName": "Loop paragraph.loop", "blueprintId": "paragraph", "noShareLink": true });
                                // Make this collaborative: a code block's code
                                // goes into the new component (TASK-0617).
                                if let Some(code) = p.get("code").filter(|c| c.is_object()) {
                                    cfg["create"]["code"] = json!({
                                        "text": code.get("text").and_then(|t| t.as_str()).unwrap_or_default(),
                                        "lang": code.get("lang").and_then(|t| t.as_str()).unwrap_or("plaintext"),
                                    });
                                    cfg["create"]["fileName"] = json!("Loop code block.loop");
                                    // Teams' blueprint for the action
                                    // (collaborativeCode: no title, no
                                    // prompt; Teams web 26110100726).
                                    cfg["create"]["blueprintId"] = json!("collaborativeCode");
                                }
                            }
                        } else if s("mode") == "create" {
                            let t = api::loop_page::channel_page_target(&client, &s("channel")).await?;
                            cfg["create"] = json!({ "siteUrl": t.site_url, "driveId": t.drive_id, "filePath": t.file_path,
                                                    "fileName": "Loop paragraph.loop", "blueprintId": "paragraph" });
                        }
                        anyhow::Ok(cfg)
                    }
                    .await;
                    match r {
                        Ok(v) => v.to_string(),
                        Err(e) => {
                            tracing::warn!("Loop host settings failed: {}", short_error(&e));
                            json!({ "error": short_error(&e) }).to_string()
                        }
                    }
                }
                // Loop's PeopleService (Teams registers it for pages: the
                // compose @mention resolver, people only, as {userPrincipalName,
                // name, id, jobTitle}).
                "people" => {
                    let r = async {
                        let client = TeamsClient::new().await?;
                        api::directory::search_directory(&client, &s("query"), false).await
                    }
                    .await;
                    let max = p.get("max").and_then(|v| v.as_u64()).unwrap_or(10) as usize;
                    let list: Vec<serde_json::Value> = r
                        .unwrap_or_default()
                        .into_iter()
                        .take(max)
                        .map(|x| json!({ "userPrincipalName": x.mail, "name": x.name, "id": x.id, "jobTitle": x.mail }))
                        .collect();
                    json!({ "people": list }).to_string()
                }
                "token" => {
                    let scopes: Vec<String> = p
                        .get("scopes")
                        .and_then(|v| v.as_array())
                        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                        .unwrap_or_default();
                    let force = p.get("forceRefresh").and_then(|v| v.as_bool()).unwrap_or(false);
                    match api::loop_page::token(&scopes, force).await {
                        Ok((t, cached)) => json!({ "token": t, "fromCache": cached }).to_string(),
                        Err(e) => {
                            // The scopes asked (names only), never a token.
                            tracing::warn!("Loop host token for {:?} failed: {}", scopes, short_error(&e));
                            json!({ "error": short_error(&e) }).to_string()
                        }
                    }
                }
                // A compose Loop component once made: its organization
                // edit link and the link's description.
                "composeLink" => {
                    let r = async { api::loop_page::compose_link(&TeamsClient::new().await?, &s("driveId"), &s("itemId"), &s("url")).await }.await;
                    match r {
                        Ok((url, desc, share)) => json!({ "componentUrl": url, "description": desc, "shareId": share }).to_string(),
                        Err(e) => {
                            tracing::warn!("Loop component link failed: {}", short_error(&e));
                            json!({ "error": short_error(&e) }).to_string()
                        }
                    }
                }
                // The header's Link settings: its file for the dialog, then
                // the chosen link.
                "composeFileRef" => {
                    let r = async { api::loop_page::compose_file_ref(&TeamsClient::new().await?, &s("driveId"), &s("itemId")).await }.await;
                    match r {
                        Ok((r, name)) => json!({ "site": r.site, "list": r.list, "item": r.item, "name": name }).to_string(),
                        Err(e) => json!({ "error": short_error(&e) }).to_string(),
                    }
                }
                "composeRelink" => {
                    let r = async {
                        let client = TeamsClient::new().await?;
                        let scope = p["scope"].as_i64().unwrap_or(1);
                        let people: Vec<serde_json::Value> = if scope == 4 {
                            api::cloud_attach::chat_people(&client, &s("chatId")).await.iter().map(|(e, n, o)| api::sharing::picker_entry(e, n, o)).collect()
                        } else {
                            Vec::new()
                        };
                        let body = api::sharing::compose_link_body(scope, p["edit"].as_bool().unwrap_or(true), &s("expiration"), &s("password"), &people);
                        api::loop_page::compose_relink(&client, &s("driveId"), &s("itemId"), &s("url"), &s("shareId"), (scope != 3).then_some(&body)).await
                    }
                    .await;
                    match r {
                        Ok((url, share)) => json!({ "componentUrl": url, "shareId": share }).to_string(),
                        Err(e) => {
                            tracing::warn!("changing the Loop component's link failed: {}", short_error(&e));
                            json!({ "error": short_error(&e) }).to_string()
                        }
                    }
                }
                "composeDiscard" => {
                    let r = async { api::loop_page::compose_discard(&TeamsClient::new().await?, &s("driveId"), &s("itemId")).await }.await;
                    if let Err(e) = &r {
                        tracing::warn!("discarding the Loop component failed: {}", short_error(e));
                    }
                    json!({ "ok": r.is_ok() }).to_string()
                }
                // A message's own Loop component in its edit box: its name
                // and its link ({description, scope, edit}).
                "editLoopInfo" => {
                    let r = async {
                        let client = TeamsClient::new().await?;
                        let name = api::loop_page::page_name(&client, &s("url")).await.unwrap_or_default();
                        let link = api::loop_page::link_description(&client, &s("url")).await.unwrap_or_default();
                        anyhow::Ok(json!({ "name": name, "link": link }))
                    }
                    .await;
                    r.unwrap_or_else(|e| json!({ "error": short_error(&e) })).to_string()
                }
                // A message's own Loop component discarded in its edit box:
                // Teams deletes its file at once (`DELETE graph/v1.0/drives/
                // {d}/items/{i}`, captured 2026-11-24).
                "composeDiscardUrl" => {
                    let r = async {
                        let client = TeamsClient::new().await?;
                        let page = api::tab_add::resolve_page_link(&client, &s("url")).await?;
                        api::loop_page::compose_discard(&client, &page.drive_id, &page.item_id).await
                    }
                    .await;
                    if let Err(e) = &r {
                        tracing::warn!("discarding the message's Loop component failed: {}", short_error(e));
                    }
                    json!({ "ok": r.is_ok() }).to_string()
                }
                "composeRename" => {
                    let r = async { api::loop_page::compose_rename(&TeamsClient::new().await?, &s("driveId"), &s("itemId"), &s("title"), &s("chatTitle"), &s("kindName")).await }.await;
                    if let Err(e) = &r {
                        tracing::warn!("naming the Loop component failed: {}", short_error(e));
                    }
                    json!({ "ok": r.is_ok() }).to_string()
                }
                "pageName" => {
                    let r = async { api::loop_page::page_name(&TeamsClient::new().await?, &s("url")).await }.await;
                    json!({ "name": r.unwrap_or_default() }).to_string()
                }
                "saveComponentUrl" => {
                    // Teams' stand-in Page becomes a tab of its own; a New
                    // page's tab gets its link.
                    let lie = p.get("lie").and_then(|v| v.as_bool()).unwrap_or(false);
                    let r = async {
                        let client = TeamsClient::new().await?;
                        if lie {
                            api::tab_add::provision_lie_page(&client, &s("channel"), &s("tab"), &s("url")).await
                        } else {
                            api::tab_add::set_page_component_url(&client, &s("channel"), &s("tab"), &s("url")).await
                        }
                    }
                    .await;
                    if let Err(e) = &r {
                        tracing::warn!("saving the page's link to {} failed: {}", s("tab"), short_error(e));
                    }
                    json!({ "ok": r.is_ok(), "error": r.err().map(|e| short_error(&e)).unwrap_or_default() }).to_string()
                }
                _ => json!({ "error": "unknown" }).to_string(),
            };
            let _ = qt.queue(move |mut this| this.as_mut().loop_host_reply(QString::from(id.as_str()), QString::from(answer.as_str())));
        });
    }

    pub fn compose_app_request(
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
            let r = async {
                let client = TeamsClient::new().await?;
                match kind.as_str() {
                    "list" => Ok(json!({ "apps": api::compose_apps::installed(&client, &s("conversation")).await? })),
                    // Apps' message actions (More actions ▸, TASK-0645).
                    "messageApps" => Ok(json!({ "apps": api::compose_apps::message_actions(&client, &s("conversation")).await? })),
                    // Teams' "Add a new app" (Store apps with compose commands).
                    "suggested" => Ok(json!({ "apps": api::compose_apps::suggested(&client, &s("conversation")).await? })),
                    // The search box's / list: yours, then the featured ones.
                    "slash" => Ok(json!({ "apps": api::compose_apps::slash_apps(&client).await? })),
                    // An app picked: its use goes where Teams keeps it.
                    "usage" => api::compose_apps::record_usage(&client, &s("appId")).await.map(|_| json!({ "ok": true })),
                    // Add: the app installed for you (Teams' personal install).
                    "add" => api::store_content::add_app(&client, &s("appId"), None).await.map(|_| json!({ "ok": true })),
                    "invoke" => api::compose_apps::invoke(&client, &s("bot"), &s("appId"), &s("kind"), &s("command"), p.get("args").unwrap_or(&json!({})), &s("conversation")).await,
                    _ => anyhow::bail!("unknown"),
                }
            }
            .await;
            let answer = match r {
                Ok(v) => v.to_string(),
                Err(e) => {
                    tracing::warn!("compose app {kind} failed: {}", short_error(&e));
                    json!({ "error": short_error(&e) }).to_string()
                }
            };
            let _ = qt.queue(move |mut this| this.as_mut().compose_app_reply(QString::from(id.as_str()), QString::from(answer.as_str())));
        });
    }

    pub fn resolve_page_link(self: Pin<&mut Self>, link: &QString) {
        let link = link.to_string();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result =
                async { api::tab_add::resolve_page_link(&TeamsClient::new().await?, &link).await }
                    .await;
            let _ = qt.queue(move |mut this| {
                let v = match result {
                    Ok(p) => json!({ "link": link, "page": p }),
                    Err(e) => json!({ "link": link, "error": short_error(&e) }),
                };
                this.as_mut()
                    .set_page_link_json(QString::from(v.to_string().as_str()));
            });
        });
    }

    pub fn add_existing_page(
        self: Pin<&mut Self>,
        team_id: &QString,
        channel_id: &QString,
        link: &QString,
    ) {
        let (team, conv, link) = (
            team_id.to_string(),
            channel_id.to_string(),
            link.to_string(),
        );
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                api::tab_add::add_existing_page(&TeamsClient::new().await?, &conv, &link).await
            }
            .await;
            let _ = qt.queue(move |mut this| this.as_mut().tab_added(&team, &conv, result));
        });
    }

    /// A tab was added (another app's, a list or a page): the outcome to
    /// channelTabResult as op "add", and the tabs reload.
    pub(super) fn tab_added(
        mut self: Pin<&mut Self>,
        team: &str,
        conv: &str,
        result: anyhow::Result<String>,
    ) {
        if let Err(e) = &result {
            tracing::warn!("add tab failed: {e:#}");
        }
        let outcome = json!({
            "op": "add",
            "conversation": conv,
            "tab": result.as_ref().map(|t| t.clone()).unwrap_or_default(),
            "ok": result.is_ok(),
            "error": result.as_ref().err().map(short_error).unwrap_or_default(),
        })
        .to_string();
        self.as_mut()
            .set_channel_tab_result(QString::from(outcome.as_str()));
        self.as_mut().reload_tabs(team, conv);
    }

    pub fn add_website_tab(
        self: Pin<&mut Self>,
        team_id: &QString,
        conversation_id: &QString,
        name: &QString,
        url: &QString,
        post: bool,
    ) {
        let (team, conv, name, url) = (
            team_id.to_string(),
            conversation_id.to_string(),
            name.to_string(),
            url.to_string(),
        );
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::tab_add::add_website(&client, &conv, !team.is_empty(), &name, &url, post).await
            }
            .await;
            let _ = qt.queue(move |mut this| {
                if let Err(e) = &result {
                    tracing::warn!("add tab failed: {e:#}");
                }
                let outcome = json!({
                    "op": "add",
                    "conversation": conv,
                    "tab": result.as_ref().map(|t| t.clone()).unwrap_or_default(),
                    "name": name.trim(),
                    "ok": result.is_ok(),
                })
                .to_string();
                this.as_mut()
                    .set_channel_tab_result(QString::from(outcome.as_str()));
                this.as_mut().reload_tabs(&team, &conv);
            });
        });
    }

    pub(super) fn tab_kind(kind: &str) -> api::store_content::IcKind {
        match kind {
            "channel" => api::store_content::IcKind::TabChannel,
            "meeting" => api::store_content::IcKind::TabMeeting,
            "channelMeeting" => api::store_content::IcKind::TabChannelMeeting,
            "meetingPanel" => api::store_content::IcKind::TabMeetingPanel,
            "channelMeetingPanel" => api::store_content::IcKind::TabChannelMeetingPanel,
            _ => api::store_content::IcKind::TabChat,
        }
    }
}
