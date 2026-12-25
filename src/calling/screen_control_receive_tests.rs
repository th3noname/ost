// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! What a sharer and a viewer do with messages the other tests don't
//! send: everything while control is off, a cancel or ack from someone
//! else, a NACK for an unknown sender, and a terminate from a stranger or
//! without an ack.

use super::*;

fn msg(a: u8, r: u8) -> Message {
    Message::new(a, r)
}

fn sends(out: &[Out]) -> Vec<(u32, u8, u8)> {
    out.iter()
        .filter_map(|o| match o {
            Out::Send { to, message } => Some((*to, message.action, message.terminated_reason)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_sharer_with_control_off_turns_everyone_away() {
    let now = Instant::now();
    let mut sharer = Session::new();
    sharer.start_sharing(false);
    sharer.set_known((0..100).collect());
    let out = sharer.receive(20, &msg(action::AVAILABLE, reason::NONE), now);
    assert_eq!(
        sends(&out),
        [(20, action::AVAILABLE_NACK, reason::SHARER_CONTROL_DISABLED)]
    );
    let out = sharer.receive(20, &msg(action::CONTROL_REQUEST, reason::NONE), now);
    assert_eq!(
        sends(&out),
        [(20, action::REJECT_REQUEST, reason::SHARER_CONTROL_DISABLED)]
    );
}

#[test]
fn a_sharer_ignores_cancels_and_acks_from_others() {
    let now = Instant::now();
    let mut sharer = Session::new();
    sharer.start_sharing(true);
    sharer.set_known((0..100).collect());
    sharer.receive(20, &msg(action::CONTROL_REQUEST, reason::NONE), now);
    // Someone else cancelling isn't the request's viewer.
    assert!(
        sharer
            .receive(21, &msg(action::CANCEL_CONTROL_REQUEST, reason::NONE), now)
            .is_empty()
    );
    // A second request while one shows: busy.
    let out = sharer.receive(21, &msg(action::CONTROL_REQUEST, reason::NONE), now);
    assert_eq!(
        sends(&out),
        [(21, action::REJECT_REQUEST, reason::SHARER_BUSY)]
    );
    // Accepted; an ack from anyone but the controller changes nothing.
    sharer.accept(20, now);
    assert!(
        sharer
            .receive(21, &msg(action::ACK, reason::NONE), now)
            .is_empty()
    );
    assert_eq!(sharer.state(), State::WaitingForControlAck);
    // A terminate from a stranger is only acknowledged.
    let out = sharer.receive(21, &msg(action::TERMINATE, reason::VIEWER_TERMINATED), now);
    assert_eq!(
        out,
        [Out::Send {
            to: 21,
            message: msg(action::ACK, reason::NONE)
        }]
    );
    // (Still waiting for the real controller's ack.)
    assert_eq!(sharer.state(), State::WaitingForControlAck);
    // Taking control back: an ack from someone else isn't the one awaited.
    sharer.receive(20, &msg(action::ACK, reason::NONE), now);
    sharer.terminate(now);
    sharer.receive(21, &msg(action::ACK, reason::NONE), now);
    assert_eq!(sharer.state(), State::WaitingForTerminateAck);
    sharer.receive(20, &msg(action::ACK, reason::NONE), now);
    assert_eq!(sharer.state(), State::None);
}

#[test]
fn a_viewer_ignores_a_nack_for_an_unknown_sender_and_ends_without_an_ack() {
    let now = Instant::now();
    let mut viewer = Session::new();
    viewer.start_viewing(10, now);
    // The sharer didn't know us yet (Teams retries): nothing changes.
    assert!(
        viewer
            .receive(
                10,
                &msg(action::AVAILABLE_NACK, reason::UNKNOWN_SENDER),
                now
            )
            .is_empty()
    );
    // Denied by the sharer: not capable, and said why.
    let out = viewer.receive(10, &msg(action::AVAILABLE_NACK, reason::SHARER_DENIED), now);
    assert_eq!(
        out,
        [Out::Capable {
            capable: false,
            denied_by_sharer: true
        }]
    );
    // Given control, then ended without an ack wanted.
    viewer.receive(10, &msg(action::GIVE_CONTROL, reason::NONE), now);
    let out = viewer.receive(
        10,
        &msg(action::TERMINATE_NO_ACK, reason::SHARER_TERMINATED),
        now,
    );
    assert_eq!(
        out,
        [Out::ControlChanged {
            in_control: false,
            controller: None,
            reason: reason::SHARER_TERMINATED
        }]
    );
    // Something it doesn't know: nothing.
    assert!(viewer.receive(10, &msg(99, reason::NONE), now).is_empty());
}
