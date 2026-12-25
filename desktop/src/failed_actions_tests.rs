// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A rename that fails, against the engine's local test server (TASK-1013):
//! throttled (429) and with no network.

use super::*;
use serde_json::json;
use teams_cli::api;
use teams_cli::test_support::{MockServer, Reply};

const CHAT_SVC: &str = "https://amer.ng.msg.teams.microsoft.com";
const CHAT: &str = "19:rename-1013@thread.v2";

/// The chat service's rename (`PUT /v1/threads/<chat>/properties?name=topic`)
/// answered `status`.
fn serve_rename(server: &MockServer, status: u16) {
    server.on("PUT", &format!("{CHAT_SVC}/v1/threads/"), move |_| {
        Reply::json(status, json!({})).header("retry-after", "0")
    });
}

fn cause(e: &anyhow::Error) -> String {
    api::client::display_error(e, 200)
}

async fn rename(client: &api::client::TeamsClient) -> anyhow::Result<()> {
    api::msgactions::set_chat_topic(client, CHAT, "New name").await
}

#[tokio::test]
async fn a_rename_that_fails_puts_the_name_back_and_the_typed_one_in_the_box() {
    // Throttled: the old name shows again, the typed one goes back in the
    // box, and the notice names the rename.
    let server = MockServer::start();
    let client = server.sign_in();
    serve_rename(&server, 429);
    let r = rename(&client).await;
    assert!(r.is_err());
    let after = after_rename(
        CHAT,
        Some("Old name"),
        "New name",
        CHAT,
        "New name",
        &r,
        &cause,
    );
    let RenameAfter::BackInBox {
        name,
        typed,
        why,
        named,
    } = after
    else {
        panic!("{after:?}");
    };
    assert_eq!(
        (name.as_deref(), typed.as_str()),
        (Some("Old name"), "New name")
    );
    assert!(why.starts_with("Couldn't rename the chat: "), "{why}");
    assert!(why.len() > "Couldn't rename the chat: ".len(), "{why}");
    assert!(!why.contains("http") && !why.contains(CHAT), "{why}");
    assert!(
        named.starts_with("Couldn't rename the chat to \u{201c}New name\u{201d}: "),
        "{named}"
    );

    // No network: the same.
    let server = MockServer::start();
    let client = server.sign_in();
    drop(server);
    let r = rename(&client).await;
    assert!(r.is_err());
    assert!(matches!(
        after_rename(CHAT, Some("Old name"), "New name", CHAT, "New name", &r, &cause),
        RenameAfter::BackInBox { name: Some(ref n), ref typed, .. } if n == "Old name" && typed == "New name"
    ));

    // The header renamed since by someone else (a reload): it stays.
    assert!(matches!(
        after_rename(
            CHAT,
            Some("Old name"),
            "New name",
            CHAT,
            "Theirs",
            &r,
            &cause
        ),
        RenameAfter::BackInBox { name: None, .. }
    ));

    // A later rename on its way (this one isn't the latest): nothing goes
    // back, the line names the name.
    assert!(matches!(
        after_rename(CHAT, None, "New name", CHAT, "Newer name", &r, &cause),
        RenameAfter::Told { ref line } if line.starts_with("Couldn't rename the chat to \u{201c}New name\u{201d}: ")
    ));

    // Another chat open by now: nothing there changes; told by name.
    let after = after_rename(
        CHAT,
        Some("Old name"),
        "New name",
        "19:other@thread.v2",
        "Other",
        &r,
        &cause,
    );
    let RenameAfter::Told { line } = after else {
        panic!("{after:?}");
    };
    assert!(
        line.starts_with("Couldn't rename the chat to \u{201c}New name\u{201d}: "),
        "{line}"
    );

    // Saved: nothing comes back.
    let server = MockServer::start();
    let client = server.sign_in();
    serve_rename(&server, 200);
    let r = rename(&client).await;
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(
        after_rename(CHAT, None, "New name", CHAT, "New name", &r, &cause),
        RenameAfter::Saved
    );
}

/// Every request to the chat service's `<path>` (a prefix) by `method`
/// answered `status`.
fn serve(server: &MockServer, method: &str, path: &str, status: u16) {
    server.on(method, &format!("{CHAT_SVC}{path}"), move |_| {
        Reply::json(status, json!({})).header("retry-after", "0")
    });
}

