// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Workplace check-in over Wi-Fi (TASK-0149), as Teams desktop does it
//! (Teams 26304: the ADL job's action strategy with adlWiredCheckout, and
//! the worker's WifiAutoLocationHelper). With the tenant's work-location
//! detection policy on and your Settings ▸ Privacy ▸ "Manage my work
//! location" switch on, each network change (connecting, switching access
//! point, waking) is handled once:
//! - On Wi-Fi whose SSID is one of the tenant's office networks (the SSID
//!   allow list, kept a day): the access point is reported and the location
//!   service checks you in (at its building, or "In the office").
//! - On another Wi-Fi network, or on a wired connection: you are checked
//!   out, but only from a work location a check-in set (presence
//!   locationSource VerifiedLocation), with Teams' adlCheckout flight, and
//!   on a wired connection not when this device's stationary location
//!   (Privacy ▸ Stationary device location) is that building.
//! - With no network, or an empty allow list, nothing happens.
//! - A wired check-out on a device with no stationary building raises
//!   Teams' "Your work location was cleared…" banner (TASK-0249).
//! - While your switch was never set (Ask: not consented, never answered,
//!   first-run banner not seen), a listed network is only looked up
//!   (`GET …/location/wifiNetwork`), never checked in or out, and raises
//!   Teams' first-run banner.
//!
//! Reports and check-outs wait for an unlocked machine, as Teams'
//! useUserStateForWiFiUpdate. Teams reads Windows' WLAN API and needs the
//! OS location permission; OST reads the network from NetworkManager over
//! D-Bus.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::{Duration, Instant};

use teams_cli::api::{self, client::TeamsClient, places};

#[zbus::proxy(
    interface = "org.freedesktop.NetworkManager",
    default_service = "org.freedesktop.NetworkManager",
    default_path = "/org/freedesktop/NetworkManager"
)]
trait NetworkManager {
    #[zbus(property)]
    fn primary_connection(&self) -> zbus::Result<zbus::OwnedObjectPath>;
}

#[zbus::proxy(
    interface = "org.freedesktop.NetworkManager.Connection.Active",
    default_service = "org.freedesktop.NetworkManager"
)]
trait ActiveConnection {
    #[zbus(property, name = "Type")]
    fn kind(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn devices(&self) -> zbus::Result<Vec<zbus::OwnedObjectPath>>;
}

#[zbus::proxy(
    interface = "org.freedesktop.NetworkManager.Device.Wireless",
    default_service = "org.freedesktop.NetworkManager"
)]
trait Wireless {
    #[zbus(property)]
    fn active_access_point(&self) -> zbus::Result<zbus::OwnedObjectPath>;
}

#[zbus::proxy(
    interface = "org.freedesktop.NetworkManager.AccessPoint",
    default_service = "org.freedesktop.NetworkManager"
)]
trait AccessPoint {
    #[zbus(property)]
    fn ssid(&self) -> zbus::Result<Vec<u8>>;
    #[zbus(property)]
    fn hw_address(&self) -> zbus::Result<String>;
}

/// How the computer reaches the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Network {
    /// Wi-Fi: (SSID, BSSID).
    Wifi(String, String),
    /// Online through something else (Ethernet, a dock, a VPN on it).
    Wired,
    /// No network.
    Offline,
}

impl Network {
    /// What kind of network it is, for the log (never a Wi-Fi's name or
    /// access point).
    pub fn kind(&self) -> &'static str {
        match self {
            Network::Wifi(..) => "Wi-Fi",
            Network::Wired => "wired",
            Network::Offline => "offline",
        }
    }
}

