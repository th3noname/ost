// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The send pipeline against the local test server (src/test_support.rs):
//! the POST and its retries, replays, Retry and the queue's states.

use super::*;
use crate::test_support::{ME_OID, MockServer, Reply};
use serde_json::json;

const CHAT: &str = "https://amer.ng.msg.teams.microsoft.com";

fn me() -> String {
    format!("8:orgid:{ME_OID}")
}

fn outgoing(conv: &str, cmid: &str) -> Outgoing {
    Outgoing {
        conversation_id: conv.into(),
        client_message_id: cmid.into(),
        content: "<p>hi</p>".into(),
        display_name: "Test User".into(),
        sender_mri: me(),
        compose_time: "2026-01-01T00:00:00.000Z".into(),
        arrival_ms: now_ms(),
        created_ms: now_ms(),
        state: SendState::Sending,
        pipeline_status: None,
        failures: 0,
        queued: true,
        server_id: None,
        quote: None,
        importance: String::new(),
        mentions: String::new(),
        subject: String::new(),
        title: String::new(),
        banner_theme: None,
        banner_image: None,
        shared_in_main: false,
        threads_layout: false,
        ams_references: Vec::new(),
        blur_hash: Vec::new(),
        url_preview: None,
        url_preview_on_send: false,
        app_card: None,
        bot_message_back: false,
        loop_component: None,
        reply_permission: String::new(),
        cross_post_channels: Vec::new(),
        in_channel: false,
        local_files: Vec::new(),
    }
}

fn messages_url(conv: &str) -> String {
    format!(
        "{CHAT}/v1/users/ME/conversations/{}/messages",
        super::super::path_segment(conv)
    )
}

/// The chat service's answer to a delivered message.
fn created(id: &str) -> Reply {
    Reply::json(
        201,
        json!({"OriginalArrivalTime": id.parse::<i64>().unwrap()}),
    )
    .header(
        "location",
        &format!("{CHAT}/v1/users/ME/conversations/x/messages/{id}"),
    )
}

/// Waits (up to 10 s) until `done` holds.
async fn until(mut done: impl FnMut() -> bool) {
    for _ in 0..1000 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("timed out");
}

#[tokio::test]
async fn a_message_is_posted_and_delivered() {
    let server = MockServer::start();
    server.sign_in();
    let conv = "19:obpost@thread.v2";
    server.on("POST", &messages_url(conv), |_| created("1700000000123"));
    let o = outgoing(conv, "111");
    let r = post(&o).await;
    assert_eq!(
        r,
        PostResult::Delivered {
            id: "1700000000123".into(),
            arrival_ms: 1700000000123,
            url_preview: None
        }
    );
    let sent = server.requests_to(&messages_url(conv));
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].header("x-ms-request-priority"), Some("0"));
    assert_eq!(
        sent[0].header("authentication"),
        Some("skypetoken=test-skype")
    );
    let body = sent[0].json();
    assert_eq!(body, post_body(&o));
    assert_eq!(body["clientmessageid"], "111");
}

#[tokio::test]
async fn an_answer_without_an_id_or_a_refusal_fails() {
    let server = MockServer::start();
    server.sign_in();
    let conv = "19:obnoid@thread.v2";
    // Accepted, but no Location: Teams' InvalidResponse.
    server.json("POST", &messages_url(conv), 201, json!({}));
    assert_eq!(
        post(&outgoing(conv, "1")).await,
        PostResult::Failed {
            status: Some(500),
            body: "InvalidResponse".into()
        }
    );
    // A 403 isn't asked again.
    server.on("POST", &messages_url(conv), |_| {
        Reply::text(403, "{\"errorCode\":\"SpamDetected\"}")
    });
    assert_eq!(
        post(&outgoing(conv, "2")).await,
        PostResult::Failed {
            status: Some(403),
            body: "{\"errorCode\":\"SpamDetected\"}".into()
        }
    );
    assert_eq!(server.requests_to(&messages_url(conv)).len(), 2);
    // Throttled for longer than the transport waits: failed at once.
    server.on("POST", &messages_url(conv), |_| {
        Reply::status(429).header("retry-after", "301")
    });
    assert_eq!(
        post(&outgoing(conv, "3")).await,
        PostResult::Failed {
            status: Some(429),
            body: String::new()
        }
    );
    assert_eq!(server.requests_to(&messages_url(conv)).len(), 3);
}

