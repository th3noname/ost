// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Scheduled messages' requests against the local test server.

use super::*;
use crate::test_support::{MockServer, Reply};
use serde_json::json;

const DRAFTS: &str = "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/drafts";

fn outgoing() -> Outgoing {
    Outgoing {
        conversation_id: "19:chat@thread.v2".into(),
        client_message_id: "1604876585425334945".into(),
        content: "<p>OST TEST scheduled</p>".into(),
        display_name: "Test User".into(),
        sender_mri: "8:orgid:me".into(),
        compose_time: "2026-11-10T14:35:03.399Z".into(),
        arrival_ms: 1_794_321_303_399,
        created_ms: 0,
        state: super::super::outbox::SendState::Sending,
        pipeline_status: None,
        failures: 0,
        queued: false,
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

#[tokio::test]
async fn schedule_posts_the_draft_and_reads_its_id() {
    let server = MockServer::start();
    let client = server.sign_in();
    // The id from the Location header.
    server.on("POST", DRAFTS, |_| {
        Reply::json(201, json!({})).header("location", &format!("{DRAFTS}/1794321304556/"))
    });
    let id = schedule(&client, &outgoing(), 1_794_326_400_000)
        .await
        .unwrap();
    assert_eq!(id, "1794321304556");
    let sent = &server.requests_to(DRAFTS)[0];
    assert_eq!(sent.json(), schedule_body(&outgoing(), 1_794_326_400_000));
    assert_eq!(sent.header("authentication"), Some("skypetoken=test-skype"));

    // Else from the body: the message's id, or a numeric id.
    server.json("POST", DRAFTS, 201, json!({"message": {"id": "111"}}));
    assert_eq!(schedule(&client, &outgoing(), 1).await.unwrap(), "111");
    server.json("POST", DRAFTS, 201, json!({"id": 222}));
    assert_eq!(schedule(&client, &outgoing(), 1).await.unwrap(), "222");
    server.on("POST", DRAFTS, |_| Reply::status(201));
    assert_eq!(schedule(&client, &outgoing(), 1).await.unwrap(), "");
    server.on("POST", DRAFTS, |_| Reply::status(400));
    assert!(schedule(&client, &outgoing(), 1).await.is_err());
}

/// TASK-1079: a post for other channels too is refused before any
/// request, scheduled or edited (a scheduled draft can't cross-post, so it
/// would reach this channel alone); a post for this channel goes.
#[tokio::test]
async fn a_post_for_other_channels_is_never_scheduled() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.on("POST", DRAFTS, |_| Reply::json(201, json!({"id": "333"})));
    server.on("PUT", &format!("{DRAFTS}/1794321304556"), |_| {
        Reply::status(200)
    });
    let mut o = outgoing();
    o.conversation_id = "19:general@thread.tacv2".into();
    o.subject = "Plans".into();
    o.cross_post_channels = vec!["19:other@thread.tacv2".into()];
    let err = schedule(&client, &o, 1_794_326_400_000).await.unwrap_err();
    assert!(err.to_string().contains("other channels"), "{err}");
    assert!(
        edit(&client, "1794321304556", &o, 1_794_326_400_000)
            .await
            .is_err()
    );
    assert!(server.requests_to(DRAFTS).is_empty());
    assert!(
        server
            .requests_to(&format!("{DRAFTS}/1794321304556"))
            .is_empty()
    );
    // This channel alone: scheduled as before.
    o.cross_post_channels.clear();
    assert_eq!(
        schedule(&client, &o, 1_794_326_400_000).await.unwrap(),
        "333"
    );
    assert_eq!(server.requests_to(DRAFTS).len(), 1);
}

#[tokio::test]
async fn edit_and_cancel_address_the_draft() {
    let server = MockServer::start();
    let client = server.sign_in();
    let url = format!("{DRAFTS}/1794321304556");
    server.on("PUT", &url, |_| Reply::status(200));
    server.on("DELETE", &url, |_| Reply::status(200));
    edit(&client, "1794321304556", &outgoing(), 1_794_326_400_000)
        .await
        .unwrap();
    cancel(&client, "1794321304556").await.unwrap();
    let sent = server.requests_to(&url);
    assert_eq!(sent[0].method, "PUT");
    let b = sent[0].json();
    assert_eq!(b["draftType"], "ScheduledDraft");
    assert_eq!(b["message"]["id"], "1794321304556");
    assert_eq!(b["message"]["properties"]["draftId"], "1794321304556");
    assert!(b["message"]["properties"]["edittime"].as_i64().unwrap() > 1_794_000_000_000);
    assert_eq!(sent[1].method, "DELETE");
    assert_eq!(
        sent[1].header("authentication"),
        Some("skypetoken=test-skype")
    );

    // Not a draft id: nothing sent.
    assert!(edit(&client, "1/x", &outgoing(), 1).await.is_err());
    assert!(cancel(&client, "").await.is_err());
    assert_eq!(server.requests().len(), 2);
    server.on("DELETE", &url, |_| Reply::status(404));
    assert!(cancel(&client, "1794321304556").await.is_err());
}

#[tokio::test]
async fn list_reads_the_drafts() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        DRAFTS,
        200,
        json!({"drafts": [
            // Its details as a JSON string in its properties, an ISO time.
            {"id": "2", "messagetype": "RichText/Html", "content": "<p>Second</p>",
             "from": "https://x/contacts/8:orgid:me", "imdisplayname": "Test User",
             "composetime": "2026-11-10T14:50:52.301Z", "originalarrivaltime": "2026-11-10T14:50:52.301Z",
             "properties": {"draftType": "ScheduledDraft", "innerThreadId": "19:b@thread.v2",
                            "draftDetails": "{\"sendAt\":\"2026-11-11T00:00:00Z\"}"}},
            {"id": "1", "messagetype": "RichText/Html", "content": "<p>First</p>",
             "from": "https://x/contacts/8:orgid:me", "composetime": "2026-11-10T14:50:52.301Z",
             "originalarrivaltime": "2026-11-10T14:50:52.301Z",
             "draftType": "ScheduledDraft", "innerThreadId": "19:a@thread.v2", "draftDetails": {"sendAt": 1000}},
            // Not scheduled; no conversation; no time.
            {"id": "3", "content": "x", "draftType": "ReplyDraft", "innerThreadId": "19:a@thread.v2", "draftDetails": {"sendAt": 1}},
            {"id": "4", "content": "x", "draftDetails": {"sendAt": 1}},
            {"id": "5", "content": "x", "innerThreadId": "19:a@thread.v2", "draftDetails": {}},
        ]}),
    );
    let got = list(&client, "8:orgid:me", "Test User").await.unwrap();
    assert_eq!(
        got.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["1", "2"]
    );
    assert_eq!(got[0].send_at_ms, 1000);
    assert_eq!(got[1].conversation, "19:b@thread.v2");
    assert_eq!(
        got[1].send_at_ms,
        crate::clock::millis(crate::clock::parse_instant("2026-11-11T00:00:00Z").unwrap())
    );
    assert_eq!(
        server.requests_to(DRAFTS)[0].query("pageSize").as_deref(),
        Some("200")
    );

    // No drafts stream yet (404) reads as none; other errors fail.
    server.on("GET", DRAFTS, |_| Reply::status(404));
    assert!(list(&client, "8:orgid:me", "").await.unwrap().is_empty());
    // (Kept as missing, TASK-0916, until something says it may exist.)
    crate::api::missing::changed(crate::api::missing::What::Drafts);
    server.on("GET", DRAFTS, |_| Reply::status(500));
    assert!(list(&client, "8:orgid:me", "").await.is_err());
    server.on("GET", DRAFTS, |_| Reply::text(200, "?"));
    assert!(list(&client, "8:orgid:me", "").await.is_err());
}

#[test]
fn kept_parts_edge_cases() {
    // An unclosed video, a non-AMS video, cards as an object.
    let draft = json!({
        "content": "<video src=\"x\">plain</video><video itemtype=\"http://schema.skype.com/AMSVideo\">",
        "properties": {"cards": [{"appId": "FluidEmbedCard", "cardClientId": "", "content": {"componentUrl": "u"}}]},
    });
    let (clips, refs, lp) = kept_parts(&draft, true, true);
    assert!(clips.is_empty());
    assert!(refs.is_empty());
    assert!(lp.is_none(), "a Loop card without its id isn't kept");
    assert_eq!(object(Some(&json!("not json"))), serde_json::Value::Null);
    assert_eq!(send_at(&json!({"sendAt": "12"})), Some(12));
    assert_eq!(send_at(&json!({"sendAt": true})), None);
}
