// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The message menu's requests against the local test server
//! (src/test_support.rs): what each action sends, and how its answers and
//! errors are read.

use super::*;
use crate::test_support::{MockServer, Reply, signed_in_config};
use serde_json::json;

const CHAT: &str = "https://amer.ng.msg.teams.microsoft.com";
const MT: &str = "https://teams.microsoft.com/api/mt/amer";
const CSA: &str = "https://chatsvcagg.teams.microsoft.com";
const LOGIN: &str = "https://login.microsoftonline.com/";

/// Azure AD answers every token request (the minted middle-tier and CSA
/// tokens).
fn mint(server: &MockServer) {
    server.mint_tokens();
}

/// A personal account (Teams free) signed in with the test tokens.
fn personal_config() -> crate::config::Config {
    let mut c = signed_in_config();
    c.set_identity(crate::identity::AccountIdentity {
        kind: crate::identity::AccountKind::Personal,
        mri: "8:live:.cid.abc".into(),
        object_id: "00000000-0000-0000-0000-000000000abc".into(),
        tenant_id: None,
        display_name: Some("Pat".into()),
        upn: Some("pat@example.test".into()),
    });
    c.tenant_id = None;
    c
}

/// A signed-in config whose region has no middle tier.
fn no_middle_tier_config() -> crate::config::Config {
    let mut c = signed_in_config();
    c.set_region_gtms(json!({ "chatService": CHAT }));
    c
}

fn me() -> String {
    format!("8:orgid:{}", crate::test_support::ME_OID)
}

#[tokio::test]
async fn saving_puts_the_reply_chains_metadata_with_the_message_id() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", &format!("{CHAT}/v1/users/ME/"), 200, json!({}));

    set_saved(&client, "19:a@thread.v2", "", "1794", true)
        .await
        .unwrap();
    set_saved(&client, "19:a@thread.v2", "1700", "1794", false)
        .await
        .unwrap();

    let sent = server.requests();
    assert_eq!(sent.len(), 2);
    assert_eq!(
        sent[0].url,
        format!("{CHAT}/v1/users/ME/conversations/19%3Aa%40thread.v2/rcmetadata/1794")
    );
    assert_eq!(sent[0].method, "PUT");
    assert_eq!(
        sent[0].header("authentication"),
        Some("skypetoken=test-skype")
    );
    assert_eq!(sent[0].json(), json!({ "s": 1, "mid": 1794 }));
    // A reply is saved on its thread's root.
    assert!(sent[1].url.ends_with("/rcmetadata/1700"));
    assert_eq!(sent[1].json(), json!({ "s": 0, "mid": 1794 }));
}

#[tokio::test]
async fn saving_a_message_without_a_numeric_id_sends_nothing() {
    let server = MockServer::start();
    let client = server.sign_in();
    let e = set_saved(&client, "19:a@thread.v2", "", "x1", true)
        .await
        .unwrap_err();
    assert!(format!("{e:#}").contains("message id"));
    let e = set_reminder(&client, "19:a@thread.v2", "", "", 5)
        .await
        .unwrap_err();
    assert!(format!("{e:#}").contains("message id"));
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn saving_reports_the_services_refusal() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 403, json!({ "message": "Forbidden" }));
    let e = set_saved(&client, "19:a@thread.v2", "", "1", true)
        .await
        .unwrap_err();
    assert!(e.to_string().contains("HTTP 403"), "{e:#}");
}

#[tokio::test]
async fn reminders_are_set_and_removed_on_the_reply_chain() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 200, json!({}));

    set_reminder(&client, "19:r1@thread.v2", "100", "105", 1_800_000_000_000)
        .await
        .unwrap();
    remove_reminder(&client, "19:r1@thread.v2", "", "105")
        .await
        .unwrap();

    let sent = server.requests();
    assert_eq!(sent.len(), 2);
    assert_eq!(
        sent[0].url,
        format!("{CHAT}/v1/users/ME/conversations/19%3Ar1%40thread.v2/rcmetadata/100")
    );
    assert_eq!(
        sent[0].json(),
        json!({ "r": 1_800_000_000_000i64, "mid": 105 })
    );
    assert!(sent[1].url.ends_with("/rcmetadata/105"));
    assert_eq!(sent[1].json(), json!({ "dr": true, "mid": 105 }));
}

#[tokio::test]
async fn a_reminder_without_metadata_is_soft_deleted_on_its_records() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "PUT",
        &format!("{CHAT}/v1/users/ME/conversations/19"),
        404,
        json!({}),
    );
    let rec = |id: &str, conv: &str, msg: &str| json!({ "id": id, "properties": { "activity": { "sourceThreadId": conv, "sourceMessageId": msg } } });
    server.json(
        "GET",
        &format!("{CHAT}/v1/users/ME/conversations/48:reminders/messages"),
        200,
        json!({ "messages": [
            rec("r1", "19:r2@thread.v2", "105"),
            rec("r2", "19:r2@thread.v2", "106"),
            rec("r3", "19:r2@thread.v2", "105"),
        ]}),
    );
    server.json(
        "PUT",
        &format!("{CHAT}/v1/users/ME/conversations/48:reminders/messages/"),
        200,
        json!({}),
    );

    remove_reminder(&client, "19:r2@thread.v2", "", "105")
        .await
        .unwrap();

    let soft = server.requests_to(&format!(
        "{CHAT}/v1/users/ME/conversations/48:reminders/messages/"
    ));
    assert_eq!(soft.len(), 2);
    assert_eq!(
        soft[0].url,
        format!(
            "{CHAT}/v1/users/ME/conversations/48:reminders/messages/r1/properties?name=isReminderDeleted"
        )
    );
    assert!(soft[1].url.contains("/messages/r3/properties"));
    assert_eq!(soft[0].json(), json!({ "isReminderDeleted": "true" }));
    let read = server.requests_to(&format!(
        "{CHAT}/v1/users/ME/conversations/48:reminders/messages?"
    ));
    assert_eq!(read[0].query("pageSize").as_deref(), Some("100"));
}

