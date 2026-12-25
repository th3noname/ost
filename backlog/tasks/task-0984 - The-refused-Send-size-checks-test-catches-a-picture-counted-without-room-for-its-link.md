---
id: TASK-0984
title: >-
  The refused-Send size check's test catches a picture counted without room for
  its link
status: To Do
assignee: []
created_date: '2026-12-22T11:22:00Z'
labels:
  - desktop
  - compose
  - tests
  - main
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A red drill on 0.6.2's refused Send (#863) set PICTURE_LINK_ROOM to 0 in backend_chat.rs and refusal_tests still passed (6 of 6). The test a_picture_not_up_yet_counts_with_room_for_its_link compares a picture not uploaded yet (no id: teams_html_with_media falls back to its long file path, and its size is counted as u64::MAX) with one uploaded with a short real id, so the not-yet-uploaded count stays the larger even with no room. The code is right (160); the test does not guard it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A test compares a picture not uploaded yet with the same picture uploaded with a 160-character id and link, for every kind sent_len measures, and passes
- [ ] #2 With PICTURE_LINK_ROOM set to 0 (or any value below the longest link) the test fails
<!-- AC:END -->
