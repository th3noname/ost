---
id: TASK-1047
title: >-
  Harness modes that write settings write the device's desktop.json: give each
  run a settings file of its own
status: Done
assignee:
  - '@test-infra'
created_date: '2026-12-24T02:31:00Z'
updated_date: '2026-12-24T21:04:00Z'
labels:
  - testing
  - harness
dependencies:
  - TASK-0778
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in TASK-0778 on 2026-12-24: OST's settings file (desktop.json, backend.rs settings_path) belongs to the device, not to the profile; every OST_PROFILE on a PC shares it. A harness mode that writes a setting (theme, background, camera, devices, layout and the like) changes it for every profile on that PC and for whoever runs OST there next. Putting the value back at the end doesn't cover a crash, a kill or two runs at once.

Built so far: TASK-0778 added OST_HARNESS_SETTINGS (read by test-harness builds only: a settings file of the run's own), and its two Style my room modes refuse to run without it or in the default profile (main.rs style_my_room_test_error, with a test and a drill). A first grep finds 28 HarnessMode_*.qml files calling setSetting, setBackground, setCameraDevice or setTheme; some may only read or only write in memory, so the list must come from the code.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every harness mode that writes a setting is listed with the settings it writes, read from the code
- [x] #2 Each of them refuses to run without OST_HARNESS_SETTINGS (or no longer writes settings), with a test of the refusal and a drill that goes red without it
- [x] #3 The harness runners and slot scripts that start those modes give them a settings file of their own, and the parity brief's harness section says so
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. List the modes that write a setting (grep of the writers, then of the modes that call them).
2. Solve it in one place, where a harness run starts: the run gets its own config folder (a copy of the device's settings) and desktop.json, ddv.json and the autostart entry go there.
3. At the run's end, fail (exit 6, HARNESS-CONFIG-CHANGED) when a file under the device's config changed.
4. Unit tests, and a red drill judged by bin/drill-verdict.
5. The parity brief's harness section.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Modes that write a setting today (grep on origin/main ad9543e80; the writers are update_settings, set_setting, setDdvEnabled, set_autostart, saveRegionalAndRestart and check_for_updates; then the HarnessMode_*.qml files that call them):
- about_test: checkForUpdates
- appearance_test, settings_test: theme
- attach_media_test: photosUxSetting
- call_bar_test, group_call_nmc, join_test, meeting_window_test, meetnow_parity_test: newMeetingControls (join_test also cameraDevice)
- call_toast_test: notificationSize
- camera_controls_test: autoCameraControls
- chatlist_menu_test: listWidthVw
- cqf_setting_test: callQualitySurvey
- ddv_test: ddv.json (setDdvEnabled)
- denoise_test: videoDenoising, cameraDevice
- editor_test: editorCritiques
- embedded_apps_test, open_file_test: fileOpenIn
- files_links_test: askDownloadLocation, linkBrowser
- leave_confirm_test: leaveConfirmation
- notif_banner_test: notificationCorner, notificationSize
- regional_test: regionalTest and the regional settings (saveRegionalAndRestart)
- reorder_test: singlePointReordering
- spatial_audio_test: spatialAudio
- stationary_test: deviceHomeBuildingId
- tab_perms_test: appDevicePermissions
- translation_test: translationKnown, translationMode
- voice_isolation_test: noiseSuppressionMode
- better_together_test: the paired devices (betterTogetherUnpair)

That is 29 modes. Solved for all of them at once rather than one mode at a time: see the commit. Still device-wide, and not in this task: the calendar and podcast QML Settings files (calendar.ini, podcast.ini) in Qt's AppConfigLocation, ~/.config/OST.

Built (a37359fa3): every harness run starts in a config folder of its own (desktop/src/harness_config.rs, called once in main before any thread). The folder is a 0700 copy of the device's desktop.json and ddv.json in OST's runtime folder. OST_HARNESS_CONFIG and OST_HARNESS_SETTINGS point at it (a file already given in OST_HARNESS_SETTINGS is kept); settings_path, ddv.json and the autostart entry use it. No mode can run without it: without a runtime folder the run is refused (exit 2). At the run's end a file added, removed or changed under the device's ~/.config/ost or its autostart entry is named (HARNESS-CONFIG-CHANGED:) and the run exits 6.

Tests and drill (GitHub, harness-tests filter harness_config):
- base run 51556073041: "BASE OK: 4 ran, 0 failed"
- drill run 51556076345 (the end check no longer fails a run): "RED: harness_config::tests::a_run_that_changed_the_devices_config_fails; also failed: harness_config::tests::the_same_length_but_other_bytes_is_a_change (4 of 8)"

Runners and slot scripts need nothing (a seeded desktop.json is copied at the start, and OST_HARNESS_SETTINGS is kept); the parity brief's harness section says so (HARNESS CONFIG, A FOLDER PER RUN).

Additions after review (fd0b673b6):
- A change made before a Save and restart now also fails the run. It is kept in the run's folder (config-changed.txt) for the last process.
- A finding now says the device's config "changed during this harness run (by it, or by another OST on this PC)".
- calendar.ini and podcast.ini are filed as a task of their own (low).

Checks on 14d3a7021 (GitHub):
- unit tests, run 51567739671: "BASE OK: 5 ran, 0 failed"
- restart drill (the findings are no longer kept across a restart), run 51570471115: "RED: harness_config::tests::a_change_before_a_restart_still_fails_the_run_at_its_end (2 of 10)"
- clippy, run 51570726902: green
- end to end, offscreen, no account: --notif-banner-test writes notificationCorner and notificationSize, on a seeded desktop.json.
  - Run 51567733181: "E2E rc=0 sha-before=0f4f87db4567232a sha-after=0f4f87db4567232a same=yes banners=5 run-folders-left=0".
  - Drill, settings_path without its OST_HARNESS_SETTINGS branch, run 51567735095: "E2E rc=6 ... same=no", with HARNESS-CONFIG-CHANGED for .../ost/desktop.json (changed) and .../ost/.desktop.json.lock (added).

Review round 2 (Codex, harness_config.rs:70 and :177), 2026-12-24:
- The config folder itself may be a link (it is followed: std::fs::metadata for the roots); links inside it are still copied as links, never followed (symlink_metadata for children).
- Another account's window started from a harness run gets OST_HARNESS_CHILD=1 and none of the run's OST_HARNESS_CONFIG / OST_HARNESS_SETTINGS, so it isolates itself into a folder of its own instead of sharing the run's; outside an isolated run its environment is left alone.
- Checks (GitHub, harness-tests harness_config): base run 51626741136, 9 ran, 0 failed. Drill: roots read with symlink_metadata, run 51626813274: RED in exactly a_config_folder_that_is_a_link_is_followed (8 passed, 1 failed). Drill: the mark never set (if isolated && false), run 51626913667: RED in exactly another_accounts_window_from_a_run_gets_the_mark_not_the_runs_folder (8 passed, 1 failed). The drills were not committed; the tree was restored from a copy.

Review round 3 (Codex, src/api/ddv.rs:62), 2026-12-24: a window for another account that an isolated run started is no harness run (it gets no harness flags), so ddv.json, chosen by harness_run(), went to the device's file. Now the desktop marks the process when it isolates itself (harness_guard::set_config_isolated) and ddv's path asks config_isolated() (a harness run, or that mark) through one helper, own_folder.
Every path chosen by the harness, checked (grep over src and desktop/src for harness_run() and the test-harness feature): ddv.json was the only file chosen by harness_run(); desktop.json (settings_path) and the autostart entry (harness_config::own_path) follow OST_HARNESS_SETTINGS / OST_HARNESS_CONFIG themselves, which isolate sets in the child as in the run, so they needed nothing. The other harness_run() uses (harness_guard's request checks, the web views' guard script, main's isolate call) choose no file. Caches, logs, state and the profile folders are not the device's config and outside this task; calendar.ini and podcast.ini have a task of their own.
- Checks (GitHub, harness-tests own_folder): base run 51634128940, "BASE OK: 4 ran, 0 failed". Drill: own_folder asking harness_run() again instead of config_isolated(), run 51634146875: "RED: api::ddv::net_tests::ddv_own_folder_in_a_window_a_run_started (2 of 7)". Drill: own_folder without its config_isolated() check (the folder taken whether isolated or not), run 51645020786: "RED: api::ddv::net_tests::ddv_own_folder_only_when_isolated (2 of 7)". Neither drill was committed; ddv.rs was restored from a copy.

The marker (a75ebd770, 9280cbea7): --notif-banner-test has a harness-no-account line, so CI's no-account step (tools/ci/no-account-modes.sh, TASK-0942) runs it offscreen; it ends with NBT-DONE <failures>, where a report without the call, the meeting and the first message, or a setting not back as it was, is a failure. (Teams shows three banners, generateUpdatedActiveState; the @mention, fourth, waits off screen. The first CI run, 51643840274, failed on a check of four, now fixed.)
- Base (GitHub, app-steps 4,12), run 51647180134: "no-account-modes: 2 run(s), all passed" (--meeting-chat-card-test=layouts and --notif-banner-test).
- Drill, settings_path without its OST_HARNESS_SETTINGS branch, run 51643851030: step 12 red; both modes exit 6 with HARNESS-CONFIG-CHANGED for .../ost/desktop.json and .../ost/.desktop.json.lock (added). (A harness-mode run, not a cargo or Qt test: judged from the step's log, which bin/drill-verdict doesn't read.) Not committed; backend.rs restored from a copy.

Review round 4 (Codex, harness_config.rs:185), 2026-12-24: a window that restarted itself reuses its own folder (own_path) and returned before the run was marked isolated, so after a restart config_isolated() was false and ddv.json, the autostart entry and the rest went back to the device's files. Now isolate() marks the run in both branches (isolate_in, one mark at the end); the other early returns are harmless: outside a harness run nothing is isolated, and without a config folder the run is refused before anything is written.
- Checks (GitHub, harness-tests harness_config) on b89af40b1: base run 51664069786, "BASE OK: 11 ran, 0 failed". Drill: the mark moved back into the new-folder branch only, run 51664079934: "RED: harness_config::tests::a_window_that_restarted_itself_is_marked_isolated_too" (10 passed, 1 failed).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Every harness run now reads and writes OST's settings in a config folder of its own (desktop/src/harness_config.rs): a 0700 copy of the device's desktop.json and ddv.json, with settings_path, ddv.json and the autostart entry pointing there. A run that changed the device's ~/.config/ost or its autostart entry fails at its end with exit 6 and a HARNESS-CONFIG-CHANGED line, a change made before a Save and restart included. That covers all 29 setting-writing modes at once. A linked config folder is followed, links inside it are kept as links. Another account's window that a run starts is marked OST_HARNESS_CHILD and isolates itself, its ddv.json included (own_folder asks config_isolated()). --notif-banner-test runs offscreen in CI's no-account step, so the guard and a mode it guards are checked on every PR. Unit tests and red drills are in the notes, every one on GitHub; calendar.ini and podcast.ini, still device-wide, have a task of their own (low).
<!-- SECTION:FINAL_SUMMARY:END -->
