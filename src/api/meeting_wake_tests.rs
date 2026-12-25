// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Teams 26334's answers to what you do in a meeting chat (TASK-0894):
//! the rule for each act in each RSVP mode, its flags, what's kept, and the
//! property writes against the local test server (src/test_support.rs).

use super::*;
use crate::api::chat::{MEETINGS_MANUALLY_UNMUTED, MEETINGS_USER_IS_INVITED_TO};
use crate::test_support::MockServer;
use serde_json::json;

const CHAT: &str = "https://amer.ng.msg.teams.microsoft.com";

/// A meeting chat whose alerts say nothing, with your RSVP.
fn chat(rsvp: Option<&str>) -> ChatState {
    ChatState {
        rsvp: rsvp.map(str::to_string),
        ..Default::default()
    }
}

const fn w(unmute: bool, unhide: bool) -> Wake {
    Wake { unmute, unhide }
}

const MODES: [RsvpMode; 4] = [
    RsvpMode::Legacy,
    RsvpMode::V1,
    RsvpMode::V2,
    RsvpMode::V2Declined,
];

#[test]
fn a_send_unmutes_as_the_chats_mode_and_your_settings_muted_it() {
    // Teams' defaults: v2's switches Accepted, Tentative and Follow on;
    // v1's accepted meetings Unmute, tentative ones "Mute until I join or
    // send a message"; legacy's that too.
    let s = MeetingChatSettings::default();
    let send = |mode, rsvp| wake_for(Act::Send, &chat(rsvp), mode, &s);
    // v2: by your RSVP's switch; a declined meeting's chat not unmuted,
    // only listed again.
    assert_eq!(send(RsvpMode::V2, Some("Accepted")), w(false, false));
    assert_eq!(send(RsvpMode::V2, Some("Tentative")), w(false, false));
    assert_eq!(send(RsvpMode::V2, Some("Follow")), w(false, false));
    assert_eq!(send(RsvpMode::V2, Some("None")), w(true, false));
    assert_eq!(send(RsvpMode::V2, None), w(true, false));
    assert_eq!(send(RsvpMode::V2, Some("Declined")), w(false, true));
    // v2Declined: a declined meeting's chat by its own switch (off).
    assert_eq!(send(RsvpMode::V2Declined, Some("Declined")), w(true, true));
    assert_eq!(
        send(RsvpMode::V2Declined, Some("Accepted")),
        w(false, false)
    );
    // v1: Accepted by accepted meetings' value (Unmute: nothing), Declined
    // and Follow never, anything else by tentative meetings' value.
    assert_eq!(send(RsvpMode::V1, Some("Accepted")), w(false, false));
    assert_eq!(send(RsvpMode::V1, Some("Tentative")), w(true, false));
    assert_eq!(send(RsvpMode::V1, Some("None")), w(true, false));
    assert_eq!(send(RsvpMode::V1, None), w(true, false));
    assert_eq!(send(RsvpMode::V1, Some("Follow")), w(false, false));
    assert_eq!(send(RsvpMode::V1, Some("Declined")), w(false, true));
    // legacy: by meetingChatNotification, whatever your RSVP.
    for rsvp in [Some("Accepted"), Some("Follow"), None] {
        assert_eq!(send(RsvpMode::Legacy, rsvp), w(true, false));
    }
    assert_eq!(send(RsvpMode::Legacy, Some("Declined")), w(true, true));

    // Your own settings.
    let s = MeetingChatSettings {
        for_accepted: MEETINGS_USER_PARTICIPATES_IN,
        for_tentative: MEETINGS_USER_IS_INVITED_TO,
        meeting_chat_notification: MEETINGS_MANUALLY_UNMUTED,
        accepted: false,
        no_response: true,
        declined: true,
        ..Default::default()
    };
    let send = |mode, rsvp| wake_for(Act::Send, &chat(rsvp), mode, &s);
    assert_eq!(send(RsvpMode::V1, Some("Accepted")), w(true, false));
    assert_eq!(send(RsvpMode::V1, Some("Tentative")), w(false, false));
    // ("Mute" isn't "Mute until I join or send a message": still muted.)
    assert_eq!(send(RsvpMode::Legacy, Some("Accepted")), w(false, false));
    assert_eq!(send(RsvpMode::V2, Some("Accepted")), w(true, false));
    assert_eq!(send(RsvpMode::V2, Some("None")), w(false, false));
    assert_eq!(send(RsvpMode::V2Declined, Some("Declined")), w(false, true));
}

