// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Send-side bandwidth estimation, as Teams' clients do it for Call
//! health's "Teams send limit" (network-sent-bw-estimate) and their video
//! encoder: every RTP packet we send carries a transport-wide sequence
//! number (header extension 3, draft-holmer-rmcat-transport-wide-cc-
//! extensions-01, the extension our offers already declare); the meeting's
//! media processor reports when each arrived (RTCP RTPFB, FMT 15), and a
//! Google-congestion-control style estimator turns those reports into the
//! rate the network takes:
//! - delay-based: one-way delay variation between packet groups through a
//!   trendline filter against an adaptive threshold (overuse cuts to 85 %
//!   of what got through, normal grows 8 % a second, underuse holds);
//! - loss-based: under 2 % loss grows 5 %, over 10 % cuts by half the loss;
//! - the estimate is the lower of the two;
//! - probing (TASK-0845, as WebRTC's ProbeController and
//!   ProbeBitrateEstimator): the estimate only grows to 1.5 times what
//!   actually gets through, so a sender that uses less than it may (simple
//!   pictures, a size held down by the CPU) would never learn the uplink.
//!   A short burst of padding at a target rate (a probe cluster) is sent at
//!   the start, again higher while each answers, and every few seconds
//!   while we send less than the estimate allows; the rate its packets
//!   arrived at raises the estimate. While the delay detector reads
//!   overuse no probe goes out and a probe's result doesn't count.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Where the estimate starts (bit/s), and its bounds.
const START_BPS: f64 = 600_000.0;
const MIN_BPS: f64 = 80_000.0;
const MAX_BPS: f64 = 4_000_000.0;
/// Packets sent within this of each other are one group (GCC's burst).
const BURST: Duration = Duration::from_millis(5);
/// The trendline filter's window and gain.
const WINDOW: usize = 20;
const TREND_GAIN: f64 = 4.0;
const SMOOTHING: f64 = 0.9;
/// How long send history is kept for matching feedback.
const HISTORY: Duration = Duration::from_secs(5);
/// How long after the first feedback the estimate is taken as settled
/// (from its start rate towards what the uplink takes).
const SETTLE: Duration = Duration::from_secs(5);
/// Probing: the first cluster's rate (times the start), a cluster's least
/// packets and length, the padding each packet carries (RTP padding is at
/// most 255 bytes), how long to wait for its feedback, when an answer is
/// good enough to probe higher, and when we count as using less than the
/// estimate allows (application-limited) and probe again.
const PROBE_FIRST: f64 = 3.0;
const PROBE_MIN_PACKETS: usize = 5;
/// 30 ms, not WebRTC's 15: a token-bucket shaper lets its bucket through
/// at line speed (6 KB, the whole of a 15 ms cluster at 3 Mbit/s, read
/// 1.6 Mbit/s on a 1 Mbit/s link live), so a cluster has to outlast it.
const PROBE_LENGTH: Duration = Duration::from_millis(30);
pub const PROBE_PADDING: usize = 255;
const PROBE_WAIT: Duration = Duration::from_secs(1);
const PROBE_FURTHER: f64 = 0.7;
const PROBE_MIN_RECEIVED: f64 = 0.8;
/// WebRTC's ProbeBitrateEstimator: a cluster that arrived at under this
/// fraction of its send rate met the link's limit, and counts at
/// `PROBE_UTILIZATION` of its receive rate.
const PROBE_SATURATED: f64 = 0.9;
const PROBE_UTILIZATION: f64 = 0.95;
const ALR_RATIO: f64 = 0.65;
const ALR_HOLD: Duration = Duration::from_secs(1);
const ALR_EVERY: Duration = Duration::from_secs(5);
/// WebRTC's probe after a large drop: an estimate falling under this
/// fraction of what it was, while we sent under the earlier estimate
/// allows (a drop a burst of our own may have caused, as an encoder
/// raising its rate after a probe), is probed at `PROBE_AFTER_DROP` of
/// the earlier level within `PROBE_DROP_WINDOW`: a spurious drop is undone
/// in a probe's round trip, a real one confirmed.
const PROBE_DROP: f64 = 0.66;
const PROBE_AFTER_DROP: f64 = 0.85;
const PROBE_DROP_WINDOW: Duration = Duration::from_secs(5);
/// How long a probe's measure of the link's limit stands for an overuse
/// cut (probes go out every ALR_EVERY while application-limited).
const LINK_KEPT: Duration = Duration::from_secs(10);

/// The estimate for this process's call (bit/s; 0 when nothing yet): Call
/// health and the video encoder read it.
static CURRENT: AtomicU64 = AtomicU64::new(0);

pub fn current_bps() -> u64 {
    CURRENT.load(Ordering::Relaxed)
}

/// One call's send side: shared by the audio and video senders (they
/// share the transport, so the sequence is transport-wide) and the RTCP
/// reader.
pub type Shared = Arc<Mutex<SendSide>>;

/// Whether calls probe: always, except that a test-harness build (the
/// `dev-hooks` feature) takes `OST_BWE_PROBING=0` to turn it off, for a
/// live before and after with one binary.
fn probing() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| probing_from(crate::dev_env_string("OST_BWE_PROBING").as_deref()))
}

fn probing_from(switch: Option<&str>) -> bool {
    switch.is_none_or(|v| v.trim() != "0")
}

/// A call's send side, stamping the transport-wide sequence under `id`
/// (the id its SDP negotiated).
pub fn shared(id: u8) -> Shared {
    CURRENT.store(START_BPS as u64, Ordering::Relaxed);
    Arc::new(Mutex::new(SendSide::new(id)))
}

/// Call ended: no estimate.
pub fn reset() {
    CURRENT.store(0, Ordering::Relaxed);
}