/// NetworkManager's properties that say what the network is, each read
/// fresh (a test stands in for them). Each is None when it can't be read.
trait NmReads: Sync {
    /// The primary connection ("/" when there is none).
    fn primary(&self) -> impl Future<Output = zbus::Result<zbus::OwnedObjectPath>> + Send;
    /// An active connection's type ("802-11-wireless" for Wi-Fi).
    fn kind(&self, active: &zbus::OwnedObjectPath) -> impl Future<Output = Option<String>> + Send;
    /// An active connection's first device.
    fn first_device(
        &self,
        active: &zbus::OwnedObjectPath,
    ) -> impl Future<Output = Option<zbus::OwnedObjectPath>> + Send;
    /// A wireless device's access point ("/" while it has none).
    fn access_point(
        &self,
        device: &zbus::OwnedObjectPath,
    ) -> impl Future<Output = Option<zbus::OwnedObjectPath>> + Send;
    /// An access point's SSID and hardware address.
    fn ssid(&self, ap: &zbus::OwnedObjectPath) -> impl Future<Output = Option<Vec<u8>>> + Send;
    fn bssid(&self, ap: &zbus::OwnedObjectPath) -> impl Future<Output = Option<String>> + Send;
}

/// NetworkManager on the system bus: the primary connection through its
/// cached properties, the rest through proxies made for each read.
struct Bus<'a>(&'a NetworkManagerProxy<'static>);

impl NmReads for Bus<'_> {
    async fn primary(&self) -> zbus::Result<zbus::OwnedObjectPath> {
        self.0.primary_connection().await
    }

    async fn kind(&self, active: &zbus::OwnedObjectPath) -> Option<String> {
        let active = ActiveConnectionProxy::builder(self.0.inner().connection())
            .cache_properties(zbus::proxy::CacheProperties::No)
            .path(active.clone())
            .build()
            .await
            .ok()?;
        active.kind().await.ok()
    }

    async fn first_device(&self, active: &zbus::OwnedObjectPath) -> Option<zbus::OwnedObjectPath> {
        let active = ActiveConnectionProxy::builder(self.0.inner().connection())
            .cache_properties(zbus::proxy::CacheProperties::No)
            .path(active.clone())
            .build()
            .await
            .ok()?;
        active.devices().await.ok()?.into_iter().next()
    }

    async fn access_point(&self, device: &zbus::OwnedObjectPath) -> Option<zbus::OwnedObjectPath> {
        let wireless = WirelessProxy::builder(self.0.inner().connection())
            .cache_properties(zbus::proxy::CacheProperties::No)
            .path(device.clone())
            .build()
            .await
            .ok()?;
        wireless.active_access_point().await.ok()
    }

    async fn ssid(&self, ap: &zbus::OwnedObjectPath) -> Option<Vec<u8>> {
        self.ap(ap).await?.ssid().await.ok()
    }

    async fn bssid(&self, ap: &zbus::OwnedObjectPath) -> Option<String> {
        self.ap(ap).await?.hw_address().await.ok()
    }
}

impl Bus<'_> {
    async fn ap(&self, ap: &zbus::OwnedObjectPath) -> Option<AccessPointProxy<'static>> {
        AccessPointProxy::builder(self.0.inner().connection())
            .cache_properties(zbus::proxy::CacheProperties::No)
            .path(ap.clone())
            .build()
            .await
            .ok()
    }
}

/// NetworkManager's primary connection, as `nm` reads it.
async fn current_network(nm: &impl NmReads) -> Network {
    let Ok(primary) = nm.primary().await else {
        return Network::Offline;
    };
    if primary.as_str() == "/" {
        return Network::Offline;
    }
    let wifi = async {
        if nm.kind(&primary).await? != "802-11-wireless" {
            return Some(None);
        }
        let device = nm.first_device(&primary).await?;
        let ap_path = nm.access_point(&device).await?;
        if ap_path.as_str() == "/" {
            return None;
        }
        let ssid = String::from_utf8_lossy(&nm.ssid(&ap_path).await?).to_string();
        let bssid = nm.bssid(&ap_path).await?.to_lowercase();
        Some(Some((ssid, bssid)))
    }
    .await;
    match wifi {
        Some(Some((ssid, bssid))) => Network::Wifi(ssid, bssid),
        Some(None) => Network::Wired,
        // Wireless without an access point yet: not settled, as offline.
        None => Network::Offline,
    }
}

/// The check-in's mode: off, Ask (your switch was never set, so a listed
/// network only shows Teams' first-run banner), or on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Off = 0,
    Ask = 1,
    On = 2,
}

