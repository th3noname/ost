// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! SRTP encryption/decryption (RFC 3711): AES-128-CM with HMAC-SHA1-80
//! (`AES_CM_128_HMAC_SHA1_80` in SDES `a=crypto` lines, and the DTLS-SRTP
//! profile `SRTP_AES128_CM_SHA1_80`), and AEAD_AES_256_GCM (RFC 7714, the
//! DTLS-SRTP profile `SRTP_AEAD_AES_256_GCM`), which Teams desktop and
//! Teams' media servers pick when it is offered (2026-12-03,
//! docs/security/cryptography.md).

use aes::cipher::{KeyIvInit, StreamCipher};
use anyhow::{Context, Result, bail};
use base64::Engine;
use hmac::{Hmac, KeyInit, Mac};
use openssl::symm::{Cipher, decrypt_aead, encrypt_aead};
use sha1::Sha1;

use super::rtp;

type Aes128Ctr = ctr::Ctr128BE<aes::Aes128>;
type Aes256Ctr = ctr::Ctr128BE<aes::Aes256>;
type HmacSha1 = Hmac<Sha1>;

/// SRTP auth tag length for HMAC-SHA1-80 (80 bits = 10 bytes).
pub const SRTP_AUTH_TAG_LEN: usize = 10;

/// The SDES crypto suite this module implements.
const CRYPTO_SUITE: &str = "AES_CM_128_HMAC_SHA1_80";
/// SDES session parameters that leave part of the media unprotected.
const UNPROTECTED_PARAMS: [&str; 3] = [
    "UNENCRYPTED_SRTCP",
    "UNENCRYPTED_SRTP",
    "UNAUTHENTICATED_SRTP",
];

/// Master key length for AES-128 (16 bytes).
const MASTER_KEY_LEN: usize = 16;

/// Master salt length (14 bytes per RFC 3711).
const MASTER_SALT_LEN: usize = 14;

/// Total keying material: 16 bytes key + 14 bytes salt = 30 bytes.
const KEYING_MATERIAL_LEN: usize = MASTER_KEY_LEN + MASTER_SALT_LEN;

/// AEAD_AES_256_GCM (RFC 7714): a 256-bit master key and a 96-bit master
/// salt per direction.
pub const AEAD_MASTER_KEY_LEN: usize = 32;
/// AEAD_AES_256_GCM's master salt (96 bits).
pub const AEAD_MASTER_SALT_LEN: usize = 12;
/// AES-GCM's authentication tag in SRTP and SRTCP (RFC 7714, 14.2).
const AEAD_TAG_LEN: usize = 16;

/// SRTP key derivation labels (RFC 3711, section 4.3.1).
const LABEL_CIPHER_KEY: u8 = 0x00;
const LABEL_AUTH_KEY: u8 = 0x01;
const LABEL_SALT: u8 = 0x02;

/// SRTCP key derivation labels (RFC 3711, section 3.4).
const LABEL_SRTCP_CIPHER_KEY: u8 = 0x03;
const LABEL_SRTCP_AUTH_KEY: u8 = 0x04;
const LABEL_SRTCP_SALT: u8 = 0x05;

/// Parsed SRTP keying material from an SDP crypto line.
#[derive(Debug, Clone)]
pub struct SrtpKeyingMaterial {
    pub master_key: [u8; MASTER_KEY_LEN],
    pub master_salt: [u8; MASTER_SALT_LEN],
    pub tag: u32, // crypto tag number from SDP
}

/// AEAD_AES_256_GCM keying material of one direction (RFC 7714), as
/// DTLS-SRTP exports it.
#[derive(Debug, Clone)]
pub struct AeadKeyingMaterial {
    pub master_key: [u8; AEAD_MASTER_KEY_LEN],
    pub master_salt: [u8; AEAD_MASTER_SALT_LEN],
}

/// AEAD_AES_256_GCM session key and salt (RFC 7714, 11).
#[derive(Debug, Clone)]
struct AeadSessionKeys {
    key: [u8; AEAD_MASTER_KEY_LEN],
    salt: [u8; AEAD_MASTER_SALT_LEN],
}

/// The AEAD_AES_256_GCM session keys of a context: SRTP and SRTCP, each
/// way.
#[derive(Debug, Clone)]
struct AeadKeys {
    local: AeadSessionKeys,
    remote: AeadSessionKeys,
    local_rtcp: AeadSessionKeys,
    remote_rtcp: AeadSessionKeys,
}

/// Derived session keys for SRTP.
#[derive(Debug, Clone)]
pub struct SrtpSessionKeys {
    pub cipher_key: [u8; 16],
    pub auth_key: [u8; 20], // HMAC-SHA1 uses 160-bit key
    pub salt: [u8; 14],
}

/// SRTP context for encrypting/decrypting packets on a single stream.
#[derive(Debug, Clone)]
pub struct SrtpContext {
    pub local_keys: SrtpSessionKeys,
    pub remote_keys: SrtpSessionKeys,
    /// Rollover counter for outbound packets.
    pub local_roc: u32,
    /// The last sequence number protected outbound (None before the first):
    /// a later one that is far lower has wrapped, even when the packets
    /// around the wrap were never sent.
    pub local_last_seq: Option<u16>,
    /// Inbound packet indices (48-bit ROC || SEQ) received: the highest
    /// one carries the rollover counter and last sequence number the
    /// estimate starts from (RFC 3711, 3.3.1 and appendix A).
    pub remote_replay: ReplayWindow,
    /// SRTCP session keys for local (outbound) RTCP.
    pub local_srtcp_keys: SrtpSessionKeys,
    /// SRTCP session keys for remote (inbound) RTCP.
    pub remote_srtcp_keys: SrtpSessionKeys,
    /// SRTCP index for outbound packets (31-bit).
    pub local_srtcp_index: u32,
    /// Inbound SRTCP indices (31-bit) received.
    pub remote_srtcp_replay: ReplayWindow,
    /// AEAD_AES_256_GCM's keys when the context uses it (the AES-CM keys
    /// above are then unused); None for AES-128-CM with HMAC-SHA1-80.
    aead: Option<Box<AeadKeys>>,
}

/// Packets an index may lag the highest one received and still be taken
/// (RFC 3711, 3.3.2: at least 64).
const REPLAY_WINDOW: u64 = 64;

/// Which packet indices have arrived (RFC 3711, 3.3.2): the highest, and
/// a bitmap of the `REPLAY_WINDOW` before it. A packet seen before, or
/// older than the window, is a replay.
#[derive(Debug, Clone, Default)]
pub struct ReplayWindow {
    highest: Option<u64>,
    /// Bit k: index `highest - k` arrived.
    seen: u64,
}

impl ReplayWindow {
    /// Whether `index` hasn't arrived before and is inside the window.
    fn is_new(&self, index: u64) -> bool {
        match self.highest {
            None => true,
            Some(h) if index > h => true,
            Some(h) => h - index < REPLAY_WINDOW && self.seen & (1 << (h - index)) == 0,
        }
    }

    /// Mark `index` arrived (after it authenticated; `is_new` held).
    fn accept(&mut self, index: u64) {
        match self.highest {
            Some(h) if index <= h => self.seen |= 1 << (h - index),
            Some(h) => {
                let ahead = index - h;
                self.seen = if ahead >= REPLAY_WINDOW {
                    1
                } else {
                    (self.seen << ahead) | 1
                };
                self.highest = Some(index);
            }
            None => {
                self.seen = 1;
                self.highest = Some(index);
            }
        }
    }
}

impl ReplayWindow {
    /// What to keep of an evicted stream: its highest index, with every
    /// index at or below it taken as received (which of them arrived is
    /// forgotten, so none of them may be taken again).
    fn forgotten(&self) -> Self {
        Self {
            highest: self.highest,
            seen: if self.highest.is_some() { u64::MAX } else { 0 },
        }
    }
}

/// Most evicted inbound streams whose replay state is remembered.
///
/// A stream evicted longer ago than this many others comes back as new:
/// rollover counter 0 and an empty replay window. That is safe:
/// - only a packet that authenticates with the session's keys stores a
///   stream, and with it evicts one, so pushing a stream's record out
///   takes the peer itself starting 1,088 other streams (64 live and
///   1,024 remembered); no one without the keys can evict anything;
/// - a returning stream whose real counter is above 0 fails
///   authentication at 0 (the counter is in the tag), so its packets are
///   dropped, never decrypted with the wrong keystream;
/// - the replays it could then let through are the peer's own old
///   packets, from a peer that holds the keys and could send anything.
const MAX_EVICTED: usize = 1024;

/// The SRTP streams of one direction, by SSRC, with when each was last
/// used. Inbound, a new SSRC past `MAX_STREAMS` takes the place of the
/// least recently used one; that one's highest indices are kept, so if it
/// comes back it keeps its rollover counter and its old packets still
/// count as replays.
#[derive(Default)]
struct StreamMap {
    streams: std::collections::HashMap<u32, (SrtpContext, u64)>,
    clock: u64,
    /// Evicted streams' (SRTP, SRTCP) replay state, oldest first.
    evicted: std::collections::HashMap<u32, (ReplayWindow, ReplayWindow)>,
    evicted_order: std::collections::VecDeque<u32>,
    /// Streams evicted since [`SrtpStreams::take_evicted`] last ran, so
    /// what the receiver keeps per SSRC goes with them (at most
    /// `MAX_STREAMS`, the oldest dropped first, if no one takes them).
    gone: std::collections::VecDeque<u32>,
}

impl StreamMap {
    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// The stream for `ssrc`, marked used now.
    fn get_mut(&mut self, ssrc: u32) -> Option<&mut SrtpContext> {
        let now = self.tick();
        self.streams.get_mut(&ssrc).map(|(ctx, used)| {
            *used = now;
            &mut *ctx
        })
    }

    /// A new inbound context for `ssrc`: the template, with the replay
    /// state it had if it was evicted.
    fn fresh(&self, ssrc: u32, template: &SrtpContext) -> SrtpContext {
        let mut ctx = template.clone();
        if let Some((rtp, rtcp)) = self.evicted.get(&ssrc) {
            ctx.remote_replay = rtp.clone();
            ctx.remote_srtcp_replay = rtcp.clone();
        }
        ctx
    }

