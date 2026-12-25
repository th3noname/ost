// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Style my room's generation (Teams' "Decorate your background",
//! TASK-0778), as measured in Teams 26334.1708 on 2026-12-22: "Generate
//! backgrounds" takes one still picture of your camera and sends it, with
//! the theme, in `styleMyRoomGenerationInParallel` calls at once
//! (teams_cli::api::style_my_room); each answers one background picture.
//!
//! Nothing is taken or sent before that button: the still is asked of the
//! camera only by [`generate`] (webrtc_video's numbered still request,
//! handed back to that request only and dropped when it gives up), and is
//! kept in memory only, as the JPEG the calls send. The pictures that come
//! back are shown from memory too (the frames store, keys
//! `style-my-room-<n>`), until Clear or the view closes; a request whose
//! view closed before its answer came ([`cancel`]) drops its pictures as
//! they come ([`settle`]).
//!
//! "Apply and save background" ([`save`]) keeps the chosen picture on this
//! device only, as Teams does (measured 2026-12-24: no call is made; Teams
//! moves the picture from its Temp folder to `Style My Room\Generated` and
//! forgets the other one). OST keeps it with your own backgrounds
//! (video_effects::uploads_dir), owner-only, under a name of its own (a new
//! uuid; nothing from the service's answer), with its theme beside it.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use teams_cli::api::style_my_room as api;
use teams_cli::calling::frames;
use teams_cli::calling::webrtc_video::{ask_still, drop_still, take_still as taken_still};

/// Teams' chips in its order, by `styleMyRoomMoodIdI18nKeyMap` key, with
/// Teams' own moodIds for when ECS sends no map. (Its map also has
/// hearts, which Teams 26334 doesn't offer as a chip.)
pub const THEMES: [(&str, &str); 5] = [
    ("clean_up", "9a8a22c4-504b-4b87-ba18-6f3ebfdfb566"),
    ("fancy", "0872e36a-410c-44f6-940e-12b64e46c467"),
    ("greenhouse", "44cfd039-4938-4837-b7a8-ce75b8b6451e"),
    ("celebration", "95c786dc-cd58-45cc-b687-c8ebdcf6c549"),
    ("surprise", "7116570b-c010-4079-8f9d-09d5309e9cb4"),
];

/// ECS `styleMyRoomGenerationLimit`'s default: backgrounds a day.
pub const GENERATION_LIMIT: u64 = 100;
/// ECS `styleMyRoomStorageLimit`'s default: saved backgrounds a device.
pub const STORAGE_LIMIT: u64 = 200;
/// ECS `styleMyRoomGenerationInParallel`'s default.
pub const PARALLEL: u64 = 2;
/// The size Teams' service answers with (its returned pictures were
/// 896 x 512): the harness's drawn results are made at it.
#[cfg(feature = "test-harness")]
pub const ANSWER_SIZE: (i32, i32) = (896, 512);
/// The still's size, the camera picture scaled to cover it: Teams sent
/// 1280 x 720 (2026-12-24, testpc2; 61,736 bytes, its JPEG quality not
/// known).
pub const STILL_SIZE: (i32, i32) = (1280, 720);
/// How long the camera may take to give the still (it may be opening:
/// the pane starts its preview when your camera is off).
const STILL_WAIT: Duration = Duration::from_secs(5);

/// "Generate backgrounds" pressed (each [`generate`]): the harness checks
/// that opening the view or choosing a theme doesn't count here.
static ASKS: AtomicU32 = AtomicU32::new(0);
/// Stills taken of the camera.
static STILLS: AtomicU32 = AtomicU32::new(0);
/// Calls built.
static REQUESTS: AtomicU32 = AtomicU32::new(0);
/// The next result's frame key number.
static NEXT: AtomicU64 = AtomicU64::new(1);
/// The next request's tag number (one count for every view: the pre-join's
/// and the meeting's).
static NEXT_TAG: AtomicU64 = AtomicU64::new(1);
/// The next Apply and save's tag number.
static NEXT_SAVE: AtomicU64 = AtomicU64::new(1);
/// The requests not answered yet, by tag: whether their view closed.
static OPEN: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

fn open_requests<R>(f: impl FnOnce(&mut HashMap<String, bool>) -> R) -> R {
    let mut g = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(HashMap::new))
}

/// A new request's tag, unique in the process (`eventsReply`'s id).
pub fn new_tag() -> String {
    let tag = format!("styleMyRoom:{}", NEXT_TAG.fetch_add(1, Ordering::SeqCst));
    open_requests(|m| m.insert(tag.clone(), false));
    tag
}

/// An Apply and save's tag, unique in the process (`eventsReply`'s id).
pub fn new_save_tag() -> String {
    format!(
        "styleMyRoomSave:{}",
        NEXT_SAVE.fetch_add(1, Ordering::SeqCst)
    )
}

/// The view that sent `tag` closed: its answer's pictures are dropped as
/// they come.
pub fn cancel(tag: &str) {
    open_requests(|m| {
        if let Some(c) = m.get_mut(tag) {
            *c = true;
        }
    });
}

/// `tag`'s answer, for its view: `None` (its pictures forgotten) when the
/// view closed first.
pub fn settle(
    tag: &str,
    out: Result<Vec<String>, Failure>,
) -> Option<Result<Vec<String>, Failure>> {
    if open_requests(|m| m.remove(tag)).unwrap_or(false) {
        if let Ok(keys) = &out {
            clear(keys);
        }
        return None;
    }
    Some(out)
}

unsafe extern "C" {
    // vfxpicture.cpp: the RGBA picture, cut to cover out_w x out_h, as a
    // JPEG handed to `sink` (in memory, no file).
    fn ost_still_to_jpeg(
        rgba: *const u8,
        width: i32,
        height: i32,
        out_w: i32,
        out_h: i32,
        quality: i32,
        ctx: *mut std::ffi::c_void,
        sink: unsafe extern "C" fn(*mut std::ffi::c_void, *const u8, usize),
    ) -> bool;
}

