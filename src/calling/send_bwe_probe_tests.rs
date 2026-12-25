// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Bandwidth probing (TASK-0845): when probes go out and what their
//! feedback does to the estimate.

use super::*;

/// A transport-wide feedback packet: `count` packets from `base`, all
/// received, the first `first` x 250 µs after the reference time and each
/// next `gap` x 250 µs later.
fn received(base: u16, count: u16, first: u8, gap: u8) -> Vec<u8> {
    let mut p = vec![0x8f, 205, 0, 0, 0, 0, 0, 1, 0, 0, 0, 2];
    p.extend_from_slice(&base.to_be_bytes());
    p.extend_from_slice(&count.to_be_bytes());
    p.extend_from_slice(&[0, 0, 1, 7]);
    p.extend_from_slice(&((1u16 << 13) | count).to_be_bytes());
    p.push(first);
    p.extend(std::iter::repeat_n(gap, usize::from(count) - 1));
    while !p.len().is_multiple_of(4) {
        p.push(0);
    }
    let words = (p.len() / 4 - 1) as u16;
    p[2..4].copy_from_slice(&words.to_be_bytes());
    p
}

fn media() -> Vec<u8> {
    vec![0x80, 107, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3, 0x65, 0x88]
}

fn padding() -> Vec<u8> {
    let mut p = vec![0xA0, 107, 0, 2, 0, 0, 0, 2, 0, 0, 0, 3];
    p.resize(12 + PROBE_PADDING, 0);
    *p.last_mut().unwrap() = PROBE_PADDING as u8;
    p
}

/// Sends all of `cluster` at its spacing from `t0` (sequence numbers from
/// 2, after one media packet).
fn send_cluster(s: &mut SendSide, cluster: &ProbeCluster, t0: Instant) -> Instant {
    let mut size = 0;
    for i in 0..cluster.packets {
        let mut p = padding();
        let at = t0 + cluster.spacing(p.len() + 8) * i as u32;
        s.stamp_probe(&mut p, at, cluster.id);
        size = p.len();
    }
    s.probe_finished(cluster, cluster.packets);
    t0 + cluster.spacing(size) * cluster.packets as u32
}

#[test]
fn the_first_probe_goes_once_something_has_been_sent() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    assert_eq!(s.probe_due(t0), None, "nothing sent yet");
    s.stamp(&mut media(), t0);
    let c = s.probe_due(t0).expect("the first probe");
    assert_eq!(c.bps, PROBE_FIRST * START_BPS);
    assert!(c.packets >= PROBE_MIN_PACKETS, "{c:?}");
    // Spaced to its rate: 1.8 Mbit/s of ~290-byte packets, ~1.3 ms apart.
    let gap = c.spacing(291).as_secs_f64();
    assert!((gap - 291.0 * 8.0 / 1_800_000.0).abs() < 1e-9);
    assert_eq!(s.probe_due(t0), None, "one at a time, while it waits");
}

/// Its packets arriving as fast as they went: the estimate jumps to the
/// probed rate (from its 600 kbit/s start, which the 1.5 x throughput cap
/// would otherwise hold), and the next probe goes twice as high.
#[test]
fn an_answered_probe_raises_the_estimate_and_probes_higher() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    s.stamp(&mut media(), t0);
    let c = s.probe_due(t0).unwrap();
    let end = send_cluster(&mut s, &c, t0);
    // ~1.29 ms apart sent: 5 x 250 µs = 1.25 ms apart received.
    let n = c.packets as u16;
    let est = s
        .on_rtcp(&received(2, n, 4, 5), end + Duration::from_millis(40))
        .expect("an estimate");
    assert!(est > 1_500_000.0, "estimate {est}");
    let next = s
        .probe_due(end + Duration::from_millis(50))
        .expect("a higher probe");
    assert!(next.bps > 3_000_000.0 && next.bps <= MAX_BPS, "{next:?}");
    assert!(next.packets > c.packets);
}

/// Feedback naming too few of its packets gives no result; the probe is
/// given up after PROBE_WAIT and nothing higher follows.
#[test]
fn a_probe_mostly_lost_changes_nothing() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    s.stamp(&mut media(), t0);
    let c = s.probe_due(t0).unwrap();
    let end = send_cluster(&mut s, &c, t0);
    s.on_rtcp(&received(2, 3, 4, 5), end + Duration::from_millis(40));
    assert!(s.estimate_bps() < 700_000.0, "{}", s.estimate_bps());
    assert_eq!(s.probe_due(end + Duration::from_millis(100)), None);
    let later = t0 + PROBE_WAIT + Duration::from_millis(10);
    assert_eq!(s.probe_due(later), None, "no further probe after no answer");
}

