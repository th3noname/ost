---
id: TASK-1083
title: 'New chat: a first message still waiting to go says so, and a quit keeps it'
status: To Do
assignee:
  - '@shell-agent'
created_date: '2026-12-24T07:06:00Z'
updated_date: '2026-12-24T22:23:00Z'
labels:
  - desktop
  - chat
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A New chat form's second and later messages wait in Main's in-memory queue for the chat's box (Conversation.sendKept): one with a clip until the box holds nothing of yours, the others while you write in the box. Nothing on screen says that a message you already pressed Send on hasn't gone, and a quit loses the queue.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 While any first message waits for a chat, that chat shows a line above its compose box, A message is waiting to be sent, gone once none waits
- [ ] #2 On quit, messages still waiting go into the New chat form's draft or the chat's draft (with their files and clip) instead of being lost; checked with a restart
- [ ] #3 QML tests for the line and for the quit path, each with a red drill
- [ ] #4 Messages restored after a restart are held, never sent by themselves: when their chat is open and its box is empty, the first goes into the box and goes only when you press Send, then the next; the chat's own draft is never touched
- [ ] #5 Held messages show their own line above the compose box (e.g. A message wasn't sent before OST closed) while any is there
- [ ] #6 A QML test of the restart: zero sends without a press, red when restored messages are queued to send
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Decided with the coordinator (2026-12-24, plan on 0.6.5's send paths): #1's line counts only Main's queue (firstMessages.queues), not a message held for its clip (the clip card shows its own state). #2's waiting messages are kept as a stored list per chat in the account's drafts file (text, formatting, pictures, files, cloud files and the clip with its recording), never in the chat's own draft, under the account they were written in. After a restart they are held (#4, #5): someone who quit yesterday doesn't expect a message to go out when OST starts. Built after the 0.6.5 merge-back.
<!-- SECTION:NOTES:END -->
