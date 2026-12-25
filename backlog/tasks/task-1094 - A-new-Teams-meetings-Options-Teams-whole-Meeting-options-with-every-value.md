---
id: TASK-1094
title: 'A new Teams meeting''s Options: Teams'' whole Meeting options, with every value'
status: To Do
assignee: []
created_date: '2026-12-24T11:32:00Z'
labels:
  - calendar
  - parity
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams 26334, measured 2026-12-24 on testpc1 (test account 1), New ▸ Event:
- The form is Outlook's hosted one. Turning on "Microsoft Teams meeting" makes the online meeting at once (OWA graphql createOnlineMeeting), before Save.
- Its options are readable about 1.2 s after that create: GET .../beta/meetings/v1/options/<tenant>/<organizer>/<thread>/0/0 answers 200, no 404.
- The Options button next to the toggle opens the whole Meeting options dialog (Meeting access, Advanced protection, Roles, Production tools, Participation, Recording and transcription, Copilot and other AI, Accessibility) showing the meeting's real values (this tenant: lobby People in my org and guests, recording Off). There is no separate More options link.
- Apply POSTs every option with the changes (AutoAdmittedUsers OrganizerOnly; AutoRecordAndTranscribeMode AutoRecordingAndTranscription for Record and transcribe) and the answer has success true and a success per option.
- Save is OWA CreateCalendarEvent; no options request follows it.
- Discarding the form leaves the online meeting made by the toggle (Teams's own behaviour), with no calendar item.
- Teams' lists: Who can bypass the lobby? has six values (Everyone; People in my org, trusted orgs, and guests = EveryoneInSameAndFederatedCompany; People in my org and guests; People in my org; People who were invited; Only organizers and co-organizers). Record and transcribe automatically has four (Record and transcribe = AutoRecordingAndTranscription; Transcribe only = AutoTranscriptionOnly; Record only = AutoRecordingOnly; Off).
OST's new-meeting pane offers two of the options with fewer values, and no way to the rest before the meeting exists.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The new meeting's lobby list offers Teams' six values and the recording list Teams' four, each set on the meeting as the value Teams sends
- [ ] #2 A new Teams meeting's form can open the whole Meeting options with the meeting's real values, as Teams' Options does
- [ ] #3 A value the person did not pick is neither shown as the meeting's nor sent; what a discarded form leaves behind is decided and written down
- [ ] #4 Tests: each value's mapping, and the options dialog opening on values read from the meeting; each with a red drill
<!-- AC:END -->