static MODE: AtomicU8 = AtomicU8::new(0);
static RUNNING: AtomicBool = AtomicBool::new(false);

fn mode() -> Mode {
    match MODE.load(Ordering::SeqCst) {
        2 => Mode::On,
        1 => Mode::Ask,
        _ => Mode::Off,
    }
}

/// Where the banners Teams' check-in raises go (the window's banner):
/// `firstRun` {building, placeId} and `deviceHome` {placeId}.
pub type Sink = Box<dyn Fn(&str, serde_json::Value) + Send + Sync>;
static SINK: std::sync::Mutex<Option<Sink>> = std::sync::Mutex::new(None);

fn notify(kind: &str, data: serde_json::Value) {
    tracing::info!("WORKLOC banner {kind} {data}");
    if let Ok(sink) = SINK.lock()
        && let Some(sink) = sink.as_ref()
    {
        sink(kind, data);
    }
}

/// Set the check-in's mode (the policy and your switch, from Settings'
/// state) and where its banners go; the watcher starts the first time it
/// isn't off.
pub fn set_mode(m: Mode, runtime: &tokio::runtime::Runtime, sink: Sink) {
    if let Ok(mut s) = SINK.lock() {
        *s = Some(sink);
    }
    let was = MODE.swap(m as u8, Ordering::SeqCst);
    tracing::info!("WORKLOC detection {m:?}");
    if m != Mode::Off && was == Mode::Off as u8 && !RUNNING.swap(true, Ordering::SeqCst) {
        runtime.spawn(watch());
    }
}

/// The system bus and NetworkManager, made once and kept (review H-7: a
/// new system-bus connection was made every 5 s).
async fn network_manager() -> Option<NetworkManagerProxy<'static>> {
    let conn = zbus::Connection::system().await.ok()?;
    NetworkManagerProxy::new(&conn).await.ok()
}

/// What `watch` follows and does: the mode, the machine's lock,
/// NetworkManager on the system bus and the network's handling (a test
/// stands in for all of it).
trait Watcher: Send {
    fn mode(&self) -> Mode;
    fn locked(&self) -> bool;
    /// Whether NetworkManager is followed now.
    fn connected(&self) -> bool;
    /// Follow NetworkManager (its primary connection's changes); nothing
    /// when it isn't there.
    fn connect(&mut self) -> impl Future<Output = ()> + Send;
    /// The network now, while connected.
    fn network(&mut self) -> impl Future<Output = Network> + Send;
    /// The next change; None when NetworkManager went away.
    fn changed(&mut self) -> impl Future<Output = Option<()>> + Send;
    /// Stop following it (it went away): connect again later.
    fn disconnect(&mut self);
    /// Handle a network change ([`process`]).
    fn handle(
        &mut self,
        m: Mode,
        network: &Network,
        allow: &mut Option<(Instant, Vec<String>)>,
    ) -> impl Future<Output = anyhow::Result<String>> + Send;
}

/// The app's: [`MODE`], presence's lock state, NetworkManager on the
/// system bus and [`process`].
#[derive(Default)]
struct System {
    nm: Option<NetworkManagerProxy<'static>>,
    changes: Option<futures::stream::BoxStream<'static, ()>>,
}

impl Watcher for System {
    fn mode(&self) -> Mode {
        mode()
    }

    fn locked(&self) -> bool {
        api::presence::changes().borrow().locked
    }

    fn connected(&self) -> bool {
        self.nm.is_some()
    }

    async fn connect(&mut self) {
        use futures::StreamExt;
        self.nm = network_manager().await;
        if let Some(p) = self.nm.as_ref() {
            self.changes = Some(
                p.receive_primary_connection_changed()
                    .await
                    .map(|_| ())
                    .boxed(),
            );
        }
    }

    async fn network(&mut self) -> Network {
        match self.nm.as_ref() {
            Some(nm) => current_network(&Bus(nm)).await,
            None => Network::Offline,
        }
    }

