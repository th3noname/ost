// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Presenting's decisions (presenting_logic.rs).

use super::*;
use serde_json::json;
use std::sync::atomic::Ordering;
use teams_cli::calling::roster::Participant;
use teams_cli::calling::screen_control::reason;

/// A roster: Ann with data source 11, and Bob sharing his screen (data
/// sources 21 and 22; his share's endpoint's is 22).
fn roster() -> Vec<Participant> {
    let ev = json!({"callAgentPath": "conversation/rosterUpdate/", "body": {"participants": {
        "8:orgid:ann": {"state": "active", "details": {"displayName": "Ann"}, "endpoints": {
            "e1": {"call": {"mediaStreams": [{"type": "data", "sourceId": 11}]}}}},
        "8:orgid:bob": {"state": "active", "details": {"displayName": "Bob"}, "endpoints": {
            "e2": {"call": {"mediaStreams": [{"type": "data", "sourceId": 21}]}},
            "e3": {"call": {"mediaStreams": [
                {"type": "data", "sourceId": 22},
                {"label": "applicationsharing-video", "type": "video", "sourceId": 9,
                 "direction": "sendonly"}]}}}},
    }}});
    let mut r = teams_cli::calling::roster::roster_delta(&ev.to_string()).unwrap();
    r.sort_by(|a, b| a.id.cmp(&b.id));
    r
}

/// A 1:1 call's roster has no data sources: the other side is named by
/// its data line's SSRC, and given control by it (TASK-0503).
#[test]
fn a_one_to_one_peer_is_named_by_its_data_line() {
    let peer = control_peer(false, Some(60926), "9EDCC62F-2f4b");
    assert_eq!(peer, Some((60926, "8:orgid:9edcc62f-2f4b".to_string())));
    assert_eq!(
        control_peer(false, Some(1), "8:orgid:ABC"),
        Some((1, "8:orgid:abc".to_string()))
    );
    assert_eq!(
        control_peer(true, Some(1), "8:orgid:abc"),
        None,
        "a meeting"
    );
    assert_eq!(control_peer(false, None, "8:orgid:abc"), None);
    assert_eq!(control_peer(false, Some(1), "  "), None, "no peer id");
    let s = Sources { roster: &[], peer };
    assert_eq!(s.mris(&[60926]), vec!["8:orgid:9edcc62f-2f4b".to_string()]);
    assert!(s.mris(&[5]).is_empty());
    assert_eq!(s.source_of("8:orgid:9EDCC62F-2f4b"), Some(60926));
    assert_eq!(s.source_of("8:orgid:someone"), None);
}

/// In a meeting, people are found by any of their data sources, and
/// given control by their share's (else their first).
#[test]
fn a_meetings_people_are_named_by_their_data_sources() {
    let r = roster();
    let s = Sources {
        roster: &r,
        peer: None,
    };
    assert_eq!(s.mris(&[11, 22]), vec!["8:orgid:ann", "8:orgid:bob"]);
    assert_eq!(s.mris(&[21]), vec!["8:orgid:bob"]);
    assert_eq!(s.source_of("8:orgid:ANN"), Some(11));
    assert_eq!(s.source_of("8:orgid:bob"), Some(22), "his share's");
    // Whom give / take control can name: a 1:1 call without a roster
    // names its mixer entry.
    assert_eq!(control_roster(&[], &r, false), r);
    assert!(control_roster(&[], &r, true).is_empty());
    assert_eq!(control_roster(&r[..1], &r, false), r[..1].to_vec());
    // An alert's name: the roster's, a 1:1 call's other side's, or none.
    assert_eq!(notice_name(&r, None, "8:orgid:ann", "x"), "Ann");
    let peer = (5, "8:orgid:carl".to_string());
    assert_eq!(
        notice_name(&[], Some(&peer), "8:orgid:carl", "Carl"),
        "Carl"
    );
    assert_eq!(notice_name(&[], Some(&peer), "8:orgid:dan", "Carl"), "");
    // The roster changed: who left takes their sources; the presenter is
    // watched on their share's.
    let (gone, viewing) = roster_sources(&r, r.get(1));
    assert_eq!(gone, vec![11, 21, 22]);
    assert_eq!(viewing, Some(22));
    assert_eq!(roster_sources(&[], r.first()), (vec![], Some(11)));
    assert_eq!(roster_sources(&[], None), (vec![], None));
    // Every data source in the roster, the share's too, once each: only
    // they can be viewers who ask for control.
    assert_eq!(all_data_sources(&r), vec![11, 21, 22]);
    assert_eq!(
        all_data_sources(&[r[1].clone(), r[1].clone()]),
        vec![21, 22]
    );
    assert!(all_data_sources(&[]).is_empty());
}

