// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! When the video sender makes keyframes (TASK-0922): at the start, on a
//! request, and otherwise only at a safety interval that is long on a 1:1
//! line that resends.

use super::*;
use std::time::{Duration, Instant};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// What a gate is asked: `(ms, true)` a request, `(ms, false)` a frame.
/// The times at which it makes a keyframe, as the sender's loop does.
fn replay(events: &[(u64, bool)], coalesce: bool, interval: Duration) -> Vec<u64> {
    let t0 = Instant::now();
    let mut g = KeyframeGate::default();
    let mut made = Vec::new();
    // The first frame is a keyframe, as an encoder's start is.
    g.made(t0);
    made.push(0);
    for &(at, request) in events {
        let now = t0 + ms(at);
        if request {
            g.request(now, coalesce);
        }
        if g.due(now, interval) {
            g.made(now);
            made.push(at);
        }
    }
    made
}

/// A frame every 20 ms from `from` to `to`, and the requests among them.
fn frames_and_requests(from: u64, to: u64, requests: &[u64]) -> Vec<(u64, bool)> {
    let mut ev = Vec::new();
    for t in (from..=to).step_by(20) {
        for _ in requests
            .iter()
            .filter(|&&r| r > t.saturating_sub(20) && r <= t)
        {
            ev.push((t, true));
        }
        ev.push((t, false));
    }
    ev
}

const LONG: Duration = Duration::from_secs(10);
const SHORT: Duration = Duration::from_secs(2);

#[test]
fn a_resending_one_to_one_line_puts_a_keyframe_every_10_s_the_rest_every_2_s() {
    assert_eq!(keyframe_interval(true), LONG);
    assert_eq!(keyframe_interval(false), SHORT);
}

#[test]
fn a_request_is_answered_at_once_and_a_second_in_the_window_when_it_is_over() {
    // At 0 (made at the start), a request at 400 ms: a keyframe at ~500.
    let ev = frames_and_requests(20, 1200, &[400]);
    let made = replay(&ev, true, LONG);
    assert_eq!(made.len(), 2, "{made:?}");
    assert!((500..=520).contains(&made[1]), "{made:?}");
    // Not held back when there is no keyframe in the window.
    let ev = frames_and_requests(20, 2000, &[1000]);
    let made = replay(&ev, true, LONG);
    assert_eq!(made, vec![0, 1000]);
}

#[test]
fn a_teams_burst_of_five_requests_gets_three_keyframes() {
    // Requests at 0, 200 … 800: the start's keyframe answers the first,
    // one at the end of its window the next two, one at the end of that
    // window the last two.
    let ev = frames_and_requests(20, 3000, &[200, 400, 600, 800]);
    let made = replay(&ev, true, LONG);
    assert_eq!(made.len(), 3, "{made:?}");
    assert!((500..=520).contains(&made[1]), "{made:?}");
    assert!((1000..=1040).contains(&made[2]), "{made:?}");
}

#[test]
fn a_request_just_after_a_held_keyframe_is_held_not_dropped() {
    // A request at 400 is held to ~500; one 100 ms after that keyframe (it
    // may have been lost) gets the next at the end of its window.
    let ev = frames_and_requests(20, 3000, &[400, 620]);
    let made = replay(&ev, true, LONG);
    assert_eq!(made.len(), 3, "{made:?}");
    assert!((500..=520).contains(&made[1]), "{made:?}");
    assert!(
        made[2] >= made[1] + 500 && made[2] <= made[1] + 520,
        "{made:?}"
    );
}

#[test]
fn a_request_after_the_window_is_answered_again() {
    let ev = frames_and_requests(20, 5000, &[200, 3000]);
    let made = replay(&ev, true, LONG);
    assert_eq!(made.len(), 3, "{made:?}");
    assert_eq!(made[2], 3000);
}

