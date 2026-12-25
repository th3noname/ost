---
id: TASK-0980
title: >-
  A box's files are kept in its chat's draft across a restart, as Teams' draft
  keeps them
status: To Do
assignee: []
created_date: '2026-12-22T11:04:00Z'
updated_date: '2026-12-22T15:18:00Z'
labels:
  - desktop
  - compose
  - main
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Since 0.6.2 (TASK-0978) the files in a compose box (from this device and cloud files) stay with their chat while OST runs, and a cloud file still being read when you leave is finished there. They are kept in memory only: after a restart they are gone without a word, and another device never sees them. Teams 26334 keeps them in the chat's draft (saveMessageDraft, DraftMessageInput.files: [DraftFileInput!] with each file's upload progress and failure), roamed like the text, because its box uploads a file as it is picked. OST uploads at Send, so a local file is a path on this device until then.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A chat's cloud files are in its saved draft and back in its box after a restart
- [ ] #2 A chat's files from this device are back after a restart while the file still exists; one that is gone is said in the box, never dropped silently
- [ ] #3 A draft with files from another device (DraftFileInput) shows them in the box
- [ ] #4 Tests cover the draft's files written, read back and roamed, with a red drill
- [ ] #5 A clip stored in the box (Record video clip) comes back after a restart too: today it is kept in memory only, like the files (C4 2b on the 0.6.2 bump)
- [ ] #6 Until files and the clip are kept across a restart, OST says so before they are lost (quitting or restarting with files or a clip in a box)
- [ ] #7 Clips not yet stored are kept across a restart up to 1 GB in all; one that does not fit is said while it is still in the box, not only at quitting
- [ ] #8 A kept local file missing at restore is named in the box banner; nothing kept is dropped without a word
<!-- AC:END -->