#[test]
fn a_chat_whose_alerts_say_something_is_only_listed_again() {
    let s = MeetingChatSettings::default();
    for mode in MODES {
        for act in [Act::Send, Act::Join] {
            let mut c = chat(Some("Tentative"));
            c.alerts_set = true;
            assert_eq!(
                wake_for(act, &c, mode, &s),
                w(false, false),
                "{mode:?} {act:?}"
            );
            // A declined meeting's chat with no unhide time: listed again.
            c.rsvp = Some("Declined".into());
            assert_eq!(
                wake_for(act, &c, mode, &s),
                w(false, true),
                "{mode:?} {act:?}"
            );
            // Once it has one: nothing.
            c.unhide_ms = 1_797_000_000_000;
            assert_eq!(
                wake_for(act, &c, mode, &s),
                w(false, false),
                "{mode:?} {act:?}"
            );
        }
    }
}

#[test]
fn a_join_also_unmutes_declined_and_follow_in_v1_and_a_live_chat() {
    let s = MeetingChatSettings::default();
    let join = |mode, c: &ChatState| wake_for(Act::Join, c, mode, &s);
    assert_eq!(join(RsvpMode::V1, &chat(Some("Declined"))), w(true, true));
    assert_eq!(join(RsvpMode::V1, &chat(Some("Follow"))), w(true, false));
    assert_eq!(join(RsvpMode::V1, &chat(Some("Accepted"))), w(false, false));
    assert_eq!(join(RsvpMode::V1, &chat(Some("Tentative"))), w(true, false));
    // (v2 as the send: a declined meeting's chat stays muted.)
    assert_eq!(join(RsvpMode::V2, &chat(Some("Declined"))), w(false, true));
    assert_eq!(join(RsvpMode::V2, &chat(Some("Follow"))), w(false, false));
    // A live chat: the send leaves it alone, the join doesn't.
    let mut live = chat(Some("Declined"));
    live.live_chat = true;
    assert_eq!(
        wake_for(Act::Send, &live, RsvpMode::V1, &s),
        w(false, false)
    );
    assert_eq!(join(RsvpMode::V1, &live), w(true, true));
}

#[test]
fn the_menu_and_a_mention_only_list_a_declined_meetings_chat_again() {
    let s = MeetingChatSettings::default();
    for mode in MODES {
        // The menu's unmute: a declined meeting's chat with no unhide time.
        let menu = |c: &ChatState| wake_for(Act::MenuUnmute, c, mode, &s);
        assert_eq!(menu(&chat(Some("Declined"))), w(false, true), "{mode:?}");
        assert_eq!(menu(&chat(Some("Tentative"))), w(false, false), "{mode:?}");
        let mut unhidden = chat(Some("Declined"));
        unhidden.unhide_ms = 5;
        assert_eq!(menu(&unhidden), w(false, false), "{mode:?}");
    }
    // A mention: a chat hidden as a declined meeting's (v1 and v2 only).
    let mention = |mode, c: &ChatState| wake_for(Act::Mention, c, mode, &s);
    let declined = chat(Some("Declined"));
    assert_eq!(mention(RsvpMode::V1, &declined), w(false, true));
    assert_eq!(mention(RsvpMode::V2, &declined), w(false, true));
    assert_eq!(mention(RsvpMode::V2Declined, &declined), w(false, false));
    assert_eq!(mention(RsvpMode::Legacy, &declined), w(false, false));
    assert_eq!(
        mention(RsvpMode::V1, &chat(Some("Accepted"))),
        w(false, false)
    );
    // Unhidden after it was hidden: listed already.
    let shown = ChatState {
        unhide_ms: 20,
        history_hidden_ms: 10,
        ..declined.clone()
    };
    assert_eq!(mention(RsvpMode::V1, &shown), w(false, false));
    // Hidden again after the unhide: listed again.
    let hidden_again = ChatState {
        unhide_ms: 10,
        history_hidden_ms: 20,
        ..declined
    };
    assert_eq!(mention(RsvpMode::V1, &hidden_again), w(false, true));
}

