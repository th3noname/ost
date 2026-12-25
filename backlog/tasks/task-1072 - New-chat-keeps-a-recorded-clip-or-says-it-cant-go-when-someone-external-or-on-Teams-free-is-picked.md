---
id: TASK-1072
title: >-
  New chat keeps a recorded clip, or says it can't go, when someone external or
  on Teams free is picked
status: To Do
assignee: []
created_date: '2026-12-24T06:25:00Z'
updated_date: '2026-12-24T22:23:00Z'
labels:
  - compose
  - new-chat
  - 0.6.5
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the send-path audit (2026-12-24, at 14861816f). Record a clip in the New chat form, then pick someone external or on Teams free: only files are cleared (NewChat.qml:614, :216) and the clip card stays in the box, but message() sends clip: null (NewChat.qml:199). With no text nothing is sent at all (:201; Main.qml:3299) and submit() clears the clip (:211): it disappears without a word. Unsettled in the audit: a personal account starting a chat with someone on Teams free. The backend reports the new chat before it reloads the chat list (backend_chat.rs:13700-13704), and the box keeps files only if the chat isn't external or you made it (Conversation.qml:7803), so files, cloud files and the clip may be dropped silently if the chat counts as external at that moment.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A clip that can't go to the people picked is refused with a word and stays in the box; nothing is cleared that was not sent
- [ ] #2 A personal account's first message with files, cloud files or a clip to someone on Teams free either goes with them or is refused with a word, never dropped (checked once the chat's members have loaded)
- [ ] #3 Tests for both, red without the fix
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Confirmed in the code (coordinator, 2026-12-24); not yet reproduced live.

The personal account to Teams free case (#2) is a code trace only: unsettled from the code.

Plan agreed with the coordinator (2026-12-24, on 0.6.5's send paths): #1 is in 0.6.5 (2eaae90bd, NewChat.clipKept, tst_new_chat_external_clip.qml); after the merge-back its test runs on main with a red drill, then #1 is ticked. #2 from the 0.6.5 code: at the first message's adoptAndSend the made chat has no row yet (chatEntry null, chatPhotoId empty, members likely not loaded), so it isn't external and files and the clip go; the open case is a clip stored after the list reloads, where a personal account's chat with a work user turns external and keeps files only if its row says you made it. A QML test in the backend's documented order (Select, Created, Answered, Reload) comes first; a flag for a chat made here only if that test is red. Either way a message whose files or clip can't go is never emptied silently: it stays in the box with Teams' sentence and nothing goes.
<!-- SECTION:NOTES:END -->
