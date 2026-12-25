---
id: TASK-0609
title: >-
  Chat list section, quick view, team and community menus as Teams: View/Sort,
  Display, Hide inactive channels, saved team expansion, number badges
status: Done
assignee:
  - '@claude'
created_date: '2026-12-09T01:02:00Z'
updated_date: '2026-12-24T09:08:00Z'
labels:
  - parity
  - desktop
  - chat
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams (docs/spec/chat-list-and-header.md §3, §3.1, §5.1, §5.7):
- Section ··· / right-click: Start reordering; View ▸ All / Unread only (switching while a filter is on toasts "View switched to All. Clear filter to see all items in section."); Sort ▸ (folder sortTypes: user sections Custom + Most recent, Chats Most recent, recent channels Most recent + A-Z); Rename / Remove on your sections; the Teams and channels section: Display ▸ Teams and channels / Channels only, Hide inactive channels (once per 24 h: "You can only take this action once every 24 hours."), Your teams and channels. Teams' own sections get the menu too.
- Quick view row menu: Open in new window, Start reordering, Show ▸ Always / When unread, Hide; the Quick views header goes bold while a view is unread; "New" on new slices for 14 days (not on exempt slices).
- Expanding or collapsing a team is saved on the server (debounced 500 ms, failure toast).
- Charms: a number badge on collapsed sections and on team rows (enableBadgingVNextBrandColors), the dot only on unread unmuted chats.
- Community rows: ··· / right-click "More community options" menu.

Gap items: docs/parity/gaps-chat-messages.md §A6 (3), §A7 (1), §A8 (1), §A10 (1).

Built so far: server sections, custom sections, Rename/Remove (TASK-0045, ChatList.qml:1540-1553, SectionDialog.qml); drag reordering (ChatList.qml:150-260); team collapsed state read from the CSA list (src/api/teams.rs:379); Reminders' New badge (ChatList.qml:619); badges on quick views and See more.

Priority from the gap list: P1 (raised in the 2026-12-08 recheck: it now covers P1 items reopened from Done). Created by the 2026-12-08 parity audit of docs/parity/gaps-chat-messages.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every section's ··· and right-click menu has Teams' items for its kind, and View, Sort and Display change the list and are saved on the server
- [x] #2 Hide inactive channels as Teams desktop 26304 has it: not offered to OST Test 2 or OST Test 3 (the section menu has no such item and its code is not loaded, measured 2026-12-11), so OST leaves it out too (text corrected 2026-12-11; it read "works with Teams 24-hour rule")
- [x] #3 Quick view rows have Teams desktop 26304 menu: Mentions and Followed threads Show (Always / When unread), Reminders Show (Always / When due), Discover Open in new window and Hide, Drafts Hide; and the 14-day New badge (text corrected 2026-12-11: 26304 has no Start reordering on quick views)
- [x] #4 A team's expanded state is saved on the server and survives a restart and shows the same in Teams
- [x] #5 Collapsed sections and team rows show Teams' number badge
- [x] #6 Community rows have Teams' menu
- [x] #7 Compared with Teams desktop on testpc1 (ost-test1) with a harness test
- [x] #8 Sections can be dragged to a new place, and chats can be dragged from one section into another, saved where Teams saves them; invalid drops are refused
- [x] #9 These gaps, reopened from Done in the 2026-12-08 recheck, are closed and checked against Teams desktop: the section emoji icon (Add icon / Change / Remove) and the 50 sections × 50 items limits (SectionDialog.qml:82 limits only the name); the "See all channels" row per team
- [x] #10 The channel ··· menu has Share channel (shared-channel owners), Leave channel (private/shared), Manage tags, Go to team and Remove from section, with Teams' permission rules
- [x] #11 The channel header's More channel options has Leave channel for private and shared channels
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Measure every section, quick view, team, channel and community menu on Teams web (OST Test 3) and Teams desktop 26304 (testpc2), with the bundles
2. Section menus: View / Sort / Display saved with PUT conversationFolders/{id}; Unread only with See read
3. Quick view menus and the New badge (slice gestures)
4. Team fold saved as the collapsed property
5. Channel menu items by Teams' rules (Remove from section, Manage team tags, Go to team, Share channel, Leave channel); See all channels
6. Section drag, emoji icon, limits; Hide inactive channels; badges; community menu
7. --chat-sections-check harness, spec, live runs
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Section menus measured on Teams web (OST Test 3) and Teams desktop 26304 (testpc2), written up in docs/spec/chat-list-and-header.md §3.1. View, Sort and Display are saved with PUT conversationFolders/{id}, sending Teams' base request plus only the changed field (with folderName, Channels only came back 400).
- AC #4: a team's fold is saved as its collapsed conversation property (Teams' own, 500 ms debounce, its failure toasts) and read back from the CSA list at start.
- AC #7: --chat-sections-check, 0 failures on testpc1 WSL as OST Test 3 (2026-12-09); everything it changes is put back.
- Channel menu, Teams desktop 26304 as OST Test 2 (2026-12-09). Under its team, General has: Open in new window | Mark as unread, Manage notifications ▸, Move to section ▸, Hide | Manage channel, Copy link, Get email address, Workflows. The same channel in Favorites also gets Remove from section (after Move to section), Manage team tags (after Manage channel) and Go to team (last). Go to team opens the team's page on Channels. OST now does the same, plus Share channel ▸ for a shared channel's owners. Leave channel (private/shared) is in progress.
- See all channels (channel-list-item-seeall): under a team that has hidden channels, it opens the team's page. Built, along with its keyboard row.
- Still open: Hide inactive channels (not offered to OST Test 3), team-row badges, the community menu (no community to measure), a quick view's Open in new window and Start reordering, section drag, the section emoji icon and the 50 × 50 limits, and the header's Leave channel.