#[tokio::test]
async fn a_service_error_is_asked_again() {
    let server = MockServer::start();
    server.sign_in();
    let conv = "19:obretry@thread.v2";
    server.sequence(
        "POST",
        &messages_url(conv),
        vec![Reply::status(503), created("1700000000200")],
    );
    let r = post(&outgoing(conv, "1")).await;
    assert!(
        matches!(r, PostResult::Delivered { ref id, .. } if id == "1700000000200"),
        "{r:?}"
    );
    let sent = server.requests_to(&messages_url(conv));
    assert_eq!(sent.len(), 2);
    // The same message both times.
    assert_eq!(sent[0].json(), sent[1].json());
}

#[tokio::test]
async fn an_unauthorized_send_is_asked_again_once() {
    let server = MockServer::start();
    server.sign_in();
    let conv = "19:ob401@thread.v2";
    server.on("POST", &messages_url(conv), |_| Reply::status(401));
    let r = post(&outgoing(conv, "1")).await;
    assert_eq!(
        r,
        PostResult::Failed {
            status: Some(401),
            body: String::new()
        }
    );
    // One retry after a 401, then it gives up.
    assert_eq!(server.requests_to(&messages_url(conv)).len(), 2);
}

#[tokio::test]
async fn the_first_message_of_a_new_one_on_one_creates_the_chat() {
    let server = MockServer::start();
    server.sign_in();
    let other = "99999999-8888-7777-6666-555555555555";
    let conv = format!("19:{ME_OID}_{other}@unq.gbl.spaces");
    server.sequence(
        "POST",
        &messages_url(&conv),
        vec![Reply::status(404), created("1700000000300")],
    );
    server.json("GET", &format!("{CHAT}/v1/threads/"), 404, json!({}));
    server.on("POST", &format!("{CHAT}/v1/threads"), |_| {
        Reply::status(201).header(
            "location",
            &format!("{CHAT}/v1/threads/19:x@unq.gbl.spaces"),
        )
    });
    let r = post(&outgoing(&conv, "1")).await;
    assert!(matches!(r, PostResult::Delivered { .. }), "{r:?}");
    let made = server
        .requests()
        .into_iter()
        .find(|r| r.method == "POST" && r.path() == "/v1/threads")
        .unwrap();
    let members = made.json()["members"].clone();
    assert_eq!(
        members,
        json!([{"id": me(), "role": "Admin"}, {"id": format!("8:orgid:{other}"), "role": "Admin"}])
    );
    assert_eq!(server.requests_to(&messages_url(&conv)).len(), 2);

    // A chat that can't be made: the 404 stands, without a loop.
    let conv2 = format!(
        "19:{ME_OID}_{}@unq.gbl.spaces",
        "99999999-8888-7777-6666-555555555556"
    );
    server.on("POST", &messages_url(&conv2), |_| Reply::status(404));
    server.on("POST", &format!("{CHAT}/v1/threads"), |_| {
        Reply::status(403)
    });
    assert_eq!(
        post(&outgoing(&conv2, "2")).await,
        PostResult::Failed {
            status: Some(404),
            body: String::new()
        }
    );
    assert_eq!(server.requests_to(&messages_url(&conv2)).len(), 1);
}

