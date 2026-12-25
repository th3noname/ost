// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! RTX in our SDP (TASK-0921): answered when a peer offers it for the
//! H.264 we take, offered on the lines we send, moved with a sharing line
//! we take over, and what each line's retransmission then uses.

use super::session_tests::{call, local};
use super::*;

/// Teams desktop 26334's 1:1 offer, trimmed: X-H264UC and H.264, each
/// with its RTX, and Teams' SSRC range and FID group.
const TEAMS_OFFER: &str = "v=0\r\na=group:BUNDLE audio_0 video_1\r\n\
    m=audio 9 RTP/SAVP 111 0\r\na=ice-ufrag:u\r\na=ice-pwd:pppppppppppppppppppppp\r\n\
    a=fingerprint:sha-256 AA:BB\r\na=setup:actpass\r\na=mid:audio_0\r\na=sendrecv\r\n\
    a=rtpmap:111 opus/48000/2\r\na=rtpmap:0 PCMU/8000\r\na=label:main-audio\r\n\
    m=video 9 RTP/SAVP 122 125 107 99 123\r\na=x-ssrc-range:25779-25878\r\n\
    a=ssrc-group:FID 25779 25829\r\na=rtcp-fb:* nack\r\na=rtcp-fb:* nack pli\r\n\
    a=label:main-video\r\na=mid:video_1\r\na=sendrecv\r\n\
    a=rtpmap:122 X-H264UC/90000\r\na=fmtp:122 packetization-mode=1;mst-mode=NI-TC\r\n\
    a=rtpmap:125 rtx/90000\r\na=fmtp:125 apt=122\r\n\
    a=rtpmap:107 H264/90000\r\n\
    a=fmtp:107 profile-level-id=42C02A;packetization-mode=1;max-mbps=3600;max-fs=240;max-br=208;max-fps=1500\r\n\
    a=rtpmap:99 rtx/90000\r\na=fmtp:99 apt=107\r\na=rtpmap:123 x-ulpfecuc/90000\r\n";

fn lines(section: &str) -> Vec<&str> {
    section.lines().map(str::trim_end).collect()
}

#[tokio::test]
async fn teams_rtx_for_the_h264_we_take_is_answered_with_our_rtx_stream() {
    let o = WebRtcOffer::parse(TEAMS_OFFER).unwrap();
    let v = o.video.clone().unwrap();
    assert_eq!((v.payload_type, v.rtx), (107, Some(99)));
    let la = local(31, true).await;
    let ssrc = la.video_ssrc;
    let a = la.answer_sdp_with(&o, true);
    let line = section_with_mid(&a, "video_1").unwrap();
    let got = lines(line);
    assert!(got[0].ends_with(" RTP/SAVP 107 99"), "{line}");
    for want in [
        "a=rtpmap:99 rtx/90000".to_string(),
        "a=fmtp:99 apt=107".to_string(),
        "a=rtcp-fb:107 nack".to_string(),
        "a=rtcp-fb:107 nack pli".to_string(),
        format!("a=x-ssrc-range:{ssrc}-{}", ssrc + 1),
        format!("a=ssrc-group:FID {ssrc} {}", ssrc + 1),
    ] {
        assert!(got.contains(&want.as_str()), "{want} in {line}");
    }
    // X-H264UC's RTX isn't ours to answer.
    assert!(!got.contains(&"a=rtpmap:125 rtx/90000") && !line.contains("apt=122"));
}

#[tokio::test]
async fn without_rtx_offered_none_is_answered() {
    let plain = TEAMS_OFFER
        .replace("a=rtpmap:99 rtx/90000\r\na=fmtp:99 apt=107\r\n", "")
        .replace(" 107 99 ", " 107 ");
    let o = WebRtcOffer::parse(&plain).unwrap();
    assert_eq!(o.video.as_ref().unwrap().rtx, None);
    let la = local(32, true).await;
    let ssrc = la.video_ssrc;
    let line = section_with_mid(&la.answer_sdp_with(&o, true), "video_1")
        .unwrap()
        .to_string();
    let got = lines(&line);
    assert!(got[0].ends_with(" RTP/SAVP 107"), "{line}");
    assert!(!line.contains("rtx") && !line.contains("FID"), "{line}");
    assert!(!got.contains(&"a=rtcp-fb:107 nack"), "{line}");
    assert!(got.contains(&format!("a=x-ssrc-range:{ssrc}-{ssrc}").as_str()));
}

