// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The bodies of OST's fuzz targets (docs/fuzzing.md). Each `fuzz_targets/`
//! binary hands libFuzzer's input to one function here, and
//! `tests/replay.rs` runs the committed seeds and regression inputs through
//! the same functions on stable Rust.
//!
//! Every target feeds input the way it arrives from the network or from
//! other people: a datagram, a Trouter frame, a message's HTML, a link, a
//! service's JSON reply. A panic, a hang or unbounded memory is a finding;
//! some targets also assert properties (SRTP round trips, tampered packets
//! failing authentication).

use std::borrow::Cow;
use std::io::Write;
use std::time::{Duration, Instant};

use base64::Engine;
use serde_json::{Value, json};
use teams_cli::api;
use teams_cli::calling;

// The desktop's link handling has no Qt in it: compile it in from
// desktop/src as it is (teams_link uses crate::link_gate).
#[allow(dead_code, unexpected_cfgs, clippy::all)]
#[path = "../../desktop/src/link_gate.rs"]
mod link_gate;
#[allow(dead_code, unexpected_cfgs, clippy::all)]
#[path = "../../desktop/src/teams_link.rs"]
mod teams_link;

/// The input as text (what isn't UTF-8 becomes U+FFFD, as a lossy
/// decoder of a network reply would leave it).
fn text(data: &[u8]) -> Cow<'_, str> {
    String::from_utf8_lossy(data)
}

/// The input as several packets: each a big-endian 16-bit length, then
/// that many bytes (the last one takes what is left).
fn packets(mut data: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    while data.len() >= 2 && out.len() < 256 {
        let n = usize::from(u16::from_be_bytes([data[0], data[1]]));
        let rest = &data[2..];
        let n = n.min(rest.len());
        out.push(&rest[..n]);
        data = &rest[n..];
    }
    out
}

fn b64(data: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(data)
}

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    e.write_all(data).expect("gzip into memory");
    e.finish().expect("gzip into memory")
}

// ---------------------------------------------------------------------------
// Calling: SDP, SRTP, STUN/TURN, RTP/RTCP/TWCC, H.264
// ---------------------------------------------------------------------------

/// SDP blobs as call invitations carry them: plain, or base64 of raw
/// DEFLATE with or without Teams' preset dictionary. Our own compressed
/// SDP must decompress to what went in.
pub fn sdp_compress(data: &[u8]) {
    use calling::sdp_compress::{compress_sdp, decompress_sdp};
    let s = text(data);
    let _ = decompress_sdp(&s);
    // Arbitrary bytes as the deflate stream itself.
    let _ = decompress_sdp(&b64(data));
    // Round trip: long enough to be compressed, starting as SDP does.
    let mut sdp = format!("v=0\r\n{s}");
    while sdp.len() < 1201 {
        sdp.push_str("a=x\r\n");
    }
    if let Ok(Some(blob)) = compress_sdp(&sdp) {
        let back = decompress_sdp(&blob).expect("our compressed SDP decompresses");
        assert_eq!(back, sdp, "SDP compression round trip");
    }
}

/// SDP offers and answers (calls, meetings, WebRTC peers) and the lines
/// read from them on their own.
pub fn sdp_parse(data: &[u8]) {
    use calling::{ice, much, sdp, srtp, twcc, webrtc_audio};
    let s = text(data);
    let _ = sdp::parse_sdp_offer(&s);
    let candidates = ice::parse_candidates_from_sdp(&s);
    let _ = ice::select_remote_candidate(&candidates);
    for kind in ["audio", "video", "applicationsharing-video"] {
        let _ = ice::parse_candidates_from_sdp_section(&s, kind);
    }
    let _ = webrtc_audio::WebRtcOffer::parse(&s);
    let _ = twcc::offered_extension_id(&s);
    let _ = much::payload_type(&s);
    for line in s.lines().take(64) {
        let _ = ice::parse_candidate(line.strip_prefix("a=candidate:").unwrap_or(line));
        let _ = srtp::parse_crypto_line(line);
        #[cfg(feature = "video")]
        let _ = calling::webrtc_video::parse_layer(line);
    }
}

