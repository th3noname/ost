// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Incoming calls against the local HTTPS test server: what each call
//! controller request sends, and what the answers leave in the call.

use super::*;
use crate::test_support::MockServer;
use serde_json::json;

/// A call controller (an allowed Teams service host).
const CC: &str = "https://cc-uswe-01.cc.skype.com/cc/v1";
/// Our Trouter socket's callback base.
const SURL: &str = "https://pub-ent-uswe-01-t.trouter.teams.microsoft.com/v4/f/abc/";
const TARGET: &str = "8:orgid:4287e791-1b98-4963-8b94-281c50472683";

fn cc(path: &str) -> String {
    format!("{CC}/{path}")
}

fn me() -> LocalParticipant {
    LocalParticipant {
        id: "8:orgid:me".into(),
        display_name: "Test User".into(),
        endpoint_id: "ep-1".into(),
        participant_id: "pid-1".into(),
        trouter_surl: SURL.into(),
        call_tag: None,
    }
}

fn cb(path: &str) -> String {
    signaling::trouter_callback(SURL, "ep-1", path)
}

/// Call auth over the test server's client (start the server first).
fn auth() -> CallAuth {
    CallAuth {
        http: crate::auth::token_hosts::http_client(),
        skype_token: "test-skype".into(),
    }
}

fn notification(v: serde_json::Value) -> CallNotification {
    serde_json::from_value(v).unwrap()
}

/// A legacy invitation from Ada with the given media.
fn legacy(media: Option<&str>) -> serde_json::Value {
    let mut v = json!({
        "callInvitation": {
            "callModalities": ["Audio"],
            "links": {
                "acceptance": cc("accept"),
                "end": cc("end"),
                "mediaAnswer": cc("answer"),
            },
        },
        "participants": { "from": { "id": "8:orgid:abc", "displayName": "Ada", "tenantId": "t-ada" } },
        "debugContent": { "callId": "call-9" },
    });
    if let Some(blob) = media {
        v["callInvitation"]["mediaContent"] =
            json!({ "blob": blob, "contentType": "application/sdp" });
    }
    v
}

/// An answered call with no media.
fn active(n: CallNotification, me: Option<LocalParticipant>) -> ActiveCall {
    ActiveCall {
        notification: n,
        call_leg: None,
        keep_alive: None,
        audio: None,
        webrtc: None,
        video: None,
        started: Instant::now(),
        me,
        hold_link: None,
        resume_link: None,
        transfer_link: None,
        renegotiation_link: None,
        remote_legs: Default::default(),
        joined_content: Default::default(),
        media_descriptions: None,
        tags: Default::default(),
        recorder: Default::default(),
        invited: Vec::new(),
        ops: Default::default(),
    }
    .with_conversation()
}

/// A meeting we were invited into: the attach's join answer with its
/// conversation links, organizer and recorder.
fn meeting_call() -> ActiveCall {
    let mut n = notification(legacy(None));
    n.conversation = Some(json!({
        "links": {
            "updateEndpointMetadata": cc("meta"),
            "addParticipant": cc("add"),
            "addParticipantAndModality": cc("addmod"),
            "removeParticipant": cc("remove"),
            "evil": "https://evil.example/x",
        },
        "meetingInfo": { "organizerId": "org-1", "tenantId": "ten-1" },
        "meetingDetails": { "threadId": "19:meeting_x@thread.v2" },
        "roster": { "participants": {
            "28:bdd75849-e0a6-4cce-8fc1-d7c0d4da43e5": { "endpoints": { "e": {
                "endpointMetadata": {
                    "commandUrl": cc("recorder"),
                    "processingModes": { "closedCaptions": { "state": "Active", "userId": "u" } }
                }
            } } }
        } },
    }));
    n.meeting_details =
        Some(json!({ "title": "Weekly", "iCalUid": "ical-1", "threadId": "19:other@thread.v2" }));
    active(n, Some(me()))
}

fn sdes_offer() -> String {
    use base64::Engine;
    let key = base64::engine::general_purpose::STANDARD.encode([7u8; 30]);
    format!(
        "v=0\r\no=- 1 1 IN IP4 10.0.0.1\r\ns=-\r\nc=IN IP4 10.0.0.1\r\nt=0 0\r\nm=audio 5000 RTP/SAVP 0\r\na=ice-ufrag:abcd\r\na=ice-pwd:0123456789012345678901\r\na=crypto:1 AES_CM_128_HMAC_SHA1_80 inline:{key}\r\na=rtpmap:0 PCMU/8000\r\n"
    )
}

#[tokio::test]
async fn a_legacy_call_is_answered_accepted_and_hung_up_in_order() {
    let server = MockServer::start();
    server.sign_in();
    let _ep = Endpoint::set();
    server.json("POST", &cc("answer"), 200, json!({}));
    server.json("POST", &cc("accept"), 200, json!({}));
    server.json("POST", &cc("end"), 200, json!({}));
    let call = IncomingCall::parse(&legacy(Some(&sdes_offer())).to_string()).unwrap();
    let active = auth().answer(call, false, true).await.unwrap();
    // A non-forked (v1) invitation is answered as Teams answers every call
    // (calling-pluginless qV): its media answer and acceptance carry our
    // callbacks under the call's tag, so its events come back tagged
    // (TASK-0661).
    let tag = super::call_tag_of("call-9").unwrap();
    assert_eq!(active.call_tag(), Some(tag.as_str()));
    for path in ["answer", "accept"] {
        let body = server.requests_to(&cc(path))[0].json().to_string();
        assert!(
            body.contains(&format!("/x{tag}/callAgent/ep-1/")),
            "{path}: {body}"
        );
    }

    // A legacy (SDES) answer offers its sockets' host candidates only: no
    // relay token is fetched for it (WebRTC calls gather Teams' relays,
    // super::relays).
    assert!(
        server
            .requests_to(crate::calling::relays::TOKEN_URL)
            .is_empty()
    );

    let answer = &server.requests_to(&cc("answer"))[0];
    assert_eq!(answer.header("x-skypetoken"), Some("test-skype"));
    let body = answer.json();
    assert_eq!(
        body["mediaAnswer"]["mediaContent"]["contentType"],
        "application/sdp"
    );
    assert_eq!(body["mediaAnswer"]["sender"]["endpointId"], "ep-1");
    let sdp = body["mediaAnswer"]["mediaContent"]["blob"]
        .as_str()
        .unwrap();
    assert!(sdp.contains("a=crypto:"), "{sdp}");
    // The audio line names the port of a socket bound for it (port 0
    // would refuse the stream), and its host candidate the same port.
    let port: u16 = sdp
        .lines()
        .find_map(|l| l.strip_prefix("m=audio "))
        .and_then(|l| l.split(' ').next())
        .and_then(|p| p.parse().ok())
        .expect("an audio line");
    assert_ne!(port, 0, "{sdp}");
    assert!(
        sdp.lines()
            .any(|l| l.starts_with("a=candidate:") && l.contains(&format!(" {port} typ host"))),
        "{sdp}"
    );
    let accept = server.requests_to(&cc("accept"))[0].json();
    let acceptance = &accept["callAcceptance"];
    assert_eq!(acceptance["acceptedCallModalities"], json!(["Audio"]));
    assert_eq!(
        acceptance["acceptedBy"]["id"],
        format!("8:orgid:{}", crate::test_support::ME_OID)
    );
    assert_eq!(acceptance["acceptedBy"]["endpointId"], "ep-1");
    // (Teams' acceptance says nothing of the microphone: qV has no
    // endpointMetadata.)
    assert!(accept.get("endpointMetadata").is_none(), "{accept}");
    // The media answer goes before the acceptance.
    let order: Vec<String> = server
        .requests()
        .into_iter()
        .filter(|r| r.url.starts_with(CC))
        .map(|r| r.path())
        .collect();
    assert_eq!(order, ["/cc/v1/answer", "/cc/v1/accept"]);

    // No candidate to reach: no audio, and nothing that needs media works.
    assert!(!active.has_audio());
    assert_eq!(active.peer_id().as_deref(), Some("8:orgid:abc"));
    assert_eq!(active.call_id().as_deref(), Some("call-9"));
    assert!(!active.is_muted());
    active.set_muted(true);
    active.set_held(true);
    assert!(!active.is_held() && !active.is_held_by_peer() && !active.is_e2ee());
    assert!(active.e2ee_numbers().is_empty());
    assert!(!active.can_dtmf() && !active.can_share() && !active.can_reoffer());
    assert!(!active.describes_media() && !active.reoffer_pending());
    assert!(!active.is_sharing() && !active.share_ended() && !active.can_send_video());
    assert!(active.media_descriptions_request().is_none());
    assert!(active.show_videos(&[(1, 2)]).is_empty());
    active.show_share(Some(1));
    active.control_video(1, "x");
    active.supersede_media();
    active.cancel_reoffer();
    assert_eq!(active.data_source_id(), None);
    assert!(!active.screen_control(super::super::meeting_media::ControlCommand::Request));
    assert_eq!(
        active.network_strength(),
        super::super::network_quality::Strength::Good
    );
    assert!(active.audio_stats().await.is_none());
    assert!(active.video_stats().await.is_none());
    assert!(active.send_dtmf('1').is_err());
    assert!(active.started().elapsed() < std::time::Duration::from_secs(60));
    assert!(!active.in_meeting_conversation());

    auth().hang_up(active).await.unwrap();
    let end = server.requests_to(&cc("end"));
    assert_eq!(end.len(), 1);
    assert_eq!(end[0].header("x-skypetoken"), Some("test-skype"));
}