#[tokio::test]
async fn a_missing_reminder_is_an_error_and_other_failures_are_not_soft_deleted() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "PUT",
        &format!("{CHAT}/v1/users/ME/conversations/19"),
        404,
        json!({}),
    );
    // No reminders stream at all (404): nothing to remove.
    server.json(
        "GET",
        &format!("{CHAT}/v1/users/ME/conversations/48:reminders/messages"),
        404,
        json!({}),
    );
    let e = remove_reminder(&client, "19:r3@thread.v2", "", "7")
        .await
        .unwrap_err();
    assert_eq!(e.to_string(), "no reminder to remove");
    drop(server);

    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 500, json!({ "error": "boom" }));
    let e = remove_reminder(&client, "19:r3@thread.v2", "", "7")
        .await
        .unwrap_err();
    assert!(e.to_string().contains("HTTP 500"), "{e:#}");
    assert!(
        server
            .requests()
            .iter()
            .all(|r| !r.url.contains("48:reminders"))
    );
}

#[tokio::test]
async fn rc_metadata_reads_saved_follow_read_state_and_reminders() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        &format!("{CHAT}/v1/users/ME/conversations/19%3Amd%40thread.v2/rcmetadata"),
        200,
        json!({ "rcMetadataList": [
            { "rootMessageId": 100, "rcMetadata": { "s": 1, "f": 1, "ch": 120, "chb": 0, "r": 1_800_000_000_000i64 } },
            { "rootMessageId": "200", "rcMetadata": { "s": 0, "sl2": ["201"], "f": 3, "ch": 0, "chb": 210, "rl2": { "202": "1800000000001" } } },
            { "rootMessageId": "300", "rcMetadata": {} },
        ]}),
    );

    let (saved, follow, horizons, reminders) =
        rc_metadata(&client, "19:md@thread.v2").await.unwrap();

    let sent = server.requests();
    assert_eq!(sent[0].query("startTime").as_deref(), Some("0"));
    assert_eq!(sent[0].query("pageSize").as_deref(), Some("200"));
    assert_eq!(
        saved,
        ["100", "201"]
            .iter()
            .map(|s| s.to_string())
            .collect::<HashSet<_>>()
    );
    assert_eq!(follow.get("100"), Some(&1));
    assert_eq!(follow.get("200"), Some(&3));
    assert!(!follow.contains_key("300"));
    assert_eq!(
        horizons.get("100"),
        Some(&ThreadHorizon {
            read_to: 120,
            bookmark: 0
        })
    );
    assert_eq!(horizons["100"].unread_after(), 120);
    // The bookmark wins while it's set.
    assert_eq!(horizons["200"].unread_after(), 210);
    assert!(!horizons.contains_key("300"));
    assert_eq!(reminders.get("100"), Some(&1_800_000_000_000));
    assert_eq!(reminders.get("202"), Some(&1_800_000_000_001));

    let ids = saved_ids(&client, "19:md@thread.v2").await.unwrap();
    assert!(ids.contains("201"));
}

#[tokio::test]
async fn rc_metadata_of_a_conversation_without_any_is_empty_but_errors_stay_errors() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("GET", CHAT, 404, json!({}));
    let (saved, follow, horizons, reminders) =
        rc_metadata(&client, "19:none@thread.v2").await.unwrap();
    assert!(saved.is_empty() && follow.is_empty() && horizons.is_empty() && reminders.is_empty());
    // (Kept as missing, TASK-0916, until something says it may exist.)
    crate::api::missing::changed(crate::api::missing::What::RcMetadata("19:none@thread.v2"));

    server.json("GET", CHAT, 503, json!({}));
    let e = saved_ids(&client, "19:none@thread.v2").await.unwrap_err();
    assert!(e.to_string().contains("HTTP 503"), "{e:#}");
}

#[tokio::test]
async fn thread_horizons_are_written_as_teams_does() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 200, json!({}));

    set_thread_horizon(
        &client,
        "19:h@thread.tacv2",
        "500",
        HorizonChange::ReadTo(520),
    )
    .await
    .unwrap();
    set_thread_horizon(
        &client,
        "19:h@thread.tacv2",
        "500",
        HorizonChange::UnreadFrom(520),
    )
    .await
    .unwrap();
    set_thread_horizon(
        &client,
        "19:h@thread.tacv2",
        "500",
        HorizonChange::ClearBookmark,
    )
    .await
    .unwrap();

    let sent = server.requests();
    assert_eq!(
        sent[0].url,
        format!("{CHAT}/v1/users/ME/conversations/19%3Ah%40thread.tacv2/rcmetadata/500")
    );
    assert_eq!(sent[0].json(), json!({ "ch": 520 }));
    assert_eq!(sent[1].json(), json!({ "chb": 519 }));
    assert_eq!(sent[2].json(), json!({ "chb": 0 }));
}

#[tokio::test]
async fn a_thread_horizon_needs_a_numeric_root() {
    let server = MockServer::start();
    let client = server.sign_in();
    for root in ["", "12a", "../x"] {
        let e = set_thread_horizon(
            &client,
            "19:h@thread.tacv2",
            root,
            HorizonChange::ClearBookmark,
        )
        .await
        .unwrap_err();
        assert!(e.to_string().starts_with("Not a thread"), "{e:#}");
    }
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn following_writes_the_threads_metadata_and_the_posts_emotion() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 200, json!({}));

    set_following(&client, "19:f@thread.tacv2", "900", true)
        .await
        .unwrap();
    set_following(&client, "19:f@thread.tacv2", "900", false)
        .await
        .unwrap();

    let sent = server.requests();
    assert_eq!(sent.len(), 4);
    let base = format!("{CHAT}/v1/users/ME/conversations/19%3Af%40thread.tacv2");
    assert_eq!(sent[0].url, format!("{base}/rcmetadata/900"));
    assert_eq!(sent[0].json(), json!({ "f": 1 }));
    assert_eq!(
        sent[1].url,
        format!("{base}/messages/900/properties?name=emotions")
    );
    assert_eq!(
        sent[1].json(),
        json!({ "emotions": { "key": "follow", "value": 1 } })
    );
    assert_eq!(sent[2].json(), json!({ "f": 3 }));
    assert_eq!(sent[3].json()["emotions"]["value"], 0);
}

