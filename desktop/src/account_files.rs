// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Account content OST keeps on this device that can't be fetched again
//! (a clip's recordings, pasted pictures): each profile's own folder,
//! owner-only, under `<cache>/ost/accounts` (`private_fs::account_dir`).
//! Its files go once their message has gone (the outbox), the whole folder
//! at sign-out, and what nothing names any more at start. Earlier versions
//! kept them in folders every profile shared (`~/.cache/ost/recordings`,
//! `~/.cache/ost/pasted`): those are cleaned up once per version, only of
//! names OST made itself, old enough and named by no profile's draft or
//! outbox (TASK-0995/0996).

use std::path::{Path, PathBuf};
use std::time::Duration;
use teams_cli::private_fs;

/// Earlier versions' leftovers younger than this stay. An OST of an
/// earlier version may still be running in another profile after an
/// update (until that profile quits): its box can hold a recording or a
/// pasted picture that no draft names yet, in the shared folders, for as
/// long as it runs.
const LEGACY_MIN_AGE: Duration = Duration::from_secs(7 * 24 * 3600);
/// This profile's own files that nothing names are left this long (a
/// second start racing a quit).
const OWN_MIN_AGE: Duration = Duration::from_secs(3600);
/// The state file that says which version found the old folders gone.
const CLEANUP_MARK: &str = "account-files-cleanup";

/// A clip recorder's file: `recording-<ms>.mp4`, `frame-<ms>-<n>.jpg` or
/// `clip-<ms>.mp4` (VideoClipRecorder.qml, render_clip).
pub(crate) fn recorder_name(n: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if let Some(ms) = n
        .strip_prefix("recording-")
        .and_then(|r| r.strip_suffix(".mp4"))
    {
        return digits(ms);
    }
    if let Some(ms) = n.strip_prefix("clip-").and_then(|r| r.strip_suffix(".mp4")) {
        return digits(ms);
    }
    n.strip_prefix("frame-")
        .and_then(|r| r.strip_suffix(".jpg"))
        .and_then(|r| r.split_once('-'))
        .is_some_and(|(ms, i)| digits(ms) && digits(i))
}

/// A pasted (or Attach media) picture's file: `<uuid>.<picture type>`
/// (paste_compose_picture, compose_picture_copy).
pub(crate) fn pasted_name(n: &str) -> bool {
    let Some((stem, ext)) = n.rsplit_once('.') else {
        return false;
    };
    ["png", "jpg", "jpeg", "gif", "bmp", "webp"].contains(&ext)
        && uuid::Uuid::parse_str(stem).is_ok_and(|u| u.hyphenated().to_string() == stem)
}

/// A new owner-only `<uuid>.png` in `dir` (a pasted pictures folder),
/// made before Qt writes the picture over it, keeping its rights
/// (`new_picture_path`): a captioned sticker, a banner or a custom emoji.
pub(crate) fn new_picture_in(dir: &Path) -> std::io::Result<PathBuf> {
    let name = format!("{}.png", uuid::Uuid::new_v4());
    private_fs::create_private_file(dir, &name)?;
    Ok(dir.join(name))
}

/// What the state files `files` (drafts, outboxes) say, as one text a
/// file's name is looked for in: None when one exists and can't be read
/// (then nothing is deleted).
fn state_text(files: &[PathBuf]) -> Option<String> {
    let mut text = String::new();
    for f in files {
        match std::fs::read(f) {
            Ok(b) => text.push_str(&String::from_utf8_lossy(&b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                tracing::warn!("account files clean-up skipped: a state file can't be read ({e})");
                return None;
            }
        }
    }
    Some(text)
}

/// Every profile's drafts and outbox in the state folder `state`.
fn all_profiles_state(state: &Path) -> Option<Vec<PathBuf>> {
    let entries = match std::fs::read_dir(state) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Vec::new()),
        Err(_) => return None,
    };
    Some(
        entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                    (n.starts_with("drafts") || n.starts_with("outbox")) && n.ends_with(".json")
                })
            })
            .collect(),
    )
}

/// Sweep `dir` of the names `ours` picks that `text` doesn't name and that
/// are at least `age` old. How many went.
fn sweep(dir: &Path, ours: fn(&str) -> bool, text: &str, age: Duration) -> usize {
    let keep = |p: &Path| {
        p.file_name()
            .and_then(|n| n.to_str())
            .is_none_or(|n| text.contains(n))
    };
    private_fs::sweep_files(dir, &ours, &keep, age)
}

/// At start: this profile's own recordings and pasted pictures that no
/// draft or outbox entry of its names (a box held them when OST quit),
/// and earlier versions' leftovers in the shared folders, at every start
/// until those folders are gone. `state`: the state folder; `own`: this profile's drafts and
/// outbox files; `cache`: `<cache>`; `root`: this profile's
/// `<cache>/ost/accounts/<profile>`. Counts are logged, never names.
pub(crate) fn clean_up_at_start(
    state: &Path,
    own: &[PathBuf],
    cache: &Path,
    root: &Path,
    version: &str,
    downloads: Option<&Path>,
) -> usize {
    // Copies earlier versions handed to an app (documents opened in it,
    // calendar attachments): all moved to Downloads, never deleted
    // (TASK-0998). How many were.
    let moved = downloads.map_or(0, |d| {
        COPY_FOLDERS
            .iter()
            .map(|k| move_old_copies(&cache.join("ost").join(k), &d.join(EDITED_COPIES)))
            .sum()
    });
    // (What a sign-out's deleting left when OST quit before it was done.)
    for d in [cache.join("ost"), cache.join("ost").join("accounts")] {
        remove_gone(&d);
    }
    if let Some(text) = state_text(own) {
        let gone = sweep(&root.join("recordings"), recorder_name, &text, OWN_MIN_AGE)
            + sweep(&root.join("pasted"), pasted_name, &text, OWN_MIN_AGE);
        if gone > 0 {
            tracing::info!("account files: {gone} left by a box removed");
        }
    }
    // (At every start until the old folders are gone: what was too young
    // on the day of the update is looked at again.)
    let mark = state.join(CLEANUP_MARK);
    if std::fs::read_to_string(&mark).is_ok_and(|v| v.trim() == version) {
        return moved;
    }
    let Some(text) = all_profiles_state(state).and_then(|f| state_text(&f)) else {
        return moved;
    };
    let legacy = cache.join("ost");
    let (rec, pasted) = (legacy.join("recordings"), legacy.join("pasted"));
    let mut gone = sweep(&rec, recorder_name, &text, LEGACY_MIN_AGE)
        + sweep(&pasted, pasted_name, &text, LEGACY_MIN_AGE);
    // Folders only OST wrote in, everything in them its own: report
    // screenshots (feedback/<date>/...), Recognition photos. (Not copies
    // handed to an app, open/ and attachments/: someone may have edited
    // and saved one there, and earlier versions didn't record what they
    // wrote. They are moved, above.)
    let trees = [("feedback", 1), ("capture", 0)];
    for (name, depth) in trees {
        gone += sweep_tree(&legacy.join(name), depth, LEGACY_MIN_AGE);
    }
    // And the pictures they drew in Qt's shared cache (stickers, banners,
    // custom emoji), on the same terms.
    let qt = cache.join(QT_CACHE_DIR);
    gone += sweep(&qt, qt_cache_name, &text, LEGACY_MIN_AGE);
    // (Empty now: the folder goes too; with anything left in it, it stays.)
    let all: Vec<PathBuf> = [rec, pasted]
        .into_iter()
        .chain(trees.iter().map(|(n, _)| legacy.join(n)))
        .collect();
    for d in &all {
        if std::fs::symlink_metadata(d).is_ok_and(|m| m.file_type().is_dir()) {
            let _ = std::fs::remove_dir(d);
        }
    }
    if gone > 0 {
        tracing::info!("account files: {gone} left by earlier versions removed");
    }
    // All gone (nothing of theirs left): done for this version.
    if all.iter().all(|d| std::fs::symlink_metadata(d).is_err())
        && !has_qt_cache_files(&qt)
        && let Err(e) = private_fs::write_private(&mark, version.as_bytes())
    {
        tracing::warn!("account files clean-up not recorded: {e}");
    }
    moved
}

