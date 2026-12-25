// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Retransmission: NACKs read, RTX packets built, and what a line keeps
//! and resends.

use super::*;

const MEDIA: u32 = 0x1000_0000;
const H264: u8 = 107;
const RTX: u8 = 99;

/// A media packet of ours: `seq`, `size` bytes in all.
fn packet(seq: u16, size: usize) -> Vec<u8> {
    super::super::rtp::encode(H264, seq, 90_000, MEDIA, &vec![0x41; size - 12])
}

fn resender() -> Arc<Resender> {
    let r = Resender::new(MEDIA);
    r.set_payload_type(H264, Some(RTX));
    r
}

/// The original sequence numbers of RTX packets.
fn osns(packets: &[Vec<u8>]) -> Vec<u16> {
    packets
        .iter()
        .map(|p| u16::from_be_bytes([p[12], p[13]]))
        .collect()
}

#[test]
fn a_nack_names_its_packet_and_those_its_bitmask_marks() {
    // PID 100 with bits 0 and 3: 100, 101 and 104.
    let mut p = vec![0x81, 205, 0, 3];
    p.extend_from_slice(&7u32.to_be_bytes());
    p.extend_from_slice(&MEDIA.to_be_bytes());
    p.extend_from_slice(&[0, 100, 0b0000_0000, 0b0000_1001]);
    assert_eq!(nacked(&p, MEDIA), vec![100, 101, 104]);
    // Another stream's NACK isn't ours.
    assert!(nacked(&p, MEDIA + 5).is_empty());
    // Wrapping past 65535.
    assert_eq!(
        nacked(&nack(7, MEDIA, &[65535]), MEDIA),
        vec![65535],
        "one FCI each"
    );
    let mut w = nack(7, MEDIA, &[65535]);
    w[15] = 1;
    assert_eq!(nacked(&w, MEDIA), vec![65535, 0]);
}

#[test]
fn nacks_are_found_in_a_compound_packet_and_a_truncated_one_is_safe() {
    // A receiver report first, then two NACKs (one per FCI).
    let mut p = vec![0x80, 201, 0, 1, 0, 0, 0, 7];
    p.extend(nack(7, MEDIA, &[5, 9]));
    // A PLI too: not a NACK.
    p.extend_from_slice(&[0x81, 206, 0, 2, 0, 0, 0, 7]);
    p.extend_from_slice(&MEDIA.to_be_bytes());
    assert_eq!(nacked(&p, MEDIA), vec![5, 9]);
    // Cut short anywhere: no panic, nothing past the cut.
    for n in 0..p.len() {
        let got = nacked(&p[..n], MEDIA);
        assert!(got.len() <= 2, "{n}: {got:?}");
    }
    // A NACK too short for its SSRCs.
    assert!(nacked(&[0x81, 205, 0, 1, 0, 0, 0, 7], MEDIA).is_empty());
}

#[test]
fn an_rtx_packet_carries_the_original_sequence_number_then_its_payload() {
    let mut original = packet(4242, 60);
    original[1] |= 0x80; // the frame's last packet
    let p = rtx_packet(&original, RTX, MEDIA + 1, 17).unwrap();
    assert_eq!(p.len(), original.len() + 2);
    assert_eq!(p[0], 0x80);
    assert_eq!(p[1], 0x80 | RTX, "marker kept, RTX payload type");
    assert_eq!(u16::from_be_bytes([p[2], p[3]]), 17);
    assert_eq!(p[4..8], original[4..8], "the timestamp kept");
    assert_eq!(u32::from_be_bytes([p[8], p[9], p[10], p[11]]), MEDIA + 1);
    assert_eq!(u16::from_be_bytes([p[12], p[13]]), 4242);
    assert_eq!(p[14..], original[12..]);

    // Extensions and CSRCs stay in the header; padding goes.
    let mut ext = vec![0xB1, H264, 0, 9, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3];
    ext.extend_from_slice(&[0xBE, 0xDE, 0, 1, 0x10, 0xAA, 0, 0]);
    ext.extend_from_slice(&[1, 2, 3]);
    ext.extend_from_slice(&[0, 0, 3]);
    let p = rtx_packet(&ext, RTX, 9, 1).unwrap();
    assert_eq!(p[0], 0x91, "no padding bit");
    assert_eq!(p[12..24], ext[12..24], "CSRC and extension kept");
    assert_eq!(p[24..], [0, 9, 1, 2, 3]);
    // Bad padding or a short header: none.
    let mut bad = ext.clone();
    *bad.last_mut().unwrap() = 40;
    assert!(rtx_packet(&bad, RTX, 9, 1).is_none());
    assert!(rtx_packet(&ext[..10], RTX, 9, 1).is_none());
}