/// Our keys and the peer's, made once per process at random (as a call
/// does). Packets from the network fail authentication with any keys;
/// what follows authentication is reached by the round-trip mode.
fn srtp_keys() -> &'static (
    calling::srtp::SrtpKeyingMaterial,
    calling::srtp::SrtpKeyingMaterial,
) {
    static KEYS: std::sync::OnceLock<(
        calling::srtp::SrtpKeyingMaterial,
        calling::srtp::SrtpKeyingMaterial,
    )> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| {
        let one = || {
            let mut m = calling::srtp::SrtpKeyingMaterial {
                master_key: [0; 16],
                master_salt: [0; 14],
                tag: 1,
            };
            getrandom::fill(&mut m.master_key).expect("random key");
            getrandom::fill(&mut m.master_salt).expect("random salt");
            m
        };
        (one(), one())
    })
}

/// SRTP and SRTCP from the peer. The first byte picks the mode:
/// - bit 0 clear: the rest is packets from the network, unprotected as
///   they come (bit 1: as SRTCP);
/// - bit 0 set: the rest is plain packets we protect, then unprotect on
///   the other side; what unprotects must be what was sent, and a copy
///   with one byte changed must fail authentication. Each SSRC has its
///   own sender (as a media processor forwards many senders' streams), and
///   what the receiver keeps per SSRC, dropped as `take_evicted` says, must
///   never be for more SSRCs than `MAX_STREAMS`.
pub fn srtp(data: &[u8]) {
    use calling::srtp::{MAX_STREAMS, SrtpStreams, create_context, unprotect, unprotect_rtcp};
    let Some((&mode, rest)) = data.split_first() else {
        return;
    };
    let (a, b) = srtp_keys();
    let mut rx = SrtpStreams::new(&b, &a).expect("keys");
    let rtcp = mode & 2 != 0;
    if mode & 1 == 0 {
        let mut ctx = create_context(&b, &a).expect("keys");
        for p in packets(rest) {
            if rtcp {
                let _ = rx.unprotect_rtcp(p);
                let _ = unprotect_rtcp(&mut ctx, p);
            } else {
                let _ = rx.unprotect(p);
                let _ = unprotect(&mut ctx, p);
            }
        }
        return;
    }
    let mut senders: std::collections::HashMap<u32, SrtpStreams> = Default::default();
    // The receiver's per-SSRC state, as the receive loop keeps it.
    let mut kept: std::collections::HashSet<u32> = Default::default();
    // Per SSRC, the newest RTP sequence number sent: a packet ahead of it
    // (by less than half the number space) is fresh and must open. One
    // behind it, or a repeat, may rightly be refused as a replay. A packet
    // exactly half the space ahead is ambiguous (RFC 3711's receiver takes
    // it as ahead, our sender as behind), so after one the stream's later
    // packets aren't held to opening.
    let mut newest: std::collections::HashMap<u32, u16> = Default::default();
    let mut ambiguous: std::collections::HashSet<u32> = Default::default();
    for (i, p) in packets(rest).into_iter().enumerate() {
        let at = if rtcp { 4 } else { 8 };
        let Some(s) = p.get(at..at + 4) else {
            continue;
        };
        let tx = senders
            .entry(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
            .or_insert_with(|| SrtpStreams::new(&a, &b).expect("keys"));
        let sealed = if rtcp {
            tx.protect_rtcp(p)
        } else {
            tx.protect(p)
        };
        let Ok(sealed) = sealed else {
            continue;
        };
        // One byte changed (header, payload or tag): must not authenticate.
        let mut bad = sealed.clone();
        let at = (usize::from(mode >> 2) * 31 + i * 7) % bad.len();
        bad[at] ^= 0x01 << (i % 8);
        let forged = if rtcp {
            rx.unprotect_rtcp(&bad)
        } else {
            rx.unprotect(&bad)
        };
        assert!(forged.is_err(), "a changed SRTP packet authenticated");
        let opened = if rtcp {
            rx.unprotect_rtcp(&sealed)
        } else {
            rx.unprotect(&sealed)
        };
        // SRTCP indexes only go up, so every packet is fresh; an RTP one is
        // when its sequence number is ahead of the stream's newest.
        let fresh = rtcp || {
            let ssrc = u32::from_be_bytes([p[8], p[9], p[10], p[11]]);
            let seq = u16::from_be_bytes([p[2], p[3]]);
            let ahead = match newest.get(&ssrc) {
                None => true,
                Some(&n) if seq.wrapping_sub(n) == 0x8000 => {
                    ambiguous.insert(ssrc);
                    false
                }
                Some(&n) => (1..0x8000).contains(&seq.wrapping_sub(n)),
            };
            if ahead {
                newest.insert(ssrc, seq);
            }
            ahead && !ambiguous.contains(&ssrc)
        };
        for gone in rx.take_evicted() {
            kept.remove(&gone);
        }
        match opened {
            Ok(plain) => {
                assert_eq!(plain, p, "SRTP round trip");
                if !rtcp {
                    kept.insert(u32::from_be_bytes([p[8], p[9], p[10], p[11]]));
                }
            }
            Err(e) => assert!(!fresh, "a fresh protected packet didn't open: {e:#}"),
        }
        assert!(
            rx.inbound_len() <= MAX_STREAMS,
            "SRTP streams past the limit"
        );
        assert!(
            kept.len() <= MAX_STREAMS,
            "state kept for {} SSRCs, past the SRTP streams' limit",
            kept.len()
        );
    }
}

/// The peer's ICE password, made once per process at random (as a call's).
fn ice_password() -> &'static str {
    static PWD: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    PWD.get_or_init(|| {
        let mut b = [0u8; 12];
        getrandom::fill(&mut b).expect("random password");
        b.iter().map(|x| format!("{x:02x}")).collect()
    })
}

