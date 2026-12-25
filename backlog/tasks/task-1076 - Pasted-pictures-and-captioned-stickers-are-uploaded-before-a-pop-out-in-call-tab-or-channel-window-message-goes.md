---
id: TASK-1076
title: >-
  Pasted pictures and captioned stickers are uploaded before a pop-out, in-call
  tab or channel window message goes
status: To Do
assignee: []
created_date: '2026-12-24T06:32:00Z'
updated_date: '2026-12-24T06:49:00Z'
labels:
  - compose
  - pictures
  - 0.6.5
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the send-path audit (2026-12-24, at 14861816f; a code trace, not yet reproduced). The pop-out chat window and the in-call private and Lobby tabs send through send_chat_window_message, which turns the box's media straight into HTML with teams_html_with_media (desktop/src/backend_chat.rs:8475-8478) and submits (:8515) without upload_compose_pictures; compose_media_html writes a pasted picture with an empty url and id (src/api/messages.rs:6829-6836). ChannelWindow's send_channel_post_as does the same (backend_chat.rs:8586-8633). The main window's rich path uploads first (:13314). The message goes with a broken empty picture in place of the one pasted.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A pasted picture or captioned sticker sent from a pop-out, an in-call private or Lobby tab, or a channel window is uploaded and arrives as the picture
- [ ] #2 An upload that fails sends nothing and the box keeps the message, with a word
- [ ] #3 Tests for each path, red without the fix
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built so far (compose, branch local-065-send on b3663b65a, not pushed; after the coordinator's review; tests written, QML drills red, Rust drills and GitHub runs pending, 2026-12-24): 6f541227f.
<!-- SECTION:NOTES:END -->