#[tokio::test]
async fn an_active_call_without_media_refuses_media_changes() {
    let server = MockServer::start();
    server.sign_in();
    let mut call = active(notification(legacy(None)), None);
    let a = auth();
    let e = call
        .offer_media(&a, webrtc_audio::Reoffer::Camera(true))
        .await
        .unwrap_err();
    assert!(e.to_string().contains("needs a Teams call"), "{e}");
    assert!(call.take_reoffer_answer("v=0").is_err());
    assert!(call.set_camera(true, None).is_err());
    call.stop_share();
    // A re-offer event needs its negotiation, SDP, answer link and media.
    for (event, why) in [
        (json!({ "body": {} }), "Not a renegotiation"),
        (json!({ "body": { "mediaNegotiation": {} } }), "without SDP"),
        (
            json!({ "mediaNegotiation": { "mediaContent": { "blob": "v=0" } } }),
            "without a mediaAnswer link",
        ),
        (
            json!({ "body": { "mediaNegotiation": { "mediaContent": { "blob": "v=0" }, "links": { "mediaAnswer": cc("ma") } } } }),
            "No WebRTC media",
        ),
    ] {
        let e = call.answer_renegotiation(&a, &event).await.unwrap_err();
        assert!(e.to_string().contains(why), "{e}");
    }
    let mut with_me = active(notification(legacy(None)), Some(me()));
    let e = with_me
        .offer_media(&a, webrtc_audio::Reoffer::Camera(true))
        .await
        .unwrap_err();
    assert!(e.to_string().contains("can't renegotiate"), "{e}");
    with_me.renegotiation_link = Some(cc("reneg"));
    let e = with_me
        .offer_media(&a, webrtc_audio::Reoffer::Camera(true))
        .await
        .unwrap_err();
    assert!(e.to_string().contains("No media to change"), "{e}");
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn answering_without_media_accepts_as_teams_does() {
    let server = MockServer::start();
    server.sign_in();
    let _ep = Endpoint::set();
    server.json("POST", &cc("accept"), 200, json!({}));
    let call = IncomingCall::parse(&legacy(None).to_string()).unwrap();
    let active = answer(
        &crate::auth::token_hosts::http_client(),
        "test-skype",
        call,
        true,
        false,
    )
    .await
    .unwrap();
    assert!(!active.has_audio());
    let accept = server.requests_to(&cc("accept"));
    assert_eq!(
        accept[0].json()["callAcceptance"]["acceptedCallModalities"],
        json!(["Audio", "Video"])
    );
    // Answered muted: Teams' acceptance is the same (calling-pluginless qV
    // sends no microphone state; the v1 form's endpointMetadata is gone).
    assert!(
        accept[0].json().get("endpointMetadata").is_none(),
        "{}",
        accept[0].json()
    );
    assert!(server.requests_to(&cc("answer")).is_empty());

    // A refused acceptance fails the answer.
    server.json("POST", &cc("accept"), 500, json!({}));
    let call = IncomingCall::parse(&legacy(None).to_string()).unwrap();
    let e = auth().answer(call, false, true).await.err().unwrap();
    assert!(format!("{e:#}").contains("Call acceptance failed"), "{e:#}");
    assert!(!crate::calling::signaling::answer_refused_as_taken(&e));
    // Taken by another device first (412): the answer says so.
    server.json("POST", &cc("accept"), 412, json!({}));
    let call = IncomingCall::parse(&legacy(None).to_string()).unwrap();
    let e = auth().answer(call, false, true).await.err().unwrap();
    assert!(
        crate::calling::signaling::answer_refused_as_taken(&e),
        "{e:#}"
    );
}

/// A call answered before the push channel has connected (OST just
/// started, or its socket reconnecting) waits for it and is answered once
/// it's there, with its callbacks; with none in time the answer fails,
/// nothing sent, and only then (TASK-0803).
#[tokio::test]
async fn an_answer_waits_for_the_push_channel() {
    let server = MockServer::start();
    server.sign_in();
    server.json("POST", &cc("accept"), 200, json!({}));
    let wait = std::time::Duration::from_millis(50);
    // (None on this thread, whatever another test published meanwhile.)
    crate::trouter::test_endpoint::set(None);
    crate::trouter::test_endpoint::set_wait(Some(wait));
    let started = std::time::Instant::now();
    let call = IncomingCall::parse(&legacy(None).to_string()).unwrap();
    let e = auth().answer(call, false, true).await.err().unwrap();
    crate::trouter::test_endpoint::set_wait(None);
    assert_eq!(e.to_string(), "Push channel didn't connect in time");
    assert!(started.elapsed() >= wait);
    assert!(server.requests().is_empty());
    // The push channel connects while the answer waits.
    let connects = tokio::spawn(async {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        Endpoint::set()
    });
    let started = std::time::Instant::now();
    let call = IncomingCall::parse(&legacy(None).to_string()).unwrap();
    let active = auth().answer(call, false, true).await.unwrap();
    let _ep = connects.await.unwrap();
    assert!(started.elapsed() >= std::time::Duration::from_millis(100));
    assert!(!active.has_audio());
    let accept = server.requests_to(&cc("accept"));
    assert_eq!(accept.len(), 1);
    let body = accept[0].json().to_string();
    let tag = super::call_tag_of("call-9").unwrap();
    let ours = format!("{}/x{tag}/callAgent/ep-1/", SURL.trim_end_matches('/'));
    assert!(body.contains(&ours), "{body}");
}

/// Leave while an answer waits for the push channel withdraws it: it
/// fails as a cancelled call, then, with nothing sent (TASK-0803). A
/// Leave that never comes changes nothing.
#[tokio::test]
async fn leaving_an_answer_waiting_for_the_push_channel_withdraws_it() {
    let server = MockServer::start();
    server.sign_in();
    server.json("POST", &cc("accept"), 200, json!({}));
    let (leave, left) = tokio::sync::oneshot::channel::<()>();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let _ = leave.send(());
    });
    let started = std::time::Instant::now();
    let call = IncomingCall::parse(&legacy(None).to_string()).unwrap();
    let e = auth()
        .answer_unless_left(call, false, true, left)
        .await
        .err()
        .unwrap();
    assert_eq!(e.to_string(), "Call cancelled");
    assert!(started.elapsed() >= std::time::Duration::from_millis(100));
    assert!(started.elapsed() < crate::trouter::ENDPOINT_WAIT);
    assert!(server.requests().is_empty());
    let _ep = Endpoint::set();
    let (_leave, left) = tokio::sync::oneshot::channel::<()>();
    let call = IncomingCall::parse(&legacy(None).to_string()).unwrap();
    auth()
        .answer_unless_left(call, false, true, left)
        .await
        .unwrap();
    assert_eq!(server.requests_to(&cc("accept")).len(), 1);
}

#[tokio::test]
async fn an_unparsable_offer_is_logged_and_the_call_still_accepted() {
    let server = MockServer::start();
    server.sign_in();
    let _ep = Endpoint::set();
    server.json("POST", &cc("accept"), 200, json!({}));
    // No ICE credentials: not an offer we can answer.
    let call =
        IncomingCall::parse(&legacy(Some("v=0\r\nm=audio 1 RTP/AVP 0\r\n")).to_string()).unwrap();
    let active = auth().answer(call, false, true).await.unwrap();
    assert!(!active.has_audio());
    assert!(server.requests_to(&cc("answer")).is_empty());
    assert_eq!(server.requests_to(&cc("accept")).len(), 1);
    // A refused media answer fails the answer: the call isn't accepted
    // (it would connect with no media).
    server.json("POST", &cc("answer"), 500, json!({}));
    let call = IncomingCall::parse(&legacy(Some(&sdes_offer())).to_string()).unwrap();
    let e = auth()
        .answer(call, false, true)
        .await
        .err()
        .expect("the answer fails");
    assert!(format!("{e:#}").contains("Media answer failed"), "{e:#}");
    assert_eq!(server.requests_to(&cc("answer")).len(), 1);
    assert_eq!(server.requests_to(&cc("accept")).len(), 1);
}

#[tokio::test]
async fn a_call_whose_media_failed_is_hung_up_and_the_answer_fails() {
    let server = MockServer::start();
    server.sign_in();
    server.json("DELETE", &cc("leg"), 200, json!({}));
    let mut call = active(notification(legacy(None)), Some(me()));
    call.call_leg = Some(cc("leg"));
    let http = crate::auth::token_hosts::http_client();
    let e = end_if_media_failed(
        call,
        Some(anyhow::anyhow!(
            "DTLS: the certificate doesn't match the fingerprint"
        )),
        &http,
        "test-skype",
    )
    .await
    .err()
    .expect("the answer fails");
    let text = format!("{e:#}");
    assert!(
        text.contains("media couldn't connect") && text.contains("fingerprint"),
        "{text}"
    );
    // The leg is ended for the other side, not left connected.
    let leg = server.requests_to(&cc("leg"));
    assert_eq!(leg.len(), 1);
    assert_eq!(leg[0].method, "DELETE");
    // Media that connected: the call as it is.
    let call = active(notification(legacy(None)), Some(me()));
    assert!(
        end_if_media_failed(call, None, &http, "test-skype")
            .await
            .is_ok()
    );
    assert_eq!(server.requests_to(&cc("leg")).len(), 1);
}

#[tokio::test]
async fn keep_alives_use_the_stored_token_and_stop_once_the_leg_is_gone() {
    let server = MockServer::start();
    // The stored sign-in's Skype token is "test-skype"; the call started
    // with an older one, which keep-alives no longer send.
    server.sign_in();
    server.sequence(
        "POST",
        &cc("leg"),
        vec![
            crate::test_support::Reply::json(200, json!({})),
            crate::test_support::Reply::json(404, json!({})),
        ],
    );
    let http = crate::auth::token_hosts::http_client();
    tokio::time::timeout(
        std::time::Duration::from_secs(10),
        keep_leg_alive(
            http,
            "token-at-answer".into(),
            cc("leg"),
            std::time::Duration::from_millis(5),
        ),
    )
    .await
    .expect("the keep-alives stop once the leg is gone");
    let sent = server.requests_to(&cc("leg"));
    assert_eq!(sent.len(), 2);
    assert!(
        sent.iter()
            .all(|r| r.header("x-skypetoken") == Some("test-skype"))
    );
    // A leg that isn't a Teams service gets nothing.
    let http = crate::auth::token_hosts::http_client();
    keep_leg_alive(
        http,
        "t".into(),
        "https://evil.example/leg".into(),
        std::time::Duration::from_millis(1),
    )
    .await;
    assert!(server.requests_to("https://evil.example/").is_empty());
}

#[tokio::test]
async fn an_invitation_with_nothing_to_answer_is_refused() {
    let server = MockServer::start();
    let call = IncomingCall {
        notification: None,
        forked: None,
        attached: None,
        group_thread: None,
        context: Default::default(),
    };
    let e = auth()
        .answer(call.clone(), false, true)
        .await
        .err()
        .unwrap();
    assert!(e.to_string().contains("Not a call invitation"), "{e}");
    // Declining it sends nothing.
    auth().decline(&call).await.unwrap();
    assert!(server.requests().is_empty());
}

