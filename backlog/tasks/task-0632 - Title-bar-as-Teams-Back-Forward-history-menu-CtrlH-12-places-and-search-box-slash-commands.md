---
id: TASK-0632
title: >-
  Title bar as Teams: Back/Forward history menu (Ctrl+H, 12 places) and
  search-box slash commands
status: In Progress
assignee:
  - '@shell-agent'
created_date: '2026-12-09T01:05:00Z'
updated_date: '2026-12-25T01:03:00Z'
labels:
  - parity
  - desktop
  - shell
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams desktop: hovering Back or Forward opens a list of up to 12 recently visited places (chats, channels, files, tabs, apps); Ctrl+H opens it from the keyboard (docs/parity/shell-settings.md §1 "History menu", §9). History records files, tabs and apps, not only views and chats. Typing "/" in the search box lists commands: /available, /busy, /dnd, /brb, /away, /offline, /goto, /unread, /mentions (SS §1 "Slash commands"); /settings opens Settings ▸ General with Find focused (docs/spec/settings.md "Links into Settings"). Confirm the current command list on Teams desktop (winpc) first.
Gap items: docs/parity/gaps-shell-calendar-files.md §1 (2 items), §2 (1 item).
Built so far: Back/Forward with Alt+Left / Alt+Right over a 50-entry stack of {view, chatId} (desktop/qml/Main.qml:786-812, TitleBar.qml:18-20); Ctrl+G go-to mode with Teams' /goto chip (TASK-0371, TitleBar.qml:209).