#[test]
fn teams_flags_say_whether_it_answers_at_all() {
    let none = |_: &str, _: &str| -> Option<serde_json::Value> { None };
    for act in [Act::Send, Act::Join, Act::MenuUnmute, Act::Mention] {
        assert!(enabled_from(act, &none, false), "{act:?}");
    }
    // The mention's flag is off in Teams' personal build.
    assert!(!enabled_from(Act::Mention, &none, true));
    assert!(enabled_from(Act::Send, &none, true));
    let off = |ns: &str, key: &str| {
        matches!(
            (ns, key),
            ("messaging", "enableMeetingChatAutoUnmute")
                | ("calling", "enableMeetingChatAutoUnmute")
                | (
                    "meetingConversation",
                    "enableMCRSVPMentionUnhidesDeclinedChat"
                )
        )
        .then_some(json!(false))
    };
    for act in [Act::Send, Act::Join, Act::Mention] {
        assert!(!enabled_from(act, &off, false), "{act:?}");
    }
    assert!(enabled_from(Act::MenuUnmute, &off, false));
    // ECS turning the personal build's mention on.
    let on = |_: &str, key: &str| {
        (key == "enableMCRSVPMentionUnhidesDeclinedChat").then_some(json!(true))
    };
    assert!(enabled_from(Act::Mention, &on, true));
}

#[test]
fn what_a_list_read_noted_is_kept_for_its_sign_in() {
    note(7, "19:meeting_a@thread.v2", chat(Some("Declined")));
    assert_eq!(
        state(7, "19:meeting_a@thread.v2"),
        Some(chat(Some("Declined")))
    );
    assert_eq!(state(8, "19:meeting_a@thread.v2"), None);
    assert_eq!(state(7, "19:meeting_b@thread.v2"), None);
    alerts_written(7, "19:meeting_a@thread.v2");
    assert!(state(7, "19:meeting_a@thread.v2").unwrap().alerts_set);
    // Another sign-in's list starts over.
    note(8, "19:meeting_b@thread.v2", chat(None));
    assert_eq!(state(7, "19:meeting_a@thread.v2"), None);
    assert_eq!(state(8, "19:meeting_b@thread.v2"), Some(chat(None)));
}

/// The woken notice for `id`, among what other tests' wakes sent.
fn woken_for(rx: &mut tokio::sync::broadcast::Receiver<Woken>, id: &str) -> Option<Woken> {
    use tokio::sync::broadcast::error::TryRecvError;
    loop {
        match rx.try_recv() {
            Ok(w) if w.chat_id == id => return Some(w),
            Ok(_) | Err(TryRecvError::Lagged(_)) => continue,
            Err(_) => return None,
        }
    }
}

