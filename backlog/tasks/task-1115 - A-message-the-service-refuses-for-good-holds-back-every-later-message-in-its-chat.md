---
id: TASK-1115
title: >-
  A message the service refuses for good holds back every later message in its
  chat
status: To Do
assignee: []
created_date: '2026-12-24T17:48:00Z'
updated_date: '2026-12-24T17:51:00Z'
labels:
  - compose
  - outbox
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
OST's outbox sends a conversation's messages oldest first, and a message that fails stays at the head of that conversation's queue until it goes, is retried, or is deleted. Every later message in the chat waits behind it, a clip's or a picture's message too. That is right for temporary failures (order kept), but a message the chat service refuses for good never goes, so the chat's later messages never go either, and nothing says why they wait.

Found offline in the 0.6.5 replay: with a failed head (a 201 without a Location header, counted as a failure), the next Send replayed the old message and its own never went.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Teams desktop's behaviour is recorded: what it does with later messages in a chat after one failed (sent, held, or marked)
- [ ] #2 Temporary failures (408, 429, 5xx, no network) still keep the chat's order: later messages wait and go in order once the head goes
- [ ] #3 Tests cover both: a refused-for-good head with a later message that goes, and a temporary-failure head with a later message that waits
- [ ] #4 Which answers end a message for good is stated and tested: a 4xx other than 408 and 429 marks it failed and lets later messages in the chat go
- [ ] #5 A 2xx without a usable id (no Location) counts as sent: it isn't POSTed again, doesn't hold back later messages, and takes its id from the echo or the history (same clientmessageid); tested with a service answer that has no Location
<!-- AC:END -->
