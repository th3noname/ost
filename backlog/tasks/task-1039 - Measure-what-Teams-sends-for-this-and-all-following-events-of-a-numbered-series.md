---
id: TASK-1039
title: >-
  Measure what Teams sends for this and all following events of a numbered
  series
status: To Do
assignee: []
created_date: '2026-12-23T18:58:00Z'
updated_date: '2026-12-24T09:06:00Z'
labels:
  - calendar
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
OST's this-and-following edit of a series (EventScope 2 on the occurrence) keeps the series' own rule when only the Start date moves, with the range starting on the occurrence's day. For a numbered range ("the first Monday, 12 times") it sends the series' count as read, 12. Nobody has seen what Teams 26334 sends there: the count left after the occurrences before it, or the series' own count again. Until it is measured the pattern is right and the count is open (2026-12-23).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 In Teams 26334 on your own calendar, a numbered relative monthly series made through Graph (12 times) is edited this and all following from a later occurrence, once with only its title changed and once with its Start date moved; the UpdateCalendarEvent body Teams sends and Graph's masters afterwards (both series' ranges and counts) are recorded
- [ ] #2 OST sends the same count Teams does, pinned by a request test with a red drill
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-24 cal61 (testpc2, Teams desktop 26334.1708.5530.6563, test2's own calendar, read back through Graph, then deleted: left=0). A numbered weekly series made through Graph (Tuesdays 10:00 Pacific, 12 times from Dec 1) was edited 'this and all following' from the Dec 22 occurrence, with only its title changed and saved. Teams sent one UpdateCalendarEvent, after 6 ExpandCalendarEvent and 6 GetCalendarEvent requests; the runner kept only the ids of its body, not the range fields. Graph's masters afterwards: the original now runs Dec 1 to Dec 15 with an end date (3 occurrences), and a new series, renamed, runs from Dec 22 with an end date of Feb 16, 2027 (9 occurrences). So the 12 are kept, but both halves become end-date ranges, not numbered ones. Still open for #1: a relative monthly series, the Start date moved, and the body's range fields.
<!-- SECTION:NOTES:END -->
