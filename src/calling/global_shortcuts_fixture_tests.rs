// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The global call keys against a stand-in desktop portal: the device
//! fixtures' mock portal (tools/coverage/mock_portal.py), its GlobalShortcuts
//! interface, on a private session bus each test starts for itself, so no
//! test shares its portal (one of them restarts it). The mock refuses a
//! connection that hasn't named OST first. Its control interface sets how the
//! next bind is answered and presses a key (Activated, as the desktop sends
//! it). Ignored unless built for the Coverage workflow (`--cfg ost_coverage`,
//! which installs dbus-daemon and Python's D-Bus and GLib bindings);
//! elsewhere, run with `--include-ignored`.
//!
//! What these prove is the path from the desktop's Activated to
//! `activated(id)`, for each of Teams' keys. What OST does with each id
//! (answer, decline, the sharing toolbar, the meeting toast) is
//! tst_call_keys.qml's.

use super::*;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PATH: &str = "/org/freedesktop/portal/desktop";
const CONTROL: &str = "io.github.RandyNorthrup.ost.MockPortal";

/// A private session bus with the mock portal on it; both stop when it's
/// dropped.
struct Bus {
    dir: PathBuf,
    daemon: Child,
    portal: Option<Child>,
    address: String,
}

impl Bus {
    async fn start() -> Bus {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ost-shortcuts-bus-{}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        let socket = dir.join("bus");
        let address = format!("unix:path={}", socket.display());
        // The fixtures' private bus configuration: no service directories,
        // so the machine's own portal (a real desktop's) is never started
        // on it while the mock is away.
        let daemon = Command::new("dbus-daemon")
            .arg(format!(
                "--config-file={}",
                tree().join("tools/coverage/private-bus.conf").display()
            ))
            .arg(format!("--address={address}"))
            .args(["--nofork", "--nopidfile"])
            .spawn()
            .expect("dbus-daemon (the Coverage job installs it)");
        wait_until("the bus", || socket.exists()).await;
        let mut bus = Bus {
            dir,
            daemon,
            portal: None,
            address,
        };
        bus.start_portal().await;
        bus
    }

    /// The mock portal.
    fn mock() -> PathBuf {
        tree().join("tools/coverage/mock_portal.py")
    }

