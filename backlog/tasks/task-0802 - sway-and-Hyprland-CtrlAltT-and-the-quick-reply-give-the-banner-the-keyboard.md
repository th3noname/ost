---
id: TASK-0802
title: 'sway and Hyprland: Ctrl+Alt+T and the quick reply give the banner the keyboard'
status: In Progress
assignee:
  - '@claude-shell'
created_date: '2026-12-14T03:39:00Z'
updated_date: '2026-12-25T04:23:00Z'
labels:
  - desktop
  - notifications
  - wayland
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Live in the headless sway and Hyprland sandboxes on linuxlt 2026-12-14 (#456 c9aa3f38, --banner-keys-test): Ctrl+Alt+T's path (focusNewest) and the quick reply's takeKeys leave the keyboard with the main window: wlroots compositors give an on-demand layer surface the keyboard only on a pointer click. KWin (real and sandbox) gives it, as Teams does (Ctrl+Alt+T moves focus to the toast).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 On sway and Hyprland, Ctrl+Alt+T moves the keyboard to the newest banner and Escape gives it back to the main window, checked in the compositor sandboxes
- [ ] #2 A real click in Send a quick reply takes the keyboard there, checked with injected pointer input inside the sandboxes
- [ ] #3 KWin keeps working as it does now (real session and sandbox), re-checked
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Built so far (#945, final head fca26c49c): banners map without the keyboard and use the layer windows' rule (on-demand while the pointer is over them), so a click in Send a quick reply takes the keyboard on sway and Hyprland and a click in another window takes it back; Ctrl+Alt+T makes the banner hold the keyboard as an exclusive surface (KWin: on-demand with activation, as before) until Escape, dismissed, sent, 5 s without a key while no quick reply holds text, its expiry or OST opened from it. tst_banner_keys.qml covers the holds. The one sway limit is in docs/desktop.md, the changelog and Help (below). The sandbox build of 2026-12-24 21:45 and 2026-12-25 00:05 (head 4a85182d7) has the same app commits as fca26c49c (range-diff identical; fca26c49c adds docs and a comment only).
- Still open, none ticked yet:
  - #1: sway done on #945's own build (Ctrl+Alt+T moves the keyboard to the banner, Escape gives it back to the main window, 00:05 below). Hyprland was measured only on the work-in-progress builds v2 and v3 (2026-12-24 morning: Ctrl+Alt+T worked); it needs a run of #945's own build.
  - #2: sway done on #945's own build with the one limit: a click after the pointer moved onto the reply field takes the keyboard (hello: 5 letters on the banner); on a banner that appeared under a pointer that isn't moving, a click without moving first goes to the window below (sway's, not OST's: 00:20 below). Hyprland: v2 and v3 only; it needs a run of #945's own build.
  - #3: KWin not re-checked with #945's build: the real session isn't injected into, and nested KWin can't show it (interactivity none is never followed by a keyboard leave there, in the old build and the new).

- 2026-12-24 21:45 UTC, #945 head 4a85182d7 (release harness build sha256 bd654cb5…) on the sway sandbox, linuxlt, no account. Keyboard on the banner: one click in the reply field after the pointer moved there (hello: 5 letters on the banner), Ctrl+Alt+T with the pointer resting there, a 2 px move then s (1 letter), Ctrl+Alt+T again (xy). On main: as it maps, pointer resting before a click, a click in the main window (abc), every Escape (zz). After Escape, with the pointer still on the field and no motion, a first click (q) and a second click (r) both left the keyboard on main. Not recorded: whether sway delivered those two clicks to the banner's surface at all. (Read again at 00:05 and 00:20 below.)

- 2026-12-25 00:05 UTC, sway sandbox on linuxlt, no account, #945's own build (head 4a85182d7, sha256 bd654cb5…); the banner placed from OST's own trace and read again before each click. As before: a click after the pointer moved there takes the keyboard (hello: 5 on the banner), a click in the main window gives it back, Ctrl+Alt+T and Escape work. The open case, Escape with the pointer resting on the reply field: at Escape sway sends the pointer's leave to the banner and an enter to the main window at the same spot (OST's trace); the next two motionless clicks are pressed on the main window, not the banner, so q and r land on main (OST asks for on-demand only after r's release, when an enter on the banner comes). A 2 px move then s: on the banner. With 1 px of motion before r's click: an enter on the banner, the click reaches it, r on the banner. The banner's layer surface was a new object before r's click (a click on main in between).
- The same steps on the layer-shell probe without OST, same sway: no pointer leave at Escape, both motionless clicks reach the probe, but neither gives it the keyboard (q and r in the terminal below; s after a 2 px move on the probe); on-demand set again at once without a press changes nothing. Reading by the agreed rules: the probe gets the q and r clicks and the banner doesn't, so the part OST adds is OST's (the banner loses the pointer at Escape); under it, sway's own limit (a motionless click on a layer that is at none when pressed gives no keyboard), and a 1 px move is enough for the banner. Hyprland: not measured for the banner.

- Correction to the 00:05 reading above, from OST's full trace of both banner legs (read 00:20 UTC): Escape dismisses the banner, as it should (NotificationBanners.qml: Keys.onEscapePressed dismisses the toast), so OST destroys its layer surface (zwlr_layer_surface_v1#61.destroy) and sway moves the pointer to the main window below. The manual check shows another banner 2 s after one is gone; q's click came about 1 s before that banner's new layer surface (#72), with no banner on screen, so q measured nothing about a banner. r's click came after the new banner had mapped under the resting pointer: sway sent the press to the main window and moved the pointer onto the banner only after the release (leave main, enter banner); OST then asks for on-demand. With 1 px of motion first: enter on the banner, on-demand, the click reaches it, r on the banner. No interactivity switch re-creates the surface (every 2 and 0 goes to the same surface), and the banner never loses the pointer at Escape, it is gone. So OST's part is none; what is left is sway's: a banner that appears under a pointer that isn't moving gets the pointer only at its next event, so a click without moving first goes to the window below; a 1 px move first is enough.

- The limit #945 goes in with (spec in docs/desktop.md, changelog, Help; #945 head fca26c49c): a banner that appears under a pointer that isn't moving gets the pointer only with the pointer's next event, so a click without moving first goes to the window below; a small move first (1 px is enough) and the click reaches the banner and gives it the keyboard. Measured on sway 1.11 (wlroots 0.19.2, Ubuntu 26.04's packages on linuxlt, nested) on 2026-12-25 UTC; not measured on Hyprland and KWin.
<!-- SECTION:NOTES:END -->
