// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Better Together's commands from a paired (or pairing) phone against
//! the engine's test server (TASK-0657.16), with a stand-in for this PC
//! ([`ThisPc`]: its list, endpoint, Bluetooth scan, prompt and kept
//! list): what each command answers and changes, pairing with the user's
//! answer, Manage devices' Disconnect, and the keep-alive round.

use super::*;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use teams_cli::api::better_together::TransportDetails;
use teams_cli::test_support::{ME_OID, MockServer};

const PHONE: &str = "phone-1";
const PHONE_URL: &str =
    "https://pub-ent-uswe-02-t.trouter.teams.microsoft.com/v4/f/phone1/bettertogether/send";
const OTHER_URL: &str =
    "https://pub-ent-uswe-02-t.trouter.teams.microsoft.com/v4/f/phone2/bettertogether/send";
const SURL: &str = "https://pub-ent-uswe-01-f.trouter.teams.microsoft.com:3443/v4/f/pc/";

/// This PC, as a test sets it up.
struct FakePc {
    state: Mutex<State>,
    /// Without one, nothing can be sent.
    endpoint: Option<(Endpoint, String)>,
    /// The phones heard nearby, with the salt their beacon carries.
    near: Mutex<HashMap<String, Option<u16>>>,
    prompts: Mutex<Vec<Option<String>>>,
    changes: AtomicUsize,
}

impl FakePc {
    fn new() -> Self {
        Self {
            state: Mutex::new(State {
                devices: Vec::new(),
                salt: 0,
                urls: HashMap::new(),
                seq: 0,
                prompt: None,
                waiting: HashMap::new(),
                misses: HashMap::new(),
            }),
            endpoint: Some((
                Endpoint::from_surl("pc-ep", SURL),
                bt::REGISTRAR_URL.to_string(),
            )),
            near: Mutex::new(HashMap::new()),
            prompts: Mutex::new(Vec::new()),
            changes: AtomicUsize::new(0),
        }
    }

    fn heard(&self, id: &str, salt: Option<u16>) {
        self.near.lock().unwrap().insert(id.into(), salt);
    }

    fn gone(&self, id: &str) {
        self.near.lock().unwrap().remove(id);
    }

    /// Phone `id` paired here, with `status`, its commands coming from `url`.
    fn paired(&self, id: &str, status: u8, url: &str) {
        let mut d = PairedDevice::from_pair(id, &json!({"deviceName": "Phone"}));
        d.connection_status = status;
        let mut s = self.state();
        s.devices.push(d);
        s.urls.insert(id.into(), url.into());
    }

    fn status(&self, id: &str) -> Option<u8> {
        self.state()
            .devices
            .iter()
            .find(|d| d.end_point_id == id)
            .map(|d| d.connection_status)
    }

    fn changes(&self) -> usize {
        self.changes.load(Ordering::SeqCst)
    }
}

impl ThisPc for FakePc {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn endpoint(&self) -> Option<(Endpoint, String)> {
        self.endpoint.clone()
    }

    async fn hear(&self, oid: &str, id: &str, _signature: Option<i64>) -> Option<bt::Companion> {
        // Only the signed-in user's beacon.
        assert_eq!(oid, ME_OID);
        let salt = *self.near.lock().unwrap().get(id)?;
        Some(bt::Companion {
            oid: oid.into(),
            salt,
            tail: None,
            rssi: -50,
        })
    }

    fn prompt(&self, name: Option<&str>) {
        self.prompts.lock().unwrap().push(name.map(str::to_string));
    }

    fn changed(&self) {
        self.changes.fetch_add(1, Ordering::SeqCst);
    }
}

/// The test server, signed in; the phones' addresses answer 200.
fn server() -> (MockServer, TeamsClient) {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("POST", PHONE_URL, 200, json!({}));
    server.json("POST", OTHER_URL, 200, json!({}));
    (server, client)
}

/// The commands sent to `url`: each one's name and details.
fn sent(server: &MockServer, url: &str) -> Vec<(String, serde_json::Value)> {
    server
        .requests_to(url)
        .iter()
        .filter(|r| r.method == "POST")
        .map(|r| {
            let m: Message = serde_json::from_slice(&r.body).expect("a message");
            (m.command.clone(), m.details())
        })
        .collect()
}

