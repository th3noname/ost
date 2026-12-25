// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! What `start_tagged` decides around placing a call (TASK-0657.08): the
//! plan its target makes, the call's tag, participant and chain ids, the
//! events it takes as the answer while it rings, the links it keeps from
//! the service's create or join response, and the call it then holds.

use super::*;
use serde_json::{Value, json};
use std::sync::atomic::Ordering;

/// The conversation's links live under it.
const CONV: &str =
    "https://api.flightproxy.teams.microsoft.com/api/v2/ep/conv-usea-01.conv.skype.com/conv/c1";
/// The call controller's (our leg's) links.
const LEG: &str = "https://api.flightproxy.teams.microsoft.com/api/v2/cc/legs/l1";
const NOT_TEAMS: &str = "https://evil.example.com/conv/c1/x/";
const SURL: &str = "https://pub-ent-usea-01-t.trouter.teams.microsoft.com/v4/f/abc/x1234/";
const ME: &str = "8:orgid:11111111-2222-3333-4444-555555555555";
const EP: &str = "ep-1";
const TAG: &str = "a1b2c3d4e5f6";

fn l(name: &str) -> String {
    format!("{CONV}/{name}/")
}

fn leg(name: &str) -> String {
    format!("{LEG}/{name}/")
}

fn link(thread: &str, message: &str) -> MeetingLink {
    MeetingLink {
        thread_id: thread.into(),
        message_id: message.into(),
        organizer_id: Some("o1".into()),
        tenant_id: Some("t1".into()),
        meeting_data: None,
    }
}

fn kept(tag: &str, participant: &str) -> KeptConversation {
    KeptConversation {
        join_url: "https://teams.microsoft.com/l/meetup-join/main".into(),
        link: link("19:meeting_main@thread.v2", "0"),
        controller: CONV.into(),
        leave_link: None,
        participant_id: participant.into(),
        tag: tag.into(),
        meeting_data: None,
        me: json!({ "id": ME }),
        http: crate::auth::token_hosts::http_client(),
        skype_token: "skype".into(),
    }
}

fn params<'a>(thread_id: &'a str, chain_id: &'a str) -> signaling::ConversationCallParams<'a> {
    signaling::ConversationCallParams {
        ic3_token: "ic3",
        trouter_surl: SURL,
        caller_mri: ME,
        caller_display_name: "Test User",
        endpoint_id: EP,
        participant_id: "part-1",
        thread_id,
        chain_id,
        message_id: "msg-1",
        caller_oid: "11111111-2222-3333-4444-555555555555",
        tenant_id: "t1",
    }
}

#[test]
fn a_calls_target_plans_its_media_its_members_and_its_join() {
    let meeting = link("19:meeting_m@thread.v2", "0");
    let extras = signaling::CallExtras::default();
    let plan = |thread: &str, target: &Target<'_>| TargetPlan::of(thread, target, true);

    // A 1:1 call: its own video offer, nothing to join or ring.
    let person = plan("19:a_b@unq.gbl.spaces", &Target::Person("8:orgid:b", true));
    assert_eq!(person, TargetPlan::default());
    assert_eq!(
        plan("", &Target::PersonWith("8:orgid:b", &extras)),
        TargetPlan::default()
    );

    // A chat's Audio call and Meet now ring (or nudge) its members; Join
    // joins the call going on in it.
    for kind in [
        signaling::GroupCallKind::Ring,
        signaling::GroupCallKind::Huddle,
    ] {
        let p = plan("19:group@thread.v2", &Target::Group(kind));
        assert!(p.rings_members && p.meeting_media && !p.joins_ongoing);
    }
    let join = plan(
        "19:group@thread.v2",
        &Target::Group(signaling::GroupCallKind::Join),
    );
    assert!(join.joins_ongoing && !join.rings_members && !join.meeting_join);

    // A meeting: joined (its call may be going on), its message id kept.
    let m = plan(
        &meeting.thread_id,
        &Target::Meeting(&meeting, JoinHow::default()),
    );
    assert_eq!(
        m,
        TargetPlan {
            meeting_media: true,
            joins_ongoing: true,
            rings_members: false,
            meeting_message_id: Some("0".into()),
            preheat: false,
            without_audio: false,
            meeting_join: true,
        }
    );
    // Joined without audio, or preheated: held from its first frame.
    let quiet = JoinHow {
        without_audio: true,
        ..Default::default()
    };
    let m = plan(&meeting.thread_id, &Target::Meeting(&meeting, quiet));
    assert!(m.without_audio && !m.preheat);
    let p = plan(&meeting.thread_id, &Target::MeetingPreheat(&meeting, TAG));
    assert!(p.preheat && p.meeting_join && p.joins_ongoing && !p.without_audio);
    assert_eq!(p.meeting_message_id.as_deref(), Some("0"));

    // A meeting known only by its ID has no thread to look a call up in.
    let by_id = plan("", &Target::Meeting(&meeting, JoinHow::default()));
    assert!(by_id.meeting_join && !by_id.joins_ongoing);

    // A channel's Meet now is a new meeting: nothing going on to join.
    let channel = plan("19:c@thread.tacv2", &Target::ChannelMeeting("Sync", None));
    assert!(channel.meeting_media && !channel.joins_ongoing && !channel.meeting_join);

    // Without video built in, no call offers meeting media.
    let audio_only = TargetPlan::of(
        &meeting.thread_id,
        &Target::Meeting(&meeting, JoinHow::default()),
        false,
    );
    assert!(!audio_only.meeting_media && audio_only.meeting_join);
}

