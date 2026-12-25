// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! More of remote control's protocol and keys:
//! - a Qt key event as the Windows virtual-key code Teams' viewer sends
//!   (`keys::vk_from_qt`), for keys without a native scan code (a remote
//!   viewer, or a Wayland compositor that gives none): Qt's key codes map
//!   to Windows' VK_ codes, shifted punctuation to its unshifted key's
//!   code (as Windows' OEM keys do), and anything else is dropped;
//! - the session's less common turns: a request withdrawn or refused, a
//!   sharer that can't be controlled or is busy, control moving from one
//!   person to another, and a viewer leaving mid-request or in control.

use super::keys::{evdev_from_vk, vk_from_evdev, vk_from_qt};
use super::*;

/// Qt's named keys (`Qt::Key_*`) as Windows' VK_ codes.
#[test]
fn named_keys_map_to_windows_virtual_keys() {
    for (qt, vk, name) in [
        (0x0100_0000, 0x1b, "Escape"),
        (0x0100_0001, 0x09, "Tab"),
        (0x0100_0002, 0x09, "Backtab"),
        (0x0100_0003, 0x08, "Backspace"),
        (0x0100_0004, 0x0d, "Return"),
        (0x0100_0005, 0x0d, "Enter"),
        (0x0100_0006, 0x2d, "Insert"),
        (0x0100_0007, 0x2e, "Delete"),
        (0x0100_0008, 0x13, "Pause"),
        (0x0100_0009, 0x2c, "Print"),
        (0x0100_0010, 0x24, "Home"),
        (0x0100_0011, 0x23, "End"),
        (0x0100_0012, 0x25, "Left"),
        (0x0100_0013, 0x26, "Up"),
        (0x0100_0014, 0x27, "Right"),
        (0x0100_0015, 0x28, "Down"),
        (0x0100_0016, 0x21, "PageUp"),
        (0x0100_0017, 0x22, "PageDown"),
        (0x0100_0020, 0x10, "Shift"),
        (0x0100_0021, 0x11, "Control"),
        (0x0100_0022, 0x5b, "Meta"),
        (0x0100_0023, 0x12, "Alt"),
        (0x0100_0024, 0x14, "CapsLock"),
        (0x0100_0025, 0x90, "NumLock"),
        (0x0100_0026, 0x91, "ScrollLock"),
        (0x0100_0055, 0x5d, "Menu"),
    ] {
        assert_eq!(vk_from_qt(qt, 0), Some(vk), "{name}");
    }
    // F1..F12 run on from VK_F1.
    for n in 0..12 {
        assert_eq!(
            vk_from_qt(0x0100_0030 + n, 0),
            Some(0x70 + n as u8),
            "F{}",
            n + 1
        );
    }
}

/// Letters (either case), digits and space are their own codes.
#[test]
fn letters_digits_and_space_keep_their_codes() {
    assert_eq!(vk_from_qt('A' as i32, 0), Some(0x41));
    assert_eq!(vk_from_qt('Z' as i32, 0), Some(0x5a));
    assert_eq!(vk_from_qt('q' as i32, 0), Some(0x51), "lower case: VK_Q");
    assert_eq!(vk_from_qt('0' as i32, 0), Some(0x30));
    assert_eq!(vk_from_qt('9' as i32, 0), Some(0x39));
    assert_eq!(vk_from_qt(' ' as i32, 0), Some(0x20));
}

/// Punctuation goes as the US key it's on, shifted or not: Windows' OEM
/// codes for the punctuation keys, the digit key for a shifted digit.
#[test]
fn punctuation_maps_to_its_keys_code() {
    for (keys, vk) in [
        (",<", 0xbc),
        ("-_", 0xbd),
        (".>", 0xbe),
        ("/?", 0xbf),
        (";:", 0xba),
        ("=+", 0xbb),
        ("[{", 0xdb),
        ("\\|", 0xdc),
        ("]}", 0xdd),
        ("`~", 0xc0),
        ("'\"", 0xde),
        ("!", 0x31),
        ("@", 0x32),
        ("#", 0x33),
        ("$", 0x34),
        ("%", 0x35),
        ("^", 0x36),
        ("&", 0x37),
        ("*", 0x38),
        ("(", 0x39),
        (")", 0x30),
    ] {
        for c in keys.chars() {
            assert_eq!(vk_from_qt(c as i32, 0), Some(vk), "{c:?}");
        }
    }
}

