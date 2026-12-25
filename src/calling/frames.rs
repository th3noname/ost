// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The latest decoded video frame of each stream ("remote", "self"),
//! shared between the media threads that produce them and the UI that
//! draws them. Each publish bumps a sequence number so a drawer knows
//! when there is something new.
//!
//! Decoded and captured pictures are kept as they come, 4:2:0 YUV
//! ([`Yuv`]), packed so a video tile uploads them as one texture and its
//! shader converts the colours on the GPU. Readers that want RGBA (photos,
//! the software renderer, test frame grabs) ask [`Frame::rgba`], which
//! converts once per frame on demand.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// A picture of one stream.
#[derive(Debug, Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Increases with every new frame of this stream.
    pub seq: u64,
    pixels: Arc<Pixels>,
}

#[derive(Debug)]
struct Pixels {
    yuv: Option<Yuv>,
    /// RGBA8888 (straight alpha): as published, or converted from `yuv`
    /// the first time a reader asks.
    rgba: OnceLock<Arc<Vec<u8>>>,
}

/// A 4:2:0 picture (BT.601, limited range: what OpenH264 decodes and the
/// cameras give) packed in one buffer of rows `stride` bytes long (a
/// multiple of 8, at least the width + 1): the luma's `height` rows; then
/// ceil(height / 2) rows each holding a U row (from byte 0) and a V row
/// (from byte stride / 2), each ceil(width / 2) samples; then, with
/// `alpha`, an alpha plane of the luma's size (straight; 0 is clear). As
/// RGBA8888 texels it is a (stride / 4) x [`Yuv::rows`] texture.
#[derive(Debug)]
pub struct Yuv {
    pub stride: usize,
    pub alpha: bool,
    pub data: Arc<Vec<u8>>,
}

impl Yuv {
    /// The row stride for a picture `width` wide (half of it holds a
    /// chroma row, ceil(width / 2), even for an odd width).
    pub fn stride_for(width: usize) -> usize {
        width.max(1).next_multiple_of(8)
    }

    /// The buffer's rows for a `height` tall picture.
    pub fn rows_for(height: usize, alpha: bool) -> usize {
        height + height.div_ceil(2) + if alpha { height } else { 0 }
    }

    /// The buffer's rows.
    pub fn rows(&self, height: u32) -> usize {
        Self::rows_for(height as usize, self.alpha)
    }

    /// The Y, U and V planes (and alpha) of a `width` x `height` picture
    /// in it, each with its stride.
    pub fn planes(&self, width: u32, height: u32) -> Option<YuvPlanes<'_>> {
        let (w, h) = (width as usize, height as usize);
        let s = self.stride;
        // (The buffer's size worked out with checks: a size from the wire
        // can't wrap it.)
        let total = s.checked_mul(self.rows(height))?;
        if w == 0 || h == 0 || s < Self::stride_for(w) || self.data.len() < total {
            return None;
        }
        let chroma = &self.data[s * h..];
        Some(YuvPlanes {
            y: &self.data[..s * h],
            u: chroma,
            v: &chroma[s / 2..],
            alpha: self
                .alpha
                .then(|| &self.data[s * (h + h.div_ceil(2))..s * self.rows(height)]),
            stride: s,
        })
    }
}

/// [`Yuv`]'s planes: Y and alpha rows `stride` long, U and V rows too
/// (they share each row).
pub struct YuvPlanes<'a> {
    pub y: &'a [u8],
    pub u: &'a [u8],
    pub v: &'a [u8],
    pub alpha: Option<&'a [u8]>,
    pub stride: usize,
}

/// A packed [`Yuv`] being filled: each plane's rows written in turn.
pub struct YuvBuilder {
    width: usize,
    height: usize,
    stride: usize,
    alpha: bool,
    data: Vec<u8>,
}

impl YuvBuilder {
    /// An empty `width` x `height` picture (with an alpha plane if asked).
    pub fn new(width: u32, height: u32, alpha: bool) -> Self {
        let (w, h) = (width as usize, height as usize);
        let stride = Yuv::stride_for(w);
        Self {
            width: w,
            height: h,
            stride,
            alpha,
            data: vec![0; stride * Yuv::rows_for(h, alpha)],
        }
    }

