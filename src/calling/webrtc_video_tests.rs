// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The video sender's loop fed synthetic frames (no camera), its RTP
//! decoded back through the receiver's thread, and the receiver's
//! keyframe and implicit-mask paths; and scaling a camera frame.

use super::*;
use std::time::{Duration, Instant};

const W: u32 = 64;
const H: u32 = 48;

/// An I420 frame: a diagonal luma ramp shifted by `n`, grey chroma.
fn frame(n: u8, w: u32, h: u32) -> super::super::camera::YuvFrame {
    let (wu, hu) = (w as usize, h as usize);
    let mut data = vec![128u8; wu * hu * 3 / 2];
    for y in 0..hu {
        for x in 0..wu {
            data[y * wu + x] = ((x + y) as u8).wrapping_mul(2).wrapping_add(n);
        }
    }
    super::super::camera::YuvFrame {
        width: w,
        height: h,
        data,
    }
}

const TEST_CFG: SendConfig = SendConfig {
    fps: 15,
    kbps: 300,
    estimated_kbps: 300,
    preview: Some("test-video-preview"),
    repeat: Some(Duration::from_millis(300)),
    health: super::super::call_health::Kind::VideoSend,
    effects: false,
    avatar: false,
};

/// The sender's loop on its own thread, as the camera's sender runs it.
struct Sender {
    frames: Option<mpsc::SyncSender<super::super::camera::YuvFrame>>,
    out: tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>,
    stop: Arc<AtomicBool>,
    keyframe: Arc<AtomicBool>,
    control: Arc<SendControl>,
    thread: Option<std::thread::JoinHandle<()>>,
}

fn start_sender(cfg: SendConfig, ssrc: u32) -> Sender {
    let (ftx, frx) = mpsc::sync_channel(4);
    let (otx, out) = tokio::sync::mpsc::unbounded_channel();
    let stop = Arc::new(AtomicBool::new(false));
    let keyframe = Arc::new(AtomicBool::new(true));
    let control = Arc::new(SendControl::default());
    let thread = {
        let (stop, keyframe, control) = (stop.clone(), keyframe.clone(), control.clone());
        std::thread::spawn(move || {
            send_loop(
                frx,
                RtpOut {
                    tx: otx,
                    pt: 107,
                    line: RtpLine::new(ssrc),
                    bwe: None,
                },
                &stop,
                &keyframe,
                cfg,
                Some(control),
            );
        })
    };
    Sender {
        frames: Some(ftx),
        out,
        stop,
        keyframe,
        control,
        thread: Some(thread),
    }
}

impl Sender {
    /// Sends a frame and waits (up to five seconds) for its access unit's
    /// packets (the one marked last).
    fn frame(&mut self, f: super::super::camera::YuvFrame) -> Vec<Vec<u8>> {
        // Past the pacing gap (a little under 1/15 s).
        std::thread::sleep(Duration::from_millis(70));
        self.frames.as_ref().unwrap().send(f).unwrap();
        self.access_unit()
    }

    fn access_unit(&mut self) -> Vec<Vec<u8>> {
        let mut packets = Vec::new();
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            match self.out.try_recv() {
                Ok(p) => {
                    let last = p[1] & 0x80 != 0;
                    packets.push(p);
                    if last {
                        return packets;
                    }
                }
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        panic!("no access unit ({} packets)", packets.len());
    }

    fn finish(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.frames = None;
        self.thread.take().unwrap().join().unwrap();
    }
}

fn video_packet(rtp: &[u8]) -> VideoPacket {
    VideoPacket {
        payload: rtp[12..].to_vec(),
        marker: rtp[1] & 0x80 != 0,
        seq: u16::from_be_bytes([rtp[2], rtp[3]]),
        timestamp: u32::from_be_bytes([rtp[4], rtp[5], rtp[6], rtp[7]]),
        ssrc: 0,
    }
}

/// Decodes an access unit's RTP packets: (width, height, whether IDR).
fn decode(
    depack: &mut Depacketizer,
    dec: &mut super::super::codec::H264Decoder,
    packets: &[Vec<u8>],
) -> Option<(u32, u32, bool)> {
    for p in packets {
        if let Output::AccessUnit(au, idr) = depack.push(&video_packet(p)) {
            // The decoder takes NAL units; split the access unit at its
            // start codes.
            let mut last = None;
            for nal in split_annex_b(&au) {
                if let Some(f) = dec.decode(&nal).unwrap() {
                    last = Some((f.width, f.height, idr));
                }
            }
            return last;
        }
    }
    None
}

fn split_annex_b(au: &[u8]) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut i = 0;
    let mut start = None;
    while i + 4 <= au.len() {
        if au[i..i + 4] == START {
            if let Some(s) = start {
                out.push(au[s..i].to_vec());
            }
            start = Some(i + 4);
            i += 4;
        } else {
            i += 1;
        }
    }
    if let Some(s) = start {
        out.push(au[s..].to_vec());
    }
    out
}

