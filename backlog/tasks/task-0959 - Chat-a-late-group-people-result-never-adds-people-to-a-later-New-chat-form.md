---
id: TASK-0959
title: 'Chat: a late group-people result never adds people to a later New chat form'
status: To Do
assignee: []
created_date: '2026-12-22T01:10:00Z'
labels:
  - chat
  - bug
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the TASK-0946 sweep (2026-12-22) of window- and backend-wide values the next chat, thread or account switch consumes. NewChat.qml: any successful group-people result is added to the To: line while the form is visible (also ones AddMembersDialog asked for), and pendingTag isn't cleared by reset(), so a late result can add people to a later form. Low risk.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Only the result for this form's own request adds people; reset() clears the tag
- [ ] #2 Test with a late result after reset
<!-- AC:END -->
