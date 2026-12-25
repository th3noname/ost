// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A send never waits for Teams' answer to it (TASK-0894): the meeting
//! chat's property writes go once the message request is over, in a task of
//! their own, from each of the four ways a message goes out. A write that
//! hangs doesn't hold the message; one the service refuses with a 429
//! doesn't stop it and isn't tried again.

use super::*;
use crate::api::outbox::{self, Outgoing, PostResult, SendState};
use crate::test_support::{ME_OID, MockServer, Reply};
use serde_json::json;
use std::time::{Duration, Instant};

const CHAT: &str = "https://amer.ng.msg.teams.microsoft.com";

#[derive(Clone, Copy, Debug)]
enum Sender {
    Plain,
    Html,
    Files,
    Outbox,
}

const SENDERS: [Sender; 4] = [Sender::Plain, Sender::Html, Sender::Files, Sender::Outbox];

fn conversation(id: &str) -> String {
    format!(
        "{CHAT}/v1/users/ME/conversations/{}",
        super::super::path_segment(id)
    )
}

fn outgoing(id: &str) -> Outgoing {
    let now = crate::clock::now_ms();
    Outgoing {
        conversation_id: id.into(),
        client_message_id: "4242".into(),
        content: "<p>hi</p>".into(),
        display_name: "Test User".into(),
        sender_mri: format!("8:orgid:{ME_OID}"),
        compose_time: "2026-01-01T00:00:00.000Z".into(),
        arrival_ms: now,
        created_ms: now,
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

/// Sends "hi" in `id` the `how` way; whether it went.
async fn send(client: &TeamsClient, how: Sender, id: &str) -> bool {
    match how {
        Sender::Plain => crate::api::chat::send_message_with_client(client, id, "hi")
            .await
            .is_ok(),
        Sender::Html => crate::api::chat::send_html_with_client(client, id, "<p>hi</p>")
            .await
            .is_ok(),
        Sender::Files => {
            crate::api::files::send_html_with_files_as(client, id, "<p>hi</p>", Vec::new(), "", "")
                .await
                .is_ok()
        }
        Sender::Outbox => matches!(
            outbox::post(&outgoing(id)).await,
            PostResult::Delivered { .. }
        ),
    }
}

/// A declined meeting chat Teams hid: a send resurfaces it (one write at
/// least, whatever the mode).
fn declined(client: &TeamsClient, id: &str) {
    note(
        client.session(),
        id,
        ChatState {
            rsvp: Some("Declined".into()),
            ..Default::default()
        },
    );
}

fn delivered(id: &str) -> Reply {
    Reply::json(201, json!({"OriginalArrivalTime": 1_700_000_000_123_i64})).header(
        "location",
        &format!("{}/messages/1700000000123", conversation(id)),
    )
}

/// The methods the server saw for `id`'s conversation, in order, once at
/// least `puts` property writes have come (up to 5 s).
async fn seen(server: &MockServer, id: &str, puts: usize) -> Vec<String> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let got: Vec<String> = server
            .requests_to(&conversation(id))
            .iter()
            .map(|r| {
                if r.url.contains("/properties?") {
                    "PUT property".to_string()
                } else {
                    format!("{} message", r.method)
                }
            })
            .collect();
        if got.iter().filter(|m| *m == "PUT property").count() >= puts || Instant::now() > deadline
        {
            return got;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn a_property_write_that_hangs_never_holds_the_message() {
    let mut wrong = Vec::new();
    for how in SENDERS {
        let server = MockServer::start();
        let client = server.sign_in();
        let id = format!("19:meeting_hang{how:?}@thread.v2");
        declined(&client, &id);
        // The write hangs until the test lets it go (8 s at most).
        let (release, held) = std::sync::mpsc::channel::<()>();
        let held = std::sync::Mutex::new(held);
        server.on(
            "PUT",
            &format!("{}/properties", conversation(&id)),
            move |_| {
                let _ = held.lock().unwrap().recv_timeout(Duration::from_secs(8));
                Reply::json(200, json!({}))
            },
        );
        let posted = delivered(&id);
        server.on(
            "POST",
            &format!("{}/messages", conversation(&id)),
            move |_| posted.clone(),
        );
        let started = Instant::now();
        let sent = send(&client, how, &id).await;
        let took = started.elapsed();
        // The write is still made, after the message.
        let order = seen(&server, &id, 1).await;
        drop(release);
        // (Every sender's result first, so one run names each that waits.)
        let after = order.first().map(String::as_str) == Some("POST message")
            && order.contains(&"PUT property".to_string());
        if !sent || took >= Duration::from_secs(2) || !after {
            wrong.push(format!("{how:?}: sent {sent}, after {took:?}, {order:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "a message waited for the write: {wrong:#?}"
    );
}

#[tokio::test]
async fn a_refused_property_write_lets_the_message_go_and_isnt_tried_again() {
    for how in SENDERS {
        let server = MockServer::start();
        let client = server.sign_in();
        let id = format!("19:meeting_refused{how:?}@thread.v2");
        declined(&client, &id);
        server.on("PUT", &format!("{}/properties", conversation(&id)), |_| {
            Reply::json(429, json!({})).header("retry-after", "30")
        });
        let posted = delivered(&id);
        server.on(
            "POST",
            &format!("{}/messages", conversation(&id)),
            move |_| posted.clone(),
        );
        assert!(send(&client, how, &id).await, "{how:?}: not sent");
        let _ = seen(&server, &id, 1).await;
        // Time for a retry loop to show itself.
        tokio::time::sleep(Duration::from_millis(1500)).await;
        let order = seen(&server, &id, 1).await;
        assert_eq!(
            order,
            ["POST message", "PUT property"],
            "{how:?}: one message, one refused write"
        );
    }
}

/// The chat service's answers for a send renewed after a 401: the renewed
/// Skype token, the message's 401 then 201, and the property writes taken.
fn renewal(server: &MockServer, id: &str) {
    crate::auth::oauth::net_tests::token_endpoint(
        server,
        crate::auth::oauth::net_tests::WORK_TOKEN,
    );
    server.json(
        "POST",
        "https://teams.microsoft.com/api/authsvc/v1.0/authz",
        200,
        json!({"tokens": {"skypeToken": "new-skype", "expiresIn": 86399}}),
    );
    server.sequence(
        "POST",
        &format!("{}/messages", conversation(id)),
        vec![Reply::status(401), delivered(id)],
    );
    server.on("PUT", &format!("{}/properties", conversation(id)), |_| {
        Reply::json(200, json!({}))
    });
}

/// Codex on #835: a send the chat service refused with 401 goes again with
/// a renewed token, and so do the meeting chat's writes (the token taken at
/// the start is the refused one); their time is the send's own.
#[tokio::test]
async fn a_send_renewed_after_a_401_wakes_its_chat_with_the_new_token() {
    let _one = crate::auth::oauth::net_tests::ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    let client = server.sign_in();
    let id = "19:meeting_renewed@thread.v2";
    declined(&client, id);
    renewal(&server, id);
    let before = crate::clock::now_ms();
    let r = outbox::post(&outgoing(id)).await;
    assert!(matches!(r, PostResult::Delivered { .. }), "{r:?}");
    let _ = seen(&server, id, 1).await;
    let writes: Vec<_> = server
        .requests_to(&conversation(id))
        .into_iter()
        .filter(|r| r.url.contains("/properties?"))
        .collect();
    assert!(!writes.is_empty(), "no write");
    for w in &writes {
        assert_eq!(
            w.header("authentication"),
            Some("skypetoken=new-skype"),
            "{}",
            w.url
        );
    }
    // (The unhide time is the one from before the post.)
    let unhide = state(client.session(), id)
        .map(|c| c.unhide_ms)
        .unwrap_or(0);
    assert!(
        unhide >= before && unhide <= crate::clock::now_ms(),
        "{unhide}"
    );
}

/// A renewal that takes another account's tokens (signed in meanwhile):
/// the writer check refuses the message, and the meeting chat's writes
/// don't go either, with either account's token.
#[tokio::test]
async fn a_renewal_to_another_account_wakes_nothing() {
    let _one = crate::auth::oauth::net_tests::ONE_AT_A_TIME.lock().await;
    let server = MockServer::start();
    let client = server.sign_in();
    let id = "19:meeting_renewedother@thread.v2";
    declined(&client, id);
    renewal(&server, id);
    let mut other = crate::test_support::signed_in_config();
    other.set_identity(crate::identity::AccountIdentity::work(
        "0b0b0b0b-0000-4000-8000-00000000000a",
        Some("00000000-0000-4000-8000-0000000000aa".into()),
        Some("Other User".into()),
        Some("other.user@example.test".into()),
    ));
    let posted = format!("{}/messages", conversation(id));
    let o = outgoing(id);
    let (r, ()) = tokio::join!(outbox::post(&o), async {
        // Another account signs in while the refused send waits to go again.
        let deadline = Instant::now() + Duration::from_secs(5);
        while server.requests_to(&posted).is_empty() && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        crate::config::test_config::set(Some(other));
    });
    assert_eq!(
        r,
        PostResult::Failed {
            status: None,
            body: outbox::NOT_THE_WRITER.into()
        }
    );
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert_eq!(
        seen(&server, id, 0).await,
        ["POST message"],
        "one refused post, no write"
    );
}
