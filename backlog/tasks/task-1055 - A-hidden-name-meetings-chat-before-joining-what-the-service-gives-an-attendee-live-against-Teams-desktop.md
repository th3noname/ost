---
id: TASK-1055
title: >-
  A hidden-name meeting's chat before joining: what the service gives an
  attendee, live against Teams desktop
status: To Do
assignee: []
created_date: '2026-12-24T03:44:00Z'
updated_date: '2026-12-24T03:52:00Z'
labels:
  - parity
  - desktop
  - meetings
  - privacy
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Split off TASK-0901 AC #1 (2026-12-24, coordinator's decision). In a hidden-name meeting, an attendee may open the meeting's chat before joining. Record live what the chat service then gives that attendee (members, messages, typing), against the current Teams desktop build. Teams' bundles (Teams 26304 desktop and Teams web) do no client-side masking there: Teams learns a meeting hides names only from the call (isMeetingAnonymized reads meetingDetails.meetingCapability.maskIdentitiesForRole).
BLOCKED: "Hide attendee names" isn't offered to ost-test3 in the test tenant. That was checked 2026-12-20 on a plain meeting's options, a classic webinar draft and the new Events flow, with a Teams Premium trial seat and AttendeeIdentityMasking=Enabled applied and read back. Microsoft Learn lists it as an events feature included with Business Basic, Standard and Premium, so this waits on Microsoft's rollout to the tenant. Once the option shows, a meeting with it on, an attendee test account and the organizer are enough.
What the measurement decides: whether OST's own masking of such a chat (from the pre-join on, TASK-0901) is needed, or the service already masks it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Live, on the current Teams desktop build: what the chat service gives an attendee in a hidden-name meeting's chat before joining (members, messages, typing) is recorded against Teams desktop
- [ ] #2 If the service gives an attendee real names there before joining: what Teams desktop shows in that chat is recorded next to it, and OST shows no more than Teams does (a follow-up if it does)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Carries TASK-0901's open half (2026-12-24, coordinator): TASK-0901 masks such a chat from the pre-join on, because Teams learns a meeting hides names only from the call. A chat opened before any pre-join has no source for it in Teams or OST. If the service then gives an attendee real names, compare what Teams shows; OST must not show more than Teams does.
<!-- SECTION:NOTES:END -->
