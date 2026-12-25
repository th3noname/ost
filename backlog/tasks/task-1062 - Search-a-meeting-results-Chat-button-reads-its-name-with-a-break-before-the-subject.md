---
id: TASK-1062
title: >-
  Search: a meeting result's Chat button reads its name with a break before the
  subject
status: Done
assignee:
  - '@ci'
created_date: '2026-12-24T04:28:00Z'
updated_date: '2026-12-24T04:29:00Z'
labels:
  - desktop
  - accessibility
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A meeting result's Chat button is named "Chat with participants" run straight into the meeting's subject ("Chat with participantsPlan review"), so a screen reader reads a made-up word. Its Edit button reads "Edit Plan review".
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A meeting result's Chat button is named "Chat with participants" and the subject with a break between them
- [x] #2 A QML test reads the Chat button's name on a meeting result and fails on the old code
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A meeting result's Chat button in Search is named "Chat with participants, <subject>" (both from the existing strings), not "Chat with participants<subject>", which a screen reader read as one made-up word.

Test: tst_search_view_rows's test_meeting_chat_button reads the name; on the old code it gets "Chat with participantsPlan review" and fails.
<!-- SECTION:FINAL_SUMMARY:END -->
