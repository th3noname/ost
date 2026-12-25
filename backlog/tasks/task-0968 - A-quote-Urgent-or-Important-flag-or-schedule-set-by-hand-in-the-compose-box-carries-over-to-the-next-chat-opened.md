---
id: TASK-0968
title: >-
  A quote, Urgent or Important flag, or schedule set by hand in the compose box
  carries over to the next chat opened
status: To Do
assignee: []
created_date: '2026-12-22T03:02:00Z'
updated_date: '2026-12-24T06:10:00Z'
labels:
  - compose
  - send
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found during the 0.6.1 send-path hotfix (#851). Conversation.qml keeps root.quoting, compose.importance and compose.scheduleAt across a chat switch: onChatIdChanged saves and loads the draft's text, HTML and media but resets none of the three. So a quote picked in chat A, an Urgent flag (which pages the recipients) or a scheduled time stays set in the box when chat B is opened, and the next message in B goes with A's quote, flag or schedule. 0.6.1 only clears options that a returned draft brought in (sendOptionsFromDraft); options set by hand still carry over. Teams' behaviour to match, to confirm on Teams desktop 26334.1703.5459.7547 before the fix: Teams keeps the compose box per chat, and its reply quote, delivery option and scheduled time are expected to stay with the chat they were set in, cleared on send and not shown in another chat. Check whether Teams keeps them with the chat's draft when you come back, and do the same: either per-chat options kept with the draft (setDraftOptions, already in 0.6.1, for every draft) or cleared at a switch.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A quote, delivery option or schedule set in chat A isn't in the box when chat B opens, and no message in B carries it
- [ ] #2 Coming back to chat A behaves as Teams does (kept with A's draft, or cleared), confirmed on Teams 26334 and recorded in the task notes
- [ ] #3 QML test: set each option in A, switch to B, send; B's message has none of them
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Teams 26334.1703.5459.7547 bundle (static read, ~/.cache/ost-agents/teams26334/x/hashed-assets; nothing run): all three are kept with the chat's draft, not cleared at a switch and never carried to another chat.
- Drafts are saved per conversation (241788-d284d1afc6a5185b.js: debounced 400 ms, flushed when the conversation's save stream completes) and guarded against another chat: "makeSaveDraftOperator::PreventedCrossConversationDraftLeak" (createdInConvId !== convId). DraftMessageInput carries content, importance and scheduledSendTime (r_data-resolvers-browser-chat).
- Delivery option: updateDraft({...e, importance: n, scheduledSendTime: null}) and read back from the draft, default "Standard" (745966-f08d4c910565fe8c.js). Choosing one clears the schedule.
- Scheduled time: read from and set through updateDraft, rebuilt from the saved draft (scheduledSendTime: null default).
- Reply quote: Reply puts it in a per-chat quotedReply(convId, replyChainId) slot; the box inserts it into the editor as a QuotedReplyCard and resets the slot (77001-b13eba30455f1ea2.js), so the quote then lives in the draft's content (async-entry preprocessInput expects <card itemscope="QuotedReplyCard">). The write of the card into the saved content wasn't seen directly; strong inference.
- Not settled by the bundle: what happens to a scheduled time already past when the chat is opened again; a switch in the instant between Reply and the card's insertion.
So OST should keep all three per chat with its draft (setDraftOptions for every draft, not only returned messages) and load them with the draft, clearing them when another chat's draft loads. A live look on Teams 26334 for the past-schedule case can wait for a slot after 0.6.1.

Closing sweep 2026-12-24: #1 on main (59dbff5a2): HarnessMode_box_options_test.qml (--box-options-test, ok on 41656b3d0, PR #870). Not proven: #2, only a static read of Teams 26334's bundle, no live run; #3, no test sets each option in one chat, switches and sends in another (the harness checks box state only).
<!-- SECTION:NOTES:END -->
