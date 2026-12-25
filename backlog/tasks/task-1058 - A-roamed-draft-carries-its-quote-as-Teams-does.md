---
id: TASK-1058
title: A roamed draft carries its quote as Teams' does
status: To Do
assignee: []
created_date: '2026-12-24T04:01:00Z'
updated_date: '2026-12-24T04:02:00Z'
labels:
  - compose
  - drafts
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams keeps a draft's quote in its HTML: the compose card <card class="skipProofing" itemscope="QuotedReplyCard" itemid="<32 hex>" data-itemprops="{from, messageId, preview, timestamp, userName, quotedMessageReplyChainId, emojis}"> </card> ahead of the text (measured on Teams desktop 2026-12-24, see TASK-1034's notes). OST's draft_teams_form leaves the quote out, so a quoted draft roamed from OST loses its quote on the other device, and one roamed from Teams is read without the card. Write and read the card the way Teams does, so the draft's HTML alone says whether it quotes.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A draft with a quote roams with the QuotedReplyCard card before its text, the same attributes and data-itemprops fields as Teams'
- [ ] #2 A roamed draft whose HTML holds that card shows the quote; one without it shows none
- [ ] #3 Tests cover both directions, with drills
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Priority high: today a quoted draft loses its quote both ways wherever roaming is on. OST to Teams: draft_teams_form leaves the quote out. Teams to OST: message_view reads the sent form's quote, not the draft's QuotedReplyCard card (nothing in src/api or desktop/src reads it). Comes right after TASK-1034.
<!-- SECTION:NOTES:END -->