#[tokio::test]
async fn a_post_for_other_channels_goes_through_the_cross_post_call() {
    let server = MockServer::start();
    server.sign_in();
    server.json(
        "POST",
        "https://login.microsoftonline.com/",
        200,
        json!({"access_token": "test-minted", "token_type": "Bearer", "expires_in": 3600}),
    );
    let url = "https://teams.microsoft.com/api/csa/amer/api/v1/teams/users/me/crossposts";
    server.json(
        "POST",
        url,
        200,
        json!({"parentMessageId": "1700000000400"}),
    );
    let mut o = outgoing("19:obcross@thread.tacv2", "1");
    o.cross_post_channels = vec!["19:other@thread.tacv2".into()];
    assert_eq!(
        post(&o).await,
        PostResult::Delivered {
            id: "1700000000400".into(),
            arrival_ms: o.arrival_ms,
            url_preview: None
        }
    );
    let sent = server.requests_to(url);
    let b = sent[0].json();
    assert_eq!(b["parentChannelId"], "19:obcross@thread.tacv2");
    assert_eq!(b["channelIds"], json!(["19:other@thread.tacv2"]));
    assert!(b["message"].get("crossPostChannels").is_none());
    assert_eq!(b["message"]["postType"], "Standard");
    // Nothing posted to the chat service itself.
    assert!(
        server
            .requests_to(&messages_url("19:obcross@thread.tacv2"))
            .is_empty()
    );

    // No post id: InvalidResponse; a refusal: no status, its words.
    server.json("POST", url, 200, json!({}));
    assert_eq!(
        post(&o).await,
        PostResult::Failed {
            status: Some(500),
            body: "InvalidResponse".into()
        }
    );
    server.json("POST", url, 400, json!({"error": "nope"}));
    match post(&o).await {
        PostResult::Failed { status: None, body } => assert!(body.contains("Cross-post"), "{body}"),
        r => panic!("{r:?}"),
    }
}

#[tokio::test]
async fn a_listed_legacy_channels_post_for_other_channels_is_cross_posted() {
    let server = MockServer::start();
    server.sign_in();
    server.json(
        "POST",
        "https://login.microsoftonline.com/",
        200,
        json!({"access_token": "test-minted", "token_type": "Bearer", "expires_in": 3600}),
    );
    let url = "https://teams.microsoft.com/api/csa/amer/api/v1/teams/users/me/crossposts";
    server.json(
        "POST",
        url,
        200,
        json!({"parentMessageId": "1700000000401"}),
    );
    let mut o = outgoing("19:oblegacy@thread.skype", "1");
    o.cross_post_channels = vec!["19:other@thread.tacv2".into()];
    o.in_channel = true;
    assert!(matches!(post(&o).await, PostResult::Delivered { .. }));
    let b = server.requests_to(url)[0].json();
    assert_eq!(b["parentChannelId"], "19:oblegacy@thread.skype");
    assert_eq!(b["channelIds"], json!(["19:other@thread.tacv2"]));
    assert!(
        server
            .requests_to(&messages_url("19:oblegacy@thread.skype"))
            .is_empty()
    );
}

#[tokio::test]
async fn a_send_time_preview_that_cant_be_had_still_sends() {
    let server = MockServer::start();
    server.sign_in();
    let conv = "19:obpreview@thread.v2";
    server.on("POST", &messages_url(conv), |_| created("1700000000500"));
    let mut o = outgoing(conv, "1");
    o.content = "<p><a href=\"https://example.test/a\">x</a></p>".into();
    o.url_preview_on_send = true;
    let r = post(&o).await;
    assert_eq!(
        r,
        PostResult::Delivered {
            id: "1700000000500".into(),
            arrival_ms: 1700000000500,
            url_preview: None
        }
    );
    assert_eq!(
        server.requests_to(&messages_url(conv))[0].json()["properties"]["links"],
        "[]"
    );
}

#[tokio::test]
async fn a_submitted_message_is_sent_and_delivered() {
    let server = MockServer::start();
    server.sign_in();
    let conv = "19:obsubmit@thread.v2";
    server.on("POST", &messages_url(conv), |_| created("1700000000600"));
    let ob = Outbox::open(None);
    let mut changes = ob.changes();
    ob.submit(outgoing(conv, "601"));
    // Shown at once.
    assert_eq!(ob.for_conversation(conv).len(), 1);
    until(|| ob.for_conversation(conv)[0].state == SendState::Delivered).await;
    let e = &ob.for_conversation(conv)[0];
    assert_eq!(e.server_id.as_deref(), Some("1700000000600"));
    assert_eq!(e.arrival_ms, 1700000000600);
    assert!(!e.queued);
    assert!(changes.has_changed().unwrap());
    assert!(*changes.borrow_and_update() >= 2);
    until(|| !ob.running.lock().unwrap().contains(conv)).await;
    // The server copy arrived: it is dropped.
    ob.arrived(&[]);
    ob.arrived(&["601".to_string()]);
    assert!(ob.for_conversation(conv).is_empty());
}