/// A list change's request throttled, then with no network: each time the
/// line starts with `told` (the list is read back from the service, not put
/// back); saved, nothing. `request` makes the request against a client.
async fn fails_as<F, Fut>(what: Shown, method: &str, path: &str, told: &str, request: F)
where
    F: Fn(api::client::TeamsClient) -> Fut,
    Fut: std::future::Future<Output = anyhow::Result<()>>,
{
    let conversation = || {
        Reply::json(
            200,
            json!({ "id": CHAT, "lastMessage": { "id": "1700000000000", "clientmessageid": "8811" } }),
        )
    };
    let throttled = MockServer::start();
    serve(&throttled, method, path, 429);
    throttled.on(
        "GET",
        &format!("{CHAT_SVC}/v1/users/ME/conversations/"),
        move |_| conversation(),
    );
    let offline = MockServer::start();
    let offline_client = offline.sign_in();
    drop(offline);
    for (how, r) in [
        ("429", request(throttled.sign_in()).await),
        ("no network", request(offline_client).await),
    ] {
        assert!(r.is_err(), "{how}: {r:?}");
        let line = after_shown(what, &r, &cause).unwrap_or_else(|| panic!("{how}"));
        assert!(line.starts_with(&format!("{told}: ")), "{how}: {line}");
        assert!(line.len() > told.len() + 2, "{how}: {line}");
        assert!(
            !line.contains("http") && !line.contains(CHAT),
            "{how}: {line}"
        );
    }
    let saved = MockServer::start();
    serve(&saved, method, path, 200);
    saved.on(
        "GET",
        &format!("{CHAT_SVC}/v1/users/ME/conversations/"),
        move |_| conversation(),
    );
    let r = request(saved.sign_in()).await;
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(after_shown(what, &r, &cause), None);
}

/// Read receipts saved `on` against a server that answers `status` (0: no
/// network).
async fn save_receipts(on: bool, status: u16) -> anyhow::Result<()> {
    let server = MockServer::start();
    serve(&server, "PUT", "/v1/users/ME/properties", status);
    let client = server.sign_in();
    if status == 0 {
        drop(server);
    }
    api::messages::set_read_receipts_enabled(&client, on).await
}

#[tokio::test]
async fn read_receipts_not_saved_go_back_to_what_the_service_has() {
    // One toggle, throttled or offline: back to the loaded value.
    for status in [429, 0] {
        for on in [true, false] {
            let mut t = Confirmed::new(!on);
            let n = t.change();
            let r = save_receipts(on, status).await;
            assert!(r.is_err(), "{status}");
            assert_eq!(t.settled(n, on, r.is_ok()), Some(!on), "{status} {on}");
            assert!(t.idle());
        }
    }
    // Saved: it stands.
    let mut t = Confirmed::new(true);
    let n = t.change();
    let r = save_receipts(false, 200).await;
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(t.settled(n, false, true), None);

    // On (saved), off, on again, both saves failing, in either order:
    // back to on, as the service has it, never to the off only shown.
    for second_first in [false, true] {
        let mut t = Confirmed::new(true);
        let (off, on) = (t.change(), t.change());
        let (r_off, r_on) = (
            save_receipts(false, 429).await,
            save_receipts(true, 0).await,
        );
        let shown = if second_first {
            [
                t.settled(on, true, r_on.is_ok()),
                t.settled(off, false, r_off.is_ok()),
            ]
        } else {
            [
                t.settled(off, false, r_off.is_ok()),
                t.settled(on, true, r_on.is_ok()),
            ]
        };
        let back: Vec<bool> = shown.into_iter().flatten().collect();
        assert_eq!(back, vec![true], "second first: {second_first}");
    }

    // The first fails, the second is saved, in either order: nothing goes
    // back; the saved one stands.
    for second_first in [false, true] {
        let mut t = Confirmed::new(true);
        let (off, on) = (t.change(), t.change());
        let (r_off, r_on) = (
            save_receipts(false, 429).await,
            save_receipts(true, 200).await,
        );
        let shown = if second_first {
            [
                t.settled(on, true, r_on.is_ok()),
                t.settled(off, false, r_off.is_ok()),
            ]
        } else {
            [
                t.settled(off, false, r_off.is_ok()),
                t.settled(on, true, r_on.is_ok()),
            ]
        };
        assert_eq!(shown, [None, None], "second first: {second_first}");
        // A third toggle that fails goes back to the saved on.
        let n = t.change();
        assert_eq!(t.settled(n, false, false), Some(true));
    }

    // The first saved after the second failed and went back: the first's
    // value is the service's now, and shows.
    let mut t = Confirmed::new(true);
    let (off, on) = (t.change(), t.change());
    assert_eq!(t.settled(on, true, false), Some(true));
    assert_eq!(t.settled(off, false, true), Some(false));
    // Loaded again: that stands over everything before it.
    t.loaded(true);
    let n = t.change();
    assert_eq!(t.settled(n, false, false), Some(true));
}