/// Sending well under the estimate for a second: another probe at twice
/// the estimate, but not more often than every ALR_EVERY.
#[test]
fn sending_under_the_estimate_probes_every_few_seconds() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    s.stamp(&mut media(), t0);
    s.probe_due(t0).unwrap();
    // The first probe goes unanswered; a trickle of media meanwhile.
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    let mut due = Vec::new();
    for ms in (100..=5_100).step_by(100) {
        s.stamp(&mut media(), at(ms));
        if let Some(c) = s.probe_due(at(ms)) {
            due.push((ms, c));
        }
    }
    // Under the estimate from 1 s (the first probe given up), held for a
    // second, but the next waits until 5 s after the first.
    assert_eq!(due.len(), 1, "{due:?}");
    let (ms, c) = due[0];
    assert_eq!(ms, 5_000);
    assert!((c.bps - 2.0 * s.estimate_bps()).abs() < 1.0, "{c:?}");
}

/// Sending close to the estimate: no probe once the first is done.
#[test]
fn sending_near_the_estimate_does_not_probe() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    s.stamp(&mut media(), t0);
    s.probe_due(t0).unwrap();
    // 500 kbit/s of media against the 600 kbit/s start: 1250-byte packets
    // every 20 ms.
    let big = || {
        let mut p = media();
        p.resize(1242, 0);
        p
    };
    for ms in (20..=8_000).step_by(20) {
        let now = t0 + Duration::from_millis(ms);
        s.stamp(&mut big(), now);
        assert_eq!(s.probe_due(now), None, "at {ms} ms");
    }
}

/// A probe that couldn't go (or went as too few packets to measure) is
/// tried again at the same rate; one cut short but measurable waits for
/// its feedback.
#[test]
fn a_probe_cut_short_is_tried_again() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    s.stamp(&mut media(), t0);
    let c = s.probe_due(t0).unwrap();
    s.probe_finished(&c, 0);
    let again = s.probe_due(t0).expect("tried again");
    assert_eq!(again.bps, c.bps);
    assert_ne!(again.id, c.id);
    s.probe_finished(&c, 0);
    assert_eq!(s.probe_due(t0), None, "only its own cluster is cut");
    s.probe_finished(&again, PROBE_MIN_PACKETS);
    assert_eq!(s.probe_due(t0), None, "measurable: waits for feedback");
}

/// Feedback can come back while a cluster is still being sent: its first
/// packets alone make no result (the rest may yet meet congestion); once
/// all of it has gone, the feedback on all of it does.
#[test]
fn no_result_before_the_whole_cluster_has_gone() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    s.stamp(&mut media(), t0);
    let c = s.probe_due(t0).unwrap();
    assert!(c.packets > PROBE_MIN_PACKETS + 1, "{c:?}");
    // The first six sent and answered.
    for i in 0..6 {
        let mut p = padding();
        let at = t0 + c.spacing(p.len() + 8) * i;
        s.stamp_probe(&mut p, at, c.id);
    }
    let early = t0 + Duration::from_millis(20);
    s.on_rtcp(&received(2, 6, 4, 5), early);
    assert!(s.estimate_bps() < 700_000.0, "{}", s.estimate_bps());
    // The rest sent; the feedback on all of it makes the result.
    for i in 6..c.packets as u32 {
        let mut p = padding();
        let at = t0 + c.spacing(p.len() + 8) * i;
        s.stamp_probe(&mut p, at, c.id);
    }
    s.probe_finished(&c, c.packets);
    s.on_rtcp(
        &received(2, c.packets as u16, 4, 5),
        early + Duration::from_millis(30),
    );
    assert!(s.estimate_bps() > 1_500_000.0, "{}", s.estimate_bps());
}

/// A send side whose estimate a probe has raised to 3.6 Mbit/s, sending a
/// simple picture's trickle (application-limited) up to `until` ms.
fn raised(t0: Instant, until: u64) -> SendSide {
    let mut s = SendSide::default();
    s.prober.started = true;
    s.estimator.delay_bps = 3_600_000.0;
    for ms in (0..=until).step_by(100) {
        s.stamp(&mut media(), t0 + Duration::from_millis(ms));
    }
    s
}

