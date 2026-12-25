---
id: TASK-0977
title: >-
  A thread pane clip finished while you are in another chat comes back in the
  channel post box, not its thread
status: To Do
assignee: []
created_date: '2026-12-22T09:43:00Z'
labels:
  - compose
  - clips
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the Codex review of #857 (TASK-0953, for 0.6.2). The recorder records a thread pane clip for its channel (Conversation.qml clipChat: the thread pane uses threadChannel), while the thread box message is held under its draft key "<channel>;messageid=<post>" (draftChat). When such a recording finishes after you have moved to another chat (a toast opens one over the recorder), ClipBoxes.recordingFinished hands it to FirstMessageClip.holdRecorded under the channel id, so it comes back in the channel main view post box instead of the thread pane it was recorded in. It is kept, visible and never sent by itself, so it is not a 0.6.2 fix; main, in the area of TASK-0973 (recorded clips). The upload already goes for the channel (FirstMessageClip.storedFor, #857); only the box it returns to is wrong.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A clip recorded in a thread pane that finishes while you are in another chat comes back in that thread pane box (the thread it was recorded in), not the channel post box, and is still stored for the channel
<!-- AC:END -->
