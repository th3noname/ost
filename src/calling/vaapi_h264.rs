// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! H.264 encoded on the GPU (VA-API), as browsers encode a call's video
//! where the graphics chip can: the CPU only copies each frame in, and the
//! chip's encoder does motion search, transform and entropy coding.
//!
//! Constrained baseline, CBR, one reference frame (the last), no B
//! frames: what WebRTC peers decode everywhere, at the lowest latency.
//! The driver writes each slice (with its header); the sequence and
//! picture parameter sets are written here, since drivers don't write
//! them, and go before every IDR, as OpenH264 sends them.
//!
//! The driver's full encoder (EncSlice) is used where it has one, else its
//! low-power one (EncSliceLP, Intel's VDEnc: on recent Intel chips the
//! only one).
//!
//! Off by default: opt-in with `OST_VAAPI_ENCODE=1` (see [`enabled`]) until
//! it has been seen working on real hardware. The one Intel chip measured
//! (CometLake, iHD 26.1.2, 2026-12-18) offers EncSliceLP with constant QP
//! only, no CBR (its bitrate control needs the HuC firmware, which i915
//! doesn't load there by default), so it never got a config.
//!
//! codec::H264Encoder uses this when the GPU has an encoder and falls back
//! to OpenH264 when it hasn't, or when a frame fails to encode.
//!
//! Struct layouts follow libva 2.x's va.h and va_enc_h264.h.

use std::ffi::c_int;

use super::vaapi::{ATTRIB_RT_FORMAT, ConfigAttrib, Device, Image, Plain, RT_YUV420};
use super::vaapi::{fourcc, plain_struct};

const PROFILE_CONSTRAINED_BASELINE: c_int = 13;
const ENTRYPOINT_ENC_SLICE: c_int = 6;
/// The low-power encoder (Intel's VDEnc, ffmpeg's `low_power=1`): for
/// H.264 the only one Intel's iHD driver offers from Gen9.5 (CometLake
/// measured, 2026-12-17) on.
const ENTRYPOINT_ENC_SLICE_LP: c_int = 8;
/// The encoders tried, in turn, and their names for the log.
const ENTRYPOINTS: [(c_int, &str); 2] = [
    (ENTRYPOINT_ENC_SLICE, "EncSlice"),
    (ENTRYPOINT_ENC_SLICE_LP, "EncSliceLP"),
];
const ATTRIB_RATE_CONTROL: c_int = 5;
const RC_CBR: u32 = 0x2;

const CODED: c_int = 21;
const SEQUENCE_PARAMETER: c_int = 22;
const PICTURE_PARAMETER: c_int = 23;
const SLICE_PARAMETER: c_int = 24;
const MISC_PARAMETER: c_int = 27;
const MISC_FRAME_RATE: u32 = 0;
const MISC_RATE_CONTROL: u32 = 1;
const MISC_MAX_FRAME_SIZE: u32 = 4;
const MISC_HRD: u32 = 5;

const PICTURE_INVALID: u32 = 0x1;
const PICTURE_SHORT_TERM_REFERENCE: u32 = 0x8;
const INVALID_SURFACE: u32 = 0xffff_ffff;
const SLICE_P: u8 = 0;
const SLICE_I: u8 = 2;

/// frame_num counts modulo 2^8 (log2_max_frame_num_minus4 = 4).
const LOG2_MAX_FRAME_NUM: u32 = 8;
/// The QP the rate control starts a stream at.
const INITIAL_QP: u8 = 26;
/// The largest frame, in average frames: a keyframe is held to this so
/// it doesn't hold up the frames after it on the wire.
const MAX_FRAME: u32 = 4;
/// The largest frame H.264's levels take (level 5.2's MaxFS, 16x16
/// macroblocks): larger sizes are left to OpenH264.
const MAX_FS: u32 = 36864;

plain_struct! {
    #[derive(Clone, Copy)]
    struct Picture {
        id: u32,
        frame_idx: u32,
        flags: u32,
        top_order: i32,
        bottom_order: i32,
        reserved: [u32; 4],
    }
}

impl Picture {
    const NONE: Picture = Picture {
        id: INVALID_SURFACE,
        frame_idx: 0,
        flags: PICTURE_INVALID,
        top_order: 0,
        bottom_order: 0,
        reserved: [0; 4],
    };
}

