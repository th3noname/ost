---
id: TASK-0822
title: >-
  teams-cli chat-with: start (or find) the 1:1 chat with someone, so test
  fixtures are scriptable
status: In Progress
assignee: []
created_date: '2026-12-15T06:50:00Z'
updated_date: '2026-12-24T06:06:00Z'
labels:
  - cli
  - testing
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A 1:1 chat between two accounts can't be made from a script today: sending to the 1:1 id (19:<oid>_<oid>@unq.gbl.spaces) returns 404 LocationLookupFailed until the thread exists, Graph POST /chats needs Chat.Create, which Teams' client tokens don't carry (403), and teams-cli has no command for the createThread call Teams and OST make (api::ensure_one_on_one_chat). Test fixtures (the test5/test6 chat for #579's notification checks, 2026-12-15) had to be made by hand in Teams on the web.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 teams-cli chat-with <upn or 8:orgid MRI> finds the 1:1 chat with that person or creates it as Teams does (ensure_one_on_one_chat), and prints its id
- [ ] #2 Running it again for the same person prints the same id and creates nothing
- [x] #3 A person teams-cli can't resolve, or yourself, is refused with a clear message and a non-zero exit
- [x] #4 A test covers the command against the chat service mock (created, found, refused)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- teams-cli chat-with <who> (src/main.rs, api::chat::chat_with_client): a work account's mail address or sign-in name (directory::user_id_by_mail) or its 8:orgid: MRI, normalised to a lowercase 8:orgid: MRI; then ensure_one_on_one_chat (GET the thread, POST /v1/threads with a fixed, unique roster on a 404), printing the id. Yourself, an unknown person, a name that's neither an address nor an MRI, an MRI without an object id, and a mail address on Teams free are refused before any chat request (exit 1). Mock test chat_with_finds_or_makes_the_chat_and_refuses_anyone_else; AC #1 and #2 still want a live run (test5 for test6 should print the 2026-12-15 fixture's id and create nothing).

Closing sweep 2026-12-24: code on main (f25b84927) with src/api/chat_net_tests.rs::chat_with_finds_or_makes_the_chat_and_refuses_anyone_else (mock). Not proven: #1 and #2 need the live run (test5 to test6, fixture id printed, nothing created); the 12-17 one failed on an expired test5 token.
<!-- SECTION:NOTES:END -->
