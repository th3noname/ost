---
id: TASK-1011
title: 'People in British Columbia and Alberta: the right zone for new meetings'
status: In Progress
assignee:
  - '@calendar-agent'
created_date: '2026-12-22T21:04:00Z'
updated_date: '2026-12-24T23:41:00Z'
labels:
  - calendar
  - timezone
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
British Columbia and Alberta stopped changing their clocks in 2026 (tzdata 2026d: America/Vancouver is -7 and America/Edmonton -6 all year from now on). TASK-1004's fix (release/0.6.3) maps a zone to the Windows id Graph takes and to Teams' key only when the zone keeps the same offsets. For these two, windows_id gives None, so a repeating or all-day event is refused. That happens only when the form has no zone because the availability read failed (mt_event_in's system-zone fallback): a clear refusal, never a wrong day, so it shipped. The bigger gap is elsewhere: for people there, local_zone_key gives PacificSt or MountainSt. Those zones still change their clocks, so a weekly meeting made in winter moves by an hour for them in March. Found by the coordinator while reviewing #882 (2026-12-22).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 What Teams does today is measured with the system on America/Vancouver and on America/Edmonton: its time zone list (any new zone for British Columbia or Alberta), and the zone and times its form sends for a new weekly meeting. The Teams version is recorded, and whether Microsoft has published new Windows zones for them.
- [ ] #2 OST does the same as Teams. If Teams gets it wrong and Outlook/Graph accepts a zone that keeps the time (checked live with a weekly event read back across March), OST uses that zone instead.
- [x] #3 The same-offsets check (windows_id, keeps_same_time) looks from now on, not from the start of the year, so a zone whose rules changed this year matches the zone it now keeps time with (Vancouver matches US Mountain/Arizona from now on).
- [x] #4 Tests don't depend on the box's tzdata. They include red drills that fail on the code before the change, for Vancouver and Edmonton in local_zone_key, windows_id and the middle tier's create.
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
On main once TASK-1004's fix (events_tz.rs) is merged there from release/0.6.3; not for 0.6.3.

2026-12-24 (calendar agent), e6a4ad612 + 06d63ec82 + 410e0dff9. The same-offsets checks now look from now on: probes on the 15th of each of the next 25 months, and keeps_same_time_from compares each zone's changes from now until 1 January four years on, not from the start of the year. key_for_iana keeps the named key only while its zone keeps the same time from now; otherwise it takes the first listed key that does. windows_id and the middle tier's create (teams_key_of in mt_event_in) do the same. With British Columbia on UTC-7 all year, America/Vancouver gets YukonSt (Yukon Standard Time, in Teams' list) and America/Edmonton gets a UTC-6 key; with the old rules, PacificSt and MountainSt as before. Tests use built TZif zones (bc_ab_zone: tzdata 2026d's change times, with and without the change) and don't depend on the box's tzdata. GitHub's runner already has British Columbia's change: its known_zones test read Vancouver -> YukonSt, so that test now checks only that the key keeps the zone's time. What Teams does, from its own code (Teams 26334, module 843891, the IANA-to-Windows map behind getUserTimeZoneID): America/Vancouver -> 'Pacific Standard Time', America/Edmonton -> 'Mountain Standard Time', a fixed table. Its list has YukonSt but no British Columbia or Alberta zone. So Teams' form most likely still sends Pacific and Mountain time; #1 measures it. search.rs's windows_zone (the Meetings tab search and attendance reports) sends the same names as Teams' map, so it is left as is.

3982e9400: GitHub's runner also has Manitoba on UTC-5 all year (America/Winnipeg -> SaPacificSt there), which the laptop's tzdata 2026d doesn't. known_zones_map_to_teams_keys therefore accepts a key other than the listed one only where the system's zone keeps a different time from now on than the listed key's zone, and then only a key whose zone keeps its time; Vancouver and Edmonton are checked the same way. GitHub zone tests: 38 passed (run 51536196813); clippy clean (on 410e0dff9; only a test changed since). Red drill (comparing from the start of the year again): 4 tests fail (run 51527022936).

Built so far: zones matched by the time they keep from now on (events_tz.rs key_for_iana, windows_id and teams_key_of, used by the middle tier's create), with tests on built TZif zones for British Columbia and Alberta and a known-zones test that follows the system's tzdata (#3, #4). Open: #1 (what Teams 26334 sends with the system on Vancouver and Edmonton) and #2 (OST against it, with a weekly read back across March), both in a slot.

Measured 2026-12-24 23:17 UTC on testpc1 (S8 step V, read only): Teams desktop 26334.1708.5530.6563 on Windows 10 Pro 26H2 build 26300.10251.
- Windows' zone list (tzutil /l) has "British Columbia Standard Time | (UTC-07:00) Pacific Time (British Columbia)" and "Alberta Standard Time | (UTC-06:00) Mountain Time (Alberta)", next to Pacific, US Mountain, Mountain and Yukon Standard Time.
- Teams' own zone list (desktop-assets calendar-locale-en-us-3ab34f40ec631204.js.gz): 140 labels, none for British Columbia or Alberta; "(UTC-07:00) Yukon" is there. The same list as in 1703.
- Teams' IANA-to-Windows map (454324-0b92eb53bc5c6286.js.gz): 130 Windows ids, none for British Columbia or Alberta. America/Vancouver and America/Whitehorse -> Pacific Standard Time, America/Edmonton -> Mountain Standard Time, America/Dawson_Creek and America/Fort_Nelson -> US Mountain Standard Time.
- So Teams sends Vancouver as Pacific, Edmonton as Mountain: wrong from March 2027, when Pacific and Mountain change their clocks and these two don't.
- For OST's own fix: we don't copy Teams where it's wrong; the instants have to be right first. This decides the later question of which zone name OST sends.

Later, not now (2026-12-24): a nicer zone name for a new meeting from a system zone without its own key (Vancouver, Edmonton): the mailbox's key when it keeps the time, else one of the same country (zone.tab), as the release line's key_keeping does; main takes TASK-1011's keeps_same_time_from (Yukon's; for Edmonton Central America's Etc zone). Instants are the same either way.
<!-- SECTION:NOTES:END -->
