// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Work location's watcher on a paused clock, with a stand-in for the mode,
//! the lock, NetworkManager and the handling of a network; and the network
//! read from NetworkManager's properties through a stand-in for them.

use super::*;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

/// What the stand-in watcher sees and did, shared with the test.
struct State {
    mode: Mode,
    locked: bool,
    /// Whether NetworkManager is there to connect to.
    nm_up: bool,
    network: Network,
    /// Whether handling a network fails.
    fail: bool,
    connects: usize,
    handled: Vec<(Mode, Network)>,
}

struct Fake {
    seen: Arc<Mutex<State>>,
    connected: bool,
    /// A change (Some) or NetworkManager gone (None), as the test sends them.
    changes: mpsc::UnboundedReceiver<Option<()>>,
}

impl Watcher for Fake {
    fn mode(&self) -> Mode {
        self.seen.lock().unwrap().mode
    }

    fn locked(&self) -> bool {
        self.seen.lock().unwrap().locked
    }

    fn connected(&self) -> bool {
        self.connected
    }

    async fn connect(&mut self) {
        let mut s = self.seen.lock().unwrap();
        s.connects += 1;
        self.connected = s.nm_up;
    }

    async fn network(&mut self) -> Network {
        self.seen.lock().unwrap().network.clone()
    }

    async fn changed(&mut self) -> Option<()> {
        match self.changes.recv().await {
            Some(c) => c,
            None => std::future::pending().await,
        }
    }

    fn disconnect(&mut self) {
        self.connected = false;
    }

    async fn handle(
        &mut self,
        m: Mode,
        network: &Network,
        _allow: &mut Option<(Instant, Vec<String>)>,
    ) -> anyhow::Result<String> {
        let mut s = self.seen.lock().unwrap();
        s.handled.push((m, network.clone()));
        if s.fail {
            anyhow::bail!("the location service is busy");
        }
        Ok("handled".into())
    }
}

/// A watcher running on a stand-in with NetworkManager there, the mode
/// On, unlocked, on `network`; the test's ends of it.
fn watching(
    network: Network,
    set: impl FnOnce(&mut State),
) -> (
    Arc<Mutex<State>>,
    mpsc::UnboundedSender<Option<()>>,
    tokio::task::JoinHandle<()>,
) {
    let mut s = State {
        mode: Mode::On,
        locked: false,
        nm_up: true,
        network,
        fail: false,
        connects: 0,
        handled: Vec::new(),
    };
    set(&mut s);
    let seen = Arc::new(Mutex::new(s));
    let (tx, changes) = mpsc::unbounded_channel();
    let mut fake = Fake {
        seen: seen.clone(),
        connected: false,
        changes,
    };
    let task = tokio::spawn(async move { watch_with(&mut fake).await });
    (seen, tx, task)
}

fn wifi(ssid: &str) -> Network {
    Network::Wifi(ssid.into(), "00:00:5e:00:53:01".into())
}

fn handled(seen: &Arc<Mutex<State>>) -> Vec<(Mode, Network)> {
    seen.lock().unwrap().handled.clone()
}