#[test]
fn without_coalescing_every_request_is_answered_at_once() {
    // A meeting, a line without RTX, a processor's call.
    let ev = frames_and_requests(20, 2000, &[100, 200, 300, 400, 500]);
    let made = replay(&ev, false, LONG);
    assert_eq!(made, vec![0, 100, 200, 300, 400, 500]);
}

#[test]
fn only_a_peer_to_peer_line_that_resends_coalesces() {
    assert!(coalesces(true, true));
    assert!(!coalesces(true, false), "no RTX: a keyframe is the repair");
    assert!(!coalesces(false, true), "a meeting or a processor's call");
    assert!(!coalesces(false, false));
}

#[test]
fn a_request_waits_for_a_keyframe_that_failed_to_be_made() {
    // `made` is only called for a keyframe that went out: a frame that
    // failed to encode leaves the request (and the window) as they were.
    let t0 = Instant::now();
    let mut g = KeyframeGate::default();
    g.made(t0);
    g.request(t0 + ms(1000), true);
    assert!(g.due(t0 + ms(1000), LONG));
    // The encode failed: no `made`; the next frame asks again.
    assert!(g.due(t0 + ms(1020), LONG));
    g.made(t0 + ms(1040));
    assert!(!g.due(t0 + ms(1060), LONG));
}

#[test]
fn the_safety_interval_is_by_the_clock_not_by_frames() {
    // A still screen repeated once a second: 10 frames in 10 s.
    let ev: Vec<(u64, bool)> = (1..=12).map(|s| (s * 1000, false)).collect();
    assert_eq!(replay(&ev, true, LONG), vec![0, 10_000]);
    assert_eq!(
        replay(&ev, false, SHORT),
        vec![0, 2000, 4000, 6000, 8000, 10_000, 12_000]
    );
}

#[test]
fn the_interval_follows_the_line_when_rtx_comes_or_goes() {
    // The sender asks `keyframe_interval` of the line's state at each
    // frame: 10 s while RTX is on (nothing at 2 s), 2 s once it is gone.
    let t0 = Instant::now();
    let mut g = KeyframeGate::default();
    g.made(t0);
    assert!(!g.due(t0 + ms(2500), keyframe_interval(true)));
    assert!(g.due(t0 + ms(2500), keyframe_interval(false)), "RTX lost");
    // And back: made at 2.5 s, the next at 12.5 s.
    g.made(t0 + ms(2500));
    assert!(!g.due(t0 + ms(5000), keyframe_interval(true)), "RTX gained");
    assert!(g.due(t0 + ms(12_500), keyframe_interval(true)));
}

const PROCESSOR: &str = "v=0\r\na=group:BUNDLE audio_0 video_1 data_2\r\nm=audio 5 RTP/SAVP 102\r\na=x-ssrc-range:20725-20725\r\na=x-source-streamid:1\r\na=mid:audio_0\r\nm=video 5 RTP/SAVP 107\r\na=x-ssrc-range:20726-20825\r\na=x-source-streamid:2\r\na=mid:video_1\r\nm=x-data 5 RTP/SAVP 127\r\na=x-ssrc-range:20826-20925\r\na=mid:data_2\r\n";
/// Teams desktop's peer-to-peer 1:1 offer (trimmed): 100 SSRCs for its
/// video line, RTX at +50, no stream ids.
const PEER: &str = "v=0\r\nm=audio 3480 RTP/SAVP 109\r\na=x-ssrc-range:40829-40829\r\na=mid:audio_0\r\nm=video 3480 RTP/SAVP 119 100\r\na=x-ssrc-range:40830-40929\r\na=ssrc-group:FID 40830 40880\r\na=rtpmap:100 rtx/90000\r\na=mid:video_1\r\nm=x-data 5 RTP/SAVP 127\r\na=x-ssrc-range:60926-61025\r\na=mid:data_2\r\n";

