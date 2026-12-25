// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

use super::*;
use crate::calling::codec::H264Decoder;
use crate::calling::vaapi::CodedSegment;

#[test]
fn the_structs_are_libvas_size() {
    // Sizes from gcc on libva 2.24's va.h and va_enc_h264.h (x86_64).
    assert_eq!(std::mem::size_of::<Picture>(), 36);
    assert_eq!(std::mem::size_of::<SequenceParameter>(), 1132);
    assert_eq!(std::mem::size_of::<PictureParameter>(), 648);
    assert_eq!(std::mem::size_of::<SliceParameter>(), 3140);
    assert_eq!(std::mem::size_of::<RateControl>(), 60);
    assert_eq!(std::mem::size_of::<FrameRate>(), 24);
    assert_eq!(std::mem::size_of::<Hrd>(), 24);
    assert_eq!(std::mem::size_of::<MaxFrameSize>(), 24);
    assert_eq!(std::mem::size_of::<Misc<RateControl>>(), 64);
    assert_eq!(std::mem::size_of::<CodedSegment>(), 48);
}

#[test]
fn exp_golomb_codes_are_the_standards() {
    let mut b = Bits::default();
    // 1, 010, 011, 00100, 00101 (ue 0..=4), then se(-1) = ue(2) = 011.
    for v in 0..5 {
        b.ue(v);
    }
    b.se(-1);
    // 1010 0110 0100 0010 1011, then the stop bit and zeros.
    assert_eq!(b.finish(), vec![0b1010_0110, 0b0100_0010, 0b1011_1000]);
}

#[test]
fn emulation_prevention_breaks_up_start_codes() {
    assert_eq!(
        nal(0x67, &[0, 0, 1, 0, 0, 0, 5]),
        vec![0x67, 0, 0, 3, 1, 0, 0, 3, 0, 5]
    );
}

#[test]
fn encoding_on_the_gpu_is_opt_in() {
    // Unverified on real hardware: OpenH264 unless asked for.
    assert!(!encode_opted_in(None));
    assert!(!encode_opted_in(Some("0")));
    assert!(!encode_opted_in(Some("yes")));
    assert!(encode_opted_in(Some("1")));
}

#[test]
fn the_low_power_encoder_is_taken_where_its_the_only_one() {
    // Both: the full encoder. Only the low-power one (iHD on CometLake):
    // that one, not OpenH264. Neither: OpenH264.
    assert_eq!(first_config(|_| Some(7)), Some((7, "EncSlice")));
    let lp_only = |e| (e == ENTRYPOINT_ENC_SLICE_LP).then_some(9);
    assert_eq!(first_config(lp_only), Some((9, "EncSliceLP")));
    assert_eq!(first_config(|_| None), None);
    // Asked in that order.
    let mut asked = Vec::new();
    first_config(|e| {
        asked.push(e);
        None
    });
    assert_eq!(asked, [ENTRYPOINT_ENC_SLICE, ENTRYPOINT_ENC_SLICE_LP]);
}

#[test]
fn a_drivers_own_parameter_sets_are_left_out() {
    // A coded IDR as a driver may write it: its own SPS and PPS, then the
    // slice. Ours go first; the driver's would be a second, different set.
    let coded = [
        0, 0, 0, 1, 0x67, 0x42, 0, 0, 1, 0x68, 0xce, 0, 0, 1, 0x65, 0x88, 0x84,
    ];
    assert_eq!(slices(&coded), vec![vec![0x65, 0x88, 0x84]]);
    let p = [0, 0, 0, 1, 0x41, 0x9a];
    assert_eq!(slices(&p), vec![vec![0x41, 0x9a]]);
}

#[test]
fn an_annex_b_stream_splits_into_its_nal_units() {
    let stream = [
        0, 0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x68, 3, 0, 0, 0, 1, 0x65, 4,
    ];
    assert_eq!(
        nal_units(&stream),
        vec![vec![0x67, 1, 2], vec![0x68, 3], vec![0x65, 4]]
    );
    assert!(nal_units(&[1, 2, 3]).is_empty());
}

