---
id: TASK-1015
title: >-
  OST's repeat works as Teams' panel: one Start date, no later Custom Start;
  your own calendar and an edited series checked live
status: In Progress
assignee: []
created_date: '2026-12-23T02:03:00Z'
updated_date: '2026-12-23T16:51:00Z'
labels:
  - calendar
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-1004 (#882, 0.6.3) made a new event on another calendar start on the Custom repeat's Start when it is after the event's day (Graph wants the event's day and the range's startDate to match). Your own calendar goes through the middle tier, which 0.6.3 sends exactly as 0.6.2 did: startTime on the event's day, eventRecurrenceRange.startDate the picked day. Nobody has checked live what the middle tier does with that, nor what Teams' own form sends. An edit of an existing series (update_event_request, ews_recurrence) also sends the form's StartDate beside the event's own start, unchecked.

One live check settles both: the same form in OST and in Teams, then compare where the first meeting lands and what each sends.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 In Teams and in OST, a new daily series on your own calendar for an event on one day with the repeat's Start a week later is made; where each one's first meeting lands, and the body each sends, are recorded
- [ ] #2 The same for a weekly series on Wednesdays whose Start is a Friday
- [ ] #3 An existing series edited to a later Start in Teams and in OST: where each one's first meeting lands and what each sends are recorded
- [ ] #4 OST's middle-tier and edit paths change only where the check shows OST lands somewhere other than Teams, with a test pinned to what Teams sends; where they agree, nothing changes and the result is noted here
- [ ] #5 OST's repeat panel is Teams' panel: Start date, Start time, End time, Time zone, All day, Recurring, "Repeat every [n] [unit]", the weekdays, "Until <date>" and Remove end date. There is no separate Start in a Custom dialog, and a new series starts on the event's Start date.
- [x] #6 A series read from elsewhere (Outlook, Graph) whose range starts later than its first event opens and saves without any change to its dates.
- [ ] #7 A Start date on a day that isn't one of the chosen weekdays does what Teams does, as cal54's weekly leg shows it (the request Teams sends, and the first occurrence).
- [ ] #8 Compared with Teams desktop 26334 with the panel open, in Light, Dark and High contrast (cal54's pictures), and tested, with a red drill.
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
cal53 (calendar agent, 2026-12-23, Teams 26334, test2): Teams' New event saved a weekly series on your own calendar through OWA's CreateCalendarEvent (EWS JSON), not the middle tier: Start/End as local wall-clock times with StartTimeZoneId/EndTimeZoneId "Pacific Standard Time", WeeklyRecurrence {DaysOfWeek "Tuesday", FirstDayOfWeek Sunday, Interval 1}, EndDateRecurrence {StartDate "2026-12-22", EndDate "2027-06-15"} as local dates (the event's own day as StartDate). Graph read it back with recurrenceTimeZone "Pacific Standard Time". So the live check should also note which request Teams' form sends for a later Start, besides where the first meeting lands.

cal54pre (calendar agent, 2026-12-23 04:26 UTC, Teams 26334, read-only): Teams' time panel has one Start date for a series (the event's own) and no separate range start: Start date, Start and End time, Time zone, All day, Recurring, Repeat every N unit, weekdays, Until or Remove end date. No "Custom". So in Teams a series always starts on the event's day; OST's Custom dialog's later Start has no Teams twin, the nearest being the event's Start date moved to that day. cal54 is booked 16:00-16:44 UTC.

New goal (the coordinator, 2026-12-23 ~04:55 UTC): OST's repeat works as Teams' does. In Teams a series starts on the event's own Start date; there is no second start to get wrong.

Teams desktop 26334.1708.5530.6563's New event ▸ Series ▸ "Occurs every … effective …" (cal54pre, testpc2, OST Test 2, 2026-12-23 04:26 UTC) opens one panel under the time line. Places are in CSS px within the hosted calendar's frame, at the window size in cal54pre_p_panel.png:
- Start date: a combobox with typed text ("12/22/2026", 197 x 31 at 290,319) and a calendar button (30 x 32 at 453,319). The picker is "<Month Year>, select to change the month" with day buttons named "<d>, <Month>, <yyyy>".
- Start time and End time: comboboxes ("8:30 PM", 89 x 32 at 520,319 and 655,319), each with a ▾ (22 x 30).
- Time zone: a 32 x 32 globe button at 773,317.
- All day: a checkbox at 302,376. Recurring: a toggle button (pressed, 111 x 32 at 395,376).
- "Repeat every" [Interval combobox "1", 42 x 20 at 368,430] [Unit of time combobox "week", 66 x 20 at 428,430].
- The weekdays as seven 32 x 32 options (M T W T F S S, Monday first, 43 apart from 292,466). The start date's weekday is selected.
- "Until" [a picker button "Jun 15, 2027" (named "Occurs every Tuesday until Jun 15, 2027"), 95 x 36 at 626,462] and Remove end date (a 28 x 34 trash button at 721,462).
- Time suggestions below ("Occurs every Tuesday 8:00 AM - 8:30 AM (30 min) 100% available", …).
There is no "Custom" choice and no range start apart from Start date.

Criteria #1-#4 (the live measurements) stay: cal54's Teams legs answer them and feed the panel's criteria (#5-#8); OST's own Custom-Start legs run only if time is left, as the Custom Start goes.

Built so far (calendar agent, 2026-12-23, branch cal-series-start, the first of two PRs):
- A series starts on the meeting's Start date and moves with it when the date changes to another day. A time-only change keeps a series' own start, and so does loading the form or editing one occurrence. An Until date that would fall before the new start moves to it.
- Set recurrence no longer has a Start of its own.
- A meeting made into a series while editing (Recurring, or the repeat list) starts on its own Start date. Custom on an existing series keeps that series' start and end.
- The rules are in desktop/qml/series_start.mjs (afterMove, defaultSeries, preset), used by MeetingForm. Tested by desktop/tests/series_start.test.mjs: 7 tests, with seven red drills that each failed.
- AC #6: a series read from elsewhere whose range starts later opens and saves unchanged. Loading never moves its start, so recurrenceEdited stays false and nothing about its repeat is sent. A time-only change keeps it too (the tests above).
- AC #5 is in part: there is no separate Start any more, and a new series starts on its Start date. The new-meeting form still has its repeat list rather than Teams' panel; that panel, shared with the event page's, is the second PR, after cal54's pictures.
- Still to pin, after cal54's edit leg: what OST sends when a later-starting series' Start date is moved, against what Teams sends (a Rust test of update_event_request).

Pinned for the first PR (calendar agent, 2026-12-23): cal54's Teams create bodies (CreateCalendarEvent, Teams 26334, test2, Pacific). A daily series on Wed Dec 23, 2026 10:00 sent DailyRecurrence Interval 1 with EndDateRecurrence StartDate 2026-12-23, EndDate 2027-03-23 (Teams' default Until for a daily, three months). A weekly one at 17:00 sent WeeklyRecurrence DaysOfWeek Wednesday, FirstDayOfWeek Sunday, with NoEndRecurrence StartDate 2026-12-23. Both ranges start on the event's own day, and Graph's masters start there. series_start.test.mjs pins OST's Daily and Weekly choices for the same events to that (8 tests; the red drill, a range a day later, failed 3). cal54's OST legs (the old build with a later Custom Start): a Mon Jan 4 event with a daily Start of Jan 11 became a master on Mon Jan 11, nothing left on Jan 4; a Wed Jan 6 weekly with Start Fri Jan 8 became a master on Wed Jan 13. The edit leg (Teams moving a series' Start date, daily and on a day that isn't its weekday) follows in cal57, 2026-12-24 02:00 UTC; what OST sends for it is pinned after that.
<!-- SECTION:NOTES:END -->
