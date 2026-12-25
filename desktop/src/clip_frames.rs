// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! `ClipFrames`: records a video clip from what the recorder's picture
//! shows (src/clipframes.cpp), as Teams' recorder records its canvas. A
//! QML item placed inside the picture item it records.
//!
//! The clip's sound comes from one microphone only: the one picked in the
//! recorder, else OST_MIC_DEVICE's, else the one chosen in Settings >
//! Devices (the system default only when nothing names one). With the
//! microphone off no microphone is opened and the clip's sound is silence.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QtQuick/QQuickItem>);
        type QQuickItem;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[base = QQuickItem]
        /// The unique id of the microphone the clip records from (as
        /// `backend.audioDevices()` lists it; "" when none is open).
        #[qproperty(QString, mic_device)]
        /// The microphone is still opening (after prepare, on a worker):
        /// start recording once it is false, or the clip's start is silent.
        #[qproperty(bool, mic_opening)]
        type ClipFrames = super::ClipFramesRust;
    }

    unsafe extern "RustQt" {
        /// Get ready to record the parent item at `width` x `height` with
        /// microphone `mic_id` (a unique id `backend.audioDevices()` lists;
        /// "" for the one chosen for this device) if `mic_on`, else silence
        /// (no microphone is opened). The microphone opens now, on a worker
        /// (finding one can take seconds: review H-4), so the clip's first
        /// moments have sound; `mic_device` names it once it is open.
        #[qinvokable]
        fn prepare(
            self: Pin<&mut ClipFrames>,
            mic_id: &QString,
            mic_on: bool,
            width: i32,
            height: i32,
        ) -> bool;
        /// Start recording to `path` (a local file), after prepare.
        #[qinvokable]
        fn start(self: Pin<&mut ClipFrames>, path: &QString) -> bool;
        #[qinvokable]
        fn pause(self: Pin<&mut ClipFrames>);
        #[qinvokable]
        fn resume(self: Pin<&mut ClipFrames>);
        /// Stop; `stopped` follows once the file is complete.
        #[qinvokable]
        fn stop(self: Pin<&mut ClipFrames>);
        /// Let the finished (or abandoned) recording go.
        #[qinvokable]
        fn release(self: Pin<&mut ClipFrames>);

        /// The time recorded so far (paused time excluded).
        #[qsignal]
        fn recorded(self: Pin<&mut ClipFrames>, ms: i64);
        /// The recording is complete in `path`.
        #[qsignal]
        fn stopped(self: Pin<&mut ClipFrames>, path: QString);
        #[qsignal]
        fn failed(self: Pin<&mut ClipFrames>, message: QString);
    }

    impl cxx_qt::Constructor<()> for ClipFrames {}
    impl cxx_qt::Threading for ClipFrames {}
}

use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use std::collections::{HashMap, VecDeque};
use std::ffi::{CStr, CString};
use std::sync::{Arc, LazyLock, Mutex};
use teams_cli::calling::audio::{ChosenMicCapture, MicChoice};

#[derive(Default)]
pub struct ClipFramesRust {
    mic_device: QString,
    mic_opening: bool,
    /// Where its open microphone is kept in CLIP_MICS.
    mic_key: Option<usize>,
    /// Counts prepares and closes: a microphone that finishes opening
    /// after the next one (or after release) is dropped.
    mic_gen: u64,
    /// The key clipframes.cpp holds a recording under (this item's
    /// address), from prepare until release: an item that goes without
    /// release releases it as it goes, so no recording outlives the item
    /// and calls back into it.
    recording: Option<usize>,
}

/// The clip's sound: mono 16-bit at this rate.
const CLIP_AUDIO_RATE: u32 = 48_000;
/// The microphone's samples kept for the encoder at most (3 s: the GUI
/// thread can stall a second or more while the encoder starts); older ones
/// go, and come back as silence in their place.
const CLIP_AUDIO_KEEP: usize = CLIP_AUDIO_RATE as usize * 3;

