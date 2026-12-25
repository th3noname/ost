---
id: TASK-0914
title: >-
  Conversation keep-alive and Trouter-URL-change re-registration
  (UpdateConversationLinks) as Teams does
status: In Progress
assignee:
  - '@calls-agent'
created_date: '2026-12-19T12:04:00Z'
updated_date: '2026-12-24T17:45:00Z'
labels: []
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams' calling stack (calling-pluginless, read in Teams 26304's desktop bundle for TASK-0876) re-registers a conversation's callbacks with UpdateConversationLinks: a POST to the conversation's notificationLinks link with {participants: {from: {id, displayName, endpointId, participantId, languageId}}, roster: {type: Delta, rosterUpdate: <callback>}, links: {every conversation callback}}. It sends it (1) as the conversation keep-alive, every conversationKeepAliveTimeoutSec (2700 s) less 10-20% random jitter (36-40.5 min), and (2) whenever its Trouter URL changes (updateLinksToTrouter: updateConversationLinks and updateKeepAliveUrl). OST sends neither: no notificationLinks use and no conversation keep-alive anywhere, so a call past about 45 min, or one whose Trouter URL changed (a reconnect to another Trouter), may stop getting roster, conversation and mute pushes. This affects every call, not only compliance (TASK-0876 sends one UpdateConversationLinks when a meeting's pushes are missing at its start; this task is the timer and the Trouter trigger). Re-check the request shape against Teams 26334 before shipping. It's the calls agent's call code: coordinate with them (TASK-0906, TASK-0910) before starting.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 OST sends UpdateConversationLinks for each joined conversation (placed, answered, preheated and held calls) every 2700 s less 10-20% random jitter, as Teams does, and stops when the conversation ends
- [x] #2 When OST's Trouter URL changes during a call, each joined conversation's links are re-registered at once with the new URL (and the call's keep-alive link updated), as Teams' updateLinksToTrouter does
- [x] #3 The request matches Teams' (body shape, links, headers), checked against Teams 26334's calling-pluginless chunk
- [ ] #4 Tests: the timer with jitter on a paused clock, the Trouter-URL-change trigger, and the body against a captured Teams request
- [ ] #5 Live: a meeting held past 45 min with roster or mute pushes confirmed still arriving after the 45-minute mark (another participant joining or muting)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
The coordinator's order (2026-12-23): the Trouter-URL-change part first (0.6.5 on release/0.6.4, then main), the 45-minute keep-alive later (its own task, filed 2026-12-23).
1. Each newly registered call session is published (trouter::endpoint_changes).
2. The call shown and a meeting held under a breakout room send UpdateConversationLinks with their callbacks rebuilt at the new address: once per address, one at a time, one retry 3 s after a failure (not if the address changed again). A call that lands behind the live session (joined, admitted or moved as a session registered) is moved when the call slot is let go.
3. The roster push notice clears only on a push at the new address.
4. After a move: the recorder state from the answer's roster (if any), the participant list read once (list_changes, which takes out only a tenant's own people on their own devices).
5. Main only: the single re-send when a meeting's first roster push never comes (TASK-0876's case (a), folded in from #792), and #792's v4/c forget hook for the live check.
6. Mock tests with drills; live: 2 cut meetings + 1 control, the recording already running at one cut; pass = test1's recording start and leaving seen after the cut.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Teams 26334 (calling-pluginless-51af409c0ef21766.js, testpc1's install), read 2026-12-23: onTrouterUrlChanged / onTrouterStateChanged(2) -> updateLinksToTrouter(tag): if previousTrouterUrl != currentTrouterUrl, updateConversationLinks() + updateKeepAliveUrl() (+ content sharing and broadcast callbacks). sendToUpdateConversationLinks(true) POSTs {participants:{from:{id,displayName,endpointId,participantId,languageId}}, roster:{type:Delta, rosterUpdate}, links: every conversation callback path} to links.notificationLinks withoutTrouter, each URL built at the current Trouter URL; the answer goes through processConversationServiceResponse. On failure: retryable -> scheduleConversationKeepAlive (the next keep-alive), else notificationLinks dropped. The keep-alive itself (shouldUpdateUrl false) sends {} to the same link. Same as 26304.
- OST keeps the participant (endpointId as joined) and re-sends the callbacks its join registered, rebuilt at the new address; Teams sends its full conversation path set.

Live, 2026-12-24 05:45-06:17 UTC (testpc1 OST as test4, winpc Teams web as test1; build task-0914-064 1a1726b82 plus a live-only debug line): five meetings, each exit 0. Normal (m1, m5): recording start and stop and test1 leaving seen by push. Cut (m2, m4) and cut while recording (m3): after the Trouter cut a new session in 0.0-0.38 s, connected in 2.2-2.8 s, the three registrations by about 2 s, then 'the push address changed; registering the call's callbacks there (UpdateConversationLinks)' with HTTP 200 OK. After it, test1's recording start and stop and test1 leaving came by push in every cut leg, and the recorder stayed right through the cut in m3. callRosterPushesMissing: never true in m2 and m3; in m4 true from 14 s after the reconnect until the recording-stop push cleared it (it clears only after a push). Logs and shots: calls agent's t0914live/out/r-20261224T054511Z.

Built so far (2026-12-24, PR for main; the Trouter-URL-change part):
- AC #2: a new push address has each joined conversation take the call's callbacks there (UpdateConversationLinks), once per address, with one retry; a call that lands behind the live session moves too. Shown live above (three cuts, pushes back after each).
- AC #3: the body, link and headers checked against Teams 26334's calling-pluginless chunk (notes above).
- AC #4, the part built: the Trouter-URL-change trigger and the body against Teams' request, as mock tests with red drills. The keep-alive timer with jitter is not built (the 45-minute keep-alive is its own task).
- The push watch counts a push as one at the new address when it came after the conversation took the callbacks, not after the next look (review on the 0.6.5 PR): in the live run's fourth meeting Teams' push came 177 ms after the move, before the next look, and the notice stayed on wrongly for 3 min 25 s. Tests: a push right after a move between two looks, no push after it, two moves between two looks; red drill on the first two.
- Tests can now say "no push channel" on their thread whatever another test published (the filter "push" showed two waits ending at once); tests that publish a real one go back to it first, also on one test thread.
- Open: AC #1 and the timer part of AC #4 (the keep-alive), AC #5 (a meeting past 45 minutes, live).
<!-- SECTION:NOTES:END -->