#[test]
fn the_sender_encodes_frames_paces_them_and_follows_the_processors_limits() {
    let mut tx = start_sender(TEST_CFG, 0xC0FE);
    let mut depack = Depacketizer::default();
    let mut dec = super::super::codec::H264Decoder::new().unwrap();

    // The first frame: a keyframe, decodable, on our SSRC and payload
    // type; the preview of what we send is published.
    let au = tx.frame(frame(0, W, H));
    assert!(au.iter().all(|p| p[1] & 0x7f == 107));
    assert!(au.iter().all(|p| p[8..12] == 0xC0FEu32.to_be_bytes()));
    assert_eq!(decode(&mut depack, &mut dec, &au), Some((W, H, true)));
    assert!(!tx.keyframe.load(Ordering::Relaxed));
    let preview = super::super::frames::latest("test-video-preview").unwrap();
    assert_eq!((preview.width, preview.height), (W, H));

    // The next one follows on: one timestamp, sequence numbers on.
    let next = tx.frame(frame(4, W, H));
    let seq = |p: &Vec<u8>| u16::from_be_bytes([p[2], p[3]]);
    assert_eq!(seq(&next[0]), seq(au.last().unwrap()).wrapping_add(1));
    let ts: Vec<&[u8]> = next.iter().map(|p| &p[4..8]).collect();
    assert!(ts.windows(2).all(|w| w[0] == w[1]));
    assert_ne!(au[0][4..8].to_vec(), next[0][4..8].to_vec());
    assert_eq!(decode(&mut depack, &mut dec, &next), Some((W, H, false)));

    // A keyframe asked for (a PLI) comes next.
    tx.keyframe.store(true, Ordering::Relaxed);
    let key = tx.frame(frame(8, W, H));
    assert_eq!(decode(&mut depack, &mut dec, &key).map(|d| d.2), Some(true));

    // A frame too short for its size is skipped: nothing goes out.
    let mut short = frame(0, W, H);
    short.data.truncate(100);
    std::thread::sleep(Duration::from_millis(70));
    tx.frames.as_ref().unwrap().send(short).unwrap();

    // Nothing new: the last picture is sent again (a still screen).
    let again = tx.access_unit();
    assert!(!again.is_empty());
    assert_eq!(
        decode(&mut depack, &mut dec, &again).map(|d| (d.0, d.1)),
        Some((W, H))
    );

    // The processor asks for at most 4 macroblocks a frame: the picture
    // shrinks to fit (a new encoder, so a keyframe).
    tx.control.set(SendLimits {
        max_fs: 4,
        max_kbps: 100,
        max_fps: 10,
        max_mbps: 0,
        fps_cap: 0,
    });
    // The loop takes new limits up from its next frame on: two frames,
    // decoded in turn by a decoder that starts at the small keyframe.
    std::thread::sleep(Duration::from_millis(40));
    let first = tx.frame(frame(12, W, H));
    std::thread::sleep(Duration::from_millis(40));
    let second = tx.frame(frame(13, W, H));
    let mut depack2 = Depacketizer::default();
    let mut dec2 = super::super::codec::H264Decoder::new().unwrap();
    let d1 = decode(&mut depack2, &mut dec2, &first);
    let (w, h, idr) = decode(&mut depack2, &mut dec2, &second).expect("the small picture");
    assert!(idr || d1.is_some_and(|d| d.2 && (d.0, d.1) == (w, h)));
    assert!(w.div_ceil(16) * h.div_ceil(16) <= 4, "{w}x{h}");
    // A new bitrate at the same size and rate is set in place: no
    // keyframe.
    tx.control.set(SendLimits {
        max_fs: 4,
        max_kbps: 80,
        max_fps: 10,
        max_mbps: 0,
        fps_cap: 0,
    });
    std::thread::sleep(Duration::from_millis(60));
    let same = tx.frame(frame(16, W, H));
    assert_eq!(
        decode(&mut depack2, &mut dec2, &same).map(|d| d.2),
        Some(false)
    );
    tx.finish();
}

