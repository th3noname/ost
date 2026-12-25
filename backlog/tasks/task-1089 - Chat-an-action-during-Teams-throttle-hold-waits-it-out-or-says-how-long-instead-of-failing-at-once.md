---
id: TASK-1089
title: >-
  Chat: an action during Teams' throttle hold waits it out or says how long,
  instead of failing at once
status: To Do
assignee:
  - '@shell-agent'
created_date: '2026-12-24T09:45:00Z'
labels:
  - desktop
  - chat
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
When the chat service answers 429, OST's chat_gate holds every chat call for the time it asked (180 s on 2026-12-24). During that hold a person's own action (delete, edit, reaction, undo delete, mark unread, ...) fails at once with its failure line (Delete failed), although nothing was wrong with it; no request leaves the machine. (The start-up burst that caused the hold on 2026-12-24 is TASK-1087.)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 What Teams does with a person's action during a 429 hold (queue it, retry it silently, or say something) is checked in Teams' code, noted here, and OST does the same
- [ ] #2 During a hold, a delete, edit, reaction, undo delete and mark unread leave the item as it was; a short remaining wait is waited out, a longer one shows a line that names the wait (for example Teams asks to wait 2 more minutes) instead of the failure line
- [ ] #3 One test per action against the mock server's 429 with Retry-After, each with a red drill
<!-- AC:END -->
