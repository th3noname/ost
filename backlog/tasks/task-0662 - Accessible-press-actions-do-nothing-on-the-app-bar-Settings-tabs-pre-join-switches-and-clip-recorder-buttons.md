---
id: TASK-0662
title: >-
  Accessible press actions do nothing on the app bar, Settings tabs, pre-join
  switches and clip recorder buttons
status: Done
assignee:
  - '@shell-agent'
created_date: '2026-12-10T11:18:00Z'
updated_date: '2026-12-24T03:10:00Z'
labels:
  - accessibility
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the TASK-0492 AppImage check: AT-SPI press actions report success but do nothing on the app bar buttons, Settings' page tabs, the pre-join's Camera and Mic switches and the video clip recorder's buttons, so a screen-reader user can't activate them (Teams' own work). Cause: Accessible roles on items whose real handler is a TapHandler/MouseArea, with no Accessible.onPressAction/onToggleAction.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every app bar button (and More apps) activates through its accessible press action as a click does
- [x] #2 Settings' page tabs open their page through the press action
- [x] #3 The pre-join Camera and Mic switches toggle through their accessible actions
- [x] #4 The video clip recorder's buttons act through their press actions
- [x] #5 A harness test activates each through its Accessible action and checks the effect
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Find each control the AT-SPI check named: an Accessible role on a Rectangle/Item whose click is a TapHandler, with no Accessible.onPressAction (switch: no onToggleAction).
2. Give each one path for the click and the action: a function on the item (or the delegate's own id), called by the TapHandler and by Accessible.onPressAction / onToggleAction.
3. --a11y-press-test: find each by its accessible name, emit its action from QML, log whether the click's effect followed.
4. Keep #364's lint: no nested let/const, no new unqualified accesses (routes through the items' own ids).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Cause: the app bar delegate, More apps rows (FlyoutRow), Settings' nav items (PageTab), the pre-join Toggle (CheckBox, not checkable) and the clip recorder's HeadButton/PillButton/Tool/Chevron/SquareButton, Start recording, segment, music tab, song Play/Download, Close recording and Cancel all had an Accessible role but only a TapHandler, so Qt's accessible press/toggle (AT-SPI DoAction) emitted Accessible.pressAction/toggleAction with nothing connected.
Fix: one function per control used by both; the pre-join switch is checkable and answers toggle and press.
Not changed: the teleprompter's grip (moved with the arrow keys, no click action).

Live (testpc1 WSL, harness build of 87e0402f, --a11y-press-test): app bar Calendar opened; View more apps opened; its OneNote row opened OneNote and closed the flyout; Settings' Appearance tab opened; pre-join Microphone flipped by toggle and back by press; Camera's toggle asked once (no camera device there, so it stays off); the recorder's Close camera closed it.
The first run found a View more apps row's body (inline FlyoutRow) hit "ReferenceError: root is not defined" (likely on a click too): the row now emits activated() and its user opens the entry (root.openFlyoutEntry).
qmllint_pr_check.sh testpc1 364 384 (a95ee5f1): PASS, 0 above the baseline (Qt 6.10.2).

- 2026-12-24 (test-infra, closing check on main c086318e5): HarnessMode_a11y_press_test.qml (--a11y-press-test) and the controls' press/toggle actions are on main.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Assistive technologies' press and toggle now act on the app bar, View more apps rows, Settings' page tabs, the pre-join Camera/Microphone switches and the clip recorder's buttons, as a click does.

Changes:
- Each control has one function used by its TapHandler and by Accessible.onPressAction (switches: onToggleAction; pre-join Toggle is checkable).
- View more apps rows emit activated(); AppRail.openFlyoutEntry opens the entry (the inline component couldn't reach root).
- --a11y-press-test emits each action from QML and checks its effect.

Tests: --a11y-press-test on testpc1 (all effects followed); node tests; held qmllint PASS.
Not done: an AT-SPI client (Orca/accerciser) run.
<!-- SECTION:FINAL_SUMMARY:END -->
