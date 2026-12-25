// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Receiving H.264 video from WebRTC peers (Teams web and the conference
//! server): RTP payloads (RFC 6184: single NAL units, STAP-A, FU-A) are
//! reassembled into access units on a dedicated thread, decoded with
//! openh264 and published as RGBA frames ([`super::frames`]).
//!
//! A lost packet spoils the rest of the frame and, until the next
//! keyframe, everything after it, so the receiver asks for a keyframe
//! (the session turns that into an RTCP PLI) and drops frames until an
//! IDR picture arrives.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::mpsc;

/// One RTP packet's video payload.
pub struct VideoPacket {
    pub payload: Vec<u8>,
    pub marker: bool,
    pub seq: u16,
    pub timestamp: u32,
    /// The sender's stream (a meeting slot carries one after another).
    pub ssrc: u32,
}

/// Packets held back for a missing one before it counts as lost: UDP and
/// relays deliver out of order at times, and a 720p keyframe is a burst
/// of a hundred packets or more.
const REORDER_PACKETS: usize = 64;
/// ...or for at most this much of the stream (90 kHz: 120 ms).
const REORDER_TICKS: u32 = 10_800;
/// ...or, when the stream goes quiet after a hole (a camera turned off, a
/// shared screen that hasn't changed), this long in real time.
pub const REORDER_WAIT: std::time::Duration = std::time::Duration::from_millis(120);
/// Further apart than this, sequence numbers aren't out of order: the
/// sender jumped or started over (or the packet is stale).
const REORDER_FAR: i16 = 1000;

/// Puts a stream's packets back in sequence order. A packet that comes
/// early waits for those before it; one older than what was handed on
/// (late, or twice) is dropped. When the missing one doesn't come, the
/// wait ends and the gap reaches the depacketizer as a loss.
#[derive(Default)]
pub struct Reorder {
    next: Option<u16>,
    ssrc: Option<u32>,
    held: Vec<VideoPacket>,
    /// A packet far behind, dropped: if the next one carries on from it,
    /// the sender started over.
    far_behind: Option<u16>,
    pub counts: ReorderCounts,
}

/// What the reorder buffer saw (for the log).
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReorderCounts {
    /// Packets that came before one sent earlier.
    pub early: u64,
    /// Packets older than what was already handed on (dropped).
    pub late: u64,
    /// Gaps given up on (packets lost).
    pub gaps: u64,
    /// The stream's sender changed (a meeting slot shows someone else).
    pub ssrc_changes: u64,
}

impl Reorder {
    /// Takes `p`; hands on, in order, whatever can go on now.
    pub fn push(&mut self, p: VideoPacket, out: &mut Vec<VideoPacket>) {
        if self.ssrc.is_some_and(|s| s != p.ssrc) {
            // Another sender's sequence numbers: start over with them
            // (what was held belongs to the old one and goes on first).
            self.counts.ssrc_changes += 1;
            self.release_all(out);
            self.next = None;
        }
        self.ssrc = Some(p.ssrc);
        let Some(next) = self.next else {
            self.next = Some(p.seq.wrapping_add(1));
            out.push(p);
            return self.drain(out);
        };
        let ahead = p.seq.wrapping_sub(next) as i16;
        let restarted = ahead < -REORDER_FAR
            && self
                .far_behind
                .replace(p.seq)
                .is_some_and(|f| f.wrapping_add(1) == p.seq);
        if ahead >= -REORDER_FAR {
            // In the window: a lone stale packet before it is forgotten.
            self.far_behind = None;
        }
        if ahead > REORDER_FAR || restarted {
            // Not reordering: the sender jumped ahead, or started over (a
            // second packet far behind carries on from the first).
            self.counts.gaps += 1;
            self.far_behind = None;
            self.release_all(out);
            self.next = Some(p.seq.wrapping_add(1));
            out.push(p);
            return;
        }
        if ahead < 0 {
            // Late, twice, or stale (far behind, on its own).
            self.counts.late += 1;
            return;
        }
        if ahead == 0 {
            self.next = Some(next.wrapping_add(1));
            out.push(p);
            return self.drain(out);
        }
        if self.held.iter().any(|h| h.seq == p.seq) {
            return;
        }
        self.counts.early += 1;
        self.held.push(p);
        // The missing packet isn't coming: go on past hole after hole
        // until what's still held is back inside the window (not one hole
        // per packet that comes, which would hold a picture behind several
        // losses for as many packets).
        while self.over_limits() && self.give_up(out) {}
    }

    /// What's held is more than the window allows: too many packets, or
    /// spanning more than `REORDER_TICKS` of the stream.
    fn over_limits(&self) -> bool {
        let Some(first) = self.held.first() else {
            return false;
        };
        let base = first.timestamp;
        let (lo, hi) = self.held.iter().fold((0i32, 0i32), |(lo, hi), h| {
            let d = h.timestamp.wrapping_sub(base) as i32;
            (lo.min(d), hi.max(d))
        });
        self.held.len() > REORDER_PACKETS || hi.abs_diff(lo) > REORDER_TICKS
    }

    /// Goes on after the gap: the held packets from the oldest on (the
    /// missing ones count as lost). False when nothing was held. Called
    /// when a limit is reached (more packets keep coming to check it).
    pub fn give_up(&mut self, out: &mut Vec<VideoPacket>) -> bool {
        let Some(next) = self.next else {
            return false;
        };
        if self.held.is_empty() {
            return false;
        }
        self.counts.gaps += 1;
        self.next = self
            .held
            .iter()
            .map(|h| h.seq)
            .min_by_key(|&s| s.wrapping_sub(next));
        self.drain(out);
        true
    }

    /// The stream was quiet for `REORDER_WAIT`: what's held has waited
    /// that long, so all of it goes on now, in order, each hole counted
    /// as a gap. False when nothing was held.
    pub fn give_up_all(&mut self, out: &mut Vec<VideoPacket>) -> bool {
        let Some(next) = self.next else {
            return false;
        };
        if self.held.is_empty() {
            return false;
        }
        self.held.sort_by_key(|h| h.seq.wrapping_sub(next));
        let mut expect = next;
        for h in &self.held {
            if h.seq != expect {
                self.counts.gaps += 1;
            }
            expect = h.seq.wrapping_add(1);
        }
        self.next = Some(expect);
        out.append(&mut self.held);
        true
    }

    /// Hands on the held packets that are next in line.
    fn drain(&mut self, out: &mut Vec<VideoPacket>) {
        while let Some(next) = self.next
            && let Some(i) = self.held.iter().position(|h| h.seq == next)
        {
            out.push(self.held.swap_remove(i));
            self.next = Some(next.wrapping_add(1));
        }
    }

    /// Hands on everything held, in order (gaps and all).
    fn release_all(&mut self, out: &mut Vec<VideoPacket>) {
        if let Some(next) = self.next {
            self.held.sort_by_key(|h| h.seq.wrapping_sub(next));
        }
        out.append(&mut self.held);
    }
}

/// Largest access unit we assemble (a 1080p keyframe is well under this).
const MAX_ACCESS_UNIT: usize = 4 * 1024 * 1024;
/// Packets queued for the decoder before new ones are dropped.
const QUEUE: usize = 512;

/// Reassembles RTP payloads into Annex B access units.
#[derive(Default)]
pub struct Depacketizer {
    au: Vec<u8>,
    fu: Option<Vec<u8>>,
    last_seq: Option<u16>,
    timestamp: Option<u32>,
    /// A packet went missing: wait for the next IDR.
    broken: bool,
    has_idr: bool,
    /// The picture has a slice that isn't I (it needs what came before).
    has_inter: bool,
}

/// What a packet completed.
#[derive(Debug, PartialEq, Eq)]
pub enum Output {
    /// More packets needed.
    Pending,
    /// A whole access unit (Annex B), and whether it is a keyframe: an
    /// IDR picture, or an I picture (a keyframe request may be answered
    /// with a non-IDR picture of I slices).
    AccessUnit(Vec<u8>, bool),
    /// Packets were lost; ask the sender for a keyframe.
    Lost,
}

const START: [u8; 4] = [0, 0, 0, 1];

/// Whether `nal` is the first slice (first_mb_in_slice 0) of a non-IDR
/// picture coded as I (slice_type 2 or 7). Only slice_type 7 says every
/// slice of the picture is I; with 2 the others are checked too
/// ([`is_inter_slice`]).
pub fn starts_i_picture(nal: &[u8]) -> bool {
    matches!(slice_start(nal), Some((0, kind)) if kind % 5 == 2)
}

/// Whether `nal` is a non-IDR slice that isn't I (P, B, SP, SI, or one
/// that can't be read): it refers to pictures before it.
pub fn is_inter_slice(nal: &[u8]) -> bool {
    nal.first().is_some_and(|b| b & 0x1f == 1)
        && !matches!(slice_start(nal), Some((_, kind)) if kind % 5 == 2)
}

/// A non-IDR slice's first_mb_in_slice and slice_type.
fn slice_start(nal: &[u8]) -> Option<(u32, u32)> {
    if nal.len() < 2 || nal[0] & 0x1f != 1 {
        return None;
    }
    // The slice header starts with two Exp-Golomb numbers.
    let bit_at = |i: usize| nal.get(1 + i / 8).map(|b| (b >> (7 - i % 8)) & 1);
    let mut i = 0usize;
    let mut ue = || -> Option<u32> {
        let mut zeros = 0;
        while bit_at(i)? == 0 {
            i += 1;
            zeros += 1;
            if zeros > 16 {
                return None;
            }
        }
        i += 1;
        let mut v = 0u32;
        for _ in 0..zeros {
            v = v << 1 | bit_at(i)? as u32;
            i += 1;
        }
        Some((1 << zeros) - 1 + v)
    };
    Some((ue()?, ue()?))
}

/// Whether an Annex B access unit holds an IDR slice (NAL type 5).
pub fn has_idr_nal(au: &[u8]) -> bool {
    au.windows(4)
        .any(|w| w[..3] == [0, 0, 1] && w[3] & 0x1f == 5)
}

impl Depacketizer {
    fn push_nal(&mut self, nal: &[u8]) {
        if nal.is_empty() || self.au.len() + nal.len() + 4 > MAX_ACCESS_UNIT {
            return;
        }
        // X-H264UC (MS-H264PF): the base layer decodes as H.264; SVC
        // prefix (14) and extension slices (20) are left out, as PACSI
        // (30) is.
        if matches!(nal[0] & 0x1f, 14 | 20) {
            return;
        }
        if nal[0] & 0x1f == 5 || starts_i_picture(nal) {
            self.has_idr = true;
        }
        if is_inter_slice(nal) {
            self.has_inter = true;
        }
        self.au.extend_from_slice(&START);
        self.au.extend_from_slice(nal);
    }

    pub fn push(&mut self, p: &VideoPacket) -> Output {
        let mut lost = false;
        if let Some(last) = self.last_seq
            && p.seq != last.wrapping_add(1)
        {
            lost = true;
        }
        self.last_seq = Some(p.seq);
        // A new timestamp starts a new picture; whatever was pending is
        // incomplete.
        if self.timestamp.is_some_and(|t| t != p.timestamp) && !self.au.is_empty() {
            lost = true;
        }
        if lost {
            self.au.clear();
            self.fu = None;
            self.has_idr = false;
            self.has_inter = false;
            self.broken = true;
        }
        self.timestamp = Some(p.timestamp);

        let data = &p.payload;
        if let Some(&first) = data.first() {
            match first & 0x1f {
                1..=23 => self.push_nal(data),
                24 => {
                    // STAP-A: 16-bit size, NAL, repeated.
                    let mut i = 1;
                    while i + 2 <= data.len() {
                        let n = u16::from_be_bytes([data[i], data[i + 1]]) as usize;
                        i += 2;
                        if n == 0 || i + n > data.len() {
                            break;
                        }
                        let nal = data[i..i + n].to_vec();
                        self.push_nal(&nal);
                        i += n;
                    }
                }
                28 if data.len() >= 2 => {
                    // FU-A
                    let (ind, hdr) = (data[0], data[1]);
                    if hdr & 0x80 != 0 {
                        let mut nal = vec![(ind & 0xe0) | (hdr & 0x1f)];
                        nal.extend_from_slice(&data[2..]);
                        self.fu = Some(nal);
                    } else if let Some(nal) = self.fu.as_mut()
                        && nal.len() + data.len() <= MAX_ACCESS_UNIT
                    {
                        nal.extend_from_slice(&data[2..]);
                    }
                    if hdr & 0x40 != 0
                        && let Some(nal) = self.fu.take()
                    {
                        self.push_nal(&nal);
                    }
                }
                _ => {}
            }
        }

        if !p.marker {
            return if lost { Output::Lost } else { Output::Pending };
        }
        let au = std::mem::take(&mut self.au);
        // A keyframe: an IDR picture, or an I picture with no slice that
        // isn't I (slice_type 2 promises that for its own slice only).
        let idr = std::mem::take(&mut self.has_idr) & !std::mem::take(&mut self.has_inter);
        self.fu = None;
        self.timestamp = None;
        if self.broken && !idr {
            return Output::Lost;
        }
        self.broken = false;
        if au.is_empty() {
            Output::Pending
        } else {
            Output::AccessUnit(au, idr)
        }
    }
}

/// Decodes a peer's video on its own thread and publishes it as `key`.
pub struct VideoReceiver {
    tx: mpsc::SyncSender<VideoPacket>,
    /// Set when the decoder needs a keyframe (send a PLI).
    pub keyframe_wanted: Arc<AtomicBool>,
    key: String,
}

impl VideoReceiver {
    pub fn start(key: &str) -> Self {
        let (tx, rx) = mpsc::sync_channel::<VideoPacket>(QUEUE);
        // Ask for a keyframe straight away: we may have joined mid-stream.
        let keyframe_wanted = Arc::new(AtomicBool::new(true));
        let want = keyframe_wanted.clone();
        let k = key.to_string();
        std::thread::Builder::new()
            .name("ost-video-rx".into())
            .spawn(move || decode_loop(rx, want, &k))
            .ok();
        Self {
            tx,
            keyframe_wanted,
            key: key.to_string(),
        }
    }

    /// The frame key it publishes under.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Queue a packet (dropped if the decoder is behind).
    pub fn push(&self, p: VideoPacket) {
        if self.tx.try_send(p).is_err() {
            self.keyframe_wanted.store(true, Ordering::Relaxed);
        }
    }
}

impl Drop for VideoReceiver {
    fn drop(&mut self) {
        super::frames::clear(&self.key);
    }
}

/// A stream's decoder on the GPU (VA-API), when there is one.
#[cfg(all(feature = "video", target_os = "linux"))]
type GpuDecoder = super::vaapi_h264_dec::Decoder;
#[cfg(not(all(feature = "video", target_os = "linux")))]
type GpuDecoder = std::convert::Infallible;

/// The GPU's H.264 decoder for a new stream (None: OpenH264 decodes).
/// Only with `OST_VAAPI_DECODE=1` for now (see `vaapi_h264_dec::enabled`).
fn open_gpu_decoder() -> Option<Box<GpuDecoder>> {
    #[cfg(all(feature = "video", target_os = "linux"))]
    {
        if !super::vaapi_h264_dec::enabled() {
            return None;
        }
        super::vaapi_h264_dec::Decoder::open().map(Box::new)
    }
    #[cfg(not(all(feature = "video", target_os = "linux")))]
    {
        None
    }
}

/// Decode with the GPU: the pictures, or what to do instead.
#[cfg(all(feature = "video", target_os = "linux"))]
fn gpu_decode(
    gpu: &mut GpuDecoder,
    au: &[u8],
) -> Result<Vec<super::vaapi_h264_dec::Picture>, super::vaapi_h264_dec::Error> {
    gpu.decode(au)
}

#[cfg(not(all(feature = "video", target_os = "linux")))]
fn gpu_decode(gpu: &mut GpuDecoder, _au: &[u8]) -> Result<Vec<()>, ()> {
    match *gpu {}
}

/// Failures of the GPU decoder in a row before a stream goes to OpenH264.
const GPU_GIVE_UP: u32 = 3;

/// What the GPU made of an access unit, as [`GpuFallback`] weighs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GpuOutcome {
    /// Pictures to show.
    Shown,
    /// None yet (one waiting for its turn to be output).
    Quiet,
    /// None: no picture to start at yet (joined mid-stream, or after
    /// damage).
    Waiting,
    /// Damaged (a lost reference, a gap): it waits for a keyframe.
    Damaged,
    /// The GPU failed it (including a picture that couldn't be read).
    Failed,
    /// Not a stream the GPU decodes.
    Refused,
}

/// Whether a stream stays on the GPU.
#[derive(Debug, PartialEq, Eq)]
enum GpuNext {
    Stay,
    /// To OpenH264, for good, and why.
    ToCpu(&'static str),
}

/// When a stream leaves the GPU for OpenH264: a stream the GPU refuses at
/// once; after GPU_GIVE_UP failures in a row; after GPU_WAIT_LIMIT with
/// nothing to start at; and after GPU_WAIT_LIMIT of damage or failures
/// without a picture shown (a stream the GPU keeps failing on, even when
/// pictureless units such as SPS/PPS come back quiet in between). A pause
/// in the stream starts none of these clocks.
#[derive(Default)]
struct GpuFallback {
    failures: u32,
    waiting: Option<std::time::Instant>,
    failing: Option<std::time::Instant>,
}

impl GpuFallback {
    fn note(&mut self, outcome: GpuOutcome, now: std::time::Instant) -> GpuNext {
        let over = |since: &mut Option<std::time::Instant>| {
            now.saturating_duration_since(*since.get_or_insert(now)) >= GPU_WAIT_LIMIT
        };
        if outcome != GpuOutcome::Waiting {
            self.waiting = None;
        }
        match outcome {
            GpuOutcome::Shown => {
                *self = Self::default();
                GpuNext::Stay
            }
            GpuOutcome::Quiet => {
                self.failures = 0;
                GpuNext::Stay
            }
            GpuOutcome::Waiting if over(&mut self.waiting) => {
                GpuNext::ToCpu("no picture the GPU can start at")
            }
            GpuOutcome::Waiting => GpuNext::Stay,
            GpuOutcome::Damaged if over(&mut self.failing) => {
                GpuNext::ToCpu("the GPU shows nothing of this stream")
            }
            GpuOutcome::Damaged => GpuNext::Stay,
            GpuOutcome::Failed => {
                self.failures += 1;
                if self.failures >= GPU_GIVE_UP {
                    GpuNext::ToCpu("the GPU keeps failing")
                } else if over(&mut self.failing) {
                    GpuNext::ToCpu("the GPU shows nothing of this stream")
                } else {
                    GpuNext::Stay
                }
            }
            GpuOutcome::Refused => GpuNext::ToCpu("not a stream the GPU decodes"),
        }
    }
}

#[cfg(all(feature = "video", target_os = "linux"))]
fn gpu_outcome(
    r: &Result<Vec<super::vaapi_h264_dec::Picture>, super::vaapi_h264_dec::Error>,
    synced: bool,
) -> GpuOutcome {
    use super::vaapi_h264_dec::Error;
    match r {
        Ok(p) if !p.is_empty() => GpuOutcome::Shown,
        Ok(_) if synced => GpuOutcome::Quiet,
        Ok(_) => GpuOutcome::Waiting,
        Err(Error::Broken(_)) => GpuOutcome::Damaged,
        Err(Error::Unsupported(_)) => GpuOutcome::Refused,
        Err(_) => GpuOutcome::Failed,
    }
}

#[cfg(not(all(feature = "video", target_os = "linux")))]
fn gpu_outcome(_: &Result<Vec<()>, ()>, _: bool) -> GpuOutcome {
    GpuOutcome::Refused
}

/// Publish a decoded picture (planes `y`, `u`, `v`, `strides` their rows'
/// lengths) as `key`'s next frame.
fn show_picture(
    key: &str,
    health: &super::call_health::Stream,
    decoded: &mut u64,
    (w, h): (usize, usize),
    (y, u, v): (&[u8], &[u8], &[u8]),
    strides: (usize, usize, usize),
) {
    // Kept as YUV planes: the video tiles convert the colours on the GPU
    // (and RGBA readers on demand).
    let masked = super::frames::implicit_mask(key);
    let mut planes = super::frames::YuvBuilder::new(w as u32, h as u32, masked);
    if !planes.copy_planes(y, u, v, strides) {
        return;
    }
    if masked {
        // A presenter in Standout or Reporter: their background, cut out
        // into the luma, clears.
        let (luma, alpha, stride) = planes.luma_alpha_mut();
        ost_vfx::implicit_mask_planes(y, strides.0, w, h, luma, stride, alpha, stride);
        if decoded.is_multiple_of(150) {
            let clear = (0..h)
                .map(|r| {
                    alpha[r * stride..r * stride + w]
                        .iter()
                        .filter(|&&a| a == 0)
                        .count()
                })
                .sum::<usize>();
            tracing::info!(
                key,
                w,
                h,
                clear_percent = clear * 100 / (w * h).max(1),
                "presenter camera with implicit mask"
            );
        }
    }
    // OST_VIDEO_STATS=1: statistics of a received camera picture, never
    // the picture (protocol research).
    if key != "share"
        && decoded.is_multiple_of(150)
        && std::env::var_os("OST_VIDEO_STATS").is_some()
    {
        let stats = frame_stats(y, u, v, strides, w, h);
        tracing::info!(key, %stats, "camera frame stats");
    }
    super::frames::publish_yuv(key, w as u32, h as u32, planes.finish());
    health.frame(w as u32, h as u32);
    *decoded += 1;
    if *decoded == 1 || decoded.is_multiple_of(300) {
        tracing::info!(decoded = *decoded, w, h, "video frames decoded");
    }
}

/// A stream's latest parameter sets (SPS, PPS; Annex B, a few of each,
/// none over LARGEST): OpenH264 taking a stream over from the GPU mid-way
/// is given them first, as a sender may not repeat them in the keyframes
/// it sends after (the GPU had them, OpenH264 never saw them).
#[derive(Default)]
struct ParamSets {
    sps: Vec<Vec<u8>>,
    pps: Vec<Vec<u8>>,
}

impl ParamSets {
    /// Distinct sets kept of each kind (a stream has one or two).
    const KEEP: usize = 4;
    /// A larger one isn't kept (a PPS is a few bytes; see MAX_PPS_NAL).
    const LARGEST: usize = 1024;

    /// The parameter sets in access unit `au` (Annex B).
    fn note(&mut self, au: &[u8]) {
        for nal in annexb_nals(au) {
            let kept = match nal[0] & 0x1f {
                7 => &mut self.sps,
                8 => &mut self.pps,
                _ => continue,
            };
            if nal.len() > Self::LARGEST {
                continue;
            }
            // The newest last: fed in order, it wins over an older one
            // with its id.
            kept.retain(|k| k.as_slice() != nal);
            kept.push(nal.to_vec());
            if kept.len() > Self::KEEP {
                kept.remove(0);
            }
        }
    }

