---
id: TASK-0978
title: >-
  A message returned to its open chat box keeps its quote, Urgent and schedule
  in its draft
status: To Do
assignee: []
created_date: '2026-12-22T10:38:00Z'
updated_date: '2026-12-24T06:11:00Z'
labels:
  - compose
  - drafts
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the Codex review of #864 (the v0.6.1 merge into main); shipped in v0.6.1. A message with pictures whose upload fails while its chat is open comes back in the box through compose_returned (ChatBackend::rich_failed), in QML only: the chat draft does not get its quote, importance or schedule. draft_options_from_box only updates a draft that already carries options, and the box autosave has usually removed the original draft by then, so after switching chats or a restart the text and pictures come back without them, and a scheduled message sends at once (sent early) and loses its quote. The closed-chat path is fine (returned_draft). For 0.6.2, with a table of every path that puts a message back in a box (picture upload failed, send failed, refused Send, quick message, new chat first message, clip) against chat open or closed, after switching chats and after a restart.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A message whose pictures could not upload while its chat is open keeps its quote, importance and schedule in its draft: after switching chats and after a restart they are back with it
- [ ] #2 Every path that puts a message back in a box keeps its schedule and quote, open or closed, after switching chats and after a restart, or the box says it lost them
- [ ] #3 A message that was scheduled and lost its time never goes out at once without the user seeing it: the box says the schedule was lost
- [x] #4 A test per fixed path, each with a red drill
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Closing sweep 2026-12-24: #1 and #4 on main (309bd4646, d5ce40ee9): backend_net_tests.rs::an_open_chats_returned_message_keeps_its_options_in_its_draft, tst_compose_send.qml::test_a_refused_messages_options_are_kept_in_its_draft, tst_box_kept_with_its_chat.qml; drills on PR #870. Not proven: #2, a quote alone with no draft is dropped silently (keep_draft_options needs a draft, backend_chat.rs:11087-11097); #3, a message with files and a schedule goes at once while the box shows its time (ComposeSend.qml:39 sets scheduleAt 0 with files; ComposeBox.qml:3458-3467), with no word (reported to the coordinator 2026-12-24).
<!-- SECTION:NOTES:END -->
