---
id: TASK-0960
title: >-
  Chat: a refused or failed pop-out new chat doesn't pop out the next chat
  opened
status: To Do
assignee: []
created_date: '2026-12-22T01:11:00Z'
labels:
  - chat
  - bug
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the TASK-0946 sweep (2026-12-22) of window- and backend-wide values the next chat, thread or account switch consumes. Main.qml popOutChatName is never cleared on refusal, error or the Teams free no-message early return, so the next chat you open pops out into its own window.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 popOutChatName is cleared on every refusal, failure and early return
- [ ] #2 Test
<!-- AC:END -->
