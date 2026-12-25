// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Motion JPEG decoded on the GPU (VA-API), as browsers decode a USB
//! camera's MJPEG: the picture is decoded by the graphics chip's JPEG
//! unit and only copied out, so the CPU does no Huffman decoding or IDCT.
//!
//! libva is loaded when first needed (`dlopen`): nothing is linked, so a
//! machine without it, or whose driver has no JPEG decoder, just keeps the
//! CPU decoder (zune-jpeg, in pixfmt). Any frame the GPU can't decode is
//! decoded on the CPU instead; a few failures in a row and the GPU isn't
//! asked again on that thread. `OST_VAAPI=0` turns it off.
//!
//! Struct layouts follow libva 2.x's va.h and va_dec_jpeg.h.

use std::cell::RefCell;
use std::ffi::{c_int, c_uint};

use super::camera::YuvFrame;
use super::vaapi::{ATTRIB_RT_FORMAT, ConfigAttrib, Device, Image, RT_YUV420, fourcc};

const PROFILE_JPEG_BASELINE: c_int = 12;
const ENTRYPOINT_VLD: c_int = 1;
const RT_YUV422: c_uint = 0x02;
const RT_YUV444: c_uint = 0x04;
const RT_YUV400: c_uint = 0x10;
const PICTURE_PARAMETER: c_int = 0;
const IQ_MATRIX: c_int = 1;
const SLICE_PARAMETER: c_int = 4;
const SLICE_DATA: c_int = 5;
const HUFFMAN_TABLE: c_int = 12;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PicComponent {
    id: u8,
    h: u8,
    v: u8,
    tq: u8,
}

#[repr(C)]
struct PictureParameter {
    width: u16,
    height: u16,
    components: [PicComponent; 255],
    num_components: u8,
    color_space: u8,
    rotation: u32,
    crop: [u16; 4],
    reserved: [u32; 5],
}

