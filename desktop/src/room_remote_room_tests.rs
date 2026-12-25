// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The room's side of a remote session against the engine's test server
//! (TASK-0657.09), with a stand-in room ([`RoomCall`]): which pushed
//! sessions the room accepts and what it posts, what a session's commands
//! come to and what the room answers, pairing, what the paired remotes are
//! told, and the sessions dropped when the room leaves their meeting.

use super::*;
use serde_json::json;
use teams_cli::test_support::{ME_OID, MockServer, Request};

const MEETING: &str = "19:meeting_m@thread.v2";
const OTHER: &str = "19:meeting_other@thread.v2";
const ACCEPT: &str =
    "https://api.flightproxy.teams.microsoft.com/api/v2/ep/x/incomingSession/rs-1/accept";
const BROADCAST: &str =
    "https://api.flightproxy.teams.microsoft.com/api/v2/ep/x/sessions/rs-1/broadcast";
const BROADCAST_2: &str =
    "https://api.flightproxy.teams.microsoft.com/api/v2/ep/x/sessions/rs-2/broadcast";
const SURL: &str = "https://trouter.test/surl/";
const SALT: u32 = 4242;

/// A room in a call, as its side sees it.
struct FakeRoom {
    side: Mutex<RoomSide>,
    room: bool,
    call: Mutex<Option<(String, String)>>,
    now: Mutex<Option<(RoomState, Capabilities, String)>>,
    acts: Mutex<Vec<RoomAct>>,
}

impl FakeRoom {
    /// A room connected in [`MEETING`], unmuted, camera and captions off,
    /// with every control.
    fn in_meeting() -> Self {
        Self {
            side: Mutex::new(RoomSide::default()),
            room: true,
            call: Mutex::new(Some(("connected".into(), MEETING.into()))),
            now: Mutex::new(Some((
                RoomState {
                    layout: layout::GALLERY.into(),
                    ..Default::default()
                },
                Capabilities {
                    mute: true,
                    camera: true,
                    captions: true,
                    layouts: vec![layout::GALLERY.into()],
                },
                "connected".into(),
            ))),
            acts: Mutex::new(Vec::new()),
        }
    }

    fn set_call(&self, state: &str, thread: &str) {
        *self.call.lock().unwrap() = Some((state.into(), thread.into()));
    }

    fn state(&self, f: impl FnOnce(&mut RoomState)) {
        if let Some((s, _, _)) = self.now.lock().unwrap().as_mut() {
            f(s);
        }
    }

    fn acts(&self) -> Vec<RoomAct> {
        std::mem::take(&mut *self.acts.lock().unwrap())
    }

    /// Session `id` from `controller`, its messages going to `url`.
    fn with_session(&self, id: &str, controller: &str, url: &str, paired: bool) {
        self.side().sessions.insert(
            id.into(),
            RoomSession {
                controller: controller.into(),
                url: url.into(),
                chain: "chain-1".into(),
                thread: MEETING.into(),
                paired,
                ..Default::default()
            },
        );
    }
}

impl RoomCall for FakeRoom {
    fn side(&self) -> std::sync::MutexGuard<'_, RoomSide> {
        self.side.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn is_room(&self) -> bool {
        self.room
    }

    fn salt_valid(&self, token: u32) -> bool {
        token == SALT
    }

    async fn call(&self) -> Option<(String, String)> {
        self.call.lock().unwrap().clone()
    }

    async fn now(&self) -> Option<(RoomState, Capabilities, String)> {
        self.now.lock().unwrap().clone()
    }

    async fn act(&self, act: RoomAct) {
        self.acts.lock().unwrap().push(act);
    }
}

/// The posts to `url`, as JSON.
fn posts(server: &MockServer, url: &str) -> Vec<serde_json::Value> {
    server
        .requests_to(url)
        .iter()
        .filter(|r| r.method == "POST")
        .map(Request::json)
        .collect()
}

/// Requests to the service's session links (anything the room sent).
fn sent(server: &MockServer) -> usize {
    server
        .requests_to("https://api.flightproxy.teams.microsoft.com/")
        .len()
}

/// A test server with the user signed in and this thread's Trouter
/// endpoint; the room's broadcast links answer 200.
fn server() -> (MockServer, teams_cli::api::client::TeamsClient) {
    let server = MockServer::start();
    let client = server.sign_in();
    teams_cli::trouter::test_endpoint::set(Some((SURL.into(), "epid-1".into())));
    server.json("POST", BROADCAST, 200, json!({}));
    server.json("POST", BROADCAST_2, 200, json!({}));
    (server, client)
}

