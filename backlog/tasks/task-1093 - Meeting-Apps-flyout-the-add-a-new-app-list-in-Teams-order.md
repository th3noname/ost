---
id: TASK-1093
title: 'Meeting Apps flyout: the add-a-new-app list in Teams'' order'
status: In Progress
assignee:
  - '@claude-meetx'
created_date: '2026-12-24T10:47:00Z'
updated_date: '2026-12-25T04:23:00Z'
labels:
  - parity
  - desktop
  - meetings
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found live 2026-12-24 10:35 UTC (mta slot), Teams desktop 26334.1708.5530.6563 on testpc2 against OST (harness build eb8dd835, linuxlt), both ost-test2 in the same Meet now. The meeting Apps flyout's "add a new app" list, first entries:

Teams: 123 Notetaker AI, 123 Polls & Surveys, 123 Timer and Clock by BlueSky, AI Meeting Notes TeamsMaestro, AI Producer, AIrepoto, AMN Interpreting, ASC Live View, AccureMD, Achievers.
OST: 123 Notetaker AI, 123 Polls & Surveys, 123 Timer and Clock by BlueSky, AccureMD, Achievers, adam.ai, AhaSlides, AI Meeting Notes TeamsMaestro, AI Producer, Aira, AIrepoto, Akouo Interpretation.

Teams' order fits an ordinal (case-sensitive) sort by name: capitals before small letters ("AI", "AMN", "ASC" before "Acc"). OST sorts without case. To be confirmed against more of the list (Teams' flyout showed its first ten).

Evidence (local): ~/.cache/ost-agents/meetx/mta/o/ost-apps-state.txt.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The add-a-new-app list is in Teams' order for the same meeting and account, checked side by side
- [x] #2 A test of the order with names that differ only by case, with a red drill
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Teams' order read live 2026-12-24 13:25 UTC (k620 slot, Teams desktop 26334.1708.5530.6563 on testpc2 as ost-test2, alone in a meeting: More > Get more apps and agents > Apps pane, Add a new app). Teams lists ten there, no more (scrolled to the end): 123 Notetaker AI, 123 Polls & Surveys, 123 Timer and Clock by BlueSky, AI Meeting Notes TeamsMaestro, AI Producer, AIrepoto, AMN Interpreting, ASC Live View, AccureMD, Achievers. Upper case before lower case (ASC Live View before AccureMD; AIrepoto before AccureMD): ordinal, case-sensitive, not localeCompare (which puts AccureMD and Achievers first among the A's).

Built 2026-12-24 on 66b6d9092 (branch task-1093-meeting-apps-order, f6a2c4998, local): the pane's add list moves into desktop/qml/meeting_apps.mjs (addableApps, byName: by character code, as Teams). desktop/tests/meeting_apps.test.mjs: Teams' ten in its order, names differing only by case (ABC, Abc, aBc, abc), umlauts (Zebra, apple, zoo, Äpfel, Öl), once each and none already a tab: 4 of 4 pass; node --test desktop/tests: 706 pass; remap_rich_text_ids clean; quick-check all passed. Red drill (byName as localeCompare): node --test "✖ the add list is in Teams' order, capitals before small letters", "✖ names that differ only by case sort capitals first", "✖ letters with an umlaut sort by their character code, after z" (pass 1, fail 3). #1 (side by side with Teams) stays open for the live check.

Correction: node --test desktop/tests on the final tree (with the umlaut test): 707 of 707 pass (the 706 above was before that test).

Built so far (#958): the add-a-new-app list in meeting_apps.mjs, sorted by name by character code as Teams does, each app once and none that is already a tab. Its node tests use the ten names read in Teams on 2026-12-24 (criterion #2, with its red drill). Rebased onto main f4aa3826e as 5eac93ff2. Still open: criterion #1, the side-by-side live check of the same meeting and account in OST and Teams, which needs a slot.
<!-- SECTION:NOTES:END -->
