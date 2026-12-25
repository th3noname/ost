// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The unread count on OST's taskbar entry where the desktop draws app
//! badges itself: the Unity launcher API (`com.canonical.Unity.LauncherEntry`),
//! which KDE Plasma's task manager, Ubuntu's dock and GNOME's Dash to
//! Dock show as a count on the app's button. It carries Teams' taskbar
//! count (the app bar's unread total); the window icon carries Teams' full
//! overlay for taskbars that show window icons (src/native.cpp).
//!
//! As other apps do, OST sends the `Update` signal whenever the count
//! changes and answers `Query` (the current count) on the same object, so
//! a dock started after OST shows it too.
//!
//! The desktop matches the signal's `application://<id>.desktop` to an
//! installed desktop entry (Plasma's task manager drops it with "Failed to
//! find service for Unity Launcher" otherwise). OST's packages install
//! one; an OST run from a tarball, an AppImage or a build folder has none,
//! so OST writes its own entry (and icon) for the current user then, as
//! Telegram's portable build does ([`register_desktop_entry`]).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use zbus::{OwnedVariant, Variant};

const APP_ID: &str = "io.github.RandyNorthrup.ost";
const APP_URI: &str = "application://io.github.RandyNorthrup.ost.desktop";
const OBJECT_PATH: &str = "/com/canonical/unity/launcherentry/ost";
const INTERFACE: &str = "com.canonical.Unity.LauncherEntry";
/// Marks an entry OST wrote itself (it may rewrite that one, never another).
const GENERATED_KEY: &str = "X-OST-Generated=true";
/// The app's icon, as the packages install it.
const ICON_PNG: &[u8] = include_bytes!("../packaging/io.github.RandyNorthrup.ost.png");

/// The count last shown (what `Query` answers).
static COUNT: AtomicI64 = AtomicI64::new(0);

/// The launcher entry's properties for `count` (hidden at 0).
fn properties(count: i64) -> HashMap<&'static str, Variant<'static>> {
    let mut props = HashMap::new();
    props.insert("count", Variant::from(count.max(0)));
    props.insert("count-visible", Variant::from(count > 0));
    props
}

/// `com.canonical.Unity.LauncherEntry.Query`: the app's URI and its
/// current properties.
struct Entry;

#[zbus::interface(name = "com.canonical.Unity.LauncherEntry")]
impl Entry {
    fn query(&self) -> (String, HashMap<String, OwnedVariant>) {
        let props = properties(COUNT.load(Ordering::Relaxed))
            .into_iter()
            .filter_map(|(k, v)| OwnedVariant::try_from(v).ok().map(|v| (k.to_string(), v)))
            .collect();
        (APP_URI.to_string(), props)
    }
}

async fn connection() -> Option<&'static zbus::Connection> {
    static CONN: tokio::sync::OnceCell<Option<zbus::Connection>> =
        tokio::sync::OnceCell::const_new();
    CONN.get_or_init(|| async {
        match zbus::Connection::session().await {
            Ok(c) => {
                if let Err(e) = c.object_server().at(OBJECT_PATH, Entry).await {
                    tracing::debug!("launcher badge: Query not served: {e}");
                }
                Some(c)
            }
            Err(e) => {
                tracing::debug!("launcher badge: no session bus: {e}");
                None
            }
        }
    })
    .await
    .as_ref()
}

async fn emit(count: i64) {
    let Some(conn) = connection().await else {
        return;
    };
    if let Err(e) = conn
        .emit_signal(
            None::<()>,
            OBJECT_PATH,
            INTERFACE,
            "Update",
            &(APP_URI, properties(count)),
        )
        .await
    {
        tracing::debug!("launcher badge: {e}");
    }
}

/// Show `count` on the launcher entry (hidden at 0).
pub async fn update(count: i64) {
    COUNT.store(count.max(0), Ordering::Relaxed);
    emit(count).await;
}

/// Send the current count again (after the desktop learned of a new
/// desktop entry: it ignored the earlier signals).
async fn resend_later() {
    for secs in [5, 20] {
        tokio::time::sleep(std::time::Duration::from_secs(secs)).await;
        emit(COUNT.load(Ordering::Relaxed)).await;
    }
}

