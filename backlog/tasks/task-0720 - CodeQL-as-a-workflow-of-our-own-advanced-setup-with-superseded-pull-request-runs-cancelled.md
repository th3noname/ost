---
id: TASK-0720
title: >-
  CodeQL as a workflow of our own (advanced setup) with superseded pull request
  runs cancelled
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-12T01:48:00Z'
updated_date: '2026-12-24T06:06:00Z'
labels:
  - ci
  - security
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
GitHub's default setup runs CodeQL on every push to a pull request and never cancels a superseded run: about 106 superseded runs a day, ~32 runner-hours, on a runner pool that already makes pull requests wait (TASK-0668). A workflow of our own analyses exactly what default setup does (actions, c-cpp, javascript-typescript, python, rust; the default query suite; build mode none; categories /language:<language>, so existing alerts and dismissals keep their keys) and cancels a pull request's older run when a newer push arrives, never on main. Randy approved this (B2 of the CI review). GitHub refuses advanced-setup uploads while default setup is on, so the coordinator turns default setup off right before the merge.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A CodeQL workflow analyses actions, c-cpp, javascript-typescript, python and rust with the default suite, build mode none and categories /language:<language>, on pushes to main, pull requests to main and weekly
- [ ] #2 A pull request's newer push cancels its older CodeQL run; runs on main never cancel each other; every job has a timeout
- [x] #3 After the switch, the analyses on main carry the same categories and no open alert closes and no dismissed alert reopens because of new keys
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. .github/workflows/codeql.yml: the five languages, default suite, build-mode none, category /language:<language>, codeql-action pinned at v4.39.5 (CodeQL 2.27.6, as default setup today), PR-only cancel-in-progress, 60-min timeout, push/PR/weekly triggers.
2. Docs that said "default setup" point at the workflow.
3. Before the switch: snapshot of code scanning alerts (3 open, all Scorecard; CodeQL: 0 open, 22 dismissed in /language:rust, 19 fixed).
4. PR: everything green but its own Analyze uploads, which GitHub refuses while default setup is on.
5. Switch: the coordinator turns default setup off, re-runs this PR's Analyze jobs; their PR analyses compare against main's default-setup analyses under the same categories (no new alerts = same keys); merge.
6. Proof: the first push-to-main run after the merge; its analyses carry /language:<language>, and the alert snapshot is unchanged (no open alert closed, no dismissed alert reopened).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Default setup today (gh api .../code-scanning/default-setup and /analyses): languages actions, c-cpp, javascript-typescript, python, rust (javascript and typescript are aliases); query_suite default; threat_model remote; build-mode none for all; runner ubuntu-latest; CLI 2.27.6; categories /language:<language>; analysis_key dynamic/github-code-scanning/codeql:analyze.
- The pinned codeql-action (915412ff, v4.39.5, as scorecard.yml) bundles CLI 2.27.6 (its src/defaults.json): the same rules.
- Alert snapshot before the switch: open 3 (#71, #65, #64, all Scorecard); CodeQL open 0, dismissed 22 (all /language:rust), fixed 19 (12 rust, 7 javascript-typescript).

Closing sweep 2026-12-24: #1 and #3 on main (082a159e5): .github/workflows/codeql.yml, push run 51517710848 and schedule run 50964301995, and main's code-scanning analyses under /language:* with the 22 dismissed alerts still dismissed. Not proven: #2, 26b9d2fce puts every main push in one concurrency group, so a newer main push drops a pending main run; the criterion says main runs never cancel each other.
<!-- SECTION:NOTES:END -->