    async fn changed(&mut self) -> Option<()> {
        use futures::StreamExt;
        match self.changes.as_mut() {
            Some(c) => c.next().await,
            None => std::future::pending().await,
        }
    }

    fn disconnect(&mut self) {
        self.nm = None;
        self.changes = None;
    }

    async fn handle(
        &mut self,
        m: Mode,
        network: &Network,
        allow: &mut Option<(Instant, Vec<String>)>,
    ) -> anyhow::Result<String> {
        process(m, network, allow, &ThisDevice).await
    }
}

/// Teams reacts to network change events; OST follows NetworkManager's
/// primary connection (its PropertiesChanged signal) and also looks every
/// few seconds (a roam to another access point, a changed mode, an
/// unlock), acting when the network changes (and once at the start). A
/// change seen while the machine is locked is handled once it is
/// unlocked. A changed mode handles the current network again, as Teams
/// reprocesses it when you opt in (ADL_MANUAL_TRIGGER).
async fn watch() {
    watch_with(&mut System::default()).await
}

/// [`watch`] through `w`.
async fn watch_with(w: &mut impl Watcher) {
    let mut seen = Seen::default();
    let mut allow: Option<(Instant, Vec<String>)> = None;
    loop {
        let m = w.mode();
        if m != Mode::Off && !w.connected() {
            w.connect().await;
        }
        if m != Mode::Off && !w.locked() && w.connected() {
            let now = w.network().await;
            let state = (m, now.clone());
            if seen.due(&state, Instant::now()) {
                let result = w.handle(m, &now, &mut allow).await;
                seen.record(state, result.is_ok(), Instant::now());
                match result {
                    Ok(r) => tracing::info!("WORKLOC network change: {r}"),
                    Err(e) => tracing::warn!("WORKLOC network change failed: {e:#}"),
                }
            }
        } else if m == Mode::Off {
            seen = Seen::default();
        }
        let tick = tokio::time::sleep(Duration::from_secs(5));
        if w.connected() {
            tokio::select! {
                _ = tick => {}
                change = w.changed() => {
                    if change.is_none() {
                        // NetworkManager went away: connect again.
                        w.disconnect();
                    }
                }
            }
        } else {
            tick.await;
        }
    }
}

/// A network change that failed is handled again after this long (as long
/// as the network stays the same), not every few seconds.
const RETRY_FAILED: Duration = Duration::from_secs(60);

/// The networks `watch` has handled: the last one done, and one that
/// failed (and when), to try again.
#[derive(Debug, Default)]
struct Seen {
    done: Option<(Mode, Network)>,
    failed: Option<((Mode, Network), Instant)>,
}

impl Seen {
    /// Whether `state` (the mode and network now) is to be handled.
    fn due(&self, state: &(Mode, Network), now: Instant) -> bool {
        if self.done.as_ref() == Some(state) {
            return false;
        }
        !matches!(&self.failed, Some((s, at)) if s == state && now.saturating_duration_since(*at) < RETRY_FAILED)
    }

    /// `state` was handled; only a success is kept as done.
    fn record(&mut self, state: (Mode, Network), ok: bool, now: Instant) {
        if ok {
            self.done = Some(state);
            self.failed = None;
        } else {
            self.failed = Some((state, now));
        }
    }
}

/// What Teams does for a network (its getActionStrategyV2).
#[derive(Debug, PartialEq, Eq)]
pub enum Action<'a> {
    /// A listed Wi-Fi network: its SSID and BSSID.
    Report(&'a str, &'a str),
    CheckOut(&'static str),
    Skip,
}

/// Teams' decision: an empty allow list stops everything; a listed Wi-Fi
/// network is reported; another Wi-Fi network (SSID_MISMATCH) or a wired
/// connection (WIRED_CONNECTION) checks out; no network does nothing.
pub fn action_for<'a>(network: &'a Network, allow_list: &[String]) -> Action<'a> {
    if allow_list.is_empty() {
        return Action::Skip;
    }
    match network {
        Network::Wifi(ssid, bssid) if allow_list.iter().any(|s| s == ssid) => {
            Action::Report(ssid, bssid)
        }
        Network::Wifi(ssid, _) if !ssid.is_empty() => Action::CheckOut("SSID_MISMATCH"),
        // No SSID (hidden network): never on the list (SSID_NOT_ALLOWED).
        Network::Wifi(..) => Action::Skip,
        Network::Wired => Action::CheckOut("WIRED_CONNECTION"),
        Network::Offline => Action::Skip,
    }
}

