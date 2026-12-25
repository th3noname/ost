// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The room's answers to a remote's commands (Teams Rooms' command
//! classes' checks), the layouts it offers, and which session a command
//! belongs to.

use super::*;

fn caps(layouts: &[&str]) -> Capabilities {
    Capabilities {
        mute: true,
        camera: true,
        captions: true,
        layouts: layouts.iter().map(|l| l.to_string()).collect(),
    }
}

fn act(name: &str, state: &RoomState, caps: &Capabilities) -> Result<RoomAct, &'static str> {
    room_command_act(name, state, caps, "connected").map_err(|(code, _)| code)
}

/// Each control changes what isn't so already.
#[test]
fn controls_change_what_isnt_so() {
    let off = RoomState::default();
    let on = RoomState {
        muted: true,
        camera: true,
        captions: true,
        layout: String::new(),
    };
    let c = caps(&[]);
    assert_eq!(act("mute", &off, &c), Ok(RoomAct::Mute(true)));
    assert_eq!(act("unmute", &on, &c), Ok(RoomAct::Mute(false)));
    assert_eq!(act("mute", &on, &c), Err("STATE_ALREADY_SET"));
    assert_eq!(act("unmute", &off, &c), Err("STATE_ALREADY_SET"));
    assert_eq!(act("cameraon", &off, &c), Ok(RoomAct::ToggleCamera));
    assert_eq!(act("cameraoff", &on, &c), Ok(RoomAct::ToggleCamera));
    assert_eq!(act("cameraon", &on, &c), Err("STATE_ALREADY_SET"));
    assert_eq!(act("captionson", &off, &c), Ok(RoomAct::Captions(true)));
    assert_eq!(act("captionsoff", &on, &c), Ok(RoomAct::Captions(false)));
    assert_eq!(act("captionsoff", &off, &c), Err("STATE_ALREADY_SET"));
    // Volume and leave always work.
    assert_eq!(act("volumeup", &off, &c), Ok(RoomAct::Volume(true)));
    assert_eq!(act("volumedown", &off, &c), Ok(RoomAct::Volume(false)));
    assert_eq!(act("leavemeeting", &off, &c), Ok(RoomAct::Leave));
    // Names arrive lower-cased (Message::name); the camel case doesn't match.
    assert_eq!(act("cameraOn", &off, &c), Err("INVALID_COMMAND_REQUEST"));
    assert_eq!(act("dance", &off, &c), Err("INVALID_COMMAND_REQUEST"));
}

/// A control the room doesn't offer is refused with its name.
#[test]
fn controls_the_room_lacks_are_refused() {
    let none = Capabilities::default();
    let off = RoomState::default();
    for name in ["mute", "cameraon", "captionson"] {
        let e = room_command_act(name, &off, &none, "connected").unwrap_err();
        assert_eq!(e.0, "ACTION_NOT_ALLOWED");
        assert_eq!(
            e.1,
            format!("Action is disabled for current command={name}.")
        );
    }
    let e = room_command_act("mute", &off, &none, "connecting").unwrap_err();
    assert_eq!(
        e,
        ("NO_ACTIVE_CALL", "No active call going on.".to_string())
    );
    let e = room_command_act("x", &off, &none, "connected").unwrap_err();
    assert_eq!(
        e.1,
        "Received unexpected command subtype on this command: x"
    );
}

/// The gallery is always there; the content layouts only while sharing,
/// and Content focuses the window.
#[test]
fn layouts_follow_sharing() {
    let off = RoomState::default();
    let gallery = caps(&[layout::GALLERY]);
    assert_eq!(
        act(
            &layout::GALLERY.to_ascii_lowercase(),
            &off,
            &Capabilities::default()
        ),
        Ok(RoomAct::Layout("gallery"))
    );
    assert_eq!(
        act(&layout::CONTENT.to_ascii_lowercase(), &off, &gallery),
        Err("ACTION_NOT_ALLOWED")
    );
    let (layouts, shown) = room_layouts(true, "focus");
    assert_eq!(
        layouts,
        [
            layout::GALLERY,
            layout::CONTENT,
            layout::CONTENT_AND_GALLERY
        ]
    );
    assert_eq!(shown, layout::CONTENT);
    let sharing = Capabilities {
        layouts,
        ..Capabilities::default()
    };
    assert_eq!(
        act(&layout::CONTENT.to_ascii_lowercase(), &off, &sharing),
        Ok(RoomAct::Layout("focus"))
    );
    assert_eq!(
        act(
            &layout::CONTENT_AND_GALLERY.to_ascii_lowercase(),
            &off,
            &sharing
        ),
        Ok(RoomAct::Layout("gallery"))
    );
    assert_eq!(room_layouts(true, "gallery").1, layout::CONTENT_AND_GALLERY);
    let (layouts, shown) = room_layouts(false, "focus");
    assert_eq!(layouts, [layout::GALLERY]);
    assert_eq!(shown, layout::GALLERY);
}

/// A command belongs to the session whose link it came to (from that
/// session's controller only), else to its sender's session; none
/// otherwise.
#[test]
fn commands_find_their_session() {
    let (a, b) = ("rr-test-session-a", "rr-test-session-b");
    let mut r = RoomSide::default();
    r.sessions.insert(
        a.into(),
        RoomSession {
            controller: "ep-a".into(),
            ..Default::default()
        },
    );
    r.sessions.insert(
        b.into(),
        RoomSession {
            controller: "ep-b".into(),
            ..Default::default()
        },
    );
    let from = |ep: &str| Message {
        registration_id: ep.into(),
        ..Default::default()
    };
    assert_eq!(
        session_of(&r, Some(a.into()), &from("ep-a")).as_deref(),
        Some(a)
    );
    // Another controller's link: refused, not taken as theirs.
    assert_eq!(session_of(&r, Some(a.into()), &from("ep-b")), None);
    assert_eq!(session_of(&r, Some(a.into()), &from("ep-zzz")), None);
    assert_eq!(session_of(&r, None, &from("ep-b")).as_deref(), Some(b));
    assert_eq!(
        session_of(&r, Some("unknown".into()), &from("ep-a")).as_deref(),
        Some(a)
    );
    assert_eq!(session_of(&r, None, &from("ep-zzz")), None);
}

#[test]
fn the_rooms_name_is_its_host_name() {
    let want = std::fs::read_to_string("/etc/hostname")
        .map(|h| h.trim().to_string())
        .unwrap_or_default();
    assert_eq!(hostname(), want);
    assert!(!hostname().ends_with('\n'));
}