#[tokio::test]
async fn a_join_writes_alerts_then_the_unhide_time_once() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 200, json!({}));
    let id = "19:meeting_join@thread.v2";
    note(client.session(), id, chat(Some("Declined")));
    let mut rx = woken();

    // Teams' defaults: v1 (the RSVP-based model on, no v2).
    let before = crate::clock::now_ms();
    let got = wake_with(
        &client,
        id,
        Act::Join,
        &RsvpSettings::DEFAULT,
        &MeetingChatSettings::default(),
    )
    .await;
    let after = crate::clock::now_ms();
    assert_eq!(got, w(true, true));
    let sent = server.requests();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].method, "PUT");
    assert_eq!(
        sent[0].url,
        format!(
            "{CHAT}/v1/users/ME/conversations/19%3Ameeting_join%40thread.v2/properties?name=alerts"
        )
    );
    assert_eq!(sent[0].json(), json!({ "alerts": "true" }));
    assert_eq!(
        sent[1].url,
        format!(
            "{CHAT}/v1/users/ME/conversations/19%3Ameeting_join%40thread.v2/properties?name=lastMeetingUnhideTime"
        )
    );
    // (Date.now() as a string.)
    let at: i64 = sent[1].json()["lastMeetingUnhideTime"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((before..=after).contains(&at));
    assert_eq!(
        woken_for(&mut rx, id),
        Some(Woken {
            chat_id: id.into(),
            wake: w(true, true),
            still_hidden: false
        })
    );

    // Kept as written: a second join or a send writes nothing.
    let again = wake_with(
        &client,
        id,
        Act::Send,
        &RsvpSettings::DEFAULT,
        &MeetingChatSettings::default(),
    )
    .await;
    assert_eq!(again, w(false, false));
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test]
async fn nothing_is_written_for_a_chat_no_list_named_or_not_a_meetings() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 200, json!({}));
    note(client.session(), "19:g@thread.v2", chat(Some("Declined")));
    for id in ["19:meeting_unknown@thread.v2", "19:g@thread.v2"] {
        for act in [Act::Send, Act::Join, Act::MenuUnmute, Act::Mention] {
            let got = wake_with(
                &client,
                id,
                act,
                &RsvpSettings::DEFAULT,
                &MeetingChatSettings::default(),
            )
            .await;
            assert_eq!(got, w(false, false), "{id} {act:?}");
        }
    }
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn a_failed_unmute_writes_no_unhide_and_keeps_nothing() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 403, json!({}));
    let id = "19:meeting_fail@thread.v2";
    note(client.session(), id, chat(Some("Declined")));
    let got = wake_with(
        &client,
        id,
        Act::Join,
        &RsvpSettings::DEFAULT,
        &MeetingChatSettings::default(),
    )
    .await;
    assert_eq!(got, w(false, false));
    assert!(!state(client.session(), id).unwrap().alerts_set);
    assert!(
        server
            .requests()
            .iter()
            .all(|r| r.url.ends_with("properties?name=alerts"))
    );
}

#[tokio::test]
async fn the_feeds_mentions_list_a_hidden_declined_meetings_chat_again() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 200, json!({}));
    let hidden = "19:meeting_mentioned@thread.v2";
    let other = "19:meeting_accepted@thread.v2";
    note(
        client.session(),
        hidden,
        ChatState {
            hidden_otherwise: true,
            ..chat(Some("Declined"))
        },
    );
    note(client.session(), other, chat(Some("Accepted")));
    // A channel's and an unlisted chat's mentions count for nothing.
    let item = |n: &str, chat: &str| (n.to_string(), chat.to_string());
    mentioned(
        client.session(),
        [
            item("1", hidden),
            item("2", other),
            item("3", "19:c@thread.tacv2"),
            item("4", "19:meeting_unlisted@thread.v2"),
        ],
    );
    let (flags, s) = (RsvpSettings::DEFAULT, MeetingChatSettings::default());
    let got = wake_mentions_with(&client, &flags, &s).await;
    assert_eq!(
        got,
        vec![Woken {
            chat_id: hidden.into(),
            wake: w(false, true),
            still_hidden: true
        }]
    );
    let sent = server.requests();
    assert_eq!(sent.len(), 1);
    assert!(
        sent[0]
            .url
            .contains("19%3Ameeting_mentioned%40thread.v2/properties?name=lastMeetingUnhideTime")
    );
    // Listed again: the next read writes nothing.
    assert!(wake_mentions_with(&client, &flags, &s).await.is_empty());
    assert_eq!(server.requests().len(), 1);
}

