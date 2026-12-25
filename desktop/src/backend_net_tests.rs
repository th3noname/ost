// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! backend.rs' network helpers (outside the Backend QObject) against the
//! engine's local HTTPS test server (teams_cli::test_support, the
//! `test-support` feature; docs/testing/coverage.md): what each asks of
//! Teams' services and what it makes of the answers. Each test runs on its
//! own thread with its own server (plain `#[tokio::test]`); the engine's
//! process-wide caches are shared, so each test uses its own people and
//! chats.

use crate::backend::*;
use serde_json::json;
use teams_cli::test_support::{ME_OID, MockServer, Reply};

const CHAT_SVC: &str = "https://amer.ng.msg.teams.microsoft.com";
const MT: &str = "https://teams.microsoft.com/api/mt/amer";
const UPS: &str = "https://presence.teams.microsoft.com";
const GRAPH: &str = "https://graph.microsoft.com/v1.0";

fn me() -> String {
    format!("8:orgid:{ME_OID}")
}

/// A call log entry as the Calls history reads it.
fn record(direction: &str, state: &str, call_type: &str, start: &str) -> api::CallRecord {
    api::CallRecord {
        direction: direction.into(),
        state: state.into(),
        call_type: call_type.into(),
        start_time: start.into(),
        ..Default::default()
    }
}

fn person(mri: &str, name: &str) -> api::CallParticipant {
    api::CallParticipant {
        mri: mri.into(),
        name: name.into(),
        ..Default::default()
    }
}

/// The Calls history fills in what the logs leave out, as Teams does:
/// names from the directory (once per person and session), a group call's
/// chat topic and whether you're still in it, and which missed calls are
/// still unread in Activity.
#[tokio::test]
async fn call_history_gets_names_chat_topics_and_unread_missed_calls() {
    let server = MockServer::start();
    let client = server.sign_in();
    let ann = "8:orgid:0e1a0000-0000-4000-8000-00000000a001";
    let bo = "8:orgid:0e1a0000-0000-4000-8000-00000000b002";
    let cy = "8:orgid:0e1a0000-0000-4000-8000-00000000c003";
    server.on("GET", &format!("{GRAPH}/users/"), move |r| {
        let (name, given) = if r.url.contains("a001") {
            ("Ann Able", "Ann")
        } else if r.url.contains("b002") {
            ("Bo Directory", "Bo")
        } else if r.url.contains("c003") {
            ("Cy Cole", "Cy")
        } else {
            return Reply::status(404);
        };
        Reply::json(200, json!({ "displayName": name, "givenName": given }))
    });
    let crew = "19:enrich-crew@thread.v2";
    let gone = "19:enrich-gone@thread.v2";
    let me_lower = me();
    server.on(
        "GET",
        &format!("{CHAT_SVC}/v1/users/ME/conversations/"),
        move |r| {
            if r.url.contains("notifications") {
                // Activity: the first missed call is still unread, a read
                // one and other kinds don't count.
                let act = |kind: &str, at: &str| {
                    json!({"activityType": "call", "activitySubtype": kind,
                           "sourceUserImDisplayName": "Ann", "activityTimestamp": at})
                    .to_string()
                };
                Reply::json(
                    200,
                    json!({"messages": [
                        {"id": "act-1", "properties": {"activity": act("missedCall", "2026-11-01T09:00:00Z"), "isread": false}},
                        {"id": "act-2", "properties": {"activity": act("missedCall", "2026-11-02T09:00:00Z"), "isread": true}},
                    ]}),
                )
            } else if r.url.contains("enrich-crew") {
                Reply::json(200, json!({"threadProperties": {"topic": "Design crew"}}))
            } else if r.url.contains("enrich-gone") {
                Reply::json(200, json!({"threadProperties": {"topic": "Old crew"}}))
            } else {
                Reply::status(404)
            }
        },
    );
    server.on("GET", &format!("{CHAT_SVC}/v1/threads/"), move |r| {
        if r.url.contains("enrich-crew") {
            Reply::json(
                200,
                json!({"members": [{"id": me_lower}, {"id": "8:orgid:other"}], "properties": {}}),
            )
        } else {
            // The other chat's roster can't be read (throttled).
            Reply::status(500)
        }
    });

    let missed = {
        let mut c = record("incoming", "Missed", "twoParty", "2026-11-01T09:00:00Z");
        c.peer_mri = ann.into();
        c
    };
    let read_missed = {
        let mut c = record("incoming", "missed", "twoParty", "2026-11-02T09:00:00Z");
        c.peer_mri = ann.into();
        c
    };
    let group = {
        let mut c = record("outgoing", "accepted", "multiParty", "2026-11-03T09:00:00Z");
        c.thread_id = crew.into();
        c.is_group = true;
        // Bo's name comes with the log; Cy's from the directory.
        c.participants = vec![person(bo, "Bo"), person(cy, "")];
        c
    };
    let old_group = {
        let mut c = record("outgoing", "accepted", "multiParty", "2026-11-04T09:00:00Z");
        c.thread_id = gone.into();
        c.originator_mri = ann.into();
        c
    };
    let mut calls = vec![missed, read_missed, group, old_group];
    enrich_calls(&client, &mut calls).await;

    assert_eq!(calls[0].peer_name, "Ann Able");
    assert!(calls[0].unread, "its missedCall activity is unread");
    assert_eq!(calls[0].activity_id, "act-1");
    assert!(!calls[1].unread, "its activity was read");
    assert!(calls[1].activity_id.is_empty());

    let p = &calls[2].participants;
    assert_eq!(p[0].name, "Bo", "the log's name wins");
    assert_eq!(p[0].given, "Bo", "a group call's given names");
    assert_eq!(p[1].name, "Cy Cole");
    assert_eq!(p[1].given, "Cy");
    assert_eq!(calls[2].title, "Design crew");
    assert!(calls[2].member, "we're in its roster");
    assert_eq!(calls[3].title, "Old crew");
    assert!(calls[3].member, "an unread roster counts as in it");
    assert_eq!(calls[3].originator_name, "Ann Able");

    // Everyone is looked up once per session.
    let graph = server.requests_to(&format!("{GRAPH}/users/")).len();
    assert_eq!(graph, 3, "Ann, Bo and Cy, once each");
    let mut again = vec![{
        let mut c = record("incoming", "missed", "twoParty", "2026-11-05T09:00:00Z");
        c.peer_mri = ann.into();
        c
    }];
    enrich_calls(&client, &mut again).await;
    assert_eq!(again[0].peer_name, "Ann Able");
    assert_eq!(server.requests_to(&format!("{GRAPH}/users/")).len(), graph);
    assert!(
        server
            .requests_to(&format!("{GRAPH}/users/"))
            .iter()
            .all(|r| {
                r.header("authorization") == Some("Bearer test-graph")
                    && r.query("$select").as_deref() == Some("displayName,givenName")
            })
    );
}

/// Without Activity the history keeps its names and topics and marks
/// nothing unread; a person who isn't a work account isn't looked up.
#[tokio::test]
async fn call_history_without_activity_marks_nothing_unread() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "GET",
        &format!("{GRAPH}/users/"),
        200,
        json!({"displayName": "Nobody"}),
    );
    server.json(
        "GET",
        &format!("{CHAT_SVC}/v1/users/ME/conversations/"),
        500,
        json!({}),
    );
    let mut c = record("incoming", "missed", "twoParty", "2026-11-06T09:00:00Z");
    c.peer_mri = "28:some-bot".into();
    c.peer_name = String::new();
    let mut calls = vec![c];
    enrich_calls(&client, &mut calls).await;
    assert!(!calls[0].unread);
    assert!(calls[0].peer_name.is_empty());
    assert!(server.requests_to(&format!("{GRAPH}/users/")).is_empty());
}

/// Cast's room list: each room with its presence, remembered for the
/// rooms' names and statuses shown later.
#[tokio::test]
async fn rooms_come_with_their_presence() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    server.on("POST", &format!("{UPS}/v1/presence/getpresence/"), |r| {
        let asked = r.json();
        Reply::json(
            200,
            json!(
                asked
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|m| m["mri"] == "8:orgid:room-net-1")
                    .map(|m| json!({"mri": m["mri"], "presence": {"availability": "Busy", "activity": "InAMeeting"}}))
                    .collect::<Vec<_>>()
            ),
        )
    });
    let rooms = vec![
        (
            "8:orgid:room-net-1".to_string(),
            "Room One".to_string(),
            "one@x.test".to_string(),
        ),
        (
            "8:orgid:room-net-2".to_string(),
            "Room Two".to_string(),
            "two@x.test".to_string(),
        ),
    ];
    let out: serde_json::Value = serde_json::from_str(&rooms_json(&client, rooms).await).unwrap();
    assert_eq!(
        out,
        json!([
            {"mri": "8:orgid:room-net-1", "name": "Room One", "email": "one@x.test", "status": "Busy"},
            {"mri": "8:orgid:room-net-2", "name": "Room Two", "email": "two@x.test", "status": ""},
        ])
    );
    let kept = ROOM_NAMES
        .lock()
        .unwrap()
        .get("8:orgid:room-net-1")
        .cloned();
    assert_eq!(kept, Some(("Room One".to_string(), "Busy".to_string())));
    let asked = server.requests_to(&format!("{UPS}/v1/presence/getpresence/"));
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0].json(),
        json!([{"mri": "8:orgid:room-net-1"}, {"mri": "8:orgid:room-net-2"}])
    );
}

/// A federated person's profile card (another organization's user): their
/// short profile and presence; the first phone number is shown.
#[tokio::test]
async fn a_federated_persons_card_shows_profile_and_presence() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    let them = "8:orgid:0e1a0000-0000-4000-8000-0000000cad01";
    server.json(
        "POST",
        &format!("{MT}/beta/users/fetchShortProfile"),
        200,
        json!({"value": [{"mri": them, "displayName": "Fen Federated", "email": "fen@fabrikam.test",
                          "phones": [{"number": "+1 555 0100"}, {"number": "+1 555 0101"}],
                          "type": "Federated"}]}),
    );
    server.json(
        "POST",
        &format!("{UPS}/v1/presence/getpresence/"),
        200,
        json!([{"mri": them, "presence": {"availability": "Away", "activity": "Away",
                "note": {"message": "back soon"}}}]),
    );
    let card = tfl_profile_card(&client, them).await.unwrap();
    assert_eq!(card["mri"], them);
    assert_eq!(card["id"], "0e1a0000-0000-4000-8000-0000000cad01");
    assert_eq!(card["tfl"], true);
    assert_eq!(card["displayName"], "Fen Federated");
    assert_eq!(card["mail"], "fen@fabrikam.test");
    assert_eq!(card["phone"], "+1 555 0100");
    assert_eq!(card["federated"], true);
    assert_eq!(card["presence"]["availability"], "Away");
    assert_eq!(card["presence"]["note"], "back soon");
    // A work account's card doesn't offer Block contact.
    assert!(card.get("blocked").is_none());
    assert!(card.get("contact").is_none());

    // The profile service failing fails the card.
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    server.json(
        "POST",
        &format!("{MT}/beta/users/fetchShortProfile"),
        500,
        json!({}),
    );
    server.json(
        "POST",
        &format!("{UPS}/v1/presence/getpresence/"),
        200,
        json!([]),
    );
    assert!(tfl_profile_card(&client, them).await.is_err());
}

/// A Teams free person's card from a work account: their Teams free
/// profile (an address they keep private isn't shown); presence that
/// can't be read is left out; a profile that can't be read leaves the
/// card blank rather than failing it.
#[tokio::test]
async fn a_teams_free_persons_card_keeps_a_private_address_private() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    let them = "8:live:.cid.0000000000cad002";
    server.json(
        "POST",
        &format!("{MT}/beta/users/fetchTflProfiles"),
        200,
        json!({"resolvedUsers": [{"mri": them, "displayName": "Pia Free",
            "emailsInfo": [{"address": "pia@outlook.test", "visibility": "Private"}]}]}),
    );
    server.json(
        "POST",
        &format!("{UPS}/v1/presence/getpresence/"),
        500,
        json!({}),
    );
    let card = tfl_profile_card(&client, them).await.unwrap();
    assert_eq!(card["displayName"], "Pia Free");
    assert_eq!(card["mail"], "", "a private address isn't shown");
    assert_eq!(card["phone"], "");
    assert_eq!(card["federated"], false);
    assert!(card.get("presence").is_none(), "no presence read");

    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    server.json(
        "POST",
        &format!("{MT}/beta/users/fetchTflProfiles"),
        500,
        json!({}),
    );
    server.json(
        "POST",
        &format!("{UPS}/v1/presence/getpresence/"),
        200,
        json!([]),
    );
    let unknown = "8:live:.cid.0000000000cad003";
    let card = tfl_profile_card(&client, unknown).await.unwrap();
    assert_eq!(card["displayName"], "");
    assert_eq!(card["mri"], unknown);
}