/// The last command sent to `url`.
fn last(server: &MockServer, url: &str) -> (String, serde_json::Value) {
    sent(server, url).pop().expect("a command")
}

fn from_phone(command: &str, details: serde_json::Value) -> Message {
    Message {
        registration_id: PHONE.into(),
        command: command.into(),
        command_details: details.to_string(),
        transport_details: TransportDetails {
            url: PHONE_URL.into(),
            ..Default::default()
        },
        debug_content: bt::DebugContent {
            chain_id: "chain-1".into(),
            cause_id: format!("cause-{command}"),
        },
        ..Default::default()
    }
}

/// A phone's broadcast is answered with this PC's name once the phone is
/// heard nearby (its salt learnt); not heard, it's refused.
#[tokio::test]
async fn a_broadcast_is_answered_only_when_the_phone_is_heard() {
    let (server, _c) = server();
    let pc = FakePc::new();
    on_command(&pc, from_phone(command::BROADCAST, json!({}))).await;
    let (name, d) = last(&server, PHONE_URL);
    assert_eq!(name, command::RESPONSE);
    assert_eq!(d["statusCode"], bt::STATUS_ERROR);
    assert_eq!(d["errorCode"], bt::ERROR_NOT_IN_PROXIMITY);
    assert_eq!(d["requestCauseId"], "cause-broadcast");
    assert!(d.get("deviceName").is_none());

    pc.heard(PHONE, Some(4242));
    on_command(&pc, from_phone(command::BROADCAST, json!({}))).await;
    let (_, d) = last(&server, PHONE_URL);
    assert_eq!(d["statusCode"], bt::STATUS_OK);
    assert_eq!(d["deviceName"], bt::os_name());
    assert_eq!(d["salt"], json!([4242]), "the salt heard");
    assert_eq!(pc.state().salt, 4242);
    assert_eq!(pc.changes(), 0);
}

