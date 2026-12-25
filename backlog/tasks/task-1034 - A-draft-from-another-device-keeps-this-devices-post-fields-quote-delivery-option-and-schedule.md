---
id: TASK-1034
title: >-
  A draft from another device keeps this device's post fields, quote, delivery
  option and schedule
status: To Do
assignee: []
created_date: '2026-12-23T16:52:00Z'
updated_date: '2026-12-24T03:59:00Z'
labels:
  - compose
  - drafts
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
When another device's draft arrives for a chat or channel that has a draft here, OST shows it as a conflict ("There's a draft saved from another platform"). "Use this version" builds a new draft from the remote one, so the local draft's post fields (subject, headline, banner, reply setting, other channels), quote, delivery option and schedule are dropped without a word. A lost schedule matters most: the message then goes at once when sent. A local draft with a post's fields and no text (TASK-1024) also becomes a conflict, where adopting the remote text and keeping the fields would fit better. Found in the 0.6.4 audit of drafts with post fields only (Codex on #901). Not new: 0.6.3 drops the quote, delivery option and schedule the same way. Before building it, compare what Teams desktop does in the same conflict (which version's options it keeps, and whether it says so).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Teams desktop's behaviour in the same conflict is recorded in the task (options kept, dropped or shown)
- [ ] #2 "Use this version" keeps the local draft's post fields, quote, delivery option and schedule, or says plainly which it drops, matching Teams where Teams decides
- [ ] #3 A local draft with post fields and no text takes another device's text and keeps its fields, with no conflict
- [ ] #4 Tests for each option kept or named, and for the fields-only case; red drills
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Teams' side, live 2026-12-24 03:51-03:56 UTC (testpc1, Teams desktop as OST Test 1; nothing sent, drafts discarded and read back):
- Roaming stays off here: four drafts sat 1-4 minutes (longer than the 60/120 s roam debounce) and Teams sent no POST/PUT .../users/ME/drafts; nothing in localStorage or the settings stores names enableRoamMessageDraft (the ECS reply on winpc, docs/spec §18, doesn't set it). So Teams shows no draft from another device and no conflict in this tenant; OST's behaviour is covered by its own tests.
- What Teams keeps for a draft with a quote (1:1 chat, Reply with quote): the quote is in the draft's content as the compose card, before the text: <card class="skipProofing" itemscope="QuotedReplyCard" itemid="<32 hex>" data-itemprops="{from, messageId, preview, timestamp, userName, quotedMessageReplyChainId, emojis}"> </card><p>text</p>. properties.qtdMsgs is present but empty. So a roamed Teams draft carries its quote in the HTML.
- A schedule is kept twice: properties.sendAt (ms, "1798128000000") and draftDetails.clientDraftProperties.scheduledSendTime (ISO). The service keeps properties (mentions, cards, files, links per §18; sendAt not yet seen roamed) and drops draftDetails.
- Important and a schedule don't mix: setting a schedule put the delivery option back to Standard (the IMPORTANT! label went), and picking Important afterwards didn't take (importance "" in the store, no label).
- Drafts lists it as "You: Quoted message T1034Q draft", with no schedule mark.
<!-- SECTION:NOTES:END -->
