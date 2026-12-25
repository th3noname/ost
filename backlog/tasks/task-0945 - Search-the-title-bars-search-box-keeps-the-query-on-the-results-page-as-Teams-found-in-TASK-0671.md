---
id: TASK-0945
title: >-
  Search: the title bar's search box keeps the query on the results page, as
  Teams (found in TASK-0671)
status: To Do
assignee: []
created_date: '2026-12-22T00:11:00Z'
updated_date: '2026-12-23T20:45:00Z'
labels:
  - search
  - parity
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in TASK-0671's side by side on 2026-12-21 (Teams desktop 26334 on testpc1, ost-test1, 984 x 780; testinfra/search671/out2/*/teams-all.png).

On the search results page, Teams keeps the query in the title bar's search box: "ost" with its clear (x) button, in Light, Dark and High contrast. OST shows the box empty, with its "Search (Ctrl+E)" placeholder.

Measured on 2026-12-22 at 03:52 UTC (Teams desktop 26334, testpc1, ost-test1; testinfra/search671/teams_search_query.mjs, out4/teams-query.jsonl):
- On the results page the box holds "ost" (not focused) and the results show.
- After leaving for Chat (app bar), the box is empty and the results page is gone.
- After the title bar's Back, the results page comes back, but the box stays empty.
- Clearing the box and going to Chat leaves Chat selected with its list showing.

So Teams keeps the query in the box only while the results page is the one it opened from a search; leaving clears it, and Back does not refill it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 On the results page, OST's title-bar search box shows the query and its clear button, as Teams does, in Light, Dark and High contrast
- [ ] #2 As Teams: leaving the results page clears the box, and coming back with Back shows the results with the box still empty
- [ ] #3 Clearing the box (its button or by hand) behaves as Teams' does
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Slot s0945a, testpc2, 2026-12-23 20:30–20:43 UTC (OST Test 2; Teams 26334 read over CDP first; OST = this branch's harness build at Teams' window size 1600x852):
- On the results page the box keeps the query ("ost") in Light, Dark and High contrast; going to Chat empties it, in all three. Not read: the clear button's presence, and the box after Back to the results (AC #2's second half). The harness's shot timer quit OST about 30 s after sign-in, before the mode's Back step (the runner passed a screenshot path; same trap as TASK-0632's 18:35 run), so each theme's step ended red at "chat".
- Pictures of each state in each theme are kept with the slot's output. 0 QML errors. OST stopped, its tokens and folders removed, testpc2 muted.
<!-- SECTION:NOTES:END -->
