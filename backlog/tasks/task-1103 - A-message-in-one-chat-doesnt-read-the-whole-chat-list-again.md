---
id: TASK-1103
title: A message in one chat doesn't read the whole chat list again
status: To Do
assignee:
  - '@compose-agent'
created_date: '2026-12-24T14:55:00Z'
labels:
  - performance
  - parity
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Signed in as a test account with 511 conversations, OST read the whole chat list (13 pages) 6 times in 100 seconds of a live check on 2026-12-24 (0.6.5 build, linuxlt), and 11 times in 4 minutes in an earlier run the same day; that is about 80 to 140 requests, and the chat service answered 429 (throttled) around them.

What triggered each read, from OST's log (INFO lines):
- "chat push chats=1 new=0" (a push for our own sent or deleted message in a chat already listed), then "chat list read conversations=511 pages=13" and "chat list reloaded": 4 of the 6;
- "chat list read again for the names a hold left" after a 429 hold: 2 of the 6.

Teams desktop updates the one conversation a push names and doesn't read the list again for it. Belongs with TASK-1099 (opening a chat asks the server once).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A push for a message in a chat already in the list updates that chat's row without reading the chat list again (checked with a test of the push handling and in a live run's log)
- [ ] #2 A read again after a 429 hold asks only for what the hold left, not all pages
- [ ] #3 Teams desktop's behaviour for the same push is read and written down (requests seen on winpc), and OST matches it
- [ ] #4 main is checked for the same reads; the fix goes where they happen
<!-- AC:END -->
