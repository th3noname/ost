---
id: TASK-1081
title: An app's own card comes back with a message that couldn't go
status: To Do
assignee: []
created_date: '2026-12-24T06:54:00Z'
labels:
  - compose
  - chat
  - bug
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the coordinator's review of the 0.6.5 send batch (2026-12-24). An app's own card (a poll from Actions and apps) has no link in the message text, so the box can't make it again from the text the way it does a link's card. When the pictures beside it can't upload, or the message is refused, the text comes back to its box (rich_back for a chat's message, reply_back for a channel reply) but the card is gone, and the status line doesn't say so. For main.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A message or channel reply with an app's own card that couldn't go comes back with the card in its box (or its kept draft), or the status line says the card wasn't kept
- [ ] #2 Both ways: a chat's rich message (rich_back) and a channel reply (reply_back)
- [ ] #3 A test builds the give-back with an app's card and checks the card (or the notice); red drill
<!-- AC:END -->