plain_struct! {
    struct SequenceParameter {
        seq_parameter_set_id: u8,
        level_idc: u8,
        intra_period: u32,
        intra_idr_period: u32,
        ip_period: u32,
        bits_per_second: u32,
        max_num_ref_frames: u32,
        width_in_mbs: u16,
        height_in_mbs: u16,
        seq_fields: u32,
        bit_depth_luma_minus8: u8,
        bit_depth_chroma_minus8: u8,
        num_ref_frames_in_pic_order_cnt_cycle: u8,
        offset_for_non_ref_pic: i32,
        offset_for_top_to_bottom_field: i32,
        offset_for_ref_frame: [i32; 256],
        frame_cropping_flag: u8,
        crop: [u32; 4],
        vui_parameters_present_flag: u8,
        vui_fields: u32,
        aspect_ratio_idc: u8,
        sar_width: u32,
        sar_height: u32,
        num_units_in_tick: u32,
        time_scale: u32,
        reserved: [u32; 4],
    }
}

plain_struct! {
    struct PictureParameter {
        current: Picture,
        references: [Picture; 16],
        coded_buf: u32,
        pic_parameter_set_id: u8,
        seq_parameter_set_id: u8,
        last_picture: u8,
        frame_num: u16,
        pic_init_qp: u8,
        num_ref_idx_l0_active_minus1: u8,
        num_ref_idx_l1_active_minus1: u8,
        chroma_qp_index_offset: i8,
        second_chroma_qp_index_offset: i8,
        pic_fields: u32,
        reserved: [u32; 4],
    }
}

plain_struct! {
    struct SliceParameter {
        macroblock_address: u32,
        num_macroblocks: u32,
        macroblock_info: u32,
        slice_type: u8,
        pic_parameter_set_id: u8,
        idr_pic_id: u16,
        pic_order_cnt_lsb: u16,
        delta_pic_order_cnt_bottom: i32,
        delta_pic_order_cnt: [i32; 2],
        direct_spatial_mv_pred_flag: u8,
        num_ref_idx_active_override_flag: u8,
        num_ref_idx_l0_active_minus1: u8,
        num_ref_idx_l1_active_minus1: u8,
        ref_pic_list0: [Picture; 32],
        ref_pic_list1: [Picture; 32],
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
        cabac_init_idc: u8,
        slice_qp_delta: i8,
        disable_deblocking_filter_idc: u8,
        slice_alpha_c0_offset_div2: i8,
        slice_beta_offset_div2: i8,
        reserved: [u32; 4],
    }
}

/// A misc parameter buffer: its type, then the parameters.
#[repr(C)]
struct Misc<T> {
    kind: u32,
    data: T,
}

plain_struct! {
    struct RateControl {
        bits_per_second: u32,
        target_percentage: u32,
        window_size: u32,
        initial_qp: u32,
        min_qp: u32,
        basic_unit_size: u32,
        rc_flags: u32,
        icq_quality_factor: u32,
        max_qp: u32,
        quality_factor: u32,
        target_frame_size: u32,
        reserved: [u32; 4],
    }
}

#[repr(C)]
struct FrameRate {
    framerate: u32,
    flags: u32,
    reserved: [u32; 4],
}

#[repr(C)]
struct Hrd {
    initial_buffer_fullness: u32,
    buffer_size: u32,
    reserved: [u32; 4],
}

#[repr(C)]
struct MaxFrameSize {
    /// (Deprecated in libva: the misc buffer's own type is what counts.)
    kind: u32,
    /// In bits.
    max_frame_size: u32,
    reserved: [u32; 4],
}

/// An H.264 encoder on the GPU.
pub struct Encoder {
    dev: Device,
    config: u32,
    /// The entry point the config is for (see ENTRYPOINTS).
    entrypoint: &'static str,
    context: u32,
    /// The surface each frame is copied into.
    input: u32,
    /// Reconstructed frames: the one being made and the reference.
    recon: [u32; 2],
    coded: u32,
    /// Its size in bytes.
    coded_size: usize,
    width: u32,
    height: u32,
    fps: u32,
    kbps: u32,
    /// The stream's level_idc, taking the frame size, rate and PLANNED_KBPS
    /// (LEVEL_1B: level 1b).
    level: u8,
    keyframe_every: u32,
    /// Frames since the last IDR (that frame is 0).
    since_idr: u32,
    idrs: u16,
    /// Which of `recon` the next frame is made in.
    current: usize,
    keyframe_next: bool,
    rate_changed: bool,
    sps: Vec<u8>,
    pps: Vec<u8>,
}