    /// All of them, SPS first, as an Annex B stream (empty: none).
    fn annexb(&self) -> Vec<u8> {
        self.sps
            .iter()
            .chain(&self.pps)
            .flat_map(|n| START.iter().chain(n))
            .copied()
            .collect()
    }
}

/// The NAL units of an Annex B access unit (3- or 4-byte start codes).
fn annexb_nals(au: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut i = 0;
    while i + 3 <= au.len() {
        if au[i..i + 3] == [0, 0, 1] {
            starts.push(i + 3);
            i += 3;
        } else {
            i += 1;
        }
    }
    starts
        .iter()
        .enumerate()
        .map(|(k, &s)| {
            let mut e = starts.get(k + 1).map_or(au.len(), |n| n - 3);
            while e > s && au[e - 1] == 0 {
                e -= 1;
            }
            &au[s..e]
        })
        .filter(|n| !n.is_empty())
        .collect()
}

/// OpenH264 for a received stream, given the stream's parameter sets so
/// far (it may start mid-stream, after the GPU).
fn software_decoder(params: &ParamSets) -> Result<openh264::decoder::Decoder, openh264::Error> {
    let mut d = openh264::decoder::Decoder::with_api_config(
        openh264::OpenH264API::from_source(),
        openh264::decoder::DecoderConfig::new(),
    )?;
    let sets = params.annexb();
    if !sets.is_empty()
        && let Err(e) = d.decode(&sets)
    {
        tracing::debug!("H.264 parameter sets refused: {e:?}");
    }
    Ok(d)
}

fn decode_loop(rx: mpsc::Receiver<VideoPacket>, want: Arc<AtomicBool>, key: &str) {
    // Call health: what's decoded of others' cameras or a shared screen,
    // and where.
    let kind = if key == "share" {
        super::call_health::Kind::ShareRecv
    } else {
        super::call_health::Kind::VideoRecv
    };
    let media = super::call_health::current();
    let health = media.stream(kind, 0);
    // The GPU decodes while it can; OpenH264 (made when first needed) takes
    // the stream over when the GPU can't (a stream it doesn't do, or it
    // fails), and keeps it.
    let mut gpu = open_gpu_decoder();
    let mut fallback = GpuFallback::default();
    // The debug overlay's numbers for this stream (keyed like its frames).
    match gpu {
        Some(_) => {
            media.set_codec(kind, "H264 hw");
            tracing::info!(key, "video receive: H.264 decoded on the GPU (VA-API)");
        }
        None => {
            media.set_codec(kind, "H264 sw");
            tracing::info!(key, "video receive: H.264 decoded on the CPU (OpenH264)");
        }
    }
    use openh264::formats::YUVSource;
    let mut soft: Option<openh264::decoder::Decoder> = None;
    // While the GPU decodes: what OpenH264 needs if it takes over.
    let mut params = ParamSets::default();
    let mut reorder = Reorder::default();
    let mut depack = Depacketizer::default();
    let mut decoded = 0u64;
    let mut received = ReceiveStats::default();
    let mut ordered = Vec::new();
    loop {
        match rx.recv_timeout(REORDER_WAIT) {
            Ok(p) => {
                received.packets += 1;
                reorder.push(p, &mut ordered);
            }
            // Quiet after a hole: what's held goes on, not waiting for
            // packets that may be seconds away.
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if !reorder.give_up_all(&mut ordered) {
                    continue;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        for p in ordered.drain(..) {
            match depack.push(&p) {
                Output::Pending => {}
                Output::Lost => {
                    received.lost += 1;
                    want.store(true, Ordering::Relaxed);
                    // Pictures went missing: the GPU starts again at the
                    // next IDR or I picture, as OpenH264 does (the P
                    // pictures after the loss would leave a gap in
                    // frame_num, and a stream that allows none would then
                    // refuse the I picture that recovers it).
                    if let Some(g) = gpu.as_mut() {
                        gpu_lost(g);
                    }
                }
                Output::AccessUnit(au, idr) => {
                    received.units += 1;
                    if idr {
                        if has_idr_nal(&au) {
                            received.idr += 1;
                        } else {
                            received.i_pictures += 1;
                        }
                        want.store(false, Ordering::Relaxed);
                    }
                    if let Some(g) = gpu.as_mut() {
                        params.note(&au);
                        let result = gpu_decode(g, &au);
                        let outcome = gpu_outcome(&result, gpu_synced(g));
                        let next = fallback.note(outcome, std::time::Instant::now());
                        match &result {
                            #[cfg(all(feature = "video", target_os = "linux"))]
                            Err(e) => {
                                tracing::debug!(key, why = ?e, "GPU H.264 decoder needs a keyframe")
                            }
                            #[cfg(not(all(feature = "video", target_os = "linux")))]
                            Err(_) => {}
                            Ok(_) => {}
                        }
                        if outcome == GpuOutcome::Waiting {
                            received.gpu_waits += 1;
                        }
                        if outcome != GpuOutcome::Shown && outcome != GpuOutcome::Quiet {
                            want.store(true, Ordering::Relaxed);
                        }
                        if let GpuNext::ToCpu(why) = next {
                            tracing::info!(
                                key,
                                why,
                                "video receive: this stream is decoded on the CPU (OpenH264)"
                            );
                            gpu = None;
                            media.set_codec(kind, "H264 sw");
                        }
                        match result {
                            Ok(pictures) => {
                                #[cfg(all(feature = "video", target_os = "linux"))]
                                for pic in pictures {
                                    received.pictures += 1;
                                    let strides = pic.strides();
                                    show_picture(
                                        key,
                                        &health,
                                        &mut decoded,
                                        (pic.width, pic.height),
                                        (&pic.y, &pic.u, &pic.v),
                                        strides,
                                    );
                                }
                                #[cfg(not(all(feature = "video", target_os = "linux")))]
                                let _ = pictures;
                                // (Nothing to start at: OpenH264 starts at
                                // the next picture, not this one.)
                                continue;
                            }
                            // Still on the GPU: it waits for a keyframe.
                            Err(_) if gpu.is_some() => continue,
                            // OpenH264 starts with this picture (an IDR
                            // if the stream is to recover).
                            Err(_) => {}
                        }
                    }
                    let decoder = match soft.as_mut() {
                        Some(d) => d,
                        None => match software_decoder(&params) {
                            Ok(d) => {
                                params = ParamSets::default();
                                soft.insert(d)
                            }
                            Err(e) => {
                                tracing::warn!("H.264 decoder unavailable: {e:?}");
                                return;
                            }
                        },
                    };
                    let result = decoder.decode(&au);
                    match result {
                        Ok(Some(yuv)) => {
                            received.pictures += 1;
                            let (w, h) = yuv.dimensions();
                            show_picture(
                                key,
                                &health,
                                &mut decoded,
                                (w, h),
                                (yuv.y(), yuv.u(), yuv.v()),
                                yuv.strides(),
                            );
                        }
                        Ok(None) => {}
                        Err(e) => {
                            received.errors += 1;
                            tracing::debug!("H.264 decode error: {e:?}");
                            want.store(true, Ordering::Relaxed);
                        }
                    }
                }
            }
        }
        received.maybe_log(key, &reorder.counts);
    }
}

/// The stream lost pictures: the GPU decoder waits for the next IDR or I
/// picture (its parameter sets kept).
#[cfg(all(feature = "video", target_os = "linux"))]
fn gpu_lost(g: &mut GpuDecoder) {
    g.reset();
}
#[cfg(not(all(feature = "video", target_os = "linux")))]
fn gpu_lost(g: &mut GpuDecoder) {
    match *g {}
}

/// Whether the GPU decoder has a picture to decode from (an IDR or I
/// picture since it started or since an error).
#[cfg(all(feature = "video", target_os = "linux"))]
fn gpu_synced(g: &GpuDecoder) -> bool {
    g.synced()
}
#[cfg(not(all(feature = "video", target_os = "linux")))]
fn gpu_synced(g: &GpuDecoder) -> bool {
    match *g {}
}

/// The GPU decoder waits this long for a picture it can start at before
/// OpenH264 takes the stream over.
const GPU_WAIT_LIMIT: std::time::Duration = std::time::Duration::from_secs(3);

/// What a received stream went through, logged every few seconds while
/// packets come (why a stream shows few pictures: packets out of order or
/// lost, waiting for a keyframe, decoder errors).
#[derive(Default)]
struct ReceiveStats {
    packets: u64,
    units: u64,
    /// Keyframes: IDR pictures, and I pictures without IDR (which Teams
    /// may send for a keyframe request).
    idr: u64,
    i_pictures: u64,
    lost: u64,
    pictures: u64,
    gpu_waits: u64,
    errors: u64,
    last: Option<std::time::Instant>,
    pictures_logged: u64,
}

impl ReceiveStats {
    const EVERY: std::time::Duration = std::time::Duration::from_secs(5);

    fn maybe_log(&mut self, key: &str, r: &ReorderCounts) {
        let now = std::time::Instant::now();
        let last = *self.last.get_or_insert(now);
        let secs = now.duration_since(last).as_secs_f64();
        if secs < Self::EVERY.as_secs_f64() {
            return;
        }
        self.last = Some(now);
        let fps = (self.pictures - self.pictures_logged) as f64 / secs;
        self.pictures_logged = self.pictures;
        tracing::info!(
            key,
            packets = self.packets,
            units = self.units,
            idr = self.idr,
            i_pictures = self.i_pictures,
            lost_units = self.lost,
            pictures = self.pictures,
            fps = format!("{fps:.1}"),
            gpu_waits = self.gpu_waits,
            errors = self.errors,
            early = r.early,
            late = r.late,
            gaps = r.gaps,
            ssrc_changes = r.ssrc_changes,
            "video receive stats"
        );
    }
}

/// Developer aid: a camera picture's statistics as text, never its pixels.
/// Background is what Teams' implicit mask clears (luma under 23), the
/// person what its encoding keeps (luma 59 and up); the band between is
/// edges. For each: its share of the picture and the Y, U, V mean, spread
/// and range; the most common background (Y, U, V) values; how much of
/// the picture's border is background; the person's bounding box; and the
/// mean of each corner's 8 x 8 block (a marker would show there).
pub fn frame_stats(
    y: &[u8],
    u: &[u8],
    v: &[u8],
    strides: (usize, usize, usize),
    w: usize,
    h: usize,
) -> String {
    use std::fmt::Write;
    #[derive(Default)]
    struct Acc {
        n: u64,
        sum: [f64; 3],
        sq: [f64; 3],
        min: [u8; 3],
        max: [u8; 3],
    }
    impl Acc {
        fn add(&mut self, px: [u8; 3]) {
            if self.n == 0 {
                self.min = px;
                self.max = px;
            }
            self.n += 1;
            for (i, c) in px.iter().enumerate() {
                let x = *c as f64;
                self.sum[i] += x;
                self.sq[i] += x * x;
                self.min[i] = self.min[i].min(*c);
                self.max[i] = self.max[i].max(*c);
            }
        }
        fn mean(&self, i: usize) -> f64 {
            self.sum[i] / (self.n.max(1) as f64)
        }
        fn show(&self, total: u64) -> String {
            if self.n == 0 {
                return "0%".into();
            }
            let n = self.n as f64;
            let part = |i: usize| {
                let m = self.sum[i] / n;
                let sd = (self.sq[i] / n - m * m).max(0.0).sqrt();
                format!("{m:.1}±{sd:.1}[{}..{}]", self.min[i], self.max[i])
            };
            format!(
                "{:.1}% Y{} U{} V{}",
                n * 100.0 / total.max(1) as f64,
                part(0),
                part(1),
                part(2)
            )
        }
    }
    if w < 16 || h < 16 || y.len() < strides.0 * (h - 1) + w {
        return format!("{w}x{h} too small");
    }
    let px = |x: usize, yy: usize| {
        [
            y[yy * strides.0 + x],
            u[(yy / 2) * strides.1 + x / 2],
            v[(yy / 2) * strides.2 + x / 2],
        ]
    };
    let (mut bg, mut edge, mut person) = (Acc::default(), Acc::default(), Acc::default());
    let mut bg_values = std::collections::HashMap::<[u8; 3], u64>::new();
    let (mut border, mut border_bg) = (0u64, 0u64);
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for yy in 0..h {
        for x in 0..w {
            let p = px(x, yy);
            let on_border = x == 0 || yy == 0 || x == w - 1 || yy == h - 1;
            border += on_border as u64;
            if p[0] < 23 {
                bg.add(p);
                *bg_values.entry(p).or_default() += 1;
                border_bg += on_border as u64;
            } else if p[0] < 59 {
                edge.add(p);
            } else {
                person.add(p);
                x0 = x0.min(x);
                y0 = y0.min(yy);
                x1 = x1.max(x);
                y1 = y1.max(yy);
            }
        }
    }
    let total = (w * h) as u64;
    let mut s = format!("{w}x{h} strides {strides:?}");
    let _ = write!(s, " | bg {}", bg.show(total));
    let _ = write!(s, " | edge {}", edge.show(total));
    let _ = write!(s, " | person {}", person.show(total));
    let mut top: Vec<_> = bg_values.into_iter().collect();
    top.sort_by_key(|t| std::cmp::Reverse(t.1));
    let _ = write!(s, " | bg values");
    for (p, n) in top.iter().take(4) {
        let _ = write!(s, " {:?}:{:.1}%", p, *n as f64 * 100.0 / total as f64);
    }
    let _ = write!(
        s,
        " | border bg {:.1}%",
        border_bg as f64 * 100.0 / border.max(1) as f64
    );
    if x1 >= x0 && y1 >= y0 {
        let _ = write!(
            s,
            " | person box x {:.2}..{:.2} y {:.2}..{:.2}",
            x0 as f64 / w as f64,
            x1 as f64 / w as f64,
            y0 as f64 / h as f64,
            y1 as f64 / h as f64
        );
    }
    let corner = |cx: usize, cy: usize| {
        let mut a = Acc::default();
        for yy in cy..cy + 8 {
            for x in cx..cx + 8 {
                a.add(px(x, yy));
            }
        }
        format!("({:.0},{:.0},{:.0})", a.mean(0), a.mean(1), a.mean(2))
    };
    let _ = write!(
        s,
        " | corners {} {} {} {}",
        corner(0, 0),
        corner(w - 8, 0),
        corner(0, h - 8),
        corner(w - 8, h - 8)
    );
    s
}

/// MS-H264PF's cropping info SEI message (section 2.2.6): a
/// user_data_unregistered SEI with this UUID, then the number of cropping
/// windows, a type (0), and per window a confidence (0–100) and its
/// left/right/top/bottom offsets from the frame's edges, in pixels.
/// Teams desktop adds one window to each frame of a Standout or Reporter
/// camera (TASK-0342: the frame-leading packet grows by exactly one
/// message, 29 bytes, in those modes only).
pub const CROP_INFO_UUID: [u8; 16] = [
    0xbb, 0x7f, 0xc1, 0xa0, 0x69, 0x86, 0x40, 0x52, 0x90, 0xf0, 0x09, 0x29, 0x21, 0x75, 0x39, 0xcf,
];

/// A cropping window: its offsets from the frame's edges, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CropWindow {
    pub left: u16,
    pub right: u16,
    pub top: u16,
    pub bottom: u16,
}

/// The confidence we give a window from the person mask (the spec's
/// scale is 0–100; the segmentation model's mask is the whole answer).
pub const CROP_CONFIDENCE: u8 = 100;

/// The cropping info message itself (payloadType, payloadSize, payload):
/// 29 bytes for one window.
fn crop_info_message(window: CropWindow, confidence: u8) -> Vec<u8> {
    // payloadType 5 (user_data_unregistered), payloadSize 18 + 9 × 1.
    let mut msg = vec![5, 18 + 9];
    msg.extend_from_slice(&CROP_INFO_UUID);
    // numOfCropData 1, crop_info_type 0, the window's confidence.
    msg.extend_from_slice(&[1, 0, confidence]);
    for v in [window.left, window.right, window.top, window.bottom] {
        msg.extend_from_slice(&v.to_be_bytes());
    }
    msg
}

/// One SEI NAL unit carrying a cropping info message for `window`, for a
/// plain H.264 stream (emulation prevention applied, RBSP trailing bits
/// added).
pub fn crop_info_sei(window: CropWindow, confidence: u8) -> Vec<u8> {
    let mut msg = crop_info_message(window, confidence);
    msg.push(0x80); // rbsp_trailing_bits
    // NAL header: F 0, NRI 0, type 6 (SEI), as the spec's example.
    let mut nal = vec![0x06];
    let mut zeros = 0;
    for &b in &msg {
        if zeros >= 2 && b <= 3 {
            nal.push(3);
            zeros = 0;
        }
        nal.push(b);
        zeros = if b == 0 { zeros + 1 } else { 0 };
    }
    nal
}

/// The person's box in a Standout/Reporter camera frame (the implicit
/// mask: background below luma 23, the person at 59 and up), as offsets
/// from the edges. `None` while the picture has no cut-out background or
/// no person in it.
pub fn person_window(i420: &[u8], width: u32, height: u32) -> Option<CropWindow> {
    let (w, h) = (width as usize, height as usize);
    if w < 4 || h < 4 || i420.len() < w * h {
        return None;
    }
    const STEP: usize = 2;
    let (mut x0, mut x1, mut y0, mut y1) = (usize::MAX, 0usize, usize::MAX, 0usize);
    let (mut back, mut person, mut total) = (0usize, 0usize, 0usize);
    for y in (0..h).step_by(STEP) {
        let row = &i420[y * w..y * w + w];
        for x in (0..w).step_by(STEP) {
            total += 1;
            let l = row[x];
            if l < ost_vfx::implicit::THRESHOLD {
                back += 1;
            } else if l >= ost_vfx::implicit::LUMA_MIN {
                person += 1;
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    // A cut-out picture: a real share of background, and someone in it.
    if back * 20 < total || person * 200 < total {
        return None;
    }
    let right = w.saturating_sub((x1 + STEP).min(w));
    let bottom = h.saturating_sub((y1 + STEP).min(h));
    Some(CropWindow {
        left: x0 as u16,
        right: right as u16,
        top: y0 as u16,
        bottom: bottom as u16,
    })
}

/// OST_CROP_SEI=1 (TASK-0342 research, off by default): a Standout or
/// Reporter camera carries Teams' cropping info SEI in each frame. The
/// meeting's media processor forwards it to Teams desktop as its own NAL
/// unit after the PACSI it builds; Teams desktop still draws the camera
/// opaque, so this stays a developer switch.
fn crop_sei_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("OST_CROP_SEI").is_some_and(|v| v == "1"))
}

/// Put `sei` before the access unit's first picture slice.
fn insert_before_slice(nals: &mut Vec<Vec<u8>>, sei: Vec<u8>) {
    let at = nals
        .iter()
        .position(|n| matches!(n.first().map(|b| b & 0x1f), Some(1 | 5)))
        .unwrap_or(nals.len());
    nals.insert(at, sei);
}

/// Our camera in Teams' native X-H264UC (TASK-0342 research,
/// OST_VIDEO_NATIVE_SEND=1): set while our answer to the media processor
/// puts X-H264UC first on the camera line. Each access unit then opens
/// with a PACSI (stream layout on IDR pictures, bitstream info, and the
/// cropping info in Standout or Reporter) and each slice gets an SVC
/// prefix. Live (2026-11-27) the processor took the stream but forwarded
/// none of it to Teams desktop.
static NATIVE_CAMERA: AtomicBool = AtomicBool::new(false);

pub fn set_native_camera(on: bool) {
    if NATIVE_CAMERA.swap(on, Ordering::Relaxed) != on {
        tracing::info!(on, "camera in X-H264UC");
    }
}

fn native_camera() -> bool {
    NATIVE_CAMERA.load(Ordering::Relaxed)
}

/// MS-H264PF's stream layout SEI message (section 2.2.5).
const STREAM_LAYOUT_UUID: [u8; 16] = [
    0x13, 0x9f, 0xb1, 0xa9, 0x44, 0x6a, 0x4d, 0xec, 0x8c, 0xbf, 0x65, 0xb1, 0xe1, 0x2d, 0x2c, 0xfd,
];
/// MS-H264PF's bitstream info SEI message (section 2.2.7).
const BITSTREAM_INFO_UUID: [u8; 16] = [
    0x05, 0xfb, 0xc6, 0xb9, 0x5a, 0x80, 0x40, 0xe5, 0xa2, 0x2a, 0xab, 0x40, 0x20, 0x26, 0x7e, 0x26,
];
/// The priority ID of our one (base) layer.
const NATIVE_PRID: u8 = 0;

/// The one layer we send, as a stream layout describes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeLayer {
    pub width: u16,
    pub height: u16,
    pub bps: u32,
    pub fps: u32,
}

/// MS-H264PF's frame rate table index (7.5, 12.5, 15, 25, 30, 50, 60).
fn fps_index(fps: u32) -> u8 {
    match fps {
        0..=9 => 0,
        10..=13 => 1,
        14..=20 => 2,
        21..=27 => 3,
        28..=40 => 4,
        41..=55 => 5,
        _ => 6,
    }
}

/// A full stream layout SEI NAL unit for our one layer: its presence bit,
/// P set, and one 16-byte layer description (constrained baseline, base
/// layer). As MS-H264PF writes its SEI, no emulation prevention or
/// trailing bits.
pub fn stream_layout_sei(layer: NativeLayer) -> Vec<u8> {
    let mut nal = vec![0x06, 5, 16 + 8 + 2 + 16];
    nal.extend_from_slice(&STREAM_LAYOUT_UUID);
    let mut presence = [0u8; 8];
    presence[usize::from(NATIVE_PRID / 8)] |= 1 << (NATIVE_PRID % 8);
    nal.extend_from_slice(&presence);
    // R 0, P 1; LDSize 16.
    nal.extend_from_slice(&[0x01, 16]);
    for v in [layer.width, layer.height, layer.width, layer.height] {
        nal.extend_from_slice(&v.to_be_bytes());
    }
    nal.extend_from_slice(&layer.bps.to_be_bytes());
    // FPSIdx and LT 0 (base layer); PRID, CB 1, R 0; R2.
    nal.extend_from_slice(&[fps_index(layer.fps) << 3, (NATIVE_PRID << 2) | 0x02, 0, 0]);
    nal
}

/// Builds each access unit's PACSI for X-H264UC (MS-H264PF section 2.2.4:
/// the layer's first NAL unit, never fragmented).
pub struct NativePacsi {
    /// The bitstream info's reference frame count (random start).
    ref_count: u8,
    /// The decoding order number of the next NAL unit (NI-TC's CS-DON).
    don: u16,
    /// RFC 6190's TL0PICIDX (one per base layer picture) and IDRPICID
    /// (one per IDR picture).
    tl0: u8,
    idr_id: u16,
}

impl NativePacsi {
    pub fn new(seed: u32) -> Self {
        Self {
            ref_count: seed as u8,
            don: 0,
            tl0: (seed >> 8) as u8,
            idr_id: (seed >> 16) as u16,
        }
    }

    /// The access unit's NAL units with an SVC prefix NAL unit (type 14,
    /// RFC 6190) before each picture slice: the slice's NRI, the SVC
    /// extension as the PACSI's (our PRID, TID 0), and
    /// prefix_nal_unit_svc (store_ref_base_pic_flag and
    /// additional_prefix_nal_unit_extension_flag 0 for a reference slice,
    /// nothing otherwise) with its trailing bits.
    pub fn with_prefixes(nals: &[Vec<u8>]) -> Vec<Vec<u8>> {
        let mut out = Vec::with_capacity(nals.len() * 2);
        for n in nals {
            if let Some(&h) = n.first()
                && matches!(h & 0x1f, 1 | 5)
            {
                let idr = h & 0x1f == 5;
                let nri = h & 0x60;
                out.push(vec![
                    nri | 14,
                    0x80 | if idr { 0x40 } else { 0 } | NATIVE_PRID,
                    0x80,
                    0x07,
                    if nri != 0 { 0x20 } else { 0x80 },
                ]);
            }
            out.push(n.clone());
        }
        out
    }

    /// The PACSI NAL unit (RFC 6190 section 4.9) for one access unit:
    /// the SVC extension (R 1, I for an IDR picture, our PRID; N 1, DID
    /// and QID 0; TID 0, O 1), the X, Y, T, A and S flags, TL0PICIDX,
    /// IDRPICID and DONC, then a
    /// full stream layout SEI on an IDR picture (`layer`) and an SEI with
    /// the bitstream info and, in Standout or Reporter, the cropping info,
    /// each prefixed by its 16-bit size.
    pub fn build(
        &mut self,
        nals: &[Vec<u8>],
        layer: Option<NativeLayer>,
        crop: Option<CropWindow>,
    ) -> Vec<u8> {
        let kind = |n: &Vec<u8>| n.first().map(|b| b & 0x1f);
        let idr = nals.iter().any(|n| kind(n) == Some(5));
        let reference = nals
            .iter()
            .any(|n| matches!(kind(n), Some(1 | 5)) && n[0] & 0x60 != 0);
        if reference {
            self.ref_count = self.ref_count.wrapping_add(1);
        }
        let nri = nals
            .iter()
            .map(|n| n.first().map_or(0, |b| b & 0x60))
            .max()
            .unwrap_or(0x60);
        let mut p = vec![
            nri | 30,
            0x80 | if idr { 0x40 } else { 0 } | NATIVE_PRID,
            0x80,
            0x07,
            // X, Y, T, A (an IDR picture), S.
            0x80 | 0x40 | 0x20 | if idr { 0x10 } else { 0 } | 0x02,
        ];
        self.tl0 = self.tl0.wrapping_add(1);
        if idr {
            self.idr_id = self.idr_id.wrapping_add(1);
        }
        p.push(self.tl0);
        p.extend_from_slice(&self.idr_id.to_be_bytes());
        p.extend_from_slice(&self.don.to_be_bytes());
        self.don = self.don.wrapping_add(nals.len() as u16);
        let mut sei = vec![0x06, 5, 18];
        sei.extend_from_slice(&BITSTREAM_INFO_UUID);
        sei.extend_from_slice(&[self.ref_count, nals.len().min(255) as u8]);
        if let Some(w) = crop {
            sei.extend(crop_info_message(w, CROP_CONFIDENCE));
        }
        let units = layer.map(stream_layout_sei).into_iter().chain([sei]);
        for u in units {
            p.extend_from_slice(&(u.len() as u16).to_be_bytes());
            p.extend(u);
        }
        p
    }
}

/// Largest RTP payload we send (leaves room for SRTP, UDP and TURN).
pub const MTU: usize = 1100;

/// RFC 6184 packetization of one access unit: a NAL that fits goes alone,
/// a bigger one is split into FU-A fragments. Returns (payload, marker);
/// the marker is set on the access unit's last packet.
pub fn packetize(nals: &[Vec<u8>], mtu: usize) -> Vec<(Vec<u8>, bool)> {
    let mut out = Vec::new();
    for nal in nals.iter().filter(|n| !n.is_empty()) {
        if nal.len() <= mtu {
            out.push((nal.clone(), false));
            continue;
        }
        let (hdr, body) = (nal[0], &nal[1..]);
        let indicator = (hdr & 0xe0) | 28;
        let chunks: Vec<&[u8]> = body.chunks(mtu - 2).collect();
        for (i, c) in chunks.iter().enumerate() {
            let mut fu = hdr & 0x1f;
            if i == 0 {
                fu |= 0x80;
            }
            if i + 1 == chunks.len() {
                fu |= 0x40;
            }
            let mut p = Vec::with_capacity(c.len() + 2);
            p.push(indicator);
            p.push(fu);
            p.extend_from_slice(c);
            out.push((p, false));
        }
    }
    if let Some(last) = out.last_mut() {
        last.1 = true;
    }
    out
}

/// A plain RTP packet (V=2, no extensions).
pub fn rtp_packet(
    pt: u8,
    marker: bool,
    seq: u16,
    timestamp: u32,
    ssrc: u32,
    payload: &[u8],
) -> Vec<u8> {
    let mut p = Vec::with_capacity(12 + payload.len());
    p.push(0x80);
    p.push(if marker { 0x80 | pt } else { pt });
    p.extend_from_slice(&seq.to_be_bytes());
    p.extend_from_slice(&timestamp.to_be_bytes());
    p.extend_from_slice(&ssrc.to_be_bytes());
    p.extend_from_slice(payload);
    p
}

/// Whether an RTCP compound packet asks `ours` for a keyframe (PLI or FIR).
pub fn wants_keyframe(rtcp: &[u8], ours: u32) -> bool {
    let mut i = 0;
    while i + 12 <= rtcp.len() {
        let (fmt, pt) = (rtcp[i] & 0x1f, rtcp[i + 1]);
        let len = (u16::from_be_bytes([rtcp[i + 2], rtcp[i + 3]]) as usize + 1) * 4;
        if len < 4 || i + len > rtcp.len() {
            break;
        }
        let media = u32::from_be_bytes([rtcp[i + 8], rtcp[i + 9], rtcp[i + 10], rtcp[i + 11]]);
        if pt == 206 && fmt == 1 && (media == ours || media == 0) {
            return true;
        }
        // FIR (RFC 5104): the target SSRC is in its FCI.
        if pt == 206 && fmt == 4 {
            let mut j = i + 12;
            while j + 8 <= i + len {
                if u32::from_be_bytes([rtcp[j], rtcp[j + 1], rtcp[j + 2], rtcp[j + 3]]) == ours {
                    return true;
                }
                j += 8;
            }
        }
        i += len;
    }
    false
}

/// Style my room's still (TASK-0778): one picture of the camera (the
/// pre-join preview's or the call's, before the video effects), asked for
/// by a numbered request ([`ask_still`]) and handed back to that request
/// only ([`take_still`]). It is never published: the slot holds at most
/// the picture of the request still waiting, and [`drop_still`] (a
/// request that gave up) empties it whether the camera has answered yet
/// or not, so a picture taken just as its request gave up isn't kept.
struct StillSlot {
    /// The request waiting for a picture (0: none).
    wanted: u64,
    /// The picture taken for request `.0`.
    taken: Option<(u64, super::frames::Frame)>,
}
static STILL: std::sync::Mutex<StillSlot> = std::sync::Mutex::new(StillSlot {
    wanted: 0,
    taken: None,
});
/// Whether a request waits (the camera threads look at this on every
/// frame and take the lock only when it is set).
static STILL_WANTED: AtomicBool = AtomicBool::new(false);
static NEXT_STILL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn still_slot() -> std::sync::MutexGuard<'static, StillSlot> {
    STILL.lock().unwrap_or_else(|e| e.into_inner())
}

/// Asks the camera for one still; the request's number. A picture left
/// from an earlier request is dropped.
pub fn ask_still() -> u64 {
    let id = NEXT_STILL.fetch_add(1, Ordering::SeqCst);
    let mut s = still_slot();
    s.wanted = id;
    s.taken = None;
    STILL_WANTED.store(true, Ordering::Release);
    id
}

/// The still taken for request `id`, once (`None` until the camera gives
/// it).
pub fn take_still(id: u64) -> Option<super::frames::Frame> {
    let mut s = still_slot();
    match s.taken.take() {
        Some((i, f)) if i == id => Some(f),
        other => {
            s.taken = other;
            None
        }
    }
}

/// Request `id` gave up: no picture is taken for it any more, and one
/// already taken is dropped.
pub fn drop_still(id: u64) {
    let mut s = still_slot();
    if s.wanted == id {
        s.wanted = 0;
        STILL_WANTED.store(false, Ordering::Release);
    }
    if matches!(s.taken, Some((i, _)) if i == id) {
        s.taken = None;
    }
}

/// Whether a still is held (the request waiting's or one not taken yet).
pub fn still_held() -> bool {
    still_slot().taken.is_some()
}

/// Hands the camera picture `i420` to the request waiting for a still, if
/// one waits.
fn offer_still(i420: &[u8], w: u32, h: u32) {
    if !STILL_WANTED.load(Ordering::Acquire) {
        return;
    }
    let mut s = still_slot();
    let id = std::mem::take(&mut s.wanted);
    STILL_WANTED.store(false, Ordering::Release);
    if id == 0 {
        return;
    }
    let mut planes = super::frames::YuvBuilder::new(w, h, false);
    match planes
        .copy_i420(i420)
        .then(|| super::frames::Frame::from_yuv(w, h, planes.finish()))
        .flatten()
    {
        Some(f) => s.taken = Some((id, f)),
        // Not a picture: the next frame answers instead.
        None => {
            s.wanted = id;
            STILL_WANTED.store(true, Ordering::Release);
        }
    }
}

/// Your camera before a call: its picture as the "self" preview (Teams'
/// pre-join preview), until dropped. Dropping it returns once the camera
/// is closed, so the call (or a new preview) can open it straight away.
pub struct CameraPreview {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl CameraPreview {
    pub fn start(device: Option<String>) -> anyhow::Result<Self> {
        let (w, h, fps) = capture_format(device.as_deref());
        let size = (w, h, fps);
        Self::spawn(
            device.as_deref(),
            "self".to_string(),
            size,
            true,
            None,
            None,
        )
    }