fn forked() -> serde_json::Value {
    json!({
        "callNotification": {
            "from": { "id": "8:orgid:abc", "displayName": "Grace", "tenantId": "t-grace" },
            "to": { "participantId": "p-1" },
            "links": { "attach": cc("attach"), "reject": cc("reject") },
            "conversationType": "p2p",
        },
        "conversationInvitation": { "conversationController": cc("conv") },
        "debugContent": { "callId": "call-2", "ecsEtag": "etag-1" },
    })
}

#[tokio::test]
async fn a_forked_call_is_attached_with_our_callbacks_and_the_join() {
    let server = MockServer::start();
    server.sign_in();
    server.json(
        "POST",
        &cc("attach"),
        200,
        json!({
            "callInvitation": {
                "callModalities": ["Audio"],
                "links": { "acceptance": cc("accept2"), "mediaAnswer": cc("ma2") },
                "invitationData": { "meetingInfo": { "organizerId": "o", "tenantId": "t" } },
            },
            "participants": { "from": { "id": "8:orgid:abc", "displayName": "Grace" } },
            "additionalActionResponses": [
                { "output": { "noLinks": true } },
                { "output": {
                    "links": { "updateEndpointMetadata": cc("meta") },
                    "meetingDetails": { "threadId": "19:m@thread.v2", "title": "Weekly" },
                    "roster": { "participants": { "8:orgid:abc": { "displayName": "Grace" } } },
                } },
            ],
        }),
    );
    let v = forked();
    let n = attach(&auth().http, "test-skype", &v, &me()).await.unwrap();
    let sent = server.requests_to(&cc("attach"));
    assert_eq!(sent[0].header("x-skypetoken"), Some("test-skype"));
    let body = sent[0].json();
    assert_eq!(body["attach"]["requireMediaContent"], true);
    assert_eq!(body["attach"]["links"]["end"], cb("call/end/"));
    assert_eq!(body["endpointCapabilities"], ENDPOINT_CAPABILITIES);
    assert_eq!(body["debugContent"]["ecsEtag"], "etag-1");
    let join = &body["additionalActions"][0];
    assert_eq!(join["name"], "join");
    assert_eq!(join["url"], cc("conv"));
    assert_eq!(join["waitForResponse"], true);
    assert_eq!(join["input"]["participants"]["from"]["id"], "8:orgid:me");
    assert_eq!(
        join["input"]["participants"]["from"]["participantId"],
        "pid-1"
    );
    assert_eq!(
        join["input"]["conversationRequest"]["links"]["conversationEnd"],
        cb("conversation/conversationEnd/")
    );
    assert_eq!(
        join["input"]["conversationRequest"]["roster"]["rosterUpdate"],
        cb("conversation/rosterUpdate/")
    );
    // A work account names no application.
    assert!(body["attach"].get("applicationType").is_none());

    // The forked notification's reject link ends a call never set up.
    let links = n.call_invitation.as_ref().unwrap().links.as_ref().unwrap();
    assert_eq!(links.end.as_deref(), Some(cc("reject").as_str()));
    assert_eq!(links.acceptance.as_deref(), Some(cc("accept2").as_str()));
    assert_eq!(n.meeting_details.as_ref().unwrap()["title"], "Weekly");
    assert!(n.initial_roster.as_ref().unwrap()["8:orgid:abc"].is_object());
    assert_eq!(
        n.conversation.as_ref().unwrap()["links"]["updateEndpointMetadata"],
        cc("meta")
    );
    assert_eq!(
        n.debug_content.as_ref().unwrap().call_id.as_deref(),
        Some("call-2")
    );

    // The ringing call now knows what the attach said.
    let mut call = IncomingCall::parse(&v.to_string()).unwrap();
    assert!(call.invitation_data().is_none());
    assert!(call.meeting_details().is_none());
    assert!(call.initial_roster_event().is_none());
    call.attached = Some(n);
    assert_eq!(
        call.invitation_data().unwrap()["meetingInfo"]["organizerId"],
        "o"
    );
    assert_eq!(
        call.meeting_details().unwrap()["threadId"],
        "19:m@thread.v2"
    );
    let roster = call.initial_roster_event().unwrap();
    assert_eq!(roster["callAgentPath"], "conversation/rosterUpdate/");
    assert_eq!(roster["body"]["type"], "Delta");
    assert!(roster["body"]["participants"]["8:orgid:abc"].is_object());
    assert_eq!(call.caller_tenant().as_deref(), Some("t-grace"));
    assert!(!call.is_conference());
    assert!(!call.has_video());
    assert_eq!(call.thread_id(), None);
    // Answering reuses it: no second attach (it fails without our Trouter
    // socket first, before any request).
    assert_eq!(server.requests_to(&cc("attach")).len(), 1);
}

#[tokio::test]
async fn a_personal_accounts_attach_names_its_application() {
    let server = MockServer::start();
    let mut cfg = crate::test_support::signed_in_config();
    cfg.auth_flow = Some(crate::auth::TEAMS_LIVE_FLOW.into());
    server.sign_in_with(cfg);
    server.json(
        "POST",
        &cc("attach"),
        200,
        json!({ "callInvitation": { "links": { "acceptance": cc("personal-accept") } } }),
    );
    server.json(
        "POST",
        &cc("personal-accept"),
        200,
        json!({ "callAcceptanceAcknowledgement": {} }),
    );
    let n = attach(&auth().http, "test-skype", &forked(), &me())
        .await
        .unwrap();
    let body = server.requests_to(&cc("attach"))[0].json();
    assert_eq!(body["attach"]["applicationType"], "TFL");
    assert!(n.meeting_details.is_none() && n.initial_roster.is_none());
    accept_v2(&auth().http, "test-skype", &n, &me(), false)
        .await
        .unwrap();
    assert_eq!(
        server.requests_to(&cc("personal-accept"))[0].json()["callAcceptance"]["applicationType"],
        "TFL"
    );
    // Another device's accept won: refused as taken (its 412).
    server.json("POST", &cc("personal-accept"), 412, json!({}));
    let e = accept_v2(&auth().http, "test-skype", &n, &me(), false)
        .await
        .err()
        .unwrap();
    assert!(
        crate::calling::signaling::answer_refused_as_taken(&e),
        "{e:#}"
    );
}

#[tokio::test]
async fn attaching_fails_without_its_links_or_an_invitation() {
    let server = MockServer::start();
    server.sign_in();
    let http = crate::auth::token_hosts::http_client();
    let mut no_attach = forked();
    no_attach["callNotification"]["links"]
        .as_object_mut()
        .unwrap()
        .remove("attach");
    let e = attach(&http, "t", &no_attach, &me()).await.unwrap_err();
    assert!(e.to_string().contains("No attach link"), "{e}");
    let mut no_conv = forked();
    no_conv["conversationInvitation"] = json!({});
    let e = attach(&http, "t", &no_conv, &me()).await.unwrap_err();
    assert!(e.to_string().contains("No conversation controller"), "{e}");
    // A refusal carries only the status.
    server.json("POST", &cc("attach"), 403, json!({ "secret": "x" }));
    let e = attach(&http, "t", &forked(), &me()).await.unwrap_err();
    assert_eq!(e.to_string(), "Call attach failed: HTTP 403 Forbidden");
    server.json("POST", &cc("attach"), 200, json!({ "participants": {} }));
    let e = attach(&http, "t", &forked(), &me()).await.unwrap_err();
    assert!(e.to_string().contains("no callInvitation"), "{e}");
    // An attach link elsewhere never gets the token.
    let mut evil = forked();
    evil["callNotification"]["links"]["attach"] = "https://evil.example/attach".into();
    let e = attach(&http, "t", &evil, &me()).await.unwrap_err();
    assert!(e.to_string().contains("not a Teams service link"), "{e}");
    assert_eq!(server.requests_to("https://evil.example").len(), 0);
}

#[tokio::test]
async fn accepting_a_forked_call_reads_its_legs_links_and_keeps_it_alive() {
    let server = MockServer::start();
    server.sign_in();
    server.json(
        "POST",
        &cc("accept"),
        200,
        json!({ "callAcceptanceAcknowledgement": {
            "links": {
                "callLeg": cc("leg"),
                "hold": cc("hold"),
                "transfer": cc("transfer"),
                "mediaRenegotiation": cc("reneg"),
                "updateMediaDescriptions": "https://evil.example/md",
            },
            "callKeepAliveInterval": 30,
        } }),
    );
    let n = notification(legacy(None));
    let http = crate::auth::token_hosts::http_client();
    let (leg, keep_alive) =
        accept_with_keep_alive(&http, "test-skype", &n, Some(&me()), true, true)
            .await
            .unwrap();
    assert_eq!(leg.url.as_deref(), Some(cc("leg").as_str()));
    assert_eq!(leg.hold.as_deref(), Some(cc("hold").as_str()));
    assert_eq!(leg.transfer.as_deref(), Some(cc("transfer").as_str()));
    assert_eq!(leg.renegotiation.as_deref(), Some(cc("reneg").as_str()));
    // Only a Teams service gets our media descriptions.
    assert_eq!(leg.media_descriptions, None);
    assert_eq!(leg.keep_alive_secs, Some(30));
    // The leg is kept alive (every 30 s; stopped here).
    let keep_alive = keep_alive.expect("a keep-alive for the leg");
    keep_alive.abort();

    let body = server.requests_to(&cc("accept"))[0].json();
    let a = &body["callAcceptance"];
    assert_eq!(a["acceptedBy"]["id"], "8:orgid:me");
    assert_eq!(a["acceptedBy"]["endpointId"], "ep-1");
    assert_eq!(a["acceptedCallModalities"], json!(["Audio", "Video"]));
    assert_eq!(a["endpointCapabilities"], ENDPOINT_CAPABILITIES);
    assert_eq!(
        a["links"]["mediaRenegotiation"],
        cb("call/mediaRenegotiation/")
    );
    assert_eq!(a["links"]["transfer"], cb("call/transfer/"));
    assert_eq!(
        a["links"]["updateMediaDescriptions"],
        cb("call/updateMediaDescriptions/")
    );
    assert!(a.get("applicationType").is_none());

    // A plain reply (no acknowledgement wrapper) and no leg: no keep-alive.
    server.json(
        "POST",
        &cc("accept"),
        200,
        json!({ "links": { "updateMediaDescriptions": cc("md") } }),
    );
    let (leg, keep_alive) = accept_with_keep_alive(&http, "t", &n, Some(&me()), false, true)
        .await
        .unwrap();
    assert!(keep_alive.is_none() && leg.url.is_none());
    assert_eq!(leg.media_descriptions.as_deref(), Some(cc("md").as_str()));
    assert_eq!(
        server.requests_to(&cc("accept"))[1].json()["callAcceptance"]["acceptedCallModalities"],
        json!(["Audio"])
    );

    // No acceptance link.
    let none = notification(json!({ "callInvitation": { "links": {} } }));
    let e = accept_with_keep_alive(&http, "t", &none, Some(&me()), false, true)
        .await
        .unwrap_err();
    assert!(format!("{e:#}").contains("No acceptance link"), "{e:#}");
}

