---
id: TASK-1046
title: >-
  Harness: the screenshot timer ends test-mode runs after about 30 s without
  saying so
status: Done
assignee: []
created_date: '2026-12-24T01:57:00Z'
updated_date: '2026-12-24T07:17:00Z'
labels:
  - harness
  - desktop
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A harness run given a picture path (a positional .png) also starts the plain run's screenshot timer (shotTimer, HarnessMode_see_more_test.qml), unless its flag is on the timer's exclusion list. The timer opens a chat about 15 s after sign-in, takes its picture and quits OST about 30 s in. Modes missing from the list (--slash-run-test, --hide-bots-test, --search-box-test, 2026-12-23) were cut off mid-run, and the cut looked like a hang (TASK-0632's 18:35 UTC stall; TASK-0945's 20:30 Back step).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The three modes are on the exclusion list
- [x] #2 When the timer ends a run that has a test flag, it says so in the log and OST exits with an error status (3), not 0
- [x] #3 A check that fails when a mode file names a test flag the timer would cut short without saying so
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Done on shell-bundle-1224: the three modes left out of shotTimer's running (one /^--(search-box|hide-bots|slash-run)-test/ pattern); every end the timer makes goes through endRun(), which logs HARNESS-SHOT-TIMER with the run's --*-test flags (the names only, never what follows =) and exits 3 when there are any, else quits as before. tools/harness/test_picture_timer.py (lint.sh qml) checks both (drills: the pattern removed, one quit back to Qt.quit(), exit 3 made 0: each red). AC #3 as built: rather than a list of every mode the timer could cut short (an evaluation of the timer's running with node found 51 picture-taking mode flags it doesn't skip, some with = forms it does), a cut is never silent now: any such run says so and fails. A run whose mode relies on the timer's picture and has a --*-test flag now exits 3; its owner adds it to running or ends the run itself.

Which unskipped modes rely on the timer (2026-12-24 02:55 UTC; the timer's running evaluated with node for each picture-taking mode's flags, bare and with =x; then each mode file read for its own Qt.quit / Qt.exit): 32 flags aren't skipped.
- End the run themselves (the timer only matters if it fires first): --activity-test, --agenda-strip-test, --agent-answers-test, --agent-welcome-test, --cal-watch, --join-notes (call_notes_test), --calls-lines-test, --cqf-setting-test, --cqf-test, --draft-test, --find-test, --help-test, --open-channel, --call-out, --call-person, --reply-test (the timer returns early for it), --app-details, --stamp-test.
- Never end it, so the timer's picture and quit are their end. With a --*-test flag, now exit 3 with HARNESS-SHOT-TIMER: --agenda-test (calendar agent), --breakout-test (meetx), --hold-test (calls), --tile-menu-test (meetx, HarnessMode_tile_attendee.qml). Each owner either adds the flag to the timer's running and ends the run in the mode, or leaves it and reads exit 3 as the end.
- Never end it but have no -test flag, so they quit 0 as before: --breakout-watch, --consult-call, --hangup-after, --join-frames, --join-interpreter, --join-lobby-chat, --join-notes (join_notes), --join-recording-consent, --join-pages, --join-view (meetx and calls).

Closing sweep 2026-12-24: on main (76f643ddf). Proved by tools/harness/test_picture_timer.py (test_a_test_run_the_timer_ends_says_so_and_fails, test_the_slot_runs_modes_are_left_out, test_left_out_reads_both_forms).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The harness's screenshot timer now says when it ends a test-mode run (HARNESS-SHOT-TIMER) and exits 3 instead of 0 (76f643ddf). Modes run by the slot runners are left out. Proved by tools/harness/test_picture_timer.py.
<!-- SECTION:FINAL_SUMMARY:END -->
