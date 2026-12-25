// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! With a background or blur chosen, no camera frame showing the room
//! leaves (TASK-1084). Each test sends a drawn frame through a processor:
//! a mid-grey room with a red marker (a 16 x 16 patch where the room is,
//! so in what the mask calls background) and, where a stand-in model sees
//! a person, a dark one. The marker's colour may not appear in any frame
//! the processor gives while a background is chosen. The stand-in models
//! (no ONNX model is needed) give a mask at once, never, never load, stop
//! after a while, stop answering, or answer too late.

use super::*;
use crate::more_tests::globals;
use std::sync::MutexGuard;
use std::time::{Duration, Instant};

const W: usize = 64;
const H: usize = 48;
/// The marker's colour (I420): a strong red.
const MARKER: [u8; 3] = [81, 90, 240];
/// The marker: 16 x 16 at (40, 8), in the right half, which the stand-in
/// model calls background.
const AT: (usize, usize, usize) = (40, 8, 16);

/// The drawn room: grey, the marker, and a dark person on the left.
fn room(w: usize, h: usize, person: bool) -> Vec<u8> {
    let mut f = vec![128u8; w * h * 3 / 2];
    let (cw, ch) = (w / 2, h / 2);
    for y in 0..h {
        for x in 0..w {
            let marker = x >= AT.0 && x < AT.0 + AT.2 && y >= AT.1 && y < AT.1 + AT.2;
            let dark = person && x < w / 3;
            if marker {
                f[y * w + x] = MARKER[0];
            } else if dark {
                f[y * w + x] = 20;
            }
            if y % 2 == 0 && x % 2 == 0 && marker {
                f[w * h + (y / 2) * cw + x / 2] = MARKER[1];
                f[w * h + cw * ch + (y / 2) * cw + x / 2] = MARKER[2];
            }
        }
    }
    f
}

/// Whether any point of `f` has the marker's colour (within a margin a
/// blur can't keep).
fn shows_marker(f: &[u8], w: usize, h: usize) -> bool {
    let (cw, ch) = (w / 2, h / 2);
    (0..h).any(|y| {
        (0..w).any(|x| {
            let c = (y / 2) * cw + x / 2;
            let px = [f[y * w + x], f[w * h + c], f[w * h + cw * ch + c]];
            px.iter()
                .zip(MARKER)
                .all(|(&a, b)| (a as i32 - b as i32).abs() <= 24)
        })
    })
}

/// A mask from the model's input (MODEL_W x MODEL_H): a person where it
/// is dark, as the real model's answer is made into a MASK x MASK mask.
fn dark_is_a_person(rgb: &[u8]) -> Vec<f32> {
    let p: Vec<f32> = rgb
        .chunks(3)
        .map(|p| {
            if p.iter().map(|&c| c as u32).sum::<u32>() < 120 {
                1.0
            } else {
                0.0
            }
        })
        .collect();
    to_mask(&p)
}

