// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

use super::*;
use crate::calling::codec::H264Encoder;
use openh264::OpenH264API;
use openh264::decoder::{Decoder as Soft, DecoderConfig};
use openh264::formats::YUVSource;

/// A decoded picture, rows packed.
#[derive(PartialEq)]
struct Frame {
    w: usize,
    h: usize,
    y: Vec<u8>,
    u: Vec<u8>,
    v: Vec<u8>,
}

fn gpu() -> Option<Decoder> {
    let d = Decoder::open();
    if d.is_none() {
        eprintln!("no VA-API H.264 decoder here: skipped");
    }
    d
}

/// Annex B data split into access units.
fn access_units(data: &[u8]) -> Vec<Vec<u8>> {
    let mut aus: Vec<Vec<u8>> = Vec::new();
    let mut has_vcl = false;
    for n in split_annexb(data) {
        let t = n[0] & 0x1f;
        let vcl = (1..=5).contains(&t);
        let starts = if vcl {
            has_vcl && n.get(1).is_some_and(|b| b & 0x80 != 0)
        } else {
            has_vcl && matches!(t, 6..=9)
        };
        if starts || aus.is_empty() {
            aus.push(Vec::new());
            has_vcl = false;
        }
        has_vcl |= vcl;
        let au = aus.last_mut().unwrap();
        au.extend_from_slice(&[0, 0, 0, 1]);
        au.extend_from_slice(n);
    }
    aus
}

fn pack(y: &dyn YUVSource) -> Frame {
    let (w, h) = y.dimensions();
    let (sy, su, sv) = y.strides();
    let rows = |p: &[u8], s: usize, w: usize, h: usize| -> Vec<u8> {
        (0..h).flat_map(|r| p[r * s..r * s + w].to_vec()).collect()
    };
    Frame {
        w,
        h,
        y: rows(y.y(), sy, w, h),
        u: rows(y.u(), su, w / 2, h / 2),
        v: rows(y.v(), sv, w / 2, h / 2),
    }
}

/// What OpenH264 makes of the access units, in output order.
fn soft(aus: &[Vec<u8>]) -> Vec<Frame> {
    let mut d = Soft::with_api_config(OpenH264API::from_source(), DecoderConfig::new()).unwrap();
    let mut out = Vec::new();
    for au in aus {
        if let Ok(Some(y)) = d.decode(au) {
            out.push(pack(&y));
        }
    }
    for y in d.flush_remaining().unwrap() {
        out.push(pack(&y));
    }
    out
}

fn from_gpu(p: Picture) -> Frame {
    Frame {
        w: p.width,
        h: p.height,
        y: p.y,
        u: p.u,
        v: p.v,
    }
}

fn hard(dec: &mut Decoder, aus: &[Vec<u8>]) -> Result<Vec<Frame>, Error> {
    let mut out = Vec::new();
    for au in aus {
        out.extend(dec.decode(au)?.into_iter().map(from_gpu));
    }
    // (Pictures waiting for output at the end of the stream.)
    dec.dpb.flush();
    dec.emit();
    out.extend(std::mem::take(&mut dec.out).into_iter().map(from_gpu));
    Ok(out)
}

fn assert_same(name: &str, a: &[Frame], b: &[Frame]) {
    assert_eq!(a.len(), b.len(), "{name}: number of pictures");
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        assert_eq!((x.w, x.h), (y.w, y.h), "{name}: size of picture {i}");
        for (plane, p, q) in [("Y", &x.y, &y.y), ("U", &x.u, &y.u), ("V", &x.v, &y.v)] {
            let bad = p.iter().zip(q).filter(|(a, b)| a != b).count();
            assert_eq!(bad, 0, "{name}: picture {i}, {bad} bytes of {plane} differ");
        }
    }
}

fn fixture(name: &str) -> Vec<Vec<u8>> {
    let path = format!("{}/src/calling/testdata/{name}", env!("CARGO_MANIFEST_DIR"));
    access_units(&std::fs::read(path).unwrap())
}

fn bit_exact(name: &str) {
    let Some(mut dec) = gpu() else { return };
    let aus = fixture(name);
    let reference = soft(&aus);
    assert!(reference.len() >= 25, "{name}: reference decodes");
    let got = hard(&mut dec, &aus).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    assert_same(name, &got, &reference);
}

#[test]
fn baseline_cavlc_is_bit_exact() {
    bit_exact("baseline_cavlc.h264");
}