/// The call's media is told the roster's data sources when they change,
/// and all of them again when a call (a held one too) comes into the
/// window, which forgets what it told: a held call's roster comes back
/// whole, so resuming tells every one of its sources.
#[test]
fn the_roster_is_told_again_when_a_call_comes_back() {
    let r = roster();
    assert_eq!(roster_to_tell(&[], &r), Some(vec![11, 21, 22]));
    assert_eq!(roster_to_tell(&[11, 21, 22], &r), None);
    assert_eq!(roster_to_tell(&[11, 21, 22], &r[1..]), Some(vec![21, 22]));
    assert_eq!(roster_to_tell(&[21, 22], &[]), Some(vec![]));
    assert_eq!(roster_to_tell(&[], &[]), None);
    // Held and back: told nothing since, the whole roster goes again.
    let told: Vec<u32> = Vec::new();
    assert_eq!(roster_to_tell(&told, &r), Some(vec![11, 21, 22]));
    // A 1:1 call's other side, named again from its mixer entry.
    assert_eq!(roster_to_tell(&told, &r[..1]), Some(vec![11]));
}

/// Losing the focus lets go of Teams' four modifiers and of any key
/// still held, once each.
#[test]
fn blur_releases_modifiers_and_held_keys() {
    assert_eq!(release_on_blur(&[]), vec![0x11, 0x10, 0x12, 0x5b]);
    assert_eq!(
        release_on_blur(&[0x10, b'A', 0x25]),
        vec![0x11, 0x10, 0x12, 0x5b, b'A', 0x25]
    );
    // A key is held once, however often it repeats, until it's up.
    let mut held = Vec::new();
    note_key(&mut held, b'A', false);
    note_key(&mut held, b'A', false);
    note_key(&mut held, 0x10, false);
    assert_eq!(held, vec![b'A', 0x10]);
    note_key(&mut held, b'A', true);
    assert_eq!(held, vec![0x10]);
    note_key(&mut held, b'Z', true);
    assert_eq!(held, vec![0x10]);
}

/// The viewer's mouse is sent over the picture's 0..1 as 0..65535,
/// clamped, the wheel to one notch.
#[test]
fn the_mouse_is_sent_over_the_picture() {
    let e = |x: f64, y: f64, wheel: i32| teams_cli::calling::screen_control::MouseEvent {
        kind: 1,
        button: 0,
        down: false,
        x: (x * 65535.0).round() as u16,
        y: (y * 65535.0).round() as u16,
        wheel: wheel as i8,
    };
    assert_eq!(
        mouse_input(1, 0, false, 0.5, 0.25, 120),
        e(0.5, 0.25, 120).encode()
    );
    assert_eq!(
        mouse_input(1, 0, false, 1.7, -0.2, -500),
        e(1.0, 0.0, -120).encode()
    );
}

/// The screen a share reports: a screen with its size (once the window
/// told it), a window without.
#[test]
fn a_share_reports_its_screen() {
    store_share_screen(1280.4, 800.0, 760.6, 0.0);
    let s = share_screen();
    assert_eq!(s.dpr, 1.0, "a DPR the window couldn't tell");
    assert_eq!(sharer_attributes(true, s), (1, Some((1280, 761, 800))));
    assert_eq!(sharer_attributes(false, s), (2, None));
    store_share_screen(0.0, 0.0, 0.0, 2.0);
    assert_eq!(share_screen().dpr, 2.0);
    assert_eq!(sharer_attributes(true, share_screen()), (1, None));
}

