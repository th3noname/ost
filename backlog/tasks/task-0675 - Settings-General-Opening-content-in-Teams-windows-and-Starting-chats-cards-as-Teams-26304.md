---
id: TASK-0675
title: >-
  Settings > General: Opening content in Teams windows and Starting chats cards
  as Teams 26304
status: Done
assignee:
  - '@shell-agent'
created_date: '2026-12-11T23:56:00Z'
updated_date: '2026-12-22T19:22:00Z'
labels:
  - parity
  - desktop
  - settings
  - polish
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Audit 2026-12-11, Teams desktop 26304.1215 on testpc1 (ost-test1, window 984x780 CSS px, 100%) side by side with OST main cb00488d (OST_PROFILE=test1, same size) under WSLg; measurements from Teams' WebView2 over CDP (getBoundingClientRect, computed styles, matched CSS rules).
Teams 26304: two cards. 'Opening content in Teams windows' (Open incoming notifications and links in the main window or a new window. This will only apply to this account.) and 'Starting chats' (Create new chats in the main window or a new window. This will only apply to this account.), each with two 169 x 133 image radio tiles (Main window, New window) 14 apart.
OST: one card 'Opening content in OST windows' with two pictures and a Content / Main window / New window radio table (Notifications and links to chats, channels, and messages; New chats).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 General shows the two cards with Teams' texts and image radio tiles, each tile choosing that content's window as before
- [x] #2 Keyboard and screen-reader names match Teams
- [x] #3 Checked side by side with Teams desktop in Light, Dark and High contrast
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
From Teams 26334's bundle (settings-app, framework strings, module 598716), 2026-12-22:
1. Layout by ECS, as Teams' General page: Core.enableConsolidatedWindowModeSetting on: one card "Opening content in Teams windows" (pictures, then a Content / Main window / New window table) with rows Notifications and links to chats, channels, and messages (Core.enableWindowModeLayout), Pages (Core.enableFCMWindowModeSetting), New chats (Chat.enableNewChatPopOut, unless Messaging.enableComposeDisabledBasedOnPolicy and chat is off by policy). Off: a card each, with two image radio tiles (Main window, New window): "Opening content in Teams windows" (Open incoming notifications and links in the main window or a new window. This will only apply to this account.), "Open pages in Teams window" (Open in the main window or a new window. ...), "Starting chats" (Create new chats in the main window or a new window. ...). Prod defaults: enableWindowModeLayout false, enableNewChatPopOut true on desktop platforms, the FCM and consolidated flags unset.
2. Stores: content: Teams' client preference windowing.shouldOpenContentInNewWindow (OST: its local openContentIn); pages: messagingSettings.shouldOpenFCMInNewWindow; new chats: messagingSettings.alwaysPopOutNewChat.
3. OST: the cards by flags (backend.ecsSetting), Teams' strings pinned to their ids, the tiles (picture, label, a filled radio icon when chosen) with keyboard and screen-reader names as Teams' ImageRadioGroup; a harness forcing each flag set; QML tests.
4. Live (slot): which layout the test accounts get, and the cards side by side in Light, Dark and High contrast.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Live, 2026-12-22, testpc2 (ost-test2), Teams 26334.1703.5459.7547:
- 02:00 slot: Teams' General shows two separate cards, Opening content in Teams windows and Starting chats, Main window chosen, in Light, Dark and High contrast.
- Teams' own flags, read from its memory over CDP (05:47, the meeting extras agent's ECS capture): enableConsolidatedWindowModeSetting unset, enableWindowModeLayout true, enableFCMWindowModeSetting unset, enableNewChatPopOut true. These are the two-card layout.
- 05:22 slot, OST's own cards (build e9b87634, 15493592b):
  - Light, a first sign-in: "Starting chats" only, all five flags unset. ECS loaded after the General page read it, and the cards re-read only when a page opened.
  - Dark and High contrast, with ECS in: two cards (Opening content in OST windows, Starting chats). content true, consolidated/pages/chats unset (chats takes Teams' default, true). This matches Teams' layout and flags.
  - In every run the =own form started and printed WCC-DONE, also signed out (proof leg). There were 0 "is not a type"/"Cannot" lines.
  - Cleanup: OST signed out, 0 left behind, testpc2 ALL-MUTED.
- Fix 204331f50: SettingsBackend.ecsLoads counts ECS loads, and the cards' flags read it, so a load with the page open updates them. The harness gains a late-ecs case, and =own now waits for ECS too.
- Not yet checked: OST in High contrast. The slot passed --theme=hc, but OST's forced mode is "highContrast", so that run drew Light. Next run: --theme=highContrast.
- Light and Dark side by side match Teams: same two cards, texts, tiles and chosen Main window. OST also has a System card above them.
- Box run, offscreen, no account (MacBook, f774eedcf, 2026-12-22 12:06–12:21 UTC):
  - 686 tests passed.
  - --window-cards-test in light, dark and highContrast: all 6 cases plus late-ecs ok, WCC-DONE 0, 0 "is not a type"/"Cannot" lines.
  - --theme=hc is refused with exit 2.
  - Clippy -D warnings (test-harness and plain) on the same commit, on the Mac mini.
- Red drill (13:12–13:20 UTC): without `void settingsBackend.ecsLoads`, late-ecs FAILs (only "Starting chats").
- High contrast, OST's side offscreen (the separate case with --theme=highContrast), against Teams' live HC capture of 02:00: the same cards, outlines and contrast pictures. One difference: Teams' chosen radio is white (BrandForeground1), OST's was #1AEBFF. Fixed in SettingsParts.ImageRadio, so it applies on every image-tile page.
- Keys: Tab reaches the chosen tile, and any arrow chooses the other one (native radios wrap).
- OST asks ECS with an older client identity than Teams (the meeting extras agent is filing a task). Its answers agreed on these flags here.

- 2026-12-22 13:28 UTC: AC #1 now has a test. tst_window_card.qml clicks each tile (content, pages, new chats), checks the exact save, and checks that a fresh card reads the choice back. Drill: with the pages save removed, the pages case fails.
- AC #2, OST side offscreen: the same test checks names, RadioButton role, checked state, description, the group named by the card, Tab to the chosen tile, and every arrow on either tile. Drill: with Up removed on either tile, it fails. Teams' side is read in the testpc2 slot 2026-12-22 18:55–19:20 UTC; AC #2 stays open until then.
- Store logic is now in window_cards.mjs (STORES, windowPopout, windowSave), and the separate card is WindowCard.qml.

Built so far: General shows the window cards Teams' ECS flags call for (one card, or a card each for content, pages and new chats), re-read when ECS loads late; each tile saves where Teams keeps that choice (tst_window_card, the harness's window-cards cases). The tiles are one radio group per card with Teams' names, descriptions and arrow keys, checked offscreen in OST (tst_window_card). Missing: AC #2's comparison with Teams' own accessibility tree, read in the 2026-12-22 18:55 UTC slot on testpc2; a difference found there is fixed in a follow-up.