#[tokio::test]
async fn our_offers_carry_rtx_on_the_lines_we_send_only() {
    let la = local(33, true).await;
    let o = la.offer_sdp_with_video();
    let camera = section_with_mid(&o, VIDEO_MID).unwrap();
    assert!(lines(camera)[0].ends_with(" RTP/SAVP 107 99"), "{camera}");
    assert!(lines(camera).contains(&"a=fmtp:99 apt=107"));
    let share = section_with_mid(&o, SHARE_MID).unwrap();
    assert!(lines(share)[0].ends_with(" RTP/SAVP 102 98"), "{share}");
    assert!(lines(share).contains(&"a=fmtp:98 apt=102"));
    // A meeting: the camera and the screen, not the receive slots.
    let m = la.offer_sdp_meeting();
    use super::super::meeting_media as mm;
    assert!(
        section_with_mid(&m, mm::CAMERA_MID)
            .unwrap()
            .contains("a=fmtp:99 apt=107")
    );
    assert!(
        section_with_mid(&m, mm::SHARE_MID)
            .unwrap()
            .contains("a=fmtp:98 apt=102")
    );
    for mid in mm::slot_mids() {
        let slot = section_with_mid(&m, &mid).unwrap();
        assert!(!slot.contains("rtx") && !slot.contains("FID"), "{slot}");
    }
    // Teams' answer to it, as an offer of ours parses: RTX for the camera.
    assert_eq!(
        WebRtcOffer::parse(&o).unwrap().video.unwrap().rtx,
        Some(PT_RTX_OFFER)
    );
}

#[tokio::test]
async fn a_sharing_line_we_take_over_moves_its_rtx_or_drops_it() {
    let la = local(34, true).await;
    let s = la.share_ssrc;
    let o = la.offer_sdp_with_video();
    let ours = section_with_mid(&o, SHARE_MID).unwrap();
    let moved = retarget_video_section(
        ours,
        PT_H264_SHARE_OFFER,
        107,
        "42C02A",
        "appsharing_3",
        "recvonly",
        "active",
        Some(99),
    );
    let got = lines(&moved);
    assert!(got[0].ends_with(" RTP/SAVP 107 99"), "{moved}");
    for want in [
        "a=rtpmap:99 rtx/90000".to_string(),
        "a=fmtp:99 apt=107".to_string(),
        "a=rtcp-fb:107 nack".to_string(),
        format!("a=ssrc-group:FID {s} {}", s + 1),
    ] {
        assert!(got.contains(&want.as_str()), "{want} in {moved}");
    }
    assert!(
        !got.contains(&"a=rtpmap:98 rtx/90000") && !moved.contains("apt=102"),
        "{moved}"
    );
    let dropped = retarget_video_section(
        ours,
        PT_H264_SHARE_OFFER,
        107,
        "42C02A",
        "appsharing_3",
        "recvonly",
        "active",
        None,
    );
    let got = lines(&dropped);
    assert!(got[0].ends_with(" RTP/SAVP 107"), "{dropped}");
    assert!(
        !dropped.contains("rtx") && !dropped.contains("FID"),
        "{dropped}"
    );
    assert!(!got.contains(&"a=rtcp-fb:107 nack"), "{dropped}");
    assert!(
        got.contains(&format!("a=x-ssrc-range:{s}-{s}").as_str()),
        "{dropped}"
    );
}

/// `sdp` without its `mid` line (and the mid out of BUNDLE).
fn without_line(sdp: &str, mid: &str) -> String {
    let section = section_with_mid(sdp, mid).unwrap();
    sdp.replace(section, "")
        .replace("a=group:BUNDLE 0 1 2 3", "a=group:BUNDLE 0 1 3")
}