// Codex on #835: each feed item is answered once a sign-in, and a mention
// waits for its chat to be listed.
#[tokio::test]
async fn a_mention_is_answered_once_and_waits_for_its_chat() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 200, json!({}));
    let (flags, s) = (RsvpSettings::DEFAULT, MeetingChatSettings::default());
    let id = "19:meeting_later@thread.v2";
    let item = (String::from("10"), id.to_string());
    // Mentioned while accepted: answered (nothing to do) and forgotten.
    note(client.session(), id, chat(Some("Accepted")));
    mentioned(client.session(), [item.clone()]);
    assert!(wake_mentions_with(&client, &flags, &s).await.is_empty());
    // Declined later: the old mention doesn't list it again, read again or
    // not.
    note(client.session(), id, chat(Some("Declined")));
    mentioned(client.session(), [item.clone()]);
    assert!(wake_mentions_with(&client, &flags, &s).await.is_empty());
    assert!(server.requests().is_empty());
    // A mention of a chat no list has named yet waits for it.
    let early = "19:meeting_early@thread.v2";
    mentioned(client.session(), [(String::from("11"), early.to_string())]);
    assert!(wake_mentions_with(&client, &flags, &s).await.is_empty());
    note(client.session(), early, chat(Some("Declined")));
    let got = wake_mentions_with(&client, &flags, &s).await;
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].chat_id, early);
    assert_eq!(server.requests().len(), 1);
}

// Codex on #835: a list read that started before a write is given it.
#[tokio::test]
async fn what_was_written_after_a_list_read_started_is_kept_for_it() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 200, json!({}));
    let id = "19:meeting_since@thread.v2";
    note(client.session(), id, chat(Some("Tentative")));
    let before = crate::clock::now_ms();
    let got = wake_with(
        &client,
        id,
        Act::Send,
        &RsvpSettings::DEFAULT,
        &MeetingChatSettings::default(),
    )
    .await;
    assert_eq!(got, w(true, false));
    let after = crate::clock::now_ms();
    let since = woken_since(client.session(), before);
    assert_eq!(
        since,
        vec![Woken {
            chat_id: id.into(),
            wake: w(true, false),
            still_hidden: false
        }]
    );
    // A read that started after the write: nothing to add; another
    // sign-in's: nothing.
    assert!(woken_since(client.session(), after + 1).is_empty());
    assert!(woken_since(client.session() + 1, before).is_empty());
}

/// Writes the send's answer in `id` for an act at `at` (Teams' default
/// flags and your default settings).
async fn send_at(client: &TeamsClient, id: &str, at: i64) -> Wake {
    wake_with_at(
        client,
        id,
        Act::Send,
        &RsvpSettings::DEFAULT,
        &MeetingChatSettings::default(),
        at,
    )
    .await
}

/// The wakes `woken_since(since)` gives for `id`.
fn replayed(session: u64, since: i64, id: &str) -> Vec<Wake> {
    woken_since(session, since)
        .into_iter()
        .filter(|w| w.chat_id == id)
        .map(|w| w.wake)
        .collect()
}