/// Temporal layers as Teams' clients send them: OpenH264 with three
/// (T0 T2 T1 T2 ..., T0 and T1 references, POC type 2, gaps in frame_num
/// allowed; 640x360 of ffmpeg's testsrc2, 600 kbit/s, 4 references,
/// made with the raw API's iTemporalLayerNum = 3). Whole, and as the
/// base layer alone, the way a client sends it to a receiver that can't
/// take more: then frame_num skips every T1 picture, and the decoder
/// infers those frames (8.2.5.2) so the references line up.
#[test]
fn temporal_layers_and_their_base_layer_alone_are_bit_exact() {
    bit_exact("temporal_layers.h264");
    let Some(mut dec) = gpu() else { return };
    let base: Vec<Vec<u8>> = fixture("temporal_layers.h264")
        .into_iter()
        .filter(|au| {
            // T1 and T2 pictures: non-IDR slices with nal_ref_idc 1 or 0.
            !split_annexb(au)
                .iter()
                .any(|n| n[0] & 0x1f == 1 && (n[0] >> 5) < 2)
        })
        .collect();
    let reference = soft(&base);
    assert!(reference.len() >= 10, "the base layer decodes");
    let got = hard(&mut dec, &base).unwrap_or_else(|e| panic!("base layer: {e:?}"));
    assert_same("base layer", &got, &reference);
    // The skipped T1 frames hold places among the references, as the
    // encoder counted them (its slices name their references by number,
    // so the pictures come out the same either way).
    assert!(
        dec.dpb.pics.iter().any(|p| !p.exists() && p.short),
        "inferred frames"
    );
    assert!(dec.dpb.pics.iter().filter(|p| p.is_ref()).count() <= 4);
}

#[test]
fn main_cabac_with_slices_is_bit_exact() {
    let aus = fixture("main_cabac_slices.h264");
    let slices = split_annexb(&aus[1]).len();
    assert!(slices > 2, "the stream has several slices a picture");
    bit_exact("main_cabac_slices.h264");
}

#[test]
fn high_cabac_8x8_several_references_is_bit_exact() {
    let aus = fixture("high_cabac_refs.h264");
    let mut seen = (false, false, 0);
    for n in split_annexb(&aus[0]) {
        match n[0] & 0x1f {
            7 => seen.2 = parse_sps(&unescape(n)).unwrap().num_ref_frames,
            8 => {
                let p = parse_pps(&unescape(n), &|_| {
                    parse_sps(&unescape(split_annexb(&aus[0])[0])).ok()
                })
                .unwrap();
                seen.0 = p.cabac;
                seen.1 = p.transform_8x8;
            }
            _ => {}
        }
    }
    assert!(seen.0 && seen.1, "CABAC and the 8x8 transform: {seen:?}");
    bit_exact("high_cabac_refs.h264");
}

/// B pictures are decoded bit for bit, or refused for OpenH264: never
/// output in a wrong order. The stream (a GPU encoder's, with direct
/// prediction) is not decoded identically by OpenH264, which differs in
/// a few macroblocks of the B pictures: the checksums in testdata are of
/// GStreamer's vah264dec output (Intel's MSDK decoder gives the same).
#[test]
fn b_pictures_are_bit_exact_or_refused() {
    let Some(mut dec) = gpu() else { return };
    let aus = fixture("high_bframes.h264");
    let sums: Vec<u32> = include_str!("testdata/high_bframes.adler32")
        .lines()
        .map(|l| u32::from_str_radix(l.trim().trim_start_matches("0x"), 16).unwrap())
        .collect();
    match hard(&mut dec, &aus) {
        Ok(got) => {
            eprintln!("B pictures decoded on the GPU");
            assert_eq!(got.len(), sums.len());
            for (i, (f, sum)) in got.iter().zip(&sums).enumerate() {
                let all: Vec<u8> = [&f.y[..], &f.u[..], &f.v[..]].concat();
                assert_eq!(adler32(&all), *sum, "picture {i}");
            }
        }
        Err(Error::Unsupported(why)) => eprintln!("B pictures refused: {why}"),
        Err(e) => panic!("{e:?}"),
    }
}

