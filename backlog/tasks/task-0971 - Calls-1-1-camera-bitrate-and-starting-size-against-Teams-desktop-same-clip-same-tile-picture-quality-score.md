---
id: TASK-0971
title: >-
  Calls: 1:1 camera bitrate and starting size against Teams desktop (same clip,
  same tile, picture-quality score)
status: To Do
assignee: []
created_date: '2026-12-22T04:57:00Z'
labels:
  - calls
  - video
  - network
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The cb652 slot on 2026-12-22 (Teams web 26334 receiving from each sender over 1:1 P2P) measured these.

- At 640x360 and 30 fps, Teams desktop sent 192-269 kbit/s, about 229 on average. OST with #652 or TASK-0949 sent 554-627 kbit/s, about 577.
- OST caps each size at Teams' own RES_TABLE SEND maxBr, which is 575 for 360p. That is a ceiling, and Teams desktop's encoder stays well under it.
- The two senders used different test cameras: Teams desktop on testpc2 used testdev's pattern, and OST on testpc1 used ost-testcam. So the run can't say whether the content explains the gap.

The question is whether OST needs more bits than Teams desktop for the same picture.

Starting size: Teams desktop sent 640x360 from Teams web's first stats row (15 fps in the first second, 30 by +10 s), even into a 950x539 tile. OST starts at 960x540, because the first offer's max-fs=8160 allows up to 1080p. It stays there for about 20-30 s, until Teams web subscribes (TASK-0949) or re-offers (#652). That wait is Teams web's own: in both legs the capability exchange finished within 2 ms of the data channel opening. So OST should start at 360p, as Teams desktop does.

Evidence: ~/.cache/ost-agents/callbar/s652/out (L1-L4-rx.jsonl and cb652-L2/L3/L4.log) and s652/slot652/run.log.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Teams desktop and OST each send the same recorded clip, through the same virtual camera, to Teams web at the same 640x360 tile (and at a 960x540 tile). For each, the run records bitrate, fps and a picture-quality score (VMAF, or SSIM if VMAF can't run) of the received video against the source clip.
- [ ] #2 From those numbers, OST's encoder settings or its per-size target are changed so that its picture is no worse than Teams desktop's at no more bandwidth, or the task records why the current settings already meet that.
- [ ] #3 A 1:1 call to Teams starts at 640x360 (Teams desktop's starting size), not 960x540, and moves to the tile's size when the peer subscribes or re-offers. A unit test pins the starting size, and it fails without the change.
- [ ] #4 A live re-measure against Teams desktop on the same tile confirms the first three criteria, with the build shas recorded.
<!-- AC:END -->
