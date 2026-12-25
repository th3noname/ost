---
id: TASK-1084
title: >-
  With a background or blur chosen, the camera sends the real room until the
  effect is ready (0.6.5)
status: Done
assignee: []
created_date: '2026-12-24T07:26:00Z'
updated_date: '2026-12-25T01:23:00Z'
labels:
  - privacy
  - calling
  - video-effects
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the moment blur, a picture or an animated background is chosen, no camera frame showing the real room may leave OST. Since v0.1.0 ost_vfx::Processor::own_effects() returns the frame unchanged while it has no segmentation mask (the model loading, before its first answer), when the model never starts or its worker dies, when an animated background has no frame yet, and while a chosen picture is still loading or cannot be loaded (the settings then say None). So the first frames after the camera turns on, and in the worst cases the whole call, show the room the person chose to hide. Found on 2026-12-24 while checking that Decorate turns the video on only once its background is in use.

Soft focus or brightness alone, and presenter modes without a background, stay as they are. The still Decorate sends is meant to be the camera as it is.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 With blur, a picture or an animated background chosen, no frame leaves before the first mask: the whole frame is covered (the background blur, or the picture alone)
- [x] #2 When the segmentation model never loads or its worker stops, frames stay covered for the rest of the call, one log line says why, and the user is told with an existing notice if there is one
- [x] #3 An animated background with no frame yet (or ever) is covered with blur, never sent as it is
- [x] #4 A background that is chosen but not loaded yet, or cannot be loaded, is a state of its own that covers the frame (joining with the camera on, turning it on, after a restart), not None
- [x] #5 Switching from none to blur or between pictures during a call, changing the camera and a new frame size never let an uncovered frame through
- [x] #6 Every path a camera frame leaves by (call, meeting, pre-join into the call, recorded clip) is covered; Green Screen with a set colour keeps its own path
- [x] #7 Unit tests for each case with a drawn frame whose marker colour never appears in an output frame, each with a red drill
- [x] #8 Measured with the drawn camera on linuxlt: how many frames, and for how long, showed the marker before the fix, and 0 after
- [x] #9 A camera still sending while the avatar takes over is covered like any camera's frames: whether frames are the avatar's is decided by the device they come from, not by the avatar being on
- [x] #10 A video app's (Frames, Styles) result made from a frame before a background began to cover is never put over a covered frame, whether it came before the choice or late after it
- [x] #11 Standout and Reporter without a mask to trust (the first frames, a model that never loads or stops) send everything as background, never the camera's picture; the avatar's frames are left as they are
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Ported from 0.6.5 (vfx-cover-0650, 5494c2364..c003d6913) into main's own structure (MediaPipe model 256x144, MASK 192, frames waiting up to 15 ms for their own mask), one commit per case:
1. No mask, no picture sent uncovered: Processor covers the whole frame (the picture alone, or a blur of it all) with no trusted mask; a model that never loads or whose worker stops (WorkerEnd guard) stays covered, one log line, model_failed(). seal() in the call sender after the self-view's copy. Stand-in models through a Segment trait (Processor::with_segmenter).
2. Background::Loading: a chosen picture still loading or that can't load covers (desktop while_loading), not None.
3. avatar_frames(bool) from the device (SendConfig avatar), not avatar::active().
4. Standout/Reporter without a mask: all background (luma 0, chroma 128).
5. Masks carry their picture's time: MASK_STALE 2 s; reset() on None, picking, a new frame size; answers about pictures before the reset not taken.
6. Video app filter: accept_from / last_hidden, put_processed seq check, desktop answer_to.
7. The video effects pane's banner when person segmentation stopped (videoEffectsStopped(), cleared when a worker delivers a mask again).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Port to main (2026-12-24, branch task-1084-main-cover):
- 0.6.5's evidence (vfx-cover-0650): 16 cover tests, 14 red drills each alone; #8 on linuxlt before 35 of 562 frames (blur) and 31 of 846 (picture) showed the marker, after 0 of 568 and 0 of 830. Its notes on #6 hold on main too: call and meeting share the camera sender (process, self-view, seal, presenter effect); pre-join's camera preview (CameraPreview) only shows locally; the clip recorder's ClipMask starts all background (desktop/src/clip_mask.rs).
- Main's own: vfx/src/cover_tests.rs, 21 tests (the 16 ported, plus loading with a mask, a model working again, the avatar, the video app, Standout/Reporter as their own). The stand-in model answers in main's mask format (256x144 into to_mask). Main's frames wait up to 15 ms for their own mask, so with an instant stand-in an old answer is never the newest: the None/picking/camera tests hold the stand-in (HOLD) so the old answer is all there is (their drills were GREEN before that). Main's lib_tests that asserted the old behaviour (no mask: frame as it is; animation without a frame: as it is; avatar::active skipping a camera) now assert the cover.
- Base at 69218d17c (tests-bin ost-vfx): "BASE OK: 146 ran, 0 failed" three times. Desktop harness-tests video_effects: "BASE OK: 21 ran, 0 failed" (a_picture_loading_covers_the_camera, filter_frames_round_trip_through_the_wire_format ok). CI qmllint: "880 files, 8646 findings, 0 above the baseline". node video_backgrounds 13/13.
- Red drills by bin/drill-verdict, grouped by independent code paths (one GitHub run per group; each named test RED, the also-failed ones only the same group's reverts):
  - X (no-mask cover removed): before_the_first_mask, a_model_that_never_loads, a_worker_that_stops.
  - Y (Loading and frameless animation return; avatar by avatar::active(); presenter fill removed): a_background_still_loading, an_animation_without_a_frame, a_camera_still_sending_while_the_avatar, standout_and_reporter.
  - Z (mask age filter, stale check, reset() off; filter accept_from off; seal a no-op): a_mask_that_stops_being_renewed, switching_on_and_changing_camera, a_mask_from_before_none, a_mask_from_before_picking, a_mask_of_a_picture_older_than_the_limit, a_video_apps_frame, picking_green_screens_colour.
  - V (MODEL_FAILED not cleared; keyed off): a_model_working_again_takes_back_that_it_failed, green_screen_with_its_colour_set_needs_no_mask.
  - W, desktop (while_loading keeps None; answer_to unclamped): a_picture_loading_covers_the_camera, filter_frames_round_trip_through_the_wire_format.
  - The banner's node test, its line removed: "✖ Banners: ..." (1 fail; drill-verdict doesn't read node output).
