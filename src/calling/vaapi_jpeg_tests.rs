// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

use super::*;

const J420: &[u8] = include_bytes!("testdata/test96x64_420.jpg");
const J422: &[u8] = include_bytes!("testdata/test96x64_422.jpg");
const GREY: &[u8] = include_bytes!("testdata/grey16x8.jpg");

#[test]
fn parses_a_baseline_jpeg() {
    let h = parse(J420).expect("headers");
    assert_eq!((h.width, h.height), (96, 64));
    let sampling: Vec<_> = h.components.iter().map(|c| (c.1, c.2)).collect();
    assert_eq!(sampling, [(2, 2), (1, 1), (1, 1)]);
    assert_eq!(h.rt_format(), Some(RT_YUV420));
    assert_eq!(h.scan.len(), 3);
    // 16x16 MCUs.
    assert_eq!(h.mcus(), 6 * 4);
    // The scan ends just before EOI.
    assert_eq!(&J420[h.data.1..h.data.1 + 2], &[0xFF, 0xD9]);
    assert!(h.data.0 < h.data.1);

    // ffmpeg's 4:2:2: luma 2x2, chroma 1x2, so still 16x16 MCUs.
    let h = parse(J422).expect("headers");
    assert_eq!(h.rt_format(), Some(RT_YUV422));
    assert_eq!(h.mcus(), 6 * 4);
    // A camera's 4:2:2 (2x1 / 1x1): 16x8 MCUs.
    let mut h = h;
    h.components = vec![(1, 2, 1, 0), (2, 1, 1, 1), (3, 1, 1, 1)];
    assert_eq!(h.rt_format(), Some(RT_YUV422));
    assert_eq!(h.mcus(), 6 * 8);
    // Not one the GPU path takes: 4:1:1.
    h.components = vec![(1, 4, 1, 0), (2, 1, 1, 1), (3, 1, 1, 1)];
    assert_eq!(h.rt_format(), None);

    // Greyscale: one component, 8x8 MCUs.
    h.components = vec![(1, 1, 1, 0)];
    h.scan = vec![(1, 0, 0)];
    assert_eq!(h.rt_format(), Some(RT_YUV400));
    assert_eq!(h.mcus(), 12 * 8);
}

#[test]
fn leaves_what_it_cannot_take_to_the_cpu() {
    // Progressive: SOF0 turned into SOF2.
    let mut p = J420.to_vec();
    let sof = p.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
    p[sof + 1] = 0xC2;
    assert!(parse(&p).is_none());
    // Cut short, not a JPEG, empty.
    assert!(parse(&J420[..J420.len() / 3]).is_none());
    assert!(parse(b"not a jpeg").is_none());
    assert!(parse(&[]).is_none());
    // A SOF whose segment stops short of its height, width or components
    // (length 3 and 4 leave one or two bytes): refused, not a panic.
    for len in 2..=8u8 {
        let mut p = vec![0xFF, 0xD8, 0xFF, 0xC0, 0, len];
        p.extend((0..len - 2).map(|i| if i == 0 { 8 } else { 0x20 }));
        for marker in [0xC0, 0xC1] {
            p[3] = marker;
            assert!(parse(&p).is_none(), "SOF of length {len}");
        }
    }
    // Every truncation is refused or parsed, never a panic.
    for n in 0..J422.len() {
        let _ = parse(&J422[..n]);
    }
}

#[test]
fn the_default_tables_are_complete() {
    let (dc, ac) = default_tables();
    for (counts, values) in dc.iter().chain(ac.iter()) {
        assert_eq!(
            counts.iter().map(|&c| c as usize).sum::<usize>(),
            values.len()
        );
    }
    assert_eq!(ac[0].1.len(), 162);
    assert_eq!(ac[1].1.len(), 162);
}

#[test]
fn the_structs_are_libvas_size() {
    // sizeof in C with libva 2.24.0's headers (x86-64).
    assert_eq!(std::mem::size_of::<PictureParameter>(), 1060);
    assert_eq!(std::mem::size_of::<IqMatrix>(), 276);
    assert_eq!(std::mem::size_of::<HuffmanBuffer>(), 436);
    assert_eq!(std::mem::size_of::<SliceParameter>(), 56);
    assert_eq!(std::mem::size_of::<Image>(), 120);
    assert_eq!(std::mem::size_of::<ConfigAttrib>(), 8);
}

