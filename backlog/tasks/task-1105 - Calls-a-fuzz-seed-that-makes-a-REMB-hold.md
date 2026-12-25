---
id: TASK-1105
title: 'Calls: a fuzz seed that makes a REMB hold'
status: To Do
assignee: []
created_date: '2026-12-24T15:15:00Z'
labels:
  - calls
  - fuzzing
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
After #860 and the REMB rule on top of it are on main. The remb fuzz target asserts that a REMB that holds (SendSide::remb_holds: it bounds the estimate, hasn't risen for 3 s, and we send at least 0.8 of it) leaves the estimate within 80 kbit/s to 4 Mbit/s. Its seeds advance the clock 300 ms a packet with few packets, so the replay very likely never reaches a REMB that holds; that branch is covered by the unit tests only.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A seed (written by fuzz/tests/write_seeds.rs) that sends media and REMBs long enough for a REMB to hold, and a check that the replay reaches remb_holds() true at least once
- [ ] #2 A drill that breaks the bound shows the replay red on that seed
<!-- AC:END -->
