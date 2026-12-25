---
id: TASK-0687
title: >-
  Search box as Teams: centered on the window, pills that fit plus Expand
  filters, You in People, Send feedback footer
status: To Do
assignee: []
created_date: '2026-12-12T00:00:00Z'
updated_date: '2026-12-23T20:45:00Z'
labels:
  - parity
  - desktop
  - search
  - polish
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Audit 2026-12-11, Teams desktop 26304.1215 on testpc1 (ost-test1, window 984x780 CSS px, 100%) side by side with OST main cb00488d (OST_PROFILE=test1, same size) under WSLg; measurements from Teams' WebView2 over CDP (getBoundingClientRect, computed styles, matched CSS rules).
Teams: the box is 417 x 32 at x 307.5 at rest and 468 wide at x 256.5 while focused or holding a query, centred on the window (centre 490 at 984). The empty-focus popup (468 wide) shows the scope pills that fit (Messages, Files, Channels, Group chats, Meetings) and an 'Expand filters' chevron (28 px at its end); People includes you ('OST Test 1 (You)'); the footer is 'Send feedback' (12 px #616161) with thumbs up/down. Typed: from:<person>, Messages, Files, Channels pills that fit, then the chevron.
OST: the box is 468 wide at x 138 (centre 372), all six pills with no chevron, People without you, and a 'Tip: Go right to a chat or channel (Ctrl+G)' footer.
Note: the title bar itself is TASK-0632's; coordinate the box position with that task's owner.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The search box is positioned and sized as Teams at rest, focused and with a query
- [ ] #2 The suggestion pills show the ones that fit and an Expand filters chevron that shows the rest, as Teams
- [ ] #3 People in the empty-focus popup include you as Teams; the footer is Teams' Send feedback with the thumbs
- [ ] #4 Checked side by side with Teams desktop in Light, Dark and High contrast
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Slot s0945a, testpc2, 2026-12-23 20:30–20:43 UTC (Teams 26334 and OST at 1600x852, OST Test 2):
- Teams: the box's input at rest x 517.5, w 613, h 32 (its search icon sits in the 51 px before it, so the box spans 466.5–1130.5); typed in, the input narrows to 581 (the clear button). The popup focused and typed in: x 466.5, w 664, h 576.3 (empty focus) and 596.4 ("ost"), footer "Send feedback" with the thumbs.
- OST: the box x 466.5, w 664, h 32 at rest, focused and typed in (the same span as Teams'); its popup w 664, h 592.2 (empty focus) and 596 ("ost"). Empty focus pills: Messages, Files, Channels, Group chats, Meetings, Images (all whole); with "ost": from:OST Test 3 first, then the same six.
- Side by side, the box's edges, icon and placeholder start line up; Teams' placeholder at rest was a tip ("Press Ctrl+G to go right to a chat or channel"), OST's "Search (Ctrl+E)".
- Not settled by this run: Teams' empty-focus pills and Expand filters chevron (the reader picked up the feedback thumbs, not pills), so AC #2 and the 16 px difference in the empty-focus popup's height need another reading.
<!-- SECTION:NOTES:END -->
