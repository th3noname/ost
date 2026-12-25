---
id: TASK-1065
title: Changing how often a series repeats keeps its rule and its count (0.6.5)
status: Done
assignee:
  - '@claude-ci'
created_date: '2026-12-24T05:30:00Z'
updated_date: '2026-12-25T04:23:00Z'
labels:
  - calendar
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Changing only how often a series repeats (its interval) or its start, in OST from 0.5.0 to 0.6.4, rewrites the series rule: fromGraph reads a relativeMonthly or relativeYearly pattern ("fourth Thursday") as a day of the month, and drops a numbered end ("12 times"), so the save sends "every 2 months on day 24, no end" (TASK-1015 slot cov1015, 2026-12-24 04:50 UTC, testpc2, OST Test 2: leg O1 on main f1f242f55, Graph after the edit absoluteMonthly interval 2 dayOfMonth 24, range noEnd). A weekly x10 series becomes endless the same way. An ordinary save (recurrenceEdited false) is safe: no Recurrence is sent.

Teams 26334 for the same edits keeps the rule and the count (UpdateCalendarEvent, legs R and N): RelativeMonthlyRecurrence DayOfWeekIndex Fourth, DaysOfWeek Thursday, Interval 2 with NumberedRecurrence NumberOfOccurrences 12 StartDate 2026-12-24; WeeklyRecurrence Thursday FirstDayOfWeek Sunday Interval 2 with NumberedRecurrence NumberOfOccurrences 10 StartDate 2026-12-24.

For 0.6.5, from 0.6.4 (14861816f): only the kept rule, its Rust part and the three flags (read, intervalSet, rangeSet), set from the existing Set recurrence dialog; no new panel and no new texts.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Only the interval or the start changed: the series keeps its own pattern (relativeMonthly, relativeYearly, weekly days) and its own range kind (numbered count, end date, no end) with the new interval or start
- [x] #2 An end set or removed in the dialog sends the form's range; a changed unit or changed weekdays send the form's rule, as before
- [x] #3 All three ways out do it: Outlook's UpdateCalendarEvent, the personal account's update, and a channel meeting's changes
- [x] #4 Where the dialog or summary would still describe the rule wrongly, the save does not silently do what it says; an existing sentence (meeting_info.rs's relative ones) is used where there is one
- [x] #5 Tests against the bodies Teams sent in legs R (fourth Thursday x12, interval 2) and N (weekly x10, interval 2), with red drills: without read, and without the range kind
- [x] #6 CHANGELOG line for users
- [x] #7 O1 live on the 0.6.5 build (c0dfe4bc5): a fourth Thursday x12, Repeat every 1 -> 2 through Set recurrence, saved: Graph's master keeps relativeMonthly thursday/fourth, numbered 12, with interval 2; a moved Start takes the new start's weekday and place; the form's words name the kept rule
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Kept rule (0.6.5, from 0.6.4): the form marks a series read from Graph (read, intervalSet, rangeSet, startSet; desktop/qml/series_kept.mjs), CalendarView's onSubmit forwards them, and Rust (src/api/calendar.rs, kept_ews) sends the series' own pattern and range kind with what changed. A relative series whose start moves takes the new start's weekday and place (relative_place: days 22-28 are the Fourth, 29-31 the Last, as Teams sends them).

Evidence:
- #1, #3, #5: src/api/calendar_kept_rule_tests.rs: a_changed_count_keeps_the_first_monday_12_times_on_your_calendar (Outlook's UpdateCalendarEvent), a_team_series_keeps_its_rule_for_a_new_count_or_until (channel meeting), a_personal_series_keeps_its_rule_for_a_new_count_or_until (personal account), a_new_count_sends_what_teams_sent_for_the_fourth_thursday_and_weekly_x10 (legs R and N), a_new_count_goes_where_the_middle_tiers_pattern_keeps_its_own, a_series_by_date_takes_its_new_starts_day_and_keeps_its_count, a_middle_tier_series_by_date_takes_its_new_starts_day, a_last_weekday_series_stays_last_while_its_start_stays.
- #2: until_removed_from_an_end_dated_rule_ends_never_on_your_calendar, an_end_removed_from_a_numbered_middle_tier_series_ends_never; desktop/tests/series_kept.test.mjs (a new unit or weekday is the form's rule).
- #4: the_form_says_the_rule_its_save_sends, a_yearly_rule_with_a_new_count_is_refused_on_your_calendar; desktop/tests/tst_meeting_form_kept_words.qml and tst_calendar_kept_words.qml (the form asks the calendar backend for the kept rule's words).
- The hand-over: tst_calendar_kept_words.qml's test_a_new_interval_reaches_the_update_with_the_rule_kept and test_a_moved_start_reaches_the_update_with_the_rule_kept open the fourth Thursday x12 from 2026-12-24 in CalendarView's form, change it as Set recurrence does, save through primaryAction and Edit series' Save, and read the flags calendarAction("update") carries.