/// Answers the pairing prompt with `accept` once it's up.
async fn answer_prompt(pc: &FakePc, accept: bool) {
    for _ in 0..1000 {
        let tx = pc.state().prompt.take();
        if let Some(tx) = tx {
            let _ = tx.send(accept);
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("no pairing prompt");
}

/// A phone heard nearby pairs once the user says Connect: kept as
/// connected, with where its commands come from, and answered with the
/// salt; Cancel turns it down and keeps nothing.
#[tokio::test]
async fn a_phone_pairs_when_the_user_connects_it() {
    let (server, _c) = server();
    let pc = FakePc::new();
    pc.heard(PHONE, Some(7));
    let pair = from_phone(
        command::PAIR,
        json!({"deviceName": "Pixel", "clientType": "android", "clientVersion": "1.0"}),
    );

    tokio::join!(on_command(&pc, pair.clone()), answer_prompt(&pc, false));
    let (_, d) = last(&server, PHONE_URL);
    assert_eq!(d["accepted"], false);
    assert_eq!(d["errorCode"], bt::REJECTED_BY_USER);
    assert!(pc.state().devices.is_empty());
    assert_eq!(pc.changes(), 0);

    tokio::join!(on_command(&pc, pair), answer_prompt(&pc, true));
    let (_, d) = last(&server, PHONE_URL);
    assert_eq!(d["accepted"], true);
    assert_eq!(d["statusCode"], bt::STATUS_OK);
    assert_eq!(d["salt"], json!([7]));
    assert_eq!(
        *pc.prompts.lock().unwrap(),
        [
            Some("Pixel".to_string()),
            None,
            Some("Pixel".to_string()),
            None
        ],
        "asked, then the question taken away, each time"
    );
    let s = pc.state();
    assert_eq!(s.devices.len(), 1);
    assert_eq!(s.devices[0].device_name, "Pixel");
    assert_eq!(s.devices[0].connection_status, bt::STATUS_CONNECTED);
    assert_eq!(s.urls[PHONE], PHONE_URL);
    assert!(s.prompt.is_none());
    drop(s);
    assert_eq!(pc.changes(), 1);
}

/// A pairing isn't put to the user when the phone isn't near (and its
/// salt doesn't show it is), nor while another one waits; a salt last
/// heard from the phone shows it's near without a scan.
#[tokio::test]
async fn a_pairing_is_asked_only_for_a_near_phone_one_at_a_time() {
    let (server, _c) = server();
    let pc = FakePc::new();
    on_command(&pc, from_phone(command::PAIR, json!({"salt": [0]}))).await;
    let (_, d) = last(&server, PHONE_URL);
    assert_eq!(d["errorCode"], bt::ERROR_NOT_IN_PROXIMITY);
    assert!(pc.prompts.lock().unwrap().is_empty());

    // Another pairing is waiting for the user.
    pc.heard(PHONE, None);
    let (tx, _rx) = tokio::sync::oneshot::channel();
    pc.state().prompt = Some(tx);
    on_command(&pc, from_phone(command::PAIR, json!({}))).await;
    let (_, d) = last(&server, PHONE_URL);
    assert_eq!(d["errorCode"], "Pairing request already pending");
    assert!(pc.prompts.lock().unwrap().is_empty());
    assert!(pc.state().prompt.is_some(), "the waiting one stays");

    // Not heard, but it sends the salt last heard from it.
    pc.state().prompt = None;
    pc.gone(PHONE);
    pc.state().salt = 4242;
    tokio::join!(
        on_command(&pc, from_phone(command::PAIR, json!({"salt": [4242]}))),
        answer_prompt(&pc, true)
    );
    assert_eq!(last(&server, PHONE_URL).1["accepted"], true);
    assert_eq!(pc.state().devices.len(), 1);
}

/// A paired phone's own unpair forgets it; autopair reconnects it when
/// it's heard; locked and unlocked set its status. An unpaired phone's are
/// refused.
#[tokio::test]
async fn a_paired_phones_commands_set_its_status() {
    let (server, _c) = server();
    let pc = FakePc::new();
    pc.paired(PHONE, bt::STATUS_PAIRED_NOT_CONNECTED, PHONE_URL);
    pc.state().misses.insert(PHONE.into(), 1);

    // Not heard: autopair refused, the status kept.
    on_command(&pc, from_phone(command::AUTOPAIR, json!({}))).await;
    assert_eq!(
        last(&server, PHONE_URL).1["errorCode"],
        bt::ERROR_NOT_IN_PROXIMITY
    );
    assert_eq!(pc.status(PHONE), Some(bt::STATUS_PAIRED_NOT_CONNECTED));

    pc.heard(PHONE, None);
    on_command(&pc, from_phone(command::AUTOPAIR, json!({}))).await;
    assert_eq!(last(&server, PHONE_URL).1["statusCode"], bt::STATUS_OK);
    assert_eq!(pc.status(PHONE), Some(bt::STATUS_CONNECTED));
    assert!(pc.state().misses.is_empty(), "its misses cleared");
    assert_eq!(pc.changes(), 1);

    on_command(&pc, from_phone(command::LOCKED, json!({}))).await;
    assert_eq!(pc.status(PHONE), Some(bt::STATUS_LOCKED));
    on_command(&pc, from_phone(command::UNLOCKED, json!({}))).await;
    assert_eq!(pc.status(PHONE), Some(bt::STATUS_CONNECTED));
    assert_eq!(last(&server, PHONE_URL).1["statusCode"], bt::STATUS_OK);
    assert_eq!(pc.changes(), 3);
    // The same status again: answered, nothing to keep.
    on_command(&pc, from_phone(command::UNLOCKED, json!({}))).await;
    assert_eq!(pc.changes(), 3);

    on_command(&pc, from_phone(command::UNPAIR, json!({}))).await;
    assert_eq!(last(&server, PHONE_URL).1["statusCode"], bt::STATUS_OK);
    assert!(pc.state().devices.is_empty());
    assert_eq!(pc.changes(), 4);

    // Now unknown: each refused, nothing changed.
    for c in [command::UNPAIR, command::LOCKED, command::AUTOPAIR] {
        on_command(&pc, from_phone(c, json!({}))).await;
        assert_eq!(
            last(&server, PHONE_URL).1["statusCode"],
            bt::STATUS_ERROR,
            "{c}"
        );
    }
    on_command(&pc, from_phone("dance", json!({}))).await;
    assert_eq!(last(&server, PHONE_URL).1["errorCode"], "INVALID_COMMAND");
    assert_eq!(pc.changes(), 4);
}

/// A phone moves its own pairing to its new endpoint id (from the old id,
/// or from the new one when it's heard nearby), never onto another paired
/// phone.
#[tokio::test]
async fn a_phone_moves_its_own_pairing() {
    let (server, _c) = server();
    let pc = FakePc::new();
    pc.paired(PHONE, bt::STATUS_CONNECTED, PHONE_URL);
    pc.paired("phone-2", bt::STATUS_CONNECTED, OTHER_URL);
    let update = |prev: &str, new_id: &str| {
        from_phone(
            command::UPDATE_ENDPOINT,
            json!({"previousEndpointId": prev, "newEndpointId": new_id,
                   "newEndpointDetails": {"deviceName": "Pixel 9"}}),
        )
    };
    let ids = |pc: &FakePc| {
        pc.state()
            .devices
            .iter()
            .map(|d| d.end_point_id.clone())
            .collect::<Vec<_>>()
    };

    // Onto another paired phone's id: refused.
    on_command(&pc, update(PHONE, "phone-2")).await;
    assert_eq!(last(&server, PHONE_URL).1["statusCode"], bt::STATUS_ERROR);
    assert_eq!(ids(&pc), [PHONE, "phone-2"]);

    on_command(&pc, update(PHONE, "phone-1b")).await;
    assert_eq!(last(&server, PHONE_URL).1["statusCode"], bt::STATUS_OK);
    assert_eq!(ids(&pc), ["phone-1b", "phone-2"]);
    assert_eq!(pc.state().devices[0].device_name, "Pixel 9");
    assert_eq!(pc.changes(), 1);

    // From the new id (the sender), moving phone-1b to it: only once it's
    // heard nearby.
    let mut m = update("phone-1b", PHONE);
    m.registration_id = PHONE.into();
    on_command(&pc, m.clone()).await;
    assert_eq!(ids(&pc), ["phone-1b", "phone-2"]);
    pc.heard(PHONE, None);
    on_command(&pc, m).await;
    assert_eq!(ids(&pc), [PHONE, "phone-2"]);
    assert_eq!(pc.changes(), 2);
}

/// Answers the next command waiting for a response with `answer`.
async fn answer_waiting(pc: &FakePc, answer: serde_json::Value) {
    for _ in 0..1000 {
        let tx = {
            let mut s = pc.state();
            let k = s.waiting.keys().next().cloned();
            k.and_then(|k| s.waiting.remove(&k))
        };
        if let Some(tx) = tx {
            let _ = tx.send(answer);
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("nothing waits for a response");
}

/// The keep-alive round: a connected phone near that answers stays
/// connected; two misses lock it (Locked once it has the lock, else paired
/// and not connected); a disconnected phone heard again reconnects
/// (keepalive, unlock); one that says it no longer knows this PC is
/// forgotten.
#[tokio::test]
async fn the_keep_alive_round_follows_the_phones() {
    let (server, _c) = server();
    let ok = json!({"statusCode": 200});
    let pc = FakePc::new();
    pc.paired(PHONE, bt::STATUS_CONNECTED, PHONE_URL);
    pc.heard(PHONE, None);
    tokio::join!(keep_alive_round(&pc), answer_waiting(&pc, ok.clone()));
    let (name, d) = last(&server, PHONE_URL);
    assert_eq!(name, command::KEEP_ALIVE);
    assert_eq!(d["targetEndpointId"], PHONE);
    assert_eq!(d["companionResponseRequired"], true);
    assert_eq!(pc.status(PHONE), Some(bt::STATUS_CONNECTED));

    // Not heard twice: locked.
    pc.gone(PHONE);
    keep_alive_round(&pc).await;
    assert_eq!(pc.status(PHONE), Some(bt::STATUS_CONNECTED), "one miss");
    let before = sent(&server, PHONE_URL).len();
    keep_alive_round(&pc).await;
    let s = sent(&server, PHONE_URL);
    assert_eq!(s.len(), before + 1);
    assert_eq!(s[before].0, command::LOCK);
    assert_eq!(pc.status(PHONE), Some(bt::STATUS_LOCKED));

    // Heard again and answering: reconnected.
    pc.heard(PHONE, None);
    let both = async {
        answer_waiting(&pc, ok.clone()).await;
        answer_waiting(&pc, ok.clone()).await;
    };
    tokio::join!(keep_alive_round(&pc), both);
    let s = sent(&server, PHONE_URL);
    assert_eq!(s[s.len() - 2].0, command::KEEP_ALIVE);
    assert_eq!(s[s.len() - 1].0, command::UNLOCK);
    assert_eq!(pc.status(PHONE), Some(bt::STATUS_CONNECTED));

    // A phone that can't be reached when it's lost: not connected.
    let gone =
        "https://pub-ent-uswe-02-t.trouter.teams.microsoft.com/v4/f/gone/bettertogether/send";
    server.json("POST", gone, 404, json!({}));
    pc.state().urls.insert(PHONE.into(), gone.into());
    pc.gone(PHONE);
    keep_alive_round(&pc).await;
    keep_alive_round(&pc).await;
    assert_eq!(pc.status(PHONE), Some(bt::STATUS_PAIRED_NOT_CONNECTED));

    // It no longer knows this PC: forgotten.
    pc.state().urls.insert(PHONE.into(), PHONE_URL.into());
    pc.heard(PHONE, None);
    let changes = pc.changes();
    tokio::join!(
        keep_alive_round(&pc),
        answer_waiting(&pc, json!({"statusCode": 400, "errorCode": "NotPaired"}))
    );
    assert!(pc.state().devices.is_empty());
    assert_eq!(pc.changes(), changes + 1);
}

/// Manage devices' Disconnect forgets a paired phone and tells it; an
/// unknown one does nothing. A phone found only at the registrar is sent
/// to there; one that's nowhere, or refuses, isn't.
#[tokio::test]
async fn disconnect_forgets_and_tells_the_phone() {
    let (server, _c) = server();
    server.json(
        "GET",
        bt::REGISTRAR_URL,
        200,
        json!({"registrations": [{"registrationId": "phone-r", "clientDescription": {},
                                  "transports": {"TROUTER": [{"path": OTHER_URL, "context": "BetterTogether"}]}}]}),
    );
    let pc = FakePc::new();
    pc.paired(PHONE, bt::STATUS_CONNECTED, PHONE_URL);
    pc.state().salt = 99;
    assert!(disconnect(&pc, "unknown").is_none());
    assert_eq!(pc.changes(), 0);
    let salt = disconnect(&pc, PHONE).expect("paired");
    assert_eq!(salt, json!({"salt": [99]}));
    assert!(pc.state().devices.is_empty());
    assert_eq!(pc.changes(), 1);
    // (Where it was reached is still known.)
    tell_unpaired(&pc, PHONE, salt).await;
    let (name, d) = last(&server, PHONE_URL);
    assert_eq!(name, command::UNPAIR);
    assert_eq!(d["salt"], json!([99]));
    assert_eq!(d["companionResponseRequired"], false);

    // Found at the registrar.
    assert_eq!(
        send(&pc, "phone-r", command::LOCK, json!({}), None).await,
        Ok(json!({}))
    );
    assert_eq!(last(&server, OTHER_URL).0, command::LOCK);
    assert_eq!(pc.state().urls["phone-r"], OTHER_URL);
    // Nowhere.
    assert_eq!(
        send(&pc, "phone-x", command::LOCK, json!({}), None).await,
        Err("the phone isn't reachable".to_string())
    );
    // Refused: no response awaited any more.
    let refused =
        "https://pub-ent-uswe-02-t.trouter.teams.microsoft.com/v4/f/no/bettertogether/send";
    server.json("POST", refused, 500, json!({}));
    pc.state().urls.insert("phone-n".into(), refused.into());
    let r = send(
        &pc,
        "phone-n",
        command::KEEP_ALIVE,
        json!({}),
        Some(Duration::from_secs(60)),
    )
    .await;
    assert!(r.is_err_and(|e| e.starts_with("500")));
    assert!(pc.state().waiting.is_empty());
    // Without this PC's endpoint: nothing goes.
    let offline = FakePc {
        endpoint: None,
        ..FakePc::new()
    };
    offline.state().urls.insert(PHONE.into(), PHONE_URL.into());
    let before = sent(&server, PHONE_URL).len();
    assert_eq!(
        send(&offline, PHONE, command::LOCK, json!({}), None).await,
        Err("not connected".to_string())
    );
    respond(
        &offline,
        &from_phone(command::LOCKED, json!({})),
        true,
        json!({}),
    )
    .await;
    assert_eq!(sent(&server, PHONE_URL).len(), before);
}
