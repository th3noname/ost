// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Audio with WebRTC peers: ICE (controlled) + DTLS-SRTP + PCMU on one
//! bundled UDP socket.
//!
//! Teams web (and other WebRTC clients) offer media secured with DTLS-SRTP
//! (`a=fingerprint`, `a=setup:actpass`) and no SDES `a=crypto` lines. We
//! answer `a=setup:active`, run the DTLS handshake as the client once ICE has
//! found the peer, and derive the SRTP keys from the handshake (RFC 5764).
//!
//! One task owns the socket's receive side and demultiplexes by first byte
//! (RFC 7983): STUN (0-3) is answered or matched, DTLS (20-63) feeds the
//! handshake, RTP/RTCP (128-191) is decrypted and played.
//!
//! Our candidates are a host one, a server-reflexive one and a relay one
//! on Teams' relays (super::relays). Everything goes through the call's
//! [`MediaSocket`]: when ICE's path runs from our relay candidate, through
//! the TURN allocation (kept alive for the call and released after it).

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use openssl::asn1::Asn1Time;
use openssl::bn::{BigNum, MsbOption};
use openssl::ec::{EcGroup, EcKey};
use openssl::hash::MessageDigest;
use openssl::nid::Nid;
use openssl::pkey::{PKey, Private};
use openssl::ssl::{HandshakeError, SslContext, SslMethod, SslVerifyMode};
use openssl::x509::{X509, X509NameBuilder};
use tokio::net::UdpSocket;
use tokio::sync::{Mutex, mpsc};

use super::media_socket::{MediaSocket, Route};
use super::{ice, rtp, srtp};

#[cfg(feature = "audio")]
use super::audio;

/// RTP payload type for PCMU.
const PT_PCMU: u8 = 0;
/// Teams' session-level SDP attribute for an end-to-end encrypted 1:1
/// call: its offers and answers carry it while the user's End-to-end
/// encrypted calls setting is on (captured from Teams desktop 2026-11-17).
pub const E2EE_ATTRIBUTE: &str = "a=x-e2ee";
/// Your End-to-end encrypted calls setting, as last read.
static PREFER_E2EE: AtomicBool = AtomicBool::new(false);

/// Set from your End-to-end encrypted calls setting (Teams' account config
/// `preferE2EEncryption`): 1:1 offers and answers then ask for E2EE.
pub fn set_prefer_e2ee(on: bool) {
    PREFER_E2EE.store(on, Ordering::Relaxed);
}

/// Whether 1:1 offers ask for E2EE.
pub fn prefers_e2ee() -> bool {
    PREFER_E2EE.load(Ordering::Relaxed)
}

/// The session-level lines our 1:1 SDP adds for E2EE: for an offer when
/// we prefer it; for an answer when the offer asked too.
fn e2ee_line(offer: Option<&WebRtcOffer>) -> &'static str {
    if prefers_e2ee() && offer.is_none_or(|o| o.e2ee) {
        "a=x-e2ee\r\n"
    } else {
        ""
    }
}
/// Our H.264 payload type when we offer video.
const PT_H264_OFFER: u8 = 107;
/// What a meeting asks of a stream we send: (its stream id, its layers
/// as `vdclc` writes them).
#[cfg(feature = "video")]
type VideoControl = dyn Fn(i64, &[String]) + Send + Sync;

/// The H.264 payload type we offer for screen sharing (its own, so the
/// two video streams can be told apart).
const PT_H264_SHARE_OFFER: u8 = 102;
/// The RTX payload types we offer for the camera's H.264 (Teams' own
/// number for it) and the screen's (TASK-0921).
const PT_RTX_OFFER: u8 = 99;
const PT_RTX_SHARE_OFFER: u8 = 98;
/// The mids of the camera and sharing lines in our offers.
const VIDEO_MID: &str = "1";
const SHARE_MID: &str = "2";
/// The data line of a 1:1 call we place (TASK-0524).
const DATA_MID_1TO1: &str = "3";
/// The screen-sharing line we add to a 1:1 call whose offer had none
/// (Teams desktop 26334's, TASK-0523): a mid of ours, apart from Teams'
/// (`audio_0`, `video_1`, `data_2`, `appsharing_3`).
const ADDED_SHARE_MID: &str = "ost_share";
/// Our payload type for DTMF (RFC 4733 telephone-event/8000) when we offer.
const PT_DTMF_DEFAULT: u8 = 101;
/// Our payload types for Opus and telephone-event/48000 when we offer
/// (Teams web's numbers).
const PT_OPUS: u8 = 111;
const PT_DTMF_48K: u8 = 110;
/// How long one dial-pad tone lasts, in 20 ms packets (160 ms).
const DTMF_PACKETS: u32 = 8;
/// The SRTP profiles offered in the DTLS `use_srtp` extension, preferred
/// first: AEAD_AES_256_GCM (RFC 7714; AES-256 as CNSA asks), which Teams
/// desktop and Teams' media servers both pick when offered (measured
/// 2026-12-03, docs/security/cryptography.md), then AES-128-CM with
/// HMAC-SHA1-80 for a peer without it.
const SRTP_PROFILES: &str = "SRTP_AEAD_AES_256_GCM:SRTP_AES128_CM_SHA1_80";
/// The AEAD_AES_256_GCM profile's name.
const SRTP_PROFILE_AEAD: &str = "SRTP_AEAD_AES_256_GCM";
/// The AES-128-CM-HMAC-SHA1-80 profile's name (the fallback).
const SRTP_PROFILE: &str = "SRTP_AES128_CM_SHA1_80";
/// Bytes exported for AES-128-CM: two 16-byte keys and two 14-byte salts.
const SRTP_KEYING_LEN: usize = 2 * (16 + 14);
/// Bytes exported for AEAD_AES_256_GCM: two 32-byte keys and two 12-byte
/// salts (RFC 7714, 12).
const SRTP_AEAD_KEYING_LEN: usize = 2 * (srtp::AEAD_MASTER_KEY_LEN + srtp::AEAD_MASTER_SALT_LEN);
/// The ECDHE groups OST's DTLS offers, preferred first: P-384 (CNSA 1.0,
/// and the curve Teams' own DTLS certificates use), which Teams desktop
/// and Teams' media servers accept (2026-12-03), then X25519 and P-256 for
/// other peers. DTLS 1.2 has no post-quantum key exchange.
const DTLS_GROUPS: &str = "P-384:X25519:P-256";
/// How long ICE may take to find the peer.
const ICE_TIMEOUT: Duration = Duration::from_secs(15);
/// How long the DTLS handshake may take once the peer is known.
const DTLS_TIMEOUT: Duration = Duration::from_secs(10);
/// DTLS records waiting for the handshake or the data channel; more are
/// dropped (a flight is a handful of records; DTLS retransmits).
const DTLS_QUEUE: usize = 256;
/// A whole UDP datagram: a DTLS flight's certificate record or a large
/// RTP packet is never cut short (a cut record fails its MAC).
const RECV_BUF: usize = 65536;
/// STUN consent / keep-alive period (RFC 7675 asks for <= 5 s on average).
const CONSENT_INTERVAL: Duration = Duration::from_secs(4);
/// Our host candidate's priority (Teams desktop's: type preference 126,
/// local preference 65535).
const HOST_PRIORITY: u32 = 2_130_706_431;
/// The PRIORITY our checks carry from the host candidate.
const CHECK_PRIORITY: u32 = 1_694_498_815;

/// A candidate pair's priority (RFC 8445 6.1.2.3, without the tie bit):
/// the lower of the two candidates' priorities ranks it first.
fn pair_priority(ours: u32, theirs: u32) -> u64 {
    (u64::from(ours.min(theirs)) << 32).saturating_add(2 * u64::from(ours.max(theirs)))
}

/// The PRIORITY of our checks from the relay candidate: as the host
/// one's, with the relay candidate's local preference and component
/// (below every check from the host candidate).
fn relayed_check_priority(transport: super::turn::TurnTransport) -> u32 {
    (CHECK_PRIORITY & 0xFF00_0000) | (super::relays::relay_priority(transport) & 0x00FF_FFFF)
}

/// The SRTP keys a DTLS handshake exported (local, remote), by profile.
#[derive(Debug, Clone)]
pub enum MediaKeys {
    /// SRTP_AES128_CM_SHA1_80.
    Cm(srtp::SrtpKeyingMaterial, srtp::SrtpKeyingMaterial),
    /// SRTP_AEAD_AES_256_GCM.
    Aead(srtp::AeadKeyingMaterial, srtp::AeadKeyingMaterial),
}

impl MediaKeys {
    /// The session's SRTP streams.
    pub fn streams(&self) -> Result<srtp::SrtpStreams> {
        match self {
            MediaKeys::Cm(l, r) => srtp::SrtpStreams::new(l, r),
            MediaKeys::Aead(l, r) => srtp::SrtpStreams::new_aead(l, r),
        }
    }
}

/// A self-signed DTLS certificate and its SDP fingerprint.
pub struct DtlsIdentity {
    cert: X509,
    key: PKey<Private>,
    /// `sha-256 AA:BB:...` for `a=fingerprint:`.
    pub fingerprint: String,
}

impl DtlsIdentity {
    /// A fresh ECDSA P-384 certificate signed with SHA-384, valid for 30
    /// days. Teams' own DTLS certificates are P-384, and Teams desktop and
    /// Teams' media servers accept OST's (2026-12-03,
    /// docs/security/cryptography.md). (Test-harness builds:
    /// `OST_DTLS_CERT_CURVE=P-256` makes the P-256 one OST used before.)
    pub fn generate() -> Result<Self> {
        let (curve, digest) = match crate::dev_env_string("OST_DTLS_CERT_CURVE").as_deref() {
            Some("P-256") => (Nid::X9_62_PRIME256V1, MessageDigest::sha256()),
            _ => (Nid::SECP384R1, MessageDigest::sha384()),
        };
        let group = EcGroup::from_curve_name(curve)?;
        let key = PKey::from_ec_key(EcKey::generate(&group)?)?;
        let mut name = X509NameBuilder::new()?;
        name.append_entry_by_nid(Nid::COMMONNAME, "OST")?;
        let name = name.build();
        let mut serial = BigNum::new()?;
        serial.rand(64, MsbOption::MAYBE_ZERO, false)?;
        let mut b = X509::builder()?;
        b.set_version(2)?;
        let serial = serial.to_asn1_integer()?;
        b.set_serial_number(&serial)?;
        b.set_subject_name(&name)?;
        b.set_issuer_name(&name)?;
        b.set_pubkey(&key)?;
        let not_before = Asn1Time::days_from_now(0)?;
        b.set_not_before(&not_before)?;
        let not_after = Asn1Time::days_from_now(30)?;
        b.set_not_after(&not_after)?;
        b.sign(&key, digest)?;
        let cert = b.build();
        let digest = cert.digest(MessageDigest::sha256())?;
        let hex: Vec<String> = digest.iter().map(|b| format!("{b:02X}")).collect();
        Ok(Self {
            cert,
            key,
            fingerprint: format!("sha-256 {}", hex.join(":")),
        })
    }
}

/// What the offer tells us about the peer's WebRTC audio.
#[derive(Debug, Clone)]
pub struct WebRtcOffer {
    pub ice_ufrag: String,
    pub ice_pwd: String,
    /// `a=fingerprint` value, e.g. `sha-256 91:15:...`.
    pub fingerprint: String,
    pub candidates: Vec<ice::IceCandidate>,
    /// `a=mid` of every m-line, in order, with its media kind and formats.
    pub sections: Vec<(String, String, String)>,
    /// mid of the audio m-line.
    pub audio_mid: String,
    /// The peer's `a=setup` role: `actpass`, `active` or `passive`.
    pub setup: String,
    /// The main video m-line, if offered: its mid, the H.264 payload type
    /// we can decode (packetization mode 1, baseline profile) and the
    /// peer's video SSRC.
    pub video: Option<OfferedVideo>,
    /// The peer's telephone-event/8000 payload type (dial-pad tones).
    pub dtmf_pt: Option<u8>,
    /// … and its telephone-event/48000 one (tones alongside Opus).
    pub dtmf48_pt: Option<u8>,
    /// The peer's Opus payload type, when it takes Opus (Teams offers it
    /// first; the call then sends Opus instead of PCMU).
    pub opus_pt: Option<u8>,
    /// The peer's x-much2 payload type, when it took per-speaker audio.
    pub much_pt: Option<u8>,
    /// The screen-sharing video line, if offered (even inactive).
    pub sharing: Option<OfferedVideo>,
    /// A media processor's answer to a meeting offer: our receive slots.
    pub slots: Vec<super::meeting_media::Slot>,
    /// … and its stream id for our data line, when it took it.
    pub data_stream: Option<i64>,
    /// … and the screen-sharing line, as a slot.
    pub share_slot: Option<super::meeting_media::Slot>,
    /// … and its stream id for our camera line.
    pub camera_stream: Option<i64>,
    /// The peer asks for an end-to-end encrypted call (Teams' session-level
    /// `a=x-e2ee`, sent while its End-to-end encrypted calls setting is on).
    pub e2ee: bool,
    /// The transport-wide sequence extension's id, when offered.
    pub twcc_id: Option<u8>,
    /// The SDP is a media processor's (see [`looks_like_media_processor`]),
    /// whatever kind of call we think this is.
    pub media_processor: bool,
}

/// Whether an SDP is a media processor's (a meeting's or a group call's
/// mixer) and not a peer's: a line names its stream
/// (`a=x-source-streamid`), as every processor offer does (meetings, the
/// `fromMixer` move, a 1:1 escalated to a group call whose new offer need
/// not say `fromMixer`). A range of SSRCs tells nothing: Teams desktop's
/// own 1:1 offer gives its video line 100 (RTX at +50).
pub(crate) fn looks_like_media_processor(sdp: &str) -> bool {
    sections(sdp)
        .iter()
        .any(|(_, body)| body.lines().any(|l| l.starts_with("a=x-source-streamid:")))
}

/// The payload type of `telephone-event/8000` in an audio section.
fn dtmf_payload_type(audio: &str) -> Option<u8> {
    audio.lines().find_map(|l| {
        let rest = l.trim_end().strip_prefix("a=rtpmap:")?;
        let (pt, codec) = rest.split_once(' ')?;
        codec
            .eq_ignore_ascii_case("telephone-event/8000")
            .then(|| pt.parse().ok())
            .flatten()
    })
}

/// The direction attribute of one SDP section (sendrecv when absent).
fn section_direction(section: &str) -> &'static str {
    for l in section.lines().map(str::trim_end) {
        match l {
            "a=sendrecv" => return "sendrecv",
            "a=sendonly" => return "sendonly",
            "a=recvonly" => return "recvonly",
            "a=inactive" => return "inactive",
            _ => {}
        }
    }
    "sendrecv"
}

/// The sections of an SDP (from each "m=" line), with their mids.
fn sections(sdp: &str) -> Vec<(Option<String>, String)> {
    let mut out: Vec<(Option<String>, String)> = Vec::new();
    for l in sdp.split_inclusive('\n') {
        if l.starts_with("m=") {
            out.push((None, String::new()));
        }
        if let Some((mid, body)) = out.last_mut() {
            if let Some(m) = l.trim_end().strip_prefix("a=mid:") {
                *mid = Some(m.to_string());
            }
            body.push_str(l);
        }
    }
    out
}

/// A meeting processor's own mids against ours. When the processor moves
/// a call to itself (`newOffer`, as after a lobby admission) it offers the
/// lines of our first offer in the same order — audio, our camera, the
/// receive slots, sharing, data — but numbers them its own way (live:
/// audio 1, camera 2, slots 5–13, sharing 3, data 4). The call keeps
/// working with our mids inside and the processor's on the wire.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MidMap {
    /// (the processor's mid, ours).
    pairs: Vec<(String, String)>,
}

impl MidMap {
    /// Our mid for each line of a processor's meeting offer, by kind,
    /// label and order; None when it isn't one (no data line, no main
    /// video line, or no line naming its stream: a 1:1 call's own offer
    /// from Teams on the web has audio, video, sharing and data lines too,
    /// but no `a=x-source-streamid`, which a media processor gives each).
    pub fn for_meeting_offer(offer: &str) -> Option<Self> {
        use super::meeting_media as mm;
        let mut slots = mm::slot_mids();
        let mut camera_taken = false;
        let mut pairs = Vec::new();
        let (mut has_data, mut has_video, mut streams) = (false, false, false);
        for (mid, body) in sections(offer) {
            streams |= body.lines().any(|l| l.starts_with("a=x-source-streamid:"));
            let Some(theirs) = mid else { continue };
            let kind = body
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .trim_start_matches("m=");
            let label = body
                .lines()
                .find_map(|l| l.trim_end().strip_prefix("a=label:"))
                .unwrap_or_default();
            let ours = match kind {
                "audio" => Some("0".to_string()),
                "video" if label == "applicationsharing-video" => Some(mm::SHARE_MID.to_string()),
                "video" if !camera_taken => {
                    camera_taken = true;
                    has_video = true;
                    Some(mm::CAMERA_MID.to_string())
                }
                "video" => slots.next(),
                "x-data" => {
                    has_data = true;
                    Some(mm::DATA_MID.to_string())
                }
                _ => None,
            };
            // A line we have no place for keeps a mid of its own (turned
            // down in the answer).
            let ours = ours.unwrap_or_else(|| format!("x{theirs}"));
            pairs.push((theirs, ours));
        }
        (has_data && has_video && streams).then_some(Self { pairs })
    }

    fn map(&self, sdp: &str, to_ours: bool) -> String {
        let swap = |m: &str| -> String {
            self.pairs
                .iter()
                .find(|(t, o)| if to_ours { t == m } else { o == m })
                .map(|(t, o)| if to_ours { o.clone() } else { t.clone() })
                .unwrap_or_else(|| m.to_string())
        };
        let mut out = String::with_capacity(sdp.len());
        for l in sdp.split_inclusive('\n') {
            let ending = &l[l.trim_end().len()..];
            let t = l.trim_end();
            if let Some(m) = t.strip_prefix("a=mid:") {
                out.push_str(&format!("a=mid:{}{ending}", swap(m)));
            } else if let Some(list) = t.strip_prefix("a=group:BUNDLE") {
                let mids: Vec<String> = list.split_whitespace().map(swap).collect();
                out.push_str(&format!("a=group:BUNDLE {}{ending}", mids.join(" ")));
            } else {
                out.push_str(l);
            }
        }
        out
    }

    /// The processor's SDP with our mids.
    pub fn to_ours(&self, sdp: &str) -> String {
        self.map(sdp, true)
    }

    /// Our SDP with the processor's mids.
    pub fn to_wire(&self, sdp: &str) -> String {
        self.map(sdp, false)
    }

    /// The processor's mid for one of ours.
    pub fn wire_mid(&self, ours: &str) -> String {
        self.pairs
            .iter()
            .find(|(_, o)| o == ours)
            .map_or_else(|| ours.to_string(), |(t, _)| t.clone())
    }
}

/// Teams' native video payload (MS-H264PF: H.264 with PACSI and SVC
/// prefix units), as its desktop app and the media processor write it.
pub const PT_X_H264UC: u8 = 122;

/// OST_VIDEO_NATIVE_SEND=1 (TASK-0342 protocol research, off by default):
/// our meeting camera line offers (and answers) X-H264UC before H.264.
/// The processor answers our own offer with H.264 only, but its re-offer
/// after moving the call (a lobby admission) lists X-H264UC, which we then
/// answer first and send (2026-11-27: it forwarded none of it to Teams
/// desktop, so this stays research).
pub fn native_send() -> bool {
    std::env::var_os("OST_VIDEO_NATIVE_SEND").is_some_and(|v| v == "1")
}

/// A video m-line of ours with X-H264UC offered before its H.264 `pt`
/// (`a=rtpmap:122 X-H264UC/90000`, `mst-mode=NI-TC`).
fn with_native_codec(section: &str, pt: u8) -> String {
    let mut out = String::with_capacity(section.len() + 160);
    for line in section.split_inclusive("\r\n") {
        if line.starts_with("m=video ") {
            let mut f: Vec<&str> = line.trim_end().split(' ').collect();
            if f.len() > 3 {
                f.insert(3, "122");
            }
            out.push_str(&f.join(" "));
            out.push_str("\r\n");
        } else if line.starts_with(&format!("a=rtpmap:{pt} ")) {
            out.push_str(&format!("a=rtpmap:{PT_X_H264UC} X-H264UC/90000\r\n"));
            out.push_str(&format!(
                "a=fmtp:{PT_X_H264UC} packetization-mode=1;mst-mode=NI-TC\r\n"
            ));
            out.push_str(&format!("a=rtcp-fb:{PT_X_H264UC} nack pli\r\n"));
            out.push_str(line);
        } else {
            out.push_str(line);
        }
    }
    out
}

/// The payload type an SDP of ours gives the line `mid` (its first
/// format), unless the line is turned down.
pub fn answered_pt(sdp: &str, mid: &str) -> Option<u8> {
    let m = section_with_mid(sdp, mid)?.lines().next()?;
    let mut f = m.split_whitespace();
    let port = f.nth(1)?;
    (port != "0").then(|| f.nth(1)?.parse().ok())?
}

/// Whether a re-offer puts us on hold: its audio neither sends nor is
/// active (`sendonly` or `inactive`, RFC 3264 8.4).
pub fn offer_holds(offer: &str) -> bool {
    sections(offer)
        .iter()
        .find(|(_, b)| b.starts_with("m=audio"))
        .is_some_and(|(_, b)| matches!(section_direction(b), "sendonly" | "inactive"))
}

/// The SDP to keep for answering re-offers, after our offer was answered:
/// as sent, but without transport-wide congestion control (its extmap and
/// `transport-cc` feedback) when the answer didn't keep it (`twcc` false),
/// so re-answers don't advertise an extension the call doesn't use.
pub(crate) fn offer_to_keep(offer: &str, twcc: bool) -> String {
    if twcc {
        return offer.to_string();
    }
    offer
        .split_inclusive('\n')
        .filter(|l| {
            let l = l.trim_end();
            let extmap = l.starts_with("a=extmap:") && l.ends_with(super::twcc::EXTENSION_URI);
            let feedback = l.starts_with("a=rtcp-fb:") && l.ends_with(" transport-cc");
            !(extmap || feedback)
        })
        .collect()
}

/// Answer a re-offer (hold, resume, a camera turned on, a media processor
/// adding streams) from our earlier SDP, following the new offer's m-lines
/// one for one (RFC 3264 8): a section we already carry keeps our
/// transport and codecs, with its direction mirroring the offer's and our
/// established DTLS role (`setup`: "active" or "passive"); any other
/// section is rejected with port 0. BUNDLE lists what we accept, and the
/// session version is bumped.
pub fn reanswer(ours: &str, offer: &str, version: u64, setup: &str) -> String {
    let mine = sections(ours);
    let mut head = String::new();
    let head_end = ours.find("\nm=").map(|i| i + 1).unwrap_or(ours.len());
    for l in ours[..head_end].split_inclusive('\n') {
        if l.starts_with("a=group:BUNDLE") {
            head.push_str("{BUNDLE}");
            continue;
        }
        match l.strip_prefix("o=") {
            Some(o) => {
                let mut f: Vec<&str> = o.trim_end().split(' ').collect();
                let v = version.to_string();
                if f.len() > 2 {
                    f[2] = &v;
                }
                head.push_str("o=");
                head.push_str(&f.join(" "));
                head.push_str("\r\n");
            }
            None => head.push_str(l),
        }
    }
    let mut body = String::new();
    let mut bundle: Vec<String> = Vec::new();
    for (mid, theirs) in sections(offer) {
        let m_line = theirs.lines().next().unwrap_or_default();
        let mut parts = m_line.trim_start_matches("m=").split_whitespace();
        let kind = parts.next().unwrap_or("audio");
        let _port = parts.next();
        let proto = parts.next().unwrap_or("RTP/SAVP");
        let fmt = parts.next().unwrap_or("0");
        let kept = mid.as_ref().and_then(|m| {
            mine.iter().find(|(om, ob)| {
                om.as_ref() == Some(m)
                    && ob.starts_with(&format!("m={kind} "))
                    && ob.split_whitespace().nth(1) != Some("0")
            })
        });
        let peer_rejected = m_line.split_whitespace().nth(1) == Some("0");
        match kept.filter(|_| !peer_rejected) {
            Some((m, ob)) => {
                let mut dir = match section_direction(&theirs) {
                    "sendonly" => "recvonly",
                    "recvonly" => "sendonly",
                    "inactive" => "inactive",
                    _ => "sendrecv",
                };
                // A meeting's receive slots (SSRC range 1-1) only ever
                // receive: a processor's re-offer names no directions, and
                // answering them sendrecv makes their 1-1 ranges overlap
                // (410 "x-ssrc-range must be unique/non-overlapping").
                if dir != "inactive" && ob.lines().any(|l| l.trim_end() == "a=x-ssrc-range:1-1") {
                    dir = "recvonly";
                }
                for l in ob.split_inclusive('\n') {
                    let t = l.trim_end();
                    if matches!(t, "a=sendrecv" | "a=sendonly" | "a=recvonly" | "a=inactive") {
                        body.push_str(&format!("a={dir}\r\n"));
                    } else if t.starts_with("a=setup:") {
                        body.push_str(&format!("a=setup:{setup}\r\n"));
                    } else {
                        body.push_str(l);
                    }
                }
                if let Some(m) = m {
                    bundle.push(m.clone());
                }
            }
            None => {
                body.push_str(&format!("m={kind} 0 {proto} {fmt}\r\n"));
                body.push_str("c=IN IP4 0.0.0.0\r\n");
                if let Some(m) = &mid {
                    body.push_str(&format!("a=mid:{m}\r\n"));
                }
                body.push_str("a=inactive\r\n");
            }
        }
    }
    let group = if bundle.is_empty() {
        String::new()
    } else {
        format!("a=group:BUNDLE {}\r\n", bundle.join(" "))
    };
    head.replace("{BUNDLE}", &group) + &body
}

/// The data line a 1:1 call's re-offer asks for (Teams desktop's
/// `m=x-data … 127 126` with `a=label:data` and `a=x-data-protocol: rtp
/// sctp`, TASK-0503): its mid, and whether the offer bundles it. None when
/// there is none, it's turned down, or it doesn't offer SCTP.
pub fn offered_data_line(offer: &str) -> Option<(String, bool)> {
    let bundle: Vec<&str> = offer
        .lines()
        .find_map(|l| l.trim_end().strip_prefix("a=group:BUNDLE"))
        .map(|l| l.split_whitespace().collect())
        .unwrap_or_default();
    sections(offer).into_iter().find_map(|(mid, body)| {
        let mid = mid?;
        let mut f = body
            .lines()
            .next()?
            .trim_start_matches("m=")
            .split_whitespace();
        if f.next()? != "x-data" || f.next()? == "0" {
            return None;
        }
        let sctp = body.lines().any(|l| {
            l.trim_end()
                .strip_prefix("a=x-data-protocol:")
                .is_some_and(|p| p.split_whitespace().any(|x| x.eq_ignore_ascii_case("sctp")))
        });
        let bundled = bundle.contains(&mid.as_str());
        sctp.then_some((mid, bundled))
    })
}

/// The other side's data source in a 1:1 call: the first SSRC of its data
/// line's `a=x-ssrc-range` (Teams addresses give / take control to it).
pub fn peer_data_source(offer: &str) -> Option<u32> {
    sections(offer).into_iter().find_map(|(_, body)| {
        let mut f = body
            .lines()
            .next()?
            .trim_start_matches("m=")
            .split_whitespace();
        if f.next()? != "x-data" || f.next()? == "0" {
            return None;
        }
        let range = body
            .lines()
            .find_map(|l| l.trim_end().strip_prefix("a=x-ssrc-range:"))?;
        range.split('-').next()?.trim().parse().ok()
    })
}

/// Our data line for a 1:1 call, bundled on the transport of our audio
/// line in `ours` (its port, address, ICE credentials and fingerprint), as
/// Teams answers it: SCTP (`a=x-data-protocol:sctp`, port 5000), our DTLS
/// role, and our data source as its SSRC.
pub fn p2p_data_section(ours: &str, mid: &str, setup: &str, ssrc: u32) -> Option<String> {
    let audio = audio_section(ours)?;
    let port: u16 = audio.split_whitespace().nth(1)?.parse().ok()?;
    let attr = |name: &str| {
        audio
            .lines()
            .find_map(|l| l.trim_end().strip_prefix(name).map(str::to_string))
    };
    Some(super::meeting_media::data_line(
        port,
        &attr("c=IN IP4 ")?,
        &attr("a=ice-ufrag:")?,
        &attr("a=ice-pwd:")?,
        &attr("a=fingerprint:")?,
        ssrc,
        mid,
        setup,
    ))
}

/// `sdp` with `section` (m-line `mid`) appended and bundled, unless it has
/// that mid already.
pub fn with_added_line(sdp: &str, mid: &str, section: &str) -> String {
    if sections(sdp).iter().any(|(m, _)| m.as_deref() == Some(mid)) {
        return sdp.to_string();
    }
    let mut out = String::new();
    for l in sdp.split_inclusive('\n') {
        if l.starts_with("a=group:BUNDLE") {
            out.push_str(&format!("{} {mid}\r\n", l.trim_end()));
        } else {
            out.push_str(l);
        }
    }
    if !out.ends_with('\n') {
        out.push_str("\r\n");
    }
    out + section
}

/// A video section of ours moved to another line: payload type `from` to
/// `pt` (with the profile `profile`), mid, direction and DTLS role. Its
/// RTX (TASK-0921) moves to the line's RTX payload type `rtx`, or goes
/// when the line has none ([`set_rtx`]). Both numbers move at once: the
/// peer's `pt` may be the number our RTX had (their sharing H.264 at 98,
/// our sharing RTX 98), and its `rtx` the number our H.264 had.
#[allow(clippy::too_many_arguments)]
pub fn retarget_video_section(
    section: &str,
    from: u8,
    pt: u8,
    profile: &str,
    mid: &str,
    direction: &str,
    setup: &str,
    rtx: Option<u8>,
) -> String {
    // An RTX on the H.264's own number is no RTX.
    let rtx = rtx.filter(|r| *r != pt);
    // Without one, ours goes while the H.264 is still `from`.
    let section = match rtx {
        Some(_) => section.to_string(),
        None => set_rtx(section, from, None),
    };
    let ours = rtx_of(&section, from);
    let to = |x: &str| -> Option<String> {
        let n: u8 = x.parse().ok()?;
        if n == from {
            Some(pt.to_string())
        } else if Some(n) == ours {
            rtx.map(|r| r.to_string())
        } else {
            None
        }
    };
    let mut out = String::new();
    for l in section.split_inclusive('\n') {
        let t = l.trim_end();
        let line = if let Some(m) = t.strip_prefix("m=video ") {
            let f: Vec<String> = m
                .split(' ')
                .enumerate()
                .map(|(i, x)| match to(x) {
                    Some(y) if i >= 2 => y,
                    _ => x.to_string(),
                })
                .collect();
            format!("m=video {}", f.join(" "))
        } else if t.starts_with("a=mid:") {
            format!("a=mid:{mid}")
        } else if matches!(t, "a=sendrecv" | "a=sendonly" | "a=recvonly" | "a=inactive") {
            format!("a={direction}")
        } else if t.starts_with("a=setup:") {
            format!("a=setup:{setup}")
        } else if let Some(rest) = t.strip_prefix(&format!("a=fmtp:{from} ")) {
            let rest = rest
                .split(';')
                .map(|kv| {
                    if kv.starts_with("profile-level-id=") {
                        format!("profile-level-id={profile}")
                    } else {
                        kv.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join(";");
            format!("a=fmtp:{pt} {rest}")
        } else {
            renumbered(t, &to, from, pt)
        };
        out.push_str(&line);
        out.push_str("\r\n");
    }
    out
}

/// `line` with the payload type an `a=rtpmap:`, `a=fmtp:` or `a=rtcp-fb:`
/// is for renumbered by `to`, and an `apt=from` (an RTX's) made `apt=pt`.
fn renumbered(line: &str, to: &dyn Fn(&str) -> Option<String>, from: u8, pt: u8) -> String {
    for attr in ["a=rtpmap:", "a=fmtp:", "a=rtcp-fb:"] {
        let Some((n, rest)) = line.strip_prefix(attr).and_then(|r| r.split_once(' ')) else {
            continue;
        };
        let n = to(n).unwrap_or_else(|| n.to_string());
        let rest = if attr == "a=fmtp:" && rest.trim() == format!("apt={from}") {
            format!("apt={pt}")
        } else {
            rest.to_string()
        };
        return format!("{attr}{n} {rest}");
    }
    line.to_string()
}

/// The RTX payload type `section` has for `apt`, by its `a=fmtp:<p> apt=`.
fn rtx_of(section: &str, apt: u8) -> Option<u8> {
    let apt = format!("apt={apt}");
    section.lines().find_map(|l| {
        let (p, params) = l.trim_end().strip_prefix("a=fmtp:")?.split_once(' ')?;
        (params.trim() == apt).then(|| p.parse().ok()).flatten()
    })
}

/// A video section of ours whose H.264 payload type is `pt`, with its RTX
/// payload type for `pt` set to `rtx` (TASK-0921): renumbered, or gone
/// with what goes with it (generic NACK, the RTX SSRC in the range and the
/// FID group) when `rtx` is None. A section without RTX stays as it is.
pub fn set_rtx(section: &str, pt: u8, rtx: Option<u8>) -> String {
    let apt = format!("apt={pt}");
    let Some(o) = rtx_of(section, pt).filter(|o| Some(*o) != rtx) else {
        return section.to_string();
    };
    let media = section
        .lines()
        .find_map(|l| l.trim_end().strip_prefix("a=ssrc-group:FID "))
        .and_then(|g| g.split_whitespace().next()?.parse::<u32>().ok());
    let mut out = String::with_capacity(section.len());
    for l in section.split_inclusive('\n') {
        let t = l.trim_end();
        if t == format!("a=rtpmap:{o} rtx/90000") {
            if let Some(r) = rtx {
                out.push_str(&format!("a=rtpmap:{r} rtx/90000\r\n"));
            }
        } else if t == format!("a=fmtp:{o} {apt}") {
            if let Some(r) = rtx {
                out.push_str(&format!("a=fmtp:{r} {apt}\r\n"));
            }
        } else if rtx.is_none()
            && (t == format!("a=rtcp-fb:{pt} nack") || t.starts_with("a=ssrc-group:FID "))
        {
        } else if let (None, Some(m), true) = (rtx, media, t.starts_with("a=x-ssrc-range:")) {
            out.push_str(&format!("a=x-ssrc-range:{m}-{m}\r\n"));
        } else if let Some(m) = t.strip_prefix("m=video ") {
            let o = o.to_string();
            let f: Vec<String> = m
                .split(' ')
                .enumerate()
                .filter_map(|(i, x)| match rtx {
                    Some(r) if i >= 2 && x == o => Some(r.to_string()),
                    None if i >= 2 && x == o => None,
                    _ => Some(x.to_string()),
                })
                .collect();
            out.push_str(&format!("m=video {}\r\n", f.join(" ")));
        } else {
            out.push_str(l);
        }
    }
    out
}

/// `answer` with each video line's RTX as `offer` has it for the line's
/// payload type: a re-answer copies our earlier section, which may still
/// carry an RTX payload type the re-offer no longer offers (or offers under
/// another number). Answering a format that wasn't offered could get the
/// renegotiation refused. The offer's sections are indexed by mid once, so
/// an offer of thousands of lines costs one pass, not one per line.
pub fn reconcile_rtx(answer: &str, offer: &str) -> String {
    let offered = sections(offer);
    let mut by_mid = std::collections::HashMap::new();
    for (m, t) in &offered {
        if let Some(m) = m {
            // The first of a mid, as section_with_mid finds it.
            by_mid.entry(m.as_str()).or_insert(t.as_str());
        }
    }
    let mut body = String::new();
    for (m, text) in sections(answer) {
        let pt = text
            .strip_prefix("m=video ")
            .and_then(|l| l.lines().next())
            .and_then(|l| {
                let mut f = l.split_whitespace();
                (f.next()? != "0").then(|| f.nth(1)?.parse::<u8>().ok())?
            });
        let theirs = m.as_deref().and_then(|mid| by_mid.get(mid).copied());
        match (pt, theirs) {
            (Some(pt), Some(theirs)) => {
                body.push_str(&set_rtx(&text, pt, rtx_payload_type(theirs, pt)));
            }
            _ => body.push_str(&text),
        }
    }
    let head_end = answer.find("\nm=").map(|i| i + 1).unwrap_or(answer.len());
    answer[..head_end].to_string() + &body
}

/// `answer` with its turned-down line `mid` replaced by `section`, listed
/// in the BUNDLE group.
pub fn with_answered_line(answer: &str, mid: &str, section: &str) -> String {
    let mut body = String::new();
    let mut mids: Vec<String> = Vec::new();
    for (m, text) in sections(answer) {
        let ours = m.as_deref() == Some(mid);
        let text = if ours { section } else { text.as_str() };
        if text.split_whitespace().nth(1) != Some("0")
            && let Some(m) = m
        {
            mids.push(m);
        }
        body.push_str(text);
    }
    let head_end = answer.find("\nm=").map(|i| i + 1).unwrap_or(answer.len());
    let head: String = answer[..head_end]
        .split_inclusive('\n')
        .map(|l| {
            if l.starts_with("a=group:BUNDLE") {
                format!("a=group:BUNDLE {}\r\n", mids.join(" "))
            } else {
                l.to_string()
            }
        })
        .collect();
    head + &body
}

/// `answer` with its turned-down data line `mid` replaced by `section`,
/// listed in the BUNDLE group.
pub fn with_data_line(answer: &str, mid: &str, section: &str) -> String {
    let mut body = String::new();
    let mut mids: Vec<String> = Vec::new();
    for (m, text) in sections(answer) {
        let ours = m.as_deref() == Some(mid) && text.starts_with("m=x-data ");
        let text = if ours { section } else { text.as_str() };
        if text.split_whitespace().nth(1) != Some("0")
            && let Some(m) = m
        {
            mids.push(m);
        }
        body.push_str(text);
    }
    let head_end = answer.find("\nm=").map(|i| i + 1).unwrap_or(answer.len());
    let head: String = answer[..head_end]
        .split_inclusive('\n')
        .map(|l| {
            if l.starts_with("a=group:BUNDLE") {
                format!("a=group:BUNDLE {}\r\n", mids.join(" "))
            } else {
                l.to_string()
            }
        })
        .collect();
    head + &body
}

/// The RFC 4733 event code of a dial-pad key.
pub fn dtmf_event(key: char) -> Option<u8> {
    match key {
        '0'..='9' => Some(key as u8 - b'0'),
        '*' => Some(10),
        '#' => Some(11),
        'A'..='D' => Some(12 + (key as u8 - b'A')),
        _ => None,
    }
}

/// A telephone-event payload (RFC 4733 2.3): event, E bit + volume, duration.
fn dtmf_payload(event: u8, end: bool, duration: u16) -> [u8; 4] {
    let d = duration.to_be_bytes();
    // Volume 10 (-10 dBm0), as phones send.
    [event, if end { 0x80 } else { 0 } | 10, d[0], d[1]]
}

/// The peer's main video stream as offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedVideo {
    pub mid: String,
    pub payload_type: u8,
    /// That payload type's profile-level-id (echoed in our answer, so the
    /// formats match).
    pub profile: String,
    /// That payload type's fmtp parameters (lower case), for the limits its
    /// level and `max-fs` / `max-mbps` set.
    pub fmtp: String,
    pub ssrc: Option<u32>,
    /// The peer sends video (`sendrecv` or `sendonly`).
    pub sends: bool,
    /// The peer takes video (`sendrecv` or `recvonly`): we may send ours.
    pub receives: bool,
    /// The RTX payload type for `payload_type` (TASK-0921): what a NACKed
    /// packet goes again in. None when the line has none (or RTX is off).
    pub rtx: Option<u8>,
}

impl OfferedVideo {
    /// Our answer's direction, mirroring theirs (RFC 3264 6.1).
    fn answer_direction(&self) -> &'static str {
        match (self.sends, self.receives) {
            (true, true) => "sendrecv",
            (true, false) => "recvonly",
            (false, true) => "sendonly",
            (false, false) => "inactive",
        }
    }
}

/// The direction that answers an offered one.
fn answer_to(offered: &str) -> &'static str {
    match offered {
        "sendonly" => "recvonly",
        "recvonly" => "sendonly",
        "inactive" => "inactive",
        _ => "sendrecv",
    }
}

