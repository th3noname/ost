---
id: TASK-0671
title: >-
  Search results page as Teams: centered 816 column, All tab sections and
  carousels, Copilot button
status: Done
assignee:
  - '@test-infra'
created_date: '2026-12-11T23:54:00Z'
updated_date: '2026-12-22T04:05:00Z'
labels:
  - parity
  - desktop
  - search
  - polish
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Audit 2026-12-11, Teams desktop 26304.1215 on testpc1 (ost-test1, window 984x780 CSS px, 100%) side by side with OST main cb00488d (OST_PROFILE=test1, same size) under WSLg; measurements from Teams' WebView2 over CDP (getBoundingClientRect, computed styles, matched CSS rules).
Teams: the results column has max-width 81.6rem (816) centered (margin auto) with padding-left 30 / right 8, so at 984 the tabs and sections start at x 141 and run to 919; 'Open Copilot' (100 x 32, outline, Copilot icon) at the end of the tab row (x 854). The All tab lists People, Messages, Group chats, Channels, Files, Meetings; People (and Group chats, Channels) are horizontal carousels of 246 x 80 cards 10 apart (photo with presence, bold match, alias/email) with Previous/Next (24 px) at the header's end and a 'More people' link under them.
OST: the column starts at x 180 and is about 690 wide; no Copilot button; All shows Meetings, People, Messages with People as a vertical list.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The results column is positioned and sized as Teams (816 max, centered, 141 at 984) on every tab
- [x] #2 All shows Teams' sections in Teams' order with People, Group chats and Channels as carousels (Previous/Next, More ... links) and opens each as Teams
- [x] #3 Without Copilot (ost-test1), no Open Copilot button at the tab row, as in Teams (the licensed case moved to its own task, split from this one)
- [x] #4 Checked side by side with Teams desktop in Light, Dark and High contrast
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-21 (test-infra): re-measured against Teams desktop 26334 on testpc1 (ost-test1, query "ost", the page held at 984 x 780 over CDP; testinfra/search671). Teams now: the column is 816 at most, centred left of the 14 px scrollbar gutter, padding 30 left, 60 right of the tab row and 8 right of the results. The tabs and results start at 141. All's sections are 778 wide; the other tabs' cards are 760 (Files at 143). All lists People, Messages, Group chats, Channels, Files and Meetings in that order, although the service sent meetings, people, messages, group chats, channels, files. People, Group chats and Channels are carousels with Previous/Next at the heading's right end: People 246 x 80 cards 10 apart (8 of them), the others 294 x 80, 8 apart (3). "Send feedback" has a row of its own above the first section. Meetings is now a main tab (+2: Images, Communities). There is no Open Copilot button at the tab row's end for ost-test1 (only the app bar's Copilot app), so OST showing none matches (AC #3, as Teams decides).

2026-12-21 (test-infra), side by side on testpc1 at 984 x 780, query "ost". Teams desktop 26334 was measured at 07:32–07:52 UTC in Light, Dark and High contrast (testinfra/search671/out2). OST was a harness build of this branch, run 11:00–11:08 UTC in the same three themes (out3).
- AC #1: OST's logged tabs and results x is 141 on every tab (Files 143), 778 wide on All and 760 on the others, in all three themes: the same as Teams.
- AC #2: All's rows come in Teams' order in every theme. On screen, the People carousel matches Teams (heading, Previous/Next, cards, More people) in all three themes. The Group chats and Channels carousels sit below the screenshots' fold. Their rows are in the live log, and tst_search_view_all.qml loads them with no errors. Opening a card was checked in tst_search_carousel.qml (click and Enter), not by hand live.
- AC #3 stays open. Teams shows no Open Copilot button for ost-test1 (no Copilot licence), and OST shows none, so they match for an unlicensed account. Teams' licensed case, where the button opens Copilot with the query, can't be checked without a Copilot-licensed test account, and OST never shows the button.
- AC #4: Light, Dark and High contrast compared. In Dark, OST's search cards are now Teams' #292929, set from a colour sampled out of Teams' screenshot after the run, not seen on OST's screen.
- Seen but outside this task: Teams keeps the query in the title bar's search box on the results page; OST shows its placeholder.

2026-12-21 (coordinator): AC #3 split. The unlicensed case is checked: Teams desktop 26334 for ost-test1 (no Copilot licence) shows no Open Copilot button at the tab row, in all three themes (testinfra/search671/out2/*/teams-*.json: the only Copilot control is the app bar's Copilot app at x 0), and OST shows none (out3). The licensed case moved to its own task (split from TASK-0671), blocked on a Copilot-licensed test account: a cost decision for Randy, and no trial is to be started for it.

2026-12-21: AC #4 unchecked until a Dark re-shot shows OST's #292929 cards (booked 15:00–15:12 UTC). They were set from Teams' sampled colour after the side by side. tst_search_view_all.qml and tst_search_carousel.qml now assert the card and tile colours per theme.
2026-12-22 (test-infra): Dark re-shot on testpc1, 03:54–03:56 UTC, harness build of 3fa02979e (snapshot 10bb87dd04, the same tree; vetted by ghbuild run 50932725937; testinfra/search671/out4/dark). The People cards and the message cards are #292929 on the #1F1F1F page, sampled from OST's own screenshots (ost-sp-all.png, ost-sp-messages.png), as in Teams. AC #4 checked; the task is done.
<!-- SECTION:NOTES:END -->