/// `$XDG_DATA_HOME` (default ~/.local/share), then `$XDG_DATA_DIRS`
/// (default /usr/local/share:/usr/share), as the XDG base directory
/// specification orders them.
fn data_dirs() -> (Option<PathBuf>, Vec<PathBuf>) {
    let home = std::env::var_os("XDG_DATA_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    let dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".to_string());
    let dirs = dirs
        .split(':')
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .collect();
    (home, dirs)
}

/// The binary a generated entry starts (its `Exec`), read back the way
/// desktop environments read it: the value as a desktop-entry string
/// (`\\` is `\`, `\s` a space…), then its first argument (inside quotes
/// `\x` stands for x), then `%%` for `%`.
fn entry_exec(text: &str) -> Option<PathBuf> {
    let raw = text.lines().find_map(|l| l.strip_prefix("Exec="))?.trim();
    let mut value = String::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            value.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => value.push(' '),
            Some('n') => value.push('\n'),
            Some('t') => value.push('\t'),
            Some('r') => value.push('\r'),
            Some('\\') => value.push('\\'),
            Some(o) => {
                value.push('\\');
                value.push(o);
            }
            None => value.push('\\'),
        }
    }
    let arg = match value.strip_prefix('"') {
        Some(rest) => {
            let mut arg = String::new();
            let mut chars = rest.chars();
            while let Some(c) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => arg.extend(chars.next()),
                    c => arg.push(c),
                }
            }
            arg
        }
        None => value
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_string(),
    };
    let mut path = String::new();
    let mut chars = arg.chars().peekable();
    while let Some(c) = chars.next() {
        path.push(c);
        if c == '%' && chars.peek() == Some(&'%') {
            chars.next();
        }
    }
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// `exe` as the desktop entry specification has it in `Exec`: quoted, with
/// `"`, `` ` ``, `$` and `\` escaped inside the quotes, then every `\`
/// doubled again because the value is itself an escaped string. None for a
/// path an entry can't hold: not UTF-8, control characters, or `%` (the
/// specification's `%%` launches, but GLib looks for a binary named with
/// the `%%` and drops the entry; a single `%` would be a field code).
fn exec_value(exe: &Path) -> Option<String> {
    let path = exe.to_str()?;
    if path.chars().any(|c| c.is_control() || c == '%') {
        return None;
    }
    let mut arg = String::from("\"");
    for c in path.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                arg.push('\\');
                arg.push(c);
            }
            c => arg.push(c),
        }
    }
    arg.push('"');
    Some(arg.replace('\\', "\\\\"))
}

/// The link schemes OST takes (TASK-0369), as the packaged entry's
/// `MimeType` line has them: Teams' own msteams: and web+msteams:.
const MIME_TYPES: &str = "MimeType=x-scheme-handler/msteams;x-scheme-handler/web+msteams;";

/// Teams' jump list Tasks (Schedule Meeting, New Message) as the entry's
/// actions, each a Teams link OST opens; the "Up next" meetings come
/// before them.
const JUMP_TASKS: &str = "ScheduleMeeting;NewMessage;";

/// One of Teams' jump list "Up next" meetings: its label ("7:32 PM -
/// Weekly sync") and the Teams link that opens it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpNext {
    pub label: String,
    pub link: String,
}

/// A link as an `Exec` argument: quoted (`"`, `` ` ``, `$`, `\` escaped),
/// `%` as `%%`, then escaped again as a string value. None for a link
/// with control characters.
fn link_arg(link: &str) -> Option<String> {
    if link.chars().any(char::is_control) || link.is_empty() {
        return None;
    }
    let mut arg = String::from("\"");
    for c in link.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                arg.push('\\');
                arg.push(c);
            }
            '%' => arg.push_str("%%"),
            c => arg.push(c),
        }
    }
    arg.push('"');
    Some(arg.replace('\\', "\\\\"))
}

/// A `Name` value: one line, `\` escaped.
fn name_value(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .replace('\\', "\\\\")
}

