---
id: TASK-1007
title: >-
  Calls: Teams ends a call after about 100 video re-offers (429 Too many media
  renegotiations)
status: In Progress
assignee:
  - '@claude-calls'
created_date: '2026-12-22T18:08:00Z'
updated_date: '2026-12-25T04:23:00Z'
labels:
  - calls
  - video
  - teams-interop
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams ended two 1:1 video calls from its side with callEnd code 429, "Too many media renegotiations have occurred on this call leg." It happened in slot cbrepearly on 2026-12-22, with OST calling Teams desktop 26334.1708 on testpc2. Both calls went through a media processor (52.115.x):
- C1, main 38f7350fc: ended after 2 min 20 s.
- C2, #860 build: ended after 4 min 16 s.

For a user, this is a dropped call.

In each call the processor sent OST 99 re-offers, at up to about 2 a second. Each one changes only the video fmtp: max-fs flips between 2040 (540p) and 3600 (720p), together with max-mbps. OST answered every re-offer (HTTP 202).

In the same slot:
- K2, #861 build, 1.5 % loss: 51 re-offers, and the call survived.
- K1, #818 build: 2 re-offers.

This morning's slot (cb860, same Teams build, same boxes) had 2 re-offers in each C leg, and max-fs 3600 never appeared.

OST's own sending stayed at 640x360@15 (target 600 kbit/s) in every leg. Whether OST takes part in the loop is not known yet. Candidates:
- OST's answers to the re-offers.
- OST's REMB crossing the level where Teams switches between 540p and 720p. In C2, Teams sent OST 1280x720 once OST's REMB reached 2202 kbit/s.
- The size of Teams desktop's window or tile on testpc2.

Real Teams clients may change video subscriptions in-band instead of by SDP; see TASK-0949 (p2p-video-sub).

