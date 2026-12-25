// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A watched call's roster and leaving it, against the local HTTPS test
//! server.

use super::*;
use crate::test_support::MockServer;
use serde_json::json;

const LEAVE: &str = "https://api.flightproxy.teams.microsoft.com/api/v2/ep/conv/1/leave";

fn params() -> OwnedParams {
    OwnedParams {
        ic3_token: "test-ic3".into(),
        trouter_surl: "https://trouter.teams.microsoft.com/v4/f/abc/".into(),
        caller_mri: "8:orgid:ME".into(),
        caller_display_name: "Test User".into(),
        endpoint_id: "ep-1".into(),
        participant_id: "pid-1".into(),
        thread_id: "19:chat@thread.v2".into(),
        chain_id: "chain-1".into(),
        message_id: "msg-1".into(),
        caller_oid: "me".into(),
        tenant_id: "ten".into(),
    }
}

fn person(name: &str) -> serde_json::Value {
    json!({ "details": { "displayName": name }, "state": "active",
            "endpoints": { "e": { "call": { "mediaStreams": [] } } } })
}

/// A watched call with the subscription's roster: us, Ada and Bob.
fn watched(tag: Option<&str>, leave: Option<&str>) -> LiveRoster {
    let response = json!({ "roster": { "participants": {
        "8:orgid:me": person("Test User"),
        "8:orgid:ada": person("Ada"),
        "8:orgid:bob": person("Bob"),
    } } });
    LiveRoster {
        thread_id: "19:chat@thread.v2".into(),
        lobby_thread: None,
        roster: roster::joined(&response.to_string()),
        leave_url: leave.map(str::to_string),
        params: params(),
        http: crate::auth::token_hosts::http_client(),
        tag: tag.map(str::to_string),
    }
}

fn names(r: &LiveRoster) -> Vec<String> {
    let mut n: Vec<String> = r.others().map(|p| p.name.clone()).collect();
    n.sort();
    n
}

#[test]
fn the_live_roster_follows_its_own_updates_and_leaves_us_out() {
    let _server = MockServer::start();
    let mut r = watched(None, None);
    assert_eq!(names(&r), ["Ada", "Bob"]);
    // Bob leaves; Cy joins.
    let update = json!({
        "callAgentPath": "subscription/rosterUpdate/",
        "body": { "participants": {
            "8:orgid:bob": { "details": { "displayName": "Bob" }, "state": "inactive" },
            "8:orgid:cy": person("Cy"),
        } }
    })
    .to_string();
    assert!(r.apply(&update));
    assert_eq!(names(&r), ["Ada", "Cy"]);
    // Another call's update (tagged), a joined call's roster, or noise.
    let tagged = update.replace("\"callAgentPath\"", "\"callTag\":\"x1\",\"callAgentPath\"");
    assert!(!r.owns(&tagged));
    assert!(!r.apply(&tagged));
    assert!(!r.apply(&update.replace("subscription/rosterUpdate", "conversation/rosterUpdate")));
    assert!(!r.apply("not json"));
}

#[test]
fn a_tagged_watch_takes_only_its_own_events() {
    let _server = MockServer::start();
    let mut r = watched(Some("t7"), None);
    let update = json!({
        "callTag": "t7",
        "callAgentPath": "subscription/rosterUpdate/",
        "body": { "participants": { "8:orgid:dee": person("Dee") } }
    })
    .to_string();
    assert!(r.owns(&update));
    assert!(r.apply(&update));
    assert_eq!(names(&r), ["Ada", "Bob", "Dee"]);
    assert!(!r.owns(&update.replace("t7", "t8")));
    assert!(!r.owns(r#"{"callAgentPath":"subscription/rosterUpdate/"}"#));
}

#[tokio::test]
async fn leaving_posts_to_the_conversations_leave_link() {
    let server = MockServer::start();
    server.sign_in();
    server.json("POST", LEAVE, 200, json!({}));
    watched(None, Some(LEAVE)).leave().await;
    let sent = server.requests_to(LEAVE);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].header("authorization"), Some("Bearer test-ic3"));
    assert_eq!(
        sent[0].header("x-microsoft-skype-chain-id"),
        Some("chain-1")
    );
    let body = sent[0].json();
    assert_eq!(body["participants"]["from"]["id"], "8:orgid:ME");
    assert_eq!(body["participants"]["from"]["participantId"], "pid-1");
    assert_eq!(body["callTransactionEnd"]["code"], 0);
    // A failed leave is only logged; no link, nothing sent.
    server.json("POST", LEAVE, 500, json!({}));
    watched(None, Some(LEAVE)).leave().await;
    watched(None, None).leave().await;
    assert_eq!(server.requests_to(LEAVE).len(), 2);
}

