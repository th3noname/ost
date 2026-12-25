---
id: TASK-1004
title: A repeating meeting on another calendar keeps its day and time
status: Done
assignee:
  - '@claude-coverage'
created_date: '2026-12-22T16:48:00Z'
updated_date: '2026-12-24T07:17:00Z'
labels:
  - calendar
  - bug
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A new event saved to another of your calendars (the event form's calendar picker, through Graph) was sent with its times in UTC. For a repeating event Graph then reads the repeat in UTC too: a weekly meeting whose UTC date differs from its local date (an evening meeting west of UTC, an early morning east of it) repeats on the wrong weekday, the repeat's start date doesn't match the first meeting's, and every occurrence moves by an hour when daylight saving time starts or ends. An all-day event went as midnight to midnight UTC.

Affects 0.6.0 to 0.6.2. Fixed for 0.6.3: such events go in the form's own time zone, as local times, so the weekdays, the start and end dates and the time of day are the ones the form shows.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A new event on another calendar is sent with local times in the form's time zone (Windows zone name), timed or all day, repeating or not
- [x] #2 A weekly repeat keeps its weekday in that zone and its range's start and end dates are local dates that match the first meeting
- [x] #3 When the form has no zone, the calendar's own zone is used; a zone OST can't name fails with a message, never UTC
- [x] #4 Tests cover a Wednesday 17:00 Pacific weekly, an early morning in Asia/Tokyo, a daily repeat across the March and November changes, an all-day event and a half-hour zone (Asia/Kolkata), red-drilled against the old code
- [x] #5 Other requests that send a repeat or an all-day event are checked for the same mistake
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built so far: graph_event_from_form sends timed events as local times in the form's zone and all-day events as midnight to midnight of their days, under the zone's Windows name (events_tz::windows_id: CLDR's Windows-to-IANA list, checked against the zone's offsets over two years). The repeat's range has recurrenceTimeZone and starts on the first meeting's local date; its endDate is the form's last day, inclusive, as Graph's recurrenceRange documents and as the form reads it back. With no zone on the form, schedule() uses the mailbox's zone, or the system's when the mailbox says UTC; a zone with no Windows name fails with "Outlook has no time zone for ..." and nothing is posted.

Same mistake elsewhere: the middle tier's create (mt_event) fell back to UTC when the form had no zone, so a repeat or all-day event made there drifted the same way. It now goes in the system's zone (its Teams key and wall clock); a repeat or all-day event with no nameable zone is refused, and only a single event, or a system that is on UTC, still goes as UTC. Checked and fine: new_event_body and propose_new_time (single instants), update_event_request (offsets and the series' zone), find_meeting_times (sets recurrenceTimeZone), addToMyCalendar (a server-side copy), project_agent (deliberately as Teams does).

Box check on linuxlt (tree 7fbe87844): both workspace clippy runs clean; teams-cli 3746 passed, ost-desktop 513, ost-vfx 119, 9. Red drills: with the old graph_event_from_form, 7 of the Graph tests fail (Pacific weekly, Tokyo, daily across March and November, all day, Kolkata, the schedule() net test, the updated older test); with mt_event's old UTC fallback, 5 of its 6 tests fail.

Then (#882's CI and Codex): Ubuntu 26.04 without tzdata-legacy lacks the old names ("Asia/Calcutta"), and windows_id reached key_for_iana only for names with a slash ("Japan", "CET", "GMT"). Every name tzdata links to another zone is now read as that zone (OLD_NAMES, tzdata 2026d), and any name zone_named reads goes through key_for_iana, still checked to keep the same offsets; a name whose zone no zone of Teams' list keeps the time of (Canada/Mountain under tzdata 2026d) still has none. Box-checked with TZDIR on a copy of zoneinfo without the 253 old names, and drilled: the slash rule back, the old-name fallback out (on that copy), the offset check out.

- After Codex on #882 (2026-12-23): a single timed event goes in UTC again, to Graph byte for byte as v0.6.2 sends it (pinned against v0.6.2's own output: a plain day, the repeated hour 01:30-07:00 to 01:00-08:00 on 2027-11-07, a zone with no Windows id); only a repeating or all-day event needs the zone, and such an event in a zone with no Windows id is refused. The middle tier sends a single event without the form's zone in UTC again.
- Windows ids are checked against the zone Windows (CLDR) means by them, not Teams' list: MountainStMexico (Chihuahua, UTC-6) goes as Central Standard Time (Mexico), since Windows reads Mountain Standard Time (Mexico) as Mazatlan (UTC-7); MidAtlanticSt as UTC-02 and KamchatkaSt as Russia Time Zone 11 (their ids aren't Windows' any more). No other key of Teams' list changes.
- The middle tier keeps Teams' own key (MountainStMexico): which zone Teams' service reads for that key can't be told without a live test, so the form's key is left as it is.
- A series whose first meeting starts inside the repeated hour of a clock change still goes in local time: Graph holds a series to its wall-clock time, so the first meeting can land in either of the two 01:30s.
- cal52 (live, testpc2/test2, 2026-12-23 00:10 UTC, 7bcaee502's build) passed: the second calendar's weekly series on Wednesdays 17:00 Pacific across March 14, the all-day event on Dec 24 alone, the default calendar's weekly right. A test pins those three events' exact JSON from 7bcaee502 and passes on both heads.

Codex on #882, round 3:
- Another calendar (Graph): a Custom repeat's Start after the event's day moves the first meeting there (same time of day in the system's zone, across clock changes; same length; all-day stays midnight to midnight), so Graph's startDate is the event's day. An earlier Start keeps the event's day; a repeat ending before its first meeting is refused.
- Another calendar without the form's zone: a repeating or all-day event goes in the system's zone (no mailbox read). When the event's zone puts the first meeting on another day than the form's, the weekdays and last day move with it.
- Your own calendar (the middle tier) is sent exactly as 0.6.2 sent it, a later Start and its range included (pinned against v0.6.2). What Teams does there with a later Start, and what an edit of a series does with its StartDate, needs a live check first: a task of its own on main.
- Every recurrence dialog field checked for another calendar: interval, several weekdays, end date, no end, start date; monthly and yearly are still refused there, as in 0.6.2.

Closing sweep 2026-12-24: on main since #882 (0ba601161; 15c93eee3, 7fbe87844, 4d2e934e5, efe877004, de1eb80d0) and in v0.6.3. Proved by src/api/calendar_other_calendar_tests.rs (a_wednesday_evening_weekly_in_pacific_repeats_on_wednesdays_at_its_time, an_early_morning_in_tokyo_keeps_its_day, a_daily_repeat_keeps_its_time_of_day_across_the_march_and_november_changes, an_all_day_event_is_midnight_to_midnight_of_its_days_in_its_zone, a_repeat_or_all_day_event_in_a_zone_outlook_cant_name_is_refused_never_sent_as_utc), calendar_event_zone_tests.rs, calendar_range_start_tests.rs and calendar_cal52_pin_tests.rs.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A repeating or all-day meeting on another calendar keeps its day and time in its own zone, across DST changes. A zone Outlook can't name is refused, never sent as UTC. Shipped in #882 and v0.6.3. Proved by calendar_other_calendar_tests.rs and the zone and range tests.
<!-- SECTION:FINAL_SUMMARY:END -->
