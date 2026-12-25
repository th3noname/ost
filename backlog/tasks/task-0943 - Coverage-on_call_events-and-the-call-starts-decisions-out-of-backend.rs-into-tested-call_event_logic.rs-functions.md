---
id: TASK-0943
title: >-
  Coverage: on_call_event's and the call start's decisions out of backend.rs
  into tested call_event_logic.rs functions
status: In Progress
assignee:
  - '@claude-coverage'
created_date: '2026-12-21T13:17:00Z'
updated_date: '2026-12-22T00:40:00Z'
labels:
  - testing
  - openssf
  - desktop
dependencies:
  - TASK-0657
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
backend.rs holds 6,154 of the 16,221 lines main's Coverage run leaves uncovered (main df4d46e60, run 50793101129: 88.95% of measured lines; 90% needs about 1,540 more lines covered). Most of them are async closures and event handlers that run only with Qt's event loop and a live call, but their bodies are largely decisions: which call an event is for, what it changes, what the window shows. As backend_chat_logic.rs, call_waiting_logic.rs and presenting_logic.rs did, the decisions move into plain functions in a *_logic.rs module (inputs: the parsed event and a snapshot of what the call slot knows; output: a decision value), unit-tested per branch, and the handler applies the decision. Behaviour stays as it is.

Largest uncovered blocks (lines with code missed / source lines, at df4d46e60):

on_call_event (L11693, 1,892 source lines, 1,457 of its 1,457 measured lines missed), by event:
1. Call end (L13331, 184 / 224): which call ended (a meeting we moved out of, a breakout room, a consult call, the main call), answered elsewhere, what the window does.
2. Conversation update (L12594, 146 / 187): lock, attendee capabilities, layout, a 1:1 call turned group call.
3. Incoming call (L13037, 90 / 116): ring, wait (call waiting) or refuse.
4. Roster delta (L12894, 68 / 83): who joined, left or changed, the hand and the lobby.
5. Add-participant outcome (L12491, 65 / 85): Call me, a room, Merge Calls, the People pane's invite.
6. Tagged calls' events (L11870 60 / 77, L11807 56 / 63, L11750 23 / 33, L11783 18 / 24): the held main meeting, the meeting we go back to, the pre-join's preheated call, the main meeting kept while in a breakout room.
7. Data-channel events (L12029 58 / 69 transcript, L12123 24 / 29 sign language, L12152 18 / 21 real-time text, L12205 24 / 28 and L12187 17 / 18 speakers).
8. Leg and media events (L12977 47 / 60 replacement invitation, L12355 46 / 63 leg retarget, L13261 44 / 62 outcome, L12302 38 / 53 processor media descriptions, L13158 35 / 54 renegotiation, L12418 24 / 32 lobby admission, L13212 21 / 27 park pickup, L12784 15 / 22 the echo bot).

Other functions: preheat_for_prejoin (L3862, 229 / 304: the pre-join's Phone audio decision and when the preheated call is left), odsp_ka_run (L5506, 128 / 149), spawn_call_stats_logger (L5669, 98 / 135), the MediaCall impl (L2081, 96 / 137), fetch_compliance_of (L14239, 82 / 114), breakout_run_at (L3142, 73 / 233), offer_capture (L2693, 68 / 93), premium_view (L6272, 65 / 123), seed_roster (L14461, 62 / 95).

Groups 1–5 (553 lines) and preheat_for_prejoin (229) are the first PRs; each group can be its own PR and its own agent. Measured with tools in ~/.local/share/ost-remaining (the per-block counts come from the run's lcov.info and the file at its commit).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The decisions of on_call_event's call end, conversation update, incoming call, roster delta and add-participant outcome (groups 1–5) are plain functions in a desktop *_logic.rs module, applied by on_call_event, with its behaviour unchanged (CI's tests and the harness flows pass)
- [ ] #2 preheat_for_prejoin's decisions (Phone audio from the meeting's details or the fallback, when the preheated call is left) are plain functions too
- [ ] #3 Each moved decision has unit tests that assert the outcome of each branch (no test only touches lines), red-drilled where a test guards a rule
- [ ] #4 backend.rs's uncovered lines drop by at least 600 on main's Coverage run; coverage.md's figures table gets the row with its run id, and COVERAGE_FLOOR is raised to the new figure minus 0.1
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built so far (group 1, call end): on_call_event's call-end decisions moved unchanged into desktop/src/call_end_logic.rs (CallEnd::read, room_ended_to_lobby, moved_out_ended under the same first lock as before, goes_on for the second lock's checks in their order, answered_elsewhere, queue_call_taken_toast, second_call_tag, end_shown), applied by on_call_event; a pure-move commit, then 8 tests, one per decision. Overlap checked against every open PR touching backend.rs (#843, #824, #803, #792, #613, #500: none in the block). Box on 5941ff494: harness-tests 4,776 run, 0 failed (run 50933136145); clippy clean (run on snapshot 7261ad810c).
<!-- SECTION:NOTES:END -->
