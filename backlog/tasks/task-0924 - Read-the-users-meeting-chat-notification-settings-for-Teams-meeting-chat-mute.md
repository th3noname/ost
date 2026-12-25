---
id: TASK-0924
title: >-
  Read the user's meeting-chat notification settings for Teams' meeting-chat
  mute
status: Done
assignee:
  - '@shell-agent'
created_date: '2026-12-20T18:20:00Z'
updated_date: '2026-12-24T06:25:00Z'
labels:
  - parity
  - desktop
  - chat
dependencies:
  - TASK-0911
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams 26334 mutes a meeting chat whose alerts property says nothing by its meeting-chat notification settings (module 141703's tD): in its v1 RSVP mode meetingChatNotification, meetingChatNotificationForAcceptedMeetings and meetingChatNotificationForTentativeMeetings; in v2 meetingChatNotificationRSVPv2Accepted, Tentative, Follow, NoResponse and Declined. It reads them from the user's preferences (the chat settings, T.Ed(userPreferencesManager)). TASK-0911 applies the defaults only (a meeting chat you didn't make is muted unless you answered Accepted, Tentative or Follow), so a user who changed the setting in Teams sees OST mute differently.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 OST reads the meeting-chat notification settings from the user's Teams preferences, as Teams does, and the meeting-chat mute uses them, with a unit test for each setting value
- [x] #2 Checked live: a setting changed in Teams for a test account changes which meeting chats OST mutes, as it changes Teams'
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built (TASK-0924 PR): api::chat MeetingChatSettings::from_chat_settings (Teams 26334's merge, module 96102, onto module 397687's defaults), set_meeting_chat_settings / meeting_chat_settings / meeting_chat_setting(key), meeting_chat_muted_by_default reading them (v2). Desktop: the Settings object hands chatSettings over on every settings JSON change; rows carry settingsMute and follow at once (remute_by_settings). Box: 16 meeting_chat tests passed (run of aa83043d39), clippy clean; drills failed as meant (engine run 50703556163, desktop run 50703562150). AC #2 waits for the live slot shared with TASK-0894. The mode (v1/legacy, by ECS) is the coverage agent's follow-up to #806 (meeting_chat_muted_in).

Live check, 2026-12-21 03:45-04:15 UTC (testpc2, OST Test 2, #822's harness build in WSL, Teams 26334 driven over CDP by clicks):
- Before: OST Test 2's chatSettings held no meeting-chat keys (Teams' defaults). Teams lists 32 meeting chats; Teams and OST agree on all 32, two muted ("Meeting with OST Test 3", someone else's, no RSVP; "OST declined meeting check", RSVP None).
- Teams' Meetings card shows the two v1 dropdowns (no RSVP v2 checkboxes): this tenant runs Teams' v1 RSVP mode.
- Changed "Meeting chat notifications for meetings marked as tentative or no response" to Unmute in Teams. Teams saved the whole chatSettings: the three v1 values and all five RSVPv2 switches as its merge then held them (NoResponse false, Tentative true...). OST read the new values within a minute (the hand-off works). Teams (v1: tentative value Unmute) unmuted both chats; its chat badge went 35 -> 37. OST kept both muted: it models the v2 mode, where the saved NoResponse switch (false) wins. 30 of 32 agree.
- Put back to "Mute until I join or send a message" in Teams; OST read it back; the saved values now equal Teams' defaults (the keys stay saved); 32 of 32 agree again. OST signed out, its profile removed; Teams' debugging port off; Teams signed in as OST Test 2, Light.
- So AC #2 waits for the mode: the coverage agent's meeting_chat_muted_in (v1: for_tentative) reading meeting_chat_settings(). With it, this same change would unmute both chats in OST as in Teams.

Live re-check on the joined head (fb6aaba2), 2026-12-21 07:00-07:12 UTC, testpc2, OST Test 2 (v1 tenant), same session as 03:45:
- Baseline: Teams and OST agree on all 32 meeting chats Teams lists (two muted: "Meeting with OST Test 3", "OST declined meeting check").
- Teams: "Meeting chat notifications for meetings marked as tentative or no response" set to Unmute (clicks). OST read it within 80 s; both chats now unmuted in OST as in Teams: 32 of 32 agree.
- Put back to "Mute until I join or send a message" in Teams; OST read it back (as before); both chats muted again on both sides: 32 of 32.
- With TASK-0911 AC #3's badge re-measure folded in: OST's Chats badge 26 -> 28 and Teams' 34 -> 36 with the setting on Unmute (the same two meeting chats). The 8 chats only Teams counts at both points are non-meeting chats (six "OST and OST Test 3" group chats, "+1 805-555-0100 and OST", "OST TEST 350 copy"): the coverage agent's AC #3.
- Cleanup: OST signed out, profile, scratch and audio modules gone; Teams' debugging port off; Teams signed in as OST Test 2, Light.
- (Here the test line's number is written as the reserved example 805-555-0100, digit for digit in each form; the real number stays out of the repository.)
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
OST now mutes meeting chats by your meeting-chat notification settings, as Teams 26334 does.

- Engine (src/api/chat.rs): MeetingChatSettings::from_chat_settings reads userPersonalSettings.chatSettings as Teams' preferences merge does (v1 values and their short names, v2 switches by JavaScript truth, the v1-to-v2 derivation, Teams' defaults); set_meeting_chat_settings keeps them in memory; meeting_chat_muted_in reads them in each RSVP mode from TASK-0911 (v2, v2Declined, v1, legacy; MeetingChatSettings::muted, module 141703's tD); meeting_chat_muted_by_default keeps its signature as the v2 case; meeting_chat_setting(key) for the v1 and legacy values.
- Desktop: the Settings object hands chatSettings over whenever its settings JSON loads or changes (no new request); rows muted by the settings (settingsMute) follow at once in their own rsvpMode, also when a list read was in flight (publish_chats).
- Harness: --meeting-chat-settings-test logs the settings and each meeting chat's mute, and saves a chatSettings patch (the live check's revert).
- Tests: every setting value, the derivation and the defaults; each mode with the live check's save; the desktop rows. Red drills: the rule ignoring the settings, the derivation removed, the rows left as they were, v1 ignoring the settings: each fails its test.
- Live (testpc2, OST Test 2, v1 tenant): the tentative/no-response setting changed in Teams unmutes and mutes the same two meeting chats in OST as in Teams (32 of 32 agree before, during and after); badges move together.
<!-- SECTION:FINAL_SUMMARY:END -->
