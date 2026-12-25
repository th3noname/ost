---
id: TASK-1019
title: >-
  A message that could not go comes back with exactly the options it was sent
  with
status: To Do
assignee: []
created_date: '2026-12-23T04:54:00Z'
labels:
  - compose
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
When a message whose pictures could not upload comes back to an empty compose box, Conversation.returnToBox only sets the quote, delivery option and schedule the message had; it never clears them. An option the empty box was given between Send and the failure stays, so a second Send can go with a different delivery option or schedule than the message was sent with. Found while checking the failed-send restore (closed #894, which has the helper and its Node test).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Back in an empty box, a returned message has exactly the quote, delivery option and schedule it was sent with, including one that was set back to normal
- [ ] #2 With text typed since, the box keeps its own options (as now)
- [ ] #3 A Node test covers the options, with a red drill
<!-- AC:END -->
