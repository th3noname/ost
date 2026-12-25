// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Camera pictures in the pixel formats cameras deliver (through V4L2 or
//! PipeWire, including libcamera's), converted to the I420 the encoder,
//! the video effects and the preview take: BT.601, studio range.

use super::camera::YuvFrame;

/// A camera's pixel format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// Planar 4:2:0, U then V (V4L2 YU12, SPA I420).
    I420,
    /// Planar 4:2:0, V then U.
    Yv12,
    /// Y plane, then interleaved U/V at half size.
    Nv12,
    /// Y plane, then interleaved V/U.
    Nv21,
    /// Packed 4:2:2: the byte offsets of Y0, U, Y1 and V in each 4 bytes
    /// (YUYV/YUY2, YVYU, UYVY).
    Packed422 { y0: u8, u: u8, y1: u8, v: u8 },
    /// 4 bytes a pixel (one unused or alpha): the offsets of R, G and B.
    Rgb32 { r: u8, g: u8, b: u8 },
    /// 3 bytes a pixel: the offsets of R, G and B.
    Rgb24 { r: u8, g: u8, b: u8 },
    /// Motion JPEG: each frame is a JPEG picture.
    Mjpg,
}

pub const YUYV: PixelFormat = PixelFormat::Packed422 {
    y0: 0,
    u: 1,
    y1: 2,
    v: 3,
};
pub const YVYU: PixelFormat = PixelFormat::Packed422 {
    y0: 0,
    v: 1,
    y1: 2,
    u: 3,
};
pub const UYVY: PixelFormat = PixelFormat::Packed422 {
    u: 0,
    y0: 1,
    v: 2,
    y1: 3,
};

impl PixelFormat {
    /// The format of a V4L2 fourcc (byte order as V4L2 documents it).
    pub fn from_fourcc(fourcc: &[u8; 4]) -> Option<Self> {
        use PixelFormat::*;
        let rgb32 = |r, g, b| Some(Rgb32 { r, g, b });
        match fourcc {
            b"YU12" => Some(I420),
            b"YV12" => Some(Yv12),
            b"NV12" => Some(Nv12),
            b"NV21" => Some(Nv21),
            b"YUYV" => Some(YUYV),
            b"YVYU" => Some(YVYU),
            b"UYVY" => Some(UYVY),
            b"MJPG" | b"JPEG" => Some(Mjpg),
            b"RGB3" => Some(Rgb24 { r: 0, g: 1, b: 2 }),
            b"BGR3" => Some(Rgb24 { r: 2, g: 1, b: 0 }),
            // ABGR32/XBGR32 and the old BGR32: B, G, R, A in memory.
            b"AR24" | b"XR24" | b"BGR4" => rgb32(2, 1, 0),
            // BGRA32/BGRX32: A, B, G, R.
            b"RA24" | b"RX24" => rgb32(3, 2, 1),
            // RGBA32/RGBX32: R, G, B, A.
            b"AB24" | b"XB24" => rgb32(0, 1, 2),
            // ARGB32/XRGB32 and the old RGB32: A, R, G, B.
            b"BA24" | b"BX24" | b"RGB4" => rgb32(1, 2, 3),
            _ => None,
        }
    }

    /// How well OST takes it: lower is better (uncompressed 4:2:x
    /// first, then RGB, Motion JPEG last as it costs a decode).
    pub fn rank(self) -> u8 {
        use PixelFormat::*;
        match self {
            Packed422 { .. } => 0,
            Nv12 | Nv21 => 1,
            I420 | Yv12 => 2,
            Rgb32 { .. } | Rgb24 { .. } => 3,
            Mjpg => 4,
        }
    }
}

/// One plane of a picture: its bytes and the bytes from one row to the
/// next.
#[derive(Clone, Copy)]
pub struct Plane<'a> {
    pub data: &'a [u8],
    pub stride: usize,
}