struct Sent {
    at: Instant,
    size: usize,
    /// The probe cluster it belongs to.
    probe: Option<u32>,
    /// A feedback has said it arrived: its arrival counted.
    acked: bool,
}

/// A probe to send now: `packets` padding packets of `PROBE_PADDING`
/// bytes, spaced to `bps` (stamped with [`SendSide::stamp_probe`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbeCluster {
    pub id: u32,
    pub bps: f64,
    pub packets: usize,
}

impl ProbeCluster {
    /// The gap between the cluster's packets of `size` bytes on the wire.
    pub fn spacing(&self, size: usize) -> Duration {
        Duration::from_secs_f64(size as f64 * 8.0 / self.bps.max(1.0))
    }
}

/// A cluster sent and waiting for its feedback.
struct Pending {
    cluster: ProbeCluster,
    started: Instant,
    sent: usize,
    /// All of it sent (or the sender stopped early): only then does the
    /// feedback make a result, as packets still to go may yet meet
    /// congestion.
    finished: bool,
    /// What the feedback says of its packets, by transport-wide sequence
    /// (a packet reported twice counts once): (sent, arrival µs, size).
    got: BTreeMap<u64, (Instant, i64, usize)>,
}

/// When to probe, and what the answers say (WebRTC's ProbeController and
/// ProbeBitrateEstimator, simplified).
#[derive(Default)]
struct Prober {
    next_id: u32,
    started: bool,
    pending: Option<Pending>,
    last: Option<Instant>,
    /// Since when we've sent less than the estimate allows.
    alr_since: Option<Instant>,
    /// The next rate to try after a good answer.
    further: Option<f64>,
    /// A large drop while application-limited: the level before it, and
    /// when.
    drop: Option<(f64, Instant)>,
}

pub struct SendSide {
    /// The call's transport-wide sequence extension id.
    id: u8,
    next_seq: u64,
    history: BTreeMap<u64, Sent>,
    /// The sequences in `history` no feedback has reported on yet (arrived
    /// or lost): a packet's loss counts at its first report only, and a
    /// report visits at most these, whatever it claims to cover.
    unreported: BTreeSet<u64>,
    estimator: Estimator,
    /// When this call's first feedback came.
    first_feedback: Option<Instant>,
    /// When the first packet went (feedback is expected after it).
    first_sent: Option<Instant>,
    /// What each of the call's video senders (camera, shared screen) would
    /// send now, kbit/s by its SSRC: they split the estimate between them.
    video_wants: BTreeMap<u32, u32>,
    prober: Prober,
}

/// A send side under our own offers' id (`twcc::EXTENSION_ID`).
impl Default for SendSide {
    fn default() -> Self {
        Self::new(super::twcc::EXTENSION_ID)
    }
}

impl SendSide {
    pub fn new(id: u8) -> Self {
        SendSide {
            id,
            next_seq: 1,
            history: BTreeMap::new(),
            unreported: BTreeSet::new(),
            estimator: Estimator::new(START_BPS),
            first_feedback: None,
            first_sent: None,
            video_wants: BTreeMap::new(),
            prober: Prober::default(),
        }
    }

    /// Video sender `ssrc` would send `kbps` (0: it stopped).
    pub fn want_video(&mut self, ssrc: u32, kbps: u32) {
        if kbps == 0 {
            self.video_wants.remove(&ssrc);
        } else {
            self.video_wants.insert(ssrc, kbps);
        }
    }

    /// What the call's video senders other than `ssrc` would send.
    pub fn other_video(&self, ssrc: u32) -> Vec<u32> {
        self.video_wants
            .iter()
            .filter(|(s, _)| **s != ssrc)
            .map(|(_, k)| *k)
            .collect()
    }

    /// The estimate as a sender goes by it: (bit/s, settled), or None when
    /// SETTLE has passed since the first packet without any feedback (a
    /// peer that agreed to transport-wide feedback but doesn't send it:
    /// the call has no estimate).
    pub fn estimate(&self, now: Instant) -> Option<(u64, bool)> {
        let silent = self.first_feedback.is_none()
            && self
                .first_sent
                .is_some_and(|t| now.saturating_duration_since(t) >= SETTLE);
        (!silent).then(|| (self.bps(), self.settled(now)))
    }

    /// This call's estimate (bit/s): the start rate until feedback comes.
    /// Read from the estimator, so a cut from feedback reporting only
    /// losses counts at once too.
    pub fn bps(&self) -> u64 {
        self.estimate_bps() as u64
    }

    /// Whether the estimate has had SETTLE of feedback to move from its
    /// start rate to what the uplink takes.
    pub fn settled(&self, now: Instant) -> bool {
        self.first_feedback
            .is_some_and(|t| now.saturating_duration_since(t) >= SETTLE)
    }

    /// Give an RTP packet (no extensions yet, as ours are built) its
    /// transport-wide sequence number and remember when it went.
    pub fn stamp(&mut self, rtp: &mut Vec<u8>, now: Instant) {
        self.stamp_as(rtp, now, None);
    }

    /// [`SendSide::stamp`] for a packet of probe cluster `cluster`.
    pub fn stamp_probe(&mut self, rtp: &mut Vec<u8>, now: Instant, cluster: u32) {
        if let Some(p) = self.prober.pending.as_mut()
            && p.cluster.id == cluster
        {
            p.sent += 1;
        }
        self.stamp_as(rtp, now, Some(cluster));
    }