impl Encoder {
    /// An encoder for `width` x `height` I420 frames (both even) at `fps`,
    /// `kbps`, an IDR every `keyframe_every` frames (0: only the first),
    /// for a peer that takes at most `max_kbps` (its level's bitrate, or
    /// u32::MAX). None when there's no GPU encoder (or VA-API is turned
    /// off).
    pub fn new(
        width: u32,
        height: u32,
        fps: u32,
        kbps: u32,
        keyframe_every: u32,
        max_kbps: u32,
    ) -> Option<Self> {
        if width == 0
            || height == 0
            || width % 2 == 1
            || height % 2 == 1
            || width.div_ceil(16).saturating_mul(height.div_ceil(16)) > MAX_FS
        {
            return None;
        }
        let dev = Device::open(|d| {
            let c = config(d);
            if let Some((c, _)) = c {
                d.destroy_config(c);
            }
            c.is_some()
        })?;
        let (config, entrypoint) = config(&dev)?;
        // (From here on, Drop frees what was made: ids still 0 aren't.)
        let mut e = Encoder {
            dev,
            config,
            entrypoint,
            context: 0,
            input: 0,
            recon: [0; 2],
            coded: 0,
            coded_size: 0,
            width,
            height,
            fps: fps.max(1),
            kbps: kbps.max(1),
            level: stream_level(width, height, fps.max(1), kbps, max_kbps),
            keyframe_every: if keyframe_every == 0 {
                u32::MAX
            } else {
                keyframe_every
            },
            since_idr: 0,
            idrs: 0,
            current: 0,
            keyframe_next: true,
            rate_changed: false,
            sps: Vec::new(),
            pps: Vec::new(),
        };
        e.input = e.dev.create_surfaces::<1>(RT_YUV420, width, height)?[0];
        let recon = e.dev.create_surfaces::<2>(RT_YUV420, width, height)?;
        e.recon = recon;
        e.context = e.dev.create_context_over(config, width, height, &recon)?;
        // Room for a frame no smaller than its raw size, and headers.
        let size = (width as usize * height as usize * 3 / 2) + (64 << 10);
        e.coded = e.dev.alloc(e.context, CODED, size)?;
        e.coded_size = size;
        e.sps = nal(0x67, &sps(width, height, e.level));
        e.pps = nal(0x68, &pps());
        tracing::info!(entrypoint, width, height, "VA-API H.264 encoder");
        Some(e)
    }

