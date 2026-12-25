---
id: TASK-1099
title: Opening a chat asks the server once, as Teams
status: To Do
assignee:
  - '@compose-agent'
created_date: '2026-12-24T12:52:00Z'
updated_date: '2026-12-24T12:54:00Z'
labels:
  - performance
  - parity
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Measured live on testpc2 on 2026-12-24 (TASK-0917 #4): OST makes about 4.4 requests to open a chat it kept and 6.6 for the first open after a start, where Teams desktop makes about 1 (read horizons). What is left on OST's side per open: the header's thread read, the suggestions' conversation read and the drafts read; a cold open adds the delta and rcmetadata. Repeated reads also bring OST to the chat service's request limit sooner.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Opening a chat OST kept makes at most 1 request to the chat service
- [ ] #2 The first open after a start makes at most 2
- [ ] #3 The header's thread is kept and refreshed by the push that changes it (a rename, members added or removed), not read on each open
- [ ] #4 The suggestions' conversation read happens only when suggestions are shown, from the messages already there
- [ ] #5 Drafts come from the store the pushes keep up to date, not a read on each open
- [ ] #6 A cold open reads the delta and rcmetadata together where the service offers it, otherwise after the first picture is on screen
- [ ] #7 The six staleness legs of TASK-0917 #2 still show the change (message, reaction, member added and removed, renamed and back)
- [ ] #8 Counted live against Teams desktop with chats chosen by id that Teams lists for the other account, and their titles looked up on that side
<!-- AC:END -->