/// A clip's open microphone and the samples it gave that the encoder
/// hasn't taken.
struct ClipMic {
    /// The microphone, open while it is kept.
    _capture: Box<dyn Send>,
    samples: Arc<Mutex<Samples>>,
}

/// The microphone's samples waiting for the encoder, and how many older
/// ones were let go (the encoder fell behind): those go in as silence in
/// their place, so the rest keeps its time.
#[derive(Default)]
struct Samples {
    queue: VecDeque<i16>,
    dropped: usize,
}

impl Samples {
    fn push(&mut self, block: &[i16]) {
        self.queue.extend(block.iter().copied());
        let over = self.queue.len().saturating_sub(CLIP_AUDIO_KEEP);
        self.queue.drain(..over);
        self.dropped += over;
    }

    /// Fill the front of `out`: silence for dropped samples first, then
    /// the samples; how many were filled.
    fn take(&mut self, out: &mut [i16]) -> usize {
        let gap = self.dropped.min(out.len());
        out[..gap].fill(0);
        self.dropped -= gap;
        let n = self.queue.len().min(out.len() - gap);
        for (d, s) in out[gap..gap + n].iter_mut().zip(self.queue.drain(..n)) {
            *d = s;
        }
        gap + n
    }

    fn clear(&mut self) {
        self.queue.clear();
        self.dropped = 0;
    }
}

/// The open microphones, by the ClipFrames item recording with them.
static CLIP_MICS: LazyLock<Mutex<HashMap<usize, ClipMic>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn clip_mics() -> std::sync::MutexGuard<'static, HashMap<usize, ClipMic>> {
    CLIP_MICS.lock().unwrap_or_else(|e| e.into_inner())
}

/// The microphones a clip may record from, in order: the one `picked` in
/// the recorder (by its unique id), then OST_MIC_DEVICE's (`env`: this instance's
/// microphone, as calls use it, since the settings file is shared between
/// instances), else the one chosen in Settings > Devices (`settings`).
/// The system default is a choice only when neither names a device.
fn mic_candidates(picked: &str, env: Option<&str>, settings: Option<&str>) -> Vec<MicChoice> {
    let named = |v: Option<&str>| {
        v.map(str::trim)
            .filter(|v| !v.is_empty() && *v != "default")
            .map(str::to_string)
    };
    let mut list = Vec::new();
    if let Some(p) = named(Some(picked)) {
        list.push(MicChoice::Device(p));
    }
    match named(env).or_else(|| named(settings)) {
        Some(n) => list.push(MicChoice::Named(n)),
        None => list.push(MicChoice::SystemDefault),
    }
    list
}

/// With the microphone on, open the first of `candidates` that opens,
/// with `open`; with it off, nothing (`open` isn't called).
fn open_clip_mic<T>(
    mic_on: bool,
    candidates: impl FnOnce() -> Vec<MicChoice>,
    open: impl FnMut(&MicChoice) -> Option<T>,
) -> Option<T> {
    if !mic_on {
        return None;
    }
    candidates().iter().find_map(open)
}

/// The clip's microphone for `picked` (see `mic_candidates`) if `mic_on`.
fn open_mic(mic_on: bool, picked: &str) -> Option<(ClipMic, String)> {
    let candidates = || {
        let env = std::env::var("OST_MIC_DEVICE").ok();
        let settings = crate::backend::load_settings();
        let chosen = settings.get("micDevice").and_then(|v| v.as_str());
        mic_candidates(picked, env.as_deref(), chosen)
    };
    open_clip_mic(mic_on, candidates, |choice| {
        let samples = Arc::new(Mutex::new(Samples::default()));
        let sink = samples.clone();
        let capture = ChosenMicCapture::open(choice, CLIP_AUDIO_RATE, move |block| {
            sink.lock().unwrap_or_else(|e| e.into_inner()).push(block);
        })?;
        let id = capture.id().to_string();
        Some((
            ClipMic {
                _capture: Box::new(capture),
                samples,
            },
            id,
        ))
    })
}

