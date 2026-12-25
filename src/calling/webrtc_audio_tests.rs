// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Two WebRTC audio sessions calling each other over local UDP sockets
//! (ICE, DTLS-SRTP, Opus), and the receive and send loops driven packet by
//! packet. No device is opened: in test builds the session's microphone and
//! speaker are channels from [`devices`].

use super::*;
#[cfg(feature = "audio")]
use std::cell::RefCell;
#[cfg(feature = "audio")]
use std::collections::VecDeque;
use std::sync::mpsc as std_mpsc;

#[cfg(feature = "audio")]
type Mic = std_mpsc::Receiver<Vec<i16>>;
#[cfg(feature = "audio")]
type Speaker = std_mpsc::SyncSender<Vec<[i16; 2]>>;

#[cfg(feature = "audio")]
thread_local! {
    /// The microphones and speakers the next sessions started on this
    /// thread take, in order.
    static DEVICES: RefCell<VecDeque<(Mic, Speaker)>> = const { RefCell::new(VecDeque::new()) };
}

/// What a session started in a test takes in place of its devices: the
/// next channels a test queued, else none (silence, nothing played).
#[cfg(feature = "audio")]
#[allow(clippy::type_complexity)]
pub(super) fn devices() -> (
    (Option<audio::AudioCapture>, Option<Mic>),
    (Option<audio::AudioPlayback>, Option<Speaker>),
) {
    match DEVICES.with(|d| d.borrow_mut().pop_front()) {
        Some((mic, spk)) => ((None, Some(mic)), (None, Some(spk))),
        None => ((None, None), (None, None)),
    }
}

/// The test's ends of a session's microphone and speaker.
#[cfg(feature = "audio")]
pub(in crate::calling) struct Devices {
    pub(in crate::calling) mic: std_mpsc::Sender<Vec<i16>>,
    pub(in crate::calling) speaker: std_mpsc::Receiver<Vec<[i16; 2]>>,
}

/// Queues channels for the next session started on this thread.
#[cfg(feature = "audio")]
pub(in crate::calling) fn give_devices() -> Devices {
    let (mic, mic_rx) = std_mpsc::channel();
    let (spk_tx, speaker) = std_mpsc::sync_channel(512);
    DEVICES.with(|d| d.borrow_mut().push_back((mic_rx, spk_tx)));
    Devices { mic, speaker }
}

pub(in crate::calling) async fn local(n: u32, receive_video: bool) -> LocalAudio {
    let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let port = socket.local_addr().unwrap().port();
    LocalAudio {
        socket: Arc::new(socket),
        relay: None,
        relay_only: false,
        ufrag: format!("uf{n}"),
        pwd: format!("{n}").repeat(24),
        ssrc: 1000 * n,
        video_ssrc: 1000 * n + 1,
        share_ssrc: 1000 * n + 2,
        receive_video,
        camera_on: false,
        dtmf_pt: Some(PT_DTMF_DEFAULT),
        meeting: false,
        twcc_id: super::super::twcc::EXTENSION_ID,
        twcc: true,
        answered_pts: None,
        start_muted: false,
        start_held: false,
        start_no_audio: false,
        mute: None,
        candidates: vec![ice::IceCandidate {
            foundation: "1".into(),
            component: 1,
            transport: ice::Transport::Udp,
            priority: 2130706431,
            address: "127.0.0.1".into(),
            port,
            candidate_type: ice::CandidateType::Host,
            raddr: None,
            rport: None,
        }],
        identity: DtlsIdentity::generate().unwrap(),
    }
}

/// A 20 ms frame of a 440 Hz tone at the call rate.
#[cfg(feature = "audio")]
pub(in crate::calling) fn tone(n: usize) -> Vec<i16> {
    (0..super::super::audio_codec::FRAME)
        .map(|i| {
            let t = (n * super::super::audio_codec::FRAME + i) as f64 / 48_000.0;
            (8000.0 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()) as i16
        })
        .collect()
}

#[cfg(feature = "audio")]
pub(in crate::calling) fn rms(frame: &[[i16; 2]]) -> f64 {
    if frame.is_empty() {
        return 0.0;
    }
    let sum: f64 = frame
        .iter()
        .map(|s| f64::from(s[0]) * f64::from(s[0]))
        .sum();
    (sum / frame.len() as f64).sqrt()
}

/// Feeds `mic` a tone for up to five seconds until `speaker` plays one
/// louder than `level`.
#[cfg(feature = "audio")]
pub(in crate::calling) async fn hear_tone(
    mic: &std_mpsc::Sender<Vec<i16>>,
    speaker: &std_mpsc::Receiver<Vec<[i16; 2]>>,
) -> f64 {
    for n in 0..250 {
        mic.send(tone(n)).unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
        while let Ok(f) = speaker.try_recv() {
            let level = rms(&f);
            if level > 1000.0 {
                return level;
            }
        }
    }
    panic!("the tone never played");
}

/// Two sessions in a call: A offered, B answered.
pub(in crate::calling) async fn call(
    la: LocalAudio,
    lb: LocalAudio,
    offer_sdp: &str,
    answer_sdp: &str,
) -> (WebRtcAudioSession, WebRtcAudioSession) {
    let offer = WebRtcOffer::parse(offer_sdp).unwrap();
    let answer = WebRtcOffer::parse(answer_sdp).unwrap();
    let (a, b) = tokio::time::timeout(Duration::from_secs(30), async {
        tokio::join!(
            WebRtcAudioSession::start_as_offerer(la, answer),
            WebRtcAudioSession::start(lb, offer)
        )
    })
    .await
    .expect("the call connects in time");
    let (a, b) = (a.unwrap(), b.unwrap());
    a.set_local_sdp(offer_sdp);
    b.set_local_sdp(answer_sdp);
    (a, b)
}