    async fn start_portal(&mut self) {
        let portal = Command::new("python3")
            .arg("-I")
            .arg(Self::mock())
            .env("DBUS_SESSION_BUS_ADDRESS", &self.address)
            .env("XDG_RUNTIME_DIR", &self.dir)
            .env("OST_MOCK_PORTAL_REQUIRE_REGISTRATION", "1")
            .spawn()
            .expect("python3 with the D-Bus and GLib bindings");
        self.portal = Some(portal);
        let c = self.connect().await;
        let bus = zbus::fdo::DBusProxy::new(&c).await.expect("the bus");
        let name = zbus::names::BusName::try_from(PORTAL_NAME).unwrap();
        for _ in 0..200 {
            if bus.name_has_owner(name.clone()).await.unwrap_or(false) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the mock portal didn't come up");
    }

    /// The portal goes away (as when the desktop session restarts it).
    async fn stop_portal(&mut self) {
        if let Some(mut p) = self.portal.take() {
            let _ = p.kill();
            let _ = p.wait();
        }
    }

    async fn connect(&self) -> zbus::Connection {
        zbus::connection::Builder::address(self.address.as_str())
            .build()
            .await
            .expect("a connection to the private bus")
    }

    /// The mock's control interface: how the next binds are answered (0
    /// bound, 1 cancelled by the person, 2 refused) and the keys the person
    /// picked instead of the preferred ones.
    async fn set_bind_answer(&self, response: u32, picked: &[(&str, &str)]) {
        let picked: std::collections::HashMap<&str, &str> = picked.iter().copied().collect();
        self.connect()
            .await
            .call_method(
                Some(PORTAL_NAME),
                PATH,
                Some(CONTROL),
                "SetBindAnswer",
                &(response, picked),
            )
            .await
            .expect("SetBindAnswer");
    }

    /// The desktop reports `id` pressed; how many sessions it went to.
    async fn press(&self, id: &str) -> u32 {
        self.connect()
            .await
            .call_method(Some(PORTAL_NAME), PATH, Some(CONTROL), "Activate", &(id,))
            .await
            .expect("Activate")
            .body()
            .deserialize()
            .expect("Activate's count")
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        if let Some(p) = self.portal.as_mut() {
            let _ = p.kill();
            let _ = p.wait();
        }
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

async fn wait_until(what: &str, ready: impl Fn() -> bool) {
    for _ in 0..200 {
        if ready() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{what} didn't come up");
}

/// The tree the tests run from (cargo sets CARGO_MANIFEST_DIR when it runs
/// them; a test executable copied to another box is run with it set to a
/// checkout), else the one built.
fn tree() -> PathBuf {
    std::env::var_os("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

/// What `serve` reported: each bound list, each activation, each loss.
#[derive(Default)]
struct Heard {
    bound: Vec<Vec<String>>,
    activated: Vec<String>,
    lost: usize,
    /// When each bind and each loss was reported.
    bound_at: Vec<std::time::Instant>,
    lost_at: Vec<std::time::Instant>,
}

/// The tests' pace of binding again: as serve's, shorter.
const TEST_PACE: Pace = Pace {
    first: Duration::from_millis(200),
    most: Duration::from_millis(1600),
};

/// `serve_on` on its own connection to `bus`, in the background, with what
/// it reports in `heard`.
async fn serve_in_background(
    bus: &Bus,
    back: Duration,
) -> (Arc<Mutex<Heard>>, tokio::task::JoinHandle<Result<()>>) {
    let heard = Arc::new(Mutex::new(Heard::default()));
    let connection = bus.connect().await;
    let (b, a, l) = (heard.clone(), heard.clone(), heard.clone());
    let task = tokio::spawn(async move {
        serve_on(
            Some(connection),
            back,
            TEST_PACE,
            &move |ids| {
                let mut h = b.lock().unwrap();
                h.bound.push(ids);
                h.bound_at.push(std::time::Instant::now());
            },
            &move |id| a.lock().unwrap().activated.push(id),
            &move || {
                let mut h = l.lock().unwrap();
                h.lost += 1;
                h.lost_at.push(std::time::Instant::now());
            },
        )
        .await
    });
    (heard, task)
}

async fn eventually(what: &str, heard: &Arc<Mutex<Heard>>, check: impl Fn(&Heard) -> bool) {
    for _ in 0..200 {
        if check(&heard.lock().unwrap()) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let h = heard.lock().unwrap();
    panic!(
        "{what}: bound {:?}, activated {:?}, lost {}",
        h.bound, h.activated, h.lost
    );
}

fn all_ids() -> Vec<String> {
    let mut ids: Vec<String> = CALL_KEYS.iter().map(|k| k.id.to_string()).collect();
    ids.sort();
    ids
}

fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v
}

#[tokio::test]
#[cfg_attr(
    not(ost_coverage),
    ignore = "needs dbus-daemon and Python's D-Bus bindings (the Coverage job's fixtures)"
)]
async fn each_key_the_desktop_reports_reaches_ost_by_its_id() {
    let bus = Bus::start().await;
    let (heard, task) = serve_in_background(&bus, PORTAL_BACK).await;
    eventually("the six keys bound", &heard, |h| h.bound.len() == 1).await;
    assert_eq!(sorted(heard.lock().unwrap().bound[0].clone()), all_ids());
    // Each of Teams' keys, as the desktop reports a press: to OST's one
    // session, then to OST as the key's id.
    for k in CALL_KEYS {
        assert_eq!(bus.press(k.id).await, 1, "{} went to one session", k.id);
    }
    eventually("each press", &heard, |h| {
        h.activated.len() == CALL_KEYS.len()
    })
    .await;
    let want: Vec<String> = CALL_KEYS.iter().map(|k| k.id.to_string()).collect();
    assert_eq!(heard.lock().unwrap().activated, want);
    // A key OST never asked for isn't bound, so nothing reaches it.
    assert_eq!(bus.press("mute").await, 0);
    assert_eq!(heard.lock().unwrap().lost, 0);
    task.abort();
}

#[tokio::test]
#[cfg_attr(
    not(ost_coverage),
    ignore = "needs dbus-daemon and Python's D-Bus bindings (the Coverage job's fixtures)"
)]
async fn a_bind_the_person_cancels_or_the_desktop_refuses_binds_nothing() {
    for (response, what) in [(1u32, "cancelled"), (2, "refused")] {
        let bus = Bus::start().await;
        bus.set_bind_answer(response, &[]).await;
        let (heard, task) = serve_in_background(&bus, PORTAL_BACK).await;
        let result = tokio::time::timeout(Duration::from_secs(10), task)
            .await
            .unwrap_or_else(|_| panic!("serve ends when the bind is {what}"))
            .expect("serve's task");
        let e = result.expect_err(what);
        assert!(
            format!("{e:#}").contains("BindShortcuts refused"),
            "{what}: {e:#}"
        );
        {
            let h = heard.lock().unwrap();
            assert!(h.bound.is_empty(), "{what}: bound {:?}", h.bound);
            assert_eq!(h.lost, 0);
        }
        // Nothing reaches OST: no session bound a key.
        assert_eq!(bus.press("decline").await, 0, "{what}");
    }
}

#[tokio::test]
#[cfg_attr(
    not(ost_coverage),
    ignore = "needs dbus-daemon and Python's D-Bus bindings (the Coverage job's fixtures)"
)]
async fn a_key_the_person_changed_still_acts_by_its_id() {
    let bus = Bus::start().await;
    // The person gave Decline and the sharing toolbar other keys.
    bus.set_bind_answer(0, &[("decline", "CTRL+ALT+x"), ("sharing-toolbar", "F9")])
        .await;
    let (heard, task) = serve_in_background(&bus, PORTAL_BACK).await;
    eventually("the keys bound", &heard, |h| h.bound.len() == 1).await;
    assert_eq!(sorted(heard.lock().unwrap().bound[0].clone()), all_ids());
    assert_eq!(bus.press("decline").await, 1);
    assert_eq!(bus.press("sharing-toolbar").await, 1);
    eventually("both presses", &heard, |h| h.activated.len() == 2).await;
    assert_eq!(
        heard.lock().unwrap().activated,
        ["decline", "sharing-toolbar"]
    );
    task.abort();
}