/// The planes of a picture held in one buffer (as V4L2 single-planar
/// formats and most PipeWire buffers hold it), `stride` being the first
/// plane's.
pub fn split(fmt: PixelFormat, h: u32, data: &[u8], stride: usize) -> Vec<Plane<'_>> {
    let (h, stride) = (h as usize, stride.max(1));
    let at = |from: usize| data.get(from.min(data.len())..).unwrap_or_default();
    match fmt {
        PixelFormat::I420 | PixelFormat::Yv12 => {
            let c_stride = stride / 2;
            let y_len = stride * h;
            let c_len = c_stride * h.div_ceil(2);
            vec![
                Plane { data, stride },
                Plane {
                    data: at(y_len),
                    stride: c_stride,
                },
                Plane {
                    data: at(y_len + c_len),
                    stride: c_stride,
                },
            ]
        }
        PixelFormat::Nv12 | PixelFormat::Nv21 => vec![
            Plane { data, stride },
            Plane {
                data: at(stride * h),
                stride,
            },
        ],
        _ => vec![Plane { data, stride }],
    }
}

/// The bytes a row of `w` pixels takes in the first plane (the stride
/// when the source gives none).
pub fn min_stride(fmt: PixelFormat, w: u32) -> usize {
    let w = w as usize;
    match fmt {
        PixelFormat::Packed422 { .. } => w * 2,
        PixelFormat::Rgb32 { .. } => w * 4,
        PixelFormat::Rgb24 { .. } => w * 3,
        _ => w,
    }
}

/// Convert a `w`x`h` picture to I420 (odd sides lose their last row or
/// column). `None` when the planes are too short for it or a JPEG doesn't
/// decode.
pub fn to_i420(fmt: PixelFormat, w: u32, h: u32, planes: &[Plane<'_>]) -> Option<YuvFrame> {
    if fmt == PixelFormat::Mjpg {
        return mjpg_to_i420(planes.first()?.data, None);
    }
    let (w, h) = ((w & !1) as usize, (h & !1) as usize);
    if w == 0 || h == 0 {
        return None;
    }
    let (cw, ch) = (w / 2, h / 2);
    let mut out = vec![0u8; w * h + 2 * cw * ch];
    let (y_out, c_out) = out.split_at_mut(w * h);
    let (u_out, v_out) = c_out.split_at_mut(cw * ch);
    // Every row a plane must hold: `len` bytes at `stride` apart.
    let fits = |p: &Plane<'_>, rows: usize, len: usize| {
        p.stride >= len && p.data.len() >= p.stride * (rows - 1) + len
    };
    match fmt {
        PixelFormat::I420 | PixelFormat::Yv12 => {
            let [yp, a, b] = planes else { return None };
            let (up, vp) = if fmt == PixelFormat::I420 {
                (a, b)
            } else {
                (b, a)
            };
            if !fits(yp, h, w) || !fits(up, ch, cw) || !fits(vp, ch, cw) {
                return None;
            }
            copy_plane(yp, w, h, y_out);
            copy_plane(up, cw, ch, u_out);
            copy_plane(vp, cw, ch, v_out);
        }
        PixelFormat::Nv12 | PixelFormat::Nv21 => {
            let [yp, uv] = planes else { return None };
            if !fits(yp, h, w) || !fits(uv, ch, w) {
                return None;
            }
            copy_plane(yp, w, h, y_out);
            let (ui, vi) = if fmt == PixelFormat::Nv12 {
                (0, 1)
            } else {
                (1, 0)
            };
            for row in 0..ch {
                let src = &uv.data[row * uv.stride..];
                for col in 0..cw {
                    u_out[row * cw + col] = src[col * 2 + ui];
                    v_out[row * cw + col] = src[col * 2 + vi];
                }
            }
        }
        PixelFormat::Packed422 { y0, u, y1, v } => {
            let p = planes.first()?;
            if !fits(p, h, w * 2) {
                return None;
            }
            let (y0, u, y1, v) = (y0 as usize, u as usize, y1 as usize, v as usize);
            for row in 0..h {
                let src = &p.data[row * p.stride..];
                let dst = &mut y_out[row * w..];
                for col in 0..cw {
                    let px = &src[col * 4..col * 4 + 4];
                    dst[col * 2] = px[y0];
                    dst[col * 2 + 1] = px[y1];
                }
            }
            // Chroma: the average of each pair of rows.
            for row in 0..ch {
                let a = &p.data[row * 2 * p.stride..];
                let b = &p.data[(row * 2 + 1) * p.stride..];
                for col in 0..cw {
                    let (pa, pb) = (&a[col * 4..], &b[col * 4..]);
                    u_out[row * cw + col] = avg2(pa[u], pb[u]);
                    v_out[row * cw + col] = avg2(pa[v], pb[v]);
                }
            }
        }
        PixelFormat::Rgb32 { r, g, b } | PixelFormat::Rgb24 { r, g, b } => {
            let p = planes.first()?;
            let bpp = if matches!(fmt, PixelFormat::Rgb32 { .. }) {
                4
            } else {
                3
            };
            if !fits(p, h, w * bpp) {
                return None;
            }
            let (r, g, b) = (r as usize, g as usize, b as usize);
            for row in 0..ch {
                let rows = [
                    &p.data[row * 2 * p.stride..],
                    &p.data[(row * 2 + 1) * p.stride..],
                ];
                for col in 0..cw {
                    let (mut sr, mut sg, mut sb) = (0i32, 0i32, 0i32);
                    for (dy, src) in rows.iter().enumerate() {
                        for dx in 0..2 {
                            let px = &src[(col * 2 + dx) * bpp..];
                            let (pr, pg, pb) = (px[r] as i32, px[g] as i32, px[b] as i32);
                            y_out[(row * 2 + dy) * w + col * 2 + dx] = luma(pr, pg, pb);
                            (sr, sg, sb) = (sr + pr, sg + pg, sb + pb);
                        }
                    }
                    let (ar, ag, ab) = ((sr + 2) / 4, (sg + 2) / 4, (sb + 2) / 4);
                    u_out[row * cw + col] =
                        clamp(((-38 * ar - 74 * ag + 112 * ab + 128) >> 8) + 128);
                    v_out[row * cw + col] =
                        clamp(((112 * ar - 94 * ag - 18 * ab + 128) >> 8) + 128);
                }
            }
        }
        PixelFormat::Mjpg => unreachable!(),
    }
    Some(YuvFrame {
        width: w as u32,
        height: h as u32,
        data: out,
    })
}

