---
id: TASK-1029
title: >-
  A chat opened while the chat service holds calls loads when the hold ends
  (0.6.x)
status: In Progress
assignee:
  - '@compose'
created_date: '2026-12-23T13:51:00Z'
updated_date: '2026-12-25T06:14:00Z'
labels:
  - compose
  - 0.6.4
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
On 0.6.3 a chat opened while the chat service throttles (a 429 seconds into a first sign-in, the gate holding calls up to 144 s) stays empty until another chat is opened: the open chat's page is refused during the hold, and its load's error only sets the status line. Seen live 2026-12-23 13:23 UTC on testpc1 (OST Test 3). Main asks again by itself since issue #671; this is a small part of that for 0.6.4, its names and behaviour kept close so the merge-back takes main's.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The open chat's failed load is asked for again by itself: after a throttle when the hold ends (Retry-After, a little spread), after an error that may pass 5, 15, 30 and 60 s on, then no more
- [ ] #2 Never for a chat no longer open, never two loads of one chat at once, never after a sign-out or under another sign-in, never for an error waiting won't change (403, 404)
- [x] #3 The status line clears once the load works
- [ ] #4 Tests: throttled then fine, chat left while waiting, signed out while waiting, 403 not asked again; a red drill
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Closing sweep 2026-12-24: in v0.6.4 (release/0.6.4), main with the merge-back. #1 by 63b78b465 (desktop/src/backend_net_tests.rs::a_chat_opened_while_throttled_loads_when_the_hold_ends, ::a_chats_failed_load_is_asked_again_only_when_it_may_pass); #3 by ff4374e06 (::a_chats_load_clears_only_its_own_error_from_the_status_line). Not proven: #2, no test for two loads of one chat at once; #4, no red drill recorded.

- 2026-12-25: what the window shows during a hold: the pane now shows a spinner ("Loading messages") while the open chat's read runs or waits in the gate with nothing shown yet; ChatBackend.messagesLoading (set with messages_load). tst_messages_loading.qml with three red drills.

- Teams 26334: its message list (module 311355, virtual list) draws a spinner (data-testid virtual-list-loader) at the edge it loads and a centred slot; no delay constant was found for it. OST's 300 ms before the spinner is its own choice (a quick load doesn't flash it), not Teams'.

Built so far (#972): the pane's spinner while the open chat's read runs or waits in the gate with nothing shown (ChatBackend.messagesLoading, 300 ms before it shows, gone at once when the read ends; a quick chat switch can't clear the new chat's flag: the load's seq guards it), tst_messages_loading.qml. Left: AC #2 (a test for two loads of one chat at once), AC #4 (a recorded red drill for the re-ask tests), and the spinner's look during a real hold (live).

- Seen on main's state, 2026-12-25 02:24 UTC (slot sc2 on testpc2, main be65f3dcb's release harness build, OST Test 2's second fresh sign-in within 25 minutes, --meeting-details-test opening "OST calendar test: created from OST" about 02:24:44-47): the chat service held calls from 02:24:45.45 (7000 ms; the start's older-conversations and 48:mentions reads got 429) and again from 02:24:52.70 (3000 ms). The open chat's own read waited in the gate ("asking again", 4000 ms) and was not lost: "messages loaded ok=true" at 02:24:56.86, about 4 s after the second hold ended, then "marked read"; no status line in the log. While it waited (the harness's picture at about 02:24:53-56, ost-md-header.png) the chat pane was empty with no sign of the wait: no "loading", no status line, the header without its meeting (chatMeetingJson still empty). So #1 holds on main for a read held by the gate; what the window shows during a hold (nothing, for about 10 s here) is open.
<!-- SECTION:NOTES:END -->
