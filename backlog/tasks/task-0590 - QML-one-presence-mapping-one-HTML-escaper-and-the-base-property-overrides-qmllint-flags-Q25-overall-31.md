---
id: TASK-0590
title: >-
  QML: one presence mapping, one HTML escaper, and the base-property overrides
  qmllint flags (Q25 overall #31)
status: Done
assignee:
  - '@task-0590-agent'
created_date: '2026-12-08T00:06:00Z'
updated_date: '2026-12-08T09:03:00Z'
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
- [x] #2 HTML text and attributes in QML and richtext.cpp go through one escaper (theme.esc or html_safe), with a test for quotes, ampersands and angle brackets
- [x] #3 No QML property overrides a Qt base property with another type, and qmllint's baseline allows none of that category
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. qmllint 6.11 (property-override) finds the base-property overrides; rename each, and make property-override a category no baseline may allow (tools/lint/qmllint.py). PR A.
2. Presence: presence.mjs tables + Presence.qml singleton for kinds/labels/status menu/activity labels; every QML view uses it. Rust: teams_cli::api::presence::Kind, statuses(), label() for the tray, the TUI and the busy rule. PR B.
3. Escaper: html_text.mjs escape() behind theme.esc (& < > ", as Qt's toHtmlEscaped and html_safe); escapeMarked/markText for search highlights on plain text; replace every hand-written escaper in QML; richtext.cpp's escaped() documented as the same rule; tests in node and rich_text.rs; a guard test against hand-written escapers. PR C.
4. Live check on linuxlt with a test account; CI and Codex on each PR.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Split into three PRs: #305 (AC #3, property overrides), #306 (AC #1, presence), #307 (AC #2, escaper; carries this task file).

AC #3: Qt 6.10's qmllint (CI) has no check for this; Qt 6.11.2's property-override found 9 (ComposeBox/VideoClipCard clip, NotificationBanners active, SettingsView preview playing, JoinTeamPage state, Conversation photo box scale, CallHealthPane enabled(), UnparkDialog Btn enabled, VideoItemTest rows). All renamed or dropped; 6.11 now reports 0. tools/lint/qmllint.py: NEVER = {property-override}, which fails with any version and is refused by --update.

AC #1: Presence.qml singleton + presence.mjs tables (kinds, statuses, label, activityLabel) used by PresenceBadge, Main tray, TitleBar, ProfileCard, PersonalPeopleView, PreJoin rooms, CastWindow. Rust: teams_cli::api::presence::{Kind, statuses, label}, used by the tray menu, the TUI status line and the busy rule. Fixed raw or wrong labels for idle/InACall/OffWork/PresenceUnknown.

AC #2: html_text.mjs escape() (& < > ") behind theme.esc, the same set as Qt toHtmlEscaped (richtext.cpp escaped()) and html_safe; escMarked/markText for search highlights on plain text. More than 70 hand-written chains removed; qml_escapers.test.mjs guards against new ones. Fixed attribute values that weren't fully escaped, search terms containing & < > or spelling part of an entity, and the decode order in PersonalEventPage.

Live (linuxlt, OST Test 3, offscreen harness, one binary with all three): status menu labels/icons, own badge, call-history presence badges, hovercard presence line, tray kind/label values; presend clip-uploading with the compose clip card (videoClip), notification banners in all corners, Unpark dialog (Pick up disabled), Join a team page; search suggestions bold, new-chat search bold, work-location banner; theme.esc/markText output logged.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
One presence mapping (Presence.qml/presence.mjs in QML, teams_cli::api::presence::Kind in Rust), one HTML escaper (theme.esc = html_text.mjs escape, the same rule as richtext.cpp's toHtmlEscaped and html_safe), and no QML property overriding a Qt base property (qmllint property-override is a never-allowed category). PRs #305, #306, #307; see each for fixes and checks.
<!-- SECTION:FINAL_SUMMARY:END -->
