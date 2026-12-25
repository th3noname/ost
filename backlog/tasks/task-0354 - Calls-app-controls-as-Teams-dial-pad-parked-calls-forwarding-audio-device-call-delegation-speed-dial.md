---
id: TASK-0354
title: >-
  Calls app controls as Teams: dial pad, parked calls, forwarding, audio device,
  call delegation, speed dial
status: In Progress
assignee:
  - '@claude-task-0354'
created_date: '2026-11-27T17:31:00Z'
updated_date: '2026-12-24T06:25:00Z'
labels: []
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the 2026-11-27 parity audit (scope B), which compared Teams desktop on winpc (ost-test1, read over CDP) with OST main 7d1c3a38 on linuxlt. Each acceptance criterion is one verified gap. The full entry for each (what Teams does, what OST does, severity, evidence) is in /home/randy/.local/share/ost-remaining/audit/auditB.md, under its B-number, with screenshots in audit/shots-B/ (t-* Teams, o-* OST).

Built so far: B-02..B-05 and B-10 are done and checked live. For B-01, the dial pad, number entry and the dial-out call are built and reach Microsoft, which answers 403 "No viable path" because ost-test1 has no phone number until Microsoft's KYC review clears. A connected PSTN call is the only part left.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 B-01: Calls app: dial pad and number entry for Teams Phone users, as Teams desktop does it, checked side by side
- [x] #2 B-02: Calls app: "Parked calls" button under the dial pad, as Teams desktop does it, checked side by side
- [x] #3 B-03: Calls app: call forwarding quick menu ("Don't forward ▾"), as Teams desktop does it, checked side by side
- [x] #4 B-04: Calls app: audio device button ("Custom Setup ▾" with Device settings), as Teams desktop does it, checked side by side
- [x] #5 B-05: Calls app: Intelligent call delegation banner and onboarding pane, as Teams desktop does it, checked side by side
- [x] #6 B-10: Calls app: speed dial empty-state illustration, as Teams desktop does it, checked side by side
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Research Teams 26304 bundles (DialpadContainer, CallForwardingSettings, AudioDeviceSettings, PA onboarding/banner, Nova speed dial) for gating, strings and behaviour; measure the audit screenshots at 1x.
2. Backend: calling policy adds pstn/park/forwarding (Teams callingSupportService checks); PSTN dial-out call (Placement::Phone, outgoing::call_phone); PipeWire audio device groups; Copilot licence flag for PA eligibility.
3. QML: CallsDialPane (picker, keypad, Call, Parked calls, forwarding menu, device menu), PaPane (banner pane: splash, Voice, Exemptions, Review, done, summary), speed dial illustration; drop the header ··· menu.
4. Unit tests, build on a build box, live side-by-side on linuxlt vs Teams.
5. PR, CI, Codex.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Research (Teams 26304 bundles on testpc1): dial pad shows when callingSupportService.isPSTNCallingAllowed (allowPrivateCalling, isSfbCloud, isEvEnabled, Online pstnType or own trunk); placeholder dialpad_placeholder vs _no_pstn; keys append to the picker, holding 0 for 1 s types +; Call is enabled with someone picked or any text, text-only dials 4:<number>. Parked calls (UnparkCallButtonRenderer) needs CallParkEnabled (teamsCallParkPolicy.allowCallPark) and EV. Forwarding quick menu (non-enhanced, ECS default): header Forwarding, Don't forward / Forward to voicemail / call group / delegates / Forward to <favourite>, More Settings -> Settings > Calls; hidden when isForwardingAllowed is false or Intelligent call delegation is on. Audio device menu: Audio Devices header, paired mic+speaker devices, Custom Setup (checked) when mic and speaker are on different devices, Device settings. PA banner when isUserPAEligible (ECS enablePersonalAttendant, Copilot licence, policy); onboarding splash/Voice/Exemptions/Review/confirm. Speed dial empty state: evergreen avatar-add-multiple illustration, 20rem tall.
- Teams desktop on winpc/testpc1/testpc2 was in use by other agents (CDP sessions open), so measurements come from the audit's 1x screenshots of Teams and the bundle code.

