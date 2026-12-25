---
id: TASK-0976
title: >-
  Calendar Meet now: Start meeting after Get a link to share joins that meeting,
  not a new one
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-22T08:02:00Z'
updated_date: '2026-12-22T09:04:00Z'
labels:
  - desktop
  - calendar
  - calls
  - bug
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the CI agent while rehearsing on 0.6.0; 0.6.1 (d240b0751) and main (9547f5ec0) have the same code.

In Calendar > Meet now, "Get a link to share" makes meeting A and shows its link. "Start meeting" then makes a new meeting B and joins it: CalendarView.qml's Start button always sends calendarAction("meetNow", {start: true}), which creates a meeting (api::calendar::meet_now). So everyone who opens the shared link waits in an empty meeting A.

The same run logged "Meet now chat update failed: HTTP 404" for the meeting it joined. update_instant_meeting reads the new meeting's chat right after the meeting is made, and the chat service may not have the thread yet. Whether that is the same bug or a second one is to be settled here.

What Teams does (26334, bundle 61988 module 340559; 648378):
- useGetInstantMeetingLink: createOrGetInstantMeetingInfo(meetingTitle) makes the meeting and keeps its eventData in the flyout's state (MeetingLinkObtained).
- useStartInstantMeetingFromLink: starts that same event (instantMeetingOptions.existingEvent), named by its subject.
- Without a link, useStartInstantMeeting makes one meeting.
- createOrGetInstantMeetingInfo has no cache in the service; it always calls createAndGetInstantMeetingEventJoinInfo. So a flyout opened again starts without a link.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 After Get a link to share, Start meeting joins the meeting whose link is shown (no second meeting is made), named as Teams names it
- [ ] #2 Start meeting without a link makes exactly one meeting, and a second press while it is being made makes none
- [ ] #3 Closing the panel and opening it again starts without a link, as Teams does
- [x] #4 The Meet now chat update no longer fails with HTTP 404 on a just-made meeting, or the cause is shown to be separate and tracked
- [x] #5 Tests: Start after a link joins the same meeting; Start without a link makes one meeting; a red drill shows the tests fail on the old behaviour
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. QML: Start meeting goes through meet_now.js. With a link it sends meetNowStart {joinUrl: that link, subject: the name it was made with}; without one it sends meetNow start:true. One request at a time (busy; the buttons are disabled), and a link answer for a panel since closed isn't shown in the next one.
2. Backend: meetNowStart joins the given meeting and updates its chat as started (update_instant_meeting started=true). meetNow's answer says start, so a link answer is told apart from Present's own Meet now.
3. update_instant_meeting asks again on a 404 (0.5/1/2/4 s), the chat of a just-made meeting.
4. Tests: node meet_now.test.mjs (Start after a link, Start without, Get link, busy) with a red drill; Rust calendar_net_tests (404 then 200 asked again; 403 not).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Teams 26334's bundle (61988 module 340559; 648378):
- useGetInstantMeetingLink calls createOrGetInstantMeetingInfo(meetingTitle) and keeps the eventData in the flyout's state.
- useStartInstantMeetingFromLink fires the calling intent with that event as instantMeetingOptions.existingEvent, and meetingName is the event's subject. So a name typed after the link is made neither makes a new meeting nor renames it. OST does the same (meet_now.js start: linkSubject).
- createOrGetInstantMeetingInfo has no cache: the service always calls createAndGetInstantMeetingEventJoinInfo. The state lives in the flyout, so a flyout opened again starts without a link and makes a new meeting on its next Get link. OST's openFresh already did this.
- Teams' updateInstantMeetingInfo reads the chat with chatServiceClient.getThread and has no retry of its own in that code.

The 404: update_instant_meeting runs right after the meeting is made (both for Get a link and for Start), and its first call reads the new chat. A 404 there means the chat service doesn't have the new thread yet. That is a second, separate fault (a race), not the same cause as the second meeting. With the fix, Start after a link no longer makes a meeting; the 404 can still happen for any just-made Meet now. Fix: ask again on 404 after 0.5, 1, 2 and 4 s; any other error isn't retried. Each step now has its own context in the log line (the chat, the chat topic).

main (9547f5ec0) has the same Meet now code. Its harness blocks have moved to HarnessMode files, so this goes there with the 0.6.2 merge.
Node: meet_now.test.mjs passes 3, fails 0. Red drill (Start's link branch removed): passes 2, fails 1. Restored: passes 3, fails 0. qmllint on CalendarView.qml: 0 above the baseline. rustfmt is clean. The Rust test runs on CI or ghbuild (no cargo here).

Box run (macmini, wslbuild, tree of e7917d465; d099afb4b after it changes only QML):
- CI's two clippy runs: workspace rc 0, ost-desktop with test-harness rc 0.
- cargo test -p teams-cli --lib -- api::calendar::net_tests meet_now: 46 passed, 0 failed. a_meet_nows_chat_not_there_yet_is_asked_for_again and a_meet_nows_chat_is_updated_as_teams_does are among them.
- Red drill for the 404 retry (the retry's condition made false): that test FAILED (rc 101). Restored: 1 passed (rc 0).
- The node red drill is recorded above.
Live check (Get a link, Start, test2 joins through the link and meets OST; then Start without a link): moved to the shared 0.6.2 check, which can use the RC commands meetnowpanel and meetnowstart.
Release note: "Calendar: Start meeting now opens the meeting whose link you shared, instead of a second one."

After d099afb4b (the QML changed after e7917d465):
- The panel's answer handling moved to meet_now.js answer(). CalendarView calls it.
- meet_now.test.mjs: 7 pass, 0 fail. It covers answer(), the Get a link then Start flow (one meeting made, Start joins it), a close during Get a link, and the wiring in CalendarView.qml and HarnessTimers.qml.
- Red drill 1 (the closed-panel guard removed): 5 pass, 2 fail.
- Red drill 2 (the Start button back to calendarAction meetNow start:true): 6 pass, 1 fail.
- Restored: 7 pass, 0 fail.
- All node tests (desktop/tests/*.test.mjs): 458 pass, 0 fail.
- qml6 offscreen (Qt 6.11.2) loads meet_now.js as a .pragma library, and start, answer and getLink return what the node tests expect.
- qmllint on CalendarView.qml: 0 above the baseline.
- ESLint isn't installed on the laptop; CI's Lint job runs it.
<!-- SECTION:NOTES:END -->