#[test]
fn the_level_takes_the_size_and_rate() {
    assert_eq!(level(40, 23, 30, 600), 30); // 640x360
    assert_eq!(level(80, 45, 30, 2500), 31); // 1280x720
    assert_eq!(level(120, 68, 30, 4000), 40); // 1920x1080
    assert_eq!(level(80, 45, 60, 2500), 32);
}

/// A.3.1: each side at most sqrt(8 * MaxFS) macroblocks. A 1280x128
/// window (80x8, 640 in all) fits 2.1's area (792) but not its width (79):
/// 2.2. Turned on its side, the same.
#[test]
fn the_level_takes_each_side_too() {
    assert_eq!(level(80, 8, 10, 1500), 22);
    assert_eq!(level(8, 80, 10, 1500), 22);
    // 79 wide still fits 2.1.
    assert_eq!(level(79, 8, 10, 1500), 21);
}

/// A small frame at a high bitrate: the size alone would pick level 1.1
/// (MaxBR 192 kbit/s), but the stream's rate has to fit its level.
#[test]
fn the_level_takes_the_bitrate_too() {
    // 320x240 at 10 fps.
    assert_eq!(level(20, 15, 10, 100), 11);
    assert_eq!(level(20, 15, 10, 1500), 20);
    for kbps in [64, 192, 384, 768, 1500, 4000, 14000, 100_000] {
        assert!(level_kbps(level(20, 15, 10, kbps)) >= kbps, "{kbps}");
    }
    assert_eq!(level_kbps(99), u32::MAX);
}

/// The level a stream starts at reserves the bitrate the sender may go up
/// to, but never past what the peer's level takes: a 320x240 camera for a
/// peer at 1.3 (768 kbit/s) is 1.3, not 2.1 for 4 Mbit/s it won't be sent.
#[test]
fn the_planned_level_stays_within_the_peers() {
    assert_eq!(stream_level(320, 240, 15, 600, 768), 13);
    assert_eq!(stream_level(320, 240, 15, 600, u32::MAX), 21);
    // A rate past the peer's is the sender's to fix: the level takes it.
    assert_eq!(stream_level(320, 240, 15, 1500, 768), 20);
    // A peer at 2.0 (2 Mbit/s) gets 2.0, not 2.1.
    assert_eq!(stream_level(320, 240, 15, 600, 2000), 20);
    // 720p for a peer at 3.1 (14 Mbit/s): the 4 Mbit/s reserve fits.
    assert_eq!(stream_level(1280, 720, 30, 2500, 14000), 31);
}

#[test]
fn the_encoder_keeps_its_bitrate_within_its_level() {
    // A shared window at the share's rate: the level takes what the
    // sender may go up to, and a rate beyond it is held to the level's.
    let Some(mut enc) = Encoder::new(320, 240, 10, 1500, 20, u32::MAX) else {
        eprintln!("skipped: no VA-API H.264 encoder");
        return;
    };
    assert!(level_kbps(enc.level) >= PLANNED_KBPS);
    enc.set_bitrate(PLANNED_KBPS);
    assert_eq!(enc.kbps, PLANNED_KBPS);
    enc.set_bitrate(1_000_000);
    assert_eq!(enc.kbps, level_kbps(enc.level));
}

/// A frame with detail that moves: a diagonal pattern shifted by `t`.
fn moving(w: usize, h: usize, t: usize) -> Vec<u8> {
    let mut f = vec![128u8; w * h * 3 / 2];
    for y in 0..h {
        for x in 0..w {
            f[y * w + x] = (((x + t * 3) ^ y) & 0xff) as u8 / 2 + 40;
        }
    }
    let (cw, ch) = (w / 2, h / 2);
    for y in 0..ch {
        for x in 0..cw {
            f[w * h + y * cw + x] = (100 + (x + t) % 50) as u8;
            f[w * h + cw * ch + y * cw + x] = (120 + y % 40) as u8;
        }
    }
    f
}

fn psnr(a: &[u8], b: &[u8]) -> f64 {
    let mse = a
        .iter()
        .zip(b)
        .map(|(&x, &y)| (f64::from(x) - f64::from(y)).powi(2))
        .sum::<f64>()
        / a.len() as f64;
    10.0 * (255.0 * 255.0 / mse.max(1e-9)).log10()
}

