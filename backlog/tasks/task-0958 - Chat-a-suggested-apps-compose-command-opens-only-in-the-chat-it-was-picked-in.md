---
id: TASK-0958
title: >-
  Chat: a suggested app's compose command opens only in the chat it was picked
  in
status: In Progress
assignee: []
created_date: '2026-12-22T01:10:00Z'
updated_date: '2026-12-24T06:03:00Z'
labels:
  - chat
  - bug
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the TASK-0946 sweep (2026-12-22) of window- and backend-wide values the next chat, thread or account switch consumes. ComposeBox.qml pendingOpen: after a suggested app finishes installing, its compose command opens in whatever chat is open then.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The command opens only in the chat (box) it was picked in, or not at all after a switch
- [x] #2 Test with a switch during the install
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
0.6.5, local a19957b09 on 14861816f (with TASK-0956): ComposeBox records the chat an app is added from (addingIn, pendingOpenIn); the installed app's compose command opens only if the box still shows it. Test: tst_box_card_kept_with_its_chat.qml test_an_added_app_opens_only_in_the_chat_it_was_added_from (switch during the install: nothing opens; same chat: it opens), drilled red.
<!-- SECTION:NOTES:END -->
