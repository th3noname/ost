---
id: TASK-0791
title: 'Primary buttons: the held fill is #444791 in light where Teams draws #383966'
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-13T22:47:00Z'
updated_date: '2026-12-24T06:06:00Z'
labels:
  - qml
  - bug
dependencies: []
references:
  - desktop/qml/SettingsParts.qml
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams' Fluent primary buttons are #383966 while held, in light and dark (BrandBackgroundPressed; measured in Teams web on 2026-12-13 on a channel's Post in channel and on the profile card's Check your own settings, TASK-0788). Several OST primary buttons still use #444791 held in light (some in dark too): CallAlert.qml's action (light), ContentCameraDialog.qml, CopilotUpsellView.qml, PlansPage.qml, WorkPlanSetup.qml and SettingsParts.qml. Check each against Teams and correct those that are Fluent primary buttons; one Theme colour for the held fill would keep them in step.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each listed button's held fill matches Teams in light, dark and High contrast (checked against Teams)
- [x] #2 A test covers the held fill
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Theme.brandPressed: Teams' held primary fill (#383966 light and dark, #1AEBFF High contrast).
2. The listed buttons (and DiscoverView's New updates and JumpButton, already #383966) take it instead of their own picks.
3. A Qt Quick Test presses Settings' primary Button in light, dark and High contrast; a node test checks each covered button reads Theme.brandPressed; both red against main.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Measured in Teams web as OST Test 6 on 2026-12-13 on two Fluent primary buttons: a channel's Post in channel (light and dark) and the profile card's Check your own settings (light, dark and Teams' High contrast theme): held #383966 in light and dark, #1AEBFF in High contrast, the same BrandBackgroundPressed token. The listed surfaces are Fluent primary buttons (their QML comments name Fluent's primary button), so they take the same held fill.
- ProfileCard and ContextlessDialog are TASK-0788's (their held fill never showed at all); that PR uses the same colours.

Closing sweep 2026-12-24: #2 on main (2e8b33897): desktop/tests/tst_primary_button_pressed.qml (test_light, test_dark, test_highContrast) and brand_pressed.test.mjs. Not proven: #1, Teams was measured on two surfaces only (Post in channel, profile card), not each listed button's.
<!-- SECTION:NOTES:END -->
