// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The QML-facing backend: one QObject that drives the OST engine.
//!
//! Engine calls are async and run on a shared Tokio runtime; results are
//! posted back to the Qt thread with `qt_thread().queue`, so properties are
//! only ever written on the Qt thread. Lists cross to QML as JSON strings,
//! which QML parses into its own models; this keeps the bridge small.

use std::collections::{HashMap, HashSet};
use std::pin::Pin;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use anyhow::Context;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use serde_json::{Value, json};
use teams_cli::api::{
    self,
    client::{TeamsClient, retry_throttled},
};

/// A folder from the user's XDG user dirs (`xdg-user-dir DESKTOP`).
fn xdg_user_dir(name: &str) -> Option<std::path::PathBuf> {
    let out = std::process::Command::new("xdg-user-dir")
        .arg(name)
        .envs(crate::qt_env::kept_envs())
        .output()
        .ok()?;
    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!p.is_empty()).then(|| std::path::PathBuf::from(p))
}

/// The Backend's Qt thread, so a second launch of OST (seen on another
/// thread) can ask this window to show itself.
static QT_THREAD: std::sync::OnceLock<cxx_qt::CxxQtThread<qobject::Backend>> =
    std::sync::OnceLock::new();

/// Ctrl went down while watched (main.rs, ost_ctrl_pressed).
pub fn request_ctrl_pressed() {
    if let Some(qt) = QT_THREAD.get() {
        let _ = qt.queue(|this| this.ctrl_pressed());
    }
}

/// Another launch of OST asked for this window (main.rs).
pub fn request_activate() {
    if let Some(qt) = QT_THREAD.get() {
        let _ = qt.queue(|this| this.activate_requested());
    }
}

/// Another account's "Activity in other accounts and orgs" picked one of
/// this account's chats: the window comes forward and opens it.
pub fn request_open_chat(thread_id: String, name: String) {
    if let Some(qt) = QT_THREAD.get() {
        let _ = qt.queue(move |mut this| {
            this.as_mut().activate_requested();
            this.as_mut().open_chat_requested(
                QString::from(thread_id.as_str()),
                QString::from(name.as_str()),
            );
        });
    }
}

/// How long a waiting Teams link waits for the push channel (in 250 ms
/// steps): 20 s, then it opens anyway (and says what failed).
const TEAMS_LINK_PUSH_WAIT_STEPS: u32 = 80;

/// A Teams link waiting for the window (TASK-0369): from the command line
/// or another launch (main.rs), taken once signed in (take_teams_link).
static TEAMS_LINK: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// A Teams link to open (an `msteams:` or https Teams link, read again by
/// teams_link::parse when taken): the window comes forward and QML takes it
/// once signed in. Before the window exists it waits.
pub fn request_open_link(link: String) {
    if let Ok(mut pending) = TEAMS_LINK.lock() {
        *pending = Some(link);
    }
    if let Some(qt) = QT_THREAD.get() {
        let _ = qt.queue(|mut this| {
            this.as_mut().activate_requested();
            this.as_mut().deliver_teams_link();
        });
    }
}

/// Where a profile's instance socket lives (main.rs listens on it), ""
/// for the default profile. Inside Flatpak, in the app's own runtime
/// folder, the one every instance of the app shares.
pub fn instance_socket_for(profile: &str) -> Option<std::path::PathBuf> {
    let runtime = std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    instance_socket_in(&runtime, std::env::var_os("FLATPAK_ID"), profile)
}

/// [`instance_socket_for`] in runtime folder `runtime`: only when that is
/// a real folder of this user's that no one else can enter (0700, as XDG
/// requires), so nobody else can put a socket of theirs where another
/// launch hands its links, or reach this one.
fn instance_socket_in(
    runtime: &std::path::Path,
    flatpak_id: Option<std::ffi::OsString>,
    profile: &str,
) -> Option<std::path::PathBuf> {
    if !teams_cli::private_files::users_own_dir(runtime) {
        static WARNED: std::sync::Once = std::sync::Once::new();
        WARNED.call_once(|| {
            tracing::warn!(
                "the runtime folder isn't this user's own or others can write to it: no single-instance socket"
            )
        });
        return None;
    }
    let mut dir = runtime.to_path_buf();
    if let Some(id) = flatpak_id.filter(|i| !i.is_empty()) {
        dir = dir.join("app").join(id);
    }
    Some(if profile.is_empty() {
        dir.join("ost-desktop.sock")
    } else {
        dir.join(format!("ost-desktop-{profile}.sock"))
    })
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod instance_socket_tests {
    use super::instance_socket_in;
    use std::os::unix::fs::PermissionsExt;

    /// The socket goes only in a runtime folder that is the user's own and
    /// not writable by others: not a shared folder, a link or a file.
    #[test]
    fn the_socket_needs_the_users_own_runtime_folder() {
        let base = std::env::temp_dir().join(format!("ost-instance-socket-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let run = base.join("run");
        std::fs::create_dir_all(&run).unwrap();
        std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(
            instance_socket_in(&run, None, ""),
            Some(run.join("ost-desktop.sock"))
        );
        assert_eq!(
            instance_socket_in(&run, Some("io.github.ost".into()), "test2"),
            Some(run.join("app/io.github.ost/ost-desktop-test2.sock"))
        );
        for mode in [0o777, 0o775, 0o757, 0o1777, 0o755, 0o750, 0o710, 0o701] {
            std::fs::set_permissions(&run, std::fs::Permissions::from_mode(mode)).unwrap();
            assert_eq!(instance_socket_in(&run, None, ""), None, "{mode:o}");
        }
        std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o700)).unwrap();
        let link = base.join("link");
        std::os::unix::fs::symlink(&run, &link).unwrap();
        assert_eq!(instance_socket_in(&link, None, ""), None);
        let file = base.join("file");
        std::fs::write(&file, "").unwrap();
        assert_eq!(instance_socket_in(&file, None, ""), None);
        assert_eq!(instance_socket_in(&base.join("missing"), None, ""), None);
        assert_eq!(instance_socket_in(std::path::Path::new(""), None, ""), None);
        std::fs::remove_dir_all(&base).unwrap();
    }
}

/// A running profile's instance socket (main.rs's), if one answers.
fn profile_socket(profile: &str) -> Option<std::os::unix::net::UnixStream> {
    std::os::unix::net::UnixStream::connect(instance_socket_for(profile)?).ok()
}

unsafe extern "C" {
    /// Close every open popup in every window but those with
    /// `keepOnMasking` set; how many (src/native.cpp; the Qt thread).
    fn ost_close_popups_for_masking() -> core::ffi::c_int;
    /// Put text (and its HTML form) on the clipboard (src/native.cpp).
    fn ost_set_clipboard(text: *const core::ffi::c_char, html: *const core::ffi::c_char);
    /// Route http(s) links through Backend::open_web_link, and the
    /// newline-separated `refused` schemes to Backend::refuse_link
    /// (native.cpp).
    fn ost_install_link_handler(backend: *mut core::ffi::c_void, refused: *const core::ffi::c_char);
    /// Put the picture in a file on the clipboard (src/native.cpp).
    fn ost_set_clipboard_image(path: *const core::ffi::c_char) -> bool;
    /// Save the clipboard's picture as a PNG (src/native.cpp).
    fn ost_save_clipboard_image(path: *const core::ffi::c_char) -> bool;
    /// A picture-only clipboard saved as a PNG for the compose box (1),
    /// none (0) or unreadable (-1), with its size (src/native.cpp).
    fn ost_save_clipboard_picture(
        path: *const core::ffi::c_char,
        width: *mut i32,
        height: *mut i32,
    ) -> i32;
    /// A picture scaled to fit `side`, as RGBA (src/native.cpp).
    fn ost_image_rgba(
        path: *const core::ffi::c_char,
        side: i32,
        out: *mut u8,
        cap: usize,
        width: *mut i32,
        height: *mut i32,
    ) -> bool;
    /// Teams' taskbar badge on the window icon (src/native.cpp): the
    /// unread count, or with none, the presence glyph of `kind`.
    fn ost_set_taskbar_badge(count: i32, kind: *const core::ffi::c_char);
    /// A cached picture as a round avatar PNG (src/native.cpp).
    fn ost_round_picture(
        src: *const core::ffi::c_char,
        dst: *const core::ffi::c_char,
        size: i32,
    ) -> bool;
    /// How the banner window can be placed (src/native.cpp).
    fn ost_banner_support() -> i32;
    /// A window's committed surface alpha bits (src/native.cpp).
    fn ost_window_alpha_bits(title: *const core::ffi::c_char) -> i32;
    /// Make the banner window a layer-shell surface (src/native.cpp).
    fn ost_banner_prepare(title: *const core::ffi::c_char) -> bool;
    /// Let the banner window take the keyboard, or refuse it (src/native.cpp).
    fn ost_banner_keys(title: *const core::ffi::c_char, on: bool, exclusive: bool);
    /// Put the banner window in a corner, on the output Settings pins
    /// where the desktop has no primary one (src/native.cpp).
    fn ost_banner_place(
        title: *const core::ffi::c_char,
        corner: *const core::ffi::c_char,
        margin: i32,
        output: *const core::ffi::c_char,
    );
    /// The banner's last placement: its output (or the compositor's
    /// choice) and the rule (src/native.cpp).
    fn ost_banner_output() -> *const core::ffi::c_char;
    /// Whether the desktop names a primary output (src/native.cpp).
    fn ost_banner_has_primary() -> bool;
    /// The Sharing control bar's window as a layer-shell surface (Wayland).
    fn ost_toolbar_prepare(title: *const core::ffi::c_char) -> bool;
    fn ost_toolbar_place(title: *const core::ffi::c_char, x: i32, y: i32);
    /// Annotate's window as an overlay layer-shell surface (Wayland).
    fn ost_overlay_prepare(title: *const core::ffi::c_char) -> bool;
    /// Where a window takes the pointer (all of it with w or h 0).
    fn ost_window_input_region(title: *const core::ffi::c_char, x: i32, y: i32, w: i32, h: i32);
}

/// The Sharing control bar's window title (Teams').
const SHARING_BAR_TITLE: &core::ffi::CStr = c"Sharing control bar";

/// The banner window's title (how native.cpp finds it).
const BANNER_WINDOW_TITLE: &core::ffi::CStr = c"OST notifications";
/// Teams' banner window sits 90 px from the top or bottom of the work area.
const BANNER_EDGE_MARGIN: i32 = 90;
use teams_cli::calling::call_request::{Applied, Op, OpQueue, Request};
use teams_cli::calling::incoming::{ActiveCall, CallAuth, IncomingCall};
use teams_cli::calling::outgoing::{self, OutgoingCall};
use teams_cli::calling::webrtc_audio::Reoffer;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qurl.h");
        type QUrl = cxx_qt_lib::QUrl;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, busy)]
        #[qproperty(bool, signed_in)]
        /// The machine is offline (NetworkManager): Teams' offline banner.
        #[qproperty(bool, network_offline)]
        /// No tray icon could be shown (no StatusNotifierItem host): closing
        /// the window then quits, as there'd be no way back or to Quit
        /// (TASK-0839).
        #[qproperty(bool, tray_missing)]
        #[qproperty(QString, user_name)]
        #[qproperty(QString, user_mail)]
        #[qproperty(QString, org_name)]
        #[qproperty(QString, status_text)]
        #[qproperty(bool, has_credentials)]
        /// Microsoft's sign-in page for the browser sign-in (Teams on the
        /// web's), shown in the sign-in screen's web view.
        #[qproperty(QString, sign_in_page)]
        /// A sign-in finished in the user's own browser with a code (OST's
        /// "Use a passkey from your browser or password manager", issue
        /// #402), as JSON: {state: "starting" | "waiting" | "failed", code,
        /// url, failure: "declined" | "expired" | "blocked" | "failed",
        /// detail}; "" when none.
        #[qproperty(QString, device_sign_in_json)]
        /// A silent renewal of the browser sign-in, loaded in a hidden web
        /// view on the same web profile; empty when none is running.
        #[qproperty(QString, renew_page)]
        /// The signed-in account is a personal Microsoft account (Teams
        /// for personal use): its profile menu and shell are Teams'
        /// personal ones.
        #[qproperty(bool, personal_account)]
        /// A personal account's meeting limits (minutes, people) from its
        /// authz licence: 60 and 100 on the free plan.
        #[qproperty(i32, meeting_minutes_limit)]
        #[qproperty(i32, meeting_people_limit)]
        /// A second personal account that just signed in, which Teams
        /// refuses ("Multiple personal accounts aren't supported in Teams
        /// yet."): {name, upn} as JSON, "" when none.
        #[qproperty(QString, personal_refused)]
        /// OST runs as a Teams Rooms device (the account has a Teams Rooms
        /// licence, or --room): the front-of-room home instead of the app.
        #[qproperty(bool, room_mode)]
        /// The room's name (its account's display name) for the home screen.
        #[qproperty(QString, room_name)]
        /// The room's QR code (Teams Rooms' home screen): rows of 0/1
        /// modules, renewed with each proximity salt.
        #[qproperty(QString, room_qr)]
        /// The meeting the room is in: its scheduled end (ISO 8601) from the
        /// meeting's details, for Teams Rooms' end-of-meeting auto exit.
        #[qproperty(QString, room_meeting_end)]
        /// Your dial plan was read (or couldn't be): a call's People
        /// picker shows its number row from then on (TASK-0347).
        #[qproperty(bool, dial_plan_ready)]
        /// The last status message save: {ok, message, pinned} or {ok, error}.
        #[qproperty(QString, status_note_result)]
        /// Your status message as the presence service has it: {text,
        /// html (mentions marked), pinned}.
        #[qproperty(QString, my_note_json)]
        /// When the status you set ends (ISO UTC), or "" (Teams' "Until …"
        /// for paused notifications).
        #[qproperty(QString, my_status_ends)]
        /// Your presence as the presence service pushes it (Teams'
        /// presenceUpdateEvent, with the minute poll behind it):
        /// {availability, activity, outOfOffice, focus, lastActive}; ""
        /// until the service first answers.
        #[qproperty(QString, my_presence_json)]
        /// The open profile card: Graph's profile with manager, reports,
        /// schedule, and presence {availability, activity, lastActive,
        /// note, outOfOffice, workLocation}; {loading} while it loads.
        #[qproperty(QString, profile_card_json)]
        /// The engagement-surface actions you've done (Teams' first-run
        /// tips): ["ThreadedChannelInteraction", …].
        #[qproperty(QString, esp_actions_json)]
        /// Where you work today ("Office", "Remote", or "").
        #[qproperty(QString, my_work_location)]
        /// Its building and how it was set: {"building": name or "",
        /// "buildingId": its Places id or "", "source":"VerifiedLocation" (workplace check-in),
        /// "ForcedLocation", "ScheduledLocation" or ""}.
        #[qproperty(QString, my_work_location_detail)]
        /// Names of people known only by MRI ({mri: name}), resolved on
        /// request (resolve_names), as Teams resolves a call event's author.
        #[qproperty(QString, people_names_json)]
        /// Your own MRI (`8:orgid:<oid>`, or a personal account's
        /// `8:live:…`; lowercase), once signed in.
        #[qproperty(QString, user_mri)]
        /// Your own object id (a work account's Entra id, lowercase), once
        /// signed in; from the account's identity, as userMri is.
        #[qproperty(QString, user_oid)]
        /// "Randy Northrup is typing" for the open chat, or "".
        /// Bumped when emoticon images or the catalogue arrive.
        #[qproperty(i32, emoticons_version)]
        /// The user's Recent emoticons (Teams' roamed recentReactions, else
        /// its defaults), as a JSON array of ids.
        #[qproperty(QString, recent_reactions_json)]
        /// The preferred skin tone (Teams' preferredSkinToneIndex): 0 for
        /// none, 1 light to 5 dark.
        #[qproperty(i32, skin_tone)]
        /// Customize reactions: "saving", "ok", "error" or empty.
        #[qproperty(QString, reaction_prefs_result)]
        /// Teams' in-app toast: `{id, text, intent}` (intent "success" or
        /// "error"); a new id each time.
        #[qproperty(QString, toast_json)]
        /// The user's quick reactions for the hover bar (Teams' roamed
        /// defaultMessageReactions, else its default four), as a JSON array.
        #[qproperty(QString, quick_reactions_json)]
        /// Your work-location detection policy (Teams maps
        /// teamsWorkLocationDetectionPolicy onto places settings):
        /// {detection: bool, userDefault: "Enabled"|"Disabled"|""}.
        #[qproperty(QString, work_location_policy_json)]
        /// The tenant's buildings from Places: {loading, buildings: [{id,
        /// name, city, state, country}], suggested: {id, name} (the
        /// building asked for by id, Teams' buildingById) or null, error}.
        #[qproperty(QString, buildings_json)]
        /// Teams Premium's trial: {policy, eligible, offered, entity,
        /// inTrial, daysLeft, starting, started, canceling, canceled, error}.
        #[qproperty(QString, premium_json)]
        /// Set by QML: whether the main window has focus (Teams only
        /// notifies for the open chat when it does not).
        #[qproperty(bool, window_active)]
        /// OST_SYSTEM_FRAME=1 keeps the desktop's own window frame instead
        /// of drawing Teams' title bar buttons.
        #[qproperty(bool, system_frame)]
        /// The status message's @ people (note_mention_people): {query,
        /// people: [{mri, name, mail}]}.
        #[qproperty(QString, note_people_json)]
        type Backend = super::BackendRust;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        /// Load the signed-in user and the chat list.
        #[qinvokable]
        fn refresh(self: Pin<&mut Backend>);

        /// Decide what to show at startup: the app, or the sign-in screen.
        #[qinvokable]
        fn start(self: Pin<&mut Backend>);

        /// Begin a sign-in: Microsoft's sign-in page appears in
        /// `signInPage`, and the app loads once it's done.
        #[qinvokable]
        fn begin_sign_in(self: Pin<&mut Backend>);

        /// Finish the sign-in in the user's own browser instead, where a
        /// passkey in the browser or a password manager can be used (issue
        /// #402): a device code, shown in `deviceSignInJson`, entered at
        /// Microsoft's page; the app loads once it's done.
        #[qinvokable]
        fn begin_device_sign_in(self: Pin<&mut Backend>);

        /// Stop the browser sign-in and go back to Microsoft's page in OST.
        #[qinvokable]
        fn cancel_device_sign_in(self: Pin<&mut Backend>);

        /// Forget the stored credentials and return to the sign-in screen.
        #[qinvokable]
        fn sign_out(self: Pin<&mut Backend>);

        /// The app-wide error line's dismiss (×): it goes (issue #671).
        #[qinvokable]
        fn dismiss_status(self: Pin<&mut Backend>);

        /// The refused second personal account's dialog was answered:
        /// "Open Teams on the web" (`open_web`) or Cancel. Either way the
        /// sign-in is dropped: an added account's window closes, the
        /// first account's sign-in starts over.
        #[qinvokable]
        fn dismiss_personal_refused(self: Pin<&mut Backend>, open_web: bool);

        /// Microsoft's work sign-in page refused the address typed in it
        /// ("You can't sign in here with a personal account"): when it is
        /// a personal Microsoft account's, the sign-in goes on with Teams'
        /// personal sign-in for it, as Teams desktop's sign-in takes both.
        #[qinvokable]
        fn sign_in_address_refused(self: Pin<&mut Backend>, address: &QString);
        /// The embedded pages' web profile storage name (one per OST
        /// profile).
        #[qinvokable]
        fn web_storage_name(self: &Backend) -> QString;

        /// Whether this build has the test harness (the `test-harness`
        /// feature): the QML hooks that run caller-supplied script check
        /// it as well as their flags.
        #[qinvokable]
        fn test_harness(self: &Backend) -> bool;
        /// Whether the conversation-open timing lines are on
        /// (`RUST_LOG=ost_perf=debug`, TASK-0457).
        #[qinvokable]
        fn perf_enabled(self: &Backend) -> bool;
        /// A conversation-open timing line from QML: its stage, how long
        /// it took and a count (no content).
        #[qinvokable]
        fn perf_mark(self: &Backend, stage: &QString, took_ms: f64, count: i32);
        /// A chat's row was clicked (the open's timing starts there).
        #[qinvokable]
        fn perf_click(self: &Backend);
        /// Hand the memory freed since the last trim back to the system, in
        /// the background (the app is idle or its window hidden; TASK-0492).
        #[qinvokable]
        fn trim_memory(self: &Backend, why: &QString);
        /// The working set back to the system, in the background: the
        /// allocator's free pages and the pages of the program's code and
        /// constants (nobody is using the app; TASK-0492).
        #[qinvokable]
        fn trim_working_set(self: &Backend, why: &QString);
        /// The same again, once the process holds `grown_mb` more than the
        /// last such trim left (work done while nobody uses the app;
        /// TASK-0492.01). Whether it trimmed.
        #[qinvokable]
        fn trim_working_set_if_grown(self: &Backend, why: &QString, grown_mb: f64) -> bool;
        /// Milliseconds since the user last used the app (a key, a click,
        /// the pointer moving over a window), or -1 when not known.
        #[qinvokable]
        fn ms_since_input(self: &Backend) -> f64;
        /// Test-harness builds: the allocator's memory in use, MB (arenas
        /// plus blocks mapped on their own), for the GIF memory check
        /// (TASK-0575); -1 otherwise.
        #[qinvokable]
        fn heap_in_use_mb(self: &Backend) -> f64;
        /// Test-harness builds: microseconds on a monotonic clock (from
        /// its first read), for timings finer than Date.now's 1 ms
        /// (PerfTest's callwin step, TASK-0492); -1 otherwise.
        #[qinvokable]
        fn clock_us(self: &Backend) -> f64;
        /// Test-harness builds (`--masked-meeting-test`, TASK-0642): a
        /// stand-in meeting that hides attendees' names, its people, chat,
        /// captions and transcript fed through the backend's own masking,
        /// for the walk that fails on any real name or photo (JSON: the
        /// names, ids and photo that must never show, and those that must).
        /// Nothing in other builds ("").
        #[qinvokable]
        fn harness_masked_meeting(self: Pin<&mut Backend>) -> QString;
        /// Test-harness builds: the accounts harness's command file
        /// (`OST_ACCOUNTS_CMD`), so a plain launch (one instance per
        /// account, as the switcher needs) can be driven; "" otherwise.
        #[qinvokable]
        fn accounts_cmd_file(self: &Backend) -> QString;
        /// Where the sign-in is kept: {storage: keyring|file|memory,
        /// optIn: the file opt-in is on, forced: OST_NO_KEYRING=1}.
        #[qinvokable]
        fn token_storage_json(self: &Backend) -> QString;
        /// Settings ▸ Accounts' "Stay signed in without a keyring" (keep
        /// the sign-in in a file readable only by you).
        #[qinvokable]
        fn set_allow_token_file(self: Pin<&mut Backend>, on: bool);

        /// The other accounts signed in on this device (Teams' Accounts and
        /// orgs), as JSON: [{profile, upn, name, objectId, availability}].
        #[qinvokable]
        fn other_accounts_json(self: Pin<&mut Backend>) -> QString;

        /// Teams' "Add another account": OST's sign-in for a new account
        /// in its own profile (a window of its own).
        #[qinvokable]
        fn add_account(self: Pin<&mut Backend>);

        /// "Switch to account …": that account's window (started if it
        /// isn't running).
        #[qinvokable]
        fn switch_account(self: Pin<&mut Backend>, profile: &QString);

        /// Keeps this account's presence in the device's account list.
        #[qinvokable]
        fn note_account_presence(self: Pin<&mut Backend>, availability: &QString);

        /// Teams' "Activity in other accounts and orgs": each other
        /// account with what its window last published, as JSON
        /// [{profile, upn, name, org, objectId, running, missed, items}].
        #[qinvokable]
        fn other_accounts_hub_json(self: Pin<&mut Backend>) -> QString;

        /// When what other_accounts_hub_json and pinned_orgs_json read last
        /// changed (its files' times, and which accounts' windows run): the
        /// hub reads them again only when this differs.
        #[qinvokable]
        fn hub_stamp(self: &Backend) -> QString;

        /// The orgs pinned to the app bar ("Pin this org"), in pin order,
        /// as JSON: another account's hub entry (as other_accounts_hub_json
        /// gives it), or {current: true, upn, name, org} for this one.
        #[qinvokable]
        fn pinned_orgs_json(self: Pin<&mut Backend>) -> QString;

        /// Pin or unpin an account's org (Teams' Pin this org / Unpin this
        /// org); false when two are pinned already.
        #[qinvokable]
        fn set_org_pinned(self: Pin<&mut Backend>, upn: &QString, on: bool) -> bool;

        /// Publish this account's summary for the other accounts' hubs
        /// (JSON {missed, items}).
        #[qinvokable]
        fn publish_hub(self: Pin<&mut Backend>, json: &QString);

        /// Open a chat (and message) in another account's window: that
        /// window comes forward and opens it, or the account is started.
        #[qinvokable]
        fn open_in_account(
            self: Pin<&mut Backend>,
            profile: &QString,
            thread_id: &QString,
            name: &QString,
        );

        /// Open a Teams link in another account's window (a Teams free
        /// meeting link in the personal account's): that window comes
        /// forward and opens it, or the account starts with it.
        #[qinvokable]
        fn open_link_in_account(self: Pin<&mut Backend>, profile: &QString, link: &QString);

        /// The personal account signed in next to this one, where Teams
        /// free meeting links open: JSON `{"found", "profile"}` (the first
        /// account's profile is "").
        #[qinvokable]
        fn personal_account_profile(self: Pin<&mut Backend>) -> QString;

        /// A sign-in web view is about to load `url` (`silent`: the hidden
        /// renewal's view). True when it's the browser sign-in's return
        /// address: the view must stop there, and the sign-in completes.
        #[qinvokable]
        fn sign_in_navigated(self: Pin<&mut Backend>, url: &QString, silent: bool) -> bool;

        /// Whether `url` is the browser sign-in's return address (a
        /// subframe going there is refused without answering the sign-in).
        #[qinvokable]
        fn sign_in_return_address(self: &Backend, url: &QString) -> bool;

        /// Renew the browser sign-in silently (Teams on the web's 24-hour
        /// sign-in) through `renewPage`; refreshes the app when done.
        #[qinvokable]
        fn renew_sign_in(self: Pin<&mut Backend>);

        /// The renewal page's main frame didn't load (`error_code`,
        /// Chromium's): the renewal ends without signing anybody out, and
        /// the next check tries again (TASK-1123).
        #[qinvokable]
        fn renew_page_failed(self: Pin<&mut Backend>, error_code: i32);

        /// `renew_sign_in` when the browser sign-in's refresh token is about
        /// to end (TASK-0492: until then the HTTPS refresh renews it).
        #[qinvokable]
        fn renew_sign_in_if_due(self: Pin<&mut Backend>);

        /// Qt WebEngine's libraries opened off the UI thread now, as ahead
        /// of a renewal (PerfTest's renew step; TASK-0492).
        #[qinvokable]
        fn preload_web_engine(self: Pin<&mut Backend>);

        /// Report Ctrl's next press once (`ctrlPressed`), or stop: a web
        /// app pinned at Ctrl+1 … 9 (TASK-0492).
        #[qinvokable]
        fn watch_ctrl(self: Pin<&mut Backend>, on: bool);

        /// Feedback (Report a problem / Give a compliment): the repo's new
        /// issue form filled in from `report_json` ({kind, text, area,
        /// context, share_logs, contact, files, dir, blank}) with only the
        /// text typed and the contact answer (GitHub gets them when the
        /// page opens), or with `blank` the empty form, the text then on
        /// the clipboard to paste; the rest (and the masked logs, when
        /// shared) is saved to `dir`'s report details file for the
        /// reporter to review and attach. Otherwise the first picture goes
        /// on the clipboard to paste.
        #[qinvokable]
        fn feedback_issue_url(self: Pin<&mut Backend>, report_json: &QString) -> QString;
        /// The title the filled-in issue form gets for `report_json`
        /// ({kind, text}).
        #[qinvokable]
        fn feedback_issue_title(self: &Backend, report_json: &QString) -> QString;
        /// The feedback repo's pages: "ideas" (Suggest a feature), "privacy",
        /// "privacy-feedback", "repo".
        #[qinvokable]
        fn feedback_link(self: &Backend, which: &QString) -> QString;
        /// The repo feedback goes to ("owner/name").
        #[qinvokable]
        fn feedback_repo(self: &Backend) -> QString;
        /// OST's English for a text shown in the app language (feedback
        /// context: reports to GitHub stay English).
        #[qinvokable]
        fn english_text(self: &Backend, text: &QString) -> QString;
        /// A duration as Teams writes it in the app language ("call":
        /// chat call rows, "history": Calls, "attendance").
        #[qinvokable]
        fn duration_text(self: &Backend, kind: &QString, seconds: i64) -> QString;
        /// Teams' suggested-reply feedback categories for these kinds of
        /// suggestions (a JSON list of kinds in, of labels out).
        #[qinvokable]
        fn smart_reply_feedback_categories(self: &Backend, kinds_json: &QString) -> QString;
        /// The GitHub issue for suggested-reply feedback ({categories,
        /// comment, kinds, attach, suggestions, last_message}): {url,
        /// folder}, the details (and the attached message) saved in
        /// `folder` for the reporter to review and attach.
        #[qinvokable]
        fn smart_reply_feedback_url(self: &Backend, json: &QString) -> QString;
        /// A folder for a feedback report's screenshots and files (created).
        #[qinvokable]
        fn feedback_dir(self: &Backend) -> QString;
        /// Help (F1): the categories with their articles (docs/help):
        /// [{id, title, description, articles: [{id, category, title,
        /// description, featured, body}]}].
        #[qinvokable]
        fn help_library(self: &Backend) -> QString;
        /// Help's search: the matching articles, best first.
        #[qinvokable]
        fn help_search(self: &Backend, query: &QString) -> QString;
        /// Open the feedback form from any window (feedback_requested).
        #[qinvokable]
        fn request_feedback(
            self: Pin<&mut Backend>,
            kind: &QString,
            area: &QString,
            context: &QString,
        );

        /// Put text on the clipboard (a code block's Copy) and say so.
        #[qinvokable]
        fn copy_text(self: Pin<&mut Backend>, text: &QString);
        /// Put a picture from OST's own picture cache (a path or file URL)
        /// on the clipboard and say so (the Shared tab's Copy image).
        #[qinvokable]
        fn copy_picture(self: Pin<&mut Backend>, path: &QString);
        /// Show Teams' in-app toast from QML (`intent`: "success", "error"
        /// or "" for neutral), as the backend's own toasts do through
        /// toastJson.
        #[qinvokable]
        fn show_toast(self: Pin<&mut Backend>, text: &QString, intent: &QString);
        /// A local file's size in bytes (-1 when it can't be read).
        #[qinvokable]
        fn file_size(self: &Backend, path: &QString) -> i64;
        /// Put HTML with its plain text on the clipboard (an event's Copy
        /// join details: the meeting's invitation, as Teams copies it).
        #[qinvokable]
        fn copy_html(self: Pin<&mut Backend>, html: &QString, text: &QString);
        /// Set where you work today ("Office", "Remote", or "" to clear),
        /// as Teams' Set work location.
        #[qinvokable]
        fn set_work_location_today(self: Pin<&mut Backend>, location: &QString);
        /// Workplace check-in over Wi-Fi: "off", "ask" (the switch was
        /// never set: Teams' first-run look-up only) or "on" (the
        /// work-location policy and Privacy's "Manage my work location"
        /// switch, TASK-0149/TASK-0249).
        #[qinvokable]
        fn set_work_location_detection(self: Pin<&mut Backend>, mode: &QString);
        /// Teams' regional formats in effect (read once: changes apply
        /// after a restart) as Qt format strings: {culture, shortDate,
        /// shortDateNoYear, longDate, longDateNoYear, shortTime, longTime,
        /// firstDayOfWeek}.
        #[qinvokable]
        fn regional_formats_json(self: Pin<&mut Backend>) -> QString;
        /// A moment (ms since the epoch) as a date with a numeric day,
        /// month and full year in the app language, as Teams' Intl
        /// `toLocaleString(undefined, {year, month, day: "numeric"})`
        /// shows it ("11/27/2026" in en-US; Settings ▸ About).
        #[qinvokable]
        fn numeric_date(self: &Backend, ms: f64) -> QString;
        /// The Fluent icons Teams mirrors in right-to-left languages (its
        /// icon library's flipInRtl), as a JSON list of name stems
        /// ("arrow-reply").
        #[qinvokable]
        fn rtl_flip_icons_json(self: Pin<&mut Backend>) -> QString;
        /// Settings ▸ General ▸ Language and regional formats: {followOs,
        /// appLanguage, dateFormat, timeFormat, languages: [{code, name,
        /// nativeName}], dateFormats, timeFormats: [{short, long}], os:
        /// {appLanguage, dateFormat, timeFormat}} (.NET patterns).
        #[qinvokable]
        fn regional_options_json(self: Pin<&mut Backend>) -> QString;
        /// Settings ▸ About OST ▸ Third party notice ▸ Desktop: OST's notices
        /// written out to the cache, as a local file URL to open.
        #[qinvokable]
        fn third_party_notices_url(self: &Backend) -> QString;
        /// A Teams ECS setting as JSON ("" when ECS doesn't set it).
        #[qinvokable]
        fn ecs_setting(self: &Backend, area: &QString, key: &QString) -> QString;
        /// Teams' RSVP flags for meeting chats and the mode a chat with a
        /// message now would have, as JSON (api::rsvp_settings_json; for the
        /// Settings page, TASK-0911).
        #[qinvokable]
        fn rsvp_settings_json(self: &Backend) -> QString;
        /// Teams' Refresh license and restart (Accounts and orgs): start OST
        /// again, which reads your licence and organisations afresh.
        #[qinvokable]
        fn restart_app(self: Pin<&mut Backend>);
        /// A newer OST is installed over the running one (its package was
        /// upgraded): Teams' "Update and restart" applies it.
        #[qinvokable]
        fn update_staged(self: &Backend) -> bool;
        /// Teams' Save and restart / Restart: keep the choices and start
        /// OST again.
        #[qinvokable]
        fn save_regional_and_restart(
            self: Pin<&mut Backend>,
            follow_os: bool,
            app_language: &QString,
            date_format: &QString,
            time_format: &QString,
        );

        /// Resolve these MRIs' names (a JSON list) into people_names_json.
        #[qinvokable]
        fn resolve_names(self: Pin<&mut Backend>, mris_json: &QString);
        /// The Diagnostic data viewer page: read its state, turn data
        /// viewing on or off, Connect.
        #[qinvokable]
        fn load_ddv(self: Pin<&mut Backend>);
        /// Voice isolation: load the voice profile's recording, and apply
        /// the noise suppression choice (getting its model ready).
        #[qinvokable]
        fn load_voice_isolation(self: Pin<&mut Backend>);
        #[qinvokable]
        fn apply_voice_isolation(self: Pin<&mut Backend>);
        /// The isolator's state now, as JSON ("" when it isn't running).
        #[qinvokable]
        fn voice_isolation_stats(self: &Backend) -> QString;
        #[qinvokable]
        fn set_ddv_enabled(self: Pin<&mut Backend>, on: bool);
        #[qinvokable]
        fn connect_ddv(self: Pin<&mut Backend>, connection: &QString);

        /// Teams' "Transfer to this device", once the call is connected:
        /// our other devices leave the call (removeParticipant, scope "all"
        /// with this endpoint); this one stays.
        #[qinvokable]
        fn remove_my_other_devices(self: Pin<&mut Backend>);

        /// Render the recorder's edit (`spec_json`: {segments: [{path,
        /// start_ms, end_ms}], music: {path, level} | null}) into one MP4;
        /// clip_rendered({path, duration, error}) follows.
        #[qinvokable]
        fn render_clip(self: Pin<&mut Backend>, spec_json: &QString);
        /// The recorder's Backdrops and Stickers panels: Microsoft's stock
        /// content (Hubble over AugLoop, as Stream asks for it).
        /// `searches_json`: [{query, pivot: "images"|"videos"|"stickers",
        /// category, pageSize}]; hubble_results(tag, [[{id, name, kind,
        /// thumb, url, width, height}], …]) follows.
        #[qinvokable]
        fn hubble_search(self: Pin<&mut Backend>, tag: &QString, searches_json: &QString);
        /// Test hook: write the newest decoded frame of a video stream
        /// ("self", "slot-2"…) to a PNG file, as decoded (no overlays).
        #[qinvokable]
        fn save_video_frame(self: &Backend, key: &QString, path: &QString) -> bool;
        /// Test hook: what the newest frame of a video stream is, without
        /// its picture: JSON {seq, width, height, sum} (sum: a checksum of
        /// its pixels, to tell frames apart), "" when there is none.
        #[qinvokable]
        fn video_frame_stats(self: &Backend, key: &QString) -> QString;
        /// The system's time zone (IANA name, "America/Los_Angeles").
        #[qinvokable]
        fn time_zone_name(self: Pin<&mut Backend>) -> QString;
        /// Green Screen's colour picking: your preview without effects.
        #[qinvokable]
        fn set_green_screen_picking(self: Pin<&mut Backend>, on: bool);
        /// The colour ("#RRGGBB", or "") at (`fx`, `fy`), 0–1 across your
        /// preview's picture.
        #[qinvokable]
        fn preview_color_at(self: Pin<&mut Backend>, fx: f64, fy: f64) -> QString;
        /// The backdrop colour Green Screen found ("#RRGGBB", or "").
        #[qinvokable]
        fn green_screen_detected(self: Pin<&mut Backend>) -> QString;

        /// The status message's @ people for `query` ("@" and what follows
        /// it) into note_people_json: Teams' top-N people for "@" alone,
        /// else its statusNote search (TASK-0439).
        #[qinvokable]
        fn note_mention_people(self: Pin<&mut Backend>, query: &QString);

        /// 32 hex characters from the OS's random source, for a secret a
        /// page must not guess (a console channel's prefix): QML's
        /// Math.random isn't meant for that.
        #[qinvokable]
        fn random_token(self: &Backend) -> QString;

    }

    #[auto_cxx_name]
    extern "RustQt" {
        /// A notification was clicked: bring the window forward.
        #[qsignal]
        fn activate_requested(self: Pin<&mut Backend>);

        /// The shared window's frame (logical pixels, the desktop's
        /// coordinates) and whether it shows; JSON {x, y, width, height,
        /// shown}, or {} when it isn't known.
        #[qsignal]
        fn shared_window_moved(self: Pin<&mut Backend>, json: QString);

        /// Qt WebEngine's libraries are open (preloaded ahead of the
        /// renewal): the renewal's page is compiled next, off the UI thread,
        /// and a renewal already due (`due`) starts once it is (TASK-0492).
        #[qsignal]
        fn web_engine_preloaded(self: Pin<&mut Backend>, due: bool);

        /// Ctrl went down while watched (`watch_ctrl`).
        #[qsignal]
        fn ctrl_pressed(self: Pin<&mut Backend>);

        /// Another account's hub asked this window to open a chat.
        #[qsignal]
        fn open_chat_requested(self: Pin<&mut Backend>, thread_id: QString, name: QString);

        /// A Teams link is waiting (take_teams_link): from the command
        /// line, the browser's "Join on the Teams app", or another launch.
        #[qsignal]
        fn teams_link_requested(self: Pin<&mut Backend>);

        /// The Wi-Fi check-in raised one of Teams' work location banners
        /// (TASK-0249): `firstRun` {building, placeId} or `deviceHome`
        /// {placeId}.
        #[qsignal]
        fn work_location_banner(self: Pin<&mut Backend>, kind: QString, json: QString);

        /// Some window asked for Feedback (Report a problem / Give a
        /// compliment): the main window opens the form.
        #[qsignal]
        fn feedback_requested(
            self: Pin<&mut Backend>,
            kind: QString,
            area: QString,
            context: QString,
        );

        /// A profile or team picture asked for with photo_for is ready.
        #[qsignal]
        fn photo_ready(self: Pin<&mut Backend>, id: QString);

        /// A name person_name looked up has come (`id` as it was asked).
        #[qsignal]
        fn person_name_ready(self: Pin<&mut Backend>, id: QString, name: QString);

        /// A file's preview picture asked for with file_thumbnail is ready.
        #[qsignal]
        fn thumbnail_ready(self: Pin<&mut Backend>, url: QString);

        /// Open a Word, Excel or PowerPoint file in OST (Office for the
        /// web in Teams' app host), as Teams' "Teams" choice does.
        #[qsignal]
        fn open_in_teams_requested(
            self: Pin<&mut Backend>,
            url: QString,
            name: QString,
            item_json: QString,
        );

        /// The Events app's request answered (events_request).
        #[qsignal]
        fn events_reply(self: Pin<&mut Backend>, id: QString, json: QString);

        /// The call window's Notes request answered (call_notes_request).
        #[qsignal]
        fn call_notes_reply(self: Pin<&mut Backend>, id: QString, json: QString);

        /// A render_clip finished: {path, duration, error}.
        #[qsignal]
        fn clip_rendered(self: Pin<&mut Backend>, json: QString);
        /// A hubble_search finished (an empty list per failed search).
        #[qsignal]
        fn hubble_results(self: Pin<&mut Backend>, tag: QString, json: QString);
        /// Open this chat in a window of its own (a notification, with
        /// Settings ▸ General's "Opening content" on New window).
        #[qsignal]
        fn open_chat_window_requested(self: Pin<&mut Backend>, chat_id: QString, name: QString);

        /// The tray asks for the window (its icon or the name row).
        #[qsignal]
        fn tray_show(self: Pin<&mut Backend>);
        /// The tray's Quit OST.
        #[qsignal]
        fn tray_quit(self: Pin<&mut Backend>);
        /// Show the tray icon (first call) and keep its badge and menu
        /// current: presence kind, the status label, "Name | Organisation".
        #[qinvokable]
        fn update_tray(
            self: Pin<&mut Backend>,
            kind: &QString,
            status_label: &QString,
            name_line: &QString,
        );

        /// The picture for "me", a user ("8:orgid:<oid>" or "<oid>") or a
        /// team ("team:<group id>"): a file URL, or "" for initials. Starts
        /// a download when needed and signals photo_ready when it lands.
        #[qinvokable]
        fn photo_for(self: Pin<&mut Backend>, id: &QString, name: &QString) -> QString;

        /// A person's display name ("8:orgid:<oid>" or "<oid>") if the
        /// session knows it; else "" and a lookup (their short profile),
        /// signalled with person_name_ready. An avatar whose name isn't
        /// known yet draws initials from it (TASK-0853).
        #[qinvokable]
        fn person_name(self: Pin<&mut Backend>, id: &QString) -> QString;

        /// A person's display name if the session knows it, else "": no
        /// lookup (an avatar's first frame; person_name looks up).
        #[qinvokable]
        fn known_person_name(self: &Backend, id: &QString) -> QString;

        /// Remember a person's name where the app shows it (the picture a
        /// profile card opens from), so the card names them at once.
        #[qinvokable]
        fn remember_person_name(self: &Backend, id: &QString, name: &QString);

        /// Whether `id` is known to have no picture (asked for already):
        /// SharePoint's dialogs then draw their grey figure, not initials.
        #[qinvokable]
        fn photo_absent(self: &Backend, id: &QString, name: &QString) -> bool;

        /// A file's preview picture, as Teams' search file cards show it
        /// (from its link): a file URL, or "" while it downloads (then
        /// thumbnail_ready) or when the file has none.
        #[qinvokable]
        fn file_thumbnail(self: Pin<&mut Backend>, url: &QString) -> QString;

        /// Teams' image for an emoticon or reaction key (`like`,
        /// `heart-tone2`, `1f603_…`) at one of Teams' asset sizes: a file URL,
        /// or "" until it has downloaded (emoticonsVersion then changes).
        #[qinvokable]
        fn emoticon_url(self: Pin<&mut Backend>, key: &QString, size: i32) -> QString;

        /// An emoticon's unicode character (its alt text when sent), or "".
        #[qinvokable]
        fn emoticon_unicode(self: &Backend, key: &QString) -> QString;

        /// A card image as a local file URL once downloaded (empty until
        /// then; emoticonsVersion changes when it lands).
        #[qinvokable]
        fn card_image(self: Pin<&mut Backend>, url: &QString) -> QString;

        /// Any picture an Image shows (TASK-0583): an https address through
        /// the engine's checked fetch, as a local file URL once downloaded
        /// (empty until then; emoticonsVersion changes when it lands);
        /// plain http is refused; a bundled asset, cache file, image:// or
        /// data: source is returned as it is. QML never loads a remote
        /// picture itself (desktop/tests/qml_remote_image.mjs).
        #[qinvokable]
        fn picture(self: Pin<&mut Backend>, url: &QString) -> QString;

        /// As picture, for an app catalog icon, which may be an SVG.
        #[qinvokable]
        fn app_picture(self: Pin<&mut Backend>, url: &QString) -> QString;

        /// A message's GIF or sticker (from Giphy or Teams' static content
        /// only) as a local file URL once downloaded, with the media size
        /// limit rather than a card picture's (empty until then;
        /// emoticonsVersion changes when it lands; TASK-0575).
        #[qinvokable]
        fn fun_image(self: Pin<&mut Backend>, url: &QString) -> QString;

        /// A message's GIF or sticker starts (`on`) or stops showing in a
        /// place: its file isn't deleted to make room while it shows.
        #[qinvokable]
        fn pin_fun_image(self: &Backend, url: &QString, on: bool);
        /// Teams' taskbar badge: the app bar's unread total on the window
        /// icon, else your presence glyph (kind as the tray's).
        #[qinvokable]
        fn set_taskbar_badge(self: &Backend, count: i32, kind: &QString);
        /// The call bar as Teams builds it from its layout config: `facts`
        /// (JSON, see teams_cli::calling::ubar::Facts), each control's
        /// width (JSON {name: px}), a divider's width and the middle slot's
        /// room. Returns JSON {bar, end, overflowed, more, onHold, movable}.
        #[qinvokable]
        fn ubar_arrange(
            self: &Backend,
            facts: &QString,
            widths: &QString,
            divider: f64,
            available: f64,
        ) -> QString;
        /// Teams' Share button: whether it's disabled and which tooltip it
        /// shows, from `facts` (JSON, see
        /// teams_cli::calling::share_gate::ShareFacts; Teams' calling
        /// settings are added here). Returns JSON {disabled, tip}.
        #[qinvokable]
        fn share_gate(self: &Backend, facts: &QString) -> QString;
        /// A click of the compact view's Minimize (Teams' call monitor):
        /// counts it as Teams does (call_monitor.rs) and says whether "Don't
        /// need the floating window?" shows now. The count is this
        /// account's on this device (desktop.json).
        #[qinvokable]
        fn call_monitor_minimized(self: &Backend, sharing: bool, lightweight: bool) -> bool;
        /// The suggestion showed: it never shows again.
        #[qinvokable]
        fn call_monitor_suggestion_handled(self: &Backend);
        /// Sharing just started from the call window at (x, y, width,
        /// height; width 0 when its place isn't known, as on Wayland):
        /// whether Teams would minimize it now (its compact view shows);
        /// `window` a window's share, else a screen's
        /// (call_monitor::minimize_on_share, the shared screen's place from
        /// the portal).
        #[qinvokable]
        fn share_minimizes(
            self: &Backend,
            x: f64,
            y: f64,
            width: f64,
            height: f64,
            window: bool,
        ) -> bool;
        /// A picker category's icon (Teams' 20 x 40 single-colour sprite):
        /// a file URL, or "" until it has downloaded.
        #[qinvokable]
        fn emoticon_category_icon(self: Pin<&mut Backend>, category_id: &QString) -> QString;
        /// Teams' emoticon catalogue for the picker, as JSON
        /// `[{title, emoticons: [{id, description, diverse}]}]`; "" until
        /// loaded (emoticonsVersion then changes).
        #[qinvokable]
        fn emoticon_catalog_json(self: Pin<&mut Backend>) -> QString;
        /// A reaction's name as Teams shows it ("Like", or the emoticon's
        /// description).
        #[qinvokable]
        fn emoticon_name(self: &Backend, key: &QString) -> QString;

        /// The compose box's `:` emoji suggestions for `query` (without its
        /// colons) in Teams' order, as JSON [{id, label, match_at,
        /// match_len, description, diverse}]; `exact` (a closing colon)
        /// finds only the emoticon named exactly that; `recent` (a JSON
        /// list of ids) ranks a tenth higher. "[]" until the catalogue is
        /// loaded.
        #[qinvokable]
        fn emoji_shortcodes(
            self: &Backend,
            query: &QString,
            exact: bool,
            recent: &QString,
        ) -> QString;
        /// The emoticon id a typed text emoticon (`:)`, `<3`) becomes, or "".
        #[qinvokable]
        fn text_emoticon(self: &Backend, typed: &QString) -> QString;

        /// An emoticon id in the preferred skin tone when it has tones
        /// (`{id}-tone{n}`), else the id.
        #[qinvokable]
        fn emoticon_toned(self: &Backend, key: &QString) -> QString;

        /// An emoticon id in a given skin tone when it has tones.
        #[qinvokable]
        fn emoticon_in_tone(self: &Backend, key: &QString, tone: i32) -> QString;

        /// Save the quick reactions (client ids, JSON) and the skin tone.
        #[qinvokable]
        fn save_reaction_prefs(self: Pin<&mut Backend>, slots_json: &QString, tone: i32);
        /// Teams' asset size for a named emoticon size ("medium", "small"…)
        /// on this screen.
        #[qinvokable]
        fn emoticon_size(self: &Backend, named: &QString, hidpi: bool) -> i32;

        /// Your tenant's id (web apps Teams embeds are told it).
        #[qinvokable]
        fn tenant_id(self: &Backend) -> QString;

        /// Tell the service you've done an engagement action (Teams'
        /// tracked actions), unless it knows already.
        #[qinvokable]
        fn record_engagement_action(self: Pin<&mut Backend>, action: &QString);

        /// `json` (JSON text) re-serialized for an inline script of a page
        /// OST builds (api::app_host::script_json: `<`, `>`, `&`, U+2028/9
        /// escaped), "null" for invalid JSON.
        #[qinvokable]
        fn script_json(self: &Backend, json: &QString) -> QString;
        /// Whether a Loop page's frame from `origin` may use the clipboard
        /// (Loop's own sites and the host page only, token_hosts.rs).
        #[qinvokable]
        fn loop_clipboard_allowed(self: &Backend, origin: &QString) -> bool;

        /// Help › Collect Support Files, as Teams: OST's log in an
        /// "OST Support Logs <time>" folder on the Desktop, then the Desktop opened.
        #[qinvokable]
        fn collect_support_files(self: &Backend);
        /// The call or sharing state changed: publish presence as Teams does
        /// (Busy/InACall in a call, DoNotDisturb/Presenting while sharing,
        /// Available after).
        #[qinvokable]
        fn sync_call_presence(self: &Backend);
        /// A meeting board's address in the Whiteboard tab: the stored
        /// address with Teams' parameters (`params` JSON: tabStart,
        /// correlation, initiator, meetingId, user, tenant).
        #[qinvokable]
        fn meeting_board_frame_url(self: &Backend, stored: &QString, params: &QString) -> QString;
        /// Move left / Move right for tab `index` of a channel meeting's
        /// page (`count` tabs, `shown` the JSON list of those in the row,
        /// `active` the open one, -1 for none), as Teams offers them:
        /// `{"left": <index it moves to> | null, "right": … | null}`
        /// (api::tab_add::meeting_tab_moves).
        #[qinvokable]
        fn meeting_tab_moves(
            self: &Backend,
            count: i32,
            shown: &QString,
            active: i32,
            index: i32,
        ) -> QString;
        /// Teams' Website configuration's error for a URL (empty when it's
        /// fine or empty).
        #[qinvokable]
        fn website_url_error(self: &Backend, url: &QString) -> QString;
        /// The Events app (docs/spec/events.md): `kind` discover, manage,
        /// features, create, overview or cancel; answered by events_reply
        /// with the same `id`.
        #[qinvokable]
        fn events_request(self: Pin<&mut Backend>, kind: &QString, id: &QString, payload: &QString);
        /// The call window's Notes: `kind` resolve (the shared link, Teams'
        /// meeting-notes service, or {create, title} to make them) or made
        /// (share a page just made); an invitation's page: meetingNotes (its
        /// notes, or with `make` Add an agenda's reserve) and meetingNotesMade
        /// (commit the page made); answered by call_notes_reply.
        #[qinvokable]
        fn call_notes_request(
            self: Pin<&mut Backend>,
            kind: &QString,
            id: &QString,
            payload: &QString,
        );

        /// Open http(s) links in the browser chosen in Settings ▸ Files and
        /// links (Qt's handler for http and https once install_link_handler
        /// has run, for what reaches QDesktopServices directly, such as a
        /// web view's external link).
        #[qinvokable]
        fn open_web_link(self: &Backend, url: &QUrl);

        /// The Teams link waiting to be opened (TASK-0369; teams_link.rs),
        /// once: `{kind, …}` as JSON, "" when there's none.
        #[qinvokable]
        fn take_teams_link(self: &Backend) -> QString;

        /// Signal teams_link_requested for a waiting Teams link once the
        /// push channel is up (a meeting's preheat and Join with an ID
        /// need it; right after a start it can still be connecting).
        #[qinvokable]
        fn deliver_teams_link(self: Pin<&mut Backend>);

        /// Where a Teams link leads in OST (teams_link.rs): `{kind, …}`,
        /// "" for anything that isn't a Teams link.
        #[qinvokable]
        fn teams_link_json(self: &Backend, url: &QString) -> QString;

        /// Qt's handler for every other scheme the desktop would start an
        /// app for (file:, smb:, other apps' custom schemes): logs and
        /// drops the link (issue #34; link_gate.rs).
        #[qinvokable]
        fn refuse_link(self: &Backend, url: &QUrl);

        /// Make open_web_link Qt's handler for http and https, and
        /// refuse_link for the desktop's other schemes.
        #[qinvokable]
        fn install_link_handler(self: Pin<&mut Backend>);

        /// The one way QML opens a link outside the app (issue #34): web
        /// links in the chosen browser, mailto: and tel: in the desktop's
        /// app; every other scheme is refused and logged. True when opened.
        #[qinvokable]
        fn open_external(self: &Backend, url: &QString) -> bool;

        /// A link from content as an escaped href value, or "" when
        /// open_external would refuse it (cards then show the text without
        /// a link).
        #[qinvokable]
        fn link_href(self: &Backend, url: &QString) -> QString;

        /// HTML from a card (an app's link card, a connector card) as it
        /// may go into rich text: the engine's one sanitizer for HTML from
        /// outside, keeping a card's paragraphs, emphasis, lists and links
        /// (security review H-04).
        #[qinvokable]
        fn safe_card_html(self: &Backend, html: &QString) -> QString;

        /// A rich body (an event's, a template's) as it may go into rich
        /// text after QML has edited it: html_safe's rich policy run again
        /// on the result, so no edit made after the engine's own pass can
        /// add markup (TASK-0582).
        #[qinvokable]
        fn safe_rich_html(self: &Backend, html: &QString) -> QString;

        /// Whether a link preview's picture is one Teams shows (its URL
        /// proxy and media hosts: url_preview::thumbnail_allowed); any
        /// other gets the link placeholder and isn't fetched.
        #[qinvokable]
        fn preview_picture_allowed(self: &Backend, url: &QString) -> bool;

        /// Open a local file or folder OST saved itself (a download, a
        /// printed page, feedback details), as a path or a file:// URL, in
        /// the desktop's app for it. True when it exists and was opened.
        #[qinvokable]
        fn open_local_path(self: &Backend, path: &QString) -> bool;

        /// "Always open web links in:": Teams' choices this desktop has
        /// ("Default browser", and "Microsoft Edge" when it is installed).
        #[qinvokable]
        fn web_browsers(self: &Backend) -> QString;

        /// Change an event's title and time (UTC).
        #[qinvokable]
        fn update_event(
            self: Pin<&mut Backend>,
            id: &QString,
            subject: &QString,
            start_utc: &QString,
            end_utc: &QString,
        );

        /// Delete an event (cancels a meeting you organise).
        #[qinvokable]
        fn delete_event(self: Pin<&mut Backend>, id: &QString);

        /// Create a calendar event (UTC times); optionally a Teams meeting.
        /// Attendees: comma- or semicolon-separated e-mail addresses.
        #[qinvokable]
        fn create_event(
            self: Pin<&mut Backend>,
            subject: &QString,
            start_utc: &QString,
            end_utc: &QString,
            attendees: &QString,
            teams_meeting: bool,
        );

        /// Set your status ("Available", "Busy", "DoNotDisturb",
        /// "BeRightBack", "Away", "Offline"), or "Reset".
        #[qinvokable]
        fn set_my_status(self: Pin<&mut Backend>, status: &QString);
        /// Set your status until a Duration choice (Teams' Duration page).
        #[qinvokable]
        fn set_my_status_until(
            self: Pin<&mut Backend>,
            status: &QString,
            duration: &QString,
            custom: &QString,
        );
        /// Set or clear your status message (Teams' Set status message).
        #[qinvokable]
        fn set_status_note(
            self: Pin<&mut Backend>,
            message: &QString,
            pinned: bool,
            clear_after: &QString,
            custom: &QString,
        );

        /// Ask for someone's profile card to open (a picture or name was
        /// clicked), with what the opener knows of them (`name`, `presence`;
        /// either may be empty): the card's first frame shows it while the
        /// card loads (TASK-0853).
        #[qinvokable]
        fn request_profile(
            self: Pin<&mut Backend>,
            mri: &QString,
            name: &QString,
            presence: &QString,
        );
        #[qsignal]
        fn profile_requested(
            self: Pin<&mut Backend>,
            mri: QString,
            name: QString,
            presence: QString,
        );
        /// Load someone's profile card (an MRI "8:orgid:…" or object id)
        /// into profile_card_json.
        #[qinvokable]
        fn load_profile_card(self: Pin<&mut Backend>, who: &QString);
        /// A notification went out: flash the taskbar (if that's on).
        #[qsignal]
        fn flash_requested(self: Pin<&mut Backend>);
        /// Show Teams' notification banner (NotificationBanners.qml): a JSON
        /// object {id, kind ("standard", "msn", "test"), title, subtitle,
        /// text, chatId, chatName, messageId, senderMri, senderName, urgent,
        /// quickReply, seconds, silent, actions:[{id, label}]}.
        #[qsignal]
        fn banner_requested(self: Pin<&mut Backend>, json: QString);
        /// Whether OST draws its own banners here: 2 on X11, 1 on Wayland
        /// with a layer shell, 0 (the desktop's notifications instead).
        #[qinvokable]
        fn banner_support(self: &Backend) -> i32;
        /// The surface alpha bits the window titled `title` committed (-2:
        /// no such window): 0 for OST's opaque windows, 8 for its
        /// see-through overlays (TASK-0860; the harness checks it).
        #[qinvokable]
        fn window_alpha_bits(self: &Backend, title: &QString) -> i32;
        /// Make the (not yet shown) banner window a layer-shell surface.
        #[qinvokable]
        fn prepare_banner_window(self: &Backend) -> bool;
        /// Let the banner window take the keyboard (`on`) or refuse it;
        /// `exclusive` when Ctrl+Alt+T asked (wlroots: held until it lets
        /// go, TASK-0802).
        #[qinvokable]
        fn banner_window_keys(self: &Backend, on: bool, exclusive: bool);
        /// Put the banner window in Teams' place for `corner` (BR, TR, BL,
        /// TL).
        #[qinvokable]
        fn place_banner_window(self: &Backend, corner: &QString);
        /// Where the banner went last and why ("DP-2 (KDE's primary
        /// output; ...)", "the compositor's choice (no primary output;
        /// ...)"); empty before the first.
        #[qinvokable]
        fn banner_output(self: &Backend) -> QString;
        /// Whether the desktop names a primary output (X11, KDE Plasma):
        /// where it doesn't (Hyprland, sway), Settings offers to pin the
        /// banner to one (desktop.json `bannerOutput`).
        #[qinvokable]
        fn banner_has_primary(self: &Backend) -> bool;
        /// Annotate's window (titled `title`): an overlay above everything.
        #[qinvokable]
        fn prepare_annotation_overlay(self: &Backend, title: &QString) -> bool;
        /// Where the window titled `title` takes the pointer (w or h 0:
        /// everywhere).
        #[qinvokable]
        fn set_window_input_region(self: &Backend, title: &QString, x: i32, y: i32, w: i32, h: i32);
        /// Keep the window titled `title` out of screen shares (KWin's
        /// excludeFromCapture), as Teams' annotation window is.
        #[qinvokable]
        fn exclude_window_from_capture(self: &Backend, title: &QString);
        /// Where the screen being shared sits on the desktop, as the portal
        /// says: JSON {x, y, width, height} (logical pixels), or "" when it
        /// isn't known (a window's share, or a portal that doesn't say).
        #[qinvokable]
        fn shared_screen_json(self: &Backend) -> QString;
        /// What the portal says the running share shows: "screen",
        /// "window", or "" (not known).
        #[qinvokable]
        fn shared_source_type(self: &Backend) -> QString;
        /// Follow the window being shared (named by the portal's restore
        /// data, found and followed through KWin's scripting): its frame
        /// comes as shared_window_moved, until untrack_shared_window.
        #[qinvokable]
        fn track_shared_window(self: Pin<&mut Backend>);
        #[qinvokable]
        fn untrack_shared_window(self: Pin<&mut Backend>);
        /// Keep OST's own caption-less surface at (x, y, width, height)
        /// out of screen shares (KWin's excludeFromCapture): a layer-shell
        /// surface has no title for exclude_window_from_capture to match.
        #[qinvokable]
        fn exclude_surface_from_capture(self: &Backend, x: i32, y: i32, width: i32, height: i32);
        /// A notification was opened: its chat, where Settings ▸ General ▸
        /// Opening content says (a window of its own, or the main window).
        #[qinvokable]
        fn open_from_notification(self: Pin<&mut Backend>, chat_id: &QString, chat_name: &QString);
        /// A meeting-started notification's Join.
        #[qinvokable]
        fn join_from_notification(self: Pin<&mut Backend>, chat_id: &QString, chat_name: &QString);
        /// Read your work-location detection policy.
        #[qinvokable]
        fn load_work_location_policy(self: Pin<&mut Backend>);
        /// Load the tenant's buildings (Places), for the stationary
        /// device location, and the building `suggested_id` names
        /// (the check-out banner's; "" for none).
        #[qinvokable]
        fn load_buildings(self: Pin<&mut Backend>, suggested_id: &QString);
        /// The stationary location list for a search, as Teams':
        /// {suggested: [{id, name}] (the loaded suggested building, then
        /// your office building `office_id`/`office_name` when another),
        /// all: [{id, name}]}, only buildings the search matches.
        #[qinvokable]
        fn building_options(
            self: &Backend,
            query: &QString,
            office_id: &QString,
            office_name: &QString,
        ) -> QString;
        /// Read whether Teams Premium's trial can be started.
        #[qinvokable]
        fn load_premium(self: Pin<&mut Backend>);
        /// Start Teams Premium's trial (Teams' Start trial).
        #[qinvokable]
        fn start_premium_trial(self: Pin<&mut Backend>);
        /// Cancel Teams Premium's trial (Teams' Cancel trial).
        #[qinvokable]
        fn cancel_premium_trial(self: Pin<&mut Backend>);
        /// The title bar's Premium pill showed: keep the device's marks
        /// for it (Teams writes them only once the pill renders).
        #[qinvokable]
        fn premium_pill_shown(self: Pin<&mut Backend>);
        /// Where the face capture saves a photo named `name` (a private
        /// cache folder).
        #[qinvokable]
        fn capture_path(self: &Backend, name: &QString) -> QString;
        /// The desktop's app for Word files (its name), empty when there
        /// is none: Settings ▸ Files and links offers "Desktop app" then.
        #[qinvokable]
        fn office_app_name(self: Pin<&mut Backend>) -> QString;

        /// A file for the clip recorder in OST's cache (ost/recordings,
        /// owner-only): the path to write `name` to.
        #[qinvokable]
        fn recorder_file(self: Pin<&mut Backend>, name: &QString) -> QString;
        /// Remove one of the recorder's files (a discarded recording).
        #[qinvokable]
        fn remove_recorder_file(self: Pin<&mut Backend>, path: &QString);
        /// The recorder's Download recording: a copy in Downloads.
        #[qinvokable]
        fn save_recording(self: Pin<&mut Backend>, path: &QString);
    }

    impl cxx_qt::Threading for Backend {}
    impl cxx_qt::Constructor<()> for Backend {}
}

// Match a MediaCall (below) either way: the domains use it too, so it is
// defined before their modules.
macro_rules! either {
    ($self:expr, $c:ident => $e:expr) => {
        match $self {
            MediaCall::Answered($c) => $e,
            MediaCall::Placed($c) => $e,
        }
    };
}

// The Backend's domain QObjects (docs/desktop-backend.md): each is a QML
// object of its own (Main.qml), registered in its slot when made.
#[path = "backend_app_host.rs"]
mod app_host;
#[path = "backend_calendar.rs"]
mod calendar;
#[path = "backend_calendar_logic.rs"]
mod calendar_logic;
#[path = "backend_calling.rs"]
pub(crate) mod calling;
#[path = "backend_calling_logic.rs"]
mod calling_logic;
#[path = "backend_identity_mask.rs"]
pub(crate) mod identity_mask;
#[cfg(feature = "test-harness")]
#[path = "backend_identity_mask_walk.rs"]
mod identity_mask_walk;
use calling_logic::ReofferStep;
#[path = "backend_chat.rs"]
mod chat;
#[path = "backend_chat_logic.rs"]
mod chat_logic;
use chat::CHAT;
#[path = "backend_files.rs"]
mod files;
#[path = "backend_files_logic.rs"]
mod files_logic;
#[path = "backend_settings.rs"]
mod settings;
#[path = "backend_settings_logic.rs"]
mod settings_logic;
use files::FILES;
use settings::SETTINGS_BACKEND;
#[path = "backend_domain.rs"]
pub(crate) mod domain;
#[path = "backends_registry.rs"]
mod registry;
use calendar::CALENDAR;
use calling::{CALL, CallRust};

domain::domain_slot!(BACKEND, qobject::Backend);

impl cxx_qt::Constructor<()> for qobject::Backend {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = ();

    fn route_arguments(_: ()) -> ((), (), ()) {
        ((), (), ())
    }

    fn new(_: ()) -> BackendRust {
        BackendRust::default()
    }

    fn initialize(self: Pin<&mut Self>, _: ()) {
        BACKEND.register(self);
        // A group chat's own picture seen for the first time, or changed
        // (by anyone): its picture is read again (TASK-0611).
        api::on_thread_picture_changed(|thread| {
            let chat = thread.to_string();
            BACKEND.queue(move |b| b.check_chat_picture(&chat));
        });
    }
}

impl Drop for BackendRust {
    fn drop(&mut self) {
        BACKEND.unregister();
    }
}

/// Run `f` on the core Backend from a domain's code (Qt thread); None
/// before it's made or after it's gone.
pub(crate) fn with_core<R>(f: impl FnOnce(Pin<&mut qobject::Backend>) -> R) -> Option<R> {
    BACKEND.with(f)
}

/// The status line (the core Backend's status_text), from a domain's code
/// on the Qt thread.
pub(crate) fn set_status(text: &str) {
    core_status(QString::from(text));
}

/// A value read from the core Backend, from a domain's code on the Qt
/// thread (the default before it's made or after it's gone).
pub(crate) fn core_get<R: Default>(f: impl FnOnce(Pin<&mut qobject::Backend>) -> R) -> R {
    with_core(f).unwrap_or_default()
}

/// A toast (the core Backend's), from a domain's code on the Qt thread.
pub(crate) fn core_toast(text: &str, intent: &str) {
    with_core(|b| b.toast(text, intent));
}

/// How long a toast that names a folder stays: long enough to read its
/// path (an error toast is otherwise gone in 2 s, another in 5 s, often
/// while the window is still opening).
pub(crate) const FOLDER_TOAST_MS: u64 = 15_000;

/// A toast that names a folder (where documents or a recording went),
/// shown [`FOLDER_TOAST_MS`], from a domain's code on the Qt thread.
pub(crate) fn core_folder_toast(text: &str, intent: &str) {
    with_core(|b| b.toast_for(text, intent, FOLDER_TOAST_MS));
}

/// [`set_status`] with a QString.
pub(crate) fn core_status(text: QString) {
    with_core(|b| b.set_status_text(text));
}

/// Your MRI (`8:orgid:…`), once signed in, from a domain's code on the Qt
/// thread.
pub(crate) fn my_mri() -> Option<String> {
    with_core(|b| b.rust().my_mri.clone()).flatten()
}

// What the call engine (calling) reads of the core: the account (Qt
// thread; empty before the core exists).
pub(crate) fn core_user_mri() -> String {
    core_get(|b| b.user_mri().to_string())
}

/// The account's MRI as the core last set it, for code off the Qt thread
/// (a held call's events run on the runtime, where core_user_mri is empty;
/// TASK-0642, Codex).
pub(crate) static USER_MRI_ANY_THREAD: std::sync::Mutex<String> =
    std::sync::Mutex::new(String::new());

/// The account's MRI from any thread: the core's on the Qt thread, else
/// the copy it keeps (USER_MRI_ANY_THREAD).
pub(crate) fn user_mri_any_thread() -> String {
    let core = core_user_mri();
    if !core.is_empty() {
        return core;
    }
    USER_MRI_ANY_THREAD
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}
pub(crate) fn core_user_name() -> String {
    core_get(|b| b.user_name().to_string())
}
pub(crate) fn core_signed_in() -> bool {
    core_get(|b| *b.signed_in())
}
pub(crate) fn core_personal_account() -> bool {
    core_get(|b| *b.personal_account())
}
pub(crate) fn core_tenant_id() -> QString {
    core_get(|b| b.tenant_id())
}
pub(crate) fn core_window_active() -> bool {
    core_get(|b| *b.window_active())
}
pub(crate) fn core_people_names_json() -> String {
    core_get(|b| b.people_names_json().to_string())
}

/// A download waiting for "Always ask where to save downloaded file".
enum PendingSave {
    Drive(Box<api::drive::DriveItem>),
    File(api::files::FileAttachment),
    /// A video clip (its `…/views/video` address).
    Clip(String),
    Zip {
        op: String,
        items: Vec<api::drive::DriveItem>,
        name: String,
    },
}

/// Microsoft Edge's command on this desktop, if it is installed.
fn edge_command() -> Option<String> {
    let path = std::env::var_os("PATH")?;
    [
        "microsoft-edge-stable",
        "microsoft-edge",
        "microsoft-edge-beta",
        "microsoft-edge-dev",
    ]
    .into_iter()
    .find(|c| std::env::split_paths(&path).any(|d| d.join(c).is_file()))
    .map(str::to_string)
}

/// Open a web address as Settings ▸ Files and links says: in Microsoft Edge
/// when chosen (and installed), else the desktop's default browser.
pub fn open_web_address(url: &str) {
    // Teams' default is Microsoft Edge when it is there.
    let edge = load_settings()
        .get("linkBrowser")
        .and_then(|v| v.as_str())
        .unwrap_or("edge")
        == "edge";
    let cmd = if edge { edge_command() } else { None };
    let _ = open_with(cmd.as_deref().unwrap_or("xdg-open"), url);
}

/// Settings ▸ Files and links ▸ "Always ask where to save downloaded file"
/// (this device's, as in Teams).
fn ask_where_to_save() -> bool {
    load_settings()
        .get("askDownloadLocation")
        .and_then(|v| v.as_str().map(|s| s == "true").or(v.as_bool()))
        .unwrap_or(false)
}

/// Save a finished download where the user picked: it was saved in the
/// picked folder under its own name; give it the picked name.
fn place_download(
    saved: std::path::PathBuf,
    target: Option<&std::path::Path>,
) -> std::path::PathBuf {
    match target {
        Some(t) if t != saved => match std::fs::rename(&saved, t) {
            Ok(()) => t.to_path_buf(),
            Err(_) => saved,
        },
        _ => saved,
    }
}

#[derive(Default)]
pub struct BackendRust {
    busy: bool,
    signed_in: bool,
    network_offline: bool,
    tray_missing: bool,
    user_name: QString,
    user_mail: QString,
    org_name: QString,
    status_text: QString,
    has_credentials: bool,
    sign_in_page: QString,
    device_sign_in_json: QString,
    renew_page: QString,
    personal_account: bool,
    meeting_minutes_limit: i32,
    meeting_people_limit: i32,
    personal_refused: QString,
    /// The visible browser sign-in waiting for its return address.
    browser_sign_in: Option<teams_cli::auth::spa::BrowserSignIn>,
    /// The sign-in in the user's own browser (a device code) under way:
    /// stopped by Cancel, or by another one starting.
    device_sign_in: Option<tokio::task::AbortHandle>,
    /// The silent renewal waiting for its return address.
    renew_sign_in_pending: Option<teams_cli::auth::spa::BrowserSignIn>,
    /// The silent renewal of the browser sign-in: under way from
    /// renew_sign_in until its tokens are stored, it failed, or its page
    /// never answered (TASK-1123).
    renewal: renewal_log::Renewal,
    /// The renewal finished while the start's load was still reading: if
    /// that load fails (it read the tokens from before), it's done again.
    reload_after_renewal: bool,
    /// A refused refresh token has been answered with a silent renewal in
    /// the web view (once: should it too need the user, the sign-in page
    /// shows). Reset once the chat list loads.
    renewed_after_refusal: bool,
    /// The next renewal answers a refused refresh token (its start line
    /// says so, TASK-0838); taken by renew_sign_in.
    renew_refused: bool,
    room_mode: bool,
    room_name: QString,
    room_qr: QString,
    room_meeting_end: QString,
    dial_plan_ready: bool,
    status_note_result: QString,
    my_note_json: QString,
    my_status_ends: QString,
    my_presence_json: QString,
    profile_card_json: QString,
    my_work_location: QString,
    my_work_location_detail: QString,
    people_names_json: QString,
    user_mri: QString,
    user_oid: QString,
    emoticons_version: i32,
    recent_reactions_json: QString,
    skin_tone: i32,
    reaction_prefs_result: QString,
    toast_json: QString,
    quick_reactions_json: QString,
    work_location_policy_json: QString,
    buildings_json: QString,
    premium_json: QString,
    /// The account and the device's Premium marks to keep once the
    /// title bar's pill shows (premium_pill_shown).
    premium_pending_marks: Option<(String, api::premium::EntryMarks)>,
    window_active: bool,
    system_frame: bool,
    note_people_json: QString,
    note_people_generation: u64,
    esp_actions_json: QString,
    /// Our own MRI, to tell our messages apart in pushes.
    my_mri: Option<String>,
    /// The tenant's buildings last loaded (buildings_json), for the
    /// stationary location search.
    buildings: Vec<teams_cli::api::places::Building>,
    /// The building load_buildings was asked to suggest, as Places has it.
    buildings_suggested: Option<teams_cli::api::places::Building>,
    /// Pictures by photo_for id: a file URL, or None for "has none".
    photos: HashMap<String, Option<String>>,
    /// Picture downloads in flight.
    photo_fetching: HashSet<String>,
    /// person_name lookups in flight (or done without a name), by MRI, with
    /// every id the avatars asked by ("8:orgid:…", a bare object id, any
    /// casing): each is told when the name comes (see name_lookup_asked).
    name_lookups: HashMap<String, Vec<String>>,
    /// Files' preview pictures by link (file URL, or None for "has none"),
    /// and those downloading.
    thumbnails: HashMap<String, Option<String>>,
    thumbnail_fetching: HashSet<String>,
}

/// What a call's end event ends (on_call_event's call end, TASK-0943).
#[path = "call_end_logic.rs"]
mod call_end_logic;
/// A second call while in a call (TASK-0502).
#[path = "call_waiting.rs"]
mod call_waiting;
#[path = "content_share.rs"]
mod content_share;
/// A call's callbacks registered again at a new push address (TASK-0914).
#[path = "links_update.rs"]
mod links_update;
#[path = "other_device.rs"]
mod other_device;
#[path = "presenting.rs"]
mod presenting;
/// The silent sign-in renewal's lines in the default log (TASK-0838).
#[path = "renewal_log.rs"]
mod renewal_log;
/// A joined meeting's roster pushes, watched (TASK-0876).
#[path = "roster_push_watch.rs"]
mod roster_push_watch;

/// The meeting a move between meetings left (its link, title, breakout
/// state and compliance recorders), to go back to when the move fails.
#[derive(Clone, Default)]
struct MoveUndo {
    url: QString,
    title: QString,
    breakout_json: QString,
    breakout_room_json: QString,
    compliance_json: QString,
}

/// The call this app is ringing for or in. Lives on the engine side so the
/// media keeps running independently of the Qt thread.
#[derive(Default)]
struct CallSlot {
    ringing: Option<IncomingCall>,
    active: Option<ActiveCall>,
    /// The call accepted here while its answer is out (its id, "" when it
    /// has none). Teams' window is up from the accept (connecting), so
    /// another device taking the call first ends it on "Call was answered
    /// by <name>" (raced on testpc2 2026-12-12: Teams desktop's accept
    /// lost to OST's, and OST's answer got a 412 when Teams' won).
    answering: Option<String>,
    /// That loss's end came: the answer's failure (its 412) is the loss's,
    /// not an error to show.
    answer_lost: bool,
    outgoing: Option<OutgoingCall>,
    /// The meeting we're moving out of (to a breakout room or back): its
    /// media is off, and it is left once the next meeting answers.
    moved_from: Option<OutgoingCall>,
    /// The ids of the meetings we moved out of: their ends are theirs.
    left_calls: Vec<String>,
    /// The main meeting on hold while its organizer is in a breakout room
    /// (Teams' Join on a room's menu), with its link and title.
    held_main: Option<(OutgoingCall, QString, QString)>,
    /// Going back from a breakout room into a main meeting that holds us in
    /// its lobby: Teams stays in the room (its window and call) until the
    /// main meeting lets us in, then leaves it (watched on winpc
    /// 2026-11-18: the main meeting's call InLobby, the room's Connected).
    /// The main meeting's call, its link and title.
    lobby_return: Option<(OutgoingCall, QString, QString)>,
    /// The callback tags of the calls we moved out of: their events
    /// (their conversation ending as we leave) are theirs.
    left_tags: Vec<String>,
    /// The call shown is being transferred blind (not to voicemail, no
    /// ring back): its acceptance ends it for us, as Teams' BlindTransfer
    /// resolves on transferAcceptance; others wait for the completion.
    blind_transfer_out: bool,
    /// rosterUpdates that came while a meeting was still joining (no call
    /// here yet), with when and their call's callback tag: our own mute in
    /// those of the joined call is applied once the join shows
    /// (`replay_early_rosters`).
    early_rosters: Vec<(std::time::Instant, String, String)>,
    /// The second call of a consult (Teams' Consult then transfer, Merge
    /// Calls) while the first waits on hold, its callback tag, where the
    /// consult stands, and what withdraws it while it rings.
    consult: Option<OutgoingCall>,
    consult_tag: Option<String>,
    consult_state: teams_cli::calling::consult::Consult,
    /// A transfer or park replaced the answered (untagged) call: its end
    /// is not the end of the call we're now in.
    superseded_untagged: bool,
    /// When we answered a group chat's call by joining its conversation:
    /// the invitation itself stays unanswered and the service ends it
    /// about a minute later (untagged: 408 "Call timed out without any
    /// signaling after attach from callee endpoints"). That end isn't ours.
    group_invite_at: Option<std::time::Instant>,
    /// A consult transfer replaced the answered call with this person
    /// (the transferor): its ends, which name them, aren't ours.
    replaced_peer: Option<String>,
    /// A replacement whose replaced call was muted, by its key
    /// (`call_waiting::waiting_key`): answered muted too. Taken whenever a
    /// call is answered, so it counts only for that very invitation.
    replacement_muted: Option<(Option<String>, Option<String>)>,
    /// Each remote person's merge leg from roster events, by lowercase MRI,
    /// whatever call was in the slot then: an answered call's first roster
    /// arrives with its acceptance, before the call is stored, and the
    /// held call's person is in no other call, so a merge finds them here.
    roster_legs: std::collections::HashMap<String, serde_json::Value>,
    cancel_consult: Option<tokio::sync::oneshot::Sender<()>>,
    /// The screen picked to share, waiting for Teams to take our re-offer.
    share_pending: Option<(
        teams_cli::calling::screencast::ScreenCapture,
        std::sync::mpsc::Receiver<teams_cli::calling::camera::YuvFrame>,
    )>,
    /// The meeting the pre-join window shows, joined hidden (Teams'
    /// preheat) until Join now or Cancel.
    preheat: Option<Preheat>,
    /// The main meeting's conversation, kept without a call while we're
    /// in one of its breakout rooms (Teams': its updates keep coming, and
    /// going back posts the call straight to it).
    kept_main: Option<outgoing::KeptConversation>,
    /// A participant's main meeting held under a room that couldn't be
    /// joined: its breakout state (assignments, room), restored on Resume.
    held_breakout: Option<(String, String)>,
    /// Calls that rang while we were busy (in a call or meeting, or
    /// placing one) and weren't shown, by call id: their end is theirs, not
    /// the end of the call we're in (TASK-0481). The newest few.
    unanswered_while_busy: std::collections::VecDeque<String>,
    /// Call waiting (TASK-0502): the second call ringing while we're in a
    /// call or meeting, and the call or meeting put on hold to answer it.
    waiting: Option<IncomingCall>,
    waiting_held: Option<call_waiting::Held>,
    /// Older calls held for waiting ones (up to three held in all), the
    /// oldest first; `waiting_held` is the newest.
    held_more: Vec<call_waiting::Held>,
    /// The held call merged into the call shown, for a while after the
    /// merge (its old leg's ends are its own: see call_waiting).
    merged_away: Option<call_waiting::MergedAway>,
    /// Merge Calls asked to add the held person, not answered yet.
    merging: Option<call_waiting::PendingMerge>,
    /// The window went back to the held call: when, and that call (the
    /// second call's late ends are its own).
    waiting_restored: Option<call_waiting::Restored>,
}

/// How many calls that rang while busy are remembered.
const UNANSWERED_WHILE_BUSY: usize = 16;

impl CallSlot {
    /// In a call or meeting, placing or joining one, or one is ringing:
    /// another incoming call doesn't take the call window.
    fn busy(&self) -> bool {
        self.ringing.is_some()
            || self.active.is_some()
            || self.outgoing.is_some()
            || cancel_placing().is_some()
            || self.consult.is_some()
            || self.moved_from.is_some()
            || self.held_main.is_some()
            || self.lobby_return.is_some()
    }

    /// A rosterUpdate that came while we were still joining (no placed call
    /// in the slot yet): kept for the join to replay (`replay_early_rosters`).
    /// Only a placed call's (tagged) updates, which the replay matches to
    /// the call that joined; the newest EARLY_ROSTERS_KEPT, none older than
    /// EARLY_ROSTER_MAX_AGE.
    fn keep_early_roster(&mut self, now: std::time::Instant, json: &str) {
        if json.contains("\"conversation/rosterUpdate")
            && let Some(tag) = event_call_tag(json)
        {
            self.early_rosters
                .retain(|(at, _, _)| now.duration_since(*at) < EARLY_ROSTER_MAX_AGE);
            if self.early_rosters.len() >= EARLY_ROSTERS_KEPT {
                self.early_rosters.remove(0);
            }
            self.early_rosters.push((now, tag, json.to_string()));
        }
    }

    /// Whether `id` is the call ringing or answered now (an invitation can
    /// come again while it rings, and its end is its own).
    fn is_current_call(&self, id: &str) -> bool {
        self.ringing.as_ref().and_then(|c| c.call_id()).as_deref() == Some(id)
            || self.active.as_ref().and_then(|c| c.call_id()).as_deref() == Some(id)
    }

    /// Whether a call end (its call id, whether it carries a placed call's
    /// tag) is that of a call that rang while we were busy. By its id; or
    /// an untagged end while no answered call is on and none rings: a
    /// placed call's or meeting's own events carry their tag.
    /// An answered call replaced by another (a transfer to us, a consult
    /// merge): its late events aren't the new call's. Its untagged ones
    /// (a non-forked answer's) are told by `superseded_untagged`, its
    /// tagged ones (TASK-0661) by its tag in `left_tags`.
    fn supersede_answered(&mut self, tag: Option<&str>) {
        self.superseded_untagged = true;
        self.left_tags.extend(tag.map(str::to_string));
    }

    /// The mute the window shows for the call shown (answered, else
    /// placed), which a call that takes over from it carries on.
    fn shown_mute(&self) -> bool {
        carried_mute(
            self.active.as_ref().map(|c| c.is_muted()),
            self.outgoing.as_ref().map(|c| c.is_muted()),
        )
    }

    /// The call a transfer to us placed takes over (`take_transfer`): the
    /// answered call we leave is superseded (it ends on its own, and its
    /// late events aren't the new call's), the placed one's events are left
    /// behind; the mute to carry over, as the window showed it.
    fn transfer_hand_over(&mut self) -> bool {
        let muted = self.shown_mute();
        if let Some(c) = self.active.take() {
            self.supersede_answered(c.call_tag());
        }
        if let Some(old) = self.outgoing.take() {
            self.left_tags.push(old.call_tag().to_string());
        }
        muted
    }

    /// The call shown is over for us (parked, transferred away): gone, its
    /// late events (its callback tag, placed or answered: TASK-0661) not
    /// those of a held call that comes back. Returns it, to be left
    /// ([`leave_dropped`]): the service doesn't end it for us.
    fn drop_shown(&mut self) -> Dropped {
        self.blind_transfer_out = false;
        // A held call comes back in its place (call waiting): the leaving
        // call's media, ended later off the lock, mustn't take the shared
        // echo canceller and send estimate with it.
        let restoring = self.waiting_held.is_some();
        let active = self.active.take();
        if let Some(c) = &active {
            self.left_tags.extend(c.call_tag().map(str::to_string));
            if restoring {
                c.supersede_media();
            }
        }
        let outgoing = self.outgoing.take();
        if let Some(c) = &outgoing {
            self.left_tags.push(c.call_tag().to_string());
            if restoring {
                c.supersede_media();
            }
        }
        Dropped { active, outgoing }
    }

    /// Whether an event (by its callback tag) is a call's we left.
    fn is_left_call_event(&self, tag: Option<&str>) -> bool {
        tag.is_some_and(|t| self.left_tags.iter().any(|l| l == t))
    }

    /// Whether an end is the call's whose answer is out (by its id, when
    /// both have one).
    fn ends_answering(&self, call_id: Option<&str>) -> bool {
        self.answering
            .as_deref()
            .is_some_and(|a| a.is_empty() || call_id.is_none_or(|id| id == a))
    }

    fn ends_unanswered_call(&self, call_id: Option<&str>, tagged: bool) -> bool {
        if let Some(id) = call_id {
            if self.is_current_call(id) {
                return false;
            }
            if self.unanswered_while_busy.iter().any(|u| u == id) {
                return true;
            }
        }
        !tagged
            && self.ringing.is_none()
            && self.active.is_none()
            && !self.unanswered_while_busy.is_empty()
    }

    /// A call that rang while busy: its end is noted, not acted on.
    fn note_unanswered(&mut self, call_id: Option<String>) {
        let Some(id) = call_id.filter(|i| !i.is_empty()) else {
            return;
        };
        if self.unanswered_while_busy.contains(&id) || self.is_current_call(&id) {
            return;
        }
        self.unanswered_while_busy.push_back(id);
        while self.unanswered_while_busy.len() > UNANSWERED_WHILE_BUSY {
            self.unanswered_while_busy.pop_front();
        }
    }
}

/// Teams' preheated pre-join call (Teams on the web, 2026-11-16): joined
/// hidden as the pre-join window opens, so the window knows whether the
/// meeting offers Phone audio; Join now makes it visible, Cancel leaves
/// it, and after a minute (ECS `preheatedCallTimeoutInMs`) Teams leaves
/// it by itself (Join now then joins afresh).
struct Preheat {
    /// The meeting's join link.
    url: String,
    /// The call's callback tag: its events are the pre-join's, not a
    /// call's.
    tag: String,
    /// The preheated call, once the meeting answered.
    call: Option<OutgoingCall>,
    /// Withdraws the call while it is still being placed.
    cancel: Option<tokio::sync::oneshot::Sender<()>>,
    /// Ends its watcher (joined or cancelled).
    stop: std::sync::Arc<tokio::sync::Notify>,
    /// The breakout rooms its updates assign us (call_breakout_json): a
    /// late joiner's room comes while the call is preheated, and Join now
    /// starts from it.
    breakout: Option<String>,
    /// Join now is waiting for it to be placed: closing the pre-join
    /// window mustn't withdraw it.
    joining: bool,
    /// Its events that came while it was still being placed (no call to
    /// note them on yet): noted on it once it is (PREHEAT_EARLY_KEPT, the
    /// newest). Measured live 2026-12-17 (TASK-0642 AC #6): the recorder the
    /// preheat brings in is answered and recording within about a second,
    /// and its full roster entry (its recording state) came then and went
    /// unnoted.
    early: Vec<serde_json::Value>,
}

/// The most events a preheat keeps while it is being placed.
const PREHEAT_EARLY_KEPT: usize = 32;

/// How long Teams keeps a preheated call (ECS `preheatedCallTimeoutInMs`).
const PREHEAT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

/// The connected call, answered or placed: what changing our media
/// (camera, screen) needs from it.
enum MediaCall<'a> {
    Answered(&'a mut ActiveCall),
    Placed(&'a mut OutgoingCall),
}

impl MediaCall<'_> {
    fn of(slot: &mut CallSlot) -> Option<MediaCall<'_>> {
        match (slot.active.as_mut(), slot.outgoing.as_mut()) {
            (Some(c), _) => Some(MediaCall::Answered(c)),
            (None, Some(c)) => Some(MediaCall::Placed(c)),
            _ => None,
        }
    }

    fn queue(&self) -> &OpQueue {
        either!(self, c => c.queue())
    }

    /// A re-offer, to run with [`media_op`]. An answered call's takes the
    /// auth loaded before the slot was locked ([`answered_call_auth`]).
    fn offer_media_op(
        &mut self,
        auth: &Option<anyhow::Result<CallAuth>>,
        change: Reoffer,
    ) -> MediaOp<()> {
        let op = match self {
            MediaCall::Answered(c) => MediaOp::Answered(match loaded_auth(auth) {
                Ok(auth) => c.offer_media_op(auth, change),
                Err(e) => Op::fail(e),
            }),
            MediaCall::Placed(c) => MediaOp::Placed(c.offer_media_op(change)),
        };
        if !op.is_failed() {
            watch_reoffer(self);
        }
        op
    }

    fn acknowledge_answer_request(
        &self,
        auth: &Option<anyhow::Result<CallAuth>>,
        link: &str,
    ) -> Request<()> {
        match self {
            MediaCall::Answered(c) => match loaded_auth(auth) {
                Ok(auth) => c.acknowledge_answer_request(auth, link),
                Err(e) => teams_cli::calling::call_request::failed(e),
            },
            MediaCall::Placed(c) => c.acknowledge_answer_request(link),
        }
    }

    fn can_reoffer(&self) -> bool {
        either!(self, c => c.can_reoffer())
    }

    /// How long the answer to a re-offer waits (TASK-1007).
    fn reoffer_hold(&self, event: &serde_json::Value) -> std::time::Duration {
        either!(self, c => c.reoffer_hold(event))
    }

    /// The net, when the camera should go off now, once a call
    /// (TASK-1007): spent on this call's own leg.
    fn reoffer_net_due(&self) -> Option<teams_cli::calling::reoffer_pace::NetDue> {
        either!(self, c => c.reoffer_net_due())
    }

    /// A meeting's (or group call's) camera and screen go on and off by
    /// media descriptions, as Teams does, not re-offers.
    fn describes_media(&self) -> bool {
        either!(self, c => c.describes_media())
    }

    fn can_share(&self) -> bool {
        either!(self, c => c.can_share())
    }

    fn share_blocker(&self) -> Option<&'static str> {
        either!(self, c => c.share_blocker())
    }

    fn reoffer_pending(&self) -> bool {
        either!(self, c => c.reoffer_pending())
    }

    fn take_reoffer_answer(&mut self, answer: &str) -> anyhow::Result<(Reoffer, bool)> {
        either!(self, c => c.take_reoffer_answer(answer))
    }

    fn cancel_reoffer(&self) -> Option<Reoffer> {
        either!(self, c => c.cancel_reoffer())
    }

    fn pending_reoffer(&self) -> Option<(u64, Reoffer)> {
        either!(self, c => c.pending_reoffer())
    }

    fn expire_reoffer(&self, token: u64) -> Option<Reoffer> {
        either!(self, c => c.expire_reoffer(token))
    }

    fn note_glare(&self, change: Reoffer) {
        either!(self, c => c.note_glare(change))
    }

    fn glare_waiting(&self) -> bool {
        either!(self, c => c.glare_waiting())
    }

    fn take_glare_resend(&self) -> Option<(Reoffer, bool)> {
        either!(self, c => c.take_glare_resend())
    }

    fn set_camera(&mut self, on: bool) -> anyhow::Result<()> {
        if on {
            calling::video_allowed_now()?;
        }
        either!(self, c => c.set_camera(on, camera_device()))
    }

    fn start_share(
        &mut self,
        capture: teams_cli::calling::screencast::ScreenCapture,
        frames: std::sync::mpsc::Receiver<teams_cli::calling::camera::YuvFrame>,
    ) -> anyhow::Result<()> {
        either!(self, c => c.start_share(capture, frames))
    }

    fn stop_share(&mut self) {
        either!(self, c => c.stop_share())
    }

    fn is_sharing(&self) -> bool {
        either!(self, c => c.is_sharing())
    }

    fn share_ended(&self) -> bool {
        either!(self, c => c.share_ended())
    }

    /// Held by the other side, as its last offer says (a 1:1 call's
    /// own media: not our "no computer audio", which holds it too).
    fn held_by_peer(&self) -> bool {
        either!(self, c => c.is_held_by_peer())
    }
}

/// An operation on the connected call ([`MediaCall`]), answered or placed.
enum MediaOp<T> {
    Answered(Op<ActiveCall, T>),
    Placed(Op<OutgoingCall, T>),
}

impl<T: 'static> MediaOp<T> {
    /// Its preparation failed: nothing goes out.
    fn is_failed(&self) -> bool {
        match self {
            MediaOp::Answered(op) => op.is_failed(),
            MediaOp::Placed(op) => op.is_failed(),
        }
    }
}

/// [`queued_op`] on the connected call (answered, else placed): a re-offer
/// or re-answer in the call's queue, the slot locked only to prepare and
/// apply it. `prepare` finds the call by its queue: [`shown_media`] for
/// what you asked of it (only while it's still the call shown),
/// [`media_by_queue`] for what the call needs wherever it went.
async fn media_op<T: 'static>(
    prepare: impl FnOnce(&mut CallSlot, &OpQueue) -> Option<MediaOp<T>>,
) -> Option<anyhow::Result<T>> {
    // A re-offer's answer held back goes out first (TASK-1007).
    HELD_ANSWER.flush().await;
    media_op_now(prepare).await
}

/// [`media_op`] without sending a held answer first: that answer itself.
async fn media_op_now<T: 'static>(
    prepare: impl FnOnce(&mut CallSlot, &OpQueue) -> Option<MediaOp<T>>,
) -> Option<anyhow::Result<T>> {
    use teams_cli::calling::call_request::Apply;
    enum Sent<T> {
        Answered(Apply<ActiveCall, T>),
        Placed(Apply<OutgoingCall, T>),
    }
    let queue = MediaCall::of(&mut *call_slot().lock().await).map(|c| c.queue().clone())?;
    let _turn = queue.turn().await;
    // `prepare` finds the call by its queue (media_by_queue): it may have
    // moved while this waited for its turn.
    let mut op = prepare(&mut *call_slot().lock().await, &queue)?;
    loop {
        let sent = match op {
            MediaOp::Answered(op) => Sent::Answered(op.send().await),
            MediaOp::Placed(op) => Sent::Placed(op.send().await),
        };
        let mut slot = call_slot().lock().await;
        let call = media_by_queue(&mut slot, &queue);
        use std::ops::ControlFlow::{Break, Continue};
        let applied = match (call, sent) {
            (Some(MediaCall::Answered(c)), Sent::Answered(apply)) => match apply(c) {
                Applied::Done(r) => Break(r),
                Applied::Then(next) => Continue(MediaOp::Answered(next)),
            },
            (Some(MediaCall::Placed(c)), Sent::Placed(apply)) => match apply(c) {
                Applied::Done(r) => Break(r),
                Applied::Then(next) => Continue(MediaOp::Placed(next)),
            },
            _ => {
                tracing::info!("media operation: the call ended before its reply was applied");
                return None;
            }
        };
        // A call held for a waiting call stays held (call_waiting).
        call_waiting::keep_held(&mut slot);
        op = match applied {
            Break(r) => return Some(r),
            Continue(next) => next,
        };
    }
}

/// The auth [`answered_call_auth`] loaded for an answered call.
fn loaded_auth(pre: &Option<anyhow::Result<CallAuth>>) -> anyhow::Result<&CallAuth> {
    match pre {
        Some(Ok(auth)) => Ok(auth),
        Some(Err(e)) => Err(anyhow::anyhow!("{e:#}")),
        None => Err(anyhow::anyhow!("The call changed; try again")),
    }
}

/// What to tell a meeting about our camera and sharing lines, prepared
/// from the call: a meeting we joined describes them itself; one we were
/// invited into gets the request made now. Sent with [`describe_media`]
/// once the call slot is let go.
enum Describe {
    Placed(Request<()>),
    Answered(String, serde_json::Value),
    Nothing,
}

fn describe_of(slot: &CallSlot) -> Describe {
    match (slot.active.as_ref(), slot.outgoing.as_ref()) {
        (Some(a), _) => match a.media_descriptions_request() {
            Some((link, body)) => Describe::Answered(link, body),
            None => Describe::Nothing,
        },
        (None, Some(o)) => {
            Describe::Placed(o.describe_media_request(o.camera_on(), o.is_sharing()))
        }
        (None, None) => Describe::Nothing,
    }
}

/// Interpreter in the meeting we're in (calling::ai_interpreter), as this
/// client sees it.
#[derive(Default)]
struct Interp {
    /// We may turn it on (Teams' useAiInterpretationAvailable).
    available: bool,
    meeting: teams_cli::calling::ai_interpreter::MeetingState,
    /// Our language group's id once the roster puts us in it.
    my_group: Option<String>,
    /// The interpreter's audio sources in our group.
    sources: Vec<u32>,
    /// The language to join once the meeting has it on (Turn on for me).
    pending: Option<String>,
    /// People in the meeting and whether each listens in a language group.
    members: std::collections::BTreeMap<String, bool>,
    busy: bool,
    error: String,
}

fn interp() -> &'static std::sync::Mutex<Interp> {
    static I: OnceLock<std::sync::Mutex<Interp>> = OnceLock::new();
    I.get_or_init(Default::default)
}

/// Teams' saved choices: the user preference aiInterpretationSettings
/// (targetLanguage, interpretedVoice) and the balance, which Teams keeps in
/// the browser's storage (ai_interpretation_volume_rate); OST keeps both
/// on this device.
fn interpreter_prefs() -> (String, String, f32) {
    let s = load_settings();
    let p = s
        .get("aiInterpretationSettings")
        .cloned()
        .unwrap_or_default();
    let language = p["targetLanguage"].as_str().unwrap_or_default().to_string();
    let voice = p["interpretedVoice"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let balance = s
        .get("ai_interpretation_volume_rate")
        .and_then(|v| v.as_f64())
        .map(|v| v as f32)
        .unwrap_or(teams_cli::calling::ai_interpreter::DEFAULT_BALANCE);
    (language, voice, balance)
}

fn save_interpreter_prefs(language: &str, voice: &str, balance: f32) {
    if let Err(e) = update_settings(|s| {
        s.insert("aiInterpretationSettings".into(), json!({ "targetLanguage": language, "interpretedVoice": voice, "aiInterpretationMode": "SIMULTANEOUS" }));
        s.insert("ai_interpretation_volume_rate".into(), json!(balance));
    }) {
        tracing::warn!("interpreter settings: {}", short_error(&e));
    }
}

fn interpreter_json() -> String {
    let i = interp().lock().unwrap_or_else(|e| e.into_inner());
    let (language, voice, balance) = interpreter_prefs();
    let my_language = i
        .my_group
        .as_ref()
        .and_then(|g| i.meeting.groups.iter().find(|(id, _)| id == g))
        .map(|(_, l)| l.clone())
        .unwrap_or_default();
    json!({
        "available": i.available,
        "on": i.meeting.enabled,
        "forAll": i.meeting.for_all,
        "groups": i.meeting.groups.iter().map(|(id, l)| json!({"id": id, "label": l})).collect::<Vec<_>>(),
        "myGroup": i.my_group,
        "myLanguage": my_language,
        "language": language,
        "voice": voice,
        "balance": balance,
        "interpreter": i.sources,
        "consecutive": i.meeting.turn_by_turn,
        "consecutiveLanguages": i.meeting.turn_by_turn_languages,
        "listeners": i.members.values().filter(|v| **v).count(),
        "busy": i.busy,
        "error": i.error,
        "languages": teams_cli::calling::ai_interpreter::LANGUAGES
            .iter()
            .map(|c| json!({"code": c, "name": teams_cli::calling::ai_interpreter::language_name(c)}))
            .collect::<Vec<_>>(),
    })
    .to_string()
}

fn emit_interpreter(qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>) {
    let text = interpreter_json();
    let _ = qt.queue(move |_| calling::set_call_interpreter_json(QString::from(text.as_str())));
}

/// Balance the interpretation while we're in a group with an interpreter
/// (x-much2 asked for, or given up, by re-offering the audio).
async fn apply_interpreter_listening() {
    let (listening, sources) = {
        let i = interp().lock().unwrap_or_else(|e| e.into_inner());
        (i.my_group.is_some(), i.sources.clone())
    };
    let was = teams_cli::calling::ai_interpreter::listening();
    let (_, _, balance) = interpreter_prefs();
    teams_cli::calling::ai_interpreter::set_listening(listening.then_some((sources, balance)));
    if was != listening {
        sync_unmixed_audio().await;
    }
}

/// Whether Interpreter is ours to turn on in this meeting (Teams'
/// useAiInterpretationAvailable): ECS enableAiInterpretation, and the
/// meeting policy's aiInterpreter "Enabled" with a Microsoft 365 Copilot
/// licence, or the meeting has it on for everyone (with the policy
/// "Enabled" or unset).
async fn interpreter_available(for_all: bool) -> bool {
    // (An AI feature: off with Copilot by the organization's policy.)
    if !teams_cli::policy::current().copilot_allowed() {
        return false;
    }
    let ecs = |k: &str, d: bool| {
        api::ecs::setting("calling", k)
            .and_then(|v| v.as_bool())
            .unwrap_or(d)
    };
    if !ecs("enableAiInterpretation", true) {
        return false;
    }
    if ecs("aiInterpretationPolicyAndLicenseBypass", false) {
        return true;
    }
    let Ok(client) = TeamsClient::new().await else {
        return false;
    };
    let policy = api::custom_emoji::effective_policies(&client, &["teamsMeetingPolicy"])
        .await
        .ok()
        .and_then(|v| {
            fn find(v: &serde_json::Value) -> Option<String> {
                match v {
                    serde_json::Value::Object(o) => o
                        .iter()
                        .find(|(k, _)| k.eq_ignore_ascii_case("aiInterpreter"))
                        .and_then(|(_, x)| x.as_str().map(str::to_string))
                        .or_else(|| o.values().find_map(find)),
                    serde_json::Value::Array(a) => a.iter().find_map(find),
                    _ => None,
                }
            }
            find(&v)
        });
    let enabled = policy.as_deref() == Some("Enabled");
    let copilot = api::ecs::license(&client)
        .await
        .and_then(|l| l["isCopilot"].as_bool())
        .unwrap_or(false);
    tracing::info!(?policy, copilot, for_all, "interpreter: availability");
    (enabled && copilot)
        || (for_all
            && ecs("enableAiInterpretationEnabledForAllParticipants", true)
            && (enabled || policy.is_none()))
}

/// The meeting turned Interpreter on or off, or its groups changed.
async fn interpreter_meeting_changed(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    m: teams_cli::calling::ai_interpreter::MeetingState,
) {
    let join = {
        let mut i = interp().lock().unwrap_or_else(|e| e.into_inner());
        let on = m.enabled;
        i.meeting = m;
        if !on {
            i.my_group = None;
            i.sources.clear();
        }
        if on { i.pending.take() } else { None }
    };
    let for_all = interp()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .meeting
        .for_all;
    let available = interpreter_available(for_all).await;
    interp().lock().unwrap_or_else(|e| e.into_inner()).available = available;
    apply_interpreter_listening().await;
    emit_interpreter(qt);
    if let Some(language) = join {
        interpreter_join(qt, &language).await;
    }
}

/// Join a language's group (Turn on for me, or a new language).
async fn interpreter_join(qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>, language: &str) {
    let r = match outgoing_request(|c| c.join_meeting_group_request(language)).await {
        Some(r) => r.map(|_| ()),
        None => Err(anyhow::anyhow!("Not in a meeting")),
    };
    {
        let mut i = interp().lock().unwrap_or_else(|e| e.into_inner());
        i.busy = false;
        i.error = match &r {
            Ok(()) => String::new(),
            Err(e) => {
                tracing::warn!("interpreter: join group: {}", short_error(e));
                "join".into()
            }
        };
    }
    emit_interpreter(qt);
}

/// A roster update (or a group join's result): are we in a language group,
/// and which sources are the interpreter's there.
async fn interpreter_roster(qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>, json: &str) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return;
    };
    if let Some((op, code)) = teams_cli::calling::ai_interpreter::group_response(&v) {
        tracing::info!(%op, code, "interpreter: meeting group result");
    }
    let me = call_slot()
        .lock()
        .await
        .outgoing
        .as_ref()
        .map(|c| c.my_endpoint());
    let Some((mri, endpoint)) = me else { return };
    let body = v.get("body").unwrap_or(&v);
    let changed = {
        let mut i = interp().lock().unwrap_or_else(|e| e.into_inner());
        let mut changed = false;
        for (who, in_group) in teams_cli::calling::ai_interpreter::group_members(body) {
            if i.members.insert(who, in_group) != Some(in_group) {
                changed = true;
            }
        }
        if let Some(group) = teams_cli::calling::ai_interpreter::self_group(body, &mri, &endpoint)
            && group != i.my_group
        {
            tracing::info!(?group, "interpreter: our language group");
            i.my_group = group;
            changed = true;
        }
        if let Some(g) = i.my_group.clone() {
            let sources = teams_cli::calling::ai_interpreter::interpreter_sources(body, &g);
            if !sources.is_empty() && sources != i.sources {
                tracing::info!(
                    ?sources,
                    "interpreter: the interpreter's audio in our group"
                );
                i.sources = sources;
                changed = true;
            }
        } else if !i.sources.is_empty() {
            i.sources.clear();
            changed = true;
        }
        changed
    };
    if changed {
        apply_interpreter_listening().await;
        emit_interpreter(qt);
    }
}

/// A meeting joined: Interpreter's state from the join, and whether we may
/// turn it on.
async fn interpreter_joined(qt: cxx_qt::CxxQtThread<calling::qobject::CallBackend>) {
    let m = call_slot()
        .lock()
        .await
        .outgoing
        .as_ref()
        .map(|c| c.interpretation().clone());
    let Some(m) = m else { return };
    {
        let mut i = interp().lock().unwrap_or_else(|e| e.into_inner());
        *i = Interp {
            meeting: m.clone(),
            ..Default::default()
        };
    }
    let available = interpreter_available(m.for_all).await;
    interp().lock().unwrap_or_else(|e| e.into_inner()).available = available;
    teams_cli::calling::ai_interpreter::set_listening(None);
    emit_interpreter(&qt);
}

/// Tell a meeting what our camera and sharing lines now do, as Teams
/// does when either changes (a meeting we joined, or one we were invited
/// into).
async fn describe_media(d: Describe) -> anyhow::Result<()> {
    match d {
        Describe::Placed(request) => request.await,
        Describe::Answered(link, body) => {
            teams_cli::calling::incoming::post_media_descriptions(
                &CallAuth::load().await?,
                &link,
                &body,
            )
            .await
        }
        Describe::Nothing => Ok(()),
    }
}

/// Ask the desktop what to share (its picker), then offer it to the call.
/// Sending starts when Teams answers ([`reoffer_reply`]); in a meeting it
/// starts at once and the meeting is told (returns true).
/// `expected`: the call the click was for (it's offered there only).
async fn offer_screen(
    kind: teams_cli::calling::screencast::Source,
    expected: Option<String>,
) -> anyhow::Result<bool> {
    calling::set_share_in_flight(Some(kind));
    // Only open the desktop's picker when the call can take a screen.
    {
        let mut slot = call_slot().lock().await;
        let call = MediaCall::of(&mut slot).context("The call has ended")?;
        if let Some(why) = call.share_blocker() {
            tracing::warn!(why, "share: this call can't take a shared screen");
            anyhow::bail!("This call can't take a shared screen");
        }
    }
    let (capture, frames) = teams_cli::calling::screencast::ScreenCapture::start_kind(kind).await?;
    // The meeting policy as it is now, not as it was when the picker
    // opened (the settings may have loaded or changed meanwhile): what it
    // doesn't allow isn't offered to the call (TASK-0642, Codex).
    if calling::share_source_allowed(kind, &calling::screen_sharing_mode_now()) != Some(kind) {
        drop((capture, frames));
        tracing::info!("share: your meeting policy doesn't allow it");
        anyhow::bail!("Your meeting policy doesn't allow sharing this");
    }
    offer_capture(capture, frames, expected.as_deref()).await
}

/// Teams' Content from camera: share this camera as the screen is.
/// `expected`: the call the click was for (it's offered there only).
async fn offer_camera_content(
    camera: teams_cli::calling::content_camera::ContentCamera,
    expected: Option<String>,
) -> anyhow::Result<bool> {
    {
        let mut slot = call_slot().lock().await;
        let call = MediaCall::of(&mut slot).context("The call has ended")?;
        anyhow::ensure!(call.can_share(), "This call can't take shared content");
    }
    calling::set_share_in_flight(None);
    let (capture, frames) =
        teams_cli::calling::screencast::ScreenCapture::from_content_camera(&camera);
    offer_capture(capture, frames, expected.as_deref()).await
}

/// The content camera of Content from camera's setup dialog.
fn content_camera()
-> &'static std::sync::Mutex<Option<teams_cli::calling::content_camera::ContentCamera>> {
    static C: std::sync::Mutex<Option<teams_cli::calling::content_camera::ContentCamera>> =
        std::sync::Mutex::new(None);
    &C
}

/// Sharing waits on the meeting's recording consent (Teams'
/// checkExplicitRecordingConsent).
#[derive(Debug)]
struct ConsentNeeded;

impl std::fmt::Display for ConsentNeeded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the meeting needs your agreement to be recorded first")
    }
}

impl std::error::Error for ConsentNeeded {}

/// A share source as start_share names it.
fn share_source_name(kind: teams_cli::calling::screencast::Source) -> &'static str {
    match kind {
        teams_cli::calling::screencast::Source::Screen => "screen",
        teams_cli::calling::screencast::Source::Window => "window",
        teams_cli::calling::screencast::Source::Any => "any",
    }
}

/// Offer what's captured to the call (see [`offer_screen`]).
async fn offer_capture(
    capture: teams_cli::calling::screencast::ScreenCapture,
    frames: std::sync::mpsc::Receiver<teams_cli::calling::camera::YuvFrame>,
    expected: Option<&str>,
) -> anyhow::Result<bool> {
    let auth = answered_call_auth().await;
    let mut share = Some((capture, frames));
    // The call's turn first: a re-answer moving its media to a new session
    // (which takes the camera along, not a share) finishes before the
    // share starts, so it starts on the session that stays.
    let queue = MediaCall::of(&mut *call_slot().lock().await)
        .filter(|c| is_expected(c, expected))
        .map(|c| c.queue().clone())
        .context("The call has ended")?;
    let turn = queue.turn().await;
    let describe = {
        let mut guard = call_slot().lock().await;
        let slot = &mut *guard;
        // Nothing is shared while the meeting needs our agreement to be
        // recorded (it may have started while the picker was open).
        if slot.outgoing.as_ref().is_some_and(|c| {
            let (details, consent) = c.recording_consent();
            details.required(consent)
        }) {
            return Err(anyhow::Error::new(ConsentNeeded));
        }
        // Only to the call it was asked for (the picker and a token
        // refresh are awaited first).
        let mut call = MediaCall::of(slot)
            .filter(|c| is_expected(c, expected) && c.queue().same(&queue))
            .context("The call has ended")?;
        if call.describes_media() {
            // The policy as it is now: it may have changed while the token
            // and the call's turn were awaited (TASK-0642).
            if !calling::share_still_allowed() {
                tracing::info!("share: your meeting policy doesn't allow it");
                anyhow::bail!("Your meeting policy doesn't allow sharing this");
            }
            let (capture, frames) = share.take().context("Nothing to share")?;
            call.start_share(capture, frames)?;
            let queue = call.queue().clone();
            Some((describe_of(slot), queue))
        } else {
            None
        }
    };
    // A re-offer below takes the turn itself.
    drop(turn);
    if let Some((describe, queue)) = describe {
        if let Err(e) = describe_media(describe).await {
            // The share stops on the call that started it (another may
            // have taken its place meanwhile).
            if let Some(mut call) = media_by_queue(&mut *call_slot().lock().await, &queue) {
                call.stop_share();
            }
            return Err(e);
        }
        if undo_unconsented(&queue, false, true).await {
            return Err(anyhow::Error::new(ConsentNeeded));
        }
        return Ok(true);
    }
    // The call whose capture waits for its answer.
    let mut waiting = None;
    let offered = media_op(|slot, queue| {
        let mut call = shown_media(slot, queue).filter(|c| is_expected(c, expected))?;
        let op = call.offer_media_op(&auth, Reoffer::Share(true));
        // What the answer starts waits from now: the answer may come
        // before the request's own reply. A re-offer that couldn't be made
        // (another one still waits for its answer) leaves that one's alone.
        if !op.is_failed() {
            waiting = Some(call.queue().clone());
            slot.share_pending = share.take();
        }
        Some(op)
    })
    .await
    .context("The call has ended")?;
    if offered.is_err()
        && let Some(queue) = waiting
    {
        let mut slot = call_slot().lock().await;
        if MediaCall::of(&mut slot).is_some_and(|c| c.queue().same(&queue)) {
            slot.share_pending = None;
        }
    }
    offered.map(|()| false)
}

/// The meeting's recording began needing our consent while our camera or
/// share was being described (no lock is held across that any more): what
/// started stops again on that call (`queue`) and the meeting is told.
/// Whether it did.
async fn undo_unconsented(queue: &OpQueue, camera: bool, share: bool) -> bool {
    let describe = {
        let mut guard = call_slot().lock().await;
        let slot = &mut *guard;
        let required = slot
            .outgoing
            .as_ref()
            .filter(|c| c.queue().same(queue))
            .is_some_and(|c| {
                let (details, consent) = c.recording_consent();
                details.required(consent)
            });
        if !required {
            return false;
        }
        let Some(mut call) = media_by_queue(slot, queue) else {
            return false;
        };
        tracing::info!(
            camera,
            share,
            "recording consent needed: what just started stops"
        );
        if camera {
            let _ = either!(&mut call, c => c.set_camera(false, None));
        }
        if share {
            call.stop_share();
        }
        describe_of(slot)
    };
    if let Err(e) = describe_media(describe).await {
        tracing::warn!("media descriptions (consent needed): {}", short_error(&e));
    }
    true
}

/// Re-offer the meeting's audio when spatial audio wants it the other way
/// (Teams' audio codec manager raising negotiationNeeded): x-much2 asked
/// for or given up; the answer comes back through [`reoffer_reply`].
async fn sync_unmixed_audio() {
    let sent = queued_op(
        |s| s.outgoing.as_mut(),
        OutgoingCall::queue,
        outgoing_by_queue,
        |call: &mut OutgoingCall| {
            let change = call.unmixed_change()?;
            if call.reoffer_pending() {
                tracing::info!("spatial audio: a re-offer is pending; renegotiating later");
                return None;
            }
            tracing::info!(?change, "spatial audio: renegotiating the meeting's audio");
            let op = call.offer_media_op(change);
            if !op.is_failed() {
                watch_reoffer(&MediaCall::Placed(call));
            }
            Some(op)
        },
    )
    .await;
    if let Some(Err(e)) = sent {
        tracing::warn!("spatial audio re-offer: {}", short_error(&e));
    }
}

/// Stop sending our screen and tell the call.
async fn stop_screen() -> anyhow::Result<()> {
    // The capture stops at once; a token refresh for the re-offer is
    // awaited only after, and the re-offer goes to the call it stopped on.
    let (describe, stopped) = {
        let mut guard = call_slot().lock().await;
        let slot = &mut *guard;
        slot.share_pending = None;
        let mut call = MediaCall::of(slot).context("The call has ended")?;
        call.stop_share();
        let stopped = media_call_id(&call);
        (call.describes_media().then(|| describe_of(slot)), stopped)
    };
    if let Some(describe) = describe {
        return describe_media(describe).await;
    }
    let auth = answered_call_auth().await;
    media_op(|slot, queue| {
        shown_media(slot, queue)
            .filter(|c| is_expected(c, stopped.as_deref()))
            .map(|mut c| c.offer_media_op(&auth, Reoffer::Share(false)))
    })
    .await
    .context("The call has ended")?
}

/// Share turns (Share, Stop sharing, a share that stopped by itself): they
/// overlap now (no lock is held while one is out), so only the latest one
/// changes the window.
static SHARE_TURNS: AtomicU64 = AtomicU64::new(0);

/// Camera turns (Camera on and off), as [`SHARE_TURNS`]: only the latest
/// changes the window, or undoes what failed.
static CAMERA_TURNS: AtomicU64 = AtomicU64::new(0);
/// The call's camera starts that failed in a row because another app has
/// the camera: (call generation, count). Teams' errorCount for
/// InUseByAnotherProcess.
static CAMERA_BUSY_FAILURES: std::sync::Mutex<(u64, u32)> = std::sync::Mutex::new((0, 0));

/// Teams' toast for a camera another app has.
fn camera_busy_text() -> String {
    tr("Couldn't turn on camera because it's being used by another app.")
}

/// Count a camera start in this call (busy or not); whether the Camera now
/// shows "in use by another app" (Teams: from its fifth busy failure).
fn note_camera_start(generation: u64, busy: bool) -> bool {
    let mut g = CAMERA_BUSY_FAILURES
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if g.0 != generation {
        *g = (generation, 0);
    }
    g.1 = if busy { g.1 + 1 } else { 0 };
    g.1 >= teams_cli::calling::camera::IN_USE_FAILURES
}

/// A share start is out (its picker open, its offer or description
/// pending): another isn't started over it, as its completion would hide
/// the first's share while it goes on. Held until the start's outcome is in
/// the window ([`ShareStarting::release`]).
static SHARE_STARTING: AtomicBool = AtomicBool::new(false);

#[must_use]
struct ShareStarting;

impl ShareStarting {
    /// This start's claim, unless another start is out.
    fn claim() -> Option<Self> {
        (!SHARE_STARTING.swap(true, Ordering::SeqCst)).then_some(ShareStarting)
    }

    /// Let it go once the window has the start's outcome (queued after it).
    fn release(self, qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>) {
        let _ = qt.queue(move |_| drop(self));
    }
}

impl Drop for ShareStarting {
    fn drop(&mut self) {
        SHARE_STARTING.store(false, Ordering::SeqCst);
    }
}

/// While we share: when the shared window goes away (or sharing is
/// stopped from the desktop), stop and tell the call, as Teams does.
/// A hold (ours or the other side's) ends the share too, as Teams desktop
/// ends its own (TASK-0538: measured on 26334 and 26304, which re-offer
/// without their sharing line before the hold and don't share after the
/// resume). The hold moves a 1:1 call to Teams' mixer in a new media
/// session, which has no share: one gone that way is ended here as well,
/// so the window doesn't go on showing a share nothing is sent of.
fn spawn_share_watch(qt: cxx_qt::CxxQtThread<calling::qobject::CallBackend>) {
    runtime().spawn(async move {
        // A hold already on when the share started (the other side's:
        // ours disables Share) isn't a reason to end it; one from now on is.
        let peer_held =
            MediaCall::of(&mut *call_slot().lock().await).is_some_and(|c| c.held_by_peer());
        let mut was = call_on_hold(&qt, peer_held).await;
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            let mut slot = call_slot().lock().await;
            let Some(call) = MediaCall::of(&mut slot) else {
                return;
            };
            // No share any more: stopped by us (the window says so
            // already), unless the call is on hold, when it was lost with
            // the media session the hold replaced.
            let gone = !call.is_sharing();
            let ended = call.share_ended();
            let peer_held = call.held_by_peer();
            drop(slot);
            // Each side's hold on its own: one already on doesn't hide the
            // other's coming (Codex on #239).
            let now = call_on_hold(&qt, peer_held).await;
            let held = now.0 || now.1;
            let newly_held = (now.0 && !was.0) || (now.1 && !was.1);
            was = now;
            if gone && !held {
                return;
            }
            if gone || newly_held || ended {
                // A turn of its own: shown only in this call, and only if
                // no later share turn was asked meanwhile.
                let generation = call_generation();
                let turn = SHARE_TURNS.fetch_add(1, Ordering::SeqCst) + 1;
                if !gone && let Err(e) = stop_screen().await {
                    tracing::warn!("share: {}", short_error(&e));
                }
                if held {
                    tracing::info!(lost = gone, "our share ended with the call's hold");
                }
                let _ = qt.queue(move |_| {
                    if call_generation() == generation && SHARE_TURNS.load(Ordering::SeqCst) == turn
                    {
                        calling::set_call_sharing(false)
                    }
                });
                return;
            }
        }
    });
}

/// The call's hold as the window has it, (ours, the other side's): ours
/// is Hold, a consult or a waiting call answered; theirs comes from the
/// roster, or `peer_held` (their last offer). Not the media's held flag,
/// which also means "Don't use audio" or phone audio in a meeting (Codex
/// on #239).
async fn call_on_hold(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    peer_held: bool,
) -> (bool, bool) {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let _ = qt.queue(move |_| {
        let _ = tx.send((calling::call_held(), calling::call_held_by_peer()));
    });
    let (ours, theirs) = rx.await.unwrap_or((false, false));
    (ours, theirs || peer_held)
}

/// The chat call we're watching without joining (its live roster).
fn watched_call() -> &'static tokio::sync::Mutex<Option<teams_cli::calling::live_roster::LiveRoster>>
{
    static W: OnceLock<tokio::sync::Mutex<Option<teams_cli::calling::live_roster::LiveRoster>>> =
        OnceLock::new();
    W.get_or_init(Default::default)
}

/// The live meetings' calls the Live meetings dialog watches, by thread.
fn watched_meetings()
-> &'static tokio::sync::Mutex<HashMap<String, teams_cli::calling::live_roster::LiveRoster>> {
    static W: OnceLock<
        tokio::sync::Mutex<HashMap<String, teams_cli::calling::live_roster::LiveRoster>>,
    > = OnceLock::new();
    W.get_or_init(Default::default)
}

/// Every view that can name a meeting's people, published again through
/// the meeting's masking (TASK-0642): the one list, run whenever the
/// masking changes (remask_call_views, after identity_mask::set says so).
/// identity_mask_tests checks that the publisher of every property it
/// classes as naming people is reached from here.
pub(crate) fn republish_people_views() {
    calling::republish_call_views();
    chat::remask_chat_views();
    // A masking that hides more than before: every open popup in every
    // window closes (a dialog, menu or card shows what it copied from the
    // views as they were: Report a concern, who reacted, a hover card, a
    // participant's menu...), but one that says it keeps
    // (`keepOnMasking`). The one path for them all (TASK-0642, Codex).
    if identity_mask::take_tightened() {
        // SAFETY: on the Qt thread (republish_people_views runs there);
        // the function only reads the windows' objects and calls close.
        let closed = unsafe { ost_close_popups_for_masking() };
        tracing::info!("masking tightened: {closed} popups closed");
    }
    // The profile card open or loading (ProfileCard, HoverCard): a card
    // for someone now hidden goes, and its answer still out is dropped
    // (Codex).
    if let Some(qt) = QT_THREAD.get() {
        let _ = qt.queue(|mut b| {
            if let Some(card) = profile_card_shown(&b.profile_card_json().to_string()) {
                PROFILE_CARD_GENERATION.fetch_add(1, Ordering::SeqCst);
                b.as_mut()
                    .set_profile_card_json(QString::from(card.as_str())); // identity_mask: profile_card_shown
            }
        });
    }
    // The Live meetings dialog's people (its map's lock is async).
    runtime().spawn(async {
        let out = meeting_rosters_json(&*watched_meetings().lock().await);
        CALENDAR.queue(move |c| {
            // identity_mask: meeting_rosters_shown masks them
            c.set_live_meeting_rosters_json(QString::from(meeting_rosters_shown(&out).as_str()))
        });
    });
}

/// {threadId: [{id, name}]} for the Live meetings dialog's avatar rows, as
/// the rosters have them: published only through meeting_rosters_shown,
/// in the Qt thread, so the masking in force as it is published applies
/// (a masking change while it's queued included; Codex).
fn meeting_rosters_json(
    map: &HashMap<String, teams_cli::calling::live_roster::LiveRoster>,
) -> String {
    let mut out = serde_json::Map::new();
    for (thread, sub) in map {
        let people = serde_json::Value::Array(
            sub.others()
                .map(|p| serde_json::json!({"id": p.id, "name": p.name}))
                .collect(),
        );
        out.insert(thread.clone(), people);
    }
    serde_json::Value::Object(out).to_string()
}

/// meeting_rosters_json's people as each meeting allows now: a meeting
/// that hides attendees' names, without them (TASK-0642).
fn meeting_rosters_shown(raw: &str) -> String {
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(raw) else {
        return "{}".into();
    };
    let mut out = serde_json::Map::new();
    for (thread, people) in map {
        let people = identity_mask::people_json(
            identity_mask::for_chat(&thread).as_ref(),
            &people.to_string(),
        );
        out.insert(thread, serde_json::from_str(&people).unwrap_or_default());
    }
    serde_json::Value::Object(out).to_string()
}

/// The watched call's roster for the header: [{id, name}] of who's in it.
fn live_roster_json(w: &teams_cli::calling::live_roster::LiveRoster) -> String {
    let people: Vec<serde_json::Value> = w
        .others()
        .map(|p| serde_json::json!({"id": p.id, "name": p.name}))
        .collect();
    serde_json::to_string(&people).unwrap_or_else(|_| "[]".into())
}

/// Run a breakout rooms action on the meeting `link` names and read the
/// rooms and settings back (the state call_breakout_rooms_json shows).
async fn breakout_run(
    action: &str,
    args: &serde_json::Value,
    link: &outgoing::MeetingLink,
) -> anyhow::Result<serde_json::Value> {
    use api::breakout_rooms as br;
    let main = br::Coords::new(
        link.tenant_id.as_deref().unwrap_or_default(),
        link.organizer_id.as_deref().unwrap_or_default(),
        &link.thread_id,
        &link.message_id,
    )?;
    let me = call_slot()
        .lock()
        .await
        .outgoing
        .as_ref()
        .map(|c| c.participant_id().to_string())
        .unwrap_or_default();
    breakout_run_at(action, args, &main, &br::new_version(&me)).await
}

/// A breakout rooms action on the meeting at `main`: `version` is the
/// change's `newVersion` (empty before the meeting: Teams' Breakout Rooms
/// tab sends none, services-breakout-rooms `g`).
async fn breakout_run_at(
    action: &str,
    args: &serde_json::Value,
    main: &api::breakout_rooms::Coords,
    version: &str,
) -> anyhow::Result<serde_json::Value> {
    use api::breakout_rooms as br;
    let client = TeamsClient::new().await?;
    let main = main.clone();
    let version = version.to_string();
    let total = args["total"].as_u64().unwrap_or(0) as usize;
    let str_of = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let rooms_now = || async { br::list(&client, &main).await };
    let pick = |rooms: &[br::Room], threads: &serde_json::Value| -> Vec<br::Coords> {
        let wanted: Vec<String> = threads
            .as_array()
            .map(|a| a.iter().map(str_of).collect())
            .unwrap_or_default();
        rooms
            .iter()
            .filter(|r| wanted.is_empty() || wanted.contains(&r.coords.thread))
            .map(|r| r.coords.clone())
            .collect()
    };
    let find = |rooms: &[br::Room], thread: &str| {
        rooms.iter().find(|r| r.coords.thread == thread).cloned()
    };
    let mut csv_warnings: Vec<String> = Vec::new();
    match action {
        "refresh" => {}
        "create" => {
            let rooms: Vec<br::NewRoom> = args["rooms"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| br::NewRoom {
                    name: str_of(&r["name"]),
                    participants: r["participants"].as_array().cloned().unwrap_or_default(),
                })
                .collect();
            if rooms.is_empty() {
                anyhow::bail!("No rooms to create");
            }
            let settings = args.get("settings").map(br::Settings::from_args);
            br::create(&client, &main, &rooms, settings.as_ref(), &version).await?;
        }
        "assign" => {
            let current = rooms_now().await?;
            let mut rooms = Vec::new();
            for r in args["rooms"].as_array().into_iter().flatten() {
                let mut room = find(&current, &str_of(&r["thread"])).context("No such room")?;
                if let Some(n) = r["name"].as_str() {
                    room.name = n.to_string();
                }
                room.participants = r["participants"].as_array().cloned().unwrap_or_default();
                rooms.push(room);
            }
            br::assign(&client, &main, &rooms, total, &version).await?;
        }
        "open" | "close" => {
            let current = rooms_now().await?;
            let rooms = pick(&current, &args["threads"]);
            if rooms.is_empty() {
                anyhow::bail!("No rooms");
            }
            if action == "open" {
                br::open(&client, &main, &rooms, total, &version).await?;
            } else {
                br::close(&client, &main, &rooms, total, &version).await?;
            }
        }
        "settings" => {
            br::set_settings(&client, &main, &br::Settings::from_args(args), &version).await?;
        }
        "add" => br::add_room(&client, &main, &str_of(&args["name"]), &[], &version).await?,
        "rename" => {
            let mut room =
                find(&rooms_now().await?, &str_of(&args["thread"])).context("No such room")?;
            room.name = str_of(&args["name"]);
            br::update_room(&client, &room, &version).await?;
        }
        "delete" => {
            let room =
                find(&rooms_now().await?, &str_of(&args["thread"])).context("No such room")?;
            br::delete_room(&client, &room.coords, &version).await?;
        }
        "delete_all" => br::delete_all(&client, &main, &rooms_now().await?, &version).await?,
        // Teams' Download CSV template: saved to Downloads.
        "csv_template" => {
            let dir = download_dir().context("No Downloads folder")?;
            let path =
                api::files::save_unique(&dir, br::CSV_TEMPLATE_NAME, br::CSV_TEMPLATE.as_bytes())?;
            tracing::info!(path = %path.display(), "breakout CSV template saved");
        }
        // Teams' Import from CSV: the rooms and their people from the file,
        // matched by email to the meeting's invitees; rooms already made
        // are replaced.
        "import_csv" => {
            // (A file URL from the dialog, decoded here, review M3a.)
            let path = crate::link_gate::file_url_to_path(&str_of(&args["path"]));
            if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                != Some("csv".into())
            {
                anyhow::bail!(
                    "We couldn't import this file. The file type, size, or content isn't supported. Please update the file and try again."
                );
            }
            let text = std::fs::read_to_string(&path).context("We couldn't import this file. The file type, size, or content isn't supported. Please update the file and try again.")?;
            let import = br::parse_csv(&text)?;
            let invitees = api::meeting_options::get(
                &client,
                &main.tenant,
                &main.organizer,
                &main.thread,
                &main.message,
            )
            .await?
            .invitees;
            let mut warnings: Vec<&str> = import.warnings.clone();
            let mut rooms = Vec::new();
            for (name, emails) in &import.rooms {
                let mut people = Vec::new();
                for email in emails {
                    let found = invitees.iter().find(|i| {
                        i["upn"]
                            .as_str()
                            .or(i["email"].as_str())
                            .is_some_and(|u| u.eq_ignore_ascii_case(email))
                    });
                    match found {
                        Some(i) if i["mri"].is_string() && i["objectId"].is_string() => people.push(json!({
                            "upn": email, "mri": i["mri"], "objectId": i["objectId"], "role": "admin",
                            "tenantId": i.get("tenantId").cloned().unwrap_or(json!(main.tenant)),
                        })),
                        _ => {
                            if !warnings.contains(&"UNMATCHED_PARTICIPANTS") {
                                warnings.push("UNMATCHED_PARTICIPANTS");
                            }
                        }
                    }
                }
                rooms.push(br::NewRoom {
                    name: name.clone(),
                    participants: people,
                });
            }
            let existing = rooms_now().await?;
            if !existing.is_empty() {
                br::delete_all(
                    &client,
                    &main,
                    &existing,
                    &(if version.is_empty() {
                        String::new()
                    } else {
                        br::new_version(version.split('_').next().unwrap_or_default())
                    }),
                )
                .await?;
            }
            br::create(&client, &main, &rooms, None, &version).await?;
            tracing::info!(rooms = rooms.len(), ?warnings, "breakout rooms imported");
            csv_warnings = warnings.iter().map(|w| w.to_string()).collect();
        }
        "announce" => {
            let threads: Vec<String> = rooms_now()
                .await?
                .into_iter()
                .map(|r| r.coords.thread)
                .collect();
            br::announce(&client, &main, &threads, &str_of(&args["message"])).await?;
        }
        other => anyhow::bail!("Unknown breakout action {other}"),
    }
    let rooms = rooms_now().await?;
    let settings = br::settings(&client, &main).await.unwrap_or_default();
    Ok(json!({
        "rooms": rooms.iter().map(|r| json!({
            "name": r.name,
            "thread": r.coords.thread,
            "join_url": r.join_url,
            "open": r.open,
            "participants": r.participants,
        })).collect::<Vec<_>>(),
        "settings": settings,
        "loaded": true,
        "warnings": csv_warnings,
    }))
}

/// What the call window shows of a meeting once it's joined (or resumed).
struct JoinedView {
    invite: String,
    /// The meeting's chat as the join names it (a meeting joined by its ID
    /// learns it here, or on admission).
    thread: String,
    capability: teams_cli::calling::meeting_options::MeetingCapability,
    processing: teams_cli::calling::roster::Processing,
    /// The meeting's recording consent and where we stand on it.
    recording_consent: (
        teams_cli::calling::recording_consent::Details,
        teams_cli::calling::recording_consent::Consent,
    ),
    ai_indicator: bool,
    meet_now: bool,
    has_audio: bool,
    can_dtmf: bool,
    // Camera and Share as the joined media allows (in the lobby Share
    // waits for the admission's links).
    can_video: bool,
    can_share: bool,
    started: bool,
    timers: teams_cli::calling::meeting_timer::Timers,
    /// The meeting's phone audio (call_phone_json, no call me yet).
    phone: String,
    /// The meeting as a town hall or webinar (call_event_json).
    event: String,
    /// Watching the meeting's stream (a town hall's attendee): the stream
    /// on offer and whether we wait in its lobby.
    stream: Option<(Option<teams_cli::calling::live_stream::StreamChoice>, bool)>,
    /// The breakout rooms the join already assigns us (call_breakout_json;
    /// empty when none).
    breakout: String,
    /// A meeting coming back from hold (call waiting): its Interpreter
    /// state is its own, not a fresh join's.
    resumed: bool,
}

/// call_phone_json for a call: Teams' PSTN state and dial-in details, and
/// where "Call me" stands.
fn phone_json(call: &OutgoingCall, state: &str, number: &str, error: &str) -> String {
    let p = call.phone_audio();
    serde_json::json!({
        "available": p.available,
        "dialIn": p.dial_in,
        "dialOut": p.dial_out,
        "dial": call.dial_in().map(|d| d.to_json()),
        "state": state,
        "number": number,
        "error": error,
    })
    .to_string()
}

/// The number "Call me" is calling, as shown.
static PHONE_NUMBER: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Your dial plan's normalization rules (Teams' dialPlanPolicy), once read.
static DIAL_PLAN: std::sync::RwLock<Option<teams_cli::calling::phone_audio::DialPlan>> =
    std::sync::RwLock::new(None);

fn dial_plan() -> teams_cli::calling::phone_audio::DialPlan {
    DIAL_PLAN
        .read()
        .ok()
        .and_then(|p| p.clone())
        .unwrap_or_default()
}

/// A channel action's result for QML (`channelActionResult`): `{op,
/// channel, ok, data | error}`. A priority or blocked list edit also names
/// its list and the person it was about (`mri`, failed or not), so each of
/// several edits sent together (the delegation onboarding's VIPs) can be
/// told apart, and a count (`seq`): the property only notifies a change, so
/// a retried edit failing the same way again still comes through.
fn channel_action_outcome(
    op: &str,
    channel: &str,
    arg: &str,
    result: &anyhow::Result<serde_json::Value>,
) -> serde_json::Value {
    let mut outcome = match result {
        Ok(data) => json!({ "op": op, "channel": channel, "ok": true, "data": data }),
        Err(e) => json!({ "op": op, "channel": channel, "ok": false, "error": short_error(e) }),
    };
    if op == "people-list-add" || op == "people-list-remove" {
        let a: serde_json::Value = serde_json::from_str(arg).unwrap_or_default();
        outcome["mri"] = json!(a["mri"].as_str().unwrap_or_default());
        outcome["list"] = a["list"].clone();
    }
    // Discover's answers name the request they answer, failed ones too:
    // the main window's Discover and its own window both hear every answer.
    if op.starts_with("discover-") {
        let a: serde_json::Value = serde_json::from_str(arg).unwrap_or_default();
        if let Some(req) = a.get("req") {
            outcome["req"] = req.clone();
        }
    }
    // Each outcome of these is told, though the same as the last (a second
    // failed Leave channel or team fold must show again).
    if matches!(
        op,
        "people-list-add"
            | "people-list-remove"
            | "leave-channel"
            | "team-collapsed"
            | "channel-members"
            | "tag-members"
            | "shared-with"
    ) {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        outcome["seq"] = json!(SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    }
    outcome
}

/// What Teams' dial pad dials for typed text (its `Ll`: anything but
/// digits, letters and `,;+*#` removed), or None when nothing is left.
fn dial_pad_target(text: &str) -> Option<String> {
    let raw: String = text
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || ",;+*#".contains(*c))
        .collect();
    (!raw.is_empty()).then_some(raw)
}

/// Read your dial plan (effective policy tenantDialPlan) once.
async fn load_dial_plan() {
    if DIAL_PLAN.read().is_ok_and(|p| p.is_some()) {
        return;
    }
    let r = async {
        let client = TeamsClient::new().await?;
        api::custom_emoji::effective_policies(&client, &["tenantDialPlan"]).await
    }
    .await;
    match r {
        Ok(v) => {
            let policy = v
                .pointer("/tenantDialPlan/value")
                .cloned()
                .unwrap_or_default();
            let plan = teams_cli::calling::phone_audio::DialPlan::from_policy(&policy);
            tracing::info!(rules = plan.has_rules(), "dial plan");
            if let Ok(mut w) = DIAL_PLAN.write() {
                *w = Some(plan);
            }
        }
        Err(e) => tracing::warn!("dial plan: {}", short_error(&e)),
    }
}

impl JoinedView {
    fn of(call: &OutgoingCall) -> Self {
        Self {
            invite: call.invite_url().unwrap_or_default().to_string(),
            thread: call.thread().to_string(),
            capability: call.capability(),
            processing: call.processing(),
            recording_consent: call.recording_consent(),
            ai_indicator: call.shows_ai_indicator(),
            meet_now: call.is_meet_now(),
            has_audio: call.audio_on(),
            can_dtmf: call.can_dtmf(),
            can_video: call.can_send_video(),
            can_share: call.can_share(),
            started: call.meeting_started(),
            timers: call.timers().clone(),
            phone: phone_json(call, "", "", ""),
            event: event_json(&call.event(), "", ""),
            stream: call
                .streaming()
                .then(|| (call.stream().cloned(), call.in_lobby())),
            breakout: call
                .joined_details()
                .and_then(teams_cli::calling::breakout::assigned_rooms_at_join)
                .map(|rooms| serde_json::to_string(&rooms).unwrap_or_default())
                .unwrap_or_default(),
            resumed: false,
        }
    }
}

/// The next meeting join asks for the attendee role (Preview as Attendee).
static JOIN_AS_ATTENDEE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The pre-join's joins, numbered (Join now, Preview as Attendee): the
/// pre-join's Cancel while Connecting (TASK-0605) stops every one up to the
/// latest, wherever it is (waiting for the preheat, promoting it, a fresh
/// join, or once joined); a later join is unaffected.
static PREJOIN_JOINS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static PREJOIN_STOPPED_UP_TO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// The pre-join join a fresh join (start_meeting_join) belongs to; 0 when
/// it isn't one.
pub(crate) static PREJOIN_FRESH_JOIN: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

/// The pre-join's Cancel while Connecting is hanging up: the call view
/// goes straight back to no call, not to an ended call's window.
pub(crate) static END_QUIETLY: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// The pre-join's CAPTCHA requests so far: only the newest one's answer
/// is shown.
pub(crate) static CAPTCHA_REQUESTS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

/// Number a new pre-join join.
pub(crate) fn new_prejoin_join() -> u64 {
    PREJOIN_JOINS.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1
}

/// Cancel while Connecting: every pre-join join so far is stopped.
pub(crate) fn stop_prejoin_joins() {
    PREJOIN_STOPPED_UP_TO.store(
        PREJOIN_JOINS.load(std::sync::atomic::Ordering::SeqCst),
        std::sync::atomic::Ordering::SeqCst,
    );
}

/// Whether pre-join join `join` was stopped (never for 0, not a pre-join
/// join).
pub(crate) fn prejoin_stopped(join: u64) -> bool {
    join != 0 && PREJOIN_STOPPED_UP_TO.load(std::sync::atomic::Ordering::SeqCst) >= join
}

/// The pre-join's answers to the meeting's checks (its CAPTCHA, the
/// pre-meeting consent, TASK-0625), for the join Join now starts next.
pub(crate) static PREJOIN_ANSWERS: std::sync::Mutex<
    Option<teams_cli::calling::join_checks::JoinAnswers>,
> = std::sync::Mutex::new(None);

/// The pre-join's CAPTCHA as last fetched (what its answer names).
pub(crate) static PREJOIN_CAPTCHA: std::sync::Mutex<
    Option<teams_cli::calling::join_checks::CaptchaChallenge>,
> = std::sync::Mutex::new(None);

pub(crate) fn set_prejoin_answers(a: Option<teams_cli::calling::join_checks::JoinAnswers>) {
    *PREJOIN_ANSWERS.lock().unwrap_or_else(|e| e.into_inner()) = a;
}

/// A pre-join's answers and CAPTCHA belong to it: dropped when it's
/// abandoned or another one opens.
pub(crate) fn clear_prejoin_answers() {
    *PREJOIN_ANSWERS.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *PREJOIN_CAPTCHA.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub(crate) fn take_prejoin_answers() -> Option<teams_cli::calling::join_checks::JoinAnswers> {
    PREJOIN_ANSWERS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
}

/// The Edit display name waiting for its result (its operation id): Teams
/// says "Couldn't update display name." when the result rejects it or
/// none comes within its timeout (TASK-0623).
pub(crate) static PENDING_RENAME: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Whether a rename result (or its timeout) is the pending rename's: it's
/// no longer pending then.
pub(crate) fn take_pending_rename(op: &str) -> bool {
    let mut p = PENDING_RENAME.lock().unwrap_or_else(|e| e.into_inner());
    if !op.is_empty() && *p == op {
        p.clear();
        true
    } else {
        false
    }
}

/// The next meeting join is without the computer's audio (a pre-join's
/// Don't use audio, the companion selection's Add this device): its media
/// starts without audio.
static JOIN_WITHOUT_AUDIO: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Whether a meeting join is without audio: a move (into a breakout room
/// or back, `moving`: the audio as the window showed it in the call left)
/// takes the call it leaves along; any other join what was asked
/// (`asked`, JOIN_WITHOUT_AUDIO).
fn join_without_audio(asked: bool, moving: Option<bool>) -> bool {
    moving.map_or(asked, |audio_on| !audio_on)
}

/// A move's audio (into a breakout room or back): the window's, armed in
/// the queued step that starts the move's join, directly before it, and
/// taken by that join first thing; never left for a later join (a move
/// that goes no further arms nothing).
#[derive(Default)]
pub(super) struct MoveAudio(Option<bool>);

impl MoveAudio {
    fn arm(&mut self, audio_on: bool) {
        self.0 = Some(audio_on);
    }

    fn take(&mut self) -> Option<bool> {
        self.0.take()
    }
}

/// The call window's audio choices (Don't use audio, Turn audio on),
/// numbered on the Qt thread: each is set on the call in its own task, and
/// only the last one made is (two quick ones may run in either order).
static AUDIO_CHOICES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn next_audio_choice() -> u64 {
    AUDIO_CHOICES.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1
}

/// Whether `choice` is still the last audio choice made.
fn last_audio_choice(choice: u64) -> bool {
    AUDIO_CHOICES.load(std::sync::atomic::Ordering::SeqCst) == choice
}

/// What the call window shows of the mic and the audio, kept as it's set
/// (`calling::set_call_muted`, `set_call_has_audio`; a mute click as its
/// call takes it) so a call shown in a task (back from a room, a failed
/// move, a move's call answered: TASK-1131) takes it under the slot's lock,
/// not as it was when the task began.
static WINDOW_MUTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static WINDOW_AUDIO_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub(super) fn window_shows_muted(muted: bool) {
    WINDOW_MUTED.store(muted, std::sync::atomic::Ordering::SeqCst);
}

pub(super) fn window_shows_audio(audio_on: bool) {
    WINDOW_AUDIO_ON.store(audio_on, std::sync::atomic::Ordering::SeqCst);
}

/// The mirrors' part of a window update queued from a task: none. The
/// mirror has one writer, where the mute or audio is decided (a task under
/// the slot's lock, or the Qt thread's own set_call_muted); the window only
/// follows, so an older update running late can't write over a newer
/// click (TASK-1131).
pub(super) fn window_follows_muted(_muted: bool) {}

/// As [`window_follows_muted`], for the audio.
pub(super) fn window_follows_audio(_audio_on: bool) {}

/// The window's mute as a call shown takes it: a mute only (unmuting asks
/// what toggle_mute asks: the meeting's mute, the recording consent; see
/// `unmute_as_shown`).
fn shown_mute(window_muted: bool) -> Option<bool> {
    window_muted.then_some(true)
}

/// A call shown (again: back from a room, a failed move; or a move's call
/// answered, let in): the mute, then the audio as the window shows them,
/// then resumed (`resume`), so not one frame goes out the other way.
fn as_window_shows(call: &outgoing::OutgoingCall, resume: bool) {
    call.shown_again(
        shown_mute(WINDOW_MUTED.load(std::sync::atomic::Ordering::SeqCst)),
        Some(WINDOW_AUDIO_ON.load(std::sync::atomic::Ordering::SeqCst)),
        resume,
    );
}

/// The mute of the call being started now (placed, answered, joined,
/// moved, transferred, a consult): made with its start value on the Qt
/// thread (or under the slot's lock) before its request goes out, so a
/// mute click from then on reaches it (`toggle_mute`); the call's session
/// takes this same flag (`with_call_mute`). Ended (`end_start`) under the
/// slot's lock when the call is in the slot, failed or left (TASK-1131).
static STARTING_MUTE: std::sync::Mutex<Option<std::sync::Weak<std::sync::atomic::AtomicBool>>> =
    std::sync::Mutex::new(None);

fn begin_mute(start: bool) -> std::sync::Arc<std::sync::atomic::AtomicBool> {
    let mute = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(start));
    *STARTING_MUTE.lock().unwrap_or_else(|e| e.into_inner()) =
        Some(std::sync::Arc::downgrade(&mute));
    mute
}

/// [`begin_mute`] for a call whose media is up already (a preheated
/// join's): its own flag, set to `start`, is the one a click reaches.
fn begin_mute_of(
    flag: std::sync::Arc<std::sync::atomic::AtomicBool>,
    start: bool,
) -> std::sync::Arc<std::sync::atomic::AtomicBool> {
    flag.store(start, std::sync::atomic::Ordering::SeqCst);
    *STARTING_MUTE.lock().unwrap_or_else(|e| e.into_inner()) =
        Some(std::sync::Arc::downgrade(&flag));
    flag
}

/// The mute of a call still starting, if any.
fn starting_mute() -> Option<std::sync::Arc<std::sync::atomic::AtomicBool>> {
    STARTING_MUTE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(std::sync::Weak::upgrade)
}

/// `mute`'s call is started (or isn't): a later click goes to the slot's
/// calls. (Another start since then keeps its own.)
fn end_start(mute: &std::sync::Arc<std::sync::atomic::AtomicBool>) {
    let mut s = STARTING_MUTE.lock().unwrap_or_else(|e| e.into_inner());
    if s.as_ref()
        .and_then(std::sync::Weak::upgrade)
        .is_some_and(|m| std::sync::Arc::ptr_eq(&m, mute))
    {
        *s = None;
    }
}

/// A started call stored in the slot (under its lock): its own mute
/// flag should be the one handed in (`mute`); if it isn't (a start whose
/// scope is missing, the SDES media's own), it's set from that flag
/// (warned once: the live run reads that it never appears). Then the start
/// is over. The mute the window shows from here is returned (TASK-1131).
fn settle_start(
    mute: &std::sync::Arc<std::sync::atomic::AtomicBool>,
    call_flag: Option<&std::sync::Arc<std::sync::atomic::AtomicBool>>,
    set_call: impl FnOnce(bool),
) -> bool {
    static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let value = mute.load(std::sync::atomic::Ordering::SeqCst);
    match call_flag {
        Some(f) if std::sync::Arc::ptr_eq(f, mute) => {}
        Some(_) => {
            if !WARNED.swap(true, std::sync::atomic::Ordering::SeqCst) {
                tracing::warn!(
                    muted = value,
                    "TASK-1131: a started call's mute isn't the flag handed in; set from it"
                );
            }
            set_call(value);
        }
        // No WebRTC media (the SDES media's mute is apart): set from it.
        None => set_call(value),
    }
    end_start(mute);
    value
}

/// What a call shown takes of the window's mute once it's shown
/// (`unmute_as_shown`), read under the slot's lock.
#[derive(Debug, PartialEq, Eq)]
enum AsShown {
    /// The window shows the mic on: the call is unmuted (with the checks).
    Unmute,
    /// The meeting muted it, or consent is asked: the window shows muted.
    ShowMuted,
    /// A new call, muted: the meeting is told.
    Tell,
    Nothing,
}

fn as_shown_step(call_muted: bool, blocked: bool, tell: bool) -> AsShown {
    let window_muted = WINDOW_MUTED.load(std::sync::atomic::Ordering::SeqCst);
    if !window_muted && call_muted {
        if blocked {
            AsShown::ShowMuted
        } else {
            AsShown::Unmute
        }
    } else if tell && call_muted {
        AsShown::Tell
    } else {
        AsShown::Nothing
    }
}

/// The window shows `muted` (a started call's, as it's stored): its value
/// for the tasks at once, the window queued while the slot is held.
fn show_started_mute(qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>, muted: bool) {
    window_shows_muted(muted);
    let _ = qt.queue(move |_| calling::set_call_muted_shown(muted));
}

/// A transfer's replacement is answered muted (the call it replaces was),
/// set for the length of its accept_call only (TASK-1131).
static REPLACEMENT_START_MUTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// The window's muteOnJoin (a pre-join's mic off, Preview as Attendee, the
/// harness's joins): a join that isn't a move starts with it (TASK-1131).
static JOIN_MUTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Mute clicks, numbered: a correction made for one (`unmute_as_shown`)
/// stands only if none came after it.
static MUTE_TURNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Which of the slot's calls a mute click sets (TASK-1131): the call shown
/// (active, or outgoing unless the meeting muted it, which is asked), and
/// during a move the call being left, which still sends until the next one
/// answers (unmuted only if the meeting hasn't muted it).
#[derive(Debug, PartialEq, Eq)]
struct MuteRoute {
    outgoing: bool,
    moved_from: bool,
    ask: bool,
}

fn mute_route(
    muted: bool,
    outgoing_server_muted: Option<bool>,
    moved_from_server_muted: Option<bool>,
) -> MuteRoute {
    let ask = !muted && outgoing_server_muted == Some(true);
    MuteRoute {
        outgoing: outgoing_server_muted.is_some() && !ask,
        moved_from: moved_from_server_muted.is_some_and(|server| muted || !server),
        ask,
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod join_audio_tests {
    use super::*;

    // TASK-1131: a click during a move reaches the call being left, which
    // still sends; an unmute never opens a mic the meeting muted.
    #[test]
    fn a_mute_during_a_move_reaches_the_call_being_left() {
        let r = mute_route(true, None, Some(false));
        assert!(r.moved_from, "the call being left kept its mic: {r:?}");
        assert!(mute_route(true, None, Some(true)).moved_from);
        assert!(mute_route(false, None, Some(false)).moved_from);
        assert!(
            !mute_route(false, None, Some(true)).moved_from,
            "unmuted what the meeting muted"
        );
        assert_eq!(
            mute_route(false, Some(true), None),
            MuteRoute {
                outgoing: false,
                moved_from: false,
                ask: true
            }
        );
        assert_eq!(
            mute_route(true, Some(false), None),
            MuteRoute {
                outgoing: true,
                moved_from: false,
                ask: false
            }
        );
    }

    /// The starting registry and the window's mirror are the process's:
    /// the tests on them one at a time.
    static SHARED: std::sync::Mutex<()> = std::sync::Mutex::new(());

    // TASK-1131: the call being started takes the flag a click sets, from
    // its start on, until it's in the slot; another start doesn't end it.
    #[test]
    fn a_call_starting_is_reached_until_it_is_in_the_slot() {
        let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        let m = begin_mute(false);
        let s = starting_mute().expect("the call starting isn't reachable");
        assert!(std::sync::Arc::ptr_eq(&s, &m));
        s.store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(m.load(std::sync::atomic::Ordering::SeqCst));
        let other = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        end_start(&other);
        assert!(
            starting_mute().is_some(),
            "another call's end ended this start"
        );
        end_start(&m);
        assert!(starting_mute().is_none());
        // A start that went (its flag dropped) is nobody's.
        let gone = begin_mute(true);
        drop(gone);
        assert!(starting_mute().is_none());
    }

    // TASK-1131: a started call's store: its own flag is the one handed in
    // (nothing to set), or a foreign one is set from it, muted or unmuted;
    // a click before the store counts; after it the start is over (a
    // click goes to the slot's call).
    #[test]
    fn a_started_call_is_stored_with_the_mute_its_start_had() {
        use std::sync::atomic::Ordering::SeqCst;
        let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        let m = begin_mute(false);
        starting_mute().unwrap().store(true, SeqCst); // a click while it rang
        assert!(settle_start(&m, Some(&m), |_| panic!(
            "its own flag was set again"
        )));
        assert!(
            starting_mute().is_none(),
            "the start isn't over after the store"
        );
        for start in [true, false] {
            let m = begin_mute(start);
            let foreign = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(!start));
            let shown = settle_start(&m, Some(&foreign), |v| foreign.store(v, SeqCst));
            assert_eq!(shown, start);
            assert_eq!(
                foreign.load(SeqCst),
                start,
                "a foreign flag wasn't set from the call's mute"
            );
        }
        let m = begin_mute(true);
        let mut set = None;
        assert!(settle_start(&m, None, |v| set = Some(v)));
        assert_eq!(set, Some(true));
    }

    // TASK-1131: what a call shown takes is read from the window as it is
    // under the slot's lock: a click that muted it before (its task sets
    // the mirror there) is never undone by an unmute.
    #[test]
    fn a_call_shown_after_a_mute_click_is_not_unmuted() {
        let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        window_shows_muted(false);
        window_shows_muted(true); // the click, under the lock
        assert_eq!(
            as_shown_step(true, false, true),
            AsShown::Tell,
            "a muted click was undone"
        );
        assert_eq!(as_shown_step(true, false, false), AsShown::Nothing);
        window_shows_muted(false);
        assert_eq!(as_shown_step(true, false, false), AsShown::Unmute);
        assert_eq!(as_shown_step(true, true, false), AsShown::ShowMuted);
        assert_eq!(as_shown_step(false, false, true), AsShown::Nothing);
    }

    // The mirror has one writer, where the mute is decided: a window update
    // queued earlier (a store's "unmuted") that runs after a click's task
    // mirrored "muted" leaves the mirror as the click set it, and the call
    // isn't unmuted from it.
    #[test]
    fn an_older_window_update_leaves_the_mirror_as_a_click_set_it() {
        let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        window_shows_muted(false); // a store, its window update queued
        window_shows_muted(true); // the click's task, under the lock
        window_follows_muted(false); // the store's update runs late
        assert!(
            WINDOW_MUTED.load(std::sync::atomic::Ordering::SeqCst),
            "an older window update undid a click's mute"
        );
        assert_eq!(as_shown_step(true, false, false), AsShown::Nothing);
        window_shows_muted(false);
    }

    // The same for the audio: an older window update ("with audio") that
    // runs after an audio choice's task mirrored "without" leaves it so.
    #[test]
    fn an_older_window_update_leaves_the_audio_mirror_as_a_choice_set_it() {
        let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        window_shows_audio(true);
        window_shows_audio(false);
        window_follows_audio(true);
        assert!(
            !WINDOW_AUDIO_ON.load(std::sync::atomic::Ordering::SeqCst),
            "an older window update undid an audio choice"
        );
        window_shows_audio(true);
    }

    // A call shown (or answered in a move) takes the window's mute; an
    // unmute isn't taken here (it goes through toggle_mute's checks).
    #[test]
    fn a_call_shown_takes_the_windows_mute_never_an_unmute() {
        assert_eq!(
            shown_mute(true),
            Some(true),
            "the window's mute wasn't taken"
        );
        assert_eq!(shown_mute(false), None);
    }

    // TASK-1126: a move between meetings keeps the audio as it was in the
    // call left; a pre-join's choice counts only for a join that isn't one.
    #[test]
    fn a_move_takes_the_audio_of_the_call_it_leaves() {
        assert!(
            join_without_audio(false, Some(false)),
            "a room without audio gets audio"
        );
        assert!(!join_without_audio(false, Some(true)));
        assert!(
            !join_without_audio(true, Some(true)),
            "a stale pre-join choice took the move"
        );
        assert!(join_without_audio(true, None));
        assert!(!join_without_audio(false, None));
    }

    // A move armed and joined, then a join asked without audio: the
    // move's audio isn't left for it (it would join WITH audio).
    #[test]
    fn a_join_after_a_move_is_as_asked() {
        let mut m = MoveAudio::default();
        m.arm(true);
        assert_eq!(m.take(), Some(true));
        assert!(
            join_without_audio(true, m.take()),
            "the last move's audio took the join"
        );
        // Nothing armed (a move that went no further): as asked.
        assert!(join_without_audio(true, MoveAudio::default().take()));
    }

    #[test]
    fn only_the_last_audio_choice_is_set() {
        let first = next_audio_choice();
        let second = next_audio_choice();
        assert!(!last_audio_choice(first) && last_audio_choice(second));
    }
}
/// The call window's Notes were opened in this call (Teams then keeps
/// acknowledging the notes election).
static NOTES_OPEN: AtomicBool = AtomicBool::new(false);

/// call_stream_json's text.
fn stream_json(lobby: bool, url: &str, player: &str) -> String {
    serde_json::json!({ "lobby": lobby, "url": url, "player": player }).to_string()
}

/// The loopback server playing the town hall we watch, and the stream it serves.
static STREAM_PROXY: std::sync::Mutex<
    Option<(String, teams_cli::calling::live_stream::StreamProxy)>,
> = std::sync::Mutex::new(None);

/// The audio recap chapter being played (its loopback HLS proxy).
static RECAP_AUDIO_PROXY: std::sync::Mutex<Option<teams_cli::calling::live_stream::StreamProxy>> =
    std::sync::Mutex::new(None);

fn stop_stream_proxy() {
    if let Ok(mut p) = STREAM_PROXY.lock() {
        *p = None;
    }
}

/// Serve the offered stream to the call window's player (a new server when
/// the stream's address changes) and tell the window.
fn update_stream(
    choice: Option<teams_cli::calling::live_stream::StreamChoice>,
    lobby: bool,
    qt: cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
) {
    runtime().spawn(async move {
        let first = choice.as_ref().and_then(|c| c.url().map(str::to_string)).unwrap_or_default();
        let player = choice.as_ref().map(|c| c.player_type.clone()).unwrap_or_default();
        let current = STREAM_PROXY.lock().ok().and_then(|p| p.as_ref().map(|(u, s)| (u.clone(), s.url.clone())));
        let url = match (current, choice) {
            (Some((u, local)), _) if u == first && !first.is_empty() => local,
            (_, Some(c)) if !first.is_empty() => match teams_cli::calling::live_stream::StreamProxy::start(&c).await {
                Ok(p) => {
                    tracing::info!(player = %player, "town hall stream: serving it to the player");
                    let local = p.url.clone();
                    if let Ok(mut slot) = STREAM_PROXY.lock() {
                        *slot = Some((first.clone(), p));
                    }
                    local
                }
                Err(e) => {
                    tracing::warn!("town hall stream: {}", short_error(&e));
                    String::new()
                }
            },
            _ => String::new(),
        };
        let text = stream_json(lobby, &url, &player);
        let _ = qt.queue(move |_| calling::set_call_stream_json(QString::from(text.as_str())));
    });
}

/// call_event_json: the meeting's event facts ("" when it isn't a town
/// hall or webinar and has no green room), what's being done and what
/// failed.
fn event_json(e: &teams_cli::calling::live_event::LiveEvent, busy: &str, failed: &str) -> String {
    if !e.is_event() && !e.staging {
        // A meeting with Q&A on has Teams' Q&A on the bar too (measured in
        // Teams on the web, 2026-11-26: Chat, Q&A, People…); nothing else of
        // an event applies.
        // Nor does a policy that turns breakout rooms off (Teams'
        // isBreakoutRoomsAllowed hides Rooms).
        let mut v = serde_json::Map::new();
        if e.qna {
            v.insert("qna".into(), true.into());
        }
        if e.breakout_rooms_blocked {
            v.insert("breakoutRoomsBlocked".into(), true.into());
        }
        if !e.conversation_start.is_empty() {
            v.insert(
                "conversationStartTime".into(),
                e.conversation_start.clone().into(),
            );
        }
        if e.ip_video_blocked {
            v.insert("ipVideoBlocked".into(), true.into());
        }
        if !e.breakout_managers.is_empty() {
            v.insert(
                "breakoutManagers".into(),
                e.breakout_managers.clone().into(),
            );
        }
        return if v.is_empty() {
            String::new()
        } else {
            serde_json::Value::Object(v).to_string()
        };
    }
    let mut v = serde_json::to_value(e).unwrap_or_default();
    v["eventPhase"] = serde_json::json!(e.event_phase());
    v["managed"] = serde_json::json!(e.managed());
    v["preview"] = serde_json::json!(e.preview());
    v["busy"] = serde_json::json!(busy);
    v["failed"] = serde_json::json!(failed);
    v.to_string()
}

/// Leave the meeting we moved out of (its media is already off).
/// Leave a preheated call, or withdraw it while it's being placed.
/// What Join now finds of the pre-join's preheated call.
enum PrejoinPick {
    /// Still being placed: wait for it and join that.
    Placing,
    /// Up, for this meeting: promote it (with the breakout rooms its
    /// updates assigned us).
    Preheated(Box<OutgoingCall>, Option<String>),
    /// None, or not this meeting's (withdrawn): join afresh.
    Fresh,
}

/// Look at the preheat for Join now on `url`, under the call slot's lock.
/// Still being placed: Teams never leaves and rejoins (it promotes its
/// preheated call), so it is marked as joining and waited for. Leaving
/// instead ended a town hall for its streaming attendees when we were its
/// only presenter: the service closes the conversation once no non-hidden
/// participant is left (conversationEnd subCode 5020, "This conversation
/// has ended as there are no non-hidden participants in the incoming
/// roster.", seen 2026-11-19). Up (Teams leaves it after a minute) and for
/// this meeting: taken to be promoted.
async fn pick_prejoin_preheat(url: &str) -> PrejoinPick {
    let mut slot = call_slot().lock().await;
    if let Some(p) = slot.preheat.as_mut()
        && p.url == url
        && p.call.is_none()
        && p.cancel.is_some()
    {
        p.joining = true;
        return PrejoinPick::Placing;
    }
    match slot.preheat.take() {
        Some(mut p) if p.url == url && p.call.is_some() => {
            p.stop.notify_one();
            match p.call.take() {
                Some(c) => PrejoinPick::Preheated(Box::new(c), p.breakout.take()),
                None => PrejoinPick::Fresh,
            }
        }
        Some(p) => {
            // Not up yet, or another meeting's: withdraw it and join
            // afresh.
            p.stop.notify_one();
            dispose_preheat(p);
            PrejoinPick::Fresh
        }
        None => PrejoinPick::Fresh,
    }
}

fn dispose_preheat(mut p: Preheat) {
    if let Some(cancel) = p.cancel.take() {
        let _ = cancel.send(());
    }
    let call = p.call.take();
    runtime().spawn(async move {
        // Its conversation ending as we leave is its own, not a call's.
        call_slot().lock().await.left_tags.push(p.tag.clone());
        if let Some(call) = call {
            match call.leave().await {
                Ok(()) => tracing::info!("left the preheated call"),
                Err(e) => tracing::warn!("leaving the preheated call: {}", short_error(&e)),
            }
        }
    });
}

/// The pre-join's details `now` with a meeting theme's fetched pictures
/// (`pictured`), while they still show the meeting the pictures were
/// fetched for (`first`, the details that went out with its theme): the
/// same title, times and theme. Whatever changed meanwhile (the meeting's
/// checks) stays (TASK-0780).
fn with_theme_pictures(
    now: &str,
    first: &serde_json::Value,
    pictured: serde_json::Value,
) -> Option<String> {
    let mut now: serde_json::Value = serde_json::from_str(now).ok()?;
    if !["title", "start", "end", "theme"]
        .iter()
        .all(|k| now[*k] == first[*k])
    {
        return None;
    }
    now["theme"] = pictured;
    Some(now.to_string())
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod theme_pictures_tests {
    use super::with_theme_pictures;
    use serde_json::json;

    fn first() -> serde_json::Value {
        json!({
            "title": "Review", "start": "1", "end": "2",
            "theme": { "name": "OST", "accent": "#167878", "logoLight": "", "logoDark": "" },
            "checks": {},
        })
    }

    #[test]
    fn the_pictures_join_the_details_with_checks_that_changed_meanwhile() {
        let mut now = first();
        now["checks"] = json!({ "captcha": true });
        let mut pictured = first()["theme"].clone();
        pictured["logoLight"] = json!("file:///cache/meeting-themes/a.img");
        let out: serde_json::Value = serde_json::from_str(
            &with_theme_pictures(&now.to_string(), &first(), pictured).unwrap(),
        )
        .unwrap();
        assert_eq!(
            out["theme"]["logoLight"],
            "file:///cache/meeting-themes/a.img"
        );
        assert_eq!(out["checks"]["captcha"], true);
    }

    #[test]
    fn no_pictures_for_a_closed_or_another_meetings_pre_join() {
        let pictured = first()["theme"].clone();
        assert_eq!(with_theme_pictures("", &first(), pictured.clone()), None);
        let mut other = first();
        other["title"] = json!("Standup");
        assert_eq!(
            with_theme_pictures(&other.to_string(), &first(), pictured.clone()),
            None
        );
        let mut unthemed = first();
        unthemed["theme"] = serde_json::Value::Null;
        assert_eq!(
            with_theme_pictures(&unthemed.to_string(), &first(), pictured),
            None
        );
    }
}

/// The pre-join window opened for a meeting: join it hidden as Teams'
/// preheat does, and tell the window whether it offers Phone audio as
/// Teams' pre-join decides it (teams_cli::calling::phone_audio::
/// prejoin_pstn): from the meeting's latest details once they can tell,
/// else 15 s after the window opened from whether it allows PSTN
/// conferencing. The call stays until Join now or Cancel, or a minute
/// (Teams then leaves it).
async fn preheat_for_prejoin(
    qt: cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    url: String,
    link: outgoing::MeetingLink,
) {
    use teams_cli::calling::phone_audio::{
        PSTN_CAPABILITIES_TIMEOUT, has_meeting_details, prejoin_fallback, prejoin_pstn,
    };
    let opened = tokio::time::Instant::now();
    let tag = outgoing::new_call_tag();
    let stop = std::sync::Arc::new(tokio::sync::Notify::new());
    let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel();
    {
        let mut slot = call_slot().lock().await;
        if let Some(old) = slot.preheat.take() {
            old.stop.notify_one();
            dispose_preheat(old);
        }
        slot.preheat = Some(Preheat {
            url,
            tag: tag.clone(),
            call: None,
            cancel: Some(cancel_tx),
            stop: stop.clone(),
            breakout: None,
            joining: false,
            early: Vec::new(),
        });
    }
    let ours = |slot: &CallSlot| slot.preheat.as_ref().is_some_and(|p| p.tag == tag);
    let publish = |available: bool, how: &'static str| {
        let tag = tag.clone();
        let qt = qt.clone();
        async move {
            if call_slot()
                .lock()
                .await
                .preheat
                .as_ref()
                .is_none_or(|p| p.tag != tag)
            {
                return;
            }
            tracing::info!(available, how, "pre-join phone audio");
            let json = serde_json::json!({ "checked": true, "available": available }).to_string();
            let _ =
                qt.queue(move |_| calling::set_prejoin_phone_json(QString::from(json.as_str())));
        }
    };
    let mut events = teams_cli::event_hub::subscribe();
    // The meeting's checks as they come, from the call's answer and its
    // updates (Teams merges them), whether or not the pre-join's info is
    // out yet; `info_out` once it is.
    let mut checks = teams_cli::calling::join_checks::JoinChecks::default();
    let mut info_out = false;
    // (Our MRI: the checks in a later update are ours.)
    let me_mri = teams_cli::config::Config::load()
        .ok()
        .and_then(|c| c.self_mri())
        .unwrap_or_default();
    tracing::info!("pre-join: preheating the meeting's call");
    let start = outgoing::preheat_meeting(&link, &tag, cancel_rx);
    tokio::pin!(start);
    let mut placed = false;
    let mut decided = false;
    let mut latest: Option<serde_json::Value> = None;
    let mut expires: Option<tokio::time::Instant> = None;
    let fallback_at = opened + PSTN_CAPABILITIES_TIMEOUT;
    loop {
        tokio::select! {
            r = &mut start, if !placed => {
                placed = true;
                let mut slot = call_slot().lock().await;
                match r {
                    Ok(call) if ours(&slot) => {
                        tracing::info!(in_lobby = call.in_lobby(), "pre-join: the call is preheated");
                        if let Some(d) = call.joined_details() {
                            latest = Some(d.clone());
                            // Its title and times, for a pre-join opened
                            // from a link (Teams' pre-join shows them).
                            if let Some(i) = teams_cli::calling::meeting_info::from_join_response(d) {
                                // (And how many are in it already: Teams'
                                // auto-mute, TASK-0605.)
                                // (And who is in it already: Teams' auto-mute
                                // and the header's participant summary,
                                // TASK-0605, TASK-0625.)
                                let people = teams_cli::calling::roster::prejoin_people(
                                    &call.joined_roster(),
                                    call.endpoint_id(),
                                );
                                tracing::info!(present = %people["present"], organizers = %people["organizers"], "pre-join: people in the meeting");
                                checks.merge(&call.join_checks());
                                info_out = true;
                                // The meeting's theme (Teams Premium's meeting
                                // customization policy, TASK-0780): its colour
                                // now, its pictures once fetched (below).
                                let theme = api::meeting_branding::branding_info(d)
                                    .and_then(api::meeting_branding::meeting_theme);
                                let info = serde_json::json!({
                                    "theme": theme.as_ref().map(|t| serde_json::json!({
                                        "name": t.name,
                                        "accent": t.accent,
                                        // Teams' shades of the accent on its
                                        // light and dark reference colours
                                        // (null: Teams' own colours there).
                                        "light": crate::meeting_palette::theme_shades(&t.accent, false),
                                        "dark": crate::meeting_palette::theme_shades(&t.accent, true),
                                        "logoLight": "", "logoDark": "",
                                        "backgroundLight": "", "backgroundDark": "",
                                    })),
                                    "title": i.title,
                                    "start": i.start.map(|t| t.to_string()).unwrap_or_default(),
                                    "end": i.end.map(|t| t.to_string()).unwrap_or_default(),
                                    "present": people["present"],
                                    "organizers": people["organizers"],
                                    "lobby": people["lobby"],
                                    "people": people["people"],
                                    "meetingType": teams_cli::calling::meeting_options::meeting_type(d),
                                    // What the meeting asks before it lets
                                    // us in (TASK-0625): Teams' pre-join
                                    // stops Join now for each.
                                    "checks": checks.to_json(),
                                    // Teams' pre-join alert (TASK-0625): OST
                                    // signs in, so never as a guest.
                                    "alert": teams_cli::calling::meeting_options::meeting_capability(d)
                                        .and_then(|c| teams_cli::calling::meeting_options::prejoin_alert(&c, false))
                                        .unwrap_or_default(),
                                })
                                .to_string();
                                // (Queued first: the pictures' update below
                                // can't arrive before the details it merges
                                // into, even when they're cached.)
                                let first = info.clone();
                                let _ = qt.queue(move |_| calling::set_prejoin_info_json(QString::from(info.as_str())));
                                if let Some(t) = theme {
                                    // Its pictures, then merged into the
                                    // details the pre-join shows by then, if
                                    // they're still this meeting's.
                                    let qt = qt.clone();
                                    runtime().spawn(async move {
                                        let first: serde_json::Value = serde_json::from_str(&first).unwrap_or_default();
                                        let mut pictured = first["theme"].clone();
                                        for (k, uri) in [
                                            ("logoLight", t.logo_light),
                                            ("logoDark", t.logo_dark),
                                            ("backgroundLight", t.background_light),
                                            ("backgroundDark", t.background_dark),
                                        ] {
                                            if !uri.is_empty() {
                                                pictured[k] = crate::video_effects::theme_image(&uri).await.into();
                                            }
                                        }
                                        let _ = qt.queue(move |_| {
                                            let now = calling::prejoin_info_json().to_string();
                                            if let Some(updated) = with_theme_pictures(&now, &first, pictured) {
                                                calling::set_prejoin_info_json(QString::from(updated.as_str()));
                                            }
                                        });
                                    });
                                }
                            }
                        }
                        // No meeting details to go with them: the checks go
                        // out on their own (later updates then add to them).
                        if !info_out {
                            checks.merge(&call.join_checks());
                            info_out = true;
                            let info = serde_json::json!({ "checks": checks.to_json() }).to_string();
                            let _ = qt.queue(move |_| calling::set_prejoin_info_json(QString::from(info.as_str())));
                        }
                        // A town hall we present in: Teams' split Join now.
                        let e = call.event();
                        let ev = if e.streaming && !call.streaming() {
                            let me = teams_cli::config::Config::load().ok().and_then(|c| c.object_id()).unwrap_or_default();
                            let organizer = call.organizer_oid().is_some_and(|o| o.eq_ignore_ascii_case(&me));
                            serde_json::json!({ "joinAs": if organizer { "Organizer" } else { "Presenter" } }).to_string()
                        } else {
                            String::new()
                        };
                        let _ = qt.queue(move |_| calling::set_prejoin_event_json(QString::from(ev.as_str())));
                        if let Some(p) = slot.preheat.as_mut() {
                            p.cancel = None;
                            // What came while it was being placed (the
                            // recorder it brought in, measured live).
                            let mut call = call;
                            let early = std::mem::take(&mut p.early);
                            if !early.is_empty() {
                                tracing::info!(events = early.len(), "pre-join: events from while it was placed, noted");
                            }
                            for v in &early {
                                call.note_compliance(v);
                            }
                            p.call = Some(call);
                        }
                        expires = Some(tokio::time::Instant::now() + PREHEAT_TIMEOUT);
                    }
                    Ok(call) => {
                        // Cancelled while it was being placed.
                        drop(slot);
                        if let Err(e) = call.leave().await {
                            tracing::warn!("leaving the withdrawn preheated call: {}", short_error(&e));
                        }
                        return;
                    }
                    Err(e) => {
                        tracing::info!("pre-join: preheat failed: {}", short_error(&e));
                        if let Some(p) = slot.preheat.as_mut().filter(|p| p.tag == tag) {
                            p.cancel = None;
                        }
                    }
                }
                drop(slot);
                if !decided && let Some(available) = latest.as_ref().and_then(|d| prejoin_pstn(d, false)) {
                    decided = true;
                    publish(available, "details").await;
                }
                if decided && expires.is_none() {
                    return;
                }
            }
            ev = events.recv() => {
                let ev = match ev {
                    Ok(ev) => ev,
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => return,
                };
                if ev.kind != teams_cli::event_hub::EventKind::Call {
                    continue;
                }
                let Ok(v) = serde_json::from_str::<serde_json::Value>(&ev.json) else { continue };
                if v["callTag"].as_str() != Some(tag.as_str()) {
                    continue;
                }
                if teams_cli::calling::incoming::is_call_end_event(&ev.json) && placed {
                    // The meeting ended it (or we left): nothing to keep.
                    tracing::info!("pre-join: the preheated call ended");
                    let mut slot = call_slot().lock().await;
                    if ours(&slot) {
                        slot.preheat = None;
                        slot.left_tags.push(tag.clone());
                    }
                    expires = None;
                    if decided {
                        return;
                    }
                    continue;
                }
                // Checks the meeting sets (or explains) in a later update:
                // merged into what the pre-join shows, as Teams merges them.
                // (Kept until the info goes out when it comes first.)
                let update = teams_cli::calling::join_checks::join_checks(&v, &me_mri);
                if checks.merge(&update) && info_out {
                    tracing::info!(captcha = checks.captcha, consent = checks.consent, "pre-join: the meeting's checks changed");
                    let now = checks.to_json();
                    let _ = qt.queue(move |_| {
                        let info = calling::prejoin_info_json().to_string();
                        let Ok(mut i) = serde_json::from_str::<serde_json::Value>(&info) else { return };
                        i["checks"] = now;
                        calling::set_prejoin_info_json(QString::from(i.to_string().as_str()));
                    });
                }
                if has_meeting_details(&v) {
                    latest = Some(v);
                    if !decided && let Some(available) = latest.as_ref().and_then(|d| prejoin_pstn(d, false)) {
                        decided = true;
                        publish(available, "details").await;
                    }
                }
            }
            _ = tokio::time::sleep_until(fallback_at), if !decided => {
                decided = true;
                publish(prejoin_fallback(latest.as_ref()), "fallback").await;
                if placed && expires.is_none() {
                    return;
                }
            }
            _ = tokio::time::sleep_until(expires.unwrap_or(opened)), if expires.is_some() => {
                // Teams leaves its preheated call after a minute.
                let p = {
                    let mut slot = call_slot().lock().await;
                    if ours(&slot) { slot.preheat.take() } else { None }
                };
                if let Some(p) = p {
                    tracing::info!("pre-join: the preheated call timed out");
                    dispose_preheat(p);
                }
                expires = None;
                if decided {
                    return;
                }
            }
            // Joined or cancelled. While the call is still being placed,
            // its request is out: let it finish (the cancel withdraws it,
            // a late answer is left above) rather than drop it, which
            // would leave a preheated endpoint in the meeting.
            _ = stop.notified(), if placed => return,
        }
    }
}

/// A participant now in a breakout room: leave the main meeting as Teams
/// does (`POST links.leave`) and at once join its conversation again
/// without a call, so its updates keep coming and going back posts the
/// call straight to it (captured 2026-11-17).
async fn leave_and_keep_main(main: OutgoingCall, main_url: String) {
    let conversation = main.conversation_url();
    match main.leave_or_hang_up().await {
        Ok(()) => tracing::info!("left the main meeting for its breakout room"),
        Err(e) => tracing::warn!("leaving the main meeting: {}", short_error(&e)),
    }
    let (Some(conversation), Some(link)) = (conversation, outgoing::MeetingLink::parse(&main_url))
    else {
        tracing::warn!("the main meeting's conversation is unknown; not kept");
        return;
    };
    match outgoing::keep_conversation(&main_url, &link, &conversation).await {
        Ok(kept) => {
            let mut slot = call_slot().lock().await;
            if let Some(old) = slot.kept_main.replace(kept) {
                drop(slot);
                if let Err(e) = old.leave().await {
                    tracing::warn!("leaving an older kept conversation: {}", short_error(&e));
                }
            }
        }
        Err(e) => tracing::warn!(
            "keeping the main meeting's conversation: {}",
            short_error(&e)
        ),
    }
}

/// The main meeting's kept conversation, when nothing went back to it
/// (the room ended or was left and we stayed out): leave it after a
/// while, as nothing will use it.
fn leave_kept_main_later() {
    runtime().spawn(async {
        let tag = match call_slot().lock().await.kept_main.as_ref() {
            Some(k) => k.call_tag().to_string(),
            None => return,
        };
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        let mut slot = call_slot().lock().await;
        if slot.kept_main.as_ref().is_some_and(|k| k.call_tag() == tag)
            && let Some(k) = slot.kept_main.take()
        {
            drop(slot);
            match k.leave().await {
                Ok(()) => tracing::info!("left the unused kept main conversation"),
                Err(e) => tracing::warn!("leaving the kept main conversation: {}", short_error(&e)),
            }
        }
    });
}

async fn leave_moved_from(call: OutgoingCall) {
    match call.hang_up().await {
        Ok(()) => tracing::info!("left the meeting we moved out of"),
        Err(e) => tracing::warn!("leaving the meeting we moved out of: {}", short_error(&e)),
    }
}

/// Whether the call can have captions: OST runs them through the meeting's
/// recorder for a meeting it joined (a room invited into a meeting has
/// none), so a room remote offers Captions only then.
pub(crate) async fn call_has_captions() -> bool {
    let slot = call_slot().lock().await;
    slot.outgoing.is_some()
        || slot
            .active
            .as_ref()
            .is_some_and(|a| a.in_meeting_conversation())
}

// Live captions in the meeting we're in: one we joined (outgoing), or one
// we were invited into and answered (a Teams Room's, as a cast or Room
// audio brings it in: Teams Rooms runs captions there as any participant
// does, through the meeting's recorder and our endpoint metadata).

/// The meeting's recorder is in the call.
async fn captions_has_recorder() -> bool {
    let slot = call_slot().lock().await;
    match (&slot.outgoing, &slot.active) {
        (Some(c), _) => c.has_recorder(),
        (None, Some(a)) => a.has_recorder(),
        _ => false,
    }
}

/// The meeting a recorder command describes (title, calendar id).
async fn captions_meeting_info() -> (String, String) {
    let slot = call_slot().lock().await;
    match (&slot.outgoing, &slot.active) {
        (Some(c), _) => c
            .meeting_info()
            .map(|i| (i.title, i.ical_uid))
            .unwrap_or_default(),
        (None, Some(a)) => {
            let m = a.recorder_meeting();
            (m.title, m.ical_uid)
        }
        _ => Default::default(),
    }
}

/// Send the meeting's recorder a command.
async fn captions_command(
    command: teams_cli::calling::recorder::Command,
    meeting: &teams_cli::calling::recorder::Meeting,
) -> anyhow::Result<()> {
    let auth = if call_slot().lock().await.outgoing.is_none() {
        Some(CallAuth::load().await?)
    } else {
        None
    };
    let request = {
        let slot = call_slot().lock().await;
        match (&slot.outgoing, &slot.active, &auth) {
            (Some(c), _, _) => c.recorder_command_request(command, meeting),
            (None, Some(a), Some(auth)) => a.recorder_command_request(auth, command, meeting),
            _ => anyhow::bail!("Not in a meeting"),
        }
    };
    request.await
}

/// Invite the meeting's recorder.
async fn captions_add_recorder(
    meeting: &teams_cli::calling::recorder::Meeting,
) -> anyhow::Result<()> {
    let auth = if call_slot().lock().await.outgoing.is_none() {
        Some(CallAuth::load().await?)
    } else {
        None
    };
    let request = {
        let slot = call_slot().lock().await;
        match (&slot.outgoing, &slot.active, &auth) {
            (Some(c), _, _) => c.add_recorder_request(meeting),
            (None, Some(a), Some(auth)) => a.add_recorder_request(auth, meeting),
            _ => anyhow::bail!("Not in a meeting"),
        }
    };
    request.await
}

/// Stop ringing someone we invited, on whichever call they were invited
/// into: the call we placed or joined, else the one we answered.
async fn cancel_invite(id: &str, name: &str) -> Option<anyhow::Result<()>> {
    let auth = answered_call_auth().await;
    let request = {
        let slot = call_slot().lock().await;
        match (&slot.outgoing, &slot.active) {
            (Some(c), _) => c.remove_request(id, name),
            (None, Some(a)) => match loaded_auth(&auth) {
                Ok(auth) => a.remove_request(auth, id, name),
                Err(e) => return Some(Err(e)),
            },
            _ => return None,
        }
    };
    Some(request.await)
}

/// Say in our endpoint metadata whether we want live captions.
async fn captions_pref(on: bool) -> anyhow::Result<()> {
    let auth = if call_slot().lock().await.outgoing.is_none() {
        Some(CallAuth::load().await?)
    } else {
        None
    };
    let request = {
        let slot = call_slot().lock().await;
        match (&slot.outgoing, &slot.active, &auth) {
            (Some(c), _, _) => c.publish_captions_pref_request(on),
            (None, Some(a), Some(auth)) => a.publish_captions_pref_request(auth, on),
            _ => anyhow::bail!("Not in a meeting"),
        }
    };
    request.await
}

/// An answered call's requests carry a [`CallAuth`] (the Skype token,
/// refreshed when it expired): loaded before the call slot is locked, so a
/// token refresh doesn't hold the slot (review L4). None while the slot's
/// call is one we placed or joined; [`loaded_auth`] reads it when the
/// request is prepared.
async fn answered_call_auth() -> Option<anyhow::Result<CallAuth>> {
    let answered = call_slot().lock().await.active.is_some();
    if answered {
        Some(CallAuth::load().await)
    } else {
        None
    }
}

/// A call taken out of the slot that's over for us ([`CallSlot::drop_shown`]).
#[must_use]
struct Dropped {
    active: Option<ActiveCall>,
    outgoing: Option<OutgoingCall>,
}

/// Leave the calls `dropped` holds (their hangup), off the call lock: a
/// parked or transferred-away call that we don't leave stays live on the
/// service (Teams leaves it once its park or transfer resolves).
fn leave_dropped(dropped: Dropped) {
    let Dropped { active, outgoing } = dropped;
    if active.is_none() && outgoing.is_none() {
        return;
    }
    runtime().spawn(async move {
        if let Some(call) = outgoing
            && let Err(e) = call.hang_up().await
        {
            tracing::warn!("leaving the call handed over: {}", short_error(&e));
        }
        if let Some(call) = active
            && let Ok(auth) = CallAuth::load().await
            && let Err(e) = auth.hang_up(call).await
        {
            tracing::warn!("leaving the call handed over: {}", short_error(&e));
        }
        tracing::info!("left the call handed over");
    });
}

fn call_slot() -> &'static CallSlotLock {
    static SLOT: OnceLock<CallSlotLock> = OnceLock::new();
    SLOT.get_or_init(Default::default)
}

/// Held while the ringing call's invitation is fetched early (a forked
/// call's video probe), without the call slot: Accept waits for it, as its
/// answer reuses the invitation.
fn ringing_probe() -> &'static tokio::sync::Mutex<()> {
    static PROBE: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    PROBE.get_or_init(Default::default)
}

/// The call slot's lock. The Qt thread never takes it (review C-1/B2: a
/// `block_on` here froze the window for as long as a request was in
/// flight): what the window needs of the calls is mirrored on the
/// Backend ([`CallIds`]) each time a holder lets go. Nor does any holder
/// wait on the network while it holds it (TASK-0490): a call's requests
/// are prepared under the lock and sent after letting go
/// ([`teams_cli::calling::call_request`], [`queued_op`]); the
/// `call_slot_scopes` test reads every lock scope for awaits.
#[derive(Default)]
struct CallSlotLock(tokio::sync::Mutex<CallSlot>);

/// A wait for the call slot, or a hold of it, this long is logged (with
/// where): what a slow holder costs everyone else about the calls.
const SLOT_SLOW: std::time::Duration = std::time::Duration::from_millis(200);

impl CallSlotLock {
    /// Lock the slot. Taken on the Qt thread, it says so (a harness run's
    /// log shows every such path; [`GUI_THREAD_SLOT_LOCKS`] counts them).
    #[track_caller]
    fn lock(&self) -> impl std::future::Future<Output = CallSlotGuard<'_>> {
        let at = std::panic::Location::caller();
        note_gui_thread_slot_lock(at);
        async move {
            let asked = std::time::Instant::now();
            let guard = self.0.lock().await;
            let waited = asked.elapsed();
            if waited >= SLOT_SLOW {
                tracing::info!(at = %at, waited_ms = waited.as_millis() as u64, "call slot: waited for another holder");
            }
            CallSlotGuard(guard, at, std::time::Instant::now())
        }
    }
}

/// The locked call slot: letting go publishes the calls' ids to the window.
struct CallSlotGuard<'a>(
    tokio::sync::MutexGuard<'a, CallSlot>,
    &'static std::panic::Location<'static>,
    std::time::Instant,
);

impl std::ops::Deref for CallSlotGuard<'_> {
    type Target = CallSlot;
    fn deref(&self) -> &CallSlot {
        &self.0
    }
}

impl std::ops::DerefMut for CallSlotGuard<'_> {
    fn deref_mut(&mut self) -> &mut CallSlot {
        &mut self.0
    }
}

impl Drop for CallSlotGuard<'_> {
    fn drop(&mut self) {
        publish_call_ids(CallIds::of(&self.0));
        // A call that landed (joined, admitted, back from a breakout room)
        // with callbacks at an older address than the live session's: the
        // conversation is told (TASK-0914).
        if self
            .0
            .outgoing
            .as_ref()
            .is_some_and(|c| c.callbacks_behind_live_session())
            || self
                .0
                .held_main
                .as_ref()
                .is_some_and(|(c, _, _)| c.callbacks_behind_live_session())
        {
            links_update::nudge().notify_one();
        }
        let held = self.2.elapsed();
        if held >= SLOT_SLOW {
            tracing::info!(at = %self.1, held_ms = held.as_millis() as u64, "call slot: held long");
        }
    }
}

/// A call operation that changes the call ([`teams_cli::calling::call_request::Op`]),
/// run in the call's own queue (TASK-0490): its turn taken first (its
/// operations keep their order: a resume after its hold, a re-answer after
/// our re-offer), the slot locked only to prepare it and to apply each
/// reply, never while it's sent. `find` picks the call out of the slot;
/// `locate` finds it again by its queue for each reply, wherever it went
/// meanwhile (held for a waiting call and back, a breakout room's main
/// meeting). What you asked of a call is prepared only while it is still
/// where `find` found it: a resume that waited its turn doesn't touch a
/// meeting held for a waiting call meanwhile. (What the call itself needs,
/// wherever it went, is [`queued_op_on`].) None when there is no such call
/// (or it ended or moved before the operation was prepared, or `prepare`
/// declined); a call that ends while its request is out drops the reply.
async fn queued_op<C: 'static, T: 'static>(
    find: fn(&mut CallSlot) -> Option<&mut C>,
    queue_of: fn(&C) -> &OpQueue,
    locate: for<'a, 'b> fn(&'a mut CallSlot, &'b OpQueue) -> Option<&'a mut C>,
    prepare: impl FnOnce(&mut C) -> Option<Op<C, T>>,
) -> Option<anyhow::Result<T>> {
    HELD_ANSWER.flush().await;
    let queue = find(&mut *call_slot().lock().await).map(|c| queue_of(c).clone())?;
    let _turn = queue.turn().await;
    let op = {
        let mut slot = call_slot().lock().await;
        let call = find(&mut slot).filter(|c| queue_of(c).same(&queue))?;
        prepare(call)?
    };
    apply_steps(&queue, locate, op).await
}

/// [`queued_op`] on the call whose operations go through `queue`, prepared
/// wherever it is by its turn (shown, held for a waiting call, or shown
/// again): what the call itself needs (a re-answer, a content join its
/// roster asked for, a stop the window shows already).
async fn queued_op_on<C: 'static, T: 'static>(
    queue: &OpQueue,
    locate: for<'a, 'b> fn(&'a mut CallSlot, &'b OpQueue) -> Option<&'a mut C>,
    prepare: impl FnOnce(&mut C) -> Op<C, T>,
) -> Option<anyhow::Result<T>> {
    HELD_ANSWER.flush().await;
    let _turn = queue.turn().await;
    let op = prepare(locate(&mut *call_slot().lock().await, queue)?);
    apply_steps(queue, locate, op).await
}

/// Send `op` and apply each step's reply to its call, found by `queue`.
async fn apply_steps<C: 'static, T: 'static>(
    queue: &OpQueue,
    locate: for<'a, 'b> fn(&'a mut CallSlot, &'b OpQueue) -> Option<&'a mut C>,
    mut op: Op<C, T>,
) -> Option<anyhow::Result<T>> {
    loop {
        let apply = op.send().await;
        let mut slot = call_slot().lock().await;
        let Some(call) = locate(&mut slot, queue) else {
            tracing::info!("call operation: the call ended before its reply was applied");
            return None;
        };
        let applied = apply(call);
        call_waiting::keep_held(&mut slot);
        match applied {
            Applied::Done(r) => return Some(r),
            Applied::Then(next) => op = next,
        }
    }
}

/// The placed call whose operations go through `queue`, wherever it is
/// now: shown, held for a waiting call, the main meeting held for a
/// breakout room, the consult, a meeting being left or one we're going
/// back to from a room.
fn outgoing_by_queue<'a>(slot: &'a mut CallSlot, queue: &OpQueue) -> Option<&'a mut OutgoingCall> {
    let is = |c: &OutgoingCall| c.queue().same(queue);
    if slot.outgoing.as_ref().is_some_and(is) {
        return slot.outgoing.as_mut();
    }
    if call_waiting::held_calls(slot).any(|h| h.outgoing().is_some_and(is)) {
        return call_waiting::held_calls_mut(slot)
            .find(|h| h.outgoing().is_some_and(|c| c.queue().same(queue)))
            .and_then(|h| h.outgoing_mut());
    }
    if slot.held_main.as_ref().is_some_and(|(c, _, _)| is(c)) {
        return slot.held_main.as_mut().map(|(c, _, _)| c);
    }
    if slot.lobby_return.as_ref().is_some_and(|(c, _, _)| is(c)) {
        return slot.lobby_return.as_mut().map(|(c, _, _)| c);
    }
    if slot.consult.as_ref().is_some_and(is) {
        return slot.consult.as_mut();
    }
    slot.moved_from.as_mut().filter(|c| c.queue().same(queue))
}

/// The answered call whose operations go through `queue`: shown, or held
/// for a waiting call.
fn active_by_queue<'a>(slot: &'a mut CallSlot, queue: &OpQueue) -> Option<&'a mut ActiveCall> {
    let is = |c: &ActiveCall| c.queue().same(queue);
    if slot.active.as_ref().is_some_and(is) {
        return slot.active.as_mut();
    }
    call_waiting::held_calls_mut(slot)
        .find(|h| h.active().is_some_and(|c| c.queue().same(queue)))
        .and_then(|h| h.active_mut())
}

/// The id of a connected call (answered or placed).
fn media_call_id(call: &MediaCall<'_>) -> Option<String> {
    match call {
        MediaCall::Answered(c) => c.call_id(),
        MediaCall::Placed(c) => Some(c.call_id().to_string()),
    }
}

/// The call backend's Qt thread, kept from its call events, for what
/// happens later on a timer (a re-offer left unanswered).
static CALL_QT: std::sync::Mutex<Option<cxx_qt::CxxQtThread<calling::qobject::CallBackend>>> =
    std::sync::Mutex::new(None);

fn call_qt() -> Option<cxx_qt::CxxQtThread<calling::qobject::CallBackend>> {
    CALL_QT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The re-offer `call` just made waits for its answer
/// ([`teams_cli::calling::webrtc_audio::REOFFER_ANSWER_TIMEOUT`], as Teams
/// waits for its own): unanswered by then, it's dropped as refused and the
/// window says so ([`calling::reoffer_timed_out`]), so the camera and Share
/// work again (TASK-0906).
fn watch_reoffer(call: &MediaCall<'_>) {
    let (Some((token, _)), id) = (call.pending_reoffer(), media_call_id(call)) else {
        return;
    };
    runtime().spawn(async move {
        tokio::time::sleep(teams_cli::calling::webrtc_audio::REOFFER_ANSWER_TIMEOUT).await;
        if let Some(qt) = call_qt() {
            calling::reoffer_timed_out(&qt, id, token).await;
        }
    });
}

/// The call the window shows (as [`MediaCall::of`] picks it: answered,
/// else placed), from its mirror of the slot: what a click is for. Its
/// action is dropped if, by the time it's prepared, the call shown is
/// another ([`is_expected`]); a token refresh or the share picker can be
/// awaited before then.
fn shown_call_id(rust: &calling::CallRust) -> Option<String> {
    rust.call_ids
        .answered
        .clone()
        .or_else(|| rust.call_ids.placed.as_ref().map(|p| p.0.clone()))
}

/// Whether `call` is the one a click was for (None: any).
fn is_expected(call: &MediaCall<'_>, expected: Option<&str>) -> bool {
    expected.is_none_or(|e| media_call_id(call).as_deref() == Some(e))
}

/// The connected call shown, if its operations go through `queue`: what
/// you asked of a call (hold, resume, camera, share, invite) is prepared
/// only while it's still the call shown.
fn shown_media<'a>(slot: &'a mut CallSlot, queue: &OpQueue) -> Option<MediaCall<'a>> {
    MediaCall::of(slot).filter(|c| c.queue().same(queue))
}

/// The connected call (answered or placed) whose operations go through
/// `queue`, wherever it is now.
fn media_by_queue<'a>(slot: &'a mut CallSlot, queue: &OpQueue) -> Option<MediaCall<'a>> {
    let answered = slot.active.as_ref().is_some_and(|c| c.queue().same(queue))
        || call_waiting::held_calls(slot)
            .any(|h| h.active().is_some_and(|c| c.queue().same(queue)));
    if answered {
        active_by_queue(slot, queue).map(MediaCall::Answered)
    } else {
        outgoing_by_queue(slot, queue).map(MediaCall::Placed)
    }
}

/// A request of the placed (or joined) call: prepared under the slot
/// lock, sent once it's let go (TASK-0490). None when there's no such call.
async fn outgoing_request<T>(
    prepare: impl FnOnce(&mut OutgoingCall) -> Request<T>,
) -> Option<anyhow::Result<T>> {
    let request = call_slot().lock().await.outgoing.as_mut().map(prepare);
    match request {
        Some(request) => Some(request.await),
        None => None,
    }
}

/// [`queued_op`] on the placed (or joined) call.
async fn outgoing_op<T: 'static>(
    prepare: impl FnOnce(&mut OutgoingCall) -> Op<OutgoingCall, T>,
) -> Option<anyhow::Result<T>> {
    queued_op(
        |s| s.outgoing.as_mut(),
        OutgoingCall::queue,
        outgoing_by_queue,
        |call| Some(prepare(call)),
    )
    .await
}

/// A queued operation on the meeting `call_id` only (the next step of
/// something begun in it, or what the window shows done already), prepared
/// in its queue wherever it is by its turn: shown, or held for a waiting
/// call taken meanwhile. Never another meeting shown in its place; None
/// once it's gone.
async fn outgoing_op_in<T: 'static>(
    call_id: &str,
    prepare: impl FnOnce(&mut OutgoingCall) -> Op<OutgoingCall, T>,
) -> Option<anyhow::Result<T>> {
    let queue = meeting_queue(&*call_slot().lock().await, call_id)?;
    queued_op_on(&queue, outgoing_by_queue, prepare).await
}

/// The queue of the meeting `call_id`, shown or held for a waiting call.
fn meeting_queue(slot: &CallSlot, call_id: &str) -> Option<OpQueue> {
    slot.outgoing
        .iter()
        .chain(slot.waiting_held.as_ref().and_then(|h| h.outgoing()))
        .chain(slot.held_more.iter().filter_map(|h| h.outgoing()))
        .find(|c| c.call_id() == call_id)
        .map(|c| c.queue().clone())
}

/// The ids of this app's calls that the Qt thread reads (the other-device
/// banner, a shared board's or PowerPoint Live's frame, answering a group
/// chat's call), mirrored from the call slot.
#[derive(Clone, Debug, Default, PartialEq)]
struct CallIds {
    /// The call we placed or joined: (call id, thread, participant id,
    /// endpoint id).
    placed: Option<(String, String, String, String)>,
    /// The call we answered.
    answered: Option<String>,
    /// The main meeting held while we're in one of its breakout rooms.
    held_main: Option<String>,
    /// The calls held for waiting ones (call waiting), and one merged
    /// from them a moment ago.
    held_waiting: Vec<String>,
    /// The ringing call's group chat, when a group chat's call rings.
    ringing_group: Option<String>,
    /// Which call rings ([`call_waiting::waiting_key`]): the one an
    /// Accept is for.
    ringing: Option<(Option<String>, Option<String>)>,
}

impl CallIds {
    fn of(slot: &CallSlot) -> Self {
        Self {
            placed: slot.outgoing.as_ref().map(placed_ids),
            answered: slot.active.as_ref().and_then(|c| c.call_id()),
            held_main: slot
                .held_main
                .as_ref()
                .map(|(c, _, _)| c.call_id().to_string()),
            held_waiting: call_waiting::held_ids(slot)
                .into_iter()
                .chain(slot.merged_away.as_ref().and_then(|m| m.call_id()))
                .collect(),
            ringing_group: slot
                .ringing
                .as_ref()
                .and_then(|c| c.group_thread().map(str::to_string)),
            ringing: slot.ringing.as_ref().map(call_waiting::waiting_key),
        }
    }

    /// The placed call's id and thread ("" without one).
    fn placed_id_thread(&self) -> (String, String) {
        self.placed
            .as_ref()
            .map(|(id, thread, _, _)| (id.clone(), thread.clone()))
            .unwrap_or_default()
    }
}

/// The ids last published, to queue only changes.
fn last_call_ids() -> &'static std::sync::Mutex<CallIds> {
    static LAST: OnceLock<std::sync::Mutex<CallIds>> = OnceLock::new();
    LAST.get_or_init(Default::default)
}

/// Mirror the calls' ids on the call's object (Qt thread), when they changed.
/// Queued in order with what the slot's holder queued before letting go.
fn publish_call_ids(ids: CallIds) {
    {
        let mut last = last_call_ids().lock().unwrap_or_else(|e| e.into_inner());
        if *last == ids {
            return;
        }
        *last = ids.clone();
    }
    CALL.queue(move |mut call| call.as_mut().rust_mut().call_ids = ids);
}

/// Publish a call that is joining (not in the slot yet) as the placed
/// call; the next release of the slot publishes what it really holds.
fn publish_placed_ahead(call: &OutgoingCall) {
    let mut ids = last_call_ids()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    ids.placed = Some(placed_ids(call));
    publish_call_ids(ids);
}

/// A placed call's (id, thread, participant id, endpoint id).
fn placed_ids(c: &OutgoingCall) -> (String, String, String, String) {
    (
        c.call_id().to_string(),
        c.thread().to_string(),
        c.participant_id().to_string(),
        c.endpoint_id().unwrap_or_default().to_string(),
    )
}

/// The Qt thread (set by `start`), to catch it taking the call slot.
static GUI_THREAD: OnceLock<std::thread::ThreadId> = OnceLock::new();

/// How often the Qt thread took the call slot (should stay 0).
static GUI_THREAD_SLOT_LOCKS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

fn note_gui_thread_slot_lock(at: &std::panic::Location<'_>) {
    if GUI_THREAD.get() == Some(&std::thread::current().id()) {
        GUI_THREAD_SLOT_LOCKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        tracing::warn!(at = %at, "the Qt thread took the call slot (it waits on any request in flight)");
    }
}

/// Test harness (`OST_GUI_STALL_WATCH=1`): how long the Qt thread takes to
/// run a queued closure, sampled every 10 ms. Each wait over 50 ms is
/// logged ("gui stall"), and every 10 s a summary (samples, the longest
/// wait, waits over 16 ms and over 50 ms), to measure the window's stalls.
fn spawn_gui_stall_watch(qt: cxx_qt::CxxQtThread<qobject::Backend>) {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};
    #[derive(Default)]
    struct Stats {
        samples: AtomicU64,
        max_ms: AtomicU64,
        over_16: AtomicU64,
        over_50: AtomicU64,
        /// A sample is queued and not run yet (one at a time, so a stall
        /// is one long sample).
        pending: std::sync::atomic::AtomicBool,
    }
    let stats = Arc::new(Stats::default());
    let _ = std::thread::Builder::new()
        .name("gui-stall-watch".into())
        .spawn(move || {
            let mut since = std::time::Instant::now();
            loop {
                std::thread::sleep(std::time::Duration::from_millis(10));
                if stats.pending.swap(true, Ordering::Relaxed) {
                    continue;
                }
                let sent = std::time::Instant::now();
                let st = stats.clone();
                if qt
                    .queue(move |_| {
                        let ms = sent.elapsed().as_millis() as u64;
                        st.pending.store(false, Ordering::Relaxed);
                        st.samples.fetch_add(1, Ordering::Relaxed);
                        st.max_ms.fetch_max(ms, Ordering::Relaxed);
                        if ms > 16 {
                            st.over_16.fetch_add(1, Ordering::Relaxed);
                        }
                        if ms > 50 {
                            st.over_50.fetch_add(1, Ordering::Relaxed);
                            tracing::warn!(ms, "gui stall");
                        }
                    })
                    .is_err()
                {
                    return;
                }
                if since.elapsed() >= std::time::Duration::from_secs(10) {
                    since = std::time::Instant::now();
                    tracing::info!(
                        samples = stats.samples.swap(0, Ordering::Relaxed),
                        max_ms = stats.max_ms.swap(0, Ordering::Relaxed),
                        over_16ms = stats.over_16.swap(0, Ordering::Relaxed),
                        over_50ms = stats.over_50.swap(0, Ordering::Relaxed),
                        slot_locks_on_gui = GUI_THREAD_SLOT_LOCKS.load(Ordering::Relaxed),
                        "gui stall watch"
                    );
                }
            }
        });
}

/// Withdraws the call being placed (still ringing the callee or joining),
/// with its placement's number. Apart from the call slot so the Qt thread
/// can set it without waiting; held only to put or take the sender, never
/// across an await.
type PlacingCancel = Option<(u64, tokio::sync::oneshot::Sender<()>)>;

fn cancel_placing() -> std::sync::MutexGuard<'static, PlacingCancel> {
    static CANCEL: OnceLock<std::sync::Mutex<PlacingCancel>> = OnceLock::new();
    CANCEL
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Tests that set the placing call's cancel run one at a time.
#[cfg(test)]
static CANCEL_PLACING_TESTS: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Keep a placement's cancel; its number clears it when it finishes.
fn set_cancel_placing(tx: tokio::sync::oneshot::Sender<()>) -> u64 {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let id = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    *cancel_placing() = Some((id, tx));
    id
}

/// A placement finished: forget its cancel, not a later placement's.
fn clear_cancel_placing(id: u64) {
    let mut cancel = cancel_placing();
    if cancel.as_ref().is_some_and(|(placing, _)| *placing == id) {
        *cancel = None;
    }
}

/// Take the cancel of the call being placed (Leave).
fn take_cancel_placing() -> Option<tokio::sync::oneshot::Sender<()>> {
    cancel_placing().take().map(|(_, tx)| tx)
}

/// A scheduled meeting's notes we claimed through Teams' collab object
/// service and are making: the meeting, who asked, the claim's secret and
/// the service's region (kept in memory only, until committed).
type NotesClaim = (
    api::meeting_notes::Meeting,
    api::meeting_notes::CollabCaller,
    String,
    String,
);
fn notes_claim() -> &'static tokio::sync::Mutex<Option<NotesClaim>> {
    static CLAIM: OnceLock<tokio::sync::Mutex<Option<NotesClaim>>> = OnceLock::new();
    CLAIM.get_or_init(Default::default)
}
/// Invitations' notes we claimed (Add an agenda on an invitation's page),
/// by the meeting's calendar id, until committed.
fn meeting_notes_claims()
-> &'static tokio::sync::Mutex<std::collections::HashMap<String, NotesClaim>> {
    static CLAIMS: OnceLock<tokio::sync::Mutex<std::collections::HashMap<String, NotesClaim>>> =
        OnceLock::new();
    CLAIMS.get_or_init(Default::default)
}

/// The meeting artifacts service's region (Teams' regional `mcps`): the
/// region of the events service the tenant was given, else "us".
fn notes_region(client: &TeamsClient) -> String {
    api::events::regional_endpoint(client)
        .rsplit('/')
        .next()
        .filter(|r| r.len() <= 8)
        .unwrap_or("us")
        .to_string()
}

/// Where our own RTT lines are kept apart from everyone else's (Teams
/// uses its own data source; ours is known only once the channel is up).
const OWN_RTT_SOURCE: u32 = u32::MAX;

/// Our RTT chunks, sent in the order typed by one task.
fn rtt_outbox() -> &'static tokio::sync::mpsc::UnboundedSender<String> {
    static OUTBOX: OnceLock<tokio::sync::mpsc::UnboundedSender<String>> = OnceLock::new();
    OUTBOX.get_or_init(|| {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        runtime().spawn(async move {
            while let Some(chunk) = rx.recv().await {
                let sent = call_slot()
                    .lock()
                    .await
                    .outgoing
                    .as_ref()
                    .is_some_and(|call| call.send_real_time_text(&chunk));
                if !sent {
                    tracing::warn!("real-time text: the call has no meeting data channel");
                }
            }
        });
        tx
    })
}

/// Teams Rooms' title for a call in `thread` from `caller`: the thread's
/// topic and kind (chat service thread properties), else its other
/// members' names ([`teams_cli::calling::room_mode::call_title`]).
/// After making a Meet now, Teams updates its chat without waiting for it
/// (instantMeetingService.updateInstantMeetingInfo): the subject, and for a
/// meeting being started its start and end time, which Teams Rooms' auto
/// exit goes by.
fn update_instant_meeting(join_url: String, title: String, started: bool) {
    runtime().spawn(async move {
        let result = match TeamsClient::new().await {
            Ok(client) => {
                api::calendar::update_instant_meeting(&client, &join_url, &title, started).await
            }
            Err(e) => Err(e),
        };
        match result {
            Ok(()) => tracing::info!(started, "Meet now chat updated"),
            Err(e) => tracing::warn!("Meet now chat update failed: {}", short_error(&e)),
        }
    });
}

async fn room_call_title(
    thread: Option<&str>,
    caller: &str,
    caller_id: &str,
) -> (String, Option<api::ThreadMeeting>) {
    use teams_cli::calling::room_mode::{
        CallConversation, ConversationKind, call_title, conversation_kind,
    };
    let mut conv = CallConversation {
        others: vec![caller.to_string()],
        ..Default::default()
    };
    let Some(thread) = thread.filter(|t| t.starts_with("19:")) else {
        return (call_title(&conv), None);
    };
    let client = match TeamsClient::new().await {
        Ok(c) => c,
        Err(_) => return (call_title(&conv), None),
    };
    let props = api::tab_add::thread_properties(&client, thread).await;
    let kind = match &props {
        Ok(p) => conversation_kind(thread, p.get("threadType").and_then(|v| v.as_str())),
        Err(e) => {
            tracing::info!("room mode: the call's chat: {}", short_error(e));
            conversation_kind(thread, None)
        }
    };
    conv.kind = Some(kind);
    // The thread's meeting (Teams Rooms' getMeetingDetails: its type and
    // scheduled end, and a meeting chat's subject).
    let meeting = props.as_ref().ok().and_then(api::thread_meeting);
    if let Ok(p) = &props {
        conv.topic = p
            .get("topic")
            .or_else(|| p.get("spaceThreadTopic"))
            .and_then(|v| v.as_str())
            .filter(|t| !t.trim().is_empty())
            .map(str::to_string)
            .or_else(|| {
                meeting
                    .as_ref()
                    .map(|m| m.subject.clone())
                    .filter(|_| kind == ConversationKind::PrivateMeeting)
            });
        conv.huddle = p.get("conversationType").and_then(|v| v.as_str()) == Some("huddleGroupCall");
        let keys: Vec<&String> = p
            .as_object()
            .map(|o| o.keys().collect())
            .unwrap_or_default();
        tracing::info!(?kind, ?keys, "room mode: the call's chat");
    }
    if conv.topic.is_none() && matches!(kind, ConversationKind::Group | ConversationKind::Other) {
        let me = client
            .self_mri()
            .map(|m| m.to_ascii_lowercase())
            .unwrap_or_default();
        match api::chat_members(&client, thread).await {
            Ok(members) => {
                let others: Vec<String> = members
                    .into_iter()
                    .filter(|m| !m.me && m.mri != me && !m.name.is_empty())
                    .map(|m| m.name)
                    .collect();
                if !others.is_empty() {
                    conv.others = others;
                }
            }
            Err(_) if !caller_id.is_empty() => conv.others = vec![caller.to_string()],
            Err(_) => {}
        }
    }
    (call_title(&conv), meeting)
}

/// Whether the call that takes over (a transfer's new call, a
/// replacement) starts muted: as the call it takes over from was, the
/// answered one or else the placed one; unmuted when there was none.
fn carried_mute(active: Option<bool>, outgoing: Option<bool>) -> bool {
    active.or(outgoing).unwrap_or(false)
}

/// What [`qobject::Backend::place_and_show`] places.
enum Placement {
    /// A 1:1 call in this chat.
    Person {
        chat_id: String,
        callee: String,
        video: bool,
    },
    /// Retrieving a parked call with its pickup code.
    Unpark(i64),
    /// A phone number from the Calls app's dial pad (its `4:` id).
    Phone(String),
    /// Your own voicemail, to record your greeting.
    Voicemail,
    /// Your intelligent call delegation, as a test call.
    Attendant,
}

/// Hold (or resume) the call: the answered call, else the placed one (Hold,
/// or the first call while a consult or a waiting call goes on), in its
/// queue without holding the slot; only the call `expected` (the one a
/// click or a switch was for, None: any), if it's still the call shown.
async fn set_first_held_in(expected: Option<&str>, held: bool) -> anyhow::Result<()> {
    let auth = answered_call_auth().await;
    media_op(|slot, queue| {
        let call = shown_media(slot, queue).filter(|c| is_expected(c, expected))?;
        Some(match call {
            MediaCall::Answered(call) => MediaOp::Answered(match loaded_auth(&auth) {
                Ok(auth) => call.hold_op(auth, held),
                Err(e) => Op::fail(e),
            }),
            MediaCall::Placed(call) => MediaOp::Placed(call.hold_op(held)),
        })
    })
    .await
    .unwrap_or_else(|| Err(anyhow::anyhow!("No call")))
}

/// Show the consult as it stands in the call window.
fn publish_consult(qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>, slot: &CallSlot) {
    let view = slot.consult_state.view();
    let text = if view.is_null() {
        String::new()
    } else {
        view.to_string()
    };
    let _ = qt.queue(move |_| calling::set_call_consult_json(QString::from(text.as_str())));
}

/// The consult call is over (they hung up or didn't answer, or you ended
/// it): back to the held call, as Teams' Resume.
/// Returns the first call to be resumed (its id), if it is: the caller
/// does that with [`resume_first`] once it has let the slot go.
#[must_use]
fn consult_ended(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    slot: &mut CallSlot,
) -> Option<String> {
    use teams_cli::calling::consult::{Action, Event};
    let (next, action) = slot.consult_state.step(Event::ConsultEnded);
    slot.consult_state = next;
    let resume = action == Action::ResumeFirst;
    if resume {
        slot.consult_tag = None;
        slot.consult = None;
        // The reconnect watch read the consult call's media path: it reads
        // the first call's own session's again.
        watch_shown_media(slot);
    }
    publish_consult(qt, slot);
    if !resume {
        return None;
    }
    MediaCall::of(slot).and_then(|c| media_call_id(&c))
}

/// The call shown's own media session's call health counts (an
/// operation having its session out: none).
fn shown_media_health(
    slot: &CallSlot,
) -> Option<std::sync::Arc<teams_cli::calling::call_health::Media>> {
    slot.active
        .as_ref()
        .and_then(|c| c.media_health())
        .or_else(|| slot.outgoing.as_ref().and_then(|c| c.media_health()))
}

/// The reconnect watch and call health read the call shown's own media
/// session again (another session's counts, a consult's or a held call's,
/// aren't its); with none (an operation has it out), nothing they could
/// judge.
fn watch_shown_media(slot: &CallSlot) {
    teams_cli::calling::call_health::select(shown_media_health(slot).unwrap_or_default());
}

/// Take the first call (`first`, the one held for the consult) off hold
/// after its consult ended: only that call, only while it's still the one
/// shown and no other consult holds it again (a token refresh may be
/// awaited first).
async fn resume_first(qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>, first: &str) {
    match resume_if_idle(first).await {
        None => {
            tracing::info!("resume after consult: the call changed or another consult began");
            return;
        }
        Some(Err(e)) => tracing::warn!("resume after consult: {}", short_error(&e)),
        Some(Ok(())) => {}
    }
    let first = first.to_string();
    let _ = qt.queue(move |this| {
        if shown_call_id(this.rust()).as_deref() == Some(first.as_str()) {
            calling::set_call_held(false);
            calling::set_call_transfer("");
        }
    });
}

/// Resume the call `first`, prepared in its queue only while it's still
/// the one shown and no consult holds it (a consult begun since holds it
/// for itself): None when it isn't.
async fn resume_if_idle(first: &str) -> Option<anyhow::Result<()>> {
    use teams_cli::calling::consult::Consult;
    let auth = answered_call_auth().await;
    media_op(|slot, queue| {
        if !matches!(slot.consult_state, Consult::Idle) {
            return None;
        }
        Some(
            match shown_media(slot, queue).filter(|c| is_expected(c, Some(first)))? {
                MediaCall::Answered(call) => MediaOp::Answered(match loaded_auth(&auth) {
                    Ok(auth) => call.hold_op(auth, false),
                    Err(e) => Op::fail(e),
                }),
                MediaCall::Placed(call) => MediaOp::Placed(call.hold_op(false)),
            },
        )
    })
    .await
}

/// Whether Teams would offer you Park Call in this call (your park policy
/// and Enterprise Voice), read as the call connects.
/// The knowledge agent's setup for this account, read once per session
/// (your OneDrive's library doesn't change while it runs).
async fn odsp_ka_setup(client: &TeamsClient) -> serde_json::Value {
    if !teams_cli::policy::current().copilot_allowed() {
        return json!({ "available": false });
    }
    static CACHE: std::sync::Mutex<Option<(String, serde_json::Value)>> =
        std::sync::Mutex::new(None);
    let who = client.object_id().unwrap_or_default();
    if let Ok(c) = CACHE.lock()
        && let Some((w, v)) = c.as_ref()
        && *w == who
    {
        return v.clone();
    }
    match api::knowledge_agent::setup(client).await {
        Ok(v) => {
            if v["available"].as_bool() == Some(true)
                && let Ok(mut c) = CACHE.lock()
            {
                *c = Some((who, v.clone()));
            }
            v
        }
        Err(e) => {
            tracing::warn!("knowledge agent setup: {}", short_error(&e));
            json!({ "available": false })
        }
    }
}

/// This run's media gate key (src/media_gate.js): random, made once, and
/// only ever baked into OST's own injected scripts.
fn media_gate_key() -> &'static str {
    static KEY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    KEY.get_or_init(|| {
        format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        )
    })
}

/// The media gate with `key` baked in.
/// The script every embedded page gets in a harness run only: no page
/// can change a calendar there (src/harness_web_guard.js, TASK-0841); ""
/// in a normal run.
fn harness_guard_source(harness_run: bool, extra: &[String], key: &str) -> String {
    if !harness_run {
        return String::new();
    }
    include_str!("harness_web_guard.js")
        .replacen(
            "\"__OST_HARNESS_ACCOUNTS__\"",
            &serde_json::to_string(extra).unwrap_or_else(|_| "[]".to_string()),
            1,
        )
        // (The key its host's answers are signed with: TASK-0844.)
        .replacen(
            "\"__OST_HARNESS_KEY__\"",
            &serde_json::to_string(key).unwrap_or_default(),
            1,
        )
}

fn media_gate_source(key: &str) -> String {
    include_str!("media_gate.js").replacen(
        "\"__OST_MEDIA_KEY__\"",
        &serde_json::to_string(key).unwrap_or_default(),
        1,
    )
}

/// A view's script that opens the media gate for video in its frames
/// whose origin `rules` allows (media_gate.js `onAppPage`).
fn media_allow_source(key: &str, rules: &serde_json::Value) -> String {
    format!(
        "typeof window.__ostMediaAllow === \"function\" && window.__ostMediaAllow({}, {});",
        serde_json::to_string(key).unwrap_or_default(),
        serde_json::to_string(rules).unwrap_or_else(|_| "null".into())
    )
}

/// Where an app's pages may open the media gate: the origins
/// [`teams_cli::api::app_host::device_origin_allowed`] lets have the
/// camera, as media_gate.js checks them: the app's valid domains and, for
/// Microsoft's own apps, Microsoft's service domains (with their
/// subdomains), exact hosts and the `.microsoft` top-level domain.
fn media_origin_rules(f: &teams_cli::api::app_host::AppFacts) -> serde_json::Value {
    let mut rules = json!({ "domains": f.valid_domains });
    if f.microsoft_owned {
        let (domains, hosts) = teams_cli::auth::token_hosts::microsoft_service_hosts();
        rules["microsoft"] = json!({ "domains": domains, "hosts": hosts, "tld": "microsoft" });
    }
    rules
}

/// An app's facts as [`qobject::Backend::app_facts_lookup`] has them.
pub(crate) enum FactsLookup {
    Known(teams_cli::api::app_host::AppFacts),
    Pending,
    Failed,
}

#[cfg(test)]
#[path = "backend_early_roster_tests.rs"]
mod early_roster_tests;

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod superseded_call_tests {
    use super::*;

    /// A transfer to us or a consult merge replaces an answered call: its
    /// late events (tagged, TASK-0661, or untagged from a non-forked
    /// answer) aren't the new call's, whose own tagged events still are.
    #[test]
    fn a_superseded_answered_calls_late_events_are_its_own() {
        let mut slot = CallSlot::default();
        assert!(!slot.is_left_call_event(Some("aaaaaaaaaaaa")));
        slot.supersede_answered(Some("aaaaaaaaaaaa"));
        assert!(slot.superseded_untagged);
        assert!(
            slot.is_left_call_event(Some("aaaaaaaaaaaa")),
            "the old call's"
        );
        assert!(
            !slot.is_left_call_event(Some("bbbbbbbbbbbb")),
            "the new call's"
        );
        assert!(
            !slot.is_left_call_event(None),
            "untagged: superseded_untagged"
        );
        // A non-forked answer has no tag: only the untagged flag.
        let mut slot = CallSlot::default();
        slot.supersede_answered(None);
        assert!(slot.superseded_untagged && slot.left_tags.is_empty());
    }

    /// A transfer's hand-over with nothing shown (the call we were in ended
    /// meanwhile): unmuted, nothing superseded or left behind.
    #[test]
    fn a_transfer_with_no_call_left_hands_over_nothing() {
        let mut slot = CallSlot::default();
        assert!(!slot.transfer_hand_over());
        assert!(!slot.superseded_untagged && slot.left_tags.is_empty());
        assert!(slot.active.is_none() && slot.outgoing.is_none());
    }

    /// A park or transfer that took the call shown hands it back to be
    /// left (Teams leaves it once the park or transfer resolves); with no
    /// call shown there's nothing to leave, and nothing is spawned.
    #[test]
    fn a_handed_over_call_comes_back_to_be_left() {
        let mut slot = CallSlot::default();
        let dropped = slot.drop_shown();
        assert!(dropped.active.is_none() && dropped.outgoing.is_none());
        assert!(slot.left_tags.is_empty());
        leave_dropped(dropped);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod answering_tests {
    use super::*;

    #[test]
    fn an_end_while_our_answer_is_out_is_that_calls() {
        let mut slot = CallSlot::default();
        assert!(!slot.ends_answering(Some("c1")));
        assert!(!slot.ends_answering(None));
        slot.answering = Some("c1".into());
        assert!(slot.ends_answering(Some("c1")));
        assert!(slot.ends_answering(None));
        assert!(!slot.ends_answering(Some("c2")));
        // An answer to an invitation with no call id takes any end.
        slot.answering = Some(String::new());
        assert!(slot.ends_answering(Some("c2")));
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod unanswered_while_busy_tests {
    use super::*;

    #[test]
    fn a_call_ringing_while_busy_ends_without_ending_ours() {
        // (The placing call's cancel is process-wide, and busy() reads it:
        // one test at a time, from the first look.)
        let _serial = CANCEL_PLACING_TESTS
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut slot = CallSlot::default();
        assert!(!slot.busy());
        // Placing a call, or in a meeting (a placed call): busy.
        let (cancel, _rx) = tokio::sync::oneshot::channel();
        let placing = set_cancel_placing(cancel);
        assert!(slot.busy());
        clear_cancel_placing(placing);
        slot.note_unanswered(Some("second".into()));
        slot.note_unanswered(Some("second".into()));
        assert_eq!(slot.unanswered_while_busy.len(), 1);
        // Its end, by id or untagged, is its own.
        assert!(slot.ends_unanswered_call(Some("second"), false));
        assert!(slot.ends_unanswered_call(None, false));
        // The meeting's own (tagged) end isn't.
        assert!(!slot.ends_unanswered_call(None, true));
        assert!(!slot.ends_unanswered_call(Some("meeting"), true));
        // Only the newest few are kept.
        for i in 0..UNANSWERED_WHILE_BUSY {
            slot.note_unanswered(Some(format!("c{i}")));
        }
        assert_eq!(slot.unanswered_while_busy.len(), UNANSWERED_WHILE_BUSY);
        assert!(!slot.unanswered_while_busy.contains(&"second".to_string()));
        // Nothing noted: an untagged end is left to the usual handling.
        assert!(!CallSlot::default().ends_unanswered_call(None, false));
    }

    #[test]
    fn the_ringing_calls_own_invitation_again_is_not_a_second_call() {
        // Teams delivers an invitation more than once (seen 2026-12-03):
        // the second copy of the ringing call must not mark its own end
        // as another call's.
        let invite = |id: &str| {
            IncomingCall::parse(&format!(
                r#"{{"callNotification":{{"links":{{"attach":"https://x"}}}},"debugContent":{{"callId":"{id}"}}}}"#
            ))
            .expect("an invitation")
        };
        let mut slot = CallSlot {
            ringing: Some(invite("first")),
            ..Default::default()
        };
        assert!(slot.busy());
        slot.note_unanswered(invite("first").call_id());
        assert!(slot.unanswered_while_busy.is_empty());
        assert!(!slot.ends_unanswered_call(Some("first"), false));
        // Another call meanwhile is noted, and its end is its own.
        slot.note_unanswered(invite("second").call_id());
        assert!(slot.ends_unanswered_call(Some("second"), false));
        assert!(!slot.ends_unanswered_call(Some("first"), false));
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod media_gate_key_tests {
    use super::*;

    #[test]
    fn the_gate_and_the_view_script_share_the_runs_key() {
        let key = media_gate_key();
        assert_eq!(key, media_gate_key(), "one key per run");
        assert_eq!(key.len(), 64);
        let gate = media_gate_source(key);
        assert!(
            !gate.contains("\"__OST_MEDIA_KEY__\""),
            "the placeholder is filled"
        );
        assert!(gate.contains(&format!("const KEY = \"{key}\";")));
        assert!(
            media_allow_source(key, &json!({ "domains": [] }))
                .contains(&format!("__ostMediaAllow(\"{key}\", {{\"domains\":[]}})"))
        );
        // The gate the page could read back (a function's text) holds the
        // key's name only.
        assert_eq!(gate.matches(key).count(), 1);
    }
}

/// How many of Copilot's execute_plan runs may be in their sandboxes at
/// once (each may take minutes of CPU and over a GiB), and how long a
/// further run waits for one of them to end before it is refused.
const KA_PARALLEL_PLANS: usize = 2;
const KA_PLAN_SLOT_WAIT: std::time::Duration = std::time::Duration::from_secs(60);
static KA_PLAN_SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(KA_PARALLEL_PLANS);

/// One of the [`KA_PARALLEL_PLANS`] plan slots, waiting up to `wait` for
/// one; None when all stay taken.
async fn ka_plan_slot(wait: std::time::Duration) -> Option<tokio::sync::SemaphorePermit<'static>> {
    tokio::time::timeout(wait, KA_PLAN_SLOTS.acquire())
        .await
        .ok()?
        .ok()
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod ka_plan_slot_tests {
    use super::*;

    #[tokio::test]
    async fn only_a_few_plans_run_at_once() {
        let short = std::time::Duration::from_millis(50);
        let held: Vec<_> =
            futures::future::join_all((0..KA_PARALLEL_PLANS).map(|_| ka_plan_slot(short))).await;
        assert!(
            held.iter().all(Option::is_some),
            "the first plans get a slot"
        );
        assert!(
            ka_plan_slot(short).await.is_none(),
            "a further plan is refused while they run"
        );
        drop(held);
        assert!(
            ka_plan_slot(short).await.is_some(),
            "a slot is free again once one ends"
        );
    }
}

/// Copilot's execute_plan in the knowledge agent's sandbox (TASK-0379):
/// each `tools.*` call the host announced runs with your token, its
/// progress goes to the pane as `{id}#progress` (codeModePrimitiveProgress),
/// and the answer is completeToolInvocation's resultJSON, with the files
/// the plan found or read as its citations (sourceAttributions) and the
/// run's id (`cm-{conversation}-{n}`), as Teams' host gives them.
async fn odsp_ka_run(
    client: &TeamsClient,
    id: &str,
    args_json: &str,
    conversation: &str,
    qt: cxx_qt::CxxQtThread<qobject::Backend>,
) -> anyhow::Result<serde_json::Value> {
    static RUNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    use api::knowledge_agent as ka;
    use std::sync::{Arc, Mutex};
    let started = teams_cli::clock::now_ms();
    let args: serde_json::Value = serde_json::from_str(args_json).unwrap_or_default();
    let code = args["code"].as_str().unwrap_or_default().to_string();
    let fail = |code: &str, message: String, retriable: bool| {
        let end = ka::PlanEnd::Failed {
            code: code.into(),
            message,
            retriable,
        };
        Ok(json!({ "resultJSON": ka::plan_output(&end, &[], 0, false, 0, 0).to_string() }))
    };
    let refuse = |message: String| fail("INVALID_INPUT", message, false);
    if code.trim().is_empty() || code.len() > 50_000 {
        return refuse(
            "code must be a non-empty plain JavaScript string of at most 50000 characters.".into(),
        );
    }
    let data = match ka::plan_data(&args) {
        Ok(d) => d,
        Err(m) => return refuse(m),
    };
    // Only a few plans run at once, each in its own sandbox (review
    // H-08.f): a page asking for plan after plan waits, then is told to
    // try again, instead of starting sandboxes without end.
    let Some(_slot) = ka_plan_slot(KA_PLAN_SLOT_WAIT).await else {
        tracing::warn!("knowledge agent plan refused: {KA_PARALLEL_PLANS} already running");
        return fail(
            "THROTTLED",
            "Another plan is still running; try again shortly.".into(),
            true,
        );
    };
    let scope = Arc::new(ka::Scope::load(client).await?);
    let records: Arc<Mutex<Vec<ka::CallRecord>>> = Arc::new(Mutex::new(Vec::new()));
    let sources: Arc<Mutex<Vec<serde_json::Value>>> = Arc::new(Mutex::new(Vec::new()));
    let plan = crate::ka_sandbox::Plan {
        code,
        data_json: data,
        globals: ka::plan_globals(&args),
        timeout_ms: ka::PLAN_TIMEOUT_MS,
    };
    let bounds = crate::ka_sandbox::Bounds {
        max_calls: ka::MAX_TOOL_CALLS,
        parallel: ka::MAX_PARALLEL,
        call_timeout: std::time::Duration::from_millis(ka::CALL_TIMEOUT_MS),
    };
    let progress_id = format!("{id}#progress");
    let emit = move |qt: &cxx_qt::CxxQtThread<qobject::Backend>, v: serde_json::Value| {
        let (pid, text) = (progress_id.clone(), v.to_string());
        let _ = qt.queue(move |mut this| {
            let (pid, text) = (QString::from(pid.as_str()), QString::from(text.as_str()));
            // identity_mask: Copilot's plan progress (OneDrive's knowledge agent), not a meeting's views
            this.as_mut().events_reply(pid, text)
        });
    };
    let run = crate::ka_sandbox::run(
        crate::ka_sandbox::command()?,
        plan,
        bounds,
        |t| ka::side_effect(t).is_some(),
        |c| {
            let (scope, records, sources, qt, emit) = (
                scope.clone(),
                records.clone(),
                sources.clone(),
                qt.clone(),
                emit.clone(),
            );
            async move {
                let t0 = teams_cli::clock::now_ms();
                let mut rec = ka::CallRecord::new(
                    &c.tool,
                    format!("{}:{}:{t0}", c.tool, c.call_id),
                    &c.args,
                    t0,
                );
                emit(&qt, ka::progress(&rec, false));
                let answer = ka::call_with_sources(client, &scope, &c.tool, &c.args).await;
                rec.ended = teams_cli::clock::now_ms();
                let result = match answer {
                    Ok((v, cited)) => {
                        if let Ok(mut s) = sources.lock() {
                            s.extend(cited);
                        }
                        let out = v.to_string();
                        rec.set_output(&out);
                        crate::ka_sandbox::CallResult {
                            call_id: c.call_id,
                            success: true,
                            result_json: Some(out),
                            error_json: None,
                        }
                    }
                    Err(e) => {
                        rec.error_code = Some(e.code.to_string());
                        let env = e.envelope(&c.tool, &rec.call_id).to_string();
                        crate::ka_sandbox::CallResult {
                            call_id: c.call_id,
                            success: false,
                            result_json: None,
                            error_json: Some(env),
                        }
                    }
                };
                emit(&qt, ka::progress(&rec, true));
                if let Ok(mut r) = records.lock() {
                    r.push(rec);
                }
                result
            }
        },
    )
    .await;
    let end = crate::ka_sandbox::plan_end(&run.finish);
    tracing::info!(
        calls = run.tool_calls,
        ok = matches!(end, ka::PlanEnd::Returned(_)),
        "knowledge agent: plan finished"
    );
    let calls = records.lock().map(|r| r.clone()).unwrap_or_default();
    let mut out = ka::plan_output(
        &end,
        &calls,
        run.tool_calls,
        run.budget_spent,
        run.exec_ms,
        teams_cli::clock::now_ms() - started,
    );
    let cited = sources.lock().map(|s| s.clone()).unwrap_or_default();
    let n = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    let scope_id = if ka::valid_conversation_id(conversation) {
        conversation
    } else {
        "ost"
    };
    ka::add_sources(&mut out, &cited, &format!("cm-{scope_id}-{n}"));
    Ok(json!({ "resultJSON": out.to_string() }))
}

fn spawn_call_park_check(qt: cxx_qt::CxxQtThread<calling::qobject::CallBackend>) {
    runtime().spawn(async move {
        let park =
            async { api::preferences::call_park_available(&TeamsClient::new().await?).await }.await;
        match park {
            Ok(on) => {
                tracing::info!(on, "call park available");
                let _ = qt.queue(move |_| calling::set_call_can_park(on));
            }
            Err(e) => tracing::warn!("call park: {}", short_error(&e)),
        }
    });
}

fn spawn_call_stats_logger(qt: cxx_qt::CxxQtThread<calling::qobject::CallBackend>) {
    spawn_call_park_check(qt.clone());
    runtime().spawn(async move {
        let mut tick = 0u64;
        let mut muted_speech = teams_cli::calling::muted_speech::Detector::new();
        // Call health's 15 s window starts with the call.
        *health_sampler().lock().unwrap_or_else(|e| e.into_inner()) =
            teams_cli::calling::call_health::Sampler::new();
        let mut speaking_muted = false;
        // Your network strength as told to the meeting (TASK-0646).
        let mut nsi_report = teams_cli::calling::network_quality::Reporter::default();
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            tick += 1;
            health_sampler()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .sample(
                    &teams_cli::calling::call_health::current(),
                    teams_cli::clock::now_ms(),
                );
            // Talking with the mic off (Teams checks with each stats poll).
            let muted = {
                let slot = call_slot().lock().await;
                match (slot.active.as_ref(), slot.outgoing.as_ref()) {
                    (Some(call), _) => Some(call.is_muted()),
                    (None, Some(call)) => Some(call.is_muted() || call.is_server_muted()),
                    (None, None) => None,
                }
            };
            if let Some(muted) = muted {
                let signal = teams_cli::calling::audio::take_mic_signal();
                let strength = {
                    let slot = call_slot().lock().await;
                    slot.outgoing.as_ref().map(|c| c.network_strength())
                };
                if let (Some(w), Some(strength)) = (
                    echo_watch()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .as_mut(),
                    strength,
                ) {
                    w.second(muted, signal, strength);
                    w.devices(&teams_cli::calling::device_health::devices());
                }
                let now = muted_speech.report(muted, teams_cli::calling::audio::mic_recent_level());
                if now != speaking_muted {
                    speaking_muted = now;
                    tracing::info!(speaking_muted = now, "speaking while muted");
                    let _ = qt.queue(move |_| calling::set_call_speaking_while_muted(now));
                }
            }
            // Teams' network strength (your name tag's bars), each second.
            let strength = {
                let slot = call_slot().lock().await;
                if let Some(call) = slot.active.as_ref() {
                    Some(call.network_strength())
                } else {
                    slot.outgoing.as_ref().map(|c| c.network_strength())
                }
            };
            let Some(strength) = strength else {
                if speaking_muted {
                    let _ = qt.queue(|_| calling::set_call_speaking_while_muted(false));
                }
                return;
            };
            let name = strength.name();
            let _ = qt.queue(move |_| {
                if calling::call_network_strength().to_string() != name {
                    calling::set_call_network_strength(QString::from(name));
                }
            });
            // A meeting's others see your bars from what you tell it
            // (Teams' reportToRemote: changes, at most every 10 s).
            let people = {
                let slot = call_slot().lock().await;
                slot.outgoing
                    .as_ref()
                    .map(|_| calling::ROSTER_PEOPLE.load(std::sync::atomic::Ordering::Relaxed))
            };
            match people {
                Some(people) => {
                    if let Some(level) =
                        nsi_report.due(strength, teams_cli::clock::now_ms(), people)
                    {
                        tokio::spawn(async move {
                            if let Some(Err(e)) =
                                outgoing_op(|call| call.network_state_op(level)).await
                            {
                                tracing::debug!("network strength not told: {}", short_error(&e));
                            }
                        });
                    }
                }
                None => nsi_report = Default::default(),
            }
            if !tick.is_multiple_of(5) {
                continue;
            }
            let slot = call_slot().lock().await;
            if let Some(call) = slot.active.as_ref() {
                if let Some(s) = call.audio_stats().await {
                    tracing::info!(
                        sent = s.packets_sent,
                        received = s.packets_received,
                        muted = call.is_muted(),
                        "call audio"
                    );
                }
            } else if let Some(call) = slot.outgoing.as_ref() {
                if let Some(s) = call.stats().await {
                    tracing::info!(
                        sent = s.packets_sent,
                        received = s.packets_received,
                        undecryptable = s.packets_undecryptable,
                        muted = call.is_muted(),
                        audio_bytes = s.audio_bytes_sent,
                        played_peak = teams_cli::calling::audio::take_speaker_peak(),
                        mic = teams_cli::calling::audio::mic_level(),
                        mic_out = teams_cli::calling::audio::take_mic_out_peak(),
                        "call audio"
                    );
                }
            } else {
                return;
            }
        }
    });
}

/// A bot as the @ picker reads it (the `mentionBots` answer): its ids,
/// name, description, picture, state, commands and configuration (Teams'
/// Settings item, TASK-0436).
fn mention_bot_json(b: &api::store_content::MentionBot) -> serde_json::Value {
    json!({ "appId": b.app_id, "botId": b.bot_id, "name": b.name, "description": b.description, "icon": b.icon,
            "state": b.state, "commands": b.commands, "configuration": b.configuration })
}

/// [`Backend::random_token`]'s value: a v4 UUID's 122 random bits from
/// the OS's random source, as 32 hex characters.
pub(crate) fn random_token_string() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// Whether a call invitee is a phone number: the People picker's number
/// row (TASK-0347), a number's characters only (`identity::is_phone_mri`,
/// TASK-0568). Teams' row for text that isn't a number (`4:5646.363` for
/// "john.doe") rings nobody.
fn is_phone_invitee(mri: &str) -> bool {
    teams_cli::identity::is_phone_mri(mri)
}

/// Who a dialed number (`number`, a `4:` id) rings once its Teams user is
/// known (`user`, from teamsidentity): that work account, as Teams' call
/// People picker shows and rings them in the number's place (869978
/// pstnLookupHelper); the number when it is no one's. Nobody when the
/// account is you (`me`) or the 1:1 call's other person (`peer`): Teams'
/// picker leaves both out of its results (TASK-0568).
fn dialed_number_invitee(
    number: &str,
    user: Option<String>,
    me: &str,
    peer: &str,
) -> Option<String> {
    match user.filter(|u| teams_cli::identity::is_work_mri(u)) {
        Some(u)
            if u.eq_ignore_ascii_case(me) || (!peer.is_empty() && u.eq_ignore_ascii_case(peer)) =>
        {
            None
        }
        Some(u) => Some(u),
        None => Some(number.to_string()),
    }
}

/// Whether `number` is an E.164 number ("+" and digits), the form Teams
/// asks the number's Teams identity for.
fn is_e164(number: &str) -> bool {
    number
        .strip_prefix('+')
        .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
}

/// The other person of a 1:1 call someone is invited into: its peer id,
/// else the other person of its 1:1 chat (`threads`: the placed call's
/// chat, then the window's; a 1:1 call placed from a chat leaves no peer
/// id behind, live 2026-12-06). Empty when neither says.
fn one_to_one_peer(peer: &str, threads: &[&str], my_oid: &str) -> String {
    if !peer.is_empty() {
        return peer.to_string();
    }
    threads
        .iter()
        .find_map(|t| teams_cli::calling::outgoing::callee_mri_for_chat(t, my_oid))
        .unwrap_or_default()
}

/// A call participant as a target for [`picked_conversation`]: a person
/// in the organization by object id, a phone number as itself; None for
/// anyone else.
fn invitee_target(mri: &str) -> Option<serde_json::Value> {
    if let Some(oid) = teams_cli::identity::work_object_id(mri) {
        return Some(json!({ "kind": "person", "oid": oid }));
    }
    is_phone_invitee(mri).then(|| json!({ "kind": "phone", "mri": mri }))
}

/// Call health's samples of the call in progress.
/// The conversation the Forward and Share pickers' choices go to: a picked
/// chat or channel; one person's 1:1; several people's group chat (an
/// existing one with exactly those members, else a new one).
async fn picked_conversation(
    client: &TeamsClient,
    targets: &[serde_json::Value],
    group_chats: &[String],
) -> anyhow::Result<String> {
    let me = client
        .self_mri()
        .ok_or_else(|| anyhow::anyhow!("not signed in"))?;
    let chats: Vec<&serde_json::Value> = targets.iter().filter(|t| t["kind"] == "chat").collect();
    let people: Vec<String> = targets
        .iter()
        .filter(|t| t["kind"] == "person")
        .filter_map(|t| t["oid"].as_str().map(str::to_string))
        .collect();
    // Phone numbers (`4:…`, a call's invitee, TASK-0347) are members as
    // they are.
    let phones: Vec<String> = targets
        .iter()
        .filter(|t| t["kind"] == "phone")
        .filter_map(|t| t["mri"].as_str().map(str::to_string))
        .collect();
    if let Some(c) = chats.first() {
        return Ok(c["id"].as_str().unwrap_or_default().to_string());
    }
    if people.is_empty() && phones.is_empty() {
        anyhow::bail!("Nobody to send to");
    }
    if people.len() == 1 && phones.is_empty() {
        return api::ensure_one_on_one_chat(
            client,
            &me,
            &teams_cli::identity::user_mri(&people[0]),
        )
        .await;
    }
    let mut want: Vec<String> = people
        .iter()
        .map(|o| teams_cli::identity::user_mri(o))
        .chain(phones)
        .chain(std::iter::once(me))
        .map(|m| m.to_ascii_lowercase())
        .collect();
    want.sort();
    want.dedup();
    for chat in group_chats {
        if let Ok(mut members) = api::thread_member_ids(client, chat).await {
            members.sort();
            if members == want {
                return Ok(chat.clone());
            }
        }
    }
    api::create_group_chat(client, &want, "").await
}

/// Your group chats' ids (for finding an existing chat with exactly some
/// people).
fn group_chat_ids(chats_json: &str) -> Vec<String> {
    serde_json::from_str::<Vec<serde_json::Value>>(chats_json)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|c| c.get("id").and_then(|i| i.as_str()).map(str::to_string))
        .filter(|i| i.ends_with("@thread.v2"))
        .collect()
}

fn health_sampler() -> &'static std::sync::Mutex<teams_cli::calling::call_health::Sampler> {
    static S: OnceLock<std::sync::Mutex<teams_cli::calling::call_health::Sampler>> =
        OnceLock::new();
    S.get_or_init(Default::default)
}

/// The most calls the Calls history reads (Teams' upgraded history keeps
/// 3,000 or six months, MC1485056).
const CALL_HISTORY_LIMIT: usize = 3000;
/// Teams' callHistoryItemLimits.personal when ECS doesn't set it.
const CALL_HISTORY_DEFAULT_LIMIT: usize = 100;

/// What the Calls history needs beyond the logs, as Teams resolves it:
/// people's names (and given names, for group calls), each call's chat
/// topic, and which missed calls are still unread (their missedCall
/// activity not yet opened; Teams matches the two by start time).
async fn enrich_calls(client: &TeamsClient, calls: &mut [api::CallRecord]) {
    // Names the logs already have.
    let mut names: HashMap<String, String> = HashMap::new();
    let mut givens: HashMap<String, String> = HashMap::new();
    for c in calls.iter() {
        let known = [
            (&c.peer_mri, &c.peer_name),
            (&c.originator_mri, &c.originator_name),
            (&c.transferor_mri, &c.transferor_name),
        ];
        for (m, n) in known
            .into_iter()
            .chain(c.participants.iter().map(|p| (&p.mri, &p.name)))
        {
            if !n.is_empty() {
                names.entry(m.clone()).or_insert_with(|| n.clone());
            }
        }
    }
    // Everyone else, and group calls' given names, from the directory
    // (once each).
    let mut wanted: Vec<String> = Vec::new();
    for c in calls.iter() {
        for m in [&c.peer_mri, &c.originator_mri, &c.transferor_mri] {
            if !m.is_empty() && !names.contains_key(m) && !wanted.contains(m) {
                wanted.push(m.clone());
            }
        }
        if c.is_group {
            for p in &c.participants {
                if !wanted.contains(&p.mri) {
                    wanted.push(p.mri.clone());
                }
            }
        }
    }
    // (each person once per session, four at a time)
    static PEOPLE: std::sync::Mutex<Option<HashMap<String, (String, String)>>> =
        std::sync::Mutex::new(None);
    let cached = |m: &str| {
        PEOPLE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .and_then(|p| p.get(m).cloned())
    };
    use futures::StreamExt;
    let looked_up: Vec<(String, (String, String))> = futures::stream::iter(
        wanted
            .iter()
            .filter(|m| cached(m).is_none())
            .cloned()
            .collect::<Vec<_>>(),
    )
    .filter_map(|mri| async move {
        let oid = teams_cli::identity::work_object_id(&mri)
            .filter(|o| o.chars().all(|ch| ch.is_ascii_hexdigit() || ch == '-'))?
            .to_string();
        Some((mri, oid))
    })
    .map(|(mri, oid)| async move {
        let r = client
            .graph_get(&format!("/users/{oid}?$select=displayName,givenName"))
            .await
            .ok()?;
        let v: serde_json::Value = r.json().await.unwrap_or_default();
        let text = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        Some((mri, (text("displayName"), text("givenName"))))
    })
    .buffer_unordered(4)
    .filter_map(|x| async move { x })
    .collect()
    .await;
    {
        let mut p = PEOPLE.lock().unwrap_or_else(|e| e.into_inner());
        p.get_or_insert_with(HashMap::new).extend(looked_up);
    }
    for mri in &wanted {
        if let Some((name, given)) = cached(mri) {
            if !name.is_empty() {
                names.entry(mri.clone()).or_insert(name);
            }
            if !given.is_empty() {
                givens.insert(mri.clone(), given);
            }
        }
    }
    let name_of = |m: &str, n: &mut String| {
        if n.is_empty()
            && let Some(k) = names.get(m)
        {
            *n = k.clone();
        }
    };
    for c in calls.iter_mut() {
        name_of(&c.peer_mri.clone(), &mut c.peer_name);
        name_of(&c.originator_mri.clone(), &mut c.originator_name);
        name_of(&c.transferor_mri.clone(), &mut c.transferor_name);
        for p in c.participants.iter_mut() {
            name_of(&p.mri.clone(), &mut p.name);
            if let Some(g) = givens.get(&p.mri) {
                p.given = g.clone();
            }
        }
    }
    // A group call's chat: its topic names it (Teams' groupCall, asked for
    // multi-party calls in a chat).
    // Its topic is asked once per session; whether you're still in it is its
    // roster (Teams' isUserMember): the chat roster OST keeps (dropped when
    // the chat list says it changed), else read. Four at a time: the chat
    // service throttles a burst.
    static TOPICS: std::sync::Mutex<Option<HashMap<String, String>>> = std::sync::Mutex::new(None);
    let me = client.self_mri().unwrap_or_default().to_ascii_lowercase();
    let topic_of = |id: &str| {
        TOPICS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .and_then(|m| m.get(id).cloned())
    };
    let mut threads: Vec<String> = calls
        .iter()
        .filter(|c| c.call_type.eq_ignore_ascii_case("multiParty") && !c.thread_id.is_empty())
        .map(|c| c.thread_id.clone())
        .collect();
    threads.sort();
    threads.dedup();
    let found: Vec<(String, String, bool)> = futures::stream::iter(threads)
        .map(|thread| {
            let me = me.clone();
            let known_topic = topic_of(&thread);
            async move {
                let topic = match known_topic {
                    Some(t) => t,
                    None => api::activity::thread_facts(client, &thread)
                        .await
                        .map(|f| f.topic)
                        .unwrap_or_default(),
                };
                let roster = match api::known_member_ids(&thread) {
                    Some(ids) => Ok(ids),
                    None => api::thread_member_ids(client, &thread).await,
                };
                // (unknown counts as in it, as Teams treats a chat it
                // couldn't load)
                let member = match roster {
                    Ok(ids) => ids.iter().any(|i| i.to_ascii_lowercase() == me),
                    Err(e) => {
                        tracing::info!("call history: chat roster not read: {}", short_error(&e));
                        true
                    }
                };
                (thread, topic, member)
            }
        })
        .buffer_unordered(4)
        .collect()
        .await;
    {
        let mut m = TOPICS.lock().unwrap_or_else(|e| e.into_inner());
        let m = m.get_or_insert_with(HashMap::new);
        for (thread, topic, _) in &found {
            m.insert(thread.clone(), topic.clone());
        }
    }
    let chats: HashMap<String, (String, bool)> = found
        .into_iter()
        .map(|(t, topic, member)| (t, (topic, member)))
        .collect();
    for c in calls.iter_mut() {
        if let Some((topic, member)) = chats.get(&c.thread_id) {
            c.title = topic.clone();
            c.member = *member;
        }
    }
    // Unread missed calls.
    let url = format!(
        "{}/v1/users/ME/conversations/48:notifications/messages?pageSize=200&view=msnp24Equivalent",
        client.chat_service_url()
    );
    let feed = match client.chat_get(&url).await {
        Ok(r) => r.text().await.unwrap_or_default(),
        Err(e) => {
            tracing::info!("call history: activity not read: {}", short_error(&e));
            return;
        }
    };
    let unread: HashMap<i64, String> = api::activity::parse_feed(&feed)
        .into_iter()
        .filter(|i| i.kind == "missedCall" && i.unread)
        .filter_map(|i| Some((api::call_time_ms(&i.time)?, i.id)))
        .collect();
    for c in calls
        .iter_mut()
        .filter(|c| c.direction == "incoming" && c.state.eq_ignore_ascii_case("missed"))
    {
        if let Some(id) = api::call_time_ms(&c.start_time).and_then(|t| unread.get(&t)) {
            c.unread = true;
            c.activity_id = id.clone();
        }
    }
}

/// What the recorder's Download recording saves.
const RECORDING_DOWNLOAD_NAME: &str = "Recording.mp4";

/// The name Teams gives a downloaded clip ("MicrosoftTeams-video", an MP4).
const CLIP_DOWNLOAD_NAME: &str = "MicrosoftTeams-video.mp4";

/// Where OST keeps Teams' `callMonitorMinimizeClickCount` (its device
/// clientPreferences, per account): desktop.json's
/// "callMonitorMinimizeClickCount", a JSON object by account MRI.
const CALL_MONITOR_CLICKS: &str = "callMonitorMinimizeClickCount";

fn call_monitor_clicks_all(
    map: &serde_json::Map<String, serde_json::Value>,
) -> serde_json::Map<String, serde_json::Value> {
    map.get(CALL_MONITOR_CLICKS)
        .and_then(|v| v.as_str())
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or_default()
}

/// This account's call monitor Minimize count.
pub(crate) fn call_monitor_clicks(user: &str) -> u32 {
    call_monitor_clicks_all(&load_settings())
        .get(user)
        .and_then(|v| v.as_u64())
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(0)
}

pub(crate) fn save_call_monitor_clicks(user: &str, count: u32) {
    if let Err(e) = update_settings(|map| {
        let mut all = call_monitor_clicks_all(map);
        all.insert(user.to_string(), json!(count));
        map.insert(
            CALL_MONITOR_CLICKS.into(),
            serde_json::Value::String(serde_json::Value::Object(all).to_string()),
        );
    }) {
        tracing::warn!("saving settings failed: {}", short_error(&e));
    }
}

/// Where OST keeps Teams Premium's entry marks (Teams' localStorage
/// TeamsPremiumUser…GlobalEntryPoint keys, per account on the device):
/// desktop.json's "premiumEntryMarks", a JSON object by account id.
const PREMIUM_MARKS: &str = "premiumEntryMarks";

fn premium_marks_all(
    map: &serde_json::Map<String, serde_json::Value>,
) -> serde_json::Map<String, serde_json::Value> {
    map.get(PREMIUM_MARKS)
        .and_then(|v| v.as_str())
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or_default()
}

fn premium_marks(user: &str) -> api::premium::EntryMarks {
    let all = premium_marks_all(&load_settings());
    let m = all.get(user);
    let get = |k: &str| {
        m.and_then(|m| m.get(k))
            .and_then(|v| v.as_str())
            .map(str::to_string)
    };
    api::premium::EntryMarks {
        trial_end: get("trialEndDate"),
        first_view_pre: get("firstView"),
        first_view_post: get("firstViewPostTrial"),
    }
}

fn save_premium_marks(user: &str, marks: &api::premium::EntryMarks) {
    if let Err(e) = update_settings(|map| {
        let mut all = premium_marks_all(map);
        all.insert(
            user.to_string(),
            json!({
                "trialEndDate": marks.trial_end,
                "firstView": marks.first_view_pre,
                "firstViewPostTrial": marks.first_view_post,
            }),
        );
        map.insert(
            PREMIUM_MARKS.into(),
            serde_json::Value::String(serde_json::Value::Object(all).to_string()),
        );
    }) {
        tracing::warn!("saving settings failed: {}", short_error(&e));
    }
}

/// A premium ECS switch that is on unless ECS turns it off (Teams'
/// defaults for the post-trial page's buttons).
fn premium_flag(key: &str) -> bool {
    api::ecs::setting("premium", key)
        .and_then(|v| v.as_bool())
        .unwrap_or(true)
}

/// Teams Premium as Teams' title bar and ··· menu show it, for QML: the
/// pill ("days" with daysLeft, "get" for Get Premium, or ""), the menu
/// row ("unlock", "benefits", "get" or ""), benefitsRow (Teams' separate
/// Teams Premium benefits row) and mode ("offer", "trial", "ended" or
/// "none") for the Premium dialog. `marks` are the device's marks after
/// showing it, to keep (api::premium::entry has Teams' rule).
async fn premium_view(
    http: &reqwest::Client,
) -> (serde_json::Value, String, api::premium::EntryMarks) {
    use api::premium::{MenuRow, Pill};
    let client = TeamsClient::new().await.ok();
    let license = match &client {
        Some(c) => api::ecs::license(c).await,
        None => None,
    };
    let flag = |k: &str| {
        license
            .as_ref()
            .and_then(|l| l.get(k))
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    };
    let (tp_management, self_assigned) =
        (flag("isTPManagement"), flag("isTeamsPremiumSelfAssigned"));
    let user = client
        .as_ref()
        .and_then(|c| c.object_id())
        .unwrap_or_default();
    let policy = api::premium::policy(http).await;
    let trial = api::premium::trial(http, tp_management || self_assigned).await;
    if let (Err(e), Err(_)) = (&policy, &trial) {
        tracing::warn!("premium trial: {}", short_error(e));
        let marks = premium_marks(&user);
        return (
            json!({ "mode": "none", "error": short_error(e) }),
            user,
            marks,
        );
    }
    let trial = trial.ok().flatten();
    let policy = policy.unwrap_or_default();
    // Teams reads these from ECS: wait for it (sign-in starts both at
    // once); without it, show nothing and keep the device's marks as they
    // are rather than deciding from defaults.
    if !api::ecs::wait_loaded(std::time::Duration::from_secs(60)).await {
        tracing::warn!("premium: ECS settings didn't load");
        let marks = premium_marks(&user);
        return (json!({ "mode": "none", "error": "ECS" }), user, marks);
    }
    let ecs: serde_json::Map<String, serde_json::Value> = [
        "enableTeamsPremiumGlobalEntry",
        "enableLazyEligibilityCheckGlobalEntry",
        "enableDtbPolicyCheck",
        "enableTeamsPremiumPolicyDisabledGlobalEntry",
        "enableTeamsPremiumLicensedBenefitsGlobal",
        "premiumTitleBarConfig",
    ]
    .iter()
    .filter_map(|k| Some((k.to_string(), api::ecs::setting("premium", k)?)))
    .collect();
    let cfg = api::premium::EntryConfig::from_ecs(&serde_json::Value::Object(ecs));
    let marks = premium_marks(&user);
    let now = jiff::Timestamp::now();
    let tz = jiff::tz::TimeZone::system();
    let e = api::premium::entry(
        trial.as_ref(),
        &policy,
        tp_management,
        self_assigned,
        &cfg,
        &marks,
        now,
        &tz,
    );
    let today = now.to_zoned_datetime(tz.clone()).date();
    let days = trial.as_ref().and_then(|t| t.remaining_days(today, &tz));
    let in_trial = matches!(e.menu, Some(MenuRow::Benefits));
    let mode = match e.menu {
        Some(MenuRow::Benefits) => "trial",
        Some(MenuRow::Unlock) => "offer",
        Some(MenuRow::Get) => "ended",
        None => "none",
    };
    let v = json!({
        "pill": match e.pill {
            Some(Pill::DaysLeft(_)) => "days",
            Some(Pill::PostTrial) | Some(Pill::PreTrial) => "get",
            None => "",
        },
        "daysLeft": match e.pill { Some(Pill::DaysLeft(d)) => Some(d), _ => days },
        "menu": match e.menu {
            Some(MenuRow::Unlock) => "unlock",
            Some(MenuRow::Benefits) => "benefits",
            Some(MenuRow::Get) => "get",
            None => "",
        },
        "benefitsRow": e.benefits_row,
        "mode": mode,
        "offered": mode == "offer",
        "inTrial": in_trial,
        "policy": policy,
        "endDate": trial.as_ref().and_then(|t| t.end_date.clone()),
        // The post-trial page's buttons (Teams: Request a license with ECS
        // enableTeamsPremiumLicenseRequest; Buy now with
        // enableTeamsPremiumDTBSelfPurchase and a policy that allows
        // buying, opening teamsPremiumCenterSelfPurchaseLink).
        "licenseRequest": premium_flag("enableTeamsPremiumLicenseRequest"),
        "selfPurchase": premium_flag("enableTeamsPremiumDTBSelfPurchase")
            && api::premium::self_purchase_allowed(&policy),
        "selfPurchaseLink": api::ecs::setting("premium", "teamsPremiumCenterSelfPurchaseLink")
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| api::premium::SELF_PURCHASE_LINK.to_string()),
    });
    (v, user, e.marks)
}

unsafe extern "C" {
    fn ost_picture_to_jpeg(
        src: *const core::ffi::c_char,
        dst: *const core::ffi::c_char,
        quality: i32,
        w: *mut i32,
        h: *mut i32,
    ) -> i32;
}

/// A Graphics pane pick as the body keeps it (Outlook's, captured
/// 2026-11-24): a stock image re-encoded as a JPEG at quality 50 at its own
/// size, a sticker as its own picture; with the picture's size.
fn graphics_data_uri(path: &std::path::Path, sticker: bool) -> anyhow::Result<(String, i32, i32)> {
    if sticker {
        let mime = if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("gif"))
        {
            "image/gif"
        } else {
            "image/png"
        };
        return Ok((api::event_form::file_data_uri(path, mime)?, 100, 100));
    }
    let jpeg = path.with_extension("q50.jpg");
    let c = |p: &std::path::Path| {
        std::ffi::CString::new(p.to_string_lossy().as_bytes())
            .map_err(|_| anyhow::anyhow!("Bad path"))
    };
    let (src, dst) = (c(path)?, c(&jpeg)?);
    let (mut w, mut h) = (0, 0);
    // SAFETY: NUL-terminated paths and two ints to write.
    let r = unsafe { ost_picture_to_jpeg(src.as_ptr(), dst.as_ptr(), 50, &mut w, &mut h) };
    anyhow::ensure!(r == 0, "Not a picture");
    let data = api::event_form::file_data_uri(&jpeg, "image/jpeg")?;
    let _ = std::fs::remove_file(&jpeg);
    Ok((data, w, h))
}

/// Where downloads go: Settings ▸ Files and links' location, else
/// $XDG_DOWNLOAD_DIR, else ~/Downloads.
fn download_dir() -> Option<std::path::PathBuf> {
    // The folder the organization's policy sets, made when it's missing;
    // never another one (no download when it can't be made).
    if setting_locked("downloadDir") {
        let dir = load_settings()
            .get("downloadDir")
            .and_then(|d| d.as_str().map(std::path::PathBuf::from))?;
        if !dir.is_dir()
            && let Err(e) = std::fs::create_dir_all(&dir)
        {
            tracing::warn!("the download folder the policy sets: {e}");
            return None;
        }
        return Some(dir);
    }
    if let Some(dir) = load_settings()
        .get("downloadDir")
        .and_then(|d| d.as_str())
        .filter(|d| !d.is_empty())
        && std::path::Path::new(dir).is_dir()
    {
        return Some(std::path::PathBuf::from(dir));
    }
    std::env::var_os("XDG_DOWNLOAD_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join("Downloads")))
}

/// Teams' notification for a finished download, "1 file was downloaded."
/// (files_fileDownloadCountSingular, with `number: "1"` as Teams fills
/// it): the calling namespace's in a meeting (its attendance report), the
/// files namespace's for files.
fn file_downloaded(in_meeting: bool) -> String {
    let text = if in_meeting {
        teams_cli::i18n::tr_id("%1 file was downloaded.", "calling:kcpihy7is")
    } else {
        teams_cli::i18n::tr_id("%1 file was downloaded.", "files:k1vnhy54b")
    };
    teams_cli::i18n::fill(&text, &["1"])
}

/// Teams' test call report while the test call runs (sampled each
/// second by the call's stats logger, finished in end_call_ui).
fn echo_watch() -> &'static std::sync::Mutex<Option<teams_cli::calling::echo_report::Watch>> {
    static W: OnceLock<std::sync::Mutex<Option<teams_cli::calling::echo_report::Watch>>> =
        OnceLock::new();
    W.get_or_init(Default::default)
}

/// The camera a call would use, (path, name): the one chosen in Settings
/// > Devices, else the first camera, as the test call report names it.
fn test_camera() -> Option<(String, String)> {
    use teams_cli::calling::camera;
    let c = match camera_device() {
        Some(id) => camera::find(&camera::cameras_with(&[id.as_str()]), &id).cloned(),
        None => camera::first_camera(),
    }?;
    Some((c.id, c.name))
}

/// The camera chosen in Settings > Devices (a camera ID: a PipeWire node or
/// a V4L2 path), else the default; your avatar while it is on (Teams
/// selects the avatar as the camera).
/// Settings' and the pre-join screen's camera preview.
static CAMERA_PREVIEW: OnceLock<
    std::sync::Mutex<Option<teams_cli::calling::webrtc_video::CameraPreview>>,
> = OnceLock::new();

fn camera_device() -> Option<String> {
    if ost_vfx::avatar::active() {
        return Some(teams_cli::calling::camera::AVATAR_DEVICE.to_string());
    }
    selected_camera()
}

/// The camera chosen in Settings > Devices (OST_CAMERA_DEVICE when set),
/// never your avatar: what the video clip recorder and face capture open.
pub(crate) fn selected_camera() -> Option<String> {
    use teams_cli::calling::camera::is_camera_id;
    // OST_CAMERA_DEVICE=/dev/videoN or pipewire:<node>: this instance's
    // camera (tests on a machine other instances share, whose settings file
    // is common).
    if let Some(d) = std::env::var("OST_CAMERA_DEVICE")
        .ok()
        .filter(|d| is_camera_id(d))
    {
        return Some(d);
    }
    load_settings()
        .get("cameraDevice")
        .and_then(|v| v.as_str())
        .filter(|d| is_camera_id(d) && *d != teams_cli::calling::camera::AVATAR_DEVICE)
        .map(str::to_string)
}

/// Whether OST draws Teams' banners itself (src/native.cpp knows how to
/// place its window here); else the desktop's notifications are used.
/// OST_SYSTEM_NOTIFICATIONS=1 asks for the desktop's.
fn banners_available() -> bool {
    static SUPPORT: OnceLock<bool> = OnceLock::new();
    *SUPPORT.get_or_init(|| {
        std::env::var_os("OST_SYSTEM_NOTIFICATIONS").is_none()
            // SAFETY: called on the Qt thread, once the application exists.
            && unsafe { ost_banner_support() } > 0
    })
}

/// A desktop notification's body as its server reads it. A server with the
/// body-markup capability parses the body as markup (<b>, <a>, <img>), so
/// message text from other people is XML-escaped for it (security review
/// H-05: a typed "<img src=...>" stays text); a server without it shows the
/// body as is, so it gets the text unchanged. (`notify_bus` asks the server
/// once.)
pub(crate) fn notify_body_for(text: &str, markup: bool) -> String {
    if !markup {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Someone's short name for group chat banners (Teams' rule,
/// api::directory::short_name), from their profile, remembered.
async fn sender_short_name(mri: &str, display: &str) -> String {
    static NAMES: OnceLock<std::sync::Mutex<std::collections::HashMap<String, String>>> =
        OnceLock::new();
    let names = NAMES.get_or_init(Default::default);
    if let Some(n) = names.lock().ok().and_then(|n| n.get(mri).cloned()) {
        return n;
    }
    let record = async {
        let client = TeamsClient::new().await?;
        api::directory::short_profile_records(&client, &[mri.to_string()]).await
    }
    .await
    .ok()
    .and_then(|r| r.into_iter().next());
    let Some(p) = record else {
        return display.to_string();
    };
    let field = |k: &str| p[k].as_str().unwrap_or_default().to_string();
    let full = Some(field("displayName"))
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| display.to_string());
    let short =
        api::directory::short_name(&app_locale(), &field("surname"), &field("givenName"), &full);
    if let Ok(mut n) = names.lock() {
        n.insert(mri.to_string(), short.clone());
    }
    short
}

/// Recognition's voice recording in progress: the microphone (kept open
/// while it lives), what it recorded, and the call microphone to restore.
struct VoiceCapture {
    _capture: teams_cli::calling::audio::AudioCapture,
    samples: std::sync::Arc<std::sync::Mutex<Vec<i16>>>,
    previous: (Option<String>, Option<String>),
}

/// The face capture's accepted photos and their signatures, until the
/// right-pose photo stores them.
type FaceSession = std::sync::Mutex<Vec<(Vec<u8>, serde_json::Value)>>;

fn face_session() -> &'static FaceSession {
    static SLOT: OnceLock<FaceSession> = OnceLock::new();
    SLOT.get_or_init(Default::default)
}

/// "Test mic and speaker": the looping test sound and the mic monitor
/// running, and the test sound once fetched.
#[derive(Default)]
struct AudioTest {
    tone: Option<teams_cli::calling::audio_test::Running>,
    monitor: Option<teams_cli::calling::audio_test::Running>,
    sound: Option<std::sync::Arc<Vec<[i16; 2]>>>,
    /// Bumped by every start and stop, so a late fetch doesn't start a
    /// stopped tone.
    generation: u64,
    /// The same for the monitor: one opened after it was stopped closes.
    monitor_generation: u64,
    meter: Option<teams_cli::calling::audio_test::Running>,
    meter_generation: u64,
}

fn audio_test() -> &'static std::sync::Mutex<AudioTest> {
    static SLOT: OnceLock<std::sync::Mutex<AudioTest>> = OnceLock::new();
    SLOT.get_or_init(Default::default)
}

fn voice_capture() -> &'static std::sync::Mutex<Option<VoiceCapture>> {
    static SLOT: OnceLock<std::sync::Mutex<Option<VoiceCapture>>> = OnceLock::new();
    SLOT.get_or_init(Default::default)
}

/// Whether a pushed message gets a desktop notification, as Teams decides
/// by default: never your own, nor in the chat you're looking at; chat
/// messages unless you asked for mentions only; channel posts and muted
/// chats ("You're only notified of @Mentions") only when they mention you.
fn should_notify(
    mine: bool,
    open: bool,
    empty: bool,
    banners_on: bool,
    mentions_only: bool,
    mentions_needed: bool,
    mentioned: bool,
) -> bool {
    if mine || open || empty || !banners_on {
        return false;
    }
    mentioned || !(mentions_needed || mentions_only)
}

/// Settings ▸ Notifications and activity as OST honours them: the synced
/// ones from userPersonalSettings (toastSettings / soundsSettings, Teams'
/// defaults where unsaved) and this device's own.
#[derive(Debug, Clone, PartialEq)]
struct NotifyPrefs {
    mute_all: bool,
    allow_urgent_when_muted: bool,
    chat_banners: bool,
    personal_mention_banners: bool,
    previews: bool,
    during_calls: bool,
    sound: bool,
    sound_when_busy: bool,
    meet_now: bool,
    /// Reminders' banner ("Reminder due"; toastSettings.Reminder).
    reminder_banners: bool,
    /// Meetings ▸ "Meeting start notifications" (toastSettings.MeetingWentLiveNotification).
    meeting_start: bool,
    /// Meetings ▸ "Show meeting join bar" (toastSettings.liveMeetingStatusBanner).
    join_bar: bool,
    seconds: u32,
    flash: bool,
    /// Teams' sound for notifications (toastSettings.alertSoundType) and
    /// for urgent and priority-contact ones (alertUrgentSoundType), as
    /// file names in assets/sounds.
    sound_file: String,
    urgent_sound_file: String,
    urgent_sounds: bool,
    /// "Play sounds with incoming calls, requests to join, and meeting
    /// start notifications".
    call_sounds: bool,
}

/// Teams' notification sounds by their setting value (settings-app `T`).
fn teams_sound_file(kind: &str) -> &'static str {
    match kind {
        "Vibe" => "a2_teams_basic_notification_r4_vibe",
        "Nudge" => "a3_teams_basic_notification_r4_nudge",
        "Tap" => "a4_teams_basic_notification_r4_tap",
        "Flick" => "a5_teams_basic_notification_r4_flick",
        "Pluck" => "a6_teams_basic_notification_r4_pluck",
        "Summon" => "a7_teams_basic_notification_r4_summon",
        "Ping" => "a8_teams_basic_notification_r4_ping",
        "Prioritize" => "b2_teams_urgent_notification_r4_prioritize",
        "Escalate" => "b3_teams_urgent_notification_r4_escalate",
        "Alarm" => "b4_teams_urgent_notification_r4_alarm",
        _ => "00_teams_basic_notification_r4_default",
    }
}

fn notify_prefs(
    settings_json: &str,
    local: &serde_json::Map<String, serde_json::Value>,
) -> NotifyPrefs {
    let all: serde_json::Value = serde_json::from_str(settings_json).unwrap_or_default();
    let ups = &all["props"]["userPersonalSettings"];
    let t = |k: &str| &ups["toastSettings"][k];
    let on_off = |v: &serde_json::Value, dflt: bool| v.as_str().map(|s| s == "On").unwrap_or(dflt);
    let flag = |v: &serde_json::Value, dflt: bool| v.as_bool().unwrap_or(dflt);
    let l = |k: &str| local.get(k).and_then(|v| v.as_str()).map(str::to_string);
    NotifyPrefs {
        mute_all: on_off(t("muteGenericNotifications"), false),
        allow_urgent_when_muted: l("allowUrgentWhenMuted").as_deref() == Some("true"),
        chat_banners: flag(t("Chat"), true),
        personal_mention_banners: flag(t("Mention_Person"), true)
            && flag(t("MentionInChat_Person_v2"), true),
        previews: on_off(t("ShowPreviewInToasts"), true),
        during_calls: !on_off(t("MuteNotificationsDuringMeetings"), false),
        sound: ups["soundsSettings"]["alertSound"].as_str() != Some("Off"),
        sound_when_busy: on_off(t("PlayNotificationSoundsWhenBusyOrInMeetings"), true),
        meet_now: flag(t("HuddleStartedNotification"), false),
        reminder_banners: flag(t("Reminder"), true),
        meeting_start: t("MeetingWentLiveNotification")
            .as_bool()
            .unwrap_or_else(|| on_off(t("MeetingWentLiveNotification"), true)),
        join_bar: t("liveMeetingStatusBanner")
            .as_bool()
            .unwrap_or_else(|| on_off(t("liveMeetingStatusBanner"), true)),
        seconds: l("toastSeconds").and_then(|s| s.parse().ok()).unwrap_or(5),
        flash: l("flashTaskbar").as_deref() != Some("false"),
        sound_file: teams_sound_file(t("alertSoundType").as_str().unwrap_or("Default")).to_string(),
        urgent_sound_file: teams_sound_file(
            t("alertUrgentSoundType")
                .as_str()
                .unwrap_or("DefaultUrgent"),
        )
        .to_string(),
        urgent_sounds: on_off(t("PlayNotificationSoundsForUrgentAndPriority"), true),
        call_sounds: ups["soundsSettings"]["incomingCallsAndMeetingStartSound"].as_str()
            != Some("Off"),
    }
}

/// The chat list's name for a chat, or the teams list's for a channel, for
/// one opened without its name (from a notification, a call or a link):
/// without it the conversation shows no header or compose box (TASK-0785).
/// None when neither list has it.
fn listed_chat_name(chats: &[Value], teams: &Value, id: &str) -> Option<String> {
    let channels = teams
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|t| t["channels"].as_array().into_iter().flatten());
    chats
        .iter()
        .chain(channels)
        .find(|c| c["id"].as_str() == Some(id))
        .and_then(|c| c["name"].as_str())
        .filter(|n| !n.is_empty())
        .map(str::to_string)
}

/// The chat rows whose mute is by your meeting-chat notification settings
/// (their `settingsMute`: who made the meeting chat and your RSVP; and
/// their `rsvpMode`) muted again by `muted_in` (api's
/// meeting_chat_muted_in, as your settings now say); whether any changed.
/// TASK-0924.
fn remute_by_settings(
    rows: &mut [serde_json::Value],
    muted_in: impl Fn(api::RsvpMode, bool, Option<&str>) -> bool,
) -> bool {
    let mut changed = false;
    for c in rows.iter_mut() {
        let m = &c["settingsMute"];
        if !m.is_object() {
            continue;
        }
        let mode = api::RsvpMode::from_name(c["rsvpMode"].as_str().unwrap_or_default());
        let muted = muted_in(
            mode,
            m["madeByYou"].as_bool().unwrap_or(false),
            m["rsvp"].as_str(),
        );
        if c["muted"].as_bool() != Some(muted) {
            c["muted"] = json!(muted);
            changed = true;
        }
    }
    changed
}

/// Whether you muted the chat (the chat list's `muted`).
fn chat_muted(chats: &[serde_json::Value], id: &str) -> bool {
    chats
        .iter()
        .find(|c| c["id"].as_str() == Some(id))
        .and_then(|c| c["muted"].as_bool())
        .unwrap_or(false)
}

/// Teams' typing line (tmp_messages_typingIndicator_mf): "X is typing",
/// "X and Y are typing", "X, Y, and Z are typing", "X, Y, and N others
/// are typing" (N = count − 2).
/// Someone typing in the open chat.
#[derive(Debug, Clone)]
pub struct Typer {
    /// Their MRI (lowercase), else their name.
    key: String,
    name: String,
    until: std::time::Instant,
}

fn typing_text(names: &[String]) -> String {
    if names.is_empty() {
        return String::new();
    }
    // Teams' one message for all (messaging k97sw4alx_mf): =1, =2 and =3
    // forms, else "and {othersCount} others"; %4 is the third typer.
    let template = tr_n("%1, %2, and %3 others are typing", names.len() as i32);
    // Without a catalogue only the source is there: its English forms.
    let template = match names.len() {
        1 if template == "%1, %2, and %3 others are typing" => "%1 is typing".to_string(),
        2 if template == "%1, %2, and %3 others are typing" => "%1 and %2 are typing".to_string(),
        3 if template == "%1, %2, and %3 others are typing" => {
            "%1, %2, and %4 are typing".to_string()
        }
        _ => template,
    };
    let at = |i: usize| names.get(i).map(String::as_str).unwrap_or_default();
    template
        .replace("%1", at(0))
        .replace("%2", at(1))
        .replace("%3", &names.len().saturating_sub(2).to_string())
        .replace("%4", at(2))
}

/// What Teams does with a toast (async-apps-notifications 876340 `jt`).
#[derive(Debug, PartialEq, Eq)]
enum Toast {
    Show,
    /// Presenting: shown, but as "You have a new notification".
    Redacted,
    Drop,
}

/// Teams' toast rule by your own presence: urgent (or from a priority
/// contact) always shows, redacted while presenting; otherwise Presenting
/// and Do not disturb drop it. Busy doesn't.
fn toast_decision(availability: &str, presenting: bool, urgent: bool) -> Toast {
    if urgent {
        return if presenting {
            Toast::Redacted
        } else {
            Toast::Show
        };
    }
    if presenting || availability.eq_ignore_ascii_case("DoNotDisturb") {
        return Toast::Drop;
    }
    Toast::Show
}

/// Teams' `isFromPriorityContact` (async-entry 16100 `showMessage`): a 1:1
/// message or an @mention (activity UserContact / Mention / Reaction) from
/// someone on your priority access list (lowercase MRIs).
fn from_priority_contact(
    one_on_one: bool,
    mention: bool,
    sender: &str,
    priority: &HashSet<String>,
) -> bool {
    (one_on_one || mention) && !sender.is_empty() && priority.contains(&sender.to_ascii_lowercase())
}

/// Teams' follow-presence rule (PresenceManager
/// `shouldNotifyFollowPresenceChange` with change detection): a banner
/// when someone you follow becomes Available or goes Offline, from a
/// different known availability, and isn't out of office.
fn follow_presence_alert(before: Option<&str>, now: &str, out_of_office: bool) -> bool {
    let now_is = |a: &str| now.eq_ignore_ascii_case(a);
    (now_is("Available") || now_is("Offline"))
        && before.is_some_and(|b| !b.is_empty() && !b.eq_ignore_ascii_case(now))
        && !out_of_office
}

/// Your presence for the title bar and the profile flyout (TitleBar's
/// `presenceInfo`): availability, activity, out of office, focus time and
/// when you were last active.
fn my_presence_json(p: &teams_cli::api::presence::UserPresence) -> String {
    json!({
        "availability": p.availability,
        "activity": p.activity,
        "outOfOffice": p.out_of_office,
        "focus": p.focus,
        "lastActive": p.last_active,
    })
    .to_string()
}

/// The running binary was replaced on disk (a package upgrade): its
/// `/proc/self/exe` link names a deleted file, or the file there now
/// isn't the one that started (another inode).
fn binary_replaced() -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(link) = std::fs::read_link("/proc/self/exe") else {
        return false;
    };
    let on_disk_path = installed_path(&link);
    // (`/proc/self/exe` itself is always the running file.)
    let running = std::fs::metadata("/proc/self/exe")
        .ok()
        .map(|m| (m.dev(), m.ino()));
    // A new file where the binary was (a deleted one with nothing in its
    // place was uninstalled: nothing to restart into).
    let on_disk = std::fs::metadata(&on_disk_path)
        .ok()
        .filter(|m| m.is_file())
        .map(|m| (m.dev(), m.ino()));
    matches!((running, on_disk), (Some(a), Some(b)) if a != b)
}

/// The path the running binary was started from, without the kernel's
/// " (deleted)" once a package upgrade replaced it (exec that path to
/// start the new one).
pub(crate) fn installed_path(exe: &std::path::Path) -> std::path::PathBuf {
    let s = exe.to_string_lossy();
    match s.strip_suffix(" (deleted)") {
        Some(p) => std::path::PathBuf::from(p),
        None => exe.to_path_buf(),
    }
}

/// Settings ▸ Notifications and activity ▸ "When Do not disturb is on,
/// don't show OST notifications" (Teams' Windows Do not disturb row, off
/// by default; desktop.json `osDndBlock`).
fn desktop_dnd_wanted() -> bool {
    load_settings().get("osDndBlock").and_then(|v| v.as_str()) == Some("true")
}

/// Teams' toast rule, step 5 (enableOSDnDSupportForCustomToasts): with that
/// setting on, a toast that isn't urgent is held while the desktop's Do not
/// disturb is on (after the urgent and presenting steps, so urgent ones
/// and priority contacts still show).
fn desktop_dnd_holds(urgent: bool) -> bool {
    if urgent || !desktop_dnd_wanted() {
        return false;
    }
    // (Watching from now on, if the setting was turned on in this run.)
    runtime().spawn(crate::desktop_dnd::watch());
    crate::desktop_dnd::on()
}

/// Longest message text shown in a notification.
const NOTIFICATION_BODY_CHARS: usize = 200;

/// A typing indicator disappears this long after the last typing event.
const TYPING_TTL_SECS: u64 = 22;
/// Send our own typing indicator at most this often.
const TYPING_SEND_INTERVAL_SECS: u64 = 20;
/// No typing indicator in a chat of more members than this (Teams'
/// maxRosterSizeInGroupChatChatServiceLimit fallback).
const TYPING_MAX_MEMBERS: usize = 20;

/// Whether Teams sends a typing indicator to this conversation (924321
/// `U`): not to a channel or its reply chains, a chat not made yet
/// (`preview-`, `newchat`), or a chat whose members aren't known or are
/// one (yourself) or more than 20. (Editing happens in the message's own
/// box, which sends none.)
pub(crate) fn typing_goes_to(chat_id: &str, members: usize) -> bool {
    !(chat_id.is_empty()
        || chat_id.contains(";messageid=")
        || chat_id.ends_with("@thread.tacv2")
        || chat_id.ends_with("@thread.skype")
        || chat_id.contains("preview-")
        || chat_id == "newchat"
        || members <= 1
        || members > TYPING_MAX_MEMBERS)
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod typing_gate_tests {
    use super::typing_goes_to;

    #[test]
    fn typing_goes_only_to_chats_of_two_to_twenty() {
        let chat = "19:abc@thread.v2";
        assert!(typing_goes_to(chat, 2));
        assert!(typing_goes_to(chat, 20));
        assert!(!typing_goes_to(chat, 21));
        // Members not loaded yet, or only you (your notes).
        assert!(!typing_goes_to(chat, 0));
        assert!(!typing_goes_to("48:notes", 1));
        assert!(!typing_goes_to("19:team@thread.tacv2", 5));
        assert!(!typing_goes_to("19:team@thread.tacv2;messageid=1", 5));
        assert!(!typing_goes_to("newchat", 3));
        assert!(!typing_goes_to("", 3));
    }
}

/// How long an unanswered call rings before it counts as missed.
const RING_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);
/// How long a silent merge keeps the held call before leaving it: the
/// service moves the held person's leg into the group call first.
const MERGE_LEAVE_DELAY: std::time::Duration = std::time::Duration::from_secs(15);

/// How many chats to load per request.
const CHAT_LIMIT: usize = 50;
/// A read of the chat list (`reload_chats`) is under way. (When pushes
/// read it: chat::ListReadPlan.)
static CHAT_RELOAD_RUNNING: AtomicBool = AtomicBool::new(false);
/// The engine runtime's worker threads: one per CPU, at least 4 (so a few
/// slow tasks, a keyring read or a busy JSON parse, don't hold up the
/// requests behind them) and at most 8 (TASK-0458; it was 2).
fn engine_workers() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(4, 8)
}

/// A OneDrive place's listing as the OneDrive view shows it: `view`
/// ("recent", "shared", "shared_by_you", "libraries", "favorites",
/// "media", "meetings", "recycle", "people", or "folder" with `drive_id`
/// and `item_id`), with the folder's column `filters`.
async fn drive_place(
    view: &str,
    drive_id: &str,
    item_id: &str,
    filters: &[api::list_rows::ColumnFilter],
) -> anyhow::Result<serde_json::Value> {
    let client = TeamsClient::new().await?;
    // Which items are favorites (the menu's Add to / Remove
    // from favorites), alongside the rest.
    let favorites_wanted = !matches!(view, "libraries" | "recycle" | "people");
    let (out, favorites) = futures::future::join(
        async {
            let mut out = json!({ "view": view, "drive_id": drive_id, "item_id": item_id });
            // Teams' columns from SharePoint's rows (friendly Modified,
            // Sharing, the "new" mark, Activity) for a folder.
            let mut rows: std::collections::HashMap<String, api::list_rows::RowInfo> =
                Default::default();
            match view {
                // Home: Opened, Owner and Activity from the recent
                // files service.
                // Home's For you cards (OneDrive's recommendations;
                // without them Home still lists Recent), each person
                // with their Teams id for the picture.
                "recent" => {
                    let now = teams_cli::clock::local_now();
                    let (recent, cards) =
                        tokio::join!(api::drive::recent(&client), api::recommended::load(&client));
                    out["rows"] = json!(
                        recent?
                            .iter()
                            .map(|(r, it)| api::recent_files::home_row(r, it, &now))
                            .collect::<Vec<_>>()
                    );
                    let cards = cards.unwrap_or_else(|e| {
                        tracing::warn!("For you: {}", short_error(&e));
                        Vec::new()
                    });
                    let upns: Vec<String> = cards
                        .iter()
                        .map(|c| c.actor_upn.clone())
                        .filter(|u| !u.is_empty())
                        .collect();
                    let ids = api::sharing::object_ids(&client, &upns).await;
                    out["for_you"] = json!(
                        cards
                            .iter()
                            .map(|c| {
                                let mut v = json!(c);
                                v["actor_id"] = json!(
                                    ids.get(&c.actor_upn.to_ascii_lowercase())
                                        .cloned()
                                        .unwrap_or_default()
                                );
                                v["time_text"] = json!(
                                    teams_cli::clock::parse_instant(&c.time)
                                        .map(|t| api::recent_files::activity_day(
                                            &teams_cli::clock::local(t),
                                            &now
                                        ))
                                        .unwrap_or_default()
                                );
                                v["item"] = json!(api::drive::DriveItem {
                                    id: c.item_id.clone(),
                                    drive_id: c.drive_id.clone(),
                                    name: c.file_name.clone(),
                                    kind: c.kind.clone(),
                                    web_url: c.url.clone(),
                                    sp_site: c.site_url.clone(),
                                    sp_list: c.list_id.clone(),
                                    sp_item: c.unique_id.clone(),
                                    ..Default::default()
                                });
                                v
                            })
                            .collect::<Vec<_>>()
                    );
                }
                // Shared ▸ With you: Date shared, Shared by and
                // Activity from the recent files service; the files you
                // hid come along for its Hidden filter.
                "shared" => {
                    let now = teams_cli::clock::local_now();
                    let (rows, hidden) = api::shared_files::with_you_and_hidden(&client).await?;
                    out["rows"] = json!(
                        rows.iter()
                            .map(|(f, it)| api::shared_files::row(f, it, &now))
                            .chain(hidden.iter().map(|(f, it)| {
                                let mut v = api::shared_files::row(f, it, &now);
                                v["hidden"] = json!(true);
                                v
                            }))
                            .collect::<Vec<_>>()
                    );
                }
                // Shared ▸ By you: Name and Modified by.
                "shared_by_you" => {
                    let now = teams_cli::clock::local_now();
                    out["rows"] = json!(
                        api::shared_files::by_you_rows(&client)
                            .await?
                            .iter()
                            .map(|(r, it)| api::shared_files::by_you_row(r, it, &now))
                            .collect::<Vec<_>>()
                    );
                }
                "libraries" => out["libraries"] = json!(api::drive::libraries(&client).await?),
                "favorites" => out["items"] = json!(api::drive::favorites(&client).await?),
                "media" => out["items"] = json!(api::drive::media(&client).await?),
                "meetings" => out["items"] = json!(api::drive::meetings(&client).await?),
                "recycle" => out["deleted"] = json!(api::drive::recycle_bin(&client).await?),
                // Browse files by People: each person's row files and
                // page, worded as Shared's rows.
                "people" => out["people"] = json!(api::drive::by_people(&client).await?),
                _ => {
                    // The folder itself (its SharePoint place; in a
                    // subfolder also Teams' bar, which offers its Share,
                    // Copy link, Download and Open in OneDrive when
                    // nothing is selected) and its children at once,
                    // then its shortcuts and SharePoint's rows at once
                    // from that place (TASK-0470: six requests one
                    // after another before).
                    let folder_view = view == "folder";
                    let (items, here) = futures::future::join(
                        api::drive_speed::timed(
                            "folder:children",
                            |r: &anyhow::Result<Vec<api::drive::DriveItem>>| {
                                r.as_ref().map_or(0, Vec::len)
                            },
                            api::drive::children(&client, drive_id, item_id),
                        ),
                        async {
                            if !folder_view {
                                return None;
                            }
                            Some(if item_id.is_empty() {
                                api::drive::root(&client, drive_id).await
                            } else {
                                api::drive::item(&client, drive_id, item_id).await
                            })
                        },
                    )
                    .await;
                    let mut items = items?;
                    let here = match here {
                        Some(Ok(h)) => Some(h),
                        // Filter by needs the folder's place.
                        Some(Err(e)) if !filters.is_empty() => return Err(e),
                        Some(Err(e)) => {
                            tracing::warn!("OneDrive folder: {e:#}");
                            None
                        }
                        None => None,
                    };
                    if let Some(h) = &here {
                        let (site, list, path) = api::list_rows::place_of(h, item_id.is_empty());
                        let me = client.user_principal_name().unwrap_or_default();
                        let (found, got) = futures::future::join(
                            // The shortcuts Add shortcut made (Graph's
                            // children leave them out; Teams' list
                            // shows them).
                            api::drive_speed::timed(
                                "folder:shortcuts",
                                |r: &anyhow::Result<Vec<api::drive::DriveItem>>| {
                                    r.as_ref().map_or(0, Vec::len)
                                },
                                api::list_rows::shortcuts(&site, &list, &path),
                            ),
                            api::drive_speed::timed(
                                "folder:rows",
                                |r: &anyhow::Result<
                                    std::collections::HashMap<String, api::list_rows::RowInfo>,
                                >| {
                                    r.as_ref().map_or(0, |m| m.len())
                                },
                                api::list_rows::folder_filtered(&site, &list, &path, &me, filters),
                            ),
                        )
                        .await;
                        match found {
                            Ok(found) => {
                                for it in found {
                                    if !items.iter().any(|x| x.name == it.name) {
                                        items.push(it);
                                    }
                                }
                                items.sort_by(|a, b| {
                                    b.is_folder.cmp(&a.is_folder).then_with(|| {
                                        a.name.to_lowercase().cmp(&b.name.to_lowercase())
                                    })
                                });
                            }
                            Err(e) => tracing::warn!("OneDrive shortcuts: {e:#}"),
                        }
                        if filters.is_empty() {
                            rows = got.unwrap_or_else(|e| {
                                tracing::warn!("OneDrive rows: {e:#}");
                                Default::default()
                            });
                        } else {
                            // Filter by: only the rows SharePoint gives
                            // back.
                            rows = got?;
                            items.retain(|it| rows.contains_key(&it.sp_item.to_ascii_lowercase()));
                        }
                    }
                    out["items"] = json!(items);
                    if !item_id.is_empty()
                        && let Some(h) = here
                    {
                        out["here"] = json!(h);
                    }
                }
            }
            out["filters"] = json!(filters);
            if let Some(items) = out.get("items").cloned() {
                let now = teams_cli::clock::local_now();
                let items: Vec<api::drive::DriveItem> =
                    serde_json::from_value(items).unwrap_or_default();
                out["items"] = json!(
                    items
                        .iter()
                        .map(|it| api::list_rows::decorate(
                            it,
                            rows.get(&it.sp_item.to_ascii_lowercase()),
                            &now
                        ))
                        .collect::<Vec<_>>()
                );
            }
            // Home's rows come worded already.
            if let Some(rows) = out.as_object_mut().and_then(|o| o.remove("rows")) {
                out["items"] = rows;
            }
            anyhow::Ok(out)
        },
        async {
            if !favorites_wanted {
                return None;
            }
            Some(
                api::drive_speed::timed(
                    "load:favorite_ids",
                    |r: &anyhow::Result<Vec<String>>| r.as_ref().map_or(0, Vec::len),
                    api::drive::favorite_ids(&client),
                )
                .await,
            )
        },
    )
    .await;
    let mut out = out?;
    if out.get("items").is_some() {
        out["favorite_ids"] = json!(
            favorites
                .and_then(|r| r.map_err(|e| tracing::warn!("Favorites: {e:#}")).ok())
                .unwrap_or_default()
        );
    }
    anyhow::Ok(out)
}

/// OneDrive's kept listings (TASK-0470): the last answer for each of the
/// 40 places opened last, shown at once when you go back to one.
fn drive_kept() -> &'static std::sync::Mutex<api::drive_speed::Kept> {
    static KEPT: std::sync::Mutex<api::drive_speed::Kept> =
        std::sync::Mutex::new(api::drive_speed::Kept::new(40));
    &KEPT
}

/// Forget every kept listing in memory: something changed that they may
/// show. The ones on disk stay, as they are never taken as fresh: a place
/// shown from disk is always asked again (TASK-0511).
fn forget_kept_listings() {
    drive_kept().lock().unwrap().clear();
    channel_files_kept().lock().unwrap().clear();
    picker_kept().lock().unwrap().clear();
    share_info_kept().lock().unwrap().clear();
}

/// [`forget_kept_listings`], and the ones on disk too (sign-out).
fn forget_kept_listings_everywhere() {
    forget_kept_listings();
    if let Some(d) = listings_disk() {
        d.clear();
    }
}

/// Files' sharing information kept for Copy link (TASK-0511), a minute.
fn share_info_kept() -> &'static std::sync::Mutex<api::drive_speed::Kept> {
    static KEPT: std::sync::Mutex<api::drive_speed::Kept> =
        std::sync::Mutex::new(api::drive_speed::Kept::new(40));
    &KEPT
}
const SHARE_INFO_FOR: std::time::Duration = std::time::Duration::from_secs(60);

/// The attach picker's kept listings (TASK-0511): Home, My files and the
/// folders it opened, shown at once when it opens there again.
fn picker_kept() -> &'static std::sync::Mutex<api::drive_speed::Kept> {
    static KEPT: std::sync::Mutex<api::drive_speed::Kept> =
        std::sync::Mutex::new(api::drive_speed::Kept::new(20));
    &KEPT
}

/// The age [`kept_get`] gives a listing read from disk: never fresh.
const FROM_DISK: std::time::Duration = std::time::Duration::MAX;

/// Whether a kept listing came from disk (an earlier session).
fn is_from_disk(age: std::time::Duration) -> bool {
    age == FROM_DISK
}

/// The kept listings on disk (TASK-0511): owner-only files under OST's
/// cache folder, so a fresh start shows the places opened last time at
/// once, as Teams does, and revalidates them.
fn listings_disk() -> Option<&'static api::drive_speed::DiskKept> {
    static DISK: OnceLock<Option<api::drive_speed::DiskKept>> = OnceLock::new();
    DISK.get_or_init(|| {
        api::disk_cache::base().map(|b| api::drive_speed::DiskKept::new(b.join("listings"), 80))
    })
    .as_ref()
}

/// A kept listing and its age: the one in memory, else the one kept on
/// disk (`kind` keeps the caches' keys apart there).
fn kept_get(
    mem: &std::sync::Mutex<api::drive_speed::Kept>,
    kind: &str,
    key: &str,
) -> Option<(String, std::time::Duration)> {
    if let Some(hit) = mem.lock().unwrap().get(key) {
        return Some(hit);
    }
    // (Never fresh: whatever changed since the last session, the place
    // is asked again.)
    listings_disk()?
        .get(&format!("{kind}:{key}"))
        .map(|(text, _)| (text, FROM_DISK))
}

/// Keep a fresh listing in memory and on disk, unless the listings were
/// forgotten since its load began (`epoch`). The disk write is off the
/// async workers.
fn kept_put(
    mem: &std::sync::Mutex<api::drive_speed::Kept>,
    kind: &str,
    epoch: u64,
    key: &str,
    text: &str,
) {
    // The disk store's generation is read while the memory store is held:
    // a sign-out clears memory, then disk, so a write decided before it
    // carries the old generation and is refused (DiskKept::put_at).
    let generation = {
        let mut m = mem.lock().unwrap();
        if !m.put_since(epoch, key, text) {
            return;
        }
        listings_disk().map(|d| d.generation())
    };
    if let (Some(d), Some(generation)) = (listings_disk(), generation) {
        let (k, t) = (format!("{kind}:{key}"), text.to_string());
        let write = move || d.put_at(generation, &k, &t);
        match tokio::runtime::Handle::try_current() {
            Ok(h) => {
                h.spawn_blocking(write);
            }
            Err(_) => write(),
        }
    }
}

/// Channel files' kept listings (TASK-0470), as [`drive_kept`].
fn channel_files_kept() -> &'static std::sync::Mutex<api::drive_speed::Kept> {
    static KEPT: std::sync::Mutex<api::drive_speed::Kept> =
        std::sync::Mutex::new(api::drive_speed::Kept::new(20));
    &KEPT
}

pub(crate) fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(engine_workers())
            .enable_all()
            .build()
            .expect("failed to start the engine runtime")
    })
}

/// Start `cmd` and reap it when it exits (review M-5): a child nobody waits
/// for (xdg-open, a browser, system settings, another account's window)
/// stays a zombie until OST quits. Tokio waits for it on its SIGCHLD
/// driver, with no thread per child.
pub(crate) fn spawn_reaped(mut cmd: std::process::Command) -> std::io::Result<u32> {
    // (The user's Qt variables the bundled Qt kept from itself: qt_env.rs.)
    crate::qt_env::restore_for_child(&mut cmd);
    let _rt = runtime().enter();
    let mut child = tokio::process::Command::from(cmd).spawn()?;
    let pid = child.id().unwrap_or(0);
    runtime().spawn(async move {
        let _ = child.wait().await;
    });
    Ok(pid)
}

/// `program arg`, started and reaped ([`spawn_reaped`]).
pub(crate) fn open_with(program: &str, arg: impl AsRef<std::ffi::OsStr>) -> std::io::Result<u32> {
    let mut cmd = std::process::Command::new(program);
    cmd.arg(arg);
    spawn_reaped(cmd)
}

/// Where pasted (and Attach media) pictures wait for their upload: this
/// profile's own `pasted` folder, owner-only and never through a link,
/// never the shared temp folder (TASK-0996). None when there's none.
fn pasted_dir() -> Option<std::path::PathBuf> {
    match teams_cli::private_fs::account_dir("pasted") {
        Ok(d) => Some(d),
        Err(e) => {
            tracing::warn!("pasted pictures folder: {e}");
            None
        }
    }
}

/// Set status's last request, for Teams' presence manager's repeat rule.
pub(crate) struct StatusRequest {
    pub status: String,
    /// The duration choice (and a custom end).
    pub choice: String,
    pub at: std::time::Instant,
    /// Still in flight.
    pub pending: bool,
}

/// Whether Set status drops this request as a repeat, as Teams' manager
/// does: identical to one in flight, any request within 10 s of a pending
/// one, or equal to the current one within 300 s. A request that failed
/// isn't the current one (the caller forgets it), so choosing the status
/// again sends it.
pub(crate) fn status_request_dropped(
    last: Option<&StatusRequest>,
    status: &str,
    choice: &str,
    now: std::time::Instant,
) -> bool {
    let Some(l) = last else { return false };
    let same = l.status == status && l.choice == choice;
    let secs = now.saturating_duration_since(l.at).as_secs();
    (l.pending && (same || secs < 10)) || (same && secs < 300)
}

/// A short, single-line error for the status bar. Never includes tokens:
/// engine errors are built from endpoint error codes, not response bodies.
fn short_error(e: &anyhow::Error) -> String {
    // (Its cause in words, never a request's URL or an id: a chat GET's URL
    // used to fill the 200 characters before the cause, issue #671. Where it
    // happened goes to the log.)
    tracing::debug!(detail = %api::client::error_detail(e, 400), "error");
    api::client::display_error(e, 200)
}

/// After something worked (a chat's messages loaded, the chat list read):
/// the app-wide error line goes when it told of a failure that passes with
/// time, a throttle, the network, the service's own trouble, now over
/// (issue #671: Randy's stayed up for hours after the throttle that raised
/// it ended). Another (an action refused) stays until dismissed.
pub(crate) fn clear_status_after_success() {
    with_core(|mut b| {
        let text = b.rust().status_text.to_string();
        if !text.is_empty() && api::client::is_passing_error(&text) {
            b.as_mut().set_status_text(QString::default());
        }
    });
}

/// Channel id → its last activity (ms), from the chat service's list.
static CHANNEL_ACTIVITY: std::sync::Mutex<std::collections::BTreeMap<String, i64>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Counts the calls that ended: an invitation started in one call goes
/// out only while that call goes on (it is read without the call slot, so
/// asking never waits on a call request in progress).
static CALL_GENERATION: AtomicU64 = AtomicU64::new(0);

/// The call shown's generation ([`CALL_GENERATION`]: it changes as a call
/// ends or a waiting call is taken). A request's result for the window is
/// shown only while it's still the one the request started in: the call
/// shown can change while the request is out (TASK-0490).
fn call_generation() -> u64 {
    CALL_GENERATION.load(Ordering::SeqCst)
}

/// The newest profile card asked for (load_profile_card).
static PROFILE_CARD_GENERATION: AtomicU64 = AtomicU64::new(0);

/// The profile card's JSON for the answer to card request `generation`
/// for `who` (object id `oid`), tagged with whom it is for (`for`); None
/// once a newer card was asked for, so a late answer for the person
/// opened before never becomes the open card (review H7a: its chat, call
/// and quick message would go to them).
fn profile_card_answer(
    result: Result<serde_json::Value, String>,
    oid: &str,
    who: &str,
    generation: u64,
) -> Option<serde_json::Value> {
    if PROFILE_CARD_GENERATION.load(Ordering::SeqCst) != generation {
        return None;
    }
    // Someone a meeting began hiding while their card loaded (Codex).
    if identity_mask::current().identity_hidden(who) {
        return Some(masked_profile_card(who));
    }
    let mut v = match result {
        Ok(c) if c.is_object() => c,
        Ok(_) => json!({ "id": oid }),
        Err(e) => json!({ "id": oid, "error": e }),
    };
    v["for"] = json!(who);
    Some(v)
}

/// The card for someone the meeting hides from you: only that their
/// identity is hidden (TASK-0642).
fn masked_profile_card(who: &str) -> serde_json::Value {
    json!({ "id": "", "for": who, "masked": true })
}

/// The profile card to show once the masking changed: a card (or one
/// loading) for someone the meeting now hides becomes the hidden one
/// (Codex). None when the card stays as it is.
fn profile_card_shown(card: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(card).ok()?;
    let who = v["for"].as_str()?;
    (v["masked"] != true && identity_mask::current().identity_hidden(who))
        .then(|| masked_profile_card(who).to_string())
}

/// Your group chats without a name of their own, hidden ones too, from
/// the chat service's list: the chats a call someone is invited into can
/// go on in (Teams' chatsWithUsers searches its whole local store).
static UNNAMED_GROUP_CHATS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// A meeting chat's row once Teams' answer to what you did in it has been
/// written (api::meeting_wake, TASK-0894): unmuted (its alerts say
/// something now, so your settings no longer mute it), and listed again
/// unless it's hidden for another reason. Whether a row changed.
fn apply_woken(rows: &mut [serde_json::Value], w: &api::meeting_wake::Woken) -> bool {
    let Some(c) = rows
        .iter_mut()
        .find(|c| c["id"].as_str() == Some(w.chat_id.as_str()))
    else {
        return false;
    };
    if w.wake.unmute {
        c["muted"] = json!(false);
        c["settingsMute"] = serde_json::Value::Null;
    }
    if w.wake.unhide {
        c["hidden"] = json!(w.still_hidden);
    }
    w.wake.any()
}

async fn load_overview() -> anyhow::Result<(String, Vec<serde_json::Value>)> {
    let client = TeamsClient::new().await?;
    // (This account's kept ECS settings before the list is decided: its
    // meeting chats' RSVP mode reads them. Codex on #823.)
    api::ecs::install_cached(&client, &cache_base());
    let my_oid = client.object_id().unwrap_or_default();
    let me = api::whoami_data(&client).await?;
    // A personal account's window opens with its shell while its chats
    // aren't read yet (Teams free's chat list comes in TASK-0293).
    let personal = client.identity().is_some_and(|i| i.is_personal());
    let mut chats = match api::list_chats_data(&client, CHAT_LIMIT).await {
        Ok(c) => chat_logic::recover_cached_titles(c, client.self_mri()).await?,
        Err(e) if personal => {
            tracing::warn!("personal account's chats: {}", short_error(&e));
            Vec::new()
        }
        Err(e) => return Err(e),
    };
    // The feed's @mentions of you in meeting chats this list now knows:
    // Teams lists a hidden declined meeting's chat again (TASK-0894).
    for w in api::meeting_wake::wake_mentions(&client).await {
        if let Some(c) = chats.iter_mut().find(|c| c.id == w.chat_id) {
            c.hidden = w.still_hidden;
        }
    }
    if let Ok(mut g) = UNNAMED_GROUP_CHATS.lock() {
        *g = chats
            .iter()
            .filter(|c| {
                c.is_group
                    && !c.named
                    && c.id.ends_with("@thread.v2")
                    && !c.id.starts_with("19:meeting_")
            })
            .map(|c| c.id.clone())
            .collect();
    }
    // Channels' last activity (the new chat form's local channel search
    // orders by it).
    if let Ok(mut m) = CHANNEL_ACTIVITY.lock() {
        for c in chats.iter().filter(|c| c.id.ends_with("@thread.tacv2")) {
            m.insert(c.id.clone(), c.activity_ms);
        }
    }
    let favorites = api::messages::favorites(&client).await.unwrap_or_else(|e| {
        tracing::debug!("favorites unavailable: {}", short_error(&e));
        Vec::new()
    });
    let fav_rank = |id: &str| favorites.iter().position(|f| f == id);
    // Your own chat (Teams' "notes" thread), listed as "<you> (You)".
    let notes = chats.iter().find(|c| c.id == "48:notes");
    let mut list: Vec<serde_json::Value> = vec![json!({
        "id": "48:notes",
        "name": api::notes_name(&me.display_name),
        "plain_name": me.display_name,
        "isGroup": false,
        "isSelf": true,
        "time": notes.and_then(|c| c.last_message_time.clone()),
        "sender": notes.and_then(|c| c.last_message_sender.clone()),
        "preview": notes.and_then(|c| c.last_message_preview.clone()),
        "previewSystem": notes.is_some_and(|c| c.last_message_system),
        "peerMri": client.self_mri().unwrap_or_default(),
        "horizon": notes.map_or(0, |c| c.horizon_ms),
        "favorite": fav_rank("48:notes").is_some(),
        "favoriteRank": fav_rank("48:notes"),
    })];
    let rest: Vec<_> = chats
        .iter()
        // 48:… threads are system streams (call logs, notifications,
        // mentions), not chats; Teams does not list them.
        .filter(|c| !c.id.starts_with("48:"))
        // Channels (…@thread.tacv2 / @thread.skype) are listed under their
        // team, not with the chats.
        .filter(|c| !c.id.ends_with("@thread.tacv2") && !c.id.ends_with("@thread.skype"))
        .map(|c| {
            let mut row = json!({
                "id": c.id,
                "name": c.name,
                "isGroup": c.is_group,
                "time": c.last_message_time,
                // What the list is ordered by (the last message or your
                // joining, whichever is later): a pushed message's row
                // goes in by it (TASK-0492.01).
                "activity": c.activity_ms,
                "sender": c.last_message_sender,
                "preview": c.last_message_preview,
                "previewSystem": c.last_message_system,
                "liveCall": c.live_call,
                "muted": c.muted,
                "messagingDisabled": c.messaging_disabled,
                // No call control in a disabled or write-locked thread
                // (TASK-0613).
                "disabled": c.disabled,
                "readOnly": c.read_only,
                "cfet": c.cfet,
                "bot": c.bot,
                "empty": c.empty,
                "unlisted": c.unlisted,
                "noLastMessage": c.no_last_message,
                "hidden": c.hidden,
                "isCreator": c.is_creator,
                // The org's retention horizon (ms, 0 for none): Teams'
                // retention notice tops the chat (TASK-0614).
                "retention": c.retention_ms,
                "historyHidden": c.history_hidden_ms,
                "meeting": c.id.starts_with("19:meeting_"),
                "backroom": c.backroom,
                "topic": c.topic,
                "named": c.named,
                // Teams' go-to: when you last read it, when it was made,
                // a named group chat's members (shown and matched).
                "horizon": c.horizon_ms,
                "created": c.created_ms,
                "memberTitle": c.member_title,
                "memberNames": c.member_names,
                "memberCount": c.member_count,
                "alone": c.alone,
                "left": c.left,
                "peerMri": c.peer.clone().or_else(|| outgoing::callee_mri_for_chat(&c.id, &my_oid)),
                // A chat request (Teams' "… wants to chat with you"), and
                // a chat with someone on Teams free (External).
                "request": c.request,
                "requestListed": request_listed(&c.id, c.request),
                "inviter": c.inviter,
                "inviterName": c.inviter_name,
                "external": c.external,
                // A one-on-one chat with a phone number (Teams' "(SMS)").
                "favorite": fav_rank(&c.id).is_some(),
                "favoriteRank": fav_rank(&c.id),
            });
            row["nameUnresolved"] = Value::Bool(c.name_unresolved);
            // A one-on-one with a phone number: "(SMS)" for "(External)"
            // (Teams' isTFWSmsChat; apart, for json!'s recursion limit).
            row["sms"] = Value::Bool(c.sms);
            // A meeting chat muted (or not) by your meeting-chat
            // notification settings: its mute follows them
            // (remute_by_settings, TASK-0924). (Set apart: one more key
            // above passes json!'s recursion limit.)
            row["settingsMute"] = json!(c.settings_mute.as_ref().map(|m| json!({
                "madeByYou": m.made_by_you,
                "rsvp": m.rsvp,
            })));
            // A meeting chat's RSVP mode, for what decides its mute again
            // later (TASK-0911). (Apart: one more field in the macro passes
            // its recursion limit.)
            row["rsvpMode"] = json!(c.rsvp_mode.name());
            row
        })
        .collect();
    list.extend(rest);
    Ok((me.display_name, list))
}

/// The newest message each chat was last marked read up to, so a reload
/// of the open chat doesn't send the same mark again. Opening a chat
/// forgets its mark (`reopened`): Teams marks a chat read whenever it's
/// opened, including after Mark as unread (TASK-0485), while the same
/// chat's reloads, and the window coming back to the front, leave a Mark
/// as unread standing.
#[derive(Default)]
pub(crate) struct ReadMarks(HashMap<String, String>);

impl ReadMarks {
    /// Whether `chat` should be marked read up to `newest` (and, if so,
    /// remembered as marked).
    pub(crate) fn take(&mut self, chat: &str, newest: &str) -> bool {
        if self.0.get(chat).is_some_and(|m| m == newest) {
            return false;
        }
        self.0.insert(chat.to_string(), newest.to_string());
        true
    }

    /// `chat` was opened: its next load marks it read again.
    pub(crate) fn reopened(&mut self, chat: &str) {
        self.0.remove(chat);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod read_marks_tests {
    use super::ReadMarks;

    #[test]
    fn a_reopen_marks_read_again_after_mark_as_unread() {
        let mut m = ReadMarks::default();
        assert!(m.take("19:a@thread.v2", "100"));
        // Reloads of the open chat (and the window refocused) after Mark
        // as unread: no second mark, the chat stays unread.
        assert!(!m.take("19:a@thread.v2", "100"));
        // Opened again: marked read again, up to the same message.
        m.reopened("19:a@thread.v2");
        assert!(m.take("19:a@thread.v2", "100"));
        assert!(!m.take("19:a@thread.v2", "100"));
        // A newer message is marked without a reopen; other chats apart.
        assert!(m.take("19:a@thread.v2", "101"));
        assert!(m.take("19:b@thread.v2", "100"));
    }
}

/// The chats shown unread (messages pushed since the user last opened
/// them), with a change count per chat. Every push naming a chat and every
/// local mark (opening it, Mark as read or unread) moves its count on, so a
/// read-back of the service's unread state that went out before one of
/// them doesn't undo it (`apply_read_back`).
#[derive(Default)]
pub(crate) struct UnreadChats {
    set: HashSet<String>,
    changes: HashMap<String, u64>,
}

impl UnreadChats {
    /// The chat changed (a push named it).
    fn touch(&mut self, id: &str) {
        *self.changes.entry(id.to_string()).or_default() += 1;
    }

    /// A push named the chat: it changed, unless the push was a quiet one
    /// for it (`quiet`: a read receipt or your own read's echo, which leave
    /// its unread state as it was; chat::quiet_pushes).
    fn pushed(&mut self, id: &str, quiet: &HashSet<String>) {
        if !quiet.contains(id) {
            self.touch(id);
        }
    }

    fn insert(&mut self, id: String) -> bool {
        self.touch(&id);
        self.set.insert(id)
    }

    fn remove(&mut self, id: &str) -> bool {
        self.touch(id);
        self.set.remove(id)
    }

    fn contains(&self, id: &str) -> bool {
        self.set.contains(id)
    }

    fn iter(&self) -> impl Iterator<Item = &String> {
        self.set.iter()
    }

    fn clear(&mut self) {
        for id in std::mem::take(&mut self.set) {
            self.touch(&id);
        }
    }

    /// Each chat's change count, as a read-back of their unread state
    /// goes out.
    fn marks(&self, ids: Vec<String>) -> Vec<(String, u64)> {
        ids.into_iter()
            .map(|id| {
                let n = self.changes.get(&id).copied().unwrap_or_default();
                (id, n)
            })
            .collect()
    }

    /// Take the service's unread state (`states`, by chat) for the chats
    /// marked as the read-back went out. A chat that changed since (a push
    /// or a local mark came first) keeps what that change left, as does
    /// the open chat and one the service didn't list. Whether any changed.
    fn apply_read_back(
        &mut self,
        marks: Vec<(String, u64)>,
        states: &HashMap<String, bool>,
        current: &str,
    ) -> bool {
        let mut changed = false;
        for (id, at) in marks {
            if id == current || self.changes.get(&id).copied().unwrap_or_default() != at {
                continue;
            }
            // (Not counted as a change: it is the service's own state.)
            changed |= match states.get(&id) {
                Some(true) => self.set.insert(id),
                Some(false) => self.set.remove(&id),
                None => false,
            };
        }
        changed
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod stale_answer_tests {
    use super::*;

    #[test]
    fn a_late_profile_card_is_dropped_and_each_says_whom_it_is_for() {
        let _turn = super::helper_tests::PROFILE_CARD_TESTS
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // Person A's card was asked for, then B's.
        let a = PROFILE_CARD_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        let b = PROFILE_CARD_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        let late = profile_card_answer(
            Ok(json!({ "id": "a", "displayName": "A" })),
            "a",
            "8:orgid:a",
            a,
        );
        assert_eq!(late, None, "A's late answer must not become B's card");
        let v = profile_card_answer(
            Ok(json!({ "id": "b", "displayName": "B" })),
            "b",
            "8:orgid:b",
            b,
        )
        .unwrap();
        assert_eq!(v["for"], "8:orgid:b");
        assert_eq!(v["displayName"], "B");
        let e = profile_card_answer(Err("Not found".into()), "b", "8:orgid:b", b).unwrap();
        assert_eq!(
            e,
            json!({ "id": "b", "error": "Not found", "for": "8:orgid:b" })
        );
    }

    #[test]
    fn a_late_chat_load_keeps_the_open_chats_pinned_banner() {
        // B's load kept its banner; A's (the chat left) finishes after it.
        set_pinned_banner("19:q7-b@thread.v2", json!({ "id": "2", "text": "B's pin" }));
        set_pinned_banner("19:q7-a@thread.v2", json!({ "id": "1", "text": "A's pin" }));
        assert!(pinned_banner_json("19:q7-b@thread.v2").contains("B's pin"));
        set_pinned_banner("19:q7-b@thread.v2", serde_json::Value::Null);
        assert_eq!(pinned_banner_json("19:q7-b@thread.v2"), "");
        assert_eq!(pinned_banner_json("19:q7-none@thread.v2"), "");
        // Kept bounded.
        for i in 0..(PINNED_BANNERS_KEPT * 2) {
            set_pinned_banner(&format!("19:q7-{i}@thread.v2"), json!({ "id": i }));
        }
        assert!(pinned_banner().lock().unwrap().len() <= PINNED_BANNERS_KEPT);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod unread_chats_tests {
    use super::*;

    #[test]
    fn read_back_takes_the_services_state() {
        let mut u = UnreadChats::default();
        u.insert("19:read@thread.v2".into());
        let marks = u.marks(vec![
            "19:read@thread.v2".into(),
            "19:marked@thread.v2".into(),
            "19:unlisted@thread.v2".into(),
        ]);
        let states = HashMap::from([
            ("19:read@thread.v2".to_string(), false),
            ("19:marked@thread.v2".to_string(), true),
        ]);
        assert!(u.apply_read_back(marks, &states, ""));
        // Read on another device, marked unread on another device.
        assert!(!u.contains("19:read@thread.v2"));
        assert!(u.contains("19:marked@thread.v2"));
        assert!(!u.contains("19:unlisted@thread.v2"));
    }

    #[test]
    fn read_back_never_undoes_a_newer_change() {
        let mut u = UnreadChats::default();
        let marks = u.marks(vec![
            "19:new@thread.v2".into(),
            "19:opened@thread.v2".into(),
            "19:pushed@thread.v2".into(),
            "19:open@thread.v2".into(),
        ]);
        // While the read-back is out: a new message makes one unread, the
        // user opens another, a push names a third.
        u.insert("19:new@thread.v2".into());
        u.remove("19:opened@thread.v2");
        u.touch("19:pushed@thread.v2");
        // The service's answer predates all of them.
        let states = HashMap::from([
            ("19:new@thread.v2".to_string(), false),
            ("19:opened@thread.v2".to_string(), true),
            ("19:pushed@thread.v2".to_string(), true),
            ("19:open@thread.v2".to_string(), true),
        ]);
        assert!(!u.apply_read_back(marks, &states, "19:open@thread.v2"));
        assert!(u.contains("19:new@thread.v2"));
        assert!(!u.contains("19:opened@thread.v2"));
        assert!(!u.contains("19:pushed@thread.v2"));
        assert!(!u.contains("19:open@thread.v2"));
    }
}

/// Chats whose conversation properties a push changed, for
/// `Backend::check_unread`.
fn unread_to_check() -> &'static std::sync::Mutex<HashSet<String>> {
    static SET: OnceLock<std::sync::Mutex<HashSet<String>>> = OnceLock::new();
    SET.get_or_init(Default::default)
}

/// Chats a message loss's resync read back (TASK-0707): their unread
/// check reads past the service's latest hundred until they come, as they
/// may have changed before more than a hundred others did while OST was
/// closed (Codex on #486). Taken by the check that covers them.
fn unread_check_beyond_latest() -> &'static std::sync::Mutex<HashSet<String>> {
    static SET: OnceLock<std::sync::Mutex<HashSet<String>>> = OnceLock::new();
    SET.get_or_init(Default::default)
}

/// Of the chats a check reads (`ids`), those whose state may lie past the
/// latest hundred ([`unread_check_beyond_latest`]), taken from that set.
fn take_beyond_latest(ids: &[String]) -> HashSet<String> {
    let Ok(mut set) = unread_check_beyond_latest().lock() else {
        return HashSet::new();
    };
    ids.iter().filter(|id| set.remove(*id)).cloned().collect()
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod beyond_latest_tests {
    use super::*;

    // Codex on #486: a check takes the chats it covers from the set of
    // those read back after a message loss; the others wait for theirs.
    #[test]
    fn a_check_takes_only_the_read_back_chats_it_reads() {
        unread_check_beyond_latest().lock().unwrap().extend([
            "19:beyond-a@thread.v2".to_string(),
            "19:beyond-b@thread.v2".to_string(),
        ]);
        let ids = vec![
            "19:beyond-a@thread.v2".to_string(),
            "19:pushed@thread.v2".to_string(),
        ];
        assert_eq!(
            take_beyond_latest(&ids),
            HashSet::from(["19:beyond-a@thread.v2".to_string()])
        );
        // Taken once.
        assert!(take_beyond_latest(&ids).is_empty());
        let rest = vec!["19:beyond-b@thread.v2".to_string()];
        assert_eq!(take_beyond_latest(&rest).len(), 1);
    }
}

/// Messages deleted from this app since it started. Teams shows its
/// "This message has been deleted" placeholder only to the person who just
/// deleted it; once reloaded, deleted messages are simply gone (from a chat:
/// a posts channel keeps everyone's as tombstones, `channel_keeps_tombstones`).
/// With when: Teams' Undo stays a day (TASK-0418).
type DeletedHere = HashMap<String, std::time::Instant>;
fn deleted_here() -> &'static std::sync::Mutex<DeletedHere> {
    static MAP: OnceLock<std::sync::Mutex<DeletedHere>> = OnceLock::new();
    MAP.get_or_init(Default::default)
}

/// Your scheduled channel replies deleted here, as the tombstones Teams
/// leaves for them, by their thread ("<channel>;messageid=<post>"). Teams
/// keeps a deleted scheduled reply in its thread as "This message has been
/// deleted." (no Undo), in the posts list, the post view and post windows
/// (winpc 2026-12-02, TASK-0442). The service never has it, so it's
/// shown from here.
type DeletedDrafts = Vec<(String, api::messages::MessageView)>;
fn deleted_drafts() -> &'static std::sync::Mutex<DeletedDrafts> {
    static LIST: OnceLock<std::sync::Mutex<DeletedDrafts>> = OnceLock::new();
    LIST.get_or_init(Default::default)
}

/// The tombstone a scheduled message (an entry of scheduled_json) leaves
/// once deleted: only a channel reply's, which Teams keeps in its thread.
/// It stands where the draft was made (its id is that time in ms, as
/// Teams' own copy has it).
fn draft_tombstone(scheduled: &serde_json::Value) -> Option<(String, api::messages::MessageView)> {
    let conversation = scheduled["conversation"].as_str()?;
    let (_, root) = conversation.split_once(";messageid=")?;
    let id = scheduled["id"].as_str()?;
    let time = teams_cli::clock::ms_iso(id.parse::<i64>().ok()?)?;
    let m = &scheduled["message"];
    let text = |k: &str| m[k].as_str().unwrap_or_default().to_string();
    Some((
        conversation.to_string(),
        api::messages::MessageView {
            id: id.to_string(),
            kind: "message".into(),
            sender: text("sender"),
            sender_mri: text("sender_mri"),
            time,
            mine: true,
            deleted: true,
            root_id: root.to_string(),
            ..Default::default()
        },
    ))
}

/// `timeline` with the tombstones of your scheduled replies deleted here
/// that belong to `conversation` (a channel, a channel window's or a post's
/// thread), each in its place by id, unless the message is there already.
fn with_deleted_drafts(
    conversation: &str,
    mut timeline: Vec<api::messages::MessageView>,
) -> Vec<api::messages::MessageView> {
    let drafts = deleted_drafts().lock().unwrap();
    for (thread, tomb) in drafts.iter() {
        if !in_conversation(thread, conversation) || timeline.iter().any(|m| m.id == tomb.id) {
            continue;
        }
        let key = tomb.id.parse::<u64>().unwrap_or(u64::MAX);
        let at = timeline
            .iter()
            .position(|m| m.id.parse::<u64>().is_ok_and(|id| id > key))
            .unwrap_or(timeline.len());
        timeline.insert(at, tomb.clone());
    }
    timeline
}

/// Mark the messages Teams would offer Undo on (deleted here, within the
/// day; `api::messages::undoable`): the tombstone's Undo in chats, a posts
/// channel's list and its post view.
fn mark_undoable(timeline: &mut [api::messages::MessageView]) {
    let here = deleted_here().lock().unwrap();
    for m in timeline.iter_mut() {
        m.undoable = api::messages::undoable(m, here.get(&m.id).map(|at| at.elapsed()));
    }
}

/// Where you had read each chat up to when you opened it. Teams keeps its
/// "Last read" line there for as long as the chat stays open, even after
/// the chat is marked read.
fn read_at_open() -> &'static std::sync::Mutex<HashMap<String, Option<u64>>> {
    static MAP: OnceLock<std::sync::Mutex<HashMap<String, Option<u64>>>> = OnceLock::new();
    MAP.get_or_init(Default::default)
}

/// A personal account's setting change, shown before it's saved
/// (Backend::change_setting's "personal" kind).
fn personal_setting_shown(p: &mut serde_json::Value, name: &str, value: &serde_json::Value) {
    let on = value["on"].as_bool().unwrap_or(false);
    let address = value["address"].as_str().unwrap_or_default();
    let email = |p: &mut serde_json::Value, key: &str| {
        if let Some(list) = p["me"]["emails"].as_array_mut() {
            for e in list
                .iter_mut()
                .filter(|e| e["address"].as_str() == Some(address))
            {
                e[key] = json!(on);
            }
        }
    };
    match name {
        "nameSearchable" => p["me"]["searchableByProfile"] = json!(on),
        "emailSearchable" => email(p, "searchable"),
        "emailVisible" => email(p, "visible"),
        "analyzeContent" => p["analyzeContent"] = json!(on),
        "insider" => p["insider"] = json!(on),
        // Synced contacts: Remove moves the account up to the sources you
        // can sync from, Sync back under Already synced.
        "contactSync" => {
            let id = value["id"].as_str().unwrap_or_default();
            if let Some(list) = p["contactSyncs"].as_array_mut() {
                for s in list.iter_mut().filter(|s| s["id"].as_str() == Some(id)) {
                    s["synced"] = json!(on);
                }
            }
        }
        "unblock" => {
            let mri = value["mri"].as_str().unwrap_or_default();
            if let Some(list) = p["blocked"].as_array_mut() {
                list.retain(|b| b["mri"].as_str() != Some(mri));
            }
        }
        _ => {}
    }
}

pub(crate) fn cache_base() -> std::path::PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir)
        .join("ost")
}

/// Teams' emoticon catalogue, once loaded.
fn emoticon_catalog() -> &'static std::sync::RwLock<Option<std::sync::Arc<api::emoticons::Catalog>>>
{
    static C: OnceLock<std::sync::RwLock<Option<std::sync::Arc<api::emoticons::Catalog>>>> =
        OnceLock::new();
    C.get_or_init(Default::default)
}

/// Emoticon (and card, custom emoji) image URL → local file URL; a failed
/// download is tried again later, not kept (`FetchMap`).
fn emoticon_files() -> &'static api::disk_cache::FetchMap {
    static M: OnceLock<api::disk_cache::FetchMap> = OnceLock::new();
    M.get_or_init(Default::default)
}

/// A picture of `emoticon_files` landed: the views ask again. Pictures
/// that land before the GUI thread gets to it share one change, so a
/// screenful of icons arriving together re-reads the bindings once, not
/// once per icon.
fn emoticon_landed(qt: &cxx_qt::CxxQtThread<qobject::Backend>) {
    static QUEUED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if QUEUED.swap(true, std::sync::atomic::Ordering::AcqRel) {
        return;
    }
    let queued = qt.queue(|mut this| {
        QUEUED.store(false, std::sync::atomic::Ordering::Release);
        let v = this.rust().emoticons_version + 1;
        this.as_mut().set_emoticons_version(v);
    });
    if queued.is_err() {
        QUEUED.store(false, std::sync::atomic::Ordering::Release);
    }
}

/// What an Image's source is to the engine's checked fetch (TASK-0583).
#[derive(Debug, PartialEq, Eq)]
enum PictureSource {
    /// An https address: fetched by the engine, shown from its file.
    Remote(String),
    /// A plain-http address (or another network scheme): not shown.
    Refused,
    /// Anything the image loader reads without the network (a bundled
    /// asset, a cache file, `image://`, `data:`): left as it is.
    Local,
}

/// Which kind of picture source `url` is. Only http(s) reaches the
/// network from Qt's image loader; schemes are matched without case and
/// past leading spaces, as Qt reads them.
fn picture_source(url: &str) -> PictureSource {
    let t = url.trim();
    let scheme = t.split_once(':').map(|(s, _)| s).filter(|s| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))
    });
    match scheme.map(str::to_ascii_lowercase).as_deref() {
        Some("https") => PictureSource::Remote(t.to_string()),
        Some("http" | "ftp" | "ws" | "wss") => PictureSource::Refused,
        _ if t.starts_with("//") || t.starts_with("\\\\") => PictureSource::Refused,
        _ => PictureSource::Local,
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod picture_source_tests {
    use super::{PictureSource, picture_source};

    #[test]
    fn only_https_goes_to_the_checked_fetch() {
        let r = |u: &str| PictureSource::Remote(u.to_string());
        assert_eq!(
            picture_source("https://a.example/p.png"),
            r("https://a.example/p.png")
        );
        assert_eq!(
            picture_source("  HTTPS://a.example/p.png"),
            r("HTTPS://a.example/p.png")
        );
        for u in [
            "http://a.example/p.png",
            "HTTP://a.example/p",
            "//a.example/p.png",
            "ftp://a/p",
        ] {
            assert_eq!(picture_source(u), PictureSource::Refused, "{u}");
        }
        for u in [
            "",
            "../assets/illustrations/a.svg",
            "qrc:/qt/qml/com/ost/desktop/assets/a.png",
            "file:///home/u/.cache/ost/card-images/1.png",
            "image://fluent/chat?c=%23fff",
            "data:image/png;base64,iVBORw0K",
            "assets/x:y.png",
        ] {
            assert_eq!(picture_source(u), PictureSource::Local, "{u}");
        }
    }
}

/// The state files each account keeps (`state_file` stems): a removed
/// profile's go with it.
const OUTBOX_STEM: &str = "outbox";
const DRAFTS_STEM: &str = "drafts";
const REQUESTS_STEM: &str = "chat-requests";
/// The account (its MRI) whose queued sends, drafts and answered chat
/// requests this profile keeps, recorded beside them (0.6.1).
const ACCOUNT_STEM: &str = "account";
const PROFILE_STATE_STEMS: [&str; 4] = [OUTBOX_STEM, DRAFTS_STEM, REQUESTS_STEM, ACCOUNT_STEM];

/// The chat requests you answered here, by chat id ("Accepted" or
/// "Blocked"): Teams keeps them as the chat's `interopconversationstatus`
/// in its own store (the chat service refuses that property), and its chat
/// list (shared worker `recentsChats` with
/// enableChatRequestAcceptCommanding) still lists a chat that turns into a
/// request again (the other person deleted you, then wrote) when you had
/// accepted it before: in bold with "New message", besides the Requests
/// row. A request you never answered is listed under Requests only.
/// Kept in the account's `chat-requests.json` (`state_file`).
fn answered_requests() -> &'static std::sync::Mutex<HashMap<String, String>> {
    static MAP: OnceLock<std::sync::Mutex<HashMap<String, String>>> = OnceLock::new();
    MAP.get_or_init(|| {
        let read = state_file(REQUESTS_STEM)
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<HashMap<String, String>>(&b).ok())
            .unwrap_or_default();
        std::sync::Mutex::new(read)
    })
}

/// Remember how you answered a chat request (`answered_requests`).
fn remember_request_answer(chat_id: &str, status: &str) {
    let Ok(mut m) = answered_requests().lock() else {
        return;
    };
    m.insert(chat_id.to_string(), status.to_string());
    let Some(path) = state_file(REQUESTS_STEM) else {
        return;
    };
    // (Owner-only and atomic, under the map's lock: saves land in order.)
    if let Ok(b) = serde_json::to_vec(&*m)
        && let Err(e) = teams_cli::private_fs::write_private(&path, &b)
    {
        tracing::warn!("couldn't save {}: {e}", path.display());
    }
}

/// Whether a chat request is listed in Chats too (`answered_requests`).
fn request_listed(chat_id: &str, request: bool) -> bool {
    request
        && answered_requests()
            .lock()
            .is_ok_and(|m| m.get(chat_id).is_some_and(|s| s == "Accepted"))
}

/// An account's own state file: `$XDG_STATE_HOME/ost/<stem>.json` for the
/// first account, `<stem>-<profile>.json` for another account's profile
/// (`OST_PROFILE`), as its log is. Accounts share chats (both sides of a
/// 1:1 have the same id), so what one keeps per chat mustn't show in
/// another's.
/// None without a state folder (no HOME): nothing is kept rather than
/// kept in the shared temp folder.
fn state_file(stem: &str) -> Option<std::path::PathBuf> {
    let dir = teams_cli::private_fs::state_dir()?;
    Some(profile_state_path(
        &dir,
        stem,
        teams_cli::config::profile().as_deref(),
    ))
}

/// `dir` is OST's state folder (`private_fs::state_dir`).
fn profile_state_path(
    dir: &std::path::Path,
    stem: &str,
    profile: Option<&str>,
) -> std::path::PathBuf {
    match profile {
        Some(p) => dir.join(format!("{stem}-{p}.json")),
        None => dir.join(format!("{stem}.json")),
    }
}

/// Messages being sent (Teams' send pipeline and offline queue), kept in
/// the account's `outbox.json` (`state_file`) so failed and queued sends
/// survive a restart.
fn outbox() -> &'static std::sync::Arc<api::outbox::Outbox> {
    static OUTBOX: OnceLock<std::sync::Arc<api::outbox::Outbox>> = OnceLock::new();
    OUTBOX.get_or_init(|| api::outbox::Outbox::open(state_file(OUTBOX_STEM)))
}

/// Each chat's last timeline from the service, so the messages being sent
/// can be redrawn over it without reloading.
fn server_timelines() -> &'static std::sync::Mutex<HashMap<String, Vec<api::messages::MessageView>>>
{
    static MAP: OnceLock<std::sync::Mutex<HashMap<String, Vec<api::messages::MessageView>>>> =
        OnceLock::new();
    MAP.get_or_init(Default::default)
}

/// Messages shown in the open chat straight from a push (TASK-0546), with
/// when their push arrived, by chat, until a fetched page has them: a page
/// asked for before the push (a load already running then) mustn't take
/// them off the chat again.
type PushedSoFar = HashMap<String, Vec<(std::time::Instant, api::messages::MessageView)>>;

fn pushed_messages() -> &'static std::sync::Mutex<PushedSoFar> {
    static MAP: OnceLock<std::sync::Mutex<PushedSoFar>> = OnceLock::new();
    MAP.get_or_init(Default::default)
}

/// How long a pushed message waits for a page to have it. A load running
/// when it came ends well within this; a later load's page has it.
const PUSHED_KEPT_FOR: std::time::Duration = std::time::Duration::from_secs(120);

/// `views` (pushed) added to `timeline` where it doesn't have them yet, in
/// arrival order, each message once (a copy already there wins: it is the
/// same message or a newer state of it). Whether anything was added.
fn add_pushed(
    timeline: &mut Vec<api::messages::MessageView>,
    views: &[api::messages::MessageView],
) -> bool {
    let have: HashSet<&str> = timeline.iter().map(|m| m.id.as_str()).collect();
    let new: Vec<api::messages::MessageView> = views
        .iter()
        .filter(|v| !have.contains(v.id.as_str()))
        .cloned()
        .collect();
    if new.is_empty() {
        return false;
    }
    let before = timeline.len();
    timeline.extend(new);
    api::messages::sort_by_arrival(timeline);
    // (Your own message sent from another device can be here twice: a
    // retried send's copies, by client message id.)
    api::messages::drop_resends(timeline);
    timeline.len() != before
}

/// A fetched timeline, whose page was asked for at `asked`, with the
/// pushed messages whose push arrived after that (the page couldn't have
/// them yet). The rest are forgotten: those the page has (its copy is the
/// service's latest), those it lacks although it was asked for after
/// their push (deleted or hidden meanwhile: the page is right), and those
/// older than [`PUSHED_KEPT_FOR`].
fn merge_pushed(
    timeline: &mut Vec<api::messages::MessageView>,
    pushed: &mut Vec<(std::time::Instant, api::messages::MessageView)>,
    asked: std::time::Instant,
    now: std::time::Instant,
    keep_deleted: &dyn Fn(&str) -> bool,
) {
    pushed.retain(|(at, _)| now.duration_since(*at) < PUSHED_KEPT_FOR && *at > asked);
    // (A change pushed after the page was asked for is newer than the
    // page's copy: an edit, a delete, a reaction; TASK-0849. A new message
    // the page has anyway is the same message. As the open chat applies
    // them: what the page's other reads added kept, a deleted one taken
    // away; a load merges again after its own filters; Codex on #726.)
    let late: Vec<api::messages::MessageView> = pushed.iter().map(|(_, m)| m.clone()).collect();
    apply_pushed(timeline, &late, keep_deleted);
}

/// What a page's other reads add to a message (saved, pinned, followed,
/// reminded, Seen, the "Last read" line, thread read states, its sending
/// state) carried from the copy shown to a pushed copy of it; for a copy
/// whose text didn't change (a reaction), its translation and preview too.
fn carry_shown_state(shown: &api::messages::MessageView, new: &mut api::messages::MessageView) {
    new.seen = shown.seen;
    new.first_unread = shown.first_unread;
    new.thread_read_to = shown.thread_read_to;
    new.thread_bookmark = shown.thread_bookmark;
    new.saved = shown.saved;
    new.reminder_due = shown.reminder_due;
    new.pinned = shown.pinned;
    new.following = shown.following;
    new.follow_explicit = shown.follow_explicit;
    new.undoable = shown.undoable;
    if new.send_state.is_empty() {
        new.send_state = shown.send_state.clone();
        new.send_note = shown.send_note.clone();
        new.can_retry = shown.can_retry;
    }
    if new.html == shown.html && new.text == shown.text {
        new.translated = shown.translated;
        new.translated_from = shown.translated_from.clone();
        new.translation_failed = shown.translation_failed;
        new.suggest_translation = shown.suggest_translation.clone();
        new.suggest_translation_name = shown.suggest_translation_name.clone();
        new.foreign_language = shown.foreign_language.clone();
        new.foreign_language_name = shown.foreign_language_name.clone();
        // (Not one its sender removed: Codex on #726.)
        if new.url_preview.is_none() && !new.preview_removed {
            new.url_preview = shown.url_preview.clone();
        }
    }
}

/// The pushed messages (each with the version the push gave it) newer
/// than any version of them taken already (pushes out of order: an older
/// one changes nothing, TASK-0849); `versions` holds the chat's taken
/// versions and gets theirs.
fn newer_versions(
    views: &[(api::messages::MessageView, Option<u64>)],
    versions: &mut HashMap<String, u64>,
) -> Vec<api::messages::MessageView> {
    let mut out = Vec::with_capacity(views.len());
    for (view, version) in views {
        if let Some(v) = version {
            if versions.get(&view.id).is_some_and(|taken| v <= taken) {
                continue;
            }
            versions.insert(view.id.clone(), *v);
        }
        out.push(view.clone());
    }
    out
}

/// Apply pushed messages to a shown timeline in place, as Teams does
/// (TASK-0849): a message not shown is added in arrival order (each came
/// whole, as a page lists it); a shown one is replaced by its pushed copy
/// (an edit, a reaction), keeping what a page's other reads added; a
/// deleted one leaves, unless `keep_deleted` (deleted here: its Undo).
/// Whether anything changed.
fn apply_pushed(
    timeline: &mut Vec<api::messages::MessageView>,
    views: &[api::messages::MessageView],
    keep_deleted: &dyn Fn(&str) -> bool,
) -> bool {
    let mut changed = false;
    for view in views {
        match timeline.iter().position(|m| m.id == view.id) {
            Some(i) if view.deleted && !keep_deleted(&view.id) => {
                timeline.remove(i);
                changed = true;
            }
            // (An older copy than the one shown, from a page read after
            // it was sent: Codex on #726.)
            Some(i)
                if view
                    .version
                    .zip(timeline[i].version)
                    .is_some_and(|(new, shown)| new < shown) => {}
            Some(i) => {
                let mut new = view.clone();
                carry_shown_state(&timeline[i], &mut new);
                timeline[i] = new;
                changed = true;
            }
            None if view.deleted => {}
            None => changed |= add_pushed(timeline, std::slice::from_ref(view)),
        }
    }
    changed
}

/// Each chat's cleared-history cutoff as its last read had it (Remove
/// chat history: messages up to it aren't shown), for what a push applies
/// in place (Codex on #726: an edit or a reaction to a removed message
/// would show it again).
fn cleared_history() -> &'static std::sync::Mutex<HashMap<String, u64>> {
    static MAP: OnceLock<std::sync::Mutex<HashMap<String, u64>>> = OnceLock::new();
    MAP.get_or_init(Default::default)
}

/// Whether message `id` comes after the cleared-history cutoff (Teams'
/// MessageIdLessThanClearHistoryTime): shown.
fn after_cleared(id: &str, cleared: Option<u64>) -> bool {
    cleared.is_none_or(|t| id.parse::<u64>().map_or(true, |id| id > t))
}

/// Each open chat's message versions applied from pushes (TASK-0849).
fn pushed_versions() -> &'static std::sync::Mutex<HashMap<String, HashMap<String, u64>>> {
    static MAP: OnceLock<std::sync::Mutex<HashMap<String, HashMap<String, u64>>>> = OnceLock::new();
    MAP.get_or_init(Default::default)
}

/// What a push says of the open chat's messages, shown in place: new
/// and changed messages ([`apply_pushed`]) and the Seen rule a read receipt
/// moved. Kept until a page asked for before the push is in ([`with_pushed`]).
/// None when the chat's timeline isn't loaded this visit (its load adds
/// them); else whether it changed and its newest ids.
fn apply_pushed_to_open(
    chat_id: &str,
    views: &[(api::messages::MessageView, Option<u64>)],
    seen: Option<Option<api::messages::SeenRule>>,
    arrived: std::time::Instant,
) -> Option<(bool, Option<(String, String)>)> {
    // (Under the timelines' lock, as a load keeps its timeline: a load
    // never keeps one without a message shown meanwhile.)
    let mut timelines = server_timelines().lock().unwrap();
    let kept = kept_pages().lock().unwrap().get(chat_id).copied();
    // (A page asked for after the push has what it said, or what came
    // after it: a later push read the chat while this one was prepared.)
    if kept.is_some_and(|asked| asked > arrived) {
        return timelines.get(chat_id).map(|t| (false, newest_ids(t)));
    }
    // (Not what history removed: a push of an edit or a reaction to it
    // would show it again; Codex on #726.)
    let cleared = cleared_history().lock().unwrap().get(chat_id).copied();
    let views: Vec<(api::messages::MessageView, Option<u64>)> = views
        .iter()
        .filter(|(v, _)| after_cleared(&v.id, cleared))
        .cloned()
        .collect();
    // (Only versions newer than any taken: an older one kept for a page
    // would win over the newer when the page comes; Codex on #726.)
    let views = newer_versions(
        &views,
        pushed_versions()
            .lock()
            .unwrap()
            .entry(chat_id.to_string())
            .or_default(),
    );
    if !views.is_empty() {
        let now = std::time::Instant::now();
        let mut map = pushed_messages().lock().unwrap();
        let list = map.entry(chat_id.to_string()).or_default();
        list.retain(|(at, _)| now.duration_since(*at) < PUSHED_KEPT_FOR);
        list.extend(views.iter().map(|v| (arrived, v.clone())));
    }
    kept?;
    let timeline = timelines.get_mut(chat_id)?;
    let here = deleted_here().lock().unwrap();
    let mut changed = apply_pushed(timeline, &views, &|id| here.contains_key(id));
    drop(here);
    // (Without a receipt in this push, the rule the last one left: a
    // message inserted after a receipt-only push gets its Seen too; Codex
    // on #726.)
    let seen = seen.or_else(|| api::messages::kept_seen_rule(chat_id));
    if let Some(rule) = seen {
        let before: Vec<bool> = timeline.iter().map(|m| m.seen).collect();
        api::messages::apply_seen(timeline, rule);
        changed |= timeline.iter().map(|m| m.seen).ne(before);
    }
    let opened_at = read_at_open()
        .lock()
        .unwrap()
        .get(chat_id)
        .copied()
        .flatten();
    api::messages::mark_first_unread(timeline, opened_at);
    Some((changed, newest_ids(timeline)))
}

/// `chat_id`'s timeline from a page asked for at `asked`, with the
/// messages pushed since ([`merge_pushed`]).
fn with_pushed(
    chat_id: &str,
    timeline: &mut Vec<api::messages::MessageView>,
    asked: std::time::Instant,
) {
    let mut map = pushed_messages().lock().unwrap();
    if let Some(list) = map.get_mut(chat_id) {
        let here = deleted_here().lock().unwrap();
        merge_pushed(timeline, list, asked, std::time::Instant::now(), &|id| {
            here.contains_key(id)
        });
        if list.is_empty() {
            map.remove(chat_id);
        }
    }
}

/// Whether messages pushed to `chat_id` still wait for a page to have them.
fn has_pushed(chat_id: &str) -> bool {
    pushed_messages().lock().unwrap().contains_key(chat_id)
}

/// When the page of each chat's kept timeline (`server_timelines`) was
/// asked for: a push that arrived before then is in it already, or was
/// deleted or hidden since. None until the chat's visit has loaded it
/// (opening a chat forgets its entry).
fn kept_pages() -> &'static std::sync::Mutex<HashMap<String, std::time::Instant>> {
    static MAP: OnceLock<std::sync::Mutex<HashMap<String, std::time::Instant>>> = OnceLock::new();
    MAP.get_or_init(Default::default)
}

/// A timeline's newest message's ids (server id, client message id): what
/// marking it read names.
fn newest_ids(timeline: &[api::messages::MessageView]) -> Option<(String, String)> {
    timeline
        .iter()
        .rev()
        .find(|m| m.kind == "message")
        .map(|m| (m.id.clone(), m.client_message_id.clone()))
}

/// `chat_id`'s kept timeline's newest message's ids ([`newest_ids`]).
fn kept_newest_ids(chat_id: &str) -> Option<(String, String)> {
    server_timelines()
        .lock()
        .unwrap()
        .get(chat_id)
        .and_then(|t| newest_ids(t))
}

/// `chat_id`'s messages as OST shows them, made from the messages a push
/// carried whole (`event_hub::WholeMessages`): parsed as a page's are, with
/// the names a page adds (forwarded messages' senders, who reacted) and
/// their pictures and the rest fetched into the cache. None when a message
/// isn't one a page would show as it came, or there is no client: the
/// chat is fetched instead.
async fn pushed_views(
    chat_id: &str,
    messages: Vec<serde_json::Value>,
) -> Option<Vec<api::messages::MessageView>> {
    use futures::StreamExt;
    let client = TeamsClient::new().await.ok()?;
    let me = client.self_mri().unwrap_or_default();
    let own_name = client.display_name().unwrap_or_default();
    let mut views = Vec::with_capacity(messages.len());
    for m in &messages {
        views.push(pushed_view(m, &me, &own_name)?);
    }
    api::messages::name_events(&client, chat_id, &mut views).await;
    futures::stream::iter(views.iter_mut())
        .for_each_concurrent(LOCALIZE_AT_ONCE, |m| localize_message(&client, m))
        .await;
    Some(views)
}

/// A pushed message as a page shows it ([`api::messages::message_view`]);
/// someone else's message deleted (which a page leaves out) as a deleted
/// stand-in that takes the shown copy away (TASK-0849).
fn pushed_view(
    m: &serde_json::Value,
    me: &str,
    own_name: &str,
) -> Option<api::messages::MessageView> {
    if let Some(v) = api::messages::message_view(m, me, own_name) {
        return Some(v);
    }
    let deleted = m.get("deletetime").is_some() || m.pointer("/properties/deletetime").is_some();
    let id = m
        .get("id")
        .and_then(|i| i.as_str())
        .filter(|i| !i.is_empty())?;
    deleted.then(|| api::messages::MessageView {
        id: id.to_string(),
        client_message_id: m["clientmessageid"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        kind: "message".into(),
        deleted: true,
        version: m.get("version").and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        }),
        ..Default::default()
    })
}

/// Keep `chat_id`'s timeline on disk as it is in memory now (messages
/// shown from a push), off the GUI thread; `owner` is the account's MRI.
fn keep_shown_on_disk(owner: String, chat_id: &str) {
    let generation = crate::timeline_cache::generation();
    let Some(newest) = server_timelines()
        .lock()
        .unwrap()
        .get(chat_id)
        .map(|t| crate::timeline_cache::kept_part(chat_id, t))
    else {
        return;
    };
    let key = chat_id.to_string();
    runtime()
        .spawn_blocking(move || crate::timeline_cache::save(generation, &key, &owner, &newest));
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod pushed_messages_tests {
    use super::*;
    use api::messages::MessageView;
    use std::time::{Duration, Instant};

    fn m(id: &str, text: &str) -> MessageView {
        MessageView {
            id: id.into(),
            client_message_id: format!("c{id}"),
            kind: "message".into(),
            sender_mri: "8:orgid:them".into(),
            text: text.into(),
            ..Default::default()
        }
    }
    fn texts(t: &[MessageView]) -> Vec<&str> {
        t.iter().map(|m| m.text.as_str()).collect()
    }

    #[test]
    fn pushed_messages_go_in_arrival_order_once() {
        let mut t = vec![m("10", "a"), m("30", "c")];
        assert!(add_pushed(&mut t, &[m("40", "d"), m("20", "b")]));
        assert_eq!(texts(&t), ["a", "b", "c", "d"]);
        // The same push again (or a page that has them): nothing changes,
        // and the copy already shown stays.
        assert!(!add_pushed(&mut t, &[m("20", "b again")]));
        assert_eq!(texts(&t), ["a", "b", "c", "d"]);
        // A retried send's second copy (same client message id) replaces
        // the first, as on a page.
        let mut again = m("50", "d resent");
        again.client_message_id = "c40".into();
        add_pushed(&mut t, &[again]);
        assert_eq!(texts(&t), ["a", "b", "c", "d resent"]);
    }

    #[test]
    fn a_page_asked_for_before_the_push_keeps_the_pushed_message() {
        let asked = Instant::now();
        let pushed_at = asked + Duration::from_millis(300);
        let now = pushed_at + Duration::from_millis(400);
        let mut pushed = vec![(pushed_at, m("40", "pushed"))];
        let mut page = vec![m("10", "a"), m("30", "c")];
        merge_pushed(&mut page, &mut pushed, asked, now, &|_| false);
        assert_eq!(texts(&page), ["a", "c", "pushed"]);
        assert_eq!(pushed.len(), 1, "kept until a page has it");
        // A page asked for later has it (edited meanwhile): its copy wins,
        // and the pushed one is forgotten.
        let mut page = vec![m("10", "a"), m("30", "c"), m("40", "edited")];
        merge_pushed(&mut page, &mut pushed, now, now, &|_| false);
        assert_eq!(texts(&page), ["a", "c", "edited"]);
        assert!(pushed.is_empty());
    }

    #[test]
    fn a_page_asked_for_after_the_push_is_right_without_it() {
        // Deleted or hidden after it was shown: the later page doesn't
        // list it, even with nothing newer on it.
        let pushed_at = Instant::now();
        let asked = pushed_at + Duration::from_millis(500);
        let mut pushed = vec![(pushed_at, m("40", "deleted since"))];
        let mut page = vec![m("10", "a"), m("30", "c")];
        merge_pushed(&mut page, &mut pushed, asked, asked, &|_| false);
        assert_eq!(texts(&page), ["a", "c"]);
        assert!(pushed.is_empty());
        // Old pushes are forgotten.
        let asked = Instant::now();
        let mut pushed = vec![(asked + Duration::from_millis(1), m("40", "old"))];
        let mut page = vec![m("10", "a")];
        merge_pushed(
            &mut page,
            &mut pushed,
            asked,
            asked + PUSHED_KEPT_FOR + Duration::from_secs(1),
            &|_| false,
        );
        assert_eq!(texts(&page), ["a"]);
        assert!(pushed.is_empty());
    }

    /// A chat message as the chat service lists it on a page and in a push
    /// (TASK-0849).
    fn listed(id: &str, html: &str, version: u64, props: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "id": id, "clientmessageid": format!("c{id}"), "version": version.to_string(),
            "messagetype": if props.get("files").is_some() { "RichText/Media_GenericFile" } else { "RichText/Html" },
            "from": "https://x/v1/users/ME/contacts/8:orgid:them", "imdisplayname": "Them",
            "content": html, "originalarrivaltime": format!("2026-12-17T15:00:{:02}.000Z", id.len() % 60),
            "conversationLink": "https://x/v1/users/ME/conversations/19:apply-test@thread.v2",
            "properties": props,
        })
    }

    /// What a chat shows of messages: a page read in full (a chat keeps no
    /// tombstone of someone else's deleted message).
    fn as_page_shows(messages: &[serde_json::Value]) -> Vec<MessageView> {
        let mut t: Vec<MessageView> = messages
            .iter()
            .filter_map(|m| api::messages::message_view(m, "8:orgid:me", "Me"))
            .collect();
        t.retain(|m| !m.deleted);
        t
    }

    /// What's shown of each message (the parts a push changes).
    fn shows(t: &[MessageView]) -> Vec<String> {
        t.iter()
            .map(|m| {
                format!(
                    "{} {:?} edited={} reactions={} files={}",
                    m.id,
                    m.text,
                    m.edited,
                    serde_json::to_string(&m.reactions).unwrap(),
                    m.files.len()
                )
            })
            .collect()
    }

    /// TASK-0849: each kind of push applied in place shows what a full
    /// read of the chat's page shows after it: an edit of an edited message,
    /// deleting a reacted message, a reaction removed, a file arriving, and
    /// pushes out of order (an older version after a newer one).
    #[test]
    fn a_push_applied_in_place_shows_what_a_page_read_would() {
        use serde_json::json;
        let like = |who: &str| json!({"emotions": [{"key": "like", "users": [{"mri": who, "time": 1797520000000u64, "value": "1797520000000"}]}]});
        let files = json!({"files": json!([{"fileName": "cmp.txt", "fileType": "txt",
            "objectUrl": "https://x.sharepoint.com/personal/a/Documents/Microsoft%20Teams%20Chat%20Files/cmp.txt",
            "fileInfo": {"shareUrl": "https://x.sharepoint.com/:t:/p/a/abc"}}]).to_string()});
        let before = [
            listed(
                "1797520000001",
                "<p>edited once</p>",
                2,
                json!({"edittime": "1797520000100"}),
            ),
            listed("1797520000002", "<p>liked</p>", 2, like("8:orgid:them")),
            listed("1797520000003", "<p>liked by me</p>", 2, like("8:orgid:me")),
        ];
        let after = [
            listed(
                "1797520000001",
                "<p>edited twice</p>",
                3,
                json!({"edittime": "1797520000200"}),
            ),
            listed(
                "1797520000002",
                "",
                3,
                json!({"deletetime": "1797520000300"}),
            ),
            listed(
                "1797520000003",
                "<p>liked by me</p>",
                3,
                json!({"emotions": [{"key": "like", "users": []}]}),
            ),
            listed("1797520000004", "<p>cmp.txt</p>", 1, files.clone()),
        ];
        let mut timeline = as_page_shows(&before);
        // (What a page's other reads added: kept across the pushes.)
        timeline[2].saved = true;
        timeline[2].seen = true;
        let views: Vec<(MessageView, Option<u64>)> = after
            .iter()
            .map(|m| {
                (
                    pushed_view(m, "8:orgid:me", "Me").unwrap(),
                    m["version"].as_str().and_then(|v| v.parse().ok()),
                )
            })
            .collect();
        let mut versions = HashMap::new();
        let taken = newer_versions(&views, &mut versions);
        assert!(apply_pushed(&mut timeline, &taken, &|_| false));
        assert_eq!(shows(&timeline), shows(&as_page_shows(&after)));
        assert!(
            timeline
                .iter()
                .any(|m| m.id == "1797520000003" && m.saved && m.seen)
        );
        // Out of order: an older version of the edit after the newer one
        // changes nothing.
        let older = listed(
            "1797520000001",
            "<p>edited once</p>",
            2,
            json!({"edittime": "1797520000100"}),
        );
        let older = (pushed_view(&older, "8:orgid:me", "Me").unwrap(), Some(2));
        assert!(newer_versions(std::slice::from_ref(&older), &mut versions).is_empty());
        assert_eq!(shows(&timeline), shows(&as_page_shows(&after)));
        // A page read after the push showed version 3; the delayed version
        // 2 isn't applied over it (Codex on #726: pages don't seed the
        // pushed versions).
        let mut paged = as_page_shows(&after);
        assert!(!apply_pushed(&mut paged, &[older.0], &|_| false));
        assert_eq!(shows(&paged), shows(&as_page_shows(&after)));
        // Your own message deleted here keeps its tombstone (its Undo).
        let mut mine = as_page_shows(&before);
        apply_pushed(&mut mine, &[views[1].0.clone()], &|id| {
            id == "1797520000002"
        });
        assert!(mine.iter().any(|m| m.id == "1797520000002" && m.deleted));
        // A load merging a pushed copy keeps what its other reads added
        // (it merges again after adding them; Codex on #726).
        let asked = Instant::now();
        let mut page = as_page_shows(&before);
        page[2].saved = true;
        let mut pushed = vec![(asked + Duration::from_millis(5), views[2].0.clone())];
        merge_pushed(
            &mut page,
            &mut pushed,
            asked,
            asked + Duration::from_millis(10),
            &|_| false,
        );
        assert!(
            page.iter()
                .any(|m| m.id == "1797520000003" && m.saved && m.reactions.is_empty())
        );
        // A pushed delete merged after a load's own filters still takes the
        // message away (Codex on #726).
        let mut page = as_page_shows(&before);
        let mut pushed = vec![(asked + Duration::from_millis(5), views[1].0.clone())];
        merge_pushed(
            &mut page,
            &mut pushed,
            asked,
            asked + Duration::from_millis(10),
            &|_| false,
        );
        assert!(!page.iter().any(|m| m.id == "1797520000002"));
    }

    #[test]
    fn a_pushed_message_after_the_read_position_gets_the_last_read_line() {
        let chat = "19:pushed-test-3@thread.v2";
        let arrived = Instant::now();
        server_timelines()
            .lock()
            .unwrap()
            .insert(chat.into(), vec![m("10", "a"), m("20", "b")]);
        read_at_open().lock().unwrap().insert(chat.into(), Some(20));
        kept_pages()
            .lock()
            .unwrap()
            .insert(chat.into(), arrived - Duration::from_millis(100));
        apply_pushed_to_open(chat, &[(m("30", "new"), None)], None, arrived);
        let t = server_timelines().lock().unwrap().remove(chat).unwrap();
        let marked: Vec<&str> = t
            .iter()
            .filter(|m| m.first_unread)
            .map(|m| m.text.as_str())
            .collect();
        assert_eq!(marked, ["new"]);
        read_at_open().lock().unwrap().remove(chat);
        pushed_messages().lock().unwrap().remove(chat);
        kept_pages().lock().unwrap().remove(chat);
    }

    /// Codex on #726: a pushed copy of a message whose preview its sender
    /// removed doesn't take the preview shown before.
    #[test]
    fn a_removed_preview_stays_removed() {
        let mut shown = m("70", "see https://x.example/");
        shown.url_preview = Some(api::url_preview::UrlPreview::default());
        let mut pushed = shown.clone();
        pushed.url_preview = None;
        pushed.preview_removed = true;
        carry_shown_state(&shown, &mut pushed);
        assert!(pushed.url_preview.is_none());
        // (A copy that just lacks the preview keeps the one shown.)
        let mut lacking = shown.clone();
        lacking.url_preview = None;
        carry_shown_state(&shown, &mut lacking);
        assert!(lacking.url_preview.is_some());
    }

    /// Codex on #726: a message inserted by a push after a receipt-only
    /// push gets the Seen rule that receipt left, though its own push has
    /// no receipt.
    #[test]
    fn a_pushed_message_after_a_receipt_gets_its_seen() {
        let chat = "19:pushed-seen-test@thread.v2";
        let (me, other) = ("8:orgid:me", "8:orgid:other");
        api::messages::keep_horizons_for_tests(
            chat,
            serde_json::json!({"consumptionhorizons": [
                {"id": me, "consumptionhorizon": "300;3;c300", "messageVisibilityTime": 1},
                {"id": other, "consumptionhorizon": "200;2;c200", "messageVisibilityTime": 1}
            ]}),
            me,
            vec![me.to_string(), other.to_string()],
        );
        let arrived = Instant::now();
        server_timelines()
            .lock()
            .unwrap()
            .insert(chat.into(), vec![m("100", "a")]);
        kept_pages()
            .lock()
            .unwrap()
            .insert(chat.into(), arrived - Duration::from_millis(100));
        let mut mine = m("180", "mine, from another device");
        mine.mine = true;
        apply_pushed_to_open(chat, &[(mine, None)], None, arrived);
        let t = server_timelines().lock().unwrap().remove(chat).unwrap();
        assert!(
            t.iter().any(|m| m.id == "180" && m.seen),
            "{:?}",
            t.iter().map(|m| (&m.id, m.seen)).collect::<Vec<_>>()
        );
        pushed_messages().lock().unwrap().remove(chat);
        pushed_versions().lock().unwrap().remove(chat);
        kept_pages().lock().unwrap().remove(chat);
    }

    #[test]
    fn a_push_doesnt_bring_back_removed_history() {
        // History removed up to 20: an edit or a reaction pushed for an
        // older message isn't shown (nor kept for the next page); a newer
        // one is.
        let chat = "19:pushed-test-cleared@thread.v2";
        let arrived = Instant::now();
        server_timelines()
            .lock()
            .unwrap()
            .insert(chat.into(), vec![m("30", "kept")]);
        kept_pages()
            .lock()
            .unwrap()
            .insert(chat.into(), arrived - Duration::from_millis(100));
        cleared_history().lock().unwrap().insert(chat.into(), 20);
        assert_eq!(
            apply_pushed_to_open(
                chat,
                &[(m("10", "removed, edited"), Some(2))],
                None,
                arrived
            ),
            Some((false, Some(("30".to_string(), "c30".to_string()))))
        );
        assert!(!has_pushed(chat));
        apply_pushed_to_open(chat, &[(m("40", "new"), None)], None, arrived);
        let t = server_timelines().lock().unwrap().remove(chat).unwrap();
        assert_eq!(texts(&t), ["kept", "new"]);
        assert!(!after_cleared("20", Some(20)) && after_cleared("21", Some(20)));
        assert!(after_cleared("5", None));
        cleared_history().lock().unwrap().remove(chat);
        pushed_messages().lock().unwrap().remove(chat);
        pushed_versions().lock().unwrap().remove(chat);
        kept_pages().lock().unwrap().remove(chat);
    }

    #[test]
    fn not_shown_over_a_timeline_from_a_later_page() {
        // A later push (a delete) fetched the chat while this one's
        // pictures loaded: the page asked for after it is right.
        let chat = "19:pushed-test-2@thread.v2";
        let arrived = Instant::now();
        server_timelines()
            .lock()
            .unwrap()
            .insert(chat.into(), vec![m("10", "a")]);
        kept_pages()
            .lock()
            .unwrap()
            .insert(chat.into(), arrived + Duration::from_millis(200));
        assert_eq!(
            apply_pushed_to_open(chat, &[(m("40", "deleted since"), None)], None, arrived),
            Some((false, Some(("10".to_string(), "c10".to_string()))))
        );
        let t = server_timelines().lock().unwrap().remove(chat).unwrap();
        assert_eq!(texts(&t), ["a"]);
        assert!(!has_pushed(chat));
        kept_pages().lock().unwrap().remove(chat);
    }

    #[test]
    fn shown_only_in_a_loaded_timeline_and_kept_for_its_next_page() {
        let chat = "19:pushed-test-1@thread.v2";
        let asked = Instant::now();
        let arrived = asked + Duration::from_millis(100);
        // Not loaded yet: not shown, but its first page (asked for before
        // the push) adds it.
        assert_eq!(
            apply_pushed_to_open(chat, &[(m("40", "pushed"), None)], None, arrived),
            None
        );
        assert!(has_pushed(chat));
        let mut page = vec![m("10", "a")];
        with_pushed(chat, &mut page, asked);
        assert_eq!(texts(&page), ["a", "pushed"]);
        // Kept from an earlier visit, not loaded yet in this one: not
        // shown (its load adds it).
        server_timelines()
            .lock()
            .unwrap()
            .insert(chat.into(), vec![m("10", "a")]);
        assert_eq!(
            apply_pushed_to_open(chat, &[(m("45", "later"), None)], None, arrived),
            None
        );
        // Loaded in this visit: shown, with its newest ids for the read mark.
        kept_pages().lock().unwrap().insert(chat.into(), asked);
        assert_eq!(
            apply_pushed_to_open(chat, &[(m("50", "next"), None)], None, arrived),
            Some((true, Some(("50".to_string(), "c50".to_string()))))
        );
        let t = server_timelines().lock().unwrap().remove(chat).unwrap();
        assert_eq!(texts(&t), ["a", "next"]);
        // A page asked for before them that has them too: kept (a change
        // pushed after a page was asked for is newer than its copy,
        // TASK-0849), their copies shown.
        let mut page = vec![
            m("10", "a"),
            m("40", "pushed, page copy"),
            m("45", "later"),
            m("50", "next"),
        ];
        with_pushed(chat, &mut page, asked);
        assert_eq!(texts(&page), ["a", "pushed", "later", "next"]);
        assert!(has_pushed(chat));
        // A page asked for after them forgets them.
        let mut page = vec![
            m("10", "a"),
            m("40", "pushed"),
            m("45", "later"),
            m("50", "next"),
        ];
        with_pushed(chat, &mut page, arrived + Duration::from_millis(1));
        assert!(!has_pushed(chat));
        kept_pages().lock().unwrap().remove(chat);
    }
}

/// The chats' pinned banners (`pinned_json`), by chat: a late load of the
/// chat left before can't replace the open chat's banner before its own
/// load shows it (review H7b).
fn pinned_banner() -> &'static std::sync::Mutex<HashMap<String, serde_json::Value>> {
    static P: OnceLock<std::sync::Mutex<HashMap<String, serde_json::Value>>> = OnceLock::new();
    P.get_or_init(Default::default)
}

/// The most chats' banners kept (each is replaced on the chat's next load).
const PINNED_BANNERS_KEPT: usize = 64;

/// Keep `chat`'s pinned banner (null: none).
fn set_pinned_banner(chat: &str, banner: serde_json::Value) {
    let mut m = pinned_banner().lock().unwrap();
    if m.len() >= PINNED_BANNERS_KEPT && !m.contains_key(chat) {
        m.clear();
    }
    m.insert(chat.to_string(), banner);
}

/// `chat`'s pinned banner as `pinned_json` ("" for none).
fn pinned_banner_json(chat: &str) -> String {
    match pinned_banner().lock().unwrap().get(chat) {
        // As the chat's meeting allows (TASK-0642).
        Some(b) if !b.is_null() => identity_mask::scrub_chat_json(chat, &b.to_string()),
        _ => String::new(),
    }
}

/// How many pins In this chat's Pinned shows (Teams: the newest 10).
const PINNED_SHOWN: usize = 10;

/// The open chat's pinned message ids, newest first.
fn pinned_order() -> &'static std::sync::Mutex<(String, Vec<String>)> {
    static P: OnceLock<std::sync::Mutex<(String, Vec<String>)>> = OnceLock::new();
    P.get_or_init(Default::default)
}

/// On-demand translations by (chat, message): the translation and whether
/// it is shown (Teams caches it; See original only hides it).
type Translated = HashMap<(String, String), (api::msgactions::Translation, bool)>;
fn translations() -> &'static std::sync::Mutex<Translated> {
    static T: OnceLock<std::sync::Mutex<Translated>> = OnceLock::new();
    T.get_or_init(Default::default)
}

/// Show shown translations in a timeline, with Teams' automatic
/// translation: "Translate | Never translate …" on messages in other
/// languages (Ask me before translating), or the translation itself
/// (Auto-translate all messages), from your translation settings.
fn apply_translations(chat_id: &str, timeline: &mut [api::messages::MessageView]) {
    use api::translation::{auto_translate, source_language, suggest};
    let settings = translation_settings();
    let tuner = translation_tuner();
    let mut wanted = Vec::new();
    let t = translations().lock().unwrap();
    let auto = auto_translated().lock().unwrap();
    for m in timeline.iter_mut() {
        let key = (chat_id.to_string(), m.id.clone());
        let entry = t.get(&key);
        match entry {
            Some((tr, true)) if tr.status == "Done" => {
                m.html = api::messages::sanitize_html(&tr.content);
                m.text = api::strip_html(&tr.content).trim().to_string();
                m.translated = true;
                m.translated_from = tr.detected_language.clone();
            }
            Some((_, true)) => m.translation_failed = true,
            _ => {}
        }
        // Not your own messages, and not one being sent.
        if m.mine || m.language_stamp.is_empty() {
            continue;
        }
        let source = source_language(&m.language_stamp, &settings.target, &tuner);
        if let Some(code) = api::translation::foreign_language(&settings, source.as_ref()) {
            m.foreign_language_name = translation_language_name(&code);
            m.foreign_language = code;
        }
        let original_of_auto = auto.contains(&key) && matches!(entry, Some((_, false)));
        if entry.is_none() && auto_translate(&settings, source.as_ref()) {
            wanted.push(m.id.clone());
        } else if !m.translated && suggest(&settings, source.as_ref(), original_of_auto) {
            let code = source.map(|s| s.code).unwrap_or_default();
            m.suggest_translation_name = translation_language_name(&code);
            m.suggest_translation = code;
        }
    }
    drop((t, auto));
    if !wanted.is_empty() {
        auto_translate_messages(chat_id, wanted, settings);
    }
}

/// Teams' Editor session (started on first use).
fn editor() -> &'static api::editor::Editor {
    static E: OnceLock<api::editor::Editor> = OnceLock::new();
    E.get_or_init(|| {
        api::editor::Editor::start(runtime().handle(), &app_locale().to_lowercase(), |e| {
            let Some(qt) = QT_THREAD.get() else { return };
            match e {
                api::editor::Event::Critiques { doc, critiques } => {
                    let json = serde_json::to_string(&critiques).unwrap_or_else(|_| "[]".into());
                    let _ = qt.queue(move |_| {
                        chat::editor_critiques(
                            QString::from(doc.as_str()),
                            QString::from(json.as_str()),
                        )
                    });
                }
                api::editor::Event::Settings(s) => {
                    for l in &s.languages {
                        load_editor_categories(l);
                    }
                    *proofing_settings().lock().unwrap() = Some(s);
                    apply_editor_overrides();
                    SETTINGS_BACKEND.queue(|s| s.editor_settings_changed());
                }
            }
        })
    })
}

/// How deep a folder upload goes (folders in folders): deeper is refused
/// rather than walked without end.
const MAX_UPLOAD_DEPTH: usize = 32;

/// What a folder upload takes from `dir`: its files and folders, sorted,
/// as (path, is a folder). Symbolic links are skipped: they could lead out
/// of the folder chosen (or around in a circle).
fn upload_entries(dir: &std::path::Path) -> std::io::Result<Vec<(std::path::PathBuf, bool)>> {
    let mut entries: Vec<(std::path::PathBuf, bool)> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let t = e.file_type().ok()?;
            (!t.is_symlink() && (t.is_dir() || t.is_file())).then(|| (e.path(), t.is_dir()))
        })
        .collect();
    entries.sort();
    Ok(entries)
}

/// Upload a local folder and what is in it into a OneDrive folder (the
/// picker's Upload ▸ Folder); the files uploaded.
fn upload_tree<'a>(
    client: &'a TeamsClient,
    drive_id: &'a str,
    parent_id: &'a str,
    dir: &'a std::path::Path,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<usize>> + Send + 'a>> {
    Box::pin(async move {
        let done = std::sync::atomic::AtomicU64::new(0);
        upload_tree_at(client, drive_id, parent_id, dir, 0, &|_| {}, &done).await
    })
}

/// [`upload_tree`], telling `sent` the bytes of the tree sent so far.
fn upload_tree_with<'a>(
    client: &'a TeamsClient,
    drive_id: &'a str,
    parent_id: &'a str,
    dir: &'a std::path::Path,
    sent: &'a (dyn Fn(u64) + Send + Sync),
) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<usize>> + Send + 'a>> {
    Box::pin(async move {
        let done = std::sync::atomic::AtomicU64::new(0);
        upload_tree_at(client, drive_id, parent_id, dir, 0, sent, &done).await
    })
}

/// [`upload_tree`] `depth` folders down; `done` counts the tree's bytes
/// sent, which `sent` is told as each file goes.
fn upload_tree_at<'a>(
    client: &'a TeamsClient,
    drive_id: &'a str,
    parent_id: &'a str,
    dir: &'a std::path::Path,
    depth: usize,
    sent: &'a (dyn Fn(u64) + Send + Sync),
    done: &'a std::sync::atomic::AtomicU64,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<usize>> + Send + 'a>> {
    Box::pin(async move {
        anyhow::ensure!(
            depth < MAX_UPLOAD_DEPTH,
            "The folder has folders more than {MAX_UPLOAD_DEPTH} deep"
        );
        let name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Folder")
            .to_string();
        let folder = api::drive::new_folder(client, drive_id, parent_id, &name).await?;
        let drive = if folder.drive_id.is_empty() {
            drive_id.to_string()
        } else {
            folder.drive_id.clone()
        };
        let mut n = 0;
        for (p, is_dir) in upload_entries(dir)? {
            if is_dir {
                n += upload_tree_at(client, &drive, &folder.id, &p, depth + 1, sent, done).await?;
            } else {
                use std::sync::atomic::Ordering::Relaxed;
                let base = done.load(Relaxed);
                let file_sent = |b: u64| sent(base + b);
                api::drive::upload_with(client, &drive, &folder.id, &p, &file_sent).await?;
                done.store(
                    base + std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0),
                    Relaxed,
                );
                sent(done.load(Relaxed));
                n += 1;
            }
        }
        Ok(n)
    })
}

/// Teams' Write with Copilot session (its own AugLoop socket, opened on
/// the first rewrite).
fn compose_copilot() -> &'static api::compose_copilot::Copilot {
    static C: OnceLock<api::compose_copilot::Copilot> = OnceLock::new();
    C.get_or_init(|| {
        let flights = api::ecs::setting("augloop", "runtimeFlights").map(|r| {
            let x =
                api::ecs::setting("augloop", "experimentationRuntimeFlights").unwrap_or_default();
            api::compose_copilot::flights(
                &serde_json::json!({"runtimeFlights": r, "experimentationRuntimeFlights": x}),
            )
        });
        let flights =
            flights.unwrap_or_else(|| api::compose_copilot::flights(&serde_json::json!({})));
        api::compose_copilot::Copilot::start(
            runtime().handle(),
            &app_locale().to_lowercase(),
            flights,
            |e| {
                let Some(qt) = QT_THREAD.get() else { return };
                let (request, html, done, error) = match e {
                    api::compose_copilot::Event::Partial { request, html } => {
                        (request, html, false, String::new())
                    }
                    api::compose_copilot::Event::Done { request, html } => {
                        (request, html, true, String::new())
                    }
                    api::compose_copilot::Event::Failed { request, error } => {
                        (request, String::new(), true, error)
                    }
                };
                let text = api::compose_copilot::streaming_text(&html);
                let _ = qt.queue(move |_| {
                    chat::compose_copilot_update(
                        QString::from(request.as_str()),
                        QString::from(html.as_str()),
                        QString::from(text.as_str()),
                        done,
                        QString::from(error.as_str()),
                    )
                });
            },
        )
    })
}

/// The signed-in user's tenant (for Copilot's request context).
static TENANT_ID: OnceLock<String> = OnceLock::new();

/// Whether Teams offers Write with Copilot: Teams' rule (module 319919,
/// ComposeChat / ComposeChannels*) is the compose Copilot setting with
/// AugLoop on, for a user whose licence details say Copilot.
/// A ringtone choice from Settings ▸ Calls: a name (your own calls) or
/// {type: Regular|CallGroup|Delegate, name}.
fn ringtone_choice(v: &serde_json::Value) -> (String, String) {
    match v {
        serde_json::Value::String(n) => ("Regular".into(), n.clone()),
        _ => (
            v["type"].as_str().unwrap_or("Regular").into(),
            v["name"].as_str().unwrap_or("Ring").into(),
        ),
    }
}

/// A Call handling and forwarding change ({op, targetType, target,
/// seconds}) applied to the current callRedirectionSettings as Teams does.
fn forwarding_change(
    cur: &serde_json::Value,
    v: &serde_json::Value,
    voicemail_allowed: bool,
) -> serde_json::Value {
    use api::call_forwarding as cf;
    let t = v["targetType"].as_str();
    let target = v["target"].as_str().filter(|s| !s.is_empty());
    let secs = v["seconds"].as_u64().unwrap_or(20);
    match v["op"].as_str().unwrap_or_default() {
        "forwardAll" => cf::forward_all(cur, t.unwrap_or("Voicemail"), voicemail_allowed, target),
        "forwardAllOff" => cf::forward_all_off(cur, voicemail_allowed),
        "alsoRing" => cf::also_ring(cur, t, voicemail_allowed, target),
        "unanswered" => cf::unanswered(cur, t, voicemail_allowed, target),
        "unansweredDelay" => cf::unanswered_delay(cur, secs),
        "alsoRingDelay" => cf::also_ring_delay(cur, secs),
        _ => cf::normalized(cur),
    }
}

/// Starts OST for another account's profile ("" = the first account), as
/// a plain launch: a running window of that account comes forward (its
/// instance socket), else it starts, signing in first if it must.
fn launch_profile(profile: &str) {
    launch_profile_with(profile, None)
}

/// [`launch_profile`], opening a Teams link once signed in.
fn launch_profile_with(profile: &str, link: Option<&str>) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut cmd = std::process::Command::new(exe);
    if let Some(l) = link {
        cmd.arg(l);
    }
    // (the test harness's command file is this window's, not the other's)
    cmd.env_remove("OST_ACCOUNTS_CMD");
    // An isolated harness run's folder is this window's too: the other
    // window gets one of its own (TASK-1047).
    #[cfg(feature = "test-harness")]
    crate::harness_config::child_env(&mut cmd, crate::harness_config::own_path("").is_some());
    if profile.is_empty() {
        cmd.env_remove("OST_PROFILE");
    } else {
        cmd.env("OST_PROFILE", profile);
    }
    if let Err(e) = spawn_reaped(cmd) {
        tracing::warn!("couldn't start the other account: {e}");
    }
}

/// Calls › Call group's changes (api::call_forwarding's call_group_*):
/// {op: add|remove|order|move, member, order, to}.
fn call_group_change(cur: &serde_json::Value, v: &serde_json::Value) -> Option<serde_json::Value> {
    use api::call_forwarding as cf;
    let member = v["member"].as_str().unwrap_or_default();
    match v["op"].as_str().unwrap_or_default() {
        "add" => cf::call_group_add(cur, member),
        "remove" => Some(cf::call_group_remove(cur, member)),
        "order" => Some(cf::call_group_order(
            cur,
            v["order"].as_str().unwrap_or("simultaneous"),
        )),
        "move" => Some(cf::call_group_move(
            cur,
            member,
            v["to"].as_u64().unwrap_or(0) as usize,
        )),
        _ => None,
    }
}

/// Manage delegates' changes shown at once (the voice admin settings'
/// delegationSettings shape).
fn delegation_change(cur: &serde_json::Value, v: &serde_json::Value) -> serde_json::Value {
    use api::call_delegation as cd;
    let mut d = if cur.is_object() {
        cur.clone()
    } else {
        json!({})
    };
    let mut list = cd::delegates_of(&json!({ "delegationSettings": d }));
    let mri = v["mri"].as_str().unwrap_or_default();
    match v["op"].as_str().unwrap_or_default() {
        "add" if !list.iter().any(|x| x["userMri"].as_str() == Some(mri)) => {
            list.push(cd::add_body(mri, ""))
        }
        "remove" => list.retain(|x| x["userMri"].as_str() != Some(mri)),
        "action" => {
            for x in list
                .iter_mut()
                .filter(|x| x["userMri"].as_str() == Some(mri))
            {
                let body = cd::edit_body(
                    &x["allowedActions"],
                    v["action"].as_str().unwrap_or_default(),
                    v["on"].as_bool().unwrap_or(false),
                );
                x["allowedActions"] = body["allowedActions"].clone();
            }
        }
        "tone" => d["playWarningTone"] = json!(v["on"].as_bool().unwrap_or(false)),
        _ => {}
    }
    d["userDelegates"]["delegates"] = json!(list);
    d
}

pub fn compose_copilot_state(license: Option<&serde_json::Value>) -> serde_json::Value {
    // Copilot turned off by the organization's policy: none of it shows
    // (each flag below is off).
    if !teams_cli::policy::current().copilot_allowed() {
        return serde_json::json!({ "allowed": false, "proofread": false, "meeting": false, "rename": false,
            "licensed": false, "deleteHistory": false, "search": false, "chatList": false,
            "settingsToggle": false, "chat": false, "channel": false, "managed": true });
    }
    let on = |ns: &str, key: &str, dflt: bool| {
        api::ecs::setting(ns, key)
            .and_then(|v| v.as_bool())
            .unwrap_or(dflt)
    };
    let licensed = license
        .and_then(|l| l["isCopilot"].as_bool())
        .unwrap_or(false);
    let allowed = licensed
        && on("compose", "enableComposeCopilot", false)
        && on("augloop", "enableAugLoopService", false);
    // Copilot in meetings (Teams' MeetingCollabButton: Calling's
    // enableMeetingCollab with the licence check, useAIFeatureLicense).
    let meeting = licensed && on("calling", "enableMeetingCollab", true);
    // OneDrive's Suggested names in Rename ask the same Copilot licence.
    // Copilot elsewhere (TASK-0165, Teams 26304): Privacy's "Delete Copilot
    // activity history" card (messaging.enableCopilotDeleteHistorySetting
    // and the licence), the search box's "Search or ask Copilot" with its
    // "Ask Copilot about …" suggestion (autosuggest.
    // enableSerpCatalystEntrySuggestion and the licence), and the chat
    // list's Copilot (chatList.enableBizChatMetaOSChatListEntryPoint, the
    // user's shouldShowMetaOSCopilotApp, the app installed) with its
    // Settings switch (messaging.enableMetaOSCopilotToggleInSettings).
    let text = |ns: &str, key: &str, dflt: &str| {
        api::ecs::setting(ns, key)
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| dflt.to_string())
    };
    let channel = if licensed {
        on("copilot", "enableBizChatCopilotInChannelLicensed", true)
    } else {
        on("copilot", "enableBizChatCopilotInChannelUnlicensed", false)
    };
    serde_json::json!({
        "allowed": allowed, "proofread": allowed && on("compose", "enableComposeRewriteProofread", false), "meeting": meeting, "rename": licensed,
        "licensed": licensed,
        "deleteHistory": licensed && on("messaging", "enableCopilotDeleteHistorySetting", true),
        "deleteHistoryUrl": text("messaging", "copilotDeleteHistorySettingDeleteHistoryUrl", "https://myaccount.microsoft.com/settingsandprivacy/privacy"),
        "deleteHistoryLearnUrl": text("messaging", "copilotDeleteHistorySettingLearnMoreUrl", "https://go.microsoft.com/fwlink/p/?linkid=2250168"),
        "search": licensed && on("autosuggest", "enableSerpCatalystEntrySuggestion", false),
        "chatList": (on("chatList", "enableBizChatMetaOSChatListEntryPoint", true) || on("simpleCollab", "enableBizChatMetaOSSimpleCollabEntryPoint", true)),
        "settingsToggle": licensed && on("messaging", "enableMetaOSCopilotToggleInSettings", true),
        // Open Copilot in chat and channel-thread headers (TASK-0260,
        // Teams' copilotExperience for CopilotFromChatHeader,
        // CopilotFromChannelsL2Header and CopilotFromMeetingChatHeader,
        // module 63020): the Microsoft 365 Copilot app ("bizChat") for a
        // licensed user where the licensed flag is on, for others where the
        // unlicensed one is (off on this tenant, so no button).
        "chat": if licensed { on("copilot", "enableBizChatCopilotInChatLicensed", true) } else { on("copilot", "enableBizChatCopilotInChatUnlicensed", false) },
        "channel": channel,
        // A post's view (Teams' channel L2 header: See details, Followed
        // threads, Open conversation in new window; TASK-0263) also asks
        // channels.enableChannelCopilotInL2Header.
        "channelPost": channel && on("channels", "enableChannelCopilotInL2Header", true),
        "meetingChat": if licensed { on("meetingCollaboration", "enableBizChatCopilotForMeetingChat", true) } else { on("meetingCollaboration", "enableBizChatCopilotForMeetingUnlicensed", false) },
    })
}

/// Editor's options by language, as its service lists them.
fn editor_categories() -> &'static std::sync::Mutex<HashMap<String, Vec<api::editor::Category>>> {
    static C: OnceLock<std::sync::Mutex<HashMap<String, Vec<api::editor::Category>>>> =
        OnceLock::new();
    C.get_or_init(Default::default)
}

fn load_editor_categories(lang: &str) {
    static LOADING: OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    if !LOADING
        .get_or_init(Default::default)
        .lock()
        .unwrap()
        .insert(lang.to_string())
    {
        return;
    }
    let lang = lang.to_string();
    runtime().spawn(async move {
        match api::editor::categories(&teams_cli::auth::token_hosts::http_client(), &lang).await {
            Ok(c) => {
                editor_categories().lock().unwrap().insert(lang, c);
                apply_editor_overrides();
                SETTINGS_BACKEND.queue(|s| s.editor_settings_changed());
            }
            Err(e) => {
                tracing::warn!("Editor options for {lang}: {}", short_error(&e));
                LOADING.get().unwrap().lock().unwrap().remove(&lang);
            }
        }
    });
}

/// Your Editor options, kept on this device as Teams keeps its editorSdk
/// client preferences: editorCritiques {language: {id: "0"|"1"}} and
/// editorAutoCorrect [languages] (unset: your first language).
fn editor_critique_values(map: &serde_json::Map<String, serde_json::Value>) -> serde_json::Value {
    map.get("editorCritiques")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

fn editor_autocorrect_languages(
    map: &serde_json::Map<String, serde_json::Value>,
    languages: &[String],
) -> Vec<String> {
    map.get("editorAutoCorrect")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_else(|| languages.first().cloned().into_iter().collect())
}

/// Tell the Editor session your options that differ from Editor's defaults
/// (Teams' OverriddenCritiqueTypeOptions), for your languages.
fn apply_editor_overrides() {
    let map = load_settings();
    let values = editor_critique_values(&map);
    let languages = proofing_settings()
        .lock()
        .unwrap()
        .as_ref()
        .map(|s| s.languages.clone())
        .unwrap_or_default();
    let cats = editor_categories().lock().unwrap();
    let mut overrides = Vec::new();
    for lang in &languages {
        let Some(list) = cats.get(lang) else { continue };
        for c in list.iter().filter(|c| c.priority <= 0) {
            let entries = std::iter::once((c.id.clone(), c.name.clone(), 1)).chain(
                c.critiques
                    .iter()
                    .filter(|t| t.priority <= 0)
                    .map(|t| (t.id.clone(), t.name.clone(), t.default)),
            );
            for (id, name, default) in entries {
                if let Some(v) = values[lang][&id].as_str()
                    && v.parse::<i64>().ok() != Some(default)
                {
                    overrides.push(
                        serde_json::json!({"id": id, "value": v, "languageId": lang, "name": name}),
                    );
                }
            }
        }
    }
    drop(cats);
    editor().set_overrides(overrides);
}

/// Your proofing settings as AugLoop last sent them.
fn proofing_settings() -> &'static std::sync::Mutex<Option<api::editor::ProofingSettings>> {
    static S: OnceLock<std::sync::Mutex<Option<api::editor::ProofingSettings>>> = OnceLock::new();
    S.get_or_init(Default::default)
}

/// Teams' "Save and restart": main.rs starts OST again after it quits.
static RESTART: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Remove this profile (its config folder, web storage and state files)
/// once the app has quit: its account signed out, or was never added.
static REMOVE_PROFILE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// When an app definition last failed to load: its "ready" signal makes
/// the page ask again, so a failure waits a minute before the next try (and
/// "ready" comes again then, so the page does try).
struct AppLoadBackoff(std::sync::Mutex<Option<std::time::Instant>>);

impl AppLoadBackoff {
    /// How long a failed load waits before the next try.
    const WAIT: std::time::Duration = std::time::Duration::from_secs(60);
    const fn new() -> Self {
        Self(std::sync::Mutex::new(None))
    }
    fn may_retry(&self) -> bool {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_none_or(|t| t.elapsed() >= Self::WAIT)
    }
    fn note_failure(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::time::Instant::now());
    }
}

/// Teams on the web for personal use ("Open Teams on the web").
const TEAMS_PERSONAL_WEB: &str = "https://teams.live.com/v2/";
/// The desktop's own settings page for Teams' "Manage Windows settings"
/// links: date and time ("timezone"), region and language ("region") or
/// notifications ("notifications", its Do not disturb), and for Teams'
/// "Open privacy settings" the apps' camera access ("camera"),
/// in KDE Plasma or GNOME; None elsewhere (the link is then not shown).
fn os_settings_command(kind: &str) -> Option<(&'static str, Vec<&'static str>)> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let on_path = |p: &str| {
        std::env::var_os("PATH")
            .is_some_and(|path| std::env::split_paths(&path).any(|d| d.join(p).is_file()))
    };
    os_settings_command_in(kind, &desktop, on_path, plasma_module_installed)
}

/// Whether a System Settings module that isn't part of every Plasma is
/// installed: its .desktop file.
fn plasma_module_installed(m: &str) -> bool {
    let dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    std::env::split_paths(&dirs).any(|d| {
        d.join("applications")
            .join(format!("{m}.desktop"))
            .is_file()
    })
}

/// [`os_settings_command`] for `desktop` (XDG_CURRENT_DESKTOP), with the
/// programs `on_path` and the Plasma modules `has_module` says are there.
fn os_settings_command_in(
    kind: &str,
    desktop: &str,
    on_path: impl Fn(&str) -> bool,
    has_module: impl Fn(&str) -> bool,
) -> Option<(&'static str, Vec<&'static str>)> {
    let desktop = desktop.to_uppercase();
    if desktop.contains("KDE") && on_path("systemsettings") {
        let module = match kind {
            "timezone" => "kcm_clock",
            "region" => "kcm_regionandlang",
            "notifications" => "kcm_notifications",
            // Application Permissions (Plasma's flatpak-kcm, not always
            // installed).
            "camera" if has_module("kcm_app-permissions") => "kcm_app-permissions",
            _ => return None,
        };
        return Some(("systemsettings", vec![module]));
    }
    if desktop.contains("GNOME") && on_path("gnome-control-center") {
        let panel = match kind {
            "timezone" => vec!["datetime"],
            "region" => vec!["region"],
            "notifications" => vec!["notifications"],
            // Privacy & Security ▸ Cameras (GNOME 46 on).
            "camera" => vec!["privacy", "camera"],
            _ => return None,
        };
        return Some(("gnome-control-center", panel));
    }
    None
}

/// Where the desktop's settings let OST use the camera again once its
/// privacy settings block it, as the desktop names it: KDE Plasma's and
/// GNOME's (by XDG_CURRENT_DESKTOP); None on a desktop OST doesn't know,
/// and on a Plasma without Application Permissions (`kde_page`: flatpak-kcm
/// isn't always installed; seen on linuxlt's Kubuntu 26.04).
fn camera_privacy_place(desktop: &str, kde_page: bool) -> Option<&'static str> {
    let desktop = desktop.to_uppercase();
    if desktop.contains("KDE") {
        kde_page.then_some("System Settings ▸ Application Permissions")
    } else if desktop.contains("GNOME") {
        Some("Settings ▸ Privacy & Security ▸ Cameras")
    } else {
        None
    }
}

/// Teams' "Allow Teams to access your camera. Go to your privacy settings
/// to allow it." while the desktop's privacy settings block the camera
/// (the Camera portal refused OST), naming where on KDE Plasma and GNOME;
/// "" while they don't.
pub(crate) fn camera_blocked_text() -> String {
    if !teams_cli::calling::camera_pw::blocked() {
        return String::new();
    }
    camera_blocked_message()
}

/// [`camera_blocked_text`]'s text on this desktop, blocked or not.
pub(crate) fn camera_blocked_message() -> String {
    camera_blocked_text_for(&this_desktop(), camera_page_here(), false)
}

/// The text of Teams' permission coachmark under its title ("Allow Teams
/// to access your camera"), as [`camera_blocked_text`] names the page;
/// "" while the camera isn't blocked.
pub(crate) fn camera_blocked_detail() -> String {
    if !teams_cli::calling::camera_pw::blocked() {
        return String::new();
    }
    camera_blocked_text_for(&this_desktop(), camera_page_here(), true)
}

fn this_desktop() -> String {
    std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default()
}

/// Whether Plasma's Application Permissions page is there. (In the Flatpak
/// the host's modules can't be seen: it is named, as KDE's Flatpak support
/// brings it.)
fn camera_page_here() -> bool {
    std::path::Path::new("/.flatpak-info").exists()
        || plasma_module_installed("kcm_app-permissions")
}

/// The blocked camera's text: Teams' camera toggle tooltip ("Allow Teams
/// to access your camera. Go to your privacy settings to allow it."), or
/// with `detail` its coachmark's text ("Teams needs permission to access
/// your device. Go to your privacy settings to allow it", without its
/// "then close this window and join again": OST asks again by itself).
fn camera_blocked_text_for(desktop: &str, kde_page: bool, detail: bool) -> String {
    match (camera_privacy_place(desktop, kde_page), detail) {
        (Some(place), false) => teams_cli::i18n::fill(
            &tr("Allow OST to access your camera. Go to %1 to allow it."),
            &[place],
        ),
        (None, false) => {
            tr("Allow OST to access your camera. Go to your privacy settings to allow it.")
        }
        (Some(place), true) => teams_cli::i18n::fill(
            &tr("OST needs permission to access your device. Go to %1 to allow it."),
            &[place],
        ),
        (None, true) => tr(
            "OST needs permission to access your device. Go to your privacy settings to allow it.",
        ),
    }
}

/// Settings ▸ Privacy ▸ "Turn off my camera and mic when my screen locks"
/// (Teams' clientPreferences lockScreenInCall.turnOffMediaOnDeviceLock,
/// kept on this device), as it was when OST started.
static LOCK_MEDIA_OFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The current call rang here first (for the Bluetooth headset: Teams
/// reports an answered call accepted as it connects).
static HFP_INCOMING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The screen locked or unlocked. With the setting on, locking during a
/// call turns off your camera, mic and screen sharing, as Teams does.
pub fn machine_lock_changed(locked: bool) {
    if !locked || !LOCK_MEDIA_OFF.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    CALL.queue(|mut this| {
        if this.call_state().to_string() != "connected" {
            return;
        }
        tracing::info!("screen locked in a call: camera, mic and sharing off");
        if *this.call_sharing() {
            this.as_mut().toggle_share();
        }
        if *this.call_camera_on() {
            this.as_mut().toggle_camera();
        }
        if !*this.call_muted() {
            this.as_mut().toggle_mute();
        }
    });
}

/// Where feedback reports are put together: this profile's own
/// `feedback` folder, owner-only and never through a link, gone at
/// sign-out (TASK-0996; ~/.cache/ost/feedback before). None when it can't
/// be made so: then no report folder is made at all.
fn feedback_base() -> Option<std::path::PathBuf> {
    teams_cli::private_fs::account_dir("feedback")
        .inspect_err(|e| tracing::warn!("no folder for feedback reports: {e}"))
        .ok()
}

/// `dir` is a report folder OST made: directly in [`feedback_base`], named
/// by no `..`.
fn is_feedback_dir(dir: &std::path::Path) -> bool {
    feedback_base().is_some_and(|base| {
        dir.parent() == Some(base.as_path())
            && dir.file_name().is_some_and(|n| n != ".." && n != ".")
    })
}

/// OST's own cache folder ($XDG_CACHE_HOME/ost): feedback reports, files
/// opened in their app, meeting attachments, the third-party notices.
fn ost_cache_dir() -> std::path::PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir)
        .join("ost")
}

/// The folders `open_local_path` opens files in: the ones OST saves into
/// (its cache, the download folder from Settings, and the desktop's
/// Downloads folder, where printed pages go). Anything else is refused, so
/// a path that came from a server can't open arbitrary local files.
fn local_open_roots() -> Vec<std::path::PathBuf> {
    let mut roots = vec![ost_cache_dir()];
    roots.extend(download_dir());
    if let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| home.join(".config"));
        if let Ok(text) = std::fs::read_to_string(config.join("user-dirs.dirs")) {
            roots.extend(crate::link_gate::xdg_download_dir(&text, &home));
        }
    }
    roots
}

/// A new report's folder (its screenshots and details), owner-only, never
/// through a link. None when it can't be made.
fn new_feedback_dir() -> Option<std::path::PathBuf> {
    let base = feedback_base()?;
    let name = teams_cli::clock::format(&teams_cli::clock::local_now(), "%Y-%m-%d %H-%M-%S");
    teams_cli::private_fs::private_dirs_below(&base, &[name.as_str()])
        .inspect_err(|e| tracing::warn!("no folder for the report: {e}"))
        .ok()
}

/// The report's details for the reporter to review and attach.
fn save_feedback_details(dir: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    // Never through a symlink already in its place.
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(dir.join(teams_cli::feedback::DETAILS_FILE))?;
    f.write_all(text.as_bytes())
}

pub fn restart_requested() -> bool {
    RESTART.load(std::sync::atomic::Ordering::SeqCst)
}

/// The embedded pages' web profile storage name (Main.qml's
/// webAppsProfile): one per OST profile, so two accounts never share
/// cookies or site data ("ost-apps", "ost-apps-{OST_PROFILE}").
pub fn web_storage_name() -> String {
    match teams_cli::config::profile() {
        Some(p) => format!("ost-apps-{p}"),
        None => "ost-apps".into(),
    }
}

/// Where Qt WebEngine keeps that profile: its data (cookies, local
/// storage, IndexedDB, service workers…) under the app's data folder and
/// its HTTP cache under the app's cache folder (Qt's AppDataLocation and
/// CacheLocation for the application "OST").
fn web_storage_dirs() -> Vec<std::path::PathBuf> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let base = |var: &str, fallback: &str| {
        std::env::var_os(var)
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home.as_ref().map(|h| h.join(fallback)))
    };
    web_storage_dirs_in(
        [
            base("XDG_DATA_HOME", ".local/share"),
            base("XDG_CACHE_HOME", ".cache"),
        ],
        &web_storage_name(),
    )
}

/// The web profile `name`'s folders under these data and cache folders:
/// exactly its own (another profile's name may start with this one's).
fn web_storage_dirs_in(
    bases: [Option<std::path::PathBuf>; 2],
    name: &str,
) -> Vec<std::path::PathBuf> {
    bases
        .into_iter()
        .flatten()
        .map(|b| b.join("OST").join("QtWebEngine").join(name))
        .collect()
}

/// Delete these web storage folders (Qt WebEngine has closed them).
/// True when every one is gone (removed now or already absent).
fn remove_web_storage(dirs: &[std::path::PathBuf]) -> bool {
    let mut all_gone = true;
    for dir in dirs {
        match std::fs::remove_dir_all(dir) {
            Ok(()) => tracing::info!("signed out: removed web storage {}", dir.display()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                all_gone = false;
                tracing::warn!("couldn't remove web storage {}: {e}", dir.display());
            }
        }
    }
    all_gone
}

/// The marked wipe: remove `dirs`, and the marker only once every one is
/// gone. A folder that couldn't be removed keeps the marker, so the next
/// start (or this run's quit) tries again instead of leaving the
/// signed-out account's web session behind. True when the wipe finished.
fn wipe_marked_web_storage(marker: &std::path::Path, dirs: &[std::path::PathBuf]) -> bool {
    if !remove_web_storage(dirs) {
        tracing::error!(
            "sign-out cleanup incomplete: some of this profile's web storage couldn't be removed; OST tries again at its next start"
        );
        return false;
    }
    match std::fs::remove_file(marker) {
        Ok(()) => true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
        Err(e) => {
            tracing::warn!("web storage removed, but its sign-out note stays: {e}");
            false
        }
    }
}

/// The note sign-out (here or `teams-cli logout`) leaves for the next
/// start: wipe this profile's web storage before Qt WebEngine opens it.
fn web_wipe_marker() -> Option<std::path::PathBuf> {
    teams_cli::config::web_wipe_marker()
}

/// After a sign-out, delete this profile's web storage (cookies, local
/// storage, IndexedDB, cache and service workers of every embedded page:
/// sign-in, apps, Loop, viewers), so nothing of the account stays and the
/// next sign-in starts clean. Called at start, before Qt WebEngine opens
/// the profile (the restart after signing out of the only account), and
/// again once the app has quit and Qt WebEngine has closed it (signing out
/// of the first account while others stay signed in: its window closes).
pub fn wipe_web_storage_if_signed_out() {
    let Some(marker) = web_wipe_marker().filter(|m| m.exists()) else {
        return;
    };
    // A sign-out made elsewhere (`teams-cli logout`) leaves the kept
    // timelines and the account's state files too: they go here, before
    // anything can show or send them (a draft saved as the window closed
    // after signing out goes too).
    crate::timeline_cache::clear();
    remove_profile_state_files();
    wipe_marked_web_storage(&marker, &web_storage_dirs());
}

/// After the app quit (Qt WebEngine closed): remove an added profile whose
/// account signed out or was refused, so nothing of it stays on the device
/// and its name can be used again. The first account's folder holds the
/// device's account list and is never removed.
pub fn remove_profile_if_requested() {
    if !REMOVE_PROFILE.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let Some(p) = teams_cli::config::profile() else {
        return;
    };
    teams_cli::config::delete_profile_secrets();
    let mut dirs = web_storage_dirs();
    if let Ok(d) = teams_cli::config::profile_dir(&p) {
        dirs.push(d);
    }
    for dir in dirs {
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => tracing::info!("removed {}", dir.display()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => tracing::warn!("couldn't remove {}: {e}", dir.display()),
        }
    }
    remove_profile_state_files();
    crate::timeline_cache::clear();
}

/// This profile's state files (outbox, drafts, answered chat requests),
/// by their exact names (another profile's name may end in
/// "-<this profile>"), and its cached GIFs and stickers (its own folder).
fn remove_profile_state_files() {
    if let Some(dir) = teams_cli::private_fs::state_dir() {
        remove_state_files_in(&dir, teams_cli::config::profile().as_deref());
    }
    api::emoticons::forget_fun_media(&cache_base());
    // (Its clip recordings and pasted pictures, and its meetings in the
    // launcher: TASK-0995/0996.)
    remove_account_files();
    crate::launcher_badge::clear_own_up_next();
    remove_fetchable_account_content();
}

/// This profile's own account files (`account_files`): documents edited
/// in their app since they were opened are moved to Downloads first, or
/// kept aside when they can't be. Where they went is kept for the next
/// start of any profile, which tells the person ([`show_sign_out_notices`]):
/// OST quits or restarts in the same turn as a sign-out.
fn remove_account_files() {
    use crate::account_files::{SignOutNotice, keep_sign_out_notice};
    let downloads = download_dir();
    let rescue = crate::account_files::remove_at_sign_out(downloads.as_deref());
    let Some(state) = teams_cli::private_fs::state_dir() else {
        return;
    };
    if rescue.moved > 0
        && let Some(d) = downloads
    {
        let to = d.join(crate::account_files::EDITED_COPIES);
        keep_sign_out_notice(&state, SignOutNotice::Moved(to));
    }
    if let Some(kept) = rescue.kept_in {
        keep_sign_out_notice(&state, SignOutNotice::Kept(kept));
    }
}

/// The texts of what sign-outs did with edited documents since this was
/// last called (each once), as toasts: (text, intent).
pub(crate) fn take_sign_out_notices() -> Vec<(String, &'static str)> {
    use crate::account_files::SignOutNotice;
    let Some(state) = teams_cli::private_fs::state_dir() else {
        return Vec::new();
    };
    crate::account_files::take_sign_out_notices(&state)
        .into_iter()
        .map(|n| match n {
            SignOutNotice::Moved(to) => (
                tr("Documents you edited after opening them in their app were moved to %1.")
                    .replace("%1", &to.display().to_string()),
                "success",
            ),
            SignOutNotice::Kept(kept) => (
                tr("Some documents you edited couldn't be moved to Downloads. They're kept in %1.")
                    .replace("%1", &kept.display().to_string()),
                "error",
            ),
        })
        .collect()
}

/// [`take_sign_out_notices`] shown now, on the Qt thread, as one toast.
pub(crate) fn show_sign_out_notices() {
    if let Some((text, intent)) = one_toast(take_sign_out_notices()) {
        core_folder_toast(&text, intent);
    }
}

/// Notices of one moment as one toast: the window shows one toast at a
/// time, so a second would replace the first before its folder could be
/// read (Codex on #896). An error when any is one; None for none.
pub(crate) fn one_toast(notices: Vec<(String, &'static str)>) -> Option<(String, &'static str)> {
    if notices.is_empty() {
        return None;
    }
    let intent = if notices.iter().any(|(_, i)| *i == "error") {
        "error"
    } else {
        "success"
    };
    let texts: Vec<String> = notices.into_iter().map(|(t, _)| t).collect();
    Some((texts.join(" "), intent))
}

/// What can be fetched again, the shared caches for every profile, and
/// this profile's settings and lists (`account_files`, TASK-0995).
fn remove_fetchable_account_content() {
    let Some(cache) = teams_cli::private_fs::cache_base() else {
        return;
    };
    let gone =
        crate::account_files::remove_fetchable_at_sign_out(&crate::account_files::SignOutPlaces {
            qt_cache: cache.join(crate::account_files::QT_CACHE_DIR),
            cache,
            config: teams_cli::config::Config::config_dir().ok(),
            state: teams_cli::private_fs::state_dir(),
            profile: teams_cli::config::profile(),
        });
    tracing::info!("signed out: {gone} cached folders and files removed");
}

/// At start: account files nothing names any more, and earlier versions'
/// leftovers (`account_files`). Returns where earlier versions' documents
/// opened in an app were moved, when any were (the person is told).
pub(crate) fn clean_up_account_files() -> Option<std::path::PathBuf> {
    let (Some(state), Some(cache), Some(root)) = (
        teams_cli::private_fs::state_dir(),
        teams_cli::private_fs::cache_base(),
        teams_cli::private_fs::account_root(),
    ) else {
        return None;
    };
    let profile = teams_cli::config::profile();
    let own = [OUTBOX_STEM, DRAFTS_STEM].map(|s| profile_state_path(&state, s, profile.as_deref()));
    let downloads = download_dir();
    let moved = crate::account_files::clean_up_at_start(
        &state,
        &own,
        &cache,
        &root,
        env!("CARGO_PKG_VERSION"),
        downloads.as_deref(),
    );
    (moved > 0)
        .then_some(downloads)
        .flatten()
        .map(|d| d.join(crate::account_files::EDITED_COPIES))
}

/// `remove_profile_state_files` in the state folder `dir`.
fn remove_state_files_in(dir: &std::path::Path, profile: Option<&str>) {
    for stem in PROFILE_STATE_STEMS {
        let f = profile_state_path(dir, stem, profile);
        match std::fs::remove_file(&f) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => tracing::warn!("couldn't remove {}: {e}", f.display()),
        }
    }
}

/// Signing out of this profile's account (the first account's too, whose
/// profile stays): the messages queued to send, the drafts and the
/// answered chat requests go, in memory and on disk, so a later sign-in
/// here neither shows nor sends them under another account.
/// `upn`: the account's address, read before the sign-out cleared it.
pub(crate) fn forget_signed_out_account_state(upn: Option<&str>) {
    // (Its org pinned to the app bar: its address is no longer an
    // account here, TASK-0995.)
    if let Some(upn) = upn
        && let Err(e) = teams_cli::config::set_hub_pin(upn, false)
    {
        tracing::warn!("pinned org not removed: {e}");
    }
    outbox().clear();
    // (The edits that weren't saved, kept in memory, TASK-1012.)
    crate::edit_drafts::clear();
    if let Ok(mut m) = answered_requests().lock() {
        m.clear();
    }
    // (A message loss's read-back chats and this run's call tags were the
    // account's: TASK-0707.)
    if let Ok(mut s) = unread_check_beyond_latest().lock() {
        s.clear();
    }
    teams_cli::calling::outgoing::forget_call_tags();
    remove_profile_state_files();
}

/// Whether the state kept here is surely another account's than `me`'s:
/// by the account recorded with it (`kept`: its object ID, which a
/// personal account keeps under every MRI form), else (state from before
/// one was recorded) when every queued message's sender is surely another
/// account ([`teams_cli::identity::AccountIdentity::same_account`]).
/// Anything unsure keeps it: a message held back can still go, a deleted
/// draft can't come back. `me` without its object ID (not known yet)
/// decides nothing.
fn kept_for_another(
    me: &teams_cli::identity::AccountIdentity,
    kept: Option<&str>,
    senders: &[String],
) -> bool {
    if me.object_id.trim().is_empty() {
        return false;
    }
    match kept.map(str::trim).filter(|k| !k.is_empty()) {
        Some(k) => !k.eq_ignore_ascii_case(me.object_id.trim()),
        None => !senders.is_empty() && senders.iter().all(|s| me.same_account(s) == Some(false)),
    }
}

/// [`forget_another_accounts_state`]'s files in the state folder `dir`:
/// another account's go (as Sign out's do), then `me` is recorded with
/// them. Whether they went.
fn forget_another_accounts_files_in(
    dir: &std::path::Path,
    profile: Option<&str>,
    me: &teams_cli::identity::AccountIdentity,
    senders: &[String],
) -> bool {
    let marker = profile_state_path(dir, ACCOUNT_STEM, profile);
    let kept = std::fs::read_to_string(&marker)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v["oid"].as_str().map(str::to_string));
    let another = kept_for_another(me, kept.as_deref(), senders);
    if another {
        remove_state_files_in(dir, profile);
    }
    // (Recorded once its object ID is known; an unsure state stays
    // unrecorded, to be told by its queue later.)
    let oid = me.object_id.trim();
    let unsure = kept.is_none() && !another && senders.iter().any(|s| me.same_account(s).is_none());
    if !oid.is_empty() && !unsure && (another || kept.as_deref() != Some(oid)) {
        let saved = teams_cli::private_fs::create_private_dir(dir).and_then(|()| {
            teams_cli::private_fs::write_private(
                &marker,
                serde_json::json!({ "oid": oid, "mri": me.mri })
                    .to_string()
                    .as_bytes(),
            )
        });
        if let Err(e) = saved {
            tracing::warn!("couldn't record the account kept: {e}");
        }
    }
    another
}

/// A sign-in completed, or the app started signed in: when what this
/// profile keeps (queued and failed sends, drafts, answered chat requests,
/// kept timelines) is another account's, it goes as at Sign out, in memory
/// and on disk, before anything of this account's loads or replays: none
/// of it is shown, sent or roamed under this account (0.6.1). The same
/// account signing in again (its session ended) keeps all of it.
pub(crate) fn forget_another_accounts_state() {
    let Some(me) = teams_cli::config::Config::load()
        .ok()
        .and_then(|c| c.identity().cloned())
    else {
        return;
    };
    let Some(dir) = teams_cli::private_fs::state_dir() else {
        return;
    };
    let profile = teams_cli::config::profile();
    if !forget_another_accounts_files_in(&dir, profile.as_deref(), &me, &outbox().senders()) {
        return;
    }
    tracing::info!("signed in as another account than the kept sends and drafts are: they went");
    outbox().clear();
    if let Ok(mut m) = answered_requests().lock() {
        m.clear();
    }
    api::emoticons::forget_fun_media(&cache_base());
    remove_account_files();
    crate::launcher_badge::clear_own_up_next();
    remove_fetchable_account_content();
    crate::timeline_cache::clear();
    roam_slots().lock().unwrap().clear();
    CHAT.with(|c| c.forget_kept_drafts());
}

fn quit_application() {
    unsafe extern "C" {
        fn ost_quit_application();
    }
    // SAFETY: a plain Qt call on the GUI thread (invokables run there).
    unsafe { ost_quit_application() };
}

/// Your language and regional format choices, kept on this device as
/// Teams does: regionalFollowOs (on unless turned off), appLanguage,
/// regionalDateFormat, regionalTimeFormat.
fn regional_choice(map: &serde_json::Map<String, serde_json::Value>) -> api::regional::Choice {
    let get = |k: &str| {
        map.get(k)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let app_language = get("appLanguage");
    api::regional::Choice {
        follow_os: get("regionalFollowOs") != "false",
        app_language: if app_language.is_empty() {
            app_locale().to_lowercase()
        } else {
            app_language
        },
        date_format: get("regionalDateFormat"),
        time_format: get("regionalTimeFormat"),
    }
}

/// The culture and formats this run uses (read once, as Teams applies a
/// change after a restart).
fn regional_in_effect() -> &'static (String, api::regional::Formats) {
    static R: OnceLock<(String, api::regional::Formats)> = OnceLock::new();
    R.get_or_init(|| {
        let c = regional_choice(&load_settings());
        let culture = if c.follow_os {
            app_locale()
        } else {
            c.app_language.clone()
        };
        (culture, api::regional::resolve(&c, &app_locale()))
    })
}

/// Teams' App language for this run, applied before the QML loads (Teams
/// applies it at start, after Save and restart): its strings (Teams' own
/// wording in that language), its layout direction and its culture.
/// Following the OS, it is the OS's language. Returns the string locale
/// shown.
///
/// OST carries no translations: for a language other than en-us it builds
/// the catalogue from Teams' own string resources, downloaded from Teams'
/// CDN on first use (api::teams_strings) and cached in
/// ~/.cache/ost/i18n/<locale>.json. Until it has them (offline, say) OST
/// shows its English, as Teams does without its strings, left to right.
/// The start's chat list load, begun before the window is made.
type OverviewLoad = tokio::task::JoinHandle<anyhow::Result<(String, Vec<serde_json::Value>)>>;
static OVERVIEW_PREFETCH: std::sync::Mutex<Option<OverviewLoad>> = std::sync::Mutex::new(None);

/// Start reading the chat list (the overview: you, your chats and their
/// names) before the window is made (TASK-0484): making it takes seconds,
/// and the list's ~40 requests then run meanwhile instead of after it, so
/// the list can show with the first frames. `refresh` takes the result.
/// Only with stored credentials (a sign-in loads it afterwards anyway).
/// The chat list as last shown, kept on disk between starts
/// (`chat-list.json` in the profile's config folder, owner-only), so a
/// start shows it at once, as Teams shows its cached list, while the
/// overview loads (TASK-0491). The file names whose list it is (your MRI):
/// another account's isn't shown.
fn kept_chat_list_path() -> Option<std::path::PathBuf> {
    teams_cli::config::kept_chat_list_path()
}

/// This profile's own MRI (lowercase), from its config.
fn config_self_mri() -> Option<String> {
    teams_cli::config::Config::load()
        .ok()
        .and_then(|c| c.self_mri())
        .map(|m| m.to_ascii_lowercase())
}

/// The kept chat list (the published JSON) at `path`, when it is `me`'s.
fn read_kept_chat_list(path: &std::path::Path, me: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let owner = v["me"].as_str()?;
    if owner.is_empty() || !owner.eq_ignore_ascii_case(me) {
        return None;
    }
    let chats = v["chats"].as_array()?;
    (!chats.is_empty()).then(|| serde_json::to_string(chats).ok())?
}

/// Keep `chats_json` (the published list) as `me`'s at `path`.
fn write_kept_chat_list(path: &std::path::Path, me: &str, chats_json: &str) {
    let Ok(chats) = serde_json::from_str::<serde_json::Value>(chats_json) else {
        return;
    };
    let body = json!({ "me": me.to_ascii_lowercase(), "chats": chats });
    if let Err(e) = teams_cli::private_fs::write_private(path, body.to_string().as_bytes()) {
        tracing::debug!("chat list not kept: {e}");
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod kept_chat_list_tests {
    use super::*;

    /// The kept chat list comes back for the same account only, as the
    /// list that was published, and the file is owner-only.
    #[test]
    fn kept_list_round_trips_for_its_account_only() {
        let dir = std::env::temp_dir().join(format!(
            "ost-kept-list-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4().simple()
        ));
        let path = dir.join("chat-list.json");
        let me = "8:orgid:33333333-3333-3333-3333-00000000000f";
        let list = r#"[{"id":"19:a@thread.v2","name":"A","unread":true},{"id":"48:notes","name":"Notes"}]"#;
        write_kept_chat_list(&path, &me.to_ascii_uppercase(), list);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let back = read_kept_chat_list(&path, me).expect("kept list");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&back).unwrap(),
            serde_json::from_str::<serde_json::Value>(list).unwrap()
        );
        assert!(read_kept_chat_list(&path, "8:orgid:someone-else").is_none());
        // (An empty list isn't shown as a list.)
        write_kept_chat_list(&path, me, "[]");
        assert!(read_kept_chat_list(&path, me).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

pub fn prefetch_overview() {
    // (Not for an account the organization's policy refuses: refresh signs
    // it out before anything is read.)
    if !teams_cli::auth::has_credentials() || account_policy_refusal().is_some() {
        return;
    }
    let load = runtime().spawn(load_overview());
    *OVERVIEW_PREFETCH.lock().unwrap_or_else(|e| e.into_inner()) = Some(load);
}

pub fn install_app_language() -> &'static str {
    unsafe extern "C" {
        fn ost_install_translator(culture: *const core::ffi::c_char, rtl: bool);
    }
    let culture = regional_in_effect().0.clone();
    let wanted = api::regional::string_locale(&culture);
    let catalogue = if wanted == "en-us" {
        None
    } else {
        app_language_catalogue(wanted)
    };
    // OST's one translator (QML, backend and engine): Teams' wording from
    // the catalogue, else OST's English.
    let installed =
        catalogue.as_ref().and_then(
            |t| match teams_cli::i18n::install(Some(t.as_str()), wanted) {
                Ok(()) => Some(()),
                Err(e) => {
                    tracing::warn!(
                        "app language {wanted}: its catalogue didn't load ({}); showing English",
                        short_error(&e)
                    );
                    None
                }
            },
        );
    let strings = if installed.is_some() { wanted } else { "en-us" };
    if installed.is_none() {
        let _ = teams_cli::i18n::install(None, "en-us");
    }
    let rtl = installed.is_some() && api::regional::is_rtl(strings);
    let Ok(c) = std::ffi::CString::new(culture.replace('_', "-")) else {
        return "en-us";
    };
    // SAFETY: plain Qt calls with a NUL-terminated string, on the GUI
    // thread, after the application exists and before the QML engine.
    unsafe { ost_install_translator(c.as_ptr(), rtl) };
    tracing::info!(
        "app language {culture}: strings {strings}{}",
        if rtl { ", right to left" } else { "" }
    );
    strings
}

/// The translator's answer for a qsTr() (src/i18n.cpp): the text in UTF-8
/// written to `out`, its length returned (larger than `cap`: call again
/// with that much room; 0: no translation, Qt keeps the English).
///
/// # Safety
/// `source` and `disambiguation` are NUL-terminated; `out` has `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ost_i18n_lookup(
    source: *const core::ffi::c_char,
    disambiguation: *const core::ffi::c_char,
    n: i32,
    out: *mut core::ffi::c_char,
    cap: usize,
) -> usize {
    crate::ffi::guard("ost_i18n_lookup", 0, || {
        if source.is_null() || disambiguation.is_null() {
            return 0;
        }
        // SAFETY: the caller's contract: non-null (checked), NUL-terminated
        // strings alive for the call.
        let (s, d) = unsafe {
            (
                std::ffi::CStr::from_ptr(source),
                std::ffi::CStr::from_ptr(disambiguation),
            )
        };
        let (Ok(s), Ok(d)) = (s.to_str(), d.to_str()) else {
            return 0;
        };
        let Some(t) = teams_cli::i18n::lookup(s, d, (n >= 0).then_some(n as i64)) else {
            return 0;
        };
        if !out.is_null() && t.len() <= cap {
            // SAFETY: `out` has room for `cap` >= t.len() bytes (the
            // caller's contract), and Rust's string doesn't overlap it.
            unsafe { std::ptr::copy_nonoverlapping(t.as_ptr(), out.cast(), t.len()) };
        }
        t.len()
    })
}

/// Where Teams' string resources are (desktop/i18n/teams_resources.json).
const APP_LANGUAGE_RESOURCES: &str = include_str!("../i18n/teams_resources.json");

/// The catalogue for `locale` (its text). A cached one for this Teams build
/// and these strings is used as is. One cached for an older build (or
/// older strings) is used too, so start-up doesn't wait on the network,
/// and rebuilt in the background for the next start (TASK-0484). With
/// none cached it's built now from Teams' resources. None (logged) when it
/// can't be had.
fn app_language_catalogue(locale: &str) -> Option<String> {
    use teams_cli::api::teams_strings as ts;
    let res: ts::Resources = match serde_json::from_str(APP_LANGUAGE_RESOURCES) {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!("app language: teams_resources.json: {e}");
            return None;
        }
    };
    let fp = ts::fingerprint(teams_cli::i18n::IDS);
    let path = cache_base().join("i18n").join(format!("{locale}.json"));
    let kept = std::fs::read_to_string(&path).ok().and_then(|t| {
        let v = serde_json::from_str::<serde_json::Value>(&t).ok()?;
        v["strings"].is_object().then(|| {
            let current =
                v["ids"] == fp.as_str() && v["teamsVersion"] == res.teams_version.as_str();
            (t, current)
        })
    });
    match kept {
        Some((text, true)) => Some(text),
        Some((text, false)) => {
            let locale = locale.to_string();
            std::thread::spawn(move || {
                let _ = build_app_language_catalogue(&locale, &res, &fp, &path);
            });
            Some(text)
        }
        None => build_app_language_catalogue(locale, &res, &fp, &path)
            .and_then(|c| serde_json::to_string(&c).ok()),
    }
}

/// Builds `locale`'s catalogue from Teams' resources (network) and caches
/// it at `path`.
fn build_app_language_catalogue(
    locale: &str,
    res: &teams_cli::api::teams_strings::Resources,
    fp: &str,
    path: &std::path::Path,
) -> Option<serde_json::Value> {
    use teams_cli::api::teams_strings as ts;
    let ids: Vec<ts::IdRow> = match serde_json::from_str(teams_cli::i18n::IDS) {
        Ok(i) => i,
        Err(e) => {
            tracing::warn!("app language: ids.json: {e}");
            return None;
        }
    };
    tracing::info!(
        "app language {locale}: getting Teams' strings ({} files, Teams {})",
        res.files.get(locale).map_or(0, |f| f.len()),
        res.teams_version
    );
    let started = std::time::Instant::now();
    let built = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(anyhow::Error::from)
        .and_then(|rt| {
            rt.block_on(async {
                let client = reqwest::Client::builder()
                    .connect_timeout(std::time::Duration::from_secs(5))
                    .timeout(std::time::Duration::from_secs(30))
                    .build()?;
                tokio::time::timeout(
                    std::time::Duration::from_secs(45),
                    ts::fetch(&client, res, &ids, fp, locale),
                )
                .await
                .map_err(|_| anyhow::anyhow!("timed out"))?
            })
        });
    let cat = match built {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!(
                "app language {locale}: Teams' strings unavailable ({}); showing English",
                short_error(&e)
            );
            return None;
        }
    };
    // Written atomically: a temporary file renamed over the old one.
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(path.parent().expect("cache dir"))?;
        let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
        std::fs::write(&tmp, serde_json::to_vec(&cat)?)?;
        std::fs::rename(&tmp, path)
    };
    if let Err(e) = write() {
        tracing::warn!("app language {locale}: caching its catalogue failed: {e}");
        return None;
    }
    tracing::info!(
        "app language {locale}: built {} strings from Teams' resources in {} ms",
        cat["strings"].as_object().map_or(0, |m| m.len()),
        started.elapsed().as_millis()
    );
    Some(cat)
}

/// OST's text from Rust in the app language (as qsTr in QML): Teams' own
/// wording where desktop/i18n has the string, else the English.
pub fn tr(source: &str) -> String {
    teams_cli::i18n::tr(source)
}

/// `tr` for a count: "%n" in `source` and the translation is the number,
/// and the plural form is the language's for it.
pub fn tr_n(source: &str, n: i32) -> String {
    teams_cli::i18n::tr_n(source, n as i64)
}

/// Your translation settings (Settings ▸ General ▸ Translation), kept on
/// this device as Teams does: translationTarget, translationMode and
/// translationKnown (a JSON list); Teams' defaults are your app language.
fn translation_settings_in(
    map: &serde_json::Map<String, serde_json::Value>,
) -> api::translation::Settings {
    let get = |k: &str| {
        map.get(k)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let mut s = api::translation::default_settings(&app_locale());
    let target = get("translationTarget");
    if !target.is_empty() {
        s.target = target.clone();
        s.known = vec![target];
    }
    s.mode = api::translation::Mode::parse(&get("translationMode"));
    if let Ok(known) = serde_json::from_str::<Vec<String>>(&get("translationKnown")) {
        s.known = known;
    }
    s
}

fn translation_cache() -> &'static std::sync::RwLock<Option<api::translation::Settings>> {
    static S: OnceLock<std::sync::RwLock<Option<api::translation::Settings>>> = OnceLock::new();
    S.get_or_init(Default::default)
}

fn translation_settings() -> api::translation::Settings {
    if let Some(s) = translation_cache().read().unwrap().clone() {
        return s;
    }
    let s = translation_settings_in(&load_settings());
    *translation_cache().write().unwrap() = Some(s.clone());
    s
}

/// The app's locale ("en-US"), from the environment as Qt reads it.
fn app_locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
        .and_then(|l| l.split(['.', '@']).next().map(|l| l.replace('_', "-")))
        .filter(|l| !l.is_empty() && l != "C" && l != "POSIX")
        .unwrap_or_else(|| "en-US".into())
}

/// ECS' translationLanguageStampingTunerSettings (a JSON string).
fn translation_tuner() -> serde_json::Value {
    match api::ecs::setting("messaging", "translationLanguageStampingTunerSettings") {
        Some(serde_json::Value::String(s)) => serde_json::from_str(&s).unwrap_or_default(),
        Some(v) => v,
        None => serde_json::Value::Null,
    }
}

/// Teams' translation languages ([(code, name)]), loaded once.
type TranslationLanguages = std::sync::Mutex<(Vec<(String, String)>, bool)>;

fn translation_languages() -> &'static TranslationLanguages {
    static L: OnceLock<TranslationLanguages> = OnceLock::new();
    L.get_or_init(Default::default)
}

/// Load Teams' translation languages if they aren't yet; views refresh
/// when they arrive.
fn load_translation_languages() {
    {
        let mut l = translation_languages().lock().unwrap();
        if l.1 {
            return;
        }
        l.1 = true;
    }
    runtime().spawn(async move {
        let langs = match TeamsClient::new().await {
            Ok(client) => {
                api::msgactions::translation_languages(&client, &app_locale().to_lowercase()).await
            }
            Err(e) => Err(e),
        };
        match langs {
            Ok(list) if !list.is_empty() => {
                translation_languages().lock().unwrap().0 = list;
                if let Some(qt) = QT_THREAD.get() {
                    let _ = qt.queue(|_| {
                        SETTINGS_BACKEND.with(|s| s.translation_languages_ready());
                        CHAT.with(|c| c.refresh_lies());
                    });
                }
            }
            other => {
                if let Err(e) = other {
                    tracing::warn!("translation languages: {}", short_error(&e));
                }
                translation_languages().lock().unwrap().1 = false;
            }
        }
    });
}

/// A translation language's name ("German"), the code until they load.
fn translation_language_name(code: &str) -> String {
    let l = translation_languages().lock().unwrap();
    if let Some((_, name)) = l.0.iter().find(|(c, _)| c == code) {
        return name.clone();
    }
    drop(l);
    load_translation_languages();
    code.to_string()
}

unsafe extern "C" {
    fn ost_language_display(
        code: *const core::ffi::c_char,
        out: *mut core::ffi::c_char,
        cap: usize,
    ) -> usize;
}

/// A translation language as Teams lists it under "Translate messages
/// into this language": its usual locale named in that language and in
/// English ("Deutsch (Deutschland)", "German (Germany)"); None when the
/// locale data doesn't know it.
fn language_display(code: &str) -> Option<(String, String)> {
    let c = std::ffi::CString::new(code).ok()?;
    let mut buf = vec![0u8; 512];
    // SAFETY: `c` is NUL-terminated and alive for the call; native.cpp
    // writes at most `buf.len()` bytes into `buf` (QLocale only, any
    // thread) and returns the full length, clamped below before slicing.
    let n = unsafe { ost_language_display(c.as_ptr(), buf.as_mut_ptr().cast(), buf.len()) };
    let s = String::from_utf8_lossy(&buf[..n.min(buf.len())]).to_string();
    let (native, english) = s.split_once('\t')?;
    Some((native.to_string(), english.to_string()))
}

/// The native.cpp helpers that run without a GUI (QLocale, QImage),
/// through their FFI (docs/security/unsafe-audit.md; under ASan/UBSan in
/// the sanitizer job).
#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod native_helper_tests {
    use super::*;

    #[test]
    fn a_language_is_named_in_itself_and_in_english() {
        let (native, english) = language_display("de").expect("German");
        assert!(native.starts_with("Deutsch"), "{native}");
        assert!(english.starts_with("German"), "{english}");
        // Nothing to name: no crash, no stray bytes.
        let _ = language_display("");
        assert_eq!(language_display("a\0b"), None);
    }

    #[test]
    fn a_pasted_picture_gets_a_blur_hash() {
        let dir = std::env::temp_dir().join(format!("ost-blurhash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.png");
        let file = std::fs::File::create(&path).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), 96, 48);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let pixels: Vec<u8> = (0..96 * 48)
            .flat_map(|i: u32| [(i % 96 * 2) as u8, (i / 96 * 5) as u8, 128, 255])
            .collect();
        enc.write_header()
            .unwrap()
            .write_image_data(&pixels)
            .unwrap();
        let hash = picture_blur_hash(path.to_str().unwrap()).expect("a hash");
        assert!(hash.len() > 6, "{hash}");
        assert_eq!(
            picture_blur_hash(dir.join("none.png").to_str().unwrap()),
            None
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Messages Teams translated by itself (Auto-translate all messages): See
/// original on one brings back "Translate | Never translate …".
fn auto_translated() -> &'static std::sync::Mutex<std::collections::HashSet<(String, String)>> {
    static A: OnceLock<std::sync::Mutex<std::collections::HashSet<(String, String)>>> =
        OnceLock::new();
    A.get_or_init(Default::default)
}

/// Translate these messages as Teams' automatic translation does (with
/// the languages you never want translated), once each.
fn auto_translate_messages(chat_id: &str, ids: Vec<String>, settings: api::translation::Settings) {
    static PENDING: OnceLock<std::sync::Mutex<std::collections::HashSet<(String, String)>>> =
        OnceLock::new();
    let pending = PENDING.get_or_init(Default::default);
    let ids: Vec<String> = {
        let mut p = pending.lock().unwrap();
        ids.into_iter()
            .filter(|id| p.insert((chat_id.to_string(), id.clone())))
            .collect()
    };
    for id in ids {
        let chat_id = chat_id.to_string();
        let settings = settings.clone();
        runtime().spawn(async move {
            let result = match TeamsClient::new().await {
                Ok(client) => {
                    api::msgactions::translate_with(
                        &client,
                        &chat_id,
                        &id,
                        &settings.target,
                        Some(&settings.known),
                    )
                    .await
                }
                Err(e) => Err(e),
            };
            let key = (chat_id, id);
            match result {
                // Shown only when it worked; Teams says nothing otherwise.
                Ok(tr) if tr.status == "Done" => {
                    auto_translated().lock().unwrap().insert(key.clone());
                    translations().lock().unwrap().insert(key, (tr, true));
                    if let Some(qt) = QT_THREAD.get() {
                        let _ = qt.queue(|_| {
                            CHAT.with(|c| c.refresh_lies());
                        });
                    }
                }
                Ok(tr) => {
                    translations().lock().unwrap().insert(key, (tr, false));
                }
                Err(e) => tracing::warn!("automatic translation failed: {}", short_error(&e)),
            }
        });
    }
}

/// A chat's timeline with its messages being sent placed in it; those the
/// service already has leave the outbox.
fn with_lies(
    chat_id: &str,
    mut timeline: Vec<api::messages::MessageView>,
) -> Vec<api::messages::MessageView> {
    apply_translations(chat_id, &mut timeline);
    let lies = outbox().for_conversation(chat_id);
    let arrived = api::outbox::merge_lies(&mut timeline, &lies);
    outbox().arrived(&arrived);
    with_deleted_drafts(chat_id, timeline)
}

/// A window's conversation: "win:<channel>" is a whole channel's window (its
/// timeline kept apart from the open chat's), else "<channel>;messageid=…".
/// A chat's conversation id ("19:…@thread.v2", "19:…@unq.gbl.spaces",
/// meeting chats), as a chat window takes it.
fn is_chat_id(id: &str) -> bool {
    // (Your own notes chat, 48:notes, is a chat too.)
    id == "48:notes"
        || (id.starts_with("19:")
            && id.contains('@')
            && !id.contains(';')
            && !id.ends_with("@thread.tacv2"))
}

fn window_conversation(key: &str) -> &str {
    key.strip_prefix("win:").unwrap_or(key)
}

/// The post composer's fields for the next channel post.
#[derive(Debug, Clone, Default)]
struct NextPost {
    subject: String,
    title: String,
    theme: String,
    /// The banner picture: the cropped PNG and its size.
    image: String,
    image_w: u32,
    image_h: u32,
    /// A message in a Threads-layout channel (no post type).
    threads: bool,
    /// Change permissions ("AuthorAndOwners") and Post in other channels.
    reply_permission: String,
    cross_post: Vec<String>,
}

impl NextPost {
    /// The post composer's fields as the box gives them (postFields), for
    /// a post that comes back to its box; None for a Threads-layout
    /// channel's message, which has no post composer (TASK-1024).
    pub(crate) fn to_json(&self) -> Option<serde_json::Value> {
        if self.threads {
            return None;
        }
        Some(serde_json::json!({
            "subject": self.subject,
            "title": self.title,
            "theme": self.theme,
            "image": self.image,
            "imageWidth": self.image_w,
            "imageHeight": self.image_h,
            "replyPermission": self.reply_permission,
            "crossPost": self.cross_post,
        }))
    }

    fn from_json(s: &str) -> Option<NextPost> {
        let v: serde_json::Value = serde_json::from_str(s).ok()?;
        let f = |k: &str| {
            v.get(k)
                .and_then(|x| x.as_str())
                .unwrap_or_default()
                .to_string()
        };
        let n = |k: &str| v.get(k).and_then(|x| x.as_u64()).unwrap_or(0) as u32;
        Some(NextPost {
            subject: f("subject"),
            title: f("title"),
            theme: f("theme"),
            image: f("image"),
            image_w: n("imageWidth"),
            image_h: n("imageHeight"),
            threads: v.get("threads").and_then(|x| x.as_bool()).unwrap_or(false),
            reply_permission: f("replyPermission"),
            cross_post: v
                .get("crossPost")
                .and_then(|x| x.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|c| c.as_str().map(str::to_string))
                        // A legacy channel's id is checked against the teams
                        // list when the post is sent (cross_post_targets).
                        .filter(|c| c.ends_with("@thread.tacv2") || c.ends_with("@thread.skype"))
                        .collect()
                })
                .unwrap_or_default(),
        })
    }
}

/// The channel a window's key belongs to.
/// How many older pages (200 messages each) a post thread loads after its
/// newest one.
const THREAD_OLDER_PAGES: usize = 4;

/// A thread window's key names a channel post's thread
/// (`<channel>;messageid=<post>`), not a whole chat or channel (`win:…`).
/// Whether a channel's list keeps everyone's deleted messages as Teams'
/// tombstones: a posts channel does (TASK-0410); a threads channel is
/// shown as a chat, which keeps only yours deleted here, and so is a chat.
fn channel_keeps_tombstones(channel: &str, threads: bool) -> bool {
    !threads && (channel.ends_with("@thread.tacv2") || channel.ends_with("@thread.skype"))
}

fn is_post_thread(key: &str) -> bool {
    !key.starts_with("win:") && key.contains(";messageid=")
}

/// Whether `conversation` is `chat` or a thread in it (a channel post's
/// replies, "<channel>;messageid=<post>").
fn in_conversation(conversation: &str, chat: &str) -> bool {
    conversation
        .strip_prefix(chat)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(";messageid="))
}

fn window_channel(key: &str) -> &str {
    window_conversation(key)
        .split(';')
        .next()
        .unwrap_or_default()
}

/// A thread window's messages with what is being sent to it; translations
/// are kept per channel (Teams translates the channel's messages).
fn with_thread_lies(
    thread: &str,
    mut timeline: Vec<api::messages::MessageView>,
) -> Vec<api::messages::MessageView> {
    apply_translations(window_channel(thread), &mut timeline);
    let lies = outbox().for_conversation(window_conversation(thread));
    let arrived = api::outbox::merge_lies(&mut timeline, &lies);
    outbox().arrived(&arrived);
    with_deleted_drafts(window_conversation(thread), timeline)
}

/// A channel post and its replies ("<channel>;messageid=<post>", the reply
/// chain Teams reads), with saved, pinned and followed marks and pictures,
/// into server_timelines.
async fn load_thread(thread: &str, tombstones: bool) -> anyhow::Result<()> {
    use futures::StreamExt;
    let generation = crate::timeline_cache::generation();
    let client = TeamsClient::new().await?;
    let channel = window_channel(thread).to_string();
    // One round: the replies, saved and followed marks, and pins together
    // (TASK-0495).
    let (page, rc, pinned) = tokio::join!(
        api::messages::read_timeline_page(&client, window_conversation(thread), 200, None),
        api::msgactions::rc_metadata(&client, &channel),
        api::msgactions::pinned_ids(&client, &channel),
    );
    let page = page?;
    let mut timeline = page.messages;
    // A long post thread's older replies too (a few pages more), so an
    // Activity item's deep link to an older reply finds it (TASK-0409).
    let mut older = if is_post_thread(thread) {
        page.older
    } else {
        None
    };
    for _ in 0..THREAD_OLDER_PAGES {
        let Some(token) = older.take() else { break };
        let earlier = match api::messages::read_timeline_page(
            &client,
            window_conversation(thread),
            200,
            Some(&token),
        )
        .await
        {
            Ok(p) => p,
            Err(e) => {
                tracing::warn!("older thread page: {}", short_error(&e));
                break;
            }
        };
        timeline = api::messages::merge_pages(&earlier.messages, timeline);
        older = earlier.older;
    }
    // A posts channel's post thread keeps its deleted messages: Teams'
    // post view shows each as its tombstone ("This message has been
    // deleted."), and an Activity item can lead to one (TASK-0409). A chat
    // window, and a threads channel's thread (shown as a chat), drop them
    // as a chat does.
    if !tombstones {
        let here = deleted_here().lock().unwrap();
        timeline.retain(|m| !m.deleted || here.contains_key(&m.id));
    }
    // Your post or reply deleted here: Teams' Undo after its tombstone
    // (TASK-0418).
    mark_undoable(&mut timeline);
    let (saved, follow, horizons, reminders) = rc.unwrap_or_default();
    let pinned = pinned.unwrap_or_default();
    api::messages::apply_following(&mut timeline, &follow);
    api::messages::apply_thread_horizons(&mut timeline, &horizons);
    for m in timeline.iter_mut() {
        m.saved = saved.contains(&m.id);
        m.pinned = pinned.contains(&m.id);
        m.reminder_due = reminders.get(&m.id).copied().unwrap_or(0);
    }
    // Several messages at a time, as a chat's load does.
    futures::stream::iter(timeline.iter_mut())
        .for_each_concurrent(LOCALIZE_AT_ONCE, |m| localize_message(&client, m))
        .await;
    keep_on_disk(&client, generation, thread, &timeline);
    server_timelines()
        .lock()
        .unwrap()
        .insert(thread.to_string(), timeline);
    keep_timeline(thread);
    Ok(())
}

/// A post's thread as the channel's loaded messages already have it: the
/// post and the replies that came with the channel's page, shown while the
/// thread loads (TASK-0495). None when the post isn't loaded.
fn loaded_thread(
    channel: &[api::messages::MessageView],
    root: &str,
) -> Option<Vec<api::messages::MessageView>> {
    let thread: Vec<_> = channel
        .iter()
        .filter(|m| m.id == root || m.root_id == root)
        .cloned()
        .map(|mut m| {
            m.first_unread = false;
            m
        })
        .collect();
    thread.iter().any(|m| m.id == root).then_some(thread)
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod kept_timelines_tests {
    use super::*;

    #[test]
    fn filled_search_rows_replace_theirs_and_keep_a_later_page() {
        // Page 1 shown with the service's rows, then page 2 appended,
        // then page 1's whole messages arrive.
        let mut shown = json!({ "key": "k", "page": { "messages": { "hits": [
            { "thread": "19:a", "id": "1", "text": "cut…" },
            { "thread": "19:b", "id": "1", "text": "other" },
            { "thread": "19:a", "id": "9", "text": "page 2" },
        ] } } });
        let filled = json!({ "messages": { "hits": [
            { "thread": "19:a", "id": "1", "text": "whole message" },
            { "thread": "19:b", "id": "1", "text": "other" },
        ] } });
        assert!(fill_search_rows(&mut shown, &filled));
        let texts: Vec<_> = shown["page"]["messages"]["hits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h["text"].as_str().unwrap())
            .collect();
        assert_eq!(texts, ["whole message", "other", "page 2"]);
        // Nothing new: nothing to show again.
        assert!(!fill_search_rows(&mut shown, &filled));
    }

    #[test]
    fn loaded_thread_is_the_post_and_its_loaded_replies() {
        let m = |id: &str, root: &str| api::messages::MessageView {
            id: id.into(),
            root_id: root.into(),
            first_unread: id == "3",
            ..Default::default()
        };
        let channel = vec![
            m("1", "1"),
            m("2", "1"),
            m("3", "1"),
            m("4", "4"),
            m("5", "4"),
        ];
        let t = loaded_thread(&channel, "1").unwrap();
        assert_eq!(
            t.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            ["1", "2", "3"]
        );
        // (The channel's "Last read" line isn't the thread's.)
        assert!(t.iter().all(|m| !m.first_unread));
        // A post that isn't loaded (only replies to it are): nothing.
        assert!(loaded_thread(&channel[1..], "1").is_none());
        assert!(loaded_thread(&channel, "9").is_none());
    }

    #[test]
    fn lru_touch_keeps_the_most_recent() {
        let none = |_: &str| false;
        let mut order = std::collections::VecDeque::new();
        for k in ["a", "b", "c"] {
            assert!(lru_touch(&mut order, k, 3, &none).is_empty());
        }
        // "a" used again: "b" is now the oldest.
        assert!(lru_touch(&mut order, "a", 3, &none).is_empty());
        assert_eq!(lru_touch(&mut order, "d", 3, &none), ["b"]);
        assert_eq!(order, ["d", "a", "c"]);
        // A window still shows "c": it stays, the others beyond go.
        assert_eq!(lru_touch(&mut order, "e", 1, &|k| k == "c"), ["d", "a"]);
        assert_eq!(order, ["e", "c"]);
    }

    #[test]
    fn loading_past_the_cap_drops_the_oldest_chats_pages() {
        let key = |i: usize| format!("19:kept-test-{i}@thread.v2");
        let view = |id: &str| api::messages::MessageView {
            id: id.into(),
            ..Default::default()
        };
        // A thread window opened first stays while it's open.
        let window = format!("{};messageid=1", key(99));
        shown_timelines().lock().unwrap().insert(window.clone());
        server_timelines()
            .lock()
            .unwrap()
            .insert(window.clone(), vec![view("1")]);
        keep_timeline(&window);
        for i in 0..=KEPT_TIMELINES {
            server_timelines()
                .lock()
                .unwrap()
                .insert(key(i), vec![view("1")]);
            older_pages()
                .lock()
                .unwrap()
                .insert(key(i), (vec![view("0")], Some("t".into())));
            keep_timeline(&key(i));
            // The first chat, opened again, stays the most recent.
            if i == KEPT_TIMELINES / 2 {
                keep_timeline(&key(0));
            }
        }
        let t = server_timelines().lock().unwrap();
        let o = older_pages().lock().unwrap();
        assert!(t.contains_key(&window));
        assert!(t.contains_key(&key(0)) && o.contains_key(&key(0)));
        assert!(!t.contains_key(&key(1)) && !o.contains_key(&key(1)));
        for i in 2..=KEPT_TIMELINES {
            assert!(t.contains_key(&key(i)) && o.contains_key(&key(i)), "{i}");
        }
    }
}

/// Each chat's older pages loaded so far (scrolling up), and the token
/// for the page before them; none once the start of the chat is reached.
type OlderPages = (Vec<api::messages::MessageView>, Option<String>);
fn older_pages() -> &'static std::sync::Mutex<HashMap<String, OlderPages>> {
    static MAP: OnceLock<std::sync::Mutex<HashMap<String, OlderPages>>> = OnceLock::new();
    MAP.get_or_init(Default::default)
}

/// How many chats (and thread windows) keep their timeline and older pages
/// in memory. Loading one more drops those of the chat loaded longest ago;
/// it loads again when opened, without the instant cached view.
const KEPT_TIMELINES: usize = 32;

/// `key` moved to the front of `order` (most recent first); the keys
/// beyond `cap` are removed and returned, oldest last, except those
/// `shown` (an open window's), which stay at the back.
fn lru_touch(
    order: &mut std::collections::VecDeque<String>,
    key: &str,
    cap: usize,
    shown: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    if let Some(i) = order.iter().position(|k| k == key) {
        order.remove(i);
    }
    order.push_front(key.to_string());
    let keep = cap.max(1);
    if order.len() <= keep {
        return Vec::new();
    }
    let (stay, dropped): (Vec<String>, Vec<String>) =
        order.split_off(keep).into_iter().partition(|k| shown(k));
    order.extend(stay);
    dropped
}

/// The timelines on screen (the open chat's and each thread or pop-out
/// window's), which are never dropped: those views are redrawn from
/// `server_timelines` (`refresh_thread_windows`, `chat_of`).
fn shown_timelines() -> &'static std::sync::Mutex<std::collections::HashSet<String>> {
    static SHOWN: OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    SHOWN.get_or_init(Default::default)
}

/// Note `key`'s timeline as just loaded, and drop the timelines and older
/// pages of the chats beyond `KEPT_TIMELINES` that aren't on screen (perf
/// review H-3: they were kept for every chat opened since start-up).
fn keep_timeline(key: &str) {
    static ORDER: OnceLock<std::sync::Mutex<std::collections::VecDeque<String>>> = OnceLock::new();
    let shown = shown_timelines().lock().unwrap().clone();
    let dropped = lru_touch(
        &mut ORDER.get_or_init(Default::default).lock().unwrap(),
        key,
        KEPT_TIMELINES,
        &|k| shown.contains(k),
    );
    if dropped.is_empty() {
        return;
    }
    {
        let mut t = server_timelines().lock().unwrap();
        for k in &dropped {
            t.remove(k);
        }
    }
    let mut o = older_pages().lock().unwrap();
    for k in &dropped {
        o.remove(k);
    }
}

/// What a chat's open read besides its page, kept for a page-only read
/// (TASK-0849): its facts, Seen rule (moved by pushed read receipts),
/// rcmetadata and pins.
#[derive(Clone)]
struct OpenExtras {
    cleared: Option<u64>,
    modality: Option<String>,
    seen: Option<api::messages::SeenRule>,
    rc: api::msgactions::RcMetadata,
    pinned: Vec<String>,
}

fn open_extras() -> &'static std::sync::Mutex<HashMap<String, OpenExtras>> {
    static MAP: OnceLock<std::sync::Mutex<HashMap<String, OpenExtras>>> = OnceLock::new();
    MAP.get_or_init(Default::default)
}

/// Forget what a chat's last full read kept besides its page (you saved,
/// pinned, followed or set a reminder here): its next read is a full one
/// (Codex on #726).
pub(super) fn forget_open_extras(chat_id: &str) {
    open_extras().lock().unwrap().remove(chat_id);
}

/// What a chat's open reads, each read's answer or error.
pub(crate) type OpenReads = (
    anyhow::Result<api::messages::TimelinePage>,
    anyhow::Result<(api::messages::ConversationFacts, Option<u64>)>,
    anyhow::Result<Option<api::messages::SeenRule>>,
    anyhow::Result<api::msgactions::RcMetadata>,
    anyhow::Result<Vec<String>>,
);

/// A chat's open: one round of requests, made together (TASK-0457): the
/// newest page, the conversation (its facts and your read position), its
/// read horizons, saved messages and pins, as Teams loads them. Each waits
/// out a throttle and asks again, as Teams' retry policy does: the page and
/// the conversation instead of failing the open (issue #671: one 429 closed
/// the chat-service gate and every chat opened meanwhile stayed blank), the
/// others instead of giving it none (Codex on #694: a chat opened while the
/// gate was closed showed no pins, saved messages or read receipts until
/// its next load).
pub(crate) async fn open_reads(client: &TeamsClient, chat_id: &str) -> OpenReads {
    use crate::open_timing::timed;
    tokio::join!(
        timed(
            "req: timeline page",
            retry_throttled(|| api::messages::read_timeline_page(
                client,
                chat_id,
                api::messages::PAGE_SIZE,
                None
            ))
        ),
        timed(
            "req: conversation",
            retry_throttled(|| api::messages::conversation_state(client, chat_id))
        ),
        timed(
            "req: peer read horizon",
            retry_throttled(|| api::messages::peer_read_horizon(client, chat_id))
        ),
        timed(
            "req: rc metadata",
            retry_throttled(|| api::msgactions::rc_metadata(client, chat_id))
        ),
        timed(
            "req: pinned ids",
            retry_throttled(|| api::msgactions::pinned_ids(client, chat_id))
        ),
    )
}

/// A chat's timeline: the newest page, under the older pages already
/// loaded; with the newest message's ids and whether older ones remain.
/// `tombstones`: a posts channel keeps everyone's deleted messages (Teams'
/// list shows "This message has been deleted." for each, TASK-0410); a
/// chat, and a threads channel shown as one, keep only those deleted here.
async fn load_messages(
    chat_id: String,
    tombstones: bool,
    page_only: bool,
) -> anyhow::Result<(String, Option<(String, String)>, bool)> {
    use crate::open_timing::{Watch, mark, timed};
    use futures::StreamExt;
    // (A load that began before a sign-out keeps nothing on disk after it.)
    let generation = crate::timeline_cache::generation();
    // (Messages pushed after this aren't on the page: kept, with_pushed.)
    let asked = std::time::Instant::now();
    let client = timed("load: client", TeamsClient::new()).await?;
    // A page-only read (a push the open chat couldn't apply in place,
    // TASK-0849) takes the rest from the chat's last full read.
    let extras = page_only
        .then(|| open_extras().lock().unwrap().get(&chat_id).cloned())
        .flatten();
    let page_only = extras.is_some();
    let (page, state, horizon, rc, pinned) = match extras {
        Some(x) => (
            timed(
                "req: timeline page",
                retry_throttled(|| {
                    api::messages::read_timeline_page(
                        &client,
                        &chat_id,
                        api::messages::PAGE_SIZE,
                        None,
                    )
                }),
            )
            .await,
            Ok((
                api::messages::ConversationFacts {
                    cleared_ms: x.cleared,
                    modality: x.modality,
                },
                None,
            )),
            Ok(x.seen),
            Ok(x.rc),
            Ok(x.pinned),
        ),
        None => {
            let reads = open_reads(&client, &chat_id).await;
            if let (Ok((facts, _)), Ok(seen), Ok(rc), Ok(pinned)) =
                (&reads.1, &reads.2, &reads.3, &reads.4)
            {
                open_extras().lock().unwrap().insert(
                    chat_id.clone(),
                    OpenExtras {
                        cleared: facts.cleared_ms,
                        modality: facts.modality.clone(),
                        seen: *seen,
                        rc: rc.clone(),
                        pinned: pinned.clone(),
                    },
                );
            }
            reads
        }
    };
    let page = page?;
    let merge_watch = Watch::start();
    let (facts, position) = state.unwrap_or_else(|e| {
        tracing::debug!("conversation unavailable: {}", short_error(&e));
        Default::default()
    });
    // Your read position when the chat was opened (its first load).
    let opened_at = *read_at_open()
        .lock()
        .unwrap()
        .entry(chat_id.clone())
        .or_insert(api::messages::opening_read_position(
            position,
            api::messages::known_read_position(&chat_id),
        ));
    let cleared = facts.cleared_ms;
    let (mut timeline, has_older) = {
        let mut map = older_pages().lock().unwrap();
        let entry = map
            .entry(chat_id.clone())
            .or_insert_with(|| (Vec::new(), page.older.clone()));
        (
            api::messages::merge_pages(&entry.0, page.messages),
            entry.1.is_some(),
        )
    };
    // (Messages shown from a push while this page was on its way.)
    with_pushed(&chat_id, &mut timeline, asked);
    api::messages::mark_first_unread(&mut timeline, opened_at);
    if !tombstones {
        let here = deleted_here().lock().unwrap();
        timeline.retain(|m| !m.deleted || here.contains_key(&m.id));
    }
    mark_undoable(&mut timeline);
    // Remove chat history: what came before isn't shown (Teams'
    // MessageIdLessThanClearHistoryTime).
    match cleared {
        Some(t) => {
            cleared_history().lock().unwrap().insert(chat_id.clone(), t);
            timeline.retain(|m| after_cleared(&m.id, Some(t)));
        }
        None => {
            cleared_history().lock().unwrap().remove(&chat_id);
        }
    }
    let (saved, follow, horizons, reminders) = rc.unwrap_or_default();
    // (Read receipts pushed since the horizons were read moved them.)
    let horizon = match api::messages::kept_seen_rule(&chat_id) {
        Some(rule) => Ok(rule),
        None => horizon,
    };
    match horizon {
        Ok(h) => api::messages::apply_seen(&mut timeline, h),
        Err(e) => tracing::debug!("read horizons unavailable: {}", short_error(&e)),
    }
    let pinned = pinned.unwrap_or_default();
    api::messages::apply_following(&mut timeline, &follow);
    api::messages::apply_thread_horizons(&mut timeline, &horizons);
    for m in timeline.iter_mut() {
        m.saved = saved.contains(&m.id);
        m.pinned = pinned.contains(&m.id);
        m.reminder_due = reminders.get(&m.id).copied().unwrap_or(0);
    }
    mark("load: merge pages", merge_watch.ms(), timeline.len() as i64);
    // Teams' banner shows the newest pin, and In this chat's Pinned the
    // newest 10 (TASK-0612): each from the timeline, else fetched (a pin
    // can be older than the loaded page). The newest is fetched on every
    // load, as the banner always was; the others are kept from the last
    // load only while the chat stays open (its reloads), and fetched again
    // when it's opened (an edit made meanwhile shows).
    if !page_only {
        // (A page-only read leaves the pins as the full read showed them.)
        let reload = pinned_order().lock().unwrap().0 == chat_id;
        let known: Vec<serde_json::Value> = if reload {
            pinned_banner()
                .lock()
                .unwrap()
                .get(&chat_id)
                .and_then(|b| b["items"].as_array().cloned())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let pin_json = |m: &api::messages::MessageView| json!({ "id": m.id, "sender": m.sender, "sender_mri": m.sender_mri, "mine": m.mine, "text": m.text, "time": m.time });
        let items: Vec<serde_json::Value> = futures::future::join_all(
            pinned.iter().take(PINNED_SHOWN).enumerate().map(|(i, id)| {
                let shown = timeline
                    .iter()
                    .find(|m| &m.id == id)
                    .map(|m| (m.deleted, pin_json(m)));
                // (The newest is fetched each time: the banner's.)
                let kept = if i == 0 {
                    None
                } else {
                    known
                        .iter()
                        .find(|k| k["id"].as_str() == Some(id.as_str()))
                        .cloned()
                };
                let (client, chat_id) = (&client, &chat_id);
                async move {
                    match (shown, kept) {
                        (Some((deleted, j)), _) => (!deleted).then_some(j),
                        (None, Some(j)) => Some(j),
                        (None, None) => timed(
                            "req: pinned message",
                            api::messages::read_message(client, chat_id, id),
                        )
                        .await
                        .ok()
                        .filter(|m| !m.deleted)
                        .map(|m| pin_json(&m)),
                    }
                }
            }),
        )
        .await
        .into_iter()
        .flatten()
        .collect();
        let banner = match (pinned.first(), items.first()) {
            (Some(first), Some(m)) if m["id"].as_str() == Some(first.as_str()) => {
                let mut b = m.clone();
                b["count"] = json!(pinned.len());
                b["items"] = json!(items.clone());
                b
            }
            _ => serde_json::Value::Null,
        };
        set_pinned_banner(&chat_id, banner);
        *pinned_order().lock().unwrap() = (chat_id.clone(), pinned);
    }
    // Each message's pictures and the rest it shows from the cache (each
    // fetched once), several messages at a time.
    let localize_watch = Watch::start();
    let images: usize = timeline.iter().map(|m| m.images.len()).sum();
    futures::stream::iter(timeline.iter_mut())
        .for_each_concurrent(LOCALIZE_AT_ONCE, |m| localize_message(&client, m))
        .await;
    mark(
        "load: images and localize",
        localize_watch.ms(),
        images as i64,
    );
    let serialize_watch = Watch::start();
    {
        // And those shown while its pictures loaded, as it is kept: under
        // the lock apply_pushed_to_open takes, so none is left out.
        let mut timelines = server_timelines().lock().unwrap();
        with_pushed(&chat_id, &mut timeline, asked);
        timelines.insert(chat_id.clone(), timeline.clone());
        kept_pages().lock().unwrap().insert(chat_id.clone(), asked);
    }
    let last_id = newest_ids(&timeline);
    keep_timeline(&chat_id);
    keep_on_disk(&client, generation, &chat_id, &timeline);
    let timeline = with_lies(&chat_id, timeline);
    let json = serde_json::to_string(&timeline)?;
    mark("load: serialize", serialize_watch.ms(), json.len() as i64);
    Ok((json, last_id, has_older))
}

/// The results page `shown` with the rows of `filled` (the same page with
/// whole messages and pictures) in place of the service's: each message or
/// picture row with the same conversation and id is replaced, wherever it
/// is now (a later page may have been added meanwhile). Whether any was.
fn fill_search_rows(shown: &mut serde_json::Value, filled: &serde_json::Value) -> bool {
    let mut changed = false;
    for k in ["messages", "images"] {
        let by_id: HashMap<(String, String), &serde_json::Value> = filled[k]["hits"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|h| {
                let s = |f: &str| h[f].as_str().unwrap_or_default().to_string();
                ((s("thread"), s("id")), h)
            })
            .collect();
        for h in shown["page"][k]["hits"]
            .as_array_mut()
            .into_iter()
            .flatten()
        {
            let s = |f: &str| h[f].as_str().unwrap_or_default().to_string();
            if let Some(f) = by_id.get(&(s("thread"), s("id")))
                && *h != **f
            {
                *h = (*f).clone();
                changed = true;
            }
        }
    }
    changed
}

/// How many messages fetch their pictures (and the rest they show) at once.
const LOCALIZE_AT_ONCE: usize = 8;

/// Keep a conversation's timeline on disk (`timeline_cache`), written off
/// the async workers; not once the timelines were cleared since
/// `generation` (a sign-out while it loaded).
fn keep_on_disk(
    client: &TeamsClient,
    generation: u64,
    key: &str,
    timeline: &[api::messages::MessageView],
) {
    let owner = client.self_mri().unwrap_or_default();
    let key = key.to_string();
    let newest = crate::timeline_cache::kept_part(&key, timeline);
    tokio::task::spawn_blocking(move || {
        crate::timeline_cache::save(generation, &key, &owner, &newest)
    });
}

/// A message's pictures, clip posters, recap thumbnails, custom emoji,
/// emoticons and file previews from the cache (fetched into it first).
async fn localize_message(client: &TeamsClient, m: &mut api::messages::MessageView) {
    for img in m.images.iter_mut() {
        match cached_image(client, img).await {
            Ok(path) => img.local_path = format!("file://{}", path.display()),
            Err(e) => tracing::warn!("image download failed: {}", short_error(&e)),
        }
    }
    localize_banner(client, m).await;
    localize_videos(client, m).await;
    localize_recap(client, m).await;
    localize_custom_emoji(client, m).await;
    localize_emoticons(m).await;
    localize_edit_images(m);
    localize_file_previews(client, m).await;
}

/// Fetch who waits in the lobby of the current meeting into callLobbyJson.
/// A roster update can say the lobby changed while the join is still
/// finishing (the organizer's first updates carry the lobby count before
/// the call is ours): then ask once the call is in place.
/// Lobby polls asked, and the latest that is shown or old (a roster update
/// makes every poll asked so far old): [`refresh_lobby`].
static LOBBY_POLLS_ASKED: AtomicU64 = AtomicU64::new(0);
static LOBBY_POLLS_SHOWN: AtomicU64 = AtomicU64::new(0);

async fn refresh_lobby(qt: cxx_qt::CxxQtThread<calling::qobject::CallBackend>) {
    // Polls go out without the call slot, so they can overlap: each is
    // numbered, and a list shows only if no later one (or a later roster
    // update, apply_roster) is shown already and the meeting that was
    // asked is still the one in the window.
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut asked = (0, String::new());
    let people = loop {
        if let Some(people) = outgoing_request(|call| {
            asked = (
                LOBBY_POLLS_ASKED.fetch_add(1, Ordering::SeqCst) + 1,
                call.call_id().to_string(),
            );
            call.lobby_request()
        })
        .await
        {
            break people;
        }
        if tokio::time::Instant::now() >= deadline {
            tracing::info!("lobby list: no meeting call to ask");
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    };
    match people {
        Ok(list) => {
            tracing::info!(waiting = list.len(), "lobby");
            let _ = qt.queue(move |mut this| {
                let (n, call) = asked;
                let current = this.rust().call_ids.placed.as_ref().map(|p| p.0.as_str());
                if current != Some(call.as_str())
                    || LOBBY_POLLS_SHOWN.fetch_max(n, Ordering::SeqCst) >= n
                {
                    return;
                }
                this.as_mut().rust_mut().lobby_people = list;
                this.as_mut().publish_lobby();
            });
        }
        Err(e) => tracing::warn!("lobby list failed: {}", short_error(&e)),
    }
}

/// A call event arrived: ring for a new invitation; anything else about
/// the current call is logged by shape (never by content) so call-end
/// signalling can be recognised.
/// The source ids of one of OST's own call events (`path`), if `json` is
/// one.
fn call_event_source_ids(json: &str, path: &str) -> Option<Vec<i64>> {
    let v = serde_json::from_str::<serde_json::Value>(json).ok()?;
    (v["callAgentPath"] == path).then(|| {
        v["body"]["sourceIds"]
            .as_array()
            .map(|a| a.iter().filter_map(serde_json::Value::as_i64).collect())
            .unwrap_or_default()
    })
}

/// Make sure the meeting's recorder is in the call, inviting it as Teams
/// does when it isn't, and wait (up to 20 s) for the roster to list it with
/// its command URL.
async fn ensure_recorder(meeting: &teams_cli::calling::recorder::Meeting) -> anyhow::Result<()> {
    if captions_has_recorder().await {
        return Ok(());
    }
    captions_add_recorder(meeting).await?;
    for _ in 0..80 {
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        if captions_has_recorder().await {
            tracing::info!("the meeting's recorder joined");
            return Ok(());
        }
    }
    anyhow::bail!("The meeting's recorder didn't join")
}

/// Whether a call event's callback tag (`tag`) is one this run never gave
/// a call: an earlier run's call, whose late events the kept chat endpoint
/// can bring (TASK-0707). Untagged events aren't.
fn event_of_another_run(tag: Option<&str>) -> bool {
    tag.is_some_and(|t| !teams_cli::calling::outgoing::call_tag_issued(t))
}

/// A call event's callback tag (`callTag`), if it has one.
fn event_call_tag(json: &str) -> Option<String> {
    if !json.contains("\"callTag\"") {
        return None;
    }
    serde_json::from_str::<serde_json::Value>(json)
        .ok()
        .and_then(|v| v["callTag"].as_str().map(str::to_string))
}

/// The call we may have shared our screen in went away for us (parked,
/// transferred, ended): nobody controls our screen from now on, the
/// remote-desktop session stops at once, and the window stops sharing
/// (its presenter state follows, `presenting_sharing_changed`).
fn shared_call_gone(qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>) {
    presenting::set_control_granted(false);
    teams_cli::calling::meeting_media::clear_control_role();
    let _ = qt.queue(|_| {
        if calling::call_sharing() {
            calling::set_call_sharing(false);
        }
    });
}

/// Teams' "Call was answered by <name>" end screen ("… elsewhere" with no
/// name; not for meetings).
fn show_answered_elsewhere(qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>, name: String) {
    tracing::info!(named = !name.is_empty(), "the call was answered elsewhere");
    let _ = qt.queue(move |_| {
        if calling::call_meeting() {
            return;
        }
        calling::set_call_answered_by(QString::from(name.trim()));
        // (a repeat of the last reason still shows its screen)
        calling::set_call_end_reason(QString::default());
        calling::set_call_end_reason(QString::from("acceptedElsewhere"));
    });
}

/// How long an answer refused as already taken waits for the call's end
/// saying who took it (it came 3 ms before the 412 on testpc2).
const ANSWER_LOST_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// After our answer failed: whether another device took the call first
/// (its end came, or comes within ANSWER_LOST_WAIT when the answer was
/// refused as taken). Either way the answer is no longer out.
async fn answer_lost(refused_as_taken: bool) -> bool {
    let wait = if refused_as_taken {
        ANSWER_LOST_WAIT
    } else {
        std::time::Duration::ZERO
    };
    let until = std::time::Instant::now() + wait;
    loop {
        {
            let mut slot = call_slot().lock().await;
            if std::mem::take(&mut slot.answer_lost) {
                return true;
            }
            if std::time::Instant::now() >= until {
                slot.answering = None;
                return false;
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// The re-offer answer held back now (TASK-1007): our own operations on the
/// call send it first ([`media_op`], [`queued_op`], [`queued_op_on`]).
static HELD_ANSWER: teams_cli::calling::reoffer_pace::HeldAnswer =
    teams_cli::calling::reoffer_pace::HeldAnswer::new();

/// A re-offer answered in the call's queue ([`on_call_event`]); `held`: its
/// answer was held back, and goes out now (no flush of itself).
async fn answer_reoffer_event(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    event: &serde_json::Value,
    held: bool,
) {
    if !held {
        HELD_ANSWER.flush().await;
    }
    // In the call's queue (after a re-offer or hold of ours still
    // out), the slot locked only to prepare and apply it: a new
    // offer's media connects without it.
    let auth = answered_call_auth().await;
    // Its outcome is shown only while the call it was for is shown (a
    // waiting call may be taken while the re-answer is out).
    let generation = call_generation();
    // The call this re-offer is for: the net is looked up on it, not on
    // whatever call the slot shows later (TASK-1007).
    let mut origin = None;
    let result = media_op_now(|slot, queue| {
        origin = Some(queue.clone());
        Some(match media_by_queue(slot, queue)? {
            MediaCall::Answered(call) => MediaOp::Answered(match loaded_auth(&auth) {
                Ok(auth) => call.answer_renegotiation_op(auth, event),
                Err(e) => Op::fail(e),
            }),
            MediaCall::Placed(call) => MediaOp::Placed(call.answer_renegotiation_op(event)),
        })
    })
    .await;
    let Some(result) = result else {
        return;
    };
    // A new offer moved the media to a new session (a meeting's after
    // a lobby admission): its media control plane starts empty, so ask
    // again for the cameras and the share the roster shows.
    let moved = event
        .pointer("/body/mediaNegotiation/mediaContent/newOffer")
        .and_then(|v| v.as_bool())
        == Some(true);
    match result {
        Ok(held) => {
            tracing::info!(held, moved, "re-offer answered");
            // Near Teams' limit on the leg's renegotiations: our camera
            // goes off, once, with a notice (TASK-1007).
            let net = match &origin {
                // Only while it's the call shown: the camera the net turns
                // off is the shown call's.
                Some(queue) => shown_media(&mut *call_slot().lock().await, queue)
                    .and_then(|c| c.reoffer_net_due()),
                None => None,
            };
            let _ = qt.queue(move |mut this| {
                if call_generation() != generation {
                    return;
                }
                calling::set_call_held_by_peer(held);
                if moved && calling::call_meeting() {
                    this.as_mut().apply_roster(Vec::new());
                }
                // Only a camera that's on goes off (one still starting is
                // left, and the next re-offer asks again); once per call:
                // spent on this call's own leg as it goes off, so a later
                // re-offer's turn, queued meanwhile, leaves it alone.
                if let Some(net) = net
                    && calling::call_camera_on()
                    && net.spend()
                {
                    tracing::warn!("re-offer: near Teams' renegotiation limit; camera off");
                    this.as_mut().toggle_camera();
                    this.as_mut().camera_off_for_call_limit();
                }
            });
        }
        Err(e) => tracing::warn!("re-offer not answered: {}", short_error(&e)),
    }
}

async fn on_call_event(qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>, json: &str) {
    *CALL_QT.lock().unwrap_or_else(|e| e.into_inner()) = Some(qt.clone());
    // A call started or ended on one of the account's devices (Teams'
    // ActiveCallStart / ActiveCallEnd, pushed as the call store's entry to
    // NGCallManagerWin): read the store again for the other-device banner,
    // as Teams does (TASK-0910). The event goes on as before.
    if api::active_calls::is_user_call_push(json) {
        tracing::info!(
            "a call started or ended on this account: calls on other devices read again"
        );
        let _ = qt.queue(|this| this.other_device_calls_changed());
    }
    // The event's callback tag, parsed once: which of our calls (the
    // consult, one we moved out of, the preheat, the kept or held main
    // meeting, the lobby return) it belongs to.
    let call_tag = event_call_tag(json);
    // A tag this process never gave a call belongs to a call of an earlier
    // run (the chat socket's endpoint is kept across runs, so Trouter can
    // bring its late events here): never this run's.
    if event_of_another_run(call_tag.as_deref()) {
        tracing::debug!(tag = ?call_tag, "event for a call tag this run never gave out");
        return;
    }
    // Each call's roster pushes, counted whoever they're for (the
    // preheat's too): whether that call's pushes reach us (TASK-0876).
    if let Some(tag) = call_tag.as_deref()
        && json.contains("conversation/rosterUpdate")
    {
        note_roster_push(tag);
    }
    // The consult call's events (its own callback tag): its end takes us
    // back to the held call; the rest is its own.
    if let Some(tag) = call_tag.clone() {
        let mut slot = call_slot().lock().await;
        if slot.consult_tag.as_deref() == Some(tag.as_str()) {
            if teams_cli::calling::incoming::is_call_end_event(json) {
                tracing::info!("the consult call ended");
                let resume = consult_ended(qt, &mut slot);
                drop(slot);
                if let Some(first) = resume {
                    resume_first(qt, &first).await;
                }
            }
            return;
        }
    }
    // Call waiting: the held call's events are its own, whatever they are
    // (call_waiting::held_event): none of the handlers below, all for the
    // call shown, sees them.
    if call_waiting::held_event(json, call_tag.as_deref()).await {
        return;
    }
    // An event for a call we moved out of (a meeting left for a breakout
    // room, or the room left for the meeting) is that call's, not ours.
    if call_slot()
        .lock()
        .await
        .is_left_call_event(call_tag.as_deref())
    {
        tracing::debug!(event = %json.chars().take(300).collect::<String>(), "event of a call we moved out of");
        return;
    }
    // The pre-join's preheated call: its watcher (preheat_for_prejoin)
    // reads its events; it isn't a call of ours until Join now.
    if let Some(tag) = call_tag.clone() {
        let mut slot = call_slot().lock().await;
        if let Some(p) = slot.preheat.as_mut().filter(|p| p.tag == tag) {
            if json.contains("breakoutDetails")
                && let Some(rooms) = teams_cli::calling::breakout::assigned_rooms(json)
            {
                tracing::info!(
                    rooms = rooms.len(),
                    open = rooms.iter().filter(|r| r.open).count(),
                    "pre-join: breakout rooms (kept for Join now)"
                );
                p.breakout = Some(serde_json::to_string(&rooms).unwrap_or_default());
            }
            // A compliance recorder starting or stopping before Join now:
            // kept with the call, shown when it is joined; while the call
            // is still being placed, kept for it (Preheat::early).
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(json) {
                match p.call.as_mut() {
                    Some(call) => call.note_compliance(&v),
                    None if json.contains("\"28:") => {
                        if p.early.len() >= PREHEAT_EARLY_KEPT {
                            p.early.remove(0);
                        }
                        p.early.push(v);
                    }
                    None => {}
                }
            }
            return;
        }
    }
    // The main meeting's conversation we keep while in a breakout room:
    // its updates (its meeting code, our assignments) and its end.
    if let Some(tag) = call_tag.clone() {
        let mut slot = call_slot().lock().await;
        if slot.kept_main.as_ref().is_some_and(|k| k.call_tag() == tag) {
            if teams_cli::calling::incoming::is_call_end_event(json) {
                tracing::info!("the main meeting's kept conversation ended");
                slot.kept_main = None;
            } else if let Some(k) = slot.kept_main.as_mut() {
                k.note_event(json);
                if json.contains("breakoutDetails")
                    && let Some(rooms) = teams_cli::calling::breakout::assigned_rooms(json)
                {
                    tracing::info!(
                        rooms = rooms.len(),
                        open = rooms.iter().filter(|r| r.open).count(),
                        "main meeting (kept): breakout rooms"
                    );
                }
            }
            return;
        }
    }
    // The main meeting we're going back to, held in its lobby while we
    // stay in the room: let in, it takes over and the room is left (Teams
    // leaves the room once the main meeting's call is connected).
    if let Some(tag) = call_tag.clone() {
        let mut slot = call_slot().lock().await;
        if let Some((pending, _, _)) = slot
            .lobby_return
            .as_mut()
            .filter(|(c, _, _)| c.call_tag() == tag)
        {
            if let Some(links) = teams_cli::calling::outgoing::leg_retarget(json) {
                // Not our call yet: what it sends is described once it is.
                let _ = pending.retarget(links);
            }
            // A recorder starting or stopping while we wait: kept with the
            // call and shown once it is let in, as the preheated call's
            // (Codex).
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(json) {
                pending.note_compliance(&v);
            }
            if teams_cli::calling::incoming::is_call_end_event(json) {
                tracing::info!("the main meeting's lobby call ended; staying in the room");
                slot.lobby_return = None;
                drop(slot);
                let _ = qt.queue(|mut this| {
                    this.as_mut()
                        .meeting_move_failed(QString::default(), QString::default())
                });
                return;
            }
            if let Some(update) = teams_cli::calling::outgoing::lobby_admission(json) {
                let Some((mut call, url, title)) = slot.lobby_return.take() else {
                    return;
                };
                call.admit_from_lobby(&update);
                let room = slot.outgoing.take();
                if let Some(r) = room.as_ref() {
                    slot.left_calls.push(r.call_id().to_string());
                    slot.left_tags.push(r.call_tag().to_string());
                }
                drop(slot);
                tracing::info!("let in from the main meeting's lobby; leaving the room");
                if let Some(r) = room {
                    runtime().spawn(leave_moved_from(r));
                }
                let _ = qt.queue(move |mut this| {
                    if let Some(link) = outgoing::MeetingLink::parse(&url.to_string()) {
                        this.as_mut().reset_meeting_view(&link, &url, &title, true);
                    }
                    calling::set_call_breakout_json(QString::default());
                    calling::set_call_breakout_room_json(QString::default());
                    calling::set_call_state(QString::from("connecting"));
                });
                seed_roster(qt, &call);
                let id = call.call_id().to_string();
                // The window's mute and audio (the room's) as it goes into
                // the slot, in the same lock (TASK-1131).
                let view = {
                    let mut slot = call_slot().lock().await;
                    as_window_shows(&call, false);
                    let view = JoinedView::of(&call);
                    window_shows_audio(call.audio_on());
                    slot.outgoing = Some(call);
                    view
                };
                let _ = qt.queue(move |mut this| {
                    this.as_mut().show_joined(view, false);
                    this.as_mut().unmute_as_shown(id, true);
                    this.as_mut().breakout_returned();
                });
            }
            return;
        }
    }
    // The held main meeting's events: its rooms (managed from the room
    // too) and its end; the room's window shows nothing else of it.
    if let Some(tag) = call_tag.clone() {
        let mut slot = call_slot().lock().await;
        if slot
            .held_main
            .as_ref()
            .is_some_and(|(c, _, _)| c.call_tag() == tag)
        {
            if teams_cli::calling::incoming::is_call_end_event(json) {
                tracing::info!("the held main meeting ended");
                slot.held_main = None;
                drop(slot);
                calling::held_main_compliance().clear();
                let _ = qt.queue(|_| calling::set_call_held_meeting_json(QString::default()));
                return;
            }
            // Its compliance recorders' newest states, kept with it until
            // the organizer returns (TASK-0642); those named only in
            // reduced form, asked about then (Codex).
            let event = serde_json::from_str::<serde_json::Value>(json).ok();
            if let (Some((c, _, _)), Some(event)) = (slot.held_main.as_mut(), event.as_ref()) {
                c.note_reduced_bots(event);
                // Its capability updates (Allow reactions, attendee
                // restrictions, the lock...): kept with it, so the way back
                // shows the meeting as it allows things now (TASK-0897).
                if c.apply_capability(event) {
                    tracing::info!("the held main meeting's capability changed");
                }
            }
            let recorders = event
                .as_ref()
                .map(teams_cli::calling::compliance::compliance_recordings)
                .unwrap_or_default();
            if !recorders.is_empty() {
                use teams_cli::calling::compliance;
                let mut held = calling::held_main_compliance();
                *held = compliance::window_json(&compliance::merged(
                    &compliance::bots_from_window_json(&held),
                    &recorders,
                ));
            }
            // (A recorder leaving, or back after leaving, as the call
            // shown's: Codex.)
            let reduced = event
                .as_ref()
                .map(teams_cli::calling::compliance::reduced_bots)
                .unwrap_or_default();
            {
                let mut held = calling::held_main_compliance();
                if let Some(v) = held_compliance_rejoins(&tag, &recorders, &reduced, &held) {
                    *held = v;
                }
            }
            // Your own role changing while it's held (a demotion, a
            // promotion): kept with it, so you come back as it has you now,
            // and its masking with you (TASK-0904, Codex).
            if let Some(delta) = teams_cli::calling::roster::roster_delta(json) {
                let mine = held_main_roster_self(delta, &crate::backend::user_mri_any_thread());
                if !mine.is_empty() {
                    let _ = qt.queue(move |mut this| {
                        teams_cli::calling::roster::apply(
                            &mut this.as_mut().rust_mut().held_self,
                            mine,
                        );
                    });
                }
            }
            if let Some(rooms) = teams_cli::calling::breakout::all_rooms(json) {
                drop(slot);
                let text = serde_json::to_string(&rooms).unwrap_or_default();
                let _ = qt.queue(move |_| {
                    calling::set_call_breakout_all_json(QString::from(text.as_str()))
                });
            }
            return;
        }
    }
    // A live meeting the Live meetings dialog watches.
    if json.contains("\"callAgentPath\":\"subscription/") && json.contains("\"callTag\"") {
        let mut map = watched_meetings().lock().await;
        let ended = json.contains("subscription/conversationEnd");
        let mut changed = false;
        for sub in map.values_mut() {
            if !sub.owns(json) {
                continue;
            }
            if ended {
                sub.roster.clear();
                changed = true;
            } else if sub.apply(json) {
                changed = true;
            }
        }
        if changed {
            let out = meeting_rosters_json(&map);
            CALENDAR.queue(move |c| {
                // identity_mask: meeting_rosters_shown masks them
                c.set_live_meeting_rosters_json(QString::from(meeting_rosters_shown(&out).as_str()))
            });
        }
        if map.values().any(|s| s.owns(json)) {
            return;
        }
    }
    // The chat call we watch: its roster changes, or it ends.
    if json.contains("\"callAgentPath\":\"subscription/") {
        tracing::debug!(event = %json.chars().take(1500).collect::<String>(), "watched call event");
        let mut w = watched_call().lock().await;
        let ended = json.contains("subscription/conversationEnd");
        let roster = match w.as_mut() {
            Some(sub) if ended => {
                sub.roster.clear();
                Some("[]".to_string())
            }
            Some(sub) => sub.apply(json).then(|| live_roster_json(sub)),
            None => None,
        };
        if let Some(json) = roster {
            let _ =
                qt.queue(move |_| calling::set_chat_live_roster_json(QString::from(json.as_str())));
        }
        return;
    }
    // A notification about a meeting (its kind and fields, never values).
    if json.contains("\"notificationType\"")
        && !json.contains("HuddleMeetingStart")
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(json)
    {
        let keys: Vec<&String> = v
            .as_object()
            .map(|o| o.keys().collect())
            .unwrap_or_default();
        tracing::info!(kind = %v["notificationType"], ?keys, "call notification");
    }
    if let Some(start) = teams_cli::calling::incoming::meeting_start(json) {
        tracing::info!(thread = %start.thread_id, "meeting started in a chat");
        CHAT.queue(move |c| {
            let chat = c.qt_thread();
            c.notify_meeting_start(start, chat);
        });
        return;
    }
    // Meeting reactions: show them on the sender's tile.
    // (PowerPoint Live's LiveInking messages come the same way.)
    if json.contains("\"LiveInking\"") && content_share::content_event(json, qt).await {
        return;
    }
    if let Some(reactions) = teams_cli::calling::roster::meeting_reactions(json) {
        for (mri, name, tone) in reactions {
            let _ = qt.queue(move |this| {
                this.meeting_reaction(
                    QString::from(mri.as_str()),
                    QString::from(name.as_str()),
                    i32::from(tone),
                )
            });
        }
        return;
    }
    // The meeting's speech recognition (the Transcript pane).
    if json.contains("\"callAgentPath\":\"ost/transcript/\"") {
        let rows = serde_json::from_str::<serde_json::Value>(json)
            .ok()
            .and_then(|v| v.get("body").map(teams_cli::calling::transcript::from_live))
            .unwrap_or_default();
        let captions = serde_json::from_str::<serde_json::Value>(json)
            .ok()
            .and_then(|v| {
                v.get("body")
                    .map(teams_cli::calling::transcript::results_from_live)
            })
            .unwrap_or_default();
        // The speech service's spoken-language check (TASK-0646).
        let mismatch = serde_json::from_str::<serde_json::Value>(json)
            .ok()
            .and_then(|v| {
                v.get("body")
                    .and_then(teams_cli::calling::transcript::language_mismatch)
            });
        if let Some((detected, current, speaker)) = mismatch {
            let differs = teams_cli::calling::transcript::language_differs(&detected, &current);
            let at = teams_cli::clock::now_ms();
            let _ = qt.queue(move |this| {
                // Teams asks whoever started the transcript, or the
                // meeting's organizer (the QML knows the role).
                let me = core_user_mri();
                let initiator = this
                    .rust()
                    .processing
                    .transcript
                    .as_deref()
                    .is_some_and(|u| u.eq_ignore_ascii_case(&me));
                // The locale Teams would offer, if it asks at all (a
                // language you read; not English in a code-switching
                // meeting).
                let saved: Vec<String> = Some(settings::setting("spokenLanguage"))
                    .filter(|l| !l.is_empty())
                    .into_iter()
                    .collect();
                let locale = teams_cli::calling::transcript::mismatch_locale(
                    &detected,
                    // The language the service says the meeting is in.
                    &current,
                    &saved,
                    &regional_in_effect().0,
                );
                let text = match locale {
                    Some(locale) if differs => serde_json::json!({"detected": detected, "current": current, "locale": locale,
                        "locales": teams_cli::calling::transcript::detected_locales(&detected),
                        "speaker": speaker, "initiator": initiator, "at": at}).to_string(),
                    _ => String::new(),
                };
                calling::set_call_language_mismatch(QString::from(text.as_str()));
            });
        }
        if !rows.is_empty() || !captions.is_empty() {
            let _ = qt.queue(move |mut this| {
                if !captions.is_empty() && calling::call_captions_on() {
                    this.as_mut().show_captions(captions);
                }
                if !rows.is_empty() {
                    this.show_transcript(rows, false);
                }
            });
        }
        return;
    }
    // Give / take control: the controller's input, and the protocol's
    // events (presenting.rs).
    if json.contains("\"callAgentPath\":\"ost/controlInput/\"") {
        if let Some(bytes) = serde_json::from_str::<serde_json::Value>(json)
            .ok()
            .and_then(|v| {
                v.pointer("/body/bytes")?.as_array().map(|a| {
                    a.iter()
                        .filter_map(|b| b.as_u64().map(|b| b as u8))
                        .collect::<Vec<u8>>()
                })
            })
        {
            presenting::control_input(bytes);
        }
        return;
    }
    if json.contains("\"callAgentPath\":\"ost/screenControl/\"") {
        if let Some(body) = serde_json::from_str::<serde_json::Value>(json)
            .ok()
            .and_then(|v| v.get("body").cloned())
        {
            let _ = qt.queue(move |this| this.screen_control_event(body));
        }
        return;
    }
    // A signer's "actively signing" event (Sign language mode).
    if json.contains("\"callAgentPath\":\"ost/signLanguage/\"") {
        let body = serde_json::from_str::<serde_json::Value>(json)
            .ok()
            .and_then(|v| v.get("body").cloned());
        let source = body
            .as_ref()
            .and_then(|b| b.get("sourceId")?.as_u64())
            .and_then(|s| u32::try_from(s).ok());
        let detected = body.as_ref().and_then(|b| b.get("signDetected")?.as_bool());
        if let (Some(source), Some(detected)) = (source, detected) {
            let _ = qt.queue(move |mut this| {
                let mri = this
                    .rust()
                    .roster
                    .iter()
                    .find(|p| p.data_sources.contains(&i64::from(source)))
                    .map(|p| p.id.clone());
                match mri {
                    Some(mri) => this.as_mut().set_signing(&mri, detected),
                    None => tracing::debug!(
                        source,
                        "sign language event from a source not in the roster"
                    ),
                }
            });
        }
        return;
    }
    // Someone's real-time text (Teams' RTT on the data channel).
    if json.contains("\"callAgentPath\":\"ost/rtt/\"") {
        let body = serde_json::from_str::<serde_json::Value>(json)
            .ok()
            .and_then(|v| v.get("body").cloned());
        let source = body.as_ref().and_then(|b| b.get("sourceId")?.as_u64());
        let text = body
            .as_ref()
            .and_then(|b| b.get("s")?.as_str().map(str::to_string));
        if let (Some(source), Some(text)) = (source.and_then(|s| u32::try_from(s).ok()), text) {
            let own = call_slot()
                .lock()
                .await
                .outgoing
                .as_ref()
                .and_then(|c| c.data_source_id());
            let _ = qt.queue(move |mut this| this.as_mut().receive_rtt(source, text, own));
        }
        return;
    }
    // The media processor asks for a stream we send (someone started
    // watching our screen): its limits, and a keyframe.
    let requests = teams_cli::calling::meeting_media::video_control_requests(json);
    if !requests.is_empty() {
        let slot = call_slot().lock().await;
        for (source, params) in &requests {
            tracing::info!(source, params, "video control request");
            match (slot.outgoing.as_ref(), slot.active.as_ref()) {
                (Some(call), _) => call.control_video(*source, params),
                (None, Some(call)) => call.control_video(*source, params),
                (None, None) => {}
            }
        }
        return;
    }
    // Who speaks now: the people whose audio sources are in the mix.
    if let Some(ids) = call_event_source_ids(json, "ost/activeSpeakers/") {
        let _ = qt.queue(move |this| {
            let mris: Vec<&str> = this
                .rust()
                .roster
                .iter()
                .filter(|p| p.audio_source.is_some_and(|a| ids.contains(&a)))
                .map(|p| p.id.as_str())
                .collect();
            let json = serde_json::to_string(&mris).unwrap_or_else(|_| "[]".into());
            if calling::call_speaking_json().to_string() != json {
                tracing::debug!(speaking = %json, "voice levels");
                calling::set_call_speaking_json(QString::from(json.as_str()));
            }
        });
        return;
    }
    // The media processor's dominant speaker: whose audio source it is.
    if let Some(ids) = call_event_source_ids(json, "ost/dominantSpeakers/") {
        let _ = qt.queue(move |this| {
            // The whole history, most recent first, as people (Teams'
            // stage ranks speakers by it); the first is the speaker.
            let mut mris: Vec<String> = Vec::new();
            for id in &ids {
                if let Some(p) = this
                    .rust()
                    .roster
                    .iter()
                    .find(|p| p.audio_source == Some(*id))
                    && !mris.contains(&p.id)
                {
                    mris.push(p.id.clone());
                }
            }
            let mri = mris.first().cloned().unwrap_or_default();
            if calling::call_speaker_mri().to_string() != mri {
                calling::set_call_speaker_mri(QString::from(mri.as_str()));
            }
            let json = serde_json::to_string(&mris).unwrap_or_else(|_| "[]".into());
            if calling::call_speakers_json().to_string() != json {
                calling::set_call_speakers_json(QString::from(json.as_str()));
            }
        });
        return;
    }
    // The lobby count changed: ask who waits there (Teams does the same).
    if teams_cli::calling::roster::lobby_count(json).is_some() {
        let qt2 = qt.clone();
        runtime().spawn(async move { refresh_lobby(qt2).await });
    }
    // The breakout room we're in (closed, may we go back, where to).
    if json.contains("breakoutRoomProperties")
        && let Some(state) = teams_cli::calling::breakout::room_state(json)
    {
        let text = serde_json::to_string(&state).unwrap_or_default();
        tracing::info!(
            closed = state.closed,
            allow_return = state.allow_return,
            "in a breakout room"
        );
        let _ =
            qt.queue(move |_| calling::set_call_breakout_room_json(QString::from(text.as_str())));
    }
    // The meeting's rooms, as its organizer sees them.
    if json.contains("allBreakoutRooms")
        && let Some(rooms) = teams_cli::calling::breakout::all_rooms(json)
    {
        let text = serde_json::to_string(&rooms).unwrap_or_default();
        tracing::info!(
            rooms = rooms.len(),
            open = rooms.iter().filter(|r| r.open).count(),
            "meeting breakout rooms"
        );
        let _ =
            qt.queue(move |_| calling::set_call_breakout_all_json(QString::from(text.as_str())));
    }
    // Breakout rooms assigned to us (opened, closed, changed).
    if json.contains("breakoutDetails")
        && let Some(rooms) = teams_cli::calling::breakout::assigned_rooms(json)
    {
        let text = serde_json::to_string(&rooms).unwrap_or_default();
        tracing::info!(
            rooms = rooms.len(),
            open = rooms.iter().filter(|r| r.open).count(),
            "breakout rooms"
        );
        let _ = qt.queue(move |_| calling::set_call_breakout_json(QString::from(text.as_str())));
    }
    // Waiting in a lobby: once an organizer writes, the lobby chat thread
    // arrives (activeModalities.groupChat.lobbyThreadId) and Teams offers
    // its Lobby chat.
    if json.contains("lobbyThreadId")
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(json)
        && let Some(id) = v
            .pointer("/body/activeModalities/groupChat/lobbyThreadId")
            .and_then(|t| t.as_str())
            .filter(|t| t.starts_with("19:"))
    {
        let id = id.to_string();
        tracing::info!("lobby chat thread from the call");
        let _ = qt.queue(move |_| {
            if calling::call_lobby_thread().to_string() != id {
                calling::set_call_lobby_thread(QString::from(id.as_str()));
            }
        });
    }
    // Our leg moved to another call (the lobby handed us to the meeting):
    // hang-up, hold, sharing and media descriptions now go to the new leg,
    // which is told what our camera and screen send (a camera turned on
    // while the leg moved included).
    // A 1:1 call moved to Teams' mixer by a hold (TASK-0504): the mixer's
    // acknowledgement (its callLeg null) brings an updateMediaDescriptions
    // link; from now on our camera and screen are described to the mixer,
    // as in a meeting, or it forwards neither (a re-offered share is
    // answered, but never reaches the other side).
    if let Some(link) = teams_cli::calling::outgoing::processor_media_descriptions(json) {
        let mut guard = call_slot().lock().await;
        let slot = &mut *guard;
        let newly = match (slot.outgoing.as_mut(), slot.active.as_mut()) {
            (Some(call), _) => call.adopt_media_descriptions(link),
            (None, Some(call)) => call.adopt_media_descriptions(link),
            _ => false,
        };
        // What we send now (a camera or share already on, or nothing) is
        // described to it at once.
        if newly {
            tracing::info!("describing our media to Teams' mixer");
            let describe = describe_of(slot);
            drop(guard);
            if let Err(e) = describe_media(describe).await {
                tracing::warn!("media descriptions (mixer): {}", short_error(&e));
                // Live (OST to OST): the side whose move is acknowledged
                // first is refused while the other's is still under way
                // (406, 491 "Escalation in progress"); a moment later the
                // mixer takes it.
                runtime().spawn(async {
                    for _ in 0..5 {
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                        let describe = {
                            let guard = call_slot().lock().await;
                            let describes = guard
                                .outgoing
                                .as_ref()
                                .map(|c| c.describes_media())
                                .or_else(|| guard.active.as_ref().map(|c| c.describes_media()))
                                .unwrap_or(false);
                            if !describes {
                                return;
                            }
                            describe_of(&guard)
                        };
                        match describe_media(describe).await {
                            Ok(()) => {
                                tracing::info!("media descriptions (mixer): taken on retry");
                                return;
                            }
                            Err(e) => {
                                tracing::info!(
                                    "media descriptions (mixer), retrying: {}",
                                    short_error(&e)
                                )
                            }
                        }
                    }
                });
            }
        }
    }
    if let Some(links) = teams_cli::calling::outgoing::leg_retarget(json) {
        let mut slot = call_slot().lock().await;
        if let Some(call) = slot.outgoing.as_mut()
            && call.retarget(links)
        {
            let (camera, sharing) = (call.camera_on(), call.is_sharing());
            tracing::info!(
                camera,
                sharing,
                "describing our media to the moved call leg"
            );
            // The meeting wasn't told: what we send stops, as a camera or
            // share the old leg refused would have (toggle_camera,
            // offer_capture).
            let request = call.describe_media_request(camera, sharing);
            let queue = call.queue().clone();
            let generation = call_generation();
            // A camera or share turn after this (stopped, or another
            // started) is newer than what this description was of: its
            // failure leaves that alone.
            let camera_turn = CAMERA_TURNS.load(Ordering::SeqCst);
            let share_turn = SHARE_TURNS.load(Ordering::SeqCst);
            drop(slot);
            if let Err(e) = request.await {
                tracing::warn!("media descriptions (moved leg): {}", short_error(&e));
                let camera = camera && CAMERA_TURNS.load(Ordering::SeqCst) == camera_turn;
                let sharing = sharing && SHARE_TURNS.load(Ordering::SeqCst) == share_turn;
                if let Some(call) = outgoing_by_queue(&mut *call_slot().lock().await, &queue) {
                    if camera {
                        let _ = call.set_camera(false, None);
                    }
                    if sharing {
                        call.stop_share();
                    }
                }
                let _ = qt.queue(move |mut this| {
                    // Shown only while that call is still the one shown,
                    // and no newer camera or share turn came.
                    if call_generation() != generation {
                        return;
                    }
                    let camera = camera && CAMERA_TURNS.load(Ordering::SeqCst) == camera_turn;
                    let sharing = sharing && SHARE_TURNS.load(Ordering::SeqCst) == share_turn;
                    if camera {
                        this.as_mut().show_call_camera(false);
                    }
                    if sharing {
                        calling::set_call_sharing(false);
                    }
                    let text = if sharing {
                        tr("Couldn't share your content")
                    } else {
                        tr("Your camera failed")
                    };
                    if camera || sharing {
                        core_status(QString::from(text.as_str()));
                    }
                });
            }
        }
    }
    // Admitted from the lobby: the call modality arrives with the
    // conversation's links; Teams then shows the meeting.
    if let Some(update) = teams_cli::calling::outgoing::lobby_admission(json) {
        let admitted = match call_slot().lock().await.outgoing.as_mut() {
            Some(call) if call.in_lobby() => {
                call.admit_from_lobby(&update);
                // The meeting's own facts come with the admission (the
                // lobby's join answer had none): an event's, and Q&A.
                let event = event_json(&call.event(), "", "");
                // Muted: told again now we're in (told in the lobby, the
                // meeting may not show it once we're let in: TASK-1131).
                let tell = call.is_muted().then(|| call.publish_mute_request(true));
                Some((
                    call.capability(),
                    call.can_send_video(),
                    call.can_share(),
                    event,
                    call.thread().to_string(),
                    tell,
                ))
            }
            _ => None,
        };
        if let Some((cap, can_video, can_share, event, thread, tell)) = admitted {
            if let Some(tell) = tell {
                runtime().spawn(async move {
                    if let Err(e) = tell.await {
                        tracing::warn!("mute state after the admission: {}", short_error(&e));
                    }
                });
            }
            let _ = qt.queue(move |mut this| {
                // Joined by the meeting's ID while the lobby held us: its
                // chat is known now.
                this.as_mut().adopt_meeting_chat(&thread);
                // Connected now: Teams' answer to joining (TASK-0894).
                if !cap.live_chat {
                    let chat = calling::call_thread_id().to_string();
                    calling::wake_meeting_chat_on_join(if chat.is_empty() {
                        &thread
                    } else {
                        &chat
                    });
                }
                this.as_mut().show_capability(cap, false);
                calling::set_call_can_video(can_video);
                calling::set_call_can_share(can_share);
                calling::set_call_event_json(QString::from(event.as_str()));
                calling::set_call_state(QString::from("connected"));
            });
        }
    }
    // The meeting's call recorder started or stopped its transcript
    // (Teams' AI indicator turns on and off with it).
    if json.contains("conversation/rosterUpdate") || json.contains("MeetingGroupStatus") {
        interpreter_roster(qt, json).await;
    }
    if json.contains("conversation/rosterUpdate")
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(json)
    {
        let changed = {
            let mut slot = call_slot().lock().await;
            if let Some(call) = slot.outgoing.as_mut() {
                call.apply_processing(&v).then(|| call.processing())
            } else {
                // A meeting we were invited into (a Teams Room's): its
                // recorder, for captions.
                slot.active
                    .as_mut()
                    .and_then(|call| call.apply_processing(&v).then(|| call.processing()))
            }
        };
        if let Some(p) = changed {
            tracing::info!(?p, "call recorder processing changed");
            let _ = qt.queue(move |mut this| this.as_mut().show_processing(p));
        }
        // A town hall's stream: our place in it, and the stream on offer.
        let stream = call_slot().lock().await.outgoing.as_mut().and_then(|call| {
            call.apply_stream(&v)
                .then(|| (call.stream().cloned(), call.in_lobby()))
        });
        if let Some((choice, lobby)) = stream {
            update_stream(choice, lobby, qt.clone());
        }
    }
    // Content-sharing sessions (Whiteboard, PowerPoint Live, Excel Live,
    // Annotate): ours starting, others' updates and ends.
    if content_share::content_event(json, qt).await {
        return;
    }
    // The meeting's answer to "Call me", or to adding a room (Teams' join
    // with a room).
    if (json.contains("conversation/addParticipantSuccess")
        || json.contains("conversation/addParticipantFailure"))
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(json)
    {
        tracing::debug!(event = %json.chars().take(1500).collect::<String>(), "add participant outcome");
        let mut slot = call_slot().lock().await;
        // Merge Calls' add of the held person (Teams leaves the held call
        // only once it's in).
        if call_waiting::merge_outcome(&mut slot, &v).is_some() {
            return;
        }
        // Someone invited from the People pane answered, or couldn't be
        // reached.
        let calls = &mut *slot;
        let invited = match (calls.active.as_mut(), calls.outgoing.as_mut()) {
            (Some(call), _) => call.invite_outcome(&v),
            (None, Some(call)) => call.invite_outcome(&v),
            _ => None,
        };
        if let Some((mri, outcome)) = invited {
            drop(slot);
            match &outcome {
                Ok(()) => tracing::info!("the person invited joined the call"),
                Err(text) => tracing::info!(%text, "the person invited wasn't added"),
            }
            // Not added: Teams' row says why (Declined / No response /
            // Adding failed) with Retry, while they leave the roster.
            let reason = outcome
                .is_err()
                .then(|| teams_cli::calling::phone_audio::invite_failure_reason(&v, &mri))
                .flatten();
            let _ = qt.queue(move |mut this| match reason {
                Some(r) => this.as_mut().invite_failed(&mri, r),
                None => this.as_mut().invite_ended(&mri),
            });
            return;
        }
        if let Some(call) = slot.outgoing.as_mut()
            && let Some(outcome) = call.room_outcome(&v)
        {
            drop(slot);
            let (ok, text) = match outcome {
                Ok(mri) => {
                    tracing::info!(room = %mri, "the room joined the meeting");
                    (true, String::new())
                }
                Err(text) => {
                    tracing::info!(%text, "adding the room failed");
                    (false, text)
                }
            };
            let _ = qt.queue(move |mut this| {
                this.as_mut()
                    .room_add_result(ok, QString::from(text.as_str()))
            });
            return;
        }
        if let Some(call) = slot.outgoing.as_mut()
            && let Some(outcome) = call.call_me_outcome(&v)
        {
            let shown = PHONE_NUMBER.lock().map(|n| n.clone()).unwrap_or_default();
            let (json, mri) = match outcome {
                Ok(mri) => {
                    tracing::info!("call me: the phone joined");
                    (phone_json(call, "connected", &shown, ""), mri)
                }
                Err(text) => {
                    tracing::info!(%text, "call me failed");
                    (phone_json(call, "failed", &shown, &text), String::new())
                }
            };
            let connected = !mri.is_empty();
            let _ = qt.queue(move |mut this| {
                this.as_mut().rust_mut().phone_mri = mri;
                calling::set_call_phone_json(QString::from(json.as_str()));
                // Teams mutes the computer's mic and speaker once the
                // phone carries the meeting's audio.
                if connected {
                    if !calling::call_muted() {
                        this.as_mut().toggle_mute();
                    }
                    this.as_mut().use_no_audio();
                }
            });
            return;
        }
    }
    // The meeting's recording consent, or our answer to it.
    if (json.contains("recordingConsentDetails")
        || json.contains("meetingCapability")
        || json.contains("onsentToRecording"))
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(json)
    {
        let changed = call_slot().lock().await.outgoing.as_mut().and_then(|call| {
            call.apply_recording_consent(&v)
                .then(|| call.recording_consent())
        });
        if let Some(state) = changed {
            tracing::info!(?state, "recording consent changed");
            let _ = qt.queue(move |mut this| this.as_mut().show_recording_consent(state));
        }
    }
    // The meeting locked or unlocked, or changed what attendees may do.
    if json.contains("conversationUpdate")
        || json.contains("meetingCapability")
        || json.contains("layoutDetails")
    {
        tracing::debug!(event = %json.chars().take(3000).collect::<String>(), "conversation update");
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(json) {
            // Someone in a 1:1 call with us invited a third person: the
            // conversation turns multi-party on its group chat, and Teams
            // shows it as a group call.
            // A chat's call we joined names itself a group call (not a
            // Meet now meeting): its People pane invites as Teams' does.
            if json.contains("conversation/conversationUpdate")
                && teams_cli::calling::incoming::is_group_call(&v)
            {
                let _ = qt.queue(|_| {
                    if calling::call_meeting()
                        && !calling::call_group()
                        && !calling::call_scheduled()
                        && !calling::call_adhoc_meeting()
                        && !calling::call_test()
                    {
                        tracing::info!("the call is a group call");
                        calling::set_call_group(true);
                    }
                });
            }
            if let Some(thread) = teams_cli::calling::incoming::escalated_to(&v) {
                let _ = qt.queue(move |mut this| {
                    if !calling::call_meeting() && calling::call_state().to_string() == "connected"
                    {
                        tracing::info!("the 1:1 call became a group call");
                        this.as_mut().call_escalated(&thread, "");
                    }
                });
            }
            let changed = call_slot()
                .lock()
                .await
                .outgoing
                .as_mut()
                .and_then(|call| call.apply_capability(&v).then(|| call.capability()));
            if let Some(cap) = changed {
                tracing::info!(?cap, "meeting capability changed");
                let _ = qt.queue(move |mut this| this.as_mut().show_capability(cap, true));
            }
            // Interpreter turned on or off, or its language groups changed.
            let interp = call_slot().lock().await.outgoing.as_mut().and_then(|call| {
                call.apply_interpretation(&v)
                    .then(|| call.interpretation().clone())
            });
            if let Some(m) = interp {
                tracing::info!(?m, "interpreter: the meeting's state");
                interpreter_meeting_changed(qt, m).await;
            }
            // A town hall or webinar started or ended for attendees.
            let event = call_slot()
                .lock()
                .await
                .outgoing
                .as_mut()
                .and_then(|call| call.apply_event(&v).then(|| call.event()));
            if let Some(e) = event {
                let text = event_json(&e, "", "");
                let _ =
                    qt.queue(move |_| calling::set_call_event_json(QString::from(text.as_str())));
            }
            // The meeting's notes were made or claimed.
            if let Some(d) = [
                "/body/meetingDetails/collabDetails",
                "/meetingDetails/collabDetails",
                "/conversationUpdate/meetingDetails/collabDetails",
            ]
            .iter()
            .find_map(|p| v.pointer(p))
            {
                let resources = d
                    .get("resources")
                    .and_then(|r| r.as_array())
                    .map(|r| r.len())
                    .unwrap_or(0);
                // Who the call elected (ids and status only).
                let leaders: Vec<String> = d
                    .get("collabLeaders")
                    .and_then(|l| l.as_array())
                    .into_iter()
                    .flatten()
                    .map(|l| {
                        format!(
                            "{}:{}:{}",
                            l["type"].as_str().unwrap_or(""),
                            l.pointer("/participant/id")
                                .and_then(|x| x.as_str())
                                .unwrap_or(""),
                            l["status"]
                        )
                    })
                    .collect();
                tracing::info!(
                    resources,
                    ?leaders,
                    notes = teams_cli::calling::meeting_notes::collab_notes_location(&v).is_some(),
                    "meeting: collab details"
                );
                tracing::debug!(details = %teams_cli::calling::meeting_notes::debug_summary(&v), "meeting: notes states");
            }
            let notes = call_slot().lock().await.outgoing.as_mut().and_then(|call| {
                call.apply_notes(&v)
                    .then(|| call.notes().resource_uri.clone())
            });
            if let Some(uri) = notes {
                tracing::info!(shared = !uri.is_empty(), "meeting notes changed");
                let _ = qt.queue(move |_| calling::set_call_notes_url(QString::from(uri.as_str())));
                // As Teams' Notes panel (its load and create flows): while
                // the notes are open, whenever the call names you
                // auto-elected (status 0) you acknowledge it, also after
                // you shared your link.
                if NOTES_OPEN.load(Ordering::Relaxed) {
                    let claim = call_slot().lock().await.outgoing.as_ref().and_then(|call| {
                        let me = call.my_endpoint().0;
                        let elected = call.notes().leaders.as_ref().is_some_and(|l| {
                            l.iter()
                                .any(|x| x.status == 0 && x.id.eq_ignore_ascii_case(&me))
                        });
                        elected.then(|| {
                            call.publish_meeting_states_request(
                                call.notes().claim(),
                                "Meeting notes claim",
                            )
                        })
                    });
                    if let Some(claim) = claim {
                        match claim.await {
                            Ok(()) => {
                                tracing::info!("meeting notes: acknowledged the election")
                            }
                            Err(e) => {
                                tracing::info!("meeting notes: acknowledging: {}", short_error(&e))
                            }
                        }
                    }
                }
            }
            // The meeting's dial-in or PSTN capability changed.
            let phone = {
                let mut slot = call_slot().lock().await;
                slot.outgoing.as_mut().and_then(|call| {
                    call.apply_phone_audio(&v).then(|| {
                        let p = call.phone_audio();
                        tracing::info!(available = p.available, "phone audio changed");
                        (p, call.dial_in().map(|d| d.to_json()))
                    })
                })
            };
            if let Some((p, dial)) = phone {
                let _ = qt.queue(move |_| {
                    let mut j: serde_json::Value =
                        serde_json::from_str(&calling::call_phone_json().to_string())
                            .unwrap_or_else(|_| serde_json::json!({}));
                    j["available"] = p.available.into();
                    j["dialIn"] = p.dial_in.into();
                    j["dialOut"] = p.dial_out.into();
                    j["dial"] = dial.unwrap_or(serde_json::Value::Null);
                    calling::set_call_phone_json(QString::from(j.to_string().as_str()));
                });
            }
            // The meeting timer changed (someone's start, pause, …).
            let timers = call_slot()
                .lock()
                .await
                .outgoing
                .as_mut()
                .and_then(|call| call.apply_timer(&v).then(|| call.timers().clone()));
            if let Some(t) = timers {
                tracing::info!(
                    state = t.adhoc.state(),
                    sequence = t.sequence,
                    "meeting timer changed"
                );
                let _ = qt.queue(move |mut this| {
                    // Teams' clock skew: measured from live updates.
                    if let Some(stamp) = t.stamp_ms {
                        this.as_mut().rust_mut().timer_skew_ms = teams_cli::clock::now_ms() - stamp;
                    }
                    this.as_mut().show_timers(t, true);
                });
            }
        }
    }
    // The meeting muting (or unmuting) us: Teams mutes you when the
    // meeting does, and opens the mic once a requested unmute goes through.
    calling::own_server_mute(qt, json).await;
    // Teams' test call ends once the Echo bot, having played your
    // recording back, leaves.
    if let Some(active) = teams_cli::calling::echo_report::echo_bot_active(json) {
        let ended = match echo_watch()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
        {
            Some(w) if active => {
                w.bot_seen = true;
                false
            }
            Some(w) => w.bot_seen,
            None => false,
        };
        tracing::info!(active, ended, "Echo bot");
        if ended {
            let _ = qt.queue(|mut this| this.as_mut().hang_up());
        }
    }
    // The result of our Mute participant / Mute all (the muteUnmuteAsync
    // callback): they show muted at once, as Teams marks them.
    // A property update's result: a rename the service took (202) but
    // then refused is Teams' "Couldn't update display name.".
    if let Some(results) = teams_cli::calling::outgoing::property_results(json) {
        for r in results.iter().filter(|r| r.key == "displayNameOverride") {
            tracing::info!(ok = r.ok, phrase = %r.phrase, "rename result");
            if take_pending_rename(&r.operation_id) && !r.ok {
                let _ = qt.queue(|_| {
                    core_status(QString::from(tr("Couldn't update display name.").as_str()))
                });
            }
        }
        return;
    }
    if let Some(muted) = teams_cli::calling::outgoing::muted_by_async_result(json) {
        tracing::info!(muted = muted.len(), "mute result");
        if !muted.is_empty() {
            let _ = qt.queue(move |this| this.show_server_muted(&muted));
        }
        return;
    }
    // The compliance-recording bots' states (TASK-0642): Teams' org-policy
    // recording notice.
    let event = serde_json::from_str::<serde_json::Value>(json).ok();
    // The call the event's recorders are kept under: its own callback tag,
    // else the call shown's (a rosterUpdate names none); "" while the
    // joined call isn't stored yet (the lookup files those under it once
    // it is: rekey_compliance).
    let compliance_key = match call_tag.clone() {
        Some(t) => t,
        None if event
            .as_ref()
            .is_some_and(|v| v.pointer("/body/participants").is_some()) =>
        {
            compliance_call_key(&*call_slot().lock().await).unwrap_or_default()
        }
        None => String::new(),
    };
    if let Some(bots) = event
        .as_ref()
        .map(teams_cli::calling::compliance::compliance_recordings)
        .filter(|b| !b.is_empty())
    {
        // (A recorder leaving: asked about anew if it comes back; Codex.)
        let left: Vec<String> = bots
            .iter()
            .filter(|b| b.state == "Left")
            .map(|b| b.bot.clone())
            .collect();
        note_compliance_departures(&compliance_key, &left);
        let said: Vec<String> = bots.iter().map(|b| b.bot.clone()).collect();
        compliance_resolved(&compliance_key, &said);
        publish_compliance(qt, bots);
    }
    // A bot named only in its reduced form (no endpoints, so no recording
    // state): its full entry may never follow (measured live), so the
    // participant list is asked once per bot per call (AC #6). Whichever
    // comes first, the merge keeps each bot's newest state once.
    // (Measured live, TASK-0642 AC #6: the reduced entry comes about
    // 0.1 s after the join's answer, before the joined call is in the
    // slot; so it's asked about once that call is, off the event path.)
    if let Some(reduced) = event
        .as_ref()
        .map(teams_cli::calling::compliance::reduced_bots)
        .filter(|r| !r.is_empty())
    {
        // A recorder back after leaving (named reduced again): its
        // departure's state goes, so the new answer counts (Codex).
        let back = compliance_returns(&compliance_key, &reduced);
        if !back.is_empty() {
            let _ = qt.queue(move |_| {
                use teams_cli::calling::compliance;
                let held = calling::call_compliance_json().to_string();
                let v = compliance::window_json(&compliance::rejoined(
                    &compliance::bots_from_window_json(&held),
                    &back,
                ));
                if held != v {
                    calling::set_call_compliance_json(QString::from(v.as_str()));
                }
            });
        }
        tracing::info!(
            bots = reduced.len(),
            tagged = call_tag.is_some(),
            "compliance: recorders named only in reduced form"
        );
        note_compliance_unresolved(&compliance_key, &reduced);
        let (qt, tag) = (qt.clone(), call_tag.clone());
        runtime().spawn(async move { fetch_compliance_of_call(&qt, reduced, tag).await });
    }
    if let Some(delta) = teams_cli::calling::roster::roster_delta(json) {
        tracing::info!(changes = delta.len(), "roster update");
        for p in delta.iter().filter(|p| p.room) {
            tracing::info!(room = %p.id, name = %p.name, active = p.active, "roster: a Teams Rooms device (deviceType room)");
        }
        // Keep each call's merge legs (for a silent merge) up to date.
        let legs = teams_cli::calling::outgoing::roster_legs(json);
        if !legs.is_empty() {
            let mut slot = call_slot().lock().await;
            slot.roster_legs.extend(legs);
            if let Some(c) = slot.active.as_mut() {
                c.note_roster_legs(json);
            }
            if let Some(c) = slot.outgoing.as_mut() {
                c.note_roster_legs(json);
            }
            if let Some(c) = slot.consult.as_mut() {
                c.note_roster_legs(json);
            }
        }
        let _ = qt.queue(move |mut this| {
            note_live_roster(&delta);
            if !calling::call_meeting() {
                // A 1:1 call: the roster tells when the other person holds.
                let me = core_user_mri().to_ascii_lowercase();
                let changed: Vec<_> = delta
                    .iter()
                    .filter(|p| p.id != me && p.id.starts_with("8:"))
                    .collect();
                if let Some(p) = changed.first() {
                    let held = p.active && p.on_hold;
                    if held != calling::call_held_by_peer() {
                        tracing::info!(held, "peer hold state");
                        calling::set_call_held_by_peer(held);
                        // Their hold ends our share, as Teams desktop's
                        // share ends at ours (TASK-0538). On Teams' mixer
                        // it comes only here (no re-offer holds us).
                        if held && calling::call_sharing() {
                            tracing::info!("our share ended with the other side's hold");
                            calling::set_call_sharing(false);
                            runtime().spawn(async {
                                if let Err(e) = stop_screen().await {
                                    tracing::warn!("share: {}", short_error(&e));
                                }
                            });
                        }
                    }
                    // After a hold the call runs on Teams' mixer as a
                    // meeting session: their screen is asked for there by
                    // its source (a no-op peer to peer), TASK-0504.
                    if p.streams_known {
                        let peer = (*p).clone();
                        this.as_mut().one_to_one_streams(peer);
                    }
                }
                return;
            }
            let me = core_user_mri().to_ascii_lowercase();
            // Our own hand as the meeting sees it (also lowered by others).
            if let Some(p) = delta.iter().find(|p| p.id == me) {
                // A raise or lower still waiting for the meeting shows as
                // asked until the roster agrees (or 10 s pass).
                let (raised, pending) =
                    calling::hand_after_roster(p.hand.is_some(), this.rust().hand_pending);
                this.as_mut().rust_mut().roster_hand = p.hand.is_some();
                this.as_mut().rust_mut().hand_pending = pending;
                if raised != calling::call_hand_raised() {
                    calling::set_call_hand_raised(raised);
                }
                let id = p.hand.clone().filter(|h| h != "raised");
                runtime().spawn(async move {
                    if let Some(call) = call_slot().lock().await.outgoing.as_mut() {
                        call.note_hand(id);
                    }
                });
            }
            this.as_mut().apply_roster(delta);
        });
        return;
    }
    // Someone we consulted with transferred their caller to us: the new
    // call replaces our call with them, answered at once (Teams'
    // replacementRequested). The replaced call's end is not ours.
    if let Some(call) = teams_cli::calling::incoming::replacement_invitation(json) {
        tracing::info!("call replaced by a transferred call");
        let mut slot = call_slot().lock().await;
        let old = slot.active.as_ref().map(|c| (c.peer_id(), c.call_id()));
        if let Some((peer, id)) = old {
            slot.replaced_peer = peer;
            slot.left_calls.extend(id);
        }
        // The new call is answered (untagged): its end is ours, whatever
        // an earlier transfer or park left behind.
        slot.superseded_untagged = false;
        // Teams' client ends the call a replacement replaces: when Teams
        // transferred (consult then transfer), it holds that consult call
        // until we leave it (measured live).
        let replaced_active = slot.active.take();
        let replaced_outgoing = slot.outgoing.take();
        // Nothing of a share in the replaced call carries over.
        if replaced_active.is_some() || replaced_outgoing.is_some() {
            shared_call_gone(qt);
        }
        // Answered as muted as the call it replaces (Teams keeps your mute),
        // this invitation only.
        slot.replacement_muted = carried_mute(
            replaced_active.as_ref().map(|c| c.is_muted()),
            replaced_outgoing.as_ref().map(|c| c.is_muted()),
        )
        .then(|| call_waiting::waiting_key(&call));
        if let Some(old) = &replaced_outgoing {
            slot.left_tags.push(old.call_tag().to_string());
        }
        if replaced_active.is_some() || replaced_outgoing.is_some() {
            runtime().spawn(async move {
                if let Some(old) = replaced_outgoing {
                    let _ = old.hang_up().await;
                }
                if let Some(old) = replaced_active
                    && let Ok(auth) = CallAuth::load().await
                    && let Err(e) = auth.hang_up(old).await
                {
                    tracing::warn!("leaving the replaced call: {}", short_error(&e));
                }
                tracing::info!("left the call the replacement replaced");
            });
        }
        let start_muted = slot.replacement_muted.is_some();
        let peer = call.caller_name();
        let peer_id = call.caller_id().unwrap_or_default();
        slot.ringing = Some(call);
        drop(slot);
        let _ = qt.queue(move |mut this| {
            calling::set_call_peer(QString::from(peer.as_str()));
            calling::set_call_peer_id(QString::from(peer_id.as_str()));
            // The call carries on in the same window: keep the clock.
            calling::set_call_continues(true);
            // Answered at once, with no ringing (Teams accepts a
            // replacement by itself).
            calling::set_call_state(QString::from("ringing"));
            // (Its answer starts muted as the replaced call was: read by
            // answer_rung, now, and never left for another answer.)
            REPLACEMENT_START_MUTED.store(start_muted, std::sync::atomic::Ordering::SeqCst);
            this.as_mut().accept_call(false);
            REPLACEMENT_START_MUTED.store(false, std::sync::atomic::Ordering::SeqCst);
        });
        return;
    }
    if let Some(call) = IncomingCall::parse(json) {
        tracing::debug!(payload = %json.chars().take(6000).collect::<String>(), "incoming call payload");
        let mut slot = call_slot().lock().await;
        // Already ringing, in a call or in a meeting (a placed call or a
        // join): the call we're in keeps its window; the one ringing now
        // rings with Teams' call waiting toast over it (TASK-0502), and
        // Teams' activity feed reports it missed if nobody answers it
        // (TASK-0481).
        if slot.busy() {
            let id = call.call_id();
            // The ringing (or answered) call's invitation delivered again
            // is not another call.
            let again = id
                .as_ref()
                .is_some_and(|i| slot.unanswered_while_busy.contains(i) || slot.is_current_call(i));
            slot.note_unanswered(id);
            // Teams rings it over the call (call waiting, TASK-0502).
            if !again {
                tracing::info!("second incoming call while busy");
                call_waiting::ring(qt, &mut slot, call);
            }
            return;
        }
        let peer = call.caller_name();
        let peer_id = call.caller_id().unwrap_or_default();
        let video = call.has_video();
        let call_id = call.call_id();
        let toast = incoming_toast_json(&call);
        slot.ringing = Some(call);
        drop(slot);
        tracing::info!(video, "incoming call");
        // Teams Rooms: the invitation first goes to the room's auto-join
        // check; it rings on the console only when that doesn't accept it.
        let room = teams_cli::calling::room_mode::is_active();
        if room {
            runtime().spawn(calling::room_incoming(
                qt.clone(),
                call_id.clone(),
                peer.clone(),
                peer_id.clone(),
                video,
            ));
        } else {
            let _ = qt.queue(move |_| {
                calling::set_call_peer(QString::from(peer.as_str()));
                calling::set_call_peer_id(QString::from(peer_id.as_str()));
                calling::set_call_toast_json(QString::from(toast.as_str()));
                calling::set_call_video_offered(video);
                calling::set_call_meeting(false);
                calling::set_call_scheduled(false);
                calling::set_call_meet_now(false);
                calling::set_call_adhoc_meeting(false);
                calling::set_call_group(false);
                calling::set_call_state(QString::from("ringing"));
            });
        }
        // Teams web's calls only say they're video calls in the full
        // invitation: fetch it while ringing (an Accept meanwhile waits).
        if !video && !room {
            let (qt, call_id) = (qt.clone(), call_id.clone());
            runtime().spawn(async move {
                let Ok(auth) = CallAuth::load().await else {
                    return;
                };
                // Accept waits for the probe (its answer reuses the
                // invitation), not the call slot.
                let _probing = ringing_probe().lock().await;
                let request = {
                    let slot = call_slot().lock().await;
                    let Some(call) = slot.ringing.as_ref().filter(|c| c.call_id() == call_id)
                    else {
                        return;
                    };
                    auth.probe_video_request(call)
                };
                let probed = match request {
                    Some(request) => Some(request.await),
                    None => None,
                };
                let mut slot = call_slot().lock().await;
                let Some(call) = slot.ringing.as_mut().filter(|c| c.call_id() == call_id) else {
                    return;
                };
                if let Some(probed) = probed {
                    call.probed(probed);
                }
                let video = call.has_video();
                // The full invitation may add to the toast (a phone call's
                // spam verdict, the call's topic).
                let toast = incoming_toast_json(call);
                drop(slot);
                tracing::info!(video, "incoming call probed");
                let _ =
                    qt.queue(move |_| calling::set_call_toast_json(QString::from(toast.as_str())));
                if video {
                    let _ = qt.queue(move |_| calling::set_call_video_offered(true));
                }
            });
        }
        // Stop ringing if nobody answers.
        let qt = qt.clone();
        runtime().spawn(async move {
            tokio::time::sleep(RING_TIMEOUT).await;
            let mut slot = call_slot().lock().await;
            if slot.ringing.as_ref().map(|c| c.call_id()) == Some(call_id) {
                slot.ringing = None;
                drop(slot);
                tracing::info!("call missed");
                teams_cli::calling::hid_telephony::push_notification(
                    teams_cli::calling::hid_telephony::AspEvent::MissedCall,
                );
                let _ = qt.queue(|mut this| this.as_mut().end_call_ui());
            }
        });
        return;
    }
    if let Some(reply) = teams_cli::calling::incoming::reoffer_reply(json)
        && calling::reoffer_reply(qt, reply).await
    {
        return;
    }
    if teams_cli::calling::incoming::is_renegotiation_event(json) {
        // Hold, resume or a camera change from the other side: answer it,
        // or Teams drops the call.
        let Ok(event) = serde_json::from_str::<serde_json::Value>(json) else {
            return;
        };
        // Teams desktop's storms of re-offers that ask for nothing but other
        // video limits, each 0.3 s after our answer, end the call at 99
        // (TASK-1007): those are answered later and later, off this loop,
        // and a newer re-offer meanwhile is answered instead.
        let seq = HELD_ANSWER.offered();
        let hold = MediaCall::of(&mut *call_slot().lock().await)
            .map_or(std::time::Duration::ZERO, |c| c.reoffer_hold(&event));
        if hold.is_zero() {
            answer_reoffer_event(qt, &event, false).await;
            // Glare: a re-offer of ours that waited goes again now theirs is
            // answered, as Teams does.
            calling::resend_after_glare(qt).await;
            return;
        }
        tracing::info!(
            secs = hold.as_secs(),
            "re-offer: only other video limits again, answered later"
        );
        let generation = call_generation();
        let qt = qt.clone();
        // Held from now on, so an operation of ours that comes before the
        // task runs still sends it first.
        let holding = HELD_ANSWER.hold(seq);
        runtime().spawn(async move {
            // Until its time, or until one of our own operations needs it
            // sent; left if a newer re-offer came meanwhile.
            let Some(turn) = holding.wait(hold).await else {
                tracing::info!("re-offer: a newer one came; this one is left");
                return;
            };
            if call_generation() != generation {
                tracing::info!("re-offer: its call is gone; left");
                return;
            }
            answer_reoffer_event(&qt, &event, true).await;
            // Glare: a re-offer of ours that waited goes again now theirs
            // is answered, as Teams does; the answer's turn is over first,
            // or that re-offer would wait for it (`media_op` sends a held
            // answer first).
            drop(turn);
            calling::resend_after_glare(&qt).await;
        });
        return;
    }
    // Our park's completion: its pickup code, and the call is over for us.
    if let Some(code) = teams_cli::calling::incoming::park_pickup_code(json) {
        tracing::info!("call parked");
        let mut slot = call_slot().lock().await;
        // Teams leaves it once parked (CallParkService: handleCallParkSuccess,
        // then leaveCall), so its leg isn't left open on the service.
        leave_dropped(slot.drop_shown());
        shared_call_gone(qt);
        // A call answered over another: back to the held one, the code
        // said in the status line.
        if call_waiting::restore(qt, &mut slot) {
            drop(slot);
            let _ = qt.queue(move |_| {
                let text = format!("{}: {code}", tr("Call is parked"));
                core_status(QString::from(text.as_str()));
            });
            return;
        }
        drop(slot);
        // Teams keeps the call window on "Call is parked" with the code.
        let _ = qt.queue(move |_| {
            calling::set_call_park_code(QString::from(code.as_str()));
            core_status(QString::from(tr("Call is parked")));
            calling::set_call_state(QString::from("parked"));
        });
        return;
    }
    // Someone transferring or parking our call asks us to make the new call.
    if let Some(request) = teams_cli::calling::incoming::transfer_request(json) {
        tracing::info!(
            park = request.park_type.is_some(),
            "transfer requested of us"
        );
        runtime().spawn(calling::take_transfer(qt.clone(), request));
        return;
    }
    // A blind transfer is done once it's accepted (Teams' BlindTransfer
    // resolves on transferAcceptance; a completion may never come); others
    // wait for the completion.
    let outcome = match teams_cli::calling::incoming::transfer_outcome(json) {
        Some(outcome) => Some(outcome),
        None if teams_cli::calling::incoming::transfer_accepted(json) => {
            if !call_slot().lock().await.blind_transfer_out {
                tracing::info!("transfer accepted; its completion ends it");
                return;
            }
            Some(Ok(()))
        }
        None => None,
    };
    if let Some(outcome) = outcome {
        match outcome {
            Ok(()) => {
                // They took the call: ours is over. Teams leaves it once the
                // transfer resolves (its transferCall: callingService.leaveCall
                // after the transfer's promise; the one transferred only
                // signals the completion), else it stays live on the service
                // for both sides ("in a call on another device").
                tracing::info!("call transferred");
                let mut slot = call_slot().lock().await;
                leave_dropped(slot.drop_shown());
                shared_call_gone(qt);
                // A consult transfer replaced the consult call: it is over.
                slot.consult_state = Default::default();
                slot.consult_tag = None;
                let consult = slot.consult.take();
                publish_consult(qt, &slot);
                // A call answered over another: back to the held one.
                let restored = call_waiting::restore(qt, &mut slot);
                drop(slot);
                if let Some(call) = consult {
                    runtime().spawn(async move {
                        let _ = call.hang_up().await;
                    });
                }
                if restored {
                    let _ = qt.queue(|_| {
                        // The transfer was the second call's: the held one
                        // taken back isn't transferring.
                        calling::set_call_transfer("");
                        core_status(QString::from(tr("Call has been transferred")));
                    });
                    return;
                }
                let _ = qt.queue(|mut this| {
                    core_status(QString::from(tr("Call has been transferred")));
                    this.as_mut().end_call_ui();
                });
            }
            Err(phrase) => {
                tracing::info!(%phrase, "transfer failed");
                {
                    let mut slot = call_slot().lock().await;
                    // (no longer out: a later transfer's acceptance isn't this one's)
                    slot.blind_transfer_out = false;
                    let (next, _) = slot
                        .consult_state
                        .step(teams_cli::calling::consult::Event::Failed);
                    slot.consult_state = next;
                    publish_consult(qt, &slot);
                }
                // The call stays (held) with us; the window says so (not
                // once it's gone: left while the transfer was out).
                let _ = qt.queue(move |_| {
                    if calling::call_transfer() == "transferring" {
                        calling::set_call_transfer("failed");
                    }
                });
            }
        }
        return;
    }
    if let Some(held) = teams_cli::calling::incoming::retarget_hold(json) {
        tracing::info!(held, "call retargeted");
        // Only a music bot says "held"; the roster tells when it ends.
        if held {
            let _ = qt.queue(move |_| calling::set_call_held_by_peer(true));
        }
        return;
    }
    if teams_cli::calling::incoming::is_call_end_event(json) {
        tracing::debug!(payload = %json, "call end payload");
        // What it ends is decided in call_end_logic.rs (TASK-0943); this
        // applies it.
        let end = call_end_logic::CallEnd::read(json);
        let event = serde_json::from_str::<serde_json::Value>(json).unwrap_or_default();
        // The end of a meeting we moved out of (to a breakout room or
        // back) is not the end of the one we're in; the room ending while
        // the main meeting's lobby still holds us puts us in that lobby.
        if let Some(id) = end.ended_id.clone() {
            let mut slot = call_slot().lock().await;
            if let Some((call, url, title)) = call_end_logic::room_ended_to_lobby(&mut slot, &id) {
                tracing::info!("the room ended; waiting in the main meeting's lobby");
                drop(slot);
                let _ = qt.queue(move |mut this| {
                    if let Some(link) = outgoing::MeetingLink::parse(&url.to_string()) {
                        this.as_mut().reset_meeting_view(&link, &url, &title, true);
                    }
                    calling::set_call_breakout_json(QString::default());
                    calling::set_call_breakout_room_json(QString::default());
                });
                seed_roster(qt, &call);
                // The window's mute and audio (the room's) as it goes into
                // the slot, in the same lock (TASK-1131).
                let view = {
                    let mut slot = call_slot().lock().await;
                    as_window_shows(&call, false);
                    let view = JoinedView::of(&call);
                    window_shows_audio(call.audio_on());
                    slot.outgoing = Some(call);
                    view
                };
                let _ = qt.queue(move |mut this| {
                    this.as_mut().show_joined(view, true);
                    this.as_mut().breakout_returned();
                });
                return;
            }
            if call_end_logic::moved_out_ended(&slot, &id) {
                tracing::info!("a meeting we moved out of ended");
                return;
            }
        }
        let mut slot = call_slot().lock().await;
        if let Some(why) = call_end_logic::goes_on(&mut slot, &end) {
            tracing::info!(?why, "a call other than ours ended");
            return;
        }
        // A call that rang while we were busy ended (its caller gave up,
        // or it was answered elsewhere): the call we're in goes on.
        if call_waiting::ended(
            qt,
            &mut slot,
            end.ended_id.as_deref(),
            end.tag.as_deref(),
            end.sender.as_deref(),
        ) {
            return;
        }
        // The call we took was answered on another device, or by someone
        // else on its line: Teams' end screen says so.
        let elsewhere = || {
            call_end_logic::answered_elsewhere(
                &event,
                api::ecs::setting("calling", "enableCallAcceptedElsewhereCallEndScreen")
                    .and_then(|v| v.as_bool()),
                api::messages::cached_name,
            )
        };
        // Taken while our answer was still out (accepted here, connecting):
        // our accept lost the race. (Its answer's 412 is this loss's. A
        // waiting call accepted over a call goes back to that call as
        // before.)
        if slot.waiting_held.is_none()
            && slot.ends_answering(end.ended_id.as_deref())
            && let Some(name) = elsewhere()
        {
            slot.answering = None;
            slot.answer_lost = true;
            drop(slot);
            tracing::info!("our answer lost to another device's");
            show_answered_elsewhere(qt, name);
            let _ = qt.queue(|mut this| this.as_mut().end_call_ui());
            return;
        }
        if slot.ends_unanswered_call(end.ended_id.as_deref(), end.tagged) {
            tracing::info!("a call that rang while we were busy ended");
            return;
        }
        // (Shown below only when the window ends: not when a held call or
        // the consult call carries on in it.)
        let answered_elsewhere = slot.active.is_some().then(elsewhere).flatten();
        // Denied, not let in, or removed: Teams keeps the window on its
        // retry screen saying so.
        if let Some(r) = teams_cli::calling::incoming::end_reason(json) {
            tracing::info!(reason = r.key(), "call ended for a reason");
            let _ = qt.queue(move |_| calling::set_call_end_reason(QString::from(r.key())));
        }
        let ringing = slot.ringing.take();
        let was_ringing = ringing.is_some();
        // A call queue's call someone else took: Teams' toast says so for
        // 4 s. Other calls' toasts just go.
        if let Some(text) = ringing
            .as_ref()
            .and_then(|call| call_end_logic::queue_call_taken_toast(call, &event))
        {
            let _ = qt.queue(move |_| calling::set_call_toast_json(QString::from(text.as_str())));
        }
        // The other side ended it: drop media without signalling an end.
        let second_tag = call_end_logic::second_call_tag(&slot);
        let was_active = slot.active.take().is_some() || slot.outgoing.take().is_some();
        // While consulting, the consult call carries on as the call.
        if was_active && let Some(consult) = slot.consult.take() {
            tracing::info!("the held call ended; the consult call carries on");
            let name = slot
                .consult_state
                .target()
                .map(|t| (t.name.clone(), t.mri.clone()));
            slot.consult_state = Default::default();
            slot.consult_tag = None;
            slot.outgoing = Some(consult);
            publish_consult(qt, &slot);
            drop(slot);
            let _ = qt.queue(move |_| {
                calling::set_call_held(false);
                // (its transfer, if one was out, went with the held call)
                calling::set_call_transfer("");
                if let Some((n, m)) = name {
                    calling::set_call_peer(QString::from(n.as_str()));
                    calling::set_call_peer_id(QString::from(m.as_str()));
                }
            });
            return;
        }
        // (A waiting call accepted, its caller gone before it was
        // answered: it's still ringing here, the call it was accepted over
        // already held.)
        if was_active || (was_ringing && slot.waiting_held.is_some()) {
            slot.roster_legs.clear();
            // A call answered over another: back to the held one.
            if call_waiting::restore(qt, &mut slot) {
                slot.left_tags.extend(second_tag);
                return;
            }
        }
        drop(slot);
        let shown = call_end_logic::end_shown(was_ringing, was_active, &end, answered_elsewhere);
        if shown.missed {
            teams_cli::calling::hid_telephony::push_notification(
                teams_cli::calling::hid_telephony::AspEvent::MissedCall,
            );
        }
        if let Some(name) = shown.answered_elsewhere {
            show_answered_elsewhere(qt, name);
        }
        if shown.end_window {
            tracing::info!(was_ringing, was_active, "call ended by the other side");
            let _ = qt.queue(|mut this| this.as_mut().end_call_ui());
        }
        return;
    }
    fn keys(v: &serde_json::Value, prefix: &str, depth: usize, out: &mut Vec<String>) {
        if let Some(o) = v.as_object() {
            for (k, child) in o {
                let path = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                out.push(path.clone());
                if depth > 0 {
                    keys(child, &path, depth - 1, out);
                }
            }
        }
    }
    let mut shape = Vec::new();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(json) {
        keys(&v, "", 4, &mut shape);
    }
    tracing::info!(?shape, "call event");
    // A meeting states update's answer (such as the notes' claim or link):
    // its outcome per state.
    if json.contains("\"updateMeetingStatesResponse\"") {
        // (Its length only: it can carry the notes' link and file name.)
        tracing::info!(answer_len = json.len(), "meeting states: answer");
    }
    tracing::debug!(payload = %json, "call event payload");
}

/// Read (and with `changes`, first save) the meeting's options for Teams'
/// Controls menu, into call_controls_json.
async fn load_controls(
    qt: cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    link: teams_cli::calling::outgoing::MeetingLink,
    changes: Vec<(String, serde_json::Value)>,
) {
    let (tenant, organizer) = (
        link.tenant_id.clone().unwrap_or_default(),
        link.organizer_id.clone().unwrap_or_default(),
    );
    let result = async {
        let client = TeamsClient::new().await?;
        if changes.is_empty() {
            api::meeting_options::get(
                &client,
                &tenant,
                &organizer,
                &link.thread_id,
                &link.message_id,
            )
            .await
        } else {
            let c: Vec<(&str, serde_json::Value)> = changes
                .iter()
                .map(|(n, v)| (n.as_str(), v.clone()))
                .collect();
            api::meeting_options::set(
                &client,
                &tenant,
                &organizer,
                &link.thread_id,
                &link.message_id,
                &c,
            )
            .await
        }
    }
    .await;
    let json = match result {
        Ok(o) => {
            tracing::info!(count = o.options.len(), invitees = o.invitees.len(), changed = ?changes.iter().map(|c| &c.0).collect::<Vec<_>>(), "meeting options");
            let (people, organizer_person) = picker_people(&o, &tenant, &organizer).await;
            json!({
                "options": o.options, "invitees": o.invitees, "people": people,
                "organizer": organizer_person, "tenantId": tenant, "translations": o.translations,
            })
            .to_string()
        }
        Err(e) => {
            tracing::warn!("meeting options: {}", short_error(&e));
            json!({ "options": [], "error": short_error(&e) }).to_string()
        }
    };
    let _ = qt.queue(move |_| calling::set_call_controls_json(QString::from(json.as_str())));
}

/// The names Meeting options' people pickers show ({mri: name}: the
/// invitees, the people picked and the organizer) and the organizer as a
/// picker entry ({mri, objectId, upn, tenantId}), as Teams resolves them
/// through the people service.
async fn picker_people(
    o: &api::meeting_options::MeetingOptions,
    tenant: &str,
    organizer: &str,
) -> (serde_json::Value, serde_json::Value) {
    let organizer_mri = teams_cli::identity::user_mri(organizer);
    let mut mris: Vec<String> = o
        .invitees
        .iter()
        .chain(
            o.options
                .iter()
                .flat_map(|op| op["selectedPeople"].as_array().into_iter().flatten()),
        )
        .filter_map(|p| p["mri"].as_str().map(str::to_string))
        .collect();
    mris.push(organizer_mri.clone());
    mris.sort();
    mris.dedup();
    let records = match TeamsClient::new().await {
        Ok(client) => api::directory::short_profile_records(&client, &mris)
            .await
            .unwrap_or_else(|e| {
                tracing::info!("picker names: {}", short_error(&e));
                Vec::new()
            }),
        Err(_) => Vec::new(),
    };
    let mut names = serde_json::Map::new();
    let mut organizer_person =
        json!({ "mri": organizer_mri, "objectId": organizer, "tenantId": tenant });
    for r in &records {
        let Some(mri) = r["mri"].as_str() else {
            continue;
        };
        if let Some(n) = r["displayName"].as_str().filter(|n| !n.is_empty()) {
            names.insert(mri.to_string(), json!(n));
        }
        if mri == organizer_mri {
            organizer_person["upn"] = r["userPrincipalName"].clone();
        }
    }
    (serde_json::Value::Object(names), organizer_person)
}

/// The most people whose presence `people_presence_json` keeps up to date.
const WATCHED_PRESENCES: usize = 300;

/// `people_presence_json` with the poll's answers for the people it holds,
/// or None when nothing changed.
fn refreshed_presences<'a>(
    people: &str,
    found: impl Iterator<Item = (&'a str, &'a str)>,
) -> Option<String> {
    let mut map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(people).ok()?;
    // (Its keys by lowercase MRI: answers match in any case.)
    let keys: std::collections::HashMap<String, String> = map
        .keys()
        .map(|k| (k.to_ascii_lowercase(), k.clone()))
        .collect();
    let mut changed = false;
    for (mri, availability) in found {
        let Some(key) = keys.get(&mri.to_ascii_lowercase()).cloned() else {
            continue;
        };
        if map[&key].as_str() != Some(availability) {
            map.insert(key, json!(availability));
            changed = true;
        }
    }
    changed.then(|| serde_json::Value::Object(map).to_string())
}

/// A thread's members with their presence, as JSON for QML.
async fn members_with_presence(thread: &str) -> anyhow::Result<String> {
    let client = TeamsClient::new().await?;
    let members = api::chat_members(&client, thread).await?;
    // Everyone's presence, as Teams' people flyout shows it.
    let mris: Vec<String> = members.iter().map(|m| m.mri.clone()).collect();
    let presence = teams_cli::api::presence::get_presences(
        &teams_cli::auth::token_hosts::http_client(),
        &mris,
    )
    .await
    .unwrap_or_default();
    let list: Vec<serde_json::Value> = members
        .iter()
        .map(|m| {
            let mut v = json!(m);
            if let Some(p) = presence.iter().find(|p| p.mri == m.mri) {
                v["presence"] = json!(p.availability);
            }
            v
        })
        .collect();
    Ok(serde_json::to_string(&list).unwrap_or_else(|_| "[]".into()))
}

/// Your role in a resumed meeting's people list (`people`), if it gives one.
fn resumed_role(people: &[teams_cli::calling::roster::Participant], me: &str) -> Option<String> {
    people
        .iter()
        .find(|p| !me.is_empty() && p.id.eq_ignore_ascii_case(me))
        .map(|p| p.role.clone())
        .filter(|r| !r.is_empty())
}

/// Your own entries in a held main meeting's roster update (`delta`): kept
/// with it (held_self), so the role you come back with is its newest.
fn held_main_roster_self(
    delta: Vec<teams_cli::calling::roster::Participant>,
    me: &str,
) -> Vec<teams_cli::calling::roster::Participant> {
    delta
        .into_iter()
        .filter(|p| !me.is_empty() && p.id.eq_ignore_ascii_case(me))
        .collect()
}

/// A resumed meeting's people: who's in it now (its join-time roster is
/// stale), then you as it knew you while it was held (your role: the one
/// you left with, or a newer one it sent meanwhile, held_main_roster_self),
/// unless the list itself gives your role (a newer one is never
/// overwritten by the kept one; TASK-0904, Codex). Prepared from the call
/// while the slot holds it (so the call is in the slot, its mute and audio
/// reachable, while the roster is fetched: TASK-1131); its push address is
/// watched at once (a resume may bring no push, so not its first push:
/// TASK-0876).
fn resume_roster_begin(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    call: &outgoing::OutgoingCall,
) -> impl std::future::Future<Output = ()> + Send + 'static + use<> {
    let request = call.participants_request();
    watch_meeting_pushes(qt, call, roster_push_watch::PushWatch::resumed());
    let qt = qt.clone();
    async move {
        let people = match request {
            Ok(r) => r.await,
            Err(e) => Err(e),
        }
        .unwrap_or_else(|e| {
            tracing::info!("participants: {}", short_error(&e));
            Vec::new()
        });
        tracing::info!(count = people.len(), "resumed roster");
        let _ = qt.queue(move |mut this| {
            let me = core_user_mri();
            let listed_role = resumed_role(&people, &me);
            this.as_mut().apply_roster(people);
            let mine = std::mem::take(&mut this.as_mut().rust_mut().held_self);
            if listed_role.is_none() {
                this.as_mut().apply_roster(mine);
            }
        });
    }
}

/// What the meeting's mute in a rosterUpdate does to our own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MeetingMuteTurn {
    /// The meeting muted us while we were unmuted: the mic closes.
    Mute,
    /// The meeting let the unmute we asked for: the mic opens.
    Unmute,
    /// The meeting let us, but recording consent is now required: the
    /// unmute we asked for is dropped and the mic stays closed.
    DropPending,
    Nothing,
}

fn meeting_mute_turn(
    server_muted: bool,
    muted: bool,
    unmute_pending: bool,
    consent_required: bool,
) -> MeetingMuteTurn {
    if server_muted {
        if muted {
            MeetingMuteTurn::Nothing
        } else {
            MeetingMuteTurn::Mute
        }
    } else if !unmute_pending {
        MeetingMuteTurn::Nothing
    } else if consent_required {
        MeetingMuteTurn::DropPending
    } else {
        MeetingMuteTurn::Unmute
    }
}

/// Whether the meeting muting us counts toward Teams' "you were muted"
/// alert: only when it mutes you while you're unmuted, in a call with
/// audio.
fn alerts_muted_remotely(server_muted: bool, muted: bool, has_audio: bool) -> bool {
    server_muted && !muted && has_audio
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod meeting_mute_turn_tests {
    use super::{MeetingMuteTurn, alerts_muted_remotely, meeting_mute_turn};

    #[test]
    fn only_a_meeting_mute_of_an_unmuted_call_with_audio_alerts() {
        assert!(alerts_muted_remotely(true, false, true));
        // Already muted, no audio, or unmuted by the meeting: no alert.
        assert!(!alerts_muted_remotely(true, true, true));
        assert!(!alerts_muted_remotely(true, false, false));
        assert!(!alerts_muted_remotely(false, false, true));
    }

    /// The meeting lifting its mute opens the mic only for an unmute we
    /// asked for, and never while recording consent is required.
    #[test]
    fn a_lifted_mute_never_skips_recording_consent() {
        assert_eq!(
            meeting_mute_turn(false, true, true, false),
            MeetingMuteTurn::Unmute
        );
        assert_eq!(
            meeting_mute_turn(false, true, true, true),
            MeetingMuteTurn::DropPending
        );
        assert_eq!(
            meeting_mute_turn(false, true, false, false),
            MeetingMuteTurn::Nothing
        );
        assert_eq!(
            meeting_mute_turn(true, false, false, false),
            MeetingMuteTurn::Mute
        );
        assert_eq!(
            meeting_mute_turn(true, false, false, true),
            MeetingMuteTurn::Mute
        );
        assert_eq!(
            meeting_mute_turn(true, true, true, false),
            MeetingMuteTurn::Nothing
        );
    }
}

/// How many rosterUpdates that came before a join finished are kept, and
/// for how long.
const EARLY_ROSTERS_KEPT: usize = 8;
const EARLY_ROSTER_MAX_AGE: std::time::Duration = std::time::Duration::from_secs(30);

/// The kept early rosterUpdates the call that joined (`tag`) applies, in
/// the order they came: its own, none older than EARLY_ROSTER_MAX_AGE.
fn early_rosters_for(
    early: Vec<(std::time::Instant, String, String)>,
    tag: &str,
    now: std::time::Instant,
) -> Vec<String> {
    early
        .into_iter()
        .filter(|(at, from, _)| from == tag && now.duration_since(*at) < EARLY_ROSTER_MAX_AGE)
        .map(|(_, _, json)| json)
        .collect()
}

/// The bots asked about already, by call (its callback tag): once each
/// per call, and once more each time one comes back after leaving
/// (note_compliance_departures).
static COMPLIANCE_ASKED: std::sync::Mutex<(String, Vec<String>)> =
    std::sync::Mutex::new((String::new(), Vec::new()));

/// Each recorder seen leaving a call: (the call's callback tag, the bot's
/// MRI, its departures from that call so far, gone now). An answer asked
/// for before a departure from the same call is dropped; one seen reduced
/// again after it (a rejoin) is asked about anew. By call as well as bot:
/// the same recording application in a held call and the call shown is
/// two recorders (Codex).
static COMPLIANCE_DEPARTURES: std::sync::Mutex<Vec<(String, String, u64, bool)>> =
    std::sync::Mutex::new(Vec::new());

/// The most departures kept (the oldest go first).
const COMPLIANCE_DEPARTURES_KEPT: usize = 64;

/// The call's identity for that bookkeeping: its callback tag, the id an
/// answered call without one has.
fn compliance_call_key(slot: &CallSlot) -> Option<String> {
    match (&slot.outgoing, &slot.active) {
        (Some(c), _) => Some(c.call_tag().to_string()),
        (None, Some(a)) => Some(
            a.call_tag()
                .map(str::to_string)
                .unwrap_or_else(|| a.call_id().unwrap_or_default()),
        ),
        _ => None,
    }
}

/// `bots` left call `call`: each is asked about again if it comes back.
fn note_compliance_departures(call: &str, bots: &[String]) {
    if bots.is_empty() {
        return;
    }
    let mut d = COMPLIANCE_DEPARTURES
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    for b in bots {
        match d.iter_mut().find(|(c, m, _, _)| c == call && m == b) {
            Some(e) => {
                e.2 += 1;
                e.3 = true;
            }
            None => {
                if d.len() >= COMPLIANCE_DEPARTURES_KEPT {
                    d.remove(0);
                }
                d.push((call.to_string(), b.clone(), 1, true));
            }
        }
    }
    drop(d);
    let mut asked = COMPLIANCE_ASKED.lock().unwrap_or_else(|e| e.into_inner());
    if asked.0 == call {
        asked.1.retain(|a| !bots.contains(a));
    }
}

/// Those of `reduced` (named in reduced form in call `call` now) that had
/// left it: back.
fn compliance_returns(call: &str, reduced: &[String]) -> Vec<String> {
    let mut d = COMPLIANCE_DEPARTURES
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut back = Vec::new();
    for e in d
        .iter_mut()
        .filter(|e| e.0 == call && e.3 && reduced.contains(&e.1))
    {
        e.3 = false;
        back.push(e.1.clone());
    }
    back
}

/// A held call's event (call `call`), for its recorders (`window`: its
/// compliance state as the window's JSON), as the call shown's are
/// handled: departures counted, and the departure state of one back after
/// leaving (named in reduced form again, `reduced`) let go, so its lookup
/// on the way back counts (Codex). The new state when it changed.
fn held_compliance_rejoins(
    call: &str,
    recorders: &[teams_cli::calling::compliance::ComplianceRecording],
    reduced: &[String],
    window: &str,
) -> Option<String> {
    use teams_cli::calling::compliance;
    let left: Vec<String> = recorders
        .iter()
        .filter(|r| r.state == "Left")
        .map(|r| r.bot.clone())
        .collect();
    note_compliance_departures(call, &left);
    let back = compliance_returns(call, reduced);
    if back.is_empty() {
        return None;
    }
    let v = compliance::window_json(&compliance::rejoined(
        &compliance::bots_from_window_json(window),
        &back,
    ));
    (v != window).then_some(v)
}

/// The recorders named in reduced form whose state is still to come, by
/// call (its callback tag): from when one is named until its state is
/// published into that call (the participant list's answer, or a full
/// roster entry). A call put on hold takes its own with it, to be asked
/// about again on its way back: an answer that comes while it's held is
/// for a call no longer shown and goes (Codex).
static COMPLIANCE_UNRESOLVED: std::sync::Mutex<Vec<(String, String)>> =
    std::sync::Mutex::new(Vec::new());

/// `bots` named in reduced form in call `call`: their state still to come.
fn note_compliance_unresolved(call: &str, bots: &[String]) {
    let mut u = COMPLIANCE_UNRESOLVED
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    for b in bots {
        if !u.iter().any(|(c, m)| c == call && m == b) {
            if u.len() >= COMPLIANCE_DEPARTURES_KEPT {
                u.remove(0);
            }
            u.push((call.to_string(), b.clone()));
        }
    }
}

/// `bots`' bookkeeping filed under call `from` ("": named before the joined
/// call was stored) filed under `to`, the call they turned out to be in.
fn rekey_compliance(from: &str, to: &str, bots: &[String]) {
    if from == to {
        return;
    }
    {
        let mut u = COMPLIANCE_UNRESOLVED
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        for e in u.iter_mut().filter(|(c, m)| c == from && bots.contains(m)) {
            e.0 = to.to_string();
        }
        let mut seen = std::collections::HashSet::new();
        u.retain(|e| seen.insert(e.clone()));
    }
    let mut d = COMPLIANCE_DEPARTURES
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let moved: Vec<(String, String, u64, bool)> = d
        .iter()
        .filter(|(c, m, _, _)| c == from && bots.contains(m))
        .cloned()
        .collect();
    d.retain(|(c, m, _, _)| !(c == from && bots.contains(m)));
    for (_, bot, n, gone) in moved {
        match d.iter_mut().find(|(c, m, _, _)| c == to && *m == bot) {
            Some(e) => {
                e.2 += n;
                e.3 |= gone;
            }
            None => d.push((to.to_string(), bot, n, gone)),
        }
    }
}

/// `bots`' state has come in call `call`.
fn compliance_resolved(call: &str, bots: &[String]) {
    COMPLIANCE_UNRESOLVED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|(c, m)| !(c == call && bots.contains(m)));
}

/// The recorders of the call in `slot` (the one going on hold) whose state
/// is still to come: taken out of its bookkeeping (asked about again on
/// its way back, not "asked already"), for the held call's own list.
fn unresolved_of_shown(slot: &CallSlot) -> Vec<String> {
    compliance_call_key(slot).map_or_else(Vec::new, |call| take_unresolved(&call))
}

/// Call `call`'s recorders whose state is still to come, taken out of its
/// bookkeeping (and out of its asked list, so they're asked about again).
fn take_unresolved(call: &str) -> Vec<String> {
    let mut u = COMPLIANCE_UNRESOLVED
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let bots: Vec<String> = u
        .iter()
        .filter(|(c, _)| c == call)
        .map(|(_, m)| m.clone())
        .collect();
    u.retain(|(c, _)| c != call);
    drop(u);
    let mut asked = COMPLIANCE_ASKED.lock().unwrap_or_else(|e| e.into_inner());
    if asked.0 == call {
        asked.1.retain(|a| !bots.contains(a));
    }
    bots
}

/// How often `bot` has left call `call` (compliance_departures).
fn compliance_departures_of(call: &str, bot: &str) -> u64 {
    COMPLIANCE_DEPARTURES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|(c, m, _, _)| c == call && m == bot)
        .map_or(0, |e| e.2)
}

/// How long a reduced recorder's lookup waits for its call to be in the
/// slot (the joined call is stored after its join's answer and roster).
const COMPLIANCE_CALL_WAIT: std::time::Duration = std::time::Duration::from_secs(15);

/// fetch_compliance_of for the call whose event (callback tag `tag`; any
/// call when None) named `bots` in reduced form: once that call is in the
/// slot, which an event that comes as it's joined is ahead of (AC #6,
/// measured live: the reduced entry came before the call was stored and
/// went unasked).
async fn fetch_compliance_of_call(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    bots: Vec<String>,
    tag: Option<String>,
) {
    // (A call can be out of the slot for a moment while a request of its
    // own is under way: asked about again then, not dropped; measured live
    // 2026-12-17.)
    let asked = until_asked(COMPLIANCE_CALL_WAIT, COMPLIANCE_CALL_POLL, || {
        let (qt, bots, tag) = (qt.clone(), bots.clone(), tag.clone());
        async move {
            let stored = {
                let slot = call_slot().lock().await;
                match (&slot.outgoing, &slot.active, tag.as_deref()) {
                    (Some(c), _, Some(t)) => c.call_tag() == t,
                    (None, Some(a), Some(t)) => a.call_tag() == Some(t),
                    (Some(_), _, None) | (None, Some(_), None) => true,
                    (None, None, _) => false,
                }
            };
            stored && fetch_compliance_of(&qt, bots, 0).await
        }
    })
    .await;
    if !asked {
        tracing::info!(
            bots = bots.len(),
            "compliance: the reduced recorders' call never showed"
        );
    }
}

/// How often a reduced recorder's lookup looks for its call again.
const COMPLIANCE_CALL_POLL: std::time::Duration = std::time::Duration::from_millis(250);

/// `ask` (whether it could ask: its call in the slot) tried every `poll`
/// until it could, or `wait` is up: the recorder lookup's retry while its
/// call is out of the slot. Whether it asked.
pub(crate) async fn until_asked<F, Fut>(
    wait: std::time::Duration,
    poll: std::time::Duration,
    mut ask: F,
) -> bool
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    let until = tokio::time::Instant::now() + wait;
    loop {
        if ask().await {
            return true;
        }
        if tokio::time::Instant::now() >= until {
            return false;
        }
        tokio::time::sleep(poll).await;
    }
}

/// Ask the call's participant list about `bots` (named only in reduced
/// form) and publish the recording state it gives (AC #6). Once per bot
/// per call; the list's own answer is logged as keys only. False when no
/// call is in the slot to ask now (fetch_compliance_of_call tries again).
/// How long to wait before asking the participant list again after try
/// `attempt` (from 0) failed (a timeout, a 503): a few times, then not
/// (Codex).
fn compliance_retry_delay(attempt: usize) -> Option<std::time::Duration> {
    [2u64, 5, 15]
        .get(attempt)
        .map(|s| std::time::Duration::from_secs(*s))
}

/// The bots asked about (`bots`) that an answer (`found`) doesn't resolve,
/// but those that left meanwhile (`left`): asked about again.
fn unresolved_compliance_bots(
    bots: &[String],
    found: &[teams_cli::calling::compliance::ComplianceRecording],
    left: impl Fn(&String) -> bool,
) -> Vec<String> {
    bots.iter()
        .filter(|b| !found.iter().any(|r| r.bot == **b) && !left(b))
        .cloned()
        .collect()
}

/// `bots` not asked about for call `call` after all (its lookup failed):
/// a later roster update, or the retry, asks again.
fn forget_compliance_asked(call: &str, bots: &[String]) {
    let mut asked = COMPLIANCE_ASKED.lock().unwrap_or_else(|e| e.into_inner());
    if asked.0 == call {
        asked.1.retain(|b| !bots.contains(b));
    }
}

/// After a failed lookup (try `attempt`): `bots` forgotten as asked, and
/// asked about again after a while if call `call` is still the one in the
/// slot (a bounded retry: compliance_retry_delay; Codex).
fn retry_compliance_of(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    bots: Vec<String>,
    call: String,
    attempt: usize,
) {
    forget_compliance_asked(&call, &bots);
    let Some(delay) = compliance_retry_delay(attempt) else {
        tracing::info!(
            bots = bots.len(),
            "compliance: the participant list failed; no more tries"
        );
        return;
    };
    let qt = qt.clone();
    runtime().spawn(async move {
        tokio::time::sleep(delay).await;
        let same = {
            let slot = call_slot().lock().await;
            compliance_call_key(&slot).as_deref() == Some(call.as_str())
        };
        if same {
            fetch_compliance_of(&qt, bots, attempt + 1).await;
        }
    });
}

/// (`attempt`: how many lookups for these bots failed before this one.)
async fn fetch_compliance_of(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    bots: Vec<String>,
    attempt: usize,
) -> bool {
    // (An answered call's operations need the account's call auth.)
    let auth = if call_slot().lock().await.outgoing.is_none() {
        CallAuth::load().await.ok()
    } else {
        None
    };
    let request = {
        let slot = call_slot().lock().await;
        let Some(call) = compliance_call_key(&slot) else {
            return false;
        };
        let mut asked = COMPLIANCE_ASKED.lock().unwrap_or_else(|e| e.into_inner());
        if asked.0 != call {
            *asked = (call.clone(), Vec::new());
        }
        // (Named before this call was stored: filed under it now.)
        rekey_compliance("", &call, &bots);
        let new: Vec<String> = bots.into_iter().filter(|b| !asked.1.contains(b)).collect();
        if new.is_empty() {
            tracing::info!("compliance: the reduced recorders were asked about already");
            return true;
        }
        asked.1.extend(new.iter().cloned());
        // A placed call's, or an answered one's (Codex).
        let request: anyhow::Result<
            std::pin::Pin<
                Box<dyn std::future::Future<Output = anyhow::Result<serde_json::Value>> + Send>,
            >,
        > = match (&slot.outgoing, &slot.active, &auth) {
            (Some(c), _, _) => c.participants_reply_request().map(|r| Box::pin(r) as _),
            (None, Some(a), Some(auth)) => {
                a.participants_reply_request(auth).map(|r| Box::pin(r) as _)
            }
            _ => Err(anyhow::anyhow!("No call auth for the answered call")),
        };
        match request {
            Ok(r) => (r, new, call_generation(), call),
            Err(e) => {
                tracing::info!("compliance: no participant list: {}", short_error(&e));
                drop(asked);
                retry_compliance_of(qt, new, call, attempt);
                return true;
            }
        }
    };
    tracing::info!(
        bots = request.1.len(),
        "compliance: asking the participant list"
    );
    let qt = qt.clone();
    // (How often each has left by now: an answer for one that leaves
    // while it's out is dropped; Codex.)
    let departed: Vec<(String, u64)> = request
        .1
        .iter()
        .map(|b| (b.clone(), compliance_departures_of(&request.3, b)))
        .collect();
    runtime().spawn(async move {
        let (request, bots, generation, call) = request;
        match request.await {
            Ok(reply) => {
                for b in &bots {
                    tracing::info!(
                        keys = ?teams_cli::calling::compliance::participant_shape(&reply, b),
                        "compliance: a reduced bot in the participant list"
                    );
                }
                let found: Vec<_> =
                    teams_cli::calling::compliance::compliance_in_participants(&reply)
                        .into_iter()
                        .filter(|r| {
                            departed
                                .iter()
                                .find(|(b, _)| *b == r.bot)
                                .is_none_or(|(b, n)| compliance_departures_of(&call, b) == *n)
                        })
                        .collect();
                // A bot asked about that the list doesn't resolve (a 200
                // without its compliance details), and that hasn't left
                // meanwhile, is asked about again too (Codex).
                let missing = unresolved_compliance_bots(&bots, &found, |b| {
                    departed
                        .iter()
                        .find(|(d, _)| d == b)
                        .is_some_and(|(d, n)| compliance_departures_of(&call, d) != *n)
                });
                if !found.is_empty() {
                    route_compliance_answer(&qt, found, generation, &call).await;
                }
                if !missing.is_empty() {
                    retry_compliance_of(&qt, missing, call, attempt);
                }
            }
            Err(e) => {
                tracing::info!("compliance: participant list: {}", short_error(&e));
                retry_compliance_of(&qt, bots, call, attempt);
            }
        }
    });
    true
}

/// A participant-list answer (`found`) for call `call` (its compliance key)
/// taken to that call wherever it is now (Codex): into the window while
/// it's the call shown (and still the same generation); kept with it while
/// it's held (call waiting's hold, or the main meeting held during a
/// breakout room, whose join changes no generation), shown when it comes
/// back; dropped once it's gone. Its recorders resolved only where it went.
/// (A call out of the slot for a moment is looked for again.)
async fn route_compliance_answer(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    found: Vec<teams_cli::calling::compliance::ComplianceRecording>,
    generation: u64,
    call: &str,
) {
    use teams_cli::calling::compliance;
    let said: Vec<String> = found.iter().map(|b| b.bot.clone()).collect();
    let routed = until_asked(COMPLIANCE_CALL_WAIT, COMPLIANCE_CALL_POLL, || {
        let (qt, found, said, call) = (qt.clone(), found.clone(), said.clone(), call.to_string());
        async move {
            let mut slot = call_slot().lock().await;
            if compliance_call_key(&slot).as_deref() == Some(call.as_str()) {
                drop(slot);
                publish_compliance_then(&qt, found, Some(generation), move || {
                    compliance_resolved(&call, &said)
                });
                return true;
            }
            if slot
                .held_main
                .as_ref()
                .is_some_and(|(c, _, _)| c.call_tag() == call)
            {
                drop(slot);
                let mut held = calling::held_main_compliance();
                *held = compliance::window_json(&compliance::filled(
                    &compliance::bots_from_window_json(&held),
                    &found,
                ));
                drop(held);
                compliance_resolved(&call, &said);
                tracing::info!("compliance: an answer kept with the held main meeting");
                return true;
            }
            if call_waiting::compliance_answer_for_held(&mut slot, &call, &found) {
                drop(slot);
                compliance_resolved(&call, &said);
                tracing::info!("compliance: an answer kept with its held call");
                return true;
            }
            // Another call shown: this one's gone. None at all: out of the
            // slot for a moment, looked for again.
            slot.outgoing.is_some() || slot.active.is_some()
        }
    })
    .await;
    if !routed {
        tracing::info!("compliance: an answer for a call no longer here dropped");
    }
}

/// Compliance recorders' newest states for the call window (its notice and
/// the recording indicator; TASK-0642): merged into the bots the window
/// already holds (each bot's newest state counts), the call recording while
/// any of them does.
fn publish_compliance(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    update: Vec<teams_cli::calling::compliance::ComplianceRecording>,
) {
    publish_compliance_in(qt, update, None);
}

/// publish_compliance, for the call shown when `generation` (call_generation)
/// was taken: dropped in the Qt thread when another call shows by then.
fn publish_compliance_in(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    update: Vec<teams_cli::calling::compliance::ComplianceRecording>,
    generation: Option<u64>,
) {
    publish_compliance_then(qt, update, generation, || {});
}

/// publish_compliance_in, with `published` run in the Qt thread once the
/// update is in its call (not when it's dropped for another call).
fn publish_compliance_then(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    update: Vec<teams_cli::calling::compliance::ComplianceRecording>,
    generation: Option<u64>,
    published: impl FnOnce() + Send + 'static,
) {
    use teams_cli::calling::compliance;
    tracing::info!(
        bots = update.len(),
        active = update.iter().filter(|b| b.active()).count(),
        "compliance recording"
    );
    let _ = qt.queue(move |_| {
        if generation.is_some_and(|g| g != call_generation()) {
            tracing::info!("compliance: an answer for an earlier call dropped");
            return;
        }
        let held = calling::call_compliance_json().to_string();
        let bots = compliance::bots_from_window_json(&held);
        // (The participant list's answer only fills a recorder not known
        // yet: Codex.)
        let v = compliance::window_json(&if generation.is_some() {
            compliance::filled(&bots, &update)
        } else {
            compliance::merged(&bots, &update)
        });
        if held != v {
            calling::set_call_compliance_json(QString::from(v.as_str()));
        }
        published();
    });
}

fn seed_roster(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    call: &outgoing::OutgoingCall,
) {
    // The joined call's ids reach the window before its roster (content
    // already shared there builds its frame from them), ahead of the
    // call being stored.
    publish_placed_ahead(call);
    // The join response's roster first: it has everyone's streams.
    let joined = call.joined_roster();
    let own_server_muted = call
        .endpoint_id()
        .and_then(|ep| joined.iter().find(|p| p.endpoint_id == ep))
        .map(|p| p.server_muted);
    tracing::info!(count = joined.len(), ?own_server_muted, "joined roster");
    let _ = qt.queue(move |mut this| this.as_mut().apply_roster(joined));
    // A compliance recorder already recording when we joined (TASK-0642):
    // its notice now, not at its next update.
    let recorders = call.joined_compliance();
    if !recorders.is_empty() {
        publish_compliance(qt, recorders);
    }
    // Recorders seen only in reduced form while it was preheated: asked
    // about once the call is the one shown (Codex).
    let reduced = call.reduced_bots();
    if !reduced.is_empty() {
        let (qt, tag) = (qt.clone(), call.call_tag().to_string());
        runtime().spawn(async move { fetch_compliance_of_call(&qt, reduced, Some(tag)).await });
    }
    // A meeting's pushes watched (TASK-0876): the window says when they
    // don't come.
    watch_meeting_pushes(qt, call, roster_push_watch::PushWatch::default());
    // Everyone else in the conversation: asked for without waiting, so the
    // call is stored and shown connected first (TASK-0497, TASK-0498), and
    // added once the answer comes, while it's still this call.
    let request = match call.participants_request() {
        Ok(r) => r,
        Err(e) => {
            tracing::info!("participants: {}", short_error(&e));
            return;
        }
    };
    let call_id = call.call_id().to_string();
    // Live roster updates from here on are noted (in the Qt thread's order,
    // as they're applied), so the list's older answer doesn't undo them.
    // (Never the same number twice, so an older call's answer can't take
    // a newer call's notes.)
    static ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let asked = ASKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    *roster_since().lock().unwrap_or_else(|e| e.into_inner()) =
        Some((asked, std::collections::HashSet::new()));
    let qt = qt.clone();
    runtime().spawn(async move {
        let answer = request.await;
        let _ = qt.queue(move |mut this| {
            let named_since = {
                let mut since = roster_since().lock().unwrap_or_else(|e| e.into_inner());
                match since.take() {
                    Some((n, named)) if n == asked => Some(named),
                    // A later call's list is being asked for: this one's
                    // answer is stale.
                    other => {
                        *since = other;
                        None
                    }
                }
            };
            let people = match answer {
                Ok(people) => people,
                Err(e) => {
                    tracing::info!("participants: {}", short_error(&e));
                    return;
                }
            };
            tracing::info!(count = people.len(), "call participants");
            let same_call = last_call_ids()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .placed
                .as_ref()
                .is_some_and(|p| p.0 == call_id);
            let Some(named_since) = named_since.filter(|_| same_call) else {
                return;
            };
            let missing = teams_cli::calling::roster::list_additions(
                &this.rust().roster,
                &named_since,
                people,
            );
            this.as_mut().apply_roster(missing)
        });
    });
}

/// The pushed rosterUpdates seen this run, per call tag (TASK-0876).
fn roster_pushes() -> &'static std::sync::Mutex<HashMap<String, u64>> {
    static PUSHES: OnceLock<std::sync::Mutex<HashMap<String, u64>>> = OnceLock::new();
    PUSHES.get_or_init(Default::default)
}

/// A pushed rosterUpdate for the call tagged `tag`.
fn note_roster_push(tag: &str) {
    let mut pushes = roster_pushes().lock().unwrap_or_else(|e| e.into_inner());
    // (A few calls' worth: an old call's count is never asked about again.)
    if pushes.len() > 32 && !pushes.contains_key(tag) {
        pushes.clear();
    }
    *pushes.entry(tag.to_string()).or_default() += 1;
}

/// How many rosterUpdates were pushed for the call tagged `tag`.
fn roster_pushes_of(tag: &str) -> u64 {
    roster_pushes()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(tag)
        .copied()
        .unwrap_or(0)
}

/// The push watches: only the newest sets the notice (a breakout room's
/// main meeting, a meeting left for another or rejoined, no longer does).
static PUSH_WATCHES: roster_push_watch::Watches = roster_push_watch::Watches::new();

/// The joined call `call`'s roster pushes watched while it's the call
/// shown, when it's a meeting ([`roster_push_watch`]); the notice off for
/// any other call.
fn watch_meeting_pushes(
    qt: &cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    call: &outgoing::OutgoingCall,
    state: roster_push_watch::PushWatch,
) {
    let watch = PUSH_WATCHES.begin();
    let _ = qt.queue(|_| calling::set_call_roster_pushes_missing(false));
    if call.meeting_info().is_none() {
        return;
    }
    let (qt, call_id, tag) = (
        qt.clone(),
        call.call_id().to_string(),
        call.call_tag().to_string(),
    );
    let resend_id = call_id.clone();
    let mut resent = false;
    runtime().spawn(async move {
        roster_push_watch::watch(
            state,
            || look_at_watched_call(call_id.clone(), tag.clone()),
            |missing| {
                // No first push: the call's callbacks registered again
                // once (TASK-0876's case (a)), as a new address would be.
                if missing == Some(roster_push_watch::Missing::NoFirstPush) && !resent {
                    resent = true;
                    runtime().spawn(resend_call_links(resend_id.clone()));
                }
                match missing {
                    Some(why) => tracing::warn!(
                        ?why,
                        pushes = roster_pushes_of(&tag),
                        "roster: this meeting's updates aren't reaching OST (who joins or leaves, mutes, recording); the call window says so"
                    ),
                    None => tracing::info!("roster: the updates notice is off (an update came, the call left the screen or it ended)"),
                }
                if PUSH_WATCHES.is_latest(watch) {
                    let on = missing.is_some();
                    let _ = qt.queue(move |_| calling::set_call_roster_pushes_missing(on));
                }
            },
        )
        .await;
    });
}

/// The call shown (`call_id`)'s callbacks registered again where they are,
/// once, when its first roster push never came (TASK-0876's case (a)): the
/// same request and retry as a move to a new address, in the same turn
/// (never two at once). The notice stays until a push comes.
async fn resend_call_links(call_id: String) {
    let _turn = links_update::turn().lock().await;
    let update = {
        let slot = call_slot().lock().await;
        slot.outgoing
            .as_ref()
            .filter(|c| c.call_id() == call_id)
            .and_then(|c| Some((c.links_update_here()?, c.call_tag().to_string())))
    };
    let Some((update, tag)) = update else {
        return;
    };
    tracing::info!(call = %call_id, "roster: no roster push since the join; registering the call's callbacks again once (UpdateConversationLinks)");
    let to = update.to().clone();
    let wanted = || {
        teams_cli::trouter::current_endpoint()
            .is_some_and(|(s, e)| to.1 == e && to.0.starts_with(s.trim_end_matches('/')))
    };
    // Recorded as a move's answer is: where the call's moves failed, this
    // is the one that takes its callbacks to the live session.
    let answered = || update.answered(roster_pushes_of(&tag));
    match links_update::send_recorded(|| update.send(), wanted, answered).await {
        Ok(reply) => tracing::info!(
            call = %call_id,
            answer = ?reply.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()),
            "roster: the conversation took the call's callbacks again"
        ),
        Err(e) => {
            tracing::warn!(call = %call_id, "roster: registering the call's callbacks again: {}", short_error(&e))
        }
    }
}

/// One look at the watched call `call_id` (tagged `tag`).
async fn look_at_watched_call(call_id: String, tag: String) -> roster_push_watch::Seen {
    let current = last_call_ids()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .placed
        .as_ref()
        .is_some_and(|p| p.0 == call_id);
    let slot = call_slot().lock().await;
    // (Not stored yet just after the join: not let in yet, for the watch.)
    let call = slot.outgoing.as_ref().filter(|c| c.call_id() == call_id);
    roster_push_watch::Seen {
        current,
        admitted: call.is_some_and(|c| !c.in_lobby()),
        pushes: roster_pushes_of(&tag),
        reaches_us: call.is_none_or(|c| c.pushes_reach_live_session()),
        relinks: call.map_or(0, |c| c.relinks()),
        pushes_at_relink: call.map_or(0, |c| c.pushes_at_relink()),
    }
}

/// Started once with the push channel (TASK-0914): each Trouter session
/// registered from now on has the calls' conversations take their
/// callbacks there ([`move_call_links`]).
pub(super) fn start_links_update(qt: cxx_qt::CxxQtThread<calling::qobject::CallBackend>) {
    runtime().spawn(links_update::follow(
        teams_cli::trouter::endpoint_changes(),
        links_update::nudge(),
        teams_cli::trouter::current_endpoint,
        move |surl, epid| move_call_links(qt.clone(), surl, epid),
    ));
}

/// The calls' conversations told to push to the Trouter session (`surl`,
/// `epid`), as Teams' updateLinksToTrouter does when its Trouter URL
/// changes: the call shown, and a meeting held under a breakout room. A
/// call whose callbacks are there already isn't asked again. Once the
/// call shown's conversation took them, what changed meanwhile is caught
/// up: its recorder's state from the answer's roster (when it has one), and
/// who joined or left from its participant list, read once.
async fn move_call_links(
    qt: cxx_qt::CxxQtThread<calling::qobject::CallBackend>,
    surl: String,
    epid: String,
) {
    let _turn = links_update::turn().lock().await;
    let (shown, held) = {
        let mut slot = call_slot().lock().await;
        let ask = |c: &mut outgoing::OutgoingCall| {
            let (id, tag) = (c.call_id().to_string(), c.call_tag().to_string());
            c.links_update_for(&surl, &epid).map(|u| ((id, tag), u))
        };
        let shown = slot.outgoing.as_mut().and_then(&ask);
        let held = slot.held_main.as_mut().and_then(|(c, _, _)| ask(c));
        (shown, held)
    };
    for (shown, ((call_id, tag), update)) in [(true, shown), (false, held)]
        .into_iter()
        .filter_map(|(s, u)| u.map(|u| (s, u)))
    {
        tracing::info!(
            call = %call_id,
            shown,
            "calls: the push address changed; registering the call's callbacks there (UpdateConversationLinks)"
        );
        let started = std::time::Instant::now();
        let wanted =
            || teams_cli::trouter::current_endpoint() == Some((surl.clone(), epid.clone()));
        // The answer recorded with the call as it comes, wherever the call
        // is then, even in neither slot (a breakout room being left:
        // resume_roster reads its list then). The pushes counted then: one
        // after it is one at the new address (roster_push_watch.rs).
        let answered = || update.answered(roster_pushes_of(&tag));
        let reply = match links_update::send_recorded(|| update.send(), wanted, answered).await {
            Ok(reply) => reply,
            Err(e) => {
                // (The notice stays: the conversation still pushes to the
                // old address.)
                tracing::warn!(call = %call_id, "calls: the call's callbacks weren't registered at the new push address: {}", short_error(&e));
                continue;
            }
        };
        let roster = links_update::answer_roster(&reply);
        tracing::info!(
            call = %call_id,
            took_ms = started.elapsed().as_millis() as u64,
            answer = ?reply.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()),
            roster = roster.is_some(),
            "calls: the conversation took the call's callbacks at the new push address"
        );
        let (shown, processing) = {
            let mut slot = call_slot().lock().await;
            let slot = &mut *slot;
            // (Where the call is now: a breakout room entered or left while
            // the request was out moved it between shown and held.)
            let Some((shown, call)) = links_update::call_now(
                slot.outgoing.as_mut(),
                slot.held_main.as_mut().map(|(c, _, _)| c),
                &call_id,
                |c| c.call_id(),
            ) else {
                continue;
            };
            let processing = roster
                .as_ref()
                .and_then(|r| call.apply_processing(r).then(|| call.processing()));
            (shown, processing)
        };
        if !shown {
            continue;
        }
        if let Some(p) = processing {
            tracing::info!(
                ?p,
                "call recorder processing changed (caught up after the push address changed)"
            );
            let _ = qt.queue(move |mut this| this.as_mut().show_processing(p));
        }
        catch_up_roster(qt.clone(), call_id).await;
    }
}

/// The call shown (`call_id`)'s participant list, read once after its
/// conversation took its callbacks at a new push address, and what it
/// changes applied (who joined, who left: roster::list_changes): what the
/// gap's pushes would have said. A push that comes while it's read is newer
/// than it: those it names are left as it has them, and the rest of the
/// list still applies (it's read once per address: dropped whole, whoever
/// left in the gap would stay shown, Codex).
async fn catch_up_roster(qt: cxx_qt::CxxQtThread<calling::qobject::CallBackend>, call_id: String) {
    let request = {
        let slot = call_slot().lock().await;
        let Some(call) = slot.outgoing.as_ref().filter(|c| c.call_id() == call_id) else {
            return;
        };
        call.participants_request()
    };
    // Live roster updates from here on are noted, as for the join's list
    // (seed_roster), under a number of this read's own: a later read's
    // takes over, and this one's answer is stale then.
    static ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let asked = ASKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    *catch_up_since().lock().unwrap_or_else(|e| e.into_inner()) =
        Some((asked, std::collections::HashSet::new()));
    let answer = match request {
        Ok(r) => r.await,
        Err(e) => Err(e),
    };
    let _ = qt.queue(move |mut this| {
        let named_since = {
            let mut since = catch_up_since().lock().unwrap_or_else(|e| e.into_inner());
            match since.take() {
                Some((n, named)) if n == asked => Some(named),
                other => {
                    *since = other;
                    None
                }
            }
        };
        let people = match answer {
            Ok(people) => people,
            Err(e) => {
                tracing::info!(
                    "roster: the participant list after the push address changed: {}",
                    short_error(&e)
                );
                return;
            }
        };
        let same_call = last_call_ids()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .placed
            .as_ref()
            .is_some_and(|p| p.0 == call_id);
        let Some(named_since) = named_since.filter(|_| same_call) else {
            return;
        };
        let me = core_user_mri().to_ascii_lowercase();
        let changes = teams_cli::calling::roster::list_changes(
            &this.rust().roster,
            &people,
            &me,
            &named_since,
        );
        tracing::info!(
            listed = people.len(),
            changes = changes.len(),
            pushed_meanwhile = named_since.len(),
            "roster: the participant list read after the push address changed"
        );
        if !changes.is_empty() {
            note_live_roster(&changes);
            this.as_mut().apply_roster(changes);
        }
    });
}

/// A participant list being read: which read it is, and the people live
/// roster updates have named since it was asked for ([`note_live_roster`]).
type NamedSince = std::sync::Mutex<Option<(u64, std::collections::HashSet<String>)>>;

/// While a participant list read after a push-address change is out
/// ([`catch_up_roster`]): which read that is, and the people live roster
/// updates have named since.
fn catch_up_since() -> &'static NamedSince {
    static SINCE: OnceLock<NamedSince> = OnceLock::new();
    SINCE.get_or_init(Default::default)
}

/// While a placed call's participant list is being asked for
/// ([`seed_roster`]): which request that is, and the people live roster
/// updates have named since.
fn roster_since() -> &'static NamedSince {
    static SINCE: OnceLock<NamedSince> = OnceLock::new();
    SINCE.get_or_init(Default::default)
}

/// A live roster update, as it's applied: noted for a participant list
/// still being asked for.
fn note_live_roster(delta: &[teams_cli::calling::roster::Participant]) {
    for since in [roster_since(), catch_up_since()] {
        if let Some((_, named)) = since.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            named.extend(delta.iter().map(|p| p.id.clone()));
        }
    }
}

/// Where a custom emoji's picture is cached (~/.cache/ost/custom-emoji).
fn custom_emoji_path(document_id: &str) -> Option<std::path::PathBuf> {
    (!document_id.is_empty()
        && document_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-'))
    .then(|| cache_base().join("custom-emoji").join(document_id))
}

fn custom_emoji_cached(document_id: &str) -> Option<std::path::PathBuf> {
    custom_emoji_path(document_id).filter(|p| p.exists())
}

/// A custom emoji's picture, downloaded once into the private cache.
async fn custom_emoji_file(
    client: &TeamsClient,
    document_id: &str,
) -> anyhow::Result<std::path::PathBuf> {
    let path = custom_emoji_path(document_id).context("Bad document id")?;
    if path.exists() {
        return Ok(path);
    }
    let bytes = api::custom_emoji::picture(client, document_id).await?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, bytes)?;
    Ok(path)
}

/// Teams' emoticon catalogue, loading it if needed.
async fn catalog_loaded() -> Option<std::sync::Arc<api::emoticons::Catalog>> {
    if let Some(c) = emoticon_catalog().read().unwrap().clone() {
        return Some(c);
    }
    match api::emoticons::load_catalog(&cache_base(), "en-us").await {
        Ok(c) => {
            let c = std::sync::Arc::new(c);
            *emoticon_catalog().write().unwrap() = Some(c.clone());
            Some(c)
        }
        Err(e) => {
            tracing::warn!("emoticons unavailable: {}", short_error(&e));
            None
        }
    }
}

/// Fill in the Teams emoticon pictures a message's HTML shows: Teams'
/// Fluent pictures (the 100 px asset for big ones, 50 px in the line).
async fn localize_emoticons(m: &mut api::messages::MessageView) {
    let mut ids = api::messages::emoticon_ids(&m.html);
    for p in &m.flow {
        ids.extend(api::messages::emoticon_ids(&p.html));
    }
    ids.extend(api::messages::emoticon_ids(&m.edit_html));
    ids.sort();
    ids.dedup();
    if ids.is_empty() {
        return;
    }
    let Some(catalog) = catalog_loaded().await else {
        return;
    };
    for id in ids {
        let marker = format!("{}{id}", api::messages::EMOTICON_SRC);
        // Big ones (alone in a message) get the sharper picture.
        let big = m.html.contains(&format!("{marker}\" width=\"50\""));
        let Some(url) = catalog.image_url(&id, if big { 100 } else { 50 }, false) else {
            continue;
        };
        match api::emoticons::image_file(&url, &cache_base()).await {
            Ok(path) => swap_src(m, &marker, &format!("file://{}", path.display())),
            Err(e) => tracing::warn!("emoticon picture failed: {}", short_error(&e)),
        }
    }
}

/// Put a cached file where a message's HTML (and its edit form) has a
/// placeholder src (`from`, a whole src value).
fn swap_src(m: &mut api::messages::MessageView, from: &str, to: &str) {
    let flow = m.flow.iter_mut().map(|p| &mut p.html);
    for html in [&mut m.html, &mut m.edit_html].into_iter().chain(flow) {
        if html.contains(from) {
            *html = swap_img_src(html, from, to);
        }
    }
    for e in m.edit_media.iter_mut().filter(|e| e.src == from) {
        e.src = to.to_string();
    }
}

/// `html` with every `<img>` whose own `src` is `from` pointing at `to`.
/// Only that attribute changes: text, or another attribute, that merely
/// reads `src="from"` stays as it is (TASK-0582).
fn swap_img_src(html: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find("<img") {
        let end = rest[i..].find('>').map_or(rest.len(), |e| i + e + 1);
        out.push_str(&rest[..i]);
        let tag = &rest[i..end];
        match api::tag_attr(tag, "src").filter(|v| *v == from) {
            Some(v) => {
                let at = v.as_ptr() as usize - tag.as_ptr() as usize;
                out.push_str(&tag[..at]);
                for c in to.chars() {
                    match c {
                        '&' => out.push_str("&amp;"),
                        '"' => out.push_str("&quot;"),
                        '<' => out.push_str("&lt;"),
                        '>' => out.push_str("&gt;"),
                        c => out.push(c),
                    }
                }
                out.push_str(&tag[at + v.len()..]);
            }
            None => out.push_str(tag),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// An announcement's banner picture, cached like the message's pictures.
/// A message's video clips with their posters cached (`thumb_local`).
/// A picture file's preview (Teams free records the picture's media store
/// view in the file's record): cached here, for its card.
async fn localize_file_previews(client: &TeamsClient, m: &mut api::messages::MessageView) {
    // A personal chat's message whose only file is a video: Teams free
    // shows the video's poster in OneDrive's player.
    if client.is_personal()
        && let [f] = m.files.as_mut_slice()
        && f.preview_url.is_empty()
        && api::personal_files::is_video(&f.name)
        && api::personal_files::onedrive_share_link(&f.share_url)
    {
        match cached_video_poster(client, &f.share_url).await {
            Ok(path) => f.preview_local = format!("file://{}", path.display()),
            Err(e) => tracing::debug!("video poster: {}", short_error(&e)),
        }
    }
    for f in m.files.iter_mut().filter(|f| !f.preview_url.is_empty()) {
        let Some(id) = api::personal_files::ams_object_id(&f.preview_url) else {
            continue;
        };
        let img = api::messages::InlineImage {
            id,
            url: f.preview_url.clone(),
            width: f.preview_width,
            height: f.preview_height,
            local_path: String::new(),
        };
        match cached_image(client, &img).await {
            Ok(path) => f.preview_local = format!("file://{}", path.display()),
            Err(e) => tracing::warn!("file preview download failed: {}", short_error(&e)),
        }
    }
}

fn ost_cache_subdir(sub: &str) -> anyhow::Result<std::path::PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))
        .ok_or_else(|| anyhow::anyhow!("No cache directory"))?;
    let dir = base.join("ost").join(sub);
    std::fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(base.join("ost"), std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(dir)
}

/// A shared video's poster (OneDrive's thumbnail), cached by its link.
async fn cached_video_poster(
    client: &TeamsClient,
    share_url: &str,
) -> anyhow::Result<std::path::PathBuf> {
    let path =
        ost_cache_subdir("images")?.join(api::personal_files::cache_name(share_url, "-poster"));
    // (A shared file can be replaced under its link: the poster is read
    // again after an hour.)
    let fresh = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < std::time::Duration::from_secs(3600));
    if fresh {
        return Ok(path);
    }
    let bytes = api::personal_files::video_thumbnail(client, share_url).await?;
    write_private(&path, &bytes)?;
    Ok(path)
}

async fn localize_videos(client: &TeamsClient, m: &mut api::messages::MessageView) {
    for v in m.videos.iter_mut() {
        let img = api::messages::InlineImage {
            id: format!("{}-thumb", v.id),
            url: v.thumb_url.clone(),
            width: 0,
            height: 0,
            local_path: String::new(),
        };
        match cached_image(client, &img).await {
            Ok(path) => v.thumb_local = format!("file://{}", path.display()),
            Err(e) => tracing::warn!("clip poster download failed: {}", short_error(&e)),
        }
    }
}

/// A recap card's recording thumbnails, cached (`thumb_local`).
async fn localize_recap(client: &TeamsClient, m: &mut api::messages::MessageView) {
    let mid = m.id.clone();
    let Some(r) = m.recap.as_mut() else { return };
    for (i, rec) in r
        .recordings
        .iter_mut()
        .enumerate()
        .filter(|(_, x)| !x.thumbnail_url.is_empty())
    {
        let img = api::messages::InlineImage {
            id: format!("{mid}-recap{i}"),
            url: rec.thumbnail_url.clone(),
            width: 0,
            height: 0,
            local_path: String::new(),
        };
        match cached_image(client, &img).await {
            Ok(path) => rec.thumb_local = format!("file://{}", path.display()),
            Err(e) => tracing::warn!(
                "recap thumbnail download failed ({}): {}",
                reqwest::Url::parse(&rec.thumbnail_url)
                    .ok()
                    .and_then(|u| u.host_str().map(str::to_string))
                    .unwrap_or_default(),
                short_error(&e)
            ),
        }
    }
}

/// Where played clips are kept: the cache's ost/videos (owner-only).
fn clip_cache_path(id: &str, quality: &str) -> anyhow::Result<std::path::PathBuf> {
    anyhow::ensure!(
        !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
        "Bad clip id"
    );
    anyhow::ensure!(
        quality
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "Bad quality"
    );
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))
        .ok_or_else(|| anyhow::anyhow!("No cache directory"))?;
    let name = if quality.is_empty() {
        format!("{id}.mp4")
    } else {
        format!("{id}-{quality}.mp4")
    };
    Ok(base.join("ost").join("videos").join(name))
}

async fn localize_banner(client: &TeamsClient, m: &mut api::messages::MessageView) {
    let Some(a) = m.announcement.as_mut() else {
        return;
    };
    if a.image_url.is_empty() {
        return;
    }
    // The AMS object id from …/objects/{id}/views/….
    let id: String = a
        .image_url
        .split("/objects/")
        .nth(1)
        .and_then(|r| r.split('/').next())
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if id.is_empty() {
        return;
    }
    let img = api::messages::InlineImage {
        id,
        url: a.image_url.clone(),
        width: a.image_width,
        height: a.image_height,
        local_path: String::new(),
    };
    match cached_image(client, &img).await {
        Ok(path) => a.image_local = format!("file://{}", path.display()),
        Err(e) => tracing::warn!("banner picture download failed: {}", short_error(&e)),
    }
}

/// The edit form's AMS pictures: their cached files (from `images`).
fn localize_edit_images(m: &mut api::messages::MessageView) {
    let cached: Vec<(String, String)> = m
        .images
        .iter()
        .filter(|i| !i.local_path.is_empty())
        .map(|i| (i.id.clone(), i.local_path.clone()))
        .collect();
    for (id, path) in cached {
        swap_src(m, &format!("{}{id}", api::messages::IMAGE_SRC), &path);
    }
}

/// Fill in the custom emoji pictures a message's HTML shows.
async fn localize_custom_emoji(client: &TeamsClient, m: &mut api::messages::MessageView) {
    let mut docs = api::messages::custom_emoji_docs(&m.html);
    for p in &m.flow {
        docs.extend(api::messages::custom_emoji_docs(&p.html));
    }
    docs.extend(api::messages::custom_emoji_docs(&m.edit_html));
    docs.sort();
    docs.dedup();
    // An edit sends custom emoji again with their picture's address.
    if let Some(base) = client.ams_v2_url() {
        for e in m.edit_media.iter_mut().filter(|e| e.kind == "custom") {
            if let Some(doc) = e.src.strip_prefix(api::messages::CUSTOM_EMOJI_SRC) {
                e.url = api::custom_emoji::picture_url(&base, doc, true);
            }
        }
    }
    for doc in docs {
        match custom_emoji_file(client, &doc).await {
            Ok(path) => swap_src(
                m,
                &format!("{}{doc}", api::messages::CUSTOM_EMOJI_SRC),
                &format!("file://{}", path.display()),
            ),
            Err(e) => tracing::warn!("custom emoji picture failed: {}", short_error(&e)),
        }
    }
}

/// An app catalog icon's address as QML may load it: an https one, else
/// none. The catalog is the tenant's; any other scheme (a `file://` or
/// `http://` icon) isn't handed to QML's image loader as it is.
fn https_icon(u: &str) -> String {
    if u.get(..8)
        .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
    {
        u.to_string()
    } else {
        String::new()
    }
}

/// A public picture (an app icon on Teams' CDN) kept in the private image
/// cache, named by its URL's hash.
async fn public_image_file(client: &TeamsClient, url: &str) -> anyhow::Result<std::path::PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))
        .ok_or_else(|| anyhow::anyhow!("No cache directory"))?;
    let dir = base.join("ost").join("images");
    let hash = url.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    });
    let path = dir.join(format!("app-{hash:016x}"));
    if path.exists() {
        // Pictures cached before SVGs were fixed for Qt.
        if let Ok(old) = std::fs::read(&path)
            && let Some(fixed) = teams_cli::svg::for_qt(&old)
        {
            let _ = std::fs::write(&path, fixed);
        }
        return Ok(path);
    }
    // App icons are small: capped like card pictures, in size and time.
    let fetched = tokio::time::timeout(api::emoticons::REMOTE_IMAGE_TIMEOUT, async {
        let resp = client.http().get(url).send().await?.error_for_status()?;
        teams_cli::net::read_capped(resp, api::emoticons::REMOTE_IMAGE_MAX_BYTES).await
    })
    .await
    .map_err(|_| anyhow::anyhow!("The picture took too long"))??;
    let bytes: Vec<u8> = teams_cli::svg::for_qt(&fetched).unwrap_or(fetched);
    std::fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        std::fs::set_permissions(base.join("ost"), std::fs::Permissions::from_mode(0o700))?;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&path)?;
        std::io::Write::write_all(&mut f, &bytes)?;
    }
    #[cfg(not(unix))]
    std::fs::write(&path, &bytes)?;
    Ok(path)
}

/// Names for the personal (Teams free) people a suggestions reply names
/// only by their id, as Teams' work client finds them (fetchTflProfiles;
/// TASK-0376). Quick or not at all: the suggestions don't wait long.
async fn suggest_names(client: &TeamsClient, reply: &serde_json::Value) -> api::autosuggest::Names {
    let mris = api::autosuggest::unnamed_people(reply);
    let mut names = api::autosuggest::Names::new();
    if mris.is_empty() {
        return names;
    }
    if let Ok(Ok(found)) = tokio::time::timeout(
        std::time::Duration::from_secs(3),
        api::directory::tfl_profiles(client, &mris),
    )
    .await
    {
        for p in found {
            let (Some(m), Some(n)) = (p["mri"].as_str(), p["displayName"].as_str()) else {
                continue;
            };
            if !n.trim().is_empty() {
                names.insert(m.to_ascii_lowercase(), n.trim().to_string());
            }
        }
    }
    names
}

/// Keep inline images in a private cache (~/.cache/ost/images, 0700/0600)
/// so they are fetched once.
/// Whether `id` can name a file in the image cache: letters, digits, '-'
/// and '_' only. The ids come from services (search suggestions pass them
/// through as they arrive), so anything else could reach a path outside
/// the cache folder.
pub(crate) fn image_cache_id_ok(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

async fn cached_image(
    client: &TeamsClient,
    img: &api::messages::InlineImage,
) -> anyhow::Result<std::path::PathBuf> {
    if !image_cache_id_ok(&img.id) {
        anyhow::bail!("Not a picture id");
    }
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))
        .ok_or_else(|| anyhow::anyhow!("No cache directory"))?;
    let dir = base.join("ost").join("images");
    let path = dir.join(&img.id);
    if path.exists() {
        return Ok(path);
    }
    let bytes = api::messages::fetch_image(client, &img.url).await?;
    std::fs::create_dir_all(&dir)?;
    // Written aside and moved in place: messages load their pictures
    // several at a time (TASK-0457), and one shown twice must never be
    // read half written.
    static PART: AtomicU64 = AtomicU64::new(0);
    let part = dir.join(format!(
        ".part-{}-{}",
        std::process::id(),
        PART.fetch_add(1, Ordering::Relaxed)
    ));
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        std::fs::set_permissions(base.join("ost"), std::fs::Permissions::from_mode(0o700))?;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&part)?;
        std::io::Write::write_all(&mut f, &bytes)?;
    }
    #[cfg(not(unix))]
    std::fs::write(&part, &bytes)?;
    std::fs::rename(&part, &path)?;
    Ok(path)
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod image_cache_id_tests {
    use super::image_cache_id_ok;

    /// Plain ids name a cache file; anything that could leave the folder,
    /// or name no file at all, is refused.
    #[test]
    fn only_plain_ids_name_cache_files() {
        assert!(image_cache_id_ok("0-weu-d1-0123abcdef"));
        assert!(image_cache_id_ok("abc_DEF-123-thumb"));
        for bad in [
            "",
            "..",
            "../x",
            "a/b",
            "a\\b",
            "/etc/passwd",
            "a.b",
            "a b",
            "a?b",
            "a%2fb",
            "\u{e9}",
        ] {
            assert!(!image_cache_id_ok(bad), "{bad:?}");
        }
    }
}

/// Where drafts are kept: the account's drafts.json (`state_file`,
/// owner-only). Teams keeps drafts on the device too, per account, and
/// roams them to the chat service only where `enableRoamMessageDraft` is
/// on (api::drafts).
fn drafts_path() -> Option<std::path::PathBuf> {
    state_file(DRAFTS_STEM)
}

/// A chat's unsent draft, as Teams keeps it: with its formatting.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
struct Draft {
    /// Its plain text (the Drafts list's preview).
    text: String,
    /// The compose box's HTML (RichText's export); "" for a plain draft.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    html: String,
    /// The fun picker's pictures in it (the compose box's `media`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    media: Vec<serde_json::Value>,
    /// Unix ms when last edited.
    time: u64,
    /// Where it roams (Teams' roamed drafts), once it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    roam: Option<RoamState>,
    /// Taken from another device: its edit form (as editing a sent
    /// message loads one) and the pictures in it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    edit_html: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    edit_media: Vec<serde_json::Value>,
    /// Another device's different draft for this chat (Teams' conflict).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    conflict: Option<RemoteDraft>,
    /// A message that couldn't go, back as at Send (0.6.1): `html` is the
    /// box's own document (not RichText's export), with its quote,
    /// schedule (Unix ms, 0 for none) and delivery option.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    qt_html: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    quote: Option<api::messages::Quote>,
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    schedule_ms: i64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    importance: String,
    /// A channel post's composer fields (the box's postFields form:
    /// subject, headline, banner colour and picture, reply setting, other
    /// channels), kept with a post that came back or was left unsent, so
    /// the post composer opens again with them (TASK-1024).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    post: Option<serde_json::Value>,
}

fn is_zero_i64(v: &i64) -> bool {
    *v == 0
}

/// A draft's place in the chat service's drafts.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
struct RoamState {
    /// The service's id ("" until it has one).
    #[serde(default)]
    id: String,
    /// The draft's clientmessageid, kept across its saves.
    #[serde(default)]
    client_message_id: String,
    /// Unix ms when this device's copy last matched the service's.
    #[serde(default)]
    synced: u64,
}

/// Another device's draft, as the service has it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
struct RemoteDraft {
    id: String,
    #[serde(default)]
    client_message_id: String,
    text: String,
    #[serde(default)]
    edit_html: String,
    #[serde(default)]
    edit_media: Vec<serde_json::Value>,
    time: u64,
}

/// Another device's draft taken as this chat's (changed there, or "Use
/// this version"), at `time`, in sync at `now`: its text and edit form,
/// and this device's quote, schedule, delivery option and channel post's
/// fields. A roamed draft is its message's HTML alone, so it never carries
/// those: dropping them
/// lost a schedule without a word, and the message then went at once
/// (TASK-1034). A schedule whose time has passed stays as it was: the box
/// shows it, and Send refuses it ("scheduled for a time in the past")
/// until it is changed or removed, as for any draft.
fn taken_draft(rd: &RemoteDraft, local: Option<&Draft>, time: u64, now: u64) -> Draft {
    let local = local.cloned().unwrap_or_default();
    Draft {
        text: rd.text.clone(),
        time,
        roam: Some(RoamState {
            id: rd.id.clone(),
            client_message_id: rd.client_message_id.clone(),
            synced: now,
        }),
        edit_html: rd.edit_html.clone(),
        edit_media: rd.edit_media.clone(),
        conflict: local.conflict.filter(|c| c.id != rd.id),
        quote: local.quote,
        schedule_ms: local.schedule_ms,
        importance: local.importance,
        post: local.post,
        ..Default::default()
    }
}

/// What each chat's draft last roamed as, for the roaming tasks: its
/// service id and a save counter (a newer save makes an older one moot).
#[derive(Default)]
struct RoamSlot {
    id: Option<String>,
    generation: u64,
    busy: std::sync::Arc<tokio::sync::Mutex<()>>,
}

fn roam_slots() -> &'static std::sync::Mutex<HashMap<String, RoamSlot>> {
    static SLOTS: OnceLock<std::sync::Mutex<HashMap<String, RoamSlot>>> = OnceLock::new();
    SLOTS.get_or_init(Default::default)
}

/// A draft in Teams' sent form: its HTML and mentions JSON.
fn draft_teams_form(d: &Draft) -> (String, String) {
    if !d.edit_html.is_empty() {
        let media: Vec<api::messages::ComposeMedia> =
            serde_json::from_value(serde_json::Value::Array(d.edit_media.clone()))
                .unwrap_or_default();
        let (html, mentions) = api::messages::teams_html_with_media(&d.edit_html, &media);
        return (
            html,
            if mentions.is_empty() {
                String::new()
            } else {
                serde_json::to_string(&mentions).unwrap_or_default()
            },
        );
    }
    if d.html.is_empty() {
        return (api::outbox::plain_html(&d.text), String::new());
    }
    let media: Vec<api::messages::ComposeMedia> =
        serde_json::from_value(serde_json::Value::Array(d.media.clone())).unwrap_or_default();
    let (html, mentions) = api::messages::teams_html_with_media(&d.html, &media);
    (
        html,
        if mentions.is_empty() {
            String::new()
        } else {
            serde_json::to_string(&mentions).unwrap_or_default()
        },
    )
}

/// The same draft text, give or take whitespace (Teams' HTML vs ours).
fn same_draft_html(a: &str, b: &str) -> bool {
    let norm = |s: &str| {
        s.replace("&nbsp;", " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    norm(a) == norm(b)
}

/// A drafts.json entry: older versions kept [text, time].
#[derive(serde::Deserialize)]
#[serde(untagged)]
#[allow(
    clippy::large_enum_variant,
    reason = "only lives while drafts.json is read"
)]
enum StoredDraft {
    Rich(Draft),
    Plain(String, u64),
}

/// drafts.json read, in either form.
fn parse_drafts(text: &str) -> HashMap<String, Draft> {
    serde_json::from_str::<HashMap<String, StoredDraft>>(text)
        .map(|all| {
            all.into_iter()
                .map(|(id, d)| {
                    let d = match d {
                        StoredDraft::Rich(d) => d,
                        StoredDraft::Plain(text, time) => Draft {
                            text,
                            time,
                            ..Default::default()
                        },
                    };
                    (id, d)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A draft's preview, as plain text: pictures (the editor's object
/// characters) left out, and a table's cells (Qt's cell markers) apart.
fn draft_preview(text: &str) -> String {
    text.replace('\u{fffc}', "")
        .replace(['\u{fdd0}', '\u{fdd1}'], " ")
}

fn load_drafts() -> HashMap<String, Draft> {
    drafts_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| parse_drafts(&t))
        .unwrap_or_default()
}

fn save_drafts(drafts: &HashMap<String, Draft>) -> anyhow::Result<()> {
    let path = drafts_path().ok_or_else(|| anyhow::anyhow!("No state directory"))?;
    save_drafts_at(&path, drafts)
}

/// Set as sign-out clears the drafts (Codex on #870): the window then
/// leaves its chat, and its box's save would write the signed-out
/// account's drafts again, without the account that owns them, for the
/// next sign-in here to show. Nothing is written until the next sign-in.
static DRAFTS_SEALED: AtomicBool = AtomicBool::new(false);

/// `save_drafts` to `path`; nothing while sealed (`seal_drafts`).
fn save_drafts_at(path: &std::path::Path, drafts: &HashMap<String, Draft>) -> anyhow::Result<()> {
    if DRAFTS_SEALED.load(Ordering::SeqCst) {
        return Ok(());
    }
    teams_cli::private_fs::create_private_dir(path.parent().expect("drafts file has a directory"))?;
    teams_cli::private_fs::write_private(path, serde_json::to_string(drafts)?.as_bytes())?;
    Ok(())
}

/// Signing out: the drafts kept in memory go (the file went with the
/// state files), and none are written again until the next sign-in.
fn seal_drafts(drafts: &mut Option<HashMap<String, Draft>>) {
    DRAFTS_SEALED.store(true, Ordering::SeqCst);
    *drafts = Some(HashMap::new());
}

/// Signed in after a sign-out: drafts are written again, and read again
/// from this account's file.
fn unseal_drafts(drafts: &mut Option<HashMap<String, Draft>>) {
    if DRAFTS_SEALED.swap(false, Ordering::SeqCst) {
        *drafts = None;
    }
}

/// App settings (theme and the like): $XDG_CONFIG_HOME/ost/desktop.json,
/// owner-only. Teams keeps these per user; OST keeps them per device. A
/// test-harness run can have a file of its own (`OST_HARNESS_SETTINGS`),
/// so a mode that changes a setting never writes the device's (TASK-0778).
fn settings_path() -> Option<std::path::PathBuf> {
    #[cfg(feature = "test-harness")]
    if let Some(own) = std::env::var_os("OST_HARNESS_SETTINGS").filter(|p| !p.is_empty()) {
        return Some(std::path::PathBuf::from(own));
    }
    std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
        .map(|b| b.join("ost").join("desktop.json"))
}

/// Settings ▸ Privacy ▸ Extended diagnostics data (Teams' clientPreferences
/// diagnosticsLogs.shouldPersistLogsIntoIDB, kept on this device).
pub fn extended_diagnostics() -> bool {
    load_settings()
        .get("shouldPersistLogsIntoIDB")
        .and_then(|v| v.as_str())
        == Some("true")
}

/// desktop.json as last read or written, with the file's modification
/// time and size then: it's read again only once the file changed (another
/// profile's OST shares it), not on every `setting()`.
type SettingsStamp = Option<(std::time::SystemTime, u64)>;
type SettingsCache = std::collections::HashMap<
    std::path::PathBuf,
    (SettingsStamp, serde_json::Map<String, serde_json::Value>),
>;
static SETTINGS: std::sync::LazyLock<std::sync::Mutex<SettingsCache>> =
    std::sync::LazyLock::new(Default::default);

/// desktop.json's modification time and size, if it's there.
fn settings_stamp(path: &std::path::Path) -> SettingsStamp {
    let m = std::fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// Run `f` on the settings (desktop.json), read again only if the file
/// changed since it was last read or written; a setting the organization's
/// policy locks reads as the policy sets it, whatever the file says.
fn with_settings<R>(f: impl FnOnce(&serde_json::Map<String, serde_json::Value>) -> R) -> R {
    let locked = policy_locked_settings();
    let f = move |m: &serde_json::Map<String, serde_json::Value>| {
        if locked.is_empty() {
            f(m)
        } else {
            f(&with_policy(m, locked))
        }
    };
    match settings_path() {
        Some(path) => settings_at(path, f),
        None => f(&Default::default()),
    }
}

/// The settings the organization's policy locks, with their values
/// (teams_cli::policy; read once at start).
pub(crate) fn policy_locked_settings() -> &'static serde_json::Map<String, serde_json::Value> {
    static LOCKED: OnceLock<serde_json::Map<String, serde_json::Value>> = OnceLock::new();
    LOCKED.get_or_init(|| teams_cli::policy::current().locked_settings())
}

/// `settings` with the policy's `locked` values over the user's.
fn with_policy(
    settings: &serde_json::Map<String, serde_json::Value>,
    locked: &serde_json::Map<String, serde_json::Value>,
) -> serde_json::Map<String, serde_json::Value> {
    let mut m = settings.clone();
    for (k, v) in locked {
        m.insert(k.clone(), v.clone());
    }
    m
}

/// Whether a change to the account setting `name` (Settings' `setProp`:
/// the whole value, or a nested patch of it) touches one the
/// organization's policy locks.
fn account_setting_locked(
    locked: &[(&str, &str, serde_json::Value)],
    name: &str,
    value: &serde_json::Value,
) -> bool {
    locked.iter().any(|(n, path, _)| {
        *n == name
            && (path.is_empty()
                || value
                    .pointer(&format!("/{}", path.replace('.', "/")))
                    .is_some())
    })
}

/// The synced account settings (`props`) with the values the policy locks
/// them to.
fn with_policy_account_settings(
    props: &mut serde_json::Value,
    locked: &[(&str, &str, serde_json::Value)],
) {
    for (name, path, value) in locked {
        if path.is_empty() {
            props[*name] = value.clone();
            continue;
        }
        let mut at = &mut props[*name];
        for k in path.split('.') {
            if !at.is_object() {
                *at = json!({});
            }
            at = &mut at[k];
        }
        *at = value.clone();
    }
}

/// Whether the organization's policy lets the app `app` use its host: apps
/// on its lists by ID, Teams' core apps (definition `isCoreApp`, asked once
/// per app and only when the lists would refuse it) whatever the lists say.
async fn app_host_allowed(app: &str) -> bool {
    let policy = teams_cli::policy::current();
    if app.is_empty() || policy.app_allowed(app, false) {
        return true;
    }
    if !policy.app_allowed(app, true) {
        return false;
    }
    let id = app.to_lowercase();
    if let Some(core) = CORE_APPS.lock().unwrap_or_else(|e| e.into_inner()).get(&id) {
        return *core;
    }
    let Ok(client) = TeamsClient::new().await else {
        return false;
    };
    let core = api::app_details::definitions(&client, std::slice::from_ref(&id))
        .await
        .ok()
        .and_then(|defs| {
            defs.iter()
                .find(|d| {
                    d["id"]
                        .as_str()
                        .is_some_and(|i| i.eq_ignore_ascii_case(&id))
                })
                .and_then(|d| d["isCoreApp"].as_bool())
        })
        .unwrap_or(false);
    CORE_APPS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(id, core);
    core
}

/// Which apps are Teams' core apps, as their definitions said
/// (`app_host_allowed` asks).
static CORE_APPS: std::sync::Mutex<std::collections::BTreeMap<String, bool>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Whether `app` is known to be one of Teams' core apps.
fn known_core_app(app: &str) -> bool {
    CORE_APPS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&app.to_lowercase())
        .copied()
        .unwrap_or(false)
}

/// Whether the organization's policy leaves an embedded app's device
/// permission `kind` to its saved setting: not for an app it blocks, and
/// no camera or microphone ("media") while it limits cameras or
/// microphones by name, since Chromium's own capture can't be held to
/// those names.
fn web_permission_allowed_by_policy(app: &str, kind: &str) -> bool {
    let policy = teams_cli::policy::current();
    let app_ok =
        policy.app_allowed(app, false) || (policy.app_allowed(app, true) && known_core_app(app));
    let devices_limited = policy.allowed_cameras.is_some() || policy.allowed_microphones.is_some();
    app_ok && (kind != "media" || !devices_limited)
}

/// A draft's compose HTML and its pictures with each GIF shown as the
/// editor's stand-in (no network) while the organization's policy turns
/// optional connected experiences off; the GIF's `url`, what's sent,
/// stays.
fn without_giphy(html: &str, media: &[serde_json::Value]) -> (String, Vec<serde_json::Value>) {
    gif_stand_ins(
        html,
        media,
        teams_cli::policy::current().connected_experiences_allowed(),
    )
}

/// [`without_giphy`] with the policy's answer (`allowed`): GIFs become
/// stand-ins while they aren't allowed, and come back when they are. Only
/// an `<img>`'s own `src` changes ([`swap_img_src`]), and a GIF comes back
/// only from an address a message's GIF may have (Giphy's media hosts, as
/// Qt reads it: `api::messages::gif_picture_url`).
fn gif_stand_ins(
    html: &str,
    media: &[serde_json::Value],
    allowed: bool,
) -> (String, Vec<serde_json::Value>) {
    let (mut html, mut media) = (html.to_string(), media.to_vec());
    if allowed {
        // A draft saved while they were off keeps the stand-ins: its GIFs
        // come back from their kept `url` once they're allowed again.
        for m in media.iter_mut() {
            let (Some(src), Some(url)) = (m["src"].as_str(), m["url"].as_str()) else {
                continue;
            };
            if !src.starts_with(api::messages::BLOCKED_GIF_SRC) {
                continue;
            }
            if let Some(url) = api::messages::gif_picture_url(url) {
                html = swap_img_src(&html, src, &url);
                m["src"] = json!(url);
            }
        }
        return (html, media);
    }
    for (i, m) in media.iter_mut().enumerate() {
        let Some(src) = m["src"].as_str().map(str::to_string) else {
            continue;
        };
        if m["kind"].as_str() != Some("gif") || !src.starts_with("https://") {
            continue;
        }
        let stand_in = format!("{}{i}", api::messages::BLOCKED_GIF_SRC);
        // (The editor's HTML holds the address escaped, `&amp;`.)
        html = swap_img_src(&html, &src, &stand_in);
        html = swap_img_src(&html, &src.replace('&', "&amp;"), &stand_in);
        m["src"] = json!(stand_in);
    }
    (html, media)
}

/// A conversation's tabs without the app tabs whose app the organization's
/// policy blocks (Posts, Files, Pages and websites aren't apps).
fn allowed_tabs(mut tabs: Vec<api::tabs::Tab>) -> Vec<api::tabs::Tab> {
    let policy = teams_cli::policy::current();
    tabs.retain(|t| t.kind != api::tabs::Kind::Extension || policy.app_allowed(&t.app_id, false));
    tabs
}

/// Why the organization's policy refuses the signed-in account (None: it
/// may be used, or nobody is signed in).
fn account_policy_refusal() -> Option<String> {
    let config = teams_cli::config::Config::load().ok()?;
    let me = config.identity()?;
    policy_refusal(
        teams_cli::policy::current(),
        me.is_personal(),
        config.tenant_id().as_deref(),
    )
}

/// Why the organization's policy refuses an account (`personal`, or a
/// work account of `tenant`), as the sign-in screen says it; None when it
/// may sign in.
fn policy_refusal(
    policy: &teams_cli::policy::Policy,
    personal: bool,
    tenant: Option<&str>,
) -> Option<String> {
    use teams_cli::policy::AccountRefusal;
    match policy.account_allowed(personal, tenant) {
        Ok(()) => None,
        Err(AccountRefusal::Personal) => Some(tr(
            "Your organization doesn't allow personal accounts in this app. Sign in with your work or school account.",
        )),
        Err(AccountRefusal::Tenant) => Some(tr(
            "Your organization doesn't allow this account in this app. Sign in with an account from your organization.",
        )),
    }
}

/// Whether the organization's policy locks the setting `name`.
pub(crate) fn setting_locked(name: &str) -> bool {
    policy_locked_settings().contains_key(name)
}

/// `with_settings` on the settings file at `path`.
fn settings_at<R>(
    path: std::path::PathBuf,
    f: impl FnOnce(&serde_json::Map<String, serde_json::Value>) -> R,
) -> R {
    let stamp = settings_stamp(&path);
    let mut cache = SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, map)) = cache.get(&path)
        && at.is_some()
        && *at == stamp
    {
        return f(map);
    }
    let map: serde_json::Map<String, serde_json::Value> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let out = f(&map);
    cache.insert(path, (stamp, map));
    out
}

pub(crate) fn load_settings() -> serde_json::Map<String, serde_json::Value> {
    with_settings(|m| m.clone())
}

/// Change the settings (desktop.json): `f` runs on the current settings
/// and its result is written. Writers on the GUI thread and on Tokio (the
/// update check, Better Together) take turns, and so do other profiles'
/// OSTs sharing the file (a lock next to it), so none loses another's
/// change.
pub(crate) fn update_settings(
    f: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>),
) -> anyhow::Result<()> {
    let path = settings_path().ok_or_else(|| anyhow::anyhow!("No config directory"))?;
    update_settings_at(path, f)
}

/// One settings change at a time in this process (`update_settings`).
static SETTINGS_WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// `update_settings` on the settings file at `path`.
fn update_settings_at(
    path: std::path::PathBuf,
    f: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>),
) -> anyhow::Result<()> {
    update_settings_with(path, policy_locked_settings(), f)
}

/// `update_settings_at`, refusing (writing nothing) a change to any of the
/// `locked` settings: the organization's policy decides those.
fn update_settings_with(
    path: std::path::PathBuf,
    locked: &serde_json::Map<String, serde_json::Value>,
    f: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>),
) -> anyhow::Result<()> {
    let _turn = SETTINGS_WRITE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = path.parent().expect("settings file has a directory");
    teams_cli::private_fs::create_private_dir(dir)?;
    let _other_processes = teams_cli::private_fs::FileLock::exclusive(&path);
    let mut map = settings_at(path.clone(), |m| m.clone());
    let before = map.clone();
    f(&mut map);
    if let Some(k) = locked.keys().find(|k| map.get(*k) != before.get(*k)) {
        anyhow::bail!("the setting {k} is managed by your organization");
    }
    teams_cli::private_fs::write_private(&path, serde_json::to_string_pretty(&map)?.as_bytes())?;
    // (Written through: the next read needs no file read.)
    let at = settings_stamp(&path);
    SETTINGS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(path, (at, map));
    Ok(())
}

/// Rooms' names and presence (by MRI), for Nearby (Teams resolves each
/// room it hears).
static ROOM_NAMES: std::sync::Mutex<std::collections::BTreeMap<String, (String, String)>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());
/// The rooms' presence activity and when it was read (Cast's room list
/// shows it: "In a meeting", "Presenting"; refreshed every 30 s).
static ROOM_ACTIVITY: std::sync::Mutex<
    std::collections::BTreeMap<String, (String, std::time::Instant)>,
> = std::sync::Mutex::new(std::collections::BTreeMap::new());

fn room_names() -> std::collections::BTreeMap<String, (String, String)> {
    ROOM_NAMES.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Rooms as Room audio lists them, with their presence (Teams shows it
/// under each room: "Available", "Offline").
async fn rooms_json(client: &TeamsClient, rooms: Vec<(String, String, String)>) -> String {
    let mris: Vec<String> = rooms.iter().map(|r| r.0.clone()).collect();
    let presences = teams_cli::api::presence::get_presences(client.http(), &mris)
        .await
        .unwrap_or_default();
    let mut cache = ROOM_NAMES.lock().unwrap_or_else(|e| e.into_inner());
    let out: Vec<serde_json::Value> = rooms
        .into_iter()
        .map(|(mri, name, email)| {
            let status = presences
                .iter()
                .find(|p| p.mri == mri)
                .map(|p| p.availability.clone())
                .unwrap_or_default();
            cache.insert(mri.clone(), (name.clone(), status.clone()));
            serde_json::json!({"mri": mri, "name": name, "email": email, "status": status})
        })
        .collect();
    serde_json::Value::Array(out).to_string()
}

/// The profile card of someone on Teams free, as Teams for personal use
/// shows it: `{id, mri, tfl: true, displayName, mail, phone, contact,
/// blocked, presence}`; `mail` only when they share it (else the card says
/// their contact details are hidden).
async fn tfl_profile_card(client: &TeamsClient, mri: &str) -> anyhow::Result<serde_json::Value> {
    let mris = [mri.to_string()];
    let (records, presences) = tokio::join!(
        api::directory::short_profile_records(client, &mris),
        teams_cli::api::presence::get_presences(client.http(), &mris)
    );
    let r = records?
        .into_iter()
        .find(|r| {
            r["mri"]
                .as_str()
                .is_some_and(|m| m.eq_ignore_ascii_case(mri))
        })
        .unwrap_or_default();
    let shared = |v: &serde_json::Value| v.as_str().filter(|e| e.contains('@')).map(str::to_string);
    let mail = if r["emailPrivate"].as_bool().unwrap_or(false) {
        None
    } else {
        shared(&r["email"])
    };
    let mut card = json!({
        "id": teams_cli::identity::mri_id(mri),
        "mri": mri,
        "tfl": true,
        "displayName": r["displayName"].as_str().unwrap_or_default(),
        "mail": mail.unwrap_or_default(),
        "phone": r["phones"].as_array().and_then(|l| l.first()).and_then(|p| p["number"].as_str()).unwrap_or_default(),
        "federated": r["type"].as_str() == Some("Federated"),
    });
    if let Ok(p) = presences
        && let Some(p) = p.into_iter().next()
    {
        card["presence"] = json!({
            "availability": p.availability, "activity": p.activity, "lastActive": p.last_active,
            "note": p.note_text, "noteHtml": p.note_html, "outOfOffice": p.out_of_office,
        });
    }
    // Whether they're in your contacts and on your block list (a personal
    // account's card offers Block contact).
    if client.is_personal() {
        let (contacts, blocked) = tokio::join!(
            api::tfl_people::contacts(client),
            api::tfl_people::blocked(client)
        );
        card["contact"] =
            json!(contacts.is_ok_and(|l| l.iter().any(|c| c.mri.eq_ignore_ascii_case(mri))));
        card["blocked"] =
            json!(blocked.is_ok_and(|l| l.iter().any(|b| b.eq_ignore_ascii_case(mri))));
    }
    Ok(card)
}

/// A personal account's People app as JSON for QML: `{personal, contacts:
/// [{mri, name, email, phone, company, job_title, federated, presence,
/// blocked}], blocked: [{mri, name}], notice, at}` (Teams free's buddy
/// list, block list and its contacts' presence).
async fn personal_people_json(
    client: &TeamsClient,
    notice: String,
) -> anyhow::Result<serde_json::Value> {
    let (contacts, blocked) = tokio::join!(
        api::tfl_people::contacts(client),
        api::tfl_people::blocked(client)
    );
    let contacts = contacts?;
    let blocked = blocked.unwrap_or_else(|e| {
        tracing::warn!("block list: {}", short_error(&e));
        Vec::new()
    });
    // (Contacts who aren't on Teams have no presence.)
    let mris: Vec<String> = contacts
        .iter()
        .filter(|c| !c.off_network)
        .map(|c| c.mri.clone())
        .collect();
    let presences = teams_cli::api::presence::get_presences(client.http(), &mris)
        .await
        .unwrap_or_else(|e| {
            tracing::info!("contacts' presence: {}", short_error(&e));
            Vec::new()
        });
    let is_blocked = |m: &str| blocked.iter().any(|b| b.eq_ignore_ascii_case(m));
    let list: Vec<serde_json::Value> = contacts
        .iter()
        .map(|c| {
            let mut v = json!(c);
            v["presence"] = json!(
                presences
                    .iter()
                    .find(|p| p.mri.eq_ignore_ascii_case(&c.mri))
                    .map(|p| p.availability.clone())
                    .unwrap_or_default()
            );
            v["blocked"] = json!(is_blocked(&c.mri));
            v
        })
        .collect();
    // The blocked people's names (Blocked users).
    let records = if blocked.is_empty() {
        Vec::new()
    } else {
        api::directory::short_profile_records(client, &blocked)
            .await
            .unwrap_or_default()
    };
    let blocked: Vec<serde_json::Value> = blocked
        .iter()
        .map(|m| {
            let name = records
                .iter()
                .find(|r| r["mri"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(m)))
                .and_then(|r| r["displayName"].as_str())
                .or_else(|| {
                    contacts
                        .iter()
                        .find(|c| c.mri.eq_ignore_ascii_case(m))
                        .map(|c| c.name.as_str())
                })
                .unwrap_or_default();
            json!({ "mri": m, "name": name })
        })
        .collect();
    Ok(
        json!({ "personal": true, "contacts": list, "blocked": blocked, "notice": notice,
               "at": teams_cli::clock::now_ms() }),
    )
}

/// The width a focused tile's video is asked for: the main stream at
/// 1080p (meeting_media's largest request).
const FOCUS_VIDEO_WIDTH: u32 = 1920;

/// Hand the chosen microphone and speaker to the call engine.
fn apply_audio_devices(map: &serde_json::Map<String, serde_json::Value>) {
    let get = |k: &str| {
        map.get(k)
            .and_then(|v| v.as_str())
            .filter(|v| !v.is_empty() && *v != "default")
            .map(str::to_string)
    };
    // OST_MIC_DEVICE=<name>: this instance's microphone (tests on a machine
    // whose settings file other instances share, e.g. a PipeWire null sink's
    // monitor playing test speech).
    let mic = std::env::var("OST_MIC_DEVICE")
        .ok()
        .filter(|d| !d.is_empty())
        .or_else(|| get("micDevice"));
    // OST_SPEAKER_DEVICE=<name>: the same for its speaker (e.g. a null
    // sink whose monitor records what the call plays).
    let speaker = std::env::var("OST_SPEAKER_DEVICE")
        .ok()
        .filter(|d| !d.is_empty())
        .or_else(|| get("speakerDevice"));
    teams_cli::calling::audio::set_preferred_devices(mic, speaker);
    // Teams' "Sync device buttons" (on unless turned off, kept on this
    // device as Teams' audioDeviceSyncEnabled) and the microphone whose
    // headset's buttons count.
    let sync = map.get("audioDeviceSyncEnabled").and_then(|v| v.as_str()) != Some("false");
    teams_cli::calling::hid_telephony::set_preferences(get("micDevice"), sync);
    // The same for a Bluetooth (HFP) headset's call commands.
    teams_cli::calling::hfp::set_preferences(get("micDevice"), sync);
    // Teams' Secondary Ringer and "Automatically adjust mic sensitivity".
    teams_cli::calling::ringtone::set_secondary(get("secondaryRinger").filter(|d| d != "none"));
    teams_cli::calling::apm::set_auto_gain(
        map.get("autoGainControl").and_then(|v| v.as_str()) != Some("off"),
    );
    // Teams' Efficiency mode: "auto" (the default) when this device is low
    // on resources, "on" always, "off" never.
    teams_cli::calling::webrtc_video::set_efficiency(
        match map.get("efficiencyMode").and_then(|v| v.as_str()) {
            Some("on") => true,
            Some("off") => false,
            _ => low_end_device(),
        },
    );
    // Teams' Noise suppression switch (on unless turned off).
    teams_cli::calling::apm::set_noise_level(
        if map.get("noiseSuppression").and_then(|v| v.as_str()) == Some("off") {
            teams_cli::calling::apm::NoiseLevel::Off
        } else {
            teams_cli::calling::apm::NoiseLevel::High
        },
    );
    // Teams' High fidelity music mode and its echo cancellation choice.
    let flag = |k: &str, default: bool| match map.get(k).and_then(|v| v.as_str()) {
        Some("on") => true,
        Some("off") => false,
        _ => default,
    };
    teams_cli::calling::apm::set_music_mode(flag("musicMode", false), flag("musicModeEcho", true));
    // Teams' Teletypewriter (TTY) mode, Spatial audio (off unless turned
    // on: enableSpatialAudioDefaultOn is off) and "Automatically adjust
    // camera controls" (unset: the camera keeps its own), all kept on this
    // device as Teams keeps them.
    let local = |k: &str| map.get(k).and_then(|v| v.as_str()).map(|v| v == "true");
    teams_cli::calling::apm::set_tty_mode(local("ttyMode").unwrap_or(false));
    teams_cli::calling::spatial::set_enabled(local("spatialAudio").unwrap_or(false));
    // Whether the speaker can play it decides if meetings ask for each
    // speaker's own audio (x-much2), as Teams' isSpatialCapable does.
    teams_cli::calling::spatial::set_capable(spatial_capable());
    teams_cli::calling::camera_controls::set_preferred_auto(local("autoCameraControls"));
    // The camera list ready before it's first shown.
    teams_cli::calling::camera::prepare();
}

/// Teams' isSpatialCapable for the speaker calls use: stereo and not
/// Bluetooth, from PipeWire's description of it.
fn spatial_capable() -> bool {
    // Asked whenever the call window's tiles move: PipeWire is asked
    // again every few seconds (a speaker plugged in or chosen shows).
    static LAST: std::sync::Mutex<Option<(std::time::Instant, bool)>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, v)) = *last
        && at.elapsed() < std::time::Duration::from_secs(5)
    {
        return v;
    }
    let v = speaker_spatial_capable();
    *last = Some((std::time::Instant::now(), v));
    v
}

fn speaker_spatial_capable() -> bool {
    let chosen = teams_cli::calling::audio::preferred_devices().1;
    let speaker = chosen.or_else(|| teams_cli::calling::pw_defaults::default_endpoints().1);
    let endpoints = teams_cli::calling::room_devices::audio_endpoints();
    let Some(e) = endpoints
        .iter()
        .find(|e| e.sink && Some(&e.name) == speaker.as_ref())
    else {
        return false;
    };
    // PipeWire leaves audio.channels out for some sinks: stereo then.
    teams_cli::calling::spatial::speaker_capable(
        if e.channels == 0 { 2 } else { e.channels },
        &e.bus,
    )
}

/// What the organization's policy sets on this device at each start:
/// auto-start as it says (the autostart entry written or removed).
pub(crate) fn apply_policy_at_start() {
    if let Some(on) = teams_cli::policy::current().auto_start
        && let Err(e) = set_autostart(on)
    {
        tracing::warn!("auto-start as the policy sets it: {}", short_error(&e));
    }
}

/// Start OST when you sign in to the desktop (an XDG autostart entry).
fn set_autostart(on: bool) -> anyhow::Result<()> {
    // (A harness run's goes in its own folder, TASK-1047.)
    #[cfg(feature = "test-harness")]
    let own = crate::harness_config::own_path("autostart");
    #[cfg(not(feature = "test-harness"))]
    let own: Option<std::path::PathBuf> = None;
    let dir = match own {
        Some(d) => d,
        None => std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
            })
            .ok_or_else(|| anyhow::anyhow!("No config directory"))?
            .join("autostart"),
    };
    let file = dir.join("ost-desktop.desktop");
    if !on {
        match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => return Ok(()),
        }
    }
    // From an AppImage, the AppImage itself (current_exe is inside its
    // mount, which is gone after it exits).
    let exe = match std::env::var_os("APPIMAGE") {
        Some(a) => std::path::PathBuf::from(a),
        None => std::env::current_exe()?,
    };
    let exec = desktop_exec_arg(&exe)?;
    std::fs::create_dir_all(&dir)?;
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=OST\nComment=Teams client\nExec={exec} --autostart\nIcon=io.github.RandyNorthrup.ost\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
    );
    std::fs::write(&file, entry)?;
    Ok(())
}

/// `path` as one argument of a desktop entry's `Exec=` key (the Desktop
/// Entry spec): double-quoted with `"`, `` ` ``, `$` and `\` escaped
/// inside the quotes, then `\` escaped again as the key's string value
/// requires, and `%` doubled so it isn't a field code. A path that isn't
/// UTF-8 or has a line break or another control character can't be
/// written into the entry, so it's refused.
fn desktop_exec_arg(path: &std::path::Path) -> anyhow::Result<String> {
    let p = path
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("The app's path isn't UTF-8"))?;
    anyhow::ensure!(
        !p.chars().any(char::is_control),
        "The app's path has a line break or control character"
    );
    let mut quoted = String::with_capacity(p.len() + 2);
    quoted.push('"');
    for c in p.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.push('"');
    Ok(quoted.replace('\\', r"\\").replace('%', "%%"))
}

/// As Teams' tray does: a "<app> Support Logs YYYY MM DD HH MM SS" folder
/// on the Desktop (local time), then the Desktop opened.
fn collect_support_files_now() {
    let result = (|| -> anyhow::Result<std::path::PathBuf> {
        let home = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_default();
        let desktop = xdg_user_dir("DESKTOP").unwrap_or_else(|| home.join("Desktop"));
        let stamp = teams_cli::clock::format(&teams_cli::clock::local_now(), "%Y %m %d %H %M %S");
        let dir = desktop.join(format!("OST Support Logs {stamp}"));
        // The Desktop as it is; the logs' own folder owner-only.
        std::fs::create_dir_all(&desktop)?;
        teams_cli::private_fs::create_private_dir(&dir)?;
        // The logs are copied masked line by line (feedback::mask_line), as
        // a feedback report's log is (review M-07.4).
        teams_cli::feedback::copy_masked(&crate::log_path(), &dir.join("ost-desktop.log"))?;
        // Extended diagnostics: the earlier sessions too.
        if crate::previous_log_path().exists() {
            teams_cli::feedback::copy_masked(
                &crate::previous_log_path(),
                &dir.join("ost-desktop.previous.log"),
            )?;
        }
        std::fs::write(
            dir.join("version.txt"),
            format!("OST desktop {}\n", env!("CARGO_PKG_VERSION")),
        )?;
        Ok(desktop)
    })();
    match result {
        Ok(desktop) => {
            let _ = open_with("xdg-open", desktop);
        }
        Err(e) => tracing::warn!("collect support files failed: {e:#}"),
    }
}

/// Show `p` selected in the desktop's file manager
/// (org.freedesktop.FileManager1.ShowItems); false when there is none.
async fn reveal_in_file_manager(p: &std::path::Path) -> bool {
    let uri = file_uri(p);
    let call = async {
        let conn = zbus::Connection::session().await?;
        conn.call_method(
            Some("org.freedesktop.FileManager1"),
            "/org/freedesktop/FileManager1",
            Some("org.freedesktop.FileManager1"),
            "ShowItems",
            &(vec![uri.as_str()], ""),
        )
        .await
        .map(|_| ())
    };
    match tokio::time::timeout(std::time::Duration::from_secs(25), call).await {
        Ok(Ok(())) => true,
        Ok(Err(e)) => {
            tracing::info!("file manager: {e}");
            false
        }
        Err(_) => false,
    }
}

/// A local path as a `file://` URI: every byte but RFC 3986's unreserved
/// characters and `/` percent-encoded, so the path's `%`, `#`, `?`, quotes
/// and backslashes can't change what it names (or end a GVariant string).
fn file_uri(path: &std::path::Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut out = String::from("file://");
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Whether a file's address may go to the browser: only what the link
/// gate takes as a web link.
fn browser_file_link(url: &str) -> bool {
    matches!(
        crate::link_gate::classify(url),
        Some(crate::link_gate::LinkKind::Web)
    )
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod desktop_hand_off_tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn exec_paths_are_quoted_and_escaped_as_the_desktop_entry_spec_says() {
        let exec = |p: &str| desktop_exec_arg(Path::new(p)).unwrap();
        assert_eq!(exec("/usr/bin/ost-desktop"), r#""/usr/bin/ost-desktop""#);
        assert_eq!(
            exec("/home/a b/OST.AppImage"),
            r#""/home/a b/OST.AppImage""#
        );
        // Inside the quotes `"` becomes `\"`; the string value then writes
        // that backslash as `\\`.
        assert_eq!(exec(r#"/x/"q""#), r#""/x/\\"q\\"""#);
        assert_eq!(exec("/x/`id`"), r#""/x/\\`id\\`""#);
        assert_eq!(exec("/x/$HOME"), r#""/x/\\$HOME""#);
        // One backslash: `\\` inside the quotes, `\\\\` in the file.
        assert_eq!(exec(r"/x/a\b"), r#""/x/a\\\\b""#);
        // A field code would be expanded: `%` is doubled.
        assert_eq!(exec("/x/100%u"), r#""/x/100%%u""#);
        // A line break would start a new key: refused.
        for bad in ["/x/a\nExec=evil", "/x/a\rb", "/x/a\tb", "/x/\u{1b}b"] {
            assert!(desktop_exec_arg(Path::new(bad)).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn file_uris_are_percent_encoded() {
        assert_eq!(
            file_uri(Path::new("/home/u/Downloads/report.pdf")),
            "file:///home/u/Downloads/report.pdf"
        );
        assert_eq!(
            file_uri(Path::new(r"/home/u/Downloads/a b'c\d%e#f?g.txt")),
            "file:///home/u/Downloads/a%20b%27c%5Cd%25e%23f%3Fg.txt"
        );
        assert_eq!(file_uri(Path::new("/tmp/ü")), "file:///tmp/%C3%BC");
    }

    /// A started child (xdg-open and the like) is waited for when it
    /// exits, not left a zombie until OST quits (review M-5).
    #[test]
    fn spawned_children_are_reaped() {
        let pids: Vec<u32> = (0..3)
            .map(|_| spawn_reaped(std::process::Command::new("true")).unwrap())
            .collect();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        for pid in pids {
            let stat = format!("/proc/{pid}/stat");
            while Path::new(&stat).exists() {
                assert!(
                    std::time::Instant::now() < deadline,
                    "child {pid} not reaped: {:?}",
                    std::fs::read_to_string(&stat)
                );
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
    }

    #[test]
    fn only_web_links_open_files_in_the_browser() {
        assert!(browser_file_link("https://contoso.sharepoint.com/x/y.docx"));
        for bad in [
            "",
            "https://",
            "https:///etc/passwd",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "mailto:a@example.com",
            "https://contoso.sharepoint.com/\nx",
            "smb://server/share",
        ] {
            assert!(!browser_file_link(bad), "{bad:?}");
        }
    }
}

/// How many notifications the Activity feed shows.
const ACTIVITY_LIMIT: usize = 200;

/// How long a downloaded picture (or "has none") is trusted before it is
/// fetched again.
const PHOTO_TTL: std::time::Duration = std::time::Duration::from_secs(24 * 3600);

/// A file (a path or `file://` address from QML) inside `dir`, as the file
/// system resolves it: links and `..` followed, so neither leads out. Its
/// real path, or None.
fn file_inside(path_or_url: &str, dir: Option<std::path::PathBuf>) -> Option<std::path::PathBuf> {
    crate::link_gate::local_path(path_or_url, &[dir?]).filter(|p| p.is_file())
}

/// The recorder's own folder: this profile's `recordings` (TASK-0995;
/// ~/.cache/ost/accounts/<profile>/recordings, owner-only, made without
/// following a link). Earlier versions' shared ~/.cache/ost/recordings is
/// [`LEGACY_RECORDINGS`], cleaned up once.
fn recordings_dir() -> Option<std::path::PathBuf> {
    match teams_cli::private_fs::account_dir("recordings") {
        Ok(d) => Some(d),
        Err(e) => {
            tracing::warn!("recordings folder: {e}");
            None
        }
    }
}

/// Where Recognition's photos wait while they are checked: this
/// profile's own `capture` folder, owner-only, gone at sign-out (TASK-0996).
fn capture_dir() -> Option<std::path::PathBuf> {
    teams_cli::private_fs::account_dir("capture").ok()
}

/// Where pictures are cached: ~/.cache/ost/photos (owner-only).
fn photo_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))
        .map(|b| b.join("ost").join("photos"))
}

/// Note a team picture's ETag; true when it differs from the one noted
/// before (or none was, while a picture is cached), so the cached picture
/// is stale.
fn team_picture_changed(group: &str, etag: &str) -> bool {
    let (Some(dir), false) = (photo_dir(), etag.is_empty()) else {
        return false;
    };
    let oid = group.to_ascii_lowercase();
    if oid.len() != 36 || !oid.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return false;
    }
    let file = dir.join(format!("team-{oid}.etag"));
    let before = std::fs::read_to_string(&file).ok();
    if before.as_deref() == Some(etag) {
        return false;
    }
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(&file, etag);
    match before {
        Some(_) => true,
        // First sight: stale only if a picture is already cached.
        None => std::fs::read_dir(&dir)
            .map(|d| {
                d.flatten().any(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    n.starts_with(&format!("team-{oid}-")) && !n.ends_with(".etag")
                })
            })
            .unwrap_or(false),
    }
}

/// Note that an avatar asked for `mri`'s name by `asked`: true when no
/// lookup for that person has started (start one), false when one has (in
/// flight: `asked` is told with the others when it ends; or done without a
/// name: not asked again this session).
pub(crate) fn name_lookup_asked(
    lookups: &mut HashMap<String, Vec<String>>,
    mri: &str,
    asked: &str,
) -> bool {
    match lookups.get_mut(mri) {
        Some(waiting) => {
            if !waiting.iter().any(|a| a == asked) {
                waiting.push(asked.to_string());
            }
            false
        }
        None => {
            lookups.insert(mri.to_string(), vec![asked.to_string()]);
            true
        }
    }
}

/// A work person's MRI ("8:orgid:<oid>", lower case) from an avatar's id
/// ("8:orgid:<oid>" or a bare object id); None for anything else (a team,
/// a chat, a bot, Teams free, "me").
pub(crate) fn person_mri(id: &str) -> Option<String> {
    let oid = teams_cli::identity::work_object_id(id).unwrap_or(id);
    (oid.len() == 36 && oid.chars().all(|c| c.is_ascii_hexdigit() || c == '-'))
        .then(|| format!("8:orgid:{}", oid.to_ascii_lowercase()))
}

/// The owner and object id behind a photo_for id.
fn photo_target(id: &str, my_oid: Option<&str>) -> Option<(api::directory::PhotoOwner, String)> {
    use api::directory::PhotoOwner;
    // A meeting guest has no directory id: Teams draws them by name.
    if id.starts_with("8:teamsvisitor:") {
        return Some((PhotoOwner::Named, String::new()));
    }
    // A group chat: its own picture, else Teams' merged picture of its
    // members; "chatmembers:" always the merged one (Change profile
    // picture's way back to it).
    let merged = id.strip_prefix("chatmembers:");
    if let Some(thread) = id.strip_prefix("chat:").or(merged) {
        let valid = thread.starts_with("19:")
            && thread.len() < 200
            && !thread.contains(['/', '?', '#', ' ']);
        let target = if merged.is_some() {
            format!("{thread}{}", api::directory::MERGED_ONLY)
        } else {
            thread.to_string()
        };
        return valid.then_some((PhotoOwner::Chat, target));
    }
    // Someone known by mail (an event's organizer): looked up when fetched.
    if let Some(mail) = id.strip_prefix("mail:") {
        let valid = mail.contains('@')
            && mail.len() < 256
            && mail
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"@._-+'".contains(&b));
        return valid.then(|| (PhotoOwner::Mail, mail.to_ascii_lowercase()));
    }
    // Someone in SharePoint's sharing dialogs, by sign-in address:
    // SharePoint's own picture.
    if let Some(mail) = id.strip_prefix("sp:") {
        let valid = mail.contains('@')
            && mail.len() < 256
            && mail
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"@._-+'".contains(&b));
        return valid.then(|| (PhotoOwner::SharePoint, mail.to_ascii_lowercase()));
    }
    // Someone on Teams free (8:live:…): asked for by their MRI.
    if teams_cli::identity::is_consumer_mri(id) {
        let cid = teams_cli::identity::mri_id(id).to_ascii_lowercase();
        return api::directory::consumer_id_ok(&cid).then_some((PhotoOwner::Consumer, cid));
    }
    let (owner, oid) = if id == "me" {
        (PhotoOwner::User, my_oid?.to_string())
    } else if let Some(g) = id.strip_prefix("team:") {
        (PhotoOwner::Team, g.to_string())
    } else {
        (
            PhotoOwner::User,
            teams_cli::identity::work_object_id(id)
                .unwrap_or(id)
                .to_string(),
        )
    };
    let valid = oid.len() == 36 && oid.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    valid.then_some((owner, oid.to_ascii_lowercase()))
}

/// A picture's name in the cache (`<owner>-<id>-<name hash>`): the name is
/// part of it, as Teams draws initials pictures from it; thread ids (and
/// Teams free and mail ids) aren't file names and go by their hash.
fn photo_key(owner: api::directory::PhotoOwner, oid: &str, name: &str) -> String {
    use api::directory::PhotoOwner;
    let fnv = |s: &str| {
        s.bytes().fold(0x811c9dc5u32, |h, b| {
            (h ^ b as u32).wrapping_mul(0x01000193)
        })
    };
    let oid_key = if matches!(
        owner,
        PhotoOwner::Chat | PhotoOwner::Mail | PhotoOwner::Consumer | PhotoOwner::SharePoint
    ) {
        format!("{:08x}", fnv(oid))
    } else {
        oid.to_string()
    };
    let kind = match owner {
        PhotoOwner::Team => "team",
        PhotoOwner::Named => "named",
        PhotoOwner::User => "user",
        PhotoOwner::Chat => "chat",
        PhotoOwner::Mail => "mail",
        PhotoOwner::Consumer => "tfl",
        PhotoOwner::SharePoint => "sp",
    };
    format!("{kind}-{oid_key}-{:08x}", fnv(name))
}

/// Pictures asked for ahead of their avatars (TASK-0853): the chat list's
/// first chats as it first comes, an opened chat's senders as its messages
/// come. Each one not cached, or not checked within PHOTO_TTL, is
/// downloaded (four at a time) into the cache, where the avatars made for
/// them find it at once. `people`: (avatar id, name) as the avatars ask.
pub(crate) fn prefetch_photos(people: Vec<(String, String)>) {
    // (The cache's daily sweep, when one is due: TASK-0887.)
    if let Some(dir) = photo_dir() {
        sweep_photo_cache_when_due(dir);
    }
    let my_oid = teams_cli::config::Config::load()
        .ok()
        .and_then(|c| c.object_id());
    let mut seen = HashSet::new();
    let wanted: Vec<_> = people
        .into_iter()
        .filter(|(id, name)| !name.trim().is_empty() && seen.insert(id.clone()))
        .filter_map(|(id, name)| {
            let (owner, oid) = photo_target(&id, my_oid.as_deref())?;
            let key = photo_key(owner, &oid, &name);
            let (_, fresh) = photo_from_disk(&key);
            (!fresh).then_some((owner, oid, name, key))
        })
        .take(40)
        .collect();
    if wanted.is_empty() {
        return;
    }
    runtime().spawn(async move {
        use futures::StreamExt;
        let n = wanted.len();
        let done = futures::stream::iter(wanted)
            .map(|(owner, oid, name, key)| async move {
                // (A group chat's picture dropped meanwhile: this one goes,
                // as an avatar's own fetch's would.)
                let started = backend_qobject::chat_fetch_start(owner, &oid);
                let ok = fetch_photo(owner, &oid, &name, &key).await.is_ok();
                backend_qobject::chat_fetch_landed(started.as_ref(), &key, ok) && ok
            })
            .buffer_unordered(4)
            .filter(|ok| std::future::ready(*ok))
            .count()
            .await;
        tracing::debug!("pictures prefetched: {done} of {n}");
    });
}

/// A cached picture's URL: its file, with the file's write time as the
/// fragment, so a picture the background refresh replaced is a new URL to
/// the image cache, and one it found unchanged keeps its URL (TASK-0853).
fn photo_url(jpg: &std::path::Path) -> String {
    let version = jpg
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("file://{}#{version}", jpg.display())
}

/// What an avatar shows for a cached picture: a person's or group chat's as
/// the round PNG made from it (`<key>.round.png`, made again when the
/// picture is newer; see ost_round_picture), a team's (rounded squares) as
/// it is; versioned as [`photo_url`].
fn avatar_url(jpg: &std::path::Path) -> String {
    let url = photo_url(jpg);
    match round_picture(jpg) {
        Some(round) => {
            let version = url.rsplit_once('#').map(|(_, v)| v).unwrap_or("0");
            format!("file://{}#{version}", round.display())
        }
        None => url,
    }
}

/// The round PNG of a cached picture, made when missing or older than it;
/// None for a team's picture or when it can't be made.
fn round_picture(jpg: &std::path::Path) -> Option<std::path::PathBuf> {
    let name = jpg.file_name()?.to_str()?;
    if name.starts_with("team-") {
        return None;
    }
    let key = name.strip_suffix(".jpg")?;
    let round = jpg.with_file_name(format!("{key}.round.png"));
    // (Under the picture's store lock, Codex on #703: a store replacing the
    // JPEG while it's rounded would leave a round copy of the old picture
    // newer than the new one, kept for good. The store and the rounding
    // now take turns.)
    let _one_at_a_time = photo_store_lock(key);
    let at = |p: &std::path::Path| p.metadata().and_then(|m| m.modified()).ok();
    let source = at(jpg)?;
    if let Some(r) = at(&round)
        && r >= source
    {
        return Some(round);
    }
    // (A file of its own, as store_photo's: an avatar's fetch and a
    // prefetch may round one picture at once.)
    let tmp = unique_tmp(&round, "tmp.png");
    let src = std::ffi::CString::new(jpg.to_str()?).ok()?;
    let dst = std::ffi::CString::new(tmp.to_str()?).ok()?;
    // SAFETY: two C strings; ost_round_picture only reads and writes files
    // (QImage and QPainter on its own image, any thread).
    if !unsafe { ost_round_picture(src.as_ptr(), dst.as_ptr(), 196) } {
        let _ = std::fs::remove_file(&tmp);
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    if std::fs::rename(&tmp, &round).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return None;
    }
    Some(round)
}

/// When a cached picture (or its absence) was last confirmed: its own write
/// time, or a later check that found it unchanged (`<key>.checked`).
fn photo_checked_age(
    dir: &std::path::Path,
    key: &str,
    file: &std::path::Path,
) -> Option<std::time::Duration> {
    let at = |p: &std::path::Path| p.metadata().and_then(|m| m.modified()).ok();
    let last = match (at(file), at(&dir.join(format!("{key}.checked")))) {
        (Some(a), Some(b)) => a.max(b),
        (a, b) => a.or(b)?,
    };
    last.elapsed().ok()
}

/// A cached picture: Some(Some(url)) when there is one, Some(None) when
/// the account has none; `fresh` says whether it is within PHOTO_TTL.
fn photo_from_disk(key: &str) -> (Option<Option<String>>, bool) {
    let Some(dir) = photo_dir() else {
        return (None, false);
    };
    let fresh =
        |p: &std::path::Path| photo_checked_age(&dir, key, p).is_some_and(|age| age < PHOTO_TTL);
    let jpg = dir.join(format!("{key}.jpg"));
    if jpg.exists() {
        return (Some(Some(avatar_url(&jpg))), fresh(&jpg));
    }
    let none = dir.join(format!("{key}.none"));
    if none.exists() {
        return (Some(None), fresh(&none));
    }
    (None, false)
}

/// The newest cached picture of a person whatever name it was asked with
/// (`user-<oid>-*.jpg`): what an avatar shows at once while the name isn't
/// known yet (TASK-0853).
fn photo_by_id_from_disk(prefix: &str) -> Option<String> {
    Some(avatar_url(&photo_by_id_in(&photo_dir()?, prefix)?))
}

fn photo_by_id_in(dir: &std::path::Path, prefix: &str) -> Option<std::path::PathBuf> {
    let newest = std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|e| {
            let n = e.file_name();
            let n = n.to_string_lossy();
            n.starts_with(prefix) && n.ends_with(".jpg")
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max_by_key(|(t, _)| *t)?;
    Some(newest.1)
}

/// What a picture download did to the cache.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PhotoFetched {
    /// The picture's URL, or None when the account has none.
    pub url: Option<String>,
    /// Whether it differs from what was cached before (a new or changed
    /// picture, or one that went away): only then do avatars swap.
    pub changed: bool,
}

/// Download a picture into the cache (asked with the kept copy's ETag, if
/// any): a new or changed picture is written with its ETag, an unchanged
/// one is only marked checked (`<key>.checked`), so its file and URL stay.
async fn fetch_photo(
    owner: api::directory::PhotoOwner,
    oid: &str,
    name: &str,
    key: &str,
) -> anyhow::Result<PhotoFetched> {
    let client = TeamsClient::new().await?;
    let dir = photo_dir().ok_or_else(|| anyhow::anyhow!("No cache directory"))?;
    let jpg = dir.join(format!("{key}.jpg"));
    let etag_file = dir.join(format!("{key}.etag"));
    let kept_etag = jpg
        .exists()
        .then(|| std::fs::read_to_string(&etag_file).ok())
        .flatten();
    let picture =
        api::directory::photo_versioned(&client, owner, oid, name, kept_etag.as_deref()).await?;
    let mut fetched = match store_photo(&dir, key, picture) {
        // (The picture the ETag described went while its 304 was on the way,
        // the cache's sweep among others, TASK-0887: asked for again without
        // the ETag, so the avatar waiting for it gets it.)
        Err(e) if e.downcast_ref::<PictureNotKept>().is_some() => {
            let again = api::directory::photo_versioned(&client, owner, oid, name, None).await?;
            store_photo(&dir, key, again)?
        }
        other => other?,
    };
    if fetched.url.is_some() {
        fetched.url = Some(avatar_url(&jpg));
    }
    Ok(fetched)
}

/// The lock a picture's cache update holds (Codex on #703): an avatar's
/// fetch and a prefetch storing different versions of one picture at once
/// could leave picture A beside ETag B, and B's 304 would then keep A for
/// good. Locks striped by the key's hash: a store is a few file writes, and
/// two pictures sharing a stripe only wait for each other.
fn photo_store_lock(key: &str) -> std::sync::MutexGuard<'static, ()> {
    static LOCKS: [std::sync::Mutex<()>; 16] = [const { std::sync::Mutex::new(()) }; 16];
    let h = key.bytes().fold(0x811c9dc5u32, |h, b| {
        (h ^ b as u32).wrapping_mul(0x01000193)
    });
    LOCKS[h as usize % LOCKS.len()]
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// How long a picture stays in the cache unchecked: one not shown for this
/// long goes (a picture shown is checked once it's older than PHOTO_TTL).
const PHOTO_MAX_AGE: std::time::Duration = std::time::Duration::from_secs(30 * 24 * 3600);
/// The cache's size above which the least recently checked pictures go.
const PHOTO_CAP: u64 = 150 * 1024 * 1024;
/// The sweep runs at most this often (its time is the `.swept` file's).
const PHOTO_SWEEP_EVERY: std::time::Duration = std::time::Duration::from_secs(24 * 3600);

/// A picture's files: `<kind>-<oid key>-<8 hex>` then `.jpg`, `.round.png`,
/// `.etag`, `.none` or `.checked` ([`photo_key`]'s keys). The key for such a
/// file, None for any other: a team's ETag note (`team-<oid>.etag`), a
/// chat's note (`chat-<h>.pic`), a temporary file, the sweep's own mark, or
/// anything unknown, which the sweep leaves alone (TASK-0887).
fn picture_file_key(name: &str) -> Option<&str> {
    let (key, ext) = name.split_once('.')?;
    if !PICTURE_FILES.contains(&ext) {
        return None;
    }
    let (kind, rest) = key.split_once('-')?;
    if !matches!(
        kind,
        "team" | "named" | "user" | "chat" | "mail" | "tfl" | "sp"
    ) {
        return None;
    }
    let (_, hash) = rest.rsplit_once('-')?;
    (hash.len() == 8 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then_some(key)
}
const PICTURE_FILES: [&str; 5] = ["jpg", "round.png", "etag", "none", "checked"];

/// A picture's newest write or check and its size on disk, over its files.
fn picture_state(dir: &std::path::Path, key: &str) -> Option<(std::time::SystemTime, u64)> {
    let mut newest = None;
    let mut bytes = 0;
    for ext in PICTURE_FILES {
        if let Ok(m) = std::fs::metadata(dir.join(format!("{key}.{ext}"))) {
            bytes += m.len();
            if let Ok(t) = m.modified() {
                newest = newest.max(Some(t));
            }
        }
    }
    newest.map(|t| (t, bytes))
}

/// Remove a picture's files, under its store lock, if it hasn't been
/// written or checked since `seen` (a store or a refresh under way, or one
/// since the sweep looked, keeps it). The bytes freed, or None if it stays.
fn remove_picture_unless_newer(
    dir: &std::path::Path,
    key: &str,
    seen: std::time::SystemTime,
) -> Option<u64> {
    let _one_at_a_time = photo_store_lock(key);
    let (newest, bytes) = picture_state(dir, key)?;
    if newest > seen {
        return None;
    }
    for ext in PICTURE_FILES {
        let _ = std::fs::remove_file(dir.join(format!("{key}.{ext}")));
    }
    Some(bytes)
}

/// The picture cache's sweep (TASK-0887): every picture whose newest write
/// or check is older than `max_age` goes; then, while the cache is above
/// `cap` bytes, the least recently checked go. Each picture is removed
/// whole and under its store lock; files that aren't a picture's stay, and
/// count towards the size. The keys removed.
fn sweep_photo_cache(dir: &std::path::Path, max_age: std::time::Duration, cap: u64) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut pictures: HashMap<String, (std::time::SystemTime, u64)> = HashMap::new();
    let mut total = 0u64;
    for e in entries.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if !m.is_file() {
            continue;
        }
        total += m.len();
        let name = e.file_name().to_string_lossy().into_owned();
        if let Some(key) = picture_file_key(&name) {
            let t = m.modified().unwrap_or(std::time::UNIX_EPOCH);
            let p = pictures
                .entry(key.to_string())
                .or_insert((std::time::UNIX_EPOCH, 0));
            p.0 = p.0.max(t);
            p.1 += m.len();
        }
    }
    let now = std::time::SystemTime::now();
    let mut order: Vec<_> = pictures.into_iter().collect();
    // (Least recently checked first: the age rule's, then the cap's order.)
    order.sort_by(|a, b| a.1.0.cmp(&b.1.0).then_with(|| a.0.cmp(&b.0)));
    let mut removed = Vec::new();
    for (key, (newest, _)) in order {
        let old = now.duration_since(newest).is_ok_and(|age| age > max_age);
        if !old && total <= cap {
            break;
        }
        if let Some(freed) = remove_picture_unless_newer(dir, &key, newest) {
            total = total.saturating_sub(freed);
            removed.push(key);
        }
    }
    removed
}

/// The in-memory pictures (`photos`: "<id>\u{1f}<name>" to a file URL) that
/// show one of the pictures the sweep removed (`keys`): forgotten, so the
/// next ask fetches them again.
fn swept_entries(photos: &HashMap<String, Option<String>>, keys: &[String]) -> Vec<String> {
    // (Each URL's picture key read once and looked up: a sweep may remove
    // thousands, and this runs on the Qt thread. Codex on #766.)
    let keys: HashSet<&str> = keys.iter().map(String::as_str).collect();
    photos
        .iter()
        .filter(|(_, url)| {
            url.as_deref()
                .and_then(url_picture_key)
                .is_some_and(|k| keys.contains(k))
        })
        .map(|(id_key, _)| id_key.clone())
        .collect()
}

/// The picture key of a cached picture's URL ("file:///…/<key>.round.png#1"
/// or "…/<key>.jpg#g2"): its file name up to the first dot.
fn url_picture_key(url: &str) -> Option<&str> {
    let path = url.split('#').next()?;
    let name = path.rsplit('/').next()?;
    name.split('.').next().filter(|k| !k.is_empty())
}

/// Run the cache's sweep (and the old temporary files' one) if a day has
/// gone since the last, off the calling thread; the pictures it removed are
/// forgotten by the Backend, whose avatars keep showing them until they are
/// fetched again (TASK-0887).
fn sweep_photo_cache_when_due(dir: std::path::PathBuf) {
    let mark = dir.join(".swept");
    let due = std::fs::metadata(&mark)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_none_or(|age| age >= PHOTO_SWEEP_EVERY);
    // (The mark first: another prefetch meanwhile doesn't sweep again.)
    if !due || !dir.is_dir() || write_private(&mark, b"").is_err() {
        return;
    }
    runtime().spawn_blocking(move || {
        let started = std::time::Instant::now();
        sweep_photo_tmps(&dir, std::time::Duration::from_secs(3600));
        let removed = sweep_photo_cache(&dir, PHOTO_MAX_AGE, PHOTO_CAP);
        tracing::info!(
            removed = removed.len(),
            ms = started.elapsed().as_millis() as u64,
            "picture cache swept"
        );
        if !removed.is_empty()
            && let Some(qt) = QT_THREAD.get()
        {
            let _ = qt.queue(move |this| this.forget_swept_photos(&removed));
        }
    });
}

/// Remove the picture cache's temporary files older than `age` (a store
/// or a rounding a crash cut short: each write's name is its own, so none
/// is ever written over). A write takes milliseconds: an hour-old one is
/// nobody's.
fn sweep_photo_tmps(dir: &std::path::Path, age: std::time::Duration) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|a| a > age);
        if (name.ends_with(".tmp") || name.ends_with(".tmp.png")) && old {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// A picture's temporary file while it's written, unique to this write
/// (Codex on #703: two stores of one key shared `<key>.tmp`, and the second
/// rename failed with the first's file gone).
fn photo_tmp(dir: &std::path::Path, key: &str) -> std::path::PathBuf {
    unique_tmp(&dir.join(key), "tmp")
}

/// `path` with `.<pid>-<n>.<ext>` added, `n` counting every such file this
/// process makes: a temporary file no other write shares (a picture's, a
/// round picture's PNG; Codex on #703).
fn unique_tmp(path: &std::path::Path, ext: &str) -> std::path::PathBuf {
    static WRITES: AtomicU64 = AtomicU64::new(0);
    let n = WRITES.fetch_add(1, Ordering::Relaxed);
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}-{n}.{ext}", std::process::id()));
    path.with_file_name(name)
}

/// A 304 for a picture whose file is gone (removed while the conditional
/// request was on the way): [`fetch_photo`] asks again without the ETag.
#[derive(Debug)]
struct PictureNotKept;
impl std::fmt::Display for PictureNotKept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Picture unchanged but not kept")
    }
}
impl std::error::Error for PictureNotKept {}

/// [`fetch_photo`]'s cache side, for a picture as the service answered.
fn store_photo(
    dir: &std::path::Path,
    key: &str,
    picture: api::directory::Picture,
) -> anyhow::Result<PhotoFetched> {
    use api::directory::Picture;
    // (One store of a picture at a time: its JPEG and its ETag sidecar
    // always describe the same answer.)
    let _one_at_a_time = photo_store_lock(key);
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Some(ost) = dir.parent() {
            std::fs::set_permissions(ost, std::fs::Permissions::from_mode(0o700))?;
        }
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    let jpg = dir.join(format!("{key}.jpg"));
    let none = dir.join(format!("{key}.none"));
    let etag_file = dir.join(format!("{key}.etag"));
    let checked = dir.join(format!("{key}.checked"));
    match picture {
        Picture::NotModified if jpg.exists() => {
            write_private(&checked, b"")?;
            Ok(PhotoFetched {
                url: Some(photo_url(&jpg)),
                changed: false,
            })
        }
        // (304 with nothing kept: the ETag went with its file)
        Picture::NotModified => Err(PictureNotKept.into()),
        Picture::Bytes { bytes, etag } => {
            let same = std::fs::read(&jpg).is_ok_and(|old| old == bytes);
            match &etag {
                Some(e) => write_private(&etag_file, e.as_bytes())?,
                None => {
                    let _ = std::fs::remove_file(&etag_file);
                }
            }
            let _ = std::fs::remove_file(&none);
            if same {
                write_private(&checked, b"")?;
                return Ok(PhotoFetched {
                    url: Some(photo_url(&jpg)),
                    changed: false,
                });
            }
            // (A file of its own: an avatar's fetch and a prefetch of the
            // same picture may store it at once; each renames its own, and
            // the last one in place is the same picture.)
            let tmp = photo_tmp(dir, key);
            write_private(&tmp, &bytes)?;
            if let Err(e) = std::fs::rename(&tmp, &jpg) {
                let _ = std::fs::remove_file(&tmp);
                return Err(e.into());
            }
            let _ = std::fs::remove_file(&checked);
            Ok(PhotoFetched {
                url: Some(photo_url(&jpg)),
                changed: true,
            })
        }
        Picture::Absent => {
            let had = jpg.exists() || !none.exists();
            write_private(&none, b"")?;
            let _ = std::fs::remove_file(&jpg);
            let _ = std::fs::remove_file(&etag_file);
            let _ = std::fs::remove_file(&checked);
            Ok(PhotoFetched {
                url: None,
                changed: had,
            })
        }
    }
}

/// Write a file readable only by its owner (atomically; one written with
/// the umask's mode before becomes owner-only).
fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    teams_cli::private_fs::write_private(path, bytes)
}

/// A reply to a post's thread as it was sent: where it goes, the compose
/// box's HTML and quote, and its link preview and app card (kept while its
/// pictures upload).
#[derive(Clone)]
struct ThreadReply {
    channel: String,
    root: String,
    html: String,
    quote: String,
    also_channel: bool,
    url_preview: Option<teams_cli::api::url_preview::UrlPreview>,
    url_preview_on_send: bool,
    app_card: Option<teams_cli::api::link_unfurl::AppCard>,
    /// The reply box's delivery option ("" or "high"), Loop component,
    /// scheduled time (epoch ms) and recorded clip (its HTML and media
    /// store id), as Teams' reply compose sends them (TASK-0420).
    importance: String,
    loop_component: Option<teams_cli::api::outbox::LoopEmbed>,
    schedule_ms: Option<i64>,
    clip: Option<(String, String)>,
    /// The clip's files on this device, deleted once the reply has gone.
    clip_files: Vec<String>,
    /// The clip as the box had it (`{id, url, duration, width, height,
    /// path, thumb}`; null for none), for the reply to go back with it.
    clip_json: serde_json::Value,
    /// The sign-in session at Send: nothing of it goes out, or back into a
    /// box, under another account.
    session: u64,
}

/// A stored clip's card for a message (its HTML and media store id), from
/// the recorder's `{id, url, duration, width, height}`.
fn clip_message_html(clip: &serde_json::Value) -> Option<(String, String)> {
    let id = clip["id"].as_str().unwrap_or_default().to_string();
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    // The media store's address, from the uploaded clip's own.
    let url = clip["url"].as_str().unwrap_or_default();
    let base = url
        .split_once("/v1/objects/")
        .map(|(b, _)| b.to_string())
        .filter(|_| api::messages::is_ams_url(url))?;
    let card = api::video_clips::new_card_id();
    let html = api::video_clips::clip_html(
        &base,
        &id,
        &card,
        clip["duration"].as_f64().unwrap_or(0.0).max(0.0) as u64,
        clip["width"].as_u64().unwrap_or(1280) as u32,
        clip["height"].as_u64().unwrap_or(720) as u32,
    );
    Some((html, id))
}

/// A files message's formatted text: the compose box's HTML, its pictures
/// and emoticons, and a quoted message.
#[derive(Clone)]
struct FilesText {
    html: String,
    media: Vec<api::messages::ComposeMedia>,
    quote: Option<api::messages::Quote>,
}

#[path = "backend_qobject.rs"]
mod backend_qobject;

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod draft_tests {
    use super::*;

    #[test]
    fn each_account_keeps_its_own_outbox_and_drafts() {
        let base = std::path::Path::new("/s/ost");
        assert_eq!(
            profile_state_path(base, "outbox", None),
            std::path::Path::new("/s/ost/outbox.json")
        );
        assert_eq!(
            profile_state_path(base, "outbox", Some("test2")),
            std::path::Path::new("/s/ost/outbox-test2.json")
        );
        assert_eq!(
            profile_state_path(base, "drafts", Some("test3")),
            std::path::Path::new("/s/ost/drafts-test3.json")
        );
    }

    #[test]
    fn plain_drafts_from_older_versions_still_load() {
        let d = parse_drafts(r#"{"19:a@thread.v2":["hello",1700000000000]}"#);
        assert_eq!(
            d["19:a@thread.v2"],
            Draft {
                text: "hello".into(),
                time: 1_700_000_000_000,
                ..Default::default()
            }
        );
    }

    #[test]
    fn formatted_drafts_round_trip() {
        let mut all = HashMap::new();
        all.insert(
            "19:b@thread.v2".to_string(),
            Draft {
                text: "bold\na\tb".into(),
                html: "<p><b>bold</b></p><table><tbody><tr><td><p>a</p></td><td><p>b</p></td></tr></tbody></table>".into(),
                media: vec![json!({"src": "https://e/20_f.png", "kind": "emoji", "id": "smile"})],
                time: 5,
                ..Default::default()
            },
        );
        all.insert(
            "19:c@thread.v2".to_string(),
            Draft {
                text: "plain".into(),
                time: 6,
                ..Default::default()
            },
        );
        let saved = serde_json::to_string(&all).unwrap();
        assert!(
            !saved.contains("\"html\":\"\""),
            "plain drafts leave html out: {saved}"
        );
        assert_eq!(parse_drafts(&saved), all);
        // Old and new entries side by side.
        let mixed = parse_drafts(
            r#"{"x":["old",1],"y":{"text":"new","html":"<p><i>new</i></p>","time":2}}"#,
        );
        assert_eq!(mixed["x"].text, "old");
        assert_eq!(mixed["y"].html, "<p><i>new</i></p>");
        assert!(mixed["y"].media.is_empty());
    }

    /// TASK-1034 (0.6.5): another device's draft taken as this chat's
    /// (changed there, or "Use this version") keeps this device's quote,
    /// schedule, delivery option and post's fields: a roamed draft is its
    /// HTML alone, and
    /// 0.6.4 dropped them (a dropped schedule sent the message at once). A
    /// schedule whose time has passed stays as it was, and Send refuses it
    /// as for any draft: never sent by itself, never "send now".
    #[test]
    fn a_draft_taken_from_another_device_keeps_this_devices_options() {
        let quote = api::messages::Quote {
            message_id: "1797953783192".into(),
            sender_mri: "8:orgid:aaaa".into(),
            sender_name: "Bee".into(),
            preview: "the question".into(),
        };
        let ours = Draft {
            text: "mine".into(),
            html: "<p>mine</p>".into(),
            time: 50,
            roam: Some(RoamState {
                id: "7".into(),
                client_message_id: "348".into(),
                synced: 45,
            }),
            quote: Some(quote.clone()),
            schedule_ms: 1_797_990_000_000,
            importance: "urgent".into(),
            post: Some(json!({ "subject": "Plans", "headline": "Q1" })),
            ..Default::default()
        };
        let theirs = RemoteDraft {
            id: "7".into(),
            client_message_id: "348".into(),
            text: "theirs".into(),
            edit_html: "<p>theirs</p>".into(),
            time: 60,
            ..Default::default()
        };
        let taken = taken_draft(&theirs, Some(&ours), 60, 61);
        // Theirs: the text and its edit form, in sync now.
        assert_eq!(
            (taken.text.as_str(), taken.edit_html.as_str(), taken.time),
            ("theirs", "<p>theirs</p>", 60)
        );
        assert_eq!(
            taken.roam.as_ref().map(|r| (r.id.as_str(), r.synced)),
            Some(("7", 61))
        );
        assert!(taken.html.is_empty() && taken.media.is_empty() && !taken.qt_html);
        // This device's, each kept.
        assert_eq!(taken.quote.as_ref(), Some(&quote), "the quote");
        assert_eq!(taken.schedule_ms, 1_797_990_000_000, "the schedule");
        assert_eq!(taken.importance, "urgent", "the delivery option");
        assert_eq!(
            taken.post,
            Some(json!({ "subject": "Plans", "headline": "Q1" })),
            "the post's fields"
        );
        // None here: none.
        let fresh = taken_draft(&theirs, None, 60, 61);
        assert_eq!(
            (
                fresh.quote,
                fresh.schedule_ms,
                fresh.importance.as_str(),
                fresh.post
            ),
            (None, 0, "", None)
        );
        // A passed schedule stays, and Send refuses it.
        let now = 1_797_990_000_001;
        let late = taken_draft(&theirs, Some(&ours), 60, now as u64);
        assert_eq!(late.schedule_ms, 1_797_990_000_000);
        assert!(chat::refusal(10, Some(late.schedule_ms), now).is_some());
        // Its conflict stays unless it is the draft taken.
        let offered = Draft {
            conflict: Some(RemoteDraft {
                id: "9".into(),
                ..Default::default()
            }),
            ..ours.clone()
        };
        assert_eq!(
            taken_draft(&theirs, Some(&offered), 60, 61)
                .conflict
                .map(|c| c.id),
            Some("9".into())
        );
        let used = RemoteDraft {
            id: "9".into(),
            ..theirs.clone()
        };
        assert_eq!(taken_draft(&used, Some(&offered), 60, 61).conflict, None);
    }

    #[test]
    fn roamed_drafts_keep_their_place_and_conflict() {
        let mut all = HashMap::new();
        all.insert(
            "19:d@thread.v2".to_string(),
            Draft {
                text: "mine".into(),
                time: 7,
                roam: Some(RoamState {
                    id: "1794831861119".into(),
                    client_message_id: "348".into(),
                    synced: 8,
                }),
                conflict: Some(RemoteDraft {
                    id: "1794831900000".into(),
                    text: "theirs".into(),
                    edit_html: "<p>theirs</p>".into(),
                    time: 9,
                    ..Default::default()
                }),
                ..Default::default()
            },
        );
        let saved = serde_json::to_string(&all).unwrap();
        assert!(
            !saved.contains("edit_html\":\"\""),
            "empty edit forms are left out: {saved}"
        );
        assert_eq!(parse_drafts(&saved), all);
    }

    #[test]
    fn a_draft_roams_in_teams_sent_form() {
        let plain = Draft {
            text: "a < b".into(),
            ..Default::default()
        };
        assert_eq!(draft_teams_form(&plain).0, api::outbox::plain_html("a < b"));
        let taken = Draft {
            text: "hi".into(),
            edit_html: "<p>hi <b>there</b></p>".into(),
            ..Default::default()
        };
        assert!(
            draft_teams_form(&taken).0.contains("<b>there</b>"),
            "{}",
            draft_teams_form(&taken).0
        );
        assert!(same_draft_html(
            "<p>OST&nbsp;draft  probe</p>",
            "<p>OST draft probe</p>"
        ));
        assert!(!same_draft_html("<p>a</p>", "<p>b</p>"));
    }

    #[test]
    fn unreadable_drafts_are_none() {
        assert!(parse_drafts("not json").is_empty());
    }

    #[test]
    fn preview_leaves_pictures_out() {
        assert_eq!(draft_preview("hi \u{fffc} there"), "hi  there");
        assert_eq!(
            draft_preview("A table:\u{fdd0}A1\u{fdd0}B1\u{fdd1}"),
            "A table: A1 B1 "
        );
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod window_scheduled_tests {
    use super::*;

    /// A scheduled message belongs to a channel when it goes to the
    /// channel or to a post's thread in it (TASK-0424).
    #[test]
    fn a_channels_scheduled_messages_include_its_threads() {
        let c = "19:abc@thread.tacv2";
        assert!(in_conversation(c, c));
        assert!(in_conversation("19:abc@thread.tacv2;messageid=17961", c));
        assert!(!in_conversation("19:abcd@thread.tacv2", c));
        assert!(!in_conversation("19:abc@thread.tacv2x", c));
        assert!(!in_conversation("19:other@thread.tacv2;messageid=17961", c));
        assert!(!in_conversation("", c));
    }

    /// A deleted scheduled reply leaves Teams' tombstone in its thread,
    /// where the draft was made (Teams 26304 on winpc 2026-12-02: draft
    /// 1796163819669, originalArrivalTime 2026-12-01T22:23:39.669Z); a
    /// scheduled post or chat message leaves none (TASK-0442).
    #[test]
    fn a_deleted_scheduled_reply_leaves_its_tombstone_in_its_thread() {
        let channel = "19:t442@thread.tacv2";
        let thread = format!("{channel};messageid=1796141107275");
        let s = json!({ "id": "1796163819669", "conversation": thread, "send_at_ms": 1796227200000_i64,
                        "message": { "sender": "OST Test 1", "sender_mri": "8:orgid:4287e791", "text": "OST TEST 448" } });
        let (conv, tomb) = draft_tombstone(&s).expect("a reply's tombstone");
        assert_eq!(conv, thread);
        assert_eq!(tomb.id, "1796163819669");
        assert_eq!(tomb.time, "2026-12-01T22:23:39.669Z");
        assert_eq!(tomb.root_id, "1796141107275");
        assert_eq!(tomb.sender, "OST Test 1");
        assert!(tomb.deleted && tomb.mine && tomb.text.is_empty() && !tomb.undoable);
        assert!(
            draft_tombstone(
                &json!({ "id": "1796163819670", "conversation": channel, "message": {} })
            )
            .is_none()
        );
        assert!(
            draft_tombstone(
                &json!({ "id": "1796163819671", "conversation": "19:x@thread.v2", "message": {} })
            )
            .is_none()
        );

        deleted_drafts().lock().unwrap().push((conv, tomb));
        let m = |id: &str| api::messages::MessageView {
            id: id.into(),
            root_id: "1796141107275".into(),
            ..Default::default()
        };
        let ids =
            |t: Vec<api::messages::MessageView>| t.into_iter().map(|m| m.id).collect::<Vec<_>>();
        let timeline = vec![m("1796141107275"), m("1796163629534"), m("1796170000000")];
        // In its thread, its channel's list and its channel's window, in
        // its place; nowhere else, and not twice.
        assert_eq!(
            ids(with_deleted_drafts(&thread, timeline.clone())),
            [
                "1796141107275",
                "1796163629534",
                "1796163819669",
                "1796170000000"
            ]
        );
        assert_eq!(
            ids(with_deleted_drafts(channel, timeline[..2].to_vec())),
            ["1796141107275", "1796163629534", "1796163819669"]
        );
        assert_eq!(
            ids(with_deleted_drafts(
                "19:t442@thread.tacv2;messageid=1",
                timeline.clone()
            ))
            .len(),
            3
        );
        assert_eq!(
            ids(with_deleted_drafts(
                "19:other@thread.tacv2",
                timeline.clone()
            ))
            .len(),
            3
        );
        let again = with_deleted_drafts(&thread, timeline);
        assert_eq!(ids(with_deleted_drafts(&thread, again)).len(), 4);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod settings_cache_tests {
    use super::*;

    /// Sign-in under the organization's policy: personal accounts and
    /// other tenants are refused with the sign-in screen's reason.
    #[test]
    fn policy_refuses_personal_accounts_and_other_tenants() {
        let ours = "8c2f1a7e-0000-4000-8000-000000000001";
        let (policy, _, _) = teams_cli::policy::parse(&format!(
            r#"{{"schemaVersion":1,"personalAccounts":false,"allowedTenants":["{ours}"]}}"#
        ))
        .unwrap();
        assert!(
            policy_refusal(&policy, true, None)
                .unwrap()
                .contains("personal accounts")
        );
        assert!(
            policy_refusal(&policy, false, Some("11111111-0000-4000-8000-000000000000"))
                .unwrap()
                .contains("account from your organization")
        );
        assert_eq!(policy_refusal(&policy, false, Some(ours)), None);
        // No policy: anyone signs in.
        let none = teams_cli::policy::Policy::default();
        assert_eq!(policy_refusal(&none, true, None), None);
        assert_eq!(policy_refusal(&none, false, Some("x")), None);
    }

    #[test]
    fn policy_locked_account_settings_show_locked_and_refuse_changes() {
        let (policy, _, _) =
            teams_cli::policy::parse(r#"{"connectedExperiences":false,"copilot":false}"#).unwrap();
        let locked = policy.locked_account_settings();
        let mut props = json!({"controllerConnectedServicesEnabled": "true",
            "userPersonalSettings": {"messagingSettings": {"shouldShowMetaOSCopilotApp": true, "other": 1}}});
        with_policy_account_settings(&mut props, &locked);
        assert_eq!(props["controllerConnectedServicesEnabled"], "false");
        assert_eq!(
            props["userPersonalSettings"]["messagingSettings"]["shouldShowMetaOSCopilotApp"],
            false
        );
        assert_eq!(
            props["userPersonalSettings"]["messagingSettings"]["other"],
            1
        );
        assert!(account_setting_locked(
            &locked,
            "controllerConnectedServicesEnabled",
            &json!("true")
        ));
        assert!(account_setting_locked(
            &locked,
            "userPersonalSettings",
            &json!({"messagingSettings": {"shouldShowMetaOSCopilotApp": true}})
        ));
        // Another part of the same account setting still changes.
        assert!(!account_setting_locked(
            &locked,
            "userPersonalSettings",
            &json!({"filesSettings": {"enableThumbnailPreview": false}})
        ));
        assert!(!account_setting_locked(
            &[],
            "controllerConnectedServicesEnabled",
            &json!("true")
        ));
    }

    /// The organization's policy (TASK-0501): its locked settings read as
    /// it sets them over the user's, and a change to one is refused.
    #[test]
    fn policy_locked_settings_win_and_cant_be_written() {
        let dir = std::env::temp_dir().join(format!(
            "ost-settings-policy-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4().simple()
        ));
        let path = dir.join("ost").join("desktop.json");
        let (policy, _, _) = teams_cli::policy::parse(
            r#"{"schemaVersion":1,"autoStart":false,"downloadFolder":"/srv/dl","updateCheck":false}"#,
        )
        .unwrap();
        let locked = policy.locked_settings();
        // The user's own choices, from before the policy.
        update_settings_with(path.clone(), &Default::default(), |m| {
            m.insert("autoStart".into(), json!("true"));
            m.insert("theme".into(), json!("dark"));
        })
        .unwrap();
        let read = settings_at(path.clone(), |m| with_policy(m, &locked));
        assert_eq!(read.get("autoStart"), Some(&json!("false")));
        assert_eq!(read.get("downloadDir"), Some(&json!("/srv/dl")));
        assert_eq!(read.get("publicPreview"), Some(&json!("false")));
        assert_eq!(read.get("theme"), Some(&json!("dark")));
        // Changing a locked setting is refused, and nothing is written.
        let err = update_settings_with(path.clone(), &locked, |m| {
            m.insert("theme".into(), json!("light"));
            m.insert("autoStart".into(), json!("false"));
        })
        .unwrap_err();
        assert!(err.to_string().contains("managed by your organization"));
        let err = update_settings_with(path.clone(), &locked, |m| {
            m.insert("downloadDir".into(), json!("/tmp/elsewhere"));
        })
        .unwrap_err();
        assert!(err.to_string().contains("managed by your organization"));
        assert_eq!(
            settings_at(path.clone(), |m| m.get("theme").cloned()),
            Some(json!("dark"))
        );
        // Other settings still change.
        update_settings_with(path.clone(), &locked, |m| {
            m.insert("theme".into(), json!("light"));
        })
        .unwrap();
        assert_eq!(
            settings_at(path.clone(), |m| m.get("theme").cloned()),
            Some(json!("light"))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_are_read_once_written_through_and_read_again_when_changed_elsewhere() {
        let dir = std::env::temp_dir().join(format!("ost-settings-test-{}", std::process::id()));
        let path = dir.join("ost").join("desktop.json");
        let get = |k: &str| settings_at(path.clone(), |m| m.get(k).cloned());
        // No file yet: nothing.
        assert_eq!(get("theme"), None);
        update_settings_at(path.clone(), |m| {
            m.insert("theme".into(), json!("dark"));
        })
        .unwrap();
        // Written through: the cache holds it as written.
        assert_eq!(get("theme"), Some(json!("dark")));
        {
            let cache = SETTINGS.lock().unwrap();
            let (at, m) = cache.get(&path).unwrap();
            assert_eq!(*at, settings_stamp(&path));
            assert_eq!(m.get("theme"), Some(&json!("dark")));
        }
        // Not read again while the file is unchanged: the same size and
        // time with other text still reads as cached.
        let when = std::fs::metadata(&path).unwrap().modified().unwrap();
        let text = std::fs::read_to_string(&path)
            .unwrap()
            .replace("dark", "DARK");
        std::fs::write(&path, &text).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(when)
            .unwrap();
        assert_eq!(get("theme"), Some(json!("dark")));
        // Another profile's OST rewrites the file: read again.
        std::fs::write(&path, r#"{"theme":"light","zoom":"110"}"#).unwrap();
        assert_eq!(get("theme"), Some(json!("light")));
        assert_eq!(get("zoom"), Some(json!("110")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The GUI thread and Tokio tasks (the update check, Better Together)
    /// change settings at once: every change is kept, the file is whole
    /// and owner-only in an owner-only folder.
    #[test]
    fn settings_changed_from_two_threads_keep_both_changes() {
        let dir = std::env::temp_dir().join(format!(
            "ost-settings-race-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4().simple()
        ));
        let path = dir.join("ost").join("desktop.json");
        let threads: Vec<_> = ["gui", "tokio"]
            .into_iter()
            .map(|who| {
                let path = path.clone();
                std::thread::spawn(move || {
                    for i in 0..50 {
                        update_settings_at(path.clone(), |m| {
                            m.insert(format!("{who}{i}"), json!(i.to_string()));
                        })
                        .unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let on_disk: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(on_disk.len(), 100);
        assert_eq!(settings_at(path.clone(), |m| m.len()), 100);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode =
                |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&path), 0o600);
            assert_eq!(mode(path.parent().unwrap()), 0o700);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod presence_watch_tests {
    use super::*;

    #[test]
    fn the_minute_poll_keeps_asked_for_people_current() {
        let people = r#"{"8:orgid:aa":"Away","8:orgid:BB":"Available","28:bot":"Available"}"#;
        // Only the people it already holds change; MRIs match in any case.
        let found = [("8:orgid:bb", "Busy"), ("8:orgid:cc", "Away")];
        let text = refreshed_presences(people, found.iter().map(|(m, a)| (*m, *a))).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["8:orgid:BB"], "Busy");
        assert_eq!(v["8:orgid:aa"], "Away");
        assert!(v.get("8:orgid:cc").is_none());
        // Nothing new: no update.
        let same = [("8:orgid:aa", "Away")];
        assert_eq!(
            refreshed_presences(people, same.iter().map(|(m, a)| (*m, *a))),
            None
        );
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod notify_body_tests {
    use super::*;

    #[test]
    fn a_typed_tag_stays_text_where_the_server_reads_markup() {
        let typed = r#"<img src="https://example.invalid/x"> & <b>hi</b> it's"#;
        assert_eq!(
            notify_body_for(typed, true),
            "&lt;img src=&quot;https://example.invalid/x&quot;&gt; &amp; &lt;b&gt;hi&lt;/b&gt; it&#39;s"
        );
        // A server without body-markup shows the body as is.
        assert_eq!(notify_body_for(typed, false), typed);
        assert_eq!(notify_body_for("Ana\nHello", true), "Ana\nHello");
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod toast_tests {
    use super::*;

    #[test]
    fn typing_reads_as_teams_says_it() {
        let n = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(typing_text(&n(&["Ann"])), "Ann is typing");
        assert_eq!(typing_text(&n(&["Ann", "Bo"])), "Ann and Bo are typing");
        assert_eq!(
            typing_text(&n(&["Ann", "Bo", "Cy"])),
            "Ann, Bo, and Cy are typing"
        );
        assert_eq!(
            typing_text(&n(&["Ann", "Bo", "Cy", "Di", "Ed"])),
            "Ann, Bo, and 3 others are typing"
        );
    }

    #[test]
    fn toasts_follow_teams_presence_rule() {
        let none = serde_json::Map::new();
        let d = notify_prefs("{}", &none);
        assert!(
            !d.mute_all
                && d.chat_banners
                && d.previews
                && d.during_calls
                && d.sound
                && !d.meet_now
                && d.flash
        );
        assert_eq!(d.seconds, 5);
        let saved = r#"{"props":{"userPersonalSettings":{"toastSettings":{"muteGenericNotifications":"On","Chat":false,"ShowPreviewInToasts":"Off","MuteNotificationsDuringMeetings":"On","HuddleStartedNotification":true},"soundsSettings":{"alertSound":"Off"}}}}"#;
        let p = notify_prefs(saved, &none);
        assert!(
            p.mute_all
                && !p.chat_banners
                && !p.previews
                && !p.during_calls
                && !p.sound
                && p.meet_now
        );
        assert_eq!(toast_decision("Available", false, false), Toast::Show);
        assert_eq!(toast_decision("Busy", false, false), Toast::Show);
        assert_eq!(toast_decision("DoNotDisturb", false, false), Toast::Drop);
        assert_eq!(toast_decision("DoNotDisturb", false, true), Toast::Show);
        assert_eq!(toast_decision("DoNotDisturb", true, false), Toast::Drop);
        assert_eq!(toast_decision("Available", true, true), Toast::Redacted);
    }

    #[test]
    fn priority_contacts_break_through_do_not_disturb_as_teams_does() {
        let priority: HashSet<String> = ["8:orgid:boss".to_string()].into_iter().collect();
        // A 1:1 message or an @mention from them is urgent to the rule.
        assert!(from_priority_contact(
            true,
            false,
            "8:orgid:BOSS",
            &priority
        ));
        assert!(from_priority_contact(
            false,
            true,
            "8:orgid:boss",
            &priority
        ));
        // A group chat message without a mention isn't, nor is anyone else.
        assert!(!from_priority_contact(
            false,
            false,
            "8:orgid:boss",
            &priority
        ));
        assert!(!from_priority_contact(
            true,
            true,
            "8:orgid:other",
            &priority
        ));
        assert!(!from_priority_contact(true, true, "", &priority));
        let urgent = from_priority_contact(true, false, "8:orgid:boss", &priority);
        assert_eq!(toast_decision("DoNotDisturb", false, urgent), Toast::Show);
        assert_eq!(
            toast_decision("DoNotDisturb", true, urgent),
            Toast::Redacted
        );
        let other = from_priority_contact(true, false, "8:orgid:other", &priority);
        assert_eq!(toast_decision("DoNotDisturb", false, other), Toast::Drop);
    }

    #[test]
    fn followed_people_alert_on_available_or_offline_only() {
        assert!(follow_presence_alert(Some("Away"), "Available", false));
        assert!(follow_presence_alert(Some("Busy"), "Offline", false));
        // Unchanged, first seen, out of office, or another state: no banner.
        assert!(!follow_presence_alert(
            Some("Available"),
            "available",
            false
        ));
        assert!(!follow_presence_alert(None, "Available", false));
        assert!(!follow_presence_alert(Some(""), "Available", false));
        assert!(!follow_presence_alert(Some("Away"), "Available", true));
        assert!(!follow_presence_alert(Some("Available"), "Busy", false));
        assert!(!follow_presence_alert(
            Some("Available"),
            "BeRightBack",
            false
        ));
    }

    #[test]
    fn a_running_binary_left_in_place_is_no_staged_update() {
        // (The test binary hasn't been replaced while it runs.)
        assert!(!binary_replaced());
        // A replaced binary restarts from where it was installed.
        assert_eq!(
            installed_path(std::path::Path::new("/opt/ost/ost-desktop (deleted)")),
            std::path::PathBuf::from("/opt/ost/ost-desktop")
        );
        assert_eq!(
            installed_path(std::path::Path::new("/opt/ost/ost-desktop")),
            std::path::PathBuf::from("/opt/ost/ost-desktop")
        );
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::{
        PhotoFetched, PictureNotKept, camera_blocked_text_for, camera_privacy_place,
        channel_keeps_tombstones, chat_muted, is_post_thread, listed_chat_name, name_lookup_asked,
        os_settings_command_in, person_mri, photo_by_id_in, photo_checked_age, photo_store_lock,
        photo_target, photo_tmp, photo_url, picture_file_key, round_picture, should_notify,
        store_photo, sweep_photo_cache, sweep_photo_tmps, swept_entries, unique_tmp,
    };
    use serde_json::json;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use teams_cli::api::directory::PhotoOwner;

    /// A camera the desktop's privacy settings block: Teams' wording, with
    /// where to allow it on KDE Plasma and GNOME, and Teams' "Open privacy
    /// settings" opening that page where the desktop has it.
    #[test]
    fn a_blocked_camera_says_where_to_allow_it() {
        assert_eq!(
            camera_blocked_text_for("KDE", true, false),
            "Allow OST to access your camera. Go to System Settings ▸ Application Permissions to allow it."
        );
        // Plasma without Application Permissions: no page to name.
        assert_eq!(
            camera_blocked_text_for("KDE", false, false),
            "Allow OST to access your camera. Go to your privacy settings to allow it."
        );
        assert_eq!(
            camera_blocked_text_for("ubuntu:GNOME", false, false),
            "Allow OST to access your camera. Go to Settings ▸ Privacy & Security ▸ Cameras to allow it."
        );
        assert_eq!(
            camera_blocked_text_for("Hyprland", true, false),
            "Allow OST to access your camera. Go to your privacy settings to allow it."
        );
        assert_eq!(camera_privacy_place("", true), None);
        // The coachmark's text under its title doesn't say the title again.
        assert_eq!(
            camera_blocked_text_for("KDE", true, true),
            "OST needs permission to access your device. Go to System Settings ▸ Application Permissions to allow it."
        );
        assert_eq!(
            camera_blocked_text_for("Hyprland", false, true),
            "OST needs permission to access your device. Go to your privacy settings to allow it."
        );

        let all = |_: &str| true;
        let none = |_: &str| false;
        assert_eq!(
            os_settings_command_in("camera", "KDE", all, all),
            Some(("systemsettings", vec!["kcm_app-permissions"]))
        );
        // Plasma without Application Permissions (flatpak-kcm): no link.
        assert_eq!(os_settings_command_in("camera", "KDE", all, none), None);
        assert_eq!(
            os_settings_command_in("camera", "ubuntu:GNOME", all, none),
            Some(("gnome-control-center", vec!["privacy", "camera"]))
        );
        // (Not installed, or in the Flatpak, where neither is on PATH.)
        assert_eq!(os_settings_command_in("camera", "GNOME", none, all), None);
        assert_eq!(os_settings_command_in("camera", "Hyprland", all, all), None);
        // The other pages as before.
        assert_eq!(
            os_settings_command_in("timezone", "KDE", all, none),
            Some(("systemsettings", vec!["kcm_clock"]))
        );
        assert_eq!(
            os_settings_command_in("region", "GNOME", all, none),
            Some(("gnome-control-center", vec!["region"]))
        );
    }

    /// Only a channel post's thread keeps its deleted messages (Teams'
    /// post view shows their tombstones); a chat or channel window doesn't.
    #[test]
    fn post_threads_are_told_from_windows() {
        assert!(is_post_thread("19:G@thread.tacv2;messageid=1795643454739"));
        assert!(!is_post_thread("win:19:G@thread.tacv2"));
        assert!(!is_post_thread("win:19:c@unq.gbl.spaces"));
        assert!(!is_post_thread("19:c@unq.gbl.spaces"));
    }

    /// A posts channel's list keeps its tombstones (TASK-0410); a threads
    /// channel and chats don't.
    #[test]
    fn posts_channels_keep_tombstones() {
        assert!(channel_keeps_tombstones("19:G@thread.tacv2", false));
        assert!(channel_keeps_tombstones("19:old@thread.skype", false));
        assert!(!channel_keeps_tombstones("19:T@thread.tacv2", true));
        assert!(!channel_keeps_tombstones("19:group@thread.v2", false));
        assert!(!channel_keeps_tombstones("19:a_b@unq.gbl.spaces", false));
    }

    const OID: &str = "4287e791-1b98-4963-8b94-281c50472683";

    #[test]
    fn notifications_follow_teams_defaults() {
        // (mine, open, empty, banners, mentions_only, mentions_needed, mentioned)
        assert!(should_notify(
            false, false, false, true, false, false, false
        ));
        assert!(!should_notify(true, false, false, true, false, false, true));
        assert!(!should_notify(false, true, false, true, false, false, true));
        assert!(!should_notify(
            false, false, false, false, false, false, true
        ));
        // Channel posts: mentions only.
        assert!(!should_notify(
            false, false, false, true, false, true, false
        ));
        assert!(should_notify(false, false, false, true, false, true, true));
        // "Only mentions" setting.
        assert!(!should_notify(
            false, false, false, true, true, false, false
        ));
        assert!(should_notify(false, false, false, true, true, false, true));
        // Muted chats need a mention, as channel posts do.
        let chats = vec![
            json!({"id": "19:a@thread.v2", "muted": true}),
            json!({"id": "19:b@thread.v2"}),
        ];
        assert!(chat_muted(&chats, "19:a@thread.v2"));
        assert!(!chat_muted(&chats, "19:b@thread.v2"));
    }

    #[test]
    fn a_chat_opened_without_its_name_takes_the_lists() {
        // (TASK-0785: a chat opened from a call or a notification with no
        // name showed its messages under "Select a chat to start messaging",
        // with no header or compose box.)
        let chats = vec![
            json!({"id": "19:a@thread.v2", "name": "OST Test 1"}),
            json!({"id": "19:b@thread.v2", "name": ""}),
        ];
        // (Channels aren't in the chat list: the teams list names them.)
        let teams = json!([{"name": "OST Test Team", "channels": [
            {"id": "19:general@thread.tacv2", "name": "General"}
        ]}]);
        assert_eq!(
            listed_chat_name(&chats, &teams, "19:a@thread.v2").as_deref(),
            Some("OST Test 1")
        );
        assert_eq!(
            listed_chat_name(&chats, &teams, "19:general@thread.tacv2").as_deref(),
            Some("General")
        );
        assert_eq!(listed_chat_name(&chats, &teams, "19:b@thread.v2"), None);
        assert_eq!(listed_chat_name(&chats, &teams, "19:c@thread.v2"), None);
        assert_eq!(
            listed_chat_name(&chats, &json!(null), "19:general@thread.tacv2"),
            None
        );
    }

    #[test]
    fn person_mris_are_work_users_only() {
        let want = Some(format!("8:orgid:{}", OID.to_ascii_lowercase()));
        assert_eq!(person_mri(&format!("8:orgid:{OID}")), want);
        assert_eq!(person_mri(&OID.to_uppercase()), want);
        for not in [
            "me",
            "",
            "team:x",
            "19:abc@thread.v2",
            "28:bot",
            "8:live:.cid.1",
        ] {
            assert_eq!(person_mri(not), None, "{not}");
        }
    }

    // An avatar's fetch and a prefetch storing one picture at once (Codex on
    // #703) write files of their own, and both stores land: no rename finds
    // the other's temporary file gone.
    #[test]
    fn two_stores_of_one_picture_both_land() {
        use teams_cli::api::directory::Picture;
        // (store_photo makes its folder's parent private: a folder of the
        // test's own, never the system's temp folder itself.)
        let root = std::env::temp_dir().join(format!("ost-photo-race-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("photos");
        std::fs::create_dir_all(&dir).unwrap();
        assert_ne!(photo_tmp(&dir, "k"), photo_tmp(&dir, "k"));
        // (a round picture's PNG too: its own file, still a .png for Qt)
        let round = dir.join("k.round.png");
        let (a, b) = (unique_tmp(&round, "tmp.png"), unique_tmp(&round, "tmp.png"));
        assert_ne!(a, b);
        assert!(a.to_string_lossy().ends_with(".tmp.png"), "{a:?}");
        assert!(
            a.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("k.round.png."),
            "{a:?}"
        );
        let stores: Vec<_> = (0..8)
            .map(|_| {
                let dir = dir.clone();
                std::thread::spawn(move || {
                    store_photo(
                        &dir,
                        "k",
                        Picture::Bytes {
                            bytes: vec![7; 4096],
                            etag: None,
                        },
                    )
                    .is_ok()
                })
            })
            .collect();
        for s in stores {
            assert!(s.join().unwrap(), "every store lands");
        }
        assert_eq!(std::fs::read(dir.join("k.jpg")).unwrap(), vec![7; 4096]);
        let left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(left.is_empty(), "no temporary file left: {left:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    // Two stores of different versions of one picture at once (Codex on
    // #703): the JPEG and its ETag sidecar always end up from the same one.
    #[test]
    fn a_pictures_etag_always_matches_it() {
        use teams_cli::api::directory::Picture;
        let root = std::env::temp_dir().join(format!("ost-photo-etag-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("photos");
        for round in 0..40 {
            let key = format!("k{round}");
            let stores: Vec<_> = [(b'A', "A"), (b'B', "B")]
                .into_iter()
                .map(|(byte, etag)| {
                    let (dir, key) = (dir.clone(), key.clone());
                    std::thread::spawn(move || {
                        store_photo(
                            &dir,
                            &key,
                            Picture::Bytes {
                                bytes: vec![byte; 64 * 1024],
                                etag: Some(etag.to_string()),
                            },
                        )
                        .is_ok()
                    })
                })
                .collect();
            for s in stores {
                assert!(s.join().unwrap());
            }
            let jpg = std::fs::read(dir.join(format!("{key}.jpg"))).unwrap();
            let etag = std::fs::read_to_string(dir.join(format!("{key}.etag"))).unwrap();
            assert_eq!(
                jpg[0] as char,
                etag.chars().next().unwrap(),
                "round {round}: picture and ETag from one answer"
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    // TASK-0887: the picture cache's sweep.
    const DAY: std::time::Duration = std::time::Duration::from_secs(24 * 3600);

    /// A sweep test's cache folder: its own, empty.
    fn sweep_dir(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("ost-sweep-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("photos");
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    /// A file of `len` bytes written `age` ago.
    fn put(dir: &std::path::Path, name: &str, len: usize, age: std::time::Duration) {
        let p = dir.join(name);
        std::fs::write(&p, vec![1u8; len]).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&p)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - age)
            .unwrap();
    }
    fn names(dir: &std::path::Path) -> Vec<String> {
        let mut v: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    // Which files are a picture's (a key of photo_key's) and which aren't.
    #[test]
    fn photo_cache_tells_a_pictures_files_from_the_rest() {
        let user = format!("user-{OID}-0a1b2c3d");
        for ext in ["jpg", "round.png", "etag", "none", "checked"] {
            assert_eq!(
                picture_file_key(&format!("{user}.{ext}")),
                Some(user.as_str())
            );
        }
        assert_eq!(
            picture_file_key("chat-1a2b3c4d-0a1b2c3d.jpg"),
            Some("chat-1a2b3c4d-0a1b2c3d")
        );
        assert_eq!(
            picture_file_key("named--0a1b2c3d.none"),
            Some("named--0a1b2c3d")
        );
        for not in [
            format!("team-{OID}.etag"),      // a team's ETag note
            "chat-1a2b3c4d.pic".to_string(), // a chat's note
            format!("{user}.123-4.tmp"),     // a temporary file
            format!("{user}.round.png.1-2.tmp.png"),
            ".swept".to_string(),  // the sweep's mark
            format!("{user}.txt"), // unknown
            "notes.jpg".to_string(),
            format!("other-{OID}-0a1b2c3d.jpg"),
            format!("user-{OID}-0a1b2c3.jpg"),
        ] {
            assert_eq!(picture_file_key(&not), None, "{not}");
        }
    }

    // Pictures not checked for 30 days go whole; newer ones, and files that
    // aren't a picture's (however old), stay.
    #[test]
    fn photo_cache_drops_pictures_unchecked_for_30_days_whole() {
        let dir = sweep_dir("age");
        let old = format!("user-{OID}-00000001");
        let fresh = format!("user-{OID}-00000002");
        // (an old picture whose check is recent stays: it was shown)
        let checked = format!("user-{OID}-00000003");
        for ext in ["jpg", "round.png", "etag", "checked"] {
            put(&dir, &format!("{old}.{ext}"), 10, 40 * DAY);
        }
        put(&dir, &format!("{fresh}.jpg"), 10, DAY);
        put(&dir, &format!("{checked}.jpg"), 10, 90 * DAY);
        put(&dir, &format!("{checked}.checked"), 0, DAY);
        for n in [
            format!("team-{OID}.etag"),
            "chat-1a2b3c4d.pic".into(),
            "x.txt".into(),
        ] {
            put(&dir, &n, 10, 90 * DAY);
        }
        let removed = sweep_photo_cache(&dir, 30 * DAY, u64::MAX);
        assert_eq!(removed, vec![old.clone()]);
        let left = names(&dir);
        assert!(left.iter().all(|n| !n.starts_with(&old)), "{left:?}");
        assert!(left.contains(&format!("{fresh}.jpg")));
        assert!(left.contains(&format!("{checked}.jpg")));
        assert!(left.contains(&format!("team-{OID}.etag")));
        assert!(left.contains(&"chat-1a2b3c4d.pic".to_string()));
        assert!(left.contains(&"x.txt".to_string()));
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    // Above the cap, the least recently checked pictures go first, until
    // the cache is under it; other files count but stay.
    #[test]
    fn photo_cache_above_its_cap_drops_the_least_recently_checked_first() {
        let dir = sweep_dir("cap");
        let key = |n: u32| format!("user-{OID}-{n:08x}");
        // five pictures of 1000 bytes, checked 5, 4, 3, 2 and 1 days ago
        for n in 1..=5u32 {
            put(
                &dir,
                &format!("{}.jpg", key(n)),
                1000,
                (6 - n as u64) as u32 * DAY,
            );
        }
        put(&dir, "x.txt", 500, 90 * DAY);
        // 5500 bytes, a cap of 3000: the two least recent and a third go
        let removed = sweep_photo_cache(&dir, 30 * DAY, 3000);
        assert_eq!(removed, vec![key(1), key(2), key(3)]);
        assert_eq!(
            names(&dir),
            vec![
                format!("{}.jpg", key(4)),
                format!("{}.jpg", key(5)),
                "x.txt".into()
            ]
        );
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    // The sweep takes each picture's store lock: a store under way finishes
    // first, and a picture it refreshed meanwhile stays.
    #[test]
    fn photo_cache_sweep_waits_for_a_store_under_way() {
        let dir = sweep_dir("lock");
        let old = format!("user-{OID}-0000000a");
        put(&dir, &format!("{old}.jpg"), 10, 40 * DAY);
        let held = photo_store_lock(&old);
        let done = std::sync::Arc::new(AtomicBool::new(false));
        let worker = {
            let (dir, done) = (dir.clone(), done.clone());
            std::thread::spawn(move || {
                let r = sweep_photo_cache(&dir, 30 * DAY, u64::MAX);
                done.store(true, Ordering::SeqCst);
                r
            })
        };
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(
            !done.load(Ordering::SeqCst),
            "the sweep waits for the store"
        );
        // (the store refreshes it before letting go)
        std::fs::write(dir.join(format!("{old}.checked")), b"").unwrap();
        drop(held);
        assert!(
            worker.join().unwrap().is_empty(),
            "a picture refreshed meanwhile stays"
        );
        assert!(dir.join(format!("{old}.jpg")).exists());
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    /// The best of `runs` timings of `f` (the least disturbed by a busy
    /// machine).
    fn best_of(runs: usize, mut f: impl FnMut() -> std::time::Duration) -> std::time::Duration {
        (0..runs).map(|_| f()).min().unwrap()
    }

    /// The sweep's time on a cache of `n` pictures (each a JPEG, its round
    /// PNG and its check): half old, then the rest over a cap that keeps 30%.
    fn sweep_time(n: u32) -> std::time::Duration {
        let dir = sweep_dir(&format!("timing-{n}"));
        for i in 0..n {
            let k = format!("user-{OID}-{i:08x}");
            let age = if i % 2 == 0 { 40 * DAY } else { DAY };
            put(&dir, &format!("{k}.jpg"), 200, age);
            put(&dir, &format!("{k}.round.png"), 400, age);
            put(&dir, &format!("{k}.checked"), 0, age);
        }
        let started = std::time::Instant::now();
        let removed = sweep_photo_cache(&dir, 30 * DAY, 600 * u64::from(n) * 3 / 10);
        let took = started.elapsed();
        assert_eq!(
            removed.len() as u32,
            n * 7 / 10,
            "half old, then 20% over the cap"
        );
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
        took
    }

    // The sweep keeps up with a big cache: 5,000 pictures take no more than
    // 25 times what 500 take (it reads, sorts and removes: about 10 times; a
    // quadratic step measured 42 times), and a few seconds at most even on a
    // busy runner. (A one-second bound on 5,000 alone failed on a CI runner
    // at 1.0128 s; the forgetting test's 15 times failed at 15.6, below.)
    #[test]
    fn photo_cache_sweep_time_grows_with_the_cache_not_its_square() {
        let small = best_of(3, || sweep_time(500));
        let big = best_of(2, || sweep_time(5000));
        eprintln!("swept 500 pictures in {small:?}, 5000 in {big:?}");
        assert!(big <= small * 25, "5000: {big:?}, 500: {small:?}");
        assert!(big < std::time::Duration::from_secs(5), "{big:?}");
    }

    // The Backend forgets the pictures the sweep removed (their avatars ask
    // again), and only those.
    #[test]
    fn photo_cache_sweep_is_forgotten_only_for_swept_pictures() {
        let gone = format!("user-{OID}-0000000b");
        let kept = format!("user-{OID}-0000000c");
        let photos: HashMap<String, Option<String>> = [
            (
                "a\u{1f}Ann".to_string(),
                Some(format!("file:///c/photos/{gone}.round.png#1")),
            ),
            (
                "b\u{1f}Bo".to_string(),
                Some(format!("file:///c/photos/{kept}.round.png#1")),
            ),
            ("c\u{1f}Cy".to_string(), None),
        ]
        .into();
        assert_eq!(
            swept_entries(&photos, &[gone]),
            vec!["a\u{1f}Ann".to_string()]
        );
    }

    /// The Backend's forgetting time for `n` pictures in memory, 70% of
    /// them swept.
    fn forgetting_time(n: u32) -> std::time::Duration {
        let photos: HashMap<String, Option<String>> = (0..n)
            .map(|i| {
                (
                    format!("8:orgid:{i}\u{1f}Name {i}"),
                    Some(format!("file:///c/photos/user-{OID}-{i:08x}.round.png#{i}")),
                )
            })
            .collect();
        let keys: Vec<String> = (0..n * 7 / 10)
            .map(|i| format!("user-{OID}-{i:08x}"))
            .collect();
        let started = std::time::Instant::now();
        let gone = swept_entries(&photos, &keys);
        let took = started.elapsed();
        assert_eq!(gone.len() as u32, n * 7 / 10);
        took
    }

    // The Backend's forgetting is a lookup each, not a scan (Codex on #766:
    // the scan took about 6 s on the Qt thread): 10,000 pictures take no
    // more than 30 times what 1,000 take, and well under a second. Linear
    // work comes to about 10 times, a little more as the bigger set leaves
    // the cache (15.6 times at 500 and 5,000 on a CI runner failed the
    // first bound of 15, #817); the old scan takes about 100 times. The
    // sizes are large enough that the small run's time (a few ms) isn't
    // mostly the timer's.
    #[test]
    fn photo_cache_forgetting_time_grows_with_the_cache_not_its_square() {
        let small = best_of(7, || forgetting_time(1000));
        let big = best_of(7, || forgetting_time(10_000));
        eprintln!("forgot 700 of 1000 pictures in {small:?}, 7000 of 10000 in {big:?}");
        assert!(big <= small * 30, "10000: {big:?}, 1000: {small:?}");
        assert!(big < std::time::Duration::from_secs(1), "{big:?}");
    }

    // A 304 for a picture whose file went (the sweep, while the conditional
    // request was on the way) is told apart, so the fetch asks again without
    // the ETag (Codex on #766).
    #[test]
    fn photo_cache_a_304_for_a_swept_picture_asks_again() {
        use teams_cli::api::directory::Picture;
        let dir = sweep_dir("notkept");
        let e = store_photo(&dir, "user-x-00000001", Picture::NotModified).unwrap_err();
        assert!(e.downcast_ref::<PictureNotKept>().is_some(), "{e}");
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    // A crash's leftover temporary files go once they're an hour old; a
    // fresh one (a write under way) and the pictures stay.
    #[test]
    fn old_temporary_pictures_are_swept() {
        let root = std::env::temp_dir().join(format!("ost-photo-sweep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
        for n in ["a.1-1.tmp", "a.round.png.1-2.tmp.png", "a.jpg", "b.2-3.tmp"] {
            std::fs::write(root.join(n), b"x").unwrap();
        }
        for n in ["a.1-1.tmp", "a.round.png.1-2.tmp.png", "a.jpg"] {
            std::fs::File::options()
                .write(true)
                .open(root.join(n))
                .unwrap()
                .set_modified(old)
                .unwrap();
        }
        sweep_photo_tmps(&root, std::time::Duration::from_secs(3600));
        let mut left: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["a.jpg", "b.2-3.tmp"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    // Rounding a picture takes turns with storing it (Codex on #703): while
    // a store holds the picture's lock, its rounding waits, so it never
    // rounds a JPEG being replaced. (No picture there: nothing to round.)
    #[test]
    fn rounding_waits_for_the_pictures_store() {
        let root = std::env::temp_dir().join(format!("ost-photo-round-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let jpg = root.join("photos").join("user-k-1.jpg");
        let held = photo_store_lock("user-k-1");
        let done = std::sync::Arc::new(AtomicBool::new(false));
        let worker = {
            let (jpg, done) = (jpg.clone(), done.clone());
            std::thread::spawn(move || {
                let r = round_picture(&jpg);
                done.store(true, Ordering::SeqCst);
                r
            })
        };
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(
            !done.load(Ordering::SeqCst),
            "the rounding waits for the store"
        );
        drop(held);
        assert_eq!(worker.join().unwrap(), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    // Two avatars asking for one person's name by different ids (an MRI and
    // a bare object id in another case; Codex on #703) start one lookup, and
    // both are told when it ends; the same id twice is told once.
    #[test]
    fn a_name_lookup_tells_every_id_it_was_asked_by() {
        let mut lookups = HashMap::new();
        let mri = person_mri(OID).unwrap();
        let by_mri = format!("8:orgid:{OID}");
        let by_oid = OID.to_uppercase();
        assert!(name_lookup_asked(&mut lookups, &mri, &by_mri));
        assert!(!name_lookup_asked(&mut lookups, &mri, &by_oid));
        assert!(!name_lookup_asked(&mut lookups, &mri, &by_mri));
        assert_eq!(lookups.remove(&mri), Some(vec![by_mri, by_oid]));
        // (ended: the next ask starts a new one)
        assert!(name_lookup_asked(&mut lookups, &mri, OID));
    }

    // TASK-0853: a picture is written once; a refresh that finds it unchanged
    // (the same bytes, or 304 for its ETag) keeps its file and URL, so avatars
    // don't swap; a changed one is a new URL; one that went away is None.
    #[test]
    fn the_picture_cache_swaps_only_changed_pictures() {
        use teams_cli::api::directory::Picture;
        let root = std::env::temp_dir().join(format!("ost-photo-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let photos = root.join("photos");
        let key = format!("user-{OID}-0000abcd");
        let first = store_photo(
            &photos,
            &key,
            Picture::Bytes {
                bytes: vec![1, 2, 3],
                etag: Some("\"a\"".into()),
            },
        )
        .unwrap();
        assert!(first.changed);
        let url = first.url.clone().unwrap();
        assert!(
            url.starts_with("file://") && url.contains(&format!("{key}.jpg#")),
            "{url}"
        );
        assert_eq!(
            std::fs::read_to_string(photos.join(format!("{key}.etag"))).unwrap(),
            "\"a\""
        );
        // (the next write is a later time, as a day later)
        let jpg = photos.join(format!("{key}.jpg"));
        let back = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        std::fs::File::options()
            .write(true)
            .open(&jpg)
            .unwrap()
            .set_modified(back)
            .unwrap();
        let url = photo_url(&jpg);
        let same = store_photo(
            &photos,
            &key,
            Picture::Bytes {
                bytes: vec![1, 2, 3],
                etag: Some("\"a\"".into()),
            },
        )
        .unwrap();
        assert_eq!(
            same,
            PhotoFetched {
                url: Some(url.clone()),
                changed: false
            }
        );
        assert_eq!(
            store_photo(&photos, &key, Picture::NotModified).unwrap(),
            PhotoFetched {
                url: Some(url.clone()),
                changed: false
            }
        );
        // checked just now: fresh, though the file itself is an hour old
        assert!(
            photo_checked_age(&photos, &key, &jpg).unwrap() < std::time::Duration::from_secs(60)
        );
        let changed = store_photo(
            &photos,
            &key,
            Picture::Bytes {
                bytes: vec![9],
                etag: None,
            },
        )
        .unwrap();
        assert!(changed.changed);
        assert_ne!(changed.url.as_deref(), Some(url.as_str()));
        assert!(!photos.join(format!("{key}.etag")).exists());
        // found by the person's id alone, whatever name it was asked with
        assert_eq!(
            photo_by_id_in(&photos, &format!("user-{OID}-")),
            Some(jpg.clone())
        );
        assert_eq!(
            photo_by_id_in(&photos, "user-00000000-0000-0000-0000-000000000000-"),
            None
        );
        let gone = store_photo(&photos, &key, Picture::Absent).unwrap();
        assert_eq!(
            gone,
            PhotoFetched {
                url: None,
                changed: true
            }
        );
        assert!(!jpg.exists() && photos.join(format!("{key}.none")).exists());
        assert_eq!(
            store_photo(&photos, &key, Picture::Absent).unwrap(),
            PhotoFetched {
                url: None,
                changed: false
            }
        );
        // 304 for a picture no longer kept: an error, nothing cached
        assert!(store_photo(&photos, &key, Picture::NotModified).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn photo_targets_accept_only_object_ids() {
        assert_eq!(
            photo_target(&format!("8:orgid:{OID}"), None),
            Some((PhotoOwner::User, OID.to_string()))
        );
        assert_eq!(
            photo_target(&format!("team:{}", OID.to_uppercase()), None),
            Some((PhotoOwner::Team, OID.to_string()))
        );
        assert_eq!(
            photo_target("me", Some(OID)),
            Some((PhotoOwner::User, OID.to_string()))
        );
        assert_eq!(photo_target("me", None), None);
        // Someone in SharePoint's sharing dialogs, by address.
        assert_eq!(
            photo_target("sp:Ann.Lee@Contoso.com", None),
            Some((PhotoOwner::SharePoint, "ann.lee@contoso.com".to_string()))
        );
        assert_eq!(photo_target("sp:not an address", None), None);
        // A group chat: its picture, or always its members' merged one.
        assert_eq!(
            photo_target("chat:19:abc@thread.v2", None),
            Some((PhotoOwner::Chat, "19:abc@thread.v2".to_string()))
        );
        assert_eq!(
            photo_target("chatmembers:19:abc@thread.v2", None),
            Some((PhotoOwner::Chat, "19:abc@thread.v2#merged".to_string()))
        );
        assert_eq!(photo_target("chatmembers:19:a#b@thread.v2", None), None);
        // An organizer known by mail; nothing that isn't one.
        assert_eq!(
            photo_target("mail:Ann.Lee@Contoso.com", None),
            Some((PhotoOwner::Mail, "ann.lee@contoso.com".to_string()))
        );
        assert_eq!(photo_target("mail:a/b@x.com", None), None);
        assert_eq!(photo_target("mail:nobody", None), None);
        // A guest is drawn by name, as Teams asks for their picture.
        assert_eq!(
            photo_target("8:teamsvisitor:43cf0b1e5a8d4c2f9e7f0a1b2c3d4e5f", None),
            Some((PhotoOwner::Named, String::new()))
        );
        // Someone on Teams free, by their MRI's id.
        assert_eq!(
            photo_target("8:live:.cid.ca2738c364862c6", None),
            Some((
                PhotoOwner::Consumer,
                "live:.cid.ca2738c364862c6".to_string()
            ))
        );
        assert_eq!(photo_target("8:live:.cid.a/../b", None), None);
        assert_eq!(photo_target("8:live:x?y=1", None), None);
        // Anything that could change the request path is refused.
        assert_eq!(photo_target("../../me", None), None);
        assert_eq!(photo_target("8:orgid:abc?x=1", None), None);
        assert_eq!(photo_target(&format!("{OID}/x"), None), None);
    }
}

/// Word, PowerPoint and Excel files (Teams' setting names these three).
fn is_office_file(name: &str) -> bool {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    crate::link_gate::OFFICE_EXTENSIONS.contains(&ext.as_str())
}

/// Whether Open in desktop app may hand a downloaded file named `name` to
/// the desktop's app: an Office file, on the allowlist of what OST opens
/// locally (link_gate::previewable_locally), so it's never a program,
/// script, `.desktop` entry or page.
pub(crate) fn desktop_office_file(name: &str) -> bool {
    is_office_file(name) && crate::link_gate::previewable_locally(name)
}

/// The desktop's default app for Word files: its .desktop id and name
/// (`xdg-mime query default`, then the entry's Name).
fn office_app() -> Option<(String, String)> {
    static APP: std::sync::OnceLock<Option<(String, String)>> = std::sync::OnceLock::new();
    APP.get_or_init(|| {
        const DOCX: &str =
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
        let home = std::env::var("XDG_DATA_HOME").ok().or_else(|| {
            std::env::var("HOME")
                .ok()
                .map(|h| format!("{h}/.local/share"))
        });
        let dirs =
            std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
        let data: Vec<String> = home
            .into_iter()
            .chain(dirs.split(':').map(str::to_string))
            .collect();
        // The chosen default, else the first app that says it opens Word
        // files (the MIME cache xdg-open falls back to).
        let chosen = std::process::Command::new("xdg-mime")
            .args(["query", "default", DOCX])
            // (on KDE it asks Qt programs: qt_env.rs)
            .envs(crate::qt_env::kept_envs())
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|id| id.ends_with(".desktop"));
        let id = chosen.or_else(|| {
            data.iter()
                .filter_map(|d| {
                    std::fs::read_to_string(format!("{d}/applications/mimeinfo.cache")).ok()
                })
                .find_map(|text| {
                    text.lines().find_map(|l| {
                        l.strip_prefix(&format!("{DOCX}="))
                            .and_then(|v| v.split(';').find(|x| !x.is_empty()).map(str::to_string))
                    })
                })
        })?;
        let name = data
            .iter()
            .filter_map(|d| std::fs::read_to_string(format!("{d}/applications/{id}")).ok())
            .find_map(|text| {
                text.lines()
                    .find_map(|l| l.strip_prefix("Name=").map(|n| n.trim().to_string()))
            })
            .unwrap_or_else(|| id.trim_end_matches(".desktop").to_string());
        Some((id, name))
    })
    .clone()
}

/// The system's time zone as an IANA name: $TZ, else /etc/localtime's
/// target under zoneinfo, else /etc/timezone, else "UTC".
fn system_time_zone() -> String {
    if let Ok(tz) = std::env::var("TZ")
        && !tz.is_empty()
    {
        return tz.trim_start_matches(':').to_string();
    }
    if let Ok(target) = std::fs::read_link("/etc/localtime")
        && let Some(name) = zone_from_path(&target.to_string_lossy())
    {
        return name;
    }
    std::fs::read_to_string("/etc/timezone")
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "UTC".into())
}

/// ".../zoneinfo/America/Los_Angeles" → "America/Los_Angeles".
fn zone_from_path(p: &str) -> Option<String> {
    p.split_once("zoneinfo/")
        .map(|(_, z)| z.trim_start_matches("posix/").to_string())
        .filter(|z| !z.is_empty())
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod time_zone_tests {
    #[test]
    fn zone_names_come_from_the_zoneinfo_link() {
        assert_eq!(
            super::zone_from_path("/usr/share/zoneinfo/America/Los_Angeles").as_deref(),
            Some("America/Los_Angeles")
        );
        assert_eq!(
            super::zone_from_path("../usr/share/zoneinfo/posix/Europe/Berlin").as_deref(),
            Some("Europe/Berlin")
        );
        assert_eq!(super::zone_from_path("/etc/foo"), None);
    }
}

/// A device with few resources (Efficiency mode's "Use only when resources
/// are low"): fewer than 4 processors or less than 8 GB of memory.
fn low_end_device() -> bool {
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let mem_kb = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|m| {
            m.lines()
                .find(|l| l.starts_with("MemTotal:"))
                .and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
        })
        .unwrap_or(u64::MAX);
    is_low_end(cores, mem_kb)
}

fn is_low_end(cores: usize, mem_kb: u64) -> bool {
    cores < 4 || mem_kb < 7_500_000
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod low_end_tests {
    #[test]
    fn small_machines_are_low_end() {
        assert!(super::is_low_end(2, 16_000_000));
        assert!(super::is_low_end(8, 4_000_000));
        assert!(!super::is_low_end(8, 31_000_000));
    }
}

/// Whether Mark all as read of this app type covers the communities: the
/// combined list's All, the Teams list's All and All communities.
fn marks_communities(app_type: &str) -> bool {
    matches!(app_type, "unified" | "split_channel" | "engage_community")
}

/// Which unread conversations Teams' Mark all as read clears for an app
/// type (markAllAsReadByAppName's appType): "unified" all of them, "chat"
/// the chats (meeting chats too), "channel" the channels, "split_channel"
/// the channels and communities, "engage_community" communities only (no
/// chat or channel; the communities themselves: `marks_communities`). A
/// conversation is a channel when it is one of your teams' channels or a
/// channel thread.
fn mark_all_targets(app_type: &str, unread: &[String], channels: &HashSet<String>) -> Vec<String> {
    let (chats, chans) = match app_type {
        "chat" => (true, false),
        "channel" | "split_channel" => (false, true),
        "engage_community" => (false, false),
        _ => (true, true),
    };
    unread
        .iter()
        .filter(|id| {
            let is_channel = channels.contains(id.as_str()) || id.ends_with("@thread.tacv2");
            if is_channel { chans } else { chats }
        })
        .cloned()
        .collect()
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod mark_all_tests {
    use std::collections::HashSet;
    #[test]
    fn mark_all_read_keeps_to_its_app_type() {
        let unread: Vec<String> = [
            "19:a@unq.gbl.spaces",
            "19:meeting_x@thread.v2",
            "19:c@thread.tacv2",
            "19:old@thread.skype",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let channels: HashSet<String> = ["19:old@thread.skype".to_string()].into_iter().collect();
        assert_eq!(
            super::mark_all_targets("unified", &unread, &channels).len(),
            4
        );
        assert_eq!(
            super::mark_all_targets("chat", &unread, &channels),
            vec!["19:a@unq.gbl.spaces", "19:meeting_x@thread.v2"]
        );
        assert_eq!(
            super::mark_all_targets("channel", &unread, &channels),
            vec!["19:c@thread.tacv2", "19:old@thread.skype"]
        );
        assert_eq!(
            super::mark_all_targets("split_channel", &unread, &channels).len(),
            2
        );
        assert!(super::mark_all_targets("engage_community", &unread, &channels).is_empty());
        // The communities: All, the Teams list's All, All communities.
        assert!(super::marks_communities("unified"));
        assert!(super::marks_communities("split_channel"));
        assert!(super::marks_communities("engage_community"));
        assert!(!super::marks_communities("chat"));
        assert!(!super::marks_communities("channel"));
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod chat_copilot_gate_tests {
    // Open Copilot in chat, meeting chat and channel-thread headers: shown
    // for a Copilot licence; without one only where Teams' unlicensed flags
    // are on (off unless ECS sets them).
    #[test]
    fn licence_decides_open_copilot() {
        let licensed = serde_json::json!({ "isCopilot": true });
        let s = super::compose_copilot_state(Some(&licensed));
        assert_eq!(
            (
                s["chat"].as_bool(),
                s["channel"].as_bool(),
                s["meetingChat"].as_bool()
            ),
            (Some(true), Some(true), Some(true))
        );
        // A post's view (channel L2 header) also needs channels.enableChannelCopilotInL2Header (on).
        assert_eq!(s["channelPost"].as_bool(), Some(true));
        let unlicensed = serde_json::json!({ "isCopilot": false });
        let s = super::compose_copilot_state(Some(&unlicensed));
        assert_eq!(
            (
                s["chat"].as_bool(),
                s["channel"].as_bool(),
                s["meetingChat"].as_bool()
            ),
            (Some(false), Some(false), Some(false))
        );
        let s = super::compose_copilot_state(None);
        assert_eq!(s["chat"].as_bool(), Some(false));
    }
}

/// Whether OST runs inside the Flatpak (flatpak puts /.flatpak-info in
/// every sandbox).
pub(crate) fn in_flatpak() -> bool {
    std::path::Path::new("/.flatpak-info").exists()
}

/// Keep our window titled `title` out of screen shares: KWin's
/// `excludeFromCapture` (Plasma 6), set by a KWin script for OST's own
/// window, as Teams' annotation window uses WDA_EXCLUDEFROMCAPTURE.
async fn exclude_from_capture(title: &str) -> anyhow::Result<()> {
    // KWin knows the window only once it is mapped (a moment after Qt
    // shows it): set it then, and once more in case it was slow.
    for wait in [1500u64, 3000] {
        tokio::time::sleep(std::time::Duration::from_millis(wait)).await;
        exclude_from_capture_once(title).await?;
    }
    Ok(())
}

async fn exclude_from_capture_once(title: &str) -> anyhow::Result<()> {
    let pid = std::process::id();
    // The title as a JSON string, a valid JavaScript string literal for
    // any text (quotes, backslashes, newlines, U+2028/U+2029 escaped).
    let esc = api::app_host::script_json(&serde_json::Value::String(title.to_string()));
    let script = format!(
        "for (const w of workspace.windowList()) {{ if (w.pid === {pid} && w.caption === {esc}) {{ w.excludeFromCapture = true; }} }}"
    );
    run_kwin_script_once("exclude", &script).await
}

/// Keep OST's caption-less surface at (x, y, width, height) out of screen
/// shares: a layer-shell surface (the sharer border, Annotate) has no
/// title, so it's matched by this process, an empty caption and its place
/// (within 2 px).
async fn exclude_surface_from_capture(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> anyhow::Result<()> {
    let pid = std::process::id();
    let script = format!(
        "for (const w of workspace.windowList()) {{ const g = w.frameGeometry; if (w.pid === {pid} && !w.caption && Math.abs(g.x - {x}) <= 2 && Math.abs(g.y - {y}) <= 2 && Math.abs(g.width - {width}) <= 2 && Math.abs(g.height - {height}) <= 2) {{ w.excludeFromCapture = true; }} }}"
    );
    for wait in [1500u64, 3000] {
        tokio::time::sleep(std::time::Duration::from_millis(wait)).await;
        run_kwin_script_once("exclude-surface", &script).await?;
    }
    Ok(())
}

/// Each KWin script run gets a name and file of its own, so two running at
/// once (Annotate and the sharer border) don't take each other's.
static KWIN_SCRIPT_RUNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Run `script` once in KWin and unload it.
async fn run_kwin_script_once(kind: &str, script: &str) -> anyhow::Result<()> {
    let pid = std::process::id();
    let n = KWIN_SCRIPT_RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // In OST's own runtime folder (0700), created new: never a shared /tmp
    // file someone else could have put there first for KWin to run.
    let path =
        teams_cli::private_files::write_new(&format!("{kind}-{pid}-{n}.js"), script.as_bytes())?;
    let conn = zbus::Connection::session().await?;
    let name = format!("ost-{kind}-{pid}-{n}");
    let scripting = zbus::Proxy::new(
        &conn,
        "org.kde.KWin",
        "/Scripting",
        "org.kde.kwin.Scripting",
    )
    .await?;
    let ran = async {
        let id: i32 = scripting
            .call(
                "loadScript",
                &(path.to_string_lossy().as_ref(), name.as_str()),
            )
            .await?;
        anyhow::ensure!(id >= 0, "KWin didn't load the script");
        let script_path = format!("/Scripting/Script{id}");
        let s = zbus::Proxy::new(
            &conn,
            "org.kde.KWin",
            script_path.as_str(),
            "org.kde.kwin.Script",
        )
        .await?;
        let () = s.call("run", &()).await?;
        anyhow::Ok(())
    }
    .await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let _: Result<bool, _> = scripting.call("unloadScript", &(name.as_str(),)).await;
    let _ = std::fs::remove_file(&path);
    ran
}

/// The shared window's follower's generation: each start and stop moves it
/// on, and a frame from an earlier one (queued before it stopped) is
/// dropped.
pub(crate) static SHARED_WINDOW_GEN: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

/// The shared window's follower (Teams' sharer border on a window share):
/// stop it by dropping or notifying.
pub(crate) static SHARED_WINDOW_FOLLOW: std::sync::Mutex<
    Option<std::sync::Arc<tokio::sync::Notify>>,
> = std::sync::Mutex::new(None);

/// What KWin's scripts tell OST over D-Bus (callDBus to this connection's
/// unique name): the windows listed, then the followed window's frame.
struct ShareBorderBus {
    windows: std::sync::Arc<std::sync::Mutex<Vec<teams_cli::calling::shared_window::KWinWindow>>>,
    listed: std::sync::Arc<tokio::sync::Notify>,
    frames: tokio::sync::mpsc::UnboundedSender<serde_json::Value>,
}

#[zbus::interface(name = "org.ost.ShareBorder")]
impl ShareBorderBus {
    fn window(
        &self,
        id: String,
        desktop_file_name: String,
        resource_class: String,
        caption: String,
        active: bool,
    ) {
        if let Ok(mut w) = self.windows.lock() {
            w.push(teams_cli::calling::shared_window::KWinWindow {
                id,
                desktop_file_name,
                resource_class,
                caption,
                active,
            });
        }
    }
    fn listed(&self) {
        self.listed.notify_one();
    }
    /// The frame as JSON {x, y, width, height, shown}: KWin's callDBus
    /// sends a whole number as an int and a fraction as a double, so
    /// numbers can't have a fixed D-Bus type.
    fn geometry(&self, json: String) {
        let _ = self.frames.send(share_border_frame(&json));
    }
}

/// A frame KWin's follower script reported, as the call window takes it
/// ({x, y, width, height, shown}; not shown when it isn't one).
fn share_border_frame(json: &str) -> serde_json::Value {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let n = |k: &str| v.get(k).and_then(serde_json::Value::as_f64).unwrap_or(0.0);
    serde_json::json!({
        "x": n("x"), "y": n("y"), "width": n("width"), "height": n("height"),
        "shown": v.get("shown").and_then(serde_json::Value::as_bool).unwrap_or(false),
    })
}

/// Load `script` into KWin as `name` and run it; KWin keeps it until it is
/// unloaded. The file is OST's own (its private runtime folder).
async fn kwin_run_script(conn: &zbus::Connection, name: &str, script: &str) -> anyhow::Result<()> {
    let path = teams_cli::private_files::write_new(&format!("{name}.js"), script.as_bytes())?;
    let scripting =
        zbus::Proxy::new(conn, "org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting").await?;
    let _: Result<bool, _> = scripting.call("unloadScript", &(name,)).await;
    // (KWin reads the file when the script runs, a moment after `run`
    // returns: it goes only after that, error or not.)
    let ran = async {
        let id: i32 = scripting
            .call("loadScript", &(path.to_string_lossy().as_ref(), name))
            .await?;
        anyhow::ensure!(id >= 0, "KWin didn't load the script");
        let script_path = format!("/Scripting/Script{id}");
        let s = zbus::Proxy::new(
            conn,
            "org.kde.KWin",
            script_path.as_str(),
            "org.kde.kwin.Script",
        )
        .await?;
        let () = s.call("run", &()).await?;
        anyhow::Ok(())
    }
    .await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let _ = std::fs::remove_file(&path);
    ran
}

async fn kwin_unload_script(conn: &zbus::Connection, name: &str) {
    if let Ok(scripting) =
        zbus::Proxy::new(conn, "org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting").await
    {
        let _: Result<bool, _> = scripting.call("unloadScript", &(name,)).await;
    }
}

/// Find the shared window among KWin's (choose_window: none rather than a
/// wrong one) and report its frame as it moves until `stop`; each frame
/// goes to `out`, and {} when there's none to frame.
async fn follow_shared_window(
    shared: teams_cli::calling::shared_window::SharedWindow,
    stop: std::sync::Arc<tokio::sync::Notify>,
    out: impl Fn(serde_json::Value) + Send + 'static,
) -> anyhow::Result<()> {
    let pid = std::process::id();
    let conn = zbus::Connection::session().await?;
    let windows = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let listed = std::sync::Arc::new(tokio::sync::Notify::new());
    let (tx, mut frames) = tokio::sync::mpsc::unbounded_channel();
    conn.object_server()
        .at(
            "/org/ost/ShareBorder",
            ShareBorderBus {
                windows: windows.clone(),
                listed: listed.clone(),
                frames: tx,
            },
        )
        .await?;
    let me = conn
        .unique_name()
        .map(|n| n.to_string())
        .unwrap_or_default();
    let me = api::app_host::script_json(&serde_json::Value::String(me));
    let call = "callDBus(svc, \"/org/ost/ShareBorder\", \"org.ost.ShareBorder\"";
    let list = format!(
        "const svc = {me};\nfor (const w of workspace.windowList()) {{ if (!w.normalWindow) continue; {call}, \"Window\", String(w.internalId), w.desktopFileName || \"\", w.resourceClass || \"\", w.caption || \"\", w === workspace.activeWindow); }}\n{call}, \"Listed\");"
    );
    // (Names of this follower's own: one stopping as another starts doesn't
    // unload the new one's scripts.)
    let n = KWIN_SCRIPT_RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let list_name = format!("ost-share-list-{pid}-{n}");
    kwin_run_script(&conn, &list_name, &list).await?;
    tokio::time::timeout(std::time::Duration::from_secs(5), listed.notified())
        .await
        .ok();
    kwin_unload_script(&conn, &list_name).await;
    let all = windows.lock().map(|w| w.clone()).unwrap_or_default();
    let Some(id) = teams_cli::calling::shared_window::choose_window(&all, &shared) else {
        tracing::info!(
            windows = all.len(),
            "share border: the shared window isn't certain, no border"
        );
        out(serde_json::json!({}));
        return Ok(());
    };
    let id = api::app_host::script_json(&serde_json::Value::String(id));
    let follow = format!(
        "const svc = {me};\nconst w = workspace.windowList().find(x => String(x.internalId) === {id});\nconst gone = JSON.stringify({{ shown: false }});\nfunction report() {{ if (!w) {{ {call}, \"Geometry\", gone); return; }} const g = w.frameGeometry; const acts = w.activities || []; const here = (w.onAllDesktops || (w.desktops || []).includes(workspace.currentDesktop)) && (acts.length === 0 || acts.includes(workspace.currentActivity)); {call}, \"Geometry\", JSON.stringify({{ x: g.x, y: g.y, width: g.width, height: g.height, shown: !w.minimized && here }})); }}\nif (w) {{ w.frameGeometryChanged.connect(report); w.minimizedChanged.connect(report); w.desktopsChanged.connect(report); w.activitiesChanged.connect(report); workspace.currentDesktopChanged.connect(report); workspace.currentActivityChanged.connect(report); w.closed.connect(() => {call}, \"Geometry\", gone)); }}\nreport();"
    );
    let follow_name = format!("ost-share-follow-{pid}-{n}");
    kwin_run_script(&conn, &follow_name, &follow).await?;
    loop {
        tokio::select! {
            biased;
            () = stop.notified() => break,
            f = frames.recv() => match f {
                Some(f) => out(f),
                None => break,
            },
        }
    }
    kwin_unload_script(&conn, &follow_name).await;
    Ok(())
}

/// A pasted picture's BlurHash as Teams sends it (4 x 3 components), from
/// the picture scaled to fit 64 px.
fn picture_blur_hash(path: &str) -> Option<String> {
    const SIDE: i32 = 64;
    let c = std::ffi::CString::new(path).ok()?;
    let mut buf = vec![0u8; (SIDE * SIDE * 4) as usize];
    let (mut w, mut h) = (0i32, 0i32);
    // SAFETY: a NUL-terminated path, a buffer of `buf.len()` bytes and two
    // live ints; Qt writes at most that many bytes.
    let ok = unsafe {
        ost_image_rgba(
            c.as_ptr(),
            SIDE,
            buf.as_mut_ptr(),
            buf.len(),
            &mut w,
            &mut h,
        )
    };
    if !ok || w <= 0 || h <= 0 {
        return None;
    }
    teams_cli::api::blurhash::encode(&buf, w as usize, h as usize, 4, 3)
}

/// Teams' description prompt for a new Channel Agent (messaging:
/// status_report_agent_configuration_agent_description_prompt, in the app
/// language).
fn channel_agent_prompt() -> String {
    teams_cli::i18n::tr_id(
        "Write a status report for [business stakeholders] that includes an [executive summary, progress update, blockers, risks, and next steps]. The report should be written from the perspective of a [project manager].",
        "messaging:kbmb490vo",
    )
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod share_border_tests {
    use serde_json::json;

    // KWin sends whole numbers as ints and fractions as doubles: both read.
    #[test]
    fn share_border_frames_read_whatever_number_kwin_sends() {
        assert_eq!(
            super::share_border_frame(r#"{"x":100,"y":100,"width":800,"height":600,"shown":true}"#),
            json!({"x": 100.0, "y": 100.0, "width": 800.0, "height": 600.0, "shown": true})
        );
        assert_eq!(
            super::share_border_frame(
                r#"{"x":-7.5,"y":0,"width":1280.25,"height":720,"shown":false}"#
            )["x"],
            json!(-7.5)
        );
        for gone in [r#"{"shown":false}"#, "", "not json"] {
            assert_eq!(super::share_border_frame(gone)["shown"], json!(false));
        }
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod channel_action_outcome_tests {
    use serde_json::json;

    // A second identical failure of Leave channel or a team fold is told
    // again (its outcome differs from the last).
    #[test]
    fn repeated_failures_are_told_again() {
        let fail = || {
            super::channel_action_outcome(
                "leave-channel",
                "19:c@thread.tacv2",
                "",
                &Err(anyhow::anyhow!("HTTP 500")),
            )
        };
        assert_ne!(fail(), fail());
        let fold = || {
            super::channel_action_outcome(
                "team-collapsed",
                "",
                "true",
                &Err(anyhow::anyhow!("HTTP 500")),
            )
        };
        assert_ne!(fold(), fold());
    }

    // A Discover answer names its request whether it failed or not.
    #[test]
    fn discover_answers_name_their_request() {
        let arg = json!({ "continuation": "", "req": 1000002 }).to_string();
        let failed = super::channel_action_outcome(
            "discover-feed",
            "",
            &arg,
            &Err(anyhow::anyhow!("HTTP 500")),
        );
        assert_eq!(failed["req"], 1000002);
        let ok = super::channel_action_outcome("discover-feed", "poll", &arg, &Ok(json!({})));
        assert_eq!(ok["req"], 1000002);
    }

    // Each VIP edit's result names its person, failed or not, so the
    // delegation onboarding knows which edits were saved.
    #[test]
    fn people_list_edits_name_their_person() {
        let arg = |m: &str| json!({ "list": "priority", "mri": m }).to_string();
        let ok = super::channel_action_outcome(
            "people-list-add",
            "",
            &arg("8:orgid:a"),
            &Ok(json!({ "list": "priority" })),
        );
        assert_eq!(ok["ok"], true);
        assert_eq!(ok["mri"], "8:orgid:a");
        assert_eq!(ok["list"], "priority");
        let other = super::channel_action_outcome(
            "people-list-add",
            "",
            &arg("8:orgid:b"),
            &Ok(json!({ "list": "priority" })),
        );
        assert_ne!(ok, other);
        let failed = super::channel_action_outcome(
            "people-list-remove",
            "",
            &arg("8:orgid:c"),
            &Err(anyhow::anyhow!("HTTP 500")),
        );
        assert_eq!(failed["ok"], false);
        assert_eq!(failed["mri"], "8:orgid:c");
        assert_eq!(failed["list"], "priority");
        // The same edit failing the same way again is still a new result.
        let again = super::channel_action_outcome(
            "people-list-remove",
            "",
            &arg("8:orgid:c"),
            &Err(anyhow::anyhow!("HTTP 500")),
        );
        assert_ne!(failed.to_string(), again.to_string());
        // Other actions are as before.
        let notify = super::channel_action_outcome("notify-tagged", "", "", &Ok(json!([])));
        assert!(notify.get("mri").is_none());
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod dial_pad_tests {
    // Teams' dial pad dials the typed text with formatting taken out.
    #[test]
    fn dial_pad_keeps_what_teams_dials() {
        assert_eq!(
            super::dial_pad_target("+1 (425) 555-0100").as_deref(),
            Some("+14255550100")
        );
        assert_eq!(super::dial_pad_target("*11#").as_deref(), Some("*11#"));
        assert_eq!(super::dial_pad_target(" - () ").as_deref(), None);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod web_storage_tests {
    use super::*;

    fn folder(base: &std::path::Path, name: &str) -> std::path::PathBuf {
        let d = base.join("OST").join("QtWebEngine").join(name);
        std::fs::create_dir_all(d.join("Local Storage")).unwrap();
        std::fs::write(d.join("Cookies"), b"x").unwrap();
        d
    }

    #[test]
    fn signing_out_removes_only_that_profiles_web_storage() {
        let root = std::env::temp_dir().join(format!("ost-web-storage-{}", std::process::id()));
        let (data, cache) = (root.join("data"), root.join("cache"));
        // An added account ("ost-apps-a"), the first account ("ost-apps")
        // and profiles whose names start the same way.
        let mine = [folder(&data, "ost-apps-a"), folder(&cache, "ost-apps-a")];
        let others = [
            folder(&data, "ost-apps"),
            folder(&data, "ost-apps-a-b"),
            folder(&data, "ost-apps-ab"),
            folder(&cache, "ost-apps-test2"),
        ];
        let dirs = web_storage_dirs_in([Some(data.clone()), Some(cache.clone())], "ost-apps-a");
        assert_eq!(dirs, mine.to_vec());
        remove_web_storage(&dirs);
        for d in &mine {
            assert!(!d.exists(), "{} stayed", d.display());
        }
        for d in &others {
            assert!(d.join("Cookies").exists(), "{} went", d.display());
        }
        // Already gone: nothing to do, nothing fails.
        remove_web_storage(&dirs);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_first_accounts_web_storage_is_its_own_folder() {
        assert_eq!(
            web_storage_dirs_in([Some("/d".into()), None], "ost-apps"),
            vec![std::path::PathBuf::from("/d/OST/QtWebEngine/ost-apps")]
        );
    }

    /// A folder that can't be removed keeps the sign-out note, and the
    /// next start removes it and then the note.
    #[cfg(unix)]
    #[test]
    fn a_failed_web_storage_wipe_keeps_the_note_and_is_retried() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("ost-web-wipe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (data, cache) = (root.join("data"), root.join("cache"));
        let dirs = [folder(&data, "ost-apps"), folder(&cache, "ost-apps")];
        let marker = root.join("signed-out");
        std::fs::write(&marker, b"").unwrap();
        // A transient failure: the data folder's contents can't be
        // deleted (its folder is read-only).
        let locked = dirs[0].clone();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();
        let unlock = || {
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
        };
        // (Root deletes it anyway: nothing to check then.)
        let probe = locked.join("probe");
        if std::fs::write(&probe, b"").is_ok() {
            unlock();
            let _ = std::fs::remove_dir_all(&root);
            return;
        }
        assert!(!wipe_marked_web_storage(&marker, &dirs));
        assert!(marker.exists(), "the note went though the wipe failed");
        assert!(locked.join("Cookies").exists());
        assert!(!dirs[1].exists(), "the other folder still goes");
        // The next start: the failure has passed.
        unlock();
        assert!(wipe_marked_web_storage(&marker, &dirs));
        assert!(!marker.exists());
        assert!(dirs.iter().all(|d| !d.exists()));
        // Already clean (or the note already gone): done.
        assert!(wipe_marked_web_storage(&marker, &dirs));
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// The call slot as the Qt thread sees it (review C-1/B2, TASK-0489).
#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod call_slot_tests {
    use super::*;

    /// The Qt thread taking the call slot is caught and counted; any other
    /// thread isn't.
    #[test]
    fn slot_locks_on_the_qt_thread_are_caught() {
        let gui = std::thread::spawn(|| {
            let _ = GUI_THREAD.set(std::thread::current().id());
            let before = GUI_THREAD_SLOT_LOCKS.load(std::sync::atomic::Ordering::SeqCst);
            let rt = tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap();
            rt.block_on(async {
                let _slot = call_slot().lock().await;
            });
            GUI_THREAD_SLOT_LOCKS.load(std::sync::atomic::Ordering::SeqCst) - before
        });
        assert_eq!(gui.join().unwrap(), 1);
        let before = GUI_THREAD_SLOT_LOCKS.load(std::sync::atomic::Ordering::SeqCst);
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        rt.block_on(async {
            let _slot = call_slot().lock().await;
        });
        assert_eq!(
            GUI_THREAD_SLOT_LOCKS.load(std::sync::atomic::Ordering::SeqCst),
            before
        );
    }

    /// Letting go of the slot publishes its calls' ids (none here).
    #[test]
    fn letting_go_publishes_the_ids() {
        *last_call_ids().lock().unwrap() = CallIds {
            answered: Some("stale".into()),
            ..Default::default()
        };
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        rt.block_on(async {
            let slot = call_slot().lock().await;
            assert_eq!(CallIds::of(&slot), CallIds::default());
        });
        assert_eq!(*last_call_ids().lock().unwrap(), CallIds::default());
    }

    #[test]
    fn placed_call_id_and_thread() {
        assert_eq!(
            CallIds::default().placed_id_thread(),
            (String::new(), String::new())
        );
        let ids = CallIds {
            placed: Some(("c1".into(), "19:m@thread.v2".into(), "p".into(), "e".into())),
            ..Default::default()
        };
        assert_eq!(
            ids.placed_id_thread(),
            ("c1".into(), "19:m@thread.v2".into())
        );
    }

    /// The Qt thread puts and takes the placing call's cancel without the
    /// call slot, and a placement that finishes clears its own cancel, not
    /// that of a call placed after it. (One test: the cancel is global.)
    #[test]
    fn cancel_placing_is_apart_from_the_slot() {
        let _serial = CANCEL_PLACING_TESTS
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let (tx, mut rx) = tokio::sync::oneshot::channel();
        set_cancel_placing(tx);
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let slot = rt.block_on(call_slot().lock());
        let cancel = take_cancel_placing();
        drop(slot);
        assert!(cancel.is_some_and(|c| c.send(()).is_ok()));
        assert!(rx.try_recv().is_ok());

        let (a, _ra) = tokio::sync::oneshot::channel();
        let (b, mut rb) = tokio::sync::oneshot::channel();
        let first = set_cancel_placing(a);
        let second = set_cancel_placing(b);
        assert_ne!(first, second);
        clear_cancel_placing(first);
        let cancel = take_cancel_placing();
        assert!(cancel.is_some_and(|c| c.send(()).is_ok()));
        assert!(rb.try_recv().is_ok());
        clear_cancel_placing(second);
        assert!(take_cancel_placing().is_none());
    }

    #[test]
    fn call_tag_is_read_once_from_the_event() {
        assert_eq!(
            event_call_tag(r#"{"callTag":"0f3a","callAgentPath":"call/end/"}"#).as_deref(),
            Some("0f3a")
        );
        assert_eq!(event_call_tag(r#"{"callAgentPath":"call/end/"}"#), None);
        assert_eq!(event_call_tag(r#"{"callTag":1}"#), None);
        assert_eq!(event_call_tag("not json \"callTag\""), None);
    }
}

#[cfg(test)]
#[path = "backend_helper_tests.rs"]
mod helper_tests;

/// The ringing call's toast for the UI (Teams' header and lines,
/// TASK-0606): `calling::call_toast::toast_json` for its invitation.
pub(crate) fn incoming_toast_json(call: &IncomingCall) -> String {
    // Teams shows a spam verdict only with ECS enablePstnSpamDetection
    // (off by default).
    let mut context = call.toast_context().clone();
    if api::ecs::setting("calling", "enablePstnSpamDetection").and_then(|v| v.as_bool())
        != Some(true)
    {
        context.spam = false;
    }
    teams_cli::calling::call_toast::toast_json(
        &context,
        &call.caller_id().unwrap_or_default(),
        &call.caller_name(),
        call.group_thread().is_some(),
        false,
    )
    .to_string()
}

#[cfg(test)]
#[path = "backend_small_helpers_tests.rs"]
mod small_helpers_tests;

#[cfg(test)]
#[path = "backend_tab_answers_tests.rs"]
mod tab_answers_tests;

#[cfg(test)]
#[path = "backend_interpreter_net_tests.rs"]
mod interpreter_net_tests;
