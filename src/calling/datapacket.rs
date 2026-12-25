// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The packets on a meeting's "main-channel" data channel, as Teams' media
//! stack frames them (calling-pluginless packetizer): an 11-byte header
//! plus 4 bytes per recipient, then the payload.
//!
//! - byte 0: 0x10 (version 1) with the header length's high 4 bits;
//! - byte 1: the header length's low 8 bits;
//! - byte 2: 0x80 on a message's first packet, then the data id (6 bits):
//!   18 the media control plane, 3 speech recognition, 24 real-time text;
//! - bytes 3–4: the sender's packet sequence for that data id;
//! - byte 5: how many more packets the message takes (0: it's whole);
//! - bytes 6–9: the sender's data source id;
//! - byte 10: how many recipients follow (none: everyone), 4 bytes each.
//!
//! A message split into several packets carries its source and recipients
//! in the first; the rest follow in sequence.
//!
//! What waits to be put together is bounded ([`Limits`]): so many bytes
//! per sender and in all (past them the oldest unfinished message goes
//! first), and an unfinished message goes after a few seconds by our own
//! clock.

use std::collections::HashMap;
use std::time::{Duration, Instant};

const BASE_HEADER_LEN: usize = 11;
const VERSION: u8 = 0x10;
const START: u8 = 0x80;
const DATA_ID_MASK: u8 = 0x3f;

/// A whole message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub data_id: u8,
    /// The sender's data source id.
    pub source_id: u32,
    /// Who it is for (empty: everyone).
    pub recipients: Vec<u32>,
    pub payload: Vec<u8>,
}

/// One packet holding a whole message.
pub fn packetize(
    data_id: u8,
    seq: u16,
    source_id: u32,
    recipients: &[u32],
    payload: &[u8],
) -> Vec<u8> {
    let header_len = BASE_HEADER_LEN + recipients.len() * 4;
    let mut p = Vec::with_capacity(header_len + payload.len());
    p.push(VERSION | ((header_len >> 8) as u8 & 0x0f));
    p.push((header_len & 0xff) as u8);
    p.push(START | (data_id & DATA_ID_MASK));
    p.extend_from_slice(&seq.to_be_bytes());
    p.push(0);
    p.extend_from_slice(&source_id.to_be_bytes());
    p.push(recipients.len() as u8);
    for r in recipients {
        p.extend_from_slice(&r.to_be_bytes());
    }
    p.extend_from_slice(payload);
    p
}

/// A packet's data id, or None for something that isn't a packet.
pub fn data_id(packet: &[u8]) -> Option<u8> {
    (packet.len() >= BASE_HEADER_LEN && packet[0] & 0xf0 == VERSION)
        .then(|| packet[2] & DATA_ID_MASK)
}

/// How much may wait to be put together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Bytes of unfinished messages from one data source.
    pub per_sender: usize,
    /// Bytes of unfinished messages in all.
    pub total: usize,
    /// How long an unfinished message waits for its next piece, from its
    /// first (our clock).
    pub expiry: Duration,
}

impl Default for Limits {
    /// Teams' messages on this channel are a few kilobytes (control,
    /// captions, real-time text); a message in up to 256 packets of
    /// 64 KiB each could be 16 MiB.
    fn default() -> Self {
        Self {
            per_sender: 256 * 1024,
            total: 1024 * 1024,
            expiry: Duration::from_secs(5),
        }
    }
}

/// A message still arriving in pieces.
#[derive(Debug)]
struct Pending {
    /// When its first packet came (our clock).
    started: Instant,
    remaining: u8,
    next_seq: u16,
    source_id: u32,
    recipients: Vec<u32>,
    /// Packets taken so far.
    parts: usize,
    payload: Vec<u8>,
}

/// Puts messages back together, per data id.
#[derive(Debug, Default)]
pub struct Depacketizer {
    pending: HashMap<u8, Pending>,
    limits: Limits,
}

impl Depacketizer {
    pub fn new() -> Self {
        Self::default()
    }

    /// With other limits than the default (tests and the fuzz target use
    /// small ones).
    pub fn with_limits(limits: Limits) -> Self {
        Self {
            pending: HashMap::new(),
            limits,
        }
    }

    /// Bytes of unfinished messages waiting, in all.
    pub fn pending_bytes(&self) -> usize {
        self.pending.values().map(|p| p.payload.len()).sum()
    }

