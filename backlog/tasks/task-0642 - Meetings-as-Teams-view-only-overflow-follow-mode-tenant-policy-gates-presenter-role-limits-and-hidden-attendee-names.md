---
id: TASK-0642
title: >-
  Meetings as Teams: view-only overflow, follow mode, tenant policy gates,
  presenter role limits and hidden attendee names
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-09T01:06:00Z'
updated_date: '2026-12-22T06:01:00Z'
labels:
  - parity
  - desktop
  - meetings
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams: a meeting over capacity admits extra attendees view-only (streamed); follow mode (Following section, Unfollow) for town hall/webinar; the client honours tenant meeting/calling policies (AllowIPVideo, ScreenSharingMode, allowTeamworkReactions, etc.) by hiding or disabling controls (docs/parity/calls.md §27, meetings.md §18, §26, §32; spec call-and-meeting-window.md §1.4).
Gap items: docs/parity/gaps-calls-meetings.md §22 (2 items: webinar/town hall extras, policy gates); §8 (2 items: role limits; hidden attendee names and compliance-recording notice).
Built so far: webinars and town halls (TASK-0184, TASK-0217, TASK-0227), meeting reactions option (src/calling/ubar.rs:865), calling policy reads (src/api/preferences.rs; TASK-0354), recording consent (TASK-0513), E2EE policy (TASK-0146).

Also (docs/parity/meetings.md §8-9; spec §6 L627): LimitPresenterRolePermissions restricts what presenters can do; maskIdentitiesForRole hides attendee names from attendees; a compliance-recording bot shows its notice. Built: co-organizer role and role changes (desktop/qml/CallWindow.qml:558, src/calling/outgoing.rs:839).

Priority from the gap list: P3. Created by the 2026-12-08 parity audit of docs/parity/gaps-calls-meetings.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Joining a full meeting gives Teams' view-only experience
- [ ] #2 Follow mode and Unfollow work as Teams
- [ ] #3 Camera, Share and Reactions are hidden or disabled with Teams' reasons when the tenant policy disallows them
- [ ] #4 Presenters' controls follow LimitPresenterRolePermissions as in Teams
- [ ] #5 With hidden attendee names on, an attendee sees names masked as Teams shows them
- [x] #6 A compliance-recording bot in the call shows Teams' notice
- [ ] #7 Tests cover the policy reads; live comparison with Teams desktop where a test policy can be set
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Teams 26304 research (bundles on testpc2 ~/pp-ta; strings resolved from calling/broadcast locale keys) and what the test tenant can produce (2026-12-11):
- AC #1 view-only overflow: the service alone decides (our endpoint appears in the roster as stream/streamLobby; Teams then calls configureStreamingMode, as OST does for town halls). Full meetings refuse with 413 ("This meeting is full" / "Try contacting the organizer for help."). Capacity is 1000 interactive (300 on Business plans) and the tenant has 4 accounts, so neither can be produced. Built: the full-meeting screen (413, not the lobby's 5807) and the view-only notice ("For this event, attendee mics and cameras are turned off by default.", broadcast:k6yikrufa) on a streamed non-event meeting. Not built: the organizer's View Only Attendees section (participantCounts.overflowAttendees).
- AC #2 follow mode: Teams' follow mode is joining an RSVP'd meeting silently (joinOptions.isFollowMode; Unfollow replaces Leave), gated by ECS enableMeetingFollowMode, false in Teams' prod config. This tenant's ECS reply (OST's cached ecs-test2/ecs-test3.json, TeamsNorthstar) doesn't set it, so Teams desktop doesn't offer it here, and neither does OST: N/A.
- AC #4 presenter limits: meetingCapability.isPresenterCapabilitiesReduced (ECS enablePresenterCapabilitiesReduction, client capability 8192, which OST advertises). It comes from the tenant-wide Set-CsTeamsMeetingConfiguration -LimitPresenterRolePermissions, which is PowerShell only (the MicrosoftTeams module isn't on the test PCs and its sign-in needs Randy's Authenticator) and would change every test account, so not produced. Built with unit tests: Mute all, attendee mic and camera restrictions, Lower all hands, Lower hand and Mute participant hidden for such a presenter.
- AC #5 hidden attendee names: meetingCapability.maskIdentitiesForRole plus details.nonMaskedDisplayName; the strings are "Attendee", "Attendee (You)", "Attendee ({{unmaskedName}})" and the join alerts. A regular meeting's options (meeting_options on a test meeting organized by ost-test2, 24 options) don't include MaskIdentitiesForRole, so it can't be turned on here. Built with unit tests.
- AC #6 compliance recording: detected from a 28: bot endpoint's __platform.recording.compliance {state, targets}. Producing it needs a registered recording bot application plus a CsTeamsComplianceRecordingPolicy, which the tenant doesn't have. Built from fixtures with unit tests: the banner variants (calling_alertComplianceRecording*) and the indicator's "Recording required by org policy for N participants: ...".

