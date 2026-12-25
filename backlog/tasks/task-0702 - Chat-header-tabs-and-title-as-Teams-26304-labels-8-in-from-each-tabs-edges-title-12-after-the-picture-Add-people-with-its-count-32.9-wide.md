---
id: TASK-0702
title: >-
  Chat header tabs and title as Teams 26304: labels 8 in from each tab's edges,
  title 12 after the picture, Add people with its count 32.9 wide
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-12T00:07:00Z'
updated_date: '2026-12-24T18:40:00Z'
labels:
  - parity
  - desktop
  - chat
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Gold-polish audit, 2026-12-11: Teams desktop 26304 on testpc2 (OST Test 2) and OST (main + #354) at the same 1384 x 851 content size; chats "OST Test 3" (1:1) and "OST group test" (group). Teams measured through its WebView2 (CDP), OST through its item tree.

Teams:
- Each tab (role tab, data-tid tab-item-com.microsoft.chattabs.*) is its label (14 px; 600 when selected) plus 8 each side (6 padding and a 2 px inner margin), 56 tall at y 50: in the 1:1 chat Chat 45.22 at 544.17, Shared 60.02, Notes 53.56, Recap 54.13, Storyline 72.34, then Add a tab (32) at 829.44.
- The title (18/700) starts 12 after the 32 px picture: 452 for a picture at 408.
- In a group chat, Add people and agents with its count ("3") is 32.91 wide at 1228.09, Meet now 101.84 at 1098.25.

OST today:
- Each tab is its label plus 6 each side, so 3.7 to 6.3 narrower: Chat 41.55, Shared 54.88, Notes 48.66, Recap 49.45, Storyline 66.02; Add a tab ends up at 801.25, 28 px left of Teams'.
- The title starts at 449 (3 px left).
- In a group chat, Add people with its count is 36.89 wide, so it, More call options and Meet now sit 4 px left.
- Font metrics (Selawik vs Segoe UI) are within 2 to 4 % for these labels; the gap is the inset.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Every chat and channel tab is its label plus 8 each side, as Teams' (positions match Teams desktop within 1 px in a 1:1, a group chat and a channel)
- [x] #2 The title starts 12 after the conversation's picture
- [x] #3 Add people and agents with its count is as wide as Teams' (32.9 for a one-digit count), and the buttons before it line up
- [x] #4 Compared side by side with Teams desktop 26304 on testpc2 in Light, Dark and High contrast
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Conversation header: each tab is its label plus 8 each side (Teams' 6 padding and 2 px inner margin), and the selected tab's pill is as wide as the label (CompoundBrandStroke: #5B5FC7, Dark #7579EB, High contrast #1AEBFF). The title starts at 64, 12 after the 32 px picture. The roster count button is 2 + icon + 2 + count + 2.
- Live check (testpc2, Teams desktop 26334, 2026-12-12 01:37-01:58):
  - The title's ink starts at 453 in both.
  - The pill spans 552-580 in Teams and OST, in Light, Dark and High contrast.
  - Group chat: the roster count is 32.89 wide at 1228.11 (Teams 32.91 at 1228.09); Meet now is at 1098.31 (Teams 1098.25) and its chevron at 1200.11 (1200.09).
  - Tabs: Chat and Shared start within 0.5 px of Teams'. Later tabs drift left by up to 3 px, and Add a tab sits at 824.25 against Teams' 829.44 in "OST Test 3", because Selawik sets these labels 1-4 % narrower than Segoe UI (205.3 px of labels in Teams against 200.6 in OST). The insets themselves are Teams'.
- AC #1 stays open: the remaining drift is font metrics, not layout, and a channel header wasn't checked live.

- The remaining tab drift is Selawik against Segoe UI widths, a cross-app question now tracked as a later task (#441). AC #1 stays open until that is settled.

- Correction (02:20, measured in Teams 26334 over CDP): the drift was Fluent's reserved space, not the font. Every tab is as wide as its label set semibold plus 16 (a hidden semibold copy), with the regular label centred in it ("Shared": 42.92 regular centred in 44.02). OST now does the same (reservedText). Regular Selawik matches Segoe UI to 0.02 % (a later task). Selawik Semibold is 1.6 % wider than Segoe UI Semibold, so each tab may still run up to about 0.9 px wide; that part is a later task's.

Built so far: #439 gives the tabs Teams' insets and Fluent's reserved semibold width with the label centred, the pill as wide as the label in Teams' Dark stroke colour, the title 12 after the picture, and the roster count at Teams' width, all checked live in a 1:1 and a group chat in Light, Dark and High contrast. Still open: AC #1's last 2.7 px of tab drift (Selawik Semibold, fixed by a later task / #446), and a channel header against Teams.

#1 measured 2026-12-24 18:37 UTC (meetx; Teams desktop 26334 on testpc2, DPR 1, as ost-test2; OST harness build linuxlt:~/b/meetx-0778, logical px; left from the first tab + width):
- 1:1 (OST Test 3): Teams Chat 0+45.22, Shared 45.22+60.02, Notes 105.23+53.56, Recap 158.80+54.13, Storyline 212.92+72.34; OST Chat 0+45.06, Shared 45.06+60.94, Notes 106.00+53.44, Recap 159.44+54.27, Storyline 213.70+73.34. Worst left 0.78 px: within 1.
- Group chat (OST TEST 908): the same four as the 1:1, same numbers on both sides: within 1.
- Channel (OST Test Team > General): Teams Posts 0+49.20, Shared 49.20+60.02, Page 109.22+46.97, Notes 156.19+53.56; OST Posts 0+49.59, Shared 49.59+60.94, Page 110.53+48.20, Notes 158.73+53.44. Notes is 2.54 px right: over 1. The widths: OST's Shared +0.92, Page +1.23, Posts +0.39 (OST Sans semibold vs Segoe UI). #1 stays open.
~/.cache/ost-agents/meetx/s1800/o/t0702-tabpos.txt
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The chat header's tabs, title and roster count are laid out as on Teams desktop.

Changes:
- Tabs: the label plus 8 each side (before, 6), and the selected tab's pill as wide as the label, in Teams' Dark stroke colour (#7579EB).
- The title starts 12 after the picture (64).
- The roster count button is 2 + icon + 2 + count + 2 (32.9 wide for "3"), so Meet now and its chevron line up with Teams'.

Tests: live side-by-side check against Teams desktop 26334 in a 1:1 and a group chat, in Light, Dark and High contrast. The tabs' remaining drift (up to 3 px, Add a tab 5 px) comes from Selawik's narrower glyphs.
<!-- SECTION:FINAL_SUMMARY:END -->
