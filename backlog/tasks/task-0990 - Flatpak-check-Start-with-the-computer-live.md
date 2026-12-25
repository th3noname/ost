---
id: TASK-0990
title: 'Flatpak: check Start with the computer live'
status: To Do
assignee: []
created_date: '2026-12-22T12:47:00Z'
labels:
  - flatpak
  - packaging
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The wiki's Installation page says Start with the computer isn't available in the Flatpak yet. Reading the code (desktop/src/backend.rs set_autostart), the setting writes ost-desktop.desktop into $XDG_CONFIG_HOME/autostart, which in the Flatpak is the sandbox's own config folder (~/.var/app/io.github.RandyNorthrup.ost/config), so the desktop's session never sees it; the entry's Exec would also be the sandbox's binary path, not flatpak run. Nobody has checked this live. Found while updating the wiki for 0.6.1.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 On a test box with the 0.6.1 Flatpak installed, turn on Settings ▸ Start with the computer, sign out of the desktop and back in, and record whether OST starts, where the entry was written and what its Exec says
- [ ] #2 The same for the AppImage and a .deb on the same box, as the comparison
- [ ] #3 The wiki's Installation page (Flatpak section) and docs/desktop.md say what was found; if it doesn't work in the Flatpak, a follow-up task for the background portal (org.freedesktop.portal.Background RequestBackground with autostart) is filed
<!-- AC:END -->
