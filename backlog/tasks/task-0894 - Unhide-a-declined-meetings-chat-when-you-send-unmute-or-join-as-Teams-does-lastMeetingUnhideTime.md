---
id: TASK-0894
title: >-
  Unmute or resurface a meeting chat when you send, join, are mentioned or
  unmute it, as Teams does
status: Done
assignee: []
created_date: '2026-12-19T02:32:00Z'
updated_date: '2026-12-24T05:48:00Z'
labels:
  - parity
  - desktop
  - chat
dependencies:
  - TASK-0890
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams 26334.1703 answers four things you do in a meeting chat by writing two of the chat's properties: alerts "true" (unmuted) and lastMeetingUnhideTime (now, only when it isn't set yet), which lists a declined meeting's chat again. Read from Teams' shared worker; notes in ~/.local/share/ost-remaining/teams26334-send-unmute-notes.txt (laptop).

- Send (sendMessageInConv's autoEnableConversationAlerts, awaited before the message is posted, when enableMeetingChatAutoUnmute is on; not in a comment-stream thread): a chat whose alerts say nothing is unmuted when its RSVP mode and your meeting-chat notification settings muted it by default. v2 and v2Declined: your RSVP's switch is off (a declined meeting's chat only in v2Declined); v1: an Accepted meeting's when its value is "Mute until I join or send a message", Tentative or no response by that value, never Declined or Follow; legacy: meetingChatNotification is that value. A declined meeting's chat with no lastMeetingUnhideTime gets it, in every mode.
- Join (the call's first Connected state, unless the meeting has live chat or you joined anonymously: autoEnableMeetingConversationAlerts): the same, except that v1 also unmutes Declined and Follow meetings' chats, and the unhide doesn't depend on alerts.
- @mention (activity type mentionInChat, when enableMCRSVPMentionUnhidesDeclinedChat is on: every such item in the feed at start and each new one): a hidden declined meeting's chat gets lastMeetingUnhideTime.
- Menu unmute (setChatConversationMuteStatus): a declined meeting's chat with no lastMeetingUnhideTime gets it.

OST hides declined meetings' chats and mutes meeting chats as Teams does, but writes neither property: a chat you reply to from OST stays hidden or muted in OST and in Teams, where Teams alone would bring it back.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Sending in a meeting chat unmutes it by its RSVP mode and your meeting-chat notification settings when its alerts say nothing, and resurfaces a declined meeting's chat (lastMeetingUnhideTime, only when not set), before the message is posted, as Teams does; OST lists and counts the chat at once
- [x] #2 Joining a meeting does the same for its chat, with Teams' join rules (v1 also unmutes Declined and Follow meetings' chats; the unhide whatever alerts says)
- [x] #3 An @mention of you (mentionInChat) in a hidden declined meeting's chat resurfaces it, when Teams' flag for it is on
- [x] #4 Unmuting a declined meeting's chat from its menu resurfaces it when it has no lastMeetingUnhideTime
- [x] #5 Tests for each rule and path, and a live check against Teams desktop for a test-account meeting: the chat listed again and the Chats badge moving the same in OST and in Teams
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Read Teams' four paths in the 26334 shared worker (send's w_, join's kX, handleConversationMention, setChatConversationMuteStatus) and their flags; notes in ~/.local/share/ost-remaining/teams26334-send-unmute-notes.txt.
2. api::meeting_wake: the rule per act and RSVP mode with the meeting-chat notification settings; each meeting chat's state kept from the chat list read; the property writes (alerts, then lastMeetingUnhideTime) and a notice the desktop shows at once.
3. Hooks: every send path before the post; the call's first connected state (not a meeting with live chat); the feed's mentions and each list read; the menu's unmute.
4. Tests per rule, flag and path; box clippy + tests; PR once #822 is pushed (stacked on it).
5. Live check (coordinator OK, 2026-12-21): as OST Test 2, send one test message from OST in one of its declined, hidden meeting chats; Teams desktop and OST both list it again and their Chats badges move alike; then delete the message and hide the chat again with OST's Hide, logging its properties before and after. Slot asked for once #822 is pushed and the PR is green; a chat send only, so test2's video-effects window doesn't apply.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built so far (TASK-0894 PR, stacked on the meeting-chat notification settings PR, #822): api::meeting_wake with Teams 26334's rule per act (send, join, @mention, menu unmute) in each RSVP mode, using the meeting-chat notification settings; Teams' flags from ECS else its defaults (messaging/calling enableMeetingChatAutoUnmute on; meetingConversation.enableMCRSVPMentionUnhidesDeclinedChat on, off for a personal account); each meeting chat's state kept from the chat list read (no extra request); the writes in Teams' order (alerts "true", then lastMeetingUnhideTime now) and kept; hooks on every send path before the post, the call's first connected state and the lobby's admission (not a meeting with live chat: MeetingCapability::live_chat), the feed's mention items and each list read, and the menu's unmute (msgactions::set_chat_muted); the desktop shows each written chat at once (apply_woken: unmuted, listed again unless hidden otherwise). Box on 18a9a9a69: harness-tests 4,749 run, 0 failed (run 50749592478); clippy clean (run 50749592805). AC #1-#4 wait for the live check, AC #5's live part with them.

Live check (2026-12-22 01:15–01:55 UTC, testpc2 + winpc, OST Test 2, build of 260e39738; run folder c0707/out/c894w-20261222T011542Z on the laptop): target 19:meeting_MjM5…@thread.v2, Declined, hidden as such (unhide=0, declined_hidden=true, mode V1), absent from Teams desktop's and fresh Teams web's lists. OST sent "OST TEST 894 send" in it: its log has "meeting chat Send: unmute=false unhide=true (mode v1)" (v1 doesn't unmute a declined meeting's chat on send, as Teams), and after a restart the list read unhide=1797902803475, declined_hidden=false. Teams desktop and fresh Teams web then listed it (a muted-chat row, not bold: our own message). Chats badges: OST 26 -> 26, Teams desktop 34 -> 34 (its 8 extra kept chats as before), fresh Teams web 26 -> 25 (OST TEST 908 read in Teams web after its reload, unrelated to this chat). Put back: the runner ended at the undo (an ssh exit 255 while writing its rc lines); its cleanup (backstop_0894.sh) deleted the message (1797902803794, no failure) and hid the chat with OST's Hide, and its own start read the chat declined_hidden=true again (state file: DELETED, HIDDEN_AGAIN). Join, mention and menu unmute weren't run live (AC #2-#4: their tests only).

After Hide (OST's log on testpc2 from that run, copied back 2026-12-22 02:59 UTC in a short slot, then the scratch folders removed): the cleanup's list read at 01:38 UTC has the chat rsvp=Declined, unhide=1797902803475 (01:26:43, the send), history_hidden=1797903482021 (01:38:02, OST's Hide), declined_hidden=true, mode V1, muted=true: hidden again, as before the check.

A send never waits for the wake (the coordinator, 2026-12-24): its time is taken before the post, and its writes go once the message request is over, in a task of their own (SendWake), from all four senders. teams-cli's one-shot `send` ends right after the message, but it never reads the chat list, so no meeting chat's state is known there (meeting_wake::note is called only from list_chats_data) and the wake writes nothing; nothing is lost when the process ends.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Teams 26334's meeting-chat wake in OST (api::meeting_wake): send, join, @mention and menu unmute each unmute and resurface a meeting chat by its RSVP mode (v2, v1, legacy) and the meeting-chat notification settings, with the property writes (alerts, then lastMeetingUnhideTime) shown at once in the desktop and kept over in-flight list reloads. Tested by rule and path (meeting_wake_tests, red-drilled); send checked live in v1 against Teams desktop and fresh Teams web (listed again, badges alike), then put back. v2 and the join, mention and menu paths are covered by tests only.
<!-- SECTION:FINAL_SUMMARY:END -->
