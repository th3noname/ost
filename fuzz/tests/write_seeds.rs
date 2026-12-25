// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Writes the binary seeds (`fuzz/seeds/<target>/builder-*`) from the
//! packet builders OST's own unit tests use as fixtures: STUN requests and
//! responses, RTP with extensions, RTCP reports and TWCC feedback, H.264
//! packetized as Teams sends it, SRTP packets as sent, generated SDP.
//! The text seeds come from the unit tests' literals
//! (`fuzz/seeds_from_tests.py`). Run it after changing a builder:
//!
//! `cargo test --manifest-path fuzz/Cargo.toml --test write_seeds -- --ignored`

use std::net::SocketAddr;
use std::path::Path;
use std::time::Instant;

use teams_cli::calling::{
    datapacket, ice, rtcp, rtp, sdp, sdp_compress, send_bwe, srtp, twcc, video,
};

fn write(target: &str, name: &str, data: &[u8]) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("seeds")
        .join(target);
    std::fs::create_dir_all(&dir).expect("seed dir");
    std::fs::write(dir.join(format!("builder-{name}")), data).expect("write seed");
}

/// Packets framed as the targets read them: a 16-bit length before each.
fn framed<'a>(packets: impl IntoIterator<Item = &'a [u8]>) -> Vec<u8> {
    let mut out = Vec::new();
    for p in packets {
        out.extend_from_slice(&(p.len() as u16).to_be_bytes());
        out.extend_from_slice(p);
    }
    out
}

/// A target's mode byte, then its input.
fn with_mode(mode: u8, rest: &[u8]) -> Vec<u8> {
    let mut out = vec![mode];
    out.extend_from_slice(rest);
    out
}

/// Keys made at random, as a call's are.
fn keys() -> srtp::SrtpKeyingMaterial {
    let mut m = srtp::SrtpKeyingMaterial {
        master_key: [0; 16],
        master_salt: [0; 14],
        tag: 1,
    };
    getrandom::fill(&mut m.master_key).expect("random key");
    getrandom::fill(&mut m.master_salt).expect("random salt");
    m
}

fn av_offer() -> String {
    let addr: SocketAddr = "192.168.1.100:20000".parse().unwrap();
    let candidates = ice::gather_host_candidates(addr);
    sdp::generate_av_sdp_offer(&sdp::AvSdpParams {
        local_ip: "192.168.1.100",
        audio_port: 20000,
        video_port: 20002,
        audio_ufrag: "auFr",
        audio_pwd: "audioPassword123456789==",
        video_ufrag: "viFr",
        video_pwd: "videoPassword123456789==",
        audio_candidates: &candidates,
        video_candidates: &candidates,
        video_ssrc_base: 1000,
        audio_ssrc: 2000,
    })
    .sdp
}