/// The m-line section of `sdp` whose `a=mid` is `mid`.
fn section_with_mid<'a>(sdp: &'a str, mid: &str) -> Option<&'a str> {
    let mut start = None;
    let mut found = false;
    let mut offset = 0;
    for line in sdp.split_inclusive('\n') {
        if line.starts_with("m=") {
            if found {
                return Some(&sdp[start?..offset]);
            }
            start = Some(offset);
        } else if start.is_some() && line.trim_end() == format!("a=mid:{mid}") {
            found = true;
        }
        offset += line.len();
    }
    found.then(|| &sdp[start.unwrap_or(0)..])
}

/// The main video stream of an offer: the first video m-line labelled
/// main-video (else the first video m-line that isn't screen sharing),
/// with an H.264 format we decode. Constrained baseline (42e0..) is
/// preferred, then baseline. An inactive main video line is no video.
fn offered_video(sdp: &str, sections: &[(String, String, String)]) -> Option<OfferedVideo> {
    let candidates: Vec<&(String, String, String)> =
        sections.iter().filter(|s| s.1 == "video").collect();
    let labelled = |s: &&&(String, String, String), label: &str| {
        section_with_mid(sdp, &s.0).is_some_and(|t| t.contains(&format!("a=label:{label}")))
    };
    let main = candidates
        .iter()
        .find(|s| labelled(s, "main-video"))
        .or_else(|| {
            candidates
                .iter()
                .find(|s| !labelled(s, "applicationsharing-video"))
        })?;
    video_line(sdp, &main.0, None).filter(|v| v.sends || v.receives)
}

/// The screen-sharing video line of an offer (labelled
/// applicationsharing-video), kept even while inactive so a later
/// re-offer can turn it on. Its H.264 payload type differs from the main
/// video's where the offer allows, so the two streams can be told apart.
fn offered_sharing(
    sdp: &str,
    sections: &[(String, String, String)],
    main_pt: Option<u8>,
) -> Option<OfferedVideo> {
    let mid = sections.iter().filter(|s| s.1 == "video").find(|s| {
        section_with_mid(sdp, &s.0).is_some_and(|t| t.contains("a=label:applicationsharing-video"))
    })?;
    video_line(sdp, &mid.0, main_pt)
}

/// One video m-line: its H.264 payload type (not `avoid` when another
/// will do), the peer's SSRC and the direction.
fn video_line(sdp: &str, mid: &str, avoid: Option<u8>) -> Option<OfferedVideo> {
    let text = section_with_mid(sdp, mid)?;
    let h264: Vec<u8> = text
        .lines()
        .filter_map(|l| l.trim_end().strip_prefix("a=rtpmap:"))
        .filter_map(|r| {
            let (pt, codec) = r.split_once(' ')?;
            codec
                .to_ascii_uppercase()
                .starts_with("H264/")
                .then(|| pt.parse().ok())?
        })
        .collect();
    let fmtp = |pt: u8| {
        text.lines()
            .find_map(|l| {
                l.trim_end()
                    .strip_prefix(&format!("a=fmtp:{pt} "))
                    .map(str::to_string)
            })
            .unwrap_or_default()
            .to_ascii_lowercase()
    };
    let usable = |pt: &u8, profile: &str| {
        let f = fmtp(*pt);
        f.contains("packetization-mode=1") && f.contains(&format!("profile-level-id={profile}"))
    };
    // Constrained Baseline (42e0…, or 42c0… as media processors write
    // it), then Baseline.
    let ranked: Vec<u8> = h264
        .iter()
        .filter(|pt| usable(pt, "42e0") || usable(pt, "42c0"))
        .chain(h264.iter().filter(|pt| usable(pt, "4200")))
        .copied()
        .collect();
    let payload_type = ranked
        .iter()
        .find(|pt| Some(**pt) != avoid)
        .or(ranked.first())
        .copied()?;
    let ssrc = text
        .lines()
        .find_map(|l| l.trim_end().strip_prefix("a=ssrc-group:FID "))
        .and_then(|g| g.split_whitespace().next()?.parse().ok())
        .or_else(|| {
            text.lines()
                .find_map(|l| l.trim_end().strip_prefix("a=ssrc:"))
                .and_then(|r| r.split_whitespace().next()?.parse().ok())
        });
    let dir = section_direction(text);
    let rtx = rtx_payload_type(text, payload_type);
    let params = fmtp(payload_type);
    let profile = params
        .split(';')
        .find_map(|p| p.trim().strip_prefix("profile-level-id="))
        .unwrap_or("42e01f")
        .to_string();
    Some(OfferedVideo {
        mid: mid.to_string(),
        payload_type,
        profile,
        fmtp: params,
        ssrc,
        sends: matches!(dir, "sendrecv" | "sendonly"),
        receives: matches!(dir, "sendrecv" | "recvonly"),
        rtx,
    })
}

/// Whether we offer and answer RTX: built with video, and not turned off
/// (`OST_VIDEO_RTX=0`).
fn rtx_on() -> bool {
    #[cfg(feature = "video")]
    return super::rtx::enabled();
    #[cfg(not(feature = "video"))]
    false
}

/// `pt` as the RTX payload type of an offer of ours, when RTX is on.
fn rtx_offered(pt: u8) -> Option<u8> {
    rtx_on().then_some(pt)
}

/// The RTX payload type an m-section gives media payload type `apt`
/// (`a=rtpmap:<pt> rtx/90000` with `a=fmtp:<pt> apt=<apt>`, and `<pt>` one
/// of the formats its m-line lists), when RTX is on. A mapping left over
/// for a format the m-line no longer lists isn't offered (Codex): taken, an
/// answer would keep a format the peer dropped, and we'd retransmit in it.
pub fn rtx_payload_type(section: &str, apt: u8) -> Option<u8> {
    if !rtx_on() {
        return None;
    }
    // One pass, whatever the section's size: the payload types mapped to
    // rtx, and those whose fmtp names `apt` (payload types are 7 bits, so
    // both are bounded sets).
    let apt = format!("apt={apt}");
    let (mut rtx, mut repeats, mut listed) = ([false; 128], [false; 128], [false; 128]);
    let pt_of = |p: &str| p.parse::<u8>().ok().filter(|p| *p < 128);
    for l in section.lines() {
        let l = l.trim_end();
        if let Some(m) = l.strip_prefix("m=") {
            // m=<kind> <port> <proto> <fmt...>
            for p in m.split_whitespace().skip(3).filter_map(pt_of) {
                listed[p as usize] = true;
            }
        } else if let Some((p, codec)) = l.strip_prefix("a=rtpmap:").and_then(|r| r.split_once(' '))
            && let Some(p) = pt_of(p)
            && codec.eq_ignore_ascii_case("rtx/90000")
        {
            rtx[p as usize] = true;
        } else if let Some((p, params)) = l.strip_prefix("a=fmtp:").and_then(|r| r.split_once(' '))
            && let Some(p) = pt_of(p)
            && params.split(';').any(|kv| kv.trim() == apt)
        {
            repeats[p as usize] = true;
        }
    }
    (0..128u8).find(|p| rtx[*p as usize] && repeats[*p as usize] && listed[*p as usize])
}

/// Our re-offer: our current SDP with each `(mid, direction)` in `lines`
/// set, and the session version set to `version`. A line the current SDP
/// has turned down (port 0, its mid gone, as after an audio-only answer)
/// comes back whole from `base`, the description that first had it.
pub fn media_offer(ours: &str, base: &str, lines: &[(&str, &str)], version: u64) -> String {
    let mut restored = ours.to_string();
    for (mid, _) in lines {
        restored = restore_section(&restored, base, mid);
    }
    let ours = restored.as_str();
    let head_end = ours.find("\nm=").map(|i| i + 1).unwrap_or(ours.len());
    let mut out = String::new();
    for l in ours[..head_end].split_inclusive('\n') {
        match l.strip_prefix("o=") {
            Some(o) => {
                let mut f: Vec<&str> = o.trim_end().split(' ').collect();
                let v = version.to_string();
                if f.len() > 2 {
                    f[2] = &v;
                }
                out.push_str("o=");
                out.push_str(&f.join(" "));
                out.push_str("\r\n");
            }
            None => out.push_str(l),
        }
    }
    for (m, text) in sections(ours) {
        let dir = lines
            .iter()
            .find(|(mid, _)| m.as_deref() == Some(*mid))
            .map(|(_, d)| *d);
        let Some(dir) = dir else {
            out.push_str(&text);
            continue;
        };
        for l in text.split_inclusive('\n') {
            if matches!(
                l.trim_end(),
                "a=sendrecv" | "a=sendonly" | "a=recvonly" | "a=inactive"
            ) {
                out.push_str(&format!("a={dir}\r\n"));
            } else {
                out.push_str(l);
            }
        }
    }
    // An offer leaves the DTLS role to the answerer (RFC 8842), as Teams'
    // own re-offers do; with the transport unchanged it keeps its role.
    out.split_inclusive('\n')
        .map(|l| {
            if l.starts_with("a=setup:") {
                "a=setup:actpass\r\n"
            } else {
                l
            }
        })
        .collect()
}

/// `ours` with the m-section at the position `base` has `mid` at put back
/// from `base` when it was turned down.
fn restore_section(ours: &str, base: &str, mid: &str) -> String {
    let base_sections = sections(base);
    let Some(k) = base_sections
        .iter()
        .position(|(m, _)| m.as_deref() == Some(mid))
    else {
        return ours.to_string();
    };
    let current = sections(ours);
    // Only a turned-down line in its place (port 0, with this mid or none):
    // another live line there (the m-lines of the two moved apart) stays.
    let rejected = current.get(k).is_some_and(|(m, t)| {
        t.split_whitespace().nth(1) == Some("0") && m.as_deref().is_none_or(|m| m == mid)
    }) || current.get(k).is_some_and(|(m, _)| {
        m.is_none() && !current.iter().any(|(c, _)| c.as_deref() == Some(mid))
    });
    if !rejected {
        return ours.to_string();
    }
    let head_end = ours.find("\nm=").map(|i| i + 1).unwrap_or(ours.len());
    let mut out = ours[..head_end].to_string();
    for (i, (_, text)) in current.iter().enumerate() {
        out.push_str(if i == k { &base_sections[k].1 } else { text });
    }
    // The restored line is bundled again.
    let mids: Vec<String> = sections(&out)
        .iter()
        .filter(|(_, t)| t.split_whitespace().nth(1) != Some("0"))
        .filter_map(|(m, _)| m.clone())
        .collect();
    out.split_inclusive('\n')
        .map(|l| {
            if l.starts_with("a=group:BUNDLE") {
                format!("a=group:BUNDLE {}\r\n", mids.join(" "))
            } else {
                l.to_string()
            }
        })
        .collect()
}

/// Whether an answer (or a peer's re-offer) receives what we send on line
/// `mid` (not rejected, and receiving).
pub fn answer_receives(answer: &str, mid: &str) -> bool {
    sections(answer).iter().any(|(m, text)| {
        m.as_deref() == Some(mid)
            && text.split_whitespace().nth(1) != Some("0")
            && matches!(section_direction(text), "recvonly" | "sendrecv")
    })
}

/// What the peer's level in `sdp` takes on our camera's line `mid` for
/// payload type `pt`, the one the camera is sent on (see
/// [`super::webrtc_video::negotiated_limits`]; Some(None): all we send).
/// None when that line doesn't carry `pt` as H.264: the ceiling stays as
/// it is. (Not the line's best-ranked payload type: a re-offer may add
/// another, at another level, while the camera keeps its own.)
#[cfg(feature = "video")]
fn camera_ceiling(
    sdp: &str,
    mid: &str,
    pt: u8,
    subscribed: bool,
) -> Option<Option<super::webrtc_video::SendLimits>> {
    let text = section_with_mid(sdp, mid)?;
    let attr = |name: &str| {
        let prefix = format!("a={name}:{pt} ");
        text.lines()
            .find_map(|l| l.trim_end().strip_prefix(&prefix).map(str::to_string))
    };
    if !attr("rtpmap")?.to_ascii_uppercase().starts_with("H264/") {
        return None;
    }
    let fmtp = attr("fmtp").unwrap_or_default().to_ascii_lowercase();
    let profile = fmtp
        .split(';')
        .find_map(|p| p.trim().strip_prefix("profile-level-id="))
        .unwrap_or("42e01f");
    Some(match subscribed {
        true => super::webrtc_video::subscribed_limits(profile, &fmtp),
        false => super::webrtc_video::negotiated_limits(profile, &fmtp),
    })
}

/// Whether an offer's screen-sharing line is sending (someone presents).
pub fn offer_shares(offer: &str) -> bool {
    WebRtcOffer::parse(offer)
        .and_then(|o| o.sharing)
        .is_some_and(|v| v.sends)
}

/// What a re-offer of ours changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reoffer {
    /// Our camera on (the video line sends) or off (it only receives).
    Camera(bool),
    /// Our screen on (the sharing line sends) or off.
    Share(bool),
    /// Each speaker's own audio (x-much2, spatial audio) asked for or
    /// given up, as Teams renegotiates when spatial audio is turned on or
    /// off mid-meeting (its audio codec manager's negotiationNeeded).
    Unmixed(bool),
}

/// How long a re-offer of ours waits for the other side's answer before it
/// is dropped as refused (Teams' `mediaAnswerTimeoutSec`, 35 s by default:
/// its renegotiation manager then fails it with
/// `MEDIA_FINAL_ANSWER_TIMEOUT` as it would a rejection).
pub const REOFFER_ANSWER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(35);

/// How many times a re-offer of ours goes again after glare (the other
/// side renegotiating at the same time) before it is given up: Teams'
/// `renegotiationAttempts`, 3 by default, with `enableGlareReconciliation`.
pub const GLARE_RETRIES: u32 = 3;

/// Every re-offer's token, never reused (a new media session starts its
/// versions over, so a version alone can't tell its re-offers apart).
static REOFFER_TOKENS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Reoffer {
    /// (camera, screen) sending after this change.
    fn apply(self, (camera, share): (bool, bool)) -> (bool, bool) {
        match self {
            Reoffer::Camera(on) => (on, share),
            Reoffer::Share(on) => (camera, on),
            Reoffer::Unmixed(_) => (camera, share),
        }
    }
}

/// `sdp` with x-much2 offered first on its audio line (`on`) or not at all.
pub fn with_unmixed(sdp: &str, on: bool) -> String {
    let pt = super::much::PAYLOAD_TYPE.to_string();
    let rtpmap = format!("a=rtpmap:{pt} {}", super::much::RTPMAP);
    let mut out = String::new();
    let mut in_audio = false;
    let mut added = false;
    for l in sdp.split_inclusive('\n') {
        let line = l.trim_end();
        if line.starts_with("m=") {
            in_audio = line.starts_with("m=audio");
            if in_audio {
                // m=audio <port> <proto> <formats…>
                let mut f: Vec<&str> = line.split(' ').collect();
                let formats: Vec<&str> = f
                    .split_off(3.min(f.len()))
                    .into_iter()
                    .filter(|x| *x != pt)
                    .collect();
                let mut all: Vec<&str> = f;
                if on {
                    all.push(&pt);
                }
                all.extend(formats);
                out.push_str(&all.join(" "));
                out.push_str("\r\n");
                continue;
            }
        }
        if in_audio && line.starts_with(&format!("a=rtpmap:{pt} ")) {
            continue;
        }
        if in_audio && on && !added && line.starts_with("a=rtpmap:") {
            out.push_str(&rtpmap);
            out.push_str("\r\n");
            added = true;
        }
        out.push_str(l);
    }
    out
}

/// What differs between our video m-lines.
struct VideoLine<'a> {
    mid: &'a str,
    /// DTLS role: actpass in our offers, active in our answers.
    setup: &'a str,
    pt: u8,
    /// H.264 profile-level-id for `pt`: the offer's in an answer.
    profile: &'a str,
    direction: &'a str,
    /// main-video or applicationsharing-video.
    label: &'a str,
    ssrc: u32,
    /// Carries the transport-wide extension (and `transport-cc`).
    twcc: bool,
    /// The RTX payload type for `pt` (TASK-0921): generic NACKs, and our
    /// RTX stream's SSRC in the line's range and FID group.
    rtx: Option<u8>,
}

impl WebRtcOffer {
    /// Parse an offer that uses DTLS-SRTP; `None` for SDES offers.
    pub fn parse(sdp: &str) -> Option<Self> {
        let line = |prefix: &str| {
            sdp.lines()
                .find_map(|l| l.trim_end().strip_prefix(prefix).map(str::to_string))
        };
        let fingerprint = line("a=fingerprint:")?;
        let mut sections = Vec::new();
        let mut current: Option<(String, String)> = None;
        for l in sdp.lines().map(str::trim_end) {
            if let Some(m) = l.strip_prefix("m=") {
                let mut parts = m.split_whitespace();
                let kind = parts.next().unwrap_or_default().to_string();
                let rest: Vec<&str> = parts.collect();
                // m=<kind> <port> <proto> <fmt...>
                let proto_and_fmts = rest.get(1..).map(|r| r.join(" ")).unwrap_or_default();
                current = Some((kind, proto_and_fmts));
            } else if let Some(mid) = l.strip_prefix("a=mid:")
                && let Some((kind, fmts)) = current.take()
            {
                sections.push((mid.to_string(), kind, fmts));
            }
        }
        let audio_mid = sections.iter().find(|s| s.1 == "audio")?.0.clone();
        let audio = audio_section(sdp)?;
        let candidates = ice::parse_candidates_from_sdp_section(sdp, "audio");
        let in_audio = |prefix: &str| {
            audio
                .lines()
                .find_map(|l| l.trim_end().strip_prefix(prefix).map(str::to_string))
                .or_else(|| line(prefix))
        };
        Some(Self {
            ice_ufrag: in_audio("a=ice-ufrag:")?,
            ice_pwd: in_audio("a=ice-pwd:")?,
            fingerprint,
            candidates,
            video: offered_video(sdp, &sections),
            sharing: {
                let main_pt = offered_video(sdp, &sections).map(|v| v.payload_type);
                offered_sharing(sdp, &sections, main_pt)
            },
            dtmf_pt: dtmf_payload_type(&audio),
            dtmf48_pt: super::audio_codec::dtmf_payload_type(&audio, 48000),
            opus_pt: super::audio_codec::opus_payload_type(&audio),
            much_pt: super::much::payload_type(&audio),
            slots: super::meeting_media::answered_slots(sdp),
            data_stream: super::meeting_media::data_stream(sdp),
            share_slot: super::meeting_media::answered_share(sdp),
            camera_stream: super::meeting_media::stream_id(sdp, super::meeting_media::CAMERA_MID),
            sections,
            audio_mid,
            setup: in_audio("a=setup:").unwrap_or_else(|| "actpass".into()),
            e2ee: sdp.lines().any(|l| l.trim_end() == E2EE_ATTRIBUTE),
            twcc_id: super::twcc::offered_extension_id(sdp),
            media_processor: looks_like_media_processor(sdp),
        })
    }

    /// The codec the call sends with: Opus when the peer takes it, else
    /// PCMU.
    pub fn codec(&self) -> super::audio_codec::Codec {
        // OST_AUDIO_CODEC=pcmu: send G.711 even when Opus is offered
        // (diagnostics).
        let pcmu_only =
            std::env::var("OST_AUDIO_CODEC").is_ok_and(|v| v.eq_ignore_ascii_case("pcmu"));
        match self.opus_pt {
            Some(pt) if cfg!(feature = "audio") && !pcmu_only => {
                super::audio_codec::Codec::Opus(pt)
            }
            _ => super::audio_codec::Codec::Pcmu,
        }
    }

    /// The telephone-event payload type matching [`Self::codec`]'s clock.
    pub fn dtmf_for_codec(&self) -> Option<u8> {
        match self.codec() {
            super::audio_codec::Codec::Opus(_) => self.dtmf48_pt,
            super::audio_codec::Codec::Pcmu => self.dtmf_pt,
        }
    }

    /// Whether the peer offered PCMU, the codec we send.
    pub fn offers_pcmu(&self, sdp: &str) -> bool {
        audio_section(sdp)
            .and_then(|a| a.lines().next().map(str::to_string))
            .is_some_and(|m| m.split_whitespace().skip(3).any(|f| f == "0"))
    }
}

fn audio_section(sdp: &str) -> Option<String> {
    let start = sdp.find("m=audio")?;
    let rest = &sdp[start..];
    let end = rest[1..].find("\nm=").map(|i| i + 1).unwrap_or(rest.len());
    Some(rest[..end].to_string())
}

/// Our side of the answer.
pub struct LocalAudio {
    pub socket: Arc<UdpSocket>,
    /// The TURN allocation our relay candidate stands for, if gathering
    /// got one (released when the call ends, or when this is dropped
    /// unused).
    pub relay: Option<super::turn::TurnClient>,
    /// Teams' `relay` ICE transport policy (a test-harness switch,
    /// super::relays::ice_policy): only the relay candidate is offered,
    /// and checks and media go only through the relay.
    pub relay_only: bool,
    pub ufrag: String,
    pub pwd: String,
    pub ssrc: u32,
    pub candidates: Vec<ice::IceCandidate>,
    pub identity: DtlsIdentity,
    /// Our video SSRC (used for RTCP feedback even before we send video).
    pub video_ssrc: u32,
    /// Our screen-sharing SSRC.
    pub share_ssrc: u32,
    /// The answer accepted the peer's video: receive and show it.
    pub receive_video: bool,
    /// Our camera starts on: our video line sends from the start (else it
    /// only receives until a re-offer turns the camera on, as Teams does).
    pub camera_on: bool,
    /// The telephone-event payload type to put in our SDP (the peer's when
    /// answering, ours when offering); None leaves DTMF out.
    pub dtmf_pt: Option<u8>,
    /// A meeting or group call: our offer has receive slots and a data
    /// line, and others' video comes through the media control plane.
    pub meeting: bool,
    /// The transport-wide sequence extension's id (ours when offering;
    /// the processor's offer's when answering it).
    pub twcc_id: u8,
    /// Transport-wide congestion control in this call: the other side
    /// learns our downlink from our feedback (and sizes what it sends us
    /// to it), we our uplink from theirs. Meetings and our own offers
    /// always; an answer only when the offer had the extension (an
    /// answer can't add one).
    pub twcc: bool,
    /// When we answered a meeting processor's own offer: the payload types
    /// it then sends others' video and the presenter's screen with (slots,
    /// sharing). Otherwise it sends with our offer's types.
    pub answered_pts: Option<(u8, u8)>,
    /// The call starts muted, held, or without audio: set before its send
    /// loop starts, so not one microphone frame goes out before the
    /// caller's own `set_muted` / `set_held` / `set_no_audio`.
    pub start_muted: bool,
    pub start_held: bool,
    pub start_no_audio: bool,
    /// The call's mute, handed in by whoever starts the call (placed,
    /// answered, joined, moved, transferred: [`with_call_mute`]): the
    /// session's own mute is this same flag, so a click reaches the call
    /// from before its request goes out (TASK-1131). None: its own, from
    /// `start_muted`.
    pub mute: Option<Arc<AtomicBool>>,
}

tokio::task_local! {
    static CALL_MUTE: Arc<AtomicBool>;
}

/// Runs `f` (a call being placed, answered, joined or moved) with `mute`
/// as the mute of the call it starts: the media prepared in it
/// ([`LocalAudio::prepare`], in `f`'s own task) takes that flag as its own.
pub async fn with_call_mute<F: std::future::Future>(mute: Arc<AtomicBool>, f: F) -> F::Output {
    CALL_MUTE.scope(mute, f).await
}

impl LocalAudio {
    /// Bind the media socket and gather its candidates, as Teams does:
    /// host, server-reflexive (Teams' relay as the STUN server) and relay
    /// (a TURN allocation on Teams' relays), in that order. Without relays
    /// (no token, no answer) the call goes with host and server-reflexive,
    /// or host alone.
    pub async fn prepare() -> Result<Self> {
        let socket = UdpSocket::bind("0.0.0.0:0")
            .await
            .context("Bind media socket")?;
        let port = socket.local_addr()?.port();
        let local_ip = super::sdp::get_local_ip();
        let host = ice::IceCandidate {
            foundation: "1".into(),
            component: 1,
            transport: ice::Transport::Udp,
            priority: HOST_PRIORITY,
            address: local_ip.clone(),
            port,
            candidate_type: ice::CandidateType::Host,
            raddr: None,
            rport: None,
        };
        let policy = super::relays::ice_policy();
        let gathered = super::relays::gather(&socket, &host, policy).await;
        let (relay_candidate, relay) = match gathered.relay {
            Some((c, client)) => (Some(c), Some(client)),
            None => (None, None),
        };
        // (The server-reflexive one's base is the host candidate: raddr
        // and rport name it.)
        let candidates = super::relays::offered(host, gathered.srflx, relay_candidate, policy);
        let relay_only = policy == super::relays::IcePolicy::Relay;
        if relay_only {
            tracing::info!(
                relay = relay.is_some(),
                "ICE transport policy relay (test harness): relay candidates only"
            );
            if relay.is_none() {
                bail!("ICE transport policy relay: no relay candidate was gathered");
            }
        }
        for c in &candidates {
            tracing::debug!(candidate = %c.to_sdp_line(), "ICE candidate gathered");
        }
        Ok(Self {
            socket: Arc::new(socket),
            relay,
            relay_only,
            ufrag: super::sdp::generate_ice_ufrag(),
            pwd: super::sdp::generate_ice_pwd(),
            ssrc: super::video::generate_ssrc(),
            candidates,
            identity: DtlsIdentity::generate()?,
            video_ssrc: super::video::generate_ssrc(),
            share_ssrc: super::video::generate_ssrc(),
            receive_video: false,
            camera_on: false,
            dtmf_pt: Some(PT_DTMF_DEFAULT),
            meeting: false,
            twcc_id: super::twcc::EXTENSION_ID,
            twcc: true,
            answered_pts: None,
            start_muted: false,
            start_held: false,
            start_no_audio: false,
            mute: CALL_MUTE.try_with(Arc::clone).ok(),
        })
    }

    /// Before answering a 1:1 offer: transport-wide congestion control
    /// with the offer's extension id, or none when it has none, or when the
    /// id needs RFC 8285's two-byte form (15 and up): we write only the
    /// one-byte form (`send_bwe::add_extension`), so the answer declines it.
    pub fn take_offered_twcc(&mut self, offer: &WebRtcOffer) {
        let id = offer.twcc_id.filter(|id| (1..=14).contains(id));
        self.twcc = id.is_some();
        self.twcc_id = id.unwrap_or(super::twcc::EXTENSION_ID);
    }

    /// After our 1:1 offer is answered: transport-wide congestion control
    /// only if the answer kept the extension (otherwise no feedback comes,
    /// and the send-side estimate would stay at its start). Meetings keep
    /// it as they had it.
    pub fn take_answered_twcc(&mut self, answer: &WebRtcOffer) {
        if !self.meeting {
            self.twcc = answer.twcc_id.is_some();
        }
    }

    /// An audio-only offer (PCMU, DTLS actpass) for placing a call.
    pub fn offer_sdp(&self) -> String {
        let port = self.public_port();
        let addr = self.public_address();
        let session_id = u64::from(self.ssrc) << 16 | 1;
        let mut s = String::new();
        s.push_str("v=0\r\n");
        s.push_str(&format!("o=- {session_id} 2 IN IP4 127.0.0.1\r\n"));
        s.push_str("s=-\r\nt=0 0\r\n");
        s.push_str(e2ee_line(None));
        s.push_str("a=group:BUNDLE 0\r\n");
        s.push_str("a=msid-semantic: WMS ost\r\n");
        s.push_str(&self.audio_section(port, &addr, "0", "actpass", self.dtmf_pt, None, self.twcc));
        s
    }

    /// An offer with audio and H.264 video (sendrecv), bundled, for a 1:1
    /// call: the callee's camera shows when they turn it on, and ours can
    /// go on and off without renegotiating.
    pub fn offer_sdp_with_video(&self) -> String {
        let port = self.public_port();
        let addr = self.public_address();
        let session_id = u64::from(self.ssrc) << 16 | 1;
        let mut s = String::new();
        s.push_str("v=0\r\n");
        s.push_str(&format!("o=- {session_id} 2 IN IP4 127.0.0.1\r\n"));
        s.push_str("s=-\r\nt=0 0\r\n");
        s.push_str(e2ee_line(None));
        s.push_str("a=group:BUNDLE 0 1 2 3\r\n");
        s.push_str("a=msid-semantic: WMS ost\r\n");
        s.push_str(&self.audio_section(port, &addr, "0", "actpass", self.dtmf_pt, None, self.twcc));
        s.push_str(&self.video_section(
            port,
            &addr,
            VideoLine {
                mid: VIDEO_MID,
                setup: "actpass",
                pt: PT_H264_OFFER,
                profile: "42e01f",
                direction: if self.camera_on {
                    "sendrecv"
                } else {
                    "recvonly"
                },
                label: "main-video",
                ssrc: self.video_ssrc,
                twcc: self.twcc,
                rtx: rtx_offered(PT_RTX_OFFER),
            },
        ));
        // Screen sharing, off until one side re-offers it (as Teams'
        // own offers have it).
        s.push_str(&self.video_section(
            port,
            &addr,
            VideoLine {
                mid: SHARE_MID,
                setup: "actpass",
                pt: PT_H264_SHARE_OFFER,
                profile: "42e01f",
                direction: "inactive",
                label: "applicationsharing-video",
                ssrc: self.share_ssrc,
                twcc: self.twcc,
                rtx: rtx_offered(PT_RTX_SHARE_OFFER),
            },
        ));
        // The data line give / take control runs on (TASK-0524). Teams
        // desktop 26334, called, never adds one of its own (26304 does, in
        // its first re-offer); when it places a call, it adds its own in a
        // re-offer once the call connects. So the caller offers it, and
        // ours is in our offer.
        s.push_str(&super::meeting_media::data_line(
            port,
            &addr,
            &self.ufrag,
            &self.pwd,
            &self.identity.fingerprint,
            self.ssrc.wrapping_add(1),
            DATA_MID_1TO1,
            "actpass",
        ));
        s
    }

    /// Our answer to a meeting processor's own offer (`canonical`: its
    /// offer with our mids, see [`MidMap`]), as Teams answers the move
    /// after a lobby admission: every line it offers answered in order —
    /// audio, our camera line (sendrecv), the receive slots (recvonly,
    /// SSRC range 1-1), screen sharing (sendrecv) and the data line —
    /// with our transport, DTLS `active`, and the H.264 type it offers on
    /// each line. Lines we have no use for are turned down. The mids are
    /// ours; [`MidMap::to_wire`] puts the processor's back.
    pub fn answer_sdp_meeting(&self, canonical: &str, offer: &WebRtcOffer) -> String {
        use super::meeting_media as mm;
        let port = self.public_port();
        let addr = self.public_address();
        let session_id = u64::from(self.ssrc) << 16 | 1;
        let slots: Vec<String> = mm::slot_mids().collect();
        let mut body = String::new();
        let mut bundle: Vec<&str> = Vec::new();
        for (mid, kind, proto_fmts) in &offer.sections {
            let h264 = || video_line(canonical, mid, None);
            let section = if kind == "audio" && *mid == offer.audio_mid {
                Some(self.audio_section(
                    port,
                    &addr,
                    mid,
                    "active",
                    offer.dtmf_pt,
                    Some(offer),
                    self.twcc,
                ))
            } else if kind == "video"
                && (mid == mm::CAMERA_MID || slots.contains(mid) || mid == mm::SHARE_MID)
            {
                h264().map(|v| {
                    // Our camera and sharing lines answer what the
                    // processor offers: a meeting we're invited into while
                    // someone presents offers its sharing line send-only
                    // (it only sends the screen), answered receive-only.
                    let offered = section_with_mid(canonical, mid)
                        .map(section_direction)
                        .unwrap_or("sendrecv");
                    let (direction, label, ssrc) = if mid == mm::CAMERA_MID {
                        (answer_to(offered), "main-video", self.video_ssrc)
                    } else if mid == mm::SHARE_MID {
                        (
                            answer_to(offered),
                            "applicationsharing-video",
                            self.share_ssrc,
                        )
                    } else {
                        ("recvonly", "main-video", 1)
                    };
                    // Retransmission for what we send (the receive slots
                    // don't NACK).
                    let sends = mid == mm::CAMERA_MID || mid == mm::SHARE_MID;
                    let section = self.video_section(
                        port,
                        &addr,
                        VideoLine {
                            mid,
                            setup: "active",
                            pt: v.payload_type,
                            profile: &v.profile,
                            direction,
                            label,
                            ssrc,
                            twcc: self.twcc,
                            rtx: v.rtx.filter(|_| sends),
                        },
                    );
                    // OST_VIDEO_NATIVE=1 (protocol research): a receive
                    // slot the processor offers X-H264UC on takes it first.
                    let native_offered = section_with_mid(canonical, mid).is_some_and(|t| {
                        t.to_ascii_lowercase()
                            .contains(&format!("a=rtpmap:{PT_X_H264UC} x-h264uc/"))
                    });
                    let native = if mid == mm::CAMERA_MID {
                        native_send()
                    } else {
                        slots.contains(mid) && std::env::var_os("OST_VIDEO_NATIVE").is_some()
                    };
                    // Our camera goes in X-H264UC when we answer it first.
                    #[cfg(feature = "video")]
                    if mid == mm::CAMERA_MID {
                        super::webrtc_video::set_native_camera(native && native_offered);
                    }
                    if native && native_offered {
                        with_native_codec(&section, v.payload_type)
                    } else {
                        section
                    }
                })
            } else if kind == "x-data" && mid == mm::DATA_MID {
                Some(
                    mm::data_section(
                        port,
                        &addr,
                        &self.ufrag,
                        &self.pwd,
                        &self.identity.fingerprint,
                        self.ssrc.wrapping_add(1),
                    )
                    .replace("a=setup:actpass", "a=setup:active"),
                )
            } else {
                None
            };
            match section {
                Some(s) => {
                    bundle.push(mid);
                    body.push_str(&s);
                }
                None => {
                    let fmt = proto_fmts.split_whitespace().nth(1).unwrap_or("0");
                    let proto = proto_fmts.split_whitespace().next().unwrap_or("RTP/SAVP");
                    body.push_str(&format!("m={kind} 0 {proto} {fmt}\r\nc=IN IP4 0.0.0.0\r\na=mid:{mid}\r\na=inactive\r\n"));
                }
            }
        }
        format!(
            "v=0\r\no=- {session_id} 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\na=group:BUNDLE {}\r\na=msid-semantic: WMS ost\r\n{body}",
            bundle.join(" ")
        )
    }

