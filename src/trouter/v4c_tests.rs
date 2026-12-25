// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The `v4/c` pieces as Teams' Trouter client (2026.42.01.1) writes them.
//! Every connection parameter here is made up: none comes from a capture.

use super::*;
use serde_json::json;

const GO: &str = "go.trouter.teams.microsoft.com";

fn params(se: Value) -> Map<String, Value> {
    json!({"sr": "synthetic-sr", "se": se, "sig": "synthetic-sig", "extra": 1})
        .as_object()
        .unwrap()
        .clone()
}

fn saved(se: Value) -> Saved {
    Saved {
        service_url: service_url(GO),
        epid: "ep-1".into(),
        reconnect_url: Some("wss://pub-ent-test-t.trouter.teams.microsoft.com:443/v4/c".into()),
        connectparams: params(se),
    }
}

/// Teams' client info, its fields in Teams' order.
#[test]
fn the_client_info_is_teams_own() {
    assert_eq!(
        tc(),
        r#"{"cv":"2026.42.01.1","ua":"TeamsCDL","hr":"","v":"49/1.0.0"}"#
    );
}

/// The check: the go host's root with check, cor_id, epid and tc (as
/// `encodeURIComponent` writes them), no other parameter.
#[test]
fn the_check_url_is_teams_own() {
    let u = check_url(GO, "ep-1", "cor-1", 1_797_064_223_839);
    assert_eq!(
        u,
        "https://go.trouter.teams.microsoft.com/?check=1797064223839&cor_id=cor-1&epid=ep-1\
         &tc=%7B%22cv%22%3A%222026.42.01.1%22%2C%22ua%22%3A%22TeamsCDL%22%2C%22hr%22%3A%22%22%2C%22v%22%3A%2249%2F1.0.0%22%7D"
    );
}

/// The socket's address: Teams' parameters in Teams' order, `tc` as
/// `encodeURI` writes it (`:`, `,` and `/` stay), an empty `ccid` at first.
#[test]
fn the_socket_url_is_teams_own() {
    let u = ws_url(&service_url(GO), "ep-1", "", "cor-1", "1797064223839_0");
    assert_eq!(
        u,
        "wss://go.trouter.teams.microsoft.com/v4/c?tc=%7B%22cv%22:%222026.42.01.1%22,%22ua%22:%22TeamsCDL%22,%22hr%22:%22%22,%22v%22:%2249/1.0.0%22%7D\
         &timeout=40&epid=ep-1&ccid=&cor_id=cor-1&con_num=1797064223839_0"
    );
    // Nothing of the socket.io path.
    for gone in ["auth=", "v=v4", "sig=", "socket.io"] {
        assert!(!u.contains(gone), "{gone} in {u}");
    }
}

/// Socket addresses are normalised as Teams does.
#[test]
fn socket_addresses_are_normalised_to_v4c() {
    assert_eq!(
        normalise("https://go.trouter.teams.microsoft.com/v4/a").as_deref(),
        Some("wss://go.trouter.teams.microsoft.com/v4/c")
    );
    assert_eq!(
        normalise("wss://pub-ent-x-t.trouter.teams.microsoft.com:443/v4/c").as_deref(),
        Some("wss://pub-ent-x-t.trouter.teams.microsoft.com/v4/c")
    );
    assert_eq!(
        normalise("https://pub-ent-x-t.trouter.teams.microsoft.com:443/").as_deref(),
        Some("wss://pub-ent-x-t.trouter.teams.microsoft.com/v4/c")
    );
    assert_eq!(
        normalise("wss://h.trouter.teams.microsoft.com:8443/v4/c?x=1").as_deref(),
        Some("wss://h.trouter.teams.microsoft.com:8443/v4/c")
    );
    assert_eq!(normalise("http://h.example/v4/c"), None);
    assert_eq!(normalise("not a url"), None);
}

/// Saved parameters are used only for their own service and while they
/// have more than an hour left (in seconds or milliseconds).
#[test]
fn saved_parameters_are_used_while_they_last() {
    let now = 1_800_000_000_000i64;
    let later_ms = now + 2 * 3_600_000;
    assert!(saved(json!(later_ms.to_string())).usable(GO, "ep-1", now));
    assert!(saved(json!(later_ms / 1000)).usable(GO, "ep-1", now));
    assert!(!saved(json!((now + 1_800_000).to_string())).usable(GO, "ep-1", now));
    assert!(!saved(json!(now / 1000)).usable(GO, "ep-1", now));
    // No expiry: usable.
    let mut s = saved(json!(null));
    s.connectparams.remove("se");
    assert!(s.usable(GO, "ep-1", now));
    // Another service's (a personal account's go host): not here.
    assert!(!saved(json!(later_ms)).usable("go.trouter.skype.com", "ep-1", now));
    assert!(!saved(json!(later_ms)).usable(GO, "ep-2", now));
}