#[tokio::test]
async fn following_stops_when_the_metadata_write_fails() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 400, json!({}));
    assert!(
        set_following(&client, "19:f@thread.tacv2", "900", true)
            .await
            .is_err()
    );
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn mark_unread_moves_the_known_read_position_back_to_its_bookmark() {
    // (TASK-0770: a chat this run knew read to 3000, marked unread from
    // its message 2000, opens with the line before 2000.)
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 200, json!({}));
    crate::api::messages::remember_read_position("19:bookmarked@thread.v2", 3000);
    mark_unread(&client, "19:bookmarked@thread.v2", 2000, "1")
        .await
        .unwrap();
    assert_eq!(
        crate::api::messages::known_read_position("19:bookmarked@thread.v2"),
        Some(1999)
    );
    // A failed write leaves it as it was.
    let failing = MockServer::start();
    let client = failing.sign_in();
    failing.json("PUT", CHAT, 400, json!({}));
    assert!(
        mark_unread(&client, "19:bookmarked@thread.v2", 1000, "1")
            .await
            .is_err()
    );
    assert_eq!(
        crate::api::messages::known_read_position("19:bookmarked@thread.v2"),
        Some(1999)
    );
}

#[tokio::test]
async fn mark_unread_writes_the_horizon_bookmark() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 200, json!({}));

    let before = crate::clock::now_ms();
    mark_unread(&client, "19:u@thread.v2", 1000, "abc_42")
        .await
        .unwrap();
    mark_unread(&client, "19:u@thread.v2", 1000, "")
        .await
        .unwrap();
    mark_unread(&client, "19:u@thread.v2", 1000, "77")
        .await
        .unwrap();
    let after = crate::clock::now_ms();

    let sent = server.requests();
    assert_eq!(
        sent[0].url,
        format!(
            "{CHAT}/v1/users/ME/conversations/19%3Au%40thread.v2/properties?name=consumptionHorizonBookmark"
        )
    );
    let parts = |i: usize| -> Vec<String> {
        sent[i].json()["consumptionHorizonBookmark"]
            .as_str()
            .unwrap()
            .split(';')
            .map(str::to_string)
            .collect()
    };
    let p = parts(0);
    assert_eq!(p[0], "999");
    let now: i64 = p[1].parse().unwrap();
    assert!((before..=after).contains(&now));
    // The client message id after its "_", "0" when there's none.
    assert_eq!(p[2], "42");
    assert_eq!(parts(1)[2], "0");
    assert_eq!(parts(2)[2], "77");
}

#[tokio::test]
async fn pinning_puts_the_message_first_and_unpinning_removes_it() {
    let server = MockServer::start();
    let client = server.sign_in();
    let thread = format!("{CHAT}/v1/threads/19%3Ap%40thread.v2");
    server.json(
        "GET",
        &format!("{thread}?view=msnp24Equivalent"),
        200,
        json!({ "properties": { "pinnedItems": "[{\"itemId\":\"9\",\"itemType\":\"Message\"},{\"itemId\":3,\"itemType\":\"Message\"}]" } }),
    );
    server.json("PUT", &format!("{thread}/properties"), 200, json!({}));

    assert_eq!(
        pinned_ids(&client, "19:p@thread.v2").await.unwrap(),
        ["9", "3"]
    );
    let pinned = set_pinned(&client, "19:p@thread.v2", "3", true)
        .await
        .unwrap();
    assert_eq!(pinned, ["3", "9"]);
    let unpinned = set_pinned(&client, "19:p@thread.v2", "9", false)
        .await
        .unwrap();
    assert_eq!(unpinned, ["3"]);

    let puts = server.requests_to(&format!("{thread}/properties"));
    assert_eq!(puts.len(), 2);
    assert_eq!(puts[0].url, format!("{thread}/properties?name=pinnedItems"));
    let items = |i: usize| -> serde_json::Value {
        serde_json::from_str(puts[i].json()["pinnedItems"].as_str().unwrap()).unwrap()
    };
    assert_eq!(
        items(0),
        json!([{ "itemId": "3", "itemType": "Message" }, { "itemId": "9", "itemType": "Message" }])
    );
    assert_eq!(items(1), json!([{ "itemId": "3", "itemType": "Message" }]));
}

#[tokio::test]
async fn a_thread_without_pins_has_none_and_a_failed_read_pins_nothing() {
    let server = MockServer::start();
    let client = server.sign_in();
    let thread = format!("{CHAT}/v1/threads/19%3Anp%40thread.v2");
    server.json("GET", &thread, 200, json!({ "properties": {} }));
    assert!(
        pinned_ids(&client, "19:np@thread.v2")
            .await
            .unwrap()
            .is_empty()
    );
    server.json("GET", &thread, 500, json!({}));
    assert!(
        set_pinned(&client, "19:np@thread.v2", "1", true)
            .await
            .is_err()
    );
    assert!(server.requests().iter().all(|r| r.method == "GET"));
}

