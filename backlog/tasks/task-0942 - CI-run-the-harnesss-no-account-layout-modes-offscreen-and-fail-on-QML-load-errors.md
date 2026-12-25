---
id: TASK-0942
title: >-
  CI: run the harness's no-account layout modes offscreen and fail on QML load
  errors
status: Done
assignee:
  - '@test-infra'
created_date: '2026-12-21T11:25:00Z'
updated_date: '2026-12-24T19:51:00Z'
labels:
  - ci
  - tests
  - desktop
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A QML file the app's module doesn't list (desktop/build.rs' qml files) loads nowhere, yet CI passes: qmllint reads the files on disk, qmltestrunner tests load desktop/qml directly, and cargo's tests never start the app (#839's MeetingChatCard.qml, caught by the coordinator; #836 makes an unlisted desktop/qml file a build error, which covers that case but not a type the module can't resolve). A harness build in CI should also run every --*-test=layouts-style mode that needs no account (the first: --meeting-chat-card-test=layouts, TASK-0931), offscreen (QT_QPA_PLATFORM=offscreen, a throwaway never-signed-in profile, OST_NO_KEYRING=1), and fail on any "is not a type" or "Cannot" line in its output, and on a mode that doesn't reach its DONE line. The general guard for module-membership and load-order bugs. Likely owner: the CI agent.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 CI (ci.yml, or agent-build.yml's harness kind) runs each no-account harness mode offscreen against the build it made, with a time limit, and the job fails on an "is not a type" / "Cannot" line or a missing DONE line
- [x] #2 The modes it runs are found, not listed by hand (e.g. a harness-flags marker for no-account modes), so a new one is covered without a CI change
- [x] #3 Red-drilled: a QML file dropped from build.rs' list, and a broken type in a covered component, each fail the step
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built (2ef60a0e8):
- A mode file that needs no account says so after its harness-flags line, with its flags and its pass line: `// harness-no-account: --meeting-chat-card-test=layouts => MCC-DONE 0`. It is the only mode today that needs no account; --pause-test=layouts needs an account's teams.
- tools/ci/no-account-modes.sh finds every such line and runs each one against the build:
  - offscreen, with Qt's software renderer;
  - in a never-signed-in home of its own (HOME and the XDG folders, a 0700 runtime folder, OST_NO_KEYRING=1);
  - with a time limit (OST_MODE_TIMEOUT, 120 s).
- A run fails on an "is not a type" or "Cannot " line, a missing pass line, a non-zero exit or the time limit. No marked mode at all is exit 2, never a pass.
- Build and test runs the script. Lint runs its tests (tools/ci/test_no_account_modes.sh, with a stand-in app that refuses any other environment). docs/desktop.md says how to mark a mode.

Measured on GitHub (app-steps, only this step after the set-up and the build), run 51564284095: "ok   --meeting-chat-card-test=layouts (..., exit 0, 30s)", "no-account-modes: 1 run(s), all passed"; the step took 30 s, so no split is needed.

Red drills (the same step; drill-verdict reads cargo tests, so these are the step's own lines):
- (a) MeetingChatCard.qml dropped from build.rs' list and from desktop/qml (only dropping it from the list now stops the build, TASK-0938), run 51564287565: "load: ...SettingsView.qml:2118:17: MeetingChatCard is not a type", "no-account-modes: 1 run(s), FAILED", step rc 1.
- (b) an unknown type in MeetingChatCard.qml, run 51564291069: "load: ...MeetingChatCard.qml:18:5: NoSuchMeetingChatPart is not a type", "no-account-modes: 1 run(s), FAILED", step rc 1.

Review (Codex, #941, no-account-modes.sh:64): `timeout` sent only TERM, so an app whose GUI thread hangs would never handle it and the job would hang until GitHub's own limit. Now `timeout -k 10` (KILL 10 s after the limit). New test: a stand-in that ignores TERM (`trap '' TERM; exec sleep 60`) ends as FAIL with exit 137 within 20 s, under an outer `timeout 25`. Drill (laptop, the -k removed): "FAIL: a mode that ignores TERM gave 124 after 25s, expected 1 with exit 137 within 20s".
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
CI's Build and test now runs every harness mode marked harness-no-account offscreen against the build it made (tools/ci/no-account-modes.sh): in a never-signed-in home of its own, with a time limit (TERM, then KILL 10 s later). It fails on an "is not a type" or "Cannot " line, a missing pass line, a non-zero exit or the time limit, and no marked mode at all is exit 2. The modes are found from their marker lines, so a new one is covered without a CI change. Red-drilled with a QML file dropped from build.rs and a broken type in a covered component; the script has its own tests in Lint.
<!-- SECTION:FINAL_SUMMARY:END -->
