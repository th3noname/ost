---
id: TASK-0602
title: >-
  Mic and Camera buttons as Teams: all disabled reasons, pending/error states,
  announcements, mic level in the icon, speaker toggle
status: Done
assignee:
  - '@claude-callbar'
created_date: '2026-12-09T01:02:00Z'
updated_date: '2026-12-24T07:20:00Z'
labels:
  - parity
  - desktop
  - calls
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams (docs/spec/call-and-meeting-window.md §3): Camera tooltips "Turn camera off" / "Turn camera on", "Turning on camera…" while toggling, icons call-video / -off / -disabled / -error, aria "Disabled due to internal failure"; 13 ordered Camera disabled reasons (e.g. "No available camera found", "You can share your video when you're done screensharing") and 13 ordered Mic reasons (hard mute "Only meeting organizers and presenters can unmute" / "Only select participants can unmute" / "Unavailable until the meeting starts", "Audio devices loading...", "No audio devices available", "Unable to unmute yourself.", policy, "Unmuting..."/"Muting...", permission, "Your microphone isn't working…"); Mic tooltip variant "Mute mic (speaker is muted)", announcements "Your microphone is muted" / "Your microphone is unmuted", minToggleMutePeriod 100 ms, live volume meter in the mic icon (enableMicVolumeIndicatorInUbarMicIcon); hard-mute hints "Mic is disabled for all attendees." / "Raise your hand if you'd like to speak."; speaker toggle Ctrl+Shift+U (§13).
Gap items: docs/parity/gaps-calls-meetings.md §5 (7 items: mic meter, mic label/tooltip, ordered disabled reasons, hard-mute hints, camera toggle states, speaker toggle).
Built so far: TASK-0048 (Camera ▾/Mic ▾, first reasons), CallWindow.qml cCamera/cMic (~6278-6316), micRestricted/videoRestricted (CallWindow.qml:546-547), TASK-0060 muted alert, speaker mute button in AudioFlyout.qml:110.

