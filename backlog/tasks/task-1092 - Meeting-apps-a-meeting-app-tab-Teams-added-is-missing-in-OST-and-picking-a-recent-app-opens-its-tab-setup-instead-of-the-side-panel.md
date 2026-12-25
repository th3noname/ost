---
id: TASK-1092
title: >-
  Meeting apps: a meeting app tab Teams added is missing in OST, and picking a
  recent app opens its tab setup instead of the side panel
status: In Progress
assignee:
  - '@claude-meetx'
created_date: '2026-12-24T10:45:00Z'
updated_date: '2026-12-25T04:23:00Z'
labels:
  - parity
  - desktop
  - meetings
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found live 2026-12-24 10:33-10:38 UTC (mta slot): Teams desktop 26334.1708.5530.6563 on testpc2 signed in as ost-test2, against OST (harness build eb8dd835, linuxlt) signed in as ost-test2 in the same Meet now ("OST-TEST mta start 102227"), Teams joined with "Add this device".

Teams: Get more apps, Add Polls; then the meeting Apps flyout lists Polls, and picking it opens Polls in the meeting side panel at once (no setup dialog), puts a Polls button on the call bar, and the meeting chat gets a Polls tab (in its tab overflow).

OST in the same meeting after that: the Apps pane lists Polls under recent apps, but its meeting apps stay empty after a reload (the chat's tabs from its thread properties come back as an empty list), so there is no Polls bar button. Picking Polls there opens the tab setup dialog (Polls' configuration page with Back, Save and "Post to the chat about this tab") instead of the side panel. Save was not pressed.

Evidence (local): ~/.cache/ost-agents/meetx/mta/o/teams-polls-pane.png, ost-polls.png, ost-polls-2.png, ost-meeting-tabs.txt, ost-apps-state.txt. The Polls tab was removed in Teams afterwards.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 OST lists a meeting app tab that Teams added during the meeting (read where Teams reads it) and shows its call bar button
- [ ] #2 Picking a recent meeting app with no tab yet opens it as Teams does: in the side panel, with the tab added as Teams adds it, and no setup dialog where Teams shows none
- [ ] #3 Tests for both, each with a red drill
- [ ] #4 Live check against Teams desktop in a test meeting
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Teams' calls when a tab is added and removed, captured 2026-12-24 13:21-13:23 UTC (k620 slot, Teams desktop 26334.1708.5530.6563 on testpc2 as ost-test2, request methods and paths only): Polls added to the meeting chat "Meeting with OST Test 3" (19:meeting_...) through Add a tab:
- POST {mt}/beta/chats/{thread}/apps/entitlements -> 201 (the app into the chat)
- POST {mt}/beta/chats/{thread}/tabs -> 201 (the tab)
- GET {mt}/beta/chats/{thread}/tabs (read back; also GET .../apps/chatentitlements and .../apps/definitionsv2)
- Remove (tab chevron, Remove, confirm "The Polls tab will be permanently removed."): DELETE {mt}/beta/chats/{thread}/tabs/{tabId}
So Teams keeps a meeting chat's added tabs in the middle tier's chat tabs (beta path in this tenant), not in the thread's tab:: properties OST reads.

