---
id: TASK-1003
title: A compose box holding only a picture keeps it in its draft
status: To Do
assignee: []
created_date: '2026-12-22T16:43:00Z'
updated_date: '2026-12-24T06:04:00Z'
labels:
  - compose
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A chat's draft keeps the box's pictures only when the box also holds text (draftState saves media only with text). A box holding a pasted picture and nothing else comes back empty after a restart or a switch away, and the picture is lost.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A box holding only pictures (pasted or attached as media) keeps them in its chat's draft, and they come back after switching chats and after a restart
- [ ] #2 The Drafts list shows such a draft as Teams does
- [ ] #3 Tests: a picture-only box survives a chat switch and a restart
<!-- AC:END -->