/// Luma PSNR of two I420 frames of one size.
fn psnr(a: &[u8], b: &[u8]) -> f64 {
    let mse = a
        .iter()
        .zip(b)
        .map(|(&x, &y)| (x as f64 - y as f64).powi(2))
        .sum::<f64>()
        / a.len() as f64;
    if mse == 0.0 {
        f64::INFINITY
    } else {
        10.0 * (255.0f64 * 255.0 / mse).log10()
    }
}

/// ffmpeg's decode of J420 (studio-range I420), the reference.
const J420_FFMPEG: &[u8] = include_bytes!("testdata/test96x64_420.ffmpeg.yuv");

#[test]
fn the_gpu_decodes_as_the_cpu_does() {
    let Some(mut dec) = Decoder::open() else {
        eprintln!("no VA-API JPEG decoder here: skipped");
        return;
    };
    for (name, jpeg) in [("420", J420), ("422", J422), ("grey", GREY)] {
        let h = parse(jpeg).unwrap();
        let gpu = dec
            .decode(jpeg, &h)
            .unwrap_or_else(|| panic!("{name}: the GPU decode failed"));
        let cpu = super::super::pixfmt::mjpg_to_i420_cpu(jpeg, None).unwrap();
        assert_eq!((gpu.width, gpu.height), (cpu.width, cpu.height), "{name}");
        assert_eq!(gpu.data.len(), cpu.data.len(), "{name}");
        let y = (gpu.width * gpu.height) as usize;
        let luma = psnr(&gpu.data[..y], &cpu.data[..y]);
        let chroma = psnr(&gpu.data[y..], &cpu.data[y..]);
        eprintln!("{name}: against the CPU: luma {luma:.1} dB, chroma {chroma:.1} dB");
        assert!(luma > 45.0, "{name}: luma {luma:.1} dB");
        // The CPU decoder's chroma is stretched and shrunk back (softer
        // at colour edges); the GPU's is the picture's own.
        assert!(chroma > 25.0, "{name}: chroma {chroma:.1} dB");
    }
    // Against ffmpeg: the same picture, to rounding.
    let gpu = dec.decode(J420, &parse(J420).unwrap()).unwrap();
    let y = 96 * 64;
    let luma = psnr(&gpu.data[..y], &J420_FFMPEG[..y]);
    let chroma = psnr(&gpu.data[y..], &J420_FFMPEG[y..]);
    eprintln!("against ffmpeg: luma {luma:.1} dB, chroma {chroma:.1} dB");
    assert!(
        luma > 50.0 && chroma > 45.0,
        "luma {luma:.1} dB, chroma {chroma:.1} dB"
    );
}

/// A JPEG with one byte changed at `at` (counted from the segment's
/// marker, `marker`).
fn patched(jpeg: &[u8], marker: u8, at: usize, value: u8) -> Vec<u8> {
    let i = jpeg
        .windows(2)
        .position(|w| w == [0xFF, marker])
        .expect("marker");
    let mut out = jpeg.to_vec();
    out[i + at] = value;
    out
}

#[test]
fn corrupt_headers_go_to_the_cpu() {
    // Grey's one component with sampling 0x0 (a bit error in its SOF):
    // refused, not a division by zero.
    assert!(parse(GREY).is_some());
    // FF C0, length (2), precision, height (2), width (2), count, then
    // the component: id, sampling, table.
    assert!(parse(&patched(GREY, 0xC0, 11, 0x00)).is_none());
    assert!(parse(&patched(GREY, 0xC0, 11, 0x51)).is_none());
    // A scan with one of three components (the picture in several scans).
    assert!(parse(&patched(J420, 0xDA, 4, 1)).is_none());
}

/// An image of `fourcc`, `w`x`h`, its planes at `offsets` with `pitches`.
fn image(fourcc_: &[u8; 4], w: u16, h: u16, pitches: [u32; 3], offsets: [u32; 3]) -> Image {
    let mut i = Image::default();
    i.format.fourcc = fourcc(fourcc_);
    (i.width, i.height, i.pitches, i.offsets) = (w, h, pitches, offsets);
    i
}