/// The other side's answer to `offer`, receiving on the line `mid`, with
/// or without its RTX.
fn receiving(offer: &str, mid: &str, rtx: bool) -> String {
    let line = section_with_mid(offer, mid).unwrap();
    let mut answered = line
        .replace("a=sendonly", "a=recvonly")
        .replace("a=setup:actpass", "a=setup:active");
    if !rtx {
        answered = answered
            .lines()
            .filter(|l| !l.contains("rtx/90000") && !l.contains("apt="))
            .map(|l| format!("{l}\r\n"))
            .collect();
    }
    offer.replace(line, &answered)
}

/// A 1:1 call placed without a sharing line (as Teams desktop 26334
/// places its own): the answering side.
async fn answered_call(n: u32) -> (WebRtcAudioSession, WebRtcAudioSession) {
    let (la, lb) = (local(n, true).await, local(n + 1, true).await);
    let offer_sdp = without_line(&la.offer_sdp_with_video(), SHARE_MID);
    let parsed = WebRtcOffer::parse(&offer_sdp).unwrap();
    let answer_sdp = lb.answer_sdp_with(&parsed, true);
    call(la, lb, &offer_sdp, &answer_sdp).await
}

fn share_rtx(s: &WebRtcAudioSession) -> Option<u8> {
    let (v, _) = s.share_out.as_ref().unwrap();
    v.resend.payload_type(v.pt.load(Ordering::Relaxed))
}

#[tokio::test]
async fn each_line_resends_on_the_rtx_its_offer_and_answer_agree_on() {
    let (a, b) = answered_call(35).await;
    let camera = |s: &WebRtcAudioSession| {
        let v = s.video_out.as_ref().unwrap();
        v.resend.payload_type(v.pt.load(Ordering::Relaxed))
    };
    // The camera: the answering side from the offer it answered. Neither
    // camera was on, so the answer left the line inactive: the calling
    // side takes RTX from the re-offer that turns its camera on.
    assert_eq!(camera(&b), Some(PT_RTX_OFFER));
    assert_eq!(camera(&a), None);
    let reoffer = a.reoffer(Reoffer::Camera(true)).unwrap();
    a.take_reoffer_answer(&receiving(&reoffer, VIDEO_MID, true))
        .unwrap();
    assert_eq!(camera(&a), Some(PT_RTX_OFFER));
    // The sharing line we add: nothing until an answer takes it, then the
    // RTX that answer keeps.
    assert_eq!(share_rtx(&b), None);
    let reoffer = b.reoffer(Reoffer::Share(true)).unwrap();
    b.take_reoffer_answer(&receiving(&reoffer, ADDED_SHARE_MID, true))
        .unwrap();
    assert_eq!(share_rtx(&b), Some(PT_RTX_SHARE_OFFER));
}

#[tokio::test]
async fn an_answer_without_rtx_leaves_the_line_without_retransmission() {
    let (_a, b) = answered_call(37).await;
    let reoffer = b.reoffer(Reoffer::Share(true)).unwrap();
    b.take_reoffer_answer(&receiving(&reoffer, ADDED_SHARE_MID, false))
        .unwrap();
    assert_eq!(share_rtx(&b), None);
}

/// `sdp` with the RTX of its line `mid` taken out, as a peer's re-offer
/// without RTX would have it.
fn without_rtx(sdp: &str, mid: &str, rtx: u8) -> String {
    let line = section_with_mid(sdp, mid).unwrap();
    let plain: String = line
        .lines()
        .filter(|l| {
            !l.starts_with(&format!("a=rtpmap:{rtx} ")) && !l.starts_with(&format!("a=fmtp:{rtx} "))
        })
        .map(|l| {
            if l.starts_with("m=video ") {
                l.replace(&format!(" {rtx}"), "")
            } else {
                l.to_string()
            }
        })
        .map(|l| format!("{l}\r\n"))
        .collect();
    sdp.replace(line, &plain)
}