/// Whether `qt` (Qt's cache folder) still holds a picture an earlier
/// version drew.
fn has_qt_cache_files(qt: &Path) -> bool {
    std::fs::read_dir(qt).is_ok_and(|d| {
        d.flatten()
            .any(|e| e.file_name().to_str().is_some_and(qt_cache_name))
    })
}

/// The files at least `age` old in `dir`, a folder only OST writes in, and
/// in its folders `depth` levels down (emptied ones go too); links are
/// left alone, never followed. How many files went.
fn sweep_tree(dir: &Path, depth: u32, age: Duration) -> usize {
    let mut gone = private_fs::sweep_files(dir, &|_| true, &|_| false, age);
    if depth == 0 {
        return gone;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return gone;
    };
    for e in entries.flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            gone += sweep_tree(&e.path(), depth - 1, age);
            let _ = std::fs::remove_dir(e.path());
        }
    }
    gone
}

/// Sign out: this profile's folders of account files go, all of it
/// (never following a link in them): the cache's and the runtime
/// folder's (a voicemail played). Documents opened in an app and saved
/// there since are moved to `downloads` first (a folder of their own);
/// what can't be moved is set aside, never deleted ([`Rescue`]).
pub(crate) fn remove_at_sign_out(downloads: Option<&Path>) -> Rescue {
    remove_account_root(
        private_fs::account_root(),
        private_fs::account_runtime_root(),
        downloads,
    )
}

/// What [`remove_at_sign_out`] did with documents edited in their app.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Rescue {
    /// How many were moved to Downloads' [`EDITED_COPIES`].
    pub moved: usize,
    /// Where those that couldn't be moved are (no Downloads folder, a
    /// full or read-only disk, a folder that couldn't be read): their
    /// folders set aside beside the account's, which the start clean-up
    /// and later sign-outs never take; or, when even that failed, the
    /// account's own folder, left with them in it.
    pub kept_in: Option<PathBuf>,
}

/// The folders of copies handed to an app to open, where someone may
/// have saved their own changes: documents opened in their app
/// (`open/<item>/<name>`) and calendar attachments (`attachments/<name>`).
const COPY_FOLDERS: [&str; 2] = ["open", "attachments"];

/// The name a folder of edited copies set aside at a sign-out starts with.
const KEPT_PREFIX: &str = "kept-";

/// [`remove_at_sign_out`] for the account folder `root` and the runtime
/// one `runtime`.
fn remove_account_root(
    root: Option<PathBuf>,
    runtime: Option<PathBuf>,
    downloads: Option<&Path>,
) -> Rescue {
    let mut rescue = Rescue::default();
    let mut wipe_root = true;
    if let Some(r) = &root {
        let to = downloads.map(|d| d.join(EDITED_COPIES));
        let mut stuck = false;
        for kind in COPY_FOLDERS {
            let (moved, left) = rescue_edited_copies(&r.join(kind), to.as_deref());
            rescue.moved += moved;
            stuck |= left;
        }
        if stuck {
            rescue.kept_in = set_aside(r);
            if rescue.kept_in.is_none() {
                // (Not even that: the copies' folders stay where they
                // are, everything else of the account goes.)
                keep_only_copies(r);
                rescue.kept_in = Some(r.clone());
                wipe_root = false;
            }
            tracing::warn!("account files: edited copies kept on the device, not moved");
        }
    }
    let roots = [root.filter(|_| wipe_root), runtime];
    for root in roots.into_iter().flatten() {
        remove_soon(&root);
    }
    if rescue.moved > 0 {
        tracing::info!(
            "account files: {} edited copies moved to Downloads",
            rescue.moved
        );
    }
    rescue
}

/// The folder in Downloads that documents edited in their app are moved
/// to when their account's files go.
pub(crate) const EDITED_COPIES: &str = "OST edited copies";

/// The state file that keeps what a sign-out did with edited documents
/// until the next start: OST quits or restarts in the same turn as the
/// sign-out, so a notice shown then would never be seen (TASK-0998).
const SIGN_OUT_NOTICES: &str = "sign-out-notices.json";

/// Where a sign-out put the documents edited after they were opened in
/// their app.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum SignOutNotice {
    /// Moved to this folder (Downloads' [`EDITED_COPIES`]).
    Moved(PathBuf),
    /// Kept in this owner-only `kept-<id>` folder: they couldn't be moved.
    Kept(PathBuf),
}

/// The notices kept in `path` (none when it's missing or unreadable).
fn read_sign_out_notices(path: &Path) -> Vec<SignOutNotice> {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Keeps `notice` in the state folder `state` (an owner-only file), after
/// those not shown yet, for the next start of any profile.
pub(crate) fn keep_sign_out_notice(state: &Path, notice: SignOutNotice) {
    let path = state.join(SIGN_OUT_NOTICES);
    let mut all = read_sign_out_notices(&path);
    if !all.contains(&notice) {
        all.push(notice);
    }
    let written = serde_json::to_vec(&all)
        .map_err(std::io::Error::other)
        .and_then(|b| private_fs::write_private(&path, &b));
    if let Err(e) = written {
        tracing::warn!("sign-out notice not kept: {e}");
    }
}

/// The notices sign-outs kept since they were last shown; the file goes
/// as they're read, so each is shown once.
pub(crate) fn take_sign_out_notices(state: &Path) -> Vec<SignOutNotice> {
    let path = state.join(SIGN_OUT_NOTICES);
    let all = read_sign_out_notices(&path);
    private_fs::remove_file_inside(state, &path);
    all
}

/// The folder in Downloads a clip's recording is moved to when its message
/// couldn't be scheduled and no box took the clip back.
pub(crate) const UNSENT_CLIPS: &str = "OST unsent clips";

/// An app's lock file beside a document it has open (LibreOffice's
/// `.~lock.<name>#`, Microsoft Office's `~$<name>`): never a document.
fn app_lock_file(name: &str) -> bool {
    (name.starts_with(".~lock.") && name.ends_with('#')) || name.starts_with("~$")
}

/// Copies handed to an app in `dir` (and the folders in it) that were
/// changed since OST wrote them (saved from that app), or that OST has no
/// record of: moved into `to` (None: there's no Downloads folder),
/// owner-only, under a free name, so nothing typed there is lost with the
/// account's folder. Unchanged copies, OST's records and part files, an
/// app's lock files and links stay where they are. How many moved, and
/// whether any changed copy is left (one that couldn't be moved, or a
/// folder that couldn't be read).
fn rescue_edited_copies(dir: &Path, to: Option<&Path>) -> (usize, bool) {
    match std::fs::symlink_metadata(dir) {
        Ok(m) if m.file_type().is_dir() => {}
        Ok(_) => return (0, false),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (0, false),
        Err(_) => return (0, true),
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (0, true);
    };
    let (mut moved, mut left) = (0, false);
    for e in entries {
        let Ok(e) = e else {
            left = true;
            continue;
        };
        let Ok(t) = e.file_type() else {
            left = true;
            continue;
        };
        let name = e.file_name().to_string_lossy().into_owned();
        if t.is_dir() {
            let (m, l) = rescue_edited_copies(&e.path(), to);
            moved += m;
            left |= l;
            continue;
        }
        if !t.is_file()
            || teams_cli::api::drive::is_copies_record(&name)
            || (name.starts_with(".ost-") && name.ends_with(".part"))
            || app_lock_file(&name)
            || teams_cli::api::drive::copy_is_unchanged(dir, &name)
        {
            continue;
        }
        match to.map(|to| move_into(&e.path(), to, &name)) {
            Some(Ok(())) => moved += 1,
            Some(Err(e)) => {
                tracing::warn!("an edited copy couldn't be moved: {e}");
                left = true;
            }
            None => left = true,
        }
    }
    (moved, left)
}

/// The copies' folders of the account folder `root` ([`COPY_FOLDERS`]),
/// moved into a new owner-only folder beside it (`kept-<id>`), out of the
/// sign-out's way: its path. None when that failed (then any of them
/// still in `root` is there).
fn set_aside(root: &Path) -> Option<PathBuf> {
    let kept = new_kept_folder(root)?;
    let mut all = true;
    for kind in COPY_FOLDERS {
        let from = root.join(kind);
        // (Only a folder that surely isn't there, or isn't a folder, is
        // passed over: one that can't even be looked at may hold copies.)
        let moved = match std::fs::symlink_metadata(&from) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Ok(m) if !m.file_type().is_dir() => Ok(()),
            Ok(_) => std::fs::rename(&from, kept.join(kind)),
            Err(e) => Err(e),
        };
        if let Err(e) = moved {
            tracing::warn!("edited copies not set aside: {e}");
            all = false;
        }
    }
    all.then_some(kept)
}

