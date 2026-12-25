---
id: TASK-0852
title: >-
  Message hover bar: shown over the bubble, not anywhere in its row, and moving
  at once to the next message, as Teams
status: Done
assignee: []
created_date: '2026-12-17T01:39:00Z'
updated_date: '2026-12-24T03:09:00Z'
labels:
  - chat
  - ux
  - perf
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Randy, from his own use of 0.6.0: the message hover bar (reactions, reply, more) pops up when the pointer is anywhere in the message's row rather than over the chat bubble, and when the pointer moves to another bubble the bar takes a long time to catch up.

Built so far: the hover bar and its menus (TASK-0043, HoverBar.qml, MessageHost.qml), its place on the bubble's edge (TASK-0475, TASK-0785) and its visibility rules with a 1500 ms safe zone (TASK-0645). The delegate-wide HoverHandler (msgHover in Conversation.qml) is what makes the whole row count, and the safe zone holds every other message's bar down for 1.5 s whenever the pointer leaves a message through its top edge.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Teams desktop 26304 measured on a test PC (CDP, test accounts only): the hover region (bubble, header, avatar, the bar itself), any show or hide delay, and moving directly between adjacent messages, for your own and others' messages and for grouped consecutive messages
- [x] #2 The bar shows when the pointer is over the region Teams uses and not in the rest of the row; moving onto the bar keeps it
- [x] #3 Moving the pointer from one message to another switches the bar in the next frame: pointer-move-to-frame latency measured before and after with a sub-ms clock
- [x] #4 The safe zone holds a bar only as Teams does and never holds back the bar of the message the pointer is over
- [x] #5 A QML test: hovering the bubble shows the bar, hovering the empty row area does not, and moving between bubbles switches it within one frame
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Teams desktop measured (testpc1, 2026-12-17 02:05-02:12 UTC; Teams 26334.1703.5459.7547, WebView2 159, as ost-test1 in the 1:1 with OST Test 3, CDP pointer moves; three messages of my own posted and deleted again):
- Region: the bubble only. No bar over the name and time line, the row's empty space on either side, or 1-3 px outside the bubble: others' messages, your own, single and grouped (2 px apart) alike.
- Show: the next frame, 2-5 ms after the move (idle PC; 15-23 ms in the bubble's top 2 px). Hide, leaving away from the bar: the next frame. No delays.
- Between adjacent bubbles: the next bubble's bar in the first frame after the pointer reaches it. Moving up, the lower message's bar covers the bubble (or name line) above; on it, that bar stays.
- Safe zone: leaving a grouped bubble at its far top corner, diagonally across empty space to the bar, kept the bar up all the way; straight up instead (away from the bar), it hid on the next frame: Fluent's triangle, not a timer.
- The bar's root (message-actions-container, a fui-PopoverSurface) is opaque white with no backdrop; the ··· menu's MenuPopover white with shadow16.

OST measured (linuxlt, 2026-12-17 05:49-05:55 UTC, debug test-harness builds from the GitHub builder, every build box being booked; PerfTest's hover step as OST Test 1 in its 1:1 with OST Test 3, six messages in view, three runs each, alternating; ms from the pointer move to the frame with that message's bar, backend clock):
- Straight up from a bubble's top left into the one above (the old safe zone's path): main 1502.6-1505.2 ms (the 1.5 s lock, every time), this branch 2.67-4.42.
- The run's first move to a message: main 1006-1011 ms (the lock again, set as the pointer was parked); this branch 23.0-24.0 (the first bar the process makes).
- A message's first hover (its bar made then): main 2.7-6.5 ms, median 5.3; this branch 5.1-7.9, median 5.6.
- Back down over bars already made: main median 2.69 ms (runs 2.64, 2.85, 2.68), this branch 2.89 (2.98, 2.80, 2.89).
- The pointer in a row beside a bubble: main shows the bar (3 of 3), this branch doesn't (0 of 3).

- 2026-12-24 (test-infra, closing check on main c086318e5): on main from b845e62b8, 949dfece4 and c52ed246c. AC #2: BubbleHover.qml, the bar's hover region the bubble, not the row. AC #4: SafeZone.qml, Fluent's triangle instead of the 1.5 s lock, its check running only while it holds a bar (as Teams measured above: the diagonal path to the bar keeps it, straight up hides it next frame). AC #5: desktop/tests/tst_message_hover.qml (test_bubble_shows_its_bar, test_rest_of_row_shows_no_bar, test_moving_between_bubbles_switches_at_once, test_no_zone_check_while_no_bar_is_held), run in CI by tools/ci/qml-tests.sh; hover_bar.test.mjs for the bar's place.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The message hover bar shows over the bubble only, as Teams 26334 does, and moves to the next message in the next frame.

- Teams measured on testpc1: the bubble is the region; no show or hide delay; Fluent's triangle safe zone, not a timer.
- OST: BubbleHover.qml (the bubble, not the row), SafeZone.qml (the triangle; the 1.5 s lock is gone). Straight up into the message above: 1502-1505 ms on main, 2.7-4.4 ms now; the row beside a bubble no longer shows the bar.
- Tests: tst_message_hover.qml (CI qml-tests), hover_bar.test.mjs, PerfTest's hover step (sub-ms clock).
<!-- SECTION:FINAL_SUMMARY:END -->
