// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Retransmission of lost video packets (TASK-0921), as Teams and WebRTC
//! repair a lost packet: the receiver names it in a generic NACK (RFC 4585
//! 6.2.1), and the sender sends it again from a history of what it sent,
//! on the line's RTX stream (RFC 4588: its own SSRC, numbering and payload
//! type, the original sequence number first in the payload). Without it a
//! receiver that loses one packet can only ask for a keyframe.
//!
//! A line's [`Resender`] keeps about a second of its packets once RTX is
//! negotiated for it. The RTCP reader hands it the NACKs naming its SSRC;
//! the line's forwarder takes the retransmissions and sends them ahead of
//! new media. Retransmission is held to a quarter of what the line sent
//! over the last second, so a burst of loss can't double the bitrate.
//!
//! `OST_VIDEO_RTX=0` neither offers nor answers RTX (for live comparisons).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// How long a sent packet is kept for a NACK.
pub const HISTORY_AGE: Duration = Duration::from_secs(1);
/// At most this many packets are kept (about 5 Mbit/s for a second).
pub const HISTORY_PACKETS: usize = 600;
/// Retransmission may use this share of what the line sent over the last
/// second (1 / 4).
pub const BUDGET_DIVISOR: usize = 4;
/// A packet resent goes again for a NACK only after this long without a
/// known round-trip time (one is on its way).
pub const RESEND_GAP: Duration = Duration::from_millis(30);
/// NACKed sequence numbers waiting for a forwarder, at most.
const MAX_ASKED: usize = 512;

/// Whether RTX is offered and answered (`OST_VIDEO_RTX=0` turns it off).
pub fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("OST_VIDEO_RTX").is_none_or(|v| v != "0"))
}

/// The SSRC of the RTX stream for media SSRC `media`: the next one.
pub fn rtx_ssrc(media: u32) -> u32 {
    if media == u32::MAX {
        media - 1
    } else {
        media + 1
    }
}

/// The sequence numbers a compound RTCP packet's generic NACKs (RTPFB,
/// FMT 1) ask of media SSRC `ours`: each FCI's packet ID and those its
/// bitmask of following lost packets names.
pub fn nacked(rtcp: &[u8], ours: u32) -> Vec<u16> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 4 <= rtcp.len() {
        let (fmt, pt) = (rtcp[i] & 0x1f, rtcp[i + 1]);
        let len = (u16::from_be_bytes([rtcp[i + 2], rtcp[i + 3]]) as usize + 1) * 4;
        if i + len > rtcp.len() {
            break;
        }
        if pt == 205 && fmt == 1 && len >= 12 {
            let media = u32::from_be_bytes([rtcp[i + 8], rtcp[i + 9], rtcp[i + 10], rtcp[i + 11]]);
            let mut j = i + 12;
            while media == ours && j + 4 <= i + len {
                let pid = u16::from_be_bytes([rtcp[j], rtcp[j + 1]]);
                let blp = u16::from_be_bytes([rtcp[j + 2], rtcp[j + 3]]);
                out.push(pid);
                out.extend(
                    (0..16)
                        .filter(|b| blp & (1 << b) != 0)
                        .map(|b| pid.wrapping_add(b + 1)),
                );
                j += 4;
            }
        }
        i += len;
    }
    out
}

/// A generic NACK from `sender` for media SSRC `media` naming `lost` (one
/// FCI each, as a test peer or a receiver of ours would send them).
pub fn nack(sender: u32, media: u32, lost: &[u16]) -> Vec<u8> {
    let mut p = vec![0x81, 205];
    p.extend_from_slice(&(2 + lost.len() as u16).to_be_bytes());
    p.extend_from_slice(&sender.to_be_bytes());
    p.extend_from_slice(&media.to_be_bytes());
    for seq in lost {
        p.extend_from_slice(&seq.to_be_bytes());
        p.extend_from_slice(&[0, 0]);
    }
    p
}

