// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The Files domain (docs/desktop-backend.md): OneDrive (its views,
//! filters and actions), a channel's Files tab, downloads and where they
//! go (Save as), and opening files. QML: `filesBackend` (Main.qml).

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
        #[qproperty(QString, channel_files_json)]
        #[qproperty(bool, channel_files_busy)]
        /// The OneDrive view last loaded: {view, drive_id, item_id, items, libraries, error}.
        #[qproperty(QString, drive_json)]
        #[qproperty(bool, drive_busy)]
        /// OneDrive Filter by: a pane's values {field, values: [{value,
        /// label}], error} and its people box's suggestions {query, people:
        /// [{name, email}]}.
        #[qproperty(QString, drive_filter_values_json)]
        #[qproperty(QString, drive_filter_people_json)]
        /// Settings and more ▸ Downloads: [{path, name, at, exists}].
        #[qproperty(QString, downloads_json)]
        type FilesBackend = super::FilesRust;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        /// A channel's Shared tab: list folder `item_id` of `drive_id`, or,
        /// with both empty, the channel's own folder (found from the team
        /// and channel), into channel_files_json.
        #[qinvokable]
        fn channel_files_load(
            self: Pin<&mut FilesBackend>,
            team_id: &QString,
            channel_id: &QString,
            drive_id: &QString,
            item_id: &QString,
        );
        /// A channel's Shared tab: "upload" (paths, one per line), "folder"
        /// (a name), "delete" (an item id) or "shortcut" (add the folder to
        /// OneDrive, `arg` its name) in folder `item_id` of `drive_id`;
        /// then the folder reloads.
        #[qinvokable]
        fn channel_files_change(
            self: Pin<&mut FilesBackend>,
            op: &QString,
            drive_id: &QString,
            item_id: &QString,
            arg: &QString,
        );
        /// OneDrive: load a view into drive_json. `view` is "recent",
        /// "shared", "libraries" or "folder" (with `drive_id` and
        /// `item_id`; both empty for your OneDrive's root).
        #[qinvokable]
        fn drive_load(
            self: Pin<&mut FilesBackend>,
            view: &QString,
            drive_id: &QString,
            item_id: &QString,
        );
        /// OneDrive: list a folder ahead (the pointer rests on it), into
        /// the kept listings drive_load shows at once (TASK-0470).
        #[qinvokable]
        fn drive_prefetch(self: Pin<&mut FilesBackend>, drive_id: &QString, item_id: &QString);
        /// OneDrive Filter by: the folder's column filters ([{field,
        /// values, labels}], OneDrive's order of ticking); reloads it.
        #[qinvokable]
        fn drive_set_filters(self: Pin<&mut FilesBackend>, filters_json: &QString);
        /// OneDrive Filter by: the values a column's pane offers ("Modified"
        /// or "Editor") into drive_filter_values_json.
        #[qinvokable]
        fn drive_filter_values(self: Pin<&mut FilesBackend>, field: &QString);
        /// OneDrive Filter by: people for the Modified By pane's box into
        /// drive_filter_people_json.
        #[qinvokable]
        fn drive_filter_people(self: Pin<&mut FilesBackend>, query: &QString);
        /// OneDrive: download a file (a DriveItem as JSON) to Downloads.
        #[qinvokable]
        fn drive_download(self: Pin<&mut FilesBackend>, item_json: &QString);
        /// The place picked for a waiting download (save_as_requested's
        /// id); "" cancels it.
        #[qinvokable]
        fn save_as_answer(self: Pin<&mut FilesBackend>, id: i32, path: &QString);
        /// OneDrive: upload local files (newline-separated paths) to a folder.
        #[qinvokable]
        fn drive_upload(
            self: Pin<&mut FilesBackend>,
            drive_id: &QString,
            folder_id: &QString,
            paths: &QString,
        );
        /// Create or upload ▸ Files upload / Folder upload, or files
        /// dropped on a Files list (TASK-0638): upload local files and
        /// folders (newline-separated paths) to a folder; `tag` names the
        /// view asking (one starting "onedrive" also reloads OneDrive). Progress
        /// comes back in drive_upload_progress.
        #[qinvokable]
        fn upload_to(
            self: Pin<&mut FilesBackend>,
            tag: &QString,
            drive_id: &QString,
            folder_id: &QString,
            paths: &QString,
        );
        /// An upload's progress: {tag, folder_id, state: "progress" | "done"
        /// | "error", count, name, sent, total, error}.
        #[qsignal]
        fn drive_upload_progress(self: Pin<&mut FilesBackend>, progress: QString);
        /// OneDrive: add an item to favorites, or take it off.
        #[qinvokable]
        fn drive_favorite(
            self: Pin<&mut FilesBackend>,
            drive_id: &QString,
            item_id: &QString,
            on: bool,
        );
        /// OneDrive: restore recycle-bin items (comma-separated ids).
        #[qinvokable]
        fn drive_restore(self: Pin<&mut FilesBackend>, ids: &QString);
        /// OneDrive: delete recycle-bin items for good (comma-separated ids).
        #[qinvokable]
        fn drive_purge(self: Pin<&mut FilesBackend>, ids: &QString);
        /// OneDrive: make a folder.
        #[qinvokable]
        fn drive_new_folder(
            self: Pin<&mut FilesBackend>,
            drive_id: &QString,
            parent_id: &QString,
            name: &QString,
        );
        /// OneDrive: move an item to the recycle bin.
        #[qinvokable]
        fn drive_delete(self: Pin<&mut FilesBackend>, drive_id: &QString, item_id: &QString);
        /// A Files item's More actions (docs/spec/file-actions.md) on a
        /// DriveItem (JSON): "rename" {name}; "move" / "copy" {dest} (a
        /// folder's web address); "duplicate"; "open_app" (a local copy,
        /// its path); "folders" {drive_id, item_id} (the Move to / Copy
        /// to picker's folder: {here, items}); "libraries" (the picker's
        /// Quick access). Ops may carry a "<tag>:" prefix. The answer comes back in
        /// drive_action_done.
        #[qinvokable]
        fn drive_action(
            self: Pin<&mut FilesBackend>,
            op: &QString,
            item_json: &QString,
            args_json: &QString,
        );
        /// Downloads: "load", "open" (path), "folder" (path: its folder;
        /// empty: the Downloads folder), "delete" (path: the file) or
        /// "clear" (the history).
        #[qinvokable]
        fn downloads_action(self: Pin<&mut FilesBackend>, action: &QString, path: &QString);
        /// Where downloads are saved now (Settings ▸ Files and links).
        #[qinvokable]
        fn download_location(self: Pin<&mut FilesBackend>) -> QString;
        /// Open a file as Teams' "Always open Word, PowerPoint, and Excel
        /// files in" says (setting "fileOpenIn"): Word, PowerPoint and
        /// Excel files in OST (Office for the web, "teams", the default;
        /// open_in_teams_requested), in the desktop app (a downloaded copy,
        /// "desktop") or in the browser ("web"); other files in the
        /// browser. `item_json` is its DriveItem when known (else the
        /// file is found by its address).
        #[qinvokable]
        fn open_file(
            self: Pin<&mut FilesBackend>,
            url: &QString,
            name: &QString,
            item_json: &QString,
        );
        /// Save an attachment into the Downloads folder.
        #[qinvokable]
        fn download_file(self: Pin<&mut FilesBackend>, file_json: &QString);
        /// A drive_action finished: its op, its result (JSON) and an error.
        #[qsignal]
        fn drive_action_done(
            self: Pin<&mut FilesBackend>,
            op: QString,
            result: QString,
            error: QString,
        );
        /// Settings ▸ Files and links ▸ "Always ask where to save downloaded
        /// file": a download waits for a place; QML shows a save dialog
        /// (`name` suggested, in `folder`) and answers with save_as_answer.
        #[qsignal]
        fn save_as_requested(self: Pin<&mut FilesBackend>, id: i32, name: QString, folder: QString);
        /// OneDrive's share dialog (docs/spec/onedrive-share.md) for a file
        /// ({site, list, item}): "info"; "people" {query}; "send" {people,
        /// edit, message}; "link" {scope, edit, expiration, password} (its
        /// address); "role" {login, role}; "unlink" {kind, share_id};
        /// "stop" (Stop sharing); for Teams' "Share this file": "recipients"
        /// {query}, "access" {upns}, "post" {targets, note, file: {name,
        /// object_url, share_url, share_id}}. The
        /// answer comes back in share_done.
        #[qinvokable]
        fn share_action(
            self: Pin<&mut FilesBackend>,
            op: &QString,
            item_json: &QString,
            args_json: &QString,
        );
        /// A share_action finished: its op, its result (JSON) and an error.
        #[qsignal]
        fn share_done(self: Pin<&mut FilesBackend>, op: QString, result: QString, error: QString);
    }

    impl cxx_qt::Threading for FilesBackend {}
    impl cxx_qt::Constructor<()> for FilesBackend {}
}

use super::*;

domain::domain_slot!(FILES, qobject::FilesBackend);

#[derive(Default)]
pub struct FilesRust {
    pending_saves: std::collections::HashMap<i32, PendingSave>,
    next_save: i32,
    drive_json: QString,
    drive_busy: bool,
    channel_files_json: QString,
    channel_files_busy: bool,
    /// The OneDrive view last asked for, to reload after a change.
    drive_view: (String, String, String),
    /// Its column filters (Filter by), kept while the folder is shown.
    drive_filters: Vec<api::list_rows::ColumnFilter>,
    /// The channel files folder last asked for (its kept-listing key).
    channel_files_place: String,
    drive_filter_values_json: QString,
    drive_filter_people_json: QString,
    downloads_json: QString,
}

impl Drop for FilesRust {
    fn drop(&mut self) {
        FILES.unregister();
    }
}

impl cxx_qt::Constructor<()> for qobject::FilesBackend {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = ();

    fn route_arguments(_: ()) -> ((), (), ()) {
        ((), (), ())
    }

    fn new(_: ()) -> FilesRust {
        FilesRust::default()
    }

    fn initialize(self: Pin<&mut Self>, _: ()) {
        FILES.register(self);
    }
}

