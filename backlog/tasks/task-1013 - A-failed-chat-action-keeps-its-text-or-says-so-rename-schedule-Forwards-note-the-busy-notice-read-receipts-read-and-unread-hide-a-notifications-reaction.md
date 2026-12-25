---
id: TASK-1013
title: >-
  A failed chat action keeps its text or says so: rename, schedule, Forward's
  note, the busy notice, read receipts, read and unread, hide, a notification's
  reaction
status: In Progress
assignee:
  - '@claude-coverage'
created_date: '2026-12-22T23:25:00Z'
updated_date: '2026-12-23T17:56:00Z'
labels:
  - messaging
  - bug
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The closed-gate audit (2026-12-22) found actions that, when their request fails (a throttled chat service, no network), drop what the person typed or show a change the server never got, with no word or only a generic one. TASK-1012 fixes the worst for 0.6.3; these are the rest, for main.

- Renaming a chat: the header shows the new name and the popup closes; a failure leaves the wrong name and drops the typed one.
- Scheduling a send, editing a scheduled message, Forward with a note: the failure is named, but the text is gone.
- The busy notice ("The service is busy (too many requests) …") never says which action failed.
- Read receipts: the toggle keeps the new value when saving fails.
- Marking a chat read or unread, a message unread, and hiding a chat: shown done, only logged on failure.
- Reacting from a notification: the overlay plays; a failure is only logged.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Rename, schedule, edit-scheduled and Forward keep the typed text after a failure, for the person to send again
- [x] #2 The busy notice names the action it refused
- [x] #3 Read receipts, read/unread and hide are rolled back or shown as failed when the request fails
- [x] #4 A reaction from a notification that fails is reported
- [ ] #5 Each change has a test that fails without it, with the service answering 429 and with no network
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Rename (this PR): a failed rename puts the old name back in the header and opens the rename box again with the typed name, its notice naming the rename (desktop/src/failed_actions.rs; Conversation.qml).
2. Schedule, edit-scheduled and Forward's note: the typed text comes back (away from ComposeBox lines 0.6.3 changes until the merge back).
3. The busy notice names its action at every call site that shows it.
4. Read receipts, read/unread and hide: rolled back or shown as failed.
5. A notification's reaction that fails is reported.
Each with a test against 429 and no network, red-drilled.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built so far (first PR, for main):
- Rename: a failed rename puts the old name back in the header (unless it changed since) and opens the rename box again with the typed name; its notice names the rename.
- The busy notice names the action it refused for chat mute/unmute, message requests, a scheduled message's Cancel, files sent in a chat, contacts, and channel and OneDrive file actions. A message's own actions (message_action) wait for 0.6.3's changes there to reach main.
- Read receipts go back when saving fails (unless toggled again); read/unread (chat and message) and hide/unhide show the chat as it was and say which action failed.
- A reaction from a notification that fails says so; a chat reaction's failure says whether adding or removing failed.
- Tests: desktop/src/failed_actions_tests.rs (throttled 429 and no network, each red-drilled), the identity-mask tests, tst_rename_failed.qml.
- Still to do: schedule, edit-scheduled and Forward's note keeping their text (after the compose changes land), and message_action's notice.
<!-- SECTION:NOTES:END -->
