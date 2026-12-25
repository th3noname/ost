// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Teams' OS-wide call keys (docs/spec/call-and-meeting-window.md §13,
//! TASK-0620). Teams desktop registers a few of its call shortcuts with the
//! system so they work while another application has the keyboard: go to
//! the sharing toolbar, accept or decline a call ringing in, and join a
//! meeting (or open its chat) from the "meeting started" notification. On
//! Linux the way to do that is the desktop portal's GlobalShortcuts
//! interface: [`listen`] registers OST as its app id, opens a session,
//! binds the keys with Teams' preferred triggers (the desktop may ask the
//! user once, and the user may change them) and reports each activation.
//! Where the portal is missing (or refuses) the keys stay what they always
//! were: application shortcuts, working while an OST window has the
//! keyboard. When the portal goes away while OST runs (the desktop session
//! restarts it), [`serve`] says so and binds the keys again once it's back.

use anyhow::{Context, Result};
use ashpd::desktop::global_shortcuts::{BindShortcutsOptions, GlobalShortcuts, NewShortcut};
use ashpd::zbus;
use futures::StreamExt;

/// A call key Teams makes global: the id OST acts on, the portal's
/// description (shown in the desktop's shortcut settings) and its preferred
/// trigger in the XDG shortcuts notation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallKey {
    pub id: &'static str,
    pub description: &'static str,
    pub trigger: &'static str,
    /// The key as Qt writes it (the application shortcut it stands for).
    pub sequence: &'static str,
}

/// Teams' global call keys (its Windows key map: class `P` in 504800,
/// marked global): ToggleSharingToolbar, AcceptIncomingCallWithVideo,
/// AcceptIncomingCallWithAudio, RejectIncomingCall, JoinMeetingFromToast
/// and the toast's chat.
pub const CALL_KEYS: &[CallKey] = &[
    CallKey {
        id: "sharing-toolbar",
        description: "Go to the sharing toolbar",
        trigger: "CTRL+SHIFT+space",
        sequence: "Ctrl+Shift+Space",
    },
    CallKey {
        id: "accept-video",
        description: "Accept video call",
        trigger: "CTRL+SHIFT+a",
        sequence: "Ctrl+Shift+A",
    },
    CallKey {
        id: "accept-audio",
        description: "Accept audio call",
        trigger: "CTRL+SHIFT+s",
        sequence: "Ctrl+Shift+S",
    },
    CallKey {
        id: "decline",
        description: "Decline call",
        trigger: "CTRL+SHIFT+d",
        sequence: "Ctrl+Shift+D",
    },
    CallKey {
        id: "join-from-toast",
        description: "Join meeting from meeting started notification",
        trigger: "CTRL+SHIFT+j",
        sequence: "Ctrl+Shift+J",
    },
    CallKey {
        id: "chat-from-toast",
        description: "Open meeting chat from meeting started notification",
        trigger: "CTRL+SHIFT+r",
        sequence: "Ctrl+Shift+R",
    },
];

/// The app id the portal knows OST by (its .desktop file).
pub const APP_ID: &str = "io.github.RandyNorthrup.ost";

/// How long start-up waits for the portal's host registry to answer.
const REGISTER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// The desktop portal's bus name.
const PORTAL_NAME: &str = "org.freedesktop.portal.Desktop";

/// How long [`serve`] waits for a portal that went away to come back before
/// it asks for it anyway (a portal started on demand only comes back when
/// asked).
pub const PORTAL_BACK: std::time::Duration = std::time::Duration::from_secs(30);

/// How [`serve`] paces binding again: at least `first` after the portal
/// went away, doubling (up to `most`) each time a portal goes away again
/// within `most` of its bind, so a portal that keeps going away and coming
/// back can't make OST bind in a tight loop; a run that lasted `most` or
/// longer starts the pace again.
#[derive(Debug, Clone, Copy)]
struct Pace {
    first: std::time::Duration,
    most: std::time::Duration,
}

const REBIND_PACE: Pace = Pace {
    first: std::time::Duration::from_secs(1),
    most: std::time::Duration::from_secs(60),
};

