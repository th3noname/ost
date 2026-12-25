---
id: TASK-0944
title: >-
  Trouter: connect alongside the chat list's load, not after it, so live updates
  come sooner than Teams'
status: In Progress
assignee:
  - '@calls-agent'
created_date: '2026-12-21T14:10:00Z'
updated_date: '2026-12-23T02:05:00Z'
labels:
  - desktop
  - chat
  - calls
  - performance
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Both of OST's Trouter paths (socket.io on main, v4/c since TASK-0823) start only after the window's backend has shown the chat list ("chat list shown"), so live updates (pushes, call callbacks) wait for the list. In the TASK-0823 live check (2026-12-21) the socket opened 0.62-1.00 s (v4/c) and the endpoint was registered and listening 1.47-1.99 s after "chat list shown"; Teams desktop 26334 sends its check request 184 ms before its v4/c socket opens (chat list agent's capture, 2026-12-15). Start Trouter's check and connect alongside the chat list's load instead of after it, so OST is listening earlier than it is now, and earlier than Teams where it can be (the coordinator's "better than Teams" goal). Picked up after #833 (TASK-0823) merges.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Trouter's check request and v4/c connect start alongside the chat list's load, not after it, and nothing that needs the chat list (its kept state, the chat sync after a message loss) runs before it's ready
- [ ] #2 Time from OST's start to registered and listening is measured live against main and against Teams desktop's 184 ms check-to-socket, and is no slower on any leg
- [x] #3 Pushes that arrive before the chat list is ready are applied once it is, not lost (checked live: a message sent in the first seconds of a start shows)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Engine: trouter::reconnect_now() wakes a socket waiting out its reconnect backoff (backoff_wait, both sockets); paused-time tests.
2. Desktop: split start_push. start_push_socket() (once per process: event subscription, Better Together, room remote, listen) runs from refresh() alongside the chat list's load (start_push_early, queued so the call domain exists; not while the browser sign-in waits for its renewal). start_push, once the list is shown, takes the early subscription (pushes so far are buffered in it) and asks reconnect_now in case the early socket failed meanwhile; else starts the socket itself as before.
3. Box: tests + clippy after 0.6.1 ships (coordinator: no GitHub runs until then).
4. Live: time from start to registered/listening vs main and vs Teams desktop's 184 ms check-to-socket; a message sent in the first seconds of a start shows.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built so far (2026-12-22, local only, not compiled: laptop rule; box runs wait for 0.6.1):
- src/trouter/mod.rs: RECONNECT_NOW Notify, reconnect_now(), backoff_wait/backoff_wait_on in listen_chat and listen_calling; 4 paused-time tests (backoff_wait_tests).
- desktop/src/backend_qobject.rs: start_push_socket(), EARLY_PUSHES, start_push_early() from refresh(); start_push takes the early subscription.

Live check 2026-12-22 13:14-13:26 UTC (linuxlt, test3 profile meetx3, test1 sender; GitHub release test-harness builds main e754f107b vs branch 37423df3e, alternated, 6 starts each; ms after the start command; results in ~/.cache/ost-agents/calls/t0944live/out/run-20261222T131356Z):
- Listening ("Trouter connected"): main 20992 21284 19894 19315 20733 20333 (median 20533); branch 22715 26826 21419 25153 21779 20360, C3 21737 (median 22247). AC #2 FAILS: the branch is no faster, by median slower.
- Why: refresh(), where start_push_early runs, comes only ~40 ms before "chat list shown" (17.6-19.0 s), not at the list's read (1.6-4.3 s); the log is silent from ~+3 s to ~+18.5 s (the window's load). The branch also waited longer before connecting (list shown to Connecting WebSocket: main 354-533 ms, branch 206-1608 ms, over 1 s in 4 of 7) and had two slow handshakes (5.4 s, 6.8 s; main at most 1.5 s).
- AC #3 passes: test1 sent at +5.5 s into a branch start; it came as a stored push when the socket connected (+21.7 s) and shows in the 1:1 and the chat list.
- Next: start the push channel where the list is read (Rust, ~+2 s), not from refresh(); find out what the ~15 s before the window is up are.

2026-12-22 13:52-14:01 UTC re-measure WITHOUT QML_DISABLE_DISK_CACHE (linuxlt quiet, ost-test1 in spatest, release test-harness builds main e754f107b and this branch 37423df3e, each with its own QML cache, 4 alternating starts after a prime; ms from the start command). The 13:14 numbers above are void as times: that run had QML_DISABLE_DISK_CACHE=1, which recompiles all QML from source and holds the Qt thread for ~16 s (the silent +3 to +18.5 s), and start_push_early waits on the Qt thread, which is why its start landed 40 ms before "chat list shown" and why two handshakes took 5-7 s.
- main: listening 3283/3747/4687/3793 (median 3770), 1091-1507 ms after "chat list shown" (median 1174); chat list shown median 2659.
- branch: early start at 928-944 ms, before the list is read (1655-2480); socket open 1453-2090; listening 2772/3463/2815/2822 (median 2818), from 168 ms before to 391 ms after "chat list shown" (median +198); chat list shown median 2784 (+125 ms against main, list read +270 ms).
- AC #2: listening ~950 ms sooner (median), at the list rather than ~1.2 s after it. The start already happens before the list is read, so moving it to the Rust list read isn't needed. Handshakes: socket open to listening 1.0-1.4 s on the branch, none slow.
- Open point: the chat list now shows ~125 ms later (the push connect overlaps its read); 4 starts each is too few to call that.

2026-12-22 18:55-19:05 UTC: the 125 ms check (linuxlt quiet, ost-test1 in spatest, release test-harness builds main e754f107b vs this branch 37423df3e, each its own QML cache, a prime each then 12 rounds ABBA; results in ~/.cache/ost-agents/calls/t0944live/out/ls-20261222T185510Z):
- Chat list shown, branch minus main per round: +1120 +185 +440 -1652 -306 -197 -1122 +294 -96 +429 -423 -125 ms (median -110, mean -121); the branch was later in 5 of 12. Medians: main 3277, branch 3146. The list read alone: median difference -10 ms. No delay: the +125 ms of the 4-start run was noise (the spread between rounds is +-1.6 s).
- Listening: branch sooner in all 12 rounds, by 581-4640 ms (median 1512); medians main 4706, branch 3156. AC #2 holds.
- Main's chat-list phases (4 starts with Qt's start-up marks; ms after the start command): first chat-list request at 493-1417 (QML ready ~600, first frame ~1000); the CSA endpoint 401 (140-340 ms) and the chatsvcagg 401 (150-300 ms) before the endpoint that works; reading 486 chats in 12 pages 900-1200 ms; the meeting-chat-kinds read 430-640 ms; to "overview loaded" ~300 ms; shown 20-80 ms later. The two refused endpoints cost ~0.4-0.6 s of every start: a separate task.

Built so far (PR #891, 064a2af40): the socket starts alongside the chat list's load. Boxes: the full suite on testpc2, e4e3fabea: 4045 passed; 1 failed (the port-9 test, fixed in 064a2af40); both clippys green. net::timing_tests 5/5 on macmini with the fix, both clippys green. CI green, Codex clean. AC #1 and #3 hold. AC #2 holds against main (12-round ABBA above). Still open: the Teams leg, i.e. OST's check-to-socket time against Teams desktop's 184 ms. OST's log doesn't time its Trouter check request, so this needs one more start with the net timing on (the check request and the socket's open in one log).
<!-- SECTION:NOTES:END -->
