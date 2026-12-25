---
id: TASK-0620
title: 'Call shortcuts as Teams: OS-wide call keys and the remaining in-call shortcuts'
status: In Progress
assignee:
  - '@claude-callbar'
created_date: '2026-12-09T01:03:00Z'
updated_date: '2026-12-24T04:40:00Z'
labels:
  - parity
  - desktop
  - calls
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams (docs/spec/call-and-meeting-window.md §13): Ctrl+Shift+Space (go to the sharing toolbar), Ctrl+Shift+A/S/D (accept video / accept audio / decline), Ctrl+Shift+J/R (join from the meeting-started toast / open its chat) are global (OS-wide); Ctrl+Shift+M/O/H are app-wide. Also Ctrl+Shift+U toggle speaker, Ctrl+Shift+P toggle background blur, Ctrl+Shift+L announce raised hands (screen reader), Alt+Shift + / − / 0 / arrows zoom, reset and pan shared content.
Gap items: docs/parity/gaps-calls-meetings.md §17 (2 items).
Built so far: Ctrl+Shift+M/O/H/A/S/D as Qt.ApplicationShortcut (desktop/qml/Main.qml:537-542), Ctrl+Shift+Space in desktop/qml/SharingControlBar.qml:307, Ctrl+Space, Ctrl+Shift+K/E/Y, F11, Alt+Shift+C, Ctrl+Alt+Shift+S in desktop/qml/CallWindow.qml:5142-5210, Alt+Shift+A/V in Main.qml:533-534, the meetings_alt profile (Main.qml:289).
Ctrl+Shift+U and Ctrl+Shift+L are delivered by the mic/camera and raise-hand tasks; the in-app Meeting started toast keys by call-entry-points-and-ring-context; this task makes the listed keys OS-wide.

Priority from the gap list: P2. Created by the 2026-12-08 parity audit of docs/parity/gaps-calls-meetings.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Ctrl+Shift+Space and Ctrl+Shift+A/S/D/J/R work while another application has focus (e.g. via the xdg-desktop-portal GlobalShortcuts portal, with a fallback where it's missing)
- [x] #2 Ctrl+Shift+P toggles background blur, as Teams (Ctrl+Shift+U comes with mic-camera-button-states, Ctrl+Shift+L with raise-hand-completion-as-teams)
- [x] #3 Alt+Shift + / − / 0 / arrows zoom, reset and pan shared content when viewing a share
- [ ] #4 Live check against Teams desktop for each shortcut, with OST unfocused for the global ones
- [x] #5 Leaving by shortcut (Ctrl+Shift+H, and the Zoom set's Alt+Q / Ctrl+Shift+E) never opens the Leave confirmation, as Teams
- [x] #6 These gaps, reopened from Done in the 2026-12-08 recheck, are closed and checked against Teams desktop: it ignores the "Keyboard shortcut to unmute" setting and fires only while one Item has focus (CallWindow.qml:5198-5207); "Keyboard shortcut to unmute" doesn't gate Ctrl+Space (enablePushToTalk is never read by the handler, CallWindow.qml:5203)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Read Teams' global key map (504800) and the portal API (ashpd GlobalShortcuts).
2. Bind Teams' global keys through the GlobalShortcuts portal; one QML handler for in-app and global presses.
3. Ctrl+Shift+J/R on the newest meeting-started card; Ctrl+Shift+P blur; Alt+Shift share zoom with Teams' levels.
4. Shortcut leaves skip the confirmation; Ctrl+Space push-to-talk gated by enablePushToTalk, any focus.
5. Live: KDE portal on linuxlt with OST unfocused; Teams desktop calls.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Built: calling::global_shortcuts (ashpd GlobalShortcuts, registered as io.github.RandyNorthrup.ost), CallBackend.start_global_shortcuts/global_shortcut, Main.qml callKey(id) (in-app and global, de-duplicated), NotificationBanners.meetingToastAction, SharingControlBar.goToToolbar, Ctrl+Shift+P, Alt+Shift share zoom (Teams 253961: levels 100/120/145/170/200, 20 px pan, announcements), Ctrl+Shift+H / Alt+Q leave without the confirmation, Ctrl+Space gated by enablePushToTalk at any focus.
- Live (linuxlt, KDE Plasma 6, 2026-12-09): KDE asked "Global Shortcuts Requested — OST wants to register the following 6 shortcuts"; once approved all six bound; with the desktop focused a virtual keyboard's Ctrl+Shift+D reached OST, and declined a real incoming call from Teams desktop on testpc1 (Call reject 202). The test registration was removed from KDE afterwards.
- Without the portal (testpc WSL) the keys stay application shortcuts.
- Not live-checked yet: Ctrl+Shift+P (no camera on the test PCs), share zoom (needs someone sharing to OST), Ctrl+Shift+J/R (needs a meeting-started card).

- 2026-12-10 live (linuxlt KDE, OST test3 build of #330 rebased on main, virtual PipeWire videotestsrc camera, virtual mic): in a Meet now from Teams desktop (testpc2, OST Test 2) Ctrl+Shift+O turned the camera on and Ctrl+Shift+P blurred the self view, again turned it back to none; Ctrl+Shift+H left with no confirmation.
- Scheduled meeting OST Test 2 started (testpc2 Teams): OST showed the meeting-started card "OST Test 2 started the meeting" with Join/Chat. Ctrl+Shift+J dismissed it and opened the meeting's pre-join, as the card's Join. Ctrl+Shift+R dismissed it and selected the meeting chat but left Settings on screen; fixed (a banner's chat, and a system toast's chat from J/R, now switches to Chat, as Teams and as the missed-call banner already did) and rechecked from Settings: R opens the meeting chat in Chat.
- Meet now start toasts stay off by default (HuddleStartedNotification); turning it on for test3 was refused (429 on users/ME/properties), so J/R were checked on a scheduled meeting's card.
- AC3 (share zoom): per the coordinator, the zoom moves to #344's ShareZoom (meetx); check after it merges.

- 2026-12-24 (meetx, #3): the Alt+Shift keys were on main since #344 (CallWindow's seven Shortcuts into the viewed ShareZoom) but untested. They are now ShareZoomKeys.qml, which the call window uses with its viewedZoom, and tst_share_zoom_keys.qml presses the real sequences against a real ShareZoom: Alt+Shift+= / + zoom in by Teams' steps (120, 145, 170, 200 %, stopping at 200), - / _ out, 0 back to 100 % and the centre, the arrows pan 20 px, each step announced ("Zoomed in to 120%", "Zoom is reset to 100%"); without Alt or without a share viewed, nothing. Qt 6.11.2 offscreen: 6 pass. Red drills: Alt+Shift+- wired to zoomIn, 1 fails; Alt+Shift+Right removed, 1 fails; restored, 6 pass. qmllint 0 above the baseline; node tests 664 pass. Live, against Teams desktop: with #4.
<!-- SECTION:NOTES:END -->
