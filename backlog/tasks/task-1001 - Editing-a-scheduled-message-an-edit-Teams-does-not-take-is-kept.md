---
id: TASK-1001
title: 'Editing a scheduled message: an edit Teams does not take is kept'
status: To Do
assignee: []
created_date: '2026-12-22T16:42:00Z'
updated_date: '2026-12-24T06:09:00Z'
labels:
  - compose
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Saving the edit of a scheduled message sends it to Teams' drafts. When that request fails (offline, throttled, refused), OST shows "Failed to edit scheduled message" and the edit box has already closed: the edited text is gone, though the message stays scheduled as it was.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 An edit of a scheduled message that Teams does not take comes back in its edit box (in a chat, the threads pane, a thread window and a channel post), with its text, pictures, quote and time as edited
- [ ] #2 The scheduled message stays as it was until an edit is taken
- [ ] #3 A test fails the request (offline and 429) and finds the edit back in its box
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Closing sweep 2026-12-24: not on main or release/0.6.4: a refused edit only sets "Failed to edit scheduled message" (backend_chat.rs:8472-8474); the edit is lost. No test.
<!-- SECTION:NOTES:END -->