/// `user.authenticate`: the Skype token and Teams' headers, and the saved
/// parameters as they came (not where they came from); none at first.
#[test]
fn the_authentication_carries_the_token_and_the_saved_parameters() {
    let first = authenticate_frame("tok", None);
    let (head, body) = first.split_at(4);
    assert_eq!(head, "5:::");
    let v: Value = serde_json::from_str(body).unwrap();
    assert_eq!(v["name"], "user.authenticate");
    assert_eq!(v["args"][0]["headers"]["X-Skypetoken"], "tok");
    assert_eq!(v["args"][0]["headers"]["X-MS-Migration"], "True");
    assert_eq!(v["args"][0]["headers"]["X-Ms-Test-User"], "False");
    assert!(v["args"][0].get("connectparams").is_none());

    let s = saved(json!("1"));
    let again = authenticate_frame("tok", Some(&s));
    let v: Value = serde_json::from_str(&again[4..]).unwrap();
    assert_eq!(
        v["args"][0]["connectparams"],
        Value::Object(s.connectparams)
    );
    assert!(!again.contains("reconnectUrl") && !again.contains("serviceUrl"));
}

/// The server's frames: `trouter.connected` (its ttl a number or a
/// string), other events, a disconnect's reason; anything else is none.
#[test]
fn the_servers_frames_are_read() {
    let c = connected(
        r#"5:::{"name":"trouter.connected","args":[{"id":"i","ccid":"cc-1","surl":"https://pub-ent-test-f.trouter.teams.microsoft.com:3443/v4/f/x/","ttl":"3600","reconnectUrl":"wss://pub-ent-test-t.trouter.teams.microsoft.com:443/v4/c","connectparams":{"se":"1","sig":"s"}}]}"#,
    )
    .unwrap();
    assert_eq!(c.ccid.as_deref(), Some("cc-1"));
    assert_eq!(c.ttl, 3600);
    assert!(c.surl.ends_with("/v4/f/x/"));
    assert_eq!(c.connectparams.unwrap()["sig"], "s");
    let c =
        connected(r#"5:3+::{"name":"trouter.connected","args":[{"surl":"https://s/","ttl":60}]}"#)
            .unwrap();
    assert_eq!((c.ttl, c.ccid, c.reconnect_url), (60, None, None));
    assert!(connected(r#"5:::{"name":"trouter.message_loss","args":[{}]}"#).is_none());
    assert!(connected(r#"5:::{"name":"trouter.connected","args":[{"ttl":60}]}"#).is_none());
    assert!(connected("1::").is_none());

    let (name, arg) =
        event(r#"5:::{"name":"trouter.reconnect","args":[{"target":"self"}]}"#).unwrap();
    assert_eq!(
        (name.as_str(), arg["target"].as_str()),
        ("trouter.reconnect", Some("self"))
    );
    assert!(event("5:::not json").is_none());
    assert!(event("3:::{}").is_none());

    assert_eq!(
        disconnect_reason(r#"0::{"reason":"dup","claims":"","details":""}"#).as_deref(),
        Some("dup")
    );
    assert_eq!(disconnect_reason("0::"), None);
    assert_eq!(disconnect_reason("2::"), None);
    assert_eq!(ping_frame(7), r#"5:7+::{"name":"ping"}"#);
}

fn fresh() -> Attempts {
    let mut a = Attempts::new();
    a.saved = Some(None);
    a
}

/// The fourth failed check in a row falls back to socket.io (that attempt
/// only); a connection gives the counts a fresh start.
#[test]
fn the_fourth_failed_check_falls_back() {
    let mut a = fresh();
    assert_eq!(
        (0..8).map(|_| a.check_failed()).collect::<Vec<_>>(),
        [false, false, false, true, false, false, false, true]
    );
    a.check_failed();
    a.connected(
        GO,
        "ep-1",
        &connected(r#"5:::{"name":"trouter.connected","args":[{"surl":"https://s/","ttl":60}]}"#)
            .unwrap(),
    );
    assert_eq!(
        (0..4).map(|_| a.check_failed()).collect::<Vec<_>>(),
        [false, false, false, true]
    );
}

/// A socket that fails while connecting sends the next attempt to
/// socket.io once; three such in a row drop the saved parameters.
#[test]
fn a_failed_connect_falls_back_once_and_three_drop_the_parameters() {
    let _wire = WireGuard::v4c();
    let mut a = fresh();
    a.saved = Some(Some(saved(json!(null))));
    assert_eq!(a.wire(), Wire::V4c);
    a.connect_failed();
    assert_eq!(a.wire(), Wire::SocketIo);
    assert_eq!(a.wire(), Wire::V4c);
    a.connect_failed();
    assert!(a.saved.as_ref().unwrap().is_some());
    a.connect_failed();
    assert_eq!(a.saved, Some(None));
}

/// `trouter.connected` keeps its parameters (for its go host) and its ccid.
#[test]
fn a_connection_keeps_its_parameters_and_ccid() {
    let mut a = fresh();
    let c = connected(
        r#"5:::{"name":"trouter.connected","args":[{"ccid":"cc-2","surl":"https://s/","ttl":60,"reconnectUrl":"wss://r.trouter.teams.microsoft.com/v4/c","connectparams":{"sig":"x"}}]}"#,
    )
    .unwrap();
    a.connected(GO, "ep-1", &c);
    assert_eq!(a.ccid, "cc-2");
    let kept = a.saved(GO, "ep-1").unwrap();
    assert_eq!(kept.epid, "ep-1");
    assert_eq!(kept.service_url, service_url(GO));
    assert_eq!(
        kept.reconnect_url.as_deref(),
        Some("wss://r.trouter.teams.microsoft.com/v4/c")
    );
    assert_eq!(kept.connectparams["sig"], "x");
    // Not another go host's.
    assert!(a.saved("go.trouter.skype.com", "ep-1").is_none());
    assert!(a.saved(GO, "ep-1").is_none(), "dropped once found unusable");
}

/// The test harness's request (a file that's there) makes a connect forget
/// the saved parameters once, and the request is used up; no file, or no
/// request, keeps them.
#[cfg(feature = "dev-hooks")]
#[test]
fn the_harness_request_forgets_the_saved_parameters_once() {
    let trigger = std::env::temp_dir().join(format!(
        "ost-v4c-forget-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let mut a = fresh();
    a.saved = Some(Some(saved(json!(null))));
    forget_saved_on_request(&mut a, None);
    forget_saved_on_request(&mut a, Some(&trigger));
    assert!(a.saved.as_ref().unwrap().is_some(), "not asked: kept");
    std::fs::write(&trigger, b"").unwrap();
    forget_saved_on_request(&mut a, Some(&trigger));
    assert_eq!(a.saved, Some(None));
    assert!(!trigger.exists(), "the request is used up");
    a.saved = Some(Some(saved(json!(null))));
    forget_saved_on_request(&mut a, Some(&trigger));
    assert!(a.saved.as_ref().unwrap().is_some(), "asked once only");
}

/// Two "dup" disconnects within 10 s drop the saved parameters; one, or
/// another reason, doesn't.
#[test]
fn two_dup_disconnects_drop_the_parameters() {
    let mut a = fresh();
    a.saved = Some(Some(saved(json!(null))));
    a.disconnected("unauthorized");
    a.disconnected("dup");
    assert!(a.saved.as_ref().unwrap().is_some());
    a.disconnected("dup");
    assert_eq!(a.saved, Some(None));
}

/// `OST_TROUTER_SOCKETIO=1` (here: this thread's switch) keeps the chat
/// socket on socket.io.
#[test]
fn the_socketio_path_can_be_asked_for() {
    let mut a = fresh();
    let _wire = WireGuard::socketio();
    assert_eq!(a.wire(), Wire::SocketIo);
}

/// Sets this thread's wire for a test, back to socket.io after.
struct WireGuard;
impl WireGuard {
    fn v4c() -> Self {
        test_wire::V4C.with(|c| c.set(true));
        Self
    }
    fn socketio() -> Self {
        test_wire::V4C.with(|c| c.set(false));
        Self
    }
}
impl Drop for WireGuard {
    fn drop(&mut self) {
        test_wire::V4C.with(|c| c.set(false));
    }
}

/// Saved parameters are kept owner-only and read back whole; an unreadable
/// file is none.
#[test]
fn saved_parameters_are_kept_owner_only() {
    let dir = std::env::temp_dir().join(format!(
        "ost-v4c-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let path = dir.join(cache_file_name("ep-1"));
    let s = saved(json!("1"));
    save(&path, &s);
    assert_eq!(load(&path), Some(s));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    std::fs::write(&path, "not json").unwrap();
    assert_eq!(load(&path), None);
    remove(&path);
    remove(&path);
    assert!(!path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Each endpoint id keeps its own file, named from the id's letters,
/// digits and dashes only.
#[test]
fn each_endpoint_keeps_its_own_file() {
    assert_eq!(
        cache_file_name("1c9f8d5b-2e3f-4a4c-8b7d-6e5f4a3b2c1d"),
        "chat-trouter-connection-1c9f8d5b-2e3f-4a4c-8b7d-6e5f4a3b2c1d"
    );
    assert_eq!(cache_file_name("../a/b c"), "chat-trouter-connection-abc");
    assert_ne!(cache_file_name("ep-1"), cache_file_name("ep-2"));
}