#[test]
fn going_back_to_the_kept_conversation_keeps_its_tag_and_participant() {
    let meeting = link("19:meeting_m@thread.v2", "0");
    let main = kept("feedfacecafe", "part-kept");
    let back = Target::Meeting(
        &meeting,
        JoinHow {
            kept: Some(&main),
            ..Default::default()
        },
    );
    // Its events and the call's are one call's; we're the participant we
    // were there, whatever tag the caller had in mind.
    assert_eq!(call_tag_for(&back, Some("other".into())), "feedfacecafe");
    assert_eq!(participant_id_for(&back), "part-kept");

    // A pre-join keeps the tag it was given.
    let preheat = Target::MeetingPreheat(&meeting, TAG);
    assert_eq!(call_tag_for(&preheat, Some("other".into())), TAG);

    // Any other call: the tag given, else a new one this run gave out.
    let fresh = Target::Meeting(&meeting, JoinHow::default());
    assert_eq!(call_tag_for(&fresh, Some("given".into())), "given");
    let new = call_tag_for(&fresh, None);
    assert_eq!(new.len(), 12);
    assert!(call_tag_issued(&new));
    // And a new participant each time.
    let (a, b) = (participant_id_for(&fresh), participant_id_for(&fresh));
    assert_ne!(a, b);
    assert!(uuid::Uuid::parse_str(&a).is_ok());
}

#[test]
fn a_call_going_on_lends_its_id_as_the_chain_id() {
    assert_eq!(chain_id_for(Some("call-1")), "call-1");
    // None going on (or one without an id): a new chain.
    for none in [None, Some("")] {
        let id = chain_id_for(none);
        assert!(uuid::Uuid::parse_str(&id).is_ok(), "{id}");
    }
    assert_ne!(chain_id_for(None), chain_id_for(None));
}

fn event(v: Value) -> String {
    v.to_string()
}

fn answer(tag: Option<&str>, body: Value) -> String {
    let mut v = json!({ "callAgentPath": "call/callAcceptance/", "body": body });
    if let Some(t) = tag {
        v["callTag"] = json!(t);
    }
    event(v)
}

