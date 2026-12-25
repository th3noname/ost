// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! A call's end event: what it ends (call_end_logic.rs, TASK-0943).

use super::*;
use serde_json::json;

fn end(v: serde_json::Value) -> CallEnd {
    CallEnd::read(&v.to_string())
}

#[test]
fn an_end_event_is_read_once_for_its_call_tag_sender_and_code() {
    let e = end(json!({
        "callTag": "t-1",
        "body": {
            "debugContent": { "callId": "call-1" },
            "callEnd": { "code": 487, "sender": { "id": "8:orgid:ann" } },
        },
    }));
    assert_eq!(
        e,
        CallEnd {
            ended_id: Some("call-1".into()),
            tag: Some("t-1".into()),
            tagged: true,
            sender: Some("8:orgid:ann".into()),
            missed: true,
        }
    );
    // A conversation's end: no tag, no call id, not a missed call.
    let e = end(json!({ "body": { "callEnd": { "code": 0 } } }));
    assert_eq!(e, CallEnd::default());
    // A tag that isn't a string still marks the end as tagged (as the
    // text check reads it) but names no tag.
    let e = end(json!({ "callTag": 7 }));
    assert!(e.tagged);
    assert_eq!(e.tag, None);
    // Not JSON: only the text checks can say anything.
    let e = CallEnd::read("{\"callTag\": broken \"code\":487");
    assert!(e.tagged && e.missed);
    assert_eq!((e.ended_id, e.tag, e.sender), (None, None, None));
}

#[test]
fn ends_that_arent_the_call_were_in_let_it_go_on() {
    let tagged = |id: &str| CallEnd {
        ended_id: Some(id.into()),
        tagged: true,
        ..Default::default()
    };
    let untagged = CallEnd::default();

    // (A meeting we moved out of is checked before, under the first
    // lock: moved_out_ended.)
    let mut slot = CallSlot {
        left_calls: vec!["room-1".into()],
        ..Default::default()
    };
    assert_eq!(goes_on(&mut slot, &tagged("room-1")), None);

    // The call a consult transfer replaced: its ends, by who sent them.
    let mut slot = CallSlot {
        replaced_peer: Some("8:orgid:ann".into()),
        ..Default::default()
    };
    let from = |who: &str| CallEnd {
        sender: Some(who.into()),
        ..Default::default()
    };
    assert_eq!(
        goes_on(&mut slot, &from("8:orgid:ann")),
        Some(GoesOn::ReplacedPeer)
    );
    assert_eq!(goes_on(&mut slot, &from("8:orgid:bo")), None);
    // (No replaced call: an end with no sender isn't its.)
    let mut slot = CallSlot::default();
    assert_eq!(goes_on(&mut slot, &untagged), None);

    // The group call's invitation we joined instead: its untagged end
    // within five minutes; the note is used up either way.
    let mut slot = CallSlot {
        group_invite_at: Some(std::time::Instant::now()),
        ..Default::default()
    };
    assert_eq!(goes_on(&mut slot, &tagged("x")), None);
    assert!(
        slot.group_invite_at.is_some(),
        "a tagged end leaves the note"
    );
    assert_eq!(goes_on(&mut slot, &untagged), Some(GoesOn::GroupInvite));
    assert!(slot.group_invite_at.is_none());
    assert_eq!(goes_on(&mut slot, &untagged), None);
    if let Some(long_ago) = std::time::Instant::now().checked_sub(GROUP_INVITE_ENDS) {
        let mut slot = CallSlot {
            group_invite_at: Some(long_ago),
            ..Default::default()
        };
        assert_eq!(goes_on(&mut slot, &untagged), None);
        assert!(slot.group_invite_at.is_none());
    }

    // The call a transfer or park replaced: its untagged ends; the
    // replacement's own (tagged) end clears the note and is ours.
    let mut slot = CallSlot {
        superseded_untagged: true,
        ..Default::default()
    };
    assert_eq!(goes_on(&mut slot, &untagged), Some(GoesOn::Superseded));
    assert!(slot.superseded_untagged);
    assert_eq!(goes_on(&mut slot, &tagged("new")), None);
    assert!(!slot.superseded_untagged);
    assert_eq!(goes_on(&mut slot, &untagged), None);
}

#[test]
fn a_meeting_we_moved_out_of_ending_lets_the_one_were_in_go_on() {
    let slot = CallSlot {
        left_calls: vec!["main-1".into(), "room-1".into()],
        ..Default::default()
    };
    assert!(moved_out_ended(&slot, "room-1"));
    assert!(moved_out_ended(&slot, "main-1"));
    assert!(!moved_out_ended(&slot, "room-2"));
    assert!(!moved_out_ended(&CallSlot::default(), "room-1"));
}