#[test]
fn a_nack_for_a_kept_packet_resends_it_on_the_rtx_stream() {
    let r = resender();
    assert_eq!(r.ssrc(), MEDIA + 1);
    assert_eq!(rtx_ssrc(u32::MAX), u32::MAX - 1);
    let t0 = Instant::now();
    // 20 kept: 5.5 kB to resend at most.
    for seq in 10..30 {
        r.record(&packet(seq, 1100), t0);
    }
    r.ask(&[12, 15]);
    let out = r.take(t0 + Duration::from_millis(40), RESEND_GAP);
    assert_eq!(osns(&out), vec![12, 15]);
    // Numbered on the RTX stream, one after the other.
    let seqs: Vec<u16> = out
        .iter()
        .map(|p| u16::from_be_bytes([p[2], p[3]]))
        .collect();
    assert_eq!(seqs[1], seqs[0].wrapping_add(1));
    assert!(out.iter().all(|p| p[1] & 0x7f == RTX));
    assert_eq!(
        r.counts(),
        Counts {
            asked: 2,
            resent: 2,
            resent_bytes: 2 * 1102,
            missing: 0,
            held: 0
        }
    );
    // Asked again within the round-trip time: one is on its way. After it:
    // again.
    r.ask(&[12]);
    assert!(
        r.take(t0 + Duration::from_millis(50), RESEND_GAP)
            .is_empty()
    );
    r.ask(&[12]);
    assert_eq!(
        osns(&r.take(t0 + Duration::from_millis(80), RESEND_GAP)),
        vec![12]
    );
}

#[test]
fn what_is_too_old_or_never_sent_is_not_resent() {
    let r = resender();
    let t0 = Instant::now();
    r.record(&packet(1, 1100), t0);
    for seq in 100..120 {
        r.record(&packet(seq, 1100), t0 + Duration::from_millis(600));
    }
    r.record(&packet(2, 100), t0 + Duration::from_millis(900));
    // At 1.2 s, packet 1 is older than the history's second; 99 was never
    // sent.
    r.ask(&[1, 2, 99]);
    let out = r.take(t0 + Duration::from_millis(1200), RESEND_GAP);
    assert_eq!(osns(&out), vec![2]);
    assert_eq!(r.counts().missing, 2);
}

/// A NACK's lookups take a few steps each, not a search of the whole
/// history: 1,000 NACKs of 512 numbers never sent, against a full history,
/// take well under a second (searching all 600 kept packets for each took
/// seconds: a peer could keep a core busy with them).
#[test]
fn nacks_for_numbers_never_sent_cost_a_few_steps_each() {
    let r = resender();
    let t0 = Instant::now();
    // Numbered across the wrap, as a long call's are.
    for i in 0..HISTORY_PACKETS as u16 {
        r.record(&packet(i.wrapping_add(65_300), 100), t0);
    }
    let never: Vec<u16> = (30_000..30_512).collect();
    let t = Instant::now();
    for _ in 0..1_000 {
        r.ask(&never);
        assert!(r.take(t0, RESEND_GAP).is_empty());
    }
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
    assert_eq!(r.counts().missing, 512_000);
    // Those it has are still found, on both sides of the wrap.
    r.ask(&[65_300, 65_535, 0, 363]);
    assert_eq!(osns(&r.take(t0, RESEND_GAP)), vec![65_300, 65_535, 0, 363]);
}

#[test]
fn the_history_keeps_at_most_its_packet_cap() {
    let r = resender();
    let t0 = Instant::now();
    for seq in 0..(HISTORY_PACKETS as u16 + 100) {
        r.record(&packet(seq, 100), t0);
    }
    r.ask(&[0, 99, 100, HISTORY_PACKETS as u16 + 99]);
    let out = r.take(t0, RESEND_GAP);
    assert_eq!(osns(&out), vec![100, HISTORY_PACKETS as u16 + 99]);
}

