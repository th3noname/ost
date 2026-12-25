---
id: TASK-0606
title: >-
  Starting and receiving calls as Teams: New chat calls, search dial, incoming
  toast context, Meeting started toast shortcuts, voicemail-merged missed calls
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-09T01:02:00Z'
updated_date: '2026-12-24T06:06:00Z'
labels:
  - parity
  - desktop
  - calls
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams (docs/parity/calls.md §2-§6, §9; meetings.md §2; spec §13 L965): New chat lets you type names next to To and pick Video call or Audio call without sending a message; a call can start from search (and /call, federated calling where the tenant allows it). The incoming toast says which of your lines is called and whether the call is forwarded, delegated ("on behalf of"), from a call group, a call queue or your private line, and "Spam Likely". Ctrl+Shift+J joins from the Meeting started toast and Ctrl+Shift+R opens its chat. A missed call with a voicemail shows as one entry (MC1485056).
Gap items: docs/parity/gaps-calls-meetings.md §15 (5 items: calls from New chat/search, incoming toast context, Meeting started shortcuts, missed call + voicemail, /call and federated).
Built so far: chat header Video/Audio call and Alt+Shift+V/A (Conversation.qml:2044-2056, Main.qml:533-534), profile and hover card calls (ProfileCard.qml:177, HoverCard.qml:136), Meeting started banner (NotificationBanners.qml:627), incoming toast (NotificationBanners.qml:829), voicemail kind in Activity (ActivityView.qml:319); TASK-0046, TASK-0367.

Priority from the gap list: P1. Created by the 2026-12-08 parity audit of docs/parity/gaps-calls-meetings.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 New chat with names in To offers Video call and Audio call as Teams desktop does, and calling from there starts the call without a message, checked side by side
- [ ] #2 Calling from search works where Teams offers it
- [x] #3 The incoming toast shows forwarded / delegated / call group / call queue / private line context and Spam Likely from the invitation's fields
- [x] #4 Ctrl+Shift+J and Ctrl+Shift+R act on the Meeting started toast
- [x] #5 A missed call with a voicemail is one Activity/History entry, as Teams shows it
- [ ] #6 Federated calls and /call behave as Teams desktop does (built or recorded as absent in Teams)
- [ ] #7 These gaps, reopened from Done in the 2026-12-08 recheck, are closed and checked against Teams desktop: the confirmation: a group chat's Audio call rings everyone at once (Conversation.qml:2211, Main.qml:4952); the call-waiting beep every 5 s (desktop/src/call_waiting.rs:231-260)
- [x] #8 The Meeting started toast follows Teams under Do not disturb: no toast, only the in-app Meeting Started bar (Teams 26304 live check, 2026-12-10)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Read Teams 26304 (527114 toast, calling-pluginless, notifications-app) for the toast context fields and layout
2. Build calling::call_toast and the banner header/lines; Ctrl+Shift+J/R on Meeting started
3. Call history service with voicemails (api::call_history_service, api::voicemail)
4. Check side by side with Teams on the web as the test accounts
5. New ACs #7 (Meeting started toast through DND) and #8 (group Audio call rings all; call-waiting beep) after reading Teams on linuxlt
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Test PCs (2026-12-09, ost-signin status): testpc1 Teams desktop = ost-test1, testpc2 Teams desktop = ost-test2. Neither raised an answerable call toast over UIA during these checks; Teams web in headless Chrome in the PCs' WSL answered over CDP instead. OST ran as ost-test3 on testpc1 WSL. OST on one PC to a client on the other failed at DTLS over the WSL-to-WSL path; same-PC calls connected.
- AC1/AC2/AC6 research: Teams 26304 New chat has no Video/Audio call buttons (header holds recipients, group name and caret only); search offers calling only through /call (a later task); a phone number in search offers nothing. Federated calls: no test tenant.
- AC3 live: ost-test2 forwarding all calls to ost-test3, ost-test1 calling: Teams on the web showed "Forwarded by / OST Test 2" with a 36 px picture, toast 240 -> 276; OST's --call-toast-test=forward matches (360 x 276). ost-test2's settings restored. PSTN-only lines (spam, private line, queue, to your line) are unit tested from Teams' fields; live needs ost-test1's number (TASK-0354).
- AC4: Ctrl+Shift+J / Ctrl+Shift+R checked with the harness banner, not a real Meeting started toast yet.
- AC5: History reads the call history service with each call's voicemail; the Voicemail filter and Details' Voicemail card checked against Teams on the web (ost-test3).
- Test voicemails my calls left: one in ost-test2's mailbox (08:49 UTC) deleted; none left in ost-test1's or ost-test3's.

- AC8 (2026-12-09, Teams 26304): a group chat's Audio/Video call asks first when the chat has more than 2 members (944031 chat call button, ECS enableGroupCallFromChatConfirmationDialog, on in prod and unset for the test accounts): measured in Teams on the web (ost-test3, chat with ost-test1 and ost-test2, Meet now ▾ ▸ Audio call): 600 x 126, "Are you sure you want to call everyone in the group?" 20/28 semibold, [Cancel] [Confirm] 96 x 32, Cancel places no call. OST: Conversation.groupCall (header menu and Alt+Shift+A/V), ConfirmDialog bodyless. Then everyone is rung at once (GroupCallKind::Ring, participants.to all members, as the dial-box capture showed).
- AC8 call waiting: Teams rings a call that comes while another is active with beep.mp3 (services-calling-service-adapters getRingtoneAssetUrl: ECS enableCallWaitingRingtone, on), a 5 s asset looped: a beep every 5 s. OST's ringer now plays Beep for a waiting call.
- AC8 (the old AC7, corrected 2026-12-11): Teams doesn't let the Meeting started toast through Do not disturb. A later task's live check (Teams 26304, testpc1, 2026-12-10) showed no toast for 80 s and 3 min under DND, only the in-app "Meeting Started" bar. So OST keeps the toast rule (notify_meeting_start, urgent=false, as main has it); this branch's urgent path was dropped in the rebase onto later tasks.

Closing sweep 2026-12-24: not proven: #1 no side-by-side of OST's New chat with Teams desktop; #2 no recorded /call from search; #6 federated calls unchecked (no test tenant), no /call run against Teams desktop; #7 no test and no OST run against Teams desktop (confirm and ring-all measured in Teams web only; code 49afac20a).
<!-- SECTION:NOTES:END -->