/// Drop the samples the microphone gave so far (before recording starts,
/// and while it was paused).
fn clear_samples(key: usize) {
    if let Some(m) = clip_mics().get(&key) {
        m.samples.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

impl cxx_qt::Constructor<()> for qobject::ClipFrames {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = ();

    fn route_arguments(_: ()) -> ((), (), ()) {
        ((), (), ())
    }

    fn new(_: ()) -> ClipFramesRust {
        ClipFramesRust::default()
    }
}

unsafe extern "C" {
    fn ost_clip_frames_prepare(
        helper: *mut core::ffi::c_void,
        audio_rate: i32,
        width: i32,
        height: i32,
    ) -> bool;
    fn ost_clip_frames_start(
        helper: *mut core::ffi::c_void,
        path: *const core::ffi::c_char,
    ) -> bool;
    fn ost_clip_frames_pause(helper: *mut core::ffi::c_void);
    fn ost_clip_frames_resume(helper: *mut core::ffi::c_void);
    fn ost_clip_frames_stop(helper: *mut core::ffi::c_void);
    fn ost_clip_frames_release(helper: *mut core::ffi::c_void);
}

/// The item for clipframes.cpp: a QQuickItem * there, a key in its
/// recordings, and handed back to the callbacks below as this ClipFrames.
fn helper(item: Pin<&mut qobject::ClipFrames>) -> *mut core::ffi::c_void {
    crate::ffi::item_ptr::<_, qobject::QQuickItem>(item)
}

fn c(s: &QString) -> CString {
    CString::new(s.to_string().replace('\0', "")).unwrap_or_default()
}

/// What a ClipFrames item does through Qt and clipframes.cpp: its
/// properties, its recording there, and opening its microphone on a worker.
trait ClipHost {
    /// The item's key: its address, as clipframes.cpp and CLIP_MICS know it.
    fn key(&mut self) -> usize;
    fn state(&mut self) -> &mut ClipFramesRust;
    fn mic_opening(&self) -> bool;
    fn set_mic_opening(&mut self, opening: bool);
    fn mic_device_empty(&self) -> bool;
    fn set_mic_device(&mut self, id: &str);
    /// clipframes.cpp's prepare, start, pause, resume, stop and release.
    fn prepare_recording(&mut self, audio_rate: i32, width: i32, height: i32) -> bool;
    fn start_recording(&mut self, path: &CStr) -> bool;
    fn pause_recording(&mut self);
    fn resume_recording(&mut self);
    fn stop_recording(&mut self);
    fn release_recording(&mut self);
    /// Open the microphone `picked` on a worker, then hand it to
    /// [`mic_opened`] on the GUI thread with `generation`.
    fn open_mic_later(&mut self, generation: u64, picked: String);
}

/// The live item on the GUI thread.
struct QtClip<'a>(Pin<&'a mut qobject::ClipFrames>);

impl ClipHost for QtClip<'_> {
    fn key(&mut self) -> usize {
        helper(self.0.as_mut()) as usize
    }
    fn state(&mut self) -> &mut ClipFramesRust {
        self.0.as_mut().rust_mut().get_mut()
    }
    fn mic_opening(&self) -> bool {
        *self.0.mic_opening()
    }
    fn set_mic_opening(&mut self, opening: bool) {
        self.0.as_mut().set_mic_opening(opening);
    }
    fn mic_device_empty(&self) -> bool {
        self.0.mic_device().is_empty()
    }
    fn set_mic_device(&mut self, id: &str) {
        self.0.as_mut().set_mic_device(QString::from(id));
    }
    fn prepare_recording(&mut self, audio_rate: i32, width: i32, height: i32) -> bool {
        // SAFETY: the live item on the GUI thread (QML calls this); C++
        // keys its recording by the pointer until release, which QML calls
        // before the item goes (and the item's Drop path cannot skip: the
        // recording's QObjects are parented to nothing else that outlives
        // it). No callback runs inside the call (they are queued).
        unsafe { ost_clip_frames_prepare(helper(self.0.as_mut()), audio_rate, width, height) }
    }
    fn start_recording(&mut self, path: &CStr) -> bool {
        // SAFETY: as in prepare; `path` is NUL-terminated and outlives the
        // call (C++ copies it into a QUrl).
        unsafe { ost_clip_frames_start(helper(self.0.as_mut()), path.as_ptr()) }
    }
    fn pause_recording(&mut self) {
        // SAFETY: as in prepare (an unknown item is ignored by C++).
        unsafe { ost_clip_frames_pause(helper(self.0.as_mut())) }
    }
    fn resume_recording(&mut self) {
        // SAFETY: as in prepare.
        unsafe { ost_clip_frames_resume(helper(self.0.as_mut())) }
    }
    fn stop_recording(&mut self) {
        // SAFETY: as in prepare; the stopped signal it leads to is queued,
        // so ost_clip_frames_stopped can't run while `self` is borrowed.
        unsafe { ost_clip_frames_stop(helper(self.0.as_mut())) }
    }
    fn release_recording(&mut self) {
        // SAFETY: as in prepare; C++ deletes the recording (and with it the
        // queued callbacks, whose context object it owns).
        unsafe { ost_clip_frames_release(helper(self.0.as_mut())) }
    }
    fn open_mic_later(&mut self, generation: u64, picked: String) {
        let qt = self.0.qt_thread();
        crate::backend::runtime().spawn_blocking(move || {
            let opened = open_mic(true, &picked);
            let _ = qt.queue(move |this| mic_opened(&mut QtClip(this), generation, opened));
        });
    }
}

