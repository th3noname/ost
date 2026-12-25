// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The receive side of a meeting with many cameras, timed: N incoming
//! H.264 streams go through the real receive path (`VideoReceiver`: RTP
//! depacketizing, decoding, copying into YUV planes, publishing to
//! `frames`), each fed in real time at 30 fps by a sender thread.
//!
//! ```text
//! cargo run --release --features video --example receive_bench -- clip.y4m \
//!     [--streams 9] [--secs 20] [--size 720|360] [--kbps N] [--h264 file.h264]
//! ```
//!
//! The clip (I420 y4m, 1280x720) is encoded once (scaled to 640x360 first
//! with `--size 360`) with the app's realtime encoder, or `--h264` loads an
//! Annex B stream instead (e.g. from `ffmpeg -c:v libx264`; `clip.y4m` is
//! then not needed). Its access units are packetized as a peer's would be
//! (`VideoPacketizer`: PACSI and prefix NAL units, FU-A) and pushed into
//! every receiver in a loop, the streams' starts staggered over one frame
//! interval.
//!
//! Reported: the process's CPU as a share of one core (what the receive
//! path costs, decoding plus the sender thread's copying), frames
//! published per stream per second, the latency from pushing an access
//! unit's last packet to its frame being published (median, p95, worst),
//! the frames not published and those later than one frame interval.
//! Drawing the tiles on the GPU is not part of it.
//!
//! Decoding on the GPU (VA-API) is opt-in: run with `OST_VAAPI_DECODE=1`
//! to measure it; without, OpenH264 decodes.

#[cfg(not(feature = "video"))]
fn main() {
    eprintln!("receive_bench needs --features video");
}

#[cfg(feature = "video")]
fn main() {
    bench::run();
}

#[cfg(feature = "video")]
mod bench {
    use std::collections::VecDeque;
    use std::io::{BufRead, BufReader, Read};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use teams_cli::calling::codec::H264Encoder;
    use teams_cli::calling::video::VideoPacketizer;
    use teams_cli::calling::webrtc_video::{VideoPacket, VideoReceiver};

    const FRAME_TICKS: u32 = 3000;

    /// One access unit, as RTP packets (headers parsed).
    type Au = Vec<VideoPacket>;

    struct Stream {
        /// Push times of access units not yet published.
        pending: Mutex<VecDeque<Instant>>,
        published: AtomicU64,
        lat_us: Mutex<Vec<u32>>,
    }

    fn cpu_seconds() -> f64 {
        let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
        let rest = s.rsplit(')').next().unwrap_or("");
        let f: Vec<&str> = rest.split_whitespace().collect();
        // After the command name: state is field 0, utime 11, stime 12.
        let t = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        (t(11) + t(12)) / 100.0
    }

    fn read_y4m(path: &str, half: bool) -> (u32, u32, Vec<Vec<u8>>) {
        let mut r = BufReader::new(std::fs::File::open(path).expect("open the clip"));
        let mut header = String::new();
        r.read_line(&mut header).unwrap();
        let field = |k: char| -> u32 {
            header
                .split_whitespace()
                .find(|t| t.starts_with(k))
                .and_then(|t| t[1..].parse().ok())
                .expect("y4m header")
        };
        let (w, h) = (field('W') as usize, field('H') as usize);
        let mut frames = Vec::new();
        loop {
            let mut tag = String::new();
            if r.read_line(&mut tag).unwrap() == 0 {
                break;
            }
            let mut f = vec![0u8; w * h * 3 / 2];
            if r.read_exact(&mut f).is_err() {
                break;
            }
            frames.push(if half { halve(&f, w, h) } else { f });
        }
        if half {
            ((w / 2) as u32, (h / 2) as u32, frames)
        } else {
            (w as u32, h as u32, frames)
        }
    }

    /// 2 x 2 box filter of an I420 frame.
    fn halve(f: &[u8], w: usize, h: usize) -> Vec<u8> {
        let (nw, nh) = (w / 2, h / 2);
        let mut out = Vec::with_capacity(nw * nh * 3 / 2);
        let plane = |src: &[u8], sw: usize, dw: usize, dh: usize, out: &mut Vec<u8>| {
            for y in 0..dh {
                for x in 0..dw {
                    let i = 2 * y * sw + 2 * x;
                    let s = src[i] as u32
                        + src[i + 1] as u32
                        + src[i + sw] as u32
                        + src[i + sw + 1] as u32;
                    out.push(((s + 2) / 4) as u8);
                }
            }
        };
        plane(&f[..w * h], w, nw, nh, &mut out);
        plane(
            &f[w * h..w * h + w * h / 4],
            w / 2,
            nw / 2,
            nh / 2,
            &mut out,
        );
        plane(&f[w * h + w * h / 4..], w / 2, nw / 2, nh / 2, &mut out);
        out
    }