/// Answers the chat service's thread reads (`/v1/threads/{id}`: its
/// properties and roster) for the threads named in `threads`, and 500 for
/// any other.
fn threads(server: &MockServer, threads: Vec<(&'static str, serde_json::Value)>) {
    server.on("GET", &format!("{CHAT_SVC}/v1/threads/"), move |r| {
        threads
            .iter()
            .find(|(key, _)| r.url.contains(key))
            .map(|(_, v)| Reply::json(200, v.clone()))
            .unwrap_or_else(|| Reply::status(500))
    });
}

/// A room's incoming call is titled as Teams Rooms titles it: the caller
/// for a 1:1 call, "Call with" a group chat's topic, the meeting in a
/// channel, and a group chat without a topic by its other members.
#[tokio::test]
async fn a_rooms_call_is_titled_from_its_chat() {
    let server = MockServer::start();
    server.sign_in();
    server.mint_tokens();
    let me = me();
    threads(
        &server,
        vec![
            (
                "room-title-crew",
                json!({"properties": {"threadType": "chat", "topic": "Crew"}}),
            ),
            (
                "room-title-huddle",
                json!({"properties": {"threadType": "chat", "topic": "Standup",
                                      "conversationType": "huddleGroupCall"}}),
            ),
            (
                "room-title-channel",
                json!({"properties": {"threadType": "space", "topic": "Design"}}),
            ),
            (
                "room-title-group",
                json!({"properties": {"threadType": "chat"},
                       "members": [{"id": me}, {"id": "8:orgid:0e1a0000-0000-4000-8000-0000000d0b01"},
                                   {"id": "8:orgid:0e1a0000-0000-4000-8000-0000000d0b02"}]}),
            ),
        ],
    );
    server.json(
        "POST",
        &format!("{MT}/beta/users/fetchShortProfile"),
        200,
        json!({"value": [
            {"mri": "8:orgid:0e1a0000-0000-4000-8000-0000000d0b01", "displayName": "Bea Bright"},
            {"mri": "8:orgid:0e1a0000-0000-4000-8000-0000000d0b02", "displayName": "Al Avery"},
            {"mri": me, "displayName": "Test User"},
        ]}),
    );
    let ann = "8:orgid:0e1a0000-0000-4000-8000-0000000d0a00";
    // A 1:1 call (no chat, or not a chat thread): the caller.
    assert_eq!(room_call_title(None, "Ann Able", ann).await.0, "Ann Able");
    assert_eq!(
        room_call_title(Some("48:calllogs"), "Ann Able", ann)
            .await
            .0,
        "Ann Able"
    );
    let (title, meeting) =
        room_call_title(Some("19:room-title-crew@thread.v2"), "Ann Able", ann).await;
    assert_eq!(title, "Call with Crew");
    assert!(meeting.is_none());
    assert_eq!(
        room_call_title(Some("19:room-title-huddle@thread.v2"), "Ann Able", ann)
            .await
            .0,
        "Meeting in Standup"
    );
    assert_eq!(
        room_call_title(Some("19:room-title-channel@thread.tacv2"), "Ann Able", ann)
            .await
            .0,
        "Meeting in \"Design\""
    );
    // Its other members, sorted, without us.
    assert_eq!(
        room_call_title(Some("19:room-title-group@thread.v2"), "Ann Able", ann)
            .await
            .0,
        "Al Avery, Bea Bright"
    );
    // The chat can't be read: the caller, as for a 1:1 call.
    assert_eq!(
        room_call_title(Some("19:room-title-unread@thread.v2"), "Ann Able", ann)
            .await
            .0,
        "Ann Able"
    );
}

/// Share to: a chat picked is used as it is; one person is their 1:1
/// chat; several people (and phone numbers) are the group chat with
/// exactly them and us when there is one, else a new one.
#[tokio::test]
async fn share_targets_become_a_conversation() {
    let server = MockServer::start();
    let client = server.sign_in();
    let a = "0e1a0000-0000-4000-8000-0000000e0a01";
    let b = "0e1a0000-0000-4000-8000-0000000e0b02";
    let me = me();
    let me_member = me.clone();
    server.on("GET", &format!("{CHAT_SVC}/v1/threads/"), move |r| {
        if r.url.contains("share-other") {
            Reply::json(
                200,
                json!({"members": [{"id": me_member}, {"id": format!("8:orgid:{a}")}]}),
            )
        } else if r.url.contains("share-ab") {
            Reply::json(
                200,
                json!({"members": [{"id": format!("8:orgid:{b}")}, {"id": me_member},
                                   {"id": format!("8:orgid:{a}")}]}),
            )
        } else if r.url.contains("unq.gbl.spaces") {
            // The 1:1 chat exists already.
            Reply::json(200, json!({"members": []}))
        } else {
            Reply::status(404)
        }
    });
    server.json(
        "POST",
        &format!("{CHAT_SVC}/v1/threads"),
        201,
        json!({"id": "19:share-new@thread.v2"}),
    );

    let chat = json!({"kind": "chat", "id": "19:share-picked@thread.v2"});
    assert_eq!(
        picked_conversation(&client, &[chat], &[]).await.unwrap(),
        "19:share-picked@thread.v2"
    );
    assert!(server.requests().is_empty(), "a chat is used as it is");

    let err = picked_conversation(&client, &[json!({"kind": "nothing"})], &[])
        .await
        .unwrap_err();
    assert_eq!(err.to_string(), "Nobody to send to");

    let one = picked_conversation(&client, &[json!({"kind": "person", "oid": a})], &[])
        .await
        .unwrap();
    assert_eq!(one, api::directory::one_on_one_chat_id(ME_OID, a));

    let two = [
        json!({"kind": "person", "oid": a}),
        json!({"kind": "person", "oid": b}),
    ];
    let groups = [
        "19:share-other@thread.v2".to_string(),
        "19:share-ab@thread.v2".to_string(),
    ];
    assert_eq!(
        picked_conversation(&client, &two, &groups).await.unwrap(),
        "19:share-ab@thread.v2",
        "the group chat with exactly them and us"
    );
    assert!(
        server
            .requests_to(&format!("{CHAT_SVC}/v1/threads"))
            .iter()
            .all(|r| r.method == "GET")
    );

    // With a phone number too, no chat matches: a new group chat with all
    // of them.
    let with_phone = [
        json!({"kind": "person", "oid": a}),
        json!({"kind": "phone", "mri": "4:+15550100"}),
    ];
    assert_eq!(
        picked_conversation(&client, &with_phone, &groups)
            .await
            .unwrap(),
        "19:share-new@thread.v2"
    );
    let created: Vec<_> = server
        .requests_to(&format!("{CHAT_SVC}/v1/threads"))
        .into_iter()
        .filter(|r| r.method == "POST")
        .collect();
    assert_eq!(created.len(), 1);
    let ids: Vec<String> = created[0].json()["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap().to_string())
        .collect();
    for want in [
        "4:+15550100".to_string(),
        format!("8:orgid:{a}"),
        me.to_ascii_lowercase(),
    ] {
        assert!(ids.contains(&want), "{want} in {ids:?}");
    }
}

/// A group chat notification's sender is named as Teams names them: the
/// given name when the display name starts with it; read once.
#[tokio::test]
async fn a_senders_short_name_is_read_once() {
    let server = MockServer::start();
    server.sign_in();
    server.mint_tokens();
    let dana = "8:orgid:0e1a0000-0000-4000-8000-0000000fda01";
    server.json(
        "POST",
        &format!("{MT}/beta/users/fetchShortProfile"),
        200,
        json!({"value": [{"mri": dana, "displayName": "Dana Doe", "givenName": "Dana", "surname": "Doe"}]}),
    );
    // (Japanese names people by their surname.)
    let short = if app_locale().eq_ignore_ascii_case("ja-JP") {
        "Doe"
    } else {
        "Dana"
    };
    assert_eq!(sender_short_name(dana, "D. Doe").await, short);
    assert_eq!(sender_short_name(dana, "D. Doe").await, short);
    assert_eq!(
        server
            .requests_to(&format!("{MT}/beta/users/fetchShortProfile"))
            .len(),
        1
    );
    // Not found: the name the message gave (a server of its own, so the
    // record above isn't the answer).
    let nobody = "8:orgid:0e1a0000-0000-4000-8000-0000000fda02";
    let server2 = MockServer::start();
    server2.sign_in();
    server2.mint_tokens();
    server2.json(
        "POST",
        &format!("{MT}/beta/users/fetchShortProfile"),
        500,
        json!({}),
    );
    assert_eq!(
        sender_short_name(nobody, "Nobody Known").await,
        "Nobody Known"
    );
}

/// A chat's people flyout: its members with their presence.
#[tokio::test]
async fn chat_members_come_with_their_presence() {
    let server = MockServer::start();
    server.sign_in();
    server.mint_tokens();
    let me = me();
    let eve = "8:orgid:0e1a0000-0000-4000-8000-00000010e001";
    threads(
        &server,
        vec![(
            "members-presence",
            json!({"members": [{"id": me}, {"id": eve}], "properties": {}}),
        )],
    );
    server.json(
        "POST",
        &format!("{MT}/beta/users/fetchShortProfile"),
        200,
        json!({"value": [{"mri": eve, "displayName": "Eve Early", "email": "eve@x.test"},
                         {"mri": me, "displayName": "Test User"}]}),
    );
    server.json(
        "POST",
        &format!("{UPS}/v1/presence/getpresence/"),
        200,
        json!([{"mri": eve, "presence": {"availability": "DoNotDisturb", "activity": "Presenting"}}]),
    );
    let list: serde_json::Value = serde_json::from_str(
        &members_with_presence("19:members-presence@thread.v2")
            .await
            .unwrap(),
    )
    .unwrap();
    let list = list.as_array().unwrap();
    assert_eq!(list.len(), 2);
    let eve_row = list.iter().find(|m| m["mri"] == eve).unwrap();
    assert_eq!(eve_row["name"], "Eve Early");
    assert_eq!(eve_row["mail"], "eve@x.test");
    assert_eq!(eve_row["presence"], "DoNotDisturb");
    let me_row = list.iter().find(|m| m["me"] == true).unwrap();
    assert!(
        me_row.get("presence").is_none(),
        "no presence answered for us"
    );

    // The roster can't be read: an error, not an empty list.
    assert!(
        members_with_presence("19:members-unknown@thread.v2")
            .await
            .is_err()
    );
}

const BREAKOUT: &str = "https://teams.microsoft.com/api/mt/amer/beta/breakoutRoom/";

/// The breakout rooms' service with two rooms (Room 1 with someone in it,
/// so open) and its settings.
fn breakout_server() -> (MockServer, api::breakout_rooms::Coords) {
    let server = MockServer::start();
    server.sign_in();
    server.mint_tokens();
    let tenant = teams_cli::test_support::TENANT;
    let room = |n: u32, people: usize| {
        json!({
            "roomName": format!("Room {n}"),
            "threadId": format!("19_meeting_BR{n}@thread.v2"),
            "participants": (0..people).map(|i| json!({"mri": format!("8:orgid:{i}")})).collect::<Vec<_>>(),
            "meetingJoinUrl": format!("https://teams.microsoft.com/l/meetup-join/br{n}"),
            "meetingUpdateUrl": format!("https://api.scheduler.teams.microsoft.com/teams/br{n}"),
        })
    };
    server.json(
        "GET",
        &format!("{BREAKOUT}bulk/"),
        200,
        json!({"tenantId": tenant, "organizerId": ME_OID,
               "breakoutRoomMeetings": [room(1, 1), room(2, 0)]}),
    );
    server.json(
        "GET",
        &format!("{BREAKOUT}settings/"),
        200,
        json!({"allowUsersToSelectBreakoutRoom": true,
               "extensionData": {"allowJoinBackToMainMeeting": "true"}}),
    );
    for method in ["POST", "PUT", "DELETE"] {
        server.json(method, BREAKOUT, 200, json!({}));
    }
    let main = api::breakout_rooms::Coords::new(tenant, ME_OID, "19:meeting_BRMAIN@thread.v2", "0")
        .unwrap();
    (server, main)
}

/// Every breakout action ends with the rooms and their settings as the
/// service has them now.
#[tokio::test]
async fn breakout_actions_answer_with_the_rooms_as_they_are() {
    let (server, main) = breakout_server();
    let v = breakout_run_at("refresh", &json!({}), &main, "")
        .await
        .unwrap();
    assert_eq!(v["loaded"], true);
    assert_eq!(v["warnings"], json!([]));
    let rooms = v["rooms"].as_array().unwrap();
    assert_eq!(rooms.len(), 2);
    assert_eq!(rooms[0]["name"], "Room 1");
    assert_eq!(rooms[0]["thread"], "19:meeting_BR1@thread.v2");
    assert_eq!(
        rooms[0]["join_url"],
        "https://teams.microsoft.com/l/meetup-join/br1"
    );
    assert_eq!(rooms[0]["open"], true);
    assert_eq!(rooms[1]["open"], false);
    assert_eq!(v["settings"]["allow_select"], true);
    assert_eq!(v["settings"]["allow_return"], true);
    // Only reads.
    assert!(
        server
            .requests()
            .iter()
            .all(|r| r.method == "GET" || r.url.starts_with("https://login.microsoftonline.com/"))
    );
}

/// Open the rooms picked (none named: all of them), with everyone's count
/// and the meeting's version.
#[tokio::test]
async fn breakout_rooms_open_and_close_by_thread() {
    let (server, main) = breakout_server();
    breakout_run_at(
        "open",
        &json!({"threads": ["19:meeting_BR2@thread.v2"], "total": 4}),
        &main,
        "me_v1",
    )
    .await
    .unwrap();
    let open = server.requests_to(&format!("{BREAKOUT}open/"));
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].method, "POST");
    assert_eq!(open[0].query("newVersion").as_deref(), Some("me_v1"));
    let body = open[0].json();
    assert_eq!(body["totalParticipantCount"], 4);
    let rooms = body["rooms"].as_array().unwrap();
    assert_eq!(rooms.len(), 1, "only the room picked: {body}");
    assert!(rooms[0].to_string().contains("BR2"), "{body}");

    breakout_run_at("close", &json!({}), &main, "")
        .await
        .unwrap();
    let close = server.requests_to(&format!("{BREAKOUT}close/"));
    assert_eq!(close[0].json()["rooms"].as_array().unwrap().len(), 2);
    assert_eq!(close[0].query("newVersion"), None);

    let err = breakout_run_at(
        "open",
        &json!({"threads": ["19:meeting_NONE@thread.v2"]}),
        &main,
        "",
    )
    .await
    .unwrap_err();
    assert_eq!(err.to_string(), "No rooms");
}

