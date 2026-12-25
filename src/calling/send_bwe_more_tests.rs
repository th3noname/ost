// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The send side's estimate from transport-wide feedback.

use super::*;

/// A transport-wide feedback packet for `count` packets from `base`, with
/// its packet status `chunks` and receive `deltas` (1-byte, 250 µs each).
fn feedback(base: u16, count: u16, chunks: &[u16], deltas: &[u8]) -> Vec<u8> {
    let mut p = vec![0x8f, 205, 0, 0, 0, 0, 0, 1, 0, 0, 0, 2];
    p.extend_from_slice(&base.to_be_bytes());
    p.extend_from_slice(&count.to_be_bytes());
    p.extend_from_slice(&[0, 0, 1, 7]);
    for c in chunks {
        p.extend_from_slice(&c.to_be_bytes());
    }
    p.extend_from_slice(deltas);
    while !p.len().is_multiple_of(4) {
        p.push(0);
    }
    let words = (p.len() / 4 - 1) as u16;
    p[2..4].copy_from_slice(&words.to_be_bytes());
    p
}

fn rtp() -> Vec<u8> {
    vec![0x80, 111, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3, 0xAA, 0xBB]
}

/// Run-length and 1-bit chunks are read as Teams' receiver sends them.
#[test]
fn run_length_and_one_bit_chunks_are_read() {
    // Four received in a row (run-length, symbol 1).
    let fb = feedback_packets(&feedback(1, 4, &[(1 << 13) | 4], &[4, 4, 4, 4]));
    assert_eq!(
        fb,
        vec![vec![(1, 65_000), (2, 66_000), (3, 67_000), (4, 68_000)]]
    );
    // Received, lost, received (1-bit vector).
    let fb = feedback_packets(&feedback(10, 3, &[0x8000 | (1 << 13) | (1 << 11)], &[8, 8]));
    assert_eq!(fb, vec![vec![(10, 66_000), (12, 68_000)]]);
    // A run longer than the count stops at the count; a short packet, or
    // deltas missing, is nothing.
    assert_eq!(
        feedback_packets(&feedback(1, 2, &[(1 << 13) | 9], &[4, 4]))[0].len(),
        2
    );
    assert!(parse_feedback(&[0u8; 12]).is_none());
    assert!(feedback_packets(&feedback(1, 3, &[(1 << 13) | 3], &[])).is_empty());
}

/// Packets stamped and fed back give an estimate; feedback naming
/// nothing we sent gives none.
#[test]
fn feedback_on_what_was_sent_updates_the_estimate() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    for i in 0..4u64 {
        let mut p = rtp();
        s.stamp(&mut p, t0 + Duration::from_millis(i * 10));
        assert!(p.len() > rtp().len(), "the extension added");
    }
    let est = s
        .on_rtcp(
            &feedback(1, 4, &[(1 << 13) | 4], &[40, 40, 40, 40]),
            t0 + Duration::from_millis(50),
        )
        .expect("an estimate");
    assert!(est > 0.0);
    assert_eq!(
        s.on_rtcp(&feedback(5000, 2, &[(1 << 13) | 2], &[4, 4]), t0),
        None,
        "not ours"
    );
    // Old packets are forgotten as new ones go.
    let mut p = rtp();
    s.stamp(&mut p, t0 + HISTORY + Duration::from_secs(1));
    assert_eq!(s.history.len(), 1);
}

/// A call's own estimate: the start rate until feedback comes, then what
/// the feedback says; settled SETTLE after the first.
#[test]
fn a_calls_estimate_settles_after_its_first_feedback() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    assert_eq!(s.bps(), START_BPS as u64);
    assert!(!s.settled(t0 + SETTLE * 2), "no feedback yet");
    for i in 0..4u64 {
        let mut p = rtp();
        s.stamp(&mut p, t0 + Duration::from_millis(i * 10));
    }
    let at = t0 + Duration::from_millis(50);
    let est = s
        .on_rtcp(&feedback(1, 4, &[(1 << 13) | 4], &[40, 40, 40, 40]), at)
        .expect("an estimate");
    assert_eq!(s.bps(), est as u64);
    assert!(!s.settled(at + SETTLE / 2));
    assert!(s.settled(at + SETTLE));
}

/// Feedback that reports only losses cuts the estimate the senders read
/// at once, not only at the next packet that arrived.
#[test]
fn feedback_of_losses_only_cuts_the_estimate_at_once() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    for i in 0..24u64 {
        let mut p = rtp();
        s.stamp(&mut p, t0 + Duration::from_millis(i * 10));
    }
    let at = t0 + Duration::from_millis(300);
    s.on_rtcp(&feedback(1, 4, &[(1 << 13) | 4], &[40, 40, 40, 40]), at)
        .expect("an estimate");
    let before = s.bps();
    // The next 20 all lost: no packet to match, the loss controller cuts.
    assert_eq!(
        s.on_rtcp(&feedback(5, 20, &[20], &[]), at + Duration::from_secs(2)),
        None
    );
    assert!(s.bps() < before * 3 / 4, "{} after {before}", s.bps());
    assert_eq!(
        s.estimate(at + Duration::from_secs(2)).map(|e| e.0),
        Some(s.bps())
    );
}

