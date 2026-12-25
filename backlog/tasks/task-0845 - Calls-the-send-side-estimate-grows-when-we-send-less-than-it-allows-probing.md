---
id: TASK-0845
title: 'Calls: the send-side estimate grows when we send less than it allows (probing)'
status: In Progress
assignee:
  - '@claude-calls'
created_date: '2026-12-17T00:24:00Z'
updated_date: '2026-12-25T04:23:00Z'
labels:
  - calls
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Live, a 1:1 call from OST to Teams on the web with transport-wide feedback (#640 with the #652 camera) kept the send-side estimate at 608 kbit/s for the whole call. Estimator::rate_control (send_bwe.rs) only raises the estimate up to 1.5 x the acked throughput + 10 kbit/s, and holds it when that cap is lower. A camera sending less than its target (simple content, or a size limited by CPU) never raises the throughput, so the estimate never grows. Video caps then follow the estimate down: the camera stayed at 640x360 and about 200 kbit/s. WebRTC avoids this by probing: an initial probe at about 3x the start rate, and probes while application-limited (ALR). Meetings use the same estimator.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 When what we send stays under the estimate, the estimate still finds the uplink (probing at the start and while application-limited), as WebRTC does
- [ ] #2 Live: in a 1:1 call with transport-wide feedback on a fast link, the estimate passes 2.5 Mbit/s within 10 s, and a camera fed simple content is not held below its configured size by the estimate
- [x] #3 Tests: an application-limited sender's estimate rises with probe feedback; probing stops at the configured maximum and on overuse
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Live check 2026-12-22 20:30-20:53 UTC (testpc1 WSL OST test3 -> Teams web test1 in winpc Chrome :9563, transport-wide feedback; PipeWire ball pattern 1280x720; GitHub release test-harness builds: branch 4a41085d7 vs base main a321b77ee; results and logs in ~/.cache/ost-agents/calls/t0845live/out, est0845.py per leg):
- AC #2, fast link (F1 branch, F2 main): probe results reach 3.0-3.7 Mbit/s 3.3-3.5 s after media connects in both builds; the first estimate sample (the sampler starts at ~+9 s) is 3.59/3.73 Mbit/s, so past 2.5 Mbit/s inside 10 s on both. Main already does this.
- AC #2, size: the encoder stays 640x360 at 600 kbit/s from the first frame in every leg of both builds. The camera offers 1280x720 but its first frame is already 640x360, so that's the build's camera size cap, not the estimate: the estimate never held the size down, but 720p isn't exercised until the video agent's stack (#652 ...) is under this branch.
- 1000 kbit/s legs (L1/L4 branch, L2/L3 main): the estimate falls from ~3.7 to 1.2-1.4 Mbit/s within ~10 s of the cap, sits at 1.3-2.0 Mbit/s under it, and is back at ~3.6 within ~10 s of the cap's removal, the same in both builds. The sender is application-limited (~66 kbit/s received, 17.5 fps, unchanged by the cap), so only the probes meet the cap.
- The branch ignored 1 probe result while overusing in each of its legs (L1 +95.6 s 847 kbit/s; L4 +59.3 s 1013); the 0.13 Mbit/s single samples in L1/L4 are the call health reading between two probe results.
- Both builds briefly cut the video target 600 -> 52-84 kbit/s for 70-250 ms after a probe result under the cap (main L2 6 times, L3 1; branch L1 6, L4 4), then back to 600 with a keyframe: existing behaviour, not the branch's.

- Follow-up (coordinator 2026-12-22): the brief video target cut after a probe result under a cap is in both builds; it is a separate follow-up, not part of this task. The 720p check also stays open here until the video agent's stack is under this branch.

Live check 2 (2026-12-23 18:30-19:02 UTC; testpc1 ost-c OST test4 -> Teams web test1 in winpc Chrome :9563, transport-wide feedback; GitHub release test-harness builds: branch e44568617 on main 2b0b7cbe9 vs that main; ~/.cache/ost-agents/calls/t0845live2/out; estimate sampled once a second):
- Capped good link, 1000 kbit/s on testpc1's WSL egress for 120 s, ball pattern (application-limited): estimate samples under 300 kbit/s, branch 0/120 and 0/120 (lowest 1050, 960 kbit/s), main 0/120 and 1/120 (lowest 1110, 170).
- Narrowing link, snow pattern at full rate, then 300 kbit/s for 60 s: the estimate under 300 kbit/s 1.2 and 1.9 s after the cap on the branch, 2.8 and 2.0 s on main (the unit test: 0.840 s both). While throttled the branch climbs back to about the link (0.20-0.33 Mbit/s) while main sits at the 80 kbit/s floor; once the cap lifts the branch is at 1.2 Mbit/s within ~3 s and 3.6 within ~25 s, main still at 0.12-0.27 Mbit/s 30 s on. The video target under 300 within 0.07-0.56 s in all four legs.
- Unit test (seconds_to_follow_a_narrowing_link): 2 Mbit/s -> 500 kbit/s under a full-rate sender, under 500 kbit/s 0.840 s after the drop on the branch and on main.

Built so far: probing on main from #640/#652 (a cluster at the start, a higher one after each good answer, another every few seconds while application-limited; the result raises the estimate); #923 adds no probe while overusing (a probe answered while overusing doesn't count), the overuse cut from the link's measured limit while application-limited, each sequence counted once (a report repeated or a lost packet reported again adds nothing), and a bound on what one compound packet's feedback reports cost. AC #1 by code and tests: the_first_probe_goes_once_something_has_been_sent, sending_under_the_estimate_probes_every_few_seconds, an_answered_probe_raises_the_estimate_and_probes_higher (and live check 1: probe results at 3.0-3.7 Mbit/s 3.3-3.5 s after media connects). AC #3: an_answered_probe_raises_the_estimate_and_probes_higher, no_probe_at_the_maximum, no_probe_while_overusing, a_probe_answered_while_overusing_does_not_count. Open: AC #2's 720p part (the camera's first frame is 640x360 in these builds, so a 1280x720 send under the estimate isn't exercised yet).
<!-- SECTION:NOTES:END -->
