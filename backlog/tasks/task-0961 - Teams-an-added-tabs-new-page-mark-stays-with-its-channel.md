---
id: TASK-0961
title: 'Teams: an added tab''s new-page mark stays with its channel'
status: To Do
assignee: []
created_date: '2026-12-22T01:11:00Z'
labels:
  - teams
  - bug
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the TASK-0946 sweep (2026-12-22) of window- and backend-wide values the next chat, thread or account switch consumes. Conversation.qml pendingNewPage stays true if you switch chat or channel before the tab add finishes, so the next channel's added tab is marked as a new page.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The mark applies only to the tab added in the chat or channel it was asked in
- [ ] #2 Test
<!-- AC:END -->
