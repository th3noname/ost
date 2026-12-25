---
id: TASK-1085
title: >-
  Wayland: the sharing bar and OST's other layer windows appear without taking
  the keyboard
status: In Progress
assignee:
  - '@shell-agent'
created_date: '2026-12-24T08:42:00Z'
updated_date: '2026-12-25T01:01:00Z'
labels:
  - desktop
  - calls
  - wayland
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
On wlroots compositors a layer-shell window mapped with keyboard interactivity on-demand gets the keyboard as it appears. In the compositor sandbox (2026-12-24, linuxlt), as the sharing control bar appeared: Hyprland moved the keyboard from the window being typed in to the bar and kept it there until a click in another window, so typed text went to the bar; sway moved it to the bar and back within a few milliseconds. The same on-demand setting is used as the generic layer window maps (ost_item_layer_prepare: share border, compact call window, call monitor suggestion) and as the annotation window maps; those were not each checked. Message banners already map with none for this reason (KWin does the same).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 On Hyprland and sway, the sharing control bar, the windows made by ost_item_layer_prepare and the annotation window appear without taking the keyboard from the window being typed in; checked with a keyboard trace in the compositor sandbox for each window
- [ ] #2 A single click in a field of these windows (the sharing bar menus' search) still takes the keyboard and typing lands there, on Hyprland, sway and KWin
- [x] #3 A check that fails when one of these windows maps with on-demand (red drill)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Built so far (#945, final head fca26c49c): layer windows map with none and are on-demand only while the pointer is over them, for 1 s after a touch or pen press and while they hold the keyboard; none as the pointer leaves.
- AC #3 (ticked): window_tool.rs's a_layer_window_takes_the_keyboard_only_by_the_persons_own_action and four more fail when the windows map on-demand (red drill b187045ab, GitHub run 51633844150, 5 of 5 failed); on #945's head then (6c261104f) 5 of 5 pass (run 51633652206). fca26c49c carries the same commits (range-diff identical) plus a banner fix and docs, and its checks are green.
- AC #1 open: the sandbox traces above cover the sharing bar (shown under a resting pointer and three share starts) and the compact call window; the move-to-another-screen suggestion and the annotation window have no trace of their own yet.
- AC #2 open: in the 2026-12-24 17:06 and 17:19 sandbox legs one click opens Give control and the search takes the letters on Hyprland (follow_mouse 1 and 2) and in the nested KWin, but on sway the menu never opens, in the build from before this task (v2) too: sway gives the bar the keyboard, takes it back about 26 ms later and sends a pointer leave with the cursor still on the bar; OST gets no button. Why sway loses that click is still open: the 21:45 run gave no reading (below), and at 00:05 the probe without OST never lost a click on a layer window.

- 2026-12-24 slot (linuxlt sandboxes, no account; letters counted per surface from WAYLAND_DEBUG; red half on the released build v2):
  - Shown under a resting pointer while typing: 60/0 in the main window (Hyprland, sway); v2 36/24.
  - Compact call window hidden under the resting pointer and shown again while typing: 60/0 (Hyprland, sway); v2 54/6.
  - Three share starts while typing: 150/0; v2 95/55.
  - Give control menu search (in-window popups: the bar surface only grows to 248): Hyprland follow_mouse 2 all 15 letters in the search, Escape closes it; follow_mouse 1 10 in the search, 5 to the main window once the pointer is off, as v2.
  - sway, both builds: the bar takes and loses the keyboard within 25-50 ms as the pointer enters, then sway sends a pointer leave and nothing more; the click is lost and Give control's menu never opens (not caused by this change).
  - Hover finding: Hyprland gives an on-demand layer surface the keyboard on motion whatever follow_mouse is (jitter, no click: 30 of 30 letters to the bar with follow_mouse 2, and 25 of 25 still after the pointer left); sway too (2 letters lost just crossing it).
  - Press only (2 after a press): no letters on motion anywhere, but no click works on Hyprland (it decides focus at the press, while 0 holds).
  - Taken: hover, and Leave gives none also while it holds the keyboard. Known limit: on Hyprland and sway letters typed while the pointer moves over the bar go to it.
- Exclusive (1) on demand was tried with a layer-shell probe client (top layer, interactivity from stdin, foot holding the keys) and dropped; do not try it again:
  1. 0->1 without motion: both compositors give the keys at once; at 1 Hyprland also routes clicks on other windows to the layer, and sway takes the keyboard straight back after a click elsewhere.
  2. 1->2: sway loses the keys at once, even with the pointer on the layer; Hyprland follow_mouse 1 keeps them only while the pointer is on it; follow_mouse 2 keeps them.
  3. ->0 gives the keys back to the window that had them, every time, on both.
  4. A click in another window while at 2: Hyprland follow_mouse 2 does not take the keyboard back (even with motion before the click); follow_mouse 1 and sway do.
  5. At 0 under the pointer, sway delivers the pointer enter and the click with no keyboard bounce.