fn types(nals: &[Vec<u8>]) -> Vec<u8> {
    nals.iter().map(|n| n[0] & 0x1f).collect()
}

/// Encodes on the GPU, decodes with OpenH264: the frames come back, at
/// their size (640x360 is cropped from 23 rows of macroblocks), with a
/// keyframe first, when asked, and every `keyframe_every` frames.
#[test]
fn the_gpu_encodes_what_openh264_decodes() {
    let (w, h) = (640usize, 360usize);
    let Some(mut enc) = Encoder::new(w as u32, h as u32, 30, 1500, 20, u32::MAX) else {
        eprintln!("no VA-API H.264 encoder here: skipped");
        return;
    };
    let mut dec = H264Decoder::new().unwrap();
    let mut worst = f64::MAX;
    for t in 0..45 {
        if t == 30 {
            enc.force_keyframe();
        }
        if t == 10 {
            enc.set_bitrate(800);
        }
        let src = moving(w, h, t);
        let nals = enc.encode(&src).expect("encoded");
        let ty = types(&nals);
        let key = t == 0 || t == 20 || t == 30;
        if key {
            assert_eq!(ty, vec![7, 8, 5], "frame {t}");
        } else {
            assert_eq!(ty, vec![1], "frame {t}");
        }
        let mut out = None;
        for n in &nals {
            if let Some(f) = dec.decode(n).unwrap() {
                out = Some(f);
            }
        }
        let f = out.unwrap_or_else(|| panic!("frame {t} decoded"));
        assert_eq!((f.width as usize, f.height as usize), (w, h));
        worst = worst.min(psnr(&f.data[..w * h], &src[..w * h]));
    }
    assert!(worst > 28.0, "luma PSNR {worst:.1} dB");
}

#[test]
fn odd_or_empty_sizes_are_left_to_openh264() {
    assert!(Encoder::new(641, 360, 30, 1000, 60, u32::MAX).is_none());
    assert!(Encoder::new(0, 360, 30, 1000, 60, u32::MAX).is_none());
    // Beyond H.264's largest level (8K and up).
    assert!(Encoder::new(8192, 4352, 30, 1000, 60, u32::MAX).is_none());
}

/// Reads back bits as the parameter sets were written (no emulation
/// prevention: `sps` and `pps` are the bare RBSP).
struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn u(&mut self, n: usize) -> u32 {
        (0..n).fold(0, |v, _| {
            let bit = self.data[self.at / 8] >> (7 - self.at % 8) & 1;
            self.at += 1;
            v << 1 | u32::from(bit)
        })
    }

    fn ue(&mut self) -> u32 {
        let mut zeros = 0;
        while self.u(1) == 0 {
            zeros += 1;
        }
        (1 << zeros) - 1 + self.u(zeros)
    }

    fn se(&mut self) -> i32 {
        let k = self.ue() as i32;
        if k % 2 == 1 { (k + 1) / 2 } else { -k / 2 }
    }

    /// rbsp_trailing_bits: a 1, zeros to the byte, and nothing after.
    fn ends(&mut self) -> bool {
        self.u(1) == 1 && (self.at..self.data.len() * 8).all(|_| self.u(1) == 0)
    }
}

/// A peer at level 1b (42d00b, 128 kbit/s) gets a 1b stream, which
/// Baseline writes as level_idc 11 with constraint_set3, not 1.1 (192
/// kbit/s), which a 1b decoder may refuse.
#[test]
fn level_1b_stays_1b() {
    assert_eq!(stream_level(200, 112, 15, 128, 128), LEVEL_1B);
    assert_eq!(level_kbps(LEVEL_1B), 128);
    // Over 128 kbit/s, or 1.0's 64 kbit/s and under: 1.1 and 1.0.
    assert_eq!(stream_level(200, 112, 15, 150, 192), 11);
    assert_eq!(stream_level(128, 96, 15, 64, 64), 10);
    let b = sps(200, 112, LEVEL_1B);
    assert_eq!(&b[..3], &[66, 0b1101_0000, 11]);
    let b = sps(200, 112, 11);
    assert_eq!(&b[..3], &[66, 0b1100_0000, 11]);
}