    /// Store a new inbound stream, evicting the least recently used when
    /// full (and remembering its replay state).
    fn insert(&mut self, ssrc: u32, ctx: SrtpContext) -> &mut SrtpContext {
        if !self.streams.contains_key(&ssrc)
            && self.streams.len() >= MAX_STREAMS
            && let Some(oldest) = self
                .streams
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(s, _)| *s)
            && let Some((gone, _)) = self.streams.remove(&oldest)
        {
            let kept = (
                gone.remote_replay.forgotten(),
                gone.remote_srtcp_replay.forgotten(),
            );
            if self.evicted.insert(oldest, kept).is_none() {
                self.evicted_order.push_back(oldest);
            }
            if self.gone.len() >= MAX_STREAMS {
                self.gone.pop_front();
            }
            self.gone.push_back(oldest);
            while self.evicted.len() > MAX_EVICTED {
                match self.evicted_order.pop_front() {
                    Some(s) => {
                        self.evicted.remove(&s);
                    }
                    None => break,
                }
            }
        }
        if self.evicted.remove(&ssrc).is_some() {
            self.evicted_order.retain(|s| *s != ssrc);
        }
        let now = self.tick();
        let slot = self.streams.entry(ssrc).or_insert((ctx, now));
        &mut slot.0
    }

    #[cfg(test)]
    #[cfg_attr(ost_coverage, coverage(off))]
    fn get(&self, ssrc: u32) -> Option<&SrtpContext> {
        self.streams.get(&ssrc).map(|(c, _)| c)
    }
}

/// SRTP for a bundled session (RFC 3711 keeps the rollover counter, the
/// replay window and the SRTCP index per SSRC): one context per SSRC in
/// each direction, all from the same keys. Audio and video share a socket
/// and keys but must not share counters.
pub struct SrtpStreams {
    template: SrtpContext,
    inbound: StreamMap,
    outbound: StreamMap,
    inbound_rtcp: StreamMap,
    outbound_rtcp: StreamMap,
}

/// Most SSRCs tracked per direction (a peer can't make us grow without end).
pub const MAX_STREAMS: usize = 64;

impl SrtpStreams {
    pub fn new(local: &SrtpKeyingMaterial, remote: &SrtpKeyingMaterial) -> Result<Self> {
        Ok(Self::with_template(create_context(local, remote)?))
    }

    /// Streams protected with AEAD_AES_256_GCM (RFC 7714).
    pub fn new_aead(local: &AeadKeyingMaterial, remote: &AeadKeyingMaterial) -> Result<Self> {
        Ok(Self::with_template(create_aead_context(local, remote)?))
    }

    fn with_template(template: SrtpContext) -> Self {
        Self {
            template,
            inbound: Default::default(),
            outbound: Default::default(),
            inbound_rtcp: Default::default(),
            outbound_rtcp: Default::default(),
        }
    }

    /// The outbound stream for `ssrc`, created on first use. Outbound
    /// streams are never evicted: one started again would reuse its
    /// rollover counter and SRTCP index under the same key, and with them
    /// the keystream. (Only we pick these SSRCs, and we use a handful.)
    fn stream<'a>(
        map: &'a mut StreamMap,
        template: &SrtpContext,
        ssrc: u32,
    ) -> Result<&'a mut SrtpContext> {
        if !map.streams.contains_key(&ssrc) {
            if map.streams.len() >= MAX_STREAMS {
                bail!("Too many SRTP streams");
            }
            let now = map.tick();
            map.streams.insert(ssrc, (template.clone(), now));
        }
        Ok(map.get_mut(ssrc).expect("present"))
    }

    /// Decrypt with the inbound stream for `ssrc`; a new SSRC is only
    /// stored once a packet of it authenticates (a forged packet makes
    /// no stream and evicts none).
    fn open(
        map: &mut StreamMap,
        template: &SrtpContext,
        packet: &[u8],
        ssrc: u32,
        unprotect: fn(&mut SrtpContext, &[u8]) -> Result<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        if let Some(ctx) = map.get_mut(ssrc) {
            return unprotect(ctx, packet);
        }
        let mut ctx = map.fresh(ssrc, template);
        let plain = unprotect(&mut ctx, packet)?;
        map.insert(ssrc, ctx);
        Ok(plain)
    }

    pub fn protect(&mut self, rtp: &[u8]) -> Result<Vec<u8>> {
        let ssrc = ssrc_at(rtp, 8)?;
        protect(Self::stream(&mut self.outbound, &self.template, ssrc)?, rtp)
    }

    pub fn unprotect(&mut self, srtp_packet: &[u8]) -> Result<Vec<u8>> {
        let ssrc = ssrc_at(srtp_packet, 8)?;
        Self::open(
            &mut self.inbound,
            &self.template,
            srtp_packet,
            ssrc,
            unprotect,
        )
    }

    /// The inbound RTP streams evicted since the last call, oldest first:
    /// whatever the receiver keeps per SSRC goes with them, so it holds no
    /// more SSRCs than this does, and a stream that comes back starts
    /// clean.
    pub fn take_evicted(&mut self) -> Vec<u32> {
        self.inbound.gone.drain(..).collect()
    }

    /// How many inbound RTP streams are live (at most `MAX_STREAMS`).
    pub fn inbound_len(&self) -> usize {
        self.inbound.streams.len()
    }

    pub fn protect_rtcp(&mut self, rtcp: &[u8]) -> Result<Vec<u8>> {
        let ssrc = ssrc_at(rtcp, 4)?;
        protect_rtcp(
            Self::stream(&mut self.outbound_rtcp, &self.template, ssrc)?,
            rtcp,
        )
    }

    pub fn unprotect_rtcp(&mut self, srtcp: &[u8]) -> Result<Vec<u8>> {
        let ssrc = ssrc_at(srtcp, 4)?;
        Self::open(
            &mut self.inbound_rtcp,
            &self.template,
            srtcp,
            ssrc,
            unprotect_rtcp,
        )
    }
}