- Known limit of the rule taken (Leave gives none, also while it holds the keyboard): letters typed in Give control's search after the pointer has left the bar go to the window under the pointer, also on Hyprland with follow_mouse 2 (15 of 15 in the search before, 10 of 15 with it).

- KWin, not measurable nested: in the nested KWin interactivity none is never followed by a keyboard leave, in the old build and the new, so letters after Escape or after a click in another window stay in the layer window there; the real KWin session isn't injected into.
- Text focus (typing in Give control's search keeps the keyboard after the pointer has gone) is not in #945: on Hyprland with follow_mouse 2 it sent 5 letters to the search after a click in the other window, where the old rule sends them to that window. It goes on a branch of its own (task-1085-text-focus), with a click elsewhere winning, compared leg by leg against the old build.

- 2026-12-24 21:45-21:48 UTC, sway sandbox on linuxlt (no account): 11 of 12 legs INVALID, so no reading on whether sway or the injector loses the click on the bar. The four layer-shell probe legs ran without a probe: lsprobe.c failed to link (xdg-shell's protocol code not linked). All seven v2/h1085a/h1085p legs put the pointer 34 px left of Give control (bar 216,25 against 250,23) in every build: a coordinate error in the runner, not OST. The one valid leg is #945's banner (head 4a85182d7, below in TASK-0802). KWin: not measurable nested; no further runs.

- The 34 px at 21:45, from OST's own trace of menu-a and menu-v2 (read 2026-12-24 21:58 UTC): the bar's layer surface asked for 726x56, anchor top, margin 8, exclusive zone 0, and sway configured it 726x56 every time from showing it to the pointer leaving; its width didn't change. Sway put it at 597,43, below the sandbox's own 35 px bar (focused workspace rect y 35), not at 597,8 as the runner assumed. The stepped pointer crossed the bar (enter at 189,53, motion to 216,25), went on above it (leave) and was then moved to y 31, off the bar; the runner kept reading the last motion on the bar (216,25) after that leave. Both are runner faults; no person's click would miss the button because of them.

- Compositor source read 2026-12-24 22:10 UTC (not yet measured): sway (master c7aa14ea3c, seatop_default.c handle_button) gives a layer surface the keyboard on a press only if its committed interactivity is non-zero at that press; the release (seatop_down.c) never looks at focus; a commit that changes state focuses a layer only when it becomes EXCLUSIVE (layer_shell.c arrange_layers); motion with focus_follows_mouse focuses a hovered layer at any non-zero interactivity. Hyprland (main ce64f81b29, LayerSurface.cpp): a commit to EXCLUSIVE takes the keyboard at once; while an exclusive layer holds it, refocusLastWindow is skipped and a click elsewhere doesn't move the keyboard (InputManager allowKeyboardRefocus false); EXCLUSIVE to ON_DEMAND while focused keeps it (simulated motion); to NONE while focused refocuses the last window. KWin (master 04a2ee8545, layershell_v1.cpp): interactivity is a yes/no (acceptsFocus); any change to non-zero on the top or overlay layer activates the window at once, so ON_DEMAND during the press already works there and EXCLUSIVE adds nothing.
- Conditions for a fix that sets EXCLUSIVE during the press (written before building it): EXCLUSIVE only from the press until wl_keyboard.enter, then ON_DEMAND at once; if no enter comes within a time limit after the press, back to NONE and logged; also NONE on pointer leave before the enter, on Escape and on Leave; never EXCLUSIVE at map or on hover. Reason: on Hyprland a layer left at EXCLUSIVE holds the keyboard of the whole desktop and clicks elsewhere can't take it back.

- OBSOLETE, do not build from them: the 2026-12-24 22:10 conditions for a fix that sets EXCLUSIVE during the press (and the two added later: only on compositors that need it; safe if OST hangs). The exclusive way is out, by the measurement of 2026-12-24 above (Exclusive (1) on demand, dropped): at 1 a click elsewhere doesn't take the keyboard back (Hyprland routes it to the layer; sway takes the keyboard straight back to it, as seat.c seat_set_focus does while has_exclusive_layer is set), so an OST stuck at that moment would hold the whole desktop's keyboard; and 1 to 2 loses the keys at once on sway. Hyprland: no click works with ON_DEMAND asked only after the press (Press only, above).

- 2026-12-25 00:05 UTC (sway sandbox, linuxlt, no account): the probe without OST again, focus_follows_mouse yes and no: a click on a layer window is never lost (delivered in all four legs); at none (0) the click gives no keyboard, at on-demand (2) it does. The banner's part is in TASK-0802's notes. The Give control menu legs (v2, the two branch builds, focus_follows_mouse no, typing away, a click in the other window) are kept with the slot's outputs, for the text focus work.
<!-- SECTION:NOTES:END -->