#[tokio::test]
async fn only_a_teams_conversation_is_watched() {
    let server = MockServer::start();
    server.sign_in();
    let e = LiveRoster::subscribe("19:c@thread.v2", "https://evil.example/conv", "c")
        .await
        .err()
        .unwrap();
    assert_eq!(e.to_string(), "Not a Teams conversation link");
    assert!(server.requests().is_empty());
}

#[test]
fn the_leave_link_is_a_teams_service_one() {
    assert_eq!(
        leave_link(&json!({ "links": { "leave": LEAVE } }).to_string()).as_deref(),
        Some(LEAVE)
    );
    assert_eq!(
        leave_link(&json!({ "conversationResponse": { "links": { "leave": LEAVE } } }).to_string())
            .as_deref(),
        Some(LEAVE)
    );
    assert_eq!(
        leave_link(&json!({ "links": { "leave": "https://evil.example/leave" } }).to_string()),
        None
    );
    assert_eq!(leave_link("{}"), None);
    assert_eq!(leave_link("nope"), None);
}

const CONV: &str = "https://api.flightproxy.teams.microsoft.com/api/v2/ep/conv/1";
const SURL: &str = "https://trouter.teams.microsoft.com/v4/f/abc/";

/// This thread's Trouter endpoint while it lives.
struct Endpoint;

impl Endpoint {
    fn set() -> Self {
        crate::trouter::test_endpoint::set(Some((SURL.into(), "ep-9".into())));
        Self
    }
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        crate::trouter::test_endpoint::set(None);
    }
}

fn me_mri() -> String {
    format!("8:orgid:{}", crate::test_support::ME_OID)
}

fn subscription() -> serde_json::Value {
    let mut gone = person("Gone");
    gone["state"] = "inactive".into();
    let mut participants = serde_json::Map::new();
    participants.insert(me_mri(), person("Test User"));
    participants.insert("8:orgid:ada".into(), person("Ada"));
    participants.insert("8:orgid:gone".into(), gone);
    json!({
        "roster": { "participants": participants },
        "activeModalities": { "groupChat": { "lobbyThreadId": "19:lobby@thread.v2" } },
        "links": { "leave": LEAVE },
    })
}

