// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The video clip recorder item (TASK-0657.17) with a stand-in for Qt and
//! clipframes.cpp ([`ClipHost`]): its recording's steps, the microphone it
//! opens on a worker and hands over (or drops when it comes too late),
//! closing it, and the samples the encoder takes.

use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// The item: its state and properties, what it asked of clipframes.cpp
/// and the property changes it made, in order, and the microphones it
/// asked to open.
struct FakeClip {
    key: usize,
    rust: ClipFramesRust,
    opening: bool,
    device: String,
    /// clipframes.cpp's answer to prepare and start.
    ok: bool,
    calls: Vec<String>,
    opens: Vec<(u64, String)>,
}

impl FakeClip {
    /// An item under its own `key` (CLIP_MICS is shared by the tests).
    fn new(key: usize) -> Self {
        FakeClip {
            key,
            rust: ClipFramesRust::default(),
            opening: false,
            device: String::new(),
            ok: true,
            calls: Vec::new(),
            opens: Vec::new(),
        }
    }

    fn calls(&mut self) -> Vec<String> {
        std::mem::take(&mut self.calls)
    }
}

impl Drop for FakeClip {
    fn drop(&mut self) {
        // There is no recording in clipframes.cpp to release.
        self.rust.recording = None;
    }
}

impl ClipHost for FakeClip {
    fn key(&mut self) -> usize {
        self.key
    }
    fn state(&mut self) -> &mut ClipFramesRust {
        &mut self.rust
    }
    fn mic_opening(&self) -> bool {
        self.opening
    }
    fn set_mic_opening(&mut self, opening: bool) {
        self.opening = opening;
        self.calls.push(format!("opening {opening}"));
    }
    fn mic_device_empty(&self) -> bool {
        self.device.is_empty()
    }
    fn set_mic_device(&mut self, id: &str) {
        self.device = id.to_string();
        self.calls.push(format!("device {id:?}"));
    }
    fn prepare_recording(&mut self, audio_rate: i32, width: i32, height: i32) -> bool {
        self.calls
            .push(format!("prepare {audio_rate} {width}x{height}"));
        self.ok
    }
    fn start_recording(&mut self, path: &CStr) -> bool {
        self.calls.push(format!("start {}", path.to_string_lossy()));
        self.ok
    }
    fn pause_recording(&mut self) {
        self.calls.push("pause".into());
    }
    fn resume_recording(&mut self) {
        self.calls.push("resume".into());
    }
    fn stop_recording(&mut self) {
        self.calls.push("stop".into());
    }
    fn release_recording(&mut self) {
        self.calls.push("release".into());
    }
    fn open_mic_later(&mut self, generation: u64, picked: String) {
        self.opens.push((generation, picked));
    }
}

/// A stand-in microphone: says when it was closed (dropped).
struct Capture(Arc<AtomicBool>);

