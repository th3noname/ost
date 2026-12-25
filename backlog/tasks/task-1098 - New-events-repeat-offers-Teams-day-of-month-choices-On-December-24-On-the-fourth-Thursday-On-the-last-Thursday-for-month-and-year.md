---
id: TASK-1098
title: >-
  New event's repeat offers Teams' day-of-month choices (On December 24 / On the
  fourth Thursday / On the last Thursday) for month and year
status: To Do
assignee:
  - '@calendar-agent'
created_date: '2026-12-24T12:16:00Z'
updated_date: '2026-12-24T19:14:00Z'
labels:
  - desktop
  - calendar
  - parity
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
OST keeps a relative series ('the fourth Thursday') when it is edited (0.6.5, TASK-1065) but offers no way to set one. Teams 26334's New event panel does, for month and for year (calrel1 2026-12-24, testpc1/test1, y_form.png: 'On December 24 / On the fourth Thursday of December / On the last Thursday of December'). TASK-1015 #5 lists the panel without these choices and 0094922f9 has no code for them. For main after 0.6.5's merge-back and PR 2 of TASK-1015; one PR with TASK-1096 (the number behind year), the same panel. It also lets people repair inside OST a series an older version rewrote as 'day 24'; the 0.6.5 changelog sends them to Teams or Outlook for that.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The choices exactly as Teams words them, for month and year, following the Start date: when 'fourth' and 'last' are both offered, and what a fifth Thursday shows
- [ ] #2 What Teams sends for each on your own calendar (OWA RelativeMonthly/RelativeYearly, AbsoluteMonthly/AbsoluteYearly) and on a team's or shared one (Graph/middle tier), from cal54/calrel captures where they have it, the rest in one short read in a slot already held; OST sends the same
- [ ] #3 An existing series opened: the matching choice is preselected; changing nothing sends no Recurrence
- [ ] #4 Tests at the request level and in QML, with red drills; the 0.6.5 changelog's pointer to Teams or Outlook for repairing a 'day 24' series is updated
- [ ] #5 A series whose relative pattern names more than one day (Outlook's 'first weekday of the month'; 'the first Monday and Wednesday'), its Start moved in Teams' Edit series: what Teams' panel shows and what it sends (measured). If Teams keeps the set of days, OST does too; if Teams reduces it to the new start's one weekday and place, OST's 0.6.5 behaviour stays, with a note; if Teams refuses or shows no repeat, OST refuses with its kept-repeat sentence
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-24 (calendar agent), AC #5 answered for what Teams shows (cal62c, 18:58–19:07 UTC, testpc1, Teams 26334, test1): two series made through Graph from Mon 2027-02-01, 'first weekday' (relativeMonthly first, Mon-Fri) and 'first mon wed' (first, Mon+Wed). Teams shows only "first" for a set of weekdays: Edit series reads "Occurs every first from 9:00 AM to 9:30 AM effective Mon 2/1/2027" and the panel "Occurs every first . Choose an end date." With the Start date moved to 2/8/2027, Teams derives the pattern again from the new start date: both read "Occurs every second Monday from 9:00 AM to 9:30 AM effective Mon 2/8/2027" (the weekday set and Wednesday dropped). What Teams sends is not measured: two clicks on Save sent no change request and the form stayed open; Graph after unchanged; all deleted (left=0). R4 ('fourth thu 2' opened from today): not read (no 'Occurs every' button found in that form); left open, no slot of its own.

Also from cal62c's picture of the panel after the move (cal62b_r_wk_panel1.png): the month choices offered are "On day 8" and "On the second Monday" (the latter selected), and the time suggestions below still read "Occurs every first Monday". No error or missing entry is shown; "Choose an end date" is the ordinary link, not marked. Why Save sent nothing is not known (the Start date field still had the cursor when Save was clicked).
<!-- SECTION:NOTES:END -->
