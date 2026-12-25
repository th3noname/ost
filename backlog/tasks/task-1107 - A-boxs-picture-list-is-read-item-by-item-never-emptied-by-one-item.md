---
id: TASK-1107
title: A box's picture list is read item by item, never emptied by one item
status: To Do
assignee: []
created_date: '2026-12-24T15:48:00Z'
labels:
  - compose
  - pictures
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found while checking 0.6.5's picture net (2026-12-24). Every place the backend reads a compose box's pictures parses the whole JSON list as Vec<ComposeMedia> with unwrap_or_default(): one item it can't read (a null field such as a sticker's title, a size that isn't a whole number) empties the whole list, unsaid, while the box still shows its pictures. Before 0.6.5 such a message went without its pictures; since 0.6.5's net it is refused ("A picture in this message can't be sent"), which the person can't get past by adding the picture again.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each picture item is read on its own: one item that can't be read never empties the others
- [ ] #2 An item with a null text field or a fractional size is read (null as empty, the size rounded) and its picture goes
- [ ] #3 Tests: lists with one unreadable item among readable ones, on the rich, files, clip and reply paths; red without the fix
<!-- AC:END -->