#[tokio::test]
async fn breakout_rooms_are_added_renamed_announced_and_set() {
    let (server, main) = breakout_server();
    breakout_run_at("add", &json!({"name": "Extra"}), &main, "v2")
        .await
        .unwrap();
    let add = server.requests_to(&format!("{BREAKOUT}add/"));
    assert_eq!(add[0].json()["name"], "Extra");
    assert_eq!(add[0].query("newVersion").as_deref(), Some("v2"));

    breakout_run_at(
        "announce",
        &json!({"message": "Five minutes left"}),
        &main,
        "",
    )
    .await
    .unwrap();
    let said = server.requests_to(&format!("{BREAKOUT}announce/"))[0].json();
    assert_eq!(said["message"], "Five minutes left");
    assert_eq!(
        said["roomThreadIds"],
        json!(["19:meeting_BR1@thread.v2", "19:meeting_BR2@thread.v2"])
    );

    breakout_run_at(
        "settings",
        &json!({"allow_select": true, "room_duration": 10}),
        &main,
        "v3",
    )
    .await
    .unwrap();
    let set = server.requests_to(&format!("{BREAKOUT}settings/"));
    let put: Vec<_> = set.iter().filter(|r| r.method == "PUT").collect();
    assert_eq!(put.len(), 1);
    assert_eq!(put[0].query("newVersion").as_deref(), Some("v3"));

    let err = breakout_run_at(
        "rename",
        &json!({"thread": "19:meeting_NONE@thread.v2", "name": "X"}),
        &main,
        "",
    )
    .await
    .unwrap_err();
    assert_eq!(err.to_string(), "No such room");
    let err = breakout_run_at("create", &json!({"rooms": []}), &main, "")
        .await
        .unwrap_err();
    assert_eq!(err.to_string(), "No rooms to create");
    let err = breakout_run_at("dance", &json!({}), &main, "")
        .await
        .unwrap_err();
    assert_eq!(err.to_string(), "Unknown breakout action dance");
    // A CSV that isn't a CSV file is refused before anything is read.
    let err = breakout_run_at(
        "import_csv",
        &json!({"path": "file:///tmp/rooms.txt"}),
        &main,
        "",
    )
    .await
    .unwrap_err();
    assert!(err.to_string().starts_with("We couldn't import this file."));
}

/// The meeting options' people pickers name everyone they offer (the
/// organizer too, with their sign-in name).
#[tokio::test]
async fn meeting_option_pickers_name_their_people() {
    let server = MockServer::start();
    server.sign_in();
    server.mint_tokens();
    let org = "0e1a0000-0000-4000-8000-0000001105a1";
    let org_mri = format!("8:orgid:{org}");
    let inv = "8:orgid:0e1a0000-0000-4000-8000-0000001105b2";
    let picked = "8:orgid:0e1a0000-0000-4000-8000-0000001105c3";
    server.json(
        "POST",
        &format!("{MT}/beta/users/fetchShortProfile"),
        200,
        json!({"value": [
            {"mri": org_mri, "displayName": "Olga Organizer", "userPrincipalName": "olga@x.test"},
            {"mri": inv, "displayName": "Ian Invitee"},
            {"mri": picked, "displayName": ""},
        ]}),
    );
    let o = api::meeting_options::MeetingOptions {
        invitees: vec![json!({"mri": inv}), json!({"upn": "no-mri@x.test"})],
        options: vec![json!({"selectedPeople": [{"mri": picked}, {"mri": inv}]})],
        ..Default::default()
    };
    let (names, organizer) = picker_people(&o, "tenant-1", org).await;
    assert_eq!(names[&org_mri], "Olga Organizer");
    assert_eq!(names[inv], "Ian Invitee");
    assert!(names.get(picked).is_none(), "no name to show");
    assert_eq!(organizer["mri"], org_mri);
    assert_eq!(organizer["objectId"], org);
    assert_eq!(organizer["tenantId"], "tenant-1");
    assert_eq!(organizer["upn"], "olga@x.test");
    // Each person asked for once.
    let asked = server.requests_to(&format!("{MT}/beta/users/fetchShortProfile"))[0].json();
    let mut asked: Vec<String> = serde_json::from_value(asked).unwrap();
    asked.sort();
    let mut want = vec![org_mri.clone(), inv.to_string(), picked.to_string()];
    want.sort();
    assert_eq!(asked, want);
}

/// Search suggestions name the Teams free people the service left
/// unnamed (named only by their MRI, or not at all), from their Teams
/// free profiles; work people aren't looked up.
#[tokio::test]
async fn suggestions_name_their_teams_free_people() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    let free = "8:live:.cid.5u99e5710a5e0001";
    let free2 = "8:live:.cid.5u99e5710a5e0002";
    server.json(
        "POST",
        &format!("{MT}/beta/users/fetchTflProfiles"),
        200,
        json!({"resolvedUsers": [
            {"mri": free, "displayName": "  Fay Free  "},
            {"mri": free2, "displayName": " "},
        ]}),
    );
    let reply = json!({"Groups": [{"Suggestions": [
        {"ToPreview": [{"DisplayName": "", "MRI": free}]},
        {"ChatMembers": [{"DisplayName": free2, "MRI": free2},
                         {"DisplayName": "", "MRI": "8:orgid:0e1a0000-0000-4000-8000-0000001207a1"}]},
        {"MatchingMembers": [{"DisplayName": "Named Already", "MRI": "8:live:.cid.5u99e5710a5e0003"}]},
    ]}]});
    let names = suggest_names(&client, &reply).await;
    assert_eq!(names.get(free).map(String::as_str), Some("Fay Free"));
    assert!(!names.contains_key(free2), "a blank name isn't one");
    assert_eq!(names.len(), 1);
    let asked = server.requests_to(&format!("{MT}/beta/users/fetchTflProfiles"));
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].json(), json!({"mris": [free, free2]}));

    // Nobody unnamed: nothing asked.
    let named = json!({"Groups": [{"Suggestions": [{"ToPreview": [{"DisplayName": "Al", "MRI": "8:orgid:x"}]}]}]});
    assert!(suggest_names(&client, &named).await.is_empty());
    assert_eq!(
        server
            .requests_to(&format!("{MT}/beta/users/fetchTflProfiles"))
            .len(),
        1
    );
}

const LIVE_MT: &str = "https://teams.live.com/api/mt";

/// A Teams free account (a personal Microsoft account) on Teams free's
/// middle tier.
fn personal() -> teams_cli::config::Config {
    use teams_cli::identity::{AccountIdentity, AccountKind};
    let mut c = teams_cli::test_support::signed_in_config();
    c.set_identity(AccountIdentity {
        kind: AccountKind::Personal,
        mri: "8:live:.cid.0000000000000a01".into(),
        object_id: "00000000-0000-0000-0000-000000000a01".into(),
        tenant_id: None,
        display_name: Some("Pat Personal".into()),
        upn: Some("pat@outlook.test".into()),
    });
    c.set_region_gtms(json!({
        "chatService": "https://teams.live.com/api/chatsvc/consumer",
        "middleTier": LIVE_MT,
    }));
    c
}

/// Teams free's People: your contacts (named from their profiles, with
/// whether you blocked them) and your block list by name; presence that
/// can't be read leaves it empty.
#[tokio::test]
async fn teams_free_people_are_contacts_and_blocked_names() {
    let server = MockServer::start();
    let client = server.sign_in_with(personal());
    let friend = "8:live:.cid.0000000000000b02";
    let blocked = "8:live:.cid.0000000000000c03";
    let offline = "8:tfloffnetwork:email:sam@example.test";
    server.json(
        "GET",
        &format!("{LIVE_MT}/beta/contacts/buddylist"),
        200,
        json!({ "value": [{ "id": "TflContacts", "groupType": "TflContacts", "buddies": [
            { "mri": friend, "displayName": friend },
            { "mri": blocked, "displayName": "Bo Blocked" },
            { "mri": offline, "displayName": "Sam" }
        ] }] }),
    );
    server.json(
        "GET",
        &format!("{LIVE_MT}/beta/userSettings/blocklist"),
        200,
        json!({ "value": [blocked] }),
    );
    server.json(
        "POST",
        &format!("{LIVE_MT}/beta/users/fetchShortProfile"),
        200,
        json!({ "value": [
            { "mri": friend, "displayName": "Fran Friend" },
            { "mri": blocked, "displayName": "Bo Blocked" }
        ] }),
    );
    let v = personal_people_json(&client, "Contacts synced".into())
        .await
        .unwrap();
    assert_eq!(v["personal"], true);
    assert_eq!(v["notice"], "Contacts synced");
    assert!(v["at"].as_i64().unwrap() > 0);
    let contacts = v["contacts"].as_array().unwrap();
    let by = |m: &str| contacts.iter().find(|c| c["mri"] == m).unwrap();
    assert_eq!(by(friend)["name"], "Fran Friend");
    assert_eq!(by(friend)["blocked"], false);
    assert_eq!(by(blocked)["blocked"], true);
    assert_eq!(
        by(offline)["presence"],
        "",
        "no presence for who isn't on Teams"
    );
    assert_eq!(
        v["blocked"],
        json!([{ "mri": blocked, "name": "Bo Blocked" }])
    );

    // A personal account's profile card says whether they're a contact
    // and whether they're blocked (it offers Block contact).
    let card = tfl_profile_card(&client, blocked).await.unwrap();
    assert_eq!(card["displayName"], "Bo Blocked");
    assert_eq!(card["contact"], true);
    assert_eq!(card["blocked"], true);
    let stranger = "8:live:.cid.0000000000000d04";
    let card = tfl_profile_card(&client, stranger).await.unwrap();
    assert_eq!(card["contact"], false);
    assert_eq!(card["blocked"], false);

    // Without the contact list there's nothing to show.
    let server = MockServer::start();
    let client = server.sign_in_with(personal());
    server.json(
        "GET",
        &format!("{LIVE_MT}/beta/contacts/buddylist"),
        500,
        json!({}),
    );
    assert!(personal_people_json(&client, String::new()).await.is_err());
}