    fn stamp_as(&mut self, rtp: &mut Vec<u8>, now: Instant, probe: Option<u32>) {
        self.first_sent.get_or_insert(now);
        let seq = self.next_seq;
        self.next_seq += 1;
        if add_extension(rtp, self.id, seq as u16) {
            self.history.insert(
                seq,
                Sent {
                    at: now,
                    size: rtp.len(),
                    probe,
                    acked: false,
                },
            );
            self.unreported.insert(seq);
        }
        while let Some((&first, s)) = self.history.iter().next() {
            if now.duration_since(s.at) > HISTORY {
                self.history.remove(&first);
                self.unreported.remove(&first);
            } else {
                break;
            }
        }
    }

    /// What we sent (media, not probes) over the last second, in bit/s.
    fn sent_bps(&self, now: Instant) -> f64 {
        let bytes: usize = self
            .history
            .values()
            .rev()
            .take_while(|s| now.saturating_duration_since(s.at) <= Duration::from_secs(1))
            .filter(|s| s.probe.is_none())
            .map(|s| s.size)
            .sum();
        bytes as f64 * 8.0
    }

    /// This call's estimate (bit/s), from the estimator.
    fn estimate_bps(&self) -> f64 {
        self.estimator
            .delay_bps
            .min(self.estimator.loss_bps)
            .clamp(MIN_BPS, MAX_BPS)
    }

    /// A probe to send now, if one is due: the first once anything has
    /// gone, a higher one after each good answer, and another every
    /// `ALR_EVERY` while we send under `ALR_RATIO` of the estimate. None
    /// while a cluster waits for its feedback.
    pub fn probe_due(&mut self, now: Instant) -> Option<ProbeCluster> {
        if self.history.is_empty() || !probing() {
            return None;
        }
        if let Some(p) = &self.prober.pending {
            if now.saturating_duration_since(p.started) < PROBE_WAIT {
                return None;
            }
            // No answer in time: given up.
            self.prober.pending = None;
        }
        if self.estimator.overusing {
            // Queues are growing: more traffic would only add to them, and
            // a higher probe planned before is dropped.
            self.prober.further = None;
            return None;
        }
        let estimate = self.estimate_bps();
        let limited = self.sent_bps(now) < ALR_RATIO * estimate;
        let alr_since = if limited {
            *self.prober.alr_since.get_or_insert(now)
        } else {
            self.prober.alr_since = None;
            now
        };
        let target = if !self.prober.started {
            self.prober.started = true;
            PROBE_FIRST * START_BPS
        } else if let Some(t) = self.prober.further.take() {
            t
        } else if let Some((level, _)) = self
            .prober
            .drop
            .take()
            .filter(|(_, at)| now.saturating_duration_since(*at) <= PROBE_DROP_WINDOW)
        {
            PROBE_AFTER_DROP * level
        } else if limited
            && now.saturating_duration_since(alr_since) >= ALR_HOLD
            && self
                .prober
                .last
                .is_none_or(|t| now.saturating_duration_since(t) >= ALR_EVERY)
        {
            2.0 * estimate
        } else {
            return None;
        };
        let target = target.min(MAX_BPS);
        if target <= estimate * 1.05 {
            return None;
        }
        let wire = (PROBE_PADDING + 12 + 8 + 16) as f64;
        let packets = ((target * PROBE_LENGTH.as_secs_f64() / 8.0 / wire).ceil() as usize)
            .max(PROBE_MIN_PACKETS);
        self.prober.next_id += 1;
        let cluster = ProbeCluster {
            id: self.prober.next_id,
            bps: target,
            packets,
        };
        self.prober.pending = Some(Pending {
            cluster,
            started: now,
            sent: 0,
            finished: false,
            got: BTreeMap::new(),
        });
        self.prober.last = Some(now);
        Some(cluster)
    }

    /// Probe `cluster` has gone out, as `sent` packets (fewer when the
    /// line's sender numbered media first): from now on its feedback can
    /// make a result. Too few to measure, it's forgotten and the same rate
    /// is tried at the next chance.
    pub fn probe_finished(&mut self, cluster: &ProbeCluster, sent: usize) {
        let Some(p) = self
            .prober
            .pending
            .as_mut()
            .filter(|p| p.cluster.id == cluster.id)
        else {
            return;
        };
        if sent < PROBE_MIN_PACKETS {
            self.prober.pending = None;
            self.prober.further = Some(cluster.bps);
            return;
        }
        p.sent = sent;
        p.finished = true;
    }

    /// The probe cluster's result once enough of its feedback is in: the
    /// lower of the rate it was sent at and the rate it arrived at, or, if
    /// it arrived well under its send rate (it met the link's limit), 95 %
    /// of the rate it arrived at.
    fn probe_result(&mut self) -> Option<(f64, bool)> {
        let p = self.prober.pending.as_ref()?;
        // Only once it has all gone, against what actually went (all of it
        // normally): feedback on its first packets alone says nothing of
        // the rest.
        if !p.finished
            || p.got.len() < PROBE_MIN_PACKETS
            || (p.got.len() as f64) < PROBE_MIN_RECEIVED * p.sent as f64
        {
            return None;
        }
        let p = self.prober.pending.take()?;
        let mut by_send: Vec<_> = p.got.values().copied().collect();
        by_send.sort_by_key(|g| g.0);
        let mut by_arrival = by_send.clone();
        by_arrival.sort_by_key(|g| g.1);
        let total: usize = by_send.iter().map(|g| g.2).sum();
        let send_s = by_send
            .last()?
            .0
            .duration_since(by_send.first()?.0)
            .as_secs_f64();
        let recv_s = (by_arrival.last()?.1 - by_arrival.first()?.1) as f64 / 1e6;
        if send_s <= 0.0 || recv_s <= 0.0 {
            return None;
        }
        let send_bps = (total - by_send.last()?.2) as f64 * 8.0 / send_s;
        let recv_bps = (total - by_arrival.first()?.2) as f64 * 8.0 / recv_s;
        let saturated = recv_bps < PROBE_SATURATED * send_bps;
        let result = if saturated {
            PROBE_UTILIZATION * recv_bps
        } else {
            send_bps.min(recv_bps)
        };
        if result >= PROBE_FURTHER * p.cluster.bps && p.cluster.bps < MAX_BPS {
            self.prober.further = Some((2.0 * result).min(MAX_BPS));
        }
        Some((result, saturated))
    }

