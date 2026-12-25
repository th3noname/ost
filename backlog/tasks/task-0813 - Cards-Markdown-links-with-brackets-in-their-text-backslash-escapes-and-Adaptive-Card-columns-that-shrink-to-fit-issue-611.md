---
id: TASK-0813
title: >-
  Cards: Markdown links with brackets in their text, backslash escapes, and
  Adaptive Card columns that shrink to fit (issue #611)
status: Done
assignee:
  - '@compose-agent'
created_date: '2026-12-15T04:13:00Z'
updated_date: '2026-12-24T03:10:00Z'
labels:
  - parity
  - desktop
  - cards
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Contributor issue #611 (pbjorklund): GitHub review cards showed `[sample[bot]](url)` as raw Markdown with stray backslashes, and their long author and title lines ran past the card's border.

On main, both card renderers (AdaptiveCard.qml's markdown(), ConnectorCard.qml's inline()) find links with `\[([^\]]+)\]\(...\)`, so link text with brackets in it, such as a GitHub app's `sample[bot]`, stays raw Markdown, and neither reads Markdown's backslash escapes (`\_`, `\[`, `\*`), which show as typed. An Adaptive Card ColumnSet's auto column takes its content's natural width with no limit, so a long line in one pushes past the card's edge; Adaptive Cards (Teams) lay columns out as flex items, an auto column `flex: 0 1 auto` and a stretch one `1 1 50px`, both with `min-width: 0`, so they shrink to fit and the text wraps or ends in an ellipsis. A TextBlock without wrap draws as rich text, which Qt can't elide, so it runs on instead of ending in "...".
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 In Adaptive and connector cards a Markdown link whose text has balanced brackets ([sample[bot]](url)) is one link with that text, as Teams
- [x] #2 Backslash escapes of ASCII punctuation show the character alone (\_ as _, \[ as [), as Teams
- [x] #3 An Adaptive Card ColumnSet never runs past the card: auto and stretch columns shrink as Teams flex layout does; a wrapping TextBlock wraps in it and one without wrap ends in an ellipsis
- [x] #4 A synthetic GitHub-style review card renders inside its border in a harness test, and is compared side by side with Teams desktop on testpc2
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. One module for card Markdown links (balanced brackets), backslash escapes and ColumnSet widths (flex shrink), with node tests.
2. AdaptiveCard.qml and ConnectorCard.qml use it; a TextBlock that may be cut is styled text so it ends in an ellipsis.
3. A QML unit test with a synthetic GitHub-style review card in both renderers (red on main, green after).
4. Live: the same cards sent as properties.cards in the test2/test3 1:1, Teams desktop 26334 and OST side by side on testpc2.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built so far (2026-12-15): desktop/qml/card_markdown.mjs (protectEscapes/restoreEscapes, replaceLinks, plainText, columnWidths) used by AdaptiveCard.qml (markdown(), naturalWidth, ColumnSet widths; TextBlocks without wrap or with maxLines as StyledText with ElideRight) and ConnectorCard.qml (inline()). Tests: desktop/tests/card_markdown.test.mjs (8) and desktop/tests/tst_card_markdown.qml. On main the QML test fails all three ways the issue reports: raw [sample[bot]](...), visible backslashes, the author line ending at 679 in a 448 card; with the change it passes. Left: AC #4, the side-by-side with Teams desktop (booked 2026-12-15 13:30 UTC slot).

- Side by side with Teams desktop 26304.1215.5447.8183, 2026-12-15 13:34 UTC (testpc2; test3 sent the synthetic GitHub-style Adaptive Card and connector card as properties.cards in the 1:1, both apps as test2; shots audit/617-teams.png, 617-ost.png in the compose agent's scratch). Matched: one link reading sample[bot], escapes as the character, the no-wrap title cut with an ellipsis.
- Three differences, none new in #617 (all in v0.5.0), fixed in the follow-up PR:
  - Teams draws card links at 400, in **bold** and in a bolder TextBlock too; OST bolded them.
  - Teams shrinks a 36 px avatar's auto column to 23.27 and lets the image hang into the 12 px gap (text at +51.27); OST's least width put it at +64. Now columnWidths is Teams' flex alone, and columnClip cuts a shrunk column's content at the next column so an image never covers it (the case Codex raised).
  - ConnectorCard sized wrapped lines by Text.lineCount, which rich text reports as 1, so a wrapped subtitle overlapped the next line; it now uses the text's height (paragraphs and list items).
- One-line TextBlocks are rich text again (links at 400), cut by truncateHtml to what fits with the ellipsis. Tests: card_markdown.test.mjs, tst_card_markdown.qml (fails on main three ways: links, the cut title, the connector overlap).
- Filed separately: a card with an app-preview-card id is drawn as an app link card where Teams draws a plain one.

- 2026-12-24 (test-infra, closing check on main c086318e5): card_markdown.mjs (replaceLinks, columnWidths, columnClip), its use in AdaptiveCard.qml and both tests are on main (550a9db69, c8a231741 and earlier).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Card Markdown and Adaptive Card columns as Teams draws them (issue #611).

- desktop/qml/card_markdown.mjs: links whose text has balanced brackets ([sample[bot]](url)) are one link; backslash escapes of ASCII punctuation show the character alone; ColumnSet widths follow Teams' flex (auto 0 1 auto, stretch 1 1 50px, min-width 0), and columnClip cuts a shrunk column at the next one.
- AdaptiveCard.qml and ConnectorCard.qml use it; a one-line TextBlock is cut to fit with an ellipsis; card links drawn at weight 400; connector lines sized by their height.
- Tests: card_markdown.test.mjs and tst_card_markdown.qml (fails on main the issue's three ways). Side by side with Teams desktop 26304 on testpc2 (2026-12-15).
- Filed separately: cards with an app-preview-card id drawn as app link cards.
<!-- SECTION:FINAL_SUMMARY:END -->
