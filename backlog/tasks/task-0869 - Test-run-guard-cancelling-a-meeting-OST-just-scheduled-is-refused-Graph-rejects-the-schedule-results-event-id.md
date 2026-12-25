---
id: TASK-0869
title: >-
  Test-run guard: cancelling a meeting OST just scheduled is refused (Graph
  rejects the schedule result's event id)
status: Done
assignee:
  - '@test-infra'
created_date: '2026-12-17T13:02:00Z'
updated_date: '2026-12-22T08:21:00Z'
labels:
  - calendar
  - testing
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In a test run, OST's harness guard (src/api/harness_guard.rs) checks who a calendar change reaches before it sends it, by reading the event's organizer and attendees from Graph: /me/events/{id}?$select=organizer,attendees with Prefer IdType="ImmutableId" (calendar::event_people). Cancelling with the id that OST's own schedule result returns (its objectId, 152 characters) fails there with HTTP 400 ErrorInvalidIdMalformed, so the guard refuses the cancel: "Refused in a test run: POST outlook.office.com/owa/service.svc reaches people who couldn't be read".
- Seen on 2026-12-17 (s34), twice, for a test-only meeting ost-test3 had just scheduled; s32's cancel of the same kind of meeting had worked.
- Cancelling the same event with the 68-character id from OST's calendar list worked.
- Live checks that schedule a meeting and cancel it at the end can leave the test meeting behind.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The guard reads an event's people whichever id form the request carries: the schedule result's OWA id is converted first (Graph translateExchangeIds), or the event is found by its iCalUId
- [x] #2 Cancelling a meeting by the id OST's schedule result gave works in a test run when everyone it reaches is a test account, and is still refused when someone isn't
- [x] #3 A test covers the id conversion or lookup, with an id of the form that failed
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- 2026-12-19 (test-infra): the cause. The middle tier's create answers with the event's REST id (objectId, about 150 characters), which OST's schedule result carries; Graph won't read a REST id under Prefer IdType="ImmutableId" (400 ErrorInvalidIdMalformed), so the guard's people read failed and the cancel was refused. event_people now translates on a 400 (translateExchangeIds, restId to restImmutableEntryId, through TeamsClient::graph_translate_exchange_ids, which isn't itself sent through the check) and reads again; an id that won't translate still refuses. The guard's EWS-to-Graph id keeps its = padding.
- Live 2026-12-19 10:21 UTC (testpc1 WSL, ost-test6 inviting ost-test5, --cal-schedule-cancel): the meeting just made was cancelled in a test run with no refusal (CALTEST schedule-cancel cancelled true). OST held its immutable id that time (the translation at create had worked), so the REST-id path itself wasn't reproduced live: AC #2 stays open for a run that holds the REST id; the network test covers it (a 152-character REST id answered 400 is translated, its people read and decided).

2026-12-21 (test-infra, with the coordinator): AC #2 closed on what was seen live plus the tests, without a live run that holds the REST id.
- Live: a meeting OST had just scheduled for test accounts only was cancelled in a test run with no refusal (2026-12-19 10:21 UTC, testpc1 WSL, ost-test6 inviting ost-test5). The guard refused a schedule that reached someone@example.com (2026-12-19 10:18 UTC: "reaches 2 people who aren't OST test accounts").
- The REST-id path can't be forced live. OST holds the REST id only when the translation at create fails, and live it succeeded. --cal-cancel-id only matches ids from OST's calendar list, which are never REST ids. A harness-only hook that cancels with the raw create id was ruled out. The path is covered by AC #3's network test: a 152-character REST id answered 400 is translated, its people read and decided, for both a test-only meeting and one that reaches someone else.
- The planned live refusal of a cancel (a meeting made with Graph, with someone@example.com invited) didn't run. graph-as.sh's device-code sign-in now stops at Microsoft's anti-phishing "Approve" page, which must not be automated (the brief's MICROSOFT SIGN-IN PROMPTS). An auth-code replacement is in progress in test-infra.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The harness guard now reads a calendar event's people whichever id form a cancel carries: on Graph's 400 for a REST id (the schedule result's objectId), event_people translates it with translateExchangeIds (restId to restImmutableEntryId) and reads again; an id that won't translate still refuses.

Validation: live on 2026-12-19 (testpc1 WSL), a meeting OST had just scheduled for test accounts only was cancelled in a test run with no refusal, and a schedule that reached someone@example.com was refused. The network test covers the REST-id path with a 152-character id answered 400, for a test-only meeting and one reaching someone else.

Limits: the REST-id path itself wasn't reproduced live (OST holds a REST id only when the translation at create fails, which it didn't live), and the live refusal of a cancel didn't run because the device-code sign-in now stops at Microsoft's Approve page, which isn't automated.
<!-- SECTION:FINAL_SUMMARY:END -->