#[tokio::test]
async fn media_answers_name_us_and_a_meetings_its_controller_callbacks() {
    let server = MockServer::start();
    server.sign_in();
    server.json("POST", &cc("answer"), 200, json!({}));
    let http = crate::auth::token_hosts::http_client();
    let n = notification(legacy(None));
    send_media_answer_v2(&http, "test-skype", &n, &me(), "v=0 ours", true)
        .await
        .unwrap();
    send_meeting_media_answer(&http, "test-skype", &n, &me(), "v=0 meeting", false)
        .await
        .unwrap();
    let sent = server.requests_to(&cc("answer"));
    let plain = sent[0].json();
    assert_eq!(
        plain["mediaAnswer"]["callModalities"],
        json!(["Audio", "Video"])
    );
    assert_eq!(plain["mediaAnswer"]["sender"]["id"], "8:orgid:me");
    assert_eq!(
        plain["mediaAnswer"]["links"]["mediaAcknowledgement"],
        cb("call/mediaAcknowledgement/")
    );
    assert_eq!(plain["mediaAnswer"]["mediaContent"]["blob"], "v=0 ours");
    assert_eq!(plain["debugContent"]["endpointId"], "ep-1");
    assert!(
        plain["mediaAnswer"]
            .get("clientContentForMediaController")
            .is_none()
    );
    let meeting = sent[1].json();
    assert_eq!(meeting["mediaAnswer"]["callModalities"], json!(["Audio"]));
    assert_eq!(
        meeting["mediaAnswer"]["clientContentForMediaController"],
        json!({
            "controlVideoStreaming": cb("call/controlVideoStreaming/"),
            "csrcInfo": cb("call/csrcInfo/"),
        })
    );
    let none = notification(json!({ "callInvitation": { "links": {} } }));
    for e in [
        send_media_answer_v2(&http, "t", &none, &me(), "v=0", false)
            .await
            .unwrap_err(),
        send_meeting_media_answer(&http, "t", &none, &me(), "v=0", false)
            .await
            .unwrap_err(),
    ] {
        assert!(e.to_string().contains("No mediaAnswer link"), "{e}");
    }
}

#[tokio::test]
async fn hold_moves_the_other_side_to_music_and_resume_brings_them_back() {
    let server = MockServer::start();
    server.sign_in();
    server.json(
        "POST",
        &cc("hold"),
        200,
        json!({ "holdResponse": { "links": { "resume": cc("resume") } } }),
    );
    server.json("POST", &cc("resume"), 200, json!({}));
    let mut call = active(notification(legacy(None)), Some(me()));
    let a = auth();
    // Not on hold, and no hold link.
    let e = call.hold(&a, false).await.unwrap_err();
    assert!(e.to_string().contains("isn't on hold"), "{e}");
    let e = call.hold(&a, true).await.unwrap_err();
    assert!(e.to_string().contains("can't be put on hold"), "{e}");
    call.hold_link = Some(cc("hold"));
    call.hold(&a, true).await.unwrap();
    assert_eq!(call.resume_link.as_deref(), Some(cc("resume").as_str()));
    let hold = &server.requests_to(&cc("hold"))[0];
    assert_eq!(hold.header("x-skypetoken"), Some("test-skype"));
    assert_eq!(
        hold.json(),
        json!({ "hold": { "holdType": "musicOnHold", "links": { "holdCompletion": cb("call/holdCompletion/") } } })
    );
    call.hold(&a, false).await.unwrap();
    assert_eq!(call.resume_link, None);
    assert_eq!(
        server.requests_to(&cc("resume"))[0].json(),
        json!({ "resume": { "links": { "resumeCompletion": cb("call/resumeCompletion/") } } })
    );

    // A failed resume keeps the link to try again.
    call.hold(&a, true).await.unwrap();
    server.json("POST", &cc("resume"), 503, json!({}));
    assert!(call.hold(&a, false).await.is_err());
    assert_eq!(call.resume_link.as_deref(), Some(cc("resume").as_str()));

    // A hold reply without a usable resume link fails the hold.
    server.json("POST", &cc("hold"), 200, json!({ "holdResponse": {} }));
    let e = call.hold(&a, true).await.unwrap_err();
    assert!(e.to_string().contains("without a resume link"), "{e}");
    server.json(
        "POST",
        &cc("hold"),
        200,
        json!({ "holdResponse": { "links": { "resume": "https://evil.example/r" } } }),
    );
    let e = call.hold(&a, true).await.unwrap_err();
    assert!(e.to_string().contains("isn't a Teams service"), "{e}");

    // A call that isn't a Teams call can't be held.
    let mut plain = active(notification(legacy(None)), None);
    let e = plain.hold(&a, true).await.unwrap_err();
    assert!(e.to_string().contains("needs a Teams call"), "{e}");
}

