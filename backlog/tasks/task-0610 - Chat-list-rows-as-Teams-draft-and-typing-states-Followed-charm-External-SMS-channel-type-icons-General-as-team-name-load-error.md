---
id: TASK-0610
title: >-
  Chat list rows as Teams: draft and typing states, Followed charm,
  (External)/(SMS), channel type icons, General as team name, load error
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-09T01:02:00Z'
updated_date: '2026-12-25T01:03:00Z'
labels:
  - parity
  - desktop
  - chat
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams (docs/spec/chat-list-and-header.md §3, §5.1; docs/parity/teams-channels.md §4):
- A chat with only a local draft shows the preview "Draft" (chatList:chatList_draft_chat_preview) with a draft icon and its own menu (Open in new window, Discard); empty drafts are auto-discarded.
- Typing indicator in the row (enableSimpleCollabLeftRailTypingIndicator, live on).
- Followed charm on threads you follow.
- "(External)" / "(SMS)" label and trust indicator after the title.
- Private, shared and archived channel icons on channel rows.
- With enableSimpleCollabTeamNameOverGeneralChannel (live on) a General row shown alone (in a section) reads as the team name.
- When the list fails to load: "We ran into a problem getting your chats and channels." with Retry.

Gap items: docs/parity/gaps-chat-messages.md §A6 (load errors), §A7 (2), §A8 (4).

Built so far: rows with previews, time stamps, mute picture, unread dot and bold, meeting-in-progress sound-wave (ChatList.qml:1560-1760, TASK-0046); the channel type in the row tooltip (ChatList.qml:1528); drafts are known to the list (draftIds, Quick views ▸ Drafts).