// Codex on #835: a list read starts, you send in a meeting chat (its wake
// unmutes or lists it again), then you mute or hide it yourself: the read's
// replay of the wake doesn't undo you, from the moment you act (before your
// own write has gone). Other chats' wakes stay. Your act that fails gives
// the wake its word back.
#[tokio::test]
async fn your_own_later_mute_or_hide_ends_an_earlier_wakes_claim() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 200, json!({}));
    let session = client.session();
    let (muted, hidden, other) = (
        "19:meeting_ownmute@thread.v2",
        "19:meeting_ownhide@thread.v2",
        "19:meeting_ownother@thread.v2",
    );
    note(session, muted, chat(Some("Tentative")));
    note(session, hidden, chat(Some("Declined")));
    note(session, other, chat(Some("Tentative")));
    let read = crate::clock::now_ms();
    let sent = read + 10;
    assert_eq!(send_at(&client, muted, sent).await, w(true, false));
    let unhid = send_at(&client, hidden, sent).await;
    assert!(unhid.unhide, "{unhid:?}");
    assert_eq!(send_at(&client, other, sent).await, w(true, false));
    // You mute the one and hide the other after the send.
    own_act(session, muted, Field::Alerts, sent + 5);
    own_act(session, hidden, Field::Hidden, sent + 5);
    assert_eq!(replayed(session, read, muted), Vec::<Wake>::new());
    assert!(replayed(session, read, hidden).iter().all(|w| !w.unhide));
    assert_eq!(replayed(session, read, other), vec![w(true, false)]);
    // (Hiding takes nothing from the unmute, nor muting from the unhide.)
    own_act(session, other, Field::Hidden, sent + 5);
    assert_eq!(replayed(session, read, other), vec![w(true, false)]);
    // Your mute's write failed: the wake's unmute is shown again.
    own_act_failed(session, muted, Field::Alerts, sent + 5);
    assert_eq!(replayed(session, read, muted), vec![w(true, false)]);
}

// The reverse order: you mute first, then send: the send's wake wins, as
// in Teams. A wake of an act before your mute or hide whose writes would
// go after it (the deferred wake starts once the post is over) doesn't
// write that field at all, nor is it shown.
#[tokio::test]
async fn a_send_after_your_mute_still_unmutes() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("PUT", CHAT, 200, json!({}));
    let session = client.session();
    let (later, earlier, hid) = (
        "19:meeting_mutefirst@thread.v2",
        "19:meeting_inflight@thread.v2",
        "19:meeting_hidfirst@thread.v2",
    );
    note(session, later, chat(Some("Tentative")));
    note(session, earlier, chat(Some("Tentative")));
    note(session, hid, chat(Some("Declined")));
    let writes = |id: &str, name: &str| {
        server
            .requests_to(&format!(
                "{CHAT}/v1/users/ME/conversations/{}/properties?name={name}",
                super::super::path_segment(id)
            ))
            .len()
    };
    let read = crate::clock::now_ms();
    own_act(session, later, Field::Alerts, read + 5);
    let mut live = woken();
    assert_eq!(send_at(&client, later, read + 10).await, w(true, false));
    assert_eq!(writes(later, "alerts"), 1);
    assert_eq!(replayed(session, read, later), vec![w(true, false)]);
    // An act at read + 20, you mute at read + 30, its writes go now.
    own_act(session, earlier, Field::Alerts, read + 30);
    assert_eq!(send_at(&client, earlier, read + 20).await, Wake::default());
    assert_eq!(writes(earlier, "alerts"), 0, "unmuted after your mute");
    assert_eq!(replayed(session, read, earlier), Vec::<Wake>::new());
    // The same for a hide: no unhide time after it.
    own_act(session, hid, Field::Hidden, read + 30);
    assert!(!send_at(&client, hid, read + 20).await.unhide);
    assert_eq!(
        writes(hid, "lastMeetingUnhideTime"),
        0,
        "listed again after your hide"
    );
    let mut shown = Vec::new();
    loop {
        match live.try_recv() {
            Ok(x) if [later, earlier, hid].contains(&x.chat_id.as_str()) => {
                if x.chat_id == earlier {
                    assert!(!x.wake.unmute, "{x:?}");
                } else if x.chat_id == hid {
                    assert!(!x.wake.unhide, "{x:?}");
                }
                shown.push(x.chat_id)
            }
            Ok(_) | Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) => {}
            Err(_) => break,
        }
    }
    assert!(shown.contains(&later.to_string()), "{shown:?}");
    assert!(!shown.contains(&earlier.to_string()), "{shown:?}");
}
