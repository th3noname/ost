---
id: TASK-0726
title: >-
  Notification banners on the monitor Teams desktop uses with two monitors
  (issue #401)
status: Done
assignee:
  - '@shell-agent'
created_date: '2026-12-12T02:18:00Z'
updated_date: '2026-12-24T03:52:00Z'
labels:
  - parity
  - desktop
  - notifications
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Issue #401 (pbjorklund): on Wayland with two monitors an OST banner appeared on a different monitor from the main window. Today OST does not choose a monitor on purpose (X11: its own window's screen, usually the primary; Wayland: the compositor picks the layer-shell output, native.cpp ost_banner_place). testpc2 has two displays (DISPLAY1 1600x900 primary, Intel; DISPLAY4 1920x1080 at x=1600, Virtual Display Driver), so Teams 26304 can be measured there.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Teams 26304 measured on testpc2 with its main window on each monitor: which monitor its toasts use, and whether a showing toast moves when the window moves
- [x] #2 OST's banners use the same monitor on X11 and Wayland (the layer-shell output) and move, or stay, as Teams' do
- [x] #3 Checked live against Teams desktop with the main window on the second monitor
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Teams 26304 on testpc2 (DISPLAY1 1600x900 primary; DISPLAY4 1920x1080 at x=1600), 2026-12-12 03:08, as OST Test 2: with its main window on the second monitor (1700,40) OST Test 3's reaction toasted at 1228,626 (372x136), the primary monitor's bottom-right corner; moving the window to the primary monitor while it showed left it there; the same with the window on the primary and moved to the second. Teams uses the primary monitor whatever the window does.
- OST: the banner goes to the primary screen (X11: before it's placed; Wayland: the layer surface's output, the QWindow's screen, set before it maps) and stays when the main window moves.
- Live, X11 (testpc2 WSLg, screens rdp-0 1600x900 primary and rdp-2 1920x1080 at x=1600; --banner-screen-test, build e52e869f): main window on rdp-2 at 1660,60, the banner on rdp-0 at 1228,674 (372x136); main window moved to rdp-0, the banner stayed on rdp-0 at the same place. (WSLg's work area doesn't leave the Windows taskbar out, so the banner sits 48 px lower than Teams' toast.)
- Wayland not checked live: no two-monitor desktop with a layer shell here (WSLg's compositor has none). AC #2 stays open for it.

- Wayland, live on linuxlt (KDE Plasma 6, KWin 6.6.6, LayerShellQt 6.6.4; outputs eDP-1 1920x1080 and HDMI-A-2 1423x800 extended for the check, HDMI-A-2 the primary, priority 1, and the mirrored layout restored after each run, 2026-12-12):
  - Qt's primaryScreen() was eDP-1 (Qt doesn't read KDE's output order), so the primary is now read from kde_output_order_v1. The layer surface is named that output (LayerShellQt 6.6 setScreen, not the active screen), and the banner window no longer has the main window as its transient parent. WAYLAND_DEBUG shows one get_layer_surface with HDMI-A-2's wl_output.
  - Main window on eDP-1, banner on HDMI-A-2, then the main window moved to HDMI-A-2: the banner stays. Main window on HDMI-A-2, then moved to eDP-1: the banner stays on HDMI-A-2.
  - An earlier run looked as if KWin moved the banner with the window. That was the test's own KWin script: KWin's scripting API lists a layer surface as a normal window of the app's class (with an empty caption), so sendClientToScreen moved it too. A minimal client (one layer surface on a named output, with and without an ordinary window, either scope) was placed where asked every time, and moved only when that script moved it.
  - The main window full screen on the primary covered the banner (LayerTop is below a full-screen window in KWin). Teams' behaviour over a full-screen window is still to measure (TASK-0726 follow-up).

- Full screen (2026-12-12): Teams 26334.1703.5459.7547 on testpc2 showed its toast above a borderless full-screen window on the primary monitor (Windows' notification state "busy"). On KDE the banner on the top layer was hidden under a full-screen window; it now goes on the overlay layer, and with OST's main window full screen on HDMI-A-2 the banner showed above it (linuxlt 11:51 UTC, disk cache off). On testpc2's WSLg an X11 banner stays under a Windows always-on-top full-screen window (WSLg can't stack an X11 window above one); native X11 stacking wasn't checked (OST as an X11 client under XWayland on linuxlt aborted at start).
- Re-checked with QML_DISABLE_DISK_CACHE=1 (a shared QML disk cache could load another build's QML): X11 on testpc2 (main window on the second monitor, the banner on the primary, staying when the window moved) and Wayland on linuxlt (both directions): the same results.
- Compositors without a primary output (Hyprland, Sway, ...): Qt's primaryScreen() there is only the first output announced, so the banner goes to the leftmost output (then the topmost); KDE: its primary; X11: RandR's primary. OST logs the output and the rule once ("banner output: DP-2 (leftmost output; LayerShellQt 6.6 calls: yes)"). Issue #401's reporter (Hyprland 0.56.2) saw the banner stay on DP-2 while the window moved with their own patch; not yet tried with this branch.

Live 2026-12-14 on linuxlt (02:00-02:16 UTC, c9aa3f38, cache off, in-use guard on, layout recorded and restored identical after every part):
- KDE Plasma 6 / KWin 6.6, two monitors extended (HDMI-A-2 primary): X11 under XWayland and Wayland both keep the banner on HDMI-A-2 while the main window goes from eDP-1 to HDMI-A-2 (--banner-screen-test=hold; KWin's own geometry and shots both times; Wayland log: banner output: HDMI-A-2 (KDE's primary output)). X11 full screen: the banner shows above OST's full-screen window.
- Keyboard (--banner-keys-test, OST's own steps): Ctrl+Alt+T's path, the quick reply's path, the main window activated while the banner holds the keyboard, and dismissed: the keyboard comes back to the main window every time, on real KWin (Wayland and X11) and in a sandbox KWin; on testpc1 WSLg X11 too. The X11 transient toggle (c9aa3f38) is what fixed the activate-while-holding case (41ecd3b4 still lost the keyboard there, signed in, 2026-12-13 21:45).
- Headless sandboxes (tools/testinfra, nothing on the real screen), outputs at 0,0 and -1920,0: sway and Hyprland put the banner on the leftmost output (log: leftmost output; Hyprland's layer list: ost-notifications, overlay, on it) and keep it there when the main window moves; a sandbox KWin uses KDE's primary (first in output order), not the leftmost.
- Open, as follow-ups: a later task (XWayland: the banner sits 46 px lower than on Wayland, _NET_WORKAREA is one rectangle for the X desktop) and a later task (sway/Hyprland: Ctrl+Alt+T and a programmatic focus don't give an on-demand layer surface the keyboard).

- 2026-12-24 (test-infra, closing check on main c086318e5): the output choice (native.cpp, kde_output_order_v1, the "banner output:" log line) and the two harness modes are on main. AC #2's Wayland half, open on 2026-12-12 morning, is covered by the linuxlt runs of 2026-12-12 and 2026-12-14 above.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
OST's notification banners use the monitor Teams desktop uses with two monitors, the primary, and stay there when the main window moves (issue #401).

- Teams 26304 measured on testpc2: its toasts use the primary monitor whatever the main window does, and stay when it moves; they show above a full-screen window.
- X11: the banner goes to RandR's primary. Wayland: the layer surface is named the primary output (KDE: kde_output_order_v1; compositors without one: the leftmost output), on the overlay layer so it shows above a full-screen window. OST logs the output and the rule once.
- Live: testpc2 WSLg X11 (two screens), linuxlt KDE Plasma 6 Wayland and XWayland (two monitors, both directions), headless sway and Hyprland sandboxes; --banner-screen-test and --banner-keys-test.
- Follow-ups filed as tasks of their own: X11 and XWayland's gap above the panel, and sway/Hyprland giving the banner the keyboard.
<!-- SECTION:FINAL_SUMMARY:END -->
