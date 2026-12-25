// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The desktop's Do not disturb, for Teams' "When Windows Do not disturb is
//! on, don't show Teams notifications" (its toast rule's step 5,
//! `enableOSDnDSupportForCustomToasts`; docs/spec/presence.md): the
//! notification server's `Inhibited` property (org.freedesktop.Notifications,
//! which KDE Plasma's Do not disturb sets), or GNOME's
//! org.gnome.desktop.notifications `show-banners` turned off.

use std::sync::atomic::{AtomicBool, Ordering};

use futures::StreamExt;

static ON: AtomicBool = AtomicBool::new(false);
static WATCHING: AtomicBool = AtomicBool::new(false);
/// Neither the notification server's property nor GNOME's setting is
/// there (WSLg, a bare compositor): nothing to follow in this run.
static UNSUPPORTED: AtomicBool = AtomicBool::new(false);

/// Whether the desktop's Do not disturb is on, as last seen.
pub(crate) fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

#[zbus::proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications"
)]
trait Notifications {
    #[zbus(property)]
    fn inhibited(&self) -> zbus::Result<bool>;
}

/// GNOME's banners switch: `false` is its Do not disturb.
async fn gnome_banners_off() -> Option<bool> {
    let out = tokio::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.notifications", "show-banners"])
        .envs(crate::qt_env::kept_envs())
        .output()
        .await
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim() == "false")
}

fn set(v: bool) {
    if ON.swap(v, Ordering::Relaxed) != v {
        tracing::info!(on = v, "desktop do not disturb");
    }
}

/// Follow the desktop's Do not disturb from now on (once; while the
/// setting asks for it, Settings ▸ Notifications and activity).
pub(crate) async fn watch() {
    if UNSUPPORTED.load(Ordering::SeqCst) || WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let server = async {
        let bus = zbus::Connection::session().await?;
        let proxy = NotificationsProxy::new(&bus).await?;
        let first = proxy.inhibited().await?;
        zbus::Result::Ok((proxy, first))
    }
    .await;
    match server {
        Ok((proxy, first)) => {
            set(first);
            let mut changes = proxy.receive_inhibited_changed().await;
            while let Some(c) = changes.next().await {
                if let Ok(v) = c.get().await {
                    set(v);
                }
            }
        }
        // No Inhibited property (GNOME's shell): ask its banners setting
        // now and then.
        Err(_) => {
            let mut seen = false;
            loop {
                if let Some(v) = gnome_banners_off().await {
                    seen = true;
                    set(v);
                } else {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            }
            // (Never there at all: don't ask again for every banner.)
            if !seen {
                UNSUPPORTED.store(true, Ordering::SeqCst);
            }
        }
    }
    WATCHING.store(false, Ordering::SeqCst);
}
