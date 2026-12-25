---
id: TASK-1054
title: 'Moderated meeting staging as Teams: staging text on the pre-join, bar hidden'
status: To Do
assignee: []
created_date: '2026-12-24T03:32:00Z'
labels:
  - parity
  - desktop
  - meetings
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Split off TASK-0600 AC #5 (2026-12-24). Teams (docs/spec/call-and-meeting-window.md §1 L45, L716 and the pre-join states table, L963): in a moderated meeting, until a moderator joins, the call is in Staging; the pre-join shows "A moderator is required due to org policy. The meeting will start when they join." (preset R0) and the call bar is not mounted (meetingCapability.isModeratorEnabled).
Moderated meetings are Teams Premium's moderator-governed meetings (Message Center MC1061104, roadmap RM486833): a Teams Premium organizer, Information Barriers v2, and moderators the compliance team sets in Microsoft Purview.
BLOCKED: the test tenant has no Information Barriers or Purview moderators, so no such meeting can be made, and what OST receives in that state (join response, conversation state) can't be seen; building it without that would be guesswork. Such a tenant costs money: Randy's decision.
Teams 26334's strings (main-locale-en-us): "A moderator is required due to org policy. The meeting will start when they join.", "Due to org policy, the meeting can't continue without a moderator.", "The moderator has ended the meeting."
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A moderated meeting before a moderator joins shows Teams' staging text on the pre-join, with the bar hidden
<!-- AC:END -->
