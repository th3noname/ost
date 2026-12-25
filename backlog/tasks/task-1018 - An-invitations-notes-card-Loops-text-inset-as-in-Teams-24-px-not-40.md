---
id: TASK-1018
title: 'An invitation''s notes card: Loop''s text inset as in Teams (24 px, not 40)'
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-23T04:52:00Z'
updated_date: '2026-12-24T05:15:00Z'
labels:
  - calendar
  - parity
  - loop
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
An invitation's meeting notes card (TASK-0936) shows Loop's page with its text 40 px in from the card's edge in OST, against 24 px in Teams desktop 26334. cal50 (2026-12-22, testpc2, Teams 26334.1708.5530.6563) read the same Loop bundle in both (loopPageContainer.ce9559708ddb04db-1.js), with the same inline values from the host. Teams' canvas (scriptor-canvas) is 599 px wide with --scriptor-canvasLeftMargin 24px and paragraphContentWidth 541px. OST's canvas is 602 px with 40px and 512px. Loop works the margin out once from the computed CSS of pageContainer, pageFrame and pageBody (their left padding and margin), not from anything the host hands it. The likely cause is a 600 px width breakpoint in Loop's stylesheet, which OST's 602 px canvas crosses and Teams' 599 px doesn't. That isn't proven yet.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The cause is measured: the computed padding and margin of pageContainer, pageFrame and pageBody in both, and the canvas width at which Loop's margin changes from 24 to 40 px.
- [ ] #2 OST's notes card gives Loop the same canvas width as Teams' card at the same window size, so the text sits 24 px in, side by side with Teams in Light, Dark and High contrast.
- [x] #3 A test pins the card's content width to Teams' (below the breakpoint), with a red drill on today's width.
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-24 (calendar agent), the cause, from Loop's own page container (loopPageContainer.ce9559708ddb04db-1.js, the same bundle Teams and OST ran in cal50; read in scratch, names and numbers only):
- Loop sets pageContainer's padding-left and padding-right itself, from its canvas width: under narrowCanvasThreshold 600 px the narrow margins (24 px by default), under midCanvasThreshold 1024 px the mid ones (40 px), else 45. canvasLeftMargin is read back from those paddings.
- The host's render options are the same in both (no omitHorizontalSpacing in the calendar's Teams path, no narrow or medium spacing; cal48), so only the width differs.
- Teams' card, 605.5 px: the page box at +2,+50, 601.5 x 481, has a 1 px transparent border (cal46 dump), so its page is 599.5 px: canvas 599 in cal50, margin 24. OST's frame was 601.5 px: canvas 602, margin 40.

Fix (local branch cal-loop-inset, 2a7684adb, on main): loop_card_frame.mjs puts the calendar card's page where Teams' is, +3,+51, the card's width less 6 rounded down (599 at full width), 479 tall; the card stays 533. loop_card_frame.test.mjs: the page under 600 px for every card width, Teams' place exactly; red drill with the old frame fails (605.5: 602). node 666/666, lint set ok, qmllint on LoopCard.qml clean.

#2 is cal63's (2026-12-24 15:00 UTC): canvasLeftMargin and the canvas width in OST's frame against Teams'.
<!-- SECTION:NOTES:END -->
