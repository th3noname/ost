---
id: TASK-1053
title: >-
  OneDrive: Ctrl+click on a row, a Home row or a tile adds it to the selection
  again
status: Done
assignee:
  - '@ci'
created_date: '2026-12-24T03:31:00Z'
updated_date: '2026-12-24T04:27:00Z'
labels:
  - desktop
  - onedrive
dependencies: []
references:
  - desktop/qml/OneDriveView.qml
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-0118 has a click select the row alone and Ctrl+click add or remove it. The three TapHandlers in OneDriveView.qml (the files table's rows, Home's and Shared's list, the tiles) read `ev.modifiers` on the tapped QEventPoint, which has no modifiers. So the check is always false: Ctrl+click selects the row alone, the same as a plain click.

Found by qmllint (missing-property, TASK-0782) and confirmed in a QML test on 2026-12-24 UTC: a click on Budget.xlsx and then a Ctrl+click on Plans left the selection at [Plans] and not [Budget.xlsx, Plans].
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Ctrl+click on a row in a folder's list, in Home's or Shared's list, or on a tile adds it to the selection, and a second Ctrl+click removes it
- [x] #2 A plain click still selects only that item
- [x] #3 A QML test clicks one row, then Ctrl+clicks a second, and finds both selected; the test is red on the current code
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The three TapHandlers in OneDriveView.qml (the files table's rows, Home's and Shared's list, the tiles) read Ctrl from their own point (`point.modifiers`) instead of the tapped QEventPoint, which has none. Ctrl+click adds an item to the selection and takes it out again; a plain click still selects it alone; a Ctrl+click on a folder's tile selects it without opening it.

Test: desktop/tests/tst_onedrive_ctrl_click.qml (folder list, Home list, tiles). It is red on the old code (3 of 3), and it shows the handler's point still holds the modifiers in onTapped, after the release. Shift+click ranges, which OST doesn't have, are filed as a task of their own.
<!-- SECTION:FINAL_SUMMARY:END -->