/// What the call window shows; a share starts in the chosen mode only
/// with the camera on, and stopping it takes everything back.
#[test]
fn presenting_shows_and_stops() {
    let mut p = Presenting {
        mode: Mode::SideBySide,
        published: Mode::SideBySide,
        optimize: true,
        background: Some(Background {
            id: "b1".into(),
            url: "u".into(),
            name: "n".into(),
        }),
        ..Default::default()
    };
    p.control.state = "controlled".into();
    p.control.controller = "8:orgid:ann".into();
    p.control.request = "8:orgid:bob".into();
    p.control.controllable = vec!["8:orgid:ann".into()];
    let v: serde_json::Value = serde_json::from_str(&presenting_json(&p)).unwrap();
    assert_eq!(v["mode"], "SideBySide");
    assert_eq!(v["optimize"], true);
    assert_eq!(v["background"]["id"], "b1");
    assert_eq!(v["control"]["state"], "controlled");
    assert_eq!(v["control"]["deniedBySharer"], false);
    assert!(v["control"].get("peerSource").is_none(), "not shown");
    // The share's source, however it started (none: Content from camera).
    assert_eq!(v["source"], "");
    let screen = Presenting {
        kind: Some(teams_cli::calling::screencast::Source::Screen),
        ..Default::default()
    };
    let v: serde_json::Value = serde_json::from_str(&presenting_json(&screen)).unwrap();
    assert_eq!(v["source"], "screen");
    for (m, name) in [
        (Mode::ContentOnly, "ContentOnly"),
        (Mode::Weatherperson, "Weatherperson"),
        (Mode::NewsAnchor, "NewsAnchor"),
    ] {
        let q = Presenting {
            mode: m,
            ..Default::default()
        };
        let v: serde_json::Value = serde_json::from_str(&presenting_json(&q)).unwrap();
        assert_eq!(v["mode"], name);
    }
    assert_eq!(sharing_mode(Mode::NewsAnchor, true), Mode::NewsAnchor);
    assert_eq!(sharing_mode(Mode::NewsAnchor, false), Mode::ContentOnly);

    assert!(stop_sharing(&mut p), "a presenter mode was published");
    assert_eq!(
        (p.mode, p.published, p.optimize),
        (Mode::ContentOnly, Mode::ContentOnly, false)
    );
    assert_eq!(p.control.state, "none");
    assert!(p.control.controller.is_empty());
    assert!(p.control.request.is_empty() && p.control.controllable.is_empty());
    assert!(!stop_sharing(&mut p), "nothing published now");
    // Our control of their screen isn't our share's.
    p.control.state = "controlling".into();
    stop_sharing(&mut p);
    assert_eq!(p.control.state, "controlling");
}

/// Give / take control's actions: a request and its cancel, release and
/// take back, Allow and Deny only for the request shown, Give by data
/// source.
#[test]
fn control_actions_change_the_state_and_say_what_to_send() {
    let r = roster();
    let s = Sources {
        roster: &r,
        peer: None,
    };
    let mut c = Control::default();
    let send = |command, inject, ungrant| ControlStep::Send {
        command,
        inject,
        ungrant,
    };
    assert_eq!(
        control_action(&mut c, "request", "", &s),
        send(ControlCommand::Request, false, false)
    );
    assert_eq!(c.state, "requested");
    assert_eq!(
        control_action(&mut c, "cancel", "", &s),
        send(ControlCommand::CancelRequest, false, false)
    );
    assert_eq!(c.state, "none");
    for a in ["release", "takeBack"] {
        assert_eq!(
            control_action(&mut c, a, "", &s),
            send(ControlCommand::Terminate, false, true)
        );
    }
    // Allow: only the request shown.
    c.request = "8:orgid:ann".into();
    c.request_source = Some(11);
    assert_eq!(
        control_action(&mut c, "accept", "8:orgid:bob", &s),
        ControlStep::ShowRequest
    );
    assert_eq!(
        control_action(&mut c, "accept", "8:orgid:ann", &s),
        send(ControlCommand::Accept(11), true, false)
    );
    assert!(c.request.is_empty() && c.request_source.is_none());
    assert_eq!(
        control_action(&mut c, "accept", "", &s),
        ControlStep::ShowRequest,
        "none pending"
    );
    // Deny: the same.
    c.request = "8:orgid:ann".into();
    c.request_source = Some(11);
    assert_eq!(
        control_action(&mut c, "deny", "8:orgid:bob", &s),
        ControlStep::ShowRequest
    );
    assert_eq!(c.request, "8:orgid:ann");
    assert_eq!(
        control_action(&mut c, "deny", "8:orgid:ann", &s),
        send(ControlCommand::Deny, false, false)
    );
    assert!(c.request.is_empty() && c.request_source.is_none());
    // Give: by their data source; nobody without one.
    assert_eq!(
        control_action(&mut c, "give", "8:orgid:bob", &s),
        send(ControlCommand::Give(22), true, false)
    );
    assert_eq!(
        control_action(&mut c, "give", "8:orgid:nobody", &s),
        ControlStep::Nothing
    );
    assert_eq!(
        control_action(&mut c, "dance", "", &s),
        ControlStep::Nothing
    );
}