#[tokio::test]
async fn a_re_offer_without_rtx_is_answered_without_it() {
    let (a, b) = answered_call(39).await;
    let camera = |s: &WebRtcAudioSession| {
        let v = s.video_out.as_ref().unwrap();
        v.resend.payload_type(v.pt.load(Ordering::Relaxed))
    };
    assert_eq!(camera(&b), Some(PT_RTX_OFFER));
    // The other side re-offers the camera without RTX: the answer has none
    // (not the RTX of our first answer), and nothing is resent.
    let reoffer = a.reoffer(Reoffer::Camera(true)).unwrap();
    let plain = without_rtx(&reoffer, VIDEO_MID, PT_RTX_OFFER);
    assert!(
        !section_with_mid(&plain, VIDEO_MID)
            .unwrap()
            .contains("rtx/90000")
    );
    let answer = b.answer_reoffer(&plain).unwrap();
    let line = section_with_mid(&answer, VIDEO_MID).unwrap();
    assert!(lines(line)[0].ends_with(" RTP/SAVP 107"), "{line}");
    assert!(
        !line.contains("rtx/90000") && !line.contains("FID"),
        "{line}"
    );
    assert!(!lines(line).contains(&"a=rtcp-fb:107 nack"), "{line}");
    assert_eq!(camera(&b), None);
    a.take_reoffer_answer(&answer).unwrap();
    // Offered again: answered again, and resent again.
    let reoffer = a.reoffer(Reoffer::Camera(false)).unwrap();
    let answer = b.answer_reoffer(&reoffer).unwrap();
    let line = section_with_mid(&answer, VIDEO_MID).unwrap();
    assert!(lines(line).contains(&"a=fmtp:99 apt=107"), "{line}");
    assert_eq!(camera(&b), Some(PT_RTX_OFFER));
}

#[test]
fn set_rtx_renumbers_or_drops_and_leaves_a_line_without_rtx_alone() {
    let ours = "m=video 9 RTP/SAVP 107 99\r\na=mid:1\r\na=rtpmap:107 H264/90000\r\n\
        a=fmtp:107 packetization-mode=1\r\na=rtpmap:99 rtx/90000\r\na=fmtp:99 apt=107\r\n\
        a=rtcp-fb:107 nack\r\na=rtcp-fb:107 nack pli\r\na=x-ssrc-range:5-6\r\na=ssrc-group:FID 5 6\r\n";
    assert_eq!(set_rtx(ours, 107, Some(99)), ours);
    let moved = set_rtx(ours, 107, Some(97));
    assert!(
        moved.starts_with("m=video 9 RTP/SAVP 107 97\r\n"),
        "{moved}"
    );
    assert!(
        moved.contains("a=rtpmap:97 rtx/90000\r\na=fmtp:97 apt=107\r\n"),
        "{moved}"
    );
    assert!(
        moved.contains("a=ssrc-group:FID 5 6") && !moved.contains(":99 "),
        "{moved}"
    );
    let gone = set_rtx(ours, 107, None);
    assert_eq!(
        gone,
        "m=video 9 RTP/SAVP 107\r\na=mid:1\r\na=rtpmap:107 H264/90000\r\n\
         a=fmtp:107 packetization-mode=1\r\na=rtcp-fb:107 nack pli\r\na=x-ssrc-range:5-5\r\n"
    );
    assert_eq!(set_rtx(&gone, 107, Some(99)), gone);
}

/// The RTX lookup reads a section once, however many attributes it has: a
/// section of 8,000 fmtp lines that name nothing is read in well under a
/// second (scanning the section again for each of them takes seconds).
#[test]
fn the_rtx_lookup_is_one_pass_over_a_huge_section() {
    let mut s = String::from("m=video 9 RTP/SAVP 107 99\r\na=rtpmap:107 H264/90000\r\n");
    for i in 0..8_000 {
        s.push_str(&format!("a=fmtp:{} x={i}\r\n", i % 128));
    }
    s.push_str("a=rtpmap:99 rtx/90000\r\na=fmtp:99 apt=107\r\n");
    let t = std::time::Instant::now();
    assert_eq!(rtx_payload_type(&s, 107), Some(99));
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
}