/// A key with a native scan code goes by its position (evdev + 8), unless
/// it's a letter, which goes by the letter the layout gives it.
#[test]
fn a_scan_code_names_the_keys_position() {
    // evdev 16 is the key QWERTY calls Q; on AZERTY Qt says it's 'A'.
    assert_eq!(vk_from_qt('A' as i32, 16 + 8), Some(0x41));
    // evdev 12 is the -_ key, whatever the layout prints on it.
    assert_eq!(vk_from_qt(0x00df /* ß */, 12 + 8), Some(0xbd));
    // A scan code no VK maps to falls back to Qt's key.
    assert_eq!(vk_from_qt(0x0100_0000, 240 + 8), Some(0x1b));
    // Too small to be evdev + 8: Qt's key.
    assert_eq!(vk_from_qt(0x0100_0012, 8), Some(0x25));
}

/// Keys Windows' viewer has no code for are dropped.
#[test]
fn unknown_keys_are_dropped() {
    for qt in [
        0x00e9, /* é */
        0x0100_0060,
        0x0100_00ff,
        0x0200_0000,
        -1,
        0x7f,
    ] {
        assert_eq!(vk_from_qt(qt, 0), None, "{qt:#x}");
    }
}

/// evdev and VK codes round-trip for every key Teams' viewer can send.
#[test]
fn evdev_and_virtual_keys_round_trip() {
    for vk in 0x01..=0xfeu8 {
        if let Some(code) = evdev_from_vk(vk) {
            let back = vk_from_evdev(code).expect("an evdev code from a VK maps back");
            assert_eq!(evdev_from_vk(back), Some(code), "{vk:#x}");
        }
    }
    assert_eq!(vk_from_evdev(0), None);
    assert_eq!(vk_from_evdev(-1), None);
}

const SHARER: u32 = 7;

fn msg(action: u8, reason: u8) -> Message {
    Message::new(action, reason)
}

/// A viewer watching SHARER whose handshake was answered (Take control
/// offered).
fn capable_viewer(now: Instant) -> Session {
    let mut v = Session::new();
    v.start_viewing(SHARER, now);
    let out = v.receive(SHARER, &msg(action::AVAILABLE_ACK, reason::NONE), now);
    assert!(out.contains(&Out::Capable {
        capable: true,
        denied_by_sharer: false
    }));
    v
}

/// The one message `out` sends, with its addressee.
fn sent(out: &[Out]) -> Vec<(u32, Message)> {
    out.iter()
        .filter_map(|o| match o {
            Out::Send { to, message } => Some((*to, message.clone())),
            _ => None,
        })
        .collect()
}

/// A request withdrawn by the viewer: the sharer is told with the
/// request's cause id, and the viewer can ask again.
#[test]
fn a_viewer_withdraws_its_request() {
    let now = Instant::now();
    let mut v = capable_viewer(now);
    assert!(v.cancel_request().is_empty(), "nothing to withdraw yet");
    let asked = v.request(now);
    let cause = sent(&asked)[0].1.cause_id.clone();
    assert!(cause.is_some());
    assert_eq!(v.state(), State::RequestSent);
    assert!(v.request(now).is_empty(), "one request at a time");

    let out = v.cancel_request();
    assert_eq!(
        out,
        vec![
            Out::Send {
                to: SHARER,
                message: msg(action::CANCEL_CONTROL_REQUEST, reason::VIEWER_CANCELLED)
                    .cause(cause.as_deref()),
            },
            Out::RequestFailed {
                reason: reason::VIEWER_CANCELLED
            },
        ]
    );
    assert_eq!(v.state(), State::None);
    assert!(v.cancel_request().is_empty());
    // A refusal for the withdrawn request changes nothing.
    assert!(
        v.receive(
            SHARER,
            &msg(action::REJECT_REQUEST, reason::SHARER_DENIED),
            now
        )
        .is_empty()
    );
    assert_eq!(sent(&v.request(now))[0].1.action, action::CONTROL_REQUEST);
}