impl qobject::ClipFrames {
    pub fn prepare(
        self: Pin<&mut Self>,
        mic_id: &QString,
        mic_on: bool,
        width: i32,
        height: i32,
    ) -> bool {
        prepare(
            &mut QtClip(self),
            &mic_id.to_string(),
            mic_on,
            width,
            height,
        )
    }
    pub fn start(self: Pin<&mut Self>, path: &QString) -> bool {
        start(&mut QtClip(self), &c(path))
    }
    pub fn pause(self: Pin<&mut Self>) {
        QtClip(self).pause_recording();
    }
    pub fn resume(self: Pin<&mut Self>) {
        resume(&mut QtClip(self));
    }
    pub fn stop(self: Pin<&mut Self>) {
        stop(&mut QtClip(self));
    }
    pub fn release(self: Pin<&mut Self>) {
        release(&mut QtClip(self));
    }
}

fn prepare(h: &mut impl ClipHost, mic_id: &str, mic_on: bool, width: i32, height: i32) -> bool {
    close_mic(h);
    if !h.prepare_recording(CLIP_AUDIO_RATE as i32, width, height) {
        return false;
    }
    let key = h.key();
    h.state().recording = Some(key);
    if !mic_on {
        return true;
    }
    // Until the microphone is open the clip would record silence
    // (ost_clip_frames_take_audio finds no microphone): the recorder
    // waits for mic_opening to clear before it starts.
    h.set_mic_opening(true);
    let generation = h.state().mic_gen;
    h.open_mic_later(generation, mic_id.to_string());
    true
}

/// The microphone opened for the prepare numbered `generation` (`None`:
/// none would open).
fn mic_opened(h: &mut impl ClipHost, generation: u64, opened: Option<(ClipMic, String)>) {
    if h.state().mic_gen != generation {
        // Prepared again or released meanwhile: dropped here.
        return;
    }
    h.set_mic_opening(false);
    match opened {
        Some((mic, id)) => {
            let key = h.key();
            clip_mics().insert(key, mic);
            h.state().mic_key = Some(key);
            h.set_mic_device(&id);
        }
        None => {
            tracing::warn!("The clip's microphone isn't there; recording silence")
        }
    }
}

fn start(h: &mut impl ClipHost, path: &CStr) -> bool {
    clear_samples(h.key());
    h.start_recording(path)
}

fn resume(h: &mut impl ClipHost) {
    clear_samples(h.key());
    h.resume_recording();
}

fn stop(h: &mut impl ClipHost) {
    h.stop_recording();
    // The rest of the sound went in on stop: the microphone closes.
    close_mic(h);
}

fn release(h: &mut impl ClipHost) {
    close_mic(h);
    h.state().recording = None;
    h.release_recording();
}

