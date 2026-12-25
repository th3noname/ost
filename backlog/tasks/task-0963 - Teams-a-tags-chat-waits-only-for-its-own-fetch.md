---
id: TASK-0963
title: 'Teams: a tag''s chat waits only for its own fetch'
status: To Do
assignee: []
created_date: '2026-12-22T01:12:00Z'
labels:
  - teams
  - bug
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the TASK-0946 sweep (2026-12-22) of window- and backend-wide values the next chat, thread or account switch consumes. TagsView.qml pendingChat stays set when the fetch fails; at worst New chat opens later prefilled with that tag's people.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 pendingChat is cleared when its fetch fails
- [ ] #2 Test
<!-- AC:END -->