/// A 4x2 picture's I420: luma `y` (4x2), then two U and two V.
fn i420(y: [u8; 8], u: [u8; 2], v: [u8; 2]) -> Vec<u8> {
    let (y_lim, c_lim) = super::super::pixfmt::studio_tables();
    let mut out: Vec<u8> = y.iter().map(|&p| y_lim[p as usize]).collect();
    out.extend(u.iter().chain(&v).map(|&c| c_lim[c as usize]));
    out
}

#[test]
fn mapped_images_of_each_layout_become_studio_range_i420() {
    let y = [0, 50, 100, 150, 200, 250, 255, 10];
    // NV12, with a padded pitch (6 for 4 columns).
    let mut d = vec![0u8; 6 * 2 + 6];
    for (r, row) in y.chunks(4).enumerate() {
        d[r * 6..r * 6 + 4].copy_from_slice(row);
    }
    d[12..16].copy_from_slice(&[200, 40, 202, 42]);
    let f = to_i420(&image(b"NV12", 4, 2, [6, 6, 0], [0, 12, 0]), &d, 4, 2).unwrap();
    assert_eq!(f.data, i420(y, [200, 202], [40, 42]));
    // I420 and YV12: the chroma planes the other way round.
    let mut d = y.to_vec();
    d.extend([30, 0, 220, 0]);
    let f = to_i420(&image(b"I420", 4, 2, [4, 2, 2], [0, 8, 10]), &d, 4, 2).unwrap();
    assert_eq!(f.data, i420(y, [30, 0], [220, 0]));
    let f = to_i420(&image(b"YV12", 4, 2, [4, 2, 2], [0, 8, 10]), &d, 4, 2).unwrap();
    assert_eq!(f.data, i420(y, [220, 0], [30, 0]));
    // YUY2: Y0 U Y1 V, the chroma of the two rows averaged.
    let mut d = Vec::new();
    for (r, row) in y.chunks(4).enumerate() {
        let (u, v) = if r == 0 { (100, 60) } else { (110, 70) };
        d.extend([row[0], u, row[1], v, row[2], u, row[3], v]);
    }
    let f = to_i420(&image(b"YUY2", 4, 2, [8, 0, 0], [0, 0, 0]), &d, 4, 2).unwrap();
    assert_eq!(f.data, i420(y, [105, 105], [65, 65]));
    // 422H: half-width chroma rows averaged; 444P: each 2x2 averaged.
    let mut d = y.to_vec();
    d.extend([10, 0, 30, 0, 200, 0, 220, 0]);
    let f = to_i420(&image(b"422H", 4, 2, [4, 2, 2], [0, 8, 12]), &d, 4, 2).unwrap();
    assert_eq!(f.data, i420(y, [20, 0], [210, 0]));
    let mut d = y.to_vec();
    d.extend([10, 10, 0, 0, 30, 30, 0, 0]);
    d.extend([200, 200, 0, 0, 220, 220, 0, 0]);
    let f = to_i420(&image(b"444P", 4, 2, [4, 4, 4], [0, 8, 16]), &d, 4, 2).unwrap();
    assert_eq!(f.data, i420(y, [20, 0], [210, 0]));
    // Grey: the chroma stays 128.
    let f = to_i420(&image(b"Y800", 4, 2, [4, 0, 0], [0, 0, 0]), &y, 4, 2).unwrap();
    assert_eq!(&f.data[..8], &i420(y, [0, 0], [0, 0])[..8]);
    assert_eq!(&f.data[8..], &[128; 4]);
}

#[test]
fn mapped_images_that_dont_add_up_are_refused() {
    let y = [7u8; 16];
    // A pitch shorter than a row, a buffer shorter than its planes, an
    // image smaller than the picture, a layout it doesn't know.
    assert!(to_i420(&image(b"Y800", 4, 2, [3, 0, 0], [0, 0, 0]), &y, 4, 2).is_none());
    assert!(to_i420(&image(b"YUY2", 4, 2, [6, 0, 0], [0, 0, 0]), &y, 4, 2).is_none());
    assert!(to_i420(&image(b"NV12", 4, 2, [4, 2, 0], [0, 8, 0]), &y, 4, 2).is_none());
    assert!(to_i420(&image(b"Y800", 4, 2, [4, 0, 0], [0, 0, 0]), &y[..7], 4, 2).is_none());
    assert!(to_i420(&image(b"Y800", 2, 2, [4, 0, 0], [0, 0, 0]), &y, 4, 2).is_none());
    assert!(to_i420(&image(b"RGBX", 4, 2, [16, 0, 0], [0, 0, 0]), &y, 4, 2).is_none());
}