/// ECS Calling's number `key`, within 1..=`max`, else `default`.
fn ecs_number(key: &str, default: u64, max: u64) -> u64 {
    teams_cli::api::ecs::setting("calling", key)
        .and_then(|v| v.as_u64().or_else(|| v.as_str()?.trim().parse().ok()))
        .filter(|n| (1..=max).contains(n))
        .unwrap_or(default)
}

pub fn generation_limit() -> u64 {
    ecs_number("styleMyRoomGenerationLimit", GENERATION_LIMIT, 10_000)
}

pub fn storage_limit() -> u64 {
    ecs_number("styleMyRoomStorageLimit", STORAGE_LIMIT, 10_000)
}

pub fn parallel() -> u64 {
    ecs_number("styleMyRoomGenerationInParallel", PARALLEL, 4)
}

/// The theme `key`'s moodId: ECS's map, else Teams' own.
pub fn mood_id(key: &str) -> Option<String> {
    let from_ecs = teams_cli::api::ecs::setting("calling", "styleMyRoomMoodIdI18nKeyMap")
        .and_then(|v| mood_from_map(&v, key));
    from_ecs.or_else(|| {
        THEMES
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, m)| m.to_string())
    })
}

/// `key`'s moodId in ECS's `[{moodId, i18nKey: "calling_style_my_room_mood_<key>"}]`.
fn mood_from_map(map: &serde_json::Value, key: &str) -> Option<String> {
    let want = format!("calling_style_my_room_mood_{key}");
    map.as_array()?
        .iter()
        .find(|e| e.get("i18nKey").and_then(|k| k.as_str()) == Some(want.as_str()))?
        .get("moodId")?
        .as_str()
        .filter(|m| uuid::Uuid::parse_str(m).is_ok())
        .map(str::to_string)
}

/// Where today's count of generated backgrounds is kept.
fn count_path() -> std::path::PathBuf {
    crate::video_effects::uploads_dir()
        .parent()
        .map(|p| p.join("style-my-room.json"))
        .unwrap_or_else(|| std::env::temp_dir().join("ost-style-my-room.json"))
}

/// Today (UTC days since 1970).
fn today() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400)
}

/// Backgrounds generated on `day` per the count file's `text`.
fn count_on(text: &str, day: u64) -> u64 {
    let v: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    if v.get("day").and_then(|d| d.as_u64()) == Some(day) {
        v.get("generated").and_then(|g| g.as_u64()).unwrap_or(0)
    } else {
        0
    }
}

/// Backgrounds generated today.
pub fn generated_today() -> u64 {
    count_on(
        &std::fs::read_to_string(count_path()).unwrap_or_default(),
        today(),
    )
}

fn add_generated(n: u64) {
    let day = today();
    let total = generated_today() + n;
    let path = count_path();
    if let Some(dir) = path.parent() {
        let _ = teams_cli::private_fs::create_private_dir(dir);
    }
    let body = serde_json::json!({ "day": day, "generated": total }).to_string();
    if let Err(e) = teams_cli::private_fs::write_private(&path, body.as_bytes()) {
        tracing::warn!("Style my room's count: {e}");
    }
}

/// Generations under way: their calls, reserved against today's limit
/// before any is sent (two views can generate at once: the pre-join's and
/// the meeting's). The count file is read and written only under this
/// lock, so the check and the count are one step.
static RESERVED: Mutex<u64> = Mutex::new(0);

/// Reserves `n` calls under `reserved`'s lock: refused when `made` (today's
/// count, read under the lock) and the calls already reserved leave no room
/// for them under `limit`.
fn reserve_in(
    reserved: &Mutex<u64>,
    made: impl FnOnce() -> u64,
    n: u64,
    limit: u64,
) -> Result<(), Failure> {
    let mut r = reserved.lock().unwrap_or_else(|e| e.into_inner());
    if made() + *r + n > limit {
        return Err(Failure::Limit);
    }
    *r += n;
    Ok(())
}

/// Gives `n` reserved calls back under `reserved`'s lock, after `count`
/// (adding the pictures they made to today's count) ran under it too.
fn give_back_in(reserved: &Mutex<u64>, n: u64, count: impl FnOnce()) {
    let mut r = reserved.lock().unwrap_or_else(|e| e.into_inner());
    count();
    *r = r.saturating_sub(n);
}

/// A generation's reserved calls (`n`): given back when it ends, with only
/// the pictures it made counted (none if it ends before
/// [`Reservation::settle`], e.g. no camera or no themes list).
struct Reservation {
    n: u64,
    made: u64,
}

impl Reservation {
    fn new(n: u64) -> Result<Self, Failure> {
        reserve_in(&RESERVED, generated_today, n, generation_limit())?;
        Ok(Reservation { n, made: 0 })
    }
    /// `made` pictures came back: they count, the rest is given back.
    fn settle(mut self, made: u64) {
        self.made = made;
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        let made = self.made;
        give_back_in(&RESERVED, self.n, || {
            if made > 0 {
                add_generated(made);
            }
        });
    }
}

/// What the view reads: the limits, today's count and the asks so far.
pub fn info() -> serde_json::Value {
    serde_json::json!({
        "themes": THEMES.iter().map(|(k, _)| *k).collect::<Vec<_>>(),
        "generationLimit": generation_limit(),
        "storageLimit": storage_limit(),
        "generatedToday": generated_today(),
        "parallel": parallel(),
        "asks": ASKS.load(Ordering::SeqCst),
        "stills": STILLS.load(Ordering::SeqCst),
        "requests": REQUESTS.load(Ordering::SeqCst),
        "statuses": STATUSES.lock().map(|s| s.clone()).unwrap_or_default(),
    })
}