    /// Feed a decrypted RTCP compound packet; returns the new estimate
    /// when it held transport-wide feedback.
    pub fn on_rtcp(&mut self, rtcp: &[u8], now: Instant) -> Option<f64> {
        let before = self.estimate_bps();
        let latest = self.next_seq.saturating_sub(1);
        // (No feedback covers more packets than the history holds, its
        // reports together: real feedback reports on what was sent a
        // moment ago.)
        let reports = feedback_reports(rtcp, self.history.len());
        // Each packet's loss counts at its first report only (a report
        // repeated, or one on a packet an earlier one called lost): only
        // the sequences not reported on yet are visited.
        let (mut got, mut want) = (0, 0);
        for report in &reports {
            let base = unwrap_seq(report.base, latest);
            let arrived: BTreeSet<u64> = report
                .arrived
                .iter()
                .flatten()
                .map(|a| base + u64::from(a.0.wrapping_sub(report.base)))
                .collect();
            let first: Vec<u64> = self
                .unreported
                .range(base..base + report.count as u64)
                .copied()
                .collect();
            for seq in first {
                #[cfg(test)]
                VISITED.with(|v| v.set(v.get() + 1));
                self.unreported.remove(&seq);
                want += 1;
                got += usize::from(arrived.contains(&seq));
            }
        }
        if reports.iter().any(|r| r.count > 0) {
            self.estimator.loss(got, want, now);
            // Feedback, even of losses only.
            self.first_feedback.get_or_insert(now);
            CURRENT.store(self.estimate_bps() as u64, Ordering::Relaxed);
        }
        let mut updated = None;
        for arrived in reports.into_iter().filter_map(|r| r.arrived) {
            let mut results = Vec::new();
            // Each packet's arrival counts once: a report repeated adds
            // nothing.
            for (seq16, arrival) in arrived {
                let seq = unwrap_seq(seq16, latest);
                if let Some(s) = self.history.get_mut(&seq)
                    && !s.acked
                {
                    s.acked = true;
                    results.push(PacketResult {
                        send: s.at,
                        size: s.size,
                        arrival_us: arrival,
                    });
                    if let (Some(id), Some(p)) = (s.probe, self.prober.pending.as_mut())
                        && p.cluster.id == id
                    {
                        p.got.insert(seq, (s.at, arrival, s.size));
                    }
                }
            }
            // A probe whose feedback is all in: a limit it met is the
            // link's, known before this feedback's own overuse cut.
            let probe = self.probe_result();
            if let Some((bps, true)) = probe {
                self.estimator.link = Some((bps, now));
            }
            if !results.is_empty() {
                updated = Some(self.estimator.update(&results, now));
            }
            if let Some((bps, _)) = probe {
                if self.estimator.overusing {
                    // Its feedback (this one included) says the queues are
                    // growing: its rate doesn't count, and nothing higher is
                    // tried.
                    self.prober.further = None;
                    tracing::debug!(
                        kbps = (bps / 1000.0) as u64,
                        "bandwidth probe result ignored: overusing"
                    );
                    continue;
                }
                self.estimator.probe(bps);
                tracing::debug!(
                    kbps = (bps / 1000.0) as u64,
                    estimate_kbps = (self.estimate_bps() / 1000.0) as u64,
                    "bandwidth probe result"
                );
                updated = Some(self.estimate_bps());
            }
        }
        if let Some(b) = updated {
            self.first_feedback.get_or_insert(now);
            self.note_drop(before, b, now);
            CURRENT.store(b as u64, Ordering::Relaxed);
        }
        updated
    }

    /// The estimate went from `before` to `after`: a large drop while we
    /// sent under what `before` allowed is probed again (`probe_due`).
    fn note_drop(&mut self, before: f64, after: f64, now: Instant) {
        if after < PROBE_DROP * before && self.sent_bps(now) < ALR_RATIO * before {
            self.prober.drop = Some((before, now));
        }
    }
}

/// The 64-bit sequence for a 16-bit one, nearest the latest we sent.
fn unwrap_seq(seq: u16, latest: u64) -> u64 {
    let base = latest & !0xffff;
    let candidates = [base.wrapping_sub(0x10000), base, base + 0x10000];
    candidates
        .into_iter()
        .map(|b| b | u64::from(seq))
        .min_by_key(|c| c.abs_diff(latest))
        .unwrap_or(u64::from(seq))
}

/// Append a one-byte header extension (the call's `id`, two bytes) to a
/// packet without extensions. False when the packet already has some.
pub fn add_extension(rtp: &mut Vec<u8>, id: u8, seq: u16) -> bool {
    if rtp.len() < 12 || rtp[0] & 0x10 != 0 {
        return false;
    }
    let cc = usize::from(rtp[0] & 0x0f);
    let at = 12 + 4 * cc;
    if rtp.len() < at {
        return false;
    }
    rtp[0] |= 0x10;
    let ext = [
        0xBE,
        0xDE,
        0x00,
        0x01,
        (id << 4) | 1,
        (seq >> 8) as u8,
        seq as u8,
        0x00,
    ];
    rtp.splice(at..at, ext);
    true
}