    /// The VA-API entry point encoding: EncSlice or EncSliceLP.
    pub fn entrypoint(&self) -> &'static str {
        self.entrypoint
    }

    /// Change the target bitrate from the next frame on (no keyframe).
    pub fn set_bitrate(&mut self, kbps: u32) {
        // No more than the stream's level takes.
        let kbps = kbps.clamp(1, level_kbps(self.level));
        if kbps != self.kbps {
            self.kbps = kbps;
            self.rate_changed = true;
        }
    }

    /// Make the next frame an IDR.
    pub fn force_keyframe(&mut self) {
        self.keyframe_next = true;
    }

    /// Encode an I420 frame: its NAL units, without start codes (SPS and
    /// PPS first on an IDR). None if the GPU failed it.
    pub fn encode(&mut self, i420: &[u8]) -> Option<Vec<Vec<u8>>> {
        let (w, h) = (self.width as usize, self.height as usize);
        if i420.len() < w * h * 3 / 2 {
            return None;
        }
        self.upload(i420)?;

        let idr = self.keyframe_next || self.since_idr >= self.keyframe_every;
        if idr {
            self.since_idr = 0;
            self.keyframe_next = false;
        }
        let mut bufs = Vec::with_capacity(6);
        let made = self.parameters(idr, &mut bufs);
        let (ctx, input) = (self.context, self.input);
        let began = made.is_some() && self.dev.begin_picture(ctx, input);
        let rendered = !began || self.dev.render(ctx, &mut bufs);
        // A begun picture is always ended, so the context isn't left in
        // the middle of one (it is destroyed on the way to OpenH264).
        let ended = !began || self.dev.end_picture(ctx);
        let synced = !(began && rendered && ended) || self.dev.sync(input);
        let encoded = began && rendered && ended && synced;
        if !encoded {
            // What failed, for drivers other than the one measured on.
            tracing::debug!(
                parameters = made.is_some(),
                began,
                render = rendered,
                end = ended,
                sync = synced,
                "VA-API H.264: frame failed"
            );
        }
        for b in bufs {
            self.dev.destroy_buffer(b);
        }
        if !encoded {
            return None;
        }
        let stream = self.dev.read_coded(self.coded, self.coded_size)?;

        let mut nals = Vec::new();
        if idr {
            self.idrs = self.idrs.wrapping_add(1);
            nals.push(self.sps.clone());
            nals.push(self.pps.clone());
        }
        nals.extend(slices(&stream));
        self.since_idr = self.since_idr.saturating_add(1);
        self.current ^= 1;
        Some(nals)
    }

    /// Copy the I420 frame into the input surface (NV12).
    fn upload(&self, i420: &[u8]) -> Option<()> {
        let (w, h) = (self.width as usize, self.height as usize);
        let image = self.dev.derive_image(self.input)?;
        let done = image.format.fourcc == fourcc(b"NV12")
            && self
                .dev
                .with_mapped_mut(&image, |data| {
                    write_nv12(&image, data, i420, w, h).is_some()
                })
                .unwrap_or(false);
        self.dev.destroy_image(image);
        done.then_some(())
    }

    /// The parameter buffers of the next frame, made into `bufs`.
    fn parameters(&mut self, idr: bool, bufs: &mut Vec<u32>) -> Option<()> {
        let state = FrameState {
            width: self.width,
            height: self.height,
            fps: self.fps,
            kbps: self.kbps,
            level: self.level,
            keyframe_every: self.keyframe_every,
            since_idr: self.since_idr,
            idrs: self.idrs,
            recon: self.recon[self.current],
            reference: self.recon[self.current ^ 1],
            coded: self.coded,
        };
        let p = frame_parameters(&state, idr, self.rate_changed);
        let ctx = self.context;
        if let Some((seq, rate)) = &p.sequence {
            bufs.push(self.dev.buffer(ctx, SEQUENCE_PARAMETER, seq)?);
            bufs.push(self.dev.buffer(ctx, MISC_PARAMETER, rate)?);
        }
        if let Some((rc, hrd, max)) = &p.rate {
            self.rate_changed = false;
            bufs.push(self.dev.buffer(ctx, MISC_PARAMETER, rc)?);
            bufs.push(self.dev.buffer(ctx, MISC_PARAMETER, hrd)?);
            bufs.push(self.dev.buffer(ctx, MISC_PARAMETER, max)?);
        }
        bufs.push(self.dev.buffer(ctx, PICTURE_PARAMETER, &p.picture)?);
        bufs.push(self.dev.buffer(ctx, SLICE_PARAMETER, &p.slice)?);
        Some(())
    }
}

/// The stream's state a frame's parameters are made from.
struct FrameState {
    width: u32,
    height: u32,
    fps: u32,
    kbps: u32,
    level: u8,
    keyframe_every: u32,
    since_idr: u32,
    idrs: u16,
    /// The surface the frame is made in, the one its reference is in.
    recon: u32,
    reference: u32,
    coded: u32,
}

/// The parameter buffers of a frame, in the order they are given to the
/// driver: the sequence and frame rate (on an IDR picture), the rate
/// control, its HRD buffer and largest frame (on an IDR picture or a new
/// rate), then the picture and its one slice.
struct FrameParameters {
    sequence: Option<(SequenceParameter, Misc<FrameRate>)>,
    rate: Option<(Misc<RateControl>, Misc<Hrd>, Misc<MaxFrameSize>)>,
    picture: PictureParameter,
    slice: SliceParameter,
}

