---
id: TASK-1087
title: >-
  Chat: OST's own start-up brings on Teams' throttle hold; shared reads go out
  once
status: To Do
assignee:
  - '@shell-agent'
created_date: '2026-12-24T09:38:00Z'
updated_date: '2026-12-25T02:56:00Z'
labels:
  - desktop
  - chat
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Start-up itself causes the chat service's 429 hold: in a run started 09:34:01 UTC on 2026-12-24 (test3 on linuxlt), OST made 68 chat calls in 90 s, among them GET /v1/users/ME/properties 10 times, 9 of them within one second (09:34:21); the 429 answered exactly the 10th properties read at 09:35:30, and the chat service held every chat call for 180 s. An earlier run was held from 09:33:06, also during start-up. A person may then wait 3 minutes after starting OST before anything can be sent.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Everyone who reads /users/ME/properties shares one read: one request in flight, the others wait for its answer, the answer kept while it is valid and read again after OST writes a property; the callers that read it at start-up are listed here with file:line
- [ ] #2 The other chat calls that went out twice or more in the first 90 s are listed here (path, count, callers), and each is made only as often as Teams makes it
- [ ] #3 Teams' own start-up calls (method and path only, from a capture of its start on a test PC) are counted and noted here, and OST makes no more chat calls than Teams in its first 90 s
- [ ] #4 A test starts OST against the mock server, counts requests by path in the first seconds and asserts at most one properties read; it fails on the code before the change
- [ ] #5 A restart on a test account shows no 429 hold
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- 2026-12-24: AC #1 is already on main as TASK-0883 (src/api/user_props.rs, 88397b125 to 582d6704c, 2026-12-18): one read in flight with the others waiting, kept 60 s, read again after a property write (client.rs:1044 calls wrote()); test user_props.rs:200 start_ups_readers_share_one_read_kept_for_a_minute.
- Readers on main, all through user_properties(): emoticons.rs:639, teams.rs:614, channels.rs:1709, messages.rs:6827 and 7574, preferences.rs:17, 99 and 192.
- TASK-0883 is in no release (not in release/0.6.4 at 14861816f): the 10 reads of the 09:34 run came from a 0.6.x build (ecd5f4e75) without it. AC #2 is measured again on main; whether 0883 goes into the release line is decided from the 0.6.x start-up logs (ordinary starts, 429 holds, what the hold refused).

- 2026-12-24 (compose's s065e run): OST Test 4 (42 chats) got a 429 1 min 53 s after the start (start 19:22:05, hold 180 s from 19:23:58) after only a few actions; app log without tokens in ~/.cache/ost-agents/compose/s065e/.
<!-- SECTION:NOTES:END -->
