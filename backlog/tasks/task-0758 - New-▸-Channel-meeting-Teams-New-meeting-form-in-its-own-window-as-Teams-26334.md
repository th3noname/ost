---
id: TASK-0758
title: >-
  New ▸ Channel meeting: Teams' New meeting form in its own window, as Teams
  26334
status: In Progress
assignee: []
created_date: '2026-12-12T08:17:00Z'
updated_date: '2026-12-23T05:56:00Z'
labels:
  - calendar
  - event-form
  - channel-meeting
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams 26334's New ▸ Channel meeting opens Teams' scheduling form in a window of its own (1225 x 712, titled "New meeting"), not over the calendar: Details and Scheduling Assistant tabs, Save only (the window closes it), a bar with Show as: Busy ▾, Category: None ▾ and ..., then Add title, Add required attendees (+ Optional), the start and end with 30m and All day, Does not repeat ▾, Add channel, Add location with Online meeting on, the formatting bar over "Type details for this new meeting", Add an agenda, and the Options pane (Who can bypass the lobby?, Record and transcribe automatically, More options). OST opens its New meeting page in the calendar pane, with Save and Close, a Facilitator row and its own bar (Show as, reminder, category and private icons). Measured 2026-12-12 07:59-08:13 UTC (2026-12-12 23:59-00:13 PT): Teams desktop 26334 on testpc2 (WebView2 over CDP; its calendar is Outlook's hosted calendar) as ost-test2, main window 1600 x 852 (the calendar frame 1532 x 804 at 68, 48; x and y below in the frame unless marked), with OST Test 3's invitations "OST audit invite ..." on Dec 15-18; OST fix build 8bf3472d in testpc2 WSL as ost-test2. Screenshots t2_* (Teams) kept by the calendar agent.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 New ▸ Channel meeting opens Teams' form in its own window as Teams does, closed by the window
- [ ] #2 The form's bar, rows and Options pane as Teams' (no Facilitator row without Copilot)
- [ ] #3 Compared side by side with Teams desktop 26334 in Light, Dark and High contrast (Teams' theme only through teams_theme.sh), screenshots in the notes
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built (22b2640ce, 558a0bf8e): New ▸ Channel meeting opens Teams' New meeting form in a window of its own (1225 x 712, 'New meeting', Save only), its bar Show as ▾, 'Category: None ▾' and …; without Copilot no Facilitator row; the window closes once the meeting is saved, and its Category is saved with it. Checked in Light against Teams 2026-12-12 (see the PR). Left: a live run of this build (AC #1-#2) and the Dark and High contrast comparison (AC #3). Screenshots are kept by the calendar agent.

Live (2026-12-15 23:26-23:28 UTC / 15:26-15:28 PT, this branch's build cal34, testpc2 WSL, OST Test 2, 1008 x 712): Channel meeting (here from More options) opens Teams' New meeting form in its own window (formPopout, titled 'New meeting', 1225 x 712 as Teams 26334's), and closing the window closes the form and clears it. AC #1 checked. Built so far: that window (AC #1). Open: AC #2 (the form's bar, rows and Options pane beside Teams') and AC #3 (Light, Dark and High contrast).

Audit (calendar agent, 2026-12-23, against main 2b0b7cbe9): on main, New ▸ Channel meeting opens Teams' New meeting form in a window of its own (formPopout, 1225 x 712, 'New meeting', Save only). Its bar has Show as ▾, 'Category: None ▾' and …, with no Facilitator row without Copilot. AC #1 stays ticked (cal34).
Left (live, Teams and OST, OST Test 2, nothing saved): the New meeting window opened in both and closed unsaved. Measure the bar, the rows and the Options pane beside Teams' (AC #2), in Light, Dark and High contrast (AC #3). Code only for what differs.
<!-- SECTION:NOTES:END -->
