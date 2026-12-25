---
id: TASK-0931
title: >-
  Settings: meeting chat notifications as Teams 26334 shows them (RSVP v2
  checkboxes or v1 dropdowns, by ECS)
status: Done
assignee:
  - '@shell-agent'
created_date: '2026-12-20T23:10:00Z'
updated_date: '2026-12-21T11:18:00Z'
labels:
  - parity
  - desktop
  - settings
dependencies:
  - TASK-0924
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams 26334's Settings > Notifications and activity > Meetings (settings-app, rM/rR) shows your meeting-chat notification settings by ECS: with ActivityNotification.enableMeetingChatNotifications and MeetingConversation.enableMeetingChatNotificationRSVPv2, a card of RSVP v2 checkboxes (meeting-chat-notifications-rsvp-v2: Accepted, Tentative, Follow and No response, saved as meetingChatNotificationRSVPv2Accepted etc.; Declined too with enableMeetingChatNotificationRSVPv2Declined; with enableMeetingChatNotificationRSVPv2FollowFallback, Tentative and Follow are one checkbox, saved to both, on only when both are). Otherwise, with enableMeetingChatNotifications and not ActivityNotification.enableRSVPBasedDropdownsForMeetingChatNotificationSettings, one dropdown (meetingChatNotification); with the latter, two (ForAcceptedMeetings, ForTentativeMeetings). OST always shows the v1 dropdowns (SettingsView.qml), so for an account that saved v2 switches in Teams its dropdowns change nothing (the saved switches win, as in Teams: TASK-0924). Read the flags through the engine's RSVP accessor (api::rsvp_settings, the coverage agent's follow-up to #806, and backend.rsvpSettingsJson), not a second ECS read.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 OST's Meetings card shows the v2 checkboxes, the one dropdown or the two dropdowns as Teams 26334 does for the same ECS flags, with Declined and the Follow fallback as Teams shows them, each checkbox's state as Teams reads it (TASK-0924's MeetingChatSettings) and saved as Teams saves it
- [x] #2 Harness test per layout and for the Follow-fallback checkbox's save; red-drilled
- [x] #3 Checked live against Teams 26334 on a test account: the same card and the same saved values
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Engine: meeting_chat_card(&RsvpSettings) -> MeetingChatCard (settings-app's rR/rM: checkboxes with notifications && v2, Declined and the Follow fallback by their flags; else two dropdowns with rsvpBasedDropdowns; else one with notifications; else none); meeting_chat_card_json(card, chatSettings) with the eight values as Teams' merge reads them (TASK-0924's MeetingChatSettings). Unit tests per layout and the prod/personal defaults.
2. Desktop: SettingsBackend.meetingChatCardJson(flags overrides for the harness) from #823's rsvp_settings.
3. QML: the Meetings card's rows by layout (one dropdown = meetingChatNotification, replacing the personal branch that read the tentative value); the RSVP v2 checkboxes card with Teams' strings (settings:k9apygxw8 etc.); a change saves all eight values with it (as Teams did in TASK-0924's live check); Follow fallback: one Tentative/Follow box, and a Follow that differs synced once as Teams' useEffect does.
4. Harness --meeting-chat-card-test: each layout by flags, the saves intercepted (nothing reaches Teams), your own card; red drill.
5. Live (read-only): OST's own card against Teams' Settings > Notifications and activity on testpc2 (v1 tenant: two dropdowns, same values).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
ECS defaults (Teams 26334 config chunks, single values per cloud): config-prod enableMeetingChatNotifications, enableRSVPBasedDropdownsForMeetingChatNotificationSettings and enableRSVPBasedMeetingChatNotifications all true; config-life (Teams free / personal) enableMeetingChatNotifications true but the two RSVP-based flags false, so its card is the single meetingChatNotification dropdown. OST's personal branch shows ForTentativeMeetings (also writing ForAcceptedMeetings), from a Teams 26304 observation: check it against 26334 on a personal account. No chunk defines the RSVPv2 flags: v2 only where ECS sets them.

Live check, 2026-12-21 10:22-10:27 UTC (testpc2, OST Test 2, v1 tenant; the build of 2e94ea98, read-only):
- --meeting-chat-card-test: all 8 layouts as expected (two, two without notifications, one, none, four checkboxes, with Declined, Tentative/Follow under the fallback, v2 without notifications: the dropdowns); save-dropdown (all eight values with the change), save-fallback (Tentative and Follow), fallback-sync (once), no-sync-without-fallback: MCC-DONE 0. Pictures in ~/.cache/ost-agents/shell/t0931/shots.
- OST Test 2's own card: the two dropdowns, Unmute / Mute until I join or send a message; Teams 26334's Settings > Notifications and activity (read over CDP, clicks only): the same two labels and values. SAME card.
- Cleanup: OST signed out, profile and audio modules gone, Teams' debugging port off, Teams signed in as OST Test 2, Light.
- Codex on #839 (after this run): ECS loading after Settings, checkbox rows recreated on a value change, the harness's interception after the page opened: fixed (rsvpFlagsJson, layout-only row models, interception first); the harness now also checks the rows stay (rows-kept), not yet run live.

Codex on #839 (3 findings) fixed after the live run: rsvpFlagsJson set again as ECS loads; rows following the layout alone; the harness intercepting saves before the page opens. CI tests for each (coordinator, no live re-run): tst_meeting_chat_card.qml (Space keeps the row, its focus and the rows' model; late rsvpFlagsJson switches the layout) and meeting_chat_card_harness.test.mjs (interception before the page opens), each red-drilled. The card moved to MeetingChatCard.qml for the QML test.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Settings > Notifications and activity > Meetings now shows meeting chat notifications as Teams 26334 does for your RSVP flags (ECS, through #823's rsvp_settings): the RSVP v2 checkboxes (Declined with its flag; Tentative/Follow under the Follow fallback), else the two RSVP dropdowns, else the one meetingChatNotification dropdown (Teams free; OST's old one read the tentative value), else none.

- Engine: meeting_chat_card / meeting_chat_card_json (layout and the eight values as Teams' merge reads them).
- Desktop: SettingsBackend.meetingChatCardJson and rsvpFlagsJson (set again as ECS loads); MeetingChatCard.qml shows the layout, saves all eight values with a change as Teams does, and syncs Follow under the fallback as Teams' card does (only with the flag, when they differ, once per pair, logged).
- Tests: unit tests per layout and the values; tst_meeting_chat_card.qml (rows and focus kept, late flags); meeting_chat_card_harness.test.mjs; harness --meeting-chat-card-test. Red drills for each.
- Live (testpc2, OST Test 2, read-only, build 2e94ea98): the harness passed all 8 layouts and the save checks (MCC-DONE 0); OST's own card matched Teams' Settings (two dropdowns, Unmute / Mute until I join or send a message).
<!-- SECTION:FINAL_SUMMARY:END -->
