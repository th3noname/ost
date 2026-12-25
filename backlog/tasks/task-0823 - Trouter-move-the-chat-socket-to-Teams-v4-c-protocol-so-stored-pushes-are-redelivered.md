---
id: TASK-0823
title: >-
  Trouter: move the chat socket to Teams' v4/c protocol, so stored pushes are
  redelivered
status: Done
assignee:
  - '@calls-agent'
created_date: '2026-12-15T08:41:00Z'
updated_date: '2026-12-21T14:09:00Z'
labels:
  - desktop
  - chat
  - calls
  - protocol
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Live, 2026-12-15 (testpc2, OST Test 2; chat list agent's capture, startcap.mjs): Teams desktop (26334, then 26304) keeps its Trouter endpoint id across restarts and connects with GET go.trouter.teams.microsoft.com/?check=…&epid=… then wss://pub-ent-…-t.trouter.teams.microsoft.com/v4/c?tc=…. On that socket Trouter redelivers what it stored while Teams was closed: a new chat's ThreadUpdate, NewMessage (AddMember, TopicUpdate) and ConversationUpdate, each with trouter-request {…, "mstore":true, "flow":"messaging", "seq":…} and X-Trouter-Delivery-Control async; ttl=900; flow=messaging, in one burst 440 ms after connect. OST's socket.io socket (/socket.io/1/), even with the same kept epid, gets trouter.message_loss instead (tags "", messaging, messagingsync, pinnedchannel, tps) and no stored frames; OST reads the lost flows again on that report (TASK-0707). Call invitations aren't stored on either socket (no replay after a missed call). Moving the chat socket to v4/c moves CURRENT_ENDPOINT, which every call callback URL is built from, so it's to be planned with the calls agent (placed, answered forked/v1, video probe, transfer/consult, live roster and meetings checked live on the new socket).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 OST's chat socket connects as Teams does (the check request, then the v4/c websocket with its tc and epid parameters) and acknowledges frames as Teams does
- [x] #2 A chat made while OST was closed arrives as Trouter's stored frames at the next start, as Teams gets them (checked live)
- [x] #3 Calls keep working on the new socket: a placed and an answered call and a meeting join checked live with the calls agent
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. v4/c connect beside the socket.io path (src/trouter/v4c.rs): the check request, the socket at the saved reconnectUrl or the go host with Teams' parameters, user.authenticate (token + saved connectparams) after 1::, trouter.connected parsed (surl, ttl, ccid, reconnectUrl, connectparams).
2. Registration and the published call endpoint at trouter.connected's surl (calls: CURRENT_ENDPOINT moves with it); the calling helpers' own socket.io sockets (call_test, recording) unchanged.
3. Saved parameters: owner-only profile file chat-trouter-connection, tied to the endpoint id, never logged; dropped on Teams' rules (expiry within 1 h, another service, 3 connect errors, 2 dup disconnects in 10 s, a redirect elsewhere).
4. The wire as Teams': replies carry MS-CV .0, trouter-request, trouter-is-broadcast back plus trouter-client; automatic acks 6:::N for messages only; the server's 2:: echoed; ping every 40 s acked within 5 s; idle 72 s; disconnect reasons and trouter.reconnect.
5. Fallback as Teams: the fourth failed check in a row and one attempt after a socket that failed while connecting go on socket.io; OST_TROUTER_SOCKETIO=1 keeps it.
6. Sign-out (desktop and teams-cli logout, both via clear_stored_sign_in) removes calling-endpoint-id, chat-endpoint-id and the saved parameters.
7. Tests: unit (URLs, normalising, expiry, frames, fallback counts, owner-only file), sessions (a v4/c session and the next one coming back with its parameters; a refused check falling back to socket.io with pushes working: the fallback's red drill), sign-out files.
8. Live check (coordinator's slot, ~60 min): baseline vs new build restarts, redelivery after a close (and after 15+ min: the loss fallback), the startup window, calls (call bar agent's part E split), OST_TROUTER_SOCKETIO=1.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-21 (calls agent) Built so far: the chat socket on v4/c as Teams' Trouter client 2026.42.01.1 opens it (read from its web client code: the check request, the socket at the saved reconnectUrl or the go host with Teams' parameters, user.authenticate with the saved connection parameters after 1::, trouter.connected's surl for registrations and call callbacks), the parameters kept owner-only per endpoint id and dropped on Teams' rules, Teams' reply headers/acks/heartbeat/ping on v4/c, Teams' fallback to socket.io (the fourth failed check; one attempt after a failed connect; OST_TROUTER_SOCKETIO=1), message_loss handling kept (Trouter stores pushes 15 min). Sign-out (desktop and teams-cli logout) now removes calling-endpoint-id, chat-endpoint-id and the saved parameters (the first account's profile kept both ids before).
- Box: GitHub Actions, CI's container: full tests (4748) and clippy -D warnings pass; trouter:: 99 pass.
- Red drill (fallback): with the fourth failed check not falling back, a_refused_check_falls_back_to_socketio_with_pushes_working fails (run 50740086060); restored, it passes.
- Not yet: AC #2 and #3 are live checks (the coordinator's ~60 min slot once the PR is green; calls split with the call bar agent: this slot its placed/answered video calls, a call in the first ~5 s, test call and recording smoke; mine a meeting join with the live roster; second slot the video probe, transfer/consult, incoming while closed, wider roster). Follow-ups: Teams' trouter.reconnect takeover, the personal calling socket on v4/c, the hourly rotation, 404 for unknown paths.

2026-12-21 live check (13:08–13:51 UTC; measured build ca1328408, sha 96b0ccf32ba45a93, before the rebase onto #838 and the last two Codex fixes). OST test3 on testpc1, peer OST test2 and Teams desktop test2 on testpc2; main baseline rt-main 0ec2a6587.
- B1 (#833's first start after ~3 h, nothing saved): loss on all 5 flows, one 2-request chat sync, as expected (Trouter keeps stored pushes 15 min).
- C (closed 2 min; test2 sent a 1:1, made a group chat and renamed it): no loss, no chat sync, 11 stored pushes 0.85 s after connect, test3 lists the renamed chat and the 1:1 (AC #2).
- D (test2 sent at +7 s and +12 s, before test3's socket connected at +22 s): 4 stored pushes 1.05 s after connect, both messages in test3's 1:1, no loss.
- B2, B3, MEET restarts: no loss, no chat sync. MEET: test3's live roster lists OST Test 2 and OST Test 3, both active (AC #3, meeting).
- A1, A2 (main) and F (OST_TROUTER_SOCKETIO=1): loss on all 5 flows and a 2-request chat sync every start.
- E1 answered and E2 placed video calls with Teams desktop: connected, video sent; E4 test call connected over the v4/c socket (call bar agent; AC #3, calls).
- Connect time from "chat list shown" to registered: socket.io 1.58–1.97 s, v4/c 1.47–1.99 s (socket open 0.77–1.28 s vs 0.62–1.00 s): not slower than main.
- Not exercised, not in this task's ACs (left to the call bar agent's tasks): E3 a call before Trouter is up (the harness runs commands once OST is ready), E5 a recording start (harness sequence). Second slot after the merge: the video probe, transfer/consult, incoming while closed, wider roster.
- Logs grepped for sr=, sig=, socket.io session paths, connectparams objects and JWTs: 0 matches; raw logs removed from the boxes.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The chat Trouter socket now connects on Teams' v4/c protocol, so what was sent while OST was closed comes at its next start as Teams gets it, from Trouter's stored pushes.

Before: every start got a trouter.message_loss on every flow, read the chats again (a 2-request chat sync), and lost pushes in the seconds before the socket connected. Now (live, 2026-12-21): a restart has no loss and no chat sync, a group chat made and renamed while OST was closed arrives as 11 stored pushes 0.85 s after connect, and messages sent during startup arrive as stored pushes. Calls (answered, placed, test call) and a meeting's live roster work on the new socket. Connect time is the same as main's.

Changes: src/trouter/v4c.rs (the check request, the v4/c socket at the saved reconnectUrl or the go host, user.authenticate with the saved parameters, trouter.connected's surl for registrations and call callbacks); the saved parameters owner-only per endpoint id, never logged, dropped on Teams' rules, guarded against a sign-out mid-connect; Teams' reply headers, acks, heartbeat and ping on v4/c; no reply to a push before trouter.connected; Teams' fallback to socket.io (OST_TROUTER_SOCKETIO=1 keeps it); message-loss handling kept for long closes; sign-out removes the account's endpoint ids and saved parameters.

Tests: v4/c unit tests, session tests (a session and the next one coming back; a refused check falling back; an early push unanswered; a sign-out mid-connect), red drills for the fallback, the early push and the sign-out guard; full suite and clippy on GitHub Actions. Follow-ups: Teams' trouter.reconnect takeover, the personal calling socket on v4/c, the hourly rotation, 404 for unknown paths, and the second calls slot.
<!-- SECTION:FINAL_SUMMARY:END -->