/// Name OST to xdg-desktop-portal as [`APP_ID`] (the host app registry).
/// Unsandboxed (the .deb, the tarball) the portal otherwise guesses the app
/// from the process's systemd scope, and a desktop that keys permissions by
/// app (KDE's camera portal) finds none and cancels (TASK-0819).
///
/// The registry names a D-Bus connection once, and only before that
/// connection's first portal call; ashpd makes every request on one shared
/// connection. So this runs once per process: start-up starts it before any
/// portal use, and each portal path awaits it before its first request (the
/// camera, screen sharing, remote input, the call keys), so none can go
/// first. A refusal (already named, an older portal without the registry)
/// is logged and otherwise ignored; a Flatpak or Snap is named by its
/// sandbox, so there is nothing to do.
pub async fn register_host_app() {
    static NAMED: tokio::sync::OnceCell<()> = tokio::sync::OnceCell::const_new();
    NAMED
        .get_or_init(|| async {
            if ashpd::is_sandboxed() {
                return;
            }
            let Ok(id) = ashpd::AppID::try_from(APP_ID) else {
                return;
            };
            match tokio::time::timeout(REGISTER_TIMEOUT, ashpd::register_host_app(id)).await {
                Ok(Ok(())) => tracing::info!("named to the desktop portal as {APP_ID}"),
                Ok(Err(e)) => tracing::info!("the desktop portal's host registry: {e}"),
                Err(_) => tracing::info!("the desktop portal's host registry didn't answer"),
            }
        })
        .await;
}

/// Bind [`CALL_KEYS`] with the portal and call `activated` with a key's id
/// each time the desktop reports it, for as long as OST runs. `bound` gets
/// the ids the desktop actually bound (the user may have refused some, or
/// given them other keys) once binding is done. When the portal goes away
/// (its bus name loses its owner, as when the desktop session restarts it),
/// `lost` is told, and once a portal is back OST names itself to it again
/// and binds the keys anew (`bound` again). Fails when there is no
/// GlobalShortcuts portal, or the desktop refuses (or the person cancels)
/// the binding: the keys stay application shortcuts.
pub async fn serve(
    bound: impl Fn(Vec<String>) + Send + Sync,
    activated: impl Fn(String) + Send + Sync,
    lost: impl Fn() + Send + Sync,
) -> Result<()> {
    serve_on(None, PORTAL_BACK, REBIND_PACE, &bound, &activated, &lost).await
}

/// [`serve`] on `connection` (ashpd's shared session-bus connection when
/// None), waiting at most `back` for a portal that went away, binding again
/// at `pace`.
async fn serve_on(
    connection: Option<zbus::Connection>,
    back: std::time::Duration,
    pace: Pace,
    bound: &(impl Fn(Vec<String>) + Send + Sync),
    activated: &(impl Fn(String) + Send + Sync),
    lost: &(impl Fn() + Send + Sync),
) -> Result<()> {
    let mut first = true;
    let mut gap = pace.first;
    loop {
        let began = std::time::Instant::now();
        let connection = listen(connection.clone(), first, bound, activated).await?;
        lost();
        if began.elapsed() >= pace.most {
            gap = pace.first;
        }
        tokio::time::sleep(gap).await;
        gap = (gap * 2).min(pace.most);
        portal_back(&connection, back).await;
        first = false;
    }
}

/// Name OST to the portal on `connection`: the first time through
/// [`register_host_app`] (once per process, shared with the other portal
/// paths), again to a portal that came back after it went away (a new
/// portal knows no connection).
async fn name_to_portal(connection: Option<&zbus::Connection>, first: bool) {
    if first && connection.is_none() {
        return register_host_app().await;
    }
    if ashpd::is_sandboxed() {
        return;
    }
    let Ok(id) = ashpd::AppID::try_from(APP_ID) else {
        return;
    };
    let register = async {
        match connection {
            Some(c) => ashpd::register_host_app_with_connection(c.clone(), id).await,
            None => ashpd::register_host_app(id).await,
        }
    };
    match tokio::time::timeout(REGISTER_TIMEOUT, register).await {
        Ok(Ok(())) => tracing::info!("named to the desktop portal as {APP_ID} again"),
        Ok(Err(e)) => tracing::info!("the desktop portal's host registry: {e}"),
        Err(_) => tracing::info!("the desktop portal's host registry didn't answer"),
    }
}