- AC #2, Teams' side (2026-12-22 18:55 UTC, testpc2, OST Test 2, Teams 26334, read-only over CDP; slot s0675c): Teams showed two cards (new-window-section, new-chat-section). Each card's tiles are native radios of one name (the arrows stay in the group) in a radiogroup with no name; the radios are "Main window" and "New window", no description, the chosen one checked, both focusable (the browser tabs to the chosen one). OST had named the group with the card's title and given each tile the subtitle as its description: both removed, so the names match (tst_window_card; a drill with the group name back fails it).
- The card's title and subtitle stay before the tiles as text, as on Teams' page (Qt Quick's Text is static text to a screen reader; tst_window_card checks they're there, shown and not ignored). Whether Teams marks the title as a heading wasn't read; OST's Settings card titles aren't headings.
- Codex on #876: Find in Settings indexed the consolidated card where Teams' defaults hide it, and not the separate cards. Each window card is now an index entry with its own flag, passed from the cards ECS picked (window_cards.mjs windowSearchFlags); tests: Rust window_cards_follow_their_flags, node (324 sets of ECS answers and chat policies), and the harness's cases opening each "new window" result on a card shown with its title.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Settings > General shows the window cards Teams 26334 shows for your ECS flags: one consolidated card, or a card each for the content, pages and new chats, re-read when ECS loads late. Each tile saves where Teams keeps that choice, the tiles are a radio group with Teams' names and keys, and Find in Settings finds just the cards shown.

Tests: tst_window_card (saves, read-back, names, keys), window_cards.test.mjs (flags, stores, 324 search flag sets), settings_search.rs, the --window-cards-test harness (every case, late ECS, search results opening a shown card) in Light, Dark and High contrast; compared side by side with Teams on testpc2.
<!-- SECTION:FINAL_SUMMARY:END -->