/// When only our relay reaches the peer, ICE's path runs from our relay
/// candidate and the call's media goes through the TURN allocation both
/// ways: the peer's checks and DTLS come through the relay (with a
/// permission for its address), ours go back through it (on a channel once
/// bound), and the allocation is released when the call ends.
#[cfg(feature = "audio")]
#[tokio::test]
async fn a_call_runs_through_our_relay_when_only_it_reaches_the_peer() {
    use super::super::turn::loopback::{self, LoopbackTurn};
    let relay = LoopbackTurn::start();
    let client = super::super::turn::allocate_at(&relay.udp(), loopback::USER, loopback::pass())
        .await
        .unwrap();
    let (da, db) = (give_devices(), give_devices());
    let (mut la, lb) = (local(31, false).await, local(32, false).await);
    // A offers only its relay candidate.
    la.candidates = vec![super::super::relays::relay_candidate(&client).unwrap()];
    la.relay = Some(client);
    let offer_sdp = la.offer_sdp();
    assert!(offer_sdp.contains(" typ relay raddr "), "{offer_sdp}");
    let answer_sdp = lb.answer_sdp(&WebRtcOffer::parse(&offer_sdp).unwrap());
    // B's answer names an address nothing answers on: A can't reach B
    // straight, only B's checks to A's relay address tell A where B is.
    let sink = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let (b_port, sink_port) = (
        lb.socket.local_addr().unwrap().port(),
        sink.local_addr().unwrap().port(),
    );
    let answer_sdp = answer_sdp
        .replace(
            &format!("m=audio {b_port} "),
            &format!("m=audio {sink_port} "),
        )
        .replace(
            &format!(" {b_port} typ host"),
            &format!(" {sink_port} typ host"),
        );
    assert!(
        answer_sdp.contains(&format!(" {sink_port} typ host")),
        "{answer_sdp}"
    );
    let (a, b) = call(la, lb, &offer_sdp, &answer_sdp).await;

    // A's tone plays at B and B's at A, every packet through the relay.
    hear_tone(&da.mic, &db.speaker).await;
    hear_tone(&db.mic, &da.speaker).await;
    let counts = relay.counts();
    assert!(counts.to_peers > 5 && counts.to_client > 5, "{counts:?}");
    assert_eq!(counts.bad_signatures, 0);
    // A permission for B's address, and a channel for its media.
    assert!(
        counts.permissions >= 1 && counts.bindings >= 1,
        "{counts:?}"
    );
    assert!(b.stats().await.packets_received > 0);

    drop((a, b));
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while relay.allocations() > 0 {
        assert!(std::time::Instant::now() < deadline, "not released");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(relay.counts().refreshes.last(), Some(&0));
}

/// Under Teams' relay ICE transport policy (the test-harness switch), a
/// call offers only its relay candidate, checks only through the relay and
/// carries its media through it, though a direct path would work: the
/// peer's real address is in its answer.
#[cfg(feature = "audio")]
#[tokio::test]
async fn under_the_relay_policy_a_call_goes_through_the_relay_though_a_direct_path_works() {
    use super::super::turn::loopback::{self, LoopbackTurn};
    let relay = LoopbackTurn::start();
    let client = super::super::turn::allocate_at(&relay.udp(), loopback::USER, loopback::pass())
        .await
        .unwrap();
    let relayed = client.relay_addr().unwrap();
    let (da, db) = (give_devices(), give_devices());
    let (mut la, lb) = (local(41, false).await, local(42, false).await);
    la.candidates = super::super::relays::offered(
        la.candidates[0].clone(),
        None,
        super::super::relays::relay_candidate(&client),
        super::super::relays::IcePolicy::Relay,
    );
    la.relay = Some(client);
    la.relay_only = true;
    let offer_sdp = la.offer_sdp();
    assert_eq!(offer_sdp.matches("a=candidate:").count(), 1, "{offer_sdp}");
    assert!(offer_sdp.contains(" typ relay "), "{offer_sdp}");
    let answer_sdp = lb.answer_sdp(&WebRtcOffer::parse(&offer_sdp).unwrap());
    // B's own (reachable) address is in its answer.
    let b_addr = lb.socket.local_addr().unwrap();
    assert!(answer_sdp.contains(&format!(" {} typ host", b_addr.port())));
    let (a, b) = call(la, lb, &offer_sdp, &answer_sdp).await;

    hear_tone(&da.mic, &db.speaker).await;
    hear_tone(&db.mic, &da.speaker).await;
    // A's path is through its relay; B's is to A's relayed address.
    let ra = a.route().await.unwrap();
    assert!(ra.relayed, "{ra}");
    assert_eq!(b.route().await, Some(Route::direct(relayed)));
    let counts = relay.counts();
    assert!(counts.to_peers > 5 && counts.to_client > 5, "{counts:?}");
    drop((a, b));
}

// Opus and the substituted devices exist only with the audio feature.
#[cfg(feature = "audio")]
#[tokio::test]
async fn an_audio_call_connects_and_carries_opus_both_ways() {
    let (da, db) = (give_devices(), give_devices());
    let (la, lb) = (local(1, false).await, local(2, false).await);
    let offer_sdp = la.offer_sdp();
    let answer_sdp = lb.answer_sdp(&WebRtcOffer::parse(&offer_sdp).unwrap());
    // Opus, as the offer put it first (with audio built in).
    assert!(answer_sdp.contains("opus/48000/2"), "{answer_sdp}");
    let (a, b) = call(la, lb, &offer_sdp, &answer_sdp).await;

    // A's tone plays at B, and B's at A.
    hear_tone(&da.mic, &db.speaker).await;
    hear_tone(&db.mic, &da.speaker).await;
    let (sa, sb) = (a.stats().await, b.stats().await);
    assert!(sa.packets_sent > 0 && sb.packets_sent > 0);
    assert!(sa.packets_received > 0 && sb.packets_received > 0);
    assert!(sa.audio_bytes_sent > 0);
    assert!(sb.audio_samples_received > 0);
    // (A packet sent while B's DTLS keys were still being set can't be
    // decrypted; on a slow machine a few are. The rest are.)
    assert!(
        sb.packets_undecryptable < sb.packets_received,
        "{} of {}",
        sb.packets_undecryptable,
        sb.packets_received
    );
    assert_eq!(
        a.network_strength(),
        super::super::network_quality::Strength::Good
    );

    // Both sides' DTLS sessions give the same verification numbers, shown
    // only once the call is end-to-end encrypted.
    assert!(a.e2ee_numbers().is_empty());
    a.set_e2ee(true);
    b.set_e2ee(true);
    assert!(a.is_e2ee());
    assert_eq!(a.e2ee_numbers().len(), 5);
    assert_eq!(a.e2ee_numbers(), b.e2ee_numbers());

    // Muted: A sends silence, which plays quiet at B.
    a.set_muted(true);
    assert!(a.is_muted());
    for n in 0..15 {
        da.mic.send(tone(n)).unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    while db.speaker.try_recv().is_ok() {}
    for n in 0..10 {
        da.mic.send(tone(n)).unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let quiet: Vec<f64> = db.speaker.try_iter().map(|f| rms(&f)).collect();
    assert!(!quiet.is_empty());
    assert!(quiet.iter().all(|&l| l < 500.0), "{quiet:?}");
    a.set_muted(false);

    // Held at B: nothing of A plays there, then it plays again.
    b.set_held(true);
    assert!(b.is_held());
    tokio::time::sleep(Duration::from_millis(60)).await;
    while db.speaker.try_recv().is_ok() {}
    for n in 0..10 {
        da.mic.send(tone(n)).unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(db.speaker.try_recv().is_err(), "a held call played audio");
    b.set_held(false);
    hear_tone(&da.mic, &db.speaker).await;

    // Dial-pad tones were negotiated (telephone-event/48000 with Opus).
    assert!(a.can_dtmf());
    a.send_dtmf('7').unwrap();
    a.send_dtmf('#').unwrap();
    assert!(format!("{}", a.send_dtmf('x').unwrap_err()).contains("Not a dial-pad key"));
    // The tones go out and the call carries on.
    let before = b.stats().await.packets_received;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(b.stats().await.packets_received > before + 10);
}

/// A call asked to start muted sends silence from its very first frame
/// (the caller's own set_muted comes only once the session is up), and one
/// asked to start held plays nothing from the start.
#[cfg(feature = "audio")]
#[tokio::test]
async fn a_call_started_muted_or_held_is_so_from_the_first_frame() {
    // Started muted: from the first frame B hears only silence from A,
    // even of a tone waiting in A's microphone before the call connected.
    let (da, db) = (give_devices(), give_devices());
    let (mut la, lb) = (local(11, false).await, local(12, false).await);
    la.start_muted = true;
    let offer_sdp = la.offer_sdp();
    let answer_sdp = lb.answer_sdp(&WebRtcOffer::parse(&offer_sdp).unwrap());
    for n in 0..5 {
        da.mic.send(tone(n)).unwrap();
    }
    let (a, _b) = call(la, lb, &offer_sdp, &answer_sdp).await;
    assert!(a.is_muted() && !a.is_held());
    for n in 0..25 {
        da.mic.send(tone(n)).unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let levels: Vec<f64> = db.speaker.try_iter().map(|f| rms(&f)).collect();
    assert!(levels.iter().all(|&l| l < 500.0), "{levels:?}");
    // Unmuted: A's tone plays at B.
    a.set_muted(false);
    hear_tone(&da.mic, &db.speaker).await;
    drop(a);

    // Started held: C sends nothing from the start, so D never hears C's
    // tone, until C is taken off hold.
    let (dc, dd) = (give_devices(), give_devices());
    let (mut lc, ld) = (local(13, false).await, local(14, false).await);
    lc.start_held = true;
    let offer_sdp = lc.offer_sdp();
    let answer_sdp = ld.answer_sdp(&WebRtcOffer::parse(&offer_sdp).unwrap());
    for n in 0..5 {
        dc.mic.send(tone(n)).unwrap();
    }
    let (c, _d) = call(lc, ld, &offer_sdp, &answer_sdp).await;
    assert!(c.is_held() && !c.is_muted());
    for n in 0..25 {
        dc.mic.send(tone(n)).unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let levels: Vec<f64> = dd.speaker.try_iter().map(|f| rms(&f)).collect();
    assert!(levels.iter().all(|&l| l < 500.0), "{levels:?}");
    c.set_held(false);
    hear_tone(&dc.mic, &dd.speaker).await;
}

/// A call without audio stays without audio after a hold: resuming the hold
/// (a call waiting, a breakout room) leaves it so, unmuted or not. Only
/// turning the audio on brings both ways back.
#[cfg(feature = "audio")]
#[tokio::test]
async fn a_call_without_audio_stays_without_audio_after_a_hold() {
    let (da, db) = (give_devices(), give_devices());
    let (la, lb) = (local(21, false).await, local(22, false).await);
    let offer_sdp = la.offer_sdp();
    let answer_sdp = lb.answer_sdp(&WebRtcOffer::parse(&offer_sdp).unwrap());
    let (a, _b) = call(la, lb, &offer_sdp, &answer_sdp).await;
    hear_tone(&da.mic, &db.speaker).await;
    hear_tone(&db.mic, &da.speaker).await;

    // A without audio (not muted), then held and resumed.
    a.set_no_audio(true);
    a.set_held(true);
    a.set_held(false);
    assert!(a.is_no_audio() && !a.is_held() && !a.is_muted());
    tokio::time::sleep(Duration::from_millis(60)).await;
    while db.speaker.try_recv().is_ok() {}
    while da.speaker.try_recv().is_ok() {}
    for n in 0..25 {
        da.mic.send(tone(n)).unwrap();
        db.mic.send(tone(n)).unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // B gets only quiet from A, and nothing of B plays at A.
    let at_b: Vec<f64> = db.speaker.try_iter().map(|f| rms(&f)).collect();
    assert!(at_b.iter().all(|&l| l < 500.0), "{at_b:?}");
    assert!(
        da.speaker.try_recv().is_err(),
        "a call without audio played"
    );

    // The audio turned on: both ways again.
    a.set_no_audio(false);
    assert!(!a.is_no_audio());
    hear_tone(&da.mic, &db.speaker).await;
    hear_tone(&db.mic, &da.speaker).await;
}

/// A call joined without audio is so from its first frame (even of a tone
/// waiting in its microphone), not held, and a resume leaves it so.
#[cfg(feature = "audio")]
#[tokio::test]
async fn a_call_started_without_audio_is_so_from_the_first_frame() {
    let (dc, dd) = (give_devices(), give_devices());
    let (mut lc, ld) = (local(23, false).await, local(24, false).await);
    lc.start_no_audio = true;
    let offer_sdp = lc.offer_sdp();
    let answer_sdp = ld.answer_sdp(&WebRtcOffer::parse(&offer_sdp).unwrap());
    for n in 0..5 {
        dc.mic.send(tone(n)).unwrap();
    }
    let (c, _d) = call(lc, ld, &offer_sdp, &answer_sdp).await;
    assert!(c.is_no_audio() && !c.is_held() && !c.is_muted());
    c.set_held(false);
    for n in 0..25 {
        dc.mic.send(tone(n)).unwrap();
        dd.mic.send(tone(n)).unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let at_d: Vec<f64> = dd.speaker.try_iter().map(|f| rms(&f)).collect();
    assert!(at_d.iter().all(|&l| l < 500.0), "{at_d:?}");
    assert!(
        dc.speaker.try_recv().is_err(),
        "a call without audio played"
    );
    c.set_no_audio(false);
    hear_tone(&dc.mic, &dd.speaker).await;
    hear_tone(&dd.mic, &dc.speaker).await;
}

#[tokio::test]
async fn an_audio_only_call_refuses_video_changes_and_answers_reoffers() {
    let (la, lb) = (local(3, false).await, local(4, false).await);
    let offer_sdp = la.offer_sdp();
    let answer_sdp = lb.answer_sdp(&WebRtcOffer::parse(&offer_sdp).unwrap());
    let (mut a, b) = call(la, lb, &offer_sdp, &answer_sdp).await;

    assert!(!a.can_send_video());
    assert!(!a.can_share());
    assert!(!a.camera_on() && !a.is_sharing() && !a.share_ended());
    assert!(!a.camera_negotiated());
    assert_eq!(a.negotiated_after(Reoffer::Camera(true)), (true, false));
    assert_eq!(a.negotiated_after(Reoffer::Share(true)), (false, true));
    assert_eq!(a.negotiated_after(Reoffer::Unmixed(true)), (false, false));
    // Without the video feature every re-offer is refused alike.
    #[cfg(not(feature = "video"))]
    assert_eq!(
        format!("{}", a.reoffer(Reoffer::Camera(true)).unwrap_err()),
        "OST was built without video"
    );
    #[cfg(feature = "video")]
    {
        let err = |r: Result<String>| format!("{}", r.unwrap_err());
        assert_eq!(
            err(a.reoffer(Reoffer::Camera(true))),
            "This call has no video"
        );
        assert_eq!(
            err(a.reoffer(Reoffer::Share(true))),
            "This call has no screen-sharing line"
        );
        assert_eq!(
            err(a.reoffer(Reoffer::Unmixed(true))),
            "Only meetings send each speaker's own audio"
        );
        assert!(!a.reoffer_pending());
        assert!(a.take_reoffer_answer("v=0\r\n").is_err());
        // Turning a camera off that isn't on is fine; on needs video.
        a.set_camera(false, None).unwrap();
        assert!(format!("{}", a.set_camera(true, None).unwrap_err()).contains("no video"));
    }
    a.stop_share();
    assert_eq!(a.camera_device(), None);

    // No meeting, no data channel: nothing to show or send on one.
    assert!(!a.is_meeting());
    assert!(!a.unmixed());
    assert!(a.show_videos(&[(1, 2)]).is_empty());
    a.show_share(Some(3));
    a.control_video(5, "max-fs=3600");
    assert!(!a.send_real_time_text("hi"));
    assert!(!a.send_sign_language(true, 500));
    assert_eq!(a.data_source_id(), None);

    // B answers A's hold (sendonly) and resume, mirroring its own answer.
    let hold = offer_sdp
        .replace("a=sendrecv", "a=sendonly")
        .replace(" 2 IN IP4", " 3 IN IP4");
    let answer = b.answer_reoffer(&hold).unwrap();
    assert!(b.is_held_by_peer());
    assert!(answer.contains("a=recvonly"), "{answer}");
    assert!(answer.contains("a=setup:active"), "{answer}");
    let answer = b.answer_reoffer(&offer_sdp).unwrap();
    assert!(!b.is_held_by_peer());
    assert!(answer.contains("a=sendrecv"), "{answer}");
    b.set_held_by_peer(true);
    assert!(b.is_held_by_peer());

    // The content type of the call's offers: ours follow the last one.
    assert_eq!(
        a.offer_content_type(),
        super::super::signaling::OFFER_CONTENT_TYPE
    );
    a.set_offer_content_type("  ");
    assert_eq!(
        a.offer_content_type(),
        super::super::signaling::OFFER_CONTENT_TYPE
    );
    a.set_offer_content_type(" application/sdp-ngc-0.5 ");
    assert_eq!(a.offer_content_type(), "application/sdp-ngc-0.5");

    // A processor's mids, once known, name our lines on the wire.
    assert_eq!(a.wire_mid("0"), "0");
    a.set_mid_map(MidMap {
        pairs: vec![("1".into(), "0".into())],
    });
    assert_eq!(a.wire_mid("0"), "1");
    assert_eq!(a.wire_mid("7"), "7");

    // Superseded: dropping it leaves the call's shared state alone.
    a.supersede();
    drop(a);
}

#[tokio::test]
async fn reanswers_need_an_earlier_answer() {
    let (la, lb) = (local(5, false).await, local(6, false).await);
    let offer_sdp = la.offer_sdp();
    let answer_sdp = lb.answer_sdp(&WebRtcOffer::parse(&offer_sdp).unwrap());
    let offer = WebRtcOffer::parse(&offer_sdp).unwrap();
    let answer = WebRtcOffer::parse(&answer_sdp).unwrap();
    let (a, b) = tokio::join!(
        WebRtcAudioSession::start_as_offerer(la, answer),
        WebRtcAudioSession::start(lb, offer)
    );
    let (a, _b) = (a.unwrap(), b.unwrap());
    let err = a.answer_reoffer(&offer_sdp).unwrap_err();
    assert_eq!(format!("{err}"), "No earlier SDP to answer with");
}

/// `sdp` re-offered with a data line (mid 9, SCTP, source `ssrc`), in the
/// BUNDLE group or not, as Teams desktop asks for one in a 1:1 call.
fn with_data_offer(sdp: &str, bundled: bool, ssrc: u32) -> String {
    let group = sdp
        .lines()
        .find(|l| l.starts_with("a=group:BUNDLE"))
        .unwrap();
    let grouped = if bundled {
        format!("{group} 9")
    } else {
        group.to_string()
    };
    sdp.replace(group, &grouped)
        .replace(" 2 IN IP4", " 3 IN IP4")
        + &format!(
            "m=x-data 9 RTP/SAVP 127\r\na=mid:9\r\na=label:data\r\n\
             a=x-data-protocol: rtp sctp\r\na=x-ssrc-range:{ssrc}-{ssrc}\r\n"
        )
}

#[tokio::test]
async fn a_one_to_one_call_takes_its_data_line_in_its_dtls_session() {
    let (la, lb) = (local(9, false).await, local(10, false).await);
    let offer_sdp = la.offer_sdp();
    let answer_sdp = lb.answer_sdp(&WebRtcOffer::parse(&offer_sdp).unwrap());
    let (a, b) = call(la, lb, &offer_sdp, &answer_sdp).await;
    // No channel yet: nothing to send real-time text on.
    assert!(!b.send_real_time_text("hi"));

    // Outside BUNDLE it's turned down.
    let unbundled = b
        .answer_reoffer(&with_data_offer(&offer_sdp, false, 4000))
        .unwrap();
    assert!(unbundled.contains("m=x-data 0 "), "{unbundled}");
    assert!(!b.send_real_time_text("hi"));

    // Bundled: each side answers with its own data line and opens the
    // channel in the call's DTLS session.
    let b_answer = b
        .answer_reoffer(&with_data_offer(&offer_sdp, true, 4000))
        .unwrap();
    assert!(b_answer.contains("a=x-data-protocol:sctp"), "{b_answer}");
    assert!(
        b_answer.contains("a=x-ssrc-range:10001-10001"),
        "{b_answer}"
    );
    assert!(b_answer.contains("a=setup:active"), "{b_answer}");
    let a_answer = a
        .answer_reoffer(&with_data_offer(&answer_sdp, true, 10001))
        .unwrap();
    assert!(a_answer.contains("a=setup:passive"), "{a_answer}");
    assert!(a_answer.contains("a=x-ssrc-range:9001-9001"), "{a_answer}");
    assert!(b.send_real_time_text("hi"));
    assert!(a.send_real_time_text("hello"));
    // Without audio, the data line isn't held: its words and give / take
    // control go on. A hold holds it.
    a.set_no_audio(true);
    assert_eq!(a.data_held(), Some(false));
    a.set_held(true);
    assert_eq!(a.data_held(), Some(true));
    a.set_no_audio(false);
    // Held and resumed with the channel open.
    a.set_held(false);
    assert_eq!(a.data_held(), Some(false));
    // Asked again: answered the same, without a second channel.
    let again = b
        .answer_reoffer(&with_data_offer(&offer_sdp, true, 4000))
        .unwrap();
    assert!(again.contains("a=x-ssrc-range:10001-10001"), "{again}");
    // A 1:1 channel has no data source of ours to name.
    assert_eq!(b.data_source_id(), None);
}

/// A 1:1 offer whose transport-wide extension has a two-byte id (17) is
/// answered without it: we write only one-byte extensions (ids 1 to 14),
/// so id 17 would go out as 1 and the peer could give no feedback. An id
/// in the one-byte range is taken.
#[cfg(feature = "video")]
#[tokio::test]
async fn an_offer_with_a_two_byte_twcc_id_is_answered_without_it() {
    use super::super::twcc::{EXTENSION_ID, EXTENSION_URI};
    let offerer = local(61, true).await;
    let ours = offerer.offer_sdp_with_video();
    let mine = format!("a=extmap:{EXTENSION_ID} {EXTENSION_URI}");
    assert!(ours.contains(&mine));
    for (id, taken) in [(17u8, false), (9, true)] {
        let offer = ours.replace(&mine, &format!("a=extmap:{id} {EXTENSION_URI}"));
        let parsed = WebRtcOffer::parse(&offer).unwrap();
        assert_eq!(parsed.twcc_id, Some(id));
        let mut answerer = local(62, true).await;
        answerer.take_offered_twcc(&parsed);
        assert_eq!(answerer.twcc, taken, "id {id}");
        let answer = answerer.answer_sdp_with(&parsed, true);
        assert_eq!(answer.contains(EXTENSION_URI), taken, "id {id}: {answer}");
        if taken {
            assert!(answer.contains(&format!("a=extmap:{id} {EXTENSION_URI}")));
        }
    }
}

/// Each call's video senders go by that call's own send-side estimate
/// (`RtpOut::bwe`, as `set_camera` and `start_share` pass it), never the
/// process-wide one another call (a held one, still sending its silence)
/// last wrote: two 1:1 calls at once, one with transport-wide congestion
/// control (its camera and share line share its estimate) and one without
/// (none, so no cap).
#[cfg(feature = "video")]
#[tokio::test]
async fn each_calls_senders_go_by_that_calls_own_estimate() {
    // What a sender goes by: its own call's send side (RtpOut::bwe).
    let sender_estimate = |bwe: Option<&super::super::send_bwe::Shared>| {
        bwe.map_or(0, |b| b.lock().unwrap_or_else(|e| e.into_inner()).bps())
    };
    let (la1, lb1) = (local(71, true).await, local(72, true).await);
    let offer1 = la1.offer_sdp_with_video();
    let answer1 = lb1.answer_sdp_with(&WebRtcOffer::parse(&offer1).unwrap(), true);
    let (a1, _b1) = call(la1, lb1, &offer1, &answer1).await;
    let (mut la2, mut lb2) = (local(73, true).await, local(74, true).await);
    let offer2 = la2.offer_sdp_with_video();
    lb2.twcc = false;
    let answer2 = lb2.answer_sdp_with(&WebRtcOffer::parse(&offer2).unwrap(), true);
    la2.take_answered_twcc(&WebRtcOffer::parse(&answer2).unwrap());
    let (a2, _b2) = call(la2, lb2, &offer2, &answer2).await;
    let camera1 = a1.video_out.as_ref().unwrap().bwe.as_ref();
    let camera2 = a2.video_out.as_ref().unwrap().bwe.as_ref();
    // Call 1's senders have its own (its start), call 2's none, whatever
    // the process-wide value says (call 1 set it; other tests move it).
    assert_eq!(sender_estimate(camera1), 600_000);
    assert_eq!(sender_estimate(camera2), 0);
    #[cfg(feature = "screencast")]
    {
        let share1 = a1.share_out.as_ref().unwrap().0.bwe.as_ref();
        assert_eq!(sender_estimate(share1), 600_000);
    }
}

/// A 1:1 call whose answer dropped transport-wide congestion control keeps
/// its offer without it (`offer_to_keep`, as `start_tagged` caches it), so a
/// later re-offer without it is answered without it too; one that kept it
/// still answers with it.
#[cfg(feature = "video")]
#[tokio::test]
async fn a_call_answered_without_twcc_re_answers_without_it() {
    use super::super::twcc::EXTENSION_URI;
    for answered_twcc in [false, true] {
        let (mut la, mut lb) = (local(51, true).await, local(52, true).await);
        let offer_sdp = la.offer_sdp_with_video();
        assert!(offer_sdp.contains(EXTENSION_URI));
        lb.twcc = answered_twcc;
        let answer_sdp = lb.answer_sdp_with(&WebRtcOffer::parse(&offer_sdp).unwrap(), true);
        la.take_answered_twcc(&WebRtcOffer::parse(&answer_sdp).unwrap());
        assert_eq!(la.twcc, answered_twcc);
        let kept = offer_to_keep(&offer_sdp, la.twcc);
        let (a, b) = call(la, lb, &offer_sdp, &answer_sdp).await;
        a.set_local_sdp(&kept);
        // The callee turns its camera on: a re-offer from its own answer.
        let reoffer = b.reoffer(Reoffer::Camera(true)).unwrap();
        assert_eq!(reoffer.contains(EXTENSION_URI), answered_twcc);
        let reanswer = a.answer_reoffer(&reoffer).unwrap();
        assert_eq!(
            reanswer.contains(EXTENSION_URI),
            answered_twcc,
            "{reanswer}"
        );
        assert_eq!(
            reanswer.contains("transport-cc"),
            answered_twcc,
            "{reanswer}"
        );
    }
}

/// The 1:1 floor through a call's own set-up: every sender in a call has
/// a control (`set_camera` and `start_share` pass it), so the floor has to
/// come from the call, not from whether there is one. In a 1:1 call the
/// camera and the shared screen keep their own rate while the estimate is
/// at its start (608 kbit/s, which would cap them at 462); a meeting's
/// senders follow the estimate from the start.
#[cfg(feature = "video")]
#[tokio::test]
async fn a_one_to_one_calls_senders_keep_their_rate_while_the_estimate_is_at_its_start() {
    use super::super::webrtc_video::{EstimateCap, SendControl};
    let (la, lb) = (local(41, true).await, local(42, true).await);
    let offer_sdp = la.offer_sdp_with_video();
    let parsed = WebRtcOffer::parse(&offer_sdp).unwrap();
    let answer_sdp = lb.answer_sdp_with(&parsed, true);
    let (a, b) = call(la, lb, &offer_sdp, &answer_sdp).await;
    for session in [&a, &b] {
        for control in [&session.send_control, &session.share_control] {
            let mut cap = EstimateCap::for_sender(Some(control));
            assert_eq!(cap.apply(600, 608_000), 600, "the camera's rate");
            assert_eq!(cap.apply(1500, 608_000), 1500, "a share's rate");
        }
    }
    let mut meeting = EstimateCap::for_sender(Some(&SendControl::for_call(true, false)));
    assert_eq!(meeting.apply(600, 608_000), 462);
}

#[cfg(feature = "video")]
#[tokio::test]
async fn a_video_call_negotiates_camera_and_share_changes_by_reoffer() {
    let (la, lb) = (local(7, true).await, local(8, true).await);
    let offer_sdp = la.offer_sdp_with_video();
    let parsed = WebRtcOffer::parse(&offer_sdp).unwrap();
    assert!(parsed.video.is_some() && parsed.sharing.is_some());
    let answer_sdp = lb.answer_sdp_with(&parsed, true);
    let (a, b) = call(la, lb, &offer_sdp, &answer_sdp).await;
    assert!(a.can_send_video() && b.can_send_video());
    #[cfg(feature = "screencast")]
    assert!(a.can_share());

    // Camera on: A re-offers, B answers receiving it, A takes the answer.
    let reoffer = a.reoffer(Reoffer::Camera(true)).unwrap();
    assert!(a.reoffer_pending());
    assert!(format!("{}", a.reoffer(Reoffer::Share(true)).unwrap_err()).contains("still waiting"));
    let answer = b.answer_reoffer(&reoffer).unwrap();
    assert_eq!(
        a.take_reoffer_answer(&answer).unwrap(),
        (Reoffer::Camera(true), true)
    );
    assert!(a.camera_negotiated());
    assert!(!a.reoffer_pending());

    // Sharing on, refused: the answer turns the line down; nothing changes.
    let reoffer = a.reoffer(Reoffer::Share(true)).unwrap();
    let refused = b
        .answer_reoffer(&reoffer)
        .unwrap()
        .replace("a=recvonly", "a=inactive");
    assert_eq!(
        a.take_reoffer_answer(&refused).unwrap(),
        (Reoffer::Share(true), false)
    );
    assert_eq!(a.negotiated_after(Reoffer::Camera(true)), (true, false));
    // Cancelled: no answer is expected any more.
    a.reoffer(Reoffer::Camera(false)).unwrap();
    a.cancel_reoffer();
    assert!(!a.reoffer_pending());
}

/// `answer` with its screen-sharing line turned down (inactive).
#[cfg(feature = "video")]
fn without_share(answer: &str) -> String {
    answer
        .split_inclusive("m=")
        .map(|part| {
            if part.contains("a=label:applicationsharing-video") {
                part.replace("a=sendrecv", "a=inactive")
                    .replace("a=recvonly", "a=inactive")
                    .replace("a=sendonly", "a=inactive")
            } else {
                part.to_string()
            }
        })
        .collect()
}

#[cfg(feature = "video")]
#[tokio::test]
async fn an_answer_taking_the_camera_sets_the_peers_level_again() {
    let (la, lb) = (local(11, true).await, local(12, true).await);
    let offer_sdp = la.offer_sdp_with_video();
    let answer_sdp = lb.answer_sdp_with(&WebRtcOffer::parse(&offer_sdp).unwrap(), true);
    let (a, b) = call(la, lb, &offer_sdp, &answer_sdp).await;
    // Level 3.1: 720p30 fits, no ceiling.
    assert_eq!(a.send_control.get(), None);

    // Camera on, answered at Baseline 3.0: 1620 macroblocks at 25 fps
    // from now on, not the 720p the first answer allowed.
    let reoffer = a.reoffer(Reoffer::Camera(true)).unwrap();
    let answer = b.answer_reoffer(&reoffer).unwrap();
    assert!(answer.contains("profile-level-id=42e01f"), "{answer}");
    let lower = answer.replace("profile-level-id=42e01f", "profile-level-id=42e01e");
    assert_eq!(
        a.take_reoffer_answer(&lower).unwrap(),
        (Reoffer::Camera(true), true)
    );
    let got = a.send_control.get().expect("held to the peer's level");
    assert_eq!((got.max_fs, got.max_fps), (1620, 25));

    // An answer that doesn't take the camera leaves it as it was.
    let reoffer = a.reoffer(Reoffer::Camera(true)).unwrap();
    let refused = b
        .answer_reoffer(&reoffer)
        .unwrap()
        .replace("a=recvonly", "a=inactive")
        .replace("a=sendrecv", "a=inactive");
    assert_eq!(
        a.take_reoffer_answer(&refused).unwrap(),
        (Reoffer::Camera(true), false)
    );
    assert_eq!(a.send_control.get().map(|l| l.max_fs), Some(1620));

    // Answered at 3.1 again: the ceiling is lifted.
    let reoffer = a.reoffer(Reoffer::Camera(true)).unwrap();
    let answer = b.answer_reoffer(&reoffer).unwrap();
    a.take_reoffer_answer(&answer).unwrap();
    assert_eq!(a.send_control.get(), None);

    // Our screen refused, while the same answer's camera line is at 3.0:
    // the camera is held to it all the same.
    let reoffer = a.reoffer(Reoffer::Share(true)).unwrap();
    let answer = b.answer_reoffer(&reoffer).unwrap();
    let refused =
        without_share(&answer).replace("profile-level-id=42e01f", "profile-level-id=42e01e");
    assert_eq!(
        a.take_reoffer_answer(&refused).unwrap(),
        (Reoffer::Share(true), false)
    );
    assert_eq!(a.send_control.get().map(|l| l.max_fs), Some(1620));

    // Answered at 3.1 again: the ceiling is lifted.
    let reoffer = a.reoffer(Reoffer::Camera(true)).unwrap();
    let answer = b.answer_reoffer(&reoffer).unwrap();
    a.take_reoffer_answer(&answer).unwrap();
    assert_eq!(a.send_control.get(), None);

    // The other side's re-offer at 3.0, receiving B's camera: B is held to
    // it too.
    assert_eq!(b.send_control.get(), None);
    let reoffer = a.reoffer(Reoffer::Camera(true)).unwrap();
    let lower = reoffer.replace("profile-level-id=42e01f", "profile-level-id=42e01e");
    b.answer_reoffer(&lower).unwrap();
    let got = b.send_control.get().expect("held to the offer's level");
    assert_eq!((got.max_fs, got.max_fps), (1620, 25));
    a.cancel_reoffer();
}

/// Teams desktop's 1:1 offer says max-fps=1500 (15 fps); about 2 s after
/// our camera starts it re-offers max-fps=3000 (26334, 2026-12-19). The
/// re-offer lifts the 15 fps the first offer set, or every such call
/// would stay at 15.
#[cfg(feature = "video")]
#[tokio::test]
async fn a_re_offer_raising_max_fps_lifts_the_frame_rate_ceiling() {
    let (la, lb) = (local(13, true).await, local(14, true).await);
    let plain = la.offer_sdp_with_video();
    let at_15 = plain.replace(
        "profile-level-id=42e01f\r\n",
        "profile-level-id=42e01f;max-fps=1500\r\n",
    );
    assert_ne!(at_15, plain);
    let answer_sdp = lb.answer_sdp_with(&WebRtcOffer::parse(&at_15).unwrap(), true);
    let (a, b) = call(la, lb, &at_15, &answer_sdp).await;
    // B, answering, is held to the offer's 15 fps.
    let got = b.send_control.get().expect("held to 15 fps");
    assert_eq!(got.max_fps, 15);

    // A's re-offer at 30 fps: B answers it and the ceiling is lifted.
    let reoffer = a
        .reoffer(Reoffer::Camera(true))
        .unwrap()
        .replace(";max-fps=1500", "");
    let at_30 = reoffer.replace(
        "profile-level-id=42e01f\r\n",
        "profile-level-id=42e01f;max-fps=3000\r\n",
    );
    assert!(at_30.contains("max-fps=3000"), "{at_30}");
    b.answer_reoffer(&at_30).unwrap();
    assert_eq!(b.send_control.get(), None);
    a.cancel_reoffer();
}

/// Teams' P2P video subscription fallback: a 1:1 peer's re-offer whose
/// max-fs is below its level's (Teams web for a 960x540 tile) holds our
/// camera to it, where the first offer's same fmtp held nothing.
#[cfg(feature = "video")]
#[tokio::test]
async fn a_one_to_one_re_offers_max_fs_holds_the_camera_to_the_tile() {
    let (la, lb) = (local(15, true).await, local(16, true).await);
    let tile = "profile-level-id=42e01f;max-fs=2040;max-mbps=67500;max-fps=3000\r\n";
    let plain = la.offer_sdp_with_video();
    let first = plain.replace("profile-level-id=42e01f\r\n", tile);
    assert_ne!(first, plain);
    let answer_sdp = lb.answer_sdp_with(&WebRtcOffer::parse(&first).unwrap(), true);
    let (a, b) = call(la, lb, &first, &answer_sdp).await;
    // In the first offer the level's reading: 3.1 takes 720p30.
    assert_eq!(b.send_control.get(), None);
    let reoffer = a
        .reoffer(Reoffer::Camera(true))
        .unwrap()
        .replace("profile-level-id=42e01f\r\n", tile);
    assert!(reoffer.contains("max-fs=2040"), "{reoffer}");
    b.answer_reoffer(&reoffer).unwrap();
    let got = b.send_control.get().expect("held to the tile");
    assert_eq!((got.max_fs, got.max_fps), (2040, 30));
    a.cancel_reoffer();
}

/// The session version on an SDP's `o=` line.
#[cfg(feature = "video")]
fn sdp_version(sdp: &str) -> u64 {
    let o = sdp.lines().find_map(|l| l.strip_prefix("o=")).unwrap();
    o.split(' ').nth(2).unwrap().parse().unwrap()
}

/// Two video calls' sides, A's offer answered by B (both can send video).
#[cfg(feature = "video")]
async fn video_pair() -> (WebRtcAudioSession, WebRtcAudioSession) {
    let (la, lb) = (local(7, true).await, local(8, true).await);
    let offer_sdp = la.offer_sdp_with_video();
    let parsed = WebRtcOffer::parse(&offer_sdp).unwrap();
    let answer_sdp = lb.answer_sdp_with(&parsed, true);
    call(la, lb, &offer_sdp, &answer_sdp).await
}

/// TASK-0906: a re-offer the other side never answers no longer blocks the
/// camera and Share for the rest of the call. Its timer drops it as refused
/// (Teams' mediaAnswerTimeoutSec), only its own timer does, and what goes
/// next is newer than it (the dropped one may still reach the other side).
#[cfg(feature = "video")]
#[tokio::test]
async fn an_unanswered_reoffer_is_dropped_by_its_timer_and_the_camera_works_again() {
    let (a, b) = video_pair().await;
    let first = a.reoffer(Reoffer::Camera(true)).unwrap();
    let (token, change) = a.pending_reoffer().unwrap();
    assert_eq!(change, Reoffer::Camera(true));
    // Unanswered, it holds every other change back (as before).
    assert!(format!("{}", a.reoffer(Reoffer::Share(true)).unwrap_err()).contains("still waiting"));
    // Another re-offer's timer drops nothing.
    assert_eq!(a.expire_reoffer(token + 1), None);
    assert!(a.reoffer_pending());
    // Its own drops it as refused: nothing negotiated changes.
    assert_eq!(a.expire_reoffer(token), Some(Reoffer::Camera(true)));
    assert!(!a.reoffer_pending() && !a.camera_negotiated());
    assert_eq!(a.expire_reoffer(token), None);
    // The camera can be asked for again, newer than the dropped offer, and
    // is answered as usual.
    let again = a.reoffer(Reoffer::Camera(true)).unwrap();
    assert!(sdp_version(&again) > sdp_version(&first));
    // Its token is its own: the first one's timer can't drop it.
    assert_ne!(a.pending_reoffer().unwrap().0, token);
    assert_eq!(a.expire_reoffer(token), None);
    let answer = b.answer_reoffer(&again).unwrap();
    assert_eq!(
        a.take_reoffer_answer(&answer).unwrap(),
        (Reoffer::Camera(true), true)
    );
    assert!(a.camera_negotiated());
    // A refused one (cancelled) also leaves the next one newer.
    let off = a.reoffer(Reoffer::Camera(false)).unwrap();
    assert_eq!(a.cancel_reoffer(), Some(Reoffer::Camera(false)));
    assert!(sdp_version(&a.reoffer(Reoffer::Camera(false)).unwrap()) > sdp_version(&off));
}

/// TASK-0906, glare: the other side re-offers while ours waits. As Teams
/// does, theirs is answered (newer than ours) and ours, dropped, goes again
/// after it and is answered.
#[cfg(feature = "video")]
#[tokio::test]
async fn glare_their_reoffer_is_answered_and_ours_goes_again() {
    let (a, b) = video_pair().await;
    let ours = a.reoffer(Reoffer::Camera(true)).unwrap();
    // B re-offers before ours reaches it (its camera on).
    let theirs = b.reoffer(Reoffer::Camera(true)).unwrap();
    // Tokens are never reused, across sessions too (a new media session
    // starts its versions over): one side's timer can't drop the other's.
    let (a_token, b_token) = (
        a.pending_reoffer().unwrap().0,
        b.pending_reoffer().unwrap().0,
    );
    assert_ne!(a_token, b_token);
    assert_eq!(b.expire_reoffer(a_token), None);
    let answer = a.answer_reoffer(&theirs).unwrap();
    assert!(sdp_version(&answer) > sdp_version(&ours));
    assert!(!a.reoffer_pending());
    // Ours, dropped, still goes first: another change waits for it.
    assert!(a.glare_waiting());
    assert!(format!("{}", a.reoffer(Reoffer::Share(true)).unwrap_err()).contains("still waiting"));
    assert_eq!(
        b.take_reoffer_answer(&answer).unwrap(),
        (Reoffer::Camera(true), true)
    );
    // Ours goes again (once), newer than that answer, and B answers it.
    assert_eq!(a.take_glare_resend(), Some((Reoffer::Camera(true), true)));
    assert_eq!(a.take_glare_resend(), None);
    assert!(!a.glare_waiting());
    let again = a.reoffer(Reoffer::Camera(true)).unwrap();
    assert!(sdp_version(&again) > sdp_version(&answer));
    let answered = b.answer_reoffer(&again).unwrap();
    assert_eq!(
        a.take_reoffer_answer(&answered).unwrap(),
        (Reoffer::Camera(true), true)
    );
    assert!(a.camera_negotiated());
    // Nothing of ours waited: their next re-offer leaves nothing to resend.
    let more = b.reoffer(Reoffer::Camera(false)).unwrap();
    a.answer_reoffer(&more).unwrap();
    assert_eq!(a.take_glare_resend(), None);
}

/// TASK-0906, glare refusals: ours goes again at most GLARE_RETRIES times
/// in a row (Teams' renegotiationAttempts), then is given up; an answer
/// starts the count over.
#[cfg(feature = "video")]
#[tokio::test]
async fn glare_resends_are_bounded_and_an_answer_starts_them_over() {
    let (a, b) = video_pair().await;
    for _ in 0..GLARE_RETRIES {
        a.note_glare(Reoffer::Share(true));
        assert_eq!(a.take_glare_resend(), Some((Reoffer::Share(true), true)));
    }
    a.note_glare(Reoffer::Share(true));
    assert_eq!(a.take_glare_resend(), Some((Reoffer::Share(true), false)));
    // Given up; the next glare counts from the start again.
    a.note_glare(Reoffer::Camera(true));
    assert_eq!(a.take_glare_resend(), Some((Reoffer::Camera(true), true)));
    // An answer starts the count over too.
    a.note_glare(Reoffer::Camera(true));
    assert_eq!(a.take_glare_resend(), Some((Reoffer::Camera(true), true)));
    let offer = a.reoffer(Reoffer::Camera(true)).unwrap();
    let answer = b.answer_reoffer(&offer).unwrap();
    a.take_reoffer_answer(&answer).unwrap();
    for _ in 0..GLARE_RETRIES {
        a.note_glare(Reoffer::Camera(false));
        assert_eq!(a.take_glare_resend(), Some((Reoffer::Camera(false), true)));
    }
}

/// `sdp` again with its o= version `n` higher: Teams desktop's storm
/// re-offer, the same offer under a new version (TASK-1007).
#[cfg(feature = "video")]
fn version_plus(sdp: &str, n: u64) -> String {
    sdp.lines()
        .map(|l| match l.strip_prefix("o=") {
            Some(o) => {
                let mut f: Vec<String> = o.split(' ').map(String::from).collect();
                f[2] = (f[2].parse::<u64>().unwrap() + n).to_string();
                format!("o={}\r\n", f.join(" "))
            }
            None => format!("{l}\r\n"),
        })
        .collect()
}

/// TASK-1007 with TASK-0906's glare: in a storm of limits-only re-offers,
/// whose answers are held back, a re-offer of theirs that crosses one of
/// ours is answered at once, and ours goes again straight after it: no
/// held answer's wait in between.
#[cfg(feature = "video")]
#[tokio::test]
async fn glare_in_a_reoffer_storm_answers_theirs_at_once_and_ours_goes_again() {
    let (a, b) = video_pair().await;
    let storm = b.reoffer(Reoffer::Camera(true)).unwrap();
    b.take_reoffer_answer(&a.answer_reoffer(&storm).unwrap())
        .unwrap();
    let (paced_from, _) = super::super::reoffer_pace::PACE[0];
    for n in 1..=u64::from(paced_from) {
        a.answer_reoffer(&version_plus(&storm, n)).unwrap();
    }
    // The storm's next answer would be held back.
    assert!(!a.reoffer_hold(&version_plus(&storm, 100)).is_zero());
    // Ours goes out, and their next storm re-offer crosses it.
    a.reoffer(Reoffer::Camera(true)).unwrap();
    let theirs = version_plus(&storm, 101);
    assert!(a.reoffer_hold(&theirs).is_zero());
    a.answer_reoffer(&theirs).unwrap();
    // Ours goes again at once, and is answered.
    assert_eq!(a.take_glare_resend(), Some((Reoffer::Camera(true), true)));
    let again = a.reoffer(Reoffer::Camera(true)).unwrap();
    let answered = b.answer_reoffer(&again).unwrap();
    assert_eq!(
        a.take_reoffer_answer(&answered).unwrap(),
        (Reoffer::Camera(true), true)
    );
    // With ours answered, the storm's answers are held back again.
    assert!(!a.reoffer_hold(&version_plus(&storm, 102)).is_zero());
}

fn material(seed: u8) -> srtp::SrtpKeyingMaterial {
    srtp::SrtpKeyingMaterial {
        master_key: std::array::from_fn(|i| seed.wrapping_add(i as u8)),
        master_salt: std::array::from_fn(|i| seed.wrapping_mul(7).wrapping_add(i as u8)),
        tag: 1,
    }
}

/// The receive loop's world: its socket, what it reports, and a peer.
struct Rx {
    peer: Arc<UdpSocket>,
    to: SocketAddr,
    /// The peer's SRTP (its keys are the loop's remote ones).
    peer_srtp: srtp::SrtpStreams,
    dtls_rx: std_mpsc::Receiver<Vec<u8>>,
    peer_rx: mpsc::Receiver<Route>,
    stats: Arc<Mutex<WebRtcStats>>,
    speaker: std_mpsc::Receiver<Vec<[i16; 2]>>,
    held: Arc<AtomicBool>,
    no_audio: Arc<AtomicBool>,
    pending: ice::PendingChecks,
    /// The loop's ICE passwords (ours, the peer's), made up at run time.
    local_pwd: String,
    remote_pwd: String,
    twcc: (
        Arc<std::sync::Mutex<super::super::twcc::Recorder>>,
        Arc<std::sync::atomic::AtomicU32>,
    ),
    speakers: Arc<std::sync::Mutex<super::super::active_speakers::Tracker>>,
    #[cfg(feature = "video")]
    video: VideoStream,
    #[cfg(feature = "video")]
    keyframe: Arc<AtomicBool>,
    /// Our camera's retransmission (RTX negotiated): where NACKs go.
    #[cfg(feature = "video")]
    resend: Arc<super::super::rtx::Resender>,
    task: tokio::task::JoinHandle<()>,
}

const OUR_AUDIO: u32 = 0xA0D1;
#[cfg(feature = "video")]
const OUR_VIDEO: u32 = 0xF1DE;
const PEER_SSRC: u32 = 0x5EE5;

async fn start_rx() -> Rx {
    start_rx_with(super::super::twcc::EXTENSION_ID).await
}

/// The receive loop of a call whose transport-wide sequence has `twcc_id`.
async fn start_rx_with(twcc_id: u8) -> Rx {
    let socket = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let peer = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let to = socket.local_addr().unwrap();
    let (local_pwd, remote_pwd) = (
        uuid::Uuid::new_v4().simple().to_string(),
        uuid::Uuid::new_v4().simple().to_string(),
    );
    let (ours, theirs) = (material(1), material(2));
    let srtp = Arc::new(Mutex::new(Some(
        srtp::SrtpStreams::new(&ours, &theirs).unwrap(),
    )));
    let (dtls_tx, dtls_rx) = std_mpsc::sync_channel(8);
    let (peer_tx, peer_rx) = mpsc::channel(8);
    let (spk_tx, speaker) = std_mpsc::sync_channel(64);
    let stats = Arc::new(Mutex::new(WebRtcStats::default()));
    let held = Arc::new(AtomicBool::new(false));
    let no_audio = Arc::new(AtomicBool::new(false));
    let pending = ice::PendingChecks::default();
    let twcc = (
        Arc::new(std::sync::Mutex::new(super::super::twcc::Recorder::new())),
        Arc::new(std::sync::atomic::AtomicU32::new(0)),
    );
    let speakers: Arc<std::sync::Mutex<super::super::active_speakers::Tracker>> = Arc::default();
    #[cfg(feature = "video")]
    let video = VideoStream {
        pt: Arc::new(std::sync::atomic::AtomicU8::new(PT_H264_OFFER)),
        rx: Arc::new(super::super::webrtc_video::VideoReceiver::start("test-rx")),
        ssrc: Arc::new(std::sync::atomic::AtomicU32::new(0)),
        range: None,
    };
    #[cfg(feature = "video")]
    let keyframe = Arc::new(AtomicBool::new(false));
    #[cfg(feature = "video")]
    let slot: KeyframeSlot = Arc::new(std::sync::Mutex::new(Some(keyframe.clone())));
    #[cfg(feature = "video")]
    let resend = super::super::rtx::Resender::new(OUR_VIDEO);
    #[cfg(feature = "video")]
    resend.set_payload_type(PT_H264_OFFER, Some(PT_RTX_OFFER));
    let task = tokio::spawn(recv_loop(RecvCtx {
        health: Default::default(),
        socket: Arc::new(MediaSocket::from(socket)),
        local_pwd: local_pwd.clone(),
        remote_pwd: remote_pwd.clone(),
        pending: pending.clone(),
        remote: Arc::new(Mutex::new(Some(peer.local_addr().unwrap().into()))),
        remote_ufrag: "them".into(),
        dtls_tx,
        peer_tx,
        srtp,
        stats: stats.clone(),
        spk_tx: Some(spk_tx),
        opus_pt: None,
        much_pt: Arc::new(std::sync::atomic::AtomicU8::new(0)),
        audio_ssrc: OUR_AUDIO,
        audio_clock: 8_000,
        held: held.clone(),
        no_audio: no_audio.clone(),
        twcc: Some(twcc.clone()),
        twcc_id,
        bwe: Some(super::super::send_bwe::shared(twcc_id)),
        speakers: Some(speakers.clone()),
        #[cfg(feature = "video")]
        video: vec![video.clone()],
        #[cfg(feature = "video")]
        keyframe_req: vec![(OUR_VIDEO, slot)],
        #[cfg(feature = "video")]
        resend: vec![(OUR_VIDEO, resend.clone())],
    }));
    Rx {
        peer,
        to,
        peer_srtp: srtp::SrtpStreams::new(&theirs, &ours).unwrap(),
        dtls_rx,
        peer_rx,
        stats,
        speaker,
        held,
        no_audio,
        pending,
        local_pwd,
        remote_pwd,
        twcc,
        speakers,
        #[cfg(feature = "video")]
        video,
        #[cfg(feature = "video")]
        keyframe,
        #[cfg(feature = "video")]
        resend,
        task,
    }
}

impl Rx {
    async fn send(&self, data: &[u8]) {
        self.peer.send_to(data, self.to).await.unwrap();
    }

    async fn rtp(&mut self, pt: u8, seq: u16, payload: &[u8]) {
        let p = rtp::encode(pt, seq, u32::from(seq) * 160, PEER_SSRC, payload);
        let sealed = self.peer_srtp.protect(&p).unwrap();
        self.send(&sealed).await;
    }

    async fn stats_when(&self, done: impl Fn(&WebRtcStats) -> bool) -> WebRtcStats {
        for _ in 0..250 {
            let s = *self.stats.lock().await;
            if done(&s) {
                return s;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("timed out: {:?}", *self.stats.lock().await);
    }
}

/// The next item on a std channel (up to five seconds), letting the
/// runtime's tasks run meanwhile.
async fn poll<T>(rx: &std_mpsc::Receiver<T>) -> T {
    for _ in 0..500 {
        if let Ok(v) = rx.try_recv() {
            return v;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("nothing arrived");
}

/// An RTCP receiver report (from `from`) with one block on `ssrc`.
fn receiver_report(from: u32, ssrc: u32, fraction: u8, lost: u32, jitter: u32) -> Vec<u8> {
    let mut p = vec![0x81, 201, 0, 7];
    p.extend_from_slice(&from.to_be_bytes());
    p.extend_from_slice(&ssrc.to_be_bytes());
    p.push(fraction);
    p.extend_from_slice(&lost.to_be_bytes()[1..]);
    p.extend_from_slice(&1234u32.to_be_bytes());
    p.extend_from_slice(&jitter.to_be_bytes());
    p.extend_from_slice(&0xAABBCCDDu32.to_be_bytes()); // LSR
    p.extend_from_slice(&0x10u32.to_be_bytes()); // DLSR
    p
}

#[tokio::test]
async fn the_receive_loop_demultiplexes_stun_dtls_rtcp_and_rtp() {
    let mut rx = start_rx().await;
    let peer_addr = rx.peer.local_addr().unwrap();
    let mut buf = [0u8; 1500];

    // A check signed with our password from the peer's ufrag is answered
    // and names its path; an unsigned one is neither.
    rx.send(&ice::build_stun_binding_request(&[1; 12])).await;
    let check =
        ice::build_ice_binding_request(&[2; 12], "local:them", rx.local_pwd.as_bytes(), 1, true, 9);
    rx.send(&check).await;
    let (n, _) = tokio::time::timeout(Duration::from_secs(5), rx.peer.recv_from(&mut buf))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ice::get_transaction_id(&buf[..n]), Some([2; 12]));
    let path = tokio::time::timeout(Duration::from_secs(5), rx.peer_rx.recv())
        .await
        .unwrap();
    assert_eq!(path, Some(Route::direct(peer_addr)));
    // An answer to one of our checks, signed by the peer, names a path
    // too (here from another socket of the peer's).
    let other = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    rx.pending.sent([3; 12]);
    let answer = ice::build_binding_response(&[3; 12], rx.to, Some(rx.remote_pwd.as_bytes()));
    other.send_to(&answer, rx.to).await.unwrap();
    let path = tokio::time::timeout(Duration::from_secs(5), rx.peer_rx.recv())
        .await
        .unwrap();
    assert_eq!(path, Some(Route::direct(other.local_addr().unwrap())));

    // DTLS from an address ICE never checked is dropped...
    let stranger = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    stranger
        .send_to(&[21, 254, 253, 9, 9], rx.to)
        .await
        .unwrap();
    // ...while DTLS records on a checked path go to the handshake (the
    // peer's own address, and the other path that answered).
    rx.send(&[22, 254, 253, 0, 1]).await;
    let rec = poll(&rx.dtls_rx).await;
    assert_eq!(rec, vec![22, 254, 253, 0, 1]);
    other.send_to(&[22, 254, 253, 0, 2], rx.to).await.unwrap();
    let rec = poll(&rx.dtls_rx).await;
    assert_eq!(rec, vec![22, 254, 253, 0, 2]);
    stranger
        .send_to(&[21, 254, 253, 9, 9], rx.to)
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(rx.dtls_rx.try_recv().is_err(), "off-path DTLS was dropped");

    // A receiver report on our audio: the loss and jitter the peer saw.
    let rr = receiver_report(PEER_SSRC, OUR_AUDIO, 64, 3, 80);
    let sealed = rx.peer_srtp.protect_rtcp(&rr).unwrap();
    rx.send(&sealed).await;
    let s = rx.stats_when(|s| s.remote_loss.is_some()).await;
    assert_eq!(s.remote_loss, Some(0.25));
    assert_eq!(s.remote_jitter, Some(0.01));

    // A keyframe request (PLI) on our camera raises its flag.
    #[cfg(feature = "video")]
    {
        let pli = super::super::webrtc_video::pli(PEER_SSRC, OUR_VIDEO);
        let sealed = rx.peer_srtp.protect_rtcp(&pli).unwrap();
        rx.send(&sealed).await;
        for _ in 0..250 {
            if rx.keyframe.load(Ordering::Relaxed) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(rx.keyframe.load(Ordering::Relaxed));

        // A NACK on our camera reaches its retransmission (TASK-0921): the
        // packet the peer lost is resent from what the camera sent.
        let sent = rtp::encode(PT_H264_OFFER, 4321, 90_000, OUR_VIDEO, &[7; 400]);
        for seq in 4300..4321 {
            let filler = rtp::encode(PT_H264_OFFER, seq, 90_000, OUR_VIDEO, &[1; 400]);
            rx.resend.record(&filler, std::time::Instant::now());
        }
        rx.resend.record(&sent, std::time::Instant::now());
        let nack = super::super::rtx::nack(PEER_SSRC, OUR_VIDEO, &[4321]);
        let sealed = rx.peer_srtp.protect_rtcp(&nack).unwrap();
        rx.send(&sealed).await;
        tokio::time::timeout(Duration::from_secs(5), rx.resend.asked())
            .await
            .expect("the NACK reached our camera's retransmission");
        let again = rx
            .resend
            .take(std::time::Instant::now(), super::super::rtx::RESEND_GAP);
        assert_eq!(again.len(), 1);
        assert_eq!(u16::from_be_bytes([again[0][12], again[0][13]]), 4321);
        // One naming another stream goes nowhere.
        let other = super::super::rtx::nack(PEER_SSRC, OUR_VIDEO + 7, &[4320]);
        let sealed = rx.peer_srtp.protect_rtcp(&other).unwrap();
        rx.send(&sealed).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(
            rx.resend
                .take(std::time::Instant::now(), super::super::rtx::RESEND_GAP)
                .is_empty()
        );
    }

    // RTP that doesn't decrypt is counted as such.
    let mut forged = rtp::encode(0, 1, 160, PEER_SSRC, &[0xFF; 160]);
    forged.extend_from_slice(&[0; 10]);
    rx.send(&forged).await;
    rx.stats_when(|s| s.packets_undecryptable == 1).await;

    // PCMU audio plays (upsampled to the call rate, in stereo; the first
    // frame is short by the 48-tap filter's history, 47 samples).
    rx.rtp(0, 10, &[0x80; 160]).await;
    let played = poll(&rx.speaker).await;
    assert_eq!(played.len(), super::super::audio_codec::FRAME - 47);
    let s = rx.stats_when(|s| s.packets_received == 1).await;
    assert_eq!(s.audio_samples_received, played.len() as u64);

    // Held: counted, not played.
    rx.held.store(true, Ordering::Relaxed);
    rx.rtp(0, 11, &[0x80; 160]).await;
    rx.stats_when(|s| s.packets_received == 2).await;
    assert!(rx.speaker.try_recv().is_err());
    rx.held.store(false, Ordering::Relaxed);

    // A payload type nothing receives is counted and dropped.
    rx.rtp(96, 12, &[1, 2, 3]).await;
    rx.stats_when(|s| s.packets_received == 3).await;
    assert!(rx.speaker.try_recv().is_err());

    // Video of the camera's payload type reaches its receiver (and names
    // the peer's SSRC for keyframe requests).
    #[cfg(feature = "video")]
    {
        rx.rtp(PT_H264_OFFER, 13, &[0x65, 0x88, 0x84]).await;
        rx.stats_when(|s| s.packets_received == 4).await;
        assert_eq!(rx.video.ssrc.load(Ordering::Relaxed), PEER_SSRC);
    }
    rx.task.abort();
}

/// Without audio the peer's audio isn't played but its video goes on
/// (camera and screen); a hold stops both, as before.
#[cfg(feature = "video")]
#[tokio::test]
async fn without_audio_the_video_goes_on_and_a_hold_stops_it() {
    let mut rx = start_rx().await;
    rx.no_audio.store(true, Ordering::Relaxed);
    rx.rtp(0, 1, &[0x80; 160]).await;
    rx.stats_when(|s| s.packets_received == 1).await;
    assert!(rx.speaker.try_recv().is_err(), "played without audio");
    rx.rtp(PT_H264_OFFER, 2, &[0x65, 0x88, 0x84]).await;
    rx.stats_when(|s| s.packets_received == 2).await;
    assert_eq!(
        rx.video.ssrc.load(Ordering::Relaxed),
        PEER_SSRC,
        "no video without audio"
    );

    // On hold: its video goes nowhere.
    rx.video.ssrc.store(0, Ordering::Relaxed);
    rx.no_audio.store(false, Ordering::Relaxed);
    rx.held.store(true, Ordering::Relaxed);
    rx.rtp(PT_H264_OFFER, 3, &[0x65, 0x88, 0x84]).await;
    rx.stats_when(|s| s.packets_received == 3).await;
    assert_eq!(
        rx.video.ssrc.load(Ordering::Relaxed),
        0,
        "a held call's video passed on"
    );
    rx.task.abort();
}

#[tokio::test]
async fn the_receive_loop_records_meeting_arrivals_and_speakers() {
    let mut rx = start_rx().await;
    // A mixed audio packet naming its speakers (CSRCs) with a transport-
    // wide sequence number, from the peer ICE chose.
    let id = super::super::twcc::EXTENSION_ID;
    let mut p = rtp::encode_with_extensions(
        0,
        20,
        3200,
        PEER_SSRC,
        &[(id, &[0u8, 42][..])],
        &[0xFF; 160],
    );
    // Two CSRCs: CC=2, inserted after the fixed header.
    p[0] |= 2;
    let tail = p.split_off(12);
    p.extend_from_slice(&7u32.to_be_bytes());
    p.extend_from_slice(&9u32.to_be_bytes());
    p.extend_from_slice(&tail);
    let sealed = rx.peer_srtp.protect(&p).unwrap();
    rx.send(&sealed).await;
    poll(&rx.speaker).await;
    let now = std::time::Instant::now();
    assert_eq!(rx.speakers.lock().unwrap().changed(now), Some(vec![7, 9]));
    assert_eq!(rx.twcc.1.load(Ordering::Relaxed), PEER_SSRC);
    assert!(rx.twcc.0.lock().unwrap().feedback(1, PEER_SSRC).is_some());
    rx.task.abort();
}

/// The processor's audio packet `seq` with a transport-wide sequence
/// number under extension `id`, sealed for `rx`.
fn twcc_packet(rx: &mut Rx, id: u8, seq: u16) -> Vec<u8> {
    let p = rtp::encode_with_extensions(
        0,
        seq,
        3200 + 160 * u32::from(seq),
        PEER_SSRC,
        &[(id, &[0u8, seq as u8][..])],
        &[0xFF; 160],
    );
    rx.peer_srtp.protect(&p).unwrap()
}

/// Whether the receive loop recorded an arrival for feedback.
fn recorded(rx: &Rx) -> bool {
    rx.twcc.0.lock().unwrap().feedback(1, PEER_SSRC).is_some()
}

/// Our packet as the send side stamps it: its sequence under `id`.
fn stamped(send: &super::super::send_bwe::Shared, id: u8) -> Option<u16> {
    let mut p = rtp::encode(0, 1, 160, OUR_AUDIO, &[0xFF; 160]);
    send.lock()
        .unwrap()
        .stamp(&mut p, std::time::Instant::now());
    super::super::twcc::sequence_number(&p, id)
}

/// Two calls at once, each with its own transport-wide sequence id (a
/// meeting answered after a lobby move has 5, another call 7): each
/// stamps what it sends with its id and records only what comes under it,
/// so neither's feedback is mislabelled by the other.
#[tokio::test]
async fn a_second_call_leaves_the_first_calls_transport_wide_id_alone() {
    let (mut first, mut second) = (start_rx_with(5).await, start_rx_with(7).await);
    let (first_send, second_send) = (
        super::super::send_bwe::shared(5),
        super::super::send_bwe::shared(7),
    );
    assert_eq!(stamped(&first_send, 5), Some(1));
    assert_eq!(stamped(&second_send, 7), Some(1));
    assert_eq!(stamped(&first_send, 7), None, "the first call's own id");
    assert_eq!(stamped(&first_send, 5), Some(3));

    // The second call gets a packet under the first's id: not its sequence.
    let p = twcc_packet(&mut second, 5, 1);
    second.send(&p).await;
    poll(&second.speaker).await;
    assert!(!recorded(&second));
    let p = twcc_packet(&mut second, 7, 2);
    second.send(&p).await;
    poll(&second.speaker).await;
    assert!(recorded(&second));
    // The first records what comes under its own.
    let p = twcc_packet(&mut first, 5, 1);
    first.send(&p).await;
    poll(&first.speaker).await;
    assert!(recorded(&first));
    first.task.abort();
    second.task.abort();
}

/// A 1:1 call answered and ended while a meeting is on hold: the meeting
/// resumes stamping and reading the id it negotiated (5 after a lobby
/// move), not ours (3) nor the other call's, or the processor would have
/// no sequence to give feedback on and we none of its packets recorded.
#[cfg(feature = "audio")]
#[tokio::test]
async fn a_one_to_one_call_ending_while_a_meeting_is_held_leaves_the_meetings_id() {
    let mut meeting = start_rx_with(5).await;
    let meeting_send = super::super::send_bwe::shared(5);
    meeting.held.store(true, Ordering::Relaxed);
    let _devices = (give_devices(), give_devices());
    let (la, lb) = (local(71, false).await, local(72, false).await);
    let offer = la.offer_sdp();
    let answer = lb.answer_sdp(&WebRtcOffer::parse(&offer).unwrap());
    let (a, b) = call(la, lb, &offer, &answer).await;
    drop((a, b));
    meeting.held.store(false, Ordering::Relaxed);

    assert_eq!(stamped(&meeting_send, 5), Some(1));
    let p = twcc_packet(&mut meeting, 5, 1);
    meeting.send(&p).await;
    poll(&meeting.speaker).await;
    assert!(recorded(&meeting));
    meeting.task.abort();
}

/// The send loop's world: a peer reading what it sends.
struct Tx {
    peer: UdpSocket,
    peer_srtp: srtp::SrtpStreams,
    mic: std_mpsc::Sender<Vec<i16>>,
    dtmf: mpsc::UnboundedSender<u8>,
    muted: Arc<AtomicBool>,
    held: Arc<AtomicBool>,
    no_audio: Arc<AtomicBool>,
    stats: Arc<Mutex<WebRtcStats>>,
    task: tokio::task::JoinHandle<()>,
}

async fn start_tx(bwe: bool) -> Tx {
    let socket = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let peer = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let (ours, theirs) = (material(3), material(4));
    let (mic, mic_rx) = std_mpsc::channel();
    let (dtmf, dtmf_rx) = mpsc::unbounded_channel();
    let muted = Arc::new(AtomicBool::new(false));
    let held = Arc::new(AtomicBool::new(false));
    let no_audio = Arc::new(AtomicBool::new(false));
    let stats = Arc::new(Mutex::new(WebRtcStats::default()));
    let task = tokio::spawn(send_loop(SendCtx {
        socket: Arc::new(MediaSocket::from(socket)),
        remote: Arc::new(Mutex::new(Some(peer.local_addr().unwrap().into()))),
        srtp: Arc::new(Mutex::new(Some(
            srtp::SrtpStreams::new(&ours, &theirs).unwrap(),
        ))),
        ssrc: OUR_AUDIO,
        stats: stats.clone(),
        mic_rx: Some(mic_rx),
        muted: muted.clone(),
        held: held.clone(),
        no_audio: no_audio.clone(),
        dtmf: Some((101, dtmf_rx)),
        encoder: super::super::audio_codec::Encoder::new(super::super::audio_codec::Codec::Pcmu),
        bwe: bwe.then(|| super::super::send_bwe::shared(super::super::twcc::EXTENSION_ID)),
    }));
    Tx {
        peer,
        peer_srtp: srtp::SrtpStreams::new(&theirs, &ours).unwrap(),
        mic,
        dtmf,
        muted,
        held,
        no_audio,
        stats,
        task,
    }
}

impl Tx {
    /// The next RTP packet (RTCP is skipped and returned apart).
    async fn next(&mut self) -> (rtp::RtpPacket, Vec<Vec<u8>>) {
        let mut rtcp = Vec::new();
        let mut buf = [0u8; 1500];
        loop {
            let (n, _) =
                tokio::time::timeout(Duration::from_secs(5), self.peer.recv_from(&mut buf))
                    .await
                    .unwrap()
                    .unwrap();
            let data = &buf[..n];
            if (72..=78).contains(&(data[1] & 0x7f)) {
                rtcp.push(self.peer_srtp.unprotect_rtcp(data).unwrap());
                continue;
            }
            let plain = self.peer_srtp.unprotect(data).unwrap();
            return (rtp::decode(&plain).unwrap(), rtcp);
        }
    }
}

#[tokio::test]
async fn the_send_loop_sends_pcmu_and_dial_pad_tones_by_rfc4733() {
    let mut tx = start_tx(false).await;
    // Silence first (no frame yet).
    let (first, _) = tx.next().await;
    assert_eq!(first.payload_type, 0);
    assert_eq!(first.ssrc, OUR_AUDIO);
    assert_eq!(first.payload, vec![0xFF; 160]);

    // A tone: 8 growing packets on one timestamp (the first marked), the
    // last 3 flagged end.
    tx.dtmf.send(dtmf_event('5').unwrap()).unwrap();
    let mut tone = Vec::new();
    while tone.len() < 10 {
        let (p, _) = tx.next().await;
        if p.payload_type == 101 {
            tone.push(p);
        } else {
            assert!(tone.is_empty(), "audio in the middle of a tone");
        }
    }
    assert!(tone[0].marker);
    assert!(tone[1..].iter().all(|p| !p.marker));
    assert!(tone.iter().all(|p| p.timestamp == tone[0].timestamp));
    assert!(tone.iter().all(|p| p.payload[0] == 5));
    let ends: Vec<bool> = tone.iter().map(|p| p.payload[1] & 0x80 != 0).collect();
    assert_eq!(
        ends,
        [
            false, false, false, false, false, false, false, true, true, true
        ]
    );
    let durations: Vec<u16> = tone
        .iter()
        .map(|p| u16::from_be_bytes([p.payload[2], p.payload[3]]))
        .collect();
    assert_eq!(durations[0], 160);
    assert_eq!(durations[7], 8 * 160);
    assert_eq!(durations[9], 8 * 160);
    // Audio resumes after it, numbered on.
    let (after, _) = tx.next().await;
    assert_eq!(after.payload_type, 0);
    assert_eq!(
        after.sequence_number,
        tone[9].sequence_number.wrapping_add(1)
    );

    // A microphone frame goes out as PCMU (downsampled from the call
    // rate); muted, held or without audio, silence goes out instead.
    let loud = vec![6000i16; super::super::audio_codec::FRAME];
    let mut voiced = false;
    for _ in 0..50 {
        tx.mic.send(loud.clone()).unwrap();
        let (p, _) = tx.next().await;
        if p.payload.iter().any(|&b| b != 0xFF) {
            voiced = true;
            break;
        }
    }
    assert!(voiced, "the microphone never went out");
    for flag in [tx.muted.clone(), tx.held.clone(), tx.no_audio.clone()] {
        flag.store(true, Ordering::Relaxed);
        // Packets already on their way may still carry the tone.
        let mut silent = 0;
        for _ in 0..20 {
            tx.mic.send(loud.clone()).unwrap();
            let (p, _) = tx.next().await;
            if p.payload == vec![0xFF; 160] {
                silent += 1;
            }
        }
        assert!(silent >= 15, "{silent}");
        flag.store(false, Ordering::Relaxed);
    }
    let s = *tx.stats.lock().await;
    assert!(s.packets_sent >= 40);
    assert!(s.audio_bytes_sent >= 30 * 160);
    tx.task.abort();
}

#[tokio::test(start_paused = true)]
async fn the_send_loop_reports_every_250_packets_and_stamps_meeting_packets() {
    let mut tx = start_tx(true).await;
    let mut reports = Vec::new();
    let mut extended = 0;
    for _ in 0..260 {
        let (p, rtcp) = tx.next().await;
        if p.extension {
            extended += 1;
        }
        reports.extend(rtcp);
    }
    // Meeting packets carry the transport-wide sequence extension.
    assert!(extended >= 250, "{extended}");
    // A sender report on our audio (RTCP SR, pt 200).
    let sr = reports
        .iter()
        .find(|r| r[1] == 200)
        .expect("a sender report");
    assert_eq!(u32::from_be_bytes([sr[4], sr[5], sr[6], sr[7]]), OUR_AUDIO);
    tx.task.abort();
}

#[test]
fn report_blocks_are_found_in_compound_rtcp() {
    // A sender report (no blocks), then a receiver report with two.
    let mut sr = vec![0x80, 200, 0, 6];
    sr.extend_from_slice(&[0; 24]);
    let mut rr = receiver_report(1, 50, 10, 2, 99);
    rr[0] = 0x82;
    rr[3] = 13;
    let mut second = Vec::new();
    second.extend_from_slice(&60u32.to_be_bytes());
    second.extend_from_slice(&[20, 0, 0, 5]);
    second.extend_from_slice(&[0, 0, 0, 7]);
    second.extend_from_slice(&[0, 0, 0, 8]);
    second.extend_from_slice(&[0, 0, 0, 9]);
    second.extend_from_slice(&[0, 0, 0, 10]);
    rr.extend_from_slice(&second);
    // An SDES chunk in between is skipped.
    let sdes = vec![0x81, 202, 0, 1, 0, 0, 0, 1];
    let compound: Vec<u8> = [sr, sdes, rr].concat();
    assert_eq!(report_block(&compound, 50), Some((10, 2, 1234, 99)));
    assert_eq!(report_block(&compound, 60), Some((20, 5, 7, 8)));
    assert_eq!(report_block(&compound, 70), None);
    assert_eq!(
        report_timings(&compound),
        vec![(50, 0xAABBCCDD, 0x10), (60, 9, 10)]
    );
    // A block cut short ends the search.
    assert_eq!(report_block(&compound[..compound.len() - 4], 60), None);
    assert_eq!(report_timings(&[0x81, 201, 0, 7, 0, 0, 0, 1]), vec![]);
}

#[test]
fn a_report_reads_its_blocks_only_within_itself() {
    // 60 receiver reports of 8 bytes, each claiming 31 blocks: the blocks
    // it claims are the reports after it, not its own.
    let one = [0x9f, 201, 0, 1, 0, 0, 0, 1];
    let packet: Vec<u8> = one.repeat(60);
    assert_eq!(report_timings(&packet), vec![]);
    assert_eq!(report_block(&packet, 0x9fc9_0001), None);
    // A real report after them is read, once.
    let mut real = receiver_report(1, 50, 10, 2, 99);
    let compound: Vec<u8> = [packet.clone(), real.clone()].concat();
    assert_eq!(report_timings(&compound).len(), 1);
    assert_eq!(report_block(&compound, 50), Some((10, 2, 1234, 99)));
    // However many blocks the reports claim, no more are read than the
    // packet has room for, each once.
    real[0] = 0x9f;
    let claimed: Vec<u8> = [real.clone(), one.repeat(40), real].concat();
    assert!(report_timings(&claimed).len() <= claimed.len() / 24);
    assert_eq!(report_timings(&claimed).len(), 2);
}

#[test]
fn tones_end_with_three_end_packets() {
    let t = |sent| Tone {
        event: 3,
        start_ts: 0,
        sent,
    };
    assert_eq!(
        tone_packet(&t(0), 160),
        Some((true, dtmf_payload(3, false, 160)))
    );
    assert_eq!(
        tone_packet(&t(7), 160),
        Some((false, dtmf_payload(3, true, 1280)))
    );
    assert_eq!(
        tone_packet(&t(9), 160),
        Some((false, dtmf_payload(3, true, 1280)))
    );
    assert_eq!(tone_packet(&t(10), 160), None);
    // Long steps saturate the 16-bit duration.
    assert_eq!(tone_packet(&t(7), 9000).unwrap().1[2..], [0xFF, 0xFF]);
}

#[cfg(feature = "video")]
#[tokio::test]
async fn forwarded_video_is_sealed_sent_and_reported_each_second() {
    let socket = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let peer = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let (ours, theirs) = (material(5), material(6));
    let srtp = Arc::new(Mutex::new(Some(
        srtp::SrtpStreams::new(&ours, &theirs).unwrap(),
    )));
    let mut peer_srtp = srtp::SrtpStreams::new(&theirs, &ours).unwrap();
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let fwd = tokio::spawn(forward_video(
        rx,
        Arc::new(MediaSocket::from(socket)),
        peer.local_addr().unwrap().into(),
        srtp,
        super::super::call_health::Kind::VideoSend,
        OUR_VIDEO,
        Some(super::super::send_bwe::shared(
            super::super::twcc::EXTENSION_ID,
        )),
        None,
        None,
    ));
    let mut buf = [0u8; 1500];
    let mut got_rtp = 0;
    let mut got_sr = false;
    let started = std::time::Instant::now();
    while !(got_rtp >= 2 && got_sr) && started.elapsed() < Duration::from_secs(5) {
        tx.send(rtp::encode(
            PT_H264_OFFER,
            got_rtp,
            90_000,
            OUR_VIDEO,
            &[0x65; 50],
        ))
        .unwrap();
        let Ok(Ok((n, _))) =
            tokio::time::timeout(Duration::from_millis(300), peer.recv_from(&mut buf)).await
        else {
            continue;
        };
        let data = &buf[..n];
        if data[1] == 200 {
            let sr = peer_srtp.unprotect_rtcp(data).unwrap();
            assert_eq!(u32::from_be_bytes([sr[4], sr[5], sr[6], sr[7]]), OUR_VIDEO);
            got_sr = true;
        } else {
            let p = rtp::decode(&peer_srtp.unprotect(data).unwrap()).unwrap();
            assert_eq!(p.ssrc, OUR_VIDEO);
            // The meeting's sequence extension went on.
            assert!(p.extension);
            got_rtp += 1;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(got_rtp >= 2 && got_sr, "rtp {got_rtp}, sr {got_sr}");
    drop(tx);
    // The sender ended: so does the forwarder.
    tokio::time::timeout(Duration::from_secs(5), fwd)
        .await
        .unwrap()
        .unwrap();
}

/// The camera line's packets arriving at `peer` until 400 ms pass quietly:
/// how many carried media, and the padding packets' sequence numbers.
#[cfg(feature = "video")]
async fn received_video(peer: &UdpSocket, srtp: &mut srtp::SrtpStreams) -> (usize, Vec<u16>) {
    let mut buf = [0u8; 1500];
    let (mut media, mut seqs) = (0, Vec::new());
    while let Ok(Ok((n, _))) =
        tokio::time::timeout(Duration::from_millis(400), peer.recv_from(&mut buf)).await
    {
        let data = &buf[..n];
        if data[1] == 200 {
            continue;
        }
        let p = rtp::decode(&srtp.unprotect(data).unwrap()).unwrap();
        assert_eq!(p.ssrc, OUR_VIDEO);
        assert_eq!(p.payload_type, PT_H264_OFFER);
        assert!(p.extension, "stamped for feedback");
        if p.padding {
            assert!(p.payload.is_empty(), "padding only");
            seqs.push(p.sequence_number);
        } else {
            media += 1;
        }
    }
    (media, seqs)
}

/// On the camera's line, the first frame is followed by a bandwidth probe:
/// padding-only packets on the camera's SSRC, numbered after the frame and
/// carrying the transport-wide sequence (TASK-0845). Never inside a frame
/// (only after the packet with the marker bit), and never numbered past
/// media the camera has numbered but not yet sent.
#[cfg(feature = "video")]
#[tokio::test]
async fn the_camera_line_sends_a_padding_probe_after_the_first_frame() {
    let socket = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let peer = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let (ours, theirs) = (material(7), material(8));
    let srtp = Arc::new(Mutex::new(Some(
        srtp::SrtpStreams::new(&ours, &theirs).unwrap(),
    )));
    let mut peer_srtp = srtp::SrtpStreams::new(&theirs, &ours).unwrap();
    let line = super::super::webrtc_video::RtpLine::new(OUR_VIDEO);
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let fwd = tokio::spawn(forward_video(
        rx,
        Arc::new(MediaSocket::from(socket)),
        peer.local_addr().unwrap().into(),
        srtp,
        super::super::call_health::Kind::VideoSend,
        OUR_VIDEO,
        Some(super::super::send_bwe::shared(
            super::super::twcc::EXTENSION_ID,
        )),
        Some(line.clone()),
        None,
    ));
    // A frame's first packet (no marker): no probe after it.
    let first = line.take_seq();
    tx.send(rtp::encode(
        PT_H264_OFFER,
        first,
        90_000,
        OUR_VIDEO,
        &[0x7c; 50],
    ))
    .unwrap();
    assert_eq!(received_video(&peer, &mut peer_srtp).await, (1, vec![]));
    // Its last (marker set), but the camera has already numbered the next
    // frame's packet: no probe, or padding would overtake it.
    let last = line.take_seq();
    let next = line.take_seq();
    let frame = |seq| {
        let mut p = rtp::encode(PT_H264_OFFER, seq, 90_000, OUR_VIDEO, &[0x7c; 50]);
        p[1] |= 0x80;
        p
    };
    tx.send(frame(last)).unwrap();
    assert_eq!(received_video(&peer, &mut peer_srtp).await, (1, vec![]));
    // That frame sent, nothing else numbered: the probe follows it.
    tx.send(frame(next)).unwrap();
    let (media, seqs) = received_video(&peer, &mut peer_srtp).await;
    assert_eq!(media, 1);
    assert!(seqs.len() >= 5, "probe packets {}", seqs.len());
    let want: Vec<u16> = (1..=seqs.len() as u16)
        .map(|i| next.wrapping_add(i))
        .collect();
    assert_eq!(seqs, want, "numbered on after the frame");
    drop(tx);
    tokio::time::timeout(Duration::from_secs(5), fwd)
        .await
        .unwrap()
        .unwrap();
}

/// On a line that resends (RTX negotiated), a probe's padding goes on the
/// RTX stream, not numbered as media: the media numbering stays without
/// gaps, so a receiver has nothing to ask for that was never kept. A media
/// processor asked for such numbers about 290 times a second after a 1:1
/// moved to it, none of which could be resent (cb860 K4, 2026-12-22).
#[cfg(feature = "video")]
#[tokio::test]
async fn a_resending_lines_probe_pads_on_the_rtx_stream() {
    let socket = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let peer = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let (ours, theirs) = (material(21), material(22));
    let srtp = Arc::new(Mutex::new(Some(
        srtp::SrtpStreams::new(&ours, &theirs).unwrap(),
    )));
    let mut peer_srtp = srtp::SrtpStreams::new(&theirs, &ours).unwrap();
    let line = super::super::webrtc_video::RtpLine::new(OUR_VIDEO);
    let resend = super::super::rtx::Resender::new(OUR_VIDEO);
    resend.set_payload_type(PT_H264_OFFER, Some(PT_RTX_OFFER));
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let fwd = tokio::spawn(forward_video(
        rx,
        Arc::new(MediaSocket::from(socket)),
        peer.local_addr().unwrap().into(),
        srtp,
        super::super::call_health::Kind::VideoSend,
        OUR_VIDEO,
        Some(super::super::send_bwe::shared(
            super::super::twcc::EXTENSION_ID,
        )),
        Some(line.clone()),
        Some(resend.clone()),
    ));
    // A one-packet frame: the probe follows it.
    let first = line.take_seq();
    let mut frame = rtp::encode(PT_H264_OFFER, first, 90_000, OUR_VIDEO, &[0x7c; 50]);
    frame[1] |= 0x80;
    tx.send(frame).unwrap();
    let mut buf = [0u8; 1500];
    let (mut media, mut padding) = (Vec::new(), Vec::new());
    while let Ok(Ok((n, _))) =
        tokio::time::timeout(Duration::from_millis(400), peer.recv_from(&mut buf)).await
    {
        let data = &buf[..n];
        if data[1] == 200 {
            continue;
        }
        let p = rtp::decode(&peer_srtp.unprotect(data).unwrap()).unwrap();
        assert!(p.extension, "stamped for feedback");
        if p.padding {
            assert!(p.payload.is_empty(), "padding only");
            padding.push((p.ssrc, p.payload_type, p.sequence_number));
        } else {
            media.push((p.ssrc, p.sequence_number));
        }
    }
    assert_eq!(media, vec![(OUR_VIDEO, first)]);
    assert!(padding.len() >= 5, "probe packets {}", padding.len());
    assert!(
        padding
            .iter()
            .all(|&(ssrc, pt, _)| (ssrc, pt) == (resend.ssrc(), PT_RTX_OFFER)),
        "on the RTX stream: {padding:?}"
    );
    let seqs: Vec<u16> = padding.iter().map(|p| p.2).collect();
    let want: Vec<u16> = (0..seqs.len() as u16)
        .map(|i| seqs[0].wrapping_add(i))
        .collect();
    assert_eq!(seqs, want, "numbered on the RTX stream");
    // The camera's next packet follows its last with no number between.
    assert_eq!(line.take_seq(), first.wrapping_add(1));
    drop(tx);
    tokio::time::timeout(Duration::from_secs(5), fwd)
        .await
        .unwrap()
        .unwrap();
}

/// The camera's packets are paced (TASK-0921): a large keyframe's first
/// 20 kB leave at once and the rest spread at 2.5 times the line's
/// target, not as one burst, while a small frame after it goes out at
/// once.
#[cfg(feature = "video")]
#[tokio::test]
async fn a_keyframe_leaves_the_forwarder_spread_not_as_one_burst() {
    let socket = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let peer = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let (ours, theirs) = (material(9), material(10));
    let srtp = Arc::new(Mutex::new(Some(
        srtp::SrtpStreams::new(&ours, &theirs).unwrap(),
    )));
    let mut peer_srtp = srtp::SrtpStreams::new(&theirs, &ours).unwrap();
    let line = super::super::webrtc_video::RtpLine::new(OUR_VIDEO);
    // 600 kbit/s: paced at 187.5 kB/s.
    line.set_target_kbps(600);
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let fwd = tokio::spawn(forward_video(
        rx,
        Arc::new(MediaSocket::from(socket)),
        peer.local_addr().unwrap().into(),
        srtp,
        super::super::call_health::Kind::VideoSend,
        OUR_VIDEO,
        None,
        Some(line.clone()),
        None,
    ));
    // A 33 kB keyframe: 30 packets of 1100 bytes, handed over at once.
    for i in 0..30 {
        let mut p = rtp::encode(
            PT_H264_OFFER,
            line.take_seq(),
            90_000,
            OUR_VIDEO,
            &[0x65; 1088],
        );
        if i == 29 {
            p[1] |= 0x80;
        }
        tx.send(p).unwrap();
    }
    let handed = std::time::Instant::now();
    let mut buf = [0u8; 1500];
    let mut arrivals = Vec::new();
    // One deadline for them all: sender reports keep coming every second.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while arrivals.len() < 30 {
        let (n, _) = tokio::time::timeout_at(deadline, peer.recv_from(&mut buf))
            .await
            .expect("all 30 arrive")
            .unwrap();
        if buf[1] == 200 {
            continue;
        }
        peer_srtp.unprotect(&buf[..n]).unwrap();
        arrivals.push(handed.elapsed());
    }
    // The first 20 kB (19 packets) at once; the last ~64 ms later at the
    // pacing rate (unpaced, all 30 would take a millisecond or two).
    assert!(
        arrivals[0] < Duration::from_millis(50),
        "first {:?}",
        arrivals[0]
    );
    assert!(
        arrivals[18] - arrivals[0] < Duration::from_millis(20),
        "the allowance took {:?}",
        arrivals[18] - arrivals[0]
    );
    let spread = arrivals[29] - arrivals[0];
    assert!(
        spread >= Duration::from_millis(40) && spread <= Duration::from_millis(200),
        "keyframe spread over {spread:?}"
    );
    // A small frame, once the keyframe is out: at once.
    tokio::time::sleep(Duration::from_millis(50)).await;
    tx.send(rtp::encode(
        PT_H264_OFFER,
        line.take_seq(),
        93_000,
        OUR_VIDEO,
        &[0x41; 300],
    ))
    .unwrap();
    let handed = std::time::Instant::now();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    loop {
        let (n, _) = tokio::time::timeout_at(deadline, peer.recv_from(&mut buf))
            .await
            .expect("the small frame arrives")
            .unwrap();
        if buf[1] != 200 {
            peer_srtp.unprotect(&buf[..n]).unwrap();
            break;
        }
    }
    assert!(
        handed.elapsed() < Duration::from_millis(50),
        "small frame {:?}",
        handed.elapsed()
    );
    drop(tx);
    tokio::time::timeout(Duration::from_secs(5), fwd)
        .await
        .unwrap()
        .unwrap();
}

/// A NACK for a packet the camera sent brings it again on the line's RTX
/// stream (TASK-0921): the RTX SSRC and payload type, the original
/// sequence number first in its payload, the original payload after it.
/// A NACK for one never sent brings nothing.
#[cfg(feature = "video")]
#[tokio::test]
async fn a_nacked_packet_goes_again_on_the_rtx_stream() {
    let socket = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let peer = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let (ours, theirs) = (material(11), material(12));
    let srtp = Arc::new(Mutex::new(Some(
        srtp::SrtpStreams::new(&ours, &theirs).unwrap(),
    )));
    let mut peer_srtp = srtp::SrtpStreams::new(&theirs, &ours).unwrap();
    let line = super::super::webrtc_video::RtpLine::new(OUR_VIDEO);
    let resend = super::super::rtx::Resender::new(OUR_VIDEO);
    resend.set_payload_type(PT_H264_OFFER, Some(PT_RTX_OFFER));
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let fwd = tokio::spawn(forward_video(
        rx,
        Arc::new(MediaSocket::from(socket)),
        peer.local_addr().unwrap().into(),
        srtp,
        super::super::call_health::Kind::VideoSend,
        OUR_VIDEO,
        Some(super::super::send_bwe::shared(
            super::super::twcc::EXTENSION_ID,
        )),
        Some(line.clone()),
        Some(resend.clone()),
    ));
    let mut buf = [0u8; 1500];
    // Ten packets of a frame; the peer takes them all in.
    let mut sent = Vec::new();
    for i in 0..10u8 {
        let seq = line.take_seq();
        sent.push(seq);
        tx.send(rtp::encode(
            PT_H264_OFFER,
            seq,
            90_000,
            OUR_VIDEO,
            &[i; 500],
        ))
        .unwrap();
    }
    let mut media = 0;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while media < 10 {
        let (n, _) = tokio::time::timeout_at(deadline, peer.recv_from(&mut buf))
            .await
            .expect("the frame arrives")
            .unwrap();
        if buf[1] != 200 && rtp::decode(&peer_srtp.unprotect(&buf[..n]).unwrap()).is_ok() {
            media += 1;
        }
    }
    // The peer lost the fourth: its NACK reaches the line.
    resend.ask(&[sent[3], sent[3].wrapping_sub(500)]);
    // One deadline for it all: sender reports keep coming every second.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    let rtx = loop {
        let (n, _) = tokio::time::timeout_at(deadline, peer.recv_from(&mut buf))
            .await
            .expect("the retransmission")
            .unwrap();
        if buf[1] == 200 {
            continue;
        }
        let p = rtp::decode(&peer_srtp.unprotect(&buf[..n]).unwrap()).unwrap();
        if p.ssrc == OUR_VIDEO {
            continue;
        }
        break p;
    };
    assert_eq!(rtx.ssrc, OUR_VIDEO + 1);
    assert_eq!(rtx.payload_type, PT_RTX_OFFER);
    assert!(rtx.extension, "stamped for feedback, as media is");
    assert_eq!(
        u16::from_be_bytes([rtx.payload[0], rtx.payload[1]]),
        sent[3]
    );
    assert_eq!(rtx.payload[2..], [3u8; 500]);
    // Only the one kept: nothing else comes.
    assert!(
        tokio::time::timeout(Duration::from_millis(300), async {
            loop {
                let (n, _) = peer.recv_from(&mut buf).await.unwrap();
                if buf[1] != 200 {
                    break n;
                }
            }
        })
        .await
        .is_err()
    );
    let c = resend.counts();
    assert_eq!((c.asked, c.resent, c.missing), (2, 1, 1));
    drop(tx);
    tokio::time::timeout(Duration::from_secs(5), fwd)
        .await
        .unwrap()
        .unwrap();
}

/// TASK-1007: a new offer that moves a 1:1 call to a new session carries
/// the re-offers paced so far, as Teams counts its storm per call leg:
/// the new session holds the storm's next answer back as the old one did.
#[cfg(feature = "video")]
#[tokio::test]
async fn a_new_session_takes_the_reoffer_pace_of_the_one_it_replaces() {
    let (a, b) = video_pair().await;
    let storm = b.reoffer(Reoffer::Camera(true)).unwrap();
    b.take_reoffer_answer(&a.answer_reoffer(&storm).unwrap())
        .unwrap();
    let (paced_from, _) = super::super::reoffer_pace::PACE[0];
    for n in 1..=u64::from(paced_from) {
        a.answer_reoffer(&version_plus(&storm, n)).unwrap();
    }
    let next = version_plus(&storm, 100);
    assert!(!a.reoffer_hold(&next).is_zero());
    let (mut fresh, _other) = video_pair().await;
    assert!(fresh.reoffer_hold(&next).is_zero());
    fresh.take_reoffer_pace(&a);
    assert_eq!(fresh.reoffer_hold(&next), a.reoffer_hold(&next));
}

/// Our 1:1 offer with a data line: an answer that takes it bundled opens
/// the channel in the call's DTLS session; an answer turning it down, or
/// an offer of ours without one, opens nothing.
#[tokio::test]
async fn our_offers_data_line_opens_when_the_answer_takes_it() {
    let (la, lb) = (local(15, false).await, local(16, false).await);
    let offer_sdp = la.offer_sdp();
    let answer_sdp = lb.answer_sdp(&WebRtcOffer::parse(&offer_sdp).unwrap());
    let (a, b) = call(la, lb, &offer_sdp, &answer_sdp).await;
    let ours = with_data_offer(&offer_sdp, true, 4000);
    // Turned down (outside BUNDLE, so answered with port 0).
    let refused = b
        .answer_reoffer(&with_data_offer(&offer_sdp, false, 4000))
        .unwrap();
    a.open_answered_data_line(&ours, &refused);
    assert!(!a.send_real_time_text("hi"));
    // Taken, but for a data line we never offered.
    let taken = b.answer_reoffer(&ours).unwrap();
    a.open_answered_data_line(&offer_sdp, &taken);
    assert!(!a.send_real_time_text("hi"));
    // Taken: both ends of the channel are open.
    a.open_answered_data_line(&ours, &taken);
    assert!(a.send_real_time_text("hello"));
    assert!(b.send_real_time_text("hi"));
}

/// TASK-1131: the call's mute handed in by whoever starts it is what the
/// media prepared for it in that task takes (none handed in: its own).
#[tokio::test]
async fn the_media_prepared_for_a_call_takes_the_mute_handed_in() {
    let m = Arc::new(AtomicBool::new(false));
    let local = with_call_mute(m.clone(), LocalAudio::prepare())
        .await
        .unwrap();
    assert!(
        local.mute.as_ref().is_some_and(|l| Arc::ptr_eq(l, &m)),
        "the media didn't take the call's mute"
    );
    assert!(LocalAudio::prepare().await.unwrap().mute.is_none());
}

/// A call (A offered: placed, joined, moved, transferred, a consult; B
/// answered) whose `talker` side uses `mute` (set to `click` once both
/// sides are prepared, before they connect: a click while it rings or
/// connects), with a tone waiting in that side's mic before it connects.
/// The talker's devices and session, then the listener's.
#[cfg(feature = "audio")]
async fn call_with_mute(
    talker_answers: bool,
    mute: Arc<AtomicBool>,
    click: Option<bool>,
    n: u32,
) -> (WebRtcAudioSession, Devices, WebRtcAudioSession, Devices) {
    let (da, db) = (give_devices(), give_devices());
    let (mut la, mut lb) = (local(n, false).await, local(n + 1, false).await);
    if talker_answers {
        lb.mute = Some(mute.clone());
    } else {
        la.mute = Some(mute.clone());
    }
    let offer_sdp = la.offer_sdp();
    let answer_sdp = lb.answer_sdp(&WebRtcOffer::parse(&offer_sdp).unwrap());
    if let Some(c) = click {
        mute.store(c, Ordering::SeqCst);
    }
    let talker_mic = if talker_answers { &db.mic } else { &da.mic };
    for i in 0..5 {
        talker_mic.send(tone(i)).unwrap();
    }
    let (a, b) = call(la, lb, &offer_sdp, &answer_sdp).await;
    if talker_answers {
        (b, db, a, da)
    } else {
        (a, da, b, db)
    }
}

/// What the listener heard of the talker from the call's first packet on,
/// over 25 more frames of tone (none drained before).
#[cfg(feature = "audio")]
async fn heard_from_the_start(talker: &Devices, listener: &Devices) -> Vec<f64> {
    for i in 0..25 {
        talker.mic.send(tone(i)).unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    listener.speaker.try_iter().map(|f| rms(&f)).collect()
}

/// TASK-1131: muted while the call starts (a 1:1 call muted while it
/// rings, an answer muted while it connects), or started muted (a
/// transfer from a muted call, a join with the pre-join's mic off, a move
/// while muted): from its first packet on, nothing of the mic reaches the
/// other side, and the call says muted as the window does.
#[cfg(feature = "audio")]
#[tokio::test]
async fn a_call_muted_as_it_starts_sends_nothing_from_its_first_packet() {
    let mut n = 51;
    for talker_answers in [false, true] {
        for (start, click) in [(false, Some(true)), (true, None)] {
            let mute = Arc::new(AtomicBool::new(start));
            let (s, dt, _l, dl) = call_with_mute(talker_answers, mute, click, n).await;
            n += 2;
            assert!(
                s.is_muted(),
                "the call isn't muted (answers: {talker_answers}, start {start})"
            );
            let levels = heard_from_the_start(&dt, &dl).await;
            assert!(
                levels.iter().all(|&l| l < 500.0),
                "heard while muted (answers: {talker_answers}, start {start}): {levels:?}"
            );
        }
    }
}

/// TASK-1131: a click between the media coming up and the call reaching
/// the window's slot (its acknowledgement still on its way) goes through
/// the call's own mute: silent at once.
#[cfg(feature = "audio")]
#[tokio::test]
async fn a_click_after_the_media_is_up_silences_it_at_once() {
    let mute = Arc::new(AtomicBool::new(false));
    let (_s, dt, _l, dl) = call_with_mute(false, mute.clone(), None, 61).await;
    hear_tone(&dt.mic, &dl.speaker).await;
    mute.store(true, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(60)).await;
    while dl.speaker.try_recv().is_ok() {}
    let levels = heard_from_the_start(&dt, &dl).await;
    assert!(
        levels.iter().all(|&l| l < 500.0),
        "heard after the click: {levels:?}"
    );
}

/// TASK-1131: unmuted all along, the call is heard from its first packet
/// (the tone waiting before it connected included): the fix silences no
/// one who isn't muted.
#[cfg(feature = "audio")]
#[tokio::test]
async fn a_call_unmuted_as_it_starts_is_heard_from_its_first_packet() {
    let mut n = 63;
    for talker_answers in [false, true] {
        let mute = Arc::new(AtomicBool::new(false));
        let (s, dt, _l, dl) = call_with_mute(talker_answers, mute, None, n).await;
        n += 2;
        assert!(!s.is_muted());
        let levels = heard_from_the_start(&dt, &dl).await;
        let first = levels.iter().position(|&l| l > 1000.0);
        assert!(
            first.is_some_and(|i| i < 10),
            "not heard from the start (answers: {talker_answers}): {levels:?}"
        );
    }
}