/// `original` as an RTX packet (RFC 4588 4): its header with payload type
/// `pt`, sequence number `seq` and SSRC `ssrc` (marker, timestamp, CSRCs
/// and extensions kept), then the original sequence number and payload,
/// without padding.
pub fn rtx_packet(original: &[u8], pt: u8, ssrc: u32, seq: u16) -> Option<Vec<u8>> {
    let header = super::rtp::full_header_len(original)?;
    let mut end = original.len();
    if original[0] & 0x20 != 0 {
        let pad = *original.last()? as usize;
        if pad == 0 || header + pad > end {
            return None;
        }
        end -= pad;
    }
    let mut p = Vec::with_capacity(end + 2);
    p.extend_from_slice(&original[..header]);
    p[0] &= !0x20;
    p[1] = (original[1] & 0x80) | (pt & 0x7f);
    p[2..4].copy_from_slice(&seq.to_be_bytes());
    p[8..12].copy_from_slice(&ssrc.to_be_bytes());
    p.extend_from_slice(&original[2..4]);
    p.extend_from_slice(&original[header..end]);
    Some(p)
}

/// What a line's retransmission did (for the log).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// Packets NACKs asked for.
    pub asked: u64,
    /// Packets sent again, and their bytes.
    pub resent: u64,
    pub resent_bytes: u64,
    /// Asked for but no longer kept (too old), or never sent.
    pub missing: u64,
    /// Kept, but held back by the budget.
    pub held: u64,
}

struct Kept {
    seq: u16,
    at: Instant,
    packet: Vec<u8>,
    resent: Option<Instant>,
}

#[derive(Default)]
struct State {
    /// The negotiated RTX payload type for each media payload type it
    /// repeats (apt); none: nothing is kept or resent.
    pts: Vec<(u8, u8)>,
    kept: VecDeque<Kept>,
    /// What was resent over the last second: when, and its bytes.
    resent: VecDeque<(Instant, usize)>,
    asked: Vec<u16>,
    next_seq: u16,
    counts: Counts,
}

impl State {
    fn prune(&mut self, now: Instant) {
        while self.kept.len() > HISTORY_PACKETS
            || self
                .kept
                .front()
                .is_some_and(|k| now.saturating_duration_since(k.at) > HISTORY_AGE)
        {
            self.kept.pop_front();
        }
        while self
            .resent
            .front()
            .is_some_and(|r| now.saturating_duration_since(r.0) > HISTORY_AGE)
        {
            self.resent.pop_front();
        }
    }
}

/// The kept packet numbered `seq`. Packets are kept in the order sent, so
/// their numbers go up from the first one's (wrapping): a binary search
/// finds one, a few steps for each number a NACK names (searching all of
/// the history for each of 512 numbers never sent was 300,000 steps a
/// NACK).
fn find(kept: &mut VecDeque<Kept>, seq: u16) -> Option<&mut Kept> {
    let first = kept.front()?.seq;
    let i = kept
        .binary_search_by_key(&seq.wrapping_sub(first), |k| k.seq.wrapping_sub(first))
        .ok()?;
    kept.get_mut(i)
}

/// One video line's retransmission: shared by its senders in turn (it
/// outlives each, as the line's numbering does) and the RTCP reader.
pub struct Resender {
    ssrc: u32,
    state: Mutex<State>,
    wake: tokio::sync::Notify,
}