fn close_mic(h: &mut impl ClipHost) {
    let key = h.key();
    clip_mics().remove(&key);
    h.state().mic_key = None;
    // A microphone still opening for the last prepare isn't wanted.
    let generation = h.state().mic_gen.wrapping_add(1);
    h.state().mic_gen = generation;
    if h.mic_opening() {
        h.set_mic_opening(false);
    }
    if !h.mic_device_empty() {
        h.set_mic_device("");
    }
}

/// The clip microphone's samples for clipframes.cpp (see its declaration).
///
/// # Safety
/// `out` is null or points to `max` writable i16 samples, not otherwise
/// borrowed during the call. `helper` is only a key (never dereferenced).
#[unsafe(no_mangle)]
unsafe extern "C" fn ost_clip_frames_take_audio(
    helper: *mut core::ffi::c_void,
    out: *mut i16,
    max: i64,
) -> i64 {
    crate::ffi::guard("ost_clip_frames_take_audio", 0, || {
        let mics = clip_mics();
        let Some(mic) = mics.get(&(helper as usize)) else {
            return -1;
        };
        let Ok(max) = usize::try_from(max) else {
            return 0;
        };
        if out.is_null() || max == 0 {
            return 0;
        }
        // SAFETY: the caller's contract: `out` has room for `max` samples,
        // exclusively ours for the call (clipframes.cpp's QAudioBuffer).
        let dst = unsafe { std::slice::from_raw_parts_mut(out, max) };
        let n = mic
            .samples
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take(dst);
        n as i64
    })
}

/// The item a recording calls back into.
///
/// # Safety
/// `helper` is the non-null pointer the item gave ost_clip_frames_prepare
/// (`helper()`), and the item is alive: its recording, whose ticker is the
/// context object of every callback, is deleted by release and at the
/// latest by the item's Drop (ClipFramesRust::drop), which takes the queued
/// calls with it. The caller is on the GUI thread, called from the event
/// loop (the connections are queued), never from inside a call this item
/// made into C++, so no other `&mut` to the item is live.
unsafe fn item<'a>(helper: *mut core::ffi::c_void) -> Pin<&'a mut qobject::ClipFrames> {
    // SAFETY: the contract above: a live, unaliased ClipFrames that C++
    // owns and never moves (QObjects are not moved).
    unsafe { Pin::new_unchecked(&mut *(helper as *mut qobject::ClipFrames)) }
}

/// A C string from clipframes.cpp, as text.
///
/// # Safety
/// `p` is null or a NUL-terminated string alive for the call.
unsafe fn text(p: *const core::ffi::c_char) -> Option<QString> {
    // SAFETY: the contract above.
    (!p.is_null()).then(|| QString::from(unsafe { CStr::from_ptr(p) }.to_string_lossy().as_ref()))
}

/// # Safety
/// As for [`item`] (`helper` may be null: ignored).
#[unsafe(no_mangle)]
unsafe extern "C" fn ost_clip_frames_recorded(helper: *mut core::ffi::c_void, ms: i64) {
    crate::ffi::guard("ost_clip_frames_recorded", (), || {
        if !helper.is_null() {
            // SAFETY: the caller's contract, as for `item`.
            unsafe { item(helper) }.recorded(ms);
        }
    })
}

/// # Safety
/// As for [`item`] (`helper` may be null: ignored); `path` as for [`text`].
#[unsafe(no_mangle)]
unsafe extern "C" fn ost_clip_frames_stopped(
    helper: *mut core::ffi::c_void,
    path: *const core::ffi::c_char,
) {
    crate::ffi::guard("ost_clip_frames_stopped", (), || {
        // SAFETY: the caller's contract for `path`.
        let Some(p) = (unsafe { text(path) }) else {
            return;
        };
        if !helper.is_null() {
            // SAFETY: the caller's contract, as for `item`.
            unsafe { item(helper) }.stopped(p);
        }
    })
}

