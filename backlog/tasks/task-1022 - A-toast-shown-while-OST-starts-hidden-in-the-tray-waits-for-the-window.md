---
id: TASK-1022
title: A toast shown while OST starts hidden in the tray waits for the window
status: In Progress
assignee:
  - '@shell-agent'
created_date: '2026-12-23T06:56:00Z'
updated_date: '2026-12-24T05:31:00Z'
labels:
  - compose
  - notifications
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
When OST starts hidden in the tray (Start with the computer, or a restart), a toast it shows at start (for example where documents or a recording were moved) runs its time while no window is visible, so it is gone before anyone opens the window and the message is never read. Its time should only run while the window is visible.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A toast shown while the main window is hidden (tray, minimized at start) starts its time only once the window is shown
- [ ] #2 Toasts shown while the window is visible keep their current durations
- [ ] #3 A QML test fails if a hidden window's toast times out before the window is shown, with its red drill
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- 2026-12-24 (shell agent, taken over from compose): branch task-1022-toast-hidden, the in-app toast's timer is ToastTimer.qml: its time runs only while the main window is shown (visible, not minimized or hidden); begin(ms) while hidden keeps the toast pending with its whole time and starts it when the window is shown. Main.qml's showToast uses it; durations unchanged (5 s, errors 2 s, or the toast's own).
- tst_toast_timer.qml: hidden 400 ms then shown, the 100 ms toast fires only after being shown, its whole time after; shown, it runs at once. Red drill: begin() ignoring the window, the hidden test fails ("no time ran while the window was hidden").

- Review (coordinator): the wait now applies only until the main window is first shown in this run (ToastTimer.everShown, set at creation when shown and on the first showing); after that a toast raised while the window is hidden runs its time at once, so nobody opens the window to an hours-old notice.
- tst_toast_timer.qml: 5 passed. Red drills: begin() ignoring everShown fails test_once_shown_a_hidden_windows_toast_runs_at_once ("hidden again later, its time runs"); begin() never waiting fails the hidden-at-start test.
<!-- SECTION:NOTES:END -->