#[tokio::test]
async fn two_renames_that_fail_go_back_to_the_name_the_service_has() {
    // A to B to C, both failing, in either order: the header goes back to
    // A, never to B (only shown); the first to answer, not the latest,
    // only says so.
    for second_first in [false, true] {
        let mut t = Confirmed::new("A".to_string());
        let (b, c) = (t.change(), t.change());
        let server = MockServer::start();
        serve_rename(&server, 429);
        let client = server.sign_in();
        let r = rename(&client).await;
        assert!(r.is_err());
        let back = |t: &mut Confirmed<String>, n: u64, name: &str| {
            let back = t.settled(n, name.to_string(), false);
            after_rename(CHAT, back.as_deref(), name, CHAT, "C", &r, &cause)
        };
        let (first, second) = if second_first {
            (back(&mut t, c, "C"), back(&mut t, b, "B"))
        } else {
            (back(&mut t, b, "B"), back(&mut t, c, "C"))
        };
        let (latest, earlier) = if second_first {
            (first, second)
        } else {
            (second, first)
        };
        assert!(
            matches!(latest, RenameAfter::BackInBox { name: Some(ref n), ref typed, .. } if n == "A" && typed == "C"),
            "{latest:?}"
        );
        assert!(
            matches!(earlier, RenameAfter::Told { ref line } if line.contains("\u{201c}B\u{201d}")),
            "{earlier:?}"
        );
        assert!(t.idle());
    }
    // B fails, C is saved: nothing goes back, C stands.
    let mut t = Confirmed::new("A".to_string());
    let (b, c) = (t.change(), t.change());
    assert_eq!(t.settled(b, "B".into(), false), None);
    assert_eq!(t.settled(c, "C".into(), true), None);
    let n = t.change();
    assert_eq!(t.settled(n, "D".into(), false).as_deref(), Some("C"));
}

#[tokio::test]
async fn a_chat_or_message_not_marked_read_or_unread_says_so() {
    fails_as(
        Shown::ChatUnread(true),
        "PUT",
        "/v1/users/ME/conversations/",
        "Couldn't mark the chat as unread",
        |c| async move { api::messages::mark_chat_unread_from_latest(&c, CHAT).await },
    )
    .await;
    fails_as(
        Shown::ChatUnread(false),
        "PUT",
        "/v1/users/ME/conversations/",
        "Couldn't mark the chat as read",
        |c| async move { api::messages::mark_chat_read_to_latest(&c, CHAT).await },
    )
    .await;
    fails_as(
        Shown::MessageUnread,
        "PUT",
        "/v1/users/ME/conversations/",
        "Couldn't mark the message as unread",
        |c| async move { api::msgactions::mark_unread(&c, CHAT, 1_700_000_000_000, "8811").await },
    )
    .await;
}

#[tokio::test]
async fn a_chat_not_hidden_or_unhidden_says_so() {
    for (hidden, told) in [
        (true, "Couldn't hide the chat"),
        (false, "Couldn't unhide the chat"),
    ] {
        fails_as(
            Shown::ChatHidden(hidden),
            "PUT",
            "/v1/users/ME/conversations/",
            told,
            move |c| async move { api::msgactions::set_chat_hidden(&c, CHAT, hidden).await },
        )
        .await;
    }
}