#[test]
fn the_sender_ends_when_its_source_or_receiver_goes() {
    // The frames' sender dropped: the loop returns.
    let mut tx = start_sender(TEST_CFG, 1);
    tx.frames = None;
    tx.thread.take().unwrap().join().unwrap();
    // The RTP receiver dropped: the loop returns at the next frame.
    let tx = start_sender(TEST_CFG, 2);
    let Sender {
        frames,
        out,
        thread,
        ..
    } = tx;
    drop(out);
    frames.as_ref().unwrap().send(frame(0, W, H)).unwrap();
    thread.unwrap().join().unwrap();
}

#[test]
fn the_receiver_decodes_what_the_sender_sends_and_publishes_it() {
    let mut tx = start_sender(TEST_CFG, 0xBEEF);
    let rx = VideoReceiver::start("test-video-rx");
    assert_eq!(rx.key(), "test-video-rx");
    // It wants a keyframe from the start (it may join mid-stream).
    assert!(rx.keyframe_wanted.load(Ordering::Relaxed));
    let au = tx.frame(frame(0, W, H));
    for p in &au {
        rx.push(video_packet(p));
    }
    let until = Instant::now() + Duration::from_secs(5);
    while super::super::frames::latest("test-video-rx").is_none() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    let f = super::super::frames::latest("test-video-rx").expect("a decoded frame");
    assert_eq!((f.width, f.height), (W, H));
    assert_eq!(f.rgba().len(), (W * H * 4) as usize);
    // Kept as the decoder's planes (converted on the GPU when drawn).
    assert!(f.yuv().is_some_and(|y| !y.alpha));
    assert!(!rx.keyframe_wanted.load(Ordering::Relaxed));

    // A packet lost from the next frame: once the frames after it are
    // past the reorder wait, it asks for a keyframe again.
    for t in 4..14 {
        for p in tx.frame(frame(t, W, H)).iter().map(|p| video_packet(p)) {
            let mut p = p;
            p.seq = p.seq.wrapping_add(5);
            rx.push(p);
        }
    }
    let until = Instant::now() + Duration::from_secs(5);
    while !rx.keyframe_wanted.load(Ordering::Relaxed) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(rx.keyframe_wanted.load(Ordering::Relaxed));
    tx.finish();
    // Dropping the receiver takes its frames down.
    drop(rx);
    assert!(super::super::frames::latest("test-video-rx").is_none());
}

#[test]
fn a_presenters_camera_decodes_with_its_implicit_mask() {
    let mut tx = start_sender(TEST_CFG, 7);
    super::super::frames::set_implicit_mask("test-video-masked", true);
    let rx = VideoReceiver::start("test-video-masked");
    // A dark left half (background, cleared) and a bright right half.
    let mut f = frame(0, W, H);
    for y in 0..H as usize {
        for x in 0..W as usize {
            f.data[y * W as usize + x] = if x < W as usize / 2 { 5 } else { 200 };
        }
    }
    for p in &tx.frame(f) {
        rx.push(video_packet(p));
    }
    let until = Instant::now() + Duration::from_secs(5);
    while super::super::frames::latest("test-video-masked").is_none() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    let got = super::super::frames::latest("test-video-masked").expect("a decoded frame");
    // Planes with an alpha plane; RGBA on demand.
    assert!(got.yuv().is_some_and(|y| y.alpha));
    let rgba = got.rgba();
    let alpha = |x: usize, y: usize| rgba[(y * W as usize + x) * 4 + 3];
    assert_eq!(alpha(4, H as usize / 2), 0, "the background clears");
    assert_eq!(alpha(W as usize - 4, H as usize / 2), 255);
    super::super::frames::set_implicit_mask("test-video-masked", false);
    tx.finish();
}

