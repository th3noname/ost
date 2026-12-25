---
id: TASK-1129
title: A new meeting is booked at the system's time, whatever zone the mailbox is in
status: In Progress
assignee:
  - '@calendar-agent'
created_date: '2026-12-25T00:36:00Z'
updated_date: '2026-12-25T01:44:00Z'
labels:
  - calendar
  - timezone
dependencies: []
priority: high
type: bug
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
OST's create path (schedule → mt_event_in) sent the form's wall-clock times with the system's offset, and the mailbox's zone as eventTimeZone. The middle tier drops the offset and reads the times as wall-clock times in eventTimeZone, so with the system on New York and the mailbox on Pacific a 1:30 PM meeting was booked for 1:30 PM Pacific, three hours late (tz4, 2026-12-24: single and weekly DIFFERENT +3.0 h). Since 41d932089 (TASK-0050), first released in v0.2.0. The update path (OWA UpdateCalendarEvent) keeps the offset and was right; existing meetings are shown right.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A new single, weekly and all-day meeting made with the system's zone different from the mailbox's lands at the system's time (measured live, read back through Graph)
- [ ] #2 A system zone with no Teams key of its own (America/Vancouver, America/Edmonton since 2026) gets a key whose zone keeps its offsets over the event's own span; none: a single meeting at its moments in the mailbox's zone, a repeat refused before anything is sent
- [ ] #3 A form whose offset is no longer the system's (the zone changed while OST ran) keeps its moment; a repeat is refused
- [x] #4 A channel meeting made with a different system zone lands at the system's time (measured live)
- [ ] #5 Unit tests and red drills cover each branch; the main version uses TASK-1011's key chooser only
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Fix on the release line: tz-create-zone (c49b3fe28). Main: tz-create-zone-main (b5f1818c4), TASK-1011's teams_key_of/keeps_same_time_from as the only chooser, the span check kept.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
tz5 (2026-12-25 00:10–00:33 UTC, testpc1, OST Test 4, mailbox Pacific, build dd4858569 stripped 32ab1bf8…): every case MATCH: single 1:30 PM New York 18:30Z; weekly 11:30 PM / 1:00 AM / 10:00 AM New York, three occurrences each; Los Angeles control; Edmonton single and weekly (2027-04-09 too, Canada Central Standard Time); both series moves through OST (update path). Clean-up: 8 deleted, left=0 on the server's word.

tz5 ran on dd4858569; the difference to c49b3fe28 is only the "mailbox zone OST doesn't know" branch, which none of the cases takes, so it counts for the candidate.

All-day case: MATCH means "start day not shifted" (Dec 26 read back as Dec 26). The runner set endAt to Dec 27, which the form takes as the inclusive last day (MeetingForm.qml:865), so a two-day event was made: a runner mistake, not the fix's.

An invited person's copy (shell, 2026-12-25 01:19 UTC, main be65f3dcb, testpc2 as OST Test 2): a meeting by ost-test1 made through ChatKeysTest.qml's schedule step with start = now + 3 h as toISOString ("Z", about 03:12:52Z), no time_zone, so the mailbox's Pacific; test2's copy (notResponded, cancelled) read start_utc 2026-12-25T11:12:52Z: the middle tier read "03:12:52" as Pacific's wall time, 8 hours late. OST's read and display were right for what the server stores; the meeting itself was booked late. Covered by the fix (a form whose offset is neither the system's nor the mailbox's keeps its moment); test row: a_new_meeting_keeps_its_moment_when_the_systems_zone_changed, the form in UTC.

tz6 (2026-12-25 01:28–01:43 UTC, testpc1, OST Test 3, TZ=America/New_York, mailbox Pacific, build dd4858569): a channel meeting in OST Test Team / OST test channel, Fri Dec 25 1:30 PM New York; the group calendar's event read 2026-12-25T18:30:00Z–19:00:00Z, originalStartTimeZone Eastern Standard Time: MATCH. Cancelled from its page in OST; the event 404. The channel's "Scheduled a meeting" post (1798162394233) was left: chatBackend isn't reachable from a --cal-test page step.
<!-- SECTION:NOTES:END -->