Logs: ~/.cache/ost-agents/callbar/s860/outrep (cb860-C1/C2/K1/K2.log) and s860/out (this morning's C1/C2).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 For each re-offer in C1, C2, K1 and K2: the time since OST's previous answer, what OST answered (max-fs, max-br, a=x- lines, source lines, o= version), and whether the next offer follows an answer by a fixed delay
- [x] #2 The differences between K1 (2 re-offers), K2 (51) and C (99), and between the morning and afternoon C legs, are written down: call order and direction, window state, what OST asked to receive and at which size, and OST's REMB around the 540p/720p step
- [ ] #3 A live check reproduces the loop on purpose on main (Teams' window size across the edge; OST's REMB held steady versus moving), and shows whether 0.6.2 behaves as main does
- [ ] #4 Either OST's part is fixed and a live call survives 10 minutes in the same set-up, or the cause is shown to be on Teams' side and written down with what a user can do
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-22, from the logs of cbrepearly and this morning's cb860:
- OST's re-answers are byte-identical apart from the o= version (one higher each time), and have been in every leg.
- Half of Teams' re-offers change nothing: in C2, 48 of 98 are identical, 25 go 2040 to 3600 and 24 go back.
- The next re-offer comes 0.3–0.5 s after OST's 202 (83 of 98 in C2, 93 of 98 in C1).
- Teams' first max-fs=3600 offer comes 50–54 s into the call. This morning's legs and K1 never got one.
- OST's answers answer the x-data line inactive, so there is no 1:1 data channel. Teams falls back to SDP re-offers for its P2P video subscription (f3f928fba, TASK-0949).

2026-12-23, slot cbr2, 00:45–01:17 UTC, OST calling Teams desktop 26334.1708 on testpc2:
- Teams' window was 1184x610 (normal) on a 1600x900 screen at DPR 1, with the call window at 1600x852. No viewport override was used, because the storm came on its own.

| Build | Re-offers | Identical re-offers | Call end |
|---|---|---|---|
| main a830cc18a (with #652) | 19 in 3 min 10 s | 4 | ours |
| the same + test switches | 23 in 6 min 20 s | 4 | ours |
| v0.6.2 tag with the test harness | 81 in 3 min 30 s, 66 of them 0.3 s after OST's 202 | 38 | ours |
| #860 79a638476 | 99 | — | 429 after 2 min 13 s |
| main 38f7350fc | 99 | — | 429 after 1 min 56 s |

- Teams' 2040↔3600 flips happen with every build (14 with main, 41 with 0.6.2).
- 0.6.2 and the old main send a fixed 640x360 at 15 fps. Main with #652 follows the re-offer's max-fs and sends 960x540 at 30 fps.
- Reading: Teams repeats its subscription while it receives less than it asked for.
- The answer-echo and delay switches ran on main, which doesn't storm, so they were inconclusive (echo: 1 re-offer in 60 s against 2–4 for normal; delay 2 s: 0).
- Next: the same switches on a 0.6.2 base, plus sending 960x540@30 when asked.

AC #1 (per-re-offer timing and answers) and AC #2 (the differences between legs) are done above.

- 2026-12-23 (slots cbr3, cbr4, cbr5 on linuxlt → Teams desktop 26334.1708.5530.6563 on testpc2): the storm comes from the frame rate as sent, not the size or the bitrate. At 15 fps sent, 640x360 and 960x540 (even at 1350 kbit/s) reached the 99 in about 2 minutes. At 25 and 30 fps sent, calls settled at 4.6–6.5 re-offers a minute and stayed up.
- Long calls on the fix: 21 min (30 fps camera) and 29 min (15 fps camera filled to 30) had 33 and 35 re-offers. After about two minutes they come in pairs (max-fs 2040, then 3600), and the gap before each pair doubles: 30, 62, 127, 256, 516 s. That is Teams backing off on its own; what we sent did not change at the flips.
- OST camera off: 0 re-offers in each of three 60-s pauses. The storm came back after the camera went on again.
- While an answer is held, Teams holds back its own changes too: its camera going on reached OST 23.8 s late with a 30-s hold (cbr3). So no answer waits more than 30 s, and our own changes send a held answer first.
- Fix: PR #897 into release/0.6.3, stacked on #896. It sends a 1:1 camera at 30 fps (gaps filled with the last picture for up to 1 s), and paces limits-only re-offers by count (at once up to 10, 2 s up to 30, 5 s up to 60, then 30 s). After the merge back, main has it too.
- 0.6.2 users who cannot update: leave the camera off in long calls (0.6.2 release page, after 0.6.3 is out).

- 2026-12-23 09:40 UTC, merge back to main: the pacing and held answers go to main; 0.6.3's 1:1 camera numbers (640x360, 30 fps, 800 kbit/s) and the fill do not (main keeps its own video sender: 1280x720 at the camera's own rate, the estimate). Glare: with a re-offer of ours pending, theirs is answered at once and ours goes again (test glare_in_a_reoffer_storm_answers_theirs_at_once_and_ours_goes_again); the held answer's turn ends before the glare resend.
- Stays In Progress and blocks the next feature release until main is measured: slot cbr6 (2026-12-23 12:00-13:15 UTC, linuxlt + testpc2): main and main + pacing, each with a 15 and a 30 fps camera; re-offers a minute, max-fs, our sent size and rate, 429 or not. If main storms at 15 fps, the fill becomes its own PR on main (Cadence/Pacer) with tests and a slot; if not, it is not built.

- 2026-12-23 cbr6/cbr6b (linuxlt -> testpc2 Teams desktop, one run per leg): main without pacing at 15 fps reached Teams' 429 (99 re-offers in under 2 min); main at 30 fps 21 re-offers, faded; main+pacing at 15 fps 2 re-offers; main+pacing at 30 fps 67 in 10 min, 57 held, call stayed up. Pacing is needed on main (in the 0.6.3 merge-back); the 0.6.3 fill is not ported.
- Each 2040<->3600 flip remade main's encoder (the level's bitrate is in its key): local 94654b9b6 keeps OpenH264's encoder through a level-only change; measured against the base in the next slot, with repeats of M15/M30.

cbr8 (2026-12-23 14:35–15:44 UTC, test accounts, OST to Teams desktop):
- K30 (encoder kept through level-only flips): 29 re-offers in 10 min, 3 encoders all at start-up. The storm comes without encoder remakes, so they are not its cause.
- S720: the 720p hook never fired (a 3600 re-offer leaves no ceiling); it sent 960x540 at 600 kbit/s throughout. Fixed locally for the next run.
- No VSR and no APP packet in 52 min of RTCP (S720 + L); PLI/FIR came as usual.
- L, 42 min: 39 Teams re-offers, no 429; 22 by minute 10, then 0.53 a minute. That projects to about 80 in 2 hours plus our own offers.
- Each OST camera off/on costs about 4 renegotiations: our 2 offers and 2 Teams re-offers within 6 s of the camera coming back.
- Hypothesis (coordinator): our main-video line has no `a=rtcp-fb:* x-message app` line (MS-SDPEXT 3.1.5.30.2) while Teams' own lines do, so Teams can ask for other sizes only by re-offer. Variants A and B run at 17:20.

