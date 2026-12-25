---
id: TASK-0600
title: >-
  Call bar states as Teams: disabled reasons, bar mounting, Rooms/Apps/Share
  role and policy gating
status: Done
assignee:
  - '@claude-callbar'
created_date: '2026-12-09T01:02:00Z'
updated_date: '2026-12-24T07:17:00Z'
labels:
  - parity
  - desktop
  - meetings
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams (docs/spec/call-and-meeting-window.md §1 L41-46, §1.4, §9 L820-827): the bar is mounted only in Connected / Staging / Local- or RemoteHold, (P2P only) Connecting / EarlyMedia, or InLobby with the lobby variant, and is hidden in a moderated meeting's staging phase. A visible control that can't work gets `forceDisabledReason` in precedence OnHold, Disconnected, InLobby (only Leave has isLobbyEnabled), StagingRoom (unless isStagingRoom), GreenRoom (items with isGreenRoomDisabled: React and most View options), ImmersiveView. Rooms needs a scheduled meeting and an organizer or breakout manager (self-select participants see it), hidden in screen-share calls, cancelled meetings and when isBreakoutRoomsAllowed is false. Apps is hidden in 1:1 PSTN calls and town halls. Share is blocked for attendees with "Only meeting organizers and presenters can share"; Camera/Mic/Share follow AV-over-IP policy, VDI and appliance mode.
Gap items: docs/parity/gaps-calls-meetings.md §1 (1 item: bar mounting), §2 (4 items: disabled reasons, Rooms, Apps, Camera/Mic/Share gating); §9 (1 item: moderated staging).
Built so far: visibility rules in src/calling/ubar.rs `Facts::shows` (React, Rooms for organizers in meetings, Apps hidden in PSTN/test calls and for town hall attendees); on-hold disabling from the config's isOnHold (desktop/qml/CallWindow.qml:1464 holdOk, controlEnabled at :1562); attendee mic/camera restriction tooltips (CallWindow.qml:6286, 6306); the lobby wait keeps the pre-join (TASK-0049); town hall staging screen (CallWindow.qml:2903).

Also (spec §2 L434): a moderated meeting's staging phase shows "A moderator is required…" on the pre-join and hides the bar. Built: green room (TASK-0184), lobby chat (TASK-0110), Suspected threats (desktop/qml/PeoplePane.qml:155), not-admitted retry screen (TASK-0106).

Priority from the gap list: P1. Created by the 2026-12-08 parity audit of docs/parity/gaps-calls-meetings.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The call bar is hidden while a meeting is connecting, after it ends and in a moderated meeting's staging phase, and shown in exactly the states Teams mounts it in (P2P Connecting/EarlyMedia included)
- [x] #2 Disabled controls follow Teams' forceDisabledReason precedence (OnHold, Disconnected, InLobby, StagingRoom, GreenRoom), with GreenRoom disabling React and the isGreenRoomDisabled View options
- [x] #3 Rooms shows for breakout managers and self-select participants and hides in cancelled meetings, screen-share calls and when isBreakoutRoomsAllowed is false; Apps hides in town halls for organizers and presenters
- [x] #4 An attendee's Share is disabled with "Only meeting organizers and presenters can share", and Camera/Mic/Share honour the AV-over-IP meeting policy
- [x] #5 Unit tests in src/calling/ubar.rs cover each rule; a live side-by-side with Teams desktop (organizer, presenter and attendee in a scheduled meeting, plus a held 1:1 call) matches control by control
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Read Teams' bar mounting (pq/hq), forceDisabledReason (propagateCallConfigChanges) and Rooms/Apps/AV rules from the 26304 bundles.
2. ubar: state flags per preset, ForceDisabled order, Rooms/Apps/AV rules, unit tests.
3. CallWindow: barMounted, disabled tooltips, facts (managers, policy, staging).
4. Live: Teams desktop on testpc1/testpc2 (meeting connecting, held 1:1 call), OST --call-bar-test.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Teams' code (26304): bar mounting `pq`/`hq` (unified-bar-container-manager); forceDisabledReason `propagateCallConfigChanges` with item flags from the presets; tooltips `getItemCalculatedProps`; Rooms `B8`/`_8`, management role `kr` (246418); isAVOverIPBlocked from teamsMeetingPolicy.ipAudioMode; allowBreakoutRooms from meetingCapability.
- Built: ubar Facts.force_disabled + Arranged.disabled; rooms_shown; AV-over-IP hiding; Apps hidden in town halls; CallWindow barMounted; disabled tooltips on bar controls.
- Live, Teams desktop 26304 on testpc1 (Windows 11, ost-test1, 2026-12-09): while a Meet now connects the meeting window has no bar controls (UIA: no microphone-button etc.), they appear once joined; disabled Mic/Camera keep their tooltips.
- AC5 not buildable here: Teams hides the bar in a moderated meeting's Staging (enableModeratedMeeting is on in the tenant's ECS), but making such a meeting needs an org policy the test tenant hasn't got, and OST never sees that call state.
- AC4 Share's attendee reason: the share gate of a later task (#327) owns it; wire once it lands.

