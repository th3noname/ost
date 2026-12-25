---
id: TASK-0635
title: >-
  Activity feed as Teams: remaining notification types, item ··· menu, paging,
  app and recap targets, Activity shortcuts
status: In Progress
assignee:
  - '@shell-agent'
created_date: '2026-12-09T01:05:00Z'
updated_date: '2026-12-25T00:31:00Z'
labels:
  - parity
  - desktop
  - shell
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams' Activity (docs/parity/shell-settings.md §5, docs/spec/activity-feed.md): notification types with their own wording and glyphs (@team/@channel, made owner, trending, meeting invite / update / cancel / forward, status-change alert, app notifications); each item's hover ··· (mark read/unread, turn off that kind of notification); 30 days of feed with paging; opening an app activity follows its customTapAction (recaps, Planner tasks); in Activity, Ctrl+Alt+K marks all read and Ctrl+Alt+U / Ctrl+Alt+M filter the feed (re-check on Teams 26304, which binds Ctrl+Alt+U to the chat list's Unread pill); a More filters dropdown (Replies, Reactions, Apps, Voicemail, Missed calls) if Teams 26304 still has it (unverified).
Gap items: docs/parity/gaps-shell-calendar-files.md §9 (1 item), §10 (5 items).
Built so far: src/api/activity.rs words tag mentions, mentions, replies, reactions, reminders, added to team, channel shared with your team, missed calls, voicemail and msGraph app activities (activity.rs:663-765; the rest fall to "{who}: {type}", :766); customTapAction parsed (:860) but never opened (Main.qml:4622-4644); newest 200 loaded (ACTIVITY_LIMIT, backend.rs:13356); header ··· with Mark all as read and Notification settings, filter box and Unread / @Mentions / Tag mentions pills (ActivityView.qml:116-154, TASK-0367); Shift+Esc marks all read (Main.qml:441).

Priority from the gap list: P2. Created by the 2026-12-08 parity audit of docs/parity/gaps-shell-calendar-files.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Every activity type Teams words has Teams' headline, place line and glyph in OST, checked against Teams desktop for the same feed
- [x] #2 Hovering an item shows Teams' ··· with its actions, and each works as in Teams
- [x] #3 Scrolling to the end loads older items back to Teams' 30-day limit
- [ ] #4 Opening an app activity (meeting recap, Planner task, other apps) goes where Teams goes
- [x] #5 Activity shortcuts and the filter set match Teams desktop 26304, checked side by side
- [x] #6 Unit tests cover the new types' parsing and wording
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Read Teams 26304's activity processors (titles per type), item ··· options per processor, retention and paging, app targets; check the feed on testpc2.
2. Parse and word the remaining types (@team/@channel/@Everyone, made owner, shared channel, followed posts); unit tests.
3. Item ··· menu (read/unread, Remove, Notification settings, turn-offs, Call back, Chat) with activity_menu.mjs + tests.
4. 30-day paging on scroll; app items open their customTapAction.
5. Activity shortcuts (Ctrl+Alt+U, Ctrl+Alt+M, Shift+Esc) and dialog section; live checks.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Teams 26304 activity processors (shared worker m2n: mention_team/channel via the thread's name, General, Everyone, promoted to admin, added to a shared channel, follow) and item options per processor; feed compared with Teams' Activity on testpc2 (reactions, calendar updates, missed calls, voicemail, cancellations).
- New wording with Teams' string ids; unit tests (parse and words).
- Item ··· (read/unread, Remove, Notification settings, Turn off likes and reactions / team and channel mentions / an app, Call back, Chat).
- 30 days: older pages on scroll (syncState), net tests with recent times.
- App items open their customTapAction, else the thread, else the browser.
- Keys in Activity: Ctrl+Alt+U, Ctrl+Alt+M, Shift+Esc; the dialog's Activity feed section as Teams'. Teams 26304 has no More filters dropdown.
- --activity-check-test logs the feed, the first item's menu, the filters and paging (run pending a build that loads; the first run caught a binding on the wrong view, fixed).

Side by side, 2026-12-11 (OST as test2 on testpc1 WSL, build b894f5a3; Teams 26304 as test2 on testpc2, read by UIA and CDP):
- Feed: the same items in the same order with the same headlines and times. Meeting cancel/update items: subject plus 'Dec 10, 2:00 AM - 2:30 AM'. Missed calls and voicemail: Call / Chat. Reactions: 'reacted to your message'. Two differences, now fixed: Teams words being added to a private channel as 'OST Test 1 added you to a channel' with 'OST Test Team › OST leave check private' (its UC(): AddedToChannelTitle when the source thread is a channel), and an app item's details (a meeting's subject) wrap to two lines.
- ··· on a calendar item: Teams' menu is Mark as unread, Remove | Notification settings, Turn off Calendar (red). OST's is the same.
- Filters: Teams' chips are Unread, @Mentions and Tag mentions, the same as OST's; OST's Unread lists 26, @Mentions 4.
- Paging: OST pages back to 2026-11-15 (84 items) until the service has no older page.
- Still differs: opening a calendar item shows Teams' meeting details in Activity's own right pane (Remove from calendar, Show meeting info); OST goes by the item's link.

Calendar items in Activity's right pane, 2026-12-11 (OST as test2 on testpc1 WSL, builds 52d15d0bf8 / 0e218df253; Teams 26304 as test2 on testpc2 by CDP):
- Teams opens a Calendar app item (link /l/meeting/details?eventId=...) beside the feed: the calendar icon and subject, Chat / Shared / Details / +3, pop-out; Remove from calendar | Copy link, Forward, Show as: Free, Category: None; the time, Show meeting info, Add meeting notes; Tracking. It does so for the newest item Activity opens by itself too. Escape in the feed leaves it open; the window is titled 'Activity | <subject> | ...'.
- OST now hosts the calendar's own event page there (CalendarView.showEventIn / MeetingForm on Teams' page layout, teamsPage): found by the link's eventId (else start and subject), its week read and the calendar's week put back; Remove from calendar (a canceled invitation), Copy link, Forward, Show as, the pop-out; the newest item too; another item, leaving Activity, or the page closing itself puts the form back; a draft or popped-out form is left alone. The window title names the meeting.
- --activity-calendar-test: the newest calendar item hosted on its own (auto true), the first and second calendar items' pages in the pane with their subjects, a chat item's conversation replacing it, the page closing (Escape's path) leaving the pane empty with the feed in place. ACTCAL lines; actcal-pane.png beside Teams' teams-actcal.png.
- Still differs on the page: OST shows the meeting's fields read-only (title, people, time, location, body) where Teams shows the time line, Show meeting info and Add meeting notes; no Shared tab or Category: None; Tracking needs a 1000 px wide page in OST (Teams shows it at 937).
- Added to a private channel: live items carry sourceThreadType space (not topic), so 928cfb10b never applied. Now the thread is read and a private channel's reads 'OST Test 1 added you to a channel' (verified live); its place line is still empty (the channel isn't in test2's teams list, and the thread OST reads names the channel where Teams' cached conversation names the team).

