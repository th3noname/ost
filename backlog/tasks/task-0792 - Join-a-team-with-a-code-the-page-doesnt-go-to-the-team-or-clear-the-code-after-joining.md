---
id: TASK-0792
title: >-
  Join a team with a code: the page doesn't go to the team or clear the code
  after joining
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-13T23:04:00Z'
updated_date: '2026-12-24T06:06:00Z'
labels:
  - qml
  - bug
dependencies: []
references:
  - desktop/qml/JoinTeamPage.qml
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
JoinTeamPage.qml's reply handler for a join by code (r.op "team-join-code") runs codeField.text = "" before page.joined(...), but codeField is an id inside the CodeCard inline component, which the page's own code can't see: the line throws a ReferenceError, so after Teams accepts the code the field keeps the code and the page never goes to the joined team (page.joined isn't reached). Found by qmllint (unqualified codeField) during TASK-0782.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 After a code is accepted, the code field is empty and the page opens the joined team, as in Teams (checked against Teams)
- [x] #2 A test covers a successful join by code and a refused one
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Empty the code through the CodeCard instance (an id on it and an alias for its field's text), so the reply handler no longer throws and page.joined runs.
2. A Qt Quick Test with real keys and clicks: accepted (joined, field empty), owner approval (field empty, stays), refused (dialog, code kept); red on main.
3. Check Teams (web, OST Test 6 joining a temporary team OST Test 4 made, then leaving), then OST live as OST Test 6.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Teams (web, 2026-12-13, OST Test 4's temporary team "OST join code check (temporary)", code generated in Settings > Team code): for the public team, OST Test 6's Add team joined at once and Teams opened the team's first channel (Lobby) within 4 s, the team listed under Teams and channels. For the same team while private, Add team showed a preview (picture, name, members, privacy, description, Join) and Join sent a request ("Request sent"; the owner denied it). OST Test 6 left the team afterwards.
- The QML test fails on main with "ReferenceError: codeField is not defined" (JoinTeamPage.qml:76) for the accepted and owner-approval replies.

Closing sweep 2026-12-24: #2 on main (430c6b35c, 8c605b24c): desktop/tests/tst_join_team_code.qml (test_accepted, test_refused, test_privateTeam). Not proven: #1, no OST run or test through Main.teamReady shows the joined team opening; the one live check (475d799b8) was before the fix.
<!-- SECTION:NOTES:END -->
