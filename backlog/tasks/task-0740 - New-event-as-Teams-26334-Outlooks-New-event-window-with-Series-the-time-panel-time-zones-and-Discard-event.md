---
id: TASK-0740
title: >-
  New event as Teams 26334: Outlook's New event window with Series, the time
  panel, time zones and Discard event
status: In Progress
assignee:
  - '@calendar-agent'
created_date: '2026-12-12T07:09:00Z'
updated_date: '2026-12-24T09:06:00Z'
labels:
  - calendar
  - event-form
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams 26334's New (and New ▾ ▸ Event) opens "New event" in the same 1122 x 764 window as the event page, the calendar area dimmed behind: a toolbar with the Event | Series toggle, Busy ▾, reminder ▾, categories ▾, private ▾, Print and Save (primary, at 1290,128); a card with the charm button and "Add title" (16 px, 649 x 40), "Invite required attendees" with the attendee options ▾, the time line "Mon 12/14/2026 12:00 AM - 12:30 AM" with a room icon and Scheduler, "Add a room or location" and the Microsoft Teams meeting switch (off by default for ost-test2); a card with the body editor (its toolbar at the bottom: attach ▾, pictures, emoji, formatting, Editor, Loop, accessibility) and "Add an agenda"; on the right a day calendar card (‹ calendar › "Mon, Dec 14, 2026" ▾, expand) with the new event drawn on it. Series turns the time line into "Occurs every Monday from 12:00 AM to 12:30 AM effective Mon 12/14/2026 until Mon 6/7/2027"; clicking the time line opens the time panel: Start date, Start time ▾, End time ▾ and the time zone globe; All day and Recurring; Repeat every [1 ▾][week ▾]; day circles S-S (the start day filled); Until Jun 7, 2027 ▾ with a delete button; Time suggestions ⓘ as rows "Occurs every Monday  8:00 AM - 8:30 AM (30 min)  100% available". The globe adds End date and Start/End Time Zone pickers ("(UTC-08:00) Pacific Time (US ..."). Close after a change asks "Discard event" / "Are you sure you want to discard this event?" OK / Cancel. OST opens Teams' older "New meeting" page instead (Details / Scheduling Assistant tabs, Facilitator, date and time pickers, Does not repeat, Add channel, location with Online meeting, the formatting bar on top, the Options pane). OST's page for an existing event is already Outlook's (MeetingForm.outlookPage); a new event should use it too. Measured side by side 2026-12-12 06:40-07:02 UTC (2026-12-11 22:40-23:02 PT): Teams desktop 26334 on testpc2 (WebView2 over CDP; its calendar is Outlook's hosted calendar) as ost-test2, main window 1600 x 852; OST e4121aa4b1 (main + #442, harness build) in testpc2 WSL as ost-test2 at 1600 x 852; test events "OST audit ..." on Dec 14-18 (deleted afterwards). OST's screenshots carry the 36 px "You're in a call with OST Test 3 on another device" banner and Teams' don't; y values here are without it. Screenshots t_* (Teams) and o_* (OST) are kept by the calendar agent.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 New and New ▸ Event open Teams' New event window with its toolbar, fields and day calendar
- [ ] #2 Series, the time panel (repeat, days, until, Time suggestions) and the time zone pickers work as in Teams and save the same event
- [x] #3 Close asks Discard event as Teams when something changed
- [ ] #4 Compared side by side with Teams desktop 26334 in Light, Dark and High contrast (Teams' theme only through teams_theme.sh), screenshots in the notes
- [x] #5 A slot's double click opens the New event window at that slot's time, as Teams 26334's (Mon 12/14/2026 10:00 AM - 10:30 AM from a 10 AM slot)
- [ ] #6 Close with nothing changed closes at once, as Teams
- [ ] #7 A list of everything Teams 26334 shows on New event (toolbar, fields, panels, menus), and for each of OST's entry points to New event (toolbar New, New ▸ Event, More options' New, a slot's double click or Enter, the event page's Copy, any other) where it lands today and where it should land, in the notes
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built (d0a92fd43, 92ae16866): the toolbar's New and New ▸ Event open Outlook's New event (the hosted calendar's compose page) in the event page's window; a slot's double click (or Enter) opens it at that slot's time (the compose deep link's startdt and enddt); Teams for personal use keeps its New meeting form. Light live (2026-12-13 19:26-19:36 UTC / 11:26-11:36 PT): this branch in testpc2's WSL as OST Test 1, 1600 x 852, QML disk cache off, the audit's test events (deleted after). New opens Outlook's New event in the same window. Left: AC #2 (Series, the time panel and the time zone pickers saving the same event), #3 and #6 (Close with and without changes), #4 (Dark and High contrast of New event beside Teams'). Screenshots are kept by the calendar agent. A 10 AM slot's double click live (2026-12-15 14:52-14:53 UTC / 06:52-06:53 PT): this branch's build (cal32) in testpc2's WSL as OST Test 2 (--cal-slot-new=2026-12-15T10:00): the New event window opened on Outlook's compose with startdt 2026-12-15T10:00:00-08:00 and enddt 10:30:00-08:00, the slot's half hour as Teams'. AC #5 checked.

Teams' New event, observed (2026-12-15 23:2x UTC, Teams desktop 26304.1215.5447.8183 on testpc2, OST Test 2): New opens the form inside the calendar's own frame (a dialog: 'New event', Event | Series, Busy, Save, the time 4:00 PM - 4:30 PM, Scheduler, Microsoft Teams meeting, Add an agenda), not a page of its own; the harness's Close lookup found no Close there, so what Close asks with and without a change (AC #3, #6) is still to be read. Also checked live (2026-12-15 23:26-23:28 UTC, this branch's build cal34 at 1008 x 712): More options' Channel meeting opens its own window (formPopout 'New meeting') and clears it when the window closes.

Built so far: the toolbar's New and New ▸ Event (and More options' New) open Outlook's New event (the hosted calendar's compose page) in the event page's window; a slot's double click opens it at that slot's time (checked live 2026-12-15 14:52 UTC); a harness run's hosted save with a test-only attendee works (2026-12-15 23:43 UTC). Open: AC #2 (Series, the time panel and the time zone pickers saving the same event), #3 and #6 (what Close asks with and without a change: Teams' New event is a dialog in the calendar's own frame, still to be read), #4 (Light, Dark and High contrast beside Teams').

