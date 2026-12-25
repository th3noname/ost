---
id: TASK-1119
title: A failed tab read on a refresh keeps the tabs shown and says so
status: To Do
assignee: []
created_date: '2026-12-24T20:35:00Z'
updated_date: '2026-12-24T20:39:00Z'
labels:
  - desktop
  - tabs
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
When a conversation's tabs are refreshed (a tab renamed, removed or added) and the read of the thread's own tabs fails (throttled, offline, a refused token), OST answers "tabs": [] with the error. The strip then loses every tab, and an open app's page closes with its tab. That was already so before #953 (tabs_load_into and channel_tabs_load on main be65f3dcb). A refresh should keep the tabs last shown for that account's conversation and show the error. A first load with nothing shown still shows the error alone.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A refresh whose thread read fails keeps the tabs last shown for that conversation, and an open app's page stays open
- [ ] #2 The error is shown, as Teams shows a failed tab read (its wording and place checked live)
- [ ] #3 A first load whose read fails still shows no tabs and the error
- [ ] #4 Tests cover a failed refresh and a failed first load in the chat and channel slots, with a red drill for each
<!-- AC:END -->