/// Issue #671 (Codex on #694): every read a chat's open makes waits out a
/// throttle and asks again, so a chat opened while the chat service asks
/// OST to wait also gets its pins, saved messages and read receipts, not
/// none. (A wait of 50 ms: the chat-service gate holds no other test.)
#[tokio::test]
async fn every_read_of_a_chat_open_asks_again_after_a_throttle() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let server = MockServer::start();
    let client = server.sign_in();
    // (A 1:1 chat: its members come from its id.)
    let chat = "19:aaaaaaaa-0000-4000-8000-000000000694_bbbbbbbb-0000-4000-8000-000000000694@unq.gbl.spaces";
    let seg = "19%3Aaaaaaaaa-0000-4000-8000-000000000694_bbbbbbbb-0000-4000-8000-000000000694%40unq.gbl.spaces";
    let conv = format!("{CHAT_SVC}/v1/users/ME/conversations/{seg}");
    let thread = format!("{CHAT_SVC}/v1/threads/{seg}");
    // Each read is throttled once, then answered.
    let throttled_once = |prefix: &str, body: serde_json::Value| {
        let asked = AtomicUsize::new(0);
        server.on("GET", prefix, move |_| {
            if asked.fetch_add(1, Ordering::SeqCst) == 0 {
                Reply::json(429, json!({ "errorCode": 429 })).header("Retry-After", "0.05")
            } else {
                Reply::json(200, body.clone())
            }
        });
    };
    let page = format!("{conv}/messages");
    let state = format!("{conv}?");
    let horizons = format!("{thread}/consumptionhorizons");
    let rc = format!("{conv}/rcmetadata");
    let pins = format!("{thread}?");
    throttled_once(&page, json!({ "messages": [], "_metadata": {} }));
    throttled_once(&state, json!({ "id": chat, "properties": {} }));
    throttled_once(
        &horizons,
        json!({ "id": chat, "version": "1", "consumptionhorizons": [] }),
    );
    throttled_once(
        &rc,
        json!({ "rcMetadataList": [{ "rootMessageId": "500", "rcMetadata": { "s": 1 } }] }),
    );
    throttled_once(
        &pins,
        json!({ "properties": { "pinnedItems": "[{\"itemId\":\"501\",\"itemType\":\"Message\"}]" } }),
    );

    let (page_read, state_read, horizon_read, rc_read, pins_read) = open_reads(&client, chat).await;
    assert!(page_read.is_ok(), "{:?}", page_read.err());
    assert!(state_read.is_ok(), "{:?}", state_read.err());
    assert!(horizon_read.is_ok(), "{:?}", horizon_read.err());
    let (saved, _, _, _) = rc_read.unwrap();
    assert!(saved.contains("500"), "{saved:?}");
    assert_eq!(pins_read.unwrap(), vec!["501".to_string()]);
    for prefix in [&page, &state, &horizons, &rc, &pins] {
        assert_eq!(server.requests_to(prefix).len(), 2, "{prefix}");
    }
}

/// TASK-0916: an open asks nothing the service already answered as
/// missing, and reads the conversation once. TASK-0849's ten opens read
/// your drafts list (404: none) and six chats' rcmetadata (404) on every
/// open, a refused chat's read horizons (403) on every open, and the
/// conversation twice per open (its facts and its suggested replies).
/// Teams 26334 read none of them.
#[tokio::test]
async fn an_open_asks_nothing_answered_as_missing_and_reads_the_conversation_once() {
    let server = MockServer::start();
    let client = server.sign_in();
    let chat = "19:open-missing-net0916@thread.v2";
    let seg = "19%3Aopen-missing-net0916%40thread.v2";
    let conv = format!("{CHAT_SVC}/v1/users/ME/conversations/{seg}");
    let thread = format!("{CHAT_SVC}/v1/threads/{seg}");
    let drafts = format!("{CHAT_SVC}/v1/users/ME/drafts");
    server.json(
        "GET",
        &format!("{conv}/messages"),
        200,
        json!({ "messages": [], "_metadata": {} }),
    );
    // (Answered after a moment: the open's readers ask while it's on its
    // way, as in a real open.)
    server.on("GET", &format!("{conv}?"), move |_| {
        std::thread::sleep(std::time::Duration::from_millis(300));
        Reply::json(
            200,
            json!({ "id": "19:open-missing-net0916@thread.v2", "properties": {} }),
        )
    });
    server.json(
        "GET",
        &format!("{thread}/consumptionhorizons"),
        403,
        json!({ "message": "You don't have access to this" }),
    );
    server.json("GET", &format!("{conv}/rcmetadata"), 404, json!({}));
    server.json(
        "GET",
        &format!("{thread}?"),
        200,
        json!({ "properties": {} }),
    );
    server.json("GET", &drafts, 404, json!({}));
    let cl = &client;
    let open = move || async move {
        let (reads, suggestions, drafts_page) = tokio::join!(
            open_reads(cl, chat),
            teams_cli::api::smart_replies::for_chat(cl, chat),
            teams_cli::api::drafts::page(cl),
        );
        let (page, state, horizons, rc, _) = reads;
        assert!(page.is_ok() && state.is_ok(), "{:?}", state.err());
        // (Refused: no read receipts in this chat, not an error.)
        assert!(horizons.unwrap().is_none());
        assert!(rc.unwrap().0.is_empty());
        assert!(suggestions.unwrap().is_none());
        assert_eq!(drafts_page.unwrap()["drafts"], json!([]));
    };
    open().await;
    open().await;
    // (Reads only: a write's URL begins the same way, "…/rcmetadata/100".)
    let count = |p: &str| server.requests_to(p).len();
    assert_eq!(count(&format!("{conv}/messages")), 2);
    // Once per open: the facts and the suggested replies share it.
    assert_eq!(count(&format!("{conv}?")), 2);
    // Once in all: what answered 404 or 403 isn't asked again.
    assert_eq!(count(&format!("{thread}/consumptionhorizons")), 1);
    assert_eq!(count(&format!("{conv}/rcmetadata?")), 1);
    assert_eq!(count(&format!("{drafts}?")), 1);
    // A draft written here (a scheduled message cancelled) and the chat's
    // reply-chain metadata written (a follow): each is asked for again.
    server.json("DELETE", &format!("{drafts}/1700000000001"), 200, json!({}));
    teams_cli::api::scheduled::cancel(&client, "1700000000001")
        .await
        .unwrap();
    server.json("PUT", &format!("{conv}/rcmetadata/100"), 200, json!({}));
    server.json(
        "PUT",
        &format!("{conv}/messages/100/properties"),
        200,
        json!({}),
    );
    teams_cli::api::msgactions::set_following(&client, chat, "100", true)
        .await
        .unwrap();
    // A push naming the chat: its read horizons too.
    teams_cli::api::missing::changed(teams_cli::api::missing::What::ReadHorizons(chat));
    open().await;
    assert_eq!(count(&format!("{conv}/rcmetadata?")), 2);
    assert_eq!(count(&format!("{drafts}?")), 2);
    assert_eq!(count(&format!("{thread}/consumptionhorizons")), 2);
}

/// A chat's open reads its thread once (TASK-0881, TASK-0849 AC #3): the
/// open round (its pins, and a group chat's members for its read
/// receipts), the members pane, the layout, the meeting and the chat's tabs
/// read it together, and share one request. The open round's other reads are one
/// request each.
#[tokio::test]
async fn a_chat_open_reads_its_thread_once() {
    let server = MockServer::start();
    let client = server.sign_in();
    let chat = "19:open-once-net0881@thread.v2";
    let seg = "19%3Aopen-once-net0881%40thread.v2";
    let conv = format!("{CHAT_SVC}/v1/users/ME/conversations/{seg}");
    let thread = format!("{CHAT_SVC}/v1/threads/{seg}");
    server.json(
        "GET",
        &format!("{conv}/messages"),
        200,
        json!({ "messages": [], "_metadata": {} }),
    );
    server.json(
        "GET",
        &format!("{conv}?"),
        200,
        json!({ "id": chat, "properties": {} }),
    );
    server.json(
        "GET",
        &format!("{thread}/consumptionhorizons"),
        200,
        json!({ "id": chat, "version": "1", "consumptionhorizons": [] }),
    );
    server.json(
        "GET",
        &format!("{conv}/rcmetadata"),
        200,
        json!({ "rcMetadataList": [] }),
    );
    // (Answered after a moment: every reader asks while it's on its way.)
    server.on("GET", &format!("{thread}?"), |_| {
        std::thread::sleep(std::time::Duration::from_millis(300));
        Reply::json(
            200,
            json!({
                "members": [{ "id": format!("8:orgid:{ME_OID}") }, { "id": "8:orgid:bbbb" }],
                "properties": {
                    "pinnedItems": "[{\"itemId\":\"501\",\"itemType\":\"Message\"}]",
                    "chatModalityType": "threads"
                }
            }),
        )
    });
    let (open, members, layout, meeting, tabs) = tokio::join!(
        open_reads(&client, chat),
        teams_cli::api::thread_member_ids(&client, chat),
        teams_cli::api::messages::thread_modality(&client, chat),
        teams_cli::api::chat_meeting(&client, chat),
        // (The chat's tabs: its thread's properties, TASK-0881's re-measure.)
        teams_cli::api::tab_add::thread_properties(&client, chat),
    );
    let (page, state, horizons, rc, pins) = open;
    assert!(page.is_ok() && state.is_ok() && horizons.is_ok() && rc.is_ok());
    assert_eq!(pins.unwrap(), ["501"]);
    assert_eq!(members.unwrap().len(), 2);
    assert_eq!(layout.unwrap().as_deref(), Some("threads"));
    assert!(meeting.unwrap().is_none());
    assert_eq!(tabs.unwrap()["chatModalityType"], "threads");
    assert_eq!(server.requests_to(&format!("{thread}?")).len(), 1);
    for prefix in [
        format!("{conv}/messages"),
        format!("{conv}?"),
        format!("{thread}/consumptionhorizons"),
        format!("{conv}/rcmetadata"),
    ] {
        assert_eq!(server.requests_to(&prefix).len(), 1, "{prefix}");
    }
}

/// 0.6.1 (S4): a rich message goes to the chat it was sent in, with what
/// its box set then (quote, delivery option, schedule), though another
/// chat is clicked while its pictures upload. (Before: the upload's end
/// read the chat shown and the box again: the message went to the other
/// chat, and a scheduled one at once.)
#[tokio::test]
async fn a_rich_message_goes_to_the_chat_it_was_sent_in() {
    let server = MockServer::start();
    let _client = server.sign_in();
    let a = "19:rich-a-net061@thread.v2";
    let b = "19:rich-b-net061@thread.v2";
    let url = |c: &str| {
        format!(
            "{CHAT_SVC}/v1/users/ME/conversations/{}/messages",
            c.replace(':', "%3A").replace('@', "%40")
        )
    };
    for c in [a, b] {
        server.json("POST", &url(c), 201, json!({ "OriginalArrivalTime": 1 }));
    }
    let later = teams_cli::clock::now_ms() + 3_600_000;
    let quote = api::messages::Quote {
        message_id: "1797900000001".into(),
        sender_mri: "8:orgid:bbbb".into(),
        sender_name: "Bee".into(),
        preview: "the question".into(),
    };
    let mut chat = super::super::chat::ChatRust::showing_for_tests(a);
    chat.reply_quote = Some(quote.clone());
    chat.next_importance = "urgent".into();
    chat.next_schedule_ms = Some(later);
    // Send, in chat A: a pasted picture starts uploading...
    let send = chat.rich_send("<p>hello A</p>".into(), Vec::new()).unwrap();
    // ... chat B is clicked meanwhile ...
    chat.select_for_tests(b);
    // ... and the upload ends (its references set for the message).
    chat.next_ams_refs = vec!["0-pic-net061".into()];
    let (o, schedule) = chat.finish_rich(send, &[]).unwrap();
    assert_eq!(o.conversation_id, a);
    assert_eq!(schedule, Some(later), "its schedule kept");
    let _ = api::outbox::post(&o).await;
    assert!(server.requests_to(&url(b)).is_empty(), "nothing to B");
    let sent = server.requests_to(&url(a));
    assert_eq!(sent.len(), 1);
    let body = sent[0].json();
    assert_eq!(
        body["content"],
        format!("{}<p>hello A</p>", api::messages::quote_html(&quote))
    );
    assert_eq!(body["properties"]["importance"], "urgent");
    assert_eq!(body["amsreferences"], json!(["0-pic-net061"]));
}

