// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! More tests of the camera effects (TASK-0536), and what the other modules'
//! tests share: a lock for the process-wide state and tiny ONNX models.

use super::*;
use std::sync::MutexGuard;
use std::time::{Duration, Instant};

/// The effects' process-wide state (the chosen settings, Green Screen's
/// picking, the presenter mask, the avatar and video app exchanges) is
/// shared by every test in the crate: a test that changes it holds this.
pub(crate) fn globals() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Tiny ONNX models, written as protobuf by hand, standing in for the
/// models OST downloads at run time (they aren't in the repository, so CI
/// can't use them): they let the code around a model run.
pub(crate) mod onnx {
    /// ONNX element types.
    pub(crate) const FLOAT: i64 = 1;
    pub(crate) const INT32: i64 = 6;
    pub(crate) const INT64: i64 = 7;

    fn varint(out: &mut Vec<u8>, mut v: u64) {
        while v >= 0x80 {
            out.push((v as u8 & 0x7f) | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }

    fn int(out: &mut Vec<u8>, field: u64, v: i64) {
        varint(out, field << 3);
        varint(out, v as u64);
    }

    fn bytes(out: &mut Vec<u8>, field: u64, b: &[u8]) {
        varint(out, (field << 3) | 2);
        varint(out, b.len() as u64);
        out.extend_from_slice(b);
    }

    /// An integer attribute.
    pub(crate) fn attr_int(name: &str, v: i64) -> Vec<u8> {
        let mut a = Vec::new();
        bytes(&mut a, 1, name.as_bytes());
        int(&mut a, 3, v);
        int(&mut a, 20, 2);
        a
    }

    /// A list of integers attribute.
    pub(crate) fn attr_ints(name: &str, v: &[i64]) -> Vec<u8> {
        let mut a = Vec::new();
        bytes(&mut a, 1, name.as_bytes());
        for &i in v {
            int(&mut a, 8, i);
        }
        int(&mut a, 20, 7);
        a
    }

    pub(crate) fn node(op: &str, inputs: &[&str], outputs: &[&str], attrs: &[Vec<u8>]) -> Vec<u8> {
        let mut n = Vec::new();
        for i in inputs {
            bytes(&mut n, 1, i.as_bytes());
        }
        for o in outputs {
            bytes(&mut n, 2, o.as_bytes());
        }
        bytes(&mut n, 4, op.as_bytes());
        for a in attrs {
            bytes(&mut n, 5, a);
        }
        n
    }

    /// A constant tensor (`raw` holds its little-endian values).
    pub(crate) fn tensor(name: &str, elem: i64, dims: &[i64], raw: &[u8]) -> Vec<u8> {
        let mut t = Vec::new();
        for &d in dims {
            int(&mut t, 1, d);
        }
        int(&mut t, 2, elem);
        bytes(&mut t, 8, name.as_bytes());
        bytes(&mut t, 9, raw);
        t
    }

    pub(crate) fn i64s(v: &[i64]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    fn value(name: &str, elem: i64) -> Vec<u8> {
        let mut tensor_type = Vec::new();
        int(&mut tensor_type, 1, elem);
        let mut ty = Vec::new();
        bytes(&mut ty, 1, &tensor_type);
        let mut v = Vec::new();
        bytes(&mut v, 1, name.as_bytes());
        bytes(&mut v, 2, &ty);
        v
    }

    /// A model (opset 9) of `nodes` from input `x` to output `y`, with
    /// `initializers`; `pad` bytes of doc string make it that much larger.
    pub(crate) fn model(
        nodes: &[Vec<u8>],
        initializers: &[Vec<u8>],
        input: i64,
        output: i64,
        pad: usize,
    ) -> Vec<u8> {
        let mut g = Vec::new();
        for n in nodes {
            bytes(&mut g, 1, n);
        }
        bytes(&mut g, 2, b"tiny");
        for t in initializers {
            bytes(&mut g, 5, t);
        }
        bytes(&mut g, 11, &value("x", input));
        bytes(&mut g, 12, &value("y", output));
        let mut opset = Vec::new();
        bytes(&mut opset, 1, b"");
        int(&mut opset, 2, 9);
        let mut m = Vec::new();
        int(&mut m, 1, 7);
        bytes(&mut m, 2, b"ost-vfx tests");
        if pad > 0 {
            bytes(&mut m, 6, &vec![b'#'; pad]);
        }
        bytes(&mut m, 7, &g);
        bytes(&mut m, 8, &opset);
        m
    }
}

/// A `w` x `h` I420 frame of one colour (Y, U, V).
fn flat(w: usize, h: usize, y: u8, u: u8, v: u8) -> Vec<u8> {
    let (ys, cs) = (w * h, (w / 2) * (h / 2));
    let mut f = vec![y; ys + 2 * cs];
    f[ys..ys + cs].fill(u);
    f[ys + cs..].fill(v);
    f
}

/// A frame with a different value at every point (all three planes).
fn ramp(w: usize, h: usize) -> Vec<u8> {
    (0..w * h * 3 / 2)
        .map(|i| (40 + (i * 37) % 170) as u8)
        .collect()
}

/// Settings back to none (and the switches off) when a test ends, also
/// when it fails.
struct Reset;

impl Drop for Reset {
    fn drop(&mut self) {
        set(Settings::default());
        set_picking(false);
        set_presenter_mask(false);
        filter::set_active(false);
    }
}

/// A mask as the worker gives it: from a frame taken now, in no time.
fn fresh(mask: Vec<f32>) -> (std::time::Instant, std::time::Duration, Vec<f32>) {
    (std::time::Instant::now(), std::time::Duration::ZERO, mask)
}

/// A processor whose segmentation "worker" is a channel the test holds
/// (no model thread), with `mask` as the newest mask.
fn with_mask(mask: Vec<f32>) -> (Processor, Arc<Inbox>) {
    let mut p = Processor::new();
    let rx = Arc::new(Inbox::default());
    p.to_worker = Some(rx.clone());
    p.wait = Duration::ZERO;
    *p.newest.lock().unwrap() = Some(fresh(mask));
    (p, rx)
}

fn all(v: f32) -> Vec<f32> {
    vec![v; MASK * MASK]
}

#[test]
fn colours_convert_both_ways_in_bt601_limited_range() {
    assert_eq!(yuv_to_rgb(16.0, 128.0, 128.0), [0, 0, 0]);
    assert_eq!(yuv_to_rgb(235.0, 128.0, 128.0), [254, 254, 254]);
    let white = rgb_to_yuv([255, 255, 255]);
    assert!((white[0] - 235.0).abs() < 0.5 && (white[1] - 128.0).abs() < 0.5);
    let red = rgb_to_yuv([255, 0, 0]);
    assert!((red[0] - 81.5).abs() < 0.5, "{red:?}");
    assert!(red[2] > 239.0 && red[1] < 91.0, "{red:?}");
    for c in [
        [255, 0, 0],
        [0, 255, 0],
        [0, 0, 255],
        [30, 120, 200],
        [128, 128, 128],
    ] {
        let [y, u, v] = rgb_to_yuv(c);
        let back = yuv_to_rgb(y, u, v);
        assert!(
            back.iter().zip(c).all(|(b, c)| b.abs_diff(c) <= 2),
            "{c:?} -> {back:?}"
        );
    }
    // Out of range is clamped, not wrapped.
    assert_eq!(yuv_to_rgb(255.0, 255.0, 255.0)[0], 255);
    assert_eq!(yuv_to_rgb(0.0, 0.0, 0.0)[0], 0);
}

#[test]
fn i420_to_rgba_decodes_each_point_with_its_blocks_colour() {
    // 4 x 2: two chroma blocks, the left grey, the right red.
    let red = rgb_to_yuv([200, 0, 0]);
    let mut f = flat(4, 2, 126, 128, 128);
    f[2] = red[0] as u8;
    f[3] = red[0] as u8;
    f[6] = red[0] as u8;
    f[7] = red[0] as u8;
    f[9] = red[1] as u8;
    f[11] = red[2] as u8;
    let rgba = i420_to_rgba(&f, 4, 2);
    assert_eq!(rgba.len(), 4 * 2 * 4);
    let px = |x: usize, y: usize| &rgba[(y * 4 + x) * 4..][..4];
    assert_eq!(px(0, 0), &[128, 128, 128, 255]);
    assert_eq!(px(1, 1), &[128, 128, 128, 255]);
    let r = px(3, 1);
    assert!(r[0] > 190 && r[1] < 10 && r[2] < 10 && r[3] == 255, "{r:?}");
    // Odd sizes take the last block's colour at the edge.
    let mut odd = flat(3, 3, 235, 128, 128);
    odd.extend_from_slice(&[128, 128]);
    let rgba = i420_to_rgba(&odd, 3, 3);
    assert_eq!(rgba.len(), 9 * 4);
    assert!(rgba.chunks_exact(4).all(|p| p == [254, 254, 254, 255]));
    // Too small or too short: opaque white, the right size.
    assert_eq!(i420_to_rgba(&[16; 3], 1, 2), vec![255; 8]);
    assert_eq!(i420_to_rgba(&[16; 5], 2, 2), vec![255; 16]);
}

#[test]
fn pictures_from_rgba_are_even_sized_i420() {
    // 5 x 3 RGBA: white, with a blue point at (0, 0) and a red one at
    // (2, 1) (the second row starts 5 points along).
    let mut rgba = vec![255u8; 5 * 3 * 4];
    rgba[..4].copy_from_slice(&[0, 0, 255, 255]);
    rgba[7 * 4..8 * 4].copy_from_slice(&[255, 0, 0, 255]);
    let p = Picture::from_rgba(5, 3, &rgba);
    assert_eq!((p.width, p.height), (4, 2));
    assert_eq!(p.data.len(), 4 * 2 * 3 / 2);
    assert_eq!((p.data[0], p.data[1]), (40, 235), "blue, white");
    assert_eq!(p.data[6], 81, "red's luma");
    // The chroma comes from each block's top left point: blue, then white.
    assert_eq!((p.data[8], p.data[10]), (239, 109));
    assert!((127..=128).contains(&p.data[9]) && (127..=128).contains(&p.data[11]));
    let q = Picture::from_i420(2, 2, vec![1, 2, 3, 4, 5, 6]);
    assert_eq!((q.width, q.height, q.data.len()), (2, 2, 6));
}

#[test]
fn an_animated_background_hands_out_its_newest_frame() {
    let a = Animated::new();
    assert!(!a.in_use(), "nobody asked yet");
    assert!(a.frame().is_none());
    assert!(a.in_use(), "asking marks it in use");
    let p = Picture::from_i420(2, 2, vec![7; 6]);
    let id = p.id();
    a.set_frame(p);
    assert_eq!(a.frame().map(|p| p.id()), Some(id));
    a.set_frame(Picture::from_i420(2, 2, vec![8; 6]));
    assert_ne!(a.frame().map(|p| p.id()), Some(id));
    // Not asked for two seconds: resting.
    a.wanted
        .store(now_ms() - 2500, std::sync::atomic::Ordering::Relaxed);
    assert!(!a.in_use());
}

#[test]
fn settings_and_switches_are_shared() {
    let _g = globals();
    let _r = Reset;
    set(Settings {
        brightness: true,
        background: Background::Blur(Blur::Portrait),
        green_screen: Some(GreenScreen {
            color: Some([1, 2, 3]),
        }),
        ..Settings::default()
    });
    let s = current();
    assert!(s.brightness && !s.soft_focus && !s.denoise);
    assert!(matches!(s.background, Background::Blur(Blur::Portrait)));
    assert_eq!(s.green_screen.unwrap().color, Some([1, 2, 3]));
    set_presenter_mask(true);
    assert!(presenter_mask());
    set_presenter_mask(false);
    assert!(!presenter_mask());
    assert_eq!(Blur::default(), Blur::Standard);
    assert!(matches!(Background::default(), Background::None));
}

#[test]
fn the_implicit_mask_refuses_short_frames_and_masks() {
    let mut f = vec![100u8; 8 * 4 * 3 / 2];
    let before = f.clone();
    apply_implicit_mask(&mut f[..40], &all(1.0), 8, 4);
    apply_implicit_mask(&mut f, &[1.0; 10], 8, 4);
    assert_eq!(f, before);
    // An output too small for the picture is left alone.
    let mut out = vec![7u8; 10];
    implicit_mask_rgba(&f[..32], &f[32..40], &f[40..], (8, 4, 4), 8, 4, &mut out);
    assert_eq!(out, vec![7; 10]);
    // A chroma block that is only partly background keeps its colour.
    let mut f = flat(4, 2, 100, 90, 160);
    let mask: Vec<f32> = (0..MASK * MASK)
        .map(|i| if i % MASK < MASK / 4 { 1.0 } else { 0.0 })
        .collect();
    apply_implicit_mask(&mut f, &mask, 4, 2);
    assert_eq!(&f[..4], &[implicit::encode(100), 0, 0, 0]);
    assert_eq!((f[8], f[10]), (90, 160), "the left block keeps its colour");
    assert_eq!((f[9], f[11]), (128, 128), "the right block is background");
}

#[test]
fn the_backdrop_colour_is_the_average_where_no_one_is() {
    let blue = rgb_to_yuv([20, 60, 200]);
    let f = flat(40, 40, blue[0] as u8, blue[1] as u8, blue[2] as u8);
    let c = backdrop_colour(&f, &all(0.0), 40, 40).expect("a backdrop");
    let want = yuv_to_rgb(blue[0].trunc(), blue[1].trunc(), blue[2].trunc());
    assert_eq!(c, want);
    // Everyone (the mask sure of a person everywhere): none found.
    assert_eq!(backdrop_colour(&f, &all(1.0), 40, 40), None);
    // Too few points to tell.
    assert_eq!(
        backdrop_colour(&flat(16, 16, 90, 128, 128), &all(0.0), 16, 16),
        None
    );
}

#[test]
fn keying_takes_the_backdrop_and_keeps_other_colours() {
    let (w, h) = (8, 8);
    let back = flat(w, h, 30, 100, 150);
    let green = rgb_to_yuv([0, 200, 0]);
    // A frame that is all backdrop becomes all background.
    let mut f = flat(w, h, green[0] as u8, green[1] as u8, green[2] as u8);
    composite_keyed(&mut f, &back, w, h, [green[1], green[2]]);
    assert_eq!(f, back);
    // A colour far from the key stays as it is.
    let red = rgb_to_yuv([200, 0, 0]);
    let mut f = flat(w, h, red[0] as u8, red[1] as u8, red[2] as u8);
    let before = f.clone();
    composite_keyed(&mut f, &back, w, h, [green[1], green[2]]);
    assert_eq!(f, before);
    // In the soft band between (a chroma distance of 19: halfway), half
    // of each.
    let mut f = flat(w, h, 200, 128 + 19, 128);
    composite_keyed(&mut f, &back, w, h, [128.0, 128.0]);
    assert_eq!(f[0], ((200.0 + 30.0) * 0.5) as u8);
}

#[test]
fn a_blur_of_a_flat_picture_is_the_same_picture() {
    for (w, h) in [(64, 48), (30, 18), (2, 2), (6, 4)] {
        let f = flat(w, h, 77, 99, 160);
        for k in [8, 4, 1] {
            let mut out = Vec::new();
            blur_i420(&f, w, h, k, &mut out);
            assert_eq!(out.len(), f.len());
            // Within rounding (the stretch back is in floating point).
            assert!(
                out.iter().zip(&f).all(|(a, b)| a.abs_diff(*b) <= 1),
                "{w}x{h} by {k}: {out:?}"
            );
        }
    }
    // A factor of 0 is taken as 1.
    let r = ramp(16, 8);
    let (mut a, mut b) = (Vec::new(), Vec::new());
    blur_i420(&r, 16, 8, 0, &mut a);
    blur_i420(&r, 16, 8, 1, &mut b);
    assert_eq!(a, b);
    // A sharp edge is spread out: the middle is between both sides.
    let (w, h) = (64, 16);
    let mut edge = flat(w, h, 0, 128, 128);
    for y in 0..h {
        for x in w / 2..w {
            edge[y * w + x] = 200;
        }
    }
    let mut out = Vec::new();
    blur_i420(&edge, w, h, 8, &mut out);
    let mid = out[8 * w + w / 2];
    assert!(mid > 40 && mid < 160, "{mid}");
    assert!(out[8 * w] < 40 && out[8 * w + w - 1] > 160);
}

#[test]
fn a_picture_is_cropped_to_cover_the_frame() {
    // 8 x 2 with its luma counting along, into a 2 x 2 frame: the middle.
    let mut data: Vec<u8> = (0..16).map(|i| (i % 8) as u8 * 10).collect();
    data.extend_from_slice(&[1, 2, 3, 4, 11, 12, 13, 14]);
    let p = Picture::from_i420(8, 2, data);
    let out = fit_cover(&p, 2, 2);
    assert_eq!(&out[..4], &[30, 40, 30, 40]);
    // Chroma from the matching block.
    assert_eq!(&out[4..], &[2, 12]);
    // A tall frame from a wide picture: scaled up to its height.
    let out = fit_cover(&p, 2, 4);
    assert_eq!(out.len(), 12);
    assert!(out[..8].iter().all(|&v| v == 30 || v == 40), "{out:?}");
}

#[test]
fn soft_focus_leaves_the_background_alone() {
    let (w, h) = (16, 16);
    let mut y: Vec<u8> = (0..w * h).map(|i| (120 + (i % 3) * 6) as u8).collect();
    let before = y.clone();
    soften(&mut y, &all(0.0), w, h, &mut Vec::new(), &mut Vec::new());
    assert_eq!(y, before);
}

#[test]
fn brightness_lifts_only_dim_pictures() {
    brighten(&mut []);
    // Black stays black and white stays white; the darkest picture gets
    // the strongest lift (the gamma's limit).
    let mut dark: Vec<u8> = vec![0; 63];
    dark.push(255);
    dark.push(20);
    brighten(&mut dark);
    assert_eq!((dark[0], dark[63]), (0, 255));
    let want = (255.0 * (20.0f32 / 255.0).powf(0.45)).round() as u8;
    assert_eq!(dark[64], want);
    // Just under the threshold: lifted a little; at it: kept.
    let mut under = vec![109u8; 70];
    brighten(&mut under);
    assert!(under[0] > 109 && under[0] < 125, "{}", under[0]);
    let mut at = vec![110u8; 70];
    brighten(&mut at);
    assert_eq!(at[0], 110);
}

#[test]
fn denoising_weights_follow_the_threshold() {
    let w = weights(10.0);
    assert_eq!(w[0], DENOISE_KEEP);
    assert_eq!(w[5], DENOISE_KEEP, "under the knee: grain");
    assert!(w[7] > DENOISE_KEEP && w[7] < 256, "{}", w[7]);
    assert!(w[8] > w[7] && w[9] > w[8]);
    assert_eq!(w[10], 256, "at the threshold: taken as it is");
    assert_eq!(w[255], 256);
    // A threshold under one is one.
    assert_eq!(weights(0.0), weights(1.0));
    // Blending: the new value's share of the change, rounded; both kept.
    let (mut cur, mut prev) = ([100u8, 110, 255], [90u8, 90, 0]);
    blend(&mut cur, &mut prev, &w);
    let step = |a: i32, b: i32| {
        (a + (((b - a) * w[(b - a).unsigned_abs() as usize] as i32 + 128) >> 8)) as u8
    };
    assert_eq!(cur, [step(90, 100), step(90, 110), 255]);
    assert_eq!(prev, cur);
}

#[test]
fn the_denoiser_starts_over_on_a_new_size_or_a_reset() {
    let (w, h) = (5usize, 3usize);
    let len = w * h + 2 * (3 * 2);
    let mut d = Denoiser::default();
    // Too short, or empty: left alone and nothing kept.
    let mut short = vec![50u8; len - 1];
    d.apply(w, h, &mut short);
    assert!(d.prev.is_empty());
    d.apply(0, h, &mut short);
    assert!(d.prev.is_empty());
    // Odd sizes round their chroma up.
    let mut a = vec![100u8; len];
    d.apply(w, h, &mut a);
    assert_eq!(d.prev.len(), len);
    assert_eq!(d.size, (w, h));
    let mut b = vec![103u8; len];
    d.apply(w, h, &mut b);
    assert!(
        b.iter().all(|&v| v == 100),
        "grain: the frame before is kept {b:?}"
    );
    // The lower quartile of the changes (all 3: read as 2.75, a quarter
    // into the step) times nine, plus one: the first threshold.
    assert_eq!(d.threshold, 2.75 * DENOISE_GRAIN + 1.0);
    // Another size: taken as it is.
    let mut c = vec![103u8; 4 * 2 * 3 / 2];
    d.apply(4, 2, &mut c);
    assert!(c.iter().all(|&v| v == 103));
    assert_eq!((d.size, d.threshold), ((4, 2), 0.0));
    d.reset();
    assert!(d.prev.is_empty() && d.size == (0, 0));
}

#[test]
fn grain_on_a_still_picture_is_calmed_as_strongly_as_by_the_median() {
    // A still grey picture with camera grain of about 3 steps (a sum of
    // uniforms, near normal): the median of the changes is about 3, so the
    // threshold is about 13, as four times the median gave.
    let (w, h) = (64usize, 48usize);
    let len = w * h + 2 * (32 * 24);
    let mut seed = 0x1234_5678u32;
    let mut grainy = || -> Vec<u8> {
        (0..len)
            .map(|_| {
                let mut sum = 0.0f32;
                for _ in 0..12 {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    sum += (seed >> 8) as f32 / (1u32 << 24) as f32;
                }
                (100.0 + (sum - 6.0) * 3.0).round() as u8
            })
            .collect()
    };
    let mut d = Denoiser::default();
    d.apply(w, h, &mut grainy());
    d.apply(w, h, &mut grainy());
    assert!(
        (11.0..=15.0).contains(&d.threshold),
        "threshold {}",
        d.threshold
    );
}

#[test]
fn moving_leaves_no_ghost() {
    // You move across most of the picture (a change of 30, low contrast
    // over a dark backdrop); the rest has a little grain (2).
    let (w, h) = (20usize, 10usize);
    let len = w * h + 2 * (10 * 5);
    let mut d = Denoiser::default();
    let mut first = vec![100u8; len];
    d.apply(w, h, &mut first);
    let mut next: Vec<u8> = (0..len)
        .map(|i| if i < w * h && i % w < 12 { 130 } else { 102 })
        .collect();
    d.apply(w, h, &mut next);
    assert!(d.threshold <= DENOISE_MAX);
    for y in 0..h {
        for x in 0..12 {
            assert_eq!(next[y * w + x], 130, "the moved part as it is ({x},{y})");
        }
    }
    // The grain is still calmed.
    assert_eq!(next[w - 1], 100);
}

#[test]
fn the_models_input_is_the_frame_shrunk() {
    // 384 x 192, white on the left half, black on the right.
    let (w, h) = (384usize, 192usize);
    let mut f = flat(w, h, 16, 128, 128);
    for y in 0..h {
        for x in 0..w / 2 {
            f[y * w + x] = 235;
        }
    }
    let rgb = model_input(&f, w as u32, h as u32);
    assert_eq!(rgb.len(), MODEL_W * MODEL_H * 3);
    assert_eq!(&rgb[..3], &[254, 254, 254]);
    let last = (MODEL_W * MODEL_H - 1) * 3;
    assert_eq!(&rgb[last..last + 3], &[0, 0, 0]);
    assert_eq!(&rgb[(MODEL_W / 2 - 1) * 3..][..3], &[254, 254, 254]);
    assert_eq!(&rgb[(MODEL_W / 2 + 1) * 3..][..3], &[0, 0, 0]);
    // A frame smaller than the model's picture: each point repeated.
    let small = model_input(&flat(4, 4, 81, 90, 240), 4, 4);
    let red = yuv_to_rgb(81.0, 90.0, 240.0);
    assert!(small.chunks_exact(3).all(|p| p == red));
}

#[test]
fn the_segmentation_model_runs() {
    let seg = Segmenter::new().expect("the model in the repository loads");
    let grey = vec![128u8; MODEL_W * MODEL_H * 3];
    let mask = seg.segment(&grey).unwrap();
    assert_eq!(mask.len(), MASK * MASK);
    assert!(mask.iter().all(|v| (0.0..=1.0).contains(v)));
    assert_eq!(seg.segment(&grey).unwrap(), mask, "deterministic");
    // The desktop client's square picture has its own method; other sizes
    // aren't taken.
    let square = seg.segment_square(&vec![128u8; MASK * MASK * 3]).unwrap();
    assert_eq!(square.len(), MASK * MASK);
    assert!(seg.segment(&[0u8; 30]).is_err());
    assert!(
        seg.segment_square(&grey).is_ok(),
        "same byte count as MASK x MASK"
    );
}

/// A camera frame's model input reaches the model as it is. (A MASK x
/// MASK picture has as many bytes, 192 x 192 x 3 = 256 x 144 x 3; taking
/// every frame for one scrambled it, and the person was found only in
/// patches or not at all.) An identity model hands the input back: its
/// first channel (red, 0-1) is the "mask".
#[test]
fn a_camera_frame_reaches_the_model_unchanged() {
    let identity = onnx::model(
        &[onnx::node("Identity", &["x"], &["y"], &[])],
        &[],
        onnx::FLOAT,
        onnx::FLOAT,
        0,
    );
    let seg = Segmenter::from_onnx(&identity).unwrap();
    let rgb: Vec<u8> = (0..MODEL_H)
        .flat_map(|y| (0..MODEL_W).flat_map(move |x| [(x ^ y) as u8, y as u8, x as u8]))
        .collect();
    let red: Vec<f32> = rgb.iter().step_by(3).map(|&r| r as f32 / 255.0).collect();
    // (Feathered, as every mask the Segmenter gives.)
    assert_eq!(seg.segment(&rgb).unwrap(), feathered(to_mask(&red)));
    // The square picture is resampled first: a different mask.
    assert_ne!(seg.segment_square(&rgb).unwrap(), feathered(to_mask(&red)));
}

#[test]
fn effects_wait_for_the_avatar_small_frames_and_picking() {
    let _g = globals();
    let _r = Reset;
    set(Settings {
        brightness: true,
        ..Settings::default()
    });
    let mut p = Processor::new();
    // An avatar's frames are its own picture.
    let mut a = Processor::new().avatar_frames(true);
    let mut f = flat(8, 8, 40, 128, 128);
    a.process(8, 8, &mut f);
    assert_eq!(f, flat(8, 8, 40, 128, 128));
    // A camera's frames still sending while the avatar is on get the
    // effects (TASK-1084).
    avatar::set_active(true);
    let mut f = flat(8, 8, 40, 128, 128);
    p.process(8, 8, &mut f);
    avatar::set_active(false);
    assert_ne!(f, flat(8, 8, 40, 128, 128));
    let mut f = flat(8, 8, 40, 128, 128);
    // A frame too short, or too small, for its size.
    let mut short = vec![40u8; 50];
    p.process(8, 8, &mut short);
    assert_eq!(short, vec![40; 50]);
    let mut tiny = vec![40u8; 3];
    p.process(1, 2, &mut tiny);
    assert_eq!(tiny, vec![40; 3]);
    // Picking Green Screen's colour: the real picture.
    set_picking(true);
    p.process(8, 8, &mut f);
    assert_eq!(f[0], 40);
    set_picking(false);
    // Otherwise brightness lifts it, the colour untouched, and nothing
    // needed the segmentation (no worker started).
    p.process(8, 8, &mut f);
    assert!(f[0] > 80, "{}", f[0]);
    assert_eq!(&f[64..], &[128; 32]);
    assert!(p.to_worker.is_none() && !p.have_mask);
}

#[test]
fn denoising_is_the_cameras_own_filter() {
    let _g = globals();
    let _r = Reset;
    set(Settings {
        denoise: true,
        ..Settings::default()
    });
    let mut p = Processor::new();
    let mut a = flat(16, 16, 100, 128, 128);
    p.process(16, 16, &mut a);
    let mut b = flat(16, 16, 102, 128, 128);
    p.process(16, 16, &mut b);
    assert_eq!(b[0], 100, "grain evened out");
    // While picking the colour too.
    set_picking(true);
    let mut c = flat(16, 16, 102, 128, 128);
    p.process(16, 16, &mut c);
    assert_eq!(c[0], 100);
    // Off: forgotten.
    set(Settings::default());
    let mut d = flat(16, 16, 102, 128, 128);
    p.process(16, 16, &mut d);
    assert_eq!(d[0], 102);
    assert!(p.denoiser.prev.is_empty());
}

#[test]
fn blur_backgrounds_go_behind_you() {
    let _g = globals();
    let _r = Reset;
    let (w, h) = (32usize, 24usize);
    let frame = ramp(w, h);
    for (kind, factor) in [(Blur::Standard, 8), (Blur::Portrait, 4)] {
        set(Settings {
            background: Background::Blur(kind),
            ..Settings::default()
        });
        // Nobody: all background.
        let (mut p, rx) = with_mask(all(0.0));
        let mut f = frame.clone();
        p.process(w as u32, h as u32, &mut f);
        let mut want = Vec::new();
        blur_i420(&frame, w, h, factor, &mut want);
        assert_eq!(f, want, "{kind:?}");
        // The model was handed the frame.
        assert_eq!(
            rx.take().unwrap().1,
            model_input(&frame, w as u32, h as u32)
        );
        // Everyone: the camera as it is.
        let (mut p, _rx) = with_mask(all(1.0));
        let mut f = frame.clone();
        p.process(w as u32, h as u32, &mut f);
        assert_eq!(f, frame);
    }
}

#[test]
fn frames_wait_only_while_the_model_keeps_up() {
    let _g = globals();
    let _r = Reset;
    set(Settings {
        background: Background::Blur(Blur::Standard),
        ..Settings::default()
    });
    let (w, h) = (32usize, 18usize);
    let wait = Duration::from_millis(20);
    // A model that has loaded but doesn't answer in time (a slow machine;
    // its last mask took 30 ms).
    let (mut p, _rx) = with_mask(all(1.0));
    *p.newest.lock().unwrap() = Some((
        std::time::Instant::now(),
        Duration::from_millis(30),
        all(1.0),
    ));
    p.wait = wait;
    p.model_up.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut f = flat(w, h, 100, 128, 128);
    p.process(w as u32, h as u32, &mut f);
    assert!(p.stats().wait >= wait);
    // The frames after don't wait: no stall on the camera's thread.
    for _ in 0..5 {
        p.process(w as u32, h as u32, &mut f);
        assert!(p.stats().wait < wait);
    }
    // A mask that took longer than the wait changes nothing...
    let slow = |p: &mut Processor, took: u64| {
        *p.newest.lock().unwrap() = Some((
            std::time::Instant::now(),
            Duration::from_millis(took),
            all(1.0),
        ));
    };
    slow(&mut p, 30);
    p.process(w as u32, h as u32, &mut f);
    p.process(w as u32, h as u32, &mut f);
    assert!(p.stats().wait < wait);
    // ...one that comes back fast makes the next frame wait again.
    slow(&mut p, 2);
    p.process(w as u32, h as u32, &mut f);
    p.process(w as u32, h as u32, &mut f);
    assert!(p.stats().wait >= wait, "{:?}", p.model_time);
}

#[test]
fn a_masks_edge_is_feathered_by_a_point() {
    // A vertical cut: person on the left half.
    let mut m: Vec<f32> = (0..MASK * MASK)
        .map(|i| if i % MASK < MASK / 2 { 1.0 } else { 0.0 })
        .collect();
    feather(&mut m, &mut Vec::new());
    let row = &m[MASK * 7..][..MASK];
    let c = MASK / 2;
    assert_eq!(row[c - 2], 1.0);
    assert_eq!((row[c - 1], row[c]), (0.75, 0.25));
    assert_eq!(row[c + 1], 0.0);
    // Flat masks, and the grid's edges, stay as they are.
    let mut one = all(1.0);
    feather(&mut one, &mut Vec::new());
    assert_eq!(one, all(1.0));
}

/// The clip backdrop's square picture reaches the model resampled
/// bilinearly: a flat picture stays flat, and a hard edge gets a step in
/// between instead of a stretched column (nearest doubled every third).
#[test]
fn a_square_picture_reaches_the_model_bilinear() {
    let flat = vec![77u8; MASK * MASK * 3];
    assert!(square_to_model(&flat).iter().all(|&v| v == 77));
    // Left half black, right half white.
    let edge: Vec<u8> = (0..MASK * MASK * 3)
        .map(|i| if (i / 3) % MASK < MASK / 2 { 0 } else { 255 })
        .collect();
    let out = square_to_model(&edge);
    let row: Vec<u8> = (0..MODEL_W).map(|x| out[(10 * MODEL_W + x) * 3]).collect();
    assert_eq!((row[0], row[MODEL_W - 1]), (0, 255));
    assert!(row.windows(2).all(|w| w[0] <= w[1]), "{row:?}");
    assert!(row.iter().any(|&v| v > 0 && v < 255), "no step at the edge");
    // A ramp across the square keeps rising (nearest would repeat every
    // third column).
    let ramp: Vec<u8> = (0..MASK * MASK * 3)
        .map(|i| ((i / 3) % MASK) as u8)
        .collect();
    let out = square_to_model(&ramp);
    let row: Vec<u8> = (0..MODEL_W).map(|x| out[(10 * MODEL_W + x) * 3]).collect();
    let flat_runs = row
        .windows(3)
        .filter(|w| w[0] == w[1] && w[1] == w[2])
        .count();
    assert_eq!(flat_runs, 0, "{row:?}");
}

#[test]
fn a_blurs_preparation_counts_in_the_effects_time() {
    let _g = globals();
    let _r = Reset;
    set(Settings {
        background: Background::Blur(Blur::Standard),
        ..Settings::default()
    });
    let (w, h) = (64u32, 48u32);
    // No mask yet: nothing is drawn, but the blur was made, and its time
    // is the effects' (it was left out of every phase).
    let (mut p, _rx) = with_mask(all(0.0));
    p.newest.lock().unwrap().take();
    let mut f = ramp(64, 48);
    p.process(w, h, &mut f);
    assert!(!p.have_mask);
    assert!(p.stats().effects > Duration::ZERO);
    // No background: no blur, no effects.
    set(Settings::default());
    p.process(w, h, &mut f);
    assert_eq!(p.stats().effects, Duration::ZERO);
}

#[test]
fn masks_are_eased_and_kept_until_a_new_one() {
    let _g = globals();
    let _r = Reset;
    set(Settings {
        background: Background::Blur(Blur::Standard),
        ..Settings::default()
    });
    let (w, h) = (16u32, 16u32);
    // No mask yet: the frame waits for one, covered whole (TASK-1084).
    let (mut p, rx) = with_mask(all(0.0));
    p.newest.lock().unwrap().take();
    let mut f = ramp(16, 16);
    p.process(w, h, &mut f);
    assert_ne!(f, ramp(16, 16));
    assert!(p.room_hidden());
    assert!(!p.have_mask);
    let mut f = ramp(16, 16);
    // The first mask is taken as it is, the next blended 60 %.
    *p.newest.lock().unwrap() = Some(fresh(all(1.0)));
    p.process(w, h, &mut f);
    assert!(p.have_mask && p.mask[0] == 1.0);
    *p.newest.lock().unwrap() = Some(fresh(all(0.0)));
    p.process(w, h, &mut f);
    assert!((p.mask[0] - 0.4).abs() < 1e-6);
    // The model is busy: frames go on without waiting.
    p.process(w, h, &mut f);
    assert!((p.mask[0] - 0.4).abs() < 1e-6);
    drop(rx);
    // Effects off: the mask is forgotten.
    set(Settings::default());
    p.process(w, h, &mut f);
    assert!(!p.have_mask);
}

#[test]
fn pictures_go_behind_you_fitted_once() {
    let _g = globals();
    let _r = Reset;
    let (w, h) = (16usize, 8usize);
    let pic = Arc::new(Picture::from_rgba(8, 8, &[0, 0, 255, 255].repeat(64)));
    set(Settings {
        background: Background::Picture(pic.clone()),
        ..Settings::default()
    });
    let (mut p, _rx) = with_mask(all(0.0));
    let mut f = ramp(w, h);
    p.process(w as u32, h as u32, &mut f);
    assert_eq!(f, fit_cover(&pic, w, h));
    let fitted = p.fitted.as_ref().map(|f| (f.0, f.1, f.2)).unwrap();
    assert_eq!(fitted, (w, h, pic.id()));
    // An animated background with no frame yet: the frame covered whole
    // (TASK-1084).
    let anim = Animated::new();
    set(Settings {
        background: Background::Animated(anim.clone()),
        ..Settings::default()
    });
    let mut f = ramp(w, h);
    p.process(w as u32, h as u32, &mut f);
    assert_ne!(f, ramp(w, h));
    assert!(p.room_hidden());
    assert!(anim.in_use());
    // Its frame once the player has one.
    anim.set_frame(Picture::from_i420(2, 2, vec![60, 60, 60, 60, 90, 200]));
    p.process(w as u32, h as u32, &mut f);
    assert_eq!(f, flat(w, h, 60, 90, 200));
}

#[test]
fn green_screen_keys_a_chosen_or_found_colour() {
    let _g = globals();
    let _r = Reset;
    let (w, h) = (40usize, 40usize);
    let green = rgb_to_yuv([0, 200, 0]);
    let wall = flat(w, h, green[0] as u8, green[1] as u8, green[2] as u8);
    let pic = Arc::new(Picture::from_i420(2, 2, vec![50, 50, 50, 50, 128, 128]));
    // A chosen colour: keyed by colour alone (the mask says everyone).
    set(Settings {
        background: Background::Picture(pic.clone()),
        green_screen: Some(GreenScreen {
            color: Some([0, 200, 0]),
        }),
        ..Settings::default()
    });
    let (mut p, _rx) = with_mask(all(1.0));
    let mut f = wall.clone();
    p.process(w as u32, h as u32, &mut f);
    assert_eq!(f, flat(w, h, 50, 128, 128));
    // Detecting it: the backdrop's colour is found where the mask says
    // nobody is, and the mask cuts you out.
    set(Settings {
        background: Background::Picture(pic),
        green_screen: Some(GreenScreen { color: None }),
        ..Settings::default()
    });
    let (mut p, _rx) = with_mask(all(0.0));
    let mut f = wall.clone();
    p.process(w as u32, h as u32, &mut f);
    assert_eq!(f, flat(w, h, 50, 128, 128));
    let found = detected_backdrop().expect("a backdrop colour");
    let want = yuv_to_rgb(green[0].trunc(), green[1].trunc(), green[2].trunc());
    assert_eq!(found, want);
}

#[test]
fn soft_focus_and_the_presenter_mask_need_no_background() {
    let _g = globals();
    let _r = Reset;
    let (w, h) = (16usize, 16usize);
    let skin: Vec<u8> = (0..w * h * 3 / 2)
        .map(|i| {
            if i < w * h {
                (120 + (i % 3) * 6) as u8
            } else {
                128
            }
        })
        .collect();
    set(Settings {
        soft_focus: true,
        ..Settings::default()
    });
    let (mut p, _rx) = with_mask(all(1.0));
    let mut f = skin.clone();
    p.process(w as u32, h as u32, &mut f);
    let mut want = skin.clone();
    soften(
        &mut want[..w * h],
        &all(1.0),
        w,
        h,
        &mut Vec::new(),
        &mut Vec::new(),
    );
    assert_eq!(f, want);
    assert_ne!(f, skin);
    // The Weatherperson effect alone: the mask, no background; then the
    // background cut out into the luma.
    set(Settings::default());
    set_presenter_mask(true);
    let half: Vec<f32> = (0..MASK * MASK)
        .map(|i| if i % MASK < MASK / 2 { 1.0 } else { 0.0 })
        .collect();
    let (mut p, _rx) = with_mask(half.clone());
    let mut f = skin.clone();
    p.presenter_effect(w as u32, h as u32, &mut f);
    assert!(
        f[..w * h].iter().all(|&y| y == 0),
        "no mask yet: all background, never the room (TASK-1084)"
    );
    let mut f = skin.clone();
    p.process(w as u32, h as u32, &mut f);
    assert_eq!(f, skin, "the effects themselves leave it");
    assert!(p.have_mask);
    p.presenter_effect(w as u32, h as u32, &mut f);
    let mut want = skin.clone();
    apply_implicit_mask(&mut want, &half, w, h);
    assert_eq!(f, want);
    // Off: the frame is sent as it is.
    set_presenter_mask(false);
    let mut g = skin.clone();
    p.presenter_effect(w as u32, h as u32, &mut g);
    assert_eq!(g, skin);
}

#[test]
fn the_segmentation_worker_finds_masks_on_its_own() {
    let _g = globals();
    let _r = Reset;
    set(Settings {
        background: Background::Blur(Blur::Standard),
        ..Settings::default()
    });
    let mut p = Processor::new();
    let (w, h) = (64u32, 48u32);
    let deadline = Instant::now() + Duration::from_secs(60);
    while !p.have_mask && Instant::now() < deadline {
        let mut f = ramp(64, 48);
        p.process(w, h, &mut f);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(p.to_worker.is_some());
    assert!(p.have_mask, "no mask from the worker in a minute");
    assert!(p.mask.iter().all(|v| (0.0..=1.0).contains(v)));
}

#[test]
fn a_video_apps_result_is_used_only_while_fresh_and_the_same_size() {
    let _g = globals();
    let _r = Reset;
    let (w, h) = (4usize, 2usize);
    let frame = ramp(w, h);
    // Off: the frame goes nowhere, results aren't taken.
    let mut f = frame.clone();
    filter::apply(w as u32, h as u32, &mut f, false);
    assert_eq!(f, frame);
    assert!(!filter::active());
    filter::put_processed(filter::Frame {
        width: 4,
        height: 2,
        seq: 1,
        data: vec![1; 12],
    });
    filter::set_active(true);
    assert!(filter::active());
    filter::apply(w as u32, h as u32, &mut f, false);
    assert_eq!(f, frame, "nothing was kept while off");
    // The app waits for a frame newer than the one it has.
    let got = filter::next_frame(0, Duration::from_millis(10)).unwrap();
    assert_eq!(got.data, filter::i420_to_nv12(&frame, w, h));
    assert!(filter::next_frame(got.seq, Duration::from_millis(20)).is_none());
    let waiter = std::thread::spawn(move || filter::next_frame(got.seq, Duration::from_secs(10)));
    std::thread::sleep(Duration::from_millis(30));
    let mut f2 = frame.clone();
    filter::apply(w as u32, h as u32, &mut f2, false);
    let newer = waiter.join().unwrap().expect("woken by the new frame");
    assert!(newer.seq > got.seq);
    // A result too short for its size, or of a bad size, is dropped.
    for bad in [
        filter::Frame {
            width: 4,
            height: 2,
            seq: 9,
            data: vec![200; 11],
        },
        filter::Frame {
            width: 0,
            height: 2,
            seq: 9,
            data: vec![200; 12],
        },
    ] {
        filter::put_processed(bad);
        let mut f = frame.clone();
        filter::apply(w as u32, h as u32, &mut f, false);
        assert_eq!(f, frame);
    }
    // Another size's result isn't used.
    filter::put_processed(filter::Frame {
        width: 2,
        height: 2,
        seq: 9,
        data: vec![200; 6],
    });
    let mut f = frame.clone();
    filter::apply(w as u32, h as u32, &mut f, false);
    assert_eq!(f, frame);
    // A good one is, until it is stale.
    filter::put_processed(filter::Frame {
        width: 4,
        height: 2,
        seq: 9,
        data: vec![200; 12],
    });
    let mut f = frame.clone();
    filter::apply(w as u32, h as u32, &mut f, false);
    assert_eq!(f, vec![200; 12]);
    std::thread::sleep(Duration::from_millis(450));
    let mut f = frame.clone();
    filter::apply(w as u32, h as u32, &mut f, false);
    assert_eq!(f, frame, "a stalled app's last frame is dropped");
    // Turned off: a waiting app is let go at once.
    filter::set_active(false);
    let started = Instant::now();
    assert!(filter::next_frame(u64::MAX, Duration::from_secs(5)).is_none());
    assert!(started.elapsed() < Duration::from_secs(1));
}

#[test]
fn the_model_gets_the_newest_frame() {
    let inbox = Inbox::default();
    let t = Instant::now();
    inbox.put((t, vec![1]));
    inbox.put((t, vec![2]));
    // Only the newest waits.
    assert_eq!(inbox.wait().map(|f| f.1), Some(vec![2]));
    assert!(inbox.take().is_none());
    inbox.close();
    inbox.put((t, vec![3]));
    assert!(inbox.wait().is_none(), "closed: the worker ends");
}

#[test]
fn compositing_by_runs_is_compositing_every_point() {
    // A mask with values all over, many near smoothstep's ends.
    let mut seed = 7u32;
    let mut next = || {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 8) as f32 / (1u32 << 24) as f32
    };
    let mask: Vec<f32> = (0..MASK * MASK)
        .map(|i| match i % 5 {
            0 => 0.0,
            1 => 1.0,
            2 => 0.29 + next() * 0.02,
            3 => 0.69 + next() * 0.02,
            _ => next(),
        })
        .collect();
    for (w, h) in [(64usize, 36usize), (1280, 720), (130, 98)] {
        let len = w * h + 2 * (w / 2) * (h / 2);
        let data: Vec<u8> = (0..len).map(|i| (i * 7 % 251) as u8).collect();
        let back: Vec<u8> = (0..len).map(|i| (i * 13 % 239) as u8).collect();
        let mut fast = data.clone();
        composite(&mut fast, &back, &mask, w, h);
        let mut every = data.clone();
        for y in 0..h {
            for x in 0..w {
                let a = alpha_at(&mask, w, h, x, y);
                let i = y * w + x;
                every[i] = (every[i] as f32 * a + back[i] as f32 * (1.0 - a)) as u8;
            }
        }
        let (cw, ch) = (w / 2, h / 2);
        for y in 0..ch {
            for x in 0..cw {
                let a = alpha_at(&mask, w, h, x * 2 + 1, y * 2 + 1);
                for plane in [w * h, w * h + cw * ch] {
                    let i = plane + y * cw + x;
                    every[i] = (every[i] as f32 * a + back[i] as f32 * (1.0 - a)) as u8;
                }
            }
        }
        assert!(fast == every, "{w}x{h}");
    }
}
