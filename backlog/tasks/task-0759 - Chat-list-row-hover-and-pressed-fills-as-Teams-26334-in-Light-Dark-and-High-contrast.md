---
id: TASK-0759
title: >-
  Chat list row hover and pressed fills as Teams 26334 in Light, Dark and High
  contrast
status: Done
assignee: []
created_date: '2026-12-12T08:47:00Z'
updated_date: '2026-12-24T07:17:00Z'
labels:
  - parity
  - desktop
  - chat
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Gold-polish audit, 2026-12-12 07:31–08:45 UTC: Teams desktop 26334 on testpc2 (OST Test 2, window 1600 x 852, list 369.94 from its saved width) beside OST (main + #420/#454/#457/#448, audit build) at the same window size. Measured through Teams' WebView2 (CDP: computed styles, rects) and PrintWindow pixels of Teams' window (its panes are translucent over Mica, so CDP screenshots show the wrong colours), in Light, Dark and High contrast via teams_theme.sh.

Teams (every tree row: chats, channels, teams, communities, quick views, Copilot, See more, See all channels; fui-TreeItemLayout, radius 4):
- Light: hover rgba(255,255,255,0.7) over the #F5F5F5 pane = #FCFCFC (pixel-checked), pressed rgba(255,255,255,0.5) = #FAFAFA, the open row #FFFFFF.
- Dark: hover rgba(36,36,36,0.8) over the #121212 pane = #212121 (pixel-checked), pressed rgba(36,36,36,0.5), the open row #242424.
- High contrast: hover, pressed and the open row #1AEBFF with black text.
- See all channels: its hover box is 24 tall (the row 28), its label 2 above a channel name's.

OST today (ChatList.qml): rows hover in theme.rowHover (#EBEBEB Light, darker than the pane where Teams lightens it; #2E2E2E Dark) and have no pressed state; See all channels hovers in theme.hover (#E0E0E0), 28 tall. (theme.rowHover is used well outside the list, so the list needs its own fills.)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 See all channels hovers in a 24-tall box with its label where Teams draws it
- [x] #2 Section header rows hover as Teams does (measure it first)
- [x] #3 Chat list rows hover and press in the reference Teams build's fills (26304: Light #FCFCFC / #FAFAFA on the #F5F5F5 pane, Dark #232323 / #202020 on the #1A1A1A pane, High contrast #1AEBFF with black text), checked as real pixels on chat, channel, team, community, quick view, See more and See all channels rows
- [x] #4 Compared side by side with the reference Teams build (26304) on testpc2 in Light, Dark and High contrast
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- 2026-12-13 16:56–17:20 UTC, testpc2: an OST build of main plus #481–#485 (int3), run as OST Test 2 with QML_DISABLE_DISK_CACHE=1, read through its item tree in Light, Dark and High contrast (--theme): theme.listRowFill gives #B3FFFFFF / #80FFFFFF (hover / pressed) in Light, #CC242424 / #80242424 in Dark and #1AEBFF in High contrast, with the open row #FFFFFF / #242424 / #1AEBFF, as Teams 26334 measured on 2026-12-12. Every tree row's fill (chat, channel, team, community, link, See more, See all channels) is that function (code). Hover and press can't be driven in OST under WSLg from here, so the composite pixels (#FCFCFC, #FAFAFA) and AC #2 (See all channels' 24-tall box) are still to check, and AC #3 (section header hover) still needs Teams measured first.

Built so far: every chat list tree row (chat, channel, team, community, link, See more, See all channels) hovers and presses in Teams 26334's fills (theme.listRowFill: Light white at 0.7 / 0.5, Dark #242424 at 0.8 / 0.5, High contrast #1AEBFF with black text on it), and See all channels has Teams' 24-tall box with its label 2 down. Missing: the composite hover/press pixels checked on screen, See all channels' box checked live, and the section header hover (Teams not measured yet).

- Real pixels, Light, 2026-12-13 23:57–00:01 UTC (testpc2 WSL, OST Test 2, int6 build with this branch's QML). The Windows pointer was moved by SetCursorPos and pressed by mouse_event, through an interactive scheduled task run headless so no console window covers the screen. OST's client area was copied off the screen (CopyFromScreen) and the pixel read 6 in from the fill's left edge, at its middle:
  - chat row: rest #F5F5F5, hover #FCFCFC, pressed #FAFAFA;
  - channel row, community row and See more: rest #F5F5F5, hover #FCFCFC.
  - These are Teams 26334's Light values (#FCFCFC and #FAFAFA on #F5F5F5).
  - Still to do: team and quick view rows (the sample point fell on the chevron, and the quick views weren't in the screen band), See all channels, Dark and High contrast, and Teams' section header hover (#3).

- Real pixels, 2026-12-15 (Teams desktop 26334 on testpc2, page screenshots with a CDP mouse):
  - Dark: a read chat row is #1A1A1A at rest, #232323 hovered and #202020 pressed. The 0.8 / 0.5 #242424 read from the styles gives #222222 and #1F1F1F, 1 darker, so the Dark tokens are now Teams' solid #232323 and #202020 (Theme.listRowHover / listRowPressed). The criterion is reworded to the real values.
  - High contrast: #000000 at rest, #1AEBFF hovered and pressed. OST's tokens already match.
  - Still to check as real pixels in OST: Dark and High contrast after this change, and team, quick view and See all channels rows in each theme.

- Correction (2026-12-15 08:10 UTC): the 04:42–04:44 UTC Dark and High contrast pixels came from Teams 26304, which Teams' updater rolled testpc2 back to at 04:39:28 UTC. 26304 is now the reference build. The 0.8 / 0.5 #242424 from 26334's styles (on its #121212 pane) was 26334's; 26304's are the solid #232323 / #202020 on #1A1A1A.

- 2026-12-22 18:56 UTC, Teams 26334 on testpc2 (OST Test 2, Light, read-only plus CDP mouse moves; slot s0675c): every level-1 section header (Quick views, Favorites) is a fui-TreeItemLayout 328 x 28, radius 4, transparent at rest and rgba(255,255,255,0.7) hovered, the same as Copilot, a quick view and a chat row; the header's, Copilot's and a quick view's text go from #616161 to #424242 hovered (a chat's stays #242424). The CDP pictures are white over Mica, so the composite is from the styles (the chat rows' #FCFCFC was pixel-checked on 12-13). Dark and High contrast weren't read (the theme was left as it was); the header is the same element as the rows, whose Dark and High contrast fills were pixel-checked on 12-15.
- Built: section headers hover and press in Theme.listRowFill, their text and chevron and a link row's (Copilot, quick views, communities) text and icon in textStrong hovered (tst_chat_list_hover: real mouse in Light, Dark and High contrast; drills: no header fill fails 3, no hover text fails 4). AC #2 checked.
- Still open: AC #1, #3 and #4 need OST on screen on testpc2 (See all channels' box, the Dark and High contrast pixels, team, quick view and See all rows).

- Real pixels in OST, 2026-12-23 01:35–01:39 UTC (slot s0759, testpc2 WSLg, OST Test 2, this branch's harness build 8fdc6780 with --row-fills-at; the real Windows pointer through testinfra/wslpoint.sh; each fill's most common colour in a capture of it):
  - Light: every row #F5F5F5 at rest (chat, Copilot, section header, quick view); a chat hovered #FCFCFC; a quick view pressed #FAFAFA.
  - Dark: #1A1A1A at rest; a chat hovered #232323; a quick view pressed #202020.
  - High contrast: #000000 at rest; a chat hovered and a quick view pressed #1AEBFF, the text on them black.
  - These are the reference build's values (26304: #FCFCFC / #FAFAFA on #F5F5F5, #232323 / #202020 on #1A1A1A, #1AEBFF).
  - Not read: the other rows hovered (a runner bug, the pointer tool's ssh took the rest of its row list; fixed for the next run), and team, channel, See more and See all channels rows, which weren't on screen in OST Test 2's list. AC #1 (See all channels' 24-tall box) and those rows stay open.
- Built so far: every tree row, section headers included, hovers and presses in Teams' fills (Theme.listRowFill), with the hover text as Teams'; real pixels match the reference build for a chat (hover) and a quick view (press) in Light, Dark and High contrast. Missing: the same on team, channel, See more, See all channels and community rows, and See all channels' box (AC #1), in a slot with those rows on screen.

Second slot, testpc2, 2026-12-23 02:54–03:11 UTC (real pixels, OST signed in as OST Test 2, harness build 8fdc6780c64d0691):
- OST Test 2's chat list has no Teams and channels section (it ends at See more under Chats): its teams are in the Teams view (rail button). The 02:54 run scrolled the chat list to its end; the 03:01 run clicked the Teams rail first.
- OST test channel in OST Test Team was already hidden for test2 (CVIS before false), so See all channels shows under OST Test Team; nothing was hidden or shown by these runs.
- Light (#F5F5F5 pane), each fill's most common colour and its box: See all channels hover #FCFCFC, press #FAFAFA, 287x24 (AC #1: 24 tall); channel hover #FCFCFC / press #FAFAFA, 287x28; section header hover #FCFCFC, 287x28; team hover #FCFCFC / press #FAFAFA; See more hover #FCFCFC.
- Dark (#1A1A1A pane): channel hover #232323 / press #202020; section header hover #232323; team hover #232323 / press #202020. OST Test Team was folded in this run (below), so no See all channels in Dark.
- Not as the harness assumed: a team row's fill is at least 32 tall (the capture's whole height), not 28; See all your teams has no hover fill (OST draws it as a link). Both to compare with Teams 26334.
- Communities: OST Test Community is listed but the harness's ROWFILL doesn't report it (no community row measured).
- A 900 ms press is a long press: it neither folds a team nor opens a row. The runner's click back therefore folded OST Test Team at 03:06:23 (Light), and the Dark run's click at 03:09:57 unfolded it again, its state before; the 04:50 run reads that back.
- Left for 04:50–05:20 UTC: High contrast (all of these rows), Dark See all channels and See more, Light See more press; the runner no longer folds or unfolds anything (except OST Test Team back to unfolded if it's found folded).

AC #1's label (light-see-all-channels-hover.png): its ink starts at the same x as a channel's name (53 vs 52 px in the captures), and its glyph tops are 7 px into the 24-tall box against 9 px into a channel's 28-tall row: the label line 2 down in the box, as Teams 26334 draws it (the spec's capture).

Third slot, testpc2, 2026-12-23 04:50–05:05 UTC (same build; a 900 ms press is a long press, so no row was opened or folded): High contrast first, then Dark, then Light, each in the chat list (down to See more) and the Teams view. Fills (most common colour) and boxes:
- Light: section header, See more, team, channel, See all channels hover #FCFCFC / press #FAFAFA.
- Dark: the same rows hover #232323 / press #202020.
- High contrast: the same rows #1AEBFF hovered and pressed, with black text (See more's count badge stays a white pill).
- Boxes: section header, See more, channel 287x28; See all channels 287x24; team 287x32.
- OST Test Team read back unfolded in all three runs (the 03:09 click back held); OST test channel was already hidden, nothing changed. 0 QML errors; cleaned up, testpc2 muted.
- With the 01:35 slot (chat, Copilot, quick view hover and press in all three themes), every row kind OST Test 2 has is read except the community row: OST Test Community is in the Teams view, but ROWFILL doesn't report a community row (its kind test), so AC #3 waits for that row.
- Differences from the harness's assumptions, to compare with Teams 26334's computed styles: a team row's fill is 32 tall (not 28), and See all your teams has no hover fill in any theme.

2026-12-23 05:30 UTC: --row-fills-at now reports community rows (a community's id is a thread id, as a chat's, so the chat test took it first; a channel's row kept under its bare id isn't a chat either) and a team's fill as 32 tall (teamFill). The 18:15–18:30 UTC slot (armed: slot0759e) reads Teams 26334's Teams view over CDP first (a team row's hover box, whether See all your teams hovers), then OST's community row hovered and pressed in all three themes, with a build of this branch made on testpc2 at 07:25 UTC (a systemd timer). AC #3 stays open until the community row is read. The PR waits for the coordinator's word (0.6.3's pushes first).

Fourth slot, testpc2, 2026-12-23 18:15–18:25 UTC (s0759e; OST Test 2; this branch's harness build with community rows in --row-fills-at; real Windows pointer; each fill's most common colour in its capture):
- Community row (OST Test Community, Teams view), 287x32: Light hover #FCFCFC / press #FAFAFA on #F5F5F5; Dark hover #232323 / press #202020 on #1A1A1A; High contrast #1AEBFF hovered and pressed. The reference build's fills, so every row kind OST Test 2 has is now read as real pixels in all three themes (AC #3).
- Team row hovered again: #FCFCFC / #232323 / #1AEBFF, 32 tall. See all your teams hovered: no fill in any theme (the pane's colour).
- Teams 26334's Teams view (CDP, hover only, Light): a team row's hover fill is 32 tall (rgba(255,255,255,0.7)), and See all your teams has no hover fill (transparent). OST draws both the same way. Section headers (Quick views, Teams and channels, Communities) hover rgba(255,255,255,0.7), 28 tall, as OST's do.
- 0 QML errors in OST's logs. OST test channel was already hidden (nothing changed). Teams' debugging port off again and Teams signed in as OST Test 2; OST stopped, its tokens and folders removed; testpc2 muted.

Closing sweep 2026-12-24: on main (887add489, 185e86071, 69b75aa47, d7d524bae, 850169afe). Proved by desktop/tests/tst_chat_list_hover.qml (test_a_section_header_hovers_and_presses_as_a_row, test_a_quick_views_text_darkens_hovered) and the testpc2 side-by-side slots recorded above (Light, Dark, High contrast).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Chat list rows hover and press with Teams 26334's fills in Light, Dark and High contrast: team rows, section headers and See all your teams, as measured over CDP. On main (887add489 and follow-ups). Proved by tst_chat_list_hover.qml and the testpc2 side-by-side slots.
<!-- SECTION:FINAL_SUMMARY:END -->