/// [`to_i420`] for a picture to be brought down to fit in `want`: when
/// that's exactly half its size (a 1280x720 camera for a call's 640x360),
/// converted and halved in one pass, without the full-size frame. The
/// same picture as converting and then halving with
/// `webrtc_video::scale_i420` (TASK-0867: once scaling was cheap, the
/// full-size conversion was the camera thread's biggest cost). Otherwise,
/// for RGB, and for Motion JPEG the GPU decodes, the full-size picture,
/// for `camera::fit` to bring down.
pub fn to_i420_for(
    fmt: PixelFormat,
    w: u32,
    h: u32,
    planes: &[Plane<'_>],
    want: (u32, u32),
) -> Option<YuvFrame> {
    if fmt == PixelFormat::Mjpg {
        return mjpg_to_i420(planes.first()?.data, Some(want));
    }
    let (ew, eh) = (w & !1, h & !1);
    if halves(ew, eh, want)
        && let Some(f) = to_i420_half(fmt, ew as usize, eh as usize, planes)
    {
        return Some(f);
    }
    to_i420(fmt, w, h, planes)
}

/// Whether exactly half of `w`x`h` is what fits in `want` (as
/// `camera::fit` works it out), with sides that halve twice (the chroma).
fn halves(w: u32, h: u32, want: (u32, u32)) -> bool {
    w.is_multiple_of(4)
        && h.is_multiple_of(4)
        && w > 0
        && h > 0
        && fit_within(w, h, want.0.max(2), want.1.max(2)) == (w / 2, h / 2)
}

/// A `w`x`h` picture (sides a multiple of 4) as I420 at half its size:
/// `None` for RGB, or when the planes are too short.
fn to_i420_half(fmt: PixelFormat, w: usize, h: usize, planes: &[Plane<'_>]) -> Option<YuvFrame> {
    let (ow, oh) = (w / 2, h / 2);
    let (cw, ch) = (ow / 2, oh / 2);
    let fits = |p: &Plane<'_>, rows: usize, len: usize| {
        p.stride >= len && p.data.len() >= p.stride * (rows - 1) + len
    };
    let mut out = vec![0u8; ow * oh + 2 * cw * ch];
    let (y_out, c_out) = out.split_at_mut(ow * oh);
    let (u_out, v_out) = c_out.split_at_mut(cw * ch);
    match fmt {
        PixelFormat::I420 | PixelFormat::Yv12 => {
            let [yp, a, b] = planes else { return None };
            let (up, vp) = if fmt == PixelFormat::I420 {
                (a, b)
            } else {
                (b, a)
            };
            if !fits(yp, h, w) || !fits(up, h / 2, w / 2) || !fits(vp, h / 2, w / 2) {
                return None;
            }
            half_plane::<1, 0>(yp, y_out, ow);
            half_plane::<1, 0>(up, u_out, cw);
            half_plane::<1, 0>(vp, v_out, cw);
        }
        PixelFormat::Nv12 | PixelFormat::Nv21 => {
            let [yp, uv] = planes else { return None };
            if !fits(yp, h, w) || !fits(uv, h / 2, w) {
                return None;
            }
            let (u_out, v_out) = if fmt == PixelFormat::Nv12 {
                (u_out, v_out)
            } else {
                (v_out, u_out)
            };
            half_plane::<1, 0>(yp, y_out, ow);
            half_plane::<2, 0>(uv, u_out, cw);
            half_plane::<2, 1>(uv, v_out, cw);
        }
        // Every packed 4:2:2 layout has its second luma two bytes after
        // the first. The byte offsets are type parameters, so the loops
        // are vectorised (3x faster than with offsets known only at run
        // time).
        PixelFormat::Packed422 { y0, u, y1, v } if y0 <= 1 && y1 == y0 + 2 && u < 4 && v < 4 => {
            let p = planes.first()?;
            if !fits(p, h, w * 2) {
                return None;
            }
            if y0 == 0 {
                half_plane::<2, 0>(p, y_out, ow);
            } else {
                half_plane::<2, 1>(p, y_out, ow);
            }
            for (c, out) in [(u, u_out), (v, v_out)] {
                match c {
                    0 => quarter_422::<0>(p, out, cw),
                    1 => quarter_422::<1>(p, out, cw),
                    2 => quarter_422::<2>(p, out, cw),
                    _ => quarter_422::<3>(p, out, cw),
                }
            }
        }
        _ => return None,
    }
    Some(YuvFrame {
        width: ow as u32,
        height: oh as u32,
        data: out,
    })
}

/// `out` (rows `ow` wide) as the average of each 2x2 block of a plane's
/// samples, sample `x` of a row being byte `x * STEP + OFF`.
fn half_plane<const STEP: usize, const OFF: usize>(p: &Plane<'_>, out: &mut [u8], ow: usize) {
    let len = 2 * ow * STEP;
    for (y, row) in out.chunks_exact_mut(ow).enumerate() {
        let (a, b) = (2 * y * p.stride, (2 * y + 1) * p.stride);
        let (a, b) = (&p.data[a..a + len], &p.data[b..b + len]);
        for ((o, pa), pb) in row
            .iter_mut()
            .zip(a.chunks_exact(2 * STEP))
            .zip(b.chunks_exact(2 * STEP))
        {
            let sum =
                pa[OFF] as u16 + pa[STEP + OFF] as u16 + pb[OFF] as u16 + pb[STEP + OFF] as u16;
            *o = ((sum + 2) >> 2) as u8;
        }
    }
}

/// One chroma plane of packed 4:2:2 (byte `C` of each 4) at a quarter of
/// the picture's width and height (rows `cw` wide): each pair of rows
/// averaged, as [`to_i420`] does, then each 2x2 block of those.
fn quarter_422<const C: usize>(p: &Plane<'_>, out: &mut [u8], cw: usize) {
    let len = 8 * cw;
    for (y, row) in out.chunks_exact_mut(cw).enumerate() {
        let r = |k: usize| {
            let at = (4 * y + k) * p.stride;
            p.data[at..at + len].chunks_exact(8)
        };
        for ((((o, p0), p1), p2), p3) in row.iter_mut().zip(r(0)).zip(r(1)).zip(r(2)).zip(r(3)) {
            let top = avg2(p0[C], p1[C]) as u16 + avg2(p0[C + 4], p1[C + 4]) as u16;
            let bottom = avg2(p2[C], p3[C]) as u16 + avg2(p2[C + 4], p3[C + 4]) as u16;
            *o = ((top + bottom + 2) >> 2) as u8;
        }
    }
}

fn copy_plane(p: &Plane<'_>, w: usize, h: usize, out: &mut [u8]) {
    for row in 0..h {
        out[row * w..(row + 1) * w].copy_from_slice(&p.data[row * p.stride..row * p.stride + w]);
    }
}

fn avg2(a: u8, b: u8) -> u8 {
    (a as u16 + b as u16).div_ceil(2) as u8
}

fn clamp(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

/// BT.601 studio-range luma of an RGB pixel.
fn luma(r: i32, g: i32, b: i32) -> u8 {
    clamp(((66 * r + 129 * g + 25 * b + 128) >> 8) + 16)
}

/// Full range to studio range, Y 16..235 and Cb/Cr 16..240, as tables
/// (the arithmetic worked out once per value).
pub(crate) fn studio_tables() -> &'static ([u8; 256], [u8; 256]) {
    static T: std::sync::OnceLock<([u8; 256], [u8; 256])> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let y = std::array::from_fn(|y| (16 + (y as u32 * 219 + 127) / 255) as u8);
        let c = std::array::from_fn(|c| {
            let d = c as i32 - 128;
            (128 + (d * 224 + 127 * d.signum()) / 255) as u8
        });
        (y, c)
    })
}

