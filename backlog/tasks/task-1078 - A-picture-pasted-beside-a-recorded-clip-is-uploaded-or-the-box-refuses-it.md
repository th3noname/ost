---
id: TASK-1078
title: A picture pasted beside a recorded clip is uploaded, or the box refuses it
status: To Do
assignee: []
created_date: '2026-12-24T06:36:00Z'
updated_date: '2026-12-24T06:49:00Z'
labels:
  - compose
  - clips
  - 0.6.5
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the send-path audit (2026-12-24, at 14861816f; a code trace, not yet reproduced). In the main box, paste and the fun picker have no clip guard (ComposeBox.qml:2172, :2184), and plan() sends the box's media with the clip (ComposeSend.qml:47, :144). send_with_clip and send_clip build the HTML straight from the media (backend_chat.rs:4856-4866, 4892-4931; clip_send_html 2136-2143) without upload_compose_pictures, and set compose.ams_refs to the clip's id only (:4918). A pasted picture goes as an empty img, or Teams refuses the message; a live send is needed to tell which. GIFs, stickers and emoji have URLs and are fine.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Measured: what a clip message with a pasted picture does today (one live send, recorded)
- [ ] #2 A pasted picture beside a clip is uploaded and arrives, or the box refuses the mix with a word and keeps everything
- [ ] #3 A test, red without the fix
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built so far (compose, branch local-065-send on b3663b65a, not pushed; after the coordinator's review; tests written, QML drills red, Rust drills and GitHub runs pending, 2026-12-24): 1acfab984.
<!-- SECTION:NOTES:END -->