/// # Safety
/// As for [`item`] (`helper` may be null: ignored); `message` as for
/// [`text`].
#[unsafe(no_mangle)]
unsafe extern "C" fn ost_clip_frames_failed(
    helper: *mut core::ffi::c_void,
    message: *const core::ffi::c_char,
) {
    crate::ffi::guard("ost_clip_frames_failed", (), || {
        // SAFETY: the caller's contract for `message`.
        let Some(m) = (unsafe { text(message) }) else {
            return;
        };
        if !helper.is_null() {
            // SAFETY: the caller's contract, as for `item`.
            unsafe { item(helper) }.failed(m);
        }
    })
}

impl Drop for ClipFramesRust {
    fn drop(&mut self) {
        // A recorder that goes without release closes its microphone.
        if let Some(key) = self.mic_key.take() {
            clip_mics().remove(&key);
        }
        // And its recording, whose queued callbacks would otherwise reach
        // the freed item (QML releases in Component.onDestruction, but an
        // item can go without it, e.g. with its window).
        if let Some(key) = self.recording.take() {
            // SAFETY: Drop runs in the C++ item's destructor on the GUI
            // thread; release only looks the key up in clipframes.cpp's
            // map and deletes that recording, without touching the item.
            unsafe { ost_clip_frames_release(key as *mut core::ffi::c_void) }
        }
    }
}

