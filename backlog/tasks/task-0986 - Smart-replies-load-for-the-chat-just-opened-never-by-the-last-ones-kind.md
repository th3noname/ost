---
id: TASK-0986
title: Smart replies load for the chat just opened, never by the last one's kind
status: To Do
assignee: []
created_date: '2026-12-22T11:54:00Z'
labels:
  - desktop
  - compose
  - main
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Conversation.onChatIdChanged asks for smart replies only for a chat that is not a channel (if (chatId && !isChannel) loadSmartReplies). In the main window both chatId and isChannel are bound to chatBackend.currentChatId (Main.qml), and QML does not fix which binding follows first, so the handler can read the last chat's isChannel: a chat opened from a channel may get no smart replies, and a channel opened from a chat may be asked for them. Nothing is sent anywhere. Found while checking the threads pane's stale threadRoot (TASK-0978). The check should follow chatId itself (its @thread.tacv2 suffix), as the draft key now does.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Opening a chat right after a channel loads its smart replies, and opening a channel right after a chat asks for none, whichever binding follows first
- [ ] #2 A test or harness check covers both orders
<!-- AC:END -->