/// Decode a Motion JPEG frame (full-range YCbCr, as JFIF has it) to
/// studio-range I420: on the GPU where it can (vaapi_jpeg), at full size
/// for `camera::fit` to bring down; else here.
fn mjpg_to_i420(jpeg: &[u8], want: Option<(u32, u32)>) -> Option<YuvFrame> {
    #[cfg(target_os = "linux")]
    if let Some(f) = super::vaapi_jpeg::decode(jpeg) {
        return Some(f);
    }
    mjpg_to_i420_cpu(jpeg, want)
}

/// [`mjpg_to_i420`] on the CPU (zune-jpeg): at half its size when that's
/// what fits in `want` (the same picture as [`to_i420_for`]'s other
/// formats give).
pub fn mjpg_to_i420_cpu(jpeg: &[u8], want: Option<(u32, u32)>) -> Option<YuvFrame> {
    use zune_jpeg::JpegDecoder;
    use zune_jpeg::zune_core::bytestream::ZCursor;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;

    let mut probe = JpegDecoder::new(ZCursor::new(jpeg));
    probe.decode_headers().ok()?;
    let gray = probe.input_colorspace() == Some(ColorSpace::Luma);
    let out_space = if gray {
        ColorSpace::Luma
    } else {
        ColorSpace::YCbCr
    };
    let mut decoder = JpegDecoder::new_with_options(
        ZCursor::new(jpeg),
        DecoderOptions::default().jpeg_set_out_colorspace(out_space),
    );
    let px = decoder.decode().ok()?;
    let info = decoder.info()?;
    let (sw, sh) = (info.width as usize, info.height as usize);
    let bpp = if gray { 1 } else { 3 };
    if px.len() < sw * sh * bpp {
        return None;
    }
    let (w, h) = (sw & !1, sh & !1);
    if w == 0 || h == 0 {
        return None;
    }
    let (y_lim, c_lim) = studio_tables();
    if want.is_some_and(|want| halves(w as u32, h as u32, want)) {
        return Some(ycbcr_half(
            &px,
            sw,
            (w, h),
            gray,
            |y| y_lim[y as usize],
            |c| c_lim[c as usize],
        ));
    }
    let (cw, ch) = (w / 2, h / 2);
    let mut out = vec![128u8; w * h + 2 * cw * ch];
    let (y_out, c_out) = out.split_at_mut(w * h);
    let (u_out, v_out) = c_out.split_at_mut(cw * ch);
    for (row, dst) in y_out.chunks_exact_mut(w).enumerate() {
        let src = &px[row * sw * bpp..][..w * bpp];
        for (o, p) in dst.iter_mut().zip(src.chunks_exact(bpp)) {
            *o = y_lim[p[0] as usize];
        }
    }
    if !gray {
        for row in 0..ch {
            let top = &px[row * 2 * sw * 3..][..w * 3];
            let bottom = &px[(row * 2 + 1) * sw * 3..][..w * 3];
            let (u, v) = (&mut u_out[row * cw..][..cw], &mut v_out[row * cw..][..cw]);
            for (col, (t, b)) in top
                .as_chunks::<6>()
                .0
                .iter()
                .zip(bottom.as_chunks::<6>().0)
                .enumerate()
            {
                let cb = t[1] as u32 + t[4] as u32 + b[1] as u32 + b[4] as u32;
                let cr = t[2] as u32 + t[5] as u32 + b[2] as u32 + b[5] as u32;
                u[col] = c_lim[((cb + 2) / 4) as usize];
                v[col] = c_lim[((cr + 2) / 4) as usize];
            }
        }
    }
    Some(YuvFrame {
        width: w as u32,
        height: h as u32,
        data: out,
    })
}