#[test]
fn a_media_processors_offer_is_told_from_a_peers() {
    use super::super::webrtc_audio::looks_like_media_processor as looks;
    assert!(looks(PROCESSOR), "its lines name their streams");
    assert!(looks(&PEER.replace(
        "a=mid:video_1",
        "a=x-source-streamid:5\r\na=mid:video_1"
    )));
    assert!(!looks(PEER), "Teams desktop's 1:1 offer, 100 SSRCs and all");
    assert!(
        !looks(&PEER.replace("a=x-ssrc-range:40830-40929", "a=x-ssrc-range:8-9")),
        "a peer's video line with its RTX stream"
    );
    assert!(!looks(""));
}

#[test]
fn a_session_made_from_a_processors_offer_is_not_peer_to_peer() {
    use super::super::webrtc_audio::looks_like_media_processor as looks;
    // A 1:1 call escalated to a group call by a newOffer without
    // fromMixer: not marked a meeting, but the offer is the processor's.
    assert!(!SendControl::for_call(false, looks(PROCESSOR)).peer_to_peer);
    assert!(SendControl::for_call(false, looks(PEER)).peer_to_peer);
    assert!(!SendControl::for_call(true, false).peer_to_peer);
}

#[test]
fn a_relayed_one_to_one_keeps_the_one_to_one_rate() {
    // Only the keyframes go by the processor's offer: the camera's rate
    // stays a 1:1 call's, floored (EstimateCap) and held to its size.
    let relayed = SendControl::for_call(false, true);
    assert!(relayed.one_to_one && !relayed.peer_to_peer);
    let mut cap = EstimateCap::for_sender(Some(&relayed));
    assert_eq!(
        cap.apply(600, 608_000),
        600,
        "floored at a low first estimate"
    );
    let mut meeting = EstimateCap::for_sender(Some(&SendControl::for_call(true, true)));
    assert_eq!(meeting.apply(600, 608_000), 462);
    assert!(!SendControl::for_call(true, true).one_to_one);
}

/// A sender on a line made as a call makes it, fed 30 fps of a moving
/// picture; what it sent comes out as access units.
struct Rig {
    keyframe: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    frames: Option<mpsc::Sender<super::super::camera::YuvFrame>>,
    packets: tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>,
    line: Arc<RtpLine>,
    thread: Option<std::thread::JoinHandle<()>>,
    depacketizer: Depacketizer,
    shift: u8,
}

const W: u32 = 128;
const H: u32 = 96;

impl Rig {
    fn new(meeting: bool, resending: bool, repeat: Option<Duration>) -> Self {
        let (frames, rx) = mpsc::channel();
        let (tx, packets) = tokio::sync::mpsc::unbounded_channel();
        let line = RtpLine::new(0x1234_5678);
        line.set_resending(resending);
        let rig_line = line.clone();
        let keyframe = Arc::new(AtomicBool::new(true));
        let stop = Arc::new(AtomicBool::new(false));
        let (k, s) = (keyframe.clone(), stop.clone());
        let cfg = SendConfig {
            fps: 30,
            kbps: 300,
            estimated_kbps: 300,
            preview: None,
            repeat,
            health: super::super::call_health::Kind::ShareSend,
            effects: false,
            avatar: false,
        };
        let thread = std::thread::spawn(move || {
            send_loop(
                rx,
                RtpOut {
                    tx,
                    pt: 102,
                    line,
                    bwe: None,
                },
                &s,
                &k,
                cfg,
                Some(SendControl::for_call(meeting, false)),
            );
        });
        Self {
            keyframe,
            stop,
            frames: Some(frames),
            line: rig_line,
            packets,
            thread: Some(thread),
            depacketizer: Depacketizer::default(),
            shift: 0,
        }
    }

    /// Feed one frame, then wait a frame time.
    fn frame(&mut self) {
        self.shift = self.shift.wrapping_add(3);
        let mut data = vec![128u8; (W * H * 3 / 2) as usize];
        for y in 0..H as usize {
            for x in 0..W as usize {
                data[y * W as usize + x] = ((x * 2) as u8).wrapping_add(self.shift);
            }
        }
        let f = super::super::camera::YuvFrame {
            width: W,
            height: H,
            data,
        };
        self.frames.as_ref().unwrap().send(f).unwrap();
        std::thread::sleep(ms(34));
    }