Red drills (drill-verdict):
- Kept rule, base GitHub 51520948983: "BASE OK: 4512 ran, 0 failed"; without read: RED 10 of 10; without the range kind: RED 8 of 10; the form's words: RED 1 of 1.
- New start's place (cf9e00dac), base 51564173746: "BASE OK: 12 ran, 0 failed"; drill 51564172237 (the old place rule): "RED: api::calendar::kept_rule_tests::a_middle_tier_series_by_date_takes_its_new_starts_day, api::calendar::kept_rule_tests::a_series_by_date_takes_its_new_starts_day_and_keeps_its_count, api::calendar::kept_rule_tests::the_form_says_the_rule_its_save_sends (6 of 24)" (each line twice in ghbuild's log: 9 passed, 3 failed).
- The hand-over (9470adea1, local qmltestrunner): "BASE OK: 5 ran, 0 failed"; CalendarView's two forwarding lines taken out: "RED: qmltestrunner::CalendarKeptWords::test_a_moved_start_reaches_the_update_with_the_rule_kept, qmltestrunner::CalendarKeptWords::test_a_new_interval_reaches_the_update_with_the_rule_kept (2 of 5)".

Teams, measured (2026-12-24):
- calrel2 (testpc2, OST Test 2): the Start of a fourth Thursday x12 series moved in Teams' panel: Jan 28 2027 sent Fourth, Dec 31 Last, Dec 18 Third Friday (the panel's words for Jan 14: "second Thursday").
- A deliberate difference in the count: for a moved Start, Teams sent RecurrenceRange NoEndRecurrence with StartDate the new start (Graph: noEnd, numberOfOccurrences 0). OST keeps the series' NumberedRecurrence from the new start: changing the start isn't asking to drop the count.
- calrel1 leg 4 (testpc1, OST Test 1): a weekly Thursday x12 series from Dec 24, "Edit this and all following events" from the fifth (Jan 21), Interval 2: Teams sent WeeklyRecurrence Interval 2 with NumberedRecurrence 12 StartDate 2027-01-21; Graph: the new series numbered 12 from Jan 21, the old one ends 2027-01-14 (4 occurrences). Teams starts the full count again too; 0.6.5 matches. A title-only "following" edit sends no Recurrence (calendar.rs this_and_all_following_goes_to_the_occurrence_as_outlook_sends_it).

Open: #6 (no CHANGELOG line for it on this branch yet) and #7 (O1 live on the 0.6.5 build, calrel3, 2026-12-24 12:00 UTC on testpc1 as OST Test 3).

#6: the release's CHANGELOG (the ci agent's draft for 0.6.5, "A repeating meeting keeps its pattern") covers it, with a new start taking the pattern along and the form describing the pattern that will be saved; no line of its own here.

#7, calrel3 (2026-12-24 12:00 UTC, testpc1, OST Test 3, the 0.6.5 harness build of c0dfe4bc5, sha256 717343d19d2e…): a fourth Thursday x12 from Thu 2026-12-24 14:00 PT made through Graph, opened in OST, changed in Set recurrence and saved through the form and Edit series' Save:
- a. Repeat every 1 -> 2: Graph relativeMonthly, interval 2, daysOfWeek [thursday], index fourth, numbered 12 from 2026-12-24. The form (keptRepeatSource, the calendar backend): opened "Occurs every month on Fourth Thursday @ 2:00 PM", in the dialog and after its Save "Occurs every other month on Fourth Thursday @ 2:00 PM".
- b. leg a's series, Start -> Fri 2026-12-18: Graph relativeMonthly, interval 2, daysOfWeek [friday], index third, numbered 12 from 2026-12-18. The form: reopened "Occurs every other month on Fourth Thursday @ 2:00 PM", in the dialog and after its Save "Occurs every other month on Third Friday @ 2:00 PM".
- Flags before each Save: a. read, intervalSet; b. read, startSet. Deleted (204), test3's events read back 0.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Changing only how often a series repeats, or its start, keeps the series' own rule and its count, as Teams does.

Changes:
- The meeting form marks a series read from the server (read, intervalSet, rangeSet, startSet; desktop/qml/series_kept.mjs); CalendarView forwards the marks and src/api/calendar.rs sends the series' own pattern (relativeMonthly, relativeYearly, weekly days) and range kind (numbered, end date, no end) with only what changed.
- An end set or removed, a new unit or new weekdays still send the form's rule.
- All three ways out do it: Outlook's UpdateCalendarEvent, the personal account's update and a channel meeting's changes.
- A relative series whose start moves takes the new start's weekday and place (days 22-28 the Fourth, 29-31 the Last, as Teams sends them); the form's words describe the rule that will be saved.

Evidence:
- src/api/calendar_kept_rule_tests.rs against the bodies Teams sent (a fourth Thursday x12 and a weekly x10, interval 2), desktop/tests/series_kept.test.mjs, tst_meeting_form_kept_words.qml and tst_calendar_kept_words.qml; red drills without the marks, without the range kind and without the form's forwarding lines.
- Live on testpc1 (OST Test 3): a fourth Thursday x12 with Repeat every 1 -> 2 kept relativeMonthly fourth Thursday, numbered 12, interval 2; a moved start took the new weekday and place.
<!-- SECTION:FINAL_SUMMARY:END -->
