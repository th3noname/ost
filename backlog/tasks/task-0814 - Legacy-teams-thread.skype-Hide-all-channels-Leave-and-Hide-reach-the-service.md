---
id: TASK-0814
title: >-
  Legacy teams (@thread.skype): Hide all channels, Leave and Hide reach the
  service
status: Done
assignee:
  - '@claude'
created_date: '2026-12-15T04:14:00Z'
updated_date: '2026-12-24T03:09:00Z'
labels:
  - desktop
  - chat
  - bug
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GitHub #614 (pbjorklund): for a legacy team whose thread id ends in @thread.skype, Hide all channels and Leave in TeamMenu.qml, and the Hide on its General channel, did nothing and said nothing: channel_action (backend_chat.rs) returned early unless the thread ended in @thread.tacv2. Group chats can also end in @thread.skype, so the team list has to tell a legacy team's thread from a chat's.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Hide all channels, Leave team and a channel's Hide / Show reach the service for a legacy team (@thread.skype) that the team list names
- [x] #2 A group chat with the same suffix doesn't qualify
- [x] #3 A refusal from the service shows an error instead of nothing
- [x] #4 A mock-service test covers the issue's synthetic id 19:0123456789abcdef0123456789abcdef@thread.skype, and a unit test the chat with the same suffix
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- channel_action_reaches (backend_chat.rs) replaces the suffix-only check: @thread.tacv2, or @thread.skype when teams_json names it as a team's thread or channel. Unit tests (backend_chat_reach_tests.rs) and a mock-service test (channels_net_tests.rs) use the issue's synthetic id.
- A refused Hide all channels or Hide / Show shows Teams' generic error in the chat list. Leave already had its own handling.
- #613 checks link shapes (32 hex), which can't tell a team from a group chat, so there's no shared helper.
- Not live: no test account has a legacy team.

- 2026-12-24 (test-infra, closing check on main c086318e5): channel_action_reaches and both tests with the synthetic id are on main.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Hide all channels, Leave team and a channel's Hide / Show reach the service for a legacy team (@thread.skype) (issue #614).

- channel_action_reaches (backend_chat.rs): @thread.tacv2, or @thread.skype when the team list names it as a team's thread or channel, so a group chat with the same suffix doesn't qualify.
- A refusal shows Teams' generic error instead of nothing.
- Tests: backend_chat_reach_tests.rs (the chat with the same suffix) and channels_net_tests.rs (the issue's synthetic id on the mock service). Not live: no test account has a legacy team.
<!-- SECTION:FINAL_SUMMARY:END -->
