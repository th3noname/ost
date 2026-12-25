---
id: TASK-0954
title: >-
  Chat: a New chat first message is never sent into the open chat when opening
  the person's chat is refused
status: Done
assignee:
  - '@calls-agent'
created_date: '2026-12-22T01:08:00Z'
updated_date: '2026-12-24T07:17:00Z'
labels:
  - chat
  - bug
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the TASK-0946 sweep (2026-12-22) of window- and backend-wide values the next chat, thread or account switch consumes. Main.qml (New chat onChat) calls chatBackend.openChatWith(oid, name) and then sendFirstMessages(message), which sends into conversation.chatId. On main, ChatBackend::open_chat_with returns without opening for a person a meeting masks (TASK-0642) or with no config, so the message goes to the chat that was open (possibly the meeting chat). Directory search isn't masked, so the person may be pickable. v0.6.0 lacks the mask check (only the no-config return). Main only.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A New chat first message is sent only into that person's chat; when the open is refused the form keeps the message with an error
- [x] #2 Test with a refusing backend; red drill: the old code sends test2's message into test1's open chat
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Closing sweep 2026-12-24: on main (697c27516). Proved by desktop/tests/tst_new_chat_first_messages.qml (test_a_refused_open_gives_the_message_back_not_into_the_open_chat, test_not_signed_in_gives_the_message_back, test_a_persons_chat_opened_gets_the_message); red drill in the commit body.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A New chat first message is never sent into the open chat when opening the person's chat is refused or you aren't signed in: it is given back. On main (697c27516). Proved by tst_new_chat_first_messages.qml, with the red drill in the commit.
<!-- SECTION:FINAL_SUMMARY:END -->
