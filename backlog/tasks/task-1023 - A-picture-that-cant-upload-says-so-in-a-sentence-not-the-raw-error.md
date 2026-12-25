---
id: TASK-1023
title: A picture that can't upload says so in a sentence, not the raw error
status: To Do
assignee: []
created_date: '2026-12-23T07:28:00Z'
labels:
  - compose
  - reliability
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
When a message's pasted or attached picture can't upload (no network, a refused upload), the status bar shows the raw error, with the service's address: "Couldn't send the picture: Media create failed: error sending request for url (https://…/v1/objects/): client error (Connect): …". It stays there after the message is later sent. Teams shows a short sentence. The message itself already comes back to its box.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A picture upload that fails shows one clear sentence (as a message with files does), never the raw error or a URL
- [ ] #2 The status clears once the message is sent
- [ ] #3 Tests fail on the raw error and on a status left after the send, with their red drills
<!-- AC:END -->
