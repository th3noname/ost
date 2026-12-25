---
id: TASK-0849
title: >-
  Chat-service request rate as Teams 26304: measure OST and Teams (start-up,
  opening chats, idle) for the same account and cut OST's bursts
status: Done
assignee:
  - '@compose-agent'
created_date: '2026-12-17T00:37:00Z'
updated_date: '2026-12-23T14:13:00Z'
labels:
  - parity
  - performance
  - desktop
  - network
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up from issue #671: OST got HTTP 429 from the chat service (Retry-After up to 180 s) where Teams desktop on the same account didn't, which is a performance-parity bug in itself. Suspects: the five GETs each chat open makes at once (timeline page, conversation, read horizons, rc metadata, pinned ids; TASK-0457), the start-up reads (chat list pages, unread states, mentions, activity), and reloads on pushes. Teams desktop 26304 is the reference: its requests per second and burst shapes in the same situations, read over CDP on every page and worker target.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 OST's and Teams 26304's chat-service requests are measured for the same account at start-up, while opening 10 chats in a row, and idle for 10 minutes (counts, bursts, per endpoint), and written in docs/perf
- [x] #2 OST makes no more chat-service requests than Teams in each situation, or the remaining difference is explained, and no burst draws a 429 that Teams doesn't
- [x] #3 A regression test or CI check holds the request count of a chat open
- [x] #4 The open chat applies pushed edits, deletes, reactions, files and read receipts in place with no chat-service read, as Teams 26304 does; what it can't apply reads the newest page alone; a request-count test holds it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built so far (the #671 PR):
- Randy's 0.6.0 log (field agent): 7 real 429s in 5h50m. Trips 2-7 each followed bursts of "chat push chats=1 new=0/1", each push reading the whole list (2 pages), up to 10 reads in about 3 min. Trip 1: six chats opened and marked read in 17 s. In 0.6.0 a push read the list unless every chat it named was settled by a whole new message.
- event_hub::ListChange / ChatPush::list_changes classify each push.
- push_list_read decides: a read receipt or your own read's echo (note_own_read / own_read_echo, 20 s) reads nothing; row facts read later; what a row shows at once reads soon.
- ListReadPlan: one read per burst, 2 s after its last push (at most 10 s after its first); reads no closer than 10 s (soon) or 30 s (later).
- Logging: classes at debug, and a line a minute at info ("chat pushes in the last minute").
- The TASK-0492 agent listed the row facts #627 leaves to the list read (non-whole messages from anyone, edits or deletes of the newest message, hidden, name, members, muted, liveCall, requests); they all still get it.
- Still to do: AC #1 to #3 (measure against Teams 26304; a request-count check).

- 2026-12-17 15:00-15:29 UTC measurement (scripted test3 -> test2 traffic, 5:52 windows, chat-service + CSA requests): Teams 26304 6 (all PUT read horizon); OST main (32adb6b4) 215; OST with #694 161 (22 full open-chat re-reads x 6 requests; list reads 8 + 4 CSA). Start until quiet: Teams 12 (0 thread reads), OST 66-71 (12-13 thread reads). Idle 60 s with a chat open (13:40 dry run): Teams 0, OST 0.
- AC #4 (this PR, task-0849-apply-pushes): event_hub chat_events; the open chat applies new/changed messages (text, rich text, files; NewMessage and MessageUpdate) and read receipts in place (apply_pushed, apply_pushed_to_open, seen_after_receipt); what it can't apply reads the newest page alone (load_messages page_only with the last full read's facts, rcmetadata, pins and Seen), logged once a kind at debug; pushed changes after a page was asked for win over its copy; the per-minute line's new_message field.
- Tests: coverage flow chat_push_apply (run.py requests step: page, read horizons and rcmetadata read once across an edit, reactions, a receipt, an echo, a delete and a file; a card costs one page read); a_push_applied_in_place_shows_what_a_page_read_would; a_push_says_what_an_open_chat_applies_in_place. GitHub: clippy clean, 4426 tests pass.

