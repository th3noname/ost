---
id: TASK-0868
title: >-
  Chat list start-up: a first sign-in reads every group chat's members at once
  and draws a chat-service 429
status: In Progress
assignee:
  - '@compose-agent'
created_date: '2026-12-17T12:19:00Z'
updated_date: '2026-12-24T21:18:00Z'
labels:
  - bug
  - performance
  - 0.6.1
dependencies: []
references:
  - src/api/chat.rs
  - https://github.com/RandyNorthrup/ost/issues/671
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in TASK-0849's measurement setup (2026-12-17 12:11 UTC, OST Test 2, a new profile on linuxlt): the first chat list read (284 conversations) was followed by 115 thread reads within a minute, the members of every group chat it lists (106: generated_titles reads untitled groups for their generated names and named groups for the go-to member line, TASK-0382), four at a time. The chat service answered 429 (a 9 s hold, then 136-144 s), so the open chat, reminders, settings and Saved failed for over two minutes: the same family as issue #671. Teams 26304 is measured at its own cold start (TASK-0849) for what it reads of named and untitled groups. Built so far: the reads go four at a time and a throttled one is asked again after a pause (generated_titles); kept names on disk spare later starts.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Named group chats' members are not read at start; they are read when the chat is opened or its details are shown (and kept, as now, for the go-to member line)
- [x] #2 Untitled group chats' members (for their generated names) are read through the chat-service gate a few at a time, the rows shown in the list first, after the names kept on disk, so a first sign-in can't send 100+ thread reads in a burst
- [x] #3 A test counts the thread reads of a cold start with N untitled and M named group chats (none for the named ones, the untitled ones paced) and fails on the code before the fix
- [ ] #4 What Teams 26304 reads at its cold start for named and untitled groups is recorded in the task, and OST's pacing is no faster
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Named group chats: no member reads at start; their members from what was kept (a read when the chat is opened notes them, saved with the next list read).
2. Untitled group chats: read four at a time in the list order with 500 ms between; a short throttle waited out and asked again once; a long one leaves the rest for a later list read (scheduled by the desktop).
3. A list test counting thread reads at a cold start (9 untitled, 5 named) and after a long throttle.
4. Record Teams 26304's start (TASK-0849 dry run and measurement).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- 2026-12-17 12:11 UTC (first sign-in, #694 build, OST Test 2): chat list 284 conversations; 115 thread reads within the minute (71 distinct; retries after 429s), a 9 s hold then 136-144 s.
- 13:42 UTC second start of the same profile (#694 build, before this fix): 32 thread reads at start: 22 named groups (members not kept from the throttled first start), 9 one-to-one chats, 1 channel; 0 untitled (kept on disk). Group chats: 63, 45 named, 18 untitled.
- Teams 26304 desktop, testpc2, restarted with its debugging port (13:40 UTC, its local store kept): no thread read at all at start (0 named, 0 untitled); its chat service requests at start: 3 one-conversation reads and 1 read-horizons read; CSA: the start-up sync's delta (v3 updates, no chats changed) and discover. Idle 60 s with a 1:1 chat open: no chat service request (OST the same).
- Teams' clean sync (an empty store) wasn't captured; whether it carries group chats' members (enableMembershipSummary) is open: if it does, OST's one clean sync per session could name untitled groups with no thread read (follow-up).
- Implemented: generated_titles(read: untitled, known: named): named from the kept members only; untitled paced (TITLE_READS_AT_ONCE 4, TITLE_READ_GAP 500 ms), a hold over 2 s leaves the rest (chat_names_left(); the desktop reads the list again later, reload_chats_soon(false)); thread_member_ids notes a group chat's members (note_title_members) so opening a named chat gives it its member line, saved with the next list read.
- Tests: the_chat_list_as_teams_lists_it: the named chat isn't read at start, gets its member line after thread_member_ids (as opening it does) and is kept on disk; block 7: a cold start with 9 untitled and 5 named: 0 named reads, untitled in list order four at a time with >= 480 ms gaps; a 30 s throttle at the fifth read: nothing read after its chunk, chat_names_left(). GitHub: clippy clean, the chat tests (274) pass.

- 2026-12-24 19:34 UTC (testpc2, OST Test 2, probe from main): CSA's groupchats list answered 200 with 314 chats (chat 67, meeting 247); members[] is in 66 of the 67 chats (sizes 1-54) and 238 of the 247 meetings (1-5), and all 19 untitled chats carry it; member keys mri, role, isMuted, isIdentityMasked, objectId in all 665, friendlyName 83, shareHistoryTime 109, tenantId 1. So the list a start reads already names untitled groups' members. Still open for #4: Teams 26304's own cold-start reads, and OST's pacing against them.

- 2026-12-24 (from the 19:34 probe): the groupchats list a start reads already names untitled groups' members, so if OST makes extra reads for those names, that's a possible saving. Not measured yet whether OST makes them.
<!-- SECTION:NOTES:END -->
