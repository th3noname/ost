---
id: TASK-1057
title: >-
  Week view: a +N chip leaves Teams' margin above the event it scrolls to (40
  px, OST 8 px)
status: In Progress
assignee:
  - '@calendar-agent'
created_date: '2026-12-24T03:52:00Z'
updated_date: '2026-12-24T04:07:00Z'
labels:
  - calendar
  - week-view
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Measured in cal59 (2026-12-24 03:35 UTC, Teams desktop 26334.1708.5530.6563, test2, window 1584 wide, hour height 80 px). Clicking the week grid's top '+1' chip scrolls the grid (scrollTop 1241 to 120), so the hidden 02:00 event sits about 40 px (half an hour) below the grid's top. OST's +N chip (CalendarView.qml, moreChips' TapHandler) also scrolls to the nearest hidden event, but leaves 8 px above it. A bottom chip wasn't measured, because the late event was already in view.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 OST's top +N chip scrolls so the nearest hidden event sits as far below the grid's top as Teams 26334 puts it (about half an hour)
- [ ] #2 A bottom +N chip measured in Teams and matched
- [x] #3 A test pins the scroll target for both kinds of chip
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built (00b077bf0, 2026-12-24 calendar agent): the chip's scroll target is calendar_layout.js chipScrollY(near, hourHeight, contentHeight, viewHeight) = clamp(near / 60 x hourHeight - CHIP_SCROLL_MARGIN), CHIP_SCROLL_MARGIN 40, used by both chips (CalendarView moreChips' TapHandler). Test: calendar_layout.test.mjs "a +N chip scrolls its nearest hidden event 40 px below the grid's top" pins the top chip's case (Teams' 02:00 at 80 px an hour: 120), a foot chip's, the clamp at the grid's end and at midnight; node 34/34. Red drill: margin 8 gives 1 failure (33/34). AC #1 and #3 checked.
Left: AC #2, a bottom chip in Teams (the next side-by-side slot clicks it and reads scrollTop).
<!-- SECTION:NOTES:END -->