#[tokio::test]
async fn readers_are_the_members_whose_horizon_passed_the_message() {
    let server = MockServer::start();
    let client = server.sign_in();
    let conv = "19:readers-0531@thread.v2";
    let thread = format!("{CHAT}/v1/threads/19%3Areaders-0531%40thread.v2");
    server.json(
        "GET",
        &format!("{thread}?view=msnp24Equivalent"),
        200,
        json!({ "members": [
            { "id": me() }, { "id": "8:orgid:A" }, { "id": "8:orgid:b" }, { "id": "8:orgid:off" },
        ]}),
    );
    server.json(
        "GET",
        &format!("{thread}/consumptionhorizons"),
        200,
        json!({ "consumptionhorizons": [
            { "id": me(), "consumptionhorizon": "100;1;x", "messageVisibilityTime": 5 },
            { "id": "8:orgid:a", "consumptionhorizon": "100;1;x", "messageVisibilityTime": "5" },
            { "id": "8:orgid:b", "consumptionhorizon": "50;1;x", "messageVisibilityTime": 5 },
            { "id": "8:orgid:gone", "consumptionhorizon": "100;1;x", "messageVisibilityTime": 5 },
        ]}),
    );

    let (readers, total) = readers(&client, conv, 80).await.unwrap();
    assert_eq!(readers, ["8:orgid:a"]);
    assert_eq!(total, 3);
    let sent = server.requests_to(&format!("{thread}/consumptionhorizons"));
    assert_eq!(
        sent[0].header("authentication"),
        Some("skypetoken=test-skype")
    );
}

#[tokio::test]
async fn a_one_on_ones_readers_come_from_its_id() {
    let server = MockServer::start();
    let client = server.sign_in();
    let other = "99999999-0000-0000-0000-000000000531";
    let conv = format!("19:{}_{other}@unq.gbl.spaces", crate::test_support::ME_OID);
    server.json(
        "GET",
        &format!("{CHAT}/v1/threads/"),
        200,
        json!({ "consumptionhorizons": [
            { "id": format!("8:orgid:{other}"), "consumptionhorizon": "200;1;x", "messageVisibilityTime": 1 },
        ]}),
    );
    let (readers, total) = readers(&client, &conv, 150).await.unwrap();
    assert_eq!(readers, [format!("8:orgid:{other}")]);
    assert_eq!(total, 1);
    // Only the horizons were read: the members are in the id.
    assert_eq!(server.requests().len(), 1);
    assert!(server.requests()[0].url.ends_with("/consumptionhorizons"));
}

#[tokio::test]
async fn forwarding_posts_the_messages_and_the_note_to_the_target() {
    let server = MockServer::start();
    let client = server.sign_in();
    let url = format!("{CHAT}/v1/users/ME/conversations/19%3Asrc%40thread.v2/messages/forward");
    server.json(
        "POST",
        &url,
        200,
        json!([{ "statusCode": 201, "messageId": "1795" }, { "messageId": 1796, "error": null }]),
    );

    let ids = forward(
        &client,
        "19:src@thread.v2",
        &["11".to_string(), "12".to_string()],
        "19:dst@thread.v2",
        "<p>fyi</p>",
    )
    .await
    .unwrap();
    assert_eq!(ids, ["1795", "1796"]);

    let b = server.requests()[0].json();
    assert_eq!(b["targetThreadIds"], json!(["19:dst@thread.v2"]));
    assert_eq!(b["messageIds"], json!(["11", "12"]));
    assert_eq!(b["templateId"], "basic_forward_message_template");
    let note = &b["additionalMessage"];
    assert_eq!(note["content"], "<p>fyi</p>");
    assert_eq!(note["messagetype"], "RichText/Html");
    assert_eq!(note["imdisplayname"], "Test User");
    assert_eq!(note["properties"]["formatVariant"], "TEAMS");
    let cmid = note["clientmessageid"].as_str().unwrap();
    assert!(!cmid.is_empty() && cmid.bytes().all(|b| b.is_ascii_digit()));
}

#[tokio::test]
async fn a_forward_any_target_refused_fails() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "POST",
        CHAT,
        200,
        json!([{ "statusCode": 201, "messageId": "1" }, { "statusCode": 403 }]),
    );
    let e = forward(
        &client,
        "19:s@thread.v2",
        &["1".into()],
        "19:d@thread.v2",
        "",
    )
    .await
    .unwrap_err();
    assert_eq!(e.to_string(), "Failed to forward (403)");

    server.json(
        "POST",
        CHAT,
        200,
        json!([{ "messageId": "1", "error": { "code": "x" } }]),
    );
    let e = forward(
        &client,
        "19:s@thread.v2",
        &["1".into()],
        "19:d@thread.v2",
        "",
    )
    .await
    .unwrap_err();
    assert_eq!(e.to_string(), "Failed to forward (200)");

    // An answer that isn't a list names no messages.
    server.on("POST", CHAT, |_| Reply::text(200, "ok"));
    assert!(
        forward(
            &client,
            "19:s@thread.v2",
            &["1".into()],
            "19:d@thread.v2",
            ""
        )
        .await
        .unwrap()
        .is_empty()
    );
    server.json("POST", CHAT, 429, json!({}));
    assert!(
        forward(
            &client,
            "19:s@thread.v2",
            &["1".into()],
            "19:d@thread.v2",
            ""
        )
        .await
        .unwrap_err()
        .to_string()
        .contains("HTTP 429")
    );
}

#[tokio::test]
async fn security_reports_go_to_the_unified_report_service() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    server.json("POST", &format!("{MT}/beta/reports"), 201, json!({}));

    report_security(&client, "19:a@thread.v2", "1794", "phishing")
        .await
        .unwrap();
    report_meeting(
        &client,
        "19:meeting_x@thread.v2",
        "call-1",
        "",
        &["8:orgid:x".to_string()],
        "rude",
    )
    .await
    .unwrap();

    let token = crate::api::directory::middle_tier_token().await.unwrap();
    let sent = server.requests_to(&format!("{MT}/beta/reports"));
    assert_eq!(sent.len(), 2);
    assert_eq!(
        sent[0].header("authorization"),
        Some(format!("Bearer {token}").as_str())
    );
    let b = sent[0].json();
    assert_eq!(b["reportType"], "message");
    assert_eq!(b["messageId"], 1794);
    assert_eq!(b["comment"], "phishing");
    assert!(b["reportTimestamp"].as_str().unwrap().ends_with('Z'));
    let m = sent[1].json();
    assert_eq!(m["reportType"], "Meeting");
    assert_eq!(m["callId"], "call-1");
    assert!(m.get("iCalUId").is_none());
    assert_eq!(m["reportedUsers"], json!(["8:orgid:x"]));
}

