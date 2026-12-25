---
id: TASK-0659
title: >-
  LGPL FFmpeg in the AppImage: H.264 clips through OpenH264 or hardware instead
  of x264
status: To Do
assignee: []
created_date: '2026-12-10T05:25:00Z'
updated_date: '2026-12-24T06:06:00Z'
labels:
  - security
  - licensing
dependencies:
  - TASK-0655
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The AppImage's FFmpeg (desktop/packaging/build-ffmpeg.sh, TASK-0655) is GPL-3.0-or-later only because of x264 (with OpenSSL, --enable-version3). OST is MIT; an FFmpeg without GPL parts is LGPL-3.0-or-later, which suits it better (coordinator, 2026-12-10).

Where x264 is used today: desktop/src/clipedit.cpp asks for libx264 by name (preset veryfast, crf 23) and falls back to any H.264 encoder (what Fedora's FFmpeg, which has no x264, already does); desktop/src/clipframes.cpp lets Qt Multimedia pick (hardware VAAPI/NVENC, else software). Teams records clips through Chromium's MediaRecorder (OpenH264 or hardware).

Build FFmpeg without x264 and with libopenh264 (Ubuntu's BSD build, or OpenH264 built from Cisco's source), set an OpenH264 bitrate matched to Teams' clips in clipedit.cpp, and prefer hardware encoders where they work. No trade-offs: clip quality and file size must match Teams side by side.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 build-ffmpeg.sh configures FFmpeg without --enable-gpl and without x264; BUILD-INFO and BUNDLED-LIBRARIES.md say LGPL-3.0-or-later
- [ ] #2 Clips rendered by the clip editor and recorded by Qt Multimedia encode with OpenH264 or a hardware H.264 encoder, at a bitrate matched to Teams' own clips
- [ ] #3 Side-by-side check against Teams desktop: same resolution and frame rate, equal or better visual quality, file size no larger, for a camera, screen and editor-rendered clip
- [ ] #4 THIRD-PARTY-NOTICES, the release notes and the VEX are updated for the licence and the removed x264
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Closing sweep 2026-12-24: not started: build-ffmpeg.sh:138-139 (main, release/0.6.4, v0.6.3) still passes --enable-gpl --enable-libx264, BUILD-INFO says GPL-3.0-or-later; clipedit.cpp ENCODERS still has libx264; no side-by-side, no THIRD-PARTY-NOTICES, release notes or VEX change.
<!-- SECTION:NOTES:END -->
