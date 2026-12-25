// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Video effects, as Teams applies them to your camera: Standard and
//! Portrait blur, a background picture (still or animated), Adjust
//! brightness (low light), Soft focus and Denoising, on I420 frames. A person
//! segmentation model (MediaPipe Selfie Segmentation, landscape, Apache-2.0,
//! run with tract) finds you in the picture on a worker thread, a few ms a
//! frame: each frame waits a moment for its own mask (so the mask fits it
//! as you move), and takes the newest one when the model is late.

// Coverage runs (.github/workflows/coverage.yml) set `ost_coverage` and
// leave test code out of the measurement with `coverage(off)`.
#![cfg_attr(ost_coverage, feature(coverage_attribute))]
// Memory safety (docs/security/unsafe-audit.md): every unsafe operation
// sits in its own `unsafe {}` with a `// SAFETY:` comment saying why it is
// sound, also inside an `unsafe fn`.
#![deny(unsafe_op_in_unsafe_fn)]
#![warn(clippy::undocumented_unsafe_blocks)]

use std::sync::{Arc, Condvar, Mutex};

use tract_onnx::prelude::*;

pub mod avatar;
pub mod content_camera;
pub mod sign_detection;
pub mod voice_isolation;

/// The mask's size (MASK x MASK over the whole frame, whatever its shape).
pub const MASK: usize = 192;

/// The model's input: the frame shrunk to MODEL_W x MODEL_H (16:9, a
/// camera's shape), RGB.
pub const MODEL_W: usize = 256;
pub const MODEL_H: usize = 144;

/// The largest side a frame handed over by a page (a video app's or the
/// avatar's) may have: 8K.
pub const MAX_SIDE: u32 = 8192;

/// The bytes in a `w` x `h` NV12 (or I420) frame, `w * h * 3 / 2`; none
/// for an empty frame or one with a side past [`MAX_SIDE`], whose size
/// isn't trusted (it comes from a page).
pub fn yuv420_len(w: u32, h: u32) -> Option<usize> {
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return None;
    }
    (w as usize)
        .checked_mul(h as usize)?
        .checked_mul(3)
        .map(|n| n / 2)
}

/// MediaPipe Selfie Segmentation (landscape), made for video calls: about
/// 6 to 7 ms a frame on one core, so a mask can be made for every frame.
static MODEL: &[u8] = include_bytes!("../selfie_segmentation_landscape.onnx");

/// What is behind you.
#[derive(Clone, Default)]
pub enum Background {
    #[default]
    None,
    /// Teams' Standard blur (strong) or Portrait blur (lighter, more like a
    /// camera's shallow focus).
    Blur(Blur),
    /// A picture (I420, any size; fitted to cover the frame).
    Picture(Arc<Picture>),
    /// A moving picture: its newest frame, kept up to date by its player.
    Animated(Arc<Animated>),
    /// A background chosen but not ready: still loading, or it can't be
    /// loaded. Not None: the camera's picture is covered (the Standard
    /// blur over the whole frame) until it is ready (TASK-1084).
    Loading,
}