Priority from the gap list: P1 (raised in the 2026-12-08 recheck: it now covers P1 items reopened from Done). Created by the 2026-12-08 parity audit of docs/parity/gaps-shell-calendar-files.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Hovering Back or Forward, and Ctrl+H, open Teams' history list with up to 10 places (Teams 26304's maxWindowHistoryLength), each opening that place, measured against Teams desktop
- [x] #2 History records chats, channels, channel and chat tabs, files and apps the way Teams does, and Back/Forward step through them
- [ ] #3 Typing / in the search box lists Teams' commands (Teams 26304: available, away, brb, busy, call, chat, dnd, goto, offline and More apps), and each does what it does in Teams (status changes reach the presence service, /goto enters go-to mode, /chat sends a quick message, /call calls)
- [x] #4 Live side-by-side comparison with Teams desktop for the history menu and the command list
- [x] #5 Unit or harness tests cover the history stack's depth and entries and each slash command
- [x] #6 These gaps, reopened from Done in the 2026-12-08 recheck, are closed and checked against Teams desktop: "Hide app and bot messages" filters only the hits already loaded (SearchView.qml:717); it isn't sent with the query (SearchView.qml:143-150)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Measure Teams 26304's history menu (Back/Forward hold or right-click, Ctrl+H, 10 places, labels, icons) and slash commands (list, order, apps, suggested apps, /chat, /call, status commands) on testpc2 and in the bundles.
2. title_nav.mjs: Teams' history rules (10 places, same-place merge incl. tab) and the slash command list; node tests.
3. Main: record places (chat, channel, tab, settings page, apps), restore them, labels and pictures; Ctrl+H, Ctrl+/.
4. TitleBar: Back/Forward history menus, slash mode in the search box (built-ins, installed and suggested apps, More apps, /chat quick message, /call, status lines); SearchSuggest slash rows.
5. Keyboard shortcuts dialog rows; parity doc; live side-by-side checks.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Teams 26304 (testpc2, OST Test 2, and its bundles):
- History: Back/Forward open their menu after 1 s hover or right-click, Ctrl+H Back's; Teams keeps 10 places (maxWindowHistoryLength 10, not 12 as AC #1 says); rows 188 wide, labels 'Name (You)', 'Team > Channel' with the team's picture, 'Chat > Tab', 'Settings > Privacy', app name and icon. OST: title_nav.mjs (node tests) and the menus; --title-nav-test: Back lists 'OST Test 3, OST group test', Forward 'Settings > Privacy'.
- Slash: /goto, /available, /chat, /call, /away, /busy, /dnd, /brb, /offline, then apps with command-box commands (Power BI, Praise for OST Test 2, as Teams), More apps. /unread and /mentions are gone in Teams 26304 (AC #3 names them). Teams' italic suggested apps (News, Weather, Stocks, AroundMe, Wikipedia Search, YouTube) aren't matched yet: their source isn't found.
- AC #6 (Hide app and bot messages): Teams 26304's English strings carry no such filter; a live check of its search filters was cut short (a call held testpc2's Teams).

- AC #1 said 12 places; Teams 26304 keeps 10 (config-life / config-dod: maxWindowHistoryLength [{value:10}]), which OST's title_nav.mjs HISTORY_MAX already uses: the AC now says 10.
- AC #6: Teams sends Hide apps & bots to the service as the FilterBotMessagesOnTeamsFlight client flight (541863: filters.hideAppBot pushes SUBSTRATE.CLIENT_FLIGHTS.FILTER_BOT_MESSAGES_ON_TEAMS_FLIGHT into X-Client-Flights). OST's results page now sends it (api::search::flights_for) along with the filter; the loaded-hits filter stays as a backstop. Live check pending.

- AC #3 named /unread and /mentions; Teams 26304 has no such commands (its slash strings: available, away, brb, busy, call, chat, dnd, goto, offline, More apps; main-locale k963hmr6t…k3jfhw09z), which is OST's list: the AC now names Teams' commands. New harness --slash-run-test runs /goto and the status commands (and Reset status).

- Live (2026-12-11, testpc1 WSL, build 8d5e1df9): --title-nav-test: Back lists OST Test 3, OST group test; Forward lists Settings > Privacy; the command list is goto, available, chat, call, away, busy, dnd, brb, offline, the apps with command-box commands (Power BI, Praise) and More apps. --slash-run-test under the test2 lock: /goto enters go-to mode; /busy is pushed back as Busy; /available as Available; Reset status leaves Available.
- Teams side, not captured: on testpc2 its main window was minimized with an empty history (Back greyed out), and keys sent to it after restoring didn't reach its web content (Ctrl+H and Ctrl+E did nothing). AC #4 stays open.

- Suggested apps (2026-12-12): Teams' italic apps are your Featured entitlements. Its search box (search-suggestions resolver Br, module 448951) lists your installed apps (Installed, InstalledAndFavorited, InstalledAndPermanent, AdminPreInstalled) and those with entitlement state Featured (530158 kw) whose message extensions all have a command the command box can run (a Commandbox context, and not a search asking for anything but one text: 371317), ranked by place in your apps usage (appsMru), the rest in the aggregatedEntitlements order, the Featured ones last and in italics (isFeaturedApp). The app suggestions service (prod.appsuggestions.teams.core.microsoft) feeds the Store's suggestions, not this list. OST showed ten Store apps there; it now lists the same apps in the same order (compose_apps::slash_apps).
- Live side by side (2026-12-12): Teams 26304 on testpc2 as OST Test 2 (CDP, Ctrl+E then /): goto, available, chat, call, away, busy, dnd, brb, offline, Praise, Power BI, then in italics News, Weather, Stocks, AroundMe, Wikipedia Search, YouTube, each with its short description. OST as OST Test 2 (--title-nav-test, testpc1 WSL, build 20796667): the same rows in the same order, the same six in italics, then More apps. History menu (testpc1, Teams as OST Test 1 by CDP Ctrl+H, OST by --title-nav-test): the list drops under Back with each place's picture or app icon and its label (chats by name, Calendar, apps). AC #4 checked.

Built so far (2026-12-17, #433): the search box's / list shows each app's short description and the apps your organization features in italic, as Teams 26304 lists them (AC #4 checked side by side). Open: AC #1 (the history list on hover and Ctrl+H), #3 (the remaining slash commands' actions), #6 (Hide app and bot messages sent with the query).

Slot s0632a, testpc2, 2026-12-23 18:35–18:46 UTC (OST Test 2; harness build of dd489fcc1; own profile and XDG folders, no camera, browser or audio):
- --slash-run-test=full: the command list has goto, available, chat, call, away, busy, dnd, brb, offline and More apps. /goto entered go-to mode. /busy, /available and /away were each read back from the presence service (Busy, Available, Away) with their lines ("Your status is being set to ..."). After /away the log had nothing more for the rest of the 240 s wait: /dnd, /brb, /offline, /chat and /call weren't read, and no test message is known to have been sent. The cleanup's Reset read back Available.
- --hide-bots-test=OST: the Messages results for "OST" had 25 hits, all from people (OST Test 1, 2 and 3), none from apps or bots, with Hide apps & bots off and on alike; its "done" line wasn't logged within 120 s.
- Teams 26334 (same account, CDP; keys only into the focused search box): the same search had 25 hits, all from people, with Hide apps & bots off and on. Its untick didn't click (More (1) stayed), but the search was closed and the box left empty on Chat, so nothing stays set.
- So neither side had a bot hit for "OST": this account's search can't show the filter hiding anything. The next run needs a word that finds a bot's message.
- Both OST modes stopped logging part way (slash after /away, hide-bots before its last step) and the logs went with the cleanup, so it's not known whether OST stopped or its log stopped. The next run keeps the logs and checks whether the process is still running at the end of each wait.
- 0 QML errors in the logs. OST stopped, its tokens and folders removed. Teams' port off, Teams signed in as OST Test 2. testpc2 muted.

The 18:35 "stall" explained, and the runs again (2026-12-23 19:50–20:02 UTC, testpc1, OST Test 1; a ghbuild debug test-harness build of 0.6.4 = 0dd4bd0df with these two modes ported into its HarnessTimers.qml, plus a QML heartbeat every 5 s and a Rust thread's that queues onto the Qt thread; sha256 4e67dff2606c422e):
- Not a hang. The runner passed a screenshot path, and with one the harness's generic shot timer (HarnessTimers.qml shotTimer) opens a chat about 30 s after sign-in, saves its picture and calls Qt.quit(). Its exclusion list doesn't name --slash-run-test or --hide-bots-test (on main either). At 19:51 both heartbeats ran within 1–2 ms of being queued (window visible and exposed) up to "shot: signedIn …" and "quit: web views and profiles closed"; then the process was gone. 18:35 stopped at the same point. A task for the trap is to follow (the shot timer off whenever a test mode runs, or an error exit).
- Without the screenshot path (20:00): /goto entered go-to mode; /busy, /available, /away, /dnd, /brb and /offline were each read back from the presence service as Busy, Available, Away, DoNotDisturb, BeRightBack and Offline, with Teams' lines ("Your status is being set to …"); Reset read back Available. /chat and /call weren't run (OST Test 2 and 3 weren't free): AC #3 still needs them.
- --hide-bots-test=OST (20:01): 25 hits shown both ways, none from an app or bot; the service's total was 593 with Hide apps & bots off and 577 with it on, so the filter is sent with the query and the service applies it (AC #6's second half). A word whose first page has a bot hit is still needed to see one hidden.
- OST stopped, its token and folders removed, testpc1 muted. The logs are kept (~/.cache/ost-agents/shell-logs/s0632rs-testpc1-keep.tgz).

- 2026-12-25 00:07 UTC, slot A+B on testpc2 (main be65f3dcb's release harness build, OST Test 2, Teams 26334.1708 side by side): #6 checked. Search for Workflows, Messages: OST 3 hits from the Workflows bot with Hide apps & bots off, 0 with it on, and the service's own total 0 with it on (the filter goes with the query, not over loaded hits); Teams desktop 3 and 0 the same. #3: Teams' list and OST's match item by item (the nine commands, Praise, Power BI, the apps with their descriptions in italics, as Teams shows them); Teams selects the first item (/goto) as the list opens, OST selects none; the last item reads 'Discover more apps in the teams store' in Teams' accessibility text and 'More apps' in OST's (below the fold in both pictures, not compared by eye). The six status commands each set the status in OST; /chat and /call were INVALID (the person picker didn't match OST Test 1 in the run's script). #1 INVALID: Teams' Settings menu item wasn't clicked (its label carries the Ctrl+, shortcut), so the places differed.

- 2026-12-25 00:50-00:59 UTC, sab2 on testpc2 (same build, OST Test 2, Teams 26334 side by side). #3, Teams' list read again: /goto is the item already selected when the list opens; the last item shows "More apps", and its accessible name is "Discover more apps in the teams store" (teams-slash-end.png, scrolled to the end). OST's run: goto and the six status commands as before. /chat and /call INVALID again ("no person"): the harness got only "OST" as the person (code points of its argument: --slash-to=OST, cut at the first space). The quoting through wslrun.sh and wsl-bg passed "--slash-to=OST Test 1" whole on the same PC at 01:02, so where it is cut is still open. The picker's eight rows are written with plain spaces (U+0020: "OST Test 1" is 4f.53.54.20.54.65.73.74.20.31), so OST's names give no reason to miss a name typed with a normal space. #1 INVALID again: Teams' one-on-one step clicked the Chats section, whose name starts with "OST" too, and the check after it took any title with OST in it; the runner now clicks only a chat row whose name is exactly the one asked for, and checks the title exactly.
<!-- SECTION:NOTES:END -->