fn pushed(thread: &str, accept: &str) -> rr::IncomingSession {
    rr::IncomingSession {
        accept: accept.into(),
        controller_endpoint: "ctrl".into(),
        thread_id: thread.into(),
        chain_id: "chain-1".into(),
        command: "sessionStart".into(),
        ..Default::default()
    }
}

fn command_msg(name: &str, from: &str, details: serde_json::Value) -> Message {
    Message {
        registration_id: from.into(),
        command: name.into(),
        command_details: details.to_string(),
        debug_content: bt::DebugContent {
            chain_id: "chain-2".into(),
            cause_id: format!("cause-{name}"),
        },
        ..Default::default()
    }
}

/// A session pushed for the meeting the room is connected in is accepted
/// with our links, and talks on the broadcast link the acceptance names.
#[tokio::test]
async fn a_session_for_the_rooms_meeting_is_accepted_on_our_links() {
    let (server, _c) = server();
    server.json(
        "POST",
        ACCEPT,
        200,
        json!({"sessionAcceptanceResponse": {"links": {"broadcast": BROADCAST, "session": "x"}}}),
    );
    let room = FakeRoom::in_meeting();
    on_incoming_session(&room, pushed(MEETING, ACCEPT)).await;

    let p = posts(&server, ACCEPT);
    assert_eq!(p.len(), 1, "one acceptance");
    let links = &p[0]["sessionAcceptance"]["links"];
    assert_eq!(links["receive"], rr::session_link(SURL, "rs-1", "receive"));
    assert_eq!(links["end"], rr::session_link(SURL, "rs-1", "end"));
    assert_eq!(p[0]["debugContent"]["chainId"], "chain-1");
    assert_eq!(
        p[0]["registrationId"],
        teams_cli::trouter::registrar::calling_registration_id()
    );
    let side = room.side();
    let s = &side.sessions["rs-1"];
    assert_eq!(
        (s.url.as_str(), s.controller.as_str(), s.thread.as_str()),
        (BROADCAST, "ctrl", MEETING)
    );
    assert!(!s.paired);
}

/// A session the room turns down at the service, or whose acceptance
/// fails, is not kept.
#[tokio::test]
async fn a_session_whose_acceptance_is_turned_down_is_dropped() {
    let (server, _c) = server();
    server.json("POST", ACCEPT, 403, json!({}));
    let room = FakeRoom::in_meeting();
    on_incoming_session(&room, pushed(MEETING, ACCEPT)).await;
    assert_eq!(posts(&server, ACCEPT).len(), 1, "it was asked");
    assert!(room.side().sessions.is_empty());
}

/// No session is accepted, and nothing posted: not a room, no call, the
/// room in another meeting or only connecting, no Trouter endpoint, an
/// accept link without a session id, or the meeting's pairing closed.
#[tokio::test]
async fn sessions_the_room_doesnt_take_are_never_accepted() {
    let (server, _c) = server();
    server.json("POST", ACCEPT, 200, json!({}));
    let not_room = FakeRoom {
        room: false,
        ..FakeRoom::in_meeting()
    };
    on_incoming_session(&not_room, pushed(MEETING, ACCEPT)).await;
    let no_call = FakeRoom::in_meeting();
    *no_call.call.lock().unwrap() = None;
    on_incoming_session(&no_call, pushed(MEETING, ACCEPT)).await;
    let elsewhere = FakeRoom::in_meeting();
    on_incoming_session(&elsewhere, pushed(OTHER, ACCEPT)).await;
    elsewhere.set_call("connecting", MEETING);
    on_incoming_session(&elsewhere, pushed(MEETING, ACCEPT)).await;
    let no_id = FakeRoom::in_meeting();
    on_incoming_session(
        &no_id,
        pushed(
            MEETING,
            "https://api.flightproxy.teams.microsoft.com/api/v2/ep/x/accept",
        ),
    )
    .await;
    let closed = FakeRoom::in_meeting();
    closed
        .side()
        .meeting_bad_salts
        .insert(MEETING.into(), MAX_MEETING_BAD_SALTS);
    on_incoming_session(&closed, pushed(MEETING, ACCEPT)).await;
    assert_eq!(sent(&server), 0, "nothing accepted");
    for r in [&not_room, &no_call, &elsewhere, &no_id, &closed] {
        assert!(r.side().sessions.is_empty());
    }

    // Without a Trouter endpoint either.
    teams_cli::trouter::test_endpoint::set(None);
    let room = FakeRoom::in_meeting();
    on_incoming_session(&room, pushed(MEETING, ACCEPT)).await;
    assert_eq!(sent(&server), 0);
    assert!(room.side().sessions.is_empty());
}

