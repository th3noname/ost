---
id: TASK-0890
title: Don't list chats with no last message, as Teams' chat list rule does
status: In Progress
assignee:
  - '@claude-coverage'
created_date: '2026-12-18T22:17:00Z'
updated_date: '2026-12-25T04:23:00Z'
labels:
  - parity
  - desktop
  - chat
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Measured in TASK-0707's live run (2026-12-18 22:00-22:14 UTC, OST Test 2; OST main d715e6966, Teams desktop 26304 on testpc2, Teams web in a fresh Chrome profile on linuxlt). Fresh Teams (empty local store) does not list 9 empty group chats that Teams desktop lists bold from its own history (6 of the 'OST and OST Test 3' chats, the 805 chat, OST TEST 350 copy, OST meet now check 3); OST lists them, as read.

Teams' rule, read in Teams 26334.1703.5459.7547's own bundles on testpc2 (desktop-assets/hashed-assets, precompiled-web-worker-inner~0 and precompiled-shared-worker; 2026-12-18): its chat list's support check lists a chat only if y(e,t) = !isEmpty(e.lastMessage) || Sd(e.id) || I_(e) || t, else 'Item does not have a last message defined or is empty'. The chat service lists those 9 with lastMessage {} (isemptyconversation 'True'), so fresh Teams leaves them out; Teams desktop keeps their AddMember from the push it got as each was made, so it lists them. (enableHidingUnknownEmptyChats, 'Item is a CSV1 empty chat to hide', applies only to consumer one-on-ones, ids ending '@oneToOne.skype', so it is not the rule here.)

OST lists 'chats nothing has been said in' (api::chat's unlisted leaves out only empty one-on-ones). With Teams' rule, a chat whose last message is still empty after quiet_chats fills in what OST learned (by push, or the CSA delta after the kept token) is not listed, until a message comes. TASK-0707's AC #3 (the Chats badge, OST 29 against fresh Teams' 27) may come from the same listing difference: the counted chats' ids from --chat-badge-check name the two.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 --chat-badge-check logs the id and section of every chat a section's badge counts, so a count can be compared with Teams chat by chat
- [x] #2 Teams' exceptions to the rule (Sd(e.id), I_(e) and the flag t in the same check) are confirmed by one more read-only pass over the bundle chunk that defines them, and recorded here
- [x] #3 OST doesn't list a chat whose last message is empty after the quiet-chat fill, except Teams' exceptions, with tests: an empty chat with nothing kept isn't listed; an empty chat with a kept message (pushed or from the delta) is listed; each exception is listed; a chat is listed again once a message comes
- [ ] #4 Re-measured against fresh Teams web and Teams desktop for OST Test 2: the same chats listed, and TASK-0707 AC #3's Chats badge the same as fresh Teams'
- [ ] #5 Meeting chats Teams leaves out aren't listed in OST either: a declined meeting's chat by Teams' RSVP rule (its v1/v2 modes: Declined and not unhidden since its history was hidden), from the chat's own or the CSA sync's RSVP, with tests: declined and never unhidden, someone posting after the decline, unhidden, accepted/tentative/none
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- 2026-12-18/19, Teams 26334.1703's own bundles (read-only, testpc2; notes in ~/.local/share/ost-remaining/teams26334-chatlist-findings.txt on the laptop):
  - The list check's exceptions to 'no last message, not listed' (AC #2): Sd(id) is your notes chat's id or an id with 'preview-'; I_(e) is a chat deleted with Delete chat, which then goes to the 'marked as dead' check; t is false from the chat list's inclusion filter. So for work chats: an empty last message is never listed, except your notes chat and 'preview-' chats.
  - The source rule (the chat list, its badge and isConvUnread leave out chats Teams learns only from its group-chats or non-recent-chats start-up reads) was tested live and dropped: for OST Test 2, CSA's clean sync names all 29 chats OST counts, the two meeting chats Teams leaves out included (2026-12-19 02:25 UTC run).
  - Declined meetings: in Teams' v1/v2 RSVP modes a meeting chat whose RSVP is Declined is hidden until its lastMeetingUnhideTime is later than its history-hidden time; someone else's message doesn't bring it back. Teams takes the RSVP from the CSA sync (userMeetingInfo). OST's rule compared the last message's time and read the RSVP only from the chat list's properties, which don't carry it.