/// The last generation's calls: each one's HTTP status, 0 for no answer
/// (the live harness stops at a 429 and tries another theme only after an
/// answer).
static STATUSES: Mutex<Vec<u16>> = Mutex::new(Vec::new());

/// One still of the camera (the preview's or the call's, before the video
/// effects), as a JPEG in memory. Only [`generate`] asks for it.
fn take_still() -> anyhow::Result<Vec<u8>> {
    let id = ask_still();
    let until = std::time::Instant::now() + STILL_WAIT;
    let frame = loop {
        if let Some(f) = taken_still(id) {
            break f;
        }
        if std::time::Instant::now() >= until {
            // Also drops a picture the camera took just now.
            drop_still(id);
            anyhow::bail!("no picture from the camera");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    STILLS.fetch_add(1, Ordering::SeqCst);
    still_jpeg(&frame).ok_or_else(|| anyhow::anyhow!("the picture couldn't be made"))
}

/// A JPEG's width and height, from its frame header (SOF0 or SOF2).
fn jpeg_size(j: &[u8]) -> Option<(u16, u16)> {
    let mut i = 2;
    while i + 9 <= j.len() && j[i] == 0xFF {
        let m = j[i + 1];
        let len = u16::from_be_bytes([j[i + 2], j[i + 3]]) as usize;
        if m == 0xC0 || m == 0xC2 {
            let h = u16::from_be_bytes([j[i + 5], j[i + 6]]);
            let w = u16::from_be_bytes([j[i + 7], j[i + 8]]);
            return Some((w, h));
        }
        if m == 0xDA || len < 2 {
            return None;
        }
        i += 2 + len;
    }
    None
}

/// The JPEG a still goes out as.
fn still_jpeg(frame: &frames::Frame) -> Option<Vec<u8>> {
    jpeg_of(frame, STILL_SIZE.0, STILL_SIZE.1)
}

/// A returned PNG as RGBA, whatever colour type the service sends (grey,
/// grey with alpha, a palette, RGB, RGBA; 1 to 16 bits), or why it can't
/// be read: its colour type, bit depth and size, never its content.
fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec
        .read_info()
        .map_err(|e| format!("{} bytes: {e}", bytes.len()))?;
    let (color, depth, w, h) = {
        let i = reader.info();
        (i.color_type, i.bit_depth, i.width, i.height)
    };
    let what = format!(
        "{color:?} {}-bit, {w} x {h}, {} bytes",
        depth as u8,
        bytes.len()
    );
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| format!("{what}: too large"))?;
    let mut buf = vec![0; size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("{what}: {e}"))?;
    let (w, h) = (info.width as usize, info.height as usize);
    let channels = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        other => return Err(format!("{what}: {other:?} after expanding")),
    };
    let line = info.line_size;
    if line < w * channels || buf.len() < line * h {
        return Err(format!("{what}: short picture data"));
    }
    let mut px = Vec::with_capacity(w * h * 4);
    for row in buf.chunks(line).take(h) {
        for c in row[..w * channels].chunks(channels) {
            px.extend_from_slice(&match channels {
                1 => [c[0], c[0], c[0], 255],
                2 => [c[0], c[0], c[0], c[1]],
                3 => [c[0], c[1], c[2], 255],
                _ => [c[0], c[1], c[2], c[3]],
            });
        }
    }
    Ok((info.width, info.height, px))
}

/// One call's answer: its picture, or the log's line for why there is
/// none. Each outcome is its own line: the call failed (and how: its HTTP
/// status, or why it wasn't made or didn't complete), the answer wasn't a
/// picture (its type and size), or the picture couldn't be read (its
/// colour type, depth and size). Never the answer's body or a token.
fn read_answer(answer: Result<Vec<u8>, api::ScoreError>) -> Result<(u32, u32, Vec<u8>), String> {
    match answer {
        Err(e @ api::ScoreError::NotPicture { .. }) => {
            Err(format!("Style my room: the answer was {e}"))
        }
        Err(e) => Err(format!("Style my room: a call gave no picture: {e}")),
        Ok(png) => decode_png(&png)
            .map_err(|why| format!("Style my room: couldn't read the picture: {why}")),
    }
}

/// Why a generation gave nothing, as the view says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// Today's [`generation_limit`] is used up (Teams' k2z6gnqh0).
    Limit,
    /// No still from the camera.
    Camera,
    /// The calls failed, timed out or answered no picture.
    Service,
}

impl Failure {
    pub fn code(self) -> &'static str {
        match self {
            Failure::Limit => "limit",
            Failure::Camera => "camera",
            Failure::Service => "service",
        }
    }
}

