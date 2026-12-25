---
id: TASK-0876
title: >-
  Calls: a call that gets no roster pushes (first join to a new meeting, slow
  preheat) shows no recording notice; detect and recover
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-17T17:18:00Z'
updated_date: '2026-12-24T17:45:00Z'
labels:
  - calling
  - compliance
  - meetings
dependencies: []
references:
  - desktop/src/backend.rs
  - src/calling/outgoing.rs
  - https://github.com/RandyNorthrup/ost/pull/425
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A call can get no pushed rosterUpdate at all: measured live 2026-12-17 16:53 UTC (TASK-0642's AC #6 run A1, ost-test4 with test-infra's recorder VM): the first join to a freshly created meeting, whose preheat took 9.4 s (conversation POST 16:53:46.9, answer 16:53:54.7, against about 4.7 s in the runs after it). For that whole call OST got only the join answer's empty roster and its own getAllParticipants fill: no participantCounts, no recorder entry, no departures, though the compliance recorder was invited at 16:53:49.5 and recording at 16:53:54.488 (the bot's own timeline, testinfra/recorder/timeline-1217-1650.txt). Trouter was connected 4.4 s before the preheat, as in the runs that got their pushes.

Impact: everything that comes only as a roster push goes missing for that call. Above all the compliance-recording notice and indicator (Teams' "Recording has started. Your org policy requires that this meeting be recorded."): a missed recording notice is a compliance problem. Also others joining or leaving, roles, mutes. The notice is only as good as the roster pushes reaching OST; the PR must say so plainly.

Fix direction to evaluate (the coordinator's): if no pushed rosterUpdate arrives within N seconds of the join (N from the healthy runs: their first pushes came within about 0.5 s of the join answer), read the roster once through the scope that works (getAllParticipants with scope "call"), and re-subscribe or re-preheat the call's push delivery; then show what it finds, the recorder included. Known so far: getAllParticipants "call" lists participants without endpoint metadata (so it can't carry a recorder's recording state by itself); the conversation's "subscribe" link answered 405 to a POST with {}, {from} and {from, subscriptionTypes} (2026-12-17 probe), so how Teams subscribes is still to find; every other getAllParticipants scope and searchParticipants answered 400.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A call whose roster pushes don't arrive within N seconds of the join is detected and logged (the call, the wait, what was missing)
- [ ] #2 On detection OST recovers the roster (participants and their states) and the push delivery for that call, without a rejoin the user sees
- [ ] #3 A compliance recorder in such a call shows Teams' recording notice and indicator once recovered
- [ ] #4 Tested with a forced slow preheat in the test harness
- [ ] #5 Live: the first join to a freshly created meeting repeated several times with the recorder (ost-test4, test-infra's recorder VM); how often pushes go missing and how often recovery shows the notice, recorded here
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built so far (2026-12-19, partial PR):
- Detection (AC #1): a joined meeting's pushed rosterUpdates are counted per call tag at the top of on_call_event, before any routing, so the preheat's count too. If none has come 3 s after the join (healthy joins had theirs within about 0.5 s of the join answer), OST logs it with the call, the wait and what can't be had without pushes (joins and leaves, roles, mutes, streams, a compliance recorder's state).
- Push recovery, as Teams does (part of AC #2): Teams' calling stack (calling-pluginless in Teams 26304) registers a conversation's callbacks again with UpdateConversationLinks. That is a POST to the conversation's notificationLinks link with our participant, the roster's callback and the conversation's links, exactly as the join registered them. OST keeps what its join registered and that link, and sends the request once on detection. Teams has no explicit missing-push detection: it sends this request as its 2700 s conversation keep-alive (less 10-20% jitter) and when its Trouter URL changes. OST did neither; that's its own task (the conversation keep-alive, filed 2026-12-19).
- Participants while pushes are missing (part of AC #2): the participant list (getAllParticipants "call") is read again at once and every 10 s, only while pushes stay missing and it's still the call. Its changes are applied: who joined, who left (only from a list that names you, the whole call) and whose role changed (the list's meetingRoles, now read). roster::list_changes. Mutes, streams and a recorder's state can't be had that way.
- Tests: roster list_changes, the list's meetingRoles, Teams' request body (net test), and the watch on a paused clock (pushes in time, late, the call gone; one re-registration; reads only while missing). This is a forced no-push test, not a harness run with a slow preheat (AC #4).
- Open: AC #2/#3, whether the re-registration brings the pushes and the recorder's notice back; AC #4's harness run; AC #5's live repeats with the recorder VM. All need a recorder slot. Re-checked against Teams 26334.1703.5459.7547's calling-pluginless chunk (testpc1's install, 2026-12-19): sendToUpdateConversationLinks builds the same body ({participants: {from: {id, displayName, endpointId, participantId, languageId}}, roster: {type: Delta, rosterUpdate}, links: every conversation callback}), POSTs it to links.notificationLinks without Trouter, and reads the answer as a conversation response (OST ignores that answer). The keep-alive is still conversationKeepAliveTimeoutSec 2700 less 10-20%, and updateLinksToTrouter is unchanged. The compliance notice is only as good as the roster pushes reaching OST.

2026-12-22 (calls agent), cause and how Teams notices, before the live check:
- How Teams notices: it doesn't, as such. In Teams 26334's calling-pluginless (the web calling stack) nothing waits for a first rosterUpdate and nothing polls the roster: the roster manager only orders updates by sequenceNumber (isRosterStale drops older ones) and takes the local participant from the subscribe answer. getAllParticipants is called only by the participant list UI (chunk 648378, scope "call" or "lobby"). What brings pushes back is the re-registration, UpdateConversationLinks, on the 2700 s keep-alive and on a Trouter URL change (its own task, filed 2026-12-23). Teams desktop's own calls run in its native stack (calling-electron, slimcore), which can't be read this way.
- Cause of run A1: not established; no log of that run is kept here. Ruled out: OST refusing the pushes, since every Trouter delivery is answered 200 by websocket.rs before any routing, call known or not. Candidates a live check can tell apart: (1) the service never sent them (the first conversation of a new meeting, the 9.4 s preheat); (2) the callbacks went to a Trouter URL that was no longer the socket's (a reconnect around the preheat: the Trouter URL change, which OST doesn't handle yet); (3) the socket.io push loss TASK-0823 found at a start (A1 ran on socket.io; since 2026-12-21 OST uses v4/c, whose stored pushes are redelivered). Seeing which needs OST_TROUTER_DUMP_DIR on (every frame on disk), the published surl next to the callbacks' URL, and a second participant in the same meeting to tell whether pushes went out at all.
- Rebased onto main (2026-12-22, 377 commits; one conflict, tests added on both sides of outgoing_net_tests.rs) and re-run on GitHub (clippy, CI tests).

Live 2026-12-22 21:31-22:04 UTC (testpc1 WSL OST test4, release test-harness builds: #792 48a16c38f "b792" and 0.6.2 + notice 855970d60 "bbn"; 10 Meet now meetings made by OST, alternated; two cut legs; results in ~/.cache/ost-agents/calls/t0876live/out/r-20261222T213130Z):
- The Teams web side never joined: the runner put td613.mjs's --port before its command, so every web step went to the default port (fixed in the kit since). Graph refused the meetings (403 Insufficient permissions for onlineMeetings with OST's client id), so OST's Meet now links stood in. So OST was alone in every meeting: no recording was started, and the recording parts and case (b)'s "do pushes still come after a reconnect" are NOT answered by this run.
- First roster push after "joined roster", OST alone: bbn 68, 2, 7, 110, 7 ms; b792 10, 25, 26, 19, 61 ms (3 pushes each, the participantCounts one first). No join, on either build, went without a push; the notice never showed on a normal join.
- Cut, bbn (m3): the socket.io reconnect took a new push address; the call's callbacks named the old one; the notice came at +58 s (11 s after the cut, AddressGone) and went with the hang-up at +119 s.
- Cut, b792 (m4): v4/c reconnected with its saved session (saved=true) and kept the same push address; no watch line. On main a socket drop doesn't move the push address; re-registration on a Trouter URL change is needed only when the address really changes.

Live 2026-12-22 22:09-22:21 UTC (booking extended to 22:36; plan cut to: bbn normal, bbn cut, b792 cut; results in ~/.cache/ost-agents/calls/t0876live/out/r-20261222T220940Z):
- graph-as (OST's client id) as test1: chats 403 Forbidden, files 200. Recordings can be listed (Recordings folder: 46 items, newest 2026-12-10, none from today) but not matched to a meeting by id through its chat: they are to be listed and kept, removed another way.
- m1 (bbn, normal, Meet now by test4): test1 joined from Teams web (6 roster pushes reached OST at its join); the notice stayed off throughout. The recording did not start: Teams web now opens a "Choose what to record" (Video and audio) dialog the driver didn't confirm. test1's hang-up didn't go through either (that dialog covered the bar), so no leave push is expected.
- m2 (bbn, cut): the web join hung on a "Leave site?" prompt from m1's still-open meeting page; stopped cleanly at 22:21 (cleanup ran, nothing left on testpc1, devices muted). Neither question (bar shows Teams' recording; case (b)) is answered yet.
- Kit fixed for the next run: the driver confirms the new recording dialog, accepts leave-page prompts, clears dialogs before hanging up; every driver call is time-limited (100 s).

Live 2026-12-22 23:15-23:43 UTC (testpc1 WSL OST test4; Teams web test1 in winpc Chrome :9563; Meet now by OST; results in ~/.cache/ost-agents/calls/t0876live/out/r-20261222T231510Z). Teams' own recording started and stopped from the web in every meeting:
- m1 bbn normal: pushes for the join, recording start/stop and the leave; OST's bar showed the recording; the notice stayed off.
- m2 bbn "cut": nothing was cut (the pushes' Trouter host resolved to another address than OST's socket), so a second normal join: same as m1.
- m3 b792 cut (all of OST's :443 connections reset): v4/c resumed its saved session at the same push address; 12 pushes after the cut; recording and leave shown.
- m4 bbn cut: the reconnect took a new push address; 0 pushes after the cut; OST's bar never showed the recording and still listed test1 after it left; the notice came 10.5 s after the cut and stayed until hang-up. Case (b) holds (one run).
- m5 bbn normal: as m1. m6 b792 cut: as m3 (same address, pushes kept coming).
- Cleanup: 6 Meet now meetings (no Graph id) kept; graph-as can't read test1's chats (403), files yes: its Recordings folder still had 46 items at 23:43 (the run's recordings not landed yet or kept elsewhere): to be listed and removed another way.

2026-12-24: case (b) (a reconnect at a new push address) is handled by the re-registration on a Trouter URL change (its own task), shown live there (three cuts, pushes and the recording's start and stop back after each). AC #2-#5 stay open: case (a) (no first push) with the recorder, the harness run with a slow preheat, and the live repeats.
<!-- SECTION:NOTES:END -->
