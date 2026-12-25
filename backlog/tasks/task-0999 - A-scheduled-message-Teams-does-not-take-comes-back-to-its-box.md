---
id: TASK-0999
title: A scheduled message Teams does not take comes back to its box
status: To Do
assignee: []
created_date: '2026-12-22T16:37:00Z'
updated_date: '2026-12-24T06:05:00Z'
labels:
  - compose
  - 0.6.3
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Pressing Send on a scheduled message clears the box and its draft at once; the message then goes to Teams' drafts to wait for its time. When that request fails (offline, throttled with a 429, refused), OST only showed "Failed to schedule." and the message was gone: its text, pictures, quote, Urgent flag, time and recorded clip.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A scheduled message Teams does not take is back in the box of its chat or thread when that box is shown, else in that chat's kept draft ahead of anything typed there since: its text, pictures, quote, delivery option and time; the status line says so
- [ ] #2 Never under another sign-in: after a sign-out or another account's sign-in it is not put back
- [ ] #3 Its pictures' and recording's files on this device stay while it is back in a box or draft; they go only once it is scheduled
- [ ] #4 A test fails the request (offline and 429) and finds the message back whole, in a chat, in a thread reply and in a channel post
- [ ] #5 Its recorded clip goes back in the box when that box has none; otherwise its recording is moved to a folder of its own in Downloads and the person is told where
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Closing sweep 2026-12-24: code on main (4b25ad82b), none proven: the only test (backend_net_tests.rs::a_message_that_couldnt_be_scheduled_comes_back_whole) feeds the kept draft; nothing fails the schedule request (offline, 429) or checks the box taking it back, the status line, the sign-in check (#2), files kept on failure (#3) or the clip back into a box (#5).
<!-- SECTION:NOTES:END -->