#[test]
fn while_it_rings_only_this_calls_answer_answers_it() {
    let me = (ME, EP);
    let accepted = json!({ "callAcceptance": {
        "mediaContent": { "blob": "v=0 accepted" },
        "acceptedBy": { "displayName": "Ann" },
        "links": { "callLeg": leg("callLeg"), "end": leg("end") } } });
    let mut early = None;

    // Another call's answer (the meeting we're moving out of) is skipped.
    assert!(
        waiting_step(
            &answer(Some("0ther0ther00"), accepted.clone()),
            TAG,
            false,
            me,
            &mut early
        )
        .is_none()
    );
    // Neither an answer nor an end: still ringing.
    assert!(waiting_step(&event(json!({ "body": {} })), TAG, false, me, &mut early).is_none());

    // Ours (tagged, or untagged) answers the call with its links.
    for tag in [Some(TAG), None] {
        let a = waiting_step(&answer(tag, accepted.clone()), TAG, false, me, &mut early)
            .expect("answered")
            .expect("not a failure");
        assert_eq!(a.sdp, "v=0 accepted");
        assert_eq!(a.answered_by.as_deref(), Some("Ann"));
        assert_eq!(a.call_leg, Some(leg("callLeg")));
        assert_eq!(a.end, Some(leg("end")));
        assert!(!a.streaming);
    }
}

#[test]
fn an_early_answer_waits_for_the_acceptance_and_lends_it_its_media() {
    let me = (ME, EP);
    let mut early = None;
    let media_answer = json!({ "mediaAnswer": { "mediaContent": { "blob": "v=0 early" } } });
    // The callee still rings: no answer yet.
    assert!(waiting_step(&answer(Some(TAG), media_answer), TAG, false, me, &mut early).is_none());
    assert!(early.is_some());
    // The acceptance without SDP of its own keeps the early answer's.
    let accepted = json!({ "callAcceptance": { "links": { "callLeg": leg("callLeg") } } });
    let a = waiting_step(&answer(Some(TAG), accepted), TAG, false, me, &mut early)
        .unwrap()
        .unwrap();
    assert_eq!(a.sdp, "v=0 early");
    assert_eq!(a.call_leg, Some(leg("callLeg")));
    assert!(early.is_none());
}

#[test]
fn a_call_declined_or_ended_before_its_answer_fails_with_why() {
    let me = (ME, EP);
    let mut early = None;
    let declined = answer(Some(TAG), json!({ "sessionRejection": { "code": 603 } }));
    let e = waiting_step(&declined, TAG, false, me, &mut early)
        .unwrap()
        .err()
        .expect("a failure");
    assert!(e.to_string().starts_with("Call declined"), "{e}");
    assert!(e.downcast_ref::<CallEnded>().is_none());

    // An end keeps its code, so the call's failure can be told apart (a
    // breakout room's join that isn't allowed, a lobby's denial).
    let ended = event(json!({ "callAgentPath": "call/end/", "callTag": TAG,
        "body": { "callEnd": { "code": 403, "subCode": 5854, "phrase": "Denied" } } }));
    let e = waiting_step(&ended, TAG, true, me, &mut early)
        .unwrap()
        .err()
        .expect("a failure");
    let end = e.downcast_ref::<CallEnded>().expect("the call's end");
    assert_eq!((end.code, end.sub_code), (403, 5854));
    assert_eq!(end.phrase, "Denied");

    // Another call's end ends nothing here.
    let theirs = ended.replace(TAG, "0ther0ther00");
    assert!(waiting_step(&theirs, TAG, true, me, &mut early).is_none());
}

/// A roster with our endpoint in the meeting's stream (`stream`) or its
/// stream's lobby (`streamLobby`), and a provider's HLS stream.
fn town_hall_roster(lobby: bool, url: &str) -> Value {
    let ours = if lobby {
        json!({ "streamLobby": {} })
    } else {
        json!({ "stream": {} })
    };
    json!({ "callAgentPath": "conversation/rosterUpdate/", "callTag": TAG, "body": { "participants": {
        ME: { "endpoints": { EP: ours } },
        "28:provider": { "endpoints": { "p1": { "streamInformation": { "streams": [
            { "urls": [url], "isPrimary": true, "deliveryPipelineType": "Middle Lane HLS Network" }
        ] } } } }
    } } })
}

