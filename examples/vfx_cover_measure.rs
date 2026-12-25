// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! TASK-1084's measurement: with a background chosen, how many camera
//! frames, and for how long, leave the effects still showing the room
//! after the camera starts (as the call's sender takes them: processed,
//! then sealed). The drawn test camera only (pwcam's
//! `pipewire:ost-meetxcam`, showing a drawn room with a red marker where
//! no one is); any other camera is refused, so no real room is ever read.
//!
//!   vfx_cover_measure pipewire:ost-meetxcam [runs=5] [seconds=6] [blur|picture]
//!
//! Each run opens the camera, sends its frames through a new processor
//! (a camera turned on in a call gets one), and counts the frames in
//! which a quarter of the marker's area still has its colour. Nothing is
//! saved or sent.

use std::time::{Duration, Instant};

use teams_cli::calling::camera::CameraCapture;

/// The marker's colour in the drawn picture (RGB 230, 20, 20), as I420.
fn marker_yuv() -> [f32; 3] {
    let (r, g, b) = (230.0f32, 20.0f32, 20.0f32);
    [
        0.257 * r + 0.504 * g + 0.098 * b + 16.0,
        -0.148 * r - 0.291 * g + 0.439 * b + 128.0,
        0.439 * r - 0.368 * g - 0.071 * b + 128.0,
    ]
}

/// Points of the frame with the marker's colour.
fn marker_points(f: &[u8], w: usize, h: usize) -> usize {
    let m = marker_yuv();
    let (cw, ch) = (w / 2, h / 2);
    let mut n = 0;
    for y in (0..h).step_by(2) {
        for x in (0..w).step_by(2) {
            let c = (y / 2) * cw + x / 2;
            let px = [f[y * w + x], f[w * h + c], f[w * h + cw * ch + c]];
            if px.iter().zip(m).all(|(&a, b)| (a as f32 - b).abs() <= 30.0) {
                n += 1;
            }
        }
    }
    n
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let device = args.first().map(String::as_str).unwrap_or("");
    anyhow::ensure!(
        device == "pipewire:ost-meetxcam",
        "only the drawn test camera (pipewire:ost-meetxcam) is measured"
    );
    let runs: usize = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(5);
    let secs: u64 = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(6);
    let background = match args.get(3).map(String::as_str) {
        Some("picture") => {
            let rgba: Vec<u8> = (0..64 * 36).flat_map(|_| [20u8, 40, 200, 255]).collect();
            ost_vfx::Background::Picture(std::sync::Arc::new(ost_vfx::Picture::from_rgba(
                64, 36, &rgba,
            )))
        }
        _ => ost_vfx::Background::Blur(ost_vfx::Blur::Standard),
    };
    ost_vfx::set(ost_vfx::Settings {
        background,
        denoise: true,
        ..Default::default()
    });
    let (mut all_frames, mut all_shown, mut worst_ms) = (0usize, 0usize, 0u128);
    for run in 1..=runs {
        let (camera, frames) = CameraCapture::start(Some(device), 1280, 720, 30)?;
        let mut fx = ost_vfx::Processor::new();
        let (mut n, mut shown) = (0usize, 0usize);
        let (mut first, mut last_shown) = (None::<Instant>, None::<Instant>);
        // The marker's area in the camera's own picture (its first frame).
        let mut area = 0usize;
        let until = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < until {
            let Ok(mut f) = frames.recv_timeout(Duration::from_millis(500)) else {
                continue;
            };
            let (w, h) = (f.width as usize, f.height as usize);
            if f.data.len() < w * h * 3 / 2 {
                continue;
            }
            let t = Instant::now();
            if first.is_none() {
                first = Some(t);
                area = marker_points(&f.data, w, h);
                anyhow::ensure!(
                    area > 0,
                    "the camera's picture has no marker: not the drawn room"
                );
            }
            fx.process(f.width, f.height, &mut f.data);
            seal(&mut fx, f.width, f.height, &mut f.data);
            n += 1;
            if marker_points(&f.data, w, h) * 4 >= area {
                shown += 1;
                last_shown = Some(t);
            }
        }
        drop(camera);
        let ms = match (first, last_shown) {
            (Some(a), Some(b)) => (b - a).as_millis(),
            _ => 0,
        };
        println!(
            "run {run}: {n} frames, {shown} showed the marker, the last {ms} ms after the first frame"
        );
        all_frames += n;
        all_shown += shown;
        worst_ms = worst_ms.max(ms);
        std::thread::sleep(Duration::from_secs(1));
    }
    println!(
        "total: {all_frames} frames in {runs} runs, {all_shown} showed the marker; at most {worst_ms} ms after the camera's first frame"
    );
    Ok(())
}

/// What the call's sender does after the self-view's copy (TASK-1084):
/// a frame still showing the room is covered before it leaves.
fn seal(fx: &mut ost_vfx::Processor, w: u32, h: u32, data: &mut [u8]) {
    fx.seal(w, h, data);
}
