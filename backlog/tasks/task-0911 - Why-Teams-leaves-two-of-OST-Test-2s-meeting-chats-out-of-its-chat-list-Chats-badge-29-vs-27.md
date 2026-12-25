---
id: TASK-0911
title: >-
  Why Teams leaves two of OST Test 2's meeting chats out of its chat list (Chats
  badge 29 vs 27)
status: In Progress
assignee: []
created_date: '2026-12-19T10:10:00Z'
updated_date: '2026-12-22T01:47:00Z'
labels:
  - parity
  - desktop
  - chat
dependencies:
  - TASK-0890
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-0890's live check on testpc2 (2026-12-19 07:41 UTC, OST Test 2): with TASK-0890's list rules in place, OST's Chats badge counted 29, and fresh Teams web's folded Chats showed 27 at the same moment. The two extras are meeting chats: "Meeting with OST Test 3" (19:meeting_NTRiZTg1NzAtOGNhNS00YjJhLWE4ODEtMzc2NjM4NDQwM2Fi@thread.v2) and "OST declined meeting check" (19:meeting_NzM5ZWFiMWYtZmFmOS00OWJjLTg0MDctNjgyZTQxNmRlODJh@thread.v2).

Evidence so far:
- Neither is a declined meeting. In OST Test 2's CSA clean sync the first has no userMeetingInfo, and the second has rsvpStatus "None". Only two other chats are Declined (of 180 the sync names: 5 "None", 173 with no userMeetingInfo).
- CSA's clean sync names both, so the source rule (chats only from the group-chats and non-recent-chats start-up reads) doesn't apply.
- Both have someone else's RichText last message and are unread in OST.
- The "OST declined meeting check" meeting was cancelled on 2026-12-10.

Candidates, from Teams 26334's chat list code (TASK-0890's findings):
- the cancelled meeting;
- the clear-history / retention horizon check in the list's inclusion filter (module 980214's o.lb, module 216480);
- the age limit (module 141703's tz: 28, 30*N or 360 days);
- the 26334 ECS mode for meeting chats;
- another meeting-chat rule elsewhere.

Bundle passes are read-only, from Teams' install on a test PC.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The rule that leaves these two chats out is found in Teams 26334's code (read-only), with its module and condition in the notes
- [x] #2 OST applies the same rule, with a unit test for each condition it reads, or the notes say why it can't
- [x] #3 Re-measured for OST Test 2: OST's Chats badge equals fresh Teams' at the same moment
- [x] #4 Live check of Teams' RSVP mode in this tenant: a meeting chat someone else made, answered Tentative (and one answered Follow, if Teams web offers it), shows muted in Teams or not; muted means v1, and OST switches to it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Found (2026-12-20, read-only: the thread reads of 17:30 UTC on testpc2, and Teams 26334's bundles from testpc1, on the laptop):
  - Teams lists the two extras: the 12:31 UTC capture of 2026-12-19 has them as muted-chat rows in its Chats section (the capture script filed them under the section heads). So Teams shows them muted and leaves them out of the Chats badge; it doesn't drop them.
  - Teams' mute (module 141703's tN) reads a chat's alerts property ('false' muted, 'true' not, trimmed, any case: tp); for a meeting chat without one, its default (tD): never a thread you made (creator); otherwise, in its v2 RSVP mode with the default settings, muted unless your RSVP is Accepted, Tentative or Follow (None, Declined or none: muted); in v1, Tentative and Follow are muted too. The badge (isConvUnread) skips muted chats; with a Muted chats section on, the folder code routes them there.
  - OST Test 2's chats, thread reads: 'Meeting with OST Test 3' (NTRi...), made by someone else, no RSVP, no alerts: muted. 'OST declined meeting check' (NzM5...), made by ost-test1, RSVP None, no alerts: muted. 'Quarterly all-hands' (MzQ3..., a backroom chat), made by OST Test 2, no alerts: not muted. 'Meeting with OST Test 2' (YzZm...), made by OST Test 2, alerts true: not muted. No unpinnedTime, historyHiddenTime or clear-history time on any of them: the hidden and retention rules play no part.
  - Teams' CSA mapper keeps a chat's creator (threadProperties.creator) and, when the sync says, its isMuted (as alerts); the chat service's conversation list has neither. OST takes both from the CSA sync it already reads.
- Built (task-0911-meeting-chats-left-out): each meeting chat's maker and mute kept from the CSA sync (an older kept file synced clean once); alerts read as Teams reads them; the default mute applied to the row's muted, which drives the badge and the banners (muted chats banner only for mentions). Tests: the four chats above, your own chat with RSVP None, Accepted/Tentative/Follow/Declined, alerts overriding either way, the sync's isMuted standing in, a chat that isn't a meeting chat. The mode is v2 until the live check; the user's own notification settings are a task of their own.

- Live mode check, 2026-12-20 21:00 UTC (OST Test 2, a throwaway profile on testpc2; Teams web on winpc): inconclusive, nothing changed. 'Meeting with OST Test 3' has no calendar event for OST Test 2 within 60 days either side, and every live unanswered meeting someone else made has a chat OST Test 2 isn't a member of (not in its sync or list). So no meeting could be answered; no RSVP was changed. Teams web's capture matched rows by title, and three chats are titled 'Meeting with OST Test 3', so its rows can't be used; the capture is to scroll the whole Chats section and read muted chats by their own marks first. Next: read the mode from the ECS settings Teams web holds for OST Test 2 (read-only).
Built so far (#806, 2026-12-20): Teams' meeting-chat mute (a chat's alerts, else for a meeting chat its default: never yours, by the CSA creator or the list's isCreator; otherwise muted unless your RSVP is Accepted, Tentative or Follow, v2), with the makers and mute kept from the CSA sync (an older kept file synced clean once, its RSVPs and makers kept), the row's muted driving the badge and the banners; tests for the four chats and every case: AC #1 and #2. Open: AC #3 (the badge re-measure) and AC #4 (the mode in this tenant).

- AC #4, Teams' RSVP mode for OST Test 2 (2026-12-20/21, read-only): Teams picks it per meeting chat (module 306743's p6) from ECS flags; OST reads them from its own ECS read, the desktop's settings (app 49), as Teams desktop does. Teams 26334's config-prod chunk sets chat's enableRSVPBasedMeetingChatNotifications and activityNotification's enableMeetingChatNotifications and RSVP-based dropdowns true, and no chunk defines meetingConversation's RSVPv2 flags or threshold (config-life, Teams free, has the RSVP-based ones off: legacy). OST Test 2's ECS, read through OST at 01:02 UTC on 2026-12-21: activityNotification.enableMeetingChatNotifications = true, and none of the RSVP flags set. So OST Test 2 is in v1: Teams mutes a meeting chat someone else made unless you accepted it (Tentative, Follow, None, Declined and no RSVP muted), never one you made, and hides a declined one until it's shown again. The follow-up applies the mode at runtime (RSVP-MODE logged once a sign-in; all 412 of OST Test 2's meeting chats V1).

AC #3 re-measured (2026-12-22 01:22 UTC, OST Test 2, in TASK-0894's live slot; c0707/out/c894w-20261222T011542Z/compare-web-before.txt): OST's Chats badge 26, fresh Teams web's (a new Chrome profile on winpc, signed in for the run) 26, and the same 26 chats by id. Teams desktop on testpc2 showed 34: its long-kept list holds 8 chats a fresh Teams doesn't list (six "OST and OST Test 3" group chats, "+1 +1 805-555-0100 and OST", "OST TEST 350 copy", the last with no last message in the chat service's list).
<!-- SECTION:NOTES:END -->