#[test]
fn a_town_hall_attendee_is_answered_by_the_roster_that_streams_to_them() {
    let me = (ME, EP);
    let mut early = None;
    let roster = town_hall_roster(true, "https://stream.example/a.m3u8");
    let a = waiting_step(&event(roster.clone()), TAG, true, me, &mut early)
        .unwrap()
        .unwrap();
    assert!(a.streaming && a.in_lobby);
    assert_eq!(a.stream_roster.as_ref(), Some(&roster));
    assert!(a.sdp.is_empty());

    let watching = town_hall_roster(false, "https://stream.example/a.m3u8");
    let a = waiting_step(&event(watching), TAG, true, me, &mut early)
        .unwrap()
        .unwrap();
    assert!(a.streaming && !a.in_lobby);

    // Only a meeting's join is answered so; and only when the roster puts
    // our own endpoint in the stream.
    assert!(waiting_step(&event(roster.clone()), TAG, false, me, &mut early).is_none());
    assert!(waiting_step(&event(roster.clone()), TAG, true, (ME, "ep-2"), &mut early).is_none());
    assert!(streaming_acceptance(&roster, "8:orgid:someone-else", EP).is_none());
}

/// A meeting's join response, its links and details under
/// `conversationResponse` (as Teams' join answers), every link its own.
fn join_response() -> Value {
    let names = [
        "leave",
        "publishState",
        "removeState",
        "getAllParticipants",
        "admit",
        "admitAll",
        "removeParticipant",
        "mute",
        "unmute",
        "updateEndpointMetadata",
        "addParticipant",
        "updateMeetingStates",
        "addParticipantAndModality",
        "addModality",
        "sendMessage",
        "updateEndpointState",
        "updateParticipantProperties",
        "updateParticipantRole",
        "updateMeetingSettings",
        "joinMeetingGroup",
        "leaveMeetingGroup",
        "updateMeetingLiveState",
        "setMeetingLayout",
    ];
    let links: serde_json::Map<String, Value> =
        names.iter().map(|n| (n.to_string(), json!(l(n)))).collect();
    json!({ "conversationResponse": {
        "links": links,
        "conversationController": CONV,
        "activeModalities": { "groupChat": {
            "threadId": "19:meeting_m@thread.v2",
            "messageId": "1700000000000",
            "lobbyThreadId": "19:lobby_m@thread.v2" } },
        "meetingDetails": {
            "joinUrl": "https://teams.microsoft.com/l/meetup-join/m",
            "shortJoinUrl": "https://teams.microsoft.com/meet/123?p=x" },
        "state": { "isMeetingActivated": false },
        "roster": { "participants": { ME: { "endpoints": { EP: { "lobby": {} } } } } }
    } })
}

#[test]
fn each_link_the_call_keeps_comes_from_its_own_name() {
    let body = join_response().to_string();
    let c = CallLinks::read(&body, true, None);
    assert_eq!(c.leave_url, Some(l("leave")));
    assert_eq!(
        c.state_links,
        (Some(l("publishState")), Some(l("removeState")))
    );
    assert_eq!(c.all_participants, Some(l("getAllParticipants")));
    assert_eq!(c.admit_links, (Some(l("admit")), Some(l("admitAll"))));
    assert_eq!(c.remove_link, Some(l("removeParticipant")));
    assert_eq!(c.mute_link, Some(l("mute")));
    assert_eq!(c.unmute_link, Some(l("unmute")));
    assert_eq!(c.metadata_link, Some(l("updateEndpointMetadata")));
    assert_eq!(c.add_participant_link, Some(l("addParticipant")));
    assert_eq!(c.meeting_states_link, Some(l("updateMeetingStates")));
    assert_eq!(c.add_modality_link, Some(l("addParticipantAndModality")));
    assert_eq!(c.content_link, Some(l("addModality")));
    assert_eq!(c.message_link, Some(l("sendMessage")));
    assert_eq!(c.properties_link, Some(l("updateParticipantProperties")));
    assert_eq!(c.role_link, Some(l("updateParticipantRole")));
    assert_eq!(c.settings_link, Some(l("updateMeetingSettings")));
    let (state, seq) = c.endpoint_state.as_ref().unwrap();
    assert_eq!(state, &l("updateEndpointState"));
    assert_eq!(seq.load(Ordering::Relaxed), 0);
    assert_eq!(c.controller.as_deref(), Some(CONV));
    // The short link is the one shared, as Teams shares it.
    assert_eq!(
        c.invite_url.as_deref(),
        Some("https://teams.microsoft.com/meet/123?p=x")
    );
    assert_eq!(c.lobby_thread.as_deref(), Some("19:lobby_m@thread.v2"));
    // The call's group message: the chat's, unless the meeting's link
    // named its own.
    assert_eq!(c.group_message_id.as_deref(), Some("1700000000000"));
    let named = CallLinks::read(&body, true, Some("0".into()));
    assert_eq!(named.group_message_id.as_deref(), Some("0"));

    // Links off Teams' service hosts aren't kept.
    let mut odd = join_response();
    odd["conversationResponse"]["links"]["mute"] = json!(NOT_TEAMS);
    odd["conversationResponse"]["conversationController"] = json!(NOT_TEAMS);
    let c = CallLinks::read(&odd.to_string(), true, None);
    assert_eq!(c.mute_link, None);
    assert_eq!(c.controller, None);
    assert_eq!(c.unmute_link, Some(l("unmute")));

    // A 1:1 call's create response, links at its top: read alike.
    let top = json!({ "links": { "leave": l("leave"), "mute": l("mute") } }).to_string();
    let c = CallLinks::read(&top, false, None);
    assert_eq!(
        (c.leave_url, c.mute_link),
        (Some(l("leave")), Some(l("mute")))
    );
    assert_eq!(c.group_message_id, None);
    assert_eq!(c.endpoint_state.map(|(s, _)| s), None);

    // Nothing to read: no links, and the call goes on without them.
    let none = CallLinks::read("not json", true, None);
    assert!(none.leave_url.is_none() && none.controller.is_none() && none.capability.is_none());
}