    /// The camera's own picture, without the call's video effects, as the
    /// frame `key` at about `width`x`height` and `fps` (the video clip
    /// recorder and face capture, which show and record it themselves).
    /// `ended` runs (on the capture thread) if the camera stops by itself
    /// (unplugged, or its stream failed), not when this is dropped. Setting
    /// `cancel` while it opens closes the camera again and fails.
    pub fn start_plain(
        device: Option<&str>,
        key: &str,
        size: (u32, u32, u32),
        ended: Box<dyn FnOnce() + Send>,
        cancel: &AtomicBool,
    ) -> anyhow::Result<Self> {
        Self::spawn(
            device,
            key.to_string(),
            size,
            false,
            Some(ended),
            Some(cancel),
        )
    }

    /// Whether it still shows the camera (false once the camera stopped
    /// by itself).
    pub fn running(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }

    /// `size`: (width, height, fps).
    fn spawn(
        device: Option<&str>,
        key: String,
        (w, h, fps): (u32, u32, u32),
        with_effects: bool,
        ended: Option<Box<dyn FnOnce() + Send>>,
        cancel: Option<&AtomicBool>,
    ) -> anyhow::Result<Self> {
        let avatar = device == Some(super::camera::AVATAR_DEVICE);
        let (camera, frames) =
            super::camera::CameraCapture::start_cancellable(device, w, h, fps, cancel)?;
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            // (Dropping it closes the camera.)
            drop(camera);
            anyhow::bail!("Cancelled");
        }
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let thread = std::thread::Builder::new()
            .name("ost-camera-preview".into())
            .spawn(move || {
                let _camera = camera;
                // The preview shows the video effects as they'll be sent.
                let mut effects =
                    with_effects.then(|| ost_vfx::Processor::new().avatar_frames(avatar));
                while !stop2.load(Ordering::Relaxed) {
                    match frames.recv_timeout(std::time::Duration::from_millis(50)) {
                        Ok(mut f) => {
                            if with_effects {
                                offer_still(&f.data, f.width, f.height);
                            }
                            if let Some(effects) = effects.as_mut() {
                                effects.process(f.width, f.height, &mut f.data);
                            }
                            publish_preview(&key, &f.data, f.width, f.height);
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
                super::frames::clear(&key);
                if !stop2.load(Ordering::Relaxed)
                    && let Some(ended) = ended
                {
                    ended();
                }
            })?;
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for CameraPreview {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            super::camera::finish_thread(t, super::camera::STOP_WAIT);
        }
    }
}

/// Our camera, encoded and handed out as plain RTP packets; drop it to
/// stop. The newest picture is also published as the "self" frame.
pub struct VideoSender {
    stop: Arc<AtomicBool>,
    /// Set when the peer asked for a keyframe.
    pub keyframe: Arc<AtomicBool>,
    /// A camera's sending thread: waited for when dropped, so the camera
    /// is closed by then.
    thread: Option<std::thread::JoinHandle<()>>,
}

/// Teams' Efficiency mode (Settings ▸ General): "reduces processor,
/// memory and network usage … may affect some functionality such as camera
/// resolution". On, the camera is sent at no more than 424x240
/// (EFFICIENT_FS macroblocks) and 300 kbit/s.
static EFFICIENCY: AtomicBool = AtomicBool::new(false);
const EFFICIENT_FS: u32 = (424 / 16 + 1) * (240 / 16);
const EFFICIENT_KBPS: u32 = 300;

/// The Sharing control bar's Optimize ("Optimize for video content"):
/// the shared screen is sent at a video's frame rate.
static SCREEN_MOTION: AtomicBool = AtomicBool::new(false);
const MOTION_FPS: u32 = 30;
const MOTION_KBPS: u32 = 2500;

pub fn set_screen_motion(on: bool) {
    SCREEN_MOTION.store(on, Ordering::Relaxed);
}

pub fn screen_motion() -> bool {
    SCREEN_MOTION.load(Ordering::Relaxed)
}

pub fn set_efficiency(on: bool) {
    EFFICIENCY.store(on, Ordering::Relaxed);
}

pub fn efficiency() -> bool {
    EFFICIENCY.load(Ordering::Relaxed)
}

/// What we send: 1280x720 at 30 fps, a keyframe every 2 s, as Teams sends
/// its camera in a 1:1 call (and as the avatar). A meeting's media
/// processor asks for less where it wants less (vdclc), and the call's
/// send-side estimate caps the bitrate.
pub const SEND_W: u32 = 1280;
pub const SEND_H: u32 = 720;
const SEND_FPS: u32 = 30;
/// Without a send-side estimate (a 1:1 call whose peer doesn't do
/// transport-wide congestion control) nothing backs off on a poor uplink,
/// so the camera keeps the rate it always had; the size follows it.
const SEND_KBPS: u32 = 600;
/// With a send-side estimate, the camera goes up to this: 720p30 of a
/// webcam at 1.5 Mbit/s is 41.7 dB (PSNR, camera test clip, GPU or
/// OpenH264 alike), at 2.5 Mbit/s 43.0 dB, about Teams' own 720p rate.
const SEND_KBPS_ESTIMATED: u32 = 2500;

/// How one outgoing stream is encoded.
#[derive(Clone, Copy)]
struct SendConfig {
    fps: u32,
    kbps: u32,
    /// The bitrate it may go up to once the send-side estimate says how
    /// much the uplink takes (a meeting's processor still caps it per
    /// layer); `kbps` until then.
    estimated_kbps: u32,
    /// Publish a preview of what we send under this frame key.
    preview: Option<&'static str>,
    /// Resend the last picture this often when nothing new arrives (a
    /// still screen sends no frames, but viewers joining need one).
    repeat: Option<std::time::Duration>,
    /// What Call health counts it as.
    health: super::call_health::Kind,
    /// Apply the chosen video effects (background, brightness): the
    /// camera's picture, not a shared screen.
    effects: bool,
    /// The frames are the avatar's (drawn with its own background), not a
    /// camera's: the video effects leave them as they are. Decided by the
    /// device, not by the avatar being on, so a camera still sending while
    /// the avatar takes over gets its effects (TASK-1084).
    avatar: bool,
}

/// Your avatar as the camera: Teams has the Avatars app draw at 1280 x 720
/// and sends it at about 27 fps (measured); a meeting's media processor may
/// still ask for less (vdclc), as for a camera.
pub const AVATAR_W: u32 = 1280;
pub const AVATAR_H: u32 = 720;
const AVATAR_FPS: u32 = 30;
const AVATAR: SendConfig = SendConfig {
    fps: AVATAR_FPS,
    kbps: 1500,
    estimated_kbps: 1500,
    preview: Some("self"),
    repeat: None,
    health: super::call_health::Kind::VideoSend,
    effects: true,
    avatar: true,
};

/// The capture size and rate for a camera device (the avatar's own).
fn capture_format(device: Option<&str>) -> (u32, u32, u32) {
    if device == Some(super::camera::AVATAR_DEVICE) {
        (AVATAR_W, AVATAR_H, AVATAR_FPS)
    } else {
        (SEND_W, SEND_H, SEND_FPS)
    }
}

/// What a send-side estimate (bit/s; 0 when none) leaves for video, in
/// kbit/s, after audio and packet overhead.
fn video_kbps_of(bps: u64) -> u32 {
    (((bps as f64 - 64_000.0) * 0.85) / 1000.0).max(50.0) as u32
}

/// The estimate's cap on a sender's bitrate. A meeting follows it from the
/// start. A 1:1 call starts from the estimate's own start value, which a
/// sender sending below its target never lifts (so the cap would be about
/// 463 kbit/s): there a sender keeps its own rate, as on main, until the
/// estimate has been above that rate, and from then on the cap follows
/// the estimate, down as well.
pub(crate) struct EstimateCap {
    /// Waiting for the estimate to rise above the sender's own rate (1:1
    /// calls).
    floored: bool,
}

impl EstimateCap {
    /// The cap for a sender with `control`: floored in a 1:1 call, as the
    /// call's own controls say (every sender in a call has one).
    pub(crate) fn for_sender(control: Option<&SendControl>) -> Self {
        Self::new(control.is_some_and(|c| c.one_to_one))
    }

    fn new(one_to_one: bool) -> Self {
        Self {
            floored: one_to_one,
        }
    }

    /// Whether a sender whose own rate is `kbps` goes by the call's
    /// estimate (`bps`; 0: none) yet: in a meeting whenever there is one,
    /// in a 1:1 call once the estimate has left more than `kbps` for video,
    /// and from then on (down as well).
    pub(crate) fn follows(&mut self, kbps: u32, bps: u64) -> bool {
        if bps == 0 || (self.floored && video_kbps_of(bps) <= kbps) {
            return false;
        }
        self.floored = false;
        true
    }

    /// `kbps` as the estimate caps it for this sender (`follows`).
    #[cfg(test)]
    #[cfg_attr(ost_coverage, coverage(off))]
    pub(crate) fn apply(&mut self, kbps: u32, bps: u64) -> u32 {
        if self.follows(kbps, bps) {
            kbps.min(video_kbps_of(bps))
        } else {
            kbps
        }
    }
}

const CAMERA: SendConfig = SendConfig {
    fps: SEND_FPS,
    kbps: SEND_KBPS,
    estimated_kbps: SEND_KBPS_ESTIMATED,
    preview: Some("self"),
    repeat: None,
    health: super::call_health::Kind::VideoSend,
    effects: true,
    avatar: false,
};

/// What you share, as sent: the compact view's share preview (Teams'
/// SharingPreview in its gallery call monitor).
pub const SHARE_PREVIEW: &str = "myshare";

/// The latest screen share's turn: a share's sending thread, exiting after
/// the next share started, leaves that one's preview alone.
static SHARE_PREVIEW_TURN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A shared screen: up to 1280x720 at 10 fps, sharper (more bits a
/// frame) than the camera, as text has to stay readable.
#[cfg(feature = "screencast")]
const SCREEN: SendConfig = SendConfig {
    fps: 10,
    kbps: 1500,
    estimated_kbps: 1500,
    preview: Some(SHARE_PREVIEW),
    repeat: Some(std::time::Duration::from_secs(1)),
    health: super::call_health::Kind::ShareSend,
    effects: false,
    avatar: false,
};

/// What a meeting's media processor asks our camera for (Teams' `vdclc`):
/// at most `max_fs` macroblocks a frame, `max_kbps`, `max_fps`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SendLimits {
    pub max_fs: u32,
    pub max_kbps: u32,
    pub max_fps: u32,
    /// The macroblocks a second the peer's level takes (0: no such limit):
    /// a smaller frame than `max_fs` may go at more frames a second
    /// (`fps_at`).
    pub max_mbps: u32,
    /// An explicit frame-rate cap (the peer's max-fps; 0: none): it holds at
    /// any frame size, where the level's rate is worked out again.
    pub fps_cap: u32,
}

impl SendLimits {
    /// The frame rate these limits take at frames of `fs` macroblocks: the
    /// level's macroblocks a second at that size, held to an explicit cap.
    fn fps_at(&self, fs: u32) -> u32 {
        let largest = (SEND_W / 16) * (SEND_H / 16);
        if self.max_mbps == 0 {
            return self.max_fps;
        }
        // Any size (0): the largest we send.
        let fs = if fs == 0 { largest } else { fs.min(largest) };
        let level = (self.max_mbps / fs).clamp(1, SEND_FPS);
        match self.fps_cap {
            0 => level,
            cap => level.min(cap),
        }
    }
}

/// The latest limits, shared between the media control plane and the
/// sender.
#[derive(Default)]
pub struct SendControl {
    limits: std::sync::Mutex<Option<SendLimits>>,
    /// What the peer's negotiated H.264 level takes, if that is less than
    /// we would send.
    ceiling: std::sync::Mutex<Option<SendLimits>>,
    /// A 1:1 call (no media processor): the sender keeps its own rate
    /// until the send-side estimate has been above it (`EstimateCap`).
    one_to_one: bool,
    /// A 1:1 call whose answer isn't a media processor's (a 1:1 call
    /// escalated to a group call is not marked a meeting): its keyframes
    /// are the one receiver's (`KeyframeGate`). Only the keyframes go by
    /// it; the rate goes by `one_to_one`.
    peer_to_peer: bool,
}

impl SendControl {
    /// A call's control for one of its senders; `meeting` as the call is.
    /// `processor`: the offer it was made from is a media processor's
    /// (a 1:1 call escalated to a group call is not marked a meeting), and
    /// then the call is not one with a single receiver.
    pub fn for_call(meeting: bool, processor: bool) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            one_to_one: !meeting,
            peer_to_peer: !meeting && !processor,
            ..Self::default()
        })
    }

    pub fn set(&self, l: SendLimits) {
        *self.limits.lock().unwrap_or_else(|e| e.into_inner()) = Some(l);
    }

    /// The most the peer's negotiated level takes (see
    /// [`negotiated_limits`]; None: all we send); a processor's request may
    /// ask for less. Set again whenever an answer negotiates the camera.
    pub fn set_ceiling(&self, l: Option<SendLimits>) {
        *self.ceiling.lock().unwrap_or_else(|e| e.into_inner()) = l;
    }

    /// The bitrate the peer's negotiated level takes (kbit/s; u32::MAX:
    /// none below what we send). Unlike a processor's request, which moves
    /// every second or so and comes with a frame size of its own, it lasts
    /// the call.
    pub(super) fn level_kbps(&self) -> u32 {
        self.ceiling
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .map_or(u32::MAX, |c| c.max_kbps)
    }

    /// The processor's latest request, held to the negotiated ceiling.
    #[cfg(test)]
    #[cfg_attr(ost_coverage, coverage(off))]
    pub(super) fn get(&self) -> Option<SendLimits> {
        self.get_at(0)
    }

    /// The processor's latest request, held to the negotiated ceiling, for
    /// frames the sender itself holds to `local_fs` macroblocks
    /// (efficiency mode, the bitrate scaler, CPU overuse; 0: none). The
    /// level's frame rate is taken at the size sent, not at the largest
    /// it takes: Baseline 3.0 raised to 720p frames takes 11 fps at 720p,
    /// but 30 at efficiency mode's size. A peer's max-fps and a
    /// processor's rate still hold.
    pub(super) fn get_at(&self, local_fs: u32) -> Option<SendLimits> {
        let asked = *self.limits.lock().unwrap_or_else(|e| e.into_inner());
        let ceiling = *self.ceiling.lock().unwrap_or_else(|e| e.into_inner());
        let sent = |fs: u32| smallest_fs([fs, local_fs]);
        match (asked, ceiling) {
            (Some(a), Some(c)) => {
                // The frame rate the level takes at the size asked for,
                // not at the largest frame it takes.
                // A zero in a processor's layer (max-fs=0, max-br=0) is
                // no value: it never lifts the peer's ceiling.
                let max_fs = smallest_fs([a.max_fs, c.max_fs]);
                Some(SendLimits {
                    max_fs,
                    max_kbps: match a.max_kbps {
                        0 => c.max_kbps,
                        k => k.min(c.max_kbps),
                    },
                    max_fps: a.max_fps.min(c.fps_at(sent(max_fs))),
                    max_mbps: c.max_mbps,
                    fps_cap: c.fps_cap,
                })
            }
            (None, Some(c)) => Some(SendLimits {
                max_fps: c.fps_at(sent(c.max_fs)),
                ..c
            }),
            (a, None) => a,
        }
    }
}

/// What H.264 level `profile` (a profile-level-id, hex) takes, in
/// macroblocks a frame and a second (Table A-1 of the standard), as the
/// peer's `fmtp` (`max-fs`, `max-mbps` raise them, RFC 6184) allows. The
/// frame rate is what the second's macroblocks leave at the largest frame
/// we send (no larger than the peer's frame limit): a peer that takes
/// 1080p frames but 720p30's macroblocks a second gets 720p30.
/// `None` when the level is unknown or takes all we send.
pub fn negotiated_limits(profile: &str, fmtp: &str) -> Option<SendLimits> {
    fmtp_limits(profile, fmtp, false)
}

/// [`negotiated_limits`] for a 1:1 peer's re-offer, where Teams' `max-fs`
/// and `max-mbps` are what its video tile shows, not a raise of the level:
/// Teams' P2P video subscription ("video-subscription-v1", on the data
/// channel) falls back to a re-offer carrying the subscription in the
/// H.264 fmtp when the other side doesn't answer it within 5 s (Teams web,
/// live 2026-12-21: `profile-level-id=42e01f;max-fs=2040;max-mbps=67500;
/// max-fps=3000` for a 960x540 tile, at level 3.1, which takes 720p). There
/// they cap the camera, below the level too. A zero is no value.
pub fn subscribed_limits(profile: &str, fmtp: &str) -> Option<SendLimits> {
    fmtp_limits(profile, fmtp, true)
}

fn fmtp_limits(profile: &str, fmtp: &str, subscribed: bool) -> Option<SendLimits> {
    let level = u32::from_str_radix(profile.get(4..6)?, 16).ok()?;
    // Level 1b is 1.1's number with constraint_set3 (A.3.1).
    let level_1b = u8::from_str_radix(profile.get(2..4)?, 16).ok()? & 0x10 != 0;
    // Table A-1: macroblocks a second, a frame, and the bitrate (MaxBR, in
    // kbit/s for Baseline and Main, cpbBrVclFactor 1000).
    let (mbps, fs, br) = match level {
        10 => (1485, 99, 64),
        11 if level_1b => (1485, 99, 128),
        11 => (3000, 396, 192),
        12 => (6000, 396, 384),
        13 => (11880, 396, 768),
        20 => (11880, 396, 2000),
        21 => (19800, 792, 4000),
        22 => (20250, 1620, 4000),
        30 => (40500, 1620, 10000),
        31 => (108000, 3600, 14000),
        32 => (216000, 5120, 20000),
        40 => (245760, 8192, 20000),
        41 => (245760, 8192, 50000),
        42 => (522240, 8704, 50000),
        50 => (589824, 22080, 135000),
        51 => (983040, 36864, 240000),
        52 => (2073600, 36864, 240000),
        // A level we don't know takes at least what we send: only explicit
        // limits (max-fps) hold.
        _ => (u32::MAX, u32::MAX, u32::MAX),
    };
    let param = |k: &str| {
        fmtp.split(';').find_map(|kv| {
            let (key, v) = kv.split_once('=')?;
            (key.trim().eq_ignore_ascii_case(k))
                .then(|| v.trim().parse::<u32>().ok())
                .flatten()
        })
    };
    let (fs, mbps) = match subscribed {
        // What the tile takes, where the re-offer says (the level elsewhere).
        true => (
            param("max-fs").filter(|&v| v > 0).unwrap_or(fs),
            param("max-mbps").filter(|&v| v > 0).unwrap_or(mbps),
        ),
        // RFC 6184 8.1: they only raise the level's.
        false => (
            fs.max(param("max-fs").unwrap_or(0)),
            mbps.max(param("max-mbps").unwrap_or(0)),
        ),
    };
    // max-br raises the level's bitrate too, never lowers it (RFC 6184
    // 8.1); raising the frame size or rate leaves it as it is.
    let br = br.max(param("max-br").unwrap_or(0));
    let largest_sent = (SEND_W / 16) * (SEND_H / 16);
    // An explicit `max-fps` (hundredths of a frame a second, as Teams
    // writes it: 1500 is 15 fps) holds the rate too.
    let max_fps = fmtp.split(';').find_map(|kv| {
        let (key, v) = kv.split_once('=')?;
        (key.trim().eq_ignore_ascii_case("max-fps"))
            .then(|| v.trim().parse::<f64>().ok())
            .flatten()
            .filter(|f| *f >= 100.0)
            .map(|f| (f / 100.0).floor() as u32)
    });
    let fps = (mbps / fs.min(largest_sent))
        .min(max_fps.unwrap_or(u32::MAX))
        .clamp(1, SEND_FPS);
    (fs < largest_sent || fps < SEND_FPS || br < SEND_KBPS_ESTIMATED).then_some(SendLimits {
        // No larger than we send: a level we don't know (u32::MAX) or a
        // peer's max-fs far past it would overflow what reckons in pixels
        // (the overuse steps' cap * 256).
        max_fs: fs.min(largest_sent),
        max_kbps: br,
        max_fps: fps,
        max_mbps: mbps,
        fps_cap: max_fps.unwrap_or(0),
    })
}

/// One layer of a `vdclc` message ("KeyFrame=1;max-br=291;max-fps=1500.000000;
/// max-fs=405;…"): the limits, and whether a keyframe is wanted. `max-fps`
/// is in hundredths.
pub fn parse_layer(layer: &str) -> Option<(SendLimits, bool)> {
    let field = |k: &str| {
        layer.split(';').find_map(|kv| {
            let (key, v) = kv.split_once('=')?;
            (key.trim() == k)
                .then(|| v.trim().parse::<f64>().ok())
                .flatten()
        })
    };
    Some((
        SendLimits {
            max_fs: field("max-fs")? as u32,
            max_kbps: field("max-br")? as u32,
            max_fps: ((field("max-fps")? / 100.0).round() as u32).max(1),
            max_mbps: 0,
            fps_cap: 0,
        },
        field("KeyFrame").is_some_and(|k| k >= 1.0),
    ))
}

/// What a camera encoder is made for: width, height, kbit/s, frame rate,
/// and the bitrate of the peer's negotiated level (kbit/s, as
/// `SendControl::level_kbps` has it).
type EncoderKey = (u32, u32, u32, u32, u32);

/// What a frame needs of the camera's encoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EncoderChange {
    /// The one it has.
    Keep,
    /// A new bitrate, set in place (no keyframe).
    Bitrate,
    /// A new encoder (and a keyframe).
    New,
}

/// What the encoder made for `made` (none yet: None) needs to send as
/// `want`. A new size, frame rate or negotiated level takes a new encoder:
/// the GPU encoder chooses its level, and so its SPS, for the negotiated
/// level when it's made, so a peer that renegotiates a lower level gets a
/// stream at it, and one that renegotiates a higher one isn't held to the
/// lower.
fn encoder_change(made: Option<EncoderKey>, want: EncoderKey) -> EncoderChange {
    match made {
        Some(m) if m == want => EncoderChange::Keep,
        Some(m) if (m.0, m.1, m.3, m.4) == (want.0, want.1, want.3, want.4) => {
            EncoderChange::Bitrate
        }
        _ => EncoderChange::New,
    }
}

/// The largest frame the sender will send (macroblocks; 0: any): what it
/// holds frames to itself (efficiency mode, the bitrate scaler's step, CPU
/// overuse's step) and the camera's own size, which nothing enlarges. The
/// level's frame rate is taken there: a 640x480 camera (1200 macroblocks)
/// for a peer whose level takes 720p at 11 fps goes at 30.
fn held_fs(efficient: bool, scaler_fs: u32, overuse_fs: u32, capture_fs: u32) -> u32 {
    smallest_fs([
        if efficient { EFFICIENT_FS } else { 0 },
        scaler_fs,
        overuse_fs,
        capture_fs,
    ])
}