/// `jpeg` with a segment inserted before its first segment of `before`.
fn inserted(jpeg: &[u8], before: u8, segment: &[u8]) -> Vec<u8> {
    let i = jpeg
        .windows(2)
        .position(|w| w == [0xFF, before])
        .expect("marker");
    [&jpeg[..i], segment, &jpeg[i..]].concat()
}

/// `jpeg` without its segments of `marker` (before the scan).
fn without(jpeg: &[u8], marker: u8) -> Vec<u8> {
    let mut out = jpeg[..2].to_vec();
    let mut i = 2;
    loop {
        let m = jpeg[i + 1];
        if m == 0xDA {
            out.extend_from_slice(&jpeg[i..]);
            return out;
        }
        let len = u16::from_be_bytes([jpeg[i + 2], jpeg[i + 3]]) as usize;
        if m != marker {
            out.extend_from_slice(&jpeg[i..i + 2 + len]);
        }
        i += 2 + len;
    }
}

/// Headers a camera or a corrupted frame may send: padding before a
/// marker and a restart interval are taken; a byte where a marker should
/// be, a precision other than 8, the other frame types, a 16-bit or fifth
/// quantisation table, a Huffman table of a third class or table, or with
/// more DC codes than there are DC values, and an EOI before the scan are
/// refused (the CPU decodes those), never read past.
#[test]
fn headers_a_peer_may_send_are_taken_or_refused() {
    let base = parse(J420).unwrap();
    // 0xFF fill before a marker (B.1.1.2).
    let padded = inserted(J420, 0xDB, &[0xFF, 0xFF]);
    let h = parse(&padded).expect("padding is taken");
    assert_eq!((h.width, h.height, h.data.0), (96, 64, base.data.0 + 2));
    // A restart interval, and one cut short.
    let h = parse(&inserted(J420, 0xDA, &[0xFF, 0xDD, 0, 4, 0, 16])).unwrap();
    assert_eq!(h.restart, 16);
    assert!(parse(&inserted(J420, 0xDA, &[0xFF, 0xDD, 0, 3, 0])).is_none());
    // Not a marker where one should be.
    let mut p = J420.to_vec();
    p[2] = 0x00;
    assert!(parse(&p).is_none(), "no marker after SOI");
    // A 12-bit frame.
    assert!(parse(&patched(J420, 0xC0, 4, 12)).is_none(), "precision 12");
    // The other frame types: lossless, hierarchical, arithmetic coded.
    for m in [0xC3, 0xC5, 0xC6, 0xC7, 0xC9, 0xCA, 0xCB, 0xCD, 0xCE, 0xCF] {
        assert!(parse(&patched(J420, 0xC0, 1, m)).is_none(), "SOF {m:#x}");
    }
    // Quantisation tables: 16-bit precision, a table number past 3.
    assert!(
        parse(&patched(J420, 0xDB, 4, 0x10)).is_none(),
        "a 16-bit table"
    );
    assert!(parse(&patched(J420, 0xDB, 4, 0x04)).is_none(), "table 4");
    // A quantisation table cut short in its segment.
    assert!(parse(&patched(J420, 0xDB, 3, 40)).is_none(), "a short DQT");
    // Huffman tables: class 2, table 2, 13 DC codes, 163 AC codes.
    assert!(parse(&patched(J420, 0xC4, 4, 0x20)).is_none(), "class 2");
    assert!(parse(&patched(J420, 0xC4, 4, 0x02)).is_none(), "table 2");
    let mut dc = vec![0xFF, 0xC4, 0, 3 + 16 + 13, 0x00];
    dc.extend([0, 13]);
    dc.extend([0; 14]);
    dc.extend(0..13);
    assert!(parse(&inserted(J420, 0xC0, &dc)).is_none(), "13 DC codes");
    let mut ac = vec![0xFF, 0xC4, 0, 3 + 16 + 163, 0x10];
    ac.extend([0, 0, 0, 0, 0, 0, 0, 163]);
    ac.extend([0; 8]);
    ac.extend((0..163).map(|v| v as u8));
    assert!(parse(&inserted(J420, 0xC0, &ac)).is_none(), "163 AC codes");
    // EOI before any scan (with bytes after it that read as a length, so
    // that the marker itself is what refuses it).
    assert!(parse(&[0xFF, 0xD8, 0xFF, 0xD9]).is_none());
    assert!(parse(&[0xFF, 0xD8, 0xFF, 0xD9, 0x00, 0x02]).is_none());
    assert!(parse(&inserted(J420, 0xDB, &[0xFF, 0xD9, 0x00, 0x02])).is_none());
    // A scan with no EOI after it.
    assert!(parse(&J420[..base.data.0 + 1]).is_none());
    // 4:4:4, and chroma planes sampled unlike each other.
    let mut h = base.clone();
    h.components = vec![(1, 1, 1, 0), (2, 1, 1, 0), (3, 1, 1, 0)];
    assert_eq!(h.rt_format(), Some(RT_YUV444));
    h.components = vec![(1, 2, 2, 0), (2, 1, 1, 0), (3, 2, 1, 0)];
    assert_eq!(h.rt_format(), None);
    h.components = vec![(1, 1, 1, 0), (2, 1, 1, 0)];
    assert_eq!(h.rt_format(), None, "two components");
}

