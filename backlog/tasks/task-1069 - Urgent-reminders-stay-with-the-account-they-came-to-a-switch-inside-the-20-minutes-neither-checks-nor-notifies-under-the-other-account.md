---
id: TASK-1069
title: >-
  Urgent reminders stay with the account they came to: a switch inside the 20
  minutes neither checks nor notifies under the other account
status: To Do
assignee: []
created_date: '2026-12-24T06:13:00Z'
labels:
  - notifications
  - accounts
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the closing sweep of TASK-0811 (2026-12-24). schedule_urgent_repeats (desktop/src/backend_chat.rs:14797-14843 on main 3de05e601) runs for 20 minutes after an urgent message arrives. Each round it makes a new TeamsClient::new(), which is whoever is signed in now, and reads the read horizon and the message with it. Then, through maybe_notify, it notifies against the window's current chat and unread set. After an account switch inside those 20 minutes, the check reads the other account's chat (it fails, so read is None) and the reminder can be shown under the new account, naming a message that isn't theirs. Only notifications are affected; nothing is sent.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A reminder round checks and notifies only under the sign-in that received the message; after a sign-out or a switch the repeats stop
- [ ] #2 A test: an urgent message for account A, a switch to B before the next round, no read under B and no notification
- [ ] #3 The test is red without the fix
<!-- AC:END -->