/// Lets the watcher run for `ms` of the paused clock.
async fn after(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

#[tokio::test(start_paused = true)]
async fn the_network_is_handled_once_then_again_when_it_changes() {
    let (seen, tx, task) = watching(wifi("Office"), |_| {});
    after(1).await;
    assert_eq!(handled(&seen), [(Mode::On, wifi("Office"))]);
    // The same network isn't handled again, look as often as it may.
    after(60_000).await;
    assert_eq!(handled(&seen).len(), 1);
    // A change NetworkManager signals is handled at once.
    seen.lock().unwrap().network = wifi("Cafe");
    tx.send(Some(())).unwrap();
    after(1).await;
    assert_eq!(handled(&seen)[1..], [(Mode::On, wifi("Cafe"))]);
    // One it doesn't signal (a roam) within the next look, 5 s on.
    seen.lock().unwrap().network = Network::Wired;
    after(4_000).await;
    assert_eq!(handled(&seen).len(), 2);
    after(1_000).await;
    assert_eq!(handled(&seen)[2..], [(Mode::On, Network::Wired)]);
    assert_eq!(seen.lock().unwrap().connects, 1);
    task.abort();
}

#[tokio::test(start_paused = true)]
async fn nothing_is_handled_while_locked_or_off_and_a_new_mode_handles_the_network_again() {
    let (seen, _tx, task) = watching(wifi("Office"), |s| s.locked = true);
    after(30_000).await;
    assert!(handled(&seen).is_empty(), "handled while locked");
    // Unlocked: handled at the next look.
    seen.lock().unwrap().locked = false;
    after(5_000).await;
    assert_eq!(handled(&seen), [(Mode::On, wifi("Office"))]);
    // Off: nothing; on again: the network is handled again, as is a new
    // mode.
    seen.lock().unwrap().mode = Mode::Off;
    after(30_000).await;
    assert_eq!(handled(&seen).len(), 1);
    seen.lock().unwrap().mode = Mode::On;
    after(5_000).await;
    assert_eq!(handled(&seen)[1..], [(Mode::On, wifi("Office"))]);
    seen.lock().unwrap().mode = Mode::Ask;
    after(5_000).await;
    assert_eq!(handled(&seen)[2..], [(Mode::Ask, wifi("Office"))]);
    task.abort();

    // Off from the start: NetworkManager isn't even asked.
    let (seen, _tx, task) = watching(wifi("Office"), |s| s.mode = Mode::Off);
    after(30_000).await;
    assert_eq!(seen.lock().unwrap().connects, 0);
    assert!(handled(&seen).is_empty());
    task.abort();
}

#[tokio::test(start_paused = true)]
async fn a_change_that_failed_isnt_handled_again_at_every_look() {
    let (seen, _tx, task) = watching(wifi("Office"), |s| s.fail = true);
    after(30_000).await;
    assert_eq!(handled(&seen).len(), 1, "tried again within the minute");
    // Another network is handled at once (at the next look).
    seen.lock().unwrap().network = Network::Wired;
    after(5_000).await;
    assert_eq!(handled(&seen)[1..], [(Mode::On, Network::Wired)]);
    task.abort();
}

#[tokio::test(start_paused = true)]
async fn without_network_manager_nothing_is_handled_and_it_is_asked_again_every_5_s() {
    let (seen, _tx, task) = watching(wifi("Office"), |s| s.nm_up = false);
    after(1).await;
    assert_eq!(seen.lock().unwrap().connects, 1);
    after(10_000).await;
    assert_eq!(seen.lock().unwrap().connects, 3);
    assert!(handled(&seen).is_empty(), "handled without NetworkManager");
    // There at last: the network is handled.
    seen.lock().unwrap().nm_up = true;
    after(5_000).await;
    assert_eq!(seen.lock().unwrap().connects, 4);
    assert_eq!(handled(&seen), [(Mode::On, wifi("Office"))]);
    task.abort();
}

/// NetworkManager going away says nothing about where you are: while it's
/// gone nothing is handled; back on the same network, nothing is either
/// (a place you set meanwhile stays); back on another, that is handled.
#[tokio::test(start_paused = true)]
async fn network_manager_gone_and_back_on_the_same_network_handles_nothing() {
    let (seen, tx, task) = watching(wifi("Office"), |_| {});
    after(1).await;
    assert_eq!(handled(&seen).len(), 1);
    seen.lock().unwrap().nm_up = false;
    tx.send(None).unwrap();
    after(1).await;
    // Asked again at once (the loop goes round), then every 5 s.
    assert_eq!(seen.lock().unwrap().connects, 2);
    after(20_000).await;
    assert_eq!(seen.lock().unwrap().connects, 6);
    assert_eq!(handled(&seen).len(), 1, "handled while gone");
    // Back, on the same network.
    seen.lock().unwrap().nm_up = true;
    after(5_000).await;
    assert_eq!(seen.lock().unwrap().connects, 7);
    after(30_000).await;
    assert_eq!(handled(&seen).len(), 1, "the same network handled again");
    // Gone again, and back on another network.
    seen.lock().unwrap().nm_up = false;
    tx.send(None).unwrap();
    after(1).await;
    seen.lock().unwrap().network = wifi("Cafe");
    seen.lock().unwrap().nm_up = true;
    after(5_000).await;
    assert_eq!(handled(&seen)[1..], [(Mode::On, wifi("Cafe"))]);
    task.abort();
}

// ------------------------------------------------ NetworkManager's reads

/// NetworkManager's properties as a test sets them; None is a read that
/// fails.
struct Props {
    primary: Option<&'static str>,
    kind: Option<&'static str>,
    device: Option<&'static str>,
    ap: Option<&'static str>,
    ssid: Option<&'static [u8]>,
    bssid: Option<&'static str>,
    /// The paths each read was asked for, in order.
    asked: Mutex<Vec<String>>,
}

fn path(p: &str) -> zbus::OwnedObjectPath {
    zbus::OwnedObjectPath::try_from(p).unwrap()
}

impl Props {
    /// Wi-Fi "Office" on access point 7, its BSSID in capitals.
    fn office() -> Self {
        Props {
            primary: Some("/org/freedesktop/NetworkManager/ActiveConnection/3"),
            kind: Some("802-11-wireless"),
            device: Some("/org/freedesktop/NetworkManager/Devices/2"),
            ap: Some("/org/freedesktop/NetworkManager/AccessPoint/7"),
            ssid: Some(b"Office"),
            bssid: Some("00:00:5E:00:53:01"),
            asked: Mutex::new(Vec::new()),
        }
    }

    fn ask(&self, what: &str, p: &zbus::OwnedObjectPath) {
        self.asked
            .lock()
            .unwrap()
            .push(format!("{what} {}", p.as_str()));
    }
}

impl NmReads for Props {
    async fn primary(&self) -> zbus::Result<zbus::OwnedObjectPath> {
        self.primary
            .map(path)
            .ok_or_else(|| zbus::Error::Failure("NetworkManager is not running".into()))
    }

    async fn kind(&self, active: &zbus::OwnedObjectPath) -> Option<String> {
        self.ask("kind", active);
        self.kind.map(str::to_string)
    }

    async fn first_device(&self, active: &zbus::OwnedObjectPath) -> Option<zbus::OwnedObjectPath> {
        self.ask("device", active);
        self.device.map(path)
    }

    async fn access_point(&self, device: &zbus::OwnedObjectPath) -> Option<zbus::OwnedObjectPath> {
        self.ask("ap", device);
        self.ap.map(path)
    }

    async fn ssid(&self, ap: &zbus::OwnedObjectPath) -> Option<Vec<u8>> {
        self.ask("ssid", ap);
        self.ssid.map(<[u8]>::to_vec)
    }

    async fn bssid(&self, ap: &zbus::OwnedObjectPath) -> Option<String> {
        self.ask("bssid", ap);
        self.bssid.map(str::to_string)
    }
}

#[tokio::test]
async fn the_network_is_read_from_network_managers_primary_connection() {
    // Wi-Fi: its SSID and its BSSID in lower case, each read where the one
    // before points.
    let nm = Props::office();
    assert_eq!(
        current_network(&nm).await,
        Network::Wifi("Office".into(), "00:00:5e:00:53:01".into())
    );
    assert_eq!(
        *nm.asked.lock().unwrap(),
        [
            "kind /org/freedesktop/NetworkManager/ActiveConnection/3",
            "device /org/freedesktop/NetworkManager/ActiveConnection/3",
            "ap /org/freedesktop/NetworkManager/Devices/2",
            "ssid /org/freedesktop/NetworkManager/AccessPoint/7",
            "bssid /org/freedesktop/NetworkManager/AccessPoint/7",
        ]
    );
    // Not Wi-Fi: wired, whatever else.
    let nm = Props {
        kind: Some("802-3-ethernet"),
        ..Props::office()
    };
    assert_eq!(current_network(&nm).await, Network::Wired);
    assert_eq!(nm.asked.lock().unwrap().len(), 1);
    // No primary connection, or NetworkManager not answering: offline.
    for primary in [Some("/"), None] {
        let nm = Props {
            primary,
            ..Props::office()
        };
        assert_eq!(current_network(&nm).await, Network::Offline);
        assert!(nm.asked.lock().unwrap().is_empty());
    }
    // Wi-Fi with no access point yet, or a read that fails on the way:
    // not settled, as offline.
    let unsettled = [
        Props {
            ap: Some("/"),
            ..Props::office()
        },
        Props {
            kind: None,
            ..Props::office()
        },
        Props {
            device: None,
            ..Props::office()
        },
        Props {
            ap: None,
            ..Props::office()
        },
        Props {
            ssid: None,
            ..Props::office()
        },
        Props {
            bssid: None,
            ..Props::office()
        },
    ];
    for (n, nm) in unsettled.iter().enumerate() {
        assert_eq!(current_network(nm).await, Network::Offline, "case {n}");
    }
    // An SSID that isn't UTF-8 is read as well as it can be.
    let nm = Props {
        ssid: Some(b"Caf\xe9"),
        ..Props::office()
    };
    assert_eq!(
        current_network(&nm).await,
        Network::Wifi("Caf\u{fffd}".into(), "00:00:5e:00:53:01".into())
    );
}
