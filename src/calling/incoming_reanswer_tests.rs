// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The answer to a peer's re-offer, against the local HTTPS test server
//! (TASK-0657.06): what `send_reanswer` posts to the re-offer's
//! mediaAnswer link (our SDP in the offer's content type, the modalities a
//! meeting's answer names, who we are, a meeting's controller content),
//! a meeting processor's move answered as a meeting on its own mids, and
//! what `apply_reanswer` leaves when there's nothing new to start.

use super::*;
use crate::test_support::MockServer;
use serde_json::{Value, json};

/// A call controller (an allowed Teams service host).
const CC: &str = "https://cc-uswe-01.cc.skype.com/cc/v1";

fn answer_link() -> String {
    format!("{CC}/legs/l1/mediaAnswer/")
}

const ACK: &str = "https://pub-ent-uswe-01-t.trouter.teams.microsoft.com/v4/f/abc/callAgent/x1/call/mediaAcknowledgement/";

/// A re-offer of a call's media that isn't new: answered from our session
/// (`ours`).
fn reoffer(neg: Value, meeting: bool, ours: &str) -> Reanswer {
    Reanswer {
        offer: "v=0 theirs".into(),
        url: answer_link(),
        neg,
        new_offer: false,
        meeting,
        from_mixer: false,
        reanswer: Some(ours.into()),
        sharing: false,
        camera: false,
        me: Some((json!({ "id": "8:orgid:me" }), ACK.into())),
        controller: Some(json!({ "controllerCallbacks": "c" })),
    }
}

async fn posted_answer(server: &MockServer, r: Reanswer) -> (SentReanswer, Value) {
    let http = crate::auth::token_hosts::http_client();
    let before = server.requests_to(&answer_link()).len();
    let sent = send_reanswer(&http, "test-skype", r).await.unwrap();
    let posted = server.requests_to(&answer_link());
    assert_eq!(posted.len(), before + 1, "one answer posted");
    let body = posted.last().unwrap().json();
    (sent, body["mediaAnswer"].clone())
}

#[tokio::test]
async fn a_re_offer_is_answered_with_our_sdp_in_the_type_it_came_in() {
    let server = MockServer::start();
    server.sign_in();
    server.json("POST", &answer_link(), 200, json!({}));
    let neg = json!({
        "mediaContent": { "blob": "v=0 theirs", "contentType": "application/sdp-ngc-0.5" },
        "callModalities": ["Audio"],
    });
    let ((sdp, moved, offer, offered_type), answer) =
        posted_answer(&server, reoffer(neg, false, "v=0 ours")).await;
    // Our session's answer, nothing new to start.
    assert_eq!(sdp, "v=0 ours");
    assert!(moved.is_none());
    assert_eq!(offer, "v=0 theirs");
    // The call's offers follow the type this one came in.
    assert_eq!(offered_type.as_deref(), Some("application/sdp-ngc-0.5"));
    assert_eq!(
        answer["mediaContent"],
        json!({ "blob": "v=0 ours", "contentType": "application/sdp-ngc-0.5" })
    );
    // The modalities as the offer named them; who we are, and where the
    // acknowledgement goes.
    assert_eq!(answer["callModalities"], json!(["Audio"]));
    assert_eq!(answer["sender"], json!({ "id": "8:orgid:me" }));
    assert_eq!(answer["links"], json!({ "mediaAcknowledgement": ACK }));
    // Not a meeting: no media controller content.
    assert!(answer.get("clientContentForMediaController").is_none());
}

