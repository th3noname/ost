---
id: TASK-1048
title: >-
  Organization meeting backgrounds under a branding policy, side by side with
  Teams 26334: AllFilters, the order, a required image
status: To Do
assignee: []
created_date: '2026-12-24T02:32:00Z'
updated_date: '2026-12-24T18:40:00Z'
due_date: '2027-01-11'
labels:
  - calls
  - video-effects
  - parity
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Split off from TASK-0778 AC #3 (2026-12-24, coordinator). Teams Premium's organization meeting backgrounds, from the user's meeting branding (customization) policy, checked side by side with Teams 26334 as ost-test2 in the cases not yet seen: the default video filters policy (AllFilters), the policy's image order, and a required image. Teams settings in the test tenant may be changed for tests at any time (2026-12-23); here only per-user policies for test2, never Global unless Teams doesn't take a custom one (then ask the coordinator first).

Built so far:
- TASK-0641: the policy read as Teams reads it (src/api/meeting_branding.rs from_policy: enableMeetingBackgroundImages, meetingBackgroundImages sorted by order, isRequired, AMS images; the Premium licence check), the tiles' order per policy (desktop/qml/video_backgrounds.mjs tiles), only the required images offered (offeredTenant), the selection forced (resolved), the pane's banner (banner: blur or custom), ECS enableTenantMeetingBackgroundImages, enableMandatoryTenantBackground and enableRequiredTenantBackground (desktop/src/video_effects.rs).
- TASK-0721 s52 and s56 (2026-12-21): under NoFilters and BlurOnly test policies, with the 2 organization images, OST matched Teams side by side in the pre-join picker, Camera, the pane and its banner ("Some settings are managed by your organization.").

Set-up: "OST test branding" (made 2026-12-15, assigned directly to ost-test1, 2 and 3) has organization backgrounds on with 2 drawn images (plain slate and teal, 1920x1080), none required. The order and the required image each need a test2-only copy of it with that one change (as test-infra's testinfra/tenant/bp0934.sh and bp-create.ps1 did for test1 in TASK-0934): the old assignment recorded, the revert armed as a systemd timer first, one change at a time, read back after, then reverted and read back. Drawn images only, never third-party pictures or logos. If an image has to be uploaded and the admin centre's AMS upload answers 403 again (2026-12-13: "AMS tenant operation requires an allowlisted HTTPS endpoint and the exact document resource."), try again once; if it still refuses, record the exact answer, its correlation id and whether a role is missing, grant nothing, and take it to the coordinator. Nothing that costs money, no sign-in security, no licences. To read first: whether New-CsTeamsMeetingBackgroundImage or Set-CsTeamsMeetingBrandingPolicy takes a required flag, or only the admin centre sets one.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Under AllFilters the organization's images show where Teams 26334 shows them (pre-join picker, Camera, the pane), in the policy's order, checked side by side as ost-test2
- [ ] #2 With the two images' order swapped in a test2-only copy of the policy, OST and Teams both follow the new order
- [ ] #3 With one image required in a test2-only copy of the policy, OST offers what Teams offers, with Teams' banner and selection, checked side by side
- [ ] #4 Every tenant change is per-user (test2), recorded with its old value, its revert armed as a systemd timer first, then reverted and read back
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Prepared 2026-12-24 (meetx):
- What Teams should show, as OST reads Teams 26334 (desktop/qml/video_backgrounds.mjs):
  - AllFilters: None, Standard blur, Add new; then the selected background, if one is; then the organization's images in the policy's order (stable sort by order, a missing order counts as 0; src/api/meeting_branding.rs from_policy); then Microsoft's; then yours. No banner (banner(): custom only when an image is required, or under a restricted policy).
  - One image required (isRequired in effectivePolicies, and ECS enableRequiredTenantBackground): only the required images are offered (offeredTenant), the selection is forced to one (resolved), and the pane shows 'Some settings are managed by your organization.'
- Tenant tools: Set-CsTeamsMeetingBrandingPolicy can't add or remove background images (admin centre only, per Microsoft's reference, updated 2026-10-28); -MeetingBackgroundImages takes the list read from Get-CsTeamsMeetingBrandingPolicy, as bp-create.ps1 copied it for TASK-0934. So the order swap is likely the copy's image objects with their Order changed. Whether a required flag can be set that way needs a read-only Get-Member of those objects first; if not, the admin centre sets it on the test2-only copy.
- Images: the policy's existing drawn slate and teal; nothing new to upload unless a third image is needed.

Side by side, 2026-12-24 18:20–18:38 UTC (meetx; Teams desktop 26334 on testpc2 as ost-test2, camera the OBS test pattern; OST pinned harness build in linuxlt:~/b/meetx-0778 (sha256 62a07ecb…), camera the drawn PipeWire pattern meetx-s1800cam):
- #1 where: pre-join picker, Teams: None, Standard blur, Decorate, ost-test-bg-slate, ost-test-bg-teal, Animated feeling dreamy 2 (then Filters). OST: None, Standard blur, Decorate, teal, slate, Animated feeling dreamy 2. Pane, Teams: None, Standard blur, Decorate, Add new, slate, teal, Microsoft's…; OST: the same places (Add new, teal, slate, Microsoft's). Screens ~/.cache/ost-agents/meetx/s1800/o/t1048-prejoin2.png, t1048-pane.png; Teams' lists t1048-teams-prejoin-list.txt, t1048-teams-pane-list.txt. The in-call Camera ▾ flyout not checked yet.
- #1/#2 order: the two differ only in order, and it's Teams' data: Teams' local policy cache (localStorage tmp.react-web-client.policy-cache, calling.teamsMeetingBrandingPolicy) holds slate (no order) then teal (order 1), the source policy's, 10.5 h after test2 got the order-swapped copy (teal 0, slate 1) at 08:01 UTC. OST reads /beta/users/effectivePolicies fresh and gets the copy. Teams didn't re-read policies on three restarts (no request carried the branding policy; checked by name only), and with that cache key removed it put the same old list back. So each follows the order it has; the swapped order can't be compared side by side until Teams' copy refreshes. #1 and #2 stay open.
- #3, OST side only (Teams on testpc2 is test2; test3 has the required copy): OST as ost-test3 offers only the teal image, selected, in the picker and the pane, with "Some settings are managed by your organization." (t1048-required.png). Teams' side for test3 still to do.
<!-- SECTION:NOTES:END -->