/// A Places flight, at Teams' bundled default (config-prod) unless ECS
/// says otherwise.
fn places_flag(key: &str, default: bool) -> bool {
    api::ecs::setting("places", key)
        .and_then(|v| v.as_bool())
        .unwrap_or(default)
}

/// The tenant's Places flights and this device's stationary building
/// (a test stands in for them).
trait Office: Sync {
    fn flag(&self, key: &str, default: bool) -> bool;
    /// Privacy ▸ Stationary device location's building ("" for none).
    fn home_building(&self) -> String;
}

/// This device: ECS's flights and the app's settings.
struct ThisDevice;

impl Office for ThisDevice {
    fn flag(&self, key: &str, default: bool) -> bool {
        places_flag(key, default)
    }

    fn home_building(&self) -> String {
        crate::backend::load_settings()
            .get("deviceHomeBuildingId")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    }
}

async fn process(
    m: Mode,
    network: &Network,
    allow: &mut Option<(Instant, Vec<String>)>,
    office: &impl Office,
) -> anyhow::Result<String> {
    if *network == Network::Offline {
        return Ok("offline".into());
    }
    let client = TeamsClient::new().await?;
    let epid = api::presence::changes()
        .borrow()
        .epid
        .clone()
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    // Teams keeps the tenant's list a day (DEFAULT_SSID_ALLOW_LIST_TTL).
    if allow
        .as_ref()
        .map(|(t, _)| t.elapsed() > Duration::from_secs(86_400))
        .unwrap_or(true)
    {
        *allow = Some((
            Instant::now(),
            places::ssid_allow_list(&client, &epid).await?,
        ));
    }
    let list = allow.as_ref().map(|(_, l)| l.clone()).unwrap_or_default();
    let with_ssid = office.flag("useSSIDForIC3LSNetworkApiRequest", true);
    match action_for(network, &list) {
        // (The network's kind only: a Wi-Fi's name and access point say
        // where you are, and the log is kept.)
        Action::Skip => Ok(format!(
            "nothing to do ({}, {} office networks)",
            network.kind(),
            list.len()
        )),
        // Never set (Teams' collect step: not consented, not acknowledged,
        // first-run banner not seen): look the network up without checking
        // in, and on any place (404 reads as "In the office", SSID match)
        // raise the first-run banner.
        Action::Report(ssid, bssid) if m == Mode::Ask => {
            let r =
                places::resolve_network(&client, &epid, bssid, with_ssid.then_some(ssid)).await?;
            let (building, place) = match &r {
                places::Detected::Building { id, name } => (name.clone(), id.clone()),
                _ => (String::new(), String::new()),
            };
            notify(
                "firstRun",
                serde_json::json!({ "building": building, "placeId": place }),
            );
            Ok(format!("first run: {r:?}"))
        }
        Action::Report(ssid, bssid) => {
            let body =
                places::network_body(bssid, with_ssid.then_some(ssid), jiff::Timestamp::now());
            let r = places::report_network(&client, &epid, &body).await?;
            Ok(format!("{r:?}"))
        }
        // Check-outs need your consent (Teams' validateUserConsentForCheckout).
        Action::CheckOut(reason) if m != Mode::On => Ok(format!("{reason}: not opted in")),
        Action::CheckOut(reason) => {
            if !office.flag("adlCheckout", true) {
                return Ok(format!("{reason}: check-out flight off"));
            }
            let Some((source, building_id)) = my_work_location(&client).await else {
                return Ok(format!("{reason}: no work location"));
            };
            if source != "VerifiedLocation" {
                return Ok(format!("{reason}: work location not from a check-in"));
            }
            // A stationary device stays checked in at its building.
            let home = office.home_building();
            if reason == "WIRED_CONNECTION" && !home.is_empty() && home == building_id {
                return Ok(format!("{reason}: at this device's stationary building"));
            }
            places::report_remote(&client, &epid).await?;
            // Teams' handleCheckoutNotifications: a wired check-out on a
            // device with no stationary building raises the device home
            // banner (OS_CONSENT_DISABLED's banner has no Linux cause).
            if checkout_banner(reason, &home) {
                notify("deviceHome", serde_json::json!({ "placeId": building_id }));
            }
            Ok(format!("{reason}: checked out"))
        }
    }
}

