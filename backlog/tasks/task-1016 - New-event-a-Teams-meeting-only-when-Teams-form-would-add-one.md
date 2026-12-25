---
id: TASK-1016
title: 'New event: a Teams meeting only when Teams'' form would add one'
status: In Progress
assignee:
  - '@calendar-agent'
created_date: '2026-12-23T02:28:00Z'
updated_date: '2026-12-24T11:38:00Z'
labels:
  - calendar
  - parity
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams desktop 26334's own New event form (the Outlook form in Teams' calendar) saves an event with nobody invited without a Teams meeting: cal53 (2026-12-23, test2, a weekly series with no attendees) read back isOnlineMeeting false, and the form's Teams meeting switch says it will be turned on automatically once an attendee is added. OST's meeting form turns the Teams meeting on by default, so an event OST makes with nobody invited gets a join link and an online meeting Teams wouldn't have made (cal51 and cal52's events read back isOnlineMeeting true). Not changed yet: what decides Teams' switch isn't known.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Measured in Teams' own form: the Teams meeting switch with nobody invited, after one attendee is added, and after they are removed again; and whether it follows the mailbox's add-online-meeting-to-all-meetings setting (Outlook's calendar settings) or only whether anyone is invited. The Teams version is recorded.
- [ ] #2 OST's New event does the same: its Teams meeting switch starts and changes as Teams' does, for your own calendar and another of yours.
- [x] #3 Tests pin the switch's starting state and its change on adding and removing people. A red drill fails on today's always-on default.
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-24 (calendar agent), e5c9af5fc. What Teams' form does, as its code (Teams 26334's hosted Outlook compose, owa.72611 / HostedCalendarFunctionalBoot) reads: when the mailbox's cloud setting onlinemeetings_enabledbydefault is on (read with 'true' in any case) and the switch hasn't been set by hand, a change to the required or optional people (not rooms) turns the Teams meeting on when anyone is invited, and off again when nobody is and there's no join link yet. The setting unset counts as off there. The switch's state at open isn't in the cached code; #1 measures it. OST now: calendar_prefs reads the setting (onlineByDefault true/false/null). New event starts the switch on for a channel or personal meeting (as before) and otherwise only when someone is invited and the setting isn't off. Adding or removing people moves it as above until you set it yourself. Unset (null) follows the people, keeping today's behaviour for invited meetings; false never turns it on by itself. online_default.mjs holds the rule. Tests: online_default.test.mjs 3/3, calendar_net_tests (outlooks_online_meeting_default_is_read_as_outlook_reads_it and the defaults test) on GitHub 50 passed. Red drills: always-on at open 2/1, and without openNew's line 2/1. #1 and #2 need Teams measured in a slot.

Second pass, after the coordinator's read: follow() in online_default.mjs decides the switch on three changes. The people invited follow afterInvites. A channel taken off and Outlook's setting read after the form opened (Schedule meeting from a chat opening the calendar the first time) put the switch as at opening (atOpen), unless it was changed by hand. Only an open new event's own form follows: not while loading, nor a channel's, a personal account's or a virtual appointment's. MeetingForm can't be built in the QML tests (it needs the backend), so online_default.test.mjs tests follow itself, 6/6, and the wiring by the form's source. Red drills: without the new cases 4/2, and without the form guard 4/2. For the slot, one line each: a channel taken off with nobody invited, and the setting read after Schedule meeting from a chat.

Built so far: a new event's Teams meeting switch follows Teams' rule (online_default.mjs atOpen, afterInvites, follow for invites, a channel taken off and Outlook's onlinemeetings_enabledbydefault read late; MeetingForm wired; Save and the switch read the personal account through root), with node tests and red drills (#3). Open: #1 (Teams' own form measured: nobody invited, one added, removed again, and the mailbox setting) and #2 (OST against it), both in slot S3 today.
<!-- SECTION:NOTES:END -->
