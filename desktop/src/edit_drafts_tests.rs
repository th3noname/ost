// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! An edit that isn't saved is kept as that message's edit draft, against
//! the engine's local test server (TASK-1012). The store is the process's,
//! so each test uses its own chats.

use super::*;
use serde_json::json;
use teams_cli::api;
use teams_cli::test_support::{MockServer, Reply};

const CHAT_SVC: &str = "https://amer.ng.msg.teams.microsoft.com";

fn back(html: &str) -> EditBack {
    EditBack {
        html: html.into(),
        quote: r#"{"id":"1797000000000"}"#.into(),
        media: "[]".into(),
        importance: "high".into(),
        extras: r#"{"importance":"high","clipBox":{"id":"0-wus-d1-clip","url":"https://us-api.asm.skype.com/v1/objects/0-wus-d1-clip"}}"#.into(),
        session: teams_cli::auth::session(),
    }
}

/// The chat service for `chat`'s messages: the message as it is, and an
/// edit answered `status`.
fn serve_edit(server: &MockServer, status: u16) {
    let at = format!("{CHAT_SVC}/v1/users/ME/conversations/");
    server.on("GET", &at, |_| {
        Reply::json(
            200,
            json!({"id": "1797000000001", "messagetype": "RichText/Html",
                "content": "<p>before</p>", "properties": {}}),
        )
    });
    server.on("PUT", &at, move |_| {
        Reply::json(status, json!({})).header("retry-after", "0")
    });
}

async fn edit(
    client: &teams_cli::api::client::TeamsClient,
    chat: &str,
    id: &str,
) -> anyhow::Result<()> {
    api::messages::edit_message_html(client, chat, id, "<p>after</p>", None, None).await
}

// (One test: a sign-out empties the whole store, which another test running
// beside it would see.)
#[tokio::test]
async fn an_edit_not_saved_is_kept_until_saved_cancelled_or_signed_out() {
    let (chat, id) = ("19:edit-1012-a@thread.v2", "1797000000001");
    // Throttled: the service answers 429.
    let server = MockServer::start();
    let client = server.sign_in();
    serve_edit(&server, 429);
    let r = edit(&client, chat, id).await;
    assert!(format!("{:#}", r.as_ref().unwrap_err()).contains("HTTP 429"));
    assert!(settle(chat, id, back("<p>after</p>"), &r));
    assert_eq!(draft(chat, id), Some(back("<p>after</p>")));
    // Never for another chat or another message.
    assert_eq!(draft("19:edit-1012-other@thread.v2", id), None);
    assert_eq!(draft(chat, "1797000000002"), None);

    // No network: the service can't be reached. The newer text is kept.
    let server = MockServer::start();
    let client = server.sign_in();
    drop(server);
    let r = edit(&client, chat, id).await;
    assert!(!format!("{:#}", r.as_ref().unwrap_err()).contains("HTTP "));
    assert!(settle(chat, id, back("<p>after, again</p>"), &r));
    assert_eq!(draft(chat, id), Some(back("<p>after, again</p>")));

    // Saved at last: the draft goes, and no one is told.
    let server = MockServer::start();
    let client = server.sign_in();
    serve_edit(&server, 200);
    let r = edit(&client, chat, id).await;
    assert!(r.is_ok(), "{r:?}");
    assert!(!settle(chat, id, back("<p>after, again</p>"), &r));
    assert_eq!(draft(chat, id), None);

    // A cancelled edit leaves no draft.
    keep(chat, id, back("<p>mine</p>"));
    drop_draft(chat, id);
    assert_eq!(draft(chat, id), None);
    // Signed out, the next account (signed in here, or in this process
    // after it) never sees the last one's text.
    keep(chat, id, back("<p>mine</p>"));
    clear();
    assert_eq!(draft(chat, id), None);
    // An edit begun before that sign-out and failing after it is the last
    // account's: nothing kept, and no one told.
    let late = EditBack {
        session: teams_cli::auth::session().wrapping_add(1),
        ..back("<p>the last account's</p>")
    };
    let server = MockServer::start();
    let client = server.sign_in();
    serve_edit(&server, 429);
    let r = edit(&client, chat, id).await;
    assert!(r.is_err());
    assert!(!settle(chat, id, late, &r));
    assert_eq!(draft(chat, id), None);
    // (Nothing is kept without a chat or a message to keep it for.)
    keep("", id, back("<p>x</p>"));
    keep(chat, "", back("<p>x</p>"));
    assert_eq!(draft("", id), None);
    assert_eq!(draft(chat, ""), None);
}

/// An edit's kept quote is the one rebuilt from the stored message (its
/// author and text as received), in the box's quote form; none is empty,
/// which the box reads as no quote.
#[test]
fn an_edits_kept_quote_is_the_stored_messages() {
    let q = api::messages::Quote {
        message_id: "1797000000004".into(),
        sender_mri: "8:orgid:00000000-0000-0000-0000-0000000000a1".into(),
        sender_name: "Ann Lee".into(),
        preview: "the plan".into(),
    };
    let kept: serde_json::Value = serde_json::from_str(&kept_quote(&Some(q.clone()))).unwrap();
    assert_eq!(
        kept,
        json!({ "message_id": "1797000000004",
            "sender_mri": "8:orgid:00000000-0000-0000-0000-0000000000a1",
            "sender_name": "Ann Lee", "preview": "the plan" })
    );
    let back: api::messages::Quote = serde_json::from_value(kept).unwrap();
    assert_eq!(back, q);
    assert_eq!(kept_quote(&None), "");
}
