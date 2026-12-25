---
id: TASK-0908
title: >-
  Start-up: the chat list's older slices kept across starts, brought up to date
  by the sync
status: In Progress
assignee:
  - '@compose-agent'
created_date: '2026-12-19T10:01:00Z'
updated_date: '2026-12-24T20:14:00Z'
labels:
  - performance
  - 0.6.1
dependencies: []
references:
  - src/api/chat.rs
  - src/api/chat_sync.rs
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-0849's AC run (2026-12-19 09:25 UTC, OST Test 2 on testpc2, main 827168e43 with #740 and #764): OST's start made 36 chat-service and CSA requests, Teams 26334's 8 (no conversations list at all: CSA discover and updates, three conversations, one read horizon). 12 of OST's were the chat list: CSA, the aggregator and the chat service's first slice, then 9 older slices (/v1/users/{me}/conversations backward links, pageSize 50) read at every start because they are kept only in the process for ten minutes. (The unread read-back's own list and its 4 slices, pageSize 100, are TASK-0902's.) Target with the other start-up tasks (the 48: streams read on demand, and the coverage agent's TASK-0902, unread state from the CSA sync): start-up requests no higher than Teams', idle 0.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A chat changed while OST was closed (a new message, a rename, a member change, a hide, a chat made) shows as it is after the start
- [x] #2 An explicit sign-out removes the kept slices with the other kept files (TASK-0886's rules), and another account's are never used
- [x] #3 A test or coverage flow counts a warm start's chat-list requests, and covers a chat changed while OST was closed
- [x] #4 A start reads no older chat-list slice when the last run of the same account kept them: on disk (owner-only, the account named, chat-older.json), brought up to date from each first slice as in a run (TASK-0908's experiment: a changed chat is in the first slice with a new version), read again after a day
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Builds on #764 (it changes list_chats_data's OLDER and the listed-chat state): start once #764 merges.
2. Live first (a booked slot, test accounts): with OST closed, change an old chat (one only in an older slice) in each way: a new message, a rename, a member added, a member removed, a hide, and leaving it. Then read the chat service's first slice (view=mychats) and record which of them it holds. Also try the first page's _metadata.syncState (the chat service's own delta) and Teams' CSA delta (teams/users/me/updates with the kept x-ms-synctoken, chat_sync.rs) for the same changes.
3. Keep the older slices on disk with the profile (chat-older.json: the account's MRI, when read, the slices' conversations), owner-only, written when they are read. Load them at start for the same MRI only, and use the same rules as the kept chat list (TASK-0886's kept_aside: an explicit sign-out deletes; another account deletes; 15 minutes after a refused token).
4. At start: read the first slice (as now), then bring the kept slices up to date from it (refresh_older), plus the delta for anything step 2 shows the first slice leaves out. Read the older slices again only when none are kept, a delta can't be had, or the kept ones are older than a bound that step 2 sets.
5. Tests: a warm start against the mock services reads no older slice. A chat changed while closed shows changed after the start, one test per change from step 2. A coverage flow counts a warm start's list requests.
6. Measure a warm start before and after on testpc2 against Teams 26334.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Also at start (the same run): the list's first read cost three requests. CSA's /api/v1/teams/users/ME/conversations?view=mychats and the aggregator's /api/v2/users/ME/conversations?view=mychats were each followed by the next leg within 150 ms (list_chats_data falls through on an error; teams_cli::api::chat wasn't logged at debug, so the statuses aren't in the log), and the chat service's answered. Find out why the first two fail for OST Test 2, and ask only the leg that answers (or Teams' CSA delta, teams/users/me/updates, with TASK-0902).

Experiment, 2026-12-20 20:10 UTC (linuxlt, ost-test1 through its perf profile; probe examples/list_slices.rs; shapes only):
- The list: 487 chats over several slices. The first slice's _metadata holds backwardLink, forwardLink, syncState and totalCount.
- Six "OST TEST" group chats were only in older slices (slices 2 to 8). Four of them are chats ost-test1 has left, which stay in its list.
- A message from ost-test2 in an old chat (slice 8): the chat was in the first slice right after, its version moved on (1795754454885 to 1797797441922), and the syncState delta held it. The delta, taken from a snapshot 8 s before the change, returned 46 chats.
- A hide by ost-test1 of an old chat (slice 3): the same, first slice and delta, version moved on (1795790014716 to 1797797460508). There is no lastMessage in the hidden chat's row, and no properties.hidden either.
- A rename and a member change were not made: the remaining old "OST TEST" chats are ones ost-test1 left (403 AclCheckFailed). A second pass found no old one it is still in.
- Every change was put back and read back: the message deleted, the hide undone (x908/restore.log).
- So far: what changes a chat (for the reader too: a hide) gives it a new version and brings it into the first slice. Kept older slices brought up to date from the first slice (refresh_older) hold both kinds seen. The syncState delta can confirm it in one request.

- Test chat for the unproven cases, made 2026-12-20 20:14 UTC by ost-test1 in OST: "OST TEST 908" (ost-test1, ost-test2, ost-test3), 19:8141e09ca1cc4570bfe76bc75e6ae541@thread.v2. No message was posted in it, so it adds no unread state. Once it is in an older slice of ost-test1's list, it is for the rename and member-change checks, which stay unproven until then.

- Built so far (2026-12-20): AC #2, #3 and #4. AC #1 in part: a message and a hide are proven live (the experiment). A rename, a member change and a new chat are covered by the first-page rule and the test, not yet live; the OST TEST 908 chat is for that check once it is in an older slice.
- Checks: ghbuild clippy, the full harness tests (teams-cli 3919 + 1 kept-aside count, fixed: 92 of the "kept" tests pass), desktop 664.

2026-12-21 01:35-01:50 UTC live check against main (linuxlt QUIET, ost-test1 in spatest, release harness builds main e067289cf 117617d2 and main + task-0908 b25fa1ce 58af37da; 3 warm starts each, alternating): main 42 requests per start, 15 overview list reads (3 legs + 12 older slices), the list whole ("chat list read") at 5.02/6.29/6.21 s; branch 30 requests, 3 overview list reads, whole at 4.12/4.67/4.14 s; 486 chats both. Stale case: OST TEST 908 in a kept older slice; ost-test2 posted one message while OST was closed; after the branch's start the chat showed once, second row, unread, its preview the message (PASS); the message deleted after, read back gone; chat-older.json removed from spatest. AC #1: a message and a hide proven live; a rename, a member change and a chat made covered by the first-page rule and the test, not live.

- 2026-12-24 19:34-19:36 UTC (testpc1/2, OST Test 1 with OST closed; OST Test 2 changed OST TEST 908 and made a group chat with OST Test 1): after the start OST Test 1's list showed OST TEST 908 once and under its new name, and the new chat at row 1 with its name. The member change wasn't measured (the runner read chatBackend.membersRaw, which was empty, 0 of 2), and a hide and a new message weren't in the run. Everything was put back (name, OST Test 3, the new chat left by all).
<!-- SECTION:NOTES:END -->