    /// Copy in the Y, U and V planes (`strides` their rows' lengths; the
    /// chroma ceil(width / 2) x ceil(height / 2)). False (and nothing
    /// copied) if a plane is too short.
    pub fn copy_planes(
        &mut self,
        y: &[u8],
        u: &[u8],
        v: &[u8],
        strides: (usize, usize, usize),
    ) -> bool {
        let (w, h, s) = (self.width, self.height, self.stride);
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        let fits = |p: &[u8], st: usize, pw: usize, ph: usize| {
            ph == 0 || pw == 0 || (st >= pw && p.len() >= (ph - 1) * st + pw)
        };
        if !fits(y, strides.0, w, h) || !fits(u, strides.1, cw, ch) || !fits(v, strides.2, cw, ch) {
            return false;
        }
        for r in 0..h {
            self.data[r * s..r * s + w].copy_from_slice(&y[r * strides.0..r * strides.0 + w]);
        }
        for r in 0..ch {
            let row = (h + r) * s;
            self.data[row..row + cw].copy_from_slice(&u[r * strides.1..r * strides.1 + cw]);
            self.data[row + s / 2..row + s / 2 + cw]
                .copy_from_slice(&v[r * strides.2..r * strides.2 + cw]);
        }
        true
    }

    /// Copy in a tightly packed I420 picture (Y, then U, then V; chroma
    /// ceil(width / 2) wide). False if it is too short.
    pub fn copy_i420(&mut self, i420: &[u8]) -> bool {
        let (w, h) = (self.width, self.height);
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        if i420.len() < w * h + 2 * cw * ch {
            return false;
        }
        let (y, rest) = i420.split_at(w * h);
        let (u, v) = rest.split_at(cw * ch);
        self.copy_planes(y, u, v, (w, cw, cw))
    }

    /// The luma and alpha planes to write (each `stride` bytes a row; the
    /// alpha empty without one), and the stride.
    pub fn luma_alpha_mut(&mut self) -> (&mut [u8], &mut [u8], usize) {
        let (h, s) = (self.height, self.stride);
        let (luma, rest) = self.data.split_at_mut(s * h);
        let alpha = &mut rest[s * h.div_ceil(2)..];
        (luma, alpha, s)
    }

    pub fn finish(self) -> Yuv {
        Yuv {
            stride: self.stride,
            alpha: self.alpha,
            data: Arc::new(self.data),
        }
    }
}

impl Frame {
    /// A frame of RGBA8888 pixels (not published; `seq` 0).
    pub fn from_rgba(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        let cell = OnceLock::new();
        let _ = cell.set(Arc::new(rgba));
        Self {
            width,
            height,
            seq: 0,
            pixels: Arc::new(Pixels {
                yuv: None,
                rgba: cell,
            }),
        }
    }

    /// The picture as 4:2:0 planes, if it was published that way.
    pub fn yuv(&self) -> Option<&Yuv> {
        self.pixels.yuv.as_ref()
    }

    /// The picture as RGBA8888 (straight alpha), `width` x `height` x 4
    /// bytes: converted the first time any reader of this frame asks
    /// (empty if it can't be).
    pub fn rgba(&self) -> Arc<Vec<u8>> {
        self.pixels
            .rgba
            .get_or_init(|| Arc::new(self.convert()))
            .clone()
    }

    #[cfg(feature = "video")]
    fn convert(&self) -> Vec<u8> {
        let Some(p) = self.yuv().and_then(|y| y.planes(self.width, self.height)) else {
            return Vec::new();
        };
        ost_vfx::yuv420_to_rgba(
            [p.y, p.u, p.v],
            [p.stride; 3],
            p.alpha.map(|a| (a, p.stride)),
            self.width as usize,
            self.height as usize,
        )
    }

    /// (Without video support nothing publishes YUV.)
    #[cfg(not(feature = "video"))]
    fn convert(&self) -> Vec<u8> {
        Vec::new()
    }
}

