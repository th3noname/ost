---
id: TASK-0955
title: >-
  Calls: Call and share (Ctrl+Shift+E) shares only in the call it started, never
  the next call that connects
status: Done
assignee:
  - '@calls-agent'
created_date: '2026-12-22T01:09:00Z'
updated_date: '2026-12-22T19:03:00Z'
labels:
  - calls
  - bug
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the TASK-0946 sweep (2026-12-22) of window- and backend-wide values the next chat, thread or account switch consumes. Main.qml callAndShare() sets shareWhenConnected and calls startCall(); it is cleared only when the call state goes to ended or empty. When start_call_with refuses (a call already ringing or connecting), the flag stays set and the next call that connects starts screen sharing (the system picker still asks). v0.6.0 and main; main only.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The share is bound to the call callAndShare started; a refused start clears it
- [x] #2 Test with a refused start and a later call; red drill: the old flag starts sharing in the later call
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Fixed in 0.6.2 by #858 (release/0.6.2, merged back to main here): CallAndShare.qml binds the share to the call callAndShare() started, and a refused start clears it, so a later call never starts sharing. Its test covers a refused start followed by another call (red drill: the old flag shared in the later call). Shipped in v0.6.2 (GHSA-x626-p43c-rhw3).
<!-- SECTION:FINAL_SUMMARY:END -->
