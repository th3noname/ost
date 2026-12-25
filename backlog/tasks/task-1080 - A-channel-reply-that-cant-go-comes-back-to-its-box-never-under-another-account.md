---
id: TASK-1080
title: >-
  A channel reply that can't go comes back to its box, never under another
  account
status: To Do
assignee: []
created_date: '2026-12-24T06:48:00Z'
labels:
  - compose
  - chat
  - bug
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the coordinator's review of the 0.6.5 send batch (2026-12-24). A channel reply without files (send_thread_reply_as) uploads its pasted pictures through upload_compose_pictures, whose failure does nothing: a reply with a pasted picture and a dropped network was lost, text, quote, clip and all. When the upload came back it had no sign-in check, so a reply sent before an account change went out under the other account. Refused after the upload (too large, its time passed), its uploaded pictures were removed and the reply was gone, with only a status line. Since 0.6.0.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The reply's sign-in session at Send is carried through the upload: changed, nothing is sent or given back
- [ ] #2 Pictures that can't upload, or a refusal once they're up: the reply is back in its thread's box or draft with its HTML, pictures, quote, delivery option, schedule, clip and clip files, a Loop component as its link
- [ ] #3 upload_compose_pictures (no failure path) is gone; every upload has one
- [ ] #4 Tests: the give-back built from the reply (a pure function), the order of the checks, red drills
<!-- AC:END -->
