---
id: TASK-0962
title: 'Teams: a pending team jump ends after its tries and matches by id'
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
Found in the TASK-0946 sweep (2026-12-22) of window- and backend-wide values the next chat, thread or account switch consumes. Main.qml pendingTeam isn't cleared after its 6 tries and can match by name only, so a later teams reload can jump to that team (or another with the same name) and open its Add members dialog.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 pendingTeam is cleared after its tries and matches by team id
- [ ] #2 Test
<!-- AC:END -->