    fn run(&mut self, d: Duration) {
        let end = Instant::now() + d;
        while Instant::now() < end {
            self.frame();
        }
    }

    /// Keyframes (access units) sent since the last call.
    fn keyframes(&mut self) -> usize {
        let mut n = 0;
        while let Ok(p) = self.packets.try_recv() {
            let v = VideoPacket {
                payload: p[12..].to_vec(),
                marker: p[1] & 0x80 != 0,
                seq: u16::from_be_bytes([p[2], p[3]]),
                timestamp: 0,
                ssrc: 1,
            };
            if let Output::AccessUnit(_, true) = self.depacketizer.push(&v) {
                n += 1;
            }
        }
        n
    }

    /// Feed frames until `n` keyframes have come out (at most 10 s); how
    /// many did.
    fn wait_for_keyframes(&mut self, n: usize) -> usize {
        let end = Instant::now() + Duration::from_secs(10);
        let mut got = 0;
        while got < n && Instant::now() < end {
            self.frame();
            got += self.keyframes();
        }
        got
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.frames = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Real time on a loaded machine: what is asserted holds however slowly
/// the sender gets its frames (the clock rules, not a frame count), and the
/// timing of requests is in the gate's tests above.
#[test]
fn a_resending_line_makes_no_keyframe_without_a_request_and_one_for_a_request() {
    let mut rig = Rig::new(false, true, None);
    rig.run(ms(2600));
    // The start's, and not one more: a 2 s interval would have made one.
    assert_eq!(rig.keyframes(), 1);
    rig.keyframe.store(true, Ordering::Relaxed);
    assert_eq!(rig.wait_for_keyframes(1), 1);
}

#[test]
fn a_meeting_and_a_line_without_rtx_keep_a_keyframe_every_2_s() {
    for (meeting, resending) in [(true, true), (false, false)] {
        let mut rig = Rig::new(meeting, resending, None);
        rig.run(ms(4500));
        assert!(rig.keyframes() >= 2, "meeting {meeting} rtx {resending}");
    }
}

#[test]
fn a_still_screen_gets_its_keyframes_on_the_clock() {
    // One picture, repeated every 300 ms (about 4 frames a second): a
    // period of 2 s counted in frames would be 15 s.
    let mut rig = Rig::new(false, false, Some(ms(300)));
    rig.frame();
    std::thread::sleep(ms(4500));
    assert!(rig.keyframes() >= 2);
}

#[test]
fn a_line_that_loses_rtx_gets_the_short_interval_and_one_that_gains_it_the_long() {
    let mut rig = Rig::new(false, true, None);
    rig.run(ms(500));
    rig.keyframes();
    rig.line.set_resending(false);
    rig.run(ms(3500));
    assert!(rig.keyframes() >= 1, "RTX lost: a keyframe within 2 s");

    let mut rig = Rig::new(false, false, None);
    rig.run(ms(500));
    rig.keyframes();
    rig.line.set_resending(true);
    rig.run(ms(3000));
    assert_eq!(rig.keyframes(), 0, "RTX gained: none at 2 s");
}

#[test]
fn every_request_of_a_line_without_rtx_and_of_a_meeting_is_answered() {
    for (meeting, resending) in [(false, false), (true, true), (true, false)] {
        let mut rig = Rig::new(meeting, resending, None);
        rig.run(ms(300));
        rig.keyframes();
        // Each request waits for its keyframe, so a slow machine does
        // not merge two.
        for i in 0..3 {
            rig.keyframe.store(true, Ordering::Relaxed);
            assert_eq!(
                rig.wait_for_keyframes(1),
                1,
                "request {i}, meeting {meeting} rtx {resending}"
            );
        }
    }
}
