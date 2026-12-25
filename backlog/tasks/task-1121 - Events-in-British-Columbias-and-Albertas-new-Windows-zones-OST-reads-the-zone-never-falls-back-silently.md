---
id: TASK-1121
title: >-
  Events in British Columbia's and Alberta's new Windows zones: OST reads the
  zone, never falls back silently
status: To Do
assignee:
  - '@calendar-agent'
created_date: '2026-12-24T21:57:00Z'
labels:
  - bug
  - calendar
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
zone_named() (src/api/events_tz.rs) asks only Teams' list (key_for_windows) and IANA, never WINDOWS_IDS / windows_zone(). So an event carrying "British Columbia Standard Time" or "Alberta Standard Time" (the new Windows ids; testpc1's tzutil /l lists both, 2026-12-24) reads as None, the same in 0.6.0, 0.6.5 (0f3c9c208) and main. Then a series' time of day is read in recurrenceTimeZone, else originalStartTimeZone, else the mailbox zone, else the system zone (calendar.rs ~5300), and form_zone falls back to the system zone, silently: a Vancouver series seen from Los Angeles shows and can send its times an hour off from March 14, 2027. A second hard-coded map, search::windows_zone (search.rs:141), sends America/Vancouver as "Pacific Standard Time" and America/Edmonton as "Mountain Standard Time" (attendance.rs:149 timeZoneId, {WINTZ} in search.rs:266). Run time: jiff reads the system's tzdata on Linux (bundled jiff-tzdb 2026f only on Windows/wasm); the AppImage brings no zoneinfo (host's); the Flatpak sees org.kde.Platform 6.11's. Found by reading the code (coordinator's question on TASK-1011, 2026-12-24); nothing built or run yet. Hotfix material for criteria 1 and 2 (they can move somebody's series); held for the tz4 result (TASK-1011 zone bug), then one bug-fix release on 0.6.5 and main. Not a 0.6.5 blocker.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 zone_named reads every id in WINDOWS_IDS: "British Columbia Standard Time" is America/Vancouver and "Alberta Standard Time" America/Edmonton, offsets checked in January and July 2027; one test over ALL ids: whatever windows_zone knows, zone_named knows too (red drill: the test fails on today's zone_named)
- [ ] #2 A series whose own zone name is unknown never gets times worked out in another zone: a change to its times is refused in words (as KEPT_REPEAT_REFUSED) or its times are left out of what is sent; changes that don't touch the times keep working (red drill)
- [ ] #3 search.rs:141's hard-coded map is gone; attendance.rs and {WINTZ} take events_tz's Windows id; if Microsoft's report service refuses the new names, the notes say so and the id it accepts is used
- [ ] #4 Run-time data recorded: which tzdata the KDE 6.11 runtime carries, and whether Qt's local time (JS Date, isoLocal) in the AppImage and the Flatpak uses system files or ICU 73's built-in data; if JS Date and jiff can disagree on one machine for these zones, that is fixed first
<!-- AC:END -->
