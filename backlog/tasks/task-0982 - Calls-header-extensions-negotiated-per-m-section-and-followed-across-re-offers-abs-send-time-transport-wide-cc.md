---
id: TASK-0982
title: >-
  Calls: header extensions negotiated per m-section and followed across
  re-offers (abs-send-time, transport-wide-cc)
status: To Do
assignee: []
created_date: '2026-12-22T11:19:00Z'
labels:
  - calls
  - network
dependencies:
  - TASK-0858
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
#860 (abs-send-time and REMB in 1:1 calls) handles header-extension ids for the whole call, as TWCC already does on main. Three cases are left from its review, all cases Teams doesn't produce today.

1. The abs-send-time id and goog-remb are read from the first match in the whole SDP and answered on every section. An offer that has an extension on only one m-section gets it echoed on the others, and an offer with different ids per section (no BUNDLE) gets the first id everywhere.
2. The stamp id and the receive estimator's id are fixed when the session starts. A re-offer that moves or drops abs-send-time (or TWCC) gets a correct answer, but OST keeps stamping and reading the old id.
3. For abs-send-time, take_answered_twcc takes the answer's id, but offer_to_keep keeps the offered id. An answerer that doesn't echo our id leaves the kept offer (used for later re-answers) out of step with what OST stamps.

Live, slot cb860 (2026-12-22, Teams desktop 26334, both directions, 3 re-offers each way):
- Teams offers abs-send-time on every section.
- Teams answers OST's id 1.
- Teams keeps id 1 in every re-offer.

So none of the three happen with Teams now; they matter for other peers or a future Teams change.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Extension ids and rtcp-fb are parsed and answered per m-section; an extension offered on one section only is answered there only; a test per case
- [ ] #2 A re-offer or re-answer that moves or drops abs-send-time or transport-wide-cc moves or stops OST's stamping and reading of it from the next packet; a test
- [ ] #3 The offer kept for re-answers carries the id the answer chose; a test with an answer that picks a different id
<!-- AC:END -->
