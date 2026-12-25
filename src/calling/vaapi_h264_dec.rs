// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! An H.264 decoder on the GPU (VA-API) for the video of others in a call.
//!
//! It takes Annex B access units and gives back studio-range I420 pictures
//! in output order. Progressive 4:2:0, 8 bit streams of the constrained
//! baseline, main and high profiles are decoded (CAVLC or CABAC, 8x8
//! transform, scaling matrices, weighted prediction, several reference
//! frames, long-term references, several slices per picture, B pictures
//! when the stream says how far output is reordered). What the GPU is
//! not asked to do is refused with [`Error::Unsupported`], so the caller
//! hands the stream to OpenH264: interlaced and field pictures,
//! other profiles, other chroma formats and bit depths, FMO, SP/SI
//! slices, data partitioning, SVC/MVC NAL units (14, 15, 20), and B
//! pictures of a stream (not baseline, POC type 2) without VUI reorder
//! information, whose output order can't be known. Gaps in `frame_num`
//! (temporal layers a sender dropped) are filled with inferred frames.
//!
//! The parser (SPS, PPS, slice header, reference list construction,
//! POC types 0/1/2, sliding window and MMCO marking) is written here: the
//! driver wants the slice header's results (reference lists, the bit
//! offset where slice data starts) in its own layout anyway, and no
//! crate does that without a dependency on a native library.
//!
//! libva is loaded by `dlopen` ([`super::vaapi`]). Received streams are
//! decoded here only with `OST_VAAPI_DECODE=1` for now ([`enabled`]): a
//! peer's bitstream reaching the graphics driver is opt-in until the
//! parsers have run in CI's fuzzing for a while and had a security
//! review. `OST_VAAPI=0` turns the GPU off for everything.

use std::ffi::c_int;

use super::vaapi::{ATTRIB_RT_FORMAT, ConfigAttrib, Device, Image, RT_YUV420, fourcc};

const PROFILE_MAIN: c_int = 6;
const PROFILE_HIGH: c_int = 7;
const PROFILE_CONSTRAINED_BASELINE: c_int = 13;
const ENTRYPOINT_VLD: c_int = 1;
const PICTURE_PARAMETER: c_int = 0;
const IQ_MATRIX: c_int = 1;
const SLICE_PARAMETER: c_int = 4;
const SLICE_DATA: c_int = 5;
const INVALID_SURFACE: u32 = u32::MAX;
const PIC_INVALID: u32 = 1;
const PIC_SHORT: u32 = 8;
const PIC_LONG: u32 = 16;

/// Why a stream, or a picture, was not decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The stream uses something the GPU path doesn't do: decode it
    /// elsewhere, for good.
    Unsupported(&'static str),
    /// The stream is damaged (or starts mid-way): pictures are dropped
    /// until the next IDR picture.
    Broken(&'static str),
    /// The GPU failed.
    Gpu(&'static str),
}

/// A decoded picture: I420, studio range, cropped.
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub y: Vec<u8>,
    pub u: Vec<u8>,
    pub v: Vec<u8>,
}

impl Picture {
    /// (Y, U, V) strides.
    pub fn strides(&self) -> (usize, usize, usize) {
        (self.width, self.width / 2, self.width / 2)
    }
}

// ---------------------------------------------------------------------
// Bits

/// Reads an RBSP (emulation prevention bytes removed) bit by bit.
pub(crate) struct Bits<'a> {
    d: &'a [u8],
    pos: usize,
}

impl<'a> Bits<'a> {
    pub(crate) fn new(d: &'a [u8], pos: usize) -> Self {
        Bits { d, pos }
    }

    pub(crate) fn pos(&self) -> usize {
        self.pos
    }

    pub(crate) fn bit(&mut self) -> Option<u32> {
        let b = *self.d.get(self.pos / 8)?;
        let v = (b >> (7 - self.pos % 8)) & 1;
        self.pos += 1;
        Some(v as u32)
    }

    pub(crate) fn flag(&mut self) -> Option<bool> {
        self.bit().map(|b| b != 0)
    }

    pub(crate) fn u(&mut self, n: u32) -> Option<u32> {
        let mut v = 0u32;
        for _ in 0..n {
            v = (v << 1) | self.bit()?;
        }
        Some(v)
    }

    pub(crate) fn ue(&mut self) -> Option<u32> {
        let mut zeros = 0;
        while self.bit()? == 0 {
            zeros += 1;
            if zeros > 31 {
                return None;
            }
        }
        Some((1u32 << zeros) - 1 + self.u(zeros)?)
    }

    pub(crate) fn se(&mut self) -> Option<i32> {
        let k = self.ue()?;
        Some(if k & 1 == 1 {
            k.div_ceil(2) as i32
        } else {
            -((k / 2) as i32)
        })
    }

    /// Whether data follows before the RBSP's stop bit.
    pub(crate) fn more_data(&self) -> bool {
        let Some(last) = self.d.iter().rposition(|&b| b != 0) else {
            return false;
        };
        let stop = last * 8 + 7 - self.d[last].trailing_zeros() as usize;
        self.pos < stop
    }
}

/// A NAL unit with emulation prevention bytes (00 00 03) removed.
pub(crate) fn unescape(nal: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(nal.len());
    let mut zeros = 0;
    for &b in nal {
        if zeros >= 2 && b == 3 {
            zeros = 0;
            continue;
        }
        zeros = if b == 0 { zeros + 1 } else { 0 };
        out.push(b);
    }
    out
}

/// The NAL units of an Annex B stream, without start codes or trailing
/// zero bytes.
pub(crate) fn split_annexb(data: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut i = 0;
    while i + 3 <= data.len() {
        if data[i + 2] > 1 {
            i += 3;
        } else if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            starts.push(i + 3);
            i += 3;
        } else {
            i += 1;
        }
    }
    let mut nals = Vec::new();
    for (k, &s) in starts.iter().enumerate() {
        let mut e = starts.get(k + 1).map_or(data.len(), |n| n - 3);
        while e > s && data[e - 1] == 0 {
            e -= 1;
        }
        if e > s {
            nals.push(&data[s..e]);
        }
    }
    nals
}

// ---------------------------------------------------------------------
// Parameter sets

/// Why a parameter set or slice header wasn't taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ParseError {
    Unsupported(&'static str),
    Invalid,
}

type P<T> = Result<T, ParseError>;

trait Need<T> {
    fn need(self) -> P<T>;
}

impl<T> Need<T> for Option<T> {
    fn need(self) -> P<T> {
        self.ok_or(ParseError::Invalid)
    }
}

/// Scaling lists in the order they are sent (zig-zag).
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Scaling {
    pub l4: [[u8; 16]; 6],
    pub l8: [[u8; 64]; 2],
}

impl Scaling {
    pub(crate) const FLAT: Scaling = Scaling {
        l4: [[16; 16]; 6],
        l8: [[16; 64]; 2],
    };
}

const DEFAULT_4X4_INTRA: [u8; 16] = [
    6, 13, 13, 20, 20, 20, 28, 28, 28, 28, 32, 32, 32, 37, 37, 42,
];
const DEFAULT_4X4_INTER: [u8; 16] = [
    10, 14, 14, 20, 20, 20, 24, 24, 24, 24, 27, 27, 27, 30, 30, 34,
];
const DEFAULT_8X8_INTRA: [u8; 64] = [
    6, 10, 10, 13, 11, 13, 16, 16, 16, 16, 18, 18, 18, 18, 18, 23, 23, 23, 23, 23, 23, 25, 25, 25,
    25, 25, 25, 25, 27, 27, 27, 27, 27, 27, 27, 27, 29, 29, 29, 29, 29, 29, 29, 31, 31, 31, 31, 31,
    31, 33, 33, 33, 33, 33, 36, 36, 36, 36, 38, 38, 38, 40, 40, 42,
];
const DEFAULT_8X8_INTER: [u8; 64] = [
    9, 13, 13, 15, 13, 15, 17, 17, 17, 17, 19, 19, 19, 19, 19, 21, 21, 21, 21, 21, 21, 22, 22, 22,
    22, 22, 22, 22, 24, 24, 24, 24, 24, 24, 24, 24, 25, 25, 25, 25, 25, 25, 25, 27, 27, 27, 27, 27,
    27, 28, 28, 28, 28, 28, 30, 30, 30, 30, 32, 32, 32, 33, 33, 35,
];

/// The largest picture decoded on the GPU, in macroblocks (2560x1600).
const MAX_MBS: u32 = 160 * 100;

/// Zig-zag position to raster position, 4 x 4 and 8 x 8 blocks.
const ZIGZAG_4X4: [u8; 16] = [0, 1, 4, 8, 5, 2, 3, 6, 9, 12, 13, 10, 7, 11, 14, 15];
const ZIGZAG_8X8: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// One scaling_list(): None when "use the default" was signalled.
fn scaling_list(r: &mut Bits, out: &mut [u8]) -> P<bool> {
    let (mut last, mut next) = (8i32, 8i32);
    for (j, o) in out.iter_mut().enumerate() {
        if next != 0 {
            let delta = r.se().need()?;
            if !(-128..=127).contains(&delta) {
                return Err(ParseError::Invalid);
            }
            next = (last + delta).rem_euclid(256);
            if j == 0 && next == 0 {
                return Ok(true);
            }
        }
        *o = if next == 0 { last as u8 } else { next as u8 };
        last = *o as i32;
    }
    Ok(false)
}

