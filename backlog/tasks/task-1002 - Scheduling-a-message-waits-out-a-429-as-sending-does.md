---
id: TASK-1002
title: Scheduling a message waits out a 429 as sending does
status: To Do
assignee: []
created_date: '2026-12-22T16:42:00Z'
updated_date: '2026-12-24T06:05:00Z'
labels:
  - compose
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A message sent now goes through the outbox, which waits out Teams' throttling (429 with Retry-After) and retries. Scheduling one (Teams' drafts) posts once and fails at the first 429.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Scheduling a message, and editing a scheduled one, wait out a 429 (its Retry-After) and retry as the outbox does, within the same limits
- [ ] #2 Failing for good only after that, as a send does
- [ ] #3 A test answers 429 then 200 and finds the message scheduled once
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Closing sweep 2026-12-24: not on main or release/0.6.4: api::scheduled::schedule and edit (src/api/scheduled.rs:50, 89) post once, no Retry-After wait; no 429-then-200 test.
<!-- SECTION:NOTES:END -->
