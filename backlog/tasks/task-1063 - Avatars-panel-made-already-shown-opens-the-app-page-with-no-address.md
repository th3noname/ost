---
id: TASK-1063
title: Avatars panel made already shown opens the app page with no address
status: In Progress
assignee:
  - '@shell-agent'
created_date: '2026-12-24T05:23:00Z'
updated_date: '2026-12-24T05:24:00Z'
labels:
  - shell
  - video
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
AvatarPanel.qml sets its app page address (the avatar and background chosen) only in the page Loader's onActiveChanged. A panel made already shown, with the Avatars app's address known, has its Loader active from the start, which onActiveChanged doesn't see, so the page opens with an empty address. Found while testing AvatarPanel for qmllint (step 3e-2).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A panel made already shown frames the app page for the chosen avatar and background, as one shown later does
- [ ] #2 A QML test makes the panel shown and shown later; red without the fix
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- 2026-12-24, branch avatar-panel-shown (from main 236895701), ca408dc08: the page Loader sets its address on completion too (Component.onCompleted when active), so a panel made shown frames the chosen avatar and background.
- tst_avatar_panel_shown.qml: made shown and shown later, both frame https://example.invalid/avatars?uiOnly=true&avatarId=&backgroundId=bg1; red drill: without the onCompleted line the made-shown test fails (empty address), the other passes. qmllint on the file: 0 above the baseline.
<!-- SECTION:NOTES:END -->
