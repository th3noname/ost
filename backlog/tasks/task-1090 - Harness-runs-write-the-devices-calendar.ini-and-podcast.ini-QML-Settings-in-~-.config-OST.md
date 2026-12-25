---
id: TASK-1090
title: >-
  Harness runs write the device's calendar.ini and podcast.ini (QML Settings in
  ~/.config/OST)
status: To Do
assignee: []
created_date: '2026-12-24T09:57:00Z'
labels:
  - testing
  - harness
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-1047 gives every harness run a config folder of its own for desktop.json, ddv.json and the autostart entry, and fails a run that changed ~/.config/ost. Three QML Settings objects keep files in Qt's AppConfigLocation instead, ~/.config/OST: CalendarView.qml and ChannelCalendarTab.qml write calendar.ini (unselected reservation filter, selected calendars, week preferences), and MeetingRecapsView.qml writes podcast.ini. They are per device too, so a calendar or recap harness mode still changes them for every profile on the PC and for whoever runs OST there next, and the end-of-run check does not watch that folder.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 In a harness run, calendar.ini and podcast.ini are read and written in the run's own config folder, never in the device's ~/.config/OST
- [ ] #2 The end-of-run check also watches those files in ~/.config/OST, with a test and a red drill
<!-- AC:END -->
