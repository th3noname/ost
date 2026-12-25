---
id: TASK-0833
title: >-
  Wayland without a primary output: the banner where the desktop's own
  notifications appear (the compositor's choice), a setting to pin an output
status: Done
assignee:
  - '@shell-agent'
created_date: '2026-12-15T13:48:00Z'
updated_date: '2026-12-24T07:17:00Z'
labels:
  - desktop
  - notifications
  - wayland
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Issue #401 follow-up (2026-12-15): on Hyprland 0.56.2 with two monitors the banner always went to the leftmost output (DP-2), which is that user's secondary screen, not where their Wayland notifications appear. OST matches Teams' toasts on Windows' primary monitor; on a compositor with no primary output the best stand-in is where the desktop's notifications show (mako, swaync and dunst leave the output unset, so the compositor picks, usually the focused output). native.cpp's desktop_primary_screen picks the leftmost there today.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 On a Wayland compositor without a primary output (no kde_output_order_v1), OST leaves the banner's output unset (LayerShellQt setWantsToBeOnActiveScreen, or ScreenFromCompositor before 6.6), so the compositor places it as its other notifications; a banner already showing stays put when the window moves
- [x] #2 A setting pins the banner to a named output (default: the automatic choice); the log line names the output, or the compositor's choice, and the rule
- [x] #3 KDE keeps its primary output and X11 RandR's primary; the leftmost output stays only where the compositor can't choose
- [x] #4 Checked in the headless Hyprland and sway sandboxes (the focused output changed between two banners) and on KDE; --banner-screen-test reports the rule
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. native.cpp: banner_screen() picks X11's primary, KDE's primary, else (no primary) the compositor's choice (LayerShellQt 6.6 setWantsToBeOnActiveScreen(true), before it ScreenFromCompositor), or the output pinned in Settings; leftmost only where LayerShellQt can't leave it unset. The "banner output:" log line names the output or the compositor's choice and the rule.
2. Settings ▸ Notifications ▸ Screen (only where the desktop has no primary output): Automatic, or an output by name (desktop.json bannerOutput).
3. backend.bannerOutput() / bannerHasPrimary(); --banner-screen-test=twice (two banners, the focused output changed between them from outside) logs the rule.
4. Live: headless Hyprland and sway sandboxes on linuxlt (focus moved between the banners; pinned output), KDE (primary kept).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Live, linuxlt 2026-12-17 02:35-02:47 UTC (build 02729f6b, --banner-screen-test=twice: banner 1, the focused output moved through the compositor's IPC, banner 2):
- Hyprland sandbox (HEADLESS-2 at 0,0, HEADLESS-3 left of it; no primary): automatic: "banner output: the compositor's choice (no primary output; LayerShellQt 6.6 calls: yes)"; hyprctl layers: banner 1 on HEADLESS-2 (focused), banner 2 on HEADLESS-3 after focusmonitor HEADLESS-3. Pinned to HEADLESS-2 (desktop.json bannerOutput): "HEADLESS-2 (pinned in Settings)", both banners on HEADLESS-2 though HEADLESS-3 was focused. Pinned to NOPE-9: "the compositor's choice (no primary output; pinned NOPE-9 isn't connected)", the banners followed the focused output.
- sway sandbox: the same three cases, the same rule lines; its tree lists no layer surfaces, so read from each output's screenshot: automatic and NOPE-9 put banner 2 on HEADLESS-1 after swaymsg focus output HEADLESS-1, pinned kept both on HEADLESS-2.
- KWin sandbox: "Virtual-0 (KDE's primary output)", both banners there.
- Randy's KDE session (layout recorded first and unchanged after: HDMI-A-2 primary, mirrored with eDP-1): Wayland "HDMI-A-2 (KDE's primary output)", X11 "HDMI-A-2 (X11's primary output)" at its bottom-right corner, both banners.
- (The harness's BANNERSCREEN lines name the QWindow's screen, which Qt doesn't move with a layer surface the compositor places; the rule and the compositor's layer lists are what show the output.)
- Not exercised: the leftmost fallback (every LayerShellQt here is 6.6). AC #5 waits on the #401 reporter.

2026-12-24 (closing list): AC #5 (the #401 reporter's notification daemon and its config matched) split off, as it was written, as a low task of its own (it names this one; the reporter's answer shows in contribwatch): we asked on the issue on 2026-12-15 and the reporter hasn't answered; the issue is closed. AC #1 to #4 are met with the evidence above.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
On Wayland without a primary output, the banner appears where the desktop's own notifications do: the compositor's choice, with a setting to pin an output. Checked on KDE (Wayland and X11) with the layout unchanged. AC #5 (matching the #401 reporter's notification daemon) was split into its own low task, waiting on that reporter.
<!-- SECTION:FINAL_SUMMARY:END -->