/// STUN and TURN messages on the media socket.
pub fn stun(data: &[u8]) {
    use calling::ice;
    let _ = ice::is_stun_message(data);
    let _ = ice::is_stun_request(data);
    let _ = ice::is_stun_response(data);
    let _ = ice::username(data);
    let _ = ice::check_is_from(data, "ufrag");
    let _ = ice::get_transaction_id(data);
    let _ = ice::parse_binding_response(data);
    let _ = ice::verify_message_integrity(data, ice_password().as_bytes());
    calling::turn::fuzzing::turn_message(data);
}

/// RTP from the peer: the header, its extensions, Teams' H.264 metadata,
/// the TWCC sequence number and x-much2 (multiplexed audio) payloads.
pub fn rtp(data: &[u8]) {
    use calling::{much, rtcp, rtp, twcc};
    let _ = rtcp::is_rtcp_packet(data);
    let _ = rtp::full_header_len(data);
    let _ = rtp::extension_elements(data);
    let _ = rtp::h264_metadata(data);
    let _ = twcc::sequence_number(data, twcc::EXTENSION_ID);
    if let Ok(p) = rtp::decode(data) {
        let _ = much::parse(&p.payload);
    }
    let _ = much::parse(data);
}

/// RTCP from the peer (compound packets, transport-wide congestion control
/// feedback) and the send-side estimator reading it. The first byte is how
/// many packets we sent before it arrived.
pub fn rtcp(data: &[u8]) {
    use calling::{rtcp, rtp, send_bwe, twcc};
    let Some((&sent, rest)) = data.split_first() else {
        return;
    };
    let _ = rtcp::parse_rtcp(rest);
    let _ = send_bwe::feedback_packets(rest);
    // The statuses read from one compound packet are bounded by the limit
    // given (the send history's size), all its reports together.
    for max in [usize::from(sent), usize::from(u16::MAX)] {
        let read: usize = send_bwe::feedback_reports(rest, max)
            .iter()
            .map(|r| r.count)
            .sum();
        assert!(read <= max, "{read} statuses read with a limit of {max}");
    }
    let mut side = send_bwe::SendSide::new(twcc::EXTENSION_ID);
    let start = Instant::now();
    for seq in 0..u16::from(sent) {
        let mut p = rtp::encode(96, seq, u32::from(seq) * 3000, 1, &[0; 100]);
        side.stamp(&mut p, start + Duration::from_millis(u64::from(seq) * 5));
    }
    let at = start + Duration::from_millis(u64::from(sent) * 5 + 50);
    for (i, p) in packets(rest).into_iter().enumerate() {
        let _ = side.on_rtcp(p, at + Duration::from_millis(i as u64 * 20));
    }
}