/// While set, the held stand-in answers nothing new: a model too busy to
/// answer the next pictures, so an answer it gave before is all there is.
/// (Main's frames wait a little for their own mask: with a model that
/// answers at once, an old answer is never the newest.)
static HOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn hold(on: bool) {
    HOLD.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Answers as `Answers` does, but not while held.
struct Held;
impl Segment for Held {
    fn segment(&self, rgb: &[u8]) -> anyhow::Result<Vec<f32>> {
        while HOLD.load(std::sync::atomic::Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(dark_is_a_person(rgb))
    }
}
fn held() -> anyhow::Result<Box<dyn Segment>> {
    Ok(Box::new(Held))
}

struct Answers;
impl Segment for Answers {
    fn segment(&self, rgb: &[u8]) -> anyhow::Result<Vec<f32>> {
        Ok(dark_is_a_person(rgb))
    }
}
fn answers() -> anyhow::Result<Box<dyn Segment>> {
    Ok(Box::new(Answers))
}

/// Loaded, but never answers (as a model still working on its first).
struct Silent;
impl Segment for Silent {
    fn segment(&self, _: &[u8]) -> anyhow::Result<Vec<f32>> {
        anyhow::bail!("no answer")
    }
}
fn silent() -> anyhow::Result<Box<dyn Segment>> {
    Ok(Box::new(Silent))
}

fn never_loads() -> anyhow::Result<Box<dyn Segment>> {
    anyhow::bail!("the model didn't load")
}

/// Answers its first three, then its worker stops.
struct Dies(std::sync::atomic::AtomicU32);
impl Segment for Dies {
    fn segment(&self, rgb: &[u8]) -> anyhow::Result<Vec<f32>> {
        if self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed) >= 3 {
            panic!("the segmentation worker stopped (a test's stand-in)");
        }
        Ok(dark_is_a_person(rgb))
    }
}
fn dies() -> anyhow::Result<Box<dyn Segment>> {
    Ok(Box::new(Dies(Default::default())))
}

/// Answers once with a mask that calls everything a person, then never
/// again: a mask that is no longer renewed.
struct OnceThenSilent(std::sync::atomic::AtomicBool);
impl Segment for OnceThenSilent {
    fn segment(&self, _: &[u8]) -> anyhow::Result<Vec<f32>> {
        if self.0.swap(true, std::sync::atomic::Ordering::Relaxed) {
            anyhow::bail!("no answer")
        }
        Ok(vec![1.0; MASK * MASK])
    }
}
fn once_then_silent() -> anyhow::Result<Box<dyn Segment>> {
    Ok(Box::new(OnceThenSilent(Default::default())))
}

/// The tests' lock, with every setting a test here changes back as it
/// starts: a test that failed half-way leaves nothing behind for the next.
fn fresh() -> MutexGuard<'static, ()> {
    let g = globals();
    hold(false);
    set(Settings::default());
    set_picking(false);
    set_presenter_mask(false);
    avatar::set_active(false);
    filter::set_active(false);
    g
}

/// Settings with this background and nothing else.
fn choose(background: Background) {
    set(Settings {
        background,
        ..Default::default()
    });
    set_presenter_mask(false);
}

/// A plain blue picture (no marker colour in it).
fn blue() -> Arc<Picture> {
    let rgba: Vec<u8> = (0..32 * 24).flat_map(|_| [20u8, 40, 200, 255]).collect();
    Arc::new(Picture::from_rgba(32, 24, &rgba))
}

