---
id: TASK-0974
title: Every send invokable answers whether it accepted the message
status: To Do
assignee: []
created_date: '2026-12-22T06:59:00Z'
updated_date: '2026-12-22T07:04:00Z'
labels:
  - compose
  - send
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The compose boxes ask ChatBackend::send_refusal before they let go of a message (0.6.2), but the send invokables themselves (sendMessage, sendRich, sendRichMedia, sendFiles, sendFilesHtml, sendThreadReply, sendChannelPost, sendChatWindowMessage, sendReply) still return nothing, and Conversation sends plain text through its send signal, which cannot carry an answer. A send path that refuses for a reason the check does not know about would still lose the message. Each invokable should return whether it accepted the message, so every caller keeps its box on a refusal without relying on a separate check.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each send invokable returns true when it accepted the message and false when it refused it
- [ ] #2 Every caller that clears a compose box does so only after a true answer; on false the box keeps its text, pictures, files, quote, options and schedule
- [ ] #3 Conversation hands plain text to a handler that returns the answer instead of emitting a signal
- [ ] #4 A test per invokable shows a refusal answers false and an accepted message answers true
- [ ] #5 Parity: what Teams does with a message scheduled up to 10 s in the past (its scheduledSendTimeInThePastEvaluator allows 10 s of grace) is measured, and the shared refusal check behaves the same
- [ ] #6 A scheduled thread reply with pasted pictures whose time passes while the pictures upload comes back to its box with the reason instead of being refused with only a status line
<!-- AC:END -->