/// Transport-wide sequence numbers from the peer, recorded and reported
/// back as TWCC feedback. Five bytes per packet: the sequence number, its
/// arrival in 0.1 ms after the one before, and whether a report goes out
/// after it (bit 0).
pub fn twcc_recorder(data: &[u8]) {
    use calling::{send_bwe, twcc};
    let mut rec = twcc::Recorder::new();
    let mut at = Instant::now();
    for c in data.chunks_exact(5).take(4096) {
        let seq = u16::from_be_bytes([c[0], c[1]]);
        at += Duration::from_micros(u64::from(u16::from_be_bytes([c[2], c[3]])) * 100);
        rec.record(seq, at);
        if c[4] & 1 != 0
            && let Some(fb) = rec.feedback(0x1111, 0x2222)
        {
            let _ = send_bwe::feedback_packets(&fb);
        }
    }
    if let Some(fb) = rec.feedback(0x1111, 0x2222) {
        let _ = send_bwe::feedback_packets(&fb);
    }
}

/// H.264 RTP payloads (single NAL, FU-A fragments) reassembled by the
/// calling stack's depacketizer. Each packet's first byte is its marker
/// bit (bit 0); the rest is the payload.
pub fn h264_fua(data: &[u8]) {
    let mut d = calling::video::VideoDepacketizer::new();
    for p in packets(data) {
        if let Some((&flags, payload)) = p.split_first() {
            let _ = d.depacketize(payload, flags & 1 != 0);
        }
    }
}

/// H.264 RTP payloads (single NAL, STAP-A, FU-A) put back in order and
/// reassembled into access units by the desktop's video receiver. Each
/// packet's first byte: bit 0 the marker, bit 1 skip a sequence number (a
/// loss), bit 2 a new timestamp, bit 3 the sequence number goes back by
/// three (out of order, or late), bit 4 another sender (SSRC), bit 5 a jump
/// of 70 (past the reorder buffer's wait).
#[cfg(feature = "video")]
pub fn h264_depacketizer(data: &[u8]) {
    use calling::webrtc_video::{Depacketizer, Reorder, VideoPacket};
    let mut reorder = Reorder::default();
    let mut d = Depacketizer::default();
    let (mut seq, mut timestamp, mut ssrc) = (0u16, 0u32, 1u32);
    let mut ordered = Vec::new();
    for p in packets(data) {
        let Some((&flags, payload)) = p.split_first() else {
            continue;
        };
        seq = seq.wrapping_add(if flags & 2 != 0 { 2 } else { 1 });
        if flags & 8 != 0 {
            seq = seq.wrapping_sub(3);
        }
        if flags & 32 != 0 {
            seq = seq.wrapping_add(70);
        }
        if flags & 4 != 0 {
            timestamp = timestamp.wrapping_add(3000);
        }
        if flags & 16 != 0 {
            ssrc ^= 3;
        }
        reorder.push(
            VideoPacket {
                payload: payload.to_vec(),
                marker: flags & 1 != 0,
                seq,
                timestamp,
                ssrc,
            },
            &mut ordered,
        );
        for p in ordered.drain(..) {
            let _ = d.push(&p);
        }
    }
}

/// A received H.264 stream (Annex B, as the depacketizer hands it on)
/// through the GPU decoder's parsers: the parameter sets kept by id, each
/// slice header read against the ones it names.
#[cfg(all(feature = "video", target_os = "linux"))]
pub fn h264_headers(data: &[u8]) {
    calling::vaapi_h264_dec::fuzzing::headers(data);
}

/// Call signalling JSON (invitations, callbacks, re-offers, transfers,
/// parks) as Trouter delivers it.
pub fn call_signaling(data: &[u8]) {
    use calling::incoming;
    let s = text(data);
    let _ = calling::parse_call_notification(&s);
    let _ = incoming::IncomingCall::parse(&s);
    let _ = incoming::reoffer_reply(&s);
    let _ = incoming::park_pickup_code(&s);
    let _ = incoming::end_sender(&s);
    let _ = incoming::replacement_invitation(&s);
    let _ = incoming::transfer_request(&s);
    let _ = incoming::transfer_outcome(&s);
}

// ---------------------------------------------------------------------------
// Trouter
// ---------------------------------------------------------------------------

