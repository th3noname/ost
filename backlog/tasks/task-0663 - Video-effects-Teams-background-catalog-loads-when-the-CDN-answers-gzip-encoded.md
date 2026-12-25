---
id: TASK-0663
title: >-
  Video effects: Teams' background catalog loads when the CDN answers
  gzip-encoded
status: Done
assignee:
  - '@meetx'
created_date: '2026-12-10T11:20:00Z'
updated_date: '2026-12-24T03:09:00Z'
labels:
  - video-effects
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Refreshing Teams' background catalog logged "background catalog: invalid utf-8 sequence of 1 bytes from index 1" (TASK-0492's AppImage run on linuxlt, 2026-12-10 11:08 UTC): Teams' CDN (statics.teams.cdn.office.net) can answer with content-encoding: gzip whatever was asked (as it does for the reactions' sprite sheets), and OST's plain HTTP client has no decompression, so the gzip bytes (1f 8b …) were read as the JSON. The catalog then fell back to the cached copy, or to nothing on a first run.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A gzip-encoded catalog answer (content-encoding: gzip, or gzip bytes without the header) loads fully, capped after inflating
- [x] #2 A gzip-encoded background download is inflated the same way
- [x] #3 A test serves the catalog gzip-encoded and gets every entry
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Cause: the log on linuxlt (~/ost-build-idle0492, 11:08:10 UTC) reads "invalid utf-8 sequence of 1 bytes from index 1": gzip's 1f 8b. Teams' CDN answers animated.json gzip-encoded (1848 bytes for 22005) to a client that asks for it, and an edge can send it that way unasked (as emoticons.rs already saw for the sprite sheets); OST's reqwest has no decompression feature.
- net::read_capped_decoded inflates a `content-encoding: gzip` body (capped after inflating too); the catalog also inflates gzip bytes sent without the header (JSON never starts 1f 8b). Background downloads use read_capped_decoded. emoticons' own gunzip moved to net.
- Tests: video_effects a_gzip_encoded_catalog_loads_fully (the CDN's real gzip answer, 76 backgrounds, 6 animated, as a fixture), net gzip_encoded_bodies_are_inflated_within_the_cap.

- 2026-12-24 (test-infra, closing check on main c086318e5): read_capped_decoded (src/net.rs), its use by load_catalog and the background download (desktop/src/video_effects.rs) and both tests are on main.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Teams' background catalog and its backgrounds load when the CDN answers gzip-encoded.

- net::read_capped_decoded inflates a content-encoding: gzip body, capped after inflating; the catalog also inflates gzip bytes sent without the header. Background downloads use it; emoticons' gunzip moved to net.
- Tests: video_effects a_gzip_encoded_catalog_loads_fully (the CDN's real gzip answer: 76 backgrounds, 6 animated) and net gzip_encoded_bodies_are_inflated_within_the_cap (a mock server answering gzip-encoded, with and without the header, and past the cap).
<!-- SECTION:FINAL_SUMMARY:END -->
