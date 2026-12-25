---
id: TASK-0979
title: >-
  A quote in a box with no text is kept with its chat when you leave it, as
  Teams keeps it
status: To Do
assignee: []
created_date: '2026-12-22T10:49:00Z'
updated_date: '2026-12-24T06:10:00Z'
labels:
  - compose
  - drafts
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found while fixing TASK-0978 for 0.6.2: leaving a chat keeps the box quote, Urgent and schedule in its draft (ComposeSend.keepOptions), but only when the chat has a draft, which the box saves only with text or pictures. A quote with no text yet is dropped when you leave (no longer carried into the next chat, as 0.6.0 and 0.6.1 did). Teams keeps it: its draft (saveMessageDraft, DraftMessageInput) holds the quote inside the content, so a quote alone is a draft.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A quote set in a chat box with no text comes back in that chat box after switching chats and after a restart, and never shows in another chat box
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Closing sweep 2026-12-24: not on main or release/0.6.4: keep_draft_options returns false with no draft (backend_chat.rs:11087-11097), so a quote alone is dropped.
<!-- SECTION:NOTES:END -->
