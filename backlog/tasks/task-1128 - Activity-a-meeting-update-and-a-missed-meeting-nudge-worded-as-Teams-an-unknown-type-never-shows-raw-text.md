---
id: TASK-1128
title: >-
  Activity: a meeting update and a missed-meeting nudge worded as Teams; an
  unknown type never shows raw text
status: To Do
assignee: []
created_date: '2026-12-25T00:27:00Z'
labels:
  - parity
  - desktop
  - activity
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in slot A+B (2026-12-25 00:18 UTC, testpc2, OST main be65f3dcb's release harness build against Teams desktop 26334.1708, same account OST Test 2, same feed; TASK-0635 #1's notes). Two Activity items read differently: (1) msGraph/privateMeetingUpdated: OST's headline shows the raw <DateTimeRange><StartDateTime>…</StartDateTime><EndDateTime>…</EndDateTime></DateTimeRange> text, where Teams shows '<person> updated <meeting> <date and time range>' (e.g. 'OST Test 1 updated OST 4:13 PM Dec 25, 3:12 AM - 3:42 AM'); (2) call/missedMeetingNudge: OST shows '<person>: missedMeetingNudge', where Teams shows '<person> asked you to join a meeting' with the meeting's name as its place line ('Meeting with OST Test 3'). Ugly, nothing lost: not a hotfix. The two captured items (names replaced) go in as test fixtures.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A meeting update (msGraph privateMeetingUpdated) reads as Teams: '<person> updated <meeting>' with the meeting's date and time range, never the raw DateTimeRange text
- [ ] #2 A missed-meeting nudge (call/missedMeetingNudge) reads as Teams: '<person> asked you to join a meeting', with the meeting's name as its place line
- [ ] #3 An activity type OST doesn't know never shows XML or its internal type name: a neutral sentence with the person and the chat instead
- [ ] #4 Unit tests with the two captured items (names replaced) as fixtures, and one for an unknown type
<!-- AC:END -->