/// One transport-wide feedback: the `count` packets from `base` it
/// reports on, and of those the ones it says arrived (sequence, arrival in
/// µs on the receiver's clock); None when its statuses can't be read (all
/// its packets count as lost).
pub struct Report {
    pub base: u16,
    pub count: usize,
    pub arrived: Option<Vec<(u16, i64)>>,
}

/// Each transport-wide feedback in a compound packet: (sequence, arrival
/// in µs on the receiver's clock) for every packet it says arrived.
pub fn feedback_packets(rtcp: &[u8]) -> Vec<Vec<(u16, i64)>> {
    feedback_reports(rtcp, usize::from(u16::MAX))
        .into_iter()
        .filter_map(|r| r.arrived)
        .collect()
}

/// Each transport-wide feedback in a compound packet ([`Report`]), on at
/// most `max` packets in all: one claiming more than is left of that is
/// left out unread (its statuses would cost a step each).
pub fn feedback_reports(rtcp: &[u8], max: usize) -> Vec<Report> {
    let mut out = Vec::new();
    let mut left = max;
    let mut at = 0;
    while at + 4 <= rtcp.len() {
        let fmt = rtcp[at] & 0x1f;
        let pt = rtcp[at + 1];
        let len = (usize::from(u16::from_be_bytes([rtcp[at + 2], rtcp[at + 3]])) + 1) * 4;
        if at + len > rtcp.len() {
            break;
        }
        if pt == 205 && fmt == 15 && len >= 20 {
            let p = &rtcp[at..at + len];
            let count = usize::from(u16::from_be_bytes([p[14], p[15]]));
            if count <= left {
                left -= count;
                out.push(Report {
                    base: u16::from_be_bytes([p[12], p[13]]),
                    count,
                    arrived: parse_feedback(p),
                });
            }
        }
        at += len;
    }
    out
}

fn parse_feedback(p: &[u8]) -> Option<Vec<(u16, i64)>> {
    if p.len() < 20 {
        return None;
    }
    let base = u16::from_be_bytes([p[12], p[13]]);
    let count = usize::from(u16::from_be_bytes([p[14], p[15]]));
    // 24-bit signed reference time in 64 ms units.
    let raw = (u32::from(p[16]) << 16) | (u32::from(p[17]) << 8) | u32::from(p[18]);
    let reference = if raw & 0x80_0000 != 0 {
        raw as i64 - 0x100_0000
    } else {
        raw as i64
    };
    let mut at = 20;
    let mut symbols = Vec::with_capacity(count);
    while symbols.len() < count {
        let chunk = u16::from_be_bytes([*p.get(at)?, *p.get(at + 1)?]);
        at += 2;
        if chunk & 0x8000 == 0 {
            let symbol = ((chunk >> 13) & 0x3) as u8;
            let run = usize::from(chunk & 0x1fff);
            for _ in 0..run.min(count - symbols.len()) {
                symbols.push(symbol);
            }
        } else if chunk & 0x4000 == 0 {
            for i in 0..14 {
                if symbols.len() == count {
                    break;
                }
                symbols.push(((chunk >> (13 - i)) & 1) as u8);
            }
        } else {
            for i in 0..7 {
                if symbols.len() == count {
                    break;
                }
                symbols.push(((chunk >> (12 - 2 * i)) & 3) as u8);
            }
        }
    }
    #[cfg(test)]
    PARSED.with(|n| n.set(n.get() + symbols.len()));
    let mut time = reference * 64_000;
    let mut out = Vec::new();
    for (i, s) in symbols.iter().enumerate() {
        let seq = base.wrapping_add(i as u16);
        match s {
            1 => {
                time += i64::from(*p.get(at)?) * 250;
                at += 1;
                out.push((seq, time));
            }
            2 => {
                time += i64::from(i16::from_be_bytes([*p.get(at)?, *p.get(at + 1)?])) * 250;
                at += 2;
                out.push((seq, time));
            }
            _ => {}
        }
    }
    // Lost packets are the ones missing from `out` among `count`.
    Some(out)
}

struct PacketResult {
    send: Instant,
    size: usize,
    arrival_us: i64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Usage {
    Normal,
    Over,
    Under,
}

struct Estimator {
    delay_bps: f64,
    loss_bps: f64,
    // Trendline state.
    last_group: Option<(Instant, i64)>,
    group: Option<(Instant, Instant, i64)>,
    accumulated: f64,
    smoothed: f64,
    first_arrival: Option<i64>,
    window: VecDeque<(f64, f64)>,
    threshold: f64,
    last_threshold_update: Option<i64>,
    overuse_since: Option<i64>,
    usage: Usage,
    /// The detector reads overuse now (the trend over its threshold), kept
    /// after the one cut an overuse episode makes (`usage` goes back to
    /// Normal then): no probe goes out, and none counts, while it holds
    /// (WebRTC's DelayBasedBwe takes a probe's result only when not
    /// overusing).
    overusing: bool,
    // Throughput of what arrived, for the decrease step: (arrival, size,
    // when it was sent).
    acked: VecDeque<(i64, usize, Instant)>,
    /// What the link carried when a probe last met its limit (arrived
    /// well under its send rate), and when: while we send far less than
    /// that, an overuse cut starts from it rather than from what we send,
    /// so a probe's own queue doesn't take the estimate (and the video
    /// target) down to our application-limited rate (TASK-0845's
    /// 600 -> 52-84 kbit/s dips after a probe under a cap).
    link: Option<(f64, Instant)>,
    last_increase: Option<Instant>,
    last_loss_update: Option<Instant>,
    lost_window: (usize, usize),
}

impl Estimator {
    fn new(start: f64) -> Self {
        Estimator {
            delay_bps: start,
            // No cap from loss until reports say otherwise.
            loss_bps: MAX_BPS,
            last_group: None,
            group: None,
            accumulated: 0.0,
            smoothed: 0.0,
            first_arrival: None,
            window: VecDeque::new(),
            threshold: 12.5,
            last_threshold_update: None,
            overuse_since: None,
            usage: Usage::Normal,
            overusing: false,
            acked: VecDeque::new(),
            link: None,
            last_increase: None,
            last_loss_update: None,
            lost_window: (0, 0),
        }
    }

