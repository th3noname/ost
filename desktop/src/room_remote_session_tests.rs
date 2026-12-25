// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The room's side of a remote session (TASK-0657.09): which sessions the
//! room takes and keeps, where a message goes, what a command comes to,
//! pairing, and what the paired remotes are told and where.

use super::*;
use serde_json::json;

const MEETING: &str = "19:meeting_m@thread.v2";
const BROADCAST: &str = "https://api.flightproxy.teams.microsoft.com/api/v2/ep/api.cc.skype.com/cc/v1/sessions/s1/broadcast";

fn pushed(thread: &str, controller: &str) -> rr::IncomingSession {
    rr::IncomingSession {
        controller_endpoint: controller.into(),
        thread_id: thread.into(),
        chain_id: "chain-1".into(),
        ..Default::default()
    }
}

fn command_msg(name: &str, from: &str, chain: &str) -> Message {
    Message {
        registration_id: from.into(),
        command: name.into(),
        debug_content: bt::DebugContent {
            chain_id: chain.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// A room with session `s1` taken for the meeting, from controller `ctrl`.
fn room_with_session() -> RoomSide {
    let mut r = RoomSide::default();
    assert!(r.add_session("s1".into(), &pushed(MEETING, "ctrl")));
    r
}

#[test]
fn the_room_takes_sessions_only_for_the_meeting_its_connected_in() {
    assert!(in_that_meeting("connected", MEETING, MEETING));
    // Connecting again, another meeting, or no meeting: not taken.
    assert!(!in_that_meeting("connecting", MEETING, MEETING));
    assert!(!in_that_meeting("connected", "19:other@thread.v2", MEETING));
    assert!(!in_that_meeting("connected", "", ""));
}

#[test]
fn a_taken_session_is_the_controllers_for_its_meeting() {
    let mut r = RoomSide::default();
    // Another meeting's wrong salts are forgotten as a session comes.
    r.meeting_bad_salts.insert("19:old@thread.v2".into(), 2);
    assert!(r.add_session("s1".into(), &pushed(MEETING, "ctrl")));
    assert!(r.meeting_bad_salts.is_empty());
    let s = &r.sessions["s1"];
    assert_eq!(
        (s.controller.as_str(), s.chain.as_str(), s.thread.as_str()),
        ("ctrl", "chain-1", MEETING)
    );
    assert!(!s.paired && s.url.is_empty());

    // Once the meeting's sessions have spent its wrong salts, it takes
    // no more (and keeps that meeting's count).
    r.meeting_bad_salts
        .insert(MEETING.into(), MAX_MEETING_BAD_SALTS);
    assert!(!r.add_session("s2".into(), &pushed(MEETING, "ctrl")));
    assert!(!r.sessions.contains_key("s2"));
    assert_eq!(r.meeting_bad_salts[MEETING], MAX_MEETING_BAD_SALTS);
}

#[test]
fn an_accepted_session_talks_on_its_broadcast_link_and_a_refused_one_is_dropped() {
    let mut r = room_with_session();
    let reply = json!({ "sessionAcceptanceResponse": { "links": { "broadcast": BROADCAST, "session": "x" } } });
    r.accepted("s1", Ok((200, reply.to_string())));
    assert_eq!(r.sessions["s1"].url, BROADCAST);
    // Taken, but with no links: kept, with nowhere to send yet.
    let mut r = room_with_session();
    r.accepted("s1", Ok((201, "{}".into())));
    assert!(r.sessions["s1"].url.is_empty());

    // Turned down, or the acceptance failed: the session is dropped.
    let mut r = room_with_session();
    r.accepted("s1", Ok((403, reply.to_string())));
    assert!(r.sessions.is_empty());
    let mut r = room_with_session();
    r.accepted("s1", Err(anyhow::anyhow!("timed out")));
    assert!(r.sessions.is_empty());
}

fn message(url: &str, body: serde_json::Value) -> String {
    json!({ "url": url, "body": body }).to_string()
}

const LINKS: &str = "https://pub-ent-uswe-01-t.trouter.teams.microsoft.com/v4/f/abc/bettertogether";

#[test]
fn messages_go_to_the_controller_the_ending_session_or_the_room() {
    let on = |path: &str| format!("{LINKS}{path}");
    let cmd = json!({ "registrationId": "ctrl", "command": "Mute" });

    // On our own session's links: ours as the controller.
    match route_message(
        &message(&on("/session/ours/receive"), cmd.clone()),
        "ours",
        "",
    ) {
        Routed::Controller(path, body) => {
            assert_eq!(path, "/session/ours/receive");
            assert_eq!(body, cmd);
        }
        other => panic!("{other:?}"),
    }
    // With no session, from the room we're paired with: ours too.
    let from_room = json!({ "registrationId": "room-ep", "command": "stateUpdate" });
    assert!(matches!(
        route_message(&message(&on("/command"), from_room.clone()), "", "room-ep"),
        Routed::Controller(..)
    ));
    // The same from anyone else is a command to the room.
    match route_message(&message(&on("/command"), from_room), "", "other-ep") {
        Routed::Room(session, m) => {
            assert_eq!(session, None);
            assert_eq!(m.registration_id, "room-ep");
        }
        other => panic!("{other:?}"),
    }

    // A room session's end; an end naming no session is nothing.
    match route_message(&message(&on("/session/s1/end"), json!({})), "ours", "") {
        Routed::End(id) => assert_eq!(id, "s1"),
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        route_message(&message(&on("/end"), json!({})), "", ""),
        Routed::Nothing
    ));

    // A command on a room session's link names that session.
    match route_message(&message(&on("/session/s1/receive"), cmd), "ours", "") {
        Routed::Room(session, m) => {
            assert_eq!(session.as_deref(), Some("s1"));
            assert_eq!(m.name(), "mute");
        }
        other => panic!("{other:?}"),
    }
    // Not a message at all.
    assert!(matches!(
        route_message(&message(&on("/session/s1/receive"), json!("text")), "", ""),
        Routed::Nothing
    ));
    assert!(matches!(route_message("not json", "", ""), Routed::Nothing));
}

#[test]
fn a_command_works_the_room_only_from_a_paired_session_in_its_meeting() {
    let mut r = room_with_session();
    // Not paired: a control is refused; pairing is taken up.
    let mute = command_msg("Mute", "ctrl", "");
    assert_eq!(
        r.command_gate("s1", &mute, "connected", MEETING),
        Gate::NotPaired
    );
    assert_eq!(
        r.command_gate("s1", &command_msg("PAIR", "ctrl", ""), "connected", MEETING),
        Gate::Pair
    );
    r.sessions.get_mut("s1").unwrap().paired = true;
    // Paired, while the room is in the meeting (or connecting again): the
    // control runs, by its lower-case name.
    assert_eq!(
        r.command_gate("s1", &mute, "connected", MEETING),
        Gate::Run("mute".into())
    );
    assert_eq!(
        r.command_gate("s1", &mute, "connecting", MEETING),
        Gate::Run("mute".into())
    );
    // A response to one of ours is nothing to do.
    assert_eq!(
        r.command_gate(
            "s1",
            &command_msg("response", "ctrl", ""),
            "connected",
            MEETING
        ),
        Gate::Response
    );
    // The command's chain becomes the session's.
    r.command_gate(
        "s1",
        &command_msg("Mute", "ctrl", "chain-2"),
        "connected",
        MEETING,
    );
    assert_eq!(r.sessions["s1"].chain, "chain-2");
    // Unpair: no longer paired, so controls are refused again.
    assert_eq!(
        r.command_gate(
            "s1",
            &command_msg("unpair", "ctrl", ""),
            "connected",
            MEETING
        ),
        Gate::Unpaired
    );
    assert!(!r.sessions["s1"].paired);
    assert_eq!(
        r.command_gate("s1", &mute, "connected", MEETING),
        Gate::NotPaired
    );

    // The room in another meeting, or out of the call: the session is
    // dropped and the command refused.
    r.sessions.get_mut("s1").unwrap().paired = true;
    assert_eq!(
        r.command_gate("s1", &mute, "connected", "19:other@thread.v2"),
        Gate::Refused
    );
    assert!(r.sessions.is_empty());
    let mut r = room_with_session();
    assert_eq!(r.command_gate("s1", &mute, "ended", MEETING), Gate::Refused);
    assert!(r.sessions.is_empty());
    // A session the room doesn't have: refused.
    assert_eq!(
        r.command_gate("gone", &mute, "connected", MEETING),
        Gate::Refused
    );
}

#[test]
fn pairing_takes_only_a_valid_salt_and_wrong_ones_use_up_the_tries() {
    let valid = |s: u32| s == 4242;
    let salt = |s: u64| json!({ "salt": [s] });
    let mut r = room_with_session();
    assert_eq!(r.pairing("s1", &salt(4242), valid), Ok(()));

    // A wrong salt is counted; the session's last try drops it.
    let mut r = room_with_session();
    r.sessions.get_mut("s1").unwrap().paired = true;
    for _ in 1..MAX_BAD_SALTS {
        assert_eq!(r.pairing("s1", &salt(1), valid), Err(false));
    }
    assert!(!r.sessions["s1"].paired, "a wrong salt unpairs");
    assert_eq!(r.pairing("s1", &salt(1), valid), Err(true));
    // No salt, or none that is one, is wrong too.
    let mut r = room_with_session();
    assert_eq!(r.pairing("s1", &json!({}), valid), Err(false));
    assert_eq!(r.pairing("s1", &salt(0), valid), Err(false));

    // Once the meeting's sessions have spent its wrong salts, even the
    // right one isn't taken.
    let mut r = room_with_session();
    r.meeting_bad_salts
        .insert(MEETING.into(), MAX_MEETING_BAD_SALTS);
    assert_eq!(r.pairing("s1", &salt(4242), valid), Err(true));
}

fn caps(camera: bool) -> Capabilities {
    Capabilities {
        mute: true,
        camera,
        captions: true,
        layouts: vec![layout::GALLERY.to_string()],
    }
}

#[test]
fn paired_remotes_are_told_what_changed_and_messages_go_on_each_sessions_link() {
    let mut r = room_with_session();
    assert!(r.add_session("s2".into(), &pushed(MEETING, "ctrl-2")));
    let state = RoomState::default();
    // Paired: the remote was told the room as it is.
    r.paired("s1", &state, &caps(true));
    assert!(r.sessions["s1"].paired && !r.sessions["s2"].paired);
    assert_eq!(r.paired_ids(), vec!["s1".to_string()]);
    assert_eq!(r.changes_to_tell(&state, &caps(true)), None);

    // The state changed: told to the paired sessions, then not again.
    let muted = RoomState {
        muted: true,
        ..Default::default()
    };
    assert_eq!(
        r.changes_to_tell(&muted, &caps(true)),
        Some((None, vec!["s1".to_string()]))
    );
    assert_eq!(r.changes_to_tell(&muted, &caps(true)), None);
    // A control the room lost: its capability update goes too.
    let (update, ids) = r.changes_to_tell(&muted, &caps(false)).unwrap();
    assert!(update.is_some());
    assert_eq!(ids, vec!["s1".to_string()]);

    // Messages are numbered across sessions, and go only where a session
    // has its link.
    r.sessions.get_mut("s1").unwrap().url = BROADCAST.into();
    let first = r.next_message("s1").unwrap();
    assert_eq!(first, (BROADCAST.to_string(), 1, "chain-1".to_string()));
    assert_eq!(r.next_message("s2"), None);
    assert_eq!(r.next_message("s1").unwrap().1, 3);
}
