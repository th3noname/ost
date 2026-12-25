---
id: TASK-1130
title: >-
  Editing a series made in the mailbox's zone from a system in another zone: OST
  keeps its days and hour
status: To Do
assignee:
  - '@calendar-agent'
created_date: '2026-12-25T00:38:00Z'
updated_date: '2026-12-25T00:42:00Z'
labels:
  - calendar
  - timezone
dependencies: []
priority: medium
type: bug
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
send_event_update (OWA UpdateCalendarEvent) sends a series edit with the system's DaysOfWeek and the mailbox's TimeZoneContext; on_series_day reads in the series' zone. By reading the code, an edit that crosses midnight between the system's zone and the series' zone may move the series a day. tz5 didn't show it, because there the series lived in the system's zone (Eastern, made by the fixed create path). Untested: a series made in the mailbox's zone (Pacific, by Teams or Outlook) and edited in OST on a New York system.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Measured first, live (tz7: testpc1, OST Test 4, mailbox Pacific): a weekly series made through Graph with Pacific; what the server stores (pattern zone, weekday, originalStartTimeZone) read before the edit as the starting point; then edited in OST with TZ=America/New_York for all events, once with a time on the same day in both zones and once with one that crosses midnight between them; Graph's master, pattern and first three occurrences read back against values written down before the run
- [ ] #2 Only after the measurement: a fix for what it shows, with unit tests and red drills, or the task closed with the measurement as its result
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
tz7 uses the build dd4858569 (tz5's): its update path (send_event_update) is the same as in 0.6.5.
<!-- SECTION:NOTES:END -->
