---
id: TASK-0985
title: >-
  Calls: 1:1 camera with Teams desktop has no rate signal; a weak uplink keeps
  the camera at the size table's rate
status: To Do
assignee: []
created_date: '2026-12-22T11:23:00Z'
updated_date: '2026-12-22T11:28:00Z'
labels:
  - calls
  - video
  - network
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
On a 1:1 with Teams desktop, OST's camera has no way to lower its rate for a weak uplink.

From the code (main and the #652 stack, #652 to #659):
- The send-side estimate exists only with transport-wide-cc, and Teams desktop's 1:1 answer has none. So the camera runs at the size table's rate (575 kbit/s for 640x360 in #652, 600 on main).
- EstimateCap follows an estimate only once that estimate has been above that rate.
- Nothing lowers the rate from receiver-report loss or keyframe requests.
- #860 (abs-send-time + REMB) adds the only signal: Teams desktop's REMB.

Live, slot cb860 (2026-12-22, testpc1 OST -> Teams desktop 26334 on testpc2, 640x360 camera, uplink held with tbf burst 6000 latency 200 ms):
- 1000 kbit/s for 2 minutes, about 2 minutes with video in both legs:
  - main (38f7350fc) paced at 600 kbit/s; Teams desktop asked for 1 keyframe.
  - #860 (f8a2783f3) paced at 600; its estimate fell from about 3100 to 1500-2500 kbit/s; 2 keyframe requests.
- 500 kbit/s: no result. The test camera's 4-minute clip ended as this phase began, so OST sent no video. Teams desktop's keyframe requests every 5 s and #860's frozen estimate (2087) came from that, not from the cap.

The repeat slot (2026-12-22 17:30 UTC) measures 500 kbit/s with a 12-minute clip, for main, #860 and Teams' own sender (C3).

Side note from leg R3 (OST #860 -> Teams web): Teams web sent OST only 320x180 at about 120 kbit/s although OST's REMB said 1110 kbit/s. OST sends no p2p-video-sub on that build (TASK-0949 isn't in it), and with TASK-0949 Teams desktop went to 640x360 at 30 fps. So it's most likely what we don't ask for, not Teams web's own limit.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 On a 1:1 with Teams desktop and the uplink held to 500 kbit/s, OST's camera rate goes under the cap within a few seconds, and Teams desktop's keyframe requests drop to none or about as few as at 1000 kbit/s; measured live, numbers in the task
- [ ] #2 The signal used (REMB, receiver-report loss, keyframe requests or the delay of our own packets) has a unit test that fails without the change
- [ ] #3 No change at 1000 kbit/s or with an open link (same size, rate and keyframe requests as main); measured live
<!-- AC:END -->