/// The answer to a command on `url` (the last post there): its command,
/// and its details.
fn answer(server: &MockServer, url: &str) -> (String, serde_json::Value) {
    let p = posts(server, url);
    let last = p.last().expect("an answer");
    (
        last["command"].as_str().unwrap_or_default().to_string(),
        last["commandDetails"].clone(),
    )
}

/// Pairing with one of the room's salts: the remote gets the room's name,
/// controls and state; a wrong salt is refused, and the session dropped
/// once its tries are spent. An unpaired session's controls are refused.
#[tokio::test]
async fn a_remote_pairs_with_the_rooms_salt_only() {
    let (server, _c) = server();
    let room = FakeRoom::in_meeting();
    room.with_session("rs-1", "ctrl", BROADCAST, false);

    // Not paired yet: a control is refused, and nothing is done.
    room_command(
        &room,
        Some("rs-1".into()),
        command_msg("mute", "ctrl", json!({})),
    )
    .await;
    let (name, d) = answer(&server, BROADCAST);
    assert_eq!(name, command::RESPONSE);
    assert_eq!(d["errorCode"], bt::ERROR_NOT_PAIRED);
    assert_eq!(d["statusCode"], bt::STATUS_ERROR);
    assert_eq!(d["requestCauseId"], "cause-mute");
    assert!(room.acts().is_empty());

    // A wrong salt: refused, and the session stays until its tries are spent.
    for n in 1..=MAX_BAD_SALTS {
        room_command(
            &room,
            Some("rs-1".into()),
            command_msg("pair", "ctrl", json!({"salt": [SALT + 1]})),
        )
        .await;
        let (_, d) = answer(&server, BROADCAST);
        assert_eq!(d["errorCode"], "INVALID_SALT");
        assert_eq!(
            room.side().sessions.contains_key("rs-1"),
            n < MAX_BAD_SALTS,
            "after {n} wrong salts"
        );
    }

    room.with_session("rs-2", "ctrl2", BROADCAST_2, false);
    room_command(
        &room,
        Some("rs-2".into()),
        command_msg("pair", "ctrl2", json!({"salt": [SALT]})),
    )
    .await;
    let (_, d) = answer(&server, BROADCAST_2);
    assert_eq!(d["statusCode"], bt::STATUS_OK);
    assert_eq!(d["accepted"], true);
    assert_eq!(d["roomEndpointInfo"]["userObjectId"], ME_OID);
    assert_eq!(d["roomEndpointInfo"]["userDisplayName"], "Test User");
    assert_eq!(d["roomEndpointInfo"]["deviceName"], hostname());
    assert_eq!(d["initialState"]["toggleMute"], false);
    assert_eq!(
        d["supportedCapabilities"]["stageLayoutControls"],
        json!([layout::GALLERY])
    );
    let side = room.side();
    assert!(side.sessions["rs-2"].paired);
    assert_eq!(
        side.sessions["rs-2"].chain, "chain-2",
        "the command's chain"
    );
    assert!(side.told_state.is_some() && side.told_caps.is_some());
}