#[test]
fn senders_say_when_they_ended_and_keyframes_are_requested_by_fir_too() {
    // A FIR (RFC 5104) naming our SSRC in its FCI.
    let mut fir = vec![0x84, 206, 0, 4];
    fir.extend_from_slice(&1u32.to_be_bytes());
    fir.extend_from_slice(&0u32.to_be_bytes());
    fir.extend_from_slice(&42u32.to_be_bytes());
    fir.extend_from_slice(&[3, 0, 0, 0]);
    assert!(wants_keyframe(&fir, 42));
    assert!(!wants_keyframe(&fir, 43));
    // A PLI naming no media source asks everyone.
    assert!(wants_keyframe(&pli(1, 0), 99));
    // A length running past the end stops the scan.
    let mut bad = pli(1, 42);
    bad[3] = 9;
    assert!(!wants_keyframe(&bad, 42));
    assert_eq!(capture_format(None), (SEND_W, SEND_H, 30));
    assert_eq!(
        capture_format(Some(super::super::camera::AVATAR_DEVICE)),
        (AVATAR_W, AVATAR_H, 30)
    );
    set_screen_motion(true);
    assert!(screen_motion());
    set_screen_motion(false);
}

// Scaling a camera frame (scale_plane, halve_plane, scale_i420).

/// A plane of `w`x`h` with a pattern that isn't flat (a slanted ramp).
fn ramp(w: usize, h: usize) -> Vec<u8> {
    (0..w * h)
        .map(|i| ((i % w) * 7 + (i / w) * 3) as u8)
        .collect()
}

#[test]
fn a_plane_kept_at_its_size_is_unchanged() {
    let src = ramp(40, 24);
    let mut out = Vec::new();
    scale_plane(&src, 40, 24, 40, 24, &mut out);
    assert_eq!(out, src);
}

#[test]
fn a_flat_plane_stays_flat_at_any_size() {
    for (w, h, nw, nh) in [
        (64, 48, 20, 14),
        (64, 48, 31, 9),
        (16, 8, 50, 30),
        (8, 8, 1, 1),
    ] {
        let mut out = Vec::new();
        scale_plane(&vec![77u8; w * h], w, h, nw, nh, &mut out);
        assert_eq!(out.len(), nw * nh);
        assert!(out.iter().all(|&v| v == 77), "{w}x{h} -> {nw}x{nh}");
    }
}

#[test]
fn halving_is_the_mean_of_each_two_by_two_block() {
    // 4x2 -> 2x1: the 2x2 means (rounded), no bilinear on top.
    let src = [0u8, 2, 10, 20, 4, 6, 30, 41];
    let mut out = Vec::new();
    scale_plane(&src, 4, 2, 2, 1, &mut out);
    assert_eq!(out, [3, 25]);
}

#[test]
fn a_ramp_keeps_its_ends_and_order_when_scaled() {
    // A row from 0 to 255 shrunk and stretched: its order and ends stay.
    let row: Vec<u8> = (0..=255).map(|v| v as u8).collect();
    for nw in [7usize, 100, 300] {
        let mut out = Vec::new();
        scale_plane(&row, 256, 1, nw, 1, &mut out);
        assert!(out.windows(2).all(|p| p[0] <= p[1]), "{nw}: {out:?}");
        assert!(out[0] < 20 && out[nw - 1] > 235, "{nw}: {out:?}");
    }
}

#[test]
fn an_i420_frame_scales_each_plane_on_its_own() {
    let (w, h, nw, nh) = (32usize, 16usize, 12usize, 6usize);
    let mut frame = vec![50u8; w * h];
    frame.extend(vec![100u8; w * h / 4]);
    frame.extend(vec![200u8; w * h / 4]);
    let out = scale_i420(&frame, w as u32, h as u32, nw as u32, nh as u32);
    assert_eq!(out.len(), nw * nh * 3 / 2);
    let (y, c) = out.split_at(nw * nh);
    let (u, v) = c.split_at(nw * nh / 4);
    assert!(y.iter().all(|&p| p == 50));
    assert!(u.iter().all(|&p| p == 100));
    assert!(v.iter().all(|&p| p == 200));
}