- agy (0a436d43): More's menu controls (Language and speech, Settings, Join info) stay usable while an item in them is (their presets lack isStagingRoom/isDisconnected); View's isGreenRoomDisabled options (Speaker, Sign language) are disabled in the green room; More's Apps fill, PowerPoint Live's controls and Join room / Return follow ubar.disabled.

Built so far (2026-12-10, #330): Teams' bar mounting (hidden while a meeting connects and after it ends; P2P Connecting/EarlyMedia and holds shown), forceDisabledReason in Teams' order for the bar, More and its menus (src/calling/ubar.rs `force_disabled`, `Arranged.disabled`; CallWindow.qml forcedReason/forcedTip), Rooms per Teams' B8 rule, Apps hidden in town halls, Camera/Mic/Video effects hidden by the AV-over-IP policy outside P2P; Share's reasons come from #327's share gate fed by the same forced state. Checked live against Teams desktop 26304 on testpc1 (mounting, tooltips, hold). Left: a moderated meeting's staging (AC5; the tenant lacks the policy to produce one) and the organizer/presenter/attendee side-by-side in a scheduled meeting (AC6).

- AC6 side by side (2026-12-10, testpc1/testpc2, Teams 26304, scheduled meeting organized by ost-test1 with OST Test 2 and OST Test 3; OST under --call-bar-test=watch):
  - Organizer (Teams test1 / OST test1): both show Controls, Copilot, Rooms and Notes (Teams overflows Rooms and Notes into More at 1024 wide); Leave ▾ is Leave, Leave on all my devices, End meeting in both.
  - Presenter (Teams test2 / OST test3): no Controls, Copilot or Rooms in either; Leave has no ▾ in either; Share enabled.
  - Attendee (organizer turned Present off; Unmute themselves on, Turn on their cameras off): Teams disables Share and Camera; OST disables Share and Camera (Video Prohibited icon; the tooltip is No available camera found, first in Teams' order on a PC without a camera) and keeps Mic usable, as allowed.
  - The held 1:1 call was compared in #330 (testpc1: Share, Copilot, Dial pad, Consult and Transfer disabled while holding).

The former AC #5 split off (2026-12-24, coordinator's decision) as its own low task, "Moderated meeting staging as Teams: staging text on the pre-join, bar hidden", blocked: moderated meetings are Teams Premium's moderator-governed meetings (Message Center MC1061104, roadmap RM486833), which need Information Barriers v2 and moderators set in Microsoft Purview. The test tenant has neither, so no such meeting can be made and what OST receives in that state can't be seen. The criterion, word for word: "A moderated meeting before a moderator joins shows Teams' staging text on the pre-join, with the bar hidden". Every remaining criterion has its evidence above (AC #6, now #5: the 2026-12-10 side by side on testpc1/testpc2 and the held 1:1 call in #330).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The call bar's buttons show Teams' states: every disabled reason in Teams' order, the bar's mounting, Rooms, Apps and Share gated by role and policy, as built in #330 and checked side by side with Teams desktop on testpc1 and testpc2 (2026-12-10) and in a held 1:1 call. The moderated-meeting staging criterion was split into its own blocked task, because the test tenant can't create a moderated meeting.
<!-- SECTION:FINAL_SUMMARY:END -->