/// The SPS read back: 640x360 is 40x23 macroblocks, cropped by 8 rows
/// (4 in 4:2:0's units), constrained baseline at its level, and the VUI
/// says a decoder may show each frame as soon as it is decoded.
#[test]
fn the_sps_says_what_the_slices_are() {
    let small = sps(640, 360, 30);
    let mut r = Reader {
        data: &small,
        at: 0,
    };
    assert_eq!((r.u(8), r.u(8), r.u(8)), (66, 0b1100_0000, 30));
    assert_eq!(r.ue(), 0); // seq_parameter_set_id
    assert_eq!(r.ue(), LOG2_MAX_FRAME_NUM - 4);
    assert_eq!(r.ue(), 2); // pic_order_cnt_type
    assert_eq!(r.ue(), 1); // max_num_ref_frames
    assert_eq!(r.u(1), 0); // gaps
    assert_eq!((r.ue() + 1, r.ue() + 1), (40, 23));
    assert_eq!((r.u(1), r.u(1)), (1, 1)); // frame_mbs_only, direct_8x8
    assert_eq!(r.u(1), 1, "cropped");
    assert_eq!((r.ue(), r.ue(), r.ue(), r.ue()), (0, 0, 0, 4));
    assert_eq!(r.u(1), 1, "VUI");
    assert_eq!(
        r.u(8),
        0,
        "no aspect, overscan, signal, chroma, timing, HRD, pic_struct"
    );
    assert_eq!((r.u(1), r.u(1)), (1, 1)); // bitstream_restriction, mv over bounds
    assert_eq!((r.ue(), r.ue(), r.ue(), r.ue()), (0, 0, 15, 15));
    assert_eq!((r.ue(), r.ue()), (0, 1)); // no reordering, one frame buffered
    assert!(r.ends());

    // 1280x720 is whole macroblocks: no cropping.
    let hd = sps(1280, 720, 31);
    let mut r = Reader { data: &hd, at: 0 };
    r.u(24);
    for _ in 0..4 {
        r.ue();
    }
    r.u(1);
    assert_eq!((r.ue() + 1, r.ue() + 1), (80, 45));
    r.u(2);
    assert_eq!(r.u(1), 0, "not cropped");
}

#[test]
fn the_pps_is_cavlc_with_one_reference() {
    let set = pps();
    let mut r = Reader { data: &set, at: 0 };
    assert_eq!((r.ue(), r.ue()), (0, 0)); // pps id, sps id
    assert_eq!((r.u(1), r.u(1)), (0, 0)); // CAVLC, no field order
    assert_eq!((r.ue(), r.ue(), r.ue()), (0, 0, 0));
    assert_eq!((r.u(1), r.u(2)), (0, 0)); // no weighted prediction
    assert_eq!(r.se(), i32::from(INITIAL_QP) - 26);
    assert_eq!((r.se(), r.se()), (0, 0));
}

/// An image of NV12 planes at `offsets` with `pitches`.
fn nv12_image(pitches: [u32; 2], offsets: [u32; 2]) -> Image {
    Image {
        pitches: [pitches[0], pitches[1], 0],
        offsets: [offsets[0], offsets[1], 0],
        ..Image::default()
    }
}

