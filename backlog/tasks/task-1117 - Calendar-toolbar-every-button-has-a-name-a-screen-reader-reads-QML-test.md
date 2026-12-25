---
id: TASK-1117
title: 'Calendar toolbar: every button has a name a screen reader reads (QML test)'
status: In Progress
assignee:
  - '@calendar-agent'
created_date: '2026-12-24T19:24:00Z'
updated_date: '2026-12-24T19:28:00Z'
labels:
  - desktop
  - calendar
  - accessibility
  - parity
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
cal62b's live probe of OST's calendar toolbar names read nothing (an attached Accessible isn't readable from the harness's script context). Teams 26334 names every button in its calendar toolbar, and a nameless button is a defect in OST. A QML test makes CalendarView offscreen and checks every visible toolbar control (button, the view picker, menu buttons) has a non-empty Accessible.name, at a wide and a narrow width, naming any nameless one by objectName and place.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A QML test walks the calendar toolbar at 1600 px and 560 px and fails on any visible button, combo box, menu button or check box without an Accessible.name, naming it by objectName (or type) and place
- [x] #2 It fails when a toolbar control's name is removed (drills: NavButton's and BarButton2's names), and it can't pass by finding nothing (a minimum count at each width)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- desktop/tests/tst_calendar_toolbar_names.qml: CalendarView made offscreen with the backends' stand-ins; the toolbar band (top 61 px) walked for Button, ComboBox, ButtonMenu and CheckBox roles. Every control is named today: at 1600 px, Hide navigation pane, Go to today, Go to previous week, Go to next week, the range ("December 21–25, 2026, Jump to a specific date or date range."), Work week, Apply or remove calendar event filters., More options, Start an instant Teams meeting., More meet now options, Create a new event., More new options (12); at 560 px, 9 (the range, view and Filter in More options).
- Drills (local qml-tests.sh): NavButton's Accessible.name emptied fails both widths at the nameless check; BarButton2's fails the wide one.
- Needs a08faf69f ("a new event list clears moved events only when there are some", 0.6.5's merge-back): without it, making CalendarView logs "Binding loop detected for property movedEvents", which qml-tests.sh fails on. Verified with that change applied; the branch goes out after it is on main.
<!-- SECTION:NOTES:END -->
