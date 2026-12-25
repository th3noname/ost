---
id: TASK-0811
title: >-
  Urgent messages notify again every 2 minutes for 20 minutes until read, as
  Teams
status: In Progress
assignee:
  - '@compose-agent'
created_date: '2026-12-14T08:19:00Z'
updated_date: '2026-12-24T06:06:00Z'
labels:
  - parity
  - desktop
  - notifications
  - chat
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams sends an urgent message as a notification that repeats every 2 minutes for 20 minutes until it is read (the compose option says "Recipients notified every 2 min for 20 min"; docs/spec/message-types.md). Live on 2026-12-14 (testpc2, OST main 84a114fc9 as test2, test3 sending an urgent message at 07:58:01 UTC), OST notified once (notify_bus) and never again: nothing at 2, 4 or 6 minutes. Teams desktop's repeat couldn't be watched that time (its push had stalled until a restart, and its toasts are its own window, not Windows notifications): the toasts page (about:blank?entityType=toasts) over CDP is the place to watch it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 An unread urgent message from someone else notifies again every 2 minutes, at most 10 times, as Teams desktop does (read from its bundles and watched on its toasts page)
- [ ] #2 Reading the message (opening the chat on any device) stops the repeats in OST and Teams alike
- [ ] #3 The repeats follow the notification settings (Do not disturb lets urgent through; Mute all with urgent allowed)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built so far (#610): an urgent message from someone else schedules up to 10 reminders, 2 minutes apart, through maybe_notify (so the notification settings apply as for the first one; claim_urgent_repeats schedules them once per message). Each reminder asks the service for your read position (my_read_horizon) and stops once it reaches the message, on any device (urgent_message_read); it reads the message and stops if it was deleted or is no longer urgent (urgent_withdrawn); none goes out while its chat is open in an active window, and an open chat in an unfocused window still gets them (urgent_reminder_due). Tests: urgent_repeats_are_claimed_once_for_twenty_minutes, urgent_reminders_stop_when_that_message_is_read_or_seen, urgent_reminders_stop_when_the_message_is_withdrawn. Still to do: the live check on testpc2 with notifycap (repeats at +2 and +4 min, none after the chat is read), booked 2026-12-15 13:30 UTC; AC #3 live (Do not disturb, Mute all).

- #610 live, 2026-12-15 13:36-13:43 UTC (testpc2; OST main + #610 as test3 under WSLg Wayland, notifycap owning org.freedesktop.Notifications on its session bus; test2 sent the urgent message from OST): notified at t0+1 s ("OST Test 2 sent an urgent message"), again at t0+121 s and t0+242 s; test3 opened the chat in its active window at t0+251 s and no reminder came after (watched to t0+380 s). Teams' own repeats couldn't be watched (no Teams desktop as test3); AC #1 and #2 stay open for that side, AC #3 (Do not disturb, Mute all) for a later check.

Closing sweep 2026-12-24: code on main (9aab4783c, d0ae50e80, c7c88aedc), not proven: #1 Teams desktop's side never watched (OST notified at +121 s and +242 s on 12-15); #2 no Teams side or other-device read; #3 no test or live check under Do not disturb or Mute all. Also: an account switch inside the 20 minutes checks and notifies under the wrong account (backend_chat.rs:14798-14843); notifications only, nothing is sent.
<!-- SECTION:NOTES:END -->