/// Sends `c` at its spacing from `t0` and answers it with its packets
/// arriving `gap` x 250 µs apart; the estimate after.
fn probe_and_answer(s: &mut SendSide, c: &ProbeCluster, t0: Instant, gap: u8) -> f64 {
    let base = s.next_seq as u16;
    let end = send_cluster(s, c, t0);
    s.on_rtcp(
        &received(base, c.packets as u16, 4, gap),
        end + Duration::from_millis(40),
    );
    s.estimate_bps()
}

/// A large drop while we send far under the estimate (an overuse signal
/// after an encoder's burst cut it to 85 % of a trickle): probed at once
/// at 85 % of the level before, not after the application-limited wait.
#[test]
fn a_large_drop_while_application_limited_is_probed_at_once() {
    let t0 = Instant::now();
    let now = t0 + Duration::from_millis(3000);
    let mut s = raised(t0, 3000);
    s.estimator.delay_bps = 240_000.0;
    s.note_drop(3_600_000.0, 240_000.0, now);
    let c = s.probe_due(now).expect("a probe after the drop");
    assert!((c.bps - 0.85 * 3_600_000.0).abs() < 1.0, "{c:?}");
    // Once only.
    s.prober.pending = None;
    assert!(s.probe_due(now).is_none_or(|c| c.bps < 1_000_000.0));
}

/// A spurious drop (the network takes the rate after all): the probe's
/// packets arrive as fast as they went, and the estimate is back.
#[test]
fn a_spurious_drop_is_undone_by_its_probe() {
    let t0 = Instant::now();
    let now = t0 + Duration::from_millis(3000);
    let mut s = raised(t0, 3000);
    s.estimator.delay_bps = 240_000.0;
    s.note_drop(3_600_000.0, 240_000.0, now);
    let c = s.probe_due(now).unwrap();
    // 3.06 Mbit/s: 275 bytes every 0.72 ms, received 3 x 250 µs apart.
    let est = probe_and_answer(&mut s, &c, now, 3);
    assert!(est > 2_500_000.0, "estimate {est}");
}

/// A real drop (the uplink now takes 300 kbit/s): the probe's packets
/// arrive at that rate, and the estimate stays down there.
#[test]
fn a_real_drop_is_confirmed_by_its_probe() {
    let t0 = Instant::now();
    let now = t0 + Duration::from_millis(3000);
    let mut s = raised(t0, 3000);
    s.estimator.delay_bps = 240_000.0;
    s.note_drop(3_600_000.0, 240_000.0, now);
    let c = s.probe_due(now).unwrap();
    // 275 bytes at 300 kbit/s: 7.3 ms apart, 29 x 250 µs.
    let est = probe_and_answer(&mut s, &c, now, 29);
    assert!(est < 400_000.0, "estimate {est}");
}

/// A drop while we send near what the earlier estimate allowed is real
/// congestion of our own: no probe for it. Nor for one more than 5 s old.
#[test]
fn a_drop_while_sending_at_the_estimate_or_long_ago_is_not_probed() {
    let t0 = Instant::now();
    let mut s = SendSide::default();
    s.prober.started = true;
    // 1 Mbit/s of 1250-byte packets for a second.
    for ms in (0..=1000).step_by(10) {
        let mut p = media();
        p.resize(1242, 0);
        s.stamp(&mut p, t0 + Duration::from_millis(ms));
    }
    let now = t0 + Duration::from_millis(1000);
    s.note_drop(1_200_000.0, 500_000.0, now);
    assert!(s.prober.drop.is_none());
    // Application-limited, but the drop was 6 s ago.
    let mut s = raised(t0, 7000);
    s.note_drop(3_600_000.0, 240_000.0, t0 + Duration::from_millis(1000));
    s.estimator.delay_bps = 240_000.0;
    let late = s.probe_due(t0 + Duration::from_millis(7000));
    assert!(late.is_none_or(|c| c.bps < 1_000_000.0), "{late:?}");
}

/// At the maximum there's nothing to probe for.
#[test]
fn no_probe_at_the_maximum() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    s.stamp(&mut media(), t0);
    s.estimator.probe(MAX_BPS);
    assert_eq!(s.probe_due(t0), None);
}