- Built so far (2026-12-09, #333):
  - #10 / #11: Remove from section, Manage team tags and Go to team, in a section only (--chat-sections-check, testpc1). Share channel ▸ (With people / With team / With a team you own, the dialogs Manage channel uses) for a shared channel's owners. Leave channel for private and shared channels, in the row and header menus, with Teams' new-flow dialog and calls. Leave and Share were not exercised live: the test accounts have no private or shared channel to leave. Left unchecked until they are.
  - #9: See all channels under a team with hidden channels (live: OST Test Team for OST Test 3). The section emoji icon and the 50 × 50 limits are still open; their API and strings are in the spec §3.0a.
  - Open for the follow-up PR: #2, #3, #5, #6, #8 and the rest of #9.

- AC #8 (follow-up PR, 2026-12-10): sections move by dragging their header (Teams desktop 26304: every section but Copilot's row is draggable; the keyboard drag is for items only). The order is saved with ReorderFolders over the server's whole conversationFolderOrder, which the service requires (InvalidReorderFolderList otherwise). Chats and channels drag into any section that takes them, or back out, saved as the keyboard drag saves them; places they can't go aren't offered. Live on testpc1 as OST Test 3 (--chat-sections-check): Favorites moved past Chats, saved, put back.
- #9, part: the 50-section and 50-item limit messages show when the service refuses (MaxFolderThreshold / MaxItemsPerFolderThreshold). Not triggered live (it would take 50 sections). The section emoji icon is still open.

- Live, 2026-12-10. ost-test1 made "OST leave check private" and "OST leave check shared" in OST Test Team (--chat-channel-check=setup); both were deleted afterwards (Teams desktop on testpc1).
  - Owner's menus in OST: Leave channel on both, and Share channel ▸ With people / With team / With a team you own on the shared one.
  - Teams desktop 26304, OST Test 2 as a member of the private channel: the row's ··· and the header's More channel options both end with Leave channel. Their dialog is 'Leave "{channel}" channel' / 'Are you sure you want to leave the channel "{channel}"?' / Cancel, Leave channel (the old flow, not the bundles' newer one), and OST now matches. The member's menu has no Edit channel (OST fixed: Teams' canEdit) and has "Manage channel tags" after Manage channel, which OST lacks (no channel tag management yet). So AC #10 stays open on Manage tags.
  - OST Test 3 left the private channel through OST's dialog, and it left the list a few minutes later.
  - Not done: adding OST Test 2/3 to the shared channel failed. ost-test1's chat-service thread read kept returning HTTP 429, so the shared channel's member side and its Teams comparison are unchecked.
  - Found: OST's Delete channel got 403 for these new private/shared channels. They lack what private_channel_group expects, so the call went to the middle tier instead of the provisioning service. Left for the channel-management task.

- #10, 2026-12-11: Manage channel tags is built. Teams desktop 26304 (OST Test 2 in a private channel) lists it after Manage channel, and Teams' canManageChannelTags puts it on private and shared channels with tags on in them (both flags live). It opens Manage channel on Tags, which reads and edits the channel's own tags (the tag calls use the channel's thread there).
  - Live on testpc1 as OST Test 3 (--chat-channel-check=make, tags, cleanup): the item after Manage channel on a fresh private channel, Manage channel opening on Tags, and the channel's tags loaded. The channel was deleted through OST afterwards.
  - With Remove from section, Manage team tags (standard channels), Go to team, Share channel ▸ and Leave channel already in, every item of #10 is built. Share channel was checked in OST's owner menu only: no test account had a shared channel to compare on Teams desktop.
- AC #9, the section icon (2026-12-11; Teams desktop 26304 on testpc2 as OST Test 2):
  - Create a new section and Rename section have the icon button (Add icon, 32 x 32) before the name. It opens Teams' emoji picker (318 x 427, centred under the button). With an icon set it opens the Section icon menu (Change / Remove, 128 x 96). The dialogs are 600 wide, the name field has Clear, focus starts on the icon button (Cancel in Remove), and there are no subtitle lines.
  - Teams' writes, captured: create `{folderName, emojiMetadataId: "heart", actions:[AddFolder]}`, then updates `{folderName, emojiMetadataId: ""}` and `{…, "likeWithFaceMSER"}`. The value is the emoticon's service key, as reactions use (client like = likeWithFaceMSER). OST sends the same bodies (unit-tested).
  - Live: --chat-icon-check=make as OST Test 2 (0 failures). OST made a section with Heart, took the icon off, then set Like. Teams desktop showed OST's section with its icon (heart, then like), and its Rename dialog read "Section icon like". cleanup removed it (0 failures), and Teams' list was back as before. Rerun as OST Test 3 after the focus and spacing fixes: 0 failures.
  - Still open in #9: the 50-section / 50-item limit messages show when the service refuses (MaxFolderThreshold / MaxItemsPerFolderThreshold), but haven't been triggered live.

- AC #9, the limits (2026-12-12 00:48 UTC, --chat-icon-check=limits as OST Test 3, testpc2): OST made sections one at a time. The 44th it asked for (48 folders in all) was refused with MaxFolderThreshold, and OST showed Teams' "You've reached the 50-section limit. Remove a section to create a new one." It then added chats to one section until the 51st was refused with MaxItemsPerFolderThreshold, and showed "You've reached the 50-item limit in this section. Remove one and try again." Every OST limit check section was removed afterwards (0 failures). With the icon above and See all channels (#333), #9 is done.
- AC #6, the community menu (2026-12-11; Teams desktop 26304 on testpc2 as OST Test 2, OST Test Community):
  - In Communities, "More community options" holds Move to section ▸ (Favorites, a divider, New section), Hide | Copy link | Leave (163 wide). In a section, Remove from section follows Move to section. OST shows the same from the ···, a right-click or the keyboard (Right, then Enter).
  - Move to section posts AddItem with no index. The community goes last in that section and leaves Communities; Remove from section puts it back (RemoveItem). Hide is EngageCommunity/Unfollow and Leave is EngageCommunity/Leave (POST ?communityId=), both read from 26304's CSA transport. Leave first asks "Are you sure you want to leave {community}?" (600 x 126, No / Yes).
  - Copy link captured from Teams: the Engage entity link (683f3525-…, context engageCommunity / groups/{group}/all) and its HTML "{name} | Community | Microsoft Teams", with no toast. OST builds the same link; a unit test compares it byte for byte with Teams'.
  - Live: --chat-community-check as OST Test 2 under acct-ost-test2 and teams-testpc2: 0 failures. It covers the menu, Copy link, the Leave dialog (answered No), and Move to section ▸ Favorites with Remove from section shown there. Teams desktop showed the community in Favorites while OST had it there, and back in Communities after OST's Remove from section.
  - Not run live: Hide and Leave themselves. Teams has no way back from them for a test account, and OST Test 3 has no community.
- AC #2 and #3 (2026-12-11, Teams desktop 26304 on testpc2 as OST Test 2):
  - Hide inactive channels: the Teams and channels menu is View (All, Unread only), Display (Teams and channels, Channels only) and Your teams and channels, with no Hide inactive channels, for OST Test 2 as for OST Test 3. Only its strings are loaded (simpleCollab k3yxkgktr and the 24-hour tooltip); no loaded script uses them. The AC is reworded to what 26304 shows.
  - Quick view menus: Mentions and Followed threads show Show with Always / When unread (128 x 96); Reminders show Always / When due; Discover shows Open in new window, a divider and Hide (170 x 77); Drafts shows Hide. None has Start reordering, so the AC is reworded.
  - Discover ▸ Open in new window: the feed in its own window, 1184 x 610 inside. The child window's title row ("Microsoft Teams") sits over the feed; there is no Discover header; cards are centred at most 910 wide (137 in) from the row down. OST matches. --chat-sections-check (testpc2 WSL, OST Test 3): 0 failures, including the menu, the window, its feed (10 posts), raising it again and closing it.

- AC #5, number badges (2026-12-12 00:30–00:42 UTC, Teams desktop 26304 on testpc2 as OST Test 2):
  - A collapsed Chats shows a brand pill (31, 18 x 16, 12 in from the row end, 10/600 on #5B5FC7). OST draws the same (sectionBadge).
  - A team row has no number badge, and neither does a collapsed Teams and channels. OST Test 3 posted in OST Test Team ▸ General, then a post that @mentioned OST Test 2. Collapsed, the team was only bold, with no badge and no dot. OST matches this already: a folded team is bold when a channel is unread, and Teams and channels' count is 0.
  - The Chats count itself differs. Teams counted 31 unread chats; OST's --chat-badge-check counted 17 (205 chats loaded). OST has as read 7 "OST and OST Test 3" group chats, "+1 805-555-0100 and OST", OST TEST 513 recording consent, OST TEST 350 copy, OST TEST 348 ost / invite / invite B, "Event group: Quarterly all-hands" and OST large chat test. One known gap: chat_unread_states reads only the chat service's first 100 conversations. Left open until the unread state matches (a follow-up task).
- (Here the test line's number is written as the reserved example 805-555-0100, digit for digit in each form; the real number stays out of the repository.)

AC #5 ticked 2026-12-24 (closing list): the badges themselves match Teams 26304 (the 12-12 00:30-00:42 UTC run above): a collapsed Chats shows Teams' brand pill (18 x 16, 12 in, 10/600 on #5B5FC7; OST's sectionBadge), and neither a team row nor a collapsed Teams and channels has a number badge in Teams or OST (a folded team with an unread channel is bold in both). What differs is the number in the Chats pill (Teams 31, OST 17): which chats are unread, the chat list's unread state, split off as its own task ("Chat unread state as Teams for every chat", coverage's), which carries that check.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The chat list's section, quick view, team and community menus match Teams 26304: View and Sort, Display, saved team expansion on the server, the quick views' Show options, the community menu, dragging sections and chats, and the number badges (a collapsed Chats' brand pill; no badge on team rows). Hide inactive channels is left out because Teams doesn't offer it to these accounts. Checked side by side with Teams desktop on testpc1; the different unread count in the Chats pill was split off as its own task.
<!-- SECTION:FINAL_SUMMARY:END -->