- AC #3/#7 absent keys, as Teams 26304 reads them (the middle tier leaves a meeting-policy switch that's off out of the effective policy, seen with OST-TEST-0642 temp on ost-test3): allowIPVideo and allowMeetingReactions are policy settings with no defaultValue read for truth (camera disabled by admin, React off): absent = off. screenSharingMode, ipAudioMode and ipVideoMode come from MeetingPolicySettingsStore whose defaults fill an absent one (EntireScreen, EnabledOutgoingIncoming). The meeting's allowTeamsMeetingReactions is !!value for a work account (absent = off), and on unless false for a personal account in a teams.live.com meeting. isPresenterCapabilitiesReduced and maskIdentitiesForRole: truth, absent = off. The last meeting policy fetched is cached per profile and stands in when a fetch fails; with none ever fetched, the gates are Teams' fallback (video and reactions off, entire screen, IP audio and video on). The pre-join camera switch is off and disabled with Teams' reason when video is off by policy.
- AC #3/#7 live check (2026-12-11/12, Randy-approved test policy "OST-TEST-0642 temp" on ost-test3: Video conferencing off, Screen sharing Single application, Reactions off; created, assigned, unassigned and deleted, read back): OST as ost-test3 in a meeting ost-test3 organized (its AllowTeamsMeetingReactions false) read videoAllowedByPolicy false, screenSharingMode SingleApplication, allowMeetingReactions false; the pre-join camera switch was off and disabled, the bar's Camera disabled with no React, and the share tray's Screen tile dimmed with Window available (--prejoin-review=policy). The Teams desktop side couldn't be signed in as ost-test3 on testpc1 (ost-signin couldn't drive Teams' add-account sign-in), so its evidence is Teams 26304's source: the camera's disabled reason `$5` (`!l` -> calling_video_disabled_by_admin) and the pre-join toggle (`disabled:!u||…`), useMeetingReactionsEnabled (`X!=null?!!re:…!!R`) with 527114 allowMeetingReactions, and ScreenSharingService's isDesktopSharingAvailable (`==="EntireScreen"`) and isAppSharingAvailable (`!=="Disabled"`). The Teams side can be compared next time a test policy is approved.

- 2026-12-13: rebased onto main. The only conflicts were two keep-both hunks: ShareTray's new cameraAvailable next to screenSharingMode, and CallWindow's share tray props.
- Codex fixes. (a) The video policy holds at the backend: a video call starts without the camera, and toggle_camera starts none, so group or meeting video once connected, consent follow-ups and shortcuts are covered. As Teams' chat call button does (944031, _isVideoDisabled true without isVideoAllowedByPolicy), the header's sticky button is the audio call, the menu's Video call is off and Alt+Shift+V does nothing. (b) ScreenSharingMode holds in share_kind, which every share goes through, Main's presentation flows included: windows only for SingleApplication, nothing for Disabled (unit-tested). (c) The recording indicator follows Teams' unified-bar logic: compliance counts as recording, so with the transcript it shows the recording ring; the tooltip rows are the recording's own line, then the compliance label; it shows in one-to-one calls too.

