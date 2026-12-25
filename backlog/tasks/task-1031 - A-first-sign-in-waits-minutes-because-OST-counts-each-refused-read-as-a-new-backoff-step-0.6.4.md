---
id: TASK-1031
title: >-
  A first sign-in waits minutes because OST counts each refused read as a new
  backoff step (0.6.4)
status: In Progress
assignee: []
created_date: '2026-12-23T14:14:00Z'
updated_date: '2026-12-23T22:32:00Z'
labels:
  - 0.6.4
  - chat-service
  - throttle
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
0.6.3, fresh sign-in as OST Test 3 (2026-12-23 13:21 UTC): the chat list names its group chats by reading their members, four at a time. The chat service refused four reads at once (Retry-After 9 s). The chat gate counted each refusal as a new step of the backoff, so when the names retry 0.1 s after the 9 s refused again without a Retry-After, the gate held every chat-service call for 136-144 s (steps 5-8). The 113 thread requests in the log were mostly calls the gate refused locally (51 were sent). The names left unread stayed Unknown for the whole session: nothing read the list again.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 One backoff step per hold: refusals answering calls sent before or during a running hold keep that hold step; a longer Retry-After during a hold still extends it
- [x] #2 The names reads stop while the gate holds longer than it waits out (2 s); names read so far are kept and the list is returned without waiting
- [x] #3 After such a hold the list is read once more a few seconds after the hold ends (once per hold, same sign-in), its names read one chunk of four a second
- [x] #4 Tests and red drills for both commits; CHANGELOG line
- [x] #5 Live on testpc1 (test3 fresh sign-in): no hold longer than the service asked or one step; the first chat loads within seconds
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Box run (2026-12-23): clippy --workspace --all-targets and -p ost-desktop --features test-harness clean (Mac mini, MacBook); teams-cli lib tests for gate/backoff/names/throttle/the chat list: 165 passed, 0 failed (linuxlt). New: client net_tests reads_refused_together_are_one_step_of_the_backoff (step 2 = 3 s, not step 5 = 136 s; a 60 s Retry-After during the hold still lengthens it); chat net_tests the_chat_list_as_teams_lists_it block 6 (12 untitled chats, the second four refused with a 4 s wait: 8 reads sent, the first four named, back within 2 s; a list read after the wait names the rest one chunk a second, nothing left). Red drills (linuxlt): one step per hold taken out -> the step test fails (client_net_tests.rs:774); the names' stop taken out -> block 6 fails (the list waited); the pacing taken out -> block 6 fails (the read after the hold under 1 s). The test is a block of the chat list test because that test's kept older slices are the process's. Live: testpc1, OST Test 3 fresh sign-in, 2026-12-23 22:25-22:55 UTC (with TASK-1029's retry in the binary).

Live on 0.6.4 (0dd4bd0df), testpc1, 2026-12-23 22:25 UTC, OST Test 3 fresh sign-in, chat opened by its link 3 s after the list: four member reads refused together with Retry-After 8 s held the gate 8 s once; one 429 right after drew one backoff step of 3 s; longest hold 8 s (0.6.3: 9 s then 136-144 s). List shown about 7 s after its first request; the open chat's first read refused locally during the hold, its retry at +6.1 s loaded it (read mark about 9 s after opening). The names left were read again at the hold's end + 5 s (3.8 s after the chat's retry), 22 thread reads four at a time about 1.2 s apart in 7 s, no new 429. Not covered: a message arriving during the run. PR #902 comment 8011381155.
On main (this merge-back): main's names design (TASK-0868) replaces AC #2/#3's pacing and re-read: named chats aren't read, untitled ones four at a time TITLE_READ_GAP apart, a long hold leaves the rest, the desktop's re-read is main's reload_chats_soon; the one step per hold (AC #1), teams-cli chats' and the TUI's read after a hold stay, on main's chat_names_left().
<!-- SECTION:NOTES:END -->