/// A new owner-only folder beside the account folder `root`
/// (`kept-<id>`), which the start clean-up and later sign-outs never take:
/// for what couldn't be moved to Downloads and mustn't be lost.
fn new_kept_folder(root: &Path) -> Option<PathBuf> {
    let kept = root
        .parent()?
        .join(format!("{KEPT_PREFIX}{}", uuid::Uuid::new_v4().simple()));
    match private_fs::create_private_dir(&kept) {
        Ok(()) => Some(kept),
        Err(e) => {
            tracing::warn!("account files not set aside: {e}");
            None
        }
    }
}

/// Where [`keep_unsent`] put an unsent clip's files.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct UnsentKept {
    /// Downloads' [`UNSENT_CLIPS`], when any went there.
    pub downloads: Option<PathBuf>,
    /// The folder set aside beside the account's, when any went there.
    pub kept_in: Option<PathBuf>,
}

/// The files of a clip (`files`) whose message couldn't be scheduled and
/// that no box took back: moved into `downloads`' [`UNSENT_CLIPS`], or,
/// with no Downloads or when that fails, into a folder set aside beside
/// the account folder `root` ([`new_kept_folder`]); never left where the
/// start clean-up takes them.
pub(crate) fn keep_unsent(
    files: &[PathBuf],
    root: Option<&Path>,
    downloads: Option<&Path>,
) -> UnsentKept {
    let mut out = UnsentKept::default();
    let to = downloads.map(|d| d.join(UNSENT_CLIPS));
    let mut left = Vec::new();
    for f in files {
        let Some(name) = f.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !std::fs::symlink_metadata(f).is_ok_and(|m| m.file_type().is_file()) {
            continue;
        }
        match to.as_deref().map(|to| move_into(f, to, name)) {
            Some(Ok(())) => out.downloads.clone_from(&to),
            Some(Err(e)) => {
                tracing::warn!("an unsent clip's file couldn't be moved: {e}");
                left.push((f, name));
            }
            None => left.push((f, name)),
        }
    }
    if left.is_empty() {
        return out;
    }
    let Some(kept) = root.and_then(new_kept_folder) else {
        return out;
    };
    for (f, name) in left {
        match move_into(f, &kept, name) {
            Ok(()) => out.kept_in = Some(kept.clone()),
            Err(e) => tracing::warn!("an unsent clip's file couldn't be set aside: {e}"),
        }
    }
    if out.kept_in.is_none() {
        let _ = std::fs::remove_dir(&kept);
    }
    out
}

/// Everything in the account folder `root` but the copies' folders goes.
fn keep_only_copies(root: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for e in entries.flatten() {
        let name = e.file_name();
        if COPY_FOLDERS.iter().any(|k| name == *k) {
            continue;
        }
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            remove_soon(&e.path());
        } else {
            private_fs::remove_file_inside(root, &e.path());
        }
    }
}

