---
id: TASK-1066
title: >-
  Calls: each transport-wide feedback report counts a packet once; the send
  estimator keeps a bounded window
status: To Do
assignee: []
created_date: '2026-12-24T05:44:00Z'
labels:
  - calls
  - security
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
On main since 725485bb3 (2026-12-15, transport-wide congestion control in 1:1 calls), the send-side estimator takes transport-wide feedback from the other person in a 1:1 call. Every packet a report says arrived went into the estimator window, and that window was pruned only by the arrival times the report gives. A peer repeating its reports on recent packets, with no time passing between the arrivals, made the window grow for as long as the call lasted. Repeats also counted those packets twice in the throughput and the loss.

No released version is affected: up to 0.6.4, and on 0.6.5 base 14861816f, the estimator takes feedback only in meetings, from the meeting media server.

Blocks the feature release.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each transport-wide sequence counts once: for its arrival, and for its loss at its first report
- [ ] #2 The estimator window also drops what was sent longer ago than the send history is kept (our own clock), so it stays bounded by what we send in that time
- [ ] #3 Tests: 10,000 repeats of one report leave the window, the loss count and the estimate as after the first; a packet reported lost, then arrived, counts its arrival once; arrivals running backwards for 60 s of sending keep the window bounded. Each red-drilled
<!-- AC:END -->