#[test]
fn i420_goes_into_nv12_rows_with_the_drivers_pitch() {
    // 4x2: luma 1..=8, then U 20, 21 and V 30, 31 (one chroma row).
    let i420 = [1, 2, 3, 4, 5, 6, 7, 8, 20, 21, 30, 31];
    // Pitch 6 (2 bytes padding a row), chroma after two luma rows.
    let mut data = vec![0xEEu8; 18];
    write_nv12(&nv12_image([6, 6], [0, 12]), &mut data, &i420, 4, 2).unwrap();
    assert_eq!(
        data,
        [
            1, 2, 3, 4, 0xEE, 0xEE, 5, 6, 7, 8, 0xEE, 0xEE, 20, 30, 21, 31, 0xEE, 0xEE
        ]
    );
    // What doesn't add up is refused, not written past: a pitch shorter
    // than a row, planes past the buffer, too little I420, no size.
    let mut data = vec![0u8; 18];
    assert!(write_nv12(&nv12_image([3, 6], [0, 12]), &mut data, &i420, 4, 2).is_none());
    assert!(write_nv12(&nv12_image([6, 3], [0, 12]), &mut data, &i420, 4, 2).is_none());
    assert!(write_nv12(&nv12_image([6, 6], [0, 16]), &mut data, &i420, 4, 2).is_none());
    assert!(write_nv12(&nv12_image([6, 6], [16, 0]), &mut data, &i420, 4, 2).is_none());
    assert!(write_nv12(&nv12_image([6, 6], [0, 12]), &mut data, &i420[..11], 4, 2).is_none());
    assert!(write_nv12(&nv12_image([6, 6], [0, 12]), &mut data, &i420, 0, 2).is_none());
}

/// The stream's state for `frame_parameters`: 640 x 360 at 30 fps and
/// 1,500 kbps, level 3.1, an IDR picture every 300 frames.
fn state(since_idr: u32) -> FrameState {
    FrameState {
        width: 640,
        height: 360,
        fps: 30,
        kbps: 1500,
        level: 31,
        keyframe_every: 300,
        since_idr,
        idrs: 4,
        recon: 70,
        reference: 71,
        coded: 90,
    }
}

/// An IDR picture's buffers: the sequence (its size in macroblocks, the
/// bottom rows cropped, the level and rates), the frame rate, the rate
/// control with its HRD buffer and largest frame, then the picture and
/// its slice, with no reference.
#[test]
fn an_idr_pictures_parameters_carry_the_sequence_and_the_rate() {
    let p = frame_parameters(&state(0), true, false);
    let (seq, rate) = p.sequence.as_ref().expect("the sequence on an IDR picture");
    assert_eq!(seq.level_idc, 31);
    assert_eq!(
        (seq.intra_period, seq.intra_idr_period, seq.ip_period),
        (300, 300, 1)
    );
    assert_eq!(
        (seq.bits_per_second, seq.max_num_ref_frames),
        (1_500_000, 1)
    );
    // 360 rows are 23 macroblocks (368): 8 rows cropped, half the offset
    // in 4:2:0's chroma units.
    assert_eq!((seq.width_in_mbs, seq.height_in_mbs), (40, 23));
    assert_eq!((seq.frame_cropping_flag, seq.crop), (1, [0, 0, 0, 4]));
    // 4:2:0, frame_mbs_only, direct_8x8, log2_max_frame_num 8, POC type 2.
    assert_eq!(seq.seq_fields, 1 | 1 << 2 | 1 << 5 | 4 << 6 | 2 << 10);
    assert_eq!((rate.kind, rate.data.framerate), (MISC_FRAME_RATE, 30));
    let (rc, hrd, max) = p.rate.as_ref().expect("the rate control on an IDR picture");
    assert_eq!(rc.kind, MISC_RATE_CONTROL);
    assert_eq!(
        (
            rc.data.bits_per_second,
            rc.data.target_percentage,
            rc.data.window_size
        ),
        (1_500_000, 100, 1000)
    );
    assert_eq!(
        (
            rc.data.initial_qp,
            rc.data.min_qp,
            rc.data.max_qp,
            rc.data.rc_flags
        ),
        (26, 10, 51, 1 << 1)
    );
    assert_eq!(
        (
            hrd.kind,
            hrd.data.initial_buffer_fullness,
            hrd.data.buffer_size
        ),
        (MISC_HRD, 187_500, 375_000)
    );
    assert_eq!(
        (max.kind, max.data.kind, max.data.max_frame_size),
        (MISC_MAX_FRAME_SIZE, MISC_MAX_FRAME_SIZE, 200_000)
    );
    let pic = &p.picture;
    assert_eq!(
        (pic.current.id, pic.current.frame_idx, pic.current.top_order),
        (70, 0, 0)
    );
    assert!(
        pic.references
            .iter()
            .all(|r| r.id == INVALID_SURFACE && r.flags == PICTURE_INVALID)
    );
    assert_eq!((pic.coded_buf, pic.frame_num, pic.pic_init_qp), (90, 0, 26));
    // idr_pic_flag, reference_pic_flag, deblocking_filter_control_present.
    assert_eq!(pic.pic_fields, 1 | 1 << 1 | 1 << 9);
    let s = &p.slice;
    assert_eq!(
        (s.num_macroblocks, s.macroblock_info),
        (40 * 23, INVALID_SURFACE)
    );
    assert_eq!((s.slice_type, s.idr_pic_id), (SLICE_I, 4));
    assert!(
        s.ref_pic_list0
            .iter()
            .chain(&s.ref_pic_list1)
            .all(|r| r.flags == PICTURE_INVALID)
    );
    // Level 1b goes to the driver as 11 (its SPS adds constraint_set3).
    let mut one_b = state(0);
    one_b.level = LEVEL_1B;
    assert_eq!(
        frame_parameters(&one_b, true, false)
            .sequence
            .unwrap()
            .0
            .level_idc,
        11
    );
    // Whole macroblocks: nothing cropped.
    let mut whole = state(0);
    whole.height = 368;
    let seq = frame_parameters(&whole, true, false).sequence.unwrap().0;
    assert_eq!((seq.frame_cropping_flag, seq.crop), (0, [0; 4]));
}

