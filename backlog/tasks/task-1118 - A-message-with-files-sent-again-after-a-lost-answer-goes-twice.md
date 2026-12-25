---
id: TASK-1118
title: A message with files sent again after a lost answer goes twice
status: To Do
assignee: []
created_date: '2026-12-24T19:30:00Z'
labels:
  - compose
  - files
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A message with files goes outside the outbox: once its files are uploaded, OST posts it with a new clientmessageid on every Send. If that post went out but its answer was lost (a timeout, a dropped connection), the message comes back into its box, and the next Send of the same message posts it again with a new id: the chat gets it twice.

Today OST warns but doesn't prevent: with maybe_sent it reloads the chat and the status text says the message may have gone. A refusal inside OST (the chat gate holding calls after a 429) sends nothing and is not this case.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Teams desktop's behaviour is recorded: what it does when a message with files is sent again after a lost answer (same id, a check, or a second message)
- [ ] #2 A message with files given back after a post whose answer was lost keeps its clientmessageid with it in the box
- [ ] #3 The next Send of that unchanged message uses the same clientmessageid and first looks for a delivered copy (as the outbox's replay does); found, it is taken as sent and not posted again
- [ ] #4 A changed text or changed files make it a new message with a new clientmessageid
- [ ] #5 Tests: an answer lost after the post (a delivered copy found: no second post), a refusal before the post (sent normally on the next Send), and a changed message (a new id)
<!-- AC:END -->
