---
id: TASK-1061
title: >-
  Hidden-name channel meetings: mask only what Teams masks (the meeting post and
  its replies), not the whole channel
status: To Do
assignee: []
created_date: '2026-12-24T04:26:00Z'
labels:
  - parity
  - desktop
  - meetings
  - privacy
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-0901 (2026-12-24, coordinator). OST keeps a hidden-name meeting's masking for its chat. In a team channel, that chat is the whole channel thread: after one hidden-name meeting there, OST masks its attendees' names in every post of the channel until sign-out (thread-only entries never go). Channel members see each other's names in the channel anyway, so this over-masks.
What Microsoft says: nothing about channel meetings. As of 2026-12-24, the support article "Hide attendee names in Microsoft Teams meetings and webinars" (updated 2026-11-23) never mentions channels; it scopes the masking to the stage, roster and chat, with breakout rooms, meeting details and apps excepted. "Meeting options in Microsoft Teams" (updated 2026-09-24) notes a channel limitation only for recording and transcript access. Set-CsTeamsMeetingPolicy (AttendeeIdentityMasking, updated 2026-12-11) says nothing about channels. In Teams 26334's options code, MaskIdentitiesForRole is listed for webinars (Webinar_AttendeeExperience) and the general meeting options; no channel rule was found.
To do: first check in a tenant that offers Hide attendee names whether a channel meeting offers it at all and what Teams shows in the meeting post's replies and in the rest of the channel. Then mask only what Teams masks, probably the meeting post and its replies, by the post id OST now keeps with each meeting's masking.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Recorded in a tenant that offers Hide attendee names: whether a channel meeting offers it, and what Teams shows in the meeting post's replies and in the channel's other posts
- [ ] #2 OST masks a hidden-name channel meeting's names only where Teams does; the channel's other posts show names as Teams shows them
- [ ] #3 Tests cover a channel with one hidden-name meeting: its post's replies masked, another post not
<!-- AC:END -->
