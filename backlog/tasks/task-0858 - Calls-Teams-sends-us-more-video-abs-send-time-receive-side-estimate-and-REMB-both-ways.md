---
id: TASK-0858
title: >-
  Calls: Teams sends us more video: abs-send-time, receive-side estimate and
  REMB, both ways
status: In Progress
assignee:
  - '@claude-calls'
created_date: '2026-12-17T03:04:00Z'
updated_date: '2026-12-25T04:23:00Z'
labels:
  - calls
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Live 2026-12-17 (testpc2, Teams desktop 26304.1215): Teams desktop's 1:1 offer carries abs-send-time (extmap:1), Skype's own fast_bandwidth_feedback#version_3 (extmap:3), rtcp-fb transport-cc, rtcp-fb goog-remb on video, and x-bwealgorithm rmestimator bwc packetpair webrtc. It has no IETF transport-wide-cc extmap, so transport-wide feedback never runs with Teams desktop. OST answers none of these, so Teams gets no bandwidth feedback and sends its camera at 320x180 to 424x240, about 7.5 fps. Approach: answer abs-send-time and goog-remb; run a receive-side delay-based estimator on abs-send-time (libwebrtc RemoteBitrateEstimatorAbsSendTime: inter-arrival delay gradient, trendline, AIMD) and send REMB; parse Teams' REMB and feed it to our send estimator, alongside TASK-0845's probing. Only if Teams desktop ignores REMB, implement the Skype extension.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Our answers and offers carry abs-send-time and goog-remb as Teams offers them, and we stamp abs-send-time on what we send
- [ ] #2 A receive-side estimator on abs-send-time (inter-arrival delay gradient, trendline, AIMD) sends REMB for the camera stream; tests with synthetic arrivals cover ramp-up, overuse and loss
- [ ] #3 Teams' REMB to us is parsed and bounds our send estimate; tests
- [ ] #4 Live, a 90 s 1:1 call with Teams desktop sending its camera to OST, before and after: received size and fps over time, and the REMB values sent; Teams goes above 640x360
- [ ] #5 If Teams desktop ignores REMB: the fast_bandwidth_feedback#version_3 extension's format is documented from captured RTP and supported with transport-cc feedback
- [ ] #6 Once #860 is on main: ADDED_SHARE_MID, REOFFER_TOKENS and the added_share_line field in webrtc_audio.rs are built only with video, so `cargo clippy -p teams-cli --all-targets --features audio -- -D warnings` passes (voice isolation's part went with the VA-API frame_num fix)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Contrast measured live 2026-12-17 (testpc2 on Wi-Fi, Teams desktop 26304.1215): in the #613 channel meeting, through the media processor (which runs transport-wide feedback with us), Teams desktop's camera reached OST at 1280x720, 29.6–30.4 fps, 0 lost, over 3 min. In a 1:1 call (peer to peer, Teams offers no IETF transport-wide extmap and we answer no feedback) it came at 320x180, later 424x240, ~7.5 fps, identical on main, +#640 and +#641+#640. Teams' 1:1 video packets carried no header extensions at all (tcpdump, 217 packets in 30 s), since our answer accepts none.

Paused 2026-12-17 in favour of th3noname's implementation (posted on #640, 09:25 UTC). It covers abs-send-time and goog-remb in 1:1 offers and answers, a receive-side delay-gradient estimator sending REMB, Teams' REMB and loss bounding the send estimate, the peer's H.264 fmtp limits as a ceiling, and NACK over RTX with coalesced keyframe requests. Our part is to review it and live-test it on the Teams desktop rig (before and after against main: received size and fps both ways, REMB values, keyframe requests, NACK/RTX counts, and optionally a 1 Mbit/s capped leg). This task closes with that PR if it meets the acceptance criteria.

th3noname's implementation is PR #860, with thanks: abs-send-time and goog-remb in 1:1 offers and answers, the receive-side estimator sending REMB, and Teams' REMB and receiver reports bounding the send estimate (AC #1 to #3). The live numbers are on the PR: Teams desktop's camera reached OST at 640x360 and 30 fps with 0 lost, against 320x180 and 424x240 at about 7.5 fps on main, and went to 1280x720 within 10 s of OST's REMB rising. Once #818 is on main we merge main and #818 into their branch (a merge commit, their commits as they are), with one commit on top: a 1:1 sender follows a REMB that has held below its own rate for 3 s (EstimateCap), as with Teams desktop REMB is all the call learns of its uplink. Then a live 1:1 check against Teams desktop, under a 500 kbit/s uplink cap too.
<!-- SECTION:NOTES:END -->