cbr9 (2026-12-23 17:20–18:03 UTC):
- A (our offer adds `a=rtcp-fb:* x-message app recv:src,x-pli` beside x-signaling-fb) and B (the same without x-signaling-fb): Teams answered both video lines with port 0. Our camera re-offers got 491 "Negotiation is in progress." or video at port 0 again. No video, so no VSRs.
- v0.6.3 with test-harness, 30 min, 30 fps fill: 36 re-offers, no 429, about 0.5 a minute after minute 10; each OST camera off/on was followed by 2–3 Teams re-offers.
- Next (cbr10): the camera-off safety net live; D (Teams calls OST, our answer mirrors the offer's x-message line); C and C2 (Teams' own send+recv form, without and with x-signaling-fb).

cbr10 NET leg (2026-12-23 21:08–21:19 UTC, safety-net build 89225e1b8, threshold lowered to 12, OST calls Teams desktop):
- The net fired once at 74 s, after 11 Teams re-offers and 2 of ours. With our camera off, Teams sent no re-offers in 5 minutes, and we sent none. The notice stayed the whole time and cleared when the camera came back.
- After the camera came back on: 4, 7, then 10 re-offers (cumulative) in 3 minutes, about 3 a minute, and the net did not fire again. No 429.
- Finding: the storm comes only while our camera is sending, at about 3 a minute once it is back on.
- Still to check: that a screen reader speaks the notice (Accessible.announce). Run an AT-SPI listener on linuxlt during a net leg and record the announcement event.

