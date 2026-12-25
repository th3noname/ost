// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! How control ends when the other side goes quiet or away: a Take back
//! or Stop control nobody acknowledges, a viewer leaving with its request
//! still showing, and the data channel closing on one.

use super::*;

fn sends(out: &[Out]) -> Vec<(u32, u8, u8)> {
    out.iter()
        .filter_map(|o| match o {
            Out::Send { to, message } => Some((*to, message.action, message.terminated_reason)),
            _ => None,
        })
        .collect()
}

/// Every Send in `out` addressed to `to_id`, received by `to` from `from`.
fn deliver(out: &[Out], from: u32, to_id: u32, to: &mut Session, now: Instant) -> Vec<Out> {
    out.iter()
        .filter_map(|o| match o {
            Out::Send { to: t, message } if *t == to_id => Some(message.clone()),
            _ => None,
        })
        .flat_map(|m| to.receive(from, &m, now))
        .collect()
}

/// A sharer (source 10) with a viewer (20) in control.
fn in_control(now: Instant) -> (Session, Session) {
    let (mut sharer, mut viewer) = (Session::new(), Session::new());
    sharer.start_sharing(true);
    sharer.set_known((0..100).collect());
    let hello = viewer.start_viewing(10, now);
    let back = deliver(&hello, 20, 10, &mut sharer, now);
    // (The Available handshake done: no retry is due.)
    deliver(&back, 10, 20, &mut viewer, now);
    let ack = deliver(&sharer.give(20, now), 10, 20, &mut viewer, now);
    deliver(&ack, 20, 10, &mut sharer, now);
    assert_eq!(sharer.controller(), Some(20));
    assert_eq!(viewer.state(), State::LocalControlling);
    (sharer, viewer)
}

#[test]
fn a_take_back_nobody_acknowledges_ends_on_its_own() {
    let now = Instant::now();
    let (mut sharer, _viewer) = in_control(now);
    sharer.terminate(now);
    assert_eq!(sharer.state(), State::WaitingForTerminateAck);
    // Not yet.
    assert!(sends(&sharer.tick(now + ACK_TIMEOUT / 2)).is_empty());
    let late = sharer.tick(now + ACK_TIMEOUT);
    assert_eq!(
        sends(&late),
        vec![(20, action::TERMINATE_NO_ACK, reason::ACK_TIMEOUT)]
    );
    assert_eq!(sharer.state(), State::None);
    assert_eq!(sharer.controller(), None);
}

#[test]
fn a_stop_control_nobody_acknowledges_ends_on_its_own() {
    let now = Instant::now();
    let (_sharer, mut viewer) = in_control(now);
    viewer.terminate(now);
    assert_eq!(viewer.state(), State::WaitingForTerminateAck);
    let late = viewer.tick(now + ACK_TIMEOUT);
    assert_eq!(
        sends(&late),
        vec![(10, action::TERMINATE_NO_ACK, reason::ACK_TIMEOUT)]
    );
    assert_eq!(viewer.state(), State::None);
    // Nothing more is due.
    assert!(viewer.tick(now + ACK_TIMEOUT * 3).is_empty());
}

#[test]
fn a_viewer_leaving_withdraws_its_request() {
    let now = Instant::now();
    let (mut sharer, mut viewer) = (Session::new(), Session::new());
    sharer.start_sharing(true);
    sharer.set_known((0..100).collect());
    let hello = viewer.start_viewing(10, now);
    deliver(&hello, 20, 10, &mut sharer, now);
    let asked = deliver(&viewer.request(now), 20, 10, &mut sharer, now);
    assert_eq!(asked, vec![Out::IncomingRequest { from: 20 }]);
    let out = sharer.left(&[20]);
    assert!(out.contains(&Out::RequestWithdrawn { from: 20 }), "{out:?}");
    assert!(out.contains(&Out::Controllable(vec![])), "{out:?}");
    // Someone who wasn't watching leaving changes nothing.
    assert!(sharer.left(&[99]).is_empty());
}

#[test]
fn the_channel_closing_withdraws_a_request_showing() {
    let now = Instant::now();
    let (mut sharer, mut viewer) = (Session::new(), Session::new());
    sharer.start_sharing(true);
    sharer.set_known((0..100).collect());
    let hello = viewer.start_viewing(10, now);
    deliver(&hello, 20, 10, &mut sharer, now);
    deliver(&viewer.request(now), 20, 10, &mut sharer, now);
    let out = sharer.channel_lost();
    assert!(out.contains(&Out::RequestWithdrawn { from: 20 }), "{out:?}");
    assert!(out.contains(&Out::Controllable(vec![])), "{out:?}");
    // No one was in control: nobody is told control ended.
    assert!(
        !out.iter().any(|o| matches!(o, Out::ControlChanged { .. })),
        "{out:?}"
    );
}

#[test]
fn a_session_that_neither_shares_nor_watches_ignores_leavers() {
    let mut idle = Session::new();
    assert!(idle.left(&[10, 20]).is_empty());
    // A viewer ignores everyone but its sharer leaving.
    let mut viewer = Session::new();
    viewer.start_viewing(10, Instant::now());
    assert!(viewer.left(&[30]).is_empty());
    assert_eq!(viewer.role(), Role::Viewer);
}