/// One portal's run: bind the keys, report activations of this session's
/// keys until the portal goes away, then give back the connection it ran
/// on. Fails as [`serve`] does.
async fn listen(
    connection: Option<zbus::Connection>,
    first: bool,
    bound: &(impl Fn(Vec<String>) + Send + Sync),
    activated: &(impl Fn(String) + Send + Sync),
) -> Result<zbus::Connection> {
    // OST named to the portal first (TASK-0819); an older portal without
    // the registry still knows it from its .desktop file.
    name_to_portal(connection.as_ref(), first).await;
    let portal = match connection {
        Some(c) => GlobalShortcuts::with_connection(c).await,
        None => GlobalShortcuts::new().await,
    }
    .context("No GlobalShortcuts portal")?;
    let connection = portal.connection().clone();
    let bus = zbus::fdo::DBusProxy::new(&connection)
        .await
        .context("the session bus")?;
    // The portal's going away: its name's owner changes (from the one that
    // binds the keys now).
    let mut owner_changes = bus
        .receive_name_owner_changed_with_args(&[(0, PORTAL_NAME)])
        .await
        .context("the portal's owner")?;
    let session = portal
        .create_session(Default::default())
        .await
        .context("GlobalShortcuts session")?;
    let keys: Vec<NewShortcut> = CALL_KEYS
        .iter()
        .map(|k| NewShortcut::new(k.id, k.description).preferred_trigger(k.trigger))
        .collect();
    let reply = portal
        .bind_shortcuts(&session, &keys, None, BindShortcutsOptions::default())
        .await
        .context("BindShortcuts")?
        .response()
        .context("BindShortcuts refused")?;
    for s in reply.shortcuts() {
        tracing::info!(
            id = s.id(),
            trigger = s.trigger_description(),
            "global call key bound"
        );
    }
    bound(
        reply
            .shortcuts()
            .iter()
            .map(|s| s.id().to_string())
            .collect(),
    );
    let mut stream = portal
        .receive_activated()
        .await
        .context("GlobalShortcuts Activated")?;
    // The session lives as long as this loop; its activations are the only
    // ones this connection gets (the portal sends them to the session's
    // owner).
    loop {
        tokio::select! {
            a = stream.next() => match a {
                Some(a) => activated(a.shortcut_id().to_string()),
                None => break,
            },
            c = owner_changes.next() => match c {
                Some(c) if c.args().ok().is_some_and(|a| {
                    went_away(a.old_owner().is_some(), a.new_owner().is_some())
                }) => {
                    tracing::info!("the desktop portal went away: the global call keys are application shortcuts until it's back");
                    break;
                }
                // The portal taking the name (a desktop that starts it when
                // first asked, and it came after the subscription): nothing
                // went away, the session bound stays.
                Some(_) => {}
                // The connection itself is gone.
                None => break,
            },
        }
    }
    drop(session);
    Ok(connection)
}

/// Whether a change of the portal's name owner means the portal went away:
/// only when it had an owner (gone, or replaced by another process, whose
/// sessions are new); a portal taking the free name hasn't gone anywhere.
fn went_away(had_owner: bool, _has_owner: bool) -> bool {
    had_owner
}

/// Wait (at most `back`) for the portal's name to have an owner again.
async fn portal_back(connection: &zbus::Connection, back: std::time::Duration) {
    let wait = async {
        let bus = zbus::fdo::DBusProxy::new(connection).await.ok()?;
        let mut changes = bus
            .receive_name_owner_changed_with_args(&[(0, PORTAL_NAME)])
            .await
            .ok()?;
        let name = zbus::names::BusName::try_from(PORTAL_NAME).ok()?;
        if bus.name_has_owner(name).await.unwrap_or(false) {
            return Some(());
        }
        while let Some(c) = changes.next().await {
            if c.args().ok().is_some_and(|a| a.new_owner().is_some()) {
                return Some(());
            }
        }
        None
    };
    let _ = tokio::time::timeout(back, wait).await;
}

#[cfg(test)]
#[path = "global_shortcuts_fixture_tests.rs"]
mod fixture_tests;

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    /// Only an owner that leaves (or is replaced) is the portal going away;
    /// the portal taking the name after OST subscribed is not.
    #[test]
    fn the_portal_went_away_only_when_it_had_the_name() {
        assert!(went_away(true, false), "gone");
        assert!(went_away(true, true), "replaced by another process");
        assert!(!went_away(false, true), "started after OST subscribed");
        assert!(!went_away(false, false));
    }

    /// Teams' keys, with unique ids and triggers in the XDG notation
    /// (upper-case modifiers joined by "+", then the key's keysym name).
    #[test]
    fn call_keys_are_teams_global_keys() {
        let seqs: Vec<&str> = CALL_KEYS.iter().map(|k| k.sequence).collect();
        assert_eq!(
            seqs,
            [
                "Ctrl+Shift+Space",
                "Ctrl+Shift+A",
                "Ctrl+Shift+S",
                "Ctrl+Shift+D",
                "Ctrl+Shift+J",
                "Ctrl+Shift+R"
            ]
        );
        let mut ids: Vec<&str> = CALL_KEYS.iter().map(|k| k.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), CALL_KEYS.len());
        for k in CALL_KEYS {
            let (mods, key) = k.trigger.rsplit_once('+').unwrap();
            assert_eq!(mods, "CTRL+SHIFT");
            assert_eq!(key, key.to_lowercase());
            assert_eq!(key, k.sequence.rsplit('+').next().unwrap().to_lowercase());
        }
    }
}
