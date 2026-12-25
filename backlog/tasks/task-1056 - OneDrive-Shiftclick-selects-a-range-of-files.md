---
id: TASK-1056
title: 'OneDrive: Shift+click selects a range of files'
status: To Do
assignee: []
created_date: '2026-12-24T03:47:00Z'
labels:
  - desktop
  - onedrive
dependencies: []
references:
  - desktop/qml/OneDriveView.qml
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams' OneDrive selects every item from the last one picked to the one Shift+clicked, in the lists and on the tiles. OST has no range selection: Shift+click acts as a plain click (found while fixing Ctrl+click, TASK-1053).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Shift+click in a folder's list, in Home's or Shared's list, or on the tiles selects every item from the last one clicked to this one, in the order shown
- [ ] #2 Ctrl+Shift+click adds that range to the selection already there
- [ ] #3 A QML test covers both, red on the code before the change
<!-- AC:END -->
