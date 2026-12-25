// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! An answered call's requests to the conversation and call controller
//! (outgoing.rs), driven through the local HTTPS test server
//! (src/test_support.rs): what each action sends where, with which
//! headers, how answers and failures are read, and what the call then
//! knows. The call is built as `start_tagged` builds it, with every link
//! pointing at the test server and no media.

use super::super::meeting_options;
use super::*;
use crate::test_support::{ME_OID, MockServer, Reply, Request, signed_in_config};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicU64};

/// The conversation's links live under it (each `…/<name>/`, so none is a
/// prefix of another).
const CONV: &str =
    "https://api.flightproxy.teams.microsoft.com/api/v2/ep/conv-usea-01.conv.skype.com/conv/c1";
/// The call controller's (our leg's) links.
const LEG: &str = "https://api.flightproxy.teams.microsoft.com/api/v2/cc/legs/l1";
/// Our Trouter callback base and endpoint.
const SURL: &str = "https://pub-ent-usea-01-t.trouter.teams.microsoft.com/v4/f/abc/x1234/";
const EP: &str = "ep-1";
const CALL_ID: &str = "chain-1";
const NOT_TEAMS: &str = "https://evil.example.com/conv/c1/x/";

fn l(name: &str) -> String {
    format!("{CONV}/{name}/")
}

fn leg(name: &str) -> String {
    format!("{LEG}/{name}/")
}

fn cb(path: &str) -> String {
    signaling::trouter_callback(SURL, EP, path)
}

fn me_mri() -> String {
    format!("8:orgid:{ME_OID}")
}

fn me() -> Value {
    json!({
        "id": me_mri(),
        "displayName": "Test User",
        "endpointId": EP,
        "participantId": "part-1",
        "languageId": "en-US",
    })
}

/// A meeting call with every link, as the join response gives them. Call
/// after [`MockServer::start`] (its client goes to the server).
fn call() -> OutgoingCall {
    OutgoingCall {
        http: crate::auth::token_hosts::http_client(),
        media_descriptions: Some((l("updateMediaDescriptions"), AtomicU64::new(1))),
        leg_move: LegMove::default(),
        call_id: CALL_ID.into(),
        call_tag: "1234".into(),
        tags: MediaTags::default(),
        joined_roster: Vec::new(),
        joined_compliance: Vec::new(),
        reduced_bots: Vec::new(),
        departed_bots: Vec::new(),
        skype_token: "test-skype".into(),
        end_url: Some(leg("end")),
        call_leg: Some(leg("callLeg")),
        media: None,
        me: (me(), cb("call/mediaAcknowledgement/")),
        callbacks: (SURL.into(), EP.into()),
        hold_link: Some(leg("hold")),
        resume_link: None,
        transfer_link: Some(leg("transfer")),
        replace_link: Some(leg("replace")),
        answered_by: Some("Callee".into()),
        renegotiation_link: Some(leg("mediaRenegotiation")),
        remote_legs: std::collections::HashMap::new(),
        state_links: (Some(l("publishState")), Some(l("removeState"))),
        hand: None,
        sign_state_id: None,
        state_seq: 0,
        all_participants: Some(l("getAllParticipants")),
        admit_links: (Some(l("admit")), Some(l("admitAll"))),
        remove_link: Some(l("removeParticipant")),
        properties_link: Some(l("updateParticipantProperties")),
        role_link: Some(l("updateParticipantRole")),
        settings_link: Some(l("updateMeetingSettings")),
        notification_link: Some(l("notificationLinks")),
        registered: json!({
            "roster": { "type": "Delta", "rosterUpdate": cb("conversation/rosterUpdate/") },
            "links": {
                "conversationEnd": cb("conversation/conversationEnd/"),
                "conversationUpdate": cb("conversation/conversationUpdate/"),
            },
        }),
        relinked: Relinked::at((SURL.into(), EP.into())),
        group_links: (Some(l("joinMeetingGroup")), Some(l("leaveMeetingGroup"))),
        interpretation: Default::default(),
        capability: Default::default(),
        recorder: Default::default(),
        ai_indicator: false,
        recording_consent: Default::default(),
        meet_now: false,
        meeting_info: None,
        artifacts_link: Some(l("getArtifacts")),
        controller: Some(CONV.into()),
        invite_url: Some("https://teams.microsoft.com/meet/123?p=x".into()),
        mute_link: Some(l("mute")),
        metadata_link: Some(l("updateEndpointMetadata")),
        add_participant_link: Some(l("addParticipant")),
        meeting_states_link: Some(l("updateMeetingStates")),
        event: Default::default(),
        live_state_link: Some(l("updateMeetingLiveState")),
        layout_link: Some(l("setMeetingLayout")),
        layout_seq: 0,
        add_modality_link: Some(l("addParticipantAndModality")),
        content_link: Some(l("addModality")),
        my_content: None,
        joined_content: Default::default(),
        dial_in: None,
        phone_audio: Default::default(),
        call_me: None,
        room_pending: None,
        invited: Vec::new(),
        group_call: false,
        group_message_id: None,
        timers: Default::default(),
        notes: Default::default(),
        notes_organizer: format!("org-oid@{}", crate::test_support::TENANT),
        thread_id: "19:meeting_abc@thread.v2".into(),
        lobby_thread: None,
        unmute_link: Some(l("unmute")),
        server_muted: AtomicBool::new(false),
        message_link: Some(l("sendMessage")),
        endpoint_state: Some((l("updateEndpointState"), AtomicU64::new(0))),
        in_lobby: false,
        meeting_started: true,
        leave_link: Some(l("leave")),
        streaming: false,
        stream: None,
        preheated: false,
        joined_details: None,
        join_checks: Default::default(),
        ops: Default::default(),
    }
}

/// A server with a signed-in user whose conversation links all answer
/// 200 `{}`.
fn server() -> MockServer {
    let server = MockServer::start();
    server.sign_in();
    for m in ["POST", "PUT", "DELETE"] {
        server.json(m, CONV, 200, json!({}));
        server.json(m, LEG, 200, json!({}));
    }
    server
}

/// The one request sent to `prefix`.
fn only(server: &MockServer, prefix: &str) -> Request {
    let sent = server.requests_to(prefix);
    assert_eq!(sent.len(), 1, "requests to {prefix}: {sent:?}");
    sent.into_iter().next().unwrap()
}

/// A conversation request signed as Teams' calling stack signs it.
fn assert_ic3(req: &Request) {
    assert_eq!(req.header("authorization"), Some("Bearer test-ic3"));
    assert_eq!(req.header("x-ms-migration"), Some("True"));
    assert_eq!(req.header("x-skypetoken"), None);
}

/// A calling request with the IC3 token as its bearer (no migration
/// header: these go straight to the call, not through the Skype token's
/// stand-in).
fn assert_bearer(req: &Request) {
    assert_eq!(req.header("authorization"), Some("Bearer test-ic3"));
    assert_eq!(req.header("x-skypetoken"), None);
}

/// A request carrying Teams' per-call headers (chain and message ids…).
fn assert_call_headers(req: &Request) {
    assert_eq!(req.header("x-microsoft-skype-chain-id"), Some(CALL_ID));
    assert!(req.header("x-microsoft-skype-message-id").is_some());
    assert_eq!(
        req.header("x-microsoft-skype-client"),
        Some(signaling::SKYPE_CLIENT_HEADER)
    );
    assert_eq!(
        req.header("ms-teams-partition"),
        Some(signaling::TEAMS_PARTITION)
    );
    assert_eq!(req.header("ms-teams-region"), Some(signaling::TEAMS_REGION));
    assert_eq!(req.header("ms-teams-ring"), Some(signaling::TEAMS_RING));
}

fn err_text<T>(r: Result<T>) -> String {
    match r {
        Ok(_) => panic!("expected an error"),
        Err(e) => format!("{e:#}"),
    }
}

// --- How conversation requests are sent ---------------------------------

#[tokio::test]
async fn conversation_requests_carry_the_ic3_token_and_fall_back_to_the_skype_token() {
    let server = server();
    server.sequence(
        "POST",
        &l("removeParticipant"),
        vec![Reply::status(401), Reply::json(200, json!({}))],
    );
    call().remove("8:orgid:x", "X").await.unwrap();
    let sent = server.requests_to(&l("removeParticipant"));
    assert_eq!(sent.len(), 2);
    assert_ic3(&sent[0]);
    // Refused: the same request again with the Skype token only.
    assert_eq!(sent[1].header("x-skypetoken"), Some("test-skype"));
    assert_eq!(sent[1].header("authorization"), None);
    assert_eq!(sent[1].json(), sent[0].json());
}

#[tokio::test]
async fn a_failed_conversation_request_names_its_status_and_a_foreign_link_is_refused() {
    let server = server();
    server.on("POST", &l("removeParticipant"), |_| {
        Reply::text(500, "secret detail")
    });
    let e = err_text(call().remove("8:orgid:x", "X").await);
    assert!(e.contains("Remove failed: HTTP 500"), "{e}");
    assert!(!e.contains("secret detail"), "{e}");

    let mut c = call();
    c.remove_link = Some(NOT_TEAMS.into());
    let e = err_text(c.remove("8:orgid:x", "X").await);
    assert!(e.contains("not a Teams service link"), "{e}");
    assert!(server.requests_to("https://evil.example.com").is_empty());
}

#[tokio::test]
async fn an_empty_or_non_json_answer_reads_as_null() {
    let server = server();
    server.on("POST", &l("publishState"), |_| Reply::text(200, "accepted"));
    let mut c = call();
    // No state id in a non-JSON answer: the hand stays unknown.
    c.raise_hand(true).await.unwrap();
    assert_eq!(c.hand, None);
}

// --- Mute and the endpoint state -----------------------------------------

#[tokio::test]
async fn muting_posts_the_endpoint_state_with_a_rising_sequence_number() {
    let server = server();
    let c = call();
    c.publish_mute(true).await.unwrap();
    c.publish_mute(false).await.unwrap();
    let sent = server.requests_to(&l("updateEndpointState"));
    assert_eq!(sent.len(), 2);
    assert_ic3(&sent[0]);
    assert_eq!(sent[0].json(), endpoint_state_body(&me(), true, 1));
    assert_eq!(sent[1].json(), endpoint_state_body(&me(), false, 2));
    assert!(server.requests_to(&l("unmute")).is_empty());
}