    fn acked_bps(&self) -> f64 {
        let (Some(first), Some(last)) = (self.acked.front(), self.acked.back()) else {
            return 0.0;
        };
        let span = (last.0 - first.0) as f64 / 1e6;
        if span < 0.2 {
            return 0.0;
        }
        let bytes: usize = self.acked.iter().map(|a| a.1).sum();
        bytes as f64 * 8.0 / span
    }

    /// The rate the packets of `acked_bps` were sent at (their send times'
    /// span), 0 under 0.2 s.
    fn sent_bps(&self) -> f64 {
        let (Some(first), Some(last)) = (
            self.acked.iter().map(|a| a.2).min(),
            self.acked.iter().map(|a| a.2).max(),
        ) else {
            return 0.0;
        };
        let span = last.duration_since(first).as_secs_f64();
        if span < 0.2 {
            return 0.0;
        }
        let bytes: usize = self.acked.iter().map(|a| a.1).sum();
        bytes as f64 * 8.0 / span
    }

    fn update(&mut self, results: &[PacketResult], now: Instant) -> f64 {
        let mut sorted: Vec<&PacketResult> = results.iter().collect();
        sorted.sort_by_key(|r| r.send);
        for r in &sorted {
            self.acked.push_back((r.arrival_us, r.size, r.send));
            self.packet(r.send, r.arrival_us);
        }
        while let (Some(f), Some(l)) = (self.acked.front(), self.acked.back()) {
            if l.0 - f.0 > 1_000_000 {
                self.acked.pop_front();
            } else {
                break;
            }
        }
        // By our own clock too (the arrivals are the peer's): nothing sent
        // longer ago than the send history is kept.
        self.acked
            .retain(|a| now.saturating_duration_since(a.2) <= HISTORY);
        self.rate_control(now);
        self.delay_bps.min(self.loss_bps).clamp(MIN_BPS, MAX_BPS)
    }

    /// Loss from a feedback window: (received, expected).
    fn loss(&mut self, received: usize, expected: usize, now: Instant) {
        self.lost_window.0 += received;
        self.lost_window.1 += expected;
        if self
            .last_loss_update
            .is_some_and(|t| now.duration_since(t) < Duration::from_secs(1))
            || self.lost_window.1 < 20
        {
            return;
        }
        let (got, want) = std::mem::take(&mut self.lost_window);
        let loss = 1.0 - got as f64 / want as f64;
        self.last_loss_update = Some(now);
        let estimate = self.loss_bps.min(self.delay_bps);
        if loss > 0.10 {
            self.loss_bps = (estimate * (1.0 - 0.5 * loss)).max(MIN_BPS);
        } else if loss < 0.02 {
            self.loss_bps = (self.loss_bps * 1.05).min(MAX_BPS);
        }
    }

    fn packet(&mut self, send: Instant, arrival: i64) {
        match self.group {
            Some((first, _, _)) if send.duration_since(first) <= BURST => {
                self.group = Some((
                    first,
                    send,
                    arrival.max(self.group.map_or(arrival, |g| g.2)),
                ));
            }
            _ => {
                if let Some((_, last_send, last_arrival)) = self.group.take() {
                    if let Some((prev_send, prev_arrival)) = self.last_group {
                        let send_delta = last_send.duration_since(prev_send).as_secs_f64() * 1000.0;
                        let arrival_delta = (last_arrival - prev_arrival) as f64 / 1000.0;
                        self.trend(arrival_delta - send_delta, last_arrival);
                    }
                    self.last_group = Some((last_send, last_arrival));
                }
                self.group = Some((send, send, arrival));
            }
        }
    }

    fn trend(&mut self, delta_ms: f64, arrival: i64) {
        let first = *self.first_arrival.get_or_insert(arrival);
        self.accumulated += delta_ms;
        self.smoothed = SMOOTHING * self.smoothed + (1.0 - SMOOTHING) * self.accumulated;
        self.window
            .push_back(((arrival - first) as f64 / 1000.0, self.smoothed));
        if self.window.len() > WINDOW {
            self.window.pop_front();
        }
        if self.window.len() < WINDOW {
            return;
        }
        let n = self.window.len() as f64;
        let (mx, my) = self
            .window
            .iter()
            .fold((0.0, 0.0), |(a, b), (x, y)| (a + x, b + y));
        let (mx, my) = (mx / n, my / n);
        let (num, den) = self.window.iter().fold((0.0, 0.0), |(a, b), (x, y)| {
            (a + (x - mx) * (y - my), b + (x - mx) * (x - mx))
        });
        let slope = if den > 0.0 { num / den } else { 0.0 };
        let modified = slope * n.min(60.0) * TREND_GAIN;
        // Adaptive threshold (GCC: k_up 0.0087, k_down 0.039, ms).
        let now_ms = arrival / 1000;
        let dt = self
            .last_threshold_update
            .map_or(0, |t| (now_ms - t).min(100)) as f64;
        self.last_threshold_update = Some(now_ms);
        if modified.abs() < self.threshold + 15.0 {
            let k = if modified.abs() < self.threshold {
                0.039
            } else {
                0.0087
            };
            self.threshold =
                (self.threshold + k * (modified.abs() - self.threshold) * dt).clamp(6.0, 600.0);
        }
        self.overusing = modified > self.threshold;
        self.usage = if modified > self.threshold {
            let since = *self.overuse_since.get_or_insert(now_ms);
            if now_ms - since >= 10 {
                Usage::Over
            } else {
                self.usage
            }
        } else if modified < -self.threshold {
            self.overuse_since = None;
            Usage::Under
        } else {
            self.overuse_since = None;
            Usage::Normal
        };
    }