/// A paired remote's controls work the room's (and are answered), the
/// ones the room can't do are refused with Teams Rooms' codes, and
/// leaving unpairs every remote first.
#[tokio::test]
async fn a_paired_remote_works_the_rooms_controls() {
    let (server, _c) = server();
    let room = FakeRoom::in_meeting();
    room.with_session("rs-1", "ctrl", BROADCAST, true);
    room.with_session("rs-2", "ctrl2", BROADCAST_2, true);
    let run = |name: &'static str| {
        room_command(
            &room,
            Some("rs-1".into()),
            command_msg(name, "ctrl", json!({})),
        )
    };

    run("mute").await;
    assert_eq!(room.acts(), [RoomAct::Mute(true)]);
    assert_eq!(answer(&server, BROADCAST).1["statusCode"], bt::STATUS_OK);

    room.state(|s| s.muted = true);
    run("mute").await;
    assert!(room.acts().is_empty(), "already muted");
    assert_eq!(
        answer(&server, BROADCAST).1["errorCode"],
        "STATE_ALREADY_SET"
    );

    run("cameraOn").await;
    run("captionsOn").await;
    run("volumeDown").await;
    run(layout::GALLERY).await;
    assert_eq!(
        room.acts(),
        [
            RoomAct::ToggleCamera,
            RoomAct::Captions(true),
            RoomAct::Volume(false),
            RoomAct::Layout("gallery"),
        ]
    );

    // Not while sharing: refused.
    run(layout::CONTENT).await;
    assert!(room.acts().is_empty());
    assert_eq!(
        answer(&server, BROADCAST).1["errorCode"],
        "ACTION_NOT_ALLOWED"
    );

    // No room to ask: the command fails.
    let now = room.now.lock().unwrap().take();
    run("unmute").await;
    assert_eq!(
        answer(&server, BROADCAST).1["errorCode"],
        "OPERATION_FAILED"
    );
    *room.now.lock().unwrap() = now;

    // Leaving: every paired remote is told to unpair, then the room leaves.
    let before_2 = posts(&server, BROADCAST_2).len();
    run("leaveMeeting").await;
    assert_eq!(room.acts(), [RoomAct::Leave]);
    let to_2 = posts(&server, BROADCAST_2);
    assert_eq!(to_2.len(), before_2 + 1);
    assert_eq!(to_2[before_2]["command"], command::UNPAIR);
    let to_1 = posts(&server, BROADCAST);
    let n = to_1.len();
    assert_eq!(to_1[n - 2]["command"], command::UNPAIR);
    assert_eq!(to_1[n - 1]["command"], command::RESPONSE);
    assert!(room.side().paired_ids().is_empty());

    // Unpaired by the remote: answered, and its controls refused again.
    room.side().sessions.get_mut("rs-1").unwrap().paired = true;
    run("unpair").await;
    assert_eq!(answer(&server, BROADCAST).1["statusCode"], bt::STATUS_OK);
    assert!(!room.side().sessions["rs-1"].paired);
}

/// Commands that aren't a session's, a response, or come after the room
/// left the session's meeting do nothing; the latter ends the session.
#[tokio::test]
async fn commands_outside_a_live_session_do_nothing() {
    let (server, _c) = server();
    let room = FakeRoom::in_meeting();
    room.with_session("rs-1", "ctrl", BROADCAST, true);

    // Another controller on the session's link, and no session at all.
    room_command(
        &room,
        Some("rs-1".into()),
        command_msg("mute", "ctrl2", json!({})),
    )
    .await;
    room_command(&room, None, command_msg("mute", "nobody", json!({}))).await;
    // A response to one of ours.
    room_command(
        &room,
        Some("rs-1".into()),
        command_msg("response", "ctrl", json!({})),
    )
    .await;
    // The room's call is gone.
    *room.call.lock().unwrap() = None;
    room_command(
        &room,
        Some("rs-1".into()),
        command_msg("mute", "ctrl", json!({})),
    )
    .await;
    assert_eq!(sent(&server), 0);
    assert!(room.acts().is_empty());
    assert!(room.side().sessions.contains_key("rs-1"));

    // In another meeting now: refused, and the session ends.
    room.set_call("connected", OTHER);
    room_command(
        &room,
        Some("rs-1".into()),
        command_msg("mute", "ctrl", json!({})),
    )
    .await;
    assert_eq!(sent(&server), 0);
    assert!(room.acts().is_empty());
    assert!(room.side().sessions.is_empty());
}

/// Messages reach the room's commands only in room mode, and a session's
/// end drops it.
#[tokio::test]
async fn messages_reach_the_room_only_in_room_mode() {
    let (server, _c) = server();
    let link = |id: &str, what: &str| {
        json!({
            "url": format!("https://trouter.test/surl/bettertogether/session/{id}/{what}"),
            "body": {"registrationId": "ctrl", "command": "mute", "commandDetails": "{}",
                     "debugContent": {"causeId": "c1", "chainId": "chain-1"}},
        })
        .to_string()
    };
    let not_room = FakeRoom {
        room: false,
        ..FakeRoom::in_meeting()
    };
    not_room.with_session("rs-1", "ctrl", BROADCAST, true);
    on_message(&not_room, link("rs-1", "receive")).await;
    assert!(not_room.acts().is_empty());
    assert_eq!(sent(&server), 0);

    let room = FakeRoom::in_meeting();
    room.with_session("rs-1", "ctrl", BROADCAST, true);
    on_message(&room, link("rs-1", "receive")).await;
    assert_eq!(room.acts(), [RoomAct::Mute(true)]);
    on_message(&room, link("rs-1", "end")).await;
    assert!(room.side().sessions.is_empty());
}