    /// A meeting or group call offer, as Teams makes it: audio, our camera
    /// line, receive slots for others' video, screen sharing, and the
    /// data line the media control plane runs on.
    pub fn offer_sdp_meeting(&self) -> String {
        use super::meeting_media as mm;
        let port = self.public_port();
        let addr = self.public_address();
        let session_id = u64::from(self.ssrc) << 16 | 1;
        let mids: Vec<String> = std::iter::once(mm::CAMERA_MID.to_string())
            .chain(mm::slot_mids())
            .chain([mm::SHARE_MID.to_string(), mm::DATA_MID.to_string()])
            .collect();
        let mut s = String::new();
        s.push_str("v=0\r\n");
        s.push_str(&format!("o=- {session_id} 2 IN IP4 127.0.0.1\r\n"));
        s.push_str("s=-\r\nt=0 0\r\n");
        s.push_str(&format!("a=group:BUNDLE 0 {}\r\n", mids.join(" ")));
        s.push_str("a=msid-semantic: WMS ost\r\n");
        s.push_str(&self.audio_section(port, &addr, "0", "actpass", self.dtmf_pt, None, self.twcc));
        let camera = self.video_section(
            port,
            &addr,
            VideoLine {
                mid: mm::CAMERA_MID,
                setup: "actpass",
                pt: PT_H264_OFFER,
                profile: "42e01f",
                // Teams offers its camera and sharing lines sendrecv and
                // turns them on and off with media descriptions, not
                // re-offers (a line described sending must be sendrecv).
                direction: "sendrecv",
                label: "main-video",
                ssrc: self.video_ssrc,
                twcc: self.twcc,
                rtx: rtx_offered(PT_RTX_OFFER),
            },
        );
        // OST_VIDEO_NATIVE_SEND=1 (protocol research, off by default): our
        // camera line offers Teams' native X-H264UC first, H.264 after it.
        if native_send() {
            s.push_str(&with_native_codec(&camera, PT_H264_OFFER));
        } else {
            s.push_str(&camera);
        }
        // OST_VIDEO_NATIVE=1 (protocol research, off by default): the
        // receive slots also offer Teams' native X-H264UC first, so the
        // processor may forward others' cameras in it.
        let native = std::env::var_os("OST_VIDEO_NATIVE").is_some();
        for mid in mm::slot_mids() {
            // Receive only: Teams writes these with the SSRC range 1-1.
            let section = self.video_section(
                port,
                &addr,
                VideoLine {
                    mid: &mid,
                    setup: "actpass",
                    pt: PT_H264_OFFER,
                    profile: "42e01f",
                    direction: "recvonly",
                    label: "main-video",
                    ssrc: 1,
                    twcc: self.twcc,
                    rtx: None,
                },
            );
            if native {
                s.push_str(&with_native_codec(&section, PT_H264_OFFER));
            } else {
                s.push_str(&section);
            }
        }
        s.push_str(&self.video_section(
            port,
            &addr,
            VideoLine {
                mid: mm::SHARE_MID,
                setup: "actpass",
                pt: PT_H264_SHARE_OFFER,
                profile: "42e01f",
                // Receiving whoever presents, and sending when we do.
                direction: "sendrecv",
                label: "applicationsharing-video",
                ssrc: self.share_ssrc,
                twcc: self.twcc,
                rtx: rtx_offered(PT_RTX_SHARE_OFFER),
            },
        ));
        s.push_str(&mm::data_section(
            port,
            &addr,
            &self.ufrag,
            &self.pwd,
            &self.identity.fingerprint,
            self.ssrc.wrapping_add(1),
        ));
        s
    }

    fn public_address(&self) -> String {
        self.default_candidate()
            .map(|c| c.address.clone())
            .unwrap_or_else(|| "0.0.0.0".into())
    }

    /// The m-lines' port: the default candidate's, so `c=` and `m=` name
    /// one transport address. (Behind a NAT that maps to another port, our
    /// socket's own port at the public address is nowhere; the media
    /// service then fails the call with "Invoke Transport Api failed".)
    fn public_port(&self) -> u16 {
        self.default_candidate()
            .map(|c| c.port)
            .or_else(|| self.socket.local_addr().ok().map(|a| a.port()))
            .unwrap_or(9)
    }

    /// The candidate `c=`/`m=` name: the server-reflexive one, else the
    /// relay one (a host address behind a NAT is nobody's to reach), else
    /// the first.
    fn default_candidate(&self) -> Option<&ice::IceCandidate> {
        let of = |t: ice::CandidateType| self.candidates.iter().find(|c| c.candidate_type == t);
        of(ice::CandidateType::ServerReflexive)
            .or_else(|| of(ice::CandidateType::Relay))
            .or(self.candidates.first())
    }

    /// One of our video m-lines (camera or screen sharing): H.264 with
    /// keyframe requests.
    fn video_section(&self, port: u16, addr: &str, line: VideoLine<'_>) -> String {
        let VideoLine {
            mid,
            setup,
            pt,
            profile,
            direction,
            label,
            ssrc,
            twcc,
            rtx,
        } = line;
        let mut s = String::new();
        match rtx {
            Some(r) => s.push_str(&format!("m=video {port} RTP/SAVP {pt} {r}\r\n")),
            None => s.push_str(&format!("m=video {port} RTP/SAVP {pt}\r\n")),
        }
        s.push_str(&format!("c=IN IP4 {addr}\r\n"));
        s.push_str(&format!("a=ice-ufrag:{}\r\n", self.ufrag));
        s.push_str(&format!("a=ice-pwd:{}\r\n", self.pwd));
        s.push_str(&format!("a=fingerprint:{}\r\n", self.identity.fingerprint));
        s.push_str(&format!("a=setup:{setup}\r\n"));
        s.push_str(&format!("a=mid:{mid}\r\n"));
        // Mirroring their direction; sending (when they take video) is
        // agreed up front so the camera can go on and off without
        // renegotiating.
        s.push_str(&format!("a={direction}\r\n"));
        s.push_str("a=rtcp-mux\r\n");
        s.push_str(&format!("a=rtpmap:{pt} H264/90000\r\n"));
        s.push_str(&format!(
            "a=fmtp:{pt} level-asymmetry-allowed=1;packetization-mode=1;profile-level-id={profile}\r\n"
        ));
        if let Some(r) = rtx {
            s.push_str(&format!("a=rtpmap:{r} rtx/90000\r\n"));
            s.push_str(&format!("a=fmtp:{r} apt={pt}\r\n"));
        }
        s.push_str("a=x-signaling-fb:* x-message app send:src recv:src,vc\r\n");
        if twcc {
            s.push_str(&format!(
                "a=extmap:{} {}\r\n",
                self.twcc_id,
                super::twcc::EXTENSION_URI
            ));
            s.push_str("a=rtcp-fb:* transport-cc\r\n");
        }
        s.push_str("a=rtcp-rsize\r\n");
        if rtx.is_some() {
            s.push_str(&format!("a=rtcp-fb:{pt} nack\r\n"));
        }
        s.push_str(&format!("a=rtcp-fb:{pt} nack pli\r\n"));
        s.push_str(&format!("a=rtcp-fb:{pt} ccm fir\r\n"));
        s.push_str(&format!("a=label:{label}\r\n"));
        // Only the SSRC range, as Teams' own clients write it: Teams then
        // names the stream after the line's label (`applicationsharingVideo-
        // <ssrc>` for a shared screen), which is how it knows what it is.
        // With RTX, the range takes in the RTX stream's SSRC too, and the
        // FID group pairs the two (as Teams writes its own).
        match rtx {
            Some(_) => {
                let r = super::rtx::rtx_ssrc(ssrc);
                s.push_str(&format!(
                    "a=x-ssrc-range:{}-{}\r\n",
                    ssrc.min(r),
                    ssrc.max(r)
                ));
                s.push_str(&format!("a=ssrc-group:FID {ssrc} {r}\r\n"));
            }
            None => s.push_str(&format!("a=x-ssrc-range:{0}-{0}\r\n", ssrc)),
        }
        s
    }

    /// Our audio m-line. Offering (`answering` None): Opus first, as Teams
    /// offers it, then PCMU, with telephone-event at both clocks when
    /// `dtmf` is set. Answering: the codec we'll send (Opus when the peer
    /// offered it) and the peer's telephone-event at its clock.
    fn audio_section(
        &self,
        port: u16,
        addr: &str,
        mid: &str,
        setup: &str,
        dtmf: Option<u8>,
        answering: Option<&WebRtcOffer>,
        twcc: bool,
    ) -> String {
        let opus = cfg!(feature = "audio");
        // (payload type, rtpmap, fmtp)
        let mut formats: Vec<(u8, String, Option<String>)> = Vec::new();
        match answering {
            None => {
                // Spatial audio: each speaker's own audio (Teams' MUCHv2,
                // offered first while spatial audio is on and the speaker
                // can play it). OST_OFFER_MUCH=1 offers it regardless.
                if self.meeting
                    && (super::spatial::wants_unmixed() || std::env::var("OST_OFFER_MUCH").is_ok())
                {
                    formats.push((super::much::PAYLOAD_TYPE, super::much::RTPMAP.into(), None));
                }
                if opus {
                    formats.push((
                        PT_OPUS,
                        "opus/48000/2".into(),
                        Some("minptime=10;useinbandfec=1".into()),
                    ));
                }
                formats.push((PT_PCMU, "PCMU/8000".into(), None));
                if let Some(d) = dtmf {
                    if opus {
                        formats.push((
                            PT_DTMF_48K,
                            "telephone-event/48000".into(),
                            Some("0-15".into()),
                        ));
                    }
                    formats.push((d, "telephone-event/8000".into(), Some("0-15".into())));
                }
            }
            Some(offer) => {
                match offer.codec() {
                    super::audio_codec::Codec::Opus(pt) => formats.push((
                        pt,
                        "opus/48000/2".into(),
                        Some("minptime=10;useinbandfec=1".into()),
                    )),
                    super::audio_codec::Codec::Pcmu => {
                        formats.push((PT_PCMU, "PCMU/8000".into(), None))
                    }
                }
                if let Some(d) = offer.dtmf_for_codec() {
                    let clock = offer.codec().dtmf_clock();
                    formats.push((d, format!("telephone-event/{clock}"), Some("0-15".into())));
                }
            }
        }
        let mut s = String::new();
        let pts: Vec<String> = formats.iter().map(|f| f.0.to_string()).collect();
        s.push_str(&format!("m=audio {port} RTP/SAVP {}\r\n", pts.join(" ")));
        s.push_str(&format!("c=IN IP4 {addr}\r\n"));
        for c in &self.candidates {
            // to_sdp_line() omits the "a=" prefix.
            s.push_str("a=");
            s.push_str(&c.to_sdp_line());
            s.push_str("\r\n");
        }
        s.push_str(&format!("a=ice-ufrag:{}\r\n", self.ufrag));
        s.push_str(&format!("a=ice-pwd:{}\r\n", self.pwd));
        s.push_str(&format!("a=fingerprint:{}\r\n", self.identity.fingerprint));
        s.push_str(&format!("a=setup:{setup}\r\n"));
        s.push_str(&format!("a=mid:{mid}\r\n"));
        s.push_str("a=sendrecv\r\n");
        s.push_str("a=rtcp-mux\r\n");
        for (pt, map, _) in &formats {
            s.push_str(&format!("a=rtpmap:{pt} {map}\r\n"));
        }
        for (pt, _, fmtp) in &formats {
            if let Some(f) = fmtp {
                s.push_str(&format!("a=fmtp:{pt} {f}\r\n"));
            }
        }
        // We take dominant speaker history (Teams' audio lines say so).
        s.push_str("a=x-signaling-fb:* x-message app recv:dsh\r\n");
        if twcc {
            s.push_str(&format!(
                "a=extmap:{} {}\r\n",
                self.twcc_id,
                super::twcc::EXTENSION_URI
            ));
            s.push_str("a=rtcp-fb:* transport-cc\r\n");
        }
        s.push_str(&format!("a=x-ssrc-range:{0}-{0}\r\n", self.ssrc));
        s.push_str(&format!("a=ssrc:{} cname:ost\r\n", self.ssrc));
        // Teams pairs streams by label.
        s.push_str("a=label:main-audio\r\n");
        s
    }

    /// The SDP answer: audio (PCMU, DTLS active) bundled alone; every other
    /// offered m-line is rejected with port 0.
    pub fn answer_sdp(&self, offer: &WebRtcOffer) -> String {
        self.answer_sdp_with(offer, false)
    }

    /// The SDP answer, also accepting the peer's main video when `video`
    /// is set and it offered H.264 we decode (bundled with the audio, so
    /// one socket and one DTLS handshake carry both).
    pub fn answer_sdp_with(&self, offer: &WebRtcOffer, video: bool) -> String {
        // The transport-wide extension only as offered, with its id: an
        // answer can't add one (take_offered_twcc sets ours from the offer).
        let twcc = self.twcc && offer.twcc_id == Some(self.twcc_id);
        // A call answered this way negotiates H.264 only.
        #[cfg(feature = "video")]
        super::webrtc_video::set_native_camera(false);
        let port = self.public_port();
        let addr = self.public_address();
        let session_id = u64::from(self.ssrc) << 16 | 1;
        let video = offer.video.as_ref().filter(|_| video);
        // Screen sharing is accepted whenever we can decode it, in audio
        // calls too (as Teams allows), and even while inactive so the other
        // side can turn it on in a re-offer.
        let sharing = offer.sharing.as_ref().filter(|_| cfg!(feature = "video"));
        let mut s = String::new();
        s.push_str("v=0\r\n");
        s.push_str(&format!("o=- {session_id} 2 IN IP4 127.0.0.1\r\n"));
        s.push_str("s=-\r\nt=0 0\r\n");
        let bundle: Vec<&str> = std::iter::once(offer.audio_mid.as_str())
            .chain(video.map(|v| v.mid.as_str()))
            .chain(sharing.map(|v| v.mid.as_str()))
            .collect();
        s.push_str(e2ee_line(Some(offer)));
        s.push_str(&format!("a=group:BUNDLE {}\r\n", bundle.join(" ")));
        s.push_str("a=msid-semantic: WMS ost\r\n");
        for (mid, kind, proto_fmts) in &offer.sections {
            if *mid == offer.audio_mid {
                // DTMF only with the payload type the peer offered.
                s.push_str(&self.audio_section(
                    port,
                    &addr,
                    mid,
                    "active",
                    offer.dtmf_pt,
                    Some(offer),
                    twcc,
                ));
            } else if let Some(v) = video.filter(|v| v.mid == *mid) {
                s.push_str(&self.video_section(
                    port,
                    &addr,
                    VideoLine {
                        mid,
                        setup: "active",
                        pt: v.payload_type,
                        profile: &v.profile,
                        // We send only with the camera on; otherwise we
                        // just take theirs.
                        direction: if self.camera_on {
                            v.answer_direction()
                        } else if v.sends {
                            "recvonly"
                        } else {
                            "inactive"
                        },
                        label: "main-video",
                        ssrc: self.video_ssrc,
                        twcc,
                        rtx: v.rtx,
                    },
                ));
            } else if let Some(sh) = sharing.filter(|v| v.mid == *mid) {
                s.push_str(&self.video_section(
                    port,
                    &addr,
                    VideoLine {
                        mid,
                        setup: "active",
                        pt: sh.payload_type,
                        profile: &sh.profile,
                        direction: sh.answer_direction(),
                        label: "applicationsharing-video",
                        ssrc: self.share_ssrc,
                        twcc,
                        rtx: sh.rtx,
                    },
                ));
            } else {
                let fmt = proto_fmts.split_whitespace().nth(1).unwrap_or("0");
                let proto = proto_fmts.split_whitespace().next().unwrap_or("RTP/SAVP");
                s.push_str(&format!("m={kind} 0 {proto} {fmt}\r\n"));
                s.push_str("c=IN IP4 0.0.0.0\r\n");
                s.push_str(&format!("a=mid:{mid}\r\n"));
                s.push_str("a=inactive\r\n");
            }
        }
        s
    }
}

/// Media counters.
#[derive(Debug, Default, Clone, Copy)]
pub struct WebRtcStats {
    pub packets_sent: u64,
    /// Audio payload bytes sent (Opus grows with speech).
    pub audio_bytes_sent: u64,
    /// Audio samples decoded so far, and the arrivals of this second (for
    /// Teams' network strength).
    pub audio_samples_received: u64,
    pub audio_loss: super::network_quality::LossCounter,
    /// The peer's latest report on our audio: jitter (seconds) and the
    /// fraction lost.
    pub remote_jitter: Option<f64>,
    pub remote_loss: Option<f64>,
    pub packets_received: u64,
    pub bytes_received: u64,
    /// RTP packets that arrived but didn't decrypt (diagnostics).
    pub packets_undecryptable: u64,
}

/// A running WebRTC audio session; dropping it stops the media.
pub struct WebRtcAudioSession {
    tasks: super::task_guard::TaskSet,
    /// The peer ICE chose, and whether through our relay.
    route: Arc<Mutex<Option<Route>>>,
    /// Teams' network strength for this call (0 Good, 1 Poor, 2 Bad),
    /// rated every second.
    strength: Arc<std::sync::atomic::AtomicU8>,
    /// Its call health counts (made by `call_health::new_session`, fed by
    /// its receive loop): what the reconnect watch reads while its call is
    /// the one shown, held calls' sessions keeping theirs.
    health: Arc<super::call_health::Media>,
    /// What sending our camera needs: the socket, the peer, SRTP, and the
    /// negotiated video payload type and our SSRC.
    #[cfg(feature = "video")]
    video_out: Option<VideoOut>,
    #[cfg(feature = "video")]
    camera: Option<(
        super::webrtc_video::VideoSender,
        tokio::task::JoinHandle<()>,
    )>,
    /// The camera device it was turned on with (taken up again when the
    /// media moves to a new session).
    #[cfg(feature = "video")]
    camera_device: Option<String>,
    /// A meeting processor numbered our lines its own way (after it moved
    /// the call to itself): its mids against ours.
    mid_map: std::sync::Mutex<Option<MidMap>>,
    /// What sending our screen needs, and the sharing line's mid.
    #[cfg(feature = "video")]
    share_out: Option<(VideoOut, std::sync::Mutex<String>)>,
    /// The receive route of the sharing line we're to add (TASK-0523): its
    /// payload type and SSRC range, which move to a line the other side
    /// adds instead.
    #[cfg(feature = "video")]
    share_route: Option<(
        Arc<std::sync::atomic::AtomicU8>,
        Arc<std::sync::atomic::AtomicU64>,
    )>,
    /// Our screen, while we share it.
    #[cfg(feature = "video")]
    share: Option<(
        super::webrtc_video::VideoSender,
        tokio::task::JoinHandle<()>,
    )>,
    /// The description we last sent (answer, re-answer or accepted
    /// re-offer): what our own re-offers start from.
    current_sdp: std::sync::Mutex<String>,
    /// A 1:1 call leg's limits-only re-offers, paced, and its
    /// renegotiations counted for the net (TASK-1007); shared with the
    /// session a new offer moves the leg to.
    reoffer_pace: super::reoffer_pace::LegPace,
    /// Our re-offer awaiting the other side's answer: its SDP, its version,
    /// what it changes and its token ([`Self::pending_reoffer`]).
    pending_offer: std::sync::Mutex<Option<(String, u64, Reoffer, u64)>>,
    /// Our re-offer dropped by glare (the other side re-offered while it
    /// waited, or refused it while renegotiating itself), to go again once
    /// theirs is answered ([`Self::take_glare_resend`]), and how many times
    /// one has gone again since an answer last came.
    glare_resend: std::sync::Mutex<(Option<Reoffer>, u32)>,
    /// A 1:1 call answered without a screen-sharing line (TASK-0523): ours,
    /// not yet negotiated, which our first share's re-offer adds (as Teams
    /// adds its own when it shares).
    added_share_line: std::sync::Mutex<Option<String>>,
    /// What's negotiated as sending: (our camera, our screen).
    negotiated: std::sync::Mutex<(bool, bool)>,
    /// The x-much2 payload type the meeting sends each speaker's audio
    /// with (0: the mix); renegotiated as spatial audio is turned on or off.
    much_pt: Arc<std::sync::atomic::AtomicU8>,
    /// A meeting's call (x-much2 applies).
    meeting: bool,
    /// The mid of our camera's video line.
    #[cfg(feature = "video")]
    video_mid: Option<String>,
    /// The peer's video, decoded and published as the "remote" frame.
    #[cfg(feature = "video")]
    _video_rx: Vec<Arc<super::webrtc_video::VideoReceiver>>,
    /// In a meeting: others' video and the control plane asking for it.
    meeting_video: Option<super::meeting_media::MeetingVideo>,
    /// A 1:1 call's DTLS session, kept for the data channel a re-offer may
    /// ask for (TASK-0503); taken when that channel starts.
    p2p_dtls: std::sync::Mutex<Option<openssl::ssl::SslStream<DtlsIo>>>,
    /// A 1:1 call's data channel (give / take control, real-time text),
    /// once a re-offer asked for it and we took it.
    peer_data: std::sync::Mutex<Option<super::meeting_media::MeetingVideo>>,
    /// Our data line's SSRC: our data source in a 1:1 call.
    data_ssrc: u32,
    /// The data line we answered in a 1:1 call (its mid and our section),
    /// answered the same in later re-offers.
    data_answer: std::sync::Mutex<Option<(String, String)>>,
    /// A 1:1 call: the other side's data source (its data line's SSRC),
    /// and whose share give / take control watches now.
    peer_source: std::sync::Mutex<Option<u32>>,
    peer_watching: std::sync::Mutex<Option<u32>>,
    /// Whose share it would watch (the last re-offer's), held or not.
    peer_wanted: std::sync::Mutex<Option<u32>>,
    /// A meeting's requests for what we send (see [`Self::control_video`]).
    #[cfg(feature = "video")]
    video_control: Option<Arc<VideoControl>>,
    /// What a meeting's processor asks our camera for.
    #[cfg(feature = "video")]
    send_control: Arc<super::webrtc_video::SendControl>,
    /// … and our screen.
    #[cfg(feature = "video")]
    #[cfg_attr(not(feature = "screencast"), allow(dead_code))]
    share_control: Arc<super::webrtc_video::SendControl>,
    /// The receive slots' SSRC ranges by mid, which re-offers may move.
    #[cfg(feature = "video")]
    slot_ranges: Vec<(String, Arc<std::sync::atomic::AtomicU64>)>,
    muted: Arc<AtomicBool>,
    /// On hold: nothing is sent or played until it's resumed.
    held: Arc<AtomicBool>,
    /// Without audio (joined without it, Don't use audio, the phone carries
    /// it): nothing of the microphone is sent and nothing is played, held or
    /// not, until audio is turned on. Not a hold: video, captions and give /
    /// take control go on, and resuming a hold leaves it as it is.
    no_audio: Arc<AtomicBool>,
    /// Dial-pad tones to send (RFC 4733 event codes), when negotiated.
    dtmf_tx: Option<mpsc::UnboundedSender<u8>>,
    /// The SDP we last sent, and its session version, for re-answers.
    local_sdp: std::sync::Mutex<(String, u64)>,
    /// The other side put the call on hold.
    held_by_peer: AtomicBool,
    /// The content type of the call's last SDP offer (ours start as
    /// [`signaling::OFFER_CONTENT_TYPE`]; a hold's music mixer offers
    /// `application/sdp-ngc-0.5`): our re-offers use it, or the call
    /// controller ends the call (OfferContentTypeNotConsistent, TASK-0480).
    offer_content_type: std::sync::Mutex<String>,
    /// A new session took over the call (the media moved): ending this one
    /// leaves the call's echo canceller and send estimate to it.
    superseded: AtomicBool,
    /// Both sides asked for an end-to-end encrypted call (`a=x-e2ee` in the
    /// offer and the answer) and its keys come from our DTLS handshake.
    e2ee: AtomicBool,
    /// Teams' end-to-end encryption verification numbers for this DTLS
    /// session (five 4-digit groups; see `super::e2ee`).
    security_numbers: Vec<String>,
    /// Our DTLS role, kept in re-answers: "active" (client) or "passive".
    dtls_role: &'static str,
    stats: Arc<Mutex<WebRtcStats>>,
    #[cfg(feature = "audio")]
    _capture: Option<audio::AudioCapture>,
    #[cfg(feature = "audio")]
    _playback: Option<audio::AudioPlayback>,
}

#[cfg(feature = "video")]
struct VideoOut {
    socket: Arc<MediaSocket>,
    peer: Route,
    srtp: Arc<Mutex<Option<srtp::SrtpStreams>>>,
    /// The payload type (moves when we take a sharing line the other side
    /// added, TASK-0523).
    pt: std::sync::atomic::AtomicU8,
    ssrc: u32,
    /// The line's RTP numbering, carried on by each sender in turn.
    rtp: Arc<super::webrtc_video::RtpLine>,
    /// Where the RTCP reader flags keyframe requests for the camera.
    keyframe_req: KeyframeSlot,
    bwe: Option<super::send_bwe::Shared>,
    /// The line's retransmission (TASK-0921).
    resend: Arc<super::rtx::Resender>,
}

impl Drop for WebRtcAudioSession {
    fn drop(&mut self) {
        let last = !self.superseded.load(Ordering::Relaxed);
        if last {
            super::send_bwe::reset();
            // X-H264UC was this call's; the next one starts in H.264.
            #[cfg(feature = "video")]
            super::webrtc_video::set_native_camera(false);
        }
        self.tasks.abort_all();
        #[cfg(feature = "audio")]
        if last {
            super::apm::stop();
        }
        #[cfg(feature = "video")]
        if let Some((_, fwd)) = self.camera.take() {
            fwd.abort();
        }
        // The screen's forwarding task too, as stop_share does: it isn't in
        // `tasks`, and would otherwise outlive the session.
        #[cfg(feature = "video")]
        if let Some((_, fwd)) = self.share.take() {
            fwd.abort();
        }
    }
}

impl WebRtcAudioSession {
    /// The peer ICE chose, and whether through our relay.
    pub async fn route(&self) -> Option<Route> {
        *self.route.lock().await
    }

    /// Its call health counts (see the field).
    pub fn health(&self) -> Arc<super::call_health::Media> {
        self.health.clone()
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
    }

    pub fn is_muted(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
    }

    /// The session's own mute (the flag handed in when the call started,
    /// if it was: TASK-1131).
    pub fn mute_flag(&self) -> Arc<AtomicBool> {
        self.muted.clone()
    }

