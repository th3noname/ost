---
id: TASK-1026
title: >-
  Who reacted: a page that fails keeps who was loaded and says the list isn't
  complete
status: Done
assignee:
  - '@claude'
created_date: '2026-12-23T12:53:00Z'
updated_date: '2026-12-24T00:48:00Z'
labels:
  - messaging
  - reliability
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A busy message lists only some of who reacted; the rest are paged in from the chat service while the who-reacted list is open (TASK-0616). If a later page failed (throttled, offline, refused), reaction_users failed as a whole and the list showed only the people the message itself lists, with nothing to say it was short: it looked as if fewer people had reacted. Found while writing the messages.rs coverage tests.

Teams (26304, module 763654 `xt` and `dt`): on a failed page its hook logs "Unlimited Reactions: Error handling users fetch", keeps `hasNext`, and the pill fills its list only once `hasNext` is false, so the list stays empty while it asks for the page again; there is no error row. OST keeps whom it has and says the list is not complete instead.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A later page that fails (throttled or offline) keeps the people the earlier pages named, and the list is marked not complete; a first page that fails still fails
- [x] #2 The who-reacted list shows a line saying it couldn't load everyone, under the people it has, only for its own message, key and count
- [x] #3 Opening the list again asks for it again; a whole list drops the line and isn't asked for again
- [x] #4 The new signal is classified for identity masking (ids only)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Teams (26304, 763654 `xt`/`dt`): a failed page is logged, `hasNext` kept, the list stays empty while it asks again; no error row (read 2026-12-23).
- 01c560b73: Reactors { people, complete }; reaction_users_incomplete signal (NO_PEOPLE_SIGNALS); WhoReacted note line, reopen asks again.
- Runs: react tests 23/23 (51337744663), identity_mask 101/101 (51347425582), reactor drill red 3/3 at targets (51342478097); tst_who_reacted_incomplete 6/6 locally, drills red (4/4 and 1/1). qml-tests kind not on main's agent-build.yml yet.
<!-- SECTION:NOTES:END -->