- Live on linuxlt (ost-test1, profile t354, build 92b294c0, rebased on a later task), --calls-app-test captures: policy pstn/park/forwarding/ev true (matches Teams showing the dial pad and Parked calls); keypad typed "425" into "Type a name or number" and Call enabled; Parked calls opened Pick up a parked call; forwarding menu Forwarding / Don't forward (checked) / Forward to voicemail / More Settings; device menu Audio Devices / PC Mic and Speakers / Custom Setup (checked, the virtual test mic is on another card) / Device settings; banner "Intelligent call delegation · Requires setup" (eligible: ECS, Copilot licence, policy EnabledUserOverride) toggles the pane: splash, Voice, Exemptions, Review settings (nothing saved: no Continue/Enable pressed); speed dial empty state with Teams' avatar-add-multiple illustration. Microphone: every OST stream on ost_t354_mic, watcher saw no alsa_input stream.
- Teams side: dial pane, banner and badge measured read-only over CDP on winpc (Calls page, 1x CSS px); menus from the audit screenshots and bundle code (winpc/testpc Teams were in use by other agents, so no clicks there).
- Dial-out: Call with "8055550100" (the coordinator-approved test number) placed a 1:1 call to 4:+18055550100, shown as "+1 805-555-0100"; Microsoft answered "Get Outbound routing - No viable path (403)" because ost-test1 has no phone number yet (KYC pending). A connected PSTN call is unverified.
- Fixed during live checks: a menu heading rendered "true"; the delegation banner binding stopped at an ECS lookup and never re-evaluated; a fractional font size broke the pane.
- Not changed on the account: forwarding, delegation and the delegation settings were only read (menus opened, nothing picked).

- Codex fixes (PR #104, 2026-11-29): (1) dial pad without PSTN: Teams 26304 (287061 bundle) enables Call on picked || typed whatever the policy (zl) and sends the typed text to startPstnCall as a 4: id (Fl/Ll) with no policy check, so OST keeps that and says so in CallsDialPane. (2) Exemptions' Continue saves every VIP add/remove first (button 'Saving your settings'), keeps the edits, goes to Review only when all succeeded, else shows pa_onboarding_save_error and stays, as Teams' bypass step does; list edit results now carry list, mri and a count. (3) The Calls pop-out forwards openSettings through openInMain('settings') to the main window's Settings. Live on linuxlt (ost-test1, profile t354, GitHub build e6b0cf1e): --calls-app-test VIP save failure kept the VIP and showed the error, a later success went to Review (results handed in, nothing saved to the account); the pop-out's Device settings opened Settings > Devices in the main window.

- 2026-12-05 (@limits0550): Known limit, blocked outside our control: AC #1's connected PSTN call waits on ost-test1's phone number, which is pending Microsoft's identity (KYC) check; the dial-out reaches Microsoft and gets 403 "No viable path". Documented in CHANGELOG [Unreleased] Known limits and docs/help/calls-and-devices/make-a-call.md.
- (Here the test line's number is written as the reserved example 805-555-0100, digit for digit in each form; the real number stays out of the repository.)
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The Calls app's controls as Teams 26304 draws them for a Teams Phone user.

Changes:
- Calling policy: Teams' callingSupportService checks (isPSTNCallingAllowed from allowPrivateCalling, isSfbCloud, isEvEnabled and the trunk; CallParkEnabled; isForwardingAllowed) from the effective policies and voice aggregates.
- Dial pad (CallsDialPane): "Type a name or number", the 12-key keypad (hold 0 for +), Call enabled with someone picked or any text; typed text dials the dial-plan-normalized 4: number (outgoing::call_phone, Placement::Phone).
- Parked calls button under the dial pad (park policy + EV); the header's ··· menu is gone.
- Forwarding quick menu (Forwarding header, Don't forward, Forward to voicemail, call group, delegates, favourite targets, More Settings), hidden while call delegation is on.
- Audio device menu: PipeWire cards with a mic and speaker as Teams' audio devices (built-in = PC Mic and Speakers), Custom Setup, Device settings.
- Intelligent call delegation banner (ECS + Copilot licence + policy) with its status badge, and its pane (PaPane): splash, Voice, Exemptions, Review settings, done screens and summary.
- Speed dial empty state with Teams' avatar-add-multiple illustration.

Tests: preferences::calls_app_controls_follow_teams_policy_checks, pw_defaults::cards_with_a_mic_and_a_speaker_are_devices, backend::dial_pad_tests; --calls-app-test live on linuxlt.

Unverified: a connected outbound PSTN call (ost-test1 has no phone number yet; the attempt reached Microsoft and got 403 No viable path). AC1 stays open for that.
<!-- SECTION:FINAL_SUMMARY:END -->