/// The control plane's events: capability, who's controllable, requests
/// and their withdrawal, control changing hands, failures.
#[test]
fn control_events_change_the_state_and_say_what_to_do() {
    let r = roster();
    let s = Sources {
        roster: &r,
        peer: Some((60, "8:orgid:carl".into())),
    };
    let mut c = Control::default();
    let ev = |v: serde_json::Value| v;
    // A 1:1 call's other side, named by its data line: noted only.
    assert_eq!(
        apply_control_event(&mut c, &ev(json!({"type": "peer", "source": 60})), &s),
        None
    );
    assert_eq!(c.peer_source, Some(60));
    let fx = apply_control_event(
        &mut c,
        &json!({"type": "capable", "capable": true, "deniedBySharer": true}),
        &s,
    )
    .unwrap();
    assert_eq!(fx, ControlEffects::default());
    assert!(c.capable && c.denied_by_sharer);
    apply_control_event(
        &mut c,
        &json!({"type": "controllable", "sources": [11, 60, "x"]}),
        &s,
    );
    assert_eq!(c.controllable, vec!["8:orgid:ann", "8:orgid:carl"]);
    // A request, then another's withdrawal (the one shown stays), then its
    // own.
    let fx = apply_control_event(&mut c, &json!({"type": "request", "source": 21}), &s).unwrap();
    assert_eq!(fx.notice, Some(("request".into(), "8:orgid:bob".into())));
    assert_eq!(
        (c.request.as_str(), c.request_source),
        ("8:orgid:bob", Some(21))
    );
    let fx = apply_control_event(&mut c, &json!({"type": "withdrawn", "source": 11}), &s).unwrap();
    assert_eq!(fx.notice, Some(("withdrawn".into(), "8:orgid:ann".into())));
    assert_eq!(c.request, "8:orgid:bob");
    apply_control_event(&mut c, &json!({"type": "withdrawn", "source": 21}), &s);
    assert!(c.request.is_empty() && c.request_source.is_none());

    // Someone takes control of our screen, then it ends.
    let fx = apply_control_event(
        &mut c,
        &json!({"type": "changed", "inControl": true, "controller": 11}),
        &s,
    )
    .unwrap();
    assert_eq!(
        fx,
        ControlEffects {
            notice: Some(("hasControl".into(), "8:orgid:ann".into())),
            release_held: false,
            grant: Some(true),
            inject: true,
        }
    );
    assert_eq!(
        (c.state.as_str(), c.controller.as_str()),
        ("controlled", "8:orgid:ann")
    );
    let fx = apply_control_event(
        &mut c,
        &json!({"type": "changed", "inControl": false, "controller": 11}),
        &s,
    )
    .unwrap();
    assert_eq!(
        fx.notice,
        Some(("controlEnded".into(), "8:orgid:ann".into()))
    );
    assert_eq!((fx.grant, fx.inject), (Some(false), false));
    assert_eq!((c.state.as_str(), c.controller.as_str()), ("none", ""));

    // Ours: given, then taken back by the sharer, or stopped.
    let fx = apply_control_event(
        &mut c,
        &json!({"type": "changed", "inControl": true, "controller": null}),
        &s,
    )
    .unwrap();
    assert_eq!(fx.notice, Some(("given".into(), String::new())));
    assert!(fx.release_held && fx.grant.is_none());
    assert_eq!(c.state, "controlling");
    let fx = apply_control_event(
        &mut c,
        &json!({"type": "changed", "inControl": false, "reason": reason::SHARER_TERMINATED}),
        &s,
    )
    .unwrap();
    assert_eq!(fx.notice, Some(("takenBack".into(), String::new())));
    assert_eq!(c.state, "none");
    c.state = "controlling".into();
    let fx = apply_control_event(
        &mut c,
        &json!({"type": "changed", "inControl": false, "reason": reason::VIEWER_TERMINATED}),
        &s,
    )
    .unwrap();
    assert_eq!(fx.notice, Some(("stopped".into(), String::new())));
    // Our own Stop control already said so.
    let fx =
        apply_control_event(&mut c, &json!({"type": "changed", "inControl": false}), &s).unwrap();
    assert_eq!(fx.notice, None);
    assert!(fx.release_held);

    // A request that failed: denied, unless we cancelled it.
    c.state = "requested".into();
    let fx = apply_control_event(
        &mut c,
        &json!({"type": "failed", "reason": reason::SHARER_DENIED}),
        &s,
    )
    .unwrap();
    assert_eq!(fx.notice, Some(("denied".into(), String::new())));
    assert_eq!(c.state, "none");
    let fx = apply_control_event(
        &mut c,
        &json!({"type": "failed", "reason": reason::VIEWER_CANCELLED}),
        &s,
    )
    .unwrap();
    assert_eq!(fx.notice, None);
    let fx = apply_control_event(&mut c, &json!({"type": "something"}), &s).unwrap();
    assert_eq!(fx, ControlEffects::default());
}

