---
id: TASK-0841
title: >-
  Calendar harness runs invite OST test accounts only: refuse and log anything
  else
status: Done
assignee:
  - '@test-infra'
created_date: '2026-12-15T18:23:00Z'
updated_date: '2026-12-19T10:33:00Z'
labels:
  - calendar
  - harness
  - safety
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
On 2026-12-15 test1's meeting chat "OST calendar test: created from OST" (the --calendar-test meeting of 2026-11-05) was found to include Randy's real account. --calendar-test never invited anyone (its attendee list has always been empty; test1's events have no attendees and Sent Items no invitation): the real account became a chat member at 2026-11-05 21:41:57 UTC by joining the meeting while meeting join was being built (b17fff008, 21:55 UTC). Nothing stops a harness run from inviting a real person, though: --cal-attendee takes any address, and the calendar actions that send (schedule, update, forward, cancel, propose) and createEvent send to whoever their arguments name. In harness runs only (a test-harness build started with a harness flag), they should refuse any address that isn't an OST test account (ost-*@scnetsolutions.com) and log the refusal; a normal build, and a harness build without harness flags, must keep inviting anyone.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 --cal-attendee can only invite an OST test account (the backend refuses anyone else in a harness run and logs it) and --calendar-test invites no one
- [x] #2 In a harness run, the calendar actions that send to people (schedule, update, forward, cancel, propose) and createEvent refuse an argument naming a non-test address, with a warning in the log and the action's error
- [x] #3 The check is off in a normal build and in a harness build started without harness flags: a test proves a normal build doesn't refuse
- [x] #4 Unit tests cover test and non-test addresses, nested attendee shapes and thread ids that look like addresses
- [x] #5 One choke point decides: every calendar change (Outlook's service.svc and OWS, Teams' middle tier, Graph's calendar writes) gathers everyone it reaches (its body, the target event's organizer and attendees, or the team's members) and is refused unless all are OST test accounts; people who can't be read refuse; an unknown change naming anyone is refused (tested)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- 2026-12-15 (after four Codex rounds of per-action holes, the coordinator's design): one choke point, src/api/harness_guard.rs. In a harness run (the desktop sets it at start: a test-harness build with a harness flag, ordinary options aside) every calendar request that changes something passes check(): Outlook service.svc (non-Get/Find actions), OWS and Teams' middle tier through GuardedSend::send_guarded (calendar.rs, event_form.rs, channel_meetings.rs have no reqwest send left: a test says so), Graph's writes through TeamsClient's write methods (send_timed_guarded). It gathers the body's people, the target event's organizer and attendees (Graph id, Outlook ItemId, middle-tier iCalUId or objectId) or the team's members (group id or smtp: mailbox), refuses unless all are OST test accounts (OST_HARNESS_ACCOUNTS for personal ones), and refuses when they can't be read. The per-action checks are gone: they only build requests now.

- 2026-12-19 (test-infra, the coordinator's 'fail closed' pass): #664 had merged the choke point on 2026-12-17 with this task left open. Four places still let a calendar change through unchecked; now:
  - a body it can't read (not JSON, a stream, an x-owa-urlpostdata header that isn't JSON) refuses the change;
  - an address counts under any key, not only the address keys (thread ids, MRIs, links and text still don't);
  - people named by id (user MRIs, directory object ids under attendee- or participant-like keys) are read: you from your sign-in, a work id from the directory (GET /users/{oid}); anyone not a test account, or not readable (a personal MRI that isn't yours, a visitor, a failed lookup), refuses;
  - a change from the calendar code the classifier doesn't place (the private meeting, add to my calendar) is held to the rule for the people its body names; reads stay reads.
  The page guard (harness_web_guard.js) takes the first three (a page can't look ids up, so ids refuse there).
- Live, 2026-12-19 10:18 UTC, testpc1 WSL as ost-test6 (test accounts only): --cal-schedule with --cal-attendee=someone@example.com was refused, logged by the guard ("WARN teams_cli::api::harness_guard: Refused in a test run: POST teams.microsoft.com/api/mt/part/amer-03/v2.0/me/calendars/default/events reaches 2 people who aren't OST test accounts", 2: the form puts the address in the attendee's name too), the action failed with it, and no meeting with that subject exists. A schedule inviting ost-test5 went through (the organizer's MRI checked under the id rule) and was cancelled.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
In a test run (a test-harness build started with a harness flag), every calendar change is refused unless everyone it reaches is an OST test account; a normal build never refuses. One choke point decides (src/api/harness_guard.rs, #664): Outlook's service.svc and OWS, Teams' middle tier and Graph's calendar writes pass check(), which gathers the body's people, the target event's organizer and attendees or the team's members. It fails closed: an unreadable body refuses, an address counts under any key, people named by MRI or directory id are read and must be test accounts, and the calendar code's unrecognised changes are held to the rule. Hosted pages get the same rules from harness_web_guard.js. Tests cover each shape, a non-test MRI, a non-test address under an unknown key and a normal run; live, a non-test invitee was refused and logged with nothing sent.
<!-- SECTION:FINAL_SUMMARY:END -->