#[cfg(test)]
#[path = "clip_frames_item_tests.rs"]
mod item_tests;

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn named(n: &str) -> MicChoice {
        MicChoice::Named(n.to_string())
    }

    fn device(id: &str) -> MicChoice {
        MicChoice::Device(id.to_string())
    }

    #[test]
    fn picked_microphone_comes_first() {
        // The recorder's pick is a unique device id (two microphones can
        // share a name); the others are names.
        assert_eq!(
            mic_candidates("ost_vmic", Some("ost_env_mic"), Some("Built-in Audio")),
            vec![device("ost_vmic"), named("ost_env_mic")]
        );
        assert_eq!(
            mic_candidates("ost_vmic", None, Some("Built-in Audio")),
            vec![device("ost_vmic"), named("Built-in Audio")]
        );
        assert_eq!(
            mic_candidates("ost_vmic", None, None),
            vec![device("ost_vmic"), MicChoice::SystemDefault]
        );
    }

    #[test]
    fn instance_microphone_wins_over_shared_settings() {
        // OST_MIC_DEVICE pins this instance's microphone: the settings file
        // other instances share (which may name the laptop's own) is not
        // tried, and neither is the system default.
        assert_eq!(
            mic_candidates("", Some("ost_env_mic"), Some("Built-in Audio")),
            vec![named("ost_env_mic")]
        );
        assert_eq!(
            mic_candidates("", Some("ost_env_mic"), None),
            vec![named("ost_env_mic")]
        );
    }

    #[test]
    fn settings_microphone_without_a_pick() {
        assert_eq!(
            mic_candidates("", None, Some("USB Headset")),
            vec![named("USB Headset")]
        );
        assert_eq!(
            mic_candidates("", Some(""), Some("USB Headset")),
            vec![named("USB Headset")]
        );
    }

    #[test]
    fn system_default_only_when_nothing_names_a_microphone() {
        assert_eq!(
            mic_candidates("", None, None),
            vec![MicChoice::SystemDefault]
        );
        assert_eq!(
            mic_candidates("", None, Some("default")),
            vec![MicChoice::SystemDefault]
        );
        assert_eq!(
            mic_candidates(" ", Some(""), Some("")),
            vec![MicChoice::SystemDefault]
        );
    }

    #[test]
    fn microphone_off_opens_nothing() {
        let tried = RefCell::new(Vec::new());
        let opened: Option<MicChoice> = open_clip_mic(
            false,
            || panic!("no microphone is looked up with the microphone off"),
            |c| {
                tried.borrow_mut().push(c.clone());
                Some(c.clone())
            },
        );
        assert_eq!(opened, None);
        assert!(tried.borrow().is_empty());
    }

    #[test]
    fn chosen_microphone_is_the_one_opened() {
        // Every device opens: the first choice is used and nothing else is
        // opened.
        let tried = RefCell::new(Vec::new());
        let opened = open_clip_mic(
            true,
            || mic_candidates("ost_vmic", Some("ost_env_mic"), Some("Built-in Audio")),
            |c| {
                tried.borrow_mut().push(c.clone());
                Some(c.clone())
            },
        );
        assert_eq!(opened, Some(device("ost_vmic")));
        assert_eq!(*tried.borrow(), vec![device("ost_vmic")]);
    }

    #[test]
    fn missing_microphone_falls_back_only_to_chosen_ones() {
        // The recorder's pick is gone: the instance's microphone is used.
        let tried = RefCell::new(Vec::new());
        let opened = open_clip_mic(
            true,
            || mic_candidates("gone", Some("ost_env_mic"), Some("Built-in Audio")),
            |c| {
                tried.borrow_mut().push(c.clone());
                (*c != device("gone")).then(|| c.clone())
            },
        );
        assert_eq!(opened, Some(named("ost_env_mic")));
        // Every chosen device is gone: nothing opens (silence), and neither
        // the settings' device nor the system default is tried.
        tried.borrow_mut().clear();
        let opened: Option<MicChoice> = open_clip_mic(
            true,
            || mic_candidates("gone", Some("also_gone"), Some("Built-in Audio")),
            |c| {
                tried.borrow_mut().push(c.clone());
                None
            },
        );
        assert_eq!(opened, None);
        assert_eq!(*tried.borrow(), vec![device("gone"), named("also_gone")]);
    }

    #[test]
    fn recorder_never_opens_a_qt_microphone() {
        // The clip's sound goes in as buffers; a QAudioInput (which opens
        // the system's microphone even when muted) must not come back.
        let src = include_str!("clipframes.cpp");
        let code: String = src
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !code.contains("QAudioInput"),
            "clipframes.cpp uses QAudioInput"
        );
        assert!(
            !code.contains("QMediaDevices"),
            "clipframes.cpp picks Qt devices"
        );
        assert!(code.contains("setAudioBufferInput"));
    }

    #[test]
    fn samples_go_in_whole_and_in_order() {
        let mut s = Samples::default();
        s.push(&[1, 2, 3]);
        let mut out = [9i16; 2];
        assert_eq!(s.take(&mut out), 2);
        assert_eq!(out, [1, 2]);
        // Fewer than asked for: the rest is left for the caller (silence).
        let mut out = [9i16; 4];
        assert_eq!(s.take(&mut out), 1);
        assert_eq!(out, [3, 9, 9, 9]);
    }

    #[test]
    fn dropped_samples_keep_the_rest_in_time() {
        // The encoder fell behind by more than the samples kept: the
        // samples let go come back as silence in their place, so what's
        // kept isn't moved earlier (out of step with the picture).
        let mut s = Samples::default();
        let kept = [7i16; CLIP_AUDIO_KEEP];
        s.push(&[5; 100]);
        s.push(&kept);
        assert_eq!(s.dropped, 100);
        let mut out = [1i16; 150];
        assert_eq!(s.take(&mut out), 150);
        assert!(out[..100].iter().all(|&x| x == 0));
        assert!(out[100..].iter().all(|&x| x == 7));
        assert_eq!(s.dropped, 0);
        assert_eq!(s.queue.len(), CLIP_AUDIO_KEEP - 50);
        // A gap longer than one take carries on into the next.
        s.clear();
        s.push(&[3; 1000]);
        s.push(&kept);
        let mut out = [1i16; 10];
        assert_eq!(s.take(&mut out), 10);
        assert!(out.iter().all(|&x| x == 0));
        assert_eq!(s.dropped, 990);
    }

    #[test]
    fn taking_audio_without_a_microphone_means_silence() {
        let mut buf = [7i16; 4];
        let key = 0x7e57_0001usize;
        // SAFETY: `buf` has room for 4 samples; the key is never followed.
        let n = unsafe {
            ost_clip_frames_take_audio(key as *mut core::ffi::c_void, buf.as_mut_ptr(), 4)
        };
        assert_eq!(n, -1);
        assert_eq!(buf, [7; 4]);
    }
}
