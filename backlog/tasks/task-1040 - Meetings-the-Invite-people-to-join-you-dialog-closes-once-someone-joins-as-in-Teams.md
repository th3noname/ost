---
id: TASK-1040
title: >-
  Meetings: what the "Invite people to join you" dialog does when someone joins,
  as in Teams
status: To Do
assignee:
  - '@claude-callbar'
created_date: '2026-12-23T23:27:00Z'
updated_date: '2026-12-23T23:28:00Z'
labels:
  - parity
  - desktop
  - calls
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
OST opens "Invite people to join you" (Copy meeting link / Add participants / Share via default email) on landing in your Meet now while you're alone (Teams' ShareMeetingInviteDialog with isOpeningOnLanding, InviteDialog.qml). It stays open, dimming the stage, after someone else has joined: in the 0.6.4 live check of 2026-12-23 23:00 UTC (testpc1, test4 in OST, test1 joining from Teams on the web) it was still up with People 2, over the call's notices. What Teams does with its landing dialog when another participant joins is not measured yet (it may close it, or leave it until dismissed). Shot: ~/.cache/ost-agents/calls/t064live/out/r-20261223T230010Z/1-shot-recording.png (also 2- and 3-shot-*.png). Found by the calls agent; for the call bar agent.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 What Teams desktop does with its landing invite dialog when another participant joins is measured (closes, stays, or changes) and recorded with the build
- [ ] #2 OST does the same when another participant joins; your own second device doesn't count as someone joining
- [ ] #3 Opened again from the call bar while others are in, it behaves as Teams' does
- [ ] #4 Tests with a drill, and one live meeting where a second account joins while the dialog is up
<!-- AC:END -->
