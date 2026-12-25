---
id: TASK-0997
title: A schedule, flag or quote set in the open chat is kept when you quit
status: To Do
assignee: []
created_date: '2026-12-22T15:37:00Z'
updated_date: '2026-12-24T06:10:00Z'
labels:
  - compose
  - 0.6.3
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The open chat's draft saves (the 1 s timer) start only on text changes and update options only in a draft that already carries them; a first quote, Urgent/Important or schedule set in the open chat reaches the draft only at the chat switch. Quit with the chat still open and restart: the schedule is gone and Send sends the message at once. A flag cleared in the open box and a quit within about 1 s brings the flag back. Fix: saveDraft also keeps the box's options when it has any, and the save timer starts on option changes (Conversation.qml).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Schedule set in the open chat, quit without switching, restart: the schedule is still there (test)
- [x] #2 The same for Urgent/Important and a quote, and for quitting within the first second after setting it (test)
- [x] #3 A flag cleared in the open chat stays cleared after a quit within the first second (test)
- [ ] #4 Each test is red without the fix
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Closing sweep 2026-12-24: #1-#3 on main (c605b2f01): HarnessMode_quit_options_test.qml (set, set-later, cleared phases). Not proven: #4, the cleared phase passed with the change reverted (PR #880's table), so #3's test was never red.
<!-- SECTION:NOTES:END -->
