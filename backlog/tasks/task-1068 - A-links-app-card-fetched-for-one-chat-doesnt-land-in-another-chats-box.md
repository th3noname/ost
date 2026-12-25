---
id: TASK-1068
title: A link's app card fetched for one chat doesn't land in another chat's box
status: To Do
assignee: []
created_date: '2026-12-24T06:08:00Z'
labels:
  - chat
  - bug
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found writing TASK-0956's app-card fix for 0.6.5 (2026-12-24). An app's link card (composeExtension queryLink unfurling, ComposeBox onAppLinkCardFetched) is asked with the box's chat, but its answer carries only the URL. When you switch from chat A to chat B whose text has the same first link X while A's card for X is still being fetched, A's answer lands in B's box once B's linkWatch has set previewUrl to X, and goes with B's Send. It is that link's own card (asked in A's context), so low. Fix: the chat in the answer (appLinkCardFetched(url, chat, json)), and the box takes an answer only for its own chat.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A link card asked in one chat is never taken by another chat's box, the same link or not
- [ ] #2 Test: a switch while the card is fetched, the answer for the old chat dropped
<!-- AC:END -->
