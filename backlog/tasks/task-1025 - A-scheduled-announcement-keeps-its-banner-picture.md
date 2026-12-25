---
id: TASK-1025
title: A scheduled announcement keeps its banner picture
status: To Do
assignee: []
created_date: '2026-12-23T10:06:00Z'
updated_date: '2026-12-24T06:05:00Z'
labels:
  - compose
  - channels
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
An announcement sent at once uploads its banner picture to the media store before it is posted (submit_outgoing). A scheduled one goes straight to Teams' scheduled drafts (schedule_outgoing) with the picture never uploaded: its banner_image has no id, so post_body's banner card falls back to the colour theme and sends no amsreferences. The scheduled announcement arrives with a colour banner instead of the picture, and nothing says so. Measure first what Teams desktop sends when scheduling an announcement with a banner picture (whether the picture is uploaded at scheduling time and referenced from the draft), then do the same.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 What Teams desktop sends for a scheduled announcement with a banner picture is captured and noted in this task
- [x] #2 A scheduled announcement with a banner picture arrives with that picture
- [x] #3 If the picture can't upload at scheduling time, nothing is scheduled and the post comes back to its box whole
- [ ] #4 A test covers the scheduled banner's upload and its failure, with a red drill
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Live, 2026-12-23 (0.6.4 build, test1 on testpc1): scheduled at 15:40 UTC for 19:05; it went out at 19:05:01 with its subject, headline and picture banner (AMS object, 1200x300); OST downloaded the picture (40160 bytes) at 19:21. The upload made at scheduling time hadn't expired after about 3.5 h. The test post was deleted.

Closing sweep 2026-12-24: in v0.6.4 (release/0.6.4), main with the merge-back. #2 and #3 by 1e0143f5e and a94e0839a (desktop/src/backend_net_tests.rs::a_scheduled_announcement_uploads_its_banner_first; live run recorded above, 0.6.4 build on testpc1). Not proven: #1, what Teams desktop sends was never captured; #4, no recorded red drill for that test.
<!-- SECTION:NOTES:END -->