/// Process `frame` (w x h) through `p` for `d` (every 10 ms), sealed as
/// the call's sender does: how many frames showed the marker, of how many.
fn run(p: &mut Processor, frame: &[u8], w: usize, h: usize, d: Duration) -> (usize, usize) {
    let (mut shown, mut n) = (0, 0);
    let until = Instant::now() + d;
    while Instant::now() < until {
        let mut f = frame.to_vec();
        p.process(w as u32, h as u32, &mut f);
        p.seal(w as u32, h as u32, &mut f);
        n += 1;
        if shows_marker(&f, w, h) {
            shown += 1;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    (shown, n)
}

#[test]
fn the_drawn_room_shows_its_marker_as_it_is() {
    // The check itself: the frame as the camera gives it shows the marker.
    assert!(shows_marker(&room(W, H, true), W, H));
    let mut out = Vec::new();
    blur_i420(&room(W, H, true), W, H, 8, &mut out);
    assert!(!shows_marker(&out, W, H), "a Standard blur hides it");
}

#[test]
fn before_the_first_mask_the_whole_frame_is_covered() {
    let _g = fresh();
    for bg in [
        Background::Blur(Blur::Standard),
        Background::Blur(Blur::Portrait),
        Background::Picture(blue()),
        Background::Loading,
    ] {
        choose(bg);
        let mut p = Processor::with_segmenter(silent);
        let (shown, n) = run(&mut p, &room(W, H, true), W, H, Duration::from_millis(150));
        assert!(n > 5);
        assert_eq!(shown, 0, "no mask yet: covered");
        // The effects cover it themselves, not only the seal before it
        // leaves (the self-view and a video app get the frame first).
        let mut f = room(W, H, true);
        p.process(W as u32, H as u32, &mut f);
        assert!(p.room_hidden());
        assert!(!shows_marker(&f, W, H));
    }
    // Soft focus alone still waits for its mask with the frame as it is.
    set(Settings {
        soft_focus: true,
        ..Default::default()
    });
    let mut p = Processor::with_segmenter(silent);
    let (shown, n) = run(&mut p, &room(W, H, true), W, H, Duration::from_millis(50));
    assert_eq!(shown, n);
    choose(Background::None);
}

#[test]
fn with_a_mask_the_room_is_behind_you_and_you_show() {
    let _g = fresh();
    choose(Background::Blur(Blur::Standard));
    let mut p = Processor::with_segmenter(answers);
    let (shown, _) = run(&mut p, &room(W, H, true), W, H, Duration::from_millis(300));
    assert_eq!(shown, 0);
    assert!(p.have_mask, "the stand-in's masks came");
    // The person (dark, on the left) is kept as the camera shows them.
    let mut f = room(W, H, true);
    p.process(W as u32, H as u32, &mut f);
    assert!(f[10 * W + 5] < 40, "you stay: {}", f[10 * W + 5]);
    choose(Background::None);
}

#[test]
fn a_model_that_never_loads_keeps_the_frame_covered_and_says_so() {
    let _g = fresh();
    choose(Background::Blur(Blur::Standard));
    let mut p = Processor::with_segmenter(never_loads);
    let (shown, n) = run(&mut p, &room(W, H, true), W, H, Duration::from_millis(300));
    assert!(n > 10);
    assert_eq!(shown, 0);
    assert!(model_failed());
    assert!(p.told_dead);
    // The effects cover it themselves, not only the seal before it leaves.
    let mut f = room(W, H, true);
    p.process(W as u32, H as u32, &mut f);
    assert!(p.room_hidden());
    assert!(!shows_marker(&f, W, H));
    choose(Background::None);
}

#[test]
fn a_model_working_again_takes_back_that_it_failed() {
    let _g = fresh();
    choose(Background::Blur(Blur::Standard));
    let mut p = Processor::with_segmenter(never_loads);
    run(&mut p, &room(W, H, true), W, H, Duration::from_millis(100));
    assert!(model_failed());
    // The camera off and on: a new processor, whose model loads.
    drop(p);
    let mut p = Processor::with_segmenter(answers);
    let (shown, _) = run(&mut p, &room(W, H, true), W, H, Duration::from_millis(300));
    assert!(p.have_mask, "the stand-in's masks came");
    assert_eq!(shown, 0);
    assert!(!model_failed());
    choose(Background::None);
}

#[test]
fn a_worker_that_stops_leaves_the_frame_covered() {
    let _g = fresh();
    choose(Background::Picture(blue()));
    let mut p = Processor::with_segmenter(dies);
    // Its masks came, then it stopped: from then on covered.
    let (shown, _) = run(&mut p, &room(W, H, true), W, H, Duration::from_millis(400));
    assert_eq!(shown, 0);
    assert!(p.model_dead.load(std::sync::atomic::Ordering::Relaxed));
    let mut f = room(W, H, true);
    p.process(W as u32, H as u32, &mut f);
    assert!(!shows_marker(&f, W, H));
    assert!(
        f[10 * W + 5] > 40,
        "the whole frame is the picture: you too"
    );
    choose(Background::None);
}

#[test]
fn a_background_still_loading_is_covered_with_a_mask_too() {
    let _g = fresh();
    choose(Background::Loading);
    let mut p = Processor::with_segmenter(answers);
    let (shown, _) = run(&mut p, &room(W, H, true), W, H, Duration::from_millis(300));
    assert!(p.have_mask, "the stand-in's masks came");
    assert_eq!(shown, 0);
    let mut f = room(W, H, true);
    p.process(W as u32, H as u32, &mut f);
    assert!(p.room_hidden());
    assert!(!shows_marker(&f, W, H));
    choose(Background::None);
}

#[test]
fn an_animation_without_a_frame_is_covered() {
    let _g = fresh();
    choose(Background::Animated(Animated::new()));
    let mut p = Processor::with_segmenter(answers);
    let (shown, _) = run(&mut p, &room(W, H, true), W, H, Duration::from_millis(300));
    assert!(p.have_mask);
    assert_eq!(shown, 0);
    // The effects cover it themselves (the self-view and a video app get
    // the frame before the sender seals it).
    let mut f = room(W, H, true);
    p.process(W as u32, H as u32, &mut f);
    assert!(p.room_hidden());
    assert!(!shows_marker(&f, W, H));
    choose(Background::None);
}

#[test]
fn picking_green_screens_colour_is_covered_before_it_leaves() {
    let _g = fresh();
    choose(Background::Blur(Blur::Standard));
    let mut p = Processor::with_segmenter(answers);
    set_picking(true);
    let mut f = room(W, H, true);
    p.process(W as u32, H as u32, &mut f);
    assert!(shows_marker(&f, W, H), "your self-view shows your backdrop");
    assert!(!p.room_hidden());
    p.seal(W as u32, H as u32, &mut f);
    assert!(!shows_marker(&f, W, H), "what is sent doesn't");
    set_picking(false);
    choose(Background::None);
}

#[test]
fn green_screen_with_its_colour_set_needs_no_mask() {
    let _g = fresh();
    set(Settings {
        background: Background::Picture(blue()),
        green_screen: Some(GreenScreen {
            color: Some([128, 128, 128]),
        }),
        ..Default::default()
    });
    let mut p = Processor::with_segmenter(silent);
    let mut f = room(W, H, true);
    p.process(W as u32, H as u32, &mut f);
    // Keyed at once: the grey backdrop is the picture, the rest as it is.
    let mut keyed = room(W, H, true);
    let yuv = rgb_to_yuv([128, 128, 128]);
    let fitted = fit_cover(&blue(), W, H);
    composite_keyed(&mut keyed, &fitted, W, H, [yuv[1], yuv[2]]);
    assert_eq!(f, keyed);
    choose(Background::None);
}

#[test]
fn a_camera_still_sending_while_the_avatar_takes_over_shows_no_room() {
    let _g = fresh();
    choose(Background::Blur(Blur::Standard));
    // The avatar is on, but these frames are still the camera's.
    avatar::set_active(true);
    let mut p = Processor::with_segmenter(silent);
    let (shown, n) = run(&mut p, &room(W, H, true), W, H, Duration::from_millis(100));
    avatar::set_active(false);
    assert!(n > 3);
    assert_eq!(shown, 0);
    // The avatar's own frames keep their picture.
    let mut a = Processor::with_segmenter(silent).avatar_frames(true);
    let mut f = room(W, H, true);
    a.process(W as u32, H as u32, &mut f);
    a.seal(W as u32, H as u32, &mut f);
    assert_eq!(f, room(W, H, true));
    choose(Background::None);
}

#[test]
fn standout_and_reporter_without_a_mask_send_only_background() {
    let _g = fresh();
    choose(Background::None);
    set_presenter_mask(true);
    type Load = fn() -> anyhow::Result<Box<dyn Segment>>;
    let stand_ins: [Load; 2] = [silent, never_loads];
    for seg in stand_ins {
        let mut p = Processor::with_segmenter(seg);
        for _ in 0..5 {
            let mut f = room(W, H, true);
            p.process(W as u32, H as u32, &mut f);
            p.seal(W as u32, H as u32, &mut f);
            p.presenter_effect(W as u32, H as u32, &mut f);
            assert!(!shows_marker(&f, W, H));
            assert!(f[..W * H].iter().all(|&y| y == 0), "all background");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    // The avatar's frames are its own.
    let mut a = Processor::with_segmenter(silent).avatar_frames(true);
    let mut f = room(W, H, true);
    a.presenter_effect(W as u32, H as u32, &mut f);
    assert_eq!(f, room(W, H, true));
    set_presenter_mask(false);
}

#[test]
fn a_mask_that_stops_being_renewed_is_not_trusted() {
    let _g = fresh();
    choose(Background::Blur(Blur::Standard));
    // One mask calling everything you: the marker would show through it.
    let mut p = Processor::with_segmenter(once_then_silent);
    let (shown, _) = run(
        &mut p,
        &room(W, H, true),
        W,
        H,
        MASK_STALE + Duration::from_millis(400),
    );
    assert!(shown > 0, "a fresh mask that says it's you lets it through");
    let mut f = room(W, H, true);
    p.process(W as u32, H as u32, &mut f);
    assert!(!shows_marker(&f, W, H), "once stale: covered");
    choose(Background::None);
}

#[test]
fn switching_on_and_changing_camera_let_nothing_through() {
    let _g = fresh();
    let mut p = Processor::with_segmenter(held);
    // None during a call: the frame as it is.
    choose(Background::None);
    let (shown, n) = run(&mut p, &room(W, H, true), W, H, Duration::from_millis(50));
    assert_eq!(shown, n);
    // Blur from now on: not one frame with the room.
    choose(Background::Blur(Blur::Standard));
    let (shown, _) = run(&mut p, &room(W, H, true), W, H, Duration::from_millis(200));
    assert_eq!(shown, 0);
    // One picture to another.
    choose(Background::Picture(blue()));
    let (shown, _) = run(&mut p, &room(W, H, true), W, H, Duration::from_millis(100));
    assert_eq!(shown, 0);
    // Another camera: another size, and the marker where you stood
    // before (no one there now). The old mask, and an answer about the
    // old camera's picture still waiting, don't count.
    answer_waiting_then_hold(&mut p);
    let (w2, h2) = (80usize, 60usize);
    let mut other = room(w2, h2, false);
    for y in 10..26 {
        for x in 4..20 {
            other[y * w2 + x] = MARKER[0];
            if y % 2 == 0 && x % 2 == 0 {
                other[w2 * h2 + (y / 2) * (w2 / 2) + x / 2] = MARKER[1];
                other[w2 * h2 + (w2 / 2) * (h2 / 2) + (y / 2) * (w2 / 2) + x / 2] = MARKER[2];
            }
        }
    }
    let (shown, _) = run(&mut p, &other, w2, h2, Duration::from_millis(200));
    assert_eq!(shown, 0);
    hold(false);
    choose(Background::None);
}

/// The room with the marker where you sat (the left third), and no one
/// there now.
fn marker_where_you_sat() -> Vec<u8> {
    let mut f = room(W, H, false);
    let (cw, ch) = (W / 2, H / 2);
    for y in 0..H {
        for x in (0..W / 3).filter(|x| (x / 4 + y / 4) % 2 == 0) {
            f[y * W + x] = MARKER[0];
            if y % 2 == 0 && x % 2 == 0 {
                f[W * H + (y / 2) * cw + x / 2] = MARKER[1];
                f[W * H + cw * ch + (y / 2) * cw + x / 2] = MARKER[2];
            }
        }
    }
    f
}

/// Blur on with you on the left until the model's masks come in, then
/// [`answer_waiting_then_hold`].
fn masked_with_an_answer_waiting(p: &mut Processor) {
    choose(Background::Blur(Blur::Standard));
    let deadline = Instant::now() + Duration::from_secs(10);
    while !p.have_mask && Instant::now() < deadline {
        let mut f = room(W, H, true);
        p.process(W as u32, H as u32, &mut f);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(p.have_mask);
    answer_waiting_then_hold(p);
}

/// One more answer about you (on the left of a W x H frame) lying unread
/// when this returns, and the held model answering nothing new: a picture
/// handed to the model as a frame does, whose answer no frame has taken
/// yet (a fresh one, well within MASK_STALE, or the test would pass
/// because the answer is too old rather than because it is forgotten).
fn answer_waiting_then_hold(p: &mut Processor) {
    let deadline = Instant::now() + Duration::from_secs(10);
    let input = model_input(&room(W, H, true), W as u32, H as u32);
    p.worker().unwrap().put((Instant::now(), input));
    loop {
        assert!(Instant::now() < deadline, "the model's answer didn't come");
        if let Some((from, ..)) = p.newest.lock().unwrap().as_ref()
            && from.elapsed() < MASK_STALE / 4
        {
            hold(true);
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_mask_from_before_none_doesnt_cut_out_where_you_used_to_sit() {
    let _g = fresh();
    let mut p = Processor::with_segmenter(held);
    masked_with_an_answer_waiting(&mut p);
    // None for a moment (the answer still lying there) ...
    choose(Background::None);
    let until = Instant::now() + Duration::from_millis(100);
    while Instant::now() < until {
        let mut f = room(W, H, true);
        p.process(W as u32, H as u32, &mut f);
        std::thread::sleep(Duration::from_millis(10));
    }
    // ... and blur again: you've gone, the marker is where you sat.
    choose(Background::Blur(Blur::Standard));
    let (shown, _) = run(
        &mut p,
        &marker_where_you_sat(),
        W,
        H,
        Duration::from_millis(150),
    );
    assert_eq!(shown, 0);
    hold(false);
    choose(Background::None);
}

#[test]
fn a_mask_from_before_picking_green_screens_colour_isnt_used_after() {
    let _g = fresh();
    let mut p = Processor::with_segmenter(held);
    masked_with_an_answer_waiting(&mut p);
    set_picking(true);
    let until = Instant::now() + Duration::from_millis(100);
    while Instant::now() < until {
        let mut f = room(W, H, true);
        p.process(W as u32, H as u32, &mut f);
        std::thread::sleep(Duration::from_millis(10));
    }
    set_picking(false);
    let (shown, _) = run(
        &mut p,
        &marker_where_you_sat(),
        W,
        H,
        Duration::from_millis(150),
    );
    assert_eq!(shown, 0);
    hold(false);
    choose(Background::None);
}

/// Answers only after MASK_STALE: each mask is of a picture too old.
struct Slow;
impl Segment for Slow {
    fn segment(&self, _: &[u8]) -> anyhow::Result<Vec<f32>> {
        std::thread::sleep(MASK_STALE + Duration::from_millis(200));
        Ok(vec![1.0; MASK * MASK])
    }
}
fn slow() -> anyhow::Result<Box<dyn Segment>> {
    Ok(Box::new(Slow))
}

#[test]
fn a_mask_of_a_picture_older_than_the_limit_is_never_trusted() {
    let _g = fresh();
    choose(Background::Blur(Blur::Standard));
    // Its masks would call everything you, and let the marker through.
    let mut p = Processor::with_segmenter(slow);
    let (shown, _) = run(
        &mut p,
        &room(W, H, true),
        W,
        H,
        MASK_STALE + Duration::from_millis(900),
    );
    assert_eq!(shown, 0);
    assert!(!p.have_mask);
    choose(Background::None);
}

/// A video app's result: the frame it was handed, as it is (a filter that
/// changes nothing shows what it was given).
fn app_answer(f: &filter::Frame) -> filter::Frame {
    f.clone()
}

#[test]
fn a_video_apps_frame_made_before_the_choice_never_comes_back() {
    let _g = fresh();
    filter::set_active(true);
    let mut p = Processor::with_segmenter(silent);
    // No background: the app is handed the room.
    choose(Background::None);
    let mut f = room(W, H, true);
    p.process(W as u32, H as u32, &mut f);
    let first = filter::next_frame(0, Duration::from_millis(10)).unwrap();
    let mut f = room(W, H, true);
    p.process(W as u32, H as u32, &mut f);
    let second = filter::next_frame(first.seq, Duration::from_millis(10)).unwrap();
    // Its answer to the first comes before the choice ...
    filter::put_processed(app_answer(&first));
    choose(Background::Blur(Blur::Standard));
    let (shown, _) = run(&mut p, &room(W, H, true), W, H, Duration::from_millis(50));
    assert_eq!(shown, 0, "an answer from before isn't used");
    // ... and its answer to the second after it (late).
    filter::put_processed(app_answer(&second));
    let (shown, _) = run(&mut p, &room(W, H, true), W, H, Duration::from_millis(50));
    assert_eq!(shown, 0, "nor one that comes after");
    // Answers to frames handed over since are used.
    let newer = filter::next_frame(second.seq, Duration::from_millis(10)).unwrap();
    let mut marked = app_answer(&newer);
    marked.data[0] = 1;
    filter::put_processed(marked);
    let mut f = room(W, H, true);
    p.process(W as u32, H as u32, &mut f);
    assert_eq!(f[0], 1, "the app's newest answer is shown");
    assert!(!shows_marker(&f, W, H));
    filter::set_active(false);
    choose(Background::None);
}