/// The desktop entry OST writes for itself: the packaged entry's fields,
/// started with the binary (or AppImage) now running, with `%u` for the
/// Teams link the desktop passes, and Teams' jump list: the "Up next"
/// meetings, then Schedule Meeting and New Message.
fn entry_text(exe: &Path, up_next: &[UpNext]) -> Option<String> {
    entry_text_for(exe, up_next, None)
}

/// The same, its meetings opened in `profile`'s account (`OST_PROFILE`,
/// which routes a launch to that account's instance): the account whose
/// calendar they came from.
fn entry_text_for(exe: &Path, up_next: &[UpNext], profile: Option<&str>) -> Option<String> {
    let exec = exec_value(exe)?;
    // (Profile names are folder names; anything else is left out.)
    let account = profile
        .filter(|p| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        })
        .map(|p| format!("env OST_PROFILE={p} "))
        .unwrap_or_default();
    let meetings: Vec<(usize, &str, String)> = up_next
        .iter()
        .enumerate()
        .filter_map(|(i, m)| Some((i + 1, m.label.as_str(), link_arg(&m.link)?)))
        .collect();
    let ids: String = meetings
        .iter()
        .map(|(i, _, _)| format!("UpNext{i};"))
        .collect();
    let actions: String = meetings
        .iter()
        .map(|(i, label, link)| {
            format!(
                "[Desktop Action UpNext{i}]\nName={}\nExec={account}{exec} {link}\n\n",
                name_value(label)
            )
        })
        .collect();
    Some(format!(
        "[Desktop Entry]\nType=Application\nName=OST\nGenericName=Team chat and calls\n\
         Comment=Native client for Microsoft Teams chats, calls and meetings\n\
         Exec={exec} %u\nIcon={APP_ID}\nTerminal=false\n\
         Categories=Network;InstantMessaging;Chat;VideoConference;\n\
         {MIME_TYPES}\nStartupWMClass=ost-desktop\n{GENERATED_KEY}\n\
         Actions={ids}{JUMP_TASKS}\n\n\
         {actions}\
         [Desktop Action ScheduleMeeting]\nName=Schedule Meeting\nExec={exec} msteams:/l/meeting/new\n\n\
         [Desktop Action NewMessage]\nName=New Message\nExec={exec} msteams:/l/chat/0/0\n"
    ))
}

/// Whether an entry lists Teams' jump list tasks.
fn has_jump_tasks(text: &str) -> bool {
    text.lines()
        .any(|l| l.trim().starts_with("Actions=") && l.trim().ends_with(JUMP_TASKS))
}

/// Put Teams' "Up next" meetings in OST's own desktop entry (one it wrote
/// in the user's folder; a package's is never touched), rewriting it only
/// when they changed. Written owner-only (0600): its meetings' subjects
/// and join links are the account's (TASK-0995).
pub fn set_up_next(up_next: &[UpNext]) {
    rewrite_up_next(|_| true, up_next);
}

/// Take this profile's "Up next" meetings out of the entry (signed out, or
/// at quit with them over); another profile's stay.
pub fn clear_own_up_next() {
    if let Ok(mut last) = LAST_UP_NEXT.lock() {
        last.clear();
    }
    let me = teams_cli::config::profile();
    rewrite_up_next(|text| up_next_owner(text).is_some_and(|o| o == me), &[]);
}

/// At quit: the meetings over by now come out (those still to come stay,
/// for the launcher until OST runs again).
pub fn up_next_at_quit() {
    let now = jiff::Timestamp::now();
    let left: Vec<UpNext> = LAST_UP_NEXT
        .lock()
        .map(|l| {
            l.iter()
                .filter(|(end, _)| *end > now)
                .map(|(_, u)| u.clone())
                .collect()
        })
        .unwrap_or_default();
    let me = teams_cli::config::profile();
    rewrite_up_next(|text| up_next_owner(text).is_some_and(|o| o == me), &left);
}

