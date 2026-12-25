---
id: TASK-0917
title: >-
  Opening a chat from what OST kept, as Teams' own store: the newest page and
  the thread kept across opens and starts
status: To Do
assignee: []
created_date: '2026-12-19T15:42:00Z'
updated_date: '2026-12-24T12:52:00Z'
labels:
  - performance
  - 0.6.1
dependencies: []
references:
  - desktop/src/backend_chat.rs
  - src/api/messages.rs
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-0849's re-run (2026-12-19 13:20 UTC): for ten opens Teams 26334 read 1 message page and no thread, rcmetadata or conversation (its local store, brought up to date by pushes and its sync); OST read every chat's page, thread, rcmetadata and conversation on each open. Keep the open chat's newest page, its thread properties and its rcmetadata with the profile (owner-only, by account, with the kept chat list's rules), show them at once, and read only what changed (the chat list's version for the chat, a push, or a gap). With the kept older list slices (it builds on that task's store and its rules). Target: opening chats sends no more requests than Teams.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 An open of a chat whose kept copy is current reads no page, thread, rcmetadata or conversation; it reads the read horizons and writes your read as Teams does
- [ ] #2 A chat changed while it wasn't open (a message, an edit, a delete, a reaction, a rename, a member change), in this run or while OST was closed, shows changed on its next open
- [ ] #3 The kept copies follow the kept chat list's rules: owner-only, the account named, removed on an explicit sign-out or another account's sign-in, set aside after a refused token
- [ ] #4 A test or coverage flow counts the opens' requests, and a re-measure of the ten opens on testpc2 is no higher than Teams
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Live run 2026-12-24 12:10-12:24 UTC on testpc2 (#824 at 65298a68d, debug build):
- #2 staleness in OST TEST 908: all six legs shown as expected (message, reaction, member added and removed, renamed and back); each first open after a start read the delta, each open after a push read the page.
- #4 five chats: OST 33 requests for five cold opens (all from the kept copy by delta), 22 for five warm opens (all kept); Teams desktop opened only two of the five (one read-horizons request an open): three of test1's chats have no row by that name in test2's Teams list. Not yet a complete comparison; next run picks chats both sides list by the same title.
<!-- SECTION:NOTES:END -->
