---
id: TASK-0993
title: URGENT! is drawn over the schedule line in the compose box
status: Done
assignee: []
created_date: '2026-12-22T14:57:00Z'
updated_date: '2026-12-23T06:37:00Z'
labels:
  - compose
  - main
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
With a delivery option (Important/Urgent) and a scheduled time both set, the compose box draws the URGENT!/IMPORTANT! header (y 3) and the "Select Send to deliver on ... at ..." line (y 5) in the same 26 px header row, one over the other (0.6.2 live check C4, testpc1 1000x720: c4-a-sched2.png). Old: the same code in 0.5.0 to 0.6.2 (ComposeBox headerH and the two header items).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 With Urgent (or Important) and a schedule set, both lines show, neither over the other, in the order and spacing Teams 26334 uses (from its bundle or measured)
- [x] #2 A QML test fails if the two lines overlap, with its red drill
- [x] #3 In a narrow box the schedule line takes the room left after the label and ends in an ellipsis, its chevron kept (Teams 26334 lays both out in one row, so the box gets no second line)
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Urgent or Important and the schedule line sit side by side in one row, as Teams 26334 lays them out (#884).

- The schedule line follows the label 12 px after it; in a narrow box it takes the room left and ends in an ellipsis, its chevron kept, the whole line in a tooltip after a second.
- Teams puts both in one flex row, so the box gets no second header line (the criterion asking for one was replaced by the narrow-box one).

Tests: tst_compose_box_header.qml (label and line never overlap, at 640 and at narrow widths; fails on the old layout).
<!-- SECTION:FINAL_SUMMARY:END -->