    /// Put the call on hold (no audio either way) or resume it.
    pub fn set_held(&self, held: bool) {
        self.held.store(held, Ordering::Relaxed);
        if let Some(v) = &self.meeting_video {
            v.set_held(held);
        }
        if let Some(v) = self
            .peer_data
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            v.set_held(held);
        }
        // A 1:1 call's give / take control viewer role stops on hold and
        // starts again on resume (call waiting may have ended it).
        if !self.meeting {
            self.sync_peer_watching();
        }
    }

    /// Watch whose share a 1:1 call's last re-offer named, unless the call
    /// is held (then nobody's).
    fn sync_peer_watching(&self) {
        let want = (!self.is_held())
            .then(|| *self.peer_wanted.lock().unwrap_or_else(|e| e.into_inner()))
            .flatten();
        let mut watching = self.peer_watching.lock().unwrap_or_else(|e| e.into_inner());
        if *watching != want
            && self.screen_control(super::meeting_media::ControlCommand::Viewing(want))
        {
            tracing::info!(source = ?want, "1:1 call: screen control watches the other side's share");
            *watching = want;
        }
    }

    pub fn is_held(&self) -> bool {
        self.held.load(Ordering::Relaxed)
    }

    /// Take the call's audio away (joined without audio, Don't use audio,
    /// the phone carries it), or bring it back: nothing of the microphone
    /// goes out and nothing plays while it's away. Not a hold: its video,
    /// captions and give / take control go on, and a resume leaves it.
    pub fn set_no_audio(&self, no_audio: bool) {
        self.no_audio.store(no_audio, Ordering::Relaxed);
    }

    pub fn is_no_audio(&self) -> bool {
        self.no_audio.load(Ordering::Relaxed)
    }

    /// Whether the call's data session (a meeting's, or a 1:1 call's data
    /// line) is held: its words and give / take control dropped.
    #[cfg(test)]
    #[cfg_attr(ost_coverage, coverage(off))]
    pub(crate) fn data_held(&self) -> Option<bool> {
        if let Some(v) = &self.meeting_video {
            return Some(v.is_held());
        }
        self.peer_data
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|v| v.is_held())
    }

    /// Mark the call end-to-end encrypted (both SDPs carried `a=x-e2ee`).
    pub fn set_e2ee(&self, on: bool) {
        self.e2ee.store(on, Ordering::Relaxed);
    }

    /// Whether the call is end-to-end encrypted, as Teams counts it.
    pub fn is_e2ee(&self) -> bool {
        self.e2ee.load(Ordering::Relaxed)
    }

    /// Teams' verification numbers for this session when it is end-to-end
    /// encrypted (empty otherwise): what both sides' encryption cards show.
    pub fn e2ee_numbers(&self) -> Vec<String> {
        if self.is_e2ee() {
            self.security_numbers.clone()
        } else {
            Vec::new()
        }
    }

    /// Remember the SDP we sent (offer or answer), to answer re-offers.
    pub fn set_local_sdp(&self, sdp: &str) {
        *self.local_sdp.lock().unwrap_or_else(|e| e.into_inner()) = (sdp.to_string(), 2);
        *self.current_sdp.lock().unwrap_or_else(|e| e.into_inner()) = sdp.to_string();
    }

    /// A meeting processor that moved the call to itself numbers our lines
    /// its own way: keep its mids for re-answers and media descriptions.
    pub fn set_mid_map(&self, map: MidMap) {
        *self.mid_map.lock().unwrap_or_else(|e| e.into_inner()) = Some(map);
    }

    /// The mid the other side knows one of our lines by.
    pub fn wire_mid(&self, ours: &str) -> String {
        match &*self.mid_map.lock().unwrap_or_else(|e| e.into_inner()) {
            Some(m) => m.wire_mid(ours),
            None => ours.to_string(),
        }
    }

    /// A new session takes over this call: ending this one leaves the
    /// call's echo canceller and send estimate alone.
    pub fn supersede(&self) {
        self.superseded.store(true, Ordering::Relaxed);
    }

    /// A meeting session (receive slots and the media control plane).
    pub fn is_meeting(&self) -> bool {
        self.meeting_video.is_some()
    }

    /// The camera device our camera was last turned on with (None: the
    /// default one).
    pub fn camera_device(&self) -> Option<String> {
        #[cfg(feature = "video")]
        return self.camera_device.clone();
        #[cfg(not(feature = "video"))]
        None
    }

    /// How long to hold back the answer to a 1:1 peer's re-offer: zero
    /// unless it only asks for other video limits than the last one
    /// answered, again ([`super::reoffer_pace`]). A meeting's are answered
    /// at once.
    pub fn reoffer_hold(&self, offer: &str) -> Duration {
        // Glare: with a re-offer of ours waiting, theirs is answered at
        // once, so ours goes again without a held answer's wait.
        if self.meeting
            || self
                .pending_offer
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_some()
        {
            return Duration::ZERO;
        }
        self.reoffer_pace.lock().hold(offer)
    }

    /// The net when our camera should go off now to keep a 1:1 call from
    /// Teams' renegotiation limit: due once a call, at
    /// [`super::reoffer_pace::net_at`] (TASK-1007). Never in a meeting.
    /// Only while our camera sends; it stays due until it's spent
    /// ([`super::reoffer_pace::NetDue::spend`]), on this call's leg
    /// whatever call is shown by then.
    pub fn reoffer_net_due(&self) -> Option<super::reoffer_pace::NetDue> {
        if self.meeting || !self.camera_negotiated() {
            return None;
        }
        self.reoffer_pace.net_due(super::reoffer_pace::net_at())
    }

    /// A peer's new offer moved the call to this session: it takes the
    /// leg's pacer over from `from`, and counts that offer, as Teams counts
    /// the leg's renegotiations, not the session's.
    pub fn take_reoffer_pace(&mut self, from: &Self) {
        self.reoffer_pace.moved_from(&from.reoffer_pace);
    }

    /// Answer the peer's re-offer, noting whether it holds the call.
    ///
    /// Glare: when a re-offer of ours still waits for its answer, it is
    /// dropped (theirs is answered from what's negotiated, so ours no longer
    /// fits) and goes again after this answer ([`Self::take_glare_resend`]),
    /// as Teams does: its media session fails its own offer as glare and
    /// renegotiates again once the other side's negotiation completes.
    pub fn answer_reoffer(&self, offer: &str) -> Result<String> {
        let ours = self
            .pending_offer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        let mut g = self.local_sdp.lock().unwrap_or_else(|e| e.into_inner());
        if g.0.is_empty() {
            bail!("No earlier SDP to answer with");
        }
        if let Some((_, version, change, _)) = ours {
            tracing::info!(
                ?change,
                "glare: the other side re-offered while ours waited; ours goes again after this answer"
            );
            // Our dropped offer may still reach them: this answer is newer.
            g.1 = g.1.max(version);
            self.glare_resend
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .0 = Some(change);
        }
        g.1 += 1;
        let sdp = reanswer(&g.0, offer, g.1, self.dtls_role);
        let ours = g.0.clone();
        drop(g);
        let sdp = self.take_data_line(&ours, offer, sdp);
        #[cfg(feature = "video")]
        let sdp = self.take_offered_share_line(offer, sdp);
        // Only the RTX the re-offer still has (TASK-0921).
        let sdp = reconcile_rtx(&sdp, offer);
        // Both as on the wire, as refresh_rtx finds lines.
        #[cfg(feature = "video")]
        self.refresh_rtx(&sdp, offer);
        // Our mids for what the processor's re-offer says of our lines.
        let mapped = self
            .mid_map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|m| m.to_ours(offer));
        if !self.meeting {
            self.reoffer_pace.lock().answered(offer);
        }
        let offer = mapped.as_deref().unwrap_or(offer);
        // A re-offer that receives our camera says what the peer's level
        // takes now, as an answer to ours does. A 1:1 peer's re-offer may
        // be Teams' P2P video subscription fallback: its max-fs is the
        // tile's size (`subscribed_limits`). A meeting processor's isn't
        // (it asks by vdclc), and keeps the level's reading.
        #[cfg(feature = "video")]
        if let Some(ceiling) = self
            .video_mid
            .as_deref()
            .filter(|mid| answer_receives(offer, mid))
            .zip(self.video_out.as_ref())
            .and_then(|(mid, v)| {
                camera_ceiling(offer, mid, v.pt.load(Ordering::Relaxed), !self.meeting)
            })
        {
            self.send_control.set_ceiling(ceiling);
        }
        *self.current_sdp.lock().unwrap_or_else(|e| e.into_inner()) = sdp.clone();
        self.held_by_peer
            .store(offer_holds(offer), Ordering::Relaxed);
        // They stopped presenting: take their last shared frame down.
        if !offer_shares(offer) {
            super::frames::clear("share");
        }
        // A media processor's re-offer may renumber the receive slots.
        let slots = super::meeting_media::answered_slots(offer);
        let share = super::meeting_media::answered_share(offer);
        #[cfg(feature = "video")]
        for slot in slots.iter().chain(share.iter()) {
            if let Some((_, r)) = self.slot_ranges.iter().find(|(m, _)| *m == slot.mid) {
                r.store(pack_range(slot.ssrcs), Ordering::Relaxed);
            }
        }
        if let Some(v) = &self.meeting_video {
            v.update_slots(slots, share);
        }
        if !self.meeting {
            self.watch_peer_share(offer);
        }
        Ok(sdp)
    }

    /// A 1:1 call: whom give / take control watches. The call's roster
    /// names no data sources here (no media processor), so it comes from
    /// the re-offer: the other side presents when its sharing line sends,
    /// and its data source is its data line's SSRC.
    fn watch_peer_share(&self, offer: &str) {
        if let Some(s) = peer_data_source(offer) {
            let mut known = self.peer_source.lock().unwrap_or_else(|e| e.into_inner());
            if *known != Some(s) {
                *known = Some(s);
                // The call window names them by it (Give control, requests).
                crate::event_hub::publish(
                    crate::event_hub::EventKind::Call,
                    serde_json::json!({
                        "callAgentPath": "ost/screenControl/",
                        "body": {"type": "peer", "source": s},
                    })
                    .to_string(),
                );
            }
        }
        let want = offer_shares(offer)
            .then(|| *self.peer_source.lock().unwrap_or_else(|e| e.into_inner()))
            .flatten();
        *self.peer_wanted.lock().unwrap_or_else(|e| e.into_inner()) = want;
        self.sync_peer_watching();
    }

    /// Our screen-sharing line's mid.
    #[cfg(feature = "video")]
    fn share_mid(&self) -> Option<String> {
        self.share_out
            .as_ref()
            .map(|(_, m)| m.lock().unwrap_or_else(|e| e.into_inner()).clone())
    }

    /// A 1:1 call answered without a sharing line, whose re-offer adds the
    /// other side's (Teams desktop 26334 when it starts sharing, TASK-0523:
    /// `appsharing_3`, bundled, on the camera's payload type with an SSRC
    /// range of its own): taken in place of the line we'd add, answered as
    /// the offer has it (send-only: we receive), and our receiver and sender
    /// move to its payload type and SSRC range.
    #[cfg(feature = "video")]
    fn take_offered_share_line(&self, offer: &str, answer: String) -> String {
        if self.meeting {
            return answer;
        }
        let Some(theirs) = WebRtcOffer::parse(offer).and_then(|o| o.sharing) else {
            return answer;
        };
        let Some(section) = self
            .added_share_line
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
        else {
            // Taken already: each new share of theirs comes with new SSRCs
            // on the same line (Teams 26304's second share), which our
            // receive route follows, or its video goes to the camera's
            // (the payload type is the same).
            self.follow_share_range(offer, &theirs.mid);
            return answer;
        };
        if theirs.mid == ADDED_SHARE_MID {
            return answer;
        }
        let bundled = offer
            .lines()
            .find_map(|l| l.trim_end().strip_prefix("a=group:BUNDLE"))
            .is_some_and(|b| b.split_whitespace().any(|m| m == theirs.mid));
        let Some(text) = section_with_mid(offer, &theirs.mid) else {
            return answer;
        };
        if !bundled {
            tracing::info!(mid = %theirs.mid, "1:1 sharing line offered outside BUNDLE: turned down");
            return answer;
        }
        let range = section_ssrc_range(text);
        let ours = retarget_video_section(
            &section,
            PT_H264_SHARE_OFFER,
            theirs.payload_type,
            &theirs.profile,
            &theirs.mid,
            answer_to(section_direction(text)),
            self.dtls_role,
            theirs.rtx,
        );
        if let Some((pt, r)) = &self.share_route {
            pt.store(theirs.payload_type, Ordering::Relaxed);
            // Without Teams' range its video can't be told from the
            // camera's (the same payload type): none is taken.
            r.store(pack_range(range.unwrap_or(NO_SSRCS)), Ordering::Relaxed);
        }
        if let Some((v, mid)) = &self.share_out {
            v.pt.store(theirs.payload_type, Ordering::Relaxed);
            *mid.lock().unwrap_or_else(|e| e.into_inner()) = theirs.mid.clone();
        }
        *self
            .added_share_line
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        {
            let mut g = self.local_sdp.lock().unwrap_or_else(|e| e.into_inner());
            g.0 = with_added_line(&g.0, &theirs.mid, &ours);
        }
        tracing::info!(
            mid = %theirs.mid,
            pt = theirs.payload_type,
            ?range,
            "1:1 call: taking the other side's screen-sharing line"
        );
        with_answered_line(&answer, &theirs.mid, &ours)
    }

    /// The SSRC range of the other side's sharing line we took, as a
    /// re-offer now gives it.
    #[cfg(feature = "video")]
    fn follow_share_range(&self, offer: &str, mid: &str) {
        let Some((_, r)) = &self.share_route else {
            return;
        };
        let taken = self
            .share_out
            .as_ref()
            .is_some_and(|(_, m)| *m.lock().unwrap_or_else(|e| e.into_inner()) == mid);
        if let Some(range) = section_with_mid(offer, mid)
            .and_then(section_ssrc_range)
            .filter(|_| taken)
        {
            let packed = pack_range(range);
            if r.swap(packed, Ordering::Relaxed) != packed {
                tracing::info!(%mid, ?range, "1:1 call: the other side's share has new SSRCs");
            }
        }
    }

    /// A 1:1 call's re-offer asks for a data line (Teams desktop's, right
    /// after the call connects and with each share): answer it with ours on
    /// the call's transport, and start the data channel in our DTLS session
    /// the first time (TASK-0503). Give / take control runs on it; without
    /// it Teams turns Give control off and offers no Request control.
    fn take_data_line(&self, ours: &str, offer: &str, answer: String) -> String {
        if self.meeting {
            return answer;
        }
        let Some((mid, bundled)) = offered_data_line(offer) else {
            return answer;
        };
        if !bundled {
            // Teams lists it in BUNDLE with us (live, 2026-12-03); a line
            // of its own would need a transport of its own.
            tracing::info!(%mid, "1:1 data line offered outside BUNDLE: turned down");
            return answer;
        }
        let mut data = self.peer_data.lock().unwrap_or_else(|e| e.into_inner());
        if data.is_some() {
            // Answered before: the same line again.
            return match &*self.data_answer.lock().unwrap_or_else(|e| e.into_inner()) {
                Some((m, section)) if *m == mid => with_data_line(&answer, &mid, section),
                _ => answer,
            };
        }
        // In the call's own DTLS session.
        let Some(section) = p2p_data_section(ours, &mid, self.dtls_role, self.data_ssrc) else {
            return answer;
        };
        if !self.open_peer_data(&mut data, &mid, &section, peer_data_source(offer)) {
            return answer;
        }
        // Into what later re-offers are answered and ours made from, in
        // its place (the m-lines stay in step).
        {
            let mut g = self.local_sdp.lock().unwrap_or_else(|e| e.into_inner());
            g.0 = with_added_line(&g.0, &mid, &section);
        }
        with_data_line(&answer, &mid, &section)
    }

    /// A 1:1 call we placed with a data line (TASK-0524): when the answer
    /// takes it (bundled), the data channel opens in the call's DTLS
    /// session, as for a data line the other side offers.
    pub fn open_answered_data_line(&self, offer: &str, answer: &str) {
        if self.meeting {
            return;
        }
        let ours = offered_data_line(offer).map(|(m, _)| m);
        let Some((mid, bundled)) = offered_data_line(answer) else {
            tracing::info!("1:1 call: the answer turned our data line down");
            return;
        };
        if ours.as_deref() != Some(mid.as_str()) || !bundled {
            return;
        }
        let Some(section) = sections(offer)
            .into_iter()
            .find(|(m, _)| m.as_deref() == Some(mid.as_str()))
            .map(|(_, t)| t.replace("a=setup:actpass", &format!("a=setup:{}", self.dtls_role)))
        else {
            return;
        };
        let mut data = self.peer_data.lock().unwrap_or_else(|e| e.into_inner());
        if data.is_none() {
            self.open_peer_data(&mut data, &mid, &section, peer_data_source(answer));
        }
    }

    /// Open the 1:1 data channel on data line `mid` (our `section`) in the
    /// call's DTLS session; `remote`: the other side's data source.
    /// Whether it opened.
    fn open_peer_data(
        &self,
        data: &mut Option<super::meeting_media::MeetingVideo>,
        mid: &str,
        section: &str,
        remote: Option<u32>,
    ) -> bool {
        let Some(mut dtls) = self
            .p2p_dtls
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        else {
            tracing::info!("1:1 data line, but the DTLS session is gone: turned down");
            return false;
        };
        dtls.get_mut().wait = super::datachannel::RECV_WAIT;
        // RFC 8832: the DTLS client's channels are even, the server's odd.
        let stream = if self.dtls_role == "active" { 0 } else { 1 };
        let (tx, events) = super::datachannel::open(dtls, super::meeting_media::DATA_LABEL, stream);
        // The other side's data source: its data line's SSRC.
        let remote = remote.unwrap_or(u32::MAX - 1);
        tracing::info!(
            %mid,
            stream,
            source = self.data_ssrc,
            remote,
            "1:1 call: taking the data line, opening the data channel"
        );
        let session =
            super::meeting_media::MeetingVideo::start_peer(tx, events, self.data_ssrc, remote);
        // Opened while the call is held (call waiting): held from the start.
        session.set_held(self.is_held());
        *data = Some(session);
        *self.data_answer.lock().unwrap_or_else(|e| e.into_inner()) =
            Some((mid.to_string(), section.to_string()));
        true
    }

    /// The data channel's control plane: a meeting's, or a 1:1 call's.
    fn with_data<R>(&self, f: impl FnOnce(&super::meeting_media::MeetingVideo) -> R) -> Option<R> {
        if let Some(v) = &self.meeting_video {
            return Some(f(v));
        }
        self.peer_data
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(f)
    }

    /// In a meeting: show these video sources (roster `main-video`
    /// sourceIds, most wanted first); returns sourceId -> frame key for
    /// those that got a slot.
    pub fn show_videos(&self, sources: &[(i64, u32)]) -> std::collections::HashMap<i64, String> {
        self.meeting_video
            .as_ref()
            .map(|v| v.show(sources))
            .unwrap_or_default()
    }

    /// A meeting's controlVideoStreaming request for one of our streams
    /// (`sourceId`, and its `fmtParams` as "max-fs=…;max-br=…;…"): send it
    /// within those limits, starting with a keyframe for whoever now
    /// watches, as Teams' media stack does.
    pub fn control_video(&self, source_id: i64, fmt_params: &str) {
        #[cfg(feature = "video")]
        if let Some(h) = &self.video_control {
            h(source_id, &[format!("KeyFrame=1;{fmt_params}")]);
        }
        #[cfg(not(feature = "video"))]
        let _ = (source_id, fmt_params);
    }

    /// In a meeting: receive this presenter's screen (their
    /// applicationsharing-video sourceId), or stop.
    pub fn show_share(&self, source: Option<i64>) {
        if let Some(v) = &self.meeting_video {
            v.show_share(source);
        }
    }

    /// In a meeting: send what we typed for real-time text since the last.
    pub fn send_real_time_text(&self, text: &str) -> bool {
        self.with_data(|v| v.send_real_time_text(text)).is_some()
    }

    /// In a meeting: whether we are signing (Sign language mode).
    pub fn send_sign_language(&self, detected: bool, duration_ms: u64) -> bool {
        self.meeting_video
            .as_ref()
            .map(|v| v.send_sign_language(detected, duration_ms))
            .is_some()
    }

    /// Our data source id in a meeting, once the processor named it.
    pub fn data_source_id(&self) -> Option<u32> {
        // (A 1:1 call's channel sends as Teams' unknown source, as the
        // other side does: no id of our own to tell ours by.)
        self.meeting_video.as_ref().and_then(|v| v.source_id())
    }

    /// Give / take control of a shared screen (a meeting's data channel or
    /// a 1:1 call's).
    pub fn screen_control(&self, c: super::meeting_media::ControlCommand) -> bool {
        // No channel yet (a 1:1 call's comes with a re-offer): whether we
        // share or watch is taken up once it opens.
        super::meeting_media::remember_control_role(&c);
        self.with_data(|v| v.screen_control(c)).is_some()
    }

    /// The content type our re-offers carry: the one the call's offers
    /// last used.
    pub fn offer_content_type(&self) -> String {
        self.offer_content_type
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// An offer in this call used `content_type`: ours follow it.
    pub fn set_offer_content_type(&self, content_type: &str) {
        let t = content_type.trim();
        if !t.is_empty() {
            *self
                .offer_content_type
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = t.to_string();
        }
    }

    /// Whether the other side holds us, from an offer this session didn't
    /// answer itself (the one that moved the media to it).
    pub fn set_held_by_peer(&self, held: bool) {
        self.held_by_peer.store(held, Ordering::Relaxed);
    }

    /// The other side has the call on hold.
    pub fn is_held_by_peer(&self) -> bool {
        self.held_by_peer.load(Ordering::Relaxed)
    }

    /// Whether the call negotiated dial-pad tones (telephone-event).
    pub fn can_dtmf(&self) -> bool {
        self.dtmf_tx.is_some()
    }

    /// Send a dial-pad key (0-9, *, #, A-D) as an RFC 4733 tone.
    pub fn send_dtmf(&self, key: char) -> Result<()> {
        let event = dtmf_event(key).context("Not a dial-pad key")?;
        self.dtmf_tx
            .as_ref()
            .context("This call doesn't take dial-pad tones")?
            .send(event)
            .ok()
            .context("The call has ended")
    }

    pub async fn stats(&self) -> WebRtcStats {
        *self.stats.lock().await
    }

    /// Teams' network strength for this call.
    pub fn network_strength(&self) -> super::network_quality::Strength {
        match self.strength.load(Ordering::Relaxed) {
            0 => super::network_quality::Strength::Good,
            1 => super::network_quality::Strength::Poor,
            _ => super::network_quality::Strength::Bad,
        }
    }

    /// Whether this call negotiated video we can send.
    pub fn can_send_video(&self) -> bool {
        #[cfg(feature = "video")]
        return self.video_out.is_some();
        #[cfg(not(feature = "video"))]
        false
    }

    /// Turn our camera on or off (`device`: a V4L2 path, else the first).
    pub fn set_camera(&mut self, on: bool, device: Option<String>) -> Result<()> {
        #[cfg(feature = "video")]
        {
            if !on {
                if let Some((sender, fwd)) = self.camera.take() {
                    drop(sender);
                    fwd.abort();
                }
                if let Some(v) = &self.video_out {
                    *v.keyframe_req.lock().unwrap_or_else(|e| e.into_inner()) = None;
                }
                return Ok(());
            }
            if self.camera.is_some() {
                return Ok(());
            }
            let v = self.video_out.as_ref().context("This call has no video")?;
            self.camera_device = device.clone();
            let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
            let sender = super::webrtc_video::VideoSender::start(
                tx,
                v.pt.load(Ordering::Relaxed),
                v.rtp.clone(),
                device,
                Some(self.send_control.clone()),
                v.bwe.clone(),
            )?;
            *v.keyframe_req.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(sender.keyframe.clone());
            let fwd = tokio::spawn(forward_video(
                rx,
                v.socket.clone(),
                v.peer,
                v.srtp.clone(),
                super::call_health::Kind::VideoSend,
                v.ssrc,
                v.bwe.clone(),
                Some(v.rtp.clone()),
                Some(v.resend.clone()),
            ));
            self.camera = Some((sender, fwd));
            Ok(())
        }
        #[cfg(not(feature = "video"))]
        {
            let _ = (on, device);
            bail!("OST was built without video")
        }
    }

    /// Whether this call has a screen-sharing line we can send on.
    pub fn can_share(&self) -> bool {
        self.share_blocker().is_none()
    }

    /// Why we can't send a screen on this call (`None`: we can).
    pub fn share_blocker(&self) -> Option<&'static str> {
        #[cfg(feature = "screencast")]
        {
            let Some(mid) = self.share_mid() else {
                return Some("no screen-sharing line");
            };
            // Ours to add (TASK-0523).
            if self
                .added_share_line
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_some()
            {
                return None;
            }
            // Our SDP names lines as the other side does (a processor's
            // meeting offer numbers them its own way).
            let mid = self.wire_mid(&mid);
            let g = self.local_sdp.lock().unwrap_or_else(|e| e.into_inner());
            if g.0.is_empty() {
                return Some("no answer of ours recorded");
            }
            let open = sections(&g.0).iter().any(|(m, t)| {
                m.as_deref() == Some(mid.as_str()) && t.split_whitespace().nth(1) != Some("0")
            });
            if !open {
                let lines: Vec<String> = sections(&g.0)
                    .iter()
                    .map(|(m, t)| format!("{:?}={}", m, t.lines().next().unwrap_or_default()))
                    .collect();
                tracing::warn!(%mid, ?lines, "share: our SDP has no open line for the sharing mid");
            }
            (!open).then_some("our answer turned the sharing line down")
        }
        #[cfg(not(feature = "screencast"))]
        Some("built without screen sharing")
    }

    /// Our re-offer making `change` (camera or screen on or off), keeping
    /// the rest as negotiated; the answer goes to [`Self::take_reoffer_answer`].
    pub fn reoffer(&self, change: Reoffer) -> Result<String> {
        #[cfg(feature = "video")]
        {
            let mut pending = self.pending_offer.lock().unwrap_or_else(|e| e.into_inner());
            // One dropped by glare still waits to go again: as one waiting
            // for its answer, it goes first.
            if pending.is_some() || self.glare_waiting() {
                bail!("Another media change is still waiting for an answer");
            }
            match change {
                Reoffer::Share(_) if self.share_out.is_none() => {
                    bail!("This call has no screen-sharing line")
                }
                Reoffer::Camera(_) if self.video_mid.is_none() => bail!("This call has no video"),
                Reoffer::Unmixed(_) if !self.meeting => {
                    bail!("Only meetings send each speaker's own audio")
                }
                _ => {}
            }
            let (camera, share) =
                change.apply(*self.negotiated.lock().unwrap_or_else(|e| e.into_inner()));
            let mut lines: Vec<(&str, &str)> = Vec::new();
            if let Some(mid) = &self.video_mid {
                lines.push((mid, if camera { "sendrecv" } else { "recvonly" }));
            }
            let share_mid = self.share_mid();
            if let Some(mid) = &share_mid {
                lines.push((mid.as_str(), if share { "sendonly" } else { "recvonly" }));
            }
            let (base, version) = {
                let g = self.local_sdp.lock().unwrap_or_else(|e| e.into_inner());
                (g.0.clone(), g.1 + 1)
            };
            let current = self
                .current_sdp
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            if current.is_empty() {
                bail!("No earlier SDP to re-offer");
            }
            // Our share in a call with no sharing line yet (TASK-0523):
            // the line is added, sending.
            let added = self
                .added_share_line
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
                .filter(|_| matches!(change, Reoffer::Share(true)));
            if added.is_some() {
                lines.retain(|(mid, _)| *mid != ADDED_SHARE_MID);
            }
            let mut sdp = media_offer(&current, &base, &lines, version);
            if let Some(section) = added {
                sdp = with_added_line(
                    &sdp,
                    ADDED_SHARE_MID,
                    &section.replace("a=inactive", "a=sendonly"),
                );
            }
            if let Reoffer::Unmixed(on) = change {
                sdp = with_unmixed(&sdp, on);
            }
            let token = REOFFER_TOKENS.fetch_add(1, Ordering::Relaxed);
            *pending = Some((sdp.clone(), version, change, token));
            // Teams counts our offers towards the leg's limit too.
            if !self.meeting {
                self.reoffer_pace.lock().offered();
            }
            Ok(sdp)
        }
        #[cfg(not(feature = "video"))]
        {
            let _ = change;
            bail!("OST was built without video")
        }
    }

    /// The other side's answer to our re-offer: what it was for, and
    /// whether the answer takes it (it receives the camera or screen we
    /// offered to send). Our offer becomes our current description.
    pub fn take_reoffer_answer(&self, answer: &str) -> Result<(Reoffer, bool)> {
        let (sdp, version, change, _) = self
            .pending_offer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .context("No re-offer is waiting for an answer")?;
        #[cfg(feature = "video")]
        let accepted = match change {
            Reoffer::Share(true) => self
                .share_mid()
                .is_some_and(|mid| answer_receives(answer, &mid)),
            Reoffer::Camera(true) => self
                .video_mid
                .as_deref()
                .is_some_and(|mid| answer_receives(answer, mid)),
            Reoffer::Unmixed(on) => {
                // The media processor sends per speaker from now on when
                // its answer keeps x-much2, and the mix when it doesn't.
                let pt = audio_section(answer)
                    .as_deref()
                    .and_then(super::much::payload_type);
                self.much_pt.store(pt.unwrap_or(0), Ordering::Relaxed);
                tracing::info!(
                    asked = on,
                    per_speaker = pt.is_some(),
                    "meeting audio renegotiated"
                );
                pt.is_some() == on
            }
            _ => true,
        };
        #[cfg(not(feature = "video"))]
        let accepted = {
            let _ = answer;
            false
        };
        if accepted {
            let mut n = self.negotiated.lock().unwrap_or_else(|e| e.into_inner());
            *n = change.apply(*n);
        }
        // An answer that takes our camera says again what the peer's level
        // takes: a call whose first answer had no video (or a lower or
        // higher level) is held to this one's. Whatever the re-offer was
        // for: an answer refusing our screen can still lower the camera's.
        #[cfg(feature = "video")]
        if let Some(ceiling) = self
            .video_mid
            .as_deref()
            .filter(|mid| answer_receives(answer, mid))
            .zip(self.video_out.as_ref())
            .and_then(|(mid, v)| camera_ceiling(answer, mid, v.pt.load(Ordering::Relaxed), false))
        {
            self.send_control.set_ceiling(ceiling);
        }
        // The sharing line we added (TASK-0523), taken: it's ours from now
        // on, in what later re-offers are answered from.
        #[cfg(feature = "video")]
        if accepted && matches!(change, Reoffer::Share(true)) {
            let added = self
                .added_share_line
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
            if let Some(section) = added {
                let mut g = self.local_sdp.lock().unwrap_or_else(|e| e.into_inner());
                g.0 = with_added_line(
                    &g.0,
                    ADDED_SHARE_MID,
                    &section.replace("a=setup:actpass", &format!("a=setup:{}", self.dtls_role)),
                );
                tracing::info!("1:1 call: our screen-sharing line added");
            }
        }
        // Re-answers still mirror the first answer; the version moves on.
        {
            let mut g = self.local_sdp.lock().unwrap_or_else(|e| e.into_inner());
            g.1 = g.1.max(version);
        }
        // An answer starts the glare count over.
        self.glare_resend
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .1 = 0;
        #[cfg(feature = "video")]
        self.refresh_rtx(&sdp, answer);
        *self.current_sdp.lock().unwrap_or_else(|e| e.into_inner()) =
            sdp.replace("a=setup:actpass", &format!("a=setup:{}", self.dtls_role));
        Ok((change, accepted))
    }

    /// What RTX each line we send on has after an offer/answer exchange
    /// (`ours` and `theirs`, one the offer and the other the answer, as
    /// sent and received): the RTX payload type both give the line's
    /// payload type, or none (TASK-0921). A line either leaves out keeps
    /// what it had. Lines are found by their mids on the wire, a meeting
    /// processor's own once it has moved the call ([`MidMap`]).
    #[cfg(feature = "video")]
    fn refresh_rtx(&self, ours: &str, theirs: &str) {
        let camera = self.video_mid.clone().zip(self.video_out.as_ref());
        let share = self
            .share_mid()
            .zip(self.share_out.as_ref().map(|(v, _)| v));
        for (mid, v) in camera.into_iter().chain(share) {
            let wire = self.wire_mid(&mid);
            let (Some(a), Some(b)) = (
                section_with_mid(ours, &wire),
                section_with_mid(theirs, &wire),
            ) else {
                continue;
            };
            let pt = v.pt.load(Ordering::Relaxed);
            let rtx = rtx_payload_type(a, pt).filter(|r| rtx_payload_type(b, pt) == Some(*r));
            if v.resend.payload_type(pt) != rtx {
                tracing::info!(%mid, pt, ?rtx, "video retransmission negotiated");
            }
            v.resend.set_payload_type(pt, rtx);
            v.rtp.set_resending(rtx.is_some());
        }
    }

    /// Drop our re-offer (the other side refused it, or it wasn't sent);
    /// nothing changes. Returns what it was for. What we offer or answer
    /// next is newer than it, in case it still reaches the other side.
    pub fn cancel_reoffer(&self) -> Option<Reoffer> {
        let dropped = self
            .pending_offer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        let (_, version, change, _) = dropped?;
        let mut g = self.local_sdp.lock().unwrap_or_else(|e| e.into_inner());
        g.1 = g.1.max(version);
        Some(change)
    }

    /// Our re-offer waiting for its answer: its token (never reused, in
    /// this session or any other) and what it changes.
    pub fn pending_reoffer(&self) -> Option<(u64, Reoffer)> {
        self.pending_offer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|(_, _, change, token)| (*token, *change))
    }

    /// No answer came to our re-offer `token` in
    /// [`REOFFER_ANSWER_TIMEOUT`]: it's dropped as refused, as Teams drops
    /// its own (what it was for), unless it was answered or replaced
    /// meanwhile (`None`). An answer that comes after changes nothing.
    pub fn expire_reoffer(&self, token: u64) -> Option<Reoffer> {
        {
            let pending = self.pending_offer.lock().unwrap_or_else(|e| e.into_inner());
            if pending.as_ref().map(|p| p.3) != Some(token) {
                return None;
            }
        }
        let change = self.cancel_reoffer()?;
        self.glare_resend
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .1 = 0;
        Some(change)
    }

    /// The other side refused our re-offer for glare (its own renegotiation
    /// was in progress): `change` goes again once theirs is answered.
    pub fn note_glare(&self, change: Reoffer) {
        self.glare_resend
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .0 = Some(change);
    }

    /// Whether a re-offer of ours dropped by glare waits to go again.
    pub fn glare_waiting(&self) -> bool {
        self.glare_resend
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .0
            .is_some()
    }

    /// Our re-offer dropped by glare, to send again now: `(change, true)`,
    /// or `(change, false)` once it went again [`GLARE_RETRIES`] times
    /// (given up, as refused). `None` when nothing waits.
    pub fn take_glare_resend(&self) -> Option<(Reoffer, bool)> {
        let mut g = self.glare_resend.lock().unwrap_or_else(|e| e.into_inner());
        let change = g.0.take()?;
        if g.1 >= GLARE_RETRIES {
            g.1 = 0;
            return Some((change, false));
        }
        g.1 += 1;
        Some((change, true))
    }

    /// Whether the meeting sends each speaker's own audio (x-much2).
    pub fn unmixed(&self) -> bool {
        self.much_pt.load(Ordering::Relaxed) != 0
    }

    /// Whether a re-offer of ours is waiting for its answer.
    pub fn reoffer_pending(&self) -> bool {
        self.pending_offer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    }

    /// (camera, screen) sending once `change` is made.
    pub fn negotiated_after(&self, change: Reoffer) -> (bool, bool) {
        change.apply(*self.negotiated.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Whether our camera line is negotiated as sending.
    pub fn camera_negotiated(&self) -> bool {
        self.negotiated.lock().unwrap_or_else(|e| e.into_inner()).0
    }

    /// Start sending a screen capture on the sharing line.
    #[cfg(feature = "screencast")]
    pub fn start_share(
        &mut self,
        capture: super::screencast::ScreenCapture,
        frames: std::sync::mpsc::Receiver<super::camera::YuvFrame>,
    ) -> Result<()> {
        self.stop_share();
        let (v, _) = self
            .share_out
            .as_ref()
            .context("This call has no screen-sharing line")?;
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
        let sender = super::webrtc_video::VideoSender::start_screen(
            tx,
            v.pt.load(Ordering::Relaxed),
            v.rtp.clone(),
            capture,
            frames,
            Some(self.share_control.clone()),
            v.bwe.clone(),
        )?;
        *v.keyframe_req.lock().unwrap_or_else(|e| e.into_inner()) = Some(sender.keyframe.clone());
        let fwd = tokio::spawn(forward_video(
            rx,
            v.socket.clone(),
            v.peer,
            v.srtp.clone(),
            super::call_health::Kind::ShareSend,
            v.ssrc,
            v.bwe.clone(),
            Some(v.rtp.clone()),
            Some(v.resend.clone()),
        ));
        self.share = Some((sender, fwd));
        Ok(())
    }

    /// Stop sending our screen (the capture ends with it).
    pub fn stop_share(&mut self) {
        #[cfg(feature = "video")]
        {
            if let Some((sender, fwd)) = self.share.take() {
                drop(sender);
                fwd.abort();
            }
            if let Some((v, _)) = &self.share_out {
                *v.keyframe_req.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
        }
    }

    /// Whether our shared screen went away by itself (the window closed,
    /// or sharing was stopped from the desktop).
    pub fn share_ended(&self) -> bool {
        #[cfg(feature = "video")]
        return self.share.as_ref().is_some_and(|(s, _)| s.ended());
        #[cfg(not(feature = "video"))]
        false
    }

    /// Whether we're sending our screen.
    pub fn is_sharing(&self) -> bool {
        #[cfg(feature = "video")]
        return self.share.is_some();
        #[cfg(not(feature = "video"))]
        false
    }

    pub fn camera_on(&self) -> bool {
        #[cfg(feature = "video")]
        return self.camera.is_some();
        #[cfg(not(feature = "video"))]
        false
    }

    /// Answerer side: ICE controlled, DTLS client (we answered `active`).
    pub async fn start(local: LocalAudio, offer: WebRtcOffer) -> Result<Self> {
        #[cfg(feature = "video")]
        let mut offer = offer;
        // A 1:1 call offered without a screen-sharing line (Teams desktop
        // 26334's own calls, TASK-0523): ours is ready, receiving and
        // sending on our payload type, and goes into our first share's
        // re-offer.
        #[cfg(feature = "video")]
        let added = (local.receive_video && !local.meeting && offer.sharing.is_none()).then(|| {
            offer.sharing = Some(OfferedVideo {
                mid: ADDED_SHARE_MID.into(),
                payload_type: PT_H264_SHARE_OFFER,
                profile: "42e01f".into(),
                fmtp: String::new(),
                ssrc: None,
                sends: false,
                receives: false,
                rtx: None,
            });
            let port = local.public_port();
            local.video_section(
                port,
                &local.public_address(),
                VideoLine {
                    mid: ADDED_SHARE_MID,
                    setup: "actpass",
                    pt: PT_H264_SHARE_OFFER,
                    profile: "42e01f",
                    direction: "inactive",
                    label: "applicationsharing-video",
                    ssrc: local.share_ssrc,
                    twcc: local.twcc,
                    rtx: rtx_offered(PT_RTX_SHARE_OFFER),
                },
            )
        });
        let session = Self::start_with_role(local, offer, false, true).await?;
        #[cfg(feature = "video")]
        {
            *session
                .added_share_line
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = added;
        }
        Ok(session)
    }

    /// Offerer side: ICE controlling; DTLS role from the peer's answer
    /// (`active` makes us the server, `passive` the client).
    pub async fn start_as_offerer(local: LocalAudio, mut answer: WebRtcOffer) -> Result<Self> {
        let dtls_client = answer.setup.eq_ignore_ascii_case("passive");
        // Our video offers carry a sharing line. An answer that turned it
        // down (an audio-only answer drops its mid) still leaves it ours to
        // re-offer later, as Teams does when someone shares.
        let (video_mid, share_mid) = if local.meeting {
            (
                super::meeting_media::CAMERA_MID,
                super::meeting_media::SHARE_MID,
            )
        } else {
            (VIDEO_MID, SHARE_MID)
        };
        if local.receive_video && answer.video.is_none() {
            answer.video = Some(OfferedVideo {
                mid: video_mid.into(),
                payload_type: PT_H264_OFFER,
                profile: "42e01f".into(),
                fmtp: String::new(),
                ssrc: None,
                sends: false,
                receives: false,
                rtx: None,
            });
        }
        if local.receive_video && answer.sharing.is_none() {
            answer.sharing = Some(OfferedVideo {
                mid: share_mid.into(),
                payload_type: PT_H264_SHARE_OFFER,
                profile: "42e01f".into(),
                fmtp: String::new(),
                ssrc: None,
                sends: false,
                receives: false,
                rtx: None,
            });
        }
        Self::start_with_role(local, answer, true, dtls_client).await
    }

    /// Find the peer with ICE, run DTLS, and start sending and receiving.
    async fn start_with_role(
        local: LocalAudio,
        offer: WebRtcOffer,
        controlling: bool,
        dtls_client: bool,
    ) -> Result<Self> {
        // The call's socket, and its relay when gathering got one.
        let relay_only = local.relay_only && local.relay.is_some();
        let socket = Arc::new(
            MediaSocket::new(local.socket.clone(), local.relay.map(Arc::new))
                .relay_only(relay_only),
        );
        // Bounded: a flood of DTLS-looking datagrams is dropped, not queued.
        let (dtls_tx, dtls_rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(DTLS_QUEUE);
        let (peer_tx, mut peer_rx) = mpsc::channel::<Route>(8);
        let srtp_ctx: Arc<Mutex<Option<srtp::SrtpStreams>>> = Arc::new(Mutex::new(None));
        let stats = Arc::new(Mutex::new(WebRtcStats::default()));
        let remote: Arc<Mutex<Option<Route>>> = Arc::new(Mutex::new(None));

        // Echo cancellation, noise suppression and gain for this call.
        #[cfg(feature = "audio")]
        if super::apm::start().is_none() && !super::apm::call_tty_mode() {
            tracing::warn!("Audio processing unavailable: no echo cancellation");
        }
        // The microphone and the speaker open side by side, off the async
        // threads: each waits for its stream to start (as long as the open
        // takes, up to audio::OPEN_WAIT; one after the other, a call's
        // start waited for both, TASK-0497).
        #[cfg(all(feature = "audio", not(test)))]
        let ((capture, mic_rx), (playback, spk_tx)) = {
            let (mic, speaker) = tokio::task::spawn_blocking(|| {
                std::thread::scope(|s| {
                    let mic =
                        s.spawn(|| audio::AudioCapture::start_at(super::audio_codec::CALL_RATE));
                    // Stereo, so spatial audio can place voices (super::spatial).
                    let speaker =
                        audio::AudioPlayback::start_stereo_at(super::audio_codec::CALL_RATE);
                    (mic.join().ok().flatten(), speaker)
                })
            })
            .await
            .unwrap_or((None, None));
            (
                mic.map_or((None, None), |(c, rx)| (Some(c), Some(rx))),
                speaker.map_or((None, None), |(p, tx)| (Some(p), Some(tx))),
            )
        };
        #[cfg(not(feature = "audio"))]
        let mic_rx: Option<std::sync::mpsc::Receiver<Vec<i16>>> = None;
        // Tests open no device: the call's microphone and speaker are
        // channels the test holds.
        #[cfg(all(feature = "audio", test))]
        let ((capture, mic_rx), (playback, spk_tx)) = session_tests::devices();
        #[cfg(not(feature = "audio"))]
        let spk_tx: Option<std::sync::mpsc::SyncSender<Vec<[i16; 2]>>> = None;

        let mut tasks = super::task_guard::TaskSet::new();
        // The relay's allocation, permissions and channels stay alive for
        // the call (it is released when the call's tasks and socket go).
        if let Some(relay) = socket.relay() {
            tasks.push(tokio::spawn(
                relay.clone().keep_alive(super::turn::PERMISSION_REFRESH),
            ));
        }
        let held = Arc::new(AtomicBool::new(local.start_held));
        let no_audio = Arc::new(AtomicBool::new(local.start_no_audio));
        // Each speaker's own audio (x-much2), when the meeting took it.
        let much_pt = Arc::new(std::sync::atomic::AtomicU8::new(
            offer.much_pt.filter(|_| local.meeting).unwrap_or(0),
        ));
        // Teams' network strength, from this call's measurements each second.
        let strength = Arc::new(std::sync::atomic::AtomicU8::new(0));
        {
            let (stats, strength) = (stats.clone(), strength.clone());
            tasks.push(tokio::spawn(async move {
                let mut rater = super::network_quality::Rater::default();
                let started = std::time::Instant::now();
                let mut tick = tokio::time::interval(Duration::from_secs(1));
                loop {
                    tick.tick().await;
                    let sample = {
                        let mut st = stats.lock().await;
                        super::network_quality::Sample {
                            samples_received: st.audio_samples_received,
                            missing_ratio: st.audio_loss.take_ratio(),
                            packets_sent: st.packets_sent,
                            remote_jitter: st.remote_jitter,
                            remote_loss: st.remote_loss,
                        }
                    };
                    let level = rater.sample(sample, started.elapsed().as_millis() as u64);
                    let code = level as u8;
                    if strength.swap(code, Ordering::Relaxed) != code {
                        tracing::info!(strength = level.name(), "network strength");
                    }
                }
            }));
        }

        #[cfg(feature = "video")]
        let keyframe_req: KeyframeSlot = Default::default();
        // What a meeting's processor asks our camera for.
        #[cfg(feature = "video")]
        let send_control =
            super::webrtc_video::SendControl::for_call(local.meeting, offer.media_processor);
        // A peer whose level takes less than 720p30 gets less than that,
        // with no processor to ask (and again from each answer that takes
        // our camera, see `take_reoffer_answer`).
        #[cfg(feature = "video")]
        send_control.set_ceiling(
            offer
                .video
                .as_ref()
                .and_then(|v| super::webrtc_video::negotiated_limits(&v.profile, &v.fmtp)),
        );
        #[cfg(feature = "video")]
        let share_control =
            super::webrtc_video::SendControl::for_call(local.meeting, offer.media_processor);
        #[cfg(feature = "video")]
        let share_keyframe_req: KeyframeSlot = Default::default();
        // Retransmission for the camera and the screen, with the RTX payload
        // type each line negotiated (none: nothing is kept or resent).
        #[cfg(feature = "video")]
        let camera_resend = super::rtx::Resender::new(local.video_ssrc);
        #[cfg(feature = "video")]
        let share_resend = super::rtx::Resender::new(local.share_ssrc);
        #[cfg(feature = "video")]
        {
            if let Some(v) = &offer.video {
                camera_resend.set_payload_type(v.payload_type, v.rtx);
            }
            if let Some(v) = &offer.sharing {
                share_resend.set_payload_type(v.payload_type, v.rtx);
            }
        }
        // The peer's video, when the answer accepted it.
        #[cfg(feature = "video")]
        // The peer's camera ("remote") and screen share ("share"): each a
        // payload type, its decoder and the SSRC last seen carrying it.
        // Started even while the peer isn't sending: a re-offer may turn
        // either on later.
        // The camera only when the answer accepted video; the share always
        // (the answer always accepts it).
        let video_rx: Vec<VideoStream> = [
            (
                offer.video.as_ref().filter(|_| local.receive_video),
                "remote",
            ),
            (offer.sharing.as_ref(), "share"),
        ]
        .into_iter()
        .filter_map(|(v, key)| {
            // In a meeting the sharing line is a slot too: the processor
            // sends the presenter's screen on its SSRC range.
            let share = (key == "share" && local.meeting)
                .then(|| offer.share_slot.clone())
                .flatten();
            // (The processor sends with the payload types of our offer, or
            // of our answer to its own offer.)
            // The sharing line we're to add to a 1:1 call (TASK-0523)
            // goes by its SSRC range too: if the other side adds its own,
            // it shares the camera's payload type.
            let added =
                |v: &OfferedVideo| key == "share" && !local.meeting && v.mid == ADDED_SHARE_MID;
            v.map(|v| VideoStream {
                pt: Arc::new(std::sync::atomic::AtomicU8::new(
                    share.as_ref().map_or(v.payload_type, |_| {
                        local.answered_pts.map_or(PT_H264_SHARE_OFFER, |p| p.1)
                    }),
                )),
                rx: Arc::new(super::webrtc_video::VideoReceiver::start(key)),
                ssrc: Arc::new(std::sync::atomic::AtomicU32::new(v.ssrc.unwrap_or(0))),
                // Until the line is negotiated it matches no SSRC: its
                // payload type may be the camera's or Opus's (102).
                range: share
                    .map(|s| pack_range(s.ssrcs))
                    .or(added(v).then(|| pack_range(NO_SSRCS)))
                    .map(|r| Arc::new(std::sync::atomic::AtomicU64::new(r))),
            })
        })
        .chain(
            // Others' video in a meeting, one decoder per receive slot.
            offer
                .slots
                .iter()
                .filter(|_| local.meeting)
                .map(|slot| VideoStream {
                    // Our offer's H.264 payload type: what it's sent with.
                    pt: Arc::new(std::sync::atomic::AtomicU8::new(
                        local.answered_pts.map_or(PT_H264_OFFER, |p| p.0),
                    )),
                    rx: Arc::new(super::webrtc_video::VideoReceiver::start(
                        &super::meeting_media::frame_key(&slot.mid),
                    )),
                    ssrc: Arc::new(std::sync::atomic::AtomicU32::new(0)),
                    range: Some(Arc::new(std::sync::atomic::AtomicU64::new(pack_range(
                        slot.ssrcs,
                    )))),
                }),
        )
        .collect();
        // The receive route of a sharing line we're to add (TASK-0523).
        #[cfg(feature = "video")]
        let share_route = offer
            .sharing
            .as_ref()
            .filter(|v| !local.meeting && v.mid == ADDED_SHARE_MID)
            .and_then(|_| video_rx.iter().find(|v| v.rx.key() == "share"))
            .and_then(|v| Some((v.pt.clone(), v.range.clone()?)));
        #[cfg(feature = "video")]
        let slot_ranges: Vec<(String, Arc<std::sync::atomic::AtomicU64>)> = offer
            .share_slot
            .iter()
            .filter(|_| local.meeting)
            .chain(offer.slots.iter().filter(|_| local.meeting))
            .zip(video_rx.iter().filter_map(|v| v.range.clone()))
            .map(|(slot, r)| (slot.mid.clone(), r))
            .collect();

        // Transport-wide congestion control, as Teams does: in a meeting
        // the processor knows our downlink and sends video layers to fit;
        // in a 1:1 call the other client sizes its camera to it.
        let twcc = local.twcc.then(|| {
            (
                Arc::new(std::sync::Mutex::new(super::twcc::Recorder::new())),
                Arc::new(std::sync::atomic::AtomicU32::new(0)),
            )
        });
        // ... and for what we send: Teams' send-side estimate (Call
        // health's Teams send limit, and our video encoder's bitrate).
        // Both keep to the transport-wide id this call's SDP gave it,
        // whatever another call (one answered while this is held) uses.
        let bwe = local.twcc.then(|| super::send_bwe::shared(local.twcc_id));

        // Meetings: who speaks, from the mix's contributing sources (Teams'
        // voice-level outline), reported as they change.
        let speakers = local.meeting.then(|| {
            let tracker: Arc<std::sync::Mutex<super::active_speakers::Tracker>> = Arc::default();
            let t = tracker.clone();
            tasks.push(tokio::spawn(async move {
                let mut tick = tokio::time::interval(Duration::from_millis(50));
                loop {
                    tick.tick().await;
                    let changed = t
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .changed(std::time::Instant::now());
                    if let Some(ids) = changed {
                        crate::event_hub::publish(
                            crate::event_hub::EventKind::Call,
                            serde_json::json!({
                                "callAgentPath": "ost/activeSpeakers/",
                                "body": {"sourceIds": ids},
                            })
                            .to_string(),
                        );
                    }
                }
            }));
            tracker
        });

        // Call health counts this session from here (its counts are the
        // call's once its path works: below).
        let health = super::call_health::new_session();
        // Receive and demultiplex.
        let pending = ice::PendingChecks::default();
        tasks.push(tokio::spawn(recv_loop(RecvCtx {
            health: health.clone(),
            socket: socket.clone(),
            local_pwd: local.pwd.clone(),
            remote_pwd: offer.ice_pwd.clone(),
            pending: pending.clone(),
            remote: remote.clone(),
            remote_ufrag: offer.ice_ufrag.clone(),
            dtls_tx,
            peer_tx: peer_tx.clone(),
            srtp: srtp_ctx.clone(),
            stats: stats.clone(),
            spk_tx,
            audio_ssrc: local.ssrc,
            audio_clock: match offer.codec() {
                super::audio_codec::Codec::Opus(_) => 48_000,
                super::audio_codec::Codec::Pcmu => 8_000,
            },
            opus_pt: match offer.codec() {
                super::audio_codec::Codec::Opus(pt) => Some(pt),
                super::audio_codec::Codec::Pcmu => None,
            },
            much_pt: much_pt.clone(),
            held: held.clone(),
            no_audio: no_audio.clone(),
            twcc: twcc.clone(),
            twcc_id: local.twcc_id,
            bwe: bwe.clone(),
            speakers,
            #[cfg(feature = "video")]
            video: video_rx.clone(),
            #[cfg(feature = "video")]
            keyframe_req: vec![
                (local.video_ssrc, keyframe_req.clone()),
                (local.share_ssrc, share_keyframe_req.clone()),
            ],
            #[cfg(feature = "video")]
            resend: vec![
                (local.video_ssrc, camera_resend.clone()),
                (local.share_ssrc, share_resend.clone()),
            ],
        })));

        // ICE: check every remote candidate until one answers, from our
        // host candidate and, through the relay, from our relay one; the
        // peer's own checks reaching us (handled in recv_loop) also
        // identify it.
        let username = format!("{}:{}", offer.ice_ufrag, local.ufrag);
        let tie_breaker = random_u64();
        let targets: Vec<SocketAddr> = offer
            .candidates
            .iter()
            .filter(|c| c.transport == ice::Transport::Udp && c.component == 1)
            .filter_map(ice::IceCandidate::socket_addr)
            .collect();
        let check_round = {
            let (username, pwd, pending) =
                (username.clone(), offer.ice_pwd.clone(), pending.clone());
            move |socket: Arc<MediaSocket>, routes: Vec<Route>, priority: u32| async move {
                for _ in 0..30 {
                    for to in &routes {
                        let txn = ice::generate_transaction_id();
                        let req = ice::build_ice_binding_request(
                            &txn,
                            &username,
                            pwd.as_bytes(),
                            priority,
                            controlling,
                            tie_breaker,
                        );
                        pending.sent(txn);
                        let _ = socket.send_to(&req, *to).await;
                    }
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
            }
        };
        // Stopped when ICE ends, and when this start fails first. (None
        // straight from the socket under the relay policy.)
        let checks = (!relay_only).then(|| {
            super::task_guard::AbortOnDrop::spawn(check_round.clone()(
                socket.clone(),
                targets.iter().copied().map(Route::direct).collect(),
                CHECK_PRIORITY,
            ))
        });
        // Through the relay: the peer's best addresses (of the relay's
        // family, at most MAX_ICE_PATHS) need permissions first, and then
        // its checks reach us there too; ours go to those permitted.
        let relay_checks = socket.relay().map(|relay| {
            let (relay, socket) = (relay.clone(), socket.clone());
            let mut ranked: Vec<&ice::IceCandidate> = offer
                .candidates
                .iter()
                .filter(|c| c.transport == ice::Transport::Udp && c.component == 1)
                .collect();
            ranked.sort_by_key(|c| std::cmp::Reverse(c.priority));
            let mut routes: Vec<Route> = ranked
                .into_iter()
                .filter_map(ice::IceCandidate::socket_addr)
                .filter(|t| {
                    relay
                        .relay_addr()
                        .is_some_and(|r| r.is_ipv4() == t.is_ipv4())
                })
                .map(Route::relayed)
                .take(MAX_ICE_PATHS)
                .collect();
            let priority = relayed_check_priority(relay.transport());
            super::task_guard::AbortOnDrop::spawn(async move {
                let peers: Vec<SocketAddr> = routes.iter().map(|r| r.addr).collect();
                let granted = relay.create_permissions(&peers).await;
                tracing::info!(
                    granted,
                    of = peers.len(),
                    "ICE: relay permissions for the peer"
                );
                routes.retain(|r| relay.permits(r.addr.ip()));
                if !routes.is_empty() {
                    check_round(socket, routes, priority).await;
                }
            })
        });
        let first = tokio::time::timeout(ICE_TIMEOUT, peer_rx.recv())
            .await
            .ok()
            .flatten()
            .context("ICE found no path to the caller")?;
        // A direct path answering a moment later is better than a relayed
        // one, ours or the peer's (DTLS through a media processor's relay
        // candidate can fail to arrive): wait briefly for the others and
        // take the best pair that answered (RFC 8445 6.1.2.3: the lower of
        // the two candidates' priorities first).
        let our_relay = socket
            .relay()
            .map(|r| super::relays::relay_priority(r.transport()));
        let remote_priority = |a: SocketAddr| {
            offer
                .candidates
                .iter()
                .filter(|c| c.transport == ice::Transport::Udp && c.component == 1)
                .find(|c| c.socket_addr() == Some(a))
                .map(|c| c.priority)
                // An address the peer checked us from (peer reflexive).
                .unwrap_or(u32::MAX / 2)
        };
        let rank = |r: &Route| {
            let ours = match (r.relayed, our_relay) {
                (true, Some(p)) => p,
                _ => HOST_PRIORITY,
            };
            pair_priority(ours, remote_priority(r.addr))
        };
        let mut peer = first;
        if (offer
            .candidates
            .iter()
            .any(|c| c.candidate_type == ice::CandidateType::Relay)
            || first.relayed)
            && !relay_only
        {
            // The best a path can rank: once one that good answered, no
            // other can beat it, and the wait ends there (TASK-0497: the
            // media processor's host path usually answers first).
            let best = targets
                .iter()
                .map(|t| rank(&Route::direct(*t)))
                .max()
                .unwrap_or(0);
            let until = tokio::time::Instant::now() + Duration::from_millis(600);
            while rank(&peer) < best
                && let Ok(Some(other)) = tokio::time::timeout_at(until, peer_rx.recv()).await
            {
                if rank(&other) > rank(&peer) {
                    peer = other;
                }
            }
            if peer != first {
                tracing::info!(%first, %peer, "ICE: a better path answered");
            }
        }
        drop(checks);
        drop(relay_checks);
        *remote.lock().await = Some(peer);
        match socket.relay().filter(|_| peer.relayed) {
            Some(relay) => tracing::info!(
                %peer,
                transport = ?relay.transport(),
                server = %relay.server_addr(),
                relay_only,
                "ICE connected through our relay"
            ),
            None => tracing::info!(%peer, "ICE connected"),
        }
        // Through our relay: a channel for the peer, so media goes with a
        // 4-byte header (WebRTC binds one once it sends data).
        if peer.relayed
            && let Some(relay) = socket.relay().cloned()
        {
            tasks.push(tokio::spawn(async move {
                if let Err(e) = relay.bind(peer.addr).await {
                    tracing::info!("TURN channel not bound (Send indications go on): {:#}", e);
                }
            }));
        }

        // DTLS (client, since we answered setup:active).
        let (keys, dtls) = {
            let socket = socket.clone();
            let identity = local.identity;
            let expected = offer.fingerprint.clone();
            tokio::task::spawn_blocking(move || {
                dtls_handshake(socket, peer, dtls_rx, &identity, &expected, dtls_client)
            })
            .await
            .context("DTLS task failed")??
        };
        *srtp_ctx.lock().await = Some(keys.streams()?);
        tracing::info!("DTLS-SRTP established");
        // Its path works: its counts are the call's (a session that failed
        // before this never took the running one's place).
        super::call_health::adopt(health.clone());
        // Teams' verification numbers for this session (shown when the
        // call is end-to-end encrypted).
        let security_numbers = security_numbers(dtls.ssl());
        // A meeting's media control plane: a data channel in this DTLS
        // session, when the processor took our data line.
        // The processor's layer requests for what we send, by stream: its
        // size, bitrate and frame rate, and keyframes. They come over the
        // media control plane (`vdclc`) or as controlVideoStreaming events.
        #[cfg(feature = "video")]
        let video_control: Option<Arc<VideoControl>> = local.meeting.then(|| {
            // Requests for the sharing line's stream are for our screen;
            // the rest for our camera.
            let share_stream = offer.share_slot.as_ref().map(|s| s.stream_msid);
            let camera = (send_control.clone(), keyframe_req.clone());
            let screen = (share_control.clone(), share_keyframe_req.clone());
            let handler: Arc<VideoControl> = Arc::new(move |stream: i64, layers: &[String]| {
                let (control, slot) = if Some(stream) == share_stream {
                    &screen
                } else {
                    &camera
                };
                let parsed: Vec<_> = layers
                    .iter()
                    .filter_map(|l| super::webrtc_video::parse_layer(l))
                    .collect();
                // One stream: the largest layer asked for.
                if let Some((limits, _)) = parsed.iter().max_by_key(|(l, _)| l.max_fs) {
                    control.set(*limits);
                }
                if parsed.iter().any(|(_, key)| *key)
                    && let Some(flag) = slot.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
                {
                    flag.store(true, Ordering::Relaxed);
                }
            });
            handler
        });
        let mut p2p_dtls = None;
        let meeting_video = match offer.data_stream {
            Some(stream_id) if local.meeting => {
                let mut dtls = dtls;
                dtls.get_mut().wait = super::datachannel::RECV_WAIT;
                tracing::info!(
                    stream_id,
                    slots = offer.slots.len(),
                    share = ?offer.share_slot,
                    "Opening the media control plane"
                );
                let (tx, events) =
                    super::datachannel::open(dtls, super::meeting_media::DATA_LABEL, 0);
                #[cfg(feature = "video")]
                let on_layers: super::meeting_media::LayerHandler = match &video_control {
                    Some(h) => {
                        let h = h.clone();
                        Box::new(move |stream: i64, layers: &[String]| h(stream, layers))
                    }
                    None => Box::new(|_, _| {}),
                };
                #[cfg(not(feature = "video"))]
                let on_layers: super::meeting_media::LayerHandler = Box::new(|_, _| {});
                Some(super::meeting_media::MeetingVideo::start(
                    offer.slots.clone(),
                    offer.share_slot.clone(),
                    tx,
                    events,
                    on_layers,
                ))
            }
            _ => {
                // A 1:1 call: Teams asks for its data line in a re-offer
                // once the call is up; its channel runs in this session.
                if !local.meeting {
                    p2p_dtls = Some(dtls);
                }
                None
            }
        };

        // The caller's flag when it handed one in (a mute from before the
        // call's request counts); started muted, it's muted (never unmuted
        // here).
        let muted = local
            .mute
            .clone()
            .unwrap_or_else(|| Arc::new(AtomicBool::new(local.start_muted)));
        if local.start_muted {
            muted.store(true, Ordering::SeqCst);
        }
        let (dtmf_tx, dtmf_rx) = mpsc::unbounded_channel::<u8>();
        let dtmf_tx = offer.dtmf_for_codec().map(|_| dtmf_tx);
        let codec = offer.codec();
        tracing::info!(?codec, dtmf = ?offer.dtmf_for_codec(), "call audio codec");

        // Send audio every 20 ms.
        tasks.push(tokio::spawn(send_loop(SendCtx {
            socket: socket.clone(),
            remote: remote.clone(),
            srtp: srtp_ctx.clone(),
            ssrc: local.ssrc,
            stats: stats.clone(),
            mic_rx,
            muted: muted.clone(),
            held: held.clone(),
            no_audio: no_audio.clone(),
            dtmf: offer.dtmf_for_codec().map(|pt| (pt, dtmf_rx)),
            encoder: super::audio_codec::Encoder::new(codec),
            bwe: bwe.clone(),
        })));

        // Ask for a keyframe (RTCP PLI) whenever the video decoder needs one.
        #[cfg(feature = "video")]
        for stream in &video_rx {
            let (socket, srtp, want, theirs) = (
                socket.clone(),
                srtp_ctx.clone(),
                stream.rx.keyframe_wanted.clone(),
                stream.ssrc.clone(),
            );
            let ours = local.video_ssrc;
            tasks.push(tokio::spawn(async move {
                loop {
                    let theirs = theirs.load(Ordering::Relaxed);
                    if want.load(Ordering::Relaxed) && theirs != 0 {
                        let pli = super::webrtc_video::pli(ours, theirs);
                        let sealed = srtp
                            .lock()
                            .await
                            .as_mut()
                            .and_then(|c| c.protect_rtcp(&pli).ok());
                        if let Some(p) = sealed {
                            let _ = socket.send_to(&p, peer).await;
                        }
                    }
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
            }));
        }

        // Transport-wide feedback every 50 ms.
        if let Some((rec, media)) = twcc.clone() {
            let (socket, srtp, ours) = (socket.clone(), srtp_ctx.clone(), local.ssrc);
            tasks.push(tokio::spawn(async move {
                let mut tick = tokio::time::interval(Duration::from_millis(50));
                loop {
                    tick.tick().await;
                    let fb = rec
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .feedback(ours, media.load(Ordering::Relaxed));
                    let Some(fb) = fb else { continue };
                    let sealed = srtp
                        .lock()
                        .await
                        .as_mut()
                        .and_then(|c| c.protect_rtcp(&fb).ok());
                    if let Some(p) = sealed {
                        let _ = socket.send_to(&p, peer).await;
                    }
                }
            }));
        }

        // Consent freshness: keep sending binding requests to the peer.
        {
            let (socket, pwd, pending) = (socket.clone(), offer.ice_pwd.clone(), pending.clone());
            tasks.push(tokio::spawn(async move {
                loop {
                    tokio::time::sleep(CONSENT_INTERVAL).await;
                    let txn = ice::generate_transaction_id();
                    let req = ice::build_ice_binding_request(
                        &txn,
                        &username,
                        pwd.as_bytes(),
                        CHECK_PRIORITY,
                        controlling,
                        tie_breaker,
                    );
                    pending.sent(txn);
                    let _ = socket.send_to(&req, peer).await;
                }
            }));
        }

        #[cfg(feature = "video")]
        let video_out = offer
            .video
            .as_ref()
            // Also when they don't take video yet: a re-offer turns it on.
            .filter(|_| local.receive_video)
            .map(|v| VideoOut {
                socket: socket.clone(),
                peer,
                srtp: srtp_ctx.clone(),
                pt: std::sync::atomic::AtomicU8::new(v.payload_type),
                ssrc: local.video_ssrc,
                rtp: {
                    let line = super::webrtc_video::RtpLine::new(local.video_ssrc);
                    line.set_resending(camera_resend.payload_type(v.payload_type).is_some());
                    line
                },
                keyframe_req: keyframe_req.clone(),
                bwe: bwe.clone(),
                resend: camera_resend.clone(),
            });
        // The screen-sharing line, for sharing ours later (a re-offer turns
        // it on).
        #[cfg(feature = "video")]
        let share_out = offer.sharing.as_ref().map(|v| VideoOut {
            socket: socket.clone(),
            peer,
            srtp: srtp_ctx.clone(),
            pt: std::sync::atomic::AtomicU8::new(v.payload_type),
            ssrc: local.share_ssrc,
            rtp: {
                let line = super::webrtc_video::RtpLine::new(local.share_ssrc);
                line.set_resending(share_resend.payload_type(v.payload_type).is_some());
                line
            },
            keyframe_req: share_keyframe_req.clone(),
            bwe: bwe.clone(),
            resend: share_resend.clone(),
        });
        Ok(Self {
            tasks,
            route: remote,
            strength,
            health,
            #[cfg(feature = "video")]
            video_out,
            #[cfg(feature = "video")]
            camera: None,
            #[cfg(feature = "video")]
            camera_device: None,
            mid_map: std::sync::Mutex::new(None),
            #[cfg(feature = "video")]
            share_out: share_out.map(|o| {
                (
                    o,
                    std::sync::Mutex::new(
                        offer
                            .sharing
                            .as_ref()
                            .map(|v| v.mid.clone())
                            .unwrap_or_default(),
                    ),
                )
            }),
            #[cfg(feature = "video")]
            share_route,
            #[cfg(feature = "video")]
            share: None,
            pending_offer: std::sync::Mutex::new(None),
            glare_resend: std::sync::Mutex::new((None, 0)),
            added_share_line: std::sync::Mutex::new(None),
            negotiated: std::sync::Mutex::new((local.camera_on, false)),
            much_pt,
            meeting: local.meeting,
            #[cfg(feature = "video")]
            video_mid: offer.video.as_ref().map(|v| v.mid.clone()),
            #[cfg(feature = "video")]
            _video_rx: video_rx.into_iter().map(|v| v.rx).collect(),
            meeting_video,
            p2p_dtls: std::sync::Mutex::new(p2p_dtls),
            peer_data: std::sync::Mutex::new(None),
            data_ssrc: local.ssrc.wrapping_add(1),
            data_answer: std::sync::Mutex::new(None),
            peer_source: std::sync::Mutex::new(None),
            peer_watching: std::sync::Mutex::new(None),
            peer_wanted: std::sync::Mutex::new(None),
            #[cfg(feature = "video")]
            video_control,
            #[cfg(feature = "video")]
            send_control,
            #[cfg(feature = "video")]
            share_control,
            #[cfg(feature = "video")]
            slot_ranges,
            muted,
            held,
            no_audio,
            dtmf_tx,
            local_sdp: std::sync::Mutex::new((String::new(), 2)),
            current_sdp: std::sync::Mutex::new(String::new()),
            reoffer_pace: super::reoffer_pace::LegPace::default(),
            held_by_peer: AtomicBool::new(false),
            offer_content_type: std::sync::Mutex::new(
                super::signaling::OFFER_CONTENT_TYPE.to_string(),
            ),
            superseded: AtomicBool::new(false),
            e2ee: AtomicBool::new(false),
            security_numbers,
            dtls_role: if dtls_client { "active" } else { "passive" },
            stats,
            #[cfg(feature = "audio")]
            _capture: capture,
            #[cfg(feature = "audio")]
            _playback: playback,
        })
    }
}

/// A video stream we receive: its payload type, decoder, and the SSRC
/// last seen carrying it (for keyframe requests).
#[cfg(feature = "video")]
#[derive(Clone)]
struct VideoStream {
    /// The payload type (moves when we take a sharing line the other side
    /// added, TASK-0523).
    pt: Arc<std::sync::atomic::AtomicU8>,
    rx: Arc<super::webrtc_video::VideoReceiver>,
    ssrc: Arc<std::sync::atomic::AtomicU32>,
    /// A meeting receive slot: the SSRC range the processor sends it with
    /// (low << 32 | high; a re-offer may move it).
    range: Option<Arc<std::sync::atomic::AtomicU64>>,
}

/// A section's `a=x-ssrc-range` (Teams' SSRCs for the line).
#[cfg(feature = "video")]
fn section_ssrc_range(text: &str) -> Option<(u32, u32)> {
    text.lines().find_map(|l| {
        let (lo, hi) = l
            .trim_end()
            .strip_prefix("a=x-ssrc-range:")?
            .split_once('-')?;
        Some((lo.parse().ok()?, hi.parse().ok()?))
    })
}

/// A range no SSRC is in (`in_range` is empty for it).
#[cfg(feature = "video")]
const NO_SSRCS: (u32, u32) = (u32::MAX, 0);

/// An SSRC range packed for an AtomicU64.
#[cfg(feature = "video")]
fn pack_range((lo, hi): (u32, u32)) -> u64 {
    u64::from(lo) << 32 | u64::from(hi)
}

#[cfg(feature = "video")]
fn in_range(range: &std::sync::atomic::AtomicU64, ssrc: u32) -> bool {
    let r = range.load(Ordering::Relaxed);
    ((r >> 32) as u32..=r as u32).contains(&ssrc)
}

/// At most this many ICE-checked addresses are kept for DTLS (a peer has
/// a handful of candidates; the bound keeps a flood of checks small).
const MAX_ICE_PATHS: usize = 32;

struct RecvCtx {
    /// This call's health counts (its media path's liveness).
    health: Arc<super::call_health::Media>,
    socket: Arc<MediaSocket>,
    local_pwd: String,
    /// The peer's ICE password: responses to our checks are signed with it.
    remote_pwd: String,
    /// Our checks still waiting for an answer.
    pending: ice::PendingChecks,
    /// The peer ICE chose (None until then): only its media counts for
    /// congestion control.
    remote: Arc<Mutex<Option<Route>>>,
    /// The peer's ICE ufrag: only its checks name the peer (a call that
    /// rang several devices hears from each that answered early).
    remote_ufrag: String,
    dtls_tx: std::sync::mpsc::SyncSender<Vec<u8>>,
    peer_tx: mpsc::Sender<Route>,
    srtp: Arc<Mutex<Option<srtp::SrtpStreams>>>,
    stats: Arc<Mutex<WebRtcStats>>,
    spk_tx: Option<std::sync::mpsc::SyncSender<Vec<[i16; 2]>>>,
    /// The peer's Opus payload type (else only PCMU is played).
    opus_pt: Option<u8>,
    /// The peer's x-much2 payload type (each speaker's own audio; 0: the
    /// mix), changed when a re-offer asks for it or gives it up.
    much_pt: Arc<std::sync::atomic::AtomicU8>,
    /// Our audio SSRC (the peer's receiver reports on it) and its RTP
    /// clock rate.
    audio_ssrc: u32,
    audio_clock: u32,
    /// On hold: the peer's audio isn't played (nor its video passed on).
    held: Arc<AtomicBool>,
    /// Without audio: the peer's audio isn't played (its video is).
    no_audio: Arc<AtomicBool>,
    /// In a meeting: arrival times for transport-wide congestion control,
    /// and the last SSRC the processor sent (feedback names one).
    twcc: Option<(
        Arc<std::sync::Mutex<super::twcc::Recorder>>,
        Arc<std::sync::atomic::AtomicU32>,
    )>,
    /// The transport-wide sequence extension's id in this call.
    twcc_id: u8,
    /// In a meeting: the send-side estimator the feedback goes to.
    bwe: Option<super::send_bwe::Shared>,
    /// In a meeting: who the mixed audio says is speaking.
    speakers: Option<Arc<std::sync::Mutex<super::active_speakers::Tracker>>>,
    /// The video payload type and its receiver.
    #[cfg(feature = "video")]
    video: Vec<VideoStream>,
    /// For each stream we send (camera, screen): our SSRC and where to
    /// flag the peer's keyframe requests for it.
    #[cfg(feature = "video")]
    keyframe_req: Vec<(u32, KeyframeSlot)>,
    /// The camera's and the screen's retransmission, by media SSRC: where
    /// the NACKs naming them go.
    #[cfg(feature = "video")]
    resend: Vec<(u32, Arc<super::rtx::Resender>)>,
}

/// Where the RTCP reader flags a keyframe request for one stream we send
/// (empty while that stream is off).
#[cfg(feature = "video")]
type KeyframeSlot = Arc<std::sync::Mutex<Option<Arc<AtomicBool>>>>;

/// What the receive loop keeps per inbound SSRC. Each entry lives only as
/// long as its SSRC's SRTP stream: [`srtp::SrtpStreams`] keeps at most
/// `MAX_STREAMS` and evicts the least recently used, and each eviction
/// drops the SSRC here too ([`RecvStreams::forget`]), so this holds no more
/// SSRCs than that, and a stream that comes back starts clean.
#[derive(Default)]
struct RecvStreams {
    /// Video streams seen, and streams nothing took, noted once each
    /// (diagnostics).
    noted: std::collections::HashSet<(u32, u8)>,
    /// Each audio stream's next sequence number: a gap is concealed, a
    /// packet behind it (late, already concealed) isn't played.
    next_seq: std::collections::HashMap<u32, u16>,
    /// OST_VIDEO_META: each video stream's last header shape.
    #[cfg(feature = "video")]
    video_meta: std::collections::HashMap<u32, (u32, String)>,
}

impl RecvStreams {
    fn forget(&mut self, ssrc: u32) {
        self.noted.retain(|(s, _)| *s != ssrc);
        self.next_seq.remove(&ssrc);
        #[cfg(feature = "video")]
        self.video_meta.remove(&ssrc);
    }

    /// The SSRCs whose SRTP streams were evicted (`take_evicted`) go,
    /// here and in the call's health counts.
    fn follow(&mut self, gone: Vec<u32>, health: &super::call_health::Media) {
        for ssrc in gone {
            self.forget(ssrc);
            health.forget_recv(ssrc);
        }
    }

    /// The SSRCs anything is kept for.
    #[cfg(test)]
    #[cfg_attr(ost_coverage, coverage(off))]
    fn ssrcs(&self) -> std::collections::HashSet<u32> {
        let mut all: std::collections::HashSet<u32> = self.noted.iter().map(|(s, _)| *s).collect();
        all.extend(self.next_seq.keys());
        #[cfg(feature = "video")]
        all.extend(self.video_meta.keys());
        all
    }
}

async fn recv_loop(ctx: RecvCtx) {
    let mut buf = vec![0u8; RECV_BUF];
    // This call's own health counts (never another call's).
    let health = ctx.health.clone();
    let started = std::time::Instant::now();
    let mut decoder = super::audio_codec::Decoder::new(ctx.opus_pt);
    let mut rr_logged = std::time::Instant::now() - Duration::from_secs(10);
    let mut bwe_logged = std::time::Instant::now() - Duration::from_secs(10);
    let mut announced = std::collections::HashSet::<Route>::new();
    // Addresses ICE checked (a check signed with our password from the
    // peer's ufrag, or the answer to ours signed with theirs): only they
    // may speak DTLS. Whichever of them the peer nominates works.
    let mut ice_paths = std::collections::HashSet::<Route>::new();
    let mut off_path_dtls = 0u8;
    let mut dtls_seen = false;
    let mut unsigned_logged = 0u8;
    // What is kept per inbound SSRC, for as long as its SRTP stream lives.
    let mut per_ssrc = RecvStreams::default();
    #[cfg(feature = "video")]
    let mut video_meta_lines = 0u32;
    // Read once per call, not per video packet.
    #[cfg(feature = "video")]
    let video_meta_on = std::env::var_os("OST_VIDEO_META").is_some();
    let mut spatializer = super::spatial::Spatializer::new(super::audio_codec::CALL_RATE);
    let mut much = super::much::MuchMixer::new(super::audio_codec::CALL_RATE);
    // Lost packets concealed, lost beyond concealment, and late ones, for
    // a line in the log every 10 s while there are any (diagnostics).
    let mut losses = (0u64, 0u64, 0u64);
    let mut losses_logged = std::time::Instant::now();
    // The reconnect watch hears this call's path is alive at most twice a
    // second (packets come by the hundred). Teams judges the path by ICE
    // consent, the peer's answers to our checks (RFC 7675): once the peer
    // has answered one, only answers count (its checks and media still
    // arrive when ours no longer reach it); a peer that never answers them
    // (the voicemail service's media server) is judged by its
    // authenticated RTP and RTCP.
    let mut consent_seen = false;
    let alive = health.clone();
    let mut alive_noted: Option<std::time::Instant> = None;
    let mut note_alive = |now: std::time::Instant| {
        if alive_noted.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(500)) {
            alive_noted = Some(now);
            alive.path_alive();
        }
    };
    let pt = ctx.much_pt.load(Ordering::Relaxed);
    if pt != 0 {
        tracing::info!(pt, "meeting audio per speaker (x-much2)");
    }
    loop {
        let Ok((len, from)) = ctx.socket.recv_from(&mut buf).await else {
            continue;
        };
        let data = &buf[..len];
        match data.first().copied().unwrap_or(255) {
            0..=3 => {
                // Checks signed with our password are answered (any of
                // the peer's forks may check us); an unsigned or forged one
                // gets nothing and names no path.
                let signed = ice::is_stun_request(data)
                    && ctx.socket.answer_check(data, from, &ctx.local_pwd).await;
                // Either their check reached us or ours was answered: this
                // address works.
                // Every working address is reported once (ICE picks the best).
                let theirs = signed && ice::check_is_from(data, &ctx.remote_ufrag);
                if ice::is_stun_request(data) && !signed && unsigned_logged < 3 {
                    unsigned_logged += 1;
                    tracing::info!(%from, len, "ICE: a check we didn't answer (not signed with our password)");
                }
                let answered = !theirs && ctx.pending.answered(data, &ctx.remote_pwd);
                let checked = theirs || answered;
                if answered {
                    // (the call's reconnect watch, TASK-0628)
                    consent_seen = true;
                    note_alive(std::time::Instant::now());
                }
                if checked && ice_paths.len() < MAX_ICE_PATHS {
                    ice_paths.insert(from);
                }
                if checked && announced.len() < 8 && announced.insert(from) {
                    tracing::info!(%from, their_check = theirs, "ICE: a path answered");
                    let _ = ctx.peer_tx.try_send(from);
                }
            }
            20..=63 => {
                // DTLS only on a path ICE checked (as ICE requires): another
                // address's datagrams could disturb the handshake.
                if !ice_paths.contains(&from) {
                    if off_path_dtls < 3 {
                        off_path_dtls += 1;
                        tracing::info!(%from, len, "DTLS from an address ICE didn't check: dropped");
                    }
                    continue;
                }
                if !dtls_seen {
                    dtls_seen = true;
                    tracing::info!(%from, len, "first DTLS datagram from the peer");
                }
                // Full: dropped (DTLS retransmits); gone: the session ended.
                let _ = ctx.dtls_tx.try_send(data.to_vec());
            }
            128..=191 => {
                // RTCP (payload types 200-204 after the marker bit) is
                // not decoded yet.
                let pt = data.get(1).map(|b| b & 0x7f).unwrap_or(0);
                // RTCP (200-206 after the marker bit) is decrypted once and
                // read by everything that needs it.
                let rtcp_plain = if (72..=78).contains(&pt) {
                    ctx.srtp
                        .lock()
                        .await
                        .as_mut()
                        .and_then(|c| c.unprotect_rtcp(data).ok())
                } else {
                    None
                };
                // The peer's authenticated RTCP says the path works too (a
                // media server that stops answering consent checks, as the
                // voicemail service's, still reports; TASK-0628).
                if rtcp_plain.is_some() && !consent_seen {
                    note_alive(std::time::Instant::now());
                }
                // Transport-wide feedback on what we send: the send-side
                // estimate (Teams' send limit).
                if let (Some(p), Some(b)) = (&rtcp_plain, &ctx.bwe)
                    && let Some(bps) = b
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .on_rtcp(p, std::time::Instant::now())
                    && bwe_logged.elapsed() > Duration::from_secs(5)
                {
                    bwe_logged = std::time::Instant::now();
                    tracing::info!(kbps = (bps / 1000.0) as u64, "send-side estimate");
                }
                // Receiver reports on our audio (diagnostics): what the
                // peer got of it.
                if pt == 72 || pt == 73 {
                    let plain = rtcp_plain.clone();
                    // Round-trip times for what we send (Call health).
                    if let Some(p) = &plain {
                        for (ssrc, lsr, dlsr) in report_timings(p) {
                            if let Some(s) = health.sending(ssrc) {
                                s.report(lsr, dlsr);
                            }
                        }
                    }
                    if let Some(p) = plain
                        && let Some(rb) = report_block(&p, ctx.audio_ssrc)
                    {
                        {
                            let mut st = ctx.stats.lock().await;
                            st.remote_loss = Some(f64::from(rb.0) / 256.0);
                            st.remote_jitter = Some(f64::from(rb.3) / f64::from(ctx.audio_clock));
                        }
                        if rr_logged.elapsed() > Duration::from_secs(5) {
                            rr_logged = std::time::Instant::now();
                            tracing::debug!(
                                fraction = rb.0,
                                lost = rb.1,
                                highest_seq = rb.2,
                                jitter = rb.3,
                                "receiver report on our audio"
                            );
                        }
                    }
                }
                if (72..=78).contains(&pt) {
                    // RTCP: NACKs for what we send go to its retransmission
                    // (TASK-0921).
                    #[cfg(feature = "video")]
                    if let Some(p) = &rtcp_plain {
                        for (ssrc, r) in &ctx.resend {
                            let lost = super::rtx::nacked(p, *ssrc);
                            if !lost.is_empty() {
                                tracing::trace!(ssrc, ?lost, "NACK");
                                r.ask(&lost);
                            }
                        }
                    }
                    // RTCP: keyframe requests for what we send.
                    #[cfg(feature = "video")]
                    {
                        let flags: Vec<(u32, Arc<AtomicBool>)> = ctx
                            .keyframe_req
                            .iter()
                            .filter_map(|(ssrc, slot)| {
                                let f = slot.lock().unwrap_or_else(|e| e.into_inner()).clone();
                                f.map(|f| (*ssrc, f))
                            })
                            .collect();
                        if !flags.is_empty()
                            && let Some(p) = &rtcp_plain
                        {
                            for (ssrc, flag) in flags {
                                if super::webrtc_video::wants_keyframe(p, ssrc) {
                                    tracing::debug!(ssrc, "keyframe requested");
                                    flag.store(true, Ordering::Relaxed);
                                }
                            }
                        }
                    }
                    continue;
                }
                let arrived = std::time::Instant::now();
                let (plain, gone) = {
                    let mut guard = ctx.srtp.lock().await;
                    match guard.as_mut() {
                        Some(c) => (c.unprotect(data).ok(), c.take_evicted()),
                        None => (None, Vec::new()),
                    }
                };
                per_ssrc.follow(gone, &health);
                let Some(plain) = plain else {
                    ctx.stats.lock().await.packets_undecryptable += 1;
                    continue;
                };
                if !consent_seen {
                    note_alive(arrived);
                }
                // Congestion control counts only the peer's authenticated
                // packets (the header and its extensions are in the clear,
                // so anyone could otherwise fake arrivals).
                if let Some((rec, ssrc)) = &ctx.twcc
                    && let Some(seq) = super::twcc::sequence_number(&plain, ctx.twcc_id)
                    && *ctx.remote.lock().await == Some(from)
                {
                    rec.lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .record(seq, arrived);
                    if let Some(b) = plain.get(8..12) {
                        ssrc.store(
                            u32::from_be_bytes([b[0], b[1], b[2], b[3]]),
                            Ordering::Relaxed,
                        );
                    }
                }
                {
                    let mut s = ctx.stats.lock().await;
                    s.packets_received += 1;
                    s.bytes_received += len as u64;
                }
                // OST_DUMP_RTP=<file>: every decrypted RTP packet of payload
                // type OST_DUMP_RTP_PT (default 113, x-much2; a camera's H.264
                // type works too), length-prefixed (protocol research).
                if let Some(path) = crate::dev_env_string("OST_DUMP_RTP") {
                    let want: u8 = std::env::var("OST_DUMP_RTP_PT")
                        .ok()
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(113);
                    if pt == want {
                        use std::io::Write;
                        if let Ok(mut f) = std::fs::OpenOptions::new()
                            .create(true)
                            .append(true)
                            .open(&path)
                        {
                            let _ = f.write_all(&(plain.len() as u32).to_le_bytes());
                            let _ = f.write_all(&plain);
                        }
                    }
                }
                // A meeting slot by its SSRC range, else the line by its
                // payload type (RTX on a slot's range falls through).
                #[cfg(feature = "video")]
                let ssrc = plain
                    .get(8..12)
                    .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
                    .unwrap_or(0);
                #[cfg(feature = "video")]
                if let Some(stream) = ctx
                    .video
                    .iter()
                    .find(|v| {
                        // A slot answered with X-H264UC first may carry
                        // H.264 too, and the other way round.
                        let camera = |p: u8| p == PT_X_H264UC || p == PT_H264_OFFER;
                        let vpt = v.pt.load(Ordering::Relaxed);
                        (vpt == pt || (camera(pt) && camera(vpt)))
                            && v.range.as_ref().is_some_and(|r| in_range(r, ssrc))
                    })
                    .or_else(|| {
                        ctx.video
                            .iter()
                            .find(|v| v.pt.load(Ordering::Relaxed) == pt && v.range.is_none())
                    })
                {
                    if per_ssrc.noted.insert((ssrc, pt)) {
                        tracing::debug!(ssrc, pt, to = stream.rx.key(), "video stream routed");
                    }
                    // OST_VIDEO_META=1: each video stream's header extensions
                    // and NAL types (SEI/PACSI bytes, never the picture) when
                    // they change (protocol research).
                    if video_meta_on && video_meta_lines < 3000 {
                        let meta = rtp::h264_metadata(&plain);
                        let shape: String = meta
                            .split(' ')
                            .map(|w| w.split(':').next().unwrap_or(w))
                            .collect::<Vec<_>>()
                            .join(" ");
                        let seen = per_ssrc.video_meta.entry(ssrc).or_default();
                        seen.0 += 1;
                        if seen.0 <= 20 || seen.1 != shape || meta.contains('[') {
                            video_meta_lines += 1;
                            tracing::info!(ssrc, pt, to = stream.rx.key(), n = seen.0, %meta, "video meta");
                            seen.1 = shape;
                        }
                    }
                    // On hold (also locally, for a call waiting): nothing of
                    // its video reaches the frames shown (they're the call
                    // in the window's). The gap makes the decoder ask for a
                    // keyframe once it's back.
                    if ctx.held.load(Ordering::Relaxed) {
                        continue;
                    }
                    if let Ok(pkt) = rtp::decode(&plain) {
                        let kind = if stream.rx.key() == "share" {
                            super::call_health::Kind::ShareRecv
                        } else {
                            super::call_health::Kind::VideoRecv
                        };
                        health
                            .stream(kind, pkt.ssrc)
                            .received(pkt.payload.len(), pkt.sequence_number);
                        stream.ssrc.store(pkt.ssrc, Ordering::Relaxed);
                        stream.rx.push(super::webrtc_video::VideoPacket {
                            payload: pkt.payload.to_vec(),
                            marker: pkt.marker,
                            seq: pkt.sequence_number,
                            timestamp: pkt.timestamp,
                            ssrc: pkt.ssrc,
                        });
                    }
                    continue;
                }
                // Meeting audio: the mix, or each speaker's own (x-much2).
                let much_packet = pt != 0 && ctx.much_pt.load(Ordering::Relaxed) == pt;
                let is_audio = decoder.handles(pt) || much_packet;
                if !is_audio
                    && let Ok(pkt) = rtp::decode(&plain)
                    && per_ssrc.noted.insert((pkt.ssrc, pt))
                {
                    tracing::debug!(ssrc = pkt.ssrc, pt, len, "RTP stream nothing receives");
                }
                // A meeting's mix names who is in it: the speakers.
                if is_audio && let Some(speakers) = &ctx.speakers {
                    let csrcs = super::active_speakers::csrcs(&plain);
                    speakers
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .record(&csrcs, std::time::Instant::now());
                }
                // Call health counts every audio packet that arrives,
                // whether or not it's played.
                if is_audio && let Ok(pkt) = rtp::decode(&plain) {
                    let s = health.stream(super::call_health::Kind::AudioRecv, pkt.ssrc);
                    s.received(pkt.payload.len(), pkt.sequence_number);
                    let clock = if pkt.payload_type == 0 { 8_000 } else { 48_000 };
                    s.arrived(pkt.timestamp, started.elapsed().as_secs_f64(), clock);
                    if s.packets.load(Ordering::Relaxed) == 1 {
                        health.set_codec(
                            super::call_health::Kind::AudioRecv,
                            if much_packet {
                                "MUCHv2"
                            } else if pkt.payload_type == 0 {
                                "PCMU"
                            } else {
                                "OPUS"
                            },
                        );
                    }
                }
                if let (Some(tx), Ok(pkt)) = (&ctx.spk_tx, rtp::decode(&plain))
                    && is_audio
                    && !ctx.held.load(Ordering::Relaxed)
                    && !ctx.no_audio.load(Ordering::Relaxed)
                {
                    // Packets lost just before this one (none for the
                    // first; a packet behind the line has been concealed).
                    let gap = per_ssrc
                        .next_seq
                        .get(&pkt.ssrc)
                        .map(|&want| pkt.sequence_number.wrapping_sub(want) as i16);
                    if losses != (0, 0, 0) && losses_logged.elapsed() >= Duration::from_secs(10) {
                        tracing::info!(
                            concealed = losses.0,
                            unconcealed = losses.1,
                            late = losses.2,
                            "call audio packets lost"
                        );
                        losses = (0, 0, 0);
                        losses_logged = std::time::Instant::now();
                    }
                    if gap.is_some_and(|g| (-LATE_WINDOW..0).contains(&g)) {
                        losses.2 += 1;
                        ctx.stats
                            .lock()
                            .await
                            .audio_loss
                            .on_packet(pkt.sequence_number);
                        continue;
                    }
                    per_ssrc
                        .next_seq
                        .insert(pkt.ssrc, pkt.sequence_number.wrapping_add(1));
                    let missing = gap.map_or(0, |g| usize::try_from(g).unwrap_or(0));
                    let lost = if missing <= super::audio_codec::MAX_CONCEALED {
                        missing
                    } else {
                        0
                    };
                    losses.0 += lost as u64;
                    losses.1 += (missing - lost) as u64;
                    let stereo = if much_packet {
                        // Each speaker decoded on their own and placed at
                        // their own tile (centred while spatial audio is
                        // off or doesn't apply).
                        let mut out = if lost > 0 {
                            much.conceal(&pkt.payload, lost, &super::spatial::azimuth_of)
                        } else {
                            Vec::new()
                        };
                        out.extend(much.decode(&pkt.payload, &super::spatial::azimuth_of));
                        out
                    } else {
                        let mut pcm = if lost > 0 {
                            decoder.conceal(pkt.payload_type, &pkt.payload, lost)
                        } else {
                            Vec::new()
                        };
                        pcm.extend(decoder.decode(pkt.payload_type, &pkt.payload));
                        if pcm.is_empty() {
                            Vec::new()
                        } else {
                            // Spatial audio over a mix: where its speakers'
                            // tiles are (else centred).
                            let azimuth =
                                super::spatial::azimuth_for(&super::active_speakers::csrcs(&plain));
                            spatializer.process(&pcm, azimuth)
                        }
                    };
                    {
                        let mut st = ctx.stats.lock().await;
                        st.audio_loss.on_packet(pkt.sequence_number);
                        st.audio_samples_received += stereo.len() as u64;
                    }
                    if per_ssrc.noted.insert((pkt.ssrc, pkt.payload_type)) {
                        tracing::debug!(
                            ssrc = pkt.ssrc,
                            pt = pkt.payload_type,
                            len = pkt.payload.len(),
                            samples = stereo.len(),
                            "audio stream played"
                        );
                    }
                    if !stereo.is_empty() {
                        let _ = tx.try_send(stereo);
                    }
                }
            }
            _ => {}
        }
    }
}

/// A packet this far behind its stream's next one is late (its place
/// was concealed); further behind, the stream started over.
const LATE_WINDOW: i16 = 100;

struct SendCtx {
    socket: Arc<MediaSocket>,
    remote: Arc<Mutex<Option<Route>>>,
    srtp: Arc<Mutex<Option<srtp::SrtpStreams>>>,
    ssrc: u32,
    stats: Arc<Mutex<WebRtcStats>>,
    mic_rx: Option<std::sync::mpsc::Receiver<Vec<i16>>>,
    muted: Arc<AtomicBool>,
    held: Arc<AtomicBool>,
    /// Without audio: the microphone stays out, muted or not.
    no_audio: Arc<AtomicBool>,
    /// The telephone-event payload type and the keys to send.
    dtmf: Option<(u8, mpsc::UnboundedReceiver<u8>)>,
    /// Encodes the microphone (Opus or PCMU, as negotiated).
    encoder: super::audio_codec::Encoder,
    /// In a meeting: transport-wide sequence numbers on what we send.
    bwe: Option<super::send_bwe::Shared>,
}

/// Every report block (24 bytes) of the sender and receiver reports in a
/// compound RTCP packet. A report's blocks are read only within the report
/// itself (as its length says, and as far as the packet goes), so the
/// blocks never overlap: a packet of `n` bytes has at most `n / 24`.
fn report_blocks(rtcp: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 8 <= rtcp.len() {
        let rc = usize::from(rtcp[at] & 0x1f);
        let pt = rtcp[at + 1];
        let len = (usize::from(u16::from_be_bytes([rtcp[at + 2], rtcp[at + 3]])) + 1) * 4;
        let end = (at + len).min(rtcp.len());
        let first = match pt {
            200 => at + 28,
            201 => at + 8,
            _ => {
                at += len;
                continue;
            }
        };
        for i in 0..rc {
            let Some(b) = rtcp.get(first + i * 24..(first + i * 24 + 24).min(end)) else {
                break;
            };
            if b.len() < 24 {
                break;
            }
            out.push(b);
        }
        at += len;
    }
    out
}

/// Every report block's (SSRC, LSR, DLSR) in a compound RTCP packet.
fn report_timings(rtcp: &[u8]) -> Vec<(u32, u32, u32)> {
    let word = |b: &[u8], o: usize| u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    report_blocks(rtcp)
        .into_iter()
        .map(|b| (word(b, 0), word(b, 16), word(b, 20)))
        .collect()
}

/// The report block on `ssrc` in a compound RTCP packet (SR or RR):
/// (fraction lost, cumulative lost, extended highest sequence, jitter).
fn report_block(rtcp: &[u8], ssrc: u32) -> Option<(u8, u32, u32, u32)> {
    let b = report_blocks(rtcp)
        .into_iter()
        .find(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) == ssrc)?;
    Some((
        b[4],
        u32::from_be_bytes([0, b[5], b[6], b[7]]),
        u32::from_be_bytes([b[8], b[9], b[10], b[11]]),
        u32::from_be_bytes([b[12], b[13], b[14], b[15]]),
    ))
}

/// A dial-pad tone being sent: its event, start timestamp and packets sent.
struct Tone {
    event: u8,
    start_ts: u32,
    sent: u32,
}

/// The packets of one tone: DTMF_PACKETS growing ones, the last marked end,
/// then the end packet twice more (RFC 4733 2.5.1.4 asks for three).
fn tone_packet(tone: &Tone, step: u32) -> Option<(bool, [u8; 4])> {
    let end_at = DTMF_PACKETS - 1;
    if tone.sent > end_at + 2 {
        return None;
    }
    let n = tone.sent.min(end_at);
    let duration = ((n + 1) * step).min(u16::MAX as u32) as u16;
    Some((
        tone.sent == 0,
        dtmf_payload(tone.event, tone.sent >= end_at, duration),
    ))
}

/// Seal and send what a camera or screen sender produced, counting it for
/// Call health, with an RTCP sender report each second (as WebRTC sends
/// for video: the processor's receiver reports on it then carry the
/// round-trip time). The packets are paced (TASK-0921): a frame's go out
/// spread at a multiple of the target bitrate `probe_line`'s sender aims
/// at, not back to back. On a line given as `probe_line` (the camera's and
/// the shared screen's), bandwidth probes go out between frames whenever
/// the call's send side asks for one and nothing is waiting to be sent
/// (TASK-0845); with both lines sending, whichever asks first sends it.
/// With `resend` (the line's retransmission, once RTX is negotiated), the
/// packets sent are kept for NACKs, and what a NACK asks for goes again on
/// the RTX stream ahead of new media (TASK-0921).
#[cfg(feature = "video")]
#[allow(clippy::too_many_arguments)]
async fn forward_video(
    mut rx: tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>,
    socket: Arc<MediaSocket>,
    peer: Route,
    srtp: Arc<Mutex<Option<srtp::SrtpStreams>>>,
    kind: super::call_health::Kind,
    ssrc: u32,
    bwe: Option<super::send_bwe::Shared>,
    probe_line: Option<Arc<super::webrtc_video::RtpLine>>,
    resend: Option<Arc<super::rtx::Resender>>,
) {
    use super::packet_pacer::PacketPacer;
    let health = super::call_health::current().stream(kind, ssrc);
    let mut sent = SentVideo::default();
    let pacing = super::packet_pacer::enabled();
    let mut pacer = PacketPacer::new(pacing);
    // Each keyframe's time in the queue, for the log (TASK-0921).
    let mut clock = super::packet_pacer::FrameClock::default();
    let mut open = true;
    let mut last_report = std::time::Instant::now();
    let mut paced_logged = std::time::Instant::now();
    let mut resend_logged = super::rtx::Counts::default();
    let mut idle = tokio::time::interval(Duration::from_millis(100));
    idle.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        let now = std::time::Instant::now();
        // The pacer's next slot (an hour away: nothing is waiting).
        let slot = pacer
            .next_at(now)
            .unwrap_or(now + Duration::from_secs(3600));
        tokio::select! {
            p = rx.recv(), if open => match p {
                Some(p) => {
                    let now = std::time::Instant::now();
                    clock.handed(&p, now);
                    pacer.push(p, now);
                }
                None => open = false,
            },
            _ = tokio::time::sleep_until(tokio::time::Instant::from_std(slot)) => {}
            () = resend_asked(resend.as_deref()) => {
                if let Some(r) = &resend {
                    let now = std::time::Instant::now();
                    for p in r.take(now, resend_gap(&health)) {
                        pacer.push_urgent(p, now);
                    }
                }
            }
            _ = idle.tick() => {}
        }
        // A frame's packets come together: queue them all.
        while let Ok(p) = rx.try_recv() {
            let now = std::time::Instant::now();
            clock.handed(&p, now);
            pacer.push(p, now);
        }
        if !open && pacer.is_empty() {
            break;
        }
        let target = probe_line.as_ref().map_or(0, |l| l.target_bps());
        while let Some(p) = pacer.pop(target, std::time::Instant::now()) {
            // Our media is kept for NACKs (a retransmission is on the RTX
            // stream's SSRC, and isn't), and clocked for the keyframe log.
            let media = p.get(8..12) == Some(&ssrc.to_be_bytes()[..]);
            if let Some(r) = resend.as_ref().filter(|_| media) {
                r.record(&p, std::time::Instant::now());
            }
            let keyframe = if media {
                clock.sent(&p, std::time::Instant::now())
            } else {
                None
            };
            sent.send(p, media, &socket, peer, &srtp, bwe.as_ref(), &health)
                .await;
            if let Some(k) = keyframe {
                tracing::info!(
                    ssrc,
                    packets = k.packets,
                    kbytes = k.bytes / 1000,
                    queued_ms = k.queued.as_millis() as u64,
                    pacing,
                    target_kbps = target / 1000,
                    "keyframe sent"
                );
            }
        }
        if paced_logged.elapsed() >= Duration::from_secs(10) {
            paced_logged = std::time::Instant::now();
            let waited = pacer.take_max_wait();
            if !waited.is_zero() {
                tracing::debug!(
                    ssrc,
                    max_wait_ms = waited.as_millis() as u64,
                    target_kbps = target / 1000,
                    "video packets paced"
                );
            }
            if let Some(r) = &resend {
                log_resent(ssrc, r, &mut resend_logged);
            }
        }
        // A probe, between frames: nothing waits behind it.
        if let (Some(b), Some(line), Some(pt)) = (&bwe, &probe_line, sent.last_pt)
            && sent.frame_done
            && rx.is_empty()
            && pacer.is_empty()
        {
            let due = b
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .probe_due(std::time::Instant::now());
            if let Some(cluster) = due {
                sent.last_seq = send_probe(
                    cluster,
                    line,
                    pt,
                    (sent.last_seq, sent.last_ts),
                    &socket,
                    peer,
                    &srtp,
                    b,
                    resend.as_deref(),
                )
                .await;
            }
        }
        if last_report.elapsed() >= Duration::from_secs(1) && sent.packets > 0 {
            last_report = std::time::Instant::now();
            let sr = super::rtcp::build_sender_report(
                &super::rtcp::RtpSendStats {
                    packets_sent: sent.packets,
                    bytes_sent: sent.octets,
                    ssrc,
                    last_rtp_timestamp: sent.last_ts,
                },
                &super::rtcp::RtpRecvStats::default(),
                0,
                "ost",
            );
            let sealed = srtp
                .lock()
                .await
                .as_mut()
                .and_then(|c| c.protect_rtcp(&sr).ok());
            if let Some(sealed) = sealed {
                let _ = socket.send_to(&sealed, peer).await;
            }
        }
    }
}

/// What a video line has sent: the sender report's counts, and where its
/// numbering and frames stand (for probes).
#[cfg(feature = "video")]
#[derive(Default)]
struct SentVideo {
    packets: u32,
    octets: u32,
    last_ts: u32,
    last_pt: Option<u8>,
    last_seq: u16,
    /// Whether the last packet sent ended a frame (the marker bit): probes
    /// go between frames, never inside one.
    frame_done: bool,
}

#[cfg(feature = "video")]
impl SentVideo {
    /// Stamp, seal and send one packet, counting it: in the sender report
    /// and for probes only when it's the line's `media` (not a
    /// retransmission on the RTX stream).
    async fn send(
        &mut self,
        mut p: Vec<u8>,
        media: bool,
        socket: &MediaSocket,
        peer: Route,
        srtp: &Mutex<Option<srtp::SrtpStreams>>,
        bwe: Option<&super::send_bwe::Shared>,
        health: &super::call_health::Stream,
    ) {
        let plain_len = p.len();
        if let Some(b) = bwe {
            b.lock()
                .unwrap_or_else(|e| e.into_inner())
                .stamp(&mut p, std::time::Instant::now());
        }
        let sealed = srtp.lock().await.as_mut().and_then(|c| c.protect(&p).ok());
        let Some(sealed) = sealed else { return };
        if socket.send_to(&sealed, peer).await.is_err() {
            return;
        }
        let payload = plain_len.saturating_sub(12);
        health.sent(payload);
        if !media {
            return;
        }
        self.packets = self.packets.wrapping_add(1);
        self.octets = self.octets.wrapping_add(payload as u32);
        if let Some(b) = p.get(4..8) {
            self.last_ts = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        }
        self.last_pt = p.get(1).map(|b| b & 0x7f);
        self.frame_done = p.get(1).is_some_and(|b| b & 0x80 != 0);
        if let Some(b) = p.get(2..4) {
            self.last_seq = u16::from_be_bytes([b[0], b[1]]);
        }
    }
}

/// What a line's retransmission did since `logged`, to the log when NACKs
/// asked for anything (every 10 s, from the paced video loop); `logged`
/// then moves on. Whether a line went.
#[cfg(feature = "video")]
fn log_resent(ssrc: u32, r: &super::rtx::Resender, logged: &mut super::rtx::Counts) -> bool {
    let c = r.counts();
    if c.asked == logged.asked {
        return false;
    }
    tracing::info!(
        ssrc,
        asked = c.asked - logged.asked,
        resent = c.resent - logged.resent,
        missing = c.missing - logged.missing,
        held = c.held - logged.held,
        kbytes = (c.resent_bytes - logged.resent_bytes) / 1000,
        "video packets retransmitted (10 s)"
    );
    *logged = c;
    true
}

/// A NACK for the line (never, without retransmission).
#[cfg(feature = "video")]
async fn resend_asked(resend: Option<&super::rtx::Resender>) {
    match resend {
        Some(r) => r.asked().await,
        None => std::future::pending().await,
    }
}

/// How long a packet resent waits before a NACK sends it again: the
/// round-trip time the peer's receiver reports give (a copy is on its way
/// until then), within 10-200 ms; [`super::rtx::RESEND_GAP`] without one.
#[cfg(feature = "video")]
fn resend_gap(health: &super::call_health::Stream) -> Duration {
    match health.rtt_us.load(Ordering::Relaxed) {
        0 => super::rtx::RESEND_GAP,
        us => {
            Duration::from_micros(us).clamp(Duration::from_millis(10), Duration::from_millis(200))
        }
    }
}

/// Send probe `cluster` as padding on `line` (a camera's or a shared
/// screen's), spaced to its rate, each packet stamped for transport-wide
/// feedback and numbered on from `after` (the last packet sent: sequence
/// number, RTP timestamp). It stops early once the line's sender numbers
/// another packet, so media never waits behind padding numbered after it. Returns the last sequence
/// number sent.
#[cfg(feature = "video")]
#[allow(clippy::too_many_arguments)]
async fn send_probe(
    cluster: super::send_bwe::ProbeCluster,
    line: &super::webrtc_video::RtpLine,
    pt: u8,
    after: (u16, u32),
    socket: &MediaSocket,
    peer: Route,
    srtp: &Mutex<Option<srtp::SrtpStreams>>,
    bwe: &super::send_bwe::Shared,
    rtx: Option<&super::rtx::Resender>,
) -> u16 {
    let (mut last, timestamp) = after;
    let size = super::send_bwe::PROBE_PADDING + 12 + 8 + 16;
    let gap = cluster.spacing(size);
    let start = tokio::time::Instant::now();
    let mut sent = 0;
    for i in 0..cluster.packets {
        // On the RTX stream when the line resends (nothing in the media
        // numbering that a NACK could ask for and never get); else numbered
        // on after the media, never past media numbered since.
        let padding = rtx
            .filter(|_| line.numbered_last(last))
            .and_then(|r| r.padding(pt, timestamp, super::send_bwe::PROBE_PADDING));
        let mut p = match padding {
            Some(p) => p,
            None if rtx.is_some_and(|r| r.payload_type(pt).is_some()) => break,
            None => {
                let Some(seq) = line.take_seq_after(last) else {
                    break;
                };
                last = seq;
                super::webrtc_video::padding_packet(
                    pt,
                    seq,
                    timestamp,
                    line.ssrc(),
                    super::send_bwe::PROBE_PADDING,
                )
            }
        };
        bwe.lock().unwrap_or_else(|e| e.into_inner()).stamp_probe(
            &mut p,
            std::time::Instant::now(),
            cluster.id,
        );
        let sealed = srtp.lock().await.as_mut().and_then(|c| c.protect(&p).ok());
        if let Some(sealed) = sealed {
            let _ = socket.send_to(&sealed, peer).await;
        }
        sent += 1;
        // Paced to the cluster's rate (from its start, so timer slack
        // doesn't add up).
        tokio::time::sleep_until(start + gap * (i as u32 + 1)).await;
    }
    bwe.lock()
        .unwrap_or_else(|e| e.into_inner())
        .probe_finished(&cluster, sent);
    tracing::debug!(
        id = cluster.id,
        kbps = (cluster.bps / 1000.0) as u64,
        packets = sent,
        of = cluster.packets,
        "bandwidth probe sent"
    );
    last
}

async fn send_loop(mut ctx: SendCtx) {
    // Only fresh microphone frames: what the mic heard while the call
    // connected is dropped, and at most a few frames wait (mic_queue).
    let mut mic = ctx.mic_rx.take().map(super::mic_queue::MicQueue::new);
    let r = random_u64();
    let (mut seq, mut ts) = (r as u16, (r >> 16) as u32);
    let mut tick = tokio::time::interval(Duration::from_millis(rtp::PACKET_INTERVAL_MS));
    let mut tone: Option<Tone> = None;
    let (mut sent_packets, mut sent_octets) = (0u32, 0u32);
    let health = super::call_health::current();
    let health_send = health.stream(super::call_health::Kind::AudioSend, ctx.ssrc);
    health.set_codec(
        super::call_health::Kind::AudioSend,
        match ctx.encoder.codec() {
            super::audio_codec::Codec::Pcmu => "PCMU",
            super::audio_codec::Codec::Opus(_) => "OPUS",
        },
    );
    loop {
        let due = tick.tick().await;
        // Ticks missed while this one was late (they fire at once next).
        let behind = (due.elapsed().as_millis() / u128::from(rtp::PACKET_INTERVAL_MS)) as usize;
        let frame = mic.as_mut().and_then(|q| q.pop_behind(behind));
        if tone.is_none()
            && let Some((_, rx)) = ctx.dtmf.as_mut()
            && let Ok(event) = rx.try_recv()
        {
            tone = Some(Tone {
                event,
                start_ts: ts,
                sent: 0,
            });
        }
        let step = ctx.encoder.codec().timestamp_step();
        let packet = match (
            tone.as_ref().and_then(|t| tone_packet(t, step)),
            ctx.dtmf.as_ref(),
        ) {
            (Some((first, payload)), Some((pt, _))) => {
                let t = tone.as_mut().map(|t| {
                    t.sent += 1;
                    t.start_ts
                });
                let mut p = rtp::encode(*pt, seq, t.unwrap_or(ts), ctx.ssrc, &payload);
                if first {
                    p[1] |= 0x80;
                }
                p
            }
            _ => {
                tone = None;
                // (Without audio, as on hold: no microphone and no shared
                // computer sound, whether or not it's muted.)
                let held = ctx.held.load(Ordering::Relaxed) || ctx.no_audio.load(Ordering::Relaxed);
                let live = !ctx.muted.load(Ordering::Relaxed) && !held;
                let mic = frame.filter(|_| live);
                // Shared computer sound (Include sound) goes in with the
                // mic, and alone while it's muted; nothing while held.
                #[cfg(feature = "audio")]
                let mic = if held {
                    mic
                } else {
                    super::system_sound::mix(mic, (super::audio_codec::CALL_RATE / 50) as usize)
                };
                let payload = ctx.encoder.encode(mic.as_deref());
                rtp::encode(
                    ctx.encoder.codec().payload_type(),
                    seq,
                    ts,
                    ctx.ssrc,
                    &payload,
                )
            }
        };
        let audio_len = packet.len();
        let mut packet = packet;
        if let Some(b) = &ctx.bwe {
            b.lock()
                .unwrap_or_else(|e| e.into_inner())
                .stamp(&mut packet, std::time::Instant::now());
        }
        let protected = {
            let mut guard = ctx.srtp.lock().await;
            guard.as_mut().and_then(|c| c.protect(&packet).ok())
        };
        let target = *ctx.remote.lock().await;
        if let (Some(p), Some(to)) = (protected, target)
            && ctx.socket.send_to(&p, to).await.is_ok()
        {
            let mut st = ctx.stats.lock().await;
            st.packets_sent += 1;
            st.audio_bytes_sent += audio_len.saturating_sub(12) as u64;
            health_send.sent(audio_len.saturating_sub(12));
            sent_packets = sent_packets.wrapping_add(1);
            sent_octets = sent_octets.wrapping_add(packet.len().saturating_sub(12) as u32);
        }
        // An RTCP sender report on our audio every 5 s, as WebRTC
        // stacks send them (a media processor maps our stream's clock and
        // counts with them).
        if seq % 250 == 0
            && let Some(to) = target
        {
            let sr = super::rtcp::build_sender_report(
                &super::rtcp::RtpSendStats {
                    packets_sent: sent_packets,
                    bytes_sent: sent_octets,
                    ssrc: ctx.ssrc,
                    last_rtp_timestamp: ts,
                },
                &super::rtcp::RtpRecvStats::default(),
                0,
                "ost",
            );
            let protected = ctx
                .srtp
                .lock()
                .await
                .as_mut()
                .and_then(|c| c.protect_rtcp(&sr).ok());
            if let Some(p) = protected {
                let _ = ctx.socket.send_to(&p, to).await;
            }
        }
        if seq % 250 == 0
            && let Some(q) = mic.as_mut()
        {
            let r = q.take_report();
            if r.dropped > 0 {
                tracing::info!(
                    peak = r.peak,
                    dropped = r.dropped,
                    "microphone queue cut to the newest frames"
                );
            } else {
                tracing::debug!(peak = r.peak, waiting = q.waiting(), "microphone queue");
            }
        }
        seq = seq.wrapping_add(1);
        ts = ts.wrapping_add(step);
    }
}

/// Blocking DTLS transport over the shared socket (or the relay): writes
/// go straight out, reads come from the receive loop's DTLS channel.
struct DtlsIo {
    socket: Arc<MediaSocket>,
    peer: Route,
    rx: std::sync::mpsc::Receiver<Vec<u8>>,
    /// How long a read waits for a datagram.
    wait: Duration,
    /// Datagrams read and written so far (a handshake that times out says
    /// whether anything came from the peer at all).
    reads: u32,
    writes: u32,
}

impl std::io::Read for DtlsIo {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self.rx.recv_timeout(self.wait) {
            Ok(pkt) => {
                self.reads = self.reads.saturating_add(1);
                let n = pkt.len().min(buf.len());
                buf[..n].copy_from_slice(&pkt[..n]);
                Ok(n)
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                Err(std::io::ErrorKind::WouldBlock.into())
            }
            // The receive loop ended (the call is over): an error, not "try
            // again", or the reader would spin on the closed channel.
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err(std::io::Error::new(
                std::io::ErrorKind::ConnectionAborted,
                "the call's receive loop ended",
            )),
        }
    }
}

impl std::io::Write for DtlsIo {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        // Non-blocking send on the shared tokio socket; a full buffer drops
        // the datagram and DTLS retransmits.
        self.writes = self.writes.saturating_add(1);
        match self.socket.try_send_to(buf, self.peer) {
            Ok(n) => Ok(n),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(buf.len()),
            Err(e) => Err(e),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Run the DTLS handshake and export SRTP keys: (our keying material, the
/// peer's), and the session (a meeting's data channel runs in it).
fn dtls_handshake(
    socket: Arc<MediaSocket>,
    peer: Route,
    rx: std::sync::mpsc::Receiver<Vec<u8>>,
    identity: &DtlsIdentity,
    expected_fingerprint: &str,
    client: bool,
) -> Result<(MediaKeys, openssl::ssl::SslStream<DtlsIo>)> {
    let mut ctx = SslContext::builder(SslMethod::dtls())?;
    // DTLS 1.2 at least, as WebRTC requires (RFC 8827).
    ctx.set_min_proto_version(Some(openssl::ssl::SslVersion::DTLS1_2))?;
    ctx.set_certificate(&identity.cert)?;
    ctx.set_private_key(&identity.key)?;
    // Test-harness builds: OST_DTLS_SRTP_PROFILES and OST_DTLS_GROUPS
    // offer other profiles or groups, to see what a peer picks; a profile
    // OST can't carry media with ends the call below, once logged.
    let profiles = crate::dev_env_string("OST_DTLS_SRTP_PROFILES");
    ctx.set_tlsext_use_srtp(profiles.as_deref().unwrap_or(SRTP_PROFILES))?;
    let groups = crate::dev_env_string("OST_DTLS_GROUPS");
    ctx.set_groups_list(groups.as_deref().unwrap_or(DTLS_GROUPS))?;
    // PEER also makes a server request the client's certificate.
    // WebRTC peers use self-signed certificates; trust comes from the SDP
    // fingerprint, checked below against the certificate actually presented.
    ctx.set_verify_callback(SslVerifyMode::PEER, |_, _| true);
    let ctx = ctx.build();
    let ssl = openssl::ssl::Ssl::new(&ctx)?;

    let io = DtlsIo {
        socket,
        peer,
        rx,
        wait: Duration::from_millis(200),
        reads: 0,
        writes: 0,
    };
    tracing::info!(client, %peer, "DTLS handshake starting");
    let deadline = std::time::Instant::now() + DTLS_TIMEOUT;
    let mut attempt = if client {
        ssl.connect(io)
    } else {
        ssl.accept(io)
    };
    let stream = loop {
        match attempt {
            Ok(s) => break s,
            Err(HandshakeError::WouldBlock(mid)) => {
                if std::time::Instant::now() > deadline {
                    let io = mid.get_ref();
                    bail!(
                        "DTLS handshake timed out (as the {}, {} datagrams from the peer, {} sent)",
                        if client { "client" } else { "server" },
                        io.reads,
                        io.writes
                    );
                }
                // Let OpenSSL retransmit its flight if its timer expired.
                // SAFETY: the pointer is the live SSL owned by `mid`, which
                // this thread owns, so nothing else uses it during the call.
                // SslRef is an opaque zero-sized handle: OpenSSL's state
                // behind it is foreign memory no Rust reference covers, so
                // SSL_ctrl changing it through the pointer breaks no
                // aliasing rule. DTLS_CTRL_HANDLE_TIMEOUT takes no argument
                // (0, null).
                unsafe {
                    openssl_sys::SSL_ctrl(
                        foreign_types_ptr(mid.ssl()),
                        DTLS_CTRL_HANDLE_TIMEOUT,
                        0,
                        std::ptr::null_mut(),
                    );
                }
                attempt = mid.handshake();
            }
            Err(HandshakeError::SetupFailure(e)) => return Err(e.into()),
            Err(HandshakeError::Failure(mid)) => {
                bail!("DTLS handshake failed: {}", mid.error())
            }
        }
    };

    let ssl = stream.ssl();
    let presented = ssl
        .peer_certificate()
        .context("Peer sent no DTLS certificate")?
        .digest(MessageDigest::sha256())?;
    let hex: Vec<String> = presented.iter().map(|b| format!("{b:02X}")).collect();
    let presented = format!("sha-256 {}", hex.join(":"));
    if !presented.eq_ignore_ascii_case(expected_fingerprint.trim()) {
        bail!("DTLS certificate does not match the SDP fingerprint");
    }
    let profile = ssl
        .selected_srtp_profile()
        .map(|p| p.name().to_string())
        .unwrap_or_default();
    // What the peer negotiated, for diagnostics and the cryptography
    // inventory (docs/security/cryptography.md): DTLS version, ECDHE
    // group, cipher, both certificates' keys and the SRTP profile.
    let key_of = |c: Option<X509>| {
        let Some(k) = c.and_then(|c| c.public_key().ok()) else {
            return String::new();
        };
        match k.ec_key().ok().and_then(|e| e.group().curve_name()) {
            Some(n) => n.short_name().unwrap_or("EC").to_string(),
            None if k.id() == openssl::pkey::Id::RSA => format!("RSA-{}", k.bits()),
            None => format!("{:?}-{}", k.id(), k.bits()),
        }
    };
    tracing::info!(
        client,
        dtls = %crate::tls::negotiated(ssl),
        peer_key = %key_of(ssl.peer_certificate()),
        local_key = %key_of(ssl.certificate().map(|c| c.to_owned())),
        srtp = %profile,
        "DTLS-SRTP negotiated"
    );
    let mut km = match profile.as_str() {
        SRTP_PROFILE_AEAD => vec![0u8; SRTP_AEAD_KEYING_LEN],
        SRTP_PROFILE => vec![0u8; SRTP_KEYING_LEN],
        _ => bail!("Peer chose unsupported SRTP profile {profile:?}"),
    };
    ssl.export_keying_material(&mut km, "EXTRACTOR-dtls_srtp", None)?;
    // Diagnostics (OST_TROUTER_DUMP_DIR): both certificates, for working
    // out how a peer derives its end-to-end encryption numbers.
    if crate::dev_env("OST_TROUTER_DUMP_DIR").is_some() {
        let der = |c: Option<X509>| {
            c.and_then(|c| c.to_der().ok())
                .map(|d| d.iter().map(|b| format!("{b:02x}")).collect::<String>())
                .unwrap_or_default()
        };
        let local = ssl.certificate().map(|c| c.to_owned());
        let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        let (mut cr, mut sr) = ([0u8; 32], [0u8; 32]);
        let (crn, srn) = (ssl.client_random(&mut cr), ssl.server_random(&mut sr));
        let mut master = [0u8; 48];
        let mn = ssl
            .session()
            .map(|s| s.master_key(&mut master))
            .unwrap_or(0);
        // A test call's keys, kept only in the developer dump directory:
        // the numbers may come from the DTLS-SRTP keying material.
        super::incoming::debug_dump(
            "dtls-certs",
            &format!(
                "client {client}\nlocal {}\npeer {}\nkm {}\nclient_random {}\nserver_random {}\nmaster {}\n",
                der(local),
                der(ssl.peer_certificate()),
                hex(&km[..]),
                hex(&cr[..crn]),
                hex(&sr[..srn]),
                hex(&master[..mn])
            ),
        );
    }
    let keys = if km.len() == SRTP_AEAD_KEYING_LEN {
        let (l, r) = split_aead_keys(&km, client);
        MediaKeys::Aead(l, r)
    } else {
        let km: &[u8; SRTP_KEYING_LEN] = km.as_slice().try_into()?;
        let (l, r) = split_srtp_keys(km, client);
        MediaKeys::Cm(l, r)
    };
    Ok((keys, stream))
}

/// Split AEAD_AES_256_GCM keying material (RFC 5764, 4.2:
/// client key, server key, client salt, server salt) into (local, remote).
fn split_aead_keys(
    km: &[u8],
    we_are_client: bool,
) -> (srtp::AeadKeyingMaterial, srtp::AeadKeyingMaterial) {
    const K: usize = srtp::AEAD_MASTER_KEY_LEN;
    const S: usize = srtp::AEAD_MASTER_SALT_LEN;
    let mat = |key: &[u8], salt: &[u8]| {
        let mut m = srtp::AeadKeyingMaterial {
            master_key: [0; K],
            master_salt: [0; S],
        };
        m.master_key.copy_from_slice(key);
        m.master_salt.copy_from_slice(salt);
        m
    };
    let client = mat(&km[..K], &km[2 * K..2 * K + S]);
    let server = mat(&km[K..2 * K], &km[2 * K + S..2 * K + 2 * S]);
    if we_are_client {
        (client, server)
    } else {
        (server, client)
    }
}

/// Teams' end-to-end encryption verification numbers for this DTLS session
/// ([`super::e2ee::security_numbers`] over our certificate's and the peer's
/// SHA-256 fingerprints); empty if either certificate is missing.
fn security_numbers(ssl: &openssl::ssl::SslRef) -> Vec<String> {
    let digest = |c: &openssl::x509::X509Ref| -> Option<[u8; 32]> {
        c.digest(MessageDigest::sha256())
            .ok()?
            .as_ref()
            .try_into()
            .ok()
    };
    let local = ssl.certificate().and_then(digest);
    let peer = ssl.peer_certificate().and_then(|c| digest(&c));
    match (local, peer) {
        (Some(l), Some(p)) => super::e2ee::security_numbers(&l, &p),
        _ => Vec::new(),
    }
}

/// The raw `SSL*` behind an `SslRef`.
fn foreign_types_ptr(ssl: &openssl::ssl::SslRef) -> *mut openssl_sys::SSL {
    use foreign_types::ForeignTypeRef;
    ssl.as_ptr()
}

fn random_u64() -> u64 {
    let b = uuid::Uuid::new_v4().into_bytes();
    u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

/// `DTLS_CTRL_HANDLE_TIMEOUT` (openssl/dtls1.h): run pending retransmits.
const DTLS_CTRL_HANDLE_TIMEOUT: std::os::raw::c_int = 74;

/// RFC 5764 §4.2 layout: client key, server key, client salt, server salt.
/// Returns (local, remote) for the given role.
fn split_srtp_keys(
    km: &[u8; SRTP_KEYING_LEN],
    we_are_client: bool,
) -> (srtp::SrtpKeyingMaterial, srtp::SrtpKeyingMaterial) {
    let mat = |key: &[u8], salt: &[u8]| {
        let mut m = srtp::SrtpKeyingMaterial {
            master_key: [0; 16],
            master_salt: [0; 14],
            tag: 1,
        };
        m.master_key.copy_from_slice(key);
        m.master_salt.copy_from_slice(salt);
        m
    };
    let client = mat(&km[0..16], &km[32..46]);
    let server = mat(&km[16..32], &km[46..60]);
    if we_are_client {
        (client, server)
    } else {
        (server, client)
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
pub(in crate::calling) mod tests {
    use super::*;

    const OFFER: &str = "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\na=group:BUNDLE 0 1 2\r\n\
m=audio 59842 RTP/SAVP 105 111 0 8 126\r\nc=IN IP4 52.115.84.98\r\n\
a=candidate:1 1 UDP 2130706431 52.115.84.98 59842 typ relay raddr 10.0.0.1 rport 5000\r\n\
a=ice-ufrag:2wdP\r\na=ice-pwd:F8gUHddBXyfqYtixpZlIvgWH\r\n\
a=fingerprint:sha-256 91:15:3E\r\na=setup:actpass\r\na=mid:0\r\na=rtcp-mux\r\n\
m=video 59842 RTP/SAVP 102 104\r\na=mid:1\r\n\
m=x-data 59842 RTP/SAVP 127 126\r\na=mid:2\r\n";

    #[tokio::test]
    async fn dtls_reads_end_when_the_receive_loop_does() {
        use std::io::Read;
        let socket = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
        let peer = socket.local_addr().unwrap().into();
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(DTLS_QUEUE);
        let mut io = DtlsIo {
            socket: Arc::new(MediaSocket::from(socket)),
            peer,
            rx,
            wait: Duration::from_millis(5),
            reads: 0,
            writes: 0,
        };
        let mut buf = [0u8; 16];
        // Nothing yet: try again.
        let e = io.read(&mut buf).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::WouldBlock);
        // A record comes through whole.
        tx.try_send(vec![7; 3]).unwrap();
        assert_eq!(io.read(&mut buf).unwrap(), 3);
        // The queue is bounded: the overflow is dropped, not stored.
        for _ in 0..DTLS_QUEUE {
            tx.try_send(vec![1]).unwrap();
        }
        assert!(tx.try_send(vec![1]).is_err());
        for _ in 0..DTLS_QUEUE {
            assert_eq!(io.read(&mut buf).unwrap(), 1);
        }
        // The receive loop ended: an error, not an endless "would block".
        drop(tx);
        let e = io.read(&mut buf).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::ConnectionAborted);
    }

    #[test]
    fn parses_dtls_offer() {
        let o = WebRtcOffer::parse(OFFER).unwrap();
        assert_eq!(o.ice_ufrag, "2wdP");
        assert_eq!(o.fingerprint, "sha-256 91:15:3E");
        assert_eq!(o.audio_mid, "0");
        assert_eq!(o.sections.len(), 3);
        assert_eq!(o.candidates.len(), 1);
        assert!(o.offers_pcmu(OFFER));
        assert!(WebRtcOffer::parse("v=0\r\nm=audio 1 RTP/SAVP 0\r\na=crypto:1 x\r\n").is_none());
    }

    #[test]
    fn a_media_processors_constrained_baseline_line_is_usable() {
        // A meeting answer's camera and sharing lines, as the processor
        // writes them (profile 42C01E): we send with its payload type.
        let line = |mid: &str, label: &str| {
            format!(
                "m=video 3478 RTP/SAVP 107\r\na=label:{label}\r\na=mid:{mid}\r\n\
                 a=rtpmap:107 H264/90000\r\n\
                 a=fmtp:107 profile-level-id=42C01E;packetization-mode=1;max-fs=3600\r\n"
            )
        };
        let sdp = format!(
            "v=0\r\n{}{}",
            line("1", "main-video"),
            line("11", "applicationsharing-video")
        );
        let camera = video_line(&sdp, "1", None).unwrap();
        assert_eq!(
            (camera.payload_type, camera.profile.as_str()),
            (107, "42c01e")
        );
        let sections = vec![
            ("1".to_string(), "video".to_string(), String::new()),
            ("11".to_string(), "video".to_string(), String::new()),
        ];
        let share = offered_sharing(&sdp, &sections, Some(107)).unwrap();
        assert_eq!((share.mid.as_str(), share.payload_type), ("11", 107));
    }

    #[cfg(feature = "video")]
    #[test]
    fn the_ceiling_follows_the_payload_type_the_camera_is_sent_on() {
        // A re-offer whose camera line adds PT 107 at 3.1, ranked first,
        // while the camera keeps sending on PT 108 at 3.0.
        let sdp = "v=0\r\nm=video 9 RTP/SAVP 107 108\r\na=mid:1\r\na=sendrecv\r\n\
                   a=rtpmap:107 H264/90000\r\n\
                   a=fmtp:107 packetization-mode=1;profile-level-id=42e01f\r\n\
                   a=rtpmap:108 H264/90000\r\n\
                   a=fmtp:108 packetization-mode=1;profile-level-id=42E01E\r\n";
        let held = camera_ceiling(sdp, "1", 108, false).expect("PT 108 is there");
        let held = held.expect("3.0 holds the camera");
        assert_eq!((held.max_fs, held.max_fps), (1620, 25));
        // On PT 107 nothing would hold it.
        assert_eq!(camera_ceiling(sdp, "1", 107, false), Some(None));
        // A payload type the line doesn't carry, or another line: the
        // ceiling is left as it is.
        assert_eq!(camera_ceiling(sdp, "1", 99, false), None);
        assert_eq!(camera_ceiling(sdp, "2", 108, false), None);
    }

    // (Video's own limits: the engine's tests also build without video,
    // as tools/ci/dtls-openssl4.sh builds them with audio alone.)
    #[cfg(feature = "video")]
    #[test]
    fn a_peers_level_reaches_the_camera_limits() {
        let line = |fmtp: &str| {
            format!(
                "v=0\r\nm=video 9 RTP/SAVP 107\r\na=mid:1\r\na=sendrecv\r\n\
                 a=rtpmap:107 H264/90000\r\na=fmtp:107 {fmtp}\r\n"
            )
        };
        let limits = |fmtp: &str| {
            let v = video_line(&line(fmtp), "1", None).unwrap();
            super::super::webrtc_video::negotiated_limits(&v.profile, &v.fmtp)
        };
        // Baseline 3.0 and nothing raised: less than 720p30.
        let l = limits("profile-level-id=42C01E;packetization-mode=1").unwrap();
        assert_eq!((l.max_fs, l.max_fps), (1620, 25));
        // Raised by max-fs and max-mbps, or a higher level: no limit.
        assert!(
            limits("profile-level-id=42C01E;packetization-mode=1;max-fs=3600;max-mbps=108000")
                .is_none()
        );
        assert!(limits("profile-level-id=42C02A;packetization-mode=1").is_none());
    }

    #[test]
    fn identity_fingerprint_is_sha256_hex() {
        let id = DtlsIdentity::generate().unwrap();
        let hex = id.fingerprint.strip_prefix("sha-256 ").unwrap();
        assert_eq!(hex.split(':').count(), 32);
    }

    #[test]
    fn aead_keys_follow_rfc5764_layout() {
        let km: [u8; SRTP_AEAD_KEYING_LEN] = std::array::from_fn(|i| i as u8);
        let (local, remote) = split_aead_keys(&km, true);
        assert_eq!((local.master_key[0], remote.master_key[0]), (0, 32));
        assert_eq!((local.master_salt[0], remote.master_salt[0]), (64, 76));
        let (l2, r2) = split_aead_keys(&km, false);
        assert_eq!(l2.master_key, remote.master_key);
        assert_eq!(r2.master_salt, local.master_salt);
    }

    #[test]
    fn identity_is_p384() {
        let id = DtlsIdentity::generate().unwrap();
        let curve = id.key.ec_key().unwrap().group().curve_name();
        assert_eq!(curve, Some(Nid::SECP384R1));
    }

    #[test]
    fn srtp_keys_follow_rfc5764_layout() {
        let km: [u8; 60] = std::array::from_fn(|i| i as u8);
        let (local, remote) = split_srtp_keys(&km, true);
        assert_eq!(local.master_key[0], 0);
        assert_eq!(remote.master_key[0], 16);
        assert_eq!(local.master_salt[0], 32);
        assert_eq!(remote.master_salt[0], 46);
        let (l2, r2) = split_srtp_keys(&km, false);
        assert_eq!(l2.master_key, remote.master_key);
        assert_eq!(r2.master_salt, local.master_salt);
    }

    #[tokio::test]
    async fn dtls_handshake_between_two_local_endpoints() {
        // Server side uses openssl directly; client is our handshake.
        let a = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
        let b = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let (a_addr, b_addr) = (a.local_addr().unwrap(), b.local_addr().unwrap());
        let server_id = DtlsIdentity::generate().unwrap();
        let server_fp = server_id.fingerprint.clone();

        // Server thread.
        let server = std::thread::spawn(move || {
            b.connect(a_addr).unwrap();
            b.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            struct Io(std::net::UdpSocket);
            impl std::io::Read for Io {
                fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                    self.0.recv(buf)
                }
            }
            impl std::io::Write for Io {
                fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                    self.0.send(buf)
                }
                fn flush(&mut self) -> std::io::Result<()> {
                    Ok(())
                }
            }
            let mut ctx = SslContext::builder(SslMethod::dtls()).unwrap();
            ctx.set_certificate(&server_id.cert).unwrap();
            ctx.set_private_key(&server_id.key).unwrap();
            ctx.set_tlsext_use_srtp(SRTP_PROFILES).unwrap();
            let ssl = openssl::ssl::Ssl::new(&ctx.build()).unwrap();
            let s = ssl
                .accept(Io(b))
                .unwrap_or_else(|_| panic!("server DTLS handshake failed"));
            let mut km = [0u8; SRTP_AEAD_KEYING_LEN];
            s.ssl()
                .export_keying_material(&mut km, "EXTRACTOR-dtls_srtp", None)
                .unwrap();
            (km, crate::tls::negotiated(s.ssl()).group)
        });

        // Client: feed datagrams from `a` into the handshake.
        let (tx, rx) = std::sync::mpsc::channel();
        let reader = {
            let a = a.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 2048];
                while let Ok((n, _)) = a.recv_from(&mut buf).await {
                    if tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            })
        };
        let client_id = DtlsIdentity::generate().unwrap();
        let (keys, _session) = tokio::task::spawn_blocking(move || {
            dtls_handshake(
                Arc::new(MediaSocket::from(a)),
                b_addr.into(),
                rx,
                &client_id,
                &server_fp,
                true,
            )
        })
        .await
        .unwrap()
        .unwrap();
        reader.abort();
        let (server_km, group) = server.join().unwrap();
        // OST's preferences: AEAD_AES_256_GCM over P-384 ECDHE.
        assert_eq!(group, "secp384r1");
        let MediaKeys::Aead(local, remote) = keys else {
            panic!("expected AEAD_AES_256_GCM, got {keys:?}");
        };
        let (server_local, server_remote) = split_aead_keys(&server_km, false);
        assert_eq!(local.master_key, server_remote.master_key);
        assert_eq!(remote.master_key, server_local.master_key);
        assert_eq!(local.master_salt, server_remote.master_salt);
        assert_eq!(remote.master_salt, server_local.master_salt);
        // Both ends' streams talk to each other.
        let mut ours = MediaKeys::Aead(local, remote).streams().unwrap();
        let mut theirs = MediaKeys::Aead(server_local, server_remote)
            .streams()
            .unwrap();
        let rtp = [
            0x80, 0x6f, 0, 1, 0, 0, 0, 1, 0xca, 0xfe, 0xba, 0xbe, 1, 2, 3, 4,
        ];
        assert_eq!(theirs.unprotect(&ours.protect(&rtp).unwrap()).unwrap(), rtp);
    }

    #[tokio::test]
    async fn dtls_server_role_against_an_openssl_client() {
        let a = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
        let b = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let (a_addr, b_addr) = (a.local_addr().unwrap(), b.local_addr().unwrap());
        let client_id = DtlsIdentity::generate().unwrap();
        let client_fp = client_id.fingerprint.clone();
        let client = std::thread::spawn(move || {
            b.connect(a_addr).unwrap();
            b.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            struct Io(std::net::UdpSocket);
            impl std::io::Read for Io {
                fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                    self.0.recv(buf)
                }
            }
            impl std::io::Write for Io {
                fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                    self.0.send(buf)
                }
                fn flush(&mut self) -> std::io::Result<()> {
                    Ok(())
                }
            }
            let mut ctx = SslContext::builder(SslMethod::dtls()).unwrap();
            ctx.set_certificate(&client_id.cert).unwrap();
            ctx.set_private_key(&client_id.key).unwrap();
            ctx.set_tlsext_use_srtp(SRTP_PROFILE).unwrap();
            ctx.set_verify(SslVerifyMode::NONE);
            let ssl = openssl::ssl::Ssl::new(&ctx.build()).unwrap();
            let s = ssl
                .connect(Io(b))
                .unwrap_or_else(|_| panic!("client DTLS handshake failed"));
            let mut km = [0u8; SRTP_KEYING_LEN];
            s.ssl()
                .export_keying_material(&mut km, "EXTRACTOR-dtls_srtp", None)
                .unwrap();
            km
        });
        let (tx, rx) = std::sync::mpsc::channel();
        let reader = {
            let a = a.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 2048];
                while let Ok((n, _)) = a.recv_from(&mut buf).await {
                    if tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            })
        };
        let server_id = DtlsIdentity::generate().unwrap();
        let (keys, _session) = tokio::task::spawn_blocking(move || {
            dtls_handshake(
                Arc::new(MediaSocket::from(a)),
                b_addr.into(),
                rx,
                &server_id,
                &client_fp,
                false,
            )
        })
        .await
        .unwrap()
        .unwrap();
        // A peer offering only AES-128-CM-HMAC-SHA1-80 still gets it.
        let MediaKeys::Cm(local, remote) = keys else {
            panic!("expected AES-128-CM, got {keys:?}");
        };
        reader.abort();
        let client_km = client.join().unwrap();
        let (client_local, client_remote) = split_srtp_keys(&client_km, true);
        assert_eq!(local.master_key, client_remote.master_key);
        assert_eq!(remote.master_key, client_local.master_key);
    }

    /// 1:1 calls use transport-wide congestion control too: without our
    /// feedback a Teams client keeps sending its camera at its starting
    /// estimate (360p, 8 fps, 200 kbit/s). An answer has it only when the
    /// offer did, with the offer's id.
    #[test]
    fn one_to_one_calls_offer_and_answer_transport_wide_feedback() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let mut local = rt.block_on(LocalAudio::prepare()).unwrap();
        let ext = |sdp: &str| super::super::twcc::offered_extension_id(sdp);
        let ours = local.offer_sdp_with_video();
        assert_eq!(ext(&ours), Some(super::super::twcc::EXTENSION_ID));
        assert!(ours.contains("a=rtcp-fb:* transport-cc\r\n"));
        let offer = "v=0\r\na=group:BUNDLE 0 1\r\n\
            m=audio 9 RTP/SAVP 0\r\na=ice-ufrag:u\r\na=ice-pwd:pppppppppppppppppppppp\r\n\
            a=fingerprint:sha-256 AA:BB\r\na=setup:actpass\r\na=mid:0\r\na=sendrecv\r\n\
            a=rtpmap:0 PCMU/8000\r\na=label:main-audio\r\n\
            m=video 9 RTP/SAVP 108\r\na=mid:1\r\na=sendrecv\r\na=rtpmap:108 H264/90000\r\n\
            a=fmtp:108 packetization-mode=1;profile-level-id=42e01f\r\na=label:main-video\r\n";
        // Offered without it: answered without it, and the call runs none.
        let plain = WebRtcOffer::parse(offer).unwrap();
        local.take_offered_twcc(&plain);
        assert!(!local.twcc);
        let a = local.answer_sdp_with(&plain, true);
        assert_eq!(ext(&a), None);
        assert!(!a.contains("transport-cc"));
        // Offered with id 7: answered with 7.
        let with = offer.replace(
            "a=label:main-video\r\n",
            &format!(
                "a=label:main-video\r\na=extmap:7 {}\r\na=rtcp-fb:* transport-cc\r\n",
                super::super::twcc::EXTENSION_URI
            ),
        );
        let o = WebRtcOffer::parse(&with).unwrap();
        assert_eq!(o.twcc_id, Some(7));
        local.take_offered_twcc(&o);
        assert!(local.twcc);
        let a = local.answer_sdp_with(&o, true);
        assert_eq!(ext(&a), Some(7));
        assert!(a.contains("a=rtcp-fb:* transport-cc\r\n"));
        // Without take_offered_twcc an offer lacking it still gets none.
        local.twcc = true;
        assert_eq!(ext(&local.answer_sdp_with(&plain, true)), None);
        // Our offer answered without it: the call runs none; with it, it
        // does; a meeting keeps it either way.
        local.take_answered_twcc(&plain);
        assert!(!local.twcc);
        local.take_answered_twcc(&o);
        assert!(local.twcc);
        local.meeting = true;
        local.take_answered_twcc(&plain);
        assert!(local.twcc);
    }

    #[test]
    fn teams_web_video_offers_are_answered_bundled() {
        // The shape of Teams web's video call offer (trimmed, made up keys).
        let offer = "v=0\r\na=group:BUNDLE 0 1 2\r\n\
            m=audio 9 RTP/SAVP 111 0\r\na=ice-ufrag:u\r\na=ice-pwd:pppppppppppppppppppppp\r\n\
            a=fingerprint:sha-256 AA:BB\r\na=setup:actpass\r\na=mid:0\r\na=sendrecv\r\n\
            a=rtpmap:111 opus/48000/2\r\na=rtpmap:0 PCMU/8000\r\na=label:main-audio\r\n\
            m=video 9 RTP/SAVP 102 104 108 103\r\na=mid:1\r\na=sendrecv\r\n\
            a=rtpmap:102 H264/90000\r\na=rtpmap:104 H264/90000\r\na=rtpmap:108 H264/90000\r\na=rtpmap:103 rtx/90000\r\n\
            a=fmtp:102 level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42001f\r\n\
            a=fmtp:104 level-asymmetry-allowed=1;packetization-mode=0;profile-level-id=42001f\r\n\
            a=fmtp:108 level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42e01f\r\n\
            a=ssrc-group:FID 3236 2038\r\na=ssrc:3236 cname:x\r\na=label:main-video\r\n\
            m=video 9 RTP/SAVP 102\r\na=mid:2\r\na=sendrecv\r\na=rtpmap:102 H264/90000\r\n\
            a=fmtp:102 packetization-mode=1;profile-level-id=42001f\r\na=label:applicationsharing-video\r\n";
        let o = WebRtcOffer::parse(offer).unwrap();
        let v = o.video.clone().unwrap();
        assert_eq!(
            v,
            OfferedVideo {
                mid: "1".into(),
                payload_type: 108,
                profile: "42e01f".into(),
                fmtp: "level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42e01f"
                    .into(),
                ssrc: Some(3236),
                sends: true,
                receives: true,
                rtx: None
            }
        );
        // A recvonly offer is answered sendonly; an inactive one is no video.
        let recv_only = offer.replacen("a=mid:1\r\na=sendrecv", "a=mid:1\r\na=recvonly", 1);
        let ro = WebRtcOffer::parse(&recv_only).unwrap();
        assert_eq!(ro.video.as_ref().unwrap().answer_direction(), "sendonly");
        let inactive = offer.replacen("a=mid:1\r\na=sendrecv", "a=mid:1\r\na=inactive", 1);
        assert!(WebRtcOffer::parse(&inactive).unwrap().video.is_none());
        let rt = tokio::runtime::Runtime::new().unwrap();
        let local = rt.block_on(LocalAudio::prepare()).unwrap();
        // The sharing line is parsed with its own payload type.
        let sh = o.sharing.clone().unwrap();
        assert_eq!((sh.mid.as_str(), sh.payload_type), ("2", 102));
        let a = local.answer_sdp_with(&o, true);
        // Without the video feature there's no H.264, so the sharing line is
        // turned down; the rest of this test is about taking it.
        if !cfg!(feature = "video") {
            assert!(
                a.contains("a=group:BUNDLE 0 1\r\n") && a.contains("m=video 0 RTP/SAVP 102"),
                "{a}"
            );
            return;
        }
        assert!(a.contains("a=group:BUNDLE 0 1 2\r\n"), "{a}");
        assert!(a.contains("m=video ") && a.contains("a=rtpmap:108 H264/90000"));
        // Screen sharing is accepted (bundled, mirrored, labelled), so a
        // re-offer can turn it on; an inactive offer is answered inactive.
        assert!(
            a.contains("a=mid:2\r\na=sendrecv") && a.contains("a=label:applicationsharing-video")
        );
        assert!(a.contains("a=rtpmap:102 H264/90000"));
        // Each line echoes the offer's profile for its payload type.
        assert!(a.contains(
            "a=fmtp:102 level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42001f"
        ));
        // No msid: Teams names each stream after its line's label.
        assert!(
            !a.contains("msid:ost ost-") && a.matches("a=x-ssrc-range:").count() == 3,
            "{a}"
        );
        let share_off = offer.replacen("a=mid:2\r\na=sendrecv", "a=mid:2\r\na=inactive", 1);
        assert!(offer_shares(offer) && !offer_shares(&share_off));
        let so = local.answer_sdp_with(&WebRtcOffer::parse(&share_off).unwrap(), true);
        assert!(
            so.contains("a=mid:2\r\na=inactive") && !so.contains("m=video 0 "),
            "{so}"
        );
        // An audio-only answer still takes the screen share.
        let audio_only = local.answer_sdp(&o);
        assert!(!audio_only.contains("a=rtpmap:108"));
        assert!(
            audio_only.contains("a=group:BUNDLE 0 2\r\n")
                && audio_only.contains("a=label:applicationsharing-video"),
            "{audio_only}"
        );
    }

    #[test]
    fn reoffers_are_mirrored_and_holds_seen() {
        let ours = "v=0\r\no=- 77 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\na=group:BUNDLE 0 1\r\nm=audio 5000 RTP/SAVP 0\r\na=setup:active\r\na=mid:0\r\na=sendrecv\r\nm=video 5000 RTP/SAVP 107\r\na=mid:1\r\na=sendonly\r\nm=video 0 RTP/SAVP 0\r\na=mid:2\r\na=inactive\r\n";
        let hold = "v=0\r\nm=audio 1 RTP/SAVP 0\r\na=setup:actpass\r\na=mid:0\r\na=sendonly\r\nm=video 1 RTP/SAVP 107\r\na=mid:1\r\na=inactive\r\nm=video 1 RTP/SAVP 107\r\na=mid:2\r\na=sendrecv\r\n";
        assert!(offer_holds(hold));
        let a = reanswer(ours, hold, 3, "active");
        assert!(a.contains("o=- 77 3 IN IP4"));
        assert!(a.contains("a=setup:active\r\na=mid:0\r\na=recvonly"), "{a}");
        assert!(a.contains("a=mid:1\r\na=inactive"));
        // A section we rejected stays rejected.
        assert!(a.contains("m=video 0 RTP/SAVP 107\r\nc=IN IP4 0.0.0.0\r\na=mid:2\r\na=inactive"));
        assert!(a.contains("a=group:BUNDLE 0 1\r\n"));
        let resume = hold
            .replace("a=sendonly", "a=sendrecv")
            .replace("a=mid:1\r\na=inactive", "a=mid:1\r\na=sendrecv");
        assert!(!offer_holds(&resume));
        let b = reanswer(ours, &resume, 4, "active");
        assert!(b.contains("a=mid:0\r\na=sendrecv") && b.contains("a=mid:1\r\na=sendrecv"));
    }

    #[test]
    fn a_receive_slot_can_offer_x_h264uc_first() {
        let line = "m=video 9 RTP/SAVP 107\r\nc=IN IP4 1.2.3.4\r\na=mid:5\r\na=recvonly\r\n\
                    a=rtpmap:107 H264/90000\r\na=fmtp:107 packetization-mode=1\r\n";
        let s = with_native_codec(line, 107);
        assert!(s.starts_with("m=video 9 RTP/SAVP 122 107\r\n"), "{s}");
        assert!(s.contains(
            "a=rtpmap:122 X-H264UC/90000\r\na=fmtp:122 packetization-mode=1;mst-mode=NI-TC\r\n\
             a=rtcp-fb:122 nack pli\r\na=rtpmap:107 H264/90000\r\n"
        ));
        assert!(s.lines().all(|l| l.len() > 2 && &l[1..2] == "="), "{s}");
    }

    #[test]
    fn the_camera_line_sends_only_with_the_camera_on() {
        let offer = "v=0\r\na=group:BUNDLE 0 1\r\n\
            m=audio 9 RTP/SAVP 0\r\na=ice-ufrag:u\r\na=ice-pwd:pppppppppppppppppppppp\r\n\
            a=fingerprint:sha-256 AA:BB\r\na=setup:actpass\r\na=mid:0\r\na=sendrecv\r\na=rtpmap:0 PCMU/8000\r\n\
            m=video 9 RTP/SAVP 108\r\na=mid:1\r\na=sendrecv\r\na=rtpmap:108 H264/90000\r\n\
            a=fmtp:108 packetization-mode=1;profile-level-id=42e01f\r\na=label:main-video\r\n";
        let o = WebRtcOffer::parse(offer).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let mut local = rt.block_on(LocalAudio::prepare()).unwrap();
        // Camera off: we take theirs only (Teams then shows our picture).
        assert!(
            local
                .answer_sdp_with(&o, true)
                .contains("a=mid:1\r\na=recvonly")
        );
        let quiet =
            WebRtcOffer::parse(&offer.replace("a=mid:1\r\na=sendrecv", "a=mid:1\r\na=recvonly"))
                .unwrap();
        assert!(
            local
                .answer_sdp_with(&quiet, true)
                .contains("a=mid:1\r\na=inactive")
        );
        assert!(
            local
                .offer_sdp_with_video()
                .contains("a=mid:1\r\na=recvonly")
        );
        // Camera on: mirrored, and offered sending.
        local.camera_on = true;
        assert!(
            local
                .answer_sdp_with(&o, true)
                .contains("a=mid:1\r\na=sendrecv")
        );
        assert!(
            local
                .answer_sdp_with(&quiet, true)
                .contains("a=mid:1\r\na=sendonly")
        );
        assert!(
            local
                .offer_sdp_with_video()
                .contains("a=mid:1\r\na=sendrecv")
        );
        // A camera re-offer changes only the camera line.
        let ours = local.offer_sdp_with_video();
        let off = media_offer(&ours, &ours, &[("1", "recvonly")], 3);
        assert!(off.contains("a=mid:1\r\na=recvonly") && off.contains("a=mid:2\r\na=inactive"));
    }

    /// Spatial audio turned on mid-meeting re-offers the audio line with
    /// x-much2 first; turned off, without it; the rest stays as it was.
    #[test]
    fn a_reoffer_asks_for_or_gives_up_per_speaker_audio() {
        let sdp = "v=0\r\nm=audio 9 RTP/SAVP 111 0\r\na=mid:0\r\na=rtpmap:111 opus/48000/2\r\na=rtpmap:0 PCMU/8000\r\nm=video 9 RTP/SAVP 107\r\na=rtpmap:107 H264/90000\r\n";
        let on = with_unmixed(sdp, true);
        assert!(on.contains("m=audio 9 RTP/SAVP 113 111 0\r\n"));
        assert!(on.contains("a=rtpmap:113 x-much2/48000/2\r\na=rtpmap:111 opus/48000/2"));
        assert!(on.contains("m=video 9 RTP/SAVP 107\r\n"));
        assert_eq!(with_unmixed(&on, true), on);
        assert_eq!(with_unmixed(&on, false), sdp);
        assert_eq!(Reoffer::Unmixed(true).apply((true, false)), (true, false));
    }

    #[test]
    fn reoffer_changes_combine() {
        assert_eq!(Reoffer::Camera(true).apply((false, true)), (true, true));
        assert_eq!(Reoffer::Share(false).apply((true, true)), (true, false));
    }

    #[test]
    fn our_video_offers_carry_an_idle_sharing_line() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let local = rt.block_on(LocalAudio::prepare()).unwrap();
        let o = local.offer_sdp_with_video();
        assert!(o.contains("a=group:BUNDLE 0 1 2 3\r\n"), "{o}");
        assert!(
            o.contains("a=mid:2\r\na=inactive") && o.contains("a=label:applicationsharing-video")
        );
        // And the data line give / take control runs on (TASK-0524).
        let data = offered_data_line(&o);
        assert_eq!(data, Some(("3".to_string(), true)));
        assert!(o.contains("a=rtpmap:102 H264/90000") && o.contains("a=rtpmap:107 H264/90000"));
        assert!(!o.contains("msid:ost ost-"));
        // An answer that keeps it lets us share later.
        let answer = o.replace("a=setup:actpass", "a=setup:passive");
        let parsed = WebRtcOffer::parse(&answer).unwrap();
        assert_eq!(
            parsed
                .sharing
                .as_ref()
                .map(|v| (v.mid.as_str(), v.payload_type)),
            Some(("2", 102))
        );
        assert_eq!(parsed.video.as_ref().map(|v| v.payload_type), Some(107));
    }

    #[test]
    fn reoffers_change_only_the_lines_asked() {
        let ours = "v=0\r\no=- 7 3 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\na=group:BUNDLE 0 2\r\n\
            m=audio 4000 RTP/SAVP 0\r\na=setup:active\r\na=mid:0\r\na=sendrecv\r\n\
            m=video 0 RTP/SAVP 102\r\nc=IN IP4 0.0.0.0\r\na=mid:1\r\na=inactive\r\n\
            m=video 4000 RTP/SAVP 102\r\na=setup:active\r\na=mid:2\r\na=inactive\r\na=label:applicationsharing-video\r\n";
        let on = media_offer(ours, ours, &[("2", "sendonly")], 4);
        assert!(on.contains("o=- 7 4 IN IP4"), "{on}");
        assert!(on.contains("a=mid:2\r\na=sendonly"));
        assert!(on.contains("a=mid:0\r\na=sendrecv") && on.contains("a=mid:1\r\na=inactive"));
        assert!(on.contains("a=setup:actpass") && !on.contains("a=setup:active"));
        assert_eq!(on.matches("\nm=").count(), 3);
        let off = media_offer(&on, ours, &[("2", "recvonly")], 5);
        assert!(off.contains("a=mid:2\r\na=recvonly") && off.contains("o=- 7 5 "));
        // The answer has to take it: receiving, not rejected.
        let takes = on.replace("a=sendonly", "a=recvonly");
        assert!(answer_receives(&takes, "2"));
        assert!(!answer_receives(
            &takes.replace("a=recvonly", "a=inactive"),
            "2"
        ));
        assert!(!answer_receives(
            &takes.replace("m=video 4000", "m=video 0"),
            "2"
        ));
        assert!(!answer_receives(&takes, "9"));
        // A sharing line an answer turned down comes back from the base.
        let turned_down = ours.replace(
            "m=video 4000 RTP/SAVP 102\r\na=setup:active\r\na=mid:2\r\na=inactive\r\na=label:applicationsharing-video\r\n",
            "m=video 0 RTP/SAVP 34\r\na=inactive\r\n",
        ).replace("a=group:BUNDLE 0 2", "a=group:BUNDLE 0");
        assert!(turned_down.contains("m=video 0 RTP/SAVP 34"));
        let back = media_offer(&turned_down, ours, &[("2", "sendonly")], 6);
        assert!(
            back.contains("m=video 4000 RTP/SAVP 102") && back.contains("a=mid:2\r\na=sendonly"),
            "{back}"
        );
        assert!(back.contains("a=group:BUNDLE 0 2\r\n") && !back.contains("RTP/SAVP 34"));
        assert_eq!(back.matches("\nm=").count(), 3);
    }

    #[test]
    fn stopping_our_added_share_keeps_the_data_line_before_it() {
        // Live (Teams 26334, build 2): our description had the added
        // sharing line third (the data line taken earlier wasn't in it),
        // the call has it fourth after the data line. Stopping the share
        // replaced the data line with a second copy of ours.
        let base = "v=0\r\na=group:BUNDLE audio_0 video_1 ost_share\r\nm=audio 5 RTP/SAVP 102\r\na=mid:audio_0\r\nm=video 5 RTP/SAVP 107\r\na=mid:video_1\r\nm=video 5 RTP/SAVP 102\r\na=mid:ost_share\r\na=sendonly\r\n";
        let current = "v=0\r\na=group:BUNDLE audio_0 video_1 data_2 ost_share\r\nm=audio 5 RTP/SAVP 102\r\na=mid:audio_0\r\nm=video 5 RTP/SAVP 107\r\na=mid:video_1\r\nm=x-data 5 RTP/SAVP 127 126\r\na=mid:data_2\r\na=sendrecv\r\nm=video 5 RTP/SAVP 102\r\na=mid:ost_share\r\na=sendonly\r\n";
        let offer = media_offer(current, base, &[("ost_share", "inactive")], 9);
        let mids: Vec<Option<String>> = sections(&offer).into_iter().map(|(m, _)| m).collect();
        assert_eq!(
            mids,
            [
                Some("audio_0"),
                Some("video_1"),
                Some("data_2"),
                Some("ost_share")
            ]
            .map(|m| m.map(str::to_string))
            .to_vec(),
            "{offer}"
        );
        assert!(offer.contains("a=mid:data_2\r\na=sendrecv"), "{offer}");
        assert!(offer.contains("a=mid:ost_share\r\na=inactive"), "{offer}");
    }

    #[test]
    fn our_share_reoffer_restores_a_line_teams_dropped_in_its_own_place() {
        // Live (Teams 26334, TASK-0523): audio, video, data, then the
        // sharing line Teams added and dropped again (port 0, no mid).
        let base = "v=0\r\na=group:BUNDLE audio_0 video_1 data_2 appsharing_3\r\nm=audio 5 RTP/SAVP 102\r\na=mid:audio_0\r\nm=video 5 RTP/SAVP 107\r\na=mid:video_1\r\nm=x-data 5 RTP/SAVP 127 126\r\na=mid:data_2\r\nm=video 5 RTP/SAVP 107\r\na=mid:appsharing_3\r\na=recvonly\r\na=label:applicationsharing-video\r\n";
        let current = "v=0\r\na=group:BUNDLE audio_0 video_1 data_2\r\nm=audio 5 RTP/SAVP 102\r\na=mid:audio_0\r\nm=video 5 RTP/SAVP 107\r\na=mid:video_1\r\nm=x-data 5 RTP/SAVP 127 126\r\na=mid:data_2\r\nm=video 0 RTP/SAVP 107\r\na=inactive\r\n";
        let offer = media_offer(current, base, &[("appsharing_3", "sendonly")], 9);
        let mids: Vec<Option<String>> = sections(&offer).into_iter().map(|(m, _)| m).collect();
        assert_eq!(
            mids,
            [
                Some("audio_0"),
                Some("video_1"),
                Some("data_2"),
                Some("appsharing_3")
            ]
            .map(|m| m.map(str::to_string))
            .to_vec(),
            "{offer}"
        );
        assert!(offer.contains("a=group:BUNDLE audio_0 video_1 data_2 appsharing_3\r\n"));
        assert!(
            offer.contains("a=mid:appsharing_3\r\na=sendonly"),
            "{offer}"
        );
    }

    #[test]
    fn a_sharing_line_teams_adds_is_answered_with_ours_moved_to_it() {
        // Our sharing line, ready to add (TASK-0523).
        let ours = "m=video 9 RTP/SAVP 102\r\nc=IN IP4 1.2.3.4\r\na=setup:actpass\r\na=mid:ost_share\r\na=inactive\r\na=rtcp-mux\r\na=rtpmap:102 H264/90000\r\na=fmtp:102 level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42e01f\r\na=rtcp-fb:102 nack pli\r\na=label:applicationsharing-video\r\na=x-ssrc-range:7-7\r\n";
        let moved = retarget_video_section(
            ours,
            102,
            107,
            "42C02A",
            "appsharing_3",
            "recvonly",
            "active",
            None,
        );
        assert!(moved.starts_with("m=video 9 RTP/SAVP 107\r\n"), "{moved}");
        for l in [
            "a=mid:appsharing_3",
            "a=recvonly",
            "a=setup:active",
            "a=rtpmap:107 H264/90000",
            "a=fmtp:107 level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42C02A",
            "a=rtcp-fb:107 nack pli",
            "a=x-ssrc-range:7-7",
        ] {
            assert!(moved.lines().any(|x| x == l), "{l} in {moved}");
        }
        assert!(!moved.contains("102"));
        // Our answer turned it down (reanswer); it takes ours instead.
        let answer = "v=0\r\na=group:BUNDLE audio_0 video_1\r\nm=audio 9 RTP/SAVP 0\r\na=mid:audio_0\r\nm=video 9 RTP/SAVP 107\r\na=mid:video_1\r\nm=video 0 RTP/SAVP 119\r\nc=IN IP4 0.0.0.0\r\na=mid:appsharing_3\r\na=inactive\r\n";
        let taken = with_answered_line(answer, "appsharing_3", &moved);
        assert!(
            taken.contains("a=group:BUNDLE audio_0 video_1 appsharing_3\r\n"),
            "{taken}"
        );
        assert!(!taken.contains("m=video 0 "));
        // Added to our own description, bundled, once.
        let added = with_added_line(answer, "ost_share", ours);
        assert!(added.contains("a=group:BUNDLE audio_0 video_1 ost_share\r\n"));
        assert_eq!(with_added_line(&added, "ost_share", ours), added);
    }

    #[cfg(feature = "video")]
    #[test]
    fn a_second_share_on_the_taken_line_brings_its_new_ssrc_range() {
        // Live (Teams 26304): the second share re-offers appsharing_3 with
        // the next SSRC range, the camera's payload type unchanged.
        let reoffer = "v=0\r\na=group:BUNDLE audio_0 video_1 data_2 appsharing_3\r\nm=audio 5 RTP/SAVP 102\r\na=x-ssrc-range:20725-20725\r\na=mid:audio_0\r\nm=video 5 RTP/SAVP 107\r\na=x-ssrc-range:20726-20825\r\na=mid:video_1\r\nm=x-data 5 RTP/SAVP 127 126\r\na=x-ssrc-range:20826-20925\r\na=mid:data_2\r\nm=video 6 RTP/SAVP 107\r\na=x-ssrc-range:21026-21125\r\na=label:applicationsharing-video\r\na=mid:appsharing_3\r\na=sendonly\r\n";
        let line = section_with_mid(reoffer, "appsharing_3").unwrap();
        assert_eq!(section_ssrc_range(line), Some((21026, 21125)));
        // Before it's negotiated the line takes no SSRC: Opus is 102 too,
        // the camera 107 (Codex on #232: it took every audio packet).
        let none = std::sync::atomic::AtomicU64::new(pack_range(NO_SSRCS));
        for ssrc in [0, 1, 20725, u32::MAX] {
            assert!(!in_range(&none, ssrc));
        }
        let theirs = std::sync::atomic::AtomicU64::new(pack_range((21026, 21125)));
        assert!(in_range(&theirs, 21026) && in_range(&theirs, 21125) && !in_range(&theirs, 20725));
        assert_eq!(
            section_ssrc_range(section_with_mid(reoffer, "video_1").unwrap()),
            Some((20726, 20825))
        );
    }

    #[test]
    fn reanswers_follow_a_media_processors_new_m_lines() {
        // A meeting we joined with an audio offer; the MP re-offers audio
        // plus a data channel (as when someone else joins).
        let ours = "v=0\r\no=- 5 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\na=group:BUNDLE 0\r\nm=audio 43044 RTP/SAVP 0 101\r\na=setup:actpass\r\na=mid:0\r\na=sendrecv\r\n";
        let reoffer = "v=0\r\no=- 239465 1 IN IP4 127.0.0.1\r\na=group:BUNDLE 0 4\r\nm=audio 3478 RTP/SAVP 96 0 101\r\na=setup:passive\r\na=mid:0\r\nm=x-data 3480 RTP/SAVP 127 126\r\na=setup:passive\r\na=mid:4\r\n";
        let a = reanswer(ours, reoffer, 3, "active");
        assert_eq!(
            a.matches("\nm=").count(),
            2,
            "one answer m-line per offered one: {a}"
        );
        assert!(a.contains("a=setup:active") && !a.contains("actpass"));
        assert!(a.contains("m=x-data 0 RTP/SAVP 127\r\nc=IN IP4 0.0.0.0\r\na=mid:4\r\na=inactive"));
        assert!(a.contains("a=group:BUNDLE 0\r\n") && !a.contains("BUNDLE 0 4"));
    }

    /// Teams desktop's re-offer in a 1:1 call asks for its data line
    /// (TASK-0503): we answer it with ours on the call's transport, bundled
    /// as offered, SCTP, our DTLS role and our data source as its SSRC.
    #[test]
    fn a_one_to_one_reoffers_data_line_is_answered_with_ours() {
        let ours = "v=0\r\no=- 5 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\na=group:BUNDLE 1 2\r\n\
m=audio 43044 RTP/SAVP 111 101\r\nc=IN IP4 10.10.11.110\r\n\
a=candidate:1 1 UDP 2130706431 10.10.11.110 43044 typ host\r\n\
a=ice-ufrag:OSTu\r\na=ice-pwd:OSTpwd\r\na=fingerprint:sha-256 AB:CD\r\n\
a=setup:active\r\na=mid:1\r\na=sendrecv\r\na=rtcp-mux\r\na=label:main-audio\r\n\
m=video 43044 RTP/SAVP 102\r\na=setup:active\r\na=mid:2\r\na=recvonly\r\n";
        let reoffer = "v=0\r\no=- 1 3 IN IP4 127.0.0.1\r\na=group:BUNDLE 1 2 3\r\n\
m=audio 3480 RTP/SAVP 111 0 101\r\na=mid:1\r\na=label:main-audio\r\n\
m=video 3480 RTP/SAVP 102\r\na=mid:2\r\na=label:applicationsharing-video\r\na=sendonly\r\n\
m=x-data 3481 RTP/SAVP 127 126\r\na=mid:3\r\na=label:data\r\na=x-data-protocol: rtp sctp\r\n";
        assert_eq!(offered_data_line(reoffer), Some(("3".into(), true)));
        let rejected = reanswer(ours, reoffer, 3, "active");
        assert!(rejected.contains("m=x-data 0 "));
        let section = p2p_data_section(ours, "3", "active", 77).unwrap();
        let a = with_data_line(&rejected, "3", &section);
        assert_eq!(a.matches("\nm=").count(), 3, "{a}");
        assert!(a.contains("a=group:BUNDLE 1 2 3\r\n"), "{a}");
        for line in [
            "m=x-data 43044 RTP/SAVP 127 126\r\n",
            "c=IN IP4 10.10.11.110\r\n",
            "a=x-data-protocol:sctp\r\n",
            "a=x-ssrc-range:77-77\r\n",
            "a=ice-ufrag:OSTu\r\n",
            "a=fingerprint:sha-256 AB:CD\r\n",
            "a=setup:active\r\na=mid:3\r\na=sendrecv\r\n",
            "a=label:data\r\n",
            "a=sctp-port:5000\r\n",
        ] {
            assert!(a.contains(line), "{line:?} in {a}");
        }
        assert!(!a.contains("m=x-data 0 "));
        // Bundled: one transport, no candidates of its own.
        assert_eq!(a.matches("a=candidate:").count(), 1);

        // Outside BUNDLE (as two Teams desktops run it) it's noticed.
        let unbundled = reoffer.replace("BUNDLE 1 2 3", "BUNDLE 1 2");
        assert_eq!(offered_data_line(&unbundled), Some(("3".into(), false)));

        // Their data source: their data line's first SSRC (live: Teams
        // desktop's `a=x-ssrc-range:60926-61025`).
        let theirs = reoffer.replace(
            "a=label:data\r\n",
            "a=label:data\r\na=x-ssrc-range:60926-61025\r\n",
        );
        assert_eq!(peer_data_source(&theirs), Some(60926));
        assert_eq!(peer_data_source(reoffer), None);
        assert_eq!(
            peer_data_source(&theirs.replace("x-data 3481", "x-data 0")),
            None
        );

        // Turned down or RTP only: nothing to take.
        assert_eq!(
            offered_data_line(&reoffer.replace("x-data 3481", "x-data 0")),
            None
        );
        assert_eq!(offered_data_line(&reoffer.replace("rtp sctp", "rtp")), None);
        assert_eq!(offered_data_line(ours), None);
    }

    #[test]
    fn reanswers_keep_a_meetings_receive_slots_receive_only() {
        // Invited into a meeting (TASK-0235): the mixer's mid-call re-offer
        // names no directions; the camera stays sendrecv and the receive
        // slots (range 1-1) stay recvonly, else their ranges overlap (410).
        let ours = "v=0\r\no=- 5 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\na=group:BUNDLE 2 5\r\n\
            m=video 4000 RTP/SAVP 107\r\na=setup:active\r\na=mid:2\r\na=sendrecv\r\na=x-ssrc-range:802367173-802367173\r\n\
            m=video 4000 RTP/SAVP 107\r\na=setup:active\r\na=mid:5\r\na=recvonly\r\na=x-ssrc-range:1-1\r\n";
        let reoffer = "v=0\r\no=- 9 1 IN IP4 127.0.0.1\r\na=group:BUNDLE 2 5\r\n\
            m=video 3478 RTP/SAVP 107\r\na=mid:2\r\na=x-ssrc-range:67004-67103\r\n\
            m=video 3478 RTP/SAVP 107\r\na=mid:5\r\na=x-ssrc-range:67104-67203\r\n";
        let a = reanswer(ours, reoffer, 3, "active");
        assert!(a.contains("a=mid:2\r\na=sendrecv"), "{a}");
        assert!(a.contains("a=mid:5\r\na=recvonly"), "{a}");
        // An inactive offer still turns a slot off.
        let off = reanswer(
            ours,
            &reoffer.replace("a=mid:5\r\n", "a=mid:5\r\na=inactive\r\n"),
            4,
            "active",
        );
        assert!(off.contains("a=mid:5\r\na=inactive"), "{off}");
    }

    #[test]
    fn dial_pad_tones_follow_rfc4733() {
        assert_eq!(dtmf_event('5'), Some(5));
        assert_eq!(dtmf_event('*'), Some(10));
        assert_eq!(dtmf_event('#'), Some(11));
        assert_eq!(dtmf_event('x'), None);
        let mut t = Tone {
            event: 1,
            start_ts: 0,
            sent: 0,
        };
        let mut packets = Vec::new();
        while let Some(p) = tone_packet(&t, rtp::TIMESTAMP_INCREMENT) {
            packets.push(p);
            t.sent += 1;
        }
        // 8 growing packets, the last marked end, then 2 more end packets.
        assert_eq!(packets.len(), 10);
        assert!(packets[0].0 && !packets[1].0, "marker only on the first");
        assert_eq!(packets[0].1, [1, 10, 0, 160]);
        assert_eq!(packets[6].1[1] & 0x80, 0);
        for p in &packets[7..] {
            assert_eq!(p.1, [1, 0x80 | 10, 0x05, 0x00], "end, 1280 samples");
        }
        let sdp = "m=audio 9 UDP/TLS/RTP/SAVPF 111 0 126\r\na=rtpmap:111 opus/48000/2\r\na=rtpmap:110 telephone-event/48000\r\na=rtpmap:126 telephone-event/8000\r\n";
        assert_eq!(dtmf_payload_type(sdp), Some(126));
    }

    /// Behind a NAT that maps our socket to another port, `c=` and `m=`
    /// name the server-reflexive candidate's address and port (Teams'
    /// media service failed calls with 301006 when the port was ours), and
    /// that candidate's base is the host address, not 0.0.0.0.
    #[test]
    fn offer_names_the_reflexive_port_behind_a_port_mapping_nat() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let local = rt.block_on(async {
            let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
            let candidate =
                |address: &str, port, candidate_type, raddr: Option<&str>| ice::IceCandidate {
                    foundation: "1".into(),
                    component: 1,
                    transport: ice::Transport::Udp,
                    priority: 2130706431,
                    address: address.into(),
                    port,
                    candidate_type,
                    raddr: raddr.map(str::to_string),
                    rport: raddr.map(|_| 5000),
                };
            LocalAudio {
                socket: Arc::new(socket),
                relay: None,
                relay_only: false,
                ufrag: "abcd".into(),
                pwd: "p".repeat(24),
                ssrc: 42,
                video_ssrc: 43,
                share_ssrc: 44,
                receive_video: false,
                camera_on: false,
                dtmf_pt: Some(PT_DTMF_DEFAULT),
                meeting: false,
                twcc_id: super::super::twcc::EXTENSION_ID,
                twcc: true,
                answered_pts: None,
                start_muted: false,
                start_held: false,
                start_no_audio: false,
                mute: None,
                candidates: vec![
                    candidate("192.0.2.1", 5000, ice::CandidateType::Host, None),
                    candidate(
                        "203.0.113.7",
                        43181,
                        ice::CandidateType::ServerReflexive,
                        Some("192.0.2.1"),
                    ),
                ],
                identity: DtlsIdentity::generate().unwrap(),
            }
        });
        for offer in [local.offer_sdp(), local.offer_sdp_with_video()] {
            assert!(offer.contains("c=IN IP4 203.0.113.7\r\n"), "{offer}");
            assert!(offer.contains("m=audio 43181 "), "{offer}");
            assert!(!offer.contains("m=audio 5000 "), "{offer}");
        }
    }

    #[test]
    fn offer_is_audio_only_actpass() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let local = rt.block_on(async {
            let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
            LocalAudio {
                socket: Arc::new(socket),
                relay: None,
                relay_only: false,
                ufrag: "abcd".into(),
                pwd: "p".repeat(24),
                ssrc: 42,
                video_ssrc: 43,
                share_ssrc: 44,
                receive_video: false,
                camera_on: false,
                dtmf_pt: Some(PT_DTMF_DEFAULT),
                meeting: false,
                twcc_id: super::super::twcc::EXTENSION_ID,
                twcc: true,
                answered_pts: None,
                start_muted: false,
                start_held: false,
                start_no_audio: false,
                mute: None,
                candidates: vec![ice::IceCandidate {
                    foundation: "1".into(),
                    component: 1,
                    transport: ice::Transport::Udp,
                    priority: 2130706431,
                    address: "192.0.2.1".into(),
                    port: 5000,
                    candidate_type: ice::CandidateType::Host,
                    raddr: None,
                    rport: None,
                }],
                identity: DtlsIdentity::generate().unwrap(),
            }
        });
        let offer = local.offer_sdp();
        assert!(offer.contains("a=setup:actpass"));
        // Every line is a valid "<type>=<value>" SDP line.
        assert!(
            offer.lines().all(|l| l.len() > 2 && &l[1..2] == "="),
            "{offer}"
        );
        assert!(offer.contains("a=group:BUNDLE 0"));
        assert_eq!(offer.matches("m=").count(), 1);
        let parsed = WebRtcOffer::parse(&offer).unwrap();
        assert_eq!(parsed.setup, "actpass");
        assert_eq!(parsed.ice_ufrag, "abcd");
    }

    /// A meeting processor's move after a lobby admission, shaped as it
    /// came live (2026-11-16): the lines of our first offer under its own
    /// mids (audio 1, camera 2, slots 5–13, sharing 3, data 4), Teams'
    /// RTP/AVP dialect, no setup or directions, H.265 first.
    pub(in crate::calling) fn processor_move_offer() -> String {
        let video = |mid: &str, label: &str, stream: u32, range: (u32, u32)| {
            format!(
                "m=video 3478 RTP/AVP 114 122 107 123 115 125 99\r\nc=IN IP4 52.113.222.85\r\n\
                 a=x-source-streamid:{stream}\r\na=ice-ufrag:sNTU\r\na=ice-pwd:vWhvWhvWhvWhvWhvWhvWhvWh\r\na=rtcp-mux\r\n\
                 a=label:{label}\r\na=mid:{mid}\r\na=rtpmap:114 H265v2/90000\r\n\
                 a=fmtp:114 profile-level-id=01C099;packetization-mode=1\r\na=rtpmap:122 x-h264uc/90000\r\n\
                 a=rtpmap:107 H264/90000\r\na=fmtp:107 max-br=208;packetization-mode=1;max-fs=240;profile-level-id=42C02A\r\n\
                 a=rtpmap:99 rtx/90000\r\na=fmtp:99 apt=107;rtx-time=3000\r\n\
                 a=fingerprint:sha-256 E9:12:AB\r\n\
                 a=extmap:3 http:\\\\skype.com\\experiments\\rtp-hdrext\\fast_bandwidth_feedback#version_3\r\n\
                 a=extmap:5 {}\r\na=x-ssrc-range:{}-{}\r\n",
                super::super::twcc::EXTENSION_URI,
                range.0,
                range.1
            )
        };
        let mut s = String::from(
            "v=0\r\no=- 149792 0 IN IP4 127.0.0.1\r\ns=session\r\nc=IN IP4 52.113.222.85\r\nt=0 0\r\n\
             a=group:BUNDLE 1 2 5 6 7 8 9 10 11 12 13 3 4\r\n\
             m=audio 3478 RTP/AVP 96 111 0 101\r\nc=IN IP4 52.113.222.85\r\na=x-source-streamid:414\r\n\
             a=ice-ufrag:Awo6\r\na=ice-pwd:hFWhFWhFWhFWhFWhFWhFWhFW\r\na=rtcp-mux\r\na=label:main-audio\r\na=mid:1\r\n\
             a=rtpmap:96 CN/48000\r\na=rtpmap:111 OPUS/48000/2\r\na=rtpmap:0 PCMU/8000\r\na=rtpmap:101 telephone-event/8000\r\n\
             a=fingerprint:sha-256 E9:12:AB\r\na=x-ssrc-range:23001-23001\r\n",
        );
        s.push_str(&video("2", "main-video", 415, (23002, 23101)));
        for (i, mid) in ["5", "6", "7", "8", "9", "10", "11", "12", "13"]
            .iter()
            .enumerate()
        {
            let lo = 23102 + 100 * i as u32;
            s.push_str(&video(mid, "main-video", 416 + i as u32, (lo, lo + 99)));
        }
        s.push_str(&video("3", "applicationsharing-video", 425, (43902, 44001)));
        s.push_str(
            "m=x-data 3480 RTP/AVP 127 126\r\nc=IN IP4 52.113.222.85\r\na=x-source-streamid:426\r\n\
             a=ice-ufrag:6Znk\r\na=ice-pwd:k6Qk6Qk6Qk6Qk6Qk6Qk6Qk6Q\r\na=rtcp-mux\r\na=label:data\r\na=mid:4\r\n\
             a=rtpmap:127 x-data/90000\r\na=rtpmap:126 rtx/90000\r\na=fingerprint:sha-256 E9:12:AB\r\n\
             a=x-ssrc-range:44902-45001\r\na=x-data-protocol:rtp sctp\r\n",
        );
        s
    }

    #[test]
    fn an_invitation_sharing_line_offered_send_only_is_answered_receive_only() {
        // A meeting someone presents in, inviting us (a cast to a room):
        // its processor only sends the screen.
        let offer = processor_move_offer().replace(
            "a=label:applicationsharing-video\r\n",
            "a=label:applicationsharing-video\r\na=sendonly\r\n",
        );
        let map = MidMap::for_meeting_offer(&offer).expect("a meeting offer");
        let canonical = map.to_ours(&offer);
        let share = section_with_mid(&canonical, super::super::meeting_media::SHARE_MID)
            .expect("the sharing line");
        assert_eq!(answer_to(section_direction(share)), "recvonly");
        assert_eq!(answer_to("sendrecv"), "sendrecv");
        assert_eq!(answer_to("recvonly"), "sendonly");
        assert_eq!(answer_to("inactive"), "inactive");
    }

    #[test]
    fn a_processor_move_maps_its_mids_to_ours() {
        let offer = processor_move_offer();
        let map = MidMap::for_meeting_offer(&offer).expect("a meeting offer");
        // Audio, our camera, the nine slots, sharing and data.
        assert_eq!(map.wire_mid("0"), "1");
        assert_eq!(map.wire_mid("1"), "2");
        assert_eq!(map.wire_mid("2"), "5");
        assert_eq!(map.wire_mid("10"), "13");
        assert_eq!(map.wire_mid("11"), "3");
        assert_eq!(map.wire_mid("12"), "4");
        let ours = map.to_ours(&offer);
        assert!(
            ours.contains("a=group:BUNDLE 0 1 2 3 4 5 6 7 8 9 10 11 12\r\n"),
            "{ours}"
        );
        assert_eq!(map.to_wire(&ours), offer, "the mapping goes both ways");
        // What the session reads from it with our mids.
        let parsed = WebRtcOffer::parse(&ours).unwrap();
        assert_eq!(parsed.data_stream, Some(426));
        assert_eq!(parsed.slots.len(), 9);
        assert_eq!(
            (parsed.slots[0].mid.as_str(), parsed.slots[0].stream_msid),
            ("2", 416)
        );
        assert_eq!(
            parsed
                .share_slot
                .as_ref()
                .map(|s| (s.mid.as_str(), s.stream_msid)),
            Some(("11", 425))
        );
        assert_eq!(parsed.camera_stream, Some(415));
        assert_eq!(super::super::twcc::offered_extension_id(&offer), Some(5));
        // An audio-only processor offer is no meeting move.
        let audio_only = &offer[..offer.find("m=video").unwrap()];
        assert!(MidMap::for_meeting_offer(audio_only).is_none());
        // A 1:1 call from Teams on the web offers audio, video, sharing and
        // data lines (live, 2026-12-09) but names no streams: a call, not a
        // processor's meeting, whose sharing line stays ours to share on.
        let web = "v=0\r\na=group:BUNDLE 0 1 2 3\r\n\
            m=audio 57405 RTP/SAVP 111\r\na=mid:0\r\na=sendrecv\r\na=label:main-audio\r\n\
            m=video 57405 RTP/SAVP 108\r\na=mid:1\r\na=sendrecv\r\na=label:main-video\r\n\
            m=video 57405 RTP/SAVP 108\r\na=mid:2\r\na=inactive\r\na=label:applicationsharing-video\r\n\
            m=x-data 57405 RTP/SAVP 127 126\r\na=mid:3\r\na=sendrecv\r\na=label:data\r\n";
        assert!(MidMap::for_meeting_offer(web).is_none());
    }

    #[test]
    fn a_processor_move_is_answered_as_a_meeting() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let local = rt.block_on(async {
            let mut l = LocalAudio::prepare().await.unwrap();
            l.meeting = true;
            l.twcc_id = 5;
            l
        });
        let offer = processor_move_offer();
        let map = MidMap::for_meeting_offer(&offer).unwrap();
        let canonical = map.to_ours(&offer);
        let parsed = WebRtcOffer::parse(&canonical).unwrap();
        let answer = map.to_wire(&local.answer_sdp_meeting(&canonical, &parsed));
        // Every offered line answered, in the offer's order and mids.
        assert!(
            answer.contains("a=group:BUNDLE 1 2 5 6 7 8 9 10 11 12 13 3 4\r\n"),
            "{answer}"
        );
        let sections: Vec<&str> = answer.split("\r\nm=").skip(1).collect();
        assert_eq!(sections.len(), 13);
        let mid_of = |s: &str| {
            s.lines()
                .find_map(|l| l.strip_prefix("a=mid:"))
                .unwrap_or_default()
                .to_string()
        };
        assert_eq!(
            sections.iter().map(|s| mid_of(s)).collect::<Vec<_>>(),
            [
                "1", "2", "5", "6", "7", "8", "9", "10", "11", "12", "13", "3", "4"
            ]
        );
        assert!(sections[0].starts_with("audio ") && sections[0].contains("a=label:main-audio"));
        // Our camera sendrecv, the slots receive only (range 1-1), sharing
        // sendrecv: H.264 at the processor's type, DTLS active.
        // The camera with the processor's RTX for it (TASK-0921) where OST
        // sends video; an audio-only build (no video feature: no RTX)
        // answers the camera with H.264 alone. The slots never take RTX
        // (we don't NACK).
        assert!(sections[1].starts_with("video "), "{}", sections[1]);
        if cfg!(feature = "video") {
            assert!(
                sections[1].contains(" RTP/SAVP 107 99\r\n")
                    && sections[1].contains("a=fmtp:99 apt=107\r\n"),
                "{}",
                sections[1]
            );
        } else {
            assert!(
                sections[1].contains(" RTP/SAVP 107\r\n") && !sections[1].contains("rtx/90000"),
                "{}",
                sections[1]
            );
        }
        assert!(!sections[2].contains("rtx/90000"), "{}", sections[2]);
        assert!(sections[1].contains("a=sendrecv") && sections[1].contains("a=label:main-video"));
        assert!(sections[2].contains("a=recvonly") && sections[2].contains("a=x-ssrc-range:1-1"));
        assert!(
            sections[11].contains("a=label:applicationsharing-video")
                && sections[11].contains("a=sendrecv")
        );
        assert!(sections[12].starts_with("x-data ") && sections[12].contains("a=sctp-port:5000"));
        assert!(
            sections
                .iter()
                .all(|s| s.contains("a=setup:active") && !s.contains("actpass"))
        );
        // Transport-wide sequence numbers under the processor's id.
        assert!(sections[1].contains(&format!("a=extmap:5 {}", super::super::twcc::EXTENSION_URI)));
        assert_eq!(answered_pt(&answer, "5"), Some(107));
        assert_eq!(answered_pt(&answer, "4"), Some(127));
        // A later plain re-offer from the processor is answered from it.
        let again = reanswer(
            &answer,
            &offer.replace("o=- 149792 0", "o=- 149792 1"),
            3,
            "active",
        );
        assert_eq!(again.matches("\r\nm=").count(), 13);
        assert!(again.contains("a=group:BUNDLE 1 2 5 6 7 8 9 10 11 12 13 3 4\r\n"));
    }

    #[test]
    fn meeting_offers_have_slots_and_a_data_line_as_teams() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let local = rt.block_on(async {
            let mut l = LocalAudio::prepare().await.unwrap();
            l.meeting = true;
            l
        });
        let o = local.offer_sdp_meeting();
        let slots: Vec<String> = super::super::meeting_media::slot_mids().collect();
        let n = slots.len();
        assert!(o.contains(&format!("a=group:BUNDLE 0 1 {} 11 12\r\n", slots.join(" "))));
        let sections: Vec<&str> = o.split("\r\nm=").skip(1).collect();
        assert_eq!(sections.len(), n + 4);
        // Our camera, the receive slots, sharing, data.
        assert!(sections[1].contains("a=mid:1") && sections[1].contains("a=label:main-video"));
        for (sec, mid) in sections[2..2 + n].iter().zip(&slots) {
            assert!(sec.contains(&format!("a=mid:{mid}\r\n")));
            assert!(sec.contains("a=recvonly") && sec.contains("a=label:main-video"));
            assert!(sec.contains("a=x-ssrc-range:1-1"));
            assert!(sec.contains("a=x-signaling-fb:* x-message app send:src recv:src,vc"));
        }
        assert!(sections[n + 2].contains("a=label:applicationsharing-video"));
        assert!(
            sections[n + 3].starts_with("x-data ")
                && sections[n + 3].contains("a=x-data-protocol:sctp")
        );
        // Every line carries the DTLS fingerprint the data channel uses.
        assert_eq!(o.matches("a=fingerprint:").count(), n + 4);
    }

    /// What the receive loop keeps per SSRC goes with the SSRC's SRTP
    /// stream: however many streams the peer starts, it never holds more
    /// SSRCs than the SRTP streams do, and an evicted stream that comes
    /// back starts clean (counted, no clock).
    #[test]
    fn per_ssrc_state_goes_with_its_srtp_stream() {
        use srtp::{MAX_STREAMS, SrtpKeyingMaterial, SrtpStreams};
        let key = |b: u8| SrtpKeyingMaterial {
            master_key: [b; 16],
            master_salt: [b ^ 0x5a; 14],
            tag: 1,
        };
        let (ours, theirs) = (key(1), key(2));
        let mut rx = SrtpStreams::new(&ours, &theirs).unwrap();
        // One sender per SSRC, as a media processor forwards many.
        let mut senders = std::collections::HashMap::<u32, SrtpStreams>::new();
        let mut send = |ssrc: u32, seq: u16| {
            senders
                .entry(ssrc)
                .or_insert_with(|| SrtpStreams::new(&theirs, &ours).unwrap())
                .protect(&rtp::encode(111, seq, 0, ssrc, &[0; 20]))
                .unwrap()
        };
        let health = super::super::call_health::Media::default();
        health.stream(super::super::call_health::Kind::AudioSend, 7);
        let mut per_ssrc = RecvStreams::default();
        // As the receive loop does with each packet that opens.
        let receive = |rx: &mut SrtpStreams, per_ssrc: &mut RecvStreams, sealed: &[u8]| {
            let plain = rx.unprotect(sealed).unwrap();
            per_ssrc.follow(rx.take_evicted(), &health);
            let pkt = rtp::decode(&plain).unwrap();
            per_ssrc.noted.insert((pkt.ssrc, pkt.payload_type));
            per_ssrc.noted.insert((pkt.ssrc, 96));
            let seen_before = per_ssrc.next_seq.contains_key(&pkt.ssrc);
            per_ssrc
                .next_seq
                .insert(pkt.ssrc, pkt.sequence_number.wrapping_add(1));
            health.stream(super::super::call_health::Kind::AudioRecv, pkt.ssrc);
            health.stream(super::super::call_health::Kind::VideoRecv, pkt.ssrc);
            seen_before
        };
        let n = 20 * MAX_STREAMS as u32;
        for ssrc in 1..=n {
            receive(&mut rx, &mut per_ssrc, &send(ssrc, 1));
            assert!(per_ssrc.ssrcs().len() <= MAX_STREAMS);
            assert!(per_ssrc.noted.len() <= 2 * MAX_STREAMS);
            // Two receiving kinds per live SSRC, and our own stream.
            assert!(health.stream_count() <= 2 * MAX_STREAMS + 1);
        }
        let live: std::collections::HashSet<u32> = (n - MAX_STREAMS as u32 + 1..=n).collect();
        assert_eq!(per_ssrc.ssrcs(), live);
        assert_eq!(health.stream_count(), 2 * MAX_STREAMS + 1);
        assert!(health.sending(7).is_some());
        // SSRC 1 was evicted long ago: back, it has no sequence number to
        // judge a gap or a late packet by.
        assert!(!receive(&mut rx, &mut per_ssrc, &send(1, 2)));
        assert!(per_ssrc.ssrcs().len() <= MAX_STREAMS);
        // A live one keeps its state.
        assert!(receive(&mut rx, &mut per_ssrc, &send(n, 2)));
    }
}

#[cfg(test)]
#[path = "webrtc_audio_tests.rs"]
pub(in crate::calling) mod session_tests;

#[cfg(all(test, feature = "video"))]
#[path = "webrtc_audio_share_line_tests.rs"]
mod share_line_tests;

#[cfg(all(test, feature = "video"))]
#[path = "webrtc_audio_our_share_tests.rs"]
mod our_share_tests;

#[cfg(all(test, feature = "video"))]
#[path = "webrtc_audio_rtx_tests.rs"]
mod rtx_tests;