- Codex fixes, second batch (be0fda64 to d8ba2926): a departing compliance bot's "Left" roster entry turns a known bot inactive (an unknown one is ignored); several bots at once combine (active if any is, targets united); the compliance state is kept across call waiting (held and resumed calls) and reset with every other meeting-policy state when a call ends or another starts; the indicator counts compliance as recording; "This call is no longer being recorded" waits until the meeting's own recording is off too; raised-hand announcements and the raised-hand alert use the masked names.
- 2026-12-13 19:08 UTC: rebased onto main again (one keep-both hunk in CallWindow.qml, next to main's hoistedControls reset); fuzz replay paths unchanged.

- A held main meeting (the organizer in a breakout room) keeps its compliance recorders, updated by its own events, and shows them again on return (Codex, d8ba2926).
- 2026-12-14 00:20 UTC: rebased onto main once more for a real conflict (RetryScreen.qml: main's acceptedElsewhere next to this task's meetingFull, both kept).
- Live certification of the ACs the test tenant couldn't produce before, now arranged:
  - hidden attendee names (AC #5): Mon 05:00 UTC;
  - compliance recording (AC #6, the test-infra agent's recording bot on ost-test4): Mon 06:30 UTC;
  - presenter limits (AC #4, an approved tenant window with a timed revert): Mon 11:00 UTC.
  - View-only overflow (AC #1) is documented as limited by meeting size: the test tenant can't fill a meeting to its capacity.
- Codex security review (2026-12-14): sharing now fails closed ("Disabled") when no meeting policy is known (fetch failed, nothing saved for the account), unlike Teams' store default (EntireScreen); and until the settings have loaded, video and sharing are both off. Both are re-checked at the media: camera on, share after the picker, and when the settings load.

- 2026-12-14 (coordinator: masking made structural, not per surface): one chokepoint, desktop/src/backend_identity_mask.rs. Everything the meeting's views get about a person passes through it on its way to QML:
  - the roster: names masked, ids kept, `identity_hidden`;
  - captions/RTT and the transcript;
  - the call's chat members, invitees/suggestions, lobby, content/presenter;
  - pre-join people; recording tip/notice (known_name); screen-control alerts;
  - the meeting chat everywhere: messages with quotes, forwards, events, reactions and mentions; thread windows/pop-out; members/mention picker; typing; Read by; who reacted; pinned banner; chat bubble;
  - banners and desktop notifications; the activity feed and its banners; the chat list's last sender;
  - the chat's and the calendar's live rosters; the recap transcript.
- Lookups by id are refused for hidden people: photos (photo_for), profile/hover cards, 1:1 and private chats. Forward and Share to Outlook are refused for a hidden sender. A hidden identity becomes a session token (`masked:…`), so messages still group.
- The meeting chat keeps its masking for the session after the call.
- QML no longer masks anything.
- Guards:
  - `every_view_that_names_people_is_set_through_the_masking` fails on any people-carrying setter or signal set without the masking (red drill done);
  - `--masked-meeting-test` walks every view of a stand-in masked meeting and fails on any hidden name, address, id or photo (CI, offscreen).
- Not masked, by design: the attendance report and its CSV (organizers only; the service gives attendees none).
- AC #5 live certification moved to 2026-12-14 18:00 UTC on the chokepoint build.

- Codex's two passes on the chokepoint (5e7de3b29, and the next commit):
  - only a meeting masks, and a restored 1:1 call drops a held meeting's capability flags;
  - pop-outs are masked by their chat;
  - addresses and markup keep names;
  - forwards are refused for any message the masking would change;
  - permitted names stay whole ("Ann Smith" when only "Ann" is hidden);
  - find-in-chat and search results are masked by their chat (the source guard covers both setters);
  - a 1:1 call's compliance target is named from the call peer, with the unnamed-policy line otherwise.
- AC #6: three runs on 2026-12-14 06:25-06:53 with OST (test4), Teams desktop (test2) and the recorder VM up. The recorder was never invited: the bot's log has no incoming call. test-infra checked the policy, instance, bot and licence (all match Microsoft's doc) and suspects propagation or webhook reachability. Retest booked 22:55 UTC. The test meetings were deleted; cancelling from OST's event page doesn't work (filed separately by the calendar agent).
- 2026-12-14 08:40 to 2026-12-15 04:00 UTC: all agents were stopped by a usage limit, so AC #4 (its tenant window ran and reverted on test-infra's timers, uncertified), AC #5 (18:00) and the AC #6 retest were missed. Rebooked for 2026-12-15: AC #5 10:15-11:00, AC #6 11:05-11:50; AC #4 to be rebooked.
- Codex's third pass (fb2fd3659):
  - a meeting chat's masking now outlasts a restart: each account's kept masks are in a private file in OST's state folder (`meeting-masks[-<profile>].json`), read once the account is known; signing out clears memory only;
  - restoring a held call clears the other call's meeting capabilities before the restored call's thread and roster come back, so an outgoing hidden-names meeting no longer masks the restored meeting's chat.
- Rebased onto main (#529's SPDX lines on the new files; the masked-meeting walk is test-harness code, left out of coverage per #415).

- AC #6 retest 2026-12-15 11:05-11:40 UTC, four runs (two on the old keep build, one on 1aff8fbe2, one with roster and call-event debug), OST as ost-test4 with the recorder VM up. Not certified. The bot was invited, answered and set updateRecordingStatus(recording) within about 1 s of OST joining every time (test-infra's bot log), and Teams desktop (ost-test2) showed "Recording required by org policy for 1 participant: OST Test 4". OST never got the recording state: the bot's roster entry reaches it only in a reduced form ({details: {displayName}, state: active}, no endpoints, no callTag), with its full entry only as it leaves, and no roster update, call event or preheat event carries __platform.recording.compliance. Teams' watcher (complianceRecording mixin) reads the same endpoint metadata, from the calling stack's participant, so the service sends it to Teams desktop and not to OST: what OST's join declares (roster type, endpoint capabilities) is the lead. Next: capture Teams web's join and roster in a meeting with the bot, then fix and retest. Also: the policy's targets are read from the map's values, as Teams does.

- AC #6 capture 2026-12-15 15:20-15:36 UTC (test4, recorder VM): with the recorder already recording (Teams on the web as test4 in first, showing "Recording has started. Your org policy requires that this meeting be recorded."), OST joining as a second test4 endpoint got the bot's full call-leg roster entry (endpoints, __platform.recording.compliance Active, one target keyed by object id) and showed "Recording has started." with the recording indicator. With OST alone (its own join bringing the bot in) the full entry came 0.7 s after a reduced one in one run and never in four others: timing-dependent on the service's side. Nothing came over the media data channel, and CDP showed no 28: entry in any of Teams on the web's HTTP bodies or WebSocket frames. Fix: on a reduced 28: entry OST asks the participant list once per bot per call and merges what it gives (each bot once, newest state; leaving clears); targets keyed by object id are read as MRIs. Retest with the bot to be booked.

Built so far (2026-12-17, PR #425; merged as a partial):
- Meeting policy gates: Camera, Share and Reactions hidden or disabled with Teams' reasons from the meeting and calling policies (AC #3, checked live 2026-12-11/12 with a test policy); presenter limits from LimitPresenterRolePermissions (AC #4: built, live check still to run in an approved tenant window); view-only overflow and follow mode as the service and Teams' config decide them (AC #1, #2: documented, not producible in this tenant).
- Hidden attendee names (AC #5): one masking chokepoint (desktop/src/backend_identity_mask.rs) every view that names people passes through, an audit test that fails on any published string not classed, and an offscreen masked-meeting walk in CI (--masked-meeting-test). Many Codex classes fixed (cards, quotes, recaps, live rosters, demotion, whitespace in tag-free bodies, hover card). Live comparison with Teams: the 2026-12-17 16:00 UTC repeat.
- Compliance recording (AC #6): Teams' notice and indicator from a recorder's roster entry (__platform.recording.compliance), its targets, departures and rejoins per call, held calls and breakout rooms. Live (2026-12-15/16/17, recorder VM): with the recorder already in (another endpoint brought it), OST shows the notice; with OST's own join bringing it in, mostly not (1 of 5 on 2026-12-17). Cause found: OST then sees the recorder only through its own getAllParticipants fill, which carries no endpoint metadata, and the full entry is never pushed. Fix pending: the source of the full entry (the conversation's subscribe link, or another getAllParticipants scope) is probed 2026-12-17 16:50 UTC.
- Open: AC #4 live check, AC #5 live comparison, AC #6 fix and live certification, AC #7's remaining live comparisons.

- AC #6 certified 2026-12-17 (recorder-notice path), probe build bee981be9 + the preheat fix (e25919e66, in #425) as ost-test4 with test-infra's recorder VM, matched to the bot's own timeline (testinfra/recorder/timeline-1217-1650.txt):
  - A2 (OST alone; its join brings the recorder in): recorder recording 16:56:25.149; OST "pre-join: events from while it was placed, noted events=2" 25.256, the notice Active at join 25.645.
  - A3 (OST alone): recording 16:59:01.879; noted events=2 03.216; Active at join 03.694.
  - B (Teams on the web first, OST second): recording 17:03:35.988; Active 17:03:35.956.
  - Cause fixed: the recorder the preheat brings in is answered and recording within about a second, while the preheated call is still being placed; its roster event was dropped then (no call to note it on). The preheat now keeps those events and notes them on the call once it is.
  - Not covered here (its own task): A1, the first join to a freshly created meeting, got no pushed rosterUpdate at all for that call (its preheat took 9.4 s against about 4.7 s); the recorder's state, like everyone else's roster changes, depends on roster pushes arriving.
  - The source probe found no other source: the conversation's subscribe link answers 405, getAllParticipants 400 for every scope but "call" (whose answer has no endpoint metadata), searchParticipants 400.

- AC #5 live result, copied here from #425's description so it isn't lost (2026-12-22): the 2026-12-17 19:32 UTC run matched Teams desktop's People pane (Presenters 1, Attendees 2, the unverified guest) with no names hidden in either client. test3's Meeting options never offered "Hide attendee names", despite the masking policy and a Teams Premium seat, and still didn't across 2-hourly checks through 2026-12-18. So the masked comparison is still open, as are AC #4's live check and the rest of AC #7. Until then the masking is covered by the unit and audit guards and --masked-meeting-test.
- 2026-12-22: the meeting extras agent takes the live leftovers (the coordinator; the passkey agent is gone). First, read-only from Teams' code: why Meeting options doesn't offer "Hide attendee names" (its gate, licence check or ECS flag). Book a slot only once that's known, and before the Teams Premium trial ends on 2027-01-12. The live run needs a main build where the lobby and in-call chat panes read the right window (on main they don't yet; the fix is pending).

- 2026-12-22, why Meeting options doesn't offer "Hide attendee names" (read-only, Teams 26334.1703.5459.7547's hashed assets, kept local):
  - Teams has no client-side gate for it: no ECS flag, licence check or policy read decides whether it shows.
  - The Events and webinar options form (events-scheduling-form chunk) shows the toggle (data-tid meeting-options-hide-attendee-names, string virtualEvents meetingoptions_hideAttendeeNames_title) only through isOptionVisible("hideAttendeeNames"). That field exists only when the meeting options service's metadata lists MaskIdentitiesForRole for the meeting (the oR/oU maps, with that entry's isPremium and isLocked).
  - A plain meeting's Meeting options page is the service's own page, and its option list comes from the same service. OST's 2026-12-11 meeting_options read (24 options) had no MaskIdentitiesForRole.
  - The only other appearance in the bundle is in the call (meetingCapability.maskIdentitiesForRole, the join alerts), once a meeting already hides names.
  - So the gate is on Microsoft's side, per organizer and meeting: the service didn't list the option for ost-test3. That held with a Teams Premium trial seat, with AttendeeIdentityMasking Enabled applied (12-19 to 12-21), and with who can present not Everyone. It held for a plain meeting (ten checks through 12-18), a classic webinar draft and the new Events flow (2026-12-20).
  - Microsoft's documentation says it should be available (#803's notes: events-licensing, the meetings and events feature comparison). The April 2026 licensing note says moved features "might not be available in your organization yet". So nothing the tenant can change is known to make it appear. A live slot is worth booking only once the service lists the option.
  - Cheap check without a slot: OST's meeting_options read for a meeting organized by ost-test3 (no UI, no tenant change), looking for MaskIdentitiesForRole. Repeat it weekly and before the Teams Premium trial ends on 2027-01-12.

- 2026-12-22, AC #4 plan (presenter limits; the live check still to run):
  - The setting is tenant-wide (Global TeamsMeetingConfiguration LimitPresenterRolePermissions), so a window needs Randy's approval again. He approved one for 2026-12-14 11:00-11:15 UTC, which ran on test-infra's timers while every agent was stopped, so it went uncertified.
  - Test-infra's REST PATCH set and revert timers are already validated (2026-12-13).
  - In the window (about 15 minutes, after 0.6.1): ost-test3 organizes a test meeting and makes ost-test2 a presenter. Teams desktop 26334 (test2, testpc2) and OST (test2's second endpoint, built from main) join as that presenter. The check: meetingCapability.isPresenterCapabilitiesReduced read in both, and the presenter's controls compared side by side (Mute all, attendee mic and camera, the roles OST's unit tests cover).
  - The revert is read back before the window ends.

- 2026-12-22, AC #4 prepared for a short window. LimitPresenterRolePermissions exists only tenant-wide (Microsoft's presenter-role-reduction page), so the window is Randy's decision, put to him by the coordinator. Nothing is armed or booked until he says yes.
  - Teams' rule (26334.1703.5459.7547's hashed assets): a presenter is limited when ECS Calling.enablePresenterCapabilitiesReduction (prod default true; this tenant's ECS doesn't set it) and meetingDetails.meetingCapability.isPresenterCapabilitiesReduced hold, and the viewer's meetingRole is Presenter. OST reads only the capability and the role, which matches while the ECS default holds.
  - What the limit removes in Teams:
    - a participant's tile and roster menu (getRestrictiveMenuItems): Mute participant, Disable/Allow mic, the hardware-out item, Disable/Allow camera, Lower hand;
    - the participants pop-out's Mute participant;
    - the roster's attendee restriction options (calling-roster's modalityRestrictionOption).
  - In OST: Mute all, Lower all hands, the People pane's restriction options and Lower hand, the tile menu's Mute participant and Lower hand.
  - Before the setting goes on: ost-test3 schedules a test meeting with who can present set to ost-test2 only, and the lobby bypassed. Then these join:
    - ost-test3 as organizer, in its own Chrome on winpc;
    - an anonymous guest as attendee ("Zed Guest"), mic on, hand raised, in its own Chrome on winpc;
    - ost-test2 as presenter in Teams desktop (testpc2) and in OST from main (a second test2 endpoint).
  - Before picture: both test2 clients' controls for the guest, listed and grabbed:
    - the tile menu (⋯) and the roster entry's menu: Mute participant, Disable mic, Disable camera, Lower hand;
    - the participants pane: Mute all, the attendee options, Lower all hands;
    - the role items (Make an attendee or presenter, Remove from meeting), which the presenter-role-reduction page lists too.
  - The window: test-infra arms the revert as a systemd timer first, then sets the value. The capability is per meeting and read at join, so both test2 clients leave and rejoin, and each reads its capability: OST's calls.callPresenterLimited and Teams' meetingCapability over CDP, read-only. Then the after picture of the same list. Then the revert, and test-infra's read-back.
  - Clean-up: every client leaves, the meeting is ended and deleted, the guest's Chrome profile is removed, and Teams desktop ends on Light, muted.
<!-- SECTION:NOTES:END -->
