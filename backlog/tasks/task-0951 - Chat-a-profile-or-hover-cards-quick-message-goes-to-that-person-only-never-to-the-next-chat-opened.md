---
id: TASK-0951
title: >-
  Chat: a profile or hover card's quick message goes to that person only, never
  to the next chat opened
status: Done
assignee:
  - '@calls-agent'
created_date: '2026-12-22T00:52:00Z'
updated_date: '2026-12-24T07:17:00Z'
labels:
  - chat
  - bug
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found while confirming TASK-0946 on v0.6.0 (2026-12-22): a profile or hover card's Send a quick message, when that person's chat wasn't the open one, kept the text in a window-wide value (Main.qml pendingQuickMessage), opened their chat and sent the text with sendMessage into whichever chat opened next. A refused open (a person a meeting masks, no sign-in) or a slow one sent it to someone else, and a message can't be unsent. In every release from 0.1.0 to 0.6.0. ChatBackend::send_quick_message already sends to a person (their 1:1 chat, made if needed) whatever chat is open.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A card's quick message is sent to that person's 1:1 chat only, whatever chat is open or opens next, also when their chat can't be opened
- [x] #2 A quick message that doesn't send goes back into that person's card with an error, never dropped silently and never sent elsewhere
- [x] #3 Tests with a refusing and a switching chat backend, and a red drill: the old behaviour sends test2's message into test1's chat
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- QuickMessageSender.qml: sends with ChatBackend::send_quick_message(mri) (their 1:1 chat, made if needed) whatever chat is open; still opens their chat to show it (work accounts); a failed send (callActionDone("quick", false)) gives the text back to their profile card (ProfileCard.giveBackQuick, the card shown for them if closed) with Teams' "Message didn't send. Check your connection or try again later." Main.qml's pendingQuickMessage and its consumer are gone; the Calls app's quick message already sent by thread or person.
- Tests: desktop/tests/tst_quick_message_sender.qml (7): sent to that person with their chat shown; a refused open never sends elsewhere; switching chats after sends nothing more; a failed send gives the text back; a sent one gives nothing back; a personal contact is sent by person without an open; no person or text, nothing.
- Red drill: the old behaviour fails 5 of 7: test2's message ("for test2 only") was sent into test1's chat after a refused open.

- Codex on #848 (0.6.1): callActionDone("quick", ok) named no send, so a second quick message in flight took the first's answer (a failure gave back the wrong text) and the Calls app's and a card's took each other's. ChatBackend::send_quick_message now also answers quick_message_done(target, text, ok); QuickMessageSender keeps every send in flight and takes only its own; the Calls app's quick message too. Tests 9 (overlap, another sender); red drill: the old one slot fails both.

- Codex on #848 (2026-12-22): a quick message to yourself opened a 1:1 with yourself: it now goes to (and stays in) your notes chat. A second failed message to one person, or one while the card held text, was lost: every unsent one is kept (QuickMessageSender.unsent) until Retry or Delete in its person's profile card ("Failed to send."). Tests 13; red drills: the previous sender opens 19:me_me and loses the second failure.

Closing sweep 2026-12-24: on main (e5a0ccb79, 693cb9743, 62a30a71a, 4e64a1cf0). Proved by desktop/tests/tst_quick_message_sender.qml (test_sent_to_that_person_and_their_chat_shown, test_a_refused_open_never_sends_elsewhere, test_switching_chats_after_sends_nothing_more, test_a_failed_send_gives_the_text_back, test_overlapping_sends_each_take_their_own_answer); red drill recorded above.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A quick message from a profile or hover card goes only to that person (or to your notes chat for yourself), never to the next chat opened. Every unsent one is kept until Retry or Delete in the person's card. On main (e5a0ccb79 and follow-ups). Proved by tst_quick_message_sender.qml, with red drills recorded.
<!-- SECTION:FINAL_SUMMARY:END -->
