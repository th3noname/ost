---
id: TASK-0938
title: A QML or JS file in desktop/qml that build.rs does not list fails the build
status: Done
assignee:
  - '@ci-agent'
created_date: '2026-12-21T08:10:00Z'
updated_date: '2026-12-24T03:09:00Z'
labels:
  - ci
  - desktop
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
desktop/build.rs builds in only the .qml and .js files its lists name. For one in desktop/qml that no list has, it printed a cargo warning and built on, so a new component (test-infra's SearchCarousel.qml, 2026-12-21) was silently left out of the binary, and a Loader that names it found nothing at run time. A warning in a long build log is easy to miss; the build should stop and say which file to add to which list.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A .qml or .js file in desktop/qml that none of build.rs's lists has (the main list, the harness list, the singletons, the harness modes) stops the build with an error naming the file and the list to add it to
- [x] #2 Unit tests cover the check (what counts as unlisted, and the message), and a red drill shows a build with an unlisted file fails
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. desktop/src/qml_list.rs, shared by build.rs and the crate's tests (as qml_cache_key.rs is): which .qml/.js files no list has, and the error naming each and its list.
2. build.rs: replace the cargo warning with that check; exit 1 with the error.
3. Unit tests in main.rs (qml_list_tests).
4. ghbuild: harness-tests filtered to qml_list (the build plus the tests), and a red drill: clippy on a snapshot with an unlisted qml/RedDrillUnlisted.qml, which must fail with the error.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Box test, ghbuild harness-tests filtered to qml_list (run 50757991642, 2026-12-21 08:3x UTC): the test-harness build with the check passes, and both qml_list tests pass (2 run).
- Red drill, ghbuild clippy on this branch plus an unlisted desktop/qml/RedDrillUnlisted.qml (run 50761493353): the build stops at the build script ("failed to run custom build command for ost-desktop", exit status 1) with:
  error: desktop/qml has files that desktop/build.rs doesn't list, so they wouldn't be built in (a Loader or a type that names one would find nothing at run time):
    desktop/qml/RedDrillUnlisted.qml: add "qml/RedDrillUnlisted.qml" to `qml` in desktop/build.rs (to `harness_qml` if only test-harness builds use it)
  Before this change the same file was a cargo warning and the build went on.
- main at 4f28ab243 has no unlisted file (863 .qml/.js files), so nothing on main breaks.
- coverage.yml leaves qml_list.rs out as test code, as it does qml_cache_key.rs (lint.sh cov).

- 2026-12-24 (test-infra, closing check on main c086318e5): qml_list.rs, its use in build.rs and qml_list_tests are on main.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A .qml or .js file in desktop/qml that desktop/build.rs doesn't list now stops the build, naming the file and the list to add it to, instead of a cargo warning and a component missing at run time.

- desktop/src/qml_list.rs (shared by build.rs and the tests): unlisted() and error().
- Tests: qml_list_tests in main.rs; ghbuild harness-tests run 50757991642. Red drill: run 50761493353 with an unlisted RedDrillUnlisted.qml fails at the build script with the error.
<!-- SECTION:FINAL_SUMMARY:END -->