/// Leaving the share mid-request withdraws it; leaving while in control
/// tells the sharer (no Ack awaited); either way Take control goes.
#[test]
fn a_viewer_leaving_withdraws_or_ends_control() {
    let now = Instant::now();
    let mut v = capable_viewer(now);
    v.request(now);
    let out = v.stop_viewing();
    assert_eq!(sent(&out)[0].0, SHARER);
    assert_eq!(sent(&out)[0].1.action, action::CANCEL_CONTROL_REQUEST);
    assert!(out.contains(&Out::RequestFailed {
        reason: reason::VIEWER_CANCELLED
    }));
    assert!(out.contains(&Out::Capable {
        capable: false,
        denied_by_sharer: false
    }));
    assert_eq!(v.role(), Role::None);
    assert!(v.stop_viewing().is_empty(), "already gone");

    let mut v = capable_viewer(now);
    v.receive(SHARER, &msg(action::GIVE_CONTROL, reason::NONE), now);
    assert_eq!(v.controlled_sharer(), Some(SHARER));
    let out = v.stop_viewing();
    assert_eq!(
        sent(&out),
        vec![(
            SHARER,
            msg(action::TERMINATE_NO_ACK, reason::VIEWER_TERMINATED)
        )]
    );
    assert!(out.contains(&Out::ControlChanged {
        in_control: false,
        controller: None,
        reason: reason::VIEWER_TERMINATED
    }));
    assert_eq!(v.controlled_sharer(), None);

    // Watching another sharer starts over (the old one's request goes).
    let mut v = capable_viewer(now);
    v.request(now);
    let out = v.start_viewing(SHARER + 1, now);
    let to: Vec<u32> = sent(&out).iter().map(|(t, _)| *t).collect();
    assert_eq!(to, vec![SHARER, SHARER + 1]);
    assert!(
        v.start_viewing(SHARER + 1, now).is_empty(),
        "the same sharer"
    );
}

/// The sharer's answer to the handshake: refused (by them, or not able)
/// takes Take control away; an unknown-sender refusal is ignored (a
/// stale handshake).
#[test]
fn an_available_refusal_takes_take_control_away() {
    let now = Instant::now();
    let mut v = Session::new();
    v.start_viewing(SHARER, now);
    assert!(
        v.receive(
            SHARER,
            &msg(action::AVAILABLE_NACK, reason::UNKNOWN_SENDER),
            now
        )
        .is_empty()
    );
    assert_eq!(
        v.receive(
            SHARER,
            &msg(action::AVAILABLE_NACK, reason::SHARER_DENIED),
            now
        ),
        vec![Out::Capable {
            capable: false,
            denied_by_sharer: true
        }]
    );
    // The handshake is over: no more retries.
    assert!(v.tick(now + std::time::Duration::from_secs(600)).is_empty());

    let mut v = capable_viewer(now);
    assert_eq!(
        v.receive(
            SHARER,
            &msg(action::AVAILABLE_NACK, reason::SHARER_CONTROL_DISABLED),
            now
        ),
        vec![Out::Capable {
            capable: false,
            denied_by_sharer: false
        }]
    );
    // Rendered-at-viewer goes once, with the first acknowledgment only.
    let again = v.receive(SHARER, &msg(action::AVAILABLE_ACK, reason::NONE), now);
    assert!(sent(&again).is_empty());
}

/// A sharer without an input injector refuses the handshake and every
/// request; nobody can be given control.
#[test]
fn a_sharer_that_cant_be_controlled_refuses() {
    let now = Instant::now();
    let mut s = Session::new();
    assert_eq!(s.start_sharing(false), vec![Out::Controllable(Vec::new())]);
    let hs = Message {
        handshake_id: Some("h1".into()),
        ..msg(action::AVAILABLE, reason::NONE)
    };
    let out = s.receive(3, &hs, now);
    assert_eq!(
        sent(&out),
        vec![(
            3,
            msg(action::AVAILABLE_NACK, reason::SHARER_CONTROL_DISABLED).handshake("h1")
        )]
    );
    assert_eq!(
        sent(&s.receive(3, &msg(action::CONTROL_REQUEST, reason::NONE), now)),
        vec![(
            3,
            msg(action::REJECT_REQUEST, reason::SHARER_CONTROL_DISABLED)
        )]
    );
    assert!(s.give(3, now).is_empty());
    assert!(s.accept(3, now).is_empty(), "nothing pending");
    assert!(s.deny().is_empty());
}

