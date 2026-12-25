---
id: TASK-1088
title: 'VA-API decoder: a far frame_num gap costs as little as a short one'
status: To Do
assignee: []
created_date: '2026-12-24T09:41:00Z'
labels:
  - calls
  - security
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The GPU H.264 decoder (main only, not in a release) fills a gap in frame_num by stepping through every skipped frame_num, up to 65,535 per picture, though only the last num_ref_frames become pictures. A peer that jumps far on every picture makes each one cost that many steps.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A gap in frame_num costs at most num_ref_frames steps, however far it jumps
- [ ] #2 The order counts after a gap are the same as when each skipped frame_num went by
- [ ] #3 Tests count the steps and use no wall-clock time
<!-- AC:END -->