impl Drop for Capture {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// An open microphone, its samples, and whether it has been closed.
fn mic() -> (ClipMic, Arc<Mutex<Samples>>, Arc<AtomicBool>) {
    let closed = Arc::new(AtomicBool::new(false));
    let samples = Arc::new(Mutex::new(Samples::default()));
    let m = ClipMic {
        _capture: Box::new(Capture(closed.clone())),
        samples: samples.clone(),
    };
    (m, samples, closed)
}

fn kept(key: usize) -> bool {
    clip_mics().contains_key(&key)
}

/// What the encoder gets from the item `key` into a buffer of `max`.
fn take(key: usize, max: usize) -> (i64, Vec<i16>) {
    let mut out = vec![-1i16; max];
    // SAFETY: `out` has room for `max` samples and is ours for the call.
    let n = unsafe { ost_clip_frames_take_audio(key as *mut _, out.as_mut_ptr(), max as i64) };
    (n, out)
}

#[test]
fn a_prepare_with_the_microphone_on_waits_for_it_then_names_it() {
    let mut h = FakeClip::new(0x1001);
    assert!(prepare(&mut h, "usb-mic-1", true, 1280, 720));
    assert_eq!(h.calls(), ["prepare 48000 1280x720", "opening true"]);
    assert_eq!(h.rust.recording, Some(0x1001));
    let generation = h.rust.mic_gen;
    assert_eq!(h.opens, [(generation, "usb-mic-1".to_string())]);
    assert!(!kept(0x1001));

    let (m, _samples, closed) = mic();
    mic_opened(&mut h, generation, Some((m, "usb-mic-1-id".into())));
    assert_eq!(h.calls(), ["opening false", "device \"usb-mic-1-id\""]);
    assert!(kept(0x1001));
    assert_eq!(h.rust.mic_key, Some(0x1001));
    assert!(!closed.load(Ordering::SeqCst));

    release(&mut h);
    assert!(closed.load(Ordering::SeqCst));
}

#[test]
fn a_prepare_with_the_microphone_off_opens_none() {
    let mut h = FakeClip::new(0x1002);
    assert!(prepare(&mut h, "usb-mic-1", false, 640, 360));
    assert_eq!(h.calls(), ["prepare 48000 640x360"]);
    assert!(h.opens.is_empty());
    assert!(!h.opening);
    assert_eq!(h.rust.recording, Some(0x1002));
}

#[test]
fn a_refused_prepare_keeps_no_recording_and_closes_the_last_microphone() {
    let mut h = FakeClip::new(0x1003);
    assert!(prepare(&mut h, "", true, 1280, 720));
    let (m, _samples, closed) = mic();
    let g = h.rust.mic_gen;
    mic_opened(&mut h, g, Some((m, "default-id".into())));
    release(&mut h);
    h.calls();

    let (m, _samples, closed2) = mic();
    clip_mics().insert(0x1003, m);
    h.rust.mic_key = Some(0x1003);
    h.device = "default-id".into();
    h.ok = false;
    assert!(!prepare(&mut h, "", true, 1280, 720));
    assert!(closed.load(Ordering::SeqCst));
    assert!(closed2.load(Ordering::SeqCst), "the last one closes first");
    assert!(!kept(0x1003));
    assert_eq!(h.rust.mic_key, None);
    assert_eq!(h.calls(), ["device \"\"", "prepare 48000 1280x720"]);
    assert_eq!(h.rust.recording, None);
    assert_eq!(h.opens.len(), 1, "no microphone asked for");
    assert!(!h.opening);
}

#[test]
fn a_microphone_that_opens_after_the_next_prepare_or_release_is_dropped() {
    let mut h = FakeClip::new(0x1004);
    prepare(&mut h, "mic-a", true, 1280, 720);
    let first = h.rust.mic_gen;
    prepare(&mut h, "mic-b", true, 1280, 720);
    let second = h.rust.mic_gen;
    assert_ne!(first, second);
    assert_eq!(
        h.opens,
        [(first, "mic-a".to_string()), (second, "mic-b".to_string())]
    );
    h.calls();

    let (m, _samples, closed) = mic();
    mic_opened(&mut h, first, Some((m, "mic-a-id".into())));
    assert!(closed.load(Ordering::SeqCst), "the first one goes");
    assert!(!kept(0x1004));
    assert!(h.calls().is_empty());
    assert!(h.opening, "still waiting for the second");

    let (m, _samples, closed) = mic();
    mic_opened(&mut h, second, Some((m, "mic-b-id".into())));
    assert!(!closed.load(Ordering::SeqCst));
    assert!(kept(0x1004));
    assert_eq!(h.device, "mic-b-id");

    // Released while a microphone opens: it goes when it comes.
    prepare(&mut h, "mic-c", true, 1280, 720);
    let third = h.rust.mic_gen;
    release(&mut h);
    assert!(!h.opening);
    h.calls();
    let (m, _samples, closed) = mic();
    mic_opened(&mut h, third, Some((m, "mic-c-id".into())));
    assert!(closed.load(Ordering::SeqCst));
    assert!(!kept(0x1004));
    assert!(h.calls().is_empty());
}

#[test]
fn without_a_microphone_the_clip_records_silence() {
    let mut h = FakeClip::new(0x1005);
    prepare(&mut h, "gone-mic", true, 1280, 720);
    h.calls();
    let g = h.rust.mic_gen;
    mic_opened(&mut h, g, None);
    assert_eq!(h.calls(), ["opening false"]);
    assert!(h.device.is_empty());
    assert_eq!(h.rust.mic_key, None);
    // The encoder finds no microphone for the item.
    assert_eq!(take(0x1005, 8).0, -1);
}

#[test]
fn stop_and_release_close_the_microphone() {
    let mut h = FakeClip::new(0x1006);
    prepare(&mut h, "mic-a", true, 1280, 720);
    let (m, _samples, closed) = mic();
    let g = h.rust.mic_gen;
    mic_opened(&mut h, g, Some((m, "mic-a-id".into())));
    h.calls();

    stop(&mut h);
    // The rest of the sound goes in first.
    assert_eq!(h.calls(), ["stop", "device \"\""]);
    assert!(closed.load(Ordering::SeqCst));
    assert!(!kept(0x1006));
    assert_eq!(h.rust.recording, Some(0x1006), "kept until release");

    release(&mut h);
    assert_eq!(h.calls(), ["release"], "nothing else changes");
    assert_eq!(h.rust.recording, None);
}

#[test]
fn start_and_resume_drop_the_samples_kept_so_far() {
    let mut h = FakeClip::new(0x1007);
    prepare(&mut h, "mic-a", true, 1280, 720);
    let (m, samples, _closed) = mic();
    let g = h.rust.mic_gen;
    mic_opened(&mut h, g, Some((m, "mic-a-id".into())));
    h.calls();

    samples.lock().unwrap().push(&[5; 100]);
    assert!(start(&mut h, c"/home/u/Videos/clip.mp4"));
    assert_eq!(h.calls(), ["start /home/u/Videos/clip.mp4"]);
    assert!(samples.lock().unwrap().queue.is_empty());

    samples.lock().unwrap().push(&[6; 10]);
    h.pause_recording();
    assert_eq!(samples.lock().unwrap().queue.len(), 10, "pause keeps them");
    resume(&mut h);
    assert_eq!(h.calls(), ["pause", "resume"]);
    assert!(samples.lock().unwrap().queue.is_empty());

    h.ok = false;
    assert!(!start(&mut h, c"/home/u/Videos/clip.mp4"), "C++ refused");
    release(&mut h);
}

#[test]
fn the_encoder_gets_silence_for_dropped_samples_then_the_samples() {
    let key = 0x1008;
    let (m, samples, _closed) = mic();
    clip_mics().insert(key, m);
    {
        let mut s = samples.lock().unwrap();
        s.push(&vec![7; CLIP_AUDIO_KEEP]);
        // Three more than are kept: the three oldest go.
        s.push(&[1, 2, 3]);
        assert_eq!(s.dropped, 3);
    }
    let (n, out) = take(key, 5);
    assert_eq!(n, 5);
    assert_eq!(out, [0, 0, 0, 7, 7]);

    let (n, out) = take(key, CLIP_AUDIO_KEEP);
    assert_eq!(n as usize, CLIP_AUDIO_KEEP - 2);
    assert_eq!(&out[n as usize - 4..n as usize], [7, 1, 2, 3]);
    assert_eq!(out[n as usize], -1, "nothing past what there was");

    // An empty buffer, or none, takes nothing.
    samples.lock().unwrap().push(&[9; 4]);
    assert_eq!(take(key, 0).0, 0);
    // SAFETY: a null buffer is refused before it is read.
    let n = unsafe { ost_clip_frames_take_audio(key as *mut _, std::ptr::null_mut(), 4) };
    assert_eq!(n, 0);
    // SAFETY: a negative size is refused before the buffer is read.
    let n = unsafe { ost_clip_frames_take_audio(key as *mut _, [0i16; 4].as_mut_ptr(), -4) };
    assert_eq!(n, 0);
    assert_eq!(take(key, 4), (4, vec![9; 4]));

    clip_mics().remove(&key);
    assert_eq!(take(key, 4).0, -1);
}