/// A receiver draws a presenter's published mode by Teams' arithmetic;
/// a layout it can't read draws nothing.
#[test]
fn a_presenters_layout_is_drawn_from_what_they_published() {
    let p = Published::initial(Mode::NewsAnchor, None);
    let layout = serde_json::to_string(&p).unwrap();
    let want =
        teams_cli::calling::presenter_mode::composite(&p, (1600.0, 900.0), Some(16.0 / 9.0), None);
    assert_eq!(
        layout_json(&layout, 1600.0, 900.0, 16.0 / 9.0, 0.0),
        serde_json::to_string(&want).unwrap()
    );
    let tiny = teams_cli::calling::presenter_mode::composite(&p, (1.0, 1.0), None, Some(1.5));
    assert_eq!(
        layout_json(&layout, 0.0, -3.0, 0.0, 1.5),
        serde_json::to_string(&tiny).unwrap()
    );
    assert_eq!(layout_json("not json", 10.0, 10.0, 1.0, 1.0), "");
}

/// With no call, queued commands expire together (10 s from when they
/// were made, not 10 s each) and our input is dropped at once; a call
/// that appears in time still gets the waiting command (review M-5).
#[tokio::test(start_paused = true)]
async fn queued_commands_without_a_call_expire_together() {
    use std::sync::{Arc, Mutex};
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let start = tokio::time::Instant::now();
    for _ in 0..5 {
        tx.send((start, ControlCommand::Viewing(Some(7)))).unwrap();
    }
    tx.send((start, ControlCommand::Input(vec![1, 2, 3])))
        .unwrap();
    drop(tx);
    let tries = Arc::new(Mutex::new(Vec::new()));
    let t = tries.clone();
    run_commands(rx, move |c| {
        t.lock().unwrap().push(c.clone());
        async move { Err(c) }
    })
    .await;
    let waited = tokio::time::Instant::now() - start;
    assert!(
        waited <= COMMAND_WAIT + std::time::Duration::from_millis(400),
        "{waited:?}"
    );
    // The input was tried once, then dropped.
    let inputs = tries
        .lock()
        .unwrap()
        .iter()
        .filter(|c| matches!(c, ControlCommand::Input(_)))
        .count();
    assert_eq!(inputs, 1);

    // A call appearing within the wait still gets the command.
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let start = tokio::time::Instant::now();
    tx.send((start, ControlCommand::Request)).unwrap();
    drop(tx);
    let sent = Arc::new(Mutex::new(Vec::new()));
    let s = sent.clone();
    run_commands(rx, move |c| {
        let ready = tokio::time::Instant::now() - start >= std::time::Duration::from_secs(2);
        let s = s.clone();
        async move {
            if ready {
                s.lock().unwrap().push(c);
                Ok(())
            } else {
                Err(c)
            }
        }
    })
    .await;
    assert_eq!(*sent.lock().unwrap(), vec![ControlCommand::Request]);
}

/// Input is played only while control is granted; take back ends the
/// injector's session (which lets go of held keys) and later input,
/// from the network or a late controller, goes nowhere.
#[test]
fn no_input_after_take_back() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
    *injector().lock().unwrap() = Some((u64::MAX, tx));

    // The injector is up (accepted or given) but control isn't
    // granted yet: dropped.
    CONTROL_GRANTED.store(false, Ordering::SeqCst);
    control_input(vec![0, 65, 0]);
    assert!(rx.try_recv().is_err());

    // Granted: played.
    CONTROL_GRANTED.store(true, Ordering::SeqCst);
    control_input(vec![1, 0, 0]);
    assert_eq!(rx.try_recv().unwrap(), vec![1, 0, 0]);

    // Taken back (what "takeBack", "release" and a "changed" with the
    // controller out of control do): the session ends and later
    // input goes nowhere.
    set_control_granted(false);
    assert!(injector().lock().unwrap().is_none());
    control_input(vec![0, 65, 0]);
    assert_eq!(
        rx.try_recv(),
        Err(tokio::sync::mpsc::error::TryRecvError::Disconnected)
    );
    // Granted with no injector (the desktop still asking): nowhere to go.
    set_control_granted(true);
    control_input(vec![0, 65, 0]);
    CONTROL_GRANTED.store(false, Ordering::SeqCst);
}
