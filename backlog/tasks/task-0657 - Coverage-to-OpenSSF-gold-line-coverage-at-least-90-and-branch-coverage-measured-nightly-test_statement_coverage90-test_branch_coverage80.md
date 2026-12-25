---
id: TASK-0657
title: >-
  Coverage to OpenSSF gold: line coverage at least 90% and branch coverage
  measured nightly (test_statement_coverage90, test_branch_coverage80)
status: In Progress
assignee:
  - '@claude-coverage'
created_date: '2026-12-10T02:20:00Z'
updated_date: '2026-12-24T00:45:00Z'
labels:
  - testing
  - openssf
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
OpenSSF gold asks for 90% statement coverage (test_statement_coverage90) and 80% branch coverage (test_branch_coverage80). Main's Coverage run 48437631193 (head d81806d9, 2026-12-10, after TASK-0589's split) measures 87.64% of lines (21,035 of 170,181 missed) with docs/testing/coverage.md's files left out, and 75.01% with nothing left out; branch coverage isn't measured, because cargo-llvm-cov's --branch needs nightly Rust. Reaching 90% on the same base means about 4,020 more covered lines. Largest measured gaps: desktop/src/backend.rs (6,981 missed: the call engine's handlers and their Qt-thread closures), content_share.rs (968), src/calling/outgoing.rs (900), room_remote.rs (796), call_waiting.rs (712), webrtc_audio.rs (673), incoming.rs (599), presenting.rs (536), better_together.rs (489). Tests must exercise behaviour and assert outcomes; no new exclusions without a stated reason and Randy's approval; production code changes only to extract pure logic into tested functions, with no behaviour change. Work lands as several small PRs by area.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Line coverage on main's Coverage run is at least 90% with docs/testing/coverage.md's files left out (no new exclusions unless Randy approves one with its reason in coverage.md), and COVERAGE_FLOOR is raised to match
- [ ] #2 Branch coverage is measured by a scheduled nightly cargo llvm-cov --branch job, and its figure is in coverage.md and the OpenSSF doc (80% is gold's bar; the doc says honestly where it lands)
- [ ] #3 Each new test checks behaviour and asserts outcomes (pure-logic unit tests or the MockServer net-test pattern), and runs in CI
- [ ] #4 coverage.md's figures table and docs/security/openssf-best-practices.md quote the new line and branch figures with their run ids
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Branch coverage: a nightly branch-coverage job in coverage.yml (dated nightly, its llvm-tools), reported in the run summary and a coverage-branch artifact; documented in coverage.md (this PR, which also runs both jobs on itself for a fresh measurement).
2. Tests by area, each its own small PR with new test files/modules (other agents have open PRs in backend_*.rs and src/calling): desktop call-state logic (call_waiting, room_remote, better_together, room_ble, work_location, hfp_calls), backend.rs helpers, engine calling (outgoing/incoming/webrtc), engine API leftovers.
3. Re-measure after each merge; raise COVERAGE_FLOOR as it grows; final PR records the figures in coverage.md and the OpenSSF doc and closes the task.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Measured base: main's Coverage run 48437631193 (head d81806d9, 2026-12-10 00:12 UTC, after TASK-0589's split): 87.64% of lines with the listed files left out (21,035 of 170,181 missed), 75.01% with nothing left out (50,818 of 203,390). 90% needs missed <= 17,018 at the same size: about 4,020 more covered lines.

