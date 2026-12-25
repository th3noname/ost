---
id: TASK-0629
title: >-
  In-meeting apps as Teams: app tabs on the bar, Apps flyout, Polls, Shared
  content bin, Whiteboard button and Speaker Coach
status: In Progress
assignee:
  - '@meetx'
created_date: '2026-12-09T01:04:00Z'
updated_date: '2026-12-24T10:51:00Z'
labels:
  - parity
  - desktop
  - meetings
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams' call bar Apps button (MeetingAppsAddButton, tooltip "Find apps and more"; new controls "Get more apps and agents", docs/spec/new-meeting-controls.md §164) opens a flyout of the meeting's installed/pinned meeting apps plus store entry, and opens them as in-meeting side panes. The bar layout (src/calling/ubar_layout.json) also carries WhiteboardButton, MeetingContentBinButton (Shared content, hoisted WhenActive, E2EE-hidden) and MeetingCoachButton (Speaker Coach, Language and speech ▸, spec call-and-meeting-window.md §1.8 L335). Polls is a meeting side-pane app.
Gap items: docs/parity/gaps-calls-meetings.md §2 (1 item: app tabs on the bar), §18 (3 items: Apps flyout, Speaker Coach, Polls/Shared content/Whiteboard).
Built so far: Apps button and tooltip (desktop/qml/CallWindow.qml:6276), a hard-coded flyout (CallWindow.qml:5217) with Whiteboard/Clipchamp opening the browser; Q&A pane (TASK-0199), Whiteboard sharing (TASK-0214), Copilot (TASK-0188), Facilitator (TASK-0073), Interpreter (TASK-0225), RTT (TASK-0062).

App tabs on the bar (spec call-and-meeting-window.md §1.3 #14, §1.4 L183): with enablePlatformTabSection, the PlatformTabSection shows one button per app tab pinned to the meeting (icon and name), opening that app's meeting side panel; AsFirst, so it overflows into More. Built: PlatformTabSection is in src/calling/ubar_layout.json:324 but Facts::shows returns false for it; meeting chat tabs and Add a tab exist (TASK-0173, TASK-0395).

Priority from the gap list: P2. Created by the 2026-12-08 parity audit of docs/parity/gaps-calls-meetings.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The Apps flyout lists the same apps, order and Get more apps entry as Teams desktop for the same meeting, checked side by side
- [ ] #2 Picking a meeting app (e.g. Polls, Whiteboard) opens it as Teams does (in-meeting side pane or stage), not in the browser
- [x] #3 Shared content (MeetingContentBinButton) shows and lists the meeting's shared files as Teams when content was shared
- [x] #4 Whiteboard bar button opens the meeting whiteboard as Teams
- [x] #5 Speaker Coach appears under Language and speech ▸ exactly when Teams shows it and gives its private feedback as Teams
- [x] #6 A meeting with app tabs pinned shows one bar button per tab in PlatformTabSection (Teams' order, icon, name); clicking opens the app's meeting side panel; the buttons overflow into More in bar order (unit test in ubar.rs)
- [x] #7 Live comparison with Teams desktop on testpc in a test meeting
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- PR #345: the bar's Apps opens Teams' in-meeting app picker right rail (ECS meetingAddTabPanelConfig): "Apps", "Search for apps", the "recent" grid (52 px app squircles, 9 then See all), or the empty state "Add some apps for this meeting." with Teams' picture; "Add a new app" (36 px squircles, name, short description, rating with "(1 rating)", "Privacy | Terms of use | Permissions", Add); the footer Manage apps and Get more apps. Picking an app opens its meeting side panel (or sets its tab up first).
- The recent section, from Teams 26334's shared worker: He.recent (in-chat entitlement installed, incl. AdminPreInstalled) and the tab capability Se/ze, which for a picker in a call is the MeetingSidePanel context (a gallery tab with that context or the SidePanel meeting surface, or a static tab with that context): store_content::meeting_side_panel. Teams desktop showed Polls for ost-test1 in a new Meet now; Teams web the empty state for OST Test 2.
- PlatformTabSection: one bar button per meeting app tab (enableTabsInMeetings), overflowing into More right after Apps (ubar.rs test).
- Teams hides these in this tenant, and so does OST: Speaker Coach (enableCoach off; enableCoachByPolicy ← meetingPolicy.allowMeetingCoach), the Shared content bin (enableMeetingContentBinControlInUbar unset), the Whiteboard bar button (enableWhiteboardButtonInUbar false); Whiteboard stays in the Share tray. Polls is a meeting app picked from the pane.

- Live 2026-12-10 (testpc1 WSL, a Meet now): OST Test 2: empty grid with Teams' picture, as Teams web; the list rows show "Privacy | Terms of use | Permissions" and "(1 rating)". ost-test1: Polls, as Teams desktop, plus Polly (an unconsented recently used app OST merges, enableUnconsentedMRUApps on) that Teams desktop didn't show: the one known difference, to match in a follow-up (which unconsented MRU apps Teams merges).

- Unconsented recent apps (follow-up PR): Teams merges them into a chat's apps only on a cache hit (chatentitlements with entitlements of its own); a new Meet now shows Polls, then Polly the next time; a chat with no apps of its own never. Checked on testpc1 Teams desktop (cached "OST group test" offers Polly; "OST perf chat 18" never). OST: tab_add::chat_apps_cached, kept across runs.

Live 2026-12-24 10:29-10:40 UTC (mta slot): Teams desktop 26334.1708.5530.6563 on testpc2 (ost-test2, joined with "Add this device") against OST harness build eb8dd835 on linuxlt (ost-test2) in the same Meet now. ost-test2 had no meeting apps: Teams' flyout showed only Get more apps; Polls was added from Teams' Store (Add Polls; no consent page came up) and picked in both. AC #7: the comparison was made, and its two differences are filed as tasks of their own. High: the Polls tab Teams added is missing in OST (the chat's thread-property tabs come back empty), so OST has no Polls bar button, and picking Polls in OST opens the tab setup dialog where Teams opens the side panel; this keeps #2 open. Low: the add-a-new-app list order (Teams sorts by name with capitals first: "AI ...", "AMN", "ASC" before "Acc"; OST without case); this keeps #1 open. Recent apps matched (Polls in both). Cleanup: the Polls meeting tab removed in Teams and read back; Polls stays installed for ost-test2 (Teams' Manage your apps offered only View details and Copy link), to be removed in a later Teams slot.
<!-- SECTION:NOTES:END -->
