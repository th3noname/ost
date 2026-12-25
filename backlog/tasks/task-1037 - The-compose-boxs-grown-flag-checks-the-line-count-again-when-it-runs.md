---
id: TASK-1037
title: The compose box's grown flag checks the line count again when it runs
status: Done
assignee: []
created_date: '2026-12-23T17:48:00Z'
updated_date: '2026-12-23T19:49:00Z'
labels:
  - compose
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ComposeBox's onLineCountChanged sets root.grown in a Qt.callLater, which runs after the handler that caused it. If the text is emptied in between (a draft loaded and then replaced on a fast chat switch), grown ends up true on an empty box, after the 'length > 0 ... else root.grown = false' line has already run. Check again inside the deferred call: if (input.lineCount > 1) root.grown = true. Coordinator's note after #884.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The deferred call sets grown only if the box still has more than one line
- [x] #2 A QML test sets two lines and clears them in one handler: grown stays false; a red drill
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The compose box's deferred growth (#884's Qt.callLater) counts the editor's lines again before it sets grown, so a box emptied in between (a draft loaded, then replaced on a quick switch of chats) stays small.

Tests: tst_compose_box_cap.qml test_emptied_before_it_grows_stays_small empties the box from the editor's lineCountChanged before the deferred call runs, then checks two kept lines still grow it; red without the recount ("an empty box grown"). On a build box: qmllint none above the baseline, all 50 QML test files pass. PR #907.
<!-- SECTION:FINAL_SUMMARY:END -->