/// Trouter socket frames: the `3:::` data frame decoded once (the body,
/// plain or base64 + gzip, top-level or under `data`), chat events in it
/// (`chat_event_json`, with `cp`/`gp` wrappers), call payloads and the
/// replies they get. The input goes in as a whole frame, as a data frame's
/// payload, as a decoded body, and as the gzip and base64 layers.
pub fn trouter_frame(data: &[u8]) {
    use teams_cli::trouter::{self, fuzzing};
    let s = text(data);
    fuzzing::frame(&s);
    fuzzing::frame(&format!("3:::{s}"));
    fuzzing::chat_event(&s);
    fuzzing::gunzip(&s);
    let _ = trouter::unwrap_call_payload(&s);
    // Arbitrary bytes where the gzip stream goes, and arbitrary text inside
    // a valid one.
    for body in [b64(data), b64(&gzip(data))] {
        fuzzing::gunzip(&body);
        let frame = json!({
            "id": 1,
            "method": "POST",
            "url": "https://trouter.example/v4/f/x/messaging",
            "headers": { "X-Microsoft-Skype-Content-Encoding": "gzip" },
            "body": body,
        });
        fuzzing::frame(&format!("3:::{frame}"));
        let wrapped = json!({ "evt": 1, "cp": body }).to_string();
        let _ = trouter::unwrap_call_payload(&wrapped);
        fuzzing::chat_event(&wrapped);
        let frame = json!({ "url": "https://x/", "body": wrapped });
        fuzzing::frame(&format!("3:::{frame}"));
    }
}

// ---------------------------------------------------------------------------
// Messages, cards, links
// ---------------------------------------------------------------------------

/// What the one sanitizer for HTML from outside (`teams_cli::html_safe`)
/// may write, checked on every output: only the policy's tags, each
/// attribute one it keeps, written as ` name="value"`, links only to web,
/// mail and phone addresses, pictures only as raster `data:` images, no
/// `url()` or script anywhere in a tag; tags balanced; and sanitizing the
/// output again changes nothing.
fn check_safe_html(out: &str, policy: &teams_cli::html_safe::Policy) {
    const ATTRS: [&str; 33] = [
        "href", "src", "style", "class", "id", "name", "title", "alt", "dir", "lang", "align",
        "valign", "width", "height", "border", "cellpadding", "cellspacing", "colspan", "rowspan",
        "span", "start", "value", "type", "color", "bgcolor", "face", "size", "nowrap", "target",
        "rel", "itemtype", "itemid", "data-",
    ];
    let mut open: Vec<String> = Vec::new();
    for (i, chunk) in out.split('<').enumerate() {
        if i == 0 {
            assert!(!chunk.contains('>'), "stray > in {out:?}");
            continue;
        }
        let (tag, after) = chunk.split_once('>').unwrap_or_else(|| panic!("unclosed tag in {out:?}"));
        assert!(!after.contains('>'), "stray > in {out:?}");
        if let Some(name) = tag.strip_prefix('/') {
            assert_eq!(open.pop().as_deref(), Some(name), "unbalanced {out:?}");
            continue;
        }
        let name: String = tag.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        assert!(policy.tags().contains(&name.as_str()), "tag {name:?} in {out:?}");
        let mut rest = &tag[name.len()..];
        while !rest.is_empty() {
            let r = rest.strip_prefix(' ').unwrap_or_else(|| panic!("attribute syntax in {tag:?}"));
            let (attr, r) = r.split_once("=\"").unwrap_or_else(|| panic!("attribute syntax in {tag:?}"));
            let (value, r) = r.split_once('"').unwrap_or_else(|| panic!("attribute syntax in {tag:?}"));
            assert!(
                ATTRS.contains(&attr) || attr.starts_with("data-"),
                "attribute {attr:?} in {tag:?}"
            );
            match attr {
                "href" => assert!(teams_cli::html_safe::link_ok(&value.replace("&amp;", "&")), "href {value:?}"),
                "src" => assert!(
                    name == "img"
                        && ["png", "jpeg", "jpg", "gif", "webp", "bmp"]
                            .iter()
                            .any(|k| value.starts_with(&format!("data:image/{k};base64,"))),
                    "src {value:?}"
                ),
                "style" => {
                    let v = value.to_ascii_lowercase();
                    for bad in ["url", "image", "expression", "\\", "/", "@"] {
                        assert!(!v.contains(bad), "{bad} in style {value:?}");
                    }
                }
                _ => {}
            }
            rest = r;
        }
        if !["br", "hr", "img", "col"].contains(&name.as_str()) {
            open.push(name);
        }
    }
    assert!(open.is_empty(), "unclosed {open:?} in {out:?}");
    assert_eq!(
        teams_cli::html_safe::sanitize_with(out, policy),
        out,
        "not idempotent"
    );
}