/// A decoded JPEG (`sw` pixels a row, `bpp` 1 or 3) at half of `w`x`h`
/// (a multiple of 4): each 2x2 block of studio-range luma averaged, and
/// each 2x2 block of the 2x2-averaged chroma; the values converting at
/// full size and then halving give.
fn ycbcr_half(
    px: &[u8],
    sw: usize,
    (w, h): (usize, usize),
    gray: bool,
    y_lim: impl Fn(u8) -> u8,
    c_lim: impl Fn(u32) -> u8,
) -> YuvFrame {
    let bpp = if gray { 1 } else { 3 };
    let (ow, oh) = (w / 2, h / 2);
    let cw = ow / 2;
    let mut out = vec![128u8; ow * oh * 3 / 2];
    let (y_out, c_out) = out.split_at_mut(ow * oh);
    let (u_out, v_out) = c_out.split_at_mut(ow * oh / 4);
    let at = |row: usize, col: usize, k: usize| px[(row * sw + col) * bpp + k];
    for (y, row) in y_out.chunks_exact_mut(ow).enumerate() {
        for (x, o) in row.iter_mut().enumerate() {
            let sum: u16 = [(0, 0), (0, 1), (1, 0), (1, 1)]
                .iter()
                .map(|&(dy, dx)| y_lim(at(2 * y + dy, 2 * x + dx, 0)) as u16)
                .sum();
            *o = ((sum + 2) >> 2) as u8;
        }
    }
    if !gray {
        // A full-size chroma sample: its 2x2 block averaged.
        let full = |row: usize, col: usize, k: usize| {
            let sum: u32 = [(0, 0), (0, 1), (1, 0), (1, 1)]
                .iter()
                .map(|&(dy, dx)| at(2 * row + dy, 2 * col + dx, k) as u32)
                .sum();
            c_lim((sum + 2) / 4) as u16
        };
        for (plane, k) in [(&mut *u_out, 1), (&mut *v_out, 2)] {
            for (y, row) in plane.chunks_exact_mut(cw).enumerate() {
                for (x, o) in row.iter_mut().enumerate() {
                    let sum = full(2 * y, 2 * x, k)
                        + full(2 * y, 2 * x + 1, k)
                        + full(2 * y + 1, 2 * x, k)
                        + full(2 * y + 1, 2 * x + 1, k);
                    *o = ((sum + 2) >> 2) as u8;
                }
            }
        }
    }
    YuvFrame {
        width: ow as u32,
        height: oh as u32,
        data: out,
    }
}

