---
id: TASK-1122
title: >-
  A message that comes back keeps its app's card and its Loop component on every
  way back
status: To Do
assignee: []
created_date: '2026-12-24T22:18:00Z'
labels:
  - compose
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A message that can't go comes back to its box: rich_back, clip_back, reply_back and the files give-backs. Since 0.6.5 a card picked from an app (url "", fromApp) doesn't come back with it: the draft carries no app card, and the box's returnToBox and setDraftState set none, so a 15-second toast (say_app_card_lost) tells the writer to add it from the app again. Two older gaps from 0.6.4 stay: the give-back of a scheduled message Teams doesn't take (send_composed, loop_as_link false) drops the Loop component and the app's card without a word; and rich_failed's status "Couldn't send the picture. Your Loop component is in the message as a link." replaces the status that says why the message didn't go (upload_compose_pictures_or's reason or the lost-picture sentence). Found while fixing the clip_back give-back on #939.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The draft a message comes back with carries its app's card, and the box shows it again, on the rich, chat window, clip, channel reply and files give-backs; the toast is then no longer needed
- [ ] #2 A scheduled message Teams doesn't take comes back with its Loop component (as a link, or whole) and its app's card
- [ ] #3 The reason a message didn't go stays readable: the Loop component's sentence doesn't replace it
- [ ] #4 Tests for each way back, red without the change, and a QML or Node test for the box showing the card again
<!-- AC:END -->
