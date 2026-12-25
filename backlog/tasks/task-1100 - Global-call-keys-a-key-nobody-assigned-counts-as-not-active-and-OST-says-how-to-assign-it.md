---
id: TASK-1100
title: >-
  Global call keys: a key nobody assigned counts as not active, and OST says how
  to assign it
status: To Do
assignee: []
created_date: '2026-12-24T13:30:00Z'
updated_date: '2026-12-24T13:58:00Z'
labels:
  - parity
  - desktop
  - calling
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found live 2026-12-24 13:11-13:20 UTC (TASK-0620 #4 slot, linuxlt KDE Plasma, xdg-desktop-portal 1.21.1, xdg-desktop-portal-kde 6.6.6, GlobalShortcuts version 2): OST's six call keys are registered with KDE (component io_github_RandyNorthrup_ost active), but none has a key assigned (kglobalshortcutsrc decline=,Ctrl+Shift+D,...: current empty, default Ctrl+Shift+D). OST still counts all six as bound (globalShortcutsBound lists them; src/calling/global_shortcuts.rs only logs each reply's trigger_description and passes every id to bound()). Ctrl+Shift+D while ringing with another window focused did nothing; the call ended at Teams' 30 s timeout.

Why the state stays (xdg-desktop-portal-kde, src/globalshortcuts.cpp, Plasma/6.6 and master): BindShortcuts shows its dialog only for ids the component doesn't know yet; when the dialog is rejected it registers the new ids with no key "so we don't prompt on next application start". From then on every new session loads them from kglobalaccel (loadActions), they come back as returning shortcuts, and BindShortcuts answers Success with an empty trigger_description and no dialog. A new session never brings the dialog back. Someone who closed KDE's dialog once has no global call keys from then on and isn't told. KDE's ConfigureShortcuts (interface version 2) opens systemsettings://kcm_keys/<component>: the way out from inside OST.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Only ids whose trigger_description is non-empty count as bound; ShortcutsChanged updates the bound list while OST runs
- [ ] #2 Where Teams lists its keyboard shortcuts, OST shows for each call key the key that is really assigned, or not assigned
- [ ] #3 An Assign button calls the portal's ConfigureShortcuts when the GlobalShortcuts version property is 2 or more; with version 1, a sentence says where to assign them in the desktop's settings
- [ ] #4 No notice pops up by itself, and the keys inside OST's windows go on working as they do
- [ ] #5 After answering a call by a global key, OST brings its call window to the front, as Teams does (measured on Teams desktop: S and A with Notepad focused bring Teams' call window to the front)
- [ ] #6 Ctrl+Shift+D ends the ringing for the caller at once, not at the 30 s timeout: focused measured, unfocused live on a compositor where the person assigns the key in their own config (Hyprland bind = ..., global, <app>:<id> in the nested sandbox with its own portal)
- [ ] #7 The stand-in portal gives an empty trigger, ShortcutsChanged and version 2; tests for each case, with a red drill for an empty trigger counting as bound
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Teams desktop 26334.1708.5530.6563 (testpc2, ost-test2) with Notepad focused, keys by SendInput: Ctrl+Shift+D dismissed the toast and sent the caller to voicemail at once; Ctrl+Shift+S and Ctrl+Shift+A answered and brought Teams' call window to the front. OST focused: D declines, S answers with audio, A answers. KDE's dialog is not clicked by us and its config is not edited.

Version 1 sentence, KDE's way by hand (read on linuxlt 2026-12-24, Plasma 6.6.6, read only): System Settings, Keyboard, Shortcuts, then OST (kcm_keys "Shortcuts" sits under the "keyboard" category next to kcm_keyboard "Keyboard"; OST's component is listed as _k_friendly_name=OST). The coordinator's wording: System Settings → Keyboard → Shortcuts → OST.
<!-- SECTION:NOTES:END -->