#[test]
fn one_to_one_camera_keeps_the_fixed_rate_while_the_estimate_is_at_its_start() {
    let mut cap = EstimateCap::new(true);
    // The estimate stuck at its 608 kbit/s start: (608 - 64) * 0.85 is
    // about 462 kbit/s, below the fixed 600.
    for _ in 0..3 {
        assert_eq!(cap.apply(SEND_KBPS, 608_000), SEND_KBPS);
    }
    // No estimate at all: the fixed rate too.
    assert_eq!(cap.apply(SEND_KBPS, 0), SEND_KBPS);
}

#[test]
fn one_to_one_camera_follows_the_estimate_once_it_has_been_above_the_floor() {
    let mut cap = EstimateCap::new(true);
    assert_eq!(cap.apply(SEND_KBPS, 608_000), SEND_KBPS);
    // 1 Mbit/s: (1000 - 64) * 0.85 = 795 kbit/s, above 600; the camera's
    // own target still bounds it.
    assert_eq!(cap.apply(SEND_KBPS, 1_000_000), SEND_KBPS);
    // Back down: now it follows, below the fixed rate.
    assert_eq!(cap.apply(SEND_KBPS, 608_000), 462);
    assert_eq!(cap.apply(SEND_KBPS, 300_000), 200);
    // The cap never goes under 50 kbit/s.
    assert_eq!(cap.apply(SEND_KBPS, 70_000), 50);
    // A higher target (a share) is bounded by the estimate once above.
    assert_eq!(cap.apply(1500, 1_000_000), 795);
}

#[test]
fn one_to_one_screen_share_keeps_its_rate_while_the_estimate_is_stuck() {
    let mut cap = EstimateCap::new(true);
    // A share (1500 kbit/s) is application-limited and never lifts the estimate off its start.
    for _ in 0..3 {
        assert_eq!(cap.apply(1500, 608_000), 1500);
    }
    // Above its own rate (about 1.8 Mbit/s): it follows the estimate.
    assert_eq!(cap.apply(1500, 2_000_000), 1500);
    assert_eq!(cap.apply(1500, 1_000_000), 795);
}

#[test]
fn meeting_camera_follows_the_estimate_from_the_start() {
    let mut cap = EstimateCap::new(false);
    assert_eq!(cap.apply(SEND_KBPS, 608_000), 462);
    assert_eq!(cap.apply(SEND_KBPS, 0), SEND_KBPS);
}

/// MS-H264PF's frame rate table (7.5, 12.5, 15, 25, 30, 50, 60): each
/// rate goes to the index of the nearest entry.
#[test]
fn frame_rates_take_their_ms_h264pf_table_index() {
    for (fps, index) in [
        (0, 0),
        (7, 0),
        (9, 0),
        (10, 1),
        (13, 1),
        (14, 2),
        (15, 2),
        (20, 2),
        (21, 3),
        (25, 3),
        (27, 3),
        (28, 4),
        (30, 4),
        (40, 4),
        (41, 5),
        (50, 5),
        (55, 5),
        (56, 6),
        (60, 6),
        (120, 6),
    ] {
        assert_eq!(fps_index(fps), index, "{fps} fps");
    }
}