2026-12-19: testpc1 and testpc2 now run Teams 26334.1703.5459.7547, so the AC runs measure against 26334 (the title's 26304 is the version first measured).
- AC run, 09:25 UTC (testpc2, OST Test 2; OST built from main 827168e43 + #740 + #764):
  - start-up 120 s: OST 36, Teams 8;
  - idle 10 min: OST 30 (the open chat's read horizons every 20 s), Teams 0;
  - opening ten chats: not valid (the two clients opened different chats; a script fault), re-run at 13:20 UTC.
  - No 429 on either side.
- docs/perf/chat-service-requests.md holds the counts and what is left.
- AC #3: a_chat_open_reads_its_thread_once (desktop/src/backend_net_tests.rs, #741).
- AC #4: #726, with the chat_push_apply coverage flow.

- Re-run, 13:20 UTC (testpc2, OST Test 2, Teams 26334.1703.5459.7547). OST build: main 69272b56f with #740, #764 and #778, built on linuxlt (build id 2bd993ea…). Both clients opened the same ten chats (Teams' first ten rows).
  - Opening ten chats: OST 89, Teams 22.
  - Idle 10 min: OST 0, Teams 0 (the receipt poll is gone with #778).
  - No 429.
- Every remaining difference is explained in docs/perf/chat-service-requests.md, with its follow-up.

- Correction (2026-12-19 16:00 UTC): Teams' count for the ten opens is 11, not 22. The recorder attached to some targets twice in `record` mode, so each request was logged twice; cmp849.py now counts a request once per target and millisecond, and the recorder attaches once. Start-up (record-launch) and idle were not affected.

- Correction (2026-12-20): the three second rounds in the 13:20 opens came from the measuring harness. Its js command ran as a QML binding and selected the chat again (#796). So about 15 of OST's 89 requests were harness-made. docs/perf says so.

2026-12-23 13:21-13:39 UTC, testpc1, OST Test 3, chat-service requests from the client's debug log: main 2b0b7cbe9, a start with a profile signed in minutes before (warm): 40 in the first 120 s, all in the first 10 s (12 conversation pages, 11 thread reads, 10 message pages, one user properties read), no 429. The 0.6.x line (0.6.3 plus local fixes) on a fresh sign-in: 137 in 120 s, 135 in the first 20 s, 113 of them thread reads for 66 conversations; a 429 after 16 s (144 s hold). Main's fresh sign-in (15 in 120 s, #764) wasn't measured again.

Correction to the 13:21 count above: the client logs "Chat GET" before the chat gate, so the 0.6.x line's 137 lines include calls the gate refused locally during its hold and never sent. Of the 113 thread lines, 62 fell inside the hold; 51 thread reads reached the service.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
OST's chat-service requests are measured against Teams desktop for the same account, and the write-up is docs/perf/chat-service-requests.md (linked from docs/perf/benchmarks.md).

Teams version: the test PCs moved from 26304 to 26334.1703.5459.7547 during the task, so the start-up, opening and idle runs measure 26334. The burst was measured against 26304.

What was cut (each change in its own PR):
- The scripted 5-minute burst went from 215 requests to 9 (7 with #726's delete fix; Teams 6).
  - #726: the open chat applies pushed edits, deletes, reactions, files and read receipts in place.
  - #732, #733 and #740: no list read and no timed suggested-reply reads after a push.
  - #741: one shared thread read for an open.
- A fresh sign-in went from 33 requests in 6.5 s, with a 429, to 15 in 120 s with none (#764).
- Idle went from 30 to 0 (#778, the open chat's receipt poll).
- No run since #726 and #764 has drawn a 429; Teams drew none.

Measured, 2026-12-19 (testpc2, OST Test 2):
- Start-up, first 120 s: OST 36, Teams 8.
- Opening ten chats: OST 89, Teams 11.
- Idle 10 min: 0 for both.

The write-up explains each remaining difference: Teams works from its own store and CSA's delta, while OST re-reads the chat list's older slices, the 48: streams, and each chat's page, thread and metadata. Each one has a follow-up task there.

Tests:
- AC #3: a_chat_open_reads_its_thread_once (#741).
- AC #4: #726's in-place apply and the chat_push_apply coverage flow.
<!-- SECTION:FINAL_SUMMARY:END -->
