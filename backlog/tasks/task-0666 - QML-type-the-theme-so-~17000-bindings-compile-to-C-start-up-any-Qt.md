---
id: TASK-0666
title: 'QML: type the theme so ~17,000 bindings compile to C++ (start-up, any Qt)'
status: In Progress
assignee:
  - '@ci-agent'
created_date: '2026-12-10T14:45:00Z'
updated_date: '2026-12-22T01:25:00Z'
labels:
  - performance
  - qml
dependencies: []
references:
  - desktop/qml/Theme.qml
  - desktop/qml/Main.qml
  - tools/ci/qml-aot-report.sh
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
About 17,000 of OST's QML bindings fall back to the JS engine instead of being compiled to C++ ahead of time, because the theme object they read is untyped. They are evaluated when objects are created, so start-up pays for them on every Qt version.

How it was measured (TASK-0654, option 1):
- A GitHub-runner job (tools/ci/qml-aot-report.sh on branch build/qml-aot-612, run 48547679389) built ost-desktop at abfe2079 against Qt 6.10.2 and Qt 6.12.1.
- It ran qmllint --compiler warning (qmlcachegen's own reasons) on every file in desktop/qml.
- Both versions report the same 37,3xx bindings and functions not compiled, out of about 117,000.

Of those, the theme accounts for at least 17,156, 46% of the uncompiled and 15% of all:
- 10,420 are "Cannot access value for name theme". `theme` is an id in Main.qml and CallWindow.qml that the other 300-plus files reach by unqualified context lookup, which qmlcachegen cannot type.
- 6,736 are "Cannot load property <token> from QVariant", where <token> is one of Theme.qml's tokens: font 2,302, surface 591, textSecondary 545, textStrong 487, menuHover 375, brand 354, and so on. These come through untyped holders such as `property QtObject appTheme`. About 1,525 more "color: ... property text" loads are probably theme.text as well.

Expected gain: these bindings run when Main, TitleBar, ChatList, Conversation and the other start-up surfaces are created. That is the QML object-creation phase, where Qt 6.12 also spends its extra 130-160 ms (TASK-0654).
- An interpreted binding costs several times its compiled form, so the gain is expected in the start-up creation phase on both Qt 6.10 and 6.12. The size is not measured yet; it is estimated at tens of milliseconds.
- A prototype on Main, TitleBar and ChatList, measured with ost_bench, comes first and sizes it before the full change.

Scheduling: the change touches nearly every QML file (327 read theme). Run it as one coordinated change after the current parity wave drains, so it does not conflict with every open PR.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A prototype that types the theme in Main.qml, TitleBar.qml and ChatList.qml has its cold start to chat list and to interactive measured with ost_bench (alternating launches, linuxlt quiet window) against main, on the distro Qt 6.10 and on Qt 6.12, and the result is recorded here before the full change starts
- [ ] #2 qmllint --compiler warning reports no 'Cannot access value for name theme' and no 'Cannot load property <Theme token> from QVariant' in desktop/qml (tools/ci/qml-aot-report.sh's counts recorded before and after)
- [ ] #3 Cold start to chat list and to interactive, and idle PSS, are at or below main on both Qt 6.10 and Qt 6.12
- [ ] #4 Light, dark, classic, high-contrast and zoom changes still restyle every surface live, including call windows with their own theme (visual check of the main surfaces)
- [ ] #5 Landed as one change after the parity wave's open QML PRs have merged, coordinated so no open PR is left conflicting
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Prototype: tools/qml/type_theme.py types the theme per file (a typed root alias `readonly property Theme th: theme`, unqualified `theme.` -> `th.`, `var`/`QtObject` holders of the theme -> `Theme`); apply it to Main.qml, TitleBar.qml (ChatList already typed).
2. Count qmllint --compiler warning theme findings before/after (on a box or GitHub).
3. Measure cold start to chat list / interactive with ost_bench on linuxlt (QUIET 14:35-15:50 UTC 2026-12-19), prototype against main, Qt 6.10 (and 6.12 if its build is there); record here.
4. Gain real: full change via the generator at a quiet-queue moment the coordinator picks, with a lint check (type_theme.py --check) and the "how to resolve" line in the brief first. Gain negligible: report before generating.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- AC #1 prototype measured (2026-12-19 14:35-14:42 UTC, linuxlt QUIET, ost-test1 in profile spatest, release + test-harness builds made on winpc: main 85636c87f (sha256 675077f4a68c) against the prototype d73fe32ca (bcaf464cda1d: Main.qml's and webAppsProfile's theme holders typed Theme, TitleBar.qml's 152 bare theme. reads through a typed th; ChatList was typed already), tools/perf/ost_bench.py --mode cold --suite chats, 8 rounds, order alternating, page cache dropped before each launch, Qt 6.10 (distro)):
  - startup_cold_chatlist: base median 1942 ms (1929-1953 without round 1's 4544, the first launch after the copy), prototype 1914 ms (1886-1941); paired by round (2-8) the prototype was faster in 6 of 7, by 20.6 ms on average.
  - startup_cold_interactive: base 1958, prototype 1930 ms (median).
  - qml_ready (first frame): base 984, prototype 967 ms (median; 941-975 against 972-1001).
  - Qt 6.12: open (no Qt 6.12 test-harness build exists today; #432's AppImage has no harness).
- Scope of the full change: 218 of 852 QML files already have the typed th; 118 still read theme. bare, plus untyped holders (TitleBar's and Conversation's property var th, Main's appTheme QtObject).

- 2026-12-19 15:00 UTC, the prototype compiled almost nothing more. Checked with Qt 6.10.2 qmlcachegen --dump-aot-stats as the build compiles the module (aqt Qt 6.9.3/6.10.2 under ~/.cache/ost-agents/ci/0666, logged in installed-tools.md):
  - TitleBar went from 707 to 717 bindings compiled.
  - A bare `th.` compiles only on the root object. From a nested object it is still "Cannot access value for name th". So the 20 ms above is not from compiled bindings.
  - The fix is the convention AppRail.qml and ChatList.qml already follow, `<root id>.th.`: TitleBar compiles 789 (+82).
- Colours stay uncompiled: Theme's properties can be shadowed, so qmlsc reads them as QVariant (2728 of the ~5400 theme reads are colours).
  - `final` on them gives TitleBar 870 (+163) on Qt 6.10+.
  - Qt 6.9.3 cannot parse `final` ("Unexpected token `reserved word'"), and 6.9 is the minimum. A separate task, gated on the minimum moving to 6.10, will be filed once gh is back (coordinator).
- Step 1 (coordinator 2026-12-19): the generator writes `<root id>.th.` and passes `theme` on as `<root id>.th`. It refuses unsafe files.
  - Applied to Main, TitleBar, Conversation, ComposeBox, FormatBar, Avatar, PresenceBadge and FilterMarks. FilterMarks got pragma ComponentBehavior: Bound; both of its delegates already had required modelData.
  - lint.sh qml runs type_theme.py --check against tools/qml/theme-untyped.txt, 105 files, which may only shrink.
  - Compiled bindings (Qt 6.10.2): TitleBar 707->789, Conversation 1875->2037, ComposeBox 935->1006, FormatBar 101->110, Avatar 79->82, PresenceBadge 15->15, FilterMarks 7->8; Main 1310 either way. That is +328 in all.
  - qmllint unqualified for these files: 1716->456. The baseline was lowered with qmllint 6.10.2.

- Step 1 measured (2026-12-19 18:00-18:09 UTC, linuxlt QUIET, ost-test1 in profile spatest, 8 rounds alternating which build goes first, cold with the page cache dropped, ost_bench --suite chats):
  - Release + test-harness builds made on winpc: main 69272b56f (build id ae94e227d7d5) and step 1 (4fb4bb7b49da). Each copy's build id was checked against winpc's, and again on linuxlt.
  - Start-up to chat list: main median 1950 ms, step 1 1927 ms. Median of the per-round differences -27 ms; step 1 lower in 7 of 8.
  - Start-up to interactive: 1966 against 1942 ms, -26 ms, 7 of 8.
  - qml_ready (first frame): 997 against 974 ms, -25 ms, 8 of 8.
  - Box test: --appearance-test on both builds was the same, with the settings restored. No QML error in the 18 runs.
  - PR #795.
- Lesson for step 2: the rich-text lint's allowlist (desktop/tests/qml_rich_text_allow.mjs) identifies each reviewed binding by a hash of its text, so typing a file changes those ids. Step 1 remapped nine, each one to one. The generator should remap them itself: hash each old binding with theme. -> <root id>.th. applied, then match. Also run `node --test desktop/tests/*.test.mjs`, which has source-text tests such as deleted_message.test.mjs.

- Built so far (step 1, PR #795): Main, TitleBar, Conversation, ComposeBox, FormatBar, Avatar, PresenceBadge and FilterMarks read the theme as `<root id>.th.<token>`, which compiles 328 more bindings to C++ (Qt 6.10.2). Its cold start-up figures (-25 to -27 ms) are within build-to-build variance (the A/A and the re-measure below), so step 1 makes no speed claim. tools/qml/type_theme.py types a file and refuses where it isn't safe. `lint.sh qml` runs `type_theme.py --check` against tools/qml/theme-untyped.txt (106 files; the list only shrinks). Left: step 2, the listed files through the generator at a quiet moment the coordinator picks, with the "how to resolve" line in the brief first; then AC #2-#5.

- Built so far (step 2, batch 1): the generator types inline components through their own alias and id. It also reads an inherited alias, narrows the property-named-theme refusal, falls back to `id: self`, and ignores JS object keys named id. With that, all 105 listed files type mechanically.
  - remap_rich_text_ids.mjs moves the rich-text allowlist ids.
  - Theme.qml declares `forced` and `mode`, which Main sets. tst_theme_mode.qml and theme_mode.test.mjs test them.
  - 28 files typed: HarnessTimers, 12 harness modes, 15 windows and components. theme-untyped.txt is now 78 files (on main 824cc8231).
- Batch 1 measured 2026-12-20 23:51-23:59 UTC, linuxlt QUIET, ost-test1 in spatest, 8 rounds alternating, cold. Release test-harness builds came from GitHub (ghbuild harness --release, #811): main e067289cf (run 50689442230, build id c745375b3579) and batch 1 13e6064a5 (run 50689442367, e2c84bda1280). Both runs concluded success, and the build ids were checked on linuxlt.
  - Start-up to chat list: 1949 -> 1866 ms (median of pairs -81 ms, lower in 8/8).
  - Start-up to interactive: 1964 -> 1881 ms (-82 ms, 8/8).
  - qml_ready: 982 -> 912 ms (-67 ms, 8/8).
  - These are GitHub-built binaries, so not comparable in absolute terms with step 1's box-built figures.
  - A benchmark run makes no harness timers (Main.qml perfOnlyRun), so the gain isn't from HarnessTimers.
- Cause check, 2026-12-21 02:15-02:24 UTC, same method: main f520efb52 (GitHub run 50698222909, build id a30f27ca20a0) against main + only the Theme.qml/Main.qml forced/mode change (run 50698223964, eeb43d354ca4).
  - Chat list 1961 -> 1976 ms (+13, lower in 1/8). Interactive 1976 -> 1991 ms (+13, 1/8). qml_ready 985 -> 991 ms (+6, 3/8).
  - So the instance-declared properties are not the cause: making the window theme a plain Theme gains nothing.
  - Batch 1's -81 ms is measured but unexplained. Next, if the coordinator wants it: an A/A pair of the same commit for GitHub build-to-build variance, then a bisect of batch 1.

- A/A, 2026-12-21 03:13-03:20 UTC, same method: two GitHub release harness builds of one commit, main f520efb52 (build ids a30f27ca20a0 and 756676b24394; the bytes differ).
  - Chat list 1978 vs 1924 ms (median of pairs -54 ms, one build lower in 8/8). Interactive -54 ms (8/8). qml_ready -38 ms (8/8).
  - So a rebuild of the same source moves cold start by about 50 ms, consistently. Likely cause: where start-up's code and data land in the 355 MB binary, read cold with the page cache dropped. These builds aren't reproducible.
  - None of the cold comparisons above can be attributed to the code: step 1's -27 ms (box-built), batch 1's -81 ms, the cause check's +13 ms.
  - Proposed instead, to the coordinator: warm start as well as cold, 2+ builds per arm with the A/A spread from the same set, and a CPU-side count (perf stat instructions) where allowed.

- Batch 1 re-measured, 2026-12-21 05:02-05:22 UTC, linuxlt QUIET, ost-test1 in spatest, with the comparison method in docs/perf/benchmarks.md (#826): two GitHub release harness builds per arm, 6 rounds rotating the order, each build started warm (ost_bench --mode warm), under perf stat to the first frame, and cold.
  - Main f520efb52: build ids a30f27ca20a0 and 756676b24394 (the A/A pair above). Batch 1 on f520efb52, 4c09a6469: runs 50720799843 and 50721045156, build ids ff89b297d86b and 0ce26c6eb3bd. All four runs concluded success; the ids were checked on linuxlt.
  - Medians, main against batch 1 (the A/A within each arm in brackets, main then batch 1):
    - Warm to chat list 1402 -> 1398 ms, -4 (-12, +8). Warm to interactive 1419 -> 1415 ms, -4 (-12, +8). Warm qml_ready 550 -> 550 ms (-2, -4).
    - Cold to chat list 1984 -> 1970 ms, -14 (-10, -10). Cold to interactive 2000 -> 1986 ms, -13 (-8, -8). Cold qml_ready 984 -> 982 ms (+3, -18).
    - User-space instructions to the first frame 7853M -> 7844M, -0.1% (-10M, +7M). Task-clock to the first frame 1450 -> 1451 ms (-10, -11).
  - So batch 1 is speed-neutral: every difference is within the A/A spread. It is kept for the compiled bindings and the lint, with no speed claim. The earlier -81 ms was variance.
  - The A/A pair (the same two main binaries) differed by 54 ms cold at 03:13 and by 10 ms here. So that gap belonged to the session, not to the bytes, and the file-layout explanation doesn't hold. The method's answer is the same: take the A/A spread from the same session.
  - linuxlt: perf_event_paranoid back to 4, /home/randy/ci-0666 removed (checked after the slot).
- Built so far (step 2, batch 2, on main fda24ed00): the 30 smallest listed files typed by the generator, none by hand: ExternalBadge, StoreButton, UnverifiedBadge, MessageText, AttendanceCard, AboutBotDialog, ArrowTip, UndoDeleteButton, BarButton, QuantityBox, RoomNotice, SelectCheck, CallHandoffScreen, MessageStatusIcons, SharedDisplayWindow, AvatarCreate, CardResponseBar, TimerSpin, AvatarNotice, ClipDrawer, MobileAppDialog, MutedNotice, RadioMenu, CodeBoxes, Dropdown, AvailabilityBox, WorkflowsDialog, LoopAccessPopover, CopilotHistoryPane, ChatBubble.
  - remap_rich_text_ids.mjs moved 2 allowlist ids (AvailabilityBox, MessageText).
  - qmllint 6.10.2 on the 30 files: 0 above the baseline; the baseline lowered for 29 of them (196 fewer findings, all unqualified).
  - theme-untyped.txt is now 48 files.

- Batch 2 CI: a Rust test pinned MessageText.qml's stylesheet text (backend_identity_mask_tests.rs, text_styled_unseen_inside_a_name_is_drawn: `theme.link`, `theme.brandForeground1`, `theme.mentionMe`); it reads `root.th.<token>` now. Box test: ghbuild harness-tests identity_mask, 98 passed (run 50803349088). No other Rust test pins `theme.` in a QML file; batches 3-4 should still grep for it.

- Batch 2 measured 2026-12-21 13:15-13:29 UTC, linuxlt QUIET, ost-test1 in spatest, the docs/perf/benchmarks.md method: two GitHub release harness builds per arm, main fda24ed00 (runs 50789848410, 50795650486; build ids cd3e149c, 69e105f4) and batch 2 7b82e6a9d (runs 50789848541, 50795649670; 0f192501, 3f7382a2), 6 rounds rotating, each launch's UTC time logged (the calls agent's slot ran on testpc1/2 at the same time).
  - Medians, main -> batch 2 (A/A main, batch 2): warm to chat list 1421 -> 1423 ms (+4, -6); cold to chat list 1990 -> 1976 ms (-4, -4); cold qml_ready 992 -> 988 (-8, -4); instructions:u to the first frame 7937M -> 7940M (+9M, +26M); task-clock 1474 -> 1475 ms (-10, +9).
  - Cold's -14 ms is beyond that row's A/A, so paired by round: -52 +16 -33 -8 -2 +2 ms (median -5, lower in 4/6; -5 ms mean without round 1, where both main launches were the run's highest). Warm by round: median +2. So batch 2 is speed-neutral, like batch 1; no speed claim.
  - linuxlt after: perf_event_paranoid 4 (revert timer armed at 13:50 UTC as well), the copies removed, no ost-desktop.
- Built so far (step 2, batch 3, on main d96e44fb4, rebased onto batch 2): the next 30 listed files typed by the generator, none by hand: EnrollmentDone, InviteDialog, AiPopover, AutoLocationDialog, NoiseSuppressionChoice, ImageLightbox, ChannelAgentToast, LiveStreamPlayer, RttBox, ListCard, UrlPreviewCard, HoverBar, EventStagePreview, CaptionStylesPane, ChildWindowTitleBar, TestCallReport, ChatNotesTab, CaptionsPopout, RoomAutoExit, RetryScreen, CallAlert, PptLiveStage, TeamActionDialog, CopilotPane, VideoTileMenu, VoiceCaptureDialog, PersonalPhotosTab, LoopPage, LoopCard, SuggestedActionsRow.
  - remap_rich_text_ids.mjs moved 1 allowlist id (CallAlert).
  - qmllint: CI's 6.10.2 (ghbuild qmllint, run 50817773387) 0 above the baseline over the tree; the baseline lowered for 28 of the files (26 from the local 6.10.2, 269 fewer findings; EventStagePreview and LoopPage from CI's counts, 12 fewer: the local Qt lacks QtWebChannel/QtWebEngine).
  - No Rust, JS or QML test pins `theme.` text in these files.
  - theme-untyped.txt is now 18 files.
- Batch 3 measured 2026-12-22 01:10-01:25 UTC, linuxlt QUIET, ost-test1 in spatest, the docs/perf/benchmarks.md method: two GitHub release harness builds per arm, main d96e44fb4 (runs 50817805919, 50932370801) against batch 3 on it (50821155385, 50932370224), each binary's sha256 pinned before the slot and checked again on linuxlt; 6 rounds rotating. (The first slot, 12-21 16:22, stopped at its builds gate: two builds weren't made yet.)
  - Medians, main -> batch 3 (A/A main, batch 3): warm to chat list 1408 -> 1412 ms (+7, -2); cold to chat list 1988 -> 1979 ms (-15, -7); cold qml_ready 999 -> 988 (-12, -15); instructions:u to the first frame 7952M -> 7951M (+23M, +25M); task-clock 1472 -> 1469 ms (-4, +10).
  - Every difference is within the same session's A/A (cold paired by round: -19 -14 +9 -4 -35 0, median -9). Speed-neutral, like batches 1 and 2; no speed claim.
  - linuxlt after: perf_event_paranoid 4, the copies removed.
- Left: batch 4 (18 listed files), then AC #2-#5.
<!-- SECTION:NOTES:END -->