/// "Generate backgrounds" with the theme `key`: one still, the parallel
/// calls, the pictures that came back published as frames. Their keys, or
/// why there are none.
pub async fn generate(key: &str) -> Result<Vec<String>, Failure> {
    ASKS.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut s) = STATUSES.lock() {
        s.clear();
    }
    let mood = mood_id(key).ok_or(Failure::Service)?;
    let n = parallel();
    // (Reserved before anything is sent; given back when this ends.)
    let reservation = Reservation::new(n)?;
    let client = teams_cli::api::client::TeamsClient::new()
        .await
        .map_err(|_| Failure::Service)?;
    // The mood's themes, one per call (Teams' list; nothing is sent if it
    // can't be read or hasn't the mood: never the mood's own id).
    let list_path = teams_cli::api::ecs::setting("calling", "styleMyRoomThemesCdnUrl")
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    let list = api::themes(&client, &list_path).await.map_err(|e| {
        tracing::warn!("Style my room: the themes list couldn't be read: {e}");
        Failure::Service
    })?;
    let chosen = api::pick_themes(&api::mood_themes(&list, &mood), n as usize);
    if chosen.is_empty() {
        tracing::warn!("Style my room: the themes list has no themes for the mood {mood}");
        return Err(Failure::Service);
    }
    let jpeg = tokio::task::spawn_blocking(take_still)
        .await
        .map_err(|_| Failure::Camera)?
        .map_err(|e| {
            tracing::warn!("Style my room: {e}");
            Failure::Camera
        })?;
    let path = teams_cli::api::ecs::setting("calling", "styleMyRoomURL")
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    REQUESTS.fetch_add(chosen.len() as u32, Ordering::SeqCst);
    let (w, h) = jpeg_size(&jpeg).unwrap_or_default();
    tracing::info!(
        "Style my room: the still as sent: {w}x{h} (read from the JPEG), {} bytes",
        jpeg.len()
    );
    let calls = chosen
        .iter()
        .map(|theme| api::score(&client, &path, &jpeg, theme, false));
    let answers = tokio::time::timeout(
        api::TIMEOUT + Duration::from_secs(5),
        futures::future::join_all(calls),
    )
    .await
    .map_err(|_| Failure::Service)?;
    drop(jpeg);
    if let Ok(mut s) = STATUSES.lock() {
        *s = answers
            .iter()
            .map(|a| match a {
                Ok(_) => 200,
                Err(api::ScoreError::Http(code)) => *code,
                Err(api::ScoreError::NotPicture { .. }) => 200,
                Err(api::ScoreError::Call(_)) => 0,
            })
            .collect();
    }
    let (kept, lines) = keep_answers(answers);
    for line in &lines {
        tracing::warn!("{line}");
    }
    let keys = kept?;
    reservation.settle(keys.len() as u64);
    Ok(keys)
}

/// The calls' answers, in order: each picture published as a frame (its
/// key kept), and for each call that gave none its log line. One call that
/// fails doesn't take the other's picture away; only when none gave one is
/// it the service error the view shows.
fn keep_answers(
    answers: Vec<Result<Vec<u8>, api::ScoreError>>,
) -> (Result<Vec<String>, Failure>, Vec<String>) {
    let mut keys = Vec::new();
    let mut lines = Vec::new();
    for a in answers {
        match read_answer(a) {
            Ok((w, h, px)) => {
                let k = format!("style-my-room-{}", NEXT.fetch_add(1, Ordering::SeqCst));
                frames::publish(&k, w, h, px);
                keys.push(k);
            }
            Err(line) => lines.push(line),
        }
    }
    let kept = if keys.is_empty() {
        Err(Failure::Service)
    } else {
        Ok(keys)
    };
    (kept, lines)
}

/// Whether `key` is one of the chips' keys ([`THEMES`]).
pub fn is_mood(key: &str) -> bool {
    THEMES.iter().any(|(k, _)| *k == key)
}

/// Why "Apply and save background" saved nothing. The view says so and
/// keeps the pictures, so nothing is lost and you can try again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveError {
    /// The picture isn't in memory any more (cleared, or not a generated
    /// one).
    Gone,
    /// [`storage_limit`] generated backgrounds are saved already (Teams'
    /// k72i7yl13).
    Limit,
    /// The disk (or your quota) is full.
    DiskFull,
    /// OST's backgrounds folder can't be made or written.
    Folder,
    /// The picture couldn't be made, or anything else.
    Failed,
}

impl SaveError {
    pub fn code(self) -> &'static str {
        match self {
            SaveError::Gone => "gone",
            SaveError::Limit => "limit",
            SaveError::DiskFull => "disk",
            SaveError::Folder => "folder",
            SaveError::Failed => "failed",
        }
    }

    fn of(e: &std::io::Error) -> SaveError {
        match e.raw_os_error() {
            Some(libc::ENOSPC) | Some(libc::EDQUOT) => SaveError::DiskFull,
            Some(libc::EACCES) | Some(libc::EPERM) | Some(libc::EROFS) | Some(libc::ENOTDIR) => {
                SaveError::Folder
            }
            _ if e.kind() == std::io::ErrorKind::PermissionDenied => SaveError::Folder,
            _ => SaveError::Failed,
        }
    }
}

/// The picture `frame` as a JPEG of `w` x `h` (cut to cover it), in memory.
fn jpeg_of(frame: &frames::Frame, w: i32, h: i32) -> Option<Vec<u8>> {
    let rgba = frame.rgba();
    if rgba.len() < frame.width as usize * frame.height as usize * 4 {
        return None;
    }
    let mut jpeg: Vec<u8> = Vec::new();
    unsafe extern "C" fn sink(ctx: *mut std::ffi::c_void, data: *const u8, len: usize) {
        // SAFETY: ctx is `jpeg` below, data/len Qt's buffer for this call.
        unsafe {
            (*(ctx as *mut Vec<u8>)).extend_from_slice(std::slice::from_raw_parts(data, len));
        }
    }
    // SAFETY: `rgba` holds width x height x 4 bytes (checked above) for the
    // call; the sink only appends to `jpeg`, alive for the call.
    let ok = unsafe {
        ost_still_to_jpeg(
            rgba.as_ptr(),
            frame.width as i32,
            frame.height as i32,
            w,
            h,
            90,
            &mut jpeg as *mut Vec<u8> as *mut std::ffi::c_void,
            sink,
        )
    };
    (ok && !jpeg.is_empty()).then_some(jpeg)
}

/// The thumbnail's width: Add new's (vfxpicture.cpp), 280 px.
const THUMB_WIDTH: i32 = 280;