/// Whether a check-out raises Teams' "Your work location was cleared…"
/// banner: only a wired one, on a device with no stationary building.
pub fn checkout_banner(reason: &str, device_home_building: &str) -> bool {
    reason == "WIRED_CONNECTION" && device_home_building.is_empty()
}

/// Your work location's source and building id (Teams'
/// getCurrentVerifiedLocation), or None when none is set.
async fn my_work_location(client: &TeamsClient) -> Option<(String, String)> {
    let me = client.self_mri()?;
    let p = api::presence::get_presences(client.http(), &[me])
        .await
        .ok()?
        .into_iter()
        .next()?;
    (!p.work_location.is_empty()).then_some((p.work_location_source, p.work_location_building_id))
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn teams_action_strategy() {
        let list = vec!["Office".to_string()];
        let wifi = |s: &str| Network::Wifi(s.into(), "00:00:5e:00:53:01".into());
        assert_eq!(
            action_for(&wifi("Office"), &list),
            Action::Report("Office", "00:00:5e:00:53:01")
        );
        assert_eq!(
            action_for(&wifi("Cafe"), &list),
            Action::CheckOut("SSID_MISMATCH")
        );
        assert_eq!(
            action_for(&Network::Wired, &list),
            Action::CheckOut("WIRED_CONNECTION")
        );
        assert_eq!(action_for(&Network::Offline, &list), Action::Skip);
        // An empty allow list: Teams unsubscribes (EMPTY_SSID_ALLOWLIST).
        assert_eq!(action_for(&wifi("Office"), &[]), Action::Skip);
        assert_eq!(action_for(&Network::Wired, &[]), Action::Skip);
    }

    #[test]
    fn a_failed_network_change_is_tried_again() {
        let wifi = (Mode::On, Network::Wifi("Office".into(), "b".into()));
        let t0 = Instant::now();
        let mut seen = Seen::default();
        assert!(seen.due(&wifi, t0));
        // Failed (offline after a wake, say): not every five seconds...
        seen.record(wifi.clone(), false, t0);
        assert!(!seen.due(&wifi, t0 + Duration::from_secs(5)));
        // ...but again after a while.
        assert!(seen.due(&wifi, t0 + RETRY_FAILED));
        // Another network is handled at once.
        assert!(seen.due(&(Mode::On, Network::Wired), t0 + Duration::from_secs(5)));
        // Once it worked, it's done until the network changes.
        seen.record(wifi.clone(), true, t0 + RETRY_FAILED);
        assert!(!seen.due(&wifi, t0 + RETRY_FAILED * 10));
        assert!(seen.due(&(Mode::On, Network::Offline), t0 + RETRY_FAILED * 10));
    }

    #[test]
    fn checkout_banner_only_wired_without_stationary_building() {
        assert!(checkout_banner("WIRED_CONNECTION", ""));
        assert!(!checkout_banner("WIRED_CONNECTION", "b1"));
        assert!(!checkout_banner("SSID_MISMATCH", ""));
    }
}

#[cfg(test)]
#[path = "work_location_more_tests.rs"]
mod more_tests;

// Its watcher, and NetworkManager's reads, through stand-ins.
#[cfg(test)]
#[path = "work_location_watch_tests.rs"]
mod watch_tests;

// Its network handling against the engine's test server.
#[cfg(test)]
#[path = "work_location_net_tests.rs"]
mod net_tests;
