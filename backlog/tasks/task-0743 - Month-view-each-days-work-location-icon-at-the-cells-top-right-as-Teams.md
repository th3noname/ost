---
id: TASK-0743
title: 'Month view: each day''s work location icon at the cell''s top right as Teams'
status: In Progress
assignee: []
created_date: '2026-12-12T07:10:00Z'
updated_date: '2026-12-23T05:56:00Z'
labels:
  - calendar
  - month-view
  - work-plan
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams 26334's month view shows each day's work location in the cell's top right, level with the date (Mon Nov 30's at x 645-657, y 148-161 in a cell 486-668): the same glyphs as the week's day headers (home, building, no location), #5B5FC7 from today on and grey (#9F9F9F-#ADADAD) on past days. OST's month cells have none. Measured side by side 2026-12-12 06:40-07:02 UTC (2026-12-11 22:40-23:02 PT): Teams desktop 26334 on testpc2 (WebView2 over CDP; its calendar is Outlook's hosted calendar) as ost-test2, main window 1600 x 852; OST e4121aa4b1 (main + #442, harness build) in testpc2 WSL as ost-test2 at 1600 x 852; test events "OST audit ..." on Dec 14-18 (deleted afterwards). OST's screenshots carry the 36 px "You're in a call with OST Test 3 on another device" banner and Teams' don't; y values here are without it. Screenshots t_* (Teams) and o_* (OST) are kept by the calendar agent.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Month cells show the day's work location glyph where Teams does, past days in grey
- [ ] #2 Hover and click behave as Teams' (check whether the month icon opens the work plan card as the week's does)
- [ ] #3 Compared side by side with Teams desktop 26334 in Light, Dark and High contrast (Teams' theme only through teams_theme.sh), screenshots in the notes
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built (fe0120080): each month cell has the day's work plan glyph at its top right (16 px, 9 in, 8 down), opening the work plan card as the week's does; the month loads the work plan for its grid (as Teams' WorkingHours request for Dec 27-Feb 8); past days show the outline glyphs in grey, in the week's headers too. Dark and High contrast (2026-12-14 11:33-11:40 UTC / 03:33-03:40 PT): this branch's build (cal15) in testpc2's WSL as OST Test 2, 1600 x 852, the audit's test events (deleted after), captures o6d_grid_* / o6c_grid_* (Work week, Week, Month), side by side with Teams desktop 26334's t3d_week / t3d_month / t3h_week / t3h_month (testpc2, OST Test 2, 2026-12-12, Teams' theme through teams_theme.sh). The month's glyphs sit as Teams' (home on the Monday work days, the no-location glyph elsewhere; past ones grey) in Dark and High contrast. Test1 has no work locations, so Light shows none. Left: AC #2, whether Teams' month glyph opens the work plan card on a click (OST's does) and what its hover shows; Light with test2's work plan. Screenshots are kept by the calendar agent. Teams' behaviour live (2026-12-15 14:4x UTC, Teams desktop 26304.1215.5447.8183 (the reference since its 2026-12-15 04:39 UTC rollback), testpc2, OST Test 2, Light; f23_teams_l_glyph): the month cell's glyph has no hover tip, and its click opens the work plan card (Working remotely, Remote ▾, 8:00 AM - 5:00 PM, More in Places) under it, as the week's header glyph does. OST's month glyph calls the week's planPressed (the same card); left for AC #2: that click checked live in OST, then AC #3.

Audit (calendar agent, 2026-12-23, against main 2b0b7cbe9): on main, a month cell's glyph (cellPlan) calls the week's planPressed, so a click opens the same work plan card as Teams' month glyph does (recorded 2026-12-15). Its HeadButton has no tooltip, and Teams' glyph has none either. AC #1 stays ticked; AC #2 waits for OST's click seen live.
Left (live, OST only, as OST Test 2 in Light): a month cell's glyph clicked, the work plan card pictured under it, and the month view pictured beside Teams' Light t_month capture of 2026-12-12 (OST Test 2, with work locations). That settles AC #2 and the Light part of AC #3 (Dark and High contrast were compared on 2026-12-14). No code is expected.
<!-- SECTION:NOTES:END -->
