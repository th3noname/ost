---
id: TASK-1114
title: >-
  teams_desktop.sh: the Teams PC is named, never assumed, and cdp-off reads back
  that the debugging port is off
status: Done
assignee:
  - '@test-infra'
created_date: '2026-12-24T17:37:00Z'
updated_date: '2026-12-24T17:40:00Z'
labels:
  - testing
  - perf
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
tools/perf/teams_desktop.sh drives Teams desktop on a test PC over ssh. Its host was fixed (testpc1) in some places and the build lock and the records named testpc1 even when a caller pointed it elsewhere, so a run on testpc2 could take testpc1's lock and label its records testpc1. And cdp-off only printed a status: on 2026-12-24 a runner's own read-back of the debugging port failed silently (a quoting error read as off) and Teams on testpc1 kept --remote-debugging-port until another agent's run found it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The Teams PC comes from TDHOST, which is required: without it the script refuses to run and names the variable; the ssh target, the build lock, the load note, the records' host and teams_cdp.mjs' --host all follow it
- [x] #2 cdp-off reads back, with a fixed marker, both the user environment variable and the command lines of the running ms-teams and msedgewebview2 processes; it prints off, on or NOT READ BACK and exits non-zero unless off
- [x] #3 The docs' examples set TDHOST
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- TDHOST is required (`${TDHOST:?...}`); the ssh target, wslbuild.$TDHOST.lock, the load note, the records' host and teams_cdp.mjs' --host follow it.
- cdp-off reads back over ssh with PowerShell as -EncodedCommand (no quoting to lose): ENV=[the user variable] PROCDBG=[ms-teams/msedgewebview2 processes with remote-debugging-port in their command line] PROCS=[all]; prints "cdp-off READBACK: off" (exit 0), "on ..." (exit 1) or "NOT READ BACK ..." (exit 2: a missing marker is never off).
- tools/perf/test_teams_desktop.sh (CI step): the refusal without TDHOST, and the verdict on six samples. Drills: the marker check removed gives 3 FAIL lines (PowerShell's error text, empty, ENV only all read as "on ( )" instead of NOT READ BACK); TDHOST defaulted to testpc1 gives "FAIL: without TDHOST: rc 0".
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
teams_desktop.sh now needs its Teams PC named (TDHOST) and checks that cdp-off really turned the WebView2 debugging port off.

- Everything that named testpc1 (ssh, the build lock, the load note, the records' host, teams_cdp.mjs --host) follows TDHOST; without it the script refuses.
- cdp-off reads back both the user environment variable and the running Teams processes' command lines, behind fixed markers, and exits non-zero unless they are off; a failed read is NOT READ BACK, never off.
- New tools/perf/test_teams_desktop.sh in CI; README examples set TDHOST.

Tests: bash tools/perf/test_teams_desktop.sh (all passed); both drills red as noted.
<!-- SECTION:FINAL_SUMMARY:END -->