fn answered_with(
    body: &str,
    thread_id: &str,
    acceptance: Acceptance,
    meeting_media: bool,
    preheat: bool,
) -> OutgoingCall {
    let p = params(thread_id, "chain-1");
    Placed {
        response: body,
        params: &p,
        call_tag: TAG.into(),
        http: crate::auth::token_hosts::http_client(),
        skype_token: "skype".into(),
        meeting_media,
        preheat,
        links: CallLinks::read(body, true, None),
        registered: serde_json::Value::Null,
    }
    .answered(acceptance, None)
}

fn acceptance() -> Acceptance {
    Acceptance {
        sdp: "v=0".into(),
        call_leg: Some(leg("callLeg")),
        end: Some(leg("end")),
        hold: Some(leg("hold")),
        transfer: Some(leg("transfer")),
        replace: Some(leg("replace")),
        answered_by: Some("Ann".into()),
        renegotiation: Some(leg("mediaRenegotiation")),
        media_descriptions: Some(l("updateMediaDescriptions")),
        ..Default::default()
    }
}

#[test]
fn the_answered_call_holds_the_answers_links_and_the_joins_state() {
    let body = join_response().to_string();
    let c = answered_with(&body, "19:meeting_m@thread.v2", acceptance(), true, false);
    // The callee's answer: our leg, its end, hold and transfer.
    assert_eq!(c.call_leg, Some(leg("callLeg")));
    assert_eq!(c.end_url, Some(leg("end")));
    assert_eq!(c.hold_link, Some(leg("hold")));
    assert_eq!(c.transfer_link, Some(leg("transfer")));
    assert_eq!(c.replace_link, Some(leg("replace")));
    assert_eq!(c.answered_by.as_deref(), Some("Ann"));
    assert_eq!(c.renegotiation_link, Some(leg("mediaRenegotiation")));
    // A meeting's media descriptions, numbered from 1.
    let (d, seq) = c.media_descriptions.as_ref().unwrap();
    assert_eq!(d, &l("updateMediaDescriptions"));
    assert_eq!(seq.load(Ordering::Relaxed), 1);
    // The join's links, as read.
    assert_eq!(c.leave_link, Some(l("leave")));
    assert_eq!(c.mute_link, Some(l("mute")));
    assert_eq!(
        c.group_links,
        (Some(l("joinMeetingGroup")), Some(l("leaveMeetingGroup")))
    );
    assert_eq!(c.live_state_link, Some(l("updateMeetingLiveState")));
    assert_eq!(c.layout_link, Some(l("setMeetingLayout")));
    // The call's ids, and us in it.
    assert_eq!(c.call_id, "chain-1");
    assert_eq!(c.call_tag, TAG);
    assert_eq!(c.thread_id, "19:meeting_m@thread.v2");
    assert_eq!(
        c.me.0,
        json!({ "id": ME, "displayName": "Test User", "endpointId": EP,
            "participantId": "part-1", "languageId": "en-US" })
    );
    assert_eq!(
        c.me.1,
        signaling::trouter_callback(SURL, EP, "call/mediaAcknowledgement/")
    );
    assert_eq!(c.callbacks, (SURL.to_string(), EP.to_string()));
    // The meeting hasn't started (isMeetingActivated false), and its
    // roster holds our endpoint in the lobby.
    assert!(!c.meeting_started);
    assert!(c.in_lobby);
    assert_eq!(
        c.joined_details,
        Some(
            json!({ "meetingDetails": join_response()["conversationResponse"]["meetingDetails"] })
        )
    );
    assert!(!c.preheated && !c.streaming && c.stream.is_none());
    assert!(c.media.is_none());
}

