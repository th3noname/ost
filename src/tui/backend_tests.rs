// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The backend task against the test HTTPS server, and a channel-only
//! backend the other TUI tests drive the app with.

use super::*;
use crate::event_hub::{self, EventKind};
use crate::test_support::{MockServer, Reply};
use serde_json::json;
use std::time::Duration;

const CHAT_SVC: &str = "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/conversations/";

/// A backend with no task behind it: what the app sends is read from the
/// returned receiver.
pub(in crate::tui) fn channel_backend() -> (Backend, mpsc::UnboundedReceiver<BackendCommand>) {
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
    let (_resp_tx, resp_rx) = mpsc::unbounded_channel();
    (Backend { cmd_tx, resp_rx }, cmd_rx)
}

/// A command as text, for assertions.
pub(in crate::tui) fn describe(cmd: &BackendCommand) -> String {
    match cmd {
        BackendCommand::LoadTeams => "LoadTeams".into(),
        BackendCommand::LoadChats { limit } => format!("LoadChats {limit}"),
        BackendCommand::LoadMessages { chat_id, limit } => {
            format!("LoadMessages {chat_id} {limit}")
        }
        BackendCommand::SendMessage { chat_id, message } => {
            format!("SendMessage {chat_id} {message}")
        }
        BackendCommand::LoadUserInfo => "LoadUserInfo".into(),
        BackendCommand::LoadPresence => "LoadPresence".into(),
        BackendCommand::MarkRead { chat_id } => format!("MarkRead {chat_id}"),
    }
}

/// Everything sent so far, as text.
pub(in crate::tui) fn sent(rx: &mut mpsc::UnboundedReceiver<BackendCommand>) -> Vec<String> {
    let mut out = Vec::new();
    while let Ok(cmd) = rx.try_recv() {
        out.push(describe(&cmd));
    }
    out
}

/// The next answer to a command (push events other tests publish on the
/// shared hub are skipped).
async fn reply(backend: &mut Backend) -> BackendResponse {
    loop {
        let r = tokio::time::timeout(Duration::from_secs(30), backend.recv())
            .await
            .expect("an answer in time")
            .expect("the backend is running");
        match r {
            BackendResponse::Push { .. }
            | BackendResponse::PushConnected
            | BackendResponse::PushLagged
            | BackendResponse::ChatNamesLeft => continue,
            other => return other,
        }
    }
}