    /// Bytes of unfinished messages waiting from data source `source`.
    pub fn pending_bytes_from(&self, source: u32) -> usize {
        self.pending
            .values()
            .filter(|p| p.source_id == source)
            .map(|p| p.payload.len())
            .sum()
    }

    /// The oldest unfinished message's age at `now`, if one waits.
    pub fn oldest_pending(&self, now: Instant) -> Option<Duration> {
        self.pending
            .values()
            .map(|p| now.saturating_duration_since(p.started))
            .max()
    }

    /// Take a packet; returns the message it completes.
    pub fn push(&mut self, packet: &[u8]) -> Option<Message> {
        self.push_at(packet, Instant::now())
    }

    /// Take a packet that came at `now`; returns the message it completes.
    pub fn push_at(&mut self, packet: &[u8], now: Instant) -> Option<Message> {
        let expiry = self.limits.expiry;
        self.pending
            .retain(|_, p| now.saturating_duration_since(p.started) <= expiry);
        let data_id = data_id(packet)?;
        let header_len = (usize::from(packet[0] & 0x0f) << 8) | usize::from(packet[1]);
        if header_len < BASE_HEADER_LEN || packet.len() < header_len {
            return None;
        }
        let seq = u16::from_be_bytes([packet[3], packet[4]]);
        let p = if packet[2] & START != 0 {
            let count = usize::from(packet[10]);
            if BASE_HEADER_LEN + count * 4 > header_len {
                return None;
            }
            if self.pending.get(&data_id).is_some_and(|p| p.parts > 0) {
                tracing::debug!(data_id, seq, "data channel message left unfinished");
            }
            let at = |i: usize| {
                u32::from_be_bytes([packet[i], packet[i + 1], packet[i + 2], packet[i + 3]])
            };
            self.pending.insert(
                data_id,
                Pending {
                    started: now,
                    remaining: packet[5],
                    next_seq: seq,
                    source_id: at(6),
                    recipients: (0..count).map(|n| at(BASE_HEADER_LEN + n * 4)).collect(),
                    parts: 0,
                    payload: Vec::new(),
                },
            );
            self.pending.get_mut(&data_id)?
        } else {
            let p = self.pending.get_mut(&data_id)?;
            if p.parts == 0 || p.next_seq != seq || p.remaining == 0 {
                tracing::debug!(data_id, seq, "data channel packet out of sequence");
                self.pending.remove(&data_id);
                return None;
            }
            p.remaining -= 1;
            p
        };
        p.next_seq = seq.wrapping_add(1);
        p.parts += 1;
        p.payload.extend_from_slice(&packet[header_len..]);
        if p.remaining > 0 {
            let source = p.source_id;
            if self.pending_bytes_from(source) > self.limits.per_sender {
                tracing::debug!(data_id, source, "data channel message too large: dropped");
                self.pending.remove(&data_id);
                return None;
            }
            // Past the total, the oldest unfinished messages go first.
            while self.pending_bytes() > self.limits.total {
                let oldest = self
                    .pending
                    .iter()
                    .min_by_key(|(_, p)| p.started)
                    .map(|(id, _)| *id)?;
                tracing::debug!(
                    data_id = oldest,
                    "data channel messages waiting past the limit: oldest dropped"
                );
                self.pending.remove(&oldest);
            }
            return None;
        }
        let p = self.pending.remove(&data_id)?;
        Some(Message {
            data_id,
            source_id: p.source_id,
            recipients: p.recipients,
            payload: p.payload,
        })
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn packets_carry_teams_header() {
        // The media control plane's syn (data id 18) to the processor (-4)
        // before it named us (-2): Teams' bytes.
        let p = packetize(18, 0, (-2i32) as u32, &[(-4i32) as u32], &[1, b'[', b']']);
        assert_eq!(
            p,
            [
                0x10, 0x0f, 0x92, 0, 0, 0, 0xff, 0xff, 0xff, 0xfe, 1, 0xff, 0xff, 0xff, 0xfc, 1,
                b'[', b']'
            ]
        );
        // Real-time text to everyone (data id 24).
        let p = packetize(24, 7, 3195, &[], br#"{"s":"h"}"#);
        assert_eq!(&p[..11], &[0x10, 0x0b, 0x98, 0, 7, 0, 0, 0, 0x0c, 0x7b, 0]);
        assert_eq!(&p[11..], br#"{"s":"h"}"#);
    }

    #[test]
    fn whole_messages_come_back_as_sent() {
        let mut d = Depacketizer::new();
        let m = d.push(&packetize(24, 1, 99, &[], b"hello")).unwrap();
        assert_eq!(
            m,
            Message {
                data_id: 24,
                source_id: 99,
                recipients: vec![],
                payload: b"hello".to_vec()
            }
        );
        let m = d.push(&packetize(18, 1, 4, &[5, 6], b"x")).unwrap();
        assert_eq!(m.recipients, vec![5, 6]);
        assert!(d.push(b"not a packet").is_none());
    }

    #[test]
    fn fragments_are_joined_in_sequence() {
        // A message in three packets: the first says two more follow.
        let mut first = packetize(3, 10, 42, &[], b"{\"a\":");
        first[5] = 2;
        let mut second = packetize(3, 11, 42, &[], b"\"bc");
        second[2] &= !START;
        let mut third = packetize(3, 12, 42, &[], b"d\"}");
        third[2] &= !START;
        let mut d = Depacketizer::new();
        assert!(d.push(&first).is_none());
        assert!(d.push(&second).is_none());
        let m = d.push(&third).unwrap();
        assert_eq!(m.payload, br#"{"a":"bcd"}"#);
        assert_eq!(m.source_id, 42);
        // A continuation out of order drops what was pending.
        let mut d = Depacketizer::new();
        assert!(d.push(&first).is_none());
        assert!(d.push(&third).is_none());
        assert!(d.push(&second).is_none());
    }

    /// The first of a message in `parts` packets from `source` on
    /// `data_id`, then its continuations, each with `len` bytes.
    fn pieces(data_id: u8, source: u32, parts: u8, len: usize) -> Vec<Vec<u8>> {
        (0..parts)
            .map(|i| {
                let mut p = packetize(data_id, u16::from(i), source, &[], &vec![b'x'; len]);
                p[5] = parts - 1 - i;
                if i > 0 {
                    p[2] &= !START;
                }
                p
            })
            .collect()
    }

    /// What waits is bounded per sender and in all, the oldest going
    /// first, and nothing waits past the expiry (counted, our clock given).
    #[test]
    fn unfinished_messages_are_bounded_by_sender_total_and_age() {
        let limits = Limits {
            per_sender: 1000,
            total: 2500,
            expiry: Duration::from_secs(5),
        };
        let t0 = Instant::now();
        let mut d = Depacketizer::with_limits(limits);
        // One sender's message past its limit goes; another's stays.
        for p in &pieces(1, 7, 3, 300)[..2] {
            assert!(d.push_at(p, t0).is_none());
        }
        let big = pieces(2, 9, 20, 100);
        for p in &big[..12] {
            assert!(d.push_at(p, t0).is_none());
            assert!(d.pending_bytes_from(9) <= 1000);
        }
        // Dropped at 1100; its later pieces have nothing to join.
        assert_eq!(d.pending_bytes_from(9), 0);
        assert_eq!(d.pending_bytes_from(7), 600);
        // Many senders on every data id: never more than the total.
        let mut at = t0;
        for id in 0..64u8 {
            at += Duration::from_millis(10);
            for p in &pieces(id, 100 + u32::from(id), 5, 200)[..4] {
                d.push_at(p, at);
                assert!(d.pending_bytes() <= 2500);
                assert!(d.pending_bytes_from(100 + u32::from(id)) <= 1000);
            }
        }
        assert_eq!(d.pending_bytes_from(100), 0, "the oldest went first");
        // The newest stayed: data id 63's message
        // finishes.
        let last = pieces(63, 163, 5, 200);
        let mut done = None;
        for p in &last[4..] {
            done = d.push_at(p, at);
        }
        assert_eq!(done.map(|m| m.payload.len()), Some(5 * 200));
        // Past the expiry, nothing unfinished waits.
        let late = at + Duration::from_secs(6);
        assert!(d.push_at(b"not a packet", late).is_none());
        assert_eq!(d.pending_bytes(), 0);
        assert_eq!(d.oldest_pending(late), None);
        // A message whose pieces come too far apart is dropped, not joined.
        let slow = pieces(5, 11, 2, 10);
        assert!(d.push_at(&slow[0], t0).is_none());
        assert!(d.push_at(&slow[1], t0 + Duration::from_secs(6)).is_none());
        // The defaults.
        assert_eq!(Depacketizer::new().limits, Limits::default());
    }
}