#[tokio::test]
async fn a_reaction_not_sent_says_whether_it_was_added_or_taken_off() {
    let react = |c: api::client::TeamsClient, on: bool| async move {
        api::messages::set_reaction(&c, CHAT, "1700000000000", "like", on).await
    };
    for status in [429, 503] {
        let server = MockServer::start();
        serve(&server, "PUT", "/v1/users/ME/conversations/", status);
        serve(&server, "DELETE", "/v1/users/ME/conversations/", status);
        for (on, action) in [
            (true, "Couldn't add your reaction: "),
            (false, "Couldn't remove your reaction: "),
        ] {
            let e = react(server.sign_in(), on).await.unwrap_err();
            let line = reaction_not_sent(on, &e, &cause);
            assert!(line.starts_with(action), "{status}: {line}");
            assert!(line.len() > action.len(), "{status}: {line}");
            assert!(!line.contains("http") && !line.contains(CHAT), "{line}");
        }
    }
    // No network: the same.
    let server = MockServer::start();
    let client = server.sign_in();
    drop(server);
    let e = react(client, true).await.unwrap_err();
    assert!(
        reaction_not_sent(true, &e, &cause).starts_with("Couldn't add your reaction: "),
        "{e:#}"
    );
    // At the message's size limit: Teams' words.
    let server = MockServer::start();
    serve(&server, "PUT", "/v1/users/ME/conversations/", 413);
    let e = react(server.sign_in(), true).await.unwrap_err();
    assert_eq!(
        reaction_not_sent(true, &e, &cause),
        "Current message size limit reached. We can't add any more reactions."
    );
}

#[tokio::test]
async fn the_busy_notice_says_which_action_it_refused() {
    let every = [
        Refused::Contact("add", true),
        Refused::Contact("edit", true),
        Refused::Contact("delete", true),
        Refused::Contact("favorite", true),
        Refused::Contact("favorite", false),
        Refused::Contact("speedDial", true),
        Refused::Contact("speedDial", false),
        Refused::Contact("tflBlock", true),
        Refused::Contact("tflBlock", false),
        Refused::Contact("tflDelete", true),
        Refused::Contact("tflForget", true),
        Refused::Contact("tflAdd", true),
        Refused::Contact("category", true),
        Refused::Contact("category", false),
        Refused::ChatMute(true),
        Refused::ChatMute(false),
        Refused::ChatRequest("accept"),
        Refused::ChatRequest("block"),
        Refused::CancelScheduled,
        Refused::ChannelFiles("upload"),
        Refused::ChannelFiles("folder"),
        Refused::ChannelFiles("delete"),
        Refused::DriveFavorite(true),
        Refused::DriveFavorite(false),
        Refused::DriveRestore,
        Refused::DrivePurge,
        Refused::DriveNewFolder,
        Refused::DriveDelete,
    ];
    // Each named op has its own words (not the catch-all's), and an action
    // and its undoing differ.
    for r in every {
        let a = r.action();
        assert!(a.starts_with("Couldn't ") && a.len() > 12, "{r:?}: {a}");
        assert!(
            !matches!(
                a,
                "Couldn't change the contact" | "Couldn't change the files"
            ),
            "{r:?}"
        );
    }
    for (on, off) in [
        (Refused::ChatMute(true), Refused::ChatMute(false)),
        (
            Refused::ChatRequest("accept"),
            Refused::ChatRequest("block"),
        ),
        (Refused::DriveFavorite(true), Refused::DriveFavorite(false)),
        (
            Refused::Contact("tflBlock", true),
            Refused::Contact("tflBlock", false),
        ),
    ] {
        assert_ne!(on.action(), off.action());
    }

    // Throttled (the busy notice itself) and with no network: the line is
    // the action, then the cause.
    let mute = |c: api::client::TeamsClient| async move {
        api::msgactions::set_chat_muted(&c, CHAT, true).await
    };
    let server = MockServer::start();
    serve(&server, "PUT", "/v1/users/ME/conversations/", 429);
    let busy = mute(server.sign_in()).await.unwrap_err();
    let offline = MockServer::start();
    let client = offline.sign_in();
    drop(offline);
    let gone = mute(client).await.unwrap_err();
    for e in [&busy, &gone] {
        for r in every {
            let line = r.line(e, &cause);
            assert_eq!(line, format!("{}: {}", r.action(), cause(e)), "{r:?}");
            assert!(!line.contains("http") && !line.contains(CHAT), "{line}");
        }
    }
    assert!(
        cause(&busy).starts_with("The service is busy"),
        "{}",
        cause(&busy)
    );
    assert_ne!(cause(&busy), cause(&gone));
}