/// What the next frame's parameter buffers hold (see [`FrameParameters`]),
/// from the stream's state `s`: an IDR picture if `idr`, the rate control
/// again if `idr` or `rate_changed`.
fn frame_parameters(s: &FrameState, idr: bool, rate_changed: bool) -> FrameParameters {
    let bps = s.kbps.saturating_mul(1000);
    let (mbw, mbh) = (s.width.div_ceil(16), s.height.div_ceil(16));
    let mut sequence = None;
    if idr {
        let mut seq = SequenceParameter::zeroed();
        seq.level_idc = wire_level(s.level).0;
        seq.intra_period = s.keyframe_every;
        seq.intra_idr_period = s.keyframe_every;
        seq.ip_period = 1;
        seq.bits_per_second = bps;
        seq.max_num_ref_frames = 1;
        seq.width_in_mbs = mbw as u16;
        seq.height_in_mbs = mbh as u16;
        // chroma_format_idc 1 (4:2:0), frame_mbs_only, direct_8x8,
        // log2_max_frame_num_minus4, pic_order_cnt_type 2.
        seq.seq_fields = 1 | 1 << 2 | 1 << 5 | (LOG2_MAX_FRAME_NUM - 4) << 6 | 2 << 10;
        if mbw * 16 != s.width || mbh * 16 != s.height {
            seq.frame_cropping_flag = 1;
            seq.crop = [0, (mbw * 16 - s.width) / 2, 0, (mbh * 16 - s.height) / 2];
        }
        let rate = Misc {
            kind: MISC_FRAME_RATE,
            data: FrameRate {
                framerate: s.fps,
                flags: 0,
                reserved: [0; 4],
            },
        };
        sequence = Some((seq, rate));
    }
    let mut rate = None;
    if idr || rate_changed {
        let mut rc = RateControl::zeroed();
        rc.bits_per_second = bps;
        rc.target_percentage = 100;
        rc.window_size = 1000;
        rc.initial_qp = INITIAL_QP as u32;
        rc.min_qp = 10;
        rc.max_qp = 51;
        // disable_frame_skip: every frame is sent.
        rc.rc_flags = 1 << 1;
        let rc = Misc {
            kind: MISC_RATE_CONTROL,
            data: rc,
        };
        // A quarter second's bits of buffer: a keyframe can't burst
        // far above the rate (and hold up the frames after it).
        let hrd = Misc {
            kind: MISC_HRD,
            data: Hrd {
                initial_buffer_fullness: bps / 8,
                buffer_size: bps / 4,
                reserved: [0; 4],
            },
        };
        let max = Misc {
            kind: MISC_MAX_FRAME_SIZE,
            data: MaxFrameSize {
                kind: MISC_MAX_FRAME_SIZE,
                max_frame_size: (bps / s.fps).saturating_mul(MAX_FRAME),
                reserved: [0; 4],
            },
        };
        rate = Some((rc, hrd, max));
    }

    let frame_num = s.since_idr % (1 << LOG2_MAX_FRAME_NUM);
    let order = (s.since_idr.wrapping_mul(2) & 0x7fff_ffff) as i32;
    let reference = (!idr).then(|| Picture {
        id: s.reference,
        frame_idx: frame_num.wrapping_sub(1) % (1 << LOG2_MAX_FRAME_NUM),
        flags: PICTURE_SHORT_TERM_REFERENCE,
        top_order: order.saturating_sub(2),
        bottom_order: 0,
        reserved: [0; 4],
    });

    let mut pic = PictureParameter::zeroed();
    pic.current = Picture {
        id: s.recon,
        frame_idx: frame_num,
        flags: 0,
        top_order: order,
        bottom_order: 0,
        reserved: [0; 4],
    };
    pic.references = [Picture::NONE; 16];
    if let Some(r) = reference {
        pic.references[0] = r;
    }
    pic.coded_buf = s.coded;
    pic.frame_num = frame_num as u16;
    pic.pic_init_qp = INITIAL_QP;
    // idr_pic_flag, reference_pic_flag 1,
    // deblocking_filter_control_present_flag.
    pic.pic_fields = u32::from(idr) | 1 << 1 | 1 << 9;

    let mut slice = SliceParameter::zeroed();
    slice.num_macroblocks = mbw * mbh;
    slice.macroblock_info = INVALID_SURFACE;
    slice.slice_type = if idr { SLICE_I } else { SLICE_P };
    slice.idr_pic_id = s.idrs;
    slice.ref_pic_list0 = [Picture::NONE; 32];
    slice.ref_pic_list1 = [Picture::NONE; 32];
    if let Some(r) = reference {
        slice.ref_pic_list0[0] = r;
    }
    FrameParameters {
        sequence,
        rate,
        picture: pic,
        slice,
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        if self.coded != 0 {
            self.dev.destroy_buffer(self.coded);
        }
        if self.context != 0 {
            self.dev.destroy_context(self.context);
        }
        if self.recon[0] != 0 {
            self.dev.destroy_surfaces(&self.recon);
        }
        if self.input != 0 {
            self.dev.destroy_surface(self.input);
        }
        self.dev.destroy_config(self.config);
    }
}