impl qobject::FilesBackend {
    pub(super) fn run_clip_download(
        self: Pin<&mut Self>,
        url: String,
        dir: std::path::PathBuf,
        target: Option<std::path::PathBuf>,
    ) {
        core_status(QString::from(
            tr("Downloading %1…")
                .replace("%1", CLIP_DOWNLOAD_NAME)
                .as_str(),
        ));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let bytes = api::video_clips::playable(&client, &url, None, None).await?;
                let saved = api::files::save_unique(&dir, CLIP_DOWNLOAD_NAME, &bytes)?;
                anyhow::Ok(place_download(saved, target.as_deref()))
            }
            .await;
            let msg = match result {
                Ok(path) => tr("Saved %1 to %2")
                    .replace(
                        "%1",
                        path.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(CLIP_DOWNLOAD_NAME),
                    )
                    .replace(
                        "%2",
                        &path
                            .parent()
                            .map(|p| p.display().to_string())
                            .unwrap_or_default(),
                    ),
                Err(e) => short_error(&e),
            };
            let _ = qt.queue(move |_| core_status(QString::from(msg.as_str())));
        });
    }

    pub fn channel_files_load(
        mut self: Pin<&mut Self>,
        team_id: &QString,
        channel_id: &QString,
        drive_id: &QString,
        item_id: &QString,
    ) {
        let (team, channel, drive, item) = (
            team_id.to_string(),
            channel_id.to_string(),
            drive_id.to_string(),
            item_id.to_string(),
        );
        // The folder's kept listing, shown at once while it loads again
        // (TASK-0470). Only the newest folder asked for is shown: a late
        // answer for the channel or folder left before is dropped (review
        // H7c; channel_files_place).
        let key = json!([my_mri(), team, channel, drive, item]).to_string();
        self.as_mut().rust_mut().channel_files_place = key.clone();
        // (And only the newest request: going A → B → A while A's first
        // load runs leaves that older answer out too.)
        static GENERATION: AtomicU64 = AtomicU64::new(0);
        let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        let epoch = channel_files_kept().lock().unwrap().epoch();
        let kept = kept_get(channel_files_kept(), "c", &key);
        let fresh = kept
            .as_ref()
            .is_some_and(|(_, age)| *age < api::drive_speed::KEPT_FRESH);
        // (One from an earlier session: its relative times, "Yesterday",
        // are old, so the fresh answer always replaces it.)
        let from_disk = kept.as_ref().is_some_and(|(_, age)| is_from_disk(*age));
        let shown = kept.map(|(text, _)| text);
        match &shown {
            Some(text) => {
                // (The same text again wouldn't tell the tab: it starts
                // over from its folder's root.)
                if self.channel_files_json().to_string() == *text {
                    self.as_mut().set_channel_files_json(QString::default());
                }
                self.as_mut()
                    .set_channel_files_json(QString::from(text.as_str()));
            }
            None => self.as_mut().set_channel_files_busy(true),
        }
        if fresh {
            self.as_mut().set_channel_files_busy(false);
            return;
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let started = std::time::Instant::now();
            let result = async {
                let c = TeamsClient::new().await?;
                let (folder, root) = if drive.is_empty() || item.is_empty() {
                    let f = api::drive_speed::timed(
                        "channel_files:folder",
                        |_: &anyhow::Result<api::drive::DriveItem>| 1,
                        api::drive::channel_folder(&c, &team, &channel),
                    )
                    .await?;
                    (f.clone(), Some(f))
                } else {
                    (api::drive::DriveItem { drive_id: drive.clone(), id: item.clone(), ..Default::default() }, None)
                };
                let items = api::drive::children(&c, &folder.drive_id, &folder.id).await?;
                let mut out = json!({ "channel": channel, "drive_id": folder.drive_id, "item_id": folder.id, "items": items });
                if let Some(r) = root {
                    out["root"] = json!(r);
                }
                anyhow::Ok(out)
            }
            .await;
            let rows = result.as_ref().map_or(0, |v| v["items"].as_array().map_or(0, Vec::len));
            api::drive_speed::timing("channel_files:load", started, rows);
            // The kept listing stays when the answer shows the same files
            // (or fails).
            let unchanged = shown.as_deref().is_some_and(|t| match &result {
                Ok(v) => {
                    !from_disk
                        && serde_json::from_str::<serde_json::Value>(t).is_ok_and(|k| {
                            api::drive_speed::signature(&k) == api::drive_speed::signature(v)
                        })
                }
                Err(e) => {
                    tracing::warn!("channel files: {}", short_error(e));
                    true
                }
            });
            let text = match result {
                Ok(v) => {
                    let text = v.to_string();
                    if GENERATION.load(Ordering::SeqCst) == generation {
                        kept_put(channel_files_kept(), "c", epoch, &key, &text);
                    }
                    text
                }
                Err(e) => json!({ "channel": channel, "error": short_error(&e) }).to_string(),
            };
            let _ = qt.queue(move |mut this| {
                // (Not over a channel or folder opened since.)
                if this.rust().channel_files_place != key
                    || GENERATION.load(Ordering::SeqCst) != generation
                {
                    return;
                }
                this.as_mut().set_channel_files_busy(false);
                if !unchanged {
                    this.as_mut().set_channel_files_json(QString::from(text.as_str()));
                }
            });
        });
    }

    pub fn channel_files_change(
        mut self: Pin<&mut Self>,
        op: &QString,
        drive_id: &QString,
        item_id: &QString,
        arg: &QString,
    ) {
        let (op, drive, item, arg) = (
            op.to_string(),
            drive_id.to_string(),
            item_id.to_string(),
            arg.to_string(),
        );
        // (Kept listings may show what changes.)
        forget_kept_listings();
        self.as_mut().set_channel_files_busy(true);
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let c = TeamsClient::new().await?;
                match op.as_str() {
                    "upload" => {
                        for p in arg.lines().map(str::trim).filter(|p| !p.is_empty()) {
                            api::drive::upload(&c, &drive, &item, std::path::Path::new(p)).await?;
                        }
                    }
                    "folder" => {
                        api::drive::new_folder(&c, &drive, &item, &arg).await?;
                    }
                    "delete" => api::drive::delete(&c, &drive, &arg).await?,
                    // Add shortcut to OneDrive ▸ Shortcuts / My files: the
                    // folder shown, posted as OneDrive's Stasher posts it
                    // (`arg`: {place, site, list, item, name}).
                    "shortcut" => {
                        let a: serde_json::Value = serde_json::from_str(&arg).unwrap_or_default();
                        let f = |k: &str| a[k].as_str().unwrap_or_default().to_string();
                        let folder = api::sharing::ItemRef {
                            site: f("site"),
                            list: f("list"),
                            item: f("item"),
                        };
                        if folder.site.is_empty()
                            || folder.list.is_empty()
                            || folder.item.is_empty()
                        {
                            anyhow::bail!("This folder has no SharePoint address");
                        }
                        let me_root = api::drive::root(&c, "").await?;
                        let personal = me_root
                            .web_url
                            .split('/')
                            .take(3)
                            .collect::<Vec<_>>()
                            .join("/");
                        let place = if f("place") == "shortcuts" {
                            api::copy_jobs::ShortcutPlace::Shortcuts
                        } else {
                            api::copy_jobs::ShortcutPlace::MyFiles
                        };
                        api::copy_jobs::add_shortcut(&folder, &f("name"), true, &personal, &place)
                            .await?;
                    }
                    _ => anyhow::bail!("Unknown change"),
                }
                let items = api::drive::children(&c, &drive, &item).await?;
                anyhow::Ok(json!({ "drive_id": drive, "item_id": item, "items": items }))
            }
            .await;
            // (And again once it is done: a listing kept meanwhile may be
            // from before the change.)
            forget_kept_listings();
            let _ = qt.queue(move |mut this| {
                this.as_mut().set_channel_files_busy(false);
                // OneDrive's notices: "Added 1 shortcut to My files in
                // OneDrive" or "1 shortcut wasn't added" with SharePoint's
                // reason.
                let place = || {
                    let a: serde_json::Value = serde_json::from_str(&arg).unwrap_or_default();
                    if a["place"] == "shortcuts" {
                        tr("Shortcuts")
                    } else {
                        tr("My files")
                    }
                };
                match result {
                    Ok(v) => {
                        if op == "shortcut" {
                            core_status(QString::from(
                                tr("Added 1 shortcut to %1 in OneDrive")
                                    .replace("%1", &place())
                                    .as_str(),
                            ));
                        }
                        this.as_mut()
                            .set_channel_files_json(QString::from(v.to_string().as_str()));
                    }
                    Err(e) if op == "shortcut" => {
                        tracing::warn!("Add shortcut to OneDrive: {}", short_error(&e));
                        core_status(QString::from(
                            format!("{}. {}", tr("1 shortcut wasn't added"), short_error(&e))
                                .as_str(),
                        ))
                    }
                    Err(e) => core_status(QString::from(
                        crate::failed_actions::Refused::ChannelFiles(&op)
                            .line(&e, &short_error)
                            .as_str(),
                    )),
                }
            });
        });
    }

    pub fn drive_load(self: Pin<&mut Self>, view: &QString, drive_id: &QString, item_id: &QString) {
        self.drive_load_from(view, drive_id, item_id, true);
    }

    pub fn drive_prefetch(self: Pin<&mut Self>, drive_id: &QString, item_id: &QString) {
        let (drive_id, item_id) = (drive_id.to_string(), item_id.to_string());
        // (The key drive_load looks for: a folder opened starts without
        // column filters.)
        let no_filters: Vec<api::list_rows::ColumnFilter> = Vec::new();
        let key = json!([my_mri(), "folder", drive_id, item_id, no_filters]).to_string();
        if kept_get(drive_kept(), "d", &key)
            .is_some_and(|(_, age)| age < api::drive_speed::KEPT_FRESH)
        {
            return;
        }
        // One at a time: a pointer sweeping over rows lists none of them
        // twice and doesn't crowd out what you open.
        static RUNNING: AtomicBool = AtomicBool::new(false);
        if RUNNING.swap(true, Ordering::SeqCst) {
            return;
        }
        let epoch = drive_kept().lock().unwrap().epoch();
        runtime().spawn(async move {
            let started = std::time::Instant::now();
            if let Ok(v) = drive_place("folder", &drive_id, &item_id, &no_filters).await {
                api::drive_speed::timing(
                    "prefetch:folder",
                    started,
                    v["items"].as_array().map_or(0, Vec::len),
                );
                kept_put(drive_kept(), "d", epoch, &key, &v.to_string());
            }
            RUNNING.store(false, Ordering::SeqCst);
        });
    }

    /// [`drive_load`]; `kept`: show the place's kept listing at once while
    /// it loads again, as Teams' OneDrive does (not after a change, which
    /// must show the change).
    pub(super) fn drive_load_from(
        mut self: Pin<&mut Self>,
        view: &QString,
        drive_id: &QString,
        item_id: &QString,
        kept: bool,
    ) {
        let (view, drive_id, item_id) =
            (view.to_string(), drive_id.to_string(), item_id.to_string());
        // Another folder or view starts unfiltered (OneDrive's filters
        // belong to the folder shown).
        let place = (view.clone(), drive_id.clone(), item_id.clone());
        if self.rust().drive_view != place {
            self.as_mut().rust_mut().drive_filters.clear();
        }
        let filters = self.rust().drive_filters.clone();
        self.as_mut().rust_mut().drive_view = place.clone();
        self.as_mut().set_drive_busy(true);
        // A failure names the place and filters it was for, as an answer
        // does: two OneDrive windows share this feed, and each keeps only
        // the answers (and errors) to its own requests.
        let failed_for =
            json!({ "view": view, "drive_id": drive_id, "item_id": item_id, "filters": filters });
        // The listing kept for this place and its filters, shown at once
        // while it loads again (TASK-0470).
        let key = json!([my_mri(), view, drive_id, item_id, filters]).to_string();
        let (shown, age) = match kept.then(|| kept_get(drive_kept(), "d", &key)).flatten() {
            Some((text, age)) => (Some(text), Some(age)),
            None => (None, None),
        };
        if let Some(text) = &shown {
            self.as_mut().set_drive_busy(false);
            self.as_mut().set_drive_json(QString::from(text.as_str()));
            // Kept a moment ago (prefetched on hover, or asked twice):
            // nothing to ask again.
            if age.is_some_and(|a| a < api::drive_speed::KEPT_FRESH) {
                return;
            }
        }
        let epoch = drive_kept().lock().unwrap().epoch();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let started = std::time::Instant::now();
            let result = drive_place(&view, &drive_id, &item_id, &filters).await;
            let rows = result.as_ref().map_or(0, |v| {
                ["items", "libraries", "deleted", "people"]
                    .iter()
                    .filter_map(|k| v[*k].as_array().map(Vec::len))
                    .sum()
            });
            api::drive_speed::timing(&format!("load:{view}"), started, rows);
            // What was shown from the kept listing stays when the answer
            // shows the same files (or fails: the kept one stays up).
            let shown_sig = shown
                .as_deref()
                .and_then(|t| serde_json::from_str::<serde_json::Value>(t).ok())
                .map(|v| api::drive_speed::signature(&v));
            let unchanged = match &result {
                // (One shown from an earlier session is always replaced:
                // its relative times are old.)
                Ok(v) => {
                    !age.is_some_and(is_from_disk)
                        && shown_sig == Some(api::drive_speed::signature(v))
                }
                Err(e) => {
                    if shown.is_some() {
                        tracing::warn!("OneDrive {view}: {}", short_error(e));
                    }
                    shown.is_some()
                }
            };
            let text = match result {
                Ok(v) => {
                    let text = v.to_string();
                    kept_put(drive_kept(), "d", epoch, &key, &text);
                    text
                }
                Err(e) => {
                    let mut v = failed_for;
                    v["error"] = json!(short_error(&e));
                    v.to_string()
                }
            };
            let _ = qt.queue(move |mut this| {
                // (A fresh answer for a place shown from the kept listing
                // and left since isn't shown.)
                if shown.is_some() && (unchanged || this.rust().drive_view != place) {
                    return;
                }
                this.as_mut().set_drive_busy(false);
                this.as_mut().set_drive_json(QString::from(text.as_str()));
            });
        });
    }

    pub fn drive_set_filters(mut self: Pin<&mut Self>, filters_json: &QString) {
        let filters: Vec<api::list_rows::ColumnFilter> =
            serde_json::from_str(&filters_json.to_string()).unwrap_or_default();
        self.as_mut().rust_mut().drive_filters = filters
            .into_iter()
            .filter(|f| !f.values.is_empty())
            .collect();
        self.drive_reload();
    }

    pub fn drive_filter_values(mut self: Pin<&mut Self>, field: &QString) {
        let field = field.to_string();
        let (_, drive_id, item_id) = self.rust().drive_view.clone();
        let filters = self.rust().drive_filters.clone();
        self.as_mut().set_drive_filter_values_json(QString::from(
            json!({ "field": field, "loading": true })
                .to_string()
                .as_str(),
        ));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let (site, list, path) = api::list_rows::folder_place(&client, &drive_id, &item_id).await?;
                api::list_rows::filter_values(&site, &list, &path, &field, &filters).await
            }
            .await;
            let text = match result {
                Ok(v) => json!({ "field": field, "values": v.into_iter().map(|(value, label)| json!({ "value": value, "label": label })).collect::<Vec<_>>() }),
                Err(e) => {
                    tracing::warn!("OneDrive filter values: {e:#}");
                    json!({ "field": field, "values": [], "error": short_error(&e) })
                }
            }
            .to_string();
            let _ = qt.queue(move |mut this| this.as_mut().set_drive_filter_values_json(QString::from(text.as_str())));
        });
    }

    pub fn drive_filter_people(self: Pin<&mut Self>, query: &QString) {
        let query = query.to_string();
        let (_, drive_id, item_id) = self.rust().drive_view.clone();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let (site, _, _) = api::list_rows::folder_place(&client, &drive_id, &item_id).await?;
                api::list_rows::filter_people(&site, &query).await
            }
            .await;
            let people: Vec<serde_json::Value> = result
                .unwrap_or_else(|e| {
                    tracing::warn!("OneDrive filter people: {e:#}");
                    Vec::new()
                })
                .into_iter()
                .filter(|e| e["EntityType"].as_str().is_none_or(|t| t == "User"))
                .map(|e| json!({ "name": e["DisplayText"], "email": e["EntityData"]["Email"].as_str().or(e["Description"].as_str()).unwrap_or_default() }))
                .collect();
            let text = json!({ "query": query, "people": people }).to_string();
            let _ = qt.queue(move |mut this| this.as_mut().set_drive_filter_people_json(QString::from(text.as_str())));
        });
    }

    /// Reload the OneDrive view shown (after a change: fresh, not from the
    /// kept listing).
    pub(super) fn drive_reload(mut self: Pin<&mut Self>) {
        // Other places' kept listings may show what changed too (Recycle
        // bin after a delete, a parent's item count after a new folder,
        // the same library in a channel's Files).
        forget_kept_listings();
        let (v, d, i) = self.rust().drive_view.clone();
        self.as_mut().drive_load_from(
            &QString::from(v.as_str()),
            &QString::from(d.as_str()),
            &QString::from(i.as_str()),
            false,
        );
    }

    pub fn drive_download(mut self: Pin<&mut Self>, item_json: &QString) {
        let Ok(item) = serde_json::from_str::<api::drive::DriveItem>(&item_json.to_string()) else {
            return;
        };
        if ask_where_to_save() {
            let name = item.name.clone();
            self.as_mut()
                .ask_save(PendingSave::Drive(Box::new(item)), &name);
            return;
        }
        let Some(dir) = download_dir() else { return };
        self.as_mut().run_drive_download(item, dir, None);
    }

    /// Ask QML where to save a download (save_as_requested).
    pub(super) fn ask_save(mut self: Pin<&mut Self>, pending: PendingSave, name: &str) {
        let id = {
            let mut r = self.as_mut().rust_mut();
            r.next_save += 1;
            let id = r.next_save;
            r.pending_saves.insert(id, pending);
            id
        };
        let folder = download_dir()
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        self.as_mut()
            .save_as_requested(id, QString::from(name), QString::from(folder.as_str()));
    }

    pub fn save_as_answer(mut self: Pin<&mut Self>, id: i32, path: &QString) {
        let Some(pending) = self.as_mut().rust_mut().pending_saves.remove(&id) else {
            return;
        };
        let path = crate::link_gate::file_url_to_path_string(&path.to_string());
        if path.is_empty() {
            if let PendingSave::Zip { op, .. } = pending {
                // identity_mask: no people (a canceled save)
                self.as_mut().drive_action_done(
                    QString::from(op.as_str()),
                    QString::default(),
                    QString::from("canceled"),
                );
            }
            return;
        }
        let Some((dir, target)) = files_logic::save_target(&path) else {
            return;
        };
        match pending {
            PendingSave::Drive(item) => self.as_mut().run_drive_download(*item, dir, Some(target)),
            PendingSave::File(file) => self.as_mut().run_file_download(file, dir, Some(target)),
            PendingSave::Clip(url) => self.as_mut().run_clip_download(url, dir, Some(target)),
            PendingSave::Zip { op, items, name } => {
                let qt = self.qt_thread();
                runtime().spawn(async move {
                    let result = async {
                        let saved = api::zip_download::download(&items, &dir, Some(name.as_str())).await?;
                        let p = place_download(saved, Some(&target));
                        anyhow::Ok(json!({ "path": p.display().to_string(), "name": p.file_name().and_then(|n| n.to_str()).unwrap_or_default() }))
                    }
                    .await;
                    let (v, e) = match result {
                        Ok(v) => (v.to_string(), String::new()),
                        Err(e) => (String::new(), short_error(&e)),
                    };
                    // identity_mask: no people (a zip save's result)
                    let _ = qt.queue(move |mut this| this.as_mut().drive_action_done(QString::from(op.as_str()), QString::from(v.as_str()), QString::from(e.as_str())));
                });
            }
        }
    }

    pub(super) fn run_drive_download(
        self: Pin<&mut Self>,
        item: api::drive::DriveItem,
        dir: std::path::PathBuf,
        target: Option<std::path::PathBuf>,
    ) {
        core_status(QString::from(
            teams_cli::i18n::tr_id("Downloading...", "files:k9b1qlyvw").as_str(),
        ));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let started = std::time::Instant::now();
            let result = async {
                let client = TeamsClient::new().await?;
                let saved = api::drive::download(&client, &item, &dir).await?;
                anyhow::Ok(place_download(saved, target.as_deref()))
            }
            .await;
            api::drive_speed::timing("download", started, usize::from(result.is_ok()));
            let msg = match result {
                Ok(path) => {
                    tracing::info!(kind = %path.extension().and_then(|e| e.to_str()).unwrap_or(""), "file downloaded");
                    file_downloaded(false)
                }
                Err(e) => short_error(&e),
            };
            let _ = qt.queue(move |_| core_status(QString::from(msg.as_str())));
        });
    }

    pub fn drive_upload(
        self: Pin<&mut Self>,
        drive_id: &QString,
        folder_id: &QString,
        paths: &QString,
    ) {
        self.upload_to(&QString::from("onedrive"), drive_id, folder_id, paths);
    }

    pub fn upload_to(
        self: Pin<&mut Self>,
        tag: &QString,
        drive_id: &QString,
        folder_id: &QString,
        paths: &QString,
    ) {
        let (tag, drive_id, folder_id) =
            (tag.to_string(), drive_id.to_string(), folder_id.to_string());
        let paths: Vec<std::path::PathBuf> = paths
            .to_string()
            .lines()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(std::path::PathBuf::from)
            .collect();
        if paths.is_empty() {
            return;
        }
        let qt = self.qt_thread();
        let count = paths.len();
        let first = paths[0]
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        let tag_done = tag.clone();
        // (Sized off the GUI thread: a folder's files are walked.)
        let report_folder = folder_id.clone();
        let progress = move |qt: cxx_qt::CxxQtThread<qobject::FilesBackend>, total: u64| {
            let (tag, folder_id, first) = (tag.clone(), report_folder.clone(), first.clone());
            move |state: &str, sent: u64, error: &str| {
                let v = json!({ "tag": tag, "folder_id": folder_id, "state": state, "count": count,
                    "name": first, "sent": sent, "total": total, "error": error })
                .to_string();
                let _ = qt.queue(move |mut this| {
                    this.as_mut()
                        .drive_upload_progress(QString::from(v.as_str()))
                });
            }
        };
        runtime().spawn(async move {
            // The bytes to send: files, and every file in the folders chosen.
            let sizes: Vec<u64> = {
                let paths = paths.clone();
                tokio::task::spawn_blocking(move || {
                    paths.iter().map(|p| files_logic::upload_bytes(p)).collect()
                })
                .await
                .unwrap_or_default()
            };
            let total: u64 = sizes.iter().sum();
            let report = progress(qt.clone(), total);
            report("progress", 0, "");
            let started = std::time::Instant::now();
            let done_before = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
            let result = async {
                let client = TeamsClient::new().await?;
                for (p, size) in paths.iter().zip(sizes.iter().copied()) {
                    let base = done_before.load(std::sync::atomic::Ordering::Relaxed);
                    let r = report.clone();
                    let sent = move |n: u64| r("progress", base + n, "");
                    if p.is_dir() {
                        upload_tree_with(&client, &drive_id, &folder_id, p, &sent).await?;
                    } else {
                        api::drive::upload_with(&client, &drive_id, &folder_id, p, &sent).await?;
                    }
                    done_before.fetch_add(size, std::sync::atomic::Ordering::Relaxed);
                    report(
                        "progress",
                        done_before.load(std::sync::atomic::Ordering::Relaxed),
                        "",
                    );
                }
                api::drive_speed::timing("upload", started, paths.len());
                anyhow::Ok(())
            }
            .await;
            forget_kept_listings();
            match result {
                Ok(()) => report("done", total, ""),
                Err(e) => report(
                    "error",
                    done_before.load(std::sync::atomic::Ordering::Relaxed),
                    &short_error(&e),
                ),
            }
            if tag_done.starts_with("onedrive") {
                let _ = qt.queue(|mut this| this.as_mut().drive_reload());
            }
        });
    }

    /// Run a OneDrive change, then reload the view shown.
    pub(super) fn drive_change<F, Fut>(
        mut self: Pin<&mut Self>,
        refused: crate::failed_actions::Refused<'static>,
        f: F,
    ) where
        F: FnOnce(TeamsClient) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = anyhow::Result<()>> + Send,
    {
        // (Kept listings may show what changes.)
        forget_kept_listings();
        self.as_mut().set_drive_busy(true);
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async { f(TeamsClient::new().await?).await }.await;
            let _ = qt.queue(move |mut this| match result {
                Ok(()) => this.as_mut().drive_reload(),
                Err(e) => {
                    this.as_mut().set_drive_busy(false);
                    core_status(QString::from(refused.line(&e, &short_error).as_str()));
                }
            });
        });
    }

    pub fn drive_favorite(self: Pin<&mut Self>, drive_id: &QString, item_id: &QString, on: bool) {
        let (d, i) = (drive_id.to_string(), item_id.to_string());
        let refused = crate::failed_actions::Refused::DriveFavorite(on);
        self.drive_change(refused, move |c| async move {
            api::drive::set_favorite(&c, &d, &i, on).await
        });
    }

    pub fn drive_restore(self: Pin<&mut Self>, ids: &QString) {
        let ids: Vec<String> = ids
            .to_string()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let refused = crate::failed_actions::Refused::DriveRestore;
        self.drive_change(refused, move |c| async move {
            api::drive::restore(&c, &ids).await
        });
    }

    pub fn drive_purge(self: Pin<&mut Self>, ids: &QString) {
        let ids: Vec<String> = ids
            .to_string()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let refused = crate::failed_actions::Refused::DrivePurge;
        self.drive_change(refused, move |c| async move {
            api::drive::purge(&c, &ids).await
        });
    }

    pub fn drive_new_folder(
        mut self: Pin<&mut Self>,
        drive_id: &QString,
        parent_id: &QString,
        name: &QString,
    ) {
        let (drive_id, parent_id, name) = (
            drive_id.to_string(),
            parent_id.to_string(),
            name.to_string(),
        );
        let qt = self.qt_thread();
        self.as_mut().set_drive_busy(true);
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::drive::new_folder(&client, &drive_id, &parent_id, &name).await
            }
            .await;
            let _ = qt.queue(move |mut this| match result {
                Ok(_) => this.as_mut().drive_reload(),
                Err(e) => {
                    this.as_mut().set_drive_busy(false);
                    let refused = crate::failed_actions::Refused::DriveNewFolder;
                    core_status(QString::from(refused.line(&e, &short_error).as_str()));
                }
            });
        });
    }

    pub fn drive_delete(mut self: Pin<&mut Self>, drive_id: &QString, item_id: &QString) {
        let (drive_id, item_id) = (drive_id.to_string(), item_id.to_string());
        let qt = self.qt_thread();
        self.as_mut().set_drive_busy(true);
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                api::drive::delete(&client, &drive_id, &item_id).await
            }
            .await;
            let _ = qt.queue(move |mut this| match result {
                Ok(()) => this.as_mut().drive_reload(),
                Err(e) => {
                    this.as_mut().set_drive_busy(false);
                    let refused = crate::failed_actions::Refused::DriveDelete;
                    core_status(QString::from(refused.line(&e, &short_error).as_str()));
                }
            });
        });
    }

    pub fn drive_action(
        mut self: Pin<&mut Self>,
        op: &QString,
        item_json: &QString,
        args_json: &QString,
    ) {
        /// Thumbnails fetched at once: six, as a browser fetches pictures
        /// from one host (TASK-0470).
        fn thumb_slots() -> &'static tokio::sync::Semaphore {
            static SLOTS: OnceLock<tokio::sync::Semaphore> = OnceLock::new();
            SLOTS.get_or_init(|| tokio::sync::Semaphore::new(6))
        }
        let op = op.to_string();
        let item: api::drive::DriveItem =
            serde_json::from_str(&item_json.to_string()).unwrap_or_default();
        let args: serde_json::Value =
            serde_json::from_str(&args_json.to_string()).unwrap_or(json!({}));
        // A zip waits for its place when asked to.
        if files_logic::op_kind(&op) == "zip" && ask_where_to_save() {
            let more: Vec<api::drive::DriveItem> =
                serde_json::from_value(args["more"].clone()).unwrap_or_default();
            let items: Vec<api::drive::DriveItem> = std::iter::once(item).chain(more).collect();
            let name = files_logic::zip_name(&args, &items[0].name);
            self.as_mut().ask_save(
                PendingSave::Zip {
                    op,
                    items,
                    name: name.clone(),
                },
                &name,
            );
            return;
        }
        let qt = self.qt_thread();
        // Rename's Suggested names: "<tag>:rename_check" (whether the file's
        // label keeps Copilot out) and "<tag>:rename_suggest" (the names as
        // they stream as "…:rename_suggest_part", then the outcome).
        let kind = files_logic::op_kind(&op).to_string();
        if kind == "rename_check" || kind == "rename_suggest" {
            let lang = app_locale().to_lowercase();
            runtime().spawn(async move {
                let result: anyhow::Result<serde_json::Value> = async {
                    let client = TeamsClient::new().await?;
                    let (info, origin, confidential) =
                        api::rename_suggestions::file_info(&client, &item.drive_id, &item.id)
                            .await?;
                    if kind == "rename_check" || confidential {
                        return Ok(json!({ "confidential": confidential }));
                    }
                    let part_op = format!("{op}_part");
                    let q = qt.clone();
                    let outcome =
                        api::rename_suggestions::suggest(&info, &origin, &lang, move |names| {
                            let v = json!({ "names": names }).to_string();
                            let o = part_op.clone();
                            let _ = q.queue(move |mut this| {
                                // identity_mask: no people (file names)
                                this.as_mut().drive_action_done(
                                    QString::from(o.as_str()),
                                    QString::from(v.as_str()),
                                    QString::default(),
                                )
                            });
                        })
                        .await?;
                    Ok(match outcome {
                        Ok(names) => json!({ "names": names }),
                        Err(code) => json!({ "error": code }),
                    })
                }
                .await;
                let (v, e) = match result {
                    Ok(v) => (v.to_string(), String::new()),
                    Err(e) => {
                        tracing::warn!("rename suggestions: {}", short_error(&e));
                        (String::new(), short_error(&e))
                    }
                };
                let _ = qt.queue(move |mut this| {
                    // identity_mask: no people (an upload's result)
                    this.as_mut().drive_action_done(
                        QString::from(op.as_str()),
                        QString::from(v.as_str()),
                        QString::from(e.as_str()),
                    )
                });
            });
            return;
        }
        // The attach picker's Home, My files and folders open at once from
        // what they listed last time (memory, else disk), then refresh
        // (TASK-0511).
        let picker_key = (op.starts_with("cloudpicker:")
            && matches!(kind.as_str(), "attach_recent" | "folders" | "attach_place"))
        .then(|| json!([my_mri(), kind, item.drive_id, item.id, args]).to_string());
        let picker_epoch = picker_kept().lock().unwrap().epoch();
        let picker_hit = picker_key
            .as_deref()
            .and_then(|k| kept_get(picker_kept(), "p", k));
        let picker_from_disk = picker_hit
            .as_ref()
            .is_some_and(|(_, age)| is_from_disk(*age));
        let picker_shown = picker_hit.map(|(text, _)| text);
        if let Some(text) = &picker_shown {
            // identity_mask: no people (the attach picker's kept listing)
            self.as_mut().drive_action_done(
                QString::from(op.as_str()),
                QString::from(text.as_str()),
                QString::default(),
            );
        }
        runtime().spawn(async move {
            let s = |k: &str| args[k].as_str().unwrap_or_default().to_string();
            let sp = api::sharing::ItemRef { site: item.sp_site.clone(), list: item.sp_list.clone(), item: item.sp_item.clone() };
            // "<tag>:<op>": each Files view takes only its own replies.
            let kind = files_logic::op_kind(&op).to_string();
            let started = std::time::Instant::now();
            let result: anyhow::Result<serde_json::Value> = async {
                let client = TeamsClient::new().await?;
                Ok(match kind.as_str() {
                    // Create or upload's new files in folder `item` (TASK-0638,
                    // api::create_files): an Office file ("kind", and the
                    // "name" typed, empty to let SharePoint name it), a text
                    // or Markdown document, or a link (Add shortcut's
                    // "url" and "name"). The answer: the address to open,
                    // the name and the item.
                    "create_doc" | "create_text" | "create_link" => {
                        let f = api::create_files::folder(&client, &item.drive_id, &item.id).await?;
                        let created = match kind.as_str() {
                            "create_doc" => api::create_files::create_document(&f, &s("kind"), s("name").trim()).await?,
                            "create_text" => {
                                let name = format!("{}{}", s("name").trim(), api::create_files::extension(&s("kind")));
                                let url = api::create_files::add_file(&f, &name, Vec::new()).await?;
                                api::create_files::Created { url, name }
                            }
                            _ => {
                                let address = s("url").trim().to_string();
                                if !api::create_files::good_link(&address) {
                                    anyhow::bail!(tr("Enter a valid URL"));
                                }
                                let name = format!("{}.url", s("name").trim());
                                let body = api::create_files::internet_shortcut(&address).into_bytes();
                                let url = api::create_files::add_file(&f, &name, body).await?;
                                api::create_files::Created { url, name }
                            }
                        };
                        forget_kept_listings();
                        let made = api::create_files::created_item(&client, &item.drive_id, &item.id, &created.name).await.ok();
                        json!({ "url": created.url, "name": created.name, "item": made })
                    }
                    // Create or upload ▸ Forms survey: Forms' new form for
                    // the folder's library.
                    "forms_url" => {
                        let top = api::drive::folder_json(&client, &item.drive_id, "").await?;
                        let lib = top["webUrl"].as_str().unwrap_or_default();
                        json!({ "url": api::create_files::forms_url(lib) })
                    }
                    // A chat's Shared tab: everything shared in it, from
                    // Teams' service (TASK-0639, api::chat_shared), newest
                    // first; up to 10 pages of 100.
                    "chat_shared" => {
                        let mut items = api::chat_shared::all(&client, &s("chat"), 10).await?;
                        items.sort_by(|a, b| b.shared.cmp(&a.shared));
                        // Who shared each, as a meeting's chat allows (the
                        // name fields' audit).
                        identity_mask::shared_items(&s("chat"), json!(items))
                    }
                    "libraries" => json!(api::drive::libraries(&client).await?),
                    // Quick access (pinned, then recent libraries) and its
                    // pin / unpin.
                    "quick_access" => json!(api::quick_access::items(&client).await?),
                    "quick_pin" => {
                        let lib: api::quick_access::QuickLibrary = serde_json::from_value(args["lib"].clone())?;
                        let pin = args["pin"].as_bool().unwrap_or(true);
                        api::quick_access::set_pinned(&client, &lib, pin).await?;
                        json!({ "title": lib.title, "pin": pin, "items": api::quick_access::items(&client).await.unwrap_or_default() })
                    }
                    "rename" => {
                        api::drive::rename(&client, &item.drive_id, &item.id, &s("name")).await?;
                        json!(null)
                    }
                    "move" | "copy" | "duplicate" => {
                        // The item, and any others selected with it ("more").
                        let more: Vec<api::drive::DriveItem> =
                            serde_json::from_value(args["more"].clone()).unwrap_or_default();
                        let all: Vec<&api::drive::DriveItem> = std::iter::once(&item).chain(more.iter()).collect();
                        let mut sources = Vec::new();
                        for it in &all {
                            let r = api::sharing::ItemRef { site: it.sp_site.clone(), list: it.sp_list.clone(), item: it.sp_item.clone() };
                            sources.push(api::copy_jobs::absolute_url(&r).await?);
                        }
                        let (dest, names) = if kind == "duplicate" {
                            let parent = sources[0].rsplit_once('/').map(|(p, _)| p.to_string()).unwrap_or_default();
                            (parent, all.iter().map(|it| api::copy_jobs::duplicate_name(&it.name, it.is_folder)).collect())
                        } else {
                            (api::copy_jobs::folder_url(&s("dest")), Vec::new())
                        };
                        api::copy_jobs::run(&sp.site, &sources, &dest, kind == "move", &names).await?;
                        json!(null)
                    }
                    // Open in app hands someone's file to the desktop's app
                    // for its type: only kinds that app can't run (the
                    // allowlist a meeting attachment's Preview uses).
                    "open_app" => {
                        if !crate::link_gate::previewable_locally(&item.name) {
                            anyhow::bail!(tr("This file can't be opened in an app. Download it to open it."));
                        }
                        json!({ "path": api::drive::local_copy(&client, &item).await?.display().to_string() })
                    }
                    "preview" => json!(api::drive::preview(&client, &item).await?),
                    // Add shortcut ▸ Shortcuts / My files / a folder.
                    "shortcut" => {
                        let me_root = api::drive::root(&client, "").await?;
                        let personal = me_root.web_url.split('/').take(3).collect::<Vec<_>>().join("/");
                        let place = match s("place").as_str() {
                            "shortcuts" => api::copy_jobs::ShortcutPlace::Shortcuts,
                            "myfiles" => api::copy_jobs::ShortcutPlace::MyFiles,
                            _ => api::copy_jobs::ShortcutPlace::Folder { site: s("site"), drive: s("drive_id"), folder: s("folder") },
                        };
                        // A file's shortcut is named without its extension, as OneDrive names it.
                        let name = if item.is_folder { item.name.clone() } else { std::path::Path::new(&item.name).file_stem().and_then(|n| n.to_str()).unwrap_or(&item.name).to_string() };
                        api::copy_jobs::add_shortcut(&sp, &name, item.is_folder, &personal, &place).await?;
                        json!(null)
                    }
                    "folder_color" => {
                        let url = api::copy_jobs::absolute_url(&sp).await?;
                        api::copy_jobs::stamp_color(&sp.site, &url, &s("code")).await?;
                        json!({ "code": s("code") })
                    }
                    // Request files: the upload link, emailed when people are given.
                    "file_request" => {
                        let people: Vec<serde_json::Value> = args["people"].as_array().cloned().unwrap_or_default();
                        let (url, share_id) = api::sharing::file_request(&sp, &s("description"), &people, &s("message")).await?;
                        json!({ "url": url, "share_id": share_id, "sent": !people.is_empty() })
                    }
                    // Download of a folder or several items: one zip from
                    // OneDrive's media service, into the download folder.
                    "zip" => {
                        let more: Vec<api::drive::DriveItem> = serde_json::from_value(args["more"].clone()).unwrap_or_default();
                        let all: Vec<api::drive::DriveItem> = std::iter::once(item.clone()).chain(more).collect();
                        let dir = download_dir().ok_or_else(|| anyhow::anyhow!("No download folder"))?;
                        let name = s("name");
                        let path = api::zip_download::download(&all, &dir, Some(name.as_str()).filter(|n| !n.is_empty())).await?;
                        json!({ "path": path.display().to_string(), "name": path.file_name().and_then(|n| n.to_str()).unwrap_or_default() })
                    }
                    "thumb" => {
                        // A folder's tiles ask for their pictures together:
                        // a few at a time (TASK-0470).
                        let _slot = thumb_slots().acquire().await?;
                        json!({ "id": item.id, "path": api::drive::thumbnail_sized(&client, &item, &s("size")).await?.map(|p| format!("file://{}", p.display())).unwrap_or_default() })
                    }
                    // Version history: the list (with pictures' ids), and
                    // a version restored or sent to the recycle bin.
                    "versions" => {
                        let file = api::copy_jobs::absolute_url(&sp).await?;
                        let mut list = api::versions::list(&sp.site, &file).await?;
                        let emails: Vec<String> = list.iter().map(|v| v.by_email.clone()).collect();
                        let ids = api::sharing::object_ids(&client, &emails).await;
                        for v in &mut list {
                            v.by_oid = ids.get(&v.by_email.to_ascii_lowercase()).cloned().unwrap_or_default();
                        }
                        json!(list)
                    }
                    // The Details pane: activity, bell, More details, who
                    // has access (the share dialog's call) and the picture.
                    "details" => {
                        let me = client.user_principal_name().unwrap_or_default();
                        let (details, sharing, thumb) = tokio::join!(
                            api::item_details::load(&item, &me),
                            async {
                                let mut i = api::sharing::info(&sp).await?;
                                api::sharing::with_object_ids(&client, &mut i).await;
                                anyhow::Ok(i)
                            },
                            api::drive::thumbnail(&client, &item)
                        );
                        let details = details?;
                        // Comment authors' directory ids, for their pictures.
                        let emails: Vec<String> = details.activities.iter().map(|a| a.author_email.clone()).filter(|e| !e.is_empty()).collect();
                        let oids = api::sharing::object_ids(&client, &emails).await;
                        let (people, links, direct) = match sharing {
                            // The owner (listed first) isn't shown; people
                            // with direct access are, and a link circle when
                            // there are links.
                            Ok(i) => (
                                i.people.iter().skip(1).filter(|p| p.direct).map(|p| json!({ "name": p.name, "oid": p.oid })).collect::<Vec<_>>(),
                                !i.links.is_empty(),
                                i.direct_url.clone(),
                            ),
                            Err(_) => (Vec::new(), false, String::new()),
                        };
                        json!({ "details": details, "people": people, "links": links, "direct_url": direct, "oids": oids,
                                "thumbnail": thumb.ok().flatten().map(|p| format!("file://{}", p.display())).unwrap_or_default() })
                    }
                    "notify" => {
                        let file = api::copy_jobs::absolute_url(&sp).await?;
                        api::item_details::set_notify(&item, &file, args["on"].as_bool().unwrap_or(true)).await?;
                        json!(null)
                    }
                    "comment" => {
                        api::item_details::add_comment(&item, &s("text")).await?;
                        json!(null)
                    }
                    // Add to playlist (a video's): your playlists (My lists
                    // or Recent lists), New playlist (made, then the video
                    // added) and the add itself.
                    "playlists" | "playlist_create" | "playlist_add" => {
                        let me_root = api::drive::root(&client, "").await?;
                        let personal = if me_root.sp_site.is_empty() { me_root.web_url.rsplit_once('/').map(|(a, _)| a.to_string()).unwrap_or_default() } else { me_root.sp_site.clone() };
                        match kind.as_str() {
                            "playlists" => {
                                let lists = if s("place") == "recent" { api::playlists::recent_lists(&personal).await? } else { api::playlists::my_lists(&personal).await? };
                                json!({ "place": s("place"), "lists": lists })
                            }
                            _ => {
                                let list = if kind == "playlist_create" {
                                    api::playlists::create(&personal, &s("name"), &s("description")).await?
                                } else {
                                    serde_json::from_value::<serde_json::Value>(args["list"].clone()).map(|l| api::playlists::Playlist {
                                        title: l["title"].as_str().unwrap_or_default().into(),
                                        id: l["id"].as_str().unwrap_or_default().into(),
                                        url: l["url"].as_str().unwrap_or_default().into(),
                                        web: l["web"].as_str().unwrap_or_default().into(),
                                        when: String::new(),
                                    })?
                                };
                                let video = api::playlists::video(&client, &item.drive_id, &item.id).await?;
                                api::playlists::add(&list, &video).await?;
                                json!({ "list": list })
                            }
                        }
                    }
                    // The viewer's Show comments pane.
                    "comments" => {
                        let me = client.user_principal_name().unwrap_or_default();
                        let list = api::item_details::comments(&item, &me).await?;
                        let emails: Vec<String> = list.iter().map(|a| a.author_email.clone()).filter(|e| !e.is_empty()).collect();
                        json!({ "comments": list, "oids": api::sharing::object_ids(&client, &emails).await })
                    }
                    // The Details pane with nothing selected: the folder's
                    // activity.
                    "folder_details" => {
                        let (d, i) = (s("drive_id"), s("item_id"));
                        let here = if i.is_empty() { api::drive::root(&client, &d).await? } else { api::drive::item(&client, &d, &i).await? };
                        let host = here.sp_site.split('/').take(3).collect::<Vec<_>>().join("/");
                        let me = client.user_principal_name().unwrap_or_default();
                        json!({ "activities": api::item_details::folder_activity(&host, &here.drive_id, &i, &me).await? })
                    }
                    "delete_comment" => {
                        api::item_details::delete_comment(&item, &s("id")).await?;
                        json!(null)
                    }
                    // Edit comment, and the Reply box under a comment.
                    "edit_comment" => {
                        api::item_details::edit_comment(&item, &s("id"), &s("text")).await?;
                        json!(null)
                    }
                    "reply_comment" => {
                        api::item_details::add_reply(&item, &s("id"), &s("text")).await?;
                        json!(null)
                    }
                    "restore_version" | "delete_version" => {
                        let file = api::copy_jobs::absolute_url(&sp).await?;
                        api::versions::act(&sp.site, &file, &s("label"), kind == "restore_version").await?;
                        json!(null)
                    }
                    // The Move/Copy picker's other places (folders only
                    // can be picked): Shared, Favorites, People (who shared
                    // folders), Meetings; and its search and New folder.
                    "picker_place" => {
                        let folders = |v: Vec<api::drive::DriveItem>| v.into_iter().filter(|i| i.is_folder).collect::<Vec<_>>();
                        match s("place").as_str() {
                            "shared" => json!({ "items": folders(api::drive::shared_with_me(&client).await?.into_iter().map(|(_, it)| it).collect()) }),
                            "favorites" => json!({ "items": folders(api::drive::favorites(&client).await?) }),
                            "meetings" => json!({ "items": folders(api::drive::meetings(&client).await?) }),
                            "people" => json!({ "people": api::drive::by_people(&client).await?.into_iter()
                                .map(|p| json!({ "name": p.name, "id": p.id, "items": p.items.into_iter().filter(|i| i["is_folder"].as_bool() == Some(true)).collect::<Vec<_>>() }))
                                .collect::<Vec<_>>() }),
                            other => anyhow::bail!("unknown place {other}"),
                        }
                    }
                    // Teams' Attach: the popover's files (recent-file
                    // suggestions, given the conversation's last messages,
                    // or a search), the cloud file picker's Home and other
                    // places (files too), and a picked file read for the
                    // compose box (its default link and its picture).
                    "attach_suggest" => {
                        let me = client.object_id().unwrap_or_default();
                        let chat = s("chat_id");
                        let others = if chat.is_empty() { Vec::new() } else { api::files::member_oids(&client, &chat).await.unwrap_or_default() };
                        let everyone: Vec<String> = std::iter::once(me).chain(others).collect();
                        let context: Vec<serde_json::Value> = args["context"].as_array().into_iter().flatten().map(|m| {
                            let from = m["sender"].as_str().unwrap_or_default();
                            let to: Vec<String> = everyone.iter().filter(|o| !o.eq_ignore_ascii_case(from)).cloned().collect();
                            api::cloud_attach::context_message(m["id"].as_str().unwrap_or_default(), m["text"].as_str().unwrap_or_default(), from, m["time"].as_str().unwrap_or_default(), &to)
                        }).collect();
                        json!({ "query": s("query"), "items": api::cloud_attach::suggest(&s("query"), &json!(context)).await? })
                    }
                    "attach_recent" => json!({ "items": api::cloud_attach::recent(&client).await? }),
                    "attach_place" => {
                        let now = teams_cli::clock::local_now();
                        let deco = |v: Vec<api::drive::DriveItem>| v.iter().map(|it| api::list_rows::decorate(it, None, &now)).collect::<Vec<_>>();
                        match s("place").as_str() {
                            // Shared with you: Date shared, Shared by, Activity.
                            "shared" => json!({ "items": api::drive::shared_with_me(&client).await?.iter()
                                .map(|(f, it)| api::shared_files::row(f, it, &now)).collect::<Vec<_>>() }),
                            "favorites" => json!({ "items": deco(api::drive::favorites(&client).await?) }),
                            "meetings" => json!({ "items": api::cloud_attach::meeting_files(&client).await? }),
                            // Pictures and videos (not SharePoint's own
                            // "__siteIcon__" pictures).
                            // Media: OneDrive Photos' own query (taken
                            // newest first, with sizes and when taken).
                            "media" => json!({ "items": api::drive::photos(&client).await?.into_iter().map(|(it, x)| {
                                let mut v = api::list_rows::decorate(&it, None, &now);
                                for k in ["w", "h", "taken", "duration", "video"] { v[k] = x[k].clone(); }
                                v
                            }).collect::<Vec<_>>() }),
                            // People: OneDrive's people with their row's
                            // chips, which name each file by its title (a
                            // recording's meeting name).
                            "people" => json!({ "people": api::drive::by_people(&client).await?.into_iter().map(|p| {
                                let chips: Vec<serde_json::Value> = p.files.into_iter().map(|mut r| {
                                    if let Some(t) = r["visual_title"].as_str().filter(|t| !t.is_empty()).map(str::to_string) { r["title"] = t.into(); }
                                    r
                                }).collect();
                                json!({ "name": p.name, "id": p.id, "items": chips, "page": p.items })
                            }).collect::<Vec<_>>() }),
                            // A channel's folder ("Browse Teams and Channels").
                            "channel" => {
                                json!({ "folder": api::drive::channel_folder(&client, &s("team_id"), &s("channel_id")).await? })
                            }
                            other => anyhow::bail!("unknown place {other}"),
                        }
                    }
                    // A message's file card: the file as a Files item (for
                    // Share, Copy link and Download) and whether it is a
                    // favorite; then Favorite / Unfavorite as Teams does.
                    // A personal account's chat tabs (Teams free): Files
                    // and a page of Photos from the message search, a
                    // photo's tile (the media store's small thumbnail,
                    // cached here) and the OneDrive picker's places.
                    "personal_files" => json!({ "chat": s("chat"), "files": api::personal_files::chat_files(&client, &s("chat")).await? }),
                    // The Files tab's Upload ▸ Upload from this device: a
                    // taken name stops at "This file already exists"
                    // ("conflict"), then Upload a copy ("copy", the next
                    // free "name (n).ext") or Replace; the file goes to the
                    // chat as a message of its own (Teams free, 2026-11-29).
                    "personal_tab_upload" => {
                        use api::personal_files::{Conflict, chat_file_exists, copy_name, upload_as};
                        let (chat, path) = (s("chat"), std::path::PathBuf::from(s("path")));
                        let picked = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
                        let (name, conflict) = match s("mode").as_str() {
                            "replace" => (picked.clone(), Conflict::Replace),
                            "copy" => {
                                // The first free "name (n).ext"; past 500 tries
                                // OneDrive names the copy.
                                let mut taken = std::collections::HashSet::new();
                                let mut name = picked.clone();
                                let mut free = false;
                                while taken.len() < 500 {
                                    if !chat_file_exists(&client, &name).await? { free = true; break; }
                                    taken.insert(name.clone());
                                    name = copy_name(&picked, |n| taken.contains(n));
                                }
                                if free { (name, Conflict::Fail) } else { (picked.clone(), Conflict::Rename) }
                            }
                            _ => (picked.clone(), Conflict::Fail),
                        };
                        match upload_as(&client, &chat, &path, Some(&name), conflict).await {
                            Ok(record) => {
                                api::files::send_with_files(&client, &chat, "", vec![record]).await?;
                                json!({ "chat": chat, "sent": name })
                            }
                            Err(e) if api::personal_files::is_name_taken(&e) => {
                                json!({ "chat": chat, "conflict": picked, "path": s("path") })
                            }
                            Err(e) if api::personal_files::is_storage_full(&e) => {
                                json!({ "chat": chat, "storage_full": true })
                            }
                            Err(e) => return Err(e),
                        }
                    }
                    // The compose box attached a file whose name your chat
                    // files already hold: Teams free uploads a copy ("name
                    // 1.ext", the chip's name) and offers Reshare older
                    // file instead (2026-11-29, TASK-0394).
                    "personal_compose_conflict" => {
                        let path = s("path");
                        let name = std::path::Path::new(&path).file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
                        anyhow::ensure!(!name.is_empty(), "File has no name");
                        match api::personal_files::older_chat_file(&client, &name).await? {
                            Some(older) => {
                                let copy = api::personal_files::upload_copy_name(&client, &name).await?;
                                json!({ "chat": s("chat"), "path": path, "copy": copy, "older": older })
                            }
                            None => json!({ "chat": s("chat"), "path": path }),
                        }
                    }
                    // Its Upload ▸ Attach cloud files: the picked files go
                    // to the chat at once.
                    "personal_tab_cloud" => {
                        let chat = s("chat");
                        let mut records = Vec::new();
                        for f in args["files"].as_array().into_iter().flatten() {
                            records.push(api::personal_files::cloud_record_as(&client, f["drive_id"].as_str().unwrap_or_default(), f["id"].as_str().unwrap_or_default(), true).await?);
                        }
                        anyhow::ensure!(!records.is_empty(), "No file picked");
                        let n = records.len();
                        api::files::send_with_files(&client, &chat, "", records).await?;
                        json!({ "chat": chat, "sent": n })
                    }
                    "personal_photos" | "personal_photos_new" => {
                        let base = args["base"].as_u64().unwrap_or(0) as u32;
                        let (photos, more) = api::personal_files::chat_photos(&client, &s("chat"), base, 5).await?;
                        json!({ "chat": s("chat"), "base": base, "photos": photos, "more": more })
                    }
                    "personal_thumb" | "personal_full" => {
                        let url = s("url");
                        let thumb = s("thumb") == "1";
                        let id = api::personal_files::ams_object_id(&url).context("Not a media store picture")?;
                        let img = api::messages::InlineImage {
                            id: if thumb { format!("{id}-thumb") } else { id },
                            url: if thumb { api::personal_files::thumb_url(&url) } else { url.clone() },
                            width: 0, height: 0, local_path: String::new(),
                        };
                        let path = cached_image(&client, &img).await?;
                        json!({ "url": url, "thumb": thumb, "path": format!("file://{}", path.display()) })
                    }
                    "personal_picker" => json!({ "place": s("place"), "folder": s("folder"),
                        "items": api::personal_files::picker_list(&client, &s("place"), &s("folder"), &s("drive")).await? }),
                    "card_item" => {
                        let found = api::drive::item_by_url(&client, &s("url")).await?;
                        let same = |i: &api::drive::DriveItem| i.id == found.id || i.web_url.eq_ignore_ascii_case(&found.web_url);
                        let favorite = api::drive::favorites(&client).await.map(|l| l.iter().any(same)).unwrap_or(false);
                        json!({ "url": s("url"), "item": found, "favorite": favorite })
                    }
                    "card_favorite" => {
                        let on = args["on"].as_bool().unwrap_or(true);
                        api::drive::set_favorite_by_url(&client, &s("site"), &s("url"), on).await?;
                        json!({ "url": s("url"), "name": s("name"), "on": on })
                    }
                    // The compose card's Link settings, applied: the chosen
                    // link made now (in a chat, "People currently in this
                    // chat" names its members), as OneDrive's Link settings
                    // does for Teams.
                    "attach_link" => {
                        let r = api::sharing::ItemRef { site: s("site"), list: s("list"), item: s("item") };
                        let scope = args["scope"].as_i64().unwrap_or(4);
                        let people: Vec<serde_json::Value> = if scope == 4 {
                            api::cloud_attach::chat_people(&client, &s("chat_id")).await.iter().map(|(e, n, o)| api::sharing::picker_entry(e, n, o)).collect()
                        } else {
                            Vec::new()
                        };
                        let body = api::sharing::compose_link_body(scope, args["edit"].as_bool().unwrap_or(true), &s("expiration"), &s("password"), &people);
                        let (url, share_id) = api::sharing::create_link_for(&r, &body).await?;
                        json!({ "url": url, "share_id": share_id, "scope": api::cloud_attach::permission_scope(scope) })
                    }
                    "attach_prepare" => {
                        let f = api::cloud_attach::prepare(&client, &item).await?;
                        // Teams free's chip has no preview.
                        if client.is_personal() {
                            return Ok(json!({ "file": f, "thumbnail": "" }));
                        }
                        let pic = api::drive::DriveItem { id: f.item_id.clone(), drive_id: f.drive_id.clone(), ..Default::default() };
                        // A file linked in the message: whether the chat's
                        // people can open it (Teams' banner, TASK-0639).
                        let check = s("check_chat");
                        let (thumb, access) = tokio::join!(
                            api::drive::thumbnail_sized(&client, &pic, "c960x540"),
                            async {
                                if check.is_empty() {
                                    return None;
                                }
                                api::cloud_attach::chat_access(&client, &check, &f).await.ok()
                            }
                        );
                        let thumb = thumb.ok().flatten();
                        json!({ "file": f, "thumbnail": thumb.map(|p| format!("file://{}", p.display())).unwrap_or_default(), "access": access })
                    }
                    "picker_search" => json!({ "query": s("query"), "all": args["all"].as_bool().unwrap_or(false), "dates": s("dates"),
                        "people": args["people"].clone(),
                        "items": api::drive::search_folders(&client, &s("query"), args["all"].as_bool().unwrap_or(false), api::drive::date_filter_days(&s("dates")),
                            &args["people"].as_array().into_iter().flatten().filter_map(|p| p["name"].as_str().map(str::to_string)).collect::<Vec<_>>()).await? }),
                    // The picker search's Person filter: people as you type
                    // (Graph's people, your most relevant first when empty).
                    "picker_people" => json!({ "query": s("query"), "people": api::drive::people_search(&client, &s("query")).await? }),
                    // Search hits' Location picture (a site's logo, or the
                    // person whose OneDrive it is).
                    "location_picture" => {
                        let mut v = api::drive::location_picture(&client, &s("web"), s("kind") == "person", &s("author")).await?;
                        v["web"] = json!(s("web"));
                        v
                    }
                    "picker_new_folder" => json!(api::drive::new_folder(&client, &s("drive_id"), &s("item_id"), &s("name")).await?),
                    // The cloud file picker's command bar: Create a folder
                    // (with its colour) and Upload (files, or a folder and
                    // what is in it) into the folder shown.
                    "picker_create_folder" => {
                        let (d, i) = (s("drive_id"), s("item_id"));
                        let here = if i.is_empty() { api::drive::root(&client, &d).await? } else { api::drive::item(&client, &d, &i).await? };
                        let color = args["color"].as_u64().unwrap_or(0) as usize;
                        if color == 0 {
                            json!(api::drive::new_folder(&client, &d, &i, &s("name")).await?)
                        } else {
                            api::cloud_attach::create_folder(&here.web_url, &s("name"), color).await?;
                            json!({ "name": s("name") })
                        }
                    }
                    "picker_upload" => {
                        let (d, i) = (s("drive_id"), s("item_id"));
                        let mut n = 0;
                        for p in args["paths"].as_array().into_iter().flatten().filter_map(|p| p.as_str()) {
                            let p = crate::link_gate::file_url_to_path(p);
                            if p.is_dir() {
                                n += upload_tree(&client, &d, &i, &p).await?;
                            } else {
                                api::drive::upload(&client, &d, &i, &p).await?;
                                n += 1;
                            }
                        }
                        json!({ "uploaded": n })
                    }
                    "folders" => {
                        let (d, i) = (s("drive_id"), s("item_id"));
                        let (here, items, rows) = tokio::join!(
                            async {
                                if i.is_empty() {
                                    api::drive::root(&client, &d).await
                                } else {
                                    api::drive::item(&client, &d, &i).await
                                }
                            },
                            api::drive::children(&client, &d, &i),
                            api::list_rows::for_folder(&client, &d, &i)
                        );
                        // Dates, sharing and Activity as Teams' lists show
                        // them (SharePoint's rows; Graph's times otherwise).
                        let rows = rows.unwrap_or_else(|e| {
                            tracing::warn!("picker rows: {e:#}");
                            Default::default()
                        });
                        let now = teams_cli::clock::local_now();
                        let items: Vec<serde_json::Value> = items?
                            .iter()
                            .map(|it| api::list_rows::decorate(it, rows.get(&it.sp_item.to_ascii_lowercase()), &now))
                            .collect();
                        json!({ "drive_id": d, "item_id": i, "here": here?, "items": items })
                    }
                    other => anyhow::bail!("unknown drive action {other}"),
                })
            }
            .await;
            let rows = result.as_ref().map_or(0, |v| {
                v.as_array()
                    .or_else(|| v["items"].as_array())
                    .or_else(|| v["rows"].as_array())
                    .map_or(0, Vec::len)
            });
            api::drive_speed::timing(&format!("action:{kind}"), started, rows);
            // Whatever changes files drops the kept listings, so the list
            // that reloads after it shows the change.
            const READS: &[&str] = &[
                "libraries", "quick_access", "open_app", "preview", "zip", "thumb", "versions",
                "details", "detail", "comments", "folder_details", "playlists", "picker_place",
                "attach_suggest", "attach_recent", "attach_place", "personal_files",
                "personal_photos", "personal_photos_new", "personal_thumb", "personal_full",
                "personal_picker", "card_item", "attach_prepare", "picker_search", "picker_people",
                "location_picture", "folders", "chat_shared",
            ];
            if !READS.contains(&kind.as_str()) {
                forget_kept_listings();
            }
            // The picker's listing is kept (not a channel's place, which
            // opens its folder next); what was shown from it stays when the
            // answer lists the same files, or fails.
            if let (Some(k), Ok(v)) = (&picker_key, &result)
                && v.get("folder").is_none()
            {
                kept_put(picker_kept(), "p", picker_epoch, k, &v.to_string());
            }
            let unchanged = picker_shown.as_deref().is_some_and(|t| match &result {
                Ok(v) => {
                    !picker_from_disk
                        && serde_json::from_str::<serde_json::Value>(t).is_ok_and(|k| {
                            api::drive_speed::signature(&k) == api::drive_speed::signature(v)
                        })
                }
                Err(_) => true,
            });
            if unchanged {
                return;
            }
            let (value, error) = match result {
                Ok(v) => (v.to_string(), String::new()),
                Err(e) => {
                    tracing::warn!("drive {op}: {}", short_error(&e));
                    (String::new(), short_error(&e))
                }
            };
            // identity_mask: chat_shared's people masked in its op (shared_items)
            let _ = qt.queue(move |mut this| this.as_mut().drive_action_done(QString::from(op.as_str()), QString::from(value.as_str()), QString::from(error.as_str())));
        });
    }

    pub fn downloads_action(mut self: Pin<&mut Self>, action: &QString, path: &QString) {
        let (action, path) = (action.to_string(), path.to_string());
        let open = |p: &std::path::Path| {
            let _ = open_with("xdg-open", p);
        };
        // Open containing folder with the file selected (the desktop's file
        // manager, org.freedesktop.FileManager1), else just the folder. On
        // the engine's runtime: starting the file manager can take a while
        // (review H-4: this was a blocking gdbus call on the GUI thread).
        let reveal = |p: &std::path::Path| {
            let p = p.to_path_buf();
            runtime().spawn(async move {
                if !reveal_in_file_manager(&p).await
                    && let Some(d) = p.parent()
                {
                    let _ = open_with("xdg-open", d);
                }
            });
        };
        match action.as_str() {
            "open" => {
                if api::downloads::list()
                    .iter()
                    .any(|d| d.download.path == path && d.exists)
                {
                    open(std::path::Path::new(&path));
                }
            }
            "folder" => {
                if path.is_empty() {
                    if let Some(d) = download_dir() {
                        open(&d);
                    }
                } else if api::downloads::list()
                    .iter()
                    .any(|d| d.download.path == path)
                {
                    reveal(std::path::Path::new(&path));
                }
            }
            "delete" => {
                if let Err(e) = api::downloads::delete_file(&path) {
                    tracing::warn!("delete download: {}", short_error(&e));
                }
            }
            "clear" => {
                if let Err(e) = api::downloads::clear() {
                    tracing::warn!("clear downloads: {}", short_error(&e));
                }
            }
            _ => {}
        }
        let v = json!(api::downloads::list());
        self.as_mut()
            .set_downloads_json(QString::from(v.to_string().as_str()));
    }

    pub fn open_file(self: Pin<&mut Self>, url: &QString, name: &QString, item_json: &QString) {
        let (url, name) = (url.to_string(), name.to_string());
        let item: Option<api::drive::DriveItem> = serde_json::from_str(&item_json.to_string())
            .ok()
            .filter(|i: &api::drive::DriveItem| !i.id.is_empty());
        // Unset: Teams' default choice, Teams. Teams for personal use has
        // no Teams choice (Settings ▸ Files and links offers Browser), so a
        // personal account's Teams choice opens in the browser.
        let personal = with_core(|b| *b.personal_account()).unwrap_or(false);
        let choice = load_settings()
            .get("fileOpenIn")
            .and_then(|v| v.as_str())
            .filter(|v| !v.is_empty())
            .unwrap_or("teams")
            .to_string();
        let choice = if personal && choice == "teams" {
            "web".to_string()
        } else {
            choice
        };
        // Teams' "Teams" choice: Office for the web inside OST.
        if choice == "teams" && api::office_open::app_for(&name).is_some() {
            let (u, n, j) = (
                QString::from(url.as_str()),
                QString::from(name.as_str()),
                item_json.clone(),
            );
            with_core(|b| b.open_in_teams_requested(u, n, j));
            return;
        }
        let desktop = choice == "desktop";
        if !(desktop && is_office_file(&name) && office_app().is_some()) {
            if browser_file_link(&url) {
                open_web_address(&url);
            } else {
                tracing::info!("open file: {}", crate::link_gate::refusal_note(&url));
            }
            return;
        }
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let item = match item {
                    Some(i) => i,
                    None => api::drive::item_by_url(&client, &url).await?,
                };
                // The file the link really names must be an Office file
                // too (the name checked above is the message's).
                api::drive::local_copy_if(&client, &item, desktop_office_file).await
            }
            .await;
            match result {
                Ok(path) => {
                    let _ = open_with("xdg-open", &path);
                    // (Its app edits a copy on this device: TASK-0998.)
                    let msg = tr("You're editing a copy. Changes you save don't go to Teams.");
                    let _ = qt.queue(move |_| {
                        with_core(|b| b.toast(&msg, "success"));
                    });
                }
                Err(e) => {
                    let msg = tr("%1 didn't open: %2")
                        .replace("%1", &name)
                        .replace("%2", &short_error(&e));
                    let _ = qt.queue(move |_| {
                        with_core(|b| b.toast(&msg, "error"));
                    });
                }
            }
        });
    }

    pub fn download_location(self: Pin<&mut Self>) -> QString {
        QString::from(
            download_dir()
                .map(|d| d.display().to_string())
                .unwrap_or_default()
                .as_str(),
        )
    }

    pub fn download_file(mut self: Pin<&mut Self>, file_json: &QString) {
        let Ok(file) = serde_json::from_str::<api::files::FileAttachment>(&file_json.to_string())
        else {
            return;
        };
        if ask_where_to_save() {
            let name = file.name.clone();
            self.as_mut().ask_save(PendingSave::File(file), &name);
            return;
        }
        let Some(dir) = download_dir() else { return };
        self.as_mut().run_file_download(file, dir, None);
    }

    pub(super) fn run_file_download(
        self: Pin<&mut Self>,
        file: api::files::FileAttachment,
        dir: std::path::PathBuf,
        target: Option<std::path::PathBuf>,
    ) {
        core_status(QString::from(
            teams_cli::i18n::tr_id("Downloading...", "files:k9b1qlyvw").as_str(),
        ));
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let result = async {
                let client = TeamsClient::new().await?;
                let saved = api::files::download(&client, &file, &dir).await?;
                anyhow::Ok(place_download(saved, target.as_deref()))
            }
            .await;
            let msg = match result {
                Ok(path) => {
                    tracing::info!(kind = %path.extension().and_then(|e| e.to_str()).unwrap_or(""), "file downloaded");
                    file_downloaded(false)
                }
                Err(e) => short_error(&e),
            };
            let _ = qt.queue(move |_| core_status(QString::from(msg.as_str())));
        });
    }

    pub fn share_action(
        self: Pin<&mut Self>,
        op: &QString,
        item_json: &QString,
        args_json: &QString,
    ) {
        let op = op.to_string();
        let item: api::sharing::ItemRef =
            serde_json::from_str(&item_json.to_string()).unwrap_or_default();
        let args: serde_json::Value =
            serde_json::from_str(&args_json.to_string()).unwrap_or(json!({}));
        let group_chats = group_chat_ids(&chat::chats_json().to_string());
        // A file's sharing information (Copy link's first step), fetched
        // ahead when its menu opens ("prefetch_info") and kept a minute, so
        // Copy link is one round trip (TASK-0511). No link is made ahead.
        let share_kind = op.rsplit(':').next().unwrap_or_default().to_string();
        let info_key = json!([my_mri(), item.site, item.list, item.item]).to_string();
        // (The lock is let go before the answer: the dialog asks for the
        // link from inside it.)
        let cached = if matches!(share_kind.as_str(), "info" | "prefetch_info") {
            share_info_kept().lock().unwrap().get(&info_key)
        } else {
            None
        };
        if let Some((text, age)) = cached
            && age < SHARE_INFO_FOR
        {
            if share_kind == "info" {
                self.share_done(
                    QString::from(op.as_str()),
                    QString::from(text.as_str()),
                    QString::default(),
                );
            }
            return;
        }
        let info_epoch = share_info_kept().lock().unwrap().epoch();
        let qt = self.qt_thread();
        runtime().spawn(async move {
            let s = |k: &str| args[k].as_str().unwrap_or_default().to_string();
            let started = std::time::Instant::now();
            let result: anyhow::Result<serde_json::Value> = async {
                // "sf:<op>" / "fw:<op>": the same op for Share this file and
                // Forward (each dialog takes only its own replies).
                Ok(match op.rsplit(':').next().unwrap_or_default() {
                    "info" | "prefetch_info" => {
                        let mut info = api::sharing::info(&item).await?;
                        if let Ok(client) = TeamsClient::new().await {
                            api::sharing::with_object_ids(&client, &mut info).await;
                        }
                        json!(info)
                    }
                    "people" => json!({ "query": s("query"), "people": api::sharing::search_people(&item.site, &s("query")).await? }),
                    "send" => {
                        let people = args["people"].as_array().cloned().unwrap_or_default();
                        api::sharing::send(&item, &people, args["edit"].as_bool().unwrap_or(true), &s("message")).await?;
                        json!(null)
                    }
                    "link" | "copy" => {
                        // Copy link's Settings: "People you choose" names them.
                        let people = args["people"].as_array().cloned().unwrap_or_default();
                        let body = api::sharing::link_body(args["scope"].as_i64().unwrap_or(1), args["edit"].as_bool().unwrap_or(false), &s("expiration"), &s("password"), &people);
                        let (url, share_id) = api::sharing::create_link_for(&item, &body).await?;
                        json!({ "url": url, "share_id": share_id })
                    }
                    "recipients" => {
                        let oid = TeamsClient::new().await.ok().and_then(|c| c.object_id()).unwrap_or_default();
                        json!({ "query": s("query"), "items": api::search::recipients(&s("query"), &oid).await? })
                    }
                    "access" => {
                        let upns: Vec<String> = args["upns"].as_array().into_iter().flatten().filter_map(|u| u.as_str().map(str::to_string)).collect();
                        json!(api::sharing::check_access(&item, &upns).await?.into_iter().map(|(u, ok)| json!({ "upn": u, "ok": ok })).collect::<Vec<_>>())
                    }
                    "post" => {
                        let client = TeamsClient::new().await?;
                        let targets = args["targets"].as_array().cloned().unwrap_or_default();
                        // (picked_conversation takes a chat over everyone else picked.)
                        if files_logic::share_targets_refused(&targets) {
                            anyhow::bail!(tr("A chat or channel can only be shared to by itself"));
                        }
                        let chat = picked_conversation(&client, &targets, &group_chats).await?;
                        let f = &args["file"];
                        let fs = |k: &str| f[k].as_str().unwrap_or_default().to_string();
                        let record = api::files::shared_record(&fs("name"), &item.item, &fs("object_url"), &item.site, &fs("share_url"), &fs("share_id"));
                        // The note as the share dialog's editor wrote it (Format), else plain.
                        let note_html = s("note_html");
                        if note_html.trim().is_empty() {
                            api::files::send_with_files(&client, &chat, &s("note"), vec![record]).await?;
                        } else {
                            let (html, _) = api::messages::teams_html_with_media(&note_html, &[]);
                            api::files::send_html_with_files(&client, &chat, &html, vec![record]).await?;
                        }
                        json!({ "chat": chat })
                    }
                    "role" => {
                        api::sharing::set_role(&item, &s("login"), args["role"].as_i64().unwrap_or(0)).await?;
                        json!(null)
                    }
                    "stop" => {
                        api::sharing::stop_sharing(&item).await?;
                        json!(null)
                    }
                    "unlink" => {
                        api::sharing::delete_link(&item, args["kind"].as_i64().unwrap_or_default(), &s("share_id")).await?;
                        json!(null)
                    }
                    other => anyhow::bail!("unknown share action {other}"),
                })
            }
            .await;
            let share_op = op.rsplit(':').next().unwrap_or_default();
            api::drive_speed::timing(&format!("share:{share_op}"), started, usize::from(result.is_ok()));
            // (Sharing shows in the lists' Sharing column.)
            if !matches!(share_op, "info" | "prefetch_info" | "people" | "recipients" | "access" | "frpeople") {
                forget_kept_listings();
            }
            if matches!(share_op, "info" | "prefetch_info")
                && let Ok(v) = &result
            {
                share_info_kept().lock().unwrap().put_since(info_epoch, &info_key, &v.to_string());
            }
            // (A prefetch answers no one.)
            if share_op == "prefetch_info" {
                return;
            }
            let (value, error) = match result {
                Ok(v) => (v.to_string(), String::new()),
                Err(e) => {
                    tracing::warn!("share {op}: {}", short_error(&e));
                    (String::new(), short_error(&e))
                }
            };
            let _ = qt.queue(move |mut this| this.as_mut().share_done(QString::from(op.as_str()), QString::from(value.as_str()), QString::from(error.as_str())));
        });
    }
}