/// HTML from other people: the one sanitizer for HTML from outside
/// (`html_safe`, both policies, checked by `check_safe_html`) and its
/// text; the message sanitizer (`sanitize_core` through every entry point,
/// with and without picture markers), `strip_html`, a meeting's body
/// (`body_for_display`), link previews and reader text.
pub fn html_sanitizer(data: &[u8]) {
    use api::{messages, reader_text, url_preview};
    use calling::meeting_info;
    use teams_cli::html_safe;
    let s = text(data);
    check_safe_html(&html_safe::sanitize(&s), &html_safe::RICH);
    check_safe_html(&html_safe::sanitize_card(&s), &html_safe::CARD);
    let _ = html_safe::text(&s);
    let _ = messages::sanitize_html(&s);
    let _ = messages::sanitize_html_marking(&s, &["0".to_string(), "1".to_string()]);
    let _ = messages::sanitize_note_html(&s);
    let _ = messages::swift_payload(&s);
    let _ = api::strip_html(&s);
    let _ = meeting_info::body_for_display(&s);
    let _ = meeting_info::text_content(&s);
    let _ = meeting_info::copy_join_info(&s, "https://teams.microsoft.com/l/meetup-join/x");
    let _ = url_preview::first_link(&s);
    let _ = url_preview::unescape(&s);
    let _ = url_preview::from_message(None, &s);
    for kind in ["RichText/Html", "RichText/Media_Card"] {
        let _ = reader_text::reader_html(&s, kind, &[]);
    }
    // As a whole message from someone else (pictures marked, mentions).
    let m = json!({
        "id": "1",
        "messagetype": "RichText/Html",
        "content": s,
        "from": "https://x/contacts/8:orgid:other",
        "imdisplayname": "Other",
        "originalarrivaltime": "2026-01-01T00:00:00.000Z",
        "properties": { "mentions": "[{\"itemid\":\"0\",\"mri\":\"8:orgid:me\"}]" },
    });
    let _ = messages::message_view(&m, "8:orgid:me", "Me");
}

/// A chat service message as JSON (what `message_view` reads: content,
/// properties, cards, files, mentions, emotions).
pub fn chat_message(data: &[u8]) {
    let Ok(v) = serde_json::from_slice::<Value>(data) else {
        return;
    };
    let _ = api::messages::message_view(&v, "8:orgid:me", "Me");
    let _ = api::messages::message_view(&v, "", "");
}

/// Adaptive Cards and other cards from bots and apps: a message's cards
/// (SWIFT and `properties.cards`), their reader text, a bot's invoke reply
/// and the values an action sends back.
pub fn adaptive_card(data: &[u8]) {
    use api::{bot_invoke, messages, reader_text, url_preview};
    let Ok(v) = serde_json::from_slice::<Value>(data) else {
        return;
    };
    let _ = messages::swift_cards(&v);
    let _ = messages::property_cards(Some(&v));
    let _ = messages::on_behalf_of_name(Some(&v));
    for kind in [
        "application/vnd.microsoft.card.adaptive",
        "application/vnd.microsoft.teams.card.o365connector",
        "application/vnd.microsoft.card.hero",
        "application/vnd.microsoft.card.thumbnail",
        "application/vnd.microsoft.card.signin",
    ] {
        let _ = reader_text::card_text(kind, &v);
        let cards = [(kind.to_string(), v.clone())];
        let _ = reader_text::reader_html(
            r#"<span itemid="1"><span></span></span>"#,
            "RichText/Html",
            &cards,
        );
    }
    let _ = bot_invoke::outcome(&v);
    let inputs = v.get("inputs").cloned().unwrap_or(Value::Null);
    let action = v.get("action").unwrap_or(&v);
    let _ = bot_invoke::submit_value(action, &inputs);
    let _ = bot_invoke::execute_value(action, &inputs, false);
    let _ = bot_invoke::message_back(action, &inputs);
    let _ = bot_invoke::is_invoke_submit(&v);
    let _ = url_preview::from_message(Some(&v), "");
}