/// "Apply and save background": the generated picture `key`, made with the
/// theme `mood`, becomes one of your backgrounds; its id. Nothing is sent.
/// It is written whole or not at all ([`save_in`]); the picture stays in
/// memory either way (Clear or the view closing forgets it).
pub fn save(key: &str, mood: &str) -> Result<String, SaveError> {
    if !key.starts_with("style-my-room-") || !is_mood(mood) {
        return Err(SaveError::Gone);
    }
    let frame = frames::latest(key).ok_or(SaveError::Gone)?;
    let saved = || {
        crate::video_effects::uploads()
            .iter()
            .filter(|u| u.mood.is_some())
            .count() as u64
    };
    save_counted(&SAVING, saved, storage_limit(), || {
        let (w, h) = (frame.width as i32, frame.height as i32);
        if w <= 0 || h <= 0 {
            return Err(SaveError::Failed);
        }
        let full = jpeg_of(&frame, w, h).ok_or(SaveError::Failed)?;
        let th = (i64::from(THUMB_WIDTH) * i64::from(h) / i64::from(w)).max(1) as i32;
        let thumb = jpeg_of(&frame, THUMB_WIDTH, th).ok_or(SaveError::Failed)?;
        save_in(
            &crate::video_effects::uploads_dir(),
            mood,
            &full,
            &thumb,
            &|p: &std::path::Path, b: &[u8]| teams_cli::private_fs::write_private(p, b),
        )
    })
}

/// One save at a time (two views can save at once: the pre-join's and the
/// meeting's), so the saved count and the new background's files are one
/// step and two saves can't both pass the limit.
static SAVING: Mutex<()> = Mutex::new(());

/// Under `lock`: refused when `saved` (the generated backgrounds saved,
/// counted under the lock) has reached `limit`; else `write`, finished
/// before the lock is let go.
fn save_counted(
    lock: &Mutex<()>,
    saved: impl FnOnce() -> u64,
    limit: u64,
    write: impl FnOnce() -> Result<String, SaveError>,
) -> Result<String, SaveError> {
    let _one = lock.lock().unwrap_or_else(|e| e.into_inner());
    if saved() >= limit {
        return Err(SaveError::Limit);
    }
    write()
}

/// [`save`]'s writing, into the folder `dir` with `write` (a test's can
/// fail): the folder owner-only (0700) like your other backgrounds, then
/// `<id>.json` (the theme), `<id>_thumb.jpeg` and last `<id>.jpeg`, each
/// owner-only (0600) and atomic. The background is listed once
/// `<id>.jpeg` is there; if any write fails, those already written are
/// removed, so nothing half-saved is left.
fn save_in(
    dir: &std::path::Path,
    mood: &str,
    full: &[u8],
    thumb: &[u8],
    write: &dyn Fn(&std::path::Path, &[u8]) -> std::io::Result<()>,
) -> Result<String, SaveError> {
    if let Err(e) = teams_cli::private_fs::create_private_dir(dir) {
        tracing::warn!("Style my room: the backgrounds folder: {e}");
        return Err(SaveError::of(&e));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let theme = serde_json::json!({ "mood": mood }).to_string();
    let files = [
        (dir.join(format!("{id}.json")), theme.as_bytes()),
        (dir.join(format!("{id}_thumb.jpeg")), thumb),
        (dir.join(format!("{id}.jpeg")), full),
    ];
    for (i, (path, bytes)) in files.iter().enumerate() {
        if let Err(e) = write(path, bytes) {
            tracing::warn!("Style my room: saving the background: {e}");
            for (p, _) in &files[..=i] {
                let _ = std::fs::remove_file(p);
            }
            return Err(SaveError::of(&e));
        }
    }
    Ok(id)
}

/// The harness's `--style-my-room-test` pictures, as if generated (Fancy):
/// drawn here, never a camera's, and nothing is sent.
#[cfg(feature = "test-harness")]
pub const HARNESS_RESULTS: [&str; 2] = ["style-my-room-harness-1", "style-my-room-harness-2"];

/// Publish [`HARNESS_RESULTS`]: two plain gradients the service's size,
/// with no names, faces or logos (test-harness builds only).
#[cfg(feature = "test-harness")]
#[cfg_attr(ost_coverage, coverage(off))]
pub fn publish_harness_results() {
    let (w, h) = (ANSWER_SIZE.0 as u32, ANSWER_SIZE.1 as u32);
    for (i, key) in HARNESS_RESULTS.iter().enumerate() {
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let (a, b) = ((x * 255 / w) as u8, (y * 255 / h) as u8);
                px.extend_from_slice(&if i == 0 {
                    [a, 128, b, 255]
                } else {
                    [b, a, 160, 255]
                });
            }
        }
        frames::publish(key, w, h, px);
    }
}

