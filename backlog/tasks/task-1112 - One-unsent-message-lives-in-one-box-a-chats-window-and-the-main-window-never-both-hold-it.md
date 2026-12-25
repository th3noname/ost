---
id: TASK-1112
title: >-
  One unsent message lives in one box: a chat's window and the main window never
  both hold it
status: To Do
assignee: []
created_date: '2026-12-24T16:40:00Z'
labels:
  - compose
  - drafts
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A chat open in its own window (the pop-out) and shown in the main window at the same time: the window's box saves the chat's draft (text, pictures, quote) and the main window's box loads that draft when it shows the chat, while the window still holds the message too (its files stay in the window only). The same unsent message is then in two boxes; two Sends put it out twice, or half in each. Seen offline in the box-split scenario on 18792afed and 2306640ee (the given-back message in the pop-out, then the main window opening the same chat); by the code it is in 0.6.0 and 0.6.4 as well (saveDraft has no window guard, loadDraft reads the chat's draft).

Rule: a chat's draft belongs to one box at a time. While the chat's window is open the main window's box does not load that draft, or it shows it and both boxes follow each other as Teams does. Check what Teams desktop does (the same chat in a pop-out and in the main window, text typed in one) in a Teams slot before building.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With a chat's window open, the main window showing that chat never holds a second copy of the window's unsent message (text, pictures, quote, files)
- [ ] #2 What Teams desktop does with the same chat in a pop-out and in the main window is checked in a Teams slot and the behaviour matches it (one box at a time, or both kept in step)
- [ ] #3 Sending from either box puts the message out once; a QML test covers the window-open case
<!-- AC:END -->