#[tokio::test]
async fn a_meetings_answer_names_what_the_call_carries_when_the_offer_doesnt() {
    let server = MockServer::start();
    server.sign_in();
    server.json("POST", &answer_link(), 200, json!({}));
    // The processor's offers name nothing: the answer says what we send.
    let names_nothing = json!({ "callModalities": [] });
    let mut r = reoffer(names_nothing.clone(), true, "v=0 ours");
    (r.sharing, r.camera) = (true, true);
    let (_, answer) = posted_answer(&server, r).await;
    assert_eq!(
        answer["callModalities"],
        json!(["Audio", "Video", "ScreenSharer"])
    );
    // A meeting's answer carries its media controller content.
    assert_eq!(
        answer["clientContentForMediaController"],
        json!({ "controllerCallbacks": "c" })
    );
    let (_, answer) = posted_answer(&server, reoffer(names_nothing.clone(), true, "v=0")).await;
    assert_eq!(answer["callModalities"], json!(["Audio", "ScreenViewer"]));

    // Not a meeting: an empty list stays empty; none at all is audio.
    let (_, answer) = posted_answer(&server, reoffer(names_nothing, false, "v=0")).await;
    assert_eq!(answer["callModalities"], json!([]));
    let ((_, _, _, offered_type), answer) =
        posted_answer(&server, reoffer(json!({}), false, "v=0")).await;
    assert_eq!(answer["callModalities"], json!(["audio"]));
    // An offer that names no content type: ours is plain SDP, and the
    // call's own offers keep theirs.
    assert_eq!(answer["mediaContent"]["contentType"], "application/sdp");
    assert_eq!(offered_type, None);

    // Without who we are, the answer names no sender or links.
    let mut r = reoffer(json!({}), false, "v=0");
    r.me = None;
    let (_, answer) = posted_answer(&server, r).await;
    assert!(answer.get("sender").is_none() && answer.get("links").is_none());
}

#[tokio::test]
async fn a_processors_move_is_answered_as_a_meeting_on_its_own_mids() {
    let server = MockServer::start();
    server.sign_in();
    server.json("POST", &answer_link(), 200, json!({}));
    let offer = super::super::webrtc_audio::tests::processor_move_offer();
    // Teams' mixer moving a 1:1 call to itself (a hold's music): answered
    // as a meeting processor's offer, though the call isn't a meeting.
    for (meeting, from_mixer) in [(true, false), (false, true)] {
        let r = Reanswer {
            offer: offer.clone(),
            url: answer_link(),
            neg: json!({ "callModalities": [] }),
            new_offer: true,
            meeting,
            from_mixer,
            reanswer: None,
            sharing: false,
            camera: true,
            me: None,
            controller: None,
        };
        let ((sdp, moved, _, _), answer) = posted_answer(&server, r).await;
        let (local, parsed, map) = moved.expect("the media moves");
        let map = map.expect("answered on the processor's mids");
        // A meeting's media: the slots received, the transport-wide
        // extension at the id the offer gave it.
        assert!(local.meeting && local.receive_video);
        assert_eq!(local.twcc_id, 5);
        assert!(local.answered_pts.is_some());
        assert_eq!(parsed.slots.len(), 9);
        assert!(parsed.share_slot.is_some());
        // The answer goes out on the offer's own mids (sharing 3, data 4),
        // and names what we send.
        assert_eq!(map.wire_mid("0"), "1");
        assert!(
            sdp.contains("a=mid:3\r\n") && sdp.contains("a=mid:4\r\n"),
            "{sdp}"
        );
        assert_eq!(answer["mediaContent"]["blob"], sdp.as_str());
        assert_eq!(
            answer["callModalities"],
            json!(["Audio", "Video", "ScreenViewer"])
        );
    }
}

#[tokio::test]
async fn a_refused_re_answer_fails_and_changes_nothing() {
    let server = MockServer::start();
    server.sign_in();
    server.json("POST", &answer_link(), 500, json!({}));
    let http = crate::auth::token_hosts::http_client();
    let e = send_reanswer(&http, "test-skype", reoffer(json!({}), false, "v=0"))
        .await
        .err()
        .expect("refused");
    assert!(format!("{e:#}").contains("Re-answer failed"), "{e:#}");

    // A link off Teams' service hosts gets nothing.
    let mut r = reoffer(json!({}), false, "v=0");
    r.url = "https://evil.example.com/mediaAnswer/".into();
    let e = send_reanswer(&http, "test-skype", r).await.err().unwrap();
    assert!(
        format!("{e:#}").contains("not a Teams service link"),
        "{e:#}"
    );
    assert_eq!(server.requests_to(&answer_link()).len(), 1);

    // Its failure is the step's; a re-answered offer without media to
    // note it on leaves the call not held.
    let mut session = None;
    match apply_reanswer(&mut session, Err(anyhow::anyhow!("Re-answer failed"))) {
        Applied::Done(Err(e)) => assert_eq!(e.to_string(), "Re-answer failed"),
        _ => panic!("the failure is the step's"),
    }
    let sent: SentReanswer = ("v=0".into(), None, "v=0 theirs".into(), Some("t".into()));
    match apply_reanswer(&mut session, Ok(sent)) {
        Applied::Done(Ok(held)) => assert!(!held),
        _ => panic!("nothing new to start"),
    }
}