/// Clear: forget the pictures `keys` (only Style my room's own).
pub fn clear(keys: &[String]) {
    for k in keys.iter().filter(|k| k.starts_with("style-my-room-")) {
        frames::clear(k);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    /// A JPEG's size (its SOF) and the IJG quality its luminance table
    /// was made with.
    fn jpeg_facts(j: &[u8]) -> ((u16, u16), u32) {
        let (mut size, mut q) = ((0, 0), 0);
        let mut i = 2;
        while i + 4 <= j.len() && j[i] == 0xFF {
            let m = j[i + 1];
            let len = u16::from_be_bytes([j[i + 2], j[i + 3]]) as usize;
            let seg = &j[i + 4..i + 2 + len];
            if m == 0xDB && seg[0] == 0 {
                // (Table 0, 8-bit, against the standard luminance table
                // scaled as libjpeg does for each quality: the one it is.)
                const STD: [u32; 64] = [
                    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24,
                    40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103,
                    77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72,
                    92, 95, 98, 112, 100, 103, 99,
                ];
                let mut got: Vec<u32> = seg[1..65].iter().map(|v| *v as u32).collect();
                got.sort_unstable();
                q = (1..=100)
                    .find(|quality| {
                        let scale = if *quality < 50 {
                            5000 / quality
                        } else {
                            200 - 2 * quality
                        };
                        let mut t: Vec<u32> = STD
                            .iter()
                            .map(|v| ((v * scale + 50) / 100).clamp(1, 255))
                            .collect();
                        t.sort_unstable();
                        t == got
                    })
                    .unwrap_or(0);
            }
            if m == 0xC0 || m == 0xC2 {
                size = (
                    u16::from_be_bytes([seg[3], seg[4]]),
                    u16::from_be_bytes([seg[1], seg[2]]),
                );
            }
            if m == 0xDA {
                break;
            }
            i += 2 + len;
        }
        (size, q)
    }

    /// What a still from a 1280 x 720 camera goes out as (TASK-0778's
    /// comparison with Teams' request: Teams sent 1280 x 720).
    #[test]
    fn a_still_goes_out_at_this_size_and_quality() {
        let (w, h) = (1280u32, 720u32);
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                px.extend_from_slice(&[(x % 256) as u8, (y % 256) as u8, 128, 255]);
            }
        }
        let j = still_jpeg(&frames::Frame::from_rgba(w, h, px)).unwrap();
        assert_eq!(&j[..2], b"\xFF\xD8");
        assert_eq!(jpeg_facts(&j), ((1280, 720), 90), "{} bytes", j.len());
        // (As the log line reads it.)
        assert_eq!(jpeg_size(&j), Some((1280, 720)));
        assert_eq!(jpeg_size(b"\xFF\xD8\xFF\xDA\x00\x02"), None);
    }
    use super::*;

    /// A 2 x 1 PNG of this colour type and depth, from its raw rows.
    fn png_of(
        color: png::ColorType,
        depth: png::BitDepth,
        data: &[u8],
        palette: Option<&[u8]>,
    ) -> Vec<u8> {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, 2, 1);
        e.set_color(color);
        e.set_depth(depth);
        if let Some(p) = palette {
            e.set_palette(p.to_vec());
        }
        e.write_header().unwrap().write_image_data(data).unwrap();
        out
    }

    #[test]
    fn every_colour_type_the_service_could_send_is_read_as_rgba() {
        use png::{BitDepth as B, ColorType as C};
        let want = |a: [u8; 4], b: [u8; 4]| Ok((2, 1, [a, b].concat()));
        let cases: [(&str, Vec<u8>, _); 7] = [
            (
                "rgb",
                png_of(C::Rgb, B::Eight, &[10, 20, 30, 40, 50, 60], None),
                want([10, 20, 30, 255], [40, 50, 60, 255]),
            ),
            (
                "rgba",
                png_of(C::Rgba, B::Eight, &[10, 20, 30, 40, 50, 60, 70, 80], None),
                want([10, 20, 30, 40], [50, 60, 70, 80]),
            ),
            (
                "grey",
                png_of(C::Grayscale, B::Eight, &[7, 200], None),
                want([7, 7, 7, 255], [200, 200, 200, 255]),
            ),
            (
                "grey and alpha",
                png_of(C::GrayscaleAlpha, B::Eight, &[7, 100, 200, 50], None),
                want([7, 7, 7, 100], [200, 200, 200, 50]),
            ),
            (
                "a palette",
                png_of(C::Indexed, B::Eight, &[1, 0], Some(&[1, 2, 3, 4, 5, 6])),
                want([4, 5, 6, 255], [1, 2, 3, 255]),
            ),
            (
                "16-bit rgb",
                png_of(
                    C::Rgb,
                    B::Sixteen,
                    &[10, 0, 20, 0, 30, 0, 40, 0, 50, 0, 60, 0],
                    None,
                ),
                want([10, 20, 30, 255], [40, 50, 60, 255]),
            ),
            (
                "1-bit grey",
                png_of(C::Grayscale, B::One, &[0b0100_0000], None),
                want([0, 0, 0, 255], [255, 255, 255, 255]),
            ),
        ];
        for (name, bytes, expected) in cases {
            assert_eq!(decode_png(&bytes), expected, "{name}");
        }
    }

    #[test]
    fn a_call_that_failed_is_logged_with_its_status() {
        let line = read_answer(Err(api::ScoreError::Http(403))).unwrap_err();
        assert_eq!(line, "Style my room: a call gave no picture: HTTP 403");
        let line = read_answer(Err(api::ScoreError::Call(
            "no middle-tier token: expired".into(),
        )))
        .unwrap_err();
        assert_eq!(
            line,
            "Style my room: a call gave no picture: the call failed: no middle-tier token: expired"
        );
    }

    #[test]
    fn one_call_that_fails_leaves_the_other_ones_picture() {
        let good = png_of(
            png::ColorType::Rgb,
            png::BitDepth::Eight,
            &[1, 2, 3, 4, 5, 6],
            None,
        );
        let (kept, lines) = keep_answers(vec![Err(api::ScoreError::Http(424)), Ok(good)]);
        let keys = kept.expect("one picture");
        assert_eq!(keys.len(), 1);
        assert!(keys[0].starts_with("style-my-room-"), "{keys:?}");
        assert!(
            frames::latest(&keys[0]).is_some(),
            "the picture is published"
        );
        assert_eq!(
            lines,
            vec!["Style my room: a call gave no picture: HTTP 424".to_string()]
        );
        clear(&keys);
    }

    #[test]
    fn when_both_calls_fail_it_is_the_service_error() {
        let (kept, lines) = keep_answers(vec![
            Err(api::ScoreError::Http(424)),
            Err(api::ScoreError::Call("timed out".into())),
        ]);
        assert_eq!(kept, Err(Failure::Service));
        assert_eq!(
            lines,
            vec![
                "Style my room: a call gave no picture: HTTP 424".to_string(),
                "Style my room: a call gave no picture: the call failed: timed out".to_string(),
            ]
        );
    }

    #[test]
    fn an_answer_that_isnt_a_picture_is_logged_with_its_type_and_size() {
        let line = read_answer(Err(api::ScoreError::NotPicture {
            content_type: "application/json".into(),
            len: 42,
        }))
        .unwrap_err();
        assert_eq!(
            line,
            "Style my room: the answer was not a picture (application/json, 42 bytes)"
        );
    }

    #[test]
    fn a_picture_that_cant_be_read_is_logged_with_its_colour_type_and_size() {
        let good = png_of(
            png::ColorType::Rgb,
            png::BitDepth::Eight,
            &[1, 2, 3, 4, 5, 6],
            None,
        );
        assert!(read_answer(Ok(good.clone())).is_ok());
        // Its picture data cut short: the header still reads.
        let cut = good[..good.len() - 20].to_vec();
        let line = read_answer(Ok(cut.clone())).unwrap_err();
        assert!(
            line.starts_with(&format!(
                "Style my room: couldn't read the picture: Rgb 8-bit, 2 x 1, {} bytes: ",
                cut.len()
            )),
            "{line}"
        );
    }

    #[test]
    fn the_chips_are_teams_five_with_its_mood_ids() {
        let keys: Vec<_> = THEMES.iter().map(|(k, _)| *k).collect();
        assert_eq!(
            keys,
            ["clean_up", "fancy", "greenhouse", "celebration", "surprise"]
        );
        assert_eq!(
            mood_id("fancy").as_deref(),
            Some("0872e36a-410c-44f6-940e-12b64e46c467")
        );
        assert_eq!(mood_id("hearts"), None);
    }

    #[test]
    fn ecs_map_moods_win_when_they_are_ids() {
        let map = serde_json::json!([
            { "moodId": "11111111-2222-3333-4444-555555555555", "i18nKey": "calling_style_my_room_mood_fancy" },
            { "moodId": "not-an-id", "i18nKey": "calling_style_my_room_mood_greenhouse" },
        ]);
        assert_eq!(
            mood_from_map(&map, "fancy").as_deref(),
            Some("11111111-2222-3333-4444-555555555555")
        );
        assert_eq!(mood_from_map(&map, "greenhouse"), None);
        assert_eq!(mood_from_map(&map, "clean_up"), None);
    }

    #[test]
    fn the_count_is_today_s_only() {
        assert_eq!(count_on(r#"{"day":5,"generated":8}"#, 5), 8);
        assert_eq!(count_on(r#"{"day":4,"generated":8}"#, 5), 0);
        assert_eq!(count_on("", 5), 0);
    }

    #[test]
    fn clear_forgets_only_its_own_pictures() {
        frames::publish("style-my-room-test-a", 1, 1, vec![0, 0, 0, 255]);
        frames::publish("self-test-a", 1, 1, vec![0, 0, 0, 255]);
        clear(&["style-my-room-test-a".into(), "self-test-a".into()]);
        assert!(frames::latest("style-my-room-test-a").is_none());
        assert!(frames::latest("self-test-a").is_some());
        frames::clear("self-test-a");
    }

    /// Nothing asks the camera for a still but [`generate`]: take_still
    /// alone asks, and nothing is held at rest.
    #[test]
    fn only_generate_asks_the_camera() {
        let src = include_str!("style_my_room.rs");
        let asks = src.matches(concat!("ask_", "still()")).count();
        assert_eq!(asks, 1, "take_still alone asks the camera");
        assert!(!teams_cli::calling::webrtc_video::still_held());
    }

    /// A saved background is three owner-only files named by a new uuid,
    /// the picture last; the folder is owner-only.
    #[test]
    fn apply_and_save_writes_three_private_files_under_a_new_name() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("ost-smr-save-{}", uuid::Uuid::new_v4()));
        let write = |p: &std::path::Path, b: &[u8]| teams_cli::private_fs::write_private(p, b);
        let id = save_in(&dir, "fancy", b"full", b"thumb", &write).unwrap();
        assert!(uuid::Uuid::parse_str(&id).is_ok());
        let mode =
            |p: std::path::PathBuf| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(dir.clone()), 0o700);
        for f in [
            format!("{id}.jpeg"),
            format!("{id}_thumb.jpeg"),
            format!("{id}.json"),
        ] {
            assert_eq!(mode(dir.join(&f)), 0o600, "{f}");
        }
        assert_eq!(
            std::fs::read(dir.join(format!("{id}.jpeg"))).unwrap(),
            b"full"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join(format!("{id}.json"))).unwrap(),
            r#"{"mood":"fancy"}"#
        );
        let names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(names.len(), 3, "no temporary files left: {names:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Codex on #970: two saves at once at 199 of 200 both passed the
    /// limit. Counted and written under one lock: one is saved, the other
    /// is told the limit is reached.
    #[test]
    fn two_saves_at_once_at_199_of_200_save_only_one() {
        let dir = std::env::temp_dir().join(format!("ost-smr-two-{}", uuid::Uuid::new_v4()));
        let lock = Mutex::new(());
        let both = std::sync::Barrier::new(2);
        let saved = |dir: &std::path::Path| {
            199 + std::fs::read_dir(dir).map_or(0, |d| {
                d.filter_map(Result::ok)
                    .filter(|e| e.file_name().to_string_lossy().ends_with(".json"))
                    .count() as u64
            })
        };
        let write = |p: &std::path::Path, b: &[u8]| std::fs::write(p, b);
        let outs: Vec<_> = std::thread::scope(|s| {
            let one = || {
                both.wait();
                save_counted(
                    &lock,
                    || saved(&dir),
                    200,
                    || {
                        // (Slow enough for the other to count meanwhile.)
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        save_in(&dir, "fancy", b"full", b"thumb", &write)
                    },
                )
            };
            let a = s.spawn(one);
            let b = s.spawn(one);
            vec![a.join().unwrap(), b.join().unwrap()]
        });
        assert_eq!(outs.iter().filter(|o| o.is_ok()).count(), 1, "{outs:?}");
        assert!(outs.contains(&Err(SaveError::Limit)), "{outs:?}");
        assert_eq!(saved(&dir), 200);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A full disk at any of the three writes leaves nothing behind and
    /// says the disk is full; a folder that can't be written says so.
    #[test]
    fn a_failed_save_leaves_nothing_and_says_why() {
        let dir = std::env::temp_dir().join(format!("ost-smr-full-{}", uuid::Uuid::new_v4()));
        for fail_at in 0..3 {
            let n = std::cell::Cell::new(0);
            let write = |p: &std::path::Path, b: &[u8]| {
                let i = n.get();
                n.set(i + 1);
                if i == fail_at {
                    // A torn write: part of it reached the disk.
                    std::fs::write(p, &b[..b.len() / 2])?;
                    return Err(std::io::Error::from_raw_os_error(libc::ENOSPC));
                }
                teams_cli::private_fs::write_private(p, b)
            };
            assert_eq!(
                save_in(&dir, "fancy", b"full", b"thumb", &write),
                Err(SaveError::DiskFull),
                "failing write {fail_at}"
            );
            assert_eq!(
                std::fs::read_dir(&dir).unwrap().count(),
                0,
                "failing write {fail_at}"
            );
        }
        assert_eq!(
            SaveError::of(&std::io::Error::from_raw_os_error(libc::EACCES)),
            SaveError::Folder
        );
        assert_eq!(
            SaveError::of(&std::io::Error::from_raw_os_error(libc::EROFS)),
            SaveError::Folder
        );
        std::fs::remove_dir_all(&dir).unwrap();
        // A folder that can't be made (its parent is a file).
        let file = std::env::temp_dir().join(format!("ost-smr-file-{}", uuid::Uuid::new_v4()));
        std::fs::write(&file, b"x").unwrap();
        let write = |p: &std::path::Path, b: &[u8]| teams_cli::private_fs::write_private(p, b);
        assert_eq!(
            save_in(&file.join("uploads"), "fancy", b"full", b"thumb", &write),
            Err(SaveError::Folder)
        );
        std::fs::remove_file(&file).unwrap();
    }

    /// Only a generated picture still in memory, with a chip's theme, is
    /// saved: never another stream's frame or a name from elsewhere.
    #[test]
    fn only_a_generated_picture_with_a_theme_is_saved() {
        assert_eq!(save("self", "fancy"), Err(SaveError::Gone));
        assert_eq!(
            save("style-my-room-test-none", "fancy"),
            Err(SaveError::Gone)
        );
        frames::publish("style-my-room-test-mood", 1, 1, vec![0, 0, 0, 255]);
        assert_eq!(
            save("style-my-room-test-mood", "../x"),
            Err(SaveError::Gone)
        );
        frames::clear("style-my-room-test-mood");
        assert!(is_mood("fancy") && !is_mood("hearts"));
    }

    /// Tags are unique across views; a request whose view closed before
    /// its answer drops the answer's pictures, and the others' answers go
    /// to their views as they are.
    #[test]
    fn a_closed_view_s_answer_drops_its_pictures() {
        let (a, b) = (new_tag(), new_tag());
        assert_ne!(a, b);
        frames::publish("style-my-room-test-late", 1, 1, vec![0, 0, 0, 255]);
        frames::publish("style-my-room-test-kept", 1, 1, vec![0, 0, 0, 255]);
        cancel(&a);
        assert_eq!(settle(&a, Ok(vec!["style-my-room-test-late".into()])), None);
        assert!(frames::latest("style-my-room-test-late").is_none());
        assert_eq!(
            settle(&b, Ok(vec!["style-my-room-test-kept".into()])),
            Some(Ok(vec!["style-my-room-test-kept".to_string()]))
        );
        assert!(frames::latest("style-my-room-test-kept").is_some());
        frames::clear("style-my-room-test-kept");
        // Answered: nothing is kept for it, and a late cancel changes nothing.
        cancel(&b);
        assert!(open_requests(|m| m.is_empty() || !m.contains_key(&b)));
        // A failure's answer of a closed view: nothing to drop.
        let c = new_tag();
        cancel(&c);
        assert_eq!(settle(&c, Err(Failure::Service)), None);
    }

    /// Two generations started together at 98 of 100 (two calls each):
    /// only one gets its calls; when it ends, the calls that made pictures
    /// count and the rest are given back.
    #[test]
    fn two_generations_at_98_of_100_send_only_one_and_failed_calls_are_given_back() {
        use std::sync::atomic::AtomicU64;
        use std::sync::{Arc, Barrier};
        let reserved = Arc::new(Mutex::new(0u64));
        let made = Arc::new(AtomicU64::new(98));
        let start = Arc::new(Barrier::new(2));
        let runs: Vec<_> = (0..2)
            .map(|_| {
                let (reserved, made, start) = (reserved.clone(), made.clone(), start.clone());
                std::thread::spawn(move || {
                    start.wait();
                    reserve_in(&reserved, || made.load(Ordering::SeqCst), 2, 100)
                })
            })
            .collect();
        let got: Vec<_> = runs.into_iter().map(|t| t.join().unwrap()).collect();
        assert_eq!(got.iter().filter(|r| r.is_ok()).count(), 1, "{got:?}");
        assert_eq!(
            got.iter().filter(|r| **r == Err(Failure::Limit)).count(),
            1,
            "{got:?}"
        );
        assert_eq!(*reserved.lock().unwrap(), 2);
        // The one sent: one call made a picture, one failed.
        give_back_in(&reserved, 2, || {
            made.fetch_add(1, Ordering::SeqCst);
        });
        assert_eq!(*reserved.lock().unwrap(), 0);
        assert_eq!(made.load(Ordering::SeqCst), 99);
        // At 99 two more calls don't fit; one does.
        assert_eq!(
            reserve_in(&reserved, || made.load(Ordering::SeqCst), 2, 100),
            Err(Failure::Limit)
        );
        assert_eq!(
            reserve_in(&reserved, || made.load(Ordering::SeqCst), 1, 100),
            Ok(())
        );
        // It ends with no picture (no camera): nothing counted, all given back.
        give_back_in(&reserved, 1, || {});
        assert_eq!(*reserved.lock().unwrap(), 0);
        assert_eq!(made.load(Ordering::SeqCst), 99);
    }
}
