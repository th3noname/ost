---
id: TASK-1071
title: >-
  A new chat's first message into an existing 1:1 goes without that chat's kept
  quote and schedule, and its draft is kept
status: To Do
assignee: []
created_date: '2026-12-24T06:23:00Z'
updated_date: '2026-12-24T15:48:00Z'
labels:
  - compose
  - new-chat
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the send-path audit (2026-12-24, at 14861816f). When the New chat form's first message goes into a 1:1 that already exists, opening that chat loads its kept draft's quote and schedule into the main box (Conversation.qml:1310-1318, :1667-1679). adoptAndSend replaces only the text, pictures, importance, files and clip (:1112-1116), so the message goes with the old draft's quote and is scheduled for the old draft's time (ComposeSend.qml:39, :135-138). The form offers neither. The draft's own text is overwritten.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The first message from the New chat form goes with only what the form set: no quote and no schedule from the chat's kept draft
- [ ] #2 The chat's kept draft (text, quote, schedule, files) is still there after the form's message has gone
- [ ] #3 Tests: an existing 1:1 with a draft holding a quote and a schedule; the form's message goes at once without the quote, and the draft is unchanged. Red without the fix
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Confirmed in the code (coordinator, 2026-12-24); not yet reproduced live.

- 2026-12-24: the fix (9d2561163, 9ef847728, db3b72434) was taken out of 0.6.5 (revert 7594aa45f on the release collection): 0.6.4's behaviour stays for that version. Codex on #939 found two ways it lost work, both from the guard that keeps the chat's own draft while the first message waits for its clip:
  - Leaving the chat records the chat's own draft JSON as the held message's draft (FirstMessageClip.leaving); when the clip is up, sendHeld sees it unchanged and calls setDraft(chat, ""), deleting an unrelated draft.
  - The guard stops the timer's and the quit's saves while the clip renders or uploads; a quit then loses the message's text and pictures (0.6.4 kept them as the chat's draft).
- Design for the redo (on main, as new commits after 0.6.5's merge-back; the merge-back carries the revert): while a first message waits for its clip, the chat's KEPT draft is the message followed by the own draft (as returnToBox orders them), saved at once in adoptAndSend. Went or refused: putOwnBack saves the own draft alone again. Left the chat: the held message carries a flag "own draft set aside" with that draft; sendHeld puts the own draft back instead of setDraft(chat, ""), and clears as before only when there was none.
- Tests: own draft yes/no x stays/leaves/quits/refused, the kept draft read after every step; red drills for each.
<!-- SECTION:NOTES:END -->
