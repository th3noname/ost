//! The ringback tone while a call we placed rings (the engine only has the
//! incoming ring): 425 Hz, 1 s on, 4 s off (the European ringback), on the
//! chosen speaker/headset, until dropped.

use std::f32::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use teams_cli::calling::audio::AudioPlayback;

/// 20 ms frames at the device's 48 kHz: nothing to resample (8 kHz
/// upsampled audibly crackles).
const RATE: f32 = 48000.0;
const FRAME: usize = 960;
const TONE_HZ: f32 = 425.0;
const LEVEL: f32 = 0.18;
const FADE_MS: f32 = 10.0;
const ON_MS: u32 = 1000;
const OFF_MS: u32 = 4000;

/// Plays while alive.
pub struct Ringback {
    stop: Arc<AtomicBool>,
}

impl Ringback {
    /// `None` without an output device.
    pub fn start() -> Option<Self> {
        let (playback, tx) = AudioPlayback::start_at(RATE as u32)?;
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let cycle = cycle();
        std::thread::Builder::new()
            .name("ringback".into())
            .spawn(move || {
                let _playback = playback;
                // In real time: the playback keeps only its last 200 ms.
                let start = Instant::now();
                let mut sent: u32 = 0;
                while !flag.load(Ordering::Relaxed) {
                    for frame in &cycle {
                        let due = start + Duration::from_millis(20 * sent as u64);
                        // Stay ~120 ms ahead of the device (it keeps 200 ms):
                        // enough to ride out scheduling hiccups.
                        if let Some(wait) = due.checked_duration_since(Instant::now() + Duration::from_millis(120)) {
                            std::thread::sleep(wait);
                        }
                        if flag.load(Ordering::Relaxed) || tx.send(frame.clone()).is_err() {
                            return;
                        }
                        sent += 1;
                    }
                }
            })
            .ok()?;
        Some(Self { stop })
    }
}

impl Drop for Ringback {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// One on/off cycle as 20 ms frames.
fn cycle() -> Vec<Vec<i16>> {
    let on = (RATE * ON_MS as f32 / 1000.0) as usize;
    let off = (RATE * OFF_MS as f32 / 1000.0) as usize;
    let fade = (RATE * FADE_MS / 1000.0) as usize;
    let mut s = Vec::with_capacity(on + off);
    for i in 0..on {
        let env = (i.min(on - 1 - i) as f32 / fade as f32).min(1.0);
        let v = (TAU * TONE_HZ * i as f32 / RATE).sin();
        s.push((v * env * LEVEL * i16::MAX as f32) as i16);
    }
    s.resize(on + off, 0);
    s.chunks(FRAME).map(|c| c.to_vec()).collect()
}

#[cfg(test)]
mod tests {
    use super::cycle;

    #[test]
    fn one_cycle_is_five_seconds_of_whole_frames() {
        let c = cycle();
        assert_eq!(c.len(), 250);
        assert!(c.iter().all(|f| f.len() == 960));
        // Tone first, silence after.
        assert!(c[10].iter().any(|&v| v != 0));
        assert!(c[100].iter().all(|&v| v == 0));
    }
}
