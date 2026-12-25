---
id: TASK-1050
title: >-
  Wayland banner without a primary output: match the #401 reporter's
  notification daemon and its config
status: In Progress
assignee:
  - '@shell-agent'
created_date: '2026-12-24T03:03:00Z'
updated_date: '2026-12-24T05:28:00Z'
labels:
  - desktop
  - wayland
  - notifications
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Split off from TASK-0833 (its AC #5), 2026-12-24: on Hyprland, sway and similar compositors OST now leaves the banner's output to the compositor, and a setting pins it (TASK-0833, checked in the Hyprland and sway sandboxes and on KDE). On issue #401 (closed) we asked the reporter on 2026-12-15 which notification daemon they use (mako, swaync, dunst or another) and its output or position settings; no answer yet. When they answer (contribwatch shows it), match their setup; until then, mako, swaync and dunst's default placement can be read in the linuxlt sandboxes.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The #401 reporter's notification daemon and its config are matched (asked on the issue)
- [ ] #2 mako, swaync and dunst at their defaults: where their notifications and OST's banner appear in the Hyprland and sway sandboxes, recorded
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- 2026-12-24: asked the #401 reporter which notification daemon they use on Hyprland and whether its config sets an output or anchor (issuecomment-8021994995); waiting for the answer.
<!-- SECTION:NOTES:END -->
