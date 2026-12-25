---
id: TASK-0707
title: >-
  Chat unread state as Teams for every chat (OST has 15 of OST Test 2's unread
  chats as read)
status: In Progress
assignee: []
created_date: '2026-12-12T00:47:00Z'
updated_date: '2026-12-24T06:25:00Z'
labels:
  - parity
  - desktop
  - chat
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Measured on 2026-12-12 at 00:40 UTC on testpc2, OST Test 2 (TASK-0609 AC #5):
- Teams desktop 26304 shows 31 on the folded Chats section. After See more, 32 rows are bold.
- OST's --chat-badge-check (#420) loaded 205 chats and counted 17 unread.

OST has these as read; Teams has them unread:
- 7 "OST and OST Test 3" group chats;
- "+1 805-555-0100 and OST";
- OST TEST 513 recording consent, OST TEST 350 copy;
- OST TEST 348 ost, OST TEST 348 invite B, OST TEST 348 invite;
- "Event group: Quarterly all-hands", OST large chat test.

One known cause: chat_unread_states (src/api/messages.rs) reads only the chat service's first 100 conversations (pageSize=100). A chat past those stays read. The recent group chats need a cause of their own; check their lastMessage, consumptionhorizon and bookmark against Teams' rule.

It makes every count built on unread wrong: the bold rows, the dots, the folded Chats badge and the app bar's Chat badge.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every chat Teams desktop 26304 shows as unread is unread in OST, and every chat it shows as read is read in OST, compared chat by chat for OST Test 2 (harness plus Teams' list)
- [x] #2 The unread state covers all of your chats, not only the chat service's first 100 conversations
- [ ] #3 The folded Chats section's number badge and the app bar's Chat badge give the same counts as Teams desktop
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- 2026-12-12 03:20–03:35 UTC, testpc2, OST Test 2 (OST_DEBUG_UNREAD=1 dumps, Teams desktop 26304's worker code):
  - Cause 1, fixed: OST takes the list's unread state from load_server_unread → unread_chat_ids. That read only the chat service's first slice of conversations (pageSize=100, latest changed first). The CSA list's own is_unread can't stand in: its view has no consumption horizons. unread_chat_ids now follows `_metadata.backwardLink` through every slice (at most 20; a later slice failing keeps what came). A pushed change still reads only the first slice (check_unread). With all slices, OST TEST 348 ost, OST TEST 348 invite, OST TEST 348 invite B, OST large chat test, OST TEST 513 recording consent and "Quarterly all-hands" come out unread, as in Teams: 6 of the 15.
  - Cause 2, still open (AC #1, #3): the 7 "OST and OST Test 3" chats, "+1 805-555-0100 and OST" and OST TEST 350 copy have no lastMessage and no horizon in either the CSA mychats view or the chat service's msnp24Equivalent view, so OST has them read. Teams' badge rule (chat-badge-count-publisher isConvUnread) needs `!!lastMessage`, yet Teams counts them. So Teams' own conversation sync carries a lastMessage for them that these listings don't. Next: read their state the way Teams' sync does (CSA v3 teams/users/me, which chat_sync already reads for communities), then compare chat by chat again.
  - OST_DEBUG_UNREAD=1 logs each chat's inputs (UNREAD-DEBUG for the CSA list, UNREAD-SERVICE for the service) for that comparison.

- 2026-12-12 06:27–08:45 UTC, testpc2 (Teams 26334, OST Test 2), cause 2 found:
  - CSA v3 sync (OST_DEBUG_UNREAD dump): the 7 "OST and OST Test 3" chats, "+1 805-555-0100 and OST" (19:cf0fbb1a…) and OST TEST 350 copy are isEmptyConversation with isRead true and no lastMessage, as in the two other listings.
  - Teams' own store (its IndexedDB conversation-manager) holds a ThreadActivity/AddMember lastMessage for all nine (source 2) and no horizon, so Teams' rule makes them unread. The chat's own messages list (messages?pageSize=5) returns that AddMember (805: later Event/Call messages too; 350 copy: a DeleteMember after it).
  - Cold start: an empty group chat made by OST Test 3 while Teams was closed (19:79cf887206924c7bb604fbd52e82a7e7@thread.v2, 07:35:58) was bold in Teams right after it started. Teams' start-up asks CSA v3 teams/users/me/updates with its kept sync token and no per-chat messages; the full sync OST does leaves the AddMember out.
- Fix (this PR): src/api/quiet_chats.rs keeps the newest message of chats listed without one (on disk with the profile, per account). It learns them from pushed ThreadActivity/Event/Call messages, from CSA syncs that name one for an empty chat, and otherwise by reading messages?pageSize=1 once per chat after the list is shown, through the chat-service gate, at most 25 per load, never for meeting chats. chat_unread_pages fills those rows before Teams' rule, and a warm start reads none.
- Fixture for the live check: 19:79cf887206924c7bb604fbd52e82a7e7@thread.v2 (OST Test 3 + OST Test 2, no topic, only its AddMember). On 2026-12-12 at 08:28 its record was dropped from Teams' local store on testpc2 for the start-up capture, so Teams no longer lists it. To restore it, OST Test 3 sends one message there and OST Test 2 opens it, so it's read. Once the fix is verified, hide it from test2's list.

- 2026-12-13: the chat sync is kept from one start to the next, as Teams keeps it (src/api/chat_sync.rs, chat-sync.json with the profile, per account): the token, the chats' kinds, meeting rosters, the chats asked about and the communities. A new start knows the kept chats without asking and its first sync (the communities' at start) is a delta (CSA v3 teams/users/me/updates) from the kept token, as a restarted Teams 26334 asks only that. A chat made while OST was closed comes in that delta, and an empty chat's last message from it goes to quiet_chats, so the per-chat reads stay a fallback. A token the service refuses (a 4xx other than 401/403/429) is dropped, so the next sync is clean. The kept file goes on sign-out. Test: chat_sync_net_tests a_new_start_goes_on_from_the_kept_token.

- Codex on #486: the chat list notes meeting roster versions before it asks for kinds, so note_meeting_rosters now reads the kept syncs in first. A roster that changed while OST was closed then makes the first sync after the start (a delta) due, and a noted version is kept at once. Test: a_roster_changed_while_closed_is_synced_at_the_next_start.

- 2026-12-13 16:56–17:20 UTC, live (OST int3 against Teams 26334, OST Test 2, Chats filter): both unread for the 805 chat, OST TEST 348 ost, 348 invite, 348 invite B, OST large chat test and the perf chats. But the per-chat messages reads lit up chats Teams never learned and keeps hidden (enableHidingUnknownEmptyChats). Those were OST empty chat test (a TopicUpdate) and a 1:1 @unq.gbl.spaces chat (your own Event/Call). OST TEST 350 copy read as read, from your own later DeleteMember, which Teams never stored.
- So, as agreed with the coordinator, the fallback reads are gone. OST learns an empty chat's last message only as Teams does: from pushes, and from the CSA delta after the kept token (newest_of serves Mark as read from what is kept). The chats Teams learned before OST kept any state stay read in OST until something new happens in them: the 7 "OST and OST Test 3" chats, the 805 chat and 350 copy. A fresh Teams install shows them that way too.
- Start-up, debug build with --perf-test (the times are mostly the binary's load):
  - chatlist: before 40.9 and 32.9 s, after 41.5 and 29.5 s;
  - chat-service requests per start: before 36 and 33, after 32 and 37;
  - a warm start used the kept sync state and made no clean sync.

- The start-up unread read runs the chat sync first (engage_communities, the same sync the Communities section asks for), so an empty chat made while OST was closed has its AddMember from the kept-token delta before unread is counted, as Teams syncs before it counts.

- Codex on #486: a sync or list read begun before a sign-out could write quiet-chats.json or chat-sync.json back after the sign-out cleared them. Both files are now written only while the sign-in session the request began in still holds (crate::auth::save_in_session, as the kept chat names are). Test: quiet_chats nothing_is_kept_for_a_sign_in_that_ended.

- Codex on #486: a sync's and a push's snapshots of quiet-chats.json could be written in the other order and lose the newer one. Every snapshot now takes a place in order under its lock (private_fs::next_snapshot), and private_fs::write_private_in_order skips one older than the file's last write. Test: private_fs an_older_snapshot_never_overwrites_a_newer_one.

- 2026-12-15 to 12-17, the cold case (a chat made for you while OST was closed), as Teams' start-up does it: after a restart Trouter reports message_loss, OST reads the CSA delta from the kept token (chat_sync::new_chats_after_loss), then each new empty chat's first page, handed to the push handling as the NewMessage pushes Trouter would have brought (resync_lost_chats). The chat's AddMember is kept and the chat reads unread. The Trouter endpoint id is kept across starts. The new empty chats any delta finds stay pending, on disk, until their page is read; this includes the start-up's own delta, which can come before the loss report. A 403 or 404 drops one. Read-back pushes are marked (ostRecovered): they notify nothing, and the chat's read horizon decides whether it is unread (Codex on #486). Rebased onto #694 (issue #671): the start-up unread read waits for the chat-service gate, and a resync burst reads the chat list once (test a_message_loss_resync_burst_reads_the_chat_list_once). The chat-cold integration flow (TASK-0657 P2b-2, after this PR) checks the cold case end to end against the mock services.

Built so far (#486): AC #2, every slice of the conversations list. Also built: the newest message of empty chats kept (quiet_chats: pushes, CSA syncs, the kept-token delta); the chat sync kept across starts; and the cold case (message_loss, the delta, the new chat's first page as its pushes). Open: AC #1 and AC #3, the live chat-by-chat and badge comparison against Teams desktop for OST Test 2 on testpc2. Known gap: chats Teams learned before OST kept any state (the 7 'OST and OST Test 3' chats, the 805 chat, OST TEST 350 copy) stay read in OST until something new happens in them.

- 2026-12-18 22:00-22:14 UTC, live run (coverage agent, unattended; OST main d715e6966 with #486; Teams desktop 26304 on testpc2; Teams web in a fresh Chrome profile on linuxlt; all as OST Test 2; OST on a fresh profile of its own). Compared by chat id against OST's start-up service read (OST_DEBUG_UNREAD=1):
  - Fresh Teams web (empty local store): 27 bold rows, exactly the 27 chats OST has unread among those Teams lists; nothing differs either way.
  - Teams desktop: 37 bold. The same 27, plus 10 bold only there: 6 of the 'OST and OST Test 3' chats, the 805 chat, OST TEST 350 copy, OST group test and OST meet now check 3. Fresh Teams shows OST group test read and lists none of the other 9: all 10 come from Teams desktop's own local history, which no service listing gives. OST matches Teams' cold behaviour; each comes right the first time anything new happens in it. AC #1 is met against fresh Teams (the coordinator's call, 2026-12-18).
  - Badges (AC #3, still open): the folded Chats section shows 37 in Teams desktop, 27 in fresh Teams web, 29 in OST. OST's extra 2 are chats OST lists and counts that neither Teams lists (among OST declined meeting check, Meeting with OST Test 3, Design sync, OST TEST 324 meet); the next step logs the counted chats' ids with --chat-badge-check to find them. Teams' app bar Chat button shows no number while Chat is open, so that badge wasn't read this way.
  - Cold case, live: OST Test 3 made the group chat 'OST cold-start check (test accounts) 2026-12-18' (19:6cd98ba46d8c452d997c7f2954caf308@thread.v2; left in place) while OST Test 2's OST was closed. At the next start OST read the delta after Trouter's message loss (new=1), read the chat's page ('a chat made while away: read as its pushes messages=2') and showed it unread, as Teams desktop did. After Teams opened it, OST's next start showed it read (its read horizon).
  - Fresh Teams lists none of those 9 empty chats Teams desktop knows from its history (Teams' enableHidingUnknownEmptyChats); hiding them in OST as well is a task of its own (hide unknown empty chats as fresh Teams does).

Built so far (live run, 2026-12-18): AC #1 and #2 met. Open: AC #3, OST's Chats badge 29 against fresh Teams' 27 (2 extra listed chats).

- Correction (2026-12-18, after reading Teams 26334.1703's own bundles): fresh Teams leaves out those 9 empty chats by its chat list's general check, which lists a chat only if its last message isn't empty ('Item does not have a last message defined or is empty', with exceptions still to confirm), not by enableHidingUnknownEmptyChats, which covers only consumer one-on-ones (ids ending '@oneToOne.skype'). The follow-up task is not listing chats with no last message, as that rule does.
- (Here the test line's number is written as the reserved example 805-555-0100, digit for digit in each form; the real number stays out of the repository.)
<!-- SECTION:NOTES:END -->
