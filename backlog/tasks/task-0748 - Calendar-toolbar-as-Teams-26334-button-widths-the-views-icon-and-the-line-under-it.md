---
id: TASK-0748
title: >-
  Calendar toolbar as Teams 26334: button widths, the view's icon and the line
  under it
status: In Progress
assignee:
  - '@calendar-agent'
created_date: '2026-12-12T07:12:00Z'
updated_date: '2026-12-24T04:07:00Z'
labels:
  - calendar
  - toolbar
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams 26334 (x in the 1600 px window): the view button 103 x 32 from 1024 with the view's own glyph (week columns for Week, the day and month glyphs for Day and Month; its text 1064-1095), Filter applied 151 x 32 at 1127-1277 (1 px #BDBDBD border), ... 32 at 1278, a divider, Meet now 116 x 32 from 1326 (glyph 1341-1356, text 1366-1427) and its ▾ 24, New 1470-1564 (95, #5B5FC7) and its ▾ 1566-1589. OST: the view button with a plain calendar square (glyph 1077-1088, text 1099-1128), Filter applied 1165-1302 (138), ... at 1318-1329, Meet now text 1389-1448, New 1492-1561 (70) and ▾ 1565-1586 (22). The line under the toolbar is #D1D1D1 in Teams, #EBEBEB in OST. Measured side by side 2026-12-12 06:40-07:02 UTC (2026-12-11 22:40-23:02 PT): Teams desktop 26334 on testpc2 (WebView2 over CDP; its calendar is Outlook's hosted calendar) as ost-test2, main window 1600 x 852; OST e4121aa4b1 (main + #442, harness build) in testpc2 WSL as ost-test2 at 1600 x 852; test events "OST audit ..." on Dec 14-18 (deleted afterwards). OST's screenshots carry the 36 px "You're in a call with OST Test 3 on another device" banner and Teams' don't; y values here are without it. Screenshots t_* (Teams) and o_* (OST) are kept by the calendar agent.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The toolbar's buttons have Teams' widths and places at 1600 px and at narrower windows
- [x] #2 The view button shows the current view's glyph as Teams
- [x] #3 The line under the toolbar is Teams' colour
- [x] #4 Compared side by side with Teams desktop 26334 in Light, Dark and High contrast (Teams' theme only through teams_theme.sh), screenshots in the notes
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built: Today, the view, Filter, Meet now and New as Fluent v9 buttons (20 px icons, 14/600 labels, 12 px padding inside a 1 px border, 6 between icon and label, 4 before the chevron, New at least 96 wide), edge to edge as the overflow counted them; the view button's glyphs Teams' (Week: Calendar 3 Day; Month: Calendar LTR); the line under the toolbar #D1D1D1; New #4F52B2 in Dark and High contrast, the divider #525252 in Dark. Light live (2026-12-13 19:26-19:36 UTC / 11:26-11:36 PT): this branch in testpc2's WSL as OST Test 1, 1600 x 852, QML disk cache off. The buttons at 14/600 with 20 px icons, the view glyphs, the line. Dark and High contrast (2026-12-14 11:38-11:45 UTC / 03:38-03:45 PT): this branch's build (cal17) in testpc2's WSL as OST Test 2, 1600 x 852, captures o6d_toolbar_* / o6c_toolbar_* (the views, Meet now, Join with an ID, the card, the page), side by side with Teams desktop 26334's t3d_* / t3h_* (testpc2, OST Test 2, 2026-12-12, Teams' theme through teams_theme.sh). The view button's Week (columns) and Month glyphs and New's purple as Teams'; New's ▾ was white in High contrast where Teams' is purple, fixed in 029cdb2e6 (v9Fill), to be seen in the next High contrast capture. Left: AC #1 at windows narrower than 1600 (widths and places beside Teams'). Screenshots are kept by the calendar agent.

Teams' toolbar at narrower windows, measured (2026-12-15 23:2x UTC, Teams desktop 26304.1215.5447.8183 on testpc2, OST Test 2; positions in the calendar frame, x,y wxh): at a 1194 x 673 viewport: Hide navigation pane 243,14 32x32; Go to today 291,14 78x32 (icon and label); previous 369 and next 401 (32x32); the range 433,14 191x32; then the view and Filter go into "…" (804,14 32x32); Meet now 852,14 116x32 with its ▾ 968 (24); New 996,14 96x32 with its ▾ 1092 (24). At 1008 x 712 (the side pane collapsed: Show navigation pane 9,14): Go to today 57 (icon only), previous 89, next 121, the range 153 (191), the view 511 (103), Filter applied 615 (151), "…" 766, Meet now 814 (icon only, 32) with ▾ 846, New 874 (icon only, 32) with ▾ 906. Captures f26_teams_l_tb1184x712 / f26_teams_l_tb1008x712. Left for AC #1: OST's at the same sizes beside these.

Audit (calendar agent, 2026-12-23, against main 2b0b7cbe9): on main are the view button's glyphs (Calendar 3 Day for Week, Calendar LTR for Month), the #D1D1D1 line under the toolbar, and New and its ▾ in #5B5FC7 / #4F52B2 (v9Fill; the ▾ was white in High contrast before 029cdb2e6). AC #2-#4 stay ticked.
Left:
- Live, OST only: the toolbar at Teams' two measured narrower sizes (a 1194 x 673 calendar viewport, and 1008 x 712 with the side pane collapsed), its buttons' places and widths and which of them go into ..., beside the numbers above. Also one High contrast picture of New's ▾.
- Code: only if those places differ.

cal56 (2026-12-23 19:38 UTC) ran OST's calendar at 1194 x 673 and 1008 x 712 (narrowStateForTest: at 1194 view and Filter in "…", Today [292,78], the range [434,183]; at 1008 labels on, only Filter in "…"). Those were Teams' window sizes, not its calendar frame's: Teams' frame was 68 x 48 smaller (1126 x 625 and 940 x 664, its labels off at 940). So cal56 doesn't answer AC #1; it stays open for a run at the frame sizes, beside Teams with the same week (the range's width follows its text).
<!-- SECTION:NOTES:END -->