#[tokio::test]
async fn a_refused_report_is_an_error() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    server.json("POST", &format!("{MT}/beta/reports"), 403, json!({}));
    let e = report_security(&client, "19:a@thread.v2", "1", "")
        .await
        .unwrap_err();
    assert_eq!(e.to_string(), "HTTP 403 reporting");
    let e = report_meeting(&client, "19:m@thread.v2", "", "", &[], "")
        .await
        .unwrap_err();
    assert_eq!(e.to_string(), "HTTP 403 reporting");
}

#[tokio::test]
async fn reports_need_a_middle_tier() {
    let server = MockServer::start();
    let client = server.sign_in_with(no_middle_tier_config());
    let e = report_security(&client, "19:a@thread.v2", "1", "")
        .await
        .unwrap_err();
    assert!(e.to_string().contains("No middle-tier address"));
    let e = report_meeting(&client, "19:m@thread.v2", "", "", &[], "")
        .await
        .unwrap_err();
    assert!(e.to_string().contains("No middle-tier address"));
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn translation_languages_are_read_from_csa_in_the_locale() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    server.json(
        "GET",
        &format!("{CSA}/api/v1/translator/languages"),
        200,
        json!([
            { "languageTag": "de", "languageName": "Deutsch" },
            { "languageTag": "fr" },
            { "languageTag": "es", "languageName": "Español" },
        ]),
    );

    let langs = translation_languages(&client, "de-DE<x>&y=1")
        .await
        .unwrap();
    assert_eq!(
        langs,
        [
            ("de".to_string(), "Deutsch".to_string()),
            ("es".to_string(), "Español".to_string())
        ]
    );
    let token = csa_token().await.unwrap();
    let sent = server.requests_to(CSA);
    // Only letters, digits and '-' reach the query.
    assert_eq!(sent[0].query("locale").as_deref(), Some("de-DExy1"));
    assert_eq!(sent[0].header("x-ms-use-acs-translation"), Some("true"));
    assert_eq!(
        sent[0].header("authorization"),
        Some(format!("Bearer {token}").as_str())
    );
    // Any token minted here came from the stored refresh token (the CSA
    // token is kept for 45 minutes, so an earlier test may have minted it).
    for r in server.requests_to(LOGIN) {
        assert!(r.text().contains("grant_type=refresh_token"));
        assert!(r.text().contains("refresh_token=test-refresh"));
    }
}

#[tokio::test]
async fn translation_languages_errors_and_other_list_shapes() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    let url = format!("{CSA}/api/v1/translator/languages");
    server.json("GET", &url, 500, json!({ "error": "down" }));
    let e = translation_languages(&client, "en").await.unwrap_err();
    assert!(
        e.to_string()
            .starts_with("HTTP 500 for translation languages"),
        "{e:#}"
    );

    server.on("GET", &url, |_| Reply::text(200, "not json"));
    let e = translation_languages(&client, "en").await.unwrap_err();
    assert!(format!("{e:#}").contains("translation languages"));

    assert_eq!(
        parse_translation_languages(
            &json!({ "languages": [{ "languageTag": "it", "languageName": "Italiano" }] })
        ),
        [("it".to_string(), "Italiano".to_string())]
    );
    assert_eq!(
        parse_translation_languages(
            &json!({ "value": [{ "languageTag": "nl", "languageName": "Nederlands" }] })
        ),
        [("nl".to_string(), "Nederlands".to_string())]
    );
    assert!(parse_translation_languages(&json!({ "other": [] })).is_empty());
}

#[tokio::test]
async fn on_demand_translation_posts_the_message_and_reads_its_result() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    let url = format!("{CSA}/api/v1/chats/19%3At%40thread.v2/messages/languages/de");
    server.json(
        "POST",
        &url,
        200,
        json!([
            { "id": "4", "resultCode": "Success", "translatedContent": "nope" },
            { "id": 5, "resultCode": "Success", "translatedContent": "<p>Hallo</p>", "detectedLanguage": { "languageId": "en" } },
        ]),
    );

    let t = translate(&client, "19:t@thread.v2", "5", "de")
        .await
        .unwrap();
    assert_eq!(
        t,
        Translation {
            status: "Done".into(),
            content: "<p>Hallo</p>".into(),
            detected_language: "en".into(),
        }
    );
    let sent = server.requests_to(CSA);
    assert_eq!(sent[0].json(), json!([{ "id": "5" }]));
    assert_eq!(sent[0].header("x-ms-on-demand-translation"), Some("true"));
    assert_eq!(sent[0].header("x-ms-knownlanguages"), None);
    assert_eq!(sent[0].header("x-ms-use-acs-translation"), Some("true"));
    assert!(uuid::Uuid::parse_str(sent[0].header("x-ms-request-id").unwrap()).is_ok());
}

