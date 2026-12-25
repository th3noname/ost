---
id: TASK-0941
title: >-
  Search: Open Copilot at the results page's tab row for a Copilot-licensed
  account, as Teams (split from TASK-0671)
status: To Do
assignee: []
created_date: '2026-12-21T11:23:00Z'
labels:
  - search
  - copilot
  - parity
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Split from TASK-0671 AC #3 on 2026-12-21.

Teams desktop 26334 shows no Open Copilot button at the search results page's tab row for an account without Copilot (ost-test1). OST shows none either, and that case is checked in TASK-0671. The 12-11 audit saw the button (100 x 32, outline, Copilot icon, at the tab row's end, x 854 at 984): it opens Copilot with the query.

Blocker: no test account has a Microsoft 365 Copilot licence, so Teams' licensed behaviour can't be measured or matched. A licence is a cost decision for Randy; no trial is to be started for it. OST never shows the button today.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With a Copilot-licensed test account, Teams' Open Copilot button at the search results tab row is measured (place, size, style; when it shows) in Light, Dark and High contrast
- [ ] #2 OST shows the button when and where Teams does, and it opens Copilot with the query as Teams' does
- [ ] #3 For an account without Copilot, OST still shows no button (as TASK-0671 checked)
<!-- AC:END -->