/// The most a camera is sent at for a frame whose shorter side is
/// `short` (kbit/s): Teams' send table's maxBr for that size (26334's web
/// calling, RES_TABLE.SEND_240P: 320x180 175, 426x240 500, 640x360 575,
/// 960x540 1125, 1280x720 2500), so a peer showing 640x360 isn't sent 2.5
/// Mbit/s of it. Larger than 720p: no cap.
fn size_kbps(short: u32) -> u32 {
    const SEND: [(u32, u32); 5] = [(180, 175), (240, 500), (360, 575), (540, 1125), (720, 2500)];
    SEND.iter()
        .find(|&&(side, _)| short <= side)
        .map_or(u32::MAX, |&(_, kbps)| kbps)
}

/// The bitrate for a camera frame `size`: a 1:1 call's (`one_to_one`, no
/// media processor) held to [`size_kbps`]; a meeting's as it is (the
/// processor asks for each layer's own, vdclc), and a shared screen's.
fn camera_kbps(kbps: u32, size: (u32, u32), one_to_one: bool) -> u32 {
    match one_to_one {
        true => kbps.min(size_kbps(size.0.min(size.1))),
        false => kbps,
    }
}

/// What a camera publishes as its demand (kbit/s), which the call's other
/// video senders' shares are worked out from: `want` held, like the rate
/// it is sent at ([`camera_kbps`]), to Teams' rate for the size its frames
/// (`capture`, (0, 0) before the first) are held to by the peer's request
/// and efficiency mode (`held_fs`, macroblocks, 0: none). A 1:1 camera a
/// peer asks for at 640x360 is sent at 575 kbit/s at most, and a screen
/// shared beside it may have the rest. The bitrate and CPU steps don't
/// count: they recover by the share the camera is given, not by what it
/// asks for.
fn demand_kbps(want: u32, capture: (u32, u32), held_fs: u32, one_to_one: bool) -> u32 {
    if capture.0 == 0 || capture.1 == 0 {
        return want;
    }
    camera_kbps(want, fit_to_fs(capture.0, capture.1, held_fs), one_to_one)
}

/// What a camera is sent at without an estimate (kbit/s): `kbps` (its
/// rate as [`rates`] has it without one) under efficiency mode's cap and,
/// in a 1:1 call, Teams' rate for the size it is held to
/// ([`demand_kbps`]). A 1:1 call's estimate must have been above this,
/// not the rate before those caps, before the camera follows it
/// ([`EstimateCap`]).
fn own_kbps(
    kbps: u32,
    efficient: bool,
    capture: (u32, u32),
    held_fs: u32,
    one_to_one: bool,
) -> u32 {
    let kbps = if efficient {
        kbps.min(EFFICIENT_KBPS)
    } else {
        kbps
    };
    demand_kbps(kbps, capture, held_fs, one_to_one)
}

/// The largest even size with the picture's shape that fits `max_fs`
/// 16x16 macroblocks (never larger than it is).
pub fn fit_to_fs(w: u32, h: u32, max_fs: u32) -> (u32, u32) {
    let mbs = |w: u32, h: u32| w.div_ceil(16) * h.div_ceil(16);
    if max_fs == 0 || mbs(w, h) <= max_fs {
        return (w, h);
    }
    let scale = ((max_fs * 256) as f64 / (w * h) as f64).sqrt();
    let mut nw = ((w as f64 * scale) as u32) & !1;
    let mut nh = ((h as f64 * scale) as u32) & !1;
    while nw > 2 && nh > 2 && mbs(nw, nh) > max_fs {
        nw -= 2;
        nh = ((nw as u64 * h as u64 / w as u64) as u32) & !1;
    }
    (nw.max(2), nh.max(2))
}

/// One plane halved into `dst` (`hw` wide): each output pixel the mean of
/// a 2x2 block (an odd last column or row left out).
fn halve_into(src: &[u8], w: usize, dst: &mut [u8], hw: usize) {
    for (y, row) in dst.chunks_exact_mut(hw).enumerate() {
        let a = &src[2 * y * w..2 * y * w + 2 * hw];
        let b = &src[(2 * y + 1) * w..(2 * y + 1) * w + 2 * hw];
        for ((o, pa), pb) in row.iter_mut().zip(a.chunks_exact(2)).zip(b.chunks_exact(2)) {
            let sum = pa[0] as u16 + pa[1] as u16 + pb[0] as u16 + pb[1] as u16;
            *o = ((sum + 2) >> 2) as u8;
        }
    }
}

/// One plane halved, as a new plane.
fn halve_plane(src: &[u8], w: usize, h: usize) -> (Vec<u8>, usize, usize) {
    let (hw, hh) = (w / 2, h / 2);
    let mut out = vec![0u8; hw * hh];
    halve_into(src, w, &mut out, hw);
    (out, hw, hh)
}

/// One plane resized, appended to `out`. While it shrinks by half or more
/// it is halved (2x2 means), so a large step down doesn't alias; a halving
/// that lands on the size is written straight out (a 1280x720 camera sent
/// at 640x360: the values bilinear sampling gives there, 18x faster). The
/// rest is bilinear: each output column's two source columns and weight
/// are worked out once, and every row is blended from its two source rows
/// in 8.8 fixed point, which the compiler vectorises (TASK-0867: 5x faster
/// than per-pixel float sampling, the same picture within one level; the
/// camera's frames and the encoder's, every frame, were up to a third of a
/// core).
fn scale_plane(src: &[u8], w: usize, h: usize, nw: usize, nh: usize, out: &mut Vec<u8>) {
    let start = out.len();
    out.resize(start + nw * nh, 0);
    if nw == 0 || nh == 0 {
        return;
    }
    let dst = &mut out[start..];
    let mut halved;
    let (mut src, mut w, mut h) = (src, w, h);
    while w >= 2 * nw && h >= 2 * nh && w >= 2 && h >= 2 {
        if w == 2 * nw && h == 2 * nh {
            halve_into(src, w, dst, nw);
            return;
        }
        let (p, hw, hh) = halve_plane(src, w, h);
        halved = p;
        (src, w, h) = (&halved, hw, hh);
    }
    // Where output position `i` of `n` samples a side `len` long: its two
    // neighbours and the second one's weight out of 256.
    let at = |i: usize, n: usize, len: usize| {
        let s = ((i as f32 + 0.5) * (len as f32 / n as f32) - 0.5).clamp(0.0, (len - 1) as f32);
        let i0 = s as usize;
        (
            i0,
            (i0 + 1).min(len - 1),
            (s.fract() * 256.0).round() as u32,
        )
    };
    let cols: Vec<(usize, usize, u32)> = (0..nw).map(|x| at(x, nw, w)).collect();
    let (mut top, mut bottom) = (vec![0u32; nw], vec![0u32; nw]);
    for (y, row) in dst.chunks_exact_mut(nw).enumerate() {
        let (y0, y1, wy) = at(y, nh, h);
        let (ra, rb) = (&src[y0 * w..(y0 + 1) * w], &src[y1 * w..(y1 + 1) * w]);
        for ((t, b), &(x0, x1, wx)) in top.iter_mut().zip(bottom.iter_mut()).zip(cols.iter()) {
            *t = ra[x0] as u32 * (256 - wx) + ra[x1] as u32 * wx;
            *b = rb[x0] as u32 * (256 - wx) + rb[x1] as u32 * wx;
        }
        for ((o, &t), &b) in row.iter_mut().zip(top.iter()).zip(bottom.iter()) {
            *o = ((t * (256 - wy) + b * wy + 32768) >> 16) as u8;
        }
    }
}

/// An I420 frame resized to `nw`x`nh` (even sizes).
pub fn scale_i420(data: &[u8], w: u32, h: u32, nw: u32, nh: u32) -> Vec<u8> {
    let (w, h, nw, nh) = (w as usize, h as usize, nw as usize, nh as usize);
    let mut out = Vec::with_capacity(nw * nh * 3 / 2);
    let y_len = w * h;
    let c_len = (w / 2) * (h / 2);
    scale_plane(&data[..y_len], w, h, nw, nh, &mut out);
    scale_plane(
        &data[y_len..y_len + c_len],
        w / 2,
        h / 2,
        nw / 2,
        nh / 2,
        &mut out,
    );
    scale_plane(
        &data[y_len + c_len..y_len + 2 * c_len],
        w / 2,
        h / 2,
        nw / 2,
        nh / 2,
        &mut out,
    );
    out
}

/// One sending line's RTP position (its SSRC, the next sequence number and
/// the timestamp clock), kept across the senders that take turns on it: the
/// camera turned off and on again, a second share in the same call. A new
/// sender carries on where the last one stopped, as a WebRTC sender does
/// when its track is replaced. Starting the numbers over would send packet
/// indexes SRTP has already used (the same keystream again), and the
/// meeting's media processor drops them as replays: the picture never
/// reaches anyone (TASK-0324).
pub struct RtpLine {
    ssrc: u32,
    next_seq: AtomicU16,
    epoch: std::time::Instant,
    /// The bitrate its sender encodes at (kbit/s; 0 until one starts): what
    /// the line's packets are paced to.
    target_kbps: std::sync::atomic::AtomicU32,
    /// Lost packets of this line are resent (RTX is negotiated for it).
    resending: AtomicBool,
}

impl RtpLine {
    pub fn new(ssrc: u32) -> Arc<Self> {
        Arc::new(Self {
            ssrc,
            next_seq: AtomicU16::new((ssrc >> 7) as u16),
            epoch: std::time::Instant::now(),
            target_kbps: std::sync::atomic::AtomicU32::new(0),
            resending: AtomicBool::new(false),
        })
    }

    /// Whether lost packets of this line are resent now (RTX negotiated).
    pub(crate) fn set_resending(&self, on: bool) {
        self.resending.store(on, Ordering::Relaxed);
    }

    pub(crate) fn resending(&self) -> bool {
        self.resending.load(Ordering::Relaxed)
    }

    pub fn ssrc(&self) -> u32 {
        self.ssrc
    }

    /// The sender's encoder now aims at `kbps`.
    pub(crate) fn set_target_kbps(&self, kbps: u32) {
        self.target_kbps.store(kbps, Ordering::Relaxed);
    }

    /// What the line's sender aims at, in bit/s (0: none yet).
    pub(crate) fn target_bps(&self) -> u64 {
        u64::from(self.target_kbps.load(Ordering::Relaxed)) * 1000
    }

    /// The next packet's sequence number (unique even while an old sender
    /// is still finishing beside a new one).
    pub(crate) fn take_seq(&self) -> u16 {
        self.next_seq.fetch_add(1, Ordering::Relaxed)
    }

    /// Whether nothing has been numbered since `last` (a probe on the RTX
    /// stream goes only while no media waits behind it).
    pub(crate) fn numbered_last(&self, last: u16) -> bool {
        self.next_seq.load(Ordering::Acquire) == last.wrapping_add(1)
    }

    /// The sequence number after `last`, if nothing has taken it yet: a
    /// probe numbers on from the last packet sent only while no other
    /// packet has been numbered, so it never overtakes media waiting to go.
    pub(crate) fn take_seq_after(&self, last: u16) -> Option<u16> {
        let next = last.wrapping_add(1);
        self.next_seq
            .compare_exchange(
                next,
                next.wrapping_add(1),
                Ordering::AcqRel,
                Ordering::Relaxed,
            )
            .ok()
    }

    /// The RTP timestamp now (90 kHz from when the line was set up).
    fn timestamp(&self) -> u32 {
        (self.epoch.elapsed().as_micros() * 90 / 1000) as u32
    }
}

/// A padding-only RTP packet (RFC 3550 5.1: the P bit, `pad` bytes of
/// which the last says how many), for bandwidth probes: receivers skip it
/// as media but report its arrival in transport-wide feedback.
pub fn padding_packet(pt: u8, seq: u16, timestamp: u32, ssrc: u32, pad: usize) -> Vec<u8> {
    let pad = pad.clamp(1, 255);
    let mut p = Vec::with_capacity(12 + pad);
    p.push(0xA0);
    p.push(pt & 0x7f);
    p.extend_from_slice(&seq.to_be_bytes());
    p.extend_from_slice(&timestamp.to_be_bytes());
    p.extend_from_slice(&ssrc.to_be_bytes());
    p.resize(12 + pad, 0);
    p[11 + pad] = pad as u8;
    p
}

impl VideoSender {
    /// Open the camera (`device`, else /dev/video0) and start sending RTP
    /// packets (payload type `pt`) on `line` to `out`; in a meeting,
    /// `control` carries what the media processor asks for, and `bwe` is
    /// the call's send-side estimate when it has one.
    pub fn start(
        out: tokio::sync::mpsc::UnboundedSender<Vec<u8>>,
        pt: u8,
        line: Arc<RtpLine>,
        device: Option<String>,
        control: Option<Arc<SendControl>>,
        bwe: Option<super::send_bwe::Shared>,
    ) -> anyhow::Result<Self> {
        let (w, h, fps) = capture_format(device.as_deref());
        let cfg = if device.as_deref() == Some(super::camera::AVATAR_DEVICE) {
            AVATAR
        } else {
            CAMERA
        };
        let (camera, frames) = super::camera::CameraCapture::start(device.as_deref(), w, h, fps)?;
        let stop = Arc::new(AtomicBool::new(false));
        let keyframe = Arc::new(AtomicBool::new(true));
        let (stop2, key2) = (stop.clone(), keyframe.clone());
        let thread = std::thread::Builder::new()
            .name("ost-video-tx".into())
            .spawn(move || {
                let _camera = camera;
                send_loop(
                    frames,
                    RtpOut {
                        tx: out,
                        pt,
                        line,
                        bwe,
                    },
                    &stop2,
                    &key2,
                    cfg,
                    control,
                );
                super::frames::clear("self");
            })?;
        Ok(Self {
            stop,
            keyframe,
            thread: Some(thread),
        })
    }

    /// Send a screen capture's frames (payload type `pt`) on `line` to `out`.
    #[cfg(feature = "screencast")]
    pub fn start_screen(
        out: tokio::sync::mpsc::UnboundedSender<Vec<u8>>,
        pt: u8,
        line: Arc<RtpLine>,
        capture: super::screencast::ScreenCapture,
        frames: mpsc::Receiver<super::camera::YuvFrame>,
        control: Option<Arc<SendControl>>,
        bwe: Option<super::send_bwe::Shared>,
    ) -> anyhow::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let keyframe = Arc::new(AtomicBool::new(true));
        let (stop2, key2) = (stop.clone(), keyframe.clone());
        let turn = SHARE_PREVIEW_TURN.fetch_add(1, Ordering::SeqCst) + 1;
        std::thread::Builder::new()
            .name("ost-share-tx".into())
            .spawn(move || {
                let _capture = capture;
                send_loop(
                    frames,
                    RtpOut {
                        tx: out,
                        pt,
                        line,
                        bwe,
                    },
                    &stop2,
                    &key2,
                    SCREEN,
                    control,
                );
                // The capture ended (or we were stopped): say so.
                stop2.store(true, Ordering::Relaxed);
                if SHARE_PREVIEW_TURN.load(Ordering::SeqCst) == turn {
                    super::frames::clear(SHARE_PREVIEW);
                }
            })?;
        Ok(Self {
            stop,
            keyframe,
            thread: None,
        })
    }
}

impl VideoSender {
    /// Whether sending has ended (stopped, or its source went away).
    pub fn ended(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

impl Drop for VideoSender {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            super::camera::finish_thread(t, super::camera::STOP_WAIT);
        }
    }
}

/// Where a sender's RTP goes: the channel, its payload type and line, and
/// the call's send-side estimate when it has one (its own: another call,
/// a held one say, has its own).
struct RtpOut {
    tx: tokio::sync::mpsc::UnboundedSender<Vec<u8>>,
    pt: u8,
    line: Arc<RtpLine>,
    /// The call's send-side estimate, when it has one.
    bwe: Option<super::send_bwe::Shared>,
}

/// A fixed size and frame rate for the camera's stream, in test builds
/// only (`OST_TEST_VIDEO_SEND=960x540@15`, see [`crate::dev_env`]): live
/// comparisons of size against rate (TASK-0921).
fn forced_send() -> Option<(u32, u32, u32)> {
    static FORCED: std::sync::OnceLock<Option<(u32, u32, u32)>> = std::sync::OnceLock::new();
    *FORCED.get_or_init(|| {
        let forced =
            crate::dev_env_string("OST_TEST_VIDEO_SEND").and_then(|v| parse_forced_send(&v));
        if let Some((w, h, fps)) = forced {
            tracing::info!(
                w,
                h,
                fps,
                "camera sent at a fixed size and rate (OST_TEST_VIDEO_SEND)"
            );
        }
        forced
    })
}

/// `WxH@FPS` as (width, height, fps): even sides, 1-60 fps.
fn parse_forced_send(v: &str) -> Option<(u32, u32, u32)> {
    let (size, fps) = v.trim().split_once('@')?;
    let (w, h) = size.split_once('x')?;
    let (w, h, fps): (u32, u32, u32) = (w.parse().ok()?, h.parse().ok()?, fps.parse().ok()?);
    (w >= 2 && h >= 2 && (1..=60).contains(&fps)).then_some((w & !1, h & !1, fps))
}

/// WebRTC's CPU overuse detection, for the camera: when the effects (if
/// any are on) and the encoder take most of each frame's time, the camera is sent a step
/// smaller (before the effects, so they cost less too), and a step larger
/// again once that would leave room.
pub struct Overuse {
    /// Index into OVERUSE_FS.
    level: usize,
    /// The share of a frame's time spent, eased over about a second.
    busy: f64,
    /// Since when the camera has been over OVERUSE_HIGH (a step down
    /// after OVERUSE_DOWN of it), and since when a step up would have had
    /// room (a step up after OVERUSE_UP of it). A brief stall that eases
    /// back under starts neither clock again from where it was.
    over: Option<std::time::Instant>,
    room: Option<std::time::Instant>,
    /// The camera's own frame size (pixels), what step 0 sends.
    camera_px: u32,
    /// What the sent picture is capped at after the step (a meeting's
    /// layer request, efficiency mode; macroblocks, 0: none).
    cap_fs: u32,
    /// The time a frame has at the next larger step (None: as now): a
    /// peer's level takes a larger frame at a lower rate.
    up_interval: Option<std::time::Duration>,
}

/// The steps (16x16 macroblocks a frame): as it is, 960x540, 640x360.
const OVERUSE_FS: [u32; 3] = [0, 2040, 920];
/// Over this share of the frame time for OVERUSE_DOWN: a step down.
const OVERUSE_HIGH: f64 = 0.8;
const OVERUSE_DOWN: std::time::Duration = std::time::Duration::from_secs(2);
/// Under this share (at the larger size) for OVERUSE_UP: a step up.
const OVERUSE_LOW: f64 = 0.5;
const OVERUSE_UP: std::time::Duration = std::time::Duration::from_secs(10);

impl Default for Overuse {
    fn default() -> Self {
        Self::new()
    }
}

impl Overuse {
    pub fn new() -> Self {
        Self {
            level: 0,
            busy: 0.0,
            over: None,
            room: None,
            camera_px: SEND_W * SEND_H,
            cap_fs: 0,
            up_interval: None,
        }
    }

    /// The camera's frame as it comes, before any step down: what a step
    /// back up to "as it is" would cost.
    pub fn camera_size(&mut self, w: u32, h: u32) {
        self.camera_px = (w * h).max(1);
    }

    /// What the picture is capped at after this step (macroblocks, 0:
    /// none): a step up costs at most that, whatever its own size.
    pub fn cap(&mut self, max_fs: u32) {
        self.cap_fs = max_fs;
    }

    /// The time a frame would have at the next larger step (the peer's
    /// level may take that size only at a lower rate): a step up is judged
    /// at the rate it would be sent at, not at this step's.
    pub fn up_interval(&mut self, interval: std::time::Duration) {
        self.up_interval = Some(interval);
    }

    /// The next larger step's frame size (macroblocks, 0: the camera's
    /// own), if there is one.
    pub fn up_fs(&self) -> Option<u32> {
        self.level.checked_sub(1).map(|up| OVERUSE_FS[up])
    }

    /// The largest frame size now (0: any).
    pub fn max_fs(&self) -> u32 {
        OVERUSE_FS[self.level]
    }

    /// A frame of `w` x `h` took `spent` of its `interval`: the new step,
    /// if it changes.
    pub fn note(
        &mut self,
        spent: std::time::Duration,
        interval: std::time::Duration,
        size: (u32, u32),
    ) -> Option<usize> {
        self.note_at(std::time::Instant::now(), spent, interval, size)
    }

    /// [`Overuse::note`] at `now`.
    fn note_at(
        &mut self,
        now: std::time::Instant,
        spent: std::time::Duration,
        interval: std::time::Duration,
        (w, h): (u32, u32),
    ) -> Option<usize> {
        let share = spent.as_secs_f64() / interval.as_secs_f64().max(1e-3);
        self.busy = self.busy * 0.95 + share * 0.05;
        // How long a condition has held without a break (0: it doesn't).
        let held = |since: &mut Option<std::time::Instant>, holds: bool| {
            if holds {
                now.saturating_duration_since(*since.get_or_insert(now))
            } else {
                *since = None;
                std::time::Duration::ZERO
            }
        };
        let over = self.busy > OVERUSE_HIGH && self.level + 1 < OVERUSE_FS.len();
        // What a frame would cost a step larger.
        let room = self.level > 0 && {
            let up = match OVERUSE_FS[self.level - 1] {
                0 => self.camera_px as f64,
                // A camera smaller than the step is sent as it is.
                fs => ((fs * 256) as f64).min(self.camera_px as f64),
            };
            // As sent: no larger than the cap after the step.
            let up = match self.cap_fs {
                0 => up,
                cap => up.min((cap * 256) as f64),
            };
            // At the rate it would be sent at there (never faster than now).
            let rate = self.up_interval.map_or(1.0, |u| {
                (interval.as_secs_f64() / u.as_secs_f64().max(1e-3)).min(1.0)
            });
            self.busy * up / ((w * h).max(1) as f64) * rate < OVERUSE_LOW
        };
        let next = if held(&mut self.over, over) >= OVERUSE_DOWN {
            self.level + 1
        } else if held(&mut self.room, room) >= OVERUSE_UP {
            self.level - 1
        } else {
            return None;
        };
        self.level = next;
        (self.over, self.room) = (None, None);
        // Measured afresh at the new size.
        self.busy = OVERUSE_HIGH * 0.75;
        Some(next)
    }
}

/// WebRTC's quality scaler, for the camera: at a low bitrate a smaller
/// picture is sharper than a 720p one starved of bits, so the size follows
/// the bitrate. Steps are rare (each one is a new encoder and a keyframe):
/// down after the rate stays too low for BITRATE_DOWN, up only after it
/// stays clearly above the larger size's need, with room for that size's
/// first keyframe, for all of BITRATE_UP (longer than an estimate's
/// sawtooth on a tight link, so its peaks don't count).
pub struct BitrateScaler {
    /// Index into BITRATE_FS.
    level: usize,
    /// Since when the rate has been under this size's minimum.
    below: Option<std::time::Instant>,
    /// Since when the rate has been over the next larger size's threshold.
    above: Option<std::time::Instant>,
}

/// The steps (16x16 macroblocks a frame): as it is (any), 960x540,
/// 640x360, 480x270, 320x180.
const BITRATE_FS: [u32; 5] = [0, 2040, 920, 510, 240];
/// The least kbit/s a size is worth at 30 fps, below which the next smaller
/// one looks better. They follow WebRTC's default bitrate limits per
/// resolution (about 1 Mbit/s for 720p, 500 for 540p, 250 for 360p) and
/// 150 for 270p; the smallest has no minimum.
const BITRATE_MIN_KBPS: [u32; 5] = [1000, 500, 250, 150, 0];
/// A larger size is only returned to at this much over its minimum, so a
/// rate hovering around a limit doesn't flip back and forth.
const BITRATE_UP_MARGIN: f64 = 1.3;
/// A step up starts with a keyframe of about this many frames' bits, sent
/// at once: the rate must have room for it on top, or on a link at its
/// limit the keyframe is what gets lost (and the picture freezes).
const BITRATE_UP_KEYFRAME_FRAMES: f64 = 8.0;
const BITRATE_DOWN: std::time::Duration = std::time::Duration::from_secs(2);
/// How long the rate must stay over a step up's need without a dip: a
/// send-side estimate on a capped link saws between its limit and about
/// 0.6 of it over 20 s or so, and a step up on a peak lands at the link's
/// edge (measured on a 1 Mbit/s link, 2026-12-17: 540p at 857 kbit/s from
/// a 10 s peak, then a 5 s freeze).
const BITRATE_UP: std::time::Duration = std::time::Duration::from_secs(30);

impl Default for BitrateScaler {
    fn default() -> Self {
        Self::new()
    }
}

impl BitrateScaler {
    pub fn new() -> Self {
        Self {
            level: 0,
            below: None,
            above: None,
        }
    }

    /// A scaler starting at the step `kbps` at `fps` suits (the largest
    /// whose minimum it reaches; as it is without a rate yet).
    pub fn starting_at(kbps: Option<u32>, fps: u32) -> Self {
        let level = kbps.map_or(0, |k| {
            (0..BITRATE_FS.len())
                .find(|&l| k as f64 >= Self::min_kbps(l, fps))
                .unwrap_or(BITRATE_FS.len() - 1)
        });
        Self {
            level,
            ..Self::new()
        }
    }

    /// The largest frame size now (0: any).
    pub fn max_fs(&self) -> u32 {
        BITRATE_FS[self.level]
    }

    /// The step now (0: as it is).
    pub fn level(&self) -> usize {
        self.level
    }

    /// What a step needs, in kbit/s at `fps` (bits a pixel stay the same).
    fn min_kbps(level: usize, fps: u32) -> f64 {
        BITRATE_MIN_KBPS[level] as f64 * fps.clamp(1, 60) as f64 / 30.0
    }

    /// What a step up to `level` needs, in kbit/s at `fps`: its minimum
    /// with the margin, and its first keyframe's bits within a second.
    fn up_kbps(level: usize, fps: u32) -> f64 {
        let need = Self::min_kbps(level, fps);
        need * BITRATE_UP_MARGIN + need / fps.clamp(1, 60) as f64 * BITRATE_UP_KEYFRAME_FRAMES
    }

    /// The video rate is `kbps` at `fps` frames a second: the new step, if
    /// it changes.
    pub fn note(&mut self, kbps: u32, fps: u32) -> Option<usize> {
        self.note_at(kbps, fps, std::time::Instant::now())
    }