/// The scaling lists of an SPS or PPS: `lists` of them are coded.
/// `base` is the SPS's matrix (fall-back rule B), or none for rule A.
fn scaling_matrix(r: &mut Bits, lists: usize, base: Option<&Scaling>) -> P<Scaling> {
    let mut s = Scaling::FLAT;
    for i in 0..lists {
        let present = r.flag().need()?;
        let default = if i < 6 {
            if i < 3 {
                DEFAULT_4X4_INTRA
            } else {
                DEFAULT_4X4_INTER
            }
        } else {
            [0; 16]
        };
        let fallback4 = |s: &Scaling, i: usize| -> [u8; 16] {
            match (i, base) {
                (0 | 3, Some(b)) => b.l4[i],
                (0 | 3, None) => default,
                _ => s.l4[i - 1],
            }
        };
        if i < 6 {
            s.l4[i] = if present {
                let mut l = [0u8; 16];
                if scaling_list(r, &mut l)? { default } else { l }
            } else {
                fallback4(&s, i)
            };
        } else {
            let k = i - 6;
            let def = if k == 0 {
                DEFAULT_8X8_INTRA
            } else {
                DEFAULT_8X8_INTER
            };
            s.l8[k] = if present {
                let mut l = [0u8; 64];
                if scaling_list(r, &mut l)? { def } else { l }
            } else {
                base.map_or(def, |b| b.l8[k])
            };
        }
    }
    if lists < 8 {
        // 8 x 8 lists not coded (a PPS without the 8 x 8 transform).
        for k in 0..2 {
            let def = if k == 0 {
                DEFAULT_8X8_INTRA
            } else {
                DEFAULT_8X8_INTER
            };
            if lists <= 6 + k {
                s.l8[k] = base.map_or(def, |b| b.l8[k]);
            }
        }
    }
    Ok(s)
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Sps {
    pub id: u8,
    pub profile_idc: u8,
    pub constraint_flags: u8,
    pub level_idc: u8,
    pub chroma_format_idc: u8,
    /// None: all flat.
    pub scaling: Option<Scaling>,
    pub log2_max_frame_num: u32,
    pub poc_type: u8,
    pub log2_max_poc_lsb: u32,
    pub delta_pic_order_always_zero: bool,
    pub offset_for_non_ref_pic: i32,
    pub offset_for_top_to_bottom: i32,
    pub offset_for_ref_frame: Vec<i32>,
    pub num_ref_frames: u32,
    /// frame_num may skip values (Teams' clients drop pictures of their
    /// upper temporal layers so): the skipped ones are inferred (8.2.5.2).
    pub gaps_allowed: bool,
    pub mb_width: u32,
    pub mb_height: u32,
    pub direct_8x8_inference: bool,
    /// Pixels cut off the (left, right, top, bottom) of the picture.
    pub crop: [u32; 4],
    pub vui: bool,
    pub num_reorder_frames: Option<u32>,
    pub max_dec_frame_buffering: Option<u32>,
}

impl Sps {
    pub(crate) fn width(&self) -> usize {
        (self.mb_width * 16 - self.crop[0] - self.crop[1]) as usize
    }
    pub(crate) fn height(&self) -> usize {
        (self.mb_height * 16 - self.crop[2] - self.crop[3]) as usize
    }
}

fn hrd(r: &mut Bits) -> P<()> {
    let n = r.ue().need()? + 1;
    if n > 32 {
        return Err(ParseError::Invalid);
    }
    r.u(8).need()?;
    for _ in 0..n {
        r.ue().need()?;
        r.ue().need()?;
        r.bit().need()?;
    }
    r.u(20).need()?;
    Ok(())
}

/// (num_reorder_frames, max_dec_frame_buffering) of the VUI, if it has
/// bitstream restrictions.
fn vui(r: &mut Bits) -> Option<(Option<u32>, Option<u32>)> {
    if r.flag()? && r.u(8)? == 255 {
        r.u(32)?;
    }
    if r.flag()? {
        r.bit()?;
    }
    if r.flag()? {
        r.u(4)?;
        if r.flag()? {
            r.u(24)?;
        }
    }
    if r.flag()? {
        r.ue()?;
        r.ue()?;
    }
    if r.flag()? {
        r.u(32)?;
        r.u(32)?;
        r.bit()?;
    }
    let nal_hrd = r.flag()?;
    if nal_hrd {
        hrd(r).ok()?;
    }
    let vcl_hrd = r.flag()?;
    if vcl_hrd {
        hrd(r).ok()?;
    }
    if nal_hrd || vcl_hrd {
        r.bit()?;
    }
    r.bit()?;
    if r.flag()? {
        r.bit()?;
        r.ue()?;
        r.ue()?;
        r.ue()?;
        r.ue()?;
        let reorder = r.ue()?;
        let buffering = r.ue()?;
        return Some((Some(reorder), Some(buffering)));
    }
    Some((None, None))
}

/// Parse a sequence parameter set (`rbsp`: the NAL unit, unescaped).
pub(crate) fn parse_sps(rbsp: &[u8]) -> P<Sps> {
    let mut r = Bits::new(rbsp, 8);
    let profile_idc = r.u(8).need()? as u8;
    let constraint_flags = r.u(8).need()? as u8;
    let level_idc = r.u(8).need()? as u8;
    let id = r.ue().need()?;
    if id > 31 {
        return Err(ParseError::Invalid);
    }
    if !matches!(profile_idc, 66 | 77 | 100) {
        return Err(ParseError::Unsupported("H.264 profile"));
    }
    let mut chroma_format_idc = 1;
    let mut scaling = None;
    if profile_idc == 100 {
        chroma_format_idc = r.ue().need()?;
        if chroma_format_idc != 1 {
            return Err(ParseError::Unsupported("chroma format"));
        }
        if r.ue().need()? != 0 || r.ue().need()? != 0 {
            return Err(ParseError::Unsupported("bit depth"));
        }
        if r.flag().need()? {
            return Err(ParseError::Unsupported("lossless"));
        }
        if r.flag().need()? {
            scaling = Some(scaling_matrix(&mut r, 8, None)?);
        }
    }
    let log2_max_frame_num = r.ue().need()?.saturating_add(4);
    let poc_type = r.ue().need()?;
    let (mut log2_max_poc_lsb, mut always_zero) = (0, false);
    let (mut non_ref, mut top_bottom, mut cycle) = (0, 0, Vec::new());
    match poc_type {
        0 => log2_max_poc_lsb = r.ue().need()?.saturating_add(4),
        1 => {
            always_zero = r.flag().need()?;
            non_ref = r.se().need()?;
            top_bottom = r.se().need()?;
            let n = r.ue().need()?;
            if n > 255 {
                return Err(ParseError::Invalid);
            }
            for _ in 0..n {
                cycle.push(r.se().need()?);
            }
        }
        2 => {}
        _ => return Err(ParseError::Invalid),
    }
    if log2_max_frame_num > 16 || log2_max_poc_lsb > 16 {
        return Err(ParseError::Invalid);
    }
    let num_ref_frames = r.ue().need()?;
    if num_ref_frames > 16 {
        return Err(ParseError::Invalid);
    }
    let gaps_allowed = r.flag().need()?;
    let mb_width = r.ue().need()? + 1;
    let mb_height = r.ue().need()? + 1;
    // Up to 2560x1600 (the surfaces of a stream are made at its size,
    // as many as it keeps: larger is left to OpenH264).
    if mb_width > 160 || mb_height > 160 || mb_width * mb_height > MAX_MBS {
        return Err(ParseError::Unsupported("picture size"));
    }
    if !r.flag().need()? {
        return Err(ParseError::Unsupported("interlaced video"));
    }
    let direct_8x8_inference = r.flag().need()?;
    let mut crop = [0; 4];
    if r.flag().need()? {
        for c in &mut crop {
            *c = r.ue().need()?.saturating_mul(2);
        }
    }
    if crop[0].saturating_add(crop[1]) >= mb_width * 16
        || crop[2].saturating_add(crop[3]) >= mb_height * 16
    {
        return Err(ParseError::Invalid);
    }
    let mut has_vui = false;
    let (mut reorder, mut buffering) = (None, None);
    if r.flag().need()? {
        has_vui = true;
        if let Some((a, b)) = vui(&mut r) {
            (reorder, buffering) = (a, b);
        }
    }
    Ok(Sps {
        id: id as u8,
        profile_idc,
        constraint_flags,
        level_idc,
        chroma_format_idc: chroma_format_idc as u8,
        scaling,
        log2_max_frame_num,
        poc_type: poc_type as u8,
        log2_max_poc_lsb,
        delta_pic_order_always_zero: always_zero,
        offset_for_non_ref_pic: non_ref,
        offset_for_top_to_bottom: top_bottom,
        offset_for_ref_frame: cycle,
        num_ref_frames,
        gaps_allowed,
        mb_width,
        mb_height,
        direct_8x8_inference,
        crop,
        vui: has_vui,
        num_reorder_frames: reorder,
        max_dec_frame_buffering: buffering,
    })
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Pps {
    pub id: u8,
    pub sps_id: u8,
    pub cabac: bool,
    pub bottom_field_pic_order: bool,
    pub num_ref_idx_default: [u32; 2],
    pub weighted_pred: bool,
    pub weighted_bipred_idc: u32,
    pub pic_init_qp_minus26: i32,
    pub pic_init_qs_minus26: i32,
    pub chroma_qp_index_offset: i32,
    pub deblocking_control: bool,
    pub constrained_intra_pred: bool,
    pub redundant_pic_cnt_present: bool,
    pub transform_8x8: bool,
    pub second_chroma_qp_index_offset: i32,
    /// Resolved against the SPS's.
    pub scaling: Scaling,
}

/// The most a picture parameter set NAL unit may be (escaped) to be kept:
/// what 7.3.2.2 can take without slice groups (which are refused) is the
/// header and eight scaling lists, about 450 bytes. A peer can't make the
/// decoder hold more than 256 of these.
pub(crate) const MAX_PPS_NAL: usize = 1024;

/// A PPS NAL unit as the decoder keeps it: its id, and its unescaped bytes,
/// or None when it is too large to be one (the id's old PPS is then
/// dropped, not left to be used for slices that mean the new one). None
/// altogether when the id can't be read or is out of range.
pub(crate) fn keep_pps(nal: &[u8]) -> Option<(usize, Option<Vec<u8>>)> {
    // The id is in the first bytes, whatever follows.
    let head = unescape(&nal[..nal.len().min(8)]);
    let id = Bits::new(&head, 8).ue().filter(|&id| id < 256)? as usize;
    Some((id, (nal.len() <= MAX_PPS_NAL).then(|| unescape(nal))))
}

/// Parse a picture parameter set; `sps` looks up the SPS it refers to.
pub(crate) fn parse_pps(rbsp: &[u8], sps: &dyn Fn(u8) -> Option<Sps>) -> P<Pps> {
    let mut r = Bits::new(rbsp, 8);
    let id = r.ue().need()?;
    let sps_id = r.ue().need()?;
    if id > 255 || sps_id > 31 {
        return Err(ParseError::Invalid);
    }
    let sps = sps(sps_id as u8).need()?;
    let cabac = r.flag().need()?;
    let bottom_field_pic_order = r.flag().need()?;
    if r.ue().need()? != 0 {
        return Err(ParseError::Unsupported("slice groups (FMO)"));
    }
    let l0 = r.ue().need()? + 1;
    let l1 = r.ue().need()? + 1;
    if l0 > 32 || l1 > 32 {
        return Err(ParseError::Invalid);
    }
    let weighted_pred = r.flag().need()?;
    let weighted_bipred_idc = r.u(2).need()?;
    let pic_init_qp_minus26 = r.se().need()?;
    let pic_init_qs_minus26 = r.se().need()?;
    let chroma_qp_index_offset = r.se().need()?;
    // The ranges 7.4.2.2 allows (8-bit video): what the driver gets is
    // never a value cut short.
    if weighted_bipred_idc > 2
        || !(-26..=25).contains(&pic_init_qp_minus26)
        || !(-26..=25).contains(&pic_init_qs_minus26)
        || !(-12..=12).contains(&chroma_qp_index_offset)
    {
        return Err(ParseError::Invalid);
    }
    let deblocking_control = r.flag().need()?;
    let constrained_intra_pred = r.flag().need()?;
    let redundant_pic_cnt_present = r.flag().need()?;
    let mut transform_8x8 = false;
    let mut second = chroma_qp_index_offset;
    let mut scaling = sps.scaling.clone().unwrap_or(Scaling::FLAT);
    if r.more_data() {
        transform_8x8 = r.flag().need()?;
        if r.flag().need()? {
            let lists = 6 + 2 * transform_8x8 as usize;
            scaling = scaling_matrix(&mut r, lists, sps.scaling.as_ref())?;
        }
        second = r.se().need()?;
        if !(-12..=12).contains(&second) {
            return Err(ParseError::Invalid);
        }
    }
    Ok(Pps {
        id: id as u8,
        sps_id: sps_id as u8,
        cabac,
        bottom_field_pic_order,
        num_ref_idx_default: [l0, l1],
        weighted_pred,
        weighted_bipred_idc,
        pic_init_qp_minus26,
        pic_init_qs_minus26,
        chroma_qp_index_offset,
        deblocking_control,
        constrained_intra_pred,
        redundant_pic_cnt_present,
        transform_8x8,
        second_chroma_qp_index_offset: second,
        scaling,
    })
}

// ---------------------------------------------------------------------
// Slice headers

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SliceKind {
    P,
    B,
    I,
}

/// A memory management control operation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Mmco {
    pub op: u32,
    pub a: u32,
    pub b: u32,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub(crate) struct Weights {
    pub luma_denom: u32,
    pub chroma_denom: u32,
    /// Per list: any luma / chroma weight sent.
    pub luma_flag: [bool; 2],
    pub chroma_flag: [bool; 2],
    pub luma: [Vec<(i32, i32)>; 2],
    pub chroma: [Vec<[(i32, i32); 2]>; 2],
}

#[derive(Clone, Debug)]
pub(crate) struct SliceHeader {
    pub nal_type: u8,
    pub nal_ref_idc: u8,
    pub first_mb: u32,
    pub kind: SliceKind,
    pub pps_id: u8,
    pub frame_num: u32,
    pub idr_pic_id: u32,
    pub poc_lsb: u32,
    pub delta_poc_bottom: i32,
    pub delta_poc: [i32; 2],
    pub redundant_pic_cnt: u32,
    pub direct_spatial: bool,
    pub num_ref_idx: [u32; 2],
    /// Per list: (modification_of_pic_nums_idc, value).
    pub modifications: [Vec<(u32, u32)>; 2],
    pub weights: Option<Weights>,
    /// (Read but not acted on: pictures waiting are output anyway.)
    #[allow(dead_code)]
    pub no_output_of_prior_pics: bool,
    pub long_term_reference: bool,
    pub mmco: Option<Vec<Mmco>>,
    pub cabac_init_idc: u32,
    pub slice_qp_delta: i32,
    pub disable_deblocking_filter_idc: u32,
    pub alpha_c0_offset_div2: i32,
    pub beta_offset_div2: i32,
    /// Bits from the start of the NAL unit (its header byte included) to
    /// the slice data.
    pub data_bit_offset: usize,
}

impl SliceHeader {
    pub(crate) fn idr(&self) -> bool {
        self.nal_type == 5
    }
}

/// The first parts of a slice header: enough to find its PPS.
/// The most pictures one access unit may start: one as WebRTC and Teams
/// send, a second for an odd sender. Each is decoded and held for output
/// until the whole unit is through, so without a bound a peer could pack
/// many compressible IDR pictures under one timestamp (the depacketizer
/// takes up to 4 MiB a unit) and have them held as full pictures at once.
pub(crate) const MAX_PICTURES_PER_UNIT: usize = 2;

/// How many pictures an Annex B chunk starts: its slices that begin at
/// macroblock 0.
pub(crate) fn pictures_in(data: &[u8]) -> usize {
    split_annexb(data)
        .into_iter()
        .filter(|nal| nal.len() > 1 && matches!(nal[0] & 0x1f, 1 | 5))
        .filter(|nal| {
            // first_mb_in_slice, the slice header's first field (a few
            // bytes are enough to read it).
            let head = unescape(&nal[..nal.len().min(8)]);
            Bits::new(&head, 8).ue() == Some(0)
        })
        .count()
}

/// An access unit that starts more pictures than MAX_PICTURES_PER_UNIT is
/// refused before anything is decoded.
pub(crate) fn check_unit(data: &[u8]) -> Result<(), Error> {
    if pictures_in(data) > MAX_PICTURES_PER_UNIT {
        return Err(Error::Broken("too many pictures in one access unit"));
    }
    Ok(())
}

pub(crate) fn slice_pps_id(rbsp: &[u8]) -> Option<u8> {
    let mut r = Bits::new(rbsp, 8);
    r.ue()?;
    r.ue()?;
    u8::try_from(r.ue()?).ok()
}

pub(crate) fn parse_slice_header(rbsp: &[u8], sps: &Sps, pps: &Pps) -> P<SliceHeader> {
    let nal_type = rbsp[0] & 0x1f;
    let nal_ref_idc = (rbsp[0] >> 5) & 3;
    let mut r = Bits::new(rbsp, 8);
    let first_mb = r.ue().need()?;
    if first_mb >= sps.mb_width * sps.mb_height {
        return Err(ParseError::Invalid);
    }
    let slice_type = r.ue().need()?;
    if slice_type > 9 {
        return Err(ParseError::Invalid);
    }
    let kind = match slice_type % 5 {
        0 => SliceKind::P,
        1 => SliceKind::B,
        2 => SliceKind::I,
        _ => return Err(ParseError::Unsupported("SP/SI slices")),
    };
    r.ue().need()?;
    let frame_num = r.u(sps.log2_max_frame_num).need()?;
    let mut idr_pic_id = 0;
    if nal_type == 5 {
        idr_pic_id = r.ue().need()?;
    }
    let (mut poc_lsb, mut delta_poc_bottom, mut delta_poc) = (0, 0, [0; 2]);
    if sps.poc_type == 0 {
        poc_lsb = r.u(sps.log2_max_poc_lsb).need()?;
        if pps.bottom_field_pic_order {
            delta_poc_bottom = r.se().need()?;
        }
    }
    if sps.poc_type == 1 && !sps.delta_pic_order_always_zero {
        delta_poc[0] = r.se().need()?;
        if pps.bottom_field_pic_order {
            delta_poc[1] = r.se().need()?;
        }
    }
    let redundant_pic_cnt = if pps.redundant_pic_cnt_present {
        r.ue().need()?
    } else {
        0
    };
    let mut direct_spatial = false;
    if kind == SliceKind::B {
        direct_spatial = r.flag().need()?;
    }
    let mut num_ref_idx = [0, 0];
    if kind != SliceKind::I {
        num_ref_idx = pps.num_ref_idx_default;
        if r.flag().need()? {
            num_ref_idx[0] = r.ue().need()? + 1;
            if kind == SliceKind::B {
                num_ref_idx[1] = r.ue().need()? + 1;
            }
        }
        if kind != SliceKind::B {
            num_ref_idx[1] = 0;
        }
        if num_ref_idx[0] > 16 || num_ref_idx[1] > 16 {
            return Err(ParseError::Invalid);
        }
    }
    let mut modifications: [Vec<(u32, u32)>; 2] = [Vec::new(), Vec::new()];
    if kind != SliceKind::I {
        let lists = if kind == SliceKind::B { 2 } else { 1 };
        for m in modifications.iter_mut().take(lists) {
            if r.flag().need()? {
                loop {
                    let idc = r.ue().need()?;
                    if idc == 3 {
                        break;
                    }
                    let value = r.ue().need()?;
                    // abs_diff_pic_num_minus1 is under MaxPicNum, a
                    // long_term_pic_num under 16 frames' worth.
                    if idc > 3 || m.len() > 33 || value >= 1 << sps.log2_max_frame_num {
                        return Err(ParseError::Invalid);
                    }
                    m.push((idc, value));
                }
            }
        }
    }
    let mut weights = None;
    if (pps.weighted_pred && kind == SliceKind::P)
        || (pps.weighted_bipred_idc == 1 && kind == SliceKind::B)
    {
        let mut w = Weights {
            luma_denom: r.ue().need()?,
            chroma_denom: r.ue().need()?,
            ..Default::default()
        };
        if w.luma_denom > 7 || w.chroma_denom > 7 {
            return Err(ParseError::Invalid);
        }
        let lists = if kind == SliceKind::B { 2 } else { 1 };
        for (l, &count) in num_ref_idx.iter().enumerate().take(lists) {
            for _ in 0..count {
                // Weights and offsets are -128..127 (7.4.3.2).
                let pair = |r: &mut Bits| -> P<(i32, i32)> {
                    let (wt, off) = (r.se().need()?, r.se().need()?);
                    if !(-128..=127).contains(&wt) || !(-128..=127).contains(&off) {
                        return Err(ParseError::Invalid);
                    }
                    Ok((wt, off))
                };
                let mut lw = (1 << w.luma_denom, 0);
                if r.flag().need()? {
                    w.luma_flag[l] = true;
                    lw = pair(&mut r)?;
                }
                let mut cw = [(1 << w.chroma_denom, 0); 2];
                if r.flag().need()? {
                    w.chroma_flag[l] = true;
                    for c in &mut cw {
                        *c = pair(&mut r)?;
                    }
                }
                w.luma[l].push(lw);
                w.chroma[l].push(cw);
            }
        }
        weights = Some(w);
    }
    let (mut no_output, mut long_term_reference) = (false, false);
    let mut mmco = None;
    if nal_ref_idc != 0 {
        if nal_type == 5 {
            no_output = r.flag().need()?;
            long_term_reference = r.flag().need()?;
        } else if r.flag().need()? {
            let mut ops = Vec::new();
            loop {
                let op = r.ue().need()?;
                if op == 0 {
                    break;
                }
                let (mut a, mut b) = (0, 0);
                match op {
                    1..=4 | 6 => {
                        a = r.ue().need()?;
                        if op == 3 {
                            b = r.ue().need()?;
                        }
                        // A difference of picture numbers is under
                        // MaxPicNum; long-term indices are under 16.
                        let limit = if op == 1 || op == 3 {
                            1 << sps.log2_max_frame_num
                        } else {
                            17
                        };
                        if a >= limit || b >= 16 {
                            return Err(ParseError::Invalid);
                        }
                    }
                    5 => {}
                    _ => return Err(ParseError::Invalid),
                }
                ops.push(Mmco { op, a, b });
                if ops.len() > 66 {
                    return Err(ParseError::Invalid);
                }
            }
            mmco = Some(ops);
        }
    }
    let mut cabac_init_idc = 0;
    if pps.cabac && kind != SliceKind::I {
        cabac_init_idc = r.ue().need()?;
    }
    let slice_qp_delta = r.se().need()?;
    let (mut disable_deblocking_filter_idc, mut alpha, mut beta) = (0, 0, 0);
    if pps.deblocking_control {
        disable_deblocking_filter_idc = r.ue().need()?;
        if disable_deblocking_filter_idc != 1 {
            alpha = r.se().need()?;
            beta = r.se().need()?;
        }
    }
    // The ranges 7.4.3 allows: SliceQPY 0..51, the filter offsets -6..6.
    let qp = 26 + pps.pic_init_qp_minus26 + slice_qp_delta.clamp(-100, 100);
    if cabac_init_idc > 2
        || !(0..=51).contains(&qp)
        || disable_deblocking_filter_idc > 2
        || !(-6..=6).contains(&alpha)
        || !(-6..=6).contains(&beta)
    {
        return Err(ParseError::Invalid);
    }
    Ok(SliceHeader {
        nal_type,
        nal_ref_idc,
        first_mb,
        kind,
        pps_id: pps.id,
        frame_num,
        idr_pic_id,
        poc_lsb,
        delta_poc_bottom,
        delta_poc,
        redundant_pic_cnt,
        direct_spatial,
        num_ref_idx,
        modifications,
        weights,
        no_output_of_prior_pics: no_output,
        long_term_reference,
        mmco,
        cabac_init_idc,
        slice_qp_delta,
        disable_deblocking_filter_idc,
        alpha_c0_offset_div2: alpha,
        beta_offset_div2: beta,
        data_bit_offset: r.pos(),
    })
}

/// Whether `b`'s first slice starts a new picture after a slice of `a`
/// (7.4.1.2.4).
fn new_picture(a: &SliceHeader, b: &SliceHeader) -> bool {
    a.frame_num != b.frame_num
        || a.pps_id != b.pps_id
        || (a.nal_ref_idc == 0) != (b.nal_ref_idc == 0)
        || a.poc_lsb != b.poc_lsb
        || a.delta_poc_bottom != b.delta_poc_bottom
        || a.delta_poc != b.delta_poc
        || a.idr() != b.idr()
        || (a.idr() && a.idr_pic_id != b.idr_pic_id)
}

// ---------------------------------------------------------------------
// libva structures

#[repr(C)]
#[derive(Clone, Copy)]
struct VaPicture {
    picture_id: u32,
    frame_idx: u32,
    flags: u32,
    top_poc: i32,
    bottom_poc: i32,
    reserved: [u32; 4],
}

const NO_PICTURE: VaPicture = VaPicture {
    picture_id: INVALID_SURFACE,
    frame_idx: 0,
    flags: PIC_INVALID,
    top_poc: 0,
    bottom_poc: 0,
    reserved: [0; 4],
};

#[repr(C)]
struct PictureParameter {
    curr: VaPicture,
    refs: [VaPicture; 16],
    width_mbs_minus1: u16,
    height_mbs_minus1: u16,
    bit_depth_luma_minus8: u8,
    bit_depth_chroma_minus8: u8,
    num_ref_frames: u8,
    seq_fields: u32,
    num_slice_groups_minus1: u8,
    slice_group_map_type: u8,
    slice_group_change_rate_minus1: u16,
    pic_init_qp_minus26: i8,
    pic_init_qs_minus26: i8,
    chroma_qp_index_offset: i8,
    second_chroma_qp_index_offset: i8,
    pic_fields: u32,
    frame_num: u16,
    reserved: [u32; 8],
}

#[repr(C)]
struct IqMatrix {
    l4: [[u8; 16]; 6],
    l8: [[u8; 64]; 2],
    reserved: [u32; 4],
}

#[repr(C)]
struct SliceParameter {
    data_size: u32,
    data_offset: u32,
    data_flag: u32,
    data_bit_offset: u16,
    first_mb_in_slice: u16,
    slice_type: u8,
    direct_spatial_mv_pred_flag: u8,
    num_ref_idx_l0_active_minus1: u8,
    num_ref_idx_l1_active_minus1: u8,
    cabac_init_idc: u8,
    slice_qp_delta: i8,
    disable_deblocking_filter_idc: u8,
    slice_alpha_c0_offset_div2: i8,
    slice_beta_offset_div2: i8,
    ref_pic_list0: [VaPicture; 32],
    ref_pic_list1: [VaPicture; 32],
    luma_log2_weight_denom: u8,
    chroma_log2_weight_denom: u8,
    luma_weight_l0_flag: u8,
    luma_weight_l0: [i16; 32],
    luma_offset_l0: [i16; 32],
    chroma_weight_l0_flag: u8,
    chroma_weight_l0: [[i16; 2]; 32],
    chroma_offset_l0: [[i16; 2]; 32],
    luma_weight_l1_flag: u8,
    luma_weight_l1: [i16; 32],
    luma_offset_l1: [i16; 32],
    chroma_weight_l1_flag: u8,
    chroma_weight_l1: [[i16; 2]; 32],
    chroma_offset_l1: [[i16; 2]; 32],
    reserved: [u32; 4],
}

// ---------------------------------------------------------------------
// The decoder

/// A picture in the decoded picture buffer.
#[derive(Clone)]
struct Pic {
    /// Its surface; none for a frame inferred for a gap in frame_num
    /// (8.2.5.2: "non-existing", never output nor referenced).
    surface: Option<usize>,
    frame_num: u32,
    long_idx: Option<u32>,
    short: bool,
    top: i32,
    bottom: i32,
    /// Waiting to be output.
    output: bool,
}

impl Pic {
    fn poc(&self) -> i32 {
        self.top.min(self.bottom)
    }
    fn is_ref(&self) -> bool {
        self.short || self.long_idx.is_some()
    }
    fn exists(&self) -> bool {
        self.surface.is_some()
    }
}

struct Session {
    config: u32,
    context: u32,
    surfaces: Vec<u32>,
    sps: Sps,
    /// Whether B pictures' output order is known.
    b_ok: bool,
}

struct Slice {
    hdr: SliceHeader,
    nal: Vec<u8>,
    l0: Vec<VaPicture>,
    l1: Vec<VaPicture>,
}

/// The picture being assembled from slices.
struct Current {
    first: SliceHeader,
    pps: Pps,
    surface: usize,
    top: i32,
    bottom: i32,
    frame_num_offset: u32,
    slices: Vec<Slice>,
}

/// POC and frame_num state of the last pictures.
#[derive(Default)]
struct PocState {
    prev_msb: i32,
    prev_lsb: i32,
    prev_frame_num: u32,
    prev_frame_num_offset: u32,
    prev_ref_frame_num: u32,
}

/// The decoded picture buffer and the order counts (8.2.1, 8.2.4,
/// 8.2.5), apart from the GPU so they are tested and fuzzed alone:
/// pictures name their surface by its index in the session's.
#[derive(Default)]
struct Dpb {
    pics: Vec<Pic>,
    poc: PocState,
    max_long_idx: Option<u32>,
    /// Surfaces not in use.
    free: Vec<usize>,
    /// Pictures that may wait for output.
    reorder: usize,
    /// Surfaces due for output, in output order: none is free again
    /// until it has been read ([`Dpb::read_done`]).
    due: Vec<usize>,
}

/// A picture started: its order counts, FrameNumOffset and surface.
struct Started {
    top: i32,
    bottom: i32,
    frame_num_offset: u32,
    surface: usize,
}

impl Dpb {
    /// A new session's `surfaces`, none in use.
    fn clear(&mut self, surfaces: usize) {
        self.pics.clear();
        self.due.clear();
        self.max_long_idx = None;
        self.free = (0..surfaces).collect();
    }

    /// Output what waits, then forget every picture (an IDR picture, or
    /// decoding that starts at an I picture).
    fn forget(&mut self) {
        self.flush();
        for p in self.pics.drain(..) {
            if let Some(surface) = p.surface
                && !self.due.contains(&surface)
            {
                self.free.push(surface);
            }
        }
        self.max_long_idx = None;
    }

    /// A started picture's surface back, when it failed.
    fn give_back(&mut self, surface: usize) {
        if !self.free.contains(&surface) {
            self.free.push(surface);
        }
    }

    /// The surfaces due have been read: those no picture keeps are free.
    fn read_done(&mut self) {
        for surface in std::mem::take(&mut self.due) {
            if !self.pics.iter().any(|p| p.surface == Some(surface)) {
                self.free.push(surface);
            }
        }
    }

    /// Start picture `h` (its first slice): a gap in frame_num filled (or
    /// refused), its order counts, and a surface for it.
    fn start(&mut self, h: &SliceHeader, sps: &Sps) -> Result<Started, Error> {
        if h.idr() {
            // An IDR picture outputs everything before it.
            self.forget();
        } else {
            let max = 1u32 << sps.log2_max_frame_num;
            let prev = self.poc.prev_ref_frame_num;
            if h.frame_num != prev && h.frame_num != (prev + 1) % max {
                if !sps.gaps_allowed {
                    return Err(Error::Broken("gap in frame_num"));
                }
                self.fill_gap(h.frame_num, sps);
            }
        }
        let (top, bottom, frame_num_offset) = self.compute_poc(h, sps);
        let surface = self.free.pop().ok_or(Error::Broken("no free surface"))?;
        Ok(Started {
            top,
            bottom,
            frame_num_offset,
            surface,
        })
    }

    /// (TopFieldOrderCnt, BottomFieldOrderCnt, FrameNumOffset) of a frame
    /// (8.2.1).
    fn compute_poc(&mut self, h: &SliceHeader, sps: &Sps) -> (i32, i32, u32) {
        // A stream's counts may run past i32 (the SPS's offsets are any
        // 32-bit values, FrameNumOffset grows with every wrap of
        // frame_num): they wrap, as a release build would, instead of
        // panicking; such a stream only gets its pictures out of order.
        let max_frame_num = 1u32 << sps.log2_max_frame_num;
        let st = &mut self.poc;
        let offset = |st: &PocState| {
            if h.idr() {
                0
            } else if st.prev_frame_num > h.frame_num {
                st.prev_frame_num_offset.wrapping_add(max_frame_num)
            } else {
                st.prev_frame_num_offset
            }
        };
        match sps.poc_type {
            0 => {
                if h.idr() {
                    st.prev_msb = 0;
                    st.prev_lsb = 0;
                }
                let max_lsb = 1i64 << sps.log2_max_poc_lsb;
                let (lsb, prev_lsb) = (i64::from(h.poc_lsb), i64::from(st.prev_lsb));
                let msb = if lsb < prev_lsb && prev_lsb - lsb >= max_lsb / 2 {
                    i64::from(st.prev_msb) + max_lsb
                } else if lsb > prev_lsb && lsb - prev_lsb > max_lsb / 2 {
                    i64::from(st.prev_msb) - max_lsb
                } else {
                    i64::from(st.prev_msb)
                };
                let top = (msb + lsb) as i32;
                (top, top.wrapping_add(h.delta_poc_bottom), 0)
            }
            1 => {
                let off = offset(st);
                let n = sps.offset_for_ref_frame.len() as u32;
                let mut abs = if n != 0 {
                    off.wrapping_add(h.frame_num)
                } else {
                    0
                };
                if h.nal_ref_idc == 0 && abs > 0 {
                    abs -= 1;
                }
                let sum = |o: &[i32]| o.iter().fold(0i32, |a, &b| a.wrapping_add(b));
                let mut expected = 0i32;
                if abs > 0 {
                    let cycle = (abs - 1) / n;
                    let in_cycle = ((abs - 1) % n) as usize;
                    expected = (cycle as i32)
                        .wrapping_mul(sum(&sps.offset_for_ref_frame))
                        .wrapping_add(sum(&sps.offset_for_ref_frame[..=in_cycle]));
                }
                if h.nal_ref_idc == 0 {
                    expected = expected.wrapping_add(sps.offset_for_non_ref_pic);
                }
                let top = expected.wrapping_add(h.delta_poc[0]);
                let bottom = top
                    .wrapping_add(sps.offset_for_top_to_bottom)
                    .wrapping_add(h.delta_poc[1]);
                (top, bottom, off)
            }
            _ => {
                let off = offset(st);
                let t = if h.idr() {
                    0
                } else {
                    let t = (off.wrapping_add(h.frame_num) as i32).wrapping_mul(2);
                    t.wrapping_sub((h.nal_ref_idc == 0) as i32)
                };
                (t, t, off)
            }
        }
    }

    /// RefPicList0 and 1 of a slice (8.2.4): indices into `pics`, None
    /// for an entry left empty.
    fn ref_lists(
        &self,
        h: &SliceHeader,
        sps: &Sps,
        cur_poc: i32,
    ) -> Result<[Vec<Option<usize>>; 2], Error> {
        if h.kind == SliceKind::I {
            return Ok([Vec::new(), Vec::new()]);
        }
        let max = 1i32 << sps.log2_max_frame_num;
        let wrap = |p: &Pic| {
            if p.frame_num as i32 > h.frame_num as i32 {
                p.frame_num as i32 - max
            } else {
                p.frame_num as i32
            }
        };
        let shorts: Vec<usize> = (0..self.pics.len())
            .filter(|&i| self.pics[i].short && self.pics[i].long_idx.is_none())
            .collect();
        let mut longs: Vec<usize> = (0..self.pics.len())
            .filter(|&i| self.pics[i].long_idx.is_some())
            .collect();
        longs.sort_by_key(|&i| self.pics[i].long_idx);
        let mut init: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
        if h.kind == SliceKind::P {
            let mut s = shorts;
            s.sort_by_key(|&i| std::cmp::Reverse(wrap(&self.pics[i])));
            init[0] = s.into_iter().chain(longs).collect();
        } else {
            // (Frames inferred for a gap have no order: not in B lists.)
            let shorts: Vec<usize> = shorts
                .into_iter()
                .filter(|&i| self.pics[i].exists())
                .collect();
            let mut before: Vec<usize> = shorts
                .iter()
                .copied()
                .filter(|&i| self.pics[i].poc() < cur_poc)
                .collect();
            let mut after: Vec<usize> = shorts
                .iter()
                .copied()
                .filter(|&i| self.pics[i].poc() > cur_poc)
                .collect();
            before.sort_by_key(|&i| std::cmp::Reverse(self.pics[i].poc()));
            after.sort_by_key(|&i| self.pics[i].poc());
            init[0] = before.iter().chain(&after).chain(&longs).copied().collect();
            init[1] = after.iter().chain(&before).chain(&longs).copied().collect();
            if init[1].len() > 1 && init[0] == init[1] {
                init[1].swap(0, 1);
            }
        }
        let mut out: [Vec<Option<usize>>; 2] = [Vec::new(), Vec::new()];
        for l in 0..2 {
            let n = h.num_ref_idx[l] as usize;
            if n == 0 {
                continue;
            }
            let mut list: Vec<Option<usize>> = init[l].iter().map(|&i| Some(i)).collect();
            list.truncate(n);
            list.resize(n, None);
            let mut pred = h.frame_num as i32;
            for (idx, &(idc, val)) in h.modifications[l].iter().enumerate() {
                let target = if idc < 2 {
                    let abs = val as i32 + 1;
                    if idc == 0 {
                        pred -= abs;
                        if pred < 0 {
                            pred += max;
                        }
                    } else {
                        pred += abs;
                        if pred >= max {
                            pred -= max;
                        }
                    }
                    let num = if pred > h.frame_num as i32 {
                        pred - max
                    } else {
                        pred
                    };
                    (0..self.pics.len()).find(|&i| {
                        self.pics[i].short
                            && self.pics[i].long_idx.is_none()
                            && wrap(&self.pics[i]) == num
                    })
                } else {
                    (0..self.pics.len()).find(|&i| self.pics[i].long_idx == Some(val))
                };
                let Some(target) = target.filter(|&i| self.pics[i].exists()) else {
                    return Err(Error::Broken("reference picture missing"));
                };
                if idx >= n {
                    return Err(Error::Broken("too many list modifications"));
                }
                list.insert(idx, Some(target));
                let mut k = idx + 1;
                while k < list.len() {
                    if list[k] == Some(target) {
                        list.remove(k);
                    } else {
                        k += 1;
                    }
                }
                list.truncate(n);
                list.resize(n, None);
            }
            if !list.iter().flatten().any(|&i| self.pics[i].exists()) {
                return Err(Error::Broken("no reference pictures"));
            }
            out[l] = list;
        }
        Ok(out)
    }

    /// Mark the decoded picture (8.2.5) and put it in the DPB, then
    /// output what is due.
    fn store(&mut self, h: &SliceHeader, cur: Started, sps: &Sps) -> Result<(), Error> {
        let max_frame_num = 1i32 << sps.log2_max_frame_num;
        let mut pic = Pic {
            surface: Some(cur.surface),
            frame_num: h.frame_num,
            long_idx: None,
            short: false,
            top: cur.top,
            bottom: cur.bottom,
            output: true,
        };
        let mut mmco5 = false;
        if h.idr() {
            if h.long_term_reference {
                pic.long_idx = Some(0);
                self.max_long_idx = Some(0);
            } else {
                pic.short = true;
                self.max_long_idx = None;
            }
        } else if h.nal_ref_idc != 0 {
            let wrap = |p: &Pic| {
                if p.frame_num as i32 > h.frame_num as i32 {
                    p.frame_num as i32 - max_frame_num
                } else {
                    p.frame_num as i32
                }
            };
            if let Some(ops) = &h.mmco {
                for op in ops {
                    match op.op {
                        1 => {
                            let x = h.frame_num as i32 - (op.a as i32 + 1);
                            if let Some(p) = self
                                .pics
                                .iter_mut()
                                .find(|p| p.short && p.long_idx.is_none() && wrap(p) == x)
                            {
                                p.short = false;
                            }
                        }
                        2 => {
                            if let Some(p) = self.pics.iter_mut().find(|p| p.long_idx == Some(op.a))
                            {
                                p.long_idx = None;
                            }
                        }
                        3 => {
                            let x = h.frame_num as i32 - (op.a as i32 + 1);
                            for p in self.pics.iter_mut() {
                                if p.long_idx == Some(op.b) {
                                    p.long_idx = None;
                                }
                            }
                            if let Some(p) = self
                                .pics
                                .iter_mut()
                                .find(|p| p.short && p.long_idx.is_none() && wrap(p) == x)
                            {
                                p.short = false;
                                p.long_idx = Some(op.b);
                            }
                        }
                        4 => {
                            for p in self.pics.iter_mut() {
                                if p.long_idx.is_some_and(|i| i >= op.a) {
                                    p.long_idx = None;
                                }
                            }
                            self.max_long_idx = op.a.checked_sub(1);
                        }
                        5 => {
                            mmco5 = true;
                            self.flush();
                            for p in self.pics.iter_mut() {
                                p.short = false;
                                p.long_idx = None;
                            }
                            self.max_long_idx = None;
                        }
                        _ => {
                            for p in self.pics.iter_mut() {
                                if p.long_idx == Some(op.a) {
                                    p.long_idx = None;
                                }
                            }
                            pic.long_idx = Some(op.a);
                        }
                    }
                }
            } else if !self.slide(h.frame_num, sps) {
                self.give_back(cur.surface);
                return Err(Error::Broken("sliding window without short-term"));
            }
            if pic.long_idx.is_none() {
                pic.short = true;
            }
            // A stream that keeps too many references: drop the oldest.
            while self.pics.iter().filter(|p| p.is_ref()).count() + 1
                > sps.num_ref_frames.max(1) as usize
            {
                let oldest = (0..self.pics.len())
                    .filter(|&i| self.pics[i].short && self.pics[i].long_idx.is_none())
                    .min_by_key(|&i| wrap(&self.pics[i]));
                match oldest {
                    Some(i) => self.pics[i].short = false,
                    None => break,
                }
            }
        }
        let mut next_prev_frame_num = h.frame_num;
        let mut next_offset = cur.frame_num_offset;
        if mmco5 {
            let t = pic.top.min(pic.bottom);
            pic.top = pic.top.wrapping_sub(t);
            pic.bottom = pic.bottom.wrapping_sub(t);
            pic.frame_num = 0;
            next_prev_frame_num = 0;
            next_offset = 0;
        }
        if h.nal_ref_idc != 0 {
            if sps.poc_type == 0 {
                if mmco5 {
                    self.poc.prev_msb = 0;
                    self.poc.prev_lsb = pic.top;
                } else {
                    self.poc.prev_msb = cur.top.wrapping_sub(h.poc_lsb as i32);
                    self.poc.prev_lsb = h.poc_lsb as i32;
                }
            }
            self.poc.prev_ref_frame_num = pic.frame_num;
        }
        self.poc.prev_frame_num = next_prev_frame_num;
        self.poc.prev_frame_num_offset = next_offset;
        self.pics.push(pic);
        self.bump();
        Ok(())
    }

    /// The sliding window (8.2.5.3) before a reference frame `frame_num`
    /// is added: the oldest short-term reference goes when the references
    /// are full. False when there is none to drop.
    fn slide(&mut self, frame_num: u32, sps: &Sps) -> bool {
        let max = 1i32 << sps.log2_max_frame_num;
        let refs = self.pics.iter().filter(|p| p.is_ref()).count();
        if refs < sps.num_ref_frames.max(1) as usize {
            return true;
        }
        let wrap = |p: &Pic| {
            if p.frame_num > frame_num {
                p.frame_num as i32 - max
            } else {
                p.frame_num as i32
            }
        };
        let oldest = (0..self.pics.len())
            .filter(|&i| self.pics[i].short && self.pics[i].long_idx.is_none())
            .min_by_key(|&i| wrap(&self.pics[i]));
        match oldest {
            Some(i) => {
                self.pics[i].short = false;
                true
            }
            None => false,
        }
    }

    /// A gap in frame_num up to `frame_num` (allowed by the SPS): each
    /// frame_num skipped becomes a short-term reference frame that
    /// doesn't exist (8.2.5.2), through the sliding window, so the
    /// references and the default list order stay as the encoder had
    /// them (Teams' clients skip the frames of temporal layers they drop).
    fn fill_gap(&mut self, frame_num: u32, sps: &Sps) {
        let max = 1u32 << sps.log2_max_frame_num;
        let mut f = (self.poc.prev_ref_frame_num + 1) % max;
        // Only the last num_ref_frames inferred frames can stay references:
        // the ones before would be pushed out of the sliding window again
        // (and, with every earlier short-term reference, they are). Those
        // are only counted, so a stream jumping far in frame_num costs no
        // more than one that jumps a little.
        let gap = (frame_num + max - f) % max;
        let mut skip = gap.saturating_sub(sps.num_ref_frames.max(1));
        while f != frame_num {
            if skip > 0 {
                skip -= 1;
                if self.poc.prev_frame_num > f {
                    self.poc.prev_frame_num_offset =
                        self.poc.prev_frame_num_offset.wrapping_add(max);
                }
                self.poc.prev_frame_num = f;
                self.poc.prev_ref_frame_num = f;
                f = (f + 1) % max;
                continue;
            }
            if !self.slide(f, sps) {
                // Only long-term references left: the inferred frame
                // stays out (it would never be referred to anyway).
                break;
            }
            self.pics.push(Pic {
                surface: None,
                frame_num: f,
                long_idx: None,
                short: true,
                top: 0,
                bottom: 0,
                output: false,
            });
            if self.poc.prev_frame_num > f {
                self.poc.prev_frame_num_offset = self.poc.prev_frame_num_offset.wrapping_add(max);
            }
            self.poc.prev_frame_num = f;
            self.poc.prev_ref_frame_num = f;
            f = (f + 1) % max;
        }
        self.release();
    }

    /// Output pictures while more wait than may.
    fn bump(&mut self) {
        let reorder = self.reorder;
        loop {
            let waiting = self.pics.iter().filter(|p| p.output).count();
            if waiting <= reorder {
                break;
            }
            self.output_one();
        }
        self.release();
    }

    /// Output everything waiting.
    fn flush(&mut self) {
        while self.pics.iter().any(|p| p.output) {
            self.output_one();
        }
        self.release();
    }

    fn output_one(&mut self) {
        let Some(i) = (0..self.pics.len())
            .filter(|&i| self.pics[i].output)
            .min_by_key(|&i| self.pics[i].poc())
        else {
            return;
        };
        self.pics[i].output = false;
        if let Some(surface) = self.pics[i].surface {
            self.due.push(surface);
        }
    }

    /// Free the surfaces of pictures no longer needed.
    fn release(&mut self) {
        let (due, free) = (&self.due, &mut self.free);
        self.pics.retain(|p| {
            let keep = p.is_ref() || p.output;
            if !keep
                && let Some(surface) = p.surface
                && !due.contains(&surface)
            {
                free.push(surface);
            }
            keep
        });
    }
}

/// What a stream's pictures need: how many may wait for output (what it
/// asks for, at most what its buffer holds, and 16), and how many surfaces
/// that takes: its references and the pictures waiting (at most 32, 16 of
/// each), and on top of them the picture being decoded. The cap goes on
/// the held pictures, not the total: with 16 of each held, a total capped
/// at 32 left none for the next picture.
fn buffer_size(sps: &Sps) -> (usize, usize) {
    let reorder = match sps.num_reorder_frames {
        Some(n) => n.min(sps.max_dec_frame_buffering.unwrap_or(16)).min(16) as usize,
        None => 0,
    };
    (reorder, (sps.num_ref_frames as usize + reorder).min(32) + 3)
}

/// A decode's work on the picture buffer without the GPU, for the tests
/// and the fuzzers (the surfaces are only counted).
#[cfg(any(test, feature = "fuzzing"))]
#[cfg_attr(ost_coverage, coverage(off))]
impl Dpb {
    /// The buffer of a session for `sps`, and its number of surfaces.
    fn for_stream(sps: &Sps) -> (Dpb, usize) {
        let (reorder, count) = buffer_size(sps);
        let mut d = Dpb {
            reorder,
            ..Dpb::default()
        };
        d.clear(count);
        (d, count)
    }

    /// Picture `h` decoded (its first slice standing for it), as
    /// `start_picture`, `slice` and `finish_picture` do it: a failure
    /// gives its surface back.
    fn simulate(&mut self, h: &SliceHeader, sps: &Sps) -> Result<(), Error> {
        let started = self.start(h, sps);
        self.read_done();
        let started = started?;
        if let Err(e) = self.ref_lists(h, sps, started.top.min(started.bottom)) {
            self.give_back(started.surface);
            return Err(e);
        }
        let stored = self.store(h, started, sps);
        self.read_done();
        stored
    }

    /// Whether each of `count` surfaces is either free or a picture's,
    /// and none is both or twice.
    fn surfaces_accounted(&self, count: usize) -> bool {
        let mut seen = vec![false; count];
        let held = self.pics.iter().filter_map(|p| p.surface);
        for s in self.free.iter().copied().chain(held) {
            if s >= count || seen[s] {
                return false;
            }
            seen[s] = true;
        }
        seen.iter().all(|&s| s)
    }
}

/// The GPU's H.264 decoder for one stream.
pub struct Decoder {
    dev: Device,
    sps: Vec<Option<Sps>>,
    pps: Vec<Option<Vec<u8>>>,
    session: Option<Session>,
    dpb: Dpb,
    cur: Option<Current>,
    /// An IDR picture has been seen since the start or the last error.
    synced: bool,
    out: Vec<Picture>,
    /// Pictures decoded but not read off their surface since the last
    /// `decode` (a driver that won't map them, or a mapping that doesn't
    /// add up).
    unread: u32,
}

fn open_config(d: &Device, profile: c_int) -> Option<u32> {
    let mut attrib = [ConfigAttrib {
        kind: ATTRIB_RT_FORMAT,
        value: RT_YUV420,
    }];
    d.config(profile, ENTRYPOINT_VLD, &mut attrib)
}

/// Whether a GPU H.264 decoder can be made here.
pub fn available() -> bool {
    Decoder::open().is_some()
}

/// Whether received streams may be decoded on the GPU: opt-in with
/// `OST_VAAPI_DECODE=1` (and not `OST_VAAPI=0`, which `Decoder::open`
/// honours).
pub fn enabled() -> bool {
    decode_opted_in(std::env::var("OST_VAAPI_DECODE").ok().as_deref())
}

fn decode_opted_in(v: Option<&str>) -> bool {
    v == Some("1")
}

impl Decoder {
    /// A decoder on the first GPU that has one (None without VA-API, with
    /// `OST_VAAPI=0`, or without an H.264 decoder).
    pub fn open() -> Option<Decoder> {
        let dev = Device::open(|d| {
            let c = open_config(d, PROFILE_HIGH);
            if let Some(c) = c {
                d.destroy_config(c);
            }
            c.is_some()
        })?;
        Some(Decoder {
            dev,
            sps: vec![None; 32],
            pps: vec![None; 256],
            session: None,
            dpb: Dpb::default(),
            cur: None,
            synced: false,
            out: Vec::new(),
            unread: 0,
        })
    }

    /// Whether a picture can be decoded from here on (an IDR or I picture
    /// since the start or the last error).
    pub fn synced(&self) -> bool {
        self.synced
    }

    /// Not synced: whether the slice `rbsp` starts an I picture, which is
    /// decoded from then (a keyframe request may be answered with a
    /// non-IDR picture of I slices). The pictures before are forgotten and
    /// its frame_num counts as the one after the previous reference, so no
    /// gap is filled; a later picture that still refers to one from before
    /// fails as damaged and asks for a keyframe again.
    fn start_at_i_picture(&mut self, rbsp: &[u8]) -> Result<bool, Error> {
        if self.cur.is_some() {
            return Ok(false);
        }
        let Some(pps_id) = slice_pps_id(rbsp) else {
            return Ok(false);
        };
        let Ok(pps) = self.parse_pps(pps_id) else {
            return Ok(false);
        };
        let Some(sps) = self.sps[pps.sps_id as usize].clone() else {
            return Ok(false);
        };
        let hdr = match parse_slice_header(rbsp, &sps, &pps) {
            Ok(h) => h,
            Err(ParseError::Unsupported(w)) => return Err(Error::Unsupported(w)),
            Err(ParseError::Invalid) => return Ok(false),
        };
        if hdr.kind != SliceKind::I || hdr.first_mb != 0 || hdr.redundant_pic_cnt > 0 {
            return Ok(false);
        }
        self.activate(&sps)?;
        // What waits for output goes out; then the pictures are forgotten.
        self.dpb.forget();
        self.emit();
        let max = 1u32 << sps.log2_max_frame_num;
        let before = (hdr.frame_num + max - 1) % max;
        self.dpb.poc = PocState {
            prev_msb: 0,
            prev_lsb: 0,
            prev_frame_num: before,
            prev_frame_num_offset: 0,
            prev_ref_frame_num: before,
        };
        self.synced = true;
        Ok(true)
    }

    /// Forget everything decoded: the next picture must be an IDR picture
    /// (parameter sets are kept).
    pub fn reset(&mut self) {
        self.drop_pictures();
        self.synced = false;
    }

    /// Every surface free again (pictures already read out are kept).
    fn drop_pictures(&mut self) {
        self.cur = None;
        let surfaces = self.session.as_ref().map_or(0, |s| s.surfaces.len());
        self.dpb.clear(surfaces);
    }

    /// The picture being assembled is given up: its surface is free.
    fn drop_current(&mut self) {
        if let Some(c) = self.cur.take() {
            self.dpb.give_back(c.surface);
        }
    }

    /// Read the pictures due for output (before their surfaces are used
    /// again).
    fn emit(&mut self) {
        if self.dpb.due.is_empty() {
            return;
        }
        if let Some(s) = self.session.as_ref() {
            let pics: Vec<Option<Picture>> = self
                .dpb
                .due
                .iter()
                .map(|&i| self.read(s.surfaces[i], &s.sps))
                .collect();
            self.unread += pics.iter().filter(|p| p.is_none()).count() as u32;
            self.out.extend(pics.into_iter().flatten());
        }
        self.dpb.read_done();
    }

    fn end_session(&mut self) {
        self.drop_pictures();
        if let Some(s) = self.session.take() {
            self.dev.destroy_context(s.context);
            self.dev.destroy_surfaces(&s.surfaces);
            self.dev.destroy_config(s.config);
        }
    }

    /// Decode a chunk of Annex B data (normally one access unit): the
    /// pictures that are ready, in output order.
    pub fn decode(&mut self, data: &[u8]) -> Result<Vec<Picture>, Error> {
        check_unit(data)?;
        let r = self.decode_nals(data);
        let unread = std::mem::take(&mut self.unread);
        match r {
            // Decoded, but nothing could be read off the GPU: a failure
            // (so that a stream it keeps happening to goes elsewhere).
            Ok(()) if unread > 0 && self.out.is_empty() => {
                Err(Error::Gpu("decoded pictures can't be read"))
            }
            Ok(()) => Ok(std::mem::take(&mut self.out)),
            Err(e) => {
                self.drop_current();
                if !matches!(e, Error::Unsupported(_)) {
                    // Pictures decoded before the error were still good.
                    self.synced = false;
                }
                let pics = std::mem::take(&mut self.out);
                if pics.is_empty() || matches!(e, Error::Unsupported(_)) {
                    Err(e)
                } else {
                    // Hand over what was decoded; the pictures after wait
                    // for the next keyframe (or I picture).
                    Ok(pics)
                }
            }
        }
    }

    fn decode_nals(&mut self, data: &[u8]) -> Result<(), Error> {
        for nal in split_annexb(data) {
            if nal[0] & 0x80 != 0 {
                continue;
            }
            let ty = nal[0] & 0x1f;
            match ty {
                1 | 5 => self.slice(nal)?,
                7 => {
                    self.finish_picture()?;
                    match parse_sps(&unescape(nal)) {
                        Ok(s) => {
                            let id = s.id as usize;
                            self.sps[id] = Some(s);
                        }
                        Err(ParseError::Unsupported(w)) => return Err(Error::Unsupported(w)),
                        Err(ParseError::Invalid) => {}
                    }
                }
                8 => {
                    self.finish_picture()?;
                    if let Some((id, rbsp)) = keep_pps(nal) {
                        self.pps[id] = rbsp;
                    }
                }
                2..=4 => return Err(Error::Unsupported("data partitioning")),
                14 | 15 | 20 => return Err(Error::Unsupported("SVC/MVC NAL units")),
                _ => {}
            }
        }
        self.finish_picture()
    }

    fn parse_pps(&self, id: u8) -> Result<Pps, Error> {
        let raw = self.pps[id as usize]
            .as_ref()
            .ok_or(Error::Broken("slice of an unknown PPS"))?;
        match parse_pps(raw, &|i| self.sps[i as usize].clone()) {
            Ok(p) => Ok(p),
            Err(ParseError::Unsupported(w)) => Err(Error::Unsupported(w)),
            Err(ParseError::Invalid) => Err(Error::Broken("bad PPS")),
        }
    }

    fn slice(&mut self, nal: &[u8]) -> Result<(), Error> {
        if nal.len() < 2 {
            return Ok(());
        }
        let idr = nal[0] & 0x1f == 5;
        let rbsp = unescape(nal);
        if !idr && !self.synced && !self.start_at_i_picture(&rbsp)? {
            // Joined mid-stream or after an error: wait for an IDR or an
            // I picture.
            return Ok(());
        }
        let pps_id = slice_pps_id(&rbsp).ok_or(Error::Broken("bad slice header"))?;
        let pps = self.parse_pps(pps_id)?;
        let sps = if idr {
            self.sps[pps.sps_id as usize]
                .clone()
                .ok_or(Error::Broken("slice of an unknown SPS"))?
        } else {
            match self.session.as_ref() {
                Some(s) if s.sps.id == pps.sps_id => s.sps.clone(),
                _ => return Err(Error::Broken("slice of another SPS")),
            }
        };
        let hdr = match parse_slice_header(&rbsp, &sps, &pps) {
            Ok(h) => h,
            Err(ParseError::Unsupported(w)) => return Err(Error::Unsupported(w)),
            Err(ParseError::Invalid) => return Err(Error::Broken("bad slice header")),
        };
        if hdr.redundant_pic_cnt > 0 {
            return Ok(());
        }
        if self.cur.as_ref().is_some_and(|c| {
            let last = &c.slices.last().expect("a slice").hdr;
            new_picture(last, &hdr)
        }) {
            self.finish_picture()?;
        }
        if self.cur.is_none() {
            if hdr.first_mb != 0 {
                return Err(Error::Broken("a picture without its first slice"));
            }
            self.start_picture(&hdr, &pps, &sps)?;
        } else if let Some(last) = self.cur.as_ref().and_then(|c| c.slices.last())
            && hdr.first_mb <= last.hdr.first_mb
        {
            // (A slice repeated or out of order: damage. Streams sent in
            // arbitrary slice order would keep failing, and go to OpenH264.)
            return Err(Error::Broken("slices out of order"));
        }
        if hdr.kind == SliceKind::B
            && let Some(s) = &self.session
            && !s.b_ok
        {
            return Err(Error::Unsupported("B pictures of unknown output order"));
        }
        let cur_poc = self.cur.as_ref().map_or(0, |c| c.top.min(c.bottom));
        let [l0, l1] = self.dpb.ref_lists(&hdr, &sps, cur_poc)?.map(|l| {
            l.iter()
                .map(|e| e.map_or(NO_PICTURE, |i| self.va_ref(&self.dpb.pics[i])))
                .collect::<Vec<_>>()
        });
        let cur = self.cur.as_mut().expect("a picture");
        cur.slices.push(Slice {
            hdr,
            nal: nal.to_vec(),
            l0,
            l1,
        });
        Ok(())
    }

    // ---- starting a picture

    fn start_picture(&mut self, hdr: &SliceHeader, pps: &Pps, sps: &Sps) -> Result<(), Error> {
        if hdr.idr() {
            self.activate(sps)?;
            self.synced = true;
        }
        let started = self.dpb.start(hdr, sps);
        self.emit();
        let started = started?;
        self.cur = Some(Current {
            first: hdr.clone(),
            pps: pps.clone(),
            surface: started.surface,
            top: started.top,
            bottom: started.bottom,
            frame_num_offset: started.frame_num_offset,
            slices: Vec::new(),
        });
        Ok(())
    }

    /// Make `sps` the active one (a new session when it differs).
    fn activate(&mut self, sps: &Sps) -> Result<(), Error> {
        if self.session.as_ref().is_some_and(|s| &s.sps == sps) {
            return Ok(());
        }
        if self.session.is_some() {
            self.dpb.flush();
            self.emit();
        }
        self.end_session();
        let profile = match sps.profile_idc {
            66 => PROFILE_CONSTRAINED_BASELINE,
            77 => PROFILE_MAIN,
            _ => PROFILE_HIGH,
        };
        let config = open_config(&self.dev, profile)
            .or_else(|| open_config(&self.dev, PROFILE_MAIN))
            .or_else(|| open_config(&self.dev, PROFILE_HIGH))
            .ok_or(Error::Unsupported("profile on this GPU"))?;
        let b_ok = sps.vui && sps.num_reorder_frames.is_some()
            || sps.profile_idc == 66
            || sps.poc_type == 2;
        let (reorder, count) = buffer_size(sps);
        let (w, h) = (sps.mb_width * 16, sps.mb_height * 16);
        let Some(surfaces) = self.dev.create_surface_list(RT_YUV420, w, h, count) else {
            self.dev.destroy_config(config);
            return Err(Error::Gpu("surfaces"));
        };
        let Some(context) = self.dev.create_context_over(config, w, h, &surfaces) else {
            self.dev.destroy_surfaces(&surfaces);
            self.dev.destroy_config(config);
            return Err(Error::Gpu("context"));
        };
        self.session = Some(Session {
            config,
            context,
            surfaces,
            sps: sps.clone(),
            b_ok,
        });
        self.dpb.clear(count);
        self.dpb.reorder = reorder;
        self.dpb.poc = PocState::default();
        Ok(())
    }

    // ---- reference lists

    /// An existing picture as libva names it ([`NO_PICTURE`] for one
    /// inferred for a gap, which a stream never refers to).
    fn va_ref(&self, p: &Pic) -> VaPicture {
        let s = self.session.as_ref().expect("session");
        let Some(surface) = p.surface else {
            return NO_PICTURE;
        };
        VaPicture {
            picture_id: s.surfaces[surface],
            frame_idx: p.long_idx.unwrap_or(p.frame_num),
            flags: if p.long_idx.is_some() {
                PIC_LONG
            } else {
                PIC_SHORT
            },
            top_poc: p.top,
            bottom_poc: p.bottom,
            reserved: [0; 4],
        }
    }

    // ---- decoding a picture

    fn finish_picture(&mut self) -> Result<(), Error> {
        let Some(cur) = self.cur.take() else {
            return Ok(());
        };
        if cur.slices.is_empty() {
            self.dpb.give_back(cur.surface);
            return Ok(());
        }
        if let Err(e) = self.render(&cur) {
            self.dpb.give_back(cur.surface);
            return Err(e);
        }
        let sps = self.session.as_ref().expect("session").sps.clone();
        let started = Started {
            top: cur.top,
            bottom: cur.bottom,
            frame_num_offset: cur.frame_num_offset,
            surface: cur.surface,
        };
        let stored = self.dpb.store(&cur.first, started, &sps);
        self.emit();
        stored
    }

    fn render(&self, cur: &Current) -> Result<(), Error> {
        let session = self.session.as_ref().expect("session");
        let sps = &session.sps;
        let pps = &cur.pps;
        let h = &cur.first;
        let surface = session.surfaces[cur.surface];
        let mut refs = [NO_PICTURE; 16];
        for (r, p) in refs
            .iter_mut()
            .zip(self.dpb.pics.iter().filter(|p| p.is_ref() && p.exists()))
        {
            *r = self.va_ref(p);
        }
        let seq_fields = 1u32 // chroma_format_idc 1
            | (sps.gaps_allowed as u32) << 3
            | 1 << 4 // frame_mbs_only_flag
            | (sps.direct_8x8_inference as u32) << 6
            | ((sps.level_idc >= 31) as u32) << 7
            | (sps.log2_max_frame_num - 4) << 8
            | (sps.poc_type as u32) << 12
            | (sps.log2_max_poc_lsb.saturating_sub(4)) << 14
            | (sps.delta_pic_order_always_zero as u32) << 18;
        let pic_fields = pps.cabac as u32
            | (pps.weighted_pred as u32) << 1
            | pps.weighted_bipred_idc << 2
            | (pps.transform_8x8 as u32) << 4
            | (pps.constrained_intra_pred as u32) << 6
            | (pps.bottom_field_pic_order as u32) << 7
            | (pps.deblocking_control as u32) << 8
            | (pps.redundant_pic_cnt_present as u32) << 9
            | ((h.nal_ref_idc != 0) as u32) << 10;
        let pic = PictureParameter {
            curr: VaPicture {
                picture_id: surface,
                frame_idx: h.frame_num,
                flags: if h.nal_ref_idc != 0 { PIC_SHORT } else { 0 },
                top_poc: cur.top,
                bottom_poc: cur.bottom,
                reserved: [0; 4],
            },
            refs,
            width_mbs_minus1: (sps.mb_width - 1) as u16,
            height_mbs_minus1: (sps.mb_height - 1) as u16,
            bit_depth_luma_minus8: 0,
            bit_depth_chroma_minus8: 0,
            num_ref_frames: sps.num_ref_frames as u8,
            seq_fields,
            num_slice_groups_minus1: 0,
            slice_group_map_type: 0,
            slice_group_change_rate_minus1: 0,
            pic_init_qp_minus26: pps.pic_init_qp_minus26 as i8,
            pic_init_qs_minus26: pps.pic_init_qs_minus26 as i8,
            chroma_qp_index_offset: pps.chroma_qp_index_offset as i8,
            second_chroma_qp_index_offset: pps.second_chroma_qp_index_offset as i8,
            pic_fields,
            frame_num: h.frame_num as u16,
            reserved: [0; 8],
        };
        let mut iq = IqMatrix {
            l4: [[0; 16]; 6],
            l8: [[0; 64]; 2],
            reserved: [0; 4],
        };
        for (dst, src) in iq.l4.iter_mut().zip(&pps.scaling.l4) {
            for (z, &v) in src.iter().enumerate() {
                dst[ZIGZAG_4X4[z] as usize] = v;
            }
        }
        for (dst, src) in iq.l8.iter_mut().zip(&pps.scaling.l8) {
            for (z, &v) in src.iter().enumerate() {
                dst[ZIGZAG_8X8[z] as usize] = v;
            }
        }
        let ctx = session.context;
        let mut bufs: Vec<u32> = Vec::with_capacity(2 + 2 * cur.slices.len());
        let made = (|| {
            bufs.push(self.dev.buffer(ctx, PICTURE_PARAMETER, &pic)?);
            bufs.push(self.dev.buffer(ctx, IQ_MATRIX, &iq)?);
            for s in &cur.slices {
                let sp = slice_parameter(s);
                bufs.push(self.dev.buffer(ctx, SLICE_PARAMETER, &sp)?);
                bufs.push(self.dev.bytes(ctx, SLICE_DATA, &s.nal)?);
            }
            Some(())
        })();
        let began = made.is_some() && self.dev.begin_picture(ctx, surface);
        let rendered = began && self.dev.render(ctx, &mut bufs);
        // A begun picture is always ended, so a failed render leaves the
        // context ready for the next one.
        let ended = began && self.dev.end_picture(ctx);
        let ok = rendered && ended && self.dev.sync(surface);
        for b in bufs {
            self.dev.destroy_buffer(b);
        }
        if ok {
            Ok(())
        } else {
            Err(Error::Gpu("decode"))
        }
    }

    /// The decoded surface as cropped I420.
    fn read(&self, surface: u32, sps: &Sps) -> Option<Picture> {
        let image = self.dev.derive_image(surface)?;
        let pic = self
            .dev
            .with_mapped(&image, |data| nv12_to_i420(&image, data, sps))
            .flatten();
        self.dev.destroy_image(image);
        pic
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        self.end_session();
    }
}

fn slice_parameter(s: &Slice) -> SliceParameter {
    let h = &s.hdr;
    let mut sp = SliceParameter {
        data_size: s.nal.len() as u32,
        data_offset: 0,
        data_flag: 0,
        data_bit_offset: h.data_bit_offset as u16,
        first_mb_in_slice: h.first_mb as u16,
        slice_type: match h.kind {
            SliceKind::P => 0,
            SliceKind::B => 1,
            SliceKind::I => 2,
        },
        direct_spatial_mv_pred_flag: h.direct_spatial as u8,
        num_ref_idx_l0_active_minus1: h.num_ref_idx[0].saturating_sub(1) as u8,
        num_ref_idx_l1_active_minus1: h.num_ref_idx[1].saturating_sub(1) as u8,
        cabac_init_idc: h.cabac_init_idc as u8,
        slice_qp_delta: h.slice_qp_delta as i8,
        disable_deblocking_filter_idc: h.disable_deblocking_filter_idc as u8,
        slice_alpha_c0_offset_div2: h.alpha_c0_offset_div2 as i8,
        slice_beta_offset_div2: h.beta_offset_div2 as i8,
        ref_pic_list0: [NO_PICTURE; 32],
        ref_pic_list1: [NO_PICTURE; 32],
        luma_log2_weight_denom: 0,
        chroma_log2_weight_denom: 0,
        luma_weight_l0_flag: 0,
        luma_weight_l0: [0; 32],
        luma_offset_l0: [0; 32],
        chroma_weight_l0_flag: 0,
        chroma_weight_l0: [[0; 2]; 32],
        chroma_offset_l0: [[0; 2]; 32],
        luma_weight_l1_flag: 0,
        luma_weight_l1: [0; 32],
        luma_offset_l1: [0; 32],
        chroma_weight_l1_flag: 0,
        chroma_weight_l1: [[0; 2]; 32],
        chroma_offset_l1: [[0; 2]; 32],
        reserved: [0; 4],
    };
    for (d, v) in sp.ref_pic_list0.iter_mut().zip(&s.l0) {
        *d = *v;
    }
    for (d, v) in sp.ref_pic_list1.iter_mut().zip(&s.l1) {
        *d = *v;
    }
    if let Some(w) = &h.weights {
        sp.luma_log2_weight_denom = w.luma_denom as u8;
        sp.chroma_log2_weight_denom = w.chroma_denom as u8;
        sp.luma_weight_l0_flag = w.luma_flag[0] as u8;
        sp.chroma_weight_l0_flag = w.chroma_flag[0] as u8;
        sp.luma_weight_l1_flag = w.luma_flag[1] as u8;
        sp.chroma_weight_l1_flag = w.chroma_flag[1] as u8;
        for (i, &(wt, o)) in w.luma[0].iter().enumerate().take(32) {
            sp.luma_weight_l0[i] = wt as i16;
            sp.luma_offset_l0[i] = o as i16;
        }
        for (i, c) in w.chroma[0].iter().enumerate().take(32) {
            for (k, &(wt, o)) in c.iter().enumerate() {
                sp.chroma_weight_l0[i][k] = wt as i16;
                sp.chroma_offset_l0[i][k] = o as i16;
            }
        }
        for (i, &(wt, o)) in w.luma[1].iter().enumerate().take(32) {
            sp.luma_weight_l1[i] = wt as i16;
            sp.luma_offset_l1[i] = o as i16;
        }
        for (i, c) in w.chroma[1].iter().enumerate().take(32) {
            for (k, &(wt, o)) in c.iter().enumerate() {
                sp.chroma_weight_l1[i][k] = wt as i16;
                sp.chroma_offset_l1[i][k] = o as i16;
            }
        }
    }
    sp
}

/// The surface's NV12 as cropped I420 planes.
fn nv12_to_i420(image: &Image, data: &[u8], sps: &Sps) -> Option<Picture> {
    if image.format.fourcc != fourcc(b"NV12") {
        return None;
    }
    let (w, h) = (sps.width() & !1, sps.height() & !1);
    let [left, _, top, _] = sps.crop.map(|c| c as usize);
    if w == 0 || h == 0 || (image.width as usize) < left + w || (image.height as usize) < top + h {
        return None;
    }
    let (y_off, y_pitch) = (image.offsets[0] as usize, image.pitches[0] as usize);
    let (c_off, c_pitch) = (image.offsets[1] as usize, image.pitches[1] as usize);
    // A row must fit its pitch (else rows would overlap).
    if y_pitch < left + w || c_pitch < left + w {
        return None;
    }
    let (cw, ch) = (w / 2, h / 2);
    let mut y = vec![0u8; w * h];
    for (row, dst) in y.chunks_exact_mut(w).enumerate() {
        let start = y_off + (top + row) * y_pitch + left;
        dst.copy_from_slice(data.get(start..start + w)?);
    }
    let mut u = vec![0u8; cw * ch];
    let mut v = vec![0u8; cw * ch];
    for row in 0..ch {
        let start = c_off + (top / 2 + row) * c_pitch + left;
        let src = data.get(start..start + cw * 2)?;
        let (ur, vr) = (
            &mut u[row * cw..(row + 1) * cw],
            &mut v[row * cw..(row + 1) * cw],
        );
        for ((uo, vo), p) in ur.iter_mut().zip(vr.iter_mut()).zip(src.as_chunks::<2>().0) {
            *uo = p[0];
            *vo = p[1];
        }
    }
    Some(Picture {
        width: w,
        height: h,
        y,
        u,
        v,
    })
}

/// The bitstream parsers a received stream reaches before anything goes
/// to the GPU (the parameter sets and slice headers, as `decode` keeps and
/// reads them), for the fuzzers in `fuzz/` only (the `fuzzing` feature;
/// never in a normal build).
#[cfg(feature = "fuzzing")]
#[cfg_attr(ost_coverage, coverage(off))]
#[doc(hidden)]
pub mod fuzzing {
    use super::*;

    /// An Annex B stream: each SPS and PPS kept by its id, each slice's
    /// header parsed against the parameter sets it names, and each
    /// picture's first slice run through the picture buffer (order counts,
    /// reference lists, marking, output) as the decoder would, with no
    /// surface lost or used twice.
    pub fn headers(data: &[u8]) {
        let mut sps: Vec<Option<Sps>> = vec![None; 32];
        let mut pps: Vec<Option<Vec<u8>>> = vec![None; 256];
        let mut stream: Option<(Sps, Dpb, usize)> = None;
        for nal in split_annexb(data) {
            let rbsp = unescape(nal);
            match nal[0] & 0x1f {
                7 => {
                    if let Ok(s) = parse_sps(&rbsp) {
                        let id = s.id as usize;
                        sps[id] = Some(s);
                    }
                }
                8 => {
                    if let Some((id, kept)) = keep_pps(nal) {
                        // What is kept is bounded, whatever the NAL unit.
                        assert!(kept.as_ref().is_none_or(|k| k.len() <= MAX_PPS_NAL));
                        pps[id] = kept;
                    }
                }
                1 | 5 => {
                    let Some(raw) = slice_pps_id(&rbsp).and_then(|id| pps[id as usize].as_ref())
                    else {
                        continue;
                    };
                    let Ok(p) = parse_pps(raw, &|i| sps[i as usize].clone()) else {
                        continue;
                    };
                    let Some(s) = &sps[p.sps_id as usize] else {
                        continue;
                    };
                    let Ok(h) = parse_slice_header(&rbsp, s, &p) else {
                        continue;
                    };
                    if h.first_mb != 0 || h.redundant_pic_cnt > 0 {
                        continue;
                    }
                    // A new SPS takes effect at an IDR picture.
                    if stream.as_ref().is_none_or(|(a, ..)| a != s) {
                        if !h.idr() {
                            continue;
                        }
                        let (dpb, count) = Dpb::for_stream(s);
                        stream = Some((s.clone(), dpb, count));
                    }
                    let (active, dpb, count) = stream.as_mut().expect("a stream");
                    let _ = dpb.simulate(&h, active);
                    assert!(dpb.surfaces_accounted(*count), "a surface lost");
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
#[path = "vaapi_h264_dec_tests.rs"]
mod tests;