/// One request at a time: a second requester is told the sharer is busy;
/// accepting someone whose request is gone shows the pending one again;
/// a refusal goes to the requester with its cause.
#[test]
fn a_busy_sharer_answers_one_request_at_a_time() {
    let now = Instant::now();
    let mut s = Session::new();
    s.start_sharing(true);
    s.set_known((0..100).collect());
    let first = Message {
        cause_id: Some("c3".into()),
        ..msg(action::CONTROL_REQUEST, reason::NONE)
    };
    assert_eq!(
        s.receive(3, &first, now),
        vec![Out::IncomingRequest { from: 3 }]
    );
    assert_eq!(
        sent(&s.receive(4, &msg(action::CONTROL_REQUEST, reason::NONE), now)),
        vec![(4, msg(action::REJECT_REQUEST, reason::SHARER_BUSY))]
    );
    // Someone else's cancel doesn't withdraw it.
    assert!(
        s.receive(4, &msg(action::CANCEL_CONTROL_REQUEST, reason::NONE), now)
            .is_empty()
    );
    assert_eq!(s.accept(4, now), vec![Out::IncomingRequest { from: 3 }]);
    assert_eq!(
        sent(&s.deny()),
        vec![(
            3,
            msg(action::REJECT_REQUEST, reason::SHARER_DENIED).cause(Some("c3"))
        )]
    );
    assert!(s.deny().is_empty(), "nothing left to refuse");
    assert_eq!(s.controller(), None);
}

/// Accepting someone while another person controls: the other loses
/// control first; giving control to the one in control already does
/// nothing.
#[test]
fn control_moves_from_one_person_to_another() {
    let now = Instant::now();
    let mut s = Session::new();
    s.start_sharing(true);
    s.set_known((0..100).collect());
    s.give(5, now);
    let acked = s.receive(5, &msg(action::ACK, reason::NONE), now);
    assert_eq!(
        acked,
        vec![Out::ControlChanged {
            in_control: true,
            controller: Some(5),
            reason: reason::NONE
        }]
    );
    assert!(s.takes_input_from(5));
    assert!(s.give(5, now).is_empty(), "5 is in control already");

    s.receive(3, &msg(action::CONTROL_REQUEST, reason::NONE), now);
    let out = s.accept(3, now);
    assert_eq!(
        out[0],
        Out::Send {
            to: 5,
            message: msg(action::TERMINATE_NO_ACK, reason::SHARER_TERMINATED)
        }
    );
    assert_eq!(
        out[1],
        Out::ControlChanged {
            in_control: false,
            controller: Some(5),
            reason: reason::SHARER_TERMINATED
        }
    );
    assert_eq!(sent(&out)[1].0, 3);
    assert_eq!(sent(&out)[1].1.action, action::ACCEPT_REQUEST);
    assert_eq!(s.state(), State::WaitingForControlAck);
    assert!(!s.takes_input_from(5));

    // Stopping the share before 3's Ack: control just ends.
    let out = s.stop_sharing();
    assert_eq!(out, vec![Out::Controllable(Vec::new())]);
    assert_eq!(s.role(), Role::None);
    assert!(s.stop_sharing().is_empty(), "not sharing");
}

/// The viewer's Stop control and the sharer's Take back with nobody in
/// control do nothing.
#[test]
fn terminating_without_control_does_nothing() {
    let now = Instant::now();
    let mut v = capable_viewer(now);
    assert!(v.terminate(now).is_empty());
    let mut s = Session::new();
    s.start_sharing(true);
    s.set_known((0..100).collect());
    assert!(s.terminate(now).is_empty());
    // A Terminate from someone who isn't in control is only acknowledged.
    assert_eq!(
        s.receive(9, &msg(action::TERMINATE, reason::VIEWER_TERMINATED), now),
        vec![Out::Send {
            to: 9,
            message: msg(action::ACK, reason::NONE)
        }]
    );
    // A sharer doesn't take viewer-only messages.
    assert!(
        s.receive(9, &msg(action::AVAILABLE_ACK, reason::NONE), now)
            .is_empty()
    );
}