#[tokio::test]
async fn a_replay_finds_messages_that_already_arrived() {
    let server = MockServer::start();
    server.sign_in();
    let conv = "19:obreplay@thread.v2";
    server.json(
        "GET",
        &messages_url(conv),
        200,
        json!({"messages": [
            {"id": "1700000000699", "clientmessageid": "700", "from": "8:orgid:someone-else"},
            {"id": "1700000000700", "clientmessageid": "700", "from": format!("{CHAT}/v1/users/ME/contacts/{}", me())}
        ]}),
    );
    let ob = Outbox::open(None);
    let mut o = outgoing(conv, "700");
    o.failures = 2;
    o.state = SendState::Retrying;
    ob.entries.lock().unwrap().push(o);
    ob.replay();
    until(|| ob.for_conversation(conv)[0].state == SendState::Delivered).await;
    let e = &ob.for_conversation(conv)[0];
    assert_eq!(e.server_id.as_deref(), Some("1700000000700"));
    assert_eq!(e.arrival_ms, 1700000000700);
    // Not sent again.
    assert!(server.requests().iter().all(|r| r.method == "GET"));
    let q = &server.requests_to(&messages_url(conv))[0];
    assert_eq!(q.query("pageSize").as_deref(), Some("50"));
    assert_eq!(q.query("startTime").as_deref(), Some("1"));
}

