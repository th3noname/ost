---
id: TASK-0590
title: >-
  QML: one presence mapping, one HTML escaper, and the base-property overrides
  qmllint flags (Q25 overall #31)
status: In Progress
assignee:
  - '@task-0590-agent'
created_date: '2026-12-08T00:06:00Z'
updated_date: '2026-12-08T09:13:00Z'
labels:
  - maintainability
  - qml
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Q25 audit overall pass #31 (TASK-0569 AC #17): what is left after TASK-0569 (c). Presence names are mapped to kinds and labels in several places (Rust, C++, QML), and HTML is escaped by hand in many QML files (TitleBar, MeetingForm and others) and in richtext.cpp; the audit counted 35+ escapers, some without attribute escaping. qmllint also flags QML properties that override a Qt base property with another type (an Item's state or clip, a Window's active, a MediaPlayer's playing), which the baseline hides.

Built so far: TASK-0569 (c) fixed the concrete bugs the audit named (FileViewer's Close pressed state, DetailsPane's stale details answers and a reply's screen-reader name, PreJoin's join menu screen-reader name, MeetingForm reading Graph's weekday names and dates with a time). Rejected there: TitleBar.presenceKind maps only the status menu's own keys (never InACall), and CallsView's day window is Teams' call history rule (measured, 438547), not message_date's.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Presence kinds and labels come from one shared helper in QML (and one in Rust), and every view that shows presence uses it
- [ ] #2 HTML text and attributes in QML and richtext.cpp go through one escaper (theme.esc or html_safe), with a test for quotes, ampersands and angle brackets
- [ ] #3 No QML property overrides a Qt base property with another type, and qmllint's baseline allows none of that category
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
PR #306 (presence): Presence.qml singleton + presence.mjs tables (kinds, statuses, label, activityLabel) used by PresenceBadge, Main's tray, TitleBar, ProfileCard, PersonalPeopleView, PreJoin rooms and CastWindow; Rust teams_cli::api::presence::{Kind, statuses, label} used by the tray menu, the TUI and the busy rule. AC #2 and #3 are in PRs #307 and #305; #307 closes the task.
<!-- SECTION:NOTES:END -->