    /// A probe found the network takes `bps`: the delay-based estimate
    /// goes up to it at once (a loss-based cut still holds).
    fn probe(&mut self, bps: f64) {
        if bps > self.delay_bps {
            self.delay_bps = bps.min(MAX_BPS);
        }
    }

    fn rate_control(&mut self, now: Instant) {
        let dt = self
            .last_increase
            .map_or(0.0, |t| now.duration_since(t).as_secs_f64().min(1.0));
        self.last_increase = Some(now);
        match self.usage {
            Usage::Over => {
                // From what arrived (the acknowledged rate), as WebRTC's
                // AIMD does.
                let acked = self.acked_bps();
                let mut base = if acked > 0.0 { acked } else { self.delay_bps };
                // Application-limited (we send under half the link's last
                // measured limit, and what we send gets through): a queue
                // is a probe's, not a narrower link, so the cut starts from
                // that limit (never above the estimate, nor below what
                // arrived). Sending at the estimate, or losing ground to a
                // narrower link, it starts from what arrived.
                let sent = self.sent_bps();
                if let Some((link, at)) = self.link
                    && now.duration_since(at) < LINK_KEPT
                    && link > base
                    && sent > 0.0
                    && sent < 0.5 * link
                    && acked >= 0.8 * sent
                {
                    base = link.min(self.delay_bps).max(base);
                }
                self.delay_bps = (0.85 * base).max(MIN_BPS);
                // One cut per overuse episode.
                self.usage = Usage::Normal;
                self.overuse_since = None;
            }
            Usage::Normal => {
                // Don't run far ahead of what actually gets through.
                let acked = self.acked_bps();
                let cap = if acked > 0.0 {
                    1.5 * acked + 10_000.0
                } else {
                    MAX_BPS
                };
                self.delay_bps = (self.delay_bps * 1.08f64.powf(dt))
                    .min(cap.max(self.delay_bps))
                    .min(MAX_BPS);
            }
            Usage::Under => {}
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Statuses read and sequences visited for loss (this thread's): the
    /// work a feedback costs, counted rather than timed.
    static PARSED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static VISITED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn each_video_sender_sees_the_others_wants() {
        let mut s = SendSide::default();
        assert!(s.other_video(1).is_empty());
        s.want_video(1, 2500);
        s.want_video(2, 1500);
        assert_eq!(s.other_video(1), vec![1500]);
        assert_eq!(s.other_video(2), vec![2500]);
        // A sender that stops leaves the budget to the rest.
        s.want_video(2, 0);
        assert!(s.other_video(1).is_empty());
    }

    #[test]
    fn extension_is_added_as_teams_reads_it() {
        let mut p = vec![0x80, 111, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3, 0xAA, 0xBB];
        assert!(add_extension(&mut p, 5, 0x1234));
        assert_eq!(super::super::twcc::sequence_number(&p, 5), Some(0x1234));
        assert_eq!(super::super::twcc::sequence_number(&p, 3), None);
        assert_eq!(&p[p.len() - 2..], &[0xAA, 0xBB]);
        assert!(!add_extension(&mut p, 5, 1), "only once");
    }

    /// A feedback packet: base 100, 4 packets (received, received,
    /// lost, received large), reference time 1 (64 ms).
    fn sample() -> Vec<u8> {
        let mut p = vec![0x8f, 205, 0, 0, 0, 0, 0, 1, 0, 0, 0, 2];
        p.extend_from_slice(&100u16.to_be_bytes());
        p.extend_from_slice(&4u16.to_be_bytes());
        p.extend_from_slice(&[0, 0, 1, 7]);
        // Status vector, 2-bit symbols: 1, 1, 0, 2, then padding.
        let chunk: u16 = 0xC000 | (1 << 12) | (1 << 10) | (2 << 6);
        p.extend_from_slice(&chunk.to_be_bytes());
        p.extend_from_slice(&[4, 8]); // 1 ms, 2 ms
        p.extend_from_slice(&(-4i16).to_be_bytes()); // -1 ms
        while !p.len().is_multiple_of(4) {
            p.push(0);
        }
        let words = (p.len() / 4 - 1) as u16;
        p[2..4].copy_from_slice(&words.to_be_bytes());
        p
    }

    #[test]
    fn feedback_is_read() {
        let fb = feedback_packets(&sample());
        assert_eq!(fb, vec![vec![(100, 65_000), (101, 67_000), (103, 66_000)]]);
        let r = feedback_reports(&sample(), 4);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].base, r[0].count), (100, 4));
        assert_eq!(r[0].arrived.as_ref().map(Vec::len), Some(3));
        assert!(feedback_reports(&sample(), 3).is_empty(), "more than sent");
    }

    #[test]
    fn sequence_unwraps_near_the_latest() {
        assert_eq!(unwrap_seq(65535, 65537), 65535);
        assert_eq!(unwrap_seq(1, 65537), 65537);
        assert_eq!(unwrap_seq(10, 5), 10);
    }