#[tokio::test]
async fn a_queue_goes_on_past_a_terminal_failure_and_stops_at_a_retryable_one() {
    let server = MockServer::start();
    server.sign_in();
    let conv = "19:obqueue@thread.v2";
    // A replay finds nothing on the service.
    server.json("GET", &messages_url(conv), 200, json!({"messages": []}));
    server.on(
        "POST",
        &messages_url(conv),
        |r| match r.json()["clientmessageid"].as_str().unwrap() {
            "801" => Reply::text(403, "{}"),
            "802" => created("1700000000802"),
            _ => Reply::status(429).header("retry-after", "301"),
        },
    );
    let ob = Outbox::open(None);
    let mut a = outgoing(conv, "801");
    a.failures = 1;
    a.state = SendState::Retrying;
    a.arrival_ms = 1;
    let mut b = outgoing(conv, "802");
    b.arrival_ms = 2;
    b.state = SendState::Retrying;
    let mut c = outgoing(conv, "803");
    c.arrival_ms = 3;
    c.state = SendState::Retrying;
    let mut d = outgoing(conv, "804");
    d.arrival_ms = 4;
    d.state = SendState::Retrying;
    // (Not queued: a replay leaves it alone.)
    let mut idle = outgoing(conv, "805");
    idle.queued = false;
    idle.state = SendState::Error;
    for o in [a, b, c, d, idle] {
        ob.entries.lock().unwrap().push(o);
    }
    ob.replay();
    until(|| {
        ob.for_conversation(conv)
            .iter()
            .any(|o| o.client_message_id == "803" && o.failures == 1)
    })
    .await;
    until(|| !ob.running.lock().unwrap().contains(conv)).await;
    let by = |id: &str| {
        ob.for_conversation(conv)
            .into_iter()
            .find(|o| o.client_message_id == id)
            .unwrap()
    };
    let a = by("801");
    assert_eq!(a.state, SendState::Error);
    assert_eq!(a.pipeline_status.as_deref(), Some("SPAM_MESSAGE_DETECTED"));
    assert!(!a.queued);
    assert_eq!(by("802").state, SendState::Delivered);
    let c = by("803");
    assert_eq!(c.state, SendState::Retrying);
    assert_eq!(c.pipeline_status.as_deref(), Some("SERVICE_THROTTLED"));
    assert!(c.queued);
    // The run stopped at the throttled one: the next waits for a replay.
    assert_eq!(by("804").failures, 0);
    let posted: Vec<String> = server
        .requests()
        .into_iter()
        .filter(|r| r.method == "POST")
        .map(|r| r.json()["clientmessageid"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(posted, vec!["801", "802", "803"]);
    assert_eq!(by("805").state, SendState::Error);
}

#[tokio::test]
async fn retry_sends_a_failed_message_again_outside_the_queue() {
    let server = MockServer::start();
    server.sign_in();
    let conv = "19:obmanual@thread.v2";
    server.on("POST", &messages_url(conv), |_| created("1700000000900"));
    let ob = Outbox::open(None);
    let mut o = outgoing(conv, "900");
    o.state = SendState::Error;
    o.queued = false;
    o.pipeline_status = Some("SERVICE_ISSUE_GENERIC".into());
    o.arrival_ms = 5;
    ob.entries.lock().unwrap().push(o);
    // Not a failed message: nothing happens.
    ob.retry("nope", None);
    let last = now_ms() + 60_000;
    ob.retry("900", Some(last));
    let e = &ob.for_conversation(conv)[0];
    assert_eq!(e.state, SendState::Sending);
    assert_eq!(e.pipeline_status, None);
    // Raised past the conversation's last message.
    assert_eq!(e.arrival_ms, last + 1);
    until(|| ob.for_conversation(conv)[0].state == SendState::Delivered).await;
    assert_eq!(server.requests_to(&messages_url(conv)).len(), 1);
    // A second Retry of a delivered message does nothing.
    ob.retry("900", None);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(server.requests_to(&messages_url(conv)).len(), 1);
}

/// A Retry that fails again (still throttled, still offline) goes back to
/// Error, where Retry is offered again, not to the queue's Retrying, where
/// neither the queue (it was taken out of it) nor Retry would pick it up.
#[tokio::test]
async fn a_retry_that_fails_again_can_be_retried() {
    let server = MockServer::start();
    server.sign_in();
    let conv = "19:obmanualfail@thread.v2";
    server.on("POST", &messages_url(conv), |_| {
        Reply::status(429).header("retry-after", "301")
    });
    let ob = Outbox::open(None);
    let mut o = outgoing(conv, "910");
    o.state = SendState::Error;
    o.queued = false;
    ob.entries.lock().unwrap().push(o);
    ob.retry("910", None);
    until(|| ob.for_conversation(conv)[0].state == SendState::Error).await;
    let e = &ob.for_conversation(conv)[0];
    assert!(!e.queued);
    // And Retry takes it again.
    ob.retry("910", None);
    until(|| server.requests_to(&messages_url(conv)).len() == 2).await;
    until(|| ob.for_conversation(conv)[0].state == SendState::Error).await;
}

/// A send the chat service refuses with 401 is sent once more with a
/// renewed token, even when the stored one wasn't near its expiry (so
/// TeamsClient::new alone would have kept it).
#[tokio::test]
async fn an_unauthorized_send_goes_again_with_a_renewed_token() {
    let _one = crate::auth::oauth::net_tests::ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    server.sign_in();
    crate::auth::oauth::net_tests::token_endpoint(
        &server,
        crate::auth::oauth::net_tests::WORK_TOKEN,
    );
    // (A renewed Skype token, the region as it was.)
    server.json(
        "POST",
        "https://teams.microsoft.com/api/authsvc/v1.0/authz",
        200,
        json!({"tokens": {"skypeToken": "new-skype", "expiresIn": 86399}}),
    );
    let conv = "19:ob401renew@thread.v2";
    server.sequence(
        "POST",
        &messages_url(conv),
        vec![Reply::status(401), created("1700000000920")],
    );
    let r = post(&outgoing(conv, "920")).await;
    assert!(matches!(r, PostResult::Delivered { .. }), "{r:?}");
    let sent = server.requests_to(&messages_url(conv));
    assert_eq!(sent.len(), 2);
    assert_eq!(
        sent[0].header("authentication"),
        Some("skypetoken=test-skype")
    );
    assert_eq!(
        sent[1].header("authentication"),
        Some("skypetoken=new-skype")
    );
}

/// A run's task that ends without reaching the end of its queue (a panic
/// in a send) still frees the conversation; one that freed it itself
/// leaves a newer run's entry alone.
#[test]
fn a_run_frees_its_conversation_however_it_ends() {
    let ob = Outbox::open(None);
    ob.running.lock().unwrap().insert("19:a".into());
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = RunGuard {
            outbox: Arc::clone(&ob),
            conv: "19:a".into(),
            armed: true,
        };
        panic!("a send panicked");
    }));
    assert!(r.is_err());
    assert!(!ob.running.lock().unwrap().contains("19:a"));
    // Freed by the run itself, then taken by a newer run: kept.
    ob.running.lock().unwrap().insert("19:a".into());
    drop(RunGuard {
        outbox: Arc::clone(&ob),
        conv: "19:a".into(),
        armed: false,
    });
    assert!(ob.running.lock().unwrap().contains("19:a"));
}