/// A transfer's new call taking over a muted call (TASK-0570): its media
/// sends silence from the start of the take-over, and the conversation is
/// told it's muted. Taking over an unmuted call leaves the mic live and
/// tells nobody.
#[cfg(feature = "audio")]
#[tokio::test]
async fn a_call_taking_over_a_muted_call_sends_silence_and_says_so() {
    use super::super::webrtc_audio::session_tests as media;
    let server = server();
    let (da, db) = (media::give_devices(), media::give_devices());
    let (la, lb) = (media::local(1, false).await, media::local(2, false).await);
    let offer_sdp = la.offer_sdp();
    let answer_sdp = lb.answer_sdp(&WebRtcOffer::parse(&offer_sdp).unwrap());
    let (a, b) = media::call(la, lb, &offer_sdp, &answer_sdp).await;
    // The new call carries A's side; B is the transfer target.
    let mut c = call();
    c.media = Some(a);
    // Live before the take-over (as a fresh session starts).
    assert!(media::hear_tone(&da.mic, &db.speaker).await > 1000.0);

    c.take_over_mute(true).await.unwrap();
    assert!(c.is_muted());
    let state = only(&server, &l("updateEndpointState"));
    assert_eq!(state.json(), endpoint_state_body(&me(), true, 1));
    // What the mic hears now plays quiet at B (after what was in flight).
    for n in 0..15 {
        da.mic.send(media::tone(n)).unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    while db.speaker.try_recv().is_ok() {}
    for n in 0..10 {
        da.mic.send(media::tone(n)).unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let levels: Vec<f64> = db.speaker.try_iter().map(|f| media::rms(&f)).collect();
    assert!(!levels.is_empty());
    assert!(levels.iter().all(|&l| l < 500.0), "{levels:?}");

    // Taking over an unmuted call: the mic stays live, nothing is sent.
    c.take_over_mute(false).await.unwrap();
    assert!(!c.is_muted());
    assert_eq!(server.requests_to(&l("updateEndpointState")).len(), 1);
    assert!(media::hear_tone(&da.mic, &db.speaker).await > 1000.0);
    drop(b);
}

#[tokio::test]
async fn unmuting_after_the_meeting_muted_us_asks_the_meeting() {
    let server = server();
    let c = call();
    c.set_server_muted(true);
    assert!(c.is_server_muted());
    c.publish_mute(false).await.unwrap();
    let req = only(&server, &l("unmute"));
    assert_eq!(req.json(), json!({ "from": me(), "mediaTypes": ["audio"] }));
    assert!(server.requests_to(&l("updateEndpointState")).is_empty());
    // Muting again goes in our endpoint state, server mute or not.
    c.publish_mute(true).await.unwrap();
    assert_eq!(server.requests_to(&l("updateEndpointState")).len(), 1);
}

#[tokio::test]
async fn without_an_endpoint_state_link_mute_stays_local() {
    let server = server();
    let mut c = call();
    c.endpoint_state = None;
    c.publish_mute(true).await.unwrap();
    assert!(server.requests().is_empty());
    // No media: nothing is muted or held here.
    c.set_muted(true);
    assert!(!c.is_muted());
    assert!(!c.has_audio());
}

/// A meeting joined without audio (unmuted) stays without audio after a
/// hold held only here and its resume (a call waiting, TASK-1126): the
/// resume brings nothing back; only turning the audio on does.
#[cfg(feature = "audio")]
#[tokio::test]
async fn a_meeting_joined_without_audio_stays_without_audio_after_a_hold() {
    use super::super::webrtc_audio::session_tests as media;
    let _server = server();
    let (da, db) = (media::give_devices(), media::give_devices());
    let (mut la, lb) = (media::local(31, false).await, media::local(32, false).await);
    la.start_held = true; // preheated
    let offer_sdp = la.offer_sdp();
    let answer_sdp = lb.answer_sdp(&WebRtcOffer::parse(&offer_sdp).unwrap());
    let (a, _b) = media::call(la, lb, &offer_sdp, &answer_sdp).await;
    let mut c = call();
    c.media = Some(a);
    c.preheated = true;
    c.join_preheated(false, false).await.unwrap();
    assert!(c.is_no_audio() && !c.is_held() && !c.is_muted());
    // Held here for a waiting call, then resumed (ours alone).
    c.set_held(true);
    c.hold(false).await.unwrap();
    assert!(c.is_no_audio() && !c.is_held());
    tokio::time::sleep(std::time::Duration::from_millis(60)).await;
    while db.speaker.try_recv().is_ok() {}
    while da.speaker.try_recv().is_ok() {}
    for n in 0..25 {
        da.mic.send(media::tone(n)).unwrap();
        db.mic.send(media::tone(n)).unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let at_b: Vec<f64> = db.speaker.try_iter().map(|f| media::rms(&f)).collect();
    let played_here = da.speaker.try_iter().count();
    assert!(
        at_b.iter().all(|&l| l < 500.0) && played_here == 0,
        "the other side's levels {at_b:?}; frames played here {played_here}"
    );
    // The audio turned on: both ways again.
    c.set_no_audio(false);
    assert!(media::hear_tone(&da.mic, &db.speaker).await > 1000.0);
    assert!(media::hear_tone(&db.mic, &da.speaker).await > 1000.0);
}

/// A preheated meeting joined with or without audio, its media against
/// another session (TASK-1126; the test's mock server up first).
#[cfg(feature = "audio")]
async fn joined_meeting(
    with_audio: bool,
) -> (
    OutgoingCall,
    super::super::webrtc_audio::session_tests::Devices,
    super::super::webrtc_audio::session_tests::Devices,
    super::super::webrtc_audio::WebRtcAudioSession,
) {
    use super::super::webrtc_audio::session_tests as media;
    let (da, db) = (media::give_devices(), media::give_devices());
    let (mut la, lb) = (media::local(33, false).await, media::local(34, false).await);
    la.start_held = true; // preheated
    let offer_sdp = la.offer_sdp();
    let answer_sdp = lb.answer_sdp(&WebRtcOffer::parse(&offer_sdp).unwrap());
    let (a, b) = media::call(la, lb, &offer_sdp, &answer_sdp).await;
    let mut c = call();
    c.media = Some(a);
    c.preheated = true;
    c.join_preheated(false, with_audio).await.unwrap();
    (c, da, db, b)
}

/// Nothing of the call's audio goes either way: what the other side
/// hears of our mic stays silent and nothing is played here.
#[cfg(feature = "audio")]
async fn assert_no_audio_either_way(
    da: &super::super::webrtc_audio::session_tests::Devices,
    db: &super::super::webrtc_audio::session_tests::Devices,
    what: &str,
) {
    use super::super::webrtc_audio::session_tests as media;
    tokio::time::sleep(std::time::Duration::from_millis(60)).await;
    while db.speaker.try_recv().is_ok() {}
    while da.speaker.try_recv().is_ok() {}
    for n in 0..25 {
        da.mic.send(media::tone(n)).unwrap();
        db.mic.send(media::tone(n)).unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let at_b: Vec<f64> = db.speaker.try_iter().map(|f| media::rms(&f)).collect();
    let played_here = da.speaker.try_iter().count();
    assert!(
        at_b.iter().all(|&l| l < 500.0) && played_here == 0,
        "{what}: the other side's levels {at_b:?}; frames played here {played_here}"
    );
}

/// The call's audio goes both ways (each waits until a tone is heard).
#[cfg(feature = "audio")]
async fn assert_audio_both_ways(
    da: &super::super::webrtc_audio::session_tests::Devices,
    db: &super::super::webrtc_audio::session_tests::Devices,
) {
    use super::super::webrtc_audio::session_tests as media;
    assert!(media::hear_tone(&da.mic, &db.speaker).await > 1000.0);
    assert!(media::hear_tone(&db.mic, &da.speaker).await > 1000.0);
}

/// Nothing of our mic reaches the other side (`what` says why it should
/// have been silent), with a tone in our mic all along.
#[cfg(feature = "audio")]
async fn assert_mic_silent(
    da: &super::super::webrtc_audio::session_tests::Devices,
    db: &super::super::webrtc_audio::session_tests::Devices,
    what: &str,
) {
    use super::super::webrtc_audio::session_tests as media;
    tokio::time::sleep(std::time::Duration::from_millis(60)).await;
    while db.speaker.try_recv().is_ok() {}
    for n in 0..25 {
        da.mic.send(media::tone(n)).unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let at_b: Vec<f64> = db.speaker.try_iter().map(|f| media::rms(&f)).collect();
    assert!(
        at_b.iter().all(|&l| l < 500.0),
        "{what}: the other side's levels {at_b:?}"
    );
}

/// TASK-1131: a preheated join (how most meetings are joined) keeps a
/// mute made while its join was on its way (a headset's): the call's own
/// flag was set to the pre-join's mic before, and the join tells the
/// meeting and sets nothing over it; nothing of the mic goes out once it's
/// out of the preheat's hold.
#[cfg(feature = "audio")]
#[tokio::test]
async fn a_preheated_join_keeps_a_mute_made_while_it_was_on_its_way() {
    use super::super::webrtc_audio::session_tests as media;
    let server = server();
    let (da, db) = (media::give_devices(), media::give_devices());
    let (mut la, lb) = (media::local(71, false).await, media::local(72, false).await);
    la.start_held = true; // preheated
    let offer_sdp = la.offer_sdp();
    let answer_sdp = lb.answer_sdp(&WebRtcOffer::parse(&offer_sdp).unwrap());
    let (a, _b) = media::call(la, lb, &offer_sdp, &answer_sdp).await;
    let mut c = call();
    c.media = Some(a);
    c.preheated = true;
    // The pre-join's mic on, then the click while the join goes out.
    let flag = c.mute_flag().unwrap();
    flag.store(false, std::sync::atomic::Ordering::SeqCst);
    flag.store(true, std::sync::atomic::Ordering::SeqCst);
    c.join_preheated_as_set(true, None).await.unwrap();
    assert!(c.is_muted(), "the join set the mute over the click");
    let state = only(&server, &l("updateEndpointState"));
    assert_eq!(state.json(), preheat_join_body(&me(), true, 1));
    assert_mic_silent(&da, &db, "joined, muted while the join was on its way").await;
}

/// TASK-1131 (iii): unmuted in the main meeting, into a room (the main
/// meeting held, its own mute still off), muted in the room, back: the
/// main meeting takes the window's mute before it's resumed, so nothing of
/// our mic reaches it, and the call says muted as the window does.
#[cfg(feature = "audio")]
#[tokio::test]
async fn back_from_a_room_muted_there_the_meeting_is_muted() {
    let _server = server();
    let (c, da, db, _b) = joined_meeting(true).await;
    assert!(!c.is_muted());
    c.set_held(true);
    c.shown_again(Some(true), Some(true), true);
    assert!(!c.is_held());
    assert!(c.is_muted(), "the window says muted, the call doesn't");
    assert_mic_silent(&da, &db, "back from the room, muted there").await;
    // Unmuted as the window then shows it: heard again.
    c.set_muted(false);
    assert_audio_both_ways(&da, &db).await;
}

/// Back from a breakout room (or a move that failed), the meeting takes the
/// audio as the window shows it, the choice made last: without audio stays
/// without, turned on in the room comes back with, and Don't use audio in
/// the room is kept in a meeting that had audio. The window's value
/// (audio_on) is the call's each time.
#[cfg(feature = "audio")]
#[tokio::test]
async fn a_meeting_shown_again_takes_the_audio_as_the_window_shows_it() {
    let _server = server();
    let (c, da, db, _b) = joined_meeting(false).await;
    assert!(!c.audio_on());
    // Into a room (held here) and back, the room without audio.
    c.set_held(true);
    c.shown_again(None, Some(false), true);
    assert!(!c.audio_on() && !c.is_held());
    assert_no_audio_either_way(&da, &db, "back without audio").await;
    // The audio turned on in the room: back with it.
    c.set_held(true);
    c.shown_again(None, Some(true), true);
    assert!(c.audio_on() && !c.is_held());
    assert_audio_both_ways(&da, &db).await;
    // A meeting that had audio; Don't use audio chosen in the room.
    let (c, da, db, _b) = joined_meeting(true).await;
    assert!(c.audio_on());
    c.set_held(true);
    c.shown_again(None, Some(false), true);
    assert!(!c.audio_on());
    assert_no_audio_either_way(&da, &db, "the room's Don't use audio was lost").await;
}

/// Shown again with its audio not known (a move whose window's value never
/// came): the meeting is left as it was, resumed; an unknown value never
/// turns the audio on.
#[cfg(feature = "audio")]
#[tokio::test]
async fn a_meeting_shown_again_with_its_audio_unknown_stays_as_it_was() {
    let _server = server();
    for with_audio in [false, true] {
        let (c, da, db, _b) = joined_meeting(with_audio).await;
        c.set_held(true);
        c.shown_again(None, None, true);
        assert!(!c.is_held());
        assert_eq!(c.audio_on(), with_audio);
        if with_audio {
            assert_audio_both_ways(&da, &db).await;
        } else {
            assert_no_audio_either_way(&da, &db, "an unknown value turned the audio on").await;
        }
    }
}

/// A meeting held for a call waiting comes back as its window showed it,
/// whatever the second call chose; still held until its resume, which
/// changes nothing of it.
#[cfg(feature = "audio")]
#[tokio::test]
async fn a_held_meeting_brought_back_keeps_its_audio_as_it_was() {
    let _server = server();
    for with_audio in [false, true] {
        let (c, da, db, _b) = joined_meeting(with_audio).await;
        c.set_held(true);
        // The second call's choice (the other one) didn't reach this one.
        c.set_no_audio(with_audio);
        c.shown_again(None, Some(with_audio), false);
        assert!(c.is_held());
        assert_eq!(c.audio_on(), with_audio);
        let mut c = c;
        c.hold(false).await.unwrap();
        assert_eq!(c.audio_on(), with_audio);
        if with_audio {
            assert_audio_both_ways(&da, &db).await;
        } else {
            assert_no_audio_either_way(&da, &db, "the held meeting without audio").await;
        }
    }
}

// --- Preheat, leave and hang up -------------------------------------------

#[tokio::test]
async fn joining_a_preheated_call_makes_us_visible_then_sends_our_metadata() {
    let server = server();
    let mut c = call();
    // Not preheated: nothing to do.
    c.join_preheated(true, true).await.unwrap();
    assert!(server.requests().is_empty());

    c.preheated = true;
    assert!(c.is_preheated());
    c.join_preheated(true, false).await.unwrap();
    assert!(!c.is_preheated());
    let state = only(&server, &l("updateEndpointState"));
    assert_eq!(state.json(), preheat_join_body(&me(), true, 1));
    // The metadata follows the join, which doesn't wait for its answer
    // (TASK-0498).
    for _ in 0..200 {
        if !server.requests_to(&l("updateEndpointMetadata")).is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let meta = only(&server, &l("updateEndpointMetadata"));
    assert_eq!(server.requests()[0].url, l("updateEndpointState"));
    assert_eq!(meta.method, "PUT");
    assert_eq!(
        meta.json(),
        json!({
            "participants": { "from": me() },
            "endpointMetadata": { "holographicCapabilities": 3 },
        })
    );
}

#[tokio::test]
async fn a_preheated_join_survives_a_failed_metadata_update_but_not_a_failed_state() {
    let server = server();
    server.json("PUT", &l("updateEndpointMetadata"), 500, json!({}));
    let mut c = call();
    c.preheated = true;
    c.join_preheated(false, true).await.unwrap();
    assert!(!c.is_preheated());

    server.json("POST", &l("updateEndpointState"), 403, json!({}));
    let mut c = call();
    c.preheated = true;
    assert!(c.join_preheated(false, true).await.is_err());
    // Still preheated: the join can be tried again.
    assert!(c.is_preheated());

    let mut c = call();
    c.preheated = true;
    c.endpoint_state = None;
    let e = err_text(c.join_preheated(false, true).await);
    assert!(e.contains("no endpoint state link"), "{e}");
}

#[tokio::test]
async fn leaving_posts_teams_leave_body() {
    let server = server();
    call().leave().await.unwrap();
    let req = only(&server, &l("leave"));
    assert_eq!(req.json(), leave_body(&me()));
    assert_ic3(&req);

    let mut c = call();
    c.leave_link = None;
    assert!(err_text(c.leave().await).contains("No leave link"));
}

#[tokio::test]
async fn hanging_up_deletes_our_leg() {
    let server = server();
    call().hang_up().await.unwrap();
    let req = only(&server, &leg("callLeg"));
    assert_eq!(req.method, "DELETE");
    assert_eq!(req.header("x-skypetoken"), Some("test-skype"));
    assert_eq!(
        req.json(),
        json!({ "callEnd": { "code": 0, "subCode": 0, "phrase": "CallEndReasonLocalUserInitiated" } })
    );
    assert!(server.requests_to(&leg("end")).is_empty());
    assert!(server.requests_to(&l("leave")).is_empty());
}

#[tokio::test]
async fn a_refused_leg_end_tries_the_end_link_then_leaves() {
    let server = server();
    server.json("DELETE", &leg("callLeg"), 500, json!({}));
    call().hang_up().await.unwrap();
    let end = only(&server, &leg("end"));
    assert_eq!(end.method, "POST");
    assert_eq!(end.json(), json!({}));
    assert!(server.requests_to(&l("leave")).is_empty());

    server.json("POST", &leg("end"), 404, json!({}));
    call().hang_up().await.unwrap();
    let leave = only(&server, &l("leave"));
    assert_eq!(leave.json(), leave_body(&me()));
}

#[tokio::test]
async fn a_call_with_no_way_to_end_it_says_so_and_foreign_links_are_skipped() {
    let server = server();
    let mut c = call();
    c.call_leg = Some(NOT_TEAMS.into());
    c.end_url = None;
    c.leave_link = None;
    let e = err_text(c.hang_up().await);
    assert!(e.contains("No way to end this call"), "{e}");
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn a_stream_watcher_leaves_instead_of_ending_a_leg() {
    let server = server();
    let mut c = call();
    c.streaming = true;
    assert!(c.streaming());
    c.hang_up().await.unwrap();
    only(&server, &l("leave"));
    assert!(server.requests_to(LEG).is_empty());
}

#[tokio::test]
async fn leave_or_hang_up_prefers_the_leave_link() {
    let server = server();
    call().leave_or_hang_up().await.unwrap();
    only(&server, &l("leave"));
    assert!(server.requests_to(LEG).is_empty());

    let mut c = call();
    c.leave_link = None;
    c.leave_or_hang_up().await.unwrap();
    only(&server, &leg("callLeg"));
}

#[tokio::test]
async fn ending_the_meeting_for_everyone_deletes_the_controller() {
    let server = server();
    server.json("DELETE", CONV, 200, json!({}));
    call().end_for_everyone().await.unwrap();
    let req = server
        .requests()
        .into_iter()
        .find(|r| r.method == "DELETE")
        .unwrap();
    assert_eq!(req.url, CONV);
    assert_eq!(req.header("x-skypetoken"), Some("test-skype"));
    assert_eq!(req.json(), end_for_all_body(&me()));
    assert_eq!(
        req.json()["callTransactionEnd"]["phrase"],
        "ConversationEndForAllInitiated"
    );

    server.json("DELETE", CONV, 403, json!({}));
    let e = err_text(call().end_for_everyone().await);
    assert!(e.contains("End meeting failed: HTTP 403"), "{e}");

    let mut c = call();
    c.controller = Some(NOT_TEAMS.into());
    assert!(err_text(c.end_for_everyone().await).contains("not a Teams service link"));
    let mut c = call();
    c.controller = None;
    assert!(err_text(c.end_for_everyone().await).contains("can't be ended for everyone"));
}

// --- Hold, transfer, park -------------------------------------------------

#[tokio::test]
async fn hold_keeps_the_resume_link_and_resume_uses_it_once() {
    let server = server();
    let resume = leg("resume");
    let r = resume.clone();
    server.on("POST", &leg("hold"), move |_| {
        Reply::json(200, json!({ "holdResponse": { "links": { "resume": r } } }))
    });
    let mut c = call();
    c.hold(true).await.unwrap();
    assert_eq!(c.resume_link.as_deref(), Some(resume.as_str()));
    let hold = only(&server, &leg("hold"));
    assert_eq!(hold.header("x-skypetoken"), Some("test-skype"));
    assert_eq!(
        hold.json(),
        json!({ "hold": { "holdType": "musicOnHold", "links": { "holdCompletion": cb("call/holdCompletion/") } } })
    );

    c.hold(false).await.unwrap();
    assert_eq!(c.resume_link, None);
    let req = only(&server, &resume);
    assert_eq!(
        req.json(),
        json!({ "resume": { "links": { "resumeCompletion": cb("call/resumeCompletion/") } } })
    );
    // Not on hold any more.
    let e = err_text(c.hold(false).await);
    assert!(e.contains("isn't on hold"), "{e}");
}

#[tokio::test]
async fn a_failed_resume_keeps_the_link_for_another_try() {
    let server = server();
    server.json("POST", &leg("resume"), 503, json!({}));
    let mut c = call();
    c.resume_link = Some(leg("resume"));
    assert!(c.hold(false).await.is_err());
    assert_eq!(c.resume_link, Some(leg("resume")));
}

#[tokio::test]
async fn hold_needs_a_hold_link_and_a_teams_resume_link() {
    let server = server();
    let mut c = call();
    c.hold_link = None;
    assert!(err_text(c.hold(true).await).contains("can't be put on hold"));

    // An answer without a resume link, or with a foreign one.
    let mut c = call();
    assert!(err_text(c.hold(true).await).contains("without a resume link"));
    server.json(
        "POST",
        &leg("hold"),
        200,
        json!({ "holdResponse": { "links": { "resume": NOT_TEAMS } } }),
    );
    assert!(err_text(c.hold(true).await).contains("isn't a Teams service"));
    assert_eq!(c.resume_link, None);
}

#[tokio::test]
async fn transfer_names_the_target_and_the_consult_call_it_replaces() {
    let server = server();
    let target = "8:orgid:aaaaaaaa-0000-0000-0000-000000000001";
    let c = call();
    c.transfer(
        target,
        &crate::calling::incoming::TransferHow {
            replaces: Some("https://api.flightproxy.teams.microsoft.com/r/1".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let req = only(&server, &leg("transfer"));
    assert_eq!(req.header("x-skypetoken"), Some("test-skype"));
    let body = req.json();
    let t = &body["callTransfer"];
    assert_eq!(t["target"]["id"], target);
    // Our details, without our name.
    assert_eq!(t["transferor"]["details"]["id"], me_mri());
    assert!(t["transferor"]["details"].get("displayName").is_none());
    assert_eq!(
        t["links"]["transferCompletion"],
        cb("call/transferCompletion/")
    );
    assert_eq!(
        t["replacementDetails"]["replaces"],
        "https://api.flightproxy.teams.microsoft.com/r/1"
    );

    // Only a person can be the target, and only a call with the link.
    assert!(
        c.transfer("4:+15551234567", &Default::default())
            .await
            .is_err()
    );
    let mut c = call();
    c.transfer_link = None;
    assert!(
        err_text(c.transfer(target, &Default::default()).await).contains("can't be transferred")
    );
    assert!(err_text(c.park().await).contains("can't be parked"));
}

#[tokio::test]
async fn park_transfers_to_ourselves_as_a_team_park() {
    let server = server();
    call().park().await.unwrap();
    let body = only(&server, &leg("transfer")).json();
    assert_eq!(body["callTransfer"]["target"]["id"], me_mri());
    assert_eq!(body["callTransfer"]["parkType"], "teamPark");
    assert!(
        body["callTransfer"]["transferor"]["details"]
            .get("displayName")
            .is_none()
    );
}

// --- Meeting states: hands, spotlight, presenter modes --------------------

#[tokio::test]
async fn raising_a_hand_keeps_its_state_id_and_lowering_removes_it() {
    let server = server();
    server.json(
        "POST",
        &l("publishState"),
        200,
        json!({ "publishStateResponse": { "stateId": "hand-1" } }),
    );
    let mut c = call();
    c.raise_hand(true).await.unwrap();
    assert_eq!(c.hand.as_deref(), Some("hand-1"));
    let up = only(&server, &l("publishState")).json();
    assert_eq!(up["from"], me());
    assert_eq!(up["publishedState"]["stateType"], "raiseHands");
    assert_eq!(up["publishedState"]["level"], "user");
    assert_eq!(up["publishedState"]["sequenceNumber"], 1);

    c.raise_hand(false).await.unwrap();
    assert_eq!(c.hand, None);
    let down = only(&server, &l("removeState")).json();
    assert_eq!(
        down,
        json!({ "from": me(), "sequenceNumber": 2, "scope": "specified", "stateIds": ["hand-1"] })
    );

    // Lowering a hand whose id never came is refused, not sent.
    let e = err_text(c.raise_hand(false).await);
    assert!(e.contains("isn't known yet"), "{e}");
    assert_eq!(server.requests_to(&l("removeState")).len(), 1);
}

#[tokio::test]
async fn a_hand_id_may_come_in_the_published_state_or_from_the_roster() {
    let server = server();
    server.json(
        "POST",
        &l("publishState"),
        200,
        json!({ "publishStateResponse": { "publishedState": { "stateId": "h2" } } }),
    );
    let mut c = call();
    c.raise_hand(true).await.unwrap();
    assert_eq!(c.hand.as_deref(), Some("h2"));
    // The roster's id doesn't replace one we know.
    c.note_hand(Some("other".into()));
    assert_eq!(c.hand.as_deref(), Some("h2"));
    c.hand = None;
    c.note_hand(Some("h3".into()));
    assert_eq!(c.hand.as_deref(), Some("h3"));

    server.json("POST", &l("publishState"), 200, json!({ "stateId": "h4" }));
    c.raise_hand(true).await.unwrap();
    assert_eq!(c.hand.as_deref(), Some("h4"));
}

#[tokio::test]
async fn meetings_without_state_links_refuse_state_changes() {
    let _server = server();
    let mut c = call();
    c.state_links = (None, None);
    assert!(
        err_text(c.raise_hand(true).await).contains("doesn't take raised hands"),
        "up"
    );
    assert!(err_text(c.raise_hand(false).await).contains("doesn't take raised hands"));
    assert!(err_text(c.weather_person(Some(json!({}))).await).contains("presenter modes"));
    assert!(err_text(c.weather_person(None).await).contains("presenter modes"));
    assert!(err_text(c.spotlight("8:orgid:x", None).await).contains("can't spotlight"));
    assert!(err_text(c.remove_state("s", "Stop spotlight").await).contains("no removeState link"));
    assert!(err_text(c.publish_recording_consent(true).await).contains("recording consent"));
    assert!(err_text(c.publish_curtain(true).await).contains("can't start for attendees"));
    assert!(err_text(c.remove_own_state("s").await).contains("can't remove states"));
    assert!(err_text(c.remove_state_for_everyone("spotlight").await).contains("clear states"));
    assert!(
        err_text(c.sign_language_state(Some(("dhhSigner", json!({})))).await)
            .contains("sign language")
    );
}

#[tokio::test]
async fn presenter_modes_publish_the_layout_and_content_only_removes_it() {
    let server = server();
    let mut c = call();
    let layout =
        json!({ "mode": "standout", "x": 0.7, "y": 0.6, "width": 0.3, "height": 0.4, "zOrder": 2 });
    c.weather_person(Some(layout.clone())).await.unwrap();
    let up = only(&server, &l("publishState")).json();
    assert_eq!(up["publishedState"]["content"], layout);
    assert_eq!(up["publishedState"]["stateType"], "weatherPerson");
    assert_eq!(up["publishedState"]["sequenceNumber"], 1);

    c.weather_person(None).await.unwrap();
    let off = only(&server, &l("removeState")).json();
    assert_eq!(
        off,
        json!({ "from": me(), "sequenceNumber": 2, "scope": "all", "stateType": "weatherPerson" })
    );
}

#[tokio::test]
async fn sign_language_mode_replaces_the_earlier_state() {
    let server = server();
    server.json(
        "POST",
        &l("publishState"),
        200,
        json!({ "publishStateResponse": { "stateId": "sign-1" } }),
    );
    let mut c = call();
    let content = json!({ "interpreterIds": [], "showSignerIdentificationToOthers": true });
    c.sign_language_state(Some(("dhhSigner", content.clone())))
        .await
        .unwrap();
    assert_eq!(c.sign_state_id.as_deref(), Some("sign-1"));
    assert!(server.requests_to(&l("removeState")).is_empty());
    let first = only(&server, &l("publishState")).json();
    assert_eq!(first["publishedState"]["stateType"], "dhhSigner");
    assert_eq!(first["publishedState"]["content"], content);
    assert_eq!(first["publishedState"]["sequenceNumber"], 1);

    // A new role: the old state goes first.
    c.sign_language_state(Some(("signLanguageInterpreter", json!({}))))
        .await
        .unwrap();
    let removed = only(&server, &l("removeState")).json();
    assert_eq!(removed["stateIds"], json!(["sign-1"]));
    assert_eq!(removed["sequenceNumber"], 2);
    let sent = server.requests_to(&l("publishState"));
    assert_eq!(sent[1].json()["publishedState"]["sequenceNumber"], 3);

    // Off: only the removal.
    c.sign_language_state(None).await.unwrap();
    assert_eq!(server.requests_to(&l("removeState")).len(), 2);
    assert_eq!(server.requests_to(&l("publishState")).len(), 2);
    assert_eq!(c.sign_state_id, None);
    // Nothing published: nothing to remove.
    c.sign_language_state(None).await.unwrap();
    assert_eq!(server.requests_to(&l("removeState")).len(), 2);
}

#[tokio::test]
async fn spotlight_publishes_for_the_person_and_stopping_removes_the_state() {
    let server = server();
    let mut c = call();
    c.spotlight("8:orgid:them", None).await.unwrap();
    let body = only(&server, &l("publishState")).json();
    assert_eq!(body["scope"], "specified");
    assert_eq!(body["to"], json!([{ "id": "8:orgid:them" }]));
    assert_eq!(body["publishedState"]["stateType"], "spotlight");
    assert_eq!(
        body["publishedState"]["content"],
        json!({ "isParticipantSpotlighted": true, "isScreenShareSpotlighted": false })
    );

    c.spotlight("8:orgid:them", Some("spot-1")).await.unwrap();
    let stop = only(&server, &l("removeState")).json();
    assert_eq!(stop["stateIds"], json!(["spot-1"]));
    assert_eq!(stop["scope"], "specified");
}

#[tokio::test]
async fn restricting_one_attendee_publishes_or_removes_their_state() {
    let server = server();
    let mut c = call();
    let none = std::collections::BTreeMap::new();
    // Disable mic in a meeting whose attendees may unmute: their own
    // "attendeeAudioRestricted" state, content {}.
    let op = c.attendee_restriction_op("8:orgid:ann", false, true, false, &none);
    op.run(&mut c).await.unwrap();
    let body = only(&server, &l("publishState")).json();
    assert_eq!(body["scope"], "specified");
    assert_eq!(body["to"], json!([{ "id": "8:orgid:ann" }]));
    assert_eq!(
        body["publishedState"]["stateType"],
        "attendeeAudioRestricted"
    );
    assert_eq!(body["publishedState"]["level"], "user");
    assert_eq!(body["publishedState"]["content"], json!({}));

    // Allow mic again: that state goes.
    let states: std::collections::BTreeMap<String, String> =
        [("attendeeAudioRestricted".to_string(), "st-1".to_string())].into();
    let op = c.attendee_restriction_op("8:orgid:ann", false, false, false, &states);
    op.run(&mut c).await.unwrap();
    assert_eq!(
        only(&server, &l("removeState")).json()["stateIds"],
        json!(["st-1"])
    );

    // Allow camera where attendees' cameras are off: an
    // "attendeeVideoUnrestricted" state.
    let op = c.attendee_restriction_op("8:orgid:ann", true, false, true, &none);
    op.run(&mut c).await.unwrap();
    let sent = server.requests_to(&l("publishState"));
    assert_eq!(
        sent[1].json()["publishedState"]["stateType"],
        "attendeeVideoUnrestricted"
    );

    // Nothing to remove: refused, nothing sent.
    let op = c.attendee_restriction_op("8:orgid:ann", true, true, true, &none);
    assert!(err_text(op.run(&mut c).await).contains("no attendeeVideoUnrestricted state"));
    assert_eq!(server.requests_to(&l("removeState")).len(), 1);
}

#[tokio::test]
async fn clearing_a_state_for_everyone_and_removing_our_own() {
    let server = server();
    let mut c = call();
    c.remove_state_for_everyone("raiseHands").await.unwrap();
    c.remove_own_state("curtain-1").await.unwrap();
    let sent = server.requests_to(&l("removeState"));
    assert_eq!(sent.len(), 2);
    assert_eq!(
        sent[0].json(),
        meeting_options::remove_state_for_everyone_body(&me(), "raiseHands", 1)
    );
    assert_eq!(
        sent[1].json(),
        json!({ "from": me(), "sequenceNumber": 2, "scope": "specified", "stateIds": ["curtain-1"] })
    );
}

// --- People: roster, lobby, admit, remove, roles, mute --------------------

#[tokio::test]
async fn participants_come_back_in_roster_form() {
    let server = server();
    server.json(
        "POST",
        &l("getAllParticipants"),
        200,
        json!({ "participants": [
            { "id": "8:orgid:a", "displayName": "Ann" },
            { "id": "8:teamsvisitor:g", "displayName": "Guest", "participantScreening": { "isBot": true } },
            { "displayName": "no id" },
        ] }),
    );
    let people = call().participants().await.unwrap();
    let mut names: Vec<(String, String)> = people.into_iter().map(|p| (p.id, p.name)).collect();
    names.sort();
    assert_eq!(
        names,
        vec![
            ("8:orgid:a".to_string(), "Ann".to_string()),
            ("8:teamsvisitor:g".to_string(), "Guest".to_string()),
        ]
    );
    let req = only(&server, &l("getAllParticipants"));
    assert_eq!(
        req.json(),
        json!({ "from": me(), "scope": "call", "scenario": 0 })
    );

    // Prepared from the call, sent without it once it runs (the call is
    // stored and shown connected meanwhile, TASK-0497).
    let c = call();
    let request = c.participants_request().unwrap();
    drop(c);
    assert_eq!(server.requests().len(), 1);
    assert_eq!(tokio::spawn(request).await.unwrap().unwrap().len(), 2);
    assert_eq!(server.requests().len(), 2);

    let mut c = call();
    c.all_participants = None;
    assert!(err_text(c.participants().await).contains("No participant list"));
    assert!(err_text(c.lobby().await).contains("No participant list"));
}

#[tokio::test]
async fn the_lobby_lists_who_waits_and_flags_suspected_guests() {
    let server = server();
    server.json(
        "POST",
        &l("getAllParticipants"),
        200,
        json!({ "response": { "participants": [
            { "id": "8:teamsvisitor:bot", "displayName": "Bot?", "participantScreening": { "isBot": true } },
            { "id": "8:orgid:b", "displayName": "Bea", "participantScreening": { "isBot": true } },
        ] } }),
    );
    let lobby = call().lobby().await.unwrap();
    assert_eq!(
        lobby,
        vec![
            LobbyPerson {
                id: "8:teamsvisitor:bot".into(),
                name: "Bot?".into(),
                suspected: true,
            },
            // Only anonymous guests are screened.
            LobbyPerson {
                id: "8:orgid:b".into(),
                name: "Bea".into(),
                suspected: false,
            },
        ]
    );
    assert_eq!(
        only(&server, &l("getAllParticipants")).json()["scope"],
        "lobby"
    );
}

#[tokio::test]
async fn admitting_a_suspected_guest_clears_their_screening() {
    let server = server();
    let c = call();
    c.admit("8:teamsvisitor:g", "Guest", true).await.unwrap();
    let admit = only(&server, &l("admit")).json();
    assert_eq!(
        admit["participants"],
        json!({ "from": me(), "to": [{ "id": "8:teamsvisitor:g", "displayName": "Guest" }] })
    );
    assert_eq!(
        admit["links"]["admitSuccess"],
        cb("conversation/admitParticipantSuccess/")
    );
    assert!(admit["debugContent"]["causeId"].is_string());
    let props = only(&server, &l("updateParticipantProperties")).json();
    assert_eq!(props["to"][0]["id"], "8:teamsvisitor:g");
    let screening = &props["to"][0]["propertyBag"]["participantScreening"]["value"];
    assert_eq!(screening["isBot"], false);
    assert_eq!(screening["markedBy"], "admitter");
    assert_eq!(
        props["from"],
        json!({ "id": me_mri(), "endpointId": EP, "participantId": "part-1" })
    );

    // A guest who isn't suspected is only admitted.
    c.admit("8:orgid:x", "X", false).await.unwrap();
    assert_eq!(
        server.requests_to(&l("updateParticipantProperties")).len(),
        1
    );
}

#[tokio::test]
async fn admit_all_and_lobby_less_meetings() {
    let server = server();
    call().admit_all().await.unwrap();
    let body = only(&server, &l("admitAll")).json();
    assert_eq!(body["participants"], json!({ "from": me() }));
    assert_eq!(
        body["links"]["admitAllStatus"],
        cb("conversation/admitAllStatus/")
    );
    assert_eq!(body["operationId"], body["debugContent"]["causeId"]);

    let mut c = call();
    c.admit_links = (None, None);
    assert!(err_text(c.admit("8:orgid:x", "X", false).await).contains("no lobby"));
    assert!(err_text(c.admit_all().await).contains("no lobby"));
    let mut c = call();
    c.properties_link = None;
    // Admitted, but the screening can't be cleared.
    assert!(err_text(c.admit("8:orgid:x", "X", true).await).contains("can't update participants"));
}

#[tokio::test]
async fn removing_someone_and_our_other_devices() {
    let server = server();
    let c = call();
    c.remove("8:orgid:x", "X").await.unwrap();
    let body = only(&server, &l("removeParticipant")).json();
    assert_eq!(
        body,
        json!({
            "participants": { "from": me(), "to": [{ "id": "8:orgid:x", "displayName": "X" }] },
            "links": {
                "removeParticipantSuccess": cb("conversation/removeParticipantSuccess/"),
                "removeParticipantFailure": cb("conversation/removeParticipantFailure/"),
            },
        })
    );
    c.remove_my_other_devices().await.unwrap();
    let sent = server.requests_to(&l("removeParticipant"));
    let body = sent[1].json();
    assert_eq!(body["participants"]["scope"], "all");
    assert_eq!(
        body["participants"]["toEndpoints"],
        json!([{ "id": me_mri(), "endpointId": EP }])
    );

    let mut c = call();
    c.remove_link = None;
    assert!(err_text(c.remove("8:orgid:x", "X").await).contains("can't remove people"));
    assert!(err_text(c.remove_my_other_devices().await).contains("can't remove devices"));
}

#[tokio::test]
async fn roles_change_one_person() {
    let server = server();
    call().set_role("8:orgid:x", "attendee").await.unwrap();
    let body = only(&server, &l("updateParticipantRole")).json();
    assert_eq!(
        body,
        json!({
            "from": { "id": me_mri(), "endpointId": EP, "participantId": "part-1", "languageId": "en-US" },
            "scope": "specified",
            "to": [{ "id": "8:orgid:x", "meetingRole": "attendee" }],
        })
    );
    let mut c = call();
    c.role_link = None;
    assert!(err_text(c.set_role("8:orgid:x", "presenter").await).contains("can't change roles"));
}

#[tokio::test]
async fn muting_others_names_them_and_reads_who_was_muted() {
    let server = server();
    server.json(
        "POST",
        &l("mute"),
        202,
        json!({ "muteUnmuteResponse": {
            "8:orgid:A": [{ "participantId": "p", "reason": "success" }],
            "8:orgid:B": [{ "participantId": "q", "reason": "notAllowed" }],
        } }),
    );
    let c = call();
    let muted = c.mute_participant("8:orgid:A").await.unwrap();
    assert_eq!(muted, vec!["8:orgid:a".to_string()]);
    let req = only(&server, &l("mute"));
    assert_ic3(&req);
    assert_call_headers(&req);
    assert_eq!(req.header("referer"), Some("https://teams.microsoft.com/"));
    let body = req.json();
    assert_eq!(body["scope"], "specified");
    assert_eq!(body["muteParticipants"], json!([{ "id": "8:orgid:A" }]));
    let op = body["operationId"].as_str().unwrap().to_string();
    assert_eq!(
        body["links"]["clientCallback"],
        format!("{SURL}callAgent/{EP}/{op}/conversation/muteUnmuteAsync/")
    );

    c.mute_all().await.unwrap();
    let all = server.requests_to(&l("mute"))[1].json();
    assert_eq!(all["scope"], "all");
    assert_eq!(all["muteParticipants"], json!([]));

    let mut c = call();
    c.mute_link = None;
    assert!(err_text(c.mute_all().await).contains("can't mute others"));
}

// --- Lobby admission and the leg's move -----------------------------------

fn admission(conv: &str) -> Value {
    let l = |n: &str| format!("{conv}/{n}/");
    json!({
        "links": {
            "publishState": l("publishState2"),
            "removeState": l("removeState2"),
            "getAllParticipants": l("getAllParticipants2"),
            "admit": l("admit2"),
            "admitAll": l("admitAll2"),
            "removeParticipant": l("removeParticipant2"),
            "updateParticipantProperties": l("props2"),
            "updateParticipantRole": l("role2"),
            "updateMeetingSettings": l("settings2"),
            "mute": l("mute2"),
            "unmute": l("unmute2"),
            "sendMessage": l("sendMessage2"),
            "updateEndpointState": l("endpointState2"),
            "addModality": "https://evil.example.com/addModality",
        },
        "conversationController": conv,
        "activeModalities": {
            "call": {},
            "groupChat": { "threadId": "19:meeting_named@thread.v2", "lobbyThreadId": "19:lobby@thread.v2" },
        },
        "meetingDetails": { "meetingCapability": { "lockMeeting": true } },
    })
}

#[tokio::test]
async fn admission_takes_the_meetings_links_and_names_its_chat() {
    let _server = server();
    let mut c = call();
    c.in_lobby = true;
    c.thread_id = String::new();
    c.endpoint_state = Some((l("updateEndpointState"), AtomicU64::new(7)));
    let conv2 = "https://api.flightproxy.teams.microsoft.com/api/v2/ep/conv/c2";
    c.admit_from_lobby(&admission(conv2));
    assert!(!c.in_lobby());
    assert_eq!(c.thread(), "19:meeting_named@thread.v2");
    assert_eq!(c.lobby_thread(), Some("19:lobby@thread.v2"));
    assert_eq!(c.admit_links.0, Some(format!("{conv2}/admit2/")));
    assert_eq!(c.mute_link, Some(format!("{conv2}/mute2/")));
    assert_eq!(c.controller.as_deref(), Some(conv2));
    assert!(c.capability().locked);
    // A foreign link isn't taken; the one we had stays.
    assert_eq!(c.content_link, Some(l("addModality")));
    // Links the update leaves out are kept where Teams keeps them...
    assert_eq!(c.metadata_link, Some(l("updateEndpointMetadata")));
    assert_eq!(c.group_links.0, Some(l("joinMeetingGroup")));
    // ...and the endpoint state starts over on the new link.
    let (link, seq) = c.endpoint_state.as_ref().unwrap();
    assert_eq!(link, &format!("{conv2}/endpointState2/"));
    assert_eq!(seq.load(std::sync::atomic::Ordering::Relaxed), 0);
    // A named meeting chat isn't renamed.
    let mut c = call();
    c.admit_from_lobby(&admission(conv2));
    assert_eq!(c.thread(), "19:meeting_abc@thread.v2");
}

#[tokio::test]
async fn a_description_refused_while_the_leg_moves_goes_to_the_new_leg() {
    let server = server();
    server.json("POST", &l("updateMediaDescriptions"), 406, json!({}));
    let mut c = call();
    // Refused on a leg that isn't moving: an error.
    assert!(c.describe_media(true, false).await.is_err());

    c.admit_from_lobby(&admission(CONV));
    // Moving: the refusal is owed to the new leg, not an error.
    c.describe_media(true, false).await.unwrap();
    let new_descriptions = format!("{LEG}/descriptions2/");
    let moved = c.retarget(LegLinks {
        call_leg: leg("callLeg2"),
        hold: Some(leg("hold2")),
        transfer: Some(leg("transfer2")),
        replacement: Some(leg("replace2")),
        renegotiation: Some(NOT_TEAMS.into()),
        media_descriptions: Some(new_descriptions.clone()),
    });
    assert!(moved, "the owed description goes to the new leg");
    assert_eq!(c.call_leg, Some(leg("callLeg2")));
    assert_eq!(c.hold_link, Some(leg("hold2")));
    assert_eq!(c.transfer_link, Some(leg("transfer2")));
    assert_eq!(c.replace_link(), Some(leg("replace2").as_str()));
    // A foreign renegotiation link isn't taken.
    assert_eq!(c.renegotiation_link, Some(leg("mediaRenegotiation")));
    assert_eq!(
        c.media_descriptions.as_ref().map(|d| d.0.clone()),
        Some(new_descriptions)
    );

    // A second move owes nothing (nothing of ours is sending).
    assert!(!c.retarget(LegLinks {
        call_leg: leg("callLeg3"),
        hold: None,
        transfer: None,
        replacement: None,
        renegotiation: Some(leg("reneg3")),
        media_descriptions: None,
    }));
    assert_eq!(c.hold_link, Some(leg("hold2")));
    assert_eq!(c.renegotiation_link, Some(leg("reneg3")));
}

#[tokio::test]
async fn media_descriptions_say_what_our_lines_do_with_teams_tags() {
    let server = server();
    let c = call();
    assert!(c.describes_media());
    c.describe_media(true, false).await.unwrap();
    c.describe_media(true, true).await.unwrap();
    c.describe_media(false, false).await.unwrap();
    let sent = server.requests_to(&l("updateMediaDescriptions"));
    assert_eq!(sent.len(), 3);
    let d = |i: usize| sent[i].json()["UpdateMediaDescriptions"]["mediaDescriptions"].clone();
    assert_eq!(d(0)["requestId"], 2);
    assert_eq!(d(0)["negotiationTag"], format!("{CALL_ID};v_1"));
    assert_eq!(
        d(0)["descriptions"][0],
        json!({ "mid": "1", "direction": "sendrecv", "label": "main-video" })
    );
    assert_eq!(d(1)["requestId"], 3);
    assert_eq!(d(1)["negotiationTag"], format!("{CALL_ID};ss_1"));
    assert_eq!(d(1)["descriptions"][1]["direction"], "sendonly");
    assert_eq!(d(2)["requestId"], 4);
    assert!(d(2).get("negotiationTag").is_none());

    // A call that isn't a meeting describes nothing.
    let mut c = call();
    c.media_descriptions = None;
    assert!(!c.describes_media());
    c.describe_media(true, true).await.unwrap();
    assert_eq!(server.requests_to(&l("updateMediaDescriptions")).len(), 3);
}

// --- Recording consent, captions, rooms, phones ---------------------------

#[tokio::test]
async fn recording_consent_is_read_from_updates_and_published() {
    let server = server();
    let mut c = call();
    let update = json!({
        "meetingDetails": { "recordingConsentDetails": {
            "explicitRecordingConsentEnabled": true,
            "consentActivelyRequired": true,
        } },
        "roster": { "participants": { me_mri(): { "publishedStates": [
            { "stateType": "consentToRecording" }
        ] } } },
    });
    assert!(c.apply_recording_consent(&update));
    let (details, consent) = c.recording_consent();
    assert!(details.enabled && details.actively_required);
    assert_eq!(consent, super::super::recording_consent::Consent::Agreed);
    assert!(!c.apply_recording_consent(&update), "nothing new");

    // A roster without our consent keeps the answer we gave.
    let silent = json!({ "roster": { "participants": { me_mri(): { "publishedStates": [] } } } });
    assert!(!c.apply_recording_consent(&silent));
    assert_eq!(
        c.recording_consent().1,
        super::super::recording_consent::Consent::Agreed
    );

    c.publish_recording_consent(false).await.unwrap();
    assert_eq!(
        c.recording_consent().1,
        super::super::recording_consent::Consent::Declined
    );
    let body = only(&server, &l("publishState")).json();
    assert_eq!(
        body["publishedState"]["stateType"],
        "denyConsentToRecording"
    );
    assert_eq!(body["publishedState"]["sequenceNumber"], 1);

    // A refused publish changes nothing.
    server.json("POST", &l("publishState"), 500, json!({}));
    assert!(c.publish_recording_consent(true).await.is_err());
    assert_eq!(
        c.recording_consent().1,
        super::super::recording_consent::Consent::Declined
    );
}

#[tokio::test]
async fn captions_and_a_room_go_in_our_endpoint_metadata() {
    let server = server();
    let mut c = call();
    // Teams' default language when ours isn't known.
    c.me.0.as_object_mut().unwrap().remove("languageId");
    c.publish_captions_pref(true).await.unwrap();
    c.publish_meeting_room("8:orgid:room", "room@example.test")
        .await
        .unwrap();
    let sent = server.requests_to(&l("updateEndpointMetadata"));
    assert_eq!(sent.len(), 2);
    assert!(sent.iter().all(|r| r.method == "PUT"));
    let captions = sent[0].json();
    assert_eq!(captions["participants"]["from"]["languageId"], "en-us");
    assert_eq!(
        captions["endpointMetadata"],
        json!({ "transcriptionPrefs": { "closedCaptions": true } })
    );
    assert_eq!(
        sent[1].json()["endpointMetadata"]["meetingRoom"],
        json!({ "email": "room@example.test", "mri": "8:orgid:room" })
    );

    c.metadata_link = None;
    assert!(err_text(c.publish_captions_pref(false).await).contains("endpoint metadata link"));
    assert!(err_text(c.publish_meeting_room("8:orgid:r", "r@x").await).contains("metadata link"));
}

#[tokio::test]
async fn call_me_asks_the_meeting_to_call_a_phone_and_reads_the_outcome() {
    let server = server();
    let mut c = call();
    c.group_message_id = Some("1700000000000".into());
    c.call_me_back("4:+15551234567").await.unwrap();
    assert_eq!(c.call_me_pending(), Some("4:+15551234567"));
    let req = only(&server, &l("addParticipantAndModality"));
    assert_bearer(&req);
    assert_call_headers(&req);
    let body = req.json();
    assert_eq!(body["participants"]["to"][0]["id"], "4:+15551234567");
    assert_eq!(body["participants"]["to"][0]["assertedId"], me_mri());
    assert_eq!(
        body["groupChat"],
        json!({ "threadId": "19:meeting_abc@thread.v2", "messageId": "1700000000000" })
    );
    assert_eq!(
        body["links"]["addParticipantFailure"],
        cb("conversation/addParticipantFailure/")
    );

    // Someone else's success isn't ours.
    let other = json!({ "callAgentPath": "conversation/addParticipantSuccess/", "body": { "participants": ["4:+1999"] } });
    assert_eq!(c.call_me_outcome(&other), None);
    let joined = json!({ "callAgentPath": "conversation/addParticipantSuccess/", "body": { "participants": [{ "id": "4:+15551234567" }] } });
    assert_eq!(
        c.call_me_outcome(&joined),
        Some(Ok("4:+15551234567".to_string()))
    );
    assert_eq!(c.call_me_pending(), None);
    assert_eq!(c.call_me_outcome(&joined), None);

    c.call_me = Some("4:+1".into());
    c.cancel_call_me();
    assert_eq!(c.call_me_pending(), None);
}

#[tokio::test]
async fn call_me_refuses_what_isnt_a_phone_and_reports_a_refusal() {
    let server = server();
    let mut c = call();
    assert!(err_text(c.call_me_back("8:orgid:x").await).contains("Not a phone number"));
    assert!(err_text(c.call_me_back("4:").await).contains("Not a phone number"));
    server.on("POST", &l("addParticipantAndModality"), |_| {
        Reply::text(403, "policy says no")
    });
    let e = err_text(c.call_me_back("4:+15551234567").await);
    assert!(
        e.contains("Call me failed (403 Forbidden): policy says no"),
        "{e}"
    );
    assert_eq!(c.call_me_pending(), None);

    c.add_modality_link = Some(NOT_TEAMS.into());
    assert!(err_text(c.call_me_back("4:+15551234567").await).contains("not a Teams service link"));
    c.add_modality_link = None;
    assert!(
        err_text(c.call_me_back("4:+15551234567").await).contains("No addParticipantAndModality")
    );
}

#[tokio::test]
async fn adding_a_room_sends_teams_invitation_data_and_reads_the_outcome() {
    let server = server();
    let mut c = call();
    let room = "8:orgid:bbbbbbbb-0000-0000-0000-000000000002";
    c.add_room(room, "Room 1", Some(4321), false).await.unwrap();
    assert_eq!(c.room_pending.as_deref(), Some(room));
    let req = only(&server, &l("addParticipantAndModality"));
    assert_bearer(&req);
    assert_call_headers(&req);
    let body = req.json();
    assert_eq!(
        body["participants"]["to"],
        json!([{ "id": room, "displayName": "Room 1" }])
    );
    let inv = &body["participantInvitationData"]["invitationData"];
    assert_eq!(inv["proximitySource"], 1);
    assert_eq!(inv["autoAcceptAuthorization"], json!({ "token": 4321 }));
    assert_eq!(
        inv["meetingInfo"],
        json!({ "organizerId": "org-oid", "tenantId": crate::test_support::TENANT })
    );

    let failed = json!({
        "callAgentPath": "conversation/addParticipantFailure/",
        "body": { "participantInfos": [{ "participant": { "id": room }, "transactionEnd": { "code": 408 } }] },
    });
    let outcome = c.room_outcome(&failed).unwrap();
    assert!(outcome.is_err());
    assert_eq!(c.room_pending, None);
    assert_eq!(c.room_outcome(&failed), None);

    // Only a room account, over a Teams link, with a calling token.
    assert!(err_text(c.add_room("4:+1555", "x", None, true).await).contains("Not a room account"));
    server.on("POST", &l("addParticipantAndModality"), |_| {
        Reply::text(500, "no")
    });
    assert!(
        err_text(c.add_room(room, "Room 1", None, true).await).contains("Adding the room failed")
    );
    assert_eq!(c.room_pending, None);
    c.add_modality_link = Some(NOT_TEAMS.into());
    assert!(err_text(c.add_room(room, "Room 1", None, true).await).contains("not a Teams service"));
    c.add_modality_link = None;
    assert!(
        err_text(c.add_room(room, "Room 1", None, true).await)
            .contains("No addParticipantAndModality")
    );
}

#[tokio::test]
async fn inviting_people_moves_a_call_to_the_group_chat_and_tracks_them() {
    let server = server();
    let mut c = call();
    let people = vec!["8:orgid:a".to_string(), "8:orgid:b".to_string()];
    c.invite_people("19:group@thread.v2", &people)
        .await
        .unwrap();
    assert_eq!(c.thread(), "19:group@thread.v2");
    let req = only(&server, &l("addParticipantAndModality"));
    assert_ic3(&req);
    assert_call_headers(&req);
    let body = req.json();
    assert_eq!(body["participants"]["to"][0]["id"], "8:orgid:a");
    assert!(body["participants"]["to"][1]["participantId"].is_string());
    assert_eq!(
        body["participantInvitationData"]["invitationData"]["meetingInfo"]["organizerId"],
        "org-oid"
    );
    // Inviting someone again doesn't list them twice.
    c.invite_people("19:group@thread.v2", &["8:ORGID:A".to_string()])
        .await
        .unwrap();
    assert_eq!(c.invited.len(), 2);

    let declined = json!({
        "callAgentPath": "conversation/addParticipantFailure/",
        "body": { "participantInfos": [{ "participant": { "id": "8:orgid:b" }, "transactionEnd": { "code": 480 } }] },
    });
    let (who, r) = c.invite_outcome(&declined).unwrap();
    assert_eq!(who, "8:orgid:b");
    assert!(r.is_err());
    let joined = json!({ "callAgentPath": "conversation/addParticipantSuccess/", "body": { "participants": ["8:orgid:a"] } });
    assert_eq!(
        c.invite_outcome(&joined),
        Some(("8:orgid:a".to_string(), Ok(())))
    );
    assert!(c.invited.is_empty());
    assert_eq!(c.invite_outcome(&joined), None);

    server.on("POST", &l("addParticipantAndModality"), |_| {
        Reply::text(404, "gone")
    });
    let e = err_text(c.invite_people("19:other@thread.v2", &people).await);
    assert!(e.contains("Inviting into the call failed"), "{e}");
    // A failed invitation leaves the call where it was.
    assert_eq!(c.thread(), "19:group@thread.v2");
    assert!(c.invited.is_empty());
    c.add_modality_link = Some(NOT_TEAMS.into());
    assert!(c.invite_people("19:g@thread.v2", &people).await.is_err());
    c.add_modality_link = None;
    assert!(c.invite_people("19:g@thread.v2", &people).await.is_err());
}

#[tokio::test]
async fn merging_adds_each_person_with_the_leg_they_replace() {
    let server = server();
    let c = call();
    let people = vec![MergePerson {
        id: "8:orgid:a".into(),
        participant_id: "p-a".into(),
        display_name: Some("Ann".into()),
        replacement: Some(json!({ "replaces": "https://x.teams.microsoft.com/r" })),
    }];
    c.merge_in("19:merged@thread.v2", &people).await.unwrap();
    let req = only(&server, &l("addParticipant"));
    assert_bearer(&req);
    assert_call_headers(&req);
    let from = me();
    assert_eq!(
        req.json(),
        merge_body(&from, "19:merged@thread.v2", &people, cb)
    );

    server.on("POST", &l("addParticipant"), |_| Reply::text(409, "busy"));
    let e = err_text(c.merge_in("19:merged@thread.v2", &people).await);
    assert!(
        e.contains("Merging calls failed (409 Conflict): busy"),
        "{e}"
    );
    let mut c = call();
    c.add_participant_link = Some(NOT_TEAMS.into());
    assert!(err_text(c.merge_in("19:m@thread.v2", &people).await).contains("not a Teams service"));
    c.add_participant_link = None;
    assert!(
        err_text(c.merge_in("19:m@thread.v2", &people).await).contains("No addParticipant link")
    );
}

#[tokio::test]
async fn the_recorder_needs_its_link_and_a_teams_address() {
    let _server = server();
    let meeting = super::super::recorder::Meeting {
        title: "T".into(),
        ical_uid: String::new(),
        organizer: String::new(),
        spoken_language: "en-us".into(),
    };
    let mut c = call();
    assert!(!c.has_recorder());
    let e = err_text(
        c.recorder_command(
            super::super::recorder::Command::StartTranscription,
            &meeting,
        )
        .await,
    );
    assert!(e.contains("recorder isn't in the call"), "{e}");
    c.add_participant_link = Some(NOT_TEAMS.into());
    assert!(err_text(c.add_recorder(&meeting).await).contains("not a Teams service"));
    c.add_participant_link = None;
    assert!(err_text(c.add_recorder(&meeting).await).contains("No addParticipant link"));
    // Nothing the recorder does yet.
    assert_eq!(c.processing(), Default::default());
    assert!(!c.apply_processing(&json!({})));
}

#[tokio::test]
async fn the_transcript_history_comes_from_the_artifacts_link() {
    let server = server();
    server.json("POST", &l("getArtifacts"), 200, json!({ "artifacts": [] }));
    let entries = call().transcript_history().await.unwrap();
    assert!(entries.is_empty());
    let req = only(&server, &l("getArtifacts"));
    assert_eq!(req.header("x-microsoft-skype-chain-id"), Some(CALL_ID));
    assert_eq!(req.header("authorization"), Some("Bearer test-ic3"));

    let mut c = call();
    c.artifacts_link = None;
    assert!(err_text(c.transcript_history().await).contains("no transcript store"));
}

// --- Reactions, live inking, re-offers ------------------------------------

#[tokio::test]
async fn reactions_and_pointer_messages_go_to_the_message_link() {
    let server = server();
    let c = call();
    c.send_reaction("heart", 0).await.unwrap();
    let body = only(&server, &l("sendMessage")).json();
    assert_eq!(body["messageContent"][0]["type"], "Reaction");
    assert_eq!(
        body["messageContent"][0]["payload"]["values"][0]["name"],
        "heart"
    );
    assert_eq!(body["from"]["id"], me_mri());

    let inking = c.live_inking_sender().unwrap();
    inking.send("{\"x\":1}").await.unwrap();
    let sent = server.requests_to(&l("sendMessage"));
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[1].header("authorization"), Some("Bearer test-ic3"));

    let mut c = call();
    c.message_link = None;
    assert!(c.live_inking_sender().is_none());
    assert!(err_text(c.send_reaction("like", 2).await).contains("doesn't take reactions"));
}

#[tokio::test]
async fn without_media_the_call_offers_nothing_to_change() {
    let server = server();
    let mut c = call();
    assert!(!c.can_reoffer());
    assert!(!c.can_share());
    assert!(!c.can_send_video());
    assert!(!c.can_dtmf());
    assert!(!c.camera_on());
    assert!(!c.is_sharing());
    assert!(!c.share_ended());
    assert!(!c.is_held());
    assert!(!c.is_held_by_peer());
    assert!(!c.is_e2ee());
    assert!(c.e2ee_numbers().is_empty());
    assert!(!c.reoffer_pending());
    assert!(!c.unmixed());
    assert_eq!(c.unmixed_change(), None);
    assert!(c.show_videos(&[(1, 2)]).is_empty());
    assert!(!c.send_real_time_text("hi"));
    assert!(!c.send_sign_language(true, 100));
    assert_eq!(c.data_source_id(), None);
    assert!(c.stats().await.is_none());
    assert_eq!(
        c.network_strength(),
        super::super::network_quality::Strength::Good
    );
    assert!(c.set_camera(true, None).is_err());
    assert!(c.send_dtmf('1').is_err());
    assert!(c.take_reoffer_answer("v=0").is_err());
    assert!(
        err_text(
            c.offer_media(super::super::webrtc_audio::Reoffer::Unmixed(true))
                .await
        )
        .contains("No media to change")
    );
    c.renegotiation_link = None;
    assert!(
        err_text(
            c.offer_media(super::super::webrtc_audio::Reoffer::Unmixed(true))
                .await
        )
        .contains("can't renegotiate")
    );
    // These do nothing without media.
    c.show_share(Some(3));
    c.control_video(3, "");
    c.cancel_reoffer();
    c.stop_share();
    c.supersede_media();
    c.set_held(true);
    c.stop_media();
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn a_renegotiation_needs_its_offer_and_our_media() {
    let _server = server();
    let mut c = call();
    let e = err_text(c.answer_renegotiation(&json!({ "body": {} })).await);
    assert!(e.contains("Not a renegotiation"), "{e}");
    let event = json!({ "body": { "mediaNegotiation": {
        "mediaContent": { "blob": "v=0\r\n", "contentType": "application/sdp" },
        "links": { "mediaAnswer": leg("mediaAnswer") },
    } } });
    let e = err_text(c.answer_renegotiation(&event).await);
    assert!(e.contains("No WebRTC media"), "{e}");
}

#[tokio::test]
async fn an_answer_is_acknowledged_with_an_empty_body() {
    let server = server();
    call()
        .acknowledge_answer(&leg("acknowledgement"))
        .await
        .unwrap();
    let req = only(&server, &leg("acknowledgement"));
    assert_eq!(req.text(), "null");
    assert_ic3(&req);
}

// --- Content sharing ------------------------------------------------------

fn whiteboard() -> Value {
    json!({ "type": "whiteboard", "id": "wb-1" })
}

#[tokio::test]
async fn presenting_content_adds_the_modality_and_the_success_names_its_links() {
    let server = server();
    let mut c = call();
    assert!(c.can_share_content());
    let corr = c
        .start_content_sharing(whiteboard(), "Board", Some("{}"))
        .await
        .unwrap();
    let req = only(&server, &l("addModality"));
    assert_bearer(&req);
    assert_call_headers(&req);
    assert_eq!(
        req.header(super::super::content_sharing::CHAIN_ID_HEADER),
        Some(corr.as_str())
    );
    let body = req.json();
    assert_eq!(body["contentSharing"]["subject"], "Board");
    assert_eq!(body["participants"]["from"]["languageId"], "en-US");
    let mine = c.my_content().unwrap();
    assert!(mine.mine);
    assert_eq!(mine.presenter, me_mri().to_ascii_lowercase());
    assert_eq!(mine.state, "{}");

    // Another session's success isn't ours.
    let other = json!({ "callAgentPath": "conversation/addModalitySuccess/", "body": { "contentSharing": {
        "contentSharingCorrelationId": "someone-else", "sessionId": "s0" } } });
    assert_eq!(c.content_started(&other), None);
    let ok = json!({ "callAgentPath": "conversation/addModalitySuccess/", "body": { "contentSharing": {
        "contentSharingCorrelationId": corr,
        "sessionId": "s1",
        "sessionState": "{\"page\":1}",
        "links": {
            "updateSessionState": l("updateSessionState"),
            "contentSharingController": l("contentSharingController"),
        },
    } } });
    let started = c.content_started(&ok).unwrap().unwrap();
    assert_eq!(started.session_id, "s1");
    assert_eq!(started.state, "{\"page\":1}");

    c.update_content_state("{\"page\":2}").await.unwrap();
    let update = only(&server, &l("updateSessionState")).json();
    assert_eq!(update["sessionUpdateSequenceNumber"], 1);
    assert_eq!(update["sessionState"], "{\"page\":2}");
    assert_eq!(c.my_content().unwrap().sequence, 1);

    c.stop_content_sharing().await.unwrap();
    let stop = only(&server, &l("contentSharingController"));
    assert_eq!(stop.method, "DELETE");
    assert_eq!(
        stop.json()["contentSharingTransactionEnd"]["phrase"],
        "CallEndReasonLocalUserInitiated"
    );
    assert!(c.my_content().is_none());
    // Nothing presented: nothing to stop.
    c.stop_content_sharing().await.unwrap();
    assert_eq!(server.requests_to(&l("contentSharingController")).len(), 1);
}

#[tokio::test]
async fn a_failed_content_session_is_forgotten() {
    let server = server();
    let mut c = call();
    assert_eq!(c.content_started(&json!({})), None);
    c.start_content_sharing(whiteboard(), "Board", None)
        .await
        .unwrap();
    // Not started yet: no state link.
    assert!(err_text(c.update_content_state("{}").await).contains("no updateSessionState"));
    let failed = json!({ "callAgentPath": "conversation/addModalityFailure/", "body": { "contentSharing": {
        "transactionEnd": { "phrase": "Not allowed" } } } });
    assert_eq!(c.content_started(&failed), Some(Err("Not allowed".into())));
    assert!(c.my_content().is_none());
    assert!(err_text(c.update_content_state("{}").await).contains("Not sharing content"));

    server.on("POST", &l("addModality"), |_| Reply::text(403, "nope"));
    let e = err_text(c.start_content_sharing(whiteboard(), "B", None).await);
    assert!(
        e.contains("content sharing POST failed (403 Forbidden): nope"),
        "{e}"
    );
    assert!(c.my_content().is_none());
    c.content_link = Some(NOT_TEAMS.into());
    assert!(
        err_text(c.start_content_sharing(whiteboard(), "B", None).await)
            .contains("not a Teams service")
    );
    c.content_link = None;
    assert!(!c.can_share_content());
    assert!(
        err_text(c.start_content_sharing(whiteboard(), "B", None).await).contains("no addModality")
    );
}

fn viewed(corr: &str) -> super::super::content_sharing::Session {
    super::super::content_sharing::Session {
        correlation_id: corr.into(),
        presenter: "8:orgid:presenter".into(),
        content: whiteboard(),
        join_link: Some(l("join")),
        ..Default::default()
    }
}

#[tokio::test]
async fn viewing_content_joins_once_and_follows_its_updates() {
    let server = server();
    server.json(
        "POST",
        &l("join"),
        200,
        json!({ "contentSharing": {
            "links": { "takeControl": l("takeControl") },
            "sessionState": "{\"s\":1}",
            "sequenceNumber": 4,
        } }),
    );
    let mut c = call();
    let s = c.join_content(viewed("v1")).await.unwrap();
    assert_eq!(s.state, "{\"s\":1}");
    assert_eq!(s.sequence, 4);
    assert_eq!(s.links.take_control, Some(l("takeControl")));
    let req = only(&server, &l("join"));
    assert_eq!(
        req.json()["contentSharing"]["links"]["sessionUpdate"],
        cb("conversation/contentSharingUpdate/")
    );
    // Joined already: no second request.
    let again = c.join_content(viewed("v1")).await.unwrap();
    assert_eq!(again, s);
    assert_eq!(server.requests_to(&l("join")).len(), 1);

    let update = |seq: u64, state: &str| {
        json!({ "callAgentPath": "conversation/contentSharingUpdate/", "body": { "contentSharing": {
            "contentSharingCorrelationId": "v1", "sessionState": state, "sequenceNumber": seq } } })
    };
    // An older update changes nothing.
    assert_eq!(c.content_event(&update(3, "old")), None);
    assert_eq!(
        c.content_event(&update(5, "new")),
        Some(("v1".into(), Some("new".into())))
    );
    assert_eq!(c.joined_content["v1"].state, "new");

    // The presenter changes.
    let presenter = json!({ "body": { "contentSharing": {
        "contentSharingCorrelationId": "v1", "presenter": { "id": "8:orgid:NEW" } } } });
    assert_eq!(
        c.content_presenter(&presenter),
        Some(("v1".into(), "8:orgid:new".into(), false))
    );
    assert_eq!(c.content_presenter(&presenter), None);

    let end = json!({ "callAgentPath": "conversation/contentSharingEnd/", "body": { "contentSharing": {
        "contentSharingCorrelationId": "v1" } } });
    assert_eq!(c.content_event(&end), Some(("v1".into(), None)));
    assert!(c.joined_content.is_empty());
    assert_eq!(c.content_event(&json!({})), None);

    let mut s = viewed("v2");
    s.join_link = None;
    assert!(err_text(c.join_content(s).await).contains("no join link"));
}

#[tokio::test]
async fn taking_control_makes_a_viewed_session_ours_until_someone_takes_it_back() {
    let server = server();
    server.json(
        "POST",
        &l("takeControl"),
        200,
        json!({ "contentSharing": {
            "links": { "updateSessionState": l("updateSessionState") },
            "sessionState": "{\"page\":3}",
            "sequenceNumber": 9,
        } }),
    );
    let mut c = call();
    assert!(err_text(c.take_content_control("v1").await).contains("Not viewing"));
    let mut s = viewed("v1");
    s.sequence = 2;
    c.joined_content.insert("v1".into(), s.clone());
    assert!(err_text(c.take_content_control("v1").await).contains("no takeControl link"));
    s.links.take_control = Some(l("takeControl"));
    c.joined_content.insert("v1".into(), s);

    let mine = c.take_content_control("v1").await.unwrap();
    assert!(mine.mine);
    assert_eq!(mine.presenter, me_mri().to_ascii_lowercase());
    assert_eq!(mine.state, "{\"page\":3}");
    assert_eq!(mine.sequence, 9);
    assert_eq!(mine.links.update_state, Some(l("updateSessionState")));
    // The take-control link stays.
    assert_eq!(mine.links.take_control, Some(l("takeControl")));
    assert!(c.joined_content.is_empty());
    assert_eq!(c.my_content(), Some(&mine));
    let body = only(&server, &l("takeControl")).json();
    assert_eq!(body["participants"]["from"]["id"], me_mri());

    // Our own presenter update changes nothing; someone else's takes it.
    let ours =
        json!({ "contentSharing": { "contentSharingCorrelationId": "v1", "presenter": me_mri() } });
    assert_eq!(c.content_presenter(&ours), None);
    let theirs = json!({ "contentSharing": { "contentSharingCorrelationId": "v1", "presenter": "8:orgid:other" } });
    assert_eq!(
        c.content_presenter(&theirs),
        Some(("v1".into(), "8:orgid:other".into(), true))
    );
    assert!(c.my_content().is_none());
    assert!(!c.joined_content["v1"].mine);
    c.forget_content("v1");
    assert!(c.joined_content.is_empty());

    // Someone else takes it over while our takeover is out: ours, answered
    // after, doesn't make it ours again.
    let mut s = viewed("v1");
    s.links.take_control = Some(l("takeControl"));
    c.joined_content.insert("v1".into(), s);
    let apply = c.take_content_control_op("v1").send().await;
    let third = json!({ "contentSharing": { "contentSharingCorrelationId": "v1", "presenter": "8:orgid:third" } });
    assert!(c.content_presenter(&third).is_some());
    match apply(&mut c) {
        super::super::call_request::Applied::Done(r) => {
            assert!(err_text(r).contains("Someone else took control"));
        }
        super::super::call_request::Applied::Then(_) => panic!("one step"),
    }
    assert!(c.my_content().is_none());
    assert_eq!(c.joined_content["v1"].presenter, "8:orgid:third");
}

#[tokio::test]
async fn our_session_ends_with_its_end_event() {
    let _server = server();
    let mut c = call();
    c.my_content = Some(super::super::content_sharing::Session {
        correlation_id: "m1".into(),
        mine: true,
        ..Default::default()
    });
    let end = json!({ "callAgentPath": "conversation/contentSharingEnd/", "body": { "contentSharingCorrelationId": "m1" } });
    assert_eq!(c.content_event(&end), Some(("m1".into(), None)));
    assert!(c.my_content().is_none());
    // A stop with no controller link yet is an error, the session gone.
    c.my_content = Some(super::super::content_sharing::Session {
        correlation_id: "m2".into(),
        ..Default::default()
    });
    assert!(err_text(c.stop_content_sharing().await).contains("no controller link"));
    assert!(c.my_content().is_none());
}

// --- Timers, notes, events, streams ---------------------------------------

#[tokio::test]
async fn a_newer_meeting_timer_is_taken_once_and_published_with_its_number() {
    let server = server();
    let mut c = call();
    assert!(!c.apply_timer(&json!({})));
    let timer = json!({ "body": { "meetingStates": { "timer": {
        "sequenceNumber": 3,
        "value": { "data": "{}", "lastEditTime": "2026-12-01T10:00:00.000Z" },
    } } } });
    assert!(c.apply_timer(&timer));
    assert_eq!(c.timers().sequence, 3);
    assert!(!c.apply_timer(&timer), "the same timer again");

    let adhoc = super::super::meeting_timer::Timer::default_adhoc();
    c.publish_timer(&adhoc).await.unwrap();
    c.publish_agenda(&super::super::meeting_timer::Timer::default_agenda())
        .await
        .unwrap();
    let sent = server.requests_to(&l("updateMeetingStates"));
    assert_eq!(sent.len(), 2);
    let body = sent[0].json();
    assert_eq!(body["meetingStates"]["timer"]["sequenceNumber"], 3);
    assert_eq!(
        body["updateMeetingStatesStatus"],
        cb("conversation/updateMeetingStatesStatus/")
    );
    assert!(body["operationId"].is_string());
    assert_eq!(body["from"]["languageId"], "en-US");

    c.meeting_states_link = None;
    assert!(err_text(c.publish_timer(&adhoc).await).contains("no timer"));
    assert!(
        err_text(c.publish_meeting_states(json!({}), "Notes").await).contains("no meeting states")
    );
}

#[tokio::test]
async fn meeting_states_go_out_with_our_participant() {
    let server = server();
    let c = call();
    let states = json!({ "collabNotes": { "value": "x" } });
    c.publish_meeting_states(states.clone(), "Notes claim")
        .await
        .unwrap();
    let body = only(&server, &l("updateMeetingStates")).json();
    assert_eq!(body["meetingStates"], states);
    assert_eq!(body["from"]["id"], me_mri());
}

#[tokio::test]
async fn the_notes_context_names_the_meeting() {
    let _server = server();
    let mut c = call();
    c.meeting_info = Some(super::super::meeting_info::MeetingInfo {
        title: "Series".into(),
        instance_subject: "This week".into(),
        join_url: "https://teams.microsoft.com/meet/1".into(),
        ical_uid: "uid-1".into(),
        ..Default::default()
    });
    assert_eq!(
        c.notes_context(),
        json!({
            "threadId": "19:meeting_abc@thread.v2",
            "organizer": format!("org-oid@{}", crate::test_support::TENANT),
            "meetingTitle": "This week",
            "meetingUrl": "https://teams.microsoft.com/meet/1",
            "iCalUid": "uid-1",
        })
    );
    assert_eq!(c.organizer_oid(), Some("org-oid"));
    c.meeting_info = None;
    assert_eq!(c.notes_context()["meetingTitle"], "");
    c.notes_organizer = String::new();
    assert_eq!(c.organizer_oid(), None);
    assert!(!c.apply_notes(&json!({})));
    assert_eq!(c.notes(), &Default::default());
}

#[tokio::test]
async fn a_town_hall_attendee_follows_the_stream_and_its_lobby() {
    let _server = server();
    let mut c = call();
    let roster = |where_: &str| {
        json!({ "body": { "participants": {
            me_mri(): { "endpoints": { EP: { where_: {} } } },
            "28:composition-bot": { "endpoints": { "e": { "streamInformation": { "streams": [
                { "urls": ["https://stream.example.test/a/b.m3u8?k=1"], "isPrimary": true,
                  "deliveryPipelineType": "Middle Lane HLS Network" },
            ] } } } },
        } } })
    };
    // Not streaming: a roster changes nothing.
    assert!(!c.apply_stream(&roster("streamLobby")));
    c.streaming = true;
    assert!(c.apply_stream(&roster("streamLobby")));
    assert!(c.in_lobby());
    let url = c.stream().and_then(|s| s.url()).map(str::to_string);
    assert_eq!(
        url.as_deref(),
        Some("https://stream.example.test/a/b.m3u8?k=1")
    );
    assert!(!c.apply_stream(&roster("streamLobby")), "nothing new");
    assert!(c.apply_stream(&roster("stream")));
    assert!(!c.in_lobby());
}

#[tokio::test]
async fn an_events_live_state_and_layout_are_kept_and_sent() {
    let server = server();
    let mut c = call();
    let live = json!({ "meetingDetails": { "meetingCapability": {
        "forceAttendeeStreaming": true,
        "meetingLiveState": { "phase": "staging", "seqNum": 5 },
    } } });
    assert!(c.apply_event(&live));
    assert!(c.event().town_hall);
    assert_eq!(c.event().phase, "staging");
    assert!(!c.apply_event(&live));

    // A layout on its own update keeps the live state.
    let layout = json!({ "body": { "layoutDetails": {
        "layout": { "kind": "SPEAKER", "participants": [
            { "id": "8:orgid:a", "participantId": "pa", "endpointId": "ea", "modality": "VIDEO" }
        ] },
        "sequenceNumber": 7,
    } } });
    assert!(c.apply_event(&layout));
    assert_eq!(c.event().layout.kind, "SPEAKER");
    assert_eq!(c.event().phase, "staging");
    assert_eq!(c.layout_seq, 7);
    // A live state update without a layout keeps the layout.
    assert!(!c.apply_event(&live));
    assert_eq!(c.event().layout.kind, "SPEAKER");
    // The start time and breakout managers come on updates of their own
    // (no meeting capability) and keep the rest.
    assert!(c.apply_event(&json!({ "body": { "conversationStartTime": "2026-12-08T10:00:01Z" } })));
    assert_eq!(c.event().conversation_start, "2026-12-08T10:00:01Z");
    let managers = json!({ "meetingDetails": { "breakoutDetails": { "mainMeetingProperties":
        { "breakoutRoomManagers": [{ "id": "8:orgid:m" }] } } } });
    assert!(c.apply_event(&managers));
    assert_eq!(c.event().breakout_managers, ["8:orgid:m"]);
    assert_eq!(c.event().conversation_start, "2026-12-08T10:00:01Z");
    assert_eq!(c.event().phase, "staging");
    assert_eq!(c.event().layout.kind, "SPEAKER");

    c.update_live_state(true).await.unwrap();
    let body = only(&server, &l("updateMeetingLiveState")).json();
    assert_eq!(
        body["meetingLiveState"],
        json!({ "phase": "live", "sequenceNumber": 5 })
    );
    assert_eq!(
        body["links"]["updateMeetingLiveStateStatus"],
        cb("conversation/updateMeetingLiveStateStatus/")
    );

    // Send live: our own source is named by this call's endpoint.
    let sources = vec![
        super::super::live_event::LayoutSource {
            id: me_mri().to_ascii_uppercase(),
            modality: "VBSS".into(),
            ..Default::default()
        },
        super::super::live_event::LayoutSource {
            id: "8:orgid:a".into(),
            participant_id: "pa".into(),
            endpoint_id: "ea".into(),
            modality: "VIDEO".into(),
        },
    ];
    c.set_meeting_layout(&sources).await.unwrap();
    c.set_meeting_layout(&sources).await.unwrap();
    let sent = server.requests_to(&l("setMeetingLayout"));
    assert_eq!(sent.len(), 2);
    let d = sent[0].json()["layoutDetails"].clone();
    assert_eq!(d["sequenceNumber"], 7);
    assert_eq!(d["layout"]["id"], format!("{CALL_ID}_Preview"));
    assert_eq!(d["layout"]["kind"], "SIDEBYSIDE");
    assert_eq!(d["layout"]["participants"][0]["participantId"], "part-1");
    assert_eq!(d["layout"]["participants"][0]["endpointId"], EP);
    assert_eq!(d["layout"]["participants"][1]["participantId"], "pa");
    assert_eq!(sent[1].json()["layoutDetails"]["sequenceNumber"], 8);

    c.layout_link = None;
    c.live_state_link = None;
    assert!(err_text(c.set_meeting_layout(&sources).await).contains("can't send a layout live"));
    assert!(err_text(c.update_live_state(false).await).contains("no green room"));
}

#[tokio::test]
async fn the_curtain_is_a_user_state_with_its_id() {
    let server = server();
    server.json(
        "POST",
        &l("publishState"),
        200,
        json!({ "publishStateResponse": { "stateId": "curtain-1" } }),
    );
    let mut c = call();
    assert_eq!(
        c.publish_curtain(true).await.unwrap().as_deref(),
        Some("curtain-1")
    );
    let body = only(&server, &l("publishState")).json();
    assert_eq!(
        body["publishedState"],
        super::super::live_event::curtain_state(true, CALL_ID, 1)
    );
}

// --- Interpreter, settings, capability ------------------------------------

#[tokio::test]
async fn meeting_settings_are_put_with_a_rising_sequence_number() {
    let server = server();
    let mut c = call();
    c.update_meeting_settings(json!({ "lockMeeting": true }))
        .await
        .unwrap();
    c.set_ai_interpretation(false).await.unwrap();
    c.set_ai_interpretation_turn_by_turn("en-us", "fr-fr")
        .await
        .unwrap();
    let sent = server.requests_to(&l("updateMeetingSettings"));
    assert_eq!(sent.len(), 3);
    assert!(sent.iter().all(|r| r.method == "PUT"));
    assert_eq!(
        sent[0].json(),
        meeting_options::settings_body(&me(), json!({ "lockMeeting": true }), 1)
    );
    assert_eq!(
        sent[1].json()["meetingSettings"],
        json!({ "aiInterpretationEnabled": false, "aiInterpretationEnabledForAllParticipants": false })
    );
    assert_eq!(sent[2].json()["sequenceNumber"], 3);
    assert_eq!(
        sent[2].json()["meetingSettings"]["aiInterpretationEnabled"],
        true
    );

    c.settings_link = None;
    assert!(err_text(c.set_ai_interpretation(true).await).contains("can't change its settings"));
}

#[tokio::test]
async fn language_groups_are_joined_and_left() {
    let server = server();
    let c = call();
    let op = c.join_meeting_group("French").await.unwrap();
    let join = only(&server, &l("joinMeetingGroup")).json();
    assert_eq!(join["meetingGroupLabel"], "French");
    assert_eq!(join["operationId"], op.as_str());
    assert_eq!(
        join["links"]["joinMeetingGroupStatus"],
        cb("conversation/joinMeetingGroupStatus/")
    );
    c.leave_meeting_group("group-1").await.unwrap();
    let leave = only(&server, &l("leaveMeetingGroup")).json();
    assert_eq!(leave["meetingGroup"], "group-1");

    // Any other refusal isn't retried.
    server.json("POST", &l("joinMeetingGroup"), 403, json!({}));
    assert!(c.join_meeting_group("French").await.is_err());
    assert_eq!(server.requests_to(&l("joinMeetingGroup")).len(), 2);

    let mut c = call();
    c.group_links = (None, None);
    assert!(err_text(c.join_meeting_group("x").await).contains("no language groups"));
    assert!(err_text(c.leave_meeting_group("x").await).contains("no language groups"));
}

#[tokio::test]
async fn the_ai_voice_choice_is_our_own_property() {
    let server = server();
    let mut c = call();
    c.set_ai_voice_consent("1").await.unwrap();
    let body = only(&server, &l("updateParticipantProperties")).json();
    assert_eq!(body["scope"], "self");
    assert_eq!(body["to"][0]["id"], me_mri());
    assert_eq!(
        body["to"][0]["propertyBag"],
        super::super::ai_interpreter::voice_consent_property("1", 1)
    );
    c.properties_link = None;
    assert!(err_text(c.set_ai_voice_consent("0").await).contains("can't update participants"));
    assert!(
        err_text(c.screen_sharer_attributes(1, None).await).contains("can't update participants")
    );
}

#[tokio::test]
async fn screen_sharer_attributes_name_the_source_and_its_size() {
    let server = server();
    let mut c = call();
    c.screen_sharer_attributes(1, Some((1920, 1040, 1080)))
        .await
        .unwrap();
    let body = only(&server, &l("updateParticipantProperties")).json();
    assert_eq!(
        body["to"][0]["propertyBag"]["screenSharerAttributes"],
        json!({
            "value": { "source": 1, "annotationWindowSize": { "width": 1920, "height": 1040, "offset": 0, "fullHeight": 1080 } },
            "sequenceNumber": 1,
        })
    );
    assert_eq!(
        body["links"]["updateParticipantPropertiesStatus"],
        cb("conversation/updateParticipantPropertiesStatus/")
    );
}

#[tokio::test]
async fn renaming_ourselves_sends_the_display_name_override() {
    let server = server();
    let mut c = call();
    c.rename_request("Randy (Lab)", 1, "op-1").await.unwrap();
    let body = only(&server, &l("updateParticipantProperties")).json();
    assert_eq!(body["to"][0]["id"], me_mri());
    assert_eq!(
        body["to"][0]["propertyBag"],
        json!({ "displayNameOverride": { "sequenceNumber": 1, "value": { "displayNameOverrideValue": "Randy (Lab)" } } })
    );
    assert_eq!(body["from"]["id"], me_mri());
    assert_eq!(body["operationId"], "op-1");
    assert!(body.get("scope").is_none());
    c.properties_link = None;
    assert!(err_text(c.rename_request("x", 1, "op-2").await).contains("can't update participants"));
}

#[tokio::test]
async fn interpreter_and_capability_updates_say_when_they_change() {
    let _server = server();
    let mut c = call();
    let on = json!({ "meetingDetails": { "meetingCapability": {
        "aiInterpretationEnabled": true, "lockMeeting": true } } });
    assert!(c.apply_interpretation(&on));
    assert!(c.interpretation().enabled);
    assert!(!c.apply_interpretation(&on));
    assert!(!c.apply_interpretation(&json!({})));
    assert!(c.apply_capability(&on));
    assert!(c.capability().locked);
    assert!(!c.apply_capability(&on));
}

#[tokio::test]
async fn phone_audio_comes_from_the_meeting_details() {
    let _server = server();
    let mut c = call();
    assert!(!c.apply_phone_audio(&json!({})));
    let with_numbers = json!({ "meetingDetails": {
        "meetingCapability": { "allowPstnConferencing": true, "pstnConferencingDialOutType": "Enabled" },
        "pstnDetails": { "acpMcuInfo": { "settings": { "tollNumber": "+18723339415", "participantPasscode": "975755048" } } },
    } });
    assert!(c.apply_phone_audio(&with_numbers));
    assert!(c.phone_audio().available);
    assert_eq!(c.dial_in().map(|d| d.toll.as_str()), Some("18723339415"));
    assert!(!c.apply_phone_audio(&with_numbers));
    // An update without the numbers keeps them.
    let capability_only = json!({ "meetingDetails": {
        "meetingCapability": { "allowPstnConferencing": true, "pstnConferencingDialOutType": "Enabled" },
    } });
    assert!(!c.apply_phone_audio(&capability_only));
    assert!(c.dial_in().is_some());
    assert!(c.phone_audio().available);
}

// --- Small facts ----------------------------------------------------------

#[tokio::test]
async fn the_call_tells_who_and_where_it_is() {
    let _server = server();
    let mut c = call();
    assert_eq!(c.endpoint_id(), Some(EP));
    assert_eq!(c.participant_id(), "part-1");
    assert_eq!(c.call_id(), CALL_ID);
    assert_eq!(c.call_tag(), "1234");
    assert_eq!(c.message_id(), "0");
    assert_eq!(c.answered_by(), Some("Callee"));
    assert_eq!(c.my_endpoint(), (me_mri(), EP.to_string()));
    assert_eq!(
        c.invite_url(),
        Some("https://teams.microsoft.com/meet/123?p=x")
    );
    assert!(c.meeting_started());
    assert!(!c.is_meet_now());
    assert!(!c.shows_ai_indicator());
    assert!(!c.is_group_call());
    assert!(c.joined_roster().is_empty());
    assert!(c.joined_compliance().is_empty());
    assert!(c.joined_details().is_none());
    assert!(c.meeting_info().is_none());
    assert!(c.dial_in().is_none());
    c.group_message_id = Some("42".into());
    assert_eq!(c.message_id(), "42");

    // The conversation's own URL: its controller, else the leave link's.
    assert_eq!(c.conversation_url().as_deref(), Some(CONV));
    c.controller = None;
    c.leave_link = Some(format!("{CONV}/leave?i=1"));
    assert_eq!(c.conversation_url(), Some(format!("{CONV}?i=1")));
    c.leave_link = Some(format!("{CONV}/leave/"));
    assert_eq!(c.conversation_url().as_deref(), Some(CONV));
    c.leave_link = Some(format!("{CONV}/other"));
    assert_eq!(c.conversation_url(), None);
}

#[tokio::test]
async fn merge_legs_are_noted_from_the_roster() {
    let _server = server();
    let mut c = call();
    let roster = json!({ "callAgentPath": "conversation/rosterUpdate/", "body": { "participants": {
        "8:orgid:ABC": { "endpoints": { "e1": {
            "participantId": "leg-1",
            "callLinks": { "replacement": "https://api.flightproxy.teams.microsoft.com/r/abc" },
        } } },
    } } });
    c.note_roster_legs(&roster.to_string());
    assert_eq!(
        c.remote_leg("8:orgid:abc"),
        Some(json!({
            "replaces": "https://api.flightproxy.teams.microsoft.com/r/abc",
            "replacementTargetParticipantId": "leg-1",
        }))
    );
    assert_eq!(c.remote_leg("8:orgid:ABC"), c.remote_leg("8:orgid:abc"));
    assert_eq!(c.remote_leg("8:orgid:other"), None);
}

// --- A failed join's late answer ------------------------------------------

fn late_answer(tag: &str, links: Value) -> event_hub::Event {
    event_hub::Event {
        kind: EventKind::Call,
        json: json!({
            "callTag": tag,
            "callAgentPath": "call/acceptance/",
            "body": { "callAcceptance": { "mediaContent": { "blob": "v=0" }, "links": links } },
        })
        .to_string(),
        session: crate::auth::session(),
    }
}

async fn until(server: &MockServer, prefix: &str) -> Request {
    for _ in 0..200 {
        if let Some(r) = server.requests_to(prefix).into_iter().next() {
            return r;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("nothing sent to {prefix}");
}

#[tokio::test]
async fn a_late_answer_to_a_failed_join_is_hung_up() {
    let server = server();
    let (tx, rx) = tokio::sync::broadcast::channel(8);
    end_late_leg(
        rx,
        "t1".into(),
        crate::auth::token_hosts::http_client(),
        "test-skype".into(),
    );
    // Another call's answer and other events are let by.
    tx.send(late_answer("t2", json!({ "callLeg": leg("otherLeg") })))
        .unwrap();
    tx.send(event_hub::Event {
        kind: EventKind::Chat,
        json: "{}".into(),
        session: crate::auth::session(),
    })
    .unwrap();
    tx.send(late_answer("t1", json!({ "callLeg": leg("lateLeg") })))
        .unwrap();
    let req = until(&server, &leg("lateLeg")).await;
    assert_eq!(req.method, "DELETE");
    assert_eq!(req.header("x-skypetoken"), Some("test-skype"));
    assert_eq!(
        req.json()["callEnd"]["phrase"],
        "CallEndReasonLocalUserInitiated"
    );
    assert!(server.requests_to(&leg("otherLeg")).is_empty());
}

#[tokio::test]
async fn a_late_answer_without_a_leg_is_ended_by_its_end_link() {
    let server = server();
    let (tx, rx) = tokio::sync::broadcast::channel(8);
    end_late_leg(
        rx,
        "t1".into(),
        crate::auth::token_hosts::http_client(),
        "test-skype".into(),
    );
    // A foreign leg isn't sent our token; the end link is used instead.
    tx.send(late_answer(
        "t1",
        json!({ "callLeg": NOT_TEAMS, "end": leg("lateEnd") }),
    ))
    .unwrap();
    let req = until(&server, &leg("lateEnd")).await;
    assert_eq!(req.method, "POST");
    assert_eq!(req.json(), json!({}));
    assert!(server.requests_to("https://evil.example.com").is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_late_answer_watch_ends_after_its_time_or_its_events() {
    let (tx, rx) = tokio::sync::broadcast::channel::<event_hub::Event>(8);
    end_late_leg(rx, "t1".into(), reqwest::Client::new(), String::new());
    tokio::task::yield_now().await;
    assert_eq!(tx.receiver_count(), 1);
    tokio::time::sleep(LATE_LEG_WATCH + Duration::from_secs(1)).await;
    assert_eq!(tx.receiver_count(), 0, "the watch gave up");

    // An answer with nothing to end ends it too.
    let (tx, rx) = tokio::sync::broadcast::channel::<event_hub::Event>(8);
    end_late_leg(rx, "t1".into(), reqwest::Client::new(), String::new());
    tx.send(late_answer("t1", json!({}))).unwrap();
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert_eq!(tx.receiver_count(), 0);
}

// --- Kept conversations, chats, starting calls ----------------------------

fn kept(leave_link: Option<String>, controller: &str) -> KeptConversation {
    KeptConversation {
        join_url: "https://teams.microsoft.com/l/meetup-join/x".into(),
        link: MeetingLink::by_code_at("https://teams.microsoft.com/meet/", "123", "p"),
        controller: controller.into(),
        leave_link,
        participant_id: "part-k".into(),
        tag: "abcd".into(),
        meeting_data: None,
        me: me(),
        http: crate::auth::token_hosts::http_client(),
        skype_token: "test-skype".into(),
    }
}

#[tokio::test]
async fn a_kept_conversation_is_left_at_its_leave_link_or_its_controllers() {
    let server = server();
    let k = kept(None, &format!("{CONV}?i=1"));
    assert_eq!(k.call_tag(), "abcd");
    k.leave().await.unwrap();
    let req = only(&server, &format!("{CONV}/leave?i=1"));
    assert_eq!(req.json(), leave_body(&me()));
    assert_ic3(&req);

    kept(None, &format!("{CONV}/")).leave().await.unwrap();
    assert_eq!(server.requests_to(&format!("{CONV}/leave")).len(), 2);
    kept(Some(l("leaveKept")), CONV).leave().await.unwrap();
    only(&server, &l("leaveKept"));
}

#[tokio::test]
async fn a_kept_conversation_keeps_its_meeting_data() {
    let _server = server();
    let mut k = kept(None, CONV);
    let update = |tag: &str| {
        json!({ "callTag": tag, "callAgentPath": "conversation/conversationUpdate/",
                "body": { "meetingData": { "meetingCode": "555", "passcode": "pw" } } })
        .to_string()
    };
    k.note_event(&update("other"));
    assert_eq!(k.meeting_data, None);
    k.note_event(&update("abcd"));
    assert_eq!(
        k.meeting_data,
        Some(json!({ "meetingCode": "555", "passcode": "pw" }))
    );
}

#[tokio::test]
async fn a_one_on_one_thread_names_its_other_member() {
    let server = MockServer::start();
    server.sign_in();
    let thread = "19:uni01_outgoingtestaaaa@thread.v2";
    server.json(
        "GET",
        "https://amer.ng.msg.teams.microsoft.com/v1/threads/",
        200,
        json!({ "members": [ { "id": me_mri() }, { "id": "8:orgid:Other" } ] }),
    );
    assert_eq!(thread_callee(thread).await.unwrap(), "8:orgid:other");

    let group = "19:uni01_outgoingtestbbbb@thread.v2";
    server.json(
        "GET",
        "https://amer.ng.msg.teams.microsoft.com/v1/threads/",
        200,
        json!({ "members": [ { "id": me_mri() }, { "id": "8:orgid:b" }, { "id": "8:orgid:c" } ] }),
    );
    assert!(err_text(thread_callee(group).await).contains("Not a one-on-one chat"));
}

/// A signed-in user whose region names the conversation service.
fn with_conversation_service(server: &MockServer) {
    let mut c = signed_in_config();
    c.set_region_gtms(json!({
        "chatService": "https://amer.ng.msg.teams.microsoft.com",
        "middleTier": "https://teams.microsoft.com/api/mt/amer",
        "calling_conversationServiceUrl": "https://api.flightproxy.teams.microsoft.com/api/v2/epconv",
    }));
    server.sign_in_with(c);
}

/// A Leave that never comes (its sender kept: a dropped one is a Leave).
fn never() -> tokio::sync::oneshot::Receiver<()> {
    let (leave, cancel) = tokio::sync::oneshot::channel();
    std::mem::forget(leave);
    cancel
}

/// How long calls on this thread wait for the push channel here (not
/// `ENDPOINT_WAIT`'s 30 s).
const SHORT_WAIT: std::time::Duration = std::time::Duration::from_millis(50);

/// Every call waits for the push channel when it hasn't connected, and
/// fails only once the wait is over (not at once, TASK-0803), with nothing
/// sent to the conversation service.
#[tokio::test]
async fn without_the_push_channel_calls_wait_then_fail_with_nothing_sent() {
    let server = MockServer::start();
    with_conversation_service(&server);
    crate::trouter::test_endpoint::set_wait(Some(SHORT_WAIT));
    let link = MeetingLink::parse_short("https://teams.microsoft.com/meet/123456?p=abc").unwrap();
    // (None on this thread, whatever another test published meanwhile.)
    crate::trouter::test_endpoint::set(None);
    let push = "Push channel didn't connect in time";
    let started = std::time::Instant::now();
    let errors = [
        err_text(place_call("19:a_b@unq.gbl.spaces", "8:orgid:b", true, never()).await),
        err_text(place_call_tagged("19:a_b@unq.gbl.spaces", "8:orgid:b", "tag", never()).await),
        err_text(call_phone("4:+15551234567", never()).await),
        err_text(call_own_voicemail(never()).await),
        err_text(call_personal_attendant(never()).await),
        err_text(unpark_call("", 123, never()).await),
        err_text(place_transfer_call("", "8:orgid:x", &Default::default(), "tag", never()).await),
        err_text(join_meeting(&link, "tag", never()).await),
        err_text(preheat_meeting(&link, "tag", never()).await),
        err_text(
            start_group_call(
                "19:group@thread.v2",
                signaling::GroupCallKind::Join,
                never(),
            )
            .await,
        ),
        err_text(start_channel_meeting("19:c@thread.tacv2", "Sync", Some("17"), never()).await),
        err_text(resolve_meeting_id("123 456", "p w").await),
        err_text(
            keep_conversation("https://teams.microsoft.com/l/meetup-join/x", &link, CONV).await,
        ),
    ];
    for e in &errors {
        assert!(e.contains(push), "{e}");
    }
    // Each waited its time out first.
    let calls = u32::try_from(errors.len()).unwrap();
    assert!(started.elapsed() >= SHORT_WAIT * calls);
    // Nothing was sent to the conversation service.
    assert!(server.requests_to("https://api.flightproxy").is_empty());
    crate::trouter::test_endpoint::set_wait(None);
}

/// A call placed before the push channel has connected (OST just started)
/// waits for it and goes on with its endpoint once it's there (TASK-0803).
#[tokio::test]
async fn a_call_placed_before_the_push_channel_connects_goes_on_once_it_does() {
    // (None on this thread, whatever another test published meanwhile.)
    crate::trouter::test_endpoint::set(None);
    let connects = tokio::spawn(async {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        crate::trouter::test_endpoint::set(Some((SURL.into(), EP.into())));
    });
    let started = std::time::Instant::now();
    let endpoint = push_channel(&mut never()).await.unwrap();
    assert_eq!(endpoint, (SURL.to_string(), EP.to_string()));
    assert!(started.elapsed() >= std::time::Duration::from_millis(100));
    connects.await.unwrap();
    // Connected already: at once, even as Leave comes.
    let (leave, mut cancel) = tokio::sync::oneshot::channel();
    leave.send(()).unwrap();
    assert_eq!(push_channel(&mut cancel).await.unwrap().1, EP);
    crate::trouter::test_endpoint::set(None);
}

/// Leave while the call waits for the push channel withdraws it then, as
/// a cancelled call (no error shown), with nothing sent.
#[tokio::test]
async fn leaving_a_call_waiting_for_the_push_channel_stops_it() {
    let server = MockServer::start();
    with_conversation_service(&server);
    let (leave, cancel) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let _ = leave.send(());
    });
    // (None on this thread, whatever another test published meanwhile.)
    crate::trouter::test_endpoint::set(None);
    let started = std::time::Instant::now();
    let e = err_text(place_call("19:a_b@unq.gbl.spaces", "8:orgid:b", false, cancel).await);
    assert_eq!(e, "Call cancelled");
    assert!(started.elapsed() >= std::time::Duration::from_millis(100));
    assert!(started.elapsed() < crate::trouter::ENDPOINT_WAIT);
    assert!(server.requests_to("https://api.flightproxy").is_empty());
}

#[tokio::test]
async fn the_test_call_makes_sure_the_echo_chat_exists_first() {
    let server = MockServer::start();
    with_conversation_service(&server);
    server.json(
        "GET",
        "https://amer.ng.msg.teams.microsoft.com/v1/threads/",
        200,
        json!({}),
    );
    // (None on this thread, whatever another test published meanwhile.)
    crate::trouter::test_endpoint::set(None);
    crate::trouter::test_endpoint::set_wait(Some(SHORT_WAIT));
    let e = err_text(start_test_call(never()).await);
    crate::trouter::test_endpoint::set_wait(None);
    assert!(e.contains("Push channel didn't connect in time"), "{e}");
    // (Looked up alongside the call's own preparation, TASK-0497.)
    for _ in 0..200 {
        if !server
            .requests_to("https://amer.ng.msg.teams.microsoft.com/v1/threads/")
            .is_empty()
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let looked = server.requests_to("https://amer.ng.msg.teams.microsoft.com/v1/threads/");
    assert_eq!(looked.len(), 1);
    assert!(looked[0].url.contains("view=msnp24Equivalent"));
}

#[tokio::test]
async fn a_call_without_a_conversation_service_fails_early() {
    let server = MockServer::start();
    // The test profile's region has no conversation service.
    server.sign_in();
    let e = err_text(call_phone("4:+15551234567", never()).await);
    assert!(e.contains("No conversation service URL"), "{e}");
}

#[tokio::test]
async fn what_isnt_a_chat_channel_post_phone_or_meeting_id_is_refused() {
    assert!(
        err_text(
            start_group_call(
                "19:a_b@unq.gbl.spaces",
                signaling::GroupCallKind::Ring,
                never()
            )
            .await
        )
        .contains("Not a group chat")
    );
    assert!(
        err_text(start_channel_meeting("19:c@thread.v2", "S", None, never()).await)
            .contains("Not a channel")
    );
    assert!(
        err_text(start_channel_meeting("19:c@thread.tacv2", "S", Some(""), never()).await)
            .contains("Not a post")
    );
    assert!(
        err_text(start_channel_meeting("19:c@thread.tacv2", "S", Some("12a"), never()).await)
            .contains("Not a post")
    );
    assert!(err_text(call_phone("8:orgid:x", never()).await).contains("Not a phone number"));
    assert!(err_text(call_phone("4:", never()).await).contains("Not a phone number"));
    assert!(err_text(resolve_meeting_id("12a", "").await).contains("Not a meeting ID"));
    assert!(err_text(resolve_meeting_id("  ", "").await).contains("Not a meeting ID"));
}

#[test]
fn meeting_links_by_code_name_the_meeting_data() {
    let m = MeetingLink::by_code_at("https://teams.microsoft.com/meet/", "123", "");
    assert_eq!(m.thread_id, "");
    assert_eq!(m.message_id, "0");
    assert_eq!(
        m.meeting_data,
        Some(json!({
            "meetingCode": "123",
            "passcode": null,
            "meetingUrl": "https://teams.microsoft.com/meet/123?p=",
        }))
    );
    assert_eq!(m.options_url(), None);
    assert_eq!(
        m.chat_url(),
        "https://teams.microsoft.com/l/chat//conversations"
    );
    let tag = new_call_tag();
    assert_eq!(tag.len(), 12);
    assert!(tag.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_ne!(tag, new_call_tag());
}

#[test]
fn the_first_lobby_check_reads_our_endpoint_in_the_join_roster() {
    let resp = |ep: Value| {
        json!({ "conversationResponse": { "roster": { "participants": {
            "8:orgid:me": { "endpoints": { EP: ep } },
        } } } })
        .to_string()
    };
    assert!(endpoint_in_lobby(&resp(json!({ "lobby": {} })), EP));
    assert!(!endpoint_in_lobby(
        &resp(json!({ "lobby": {}, "call": {} })),
        EP
    ));
    assert!(!endpoint_in_lobby(&resp(json!({ "call": {} })), EP));
    assert!(!endpoint_in_lobby(&resp(json!({ "lobby": {} })), "other"));
    assert!(!endpoint_in_lobby("not json", EP));
    assert!(!endpoint_in_lobby("{}", EP));
}

#[test]
fn create_response_fields_are_read_where_either_shape_puts_them() {
    let flat = json!({
        "meetingDetails": { "shortJoinUrl": "https://teams.microsoft.com/meet/9", "joinUrl": "https://teams.microsoft.com/l/x" },
        "conversationController": CONV,
        "activeModalities": { "groupChat": { "threadId": "19:t@thread.v2", "lobbyThreadId": "" } },
        "links": { "leave": l("leave") },
    })
    .to_string();
    assert_eq!(
        invite_url(&flat).as_deref(),
        Some("https://teams.microsoft.com/meet/9")
    );
    assert_eq!(controller_link(&flat).as_deref(), Some(CONV));
    assert_eq!(
        group_chat_field(&flat, "threadId").as_deref(),
        Some("19:t@thread.v2")
    );
    assert_eq!(group_chat_field(&flat, "lobbyThreadId"), None);
    assert_eq!(leave_link(&flat), Some(l("leave")));

    let nested = json!({ "conversationResponse": {
        "meetingDetails": { "joinUrl": "https://teams.microsoft.com/l/meetup-join/y", "shortJoinUrl": "https://evil.example.com/m" },
        "conversationController": NOT_TEAMS,
        "links": { "publishState": l("publishState"), "removeState": NOT_TEAMS },
    } })
    .to_string();
    assert_eq!(
        invite_url(&nested).as_deref(),
        Some("https://teams.microsoft.com/l/meetup-join/y")
    );
    // A foreign controller or link isn't taken.
    assert_eq!(controller_link(&nested), None);
    assert_eq!(
        conversation_link(&nested, "publishState"),
        Some(l("publishState"))
    );
    assert_eq!(conversation_link(&nested, "removeState"), None);
    for bad in ["", "not json"] {
        assert_eq!(invite_url(bad), None);
        assert_eq!(controller_link(bad), None);
        assert_eq!(conversation_link(bad, "leave"), None);
        assert_eq!(group_chat_field(bad, "threadId"), None);
        assert_eq!(leave_link(bad), None);
    }
}

#[test]
fn mute_results_arrive_on_the_async_callback() {
    let result = json!({ "callAgentPath": "conversation/muteUnmuteAsync/", "body": {
        "muteUnmuteResponseAsync": { "8:orgid:X": [{ "reason": "success" }], "8:orgid:Y": [] },
    } })
    .to_string();
    assert_eq!(
        muted_by_async_result(&result),
        Some(vec!["8:orgid:x".to_string()])
    );
    let other = json!({ "callAgentPath": "conversation/rosterUpdate/", "body": {} }).to_string();
    assert_eq!(muted_by_async_result(&other), None);
    assert_eq!(muted_by_async_result("nope"), None);
    assert_eq!(
        mute_callback(SURL, EP, "op-1"),
        format!("{SURL}callAgent/{EP}/op-1/conversation/muteUnmuteAsync/")
    );
}

#[test]
fn a_call_end_reads_as_its_phrase_and_code() {
    let e = CallEnded {
        code: 403,
        sub_code: 5745,
        phrase: "Conversation ending".into(),
    };
    assert!(e.not_allowed_in_breakout_room());
    assert_eq!(e.to_string(), "Conversation ending (403)");
    let any: &dyn std::error::Error = &e;
    assert!(any.source().is_none());
    // An end with a null body reads its fields from the top.
    let top = json!({ "callAgentPath": "conversation/conversationEnd/", "body": null, "code": 410, "phrase": "Gone" })
        .to_string();
    let e = CallEnded::from_event(&top).unwrap();
    assert_eq!((e.code, e.phrase.as_str()), (410, "Gone"));
    assert!(!e.not_allowed_in_breakout_room());
    assert_eq!(CallEnded::from_event("{}"), None);
}

#[test]
fn read_answer_reads_ends_rejections_and_the_links_of_an_answer() {
    let end = json!({ "callAgentPath": "call/end/", "body": { "callEnd": { "code": 487, "phrase": "Cancelled" } } });
    assert_eq!(
        read_answer(&end.to_string()).map(|r| r.err()),
        Some(Some("Cancelled (487)".to_string()))
    );
    let early = json!({ "body": { "mediaAnswer": {
        "mediaContent": { "blob": "v=0 early" } },
        "links": { "mediaRenegotiation": leg("reneg"), "updateMediaDescriptions": l("d") } } });
    let a = read_answer(&early.to_string()).unwrap().ok().unwrap();
    assert!(a.provisional);
    assert_eq!(a.sdp, "v=0 early");
    assert_eq!(a.renegotiation, Some(leg("reneg")));
    assert_eq!(a.media_descriptions, Some(l("d")));
    let lobby = json!({ "body": { "callAcceptance": {
        "acceptedCallModalities": [],
        "acceptedBy": { "displayName": "  " },
        "links": { "replacement": leg("r"), "end": leg("end") } } } });
    let a = read_answer(&lobby.to_string()).unwrap().ok().unwrap();
    assert!(a.in_lobby);
    assert!(!a.provisional);
    assert_eq!(a.sdp, "");
    assert_eq!(a.answered_by, None);
    assert_eq!(a.replace, Some(leg("r")));
    assert_eq!(a.end, Some(leg("end")));
    // Neither an answer nor an end.
    assert!(read_answer(&json!({ "body": {} }).to_string()).is_none());
    assert!(read_answer("not json").is_none());
}

#[test]
fn an_ongoing_call_is_joined_only_at_a_teams_address() {
    let live = |url: &str, data: Option<Value>| crate::api::LiveCall {
        call_id: "call-1".into(),
        conversation_url: url.into(),
        conversation_type: "scheduledMeeting".into(),
        initiator: String::new(),
        initiator_name: String::new(),
        meeting_data: data,
    };
    let data = json!({ "meetingCode": "1", "passcode": null });
    let teams = live(CONV, Some(data.clone()));
    assert_eq!(ongoing_join(&teams), Some((CONV, Some(&data))));
    let plain = live(CONV, None);
    assert_eq!(ongoing_join(&plain), Some((CONV, None)));
    assert_eq!(ongoing_join(&live(NOT_TEAMS, Some(data))), None);
}

/// A compliance recorder that starts before a preheated call is joined is
/// kept with the call (note_compliance), so the joined call shows it
/// (TASK-0642, Codex).
#[tokio::test]
async fn a_preheated_call_keeps_recorder_updates_for_its_join() {
    let _server = server();
    let mut c = call();
    assert!(c.joined_compliance().is_empty());
    let bot = "28:11111111-2222-3333-4444-555555555555";
    let ev = json!({ "callAgentPath": "conversation/rosterUpdate/", "body": { "participants": {
        bot: { "state": "active", "endpoints": { "e1": { "endpointMetadata": { "__platform": { "recording": { "compliance": {
            "state": "Active", "targets": { "8:orgid:ann": {} } } } } } } } }
    } } });
    c.note_compliance(&ev);
    let kept = c.joined_compliance();
    assert_eq!(kept.len(), 1);
    assert!(kept[0].active());
    // And an event with no recorder changes nothing.
    c.note_compliance(&json!({ "body": { "participants": {} } }));
    assert_eq!(c.joined_compliance().len(), 1);
}

/// A recorder named only in reduced form while the call is preheated is
/// kept with the call, to be asked about once it is joined (Codex).
#[test]
fn a_reduced_recorder_seen_while_preheated_is_kept() {
    let mut c = call();
    let ev = serde_json::json!({ "body": { "participants": {
        "28:rec": { "details": { "displayName": "Recorder" }, "state": "active" } } } });
    c.note_compliance(&ev);
    c.note_compliance(&ev);
    assert_eq!(c.reduced_bots(), ["28:rec"]);
    assert!(c.joined_compliance().is_empty());
}

/// A recorder that leaves and comes back in reduced form while the call is
/// preheated (or waits in the lobby on the way back from a breakout room)
/// loses its departure state, so the participant list's answer once the
/// call is ours counts (Codex).
#[test]
fn a_recorder_back_while_preheated_loses_its_departure() {
    use super::super::compliance::{ComplianceRecording, combined, filled};
    let mut c = call();
    let full = serde_json::json!({ "body": { "participants": { "28:rec": { "state": "active", "version": 3,
        "endpoints": { "e1": { "endpointMetadata": { "__platform": { "recording": { "compliance": {
            "state": "Active", "targets": { "x": "8:orgid:ann" } } } } } } } } } } });
    c.note_compliance(&full);
    c.note_compliance(&serde_json::json!({ "body": { "participants": {
        "28:rec": { "state": "inactive", "version": 4 } } } }));
    assert_eq!(c.joined_compliance()[0].state, "Inactive");
    // Back, reduced: the departure goes, and the answer is taken.
    c.note_compliance(&serde_json::json!({ "body": { "participants": {
        "28:rec": { "details": { "displayName": "" }, "state": "active" } } } }));
    assert!(c.joined_compliance().is_empty());
    assert_eq!(c.reduced_bots(), ["28:rec"]);
    let answer = ComplianceRecording {
        bot: "28:rec".into(),
        state: "Active".into(),
        targets: vec!["8:orgid:ann".into()],
        version: 0,
    };
    assert!(
        combined(&filled(&c.joined_compliance(), &[answer]))
            .unwrap()
            .active()
    );
    // A recorder named reduced that never left keeps its state.
    let mut d = call();
    d.note_compliance(&full);
    d.note_compliance(&serde_json::json!({ "body": { "participants": {
        "28:rec": { "details": { "displayName": "" }, "state": "active" } } } }));
    assert!(d.joined_compliance()[0].active());
}

/// A meeting held for a breakout room takes its capability updates (Allow
/// reactions turned off there) and comes back with them (TASK-0897).
#[test]
fn a_held_meeting_takes_its_capability_updates_and_comes_back_with_them() {
    let mut c = call();
    let update = |allowed: bool| {
        serde_json::json!({ "callAgentPath": "conversation/conversationUpdate/",
            "body": { "conversationUpdate": { "meetingDetails": { "meetingCapability": {
                "allowTeamsMeetingReactions": allowed, "attendeeRestrictions": 4 } } } } })
    };
    assert!(c.apply_capability(&update(true)));
    c.set_held(true);
    assert!(c.apply_capability(&update(false)));
    c.set_held(false);
    assert!(!c.is_held());
    assert_eq!(c.capability().reactions, Some(false));
    assert_eq!(c.capability().attendee_restrictions, 4);
    // An update that leaves Allow reactions out keeps it.
    c.apply_capability(&serde_json::json!({ "body": { "conversationUpdate": {
        "meetingDetails": { "meetingCapability": { "lockMeeting": true } } } } }));
    assert!(c.capability().locked);
    assert_eq!(c.capability().reactions, Some(false));
}

// --- The participant list as given, the recorder's invitation, re-offers
// without media (TASK-0657) ------------------------------------------------

#[tokio::test]
async fn the_participant_list_comes_back_as_the_service_answers_it() {
    let server = server();
    // (A compliance recorder's endpoints, which the roster form leaves out,
    // are what this reply is read for: TASK-0642.)
    let reply = json!({ "response": { "participants": [
        { "id": "28:bdd75849-e0a6-4cce-8fc1-d7c0d4da43e5", "endpoints": [{ "id": "e1" }] }
    ] } });
    server.json("POST", &l("getAllParticipants"), 200, reply.clone());
    let c = call();
    let request = c.participants_reply_request().unwrap();
    // Sent without the call.
    drop(c);
    assert_eq!(request.await.unwrap(), reply);
    let req = only(&server, &l("getAllParticipants"));
    assert_eq!(
        req.json(),
        json!({ "from": me(), "scope": "call", "scenario": 0 })
    );
    let mut c = call();
    c.all_participants = None;
    assert!(err_text(c.participants_reply_request()).contains("No participant list"));
    assert_eq!(server.requests_to(&l("getAllParticipants")).len(), 1);
}

#[tokio::test]
async fn the_recorder_is_invited_only_through_a_teams_add_participant_link() {
    let server = server();
    server.json(
        "POST",
        "https://login.microsoftonline.com/",
        200,
        json!({ "access_token": "minted-recorder", "expires_in": 3600, "token_type": "Bearer" }),
    );
    let meeting = super::super::recorder::Meeting {
        title: "Weekly".into(),
        ical_uid: "ical-1".into(),
        ..Default::default()
    };
    call().add_recorder_request(&meeting).await.unwrap();
    let req = only(&server, &l("addParticipant"));
    assert_bearer(&req);
    assert_eq!(req.header("x-microsoft-skype-chain-id"), Some(CALL_ID));
    let body = req.json();
    assert_eq!(
        body["participants"]["to"][0]["id"],
        super::super::recorder::RECORDER_BOT_MRI
    );
    assert_eq!(body["participants"]["from"]["id"], me_mri());
    let bot = &body["participantInvitationData"]["botData"];
    assert_eq!(bot["callId"], CALL_ID);
    assert_eq!(bot["threadId"], "19:meeting_abc@thread.v2");
    assert_eq!(bot["iCalUid"], "ical-1");
    // Its answer comes back on our callbacks.
    assert_eq!(
        body["links"]["addParticipantSuccess"],
        cb("conversation/addParticipantSuccess/")
    );
    assert_eq!(
        body["links"]["addParticipantFailure"],
        cb("conversation/addParticipantFailure/")
    );

    // No link, or one that isn't Teams': refused, nothing sent.
    let mut c = call();
    c.add_participant_link = Some(NOT_TEAMS.into());
    assert!(err_text(c.add_recorder_request(&meeting).await).contains("not a Teams service link"));
    c.add_participant_link = None;
    assert!(err_text(c.add_recorder_request(&meeting).await).contains("No addParticipant link"));
    assert_eq!(server.requests_to(&l("addParticipant")).len(), 1);
    assert!(server.requests_to("https://evil.example.com/").is_empty());
}

#[tokio::test]
async fn a_media_change_needs_a_renegotiation_link_and_media() {
    let server = server();
    let mut c = call();
    // (The test call has no media.)
    assert!(
        err_text(
            c.offer_media(super::super::webrtc_audio::Reoffer::Camera(true))
                .await
        )
        .contains("No media to change")
    );
    c.renegotiation_link = None;
    assert!(
        err_text(
            c.offer_media(super::super::webrtc_audio::Reoffer::Share(true))
                .await
        )
        .contains("can't renegotiate media")
    );
    assert!(!c.reoffer_pending());
    assert!(server.requests_to(&leg("mediaRenegotiation")).is_empty());
}

// --- The callbacks moved to a new Trouter address (TASK-0914) ------------

/// A newer Trouter session than the call's (the socket reconnected): its
/// surl (without a call's tag) and endpoint id.
const NEW_SESSION: &str = "https://pub-ent-usea-02-t.trouter.teams.microsoft.com/v4/f/def/";
const NEW_EP: &str = "ep-2";

/// The call's callback base at [`NEW_SESSION`]: its tag kept.
fn new_base() -> (String, String) {
    (format!("{NEW_SESSION}x1234/"), NEW_EP.into())
}

fn new_cb(path: &str) -> String {
    signaling::trouter_callback(&new_base().0, NEW_EP, path)
}

#[tokio::test]
async fn a_new_trouter_address_registers_the_conversations_callbacks_there_as_teams_does() {
    let server = server();
    let mut c = call();
    let update = c.links_update_for(NEW_SESSION, NEW_EP).expect("an update");
    assert_eq!(update.to(), &new_base());
    update.send().await.unwrap();
    let req = only(&server, &l("notificationLinks"));
    assert_ic3(&req);
    // Teams 26334's sendToUpdateConversationLinks(true): our participant,
    // the roster's callback and the conversation's, built at the new URL.
    assert_eq!(
        req.json(),
        json!({
            "participants": { "from": me() },
            "roster": { "type": "Delta", "rosterUpdate": new_cb("conversation/rosterUpdate/") },
            "links": {
                "conversationEnd": new_cb("conversation/conversationEnd/"),
                "conversationUpdate": new_cb("conversation/conversationUpdate/"),
            },
        })
    );
    // Our participant is the one that joined: its endpoint id stays.
    assert_eq!(req.json()["participants"]["from"]["endpointId"], EP);
    // Nothing else was sent.
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn the_calls_new_requests_name_the_new_address_at_once() {
    let server = server();
    let mut c = call();
    let _ = c.links_update_for(NEW_SESSION, NEW_EP).expect("an update");
    // (Before the conversation answered: the old address is gone anyway.)
    c.admit_request("8:orgid:x", "X", false).await.unwrap();
    let body = only(&server, &l("admit")).json().to_string();
    assert!(
        body.contains(&new_cb("conversation/admitParticipantFailure/")),
        "{body}"
    );
    assert!(!body.contains(SURL), "{body}");
    // Re-offers are acknowledged at the new address too.
    assert_eq!(c.me.1, new_cb("call/mediaAcknowledgement/"));
}

#[test]
fn the_callbacks_move_once_per_address() {
    let _server = server();
    let mut c = call();
    // The address they're at already: nothing to send.
    assert!(
        c.links_update_for(
            "https://pub-ent-usea-01-t.trouter.teams.microsoft.com/v4/f/abc/",
            EP
        )
        .is_none()
    );
    assert!(c.links_update_for(NEW_SESSION, NEW_EP).is_some());
    assert!(c.links_update_for(NEW_SESSION, NEW_EP).is_none());
    // A third session: they move again, from the second.
    let third = "https://pub-ent-usea-03-t.trouter.teams.microsoft.com/v4/f/ghi/";
    let update = c.links_update_for(third, "ep-3").expect("an update");
    let body = update.body().to_string();
    assert!(
        body.contains(&format!("{third}x1234/callAgent/ep-3/")),
        "{body}"
    );
    assert!(
        !body.contains("/v4/f/def/") && !body.contains("/v4/f/abc/"),
        "{body}"
    );
}

#[test]
fn without_a_notification_link_the_callbacks_move_and_nothing_is_sent() {
    let _server = server();
    let mut c = call();
    c.notification_link = None;
    crate::trouter::test_endpoint::set(Some((NEW_SESSION.into(), NEW_EP.into())));
    assert!(c.callbacks_behind_live_session());
    assert!(c.links_update_for(NEW_SESSION, NEW_EP).is_none());
    assert_eq!(c.callbacks, new_base());
    // Not behind any more: the call slot doesn't nudge for it again.
    assert!(!c.callbacks_behind_live_session());
    crate::trouter::test_endpoint::set(None);
}

#[test]
fn without_the_joins_roster_callback_one_is_built_at_the_new_address() {
    let _server = server();
    let mut c = call();
    c.registered = Value::Null;
    let update = c.links_update_for(NEW_SESSION, NEW_EP).expect("an update");
    assert_eq!(
        update.body()["roster"],
        json!({ "type": "Delta", "rosterUpdate": new_cb("conversation/rosterUpdate/") })
    );
}

#[tokio::test]
async fn a_refused_links_update_names_its_status() {
    let server = server();
    server.on("POST", &l("notificationLinks"), |_| {
        Reply::text(500, "secret detail")
    });
    let mut c = call();
    let update = c.links_update_for(NEW_SESSION, NEW_EP).unwrap();
    let e = err_text(update.send().await);
    assert!(
        e.contains("UpdateConversationLinks failed: HTTP 500"),
        "{e}"
    );
    assert!(!e.contains("secret detail"), "{e}");
}

#[test]
fn pushes_reach_the_new_session_only_once_the_conversation_took_the_callbacks_there() {
    let _server = server();
    let mut c = call();
    crate::trouter::test_endpoint::set(Some((NEW_SESSION.into(), NEW_EP.into())));
    assert!(!c.pushes_reach_live_session());
    let update = c.links_update_for(NEW_SESSION, NEW_EP).unwrap();
    // Asked, not answered yet: still the old address.
    assert!(!c.pushes_reach_live_session());
    assert_eq!(c.relinks(), 0);
    update.answered(3);
    assert!(c.pushes_reach_live_session());
    assert_eq!((c.relinks(), c.pushes_at_relink()), (1, 3));
    // Told again: no second move (nor a newer push count).
    update.answered(5);
    assert_eq!((c.relinks(), c.pushes_at_relink()), (1, 3));
    crate::trouter::test_endpoint::set(None);
}

/// The answer comes while the call is in no slot (a breakout room being
/// left: the main meeting is out of the held slot and not shown yet). It's
/// recorded with the call all the same: landing, its pushes reach the live
/// session, with the push count as the answer came.
#[test]
fn an_answer_while_the_call_is_in_no_slot_is_kept_with_it() {
    let _server = server();
    let mut c = call();
    crate::trouter::test_endpoint::set(Some((NEW_SESSION.into(), NEW_EP.into())));
    let update = c.links_update_for(NEW_SESSION, NEW_EP).unwrap();
    // Out of both slots while the room is hung up and the list read.
    let between: Vec<OutgoingCall> = vec![c];
    update.answered(4);
    let c = between.into_iter().next().unwrap();
    assert!(c.pushes_reach_live_session());
    assert!(!c.callbacks_behind_live_session(), "no second request");
    assert_eq!((c.relinks(), c.pushes_at_relink()), (1, 4));
    // A call that ended before its answer came: nothing to record it on,
    // and nothing happens.
    let mut ended = call();
    let late = ended.links_update_for(NEW_SESSION, NEW_EP).unwrap();
    drop(ended);
    late.answered(9);
    crate::trouter::test_endpoint::set(None);
}

/// TASK-0876's resend after a move's tries failed (Codex): the call's
/// callbacks are asked at the new address already, so the resend's answer
/// is where the conversation now pushes, a relink like a move's.
#[test]
fn a_resend_answered_after_a_failed_move_takes_the_callbacks_there() {
    let _server = server();
    let mut c = call();
    crate::trouter::test_endpoint::set(Some((NEW_SESSION.into(), NEW_EP.into())));
    // The move asked, never answered (both tries failed).
    let failed = c.links_update_for(NEW_SESSION, NEW_EP).unwrap();
    assert!(!c.pushes_reach_live_session());
    let resend = c.links_update_here().unwrap();
    assert_eq!(resend.to(), failed.to());
    resend.answered(5);
    assert!(c.pushes_reach_live_session());
    assert_eq!((c.relinks(), c.pushes_at_relink()), (1, 5));
    crate::trouter::test_endpoint::set(None);
}

/// A session that registered while the call was being joined: the call
/// lands with callbacks at the older address, and says so until it moved.
#[test]
fn a_call_that_lands_behind_the_live_session_says_so_until_it_moved() {
    let _server = server();
    let mut c = call();
    crate::trouter::test_endpoint::set(Some((
        "https://pub-ent-usea-01-t.trouter.teams.microsoft.com/v4/f/abc/".into(),
        EP.into(),
    )));
    assert!(!c.callbacks_behind_live_session());
    crate::trouter::test_endpoint::set(Some((NEW_SESSION.into(), NEW_EP.into())));
    assert!(c.callbacks_behind_live_session());
    let _update = c.links_update_for(NEW_SESSION, NEW_EP).unwrap();
    // Asked: not behind any more (once per address), though the
    // conversation hasn't answered yet.
    assert!(!c.callbacks_behind_live_session());
    crate::trouter::test_endpoint::set(None);
    assert!(!c.callbacks_behind_live_session());
}

/// An older move's answer that comes after a newer move was asked doesn't
/// take the callbacks back.
#[test]
fn a_late_answer_for_an_older_address_doesnt_take_the_callbacks_back() {
    let _server = server();
    let mut c = call();
    let first = c.links_update_for(NEW_SESSION, NEW_EP).unwrap();
    let third = "https://pub-ent-usea-03-t.trouter.teams.microsoft.com/v4/f/ghi/";
    let second = c.links_update_for(third, "ep-3").unwrap();
    first.answered(0);
    assert_eq!(c.relinks(), 0);
    second.answered(0);
    assert_eq!(c.relinks(), 1);
    assert_eq!(c.relinked().at, *second.to());
}

/// TASK-0876's case (a): a meeting whose first roster push never came has
/// its callbacks registered again where they are: the same request, the
/// address unchanged.
#[tokio::test]
async fn a_missing_first_push_registers_the_callbacks_again_where_they_are() {
    let server = server();
    let c = call();
    let update = c.links_update_here().expect("an update");
    assert_eq!(update.to(), &(SURL.to_string(), EP.to_string()));
    update.send().await.unwrap();
    let req = only(&server, &l("notificationLinks"));
    assert_ic3(&req);
    assert_eq!(
        req.json(),
        json!({
            "participants": { "from": me() },
            "roster": { "type": "Delta", "rosterUpdate": cb("conversation/rosterUpdate/") },
            "links": {
                "conversationEnd": cb("conversation/conversationEnd/"),
                "conversationUpdate": cb("conversation/conversationUpdate/"),
            },
        })
    );
    // Nothing moved: the call isn't behind, and asks no move.
    let mut c = c;
    assert!(
        c.links_update_for(
            "https://pub-ent-usea-01-t.trouter.teams.microsoft.com/v4/f/abc/",
            EP
        )
        .is_none()
    );
    // Without a notificationLinks link: nothing to send.
    c.notification_link = None;
    assert!(c.links_update_here().is_none());
}