Built so far (2026-12-17, #433): a Calendar item's meeting opens beside Activity's feed as Teams' page (its command bar, Teams' RSVP popover for an invitation: the day view, Notify organizer, the email, Accept/Tentative/Decline, a series asks which), edits there guarded by Discard event, a failed week read says so with Try again; places as chips (a room removable only where the update sends it); being added to a channel or a private channel worded as Teams words it, also when the channel comes from the teams list; app items' details on two lines. Open: AC #1 (the remaining activity types), #3 (paging back to the 30-day limit), #4 (app activities' targets).

Type table against Teams 26334's activity processors (2026-12-23; shared worker's getFirstLineReasonString / getIcon; string ids only):

| Type / subtype | Headline id | Badge (Teams' icon → Fluent regular 16, tone) | OST |
|---|---|---|---|
| mentionInChat / person | k20ny01cj, thread version | Mention, orange | had it |
| mentionInChat / everyone | kdmrx0muf | People, orange | had it |
| mentionInChat / nearby | k18csqr3v | LocationRipple, orange | added |
| mention / person, tag | k20ny01cj; in a thread k11bvhxkm | Mention, orange | tag-in-thread added |
| mention / channel, team | group mention ids | Channel / PeopleTeam, orange | had it |
| priority | k7wb7ywo4 | AlertUrgent, orange | added |
| call / missedCall, missedMeetingNudge | missed call ids; nudge k90mmdqye + place k2g2uhdzq | CallMissed, orange | missed call had it; nudge: (b) |
| call / voicemail | k8rphovyq | Voicemail, orange | had it |
| teamMembershipChange / addedToTeam, addedToSharedChannel, join requests | added ids; AAD kblxnh5e8 / kah43o5g2 | PeopleAdd, brand | AAD wording now only for Teams' two admin apps (or a nameless app); join requests kc06e8geu/k776sep2a/k35gn2ehx: (b) |
| teamMembershipChange / promotedToTeamAdmin | k1l1ie1fd; private channel kdz7gu0zb | Ribbon, brand | private channel added |
| teamMembershipChange / promotedToSharedChannelOwner | k47vfv21p / k3awmbqxu | Ribbon, brand | (b) |
| teamMembershipChange / teamShare… | had | ChannelShare, brand | had it |
| teamMembershipChange / …Unshare… | k2rcl348r / kb8dbr2sx / kcyeo1pyq / k5wus7e42 | ChannelDismiss, brand | (b) |
| follow | had | Channel (reply: ArrowReply), brand | had it |
| reply, replyToReply, replyInChat | had; +N k9e4sss1i / k7jvvfmwn / k29aauh49 / kb9p4tre0 | ArrowReply (Teams draws its own), brand | +N: (b) |
| dLP / warning, notifySender | kx7rbzqg / k8okp7iux; preview k8sii2ck6 | none | added, only about your own message (source you or no person) |
| threadActivity / messageMoveCompleted | k5u5nnog | ChatCursor, brand | added (no preview) |
| threadActivity / convertChat… | k325gkvt / kanynh9qz | LockClosed, brand | (b) |
| dueReminder(InChat) | had | ClockAlarm, brand | had it; channel reminder place: (b) |
| calendar | had | CalendarLtr, brand | had it |
| thirdParty | (b) | Apps, brand | badge only |
| msGraph | app template | the app's icon | had it |

Badge colours (Teams' tokens): orange colorPaletteDarkOrangeBackground1 / Foreground3 (#FDF6F3 #411200 / #DA3B01 #E9835E, HC black/white); brand colorBrandBackground2 (#E8EBFA #2F2F4A, HC black) with OST's brandForeground1 (colorBrandForeground1) for the icon. Missed call and voicemail turn from red/orange-red to Teams' orange.

Types without a processor: Teams drops an item whose activityType has no processor (getRelevantProcessor → skipped), but the set includes enabledGenericActivities from its service settings, so no type can be confirmed processor-less from the code alone. OST keeps such an item in plain words and logs its type once (ids only); nothing is hidden.

"OST call" (and "OST meeting") for Teams' product name: introduced in 65c8ba492 (TASK-0142, i18n), on purpose with the rest of OST's product-name rename; left as is.

Still (b), second PR: the +N reply headlines, ChatP place for group chats (kalgef5ub, k7dq4zo7i, k9ybdnm3y, k2gijpv1u, kav8nwl3t), the channel reminder place, shared-channel owner, unshare, join requests, thirdParty headline, convertChat, missedMeetingNudge.

- 2026-12-25 00:18 UTC, slot A+B on testpc2 (main be65f3dcb, OST Test 2, Teams 26334.1708 side by side). #3: both lists end at 2026-11-25 (Teams' oldest item 11/25, OST's oldest 2026-11-25T16:37Z, no more to load), within Teams' 30 days; Teams' list held 81 rows at its end, OST's 141 items (Teams' count is the rows it had rendered, not compared). #1: two types read differently: a meeting update (msGraph privateMeetingUpdated) shows its raw DateTimeRange text in OST, where Teams shows 'OST Test 1 updated <meeting> <time range>'; missedMeetingNudge shows 'OST Test 3: missedMeetingNudge' in OST, where Teams shows 'OST Test 3 asked you to join a meeting' with the meeting's name. Neither ticked.

- #3 checked (read 00:30 UTC from slot A+B's captures): scrolled to the end, OST loaded back to 2026-11-25T16:37Z and stopped (more: false; the 3rd to 5th scrolls added nothing); Teams desktop 26334's list, scrolled the same way until nothing new came, ends at 11/25 too (its last rows: OST Test 1's updates of Design review and Weekly team sync, and a reaction, all dated 11/25). 2026-12-25 less 30 days is 2026-11-25. The counts (OST 141 items, Teams 81) aren't comparable: the Teams reader kept one row per distinct label, and the feed repeats labels (voicemails, missed calls, nudges).
<!-- SECTION:NOTES:END -->