#[test]
#[ignore = "writes fuzz/seeds; run by hand"]
fn write_builder_seeds() {
    // SDP: a generated audio/video offer, plain and compressed.
    let offer = av_offer();
    write("sdp_parse", "av-offer", offer.as_bytes());
    write("sdp_compress", "av-offer", offer.as_bytes());
    if let Ok(Some(blob)) = sdp_compress::compress_sdp(&offer) {
        write("sdp_compress", "av-offer-compressed", blob.as_bytes());
        write("sdp_parse", "av-offer-compressed", blob.as_bytes());
    }

    // STUN: binding requests (plain and ICE), responses with and without
    // MESSAGE-INTEGRITY.
    let txn = [0x42u8; 12];
    let addr: SocketAddr = "203.0.113.5:3478".parse().unwrap();
    let addr6: SocketAddr = "[2001:db8::1]:3478".parse().unwrap();
    // A password made at random, as a call's is.
    let mut pwd = [0u8; 12];
    getrandom::fill(&mut pwd).expect("random password");
    let pwd: String = pwd.iter().map(|x| format!("{x:02x}")).collect();
    let stun: [(&str, Vec<u8>); 5] = [
        ("binding-request", ice::build_stun_binding_request(&txn)),
        (
            "ice-request",
            ice::build_ice_binding_request(&txn, "ufrag:local", pwd.as_bytes(), 1, true, 7),
        ),
        ("response", ice::build_binding_response(&txn, addr, None)),
        (
            "response-integrity",
            ice::build_binding_response(&txn, addr, Some(pwd.as_bytes())),
        ),
        (
            "response-v6",
            ice::build_binding_response(&txn, addr6, None),
        ),
    ];
    for (name, p) in &stun {
        write("stun", name, p);
    }

    // RTP: plain, with a TWCC extension, with Teams' one-byte extensions.
    let plain = rtp::encode(0, 1, 160, 0x1234, &[0xff; 160]);
    let mut twcc_rtp = rtp::encode(96, 2, 3000, 0x1234, &[0; 100]);
    send_bwe::add_extension(&mut twcc_rtp, twcc::EXTENSION_ID, 77);
    let ext = rtp::encode_with_extensions(
        96,
        3,
        6000,
        0x1234,
        &[(1, &[0x80][..]), (3, &[1, 2, 3][..])],
        &[0x65, 0x88],
    );
    for (name, p) in [("plain", &plain), ("twcc", &twcc_rtp), ("extensions", &ext)] {
        write("rtp", name, p);
    }

    // H.264 packetized as OST sends it (PACSI, single NAL, FU-A).
    let mut pk = video::VideoPacketizer::new(0x5678);
    let mut frame = video::generate_black_iframe();
    frame.push([vec![0x65], vec![0xab; 3000]].concat());
    let rtp_packets = pk.packetize_frame(&frame);
    write("rtp", "h264", &rtp_packets[0]);
    let mut fua = Vec::new();
    let mut depack = Vec::new();
    for p in &rtp_packets {
        let decoded = rtp::decode(p).expect("our RTP decodes");
        let mut one = vec![u8::from(decoded.marker)];
        one.extend_from_slice(&decoded.payload);
        fua.push(one.clone());
        one[0] |= 4; // a new picture where it starts
        depack.push(one);
    }
    write(
        "h264_fua",
        "black-iframe",
        &framed(fua.iter().map(Vec::as_slice)),
    );
    write(
        "h264_depacketizer",
        "black-iframe",
        &framed(depack.iter().map(Vec::as_slice)),
    );

    // MJPEG: the JPEGs the GPU decoder's unit tests parse (a camera's
    // 4:2:0, ffmpeg's 4:2:2, a greyscale one).
    let testdata = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/calling/testdata");
    for (name, file) in [
        ("yuv420", "test96x64_420.jpg"),
        ("yuv422", "test96x64_422.jpg"),
        ("grey", "grey16x8.jpg"),
        ("colour", "colour17x9.jpg"),
    ] {
        write(
            "mjpeg_headers",
            name,
            &std::fs::read(testdata.join(file)).expect("test JPEG"),
        );
    }

    // RTCP: sender and receiver reports, TWCC feedback (after 20 sent).
    let send = rtcp::RtpSendStats {
        packets_sent: 10,
        bytes_sent: 1600,
        ssrc: 0x1234,
        last_rtp_timestamp: 1600,
    };
    let mut recv = rtcp::RtpRecvStats::default();
    recv.packets_received = 10;
    recv.highest_seq = 10;
    let sr = rtcp::build_sender_report(&send, &recv, 0x5678, "ost@fuzz");
    let rr = rtcp::build_receiver_report(0x1234, &recv, 0x5678, "ost@fuzz");
    let mut rec = twcc::Recorder::new();
    let start = Instant::now();
    for (i, seq) in [0u16, 1, 2, 4, 5, 9, 10, 11, 12, 19]
        .into_iter()
        .enumerate()
    {
        rec.record(seq, start + std::time::Duration::from_millis(i as u64 * 7));
    }
    let fb = rec.feedback(0x1111, 0x2222).expect("feedback");
    for (name, p) in [("sr", &sr), ("rr", &rr), ("twcc", &fb)] {
        write("rtcp", name, &with_mode(20, p));
    }
    write(
        "rtcp",
        "compound",
        &with_mode(20, &framed([sr.as_slice(), fb.as_slice()])),
    );

    // TWCC recorder: sequence numbers in order, with a gap and a wrap.
    let mut recs = Vec::new();
    for (seq, dt, report) in [
        (65530u16, 0u16, 0u8),
        (65531, 50, 0),
        (65533, 50, 1),
        (65535, 70, 0),
        (0, 40, 0),
        (3, 90, 1),
        (2, 10, 1),
    ] {
        recs.extend_from_slice(&seq.to_be_bytes());
        recs.extend_from_slice(&dt.to_be_bytes());
        recs.push(report);
    }
    write("twcc_recorder", "wrap", &recs);

    // A meeting's data channel: each packet after its delay (100 ms
    // units). A message in three pieces; several senders' unfinished
    // messages past the target's limits; pieces too far apart.
    let piece = |id: u8, seq: u16, source: u32, left: u8, len: usize| {
        let mut p = datapacket::packetize(id, seq, source, &[], &vec![b'x'; len]);
        p[5] = left;
        if seq > 0 {
            p[2] &= 0x7f;
        }
        p
    };
    let delayed = |step: u8, p: Vec<u8>| [vec![step], p].concat();
    let three: Vec<Vec<u8>> = (0..3u8)
        .map(|i| delayed(1, piece(24, u16::from(i), 7, 2 - i, 20)))
        .collect();
    write(
        "data_packets",
        "three-pieces",
        &framed(three.iter().map(Vec::as_slice)),
    );
    let mut many = Vec::new();
    for id in 0..8u8 {
        for i in 0..4u8 {
            many.push(delayed(
                0,
                piece(id, u16::from(i), 100 + u32::from(id % 3), 9, 150),
            ));
        }
    }
    write(
        "data_packets",
        "many-senders",
        &framed(many.iter().map(Vec::as_slice)),
    );
    let slow = [
        delayed(0, piece(3, 0, 9, 2, 10)),
        delayed(60, piece(3, 1, 9, 1, 10)),
    ];
    write(
        "data_packets",
        "too-slow",
        &framed(slow.iter().map(Vec::as_slice)),
    );

    // SRTP: protected packets (mode 0, as received; the keys are random, as
    // the target's are, so they exercise what comes before authentication),
    // and plain packets to protect and open again (mode 1).
    let mut tx = srtp::SrtpStreams::new(&keys(), &keys()).unwrap();
    let sealed: Vec<Vec<u8>> = [&plain, &twcc_rtp, &ext, &rtp_packets[1]]
        .into_iter()
        .map(|p| tx.protect(p).unwrap())
        .collect();
    write(
        "srtp",
        "srtp-in",
        &with_mode(0, &framed(sealed.iter().map(Vec::as_slice))),
    );
    let sealed_rtcp: Vec<Vec<u8>> = [&sr, &rr]
        .into_iter()
        .map(|p| tx.protect_rtcp(p).unwrap())
        .collect();
    write(
        "srtp",
        "srtcp-in",
        &with_mode(2, &framed(sealed_rtcp.iter().map(Vec::as_slice))),
    );
    write(
        "srtp",
        "rtp-round-trip",
        &with_mode(
            1,
            &framed([plain.as_slice(), twcc_rtp.as_slice(), ext.as_slice()]),
        ),
    );
    // More SSRCs than the receiver keeps SRTP streams for: the oldest are
    // evicted, and what is kept per SSRC goes with them.
    let many: Vec<Vec<u8>> = (1..=3 * srtp::MAX_STREAMS as u32)
        .map(|ssrc| rtp::encode(111, 1, 0, ssrc, &[0; 4]))
        .collect();
    write(
        "srtp",
        "rtp-many-ssrcs",
        &with_mode(1, &framed(many.iter().map(Vec::as_slice))),
    );
    write(
        "srtp",
        "rtcp-round-trip",
        &with_mode(3, &framed([sr.as_slice(), rr.as_slice(), fb.as_slice()])),
    );
}