    #[test]
    fn steady_delivery_grows_and_queueing_cuts() {
        let mut e = Estimator::new(START_BPS);
        let t0 = Instant::now();
        let mut arrival = 0i64;
        // 2 s of 1200-byte packets every 10 ms arriving evenly: grows.
        for i in 0..200 {
            let send = t0 + Duration::from_millis(i * 10);
            arrival += 10_000;
            e.update(
                &[PacketResult {
                    send,
                    size: 1200,
                    arrival_us: arrival,
                }],
                send,
            );
        }
        let grown = e.delay_bps.min(e.loss_bps);
        assert!(grown > START_BPS, "{grown}");
        // Then each packet arrives 3 ms later than the last: queues build.
        for i in 200..400 {
            let send = t0 + Duration::from_millis(i * 10);
            arrival += 13_000;
            e.update(
                &[PacketResult {
                    send,
                    size: 1200,
                    arrival_us: arrival,
                }],
                send,
            );
        }
        assert!(e.delay_bps < grown, "{} < {grown}", e.delay_bps);
    }

    /// An application-limited sender (100 kbit/s) whose queues build (a
    /// probe's own queue, live), its estimate at `estimate`: the first cut.
    fn app_limited_cut(link: Option<f64>, estimate: f64) -> f64 {
        let mut e = Estimator::new(START_BPS);
        let t0 = Instant::now();
        let mut arrival = 0i64;
        let mut feed = |e: &mut Estimator, i: u64, gap: i64| {
            let send = t0 + Duration::from_millis(i * 10);
            arrival += gap;
            e.update(
                &[PacketResult {
                    send,
                    size: 125,
                    arrival_us: arrival,
                }],
                send,
            );
        };
        for i in 0..200 {
            feed(&mut e, i, 10_000);
        }
        e.delay_bps = estimate;
        if let Some(l) = link {
            e.link = Some((l, t0 + Duration::from_millis(1990)));
        }
        for i in 200..400 {
            let before = e.delay_bps;
            feed(&mut e, i, 13_000);
            // (A cut from what we send can lift an estimate below it.)
            if (e.delay_bps - before).abs() > 0.05 * before {
                return e.delay_bps;
            }
        }
        panic!("no overuse cut");
    }

    /// With a recent probe that met the link's limit, the cut starts from
    /// that limit; with none, from what we send (as before).
    #[test]
    fn an_application_limited_cut_starts_from_the_links_measured_limit() {
        let with = app_limited_cut(Some(1_187_000.0), 2_800_000.0);
        assert!((400_000.0..2_800_000.0).contains(&with), "{with}");
        let without = app_limited_cut(None, 2_800_000.0);
        assert!(without < 200_000.0, "{without}");
    }

    /// Once cuts have brought the estimate under what we send, the link's
    /// limit never makes a cut deeper than one from what we send.
    #[test]
    fn a_cut_from_the_links_limit_never_starts_below_what_we_send() {
        let with = app_limited_cut(Some(1_187_000.0), 60_000.0);
        let without = app_limited_cut(None, 60_000.0);
        assert!(with >= 0.99 * without, "{with} < {without}");
    }

    /// Sending at the estimate (1.9 Mbit/s) on a 2 Mbit/s link that
    /// narrows to 500 kbit/s at 5 s, a probe having measured 2 Mbit/s just
    /// before (`link`): seconds from the drop until the estimate is under
    /// 500 kbit/s. Packets of 1200 bytes go out at the estimate, queue at the
    /// link, and are reported as they arrive.
    fn seconds_to_follow_a_narrowing_link(link: Option<f64>) -> f64 {
        let mut e = Estimator::new(START_BPS);
        let t0 = Instant::now();
        let (mut send_us, mut last_arrival) = (0.0f64, 0.0f64);
        let drop_us = 5_000_000.0;
        while send_us < 20_000_000.0 {
            if (1_000_000.0..1_010_000.0).contains(&send_us) {
                // (Probes found the link: the estimate stands near it.)
                e.delay_bps = 1_900_000.0;
            }
            if link.is_some() && e.link.is_none() && send_us >= drop_us - 100_000.0 {
                e.link = link.map(|l| (l, t0 + Duration::from_micros(send_us as u64)));
            }
            let capacity = if send_us < drop_us {
                2_000_000.0
            } else {
                500_000.0
            };
            let bits = 1200.0 * 8.0;
            let arrival = send_us.max(last_arrival) + bits / capacity * 1e6;
            last_arrival = arrival;
            e.update(
                &[PacketResult {
                    send: t0 + Duration::from_micros(send_us as u64),
                    size: 1200,
                    arrival_us: arrival as i64,
                }],
                t0 + Duration::from_micros(arrival as u64),
            );
            if send_us > drop_us && e.delay_bps < 500_000.0 {
                return (send_us - drop_us) / 1e6;
            }
            send_us += bits / e.delay_bps.clamp(MIN_BPS, MAX_BPS) * 1e6;
        }
        panic!("still over the narrowed link 15 s on");
    }

    /// A narrower link is followed as fast as main follows it (main's cut:
    /// the one without a link limit), the probe's measure notwithstanding.
    #[test]
    fn a_narrowing_link_is_followed_as_fast_as_before() {
        let main = seconds_to_follow_a_narrowing_link(None);
        let with = seconds_to_follow_a_narrowing_link(Some(2_000_000.0));
        eprintln!("under 500 kbit/s after the drop: {with:.2} s (main {main:.2} s)");
        assert!(with <= main + 0.01, "{with} s against main's {main} s");
        assert!(main < 10.0, "main {main} s");
    }

    #[test]
    fn heavy_loss_cuts() {
        let mut e = Estimator::new(1_000_000.0);
        let t0 = Instant::now();
        e.loss(70, 100, t0);
        e.loss(70, 100, t0 + Duration::from_secs(2));
        assert!(e.loss_bps < 1_000_000.0);
    }
}

#[cfg(test)]
#[path = "send_bwe_more_tests.rs"]
mod more_tests;

#[cfg(test)]
#[path = "send_bwe_probe_tests.rs"]
mod probe_tests;