/// The profile whose meetings the entry's "Up next" actions open (None
/// inside for the first account's), or None when it has none.
fn up_next_owner(text: &str) -> Option<Option<String>> {
    let mut in_up_next = false;
    for l in text.lines().map(str::trim) {
        if l.starts_with('[') {
            in_up_next = l.starts_with("[Desktop Action UpNext");
        } else if in_up_next && let Some(exec) = l.strip_prefix("Exec=") {
            return Some(
                exec.strip_prefix("env OST_PROFILE=")
                    .and_then(|r| r.split_once(' '))
                    .map(|(p, _)| p.to_string()),
            );
        }
    }
    None
}

/// Rewrite OST's own entry with `up_next` when `ours` says its text may be
/// changed.
fn rewrite_up_next(ours: impl Fn(&str) -> bool, up_next: &[UpNext]) {
    let (Some(home), _) = data_dirs() else {
        return;
    };
    let path = home.join(format!("applications/{APP_ID}.desktop"));
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    if !text.lines().any(|l| l.trim() == GENERATED_KEY) || !ours(&text) {
        return;
    }
    let Some(new) = entry_exec(&text)
        .and_then(|exe| entry_text_for(&exe, up_next, teams_cli::config::profile().as_deref()))
    else {
        return;
    };
    if new == text {
        // (Rights from before 0.6.3 made owner-only all the same.)
        teams_cli::private_fs::make_private(&path);
        return;
    }
    if let Err(e) = teams_cli::private_fs::write_private(&path, new.as_bytes()) {
        tracing::debug!("desktop entry not updated: {e}");
    }
}

/// The meetings last put in the entry, with their ends (for the quit).
static LAST_UP_NEXT: std::sync::Mutex<Vec<(jiff::Timestamp, UpNext)>> =
    std::sync::Mutex::new(Vec::new());

/// How many meetings Teams' jump list shows under "Up next".
const UP_NEXT_MAX: usize = 3;

/// [`up_next_with_ends`] without the ends.
#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
fn up_next_of(
    events: &[teams_cli::api::calendar::CalendarEvent],
    now: jiff::Timestamp,
) -> Vec<UpNext> {
    up_next_with_ends(events, now)
        .into_iter()
        .map(|(_, u)| u)
        .collect()
}

/// Today's meetings still to come or under way, as Teams' jump list shows
/// them: online meetings not cancelled, by start, "7:32 PM - Subject";
/// each with its end.
fn up_next_with_ends(
    events: &[teams_cli::api::calendar::CalendarEvent],
    now: jiff::Timestamp,
) -> Vec<(jiff::Timestamp, UpNext)> {
    let today = teams_cli::clock::local(now).date();
    let mut list: Vec<((jiff::Timestamp, jiff::Timestamp), UpNext)> = events
        .iter()
        .filter(|e| !e.is_cancelled && !e.is_all_day)
        .filter_map(|e| {
            let start = teams_cli::clock::parse_instant(&e.start_utc)?;
            let end = teams_cli::clock::parse_instant(&e.end_utc)?;
            // (Only a Teams meeting's join link: anything else would be a
            // broken action, or an option on OST's command line.)
            let link = e.join_url.clone().filter(|l| {
                matches!(
                    crate::teams_link::parse(l),
                    Some(
                        crate::teams_link::TeamsLink::Meeting { .. }
                            | crate::teams_link::TeamsLink::MeetingId { .. }
                            | crate::teams_link::TeamsLink::PersonalMeeting { .. }
                    )
                )
            })?;
            let local = teams_cli::clock::local(start);
            (end > now && local.date() == today).then(|| {
                let subject = if e.subject.is_empty() {
                    crate::backend::tr("No title")
                } else {
                    e.subject.clone()
                };
                (
                    (start, end),
                    UpNext {
                        label: format!(
                            "{} - {subject}",
                            teams_cli::api::regional::short_time(&local)
                        ),
                        link,
                    },
                )
            })
        })
        .collect();
    list.sort_by_key(|((s, _), _)| *s);
    list.into_iter()
        .take(UP_NEXT_MAX)
        .map(|((_, end), u)| (end, u))
        .collect()
}

