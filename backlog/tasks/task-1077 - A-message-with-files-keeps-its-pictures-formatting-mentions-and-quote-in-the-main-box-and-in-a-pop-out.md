---
id: TASK-1077
title: >-
  A message with files keeps its pictures, formatting, mentions and quote, in
  the main box and in a pop-out
status: To Do
assignee: []
created_date: '2026-12-24T06:34:00Z'
updated_date: '2026-12-24T09:07:00Z'
labels:
  - compose
  - files
  - 0.6.5
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the send-path audit and the closing sweep (2026-12-24, at 14861816f). Confirmed in the code (coordinator, F2 and F3). F2: in the main box, the post composer and the in-call pane, plan() takes the files path whenever the box has files (ComposeSend.qml:48); the formattedHtml check has no img, so pictures with plain or no text go by sendFiles as plain text (ComposeSend.qml:150; backend_chat.rs:12802-12807), and with formatting sendFilesHtml passes media: Vec::new() (ComposeSend.qml:149; backend_chat.rs:12809-12826). Every picture and emoji is gone. F3: the pop-out and the in-call private tab send files with sendChatWindowFiles(chatId, fileLines, box.text) (ComposeSend.qml:121-123) and send_files_in(chat, chat, paths, text, None, String::new()) (backend_chat.rs:8518-8530): formatting, @mentions (nobody is notified), pictures and the quote are dropped. A plain-text files send in the main box takes the quote and throws it away (backend_chat.rs:13593 on main, let (_quote, importance) = ...take_files_compose()). See TASK-0966 #2. Reply boxes carry all of these.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A message with files from the main box, the post composer or the in-call pane goes with its pictures and emoji
- [ ] #2 A message with files from a pop-out or an in-call private tab goes with its formatting, mentions, pictures and quote, as the main box sends it
- [ ] #3 A plain-text message with files keeps the box's quote
- [ ] #4 Tests for each, red without the fix
- [ ] #5 On main, the files send and the clip message each have a test that runs the path against the mock server, with the picture upload answering after the send would have gone: exactly one message goes, with the uploaded picture. A rewrite that keeps the behaviour must not break these tests (0.6.5 checks the source text instead)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
F2 and F3 confirmed in the code (coordinator, 2026-12-24). Built so far (compose, branch local-065-send on b3663b65a, not pushed; after the coordinator's review; tests written, QML drills red, Rust drills and GitHub runs pending, 2026-12-24): fd0000404 (with the quote).
<!-- SECTION:NOTES:END -->