/// A peer that agreed to transport-wide feedback but sends none: SETTLE
/// after the first packet the call has no estimate; feedback brings it
/// back.
#[test]
fn an_estimate_without_feedback_is_none() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    assert_eq!(
        s.estimate(t0 + SETTLE * 2),
        Some((START_BPS as u64, false)),
        "nothing sent yet"
    );
    for i in 0..4u64 {
        let mut p = rtp();
        s.stamp(&mut p, t0 + Duration::from_millis(i * 10));
    }
    assert_eq!(s.estimate(t0 + SETTLE / 2), Some((START_BPS as u64, false)));
    assert_eq!(s.estimate(t0 + SETTLE), None);
    let at = t0 + SETTLE * 2;
    let est = s
        .on_rtcp(&feedback(1, 4, &[(1 << 13) | 4], &[40, 40, 40, 40]), at)
        .expect("an estimate");
    assert_eq!(s.estimate(at), Some((est as u64, false)));
    assert_eq!(s.estimate(at + SETTLE), Some((est as u64, true)));
}

/// Four packets sent and reported on, then the same report 10,000 times
/// more: each packet counts once, for its arrival and its loss alike, and
/// the estimate doesn't move.
#[test]
fn a_report_repeated_counts_each_packet_once() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    for i in 0..4u64 {
        s.stamp(&mut rtp(), t0 + Duration::from_millis(i * 10));
    }
    let report = feedback(1, 4, &[(1 << 13) | 4], &[40, 40, 40, 40]);
    let at = t0 + Duration::from_millis(50);
    s.on_rtcp(&report, at).expect("an estimate");
    let before = s.bps();
    assert_eq!(s.estimator.acked.len(), 4);
    for i in 0..10_000u64 {
        assert_eq!(s.on_rtcp(&report, at + Duration::from_micros(i)), None);
    }
    assert_eq!(s.estimator.acked.len(), 4);
    assert_eq!(s.estimator.lost_window, (4, 4));
    assert_eq!(s.bps(), before);
}

/// Two of four packets reported lost, then reported again as arrived:
/// their arrivals count (once), their loss as the first report had it.
#[test]
fn a_packet_reported_lost_then_arrived_counts_once() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    for i in 0..4u64 {
        s.stamp(&mut rtp(), t0 + Duration::from_millis(i * 10));
    }
    let at = t0 + Duration::from_millis(50);
    // Two arrived (run-length, symbol 1), two not (symbol 0).
    s.on_rtcp(&feedback(1, 4, &[(1 << 13) | 2, 2], &[40, 40]), at)
        .expect("an estimate");
    assert_eq!(s.estimator.acked.len(), 2);
    s.on_rtcp(
        &feedback(3, 2, &[(1 << 13) | 2], &[4, 4]),
        at + Duration::from_millis(20),
    )
    .expect("an estimate");
    assert_eq!(s.estimator.acked.len(), 4);
    s.on_rtcp(
        &feedback(3, 2, &[(1 << 13) | 2], &[4, 4]),
        at + Duration::from_millis(40),
    );
    assert_eq!(s.estimator.acked.len(), 4);
    assert_eq!(s.estimator.lost_window, (2, 4));
}

/// Arrivals the peer reports running backwards (so the one-second span of
/// arrivals is never passed) for 60 s of sending: the window still keeps
/// only what was sent within the send history.
#[test]
fn arrivals_running_backwards_keep_the_window_bounded() {
    let mut e = Estimator::new(START_BPS);
    let t0 = Instant::now();
    for i in 0..6_000u64 {
        let sent = t0 + Duration::from_millis(i * 10);
        e.update(
            &[PacketResult {
                send: sent,
                size: 1200,
                arrival_us: 1_000_000_000 - i as i64 * 1000,
            }],
            sent,
        );
    }
    let kept = (HISTORY.as_millis() / 10) as usize + 1;
    assert_eq!(e.acked.len(), kept);
}

/// Sixty reports in one compound, each claiming 65,535 packets (half with
/// statuses that read: all lost in run-lengths; half without): none is
/// read and loss visits nothing. A real report on the hundred sent, sixty
/// times over, visits each of them once; sixty in one compound are read up
/// to the hundred in all. (Work counted, not timed.)
#[test]
fn reports_claiming_more_than_was_sent_cost_no_work() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    for i in 0..100u64 {
        s.stamp(&mut rtp(), t0 + Duration::from_millis(i * 10));
    }
    let mut compound = Vec::new();
    for i in 0..60 {
        if i % 2 == 0 {
            let mut chunks = vec![8191u16; 8];
            chunks.push(7);
            compound.extend(feedback(1, u16::MAX, &chunks, &[]));
        } else {
            compound.extend(feedback(1, u16::MAX, &[(1 << 13) | 8191], &[]));
        }
    }
    let at = t0 + Duration::from_secs(1);
    PARSED.with(|n| n.set(0));
    VISITED.with(|v| v.set(0));
    assert_eq!(s.on_rtcp(&compound, at), None);
    assert_eq!(PARSED.with(std::cell::Cell::get), 0);
    assert_eq!(VISITED.with(std::cell::Cell::get), 0);
    assert_eq!(s.estimator.lost_window, (0, 0));
    let all = feedback(1, 100, &[100], &[]);
    for i in 0..60u64 {
        s.on_rtcp(&all, at + Duration::from_millis(i));
    }
    assert_eq!(VISITED.with(std::cell::Cell::get), 100);
    // Sixty real-sized reports in one compound: read up to the hundred
    // sent, in all.
    PARSED.with(|n| n.set(0));
    s.on_rtcp(&all.repeat(60), at + Duration::from_millis(100));
    assert_eq!(PARSED.with(std::cell::Cell::get), 100);
}