#[tokio::test]
async fn park_and_transfer_go_to_the_transfer_link_as_teams_sends_them() {
    let server = MockServer::start();
    server.sign_in();
    server.json("POST", &cc("transfer"), 202, json!({}));
    let mut call = active(notification(legacy(None)), Some(me()));
    let a = auth();
    for e in [
        call.park(&a).await.unwrap_err(),
        call.transfer(&a, TARGET, &Default::default())
            .await
            .unwrap_err(),
    ] {
        assert!(e.to_string().contains("can't be"), "{e}");
    }
    call.transfer_link = Some(cc("transfer"));
    call.park(&a).await.unwrap();
    call.transfer(
        &a,
        TARGET,
        &crate::calling::incoming::TransferHow {
            replaces: Some(cc("consult/replace")),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    // A phone number isn't a person to transfer to: nothing is sent.
    assert!(
        call.transfer(&a, "4:+14255550100", &Default::default())
            .await
            .is_err()
    );
    let sent = server.requests_to(&cc("transfer"));
    assert_eq!(sent.len(), 2);
    let park = sent[0].json();
    let details = json!({ "id": "8:orgid:me", "endpointId": "ep-1", "participantId": "pid-1", "languageId": "en-US" });
    assert_eq!(park["callTransfer"]["parkType"], "teamPark");
    assert_eq!(park["callTransfer"]["target"]["id"], "8:orgid:me");
    assert_eq!(park["callTransfer"]["transferor"]["details"], details);
    assert_eq!(
        park["callTransfer"]["links"]["transferAcceptance"],
        cb("call/transferAcceptance/")
    );
    let transfer = sent[1].json();
    assert_eq!(transfer["callTransfer"]["target"]["id"], TARGET);
    assert_eq!(transfer["callTransfer"]["transferor"]["details"], details);
    assert_eq!(
        transfer["callTransfer"]["replacementDetails"]["replaces"],
        cc("consult/replace")
    );

    let plain = active(notification(legacy(None)), None);
    assert!(plain.park(&a).await.is_err());
    assert!(
        plain
            .transfer(&a, TARGET, &Default::default())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn people_invited_into_the_call_are_tracked_until_the_call_answers() {
    let server = MockServer::start();
    server.sign_in();
    server.json("POST", &cc("addmod"), 200, json!({}));
    let mut call = meeting_call();
    let a = auth();
    let people = vec!["8:orgid:x".to_string(), "8:orgid:y".to_string()];
    call.invite_people(&a, "19:chat@thread.v2", &people)
        .await
        .unwrap();
    // Inviting someone again doesn't track them twice.
    call.invite_people(&a, "19:chat@thread.v2", &people[..1])
        .await
        .unwrap();
    assert_eq!(call.invited, people);
    let body = server.requests_to(&cc("addmod"))[0].json();
    assert_eq!(body["participants"]["from"]["id"], "8:orgid:me");
    assert_eq!(body["participants"]["from"]["languageId"], "en-us");
    let to: Vec<&str> = body["participants"]["to"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(to, ["8:orgid:x", "8:orgid:y"]);
    assert_eq!(
        body["participantInvitationData"]["invitationData"]["meetingInfo"],
        json!({ "organizerId": "org-1", "tenantId": "ten-1" })
    );
    assert_eq!(body["groupChat"]["threadId"], "19:chat@thread.v2");
    assert_eq!(
        body["links"]["addParticipantFailure"],
        cb("conversation/addParticipantFailure/")
    );

    // The call says one joined: they're no longer pending.
    let joined = json!({ "callAgentPath": "conversation/addParticipantSuccess/", "body": { "participants": ["8:orgid:Y"] } });
    assert_eq!(
        call.invite_outcome(&joined),
        Some(("8:orgid:y".to_string(), Ok(())))
    );
    assert_eq!(call.invite_outcome(&joined), None);
    assert_eq!(call.invited, ["8:orgid:x"]);
    assert_eq!(
        call.invite_outcome(&json!({ "callAgentPath": "call/end/" })),
        None
    );

    // Without a join answer: the invitation's meetingInfo, else none.
    let mut n = notification(legacy(None));
    n.call_invitation.as_mut().unwrap().invitation_data =
        Some(json!({ "meetingInfo": { "organizerId": "o2", "tenantId": "t2" } }));
    n.conversation = Some(json!({ "links": { "addParticipantAndModality": cc("addmod") } }));
    let mut group = active(n, Some(me()));
    group
        .invite_people(&a, "19:g@thread.v2", &people[..1])
        .await
        .unwrap();
    let body = server.requests_to(&cc("addmod"))[2].json();
    assert_eq!(
        body["participantInvitationData"]["invitationData"]["meetingInfo"]["organizerId"],
        "o2"
    );

    // No conversation, or no us in it: nothing to invite with.
    let mut bare = active(notification(legacy(None)), Some(me()));
    let e = bare.invite_people(&a, "19:g", &people).await.unwrap_err();
    assert!(e.to_string().contains("addParticipantAndModality"), "{e}");
    let mut n = notification(legacy(None));
    n.conversation = Some(json!({ "links": { "addParticipantAndModality": cc("addmod") } }));
    let mut anon = active(n, None);
    assert!(anon.invite_people(&a, "19:g", &people).await.is_err());
    // A refused invitation tracks nobody.
    server.json("POST", &cc("addmod"), 403, json!({}));
    let before = group.invited.clone();
    assert!(
        group
            .invite_people(&a, "19:g@thread.v2", &["8:orgid:z".to_string()])
            .await
            .is_err()
    );
    assert_eq!(group.invited, before);
}

#[tokio::test]
async fn cancelling_an_invite_removes_them_on_the_answered_call() {
    let server = MockServer::start();
    server.sign_in();
    server.json("POST", &cc("remove"), 202, json!({}));
    let call = meeting_call();
    call.remove_request(&auth(), "8:orgid:x", "X")
        .await
        .unwrap();
    let sent = server.requests_to(&cc("remove"));
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].json(),
        json!({
            "participants": { "from": me().json(), "to": [{ "id": "8:orgid:x", "displayName": "X" }] },
            "links": {
                "removeParticipantSuccess": cb("conversation/removeParticipantSuccess/"),
                "removeParticipantFailure": cb("conversation/removeParticipantFailure/"),
            },
        })
    );
    // A call without the link (a plain 1:1 call) can't.
    let bare = active(notification(legacy(None)), Some(me()));
    let e = bare
        .remove_request(&auth(), "8:orgid:x", "X")
        .await
        .unwrap_err();
    assert!(e.to_string().contains("can't remove people"), "{e}");
}

#[tokio::test]
async fn a_meetings_captions_preference_goes_to_its_endpoint_metadata() {
    let server = MockServer::start();
    server.sign_in();
    server.json("PUT", &cc("meta"), 200, json!({}));
    let call = meeting_call();
    assert!(call.in_meeting_conversation());
    // Links that aren't Teams' are never used.
    assert_eq!(call.conversation_link("evil"), None);
    call.publish_captions_pref(&auth(), true).await.unwrap();
    let sent = server.requests_to(&cc("meta"));
    assert_eq!(sent[0].method, "PUT");
    assert_eq!(
        sent[0].json(),
        json!({
            "participants": { "from": me().json() },
            "endpointMetadata": { "transcriptionPrefs": { "closedCaptions": true } },
        })
    );
    let bare = active(notification(legacy(None)), Some(me()));
    assert!(!bare.in_meeting_conversation());
    let e = bare
        .publish_captions_pref(&auth(), false)
        .await
        .unwrap_err();
    assert!(e.to_string().contains("No endpoint metadata link"), "{e}");
}

#[tokio::test]
async fn the_meetings_recorder_is_invited_and_commanded_as_teams_does() {
    let server = MockServer::start();
    server.sign_in();
    server.json(
        "POST",
        "https://login.microsoftonline.com/",
        200,
        json!({ "access_token": "minted-recorder", "expires_in": 3600, "token_type": "Bearer" }),
    );
    server.json("POST", &cc("add"), 200, json!({}));
    server.json(
        "POST",
        &cc("recorder"),
        200,
        json!({ "CorrelationId": "c" }),
    );
    let mut call = meeting_call();
    // The join answer's recorder runs captions.
    assert!(call.has_recorder());
    assert!(call.processing().captions);
    // A roster update turns them off and starts the transcript.
    let update = json!({
        "callAgentPath": "conversation/rosterUpdate/",
        "body": { "participants": { "28:bdd75849-e0a6-4cce-8fc1-d7c0d4da43e5": {
            "version": 3,
            "endpoints": { "e": { "endpointMetadata": { "processingModes": {
                "realTimeTranscript": { "state": "Active", "userId": "8:orgid:me" }
            } } } }
        } } }
    });
    assert!(call.apply_processing(&update));
    assert!(!call.processing().captions);
    assert_eq!(call.processing().transcript.as_deref(), Some("8:orgid:me"));
    // The same version again changes nothing.
    assert!(!call.apply_processing(&update));

    let meeting = call.recorder_meeting();
    assert_eq!(meeting.title, "Weekly");
    assert_eq!(meeting.ical_uid, "ical-1");
    let a = auth();
    call.add_recorder(&a, &meeting).await.unwrap();
    let add = &server.requests_to(&cc("add"))[0];
    assert_eq!(add.header("authorization"), Some("Bearer test-ic3"));
    assert_eq!(add.header("x-microsoft-skype-chain-id"), Some("call-9"));
    let body = add.json();
    assert_eq!(
        body["participants"]["to"][0]["id"],
        super::super::recorder::RECORDER_BOT_MRI
    );
    let bot = &body["participantInvitationData"]["botData"];
    assert_eq!(bot["callId"], "call-9");
    // The join answer's meeting thread.
    assert_eq!(bot["threadId"], "19:meeting_x@thread.v2");
    assert_eq!(bot["iCalUid"], "ical-1");
    // The recorder-service token minted from the sign-in (tokens are
    // cached per process, so only its presence is checked).
    assert!(
        bot["initiatorUserToken"]
            .as_str()
            .is_some_and(|t| !t.is_empty())
    );
    assert_eq!(
        body["links"]["addParticipantSuccess"],
        cb("conversation/addParticipantSuccess/")
    );

    call.recorder_command(&a, super::super::recorder::Command::StartCaptions, &meeting)
        .await
        .unwrap();
    let cmd = &server.requests_to(&cc("recorder"))[0];
    let bearer = cmd.header("authorization").unwrap_or_default();
    assert!(
        bearer.starts_with("Bearer ") && bearer != "Bearer test-ic3",
        "{bearer}"
    );
    assert_eq!(cmd.header("x-skypetoken"), Some("test-skype"));
    assert_eq!(cmd.header("x-microsoft-skype-chain-id"), Some("call-9"));
    let body = cmd.json();
    assert_eq!(body["action"], "start");
    assert_eq!(body["processingModes"], json!(["closedCaptions"]));
    assert_eq!(body["participantMri"], "8:orgid:me");
    assert_eq!(body["participantLegId"], "pid-1");

    // The transcript carries no Skype token.
    call.recorder_command(
        &a,
        super::super::recorder::Command::StopTranscription,
        &meeting,
    )
    .await
    .unwrap();
    assert_eq!(
        server.requests_to(&cc("recorder"))[1].header("x-skypetoken"),
        None
    );
    // The recorder's refusals and an invitation's surface.
    server.json("POST", &cc("recorder"), 500, json!({ "error": "busy" }));
    let e = call
        .recorder_command(
            &a,
            super::super::recorder::Command::StopTranscription,
            &meeting,
        )
        .await
        .unwrap_err();
    assert!(e.to_string().contains("busy"), "{e}");
    server.json("POST", &cc("add"), 409, json!({ "error": "dup" }));
    let e = call.add_recorder(&a, &meeting).await.unwrap_err();
    assert!(e.to_string().contains("dup"), "{e}");

    // Not in the meeting's conversation: nothing goes to the recorder.
    let mut n = notification(legacy(None));
    n.conversation = call.notification.conversation.clone();
    let anon = active(n, None);
    let e = anon
        .recorder_command(&a, super::super::recorder::Command::StartCaptions, &meeting)
        .await
        .unwrap_err();
    assert!(e.to_string().contains("Not in a meeting"), "{e}");
    assert!(anon.add_recorder(&a, &meeting).await.is_err());
    let bare = active(notification(legacy(None)), Some(me()));
    assert!(!bare.has_recorder());
    let e = bare
        .recorder_command(&a, super::super::recorder::Command::StartCaptions, &meeting)
        .await
        .unwrap_err();
    assert!(e.to_string().contains("recorder isn't in the call"), "{e}");
    assert!(bare.add_recorder(&a, &meeting).await.is_err());
    assert_eq!(bare.recorder_meeting().title, "");
}

#[test]
fn the_meeting_thread_comes_from_the_join_else_the_meeting() {
    let mut n = notification(legacy(None));
    assert_eq!(active(n.clone(), None).meeting_thread(), None);
    n.meeting_details = Some(json!({ "threadId": "19:details@thread.v2" }));
    assert_eq!(
        active(n.clone(), None).meeting_thread().as_deref(),
        Some("19:details@thread.v2")
    );
    n.conversation = Some(json!({ "groupChat": { "threadId": "19:chat@thread.v2" } }));
    assert_eq!(
        active(n.clone(), None).meeting_thread().as_deref(),
        Some("19:chat@thread.v2")
    );
    n.conversation = Some(json!({ "deep": [{ "threadId": "19:deep@thread.v2" }] }));
    assert_eq!(
        active(n.clone(), None).meeting_thread().as_deref(),
        Some("19:deep@thread.v2")
    );
    // Not a chat id: the meeting's own.
    n.conversation = Some(json!({ "meetingDetails": { "threadId": "nope" } }));
    assert_eq!(
        active(n, None).meeting_thread().as_deref(),
        Some("19:details@thread.v2")
    );
}

#[test]
fn find_key_searches_objects_and_arrays_depth_first() {
    let v = json!({ "a": [{ "b": 1 }, { "k": "first" }], "z": { "k": "second" } });
    assert_eq!(find_key(&v, "k"), Some(&json!("first")));
    assert_eq!(find_key(&v, "missing"), None);
    assert_eq!(find_key(&json!(5), "k"), None);
}

#[tokio::test]
async fn joined_content_sessions_follow_their_updates_and_end() {
    let server = MockServer::start();
    server.sign_in();
    let mut call = active(notification(legacy(None)), Some(me()));
    let session = super::super::content_sharing::Session {
        correlation_id: "c1".into(),
        state: "s1".into(),
        sequence: 5,
        ..Default::default()
    };
    call.joined_content.insert("c1".into(), session.clone());
    // A session already joined comes back as it is, without a request.
    let again = call
        .join_content(super::super::content_sharing::Session {
            correlation_id: "c1".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(again, session);
    let update = |seq: u64, state: &str| {
        json!({
            "callAgentPath": "conversation/contentSharingUpdate/",
            "body": { "contentSharing": { "contentSharingCorrelationId": "c1", "sessionState": state, "sequenceNumber": seq } }
        })
    };
    assert_eq!(
        call.content_event(&update(6, "s2")),
        Some(("c1".to_string(), Some("s2".to_string())))
    );
    assert_eq!(call.joined_content["c1"].sequence, 6);
    assert_eq!(call.joined_content["c1"].state, "s2");
    // An older update changes nothing.
    assert_eq!(call.content_event(&update(4, "old")), None);
    assert_eq!(call.joined_content["c1"].state, "s2");
    // A session we didn't join is passed on as it is.
    let other = json!({
        "callAgentPath": "conversation/contentSharingUpdate/",
        "body": { "contentSharingCorrelationId": "c2", "sessionState": "x" }
    });
    assert_eq!(
        call.content_event(&other),
        Some(("c2".to_string(), Some("x".to_string())))
    );
    let end = json!({ "callAgentPath": "conversation/contentSharingEnd/", "body": { "contentSharingCorrelationId": "c1" } });
    assert_eq!(call.content_event(&end), Some(("c1".to_string(), None)));
    assert!(call.joined_content.is_empty());
    assert_eq!(
        call.content_event(&json!({ "callAgentPath": "call/end/" })),
        None
    );
    call.joined_content.insert("c3".into(), session.clone());
    call.forget_content("c3");
    assert!(call.joined_content.is_empty());

    // Joining needs us, a join link, and a Teams one.
    let new = |link: Option<&str>| super::super::content_sharing::Session {
        correlation_id: "c9".into(),
        join_link: link.map(str::to_string),
        ..Default::default()
    };
    let e = call.join_content(new(None)).await.unwrap_err();
    assert!(e.to_string().contains("no join link"), "{e}");
    let e = call
        .join_content(new(Some("https://evil.example/join")))
        .await
        .unwrap_err();
    assert!(e.to_string().contains("not a Teams service link"), "{e}");
    let mut anon = active(notification(legacy(None)), None);
    let e = anon.join_content(new(Some(&cc("join")))).await.unwrap_err();
    assert!(e.to_string().contains("Not in a conversation"), "{e}");
    assert!(server.requests().is_empty());
}

#[test]
fn roster_legs_are_kept_for_a_silent_merge() {
    let mut call = active(notification(legacy(None)), None);
    call.note_roster_legs(
        &json!({
            "callAgentPath": "conversation/rosterUpdate/",
            "body": { "participants": { "8:orgid:ABC": { "endpoints": { "e1": {
                "participantId": "leg-1",
                "callLinks": { "replacement": cc("replace") }
            } } } } }
        })
        .to_string(),
    );
    assert_eq!(
        call.remote_leg("8:orgid:abc"),
        Some(json!({ "replaces": cc("replace"), "replacementTargetParticipantId": "leg-1" }))
    );
    assert_eq!(
        call.remote_leg("8:orgid:ABC"),
        call.remote_leg("8:orgid:abc")
    );
    assert_eq!(call.remote_leg("8:orgid:other"), None);
    call.note_roster_legs("not json");
    assert_eq!(call.remote_legs.len(), 1);
}

#[tokio::test]
async fn re_offers_answers_and_acknowledgements_are_posted_to_their_links() {
    let server = MockServer::start();
    server.sign_in();
    server.json("POST", &cc("reneg"), 200, json!({}));
    server.json("POST", &cc("ack"), 200, json!({}));
    server.json("POST", &cc("md"), 200, json!({}));
    server.json("POST", &cc("ta"), 200, json!({}));
    let a = auth();
    request_reoffer(
        &a.http,
        "test-skype",
        &cc("reneg"),
        me().json(),
        cb,
        "v=0 reoffer",
        share_modalities(true, false),
        "application/sdp-ngc-1.0",
    )
    .await
    .unwrap();
    let body = server.requests_to(&cc("reneg"))[0].json();
    assert_eq!(
        body,
        json!({ "mediaNegotiation": {
            "callModalities": ["Audio", "ScreenSharer"],
            "sender": me().json(),
            "links": { "mediaAnswer": cb("call/mediaAnswer/"), "rejection": cb("call/rejection/") },
            "mediaContent": {
                "blob": "v=0 reoffer",
                "contentType": "application/sdp-ngc-1.0",
                "newOffer": false,
                "escalationOccurring": false,
            },
        } })
    );
    let e = request_reoffer(
        &a.http,
        "t",
        "https://evil.example/r",
        json!({}),
        cb,
        "v=0",
        json!([]),
        "application/sdp",
    )
    .await
    .unwrap_err();
    assert!(e.to_string().contains("isn't a Teams service"), "{e}");

    let call = active(notification(legacy(None)), None);
    call.acknowledge_answer(&a, &cc("ack")).await.unwrap();
    assert_eq!(server.requests_to(&cc("ack"))[0].text(), "null");
    post_media_descriptions(&a, &cc("md"), &json!({ "requestId": 1 }))
        .await
        .unwrap();
    assert_eq!(server.requests_to(&cc("md"))[0].json()["requestId"], 1);

    answer_transfer_request(&a, &cc("ta"), None).await.unwrap();
    answer_transfer_request(&a, &cc("ta"), Some(0))
        .await
        .unwrap();
    let sent = server.requests_to(&cc("ta"));
    assert_eq!(sent[0].json(), json!({ "transferAcceptance": {} }));
    assert_eq!(
        sent[1].json(),
        json!({ "transferCompletion": { "code": 0 } })
    );
    // Our token never goes elsewhere.
    let e = answer_transfer_request(&a, "https://evil.example/t", None)
        .await
        .unwrap_err();
    assert_eq!(e.to_string(), "Transfer answer: not a Teams service link");
    // A failed request names only the status.
    server.json("POST", &cc("ack"), 404, json!({ "detail": "secret" }));
    let e = call.acknowledge_answer(&a, &cc("ack")).await.unwrap_err();
    assert_eq!(
        e.to_string(),
        "Media acknowledgement failed: HTTP 404 Not Found"
    );
    assert!(server.requests_to("https://evil.example").is_empty());
}

#[tokio::test]
async fn ringing_calls_are_declined_and_answered_calls_hung_up_on_their_legs() {
    let server = MockServer::start();
    server.sign_in();
    server.json("DELETE", &cc("reject"), 200, json!({}));
    server.json("POST", &cc("end"), 200, json!({}));
    server.json("DELETE", &cc("leg"), 200, json!({}));
    let a = auth();
    let forked_call = IncomingCall::parse(&forked().to_string()).unwrap();
    a.decline(&forked_call).await.unwrap();
    let reject = &server.requests_to(&cc("reject"))[0];
    assert_eq!(reject.method, "DELETE");
    assert_eq!(
        reject.json(),
        json!({ "callEnd": { "code": 603, "subCode": 0, "phrase": "RejectCall" } })
    );
    let legacy_call = IncomingCall::parse(&legacy(None).to_string()).unwrap();
    a.decline(&legacy_call).await.unwrap();
    assert_eq!(server.requests_to(&cc("end")).len(), 1);
    // A forked call without a reject link can't be declined.
    let mut v = forked();
    v["callNotification"]["links"]
        .as_object_mut()
        .unwrap()
        .remove("reject");
    let no_reject = IncomingCall::parse(&v.to_string()).unwrap();
    assert!(a.decline(&no_reject).await.is_err());

    let mut call = active(notification(legacy(None)), Some(me()));
    call.call_leg = Some(cc("leg"));
    call.keep_alive = Some(AbortOnDrop::spawn(std::future::pending::<()>()));
    a.hang_up(call).await.unwrap();
    let leg = &server.requests_to(&cc("leg"))[0];
    assert_eq!(leg.method, "DELETE");
    assert_eq!(
        leg.json(),
        json!({ "callEnd": { "code": 0, "subCode": 0, "phrase": "CallEndReasonLocalUserInitiated" } })
    );
    // Without a leg (an acceptance that named none) it ends on the
    // invitation's end link, as Teams' hang-up link stays the one it had.
    let no_leg = active(notification(legacy(None)), Some(me()));
    a.hang_up(no_leg).await.unwrap();
    assert_eq!(server.requests_to(&cc("end")).len(), 2);
    // A refused end surfaces.
    server.json("POST", &cc("end"), 500, json!({}));
    assert!(
        a.hang_up(active(notification(legacy(None)), None))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn call_auth_loads_the_stored_skype_token_and_probes_only_forked_calls() {
    let server = MockServer::start();
    server.sign_in();
    let loaded = CallAuth::load().await.unwrap();
    assert_eq!(loaded.skype_token, "test-skype");
    let a = auth();
    let mut video = IncomingCall::parse(
        &json!({
            "callInvitation": { "callModalities": ["Audio", "Video"], "links": { "acceptance": cc("a") } },
        })
        .to_string(),
    )
    .unwrap();
    assert!(a.probe_video(&mut video).await);
    // A forked call without our Trouter socket (or whose attach fails)
    // stays unattached.
    let mut f = IncomingCall::parse(&forked().to_string()).unwrap();
    assert!(!a.probe_video(&mut f).await);
    assert!(f.attached.is_none());
    assert!(server.requests_to(&cc("attach")).len() <= 1);
}

#[test]
fn invitations_tell_group_calls_meetings_and_tenants() {
    // A group chat's call (multi-party, its chat).
    let group = json!({
        "callNotification": { "from": { "id": "8:orgid:a", "displayName": "" }, "links": { "attach": cc("attach") }, "conversationType": "groupCall" },
        "groupChat": { "threadId": "19:grp@thread.v2" },
    });
    let call = IncomingCall::parse(&group.to_string()).unwrap();
    assert_eq!(call.group_thread(), Some("19:grp@thread.v2"));
    assert_eq!(call.thread_id().as_deref(), Some("19:grp@thread.v2"));
    assert!(call.is_conference());
    assert_eq!(call.caller_name(), "Unknown caller");
    assert_eq!(call.caller_tenant(), None);
    // A meeting's chat names the conversation without being a group call.
    let meeting = json!({
        "callNotification": { "links": { "attach": cc("attach") }, "conversationType": "meeting" },
        "groupChat": { "threadId": "19:meeting_x@thread.tacv2" },
    });
    let call = IncomingCall::parse(&meeting.to_string()).unwrap();
    assert_eq!(call.group_thread(), None);
    assert_eq!(
        call.thread_id().as_deref(),
        Some("19:meeting_x@thread.tacv2")
    );
    assert!(call.is_conference());
    let multi = json!({
        "callNotification": { "links": { "attach": cc("attach") } },
        "conversationInvitation": { "isMultiParty": true },
    });
    assert!(
        IncomingCall::parse(&multi.to_string())
            .unwrap()
            .is_conference()
    );
    // A legacy invitation's tenant and invitation data; a 1:1 isn't a
    // conference.
    let mut v = legacy(None);
    v["callInvitation"]["invitationData"] = json!({ "proximity": "1234" });
    let call = IncomingCall::parse(&v.to_string()).unwrap();
    assert_eq!(call.caller_tenant().as_deref(), Some("t-ada"));
    assert_eq!(call.invitation_data().unwrap()["proximity"], "1234");
    assert!(!call.is_conference());
    assert_eq!(call.thread_id(), None);
    // invitationData that isn't an object is none.
    v["callInvitation"]["invitationData"] = json!("x");
    assert!(
        IncomingCall::parse(&v.to_string())
            .unwrap()
            .invitation_data()
            .is_none()
    );
    // An invitation wrapped in a Trouter body is read too.
    let wrapped = json!({ "body": legacy(None) });
    assert!(IncomingCall::parse(&wrapped.to_string()).is_some());
    assert!(IncomingCall::parse("not json").is_none());
    let empty = IncomingCall {
        notification: None,
        forked: None,
        attached: None,
        group_thread: None,
        context: Default::default(),
    };
    assert_eq!(empty.call_id(), None);
    assert_eq!(empty.caller_id(), None);
}

#[test]
fn local_participants_build_teams_callbacks() {
    let m = me();
    assert_eq!(
        m.json(),
        json!({ "id": "8:orgid:me", "displayName": "Test User", "endpointId": "ep-1", "participantId": "pid-1", "languageId": "en-US" })
    );
    let c = m.callback("call/end/");
    assert!(c.starts_with(&format!("{SURL}callAgent/ep-1/")), "{c}");
    assert!(c.ends_with("/call/end/"), "{c}");
    assert_eq!(modalities(false), json!(["Audio"]));
    assert_eq!(modalities(true), json!(["Audio", "Video"]));
}

/// This thread's Trouter endpoint (our socket) while it lives.
struct Endpoint;

impl Endpoint {
    fn set() -> Self {
        crate::trouter::test_endpoint::set(Some((SURL.into(), "ep-1".into())));
        Self
    }
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        crate::trouter::test_endpoint::set(None);
    }
}

#[tokio::test]
async fn a_forked_call_is_probed_attached_once_and_accepted_on_its_leg() {
    let server = MockServer::start();
    server.sign_in();
    let _ep = Endpoint::set();
    server.json(
        "POST",
        &cc("attach"),
        200,
        json!({ "callInvitation": {
            "callModalities": ["Audio"],
            "links": { "acceptance": cc("accept") },
        } }),
    );
    server.json(
        "POST",
        &cc("accept"),
        200,
        json!({ "callAcceptanceAcknowledgement": {
            "links": {
                "callLeg": cc("leg"),
                "hold": cc("hold"),
                "transfer": cc("transfer"),
                "mediaRenegotiation": cc("reneg"),
            },
            "callKeepAliveInterval": 600,
        } }),
    );
    server.json("DELETE", &cc("leg"), 200, json!({}));
    let a = auth();
    let mut call = IncomingCall::parse(&forked().to_string()).unwrap();
    // Ringing: the invitation is fetched to tell a video call.
    assert!(!a.probe_video(&mut call).await);
    assert!(call.attached.is_some());
    let active = a.answer(call, false, true).await.unwrap();
    // Answering reuses the probe's attach.
    let attach = server.requests_to(&cc("attach"));
    assert_eq!(attach.len(), 1);
    let from = &attach[0].json()["additionalActions"][0]["input"]["participants"]["from"];
    // Our identity from the sign-in, the participant id the service gave us,
    // and our socket.
    assert_eq!(
        from["id"],
        format!("8:orgid:{}", crate::test_support::ME_OID)
    );
    assert_eq!(from["displayName"], "Test User");
    assert_eq!(from["participantId"], "p-1");
    assert_eq!(from["endpointId"], "ep-1");
    let accept = server.requests_to(&cc("accept"))[0].json();
    assert_eq!(
        accept["callAcceptance"]["acceptedBy"]["participantId"],
        "p-1"
    );
    assert!(active.me.is_some());
    assert_eq!(active.call_leg.as_deref(), Some(cc("leg").as_str()));
    assert_eq!(active.hold_link.as_deref(), Some(cc("hold").as_str()));
    assert_eq!(
        active.transfer_link.as_deref(),
        Some(cc("transfer").as_str())
    );
    assert_eq!(
        active.renegotiation_link.as_deref(),
        Some(cc("reneg").as_str())
    );
    assert!(active.keep_alive.is_some());
    assert_eq!(active.call_id().as_deref(), Some("call-2"));
    // No media yet: re-offers wait for it.
    assert!(!active.can_reoffer());
    a.hang_up(active).await.unwrap();
    assert_eq!(server.requests_to(&cc("leg"))[0].method, "DELETE");
}

#[tokio::test]
async fn a_forked_call_answered_without_a_probe_attaches_then() {
    let server = MockServer::start();
    server.sign_in();
    let _ep = Endpoint::set();
    server.json(
        "POST",
        &cc("attach"),
        200,
        json!({ "callInvitation": { "links": { "acceptance": cc("accept") } } }),
    );
    server.json("POST", &cc("accept"), 200, json!({}));
    let call = IncomingCall::parse(&forked().to_string()).unwrap();
    let active = auth().answer(call, true, false).await.unwrap();
    assert_eq!(server.requests_to(&cc("attach")).len(), 1);
    // No leg: nothing to keep alive.
    assert!(active.keep_alive.is_none() && active.call_leg.is_none());
    assert_eq!(
        server.requests_to(&cc("accept"))[0].json()["callAcceptance"]["acceptedCallModalities"],
        json!(["Audio", "Video"])
    );
    // A failed probe leaves the call to attach when answered.
    server.json("POST", &cc("attach"), 503, json!({}));
    let mut ringing = IncomingCall::parse(&forked().to_string()).unwrap();
    assert!(!auth().probe_video(&mut ringing).await);
    assert!(ringing.attached.is_none());
}

#[tokio::test]
async fn a_new_offer_in_a_one_to_one_call_keeps_its_video() {
    // Teams moving a 1:1 video call to a new offer (not a meeting
    // processor's): our answer takes the video again, sending while our
    // camera is on, as the call's first answer did (it used to refuse it,
    // and the camera couldn't carry on in the new session).
    let offer = "v=0\r\na=group:BUNDLE 0 1\r\n\
        m=audio 9 RTP/SAVP 111 0\r\na=ice-ufrag:u\r\na=ice-pwd:pppppppppppppppppppppp\r\n\
        a=fingerprint:sha-256 AA:BB\r\na=setup:actpass\r\na=mid:0\r\na=sendrecv\r\n\
        a=rtpmap:111 opus/48000/2\r\na=rtpmap:0 PCMU/8000\r\na=label:main-audio\r\n\
        m=video 9 RTP/SAVP 108\r\na=mid:1\r\na=sendrecv\r\na=rtpmap:108 H264/90000\r\n\
        a=fmtp:108 level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42e01f\r\n\
        a=label:main-video\r\n";
    let server = MockServer::start();
    server.sign_in();
    server.json("POST", &cc("reanswer"), 200, json!({}));
    let reanswer = |camera: bool| Reanswer {
        offer: offer.to_string(),
        url: cc("reanswer"),
        neg: json!({ "callModalities": ["Audio", "Video"] }),
        new_offer: true,
        meeting: false,
        from_mixer: false,
        reanswer: None,
        sharing: false,
        camera,
        me: None,
        controller: None,
    };
    let http = crate::auth::token_hosts::http_client();
    let (sdp, moved, _, _) = send_reanswer(&http, "test-skype", reanswer(true))
        .await
        .unwrap();
    let (local, _, map) = moved.expect("the media moves");
    assert!(map.is_none());
    let video = cfg!(feature = "video");
    assert_eq!(local.receive_video, video);
    assert_eq!(local.camera_on, video);
    assert_eq!(sdp.contains("a=rtpmap:108 H264/90000"), video, "{sdp}");
    // Camera off: the video is still received, ours isn't sent.
    let (_, moved, _, _) = send_reanswer(&http, "test-skype", reanswer(false))
        .await
        .unwrap();
    let (local, _, _) = moved.unwrap();
    assert_eq!(local.receive_video, video);
    assert!(!local.camera_on);
    let posted = server.requests_to(&cc("reanswer"));
    assert_eq!(posted.len(), 2);
    assert_eq!(posted[0].json()["mediaAnswer"]["mediaContent"]["blob"], sdp);
}

// --- What an answered call asks its conversation for (TASK-0657) --------

fn err_of<T>(r: Result<T>) -> String {
    match r {
        Ok(_) => panic!("expected an error"),
        Err(e) => format!("{e:#}"),
    }
}

/// The meeting call's conversation links, to change in a test.
fn links(call: &mut ActiveCall) -> &mut serde_json::Map<String, serde_json::Value> {
    call.notification
        .conversation
        .as_mut()
        .and_then(|c| c["links"].as_object_mut())
        .unwrap()
}

#[tokio::test]
async fn the_calls_participant_list_is_read_from_its_own_teams_link() {
    let server = MockServer::start();
    server.sign_in();
    let reply = json!({ "response": { "participants": [
        { "id": "28:bdd75849-e0a6-4cce-8fc1-d7c0d4da43e5", "endpoints": [] }
    ] } });
    server.json("POST", &cc("all"), 200, reply.clone());
    let mut call = meeting_call();
    links(&mut call).insert("getAllParticipants".into(), json!(cc("all")));
    let a = auth();
    // Prepared from the call, sent without it (the reply as the service
    // gives it: the roster form leaves a recorder's endpoints out).
    let request = call.participants_reply_request(&a).unwrap();
    assert_eq!(request.await.unwrap(), reply);
    let sent = server.requests_to(&cc("all"));
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].json(),
        json!({ "from": "8:orgid:me", "scope": "call", "scenario": 0 })
    );
    assert_eq!(sent[0].header("x-skypetoken"), Some("test-skype"));

    // Only a Teams service link is asked; with none, or outside the
    // conversation, nothing is sent.
    links(&mut call).insert(
        "getAllParticipants".into(),
        json!("https://evil.example/all"),
    );
    assert!(err_of(call.participants_reply_request(&a)).contains("No participant list"));
    links(&mut call).remove("getAllParticipants");
    assert!(err_of(call.participants_reply_request(&a)).contains("No participant list"));
    let mut outside = meeting_call();
    links(&mut outside).insert("getAllParticipants".into(), json!(cc("all")));
    outside.me = None;
    assert!(
        err_of(outside.participants_reply_request(&a)).contains("Not in the call's conversation")
    );
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn merging_a_held_call_adds_each_person_with_the_leg_they_replace() {
    let server = MockServer::start();
    server.sign_in();
    server.json("POST", &cc("add"), 200, json!({}));
    let people = [
        super::super::outgoing::MergePerson {
            id: "8:orgid:ann".into(),
            participant_id: "p-ann".into(),
            display_name: Some("Ann".into()),
            replacement: Some(json!({ "replaces": cc("legs/ann") })),
        },
        super::super::outgoing::MergePerson {
            id: "8:orgid:bo".into(),
            participant_id: "p-bo".into(),
            display_name: None,
            replacement: None,
        },
    ];
    let a = auth();
    meeting_call()
        .merge_in_request(&a, "19:group@thread.v2", &people)
        .await
        .unwrap();
    let sent = server.requests_to(&cc("add"));
    assert_eq!(sent.len(), 1);
    let body = sent[0].json();
    // We ask, in Teams' language field, for both people on the group chat
    // of everyone in both calls.
    assert_eq!(body["participants"]["from"]["id"], "8:orgid:me");
    assert_eq!(body["participants"]["from"]["languageId"], "en-US");
    assert_eq!(
        body["participants"]["to"],
        json!([
            { "id": "8:orgid:ann", "participantId": "p-ann", "displayName": "Ann",
              "replacementDetails": { "replaces": cc("legs/ann") } },
            { "id": "8:orgid:bo", "participantId": "p-bo" },
        ])
    );
    assert_eq!(body["groupChat"]["threadId"], "19:group@thread.v2");
    assert_eq!(
        body["links"]["addParticipantSuccess"],
        cb("conversation/addParticipantSuccess/")
    );
    assert_eq!(
        body["links"]["addParticipantFailure"],
        cb("conversation/addParticipantFailure/")
    );
    assert_eq!(sent[0].header("x-skypetoken"), Some("test-skype"));

    // No addParticipant link, or not in the conversation: refused before
    // anything is sent.
    let mut no_link = meeting_call();
    links(&mut no_link).remove("addParticipant");
    assert!(
        err_of(
            no_link
                .merge_in_request(&a, "19:group@thread.v2", &people)
                .await
        )
        .contains("No addParticipant link")
    );
    let mut outside = meeting_call();
    outside.me = None;
    assert!(
        err_of(
            outside
                .merge_in_request(&a, "19:group@thread.v2", &people)
                .await
        )
        .contains("Not in the call's conversation")
    );
    assert_eq!(server.requests_to(&cc("add")).len(), 1);
}

#[tokio::test]
async fn shared_content_is_joined_only_on_a_teams_link_and_forgotten_when_refused() {
    use super::super::content_sharing::{CHAIN_ID_HEADER, Session};
    let server = MockServer::start();
    server.sign_in();
    server.json(
        "POST",
        &cc("join"),
        200,
        json!({ "contentSharing": {
            "links": { "takeControl": cc("take") },
            "sessionState": "{\"s\":1}",
            "sequenceNumber": 2,
        } }),
    );
    server.json("POST", &cc("refused"), 403, json!({}));
    let session = |corr: &str, link: Option<String>| Session {
        correlation_id: corr.into(),
        presenter: "8:orgid:presenter".into(),
        join_link: link,
        ..Default::default()
    };
    let mut call = meeting_call();
    let s = call
        .join_content(session("j1", Some(cc("join"))))
        .await
        .unwrap();
    assert_eq!(s.state, "{\"s\":1}");
    assert_eq!(s.sequence, 2);
    assert_eq!(s.links.take_control, Some(cc("take")));
    assert!(call.joined_content.contains_key("j1"));
    let sent = server.requests_to(&cc("join"));
    assert_eq!(sent.len(), 1);
    // Teams' calling headers: the session's chain, the call's.
    assert_eq!(sent[0].header(CHAIN_ID_HEADER), Some("j1"));
    assert_eq!(sent[0].header("x-microsoft-skype-chain-id"), Some("call-9"));
    assert_eq!(sent[0].header("authorization"), Some("Bearer test-ic3"));
    assert_eq!(
        sent[0].json()["contentSharing"]["links"]["sessionUpdate"],
        cb("conversation/contentSharingUpdate/")
    );

    // A join the service refuses is forgotten again.
    assert!(err_of(call.join_content(session("j2", Some(cc("refused")))).await).contains("403"));
    assert!(!call.joined_content.contains_key("j2"));
    // No join link, a link that isn't Teams', or outside a conversation:
    // refused, nothing sent, nothing followed.
    assert!(err_of(call.join_content(session("j3", None)).await).contains("no join link"));
    assert!(
        err_of(
            call.join_content(session("j4", Some("https://evil.example/join".into())))
                .await
        )
        .contains("not a Teams service link")
    );
    let mut outside = active(notification(legacy(None)), None);
    assert!(
        err_of(outside.join_content(session("j5", Some(cc("join")))).await)
            .contains("Not in a conversation")
    );
    assert_eq!(server.requests_to(&cc("join")).len(), 1);
    for gone in ["j3", "j4"] {
        assert!(!call.joined_content.contains_key(gone));
    }
    assert!(outside.joined_content.is_empty());
}

#[tokio::test]
async fn a_media_change_needs_the_conversation_a_renegotiation_link_and_media() {
    let server = MockServer::start();
    server.sign_in();
    let a = auth();
    let mut call = meeting_call();
    assert!(
        err_of(
            call.offer_media(&a, webrtc_audio::Reoffer::Camera(true))
                .await
        )
        .contains("can't renegotiate media")
    );
    call.renegotiation_link = Some(cc("renegotiate"));
    assert!(
        err_of(
            call.offer_media(&a, webrtc_audio::Reoffer::Share(true))
                .await
        )
        .contains("No media to change")
    );
    let mut outside = active(notification(legacy(None)), None);
    outside.renegotiation_link = Some(cc("renegotiate"));
    assert!(
        err_of(
            outside
                .offer_media(&a, webrtc_audio::Reoffer::Camera(false))
                .await
        )
        .contains("needs a Teams call")
    );
    assert!(!call.reoffer_pending());
    // Nothing to describe to the meeting without media either.
    call.media_descriptions = Some((cc("descriptions"), std::sync::atomic::AtomicU64::new(1)));
    assert!(call.media_descriptions_request().is_none());
    assert!(server.requests().is_empty());
}

// --- Answering a WebRTC offer (TASK-0657.06) ---------------------------

/// The accept's answer, with the call's leg.
fn accept_with_leg(server: &MockServer) {
    server.json(
        "POST",
        &cc("accept"),
        200,
        json!({ "callAcceptanceAcknowledgement": { "links": { "callLeg": cc("leg") } } }),
    );
}

/// A call from Teams on the web (a DTLS-SRTP offer) is answered with our
/// media's answer, accepted, and its media connects: here the caller is a
/// session of our own on this machine, its offer the invitation's and our
/// posted answer the one it takes.
#[cfg(feature = "audio")]
#[tokio::test]
async fn a_web_callers_offer_is_answered_and_its_media_connects() {
    let server = MockServer::start();
    server.sign_in();
    let _ep = Endpoint::set();
    server.json("POST", &cc("answer"), 200, json!({}));
    accept_with_leg(&server);
    let caller = webrtc_audio::LocalAudio::prepare().await.unwrap();
    let offer = caller.offer_sdp();
    let call = IncomingCall::parse(&legacy(Some(&offer)).to_string()).unwrap();
    let answering = tokio::spawn(async move { auth().answer(call, false, true).await });
    // The caller takes our answer once it's posted, as Teams would.
    let answer = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            if let Some(r) = server.requests_to(&cc("answer")).first() {
                break r.json();
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("our answer is posted");
    let sdp = answer["mediaAnswer"]["mediaContent"]["blob"]
        .as_str()
        .expect("an SDP answer")
        .to_string();
    let ours = webrtc_audio::WebRtcOffer::parse(&sdp).expect("a DTLS-SRTP answer");
    let theirs = tokio::time::timeout(
        std::time::Duration::from_secs(30),
        webrtc_audio::WebRtcAudioSession::start_as_offerer(caller, ours),
    )
    .await
    .expect("the caller connects in time")
    .expect("the caller's media connects");
    let active = tokio::time::timeout(std::time::Duration::from_secs(30), answering)
        .await
        .expect("answered in time")
        .unwrap()
        .expect("the call is answered");
    // Connected, on the leg the acceptance gave, the microphone on.
    assert!(active.has_audio());
    assert_eq!(active.call_leg.as_deref(), Some(cc("leg").as_str()));
    assert!(!active.webrtc.as_ref().unwrap().is_muted());
    assert_eq!(server.requests_to(&cc("accept")).len(), 1);
    // Nothing ended.
    assert!(server.requests_to(&cc("leg")).is_empty());
    drop(theirs);
}

/// Invited into a meeting (a cast adding a room, someone adding us): the
/// processor's offer is answered as a meeting join's is, on its own mids,
/// and accepted; media that can't connect then hangs the call up on its
/// leg and the answer fails with why.
#[tokio::test]
async fn a_meetings_invitation_is_answered_as_a_meeting_and_hung_up_without_media() {
    let server = MockServer::start();
    server.sign_in();
    let _ep = Endpoint::set();
    server.json("POST", &cc("answer"), 200, json!({}));
    accept_with_leg(&server);
    server.json("DELETE", &cc("leg"), 200, json!({}));
    // The processor nowhere to be reached: this machine's discard port.
    let offer = super::super::webrtc_audio::tests::processor_move_offer()
        .replace("52.113.222.85", "127.0.0.1")
        .replace(" 3478 ", " 9 ")
        .replace(" 3480 ", " 9 ");
    assert!(webrtc_audio::MidMap::for_meeting_offer(&offer).is_some());
    let call = IncomingCall::parse(&legacy(Some(&offer)).to_string()).unwrap();
    let e = tokio::time::timeout(
        std::time::Duration::from_secs(60),
        auth().answer(call, false, true),
    )
    .await
    .expect("over in time")
    .err()
    .expect("the answer fails");
    assert!(format!("{e:#}").contains("media couldn't connect"), "{e:#}");
    // Answered on the processor's mids (sharing 3, data 4), accepted, then
    // ended on its leg.
    let answer = server.requests_to(&cc("answer"));
    assert_eq!(answer.len(), 1);
    let blob = answer[0].json()["mediaAnswer"]["mediaContent"]["blob"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        blob.contains("a=mid:3\r\n") && blob.contains("a=mid:4\r\n"),
        "{blob}"
    );
    assert_eq!(server.requests_to(&cc("accept")).len(), 1);
    let leg = server.requests_to(&cc("leg"));
    assert_eq!(leg.len(), 1);
    assert_eq!(leg[0].method, "DELETE");
}
