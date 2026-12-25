---
id: TASK-0932
title: >-
  A changed place on an invitation's page beside Activity as Teams 26334 draws
  it: the place row as a banner, the old place struck through
status: To Do
assignee: []
created_date: '2026-12-20T23:33:00Z'
updated_date: '2026-12-23T05:57:00Z'
labels:
  - desktop
  - parity
  - calendar
dependencies:
  - TASK-0913
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
When an invitation's place changes, Teams 26334 draws the place row on its page beside Activity as a yellow banner, the way it draws a changed time (cal40, Teams 26334.1703.5459.7547 on testpc2, Light, 2026-12-20; ost-test3 moved a meeting with ost-test2 from Microsoft Teams Meeting to another place). The banner is 647.5 x 32 from 32 in (x 520 on a page starting at 488), #FFFEF5, with a 1 px #FDE300 edge and radius 3. Inside it are the 16 px location icon (11 in), then the new place, 14/500 #817400, starting 45 in. The old place follows, struck through, 20 after it on the same line. OST draws the place row plain (TASK-0913), because it doesn't know an invitation's old place.

Where the old place comes from isn't known yet. For a changed time, Teams reads the old time from the Activity item's link context, notification.data.oldTime with notification type 1 (cal38, cal39). A changed place may come the same way, with another notification type or field (oldLocation or similar). Check it in the next calendar slot: the Activity item for a place-only change, its link's context (--activity-calendar-test logs it as calendar update link) and the item's template parameters. Record here what the context holds.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Where Teams 26334 reads an invitation's old place from (the Activity link's context or another source) is recorded here, with the shape of the data for a place change
- [ ] #2 A changed place on an invitation's page beside Activity shows as Teams' banner: the location icon, the new place and the old one struck through, with the time-change banner's colours, fonts and spacing; an unchanged place, or one whose old value isn't known, keeps the plain place row, with a test for each
- [ ] #3 Compared side by side with Teams 26334 in Light, Dark and High contrast (Teams' theme only through teams_theme.sh)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Audit (calendar agent, 2026-12-23, against main 2b0b7cbe9): nothing built yet (the place row is plain, TASK-0913).
Left:
- Live (Teams and Graph): AC #1. test3 moves a meeting with test2 to another place, with nothing else changed. Then in test2's Teams, read the Activity item and its calendar link's context (as --activity-calendar-test logs it), to find where the old place comes from.
- Code: the banner, once the data is known (AC #2), then AC #3.
<!-- SECTION:NOTES:END -->