fn ssrc_at(packet: &[u8], offset: usize) -> Result<u32> {
    let b = packet.get(offset..offset + 4).context("Packet too short")?;
    Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

/// Parse an SDP crypto line to extract SRTP keying material.
///
/// Formats handled:
/// - `a=crypto:2 AES_CM_128_HMAC_SHA1_80 inline:<base64key>|2^31|1:1`
/// - `a=crypto:3 AES_CM_128_HMAC_SHA1_80 inline:<base64key>|2^31`
/// - `a=cryptoscale:1 client AES_CM_128_HMAC_SHA1_80 inline:<base64key>|2^31|1:1`
pub fn parse_crypto_line(line: &str) -> Result<SrtpKeyingMaterial> {
    let line = line.trim();

    // Extract the tag number and find the inline key
    let tag = if let Some(rest) = line.strip_prefix("a=crypto:") {
        let tag_end = rest.find(' ').context("malformed crypto line")?;
        rest[..tag_end].parse::<u32>().context("bad crypto tag")?
    } else if let Some(rest) = line.strip_prefix("a=cryptoscale:") {
        let tag_end = rest.find(' ').context("malformed cryptoscale line")?;
        rest[..tag_end]
            .parse::<u32>()
            .context("bad cryptoscale tag")?
    } else {
        bail!("not a crypto line: {}", line);
    };

    // Find "inline:" prefix
    let inline_pos = line
        .find("inline:")
        .context("no inline: key in crypto line")?;

    // The suite is the word before the key: only the one we implement
    // (an HMAC_SHA1_32 or AEAD key used as this suite would not match
    // what the peer protects with).
    let suite = line[..inline_pos].split_whitespace().next_back();
    if suite != Some(CRYPTO_SUITE) {
        bail!("unsupported SRTP crypto suite {:?}", suite.unwrap_or(""));
    }
    let key_part = &line[inline_pos + "inline:".len()..];
    // Session parameters after the key (RFC 4568 6.3): ones that turn
    // SRTCP or SRTP encryption, or SRTP authentication, off are refused
    // (we protect and expect everything; an UNENCRYPTED_SRTCP peer would
    // send its RTCP in the clear, E=0).
    if let Some(off) = key_part
        .split_whitespace()
        .skip(1)
        .find(|p| UNPROTECTED_PARAMS.contains(p))
    {
        bail!("SRTP crypto line turns protection off ({off})");
    }

    // Key is everything up to the first '|' or end of string
    let b64_key = if let Some(pipe) = key_part.find('|') {
        &key_part[..pipe]
    } else {
        key_part
    };

    let decoded = base64::engine::general_purpose::STANDARD
        .decode(b64_key)
        .context("failed to base64 decode SRTP key")?;

    if decoded.len() < KEYING_MATERIAL_LEN {
        bail!(
            "SRTP keying material too short: {} bytes (need {})",
            decoded.len(),
            KEYING_MATERIAL_LEN
        );
    }

    let mut master_key = [0u8; MASTER_KEY_LEN];
    let mut master_salt = [0u8; MASTER_SALT_LEN];
    master_key.copy_from_slice(&decoded[..MASTER_KEY_LEN]);
    master_salt.copy_from_slice(&decoded[MASTER_KEY_LEN..KEYING_MATERIAL_LEN]);

    Ok(SrtpKeyingMaterial {
        master_key,
        master_salt,
        tag,
    })
}

/// The SDES suite name of AEAD_AES_256_GCM (RFC 7714, 12).
pub const AEAD_SUITE: &str = "AEAD_AES_256_GCM";

/// One direction's SDES (`a=crypto`) keys, by the suite its line names.
#[derive(Debug, Clone)]
pub enum SdesKeys {
    /// AES_CM_128_HMAC_SHA1_80.
    Cm(SrtpKeyingMaterial),
    /// AEAD_AES_256_GCM.
    Aead(AeadKeyingMaterial),
}

/// The suite and tag of an SDES crypto line, and whether it carries an MKI
/// (`|2^31|1:1`, or `|1:1` with the lifetime left out, RFC 4568 6.1: each
/// packet then carries a key index, which we don't). The MKI is the field
/// with a colon; a lifetime has none.
fn sdes_line_parts(line: &str) -> Option<(u32, &str, bool)> {
    let rest = line.trim().strip_prefix("a=crypto:")?;
    let mut f = rest.split_whitespace();
    let tag = f.next()?.parse().ok()?;
    let suite = f.next()?;
    let key = f.next()?.strip_prefix("inline:")?;
    Some((tag, suite, key.split('|').skip(1).any(|p| p.contains(':'))))
}

/// Parse an `a=crypto` line of either suite we implement (see
/// [`parse_crypto_line`] and [`parse_aead_crypto_line`]).
pub fn parse_sdes_line(line: &str) -> Result<SdesKeys> {
    match sdes_line_parts(line) {
        Some((_, AEAD_SUITE, _)) => parse_aead_crypto_line(line).map(SdesKeys::Aead),
        _ => parse_crypto_line(line).map(SdesKeys::Cm),
    }
}

/// Parse an `a=crypto:<tag> AEAD_AES_256_GCM inline:<key||salt>|...`
/// line (RFC 7714, 12: a 32-byte key and a 12-byte salt, base64).
pub fn parse_aead_crypto_line(line: &str) -> Result<AeadKeyingMaterial> {
    let line = line.trim();
    let (_, suite, mki) = sdes_line_parts(line).context("malformed crypto line")?;
    if suite != AEAD_SUITE {
        bail!("not an {AEAD_SUITE} line");
    }
    if mki {
        bail!("SRTP keys with an MKI aren't supported");
    }
    let key_part = &line[line.find("inline:").context("no inline: key")? + "inline:".len()..];
    if let Some(off) = key_part
        .split_whitespace()
        .skip(1)
        .find(|p| UNPROTECTED_PARAMS.contains(p))
    {
        bail!("SRTP crypto line turns protection off ({off})");
    }
    let b64 = key_part.split(['|', ' ']).next().unwrap_or_default();
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .context("failed to base64 decode SRTP key")?;
    if decoded.len() != AEAD_MASTER_KEY_LEN + AEAD_MASTER_SALT_LEN {
        bail!("{AEAD_SUITE} keying material of {} bytes", decoded.len());
    }
    let mut master_key = [0u8; AEAD_MASTER_KEY_LEN];
    let mut master_salt = [0u8; AEAD_MASTER_SALT_LEN];
    master_key.copy_from_slice(&decoded[..AEAD_MASTER_KEY_LEN]);
    master_salt.copy_from_slice(&decoded[AEAD_MASTER_KEY_LEN..]);
    Ok(AeadKeyingMaterial {
        master_key,
        master_salt,
    })
}

/// Our SDES answer line to an offer's `a=crypto` lines: the strongest
/// suite offered that we implement, AEAD_AES_256_GCM (on its line's tag,
/// one without an MKI) before AES_CM_128_HMAC_SHA1_80, with fresh keys.
/// Teams desktop's and Teams' media servers' offers list both.
pub fn sdes_answer_line(offer_lines: &[String]) -> String {
    let aead = offer_lines.iter().find_map(|l| match sdes_line_parts(l) {
        Some((tag, AEAD_SUITE, false)) if parse_aead_crypto_line(l).is_ok() => Some(tag),
        _ => None,
    });
    match aead {
        Some(tag) => {
            let mut key = [0u8; AEAD_MASTER_KEY_LEN + AEAD_MASTER_SALT_LEN];
            getrandom::fill(&mut key).expect("OS CSPRNG failed");
            format!(
                "a=crypto:{tag} {AEAD_SUITE} inline:{}|2^31",
                base64::engine::general_purpose::STANDARD.encode(key)
            )
        }
        None => {
            let mut key = [0u8; KEYING_MATERIAL_LEN];
            getrandom::fill(&mut key).expect("OS CSPRNG failed");
            format!(
                "a=crypto:2 {CRYPTO_SUITE} inline:{}|2^31",
                base64::engine::general_purpose::STANDARD.encode(key)
            )
        }
    }
}

/// The offer's keys for our answer line `ours`: its line of the same
/// suite (AEAD_AES_256_GCM by the tag we answered), or for
/// AES_CM_128_HMAC_SHA1_80 its first line we can use.
pub fn sdes_remote_keys(offer_lines: &[String], ours: &str) -> Option<SdesKeys> {
    match sdes_line_parts(ours) {
        Some((tag, AEAD_SUITE, _)) => offer_lines
            .iter()
            .filter(|l| matches!(sdes_line_parts(l), Some((t, AEAD_SUITE, _)) if t == tag))
            .find_map(|l| parse_aead_crypto_line(l).ok())
            .map(SdesKeys::Aead),
        _ => offer_lines
            .iter()
            .find_map(|l| parse_crypto_line(l).ok())
            .map(SdesKeys::Cm),
    }
}

/// An SRTP context from both directions' SDES keys (of the same suite).
pub fn sdes_context(local: &SdesKeys, remote: &SdesKeys) -> Result<SrtpContext> {
    match (local, remote) {
        (SdesKeys::Cm(l), SdesKeys::Cm(r)) => create_context(l, r),
        (SdesKeys::Aead(l), SdesKeys::Aead(r)) => create_aead_context(l, r),
        _ => bail!("the two directions' SRTP suites differ"),
    }
}

/// Derive session keys from master key + salt using AES-128-CM PRF (RFC 3711, 4.3.1).
///
/// key_derivation_rate = 0 (default), so index DIV key_derivation_rate = 0.
pub fn derive_session_keys(material: &SrtpKeyingMaterial) -> Result<SrtpSessionKeys> {
    let cipher_key = prf_derive(
        &material.master_key,
        &material.master_salt,
        LABEL_CIPHER_KEY,
        16,
    )?;
    let auth_key = prf_derive(
        &material.master_key,
        &material.master_salt,
        LABEL_AUTH_KEY,
        20,
    )?;
    let salt = prf_derive(&material.master_key, &material.master_salt, LABEL_SALT, 14)?;

    let mut ck = [0u8; 16];
    let mut ak = [0u8; 20];
    let mut s = [0u8; 14];
    ck.copy_from_slice(&cipher_key);
    ak.copy_from_slice(&auth_key);
    s.copy_from_slice(&salt);

    Ok(SrtpSessionKeys {
        cipher_key: ck,
        auth_key: ak,
        salt: s,
    })
}

/// Derive SRTCP session keys from master key + salt (RFC 3711, labels 0x03-0x05).
pub fn derive_srtcp_session_keys(material: &SrtpKeyingMaterial) -> Result<SrtpSessionKeys> {
    let cipher_key = prf_derive(
        &material.master_key,
        &material.master_salt,
        LABEL_SRTCP_CIPHER_KEY,
        16,
    )?;
    let auth_key = prf_derive(
        &material.master_key,
        &material.master_salt,
        LABEL_SRTCP_AUTH_KEY,
        20,
    )?;
    let salt = prf_derive(
        &material.master_key,
        &material.master_salt,
        LABEL_SRTCP_SALT,
        14,
    )?;

    let mut ck = [0u8; 16];
    let mut ak = [0u8; 20];
    let mut s = [0u8; 14];
    ck.copy_from_slice(&cipher_key);
    ak.copy_from_slice(&auth_key);
    s.copy_from_slice(&salt);

    Ok(SrtpSessionKeys {
        cipher_key: ck,
        auth_key: ak,
        salt: s,
    })
}

/// AEAD_AES_256_GCM session keys (RFC 7714, 11): RFC 3711's AES-CM key
/// derivation keyed with the 256-bit master key; the 96-bit master salt
/// fills the first 96 bits of the KDF's 112-bit salt, the rest zero (as
/// libsrtp does).
fn derive_aead_keys(m: &AeadKeyingMaterial, label_key: u8, label_salt: u8) -> AeadSessionKeys {
    // The master salt as the top 96 bits of the 128-bit counter block.
    let salt = m
        .master_salt
        .iter()
        .fold(0u128, |v, b| (v << 8) | u128::from(*b))
        << 32;
    let derive = |label: u8, out: &mut [u8]| {
        // (salt XOR label at byte 7) || a 16-bit block counter from 0.
        let iv = (salt ^ (u128::from(label) << 64)).to_be_bytes();
        out.fill(0);
        Aes256Ctr::new((&m.master_key).into(), &iv.into()).apply_keystream(out);
    };
    let mut k = AeadSessionKeys {
        key: [0; AEAD_MASTER_KEY_LEN],
        salt: [0; AEAD_MASTER_SALT_LEN],
    };
    derive(label_key, &mut k.key);
    derive(label_salt, &mut k.salt);
    k
}

/// An AEAD_AES_256_GCM context (RFC 7714) from both directions' keying
/// material.
pub fn create_aead_context(
    local: &AeadKeyingMaterial,
    remote: &AeadKeyingMaterial,
) -> Result<SrtpContext> {
    let unused = SrtpSessionKeys {
        cipher_key: [0; 16],
        auth_key: [0; 20],
        salt: [0; 14],
    };
    Ok(SrtpContext {
        local_keys: unused.clone(),
        remote_keys: unused.clone(),
        local_roc: 0,
        local_last_seq: None,
        remote_replay: ReplayWindow::default(),
        local_srtcp_keys: unused.clone(),
        remote_srtcp_keys: unused,
        local_srtcp_index: 0,
        remote_srtcp_replay: ReplayWindow::default(),
        aead: Some(Box::new(AeadKeys {
            local: derive_aead_keys(local, LABEL_CIPHER_KEY, LABEL_SALT),
            remote: derive_aead_keys(remote, LABEL_CIPHER_KEY, LABEL_SALT),
            local_rtcp: derive_aead_keys(local, LABEL_SRTCP_CIPHER_KEY, LABEL_SRTCP_SALT),
            remote_rtcp: derive_aead_keys(remote, LABEL_SRTCP_CIPHER_KEY, LABEL_SRTCP_SALT),
        })),
    })
}

/// The 12-byte AES-GCM IV of an SRTP packet (RFC 7714, 8.1):
/// `00 00 || SSRC || ROC || SEQ`, XORed with the session salt.
fn aead_iv(salt: &[u8; AEAD_MASTER_SALT_LEN], ssrc: u32, roc: u32, seq: u16) -> [u8; 12] {
    let mut iv = [0u8; 12];
    iv[2..6].copy_from_slice(&ssrc.to_be_bytes());
    iv[6..10].copy_from_slice(&roc.to_be_bytes());
    iv[10..12].copy_from_slice(&seq.to_be_bytes());
    for (b, s) in iv.iter_mut().zip(salt) {
        *b ^= s;
    }
    iv
}

/// The 12-byte AES-GCM IV of an SRTCP packet (RFC 7714, 9.1):
/// `00 00 || SSRC || 00 00 || 0 || SRTCP index`, XORed with the salt.
fn aead_srtcp_iv(salt: &[u8; AEAD_MASTER_SALT_LEN], ssrc: u32, index: u32) -> [u8; 12] {
    let mut iv = [0u8; 12];
    iv[2..6].copy_from_slice(&ssrc.to_be_bytes());
    iv[8..12].copy_from_slice(&(index & 0x7FFF_FFFF).to_be_bytes());
    for (b, s) in iv.iter_mut().zip(salt) {
        *b ^= s;
    }
    iv
}

/// The sending rollover counter for `seq` (RFC 3711, 3.3.1): it goes up
/// when the sequence number wraps, judged from the last packet protected,
/// not from seeing 65535 itself: packets queued around the wrap may be
/// dropped unsent (a sender stopped with its queue), and the next sender
/// on the line carries on the numbering (TASK-0324).
fn advance_local_roc(ctx: &mut SrtpContext, seq: u16) {
    if let Some(last) = ctx.local_last_seq
        && seq < last
        && last - seq > 0x8000
    {
        ctx.local_roc = ctx.local_roc.wrapping_add(1);
    }
    if ctx
        .local_last_seq
        .is_none_or(|last| seq.wrapping_sub(last) < 0x8000)
    {
        ctx.local_last_seq = Some(seq);
    }
}

/// AEAD_AES_256_GCM SRTP (RFC 7714, 8): the RTP header is the associated
/// data, the payload is encrypted, and the 16-byte tag follows it.
fn aead_protect(ctx: &mut SrtpContext, rtp_packet: &[u8]) -> Result<Vec<u8>> {
    let header_len =
        rtp::full_header_len(rtp_packet).context("RTP packet too short for SRTP protection")?;
    let (header, payload) = rtp_packet.split_at(header_len);
    let ssrc = u32::from_be_bytes([header[8], header[9], header[10], header[11]]);
    let seq = u16::from_be_bytes([header[2], header[3]]);
    advance_local_roc(ctx, seq);
    let keys = &ctx.aead.as_ref().context("not an AEAD context")?.local;
    let iv = aead_iv(&keys.salt, ssrc, ctx.local_roc, seq);
    let mut tag = [0u8; AEAD_TAG_LEN];
    let sealed = encrypt_aead(
        Cipher::aes_256_gcm(),
        &keys.key,
        Some(&iv),
        header,
        payload,
        &mut tag,
    )?;
    let mut out = Vec::with_capacity(header_len + sealed.len() + AEAD_TAG_LEN);
    out.extend_from_slice(header);
    out.extend_from_slice(&sealed);
    out.extend_from_slice(&tag);
    Ok(out)
}

/// Open an AEAD_AES_256_GCM SRTP packet (RFC 7714, 8), with the same
/// rollover estimate and replay check as AES-CM.
fn aead_unprotect(ctx: &mut SrtpContext, srtp_packet: &[u8]) -> Result<Vec<u8>> {
    if srtp_packet.len() < rtp::RTP_HEADER_SIZE + AEAD_TAG_LEN {
        bail!("SRTP packet too short");
    }
    let tag_at = srtp_packet.len() - AEAD_TAG_LEN;
    let seq = u16::from_be_bytes([srtp_packet[2], srtp_packet[3]]);
    let ssrc = u32::from_be_bytes([
        srtp_packet[8],
        srtp_packet[9],
        srtp_packet[10],
        srtp_packet[11],
    ]);
    let roc = estimate_roc(&ctx.remote_replay, seq).context("SRTP packet index out of range")?;
    let index = packet_index(roc, seq);
    if !ctx.remote_replay.is_new(index) {
        bail!("SRTP packet replayed or too old");
    }
    let header_len = rtp::full_header_len(&srtp_packet[..tag_at])
        .context("SRTP packet has truncated RTP header")?;
    let keys = &ctx.aead.as_ref().context("not an AEAD context")?.remote;
    let iv = aead_iv(&keys.salt, ssrc, roc, seq);
    let header = &srtp_packet[..header_len];
    let plain = decrypt_aead(
        Cipher::aes_256_gcm(),
        &keys.key,
        Some(&iv),
        header,
        &srtp_packet[header_len..tag_at],
        &srtp_packet[tag_at..],
    )
    .map_err(|_| anyhow::anyhow!("SRTP auth tag mismatch"))?;
    ctx.remote_replay.accept(index);
    let mut rtp_packet = Vec::with_capacity(header_len + plain.len());
    rtp_packet.extend_from_slice(header);
    rtp_packet.extend_from_slice(&plain);
    Ok(rtp_packet)
}

/// AEAD_AES_256_GCM SRTCP (RFC 7714, 9): `header(8) || ciphertext || tag(16)
/// || E||index(4)`, the header and the E||index word being the associated
/// data.
fn aead_protect_rtcp(ctx: &mut SrtpContext, rtcp_packet: &[u8]) -> Result<Vec<u8>> {
    if rtcp_packet.len() < RTCP_HEADER_SIZE {
        bail!("RTCP packet too short for SRTCP protection");
    }
    let (header, payload) = rtcp_packet.split_at(RTCP_HEADER_SIZE);
    let ssrc = u32::from_be_bytes([header[4], header[5], header[6], header[7]]);
    let index = ctx.local_srtcp_index & 0x7FFF_FFFF;
    let e_index = (0x8000_0000 | index).to_be_bytes();
    let keys = &ctx.aead.as_ref().context("not an AEAD context")?.local_rtcp;
    let iv = aead_srtcp_iv(&keys.salt, ssrc, index);
    let aad = [header, &e_index[..]].concat();
    let mut tag = [0u8; AEAD_TAG_LEN];
    let sealed = encrypt_aead(
        Cipher::aes_256_gcm(),
        &keys.key,
        Some(&iv),
        &aad,
        payload,
        &mut tag,
    )?;
    let mut out = Vec::with_capacity(RTCP_HEADER_SIZE + sealed.len() + AEAD_TAG_LEN + 4);
    out.extend_from_slice(header);
    out.extend_from_slice(&sealed);
    out.extend_from_slice(&tag);
    out.extend_from_slice(&e_index);
    ctx.local_srtcp_index = index.wrapping_add(1) & 0x7FFF_FFFF;
    Ok(out)
}

/// Open an AEAD_AES_256_GCM SRTCP packet (RFC 7714, 9). One sent
/// unencrypted (E = 0) is authenticated whole: header, payload and the
/// E||index word are all associated data.
fn aead_unprotect_rtcp(ctx: &mut SrtpContext, srtcp_packet: &[u8]) -> Result<Vec<u8>> {
    if srtcp_packet.len() < RTCP_HEADER_SIZE + AEAD_TAG_LEN + 4 {
        bail!("SRTCP packet too short");
    }
    let ei_at = srtcp_packet.len() - 4;
    let tag_at = ei_at - AEAD_TAG_LEN;
    let e_index = &srtcp_packet[ei_at..];
    let word = u32::from_be_bytes([e_index[0], e_index[1], e_index[2], e_index[3]]);
    let encrypted = word & 0x8000_0000 != 0;
    let index = word & 0x7FFF_FFFF;
    if !ctx.remote_srtcp_replay.is_new(u64::from(index)) {
        bail!("SRTCP packet replayed or too old");
    }
    let header = &srtcp_packet[..RTCP_HEADER_SIZE];
    let body = &srtcp_packet[RTCP_HEADER_SIZE..tag_at];
    let tag = &srtcp_packet[tag_at..ei_at];
    let ssrc = u32::from_be_bytes([header[4], header[5], header[6], header[7]]);
    let keys = &ctx
        .aead
        .as_ref()
        .context("not an AEAD context")?
        .remote_rtcp;
    let iv = aead_srtcp_iv(&keys.salt, ssrc, index);
    let plain = if encrypted {
        let aad = [header, e_index].concat();
        decrypt_aead(Cipher::aes_256_gcm(), &keys.key, Some(&iv), &aad, body, tag)
    } else {
        let aad = [header, body, e_index].concat();
        decrypt_aead(Cipher::aes_256_gcm(), &keys.key, Some(&iv), &aad, &[], tag)
            .map(|_| body.to_vec())
    }
    .map_err(|_| anyhow::anyhow!("SRTCP auth tag mismatch"))?;
    ctx.remote_srtcp_replay.accept(u64::from(index));
    let mut rtcp = Vec::with_capacity(RTCP_HEADER_SIZE + plain.len());
    rtcp.extend_from_slice(header);
    rtcp.extend_from_slice(&plain);
    Ok(rtcp)
}

/// PRF for key derivation: AES-128-CM with label and index=0 (RFC 3711, 4.3.1).
fn prf_derive(
    master_key: &[u8; MASTER_KEY_LEN],
    master_salt: &[u8; MASTER_SALT_LEN],
    label: u8,
    output_len: usize,
) -> Result<Vec<u8>> {
    // x = label || 0x000000 (padded to 14 bytes, with label at byte index 7)
    // IV = (master_salt XOR x) || 0x0000
    let mut x = [0u8; 14];
    x[7] = label;

    let mut iv = [0u8; 16]; // AES block size
    for i in 0..14 {
        iv[i] = master_salt[i] ^ x[i];
    }
    // iv[14] and iv[15] are 0 (counter starts at 0)

    // Encrypt zeros with AES-128-CTR to produce key stream
    let mut output = vec![0u8; output_len];
    let mut cipher = Aes128Ctr::new(master_key.into(), &iv.into());
    cipher.apply_keystream(&mut output);

    Ok(output)
}

/// Create an SRTP context from local and remote keying material.
pub fn create_context(
    local_material: &SrtpKeyingMaterial,
    remote_material: &SrtpKeyingMaterial,
) -> Result<SrtpContext> {
    let local_keys = derive_session_keys(local_material)?;
    let remote_keys = derive_session_keys(remote_material)?;
    let local_srtcp_keys = derive_srtcp_session_keys(local_material)?;
    let remote_srtcp_keys = derive_srtcp_session_keys(remote_material)?;

    Ok(SrtpContext {
        local_keys,
        remote_keys,
        local_roc: 0,
        local_last_seq: None,
        remote_replay: ReplayWindow::default(),
        local_srtcp_keys,
        remote_srtcp_keys,
        local_srtcp_index: 0,
        remote_srtcp_replay: ReplayWindow::default(),
        aead: None,
    })
}

/// Encrypt an RTP packet using SRTP (AES-128-CM + HMAC-SHA1-80, or
/// AEAD_AES_256_GCM for an AEAD context).
///
/// Returns the SRTP packet: RTP header || encrypted payload || auth tag (10 bytes).
pub fn protect(ctx: &mut SrtpContext, rtp_packet: &[u8]) -> Result<Vec<u8>> {
    if ctx.aead.is_some() {
        return aead_protect(ctx, rtp_packet);
    }
    let header_len =
        rtp::full_header_len(rtp_packet).context("RTP packet too short for SRTP protection")?;

    let header = &rtp_packet[..header_len];
    let payload = &rtp_packet[header_len..];

    // Extract SSRC and sequence number from header
    let ssrc = u32::from_be_bytes([header[8], header[9], header[10], header[11]]);
    let seq = u16::from_be_bytes([header[2], header[3]]);

    // The packet index (RFC 3711, 3.3.1).
    advance_local_roc(ctx, seq);

    // Build IV for AES-128-CM (RFC 3711, 4.1.1)
    let iv = build_iv(&ctx.local_keys.salt, ssrc, ctx.local_roc, seq);

    // Encrypt payload with AES-128-CM
    let mut encrypted_payload = payload.to_vec();
    let mut cipher = Aes128Ctr::new((&ctx.local_keys.cipher_key).into(), &iv.into());
    cipher.apply_keystream(&mut encrypted_payload);

    // Build SRTP packet: header || encrypted payload
    let mut srtp_packet =
        Vec::with_capacity(header_len + encrypted_payload.len() + SRTP_AUTH_TAG_LEN);
    srtp_packet.extend_from_slice(header);
    srtp_packet.extend_from_slice(&encrypted_payload);

    // Compute auth tag over header || encrypted payload || ROC
    let auth_tag = compute_auth_tag(&ctx.local_keys.auth_key, &srtp_packet, ctx.local_roc);
    srtp_packet.extend_from_slice(&auth_tag);

    Ok(srtp_packet)
}

/// Decrypt an SRTP packet, verifying the auth tag.
///
/// Returns the decrypted RTP packet (header + plaintext payload).
pub fn unprotect(ctx: &mut SrtpContext, srtp_packet: &[u8]) -> Result<Vec<u8>> {
    if ctx.aead.is_some() {
        return aead_unprotect(ctx, srtp_packet);
    }
    if srtp_packet.len() < rtp::RTP_HEADER_SIZE + SRTP_AUTH_TAG_LEN {
        bail!("SRTP packet too short");
    }

    let auth_tag_offset = srtp_packet.len() - SRTP_AUTH_TAG_LEN;
    let received_tag = &srtp_packet[auth_tag_offset..];
    let authenticated_portion = &srtp_packet[..auth_tag_offset];

    // Extract sequence number for ROC estimation
    let seq = u16::from_be_bytes([srtp_packet[2], srtp_packet[3]]);
    let ssrc = u32::from_be_bytes([
        srtp_packet[8],
        srtp_packet[9],
        srtp_packet[10],
        srtp_packet[11],
    ]);

    // The packet's index (RFC 3711, appendix A), then the replay check
    // (3.3.2) before spending a MAC on it.
    let estimated_roc =
        estimate_roc(&ctx.remote_replay, seq).context("SRTP packet index out of range")?;
    let index = packet_index(estimated_roc, seq);
    if !ctx.remote_replay.is_new(index) {
        bail!("SRTP packet replayed or too old");
    }

    // Verify auth tag
    if !auth_tag_matches(
        &ctx.remote_keys.auth_key,
        &[authenticated_portion, &estimated_roc.to_be_bytes()],
        received_tag,
    ) {
        bail!("SRTP auth tag mismatch");
    }

    // Compute full header length (fixed header + CSRC + extensions)
    let header_len = rtp::full_header_len(&srtp_packet[..auth_tag_offset])
        .context("SRTP packet has truncated RTP header")?;

    // Decrypt payload (only bytes after the full header are encrypted)
    let header = &srtp_packet[..header_len];
    let encrypted_payload = &srtp_packet[header_len..auth_tag_offset];

    let iv = build_iv(&ctx.remote_keys.salt, ssrc, estimated_roc, seq);
    let mut decrypted = encrypted_payload.to_vec();
    let mut cipher = Aes128Ctr::new((&ctx.remote_keys.cipher_key).into(), &iv.into());
    cipher.apply_keystream(&mut decrypted);

    // Authenticated: note it (the highest index, and with it the ROC and
    // s_l of the next estimate, only ever moves forward).
    ctx.remote_replay.accept(index);

    let mut rtp_packet = Vec::with_capacity(header_len + decrypted.len());
    rtp_packet.extend_from_slice(header);
    rtp_packet.extend_from_slice(&decrypted);

    Ok(rtp_packet)
}

/// Build the AES-128-CM IV for SRTP (RFC 3711, 4.1.1).
///
/// IV = (session_salt XOR (SSRC || packet_index)) padded to 16 bytes.
/// Packet index = ROC << 16 | seq.
fn build_iv(salt: &[u8; 14], ssrc: u32, roc: u32, seq: u16) -> [u8; 16] {
    let mut iv = [0u8; 16];

    // SSRC goes at bytes 4-7 of the "label||r" construct
    let ssrc_bytes = ssrc.to_be_bytes();
    iv[4] = ssrc_bytes[0];
    iv[5] = ssrc_bytes[1];
    iv[6] = ssrc_bytes[2];
    iv[7] = ssrc_bytes[3];

    // Packet index (48-bit): ROC (32-bit) || SEQ (16-bit) at bytes 8-13
    let roc_bytes = roc.to_be_bytes();
    iv[8] = roc_bytes[0];
    iv[9] = roc_bytes[1];
    iv[10] = roc_bytes[2];
    iv[11] = roc_bytes[3];
    let seq_bytes = seq.to_be_bytes();
    iv[12] = seq_bytes[0];
    iv[13] = seq_bytes[1];

    // XOR with session salt (14 bytes)
    for i in 0..14 {
        iv[i] ^= salt[i];
    }

    // iv[14..16] = 0 (block counter starts at 0)
    iv
}

/// Compute HMAC-SHA1-80 auth tag over authenticated_portion || ROC.
fn compute_auth_tag(auth_key: &[u8; 20], authenticated_portion: &[u8], roc: u32) -> Vec<u8> {
    let mut mac = HmacSha1::new_from_slice(auth_key).expect("HMAC key length is valid");
    mac.update(authenticated_portion);
    mac.update(&roc.to_be_bytes());
    let result = mac.finalize().into_bytes();
    // Truncate to 80 bits (10 bytes)
    result[..SRTP_AUTH_TAG_LEN].to_vec()
}

/// Whether `tag` is the HMAC-SHA1-80 of `parts` (concatenated), compared
/// in constant time.
fn auth_tag_matches(auth_key: &[u8; 20], parts: &[&[u8]], tag: &[u8]) -> bool {
    if tag.len() != SRTP_AUTH_TAG_LEN {
        return false;
    }
    let mut mac = HmacSha1::new_from_slice(auth_key).expect("HMAC key length is valid");
    for p in parts {
        mac.update(p);
    }
    mac.verify_truncated_left(tag).is_ok()
}

/// The 48-bit SRTP packet index, ROC || SEQ (RFC 3711, 3.3.1).
fn packet_index(roc: u32, seq: u16) -> u64 {
    (u64::from(roc) << 16) | u64::from(seq)
}

/// Estimate the ROC of an incoming packet from the highest index received
/// (RFC 3711, appendix A): s_l is that index's sequence number. None when
/// the guess would be before the stream's start (ROC -1) or past ROC 2^32-1.
fn estimate_roc(received: &ReplayWindow, seq: u16) -> Option<u32> {
    // The first packet of a stream starts at ROC 0.
    let Some(highest) = received.highest else {
        return Some(0);
    };
    let roc = (highest >> 16) as u32;
    let s_l = (highest & 0xFFFF) as u16;
    if s_l < 0x8000 {
        if seq > s_l && seq - s_l > 0x8000 {
            // A late packet from before the last wrap.
            roc.checked_sub(1)
        } else {
            Some(roc)
        }
    } else if s_l - 0x8000 > seq {
        // The sequence number wrapped.
        roc.checked_add(1)
    } else {
        Some(roc)
    }
}

/// Minimum RTCP header size: V/P/RC(1) + PT(1) + length(2) + SSRC(4) = 8 bytes.
const RTCP_HEADER_SIZE: usize = 8;

/// Encrypt an RTCP packet using SRTCP (AES-128-CM + HMAC-SHA1-80, RFC 3711 §3.4).
///
/// Returns: `rtcp_header(8) || encrypted_payload || E||index(4) || auth_tag(10)`.
pub fn protect_rtcp(ctx: &mut SrtpContext, rtcp_packet: &[u8]) -> Result<Vec<u8>> {
    if ctx.aead.is_some() {
        return aead_protect_rtcp(ctx, rtcp_packet);
    }
    if rtcp_packet.len() < RTCP_HEADER_SIZE {
        bail!("RTCP packet too short for SRTCP protection");
    }

    let header = &rtcp_packet[..RTCP_HEADER_SIZE];
    let payload = &rtcp_packet[RTCP_HEADER_SIZE..];
    let ssrc = u32::from_be_bytes([header[4], header[5], header[6], header[7]]);
    let index = ctx.local_srtcp_index;

    // Build IV: salt XOR (SSRC at bytes 4-7, srtcp_index at bytes 8-11)
    let iv = build_srtcp_iv(&ctx.local_srtcp_keys.salt, ssrc, index);

    // Encrypt payload (header stays in the clear)
    let mut encrypted_payload = payload.to_vec();
    if !encrypted_payload.is_empty() {
        let mut cipher = Aes128Ctr::new((&ctx.local_srtcp_keys.cipher_key).into(), &iv.into());
        cipher.apply_keystream(&mut encrypted_payload);
    }

    // E flag (1) | srtcp_index (31 bits)
    let e_index: u32 = 0x8000_0000 | (index & 0x7FFF_FFFF);

    // Build output: header || encrypted_payload || E||index
    let mut srtcp =
        Vec::with_capacity(RTCP_HEADER_SIZE + encrypted_payload.len() + 4 + SRTP_AUTH_TAG_LEN);
    srtcp.extend_from_slice(header);
    srtcp.extend_from_slice(&encrypted_payload);
    srtcp.extend_from_slice(&e_index.to_be_bytes());

    // Auth tag over everything so far (header || encrypted_payload || E||index)
    let auth_tag = compute_srtcp_auth_tag(&ctx.local_srtcp_keys.auth_key, &srtcp);
    srtcp.extend_from_slice(&auth_tag);

    ctx.local_srtcp_index = index.wrapping_add(1) & 0x7FFF_FFFF;

    Ok(srtcp)
}

/// Decrypt an SRTCP packet, verifying the auth tag.
///
/// Returns the decrypted RTCP packet.
pub fn unprotect_rtcp(ctx: &mut SrtpContext, srtcp_packet: &[u8]) -> Result<Vec<u8>> {
    if ctx.aead.is_some() {
        return aead_unprotect_rtcp(ctx, srtcp_packet);
    }
    // Minimum: 8 (header) + 4 (E||index) + 10 (auth tag) = 22
    if srtcp_packet.len() < RTCP_HEADER_SIZE + 4 + SRTP_AUTH_TAG_LEN {
        bail!("SRTCP packet too short");
    }

    let auth_tag_offset = srtcp_packet.len() - SRTP_AUTH_TAG_LEN;
    let received_tag = &srtcp_packet[auth_tag_offset..];
    let authenticated_portion = &srtcp_packet[..auth_tag_offset];

    // Extract E||index (4 bytes just before auth tag)
    let ei_offset = auth_tag_offset - 4;
    let e_index = u32::from_be_bytes([
        srtcp_packet[ei_offset],
        srtcp_packet[ei_offset + 1],
        srtcp_packet[ei_offset + 2],
        srtcp_packet[ei_offset + 3],
    ]);
    let encrypted = (e_index & 0x8000_0000) != 0;
    let srtcp_index = e_index & 0x7FFF_FFFF;

    // Replay check (RFC 3711, 3.3.2) on the 31-bit index.
    if !ctx.remote_srtcp_replay.is_new(u64::from(srtcp_index)) {
        bail!("SRTCP packet replayed or too old");
    }

    // Verify auth tag
    if !auth_tag_matches(
        &ctx.remote_srtcp_keys.auth_key,
        &[authenticated_portion],
        received_tag,
    ) {
        bail!("SRTCP auth tag mismatch");
    }

    let header = &srtcp_packet[..RTCP_HEADER_SIZE];
    let encrypted_payload = &srtcp_packet[RTCP_HEADER_SIZE..ei_offset];
    let ssrc = u32::from_be_bytes([header[4], header[5], header[6], header[7]]);

    let mut decrypted = encrypted_payload.to_vec();
    if encrypted && !decrypted.is_empty() {
        let iv = build_srtcp_iv(&ctx.remote_srtcp_keys.salt, ssrc, srtcp_index);
        let mut cipher = Aes128Ctr::new((&ctx.remote_srtcp_keys.cipher_key).into(), &iv.into());
        cipher.apply_keystream(&mut decrypted);
    }

    // Authenticated: note the index.
    ctx.remote_srtcp_replay.accept(u64::from(srtcp_index));

    let mut rtcp = Vec::with_capacity(RTCP_HEADER_SIZE + decrypted.len());
    rtcp.extend_from_slice(header);
    rtcp.extend_from_slice(&decrypted);

    Ok(rtcp)
}

/// Build the AES-128-CM IV for SRTCP (RFC 3711, §4.1.1).
///
/// The 48-bit packet index field (bytes 8-13) holds the SRTCP index
/// right-aligned: bytes 8-9 = 0, bytes 10-13 = srtcp_index.
/// This matches SRTP where the field is (ROC<<16)|SEQ.
fn build_srtcp_iv(salt: &[u8; 14], ssrc: u32, srtcp_index: u32) -> [u8; 16] {
    let mut iv = [0u8; 16];

    let ssrc_bytes = ssrc.to_be_bytes();
    iv[4] = ssrc_bytes[0];
    iv[5] = ssrc_bytes[1];
    iv[6] = ssrc_bytes[2];
    iv[7] = ssrc_bytes[3];

    // SRTCP index in low 32 bits of the 48-bit packet index field (bytes 10-13)
    let idx_bytes = srtcp_index.to_be_bytes();
    iv[10] = idx_bytes[0];
    iv[11] = idx_bytes[1];
    iv[12] = idx_bytes[2];
    iv[13] = idx_bytes[3];

    // XOR with session salt (14 bytes)
    for i in 0..14 {
        iv[i] ^= salt[i];
    }

    iv
}

/// Compute HMAC-SHA1-80 auth tag for SRTCP (no ROC appended, unlike SRTP).
fn compute_srtcp_auth_tag(auth_key: &[u8; 20], authenticated_portion: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha1::new_from_slice(auth_key).expect("HMAC key length is valid");
    mac.update(authenticated_portion);
    let result = mac.finalize().into_bytes();
    result[..SRTP_AUTH_TAG_LEN].to_vec()
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {

    /// libsrtp's AEAD_AES_256_GCM output for the same keys and packets
    /// (pylibsrtp 1.1.0, libsrtp 2, 2026-12-03): master key 00..1f, master
    /// salt a0..ab.
    fn aead_material() -> AeadKeyingMaterial {
        let mut m = AeadKeyingMaterial {
            master_key: [0; AEAD_MASTER_KEY_LEN],
            master_salt: [0; AEAD_MASTER_SALT_LEN],
        };
        for (i, b) in m.master_key.iter_mut().enumerate() {
            *b = i as u8;
        }
        for (i, b) in m.master_salt.iter_mut().enumerate() {
            *b = 0xa0 + i as u8;
        }
        m
    }

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    const AEAD_RTP: &str = "806f1234decafbadcafebabe404142434445464748494a4b4c4d4e4f50515253";
    const AEAD_SRTP: &str = "806f1234decafbadcafebabee11d1bf6657e504199a0bd7cd60bae551bc2f088870b7aa751913bc08df6b1e7250c4da1";
    const AEAD_RTP2: &str =
        "926f1235decafbaecafebabe11223344bede000110ff000068656c6c6f20776f726c64";
    const AEAD_SRTP2: &str = "926f1235decafbaecafebabe11223344bede000110ff0000ec9f95d042851ff81ab7614405e4148419f1704482a591895b0a75";
    const AEAD_RTCP: &str = "81c90007cafebabe606162636465666768696a6b6c6d6e6f7071727374757677";
    const AEAD_SRTCP1: &str = "81c90007cafebabe4175666f4fc9c75c2bcd50a1088c69ccb2945f3b5b393c0463d8454c44a78795a19ab5fe225103bf80000001";
    const AEAD_SRTCP2: &str = "81c90007cafebabefaf2b8b00cf34f3ad132c6dc5163230cbcf287f657d4822a2dd8f3e2b50f121398725ff2d4f3951680000002";

    #[test]
    #[cfg_attr(miri, ignore = "AES-GCM is OpenSSL's: foreign code Miri can't run")]
    fn aead_aes_256_gcm_matches_libsrtp() {
        let m = aead_material();
        let mut tx = create_aead_context(&m, &m).unwrap();
        assert_eq!(
            protect(&mut tx, &unhex(AEAD_RTP)).unwrap(),
            unhex(AEAD_SRTP)
        );
        // CSRC and a header extension: all of the header is associated data.
        assert_eq!(
            protect(&mut tx, &unhex(AEAD_RTP2)).unwrap(),
            unhex(AEAD_SRTP2)
        );
        // libsrtp's first SRTCP index is 1.
        tx.local_srtcp_index = 1;
        assert_eq!(
            protect_rtcp(&mut tx, &unhex(AEAD_RTCP)).unwrap(),
            unhex(AEAD_SRTCP1)
        );
        assert_eq!(
            protect_rtcp(&mut tx, &unhex(AEAD_RTCP)).unwrap(),
            unhex(AEAD_SRTCP2)
        );

        let mut rx = SrtpStreams::new_aead(&m, &m).unwrap();
        assert_eq!(rx.unprotect(&unhex(AEAD_SRTP)).unwrap(), unhex(AEAD_RTP));
        assert_eq!(rx.unprotect(&unhex(AEAD_SRTP2)).unwrap(), unhex(AEAD_RTP2));
        assert_eq!(
            rx.unprotect_rtcp(&unhex(AEAD_SRTCP1)).unwrap(),
            unhex(AEAD_RTCP)
        );
        assert_eq!(
            rx.unprotect_rtcp(&unhex(AEAD_SRTCP2)).unwrap(),
            unhex(AEAD_RTCP)
        );
        // Replays and tampering are refused.
        assert!(rx.unprotect(&unhex(AEAD_SRTP)).is_err());
        assert!(rx.unprotect_rtcp(&unhex(AEAD_SRTCP2)).is_err());
        let mut bad = unhex(AEAD_SRTP);
        bad[2..4].copy_from_slice(&[0x12, 0x40]);
        assert!(rx.unprotect(&bad).is_err());
        let mut bad = unhex(AEAD_SRTP2);
        bad[20] ^= 1; // the header extension is authenticated too
        assert!(rx.unprotect(&bad).is_err());
    }

    #[test]
    #[cfg_attr(miri, ignore = "AES-GCM is OpenSSL's: foreign code Miri can't run")]
    fn aead_round_trip_across_a_sequence_wrap() {
        let (a, mut b) = (aead_material(), aead_material());
        b.master_key[0] ^= 0xff;
        let mut alice = SrtpStreams::new_aead(&a, &b).unwrap();
        let mut bob = SrtpStreams::new_aead(&b, &a).unwrap();
        for seq in [0xfffeu16, 0xffff, 0, 1] {
            let mut rtp = unhex(AEAD_RTP);
            rtp[2..4].copy_from_slice(&seq.to_be_bytes());
            let sent = alice.protect(&rtp).unwrap();
            assert_eq!(sent.len(), rtp.len() + AEAD_TAG_LEN);
            assert_eq!(bob.unprotect(&sent).unwrap(), rtp);
        }
        let rtcp = unhex(AEAD_RTCP);
        let sent = bob.protect_rtcp(&rtcp).unwrap();
        assert_eq!(alice.unprotect_rtcp(&sent).unwrap(), rtcp);
        // The other direction's keys don't open it.
        let mut eve = SrtpStreams::new_aead(&a, &a).unwrap();
        assert!(eve.unprotect_rtcp(&sent).is_err());
    }

    #[test]
    fn bundled_streams_keep_counters_per_ssrc() {
        let km = |b: u8| SrtpKeyingMaterial {
            master_key: [b; MASTER_KEY_LEN],
            master_salt: [b ^ 0x5a; MASTER_SALT_LEN],
            tag: 1,
        };
        let (a, b) = (km(1), km(2));
        let mut tx = SrtpStreams::new(&a, &b).unwrap();
        let mut rx = SrtpStreams::new(&b, &a).unwrap();
        let pkt = |ssrc: u32, seq: u16| {
            let mut p = vec![0x80, 0x60];
            p.extend_from_slice(&seq.to_be_bytes());
            p.extend_from_slice(&1234u32.to_be_bytes());
            p.extend_from_slice(&ssrc.to_be_bytes());
            p.extend_from_slice(b"payload");
            p
        };
        // Audio near seq 100 and video near 60000, interleaved: one shared
        // context would misjudge the rollover counter and fail to decrypt.
        for k in 0..50u16 {
            for (ssrc, seq) in [(11u32, 100 + k), (22, 60000 + k)] {
                let p = pkt(ssrc, seq);
                let sealed = tx.protect(&p).unwrap();
                assert_eq!(rx.unprotect(&sealed).unwrap(), p);
            }
        }
        // A sender's numbering wraps while packets around the wrap were
        // dropped unsent (a stopped camera or share, TASK-0324): the
        // rollover counter still goes up, so the receiver keeps decrypting.
        for seq in [65530u16, 65533] {
            let p = pkt(44, seq);
            assert_eq!(rx.unprotect(&tx.protect(&p).unwrap()).unwrap(), p);
        }
        for seq in [2u16, 3, 4] {
            let p = pkt(44, seq);
            assert_eq!(rx.unprotect(&tx.protect(&p).unwrap()).unwrap(), p);
        }
        assert_eq!(tx.outbound.get(44).unwrap().local_roc, 1);
        // A forged packet doesn't create a stream.
        let mut bad = tx.protect(&pkt(33, 5)).unwrap();
        let n = bad.len();
        bad[n - 1] ^= 1;
        assert!(rx.unprotect(&bad).is_err());
        assert!(rx.inbound.get(33).is_none());
    }

    /// A sender and a receiver with matching keys.
    fn pair() -> (SrtpStreams, SrtpStreams) {
        let km = |b: u8| SrtpKeyingMaterial {
            master_key: [b; MASTER_KEY_LEN],
            master_salt: [b ^ 0x5a; MASTER_SALT_LEN],
            tag: 1,
        };
        let (a, b) = (km(1), km(2));
        (
            SrtpStreams::new(&a, &b).unwrap(),
            SrtpStreams::new(&b, &a).unwrap(),
        )
    }

    fn rtp_packet(ssrc: u32, seq: u16) -> Vec<u8> {
        let mut p = vec![0x80, 0x60];
        p.extend_from_slice(&seq.to_be_bytes());
        p.extend_from_slice(&1234u32.to_be_bytes());
        p.extend_from_slice(&ssrc.to_be_bytes());
        p.extend_from_slice(b"payload");
        p
    }

    #[test]
    fn late_packets_from_before_a_wrap_still_decrypt() {
        let (mut tx, mut rx) = pair();
        let seqs = [65531u16, 65532, 65533, 65534, 65535, 0, 1, 2];
        let sealed: Vec<Vec<u8>> = seqs
            .iter()
            .map(|&s| tx.protect(&rtp_packet(7, s)).unwrap())
            .collect();
        // 65533 and 65535 arrive after the wrap.
        for i in [0, 1, 3, 5, 6, 7, 2, 4] {
            assert_eq!(
                rx.unprotect(&sealed[i]).unwrap(),
                rtp_packet(7, seqs[i]),
                "seq {}",
                seqs[i]
            );
        }
        // The late ones didn't take the rollover counter back: the stream
        // carries on after the wrap.
        let ctx = rx.inbound.get(7).unwrap();
        assert_eq!(ctx.remote_replay.highest, Some(packet_index(1, 2)));
        for s in 3u16..40 {
            let p = rtp_packet(7, s);
            assert_eq!(rx.unprotect(&tx.protect(&p).unwrap()).unwrap(), p);
        }
    }

    #[test]
    fn the_roc_estimate_follows_rfc_3711_appendix_a() {
        let at = |roc: u32, seq: u16| {
            let mut w = ReplayWindow::default();
            w.accept(packet_index(roc, seq));
            w
        };
        assert_eq!(estimate_roc(&ReplayWindow::default(), 60000), Some(0));
        // s_l in the lower half: far above it is from the previous ROC.
        assert_eq!(estimate_roc(&at(3, 10), 11), Some(3));
        assert_eq!(estimate_roc(&at(3, 10), 5), Some(3));
        assert_eq!(estimate_roc(&at(3, 10), 65000), Some(2));
        // ... and before a stream's first ROC there is none.
        assert_eq!(estimate_roc(&at(0, 10), 65000), None);
        // s_l in the upper half: far below it has wrapped.
        assert_eq!(estimate_roc(&at(3, 65000), 65001), Some(3));
        assert_eq!(estimate_roc(&at(3, 65000), 40000), Some(3));
        assert_eq!(estimate_roc(&at(3, 65000), 10), Some(4));
    }

    #[test]
    fn replayed_and_too_old_packets_are_refused() {
        let (mut tx, mut rx) = pair();
        let sealed: Vec<Vec<u8>> = (100u16..=300)
            .map(|s| tx.protect(&rtp_packet(9, s)).unwrap())
            .collect();
        let at = |s: u16| &sealed[usize::from(s - 100)];
        rx.unprotect(at(300)).unwrap();
        // The same packet again.
        assert!(rx.unprotect(at(300)).is_err());
        // 63 behind is inside the window, once; 64 behind is not.
        rx.unprotect(at(237)).unwrap();
        assert!(rx.unprotect(at(237)).is_err());
        assert!(rx.unprotect(at(236)).is_err());
        // A replay doesn't disturb the stream.
        let p = rtp_packet(9, 301);
        assert_eq!(rx.unprotect(&tx.protect(&p).unwrap()).unwrap(), p);

        // SRTCP: the same, on its 31-bit index.
        let sr = make_test_rtcp_sr(9);
        let first = tx.protect_rtcp(&sr).unwrap();
        let second = tx.protect_rtcp(&sr).unwrap();
        assert_eq!(rx.unprotect_rtcp(&second).unwrap(), sr);
        assert_eq!(rx.unprotect_rtcp(&first).unwrap(), sr);
        assert!(rx.unprotect_rtcp(&first).is_err());
        assert!(rx.unprotect_rtcp(&second).is_err());
        let mut later = None;
        for _ in 0..70 {
            later = Some(tx.protect_rtcp(&sr).unwrap());
        }
        rx.unprotect_rtcp(&later.unwrap()).unwrap();
        let mut ctx = rx.inbound_rtcp.get(9).unwrap().clone();
        // Index 1 is now 70 behind.
        assert!(!ctx.remote_srtcp_replay.is_new(1));
        assert!(unprotect_rtcp(&mut ctx, &second).is_err());
    }

    #[test]
    fn a_65th_ssrc_evicts_the_least_recently_used_and_survives_its_wrap() {
        // Each sender has its own outbound streams (one SSRC per sender
        // here, as a media processor forwards many senders' streams).
        let mut senders: std::collections::HashMap<u32, SrtpStreams> = Default::default();
        let (_, mut rx) = pair();
        let mut send = |ssrc: u32, seq: u16| {
            let tx = senders.entry(ssrc).or_insert_with(|| pair().0);
            tx.protect(&rtp_packet(ssrc, seq)).unwrap()
        };
        // SSRC 2 wraps first; then 64 streams fill the map.
        for s in [65534u16, 65535, 0, 1] {
            let sealed = send(2, s);
            assert_eq!(rx.unprotect(&sealed).unwrap(), rtp_packet(2, s));
        }
        let old = send(1, 1);
        rx.unprotect(&old).unwrap();
        for ssrc in 3..=MAX_STREAMS as u32 {
            rx.unprotect(&send(ssrc, 1)).unwrap();
        }
        // SSRC 1 is used again, so 2 is now the least recently used.
        rx.unprotect(&send(1, 2)).unwrap();
        // A forged packet on a new SSRC evicts nothing.
        let mut bad = send(999, 1);
        let n = bad.len();
        bad[n - 1] ^= 1;
        assert!(rx.unprotect(&bad).is_err());
        assert!(rx.inbound.get(2).is_some());

        // The 65th SSRC is stored and keeps its rollover counter.
        let ssrc = MAX_STREAMS as u32 + 1;
        for s in [65533u16, 65534, 65535, 0, 1, 2] {
            assert_eq!(rx.unprotect(&send(ssrc, s)).unwrap(), rtp_packet(ssrc, s));
        }
        assert!(rx.inbound.get(ssrc).is_some());
        assert!(rx.inbound.get(1).is_some());
        assert!(rx.inbound.get(2).is_none());
        assert_eq!(rx.inbound.streams.len(), MAX_STREAMS);
        assert_eq!(
            rx.inbound.get(ssrc).unwrap().remote_replay.highest,
            Some(packet_index(1, 2))
        );

        // The evicted SSRC 2 comes back after its wrap: it keeps its
        // rollover counter, and its old packets are still replays.
        let replay = send(2, 1);
        assert!(rx.unprotect(&replay).is_err());
        assert_eq!(rx.unprotect(&send(2, 2)).unwrap(), rtp_packet(2, 2));
        assert!(rx.unprotect(&replay).is_err());
        assert_eq!(
            rx.inbound.get(2).unwrap().remote_replay.highest,
            Some(packet_index(1, 2))
        );
        // (It took the least recently used place: SSRC 3's.)
        assert!(rx.inbound.get(3).is_none());
        // SSRC 1 is evicted in turn; its old packet stays refused.
        for ssrc in 1000..1000 + MAX_STREAMS as u32 {
            rx.unprotect(&send(ssrc, 1)).unwrap();
        }
        assert!(rx.inbound.get(1).is_none());
        assert!(rx.unprotect(&old).is_err());
    }

    #[test]
    fn each_eviction_is_reported_once_and_a_forged_packet_reports_none() {
        let mut senders: std::collections::HashMap<u32, SrtpStreams> = Default::default();
        let (_, mut rx) = pair();
        let mut send = |ssrc: u32, seq: u16| {
            let tx = senders.entry(ssrc).or_insert_with(|| pair().0);
            tx.protect(&rtp_packet(ssrc, seq)).unwrap()
        };
        let mut reported = Vec::new();
        for ssrc in 1..=3 * MAX_STREAMS as u32 {
            rx.unprotect(&send(ssrc, 1)).unwrap();
            reported.extend(rx.take_evicted());
            assert!(rx.inbound_len() <= MAX_STREAMS);
        }
        // The first 2 * MAX_STREAMS went, in the order they came.
        assert_eq!(reported, (1..=2 * MAX_STREAMS as u32).collect::<Vec<_>>());
        assert!(rx.take_evicted().is_empty());
        let mut bad = send(9999, 1);
        let n = bad.len();
        bad[n - 1] ^= 1;
        assert!(rx.unprotect(&bad).is_err());
        assert!(rx.take_evicted().is_empty());
        // Not taken, at most MAX_STREAMS wait, the newest.
        for ssrc in 10_000..10_000 + 3 * MAX_STREAMS as u32 {
            rx.unprotect(&send(ssrc, 1)).unwrap();
        }
        let waiting = rx.take_evicted();
        assert_eq!(waiting.len(), MAX_STREAMS);
        assert_eq!(waiting.last(), Some(&(10_000 + 2 * MAX_STREAMS as u32 - 1)));
    }

    #[test]
    fn outbound_streams_are_never_evicted() {
        // Starting one again would reuse its counters, and so the
        // keystream, under the same key: a 65th of ours is refused.
        let (mut tx, _) = pair();
        for ssrc in 1..=MAX_STREAMS as u32 {
            tx.protect(&rtp_packet(ssrc, 1)).unwrap();
            tx.protect_rtcp(&make_test_rtcp_sr(ssrc)).unwrap();
        }
        let ssrc = MAX_STREAMS as u32 + 1;
        assert!(tx.protect(&rtp_packet(ssrc, 1)).is_err());
        assert!(tx.protect_rtcp(&make_test_rtcp_sr(ssrc)).is_err());
        assert_eq!(tx.outbound.get(1).unwrap().local_last_seq, Some(1));
        assert_eq!(tx.outbound_rtcp.get(1).unwrap().local_srtcp_index, 1);
    }

    #[test]
    fn only_aes_cm_128_hmac_sha1_80_keys_are_taken() {
        let b64 = base64::engine::general_purpose::STANDARD.encode([0xABu8; 30]);
        for suite in [
            "AES_CM_128_HMAC_SHA1_32",
            "AEAD_AES_128_GCM",
            "AES_256_CM_HMAC_SHA1_80",
            "F8_128_HMAC_SHA1_80",
        ] {
            let line = format!("a=crypto:1 {suite} inline:{b64}|2^31");
            assert!(parse_crypto_line(&line).is_err(), "{suite}");
        }
        let line = format!("a=crypto:1 AES_CM_128_HMAC_SHA1_80 inline:{b64}|2^31");
        assert!(parse_crypto_line(&line).is_ok());
    }

    #[test]
    fn crypto_lines_turning_protection_off_are_refused() {
        let mut key = [0u8; 30];
        getrandom::fill(&mut key).unwrap();
        let b64 = base64::engine::general_purpose::STANDARD.encode(key);
        for param in UNPROTECTED_PARAMS {
            let line = format!("a=crypto:1 AES_CM_128_HMAC_SHA1_80 inline:{b64}|2^31 {param}");
            assert!(parse_crypto_line(&line).is_err(), "{param}");
            let line = format!("a=crypto:1 AES_CM_128_HMAC_SHA1_80 inline:{b64} KDR=0 {param}");
            assert!(parse_crypto_line(&line).is_err(), "{param} after another");
        }
        // Other session parameters are fine.
        let line = format!("a=crypto:1 AES_CM_128_HMAC_SHA1_80 inline:{b64}|2^31 KDR=0");
        assert!(parse_crypto_line(&line).is_ok());
    }

    #[test]
    fn auth_tags_are_checked_whole() {
        let mut key = [0u8; 20];
        getrandom::fill(&mut key).unwrap();
        let tag = compute_auth_tag(&key, b"abc", 5);
        assert!(auth_tag_matches(&key, &[b"abc", &5u32.to_be_bytes()], &tag));
        assert!(auth_tag_matches(
            &key,
            &[b"ab", b"c", &5u32.to_be_bytes()],
            &tag
        ));
        assert!(!auth_tag_matches(
            &key,
            &[b"abc", &6u32.to_be_bytes()],
            &tag
        ));
        // A shorter (or empty) tag is not a prefix match.
        assert!(!auth_tag_matches(
            &key,
            &[b"abc", &5u32.to_be_bytes()],
            &tag[..4]
        ));
        assert!(!auth_tag_matches(&key, &[b"abc", &5u32.to_be_bytes()], &[]));
        let mut wrong = tag.clone();
        wrong[9] ^= 1;
        assert!(!auth_tag_matches(
            &key,
            &[b"abc", &5u32.to_be_bytes()],
            &wrong
        ));
    }

    use super::*;

    fn make_test_material() -> SrtpKeyingMaterial {
        // 30 bytes of deterministic test data
        let key: [u8; 16] = std::array::from_fn(|i| i as u8);
        let salt: [u8; 14] = std::array::from_fn(|i| (16 + i) as u8);
        SrtpKeyingMaterial {
            master_key: key,
            master_salt: salt,
            tag: 2,
        }
    }

    #[test]
    fn test_parse_crypto_line() {
        // 30 bytes = 40 base64 chars
        let b64 = base64::engine::general_purpose::STANDARD.encode([0xABu8; 30]);
        let line = format!("a=crypto:2 AES_CM_128_HMAC_SHA1_80 inline:{}|2^31|1:1", b64);
        let mat = parse_crypto_line(&line).unwrap();
        assert_eq!(mat.tag, 2);
        assert_eq!(mat.master_key, [0xAB; 16]);
        assert_eq!(mat.master_salt, [0xAB; 14]);
    }

    #[test]
    fn test_parse_cryptoscale_line() {
        let b64 = base64::engine::general_purpose::STANDARD.encode([0xCD; 30]);
        let line = format!(
            "a=cryptoscale:1 client AES_CM_128_HMAC_SHA1_80 inline:{}|2^31|1:1",
            b64
        );
        let mat = parse_crypto_line(&line).unwrap();
        assert_eq!(mat.tag, 1);
    }

    #[test]
    fn test_key_derivation() {
        let mat = make_test_material();
        let keys = derive_session_keys(&mat).unwrap();
        // Just verify we get 16/20/14 bytes of non-trivial output
        assert_eq!(keys.cipher_key.len(), 16);
        assert_eq!(keys.auth_key.len(), 20);
        assert_eq!(keys.salt.len(), 14);
        // Keys should not be all zeros (AES-CTR of zeros with a real key)
        assert!(keys.cipher_key.iter().any(|&b| b != 0));
    }

    #[test]
    fn test_protect_unprotect_roundtrip() {
        let mat = make_test_material();
        let mut ctx = create_context(&mat, &mat).unwrap();

        let payload = vec![0xFF; 160];
        let rtp = rtp::encode(rtp::PT_PCMU, 1, 160, 0xDEADBEEF, &payload);

        let srtp = protect(&mut ctx, &rtp).unwrap();
        assert_eq!(srtp.len(), rtp.len() + SRTP_AUTH_TAG_LEN);

        // The encrypted payload should differ from plaintext
        assert_ne!(
            &srtp[rtp::RTP_HEADER_SIZE..srtp.len() - SRTP_AUTH_TAG_LEN],
            payload.as_slice()
        );

        // Reset context for decrypt (same keys since local=remote in test)
        let mut ctx2 = create_context(&mat, &mat).unwrap();
        let decrypted = unprotect(&mut ctx2, &srtp).unwrap();
        assert_eq!(decrypted, rtp);
    }

    #[test]
    fn test_auth_tag_mismatch() {
        let mat = make_test_material();
        let mut ctx = create_context(&mat, &mat).unwrap();

        let rtp = rtp::encode(rtp::PT_PCMU, 1, 160, 0xDEADBEEF, &[0xFF; 160]);
        let mut srtp = protect(&mut ctx, &rtp).unwrap();

        // Corrupt the auth tag
        let len = srtp.len();
        srtp[len - 1] ^= 0xFF;

        let mut ctx2 = create_context(&mat, &mat).unwrap();
        assert!(unprotect(&mut ctx2, &srtp).is_err());
    }

    /// Build a minimal RTCP Sender Report (SR) packet for testing.
    fn make_test_rtcp_sr(ssrc: u32) -> Vec<u8> {
        let mut pkt = vec![0u8; 28]; // minimal SR: 8-byte header + 20-byte sender info
        pkt[0] = 0x80; // V=2, P=0, RC=0
        pkt[1] = 200; // PT=200 (SR)
        // Length in 32-bit words minus 1: (28/4)-1 = 6
        pkt[2] = 0;
        pkt[3] = 6;
        let ssrc_bytes = ssrc.to_be_bytes();
        pkt[4..8].copy_from_slice(&ssrc_bytes);
        // Rest is zeros (NTP timestamp, RTP timestamp, counts) — fine for testing
        pkt
    }

    #[test]
    fn test_srtcp_key_derivation() {
        let mat = make_test_material();
        let srtp_keys = derive_session_keys(&mat).unwrap();
        let srtcp_keys = derive_srtcp_session_keys(&mat).unwrap();

        // SRTCP keys must differ from SRTP keys (different labels)
        assert_ne!(srtp_keys.cipher_key, srtcp_keys.cipher_key);
        assert_ne!(srtp_keys.auth_key, srtcp_keys.auth_key);
        assert_ne!(srtp_keys.salt, srtcp_keys.salt);

        // SRTCP keys should be non-trivial
        assert!(srtcp_keys.cipher_key.iter().any(|&b| b != 0));
        assert!(srtcp_keys.auth_key.iter().any(|&b| b != 0));
    }

    #[test]
    fn test_protect_unprotect_rtcp_roundtrip() {
        let mat = make_test_material();
        let mut ctx = create_context(&mat, &mat).unwrap();

        let rtcp = make_test_rtcp_sr(0xCAFEBABE);
        let srtcp = protect_rtcp(&mut ctx, &rtcp).unwrap();

        // SRTCP = header(8) + encrypted_payload(20) + E||index(4) + auth_tag(10) = 42
        assert_eq!(srtcp.len(), rtcp.len() + 4 + SRTP_AUTH_TAG_LEN);

        // Header (first 8 bytes) should be unchanged
        assert_eq!(&srtcp[..8], &rtcp[..8]);

        // Encrypted payload should differ from plaintext
        assert_ne!(&srtcp[8..28], &rtcp[8..28]);

        // Decrypt
        let mut ctx2 = create_context(&mat, &mat).unwrap();
        let decrypted = unprotect_rtcp(&mut ctx2, &srtcp).unwrap();
        assert_eq!(decrypted, rtcp);
    }

    #[test]
    fn test_srtcp_auth_tag_mismatch() {
        let mat = make_test_material();
        let mut ctx = create_context(&mat, &mat).unwrap();

        let rtcp = make_test_rtcp_sr(0xDEADC0DE);
        let mut srtcp = protect_rtcp(&mut ctx, &rtcp).unwrap();

        // Corrupt the auth tag
        let len = srtcp.len();
        srtcp[len - 1] ^= 0xFF;

        let mut ctx2 = create_context(&mat, &mat).unwrap();
        assert!(unprotect_rtcp(&mut ctx2, &srtcp).is_err());
    }

    #[test]
    #[cfg_attr(miri, ignore = "AES-GCM is OpenSSL's: foreign code Miri can't run")]
    fn an_sdes_answer_takes_aes_256_gcm_when_offered() {
        let b64 = |n: usize| base64::engine::general_purpose::STANDARD.encode(vec![7u8; n]);
        // As Teams' offers list them: AES-CM with and without an MKI, then
        // AEAD_AES_256_GCM with and without one.
        let offer = vec![
            format!(
                "a=crypto:2 AES_CM_128_HMAC_SHA1_80 inline:{}|2^31|1:1",
                b64(30)
            ),
            format!("a=crypto:3 AES_CM_128_HMAC_SHA1_80 inline:{}|2^31", b64(30)),
            format!("a=crypto:4 AEAD_AES_256_GCM inline:{}|2^31|1:1", b64(44)),
            format!("a=crypto:5 AEAD_AES_256_GCM inline:{}|2^31", b64(44)),
        ];
        let ours = sdes_answer_line(&offer);
        assert!(
            ours.starts_with("a=crypto:5 AEAD_AES_256_GCM inline:"),
            "{ours}"
        );
        let local = parse_sdes_line(&ours).unwrap();
        let remote = sdes_remote_keys(&offer, &ours).unwrap();
        assert!(matches!(
            (&local, &remote),
            (SdesKeys::Aead(_), SdesKeys::Aead(_))
        ));
        // Both ends' contexts: what one protects the other opens.
        let mut a = sdes_context(&local, &remote).unwrap();
        let mut b = sdes_context(&remote, &local).unwrap();
        let pkt = rtp_packet(0x1234, 1);
        let protected = protect(&mut a, &pkt).unwrap();
        assert_eq!(unprotect(&mut b, &protected).unwrap(), pkt);
        // Offered only with an MKI, or not at all: AES-CM, as before.
        let cm = sdes_answer_line(&offer[..3]);
        assert!(
            cm.starts_with("a=crypto:2 AES_CM_128_HMAC_SHA1_80 inline:"),
            "{cm}"
        );
        assert!(matches!(
            sdes_remote_keys(&offer[..3], &cm),
            Some(SdesKeys::Cm(_))
        ));
        assert!(sdes_answer_line(&[]).contains("AES_CM_128_HMAC_SHA1_80"));
        // An MKI with the lifetime left out (RFC 4568 6.1) is an MKI too.
        let mki_only = vec![format!(
            "a=crypto:6 AEAD_AES_256_GCM inline:{}|1:4",
            b64(44)
        )];
        assert!(sdes_line_parts(&mki_only[0]).unwrap().2);
        assert!(parse_aead_crypto_line(&mki_only[0]).is_err());
        assert!(
            sdes_answer_line(&mki_only).contains("AES_CM_128_HMAC_SHA1_80"),
            "an MKI line isn't taken"
        );
        assert!(!sdes_line_parts(&offer[3]).unwrap().2);
        // A key of the wrong length is no AEAD key.
        assert!(
            parse_aead_crypto_line(&format!(
                "a=crypto:5 AEAD_AES_256_GCM inline:{}|2^31",
                b64(30)
            ))
            .is_err()
        );
    }
}
