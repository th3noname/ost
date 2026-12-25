---
id: TASK-0957
title: >-
  Chat: a thread's bot-mention suggestion lands only in the thread it was made
  for
status: To Do
assignee: []
created_date: '2026-12-22T01:09:00Z'
labels:
  - chat
  - bug
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the TASK-0946 sweep (2026-12-22) of window- and backend-wide values the next chat, thread or account switch consumes. ThreadsPane.qml pendingSuggestion is applied to whichever thread is visible within about 6 s, with no check of the root id, so its text and quote can land in another thread's reply box (not sent).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The suggestion is applied only to the thread (root id) it was made for
- [ ] #2 Test with a thread switch before it applies
<!-- AC:END -->
