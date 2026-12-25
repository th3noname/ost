---
id: TASK-1024
title: >-
  A channel post that comes back to its box keeps its subject, headline, banner
  and reply settings
status: To Do
assignee: []
created_date: '2026-12-23T09:40:00Z'
updated_date: '2026-12-24T06:05:00Z'
labels:
  - compose
  - reliability
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A channel post (or announcement) that comes back to its box loses everything the post composer adds to the text: the subject, the announcement's headline and banner picture, and who can reply. It happens when Teams refuses a scheduled post (its time passed while its pictures uploaded, or the service says no), when a post's picture can't upload, and when a post is kept as a draft and opened again. The text, quote, Urgent and schedule come back; the post composer doesn't open again. In 0.6.2 a refused scheduled post was lost whole, so 0.6.3 is a partial improvement, and 0.6.3 lists the gap as a known limitation. Both return paths build the returned draft without the post fields: rich_back (the picture path) and the plain-text scheduled path in send_composed (back_draft).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A refused scheduled channel post comes back with the post composer open and its subject, headline, banner picture and reply setting as sent
- [x] #2 A channel post whose picture can't upload comes back the same way
- [x] #3 A channel post's draft, left and opened again, has its subject, headline, banner picture and reply setting
- [ ] #4 Tests cover each field (subject, announcement headline, banner picture, reply permissions) on each return path, each with a red drill
- [x] #5 A channel post whose banner picture can't upload comes back to its own channel's box or draft with its subject, headline, banner picture, reply setting, text, pictures and schedule, and nothing of it is posted
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
0.6.4 (review): a post with only its subject, headline, banner, reply setting or other channels and no text was lost when you left the channel (an empty box keeps no draft, and the composer was reset); kept now as a draft of its own on this device, not in Drafts and not roamed (what Teams does with one isn't measured); an untouched composer makes none, and one cleared or closed leaves none. Kept with files attached too. A post with files went without its fields unannounced (files and a clip's message can't carry them, since 0.6.0); Send now says so and sends nothing, the box keeping it all.

Closing sweep 2026-12-24: in v0.6.4 (release/0.6.4), main with the merge-back. #1-#3 by 20b4db2fb, f6e32f513, e44306f54 (desktop/src/backend_net_tests.rs::a_channel_post_that_comes_back_keeps_its_post_fields, ::a_posts_fields_alone_are_kept_when_you_leave_its_channel; desktop/tests/tst_compose_box_returned.qml::test_a_post_comes_back_with_its_composer_fields); #5 by a94e0839a, bc0c186a6 (backend_net_tests.rs::a_post_whose_banner_cant_upload_posts_nothing_and_comes_back). Not proven: #4, the tests check the fields object per path, not each field per path, and no red drill is recorded per field and path.
<!-- SECTION:NOTES:END -->