/// Whether calls may encode on the GPU: opt-in with `OST_VAAPI_ENCODE=1`
/// (and not `OST_VAAPI=0`, which `Device::open` honours), as received
/// streams' GPU decoding is with `OST_VAAPI_DECODE=1`. OpenH264 encodes
/// otherwise.
pub fn enabled() -> bool {
    encode_opted_in(std::env::var("OST_VAAPI_ENCODE").ok().as_deref())
}

fn encode_opted_in(v: Option<&str>) -> bool {
    v == Some("1")
}

/// An encoder config: constrained baseline, CBR, 4:2:0, on the first
/// entry point the driver takes (and its name).
fn config(d: &Device) -> Option<(u32, &'static str)> {
    first_config(|entrypoint| {
        let mut attribs = [
            ConfigAttrib {
                kind: ATTRIB_RT_FORMAT,
                value: RT_YUV420,
            },
            ConfigAttrib {
                kind: ATTRIB_RATE_CONTROL,
                value: RC_CBR,
            },
        ];
        d.config(PROFILE_CONSTRAINED_BASELINE, entrypoint, &mut attribs)
    })
}

/// The first of ENTRYPOINTS `make` makes a config for: the full encoder
/// where there is one, else the low-power one.
fn first_config(mut make: impl FnMut(c_int) -> Option<u32>) -> Option<(u32, &'static str)> {
    ENTRYPOINTS
        .iter()
        .find_map(|&(entrypoint, name)| make(entrypoint).map(|c| (c, name)))
}

/// The slices of a coded frame: a driver that writes its own SPS and PPS
/// (iHD's low-power encoder does when no packed headers are given) would
/// otherwise send a second set next to ours, which the slices were made
/// for.
fn slices(stream: &[u8]) -> Vec<Vec<u8>> {
    nal_units(stream)
        .into_iter()
        .filter(|n| !matches!(n[0] & 0x1f, 7 | 8))
        .collect()
}

/// I420 into a mapped NV12 image (luma rows, then interleaved chroma).
fn write_nv12(image: &Image, data: &mut [u8], i420: &[u8], w: usize, h: usize) -> Option<()> {
    let (cw, ch) = (w / 2, h / 2);
    if w == 0 || h == 0 || i420.len() < w * h + 2 * cw * ch {
        return None;
    }
    let (y, c) = i420.split_at(w * h);
    let (u, v) = c.split_at(cw * ch);
    let (y_off, y_pitch) = (image.offsets[0] as usize, image.pitches[0] as usize);
    let (c_off, c_pitch) = (image.offsets[1] as usize, image.pitches[1] as usize);
    if y_pitch < w || c_pitch < w {
        return None;
    }
    let luma = data.get_mut(y_off..y_off.checked_add(y_pitch * (h - 1) + w)?)?;
    for (dst, src) in luma.chunks_mut(y_pitch).zip(y.chunks_exact(w)) {
        dst[..w].copy_from_slice(src);
    }
    let chroma = data.get_mut(c_off..c_off.checked_add(c_pitch * (ch - 1) + w)?)?;
    for ((dst, u), v) in chroma
        .chunks_mut(c_pitch)
        .zip(u.chunks_exact(cw))
        .zip(v.chunks_exact(cw))
    {
        for ((pair, &u), &v) in dst[..w].as_chunks_mut::<2>().0.iter_mut().zip(u).zip(v) {
            *pair = [u, v];
        }
    }
    Some(())
}

/// Level 1b in [`LEVELS`] and an encoder's level: 9, as the High profiles
/// write it. Baseline writes it as 1.1's level_idc with constraint_set3
/// ([`wire_level`]).
const LEVEL_1B: u8 = 9;

/// The level_idc and constraint_set3_flag a Baseline SPS writes for
/// `level` (A.3.1: level 1b is level_idc 11 with constraint_set3).
fn wire_level(level: u8) -> (u8, bool) {
    match level {
        LEVEL_1B => (11, true),
        l => (l, false),
    }
}