/// Keep the entry's "Up next" meetings current: read today's calendar now
/// and every 15 minutes.
pub async fn keep_up_next() {
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    loop {
        let now = jiff::Timestamp::now();
        let started = teams_cli::auth::session();
        // Only a signed-in account's calendar: signed out, its meetings go
        // (TASK-0995).
        if !teams_cli::auth::has_credentials() {
            clear_own_up_next();
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            continue;
        }
        let tomorrow = teams_cli::clock::add_days(teams_cli::clock::local(now).date(), 1);
        let end = teams_cli::clock::local_earliest(tomorrow.at(0, 0, 0, 0))
            .map(|z| z.timestamp())
            .unwrap_or(now);
        let events = async {
            let client = teams_cli::api::client::TeamsClient::new().await?;
            // (Whole seconds: Graph refuses more than 7 fraction digits.)
            teams_cli::api::calendar::calendar_view(
                &client,
                &teams_cli::clock::iso_secs(now),
                &teams_cli::clock::iso_secs(end),
            )
            .await
        }
        .await;
        match events {
            Ok(ev) => {
                keep_read(started, up_next_with_ends(&ev, now), set_up_next);
            }
            Err(e) => tracing::debug!("up next meetings unavailable: {e:#}"),
        }
        tokio::time::sleep(std::time::Duration::from_secs(15 * 60)).await;
    }
}

/// A calendar read begun in sign-in session `started`: its meetings put
/// in the entry (`write`) and kept for the quit, only while that sign-in
/// holds; a sign-out (or another sign-in) meanwhile has cleared them, and
/// they never come back. Whether they were kept.
fn keep_read(
    started: u64,
    list: Vec<(jiff::Timestamp, UpNext)>,
    write: impl FnOnce(&[UpNext]),
) -> bool {
    teams_cli::auth::save_in_session(started, || {
        write(&list.iter().map(|(_, u)| u.clone()).collect::<Vec<_>>());
        if let Ok(mut last) = LAST_UP_NEXT.lock() {
            *last = list;
        }
    })
}

/// What [`register_desktop_entry`] should do, from what is installed.
#[derive(Debug, PartialEq, Eq)]
enum EntryPlan {
    /// An entry is installed (a package's, or OST's own that still works).
    Keep,
    /// Write OST's own entry.
    Write,
}

/// `installed`: the first entry with OST's id in the data directories,
/// with its text. OST writes its own only where there is none, or where
/// the one there is OST's own and its binary is gone (a moved AppImage,
/// a deleted build) or it is from before OST took Teams links or had
/// Teams' jump list tasks.
fn plan(installed: Option<&str>, exe_exists: impl Fn(&Path) -> bool) -> EntryPlan {
    match installed {
        None => EntryPlan::Write,
        Some(text) if text.lines().any(|l| l.trim() == GENERATED_KEY) => match entry_exec(text) {
            Some(p)
                if exe_exists(&p)
                    && text.lines().any(|l| l.trim() == MIME_TYPES)
                    && has_jump_tasks(text) =>
            {
                EntryPlan::Keep
            }
            _ => EntryPlan::Write,
        },
        Some(_) => EntryPlan::Keep,
    }
}

