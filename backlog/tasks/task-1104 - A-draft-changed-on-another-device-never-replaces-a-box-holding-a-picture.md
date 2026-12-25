---
id: TASK-1104
title: A draft changed on another device never replaces a box holding a picture
status: To Do
assignee:
  - '@compose-agent'
created_date: '2026-12-24T14:57:00Z'
labels:
  - compose
  - drafts
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Where drafts roam (messaging.enableRoamMessageDraft), apply_roamed (desktop/src/backend_chat.rs) adopts the service's copy of this account's draft when the local one is untouched since its last sync and the HTML differs: taken_draft takes text, edit_html and edit_media from the service's copy, and Conversation.onDraftArrived loads it into the box when the box is unchanged since its last save. A pasted picture not uploaded yet, a clip, files, an app card or a Loop component can't roam, so taking the copy over drops them; 0.6.4 drops the quote and the schedule there too. Our own draft coming back from our own write also counts as "changed on another device" when the service's HTML differs from ours (normalising) and its time is later than our sync, which compares the service's clock with this device's.

Found while looking at a picture lost in 0.6.5's live check (2026-12-24); that loss had another cause, and this one wasn't seen live (roaming looked off for the test tenant). For main.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Our own write coming back is recognised (by the service's id/version for our write, or the first copy read after it as the baseline), never as a change on another device; no comparison of this device's clock with the service's
- [ ] #2 A real change on another device to a draft holding what can't roam (pasted or drawn pictures not uploaded, a clip, files, an app card, a Loop component) shows as a conflict with its banner instead of replacing the box
- [ ] #3 A real change on another device to a text-only draft is still taken over as now
- [ ] #4 A draft cleared on another device removes a local draft with pictures only when it really was sent or cleared there, never after our own delete-and-write-again
- [ ] #5 Rust tests of apply_roamed for each case and a QML test of onDraftArrived, each with a red drill
<!-- AC:END -->