/// A re-offer of thousands of lines is reconciled in one pass: its
/// sections are indexed by mid once (looking each of 8,000 answered lines
/// up in the whole offer again took seconds).
#[test]
fn reconciling_a_huge_re_offer_is_one_pass() {
    let section = |mid: usize, rtx: bool| {
        let mut s = format!(
            "m=video 9 RTP/SAVP 107{}\r\na=mid:{mid}\r\n",
            if rtx { " 99" } else { "" }
        );
        s.push_str("a=rtpmap:107 H264/90000\r\n");
        if rtx {
            s.push_str("a=rtpmap:99 rtx/90000\r\na=fmtp:99 apt=107\r\n");
        }
        s
    };
    let (mut answer, mut offer) = (String::from("v=0\r\n"), String::from("v=0\r\n"));
    for mid in 0..8_000 {
        answer.push_str(&section(mid, true));
        // The last line's RTX is no longer offered.
        offer.push_str(&section(mid, mid != 7_999));
    }
    let t = std::time::Instant::now();
    let got = reconcile_rtx(&answer, &offer);
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
    assert!(section_with_mid(&got, "0").unwrap().contains("apt=107"));
    let last = section_with_mid(&got, "7999").unwrap();
    assert!(!last.contains("rtx/90000"), "{last}");
}

/// A meeting processor that moved the call numbers our lines its own way
/// ([`MidMap`]): our answers and its re-offers carry its mids, and a line's
/// RTX is found under its mid for the line. Ours for the camera is its
/// audio line's on the wire, which has no RTX.
#[tokio::test]
async fn a_processors_re_offer_keeps_the_rtx_of_the_line_it_names_its_own_way() {
    let (a, b) = answered_call(41).await;
    let camera = |s: &WebRtcAudioSession| {
        let v = s.video_out.as_ref().unwrap();
        v.resend.payload_type(v.pt.load(Ordering::Relaxed))
    };
    assert_eq!(camera(&b), Some(PT_RTX_OFFER));
    // Audio 1, camera 2 on the wire, as a processor numbers them.
    let map = MidMap {
        pairs: vec![
            ("1".into(), "0".into()),
            ("2".into(), VIDEO_MID.into()),
            ("3".into(), "3".into()),
        ],
    };
    let ours = b.local_sdp.lock().unwrap().0.clone();
    b.set_local_sdp(&map.to_wire(&ours));
    b.set_mid_map(map.clone());
    let reoffer = map.to_wire(&a.reoffer(Reoffer::Camera(true)).unwrap());
    let answer = b.answer_reoffer(&reoffer).unwrap();
    let line = section_with_mid(&answer, "2").unwrap();
    assert!(lines(line).contains(&"a=fmtp:99 apt=107"), "{line}");
    assert_eq!(camera(&b), Some(PT_RTX_OFFER));
}

/// A packet resent waits the round-trip time the peer's reports give
/// before a NACK sends it again, within 10-200 ms; without one, the
/// fixed gap.
#[test]
fn a_resent_packet_waits_the_reported_round_trip_within_bounds() {
    let health = super::super::call_health::Stream::default();
    assert_eq!(resend_gap(&health), super::super::rtx::RESEND_GAP);
    for (us, ms) in [
        (1, 10),
        (9_999, 10),
        (45_000, 45),
        (200_000, 200),
        (900_000, 200),
    ] {
        health.rtt_us.store(us, Ordering::Relaxed);
        assert_eq!(resend_gap(&health), Duration::from_millis(ms), "{us} us");
    }
}

/// The paced video loop's retransmission line: what NACKs asked for since
/// the last line, once; nothing while none asked.
#[test]
fn the_retransmission_log_counts_from_the_last_line() {
    const CAMERA: u32 = 0xF1DE;
    let r = super::super::rtx::Resender::new(CAMERA);
    r.set_payload_type(PT_H264_OFFER, Some(PT_RTX_OFFER));
    let mut logged = super::super::rtx::Counts::default();
    assert!(!log_resent(CAMERA, &r, &mut logged));
    // Asked for two never sent.
    r.ask(&[5, 6]);
    assert!(
        r.take(std::time::Instant::now(), super::super::rtx::RESEND_GAP)
            .is_empty()
    );
    assert!(log_resent(CAMERA, &r, &mut logged));
    assert_eq!((logged.asked, logged.missing), (2, 2));
    assert!(!log_resent(CAMERA, &r, &mut logged));
}