/// Only the roster's data sources (and a 1:1 call's other side) count as
/// viewers: a handshake from anyone else waits, a few at most, and is
/// answered if the roster comes to name them. The list of who can control
/// goes out only when it changes (counted, no clock).
#[test]
fn only_known_sources_are_viewers_and_the_list_goes_out_on_a_change() {
    let now = Instant::now();
    let hello = |hs: &str| Message {
        handshake_id: Some(hs.into()),
        ..msg(action::AVAILABLE, reason::NONE)
    };
    let lists = |out: &[Out]| {
        out.iter()
            .filter(|o| matches!(o, Out::Controllable(_)))
            .count()
    };
    let mut s = Session::new();
    s.start_sharing(true);
    // Nobody is known yet: 10,000 sources' handshakes leave no viewer and
    // no list, and only the last few wait.
    for from in 1000..11_000 {
        assert!(s.receive(from, &hello("h"), now).is_empty());
    }
    assert_eq!(s.viewer_counts(), (0, MAX_WAITING_VIEWERS));
    // The roster names 20 and one that waited: both are answered, and the
    // list goes out once.
    let out = s.set_known([20, 10_999].into_iter().collect());
    assert_eq!(
        sent(&out),
        vec![(
            10_999,
            msg(action::AVAILABLE_ACK, reason::NONE).handshake("h")
        )]
    );
    assert_eq!(out.last(), Some(&Out::Controllable(vec![10_999])));
    assert_eq!(s.viewer_counts(), (1, MAX_WAITING_VIEWERS - 1));
    // A known viewer's handshake is answered each time, the list told once.
    let first = s.receive(20, &hello("a"), now);
    assert_eq!(first.last(), Some(&Out::Controllable(vec![20, 10_999])));
    for _ in 0..100 {
        let again = s.receive(20, &hello("a"), now);
        assert_eq!(
            sent(&again),
            vec![(20, msg(action::AVAILABLE_ACK, reason::NONE).handshake("a"))]
        );
        assert_eq!(lists(&again), 0);
    }
    // One who leaves the roster stops counting; the same roster again
    // changes nothing.
    assert_eq!(
        s.set_known([20].into_iter().collect()),
        vec![Out::Controllable(vec![20])]
    );
    assert!(s.set_known([20].into_iter().collect()).is_empty());
    assert_eq!(s.viewer_counts().0, 1);
}

/// A roster that stops naming a viewer for one update (or names nobody
/// while it is being filled in) doesn't end them: named again, they count
/// again without a new handshake, the list told once each time. Someone
/// who left is forgotten for good, and at most a few are kept (counted, no
/// clock).
#[test]
fn a_viewer_the_roster_names_again_counts_again() {
    let now = Instant::now();
    let hello = Message {
        handshake_id: Some("h".into()),
        ..msg(action::AVAILABLE, reason::NONE)
    };
    let only_list = |out: Vec<Out>, list: Vec<u32>| {
        assert_eq!(out, vec![Out::Controllable(list)], "one list, no answer");
    };
    let mut s = Session::new();
    s.start_sharing(true);
    s.set_known([20].into_iter().collect());
    let out = s.receive(20, &hello, now);
    assert_eq!(sent(&out).len(), 1, "the handshake is answered once");
    assert_eq!(out.last(), Some(&Out::Controllable(vec![20])));
    for _ in 0..3 {
        only_list(s.set_known(BTreeSet::new()), vec![]);
        assert!(s.set_known(BTreeSet::new()).is_empty());
        only_list(s.set_known([20].into_iter().collect()), vec![20]);
        assert_eq!(s.viewer_counts(), (1, 0));
        assert_eq!(s.dropped_count(), 0);
    }
    // Someone who left isn't a viewer again when named again, whether
    // they left while named or not.
    s.set_known([20, 30].into_iter().collect());
    s.receive(30, &hello, now);
    only_list(s.set_known([20].into_iter().collect()), vec![20]);
    assert!(s.left(&[30]).is_empty());
    assert!(s.set_known([20, 30].into_iter().collect()).is_empty());
    only_list(s.left(&[20]), vec![]);
    assert!(s.set_known(BTreeSet::new()).is_empty());
    assert!(s.set_known([20].into_iter().collect()).is_empty());
    assert_eq!(s.viewer_counts(), (0, 0));
    // Many viewers dropped: only the newest few are kept.
    let all: BTreeSet<u32> = (100..100 + 3 * MAX_WAITING_VIEWERS as u32).collect();
    s.set_known(all.clone());
    for &from in &all {
        s.receive(from, &hello, now);
    }
    for &from in &all {
        let left: BTreeSet<u32> = all.iter().copied().filter(|v| *v > from).collect();
        s.set_known(left);
        assert!(s.dropped_count() <= MAX_WAITING_VIEWERS);
    }
    assert_eq!(s.viewer_counts(), (0, 0));
    assert_eq!(s.dropped_count(), MAX_WAITING_VIEWERS);
    s.set_known(all.clone());
    assert_eq!(s.viewer_counts().0, MAX_WAITING_VIEWERS);
    // Sharing again starts with nobody kept.
    s.set_known(BTreeSet::new());
    s.start_sharing(true);
    assert!(s.set_known(all).is_empty());
    assert_eq!(s.viewer_counts(), (0, 0));
}
