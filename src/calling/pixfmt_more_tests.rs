// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! V4L2's pixel formats as OST reads them: every fourcc it takes, the
//! order it prefers them in, the planes of one buffer and a row's size.

use super::*;

#[test]
fn every_fourcc_ost_takes() {
    use PixelFormat::*;
    for (fourcc, fmt) in [
        (b"YU12", I420),
        (b"YV12", Yv12),
        (b"NV12", Nv12),
        (b"NV21", Nv21),
        (b"YUYV", YUYV),
        (b"YVYU", YVYU),
        (b"UYVY", UYVY),
        (b"MJPG", Mjpg),
        (b"JPEG", Mjpg),
        (b"RGB3", Rgb24 { r: 0, g: 1, b: 2 }),
        (b"BGR3", Rgb24 { r: 2, g: 1, b: 0 }),
        (b"AR24", Rgb32 { r: 2, g: 1, b: 0 }),
        (b"XR24", Rgb32 { r: 2, g: 1, b: 0 }),
        (b"BGR4", Rgb32 { r: 2, g: 1, b: 0 }),
        (b"RA24", Rgb32 { r: 3, g: 2, b: 1 }),
        (b"RX24", Rgb32 { r: 3, g: 2, b: 1 }),
        (b"AB24", Rgb32 { r: 0, g: 1, b: 2 }),
        (b"XB24", Rgb32 { r: 0, g: 1, b: 2 }),
        (b"BA24", Rgb32 { r: 1, g: 2, b: 3 }),
        (b"BX24", Rgb32 { r: 1, g: 2, b: 3 }),
        (b"RGB4", Rgb32 { r: 1, g: 2, b: 3 }),
    ] {
        assert_eq!(
            PixelFormat::from_fourcc(fourcc),
            Some(fmt),
            "{}",
            String::from_utf8_lossy(fourcc)
        );
    }
    for other in [b"H264", b"GREY", b"    ", b"yuyv"] {
        assert_eq!(PixelFormat::from_fourcc(other), None);
    }
}

/// Uncompressed 4:2:2 first, then NV12, planar 4:2:0, RGB, and Motion
/// JPEG last (it costs a decode).
#[test]
fn formats_rank_cheapest_first() {
    use PixelFormat::*;
    let ranks: Vec<u8> = [
        YUYV,
        UYVY,
        Nv12,
        Nv21,
        I420,
        Yv12,
        Rgb24 { r: 0, g: 1, b: 2 },
        Rgb32 { r: 0, g: 1, b: 2 },
        Mjpg,
    ]
    .iter()
    .map(|f| f.rank())
    .collect();
    assert_eq!(ranks, vec![0, 0, 1, 1, 2, 2, 3, 3, 4]);
}

#[test]
fn a_rows_bytes_follow_the_format() {
    use PixelFormat::*;
    assert_eq!(min_stride(YUYV, 640), 1280);
    assert_eq!(min_stride(Rgb32 { r: 0, g: 1, b: 2 }, 640), 2560);
    assert_eq!(min_stride(Rgb24 { r: 0, g: 1, b: 2 }, 640), 1920);
    for planar in [I420, Yv12, Nv12, Nv21, Mjpg] {
        assert_eq!(min_stride(planar, 640), 640);
    }
}

/// One buffer's planes: Y, then U and V (half the stride, half the rows,
/// rounded up) for planar 4:2:0; Y then the interleaved chroma for NV12;
/// one plane otherwise. A short buffer gives empty planes, not a panic.
#[test]
fn a_buffer_splits_into_its_planes() {
    let data: Vec<u8> = (0..(4 * 3 + 2 * 2 * 2) as u8).collect();
    let p = split(PixelFormat::I420, 3, &data, 4);
    assert_eq!(p.len(), 3);
    assert_eq!(p[0].stride, 4);
    assert_eq!(p[1].stride, 2);
    assert_eq!(p[1].data[0], 12, "U starts after 4x3 Y bytes");
    assert_eq!(p[2].data[0], 16, "V after 2x2 U bytes");
    let nv = split(PixelFormat::Nv12, 3, &data, 4);
    assert_eq!(nv.len(), 2);
    assert_eq!(nv[1].stride, 4);
    assert_eq!(nv[1].data[0], 12);
    let packed = split(YUYV, 3, &data, 8);
    assert_eq!(packed.len(), 1);
    assert_eq!(packed[0].data.len(), data.len());
    let short = split(PixelFormat::I420, 100, &data[..4], 4);
    assert!(short[1].data.is_empty() && short[2].data.is_empty());
    // A zero stride counts as one.
    assert_eq!(split(YUYV, 1, &data, 0)[0].stride, 1);
}