impl Resender {
    /// For the line whose media SSRC is `media`.
    pub fn new(media: u32) -> Arc<Self> {
        Arc::new(Self {
            ssrc: rtx_ssrc(media),
            state: Mutex::new(State {
                next_seq: (media >> 9) as u16,
                ..State::default()
            }),
            wake: tokio::sync::Notify::new(),
        })
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The RTX stream's SSRC.
    pub fn ssrc(&self) -> u32 {
        self.ssrc
    }

    /// What's negotiated for the line's payload type `apt`: RTX payload
    /// type `rtx`, or none (nothing is kept or resent then).
    pub fn set_payload_type(&self, apt: u8, rtx: Option<u8>) {
        let mut s = self.state();
        s.pts = rtx.map(|r| vec![(apt, r)]).unwrap_or_default();
        if s.pts.is_empty() {
            s.kept.clear();
            s.asked.clear();
        }
    }

    /// The RTX payload type for media payload type `apt`, if negotiated.
    pub fn payload_type(&self, apt: u8) -> Option<u8> {
        self.state().pts.iter().find(|p| p.0 == apt).map(|p| p.1)
    }

    /// A padding-only packet on the RTX stream (`pad` bytes), for a
    /// bandwidth probe on a line that resends media payload type `apt`:
    /// numbered on the RTX stream, so the media numbering has no packets
    /// that are never kept. A receiver asks again for media numbers it
    /// misses, and a media processor counts padding among them: probes
    /// numbered as media were asked for hundreds of times a second and
    /// could never be resent (cb860 K4, 2026-12-22). WebRTC pads on RTX
    /// whenever it is negotiated. None without RTX for `apt`.
    #[cfg(feature = "video")]
    pub fn padding(&self, apt: u8, timestamp: u32, pad: usize) -> Option<Vec<u8>> {
        let mut s = self.state();
        let pt = s.pts.iter().find(|p| p.0 == apt)?.1;
        let seq = s.next_seq;
        s.next_seq = seq.wrapping_add(1);
        Some(super::webrtc_video::padding_packet(
            pt, seq, timestamp, self.ssrc, pad,
        ))
    }

    /// Keep a packet the line sent (as built: before its transport-wide
    /// sequence number goes on).
    pub fn record(&self, packet: &[u8], now: Instant) {
        let mut s = self.state();
        if s.pts.is_empty() || packet.len() < 12 {
            return;
        }
        s.kept.push_back(Kept {
            seq: u16::from_be_bytes([packet[2], packet[3]]),
            at: now,
            packet: packet.to_vec(),
            resent: None,
        });
        s.prune(now);
    }

    /// A NACK asked for `seqs`: the forwarder is woken to resend them.
    pub fn ask(&self, seqs: &[u16]) {
        {
            let mut s = self.state();
            if s.pts.is_empty() {
                return;
            }
            let room = MAX_ASKED.saturating_sub(s.asked.len());
            s.asked.extend(seqs.iter().take(room));
        }
        self.wake.notify_one();
    }

    /// Wait for a NACK.
    pub async fn asked(&self) {
        self.wake.notified().await
    }

    /// The RTX packets for what NACKs asked since the last call, at `now`:
    /// each kept packet at most once per `gap` (the round-trip time: a
    /// copy is on its way), within the budget.
    pub fn take(&self, now: Instant, gap: Duration) -> Vec<Vec<u8>> {
        let mut guard = self.state();
        let s = &mut *guard;
        let asked = std::mem::take(&mut s.asked);
        s.prune(now);
        let budget = s.kept.iter().map(|k| k.packet.len()).sum::<usize>() / BUDGET_DIVISOR;
        let mut spent: usize = s.resent.iter().map(|r| r.1).sum();
        let mut out = Vec::new();
        for seq in asked {
            s.counts.asked += 1;
            let Some(k) = find(&mut s.kept, seq) else {
                s.counts.missing += 1;
                continue;
            };
            let apt = k.packet[1] & 0x7f;
            let Some(pt) = s.pts.iter().find(|p| p.0 == apt).map(|p| p.1) else {
                s.counts.missing += 1;
                continue;
            };
            if k.resent
                .is_some_and(|t| now.saturating_duration_since(t) < gap)
            {
                continue;
            }
            if spent + k.packet.len() > budget {
                s.counts.held += 1;
                continue;
            }
            let Some(p) = rtx_packet(&k.packet, pt, self.ssrc, s.next_seq) else {
                continue;
            };
            s.next_seq = s.next_seq.wrapping_add(1);
            k.resent = Some(now);
            spent += k.packet.len();
            s.resent.push_back((now, k.packet.len()));
            s.counts.resent += 1;
            s.counts.resent_bytes += p.len() as u64;
            out.push(p);
        }
        out
    }

    pub fn counts(&self) -> Counts {
        self.state().counts
    }
}

#[cfg(test)]
#[path = "rtx_tests.rs"]
mod tests;