#[repr(C)]
struct IqMatrix {
    load: [u8; 4],
    tables: [[u8; 64]; 4],
    reserved: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct HuffTable {
    num_dc: [u8; 16],
    dc: [u8; 12],
    num_ac: [u8; 16],
    ac: [u8; 162],
    pad: [u8; 2],
}

#[repr(C)]
struct HuffmanBuffer {
    load: [u8; 2],
    tables: [HuffTable; 2],
    reserved: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SliceComponent {
    selector: u8,
    dc: u8,
    ac: u8,
}

#[repr(C)]
struct SliceParameter {
    data_size: u32,
    data_offset: u32,
    data_flag: u32,
    horizontal: u32,
    vertical: u32,
    components: [SliceComponent; 4],
    num_components: u8,
    restart_interval: u16,
    num_mcus: u32,
    reserved: [u32; 4],
}

/// A JPEG's headers, as VA-API takes them.
#[derive(Clone)]
pub(crate) struct Headers {
    pub width: u16,
    pub height: u16,
    /// (id, h, v, quantisation table) of each component.
    pub components: Vec<(u8, u8, u8, u8)>,
    quant: [Option<[u8; 64]>; 4],
    /// DC and AC tables 0 and 1: (counts of lengths 1..=16, values).
    dc: [Option<Table>; 2],
    ac: [Option<Table>; 2],
    /// (component id, DC table, AC table) of the scan.
    scan: Vec<(u8, u8, u8)>,
    restart: u16,
    /// Where the entropy-coded scan starts and ends (before EOI).
    data: (usize, usize),
}

impl Headers {
    /// The VA-API surface format, from the sampling (None: the GPU path
    /// doesn't take it).
    fn rt_format(&self) -> Option<c_uint> {
        match self.components.as_slice() {
            [_] => Some(RT_YUV400),
            // The chroma's subsampling, whatever factors express it (a
            // camera's 4:2:2 is 2x1 / 1x1; ffmpeg writes 2x2 / 1x2).
            [(_, yh, yv, _), (_, uh, uv, _), (_, vh, vv, _)]
                if (uh, uv) == (vh, vv) && *uh > 0 && *uv > 0 && yh % uh == 0 && yv % uv == 0 =>
            {
                match (yh / uh, yv / uv) {
                    (2, 2) => Some(RT_YUV420),
                    (2, 1) => Some(RT_YUV422),
                    (1, 1) => Some(RT_YUV444),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn mcus(&self) -> u32 {
        let hmax = self.components.iter().map(|c| c.1).max().unwrap_or(1) as u32;
        let vmax = self.components.iter().map(|c| c.2).max().unwrap_or(1) as u32;
        let (w, h) = (self.width as u32, self.height as u32);
        if self.scan.len() == 1 {
            // A single component's scan: 8x8 blocks of that component.
            let c = self.components.iter().find(|c| c.0 == self.scan[0].0);
            let (ch, cv) = c.map_or((1, 1), |c| (c.1 as u32, c.2 as u32));
            let (cw, chh) = ((w * ch).div_ceil(hmax), (h * cv).div_ceil(vmax));
            return cw.div_ceil(8) * chh.div_ceil(8);
        }
        w.div_ceil(8 * hmax) * h.div_ceil(8 * vmax)
    }
}

/// A Huffman table: the number of codes of each length 1..=16, and the
/// values.
type Table = ([u8; 16], Vec<u8>);

/// K.3 to K.6: the tables a Motion JPEG may leave out (its DHT): DC and
/// AC, each for luma and chroma.
fn default_tables() -> ([Table; 2], [Table; 2]) {
    let dc_values: Vec<u8> = (0..12).collect();
    let dc = [
        (
            [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0],
            dc_values.clone(),
        ),
        ([0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0], dc_values),
    ];
    let ac = [
        (
            [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7D],
            vec![
                0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51,
                0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xA1, 0x08, 0x23, 0x42, 0xB1, 0xC1,
                0x15, 0x52, 0xD1, 0xF0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0A, 0x16, 0x17, 0x18,
                0x19, 0x1A, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39,
                0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x53, 0x54, 0x55, 0x56, 0x57,
                0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x73, 0x74, 0x75,
                0x76, 0x77, 0x78, 0x79, 0x7A, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x92,
                0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7,
                0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA, 0xC2, 0xC3,
                0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6, 0xD7, 0xD8,
                0xD9, 0xDA, 0xE1, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF1, 0xF2,
                0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA,
            ],
        ),
        (
            [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77],
            vec![
                0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07,
                0x61, 0x71, 0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xA1, 0xB1, 0xC1, 0x09,
                0x23, 0x33, 0x52, 0xF0, 0x15, 0x62, 0x72, 0xD1, 0x0A, 0x16, 0x24, 0x34, 0xE1, 0x25,
                0xF1, 0x17, 0x18, 0x19, 0x1A, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x35, 0x36, 0x37, 0x38,
                0x39, 0x3A, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x53, 0x54, 0x55, 0x56,
                0x57, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x73, 0x74,
                0x75, 0x76, 0x77, 0x78, 0x79, 0x7A, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89,
                0x8A, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0xA2, 0xA3, 0xA4, 0xA5,
                0xA6, 0xA7, 0xA8, 0xA9, 0xAA, 0xB2, 0xB3, 0xB4, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBA,
                0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xD2, 0xD3, 0xD4, 0xD5, 0xD6,
                0xD7, 0xD8, 0xD9, 0xDA, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xE9, 0xEA, 0xF2,
                0xF3, 0xF4, 0xF5, 0xF6, 0xF7, 0xF8, 0xF9, 0xFA,
            ],
        ),
    ];
    (dc, ac)
}

/// A baseline JPEG's headers (None: not one the GPU path takes:
/// progressive, 12-bit, arithmetic coded, several scans, cut short).
pub(crate) fn parse(jpeg: &[u8]) -> Option<Headers> {
    if jpeg.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut h = Headers {
        width: 0,
        height: 0,
        components: Vec::new(),
        quant: [None; 4],
        dc: [None, None],
        ac: [None, None],
        scan: Vec::new(),
        restart: 0,
        data: (0, 0),
    };
    let mut i = 2;
    loop {
        // Markers may be padded with 0xFF.
        while *jpeg.get(i)? == 0xFF && *jpeg.get(i + 1)? == 0xFF {
            i += 1;
        }
        if *jpeg.get(i)? != 0xFF {
            return None;
        }
        let marker = *jpeg.get(i + 1)?;
        let len = u16::from_be_bytes([*jpeg.get(i + 2)?, *jpeg.get(i + 3)?]) as usize;
        let seg = jpeg.get(i + 4..i + 2 + len)?;
        match marker {
            // Baseline (C0) and extended sequential Huffman (C1).
            0xC0 | 0xC1 => {
                if *seg.first()? != 8 {
                    return None;
                }
                h.height = u16::from_be_bytes([*seg.get(1)?, *seg.get(2)?]);
                h.width = u16::from_be_bytes([*seg.get(3)?, *seg.get(4)?]);
                let n = *seg.get(5)? as usize;
                for c in 0..n {
                    let s = seg.get(6 + c * 3..9 + c * 3)?;
                    h.components.push((s[0], s[1] >> 4, s[1] & 15, s[2] & 3));
                }
            }
            // Other frames: progressive, lossless, arithmetic.
            0xC2 | 0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => return None,
            0xDB => {
                let mut s = seg;
                while !s.is_empty() {
                    let (pq, tq) = (s[0] >> 4, (s[0] & 15) as usize);
                    if pq != 0 || tq > 3 {
                        return None;
                    }
                    h.quant[tq] = Some(s.get(1..65)?.try_into().ok()?);
                    s = &s[65..];
                }
            }
            0xC4 => {
                let mut s = seg;
                while !s.is_empty() {
                    let (tc, th) = (s[0] >> 4, (s[0] & 15) as usize);
                    let counts: [u8; 16] = s.get(1..17)?.try_into().ok()?;
                    let n: usize = counts.iter().map(|&c| c as usize).sum();
                    let values = s.get(17..17 + n)?.to_vec();
                    if th > 1 || (tc == 0 && n > 12) || n > 162 {
                        return None;
                    }
                    match tc {
                        0 => h.dc[th] = Some((counts, values)),
                        1 => h.ac[th] = Some((counts, values)),
                        _ => return None,
                    }
                    s = &s[17 + n..];
                }
            }
            0xDD => h.restart = u16::from_be_bytes([*seg.first()?, *seg.get(1)?]),
            0xDA => {
                let n = *seg.first()? as usize;
                for c in 0..n {
                    let s = seg.get(1 + c * 2..3 + c * 2)?;
                    h.scan.push((s[0], s[1] >> 4, s[1] & 15));
                }
                let start = i + 2 + len;
                // The scan runs to EOI (restart markers are part of it).
                let mut end = jpeg.len();
                while end >= start + 2 && !(jpeg[end - 2] == 0xFF && jpeg[end - 1] == 0xD9) {
                    end -= 1;
                }
                if end < start + 2 {
                    return None;
                }
                h.data = (start, end - 2);
                break;
            }
            // EOI before a scan.
            0xD9 => return None,
            _ => {}
        }
        i += 2 + len;
    }
    let ok = h.width > 0
        && h.height > 0
        && !h.components.is_empty()
        && h.components.len() <= 3
        // Sampling factors are 1 to 4 (a corrupt 0 would divide by zero).
        && h.components.iter().all(|c| (1..=4).contains(&c.1) && (1..=4).contains(&c.2))
        // One interleaved scan with every component: a picture in
        // several scans isn't for the GPU path.
        && h.scan.len() == h.components.len()
        && h.components.iter().all(|c| h.quant[c.3 as usize].is_some())
        && h.scan.iter().all(|s| s.1 <= 1 && s.2 <= 1);
    ok.then_some(h)
}

/// The picture, quantisation, Huffman and slice parameters the driver is
/// given for a JPEG with headers `h` (tables the JPEG leaves out are
/// K.3's defaults).
fn parameters(h: &Headers) -> (PictureParameter, IqMatrix, HuffmanBuffer, SliceParameter) {
    let mut pic = PictureParameter {
        width: h.width,
        height: h.height,
        components: [PicComponent::default(); 255],
        num_components: h.components.len() as u8,
        color_space: 0,
        rotation: 0,
        crop: [0; 4],
        reserved: [0; 5],
    };
    for (p, &(id, hs, vs, tq)) in pic.components.iter_mut().zip(&h.components) {
        *p = PicComponent {
            id,
            h: hs,
            v: vs,
            tq,
        };
    }
    let mut iq = IqMatrix {
        load: [0; 4],
        tables: [[0; 64]; 4],
        reserved: [0; 4],
    };
    for (n, q) in h.quant.iter().enumerate() {
        if let Some(q) = q {
            iq.load[n] = 1;
            iq.tables[n] = *q;
        }
    }
    let (dc_default, ac_default) = default_tables();
    let empty = HuffTable {
        num_dc: [0; 16],
        dc: [0; 12],
        num_ac: [0; 16],
        ac: [0; 162],
        pad: [0; 2],
    };
    let mut huff = HuffmanBuffer {
        load: [1, 1],
        tables: [empty; 2],
        reserved: [0; 4],
    };
    for n in 0..2 {
        let (dcc, dcv) = h.dc[n].as_ref().unwrap_or(&dc_default[n]);
        let (acc, acv) = h.ac[n].as_ref().unwrap_or(&ac_default[n]);
        let t = &mut huff.tables[n];
        t.num_dc = *dcc;
        t.dc[..dcv.len()].copy_from_slice(dcv);
        t.num_ac = *acc;
        t.ac[..acv.len()].copy_from_slice(acv);
    }
    let (start, end) = h.data;
    let mut slice = SliceParameter {
        data_size: (end - start) as u32,
        data_offset: 0,
        data_flag: 0,
        horizontal: 0,
        vertical: 0,
        components: [SliceComponent::default(); 4],
        num_components: h.scan.len() as u8,
        restart_interval: h.restart,
        num_mcus: h.mcus(),
        reserved: [0; 4],
    };
    for (s, &(sel, dc, ac)) in slice.components.iter_mut().zip(&h.scan) {
        *s = SliceComponent {
            selector: sel,
            dc,
            ac,
        };
    }
    (pic, iq, huff, slice)
}

/// A JPEG decoder config for surfaces of format `rt`.
fn config(d: &Device, rt: c_uint) -> Option<u32> {
    let mut attrib = [ConfigAttrib {
        kind: ATTRIB_RT_FORMAT,
        value: rt,
    }];
    d.config(PROFILE_JPEG_BASELINE, ENTRYPOINT_VLD, &mut attrib)
}

struct Session {
    key: (u16, u16, c_uint),
    config: u32,
    surface: u32,
    context: u32,
}

struct Decoder {
    dev: Device,
    session: Option<Session>,
    failures: u32,
}

impl Decoder {
    /// The first render device whose driver decodes JPEG.
    fn open() -> Option<Decoder> {
        let dev = Device::open(|d| {
            let c = config(d, RT_YUV420);
            if let Some(c) = c {
                d.destroy_config(c);
            }
            c.is_some()
        })?;
        tracing::info!("camera: MJPEG decoded on the GPU (VA-API)");
        Some(Decoder {
            dev,
            session: None,
            failures: 0,
        })
    }

    fn end_session(&mut self) {
        if let Some(s) = self.session.take() {
            self.dev.destroy_context(s.context);
            self.dev.destroy_surface(s.surface);
            self.dev.destroy_config(s.config);
        }
    }

    fn session(&mut self, key: (u16, u16, c_uint)) -> Option<&Session> {
        if self.session.as_ref().is_some_and(|s| s.key != key) {
            self.end_session();
        }
        if self.session.is_none() {
            let config = config(&self.dev, key.2)?;
            let Some(surface) = self.dev.create_surface(key.2, key.0, key.1) else {
                self.dev.destroy_config(config);
                return None;
            };
            let Some(context) = self.dev.create_context(config, key.0, key.1, surface) else {
                self.dev.destroy_surface(surface);
                self.dev.destroy_config(config);
                return None;
            };
            self.session = Some(Session {
                key,
                config,
                surface,
                context,
            });
        }
        self.session.as_ref()
    }

    fn decode(&mut self, jpeg: &[u8], h: &Headers) -> Option<YuvFrame> {
        let rt = h.rt_format()?;
        let (context, surface) = {
            let s = self.session((h.width, h.height, rt))?;
            (s.context, s.surface)
        };

        let (pic, iq, huff, slice) = parameters(h);

        let mut bufs = Vec::with_capacity(5);
        let made = (|| {
            bufs.push(self.dev.buffer(context, PICTURE_PARAMETER, &pic)?);
            bufs.push(self.dev.buffer(context, IQ_MATRIX, &iq)?);
            bufs.push(self.dev.buffer(context, HUFFMAN_TABLE, &huff)?);
            bufs.push(self.dev.buffer(context, SLICE_PARAMETER, &slice)?);
            // (Only read: the buffer is a copy.)
            bufs.push(
                self.dev
                    .bytes(context, SLICE_DATA, &jpeg[h.data.0..h.data.1])?,
            );
            Some(())
        })();
        let began = made.is_some() && self.dev.begin_picture(context, surface);
        let rendered = began && self.dev.render(context, &mut bufs);
        // A begun picture is always ended, so a failed render leaves the
        // context ready for the next one.
        let ended = began && self.dev.end_picture(context);
        let decoded = rendered && ended && self.dev.sync(surface);
        for b in bufs {
            self.dev.destroy_buffer(b);
        }
        if !decoded {
            return None;
        }
        self.read(surface, h.width as usize, h.height as usize)
    }

    /// The decoded picture as studio-range I420.
    fn read(&self, surface: u32, w: usize, h: usize) -> Option<YuvFrame> {
        let image = self.dev.derive_image(surface)?;
        let frame = self
            .dev
            .with_mapped(&image, |data| to_i420(&image, data, w, h))
            .flatten();
        self.dev.destroy_image(image);
        frame
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        self.end_session();
    }
}

/// A mapped VA image (full-range, as JPEG has it) to studio-range I420,
/// with pixfmt's tables.
fn to_i420(image: &Image, data: &[u8], w: usize, h: usize) -> Option<YuvFrame> {
    let (w, h) = (w & !1, h & !1);
    if w == 0 || h == 0 || (image.width as usize) < w || (image.height as usize) < h {
        return None;
    }
    let (y_lim, c_lim) = super::pixfmt::studio_tables();
    // Plane `n`: `rows` rows of at least `row` bytes each (a pitch shorter
    // than a row fails the frame, which the CPU then decodes).
    let plane = |n: usize, rows: usize, row: usize| -> Option<(&[u8], usize)> {
        let (off, pitch) = (image.offsets[n] as usize, image.pitches[n] as usize);
        if pitch < row {
            return None;
        }
        let len = pitch
            .checked_mul(rows.checked_sub(1)?)?
            .checked_add(pitch)?;
        Some((data.get(off..off.checked_add(len)?)?, pitch))
    };
    let (cw, ch) = (w / 2, h / 2);
    let mut out = vec![128u8; w * h + 2 * cw * ch];
    let (y_out, c_out) = out.split_at_mut(w * h);
    let (u_out, v_out) = c_out.split_at_mut(cw * ch);
    let f = image.format.fourcc;
    if f == fourcc(b"YUY2") {
        // Packed 4:2:2 (Y0 U Y1 V): the chroma of two rows averaged.
        let (p, pitch) = plane(0, h, w * 2)?;
        for (row, dst) in y_out.chunks_exact_mut(w).enumerate() {
            for (o, px) in dst
                .iter_mut()
                .zip(p[row * pitch..][..w * 2].as_chunks::<2>().0)
            {
                *o = y_lim[px[0] as usize];
            }
        }
        for row in 0..ch {
            let top = &p[row * 2 * pitch..][..w * 2];
            let bottom = &p[(row * 2 + 1) * pitch..][..w * 2];
            for (col, (t, b)) in top
                .as_chunks::<4>()
                .0
                .iter()
                .zip(bottom.as_chunks::<4>().0)
                .enumerate()
            {
                u_out[row * cw + col] = c_lim[(t[1] as u32 + b[1] as u32).div_ceil(2) as usize];
                v_out[row * cw + col] = c_lim[(t[3] as u32 + b[3] as u32).div_ceil(2) as usize];
            }
        }
        return Some(YuvFrame {
            width: w as u32,
            height: h as u32,
            data: out,
        });
    }
    let (yp, ypitch) = plane(0, h, w)?;
    for (row, dst) in y_out.chunks_exact_mut(w).enumerate() {
        for (o, &v) in dst.iter_mut().zip(&yp[row * ypitch..][..w]) {
            *o = y_lim[v as usize];
        }
    }
    if f == fourcc(b"NV12") {
        let (uv, pitch) = plane(1, ch, cw * 2)?;
        for row in 0..ch {
            let src = &uv[row * pitch..][..cw * 2];
            for (col, p) in src.as_chunks::<2>().0.iter().enumerate() {
                u_out[row * cw + col] = c_lim[p[0] as usize];
                v_out[row * cw + col] = c_lim[p[1] as usize];
            }
        }
    } else if [fourcc(b"IMC3"), fourcc(b"I420"), fourcc(b"YV12")].contains(&f) {
        // Planar 4:2:0 (IMC3: U and V planes with the luma's pitch).
        let (a, b) = if f == fourcc(b"YV12") { (2, 1) } else { (1, 2) };
        let (up, upitch) = plane(a, ch, cw)?;
        let (vp, vpitch) = plane(b, ch, cw)?;
        for row in 0..ch {
            for col in 0..cw {
                u_out[row * cw + col] = c_lim[up[row * upitch + col] as usize];
                v_out[row * cw + col] = c_lim[vp[row * vpitch + col] as usize];
            }
        }
    } else if f == fourcc(b"422H") || f == fourcc(b"444P") {
        // Planar with full-height chroma (422H half width, 444P full):
        // each 2x2 (or 1x2) block averaged.
        let full = f == fourcc(b"444P");
        let row = if full { w } else { cw };
        let (up, upitch) = plane(1, h, row)?;
        let (vp, vpitch) = plane(2, h, row)?;
        for row in 0..ch {
            for col in 0..cw {
                let avg = |p: &[u8], pitch: usize| {
                    let (r0, r1) = (row * 2 * pitch, (row * 2 + 1) * pitch);
                    let s = if full {
                        let x = col * 2;
                        p[r0 + x] as u32
                            + p[r0 + x + 1] as u32
                            + p[r1 + x] as u32
                            + p[r1 + x + 1] as u32
                    } else {
                        (p[r0 + col] as u32 + p[r1 + col] as u32) * 2
                    };
                    c_lim[((s + 2) / 4) as usize]
                };
                u_out[row * cw + col] = avg(up, upitch);
                v_out[row * cw + col] = avg(vp, vpitch);
            }
        }
    } else if f == fourcc(b"Y800") {
        // Grey: the chroma stays 128.
    } else {
        return None;
    }
    Some(YuvFrame {
        width: w as u32,
        height: h as u32,
        data: out,
    })
}

thread_local! {
    /// Each camera thread's decoder: None until first asked, Some(None)
    /// when there's no GPU decoder (or it kept failing).
    static DECODER: RefCell<Option<Option<Decoder>>> = const { RefCell::new(None) };
}

/// Failures in a row before the GPU isn't asked again on this thread.
const GIVE_UP: u32 = 3;

/// The frame decoded on the GPU, or None (decode it on the CPU).
pub fn decode(jpeg: &[u8]) -> Option<YuvFrame> {
    DECODER.with(|cell| {
        let mut cell = cell.borrow_mut();
        let dec = cell.get_or_insert_with(Decoder::open).as_mut()?;
        let h = parse(jpeg)?;
        match dec.decode(jpeg, &h) {
            Some(f) => {
                dec.failures = 0;
                Some(f)
            }
            None => {
                dec.failures += 1;
                if dec.failures >= GIVE_UP {
                    tracing::info!("camera: the GPU couldn't decode MJPEG, decoding it on the CPU");
                    *cell = Some(None);
                }
                None
            }
        }
    })
}

/// The JPEG header parser, for the fuzzers in `fuzz/` only (the `fuzzing`
/// feature; never in a normal build). `decode` opens the GPU before it
/// parses, so without one the fuzzers would never reach `parse`.
#[cfg(feature = "fuzzing")]
#[cfg_attr(ost_coverage, coverage(off))]
#[doc(hidden)]
pub mod fuzzing {
    /// A camera frame's headers, and what the decoder derives from them.
    pub fn jpeg_headers(data: &[u8]) {
        if let Some(h) = super::parse(data) {
            // The scan lies inside the frame, and what follows from the
            // headers doesn't overflow or divide by zero.
            assert!(h.data.0 <= h.data.1 && h.data.1 <= data.len());
            let _ = h.rt_format();
            let _ = h.mcus();
        }
    }
}

#[cfg(test)]
#[path = "vaapi_jpeg_tests.rs"]
mod tests;
