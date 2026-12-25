---
id: TASK-0658
title: Notification sounds use the speaker chosen after start-up
status: To Do
assignee: []
created_date: '2026-12-10T03:01:00Z'
updated_date: '2026-12-24T06:06:00Z'
labels:
  - desktop
  - audio
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
NotificationBanners reads Settings ▸ Devices' speakerDevice once, when its audio devices are first read (on main at start-up; with TASK-0492 just after the first frame), and never again: settingsBackend.setting() doesn't notify. So a speaker chosen in Settings ▸ Devices only applies to banner sounds after a restart, while ringers (made at the ring) pick it up at once. Teams applies the choice at once.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A banner sound plays on the speaker chosen in Settings ▸ Devices without a restart
- [ ] #2 The ringers and banner sounds pick the same device for the same setting
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Closing sweep 2026-12-24: code on main (195c14c44, 40d208fbb), not proven: #1 no test or recorded run of a banner sound changing speaker without a restart; #2 no test, and the ringer reads the speaker once (Main.qml:1522-1531, Loader never reset), so after the first ring ringer and banners can use different devices.
<!-- SECTION:NOTES:END -->
