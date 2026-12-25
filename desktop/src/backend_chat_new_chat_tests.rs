// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A new chat's answer (TASK-0946): every start_external_chat and
//! create_group_chat request is answered once with new_chat_answered, from
//! what Teams' services said (made, refused or failed), and a made chat is
//! announced in NEW_CHAT_MADE_ORDER: open before its answer, listed after.
//! The QML tests' fake backend must follow the same order, or they'd pass
//! against a backend that doesn't exist (as they once did, with the row
//! there at once).

use super::{
    NEW_CHAT_MADE, NEW_CHAT_MADE_ORDER, NewChatAnswer, NewChatStep, made_external_chat,
    made_group_chat, new_chat_steps,
};
use serde_json::json;
use teams_cli::test_support::MockServer;

const CHAT_SVC: &str = "https://amer.ng.msg.teams.microsoft.com";

/// Each step's name in the QML fakes (desktop/tests/tst_call_in_one_on_one.qml,
/// tst_new_chat_first_messages.qml).
fn qml_name(step: NewChatStep) -> &'static str {
    match step {
        NewChatStep::Select => "select",
        NewChatStep::Created => "groupChatCreated",
        NewChatStep::Answered => "newChatAnswered",
        NewChatStep::Reload => "reloadChats",
        NewChatStep::Refused => "newChatRefused",
        NewChatStep::Status => "status",
    }
}

fn at(step: NewChatStep) -> usize {
    NEW_CHAT_MADE_ORDER
        .iter()
        .position(|s| *s == step)
        .expect("every step is announced")
}

#[test]
fn a_made_chat_is_open_before_its_answer_and_listed_after() {
    assert!(at(NewChatStep::Select) < at(NewChatStep::Answered));
    assert!(at(NewChatStep::Created) < at(NewChatStep::Answered));
    assert!(at(NewChatStep::Answered) < at(NewChatStep::Reload));
    assert_eq!(NEW_CHAT_MADE, "made");
}

/// Made, refused or failed: each answer has new_chat_answered exactly once
/// (a request left unanswered kept a call or a first message waiting).
#[test]
fn every_answer_is_answered_once() {
    for answer in [
        NewChatAnswer::Made("19:new@thread.v2".into()),
        NewChatAnswer::Refused,
        NewChatAnswer::Failed("offline".into()),
        NewChatAnswer::Failed(String::new()),
    ] {
        let steps = new_chat_steps(&answer);
        let answered = steps
            .iter()
            .filter(|s| **s == NewChatStep::Answered)
            .count();
        assert_eq!(answered, 1, "{answer:?}: {steps:?}");
    }
    assert_eq!(
        new_chat_steps(&NewChatAnswer::Made("19:new@thread.v2".into())),
        &NEW_CHAT_MADE_ORDER
    );
    // A refusal is shown (new_chat_refused) before it's answered.
    assert_eq!(
        new_chat_steps(&NewChatAnswer::Refused),
        &[NewChatStep::Refused, NewChatStep::Answered]
    );
}

#[test]
fn the_services_answer_makes_the_outcome() {
    assert_eq!(
        NewChatAnswer::of(Ok("19:new@thread.v2".into())),
        NewChatAnswer::Made("19:new@thread.v2".into())
    );
    assert_eq!(
        NewChatAnswer::of(Err(teams_cli::api::ChatRefused.into())),
        NewChatAnswer::Refused
    );
    assert!(matches!(
        NewChatAnswer::of(Err(anyhow::anyhow!("offline"))),
        NewChatAnswer::Failed(e) if !e.is_empty()
    ));
}

/// create_group_chat's request against the chat service (Codex on #849: a
/// group's answer was missing): made as the thread the service names, or
/// failed when it can't make it, or the first message doesn't go.
#[tokio::test]
async fn a_group_chat_is_answered_made_or_failed() {
    let server = MockServer::start();
    let client = server.sign_in();
    let members = vec![
        "8:orgid:00000000-0000-0000-0000-0000000952a1".to_string(),
        "8:orgid:00000000-0000-0000-0000-0000000952b2".to_string(),
    ];
    let threads = format!("{CHAT_SVC}/v1/threads");
    server.json(
        "POST",
        &threads,
        201,
        json!({ "id": "19:grp0952@thread.v2" }),
    );
    assert_eq!(
        made_group_chat(&client, &members, "OST TEST", "").await,
        NewChatAnswer::Made("19:grp0952@thread.v2".into())
    );
    // The first message can't be sent: not made, as far as it's concerned.
    let failed = made_group_chat(&client, &members, "OST TEST", "hi").await;
    assert!(matches!(failed, NewChatAnswer::Failed(_)), "{failed:?}");

    let server = MockServer::start();
    let client = server.sign_in();
    server.json("POST", &threads, 500, json!({}));
    let failed = made_group_chat(&client, &members, "OST TEST", "").await;
    assert!(matches!(failed, NewChatAnswer::Failed(_)), "{failed:?}");
}

/// start_external_chat's request: made with a Teams free person, failed when
/// the chat service can't.
#[tokio::test]
async fn a_teams_free_chat_is_answered_made_or_failed() {
    let server = MockServer::start();
    let client = server.sign_in();
    let me = client.self_mri().unwrap_or_default();
    let threads = format!("{CHAT_SVC}/v1/threads");
    server.json(
        "POST",
        &threads,
        201,
        json!({ "id": "19:ext0946@thread.v2" }),
    );
    assert_eq!(
        made_external_chat(&client, &me, "8:live:ost0946friend").await,
        NewChatAnswer::Made("19:ext0946@thread.v2".into())
    );
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("POST", &threads, 503, json!({}));
    let failed = made_external_chat(&client, &me, "8:live:ost0946friend").await;
    assert!(matches!(failed, NewChatAnswer::Failed(_)), "{failed:?}");
}

#[test]
fn the_qml_fake_backends_announce_in_the_same_order() {
    let names: Vec<String> = NEW_CHAT_MADE_ORDER
        .iter()
        .map(|s| format!("\"{}\"", qml_name(*s)))
        .collect();
    let line = format!("readonly property var madeOrder: [{}]", names.join(", "));
    for (file, fake) in [
        (
            "tst_call_in_one_on_one.qml",
            include_str!("../tests/tst_call_in_one_on_one.qml"),
        ),
        (
            "tst_new_chat_first_messages.qml",
            include_str!("../tests/tst_new_chat_first_messages.qml"),
        ),
    ] {
        assert!(
            fake.contains(&line),
            "{file}'s fake must announce a made chat as ChatBackend does: {line}"
        );
    }
}
