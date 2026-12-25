---
id: TASK-0950
title: >-
  Calls: ask a 1:1 peer for OST's own video tile size (Teams' P2P video
  subscription, receiving side)
status: To Do
assignee: []
created_date: '2026-12-22T00:36:00Z'
updated_date: '2026-12-22T05:18:00Z'
labels:
  - calls
  - video
  - network
dependencies:
  - TASK-0949
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams' receiver asks the sender for the size its video tile shows (P2P video subscription, "video-subscription-v1", on the 1:1 data channel, data id 32: p2p-video-sub with max-fs, max-mbps and max-fps, from the rendered tile rounded to its receive table 180/240/360/540/720/1080, again on every tile change; an SDP re-offer with the same fmtp when the peer doesn't speak it). OST answers a peer's subscription for its camera (TASK-0949) but never asks for its own: Teams desktop keeps sending OST more than OST's call window shows (on a 960x540 or smaller tile, 720p at up to 2.5 Mbit/s).

Built so far: the protocol's messages and checks (p2p_video_sub, TASK-0949); OST's receive slots ask a meeting processor for their size (source requests); OST's call window knows its remote video's size.

For the sender side's reading of max-fps: Teams' sender (26334 web calling) applies a subscription's max-fps from the data channel without dividing it by 100 (applyPeerCapabilities: maxFps: e["max-fps"]), where its SDP path divides by 100. So a max-fps OST sends this way doesn't cap Teams' frame rate (3000 reads as 3000 fps); only max-fs and max-mbps take effect. Send max-fps in hundredths as Teams does, and don't count on it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 OST sends p2p-video-sub for the remote video tile of its 1:1 call window: its rendered size rounded as Teams rounds it, again when the window or layout changes (throttled as Teams does)
- [ ] #2 A peer that doesn't speak the protocol gets OST's re-offer with the same fmtp instead, as Teams falls back
- [ ] #3 Tests with red drill: the size for each tile, the throttle, the fallback
- [ ] #4 Live: Teams desktop and Teams web sending to OST follow OST's tile (size, fps and bitrate measured against Teams desktop to Teams desktop on the same window)
<!-- AC:END -->