fn store() -> &'static Mutex<HashMap<String, Frame>> {
    static S: OnceLock<Mutex<HashMap<String, Frame>>> = OnceLock::new();
    S.get_or_init(Default::default)
}

/// Publish a new RGBA8888 frame for `key`. Frames whose size doesn't
/// match their buffer are ignored.
pub fn publish(key: &str, width: u32, height: u32, rgba: Vec<u8>) {
    if width == 0 || height == 0 || rgba.len() != (width as usize) * (height as usize) * 4 {
        return;
    }
    put(key, Frame::from_rgba(width, height, rgba));
}

impl Frame {
    /// A 4:2:0 picture (from [`YuvBuilder`]) as a frame kept by its
    /// caller, not published (Style my room's still, TASK-0778); `None`
    /// when its size doesn't match its buffer.
    pub fn from_yuv(width: u32, height: u32, yuv: Yuv) -> Option<Frame> {
        if width == 0 || height == 0 || yuv.planes(width, height).is_none() {
            return None;
        }
        Some(Frame {
            width,
            height,
            seq: 0,
            pixels: Arc::new(Pixels {
                yuv: Some(yuv),
                rgba: OnceLock::new(),
            }),
        })
    }
}

/// Publish a new 4:2:0 frame for `key` (from [`YuvBuilder`]). Frames
/// whose size doesn't match their buffer are ignored.
pub fn publish_yuv(key: &str, width: u32, height: u32, yuv: Yuv) {
    if width == 0 || height == 0 || yuv.planes(width, height).is_none() {
        return;
    }
    put(
        key,
        Frame {
            width,
            height,
            seq: 0,
            pixels: Arc::new(Pixels {
                yuv: Some(yuv),
                rgba: OnceLock::new(),
            }),
        },
    );
}

fn put(key: &str, mut frame: Frame) {
    let mut s = store().lock().unwrap_or_else(|e| e.into_inner());
    frame.seq = s.get(key).map_or(1, |f| f.seq + 1);
    s.insert(key.to_string(), frame);
    drop(s);
    notify(key);
}

/// Called with a stream's key whenever it gets a new frame or is
/// cleared, on the thread that did it (a media thread): the desktop's
/// video items redraw on a new frame instead of polling for one.
type Listener = Box<dyn Fn(&str) + Send + Sync>;

fn listener() -> &'static OnceLock<Listener> {
    static L: OnceLock<Listener> = OnceLock::new();
    &L
}

/// Set the one listener (later calls are ignored).
pub fn set_listener(f: impl Fn(&str) + Send + Sync + 'static) {
    let _ = listener().set(Box::new(f));
}

fn notify(key: &str) {
    if let Some(l) = listener().get() {
        l(key);
    }
}

/// The newest frame of `key`, if any.
pub fn latest(key: &str) -> Option<Frame> {
    store()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(key)
        .cloned()
}

fn masked() -> &'static Mutex<std::collections::HashSet<String>> {
    static M: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    M.get_or_init(Default::default)
}

/// Decode `key` as a presenter's camera with Teams' implicit mask (their
/// background clears), or as an ordinary picture.
pub fn set_implicit_mask(key: &str, on: bool) {
    let mut m = masked().lock().unwrap_or_else(|e| e.into_inner());
    if on {
        m.insert(key.to_string());
    } else {
        m.remove(key);
    }
}

/// Only these keys keep the mask (the rest are cleared).
pub fn set_implicit_masks(keys: &[String]) {
    let mut m = masked().lock().unwrap_or_else(|e| e.into_inner());
    m.clear();
    m.extend(keys.iter().cloned());
}

pub fn implicit_mask(key: &str) -> bool {
    masked()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains(key)
}

