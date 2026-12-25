---
id: TASK-0956
title: >-
  Chat: compose attachments, Urgent, schedule and app cards don't carry into the
  next chat's compose box
status: In Progress
assignee: []
created_date: '2026-12-22T01:09:00Z'
updated_date: '2026-12-24T06:03:00Z'
labels:
  - chat
  - bug
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the TASK-0946 sweep (2026-12-22) of window- and backend-wide values the next chat, thread or account switch consumes. Conversation.qml onChatIdChanged drops only linked cloud cards. Cloud-picker attachments, compose.videoClip, importance (Urgent), scheduleAt and message-extension app cards stay in the box when you switch chats and are sent with the next Send there. In v0.6.0 the reply quote is passed as JSON (so A's quote is sent in B) and local pendingFiles carry over too; main keys files by chat and re-looks the quote up in the current chat. PostThread resetCompose clears quote and files, not importance, schedule or clip.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each chat's compose box keeps its own attachments, importance, schedule, clip and app card (or drops them on switch), never another chat's
- [x] #2 Tests for each value across a switch
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Parts fixed in 0.6.2 (#870): quote, Urgent and schedule are the chat's (59dbff5a2, kept in its draft 309bd4646; harness --box-options-test 828ebfd60, fb5dd57b1), files (d5ce40ee9, KeptBoxes), a clip waits in its box (b464f7ccf, TASK-0953); 0.6.3 keeps those set in the open chat over a quit (c605b2f01, #880). PostThread's reply box empties with compose.clear().
The app card, the last part (0.6.5, local a19957b09 on 14861816f, not on main yet): leaving a chat puts the box's app card (fromApp) into its kept box with its files and drops its link's preview and card (box_card.mjs); back on return; gone on sign-out and with the chat. An app's late answer goes into the box only while it shows the chat it was picked in, else into that chat's kept box (a post's reply box: dropped). Every box is a Conversation's: chat, thread view, pop-out, call panes. Tests: desktop/tests/box_card.test.mjs, tst_box_card_kept_with_its_chat.qml, each drilled red (card left in box, not back, preview left, answer to another chat). A link's preview or card (not an app's) can't go with another chat's text: previewForSend and appCardForSend need the text's first link to be the previewed one.
<!-- SECTION:NOTES:END -->