Close (AC #3, #6), read in Teams desktop 26334.1708.5530.6563 on testpc2 as OST Test 2 (cal53, 2026-12-23 ~02:1x UTC): New event opens in the hosted calendar's frame. Close on an untouched form closes with no dialog. With a title typed, Close asks "Discard event" / "Are you sure you want to discard this event?" with OK and Cancel. Cancel keeps the form and its title; OK discards it and nothing is saved.
Built (64a38b62b, local): the New event bar's Close asks the hosted page as a closing tab does (RequestClose, its beforeunload). It closes when the page may go, shows Outlook's Discard event when the page asks, and closes after 5 s if the page doesn't answer. tst_page_close_guard.qml: 8 tests pass; the red drill fails 5. Still to read live: that Outlook's compose page asks in its beforeunload once it holds changes.

Taken over by the calendar agent (2026-12-23, after cal56). Next: the New event list (AC #7), from cal54/cal56/cal57's dumps of Teams 26334's form and from OST's entry points in the code; then #3 and #6 after cal58's legs B and C (OST's Close, 2026-12-24 03:00 UTC).

cal58 (2026-12-24 03:00 UTC, OST cal55 build sha256 8975d0b89054, test2 on testpc2): legs B and C INVALID, nothing typed. Two causes, both ours: a second, older typer() further down the runner replaced the new one, and OST's New event compose frame isn't listed in /json/list, so a target id can't reach it. The second is now handled by cdpframe.mjs, which goes through the page's own session to in-process and out-of-process frames alike.

cal58b (03:13-03:18 UTC, same build), evidence for B, not yet the criterion:
- cdpframe reached Outlook's compose frame (fields: Add title; Invite required attendees; Add a room or location; Event body; ...).
- It typed 'OST TEST cal58b proof' into Add title, and the type call's own read-back held that text. OST's picture shows the title.
- cv.closeCompose() then gave open=true, asking=true, phase=question, pageAsked=true, with Outlook's 'Discard event: Are you sure you want to discard this event? OK / Cancel'.
- OK closed it (open=false), and nothing was saved.
- The runner's verdict line reads NOT PROVEN only because its separate read-back looked at aria-label alone, while the title field carries 'Add title' as its placeholder.

#3 and #6 are ticked only after cal60 (08:20 UTC), which runs the whole flow with a proper read-back as its first, stopping leg.

2026-12-24 cal60 (testpc2, OST as test2, the build of PR B's code before the rebase; Teams' side is cal58b's: a typed title asks Discard event). Three legs, each typing into the hosted New event form and reading the text back before Close: G (the typing check), B (a title, 'OST TEST cal60 title') and C (the description, 'OST TEST cal60 body'). Each leg went the same way. Close asked Discard event (asking=true, the guard in phase question, the page's own leave question taken). Cancel kept the form open. Close asked again, and OK closed it (open=false). #6 (Close with nothing changed closes at once) wasn't in cal60 and stays open.
<!-- SECTION:NOTES:END -->