- Built: --chat-badge-check's counted ids; rule 1 as the row's own flag (noLastMessage), cleared as you open or make the chat or a message comes; chats you opened or made this sign-in listed; the declined rule corrected and fed from the sync; the chat-empty coverage flow. A follow-up task unhides a declined meeting's chat when you send, unmute or join, as Teams does.

Built so far (PR to follow): AC #1 and #2 done; AC #3 and #5 built with their unit tests and the chat-empty flow, to be ticked once the PR's checks pass; AC #4 (the re-measure against fresh Teams and Teams desktop) after it.

- Correction (2026-12-19): AC #5's premise, that the two meeting chats Teams leaves out of OST Test 2's list are declined, is wrong. In OST Test 2's CSA clean sync (the RSVP check of 07:35 UTC), "OST declined meeting check" (19:meeting_NzM5...) has rsvpStatus "None" and "Meeting with OST Test 3" (19:meeting_NTRi...) has no userMeetingInfo; only two other chats are Declined. With this task's rules OST still counted 29 against fresh Teams web's 27 at the same moment. The declined rule stays as Teams' code has it. Why Teams leaves those two out is filed as a task of its own, and AC #4 stays open.

- Live RSVP check, 2026-12-19 12:20 UTC (testpc2, throwaway profiles for OST Test 2 and 3, Teams web on winpc), binary 80e0354b1:
  - Membership blocks it: the test meeting's chat (made by OST Test 3 at 10:47 with a post) wasn't in OST Test 2's CSA clean sync, chat service list or OST's list at 12:23, nor in Teams web. Run 1's chat of 07:37 was still absent too. An invitee who hasn't joined or posted doesn't get a meeting chat made through Outlook within hours. So whether CSA's delta carries an RSVP-only change is still open; the next check needs a chat OST Test 2 is already a member of (open it from the calendar, post in it or join first, membership confirmed in its sync), accepting first and declining after.
  - The start-up delta works: each of the four restarts read 'chat sync read (meeting chat kinds) delta=true'.
  - OST's decline went out (respond ok=true). The harness step then timed out, since a declined meeting leaves the calendar (Outlook moves it to Deleted Items); fixed so the step waits only for the answer once it's sent.
  - Badge: OST 29, Teams web's folded Chats 27, at 12:24, 12:31 and 12:33. Teams' 27 bold chats are all among OST's 29; the two extras aren't in Teams web's rows at all, so Teams leaves them out of the list rather than muting them. Their cause is a task of its own.

Built so far (#767, 2026-12-19): rule 1 (a chat with no last message isn't listed, Teams' exceptions kept, a chat you opened or made this sign-in listed), with its unit tests and the chat-empty flow in the Coverage job: AC #3. Rule 3 (Teams' declined-meeting condition, the RSVP and unhide time from the CSA sync, synced at each start and every 30 minutes as Teams does, an old kept file synced clean once), with its unit and net tests: AC #5's declined part; AC #5 stays open for the meeting chats Teams leaves out that aren't declined. Open: AC #4 (the badge, 29 against 27) and the live check that CSA's delta carries an RSVP-only change (membership blocked it on 2026-12-19).

- Teams desktop beside it, 2026-12-25 00:17 UTC (slot A+B, testpc2, Teams 26334.1708 with its own store, OST Test 2): it lists the chats whose newest message is only a control message, which OST (main be65f3dcb) leaves out as fresh Teams does: OST TEST 908 new 1934 (no message), OST-TEST smri (User joined), seven 'Meeting with OST Test 2' meeting chats (User joined, 12/22 and 12/23) and OST cold-start check (User added). Kept as decided (as a fresh Teams); no code change.
<!-- SECTION:NOTES:END -->