fn adler32(d: &[u8]) -> u32 {
    let (mut a, mut b) = (0u32, 0u32); // (ffmpeg starts at 0)
    for &x in d {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    b << 16 | a
}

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

fn annexb(nals: &[Vec<u8>]) -> Vec<u8> {
    nals.iter()
        .flat_map(|n| [0, 0, 0, 1].into_iter().chain(n.iter().copied()))
        .collect()
}

fn encoded(mut enc: H264Encoder, w: usize, h: usize, n: usize) -> Vec<Vec<u8>> {
    (0..n)
        .map(|t| annexb(&enc.encode(&moving(w, h, t)).unwrap()))
        .collect()
}

#[test]
fn our_gpu_encoders_stream_is_bit_exact() {
    let Some(mut dec) = gpu() else { return };
    // 360 rows: cropped from 23 macroblock rows.
    let enc = H264Encoder::new_realtime(640, 360, 30.0, 1500, 20, u32::MAX).unwrap();
    if !enc.is_hardware() {
        eprintln!("no VA-API H.264 encoder here: skipped");
        return;
    }
    let aus = encoded(enc, 640, 360, 45);
    let got = hard(&mut dec, &aus).unwrap();
    assert_same("gpu encoder", &got, &soft(&aus));
}

#[test]
fn openh264s_stream_is_bit_exact() {
    let Some(mut dec) = gpu() else { return };
    let enc = H264Encoder::new(320, 180, 30.0, 400).unwrap();
    let aus = encoded(enc, 320, 180, 40);
    match hard(&mut dec, &aus) {
        Ok(got) => assert_same("openh264", &got, &soft(&aus)),
        Err(Error::Unsupported(why)) => panic!("refused: {why}"),
        Err(e) => panic!("{e:?}"),
    }
}

#[test]
fn lost_pictures_neither_panic_nor_spoil_the_next_idr() {
    let Some(mut dec) = gpu() else { return };
    let aus = fixture("baseline_cavlc.h264");
    let reference = soft(&aus);
    // The IDR pictures of the stream (a keyframe every 15).
    let idr: Vec<usize> = (0..aus.len())
        .filter(|&i| split_annexb(&aus[i]).iter().any(|n| n[0] & 0x1f == 5))
        .collect();
    assert!(idr.len() >= 2, "{idr:?}");
    let mut got = Vec::new();
    for (i, au) in aus.iter().enumerate() {
        if i == 3 || i == 4 {
            continue;
        }
        match dec.decode(au) {
            Ok(p) => got.extend(p.into_iter().map(|p| (i, from_gpu(p)))),
            Err(Error::Broken(_)) => {}
            Err(e) => panic!("{e:?}"),
        }
    }
    // Nothing from the broken stretch, everything from the next IDR.
    assert!(got.iter().all(|(i, _)| *i < 3 || *i >= idr[1]));
    let after: Vec<&Frame> = got
        .iter()
        .filter(|(i, _)| *i >= idr[1])
        .map(|g| &g.1)
        .collect();
    assert_eq!(after.len(), aus.len() - idr[1]);
    for (k, f) in after.iter().enumerate() {
        assert!(**f == reference[idr[1] + k], "picture {}", idr[1] + k);
    }
}

#[test]
fn a_stream_not_starting_with_an_idr_waits_for_one() {
    let Some(mut dec) = gpu() else { return };
    let aus = fixture("baseline_cavlc.h264");
    let got = hard(&mut dec, &aus[2..]).unwrap();
    assert_eq!(got.len(), aus.len() - 15);
}

#[test]
fn what_the_gpu_isnt_asked_to_do_is_refused() {
    // SPS builders: profile, chroma format etc.
    fn sps(profile: u8, high: &[u32], frame_mbs_only: bool, gaps: bool) -> Vec<u8> {
        let mut w = TestBits::default();
        w.bits(profile as u32, 8);
        w.bits(0, 8);
        w.bits(40, 8);
        w.ue(0);
        if profile >= 100 {
            for &v in high {
                w.ue(v);
            }
            w.bits(0, 2); // no bypass, no scaling matrix
        }
        w.ue(0); // log2_max_frame_num - 4
        w.ue(2); // poc type 2
        w.ue(1); // num_ref_frames
        w.bits(gaps as u32, 1);
        w.ue(19);
        w.ue(11);
        w.bits(frame_mbs_only as u32, 1);
        if !frame_mbs_only {
            w.bits(0, 1);
        }
        w.bits(1, 1); // direct_8x8
        w.bits(0, 1); // no crop
        w.bits(0, 1); // no VUI
        let mut v = vec![0x67];
        v.extend(w.finish());
        v
    }
    assert!(parse_sps(&sps(66, &[], true, false)).is_ok());
    assert!(parse_sps(&sps(100, &[1, 0, 0], true, false)).is_ok());
    let no = |v: Vec<u8>| matches!(parse_sps(&v), Err(ParseError::Unsupported(_)));
    assert!(no(sps(66, &[], false, false)), "interlaced");
    // Gaps in frame_num are taken (Teams' temporal layers).
    assert!(parse_sps(&sps(66, &[], true, true)).unwrap().gaps_allowed);
    assert!(no(sps(110, &[1, 0, 0], true, false)), "high 10");
    assert!(no(sps(122, &[2, 0, 0], true, false)), "4:2:2");
    assert!(no(sps(100, &[2, 0, 0], true, false)), "4:2:2 high");
    assert!(no(sps(100, &[3, 0, 0, 0], true, false)), "4:4:4");
    assert!(no(sps(100, &[1, 2, 0], true, false)), "10 bit");
    assert!(no(sps(88, &[], true, false)), "extended profile");
    let Some(mut dec) = gpu() else { return };
    for ty in [14u8, 15, 20] {
        let r = dec.decode(&[0, 0, 0, 1, ty, 1, 2, 3]);
        assert!(matches!(r, Err(Error::Unsupported(_))), "NAL type {ty}");
    }
    let r = dec.decode(&[0, 0, 0, 1, 0x62, 0x80]);
    assert!(matches!(r, Err(Error::Unsupported(_))), "data partitioning");
    // A parameter set of 4:2:2 reaches the decoder: refused for good.
    let mut s = vec![0, 0, 0, 1];
    s.extend(sps(122, &[2, 0, 0], true, false));
    assert!(matches!(dec.decode(&s), Err(Error::Unsupported(_))));
}

#[test]
fn parameter_sets_and_slice_headers_parse() {
    let aus = fixture("baseline_cavlc.h264");
    let nals = split_annexb(&aus[0]);
    let types: Vec<u8> = nals.iter().map(|n| n[0] & 0x1f).collect();
    assert_eq!(&types[..3], &[7, 8, 5]);
    let sps = parse_sps(&unescape(nals[0])).unwrap();
    assert_eq!((sps.width(), sps.height()), (320, 180));
    assert_eq!((sps.mb_width, sps.mb_height), (20, 12));
    assert_eq!(sps.crop, [0, 0, 0, 12]);
    assert_eq!(sps.profile_idc, 66);
    assert!(sps.scaling.is_none());
    let pps = parse_pps(&unescape(nals[1]), &|_| Some(sps.clone())).unwrap();
    assert!(!pps.cabac && !pps.transform_8x8);
    let rbsp = unescape(nals[2]);
    assert_eq!(slice_pps_id(&rbsp), Some(pps.id));
    let h = parse_slice_header(&rbsp, &sps, &pps).unwrap();
    assert!(h.idr() && h.kind == SliceKind::I && h.first_mb == 0 && h.frame_num == 0);
    assert!(h.data_bit_offset > 8 && h.data_bit_offset < 80);
    // A P picture.
    let p = unescape(split_annexb(&aus[1])[0]);
    let h = parse_slice_header(&p, &sps, &pps).unwrap();
    assert!(h.kind == SliceKind::P && h.frame_num == 1 && h.num_ref_idx[0] >= 1);
}

#[test]
fn the_bit_reader_reads_exp_golomb_codes() {
    // 1, 010, 011, 00100, 00101: ue 0..=4; then se: 011 (-1), 00100 (2).
    let mut w = TestBits::default();
    for v in 0..5 {
        w.ue(v);
    }
    w.se(-1);
    w.se(2);
    w.bits(0b101, 3);
    let d = w.finish();
    let mut r = Bits::new(&d, 0);
    for v in 0..5 {
        assert_eq!(r.ue(), Some(v));
    }
    assert_eq!(r.se(), Some(-1));
    assert_eq!(r.se(), Some(2));
    assert_eq!(r.u(3), Some(0b101));
    assert!(!r.more_data(), "only the stop bit is left");
    assert_eq!(Bits::new(&[0, 0, 0, 0, 0], 0).ue(), None);
}

#[test]
fn emulation_prevention_bytes_come_out_and_start_codes_split() {
    assert_eq!(
        unescape(&[0x67, 0, 0, 3, 1, 0, 0, 3, 0, 5, 0, 3]),
        vec![0x67, 0, 0, 1, 0, 0, 0, 5, 0, 3]
    );
    let stream = [
        0, 0, 0, 1, 0x67, 1, 2, 0, 0, 1, 0x68, 3, 0, 0, 0, 0, 1, 0x65, 4,
    ];
    assert_eq!(
        split_annexb(&stream),
        vec![&[0x67u8, 1, 2][..], &[0x68, 3], &[0x65, 4]]
    );
    assert!(split_annexb(&[1, 2, 3]).is_empty());
}

#[test]
fn the_structs_are_libvas_size() {
    // Sizes and offsets from gcc on libva 2.24's va.h (x86_64).
    use std::mem::{offset_of, size_of};
    assert_eq!(size_of::<VaPicture>(), 36);
    assert_eq!(size_of::<PictureParameter>(), 672);
    assert_eq!(size_of::<IqMatrix>(), 240);
    assert_eq!(size_of::<SliceParameter>(), 3128);
    assert_eq!(offset_of!(PictureParameter, refs), 36);
    assert_eq!(offset_of!(PictureParameter, width_mbs_minus1), 612);
    assert_eq!(offset_of!(PictureParameter, num_ref_frames), 618);
    assert_eq!(offset_of!(PictureParameter, seq_fields), 620);
    assert_eq!(offset_of!(PictureParameter, num_slice_groups_minus1), 624);
    assert_eq!(offset_of!(PictureParameter, pic_init_qp_minus26), 628);
    assert_eq!(offset_of!(PictureParameter, pic_fields), 632);
    assert_eq!(offset_of!(PictureParameter, frame_num), 636);
    assert_eq!(offset_of!(SliceParameter, data_bit_offset), 12);
    assert_eq!(offset_of!(SliceParameter, first_mb_in_slice), 14);
    assert_eq!(offset_of!(SliceParameter, slice_type), 16);
    assert_eq!(offset_of!(SliceParameter, ref_pic_list0), 28);
    assert_eq!(offset_of!(SliceParameter, ref_pic_list1), 1180);
    assert_eq!(offset_of!(SliceParameter, luma_log2_weight_denom), 2332);
    assert_eq!(offset_of!(SliceParameter, luma_weight_l0), 2336);
    assert_eq!(offset_of!(SliceParameter, luma_offset_l0), 2400);
    assert_eq!(offset_of!(SliceParameter, chroma_weight_l0_flag), 2464);
    assert_eq!(offset_of!(SliceParameter, chroma_weight_l0), 2466);
    assert_eq!(offset_of!(SliceParameter, chroma_offset_l0), 2594);
    assert_eq!(offset_of!(SliceParameter, luma_weight_l1_flag), 2722);
    assert_eq!(offset_of!(SliceParameter, luma_weight_l1), 2724);
    assert_eq!(offset_of!(SliceParameter, chroma_weight_l1), 2854);
}

/// A bit writer for headers.
#[derive(Default)]
struct TestBits {
    out: Vec<u8>,
    n: usize,
}

impl TestBits {
    fn bits(&mut self, v: u32, n: u32) {
        for i in (0..n).rev() {
            if self.n.is_multiple_of(8) {
                self.out.push(0);
            }
            if (v >> i) & 1 == 1 {
                *self.out.last_mut().unwrap() |= 0x80 >> (self.n % 8);
            }
            self.n += 1;
        }
    }
    fn ue(&mut self, v: u32) {
        let x = v + 1;
        let len = 32 - x.leading_zeros();
        self.bits(0, len - 1);
        self.bits(x, len);
    }
    fn se(&mut self, v: i32) {
        self.ue(if v > 0 {
            2 * v as u32 - 1
        } else {
            (-2 * v) as u32
        });
    }
    fn finish(mut self) -> Vec<u8> {
        self.bits(1, 1);
        self.out
    }
}

/// Joined mid-stream (or after damage), the decoder starts at the next I
/// picture even when it isn't an IDR picture (a keyframe request may be
/// answered with one): P pictures before it give nothing, and from it on
/// the pictures are those of the whole stream. (`i_pictures.h264`: VA-API's
/// encoder, constrained baseline, 320 x 180, an IDR picture, then I
/// pictures that aren't IDR at pictures 10 and 20.)
#[test]
fn decoding_starts_at_an_i_picture_that_is_not_idr() {
    let Some(mut dec) = gpu() else { return };
    let aus = fixture("i_pictures.h264");
    assert!(
        split_annexb(&aus[10]).iter().any(|n| n[0] & 0x1f == 1)
            && !split_annexb(&aus[10]).iter().any(|n| n[0] & 0x1f == 5),
        "picture 10 is not IDR"
    );
    let reference = soft(&aus);
    assert_eq!(reference.len(), 30);
    // The parameter sets alone, then P pictures: nothing yet.
    let params: Vec<u8> = split_annexb(&aus[0])
        .into_iter()
        .filter(|n| matches!(n[0] & 0x1f, 7 | 8))
        .flat_map(|n| [&[0u8, 0, 0, 1][..], n].concat())
        .collect();
    assert!(dec.decode(&params).unwrap().is_empty());
    for au in &aus[3..10] {
        assert!(dec.decode(au).unwrap().is_empty());
        assert!(!dec.synced());
    }
    let got = hard(&mut dec, &aus[10..]).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(dec.synced());
    assert_same("from picture 10", &got, &reference[10..]);
}

/// After a loss (pictures 3 to 9 missing, as the depacketizer drops the
/// P pictures it can't complete) the decode loop resets the decoder, and
/// the I picture at 10 that isn't IDR starts it again. Without the reset,
/// the decoder is still synced and refuses picture 10 for the gap in
/// frame_num.
#[test]
fn a_reset_after_a_loss_starts_again_at_the_next_i_picture() {
    let Some(mut dec) = gpu() else { return };
    let aus = fixture("i_pictures.h264");
    let reference = soft(&aus);
    for au in &aus[..3] {
        dec.decode(au).unwrap();
    }
    assert!(dec.synced());
    dec.reset();
    let got = hard(&mut dec, &aus[10..]).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(dec.synced());
    assert_same("from picture 10 after a loss", &got, &reference[10..]);
}

/// Each picture's first slice header of `aus`, with the stream's SPS.
fn headers(aus: &[Vec<u8>]) -> (Sps, Vec<SliceHeader>) {
    let (mut sps, mut pps) = (None, None);
    let mut out = Vec::new();
    for au in aus {
        for nal in split_annexb(au) {
            let rbsp = unescape(nal);
            match nal[0] & 0x1f {
                7 => sps = Some(parse_sps(&rbsp).unwrap()),
                8 => pps = Some(parse_pps(&rbsp, &|_| sps.clone()).unwrap()),
                1 | 5 => {
                    let h = parse_slice_header(&rbsp, sps.as_ref().unwrap(), pps.as_ref().unwrap())
                        .unwrap();
                    if h.first_mb == 0 {
                        out.push(h);
                    }
                }
                _ => {}
            }
        }
    }
    (sps.unwrap(), out)
}

/// Without a GPU: real streams (several references, temporal layers with
/// their gaps, B pictures) through the picture buffer: every picture is
/// taken, and every surface stays either free or a picture's.
#[test]
fn streams_go_through_the_picture_buffer_without_losing_a_surface() {
    for name in [
        "baseline_cavlc.h264",
        "high_cabac_refs.h264",
        "high_bframes.h264",
        "main_cabac_slices.h264",
        "i_pictures.h264",
    ] {
        let (sps, pics) = headers(&fixture(name));
        let (mut dpb, count) = Dpb::for_stream(&sps);
        for (i, h) in pics.iter().enumerate() {
            dpb.simulate(h, &sps)
                .unwrap_or_else(|e| panic!("{name} picture {i}: {e:?}"));
            assert!(dpb.surfaces_accounted(count), "{name} picture {i}");
        }
    }
    // The base layer alone of a stream with temporal layers: gaps in
    // frame_num, filled with frames that don't exist.
    let (sps, pics) = headers(&fixture("temporal_layers.h264"));
    assert!(sps.gaps_allowed);
    let (mut dpb, count) = Dpb::for_stream(&sps);
    for h in pics.iter().filter(|h| h.nal_ref_idc != 0) {
        dpb.simulate(h, &sps).unwrap();
        assert!(dpb.surfaces_accounted(count));
    }
}

/// A stream at the buffer's limits (16 references, 16 pictures waiting for
/// output): 16 reference pictures, then non-reference ones, each after the
/// last in output order. With all 32 held, the next picture still gets a
/// surface (a pool capped at 32 in all had none for the 33rd).
#[test]
fn a_stream_at_the_buffers_limits_still_finds_a_surface() {
    let (mut sps, pics) = headers(&fixture("baseline_cavlc.h264"));
    sps.num_ref_frames = 16;
    sps.vui = true;
    sps.num_reorder_frames = Some(16);
    sps.max_dec_frame_buffering = Some(16);
    sps.poc_type = 0;
    sps.log2_max_poc_lsb = 16;
    sps.log2_max_frame_num = 16;
    let (mut dpb, count) = Dpb::for_stream(&sps);
    let mut idr = pics[0].clone();
    idr.frame_num = 0;
    idr.poc_lsb = 0;
    let p = |n: u32, poc: u32, reference: bool| {
        let mut p = pics[1].clone();
        p.nal_ref_idc = u8::from(reference);
        p.frame_num = n;
        p.poc_lsb = poc;
        p.mmco = None;
        p
    };
    let refs = (1..16).map(|n| p(n, 2 * n, true));
    let others = (16..64).map(|n| p(16, 2 * n, false));
    for (i, h) in std::iter::once(idr).chain(refs).chain(others).enumerate() {
        dpb.simulate(&h, &sps)
            .unwrap_or_else(|e| panic!("picture {i}: {e:?}"));
        assert!(dpb.surfaces_accounted(count), "picture {i}");
    }
}

/// Decoding received streams on the GPU is opt-in: only
/// `OST_VAAPI_DECODE=1` turns it on.
#[test]
fn decoding_on_the_gpu_is_opt_in() {
    assert!(!decode_opted_in(None));
    assert!(!decode_opted_in(Some("0")));
    assert!(!decode_opted_in(Some("")));
    assert!(!decode_opted_in(Some("yes")));
    assert!(decode_opted_in(Some("1")));
}

/// A peer that jumps far in frame_num (gaps allowed, 16-bit frame_num, one
/// reference) costs no more than a short gap: only the frames that can
/// stay references are made, and the counts go on as if all were.
#[test]
fn a_far_jump_in_frame_num_makes_only_the_references_kept() {
    let (mut sps, pics) = headers(&fixture("temporal_layers.h264"));
    sps.log2_max_frame_num = 16;
    sps.num_ref_frames = 1;
    let (mut dpb, count) = Dpb::for_stream(&sps);
    let mut h = pics[0].clone();
    dpb.simulate(&h, &sps).unwrap();
    let mut p = pics
        .iter()
        .find(|h| h.nal_ref_idc != 0 && !h.idr())
        .unwrap()
        .clone();
    let t = std::time::Instant::now();
    for step in 1..=20u32 {
        p.frame_num = (step * 60_000) % (1 << 16);
        p.poc_lsb = (step * 2) % (1 << sps.log2_max_poc_lsb);
        // (A lost reference may fail it; it mustn't cost the surfaces.)
        let _ = dpb.simulate(&p, &sps);
        assert!(dpb.surfaces_accounted(count), "step {step}");
        assert!(
            dpb.pics.len() <= count + 1,
            "step {step}: {} pictures",
            dpb.pics.len()
        );
        // The gap's end, or the picture itself if it decoded (its only
        // reference is a frame that doesn't exist: damage).
        let behind = (p.frame_num + (1 << 16) - dpb.poc.prev_ref_frame_num) % (1 << 16);
        assert!(behind <= 1, "step {step}: {behind} behind");
    }
    assert!(
        t.elapsed() < std::time::Duration::from_secs(1),
        "{:?}",
        t.elapsed()
    );
    h.frame_num = 0;
    dpb.simulate(&h, &sps).unwrap();
}

/// A picture that fails after it has its surface (a reference lost with
/// the packets) gives it back: however many fail, the next IDR picture
/// still finds one.
#[test]
fn a_picture_that_fails_gives_its_surface_back() {
    let (sps, pics) = headers(&fixture("baseline_cavlc.h264"));
    let (mut dpb, count) = Dpb::for_stream(&sps);
    dpb.simulate(&pics[0], &sps).unwrap();
    // P pictures naming a reference that isn't there.
    for _ in 0..3 * count {
        let mut p = pics[1].clone();
        p.modifications[0] = vec![(0, 5)];
        assert!(matches!(
            dpb.simulate(&p, &sps),
            Err(Error::Broken("reference picture missing"))
        ));
        assert!(dpb.surfaces_accounted(count));
    }
    let mut idr = pics[0].clone();
    idr.idr_pic_id = 1;
    dpb.simulate(&idr, &sps).unwrap();
    assert!(dpb.surfaces_accounted(count));
}

/// A hostile SPS and slice header (offsets of any 32-bit value, a
/// FrameNumOffset that has wrapped round): the order counts wrap, no
/// panic (tests run with overflow checks).
#[test]
fn hostile_order_counts_wrap_instead_of_panicking() {
    let (sps, pics) = headers(&fixture("baseline_cavlc.h264"));
    let mut p = pics[1].clone();
    for poc_type in [0u8, 1, 2] {
        let mut s = sps.clone();
        s.poc_type = poc_type;
        s.log2_max_poc_lsb = 16;
        s.offset_for_ref_frame = vec![i32::MAX, i32::MAX, i32::MIN];
        s.offset_for_non_ref_pic = i32::MIN;
        s.offset_for_top_to_bottom = i32::MAX;
        p.delta_poc = [i32::MAX, i32::MAX];
        p.delta_poc_bottom = i32::MAX;
        p.poc_lsb = 0xFFFF;
        for ref_idc in [0, 1] {
            p.nal_ref_idc = ref_idc;
            let mut dpb = Dpb::default();
            dpb.poc.prev_frame_num = u32::MAX;
            dpb.poc.prev_frame_num_offset = u32::MAX - 3;
            dpb.poc.prev_msb = i32::MAX;
            dpb.poc.prev_lsb = i32::MIN;
            dpb.compute_poc(&p, &s);
        }
    }
}

/// Values a stream may not send are refused, not cut short for the
/// driver: the PPS's QP and weighted bi-prediction, a slice starting past
/// the picture, a scaling list's step, and an SPS whose frame_num length
/// would overflow.
#[test]
fn out_of_range_values_from_the_stream_are_refused() {
    let (sps, _) = headers(&fixture("baseline_cavlc.h264"));
    let pps = |qp: i32, bipred: u32| {
        let mut b = TestBits::default();
        b.bits(0x68, 8);
        for v in [0, 0] {
            b.ue(v);
        }
        b.bits(0, 2); // CAVLC, no bottom field order
        for v in [0, 0, 0] {
            b.ue(v); // slice groups, l0, l1
        }
        b.bits(0, 1); // weighted_pred
        b.bits(bipred, 2);
        b.se(qp);
        b.se(0);
        b.se(0);
        b.bits(0, 3);
        parse_pps(&b.finish(), &|_| Some(sps.clone()))
    };
    assert!(pps(0, 0).is_ok());
    assert!(matches!(pps(26, 0), Err(ParseError::Invalid)));
    assert!(matches!(pps(0, 3), Err(ParseError::Invalid)));
    // A slice whose first macroblock is past the picture's 20x12.
    let good = pps(0, 0).unwrap();
    let mut b = TestBits::default();
    b.bits(0x65, 8);
    b.ue(20 * 12);
    b.ue(7);
    b.ue(0);
    b.bits(0, 16);
    assert!(matches!(
        parse_slice_header(&b.finish(), &sps, &good),
        Err(ParseError::Invalid)
    ));
    // A scaling list's delta outside -128..127.
    let mut b = TestBits::default();
    b.se(200);
    b.bits(0, 8);
    let data = b.finish();
    let mut out = [0u8; 16];
    assert!(scaling_list(&mut Bits::new(&data, 0), &mut out).is_err());
    // log2_max_frame_num_minus4 near u32::MAX.
    let mut b = TestBits::default();
    b.bits(0x67, 8);
    b.bits(66, 8);
    b.bits(0, 8);
    b.bits(30, 8);
    b.ue(0);
    b.ue(0xFFFF_FFF0);
    b.ue(2);
    assert!(parse_sps(&b.finish()).is_err());
}

/// The mapped NV12 surface with a pitch shorter than a row is refused
/// (its rows would overlap), the right one cropped to I420.
#[test]
fn a_surface_with_a_short_pitch_is_refused() {
    let (sps, _) = headers(&fixture("baseline_cavlc.h264"));
    let (w, h) = (320usize, 192usize);
    let image = |pitch: u32| Image {
        format: super::super::vaapi::ImageFormat {
            fourcc: fourcc(b"NV12"),
            ..Default::default()
        },
        width: w as u16,
        height: h as u16,
        pitches: [pitch, pitch, 0],
        offsets: [0, pitch * h as u32, 0],
        ..Image::default()
    };
    let data = vec![7u8; w * h * 3 / 2];
    let p = nv12_to_i420(&image(w as u32), &data, &sps).unwrap();
    assert_eq!((p.width, p.height), (320, 180));
    assert!(nv12_to_i420(&image(w as u32 - 2), &data, &sps).is_none());
}

/// With the GPU: a P picture whose references are gone (lost with their
/// packets) fails after it has taken a surface; the decoder gives it
/// back, and an IDR picture decodes after any number of such failures.
#[test]
fn the_decoder_gives_a_failed_pictures_surface_back() {
    let Some(mut dec) = gpu() else { return };
    let aus = fixture("baseline_cavlc.h264");
    dec.decode(&aus[0]).unwrap();
    let count = dec.session.as_ref().unwrap().surfaces.len();
    for _ in 0..3 * count {
        // The references forgotten, as if lost.
        let held: Vec<usize> = dec.dpb.pics.drain(..).filter_map(|p| p.surface).collect();
        dec.dpb.free.extend(held);
        dec.synced = true;
        assert!(dec.decode(&aus[1]).is_err());
        assert!(dec.dpb.surfaces_accounted(count));
    }
    assert!(!dec.decode(&aus[0]).unwrap().is_empty() || dec.synced());
}

/// A peer can't make one access unit expand into many decoded pictures
/// held at once: a unit starting more than MAX_PICTURES_PER_UNIT pictures
/// is refused before it is decoded.
#[test]
fn one_access_unit_starts_at_most_two_pictures() {
    // Slices as NAL units: an IDR starting a picture (first_mb_in_slice 0,
    // ue "1"), and slices further into one (first_mb 1, ue "010").
    let starts = [0, 0, 0, 1, 0x65, 0x88, 0x84, 0x21];
    let further = [0, 0, 0, 1, 0x65, 0x48, 0x84, 0x21];
    let params = [0, 0, 0, 1, 0x67, 0x42, 0xc0, 0x1f, 0, 0, 0, 1, 0x68, 0xce];
    let unit = |parts: &[&[u8]]| parts.concat();
    // One picture in three slices, with its parameter sets: one.
    let one = unit(&[&params[..], &starts, &further, &further]);
    assert_eq!(pictures_in(&one), 1);
    assert!(check_unit(&one).is_ok());
    assert!(check_unit(&unit(&[&starts[..], &further, &starts])).is_ok());
    // Three whole pictures under one timestamp: refused.
    let three = unit(&[&params[..], &starts, &starts, &starts]);
    assert_eq!(pictures_in(&three), 3);
    assert!(matches!(check_unit(&three), Err(Error::Broken(_))));
    // A P picture starts one too (NAL type 1); other units don't.
    assert_eq!(pictures_in(&[0, 0, 1, 0x41, 0x9a, 0, 0, 1, 0x06, 0x80]), 1);
    assert_eq!(pictures_in(&[]), 0);
}

/// A peer can't make the decoder hold large parameter sets: a PPS NAL unit
/// beyond what one can be isn't kept (and drops the id's old one), so the
/// 256 ids hold at most 256 KiB.
#[test]
fn an_oversized_pps_is_not_kept() {
    // A real PPS: id 0, SPS 0 (as the encoder's stream has it).
    let small = [0x68, 0xce, 0x3c, 0x80];
    let (id, kept) = keep_pps(&small).unwrap();
    assert_eq!((id, kept), (0, Some(unescape(&small))));
    // Id 5 (ue 00110), then a megabyte of filler, as the depacketizer's
    // allowance lets through.
    let mut big = vec![0x68, 0x30];
    big.resize(1 << 20, 0x55);
    assert_eq!(keep_pps(&big), Some((5, None)));
    // The limit is on the NAL unit as sent.
    let mut at = vec![0x68, 0x30];
    at.resize(MAX_PPS_NAL, 0x55);
    assert!(keep_pps(&at).unwrap().1.is_some());
    at.push(0x55);
    assert_eq!(keep_pps(&at).unwrap().1, None);
    // No id, or one out of range: nothing to keep.
    assert_eq!(keep_pps(&[0x68]), None);
    assert_eq!(keep_pps(&[0x68, 0x00, 0x00, 0x03, 0x00]), None);

    // The decoder drops an id's old PPS when a too large one replaces it.
    let Some(mut dec) = gpu() else {
        return;
    };
    let mut nal = vec![0, 0, 0, 1];
    nal.extend_from_slice(&small);
    dec.decode_nals(&nal).ok();
    assert!(dec.pps[0].is_some());
    let mut nal = vec![0, 0, 0, 1, 0x68, 0xff];
    nal.resize(4 + 5000, 0x55);
    dec.decode_nals(&nal).ok();
    assert!(dec.pps[0].is_none());
}

#[path = "vaapi_h264_dec_slice_tests.rs"]
mod slice_tests;
