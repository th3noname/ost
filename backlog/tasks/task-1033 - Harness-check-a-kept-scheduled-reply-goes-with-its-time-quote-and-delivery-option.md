---
id: TASK-1033
title: >-
  Harness check: a kept scheduled reply goes with its time, quote and delivery
  option
status: Done
assignee:
  - '@claude'
created_date: '2026-12-23T15:47:00Z'
updated_date: '2026-12-24T21:33:00Z'
labels:
  - compose
  - harness
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
0.6.4 made a posts channel's reply box take its post's kept draft with its quote, delivery option and schedule (TASK-1014, Codex on #901); its node test stops at the box's properties. As HarnessTimers.qml's schedule-kept-at-quit case does for a chat, check end to end in the offscreen harness: a reply's kept draft with a quote, Urgent and a time a week ahead, the post's reply box opened (ChannelPosts.openReply and PostThread.reopen), Send: setReplyQuote, setNextImportance and setNextSchedule get them, nothing is sent at once; and a time already passed is refused with the reply kept in its box. Needs a posts channel with one post the harness can load without an account (a fixture).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Offscreen harness case: a kept scheduled reply's Send passes its quote (sendThreadReply's argument), Urgent (setNextImportance) and time (setNextSchedule) before the reply goes; nothing goes at once
- [x] #2 The same with a time already passed: refused, the reply kept in its box
- [x] #3 Both reply boxes covered (ChannelPosts' and PostThread's); a red drill
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. A QML unit test (offscreen, the backends' mocks), not a harness mode: HarnessTimers.qml stays as it is; the mock ChatBackend records the calls, gives the kept draft (draftJson) and refuses a passed time (sendRefusal), as the backend does.
2. Both reply boxes: ChannelPosts.openReply and PostThread.reopen take the kept draft; Send (submit) then gives the reply its quote (sendThreadReply's quote: main has no setReplyQuote), Urgent and time before it; a passed time is refused and the box keeps it all.
3. Hold on main and on 0.6.5 (its sendAsReply adds refusals for files only).
4. Red drill: sendAsReply without the time (the reply would go at once).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- 2026-12-24 (test-infra): desktop/tests/tst_kept_scheduled_reply_send.qml, a QML unit test run offscreen against the backends' mocks (tools/ci/qml-tests.sh). It is not a harness mode: HarnessTimers.qml stays as it is, and the mocks are the fixture (a posts channel with one post and a post's thread, no account). The mock ChatBackend records every call, gives the kept draft from draftJson, and refuses a passed time from sendRefusal, as the backend's send_refusal does.
- Both reply boxes: a posts channel's (ChannelPosts.openReply) and a post's thread view (PostThread.reopen) take the kept draft: its text, quote, Urgent, and a time a week ahead. Send then calls setNextImportance("urgent") and setNextSchedule(<the time>) before sendThreadReply, with the quote as sendThreadReply's quote argument, and clears the time after it; no files or clip message goes. main has no setReplyQuote: the quote goes with the reply itself. With the time 1 min in the past: refused before anything goes, and the box keeps the text, quote, Urgent and time, with the refusal in its banner.
- Offscreen the sent HTML is whatever box.formattedText() gives just before Send; the test compares it, and the text itself is checked in the box.
- It holds on main 8372797ac and on release/0.6.5 2b570ad34 (both run locally with Qt 6.11.2). 0.6.5's sendAsReply adds refusals for files and an app's card only, which this reply has neither of.
- Base (GitHub, qml-tests kept_scheduled_reply, Qt 6.10.2), run 51670086352: drill-verdict "BASE OK: 4 ran, 0 failed".
- Drill: sendAsReply without its time (setNextSchedule("")), so the reply would go at once. Run 51670095066: "RED: ...test_a_posts_channel_reply_box_sends_the_kept_reply_at_its_time, ...test_a_threads_reply_box_sends_the_kept_reply_at_its_time" (4 passed, 2 failed).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A kept scheduled reply now has an end-to-end check in both reply boxes.

A post's kept reply draft (TASK-1014) with a quote, Urgent and a time a week ahead is taken into a posts channel's reply box (ChannelPosts.openReply) and into a post's thread view (PostThread.reopen). Send gives the reply its quote, Urgent and time before it goes, so it waits for its time and nothing goes at once. With the time already passed, Send is refused before anything goes and the box keeps it all, with why.

Tests:
- desktop/tests/tst_kept_scheduled_reply_send.qml: offscreen, against the backends' mocks, 4 cases. Passes on main and on 0.6.5.
- qml-tests on GitHub (Qt 6.10.2): base run 51670086352 green.
- Red drill, a reply box that drops its time: run 51670095066, red in exactly the two send cases.
<!-- SECTION:FINAL_SUMMARY:END -->