/// Through a 1 Mbit/s bottleneck the cluster arrives at 1 Mbit/s, well
/// under the 1.8 it went at: the estimate goes to 95 % of that, and with
/// under 70 % of its target answered nothing higher is tried.
#[test]
fn a_probe_through_a_bottleneck_finds_its_rate() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    s.stamp(&mut media(), t0);
    let c = s.probe_due(t0).unwrap();
    let end = send_cluster(&mut s, &c, t0);
    // 275 bytes at 1 Mbit/s: 2.2 ms apart (9 x 250 µs = 2.25 ms).
    let n = c.packets as u16;
    s.on_rtcp(&received(2, n, 4, 9), end + Duration::from_millis(60));
    let est = s.estimate_bps();
    // 275 bytes every 2.25 ms is 978 kbit/s; 95 % of it.
    assert!((925_000.0..=935_000.0).contains(&est), "estimate {est}");
    assert_eq!(s.probe_due(end + Duration::from_millis(70)), None);
}

/// The test harness's switch: "0" turns probing off, anything else (or
/// nothing) leaves it on.
#[test]
fn the_switch_turns_probing_off_only_for_0() {
    assert!(probing_from(None));
    assert!(probing_from(Some("1")));
    assert!(!probing_from(Some("0")));
    assert!(!probing_from(Some(" 0\n")));
}

/// A loss-based cut holds against a probe.
#[test]
fn a_probe_does_not_lift_a_loss_cut() {
    let mut e = Estimator::new(START_BPS);
    e.loss_bps = 300_000.0;
    e.probe(2_000_000.0);
    assert_eq!(e.delay_bps, 2_000_000.0);
    assert_eq!(e.delay_bps.min(e.loss_bps), 300_000.0);
}

/// While the delay detector reads overuse nothing is probed: not the
/// application-limited probe, not a drop's, not a higher one planned
/// before; once it clears, probing goes on.
#[test]
fn no_probe_while_overusing() {
    let t0 = Instant::now();
    let now = t0 + Duration::from_millis(3000);
    let mut s = raised(t0, 3000);
    s.estimator.delay_bps = 240_000.0;
    s.note_drop(3_600_000.0, 240_000.0, now);
    s.prober.further = Some(2_000_000.0);
    s.estimator.overusing = true;
    assert_eq!(s.probe_due(now), None);
    assert_eq!(
        s.prober.further, None,
        "the planned higher probe is dropped"
    );
    s.estimator.overusing = false;
    let c = s.probe_due(now).expect("probing again once it clears");
    assert!((c.bps - 0.85 * 3_600_000.0).abs() < 1.0, "{c:?}");
}

/// A probe answered as fast as it went, but its feedback reads overuse:
/// the estimate stays and nothing higher is tried.
#[test]
fn a_probe_answered_while_overusing_does_not_count() {
    let mut s = SendSide::default();
    let t0 = Instant::now();
    s.stamp(&mut media(), t0);
    let c = s.probe_due(t0).unwrap();
    let end = send_cluster(&mut s, &c, t0);
    s.estimator.overusing = true;
    let n = c.packets as u16;
    s.on_rtcp(&received(2, n, 4, 5), end + Duration::from_millis(40));
    assert!(
        s.estimate_bps() < 700_000.0,
        "estimate {}",
        s.estimate_bps()
    );
    assert!(s.prober.pending.is_none(), "the probe is done with");
    assert_eq!(s.prober.further, None);
    s.estimator.overusing = false;
    assert_eq!(s.probe_due(end + Duration::from_millis(50)), None);
}

/// The detector's reading: growing queues read overuse, and it stays after
/// the episode's one cut (which puts `usage` back to Normal) until the
/// queues stop growing.
#[test]
fn growing_queues_read_overuse_until_they_stop() {
    let mut e = Estimator::new(START_BPS);
    let t0 = Instant::now();
    let mut arrival = 0i64;
    let mut feed = |e: &mut Estimator, from: u64, to: u64, step: i64| {
        for i in from..to {
            let send = t0 + Duration::from_millis(i * 10);
            arrival += step;
            e.update(
                &[PacketResult {
                    send,
                    size: 1200,
                    arrival_us: arrival,
                }],
                send,
            );
        }
    };
    feed(&mut e, 0, 200, 10_000);
    assert!(!e.overusing);
    feed(&mut e, 200, 260, 13_000);
    assert!(e.overusing);
    assert_eq!(e.usage, Usage::Normal, "the cut has been made");
    // Delivered as sent again (the queue drains, then holds): it clears.
    feed(&mut e, 260, 400, 8_000);
    feed(&mut e, 400, 700, 10_000);
    assert!(!e.overusing);
}