/// Make sure the desktop has a desktop entry for OST's app id, so its
/// task manager can show the unread badge (and the window its icon): see
/// the module notes. Not inside Flatpak or Snap, whose entries the
/// package exports.
pub fn register_desktop_entry() {
    if std::env::var_os("FLATPAK_ID").is_some()
        || std::env::var_os("SNAP").is_some()
        || Path::new("/.flatpak-info").exists()
    {
        return;
    }
    let (home, dirs) = data_dirs();
    let Some(home) = home else {
        return;
    };
    let file = format!("applications/{APP_ID}.desktop");
    let installed = std::iter::once(&home)
        .chain(dirs.iter())
        .map(|d| d.join(&file))
        .find(|p| p.is_file());
    let text = installed
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok());
    if installed.is_some() && text.is_none() {
        return;
    }
    if plan(text.as_deref(), |p| p.is_file()) == EntryPlan::Keep {
        return;
    }
    // A generated entry elsewhere than the user's own folder isn't OST's
    // to rewrite.
    let target = home.join(&file);
    if installed.as_ref().is_some_and(|p| p != &target) {
        return;
    }
    // From an AppImage, the AppImage itself (current_exe is inside its
    // mount, which is gone after it exits).
    let exe = match std::env::var_os("APPIMAGE") {
        Some(a) => PathBuf::from(a),
        None => match std::env::current_exe() {
            Ok(e) => e,
            Err(_) => return,
        },
    };
    let icon = format!("icons/hicolor/256x256/apps/{APP_ID}.png");
    let has_icon = std::iter::once(&home).chain(dirs.iter()).any(|d| {
        d.join(&icon).is_file()
            || d.join(format!("icons/hicolor/scalable/apps/{APP_ID}.svg"))
                .is_file()
    });
    let write = |path: &Path, bytes: &[u8]| -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Written beside, then moved into place: the desktop's watcher
        // never reads half a file.
        let tmp = path.with_extension("ost-tmp");
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, path)
    };
    if !has_icon && let Err(e) = write(&home.join(&icon), ICON_PNG) {
        tracing::warn!("desktop entry: icon not written: {e}");
    }
    let Some(text) = entry_text(&exe, &[]) else {
        tracing::warn!("desktop entry: not written: the binary's path can't be in one");
        return;
    };
    // Owner-only from the start (its Up next lines name meetings): a new
    // file 0600, synced and moved into place (TASK-0995).
    let written = target
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| teams_cli::private_fs::write_private(&target, text.as_bytes()));
    match written {
        Ok(()) => {
            tracing::info!("desktop entry: wrote {}", target.display());
            // The desktop's list of which app takes which link (its
            // msteams: handler); desktops that scan entries themselves
            // don't need it.
            if let Some(dir) = target.parent() {
                let mut cmd = std::process::Command::new("update-desktop-database");
                cmd.arg(dir)
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null());
                let _ = crate::backend::spawn_reaped(cmd);
            }
            crate::backend::runtime().spawn(resend_later());
        }
        Err(e) => tracing::warn!("desktop entry: not written: {e}"),
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn exec_is_read_quoted_or_bare() {
        assert_eq!(
            entry_exec("[Desktop Entry]\nExec=\"/opt/my apps/ost-desktop\"\n"),
            Some(PathBuf::from("/opt/my apps/ost-desktop"))
        );
        assert_eq!(
            entry_exec("Exec=ost-desktop %U\n"),
            Some(PathBuf::from("ost-desktop"))
        );
        assert_eq!(entry_exec("Name=OST\n"), None);
    }

    #[test]
    fn writes_only_where_no_working_entry_is() {
        let packaged = "[Desktop Entry]\nExec=ost-desktop\n";
        let ours = entry_text(Path::new("/home/u/OST.AppImage"), &[]).unwrap();
        assert_eq!(plan(None, |_| true), EntryPlan::Write);
        // A package's entry is never touched, whatever its Exec.
        assert_eq!(plan(Some(packaged), |_| false), EntryPlan::Keep);
        // OST's own: kept while its binary is there, rewritten once gone.
        assert_eq!(plan(Some(&ours), |_| true), EntryPlan::Keep);
        assert_eq!(plan(Some(&ours), |_| false), EntryPlan::Write);
        // One from before OST took Teams links is brought up to date.
        let older = ours
            .replace(&format!("{MIME_TYPES}\n"), "")
            .replace(" %u", "");
        assert_eq!(plan(Some(&older), |_| true), EntryPlan::Write);
        // One from before the jump list's tasks, too.
        let no_tasks = ours.replace(&format!("Actions={JUMP_TASKS}\n"), "");
        assert_eq!(plan(Some(&no_tasks), |_| true), EntryPlan::Write);
        // Its tasks open Teams' links with the same binary.
        assert!(ours.contains("[Desktop Action ScheduleMeeting]\nName=Schedule Meeting\nExec=\"/home/u/OST.AppImage\" msteams:/l/meeting/new\n"));
        assert!(ours.contains("[Desktop Action NewMessage]\nName=New Message\nExec=\"/home/u/OST.AppImage\" msteams:/l/chat/0/0\n"));
        // With "Up next" meetings it's still up to date.
        let meeting = UpNext {
            label: "7:32 PM - Sync".into(),
            link: "https://teams.microsoft.com/l/meetup-join/19%3ameeting_x".into(),
        };
        let with = entry_text(Path::new("/home/u/OST.AppImage"), &[meeting]).unwrap();
        assert_eq!(plan(Some(&with), |_| true), EntryPlan::Keep);
    }

    #[test]
    fn up_next_is_todays_online_meetings_not_over_by_start_three_at_most() {
        use teams_cli::api::calendar::CalendarEvent;
        let day = jiff::civil::date(2026, 12, 9);
        let at = |h: i8, m: i8| {
            teams_cli::clock::local_earliest(day.at(h, m, 0, 0))
                .unwrap()
                .timestamp()
        };
        let ev =
            |subject: &str, s: jiff::Timestamp, e: jiff::Timestamp, link: &str| CalendarEvent {
                subject: subject.into(),
                start_utc: teams_cli::clock::format(s, "%Y-%m-%dT%H:%M:%SZ"),
                end_utc: teams_cli::clock::format(e, "%Y-%m-%dT%H:%M:%SZ"),
                join_url: (!link.is_empty()).then(|| link.to_string()),
                ..Default::default()
            };
        let join = |n: &str| {
            format!(
                "https://teams.microsoft.com/l/meetup-join/19%3ameeting_{n}%40thread.v2/0?context=%7b%22Tid%22%3a%2272f988bf-86f1-41af-91ab-2d7cd011db47%22%2c%22Oid%22%3a%228b5d8b6a-36a5-4a18-a3a6-0dd1d6a6c0a8%22%7d"
            )
        };
        let now = at(10, 0);
        let mut cancelled = ev("Cancelled", at(11, 0), at(12, 0), &join("c"));
        cancelled.is_cancelled = true;
        let list = [
            ev("Later", at(15, 0), at(16, 0), &join("later")),
            ev("Over", at(8, 0), at(9, 0), &join("over")),
            ev("Now", at(9, 30), at(10, 30), &join("now")),
            ev("No link", at(11, 0), at(12, 0), ""),
            cancelled,
            // (Not a Teams meeting's link: no action for it.)
            ev("Zoom", at(10, 15), at(10, 45), "https://zoom.us/j/123"),
            ev("Flag", at(10, 20), at(10, 50), "--room"),
            ev("Soon", at(11, 0), at(11, 30), &join("soon")),
            ev("Late", at(17, 0), at(18, 0), &join("late")),
        ];
        let up = up_next_of(&list, now);
        let subjects: Vec<&str> = up
            .iter()
            .map(|u| u.label.split(" - ").nth(1).unwrap())
            .collect();
        assert_eq!(subjects, ["Now", "Soon", "Later"]);
        assert_eq!(up[0].link, join("now"));
        assert!(up[0].label.ends_with(" - Now"));
    }

    /// Whose meetings the entry holds, so a sign-out or a quit takes out
    /// only its own (TASK-0995).
    #[test]
    fn the_entry_says_whose_meetings_it_holds() {
        let m = [UpNext {
            label: "7:32 PM - Sync".into(),
            link: "https://teams.microsoft.com/l/meetup-join/19%3ameeting_x%40thread.v2/0".into(),
        }];
        let exe = Path::new("/opt/ost");
        assert_eq!(
            up_next_owner(&entry_text_for(exe, &m, Some("work2")).unwrap()),
            Some(Some("work2".into()))
        );
        assert_eq!(
            up_next_owner(&entry_text_for(exe, &m, None).unwrap()),
            Some(None)
        );
        // None to take out.
        assert_eq!(
            up_next_owner(&entry_text_for(exe, &[], Some("work2")).unwrap()),
            None
        );
    }

    /// A calendar read still under way at a sign-out never writes the
    /// account's meetings back after it (TASK-0995).
    #[test]
    fn a_read_from_before_a_sign_out_writes_nothing() {
        let meeting = UpNext {
            label: "9:00 AM - Plan".into(),
            link: "https://teams.microsoft.com/l/meetup-join/19%3ameeting_x%40thread.v2/0".into(),
        };
        let list = || vec![(jiff::Timestamp::now(), meeting.clone())];
        let now = teams_cli::auth::session();
        let mut wrote = false;
        assert!(!keep_read(now.wrapping_sub(1), list(), |_| wrote = true));
        assert!(!wrote, "a read from an earlier sign-in wrote its meetings");
        let mut written = Vec::new();
        assert!(keep_read(now, list(), |u| written = u.to_vec()));
        assert_eq!(written, vec![meeting]);
        LAST_UP_NEXT.lock().unwrap().clear();
    }

    #[test]
    fn up_next_meetings_come_first_as_actions_opening_their_links() {
        let list = [
            UpNext { label: "7:32 PM - Sync \\ plan".into(), link: "https://teams.microsoft.com/l/meetup-join/19%3ameeting_x%40thread.v2/0?context=%7b%22Tid%22%7d".into() },
            UpNext { label: "9:00 PM - Bad".into(), link: "https://x/\nrm".into() },
            UpNext { label: "10:00 PM - Wrap\nup".into(), link: "msteams:/l/meetup-join/19:a".into() },
        ];
        // A second account's meetings open in that account.
        let other = entry_text_for(Path::new("/opt/ost"), &list[..1], Some("work2")).unwrap();
        assert!(
            other.contains("Exec=env OST_PROFILE=work2 \"/opt/ost\" "),
            "{other}"
        );
        let odd = entry_text_for(Path::new("/opt/ost"), &list[..1], Some("a b;rm")).unwrap();
        assert!(!odd.contains("OST_PROFILE"), "{odd}");
        let text = entry_text(Path::new("/opt/ost"), &list).unwrap();
        // (A link an entry can't hold is left out.)
        assert!(
            text.contains("Actions=UpNext1;UpNext3;ScheduleMeeting;NewMessage;\n"),
            "{text}"
        );
        assert!(text.contains("[Desktop Action UpNext1]\nName=7:32 PM - Sync \\\\ plan\nExec=\"/opt/ost\" \"https://teams.microsoft.com/l/meetup-join/19%%3ameeting_x%%40thread.v2/0?context=%%7b%%22Tid%%22%%7d\"\n"), "{text}");
        assert!(text.contains("[Desktop Action UpNext3]\nName=10:00 PM - Wrap up\n"));
        assert!(!text.contains("UpNext2"));
        // Read back as the desktop does, the action's Exec starts OST.
        assert_eq!(entry_exec(&text), Some(PathBuf::from("/opt/ost")));
    }

    #[test]
    fn generated_exec_is_escaped_for_both_parsing_stages() {
        // Quoting inside the argument, then the desktop-entry string's own
        // escapes (every backslash doubled). The same paths were launched
        // through GLib's loader (Gio.DesktopAppInfo) to check them.
        let text = entry_text(Path::new("/tmp/a \"b\"/done/$x`y\\z"), &[]).unwrap();
        assert!(text.contains("Exec=\"/tmp/a \\\\\"b\\\\\"/done/\\\\$x\\\\`y\\\\\\\\z\" %u\n"));
        assert!(text.contains("MimeType=x-scheme-handler/msteams;"));
        assert!(text.contains(&format!("Icon={APP_ID}\n")));
        assert!(text.lines().any(|l| l == GENERATED_KEY));
        for p in [
            "/opt/my apps/ost-desktop",
            "/tmp/a \"b\"/done/$x`y\\z",
            "/home/u/OST.AppImage",
        ] {
            assert_eq!(
                entry_exec(&entry_text(Path::new(p), &[]).unwrap()),
                Some(PathBuf::from(p))
            );
        }
        // Paths an entry can't hold.
        assert!(entry_text(Path::new("/tmp/a\nb"), &[]).is_none());
        assert!(entry_text(Path::new("/tmp/100%done/ost-desktop"), &[]).is_none());
    }
}

#[cfg(test)]
#[path = "launcher_badge_more_tests.rs"]
mod more_tests;