    /// [`Self::note`] where the next larger step goes at `up_fps`, not at
    /// `fps` (a peer's level takes fewer frames a second of a larger
    /// frame): a step up is priced at the rate it would go at.
    pub fn note_up(&mut self, kbps: u32, fps: u32, up_fps: u32) -> Option<usize> {
        self.note_up_at(kbps, fps, up_fps, std::time::Instant::now())
    }

    fn note_at(&mut self, kbps: u32, fps: u32, now: std::time::Instant) -> Option<usize> {
        self.note_up_at(kbps, fps, fps, now)
    }

    fn note_up_at(
        &mut self,
        kbps: u32,
        fps: u32,
        up_fps: u32,
        now: std::time::Instant,
    ) -> Option<usize> {
        let kbps = kbps as f64;
        let low = kbps < Self::min_kbps(self.level, fps);
        let high = self.level > 0 && kbps >= Self::up_kbps(self.level - 1, up_fps);
        self.below = low.then(|| self.below.unwrap_or(now));
        self.above = high.then(|| self.above.unwrap_or(now));
        let next = if self.below.is_some_and(|t| now - t >= BITRATE_DOWN) {
            self.level + 1
        } else if self.above.is_some_and(|t| now - t >= BITRATE_UP) {
            self.level - 1
        } else {
            return None;
        };
        self.level = next;
        self.below = None;
        self.above = None;
        Some(next)
    }
}

/// A sender's frame rate and bitrate now, and the rate its bitrate scaler
/// goes by.
#[derive(Debug, PartialEq)]
struct Rates {
    fps: u32,
    kbps: u32,
    /// None while the call's estimate is still settling.
    scaler_kbps: Option<u32>,
    /// What it would send with the uplink to itself: what the call's other
    /// video senders are told (see [`super::send_bwe::SendSide::want_video`]).
    want: u32,
}

/// `budget` (kbit/s) split between video senders that would send `mine`
/// and `others`, max-min fair: each gets what it wants up to an equal
/// share, and what one leaves goes to the rest. Returns `mine`'s part.
fn fair_share(budget: u32, mine: u32, others: &[u32]) -> u32 {
    let mut wants: Vec<u32> = others.iter().copied().chain([mine]).collect();
    wants.sort_unstable();
    let (mut left, mut n) = (budget, wants.len() as u32);
    for w in wants {
        let equal = left / n;
        if w > equal {
            // This one and every larger one get the equal share.
            return mine.min(equal);
        }
        left -= w;
        n -= 1;
    }
    mine
}

/// The rates for `cfg` (`motion`: a shared screen that moves), given the
/// call's send-side `estimate` (bit/s, settled), a meeting processor's
/// `limits`, the bitrate of the peer's negotiated level (`level_kbps`, as
/// `SendControl::level_kbps` has it), and what the call's other video senders
/// would send (`others`, kbit/s: a camera and a shared screen split the
/// estimate).
fn rates(
    cfg: &SendConfig,
    motion: bool,
    estimate: Option<(u64, bool)>,
    limits: Option<SendLimits>,
    level_kbps: u32,
    others: &[u32],
) -> Rates {
    let (base_fps, base_kbps) = if motion {
        (MOTION_FPS, MOTION_KBPS)
    } else if estimate.is_some() {
        (cfg.fps, cfg.estimated_kbps)
    } else {
        (cfg.fps, cfg.kbps)
    };
    let limit_kbps = limits.map_or(base_kbps, |l| l.max_kbps.clamp(50, 4000));
    // What the uplink takes for this sender's video: its part of what the
    // estimate leaves after audio and packet overhead (Teams' encoder
    // follows its send limit the same way), else the configured rate. Its
    // part as if it wanted all its rate, so a cap that is lifted doesn't
    // leave the scaler small.
    let uplink_kbps = match estimate {
        Some((bps, _)) => {
            let budget = (((bps as f64 - 64_000.0) * 0.85) / 1000.0).max(50.0) as u32;
            fair_share(budget, base_kbps, others).max(50)
        }
        None => base_kbps,
    };
    Rates {
        fps: limits.map_or(base_fps, |l| l.max_fps.clamp(1, 30)),
        kbps: limit_kbps.min(uplink_kbps),
        want: limit_kbps.min(base_kbps),
        // The bitrate scaler follows the uplink and the peer's level, which
        // lasts the call and comes with no smaller frame of its own (a 1:1
        // peer at level 1.2 that takes 960x540 frames gets 384 kbit/s,
        // which suits 640x360). A meeting's layer request and efficiency
        // mode come with their own size, and a cap that is lifted mustn't
        // leave the camera small. It waits until the estimate has settled
        // from its start rate.
        scaler_kbps: estimate
            .is_none_or(|(_, settled)| settled)
            .then_some(uplink_kbps.min(level_kbps)),
    }
}

/// The smallest of several frame size limits, ignoring the unlimited (0).
pub fn smallest_fs<const N: usize>(limits: [u32; N]) -> u32 {
    limits.into_iter().filter(|&l| l > 0).min().unwrap_or(0)
}

/// How often the camera delivers a frame, as seen at the sender: a V4L2
/// camera may negotiate 15 fps when 30 is asked for, and its frames then
/// come every 67 ms, not every 33.
#[derive(Default)]
struct Cadence {
    last: Option<std::time::Instant>,
    /// The gap between frames, eased over the last few.
    gap: Option<std::time::Duration>,
    /// The camera's own rate (frames a second, to the nearest 5) once it
    /// has held for SETTLE, and the rate seen now with since when.
    rate: Option<u32>,
    seen: Option<(u32, std::time::Instant)>,
}

impl Cadence {
    /// The longest gap that counts: a camera stalled for longer isn't a
    /// slower one.
    const LONGEST: std::time::Duration = std::time::Duration::from_millis(200);
    /// How long a camera's rate must hold before frames are sent at it: a
    /// stall or a busy moment isn't a slower camera, and each change of
    /// rate is a new encoder and a keyframe.
    const SETTLE: std::time::Duration = std::time::Duration::from_secs(2);

    /// `frames` arrived since the last call, at `now`.
    fn note(&mut self, now: std::time::Instant, frames: u32) {
        if let Some(last) = self.last.replace(now) {
            let one = (now.saturating_duration_since(last) / frames.max(1)).min(Self::LONGEST);
            let gap = match self.gap {
                Some(g) => g.mul_f64(0.9) + one.mul_f64(0.1),
                None => one,
            };
            self.gap = Some(gap);
            // The rate in steps of 5 frames a second (a 15 fps camera is
            // 15, not 14.8 then 15.2), up to the next step unless within one
            // frame a second of the one below: a 17 fps camera is 20, so it
            // is never encoded for fewer frames than it gives (each frame
            // goes at most at this rate, see `admit_at`).
            let own = (((1.0 / gap.as_secs_f64().max(1e-3) - 1.0) / 5.0)
                .ceil()
                .max(1.0) as u32)
                * 5;
            match self.seen {
                Some((r, since)) if r == own => {
                    if now.saturating_duration_since(since) >= Self::SETTLE {
                        self.rate = Some(own);
                    }
                }
                _ => self.seen = Some((own, now)),
            }
            // Faster at once: frames are let through at the limit, so the
            // encoder is set up for the limit again straight away (one new
            // encoder, not one per step as the rate climbs back).
            if self.rate.is_some_and(|r| own > r) {
                self.rate = None;
            }
        }
    }

    /// The time a frame has to be processed in: the send rate's interval,
    /// or the camera's own where that is longer.
    fn interval(&self, fps: u32) -> std::time::Duration {
        let sent = std::time::Duration::from_secs_f64(1.0 / fps.max(1) as f64);
        sent.max(self.gap.unwrap_or_default())
    }

    /// The frame rate that is sent at a send limit of `fps`: the limit
    /// while the camera keeps up with it (within a tenth), else the
    /// camera's own rate once that has held for SETTLE (in steps of 5
    /// frames a second, rounded up, so its encoder isn't remade on every
    /// wobble). What
    /// the encoder is set up for and what the bitrate scaler weighs a rate
    /// against.
    fn camera_fps(&self, fps: u32) -> u32 {
        let fps = fps.max(1);
        match self.rate {
            Some(own) if (own as f64) < fps as f64 * 0.9 => own.clamp(1, fps),
            _ => fps,
        }
    }
}

/// The frame rate a sender's frames go out at, at a send limit of `fps`:
/// a camera's own rate where it is slower (`Cadence::camera_fps`); a
/// shared screen at the limit (its frames come when the screen changes,
/// so their pace says nothing about a rate to encode for).
fn send_rate(cadence: &Cadence, fps: u32, camera: bool) -> u32 {
    if camera {
        cadence.camera_fps(fps)
    } else {
        fps.max(1)
    }
}

/// Whether a frame at `now` goes, and the frame rate it is encoded at: the
/// sender's rate at a send limit of `fps` ([`send_rate`]), with the frames
/// paced to that rate, so the encoder is never set up for fewer frames
/// than it is given (a level or a bitrate for 15 fps given 17).
fn admit_at(
    cadence: &Cadence,
    pacer: &mut Pacer,
    now: std::time::Instant,
    fps: u32,
    camera: bool,
) -> Option<u32> {
    let send_fps = send_rate(cadence, fps, camera);
    pacer.admit(now, send_fps).then_some(send_fps)
}

/// Holds a sender to its frame rate: a frame goes when it is no more than
/// a fifth of an interval ahead of its slot, and each frame sent moves the
/// slot on by one interval. Over any stretch no more than `fps` frames a
/// second go out (a 30 fps camera sent at a peer's 25 is thinned to 25,
/// five frames in six), a slower camera is never thinned, and a frame a
/// little early or late isn't dropped for it.
#[derive(Default)]
struct Pacer {
    /// When the next frame is due.
    due: Option<std::time::Instant>,
}

impl Pacer {
    /// Whether a frame at `now` goes, at `fps` frames a second.
    fn admit(&mut self, now: std::time::Instant, fps: u32) -> bool {
        let interval = std::time::Duration::from_secs_f64(1.0 / fps.max(1) as f64);
        if self.due.is_some_and(|due| now + interval / 5 < due) {
            return false;
        }
        // From the slot, not from now, so early frames don't add up and a
        // late one doesn't cost the next; from at most one interval back,
        // so a pause banks no more than one frame.
        let floor = now.checked_sub(interval).unwrap_or(now);
        self.due = Some(self.due.map_or(now, |due| due.max(floor)) + interval);
        true
    }
}

/// What a camera's sending took, logged every LOG_EVERY.
#[derive(Default)]
struct SendStats {
    frames: u32,
    skipped: u32,
    effects: std::time::Duration,
    encode: std::time::Duration,
    mask_age: std::time::Duration,
    model: std::time::Duration,
    masks: u32,
}

const LOG_EVERY: std::time::Duration = std::time::Duration::from_secs(10);

/// How long a sender goes without a keyframe of its own. A 1:1 line that
/// resends lost packets and answers keyframe requests, as Teams does,
/// needs one only as a safety net: every 10 s. A meeting's receivers join
/// at any time and a line without RTX has only keyframes to recover with:
/// every 2 s.
fn keyframe_interval(one_to_one_resending: bool) -> std::time::Duration {
    std::time::Duration::from_secs(if one_to_one_resending { 10 } else { 2 })
}

/// Whether keyframe requests of a line are coalesced: only when its one
/// receiver has the lost packets resent. Without RTX a keyframe is the
/// only repair there is.
fn coalesces(peer_to_peer: bool, resending: bool) -> bool {
    peer_to_peer && resending
}

/// A request for a keyframe within this long after the last keyframe is
/// held back until the window is over, and then answered by one.
const KEYFRAME_WINDOW: std::time::Duration = std::time::Duration::from_millis(500);

/// When a sender makes a keyframe: for a request, and at the safety
/// interval after the last one (by the clock, so a still screen that is
/// repeated once a second gets one as well).
///
/// Requests are coalesced only on a line with one receiver that resends
/// (`coalesce`: a peer-to-peer 1:1 call with RTX). Teams sends them in
/// bursts (about five, 200 ms apart) and the one receiver's repair is
/// the resending. A request in the window after a keyframe is held back
/// and answered when the window is over, so a line makes at most one
/// keyframe each `KEYFRAME_WINDOW` (three for Teams' burst of five) and no
/// request goes unanswered: the keyframe it was held for may itself have
/// been lost. Everywhere else (a meeting, whose processor asks once for
/// each new viewer; a line without RTX, where a keyframe is the only
/// repair) every request is answered at once.
#[derive(Default)]
struct KeyframeGate {
    /// When the last keyframe was made.
    last: Option<std::time::Instant>,
    /// A request is waiting for a keyframe.
    pending: bool,
    /// … and is held back until then.
    hold_until: Option<std::time::Instant>,
}

impl KeyframeGate {
    /// A request for a keyframe came in at `now`.
    fn request(&mut self, now: std::time::Instant, coalesce: bool) {
        let in_window = |t: std::time::Instant| now.saturating_duration_since(t) < KEYFRAME_WINDOW;
        match self.last.filter(|&t| coalesce && in_window(t)) {
            Some(t) => {
                self.pending = true;
                self.hold_until = Some(self.hold_until.unwrap_or(t + KEYFRAME_WINDOW));
            }
            None => {
                self.pending = true;
                self.hold_until = None;
            }
        }
    }

    /// Whether a keyframe is to be made at `now`, `interval` being the
    /// safety interval.
    fn due(&self, now: std::time::Instant, interval: std::time::Duration) -> bool {
        let wanted = self.pending && self.hold_until.is_none_or(|t| now >= t);
        wanted
            || self
                .last
                .is_some_and(|t| now.saturating_duration_since(t) >= interval)
    }

    /// A keyframe went out at `now` (made for a request, the interval, or
    /// the encoder's start): the requests waiting are answered by it.
    fn made(&mut self, now: std::time::Instant) {
        self.last = Some(now);
        self.pending = false;
        self.hold_until = None;
    }
}

/// A video sender's want on its call's send side, withdrawn when the
/// sender stops (whichever way its loop ends).
struct VideoWant {
    bwe: Option<super::send_bwe::Shared>,
    ssrc: u32,
}

impl Drop for VideoWant {
    fn drop(&mut self) {
        if let Some(b) = &self.bwe {
            b.lock()
                .unwrap_or_else(|e| e.into_inner())
                .want_video(self.ssrc, 0);
        }
    }
}

