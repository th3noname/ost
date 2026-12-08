---
id: TASK-0557
title: >-
  Hosted personal apps keep their page only when they opt in to Teams' app
  caching
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-05T15:04:00Z'
updated_date: '2026-12-08T00:41:00Z'
labels:
  - ui
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found while checking TASK-0556 on testpc1 (Teams 26334, ost-test1, 2026-12-05): open Shifts from View more apps, go to its "View a schedule" page, pick Calendar, reopen Shifts: Teams reloads it at its welcome page. Teams keeps an app's page only through app caching, which an app opts in to (TeamsJS registerOnLoadHandler / registerBeforeSuspendOrTerminateHandler; Teams' appCaching* ECS settings: appCachingMaxSize, appCachingExpireMinutes, appCachingUnloadTimeoutMilliseconds and the memory limits). OST keeps the page of every hosted app (the two most recent hidden ones, 10 minutes; Main.qml webAppsKept), so Shifts comes back on its inner page.

Built so far: TASK-0484 keeps hidden hosted pages (webAppsKept 2, webAppIdleMs 10 min) for speed, for every app.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A hosted app that doesn't opt in to app caching starts afresh when reopened, as Teams desktop does, checked side by side
- [ ] #2 An app that opts in keeps its page within Teams' cache limits and gets its load/suspend handlers called as Teams calls them
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Measure Teams desktop (testpc1, CDP): which hosted apps register load/beforeUnload, what Teams posts on hide/reopen, cache size/expiry (client code + ECS).
2. app_host.js: report opt-in, suspend (beforeUnload/readyToUnload), resume (load), hidden-call allowlist and request cap.
3. WebApp.qml suspendHost/resumeHost with unload timeout; Main.qml unloads non-opted-in apps on hide, keeps opted-in within ECS limits (api::app_caching).
4. Tests: node host tests, Rust limits tests, --app-caching-test harness; live side by side.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Measured Teams desktop 26334 on testpc1 (ost-test1) over WebView2 CDP, 2026-12-08 00:00-00:40 UTC: Copilot, Planner, OneNote, OneDrive and a Viva Engage community register load+beforeUnload and stay hidden (cacheable-iframe kept); Shifts, Whiteboard, Clipchamp and Avatars do not and their frame is removed on leaving. Teams posts beforeUnload (no args), the app answers readyToUnload; reopening posts load [{entityId, contentUrl}] and the app answers appInitialization.success with no new initialize. Max 2 kept, least recently hidden goes first (Copilot>Planner>OneNote>OneDrive>Engage sequence).
- Teams client code (bundle 245775/927719): isAppRegisteredForCaching = load && beforeUnload; unload timeout appCachingUnloadTimeoutMilliseconds 15 s; main content expiry appCachingExpireMinutesMainContent 30 (Copilot licence 60, max size Copilot 2); requests while cached limited to appCachingRequestAllowedWhenCached, 10 requests/5 min, 2 violations. Live ECS (test2) only overrides appCachingMaxSizeCopilotNS=2 and memory flags.
<!-- SECTION:NOTES:END -->
