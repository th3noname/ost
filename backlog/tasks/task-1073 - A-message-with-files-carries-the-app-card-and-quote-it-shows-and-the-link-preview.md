---
id: TASK-1073
title: >-
  An app card or link preview goes with its own message: with files, with no
  text, never on a later one
status: To Do
assignee: []
created_date: '2026-12-24T06:27:00Z'
updated_date: '2026-12-24T06:48:00Z'
labels:
  - compose
  - files
  - 0.6.5
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the send-path audit (2026-12-24, at 14861816f). F1 and F10 confirmed in the code (coordinator; F10 also read by test-infra); F4 a code trace. F1: an app's card from Actions and apps with no text: finish_rich returns None when the html is empty and there is no Loop, without checking the app card (desktop/src/backend_chat.rs:1818-1822; send_rich_as :13325-13329); ComposeSend.go has already returned "", so the box clears; the pop-out sends nothing either (ComposeSend.qml:127). The card is never posted. F4: a link preview or app card shown beside local files (ComposeBox.qml:512, :538 hide them only for cloud files or a clip) goes down the files path, which takes neither (ComposeSend.qml:48; take_files_compose backend_chat.rs:1696-1709; send_chat_window_files :8518-8530); reply boxes drop them too (ComposeBox.qml:2750-2753). F10: ComposeSend.go sets next_url_preview and next_app_card before every path (ComposeSend.qml:117-118); the files paths leave them, and they are cleared only when the main window opens a chat (backend_chat.rs:7524-7526), so the main window's next rich send (a smart reply, a card button reply) takes them through take_compose (:1685-1687): from a pop-out, chat X's preview or card lands on a message in chat Y; in the same chat, on the wrong message.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 An app's card with no text is posted, in the main box, the post composer, the in-call pane and a pop-out; the box clears only once it went
- [ ] #2 An app card or link preview shown beside local files goes with the message (main box, pop-out, thread reply), or is not shown
- [ ] #3 A preview or card set for one send is taken by that send or cleared; it never goes with a later message or into another chat
- [ ] #4 Tests for each, red without the fix
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built so far (compose, branch local-065-send on b3663b65a, not pushed; after the coordinator's review; tests written, QML drills red, Rust drills and GitHub runs pending, 2026-12-24): F1 52e3aa8d4, F4 and F10 652314118.
<!-- SECTION:NOTES:END -->