fn send_loop(
    frames: mpsc::Receiver<super::camera::YuvFrame>,
    out: RtpOut,
    stop: &AtomicBool,
    keyframe: &AtomicBool,
    cfg: SendConfig,
    control: Option<Arc<SendControl>>,
) {
    // The encoder and what it was made for.
    let mut encoder: Option<(EncoderKey, super::codec::H264Encoder)> = None;
    let mut last: Option<super::camera::YuvFrame> = None;
    let mut last_sent = std::time::Instant::now();
    let RtpOut {
        tx: out,
        pt,
        line,
        bwe,
    } = out;
    let ssrc = line.ssrc();
    // What the call's other video senders would send; ours is withdrawn
    // when this sender stops.
    let others_now = || {
        bwe.as_ref().map_or_else(Vec::new, |b| {
            b.lock()
                .unwrap_or_else(|e| e.into_inner())
                .other_video(ssrc)
        })
    };
    let _want = VideoWant {
        bwe: bwe.clone(),
        ssrc,
    };
    // Call health: "H264 hw" while the GPU encodes, "H264 sw" (OpenH264)
    // otherwise.
    let media = super::call_health::current();
    media.set_codec(cfg.health, "H264 sw");
    let mut shown_hw = false;
    let health = media.stream(cfg.health, ssrc);
    let mut sent = 0u64;
    let mut pacer = Pacer::default();
    let mut effects = cfg
        .effects
        .then(|| ost_vfx::Processor::new().avatar_frames(cfg.avatar));
    let mut overuse = Overuse::new();
    // The camera's frame size (macroblocks; 0 until its first frame).
    let mut capture_fs = 0u32;
    // The camera's frame size as it comes ((0, 0) until its first frame).
    let mut capture_size = (0u32, 0u32);
    let mut cadence = Cadence::default();
    // This call's estimate (bit/s, settled), if it has one.
    let estimate_now = || {
        bwe.as_ref().and_then(|b| {
            b.lock()
                .unwrap_or_else(|e| e.into_inner())
                .estimate(std::time::Instant::now())
        })
    };
    // A 1:1 call goes by its estimate only once it has been above this
    // sender's own rate (EstimateCap, #640).
    let mut estimate_cap = EstimateCap::for_sender(control.as_deref());
    // The peer's negotiated level (renegotiated: read again each frame).
    let level_kbps = control.as_ref().map_or(u32::MAX, |c| c.level_kbps());
    // Without an estimate the size the configured rate suits from the
    // start (no extra encoder a moment into the call).
    let first = estimate_now().filter(|(bps, _)| {
        estimate_cap.follows(rates(&cfg, false, None, None, level_kbps, &[]).kbps, *bps)
    });
    let start = rates(&cfg, false, first, None, level_kbps, &others_now());
    let mut scaler = BitrateScaler::starting_at(start.scaler_kbps, start.fps);
    let mut stats = SendStats::default();
    let mut logged = std::time::Instant::now();
    // TASK-0342 research: the camera in X-H264UC once negotiated.
    let mut pacsi = NativePacsi::new(ssrc);
    let mut was_native = false;
    let peer_to_peer = control.as_ref().is_some_and(|c| c.peer_to_peer);
    let mut gate = KeyframeGate::default();
    // Test builds: the camera at a size and rate set from outside.
    let forced = if cfg.effects { forced_send() } else { None };
    while !stop.load(Ordering::Relaxed) {
        // Efficiency mode: the camera at a lower resolution and bitrate.
        let efficient = cfg.effects && efficiency();
        // What the sender holds frames to itself (efficiency mode, the
        // bitrate scaler, CPU overuse) and the camera's own size: the
        // level's frame rate is taken at that size.
        let local_fs = held_fs(efficient, scaler.max_fs(), overuse.max_fs(), capture_fs);
        // A meeting's processor may ask for less (Teams' vdclc).
        let limits = control.as_ref().and_then(|c| c.get_at(local_fs));
        let level_kbps = control.as_ref().map_or(u32::MAX, |c| c.level_kbps());
        let motion = cfg.health == super::call_health::Kind::ShareSend && screen_motion();
        // The size the peer's request and efficiency mode hold the camera
        // to, and whether Teams' rate for its size holds it (1:1).
        let held = smallest_fs([
            limits.map_or(0, |l| l.max_fs),
            if efficient { EFFICIENT_FS } else { 0 },
        ]);
        let one_to_one = cfg.effects && control.as_ref().is_some_and(|c| c.one_to_one);
        // A 1:1 call goes without its estimate until the estimate has been
        // above what this sender sends without one (#640), with every cap
        // it is sent under (efficiency mode's, Teams' rate for its size):
        // until then the camera keeps main's rate, and the scaler sizes it
        // to that.
        let estimate = estimate_now().filter(|(bps, _)| {
            let own = rates(&cfg, motion, None, limits, level_kbps, &[]).kbps;
            let own = own_kbps(own, efficient, capture_size, held, one_to_one);
            estimate_cap.follows(own, *bps)
        });
        let Rates {
            fps,
            kbps,
            scaler_kbps,
            want,
        } = rates(&cfg, motion, estimate, limits, level_kbps, &others_now());
        let fps = forced.map_or(fps, |f| f.2);
        // Efficiency mode's lower bitrate.
        let (kbps, want) = if efficient {
            (kbps.min(EFFICIENT_KBPS), want.min(EFFICIENT_KBPS))
        } else {
            (kbps, want)
        };
        // A 1:1 camera asks for no more than Teams' rate for the size the
        // peer and efficiency mode hold it to, as it is sent.
        let want = demand_kbps(want, capture_size, held, one_to_one);
        if let Some(b) = &bwe {
            b.lock()
                .unwrap_or_else(|e| e.into_inner())
                .want_video(ssrc, want);
        }
        let f = match frames.recv_timeout(std::time::Duration::from_millis(250)) {
            // The newest frame: any that waited while we were busy are
            // skipped, so a slow moment never leaves the picture behind.
            Ok(mut f) => {
                let mut arrived = 1;
                while let Ok(newer) = frames.try_recv() {
                    f = newer;
                    stats.skipped += 1;
                    arrived += 1;
                }
                cadence.note(std::time::Instant::now(), arrived);
                f
            }
            // Nothing new: resend the last picture now and then, if asked.
            Err(mpsc::RecvTimeoutError::Timeout) => match (&last, cfg.repeat) {
                (Some(l), Some(every)) if last_sent.elapsed() >= every => super::camera::YuvFrame {
                    width: l.width,
                    height: l.height,
                    data: l.data.clone(),
                },
                _ => continue,
            },
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        if f.data.len() < (f.width * f.height * 3 / 2) as usize {
            continue;
        }
        capture_fs = f.width.div_ceil(16) * f.height.div_ceil(16);
        capture_size = (f.width, f.height);
        // Cameras may ignore the frame rate asked for, and a peer's level or
        // a processor may ask for less than the camera gives: pace to the
        // rate frames go out at. That is the camera's own where it delivers
        // fewer than the limit (a 15 fps camera at a 30 fps limit), so the
        // encoder spreads the bitrate over the frames there are.
        let now = std::time::Instant::now();
        let Some(send_fps) = admit_at(&cadence, &mut pacer, now, fps, cfg.effects) else {
            continue;
        };
        last_sent = now;
        let started = std::time::Instant::now();
        // Overloaded: the camera a step smaller, before the effects, and
        // at a low bitrate a sharper smaller picture (camera only).
        // (`cfg.effects` is true for every camera, with effects on or off,
        // so a machine where the encoder alone is too slow steps too; a
        // shared screen keeps its size, for text to stay readable.)
        overuse.camera_size(f.width, f.height);
        // What is sent after the step: the meeting's cap, efficiency
        // mode's, the bitrate's (a step up costs at most that).
        let caps = smallest_fs([
            limits.map_or(0, |l| l.max_fs),
            if efficient { EFFICIENT_FS } else { 0 },
            scaler.max_fs(),
        ]);
        overuse.cap(caps);
        if cfg.effects {
            offer_still(&f.data, f.width, f.height);
        }
        // The effects run at the size that is sent, so the CPU time is
        // measured and projected at that size.
        let fit = smallest_fs([overuse.max_fs(), caps]);
        let mut f = match fit {
            0 => f,
            fs if cfg.effects => {
                let (ow, oh) = fit_to_fs(f.width, f.height, fs);
                if (ow, oh) == (f.width, f.height) {
                    f
                } else {
                    super::camera::YuvFrame {
                        width: ow,
                        height: oh,
                        data: scale_i420(&f.data, f.width, f.height, ow, oh),
                    }
                }
            }
            _ => f,
        };
        // Your background and brightness, as chosen in Video effects.
        if let Some(fx) = effects.as_mut() {
            fx.process(f.width, f.height, &mut f.data);
            let st = fx.stats();
            if let Some(age) = st.mask_age {
                stats.mask_age += age;
                stats.model += st.segment;
                stats.masks += 1;
            }
        }
        let effects_done = std::time::Instant::now();
        stats.effects += effects_done - started;
        if let Some(key) = cfg.preview {
            publish_preview(key, &f.data, f.width, f.height);
        }
        // With a background or blur chosen, nothing of the room leaves: a
        // frame the effects left as it is (picking Green Screen's colour,
        // which your self-view shows) is covered now (TASK-1084).
        if let Some(fx) = effects.as_mut() {
            fx.seal(f.width, f.height, &mut f.data);
        }
        // Presenter modes Standout and Reporter: the background cut out
        // into the picture (Teams' Weatherperson effect); you still see
        // yourself as usual.
        if let Some(fx) = effects.as_mut() {
            fx.presenter_effect(f.width, f.height, &mut f.data);
        }
        // The size the processor allows (16x16 macroblocks a frame).
        let (tw, th) = limits.map_or((f.width, f.height), |l| {
            fit_to_fs(f.width, f.height, l.max_fs)
        });
        let (tw, th) = if efficient {
            fit_to_fs(tw, th, EFFICIENT_FS)
        } else {
            (tw, th)
        };
        let (tw, th) = match cfg.effects {
            true => fit_to_fs(tw, th, scaler.max_fs()),
            false => (tw, th),
        };
        let (tw, th) = forced.map_or((tw, th), |f| (f.0, f.1));
        let f = if (tw, th) != (f.width, f.height) {
            super::camera::YuvFrame {
                width: tw,
                height: th,
                data: scale_i420(&f.data, f.width, f.height, tw, th),
            }
        } else {
            f
        };
        // A 1:1 camera at most at Teams' rate for the size it sends.
        let kbps = camera_kbps(
            kbps,
            (f.width, f.height),
            cfg.effects && control.as_ref().is_some_and(|c| c.one_to_one),
        );
        // The encoder is made for the peer's negotiated level (its
        // bitrate), not a meeting processor's request, which moves every
        // second or so: a new level is a new encoder, a new request isn't.
        let made_for = (f.width, f.height, kbps, send_fps, level_kbps);
        let change = encoder_change(encoder.as_ref().map(|(m, _)| *m), made_for);
        if change == EncoderChange::Bitrate
            && let Some((m, enc)) = encoder.as_mut()
        {
            enc.set_bitrate(kbps);
            line.set_target_kbps(kbps);
            tracing::info!(from = m.2, kbps, "video bitrate");
            *m = made_for;
        }
        if change == EncoderChange::New {
            match super::codec::H264Encoder::new_realtime(
                f.width,
                f.height,
                send_fps as f32,
                kbps,
                // No periodic keyframes of the encoder's own: `gate` makes them.
                0,
                level_kbps,
            ) {
                Ok(e) => {
                    let fps = send_fps;
                    line.set_target_kbps(kbps);
                    tracing::info!(
                        w = f.width,
                        h = f.height,
                        kbps,
                        fps,
                        gpu = e.is_hardware(),
                        "video encoder"
                    );
                    encoder = Some((made_for, e));
                    // A new encoder starts with a keyframe anyway.
                }
                Err(e) => {
                    tracing::warn!("H.264 encoder unavailable: {e:#}");
                    return;
                }
            }
        }
        let Some((_, enc)) = encoder.as_mut() else {
            continue;
        };
        // X-H264UC starts with a keyframe: its first PACSI carries the full
        // stream layout.
        let native = cfg.effects && native_camera();
        // Whether the line has one receiver that resends (checked as RTX
        // may come and go with a re-offer).
        let one_receiver = coalesces(peer_to_peer, line.resending());
        let at = std::time::Instant::now();
        if keyframe.swap(false, Ordering::Relaxed) {
            gate.request(at, one_receiver);
        }
        if gate.due(at, keyframe_interval(one_receiver)) || (native && !was_native) {
            enc.force_keyframe();
        }
        was_native = native;
        let encoding = std::time::Instant::now();
        let mut nals = match enc.encode(&f.data) {
            Ok(n) => n,
            Err(e) => {
                tracing::debug!("encode failed: {e:#}");
                continue;
            }
        };
        let done = std::time::Instant::now();
        // Only a keyframe that was made counts (a failed encode above
        // leaves the request waiting).
        if nals
            .iter()
            .any(|n| n.first().is_some_and(|b| b & 0x1f == 5))
        {
            gate.made(done);
        }
        if enc.is_hardware() != shown_hw {
            shown_hw = enc.is_hardware();
            media.set_codec(cfg.health, if shown_hw { "H264 hw" } else { "H264 sw" });
        }
        stats.encode += done - encoding;
        stats.frames += 1;
        // (Every camera, effects or not; not a shared screen.)
        if cfg.effects {
            let interval = cadence.interval(fps);
            let spent = (effects_done - started) + (done - encoding);
            // The next larger step's rate: what the peer's level takes at
            // its size (never more than now).
            let up_fps = scaler.level().checked_sub(1).map_or(send_fps, |up| {
                let fs = held_fs(efficient, BITRATE_FS[up], overuse.max_fs(), capture_fs);
                control
                    .as_ref()
                    .and_then(|c| c.get_at(fs))
                    .map_or(send_fps, |l| send_fps.min(l.max_fps.clamp(1, 30)))
            });
            if let Some(level) = scaler_kbps.and_then(|k| scaler.note_up(k, send_fps, up_fps)) {
                tracing::info!(
                    level,
                    kbps,
                    max_fs = BITRATE_FS[level],
                    "camera: bitrate, sent at another size"
                );
            }
            // The next larger CPU step's frame time: at the rate the peer's
            // level takes at its size (never shorter than now).
            if let Some(up) = overuse.up_fs() {
                let fs = held_fs(efficient, scaler.max_fs(), up, capture_fs);
                let up_fps = control
                    .as_ref()
                    .and_then(|c| c.get_at(fs))
                    .map_or(fps, |l| fps.min(l.max_fps.clamp(1, 30)));
                overuse.up_interval(cadence.interval(up_fps));
            }
            if let Some(level) = overuse.note(spent, interval, (f.width, f.height)) {
                tracing::info!(
                    level,
                    max_fs = OVERUSE_FS[level],
                    busy = format!("{:.2}", overuse.busy),
                    "camera: CPU overuse, sent at another size"
                );
            }
        }
        if logged.elapsed() >= LOG_EVERY && stats.frames > 0 {
            let ms = |d: std::time::Duration, n: u32| {
                format!("{:.1}", d.as_secs_f64() * 1000.0 / n.max(1) as f64)
            };
            tracing::info!(
                fps = format!(
                    "{:.1}",
                    stats.frames as f64 / logged.elapsed().as_secs_f64()
                ),
                skipped = stats.skipped,
                w = f.width,
                h = f.height,
                effects_ms = ms(stats.effects, stats.frames),
                encode_ms = ms(stats.encode, stats.frames),
                mask_age_ms = ms(stats.mask_age, stats.masks),
                model_ms = ms(stats.model, stats.masks),
                busy = format!("{:.2}", overuse.busy),
                level = overuse.level,
                bitrate_level = scaler.level(),
                "camera send"
            );
            stats = SendStats::default();
            logged = std::time::Instant::now();
        }
        // Standout and Reporter: where the person is (Teams' cropping info).
        let crop = (cfg.effects && ost_vfx::presenter_mask() && (native || crop_sei_enabled()))
            .then(|| person_window(&f.data, f.width, f.height))
            .flatten();
        let ts = line.timestamp();
        let (pt_now, packets) = if native {
            let idr = nals
                .iter()
                .any(|n| n.first().is_some_and(|b| b & 0x1f == 5));
            let layer = idr.then_some(NativeLayer {
                width: f.width as u16,
                height: f.height as u16,
                bps: kbps * 1000,
                fps: send_fps,
            });
            let nals = NativePacsi::with_prefixes(&nals);
            let mut packets = vec![(pacsi.build(&nals, layer, crop), false)];
            packets.extend(packetize(&nals, MTU));
            (super::webrtc_audio::PT_X_H264UC, packets)
        } else {
            if let Some(win) = crop.filter(|_| crop_sei_enabled()) {
                insert_before_slice(&mut nals, crop_info_sei(win, CROP_CONFIDENCE));
            }
            (pt, packetize(&nals, MTU))
        };
        for (payload, marker) in packets {
            if out
                .send(rtp_packet(
                    pt_now,
                    marker,
                    line.take_seq(),
                    ts,
                    ssrc,
                    &payload,
                ))
                .is_err()
            {
                return;
            }
        }
        sent += 1;
        health.frame(f.width, f.height);
        if sent == 1 || sent.is_multiple_of(300) {
            tracing::info!(sent, w = f.width, h = f.height, "video frames sent");
        }
        tracing::debug!(
            sent,
            ssrc,
            nals = ?nals.iter().map(|n| n.first().map(|b| b & 0x1f).unwrap_or(0)).collect::<Vec<_>>(),
            "video frame sent"
        );
        if cfg.repeat.is_some() {
            last = Some(f);
        }
    }
}

/// A half-size RGBA picture of an I420 frame (the self-view tile is small).
/// Publish an I420 picture (a camera's, as it is sent) as `key`'s frame,
/// at full resolution so the preview is as sharp as what's sent; kept as
/// YUV, the tile converts its colours on the GPU.
pub(super) fn publish_preview(key: &str, i420: &[u8], w: u32, h: u32) {
    let mut planes = super::frames::YuvBuilder::new(w, h, false);
    if planes.copy_i420(i420) {
        super::frames::publish_yuv(key, w, h, planes.finish());
    }
}

/// An RTCP Picture Loss Indication (RFC 4585) from `sender` about `media`.
pub fn pli(sender: u32, media: u32) -> Vec<u8> {
    let mut p = vec![0x81, 206, 0, 2];
    p.extend_from_slice(&sender.to_be_bytes());
    p.extend_from_slice(&media.to_be_bytes());
    p
}

#[cfg(test)]
#[path = "webrtc_video_keyframe_tests.rs"]
mod keyframe_tests;

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    #[test]
    fn a_forced_send_size_and_rate_is_read_as_written() {
        use super::parse_forced_send as p;
        assert_eq!(p("960x540@15"), Some((960, 540, 15)));
        assert_eq!(p(" 641x361@30 "), Some((640, 360, 30)));
        for bad in [
            "960x540",
            "960@15",
            "x540@15",
            "960x540@0",
            "960x540@61",
            "1x540@15",
            "axb@c",
        ] {
            assert_eq!(p(bad), None, "{bad}");
        }
    }

    use super::*;

    /// Style my room's still (TASK-0778) goes to the request that asked
    /// for it only, and a request that gave up keeps nothing: not when the
    /// camera answers after it gave up, nor when it answered just before.
    /// One test, as the slot is one for the process.
    #[test]
    fn a_still_goes_to_its_request_and_a_dropped_request_keeps_nothing() {
        // A 4 x 2 I420 picture: 8 luma bytes, 2 + 2 chroma.
        let pic = &[16u8; 12][..];
        // Nobody asked: nothing is taken.
        offer_still(pic, 4, 2);
        assert!(!still_held());
        // Asked, answered, taken once.
        let a = ask_still();
        offer_still(pic, 4, 2);
        let f = take_still(a).expect("the still");
        assert_eq!((f.width, f.height), (4, 2));
        assert!(take_still(a).is_none() && !still_held());
        // Gave up before the camera answered: the camera keeps nothing.
        let b = ask_still();
        drop_still(b);
        offer_still(pic, 4, 2);
        assert!(!still_held() && take_still(b).is_none());
        // The camera answered just as it gave up: dropped all the same.
        let c = ask_still();
        offer_still(pic, 4, 2);
        drop_still(c);
        assert!(!still_held() && take_still(c).is_none());
        // An older request doesn't get a newer one's picture.
        let d = ask_still();
        drop_still(d);
        let e = ask_still();
        offer_still(pic, 4, 2);
        assert!(take_still(d).is_none());
        assert!(take_still(e).is_some());
        // Not a picture (a short buffer): the request keeps waiting.
        let g = ask_still();
        offer_still(&pic[..3], 4, 2);
        assert!(!still_held());
        offer_still(pic, 4, 2);
        assert!(take_still(g).is_some());
    }

    /// A new bitrate is set in place; a new negotiated level takes a new
    /// encoder, whose level is chosen for it (a 320x240 camera at 600
    /// kbit/s whose peer renegotiates from level 3.1 down to 1.3).
    #[test]
    fn a_new_negotiated_level_takes_a_new_encoder() {
        let made = (320, 240, 600, 30, 14_000);
        assert_eq!(encoder_change(None, made), EncoderChange::New);
        assert_eq!(encoder_change(Some(made), made), EncoderChange::Keep);
        let slower = (320, 240, 500, 30, 14_000);
        assert_eq!(encoder_change(Some(made), slower), EncoderChange::Bitrate);
        let lower = (320, 240, 600, 30, 768);
        assert_eq!(encoder_change(Some(made), lower), EncoderChange::New);
        let both = (320, 240, 500, 30, 768);
        assert_eq!(encoder_change(Some(made), both), EncoderChange::New);
        let bigger = (640, 360, 600, 30, 14_000);
        assert_eq!(encoder_change(Some(made), bigger), EncoderChange::New);
        let faster = (320, 240, 600, 15, 14_000);
        assert_eq!(encoder_change(Some(made), faster), EncoderChange::New);
    }

    #[test]
    fn openh264_taking_over_from_the_gpu_gets_the_parameter_sets() {
        let (w, h) = (64u32, 48u32);
        let frame: Vec<u8> = (0..w * h * 3 / 2).map(|i| (i % 251) as u8).collect();
        let annexb = |nals: Vec<Vec<u8>>| -> Vec<u8> {
            nals.iter()
                .flat_map(|n| START.iter().chain(n))
                .copied()
                .collect()
        };
        let mut enc =
            super::super::codec::H264Encoder::new_realtime(w, h, 30.0, 300, 60, u32::MAX).unwrap();
        // The first keyframe, with its SPS and PPS, went to the GPU.
        let mut params = ParamSets::default();
        params.note(&annexb(enc.encode(&frame).unwrap()));
        assert_eq!((params.sps.len(), params.pps.len()), (1, 1));
        // A later keyframe from a sender that doesn't repeat them.
        enc.force_keyframe();
        let nals = enc.encode(&frame).unwrap();
        assert!(nals.iter().any(|n| n[0] & 0x1f == 5));
        let key = annexb(
            nals.into_iter()
                .filter(|n| !matches!(n[0] & 0x1f, 7 | 8))
                .collect(),
        );
        // OpenH264 starting there alone shows nothing (the stream froze)...
        let mut bare = software_decoder(&ParamSets::default()).unwrap();
        assert!(!matches!(bare.decode(&key), Ok(Some(_))));
        // ...given the stream's parameter sets first, it decodes.
        let mut seeded = software_decoder(&params).unwrap();
        let pic = seeded.decode(&key).unwrap().expect("a picture");
        assert_eq!(
            openh264::formats::YUVSource::dimensions(&pic),
            (w as usize, h as usize)
        );
        // The same sets again are kept once; other NAL units not at all.
        let again = params.annexb();
        params.note(&again);
        params.note(&key);
        assert_eq!((params.sps.len(), params.pps.len()), (1, 1));
    }

    #[test]
    fn annexb_access_units_split_into_nal_units() {
        let au = [
            0, 0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x68, 3, 0, 0, 0, 0, 1, 0x65, 4,
        ];
        assert_eq!(
            annexb_nals(&au),
            vec![&[0x67, 1, 2][..], &[0x68, 3][..], &[0x65, 4][..]]
        );
        assert!(annexb_nals(&[]).is_empty());
        assert!(annexb_nals(&[0, 0, 1]).is_empty());
        // At most KEEP of a kind, the newest kept; an oversized one never.
        let mut p = ParamSets::default();
        for id in 0..6u8 {
            p.note(&[0, 0, 1, 0x67, id]);
        }
        assert_eq!(p.sps.len(), ParamSets::KEEP);
        assert_eq!(p.sps.last().unwrap(), &vec![0x67, 5]);
        let mut big = vec![0, 0, 1, 0x68];
        big.resize(ParamSets::LARGEST + 8, 0x55);
        p.note(&big);
        assert!(p.pps.is_empty());
    }

    /// When a stream leaves the GPU: refused at once; after three failures
    /// in a row; after 3 s of waiting for a picture to start at or of
    /// damage or failures without a picture shown; never because of a pause.
    #[test]
    fn a_stream_leaves_the_gpu_when_it_keeps_failing_there() {
        use GpuOutcome::*;
        let t0 = std::time::Instant::now();
        let at = |ms: u64| t0 + std::time::Duration::from_millis(ms);
        let stays = |f: &mut GpuFallback, o, ms| f.note(o, at(ms)) == GpuNext::Stay;

        let mut f = GpuFallback::default();
        assert!(!stays(&mut f, Refused, 0));

        let mut f = GpuFallback::default();
        assert!(stays(&mut f, Failed, 0) && stays(&mut f, Failed, 10));
        assert!(stays(&mut f, Quiet, 20), "a good picture ends the run");
        assert!(stays(&mut f, Failed, 30) && stays(&mut f, Failed, 40));
        assert!(!stays(&mut f, Failed, 50));

        let mut f = GpuFallback::default();
        assert!(stays(&mut f, Waiting, 0) && stays(&mut f, Waiting, 2_999));
        assert!(!stays(&mut f, Waiting, 3_000));

        // Damage: pictures shown in between start the clock again.
        let mut f = GpuFallback::default();
        assert!(stays(&mut f, Damaged, 0) && stays(&mut f, Damaged, 2_000));
        assert!(stays(&mut f, Shown, 2_500));
        assert!(stays(&mut f, Damaged, 4_000) && stays(&mut f, Damaged, 6_999));
        assert!(!stays(&mut f, Damaged, 7_000));

        // Quiet output (pictures waiting for their turn) doesn't stop the
        // damage clock: nothing has been shown.
        let mut f = GpuFallback::default();
        assert!(stays(&mut f, Damaged, 0) && stays(&mut f, Quiet, 1_000));
        assert!(!stays(&mut f, Damaged, 3_000));

        // Failures with quiet units in between (a driver that decodes but
        // can't read its pictures back, and a stream that sends SPS/PPS on
        // their own): each quiet unit ends the run of failures, but nothing
        // has been shown, so the same clock as damage takes it off the GPU.
        let mut f = GpuFallback::default();
        for ms in (0..3_000).step_by(200) {
            assert!(
                stays(&mut f, Failed, ms) && stays(&mut f, Quiet, ms + 100),
                "{ms} ms"
            );
        }
        assert!(!stays(&mut f, Failed, 3_000));

        // A pause in the stream (no access units) is no failure: the
        // first damage after it starts the clock.
        let mut f = GpuFallback::default();
        assert!(stays(&mut f, Shown, 0));
        assert!(stays(&mut f, Damaged, 60_000));
        assert!(stays(&mut f, Damaged, 62_000));
    }

    #[test]
    fn frame_stats_split_background_edge_and_person() {
        // 32 x 16: the left half black background (0, 128, 128), the
        // right half a person at luma 200.
        let (w, h) = (32usize, 16usize);
        let mut y = vec![0u8; w * h];
        for row in y.chunks_mut(w) {
            row[16..].fill(200);
        }
        let (u, v) = (vec![128u8; w * h / 4], vec![128u8; w * h / 4]);
        let s = frame_stats(&y, &u, &v, (w, w / 2, w / 2), w, h);
        assert!(s.starts_with("32x16"), "{s}");
        assert!(s.contains("bg 50.0% Y0.0±0.0[0..0] U128.0"), "{s}");
        assert!(s.contains("edge 0%"), "{s}");
        assert!(s.contains("person 50.0% Y200.0"), "{s}");
        assert!(s.contains("[0, 128, 128]:50.0%"), "{s}");
        assert!(s.contains("person box x 0.50..0.97 y 0.00..0.94"), "{s}");
        assert!(s.contains("corners (0,128,128) (200,128,128)"), "{s}");
    }

    #[test]
    fn crop_info_sei_follows_ms_h264pf() {
        // The spec's own example (section 4.2): one window, left and right
        // 280, top and bottom 0, confidence 255.
        let nal = crop_info_sei(
            CropWindow {
                left: 280,
                right: 280,
                top: 0,
                bottom: 0,
            },
            255,
        );
        // The spec's bytes, with emulation prevention after 00 00 and
        // the RBSP trailing bits.
        let want: Vec<u8> = [
            &[0x06, 0x05, 0x1b][..],
            &CROP_INFO_UUID,
            &[
                0x01, 0x00, 0xff, 0x01, 0x18, 0x01, 0x18, 0x00, 0x00, 0x03, 0x00, 0x00, 0x80,
            ],
        ]
        .concat();
        assert_eq!(nal, want);
        // The message itself is 29 bytes: Teams' frame-leading packet grows
        // by exactly that in Standout and Reporter.
        let plain = crop_info_sei(
            CropWindow {
                left: 100,
                right: 120,
                top: 10,
                bottom: 30,
            },
            CROP_CONFIDENCE,
        );
        assert_eq!(plain.len(), 1 + 29 + 1);
    }

    #[test]
    fn stream_layout_follows_ms_h264pf() {
        // The spec's first layer (section 4.1): 1280x720, 1.5 Mbit/s,
        // 15 fps, a base layer; ours is PRID 0, constrained baseline.
        let nal = stream_layout_sei(NativeLayer {
            width: 1280,
            height: 720,
            bps: 1_500_000,
            fps: 15,
        });
        assert_eq!(&nal[..3], &[0x06, 0x05, 42]);
        assert_eq!(&nal[3..19], &STREAM_LAYOUT_UUID);
        // PRID 0 present; P set, LDSize 16.
        assert_eq!(&nal[19..29], &[1, 0, 0, 0, 0, 0, 0, 0, 0x01, 16]);
        assert_eq!(
            &nal[29..],
            &[
                0x05, 0x00, 0x02, 0xd0, 0x05, 0x00, 0x02, 0xd0, 0x00, 0x16, 0xe3, 0x60, 0x10, 0x02,
                0x00, 0x00
            ]
        );
    }

    #[test]
    fn a_native_access_unit_opens_with_its_pacsi() {
        let mut p = NativePacsi::new(9);
        let idr = vec![vec![0x67, 1], vec![0x68, 2], vec![0x65, 3]];
        let layer = NativeLayer {
            width: 640,
            height: 360,
            bps: 500_000,
            fps: 15,
        };
        let crop = CropWindow {
            left: 1,
            right: 2,
            top: 3,
            bottom: 4,
        };
        let a = p.build(&idr, Some(layer), Some(crop));
        // Type 30 at the AU's NRI; I set, PRID 0; N; TID 0, O, RR; X, T,
        // A, S; DONC 0.
        // Y: TL0PICIDX and IDRPICID, one on from the seed's.
        assert_eq!(&a[..10], &[0x7e, 0xc0, 0x80, 0x07, 0xf2, 1, 0, 1, 0, 0]);
        // The stream layout SEI, then the bitstream info with the
        // cropping info in the same SEI.
        let first = u16::from_be_bytes([a[10], a[11]]) as usize;
        assert_eq!(first, 45);
        let at = 12 + first;
        let second = u16::from_be_bytes([a[at], a[at + 1]]) as usize;
        assert_eq!(second, 1 + 2 + 18 + 29);
        let sei = &a[at + 2..];
        assert_eq!(sei.len(), second);
        assert_eq!(&sei[..3], &[0x06, 5, 18]);
        // ref_frm_cnt counted this reference picture; 3 NAL units.
        assert_eq!(&sei[19..21], &[10, 3]);
        assert_eq!(&sei[21..23], &[5, 27]);
        // A P picture: no stream layout, DONC moved on by 3.
        let b = p.build(&[vec![0x41, 7]], None, None);
        assert_eq!(&b[..10], &[0x5e, 0x80, 0x80, 0x07, 0xe2, 2, 0, 1, 0, 3]);
        assert_eq!(u16::from_be_bytes([b[10], b[11]]), 21);
        assert_eq!(b[10 + 2 + 19], 11);
    }

    #[test]
    fn native_slices_get_svc_prefixes() {
        let nals = vec![vec![0x67, 1], vec![0x65, 2], vec![0x01, 3]];
        let out = NativePacsi::with_prefixes(&nals);
        assert_eq!(out.len(), 5);
        assert_eq!(out[1], vec![0x6e, 0xc0, 0x80, 0x07, 0x20]);
        assert_eq!(out[2], vec![0x65, 2]);
        // A non-reference slice: no prefix fields, trailing bits only.
        assert_eq!(out[3], vec![0x0e, 0x80, 0x80, 0x07, 0x80]);
    }

    #[test]
    fn person_window_reads_the_implicit_mask() {
        // 64 x 32: background black, a person (luma 150) at x 20..39,
        // y 8..31.
        let (w, h) = (64usize, 32usize);
        let mut f = vec![0u8; w * h * 3 / 2];
        for y in 8..32 {
            f[y * w + 20..y * w + 40].fill(150);
        }
        let win = person_window(&f, w as u32, h as u32).unwrap();
        assert_eq!(
            win,
            CropWindow {
                left: 20,
                right: 24,
                top: 8,
                bottom: 0
            }
        );
        // An ordinary picture (no background cut out): no window.
        let plain = vec![120u8; w * h * 3 / 2];
        assert_eq!(person_window(&plain, w as u32, h as u32), None);
        // All background: no one to crop to.
        assert_eq!(
            person_window(&vec![0u8; w * h * 3 / 2], w as u32, h as u32),
            None
        );
    }

    #[test]
    fn the_sei_goes_before_the_first_slice() {
        let mut nals = vec![vec![0x67, 1], vec![0x68, 2], vec![0x65, 3]];
        insert_before_slice(&mut nals, vec![0x06, 9]);
        assert_eq!(nals[2], vec![0x06, 9]);
        assert_eq!(nals[3], vec![0x65, 3]);
    }

    #[test]
    fn a_line_never_repeats_a_sequence_number() {
        // TASK-0324: a second share (or the camera on again) is a new
        // sender on the same SSRC; it must carry on the numbering, not
        // start it over (SRTP would reuse packet indexes and the meeting
        // drops them as replays).
        let line = RtpLine::new(0x1234_5678);
        let first: Vec<u16> = (0..3).map(|_| line.take_seq()).collect();
        let ts1 = line.timestamp();
        // The next sender on the same line.
        let again = line.clone();
        let second: Vec<u16> = (0..3).map(|_| again.take_seq()).collect();
        let start = (0x1234_5678u32 >> 7) as u16;
        assert_eq!(first, [start, start + 1, start + 2]);
        assert_eq!(second, [start + 3, start + 4, start + 5]);
        assert!(again.timestamp() >= ts1);
        assert_eq!(again.ssrc(), 0x1234_5678);
    }

    fn pkt(payload: &[u8], marker: bool, seq: u16, ts: u32) -> VideoPacket {
        VideoPacket {
            payload: payload.to_vec(),
            marker,
            seq,
            timestamp: ts,
            ssrc: 1,
        }
    }

    #[test]
    fn layer_requests_read_as_teams_writes_them() {
        let (l, key) = parse_layer(
            "KeyFrame=1;max-br=291;max-fps=1500.000000;max-fs=405;max-mbps=6075;sequence-number=0;ssrc=893793192",
        )
        .unwrap();
        assert_eq!(
            l,
            SendLimits {
                max_fs: 405,
                max_kbps: 291,
                max_fps: 15,
                max_mbps: 0,
                fps_cap: 0,
            }
        );
        assert!(key);
        assert!(
            !parse_layer("KeyFrame=0;max-br=646;max-fps=3000.0;max-fs=920")
                .unwrap()
                .1
        );
    }

    #[test]
    fn efficiency_mode_sends_at_most_424x240() {
        let (w, h) = fit_to_fs(640, 360, EFFICIENT_FS);
        assert!(w <= 432 && h <= 240, "{w}x{h}");
        assert!(w >= 400, "{w}x{h}");
    }

    #[test]
    fn frames_fit_the_macroblock_budget() {
        // 920 macroblocks: 640x360 (40x23 = 920) from 1280x720.
        assert_eq!(fit_to_fs(1280, 720, 920), (640, 360));
        let (w, h) = fit_to_fs(1280, 720, 405);
        assert!(w.div_ceil(16) * h.div_ceil(16) <= 405 && w % 2 == 0 && h % 2 == 0);
        assert!((w as f32 / h as f32 - 16.0 / 9.0).abs() < 0.05);
        assert_eq!(fit_to_fs(640, 360, 3600), (640, 360), "never larger");
    }

    /// The scaler against per-pixel float bilinear sampling (what it was),
    /// after the same halving steps for a shrink by half or more: identical
    /// at exactly half the size, within one level otherwise.
    #[test]
    fn i420_scaling_matches_bilinear_sampling() {
        fn reference(src: &[u8], w: usize, h: usize, nw: usize, nh: usize) -> Vec<u8> {
            let (fx, fy) = (w as f32 / nw as f32, h as f32 / nh as f32);
            let mut out = Vec::new();
            for y in 0..nh {
                let sy = ((y as f32 + 0.5) * fy - 0.5).clamp(0.0, (h - 1) as f32);
                let (y0, wy) = (sy as usize, sy.fract());
                let y1 = (y0 + 1).min(h - 1);
                for x in 0..nw {
                    let sx = ((x as f32 + 0.5) * fx - 0.5).clamp(0.0, (w - 1) as f32);
                    let (x0, wx) = (sx as usize, sx.fract());
                    let x1 = (x0 + 1).min(w - 1);
                    let p = |yy: usize, xx: usize| src[yy * w + xx] as f32;
                    let top = p(y0, x0) * (1.0 - wx) + p(y0, x1) * wx;
                    let bottom = p(y1, x0) * (1.0 - wx) + p(y1, x1) * wx;
                    out.push((top * (1.0 - wy) + bottom * wy).round() as u8);
                }
            }
            out
        }
        let (w, h) = (320usize, 180usize);
        let src: Vec<u8> = (0..w * h)
            .map(|i| (i.wrapping_mul(2654435761) >> 13) as u8)
            .collect();
        for (nw, nh, exact) in [
            (160, 90, true),
            (240, 136, false),
            (80, 44, false),
            (318, 178, false),
        ] {
            let mut got = Vec::new();
            scale_plane(&src, w, h, nw, nh, &mut got);
            // 80x44 is a quarter: halved twice first (to 80x45), as the
            // scaler does so that a large step down doesn't alias.
            let (mut r, mut rw, mut rh) = (src.clone(), w, h);
            while rw >= 2 * nw && rh >= 2 * nh {
                (r, rw, rh) = halve_plane(&r, rw, rh);
            }
            let want = reference(&r, rw, rh, nw, nh);
            assert_eq!(got.len(), want.len());
            let worst = got
                .iter()
                .zip(&want)
                .map(|(a, b)| (*a as i32 - *b as i32).abs())
                .max()
                .unwrap();
            if exact {
                assert_eq!(got, want, "{nw}x{nh}");
            } else {
                assert!(worst <= 1, "{nw}x{nh}: {worst}");
            }
        }
    }

    #[test]
    fn i420_scales_to_the_new_size() {
        let (w, h) = (8u32, 4u32);
        let mut f = vec![200u8; (w * h) as usize];
        f.extend(vec![100u8; (w * h / 2) as usize]);
        let s = scale_i420(&f, w, h, 4, 2);
        assert_eq!(s.len(), 4 * 2 * 3 / 2);
        assert!(s[..8].iter().all(|&v| v == 200));
        assert!(s[8..].iter().all(|&v| v == 100));
    }

    #[test]
    fn scaling_follows_a_ramp_and_averages_fine_detail_away() {
        // A horizontal ramp keeps its values (bilinear, 1280 to 960).
        let (w, h) = (1280usize, 8usize);
        let ramp: Vec<u8> = (0..h).flat_map(|_| (0..w).map(|x| (x / 5) as u8)).collect();
        let mut out = Vec::new();
        scale_plane(&ramp, w, h, 960, 6, &mut out);
        for (x, &v) in out[..960].iter().enumerate() {
            let want = ((x as f32 + 0.5) * 1280.0 / 960.0 - 0.5) / 5.0;
            assert!((v as f32 - want).abs() <= 1.0, "x {x}: {v} vs {want}");
        }
        // A one-pixel checkerboard shrunk 4x is flat grey, not a moire.
        let (w, h) = (64usize, 64usize);
        let checks: Vec<u8> = (0..h)
            .flat_map(|y| (0..w).map(move |x| if (x + y) % 2 == 0 { 0 } else { 255 }))
            .collect();
        let mut out = Vec::new();
        scale_plane(&checks, w, h, 16, 16, &mut out);
        assert!(out.iter().all(|&v| (127..=129).contains(&v)), "{out:?}");
    }

    #[test]
    fn stap_a_and_fu_a_make_an_access_unit() {
        let mut d = Depacketizer::default();
        // STAP-A with SPS (7) and PPS (8).
        let stap = [24, 0, 2, 0x67, 1, 0, 2, 0x68, 2];
        assert_eq!(d.push(&pkt(&stap, false, 1, 90)), Output::Pending);
        // An IDR slice in two FU-A fragments.
        assert_eq!(
            d.push(&pkt(&[0x7c, 0x85, 0xaa], false, 2, 90)),
            Output::Pending
        );
        let out = d.push(&pkt(&[0x7c, 0x45, 0xbb], true, 3, 90));
        let mut want = vec![
            0, 0, 0, 1, 0x67, 1, 0, 0, 0, 1, 0x68, 2, 0, 0, 0, 1, 0x65, 0xaa, 0xbb,
        ];
        assert_eq!(out, Output::AccessUnit(want.clone(), true));
        // The next frame: a single non-IDR slice.
        want = vec![0, 0, 0, 1, 0x41, 9];
        assert_eq!(
            d.push(&pkt(&[0x41, 9], true, 4, 180)),
            Output::AccessUnit(want, false)
        );
    }

    #[test]
    fn x_h264uc_keeps_only_the_base_layer() {
        let mut d = Depacketizer::default();
        // PACSI (30) alone, then a STAP-A with an SVC prefix (14) and an
        // IDR slice, and an extension slice (20): only the IDR is kept.
        assert_eq!(
            d.push(&pkt(&[0x7e, 0x80, 0x80], false, 1, 90)),
            Output::Pending
        );
        let stap = [24, 0, 2, 0x6e, 1, 0, 2, 0x65, 7];
        assert_eq!(d.push(&pkt(&stap, false, 2, 90)), Output::Pending);
        let out = d.push(&pkt(&[0x74, 3], true, 3, 90));
        assert_eq!(out, Output::AccessUnit(vec![0, 0, 0, 1, 0x65, 7], true));
    }

    #[test]
    fn a_lost_packet_waits_for_the_next_idr() {
        let mut d = Depacketizer::default();
        assert!(matches!(
            d.push(&pkt(&[0x65, 1], true, 1, 90)),
            Output::AccessUnit(_, true)
        ));
        // seq 2 lost
        assert_eq!(d.push(&pkt(&[0x41, 1], true, 3, 180)), Output::Lost);
        assert_eq!(d.push(&pkt(&[0x41, 1], true, 4, 270)), Output::Lost);
        assert!(matches!(
            d.push(&pkt(&[0x65, 1], true, 5, 360)),
            Output::AccessUnit(_, true)
        ));
        assert!(matches!(
            d.push(&pkt(&[0x41, 1], true, 6, 450)),
            Output::AccessUnit(_, false)
        ));
    }

    #[test]
    fn packets_round_trip_through_the_depacketizer() {
        let big: Vec<u8> = std::iter::once(0x65)
            .chain((0..3000).map(|i| i as u8))
            .collect();
        let nals = vec![vec![0x67, 1, 2], vec![0x68, 3], big.clone()];
        let pkts = packetize(&nals, 1000);
        assert!(pkts.len() >= 5 && pkts.iter().all(|(p, _)| p.len() <= 1000));
        assert!(pkts.last().unwrap().1 && pkts.iter().filter(|p| p.1).count() == 1);
        let mut d = Depacketizer::default();
        let mut got = None;
        for (i, (p, m)) in pkts.iter().enumerate() {
            if let Output::AccessUnit(au, idr) = d.push(&pkt(p, *m, i as u16, 90)) {
                got = Some((au, idr));
            }
        }
        let (au, idr) = got.unwrap();
        assert!(idr);
        let mut want = Vec::new();
        for n in &nals {
            want.extend_from_slice(&[0, 0, 0, 1]);
            want.extend_from_slice(n);
        }
        assert_eq!(au, want);
        let r = rtp_packet(102, true, 7, 9, 11, &[1]);
        assert_eq!(r[1], 0x80 | 102);
    }

    #[test]
    fn keyframe_requests_are_recognised() {
        assert!(wants_keyframe(&pli(5, 42), 42));
        assert!(!wants_keyframe(&pli(5, 41), 42));
        // FIR for 42 after a receiver report.
        let mut c = vec![0x80, 201, 0, 1, 0, 0, 0, 5];
        c.extend_from_slice(&[
            0x84, 206, 0, 4, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0, 42, 1, 0, 0, 0,
        ]);
        assert!(wants_keyframe(&c, 42));
        assert!(!wants_keyframe(&[0x81, 206, 0, 9], 42));
    }

    #[test]
    fn previews_are_full_size_yuv_with_rgba_on_demand() {
        let (w, h) = (4u32, 2u32);
        let mut f = vec![235u8; 8];
        f.extend_from_slice(&[128, 128, 128, 128]);
        publish_preview("t-preview-yuv", &f, w, h);
        let got = super::super::frames::latest("t-preview-yuv").unwrap();
        assert_eq!((got.width, got.height), (w, h));
        assert!(got.yuv().is_some());
        let p = got.rgba();
        assert_eq!(p.len(), 8 * 4);
        assert!(p[0] > 250 && p[3] == 255 && p[7 * 4] > 250);
        // Exactly the previews' old conversion.
        assert_eq!(*p, ost_vfx::i420_to_rgba(&f, 4, 2));
        // Too short for its size: not published.
        publish_preview("t-preview-yuv", &f[..10], w, h);
        assert_eq!(
            super::super::frames::latest("t-preview-yuv").unwrap().seq,
            1
        );
        super::super::frames::clear("t-preview-yuv");
    }

    #[test]
    fn malformed_stap_a_is_ignored() {
        let mut d = Depacketizer::default();
        assert_eq!(
            d.push(&pkt(&[24, 0xff, 0xff, 1], true, 1, 1)),
            Output::Pending
        );
        assert_eq!(pli(1, 2), vec![0x81, 206, 0, 2, 0, 0, 0, 1, 0, 0, 0, 2]);
    }
}

