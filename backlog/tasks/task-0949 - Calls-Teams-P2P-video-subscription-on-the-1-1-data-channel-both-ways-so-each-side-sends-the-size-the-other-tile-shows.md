---
id: TASK-0949
title: >-
  Calls: Teams P2P video subscription on the 1:1 data channel, both ways, so
  each side sends the size the other tile shows
status: To Do
assignee: []
created_date: '2026-12-22T00:32:00Z'
updated_date: '2026-12-22T05:18:00Z'
labels:
  - calls
  - video
  - network
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams 26334 (web calling bundle, calling-pluginless) asks a 1:1 peer for the size its video tile shows with its P2P video subscription, protocol "video-subscription-v1": JSON on the 1:1 data channel ("main-channel", data id 32, reserved by Teams). On connect each side sends {"type":"p2p-capability","supportedProtocols":["video-subscription-v1"]}, the other answers p2p-capability-ack; the receiver then sends {"type":"p2p-video-sub","sequenceNumber":n,"fmtParams":{"max-fs","max-mbps","max-fps"}} from its tile (the rendered size rounded to its receive table 180/240/360/540/720/1080, capped by webrtcRecvVideoMaxFS), again on every tile change; the sender applies it as caps (applyCapabilities: maxFs, maxFps, maxMbps). Without an answer within 5 s it falls back to an SDP re-offer carrying the subscription in the H.264 fmtp.

OST answers none of it: the 72-byte p2p-capability shows as "data channel message not read data_id=32 len=72" (live, 2026-12-21, OST calling Teams web), so Teams web re-offered after its timeout (max-fs=2040 for a 960x540 tile). #652 honours that fallback re-offer and caps a 1:1 camera's bitrate per size as Teams' send table; this task does it on the data channel, within the first second and on every tile change, and asks the peer for OST's own tile size, or Teams desktop keeps sending OST more than it shows.

Built so far: OST's 1:1 data channel (meeting_media, the peer session); the camera's SendControl and get_at, which take a request below the negotiated level; #652's subscribed_limits for the fallback re-offer.

Live evidence (cb652, 2026-12-22): both sides exchanged the capability and the ack within 2 ms of the data channel opening. Teams web sent its first p2p-video-sub about 31 s later, and its fallback SDP re-offer in the #652 leg also came about 30 s after connect. So the wait before the first subscription is Teams web's own. OST sends what the first offer allows (960x540 from the bitrate scaler) until then. Starting smaller is a separate task. The real message is pinned in the unit test: {"type":"p2p-video-sub","sequenceNumber":1,"fmtParams":{"max-fs":920,"max-mbps":33750,"max-fps":3000,"profile-level-id":"64001f"}}
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Both capability messages: OST answers a peer's p2p-capability with p2p-capability-ack and sends its own p2p-capability when the 1:1 data channel opens, so Teams doesn't fall back to a re-offer
- [ ] #2 A peer's p2p-video-sub caps OST's camera (max-fs, max-mbps, max-fps) within the first second and on every change, never above the negotiated level or OST's own ceiling; 30 fps where max-fps allows
- [ ] #3 Input checked: a capped message length, missing, zero or absurd values rejected, stale or repeated sequence numbers ignored, unknown types ignored; tests for each, red drill
- [ ] #4 Live, OST with Teams desktop and with Teams web on one link, window and test pattern: size, fps and bitrate each way against Teams desktop to Teams desktop, and no re-offer fallback in OST's log
<!-- AC:END -->
