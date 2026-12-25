---
id: TASK-1108
title: Editing a message never drops a picture it shows
status: To Do
assignee: []
created_date: '2026-12-24T15:50:00Z'
labels:
  - compose
  - pictures
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
0.6.5's picture net checks every send path (a picture the box shows that the message wouldn't carry is refused, never dropped), but not the edit paths (edit_message_with, edit_message_rich, edit_scheduled). The glue test (2026-12-24) found that RichText's export never loses a picture's format, so no case is known where an edit loses one; the edit paths should hold the same rule all the same, as a net.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 An edit whose HTML shows a picture that no item of the edit's pictures names is refused with the same words as Send, and the edit box keeps it
- [ ] #2 Tests on each edit path, with a red drill for each check
<!-- AC:END -->