/// The size a `w`x`h` picture is brought down to so it fits in
/// `max_w`x`max_h` (never enlarged; even sides).
pub fn fit_within(w: u32, h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if w <= max_w && h <= max_h {
        return (w & !1, h & !1);
    }
    let scale = (max_w as f64 / w as f64).min(max_h as f64 / h as f64);
    let even = |v: f64| ((v as u32) & !1).max(2);
    (even(w as f64 * scale), even(h as f64 * scale))
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    /// A 4x2 picture's I420 planes, for checking each format against.
    fn expect(frame: &YuvFrame, y: &[u8], u: &[u8], v: &[u8]) {
        let n = (frame.width * frame.height) as usize;
        let c = n / 4;
        assert_eq!(&frame.data[..n], y, "Y");
        assert_eq!(&frame.data[n..n + c], u, "U");
        assert_eq!(&frame.data[n + c..], v, "V");
    }

    #[test]
    fn fourccs_map_to_formats() {
        assert_eq!(PixelFormat::from_fourcc(b"YUYV"), Some(YUYV));
        assert_eq!(PixelFormat::from_fourcc(b"MJPG"), Some(PixelFormat::Mjpg));
        assert_eq!(
            PixelFormat::from_fourcc(b"XR24"),
            Some(PixelFormat::Rgb32 { r: 2, g: 1, b: 0 })
        );
        // Bayer and other raw sensor formats aren't pictures OST can show.
        assert_eq!(PixelFormat::from_fourcc(b"BA10"), None);
        assert_eq!(PixelFormat::from_fourcc(b"pRAA"), None);
        assert_eq!(PixelFormat::from_fourcc(b"GREY"), None);
    }

    #[test]
    fn packed_422_formats_split_into_planes() {
        // Two rows of 4 pixels; the chroma of a pair of rows is averaged.
        let yuyv = [
            10, 100, 11, 200, 12, 101, 13, 201, //
            20, 102, 21, 202, 22, 103, 23, 203,
        ];
        let f = to_i420(YUYV, 4, 2, &split(YUYV, 2, &yuyv, 8)).unwrap();
        expect(
            &f,
            &[10, 11, 12, 13, 20, 21, 22, 23],
            &[101, 102],
            &[201, 202],
        );
        let uyvy = [
            100, 10, 200, 11, 101, 12, 201, 13, //
            102, 20, 202, 21, 103, 22, 203, 23,
        ];
        let f = to_i420(UYVY, 4, 2, &split(UYVY, 2, &uyvy, 8)).unwrap();
        expect(
            &f,
            &[10, 11, 12, 13, 20, 21, 22, 23],
            &[101, 102],
            &[201, 202],
        );
    }

    #[test]
    fn semi_planar_and_planar_formats_honour_strides() {
        // NV12 with 2 bytes of padding a row.
        let nv12 = [
            1, 2, 3, 4, 0, 0, //
            5, 6, 7, 8, 0, 0, //
            50, 60, 51, 61, 0, 0,
        ];
        let f = to_i420(
            PixelFormat::Nv12,
            4,
            2,
            &split(PixelFormat::Nv12, 2, &nv12, 6),
        );
        expect(&f.unwrap(), &[1, 2, 3, 4, 5, 6, 7, 8], &[50, 51], &[60, 61]);
        let f = to_i420(
            PixelFormat::Nv21,
            4,
            2,
            &split(PixelFormat::Nv21, 2, &nv12, 6),
        );
        expect(&f.unwrap(), &[1, 2, 3, 4, 5, 6, 7, 8], &[60, 61], &[50, 51]);
        let yv12 = [1, 2, 3, 4, 5, 6, 7, 8, 60, 61, 50, 51];
        let f = to_i420(
            PixelFormat::Yv12,
            4,
            2,
            &split(PixelFormat::Yv12, 2, &yv12, 4),
        );
        expect(&f.unwrap(), &[1, 2, 3, 4, 5, 6, 7, 8], &[50, 51], &[60, 61]);
        // Separate planes, as PipeWire may hand them over.
        let (y, u, v) = ([1u8, 2, 3, 4, 5, 6, 7, 8], [50u8, 51], [60u8, 61]);
        let planes = [
            Plane {
                data: &y,
                stride: 4,
            },
            Plane {
                data: &u,
                stride: 2,
            },
            Plane {
                data: &v,
                stride: 2,
            },
        ];
        let f = to_i420(PixelFormat::I420, 4, 2, &planes).unwrap();
        expect(&f, &y, &u, &v);
    }

    #[test]
    fn rgb_formats_convert_to_studio_range() {
        // White, black, red, blue in BGRx, twice.
        let row = [255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 255, 0, 255, 0, 0, 0];
        let bgrx: Vec<u8> = row.iter().chain(row.iter()).copied().collect();
        let fmt = PixelFormat::Rgb32 { r: 2, g: 1, b: 0 };
        let f = to_i420(fmt, 4, 2, &split(fmt, 2, &bgrx, 16)).unwrap();
        assert_eq!(&f.data[..4], &[235, 16, 82, 41]);
        // A grey average (white + black) has neutral chroma.
        assert_eq!(f.data[8], 128);
        assert_eq!(f.data[10], 128);
        // RGB24 (as libcamera's soft ISP gives it) reads the same.
        let rgb: Vec<u8> = bgrx.chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
        let fmt = PixelFormat::Rgb24 { r: 0, g: 1, b: 2 };
        let g = to_i420(fmt, 4, 2, &split(fmt, 2, &rgb, 12)).unwrap();
        assert_eq!(f.data, g.data);
    }

    #[test]
    fn short_buffers_and_odd_sides() {
        assert!(to_i420(YUYV, 4, 2, &split(YUYV, 2, &[0; 15], 8)).is_none());
        assert!(
            to_i420(
                PixelFormat::Mjpg,
                4,
                2,
                &[Plane {
                    data: &[1, 2, 3],
                    stride: 0
                }]
            )
            .is_none()
        );
        // 5x3 YUYV keeps 4x2.
        let f = to_i420(YUYV, 5, 3, &split(YUYV, 3, &[16; 30], 10)).unwrap();
        assert_eq!((f.width, f.height, f.data.len()), (4, 2, 12));
    }

    #[test]
    fn large_pictures_are_fitted() {
        assert_eq!(fit_within(1920, 1080, 640, 360), (640, 360));
        assert_eq!(fit_within(640, 480, 640, 360), (480, 360));
        assert_eq!(fit_within(320, 240, 640, 360), (320, 240));
    }

    /// A colour JPEG (17x9, ffmpeg's testsrc2 scaled) decodes as the per-point
    /// arithmetic this replaced would: full to studio range, chroma the
    /// rounded mean of each 2x2 block, the odd column and row left out.
    #[test]
    fn colour_motion_jpeg_frames_decode_as_the_per_point_arithmetic() {
        use zune_jpeg::JpegDecoder;
        use zune_jpeg::zune_core::bytestream::ZCursor;
        use zune_jpeg::zune_core::colorspace::ColorSpace;
        use zune_jpeg::zune_core::options::DecoderOptions;
        let jpeg = include_bytes!("testdata/colour17x9.jpg");
        // The CPU path: the GPU's chroma differs a little (its own IDCT).
        let f = mjpg_to_i420_cpu(jpeg, None).unwrap();
        assert_eq!((f.width, f.height), (16, 8));
        let mut d = JpegDecoder::new_with_options(
            ZCursor::new(&jpeg[..]),
            DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::YCbCr),
        );
        let px = d.decode().unwrap();
        let info = d.info().unwrap();
        assert_eq!((info.width, info.height), (17, 9));
        let (sw, w, h) = (17usize, 16usize, 8usize);
        let y_lim = |y: u8| (16 + (y as u32 * 219 + 127) / 255) as u8;
        let c_lim =
            |c: u32| (128 + ((c as i32 - 128) * 224 + 127 * (c as i32 - 128).signum()) / 255) as u8;
        let mut want = vec![0u8; w * h * 3 / 2];
        for row in 0..h {
            for col in 0..w {
                want[row * w + col] = y_lim(px[(row * sw + col) * 3]);
            }
        }
        let (cw, ch) = (w / 2, h / 2);
        for row in 0..ch {
            for col in 0..cw {
                let (mut cb, mut cr) = (0u32, 0u32);
                for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    let i = ((row * 2 + dy) * sw + col * 2 + dx) * 3;
                    cb += px[i + 1] as u32;
                    cr += px[i + 2] as u32;
                }
                want[w * h + row * cw + col] = c_lim((cb + 2) / 4);
                want[w * h + cw * ch + row * cw + col] = c_lim((cr + 2) / 4);
            }
        }
        assert_eq!(f.data, want);
        // A picture with colour in it (testsrc2's bars), not grey.
        assert!(f.data[w * h..].iter().any(|&c| c.abs_diff(128) > 30));
    }

    /// A tiny baseline JPEG (16x8, 4:2:0, solid mid grey made by
    /// ffmpeg) decodes to studio-range grey.
    #[test]
    fn motion_jpeg_frames_decode() {
        let jpeg = include_bytes!("testdata/grey16x8.jpg");
        let f = to_i420(
            PixelFormat::Mjpg,
            0,
            0,
            &[Plane {
                data: jpeg,
                stride: 0,
            }],
        )
        .unwrap();
        assert_eq!((f.width, f.height), (16, 8));
        let y = f.data[0] as i32;
        assert!((y - (16 + 128 * 219 / 255)).abs() <= 2, "Y {y}");
        assert!((f.data[16 * 8] as i32 - 128).abs() <= 2);
    }
}

#[cfg(test)]
#[path = "pixfmt_more_tests.rs"]
mod more_tests;

#[cfg(test)]
#[path = "pixfmt_planes_tests.rs"]
mod planes_tests;
