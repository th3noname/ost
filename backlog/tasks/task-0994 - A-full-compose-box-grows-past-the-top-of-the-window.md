---
id: TASK-0994
title: A full compose box grows past the top of the window
status: Done
assignee: []
created_date: '2026-12-22T14:57:00Z'
updated_date: '2026-12-23T06:37:00Z'
labels:
  - compose
  - main
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Only the text is capped (textMaxH 252, scrolled inside). The clip card, file chips, quote, pictures and cloud cards stack around it with no limit, so with a clip, a picture and a cloud card the box grows past the top of a 1000x720 window: its Urgent, schedule and quote can only be reached by zooming out (0.6.2 live check C4, testpc1: c4-a-full.png, c4-2a-zoom2.png). Old: the same in 0.6.1. Teams caps the box and scrolls its content inside.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The box never grows past the space above it in the window: its content scrolls inside, at the cap Teams 26334 uses (from its bundle or measured)
- [x] #2 Everything in it (header lines, quote, files, clip, pictures, cloud cards, text) can be reached by scrolling the box, with the mouse wheel and from the keyboard
- [x] #3 The caret stays in view while typing at the end of a scrolled box
- [x] #4 A QML test at 1000x720 with a clip, a picture, a cloud card and a quote fails if the box is taller than its cap, with its red drill
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A full compose box stays in the window (#884).

- Conversation gives the box its room: under the header, 75 px stays for the messages (Teams 26334's messagePaneLayout min-height 7.5rem). Past that, the editor area (quote, clip, files, cards, text) scrolls inside the box; the header row, formatting bar and toolbar stay put.
- The wheel scrolls the text, then the area; the caret stays in view while typing; Ctrl+Home and Ctrl+End bring the top and the bottom into view.
- The editor area clips while anything scrolls, so scrolled text never paints over the header row or the formatting bar.
- A narrow single-line box sets `grown` just after its layout (a binding loop under Qt 6.10).

Tests: tst_compose_box_cap.qml (8; fails without the cap and without the clip), tst_compose_box_header.qml on Qt 6.10 with no binding loop; qmllint 0 above the baseline.
<!-- SECTION:FINAL_SUMMARY:END -->