/// A P picture refers to the frame before it: frame_num and the order
/// count go on from the IDR picture, the reference is the other surface,
/// and the sequence isn't sent again (the rate control only when the rate
/// changed).
#[test]
fn a_p_pictures_parameters_refer_to_the_frame_before() {
    let p = frame_parameters(&state(3), false, false);
    assert!(p.sequence.is_none() && p.rate.is_none());
    let pic = &p.picture;
    assert_eq!(
        (pic.current.id, pic.current.frame_idx, pic.current.top_order),
        (70, 3, 6)
    );
    let r = pic.references[0];
    assert_eq!(
        (r.id, r.frame_idx, r.flags, r.top_order),
        (71, 2, PICTURE_SHORT_TERM_REFERENCE, 4)
    );
    assert!(
        pic.references[1..]
            .iter()
            .all(|r| r.flags == PICTURE_INVALID)
    );
    assert_eq!((pic.frame_num, pic.pic_fields), (3, 1 << 1 | 1 << 9));
    let s = &p.slice;
    assert_eq!(s.slice_type, SLICE_P);
    assert_eq!(
        (s.ref_pic_list0[0].id, s.ref_pic_list0[0].frame_idx),
        (71, 2)
    );
    assert_eq!(s.ref_pic_list0[1].flags, PICTURE_INVALID);
    // A new rate: its three buffers, still no sequence.
    let p = frame_parameters(&state(3), false, true);
    assert!(p.sequence.is_none());
    assert_eq!(p.rate.unwrap().0.data.bits_per_second, 1_500_000);
    // frame_num wraps at 256: the reference is 255.
    let p = frame_parameters(&state(256), false, false);
    assert_eq!(
        (p.picture.frame_num, p.picture.references[0].frame_idx),
        (0, 255)
    );
    assert_eq!(p.picture.current.top_order, 512);
    // A very long stream's order count stays a non-negative i32.
    let p = frame_parameters(&state(u32::MAX), false, false);
    assert_eq!(p.picture.current.top_order, 0x7fff_fffe);
    assert_eq!(p.picture.references[0].top_order, 0x7fff_fffc);
}

/// Rates past what the fields hold saturate instead of wrapping: the
/// driver gets the most, not a small rate.
#[test]
fn rates_past_what_the_fields_hold_saturate() {
    let mut s = state(0);
    s.kbps = u32::MAX / 10;
    s.fps = 1;
    let p = frame_parameters(&s, true, false);
    assert_eq!(p.sequence.unwrap().0.bits_per_second, u32::MAX);
    let (rc, hrd, max) = p.rate.unwrap();
    assert_eq!(rc.data.bits_per_second, u32::MAX);
    assert_eq!(hrd.data.buffer_size, u32::MAX / 4);
    assert_eq!(max.data.max_frame_size, u32::MAX);
}