/// 0.6.1 (S5, S6): a notification banner's quick reply to another chat
/// takes nothing the compose box set for the open one (its quote, delivery
/// option, schedule, Loop component, link preview, app card, post fields):
/// its text alone, to that chat; and the box keeps what it set. (Before:
/// enqueue took them all, and outgoing() cloned the preview and card.)
#[tokio::test]
async fn a_banner_reply_takes_nothing_the_compose_box_set() {
    let server = MockServer::start();
    let _client = server.sign_in();
    let a = "19:banner-a-net061@thread.v2";
    let x = "19:banner-x-net061@thread.v2";
    let url = |c: &str| {
        format!(
            "{CHAT_SVC}/v1/users/ME/conversations/{}/messages",
            c.replace(':', "%3A").replace('@', "%40")
        )
    };
    for c in [a, x] {
        server.json("POST", &url(c), 201, json!({ "OriginalArrivalTime": 1 }));
    }
    let mut chat = super::super::chat::ChatRust::showing_for_tests(a);
    chat.reply_quote = Some(api::messages::Quote {
        message_id: "1797900000002".into(),
        sender_mri: "8:orgid:bbbb".into(),
        sender_name: "Bee".into(),
        preview: "for A".into(),
    });
    chat.next_importance = "urgent".into();
    chat.next_schedule_ms = Some(teams_cli::clock::now_ms() + 3_600_000);
    chat.next_url_preview = Some(teams_cli::api::url_preview::UrlPreview {
        url: "https://example.com/for-a".into(),
        title: "For A".into(),
        enabled: true,
        ..Default::default()
    });
    chat.next_app_card = Some(teams_cli::api::link_unfurl::AppCard {
        url: "https://example.com/card-for-a".into(),
        app_id: "app-for-a".into(),
        ..Default::default()
    });
    let o = chat.banner_outgoing(x, "on my way").unwrap();
    assert_eq!(o.conversation_id, x);
    assert!(o.quote.is_none() && o.importance.is_empty() && o.loop_component.is_none());
    assert!(o.url_preview.is_none() && !o.url_preview_on_send && o.app_card.is_none());
    let _ = api::outbox::post(&o).await;
    assert!(server.requests_to(&url(a)).is_empty(), "nothing to A");
    let sent = server.requests_to(&url(x));
    assert_eq!(sent.len(), 1);
    let body = sent[0].json();
    assert_eq!(body["content"], api::outbox::plain_html("on my way"));
    assert_eq!(body["properties"]["importance"], "");
    assert_eq!(body["properties"]["links"], "[]");
    // The box keeps what it set for its own chat.
    let kept = chat.take_compose();
    assert!(kept.quote.is_some() && kept.importance == "urgent" && kept.schedule_ms.is_some());
    assert!(kept.url_preview.is_some() && kept.app_card.is_some());
}

/// 0.6.1 (S5): a channel window's new post takes the post fields its
/// composer set, and no link preview or app card of the main window's.
#[tokio::test]
async fn a_channel_window_post_takes_no_preview_of_the_main_window() {
    let server = MockServer::start();
    let _client = server.sign_in();
    let channel = "19:post-net061@thread.tacv2";
    let url = format!(
        "{CHAT_SVC}/v1/users/ME/conversations/{}/messages",
        channel.replace(':', "%3A").replace('@', "%40")
    );
    server.json("POST", &url, 201, json!({ "OriginalArrivalTime": 1 }));
    let mut chat = super::super::chat::ChatRust::showing_for_tests("19:main-net061@thread.v2");
    chat.next_url_preview = Some(teams_cli::api::url_preview::UrlPreview {
        url: "https://example.com/main".into(),
        title: "Main".into(),
        enabled: true,
        ..Default::default()
    });
    chat.next_app_card = Some(teams_cli::api::link_unfurl::AppCard {
        url: "https://example.com/main-card".into(),
        app_id: "app-main".into(),
        ..Default::default()
    });
    let o = chat.channel_post_outgoing(channel, "<p>news</p>".into(), String::new(), None);
    assert!(o.url_preview.is_none() && !o.url_preview_on_send && o.app_card.is_none());
    let _ = api::outbox::post(&o).await;
    let sent = server.requests_to(&url);
    assert_eq!(sent.len(), 1);
    let body = sent[0].json();
    assert_eq!(body["content"], "<p>news</p>");
    assert_eq!(body["properties"]["links"], "[]");
}

/// A listed legacy channel (#404) through 0.6.1's outgoing builders: a
/// post there is the channel's (in_channel, which the outbox needs to send
/// its post fields and its other channels), keeps its post fields, and
/// goes to channels only among its others; the same suffix the teams list
/// doesn't name is a group chat, with none; a reply in the channel's
/// thread is the channel's too.
#[test]
fn a_listed_legacy_channels_post_keeps_its_post_fields() {
    let legacy = "19:legacy-net061@thread.skype";
    let other = "19:other-net061@thread.skype";
    let unlisted = "19:group-net061@thread.skype";
    let modern = "19:modern-net061@thread.tacv2";
    let post = || {
        super::super::NextPost::from_json(
            &json!({
                "subject": "News",
                "replyPermission": "AuthorAndOwners",
                "crossPost": [legacy, other, unlisted, modern],
            })
            .to_string(),
        )
    };
    let mut chat = super::super::chat::ChatRust::showing_for_tests("19:main-net061@thread.v2");
    chat.teams_for_tests(&json!([{ "channels": [{ "id": legacy }, { "id": other }] }]));
    chat.next_post = post();
    let o = chat.channel_post_outgoing(legacy, "<p>news</p>".into(), String::new(), None);
    assert!(o.in_channel);
    assert_eq!(o.subject, "News");
    assert_eq!(o.reply_permission, "AuthorAndOwners");
    assert_eq!(o.cross_post_channels, [other, modern]);
    chat.next_post = post();
    let o = chat.channel_post_outgoing(unlisted, "<p>news</p>".into(), String::new(), None);
    assert!(!o.in_channel);
    assert!(o.subject.is_empty() && o.reply_permission.is_empty());
    assert!(o.cross_post_channels.is_empty());
    let reply = chat
        .banner_outgoing(&format!("{legacy};messageid=1797900000001"), "thanks")
        .unwrap();
    assert!(reply.in_channel);
    assert!(reply.subject.is_empty());
}

/// 0.6.1 (S4): a rich message whose pictures couldn't upload goes back to
/// the chat it was sent in, never to the one clicked meanwhile: its HTML,
/// pictures, quote, delivery option and schedule as at Send, into that
/// chat's kept draft (it isn't shown), with a draft typed there since after
/// it; and nothing is posted anywhere.
#[tokio::test]
async fn a_rich_message_that_cant_upload_goes_back_to_its_own_chat() {
    let server = MockServer::start();
    let _client = server.sign_in();
    let a = "19:back-a-net061@thread.v2";
    let b = "19:back-b-net061@thread.v2";
    let later = teams_cli::clock::now_ms() + 3_600_000;
    let quote = api::messages::Quote {
        message_id: "1797900000003".into(),
        sender_mri: "8:orgid:bbbb".into(),
        sender_name: "Bee".into(),
        preview: "the question".into(),
    };
    let picture = json!({ "src": "file:///tmp/pasted-net061.png", "kind": "pasted",
        "path": "file:///tmp/pasted-net061.png" });
    let html =
        "<html><body><p>see this</p><img src=\"file:///tmp/pasted-net061.png\" /></body></html>";
    let mut chat = super::super::chat::ChatRust::showing_for_tests(a);
    chat.reply_quote = Some(quote.clone());
    chat.next_importance = "high".into();
    chat.next_schedule_ms = Some(later);
    let send = chat.rich_send(html.into(), vec![picture.clone()]).unwrap();
    chat.select_for_tests(b);
    // B's own box state stays B's.
    chat.next_importance = "urgent".into();
    let back = chat.rich_back(send).unwrap();
    assert_eq!(back.chat, a);
    assert!(!back.open, "A isn't shown: it goes to A's kept draft");
    let d = back.draft;
    assert_eq!(d["html"], html);
    assert_eq!(d["media"], json!([picture]));
    assert_eq!(d["quote"], serde_json::to_value(&quote).unwrap());
    assert_eq!(d["scheduleAt"], later);
    assert_eq!(d["importance"], "high");
    assert_eq!(chat.next_importance, "urgent");
    // Over the draft typed in A since (formatted, with a picture of its
    // own): the message first, then that draft whole, both pictures kept.
    let newer = json!({ "src": "file:///tmp/newer-net061.png", "kind": "pasted" });
    let kept = Draft {
        text: "and another thing".into(),
        html: "<p>and <b>another</b> thing</p><img src=\"file:///tmp/newer-net061.png\" />".into(),
        media: vec![newer.clone()],
        ..Default::default()
    };
    let draft = super::super::chat::returned_draft(d, kept);
    assert_eq!(draft.text, "see this\nand another thing");
    assert_eq!(
        draft.html,
        "<html><body><p>see this</p><img src=\"file:///tmp/pasted-net061.png\" />\
         <p>and <b>another</b> thing</p><img src=\"file:///tmp/newer-net061.png\" />\
         </body></html>"
    );
    // (RichText's export, as the box sends it: back through the importer,
    // TASK-1020.)
    assert!(!draft.qt_html);
    assert_eq!(draft.quote, Some(quote.clone()));
    assert_eq!(draft.schedule_ms, later);
    assert_eq!(draft.importance, "high");
    assert_eq!(draft.media, vec![picture, newer]);
    // Its quote, delivery option and schedule stay through the box's own
    // saves of it (edited, saved in RichText's form), as after a restart.
    let saved = super::super::chat::saved_draft(
        draft,
        "see this, edited".into(),
        "<p>see this, edited</p>".into(),
        Vec::new(),
        7,
    );
    assert!(!saved.qt_html);
    assert_eq!(saved.quote, Some(quote));
    assert_eq!(saved.schedule_ms, later);
    assert_eq!(saved.importance, "high");
    assert_eq!(saved.html, "<p>see this, edited</p>");
    assert!(
        server
            .requests()
            .iter()
            .all(|r| !(r.method == "POST" && r.url.contains("/messages"))),
        "nothing sent"
    );
    // Still shown when it comes back: to its box (QML's onComposeReturned).
    let mut shown = super::super::chat::ChatRust::showing_for_tests(a);
    let send = shown.rich_send("<p>x</p>".into(), Vec::new()).unwrap();
    assert!(shown.rich_back(send).unwrap().open);
}

/// 0.6.1 (S4): signed out, or in as another account, while a rich
/// message's pictures upload: the rest of the send doesn't go out under the
/// new sign-in, and nothing goes back into a draft.
#[tokio::test]
async fn a_rich_message_doesnt_go_under_another_sign_in() {
    let server = MockServer::start();
    let _client = server.sign_in();
    let a = "19:session-a-net061@thread.v2";
    let mut chat = super::super::chat::ChatRust::showing_for_tests(a);
    let mut send = chat
        .rich_send("<p>for the first account</p>".into(), Vec::new())
        .unwrap();
    assert_eq!(send.session, teams_cli::auth::session());
    // (The session moved on since Send, as sign-out or sign-in renews it.)
    send.session = send.session.wrapping_sub(1);
    chat.next_ams_refs = vec!["0-pic-session-net061".into()];
    assert!(chat.finish_rich(send.clone(), &[]).is_none());
    assert!(
        chat.next_ams_refs.is_empty(),
        "the upload's references aren't left for the next send"
    );
    assert!(chat.rich_back(send).is_none());
    assert!(
        server
            .requests()
            .iter()
            .all(|r| !(r.method == "POST" && r.url.contains("/messages"))),
        "nothing sent"
    );
}

/// 0.6.1: with files and a Loop component in the box, the files message
/// takes its quote and delivery option, and the Loop component goes in the
/// message QML sends after it (`sendRich("")`), to the same chat. (Before
/// the fix, the files send took the component too, and it was lost.)
#[tokio::test]
async fn a_loop_component_goes_after_the_files_in_its_own_message() {
    let server = MockServer::start();
    let _client = server.sign_in();
    let a = "19:files-loop-net061@thread.v2";
    let url = format!(
        "{CHAT_SVC}/v1/users/ME/conversations/{}/messages",
        a.replace(':', "%3A").replace('@', "%40")
    );
    server.json("POST", &url, 201, json!({ "OriginalArrivalTime": 1 }));
    let quote = api::messages::Quote {
        message_id: "1797900000005".into(),
        sender_mri: "8:orgid:bbbb".into(),
        sender_name: "Bee".into(),
        preview: "about the files".into(),
    };
    let mut chat = super::super::chat::ChatRust::showing_for_tests(a);
    chat.reply_quote = Some(quote.clone());
    chat.next_importance = "high".into();
    chat.next_loop = Some(api::outbox::LoopEmbed {
        component_url: "https://loop.example/files-net061".into(),
        card_client_id: "card-files-net061".into(),
    });
    // The files message: its quote and delivery option.
    let (files_quote, files_importance) = chat.take_files_compose();
    assert_eq!(files_quote, Some(quote));
    assert_eq!(files_importance, "high");
    // Then the Loop component, on its own.
    let send = chat.rich_send(String::new(), Vec::new()).unwrap();
    let (o, schedule) = chat.finish_rich(send, &[]).unwrap();
    assert_eq!(schedule, None);
    assert_eq!(o.conversation_id, a);
    let _ = api::outbox::post(&o).await;
    let sent = server.requests_to(&url);
    assert_eq!(sent.len(), 1);
    let body = sent[0].json();
    assert_eq!(
        body["content"],
        api::outbox::loop_embed_span("card-files-net061")
    );
    assert!(
        body["properties"]["cards"]
            .as_str()
            .unwrap_or_default()
            .contains("https://loop.example/files-net061")
    );
    // (Its quote and delivery option went with the files.)
    assert_eq!(body["properties"]["importance"], "");
}