/// Every H.264 level's limits are Table A-1's (macroblocks a second and a
/// frame, MaxBR in kbit/s), level 1b's too; the frame no larger than we
/// send, and a peer's max-fps (15 here) holding the rate.
#[test]
fn each_level_gives_table_a1s_limits() {
    let largest = (SEND_W / 16) * (SEND_H / 16);
    for (profile, mbps, fs, br) in [
        ("42e00a", 1485, 99, 64),
        ("42f00b", 1485, 99, 128),
        ("42e00b", 3000, 396, 192),
        ("42e00c", 6000, 396, 384),
        ("42e00d", 11880, 396, 768),
        ("42e014", 11880, 396, 2000),
        ("42e015", 19800, 792, 4000),
        ("42e016", 20250, 1620, 4000),
        ("42e01e", 40500, 1620, 10000),
        ("42e01f", 108000, 3600, 14000),
        ("42e020", 216000, 5120, 20000),
        ("42e028", 245760, 8192, 20000),
        ("42e029", 245760, 8192, 50000),
        ("42e02a", 522240, 8704, 50000),
        ("42e032", 589824, 22080, 135000),
        ("42e033", 983040, 36864, 240000),
        ("42e034", 2073600, 36864, 240000),
    ] {
        let l = negotiated_limits(profile, "max-fps=1500").expect(profile);
        assert_eq!(l.max_mbps, mbps, "{profile}");
        assert_eq!(l.max_fs, fs.min(largest), "{profile}");
        assert_eq!(l.max_kbps, br, "{profile}");
        assert_eq!(l.fps_cap, 15, "{profile}");
        assert_eq!(
            l.max_fps,
            (mbps / fs.min(largest)).clamp(1, 15),
            "{profile}"
        );
    }
}

/// A received stream's line goes to the log at most every 5 s, with the
/// pictures a second since the last one.
#[test]
fn a_received_streams_stats_are_logged_every_five_seconds() {
    let mut s = ReceiveStats {
        pictures: 60,
        ..ReceiveStats::default()
    };
    let r = ReorderCounts::default();
    // The first call starts the clock.
    s.maybe_log("video", &r);
    assert_eq!(s.pictures_logged, 0);
    let back = Instant::now()
        .checked_sub(ReceiveStats::EVERY + Duration::from_millis(10))
        .unwrap();
    s.last = Some(back);
    s.maybe_log("video", &r);
    assert_eq!(s.pictures_logged, 60);
    assert!(s.last.is_some_and(|t| t > back));
}

/// The camera loop's steps read the clock themselves: one light frame, or
/// one rate a step takes, changes no step at once.
#[test]
fn a_single_note_at_the_clock_changes_no_step() {
    let mut o = Overuse::new();
    assert_eq!(
        o.note(
            Duration::from_millis(1),
            Duration::from_millis(33),
            (1280, 720)
        ),
        None
    );
    let mut s = BitrateScaler::new();
    assert_eq!(s.note(5000, 30), None);
    assert_eq!(s.level(), 0);
}

/// The camera goes at a fixed size and rate only where the test variable
/// (OST_TEST_VIDEO_SEND) asks for one a test build reads.
#[test]
fn the_camera_is_fixed_only_by_the_test_variable() {
    let asked = crate::dev_env_string("OST_TEST_VIDEO_SEND").and_then(|v| parse_forced_send(&v));
    assert_eq!(forced_send(), asked);
}

/// What the GPU decoder's answer counts as for the fall-back: pictures
/// shown; none, after a picture (waiting its turn) or before one (no
/// keyframe yet); a damaged stream; one the GPU path doesn't do; and the
/// GPU's own failure.
#[cfg(all(feature = "video", target_os = "linux"))]
#[test]
fn the_gpu_decoders_answers_count_as_their_outcomes() {
    use super::super::vaapi_h264_dec::{Error, Picture};
    let picture = Picture {
        width: 2,
        height: 2,
        y: vec![0; 4],
        u: vec![0; 1],
        v: vec![0; 1],
    };
    assert_eq!(gpu_outcome(&Ok(vec![picture]), false), GpuOutcome::Shown);
    assert_eq!(gpu_outcome(&Ok(Vec::new()), true), GpuOutcome::Quiet);
    assert_eq!(gpu_outcome(&Ok(Vec::new()), false), GpuOutcome::Waiting);
    assert_eq!(
        gpu_outcome(&Err(Error::Broken("gap")), true),
        GpuOutcome::Damaged
    );
    assert_eq!(
        gpu_outcome(&Err(Error::Unsupported("4:4:4")), true),
        GpuOutcome::Refused
    );
    assert_eq!(
        gpu_outcome(&Err(Error::Gpu("vaEndPicture")), true),
        GpuOutcome::Failed
    );
}