/// What the driver is given for a JPEG: its size and components, the
/// quantisation tables it sent (and no others), its Huffman tables or
/// K.3's where a Motion JPEG leaves them out, and the scan.
#[test]
fn a_jpegs_headers_become_the_drivers_parameters() {
    let check = |jpeg: &[u8], restart: u16| {
        let h = parse(jpeg).unwrap();
        let (pic, iq, huff, slice) = parameters(&h);
        assert_eq!((pic.width, pic.height, pic.num_components), (96, 64, 3));
        let comps: Vec<_> = pic.components[..3]
            .iter()
            .map(|c| (c.id, c.h, c.v, c.tq))
            .collect();
        assert_eq!(comps, h.components);
        assert!(pic.components[3..].iter().all(|c| c.id == 0 && c.h == 0));
        for n in 0..4 {
            assert_eq!(iq.load[n] == 1, h.quant[n].is_some(), "table {n}");
            assert_eq!(iq.tables[n], h.quant[n].unwrap_or([0; 64]));
        }
        let (dc_k3, ac_k3) = default_tables();
        assert_eq!(huff.load, [1, 1]);
        for n in 0..2 {
            let (counts, values) = h.dc[n].clone().unwrap_or(dc_k3[n].clone());
            let t = &huff.tables[n];
            assert_eq!(t.num_dc, counts);
            assert_eq!(&t.dc[..values.len()], &values[..]);
            assert!(t.dc[values.len()..].iter().all(|&v| v == 0));
            let (counts, values) = h.ac[n].clone().unwrap_or(ac_k3[n].clone());
            assert_eq!(t.num_ac, counts);
            assert_eq!(&t.ac[..values.len()], &values[..]);
        }
        assert_eq!(slice.data_size as usize, h.data.1 - h.data.0);
        assert_eq!(
            (slice.num_components, slice.restart_interval, slice.num_mcus),
            (3, restart, 24)
        );
        let scan: Vec<_> = slice.components[..3]
            .iter()
            .map(|c| (c.selector, c.dc, c.ac))
            .collect();
        assert_eq!(scan, h.scan);
        assert_eq!(slice.components[3].selector, 0);
        h
    };
    let h = check(J420, 0);
    assert!(
        h.dc[0].is_some() && h.ac[1].is_some(),
        "the JPEG's own tables"
    );
    // A Motion JPEG's frame: no DHT (K.3's tables), a restart interval.
    let mjpeg = inserted(&without(J420, 0xC4), 0xDA, &[0xFF, 0xDD, 0, 4, 0, 6]);
    let h = check(&mjpeg, 6);
    assert!(h.dc.iter().chain(&h.ac).all(|t| t.is_none()));
}