/// The levels (A.3.1, table A-1): MaxFS, MaxMBPS, MaxBR (kbit/s, for the
/// baseline profiles) and level_idc ([`LEVEL_1B`] for 1b), lowest first.
const LEVELS: [(u32, u32, u32, u8); 17] = [
    (99, 1485, 64, 10),
    (99, 1485, 128, LEVEL_1B),
    (396, 3000, 192, 11),
    (396, 6000, 384, 12),
    (396, 11880, 768, 13),
    (396, 11880, 2000, 20),
    (792, 19800, 4000, 21),
    (1620, 20250, 4000, 22),
    (1620, 40500, 10000, 30),
    (3600, 108000, 14000, 31),
    (5120, 216000, 20000, 32),
    (8192, 245760, 20000, 40),
    (8192, 245760, 50000, 41),
    (8704, 522240, 50000, 42),
    (22080, 589824, 135000, 50),
    (36864, 983040, 240000, 51),
    (36864, 2073600, 240000, 52),
];

/// The most the sender asks the encoder for (its own limit on a bitrate):
/// the level is chosen to take it, so a later `set_bitrate` never goes
/// past what the stream's level allows.
const PLANNED_KBPS: u32 = 4000;

/// The lowest level that takes a frame `w` x `h` macroblocks at `fps` and
/// `kbps`: its area, and each side, which A.3.1 holds to sqrt(8 * MaxFS)
/// (a 1280x128 window is 640 macroblocks, within 2.1's 792, but 80 wide,
/// past its 79).
fn level(w: u32, h: u32, fps: u32, kbps: u32) -> u8 {
    let mbs = w.saturating_mul(h);
    let rate = mbs.saturating_mul(fps);
    let side = w.max(h).saturating_mul(w.max(h));
    LEVELS
        .iter()
        .find(|&&(fs, mbps, br, _)| {
            mbs <= fs && side <= fs.saturating_mul(8) && rate <= mbps && kbps <= br
        })
        .map_or(52, |l| l.3)
}

/// The level a stream starts at: one that takes the frame at `fps`, and
/// the bitrate the sender may go up to (PLANNED_KBPS), but no more than
/// the peer takes (`max_kbps`): a peer at level 1.3 isn't sent a level 2.1
/// stream for a rate it would never be sent.
fn stream_level(width: u32, height: u32, fps: u32, kbps: u32, max_kbps: u32) -> u8 {
    let planned = PLANNED_KBPS.min(max_kbps).max(kbps);
    level(width.div_ceil(16), height.div_ceil(16), fps, planned)
}

/// The bitrate (kbit/s) `level_idc` takes.
fn level_kbps(level_idc: u8) -> u32 {
    LEVELS
        .iter()
        .find(|l| l.3 == level_idc)
        .map_or(u32::MAX, |l| l.2)
}

/// Bits written MSB first, as H.264's syntax has them.
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    byte: u8,
    used: u32,
}

impl Bits {
    /// `n` bits of `v`.
    fn u(&mut self, n: u32, v: u32) {
        for i in (0..n).rev() {
            self.byte = self.byte << 1 | (v >> i & 1) as u8;
            self.used += 1;
            if self.used == 8 {
                self.out.push(self.byte);
                (self.byte, self.used) = (0, 0);
            }
        }
    }

    fn flag(&mut self, f: bool) {
        self.u(1, u32::from(f));
    }

    /// ue(v): Exp-Golomb.
    fn ue(&mut self, v: u32) {
        let x = u64::from(v) + 1;
        let len = 64 - x.leading_zeros();
        self.u(len - 1, 0);
        for i in (0..len).rev() {
            self.u(1, (x >> i & 1) as u32);
        }
    }

    /// se(v): signed Exp-Golomb.
    fn se(&mut self, v: i32) {
        let m = if v > 0 {
            2 * v.unsigned_abs() - 1
        } else {
            2 * v.unsigned_abs()
        };
        self.ue(m);
    }

    /// rbsp_trailing_bits: a 1, then zeros to the byte.
    fn finish(mut self) -> Vec<u8> {
        self.u(1, 1);
        while self.used != 0 {
            self.u(1, 0);
        }
        self.out
    }
}

