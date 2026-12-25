---
id: TASK-0721
title: >-
  Video effects policy follow-ups as Teams: NoFilters hides the effects button,
  green screen and uploads gated
status: Done
assignee:
  - '@claude'
created_date: '2026-12-12T01:51:00Z'
updated_date: '2026-12-21T12:43:00Z'
labels:
  - parity
  - desktop
  - calls
  - polish
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up to TASK-0641 (#410), from the meeting-extras agent's notes, verified against Teams 26304's code on testpc1 (2026-12-12):
- The pre-join and call bar Background effects button (w2 in ef8519e7b3156650) shows only with ECS Calling enableVideoBackground and either a policy other than NoFilters or organization images (tenantVideoBackgroundImages). The quick picker's backgrounds part follows the same rule (shouldShowBackgroundsPart).
- Green screen settings (useShouldShowGreenScreenSetting, 328a9de40da2ff63) need customVideoBackgroundsFilterByPolicy set to neither NoFilters nor BlurOnly.
- Add new (_getBackgroundsOperationItemsMetaDataBasedOnPolicy) also needs ECS Calling enableVideoBackgroundUserUpload. Animated backgrounds need AllFilters or BlurAndDefaultBackgrounds.
- The pre-join pane reads the same VideoEffectsState policy (check it live).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The Background effects buttons (pre-join, call bar, video flyout) and the quick pickers' backgrounds part follow Teams' NoFilters rule (shown with organization images)
- [x] #2 Green screen settings show only when Teams shows them (policy neither NoFilters nor BlurOnly)
- [x] #3 Add new needs ECS enableVideoBackgroundUserUpload as Teams; animated backgrounds follow the policy
- [x] #4 Unit tests for the rules; checked against Teams desktop
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- 2026-12-21, rules re-read from Teams 26334.1703.5459.7547's code (its hashed assets, kept local; only the rules are used):
  - The quick pickers' Backgrounds part (shouldShowBackgroundsPart, 540246): policy not NoFilters, or the organization's images. Those count only while ECS enableMandatoryTenantBackground is on.
  - The pre-join effects button (calling-app wh): with video extensibility (OST's Custom Filters) it is "Video effects", whatever the policy. Only the "Background filters" fallback (no extensibility, no auto adjust) needs enableVideoBackground and a policy other than NoFilters or organization images.
  - The call bar's button (unified-bar oq/oU) and the pane's title and tabs (video-effects-and-settings-panel 513320 T): "Video effects and settings" with enableVideoBackground and a policy other than NoFilters, or organization images, or extensibility. Otherwise "Video settings" ("Video settings and avatar" with avatars), with no Video effects tab, opening on Settings.
  - Green screen (useShouldShowGreenScreenSetting, 451822 and settings-app): needs a policy set and neither NoFilters nor BlurOnly, plus the preference (Calling enableGreenScreenVideoEffectPreference, on for desktop; or Host's key). It shows on desktop whatever the camera (disableToggleOnVideoEffectIncapable).
  - Add new (_getBackgroundsOperationItemsMetaDataBasedOnPolicy): not in a quick picker, policy AllFilters or unset, ECS enableVideoBackgroundUserUpload (on for desktop).
  - Animated backgrounds are Microsoft's images: shown under AllFilters and BlurAndDefaultBackgrounds, which OST's tiles already follow. Teams also drops them below 2 CPUs or 4 GB of browser-reported memory (useIsAnimatedBackgroundCompatible). OST doesn't apply that device check (outside this task).
  - Prod defaults: enableVideoBackground true, enableMandatoryTenantBackground true, enableDecorateMeetingBackground false.
- Implemented:
  - video_backgrounds.mjs: backgroundsPart, effectsOn, greenScreen, addNew, with unit tests (12/12; red-drilled).
  - CallBackend::video_background_policy: also returns policySet, videoBackground, userUpload, greenScreenPref, extensibility and tenantCount. It registers for the ECS-loaded refresh, so the call bar and Settings have the policy before any picker opens. That refresh only re-reads the policy until a picker has loaded backgrounds, so nothing more loads at start.
  - Wired in PreJoin's picker, VideoFlyout, VideoEffectsPane (title, tabs, Green screen settings), CallWindow (the button's name) and SettingsView (the Green Screen row and its colour preview).

- Found while reading Teams 26334's policy-backed settings (async-entry's setting map): customVideoBackgroundsFilterByPolicy is meetingPolicy.videoFiltersMode, not an ECS key. OST read it only from ECS, so a real meeting policy's VideoFiltersMode never reached OST (it showed AllFilters).
  - Now meeting_gates_of returns videoFiltersMode, and the settings load hands it to video_effects::set_filters_policy, which tells the views to re-read the policy. ECS' key is used only where the policy has none.
  - In the same map, enableMandatoryBackgroundPolicy is teamsMeetingBrandingPolicy.requireBackgroundEffect. OST still reads it from ECS. That's outside this task's criteria; it's left for a follow-up.

- 2026-12-21 live checks under the test-only meeting policy "OST-TEST VideoFiltersMode" (test-infra granted it to ost-test2 only at 07:37:59 UTC: a copy of Global with only VideoFiltersMode changed, Global untouched, systemd revert at 13:35). Teams 26334.1703.5459.7547; OST #827's harness at bde2de6db.
  - s49 (08:05, OST only): the policy reached OST at the first read. mt.callingPolicy.videoFiltersMode was NoFilters (the cached meeting policy too), while ECS' customVideoBackgroundsFilterByPolicy was empty, so reading only ECS would have missed it. The effects state followed: Green Screen and Add new hidden. The organization has 2 meeting backgrounds (tenantCount 2).
  - s52 (09:45-10:20, side by side; a test-only Meet now made by OST test2 and joined by Teams test2 and OST test2; testpc2's camera on its test pattern). OST and Teams matched:
    - pre-join picker: Backgrounds with None and the 2 organization images, no Blur; Filters and More video effects. OST's state matched; its picker said "turn on camera" because WSL has no camera.
    - Camera ▾: None and the 2 images, no Blur.
    - the pane: "Video effects and settings", the "Some settings are managed by your organization." banner, None and the 2 images, no Blur, no Add new, no Green screen settings.
    - the call's button: "Video effects and settings", because the organization images and filters count.
    - Green Screen: in neither Teams' Settings ▸ Devices nor its pane's Settings tab; hidden in OST.
    - Cleanup: chat hidden, OST stopped, CDP off, Teams Light and signed in, testpc2 restored and muted.
  - Differences outside this task, each filed as its own backlog task: the banner's dismiss button and border; the pane's empty Frames thumbnails.

- 2026-12-21, BlurOnly (test-infra switched the test policy to BlurOnly at 09:56:13 UTC):
  - s53 (10:50, OST only): BlurOnly reached OST at the first read; ECS' key was still empty.
  - s56 (12:30-13:05, side by side, the same set-up as s52):
    - Teams desktop first served its cached policies: its IndexedDB policies store still read AllFilters (refresh every 2-4 h), while OST read BlurOnly fresh from the service. So Teams' first pane showed AllFilters' tiles (Add new, Microsoft's backgrounds) and Decorate.
    - That store was cleared (Teams fetches it again), and Teams restarted with CDP. It then read BlurOnly, and the comparison was redone with Teams rejoined as an added device.
  - With BlurOnly in both apps, OST and Teams matched:
    - pre-join picker and Camera ▾: None, Standard blur and the organization's 2 images, with no Decorate and no Add new;
    - the pane: "Video effects and settings", the "Some settings are managed by your organization." banner, None, Standard blur and the 2 images, with no Add new, no Microsoft backgrounds and no Green screen settings;
    - Green Screen: in neither Teams' Settings ▸ Devices nor its pane's Settings tab, and hidden in OST;
    - the call's button: "Video effects and settings".
  - Under Teams' stale AllFilters, test2 had a Decorate tile (style-my-room-entry-button). That bears on the Decorate task (noted there).
- What was checked only by unit tests, not live: the "Video settings" name for a call without any effects, and Add new's ECS enableVideoBackgroundUserUpload gate. With Custom Filters on (this tenant) Teams keeps "Video effects and settings", and ECS can't be changed for the test accounts.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
OST's video effects follow the organization's video filters policy where Teams 26334.1703.5459.7547 does. The policy now comes from where Teams reads it.

- The policy: Teams' customVideoBackgroundsFilterByPolicy is the policy-backed setting meetingPolicy.videoFiltersMode, not ECS. OST read only ECS, so a real NoFilters or BlurOnly policy never reached it. Now the settings load passes the meeting policy's videoFiltersMode to the effects (video_effects::set_filters_policy), and ECS' key is used only where the policy has none.
- The quick pickers' Backgrounds part (pre-join, Camera ▾) is left out under NoFilters unless the organization has images.
- Green Screen (Settings ▸ Devices, the pane's link) shows only under a policy that is neither NoFilters nor BlurOnly. The backend also stops applying a Green Screen turned on earlier while it's hidden.
- Add new needs ECS enableVideoBackgroundUserUpload as well as AllFilters. Animated backgrounds are Microsoft's, so they follow the tiles.
- A call without any effects names the button and pane "Video settings", with no Video effects tab.

Checked live with a test-only meeting policy on ost-test2 (test-infra; Global untouched; reverted after):
- NoFilters and BlurOnly each reached OST at the first read.
- In each, OST matched Teams desktop side by side: pre-join picker, Camera ▾, the pane and its banner, Green Screen, and the call's button.
- Teams had served a stale cached AllFilters until its policies cache was refreshed, while OST read the service fresh.

Unit tests only, not live: the "Video settings" name (needs no effects app; this tenant has Custom Filters) and the ECS upload gate (ECS can't be changed for test accounts).

Tests: video_backgrounds.test.mjs (5 new cases, red-drilled), the green screen rule in video_effects (Rust), meeting_gates_of's videoFiltersMode.
<!-- SECTION:FINAL_SUMMARY:END -->
