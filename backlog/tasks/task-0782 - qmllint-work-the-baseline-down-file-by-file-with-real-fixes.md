---
id: TASK-0782
title: 'qmllint: work the baseline down file by file with real fixes'
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-13T20:11:00Z'
updated_date: '2026-12-24T04:54:00Z'
labels:
  - qml
  - lint
dependencies: []
references:
  - tools/lint/qmllint-baseline.json
  - tools/lint/qmllint.py
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
tools/lint/qmllint-baseline.json holds the QML findings that predate the lint check (32,842 in 353 files on main 44028459). It may only shrink, but nothing was shrinking it. Shrink it file by file by fixing the findings properly: typed properties, required properties for delegate roles, pragma ComponentBehavior: Bound, qualified lookups (root.x, id.x), typed theme references, correct imports. No dodges: no bracket indexing to hide an access, no untyped var detours, no qmllint disable comments or other suppressions. Every change is behaviour- and look-neutral and makes nothing slower. Files an open PR touches are skipped until it merges. Findings that cannot be fixed properly (qmllint limitations, the Rust backends until qmllint sees their types (TASK-0664, #408), the theme where it needs TASK-0666s coordinated change) stay, with the reason recorded here.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each PR lowers the baseline only for the files it changes, by fixing findings, with each files before/after counts in its body, and raises no count
- [ ] #2 No lint dodges: no bracket indexing, untyped var detours, qmllint disable comments or suppressions
- [ ] #3 Each change is behaviour- and look-neutral: node --test desktop/tests and the QML lint (CIs qmllint 6.10.2) pass, and non-trivial changes are live-checked with the harness on a build box
- [ ] #4 Nothing gets slower than main: no lazily created object or binding becomes eager
- [ ] #5 Findings left in the baseline that cannot be fixed properly are listed here with the reason
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Per file, in files no open PR touches, largest first: a typed theme on the root (readonly property Theme th: theme) with reads as <root>.th.x; pragma ComponentBehavior: Bound after checking it changes no run-time resolution (delegates with required properties only, no Loader content reading the Loader's own properties, no outer id shadowing a property its components read, no inline component used from another file); delegate children and parent.parent chains read through ids; as-casts where a Loader or Repeater item has a type; untyped holders typed or removed.
2. Check per file: CI's qmllint 6.10.2 through tools/lint/qmllint.py (no category may rise), node --test desktop/tests/*.test.mjs, qmlcachegen's compile report (qmllint --compiler warning) main vs branch.
3. Per batch: release + .deb builds of main and the branch for the size delta (cap: about 5 MB cumulative, coordinator 2026-12-13), and qmlprofiler creation times of the changed views, main vs branch alternating on one box.
4. Small PRs of related files, each lowering the baseline for exactly its files.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Left in the baseline on purpose (2026-12-13):
- backend, chatBackend, callBackend, settingsBackend, filesBackend, appHostBackend, calendarBackend: Main.qml's Rust backends read by context lookup; they can be typed once qmllint sees com.ost.desktop's types (TASK-0664, #408).
- The one typed theme lookup per file (readonly property Theme th: theme): it goes with TASK-0666's coordinated change.
- Mri, Presence and IconCache (singletons) and RichText and VideoFrame (com.ost.desktop types): the source tree has no qmldir for qmllint, so these reads stay unresolved until the lint gets the module's description (TASK-0664).
- Reads through a Repeater's itemAt() or a ListView's currentItem/itemAtIndex() when the delegate is anonymous, Window attached through an id (qmllint 6.10 does not resolve it), stored closures in var properties (use-proper-function), and duck-typed calls on the focus item.
Found while fixing, not fixed here because the fix changes behaviour (to file separately):
- EventsView.qml registration form Field: Accessible.name reads parent.parent.label, one level too far, so the read-only fields have no accessible name.
- ProfileCard.qml: setHover.pressed reads a property HoverHandler does not have, so the Settings button's pressed colour never shows.
- AgendaTimerRow.qml: titleInput.preedit is not a TextInput property (preeditText is), so the title placeholder ignores IME composition.

Progress (2026-12-14):
- 78 files in 16 PRs: #537-#542 (18 files) and #549-#558 (60), each lowering only its own files' baseline to CI's qmllint 6.10.2 counts, no category raised. Together about 11,860 findings to about 1,000; qmlcachegen's uncompiled bindings in the batch 2-4 files 12,564 to 2,858.
- Held out: JoinTeamPage (until #547 merges), ContentCameraDialog (until #548, merged), SharingControlBar (with the pragma, qmllint 6.10 types Window.screen as QObject, so missing-property would rise 3 to 7; 6.11 resolves it).
- Size, all 79 files on one base: stripped release + test-harness binary +4,424,320 bytes, .deb +605,430, installed +4,320 KiB.
- Speed: qmlprofiler on the events, recaps and OneDrive home flows (winpc, 3 alternating rounds) and a creation bench (each view made 20-50 times per round, release + test-harness builds, offscreen; 3 rounds, 10 for the unclear views): no view slower than main beyond noise. Across all views the work alone leans slightly slower (46 of 73 views, sum +0.2%); typing Theme.hc() and onFill() (#570) makes it 3.1% faster than main.
- Codex found two statement joins (a line starting with `(x as T)` after an unterminated one, #537 and #539); fixed with the cast as its own statement, and no other case in the 82 commits.
- Bugs the lint found, each fixed in its own PR with a test and checked against Teams: a later task (#567, pressed fills; live with the real pointer), a later task (#568, IME preedit), a later task (#569, registration field names), a later task (#547, join by code: the page threw, the request was refused and the reply was misread; live), a later task (#548, held fill) and a later task (a private team's code: preview and Join, to do) came out of those checks.
- Still in the baseline: the Loader-row files (SearchView, SearchSuggest, OdslCards, SuggestedActionsRow, ThreadsPane) need their Loaders' content restructured to pass `row`/`entry` in; the reads of Main.qml's Rust backends wait for #408; the next files continue in measured batches up to about 10 MB of total binary growth (coordinator, 2026-12-14), each with no view slower and no overall lean slower than main.

- The one `readonly property Theme th: theme` per file (about 300 findings) stays, as the floor of this task: CallWindow and PreJoin make their own Theme (dark for "Always use dark theme for calls and meetings"), and every file drawn in them must get that one by context, so a single app-wide Backends.theme would be wrong (coordinator, 2026-12-24).
<!-- SECTION:NOTES:END -->