/// Move the file `from` into the folder `to` (made owner-only when
/// missing) as `name`, or `name (2)`... when that's taken: renamed, or
/// copied and then removed across file systems. Never over a file.
pub(crate) fn move_into(from: &Path, to: &Path, name: &str) -> std::io::Result<()> {
    if std::fs::symlink_metadata(to).is_err() {
        private_fs::create_private_dir(to)?;
    }
    if !std::fs::symlink_metadata(to)?.file_type().is_dir() {
        return Err(std::io::Error::other("not a folder"));
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    for i in 1..1000 {
        let n = if i == 1 {
            name.to_string()
        } else {
            format!("{stem} ({i}){ext}")
        };
        let target = to.join(&n);
        // (Made first, empty and new, so nothing already there is ever
        // replaced; then the file takes its place.)
        match private_fs::create_private_file(to, &n) {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
        return match std::fs::rename(from, &target) {
            Ok(()) => Ok(()),
            Err(_) => std::fs::copy(from, &target)
                .and_then(|_| std::fs::remove_file(from))
                .inspect_err(|_| {
                    let _ = std::fs::remove_file(&target);
                }),
        };
    }
    Err(std::io::Error::other("no free name"))
}

/// Copies earlier versions handed to an app (`<cache>/ost/open/<item>/
/// <name>`, `<cache>/ost/attachments/<name>`), whose writes they didn't
/// record: every one is moved to `to` (Downloads' edited copies), never
/// deleted, since nothing can prove it was never edited (a folder's age
/// and a file's change time can't: Codex on #896). Emptied folders go. At
/// every start until the folder is gone. How many were moved.
pub(crate) fn move_old_copies(dir: &Path, to: &Path) -> usize {
    let moved = move_old_copies_in(dir, to);
    if moved > 0 {
        tracing::info!("earlier versions' copies: {moved} moved to Downloads");
    }
    moved
}

fn move_old_copies_in(dir: &Path, to: &Path) -> usize {
    let Ok(m) = std::fs::symlink_metadata(dir) else {
        return 0;
    };
    if !m.file_type().is_dir() {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut moved = 0;
    for f in entries.flatten() {
        let Some(name) = f.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let Ok(m) = f.path().symlink_metadata() else {
            continue;
        };
        if m.file_type().is_dir() {
            moved += move_old_copies_in(&f.path(), to);
            continue;
        }
        if !m.file_type().is_file()
            || (name.starts_with(".ost-") && name.ends_with(".part"))
            || app_lock_file(&name)
        {
            continue;
        }
        match move_into(&f.path(), to, &name) {
            Ok(()) => moved += 1,
            Err(e) => tracing::warn!("an earlier version's copy couldn't be moved: {e}"),
        }
    }
    let _ = std::fs::remove_dir(dir);
    moved
}

/// The name a folder being deleted gets beside its old place.
const GONE_PREFIX: &str = ".gone-";

/// Delete `dir` without making anyone wait for it: renamed beside itself
/// at once (`.gone-<id>`), then deleted on a thread of its own; one left
/// half-deleted by a quit goes at the next start ([`remove_gone`]). A
/// link is removed itself, never followed; when the rename fails it's
/// deleted here.
pub(crate) fn remove_soon(dir: &Path) -> Option<std::thread::JoinHandle<()>> {
    let m = std::fs::symlink_metadata(dir).ok()?;
    let parent = dir.parent()?;
    let aside = parent.join(format!("{GONE_PREFIX}{}", uuid::Uuid::new_v4().simple()));
    if m.file_type().is_symlink() || std::fs::rename(dir, &aside).is_err() {
        if let Err(e) = private_fs::remove_private_dir(dir) {
            tracing::warn!("account files not removed: {e}");
        }
        return None;
    }
    std::thread::Builder::new()
        .name("ost-remove".into())
        .spawn(move || {
            if let Err(e) = private_fs::remove_private_dir(&aside) {
                tracing::warn!("account files not removed: {e}");
            }
        })
        .ok()
}

/// What [`remove_soon`] didn't finish in `dir` (OST quit meanwhile).
fn remove_gone(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        if e.file_name()
            .to_str()
            .is_some_and(|n| n.starts_with(GONE_PREFIX))
        {
            let _ = private_fs::remove_private_dir(&e.path());
        }
    }
}

/// What can be fetched again, kept where every profile shares it: gone
/// at a sign-out for all of them (another profile signed in fetches it
/// again: a picture's file looked for before it's used, a profile picture
/// remembered by name fetched again when its file is gone).
const SHARED_CACHE_FOLDERS: [&str; 11] = [
    "images",
    "videos",
    "card-images",
    "thumbs",
    "thumbnails",
    "preview",
    "sitelogos",
    "photos",
    "custom-emoji",
    "tenant-backgrounds",
    // Your organization's meeting theme pictures (video_effects.rs,
    // TASK-0780 on main), as its backgrounds above.
    "meeting-themes",
];

/// Where the sign-out wipe looks: `<cache>`, Qt's `<cache>/OST`, this
/// profile's config folder and the state folder.
pub(crate) struct SignOutPlaces {
    pub cache: PathBuf,
    pub qt_cache: PathBuf,
    pub config: Option<PathBuf>,
    pub state: Option<PathBuf>,
    pub profile: Option<String>,
}

/// Qt's cache folder in `<cache>` (StandardPaths.CacheLocation: the
/// application's name), shared by every profile.
pub(crate) const QT_CACHE_DIR: &str = "OST";

/// A file earlier versions made in Qt's cache folder: a cropped banner, a
/// custom emoji or a sticker drawn, as PNG. (This version makes them in
/// the profile's own pasted pictures folder: `new_picture_path`.)
fn qt_cache_name(n: &str) -> bool {
    ["announcement-", "custom-emoji-", "sticker-"]
        .iter()
        .any(|p| n.starts_with(p))
        && n.ends_with(".png")
}

/// Sign out: what can be fetched again goes, for every profile (the
/// shared caches), with this profile's tenant settings, people and hub
/// lists, and the list of downloads; the downloaded files themselves, in
/// Downloads, are never touched. Links are never followed. How many
/// folders and files went.
pub(crate) fn remove_fetchable_at_sign_out(at: &SignOutPlaces) -> usize {
    let ost = at.cache.join("ost");
    let mut gone = 0;
    for f in SHARED_CACHE_FOLDERS {
        let d = ost.join(f);
        if std::fs::symlink_metadata(&d).is_ok() {
            remove_soon(&d);
            gone += 1;
        }
    }
    let ecs = [false, true]
        .map(|personal| teams_cli::api::ecs::cache_name(at.profile.as_deref(), personal));
    for name in ecs.iter().map(String::as_str).chain(["link-apps-2.json"]) {
        gone += usize::from(private_fs::remove_file_inside(&ost, &ost.join(name)));
    }
    // (Earlier versions' drawn pictures in Qt's shared cache: as at start,
    // only those 7 days old that no profile's draft or outbox names:
    // another profile running may hold one unsent. Codex on #897.)
    if let Some(text) = at
        .state
        .as_deref()
        .and_then(all_profiles_state)
        .and_then(|f| state_text(&f))
    {
        gone += sweep(&at.qt_cache, qt_cache_name, &text, LEGACY_MIN_AGE);
    }
    if let Some(c) = &at.config {
        for name in ["hub.json", "topn-people.json"] {
            gone += usize::from(private_fs::remove_file_inside(c, &c.join(name)));
        }
    }
    if let Some(s) = &at.state {
        gone += usize::from(private_fs::remove_file_inside(s, &s.join("downloads.json")));
    }
    gone
}

/// The state file that says which version removed earlier versions' logs.
const LOG_CLEANUP_MARK: &str = "log-cleanup";

/// The profile an OST log file in the state folder is for (None inside
/// for the first account's): `ost-desktop[-<profile>][.previous].log`.
fn log_owner(n: &str) -> Option<Option<String>> {
    let stem = n
        .strip_suffix(".previous.log")
        .or_else(|| n.strip_suffix(".log"))?;
    match stem.strip_prefix("ost-desktop") {
        Some("") => Some(None),
        Some(rest) => rest
            .strip_prefix('-')
            .filter(|p| teams_cli::config::valid_profile_name(p))
            .map(|p| Some(p.to_string())),
        None => None,
    }
}

/// At the first start of a version: earlier versions' logs go (they may
/// hold lines that version no longer writes: file names, search words),
/// every profile's, OST's own names only, never through a link. A log
/// another profile's OST is still writing (`running`, by its profile)
/// stays, and the clean-up is tried again at the next start. Call before
/// this profile's log is opened. How many went.
pub(crate) fn clean_up_old_logs(
    state: &Path,
    version: &str,
    running: &dyn Fn(Option<&str>) -> bool,
) -> usize {
    let mark = state.join(LOG_CLEANUP_MARK);
    if std::fs::read_to_string(&mark).is_ok_and(|v| v.trim() == version) {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(state) else {
        return 0;
    };
    let (mut gone, mut kept) = (0, 0);
    for e in entries.flatten() {
        let name = e.file_name();
        let Some(owner) = name.to_str().and_then(log_owner) else {
            continue;
        };
        if running(owner.as_deref()) {
            kept += 1;
        } else if private_fs::remove_file_inside(state, &e.path()) {
            gone += 1;
        }
    }
    if kept == 0
        && let Err(e) = private_fs::write_private(&mark, version.as_bytes())
    {
        tracing::warn!("log clean-up not recorded: {e}");
    }
    gone
}

#[cfg(all(test, unix))]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    /// A sign-out's notices wait in an owner-only state file, in order,
    /// each once, until the next start takes them; then the file is gone.
    #[test]
    fn sign_out_notices_wait_for_the_next_start() {
        use std::os::unix::fs::PermissionsExt;
        let state = tmp("notices");
        assert!(take_sign_out_notices(&state).is_empty());
        let moved = SignOutNotice::Moved(state.join("Downloads/OST edited copies"));
        let kept = SignOutNotice::Kept(state.join("accounts/kept-1"));
        keep_sign_out_notice(&state, moved.clone());
        keep_sign_out_notice(&state, kept.clone());
        keep_sign_out_notice(&state, moved.clone());
        let file = state.join(SIGN_OUT_NOTICES);
        assert_eq!(
            std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(take_sign_out_notices(&state), vec![moved, kept]);
        assert!(!file.exists());
        assert!(take_sign_out_notices(&state).is_empty());
        // (A file that can't be read is dropped, not shown.)
        std::fs::write(&file, b"not json").unwrap();
        assert!(take_sign_out_notices(&state).is_empty());
        assert!(!file.exists());
        std::fs::remove_dir_all(&state).unwrap();
    }

    /// The four notices that name a folder stay long enough to read the
    /// path (FOLDER_TOAST_MS), not an error toast's 2 s; those of one start
    /// are one toast, since a second would replace the first.
    #[test]
    fn notices_naming_a_folder_stay_to_be_read() {
        let srcs = [
            include_str!("backend.rs"),
            include_str!("backend_qobject.rs"),
            include_str!("backend_chat.rs"),
        ];
        let body = |name: &str| {
            let s = srcs
                .iter()
                .find(|s| s.contains(&format!("fn {name}(")))
                .unwrap();
            let b = &s[s.find(&format!("fn {name}(")).unwrap()..];
            b[..b.find("\n}\n").unwrap_or(b.len())].to_string()
        };
        assert!(body("show_sign_out_notices").contains("one_toast(take_sign_out_notices())"));
        assert!(body("show_sign_out_notices").contains("core_folder_toast(&text, intent)"));
        assert!(!body("show_sign_out_notices").contains("core_toast("));
        assert!(body("keep_unsent_clip").contains("core_folder_toast("));
        assert!(!body("keep_unsent_clip").contains("core_toast("));
        let start = srcs[1];
        let at = start
            .find("if let Some(to) = clean_up_account_files() {")
            .unwrap();
        let cleanup = &start[at..at
            + start[at..]
                .find("account files clean-up not started")
                .unwrap()];
        assert_eq!(cleanup.matches("core_folder_toast(").count(), 1);
        assert!(cleanup.contains("if let Some((msg, intent)) = one_toast(notices) {"));
        assert!(!cleanup.contains("core_toast("));
        assert_eq!(crate::backend::FOLDER_TOAST_MS, 15_000);
        assert!(body("toast_for").contains("\"duration\": ms"));
        // Several notices: one text naming every folder, an error if any is.
        use crate::backend::one_toast;
        assert_eq!(one_toast(Vec::new()), None);
        assert_eq!(
            one_toast(vec![("Moved to A.".into(), "success")]),
            Some(("Moved to A.".to_string(), "success"))
        );
        assert_eq!(
            one_toast(vec![
                ("Moved to A.".into(), "success"),
                ("Kept in B.".into(), "error")
            ]),
            Some(("Moved to A. Kept in B.".to_string(), "error"))
        );
    }

    /// Signing out removes the account's org pin with its address read
    /// before the sign-out cleared it (Codex on #896: read after, it was
    /// gone, and the pin stayed).
    #[test]
    fn sign_out_reads_the_address_before_clearing_it() {
        let q = include_str!("backend_qobject.rs");
        let at = q
            .find("    pub fn sign_out(mut self: Pin<&mut Self>) {")
            .unwrap();
        let f = &q[at..at + q[at..].find("\n    }\n").unwrap()];
        let read = f
            .find("let upn = teams_cli::config::Config::load()")
            .unwrap();
        assert!(read < f.find("teams_cli::config::record_account(None)").unwrap());
        assert!(read < f.find("teams_cli::auth::sign_out()").unwrap());
        assert!(f.contains("forget_signed_out_account_state(upn.as_deref());"));
        let b = include_str!("backend.rs");
        let at = b
            .find("pub(crate) fn forget_signed_out_account_state(")
            .unwrap();
        let g = &b[at..at + b[at..].find("\n}\n").unwrap()];
        assert!(g.contains("if let Some(upn) = upn"));
        assert!(!g.contains("Config::load()"));
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "ost-account-files-{name}-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// `path` written `days` old.
    fn old_file(path: &Path, days: u64) {
        std::fs::write(path, b"x").unwrap();
        let t = std::time::SystemTime::now() - Duration::from_secs(days * 24 * 3600 + 60);
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(t)
            .unwrap();
    }

    const PIC: &str = "6f1c2d3e-4a5b-4c6d-8e9f-0a1b2c3d4e5f.png";
    const PIC2: &str = "7f1c2d3e-4a5b-4c6d-8e9f-0a1b2c3d4e5f.png";
    const PIC3: &str = "8f1c2d3e-4a5b-4c6d-8e9f-0a1b2c3d4e5f.png";

    #[test]
    fn only_names_ost_made_are_its() {
        for n in [
            "recording-1766400000000.mp4",
            "clip-1.mp4",
            "frame-1766400000000-0.jpg",
        ] {
            assert!(recorder_name(n), "{n}");
        }
        for n in [
            "recording-.mp4",
            "clip-1.mp4.part",
            "my clip-1.mp4",
            "frame-1.jpg",
            "clip-1a.mp4",
            "notes.txt",
        ] {
            assert!(!recorder_name(n), "{n}");
        }
        assert!(pasted_name(PIC));
        assert!(pasted_name("6f1c2d3e-4a5b-4c6d-8e9f-0a1b2c3d4e5f.jpeg"));
        for n in [
            "holiday.png",
            "6f1c2d3e4a5b4c6d8e9f0a1b2c3d4e5f.png",
            "6F1C2D3E-4A5B-4C6D-8E9F-0A1B2C3D4E5F.png",
            "6f1c2d3e-4a5b-4c6d-8e9f-0a1b2c3d4e5f.txt",
        ] {
            assert!(!pasted_name(n), "{n}");
        }
    }

    /// The legacy clean-up: an old unnamed leftover goes; what must
    /// survive does: another profile's draft's picture, an unsent clip in
    /// another profile's outbox, a young one, another name, a link and its
    /// target, the user's own file next to them.
    #[test]
    fn earlier_versions_leftovers_go_once_and_only_those() {
        let (state, cache, out) = (tmp("state"), tmp("cache"), tmp("out"));
        let (rec, pasted) = (cache.join("ost/recordings"), cache.join("ost/pasted"));
        std::fs::create_dir_all(&rec).unwrap();
        std::fs::create_dir_all(&pasted).unwrap();
        old_file(&pasted.join(PIC), 30);
        old_file(&pasted.join(PIC2), 30);
        old_file(&pasted.join(PIC3), 1);
        old_file(&pasted.join("holiday.png"), 30);
        old_file(&rec.join("clip-1.mp4"), 30);
        old_file(&rec.join("clip-2.mp4"), 30);
        old_file(&out.join("clip-9.mp4"), 30);
        std::os::unix::fs::symlink(out.join("clip-9.mp4"), rec.join("clip-3.mp4")).unwrap();
        // Pictures they drew in Qt's shared cache: the same terms.
        let qt = cache.join(QT_CACHE_DIR);
        std::fs::create_dir_all(&qt).unwrap();
        old_file(&qt.join("sticker-1.png"), 30);
        old_file(&qt.join("sticker-2.png"), 30);
        old_file(&qt.join("custom-emoji-3.png"), 1);
        old_file(&qt.join("qmlcache.png"), 30);
        std::fs::write(
            state.join("drafts-work.json"),
            format!(
                "{{\"c\":{{\"media\":[{{\"path\":\"file://{}\"}},{{\"path\":\"file://{}\"}}]}}}}",
                pasted.join(PIC2).display(),
                qt.join("sticker-2.png").display()
            ),
        )
        .unwrap();
        std::fs::write(
            state.join("outbox.json"),
            format!(
                "[{{\"local_files\":[\"{}\"]}}]",
                rec.join("clip-2.mp4").display()
            ),
        )
        .unwrap();
        let root = cache.join("ost/accounts/first");
        clean_up_at_start(&state, &[], &cache, &root, "0.6.3", None);
        assert!(!pasted.join(PIC).exists() && !rec.join("clip-1.mp4").exists());
        assert!(
            pasted.join(PIC2).exists(),
            "another profile's draft names it"
        );
        assert!(
            rec.join("clip-2.mp4").exists(),
            "an unsent message names it"
        );
        assert!(pasted.join(PIC3).exists(), "younger than 7 days");
        assert!(pasted.join("holiday.png").exists(), "not a name OST made");
        assert!(!qt.join("sticker-1.png").exists());
        assert!(
            qt.join("sticker-2.png").exists(),
            "another profile's draft names it"
        );
        assert!(
            qt.join("custom-emoji-3.png").exists(),
            "younger than 7 days"
        );
        assert!(qt.join("qmlcache.png").exists(), "not a name OST made");
        assert!(
            rec.join("clip-3.mp4").symlink_metadata().is_ok() && out.join("clip-9.mp4").exists()
        );
        // Something left: looked at again at the next start.
        assert!(!state.join(CLEANUP_MARK).exists());
        // Too young on the day of the update, old enough later: it goes then.
        let t = std::time::SystemTime::now() - Duration::from_secs(8 * 24 * 3600);
        std::fs::File::options()
            .write(true)
            .open(pasted.join(PIC3))
            .unwrap()
            .set_modified(t)
            .unwrap();
        clean_up_at_start(&state, &[], &cache, &root, "0.6.3", None);
        assert!(!pasted.join(PIC3).exists());
        // Once nothing is left, the folders go and the mark is set.
        for f in [
            pasted.join(PIC2),
            pasted.join("holiday.png"),
            rec.join("clip-2.mp4"),
            rec.join("clip-3.mp4"),
            qt.join("sticker-2.png"),
        ] {
            std::fs::remove_file(f).unwrap();
        }
        // (A drawn picture still in Qt's cache: not done yet.)
        clean_up_at_start(&state, &[], &cache, &root, "0.6.3", None);
        assert!(!pasted.exists() && !rec.exists());
        assert!(!state.join(CLEANUP_MARK).exists());
        std::fs::remove_file(qt.join("custom-emoji-3.png")).unwrap();
        clean_up_at_start(&state, &[], &cache, &root, "0.6.3", None);
        assert_eq!(
            std::fs::read_to_string(state.join(CLEANUP_MARK)).unwrap(),
            "0.6.3"
        );
        // (The same version then lists nothing.)
        clean_up_at_start(&state, &[], &cache, &root, "0.6.3", None);
        for d in [&state, &cache, &out] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    /// Attachments, report screenshots and Recognition photos of earlier
    /// versions: old ones go, links' targets stay. Documents copied to open
    /// them stay, however old: one may have been edited and saved there.
    #[test]
    fn earlier_versions_folders_of_their_own_are_cleaned_up() {
        let (state, cache, out) = (tmp("state-t"), tmp("cache-t"), tmp("out-t"));
        let ost = cache.join("ost");
        for d in [
            "open/01ABC",
            "open/02DEF",
            "attachments",
            "feedback/2026-01-01 10-00-00",
            "capture",
        ] {
            std::fs::create_dir_all(ost.join(d)).unwrap();
        }
        old_file(&ost.join("open/01ABC/Budget.xlsx"), 30);
        old_file(&ost.join("open/02DEF/Plan.docx"), 1);
        old_file(&ost.join("attachments/agenda.pdf"), 30);
        old_file(
            &ost.join("feedback/2026-01-01 10-00-00/Screenshot 1.png"),
            30,
        );
        old_file(&ost.join("capture/face-front.jpg"), 30);
        old_file(&out.join("mine.docx"), 30);
        std::os::unix::fs::symlink(&out, ost.join("open/link")).unwrap();
        clean_up_at_start(
            &state,
            &[],
            &cache,
            &cache.join("ost/accounts/first"),
            "0.6.3",
            None,
        );
        assert!(
            ost.join("open/01ABC/Budget.xlsx").exists()
                && ost.join("open/02DEF/Plan.docx").exists()
                && ost.join("attachments/agenda.pdf").exists(),
            "a copy handed to an app is never deleted on a guess"
        );
        assert!(!ost.join("feedback").exists() && !ost.join("capture").exists());
        assert!(out.join("mine.docx").exists() && ost.join("open/link").symlink_metadata().is_ok());
        // (The folders it cleans are gone: done for this version.)
        assert!(state.join(CLEANUP_MARK).exists());
        for d in [&state, &cache, &out] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    /// Sign out: a document opened in its app and saved there since is
    /// moved to Downloads, under a free name; OST's unchanged copies, its
    /// records, a link and what the link points to aren't.
    #[test]
    fn an_edited_copy_is_moved_to_downloads_not_deleted() {
        let (open, dl, out) = (tmp("r-open"), tmp("r-dl"), tmp("r-out"));
        let to = dl.join(EDITED_COPIES);
        for d in ["01A", "02B"] {
            std::fs::create_dir_all(open.join(d)).unwrap();
        }
        // OST's copy, unchanged: it goes with the folder.
        std::fs::write(open.join("01A/Budget.xlsx"), b"as fetched").unwrap();
        let rec = |dir: &Path, name: &str| {
            let m = std::fs::metadata(dir.join(name)).unwrap();
            let ns = m
                .modified()
                .unwrap()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            std::fs::write(
                dir.join(".ost-copies.json"),
                format!("{{\"{name}\":[{},\"{ns}\"]}}", m.len()),
            )
            .unwrap();
        };
        rec(&open.join("01A"), "Budget.xlsx");
        // Saved from its app since: moved.
        std::fs::write(open.join("02B/Plan.docx"), b"mine").unwrap();
        rec(&open.join("02B"), "Plan.docx");
        std::fs::write(open.join("02B/Plan.docx"), b"my edits").unwrap();
        // A Plan.docx already in the folder there stays as it is.
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(to.join("Plan.docx"), b"older").unwrap();
        std::fs::write(out.join("theirs.docx"), b"theirs").unwrap();
        std::os::unix::fs::symlink(out.join("theirs.docx"), open.join("02B/link.docx")).unwrap();
        // (An app's lock files beside it aren't documents: they stay.)
        std::fs::write(open.join("02B/.~lock.Plan.docx#"), b"lock").unwrap();
        std::fs::write(open.join("02B/~$Plan.docx"), b"lock").unwrap();
        assert_eq!(rescue_edited_copies(&open, Some(&to)), (1, false));
        assert!(!to.join(".~lock.Plan.docx#").exists() && !to.join("~$Plan.docx").exists());
        assert_eq!(
            std::fs::read(to.join("Plan (2).docx")).unwrap(),
            b"my edits"
        );
        assert_eq!(std::fs::read(to.join("Plan.docx")).unwrap(), b"older");
        assert!(!open.join("02B/Plan.docx").exists());
        assert!(open.join("01A/Budget.xlsx").exists() && !to.join("Budget.xlsx").exists());
        assert!(open.join("02B/link.docx").symlink_metadata().is_ok());
        assert_eq!(std::fs::read(out.join("theirs.docx")).unwrap(), b"theirs");
        // Nothing to move: nothing made.
        assert_eq!(
            rescue_edited_copies(&open.join("none"), Some(&dl.join("x"))),
            (0, false)
        );
        assert!(!dl.join("x").exists());
        for d in [&open, &dl, &out] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    /// Sign out: an edited copy that can't be moved to Downloads (there's
    /// none, it can't be written, a folder can't be read) is set aside
    /// beside the account's folder, never deleted with it; calendar
    /// attachments are kept like documents opened in their app.
    #[test]
    fn sign_out_never_deletes_an_edited_copy_it_couldnt_move() {
        use std::os::unix::fs::PermissionsExt;
        let rec = |dir: &Path, name: &str| teams_cli::api::drive::record_copy(dir, name);
        let account = |tag: &str| {
            let accounts = tmp(tag).join("ost/accounts");
            let root = accounts.join("first");
            for d in ["open/01A", "attachments", "pasted"] {
                std::fs::create_dir_all(root.join(d)).unwrap();
            }
            std::fs::write(root.join("open/01A/Plan.docx"), b"as fetched").unwrap();
            rec(&root.join("open/01A"), "Plan.docx");
            std::fs::write(root.join("open/01A/Plan.docx"), b"my edits").unwrap();
            std::fs::write(root.join("open/01A/~$Plan.docx"), b"lock").unwrap();
            std::fs::write(root.join("attachments/agenda.pdf"), b"as fetched").unwrap();
            rec(&root.join("attachments"), "agenda.pdf");
            std::fs::write(root.join("attachments/notes.docx"), b"x").unwrap();
            rec(&root.join("attachments"), "notes.docx");
            std::fs::write(root.join("attachments/notes.docx"), b"my notes").unwrap();
            std::fs::write(root.join("pasted/p.png"), b"png").unwrap();
            (accounts, root)
        };
        let kept_folders = |accounts: &Path| -> Vec<PathBuf> {
            std::fs::read_dir(accounts)
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with(KEPT_PREFIX))
                })
                .collect()
        };
        // Downloads there: both edited copies moved, the rest goes.
        let (accounts, root) = account("so-ok");
        let dl = tmp("so-dl");
        let r = remove_account_root(Some(root.clone()), None, Some(&dl));
        assert_eq!(
            r,
            Rescue {
                moved: 2,
                kept_in: None
            }
        );
        assert_eq!(
            std::fs::read(dl.join(EDITED_COPIES).join("Plan.docx")).unwrap(),
            b"my edits"
        );
        assert_eq!(
            std::fs::read(dl.join(EDITED_COPIES).join("notes.docx")).unwrap(),
            b"my notes"
        );
        assert!(!dl.join(EDITED_COPIES).join("agenda.pdf").exists());
        assert!(!dl.join(EDITED_COPIES).join("~$Plan.docx").exists());
        assert!(!root.exists() && kept_folders(&accounts).is_empty());
        // No Downloads folder, or one that can't take them: set aside.
        let blocked = tmp("so-blocked");
        std::fs::write(blocked.join(EDITED_COPIES), b"a file, not a folder").unwrap();
        for (tag, to) in [("so-none", None), ("so-full", Some(blocked.as_path()))] {
            let (accounts, root) = account(tag);
            let r = remove_account_root(Some(root.clone()), None, to);
            let kept = r.kept_in.clone().expect("kept somewhere");
            assert_eq!(r.moved, 0);
            assert_eq!(kept_folders(&accounts), vec![kept.clone()]);
            assert_eq!(
                std::fs::read(kept.join("open/01A/Plan.docx")).unwrap(),
                b"my edits"
            );
            assert_eq!(
                std::fs::read(kept.join("attachments/notes.docx")).unwrap(),
                b"my notes"
            );
            assert!(!root.exists(), "the rest of the account's files went");
            // Never taken later: the start clean-up, another sign-out.
            let cache = accounts.parent().unwrap().parent().unwrap();
            let state = tmp("so-state");
            clean_up_at_start(&state, &[], cache, &root, "0.6.3", None);
            std::fs::create_dir_all(root.join("pasted")).unwrap();
            remove_account_root(Some(root.clone()), None, None);
            assert!(kept.join("open/01A/Plan.docx").exists());
            let _ = std::fs::remove_dir_all(cache);
            let _ = std::fs::remove_dir_all(&state);
        }
        // A folder that can't be read: can't tell, so kept.
        let (accounts, root) = account("so-unreadable");
        let item = root.join("open/01A");
        std::fs::set_permissions(&item, std::fs::Permissions::from_mode(0o000)).unwrap();
        let readable = std::fs::read_dir(&item).is_ok();
        let r = remove_account_root(Some(root.clone()), None, Some(&dl));
        let kept = r.kept_in.clone();
        if let Some(k) = &kept {
            std::fs::set_permissions(k.join("open/01A"), std::fs::Permissions::from_mode(0o700))
                .unwrap();
            assert_eq!(
                std::fs::read(k.join("open/01A/Plan.docx")).unwrap(),
                b"my edits"
            );
        }
        // (Running as root, the folder reads all the same: then it's moved.)
        assert!(
            readable || kept.is_some(),
            "an unreadable folder was deleted"
        );
        let _ = std::fs::remove_dir_all(accounts.parent().unwrap().parent().unwrap());
        for d in [&dl, &blocked] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    /// A clip that couldn't be scheduled, with no Downloads folder: its
    /// files are set aside beside the account's, and a start clean-up
    /// hours later, with nothing naming them, leaves them (TASK-0999).
    #[test]
    fn an_unsent_clip_is_kept_without_downloads() {
        let cache = tmp("uc");
        let root = cache.join("ost/accounts/first");
        let rec = root.join("recordings");
        std::fs::create_dir_all(&rec).unwrap();
        let (clip, frame) = ("recording-1766400000000.mp4", "frame-1766400000000-1.jpg");
        for n in [clip, frame] {
            std::fs::write(rec.join(n), b"x").unwrap();
        }
        let kept = keep_unsent(&[rec.join(clip), rec.join(frame)], Some(&root), None);
        assert_eq!(kept.downloads, None);
        let k = kept.kept_in.expect("set aside");
        assert!(k.starts_with(cache.join("ost/accounts")) && !k.starts_with(&root));
        for n in [clip, frame] {
            old_file(&k.join(n), 1);
        }
        let state = tmp("uc-state");
        clean_up_at_start(&state, &[], &cache, &root, "0.6.3", None);
        assert!(k.join(clip).exists() && k.join(frame).exists());
        // With Downloads: moved there.
        let dl = tmp("uc-dl");
        std::fs::write(rec.join(clip), b"y").unwrap();
        assert_eq!(
            keep_unsent(&[rec.join(clip)], Some(&root), Some(&dl)),
            UnsentKept {
                downloads: Some(dl.join(UNSENT_CLIPS)),
                kept_in: None
            }
        );
        assert_eq!(
            std::fs::read(dl.join(UNSENT_CLIPS).join(clip)).unwrap(),
            b"y"
        );
        for d in [&cache, &state, &dl] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    /// Documents earlier versions copied to open them are all moved to
    /// Downloads, never deleted: one written as its folder was made (an
    /// edit saved within seconds can't be told from no edit) as well as
    /// one saved later.
    #[test]
    fn earlier_versions_copies_are_moved_never_deleted() {
        use std::time::SystemTime;
        // In the folder: one saved later and one written at once are both
        // moved (nothing over what's in Downloads already), a link and its
        // target stay, emptied folders go.
        let (cache, dl, out) = (tmp("o-cache"), tmp("o-dl"), tmp("o-out"));
        let open = cache.join("ost/open");
        std::fs::create_dir_all(open.join("01A")).unwrap();
        std::fs::write(open.join("01A/Plan.docx"), b"edited").unwrap();
        let f = std::fs::File::options()
            .write(true)
            .open(open.join("01A/Plan.docx"))
            .unwrap();
        f.set_modified(SystemTime::now() + Duration::from_secs(600))
            .unwrap();
        drop(f);
        std::fs::write(open.join("01A/Agenda.pdf"), b"as written").unwrap();
        std::fs::write(out.join("theirs.docx"), b"theirs").unwrap();
        std::os::unix::fs::symlink(out.join("theirs.docx"), open.join("01A/l.docx")).unwrap();
        let to = dl.join(EDITED_COPIES);
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(to.join("Plan.docx"), b"there before").unwrap();
        assert_eq!(move_old_copies(&open, &to), 2);
        assert_eq!(std::fs::read(to.join("Plan (2).docx")).unwrap(), b"edited");
        assert_eq!(std::fs::read(to.join("Agenda.pdf")).unwrap(), b"as written");
        assert_eq!(
            std::fs::read(to.join("Plan.docx")).unwrap(),
            b"there before"
        );
        assert!(open.join("01A/l.docx").symlink_metadata().is_ok());
        assert_eq!(std::fs::read(out.join("theirs.docx")).unwrap(), b"theirs");
        std::fs::remove_file(open.join("01A/l.docx")).unwrap();
        assert_eq!(move_old_copies(&open, &to), 0);
        assert!(!open.exists(), "emptied: gone");
        for d in [&cache, &dl, &out] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    /// A folder deleted in the background is out of its place at once;
    /// a link is removed itself, its target stays; what a quit left half
    /// deleted goes at the next start.
    #[test]
    fn a_large_folder_goes_without_waiting() {
        let (base, out) = (tmp("g-base"), tmp("g-out"));
        std::fs::create_dir_all(base.join("images/a")).unwrap();
        std::fs::write(base.join("images/a/1.jpg"), b"").unwrap();
        std::fs::write(out.join("keep.jpg"), b"").unwrap();
        std::os::unix::fs::symlink(&out, base.join("thumbs")).unwrap();
        let h = remove_soon(&base.join("images"));
        assert!(!base.join("images").exists());
        h.unwrap().join().unwrap();
        assert!(remove_soon(&base.join("thumbs")).is_none());
        assert!(base.join("thumbs").symlink_metadata().is_err() && out.join("keep.jpg").exists());
        // Left by a quit: gone at start; other names stay.
        std::fs::create_dir_all(base.join(".gone-1234/x")).unwrap();
        std::fs::write(base.join(".gone-1234/x/y"), b"").unwrap();
        std::fs::create_dir_all(base.join("photos")).unwrap();
        remove_gone(&base);
        assert!(!base.join(".gone-1234").exists() && base.join("photos").exists());
        assert_eq!(std::fs::read_dir(&base).unwrap().count(), 1);
        for d in [&base, &out] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    /// The sign-out wipe: shared caches, this profile's settings and
    /// lists, the downloads list go; the user's downloaded files, another
    /// profile's settings, account files of another profile's (drafts and
    /// outbox files are the state files', not touched here) and what a
    /// link points to stay.
    #[test]
    fn sign_out_takes_what_can_be_fetched_again_and_nothing_of_yours() {
        let (cache, config, state, dl, out) = (
            tmp("w-cache"),
            tmp("w-config"),
            tmp("w-state"),
            tmp("w-dl"),
            tmp("w-out"),
        );
        let ost = cache.join("ost");
        let qt = cache.join("OST");
        for d in [
            "images",
            "photos",
            "thumbnails",
            "meeting-themes",
            "accounts/first/pasted",
        ] {
            std::fs::create_dir_all(ost.join(d)).unwrap();
        }
        std::fs::create_dir_all(&qt).unwrap();
        std::fs::write(ost.join("images/a.jpg"), b"").unwrap();
        std::fs::write(ost.join("meeting-themes/t1.img"), b"").unwrap();
        std::fs::write(ost.join("accounts/first/pasted").join(PIC), b"").unwrap();
        std::fs::write(out.join("theirs.jpg"), b"").unwrap();
        std::os::unix::fs::symlink(&out, ost.join("thumbs")).unwrap();
        for f in [
            "ecs-work.json",
            "ecs-work-life.json",
            "ecs.json",
            "link-apps-2.json",
        ] {
            std::fs::write(ost.join(f), b"{}").unwrap();
        }
        // Earlier versions' drawn pictures in Qt's shared cache: old ones
        // go; one drawn today, or named by another profile's draft (that
        // profile, running, still holds it unsent), stays.
        for f in ["sticker-1.png", "custom-emoji-2.png", "announcement-4.png"] {
            old_file(&qt.join(f), 8);
        }
        std::fs::write(qt.join("sticker-3.png"), b"").unwrap();
        std::fs::write(qt.join("notes.png"), b"").unwrap();
        std::fs::write(
            state.join("drafts-home.json"),
            format!(
                "{{\"x\":\"file://{}\"}}",
                qt.join("announcement-4.png").display()
            ),
        )
        .unwrap();
        for f in ["hub.json", "topn-people.json", "hub-pins.json"] {
            std::fs::write(config.join(f), b"{}").unwrap();
        }
        std::fs::write(dl.join("Report.pdf"), b"%PDF").unwrap();
        std::fs::write(
            state.join("downloads.json"),
            format!("[{{\"path\":\"{}\"}}]", dl.join("Report.pdf").display()),
        )
        .unwrap();
        let at = SignOutPlaces {
            cache: cache.clone(),
            qt_cache: qt.clone(),
            config: Some(config.clone()),
            state: Some(state.clone()),
            profile: Some("work".into()),
        };
        assert!(remove_fetchable_at_sign_out(&at) > 0);
        for gone in [
            ost.join("images"),
            ost.join("photos"),
            ost.join("thumbnails"),
            ost.join("meeting-themes"),
            ost.join("ecs-work.json"),
            ost.join("ecs-work-life.json"),
            ost.join("link-apps-2.json"),
            qt.join("sticker-1.png"),
            qt.join("custom-emoji-2.png"),
            config.join("hub.json"),
            config.join("topn-people.json"),
            state.join("downloads.json"),
        ] {
            assert!(!gone.exists(), "{}", gone.display());
        }
        // Stays: the downloaded file, another profile's settings, a file of
        // another name, pinned orgs, an account folder (sign-out's other
        // step), the link's target.
        for kept in [
            dl.join("Report.pdf"),
            ost.join("ecs.json"),
            qt.join("notes.png"),
            qt.join("sticker-3.png"),
            qt.join("announcement-4.png"),
            config.join("hub-pins.json"),
            ost.join("accounts/first/pasted").join(PIC),
            out.join("theirs.jpg"),
        ] {
            assert!(kept.exists(), "{}", kept.display());
        }
        for d in [&cache, &config, &state, &dl, &out] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    /// A picture OST draws (a captioned sticker, a banner, a custom emoji)
    /// goes in the profile's own pasted pictures folder, owner-only, under
    /// a name the start clean-up knows: another profile's sign-out, which
    /// empties the shared caches, never takes one held unsent (Codex on
    /// #897). The three dialogs ask for that path.
    #[test]
    fn drawn_pictures_are_the_profiles_own() {
        use std::os::unix::fs::PermissionsExt;
        let root = tmp("d-root");
        let dir = root.join("pasted");
        std::fs::create_dir_all(&dir).unwrap();
        let p = new_picture_in(&dir).unwrap();
        assert_eq!(p.parent(), Some(dir.as_path()));
        assert!(pasted_name(p.file_name().unwrap().to_str().unwrap()));
        let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        // Another profile signs out: this profile's folder stays.
        let other = SignOutPlaces {
            cache: root.join("c"),
            qt_cache: root.join("c/OST"),
            config: None,
            state: None,
            profile: Some("other".into()),
        };
        remove_fetchable_at_sign_out(&other);
        assert!(p.exists());
        for (f, src, asks) in [
            (
                "FunPicker.qml",
                include_str!("../qml/FunPicker.qml"),
                "const path = Backends.chat.newPicturePath()",
            ),
            (
                "BannerImageDialog.qml",
                include_str!("../qml/BannerImageDialog.qml"),
                "dlg.pathWanted()\n        const out = dlg.outPath",
            ),
            (
                "CustomEmojiAdd.qml",
                include_str!("../qml/CustomEmojiAdd.qml"),
                "const out = Backends.chat.newPicturePath()",
            ),
        ] {
            assert!(src.contains(asks), "{f}");
            assert!(!src.contains("StandardPaths.CacheLocation"), "{f}");
        }
        assert!(
            include_str!("../qml/ComposeBox.qml").contains(
                "onPathWanted: bannerImageDialog.outPath = Backends.chat.newPicturePath()"
            )
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Earlier versions' logs: every profile's goes, except one another
    /// OST still writes (then again at the next start); other files and
    /// links stay.
    #[test]
    fn earlier_versions_logs_go_once_unless_still_written() {
        let (state, out) = (tmp("logs"), tmp("logs-out"));
        for f in [
            "ost-desktop.log",
            "ost-desktop.previous.log",
            "ost-desktop-work.log",
            "ost-desktop-busy.log",
            "drafts.json",
            "ost-desktop-a b.log",
        ] {
            std::fs::write(state.join(f), b"x").unwrap();
        }
        std::fs::write(out.join("mine.log"), b"x").unwrap();
        std::os::unix::fs::symlink(out.join("mine.log"), state.join("ost-desktop-link.log"))
            .unwrap();
        let busy = std::cell::Cell::new(true);
        let running = |p: Option<&str>| busy.get() && p == Some("busy");
        assert_eq!(clean_up_old_logs(&state, "0.6.3", &running), 3);
        for f in [
            "ost-desktop.log",
            "ost-desktop.previous.log",
            "ost-desktop-work.log",
        ] {
            assert!(!state.join(f).exists(), "{f}");
        }
        assert!(
            state.join("ost-desktop-busy.log").exists()
                && state.join("drafts.json").exists()
                && state.join("ost-desktop-a b.log").exists()
        );
        assert!(out.join("mine.log").exists(), "a link's target");
        assert!(
            !state.join(LOG_CLEANUP_MARK).exists(),
            "one is still written"
        );
        busy.set(false);
        assert_eq!(clean_up_old_logs(&state, "0.6.3", &running), 1);
        assert_eq!(
            std::fs::read_to_string(state.join(LOG_CLEANUP_MARK)).unwrap(),
            "0.6.3"
        );
        std::fs::write(state.join("ost-desktop.log"), b"new").unwrap();
        assert_eq!(
            clean_up_old_logs(&state, "0.6.3", &running),
            0,
            "once per version"
        );
        let _ = std::fs::remove_dir_all(&state);
        let _ = std::fs::remove_dir_all(&out);
    }

    #[test]
    fn an_unreadable_state_file_deletes_nothing() {
        let (state, cache) = (tmp("state-u"), tmp("cache-u"));
        let pasted = cache.join("ost/pasted");
        std::fs::create_dir_all(&pasted).unwrap();
        old_file(&pasted.join(PIC), 30);
        // A folder where a drafts file is: it can't be read.
        std::fs::create_dir(state.join("drafts.json")).unwrap();
        clean_up_at_start(
            &state,
            &[],
            &cache,
            &cache.join("ost/accounts/first"),
            "0.6.3",
            None,
        );
        assert!(pasted.join(PIC).exists());
        assert!(!state.join(CLEANUP_MARK).exists());
        let _ = std::fs::remove_dir_all(&state);
        let _ = std::fs::remove_dir_all(&cache);
    }

    /// This profile's own folder: what its drafts or outbox name stays,
    /// another profile's folder isn't looked at.
    #[test]
    fn its_own_unnamed_files_go_at_start() {
        let (state, cache) = (tmp("state-o"), tmp("cache-o"));
        let root = cache.join("ost/accounts/p-work");
        let other = cache.join("ost/accounts/first/pasted");
        std::fs::create_dir_all(root.join("pasted")).unwrap();
        std::fs::create_dir_all(root.join("recordings")).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        old_file(&root.join("pasted").join(PIC), 1);
        old_file(&root.join("pasted").join(PIC2), 1);
        old_file(&root.join("recordings/clip-1.mp4"), 1);
        old_file(&other.join(PIC3), 1);
        let drafts = state.join("drafts-work.json");
        std::fs::write(
            &drafts,
            format!("{{\"c\":{{\"media\":[{{\"path\":\"{PIC2}\"}}]}}}}"),
        )
        .unwrap();
        std::fs::write(state.join(CLEANUP_MARK), "0.6.3").unwrap();
        clean_up_at_start(
            &state,
            &[drafts, state.join("outbox-work.json")],
            &cache,
            &root,
            "0.6.3",
            None,
        );
        assert!(
            !root.join("pasted").join(PIC).exists() && !root.join("recordings/clip-1.mp4").exists()
        );
        assert!(root.join("pasted").join(PIC2).exists());
        assert!(other.join(PIC3).exists(), "another profile's own folder");
        let _ = std::fs::remove_dir_all(&state);
        let _ = std::fs::remove_dir_all(&cache);
    }
}
