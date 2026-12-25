---
id: TASK-0838
title: >-
  Log the silent sign-in renewal's start and outcome where default logs show
  them
status: In Progress
assignee:
  - '@claude-shell'
created_date: '2026-12-15T16:04:00Z'
updated_date: '2026-12-25T04:23:00Z'
labels:
  - desktop
  - auth
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Live 2026-12-15 16:00 UTC (testpc1, profile shellt1, its browser sign-in's 24-hour refresh token ended): OST renewed the sign-in silently in its web view within about 27 s of launch, but the default log (WARN and up) shows only 'The sign-in ended (its refresh token was refused): signed out'. The renewal's 'renewing the sign-in silently' line is INFO, so the default log never says the renewal ran or how it ended. Next time one of the agents' profiles expires naturally, record the window during the renewal (a few frames) to show whether the sign-in page flashes, and note it here.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The silent renewal's start and its outcome (renewed, or the sign-in page needed, with the reason) are logged once each at a level the default log shows
- [x] #2 A unit test covers the outcome line for both results
- [ ] #3 The next natural expiry of a test profile is recorded (a few frames of the window during the renewal), and whether the sign-in page flashes is noted here
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Live in the same slot (s0040, 2026-12-25 00:44-00:46 UTC, new build 2b5e13af1 at the default log level, RUST_LOG unset): the start ('silent sign-in renewal started (the refresh token ends soon)'), the outcome when the page didn't load ('not renewed (the sign-in page didn't load: error -111); the sign-in kept, tried again at the next check') and the outcome renewed ('silent sign-in renewal: renewed') each once in the default log; the file log at INFO has the renewed line once. #1 checked; #2 checked (renewal_log's unit tests, the outcome line for renewed and for the sign-in page needed, green on winpc for the release line and as standalone rustc tests of main's files; main's own unfiltered run is still to come). #3 not: this was a forced expiry (the token's end set back), not a natural one.

Built so far (#959): the silent renewal's start and its outcome (renewed, or not renewed with the reason) are logged once each at WARN, which the default log shows, with unit tests for both results (#1, #2). Left: #3, the next natural expiry of a test profile recorded (a few frames of the window during the renewal) and whether the sign-in page flashes.
<!-- SECTION:NOTES:END -->
