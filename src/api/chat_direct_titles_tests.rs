// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

use super::*;
use crate::test_support::{ME_OID, MockServer, Reply};
use serde_json::json;

#[tokio::test]
async fn an_outgoing_message_does_not_name_a_direct_chat_after_you() {
    let _sync = net_tests::chat_list_turn().await;
    let server = MockServer::start();
    let client = server.sign_in();
    let known = "53130000-0000-0000-0000-000000000001";
    let unavailable = "53130000-0000-0000-0000-000000000002";
    let incoming = "53130000-0000-0000-0000-000000000003";
    let id = |oid| format!("19:{ME_OID}_{oid}@unq.gbl.spaces");
    let direct = |oid, sender_oid, sender| {
        json!({
            "id": id(oid),
            "lastMessage": {
                "from": format!("https://example.test/contacts/8:orgid:{sender_oid}"),
                "imdisplayname": sender,
                "messagetype": "Text", "content": "A message",
            }
        })
    };
    server.json(
        "GET",
        "https://teams.microsoft.com/api/csa/api/v1/teams/users/ME/conversations",
        200,
        json!({"conversations": [
            direct(known, ME_OID, "Test User"),
            direct(unavailable, ME_OID, "Test User"),
            direct(incoming, incoming, "Verified Sender"),
            {"id": "48:notes"},
        ]}),
    );
    server.on(
        "POST",
        "https://graph.microsoft.com/v1.0/$batch",
        move |request| {
            let body = request.json();
            let responses: Vec<_> = body["requests"].as_array().unwrap().iter().map(|query| {
            if query["url"].as_str().unwrap().contains(known) {
                json!({"id": query["id"], "status": 200, "body": {"displayName": "Other Person"}})
            } else {
                json!({"id": query["id"], "status": 404, "body": {}})
            }
        }).collect();
            Reply::json(200, json!({"responses": responses}))
        },
    );
    let chats = list_chats_data(&client, 10).await.unwrap();
    let find = |oid| chats.iter().find(|c| c.id == id(oid)).unwrap();
    assert_eq!(find(known).name, "Other Person");
    assert!(!find(known).name_unresolved);
    assert_eq!(find(unavailable).name, "Unknown");
    assert!(find(unavailable).name_unresolved);
    assert_eq!(
        find(unavailable).last_message_sender.as_deref(),
        Some("Test User")
    );
    assert_eq!(find(incoming).name, "Verified Sender");
    assert!(!find(incoming).name_unresolved);
    assert!(chats.iter().any(|c| c.id == "48:notes"));
}
