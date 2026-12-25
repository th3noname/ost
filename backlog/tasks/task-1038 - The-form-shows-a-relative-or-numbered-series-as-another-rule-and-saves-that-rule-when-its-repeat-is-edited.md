---
id: TASK-1038
title: >-
  The form shows a relative or numbered series as another rule, and saves that
  rule when its repeat is edited
status: To Do
assignee: []
created_date: '2026-12-23T17:51:00Z'
updated_date: '2026-12-24T06:30:00Z'
labels:
  - calendar
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
MeetingForm's fromGraph reads Graph's relativeMonthly and relativeYearly patterns as absolute ones on the series' start day, and drops a numbered range's count: "the first Monday of each month, 12 times" opens as "Occurs every month on day 4" with no end (seen in MeetingForm.qml's fromGraph and summary, 2026-12-23). So the panel shows a rule the series doesn't have. Any edit of the repeat other than moving its Start date (Until, Remove end date, the interval, the unit, the weekdays) builds the form's reading and sends it, turning the series into that absolute, endless one. Teams 26334's own panel is the reference for what it shows for such a series and what it lets you change.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A relative monthly or yearly series opens showing its own rule (which weekday of the month, and the month), or a plain statement that the form can't show it, never another rule
- [ ] #2 A numbered series shows its count, or says it ends after N times
- [ ] #3 Editing such a series' Until, or removing its end, keeps its pattern; an edit the form can't express keeps the series as it is and says so
- [ ] #4 Tested at the request level on your own calendar, team events and Teams for personal use, with red drills
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-24 (coverage, at the coordinator's request): the form's words in 0.6.5 (kept_repeat_text, 14b6f8319) always come from kept_ews (ews_kept_recurrence, Outlook's update). A channel meeting's series saves through team_event_changes, and a personal account's through personal_update_body; both use mt_kept_pattern and mt_kept_range. The two agree except where Outlook refuses and the middle tier doesn't. Example: yearly every 2 years. ews_kept_recurrence returns None for a yearly rule with interval other than 1, so the words show the rule as read; mt_kept_pattern writes interval 2 where the pattern holds one, so a channel meeting's save does change it. This task's summary takes its words from the path the save will use (team or personal: the mt_* result in Graph's words), not only from kept_ews.
<!-- SECTION:NOTES:END -->
