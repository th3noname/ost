---
id: TASK-1041
title: >-
  Calls: an answered 1:1 call's callbacks move to a new push address
  (UpdateConversationLinks), after measuring what a drop costs today
status: To Do
assignee:
  - '@calls-agent'
created_date: '2026-12-23T23:46:00Z'
labels:
  - calls
  - parity
  - desktop
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-0914's re-registration at a new Trouter address covers calls OST placed or joined (OutgoingCall). An incoming 1:1 call OST answered (ActiveCall) keeps the callbacks its answer registered: on 0.6.x every push-socket reconnect gives a new address, so after one the conversation and call controller push its updates (the other side hanging up, holding, adding video, transfer) to an address nobody listens on. First measure what a user sees today after such a drop on an answered call: does OST notice the other person hanging up, holding or turning video on? If it doesn't, it's a candidate for 0.6.5 too (tell the coordinator before building). Found by the calls agent while building TASK-0914.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Measured on 0.6.4 with a cut after answering (test accounts, Teams desktop calling OST): whether OST notices the other side hanging up, holding and turning video on after the reconnect, recorded with the logs
- [ ] #2 An answered call's conversation takes its callbacks at the new address as Teams' updateLinksToTrouter does (once per address, never two at once, one retry), and those three updates reach OST after a cut
- [ ] #3 Tests against the mock with drills; a live check with 2 cut calls and 1 control
<!-- AC:END -->