#[test]
fn delete_takes_only_unsent_messages() {
    let ob = Outbox::open(None);
    let mut failed = outgoing("19:obdel@thread.v2", "1");
    failed.state = SendState::Error;
    let mut done = outgoing("19:obdel@thread.v2", "2");
    done.state = SendState::Delivered;
    ob.entries.lock().unwrap().extend([failed, done]);
    let changes = ob.changes();
    ob.delete("1");
    ob.delete("2");
    let left = ob.for_conversation("19:obdel@thread.v2");
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].client_message_id, "2");
    assert!(changes.has_changed().unwrap());
    // Nothing arrived: no change.
    let mut quiet = ob.changes();
    quiet.borrow_and_update();
    ob.arrived(&["unknown".to_string()]);
    assert!(!quiet.has_changed().unwrap());
}

#[test]
fn a_reopened_outbox_forgets_long_delivered_messages() {
    let dir = std::env::temp_dir().join(format!(
        "ost-outbox-net-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("outbox.json");
    let mut old = outgoing("19:obopen@thread.v2", "1");
    old.state = SendState::Delivered;
    old.arrival_ms = now_ms() - DELIVERED_KEEP_MS - 1000;
    let mut recent = outgoing("19:obopen@thread.v2", "2");
    recent.state = SendState::Delivered;
    let pending = outgoing("19:obopen@thread.v2;messageid=5", "3");
    std::fs::write(&path, serde_json::to_vec(&[old, recent, pending]).unwrap()).unwrap();
    let ob = Outbox::open(Some(path.clone()));
    // A channel reply is listed with its channel.
    let ids: Vec<String> = ob
        .for_conversation("19:obopen@thread.v2")
        .into_iter()
        .map(|o| o.client_message_id)
        .collect();
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&"2".to_string()) && ids.contains(&"3".to_string()));
    // A missing file is an empty outbox.
    assert!(
        Outbox::open(Some(dir.join("none.json")))
            .for_conversation("19:obopen@thread.v2")
            .is_empty()
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// 0.6.1: a message another account wrote (queued, or failed and retried)
/// never reaches the service under this sign-in; it stays for its writer.
#[tokio::test]
async fn another_accounts_message_is_never_posted_as_this_one() {
    let server = MockServer::start();
    server.sign_in();
    let conv = "19:obwriter@thread.v2";
    server.on("POST", &messages_url(conv), |_| created("1700000000900"));
    let mut theirs = outgoing(conv, "901");
    theirs.sender_mri = "8:orgid:0b0b0b0b-0000-4000-8000-00000000000a".into();
    // Posted directly.
    assert_eq!(
        post(&theirs).await,
        PostResult::Failed {
            status: None,
            body: NOT_THE_WRITER.into()
        }
    );
    // Queued: not sent, and shown so in its chat (Retry sends it once its
    // own account is signed in).
    let ob = Outbox::open(None);
    ob.submit(theirs.clone());
    until(|| !ob.running.lock().unwrap().contains(conv)).await;
    let e = &ob.for_conversation(conv)[0];
    assert_eq!(e.state, SendState::Error);
    assert!(!e.queued);
    // Failed, then Retry.
    let mut failed = theirs.clone();
    failed.client_message_id = "902".into();
    failed.state = SendState::Error;
    failed.queued = false;
    ob.entries.lock().unwrap().push(failed);
    ob.retry("902", None);
    until(|| {
        ob.for_conversation(conv)
            .iter()
            .any(|e| e.client_message_id == "902" && e.state == SendState::Error)
    })
    .await;
    assert!(
        server.requests_to(&messages_url(conv)).is_empty(),
        "nothing posted"
    );
    assert_eq!(ob.senders(), vec![theirs.sender_mri.clone()]);
}

/// 0.6.1: the account that wrote a message signing in again sends it, its
/// id however its case or form (MRI or bare object ID) was kept.
#[tokio::test]
async fn the_writing_accounts_own_message_still_goes_after_signing_in_again() {
    let server = MockServer::start();
    server.sign_in();
    let conv = "19:obwriteragain@thread.v2";
    server.on("POST", &messages_url(conv), |_| created("1700000000910"));
    let ob = Outbox::open(None);
    for (cmid, sender) in [
        ("911", me()),
        ("912", me().to_uppercase()),
        ("913", ME_OID.to_string()),
    ] {
        let mut o = outgoing(conv, cmid);
        o.sender_mri = sender;
        ob.submit(o);
    }
    until(|| {
        ob.for_conversation(conv)
            .iter()
            .all(|e| e.state == SendState::Delivered)
    })
    .await;
    assert_eq!(server.requests_to(&messages_url(conv)).len(), 3);
}

/// 0.6.1: a personal account's own queue, kept under its Skype ID, goes by
/// itself after a restart (its identity, Skype ID included, was kept with
/// the sign-in); and should the sign-in know only its cid form, the queue
/// waits, still queued and not failed, and goes at the replay once the
/// Skype ID is known: never a failed message to Retry.
#[tokio::test]
async fn a_personal_accounts_queue_under_its_skype_id_goes_by_itself() {
    use crate::identity::{AccountIdentity, AccountKind};
    let server = MockServer::start();
    let personal = |mri: &str| {
        let mut c = crate::test_support::signed_in_config();
        c.set_identity(AccountIdentity {
            kind: AccountKind::Personal,
            mri: mri.into(),
            object_id: "00000000-0000-0000-0ca2-738c364862c6".into(),
            tenant_id: None,
            display_name: None,
            upn: None,
        });
        c
    };
    let conv = "19:obpersonal@thread.v2";
    server.on("POST", &messages_url(conv), |_| created("1700000000920"));
    // (OST keeps its own MRI lower-cased.)
    let mut mine = outgoing(conv, "921");
    mine.sender_mri = "8:live:someone_1".into();
    // A restart: the kept identity knows the Skype ID.
    server.sign_in_with(personal("8:live:Someone_1"));
    let ob = Outbox::open(None);
    ob.submit(mine.clone());
    until(|| ob.for_conversation(conv)[0].state == SendState::Delivered).await;
    // A sign-in that knows only the cid form: it waits, queued.
    let mut later = mine.clone();
    later.client_message_id = "922".into();
    server.sign_in_with(personal("8:live:.cid.ca2738c364862c6"));
    ob.submit(later);
    until(|| !ob.running.lock().unwrap().contains(conv)).await;
    let waiting = ob
        .for_conversation(conv)
        .into_iter()
        .find(|e| e.client_message_id == "922")
        .unwrap();
    assert_eq!(waiting.state, SendState::Retrying);
    assert!(waiting.queued);
    assert_eq!(waiting.failures, 0);
    assert_eq!(server.requests_to(&messages_url(conv)).len(), 1);
    // The Skype ID known again: the replay sends it.
    server.sign_in_with(personal("8:live:someone_1"));
    ob.replay();
    until(|| {
        ob.for_conversation(conv)
            .iter()
            .all(|e| e.state == SendState::Delivered)
    })
    .await;
    assert_eq!(server.requests_to(&messages_url(conv)).len(), 2);
}