Built 2026-12-24 on 66b6d9092 (branch task-1092-meeting-app-tabs, 38e3b1380, local): chat_tabs also reads the middle tier's chat tabs (GET {mt}/beta/chats/{thread}/tabs; v1.0 when extensibility.enableConfigurableTabsFromMT) when the thread's extensionDefinitionContainer has a tabs etag or the chat is a meeting's (enableAdminPrePinnedTabsInMeetings, default on); merged as Teams merges them (the thread's first, one per id; the middle tier's webpage-tab, tab-folder and pinned-message-tab left out, and those without an order of 0 or more); a failed read leaves the thread's tabs. Remove on such a tab is DELETE {mt}/beta/chats/{thread}/tabs/{id} (the meeting app's Uninstall on an event too); Rename isn't offered for them (how Teams renames them isn't known).
Evidence: tab_add tests on macmini "BASE OK: 59 ran, 0 failed"; clippy green (ghbuild); drill A (MT read off, directive filter off, etag ignored) RED for a_meeting_chats_tabs_include_the_ones_teams_added_in_the_middle_tier, a_middle_tier_that_fails_leaves_the_threads_tabs_and_a_plain_chat_doesnt_ask_it, a_meeting_chat_or_a_tabs_etag_reads_the_middle_tiers_tabs, the_middle_tiers_tabs_read_as_thread_properties_without_websites_folders_or_pins (4 of 59); drill B (MT first in the merge, Remove always through the thread, failed read an error) RED for a_chats_tabs_merge_the_threads_first_one_per_id_in_order, a_middle_tier_that_fails_leaves..., a_meeting_chats_tabs_include... (3 of 59). #1 stays open until the live check shows the call bar button; #2 needs the capture of Teams picking Polls under More, Apps (18:00 slot).

Live, 2026-12-24 18:00–18:39 UTC slot (meetx; Teams desktop 26334 on testpc2 as ost-test2; OST harness build of 4bb80f383 on main 66b6d9092, sha256 0882cf79d1bf…, on linuxlt as ost-test2, profile meetx2):
- #1 evidence: in the test meeting chat "Meeting with OST Test 3" (19:meeting_ZjE0YjRh…), Teams picked Polls under More > Apps (18:11:26). OST then listed the chat's tabs as [tab::6873a343… "OST-TEST site 1092b" Website (the thread's, added by OST), 0cecb493-5081-497d-81c4-75612ec859a1 "Polls" Extension, meeting_side_panel true] — the same two, same ids, as Teams' own strip (data-tid tab-item-tab::6873a343… and tab-item-0cecb493…). OST joined the meeting (muted, camera off, no audio) and its call bar showed the Polls button (callWindow.meetingAppTabs = ["Polls"]; screenshot ~/.cache/ost-agents/meetx/s1800/o/t1092-bar.png).
- Remove, live: OST removed Polls (channelTabChange remove, bare GUID: the middle tier's DELETE), ok; Teams re-read GET {mt}/beta/chats/{thread}/tabs at once (18:20:52) and its strip dropped Polls; OST's bar dropped the button. OST then removed both of its website tabs (tab::, thread properties), ok; Teams' strip back to Chat, Shared, Recap, Meeting Whiteboard.
- The ids (coordinator's question): Teams' GET {mt}/beta/chats/{thread}/tabs answer right after the removal held 0 tabs while the thread's website tab tab::6873a343… was still there: the middle tier doesn't return the thread's tabs, under a bare GUID or otherwise. (Only id, directive and appId were kept from the answer, in memory.)
- #2, what Teams does (capture, methods and paths only): picking Polls (recent, already in the chat) → POST {mt}/beta/chats/{thread}/tabs 201 (18:11:26.9) → GET {mt}/beta/chats/{thread}/tabs 200 → GET {mt}/beta/users/apps/activityv2 → the app's content page (forms.office.com/Pages/TeamsMeetingPollPage.aspx) in the meeting's side panel ("You will be sharing content from Polls"). No setup page, no dialog. ~/.cache/ost-agents/meetx/s1800/o/t1092-pick-netcap.txt
- Timing (OST's "chat tabs" log line, 18 reads, 18:02–18:21): the thread's 111–374 ms (median ~175); the middle tier's 219–950 ms (median ~350; 10 of 18 over 300 ms). Over the coordinator's ~300 ms line: the strip is to show the thread's tabs first and add the middle tier's when they come. ~/.cache/ost-agents/meetx/s1800/o/t1092-timing.txt
- Left in the tenant: Polls stays installed in that meeting chat ("added for everyone in the meeting"; its tab is gone). The leftovers line in the brief covers it.
<!-- SECTION:NOTES:END -->
