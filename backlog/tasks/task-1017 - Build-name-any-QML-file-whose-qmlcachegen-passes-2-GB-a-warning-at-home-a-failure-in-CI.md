---
id: TASK-1017
title: >-
  Build: name any QML file whose qmlcachegen passes 2 GB (a warning at home, a
  failure in CI)
status: Done
assignee:
  - '@test-infra'
created_date: '2026-12-23T04:08:00Z'
updated_date: '2026-12-23T05:47:00Z'
labels:
  - build
  - ci
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-0991 (2026-12-23): Qt 6.10.2 qmlcachegen ahead-of-time compiler took 8.9 GB RSS for the release branches unsplit 1.7 MB HarnessTimers.qml (20 of 20 runs, 27-29 s; --only-bytecode 0.09 GB), and winpc 10 GB WSL OOM-killed it during a test-harness build. Main is fine since TASK-0866 split that file (biggest qmlcachegen 0.66 GB, Main.qml), but nothing stops one QML file growing back into it. The vendored qt-build-utils (vendor/qt-build-utils, already OST-patched for its qmlcachegen stage) runs NUM_JOBS qmlcachegens at once; read each one peak RSS from its own wait4 (getrusage(RUSAGE_CHILDREN) would also count the C++ compiler and cannot name the file). Above OST_QMLCACHEGEN_LIMIT_MB (default 2048): a cargo:warning naming the file and its size, never a failed build for somebody building at home with another Qt. With OST_QMLCACHEGEN_LIMIT_FAIL=1, which CI sets, the build fails naming the file.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each qmlcachegen run reads its own peak RSS (wait4, unix); a file above OST_QMLCACHEGEN_LIMIT_MB (default 2048) gets a cargo:warning with its name and size; a killed qmlcachegen (signal, OOM) says so with the file name
- [x] #2 With OST_QMLCACHEGEN_LIMIT_FAIL=1 the build fails naming every file above the limit; without it the build never fails for memory; ci.yml sets it for the jobs that build ost-desktop
- [x] #3 Red drill on a build box: OST_QMLCACHEGEN_LIMIT_MB=100 warns, and with the CI variable fails, naming the biggest files; the same build at the default limit is clean
- [x] #4 docs/desktop-backend.md (the vendored qt-build-utils changes) and the vendored Cargo.toml comment describe it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-23, testpc1 (Ubuntu 26.04, Qt 6.10.2), main 65bf1f076 plus this branch, `cargo build --locked -p ost-desktop --features test-harness`:
- CI settings (OST_QMLCACHEGEN_LIMIT_FAIL=1, default 2048 MB): rc 0, no guard line, 34 min cold. The largest qmlcachegen is 0.8 GB (HarnessTimers.qml), then Main.qml 0.7 GB.
- OST_QMLCACHEGEN_LIMIT_MB=100: rc 0 in 521 s, 491 warnings, largest first ("qmlcachegen needed 0.8 GB for qml/HarnessTimers.qml (over OST_QMLCACHEGEN_LIMIT_MB=100; TASK-1017)").
- The same with OST_QMLCACHEGEN_LIMIT_FAIL=1: rc 101 in 58 s; the build script panics "qmlcachegen needed more than 100 MB (OST_QMLCACHEGEN_LIMIT_MB) for 491 QML file(s); split them" and lists them.
- The vendored crate's tests (from a copy outside the tree; cargo won't build it in place): 12 of 12 pass. That includes run_measured run against /bin/sh: a SIGKILL reads "killed by signal 9, SIGKILL: out of memory?", and the peak, exit code and stderr are the child's own. Each test fails when its line is broken.
- `--only-bytecode` for harness files: not done. In this build harness files were about 5 of 177 sampled qmlcachegen seconds and 31 of 1,512 cc1plus seconds, out of 34 min. The qmlcachegen phase is 49 s of wall time.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A QML file whose qmlcachegen needs more than 2 GB is now named in the build, as a warning at home and as a failure in CI.

Why: on release/0.6.x the unsplit HarnessTimers.qml needs 8.9 GB in Qt 6.10.2's AOT compiler. That killed winpc's 10 GB WSL during test-harness builds (TASK-0991). Main is fine since TASK-0866; this keeps it that way.

Changes:
- vendor/qt-build-utils: each qmlcachegen runs through run_measured(), which reads the child's own peak RSS with wait4 on unix. compile_measured() returns it, and compile() keeps its old signature.
- After the parallel qmlcachegen stage, each file over OST_QMLCACHEGEN_LIMIT_MB (default 2048) gets a cargo warning with its size. With OST_QMLCACHEGEN_LIMIT_FAIL=1 the build fails and names them all, largest first.
- A failed qmlcachegen's panic says when a signal killed it (SIGKILL: out of memory?) and how much memory it had reached.
- libc is added as a unix dependency of the vendored crate.
- ci.yml sets OST_QMLCACHEGEN_LIMIT_FAIL=1. release.yml doesn't, so a release never fails for memory.
- docs/desktop-backend.md and the vendored Cargo.toml comment describe it.

Tests:
- Box drill on testpc1: clean at the defaults, 491 warnings and rc 0 at 100 MB, rc 101 at 100 MB with the CI variable.
- Unit tests: the list of files over the limit, a SIGKILL'd child, and the peak, exit code and stderr of a child. Each was red-drilled.

Risk: none for people building at home (warnings only). A CI job on a much older or newer Qt could cross 2 GB on a big file; the message names the file to split.
<!-- SECTION:FINAL_SUMMARY:END -->
