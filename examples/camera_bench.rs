// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The camera's own steps on a recorded clip, timed (a tuning aid): MJPEG
//! to I420 as a USB camera's frames are read, and H.264 encoding as a
//! call sends them.
//!
//! ```text
//! ffmpeg -i clip.y4m -c:v mjpeg -q:v 4 -f mjpeg clip.mjpeg
//! cargo run --release --features video --example camera_bench -- clip.y4m [clip.mjpeg] [kbps] [--dump out.h264]
//! cargo run --release --features video --example camera_bench -- clip.y4m clip.mjpeg --live blur|pic.ppm [--secs 20] [--load N] [--kbps N]
//! ```
//!
//! `--live` runs the camera as a call does, in real time: a camera thread
//! decodes MJPEG at 30 fps, the sending thread takes the newest frame,
//! applies the background (and denoising) and encodes it. It reports the
//! CPU the process used, how long a frame took from the camera to the
//! encoder's output, and how many frames were sent and skipped; `--load N`
//! keeps N other threads busy meanwhile.
//!
//! The effects in between are timed by ost-vfx's `camera_replay`.

#[cfg(not(feature = "video"))]
fn main() {
    eprintln!("camera_bench needs --features video");
}

#[cfg(feature = "video")]
fn main() {
    use std::io::{BufRead, BufReader, Read};
    use std::time::Instant;
    use teams_cli::calling::{codec::H264Encoder, pixfmt};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let clip = args
        .first()
        .expect("usage: camera_bench clip.y4m [clip.mjpeg [kbps]] [--dump out.h264]");
    let kbps: u32 = args.get(2).and_then(|k| k.parse().ok()).unwrap_or(1500);
    let opt = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    if let Some(bg) = opt("--live") {
        let secs = opt("--secs").and_then(|s| s.parse().ok()).unwrap_or(20);
        let load = opt("--load").and_then(|s| s.parse().ok()).unwrap_or(0);
        live::run(
            &args[1],
            &bg,
            secs,
            load,
            !args.iter().any(|a| a == "--no-adapt"),
            opt("--kbps").and_then(|s| s.parse().ok()).unwrap_or(1500),
        );
        return;
    }

    // The raw clip's frames.
    let mut r = BufReader::new(std::fs::File::open(clip).expect("open the clip"));
    let mut header = String::new();
    r.read_line(&mut header).unwrap();
    let field = |k: char| -> u32 {
        header
            .split_whitespace()
            .find_map(|f| f.strip_prefix(k).and_then(|v| v.parse().ok()))
            .expect("a Y4M header with W and H")
    };
    let (w, h) = (field('W'), field('H'));
    let len = (w * h + 2 * (w / 2) * (h / 2)) as usize;
    let mut frames = Vec::new();
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).unwrap_or(0) == 0 || !line.starts_with("FRAME") {
            break;
        }
        let mut f = vec![0u8; len];
        if r.read_exact(&mut f).is_err() {
            break;
        }
        frames.push(f);
    }
    println!("{} frames of {w}x{h}", frames.len());

    let summary = |name: &str, mut v: Vec<f64>| {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let at = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
        println!(
            "{name:>14}: median {:6.2} ms   p95 {:6.2} ms   worst {:6.2} ms",
            at(0.5),
            at(0.95),
            v[v.len() - 1]
        );
    };

    // MJPEG, as the camera sends it.
    if let Some(mjpeg) = args.get(1).filter(|a| a.ends_with(".mjpeg")) {
        let bytes = std::fs::read(mjpeg).expect("read the MJPEG stream");
        let mut jpegs = Vec::new();
        let mut start = None;
        for i in 0..bytes.len().saturating_sub(1) {
            match (bytes[i], bytes[i + 1]) {
                (0xFF, 0xD8) if start.is_none() => start = Some(i),
                (0xFF, 0xD9) => {
                    if let Some(s) = start.take() {
                        jpegs.push(&bytes[s..i + 2]);
                    }
                }
                _ => {}
            }
        }
        let (mut times, mut hash) = (Vec::new(), 0xcbf2_9ce4_8422_2325u64);
        for j in &jpegs {
            let t = Instant::now();
            let planes = [pixfmt::Plane { data: j, stride: 0 }];
            let out = pixfmt::to_i420(pixfmt::PixelFormat::Mjpg, w, h, &planes);
            times.push(t.elapsed().as_secs_f64() * 1000.0);
            let out = out.expect("an MJPEG frame didn't decode");
            hash = out
                .data
                .iter()
                .fold(hash, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
        }
        summary("MJPEG to I420", times);
        let mut cpu = Vec::new();
        for j in &jpegs {
            let t = Instant::now();
            std::hint::black_box(pixfmt::mjpg_to_i420_cpu(j, None));
            cpu.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        summary("  on the CPU", cpu);
        println!("  output fingerprint {hash:016x}");
    }

    // H.264 as a call sends it.
    let mut enc = H264Encoder::new_realtime(w, h, 30.0, kbps, 60, u32::MAX).expect("encoder");
    let (mut times, mut bytes) = (Vec::new(), 0usize);
    // --dump: the stream (Annex B), to check with ffprobe or a player.
    let mut dump = Vec::new();
    for f in &frames {
        let t = Instant::now();
        let nals = enc.encode(f).expect("encode");
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        bytes += nals.iter().map(|n| n.len()).sum::<usize>();
        for n in &nals {
            dump.extend_from_slice(&[0, 0, 0, 1]);
            dump.extend_from_slice(n);
        }
    }
    if let Some(path) = opt("--dump") {
        std::fs::write(path, dump).expect("write the stream");
    }
    let secs = frames.len() as f64 / 30.0;
    let on = if enc.is_hardware() { "GPU" } else { "OpenH264" };
    summary(&format!("H.264 encode ({on})"), times);
    println!(
        "  at {kbps} kbit/s asked: {:.0} kbit/s made",
        bytes as f64 * 8.0 / secs / 1000.0
    );
}

#[cfg(feature = "video")]
mod live {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, mpsc};
    use std::time::{Duration, Instant};
    use teams_cli::calling::{codec::H264Encoder, pixfmt, webrtc_video};

    fn cpu_time() -> Duration {
        // SAFETY: rusage is plain integers and timevals; all zeros is a
        // valid value.
        let mut u: libc::rusage = unsafe { std::mem::zeroed() };
        // SAFETY: `u` is a valid, writable rusage for the call's length;
        // getrusage only fills it.
        unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) };
        let tv = |t: libc::timeval| Duration::new(t.tv_sec as u64, t.tv_usec as u32 * 1000);
        tv(u.ru_utime) + tv(u.ru_stime)
    }

    fn read_ppm(path: &str) -> ost_vfx::Picture {
        let b = std::fs::read(path).expect("read the picture");
        let mut fields = Vec::new();
        let mut i = 0;
        while fields.len() < 4 {
            while b[i].is_ascii_whitespace() {
                i += 1;
            }
            let s = i;
            while !b[i].is_ascii_whitespace() {
                i += 1;
            }
            fields.push(String::from_utf8_lossy(&b[s..i]).to_string());
        }
        assert_eq!(fields[0], "P6", "a binary PPM (P6) without comments");
        let (w, h): (u32, u32) = (fields[1].parse().unwrap(), fields[2].parse().unwrap());
        let rgba: Vec<u8> = b[i + 1..][..(w * h * 3) as usize]
            .chunks(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect();
        ost_vfx::Picture::from_rgba(w, h, &rgba)
    }

    pub fn run(mjpeg: &str, bg: &str, secs: u64, load: usize, adapt: bool, kbps: u32) {
        let bytes = std::fs::read(mjpeg).expect("read the MJPEG stream");
        let mut jpegs: Vec<Vec<u8>> = Vec::new();
        let mut start = None;
        for i in 0..bytes.len().saturating_sub(1) {
            match (bytes[i], bytes[i + 1]) {
                (0xFF, 0xD8) if start.is_none() => start = Some(i),
                (0xFF, 0xD9) => {
                    if let Some(s) = start.take() {
                        jpegs.push(bytes[s..i + 2].to_vec());
                    }
                }
                _ => {}
            }
        }
        let background = match bg {
            "none" => ost_vfx::Background::None,
            "blur" => ost_vfx::Background::Blur(ost_vfx::Blur::Standard),
            "portrait" => ost_vfx::Background::Blur(ost_vfx::Blur::Portrait),
            path => ost_vfx::Background::Picture(Arc::new(read_ppm(path))),
        };
        ost_vfx::set(ost_vfx::Settings {
            background,
            denoise: true,
            ..ost_vfx::Settings::default()
        });

        let stop = Arc::new(AtomicBool::new(false));
        let busy: Vec<_> = (0..load)
            .map(|_| {
                let stop = stop.clone();
                std::thread::spawn(move || {
                    let mut x = 1u64;
                    while !stop.load(Ordering::Relaxed) {
                        for _ in 0..100_000 {
                            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                        }
                        std::hint::black_box(x);
                    }
                })
            })
            .collect();

        // The camera: a frame every 33 ms, decoded as it arrives; a full
        // queue drops it (as the app's camera thread does).
        let (tx, rx) = mpsc::sync_channel::<(Instant, pixfmt_frame::Frame)>(2);
        let cam_stop = stop.clone();
        let camera = std::thread::spawn(move || {
            let period = Duration::from_nanos(1_000_000_000 / 30);
            let t0 = Instant::now();
            let mut n = 0u64;
            let (mut made, mut dropped) = (0u32, 0u32);
            while !cam_stop.load(Ordering::Relaxed) {
                let due = t0 + period * n as u32;
                if let Some(wait) = due.checked_duration_since(Instant::now()) {
                    std::thread::sleep(wait);
                }
                let captured = Instant::now();
                let j = &jpegs[n as usize % jpegs.len()];
                let planes = [pixfmt::Plane { data: j, stride: 0 }];
                let f = pixfmt::to_i420(pixfmt::PixelFormat::Mjpg, 0, 0, &planes)
                    .expect("an MJPEG frame didn't decode");
                made += 1;
                match tx.try_send((captured, pixfmt_frame::Frame(f.width, f.height, f.data))) {
                    Err(mpsc::TrySendError::Full(_)) => dropped += 1,
                    Err(mpsc::TrySendError::Disconnected(_)) => break,
                    Ok(()) => {}
                }
                n += 1;
            }
            (made, dropped)
        });

        // The sending thread's work, on this thread.
        let wall0 = Instant::now();
        let mut fx = ost_vfx::Processor::new();
        let mut enc: Option<((u32, u32), H264Encoder)> = None;
        let mut overuse = webrtc_video::Overuse::new();
        let mut scaler = webrtc_video::BitrateScaler::new();
        let mut sizes = Vec::new();
        let (mut sent, mut skipped) = (0u32, 0u32);
        let (mut latency, mut work) = (Vec::new(), Vec::new());
        let mut warm = None;
        while wall0.elapsed() < Duration::from_secs(secs) {
            let Ok((mut captured, mut f)) = rx.recv_timeout(Duration::from_millis(250)) else {
                continue;
            };
            while let Ok(newer) = rx.try_recv() {
                (captured, f) = newer;
                skipped += 1;
            }
            let t = Instant::now();
            let pixfmt_frame::Frame(w, h, data) = f;
            // Overloaded: a step smaller, as the app's sending thread does
            // (which tells it the camera's own size first).
            overuse.camera_size(w, h);
            let (w, h, mut data) =
                match webrtc_video::smallest_fs([overuse.max_fs(), scaler.max_fs()]) {
                    0 => (w, h, data),
                    fs => {
                        let (ow, oh) = webrtc_video::fit_to_fs(w, h, fs);
                        (ow, oh, webrtc_video::scale_i420(&data, w, h, ow, oh))
                    }
                };
            fx.process(w, h, &mut data);
            // Making an encoder isn't a frame's work (the app's sending
            // thread doesn't count it either).
            let new_encoder = enc.as_ref().is_none_or(|(s, _)| *s != (w, h));
            if new_encoder {
                enc = Some((
                    (w, h),
                    H264Encoder::new_realtime(w, h, 30.0, kbps, 60, u32::MAX).unwrap(),
                ));
            }
            let e = &mut enc.as_mut().unwrap().1;
            let nals = e.encode(&data).expect("encode");
            std::hint::black_box(nals);
            work.push(t.elapsed().as_secs_f64() * 1000.0);
            if adapt && let Some(level) = scaler.note(kbps, 30) {
                println!(
                    "  {:5.1} s: bitrate level {level} ({w}x{h} before)",
                    wall0.elapsed().as_secs_f64()
                );
            }
            if adapt
                && !new_encoder
                && let Some(level) = overuse.note(t.elapsed(), Duration::from_millis(33), (w, h))
            {
                println!(
                    "  {:5.1} s: overuse level {level} ({w}x{h} before)",
                    wall0.elapsed().as_secs_f64()
                );
            }
            sizes.push((w, h));
            latency.push(captured.elapsed().as_secs_f64() * 1000.0);
            sent += 1;
            // The model loads in the first second: CPU from then on.
            if warm.is_none() && wall0.elapsed() >= Duration::from_secs(2) {
                warm = Some((cpu_time(), Instant::now(), sent));
            }
        }
        let (cpu1, wall1) = (cpu_time(), Instant::now());
        stop.store(true, Ordering::Relaxed);
        drop(rx);
        let (made, dropped) = camera.join().unwrap();
        for b in busy {
            b.join().unwrap();
        }
        let (cw, ww, sw) = warm.expect("ran for over 2 s");
        let wall = (wall1 - ww).as_secs_f64();
        // The busy threads' CPU is the process's too: counted out by
        // asking the kernel for this run's threads would need /proc; so
        // with --load the CPU figure is left out.
        let summary = |name: &str, mut v: Vec<f64>| {
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let at = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
            println!(
                "{name:>16}: median {:6.1} ms   p95 {:6.1} ms   worst {:6.1} ms",
                at(0.5),
                at(0.95),
                v[v.len() - 1]
            );
        };
        println!("live, {bg}, denoise, 720p, {secs} s, {load} busy threads, {kbps} kbit/s");
        println!(
            "  frames: camera {made} (queue full: {dropped}), sent {sent} ({:.1} fps), skipped as stale {skipped}",
            (sent - sw) as f64 / wall
        );
        // The last 5 s, after any adapting.
        let tail = latency[latency.len().saturating_sub(150)..].to_vec();
        summary("camera to sent", latency);
        summary("  last 5 s", tail);
        if let Some(&(w, h)) = sizes.last() {
            println!("  sent at the end: {w}x{h}");
        }
        summary("effects+encode", work);
        if load == 0 {
            let cores = (cpu1 - cw).as_secs_f64() / wall;
            println!("  CPU: {:.0} % of one core", cores * 100.0);
        }
    }

    mod pixfmt_frame {
        pub struct Frame(pub u32, pub u32, pub Vec<u8>);
    }
}