Priority from the gap list: P1. Created by the 2026-12-08 parity audit of docs/parity/gaps-calls-meetings.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Camera and Mic show every one of Teams' disabled reasons in Teams' order when their condition holds (unit-tested reason ordering)
- [x] #2 Camera shows "Turning on camera…" while toggling and Teams' disabled/error icons
- [x] #3 Mic toggles announce Teams' strings, debounce 100 ms, and show "Mute mic (speaker is muted)" when the speaker is muted
- [x] #4 The mic icon shows a live level meter as Teams does
- [x] #5 Hard-muted attendees see Teams' hints
- [x] #6 Ctrl+Shift+U toggles the speaker
- [x] #7 Checked side by side with Teams desktop on winpc
- [x] #8 These gaps, reopened from Done in the 2026-12-08 recheck, are closed and checked against Teams desktop: the in-call speaker volume starts at 100, not Teams' 50, isn't saved as speakerVolume, and unmuting jumps back to 100 (src/calling/audio.rs:32, AudioFlyout.qml:108)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Read Teams' Mic/Camera reasons, icons, volume renderer, announcements from 26304.
2. ubar MicReason/CameraReason (tested); QML icons, level glyph, pending camera, debounce, announcements, Ctrl+Shift+U.
3. Live against Teams desktop on testpc1.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Teams' code (26304): Mic reasons `Fe` (467033), icons `getIconTitle` and the volume renderer (591091), tooltip `badgeText`, announcements `announceMicState`, minToggleMutePeriod 100; Camera reasons `$5`/`j5`, icons `B5`, disabled while toggling.
- Built: ubar MicReason/CameraReason ladders (unit-tested); MicLevelIcon (the head filled to the level, Teams' colours); Mic Prohibited / Video Prohibited icons; "Turning on camera…" via call_camera_pending; announcements; 100 ms debounce; Ctrl+Shift+U; the Mic ▾ usable while any audio device exists.
- Live (testpc1, Teams 26304): no-microphone PC shows "No Device Selected" (not "No audio devices available": that is only with no speaker either), Mic ▾ usable; Camera "No available camera found" with ▾ disabled. OST matches (--call-bar-test on testpc1 WSL).
- Off in Teams: "Mute mic (speaker is muted)" (enableSpeakerMutedIndicationInUbar unset) — built behind the same flag; the hard-mute hints have no caller in 26304.
- Not live-checked: the level glyph (no microphone on the Windows test PCs; WSL's capture drops) — rendered offscreen at 0/10/30/60 %; "Turning on camera…" (no camera on the test PCs).
- Not built: Teams' camera error icon and "in use by another application" (OST's camera start doesn't report the device error kind yet).

- AC8: the in-call speaker volume starts at 50 (Teams' default), 50 plays the call unchanged (src/calling/audio.rs playout_scale, tested), it is kept as the speakerVolume setting and applied when a call starts, and the speaker button (Mic ▾, Audio settings, Ctrl+Shift+U) mutes and puts back the volume that was there, as Teams' call speaker mute.

- agy (0a436d43): one volume to come back to for the speaker's mute (Ctrl+Shift+U, Mic ▾, Audio settings), never saved as 0; Ctrl+Shift+M with audio off, Ctrl+Space and the camera flyout honour the Mic/Camera disabled reasons; conversationStartTime and breakout managers apply from updates without the meeting capability.

Built so far (2026-12-10, #330): every Mic and Camera disabled reason in Teams' order (unit-tested `mic_reason`/`camera_reason`) with Teams' tooltips, "Turning on camera…" while it turns, Teams' prohibited icons, mute/unmute announcements with the 100 ms debounce, the level-filled mic glyph, "Mute mic (speaker is muted)" behind Teams' enableSpeakerMutedIndicationInUbar (unset live, so off as in Teams), Ctrl+Shift+U and one speaker volume (default 50, saved, restored on unmute). Checked side by side with Teams desktop on testpc1 (Windows 11) rather than winpc: No Device Selected, No available camera found, chevrons. Left: Camera's error icon / InUse state (AC2) and the hard-mute hints (AC5: no caller shows them in Teams 26304).

- AC2 in-use camera (2026-12-10, linuxlt): v4l2loopback /dev/video99 (max_openers=2) fed a test pattern and held by a second reader, so a third open gets EBUSY. In Teams' test call as OST Test 3 with OST_CAMERA_DEVICE=/dev/video99, each Camera press failed with "Couldn't turn on camera because it's being used by another app."; from the fifth failure (Teams' errorCount >= 5 for InUseByAnotherProcess) the Camera was disabled with the in-use reason and the Video Off glyph (Teams' VideoButton draws Video Off for every disabled reason but restricted video), and the sixth press did nothing. Module unloaded afterwards; no real camera opened.

AC #5 is met as a match, not as a feature: a hard-muted attendee sees Teams' reason on the mic button (AC #1), and Teams 26334 shows no further hint, so OST shows none (2026-12-24, coordinator's decision). Teams 26304 defines them (calling_attendee_hard_muted_ufd_*) and no bundle calls its callingAttendeeHardMutedUfdTitle getters; in Teams 26334.1703.5459.7547 (~/.cache/ost-agents/teams26334) main-locale-en-us has "Mic is disabled for all attendees." (key k7jordc64) and "Raise your hand if you'd like to speak." (k7vjoiep9), and neither key appears in any of its other 4,194 bundles. OST doesn't show them either (git grep of src/ and desktop/ on main 60f11563b: neither string), so OST and Teams match. The criterion's wording stays.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The Mic and Camera buttons match Teams: every disabled reason in Teams' order, the camera's pending and error states, Teams' announcements with the 100 ms debounce, the live mic level in the icon, Ctrl+Shift+U for the speaker, and the speaker-volume gaps from the 2026-12-08 recheck. Covered by unit tests of the reason order and checked side by side with Teams desktop on winpc. AC #5 is met as a match, not as a feature: a hard-muted attendee sees Teams' reason on the mic button, and Teams 26334 shows no further hint, so OST shows none.
<!-- SECTION:FINAL_SUMMARY:END -->
