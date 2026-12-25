---
id: TASK-0934
title: >-
  Mandatory blur from the meeting branding policy (requireBackgroundEffect), as
  Teams reads it
status: Done
assignee:
  - '@claude'
created_date: '2026-12-21T04:11:00Z'
updated_date: '2026-12-22T02:47:00Z'
labels:
  - calls
  - video-effects
  - parity
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams 26334.1703.5459.7547 reads its Calling setting enableMandatoryBackgroundPolicy as a policy-backed setting: the user's effective teamsMeetingBrandingPolicy.requireBackgroundEffect (its policy-backed settings map in async-entry, read 2026-12-21). OST reads enableMandatoryBackgroundPolicy as an ECS key (backend_calling.rs video_background_policy mandatoryBlur, video_effects.rs enforcement), so an organization's branding policy that requires a background effect doesn't reach OST: None stays None instead of Blur, and the pane shows no "Your org sets background to Blur" banner. Built so far: the enforcement and the banner exist (TASK-0641, video_backgrounds.mjs applied/banner, video_effects.rs); only the source of the flag is wrong. The branding policy is already fetched for the organization's backgrounds (api::meeting_branding::tenant_backgrounds).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 OST takes mandatory blur from the effective teamsMeetingBrandingPolicy.requireBackgroundEffect (with ECS enableMandatoryBackground), as Teams does, for both the applied background and the banner
- [x] #2 Unit tests for the policy on, off and absent
- [x] #3 Checked live with a test-only branding policy on one test account, through the coordinator (tenant-wide branding settings go to Randy)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Built: teamsMeetingBrandingPolicy is fetched with the meeting policy in the settings load. meeting_gates_of returns requireBackgroundEffect (absent counts as off). video_effects::set_require_background_effect keeps it and re-applies what's enforced. mandatory_blur() is ECS enableMandatoryBackground && the policy's flag, used for both the applied background and the pane's banner. Tests: meeting_gates_of (on, off, absent) and the policy-name net test; 28 preferences tests pass, clippy is clean.
- 2026-12-21, test-only branding policy "OST-TEST RequireBackgroundEffect" on ost-test1 (test-infra: granted at 16:25 as a copy of test1's "OST test branding" with only RequireBackgroundEffect on; reverted at 18:35):
  - s58 (16:55, OST only; a test build of #827 + the banner task + this): the policy reached OST on the first read. mt.callingPolicy.requireBackgroundEffect was true, mandatoryBlur true, the banner read "Your org sets background to Blur unless something else is selected.", and None applied Blur. ECS' enableMandatoryBackgroundPolicy was empty, which confirms that reading it from ECS was the bug. 0 binding loops.
  - s59 (17:05): set up, but nobody was there for the side by side (all agents stopped at the account limit), so Teams desktop wasn't compared. The Meet now link was made but never joined, and its chat was hidden. Teams ended on Light, signed in, with testpc1 muted.
  - Still to do: Teams desktop side by side (AC #3) under a new grant.

- 2026-12-22, s61 (02:25-02:46 UTC, testpc1). Test-infra re-granted "OST-TEST RequireBackgroundEffect" to ost-test1 at 01:50 as an exact copy of "OST test branding" with only RequireBackgroundEffect on, and reverted it after the run.
  - Teams 26334.1703.5459.7547 and a test build of this branch.
  - Teams' cached policies were cleared and Teams restarted first.
  - OST at setup: requireBackgroundEffect true, mandatoryBlur true, the "Your org sets background to Blur unless something else is selected." banner, and None applying Blur.
  - Side by side, Teams and OST matched: in the pre-join picker and the effects pane there is no None tile, Standard blur is selected, and the banner shows.
  - Cleanup: the Meet now chat hidden, Teams restored to Light and signed in, testpc1 muted.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
OST enforces an organization's "require a background effect" (mandatory blur) as Teams 26334.1703.5459.7547 does. It now reads the setting from where Teams reads it.

Teams' enableMandatoryBackgroundPolicy is a policy-backed setting: the meeting branding policy's requireBackgroundEffect, not an ECS key. OST read it from ECS, which never carries it, so mandatory blur never applied.

- The settings load fetches teamsMeetingBrandingPolicy with the meeting policy, and meeting_gates_of returns requireBackgroundEffect (absent counts as off).
- video_effects::set_require_background_effect keeps it and re-applies what's enforced.
- mandatory_blur() is ECS enableMandatoryBackground and that flag, used for both the applied background (None becomes Blur) and the pane's "Your org sets background to Blur…" banner.

Checked live with a test-only branding policy on ost-test1 (test-infra; Global and other accounts untouched; reverted after):
- s58: the policy reached OST on the first read.
- s61: side by side with Teams desktop, no None tile, Standard blur selected, the banner shown, in both apps.

Tests: meeting_gates_of (on, off, absent), the effective-policies request names, the preferences tests (28) and clippy.
<!-- SECTION:FINAL_SUMMARY:END -->