#[tokio::test]
async fn automatic_translation_names_the_known_languages_and_maps_result_codes() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    let url = format!("{CSA}/api/v1/chats/");
    let codes = [
        ("MessageNotFound", "MessageNotFound"),
        ("VersionNotFound", "VersionNotFound"),
        ("LanguageDetectionFailed", "LanguageDetectionFailed"),
        ("SkipTranslation", "TranslationNotNeeded"),
        ("ContentIsEmpty", "TranslationNotNeeded"),
        ("Throttled", "UnknownError"),
    ];
    server.sequence(
        "POST",
        &url,
        codes
            .iter()
            .map(|(c, _)| Reply::json(200, json!([{ "id": "9", "resultCode": c }])))
            .collect(),
    );
    let known = ["en".to_string(), "fr".to_string()];
    for (_, want) in codes {
        let t = translate_with(&client, "19:t@thread.v2", "9", "es", Some(&known))
            .await
            .unwrap();
        assert_eq!(t.status, want);
        assert!(t.content.is_empty() && t.detected_language.is_empty());
    }
    let sent = server.requests_to(CSA);
    assert_eq!(sent[0].header("x-ms-knownlanguages"), Some("en,fr"));
    assert_eq!(sent[0].header("x-ms-on-demand-translation"), None);

    // An answer without the message is an unknown error.
    server.json(
        "POST",
        &url,
        200,
        json!([{ "id": "other", "resultCode": "Success" }]),
    );
    let t = translate(&client, "19:t@thread.v2", "9", "es")
        .await
        .unwrap();
    assert_eq!(t.status, "UnknownError");
}

#[tokio::test]
async fn translation_errors_are_reported() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    let url = format!("{CSA}/api/v1/chats/");
    server.json("POST", &url, 429, json!({ "message": "slow down" }));
    let e = translate(&client, "19:t@thread.v2", "9", "es")
        .await
        .unwrap_err();
    assert!(e.to_string().starts_with("HTTP 429 translating"), "{e:#}");
    server.on("POST", &url, |_| Reply::text(200, "<html>"));
    let e = translate(&client, "19:t@thread.v2", "9", "es")
        .await
        .unwrap_err();
    assert!(format!("{e:#}").contains("translation reply"));
}

#[tokio::test]
async fn chat_properties_are_written_as_teams_does() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 200, json!({}));

    set_chat_topic(&client, "19:g@thread.v2", "Plans")
        .await
        .unwrap();
    set_chat_muted(&client, "19:g@thread.v2", true)
        .await
        .unwrap();
    set_chat_muted(&client, "19:g@thread.v2", false)
        .await
        .unwrap();

    let sent = server.requests();
    assert_eq!(
        sent[0].url,
        format!("{CHAT}/v1/threads/19%3Ag%40thread.v2/properties?name=topic")
    );
    assert_eq!(sent[0].json(), json!({ "topic": "Plans" }));
    assert_eq!(
        sent[1].url,
        format!("{CHAT}/v1/users/ME/conversations/19%3Ag%40thread.v2/properties?name=alerts")
    );
    assert_eq!(sent[1].json(), json!({ "alerts": "false" }));
    assert_eq!(sent[2].json(), json!({ "alerts": "true" }));
}

#[tokio::test]
async fn hiding_and_showing_a_chat_writes_both_times() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 200, json!({}));

    let before = crate::clock::now_ms();
    set_chat_hidden(&client, "19:h@thread.v2", true)
        .await
        .unwrap();
    set_chat_hidden(&client, "19:h@thread.v2", false)
        .await
        .unwrap();

    let sent = server.requests();
    assert_eq!(sent.len(), 4);
    let base = format!("{CHAT}/v1/users/ME/conversations/19%3Ah%40thread.v2/properties");
    assert_eq!(sent[0].url, format!("{base}?name=unpinnedTime"));
    assert_eq!(sent[1].url, format!("{base}?name=historyHiddenTime"));
    let unpinned = sent[0].json()["unpinnedTime"].as_i64().unwrap();
    assert!(unpinned >= before);
    assert_eq!(
        sent[1].json()["historyHiddenTime"],
        json!(unpinned.to_string())
    );
    assert_eq!(sent[2].json(), json!({ "unpinnedTime": null }));
    assert_eq!(sent[3].json(), json!({ "historyHiddenTime": null }));
}

#[tokio::test]
async fn clearing_history_sets_the_clear_time_it_returns() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 200, json!({}));
    let at = clear_chat_history(&client, "19:c@thread.v2").await.unwrap();
    let sent = server.requests();
    assert_eq!(
        sent[0].url,
        format!(
            "{CHAT}/v1/users/ME/conversations/19%3Ac%40thread.v2/properties?name=clearHistoryTime"
        )
    );
    assert_eq!(sent[0].json(), json!({ "clearHistoryTime": at }));

    server.json("PUT", CHAT, 404, json!({}));
    assert!(clear_chat_history(&client, "19:c@thread.v2").await.is_err());
}

#[tokio::test]
async fn members_are_added_and_removed_on_the_thread() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 200, json!({}));
    server.json("DELETE", CHAT, 200, json!({}));

    add_chat_members(
        &client,
        "19:m@thread.v2",
        &["8:orgid:a".to_string(), "8:orgid:b".to_string()],
        SharedHistory::None,
    )
    .await
    .unwrap();
    remove_chat_member(&client, "19:m@thread.v2", "8:orgid:a")
        .await
        .unwrap();
    leave_chat(&client, "19:m@thread.v2", &me()).await.unwrap();

    let sent = server.requests();
    assert_eq!(sent[0].method, "PUT");
    assert_eq!(
        sent[0].url,
        format!("{CHAT}/v1/threads/19%3Am%40thread.v2/members")
    );
    assert_eq!(
        sent[0].json(),
        json!({ "members": [
            { "id": "8:orgid:a", "role": "Admin", "shareHistoryTime": -1 },
            { "id": "8:orgid:b", "role": "Admin", "shareHistoryTime": -1 },
        ]})
    );
    assert_eq!(sent[1].method, "DELETE");
    assert_eq!(
        sent[1].url,
        format!("{CHAT}/v1/threads/19%3Am%40thread.v2/members/8%3Aorgid%3Aa")
    );
    assert_eq!(sent[1].json(), json!({}));
    assert_eq!(sent[2].method, "DELETE");
    assert_eq!(
        sent[2].url,
        format!(
            "{CHAT}/v1/threads/19%3Am%40thread.v2/members/{}",
            path_segment(&me())
        )
    );

    server.json("DELETE", CHAT, 403, json!({}));
    assert!(leave_chat(&client, "19:m@thread.v2", &me()).await.is_err());
}