- #2: the log line "ost-vfx: person segmentation stopped: ...", and on main the video effects pane's banner "Background effects stopped working, so your background covers your whole video, you included. Turn your camera off and on to try again." while a background applies; it goes away once a worker delivers a mask again (each camera start loads the model again). 0.6.5 has the log line only.
- #8 on main: to measure (examples/vfx_cover_measure, before = feb83d181).

#8 on main, measured 2026-12-24 15:42-15:46 UTC on linuxlt with the drawn marker room as the only camera (pwcam ost-meetxcam, picture sha256 3425df8239b7c74a checked), examples/vfx_cover_measure, 5 camera starts of 6 s each per background, frames taken as the call's sender takes them (processed, then sealed):
- before (feb83d181, binary 6e39b5e006f5a29e): blur 19 of 909 frames showed the marker, the last 59 ms after the camera's first frame; picture 21 of 909, the last 69 ms after.
- after (this branch, binary 163921852565e591): blur 0 of 909, picture 0 of 909.
The camera was stopped after; nothing was saved or sent. Output: ~/.cache/ost-agents/meetx/vfxcover/meas-main-1224.txt and meas-mainafter-1224.txt.

On 0.6.5:
- Holes found besides the listed ones: Green Screen colour picking sent the raw frame to the call (seal() after the self-view copy); the fill path could resend a frame from before the choice; a mask that stops being renewed (MASK_STALE 2 s); an in-flight mask from another camera/size (epochs).
- Coordinator review (2026-12-24): avatar switch (the camera sender runs on until set_camera(false) has the call lock) and video app results from before the choice added as #9 and #10.
- AC #6: the clip recorder keeps its own ClipMask, which starts at 0 (all background) and stays so without a model, so it is covered already; changing the camera makes a new VideoSender with a new Processor.
- AC #2: no existing notice fits (Teams has only "Video effects are unavailable while using advanced present layout."), so for 0.6.5 it is the log line; model_failed() is there for a later notice.
<!-- SECTION:NOTES:END -->