#[test]
fn nothing_goes_back_to_a_lobby_without_a_room_that_ended() {
    let mut slot = CallSlot::default();
    assert!(room_ended_to_lobby(&mut slot, "room-1").is_none());
    assert!(slot.outgoing.is_none() && slot.lobby_return.is_none());
}

#[test]
fn the_end_screen_names_who_answered_elsewhere_as_teams_does() {
    let known = |mri: &str| (mri == "8:orgid:bo").then(|| "Bo (known)".to_string());
    let by = |id: &str, name: &str| json!({ "body": { "callEnd": { "acceptedElsewhereBy": { "id": id, "displayName": name } } } });
    assert_eq!(
        answered_elsewhere(&by("8:orgid:ann", "Ann"), None, known),
        Some("Ann".into())
    );
    // No name in the event: the one known for the MRI, else none (the
    // screen's "Call was answered elsewhere").
    assert_eq!(
        answered_elsewhere(&by("8:orgid:bo", " "), None, known),
        Some("Bo (known)".into())
    );
    assert_eq!(
        answered_elsewhere(&by("8:orgid:cy", ""), Some(true), known),
        Some(String::new())
    );
    // A 487 with subCode 10003 is answered elsewhere too, by no one named.
    let coded = json!({ "body": { "callEnd": { "code": 487, "subCode": 10003 } } });
    assert_eq!(answered_elsewhere(&coded, None, known), Some(String::new()));
    // The screen off (ECS), or an end that says nothing of it: none.
    assert_eq!(
        answered_elsewhere(&by("8:orgid:ann", "Ann"), Some(false), known),
        None
    );
    let plain = json!({ "body": { "callEnd": { "code": 487, "subCode": 0 } } });
    assert_eq!(answered_elsewhere(&plain, None, known), None);
    assert_eq!(
        answered_elsewhere(&serde_json::Value::Null, None, known),
        None
    );
}

#[test]
fn only_a_call_queues_ringing_call_keeps_its_toast_saying_who_took_it() {
    let invite = |extra: serde_json::Value| {
        let mut n = json!({ "links": { "attach": "https://x" } });
        if let (Some(o), Some(e)) = (n.as_object_mut(), extra.as_object()) {
            o.extend(e.clone());
        }
        IncomingCall::parse(
            &json!({ "callNotification": n, "debugContent": { "callId": "q1" } }).to_string(),
        )
        .expect("an invitation")
    };
    let taken = json!({ "body": { "callEnd": {
        "acceptedElsewhereBy": { "id": "8:orgid:ann", "displayName": "Ann" }
    } } });
    let queue = invite(json!({ "applicationContent": {
        "details": { "id": "28:queue", "displayName": "Support" }
    } }));
    let toast: serde_json::Value =
        serde_json::from_str(&queue_call_taken_toast(&queue, &taken).expect("the queue's toast"))
            .unwrap();
    assert_eq!(
        toast["answered"],
        teams_cli::calling::call_toast::answered_line("Ann")
    );
    // Its toast as it rang, with the line added.
    let rang: serde_json::Value = serde_json::from_str(&incoming_toast_json(&queue)).unwrap();
    let mut without = toast.clone();
    without.as_object_mut().unwrap().remove("answered");
    assert_eq!(without, rang);
    // A queue call whose end doesn't say who took it, or anyone else's
    // call: its toast just goes.
    assert_eq!(queue_call_taken_toast(&queue, &json!({ "body": {} })), None);
    assert_eq!(queue_call_taken_toast(&invite(json!({})), &taken), None);
}

#[test]
fn a_second_call_has_a_tag_to_forget_only_while_another_waits_held() {
    assert_eq!(second_call_tag(&CallSlot::default()), None);
}

#[test]
fn the_window_ends_for_a_ringing_or_active_call_and_says_why() {
    let missed = CallEnd {
        missed: true,
        ..Default::default()
    };
    let plain = CallEnd::default();
    let ann = || Some("Ann".to_string());
    // A ringing call whose caller gave up: a missed call, the window ends.
    assert_eq!(
        end_shown(true, false, &missed, ann()),
        EndShown {
            missed: true,
            answered_elsewhere: None,
            end_window: true
        }
    );
    // The call we're in: answered elsewhere is said, a 487 isn't a missed
    // call.
    assert_eq!(
        end_shown(false, true, &missed, ann()),
        EndShown {
            missed: false,
            answered_elsewhere: ann(),
            end_window: true
        }
    );
    assert_eq!(
        end_shown(true, true, &plain, None),
        EndShown {
            missed: false,
            answered_elsewhere: None,
            end_window: true
        }
    );
    // Neither: nothing.
    assert_eq!(end_shown(false, false, &missed, ann()), EndShown::default());
}