#[test]
fn retransmission_stays_within_a_quarter_of_what_was_sent() {
    let r = resender();
    let t0 = Instant::now();
    // 40 packets of 1000 bytes in the last second: 10 kB to resend at most.
    for seq in 0..40 {
        r.record(&packet(seq, 1000), t0);
    }
    r.ask(&(0..40).collect::<Vec<u16>>());
    let out = r.take(t0, RESEND_GAP);
    assert_eq!(out.len(), 10);
    assert_eq!(r.counts().held, 30);
    // What was resent counts for a second: nothing more until it ages out
    // (or more is sent).
    r.ask(&[20]);
    assert!(
        r.take(t0 + Duration::from_millis(500), RESEND_GAP)
            .is_empty()
    );
    for seq in 40..44 {
        r.record(&packet(seq, 1000), t0 + Duration::from_millis(900));
    }
    r.ask(&[41]);
    assert_eq!(
        osns(&r.take(t0 + Duration::from_millis(1100), RESEND_GAP)),
        vec![41]
    );
}

#[test]
fn without_rtx_negotiated_nothing_is_kept_or_resent() {
    let r = Resender::new(MEDIA);
    let t0 = Instant::now();
    r.record(&packet(1, 1100), t0);
    r.ask(&[1]);
    assert!(r.take(t0, RESEND_GAP).is_empty());
    assert_eq!(r.counts(), Counts::default());
    // Negotiated, then not any more: what was kept goes.
    r.set_payload_type(H264, Some(RTX));
    assert_eq!(r.payload_type(H264), Some(RTX));
    r.record(&packet(2, 1100), t0);
    r.set_payload_type(H264, None);
    r.set_payload_type(H264, Some(RTX));
    r.ask(&[2]);
    assert!(r.take(t0, RESEND_GAP).is_empty());
    // A packet in a payload type with no RTX isn't resent.
    let other = super::super::rtp::encode(122, 3, 0, MEDIA, &[0; 100]);
    r.record(&other, t0);
    r.ask(&[3]);
    assert!(r.take(t0, RESEND_GAP).is_empty());
    assert_eq!(r.counts().missing, 2);
}

#[tokio::test]
async fn a_nack_wakes_the_forwarder_even_if_it_was_not_waiting() {
    let r = resender();
    for seq in 0..10 {
        r.record(&packet(seq, 200), Instant::now());
    }
    // Asked before anyone waits: the wake-up is kept.
    r.ask(&[5]);
    tokio::time::timeout(Duration::from_secs(1), r.asked())
        .await
        .expect("woken");
    assert_eq!(osns(&r.take(Instant::now(), RESEND_GAP)), vec![5]);
}

/// A probe's padding on a resending line goes on the RTX stream: its SSRC
/// and payload type, numbered with the resent packets (no number twice),
/// padding only. None for a payload type without RTX.
#[cfg(feature = "video")]
#[test]
fn padding_goes_on_the_rtx_stream_numbered_with_the_resends() {
    let r = resender();
    let t0 = Instant::now();
    let a = r.padding(H264, 90_000, 200).expect("RTX negotiated");
    let b = r.padding(H264, 90_000, 200).unwrap();
    for p in [&a, &b] {
        let d = super::super::rtp::decode(p).unwrap();
        assert_eq!((d.ssrc, d.payload_type), (r.ssrc(), RTX));
        assert!(d.padding && d.payload.is_empty(), "padding only");
    }
    let seq = |p: &Vec<u8>| u16::from_be_bytes([p[2], p[3]]);
    assert_eq!(seq(&b), seq(&a).wrapping_add(1));
    for n in 0..8 {
        r.record(&packet(n, 1100), t0);
    }
    r.ask(&[7]);
    let resent = r.take(t0, RESEND_GAP);
    assert_eq!(resent.len(), 1);
    assert_eq!(seq(&resent[0]), seq(&b).wrapping_add(1));
    assert!(r.padding(122, 90_000, 200).is_none(), "no RTX for 122");
    assert!(Resender::new(MEDIA).padding(H264, 0, 200).is_none());
}

/// A kept packet whose header runs past its end (a CSRC count of 15 in
/// 12 bytes) gives no RTX packet: a NACK for it sends nothing, and the
/// next one asked for still goes.
#[test]
fn a_kept_packet_too_short_for_its_header_is_not_resent() {
    let r = resender();
    let now = Instant::now();
    for seq in 0..8 {
        r.record(&packet(seq, 1000), now);
    }
    let mut short = packet(8, 12);
    short[0] |= 0x0f;
    r.record(&short, now);
    r.ask(&[8, 3]);
    let sent = r.take(now, RESEND_GAP);
    assert_eq!(osns(&sent), vec![3]);
    let c = r.counts();
    assert_eq!((c.asked, c.resent, c.missing, c.held), (2, 1, 0, 0));
}