/// The sequence parameter set (7.3.2.1.1) the driver's slices fit.
fn sps(width: u32, height: u32, level_idc: u8) -> Vec<u8> {
    let (mbw, mbh) = (width.div_ceil(16), height.div_ceil(16));
    let mut b = Bits::default();
    b.u(8, 66); // profile_idc: baseline
    // constraint_set0 and set1: constrained baseline; set3 with level
    // 1.1's number: level 1b.
    let (level_idc, set3) = wire_level(level_idc);
    b.u(8, 0b1100_0000 | if set3 { 0b0001_0000 } else { 0 });
    b.u(8, u32::from(level_idc));
    b.ue(0); // seq_parameter_set_id
    b.ue(LOG2_MAX_FRAME_NUM - 4);
    b.ue(2); // pic_order_cnt_type
    b.ue(1); // max_num_ref_frames
    b.flag(false); // gaps_in_frame_num_value_allowed_flag
    b.ue(mbw - 1);
    b.ue(mbh - 1);
    b.flag(true); // frame_mbs_only_flag
    b.flag(true); // direct_8x8_inference_flag
    let crop = (mbw * 16 - width, mbh * 16 - height);
    b.flag(crop != (0, 0));
    if crop != (0, 0) {
        // In 4:2:0's units of two samples: left, right, top, bottom.
        b.ue(0);
        b.ue(crop.0 / 2);
        b.ue(0);
        b.ue(crop.1 / 2);
    }
    b.flag(true); // vui_parameters_present_flag
    b.flag(false); // aspect_ratio_info_present_flag
    b.flag(false); // overscan_info_present_flag
    b.flag(false); // video_signal_type_present_flag
    b.flag(false); // chroma_loc_info_present_flag
    b.flag(false); // timing_info_present_flag
    b.flag(false); // nal_hrd_parameters_present_flag
    b.flag(false); // vcl_hrd_parameters_present_flag
    b.flag(false); // pic_struct_present_flag
    // bitstream_restriction: no reordering, one frame buffered, so a
    // decoder shows each frame as soon as it's decoded.
    b.flag(true);
    b.flag(true); // motion_vectors_over_pic_boundaries_flag
    b.ue(0); // max_bytes_per_pic_denom
    b.ue(0); // max_bits_per_mb_denom
    b.ue(15); // log2_max_mv_length_horizontal
    b.ue(15); // log2_max_mv_length_vertical
    b.ue(0); // max_num_reorder_frames
    b.ue(1); // max_dec_frame_buffering
    b.finish()
}

/// The picture parameter set (7.3.2.2) the driver's slices fit.
fn pps() -> Vec<u8> {
    let mut b = Bits::default();
    b.ue(0); // pic_parameter_set_id
    b.ue(0); // seq_parameter_set_id
    b.flag(false); // entropy_coding_mode_flag: CAVLC
    b.flag(false); // bottom_field_pic_order_in_frame_present_flag
    b.ue(0); // num_slice_groups_minus1
    b.ue(0); // num_ref_idx_l0_default_active_minus1
    b.ue(0); // num_ref_idx_l1_default_active_minus1
    b.flag(false); // weighted_pred_flag
    b.u(2, 0); // weighted_bipred_idc
    b.se(i32::from(INITIAL_QP) - 26); // pic_init_qp_minus26
    b.se(0); // pic_init_qs_minus26
    b.se(0); // chroma_qp_index_offset
    b.flag(true); // deblocking_filter_control_present_flag
    b.flag(false); // constrained_intra_pred_flag
    b.flag(false); // redundant_pic_cnt_present_flag
    b.finish()
}

/// A NAL unit: its header byte, then the RBSP with emulation prevention.
fn nal(header: u8, rbsp: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rbsp.len() + 4);
    out.push(header);
    let mut zeros = 0;
    for &b in rbsp {
        if zeros >= 2 && b <= 3 {
            out.push(3);
            zeros = 0;
        }
        out.push(b);
        zeros = if b == 0 { zeros + 1 } else { 0 };
    }
    out
}

/// An Annex B stream's NAL units, start codes (and the zero bytes before
/// them) stripped.
fn nal_units(stream: &[u8]) -> Vec<Vec<u8>> {
    let mut starts = Vec::new();
    let mut i = 0;
    while i + 3 <= stream.len() {
        if stream[i] == 0 && stream[i + 1] == 0 && stream[i + 2] == 1 {
            starts.push(i + 3);
            i += 3;
        } else {
            i += 1;
        }
    }
    starts
        .iter()
        .enumerate()
        .filter_map(|(n, &s)| {
            let mut end = starts.get(n + 1).map_or(stream.len(), |&next| next - 3);
            while end > s && stream[end - 1] == 0 {
                end -= 1;
            }
            (end > s).then(|| stream[s..end].to_vec())
        })
        .collect()
}

#[cfg(test)]
#[path = "vaapi_h264_tests.rs"]
mod tests;