/// The percent-decoding helpers (`teams_cli::text`, which every module
/// that decodes addresses uses) and the code reading addresses from the
/// network with them (SharePoint and OneDrive URLs, SWIFT card payloads,
/// meeting links, Teams links, `file://` links). Text without escapes
/// decodes to itself, and the strict decoder agrees with the lenient one
/// whenever it succeeds.
pub fn percent_decode(data: &[u8]) {
    use api::{cloud_attach, copy_jobs, knowledge_agent, messages, personal_files, quick_access};
    use teams_cli::text as t;
    let s = text(data);
    let s = s.as_ref();
    let lenient = t::percent_decode(s);
    if !s.contains('%') {
        assert_eq!(lenient, s, "text without escapes changed");
    }
    if let Some(strict) = t::percent_decode_strict(s) {
        assert_eq!(strict, lenient, "strict and lenient decoders disagree");
    }
    for max in [0, 1, 2, 3, 7, 20, s.len().saturating_sub(1)] {
        let cut = t::truncate_utf8(s, max);
        assert!(cut.len() <= max && s.starts_with(cut));
    }
    let _ = cloud_attach::site_and_path(s);
    let _ = cloud_attach::site_and_path(&format!("https://x-my.sharepoint.com/{s}"));
    let _ = copy_jobs::folder_url(s);
    for encode in [false, true] {
        let item = json!({
            "name": "f",
            "sharepointIds": { "siteUrl": "https://x.sharepoint.com/sites/a" },
            "parentReference": { "path": format!("/drive/root:{s}") },
        });
        let _ = personal_files::object_url(&item, encode);
    }
    let drive = json!({ "webUrl": format!("https://x.sharepoint.com/{s}") });
    let _ = knowledge_agent::Scope::from_graph(&drive, &json!({}));
    let pinned = json!({ "d": { "GetItemsBy": { "results": [
        { "listUrl": s, "listId": "1", "siteUrl": "https://x.sharepoint.com", "title": "t" }
    ] } } });
    let _ = quick_access::parse(&pinned, &json!({}));
    let _ = messages::swift_payload(&format!(r#"<URIObject type="SWIFT.1">{s}</URIObject>"#));
    for base in [
        "https://teams.microsoft.com/l/meetup-join/",
        "https://teams.microsoft.com/meet/",
    ] {
        let _ = calling::outgoing::MeetingLink::parse_join(&format!("{base}{s}"));
    }
    let _ = calling::outgoing::MeetingLink::parse_join(s);
    let _ = teams_link::parse(&format!("msteams:/l/chat/0/0?users={s}"));
    let _ = link_gate::local_path(&format!("file://{s}"), &[]);
    let _ = link_gate::file_url_to_path(&format!("file://{s}"));
    let _ = link_gate::file_url_to_path(s);
}

/// Teams links (deep links from messages, the command line and the
/// desktop's URL handler) and the link gate deciding what OST opens.
pub fn teams_link(data: &[u8]) {
    let s = text(data);
    let s = s.as_ref();
    if let Some(link) = teams_link::parse(s) {
        let _ = link.to_json();
    }
    let _ = teams_link::looks_like_link(s);
    let _ = link_gate::scheme(s);
    let _ = link_gate::classify(s);
    let href = link_gate::link_href(s);
    assert!(
        !href.contains(['"', '<', '>', '\'']),
        "link_href left a quote or angle bracket: {href:?}"
    );
    let _ = link_gate::refusal_note(s);
    let _ = link_gate::schemes_in(s);
    let _ = link_gate::xdg_download_dir(s, std::path::Path::new("/home/u"));
    for base in [
        "https://teams.microsoft.com/l/",
        "msteams:/l/",
        "https://teams.live.com/l/",
    ] {
        if let Some(link) = teams_link::parse(&format!("{base}{s}")) {
            let _ = link.to_json();
        }
    }
}

// ---------------------------------------------------------------------------
// Calendar, redaction
// ---------------------------------------------------------------------------

/// Calendar replies (the middle tier's events, Outlook's OWS/EWS schedule
/// and groups, Graph events, meeting links) and the ids read from them.
pub fn calendar(data: &[u8]) {
    use api::calendar::fuzzing;
    fuzzing::parse_ids(&text(data));
    if let Ok(v) = serde_json::from_slice::<Value>(data) {
        fuzzing::parse_replies(&v);
        // The same items where each reply keeps its list.
        for key in ["value", "Body", "threads", "events", "Items"] {
            let mut wrapped = serde_json::Map::new();
            wrapped.insert(key.to_string(), v.clone());
            fuzzing::parse_replies(&Value::Object(wrapped));
        }
    }
}

/// Log redaction, on whatever reaches a log line (service replies, URLs,
/// headers): it must never panic.
pub fn redact(data: &[u8]) {
    use teams_cli::redact::{Level, redact};
    let s = text(data);
    let _ = redact(&s, Level::Secrets);
    let _ = redact(&s, Level::Personal);
}

/// A USB camera's MJPEG frame: the header parser of the GPU decoder
/// (`decode` opens the GPU first, so it is fuzzed on its own).
#[cfg(all(feature = "video", target_os = "linux"))]
pub fn mjpeg_headers(data: &[u8]) {
    calling::vaapi_jpeg::fuzzing::jpeg_headers(data);
}

/// A meeting's data channel packets put back together into messages
/// (`calling/datapacket.rs`). Each packet's first byte is how long after
/// the one before it came, in 100 ms. The limits are small, so short
/// inputs reach them: what waits must never pass them, per sender or in
/// all, nor wait past the expiry.
pub fn data_packets(data: &[u8]) {
    use calling::datapacket::{Depacketizer, Limits};
    let limits = Limits {
        per_sender: 600,
        total: 1500,
        expiry: Duration::from_secs(5),
    };
    let mut d = Depacketizer::with_limits(limits);
    let mut now = Instant::now();
    for p in packets(data) {
        let Some((&step, packet)) = p.split_first() else {
            continue;
        };
        now += Duration::from_millis(u64::from(step) * 100);
        let _ = d.push_at(packet, now);
        assert!(
            d.pending_bytes() <= limits.total,
            "{} bytes wait, past the total",
            d.pending_bytes()
        );
        if let Some(s) = packet.get(6..10) {
            let source = u32::from_be_bytes([s[0], s[1], s[2], s[3]]);
            assert!(
                d.pending_bytes_from(source) <= limits.per_sender,
                "{} bytes wait from one sender",
                d.pending_bytes_from(source)
            );
        }
        assert!(
            d.oldest_pending(now).is_none_or(|age| age <= limits.expiry),
            "a message waits past the expiry"
        );
    }
}

/// A target's name and body.
pub type Target = (&'static str, fn(&[u8]));

/// Every target by name, as `fuzz_targets/` names them (the replay test
/// runs each one's seeds and regression inputs).
pub fn targets() -> Vec<Target> {
    let mut all = TARGETS.to_vec();
    #[cfg(feature = "video")]
    all.push(("h264_depacketizer", h264_depacketizer));
    #[cfg(all(feature = "video", target_os = "linux"))]
    all.push(("h264_headers", h264_headers));
    #[cfg(all(feature = "video", target_os = "linux"))]
    all.push(("mjpeg_headers", mjpeg_headers));
    all
}

const TARGETS: &[Target] = &[
    ("sdp_compress", sdp_compress),
    ("sdp_parse", sdp_parse),
    ("srtp", srtp),
    ("stun", stun),
    ("rtp", rtp),
    ("rtcp", rtcp),
    ("twcc_recorder", twcc_recorder),
    ("data_packets", data_packets),
    ("h264_fua", h264_fua),
    ("call_signaling", call_signaling),
    ("trouter_frame", trouter_frame),
    ("html_sanitizer", html_sanitizer),
    ("chat_message", chat_message),
    ("adaptive_card", adaptive_card),
    ("percent_decode", percent_decode),
    ("teams_link", teams_link),
    ("calendar", calendar),
    ("redact", redact),
];