/// The formats an m-line lists.
fn formats(section: &str) -> Vec<&str> {
    lines(section)[0].split(' ').skip(3).collect()
}

/// `ours` (H.264 `from`, its RTX) moved to the peer's `pt` and `rtx`.
fn moved(ours: &str, from: u8, pt: u8, rtx: Option<u8>) -> String {
    retarget_video_section(
        ours,
        from,
        pt,
        "42C02A",
        "appsharing_3",
        "recvonly",
        "active",
        rtx,
    )
}

#[tokio::test]
async fn the_peers_h264_on_our_rtx_number_keeps_both_apart() {
    let la = local(35, true).await;
    let o = la.offer_sdp_with_video();
    // Sharing (102, RTX 98) and camera (107, RTX 99) lines, each moved
    // to a peer whose H.264 is our RTX's number.
    for (mid, from, ours) in [
        (SHARE_MID, PT_H264_SHARE_OFFER, PT_RTX_SHARE_OFFER),
        (VIDEO_MID, PT_H264_OFFER, PT_RTX_OFFER),
    ] {
        let line = section_with_mid(&o, mid).unwrap();
        let pt = ours.to_string();
        let with = moved(line, from, ours, Some(97));
        let got = lines(&with);
        assert_eq!(formats(&with), [pt.as_str(), "97"], "{with}");
        for want in [
            format!("a=rtpmap:{pt} H264/90000"),
            "a=rtpmap:97 rtx/90000".to_string(),
            format!("a=fmtp:97 apt={pt}"),
            format!("a=rtcp-fb:{pt} nack"),
        ] {
            assert!(got.contains(&want.as_str()), "{want} in {with}");
        }
        assert!(!with.contains(&format!("apt={from}")), "{with}");
        assert!(!got.contains(&format!("a=rtpmap:{pt} rtx/90000").as_str()));
        let without = moved(line, from, ours, None);
        let got = lines(&without);
        assert_eq!(formats(&without), [pt.as_str()], "{without}");
        assert!(got.contains(&format!("a=rtpmap:{pt} H264/90000").as_str()));
        assert!(
            !without.contains("rtx") && !without.contains("FID"),
            "{without}"
        );
        // Their RTX on our H.264's number: the two swap.
        let swapped = moved(line, from, 97, Some(from));
        let got = lines(&swapped);
        assert_eq!(formats(&swapped), ["97", from.to_string().as_str()]);
        assert!(got.contains(&"a=rtpmap:97 H264/90000"), "{swapped}");
        assert!(got.contains(&format!("a=fmtp:{from} apt=97").as_str()));
    }
}

/// Teams' sharing line as a peer may add it: H.264 at 98, `rtx` its
/// RTX (`m=video 9 RTP/SAVP 98 97`), bundled.
fn share_at_98(offer: &str, rtx: Option<u8>) -> String {
    let fmts = rtx.map_or("98".to_string(), |r| format!("98 {r}"));
    let mut s = format!(
        "m=video 9 RTP/SAVP {fmts}\r\nc=IN IP4 0.0.0.0\r\na=rtcp-mux\r\n\
         a=mid:appsharing_3\r\na=sendonly\r\na=setup:actpass\r\n\
         a=label:applicationsharing-video\r\na=x-ssrc-range:21026-21125\r\n\
         a=rtpmap:98 H264/90000\r\n\
         a=fmtp:98 packetization-mode=1;profile-level-id=42C02A\r\n\
         a=rtcp-fb:98 nack pli\r\n"
    );
    if let Some(r) = rtx {
        s.push_str(&format!(
            "a=rtcp-fb:98 nack\r\na=rtpmap:{r} rtx/90000\r\na=fmtp:{r} apt=98\r\n"
        ));
    }
    format!("{offer}{s}").replace("a=group:BUNDLE 0 1 3", "a=group:BUNDLE 0 1 3 appsharing_3")
}