/// Waits until the server has seen a request whose URL starts with
/// `prefix` and contains `part`.
async fn wait_for_request(
    server: &MockServer,
    prefix: &str,
    part: &str,
) -> crate::test_support::Request {
    for _ in 0..300 {
        if let Some(r) = server
            .requests_to(prefix)
            .into_iter()
            .find(|r| r.url.contains(part))
        {
            return r;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("no request to {prefix}…{part}: {:?}", server.requests());
}

#[test]
fn a_command_to_a_closed_backend_is_dropped_quietly() {
    let (backend, rx) = channel_backend();
    drop(rx);
    // Logged, not a panic.
    backend.send(BackendCommand::LoadTeams);
    let (backend, mut rx) = channel_backend();
    backend.send(BackendCommand::LoadChats { limit: 7 });
    backend.send(BackendCommand::MarkRead {
        chat_id: "19:x".into(),
    });
    assert_eq!(sent(&mut rx), ["LoadChats 7", "MarkRead 19:x"]);
}

#[tokio::test]
async fn without_a_sign_in_the_backend_reports_it_and_closes() {
    let server = MockServer::start();
    // A profile with no tokens at all.
    server.sign_in_with(crate::config::Config::default());
    let mut backend = Backend::start();
    backend.send(BackendCommand::LoadTeams);
    match tokio::time::timeout(Duration::from_secs(30), backend.recv())
        .await
        .unwrap()
    {
        Some(BackendResponse::ClientError(msg)) => {
            assert!(msg.contains("teams-cli login"), "{msg}")
        }
        _ => panic!("expected a client error"),
    }
    // The task is gone: its channel closes.
    let end = tokio::time::timeout(Duration::from_secs(30), backend.recv())
        .await
        .unwrap();
    assert!(end.is_none());
    assert!(server.requests().is_empty(), "nothing is asked for");
}

#[tokio::test]
async fn user_info_and_presence_come_from_graph() {
    let server = MockServer::start();
    server.sign_in();
    server.json(
        "GET",
        "https://graph.microsoft.com/v1.0/me",
        200,
        json!({"id": crate::test_support::ME_OID, "displayName": "Tui Tester", "mail": "t@example.test"}),
    );
    server.json(
        "GET",
        "https://graph.microsoft.com/v1.0/me/presence",
        200,
        json!({"availability": "Busy", "activity": "InACall"}),
    );
    let mut backend = Backend::start();

    backend.send(BackendCommand::LoadUserInfo);
    match reply(&mut backend).await {
        BackendResponse::UserInfo(Ok(info)) => {
            assert_eq!(info.display_name, "Tui Tester");
            assert_eq!(info.mail.as_deref(), Some("t@example.test"));
        }
        _ => panic!("expected user info"),
    }

    backend.send(BackendCommand::LoadPresence);
    match reply(&mut backend).await {
        BackendResponse::Presence(Ok(p)) => {
            assert_eq!(p.availability, "Busy");
            assert_eq!(p.activity, "InACall");
        }
        _ => panic!("expected presence"),
    }
    let me = server.requests_to("https://graph.microsoft.com/v1.0/me");
    assert!(
        me.iter()
            .all(|r| r.header("authorization") == Some("Bearer test-graph"))
    );
}

#[tokio::test]
async fn messages_are_read_and_sent_on_the_chat_service() {
    let server = MockServer::start();
    server.sign_in();
    server.json(
        "GET",
        CHAT_SVC,
        200,
        json!({"messages": [{
            "id": "1700000000000",
            "clientmessageid": "c1",
            "messagetype": "RichText/Html",
            "content": "<p>hello from the mock</p>",
            "imdisplayname": "Alice",
            "from": "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/contacts/8:orgid:alice",
            "originalarrivaltime": "2026-11-20T10:00:00.000Z",
            "composetime": "2026-11-20T10:00:00.000Z"
        }]}),
    );
    server.on("POST", CHAT_SVC, |req| {
        assert_eq!(req.json()["content"], "<p>hi &amp; bye</p>");
        Reply::json(201, json!({"OriginalArrivalTime": 1}))
    });
    let mut backend = Backend::start();

    backend.send(BackendCommand::LoadMessages {
        chat_id: "19:tui@thread.v2".into(),
        limit: 50,
    });
    match reply(&mut backend).await {
        BackendResponse::Messages { chat_id, result } => {
            assert_eq!(chat_id, "19:tui@thread.v2");
            let msgs = result.expect("messages");
            assert!(
                msgs.iter()
                    .any(|m| m.content.contains("hello from the mock")),
                "{:?}",
                msgs.iter().map(|m| &m.content).collect::<Vec<_>>()
            );
        }
        _ => panic!("expected messages"),
    }

    backend.send(BackendCommand::SendMessage {
        chat_id: "19:tui@thread.v2".into(),
        message: "hi & bye".into(),
    });
    match reply(&mut backend).await {
        BackendResponse::MessageSent(r) => r.expect("sent"),
        _ => panic!("expected a send result"),
    }
    let posts: Vec<_> = server
        .requests_to(CHAT_SVC)
        .into_iter()
        .filter(|r| r.method == "POST")
        .collect();
    assert_eq!(posts.len(), 1);
    assert!(posts[0].url.ends_with("/messages"), "{}", posts[0].url);
    assert_eq!(
        posts[0].header("authentication"),
        Some("skypetoken=test-skype")
    );
}

#[tokio::test]
async fn failures_come_back_as_errors() {
    let server = MockServer::start();
    server.sign_in();
    // No routes: every service answers 404.
    let mut backend = Backend::start();
    backend.send(BackendCommand::LoadMessages {
        chat_id: "19:gone@thread.v2".into(),
        limit: 50,
    });
    match reply(&mut backend).await {
        BackendResponse::Messages { chat_id, result } => {
            assert_eq!(chat_id, "19:gone@thread.v2");
            assert!(result.is_err());
        }
        _ => panic!("expected messages"),
    }
    backend.send(BackendCommand::SendMessage {
        chat_id: "19:gone@thread.v2".into(),
        message: "x".into(),
    });
    assert!(matches!(
        reply(&mut backend).await,
        BackendResponse::MessageSent(Err(_))
    ));
    backend.send(BackendCommand::LoadPresence);
    assert!(matches!(
        reply(&mut backend).await,
        BackendResponse::Presence(Err(_))
    ));
    backend.send(BackendCommand::LoadUserInfo);
    assert!(matches!(
        reply(&mut backend).await,
        BackendResponse::UserInfo(Err(_))
    ));
    backend.send(BackendCommand::LoadTeams);
    assert!(matches!(
        reply(&mut backend).await,
        BackendResponse::Teams(_)
    ));
    backend.send(BackendCommand::LoadChats { limit: 50 });
    assert!(matches!(
        reply(&mut backend).await,
        BackendResponse::Chats(_)
    ));
    assert!(
        !server
            .requests_to("https://teams.microsoft.com/api/csa/")
            .is_empty(),
        "the lists are read from Teams' chat list"
    );
}

#[tokio::test]
async fn mark_read_moves_the_horizon_to_the_newest_message() {
    let server = MockServer::start();
    server.sign_in();
    server.json(
        "GET",
        CHAT_SVC,
        200,
        json!({"lastMessage": {"id": "1700000000123", "clientmessageid": "c9"}}),
    );
    server.json("PUT", CHAT_SVC, 200, json!({}));
    let backend = Backend::start();
    backend.send(BackendCommand::MarkRead {
        chat_id: "19:read@thread.v2".into(),
    });
    let put = wait_for_request(&server, CHAT_SVC, "consumptionhorizon").await;
    assert_eq!(put.method, "PUT");
    let horizon = put.json()["consumptionhorizon"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(horizon.starts_with("1700000000123;"), "{horizon}");
    assert!(horizon.ends_with(";c9"), "{horizon}");

    // A failure is only logged: the backend keeps going.
    server.json("GET", CHAT_SVC, 404, json!({}));
    backend.send(BackendCommand::MarkRead {
        chat_id: "19:other@thread.v2".into(),
    });
    wait_for_request(&server, CHAT_SVC, "other").await;
}

#[tokio::test]
async fn pushed_chat_events_reach_the_tui() {
    let server = MockServer::start();
    server.sign_in();
    server.json(
        "GET",
        "https://graph.microsoft.com/v1.0/me/presence",
        200,
        json!({"availability": "Available", "activity": "Available"}),
    );
    let mut backend = Backend::start();
    // Once an answer is back, the push listener is subscribed.
    backend.send(BackendCommand::LoadPresence);
    assert!(matches!(
        reply(&mut backend).await,
        BackendResponse::Presence(Ok(_))
    ));

    let conv = "19:tui-push-marker@thread.v2";
    let event = |from: &str| {
        format!(
            r#"{{"resourceType":"NewMessage","resourceLink":"https://x/v1/users/ME/conversations/{conv}/messages/2","resource":{{"id":"2","messagetype":"Text","content":"hi","from":"https://x/v1/users/ME/contacts/{from}","conversationLink":"https://x/v1/users/ME/conversations/{conv}"}}}}"#
        )
    };
    // Calls and events without a conversation are not for the TUI.
    event_hub::publish(EventKind::Call, "{}".into());
    event_hub::publish(EventKind::Chat, "{}".into());
    event_hub::publish(EventKind::Connected, String::new());
    let me = format!("8:orgid:{}", crate::test_support::ME_OID);
    event_hub::publish(EventKind::Chat, event(&me));
    event_hub::publish(EventKind::Chat, event("8:orgid:someone-else"));

    let mut connected = false;
    let mut pushes = Vec::new();
    while pushes.len() < 2 {
        let r = tokio::time::timeout(Duration::from_secs(30), backend.recv())
            .await
            .expect("pushes in time")
            .expect("running");
        match r {
            BackendResponse::PushConnected => connected = true,
            BackendResponse::Push {
                changed,
                new_from_others,
            } if changed.iter().any(|c| c == conv) => pushes.push(new_from_others),
            _ => {}
        }
    }
    assert!(connected);
    assert!(pushes[0].is_empty(), "your own message: {:?}", pushes[0]);
    assert_eq!(pushes[1], [conv.to_string()]);
    // (Overflowing the hub to see PushLagged would evict other tests'
    // events from the process-wide hub, so it isn't done here.)
}