#[tokio::test]
#[cfg_attr(
    not(ost_coverage),
    ignore = "needs dbus-daemon and Python's D-Bus bindings (the Coverage job's fixtures)"
)]
async fn a_portal_that_goes_away_and_comes_back_gets_the_keys_again() {
    let mut bus = Bus::start().await;
    let (heard, task) = serve_in_background(&bus, PORTAL_BACK).await;
    eventually("the keys bound", &heard, |h| h.bound.len() == 1).await;
    assert_eq!(bus.press("accept-audio").await, 1);
    eventually("the first press", &heard, |h| h.activated.len() == 1).await;

    // The desktop session restarts its portal: OST hears it's gone.
    bus.stop_portal().await;
    eventually("the loss", &heard, |h| h.lost == 1).await;
    // A new portal knows no session and no app: OST names itself to it
    // again (the mock refuses an unnamed connection) and binds anew.
    bus.start_portal().await;
    eventually("the keys bound again", &heard, |h| h.bound.len() == 2).await;
    assert_eq!(sorted(heard.lock().unwrap().bound[1].clone()), all_ids());
    assert_eq!(bus.press("accept-video").await, 1);
    eventually("a press on the new portal", &heard, |h| {
        h.activated.len() == 2
    })
    .await;
    assert_eq!(
        heard.lock().unwrap().activated,
        ["accept-audio", "accept-video"]
    );
    task.abort();
}

#[tokio::test]
#[cfg_attr(
    not(ost_coverage),
    ignore = "needs dbus-daemon and Python's D-Bus bindings (the Coverage job's fixtures)"
)]
async fn a_portal_that_doesnt_come_back_leaves_application_shortcuts() {
    let mut bus = Bus::start().await;
    let (heard, task) = serve_in_background(&bus, Duration::from_millis(500)).await;
    eventually("the keys bound", &heard, |h| h.bound.len() == 1).await;
    bus.stop_portal().await;
    // Gone, and not back in time: OST says so and stops (the keys stay
    // application shortcuts).
    let result = tokio::time::timeout(Duration::from_secs(20), task)
        .await
        .expect("serve ends when no portal comes back")
        .expect("serve's task");
    let e = result.expect_err("no portal");
    assert!(format!("{e:#}").contains("GlobalShortcuts"), "{e:#}");
    assert_eq!(heard.lock().unwrap().lost, 1);
}

#[tokio::test]
#[cfg_attr(
    not(ost_coverage),
    ignore = "needs dbus-daemon and Python's D-Bus bindings (the Coverage job's fixtures)"
)]
async fn a_portal_that_keeps_going_away_is_bound_again_ever_more_slowly() {
    let mut bus = Bus::start().await;
    let (heard, task) = serve_in_background(&bus, PORTAL_BACK).await;
    eventually("the keys bound", &heard, |h| h.bound.len() == 1).await;
    // The portal goes away as soon as the keys are bound, and is back at
    // once, three times over: each bind waits longer than the one before
    // (TEST_PACE: 200 ms, then 400, then 800), never a tight loop.
    for round in 1..=3usize {
        bus.stop_portal().await;
        eventually("the loss", &heard, |h| h.lost == round).await;
        bus.start_portal().await;
        eventually("the keys bound again", &heard, |h| {
            h.bound.len() == round + 1
        })
        .await;
    }
    {
        let h = heard.lock().unwrap();
        let gaps: Vec<Duration> = (0..3).map(|i| h.bound_at[i + 1] - h.lost_at[i]).collect();
        for (i, want) in [200u64, 400, 800].into_iter().enumerate() {
            assert!(
                gaps[i] >= Duration::from_millis(want),
                "bind {} came {:?} after the loss, wanted at least {want} ms (all: {gaps:?})",
                i + 2,
                gaps[i]
            );
        }
    }
    // Still working at the end.
    assert_eq!(bus.press("decline").await, 1);
    eventually("the press", &heard, |h| h.activated == ["decline"]).await;
    task.abort();
}