#[tokio::test]
async fn a_sharing_line_teams_adds_at_98_is_answered_at_98() {
    for (seed, rtx) in [(36, Some(97)), (38, None)] {
        let (la, lb) = (local(seed, true).await, local(seed + 1, true).await);
        let full = la.offer_sdp_with_video();
        let offer_sdp = {
            let s = section_with_mid(&full, SHARE_MID).unwrap();
            full.replace(s, "")
                .replace("a=group:BUNDLE 0 1 2 3", "a=group:BUNDLE 0 1 3")
        };
        let parsed = WebRtcOffer::parse(&offer_sdp).unwrap();
        let answer_sdp = lb.answer_sdp_with(&parsed, true);
        let (_a, b) = call(la, lb, &offer_sdp, &answer_sdp).await;
        let reoffer = share_at_98(&offer_sdp, rtx);
        let sharing = WebRtcOffer::parse(&reoffer).unwrap().sharing.unwrap();
        assert_eq!((sharing.payload_type, sharing.rtx), (98, rtx));
        let answer = b.answer_reoffer(&reoffer).unwrap();
        let line = section_with_mid(&answer, "appsharing_3").unwrap();
        let got = lines(line);
        assert!(got.contains(&"a=rtpmap:98 H264/90000"), "{line}");
        match rtx {
            Some(_) => {
                assert_eq!(formats(line), ["98", "97"], "{line}");
                assert!(got.contains(&"a=rtpmap:97 rtx/90000"), "{line}");
                assert!(got.contains(&"a=fmtp:97 apt=98"), "{line}");
                assert!(!line.contains("apt=102"), "{line}");
            }
            None => {
                assert_eq!(formats(line), ["98"], "{line}");
                assert!(!line.contains("rtx") && !line.contains("FID"), "{line}");
            }
        }
    }
}

/// An RTX the m-line no longer lists isn't offered (Codex): Codex's case
/// word for word, `m=video 9 RTP/SAVP 107` with RTX 99's mappings left.
#[tokio::test]
async fn an_rtx_left_off_the_m_line_isnt_offered() {
    let left = "m=video 9 RTP/SAVP 107\r\na=mid:video_1\r\na=sendrecv\r\n\
        a=rtpmap:107 H264/90000\r\na=fmtp:107 packetization-mode=1;profile-level-id=42e01f\r\n\
        a=rtpmap:99 rtx/90000\r\na=fmtp:99 apt=107\r\n";
    assert_eq!(rtx_payload_type(left, 107), None);
    let listed = left.replace("RTP/SAVP 107\r\n", "RTP/SAVP 107 99\r\n");
    assert_eq!(rtx_payload_type(&listed, 107), Some(99));
    // Teams' offer with RTX dropped from its m-line only: none answered,
    // and a re-answer of our earlier section with RTX loses it.
    let dropped = TEAMS_OFFER.replace(" 107 99 ", " 107 ");
    let o = WebRtcOffer::parse(&dropped).unwrap();
    assert_eq!(o.video.as_ref().unwrap().rtx, None);
    let la = local(40, true).await;
    let line = section_with_mid(&la.answer_sdp_with(&o, true), "video_1")
        .unwrap()
        .to_string();
    assert_eq!(formats(&line), ["107"], "{line}");
    assert!(!line.contains("rtx") && !line.contains("FID"), "{line}");
    let first = la.answer_sdp_with(&WebRtcOffer::parse(TEAMS_OFFER).unwrap(), true);
    assert!(formats(section_with_mid(&first, "video_1").unwrap()).contains(&"99"));
    let re = reconcile_rtx(&first, &dropped);
    let line = section_with_mid(&re, "video_1").unwrap();
    assert_eq!(formats(line), ["107"], "{line}");
    assert!(!line.contains("rtx/90000"), "{line}");
}