impl Background {
    /// Whether it hides what is behind you: from the moment one is chosen,
    /// no frame showing the room may leave (TASK-1084).
    pub fn covers(&self) -> bool {
        !matches!(self, Background::None)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Blur {
    #[default]
    Standard,
    Portrait,
}

/// An animated background's current frame.
#[derive(Default)]
pub struct Animated {
    frame: Mutex<Option<Arc<Picture>>>,
    /// When a camera frame last asked for it (ms since the epoch): its
    /// player rests while no camera is using it.
    wanted: std::sync::atomic::AtomicU64,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

impl Animated {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// The player's newest frame.
    pub fn set_frame(&self, p: Picture) {
        *self.frame.lock().unwrap() = Some(Arc::new(p));
    }

    pub fn frame(&self) -> Option<Arc<Picture>> {
        self.wanted
            .store(now_ms(), std::sync::atomic::Ordering::Relaxed);
        self.frame.lock().unwrap().clone()
    }

    /// Whether a camera used it in the last two seconds.
    pub fn in_use(&self) -> bool {
        now_ms().saturating_sub(self.wanted.load(std::sync::atomic::Ordering::Relaxed)) < 2000
    }
}

/// A background picture as I420.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
    /// Which picture this is: every picture made gets a new one, so a
    /// cache keyed by it can't mistake a new picture for an old one (as a
    /// reused address could: review M8d).
    id: u64,
}

/// The next picture's id.
fn next_picture_id() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl Picture {
    /// I420 data as it is (`data` holds width x height x 3/2 bytes).
    pub fn from_i420(width: u32, height: u32, data: Vec<u8>) -> Self {
        Self {
            width,
            height,
            data,
            id: next_picture_id(),
        }
    }

    /// This picture's id (unique in the process).
    pub fn id(&self) -> u64 {
        self.id
    }

    /// From RGBA pixels.
    pub fn from_rgba(width: u32, height: u32, rgba: &[u8]) -> Self {
        let (w, h) = (width as usize & !1, height as usize & !1);
        let mut data = vec![0u8; w * h * 3 / 2];
        let (yp, uv) = data.split_at_mut(w * h);
        let (up, vp) = uv.split_at_mut(w * h / 4);
        for y in 0..h {
            for x in 0..w {
                let i = (y * width as usize + x) * 4;
                let (r, g, b) = (rgba[i] as f32, rgba[i + 1] as f32, rgba[i + 2] as f32);
                yp[y * w + x] = (0.257 * r + 0.504 * g + 0.098 * b + 16.0).clamp(0.0, 255.0) as u8;
                if y % 2 == 0 && x % 2 == 0 {
                    let c = (y / 2) * (w / 2) + x / 2;
                    up[c] = (-0.148 * r - 0.291 * g + 0.439 * b + 128.0).clamp(0.0, 255.0) as u8;
                    vp[c] = (0.439 * r - 0.368 * g - 0.071 * b + 128.0).clamp(0.0, 255.0) as u8;
                }
            }
        }
        Self {
            width: w as u32,
            height: h as u32,
            data,
            id: next_picture_id(),
        }
    }
}

/// The effects chosen (shared by the camera paths).
#[derive(Clone, Default)]
pub struct Settings {
    pub background: Background,
    /// Teams' Adjust brightness.
    pub brightness: bool,
    /// Teams' Soft focus: your skin smoothed.
    pub soft_focus: bool,
    /// Teams' Denoising (Settings ▸ Devices ▸ Video, on unless turned
    /// off): the camera's grain evened out over time before the other
    /// effects (Teams' camera video filter `Denoising`, set on the camera
    /// itself, so your preview and what is sent both show it).
    pub denoise: bool,
    /// Teams' Green Screen: with a background on, what is your backdrop's
    /// colour is keyed out (sharper edges, things you hold stay). `None`
    /// keeps the person mask alone.
    pub green_screen: Option<GreenScreen>,
}

static PICKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Teams' Weatherperson effect (presenter modes Standout and Reporter):
/// your camera is sent with the background cut out, written into the
/// picture itself (an "implicit mask" in the luma), so each receiver can
/// lay you over the shared screen.
static PRESENTER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Turn the Weatherperson effect on or off for every camera picture.
pub fn set_presenter_mask(on: bool) {
    PRESENTER.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn presenter_mask() -> bool {
    PRESENTER.load(std::sync::atomic::Ordering::Relaxed)
}

/// SlimCV's implicit mask (ExtractAlphaLuma's inverse, as Teams' web
/// compositor documents it): compressionFactor 28, REDUCED_RANGE 16–240,
/// LUMA_COMPRESS_LEVEL 32. Your luma is squeezed into 59…255; the
/// background is black (below the receivers' threshold of 23).
pub mod implicit {
    pub const RANGE_HIGH: f32 = 240.0;
    pub const RANGE_LOW: f32 = 16.0;
    /// compressionFactor / LUMA_COMPRESS_LEVEL.
    pub const CF: f32 = 28.0 / 32.0;
    /// lumaMin = 255 − (240 − 16) × 28 / 32.
    pub const LUMA_MIN: u8 = 59;
    /// floor(59 × 0.4): below it is background.
    pub const THRESHOLD: u8 = 23;

    /// A person's luma, squeezed into LUMA_MIN…255.
    pub fn encode(y: u8) -> u8 {
        let y = (y as f32).clamp(RANGE_LOW, RANGE_HIGH);
        (255.0 - (RANGE_HIGH - y) * CF)
            .round()
            .clamp(LUMA_MIN as f32, 255.0) as u8
    }

    /// RestorePixel: 240 − (255 − y) × 32/28.
    pub fn decode(y: u8) -> u8 {
        (RANGE_HIGH - (255.0 - y as f32) / CF).max(0.0).round() as u8
    }
}

/// Write the implicit mask into an I420 frame: where `mask` (MASK x
/// MASK, the person's chance) is under one half the luma is 0 and the
/// colour neutral; elsewhere the luma is squeezed into 59…255.
pub fn apply_implicit_mask(data: &mut [u8], mask: &[f32], w: usize, h: usize) {
    if data.len() < w * h * 3 / 2 || mask.len() < MASK * MASK {
        return;
    }
    let (cw, ch) = (w / 2, h / 2);
    let at = |x: usize, y: usize| {
        mask[(y * MASK / h).min(MASK - 1) * MASK + (x * MASK / w).min(MASK - 1)]
    };
    let (yp, uv) = data.split_at_mut(w * h);
    let (up, vp) = uv.split_at_mut(cw * ch);
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            yp[i] = if at(x, y) >= 0.5 {
                implicit::encode(yp[i])
            } else {
                0
            };
        }
    }
    for cy in 0..ch {
        for cx in 0..cw {
            let back = (0..2).all(|dy| (0..2).all(|dx| yp[(cy * 2 + dy) * w + cx * 2 + dx] == 0));
            if back {
                up[cy * cw + cx] = 128;
                vp[cy * cw + cx] = 128;
            }
        }
    }
}

/// An I420 picture as RGBA at full resolution (BT.601 limited range; each
/// 2 x 2 block shares its chroma).
pub fn i420_to_rgba(i420: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![255u8; w * h * 4];
    if w < 2 || h < 2 || i420.len() < w * h * 3 / 2 {
        return out;
    }
    let (y_plane, rest) = i420.split_at(w * h);
    let (u_plane, v_plane) = rest.split_at((w / 2) * (h / 2));
    for py in 0..h {
        let crow = (py / 2).min(h / 2 - 1) * (w / 2);
        for px in 0..w {
            let y = y_plane[py * w + px] as f32 - 16.0;
            let ci = crow + (px / 2).min(w / 2 - 1);
            let (u, v) = (u_plane[ci] as f32 - 128.0, v_plane[ci] as f32 - 128.0);
            let o = (py * w + px) * 4;
            out[o] = (1.164 * y + 1.596 * v).clamp(0.0, 255.0) as u8;
            out[o + 1] = (1.164 * y - 0.392 * u - 0.813 * v).clamp(0.0, 255.0) as u8;
            out[o + 2] = (1.164 * y + 2.017 * u).clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// A received camera with an implicit mask, as RGBA: Teams' compositor
/// shader (a 3x3 luma erosion against the threshold; the rest restored
/// and decoded as BT.601) — background pixels come out transparent.
pub fn implicit_mask_rgba(
    yp: &[u8],
    up: &[u8],
    vp: &[u8],
    strides: (usize, usize, usize),
    w: usize,
    h: usize,
    out: &mut [u8],
) {
    if out.len() < w * h * 4 {
        return;
    }
    let luma = |x: isize, y: isize| -> u8 {
        let (x, y) = (
            x.clamp(0, w as isize - 1) as usize,
            y.clamp(0, h as isize - 1) as usize,
        );
        yp[y * strides.0 + x]
    };
    for y in 0..h {
        for x in 0..w {
            let o = (y * w + x) * 4;
            let (xi, yi) = (x as isize, y as isize);
            let mut keep = true;
            'n: for dy in -1..=1 {
                for dx in -1..=1 {
                    if luma(xi + dx, yi + dy) < implicit::THRESHOLD {
                        keep = false;
                        break 'n;
                    }
                }
            }
            if !keep {
                out[o..o + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let yv = implicit::decode(yp[y * strides.0 + x]) as f32;
            let u = up[(y / 2) * strides.1 + x / 2] as f32;
            let v = vp[(y / 2) * strides.2 + x / 2] as f32;
            let rgb = yuv_to_rgb(yv, u, v);
            out[o..o + 3].copy_from_slice(&rgb);
            out[o + 3] = 255;
        }
    }
}

/// The implicit mask of a received camera as planes, for the GPU to
/// convert (calling::frames keeps 4:2:0 pictures): `y_out` gets the
/// restored luma and `a_out` the alpha (0 where implicit_mask_rgba's 3x3
/// erosion clears the background, 255 elsewhere), each `w` x `h` with
/// its own row stride. With the chroma as it came, they convert to what
/// implicit_mask_rgba gives.
#[allow(clippy::too_many_arguments)]
pub fn implicit_mask_planes(
    yp: &[u8],
    y_stride: usize,
    w: usize,
    h: usize,
    y_out: &mut [u8],
    y_out_stride: usize,
    a_out: &mut [u8],
    a_stride: usize,
) {
    if w == 0
        || h == 0
        || yp.len() < (h - 1) * y_stride + w
        || y_out.len() < (h - 1) * y_out_stride + w
        || a_out.len() < (h - 1) * a_stride + w
    {
        return;
    }
    // Background where any of the 3 x 3 around is under the threshold:
    // first across each row, then down the columns.
    let mut row_low = vec![false; w * h];
    for y in 0..h {
        let row = &yp[y * y_stride..y * y_stride + w];
        for x in 0..w {
            let (l, r) = (x.saturating_sub(1), (x + 1).min(w - 1));
            row_low[y * w + x] = row[l..=r].iter().any(|&v| v < implicit::THRESHOLD);
        }
    }
    let lut: [u8; 256] = std::array::from_fn(|v| implicit::decode(v as u8));
    for y in 0..h {
        let (t, b) = (y.saturating_sub(1), (y + 1).min(h - 1));
        let src = &yp[y * y_stride..y * y_stride + w];
        let out = &mut y_out[y * y_out_stride..y * y_out_stride + w];
        for (o, &v) in out.iter_mut().zip(src) {
            *o = lut[v as usize];
        }
        let alpha = &mut a_out[y * a_stride..y * a_stride + w];
        for (x, a) in alpha.iter_mut().enumerate() {
            let low = (t..=b).any(|yy| row_low[yy * w + x]);
            *a = if low { 0 } else { 255 };
        }
    }
}

/// A 4:2:0 picture (`planes` Y, U, V with their row `strides`; the
/// chroma ceil(w/2) x ceil(h/2), each sample shared by a 2 x 2 block),
/// with an optional alpha plane (and its stride), as straight-alpha RGBA:
/// BT.601 limited range, as [`yuv_to_rgb`] and [`i420_to_rgba`]; a
/// transparent pixel is 0, 0, 0, 0 (as [`implicit_mask_rgba`]). Empty if
/// a plane is too short.
pub fn yuv420_to_rgba(
    planes: [&[u8]; 3],
    strides: [usize; 3],
    alpha: Option<(&[u8], usize)>,
    w: usize,
    h: usize,
) -> Vec<u8> {
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let fits = |p: &[u8], stride: usize, pw: usize, ph: usize| {
        ph == 0 || (stride >= pw && p.len() >= (ph - 1) * stride + pw)
    };
    if w == 0
        || h == 0
        || !fits(planes[0], strides[0], w, h)
        || !fits(planes[1], strides[1], cw, ch)
        || !fits(planes[2], strides[2], cw, ch)
        || alpha.is_some_and(|(a, s)| !fits(a, s, w, h))
    {
        return Vec::new();
    }
    // The products per sample value, as yuv_to_rgb has them.
    let ly: [f32; 256] = std::array::from_fn(|v| 1.164 * (v as f32 - 16.0));
    let rv: [f32; 256] = std::array::from_fn(|v| 1.596 * (v as f32 - 128.0));
    let gu: [f32; 256] = std::array::from_fn(|v| 0.392 * (v as f32 - 128.0));
    let gv: [f32; 256] = std::array::from_fn(|v| 0.813 * (v as f32 - 128.0));
    let bu: [f32; 256] = std::array::from_fn(|v| 2.017 * (v as f32 - 128.0));
    let mut out = vec![0u8; w * h * 4];
    for (y, row) in out.chunks_exact_mut(w * 4).enumerate() {
        let yr = &planes[0][y * strides[0]..];
        let ur = &planes[1][(y / 2) * strides[1]..];
        let vr = &planes[2][(y / 2) * strides[2]..];
        let ar = alpha.map(|(a, s)| &a[y * s..]);
        for (x, px) in row.chunks_exact_mut(4).enumerate() {
            let a = ar.map_or(255, |a| a[x]);
            if a == 0 {
                continue;
            }
            let (l, u, v) = (ly[yr[x] as usize], ur[x / 2] as usize, vr[x / 2] as usize);
            px[0] = (l + rv[v]).clamp(0.0, 255.0) as u8;
            px[1] = (l - gu[u] - gv[v]).clamp(0.0, 255.0) as u8;
            px[2] = (l + bu[u]).clamp(0.0, 255.0) as u8;
            px[3] = a;
        }
    }
    out
}

/// Green Screen's colour picking: the camera picture without effects
/// meanwhile.
pub fn set_picking(on: bool) {
    PICKING.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Green Screen's backdrop colour (RGB), or `None` to detect it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GreenScreen {
    pub color: Option<[u8; 3]>,
}

fn detected_cell() -> &'static Mutex<Option<[u8; 3]>> {
    static D: std::sync::OnceLock<Mutex<Option<[u8; 3]>>> = std::sync::OnceLock::new();
    D.get_or_init(|| Mutex::new(None))
}

/// The backdrop colour Green Screen found behind you (RGB), once it has.
pub fn detected_backdrop() -> Option<[u8; 3]> {
    *detected_cell().lock().unwrap()
}

pub fn rgb_to_yuv(c: [u8; 3]) -> [f32; 3] {
    let (r, g, b) = (c[0] as f32, c[1] as f32, c[2] as f32);
    [
        0.257 * r + 0.504 * g + 0.098 * b + 16.0,
        -0.148 * r - 0.291 * g + 0.439 * b + 128.0,
        0.439 * r - 0.368 * g - 0.071 * b + 128.0,
    ]
}

pub fn yuv_to_rgb(y: f32, u: f32, v: f32) -> [u8; 3] {
    let (y, u, v) = (y - 16.0, u - 128.0, v - 128.0);
    [
        (1.164 * y + 1.596 * v).clamp(0.0, 255.0) as u8,
        (1.164 * y - 0.392 * u - 0.813 * v).clamp(0.0, 255.0) as u8,
        (1.164 * y + 2.017 * u).clamp(0.0, 255.0) as u8,
    ]
}

fn settings() -> &'static Mutex<Settings> {
    static S: std::sync::OnceLock<Mutex<Settings>> = std::sync::OnceLock::new();
    S.get_or_init(|| Mutex::new(Settings::default()))
}

/// Choose the effects for every camera picture from now on.
pub fn set(s: Settings) {
    *settings().lock().unwrap() = s;
}

pub fn current() -> Settings {
    settings().lock().unwrap().clone()
}

/// Person segmentation: the frame as [`model_input`] shrinks it in, the
/// chance that each point is a person (0–1) out, MASK x MASK.
pub struct Segmenter {
    model: Arc<TypedRunnableModel>,
}

impl Segmenter {
    pub fn new() -> anyhow::Result<Self> {
        Self::from_onnx(MODEL)
    }

    /// A model taking 1 x 3 x MODEL_H x MODEL_W, giving MODEL_W x MODEL_H
    /// chances first.
    fn from_onnx(onnx: &[u8]) -> anyhow::Result<Self> {
        let model = tract_onnx::onnx()
            // The file names its batch size, which tract can't unify with
            // the one we give.
            .with_ignore_output_shapes(true)
            .with_ignore_value_info(true)
            .model_for_read(&mut &onnx[..])?
            .with_input_fact(0, f32::fact([1, 3, MODEL_H, MODEL_W]).into())?
            .into_optimized()?
            .into_runnable()?;
        Ok(Self { model })
    }

    /// `rgb`: MODEL_W x MODEL_H x 3 bytes ([`model_input`]). The mask,
    /// MASK x MASK, feathered ([`feather`]).
    pub fn segment(&self, rgb: &[u8]) -> anyhow::Result<Vec<f32>> {
        if rgb.len() != MODEL_W * MODEL_H * 3 {
            anyhow::bail!("the segmentation model's input has the wrong size");
        }
        let p = self.run(rgb)?;
        Ok(feathered(to_mask(&p)))
    }

    /// `rgb`: a frame shrunk to MASK x MASK x 3 bytes (the desktop
    /// client's clip backdrop hands those over). The mask, MASK x MASK,
    /// feathered as [`Segmenter::segment`]'s.
    ///
    /// A method of its own: a MASK x MASK picture has as many bytes as the
    /// model's input (192 x 192 = 256 x 144), so the size can't tell them
    /// apart.
    pub fn segment_square(&self, rgb: &[u8]) -> anyhow::Result<Vec<f32>> {
        if rgb.len() != MASK * MASK * 3 {
            anyhow::bail!("the segmentation model's input has the wrong size");
        }
        let p = self.run(&square_to_model(rgb))?;
        Ok(feathered(to_mask(&p)))
    }

    /// The model on its MODEL_W x MODEL_H RGB input: the chance that each
    /// point is a person, MODEL_W x MODEL_H.
    fn run(&self, rgb: &[u8]) -> anyhow::Result<Vec<f32>> {
        // MediaPipe's input: RGB scaled to 0..1, planar.
        let input: Tensor = tract_ndarray::Array4::<f32>::from_shape_fn(
            (1, 3, MODEL_H, MODEL_W),
            |(_, c, y, x)| rgb[(y * MODEL_W + x) * 3 + c] as f32 / 255.0,
        )
        .into();
        let out = self.model.run(tvec!(input.into()))?;
        let p = out
            .first()
            .ok_or_else(|| anyhow::anyhow!("the segmentation model gave no output"))?
            .to_plain_array_view::<f32>()?;
        let p = p
            .as_slice()
            .ok_or_else(|| anyhow::anyhow!("the segmentation model's output isn't contiguous"))?;
        if p.len() < MODEL_W * MODEL_H {
            anyhow::bail!("the segmentation model's output is too small");
        }
        Ok(p[..MODEL_W * MODEL_H].to_vec())
    }
}

/// A MASK x MASK picture as the model's MODEL_W x MODEL_H input
/// (bilinear: the 192 columns stretched to 256 without doubling every
/// third, which the model would see as steps).
fn square_to_model(rgb: &[u8]) -> Vec<u8> {
    let at = |n: usize, of: usize, i: usize| {
        let f = ((i as f32 + 0.5) * n as f32 / of as f32 - 0.5).clamp(0.0, (n - 1) as f32);
        let i0 = f.floor() as usize;
        (i0, (i0 + 1).min(n - 1), f - i0 as f32)
    };
    let cols: Vec<_> = (0..MODEL_W).map(|x| at(MASK, MODEL_W, x)).collect();
    let mut out = vec![0u8; MODEL_W * MODEL_H * 3];
    for y in 0..MODEL_H {
        let (y0, y1, ty) = at(MASK, MODEL_H, y);
        for (x, &(x0, x1, tx)) in cols.iter().enumerate() {
            for c in 0..3 {
                let px = |sy: usize, sx: usize| rgb[(sy * MASK + sx) * 3 + c] as f32;
                let a = px(y0, x0) * (1.0 - tx) + px(y0, x1) * tx;
                let b = px(y1, x0) * (1.0 - tx) + px(y1, x1) * tx;
                out[(y * MODEL_W + x) * 3 + c] = (a * (1.0 - ty) + b * ty).round() as u8;
            }
        }
    }
    out
}

/// The model's MODEL_W x MODEL_H output onto the MASK x MASK grid
/// (bilinear).
fn to_mask(p: &[f32]) -> Vec<f32> {
    let mut mask = vec![0f32; MASK * MASK];
    let at = |n: usize, of: usize, i: usize| {
        let f = ((i as f32 + 0.5) * n as f32 / of as f32 - 0.5).clamp(0.0, (n - 1) as f32);
        let i0 = f.floor() as usize;
        (i0, (i0 + 1).min(n - 1), f - i0 as f32)
    };
    for my in 0..MASK {
        let (y0, y1, ty) = at(MODEL_H, MASK, my);
        for mx in 0..MASK {
            let (x0, x1, tx) = at(MODEL_W, MASK, mx);
            let a = p[y0 * MODEL_W + x0] * (1.0 - tx) + p[y0 * MODEL_W + x1] * tx;
            let b = p[y1 * MODEL_W + x0] * (1.0 - tx) + p[y1 * MODEL_W + x1] * tx;
            mask[my * MASK + mx] = (a * (1.0 - ty) + b * ty).clamp(0.0, 1.0);
        }
    }
    mask
}

/// An I420 frame's colours at a point (nearest), as RGB.
fn rgb_at(data: &[u8], w: usize, h: usize, x: usize, y: usize) -> [u8; 3] {
    let yv = data[y * w + x] as f32 - 16.0;
    let c = (y / 2) * (w / 2) + x / 2;
    let u = data[w * h + c] as f32 - 128.0;
    let v = data[w * h + w * h / 4 + c] as f32 - 128.0;
    let r = 1.164 * yv + 1.596 * v;
    let g = 1.164 * yv - 0.392 * u - 0.813 * v;
    let b = 1.164 * yv + 2.017 * u;
    [
        r.clamp(0.0, 255.0) as u8,
        g.clamp(0.0, 255.0) as u8,
        b.clamp(0.0, 255.0) as u8,
    ]
}

/// The frame shrunk to the model's input (MODEL_W x MODEL_H RGB).
pub fn model_input(data: &[u8], w: u32, h: u32) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    let mut rgb = vec![0u8; MODEL_W * MODEL_H * 3];
    for my in 0..MODEL_H {
        for mx in 0..MODEL_W {
            let x = (mx * w + w / 2) / MODEL_W;
            let y = (my * h + h / 2) / MODEL_H;
            let p = rgb_at(data, w, h, x.min(w - 1), y.min(h - 1));
            rgb[(my * MODEL_W + mx) * 3..][..3].copy_from_slice(&p);
        }
    }
    rgb
}

/// How old the picture behind a mask may be for the mask to be trusted to
/// show where you are: an older one (the model stopped answering, or
/// answers that late) isn't (TASK-1084).
pub const MASK_STALE: std::time::Duration = std::time::Duration::from_secs(2);

/// How long a frame waits for its own mask: a little under a frame at
/// 30 fps, less what the effects take.
pub const MASK_WAIT: std::time::Duration = std::time::Duration::from_millis(15);
/// A frame waits only while the model's recent time per mask, with this
/// to spare, fits in the wait: on a machine whose model is slower, waiting
/// would only stall the camera, so the newest mask is taken at once.
const MASK_WAIT_MARGIN: std::time::Duration = std::time::Duration::from_millis(3);

/// The segmentation model couldn't be loaded or its worker stopped, in
/// some camera's processor: backgrounds cover the whole frame there. A
/// worker that delivers a mask clears it (each camera start loads the
/// model again: turning the camera off and on may bring it back).
static MODEL_FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the person segmentation has failed, and no worker has delivered
/// a mask since (the app can say so).
pub fn model_failed() -> bool {
    MODEL_FAILED.load(std::sync::atomic::Ordering::Relaxed)
}

/// What makes a mask of a model input (the real model, or a test's).
pub trait Segment {
    fn segment(&self, rgb: &[u8]) -> anyhow::Result<Vec<f32>>;
}

impl Segment for Segmenter {
    fn segment(&self, rgb: &[u8]) -> anyhow::Result<Vec<f32>> {
        Segmenter::segment(self, rgb)
    }
}

fn real_segmenter() -> anyhow::Result<Box<dyn Segment>> {
    Ok(Box::new(Segmenter::new()?))
}

/// The worker's end: unless its processor closed it, the model is gone
/// (it didn't load, or the worker stopped), and backgrounds cover the
/// whole frame from then on (TASK-1084).
struct WorkerEnd(Arc<std::sync::atomic::AtomicBool>, Arc<Inbox>);

impl Drop for WorkerEnd {
    fn drop(&mut self) {
        if !self.1.closed() {
            self.0.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

/// How the background mask keeps up (for measuring; `Processor::stats`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    /// How old the frame the mask in use was made from is, as it is used.
    pub mask_age: Option<std::time::Duration>,
    /// How long the model took for the newest mask.
    pub segment: std::time::Duration,
    /// The last frame's steps: denoising, shrinking it for the model,
    /// waiting for its mask, and the effects (background, soft focus, and
    /// a blurred background's blur, made before the wait).
    pub denoise: std::time::Duration,
    pub input: std::time::Duration,
    pub wait: std::time::Duration,
    pub effects: std::time::Duration,
}

/// A mask from the worker: when its frame was taken, how long the model
/// took, the mask.
type Segmented = (std::time::Instant, std::time::Duration, Vec<f32>);

/// A frame for the model: when it was taken, and the model's input.
type ModelInput = (std::time::Instant, Vec<u8>);

/// The model's next picture: only the newest waits (each frame replaces
/// the one before), so a mask is never made from a frame that waited
/// while the model was busy.
#[derive(Default)]
pub(crate) struct Inbox {
    /// The waiting frame; `closed` ends the worker.
    slot: Mutex<(Option<ModelInput>, bool)>,
    ready: Condvar,
}

impl Inbox {
    fn put(&self, frame: ModelInput) {
        self.slot.lock().unwrap().0 = Some(frame);
        self.ready.notify_one();
    }

    /// The waiting picture, if any (without waiting).
    #[cfg(test)]
    #[cfg_attr(ost_coverage, coverage(off))]
    pub(crate) fn take(&self) -> Option<ModelInput> {
        self.slot.lock().unwrap().0.take()
    }

    /// The next picture; `None` once closed.
    fn wait(&self) -> Option<ModelInput> {
        let mut g = self.slot.lock().unwrap();
        loop {
            if g.1 {
                return None;
            }
            if let Some(f) = g.0.take() {
                return Some(f);
            }
            g = self.ready.wait(g).unwrap();
        }
    }

    fn close(&self) {
        self.slot.lock().unwrap().1 = true;
        self.ready.notify_all();
    }

    fn closed(&self) -> bool {
        self.slot.lock().unwrap().1
    }
}

/// Applies the chosen effects to camera frames.
pub struct Processor {
    to_worker: Option<Arc<Inbox>>,
    newest: Arc<Mutex<Option<Segmented>>>,
    /// Rung by the worker when a mask is in.
    mask_ready: Arc<Condvar>,
    /// Set once the worker's model has loaded (a frame waits for a mask
    /// only then).
    model_up: Arc<std::sync::atomic::AtomicBool>,
    /// How long a frame waits for its own mask (else it takes the newest).
    wait: std::time::Duration,
    /// The model's recent time per mask (eased; a wait that timed out
    /// counts as the wait), which decides whether a frame waits.
    model_time: Option<std::time::Duration>,
    /// When the frame behind the newest mask was taken.
    mask_from: Option<std::time::Instant>,
    stats: Stats,
    /// The mask used, eased towards each new one.
    mask: Vec<f32>,
    /// Scratch for feathering a new mask.
    have_mask: bool,
    /// The background picture fitted to the frame size (cached): frame
    /// width and height, the picture's id, the fitted I420.
    fitted: Option<(usize, usize, u64, Vec<u8>)>,
    blur: Vec<u8>,
    /// The frame blurred for a Blur background, made while the model works.
    blurred: Vec<u8>,
    /// Soft focus's running sums, kept from frame to frame.
    soften_sum: Vec<u32>,
    denoiser: Denoiser,
    /// The frame size the mask belongs to.
    size: (usize, usize),
    /// Masks of pictures taken before this don't count
    /// ([`Processor::reset`]).
    reset_at: Option<std::time::Instant>,
    /// The model couldn't be loaded, or its worker stopped.
    model_dead: Arc<std::sync::atomic::AtomicBool>,
    /// Whether that was told.
    told_dead: bool,
    /// The model to load (the real one; a test's stand-in).
    segmenter: fn() -> anyhow::Result<Box<dyn Segment>>,
    /// Whether the last frame processed has the room hidden (covered, or
    /// you cut out over the background).
    hidden: bool,
    /// Whether `blurred` is this frame's.
    blurred_now: bool,
    /// These frames are the avatar's (the avatar camera's own sender), drawn
    /// with its own background: Teams' video effects are the camera's. A
    /// camera's frames get them whatever [`avatar::active`] says, so a
    /// camera still sending while the avatar takes over shows no room.
    avatar_frames: bool,
}

impl Drop for Processor {
    fn drop(&mut self) {
        if let Some(inbox) = &self.to_worker {
            inbox.close();
        }
    }
}

impl Default for Processor {
    fn default() -> Self {
        Self::new()
    }
}

impl Processor {
    pub fn new() -> Self {
        Self::with_segmenter(real_segmenter)
    }

    /// A processor whose masks come from `segmenter` (tests).
    pub fn with_segmenter(segmenter: fn() -> anyhow::Result<Box<dyn Segment>>) -> Self {
        Self {
            to_worker: None,
            newest: Arc::new(Mutex::new(None)),
            mask_ready: Arc::new(Condvar::new()),
            model_up: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            wait: MASK_WAIT,
            model_time: None,
            mask_from: None,
            stats: Stats::default(),
            mask: vec![0.0; MASK * MASK],
            have_mask: false,
            fitted: None,
            blur: Vec::new(),
            blurred: Vec::new(),
            soften_sum: Vec::new(),
            denoiser: Denoiser::default(),
            size: (0, 0),
            reset_at: None,
            model_dead: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            told_dead: false,
            segmenter,
            hidden: false,
            blurred_now: false,
            avatar_frames: false,
        }
    }

    /// A processor for the avatar camera's frames (`on`), which keep their
    /// own picture; otherwise a camera's.
    pub fn avatar_frames(mut self, on: bool) -> Self {
        self.avatar_frames = on;
        self
    }

    /// How the mask kept up with the last frame.
    pub fn stats(&self) -> Stats {
        self.stats
    }

    fn worker(&mut self) -> Option<&Arc<Inbox>> {
        if self.to_worker.is_none() && !self.model_dead.load(std::sync::atomic::Ordering::Relaxed) {
            let inbox = Arc::new(Inbox::default());
            let rx = inbox.clone();
            let newest = self.newest.clone();
            let (ready, up) = (self.mask_ready.clone(), self.model_up.clone());
            let end = WorkerEnd(self.model_dead.clone(), inbox.clone());
            let load = self.segmenter;
            let spawned = std::thread::Builder::new()
                .name("ost-vfx-segment".into())
                .spawn(move || {
                    let _end = end;
                    let seg = match load() {
                        Ok(s) => s,
                        Err(e) => {
                            eprintln!("ost-vfx: the segmentation model didn't load: {e}");
                            return;
                        }
                    };
                    up.store(true, std::sync::atomic::Ordering::Relaxed);
                    while let Some((taken, rgb)) = rx.wait() {
                        let started = std::time::Instant::now();
                        if let Ok(mask) = seg.segment(&rgb) {
                            *newest.lock().unwrap() = Some((taken, started.elapsed(), mask));
                            MODEL_FAILED.store(false, std::sync::atomic::Ordering::Relaxed);
                            ready.notify_all();
                        }
                    }
                });
            match spawned {
                Ok(_) => self.to_worker = Some(inbox),
                Err(_) => self
                    .model_dead
                    .store(true, std::sync::atomic::Ordering::Relaxed),
            }
        }
        self.to_worker.as_ref()
    }

    /// Apply the chosen effects to an I420 frame in place: brightness,
    /// soft focus and the background, then a video app's filter.
    /// Fit `p` to the frame unless the cache already holds it at this size
    /// (the cache is keyed by the picture's id).
    fn fit_background(&mut self, p: &Picture, w: usize, h: usize) {
        if !matches!(&self.fitted, Some((fw, fh, id, _)) if *fw == w && *fh == h && *id == p.id()) {
            self.fitted = Some((w, h, p.id(), fit_cover(p, w, h)));
        }
    }

    /// The Weatherperson effect, after [`Self::process`] (and after the
    /// self-view took its copy): the background cut out into the luma.
    /// Without a mask to trust (none yet, the model gone) everything is
    /// background: luma 0, colour neutral, never the room (TASK-1084). The
    /// avatar's frames are left as they are.
    pub fn presenter_effect(&mut self, width: u32, height: u32, data: &mut [u8]) {
        let (w, h) = (width as usize, height as usize);
        if !presenter_mask() || self.avatar_frames || data.len() < w * h * 3 / 2 {
            return;
        }
        if self.have_mask {
            apply_implicit_mask(data, &self.mask, w, h);
        } else {
            data[..w * h].fill(0);
            data[w * h..w * h * 3 / 2].fill(128);
        }
    }

    pub fn process(&mut self, width: u32, height: u32, data: &mut [u8]) {
        self.hidden = false;
        self.blurred_now = false;
        // An avatar is drawn with its own background; Teams' video effects
        // are the camera's. Decided by where the frames come from, not by
        // the avatar being on: a camera still sending while the avatar
        // takes over gets its effects (TASK-1084).
        if self.avatar_frames {
            return;
        }
        // Denoising is the camera's own filter: first, and also while you
        // pick Green Screen's colour.
        let t = std::time::Instant::now();
        if current().denoise {
            self.denoiser.apply(width as usize, height as usize, data);
        } else {
            self.denoiser.reset();
        }
        self.stats.denoise = t.elapsed();
        // While you pick Green Screen's colour you see your real backdrop.
        if PICKING.load(std::sync::atomic::Ordering::Relaxed) {
            // The mask isn't kept up meanwhile: forget it, and answers
            // about pictures from before (TASK-1084).
            self.reset();
            return;
        }
        self.own_effects(width, height, data);
        filter::apply(width, height, data, self.hidden);
    }

    fn own_effects(&mut self, width: u32, height: u32, data: &mut [u8]) {
        // Steps this frame skips show as none.
        self.stats.input = std::time::Duration::ZERO;
        self.stats.wait = std::time::Duration::ZERO;
        self.stats.effects = std::time::Duration::ZERO;
        let s = current();
        let (w, h) = (width as usize, height as usize);
        if data.len() < w * h * 3 / 2 || w < 2 || h < 2 {
            return;
        }
        if s.brightness {
            brighten(&mut data[..w * h]);
        }
        let presenter = presenter_mask();
        if matches!(s.background, Background::None) && !s.soft_focus && !presenter {
            // Nothing needs the mask: forget it, and whatever the model
            // still answers about pictures from before, so a background
            // chosen again doesn't cut you out where you used to be.
            self.reset();
            return;
        }
        // Another frame size: another camera (or the same one set up
        // again); the mask was made of a picture that isn't this one.
        if self.size != (w, h) {
            if self.size != (0, 0) {
                self.reset();
            }
            self.size = (w, h);
        }
        // This frame for the model; its mask is waited for a moment (the
        // model takes a few ms), so that it fits this frame. A busy model
        // isn't waited for longer: the newest mask is used.
        let taken = std::time::Instant::now();
        let input = model_input(data, width, height);
        self.stats.input = taken.elapsed();
        if let Some(inbox) = self.worker() {
            inbox.put((taken, input));
        }
        // A blur needs no mask: made while the model works on this frame
        // (an effect's cost, so it counts in the effects' time).
        let blurring = std::time::Instant::now();
        if let Background::Blur(kind) = &s.background {
            let f = if *kind == Blur::Portrait { 4 } else { 8 };
            blur_i420(data, w, h, f, &mut self.blurred);
            self.blurred_now = true;
        }
        self.stats.effects = blurring.elapsed();
        let waited = std::time::Instant::now();
        let mut newest = self.newest.lock().unwrap();
        let model_keeps_up = self
            .model_time
            .is_none_or(|t| t + MASK_WAIT_MARGIN <= self.wait);
        if model_keeps_up
            && !self.wait.is_zero()
            && self.model_up.load(std::sync::atomic::Ordering::Relaxed)
        {
            let (n, timeout) = self
                .mask_ready
                .wait_timeout_while(
                    newest,
                    self.wait,
                    |n| !matches!(n, Some((from, ..)) if *from >= taken),
                )
                .unwrap();
            newest = n;
            if timeout.timed_out() {
                // At least this slow: the frames after don't wait until a
                // mask comes back faster.
                self.model_time = Some(self.model_time.unwrap_or_default().max(self.wait));
            }
        }
        let got = newest.take();
        drop(newest);
        self.stats.wait = waited.elapsed();
        // A mask that stopped being renewed no longer shows where you are.
        if self.mask_from.is_some_and(|t| t.elapsed() > MASK_STALE) {
            self.have_mask = false;
        }
        if self.model_dead.load(std::sync::atomic::Ordering::Relaxed) {
            self.have_mask = false;
            // (Every frame while dead: another camera's worker that
            // delivered meanwhile doesn't make it untrue here.)
            MODEL_FAILED.store(true, std::sync::atomic::Ordering::Relaxed);
            if !self.told_dead {
                self.told_dead = true;
                eprintln!(
                    "ost-vfx: person segmentation stopped: with a background or blur chosen, the camera's whole picture is covered"
                );
            }
        }
        // A mask is as old as the picture it was made from: one made from
        // a picture taken before a reset, or older than MASK_STALE, isn't
        // taken (nor eased in).
        let got = got.filter(|(from, ..)| {
            self.reset_at.is_none_or(|r| *from >= r) && from.elapsed() <= MASK_STALE
        });
        if let Some((from, took, m)) = got {
            self.mask_from = Some(from);
            self.stats.segment = took;
            // Half the new time: one fast mask is enough to wait again.
            self.model_time = Some(self.model_time.map_or(took, |t| (t + took) / 2));
            // (Feathered by the Segmenter already.)
            if self.have_mask {
                for (a, b) in self.mask.iter_mut().zip(m.iter()) {
                    *a = *a * 0.4 + *b * 0.6;
                }
            } else {
                self.mask = m;
                self.have_mask = true;
            }
        }
        // Green Screen with your backdrop's colour set keys it out by
        // colour alone: it needs no mask.
        let keyed = matches!(s.green_screen, Some(GreenScreen { color: Some(_) }))
            && !matches!(s.background, Background::Loading);
        if !self.have_mask && !keyed {
            // Nothing to cut you out with yet (the model still starting,
            // or gone): with a background chosen, nothing of the room
            // shows (TASK-1084). Soft focus, brightness and the presenter
            // modes alone wait for the mask, as before.
            if s.background.covers() {
                self.cover(&s, w, h, data);
            }
            return;
        }
        self.stats.mask_age = self.mask_from.map(|t| taken.saturating_duration_since(t));
        let started = std::time::Instant::now();
        self.effects(&s, w, h, data);
        self.stats.effects += started.elapsed();
    }

    /// Soft focus and the background, with the mask in hand.
    fn effects(&mut self, s: &Settings, w: usize, h: usize, data: &mut [u8]) {
        let presenter = presenter_mask();
        if s.soft_focus && self.have_mask {
            soften(
                &mut data[..w * h],
                &self.mask,
                w,
                h,
                &mut self.blur,
                &mut self.soften_sum,
            );
        }
        if presenter && matches!(s.background, Background::None) {
            return;
        }
        // What goes behind you.
        let picture = match &s.background {
            Background::Picture(p) => Some(p.clone()),
            Background::Animated(a) => a.frame(),
            _ => None,
        };
        let back: &[u8] = match (&s.background, picture) {
            (Background::Blur(_), _) => &self.blurred,
            (_, Some(p)) => {
                self.fit_background(&p, w, h);
                &self.fitted.as_ref().unwrap().3
            }
            (Background::None, _) => return,
            // An animation with no frame yet, or a background not ready:
            // the whole frame covered.
            _ => {
                self.cover(s, w, h, data);
                return;
            }
        };
        match s.green_screen {
            Some(GreenScreen { color: Some(c) }) => {
                let yuv = rgb_to_yuv(c);
                composite_keyed(data, back, w, h, [yuv[1], yuv[2]]);
            }
            Some(GreenScreen { color: None }) => {
                // Find the backdrop: the average of what the mask calls
                // background.
                if let Some(c) = backdrop_colour(data, &self.mask, w, h) {
                    *detected_cell().lock().unwrap() = Some(c);
                }
                composite(data, back, &self.mask, w, h);
            }
            None => composite(data, back, &self.mask, w, h),
        }
        self.hidden = true;
    }

    /// Forget the mask: the camera's picture is another one now (another
    /// camera, or the same after a pause). Until a new mask comes, a
    /// background covers the whole frame.
    pub fn reset(&mut self) {
        self.have_mask = false;
        self.mask_from = None;
        self.reset_at = Some(std::time::Instant::now());
        *self.newest.lock().unwrap() = None;
    }

    /// Whether the last frame [`Self::process`] gave has the room hidden.
    pub fn room_hidden(&self) -> bool {
        self.hidden
    }

    /// Before a processed frame leaves (the call's sender, after the
    /// self-view took its copy): with a background chosen, a frame that
    /// still shows the room (while you pick Green Screen's colour, which
    /// only your self-view shows) is covered (TASK-1084). An avatar's own
    /// picture is left alone.
    pub fn seal(&mut self, width: u32, height: u32, data: &mut [u8]) {
        if self.hidden || self.avatar_frames {
            return;
        }
        let s = current();
        let (w, h) = (width as usize, height as usize);
        if s.background.covers() && data.len() >= w * h * 3 / 2 && w >= 2 && h >= 2 {
            self.cover(&s, w, h, data);
        }
    }

    /// No mask to trust: cover the whole frame for the chosen background
    /// (the picture alone, or a blur of it all), so nothing of the room
    /// shows (TASK-1084).
    fn cover(&mut self, s: &Settings, w: usize, h: usize, data: &mut [u8]) {
        let picture = match &s.background {
            Background::Picture(p) => Some(p.clone()),
            Background::Animated(a) => a.frame(),
            _ => None,
        };
        if let Some(p) = picture {
            self.fit_background(&p, w, h);
            let fitted = &self.fitted.as_ref().unwrap().3;
            data[..fitted.len()].copy_from_slice(fitted);
            self.hidden = true;
            return;
        }
        // The blur made of this frame while the model worked, or one made
        // now (Standard for anything but Portrait: a background still
        // loading, an animation with no frame yet, a frame sealed before
        // it leaves).
        if !self.blurred_now || self.blurred.len() != w * h * 3 / 2 {
            let f = if matches!(s.background, Background::Blur(Blur::Portrait)) {
                4
            } else {
                8
            };
            blur_i420(data, w, h, f, &mut self.blurred);
        }
        data[..self.blurred.len()].copy_from_slice(&self.blurred);
        self.hidden = true;
    }
}

/// The average colour (RGB) where the mask is sure there's no one.
pub fn backdrop_colour(data: &[u8], mask: &[f32], w: usize, h: usize) -> Option<[u8; 3]> {
    let (mut sy, mut su, mut sv, mut n) = (0f64, 0f64, 0f64, 0f64);
    let (cw, ch) = (w / 2, h / 2);
    for y in (0..ch).step_by(2) {
        for x in (0..cw).step_by(2) {
            if alpha_at(mask, w, h, x * 2, y * 2) > 0.02 {
                continue;
            }
            sy += data[(y * 2) * w + x * 2] as f64;
            su += data[w * h + y * cw + x] as f64;
            sv += data[w * h + cw * ch + y * cw + x] as f64;
            n += 1.0;
        }
    }
    (n > 50.0).then(|| yuv_to_rgb((sy / n) as f32, (su / n) as f32, (sv / n) as f32))
}

/// Green Screen: what is close to the backdrop's chroma (`key` U, V)
/// becomes the background, the rest stays; a soft band between keeps edges
/// clean.
pub fn composite_keyed(data: &mut [u8], back: &[u8], w: usize, h: usize, key: [f32; 2]) {
    let (cw, ch) = (w / 2, h / 2);
    let mut alpha = vec![0f32; cw * ch];
    for y in 0..ch {
        for x in 0..cw {
            let u = data[w * h + y * cw + x] as f32 - key[0];
            let v = data[w * h + cw * ch + y * cw + x] as f32 - key[1];
            let d = (u * u + v * v).sqrt();
            let t = ((d - 10.0) / 18.0).clamp(0.0, 1.0);
            alpha[y * cw + x] = t * t * (3.0 - 2.0 * t);
        }
    }
    for y in 0..h {
        for x in 0..w {
            let a = alpha[(y / 2) * cw + x / 2];
            let i = y * w + x;
            data[i] = (data[i] as f32 * a + back[i] as f32 * (1.0 - a)) as u8;
        }
    }
    for y in 0..ch {
        for x in 0..cw {
            let a = alpha[y * cw + x];
            for plane in [w * h, w * h + cw * ch] {
                let i = plane + y * cw + x;
                data[i] = (data[i] as f32 * a + back[i] as f32 * (1.0 - a)) as u8;
            }
        }
    }
}

/// A video app's filter (Teams' Filters: Frames, Styles): the app runs
/// elsewhere (the desktop hosts Teams' Custom Filters web app); camera
/// frames are handed to it as NV12 and its newest processed frame comes
/// back. The camera never waits: each frame goes out, and the latest
/// result (when recent and the same size) replaces it.
pub mod filter {
    use std::sync::{Condvar, Mutex, OnceLock};
    use std::time::{Duration, Instant};

    /// A frame in NV12 (Y plane, then interleaved UV), as Teams' video apps
    /// take them.
    #[derive(Clone, Debug, PartialEq)]
    pub struct Frame {
        pub width: u32,
        pub height: u32,
        pub seq: u64,
        pub data: Vec<u8>,
    }

    #[derive(Default)]
    struct State {
        active: bool,
        next_seq: u64,
        /// The newest camera frame waiting for the app.
        inbound: Option<Frame>,
        /// The app's newest result, and when it came.
        outbound: Option<(Frame, Instant)>,
        /// Whether the last frame handed to the app had the room hidden.
        last_hidden: bool,
        /// Only results made from this frame on are used: the first with
        /// the room hidden after one showing it (TASK-1084).
        accept_from: u64,
    }

    fn state() -> &'static (Mutex<State>, Condvar) {
        static S: OnceLock<(Mutex<State>, Condvar)> = OnceLock::new();
        S.get_or_init(|| (Mutex::new(State::default()), Condvar::new()))
    }

    /// Turn the filter path on (a filter is chosen and its app runs) or off.
    pub fn set_active(on: bool) {
        let (m, cv) = state();
        let mut s = m.lock().unwrap();
        s.active = on;
        if !on {
            s.inbound = None;
            s.outbound = None;
            // On again, the first frame with the room hidden starts anew.
            s.last_hidden = false;
        }
        cv.notify_all();
    }

    pub fn active() -> bool {
        state().0.lock().unwrap().active
    }

    /// How long a result stays usable (the app's last frame is shown no
    /// longer than this when it stalls).
    const FRESH: Duration = Duration::from_millis(400);

    /// The camera side: hand this frame to the app and replace it with the
    /// app's newest result. `room_hidden`: the frame shows nothing of the
    /// room (a background is chosen and covers it). From the first such
    /// frame after one that showed the room, the app's results made from
    /// earlier frames (it may still be working on one, or send one late)
    /// are no longer used, so they can't put the room back over the
    /// background (TASK-1084).
    pub fn apply(width: u32, height: u32, i420: &mut [u8], room_hidden: bool) {
        let (m, cv) = state();
        let mut s = m.lock().unwrap();
        if !s.active {
            return;
        }
        s.next_seq += 1;
        let seq = s.next_seq;
        if room_hidden && !s.last_hidden {
            s.accept_from = seq;
            s.outbound = None;
        }
        s.last_hidden = room_hidden;
        s.inbound = Some(Frame {
            width,
            height,
            seq,
            data: i420_to_nv12(i420, width as usize, height as usize),
        });
        cv.notify_all();
        if let Some((f, at)) = &s.outbound
            && f.width == width
            && f.height == height
            && f.seq >= s.accept_from
            && at.elapsed() < FRESH
        {
            nv12_to_i420(&f.data, width as usize, height as usize, i420);
        }
    }

    /// The app side: the next camera frame newer than `after`, waiting up
    /// to `wait` for one.
    pub fn next_frame(after: u64, wait: Duration) -> Option<Frame> {
        let (m, cv) = state();
        let deadline = Instant::now() + wait;
        let mut s = m.lock().unwrap();
        loop {
            if let Some(f) = &s.inbound
                && f.seq > after
            {
                return Some(f.clone());
            }
            let now = Instant::now();
            if now >= deadline || !s.active {
                return None;
            }
            s = cv.wait_timeout(s, deadline - now).unwrap().0;
        }
    }

    /// The app side: a processed frame (NV12); its `seq` is the camera
    /// frame it was made from.
    pub fn put_processed(f: Frame) {
        let (m, _) = state();
        let mut s = m.lock().unwrap();
        if s.active
            && f.seq >= s.accept_from
            && crate::yuv420_len(f.width, f.height).is_some_and(|n| f.data.len() >= n)
        {
            s.outbound = Some((f, Instant::now()));
        }
    }

    pub fn i420_to_nv12(i420: &[u8], w: usize, h: usize) -> Vec<u8> {
        let (ys, cs) = (w * h, (w / 2) * (h / 2));
        let mut out = Vec::with_capacity(ys + 2 * cs);
        out.extend_from_slice(&i420[..ys]);
        let (u, v) = (&i420[ys..ys + cs], &i420[ys + cs..ys + 2 * cs]);
        for i in 0..cs {
            out.push(u[i]);
            out.push(v[i]);
        }
        out
    }

    pub fn nv12_to_i420(nv12: &[u8], w: usize, h: usize, out: &mut [u8]) {
        let (ys, cs) = (w * h, (w / 2) * (h / 2));
        out[..ys].copy_from_slice(&nv12[..ys]);
        for i in 0..cs {
            out[ys + i] = nv12[ys + 2 * i];
            out[ys + cs + i] = nv12[ys + 2 * i + 1];
        }
    }
}

/// The model's mask feathered: its 256x144 cut is coarse at 720p, and
/// would show as steps along the edge, in a call and in a clip's backdrop
/// alike.
fn feathered(mut mask: Vec<f32>) -> Vec<f32> {
    feather(&mut mask, &mut Vec::new());
    mask
}

/// A MASK x MASK grid smoothed by a 3x3 binomial (1 2 1 each way; edges
/// repeated), which softens a stepped cut by about a point of the grid.
fn feather(mask: &mut [f32], tmp: &mut Vec<f32>) {
    if mask.len() != MASK * MASK {
        return;
    }
    tmp.clear();
    tmp.resize(MASK * MASK, 0.0);
    for y in 0..MASK {
        let row = &mask[y * MASK..][..MASK];
        for x in 0..MASK {
            let (l, r) = (row[x.saturating_sub(1)], row[(x + 1).min(MASK - 1)]);
            tmp[y * MASK + x] = (l + 2.0 * row[x] + r) * 0.25;
        }
    }
    for y in 0..MASK {
        let (up, down) = (y.saturating_sub(1), (y + 1).min(MASK - 1));
        for x in 0..MASK {
            mask[y * MASK + x] =
                (tmp[up * MASK + x] + 2.0 * tmp[y * MASK + x] + tmp[down * MASK + x]) * 0.25;
        }
    }
}

/// The mask at a frame point (bilinear), eased so edges are soft but firm.
fn alpha_at(mask: &[f32], w: usize, h: usize, x: usize, y: usize) -> f32 {
    let fx = (x as f32 + 0.5) * MASK as f32 / w as f32 - 0.5;
    let fy = (y as f32 + 0.5) * MASK as f32 / h as f32 - 0.5;
    let x0 = fx.floor().clamp(0.0, (MASK - 1) as f32) as usize;
    let y0 = fy.floor().clamp(0.0, (MASK - 1) as f32) as usize;
    let (x1, y1) = ((x0 + 1).min(MASK - 1), (y0 + 1).min(MASK - 1));
    let (tx, ty) = (
        (fx - x0 as f32).clamp(0.0, 1.0),
        (fy - y0 as f32).clamp(0.0, 1.0),
    );
    let a = mask[y0 * MASK + x0] * (1.0 - tx) + mask[y0 * MASK + x1] * tx;
    let b = mask[y1 * MASK + x0] * (1.0 - tx) + mask[y1 * MASK + x1] * tx;
    let p = a * (1.0 - ty) + b * ty;
    // Smoothstep from 0.3 to 0.7.
    let t = ((p - 0.3) / 0.4).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where a frame's column (or row) `x` of `n` falls on the mask: the two
/// mask points beside it and the second's weight, as [`alpha_at`] has it.
fn mask_tap(x: usize, n: usize) -> (usize, usize, f32) {
    let f = (x as f32 + 0.5) * MASK as f32 / n as f32 - 0.5;
    let x0 = f.floor().clamp(0.0, (MASK - 1) as f32) as usize;
    (
        (x0),
        (x0 + 1).min(MASK - 1),
        (f - x0 as f32).clamp(0.0, 1.0),
    )
}

/// The runs of columns that fall between the same two mask points:
/// (first mask point, second, first column, end).
fn tap_runs(xs: &[(usize, usize, f32)]) -> Vec<(usize, usize, usize, usize)> {
    let mut runs: Vec<(usize, usize, usize, usize)> = Vec::new();
    for (x, &(x0, x1, _)) in xs.iter().enumerate() {
        match runs.last_mut() {
            Some(r) if r.0 == x0 && r.1 == x1 => r.3 = x + 1,
            _ => runs.push((x0, x1, x, x + 1)),
        }
    }
    runs
}

/// One row of [`composite`]: where the four mask points around a run are
/// all clearly background (or all clearly you), the run is copied (or
/// left): their alpha is exactly 0 (or 1) — the margin to smoothstep's
/// 0.3 and 0.7 covers rounding — so only the edges are worked out, with
/// [`alpha_at`]'s arithmetic. The result is the same as blending every
/// point.
fn composite_row(
    data: &mut [u8],
    back: &[u8],
    mask: &[f32],
    yt: (usize, usize, f32),
    xs: &[(usize, usize, f32)],
    runs: &[(usize, usize, usize, usize)],
) {
    let (y0, y1, ty) = yt;
    let (r0, r1) = (&mask[y0 * MASK..][..MASK], &mask[y1 * MASK..][..MASK]);
    for &(x0, x1, start, end) in runs {
        let m = [r0[x0], r0[x1], r1[x0], r1[x1]];
        if m.iter().all(|&v| v <= 0.29) {
            data[start..end].copy_from_slice(&back[start..end]);
            continue;
        }
        if m.iter().all(|&v| v >= 0.71) {
            continue;
        }
        for x in start..end {
            let tx = xs[x].2;
            let a = r0[x0] * (1.0 - tx) + r0[x1] * tx;
            let b = r1[x0] * (1.0 - tx) + r1[x1] * tx;
            let p = a * (1.0 - ty) + b * ty;
            // Smoothstep from 0.3 to 0.7.
            let t = ((p - 0.3) / 0.4).clamp(0.0, 1.0);
            let a = t * t * (3.0 - 2.0 * t);
            data[x] = (data[x] as f32 * a + back[x] as f32 * (1.0 - a)) as u8;
        }
    }
}

/// You over `back` (both I420, the same size), by the mask.
pub fn composite(data: &mut [u8], back: &[u8], mask: &[f32], w: usize, h: usize) {
    let xs: Vec<_> = (0..w).map(|x| mask_tap(x, w)).collect();
    let runs = tap_runs(&xs);
    for y in 0..h {
        let i = y * w;
        composite_row(
            &mut data[i..i + w],
            &back[i..i + w],
            mask,
            mask_tap(y, h),
            &xs,
            &runs,
        );
    }
    let (cw, ch) = (w / 2, h / 2);
    let xs: Vec<_> = (0..cw).map(|x| mask_tap(x * 2 + 1, w)).collect();
    let runs = tap_runs(&xs);
    for y in 0..ch {
        let yt = mask_tap(y * 2 + 1, h);
        for plane in [w * h, w * h + cw * ch] {
            let i = plane + y * cw;
            composite_row(&mut data[i..i + cw], &back[i..i + cw], mask, yt, &xs, &runs);
        }
    }
}

/// A blur of the whole frame: each plane shrunk by `f` (8 for Standard
/// blur, 4 for Portrait blur's lighter one), box-blurred twice, and
/// stretched back.
pub fn blur_i420(data: &[u8], w: usize, h: usize, f: usize, out: &mut Vec<u8>) {
    out.resize(w * h * 3 / 2, 0);
    let planes = [
        (0, w, h),
        (w * h, w / 2, h / 2),
        (w * h + w * h / 4, w / 2, h / 2),
    ];
    for (off, pw, ph) in planes {
        let f = f.max(1);
        let (sw, sh) = (pw.div_ceil(f).max(1), ph.div_ceil(f).max(1));
        // Each block's mean (sums of whole numbers: exact in any order).
        let mut small = vec![0f32; sw * sh];
        let mut sums = vec![0u32; sw];
        for sy in 0..sh {
            sums.iter_mut().for_each(|v| *v = 0);
            let rows = sy * f..((sy + 1) * f).min(ph);
            let nrows = rows.len() as u32;
            for y in rows {
                let row = &data[off + y * pw..][..pw];
                for (sx, chunk) in row.chunks(f).enumerate() {
                    sums[sx] += chunk.iter().map(|&v| v as u32).sum::<u32>();
                }
            }
            for sx in 0..sw {
                let n = (((sx + 1) * f).min(pw) - sx * f) as u32 * nrows;
                small[sy * sw + sx] = if n > 0 {
                    sums[sx] as f32 / n as f32
                } else {
                    0.0
                };
            }
        }
        for _ in 0..2 {
            let src = small.clone();
            for sy in 0..sh {
                for sx in 0..sw {
                    let (mut sum, mut n) = (0f32, 0f32);
                    for dy in -2i32..=2 {
                        for dx in -2i32..=2 {
                            let (x, y) = (sx as i32 + dx, sy as i32 + dy);
                            if x >= 0 && y >= 0 && (x as usize) < sw && (y as usize) < sh {
                                sum += src[y as usize * sw + x as usize];
                                n += 1.0;
                            }
                        }
                    }
                    small[sy * sw + sx] = sum / n;
                }
            }
        }
        // Stretched back (bilinear): each column's and row's taps worked
        // out once.
        let tap = |i: usize, n: usize| {
            let fi = ((i as f32 + 0.5) / f as f32 - 0.5).max(0.0);
            let i0 = (fi as usize).min(n - 1);
            (i0, (i0 + 1).min(n - 1), fi - i0 as f32)
        };
        let xs: Vec<_> = (0..pw).map(|x| tap(x, sw)).collect();
        for y in 0..ph {
            let (y0, y1, ty) = tap(y, sh);
            let (r0, r1) = (&small[y0 * sw..][..sw], &small[y1 * sw..][..sw]);
            let row = &mut out[off + y * pw..][..pw];
            for (o, &(x0, x1, tx)) in row.iter_mut().zip(&xs) {
                let a = r0[x0] * (1.0 - tx) + r0[x1] * tx;
                let b = r1[x0] * (1.0 - tx) + r1[x1] * tx;
                *o = (a * (1.0 - ty) + b * ty) as u8;
            }
        }
    }
}

/// I420 bytes of a `w` x `h` picture.
fn i420_len(w: usize, h: usize) -> Option<usize> {
    w.checked_mul(h)?
        .checked_add((w / 2).checked_mul(h / 2)?.checked_mul(2)?)
}

/// The picture scaled to cover w x h (centred, cropped), as I420. A
/// picture too small to sample (under 2 x 2: no chroma) or whose data is
/// shorter than its size says gives a plain grey frame instead (review
/// M8g: it underflowed or read past the end).
pub fn fit_cover(p: &Picture, w: usize, h: usize) -> Vec<u8> {
    let (pw, ph) = (p.width as usize, p.height as usize);
    if pw < 2 || ph < 2 || i420_len(pw, ph).is_none_or(|n| p.data.len() < n) {
        return vec![128u8; w * h * 3 / 2];
    }
    let scale = (w as f32 / pw as f32).max(h as f32 / ph as f32);
    let (ox, oy) = (
        (pw as f32 * scale - w as f32) / 2.0,
        (ph as f32 * scale - h as f32) / 2.0,
    );
    let mut out = vec![0u8; w * h * 3 / 2];
    let sample = |plane_off: usize, plane_w: usize, plane_h: usize, x: f32, y: f32| -> u8 {
        let (xi, yi) = ((x as usize).min(plane_w - 1), (y as usize).min(plane_h - 1));
        p.data[plane_off + yi * plane_w + xi]
    };
    for y in 0..h {
        for x in 0..w {
            out[y * w + x] = sample(0, pw, ph, (x as f32 + ox) / scale, (y as f32 + oy) / scale);
        }
    }
    let (cw, ch, pcw, pch) = (w / 2, h / 2, pw / 2, ph / 2);
    for y in 0..ch {
        for x in 0..cw {
            let (sx, sy) = (
                (x as f32 * 2.0 + ox) / scale / 2.0,
                (y as f32 * 2.0 + oy) / scale / 2.0,
            );
            out[w * h + y * cw + x] = sample(pw * ph, pcw, pch, sx, sy);
            out[w * h + cw * ch + y * cw + x] = sample(pw * ph + pcw * pch, pcw, pch, sx, sy);
        }
    }
    out
}

/// Soft focus: on you (by the mask), small differences in brightness are
/// evened out (skin smoothed) while edges, eyes and hair stay sharp.
pub fn soften(
    yplane: &mut [u8],
    mask: &[f32],
    w: usize,
    h: usize,
    scratch: &mut Vec<u8>,
    sum: &mut Vec<u32>,
) {
    // A 5 x 5 box mean from an integral image, in `sum` (kept from frame
    // to frame: 3.5 MiB at 720p). Every entry but the first row and column
    // is written below; those are zeroed.
    sum.resize((w + 1) * (h + 1), 0);
    sum[..=w].fill(0);
    for y in 1..=h {
        sum[y * (w + 1)] = 0;
    }
    for y in 0..h {
        let mut row = 0u32;
        for x in 0..w {
            row += yplane[y * w + x] as u32;
            sum[(y + 1) * (w + 1) + x + 1] = sum[y * (w + 1) + x + 1] + row;
        }
    }
    scratch.resize(w * h, 0);
    scratch.copy_from_slice(&yplane[..w * h]);
    let r = 2usize;
    for y in 0..h {
        let (y0, y1) = (y.saturating_sub(r), (y + r + 1).min(h));
        for x in 0..w {
            let a = alpha_at(mask, w, h, x, y);
            if a <= 0.0 {
                continue;
            }
            let (x0, x1) = (x.saturating_sub(r), (x + r + 1).min(w));
            let total = sum[y1 * (w + 1) + x1] + sum[y0 * (w + 1) + x0]
                - sum[y0 * (w + 1) + x1]
                - sum[y1 * (w + 1) + x0];
            let mean = total as f32 / ((y1 - y0) * (x1 - x0)) as f32;
            let v = scratch[y * w + x] as f32;
            // Only small differences are smoothed (an edge is kept).
            let d = (v - mean).abs();
            let k = (1.0 - d / 18.0).clamp(0.0, 1.0) * 0.8 * a;
            yplane[y * w + x] = (v + (mean - v) * k).round() as u8;
        }
    }
}

/// Denoising: a motion-adaptive temporal filter. Where a point changes a
/// little from one frame to the next (sensor grain), the new value is
/// blended into what was shown there; where it changes a lot (you moved),
/// it is taken as it is, so motion never smears. What counts as "a
/// little" follows the camera's own grain, measured on each frame (the
/// lower quartile of the frame-to-frame changes: grain moves every point,
/// you move only some, so moving doesn't raise it while less than three
/// quarters of the picture moves), so a clean camera is left alone and a
/// grainy one in low light is calmed (by about half, on a still picture).
#[derive(Default)]
pub struct Denoiser {
    /// The last frame shown (I420), and its size.
    prev: Vec<u8>,
    size: (usize, usize),
    /// The noise threshold in use (luma, eased between frames).
    threshold: f32,
}

/// The threshold's bounds (luma steps), and its share for chroma.
const DENOISE_MIN: f32 = 6.0;
/// At most this: a higher one blends real edges (a face moving over a dark
/// backdrop) into what was there, a ghost that trails for frames.
const DENOISE_MAX: f32 = 28.0;
const DENOISE_CHROMA: f32 = 0.7;
/// The threshold per step of grain (the lower quartile of the changes).
const DENOISE_GRAIN: f32 = 9.0;
/// How much of a still point's new value is taken (of 256): the rest is
/// the frames before it.
const DENOISE_KEEP: u32 = 40;
/// Up to this share of the threshold a change is all grain; above it the
/// new value is taken more and more, all of it at the threshold.
const DENOISE_KNEE: f32 = 0.6;

impl Denoiser {
    pub fn reset(&mut self) {
        self.prev.clear();
        self.size = (0, 0);
        self.threshold = 0.0;
    }

    pub fn apply(&mut self, w: usize, h: usize, data: &mut [u8]) {
        let len = w * h + 2 * (w.div_ceil(2) * h.div_ceil(2));
        if w == 0 || h == 0 || data.len() < len {
            return;
        }
        if self.size != (w, h) || self.prev.len() != len {
            self.prev.clear();
            self.prev.extend_from_slice(&data[..len]);
            self.size = (w, h);
            self.threshold = 0.0;
            return;
        }
        // The grain: the lower quartile of the changes of a sample of
        // points (you moving changes only some of them, which the median
        // would follow). Read between whole steps: each step stands for
        // the half step either side of it.
        let mut hist = [0u32; 256];
        let mut n = 0u32;
        for (c, p) in data[..w * h].iter().zip(&self.prev[..w * h]).step_by(7) {
            hist[(*c as i32 - *p as i32).unsigned_abs() as usize] += 1;
            n += 1;
        }
        let quarter = n as f32 / 4.0;
        let mut seen = 0u32;
        let mut grain = 0.0;
        for (step, &k) in hist.iter().enumerate() {
            if k > 0 && (seen + k) as f32 >= quarter {
                grain = (step as f32 - 0.5 + (quarter - seen as f32) / k as f32).max(0.0);
                break;
            }
            seen += k;
        }
        // On grain alone the lower quartile is about half the median, so
        // nine times it is about four times the median: as strong on a
        // still picture as a median would be.
        let want = (grain * DENOISE_GRAIN + 1.0).clamp(DENOISE_MIN, DENOISE_MAX);
        self.threshold = if self.threshold == 0.0 {
            want
        } else {
            self.threshold * 0.8 + want * 0.2
        };
        let luma = weights(self.threshold);
        let chroma = weights((self.threshold * DENOISE_CHROMA).max(DENOISE_MIN * 0.7));
        let (y, uv) = data[..len].split_at_mut(w * h);
        let (py, puv) = self.prev.split_at_mut(w * h);
        blend(y, py, &luma);
        blend(uv, puv, &chroma);
    }
}

/// The share of the new value taken (of 256) for each size of change.
fn weights(threshold: f32) -> [u32; 256] {
    let t = threshold.max(1.0);
    let mut out = [256u32; 256];
    for (d, w) in out.iter_mut().enumerate() {
        let x = d as f32 / t;
        if x < DENOISE_KNEE {
            *w = DENOISE_KEEP;
        } else if x < 1.0 {
            let ramp = (x - DENOISE_KNEE) / (1.0 - DENOISE_KNEE);
            *w = DENOISE_KEEP + ((256 - DENOISE_KEEP) as f32 * ramp) as u32;
        }
    }
    out
}

fn blend(cur: &mut [u8], prev: &mut [u8], weight: &[u32; 256]) {
    for (c, p) in cur.iter_mut().zip(prev.iter_mut()) {
        let (a, b) = (*p as i32, *c as i32);
        let k = weight[(b - a).unsigned_abs() as usize] as i32;
        let v = (a + (((b - a) * k + 128) >> 8)) as u8;
        *c = v;
        *p = v;
    }
}

/// Adjust brightness: a dim picture is lifted (gamma), a well-lit one left
/// as it is.
pub fn brighten(yplane: &mut [u8]) {
    if yplane.is_empty() {
        return;
    }
    let mean = yplane.iter().step_by(7).map(|&v| v as u32).sum::<u32>() as f32
        / yplane.iter().step_by(7).count() as f32;
    if mean >= 110.0 {
        return;
    }
    // Bring the mean towards 120: y' = 255 (y / 255)^g.
    let g = ((120.0f32 / 255.0).ln() / (mean.max(8.0) / 255.0).ln()).clamp(0.45, 1.0);
    let lut: Vec<u8> = (0..256)
        .map(|v| (255.0 * (v as f32 / 255.0).powf(g)).round() as u8)
        .collect();
    for v in yplane.iter_mut() {
        *v = lut[*v as usize];
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn frame_sizes_from_a_page_are_checked() {
        assert_eq!(yuv420_len(4, 2), Some(12));
        assert_eq!(yuv420_len(1280, 720), Some(1280 * 720 * 3 / 2));
        assert_eq!(yuv420_len(MAX_SIDE, MAX_SIDE), Some(8192 * 8192 * 3 / 2));
        // Empty, past 8K, or a size whose u32 product wraps (65536 x 65536
        // was 0 bytes before): refused.
        assert_eq!(yuv420_len(0, 720), None);
        assert_eq!(yuv420_len(1280, 0), None);
        assert_eq!(yuv420_len(MAX_SIDE + 1, 2), None);
        assert_eq!(yuv420_len(65536, 65536), None);
        assert_eq!(yuv420_len(u32::MAX, u32::MAX), None);
    }

    #[test]
    fn a_dim_picture_is_brightened_and_a_bright_one_kept() {
        let mut dim = vec![40u8; 64];
        brighten(&mut dim);
        assert!(dim[0] > 80, "{}", dim[0]);
        let mut bright = vec![150u8; 64];
        brighten(&mut bright);
        assert_eq!(bright[0], 150);
    }

    #[test]
    fn the_background_shows_where_no_one_is() {
        let (w, h) = (8usize, 8usize);
        let mut frame = vec![200u8; w * h * 3 / 2];
        let back = vec![50u8; w * h * 3 / 2];
        composite(&mut frame, &back, &vec![0.0; MASK * MASK], w, h);
        assert!(frame.iter().all(|&v| v == 50));
        let mut frame = vec![200u8; w * h * 3 / 2];
        composite(&mut frame, &back, &vec![1.0; MASK * MASK], w, h);
        assert!(frame.iter().all(|&v| v == 200));
    }

    #[test]
    fn denoising_calms_grain_but_keeps_motion() {
        let (w, h) = (64usize, 36usize);
        let len = w * h * 3 / 2;
        // A still grey picture with grain (amplitude `a`) that changes
        // every frame.
        let mut seed = 1u32;
        let mut grain = |a: i32| -> Vec<u8> {
            (0..len)
                .map(|_| {
                    seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                    (128 + ((seed >> 16) % (2 * a as u32 + 1)) as i32 - a) as u8
                })
                .collect()
        };
        let change = |a: &[u8], b: &[u8]| {
            a[..w * h]
                .iter()
                .zip(&b[..w * h])
                .map(|(x, y)| (*x as i32 - *y as i32).abs())
                .sum::<i32>() as f32
                / (w * h) as f32
        };
        for a in [6, 20] {
            let mut d = Denoiser::default();
            let mut out = Vec::new();
            let mut raw = Vec::new();
            for _ in 0..30 {
                let f = grain(a);
                let mut g = f.clone();
                d.apply(w, h, &mut g);
                raw.push(f);
                out.push(g);
            }
            let before = change(&raw[28], &raw[29]);
            let after = change(&out[28], &out[29]);
            assert!(after < before * 0.6, "grain {a}: {after} vs {before}");
            // You move: a big change comes through at once.
            let mut moved = vec![250u8; len];
            d.apply(w, h, &mut moved);
            assert!(moved.iter().all(|&v| v == 250), "grain {a}");
        }
        // The first frame (or one of a new size) is taken as it is, and a
        // clean camera stays exactly as it is.
        let mut d = Denoiser::default();
        let mut first = grain(4);
        let copy = first.clone();
        d.apply(w, h, &mut first);
        assert_eq!(first, copy);
        let mut d = Denoiser::default();
        for _ in 0..3 {
            let mut f = vec![90u8; len];
            d.apply(w, h, &mut f);
            assert!(f.iter().all(|&v| v == 90));
        }
    }

    #[test]
    fn soft_focus_evens_out_skin_but_keeps_edges() {
        let (w, h) = (16usize, 16usize);
        // Gentle noise on the left, a hard edge in the middle.
        let mut y: Vec<u8> = (0..w * h)
            .map(|i| {
                if i % w < 8 {
                    120 + (i % 3) as u8 * 6
                } else {
                    240
                }
            })
            .collect();
        let before = y.clone();
        // The running sums are kept between frames, also across a size
        // change: a buffer left from a bigger frame (full of other sums)
        // gives the same picture as a fresh one.
        let mut fresh = y.clone();
        soften(
            &mut fresh,
            &vec![1.0; MASK * MASK],
            w,
            h,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        let mut sum = Vec::new();
        let mut bigger = vec![200u8; 24 * 20];
        soften(
            &mut bigger,
            &vec![1.0; MASK * MASK],
            24,
            20,
            &mut Vec::new(),
            &mut sum,
        );
        let kept = sum.capacity();
        soften(
            &mut y,
            &vec![1.0; MASK * MASK],
            w,
            h,
            &mut Vec::new(),
            &mut sum,
        );
        assert_eq!(y, fresh);
        assert_eq!(sum.capacity(), kept, "the buffer is reused");
        let spread = |v: &[u8]| {
            (0..h)
                .flat_map(|r| v[r * w + 2..r * w + 5].to_vec())
                .fold((255u8, 0u8), |(lo, hi), p| (lo.min(p), hi.max(p)))
        };
        let (lo0, hi0) = spread(&before);
        let (lo1, hi1) = spread(&y);
        assert!(hi1 - lo1 < hi0 - lo0, "{lo1}..{hi1} vs {lo0}..{hi0}");
        assert_eq!(y[5 * w + 12], 240);
        assert!(y[5 * w + 7] < 140, "{}", y[5 * w + 7]);
    }

    #[test]
    fn nv12_round_trips_and_the_filter_result_replaces_the_frame() {
        let _g = crate::more_tests::globals();
        let (w, h) = (4usize, 2usize);
        let i420: Vec<u8> = (0..(w * h * 3 / 2) as u8).collect();
        let nv12 = filter::i420_to_nv12(&i420, w, h);
        assert_eq!(&nv12[8..], &[8, 10, 9, 11]);
        let mut back = vec![0u8; i420.len()];
        filter::nv12_to_i420(&nv12, w, h, &mut back);
        assert_eq!(back, i420);

        filter::set_active(true);
        let mut frame = i420.clone();
        filter::apply(w as u32, h as u32, &mut frame, false);
        assert_eq!(frame, i420, "no result yet: the frame is unchanged");
        let f = filter::next_frame(0, std::time::Duration::from_millis(10))
            .expect("a frame for the app");
        filter::put_processed(filter::Frame {
            data: vec![200; f.data.len()],
            ..f
        });
        filter::apply(w as u32, h as u32, &mut frame, false);
        assert!(frame.iter().all(|&v| v == 200));
        filter::set_active(false);
        assert!(filter::next_frame(0, std::time::Duration::from_millis(5)).is_none());
    }

    #[test]
    fn green_screen_keys_out_the_backdrop_colour() {
        let (w, h) = (8usize, 8usize);
        let green = rgb_to_yuv([0, 200, 0]);
        let red = rgb_to_yuv([200, 0, 0]);
        // Left half green backdrop, right half a red thing held up.
        let mut frame = vec![0u8; w * h * 3 / 2];
        for y in 0..h {
            for x in 0..w {
                frame[y * w + x] = if x < 4 { green[0] } else { red[0] } as u8;
            }
        }
        for y in 0..h / 2 {
            for x in 0..w / 2 {
                let c = if x < 2 { green } else { red };
                frame[w * h + y * 4 + x] = c[1] as u8;
                frame[w * h + 16 + y * 4 + x] = c[2] as u8;
            }
        }
        let back = vec![128u8; w * h * 3 / 2];
        let before = frame.clone();
        composite_keyed(&mut frame, &back, w, h, [green[1], green[2]]);
        assert_eq!(frame[0], 128, "the backdrop is replaced");
        assert_eq!(frame[7], before[7], "the red thing stays");
        let c = yuv_to_rgb(green[0], green[1], green[2]);
        assert!(c[1] > 180 && c[0] < 30, "{c:?}");
    }

    #[test]
    fn portrait_blur_is_lighter_than_standard() {
        let (w, h) = (64usize, 64usize);
        let data: Vec<u8> = (0..w * h * 3 / 2)
            .map(|i| if (i / 4) % 2 == 0 { 0 } else { 255 })
            .collect();
        let (mut a, mut b) = (Vec::new(), Vec::new());
        blur_i420(&data, w, h, 8, &mut a);
        blur_i420(&data, w, h, 4, &mut b);
        let dev = |v: &[u8]| {
            v[..w * h]
                .iter()
                .map(|&p| (p as i32 - 128).abs())
                .sum::<i32>()
        };
        assert!(dev(&b) >= dev(&a));
    }

    #[test]
    fn the_implicit_mask_is_teams_luma_squeeze() {
        // Teams' constants: lumaMin 59, threshold 23.
        assert_eq!(implicit::encode(16), 59);
        assert_eq!(implicit::encode(240), 255);
        assert_eq!(implicit::encode(0), 59, "below the video range is clamped");
        for y in [16u8, 60, 128, 200, 240] {
            assert!(
                (implicit::decode(implicit::encode(y)) as i32 - y as i32).abs() <= 1,
                "{y}"
            );
        }
        // A frame: the left half is the person, the right half background.
        let (w, h) = (16usize, 8usize);
        let mut frame = vec![100u8; w * h * 3 / 2];
        let mask: Vec<f32> = (0..MASK * MASK)
            .map(|i| if i % MASK < MASK / 2 { 1.0 } else { 0.0 })
            .collect();
        apply_implicit_mask(&mut frame, &mask, w, h);
        assert_eq!(frame[0], implicit::encode(100));
        assert_eq!(frame[w - 1], 0);
        assert_eq!(
            frame[w * h + w / 2 - 1],
            128,
            "the background's colour is neutral"
        );
        // Received: the person is opaque with its luma back, the rest clear
        // (and a pixel next to the background is eroded away).
        let (yp, uv) = frame.split_at(w * h);
        let (up, vp) = uv.split_at(w * h / 4);
        let mut rgba = vec![0u8; w * h * 4];
        implicit_mask_rgba(yp, up, vp, (w, w / 2, w / 2), w, h, &mut rgba);
        assert_eq!(rgba[3], 255);
        assert_eq!(rgba[(w - 1) * 4 + 3], 0);
        assert_eq!(rgba[(w / 2 - 1) * 4 + 3], 0, "eroded at the edge");
        let back = yuv_to_rgb(100.0, 100.0, 100.0);
        assert!((rgba[0] as i32 - back[0] as i32).abs() <= 2);
    }

    /// A noisy 4:2:0 picture (`w` x `h`, chroma rounded up) with row
    /// padding: its Y, U, V planes and strides.
    fn noisy_planes(w: usize, h: usize, pad: usize) -> ([Vec<u8>; 3], [usize; 3]) {
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        let mut seed = 0x2545_f491u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed >> 24) as u8
        };
        let strides = [w + pad, cw + pad, cw + pad];
        let y = (0..strides[0] * h).map(|_| next()).collect();
        let u = (0..strides[1] * ch).map(|_| next()).collect();
        let v = (0..strides[2] * ch).map(|_| next()).collect();
        ([y, u, v], strides)
    }

    /// The planar conversion (what calling::frames hands RGBA readers) is
    /// exactly the I420 one the previews used, and handles padded rows
    /// and odd sizes.
    #[test]
    fn planar_conversion_matches_i420_to_rgba() {
        let (w, h) = (34usize, 18usize);
        let ([y, u, v], _) = noisy_planes(w, h, 0);
        let mut i420 = y.clone();
        i420.extend_from_slice(&u);
        i420.extend_from_slice(&v);
        let want = i420_to_rgba(&i420, w, h);
        let got = yuv420_to_rgba([&y, &u, &v], [w, w / 2, w / 2], None, w, h);
        assert_eq!(got, want);
        // Padded rows and an odd size: each pixel from its own samples.
        let (w, h) = (7usize, 5usize);
        let (p, s) = noisy_planes(w, h, 3);
        let got = yuv420_to_rgba([&p[0], &p[1], &p[2]], s, None, w, h);
        assert_eq!(got.len(), w * h * 4);
        for (yy, xx) in [(0, 0), (4, 6), (3, 5), (2, 1)] {
            let o = (yy * w + xx) * 4;
            let rgb = yuv_to_rgb(
                p[0][yy * s[0] + xx] as f32,
                p[1][(yy / 2) * s[1] + xx / 2] as f32,
                p[2][(yy / 2) * s[2] + xx / 2] as f32,
            );
            assert_eq!(&got[o..o + 4], &[rgb[0], rgb[1], rgb[2], 255], "{xx},{yy}");
        }
        // Planes too short: nothing.
        assert!(yuv420_to_rgba([&p[0][..3], &p[1], &p[2]], s, None, w, h).is_empty());
    }

    /// A received presenter's camera as planes (restored luma + alpha)
    /// converts to exactly what implicit_mask_rgba gives.
    #[test]
    fn implicit_mask_planes_match_implicit_mask_rgba() {
        let (w, h) = (24usize, 12usize);
        let mut frame = vec![0u8; w * h * 3 / 2];
        for (i, v) in frame.iter_mut().enumerate() {
            *v = (i * 37 % 251) as u8;
        }
        // A person on the left (bright), background on the right (dark),
        // with a few dark specks inside the person.
        for y in 0..h {
            for x in 0..w {
                let p = &mut frame[y * w + x];
                *p = if x < w / 2 { 60 + *p % 190 } else { *p % 23 };
            }
        }
        frame[3 * w + 4] = 5;
        let (yp, uv) = frame.split_at(w * h);
        let (up, vp) = uv.split_at(w * h / 4);
        let mut want = vec![0u8; w * h * 4];
        implicit_mask_rgba(yp, up, vp, (w, w / 2, w / 2), w, h, &mut want);
        let (ys, a_s) = (w + 5, w + 3);
        let (mut y_out, mut a_out) = (vec![0u8; ys * h], vec![0u8; a_s * h]);
        implicit_mask_planes(yp, w, w, h, &mut y_out, ys, &mut a_out, a_s);
        let got = yuv420_to_rgba(
            [&y_out, up, vp],
            [ys, w / 2, w / 2],
            Some((&a_out, a_s)),
            w,
            h,
        );
        assert_eq!(got, want);
        assert!(got.chunks(4).any(|p| p[3] == 0) && got.chunks(4).any(|p| p[3] == 255));
    }

    /// Every picture has its own id, so the fitted background's cache
    /// never takes a new picture for the last one.
    #[test]
    fn pictures_have_their_own_ids() {
        let a = Picture::from_i420(2, 2, vec![0; 6]);
        let b = Picture::from_i420(2, 2, vec![0; 6]);
        assert_ne!(a.id(), b.id());
        let c = Picture::from_rgba(2, 2, &[0; 16]);
        assert!(c.id() > b.id());
    }

    /// A new picture (same size, maybe at the address of the last one)
    /// replaces the fitted background: an animated background doesn't
    /// freeze on its first frame.
    #[test]
    fn a_new_picture_refits_the_background() {
        let mut pr = Processor::new();
        let (w, h) = (8usize, 6usize);
        let dark = Picture::from_rgba(4, 4, &[0u8; 64]);
        pr.fit_background(&dark, w, h);
        let first = pr.fitted.as_ref().map(|f| (f.2, f.3.clone())).unwrap();
        // The same picture again: kept.
        pr.fit_background(&dark, w, h);
        assert_eq!(pr.fitted.as_ref().unwrap().2, first.0);
        drop(dark);
        let bright = Picture::from_rgba(4, 4, &[255u8; 64]);
        pr.fit_background(&bright, w, h);
        let second = pr.fitted.as_ref().map(|f| (f.2, f.3.clone())).unwrap();
        assert_ne!(first.0, second.0);
        assert_ne!(first.1, second.1);
    }

    /// Pictures too small, or with less data than their size, give a grey
    /// frame of the right size instead of a panic.
    #[test]
    fn fit_cover_handles_bad_pictures() {
        for p in [
            Picture::from_i420(0, 0, vec![]),
            Picture::from_i420(1, 1, vec![9]),
            Picture::from_i420(1, 8, vec![9; 8]),
            Picture::from_i420(8, 1, vec![9; 8]),
            Picture::from_i420(4, 4, vec![9; 10]),
            Picture::from_i420(u32::MAX, u32::MAX, vec![9; 6]),
        ] {
            let out = fit_cover(&p, 8, 6);
            assert_eq!(out.len(), 8 * 6 * 3 / 2);
            assert!(out.iter().all(|&v| v == 128));
        }
        // A good picture into a zero-sized or odd-sized frame.
        let ok = Picture::from_rgba(4, 4, &[255u8; 64]);
        assert!(fit_cover(&ok, 0, 0).is_empty());
        assert_eq!(fit_cover(&ok, 3, 3).len(), 3 * 3 * 3 / 2);
        // Smaller than the frame: scaled up.
        assert_eq!(fit_cover(&ok, 640, 360).len(), 640 * 360 * 3 / 2);
    }

    #[test]
    fn a_picture_covers_the_frame() {
        let rgba = vec![255u8; 4 * 4 * 4];
        let p = Picture::from_rgba(4, 4, &rgba);
        let out = fit_cover(&p, 8, 6);
        assert_eq!(out.len(), 8 * 6 * 3 / 2);
        assert!(out[..48].iter().all(|&v| v > 200));
    }
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod more_tests;

#[cfg(test)]
#[path = "cover_tests.rs"]
mod cover_tests;