    /// Split an Annex B stream into NAL units (start codes removed).
    fn split_nals(data: &[u8]) -> Vec<Vec<u8>> {
        let mut starts = Vec::new();
        let mut i = 0;
        while i + 3 <= data.len() {
            if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
                starts.push(i + 3);
                i += 3;
            } else {
                i += 1;
            }
        }
        let mut nals = Vec::new();
        for (k, &s) in starts.iter().enumerate() {
            let mut e = starts.get(k + 1).map_or(data.len(), |n| n - 3);
            while e > s && data[e - 1] == 0 {
                e -= 1;
            }
            if e > s {
                nals.push(data[s..e].to_vec());
            }
        }
        nals
    }

    /// Group NAL units into access units: a new one starts at a slice
    /// with first_mb_in_slice 0, or at a parameter set / SEI / delimiter
    /// following slices.
    fn group_aus(nals: Vec<Vec<u8>>) -> Vec<Vec<Vec<u8>>> {
        let mut aus: Vec<Vec<Vec<u8>>> = Vec::new();
        let mut has_vcl = false;
        for n in nals {
            let t = n[0] & 0x1f;
            let vcl = (1..=5).contains(&t);
            let starts = if vcl {
                has_vcl && n.get(1).is_some_and(|b| b & 0x80 != 0)
            } else {
                has_vcl && matches!(t, 6..=9)
            };
            if starts || aus.is_empty() {
                aus.push(Vec::new());
                has_vcl = false;
            }
            has_vcl |= vcl;
            aus.last_mut().unwrap().push(n);
        }
        aus
    }

    /// RTP packets of one loop of the access units, as a peer sends them.
    fn packetize(aus: &[Vec<Vec<u8>>]) -> Vec<Au> {
        let mut p = VideoPacketizer::new(0x1234);
        aus.iter()
            .map(|au| {
                p.packetize_frame(au)
                    .into_iter()
                    .map(|raw| VideoPacket {
                        marker: raw[1] & 0x80 != 0,
                        seq: u16::from_be_bytes([raw[2], raw[3]]),
                        timestamp: u32::from_be_bytes([raw[4], raw[5], raw[6], raw[7]]),
                        payload: raw[12..].to_vec(),
                        ssrc: 0,
                    })
                    .collect()
            })
            .collect()
    }

    pub fn run() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let opt = |name: &str| {
            args.iter()
                .position(|a| a == name)
                .and_then(|i| args.get(i + 1))
                .cloned()
        };
        let streams: usize = opt("--streams").and_then(|v| v.parse().ok()).unwrap_or(9);
        let secs: u64 = opt("--secs").and_then(|v| v.parse().ok()).unwrap_or(20);
        let size = opt("--size").unwrap_or_else(|| "720".into());
        let small = size == "360";
        let kbps: u32 = opt("--kbps")
            .and_then(|v| v.parse().ok())
            .unwrap_or(if small { 500 } else { 1500 });

        let aus: Vec<Vec<Vec<u8>>> = if let Some(f) = opt("--h264") {
            group_aus(split_nals(&std::fs::read(&f).expect("read the h264 file")))
        } else {
            let clip = args
                .iter()
                .find(|a| a.ends_with(".y4m"))
                .expect("usage: receive_bench clip.y4m [--streams N] [--secs S] [--size 720|360]");
            let (w, h, frames) = read_y4m(clip, small);
            let mut enc =
                H264Encoder::new_realtime(w, h, 30.0, kbps, 60, u32::MAX).expect("encoder");
            eprintln!(
                "encoding {} frames at {w}x{h}, {kbps} kbps ({})",
                frames.len(),
                if enc.is_hardware() { "GPU" } else { "OpenH264" }
            );
            frames
                .iter()
                .map(|f| enc.encode(f).expect("encode"))
                .collect()
        };
        let one_loop = packetize(&aus);
        let bytes: usize = one_loop.iter().flatten().map(|p| p.payload.len()).sum();
        let pkts: usize = one_loop.iter().map(Vec::len).sum();
        let kbps_real = bytes as f64 * 8.0 / (one_loop.len() as f64 / 30.0) / 1000.0;
        eprintln!(
            "{} access units, {pkts} packets, {kbps_real:.0} kbps; {streams} streams for {secs} s",
            one_loop.len()
        );
        let loop_pkts = pkts as u32;
        let loop_frames = one_loop.len() as u32;
        let one_loop = Arc::new(one_loop);

        let state: Arc<Vec<Stream>> = Arc::new(
            (0..streams)
                .map(|_| Stream {
                    pending: Mutex::new(VecDeque::new()),
                    published: AtomicU64::new(0),
                    lat_us: Mutex::new(Vec::new()),
                })
                .collect(),
        );
        let st = state.clone();
        teams_cli::calling::frames::set_listener(move |key| {
            let Some(i) = key
                .strip_prefix("bench-")
                .and_then(|n| n.parse::<usize>().ok())
            else {
                return;
            };
            let Some(s) = st.get(i) else { return };
            let now = Instant::now();
            // (The key is cleared on drop, which notifies too: that has
            // no frame.)
            if teams_cli::calling::frames::latest(key).is_none() {
                return;
            }
            if let Some(t) = s.pending.lock().unwrap().pop_front() {
                s.lat_us
                    .lock()
                    .unwrap()
                    .push(now.duration_since(t).as_micros() as u32);
            }
            s.published.fetch_add(1, Ordering::Relaxed);
        });

        let receivers: Vec<VideoReceiver> = (0..streams)
            .map(|i| VideoReceiver::start(&format!("bench-{i}")))
            .collect();

        let interval = Duration::from_nanos(1_000_000_000 / 30);
        let begin = Instant::now();
        let cpu0 = cpu_seconds();
        let end = begin + Duration::from_secs(secs);
        let mut next: Vec<Instant> = (0..streams)
            .map(|i| begin + interval * i as u32 / streams as u32)
            .collect();
        let mut index = vec![0u64; streams];
        let mut pushed = vec![0u64; streams];
        loop {
            let (i, &due) = next.iter().enumerate().min_by_key(|(_, t)| **t).unwrap();
            if due >= end {
                break;
            }
            let now = Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            }
            let n = index[i];
            let lap = (n / loop_frames as u64) as u32;
            let au = &one_loop[(n % loop_frames as u64) as usize];
            for p in au {
                if p.marker {
                    state[i].pending.lock().unwrap().push_back(Instant::now());
                }
                receivers[i].push(VideoPacket {
                    ssrc: 0,
                    payload: p.payload.clone(),
                    marker: p.marker,
                    seq: p.seq.wrapping_add((lap.wrapping_mul(loop_pkts)) as u16),
                    timestamp: p
                        .timestamp
                        .wrapping_add(lap.wrapping_mul(loop_frames * FRAME_TICKS)),
                });
            }
            index[i] += 1;
            pushed[i] += 1;
            next[i] += interval;
        }
        let wall = begin.elapsed().as_secs_f64();
        let cpu = cpu_seconds() - cpu0;
        std::thread::sleep(Duration::from_millis(300));

        let mut all: Vec<u32> = Vec::new();
        let (mut total_pub, mut total_pushed) = (0u64, 0u64);
        for (i, s) in state.iter().enumerate() {
            total_pub += s.published.load(Ordering::Relaxed);
            total_pushed += pushed[i];
            all.extend(s.lat_us.lock().unwrap().iter());
        }
        all.sort_unstable();
        let pct = |p: f64| -> f64 {
            all.get(((all.len() as f64 * p) as usize).min(all.len().saturating_sub(1)))
                .copied()
                .unwrap_or(0) as f64
                / 1000.0
        };
        let late = all
            .iter()
            .filter(|&&l| l as u128 > interval.as_micros())
            .count();
        let fps = total_pub as f64 / streams as f64 / wall;
        println!(
            "{streams} streams, {size}p, {kbps_real:.0} kbps each, {wall:.1} s: \
             CPU {:.0}% of a core | {fps:.1} fps/stream | latency ms median {:.2} p95 {:.2} worst {:.2} | \
             not published {} of {total_pushed} | later than 33 ms {late}",
            cpu / wall * 100.0,
            pct(0.5),
            pct(0.95),
            all.last().copied().unwrap_or(0) as f64 / 1000.0,
            total_pushed.saturating_sub(total_pub),
        );
        drop(receivers);
    }
}
