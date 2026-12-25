// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! H.264 encode and decode round trips through openh264.

use super::*;

const W: u32 = 64;
const H: u32 = 48;

/// An I420 frame: a horizontal luma ramp, flat chroma.
fn frame(shift: u8) -> Vec<u8> {
    let (w, h) = (W as usize, H as usize);
    let mut data = vec![128u8; w * h * 3 / 2];
    for y in 0..h {
        for x in 0..w {
            data[y * w + x] = ((x * 4) as u8).wrapping_add(shift);
        }
    }
    data
}

fn nal_types(nals: &[Vec<u8>]) -> Vec<u8> {
    nals.iter().map(|n| n[0] & 0x1F).collect()
}

/// Decodes NAL units in turn; the last frame the decoder gave.
fn decode_all(dec: &mut H264Decoder, nals: &[Vec<u8>]) -> Option<DecodedFrame> {
    let mut last = None;
    for nal in nals {
        if let Some(f) = dec.decode(nal).unwrap() {
            last = Some(f);
        }
    }
    last
}

#[test]
fn a_realtime_encoder_starts_with_a_keyframe_that_decodes_to_the_frame() {
    let mut enc = H264Encoder::new_realtime(W, H, 30.0, 300, 60, u32::MAX).unwrap();
    let nals = enc.encode(&frame(0)).unwrap();
    let types = nal_types(&nals);
    // SPS, PPS and an IDR slice, without Annex B start codes.
    assert!(types.contains(&7), "{types:?}");
    assert!(types.contains(&8), "{types:?}");
    assert!(types.contains(&5), "{types:?}");
    assert!(nals.iter().all(|n| !n.starts_with(&[0, 0, 1])));

    let mut dec = H264Decoder::new().unwrap();
    let got = decode_all(&mut dec, &nals).expect("a decoded frame");
    assert_eq!((got.width, got.height), (W, H));
    assert_eq!(got.data.len(), (W * H * 3 / 2) as usize);
    // The picture survives the lossy round trip roughly: the ramp rises
    // from left to right and the chroma stays grey.
    let row = &got.data[(H as usize / 2) * W as usize..][..W as usize];
    assert!(row[W as usize - 4] > row[4] + 100, "{row:?}");
    let u = got.data[(W * H) as usize + 10];
    assert!((u as i32 - 128).abs() < 10, "u = {u}");

    // The next frame is a P frame (no new IDR) until a keyframe is forced.
    let p = nal_types(&enc.encode(&frame(8)).unwrap());
    assert!(!p.contains(&5), "{p:?}");
    enc.force_keyframe();
    enc.set_bitrate(200);
    let k = nal_types(&enc.encode(&frame(16)).unwrap());
    assert!(k.contains(&5), "{k:?}");
}

#[test]
fn a_plain_encoder_encodes_and_short_frames_are_refused() {
    let mut enc = H264Encoder::new(W, H, 15.0, 200).unwrap();
    let err = enc.encode(&[0u8; 100]).unwrap_err();
    assert_eq!(
        format!("{err}"),
        format!("YUV frame too small: 100 bytes, expected {}", W * H * 3 / 2)
    );
    let nals = enc.encode(&frame(0)).unwrap();
    assert!(!nals.is_empty());
    let mut dec = H264Decoder::new().unwrap();
    assert!(decode_all(&mut dec, &nals).is_some());
}

#[test]
fn the_decoder_waits_for_parameter_sets_and_survives_garbage() {
    let mut dec = H264Decoder::new().unwrap();
    // Nothing to show from a lone PPS-less slice or from junk.
    assert!(dec.decode(&[0x65, 0x88, 0x80, 0x00]).unwrap().is_none());
    assert!(dec.decode(&[0xFF; 16]).unwrap().is_none());
    // A real stream still decodes afterwards.
    let mut enc = H264Encoder::new_realtime(W, H, 30.0, 300, 30, u32::MAX).unwrap();
    let nals = enc.encode(&frame(0)).unwrap();
    assert!(decode_all(&mut dec, &nals).is_some());
}

#[test]
fn start_codes_are_stripped_in_both_lengths() {
    assert_eq!(strip_start_code(&[0, 0, 0, 1, 0x67, 1]), &[0x67, 1]);
    assert_eq!(strip_start_code(&[0, 0, 1, 0x68]), &[0x68]);
    assert_eq!(strip_start_code(&[0x65, 0, 0, 1]), &[0x65, 0, 0, 1]);
    assert_eq!(strip_start_code(&[]), &[] as &[u8]);
}

#[test]
fn raw_frames_expose_their_planes() {
    let data: Vec<u8> = (0..(8 * 4 * 3 / 2)).map(|i| i as u8).collect();
    let raw = RawI420 {
        data: &data,
        width: 8,
        height: 4,
    };
    assert_eq!(raw.dimensions(), (8, 4));
    assert_eq!(raw.strides(), (8, 4, 4));
    assert_eq!(raw.y().len(), 32);
    assert_eq!(raw.u(), &data[32..40]);
    assert_eq!(raw.v(), &data[40..48]);
}

#[test]
fn frame_sizes_are_worked_out_without_wrapping() {
    assert_eq!(i420_len(64, 48), Some(64 * 48 * 3 / 2));
    // 65536 x 65536 wraps to 0 in u32; in usize it is the real size.
    assert_eq!(i420_len(65536, 65536), Some(65536 * 65536 * 3 / 2));
    assert_eq!(i420_len(0, 48), Some(0));
}