#[tokio::test]
async fn a_call_invitee_joins_a_group_chat_once() {
    let server = MockServer::start();
    let client = server.sign_in();
    let thread = format!("{CHAT}/v1/threads/19%3Aci%40thread.v2");
    server.json(
        "GET",
        &thread,
        200,
        json!({ "members": [{ "id": me() }, { "id": "8:orgid:in" }], "properties": { "threadType": "chat" } }),
    );
    server.json("PUT", &format!("{thread}/members"), 200, json!({}));

    assert!(
        add_call_invitee_to_chat(&client, "19:ci@thread.v2", "8:orgid:new")
            .await
            .unwrap()
    );
    assert!(
        !add_call_invitee_to_chat(&client, "19:ci@thread.v2", "8:orgid:in")
            .await
            .unwrap()
    );

    let gets = server.requests_to(&thread);
    assert_eq!(gets[0].query("view").as_deref(), Some("msnp24Equivalent"));
    let puts: Vec<_> = server
        .requests()
        .into_iter()
        .filter(|r| r.method == "PUT")
        .collect();
    assert_eq!(puts.len(), 1);
    assert_eq!(
        puts[0].json(),
        json!({ "members": [{ "id": "8:orgid:new", "role": "Admin" }] })
    );
}

#[tokio::test]
async fn a_call_invitee_is_not_added_to_a_meeting_chat_or_when_the_chat_cant_be_read() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        CHAT,
        200,
        json!({ "members": [], "properties": { "threadType": "meeting" } }),
    );
    assert!(
        !add_call_invitee_to_chat(&client, "19:meeting_q@thread.v2", "8:orgid:x")
            .await
            .unwrap()
    );
    server.on("GET", CHAT, |_| Reply::text(200, "{"));
    let e = add_call_invitee_to_chat(&client, "19:q@thread.v2", "8:orgid:x")
        .await
        .unwrap_err();
    assert!(format!("{e:#}").contains("The call's chat"));
    assert!(server.requests().iter().all(|r| r.method == "GET"));
}

#[tokio::test]
async fn a_work_account_answers_chat_requests_in_the_middle_tier() {
    let server = MockServer::start();
    let client = server.sign_in();
    mint(&server);
    server.json("POST", &format!("{MT}/beta/userSettings/"), 200, json!({}));

    answer_chat_request(
        &client,
        "19:req@thread.v2",
        "8:live:.cid.x",
        RequestAnswer::Accept,
    )
    .await
    .unwrap();
    answer_chat_request(
        &client,
        "19:req@thread.v2",
        "8:live:.cid.x",
        RequestAnswer::Block,
    )
    .await
    .unwrap();

    let token = crate::api::directory::middle_tier_token().await.unwrap();
    let sent = server.requests_to(MT);
    assert_eq!(
        sent[0].url,
        format!("{MT}/beta/userSettings/acceptlist/manage")
    );
    assert_eq!(
        sent[1].url,
        format!("{MT}/beta/userSettings/blocklist/manage")
    );
    for r in &sent {
        assert_eq!(r.json(), json!({ "add": ["8:live:.cid.x"] }));
        assert_eq!(
            r.header("x-ms-client-caller"),
            Some("acceptBlockUnblockChat")
        );
        assert_eq!(
            r.header("authorization"),
            Some(format!("Bearer {token}").as_str())
        );
        // A work account's middle-tier requests carry no Skype token.
        assert_eq!(r.header("x-skypetoken"), None);
    }

    server.json("POST", &format!("{MT}/beta/userSettings/"), 500, json!({}));
    let e = answer_chat_request(
        &client,
        "19:req@thread.v2",
        "8:live:.cid.x",
        RequestAnswer::Accept,
    )
    .await
    .unwrap_err();
    assert!(format!("{e:#}").contains("Accept or block list"));
}

#[tokio::test]
async fn chat_requests_need_a_person_and_a_chat() {
    let server = MockServer::start();
    let client = server.sign_in();
    for (chat, mri, want) in [
        ("19:a@thread.v2", "28:bot", "Not a person"),
        ("19:a@thread.v2", "8:live:x/y", "Not a person"),
        ("48:notes", "8:live:x", "Not a chat id"),
        ("19:a@thread.v2?x", "8:live:x", "Not a chat id"),
    ] {
        let e = answer_chat_request(&client, chat, mri, RequestAnswer::Accept)
            .await
            .unwrap_err();
        assert_eq!(e.to_string(), want);
    }
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn a_personal_account_accepts_a_group_request_on_its_membership() {
    let server = MockServer::start();
    let client = server.sign_in_with(personal_config());
    server.json("PUT", &format!("{CHAT}/v1/threads/"), 200, json!({}));

    answer_chat_request(
        &client,
        "19:grp-0531@thread.v2",
        "8:live:.cid.y",
        RequestAnswer::Accept,
    )
    .await
    .unwrap();

    let sent = server.requests();
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].path(),
        "/v1/threads/19:grp-0531@thread.v2/members/8:live:.cid.abc"
    );
    assert_eq!(sent[0].json(), json!({ "relationshipState": "Accepted" }));
    // Teams free's product headers.
    assert_eq!(sent[0].header("ms-ic3-product"), Some("tfl"));
    assert_eq!(sent[0].header("ms-ic3-additional-product"), Some("Sfl"));

    server.json("PUT", &format!("{CHAT}/v1/threads/"), 403, json!({}));
    let e = answer_chat_request(
        &client,
        "19:grp-0531@thread.v2",
        "8:live:.cid.y",
        RequestAnswer::Accept,
    )
    .await
    .unwrap_err();
    assert!(format!("{e:#}").contains("Group chat request"));
}