/// Forget `key`'s frames (its video stopped).
pub fn clear(key: &str) {
    store()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(key);
    notify(key);
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn frames_are_published_and_cleared() {
        publish("t-frames", 2, 1, vec![0; 8]);
        publish("t-frames", 2, 1, vec![1; 8]);
        let f = latest("t-frames").unwrap();
        assert_eq!((f.width, f.height, f.seq), (2, 1, 2));
        publish("t-frames", 2, 2, vec![0; 3]); // wrong size: ignored
        assert_eq!(latest("t-frames").unwrap().seq, 2);
        clear("t-frames");
        assert!(latest("t-frames").is_none());
    }

    #[test]
    fn listener_hears_new_frames_and_clears() {
        static HEARD: Mutex<Vec<String>> = Mutex::new(Vec::new());
        set_listener(|k| {
            if k.starts_with("t-listen") {
                HEARD.lock().unwrap().push(k.to_string());
            }
        });
        publish("t-listen", 1, 1, vec![0; 4]);
        publish("t-listen", 1, 1, vec![0; 3]); // wrong size: not a frame
        clear("t-listen");
        assert_eq!(*HEARD.lock().unwrap(), ["t-listen", "t-listen"]);
    }

    /// Y, U and V planes and their strides.
    type Planes = (Vec<u8>, Vec<u8>, Vec<u8>, (usize, usize, usize));

    /// A `w` x `h` 4:2:0 picture whose samples say where they are, as
    /// separate planes with padded rows.
    fn numbered(w: usize, h: usize) -> Planes {
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        let st = (w + 3, cw + 5, cw + 1);
        let y = (0..st.0 * h)
            .map(|i| (i % st.0 + 10 * (i / st.0)) as u8)
            .collect();
        let u = (0..st.1 * ch)
            .map(|i| (100 + i % st.1 + 7 * (i / st.1)) as u8)
            .collect();
        let v = (0..st.2 * ch)
            .map(|i| (200 - i % st.2 - 3 * (i / st.2)) as u8)
            .collect();
        (y, u, v, st)
    }

    #[test]
    fn yuv_frames_are_packed_into_one_buffer() {
        for (w, h) in [(6usize, 4usize), (7, 5), (16, 2), (1, 1)] {
            let (y, u, v, st) = numbered(w, h);
            let mut b = YuvBuilder::new(w as u32, h as u32, false);
            assert!(b.copy_planes(&y, &u, &v, st));
            let yuv = b.finish();
            // Rows a multiple of 8 bytes (whole RGBA texels), with room
            // for a U and a V row side by side.
            assert_eq!(yuv.stride % 8, 0);
            assert!(yuv.stride / 2 >= w.div_ceil(2));
            assert_eq!(yuv.data.len(), yuv.stride * (h + h.div_ceil(2)));
            let p = yuv.planes(w as u32, h as u32).unwrap();
            for r in 0..h {
                assert_eq!(
                    &p.y[r * p.stride..r * p.stride + w],
                    &y[r * st.0..r * st.0 + w]
                );
            }
            let cw = w.div_ceil(2);
            for r in 0..h.div_ceil(2) {
                assert_eq!(
                    &p.u[r * p.stride..r * p.stride + cw],
                    &u[r * st.1..r * st.1 + cw]
                );
                assert_eq!(
                    &p.v[r * p.stride..r * p.stride + cw],
                    &v[r * st.2..r * st.2 + cw]
                );
            }
            assert!(p.alpha.is_none());
        }
        // A plane too short for the size: refused.
        let (y, u, v, st) = numbered(8, 4);
        let mut b = YuvBuilder::new(8, 4, false);
        assert!(!b.copy_planes(&y[..20], &u, &v, st));
        // Tightly packed I420, and an alpha plane after the chroma.
        let mut b = YuvBuilder::new(4, 2, true);
        let i420: Vec<u8> = (0..12).collect();
        assert!(b.copy_i420(&i420));
        assert!(!b.copy_i420(&i420[..11]));
        let (luma, alpha, s) = b.luma_alpha_mut();
        assert_eq!((luma.len(), alpha.len(), s), (16, 16, 8));
        alpha[..4].copy_from_slice(&[0, 255, 255, 0]);
        let yuv = b.finish();
        let p = yuv.planes(4, 2).unwrap();
        assert_eq!(&p.y[..4], &[0, 1, 2, 3]);
        assert_eq!(&p.y[8..12], &[4, 5, 6, 7]);
        assert_eq!((&p.u[..2], &p.v[..2]), (&[8u8, 9][..], &[10u8, 11][..]));
        assert_eq!(&p.alpha.unwrap()[..4], &[0, 255, 255, 0]);
        assert_eq!(yuv.rows(2), 2 + 1 + 2);
        // A size whose buffer length doesn't fit a usize: no planes.
        let huge = Yuv {
            stride: usize::MAX / 8 * 8,
            alpha: false,
            data: Arc::new(vec![0; 64]),
        };
        assert!(huge.planes(8, u32::MAX).is_none());
    }

    #[test]
    fn yuv_frames_convert_to_rgba_once_on_demand() {
        let mut b = YuvBuilder::new(4, 2, false);
        // Grey (Y 126 = RGB 128) on the left, white on the right.
        assert!(b.copy_i420(&[126, 126, 235, 235, 126, 126, 235, 235, 128, 128, 128, 128]));
        publish_yuv("t-yuv", 4, 2, b.finish());
        let f = latest("t-yuv").unwrap();
        assert!(f.yuv().is_some());
        let rgba = f.rgba();
        #[cfg(feature = "video")]
        {
            assert_eq!(rgba.len(), 4 * 2 * 4);
            assert_eq!(&rgba[..4], &[128, 128, 128, 255]);
            // (1.164 x 219 = 254.9: the previews' truncation.)
            assert_eq!(&rgba[8..12], &[254, 254, 254, 255]);
        }
        // Converted once: every reader of this frame shares it.
        assert!(Arc::ptr_eq(&rgba, &latest("t-yuv").unwrap().rgba()));
        // An RGBA frame has no planes.
        publish("t-yuv", 1, 1, vec![1, 2, 3, 4]);
        let f = latest("t-yuv").unwrap();
        assert!(f.yuv().is_none());
        assert_eq!(*f.rgba(), [1, 2, 3, 4]);
        assert_eq!(f.seq, 2);
        // Planes too short for the size it says: ignored.
        publish_yuv("t-yuv", 64, 64, YuvBuilder::new(4, 2, false).finish());
        assert_eq!(latest("t-yuv").unwrap().seq, 2);
        clear("t-yuv");
    }

    /// The colours: a test pattern encoded and decoded with OpenH264 comes
    /// out of a frame's RGBA as the decoder's own conversion (what the
    /// decoding thread drew before: BT.601, limited range) gives it, within
    /// rounding.
    #[cfg(feature = "video")]
    #[test]
    fn decoded_frames_keep_the_decoders_colours() {
        use openh264::OpenH264API;
        use openh264::decoder::{Decoder, DecoderConfig};
        use openh264::formats::YUVSource;
        let (w, h) = (128usize, 64usize);
        // Colour bars (BT.601 limited: white, yellow, cyan, green,
        // magenta, red, blue, black) over a grey ramp.
        let bars: [(u8, u8, u8); 8] = [
            (235, 128, 128),
            (210, 16, 146),
            (170, 166, 16),
            (145, 54, 34),
            (106, 202, 222),
            (81, 90, 240),
            (41, 240, 110),
            (16, 128, 128),
        ];
        let mut i420 = vec![0u8; w * h * 3 / 2];
        for yy in 0..h {
            for x in 0..w {
                i420[yy * w + x] = if yy < h / 2 {
                    bars[x * 8 / w].0
                } else {
                    (16 + x * 219 / w) as u8
                };
            }
        }
        for yy in 0..h / 2 {
            for x in 0..w / 2 {
                let (u, v) = if yy < h / 4 {
                    let b = bars[x * 2 * 8 / w];
                    (b.1, b.2)
                } else {
                    (128, 128)
                };
                i420[w * h + yy * (w / 2) + x] = u;
                i420[w * h + w * h / 4 + yy * (w / 2) + x] = v;
            }
        }
        let mut enc =
            crate::calling::codec::H264Encoder::new(w as u32, h as u32, 30.0, 4000).unwrap();
        let mut au = Vec::new();
        for nal in enc.encode(&i420).unwrap() {
            au.extend_from_slice(&[0, 0, 0, 1]);
            au.extend_from_slice(&nal);
        }
        let mut dec =
            Decoder::with_api_config(OpenH264API::from_source(), DecoderConfig::new()).unwrap();
        let yuv = dec.decode(&au).unwrap().expect("a decoded picture");
        assert_eq!(yuv.dimensions(), (w, h));
        let mut old = vec![0u8; w * h * 4];
        yuv.write_rgba8(&mut old);
        let mut b = YuvBuilder::new(w as u32, h as u32, false);
        assert!(b.copy_planes(yuv.y(), yuv.u(), yuv.v(), yuv.strides()));
        publish_yuv("t-decoded", w as u32, h as u32, b.finish());
        let new = latest("t-decoded").unwrap().rgba();
        assert_eq!(new.len(), old.len());
        let worst = old
            .iter()
            .zip(new.iter())
            .map(|(a, b)| (*a as i32 - *b as i32).abs())
            .max()
            .unwrap();
        assert!(
            worst <= 2,
            "differs from the decoder's RGBA by up to {worst}"
        );
        // And the bars are their colours (the encoder is lossy).
        let at = |x: usize, yy: usize| {
            let i = (yy * w + x) * 4;
            [new[i] as i32, new[i + 1] as i32, new[i + 2] as i32]
        };
        for (k, want) in [
            [255, 255, 255],
            [255, 255, 0],
            [0, 255, 255],
            [0, 255, 0],
            [255, 0, 255],
            [255, 0, 0],
            [0, 0, 255],
            [0, 0, 0],
        ]
        .iter()
        .enumerate()
        {
            let got = at(k * w / 8 + w / 16, h / 8);
            assert!(
                got.iter().zip(want).all(|(g, w)| (g - w).abs() <= 24),
                "bar {k}: {got:?}, want {want:?}"
            );
        }
        clear("t-decoded");
    }

    /// The decoding thread's cost per frame before (the decoder's RGBA
    /// conversion into a new buffer) and after (the planes copied into a
    /// new buffer), for a 1280 x 720 picture: `cargo test --lib --
    /// --ignored decoding_thread_cost --nocapture`.
    #[cfg(feature = "video")]
    #[test]
    #[ignore]
    fn decoding_thread_cost() {
        use openh264::OpenH264API;
        use openh264::decoder::{Decoder, DecoderConfig};
        use openh264::formats::YUVSource;
        use std::time::Instant;
        let (w, h) = (1280usize, 720usize);
        let i420: Vec<u8> = (0..w * h * 3 / 2).map(|i| (i % 251) as u8).collect();
        let mut enc =
            crate::calling::codec::H264Encoder::new(w as u32, h as u32, 30.0, 4000).unwrap();
        let mut au = Vec::new();
        for nal in enc.encode(&i420).unwrap() {
            au.extend_from_slice(&[0, 0, 0, 1]);
            au.extend_from_slice(&nal);
        }
        let mut dec =
            Decoder::with_api_config(OpenH264API::from_source(), DecoderConfig::new()).unwrap();
        let yuv = dec.decode(&au).unwrap().expect("a decoded picture");
        let n = 200;
        let t = Instant::now();
        for _ in 0..n {
            let mut rgba = vec![0u8; w * h * 4];
            yuv.write_rgba8(&mut rgba);
            std::hint::black_box(&rgba);
        }
        let before = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
        let t = Instant::now();
        for _ in 0..n {
            let mut b = YuvBuilder::new(w as u32, h as u32, false);
            b.copy_planes(yuv.y(), yuv.u(), yuv.v(), yuv.strides());
            std::hint::black_box(b.finish());
        }
        let after = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
        println!("DECODECOST 1280x720 rgba {before:.3} ms yuv {after:.3} ms a frame");
    }

    #[test]
    fn implicit_masks_are_kept_per_key() {
        assert!(!implicit_mask("t-mask-a"));
        set_implicit_mask("t-mask-a", true);
        assert!(implicit_mask("t-mask-a"));
        set_implicit_mask("t-mask-a", false);
        assert!(!implicit_mask("t-mask-a"));
    }
}

#[cfg(test)]
#[path = "frames_planes_tests.rs"]
mod planes_tests;
