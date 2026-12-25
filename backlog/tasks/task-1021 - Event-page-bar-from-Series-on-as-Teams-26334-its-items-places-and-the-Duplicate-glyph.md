---
id: TASK-1021
title: >-
  Event page bar from Series on, as Teams 26334: its items' places and the
  Duplicate glyph
status: To Do
assignee: []
created_date: '2026-12-23T05:57:00Z'
labels:
  - calendar
  - parity
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-0812's side by side (cal33, 2026-12-18) left two small differences on an organizer's event page bar. From Series on, Teams 26334's items sit 3 to 5 px further right than OST's, because Teams' Event toggle is a little wider. And Teams' Duplicate glyph differs slightly from OST's. Everything else on the bar matched in Light, Dark and High contrast.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The Event toggle's width and the places of the items after it match Teams 26334's at 1600 px, measured side by side
- [ ] #2 The Duplicate button's glyph is Teams' own
- [ ] #3 Compared side by side with Teams desktop 26334 in Light, Dark and High contrast (Teams' theme only through teams_theme.sh)
<!-- AC:END -->