/// Bytes that vary from one to the next (a small LCG), for pictures with
/// detail in every plane.
fn noise(n: usize, seed: u32) -> Vec<u8> {
    let mut x = seed;
    (0..n)
        .map(|_| {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (x >> 16) as u8
        })
        .collect()
}

/// A `w`x`h` picture of `fmt` in its own buffers, each row `pad` bytes
/// longer than it needs.
fn picture(fmt: PixelFormat, w: usize, h: usize, pad: usize) -> Vec<(Vec<u8>, usize)> {
    match fmt {
        PixelFormat::I420 | PixelFormat::Yv12 => vec![
            (noise((w + pad) * h, 1), w + pad),
            (noise((w / 2 + pad) * h / 2, 2), w / 2 + pad),
            (noise((w / 2 + pad) * h / 2, 3), w / 2 + pad),
        ],
        PixelFormat::Nv12 | PixelFormat::Nv21 => vec![
            (noise((w + pad) * h, 4), w + pad),
            (noise((w + pad) * h / 2, 5), w + pad),
        ],
        _ => vec![(
            noise((min_stride(fmt, w as u32) + pad) * h, 6),
            min_stride(fmt, w as u32) + pad,
        )],
    }
}

fn planes_of(bufs: &[(Vec<u8>, usize)]) -> Vec<Plane<'_>> {
    bufs.iter()
        .map(|(data, stride)| Plane {
            data,
            stride: *stride,
        })
        .collect()
}

/// Converted and halved in one pass: exactly what converting at full size
/// and then halving gives, in every format a camera sends that way.
#[test]
fn converting_at_half_size_is_converting_then_halving() {
    use crate::calling::webrtc_video::scale_i420;
    use PixelFormat::*;
    let (w, h) = (24u32, 16u32);
    for fmt in [I420, Yv12, Nv12, Nv21, YUYV, YVYU, UYVY] {
        for pad in [0, 3] {
            let bufs = picture(fmt, w as usize, h as usize, pad);
            let planes = planes_of(&bufs);
            let full = to_i420(fmt, w, h, &planes).unwrap();
            let half = to_i420_for(fmt, w, h, &planes, (w / 2, h / 2)).unwrap();
            assert_eq!((half.width, half.height), (w / 2, h / 2), "{fmt:?}");
            assert_eq!(
                half.data,
                scale_i420(&full.data, w, h, w / 2, h / 2),
                "{fmt:?} pad {pad}"
            );
            // A size that isn't half: the full picture, for fit to scale.
            let other = to_i420_for(fmt, w, h, &planes, (18, 12)).unwrap();
            assert_eq!(other.data, full.data, "{fmt:?}");
        }
    }
    // Sides that don't halve twice, and RGB: converted at full size.
    let bufs = picture(YUYV, 20, 14, 0);
    let f = to_i420_for(YUYV, 20, 14, &planes_of(&bufs), (10, 7)).unwrap();
    assert_eq!((f.width, f.height), (20, 14));
    let rgb = Rgb24 { r: 0, g: 1, b: 2 };
    let bufs = picture(rgb, 24, 16, 0);
    let f = to_i420_for(rgb, 24, 16, &planes_of(&bufs), (12, 8)).unwrap();
    assert_eq!((f.width, f.height), (24, 16));
    // Too short a buffer: nothing, as at full size.
    let short = noise(24 * 2 * 15, 7);
    let p = [Plane {
        data: &short,
        stride: 48,
    }];
    assert!(to_i420_for(YUYV, 24, 16, &p, (12, 8)).is_none());
}

/// A Motion JPEG frame (64x32, 4:2:0, ffmpeg's testsrc2 pattern) decoded
/// at half size on the CPU: what decoding at full size and then halving
/// gives. (Where the GPU decodes it, the frame is full size, for
/// `camera::fit` to bring down; its chroma differs a little.)
#[test]
fn motion_jpeg_at_half_size_is_decoding_then_halving() {
    use crate::calling::webrtc_video::scale_i420;
    let jpeg = include_bytes!("testdata/test64x32.jpg");
    let full = mjpg_to_i420_cpu(jpeg, None).unwrap();
    assert_eq!((full.width, full.height), (64, 32));
    let half = mjpg_to_i420_cpu(jpeg, Some((32, 16))).unwrap();
    assert_eq!((half.width, half.height), (32, 16));
    assert_eq!(half.data, scale_i420(&full.data, 64, 32, 32, 16));
    let other = mjpg_to_i420_cpu(jpeg, Some((48, 24))).unwrap();
    assert_eq!(other.data, full.data);
}
