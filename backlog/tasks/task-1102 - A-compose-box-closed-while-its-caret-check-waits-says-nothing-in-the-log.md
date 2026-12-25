---
id: TASK-1102
title: A compose box closed while its caret check waits says nothing in the log
status: To Do
assignee:
  - '@compose-agent'
created_date: '2026-12-24T14:15:00Z'
labels:
  - compose
  - logs
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ComposeBox.keepCursorInView() (and the input's onHeightChanged) queue Qt.callLater(keepCaretInArea). When the box is destroyed before that call runs (an edit box in PostThread closed by moving editingId to another message), the call runs after the box's context is gone and logs: 'ComposeBox.qml: TypeError: Property showInArea of object ComposeBox_QMLTYPE is not a function (exception occurred during delayed function evaluation)'. Nothing changes for the user, but each such close puts an error line in the log. Reported by the CI agent at lint round 3c's base (trial 2 + 3b + TASK-0731): open a reply's edit in PostThread (editingId 101), then set editingId to 100.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A box destroyed while its delayed caret check is pending logs no TypeError (the call finds the box gone and does nothing)
- [ ] #2 A QML test opens an edit box, starts the delayed check, closes the box before it runs, and fails on any warning; a red drill without the fix
- [ ] #3 The caret still stays in view while typing in a live box (the existing keep-in-view tests pass)
<!-- AC:END -->