#[test]
fn the_answered_call_keeps_only_what_its_kind_and_teams_hosts_allow() {
    // A 1:1 call (no meeting media) keeps no media descriptions; a
    // renegotiation link off Teams' hosts isn't kept.
    let mut a = acceptance();
    a.renegotiation = Some(NOT_TEAMS.into());
    let body = json!({ "links": { "leave": l("leave") } }).to_string();
    let c = answered_with(&body, "19:a_b@unq.gbl.spaces", a, false, false);
    assert!(c.media_descriptions.is_none());
    assert_eq!(c.renegotiation_link, None);
    // No meeting state: counted as started; no roster: not in a lobby.
    assert!(c.meeting_started);
    assert!(!c.in_lobby);
    assert_eq!(c.joined_details, None);
    assert_eq!(c.thread_id, "19:a_b@unq.gbl.spaces");

    // Preheated: so noted.
    let c = answered_with(&body, "19:a_b@unq.gbl.spaces", acceptance(), true, true);
    assert!(c.preheated);
}

#[test]
fn a_meeting_joined_by_its_id_takes_its_chat_from_the_join() {
    let body = join_response().to_string();
    let c = answered_with(&body, "", acceptance(), true, false);
    assert_eq!(c.thread_id, "19:meeting_m@thread.v2");

    // Only a chat thread is taken (19:…); anything else leaves it unknown.
    let mut odd = join_response();
    odd["conversationResponse"]["activeModalities"]["groupChat"]["threadId"] = json!("48:notes");
    let c = answered_with(&odd.to_string(), "", acceptance(), true, false);
    assert_eq!(c.thread_id, "");

    // A thread already known stays.
    let c = answered_with(&body, "19:known@thread.v2", acceptance(), true, false);
    assert_eq!(c.thread_id, "19:known@thread.v2");
}

#[test]
fn a_streamed_meeting_plays_the_stream_of_the_roster_that_put_us_in_it() {
    let roster = town_hall_roster(false, "https://stream.example/roster.m3u8");
    let a = streaming_acceptance(&roster, ME, EP).unwrap();
    // The join response names another stream: the roster's is played.
    let mut join = join_response();
    join["conversationResponse"]["roster"] = json!({ "participants": town_hall_roster(false, "https://stream.example/join.m3u8")["body"]["participants"] });
    let c = answered_with(&join.to_string(), "19:meeting_m@thread.v2", a, true, false);
    assert!(c.streaming);
    assert_eq!(
        c.stream.as_ref().and_then(|s| s.url()),
        Some("https://stream.example/roster.m3u8")
    );

    // Put in the stream by the join itself: the join's stream.
    let mut a = streaming_acceptance(&join, ME, EP).unwrap();
    assert!(a.streaming);
    a.stream_roster = None;
    let c = answered_with(&join.to_string(), "19:meeting_m@thread.v2", a, true, false);
    assert_eq!(
        c.stream.as_ref().and_then(|s| s.url()),
        Some("https://stream.example/join.m3u8")
    );
}