/// 0.6.1: a returned message's quote, delivery option and schedule, each
/// cleared in the box, stay cleared in its kept draft (the box's options go
/// with each save: switching away and back keeps them cleared); a draft
/// that never carried any takes none from the box.
#[test]
fn a_returned_drafts_options_cleared_in_the_box_stay_cleared() {
    use super::super::chat::{draft_options_from_box, saved_draft};
    let quote = api::messages::Quote {
        message_id: "1797900000006".into(),
        sender_mri: "8:orgid:bbbb".into(),
        sender_name: "Bee".into(),
        preview: "q".into(),
    };
    let returned = || Draft {
        text: "later".into(),
        quote: Some(quote.clone()),
        schedule_ms: 1_900_000_000_000,
        importance: "urgent".into(),
        ..Default::default()
    };
    let shown =
        json!({ "quote": quote, "importance": "urgent", "scheduleAt": 1_900_000_000_000_i64 });
    // As loaded: nothing changes.
    let mut d = returned();
    assert!(!draft_options_from_box(&mut d, &shown));
    // Each removed in the box, then the chat left (its save) and opened
    // again (the save of that draft as the box keeps it): gone.
    for (cleared, check) in [
        (
            "quote",
            (|d: &Draft| d.quote.is_none()) as fn(&Draft) -> bool,
        ),
        ("importance", |d: &Draft| d.importance.is_empty()),
        ("scheduleAt", |d: &Draft| d.schedule_ms == 0),
    ] {
        let mut d = returned();
        let mut box_now = shown.clone();
        box_now[cleared] = match cleared {
            "quote" => serde_json::Value::Null,
            "importance" => "".into(),
            _ => 0.into(),
        };
        assert!(draft_options_from_box(&mut d, &box_now), "{cleared}");
        let d = saved_draft(d, "later".into(), "<p>later</p>".into(), Vec::new(), 9);
        assert!(check(&d), "{cleared} stays cleared");
        // The other two stay.
        let left = [
            d.quote.is_some(),
            !d.importance.is_empty(),
            d.schedule_ms > 0,
        ];
        assert_eq!(left.iter().filter(|x| **x).count(), 2, "{cleared}");
    }
    // A draft that never carried any takes none of the box's.
    let mut plain = Draft {
        text: "plain".into(),
        ..Default::default()
    };
    assert!(!draft_options_from_box(&mut plain, &shown));
    assert!(plain.quote.is_none() && plain.importance.is_empty() && plain.schedule_ms == 0);
}

/// TASK-0978: a message whose pictures couldn't upload while its chat is
/// open comes back in the box, and its quote, delivery option and schedule
/// go into its chat's draft too (as the closed chat's path keeps them):
/// the box's text saves keep them, so switching chats or a restart brings
/// them back. Before, only the box had them, and a scheduled retry sent at
/// once after switching chats.
#[test]
fn an_open_chats_returned_message_keeps_its_options_in_its_draft() {
    use super::super::chat::{draft_options_from_box, returned_options_kept, saved_draft};
    use std::collections::HashMap;
    let quote = api::messages::Quote {
        message_id: "1797900000007".into(),
        sender_mri: "8:orgid:bbbb".into(),
        sender_name: "Bee".into(),
        preview: "q".into(),
    };
    let back = json!({
        "text": "with a picture", "html": "<p>with a picture</p>", "qtHtml": true, "media": [],
        "quote": quote, "scheduleAt": 1_900_000_000_000_i64, "importance": "urgent",
    });
    let has_all = |d: &Draft| {
        d.quote.as_ref().map(|q| q.message_id.as_str()) == Some("1797900000007")
            && d.schedule_ms == 1_900_000_000_000
            && d.importance == "urgent"
    };
    // Its draft went when the box emptied at Send: a draft of the message.
    let mut drafts = HashMap::new();
    assert!(returned_options_kept(&mut drafts, "19:a@thread.v2", &back));
    assert!(has_all(&drafts["19:a@thread.v2"]));
    assert_eq!(drafts["19:a@thread.v2"].text, "with a picture");
    // The box's saves as you leave and come back: the options stay, and
    // one cleared in the box goes.
    let d = drafts.remove("19:a@thread.v2").unwrap();
    let mut d = saved_draft(
        d,
        "with a picture".into(),
        "<p>with a picture</p>".into(),
        Vec::new(),
        9,
    );
    assert!(has_all(&d));
    let shown = json!({ "quote": quote, "importance": "urgent", "scheduleAt": 0 });
    assert!(draft_options_from_box(&mut d, &shown));
    assert_eq!(d.schedule_ms, 0);
    // Text typed there since, saved: it stays, and takes the options.
    let mut drafts = HashMap::from([(
        "19:a@thread.v2".to_string(),
        Draft {
            text: "typed since".into(),
            ..Default::default()
        },
    )]);
    assert!(returned_options_kept(&mut drafts, "19:a@thread.v2", &back));
    assert_eq!(drafts["19:a@thread.v2"].text, "typed since");
    assert!(has_all(&drafts["19:a@thread.v2"]));
    // A message that set none: no draft made, none changed.
    let plain = json!({ "text": "x", "html": "<p>x</p>", "media": [], "quote": null, "scheduleAt": 0, "importance": "" });
    let mut drafts = HashMap::new();
    assert!(!returned_options_kept(
        &mut drafts,
        "19:a@thread.v2",
        &plain
    ));
    assert!(drafts.is_empty());
}

/// TASK-0978: a message kept in its box (refused at Send, or held with its
/// clip) has its quote, delivery option and schedule kept in its chat's
/// draft, which carried none before (keep_draft_options): the box's saves
/// keep them from then on, and clear what the box clears.
#[test]
fn a_kept_messages_options_go_into_a_plain_draft() {
    use super::super::chat::{draft_options_from_box, keep_options_in_draft, saved_draft};
    let mut d = Draft {
        text: "too long".into(),
        ..Default::default()
    };
    let options =
        json!({ "quote": null, "importance": "important", "scheduleAt": 1_900_000_000_000_i64 });
    assert!(keep_options_in_draft(&mut d, &options));
    assert!(!keep_options_in_draft(&mut d, &options));
    let mut d = saved_draft(d, "shorter".into(), String::new(), Vec::new(), 9);
    assert_eq!(
        (d.schedule_ms, d.importance.as_str()),
        (1_900_000_000_000, "important")
    );
    assert!(draft_options_from_box(
        &mut d,
        &json!({ "quote": null, "importance": "", "scheduleAt": 1_900_000_000_000_i64 })
    ));
    assert!(d.importance.is_empty() && d.schedule_ms == 1_900_000_000_000);
}

/// 0.6.4: a chat opened while the chat service holds calls (a 429 seconds
/// into a first sign-in) is asked for again when the hold ends, and loads:
/// 0.6.3 left it empty until another chat was opened. Asked before then,
/// it isn't sent.
#[tokio::test]
async fn a_chat_opened_while_throttled_loads_when_the_hold_ends() {
    use super::super::chat::messages_retry_wait;
    use std::time::Duration;
    let server = MockServer::start();
    let client = server.sign_in();
    let chat = "19:retry-064@thread.v2";
    let url = format!(
        "{CHAT_SVC}/v1/users/ME/conversations/{}/messages",
        api::path_segment(chat)
    );
    server.sequence(
        "GET",
        &url,
        vec![
            Reply::json(429, json!({})).header("retry-after", "4"),
            Reply::json(200, json!({ "messages": [] })),
        ],
    );
    let e = api::messages::read_timeline_page(&client, chat, 20, None)
        .await
        .unwrap_err();
    let wait = messages_retry_wait(&e, 1).expect("throttled: asked again");
    assert!(
        wait > Duration::from_secs(4) && wait <= Duration::from_secs(6),
        "{wait:?}"
    );
    // Asked again during the hold (more than the 2 s the gate waits out):
    // refused here, before it goes, its own wait the hold's end too.
    let e = api::messages::read_timeline_page(&client, chat, 20, None)
        .await
        .unwrap_err();
    assert!(format!("{e:#}").contains("throttled"), "{e:#}");
    assert!(
        messages_retry_wait(&e, 2)
            .is_some_and(|w| w > Duration::from_secs(3) && w <= Duration::from_secs(6))
    );
    assert_eq!(server.requests_to(&url).len(), 1);
    tokio::time::sleep(wait).await;
    assert!(
        api::messages::read_timeline_page(&client, chat, 20, None)
            .await
            .is_ok()
    );
    assert_eq!(server.requests_to(&url).len(), 2);
}

/// How long before the open chat is asked for again (issue #671, with
/// 0.6.4's): a throttle's own wait (at most its 144 s hold) and a little
/// more; an error that may pass 5, 15, 30, then every 60 s; never for one
/// waiting won't change (forbidden, not found, a bad request: a chat left
/// was asked for every 60 s for ever).
#[test]
fn a_chats_failed_load_is_asked_again_only_when_it_may_pass() {
    use super::super::chat::messages_retry_wait;
    use std::time::Duration;
    let http = |status: u16, retry_after: Option<u64>| -> anyhow::Error {
        teams_cli::api::client::HttpError {
            status,
            url: format!("{CHAT_SVC}/v1/users/ME/conversations/c/messages"),
            body: String::new(),
            retry_after: retry_after.map(Duration::from_secs),
        }
        .into()
    };
    let within = |w: Option<Duration>, lo: u64, hi: u64| {
        w.is_some_and(|w| w >= Duration::from_secs(lo) && w <= Duration::from_secs(hi))
    };
    assert!(within(messages_retry_wait(&http(429, Some(20)), 1), 21, 22));
    assert!(within(messages_retry_wait(&http(429, None), 1), 11, 12));
    assert!(within(
        messages_retry_wait(&http(429, Some(900)), 1),
        145,
        146
    ));
    for status in [400, 401, 403, 404, 410] {
        assert_eq!(
            messages_retry_wait(&http(status, None), 1),
            None,
            "{status}"
        );
    }
    for (failures, secs) in [(1, 5), (2, 15), (3, 30), (4, 60)] {
        assert_eq!(
            messages_retry_wait(&http(503, None), failures),
            Some(Duration::from_secs(secs))
        );
    }
    assert_eq!(
        messages_retry_wait(&http(408, None), 1),
        Some(Duration::from_secs(5))
    );
    assert_eq!(
        messages_retry_wait(&anyhow::anyhow!("operation timed out"), 2),
        Some(Duration::from_secs(15))
    );
    // (No limit on the rest: the pane says why and offers Retry, and asks
    // again every 60 s, issue #671.)
    assert_eq!(
        messages_retry_wait(&http(503, None), 9),
        Some(Duration::from_secs(60))
    );
    assert!(within(messages_retry_wait(&http(429, Some(3)), 9), 4, 5));
}

/// 0.6.4: a retry goes only for the chat still open, the newest one asked
/// for, under the sign-in it was asked under: not after another chat was
/// opened, a sign-out or another account's sign-in.
#[test]
fn a_chats_retry_goes_only_while_it_is_open_under_the_same_sign_in() {
    use super::super::chat::{ChatRust, messages_retry_due};
    let chat = "19:retry-due-064@thread.v2";
    let mut c = ChatRust::showing_for_tests(chat);
    c.messages_retry_seq = 3;
    assert!(messages_retry_due(&c, chat, 3, 7, 7));
    // A newer retry (or another chat's) replaced it.
    assert!(!messages_retry_due(&c, chat, 2, 7, 7));
    // Signed out, or signed in again (as anyone), while it waited.
    assert!(!messages_retry_due(&c, chat, 3, 7, 8));
    // The chat left while it waited.
    c.select_for_tests("19:retry-other-064@thread.v2");
    assert!(!messages_retry_due(&c, chat, 3, 7, 7));
    c.select_for_tests("");
    assert!(!messages_retry_due(&c, "", 3, 7, 7));
}

