---
id: TASK-1043
title: >-
  Calls: the 45-minute conversation keep-alive (UpdateConversationLinks every
  2700 s less jitter), after measuring long meetings without it
status: To Do
assignee:
  - '@calls-agent'
created_date: '2026-12-23T23:48:00Z'
labels:
  - calls
  - parity
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams sends a joined conversation's notificationLinks link a keep-alive ({} body) every conversationKeepAliveTimeoutSec (2700 s) less 10-20% random jitter, and the full UpdateConversationLinks after a failure (calling-pluginless sendToUpdateConversationLinks(false), Teams 26334). OST sends none. Measure first: in a meeting held 60+ minutes with OST and no keep-alive, do roster pushes still come (someone joining, muting, starting the recording after the 60-minute mark)? If they stop, raise this to high. Split from TASK-0914 (whose Trouter-URL-change part is done separately).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Measured: a meeting held past 60 minutes without a keep-alive, with roster pushes (join, mute, recording start) checked after the 60-minute mark; the priority set from it
- [ ] #2 Each joined conversation gets Teams' keep-alive every 2700 s less 10-20% jitter, and it stops when the conversation ends
- [ ] #3 Tests on a paused clock with drills; live: pushes still arrive after the 60-minute mark
<!-- AC:END -->