#[tokio::test]
async fn subscribing_takes_the_roster_lobby_and_leave_link_from_the_answer() {
    let server = MockServer::start();
    server.sign_in();
    let _ep = Endpoint::set();
    server.json("POST", CONV, 200, subscription());
    let r = LiveRoster::subscribe("19:chat@thread.v2", CONV, "call-1")
        .await
        .unwrap();
    let sent = &server.requests_to(CONV)[0];
    assert_eq!(sent.header("authorization"), Some("Bearer test-ic3"));
    assert_eq!(sent.header("x-microsoft-skype-chain-id"), Some("call-1"));
    let body = sent.json();
    assert_eq!(body["groupChat"]["threadId"], "19:chat@thread.v2");
    assert_eq!(body["participants"]["from"]["id"], me_mri());
    assert_eq!(body["participants"]["from"]["displayName"], "Test User");
    assert_eq!(body["participants"]["from"]["endpointId"], "ep-9");
    assert_eq!(
        body["conversationRequest"]["roster"]["rosterUpdate"],
        signaling::trouter_callback(SURL, "ep-9", "subscription/rosterUpdate/")
    );
    assert_eq!(r.thread_id, "19:chat@thread.v2");
    assert_eq!(r.lobby_thread.as_deref(), Some("19:lobby@thread.v2"));
    assert_eq!(r.leave_url.as_deref(), Some(LEAVE));
    // Only who is still there; us left out of the others.
    assert_eq!(r.roster.len(), 2);
    assert_eq!(names(&r), ["Ada"]);
    // Untagged: a tagged event is another watch's.
    assert!(r.owns(r#"{"callAgentPath":"subscription/rosterUpdate/"}"#));
    server.json("POST", LEAVE, 200, json!({}));
    r.leave().await;
    assert_eq!(
        server.requests_to(LEAVE)[0].header("x-microsoft-skype-chain-id"),
        Some("call-1")
    );
}

#[tokio::test]
async fn a_tagged_subscription_names_its_tag_in_every_callback() {
    let server = MockServer::start();
    server.sign_in();
    let _ep = Endpoint::set();
    let mut answer = subscription();
    let lobby = answer["activeModalities"].take();
    answer["conversationResponse"] = json!({ "activeModalities": lobby });
    server.json("POST", CONV, 200, answer);
    let r = LiveRoster::subscribe_tagged("19:chat@thread.v2", CONV, "")
        .await
        .unwrap();
    let tag = r.tag.clone().unwrap();
    let sent = &server.requests_to(CONV)[0];
    let body = sent.json();
    let cb = body["conversationRequest"]["links"]["conversationEnd"]
        .as_str()
        .unwrap();
    assert!(
        cb.starts_with(&format!("{}/x{tag}/callAgent/", SURL.trim_end_matches('/'))),
        "{cb}"
    );
    // No call id: a chain id of its own.
    let chain = sent.header("x-microsoft-skype-chain-id").unwrap();
    assert!(uuid::Uuid::parse_str(chain).is_ok(), "{chain}");
    assert_eq!(r.lobby_thread.as_deref(), Some("19:lobby@thread.v2"));
    assert!(r.owns(&format!(r#"{{"callTag":"{tag}"}}"#)));
}

/// A call is watched once the push channel is there, waited for when it
/// hasn't connected yet (TASK-0803): none in time is no watch, and nothing
/// sent. The watch then needs the service's yes.
#[tokio::test]
async fn subscribing_waits_for_the_push_channel_and_needs_a_yes() {
    let server = MockServer::start();
    server.sign_in();
    // (None on this thread, whatever another test published meanwhile.)
    crate::trouter::test_endpoint::set(None);
    crate::trouter::test_endpoint::set_wait(Some(std::time::Duration::from_millis(50)));
    let e = LiveRoster::subscribe("19:c@thread.v2", CONV, "c")
        .await
        .err()
        .unwrap();
    crate::trouter::test_endpoint::set_wait(None);
    assert_eq!(e.to_string(), "Push channel didn't connect in time");
    assert!(server.requests_to(CONV).is_empty());
    let _ep = Endpoint::set();
    server.json("POST", CONV, 403, json!({ "error": "no" }));
    let e = LiveRoster::subscribe("19:c@thread.v2", CONV, "c")
        .await
        .err()
        .unwrap();
    assert!(e.to_string().contains("403"), "{e}");
}

/// A chat's call watched before the push channel has connected (OST just
/// started) is watched once it connects (TASK-0803).
#[tokio::test]
async fn a_call_watched_before_the_push_channel_connects_is_watched_once_it_does() {
    let server = MockServer::start();
    server.sign_in();
    server.json("POST", CONV, 200, subscription());
    let connects = tokio::spawn(async {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        Endpoint::set()
    });
    let started = std::time::Instant::now();
    let r = LiveRoster::subscribe("19:chat@thread.v2", CONV, "call-1")
        .await
        .unwrap();
    let _ep = connects.await.unwrap();
    assert!(started.elapsed() >= std::time::Duration::from_millis(100));
    let body = server.requests_to(CONV)[0].json();
    assert_eq!(body["participants"]["from"]["endpointId"], "ep-9");
    assert_eq!(names(&r), ["Ada"]);
}