/// TASK-1024: a channel post with only its subject (or headline, banner,
/// reply setting or other channels) and no text yet is kept when you leave
/// the channel, as a draft of its own: an empty box keeps no draft, and
/// 0.6.4's first build lost it there. An untouched post composer makes
/// none; one whose fields are cleared, or closed, leaves none behind. Such
/// a draft is its channel's box's alone: not in Drafts, not roamed.
#[test]
fn a_posts_fields_alone_are_kept_when_you_leave_its_channel() {
    use super::super::chat::{
        box_options_into_drafts, options_into_drafts, post_fields_only, post_set, saved_draft,
    };
    use std::collections::HashMap;
    let chan = "19:post-fields-1024@thread.tacv2";
    let fields = |subject: &str| {
        json!({ "subject": subject, "title": "", "theme": "", "image": "", "imageWidth": 0,
                "imageHeight": 0, "replyPermission": "", "crossPost": [] })
    };
    let leaving = |post: serde_json::Value| json!({ "quote": null, "importance": "", "scheduleAt": 0, "post": post });
    let mut drafts: HashMap<String, Draft> = HashMap::new();
    // The composer opened and left untouched: no draft.
    assert_eq!(
        options_into_drafts(&mut drafts, chan, &leaving(fields("")), 5),
        (false, false)
    );
    assert_eq!(
        options_into_drafts(&mut drafts, chan, &leaving(fields("  ")), 5),
        (false, false)
    );
    assert!(drafts.is_empty());
    // Each field alone counts.
    for (k, v) in [
        ("subject", json!("Plans")),
        ("title", json!("Headline")),
        ("theme", json!("0")),
        ("image", json!("/tmp/banner.png")),
        ("replyPermission", json!("AuthorAndOwners")),
        ("crossPost", json!([{ "id": "19:other@thread.tacv2" }])),
    ] {
        let mut p = fields("");
        p[k] = v;
        assert!(post_set(Some(&p)), "{k}");
    }
    assert!(!post_set(Some(&fields(""))) && !post_set(None));
    // A subject alone, the body empty: kept, and brought back whole.
    assert_eq!(
        options_into_drafts(&mut drafts, chan, &leaving(fields("Plans")), 5),
        (true, true)
    );
    let d = &drafts[chan];
    assert_eq!(d.post.as_ref().unwrap()["subject"], "Plans");
    assert!(d.text.is_empty() && d.time == 5);
    assert!(post_fields_only(d), "not in Drafts, not roamed");
    assert_eq!(
        options_into_drafts(&mut drafts, chan, &leaving(fields("Plans")), 6),
        (true, false)
    );
    // A body typed: a draft as any other (listed, roamed), its fields kept.
    let typed = saved_draft(
        drafts.remove(chan).unwrap(),
        "the plan".into(),
        String::new(),
        Vec::new(),
        7,
    );
    assert!(!post_fields_only(&typed));
    assert_eq!(typed.post.as_ref().unwrap()["subject"], "Plans");
    // ...then cleared: the save removes the draft (store_draft), and the
    // box's options keep the fields again.
    drafts.clear();
    assert_eq!(
        options_into_drafts(&mut drafts, chan, &leaving(fields("Plans")), 8),
        (true, true)
    );
    assert!(post_fields_only(&drafts[chan]));
    // Its subject cleared: nothing left, the draft goes.
    assert_eq!(
        options_into_drafts(&mut drafts, chan, &leaving(fields("")), 9),
        (true, true)
    );
    assert!(drafts.is_empty());
    // The composer closed (no post): the box's save leaves none either.
    options_into_drafts(&mut drafts, chan, &leaving(fields("Plans")), 10);
    assert!(box_options_into_drafts(
        &mut drafts,
        chan,
        &leaving(serde_json::Value::Null)
    ));
    assert!(drafts.is_empty());
    // A draft with text keeps its text whatever the composer holds.
    drafts.insert(
        chan.into(),
        Draft {
            text: "words".into(),
            ..Default::default()
        },
    );
    options_into_drafts(&mut drafts, chan, &leaving(fields("")), 11);
    assert_eq!(drafts[chan].text, "words");
    assert!(
        box_options_into_drafts(&mut drafts, chan, &leaving(serde_json::Value::Null))
            && drafts[chan].text == "words"
    );
}

/// 0.6.1: a rich message's finished send clears only the draft its chat had
/// at Send, as it was then. A newer message typed there while its pictures
/// uploaded, saved when you left the chat, stays (Codex on #851: the
/// finished send cleared it, and with it that newer message).
#[test]
fn a_finished_rich_send_leaves_a_draft_written_since() {
    let a = "19:since-a-net061@thread.v2";
    let b = "19:since-b-net061@thread.v2";
    let picture = json!({ "src": "file:///tmp/since-net061.png", "kind": "pasted" });
    let draft = |text: &str, time: u64| Draft {
        text: text.into(),
        html: format!("<p>{text}</p>"),
        time,
        ..Default::default()
    };
    let mut chat = super::super::chat::ChatRust::showing_for_tests(a);
    // The message as the box's typing kept it, then sent.
    chat.drafts = Some(std::collections::HashMap::from([(
        a.to_string(),
        draft("see this", 5),
    )]));
    let send = chat
        .rich_send("<p>see this</p>".into(), vec![picture.clone()])
        .unwrap();
    // Still that draft when it goes: done with it.
    assert!(chat.sent_draft_is_done(&send));
    // The box's save after Send dropped it, a newer message was typed and
    // the chat left (its save) before the picture was up: it stays.
    chat.drafts.as_mut().unwrap().remove(a);
    chat.drafts
        .as_mut()
        .unwrap()
        .insert(a.to_string(), draft("and another thing", 9));
    chat.select_for_tests(b);
    assert!(!chat.sent_draft_is_done(&send));
    // Nothing kept at Send, one written since: it stays too.
    let mut chat = super::super::chat::ChatRust::showing_for_tests(a);
    chat.drafts = Some(std::collections::HashMap::new());
    let send = chat
        .rich_send("<p>see this</p>".into(), vec![picture])
        .unwrap();
    chat.drafts
        .as_mut()
        .unwrap()
        .insert(a.to_string(), draft("and another thing", 9));
    assert!(!chat.sent_draft_is_done(&send));
}

/// 0.6.1: a rich message with a Loop component whose pictures can't upload
/// comes back with the component's link after its text, on its own line
/// (the box can't take the component back: it would make a new one), so
/// sending it again doesn't silently drop it (Codex on #851).
#[test]
fn a_returned_messages_loop_component_comes_back_as_its_link() {
    let a = "19:loopback-a-net061@thread.v2";
    let picture = json!({ "src": "file:///tmp/loopback-net061.png", "kind": "pasted" });
    let html = "<html><body><p>see this</p></body></html>";
    let mut chat = super::super::chat::ChatRust::showing_for_tests(a);
    chat.next_loop = Some(api::outbox::LoopEmbed {
        component_url: "https://contoso.sharepoint.com/:fl:/g/x?a=1&b=2".into(),
        card_client_id: "card-loopback-net061".into(),
    });
    let send = chat.rich_send(html.into(), vec![picture]).unwrap();
    let back = chat.rich_back(send).unwrap();
    assert!(back.loop_as_link);
    assert_eq!(
        back.draft["html"],
        "<html><body><p>see this</p>\
         <p><a href=\"https://contoso.sharepoint.com/:fl:/g/x?a=1&amp;b=2\">\
         https://contoso.sharepoint.com/:fl:/g/x?a=1&amp;b=2</a></p></body></html>"
    );
    let text = back.draft["text"].as_str().unwrap_or_default();
    assert!(text.contains("see this"), "{text}");
    assert!(
        text.contains("https://contoso.sharepoint.com/:fl:/g/x?a=1&b=2"),
        "{text}"
    );
    // Without one, the message as it was.
    let mut chat = super::super::chat::ChatRust::showing_for_tests(a);
    let send = chat.rich_send(html.into(), Vec::new()).unwrap();
    let back = chat.rich_back(send).unwrap();
    assert!(!back.loop_as_link);
    assert_eq!(back.draft["html"], html);
}

