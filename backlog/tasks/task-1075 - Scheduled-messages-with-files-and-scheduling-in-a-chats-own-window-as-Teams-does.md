---
id: TASK-1075
title: >-
  Scheduled messages with files, and scheduling in a chat's own window, as Teams
  does
status: To Do
assignee: []
created_date: '2026-12-24T06:30:00Z'
labels:
  - compose
  - schedule
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
0.6.4 refuses at Send what OST couldn't schedule, instead of sending it at once without a word (ComposeSend.go: files without a clip; a chat in its own window, whose sends take no schedule; a thread reply with files, clip or not; ComposeBox.sendAsReply). The window no longer offers Schedule message. This task builds what Teams desktop 26334 does instead, measured first: whether Teams schedules a message with files (and how its scheduled draft carries them), whether a scheduled thread reply can carry files, and whether a chat popped out into its own window offers Schedule message and how it sends one. Main only.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Teams 26334 measured on a test PC with test accounts: files with a schedule in a chat and in a thread reply, and Schedule message in a chat's own window; written into this task
- [ ] #2 OST does what was measured: a schedule Teams takes there is taken (no refusal), one Teams doesn't offer isn't offered
- [ ] #3 Tests for each path, with red drills; a set schedule is never dropped (ComposeSend.plan carries it on every path)
<!-- AC:END -->
