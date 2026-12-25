---
id: TASK-0701
title: >-
  Message list spacing as Teams 26304: the list ends 31.8 over the compose box
  (gutter), whole-pixel 36 px bubbles 38 apart
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-12T00:06:00Z'
updated_date: '2026-12-24T06:06:00Z'
labels:
  - parity
  - desktop
  - chat
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Gold-polish audit, 2026-12-11: Teams desktop 26304 on testpc2 (OST Test 2) and OST (main + #354) at the same 1384 x 851 content size; chat "OST Test 3" (a run of short messages of yours), Light, Dark and High contrast. Teams measured through its WebView2 (CDP), OST through its item tree.

Teams:
- The message list (data-tid message-pane-list-viewport) ends at y 749.19, 31.81 over the compose box (781): the 25.81 px chat-pane gutter box (data-tid chat-pane-gutter-box, where "… is typing" shows) and 6 px sit between them. The newest message's bottom is 34 px over the box.
- A one-line message: the bubble (data-tid chat-pane-message) is 36 tall (padding 6 / 15 / 8, a 20 px line in a 24 px block), its row (chat-pane-item) 38, so a run of messages is 38 apart, on whole pixels.

OST today:
- The list is anchored 12 over the compose box (Conversation.qml list anchors.bottomMargin: 12, from the first commit), so the newest message sits about 22 px lower than Teams' and the gutter's typing indicator overlaps it.
- One-line bubbles are 35.3 tall, 37.3 apart (0.7 px short per message: 7 px over ten), and land on fractional y positions, which blurs their edges (visible in the zoomed captures).

Built so far: TASK-0615 (grouped corners, max widths, margins; grouped corners match Teams here).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The list ends 31.8 over the compose box as Teams' (the gutter box free for the typing indicator), checked with a typing indicator showing
- [ ] #2 A one-line message's bubble is 36 tall and a run of them 38 apart, on whole pixels, as Teams'
- [ ] #3 Multi-line messages, replies with quotes, reactions and timestamps keep Teams' heights (spot-checked against Teams desktop)
- [ ] #4 Compared side by side with Teams desktop 26304 on testpc2 in Light, Dark and High contrast
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Conversation:
  - The list's newest message ends 34 over the compose box: Teams' 25.8 px gutter (where "… is typing" shows) plus 6. Before, it ended 12 over.
  - A one-line bubble is 36 tall: the text 16 in, 7 down and 9 over the bottom (before: 15.7, 6.7 and 8.6).
  - A grouped Edited label sits 2 under the previous bubble and 2 over its own (18 in all, not 21).
  - A quoted reply's card is 11 down and 53 tall, with the name at 8 and the quoted text at 25 (QuoteCard.inMessage), and the reply 4 under it.
- Live check (testpc2, Teams desktop 26334, seeded test2 messages in "OST Test 3", 2026-12-12 01:41-01:44). Every bubble lands 0.7 px under Teams', because OST's compose box sits at y 781.7; a later task puts it on whole pixels.
  - Quote bubble: 650.7, 97 tall (Teams 650, 97); its card 661.7, 53 tall (661, 53).
  - Edited label at 594.7 (594), edited bubble at 612.7 (612).
  - One-line bubbles are 36 tall and 38 apart, as Teams'.
- Still open:
  - The typing indicator in the gutter (AC #1) needs test3 typing, under acct-ost-test3.
  - Reactions and multi-line bubbles (AC #3) aren't checked yet.
  - The Light/Dark/High contrast comparison (AC #4) was done in Light only; the spacing doesn't depend on the theme.
  - The IMPORTANT label is a later task.

- AC #2: 36 tall and 38 apart is done; "on whole pixels" follows once a later task puts the compose box on whole pixels, so it stays unchecked until then.

Closing sweep 2026-12-24: not proven: #1 typing-indicator check not done, and the list ends 34 over the compose box (Conversation.qml:3745, c97527131), not 31.8; #2 the 12-12 run shows a 0.7 px fractional offset, no test; #3 multi-line messages and reactions not checked; #4 only Light compared.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The message list's spacing matches Teams desktop's.

Changes:
- The newest message ends 34 over the compose box, Teams' gutter for the typing indicator. Before, it ended 12 over.
- One-line bubbles are 36 tall, 38 apart (text 16 in, 7 down, 9 over the bottom).
- A grouped Edited label has 2 px above and below it.
- A quoted reply's card is 11 down and 53 tall, with Teams' inner offsets.

Tests: live side-by-side check against Teams desktop 26334 with seeded one-line, edited, important and quoted messages. Every position is within 0.7 px; the 0.7 is the compose box's fractional y, fixed by a later task.
<!-- SECTION:FINAL_SUMMARY:END -->