/// A scheduled message Teams didn't take (offline, throttled, refused)
/// comes back as typed, into its chat's or thread's kept draft when no box
/// shows it: its text, pictures, quote, delivery option and time, ahead
/// of a draft typed there since. Its box and draft were cleared at Send:
/// TASK-1024: an announcement whose banner picture can't upload. Nothing of
/// it is posted (the upload comes first, and its failure stops there), so
/// it can't go twice; it goes back to its own channel's box or draft whole,
/// with its subject, headline, banner, reply setting, text, pictures and
/// time. In 0.6.3 it was lost, with only the error in the status bar.
#[tokio::test]
async fn a_post_whose_banner_cant_upload_posts_nothing_and_comes_back() {
    use super::super::chat::{apply_post, needs_banner_upload, new_outgoing, upload_banner};
    let server = MockServer::start();
    let client = server.sign_in();
    server.json(
        "POST",
        "https://us-api.asm.skype.com/v1/objects",
        500,
        json!({}),
    );
    let channel = "19:banner-back-1024@thread.tacv2";
    let dir = std::env::temp_dir().join(format!("ost-banner-1024-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let banner = dir.join("banner.png");
    std::fs::write(&banner, b"\x89PNG\r\n\x1a\nnot really").unwrap();
    let fields = json!({ "subject": "Quarterly plan", "title": "All hands", "theme": "3",
        "image": banner.to_string_lossy(), "imageWidth": 1200, "imageHeight": 300,
        "replyPermission": "AuthorAndOwners", "crossPost": [] });
    let mut o = new_outgoing(
        &cxx_qt_lib::QString::default(),
        channel,
        channel.into(),
        "<p>see the plan</p>".into(),
        String::new(),
        None,
        String::new(),
    );
    apply_post(
        &mut o,
        NextPost::from_json(&fields.to_string()).unwrap(),
        &cxx_qt_lib::QString::default(),
    );
    assert!(needs_banner_upload(&o));
    let failed = upload_banner(&client, &mut o).await;
    assert!(failed.is_err(), "the upload failed");
    assert!(
        o.banner_image.as_ref().is_some_and(|i| i.id.is_empty()),
        "not marked uploaded"
    );
    assert!(
        !server
            .requests_to("https://us-api.asm.skype.com")
            .is_empty()
    );
    assert!(
        server.requests_to(CHAT_SVC).is_empty(),
        "nothing posted before or after the banner's upload"
    );
    std::fs::remove_dir_all(&dir).unwrap();

    // Its box's copy goes along to submit_outgoing_back, which hands it
    // back on that failure (both send paths: plain and with pictures).
    let src = include_str!("backend_chat.rs");
    let at = src.find("pub(super) fn submit_outgoing_back(").unwrap();
    let body = &src[at..at + src[at..].find("\n    }\n").unwrap()];
    let upload = body.find("upload_banner(&client, &mut o)").unwrap();
    let submit = body.rfind("outbox().submit(o);").unwrap();
    assert!(upload < submit, "posted only after the upload");
    // (Posted at once only when it has no banner picture to upload.)
    assert!(body.contains(
        "if !needs_banner_upload(&o) {\n            let _rt = runtime().enter();\n            outbox().submit(o);\n            return;\n        }"
    ));
    let err = body.find("Err(e) => {").unwrap();
    assert!(body[err..].contains("back.is_some_and(|b| this.as_mut().give_back(b))"));
    assert!(src.contains("let back = (schedule.is_some() || banner).then(|| {"));
    assert!(src.contains("None => self.submit_outgoing_back(o, back),"));
    assert_eq!(
        src.matches("None => self.submit_outgoing_back(o, back),")
            .count(),
        2
    );
    assert!(src.contains(".then(|| self.rust().rich_back(refused_back))"));
    assert!(src.contains("let back = (schedule.is_some() || needs_banner_upload(&o))"));
}

/// TASK-1025: a scheduled announcement's banner picture is uploaded before
/// it is scheduled, and the scheduled draft references it (before, it was
/// never uploaded: the post arrived with a colour banner and nobody was
/// told). When the upload fails, nothing is scheduled.
#[tokio::test]
async fn a_scheduled_announcement_uploads_its_banner_first() {
    use super::super::chat::{apply_post, needs_banner_upload, new_outgoing, schedule_with_banner};
    const AMS: &str = "https://us-api.asm.skype.com";
    let channel = "19:banner-sched-1025@thread.tacv2";
    let dir = std::env::temp_dir().join(format!("ost-banner-1025-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let banner = dir.join("banner.png");
    std::fs::write(&banner, b"\x89PNG banner").unwrap();
    let fields = json!({ "subject": "Quarterly plan", "title": "All hands", "theme": "3",
        "image": banner.to_string_lossy(), "imageWidth": 1200, "imageHeight": 300,
        "replyPermission": "", "crossPost": [] });
    let post = || {
        let mut o = new_outgoing(
            &cxx_qt_lib::QString::default(),
            channel,
            channel.into(),
            "<p>see the plan</p>".into(),
            String::new(),
            None,
            String::new(),
        );
        apply_post(
            &mut o,
            NextPost::from_json(&fields.to_string()).unwrap(),
            &cxx_qt_lib::QString::default(),
        );
        o
    };
    let at = teams_cli::clock::now_ms() + 3_600_000;

    // Uploaded, then scheduled with it.
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("POST", AMS, 201, json!({ "id": "0-wus-d1-ban" }));
    server.on("PUT", AMS, |_| Reply::status(201));
    server.json(
        "POST",
        &format!("{CHAT_SVC}/v1/users/ME/drafts"),
        201,
        json!({ "id": "1797900001025" }),
    );
    let mut o = post();
    assert!(needs_banner_upload(&o));
    schedule_with_banner(&client, &mut o, at).await.unwrap();
    assert!(!needs_banner_upload(&o));
    let all = server.requests();
    let put = all.iter().position(|r| r.method == "PUT").unwrap();
    assert_eq!(all[put].body, b"\x89PNG banner");
    let draft = all
        .iter()
        .position(|r| r.url.starts_with(&format!("{CHAT_SVC}/v1/users/ME/drafts")))
        .unwrap();
    assert!(
        put < draft,
        "the picture is up before the post is scheduled"
    );
    let body = all[draft].json();
    assert_eq!(body["message"]["amsreferences"], json!(["0-wus-d1-ban"]));
    assert!(
        body["message"]["properties"]["cards"]
            .as_str()
            .is_some_and(|c| c.contains("0-wus-d1-ban") && c.contains("croppedImage")),
        "{}",
        body["message"]["properties"]["cards"]
    );

    // The upload refused: nothing scheduled, and the post still has its
    // picture to upload (it goes back to its box whole, TASK-1024).
    let server = MockServer::start();
    let client = server.sign_in();
    server.json("POST", AMS, 403, json!({}));
    let mut o = post();
    assert!(schedule_with_banner(&client, &mut o, at).await.is_err());
    assert!(needs_banner_upload(&o));
    assert!(server.requests_to(CHAT_SVC).is_empty(), "nothing scheduled");
    std::fs::remove_dir_all(&dir).unwrap();
    let src = include_str!("backend_chat.rs");
    let at = src.find("pub(super) fn schedule_outgoing(").unwrap();
    let body = &src[at..at + src[at..].find("\n    }\n").unwrap()];
    assert!(body.contains("schedule_with_banner(&client, &mut o, at_ms).await"));
    assert!(body.contains("back.is_some_and(|b| this.as_mut().give_back(b))"));
}

/// TASK-1024: a channel post that comes back to its box (Teams refused it
/// scheduled, or its pictures couldn't upload) or is left as a draft keeps
/// the post composer's fields: its subject, an announcement's headline,
/// banner colour and picture, who can reply and the other channels. In
/// 0.6.3 only its text, pictures, quote, Urgent and time came back.
#[tokio::test]
async fn a_channel_post_that_comes_back_keeps_its_post_fields() {
    use super::super::chat::{
        back_draft, draft_options_from_box, keep_options_in_draft, returned_draft,
        returned_options_kept, saved_draft,
    };
    let server = MockServer::start();
    let _client = server.sign_in();
    let channel = "19:post-back-1024@thread.tacv2";
    let other = "19:post-other-1024@thread.tacv2";
    let banner = "/tmp/ost-1024-banner.png";
    let fields = json!({ "subject": "Quarterly plan", "title": "All hands on Friday",
        "theme": "3", "image": banner, "imageWidth": 1200, "imageHeight": 300,
        "replyPermission": "AuthorAndOwners", "crossPost": [other] });
    let later = teams_cli::clock::now_ms() + 3_600_000;
    // The box's postFields, as setNextPost takes them, come back the same.
    let post = NextPost::from_json(&fields.to_string()).unwrap();
    assert_eq!(post.to_json(), Some(fields.clone()));
    // A Threads-layout channel's message has no post composer: none.
    let threads = NextPost::from_json(r#"{"threads":true,"subject":"x"}"#).unwrap();
    assert_eq!(threads.to_json(), None);

    // The picture path (rich_back): a refused scheduled post or one whose
    // pictures couldn't upload.
    let mut chat = super::super::chat::ChatRust::showing_for_tests(channel);
    chat.next_post = Some(post);
    chat.next_schedule_ms = Some(later);
    let html = "<html><body><p>see the plan</p></body></html>";
    let send = chat.rich_send(html.into(), Vec::new()).unwrap();
    let back = chat.rich_back(send).unwrap();
    assert_eq!(back.draft["post"], fields, "rich_back's draft");
    let draft = returned_draft(back.draft, Draft::default());
    assert_eq!(draft.post, Some(fields.clone()));
    assert_eq!(draft.schedule_ms, later);

    // The plain-text scheduled path (send_composed's back_draft).
    let plain = back_draft(
        &teams_cli::api::outbox::plain_html("see the plan"),
        json!([]),
        json!(null),
        later,
        "",
        Some(fields.clone()),
    );
    assert_eq!(plain["post"], fields);
    let src = include_str!("backend_chat.rs");
    let at = src
        .find("let back = (schedule.is_some() || banner).then(|| {")
        .unwrap();
    let end = at + src[at..].find("let o = compose_outgoing(").unwrap();
    assert!(
        src[at..end].contains("compose.post.as_ref().and_then(NextPost::to_json)"),
        "send_composed's scheduled back carries the post fields"
    );
    // A post kept with its draft only (no quote, flag or time) is kept.
    let mut drafts = std::collections::HashMap::new();
    assert!(returned_options_kept(&mut drafts, channel, &plain));
    assert_eq!(drafts[channel].post, Some(fields.clone()));

    // Through the box's saves, a restart (drafts.json) and draft_json.
    let saved = saved_draft(
        draft.clone(),
        "see the plan".into(),
        String::new(),
        Vec::new(),
        9,
    );
    assert_eq!(saved.post, Some(fields.clone()));
    let stored: Draft = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
    assert_eq!(stored.post, Some(fields.clone()));
    let mut kept = Draft {
        text: "see the plan".into(),
        ..Default::default()
    };
    // The box's own post fields kept with its draft (keepOptions, saveDraft),
    // whatever else it set; cleared there, they go.
    assert!(keep_options_in_draft(&mut kept, &json!({ "post": fields })));
    assert_eq!(kept.post, Some(fields.clone()));
    assert!(draft_options_from_box(&mut kept, &json!({ "post": null })));
    assert_eq!(kept.post, None);
    // A plain draft with none takes none from the box.
    assert!(!draft_options_from_box(
        &mut kept,
        &json!({ "post": fields })
    ));
    assert_eq!(kept.post, None);
    let src = include_str!("backend_chat.rs");
    let at = src.find("pub fn draft_json(").unwrap();
    let given = src[at..].find(r#"j["post"] = json!(d.post);"#);
    assert!(given.is_some_and(|i| i < 3000), "draft_json gives it");
    // The box: its composer opens again with them, kept with its channel's
    // draft as you leave it (then emptied and closed for the next chat).
    let conv = include_str!("../qml/Conversation.qml");
    assert!(conv.contains(
        "if (d.post && compose.post && !(keep && root.posting)) { compose.restorePost(d.post); root.posting = true }"
    ));
    let leave = conv
        .find("if (draftChat) composeSend.keepOptions(draftChat, root.composeState())")
        .unwrap();
    let reset = conv[leave..].find("compose.resetPost(); root.posting = false");
    assert!(reset.is_some_and(|i| i < 600), "{reset:?}");
    assert!(conv.contains("scheduleAt: compose.scheduleAt, post: post }))"));
    assert!(conv.contains("postKept: root.postKept(),"));
}

/// TASK-1024: each of a new post's fields (every property the box's
/// postFields reads) restarts the draft's save, as the text, quote,
/// delivery option and schedule do, and so does opening or closing the post
/// composer: changed alone before a quit, they were lost (Codex on #901).
#[test]
fn a_posts_fields_changed_alone_are_saved_before_a_quit() {
    let box_src = include_str!("../qml/ComposeBox.qml");
    let at = box_src.find("    function postFields() {").unwrap();
    let body = &box_src[at..at + box_src[at..].find("\n    }").unwrap()];
    let conv = include_str!("../qml/Conversation.qml");
    let fields = [
        "subject",
        "headline",
        "announcement",
        "bannerTheme",
        "bannerImage",
        "replyPermission",
        "crossPost",
        "crossChannels",
    ];
    for f in fields {
        assert!(body.contains(f), "postFields no longer reads {f}");
        let mut on = String::from("on");
        on.push_str(&f[..1].to_uppercase());
        on.push_str(&f[1..]);
        on.push_str("Changed: draftSave.restart()");
        assert!(conv.contains(&on), "{on}");
    }
    // (postFields reads nothing else of the box's that a change could miss:
    // its sizes go with its picture.)
    for word in body
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty() && w.chars().next().is_some_and(char::is_lowercase))
    {
        assert!(
            fields.contains(&word)
                || [
                    "function",
                    "postFields",
                    "return",
                    "stringify",
                    "subject",
                    "title",
                    "theme",
                    "image",
                    "imageWidth",
                    "imageHeight",
                    "replace",
                    "file",
                    "bannerImageW",
                    "bannerImageH",
                ]
                .contains(&word),
            "postFields reads {word}: does a change of it restart the save?"
        );
    }
    assert!(conv.contains("onPostingChanged: {\n        draftSave.restart()"));
}

/// before, it was lost.
#[test]
fn a_message_that_couldnt_be_scheduled_comes_back_whole() {
    use super::super::chat::{back_draft, returned_draft};
    let quote = teams_cli::api::messages::Quote {
        message_id: "1797900000001".into(),
        sender_mri: "8:orgid:00000000-0000-0000-0000-0000000009a1".into(),
        sender_name: "OST Test 2".into(),
        preview: "the plan".into(),
    };
    let picture = json!({ "src": "file:///tmp/pasted-sched.png", "kind": "pasted", "path": "/tmp/pasted-sched.png" });
    let at = 1_798_561_020_000_i64;
    // The box's RichText export (a chat's message or a thread's reply),
    // back through the importer with its code block (TASK-1020).
    let d = back_draft(
        "<p>see this</p><p><img src=\"file:///tmp/pasted-sched.png\" width=\"64\" height=\"48\"></p><pre class=\"language-rust\"><code>let x = 1;</code></pre>",
        json!([picture]),
        json!(quote),
        at,
        "urgent",
        None,
    );
    let draft = returned_draft(d, Draft::default());
    // (Its text with the code block's.)
    assert!(
        draft.text.starts_with("see this") && draft.text.contains("let x = 1;"),
        "{}",
        draft.text
    );
    assert!(!draft.qt_html && draft.html.contains("pasted-sched.png"));
    assert!(
        draft
            .html
            .contains("<pre class=\"language-rust\"><code>let x = 1;</code></pre>")
    );
    assert_eq!(draft.media, vec![picture.clone()]);
    assert_eq!(draft.quote, Some(quote.clone()));
    assert_eq!(draft.schedule_ms, at);
    assert_eq!(draft.importance, "urgent");
    // Plain text as sent, over a draft typed since: both kept, it first.
    let kept = Draft {
        text: "and more".into(),
        ..Default::default()
    };
    let plain = back_draft(
        &teams_cli::api::outbox::plain_html("hello <there>"),
        json!([]),
        json!(null),
        at,
        "",
        None,
    );
    let draft = returned_draft(plain, kept);
    assert!(
        draft.text.starts_with("hello") && draft.text.ends_with("\nand more"),
        "{}",
        draft.text
    );
    assert!(
        draft.html.contains("hello &lt;there&gt;") && draft.html.contains("and more"),
        "{}",
        draft.html
    );
    assert_eq!(draft.schedule_ms, at);
    assert_eq!(draft.quote, None);
}