#[tokio::test]
async fn a_personal_account_blocks_with_both_tokens() {
    let server = MockServer::start();
    let client = server.sign_in_with(personal_config());
    server.json(
        "POST",
        &format!("{MT}/beta/userSettings/blocklist/manage"),
        200,
        json!({}),
    );

    answer_chat_request(
        &client,
        "19:grp@thread.v2",
        "8:live:.cid.y",
        RequestAnswer::Block,
    )
    .await
    .unwrap();

    let sent = server.requests();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].query("ggEnabled").as_deref(), Some("true"));
    assert_eq!(sent[0].json(), json!({ "add": ["8:live:.cid.y"] }));
    assert_eq!(sent[0].header("x-ms-counter"), Some("postBlockedContacts"));
    // A personal account's middle-tier token is its primary token.
    assert_eq!(sent[0].header("authorization"), Some("Bearer test-access"));
    assert_eq!(sent[0].header("x-skypetoken"), Some("test-skype"));

    server.json("POST", MT, 401, json!({}));
    let e = answer_chat_request(
        &client,
        "19:grp@thread.v2",
        "8:live:.cid.y",
        RequestAnswer::Block,
    )
    .await
    .unwrap_err();
    assert!(format!("{e:#}").contains("Block list"));
}

#[test]
fn links_and_copied_text_cover_channels_and_replies() {
    let c = channel_message_link(
        "19:c@thread.tacv2",
        "6",
        "5",
        "t",
        "g",
        "T",
        "Shared one",
        7,
        true,
        true,
    );
    assert!(
        c.ends_with("&channelName=Shared%20one&createdTime=7&ngc=true&allowXTenantAccess=true")
    );
    assert_eq!(
        chat_message_link("19:a@thread.v2", "6", Some("5"), "me"),
        "https://teams.microsoft.com/l/message/19:a@thread.v2/6?parentMessageId=5&context=%7B%22contextType%22%3A%22chat%22%7D"
    );
    assert_eq!(truncate("short", 85), "short");
    assert_eq!(truncate("abc", 2), "...");
    assert_eq!(
        copy_link_text("Ann", "hello", Some("General")),
        "Ann: hello | General"
    );
    assert_eq!(copy_link_text("Ann", "hello", Some("")), "Ann: hello");
    let long = "x".repeat(200);
    let text = copy_link_text("Ann", &long, None);
    assert_eq!(text.chars().count(), 85);
    assert!(text.ends_with("..."));
    assert_eq!(
        copy_link_html("https://x/'\"", "it's", true),
        "<div itemprop=\"teams-copy-link\"><a href=\"https://x/&#39;&quot;\" title=\"https://x/&#39;&quot;\">it&#39;s</a></div>"
    );
}

#[test]
fn horizon_changes_and_horizons_read_as_teams_writes_them() {
    assert_eq!(HorizonChange::ReadTo(10).body(), json!({ "ch": 10 }));
    assert_eq!(HorizonChange::UnreadFrom(10).body(), json!({ "chb": 9 }));
    assert_eq!(HorizonChange::ClearBookmark.body(), json!({ "chb": 0 }));
    let h = horizons_from(&json!({ "rcMetadataList": [
        { "rootMessageId": "1", "rcMetadata": { "ch": 0, "chb": 0 } },
        { "rootMessageId": "2", "rcMetadata": { "ch": 5 } },
    ]}));
    assert_eq!(h.len(), 1);
    assert_eq!(h["2"].unread_after(), 5);
    assert!(follow_from(&json!({})).is_empty());
    assert!(
        reminders_from(
            &json!({ "rcMetadataList": [{ "rootMessageId": "1", "rcMetadata": { "r": 2.5e12 } }] })
        )
        .contains_key("1")
    );
    assert!(pinned_from(&json!({ "properties": { "pinnedItems": "not json" } })).is_empty());
}

// Meet now's title (ChatBackend::set_meeting_topic) that the chat service
// throttles, or that can't reach it, is an error, never "named": the
// backend answers meetingTopicNotSaved and the person is told (TASK-1012).
#[tokio::test]
async fn a_meeting_title_throttled_or_without_a_network_is_an_error() {
    use crate::api::client::chat_gate;
    let server = MockServer::start();
    let client = server.sign_in();
    let thread = "19:meeting_1012@thread.v2";
    let url = format!(
        "{CHAT}/v1/threads/{}/properties?name=topic",
        path_segment(thread)
    );
    server.on("PUT", &format!("{CHAT}/v1/threads/"), |_| {
        Reply::json(429, json!({})).header("retry-after", "3")
    });
    let e = set_chat_topic(&client, thread, "Budget review")
        .await
        .unwrap_err();
    assert!(format!("{e:#}").contains("HTTP 429"), "{e:#}");
    let e = set_chat_topic(&client, thread, "Budget review")
        .await
        .unwrap_err();
    assert!(format!("{e:#}").contains("throttled"), "{e:#}");
    assert_eq!(server.requests_to(&format!("{CHAT}/v1/threads/")).len(), 1);
    // (The hold ends here, not in another test given this server's port.)
    tokio::time::sleep(chat_gate::remaining(&url)).await;
    chat_gate::note(&url, 200, None);
    assert_eq!(chat_gate::remaining(&url), std::time::Duration::ZERO);

    // No network: the service can't be reached at all.
    let server = MockServer::start();
    let client = server.sign_in();
    drop(server);
    let e = set_chat_topic(&client, thread, "Budget review")
        .await
        .unwrap_err();
    assert!(!format!("{e:#}").contains("HTTP "), "{e:#}");
}
