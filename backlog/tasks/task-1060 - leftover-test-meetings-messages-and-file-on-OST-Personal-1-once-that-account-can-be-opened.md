---
id: TASK-1060
title: >-
  leftover test meetings, messages and file on OST Personal 1, once that account
  can be opened
status: To Do
assignee: []
created_date: '2026-12-24T04:14:00Z'
updated_date: '2026-12-24T04:29:00Z'
labels:
  - personal-accounts
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Split off from TASK-0397 (its AC #2, word for word); TASK-0397's feature is done and proven live. OST Personal 1 has been locked since TASK-0394's run (Outlook.com: 403 ErrorAccountSuspend; on 2026-12-04 its unlock code was accepted, then account.live.com locked it for "activity that goes against the Microsoft Services Agreement"). Nobody but Randy can open it; agents don't touch that account.

Still on OST Personal 1 (from TASK-0397's notes):
- Meetings "OST TEST 394 invitee email" (…AAvwAAAE=) and "OST TEST 394 invitee mri" (…AAvwBAAAA), on Tue 12/1.
- Messages 1795996095237 and 1795996153017 in 19:uni01_ru62pr7flyfldfokj4wjvg67uunk34y2tfz54g22b5253v2a5sfa@thread.v2 (the Personal 1 and Personal 2 chat).
- The file Microsoft Teams Chat Files/OST TEST 394 reshare.txt.

Once the account can be opened: delete them as organizer/sender. calendar::delete_event cancels, so "invitee email" likely sends one cancellation to Personal 2; "invitee mri" reached no one.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 TASK-0394's leftover test meetings, messages and file on OST Personal 1 are removed
<!-- AC:END -->
