---
id: TASK-0936
title: >-
  Add an agenda on an invitation's page beside Activity, as Teams 26334 draws it
  and what it does there
status: In Progress
assignee: []
created_date: '2026-12-21T05:48:00Z'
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
Teams 26334 shows an Add an agenda row under the description on an invitation's page beside Activity, for an attendee too (cal41, Teams 26334.1703.5459.7547 on testpc2, ost-test2 invited by ost-test3, 2026-12-21). OST's form has the row only on pages it can edit (MeetingForm's agendaBox, hidden when read-only), so an invitation's page has none.

Teams (cal41_<theme>_folded.json in the calendar agent's audit folder, a page from x 488): a 32 px icon box at x+32 (#424242 / #D6D6D6 / white) and a button from x+74, 605.5 x 44, radius 4, #F5F5F5 / #3D3D3D / High contrast #1AEBFF with a 1 px white edge; Add an agenda 14/400 #242424 / white / white, 13 in. It sits about 31 under the description.

What pressing it does for an attendee isn't known yet: an attendee can't change the organizer's body, so it may open the meeting's notes or ask the organizer. Check it in Teams first.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 What pressing Add an agenda does on an invitation's page in Teams 26334 for an attendee is recorded here: the collab object and Loop requests it makes and what the page shows afterwards (checked in Teams with test accounts)
- [x] #2 Pressing Add an agenda (Add meeting notes once the meeting has started) on an invitation's page beside Activity makes or attaches the meeting's Loop notes from the meeting blueprint as Teams does (reserve the collab object, make the Loop page, commit its link as Teams' calendar details page does) through src/api/meeting_notes.rs, with tests for the requests
- [x] #3 Once a meeting has notes, its invitation's page shows them inline as Teams 26334 does instead of the button
- [ ] #4 Compared side by side with Teams 26334 in Light, Dark and High contrast (Teams' theme only through teams_theme.sh)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Teams 26334's fluid-calendar-meeting-notes bundle (hashed-assets of 26334.1703.5459.7547): the button is the meeting notes toggle (data-tid fluid-toggle-button). It reads Add an agenda (calendar:k9zaqoes6), or Add meeting notes (calendar:kakrraw3h) once the meeting's start time has passed, under ECS calendar enableParticipantAddNotesFromCalendar. It can be pressed while the meeting has no notes (isCompose is useRef(!url ...)), by an attendee too; otherwise only the organizer. Pressing reserves the meeting's collab object, makes the Loop meeting notes from the meeting blueprint (Agenda, Meeting notes, Follow-up tasks), commits their link to the collab object (hostClient TeamsCalendarDetailsPage) and shows them on the page. Its icon is Fluent's notepad_20_regular. cal43 (Teams in Light, 2026-12-21, an invitation of test2's from test3): the button has no aria-disabled and isn't disabled (cursor default), #F5F5F5 / #242424, 605 x 44 at x+74. Teams' Activity has no item for an invitation to a meeting that has already started, so the Add meeting notes page wasn't reached there. OST's row (this branch, three themes in cal43) sits as Teams' and switches its label once the meeting has started; pressing it is still to be built, after one look at what Teams shows once pressed.

cal44 (2026-12-21 16:22-16:34 UTC, testpc2; Teams 26334.1703.5459.7547 in Light, and OST's harness build of 9f0bae807, sha256 4ab2d700b8a6): Teams, as the invitee test2, pressed Add an agenda. It read the meeting's collab object (readcollabobject V2: no resources) and reserved it (reserveresource: type "notes", meetingUrl the meeting's scheduler link https://api.scheduler.teams.microsoft.com/teams/<tid>/<organizer oid>/<thread, ':' as '_'>/0, threadId, organizer, user, organizerUpn): isLeader, pending. It made the Loop page in test2's OneDrive Meetings folder, named after the meeting (<subject>.loop), and committed it (commitresource: type "notes", resourceUri the page's link with its nav, metadata {linkScope "organization", hostClient "TeamsCalendarDetailsPage"}). The button then gave way to the notes as a Loop component card under the description, from the button's place (74 in, 605 wide): a header with the Loop mark, the page's title and its actions, then the page (Agenda: Topic, @name, time allotted); the notepad icon stays at its left. OST (this branch) did the same: reserved as leader, made the page, committed it (logged committed); reopened, the page read its notes back and the button was gone. OST's pictures of its notes area came out blank in both runs, so how OST shows them is still to be checked. Teams' Activity had no item for the meeting already under way, and the calendar route didn't reach it either. Cleanup: both pages deleted (OST's test cleanup, then a Graph read-back: left=0), the meetings off both calendars (left=0); the collab object keeps its notes records (no API removes them).

cal45 (2026-12-22 03:52-04:13 UTC, testpc2, Teams 26334.1703.5459.7547, OST build of 221b70b89):
- OST's press made, committed and read back the page again, and the reopen loaded it. The page reported "rendered" 2.5 s after the card showed, in Light, Dark and High contrast.
- Its card stayed empty in every picture: in view (card 521,279 606x533, inside its one clipping Flickable 447,150 919x702), half below the window's edge, and grabbed alone. Every pixel in the frame is the card's own colour (#FFFFFF, #292929, #000000). So the clip and the partly-visible view are ruled out.
- The cause is in OST's log: after each "LOOPHOST meetingNotes framed" comes "Failed to get native pixmap due to dma_buf acquisition failure. Backend texture is not a Vulkan texture. Compositor returned null texture", 19 to 35 times a run. Qt WebEngine gets no texture for Chromium's frames, so the view draws nothing.
- The pattern is environmental. The message first appears in testpc2's logs on 2026-12-17, the day test-infra switched the test PCs' WSLg to Mesa's d3d12 driver (~/.config/environment.d/90-wslg-d3d12.conf, GALLIUM_DRIVER=d3d12). Compose Loop cards drawn on testpc2 before then, on 12-11 and 12-15 under llvmpipe, logged none.
- Teams' card, measured in all three themes: outer 605.5 x 533, radius 12. Its edge is 1 px #616161 / #ADADAD / #FFFFFF, with an inner layer of radius 11 at +1. The header is 48 tall. "Main actions" starts at +18,+12 and is (width - 52) / 2 wide. The name is 12/600/16 at +52, elided at 208.8 px, coloured #424242 / #D6D6D6 / #FFFF00 (High contrast is yellow). The three buttons are 32 x 32 with radius 6 at y +10, 18 from the right, their icons #616161 / #ADADAD / #FFFFFF. Loop's frame is at +2,+50, width - 4, 481 tall. OST's notes card now draws these.

cal46 (2026-12-22 06:07-06:29 UTC, testpc2, Teams 26334.1703.5459.7547, OST build of a6ce7cec9, GALLIUM_DRIVER set in every run):
- llvmpipe (4 runs: press, reopen, Dark, High contrast): 0 null textures. Loop's page is drawn in the card (Agenda, "Topic, @name, time allotted", Meeting notes, Follow-up tasks). The page's text read "Agenda / Meeting notes / Follow-up tasks / Add task".
- d3d12 (reopen): 20 null textures and an empty card, but the same page text. The page is there; only the drawing is lost.
- Teams' card at rest (after a click elsewhere): a 1 px #616161 / #ADADAD / #FFFFFF edge; its conic brand glow layer at opacity 0. OST's edge pixels match (97,97,97). Right after Add an agenda, Teams shows the glow even with the page body focused.
- Still different:
  - Loop's content is at +42,+66 in OST's card and +28,+56 in Teams'.
  - In Dark, OST's Loop surface is darker than the card; Teams' matches it (#292929).
  - Teams' Shared locations and Copy component glyphs, and its coloured Loop logo.
  - Loop's text is about 1.2x wider in OST (no Segoe UI on Linux).

Gaps after cal46, from Teams 26334's bundles (2026-12-22):
- Inset: Teams' calendar card uses settings category "calendar". Its fluid settings are messaging's with the calendar's on top (useFluidSettings, async-entry module 94508: {...messaging.fluid, ...calendar.fluid}), and config-prod has no calendar entry. So Loop gets messaging's view properties (compact margins, no top spacing), not fluidThread's (no compact margins, 12 px top). That fluidThread spacing accounts for the +14/+10 offset. Fix: a new Loop kind, calendarNotes, for the card.
- Header: Fluent's Clover 20 and Copy Select 20 (release 1.1.347) for Shared locations and Copy component. The logo is the page's own icon (ComponentProperties.iconUrl) through backend.cardImage, with brand-loop-20.svg until it is known.
- Glow: Teams' Loop container (module 765384) shows its outer layer's conic gradient (ComponentGlowBorder1-5, from 180deg) only while the pointer is on the card or it has focus (loopGlowBorderEnabled, on in messaging's settings). OST draws it with a Shape ConicalGradient in the 1 px edge.
- Dark surface: not settled from the bundle. The calendar takes the v9 Loop theme path (fluentV9LoopThemeEnabled is on in messaging's settings). The harness now dumps the notes frame's tokens, backgrounds, Agenda's place and font, and fixed strings' widths. teams_loopinner_dump.js dumps the same in Teams.
- Rebased on main for TASK-0666's typed theme (LoopCard: root.th / hb.th, and a root be property for the backend).

cal47 (testpc2, 2026-12-22 09:00-09:20 UTC, Teams 26334.1703.5459.7547; OST integ build sha256 34dc44f5; llvmpipe, QTWEBENGINE_CHROMIUM_FLAGS empty):
- Header glyphs (Fluent Clover, Copy Select) and the page's own logo are drawn; cleanup read back 0 left. NOT SET BACK: the meetings' collab object notes records (no API removes them).
- Gap 1 (inset), vertical: matches. Agenda sits 0.1 px below the page top in both, and the header-to-Agenda gap is 36 px in OST and 37 px in Teams.
- Gap 1 (inset), horizontal: still open. Agenda's container has padding-left 40px in OST and 24px in Teams. Agenda is 42 px from the card edge in OST and 27 px in Teams.
  Likely cause: the medium visual spacing doesn't reach the render options (Loop's 40 instead of Teams' messaging 20 + 4). That needs a log of loop_host's renderOptions.
- Gap 2 (Dark surface): still open. Loop's page background is rgb(31,31,31) in OST and rgb(41,41,41) in Teams (Teams' card div is #292929 too). Text is white in both.
- Gap 5 (glow): not checked in this run (no hover in either app).

cal48 (testpc2, 2026-12-22 09:49-10:04 UTC, Teams 26334.1708.5530.6563):
- Gap 1, why the horizontal inset is off. loop_host's renderOptions for calendarNotes: {compactMargins:true, onlyInlineComponents:false, maxHeight:"", visualSpacingTop:0, layoutMode:growHeight, visualSpacingLeft/Right:0}, from vp {compactMargins:true, maxHeight:"", viewType:"Medium"}. ECS's messaging.fluid has no mediumVisualSpacingLeft/Right and no maxHeight; Teams' built-in messaging defaults have them (medium spacing 20, maxHeight 20rem). OST takes only ECS, so Loop uses its own spacing: padding-left 40px against Teams' 24px.
  Fix (second PR): give CalendarNotes Teams' built-in messaging view properties under ECS's. Needs a build and a live check: is 20 the 24px Teams shows?
- Gap 4, Dark. Loop's page background is --colorNeutralBackground1 (scriptor-pageContainer). In Teams' calendar card, Dark Background1/2/3 = #292929/#242424/#1f1f1f. OST hands #1f1f1f/#242424/#292929 (loop_theme_dark.json, dumped from a chat's Loop frame): 1 and 3 are swapped. Light: Teams' Background3 is #f5f5f5, OST's #ffffff; 1 and 2 match.
  Fix: calendar-card overrides of those tokens in loop_host's themeFor for calendarNotes. Not built or checked live yet.
- Gap 5, glow. Teams shows it when hovered (pixels at the card edge #4D0AA9 / #5D15C2 / #7628EC; #616161 at rest) and while focus is inside after Add an agenda. OST's pictures after Add an agenda show #616161: focusInside isn't set there. OST hover isn't driven by the harness, so it isn't compared.

cal49 (2026-12-22 14:05-14:28 UTC, testpc2 llvmpipe, Teams 26334.1708.5530.6563, build c29108f74 = this branch's code, sha256 5700b28e...a5fb):
- Colours: OST's Loop frame now has Teams' calendar values exactly. Light Bg1/Bg2/Bg3 = #ffffff/#fafafa/#f5f5f5 and Dark #292929/#242424/#1f1f1f, in both OST and Teams; before this, Dark was #1f1f1f/#242424/#292929. The Dark card picture's surface is #292929.
- Inset: still 40 px in OST against 24 px in Teams (--scriptor-canvasLeftMargin read in the frame). Taking the dumped scriptor values out of the theme OST hands Loop changed nothing, so Loop sets 40 px itself from something the host gives it, not from appThemeProperties. Still open: find what (Loop's own script, from its CDN, where it computes the margin).
- Glow while focus is inside: not checked live. The harness never moves focus into the card, so 'notes focus' logged false at rest, as it should. The binding is covered by focus_within.test.mjs and tst_focus_within.qml. Teams' hover glow was pictured again (cal49_teams_hover.png).
- Cleanup read back: meetings left=0 for test2 and test3, both pages deleted, Teams Light, muted, released 14:28:12. NOT SET BACK: the collab notes records.

cal50 (2026-12-22 21:15-21:34 UTC / 13:15-13:34 PT, testpc2, Teams 26334.1708.5530.6563, build f27d00960 = this branch, sha256 276e6c6c140f…). Names and numbers only; the raw probe output was read in scratch and deleted.
- Same Loop bundle in both (loopPageContainer.ce9559708ddb04db-1.js). The host's inline values on the editor container are the same kind in both (--scriptor-canvasLeftMargin, --scriptor-paragraphContentWidth, --scriptor-document-placeholder, set by Loop itself from its view), and pageBody and pageContainer have the same inline styles.
- Teams: canvas (scriptor-canvas) 599 px, canvasLeftMargin 24px, paragraphContentWidth 541px. OST: canvas 602 px, canvasLeftMargin 40px, paragraphContentWidth 512px. In both, paragraphContentWidth = canvas width - 2 x margin - 10.
- Loop works the margin out from computed CSS, not from anything the host gives it: pageContainer padding-left + pageFrame margin-left + pageFrame padding-left (+ pageBody margin-left + padding-left with the stylable editor), cached once. So the 16 px comes from stylesheet padding on those elements. With the same host input and canvases of 599 and 602 px, the likely cause is a 600 px width breakpoint (not yet proven: the probe didn't read those elements' computed padding).
- Next: read pageContainer, pageFrame and pageBody's computed padding in both, and narrow OST's card by 3 px or more (canvas under 600) to see whether the margin drops to 24px.
- Glow, live in OST (Light): keyboard focus in the card ("notes focus true") shows the gradient border (purple to blue), and focus out shows the grey border again (actcal-notes-focus-card / -unfocus-card). Teams' side wasn't pictured: its focus step found no editable line in Teams' card.
- Cleanup read back: test2 and test3 meetings 2+2 deleted (left=0), notes pages deleted (left=0), Teams Light, CDP off, speakers ALL-MUTED. NOT SET BACK: the collab object's notes records (no API removes them).

Audit (calendar agent, 2026-12-23, against main 2b0b7cbe9). AC #2 and #3 hold on main (#843, merged at f27d00960):
- The press: src/api/meeting_notes.rs reserves the collab object, makes the Loop page from the meeting blueprint and commits its link as TeamsCalendarDetailsPage. It is tested by meeting_notes_net_tests (reserve_and_commit_as_teams, reserve_waits_while_someone_else_makes_them). It was seen live in cal44 and cal45: reserved as leader, page made, committed and read back.
- The notes inline: the invitation's page shows them in Teams' Loop card instead of the button (cal46: the page drawn with llvmpipe). Since cal49 the card's colours are Teams' in Light and Dark.
Left for AC #4:
- Loop's text inset (24 px in Teams, 40 px in OST). It has its own task, from cal50.
- The card's hover glow side by side. OST's focus glow was pictured in cal50; Teams' hover glow in cal48 and cal49. Live: hover over OST's card, which the harness doesn't do yet; that needs a small harness step.
- Code: the harness hover step.
<!-- SECTION:NOTES:END -->
