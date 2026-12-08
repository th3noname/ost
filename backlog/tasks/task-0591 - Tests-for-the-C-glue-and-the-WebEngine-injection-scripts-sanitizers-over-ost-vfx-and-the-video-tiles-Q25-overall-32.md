---
id: TASK-0591
title: >-
  Tests for the C++ glue and the WebEngine injection scripts, sanitizers over
  ost-vfx and the video tiles (Q25 overall #32)
status: In Progress
assignee:
  - '@claude-task-0591'
created_date: '2026-12-08T00:06:00Z'
updated_date: '2026-12-08T08:56:00Z'
labels:
  - testing
  - security
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Q25 audit overall pass #32 (TASK-0569 AC #17): few of desktop/src/*.cpp's extern C functions run in unit tests or the weekly sanitizer run (contrib/sanitizers.sh tests teams-cli and ost-desktop's bins, not ost-vfx or the offscreen video tile test), and the WebEngine scripts injected into Teams' pages (loop_host.js, loop_bridge.js, ppt_host.js, video_app_frame.js) have no tests.

Built so far: ppt_cameo_stream.js has desktop/tests/ppt_cameo_stream.test.mjs; TASK-0569 (c) made CI's startup guard (tools/perf/ci_guard.sh) fail on a crash or hang at exit and added tests for richtext.cpp's formatting commands; the fuzz workspace mirrors the main [patch.crates-io] so its lockfile has no RUSTSEC-flagged zvariant (TASK-0562); fuzzing runs in .github/workflows/fuzz.yml.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 loop_host.js, loop_bridge.js, ppt_host.js and video_app_frame.js have node tests for the messages and origins they accept and refuse
- [x] #2 contrib/sanitizers.sh also runs ost-vfx's tests and the offscreen --video-item-test under ASan/UBSan
- [x] #3 richtext.cpp, webengine.cpp, videonode.cpp and clipedit.cpp's extern C functions each have at least one test that runs in CI, or a note says why one can't run without a display or device
- [x] #4 CI runs fuzz/tests/replay.rs (the saved corpus) on every PR that touches a fuzzed parser
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Node tests (node:vm sandboxes, as ppt_cameo_stream.test.mjs) for loop_host.js, loop_bridge.js, ppt_host.js, video_app_frame.js: the messages, sources and origins each accepts and refuses; fix anything a test shows, with a regression test.
2. contrib/sanitizers.sh asan: also ost-vfx's tests, and a test-harness ost-desktop built under ASan/UBSan running --video-item-test (and the new glue test) offscreen.
3. A --glue-test harness mode (offscreen QML): RichText's invokables (every ost_rich_* that takes a TextEdit), KeyTyper's typeText/drag/hover (ost_type_keys, ost_mouse_drag, ost_mouse_move); CI step in build-test. ci_guard.sh checks the quit path (ost_webengine_initialize, ost_quit_web_begin/finish). videonode.cpp: --video-item-test covers the software path; note for the RHI path (needs a GPU). clipedit.cpp: existing clip_edit test.
4. .github/workflows/fuzz-replay.yml: cargo test --manifest-path fuzz/Cargo.toml --features video --test replay on PRs whose paths touch a fuzzed parser (path filter).
5. Run the sanitizer workflow on the branch; fix findings.
6. PRs: (A) JS tests, (B) C++ glue tests + sanitizers + fuzz replay.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- PR #304 (part 1): node tests for loop_bridge.js, loop_host.js, ppt_host.js, video_app_frame.js. Fixes the tests turned up: loop_host.js threw on a commanding message whose JSON is not an object (now ignored) and took a theme that is not a string; ppt_host.js threw on goToSlide/cameo JSON null; video_app_frame.js now takes frames of whole pixels, at most 4096 a side, header inside the picture.
- Part 2: --glue-test harness mode (desktop/src/glue_test.qml) exercises RichText (ost_rich_apply/state/export/import/regions/dpr/code_runs/line_ascents/chips_load/chip_insert/chips_raw/chip_boxes) and KeyTyper (ost_type_keys, ost_mouse_drag, ost_mouse_move) offscreen; CI step in Build and test. ci_guard.sh now requires the quit line "quit: web views and profiles closed" in the log (ost_webengine_initialize, ost_quit_web_begin/finish). videonode.cpp: --video-item-test covers the software path; the RHI path needs a GPU (note in docs/security/unsafe-audit.md). clipedit.cpp: clip_edit::tests already in CI.
- contrib/sanitizers.sh asan: + ost-vfx tests, + test-harness ost-desktop under ASan/UBSan running --video-item-test (LTR, RTL) and --glue-test.
- .github/workflows/fuzz-replay.yml: fuzz/tests/replay.rs on PRs touching a fuzzed parser (path filter).
- The weekly Miri job failed on main (2026-12-06): calling::srtp AES-GCM tests call OpenSSL (foreign code); those three tests are now cfg_attr(miri, ignore).

- testpc2 (WSL, offscreen, software renderer): --glue-test 14/14 ok (a TextEdit selection drag did not select under offscreen, so the drag check uses a MouseArea: press at the start, 8+ moves with the button held, release at the end); tools/perf/ci_guard.sh found the quit line in all three runs (its timing limits failed there: testpc2 was loaded, qml_ready 62-104 s); `cargo test --manifest-path fuzz/Cargo.toml --features video --test replay` on stable: 2 passed.
<!-- SECTION:NOTES:END -->
