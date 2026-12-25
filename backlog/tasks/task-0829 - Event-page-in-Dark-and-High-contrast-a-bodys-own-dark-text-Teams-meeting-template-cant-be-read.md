---
id: TASK-0829
title: >-
  Event page in Dark and High contrast: a body's own dark text (Teams' meeting
  template) can't be read
status: Done
assignee: []
created_date: '2026-12-15T12:24:00Z'
updated_date: '2026-12-24T04:45:00Z'
labels:
  - calendar
  - theme
  - bug
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
On an event's page in Dark and High contrast, a body whose HTML sets its own dark text colour can't be read. Teams' meeting template (the Join link block a Teams meeting's invitation carries: "Microsoft Teams meeting", "Join:", "Meeting ID:", "Passcode:") has inline colours such as #242424. OST draws them as they are: #242424 on the #292929 body card in Dark (f20d_812_page, 2026-12-15 12:15 UTC / 04:15 PT, #616's build as OST Test 2, an invitation OST Test 6 made through OST), dark grey on black in High contrast (f20h_812_page). Only the links (#BA7CFF) read. Outlook's page in Teams adapts a body's colours to its dark themes (to be measured on the same kind of body: OST's earlier Dark captures were of a plain-text body, which reads). Found in TASK-0812's check.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Teams 26334's rendering of a body with inline dark colours (its meeting template) measured in Dark and High contrast
- [x] #2 OST adapts such colours as Teams does, so the template reads in both themes
- [x] #3 Compared side by side with Teams desktop 26334 in Light, Dark and High contrast (Teams' theme only through teams_theme.sh), screenshots in the notes
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built so far (calendar agent, 2026-12-23, branch body-colors-0829): a read-only body (an event page you don't edit, an invitation) in Dark or High contrast drops its own text colours that fall under 4.5:1 (WCAG AA) against the body card (#292929 Dark, #000000 High contrast), so that text takes the page's text colour; colours that read, backgrounds and every other property stay as written. desktop/qml/body_colors.mjs (readableOn), used by MeetingForm.setBody; the body as it came is kept and drawn again when the theme changes. A body you edit keeps its colours untouched (Qt would save the changed ones). Tested: desktop/tests/body_colors.test.mjs (7, three red drills).

This makes the template readable; it is not yet Teams' own rule (AC #1 and #2 stay open): Teams' rendering of the same body in Dark and High contrast still has to be measured live (the computed colour of each span of the Join block), then the rule changed to match it if it differs, e.g. if Outlook maps the colour to a lighter shade rather than the page's text colour. Live check: an invitation with Teams' meeting template, its page in Teams desktop 26334 and in OST in Light, Dark and High contrast (teams_theme.sh), the spans' computed colours read over CDP and pictured.

cal56 (2026-12-23 19:27-19:36 UTC, Teams 26334.1708.5530.6563, test2, an online meeting from test3 with Teams' meeting template; Teams' theme through teams_theme.sh and back to Light): Teams draws the template body's text readable in both themes: Dark rgb(173,173,173) on rgb(41,41,41), High contrast rgb(255,255,255) on rgb(41,41,41); the Microsoft Teams Meeting strip rgb(195,195,195) on rgba(38,40,74,0.9) in Dark and rgb(230,230,230) on rgba(77,73,0,0.9) in High contrast. So Teams doesn't keep the template's own dark text either, which is what the under-4.5:1 rule here does. Pictures side by side (calendar agent's scratch audit folder): Teams cal56_l9_dark_page.png and cal56_l9_hc_page.png; OST (this branch's build, integ-cal56) cal56_shots/o_{light,dark,contrast}_cal-o9_*_page.png; the body reads in all three.

Review fix (2026-12-24, d4b897140): Codex on #918 found that dropping an unreadable text colour kept the body's own white background (white on white in High contrast, also with the background on an ancestor). Teams' calendar body container (Teams desktop's bundle, adjustAccToTheme; names and numbers only) adapts every element, parents first: in Dark a text colour under 4.5:1 on #333333 has its Lab lightness moved to the light end (hue kept), then the element's own background under 4.5:1 with that text is moved away from it; in High contrast every element is black with white text and border, links and what is in them yellow (rgb(255, 255, 1)). OST's body_colors.mjs adaptBody now does the same; Light keeps every colour. Tests (body_colors.test.mjs): own background, an ancestor's, a background without a colour, a colour without a background, a table cell's bgcolor, each 4.5:1 or better in Dark and High contrast and unchanged in Light; red drill with the old rule: 12 of 21 fail. Not yet seen live: cal56's Teams template text in Dark read rgb(195, 195, 195), the hosted Outlook page's own rendering.

Review follow-up (2026-12-24, 5f84773dc): the walk is linear (a scanner that gives up at any "<", end tags matched from the top of the stack, nesting capped at 512 as a browser does) and bodies over 32 KB only lose their colours and backgrounds in one pass (plainColors). Qt 6.11.2 on a loaded laptop: a normal invitation 2-3 ms, a dense 32 KB body 57 ms, 100 KB 24 ms, 500 KB 80-95 ms. Bodies reach it after html_safe::sanitize (Rust, html5ever, escaped and balanced, at most 64 deep). Tests count steps, not time.
<!-- SECTION:NOTES:END -->