/// The paired remotes are told what changed (the capabilities first), only
/// when something did; unpaired ones and sessions without a link aren't.
#[tokio::test]
async fn the_paired_remotes_are_told_what_changed() {
    let (server, _c) = server();
    let room = FakeRoom::in_meeting();
    room.with_session("rs-1", "ctrl", BROADCAST, true);
    room.with_session("rs-2", "ctrl2", BROADCAST_2, false);
    room.with_session("rs-3", "ctrl3", "", true);
    {
        let (state, caps, _) = room.now.lock().unwrap().clone().unwrap();
        room.side().paired("rs-1", &state, &caps);
    }

    tell_changes(&room).await;
    assert_eq!(sent(&server), 0, "nothing changed");

    room.state(|s| s.camera = true);
    tell_changes(&room).await;
    let p = posts(&server, BROADCAST);
    assert_eq!(p.len(), 1);
    assert_eq!(p[0]["command"], command::STATE_UPDATE);
    assert_eq!(p[0]["commandDetails"]["toggleCamera"], true);

    if let Some((_, caps, _)) = room.now.lock().unwrap().as_mut() {
        caps.camera = false;
    }
    tell_changes(&room).await;
    let p = posts(&server, BROADCAST);
    assert_eq!(p.len(), 3);
    assert_eq!(p[1]["command"], command::CAPABILITY_UPDATE);
    assert_eq!(p[2]["command"], command::STATE_UPDATE);
    assert!(posts(&server, BROADCAST_2).is_empty(), "not paired");

    // No room to ask: nothing.
    room.now.lock().unwrap().take();
    tell_changes(&room).await;
    assert_eq!(posts(&server, BROADCAST).len(), 3);
}

/// A message to a session that the service turns down or can't take is
/// not sent; one with no link isn't tried.
#[tokio::test]
async fn a_message_the_service_refuses_is_not_sent() {
    let (server, _c) = server();
    let refused = "https://api.flightproxy.teams.microsoft.com/api/v2/ep/x/sessions/rs-9/broadcast";
    server.json("POST", refused, 404, json!({}));
    let room = FakeRoom::in_meeting();
    room.with_session("rs-9", "ctrl", refused, true);
    room.with_session("rs-0", "ctrl", "", true);
    room.with_session(
        "rs-x",
        "ctrl",
        "https://not-a-service.example.test/broadcast",
        true,
    );
    assert!(!send(&room, "rs-9", command::STATE_UPDATE, json!({})).await);
    assert_eq!(posts(&server, refused).len(), 1, "tried once");
    assert!(!send(&room, "rs-0", command::STATE_UPDATE, json!({})).await);
    assert!(!send(&room, "rs-x", command::STATE_UPDATE, json!({})).await);
    assert!(!send(&room, "unknown", command::STATE_UPDATE, json!({})).await);
    assert_eq!(posts(&server, refused).len(), 1);
}

/// When the room leaves a meeting, that meeting's sessions end and what
/// their remotes were told is forgotten; while it stays, they're kept.
#[tokio::test]
async fn the_rooms_sessions_end_with_its_meeting() {
    let room = FakeRoom::in_meeting();
    room.with_session("rs-1", "ctrl", BROADCAST, true);
    {
        let (state, caps, _) = room.now.lock().unwrap().clone().unwrap();
        room.side().paired("rs-1", &state, &caps);
    }
    prune_sessions(&room).await;
    assert!(room.side().sessions.contains_key("rs-1"));
    assert!(room.side().told_state.is_some());

    *room.call.lock().unwrap() = None;
    prune_sessions(&room).await;
    assert!(
        room.side().sessions.contains_key("rs-1"),
        "no call read: kept"
    );

    room.set_call("disconnected", "");
    prune_sessions(&room).await;
    let side = room.side();
    assert!(side.sessions.is_empty());
    assert!(side.told_state.is_none() && side.told_caps.is_none());
}