First branch figure (PR #366's Coverage run 48456006372, main 860e977): 72.02% of branches with the listed files left out (7,104 of 25,388 missed), 60.19% with nothing left out. Lines on the same run: 87.55% (21,337 of 171,365 missed) / 75.01%.

Built so far: the nightly branch-coverage job (coverage.yml's branch-coverage, nightly-2026-11-20, -Zcoverage-options=branch) with its figure in coverage.md: 72.02% of branches / 87.55% of lines on 2026-12-10 (PR #366). Test PRs: engine tests batch 1 (#368: remote control keys and session, chat system rows, policy, pixel formats, dial-in, TLS groups, token redirects); the teams-cli test-support feature and the desktop's network tests (#367); content sharing's and other-device calls' logic in tested files, those two files excluded (#371); engine tests batch 2 (#374).

Built so far (#371): content sharing's and other-device calls' decisions moved to tested content_share_logic.rs and other_device_logic.rs; content_share.rs and other_device.rs (960 lines, none covered: CallBackend QObject and Qt-thread glue) left out of coverage with the coordinator's approval.

Built so far (#374): engine tests batch 2: Join with an ID and a breakout room's kept main-meeting conversation (outgoing), a custom summary from Copilot's hub (streamed, cleaned, refused), event highlights over AugLoop, a voice signature over the speech service's WebSocket, a phone number's Teams user lookup, failed sends (sorting, texts, tooltips, Retry), search suggestions' scopes and filter annotations, voicemail transfer targets and per-kind ringtones.

Built so far (#376): MUCHv2 loss concealment per speaker (and packets OST can't use), search's People section and terms, activity kinds Teams words (team added, channel shared, voicemail, unknown), calling and personal settings shown at once, and a knowledge-agent plan the VM refuses or whose host went away.

Built so far (#386): call waiting's and presenting's decisions moved into tested call_waiting_logic.rs and presenting_logic.rs (when a second call can wait, the first call's hold and its undo, whose an event is, the second call's late ends, the held call's roster and hand; the call window's presenting JSON, give / take control's actions and control plane events, held keys and mouse input, the screen a share reports, a presenter's layout); call_waiting.rs and presenting.rs, now QObject and live-call glue, left out with the coordinator's approval; coverage.md states the rule for leaving a file out, and coverage.md and the OpenSSF page give both figures.

Built so far (#388): engine tests batch 3: the calendar pane's groups in Outlook (made, renamed, deleted, refused), groups and calendars moved by Outlook's reorder and arranged by name one move at a time, the work plan read and set (work location, out of office) through Outlook's gateway, who's in the office, the weather's forecast, and teams-cli status's token states.

Built so far (#367): teams-cli's test-support feature (its test server and test configuration for the desktop's tests, test builds only, isolated per test thread only while a test signed in), and the desktop's network tests: the Calls history's names, topics and unread missed calls, Cast's rooms, Teams free and federated profile cards, a room call's title, Share to's conversation, a sender's short name, chat members with presence, breakout rooms' actions, meeting option pickers, suggestions' Teams free names, and work location's check-in and check-out.

Built so far (#391): the headset call service's and Room audio Bluetooth's decisions moved into tested hfp_calls_logic.rs and room_ble_logic.rs (whose commands count, the caller id, the modem, OST's call as ModemManager's call states, the name's outcome, why the buttons aren't offered; who wants a scan, the rooms and phones heard and kept, BlueZ's adapters, power, a device's signal and data, the beacon's data); hfp_calls.rs and room_ble.rs, now system-bus I/O, left out under the hardware and system-bus rule with the coordinator's approval.

Built so far (#392): engine tests batch 4: leaving a shared or private channel (middle tier or provisioning, refusals), a channel meeting's People suggestions (contributors then members), a drive's folder and an item by name, knowledge agent citation types and primitive errors, a plain status note, Windows zone names, People and Channel suggestions, your teams' tag cards, the chat list's section order, and the send side's bandwidth estimate from transport-wide feedback.

Built so far (#394): Better Together's decisions moved into tested better_together_logic.rs (the Manage devices list, a phone's status, the salt answers, a command's target and whether it's answered, a phone's response, a pairing kept, moved or forgotten, the pairing prompt's outcome, the keep-alive's misses); better_together.rs stays measured.

Built so far (#397): engine tests batch 5: a meeting's invitees from your calendar (found, not there, not an iCalUId), a new event's registration form, Share's ECS defaults, and a video packetizer made with its own SVC configuration describing it in its PACSI.

Built so far (#409): batch 6: the room remote's controller side against the test server (session start, the room's acceptance, pairing with the beacon's salt, commands, the room's updates, ending), room devices' PipeWire endpoints (mapping extracted, tested), Better Together's commands from unknown phones, and edge cases in messages (names, compose media, the edit box), calendar (another calendar, team events, all-day dates), chat call logs, search queries and bodies, suggestions (files, people, channels), status notes, JS strings, OAuth renewal and small backend helpers.

Built so far (#459): call-handler extraction 1, take_transfer. Its decisions are tested functions in backend_calling_logic.rs (the transfer call's chat and extras, who the window names, the completion codes) and CallSlot (the carried mute, the hand-over); the handler moves verbatim to backend_calling.rs as Qt glue. Live transfer checks with test accounts: connected with Teams desktop answering (OST on linuxlt), and the failure path.

Built so far (#469): call-handler extraction 2, reoffer_reply. What a re-offer's answer does (start the share or camera, show a change, refused, spatial audio's renegotiation) is calling_logic::reoffer_step, tested arm by arm; the handler moves verbatim to backend_calling.rs as Qt glue, with the camera-start path unchanged. Live check: camera on and off in a call between test accounts.

Built so far (#415): coverage measures app code only (Randy's decision, 2026-12-11): test code (every #[cfg(test)] item via #[cfg_attr(ost_coverage, coverage(off))], the *_tests.rs files, the test server and the call-slot lint) is left out of both the line and branch figures; the floor is the app-code figure, to 0.1.

#562: added coverage(off) to sign_in_page_address_tests and cancelled_call_tests, which merged while #415 was queued; covoff_pr_check.sh now guards the merge loop

Built so far (#563): one PR for the coverage tests of #412, #413, #414, #416 and #417 (branch tests batches 1-4 and batch 8, closed as included), plus the tests written since and the two fixes they found: GIFs and pictures without credentials go through a test's server too (api::emoticons), and a lone < no longer repeats a quote preview's or an outgoing message's text (api::messages).

Built so far (#564): device fixtures, phase 1's pilot. tools/coverage/fixtures.sh starts a private D-Bus session bus, PipeWire and WirePlumber with a videotestsrc camera; camera_pw's fixture tests run against it in the Coverage jobs (cached packages, every other test run apart with --skip fixture_tests): camera_pw 42.45% to 84.39% of lines, still left out until it clears the measured bar.

Built so far (#565): integration coverage, phase 2a. In test-support builds only, the shared HTTP clients can be routed to ost-mock-services (OST_MOCK_SERVICES, loopback, its own authority only); the Coverage job runs the app offscreen under cargo llvm-cov against it through tools/coverage/flows (settings' read receipts, the calendar's week), each flow failing on any miss. Code behind features no release enables (test-support, test-harness, dev-hooks, fuzzing) counts as test code. A release check unpacks every package and fails on the route's names.

Built so far (#589): the integration flows share the unit tests' build (one feature set, COVERAGE_FEATURES with teams-cli/test-support and ost-desktop/test-harness; ost-mock-services built in the same llvm-cov target), so the Coverage job no longer builds everything twice.

Built so far (#625): device fixtures, batch 2. A mock Camera portal (tools/coverage/mock_portal.py) on the fixtures' bus; the camera tests also run through it (OST_CAMERA_PORTAL=1, as the Flatpak), and camera_pw.rs comes back into the measurement, over the bar.

Built so far (#625, also): the mock portal's host app registry (org.freedesktop.host.portal.Registry.Register, as xdg-desktop-portal: once per connection, before any portal call, OST's app ID only). With OST_MOCK_PORTAL_REQUIRE_REGISTRATION=1 a Camera call without registration is refused, for TASK-0819 to switch on; tools/coverage/test_mock_portal.py checks the rules in the Coverage job.

Built so far (#517): call-handler extraction 3, own_server_mute. Keeping a rosterUpdate that comes before the join (CallSlot::keep_early_roster), the ones the joined call replays (early_rosters_for) and when the meeting's mute counts toward Teams' alert (alerts_muted_remotely) are tested functions; own_server_mute and replay_early_rosters move verbatim to backend_calling.rs as Qt glue. Live check: a Teams meeting's organizer muted OST and OST unmuted itself.

Built so far (#626): the mock services program (tools/mock-services, built only with test-support) is left out as test code, as the test-only feature rule says; coverage_off.py checks that every left-out Rust file outside the measured sources belongs to a [[bin]] built only with test-only features. Main's figures move from 88.46% to 88.52% measured and 71.31% to 71.34% all (85 uncovered lines no longer counted).

Built so far (#634): phase 2b part 1, the OneDrive and Files integration flow (tools/coverage/flows/files): every OneDrive view through backend.rs's drive_place and backend_files.rs (folder, Home, Shared, Favorites, Photos, Meetings, People, Libraries, recycle bin) and the file actions (restore, purge, new folder, rename, delete, favorite, download with its bytes checked, upload, Downloads, share info and link, a channel's Files tab), each change checked to end without an error. run.py: per-flow timeout and a 600 s budget; downloads in the flow's folder; the harness's watch command; Graph $batch in the mock services. A deliberately broken check failed the Coverage job once (run 49493051542) and was removed.

Built so far (#660): phase 2b part 1, the chat integration flow (tools/coverage/flows/chat) with a mock Trouter (tools/mock-services/trouter.rs, frames as captured from OST's socket and Teams'): chat list, open and read, send, pushes (new message in the open chat, unread in another, typing) and the menus (reaction, Pin, Rename, Mute, Delete), each action checked to succeed. WebSockets reach the mock services in test-support builds only (loopback, the mock authority only, verification on; services_from tested). run.py: push, norequest, nolog. A deliberately broken check failed the Coverage job once (run 49604114248) and was removed. Held for the v0.6.0 tag (token_hosts.rs).

Built so far (#665): call-handler extraction 4, room_incoming. When a room call auto-exits (the invitation's meeting kind, else the chat's meeting type, else the chat's rule), when its meeting ends and whether the room accepts or rings are tested functions (room_auto_exit, room_meeting_end, room_accepts in backend_calling_logic.rs); room_incoming moves verbatim to backend_calling.rs. Live check 2026-12-15 16:50-16:59 UTC on testpc2 (OST Test Room in room mode, Teams 26304 as test2): a 1:1 call rang on the console (no salt), title OST Test 2; a Meet now Request to join connected with title Meeting with OST Test 2 and the chat meeting's end, auto exit off as for a meeting not ad hoc.

Built so far (#748): phase 2b part 2, the cold-start chat flow (tools/coverage/flows/chat-cold), the cold case of #486 end to end: a first start keeps the clean sync's token, a group chat is made while OST is closed (the mock's phase routes), OST restarts on the same profile, the mock Trouter reports message_loss, OST reads the delta from the kept token (x-ms-synctoken header routes) and the new chat's first page, and the chat shows unread, still unread after its read-back; the token advances, a quiet chat's page isn't read, and Trouter's endpoint id stays the same across the restart. run.py gains restart, phase, samequery and log steps; the mock's routes can name a header or a phase; a failed flow's logs are uploaded (flow-logs). Broken-on-purpose run 50390285104 failed on exactly the broken check.

Built so far (2026-12-21 calling-requests PR): main df4d46e60 measured 88.95% of app code with the files left out (16,221 of 146,781 lines missed; 73.78% of all app code; Coverage run 50793101129). The five files with the most missed lines in user-facing paths: desktop/src/backend.rs 6,154, src/calling/outgoing.rs 884, src/calling/incoming.rs 686, src/calling/webrtc_audio.rs 524, desktop/src/room_remote.rs 489. backend.rs's are nearly all Qt-thread closures, so its decisions move out first (a plan task filed with this PR lists each block's counts). This PR: seven behaviour tests of what an answered call asks its conversation for, in incoming.rs and outgoing.rs against the test server (the raw participant list from the call's own Teams link and refused without one or outside the conversation; a held call's people merged with the legs they replace; shared content joined only on a Teams link with Teams' chain headers and forgotten when refused; the recorder invited only through a Teams addParticipant link with our callbacks; a media change refused without a renegotiation link, media or the conversation, nothing sent). COVERAGE_FLOOR 87.2 -> 88.8; coverage.md, CONTRIBUTING.md and the OpenSSF doc quote main's 2026-12-21 figures. Box: calling tests 1,206 run, 0 failed (run 50808958311); clippy clean (run 50808957931).

After (PR #844's own Coverage run 50815030483, on main d96e44fb4): 89.06% of app code with the files left out (16,090 of 147,020 lines missed), 73.88% of all app code; src/calling/incoming.rs 686 -> 584 missed, outgoing.rs 884 -> 857. COVERAGE_FLOOR 88.9 (89.06 less 0.1, to the 0.1 step); coverage.md's figures table has both rows. Red drill: incoming's content join without its Teams-link check failed shared_content_is_joined_only_on_a_teams_link_and_forgotten_when_refused, as meant (run 50814803715). Codex on f6f0f5b30: no findings.

Built so far (OpenSSF doc PR, 2026-12-22): docs/security/openssf-best-practices.md in step with the live form: gold 74% with its 6 unmet MUSTs named (3 not possible for one person: bus_factor, two_person_review, security_review; achieve_silver waiting on ossf/best-practices-badge#3181 about MD5 in TURN; the 2 coverage ones), Baseline levels 1 and 2 at 100%, signed tags since v0.6.0, DCO a required check, and today's figures: 89.04% of lines (run 50943343108) and 78.06% of branches, 6,031 of 27,485 missed (run 50944804516).

Built so far (#879): three packages: start_tagged's decisions moved into tested plain functions (outgoing.rs), incoming.rs's re-answers and WebRTC answer paths tested, the room remote's room side moved into tested RoomSide methods (room_remote.rs); 25 behaviour tests, 13 red drills. Measured on linuxlt (unit tests, the branch job's setup and coverage.yml's ignore lists), main 40103a9af before, c1d43c0ef after: lines 86.50% -> 86.97% (18,451 -> 17,818 missed), branches 77.89% -> 78.21% (6,097 -> 6,011 missed); each file's figures are in its package's task. The packages stay In Progress until main's Coverage run after the merge quotes their figures.

Built so far (cov90-oauth PR, 2026-12-23): src/auth/oauth.rs's renewals and sign-in, tested against a mock Azure AD / middle tier (oauth_renew_net_tests.rs, 10 tests; tests only, no behaviour change). Covered: a personal refresh with one token throttled or offline keeps the rest and the rotated refresh token; the same token refused fails as an ended session; a lapsed renewal names the token it couldn't get; a work refresh keeps the IC3 and recorder tokens it couldn't renew; a sign-in names each missing token, and without a refresh token asks nothing; the web view is loaded ahead of a browser sign-in's renewal only; a token asked before a sign-out isn't minted after it; a sign-out removes only its profile's desktop files; a throttled or offline work renewal keeps every token, is asked once, and signs nobody out. Runs: renew_net_tests 10/10 (51416901048), clippy green (51416900829); drills: eight mutations of oauth.rs together red 9/9 (51329076405), Graph-failure-ends-the-refresh red 2/10 (51339832439).

Built so far (crypto risks docs PR, 2026-12-23): docs/security/cryptography.md gains "MD5 in TURN and HMAC-SHA1 in STUN: risks and what limits them" (where they're used, why OST can't choose others, what an attacker could and couldn't do, what limits it), the description the badge team's proposed crypto_weaknesses exception asks for at silver. openssf-best-practices.md: crypto_weaknesses and achieve_silver agreed in principle, waiting for the badge team's PR 3192; the form's answer stays Unmet until it is merged and live.
<!-- SECTION:NOTES:END -->