cbr10 D/C/C2 (2026-12-23 21:19–21:36 UTC, LOCAL experiment build ost-cbrd 3c8903c00):
- D: Teams desktop calls OST; our answer mirrors the offer's main-video `a=rtcp-fb:* x-message app send:src,x-pli recv:src,x-pli` / `a=rtcp-rsize`, without x-signaling-fb. Video works (960x540 at 30 fps, 10.5 min). 0 VSRs. 13 re-offers by minute 9, no 429.
- C (OST calls with Teams' own send+recv line, without x-signaling-fb) and C2 (the same with x-signaling-fb): Teams answers main-video at port 0, and our camera re-offers are refused. 0 frames.
- With cbr9's A and B: Teams refuses video whenever OST's offer has an rtcp-fb x-message line on main-video. When Teams makes the offer and we mirror its line, it still sends no VSR. So the missing VSRs are not what keeps the re-offers coming; the storm follows our camera (NET leg).

**Cause analysis from the logs (2026-12-24 00:00 UTC, no slot; runs K30, S720, L, T, NET, D, outrep C1/C2):**

What changes in Teams desktop's limits-only re-offers:
- Only main-video's max-fs, and max-mbps with it (always max-fs × 30).
- These never change in any offer: max-br=3333, max-fps=3000, b=CT:4000, x-mediabw 12000, the ssrc ranges, x-source. There are no x-caps and no simulcast.

What we sent in the 10 s before each re-offer was flat:
- Size and frame rate: 960x540 at 30 fps (640x360 on 0.6.3/NET).
- Target: 600 kbit/s.
- Keyframes every 2 s on a fixed GOP.
- Close to 0 PLIs, and 0 % loss in the receiver reports.
- Our answers are byte-identical except for the version.

The swing follows a fixed schedule:
- The ladder at camera start: 240 → 1200 → 2040 within 1 s → 3600 after about 50 s.
- After that, only 3600 → 2040 → 3600. The dip intervals double from about 2.5 s up to about 630 s, the same in every run:
  - K30: 3, 5, 12, 19, 37, 76, 143, 275 s.
  - L: 3, 5, 11, 19, 36, 72, 141, 273, 541, 627, 629 s.
  - D: 10, 19, 38, 77, 146, 282 s.
- Each dip lasts 0.4, 0.7, 1.3, 2.6, 4.7, 8, 12, 17, 20 s.
- About a third of the offers are identical 3600 repeats, 0.6 s after Teams' acknowledgement of our answer.
- Camera off (NET): no dips. When the camera came back, the series went on at 37 and 72 s instead of starting over.
- Nothing of ours changes the schedule: not our size, our rate, pacing, the call's direction, or rtcp-fb mirroring.
- Only a real uplink cap changes it. In outrep C1 and C2 (1000 kbit/s cap), the series turned into flapping every 1–4 s at the exact second the cap went on. That is how those legs reached 99.

Teams 26334's JS:
- The desktop media decisions aren't in the JS (native SlimCore). That needs testpc2's binaries (slot cbr11, step SC).
- The web stack (webrtc2) shows how Teams works:
  - Its 1:1 max-fs is the remote tile's height step (1200/2040/3600 = 480p/540p/720p).
  - "Poor perf. Limiting resolution … from 720p to 540p" (limitResolutionOnPoorPerformance) caps the tile one step down.
  - Changes go over the data channel ("video-subscription-v1", data id 32) and fall back to a re-offer when the peer doesn't answer its capability message within 5 s.
- Teams desktop opened the 1:1 data channel in every run but sent nothing on it.

Likely causes:
- **H1:** Teams' receive-side bandwidth estimate of our app-limited 0.6–0.8 Mbit/s stream never confirms 720p, so it re-probes with a backoff.
- **H2:** we never send 720p when 3600 is allowed.
- **H3:** a renderer or performance timer inside Teams.

The separating experiment is in slot cbr11 (2026-12-24 05:50–06:50 UTC). Build rd4 (ost-cbrd 272639695, LOCAL), script s860/rep11.sh:
- Control.
- F: 960x540 at 2.5 Mbit/s.
- R: 1280x720 at 600 kbit/s.
- FR if both have an effect.

**Open questions (2026-12-24, coordinator):**
- Teams desktop's clientEndpointCapabilities (15611602) has bits 16 and 2^21 (2097152) that OST's (9320170) doesn't. Neither has a name in the JS yet (2^22 is streaming-mode preheat).
- For #818's live check: does Teams send VSRs once our answer has the FID group with RTX (a 100-wide x-ssrc-range, as in Teams' own offers)? This only applies if cbr11's leg P shows nothing.

**The quality fix for Teams desktop 1:1 calls, whatever the swing turns out to be (coordinator, 2026-12-24 ~02:00 UTC):** #860 (th3noname's REMB) plus TASK-0845 (probing, calls agent).
- On main a Teams-desktop 1:1 camera has no send-side estimate: Teams drops the transport-wide extmap, and REMB is #860.
- So the camera runs at SEND_KBPS = 600 kbit/s flat (webrtc_video.rs), a quarter of what Teams allows (its send table: 540p 1125, 720p 2500).
- With #860's REMB-only estimate, and TASK-0845's probing to lift an app-limited sender past EstimateCap's 600 floor, the camera follows up to SEND_KBPS_ESTIMATED 2500, held per size by camera_kbps/size_kbps.
- This goes first when th3noname answers (merge notes: callbar/p860/merge-notes.md).
- cbr11 tests it: if F has an effect, leg F2 runs 960x540 at 1125 kbit/s, the form we'd ship.

**cbr11 (2026-12-24 05:50–06:23 UTC, ran by itself under systemd; log callbar/s860/slotr11/run.log):** no verdict counts.
- CTL (rd4, 960x540 at 600): first 3600 after 43.8 s, 4 dips by 180 s (at 3.2, 15.4, 31.7, 64.3 s), 12 re-offers. That is not the control seen before, so the runner marked F and R as not counting.
- F (960x540 at 2.5 Mbit/s): sent 2530 kbit/s steady. The first 3600 came at once (0.0 s). 1 dip at 0.5 s, 3 re-offers. Runner verdict "slows", not counted.
- R (1280x720 at 600): first 3600 after 46.3 s, 0 dips, 3 re-offers, 605 kbit/s. Runner verdict "stops", not counted.
- P (Teams desktop calls OST rd5): INVALID. OST's log showed no incoming call and it wasn't connected within 60 s, so the VSR question for #818 is still open.
- F2 (960x540 at 1125): sent 1139 kbit/s steady. First 3600 at 0.0 s, 1 dip at 0.8 s, 3 re-offers. Runner verdict "slows", not counted.
- Every leg: video check VALID (longest gap 0.1 s), no 429s, no renegotiation lines in Teams' log. Reports with fraction lost > 0: CTL 3/64, F 3/102, R 6/107, F2 6/102. Teams desktop's call-health readout was empty on every leg.
- Both legs at a higher rate (F, F2) got Teams' first 3600 at once and then only 1 dip. That fits the rate being what matters, but it only counts once a control repeats the earlier control.
- Clean-up: linuxlt is clean (no OST, test camera or camguard units left) and testpc2's Teams hung up, with CDP off. Both are muted. ostcast.sh wasn't on linuxlt (not found), so there was nothing to disable.
<!-- SECTION:NOTES:END -->