Priority from the gap list: P2. Created by the 2026-12-08 parity audit of docs/parity/gaps-chat-messages.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A chat with only a draft shows "Draft" and Teams' draft icon, with Open in new window and Discard in its menu; an emptied draft drops the state
- [x] #2 Someone typing shows in the row as in Teams
- [ ] #3 Followed and (External)/(SMS) charms show where Teams shows them
- [ ] #4 Private, shared and archived channels carry Teams' icons
- [x] #5 A General channel in a section reads as its team's name
- [x] #6 A failed list load shows Teams' message and Retry reloads it
- [ ] #7 Compared side by side with Teams desktop
- [ ] #8 These gaps, reopened from Done in the 2026-12-08 recheck, are closed and checked against Teams desktop: declined meeting chats aren't hidden, and there's no 30 s temp-hoist for channels (ChatList.qml:476)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Measure rows on Teams web and Teams desktop 26304, with the bundles
2. Typing in rows (typingChatsJson), (External), General as the team name, load error with Retry
3. Drafts, Followed, (SMS), channel type texts, hidden-chat rules (declined meetings, temp hoist)
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Typing (AC #2): dots replace the preview line in a chat's row while someone types there: chats only, rosters of 20 or fewer, not the chosen chat (Teams 26304's rule).
- AC #5: General shown alone (in a section, or with Channels only) reads as its team's name; checked by --chat-sections-check.
- AC #6: "We ran into a problem getting your chats and channels." (or "…your chats." / "…your channels.") with Retry, which reloads.
- (External) goes after an external chat's preview. The Followed charm, (SMS), drafts and the hidden-chat rules (AC #8) are still open.

- Still open for the follow-up PR: #1 drafts, #3 Followed and (SMS), #4 the Private/Shared screen-reader text (Teams 26304's rows show no icon), #8 declined meeting chats and the 30 s channel hoist.

- #8 (follow-up PR, 2026-12-10): declined meeting chats are hidden by Teams' rule (meetingInfo rsvpStatus "Declined", unless shown again after the last activity), covered by Rust tests. No declined meeting chat was at hand to see live. channelTempHoistThresholdInSeconds (30) marks a channel you created in the last 30 s as new; it doesn't hoist hidden channels. A hidden channel stays while it's open, as in OST already. AC #8 waits for a live declined chat.
- #4: Teams 26304's channel rows show no type icon. Their describedby spans give "Private" / "Shared" to the screen reader, and OST's row now does the same. Archived channels weren't seen in a list. AC #4 is open until they are.

- #4, 2026-12-10 (Teams desktop 26304, testpc2): a private channel's row shows a 13 px lock after its name (private-lock-icon, NeutralForeground3, hidden from the screen reader), and the row is described only as "Has context menu". OST now draws the lock, and the "Private"/"Shared" description is taken back. The shared and archived rows weren't seen (the shared channel couldn't be joined), so #4 stays open.
- #8, 2026-12-10, under the account locks for ost-test1/2/3:
  - ost-test1 scheduled "OST declined meeting check" with OST Test 2 and 3, and cancelled it afterwards.
  - The meeting chat never reached anyone's list, in OST or Teams desktop. Posting from OST didn't take: ost-test1's chat service was throttled (429), and OST Test 2's post didn't surface the chat either. So the decline couldn't be seen live; the rule stays covered by Rust tests only.

- #4, 2026-12-13 (Teams web bundles of 26334's era, read from the public CDN): the channel row (simple-collab item, chunk 140724) puts LockClosed (private-lock-icon) or ChannelShare (shared-channel-icon) in its iconAfter slot after the name, fontSize small with a 2 px margin (Griffel f1hzsgrp/frqbfng). An archived channel (isArchived) gets Archive in the row's aside, where the time stamp goes, which then isn't shown (padding 0, colour --icon-after-color). The icons are bundleIcon(Filled, Regular) pairs. OST now draws channel-share for shared channels in the lock's place and archive-20 in the aside for archived ones, with the name kept clear of it.
- Still to see live: no shared or archived channel is in the test accounts' lists, so a shared channel and an archived one are needed for the Light, Dark and High contrast check; and which variant (Filled or Regular) Teams shows at rest is still to read from the private lock in a live session.

- Charms, from Teams web bundles of 26334's era (2026-12-13; chunk 25182 module 972076, chunk 140724, simple-collab-app):
  - A row's aside shows its time stamp only while it has no charm. An archived channel's Archive icon and a call's sound-wave are charms, so either one replaces the time stamp.
  - With enableBadgingVNextBrandColors (on in 26334: the unread dot is the brand dot, as measured), the row charms are only Followed and the meeting/huddle sound-wave. The Draft, Important, Urgent, Reactions and @ charms aren't drawn on rows. So #1's 'draft icon' is not drawn on a row in 26334; what remains of #1 is the draft chat (a new chat with a draft: isNewChat, shouldAutoDiscard, preview 'Draft' (lieChatDraftPreview) only with message previews on, and a menu with Discard).
  - The left rail passes no isFollowed for chats or channels. Only the thread list's items get it (isFollowed && showFollowUnfollowAction, chunk 122032), with a custom chat-bubbles-and-tick icon (module 841476) in BrandForeground1. So #3's Followed charm belongs to thread items, not chat list rows.
  - The three left rail chunks read (140724, 25182, simple-collab-app) have no SMS label; '(SMS)' exists in the strings (k4m3uucnv). It is still to be seen live on an SMS chat's row (OST Test 2 has '+1 805-555-0100 and OST').

- #4 live, 2026-12-14 00:05–00:13 UTC, Light:
  - Fixtures: ost-test1 made two channels in OST Test Team through OST (logged in review-fix-queue.md with undo steps). 'OST shared fixture' (19:vP0shgsG…) is shared, with OST Test 2 and OST Test 3 as members. 'OST archived fixture' (19:a483b2fd…) is standard, then archived.
  - Teams desktop 26334 (testpc2, OST Test 2, CDP geometry, exact): the shared row has shared-channel-icon at 13 x 13 in #616161, 2 after the name, 7.5 down the 28-tall row. Its New badge is 10 after the icon, 16 tall and 28.55 wide.
  - OST (int6 build, this branch's QML) drew channel-share at 13 x 13 in #616161, but 4 after the name with New 8 after it and 18 tall. These are now 2 and 10, and the channel row's New badge is small (16 tall, 4 either side of the text). The private lock shares the slot and its CSS (bundles), so it moves to 2 as well; it was measured at 4 on 26304.
  - The archived channel isn't in either app's list: new channels start hidden. Its Archive icon still needs it shown for OST Test 2, then a check in Light, Dark and High contrast, with the shared icon in Dark and High contrast as well.

- Rebased onto main after #531 (2026-12-14): the channel name now ends before the hovered ··· (from #531) and before the archive icon, with the measured icon and New badge gaps (this PR). The archive icon takes the same theme.onFill colour as the type icon, so it stays legible on High contrast's hover fill.

- #4 live, 2026-12-15 04:38–04:45 UTC (testpc2, OST Test 2, Teams 26334 against OST int7):
  - The shared icon matches in all three themes: Light #616161 (2026-12-14), Dark #ADADAD in both apps, High contrast #FFFFFF in both.
  - Teams 26334 doesn't list an archived channel in the left rail. 'OST archived fixture' was shown for OST Test 2 and Teams was restarted, and it still listed only General and the shared fixture under OST Test Team. OST lists the archived channel with its Archive icon. The row code in Teams' bundles has an archive icon, but no live row shows one, so the archive icon can't be compared. That OST lists archived channels at all is the gap, filed as its own task.
Built so far: shared and private channels carry Teams' icon after the name, with the measured gaps (2 after the name, New 10 after the icon, the small New badge), matched in Light, Dark and High contrast. Archived channels get the Archive icon from Teams' bundles, which can't be compared live because Teams 26334 doesn't list archived channels (new task).

- Correction (2026-12-19): the harness's --chat-meeting-check=decline phase sent the RSVP word "decline", which api::calendar::respond has refused since before the phase was written (it takes "Accept", "Tentative", "Decline" or "Follow"; "Not a response: decline"). So a live decline from it would have failed even if the meeting chat had reached the list. No pass was recorded from it: the 2026-12-10 run above couldn't observe the decline, and AC #8 stays open. The phase now sends "Decline", and a desktop test holds every RSVP word the QML sends to respond's list (#767). Also, the declined rule as described above and in #369 (hidden unless shown again after its last activity, the RSVP read from the chat's own meetingInfo property) isn't Teams' condition: Teams 26334 hides a declined meeting's chat until its lastMeetingUnhideTime is later than its history-hidden time, and takes the RSVP from the CSA sync (userMeetingInfo), which the chat list's properties don't carry. #767 corrects OST's rule.

(SMS), 2026-12-23: a one-on-one chat with a phone number (a 4: member and no consumer member: Teams 26334's isTFWSmsChat, module 417750) reads "(SMS)" after its preview where another external chat reads "(External)" (sms_external_tag_with_brackets). Unit test a_one_on_one_with_a_phone_number_is_an_sms_chat. Not checked live: the test tenant has no one-on-one SMS chat (the phone-number chat it has is a group, which Teams doesn't tag). "(SMS)" stays English, like "(External)" in the chat list.
- (Here the test line's number is written as the reserved example 805-555-0100, digit for digit in each form; the real number stays out of the repository.)

- 2026-12-25 00:13–00:17 UTC, slot A+B on testpc2 (main be65f3dcb, OST Test 2, Teams 26334.1708): #8 INVALID (OST Test 1's test meeting wasn't scheduled: the schedule mode left no lines). The chat list's rows were captured in both (OST: clparity.txt and its pictures; Teams: its 28 rows with their icons), kept with the slot's outputs for the #1 #3 #4 #7 reading; no tick from this run.

- Read 00:30 UTC from slot A+B's captures (OST clparity.txt + clp-list.png, Teams' 28 rows + picture), for #7: Teams desktop lists 10 chats OST's list doesn't: OST TEST 908 new 1934 (no message), OST-TEST smri (User joined), seven 'Meeting with OST Test 2' meeting chats whose newest is User joined (12/22, 12/23) and OST cold-start check (User added). OST leaves out chats whose newest message is only a control message (its clparity 'left' list names some of them); fresh Teams hides such chats too, Teams desktop with its own store lists them. The rest is in the same order in both (OST Test 1, OST TEST 908, OST Test 3, OST TEST 062 E3E4 rec, OST TEST group call, OST, the two ci061 chats, OST calendar test). Filter pills: OST Unread, Chats, Unmuted (Meeting chats under the arrow), Teams Unread, Chats, Meeting chats. OST shows OST Test 1 bold with the unread dot, Teams' row for it has no Unread mark (read on another device in between, or a difference: not settled). The captured rows hold no draft-only chat, no Followed or External/SMS charm and no channel, so #1, #3 and #4 can't be read from them.

- What the captures for #1, #3 and #4 need (for the next testpc2 slot with room), same account in OST and Teams desktop side by side: #1 a chat whose only new thing is your own unsent draft (typed in Teams or OST, not sent), its row read in both, then its menu (Open in new window, Discard) and the row after the draft is emptied; #3 a chat you Follow and a chat with an External (other tenant) or SMS member, their rows' charms read in both; #4 the Teams and channels list with a private, a shared and an archived channel (the test team has none of the last two: one has to be made and removed after), their icons read in both.

- 2026-12-25 00:58 UTC, sab2 on testpc2: #8 INVALID again: OST Test 1 was held (a throttle hold in its log) around its send in the declined meeting's chat, so nothing could be read about it. The test meeting was cancelled at clean-up, and the read back found no test meeting left.
<!-- SECTION:NOTES:END -->