#[cfg(test)]
#[path = "webrtc_video_tests.rs"]
mod sender_tests;

#[cfg(test)]
#[path = "webrtc_video_depacketizer_tests.rs"]
mod depacketizer_tests;

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod overuse_tests {
    use super::*;
    use std::time::{Duration, Instant};

    const FRAME: Duration = Duration::from_millis(33);

    /// Frames that each take `spent`, one every FRAME from `*t`: the first
    /// step change, if any.
    fn run(
        o: &mut Overuse,
        t: &mut Instant,
        n: usize,
        spent: Duration,
        size: (u32, u32),
    ) -> Option<usize> {
        (0..n).find_map(|_| {
            *t += FRAME;
            o.note_at(*t, spent, FRAME, size)
        })
    }

    #[test]
    fn overload_steps_down_and_room_steps_back_up() {
        let (mut o, mut t) = (Overuse::new(), Instant::now());
        // 30 ms of every 33: over OVERUSE_HIGH once eased in, then for
        // OVERUSE_DOWN.
        let start = t;
        assert_eq!(
            run(&mut o, &mut t, 400, Duration::from_millis(30), (1280, 720)),
            Some(1)
        );
        assert!(t - start >= OVERUSE_DOWN);
        assert_eq!(o.max_fs(), 2040);
        // Not again at once: measured afresh first.
        assert_eq!(
            run(&mut o, &mut t, 1, Duration::from_millis(30), (960, 540)),
            None
        );
        // Light work for OVERUSE_UP: back to the full size.
        let start = t;
        assert_eq!(
            run(&mut o, &mut t, 1000, Duration::from_millis(5), (960, 540)),
            Some(0)
        );
        assert!(t - start >= OVERUSE_UP);
        assert_eq!(o.max_fs(), 0);
    }

    /// One long stall (half a second) after normal work lifts `busy` over
    /// OVERUSE_HIGH for a few frames only: no step down.
    #[test]
    fn a_brief_stall_doesnt_step_down() {
        let (mut o, mut t) = (Overuse::new(), Instant::now());
        assert_eq!(
            run(&mut o, &mut t, 300, Duration::from_millis(10), (1280, 720)),
            None
        );
        assert_eq!(
            run(&mut o, &mut t, 1, Duration::from_millis(500), (1280, 720)),
            None
        );
        assert!(o.busy > OVERUSE_HIGH, "the stall shows: {}", o.busy);
        assert_eq!(
            run(&mut o, &mut t, 600, Duration::from_millis(10), (1280, 720)),
            None
        );
        assert_eq!(o.level, 0);
    }

    #[test]
    fn a_large_camera_isnt_stepped_back_up_while_its_step_is_busy() {
        // A 720p camera sent at 960x540, which takes 20 ms of 33: at 720p
        // it would take about 36 ms, so it stays a step down.
        let (mut o, mut t) = (Overuse::new(), Instant::now());
        o.camera_size(1280, 720);
        o.level = 1;
        // Settled at that step (as after stepping down).
        o.busy = 20.0 / 33.0;
        assert_eq!(
            run(&mut o, &mut t, 1000, Duration::from_millis(20), (960, 540)),
            None
        );
        // With little to do it goes back up.
        assert_eq!(
            run(&mut o, &mut t, 1000, Duration::from_millis(5), (960, 540)),
            Some(0)
        );
    }

    /// A meeting caps the picture between the 360p and 540p steps (1600
    /// macroblocks): a step up costs what is sent then, so with room for
    /// that the camera comes back up from 360p.
    /// A step up is judged at the rate the larger size would be sent at: a
    /// 30 fps camera held to 540p by the CPU, for a peer whose level takes
    /// 540p at 19 fps and 720p at 11, spending 24 ms a frame is 46 % busy;
    /// 720p's 1.78 times the pixels at 19 fps would be 81 %, at 11 fps 47 %,
    /// under OVERUSE_LOW: it steps back up. Projected at this step's rate
    /// it never would.
    #[test]
    fn a_step_up_is_judged_at_the_larger_sizes_rate() {
        let at_19 = Duration::from_secs_f64(1.0 / 19.0);
        let at_11 = Duration::from_secs_f64(1.0 / 11.0);
        let steady = |o: &mut Overuse| {
            let mut t = Instant::now();
            (0..2000).find_map(|_| {
                t += at_19;
                o.note_at(t, Duration::from_millis(24), at_19, (960, 540))
            })
        };
        let mut o = Overuse::new();
        o.level = 1;
        o.camera_size(1280, 720);
        o.up_interval(at_11);
        assert_eq!(o.up_fs(), Some(0));
        assert_eq!(steady(&mut o), Some(0));
        // Without the slower rate there: stays at 540p.
        let mut o = Overuse::new();
        o.level = 1;
        o.camera_size(1280, 720);
        assert_eq!(steady(&mut o), None);
        // A faster rate there counts as no faster than now.
        let mut o = Overuse::new();
        o.level = 1;
        o.camera_size(1280, 720);
        o.up_interval(Duration::from_millis(10));
        assert_eq!(steady(&mut o), None);
        assert_eq!(Overuse::new().up_fs(), None);
    }

    #[test]
    fn a_step_up_is_judged_at_the_capped_size() {
        let (mut o, mut t) = (Overuse::new(), Instant::now());
        o.camera_size(1280, 720);
        o.cap(1600);
        o.level = 2;
        o.busy = 0.25;
        // 25 % at 640x360: 57 % at 960x540, 44 % at the cap's 848x476.
        let spent = Duration::from_secs_f64(0.25 * FRAME.as_secs_f64());
        assert_eq!(run(&mut o, &mut t, 1000, spent, (640, 360)), Some(1));
        // Without the cap it would stay.
        let (mut o, mut t) = (Overuse::new(), Instant::now());
        o.camera_size(1280, 720);
        o.level = 2;
        o.busy = 0.25;
        assert_eq!(run(&mut o, &mut t, 1000, spent, (640, 360)), None);
    }

    #[test]
    fn a_step_up_costs_no_more_than_the_camera() {
        // A 640x480 camera at level 2 (556x416 sent): the 960x540 step is
        // sent as the camera's own 640x480, 44 % of 33 % at 556x416, not
        // the 75 % of 2040x256 pixels.
        let (mut o, mut t) = (Overuse::new(), Instant::now());
        o.camera_size(640, 480);
        o.level = 2;
        o.busy = 0.33;
        let spent = Duration::from_secs_f64(0.33 * FRAME.as_secs_f64());
        assert_eq!(run(&mut o, &mut t, 1000, spent, (556, 416)), Some(1));
    }

    /// Effects that cost in proportion to the picture (28.5 ms at 720p), a
    /// meeting capped at 920 macroblocks (360p): the effects run at the
    /// size that is sent, so what is measured is what a step up would
    /// cost, and the level doesn't cycle.
    #[test]
    fn a_capped_picture_doesnt_cycle_between_steps() {
        let (mut o, mut t) = (Overuse::new(), Instant::now());
        o.camera_size(1280, 720);
        let cap = 920;
        o.cap(cap);
        let mut changes = 0;
        for _ in 0..(120 * 30) {
            t += FRAME;
            let (w, h) = fit_to_fs(1280, 720, smallest_fs([o.max_fs(), cap]));
            let spent = Duration::from_secs_f64(0.0285 * (w * h) as f64 / (1280 * 720) as f64);
            if o.note_at(t, spent, FRAME, (w, h)).is_some() {
                changes += 1;
            }
        }
        assert_eq!(changes, 0);
    }

    #[test]
    fn the_interval_follows_a_slower_camera() {
        let mut c = Cadence::default();
        let mut t = Instant::now();
        // A camera that negotiated 15 fps, sent at a target of 30.
        for _ in 0..100 {
            t += Duration::from_millis(67);
            c.note(t, 1);
        }
        let i = c.interval(30);
        assert!(
            i >= Duration::from_millis(66) && i <= Duration::from_millis(68),
            "{i:?}"
        );
        // The target's own interval where the camera is faster.
        for _ in 0..200 {
            t += Duration::from_millis(33);
            c.note(t, 1);
        }
        assert_eq!(c.interval(15), Duration::from_secs_f64(1.0 / 15.0));
        assert!(c.interval(30) < Duration::from_millis(40));
    }

    #[test]
    fn frames_skipped_while_busy_still_count_as_the_cameras_rate() {
        let mut c = Cadence::default();
        let mut t = Instant::now();
        c.note(t, 1);
        // 100 ms of work, three frames waiting after it.
        for _ in 0..100 {
            t += Duration::from_millis(100);
            c.note(t, 3);
        }
        assert!(
            c.interval(30) < Duration::from_millis(40),
            "{:?}",
            c.interval(30)
        );
        // A stall counts for no more than LONGEST.
        t += Duration::from_secs(5);
        c.note(t, 1);
        assert!(c.interval(30) <= Duration::from_millis(60));
    }

    /// How many of `n` frames `every` apart (every other one `2 * jitter`
    /// late) the pacer lets through at `fps`.
    fn paced(n: u32, every: Duration, jitter: Duration, fps: u32) -> u32 {
        let (mut p, start) = (Pacer::default(), Instant::now());
        (0..n)
            .filter(|&i| {
                let late = if i % 2 == 0 {
                    jitter * 2
                } else {
                    Duration::ZERO
                };
                p.admit(start + every * i + late, fps)
            })
            .count() as u32
    }

    #[test]
    fn frames_are_paced_to_the_frame_rate_asked_for() {
        let ms = Duration::from_millis;
        let at_30 = Duration::from_secs_f64(1.0 / 30.0);
        // A 30 fps camera for a peer whose level takes 25: 10 s carry 250
        // frames, not 300 (the old 80 %-of-an-interval gap let all through).
        assert_eq!(paced(300, at_30, ms(0), 25), 250);
        // A camera at the rate asked for loses nothing, even a little
        // early and late in turn.
        assert_eq!(paced(300, at_30, ms(0), 30), 300);
        assert_eq!(paced(300, at_30, ms(3), 30), 300);
        // A 15 fps camera at 30 isn't halved, nor a 30 fps one at 24 thinned
        // to less than 24.
        assert_eq!(paced(150, at_30 * 2, ms(2), 30), 150);
        assert_eq!(paced(300, at_30, ms(0), 24), 240);
        // A screen captured at 30 for a 5 fps share: 5 a second.
        assert!(paced(300, at_30, ms(0), 5) <= 51);
        // A pause banks one frame at most: after 2 s without frames, the
        // third of three frames 5 ms apart waits at 25 fps.
        let (mut p, t) = (Pacer::default(), Instant::now());
        let after = t + Duration::from_secs(2);
        assert!(p.admit(t, 25));
        assert!(p.admit(after, 25));
        assert!(p.admit(after + ms(5), 25));
        assert!(!p.admit(after + ms(10), 25));
    }

    /// A level we don't know, with an explicit frame rate (max-fps), and a
    /// peer's max-fs far past what we send: the frame size is held to the
    /// largest we send, so the overuse steps' cap (reckoned in pixels,
    /// cap * 256) can't overflow and end the camera's thread.
    #[test]
    fn an_unknown_level_with_a_frame_rate_cap_keeps_to_what_we_send() {
        let largest = (SEND_W / 16) * (SEND_H / 16);
        let l = negotiated_limits("42e03c", "max-fps=1500").expect("15 fps");
        assert_eq!((l.max_fs, l.max_fps), (largest, 15));
        let big = negotiated_limits("42e01f", "max-fs=99999999;max-fps=1500").expect("15 fps");
        assert_eq!(big.max_fs, largest);
        let (mut o, mut t) = (Overuse::new(), Instant::now());
        o.camera_size(1280, 720);
        o.cap(l.max_fs);
        assert_eq!(
            run(&mut o, &mut t, 400, Duration::from_millis(30), (1280, 720)),
            Some(1)
        );
        // Each frame after the step reckons a step back up, at the cap.
        run(&mut o, &mut t, 100, Duration::from_millis(5), (960, 540));
    }

    /// The two readings of one fmtp side by side: Teams web's fallback
    /// re-offer for a 960x540 tile (live, 2026-12-21). Read as a first
    /// offer (RFC 6184: max-fs and max-mbps only raise level 3.1's 3600
    /// macroblocks), nothing is held; read as a 1:1 re-offer (Teams' P2P
    /// video subscription), the camera is held to 2040 at 30 fps.
    #[test]
    fn a_re_offers_max_fs_is_the_tiles_size_a_first_offers_raises_the_level() {
        let fmtp = "level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42e01f;max-fs=2040;max-mbps=67500;max-fps=3000";
        assert_eq!(negotiated_limits("42e01f", fmtp), None);
        let sub = subscribed_limits("42e01f", fmtp).expect("held to the tile");
        assert_eq!((sub.max_fs, sub.max_fps), (2040, 30));
        let (w, h) = fit_to_fs(1280, 720, sub.max_fs);
        assert_eq!((w, h), (960, 540));
        // A 640x360 tile: 920 macroblocks.
        let small = subscribed_limits("42e01f", "max-fs=920;max-mbps=27600;max-fps=3000").unwrap();
        assert_eq!((small.max_fs, small.max_fps), (920, 30));
        // Larger than we send, zero or absent: the level's own.
        assert_eq!(
            subscribed_limits("42e01f", "max-fs=8160;max-mbps=244800"),
            None
        );
        assert_eq!(subscribed_limits("42e01f", "max-fs=0;max-mbps=0"), None);
        assert_eq!(subscribed_limits("42e01f", ""), None);
    }

    #[test]
    fn a_peer_level_below_720p30_bounds_the_camera() {
        // Baseline 3.0 with nothing raised: 1620 macroblocks, 40500 a
        // second: 25 fps at the largest frame.
        let l = negotiated_limits("42c01e", "packetization-mode=1;profile-level-id=42c01e")
            .expect("limited");
        assert_eq!((l.max_fs, l.max_fps), (1620, 25));
        // The 960x540 step is more than that, a 640x360 frame fits.
        let (w, h) = fit_to_fs(1280, 720, l.max_fs);
        assert!(w.div_ceil(16) * h.div_ceil(16) <= 1620);
        // max-fs and max-mbps raise it, as the level's own 3.1 does.
        assert_eq!(
            negotiated_limits("42c01e", "max-fs=3600;max-mbps=108000"),
            None
        );
        assert_eq!(negotiated_limits("42e01f", ""), None);
        // 3.1 with 1080p frames allowed: still 720p30's macroblocks a
        // second, all a 720p camera needs (not 108000 / 8160 = 13 fps).
        assert_eq!(negotiated_limits("42e01f", "max-fs=8160"), None);
        // An explicit max-fps (hundredths) holds the rate whatever the
        // level takes, as Teams writes it in its fmtp.
        // Its frame size no larger than we send.
        let teams = negotiated_limits("42e01f", "max-fs=8160;max-mbps=135000;max-fps=1500")
            .expect("15 fps");
        assert_eq!((teams.max_fs, teams.max_fps), (3600, 15));
        assert_eq!(negotiated_limits("42e01f", "max-fps=3000"), None);
        assert_eq!(negotiated_limits("42e01f", "max-fps=junk"), None);
        // 3.0 raised to 1080p frames: 40500 a second is 11 fps at 720p.
        let wide = negotiated_limits("42e01e", "max-fs=8160").expect("limited");
        assert_eq!((wide.max_fs, wide.max_fps), (3600, 11));
        let low = negotiated_limits("42e00a", "").expect("1.0");
        assert_eq!((low.max_fs, low.max_fps), (99, 15));
        // Unknown levels and junk limit nothing.
        assert_eq!(negotiated_limits("42e0ff", ""), None);
        // Baseline 2.0 with its frame size and rate raised to 3.0's still
        // takes 2 Mbit/s (Table A-1's MaxBR): the camera's 2.5 Mbit/s with
        // a settled 4 Mbit/s estimate is held to it. max-br raises it.
        let l20 = negotiated_limits("42e014", "max-fs=1620;max-mbps=40500").expect("2 Mbit/s");
        assert_eq!((l20.max_fs, l20.max_fps, l20.max_kbps), (1620, 25, 2000));
        let settled = Some((4_000_000, true));
        assert_eq!(
            rates(&CAMERA, false, settled, Some(l20), u32::MAX, &[]).kbps,
            2000
        );
        assert_eq!(
            rates(&CAMERA, false, settled, None, u32::MAX, &[]).kbps,
            2500
        );
        let raised = negotiated_limits("42e014", "max-fs=3600;max-mbps=108000;max-br=14000");
        assert_eq!(raised, None);
        // Level 1b (1.1's number with constraint_set3): 128 kbit/s.
        assert_eq!(
            negotiated_limits("42f00b", "").map(|l| l.max_kbps),
            Some(128)
        );
        assert_eq!(
            negotiated_limits("42e00b", "").map(|l| l.max_kbps),
            Some(192)
        );
        // 3.0 and up take more than the camera sends: only the size holds.
        assert_eq!(
            negotiated_limits("42c01e", "").map(|l| l.max_kbps),
            Some(10000)
        );
        // Level 5.0 (or one we don't know) with an explicit max-fps: held
        // to it all the same.
        let l50 = negotiated_limits("42e032", "packetization-mode=1;max-fps=1500").expect("15 fps");
        assert_eq!(l50.max_fps, 15);
        assert_eq!(
            negotiated_limits("42e0ff", "max-fps=1500").map(|l| l.max_fps),
            Some(15)
        );
        assert_eq!(negotiated_limits("42e033", ""), None);
        assert_eq!(negotiated_limits("", ""), None);
    }

    /// The level's frame rate is taken at the size the sender holds frames
    /// to itself (efficiency mode, the bitrate scaler, CPU overuse), not
    /// at the largest the level takes: Baseline 3.0 raised to 720p frames
    /// is 11 fps at 720p, but 30 at efficiency mode's size. A peer's
    /// max-fps and a processor's rate still hold.
    /// A processor's layer with max-fs=0 or max-br=0 (which parse_layer
    /// takes) never lifts the peer's ceiling: a level-3.0 peer's 1620
    /// macroblocks hold, whatever the bitrate scaler's step.
    /// The level's rate is taken at the camera's own size too: a 640x480
    /// camera for a peer at Baseline 3.0 raised to 720p frames (11 fps at
    /// 720p) goes at 30, its 1200 macroblocks well within 40500 a second.
    #[test]
    fn the_level_rate_takes_the_cameras_own_size() {
        assert_eq!(held_fs(false, 0, 0, 1200), 1200);
        assert_eq!(held_fs(false, 2040, 0, 3600), 2040);
        assert_eq!(held_fs(true, 0, 0, 3600), EFFICIENT_FS);
        assert_eq!(held_fs(false, 0, 0, 0), 0);
        let c = SendControl::for_call(false, false);
        c.set_ceiling(negotiated_limits("42c01e", "max-fs=3600"));
        let fs = held_fs(false, 0, 0, 40 * 30);
        assert_eq!(c.get_at(fs).unwrap().max_fps, 30);
        assert_eq!(c.get_at(held_fs(false, 0, 0, 3600)).unwrap().max_fps, 11);
    }

    #[test]
    fn a_layers_zero_never_lifts_the_peers_ceiling() {
        let c = SendControl::for_call(true, false);
        c.set_ceiling(negotiated_limits("42c01e", ""));
        let (layer, _) = parse_layer("max-fs=0;max-br=600;max-fps=3000").unwrap();
        c.set(layer);
        let got = c.get_at(2040).unwrap();
        assert_eq!((got.max_fs, got.max_kbps), (1620, 600));
        let (layer, _) = parse_layer("max-fs=405;max-br=0;max-fps=1500").unwrap();
        c.set(layer);
        let got = c.get_at(0).unwrap();
        assert_eq!((got.max_fs, got.max_kbps, got.max_fps), (405, 10000, 15));
    }

    #[test]
    fn the_levels_rate_is_taken_at_the_size_sent() {
        let c = SendControl::for_call(false, false);
        c.set_ceiling(negotiated_limits("42c01e", "max-fs=3600"));
        assert_eq!(c.get().unwrap().max_fps, 11);
        let efficient = c.get_at(EFFICIENT_FS).unwrap();
        assert_eq!((efficient.max_fs, efficient.max_fps), (3600, 30));
        // A scaler step to 960x540 (2040): 40500 / 2040 = 19 fps.
        assert_eq!(c.get_at(2040).unwrap().max_fps, 19);
        c.set_ceiling(negotiated_limits("42c01e", "max-fs=3600;max-fps=1500"));
        assert_eq!(c.get_at(EFFICIENT_FS).unwrap().max_fps, 15);
        let m = SendControl::for_call(true, false);
        m.set_ceiling(negotiated_limits("42c01e", "max-fs=3600"));
        m.set(SendLimits {
            max_fs: 920,
            max_kbps: 1500,
            max_fps: 15,
            max_mbps: 0,
            fps_cap: 0,
        });
        assert_eq!(m.get_at(EFFICIENT_FS).unwrap().max_fps, 15);
    }

    #[test]
    fn a_processors_request_is_held_to_the_peers_level() {
        let c = SendControl::default();
        assert_eq!(c.get(), None);
        let level = negotiated_limits("42c01e", "").unwrap();
        c.set_ceiling(Some(level));
        assert_eq!(c.get(), Some(level));
        // A larger request is held to it, a smaller one is kept.
        c.set(SendLimits {
            max_fs: 8160,
            max_kbps: 1000,
            max_fps: 30,
            max_mbps: 0,
            fps_cap: 0,
        });
        let got = c.get().unwrap();
        assert_eq!((got.max_fs, got.max_kbps, got.max_fps), (1620, 1000, 25));
        c.set(SendLimits {
            max_fs: 405,
            max_kbps: 291,
            max_fps: 15,
            max_mbps: 0,
            fps_cap: 0,
        });
        let got = c.get().unwrap();
        assert_eq!((got.max_fs, got.max_kbps, got.max_fps), (405, 291, 15));
        // A later answer at a higher level lifts the ceiling.
        c.set_ceiling(None);
        assert_eq!(c.get().map(|l| l.max_fs), Some(405));

        // A level whose macroblocks a second hold its largest frame to
        // 11 fps (3.0 raised to 720p frames) takes 30 at the 920-macroblock
        // layer a meeting asks for: 27600 of its 40500 a second.
        let c = SendControl::default();
        c.set_ceiling(negotiated_limits("42c01e", "max-fs=3600"));
        assert_eq!(c.get().map(|l| l.max_fps), Some(11));
        let layer = SendLimits {
            max_fs: 920,
            max_kbps: 586,
            max_fps: 30,
            max_mbps: 0,
            fps_cap: 0,
        };
        c.set(layer);
        let got = c.get().unwrap();
        assert_eq!((got.max_fs, got.max_fps), (920, 30));
        // An explicit max-fps holds at any size.
        c.set_ceiling(negotiated_limits("42e01f", "max-fps=1500"));
        assert_eq!(c.get().unwrap().max_fps, 15);
        // Also where the level held the largest frame lower still (11 fps
        // at 3600 macroblocks): at 920 the level takes 30, the peer's
        // max-fps 15.
        c.set_ceiling(negotiated_limits("42c01e", "max-fs=3600;max-fps=1500"));
        c.set(layer);
        assert_eq!(c.get().unwrap().max_fps, 15);
    }

    #[test]
    fn a_moderate_load_stays_put() {
        let (mut o, mut t) = (Overuse::new(), Instant::now());
        assert_eq!(
            run(&mut o, &mut t, 1000, Duration::from_millis(16), (1280, 720)),
            None
        );
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod bitrate_tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Feeds `kbps` once a second for `secs`; the last step made.
    fn feed(
        s: &mut BitrateScaler,
        t0: Instant,
        from: u64,
        secs: u64,
        kbps: u32,
        fps: u32,
    ) -> Option<usize> {
        (from..=from + secs)
            .filter_map(|t| s.note_at(kbps, fps, t0 + Duration::from_secs(t)))
            .last()
    }

    /// A 1:1 peer's level that takes less than the camera's rate sizes the
    /// camera for it: a peer at level 1.2 (384 kbit/s) that takes 960x540
    /// frames at 30 fps (max-fs, max-mbps) gets 640x360, which 384 kbit/s
    /// suits, not 960x540 at 384 kbit/s for the rest of the call. A
    /// meeting's request (no level) leaves the scaler to the uplink.
    /// A 1:1 camera is held to Teams' rate for the size it sends: 575
    /// kbit/s at 640x360, 1125 at 960x540, 2500 at 720p (portrait too); a
    /// lower rate stays; a meeting's camera keeps what the processor asks.
    #[test]
    fn a_one_to_one_cameras_rate_follows_its_size() {
        assert_eq!(camera_kbps(2500, (640, 360), true), 575);
        assert_eq!(camera_kbps(2500, (960, 540), true), 1125);
        assert_eq!(camera_kbps(2500, (1280, 720), true), 2500);
        assert_eq!(camera_kbps(2500, (360, 640), true), 575);
        assert_eq!(camera_kbps(2500, (320, 180), true), 175);
        assert_eq!(camera_kbps(2500, (424, 240), true), 500);
        assert_eq!(camera_kbps(300, (640, 360), true), 300);
        assert_eq!(camera_kbps(4000, (1920, 1080), true), 4000);
        assert_eq!(camera_kbps(2500, (640, 360), false), 2500);
    }

    #[test]
    fn a_peer_levels_bitrate_sizes_the_camera_too() {
        let l = negotiated_limits("42e00c", "max-fs=2040;max-mbps=61200").expect("1.2");
        assert_eq!((l.max_fs, l.max_kbps, l.max_fps), (2040, 384, 30));
        let settled = Some((4_000_000, true));
        let r = rates(&CAMERA, false, settled, Some(l), l.max_kbps, &[]);
        assert_eq!((r.kbps, r.scaler_kbps), (384, Some(384)));
        let (mut s, t0) = (BitrateScaler::new(), Instant::now());
        feed(&mut s, t0, 0, 10, r.scaler_kbps.unwrap(), r.fps);
        assert_eq!(s.max_fs(), 920);
        let r = rates(&CAMERA, false, settled, Some(l), u32::MAX, &[]);
        assert_eq!(r.kbps, 384);
        assert!(r.scaler_kbps.unwrap() > 2000, "{r:?}");
    }

    /// A step up is priced at the rate the larger step would go at: a
    /// peer at Baseline 3.0 raised to 720p frames takes 540p at 19 fps and
    /// 720p at 11, so 795 kbit/s at 540p is room for 720p (743 kbit/s at
    /// 11 fps with the margin and keyframe), not short of it (1090 at 19).
    #[test]
    fn a_step_up_is_priced_at_the_larger_steps_rate() {
        let t0 = Instant::now();
        let at_540 = || {
            let s = BitrateScaler::starting_at(Some(600), 30);
            assert_eq!(s.max_fs(), 2040);
            s
        };
        let mut s = at_540();
        let up = (0..=40)
            .filter_map(|t| s.note_up_at(795, 19, 11, t0 + Duration::from_secs(t)))
            .last();
        assert_eq!((up, s.max_fs()), (Some(0), 0));
        let mut s = at_540();
        let same = (0..=40)
            .filter_map(|t| s.note_up_at(795, 19, 19, t0 + Duration::from_secs(t)))
            .last();
        assert_eq!((same, s.max_fs()), (None, 2040));
    }

    #[test]
    fn the_scaler_follows_the_uplink_not_the_caps() {
        let layer = SendLimits {
            max_fs: 920,
            max_kbps: 300,
            max_fps: 30,
            max_mbps: 0,
            fps_cap: 0,
        };
        // A 1:1 call without an estimate: the old 600 kbit/s, which the
        // scaler goes by too.
        assert_eq!(
            rates(&CAMERA, false, None, None, u32::MAX, &[]),
            Rates {
                fps: 30,
                kbps: 600,
                scaler_kbps: Some(600),
                want: 600,
            }
        );
        // An estimate of 4 Mbit/s: up to 2.5 Mbit/s. A meeting's small
        // layer caps what is sent, not what the scaler sees.
        let settled = Some((4_000_000, true));
        assert_eq!(
            rates(&CAMERA, false, settled, None, u32::MAX, &[]).kbps,
            2500
        );
        let r = rates(&CAMERA, false, settled, Some(layer), u32::MAX, &[]);
        assert_eq!((r.kbps, r.scaler_kbps), (300, Some(2500)));
        // A poor uplink: 85 % of what the estimate leaves after audio,
        // for both.
        let r = rates(&CAMERA, false, Some((500_000, true)), None, u32::MAX, &[]);
        assert_eq!((r.kbps, r.scaler_kbps), (370, Some(370)));
        // Still settling from the start rate: sent at what it allows, but
        // the size isn't changed yet.
        let r = rates(&CAMERA, false, Some((600_000, false)), None, u32::MAX, &[]);
        assert_eq!((r.kbps, r.scaler_kbps), (455, None));
    }

    #[test]
    fn a_camera_and_a_shared_screen_split_the_estimate() {
        let estimate = Some((2_000_000, true));
        // 2 Mbit/s leaves 1645 kbit/s for video: the camera alone takes it.
        let alone = rates(&CAMERA, false, estimate, None, u32::MAX, &[]);
        assert_eq!((alone.kbps, alone.want), (1645, 2500));
        // With a screen shared at 1500 kbit/s, half each: together no more
        // than the estimate leaves (each claimed all 1645 before).
        let share = SendConfig {
            fps: 10,
            kbps: 1500,
            estimated_kbps: 1500,
            preview: None,
            repeat: None,
            health: super::super::call_health::Kind::ShareSend,
            effects: false,
            avatar: false,
        };
        let camera = rates(&CAMERA, false, estimate, None, u32::MAX, &[1500]);
        let screen = rates(&share, false, estimate, None, u32::MAX, &[camera.want]);
        assert_eq!((camera.kbps, screen.kbps), (822, 822));
        assert!(camera.kbps + screen.kbps <= 1645);
        // The camera's scaler goes by its part.
        assert_eq!(camera.scaler_kbps, Some(822));
        // A screen the processor holds to 300 kbit/s leaves the rest.
        let layer = SendLimits {
            max_fs: 8160,
            max_kbps: 300,
            max_fps: 10,
            max_mbps: 0,
            fps_cap: 0,
        };
        let screen = rates(&share, false, estimate, Some(layer), u32::MAX, &[2500]);
        assert_eq!((screen.kbps, screen.want), (300, 300));
        let camera = rates(&CAMERA, false, estimate, None, u32::MAX, &[screen.want]);
        assert_eq!(camera.kbps, 1345);
        // Without an estimate nothing is split: the configured rates.
        assert_eq!(
            rates(&CAMERA, false, None, None, u32::MAX, &[1500]).kbps,
            600
        );
    }

    /// A 1:1 camera a peer asks for at 640x360 is sent at 575 kbit/s at
    /// most, and asks for no more: a screen shared beside it gets the rest
    /// of what a settled 2 Mbit/s estimate leaves (1645 - 575 = 1070), not
    /// half (822). The size held is the peer's and efficiency mode's, from
    /// the camera's own frame; before its first frame, the rate as it is; a
    /// meeting's camera keeps what the processor asks.
    #[test]
    fn a_one_to_one_cameras_demand_is_held_to_its_size() {
        let estimate = Some((2_000_000, true));
        let share = SendConfig {
            fps: 10,
            kbps: 1500,
            estimated_kbps: 1500,
            preview: None,
            repeat: None,
            health: super::super::call_health::Kind::ShareSend,
            effects: false,
            avatar: false,
        };
        let camera = rates(&CAMERA, false, estimate, None, u32::MAX, &[1500]);
        let want = demand_kbps(camera.want, (1280, 720), 920, true);
        assert_eq!(want, 575);
        let screen = rates(&share, false, estimate, None, u32::MAX, &[want]);
        assert_eq!(screen.kbps, 1070);
        assert_eq!(demand_kbps(2500, (1280, 720), 0, true), 2500);
        assert_eq!(demand_kbps(2500, (1280, 720), 2040, true), 1125);
        assert_eq!(demand_kbps(2500, (640, 360), 0, true), 575);
        assert_eq!(demand_kbps(2500, (0, 0), 920, true), 2500);
        assert_eq!(demand_kbps(2500, (1280, 720), 920, false), 2500);
    }

    /// A 1:1 camera's estimate floor is the rate it is really sent at
    /// without one: 600 kbit/s held to 575 at 640x360, so an estimate that
    /// leaves 590 for video is followed (down too, from then on); 300 in
    /// efficiency mode; as configured before the first frame or in a
    /// meeting.
    #[test]
    fn a_one_to_one_cameras_estimate_floor_is_its_capped_rate() {
        assert_eq!(own_kbps(600, false, (1280, 720), 920, true), 575);
        assert_eq!(own_kbps(600, true, (1280, 720), EFFICIENT_FS, true), 300);
        assert_eq!(own_kbps(600, false, (0, 0), 920, true), 600);
        assert_eq!(own_kbps(600, false, (1280, 720), 920, false), 600);
        // 758 kbit/s leaves 590 for video: above 575, not above 600.
        let bps = 758_200;
        assert_eq!(video_kbps_of(bps), 590);
        let own = own_kbps(600, false, (1280, 720), 920, true);
        assert!(EstimateCap::new(true).follows(own, bps));
        assert!(!EstimateCap::new(true).follows(600, bps));
    }

    #[test]
    fn a_budget_is_split_max_min_fair() {
        assert_eq!(fair_share(1000, 800, &[]), 800);
        assert_eq!(fair_share(1000, 2500, &[]), 1000);
        assert_eq!(fair_share(1000, 2500, &[1500]), 500);
        assert_eq!(fair_share(1000, 2500, &[200]), 800);
        assert_eq!(fair_share(1000, 200, &[2500]), 200);
        assert_eq!(fair_share(1000, 300, &[300, 2500]), 300);
        assert_eq!(fair_share(1000, 2500, &[300, 2500]), 350);
    }

    #[test]
    fn without_an_estimate_the_scaler_starts_at_the_rates_size() {
        // 600 kbit/s at 30 fps: 540p from the first frame.
        let start = rates(&CAMERA, false, None, None, u32::MAX, &[]);
        let s = BitrateScaler::starting_at(start.scaler_kbps, start.fps);
        assert_eq!(s.max_fs(), 2040);
        // An estimate still settling: as it is until it has.
        let start = rates(&CAMERA, false, Some((600_000, false)), None, u32::MAX, &[]);
        assert_eq!(BitrateScaler::starting_at(start.scaler_kbps, 30).level(), 0);
        assert_eq!(BitrateScaler::starting_at(Some(1500), 30).level(), 0);
        assert_eq!(BitrateScaler::starting_at(Some(10), 30).level(), 4);
    }

    #[test]
    fn a_brief_dip_changes_nothing() {
        let (mut s, t0) = (BitrateScaler::new(), Instant::now());
        assert_eq!(feed(&mut s, t0, 0, 1, 200, 30), None);
        // Back up before BITRATE_DOWN: the clock starts over.
        assert_eq!(feed(&mut s, t0, 2, 5, 1500, 30), None);
        assert_eq!(feed(&mut s, t0, 8, 1, 200, 30), None);
        assert_eq!(s.max_fs(), 0);
    }

    #[test]
    fn a_sustained_low_rate_steps_down_one_size_at_a_time() {
        let (mut s, t0) = (BitrateScaler::new(), Instant::now());
        // 600 kbit/s: enough for 540p, not for 720p.
        assert_eq!(feed(&mut s, t0, 0, 3, 600, 30), Some(1));
        assert_eq!(s.max_fs(), 2040);
        assert_eq!(feed(&mut s, t0, 4, 30, 600, 30), None);
        // 100 kbit/s: down again, every BITRATE_DOWN, to the smallest.
        assert_eq!(feed(&mut s, t0, 40, 30, 100, 30), Some(4));
        assert_eq!(s.max_fs(), 240);
        assert_eq!(feed(&mut s, t0, 80, 30, 100, 30), None);
    }

    #[test]
    fn stepping_up_waits_longer_and_wants_a_margin() {
        let (mut s, t0) = (BitrateScaler::new(), Instant::now());
        assert_eq!(feed(&mut s, t0, 0, 3, 300, 30), Some(1));
        // Just over 720p's minimum is not enough to go back, nor its margin
        // without room for a 720p keyframe (1300 + 267 kbit/s).
        assert_eq!(feed(&mut s, t0, 4, 40, 1100, 30), None);
        assert_eq!(feed(&mut s, t0, 45, 40, 1500, 30), None);
        // Clearly over it, but not for long enough yet.
        assert_eq!(feed(&mut s, t0, 90, 29, 1700, 30), None);
        // A dip restarts the wait.
        assert_eq!(feed(&mut s, t0, 120, 1, 1100, 30), None);
        assert_eq!(feed(&mut s, t0, 122, 29, 1700, 30), None);
        assert_eq!(feed(&mut s, t0, 151, 2, 1700, 30), Some(0));
        assert_eq!(s.max_fs(), 0);
    }

    /// A camera between two steps (17 fps under a 30 fps limit) is encoded
    /// at the step above (20), never below what it gives; one just over a
    /// step (15.4) is encoded at 15 and paced to it. Either way no more
    /// frames go to the encoder than it was set up for.
    #[test]
    fn a_camera_is_never_encoded_for_fewer_frames_than_it_is_sent() {
        for (gap_us, want) in [(58_824u64, 20u32), (64_935, 15), (66_667, 15), (33_333, 30)] {
            let (mut c, mut p) = (Cadence::default(), Pacer::default());
            let mut t = Instant::now();
            let mut admitted = Vec::new();
            for _ in 0..(20_000_000 / gap_us) {
                t += Duration::from_micros(gap_us);
                c.note(t, 1);
                if let Some(fps) = admit_at(&c, &mut p, t, 30, true) {
                    admitted.push((t, fps));
                }
            }
            // The last 10 s, once settled.
            let start = t - Duration::from_secs(10);
            let last: Vec<u32> = admitted
                .iter()
                .filter(|(at, _)| *at > start)
                .map(|(_, fps)| *fps)
                .collect();
            assert!(
                last.iter().all(|&f| f == want),
                "{gap_us} us: {:?}",
                &last[..3]
            );
            // (One more at most: where a 10 s window falls.)
            assert!(
                last.len() as u32 <= 10 * want + 1,
                "{gap_us} us: {} frames in 10 s for a {want} fps encoder",
                last.len()
            );
        }
    }

    #[test]
    fn a_slower_camera_is_encoded_and_scaled_at_its_own_rate() {
        let (mut c, mut t) = (Cadence::default(), Instant::now());
        // Nothing seen yet: the limit.
        assert_eq!(c.camera_fps(30), 30);
        // A 720p camera that negotiated 15 fps under a 30 fps limit: once
        // its rate has held for SETTLE (not before).
        for _ in 0..20 {
            t += Duration::from_millis(67);
            c.note(t, 1);
        }
        assert_eq!(c.camera_fps(30), 30);
        for _ in 0..20 {
            t += Duration::from_millis(67);
            c.note(t, 1);
        }
        assert_eq!(c.camera_fps(30), 15);
        // A settled 1 Mbit/s estimate leaves 795 kbit/s: at the camera's
        // 15 fps that keeps 720p, where weighed at 30 it went to 540p.
        let t0 = Instant::now();
        let mut at_own = BitrateScaler::new();
        assert_eq!(feed(&mut at_own, t0, 0, 10, 795, c.camera_fps(30)), None);
        let mut at_limit = BitrateScaler::new();
        assert_eq!(feed(&mut at_limit, t0, 0, 10, 795, 30), Some(1));
        // Back at (nearly) the limit: the limit. At 25: 25.
        for _ in 0..90 {
            t += Duration::from_millis(34);
            c.note(t, 1);
        }
        assert_eq!(c.camera_fps(30), 30);
        for _ in 0..80 {
            t += Duration::from_millis(40);
            c.note(t, 1);
        }
        assert_eq!(c.camera_fps(30), 25);
        // Never over the limit.
        assert_eq!(c.camera_fps(15), 15);
        // Faster again: at the limit at once, not 2 s later (frames are
        // let through at the limit meanwhile). Settled at 15 first.
        let (mut c, mut t) = (Cadence::default(), Instant::now());
        for _ in 0..40 {
            t += Duration::from_millis(67);
            c.note(t, 1);
        }
        assert_eq!(c.camera_fps(30), 15);
        for _ in 0..5 {
            t += Duration::from_millis(34);
            c.note(t, 1);
        }
        assert_eq!(c.camera_fps(30), 30);
        // A shared screen goes at the limit whatever its frames' pace.
        assert_eq!(send_rate(&c, 30, true), 30);
        let mut slow = Cadence::default();
        for i in 0..60u32 {
            slow.note(t + Duration::from_millis(200) * i, 1);
        }
        assert_eq!(send_rate(&slow, 30, true), 5);
        assert_eq!(send_rate(&slow, 30, false), 30);
        // A stall or a slow moment at 30 fps isn't a slower camera: the
        // rate it sends at stays (no new encoder, no keyframe).
        let (mut c, mut t) = (Cadence::default(), Instant::now());
        for _ in 0..90 {
            t += Duration::from_millis(33);
            c.note(t, 1);
        }
        for gap in [200, 120, 33, 33, 90, 33] {
            t += Duration::from_millis(gap);
            c.note(t, 1);
            assert_eq!(c.camera_fps(30), 30);
        }
    }

    #[test]
    fn a_sawing_estimate_doesnt_step_up_to_the_links_edge() {
        // 360p on a 1 Mbit/s link (2026-12-17): the video rate saws between
        // about 590 kbit/s and peaks over 540p's 650 that last 19 s. The
        // peaks used to step it up to 540p at the link's edge, and its
        // keyframe froze the picture for 5 s.
        let (mut s, t0) = (BitrateScaler::starting_at(Some(300), 30), Instant::now());
        assert_eq!(s.max_fs(), 920);
        for cycle in 0..8 {
            let at = cycle * 25;
            assert_eq!(feed(&mut s, t0, at, 4, 590, 30), None);
            assert_eq!(feed(&mut s, t0, at + 5, 19, 900, 30), None);
        }
        assert_eq!(s.max_fs(), 920);
        // Steady but with no room for 540p's keyframe (650 + 133): it stays.
        assert_eq!(feed(&mut s, t0, 200, 120, 700, 30), None);
        // Steady with room, for BITRATE_UP: 540p.
        assert_eq!(feed(&mut s, t0, 321, 29, 800, 30), None);
        assert_eq!(feed(&mut s, t0, 350, 2, 800, 30), Some(1));
    }

    #[test]
    fn the_limits_follow_the_frame_rate() {
        let t0 = Instant::now();
        // 600 kbit/s at 30 fps keeps 540p; at 15 fps the same bits a frame
        // need only half: 720p is kept.
        let mut s = BitrateScaler::new();
        assert_eq!(feed(&mut s, t0, 0, 10, 600, 15), None);
        let mut s = BitrateScaler::new();
        assert_eq!(feed(&mut s, t0, 0, 10, 600, 30), Some(1));
        // And 500 kbit/s at 15 fps is plenty for 720p.
        let mut s = BitrateScaler::new();
        assert_eq!(feed(&mut s, t0, 0, 10, 520, 15), None);
        assert_eq!(s.max_fs(), 0);
    }

    #[test]
    fn the_smallest_limit_wins() {
        assert_eq!(smallest_fs([0, 0]), 0);
        assert_eq!(smallest_fs([0, 920]), 920);
        assert_eq!(smallest_fs([2040, 920]), 920);
    }
}
