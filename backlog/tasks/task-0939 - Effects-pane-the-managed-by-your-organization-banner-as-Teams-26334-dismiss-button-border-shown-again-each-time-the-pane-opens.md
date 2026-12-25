---
id: TASK-0939
title: >-
  Effects pane: the "managed by your organization" banner as Teams 26334
  (dismiss button, border; shown again each time the pane opens)
status: To Do
assignee: []
created_date: '2026-12-21T09:54:00Z'
labels:
  - calls
  - video-effects
  - parity
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen side by side on 2026-12-21 (TASK-0721 s52, Teams 26334.1703.5459.7547, ost-test2 under a NoFilters test policy with 2 organization backgrounds): Teams' Backgrounds banner "Some settings are managed by your organization." is a Fluent multiline MessageBar with a border, an info icon and a transparent dismiss button (data-tid dismiss-backgrounds-panel-display-banner) at its end. OST's banner (VideoEffectsPane, TASK-0641's bannerText) has no dismiss button and no border. From Teams' code (calling-custom-video-backgrounds-panel, the banner component ti): the dismissal is component state only (useState(true), onClick sets false). It isn't kept per policy or per session: the banner shows again each time the pane is opened. Built so far: the banner's text and when it shows (video_backgrounds.mjs banner(), TASK-0641).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The banner has Teams' border, info icon and dismiss button, with Teams' sizes and colours in Light, Dark and High contrast, checked side by side
- [ ] #2 Dismissing hides it until the pane is next opened, as Teams does (not kept across opens), with a test
<!-- AC:END -->
