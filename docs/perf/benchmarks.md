# OST against Teams: benchmarks

OST should be faster than Microsoft's Teams client wherever it can be. This page is the measuring stick. It defines each metric and how to rerun it (`tools/perf/`). It also holds the latest scoreboard and an analysis of where OST loses. TASK-0476 built it.

## Method

### Clients and machines

| Client | Machine | How it's measured |
|---|---|---|
| **OST** (linuxlt) | linuxlt: Ubuntu 26.04, 8 threads, 31 GB, KDE Plasma Wayland 1920x1080 | `ost-desktop --perf-test --perf-suite=…` (test-harness build). It writes `PERF` lines to stderr. `/proc` samples give RAM and CPU. |
| **OST** (testpc1 WSL) | testpc1: Windows 11 Pro 26200, 12 threads, 16 GB, 1024x768. OST runs in WSL Ubuntu 26.04 under WSLg. | Same as on linuxlt. WSLg adds a Wayland-over-RDP hop and software rendering, so these numbers favour Teams. Use them only for same-hardware sanity checks. |
| **Teams desktop** | testpc1, signed in as ost-test1 (new Teams `MSTeams_8wekyb3d8bbwe`, WebView2) | `tools/perf/teams_cdp.mjs` attaches to the WebView2 DevTools port (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=…`, set only while measuring). It drives the page and times it with in-page `Date.now()`, on the same clock as the launcher. Windows process counters cover `ms-teams` plus every `msedgewebview2` child it owns. |
| **Teams web** | linuxlt (the same hardware as OST), Chrome stable with its own `--user-data-dir`, signed in as ost-test1 at https://teams.cloud.microsoft | Same `teams_cdp.mjs`. RAM and CPU cover that Chrome instance's whole process tree. |

All three use ost-test1 and the same chats, channel, meeting and OneDrive data (`tools/perf/targets.json`).

### Rules

- **Runs:** at least 5 runs per metric and client. Report the median and p90 (nearest-rank). With 5 runs, p90 is the slowest run.
- **Load:** before every run, record the 1-minute load average on Linux, or the CPU % and free RAM on Windows. Don't run while a build or another agent's heavy job loads the machine: on Linux, the load must be under 1.5 (8 threads); on Windows, CPU must be under 15% over 10 s. The runners refuse otherwise (`--force` overrides it, and the result is marked).
- **Cold start:** the app isn't running.
  - On Linux, the page cache is dropped first (`sync; echo 3 > /proc/sys/vm/drop_caches`).
  - On Windows, the file cache can't be dropped without a reboot, and we may not reboot the test PCs. There, "cold" means every `ms-teams` and `msedgewebview2` process was stopped at least 60 s before.
  - For Teams web, cold means a new Chrome process with the profile already signed in. The HTTP cache is kept, as a returning user has it.
  - App data (tokens, local caches) is kept in all cases: this is a returning user's start, not a first sign-in.
- **Warm start:** the app is relaunched within 10 s of quitting, so the OS caches are hot. It isn't a restore from the tray.
- **Network:** all clients share the same LAN and internet link. Each run says when it was taken; Microsoft's service latency varies over the day, so compare rows taken in the same session.
- **Clock:** each metric is timed on one machine's clock. Cross-machine metrics (receive latency) correct for the measured clock offset.

### Metrics

Each metric starts at a **start** event and ends at a **stop** event. "Shown" means the content is in the UI model or DOM, and one frame has been presented after it: the QML `frameSwapped`, or the browser's `requestAnimationFrame` plus a `setTimeout(0)`.

| Id | Metric | Start | Stop | Notes |
|---|---|---|---|---|
| `startup_cold_chatlist` | Cold start to chat list | process launch (wall clock before exec) | the first chat-list row shown | |
| `startup_cold_interactive` | Cold start to interactive | process launch | the chat list is shown, and the chat open at start shows its messages | |
| `startup_warm_chatlist`, `startup_warm_interactive` | Warm start | relaunch | as above | |
| `chatlist_scroll_p50`, `chatlist_scroll_p90`, `chatlist_scroll_jank` | Chat-list scroll smoothness | a scripted scroll of the chat list, top to bottom, 4000 px/s | frame intervals during the scroll | `jank` is the % of frames slower than 25 ms. Lower is better. |
| `open_chat_1to1` | Open a 1:1 chat with long history | selecting the chat (click) | its newest messages shown | the 1:1 chat with OST Test 2; the chat is not open before |
| `open_chat_group` | Open a busy group chat | click | messages shown | `targets.json` `group_chat` |
| `scrollback_200` (`scrollback_all`) | Scroll back 200 messages | the first scroll to the top of the open 1:1 chat | the 200th message behind the newest is loaded and shown | repeated scroll-to-top, as a user would. No ost-test1 chat has 200 messages any more (the 1:1 with OST Test 2 has 55), so `scrollback_all` times scrolling to the oldest message instead |
| `send_delivered` | Send to delivered | Enter pressed in the compose box | the message shows as sent (Teams' "Sent" tick; OST's message has its server id) | text `OST perf <nonce>`, in the 1:1 chat; deleted afterwards |
| `receive_latency` | Another account's message appears | just before OST Test 2's send call (`tools/perf/ping.sh` on linuxlt, `teams-cli send`; the time is in the message) | the message shown in the open chat: the first frame after it's in the timeline (OST), or after its message node appears (Teams) | `OST group test` chat. One sender serves both clients at once. OST runs on the sender's machine, so it has no clock offset. Teams' page clock and the sender's are put on one clock by measured offsets (round trips, shortest sample; ±half its round trip) |
| `switch_teams` | Choose another team | click on a team in "Teams and channels" (collapsed) | its channel rows shown | the unified Chat and Teams view, which both clients show in this tenant; `targets.json` `switch_team` (OST Test Team, 5 channels). Both keep the channel list locally, so this times the UI, not the network. Before 2026-12-05: Calendar → Chat until the team rows were shown (Teams only) |
| `open_channel` | Open a channel | click on the channel | its posts shown | `targets.json` `channel` |
| `open_thread` | Open a post's thread | click on a post's replies | the replies shown | |
| `search_people` | People search | the last key of the query typed in the top search box | people suggestions shown | the query is `ost te`, so debounce counts in both clients |
| `search_messages` | Message search | Enter in the search box | the Messages results shown | query `perf` |
| `calendar_week` | Calendar week view | click on Calendar | this work week's events shown | |
| `join_meeting` | Join a test meeting | Join now (pre-join screen already open) | connected (in the meeting, call controls live) | `targets.json` `meeting`, organized by ost-test1, nobody else joins |
| `call_connect` | Start a 1:1 call | the call button | connected | the Teams echo bot ("Test call"), so nobody has to answer |
| `onedrive_root` | OneDrive root | click on OneDrive (then My files) | the root items shown | |
| `onedrive_folder300` | 300-item folder | click on the `OST perf 300` folder | its first page of items shown | made with `--suite seed300`, removed with `--suite unseed300` |
| `idle_ram_mb`, `idle_cpu_pct` | Idle resources | signed in, chat list shown, 10 min idle, window visible | PSS (Linux) or private working set (Windows) summed over the process tree, and average CPU over the next 60 s | |
| `ram_20chats_mb` | RAM after 20 chats | after opening 20 different chats, 1.5 s apart | as above | the same 20 chats on both clients, by id (`targets.json` `chats20`): each has messages and only test accounts. Before 2026-12-05 each client opened the first 20 chats in its own list |
| `call_cpu_pct` | CPU in a call | 30 s into the echo-bot call, camera off | average CPU over 30 s, summed over the tree (100% = one core) | |
| `install_mb`, `download_mb` | Install and download size | | the installed size on disk, and the installer download | |

Lower is better for every metric.

## Idle memory against Teams desktop: 2026-12-07 (TASK-0492)

The scoreboard's idle RAM row (above) was OST's one lost row: 652 MB working set and 549 MB private against Teams desktop's 398 and 264 MB. TASK-0492 profiled where that memory was, cut it in two PRs, and measured again with Teams desktop the same day.

**Builds and clients:**
- **OST before:** main `1faa910e` (0.5.0 plus TASK-0587), a release + `test-harness` build (Ubuntu 26.04, testpc2's WSL).
- **OST after:** the same main with #300 (views, dialogs and rows made when first shown) and #301 (the working set back to the system when nobody uses OST; packed relocations), built the same way (`final2`). Both PRs' code is the same on today's main.
- Both ran on linuxlt as ost-test1 in profile `spatest`, cold launches (page cache dropped), alternating builds, `tools/perf/ost_bench.py` as for the scoreboard; a silent virtual microphone and no camera for the calls.
- **Teams desktop:** 26334.1702.5446.5646, WebView2 158.0.4370.61, on testpc1 as ost-test1, `tools/perf/teams_desktop.sh idle` (its neutral chat, 10 min idle in the running session, five 60 s samples), 02:06–02:22 UTC with testpc1's build lock held and no build running there (CPU 2.1%, 10 GB free).
- No bench lock was held: other agents built on linuxlt and ran OST there during the day. Each OST line records the load before the run and how many other `ost-desktop` processes were running when it ended (`others_at_end`). Another OST shares Qt's and Mesa's library pages, which lowers "private" and PSS (not RSS); the tables use runs with none.

### Where the memory was (main `1faa910e`, 2.5 min idle)

- **The QML tree:** an LD_PRELOAD probe (`tools/perf/memprobe.cpp`) walked it: 55,247 objects. 36,085 of 55,445 (65%, each counted once, in a rerun: `base-pop2.probe`) were inside closed popups (pickers, share dialogs, menus, dropdown lists); more were in whole views nobody had opened.
- **What each part really held:** the probe deleted the main window's subtrees one at a time and read the allocator's counters (mallinfo2) after a GC and `malloc_trim`:

| Subtree | Objects | Heap held (MB) |
|---|---|---|
| The call window (made ahead of use at idle) | 11,840 | 26.6 |
| Calendar (made ahead at idle); its meeting form was 6,714 of its objects | 10,955 | 28.5 |
| The conversation pane | 7,204 | 15.8 |
| OneDrive | 4,743 | 14.1 |
| The chat list | 5,406 | 12.7 |
| The pre-join window (made ahead at idle) | 1,987 | 10.2 |
| The quick lists (followed, saved) | 1,742 | 4.8 |
| Activity | 1,056 | 4.0 |
| Search; Calls | 1,368; 1,168 | 3.0; 3.0 |
| Mentions; Your teams; People | 599; 1,152; 833 | 2.8; 2.7; 2.3 |
| The create and join team pages | 659 | 3.0 |

- **heaptrack** (launched under it, SIGKILL at 150 s: the live bytes): 283 MB live. QML object creation about 200 MB (the idle preload alone about 60 MB), the QML type loader's compiled type data 36 MB, Fluent icons rendered at twice their size 18 MB of pictures, the scene graph 15 MB, the Rust side 15 MB.
- **Mappings** (`/proc/<pid>/smaps`): the main heap 204 MB; other allocator arenas and blocks 100 MB; the JS heap 29 MB; and clean, read-only file pages: the binary's code 58 MB and read-only data 48 MB (11 MB of it `.rela.dyn`, read at every start), libLLVM 39 MB (Mesa loads it), Qt WebEngine 17 MB. Those file pages count in RSS and in "private" for as long as they stay mapped. Linux unmaps them only under memory pressure; Windows trims an idle app's working set (Teams' private bytes stayed at 1.05–1.07 GB today while its working set was 256–388 MB).

### What changed

- **#300, the QML side:**
  - views made on first use: OneDrive, Search, Calls, Meet, Your teams, the create and join team pages, Discover; the call and pre-join windows are no longer made ahead of use (the call window is made just after the call's start, while it connects);
  - Calendar is still made ahead of use (its first open stays at about 20 ms), but its meeting form is made when an event page or the form first opens, and the personal event page only for a personal account;
  - closed dialogs made on first open (`LazyObject`): the profile card, app details, Premium, keyboard shortcuts, app share, create team, the conversation's file share, the channel and team menus' dialogs, the chat list's new channel and meeting report; FileActions' Move to / Copy to and playlist pickers;
  - rows made when shown: dropdown lists and wrapped menus on first open; the quick lists', Activity's, Mentions' and the app flyout's rows while visible;
  - Fluent icons drawn at the screen's pixel ratio times the zoom, not always at twice their size.
  - Objects at idle: 55,247 → 17,859 (debug harness build; the preloaded Calendar is in both counts).
- **#301, the native side:**
  - once nobody has used OST for 5 minutes (no key, click or pointer movement in its windows) and no call is on, and when its window is hidden or minimized: `malloc_trim`, then `MADV_DONTNEED` on the clean pages of the program's and its libraries' read-only mappings (never a page OST wrote to). They stay in the page cache; a page used again comes back with a minor fault, not a disk read;
  - packed relative relocations (`-z pack-relative-relocs`): `.rela.dyn` 11 MB → 1 MB plus a 95 KB `.relr.dyn`.

### Result: idle after 10 minutes

OST: 5 cold launches of each build, `--suite idle` (10 minutes idle from launch, then the sample and 60 s of CPU), linuxlt's load 0.00–0.16, no other `ost-desktop` running. The after build's runs: 04:43–05:59 UTC; main's five from 02:05–07:39 UTC (`ab-idle2`, `idle-base`, `final2-idle`, `idle-base5`; `idle-base`'s 02:53 run is left out, as another OST was running when it ended). Teams desktop: five 60 s windows from 10 minutes idle, 02:16–02:21 UTC. MB = 2^20 bytes, median (min–max).

| Idle, 10 min | OST main `1faa910e` | OST after (#300 + #301) | Teams desktop today | OST after against Teams |
|---|---|---|---|---|
| Working set (OST: RSS) | 647.0 (643.1–663.1) | **244.4** (243.5–246.1) | 359.4 (255.9–388.3) | −115 MB (−32%): **OST** |
| Private (OST: Private_Clean + Private_Dirty; Teams: private working set) | 589.3 (585.4–605.1) | **226.0** (225.1–227.7) | 216.0 (142.6–230.1) | +10 MB (+5%): Teams |
| PSS (the scoreboard's `idle_ram_mb`, against Teams' private working set) | 609.2 (605.2–625.2) | 231.4 (230.5–233.1) | 216.0 | +15 MB (+7%): Teams |
| Committed (Teams: private bytes) | 615.3 (607.8–625.3) | **432.3** (429.6–438.1) | 1059.9 (1052.4–1066.4) | −628 MB (−59%): **OST** |
| Anonymous, touched (+ swap) | 376.1 (373.6–389.7) | 200.0 (199.6–201.7) | – | |
| `idle_cpu_pct` | 0.03% (0.03–0.03) | 0.03% (0.02–0.05) | 1.77% (1.30–2.83) | **OST** |

- **Working set: OST now wins**, 244 MB against Teams' 359 MB (and against 398 MB on the 2026-12-05 scoreboard).
- **Private and PSS: Teams still wins, by 10 and 15 MB.** Teams' private working set grew over its five samples (143, 155, 216, 221, 230 MB) as Windows' trimming and Teams' work traded places; OST's barely moves (225–228 MB). On 2026-12-05 Teams' was 264 MB.
- What makes up OST's 226 MB private after the trim (a run of the same code at 7 minutes): the main heap 75 MB (the QML objects that stay: the conversation pane, the chat list, the preloaded Calendar, the title bar), other allocator arenas and blocks 74 MB (the QML type loader's 32 MB of type data, the scene graph, the Rust side), the binary's code and relocated data that came back 25 MB, the JS heap 13 MB.
- The trim at about 5 minutes took the resident set from 444 to 203 MB; the next minutes' timers brought about 40 MB of code pages back, which is what idle OST uses (see "Not done").

### Speed, before and after

Every speed row stays a win against Teams desktop. Linuxlt, the scoreboard's suite (`scroll,chats,older,teams,channel,thread,search,calendar,onedrive,call,join`), cold launches. "After" here is both PRs before 5e8289ee and caa61ef6 (the lobby and harness fixes, and the call window made just after a call's start); those change nothing these rows time except `call_connect`, measured separately below.

| Metric | main `1faa910e` (alternating) | after (alternating) | after, 3 launches in a row | Teams desktop (2026-12-05 scoreboard) |
|---|---|---|---|---|
| `startup_cold_chatlist` | 2.41 s (p90 2.42 s; 2.39 s–2.42 s) n=5; load 0.01–0.30 | 1.94 s (p90 1.95 s; 1.94 s–1.95 s) n=5; load 0.09–0.22 | 1.93 s (p90 1.93 s; 1.87 s–1.93 s) n=3; load 0.04–0.16 | 6.16 s |
| `startup_cold_interactive` | 2.48 s (p90 2.49 s; 2.45 s–2.49 s) n=5; load 0.01–0.30 | 2.02 s (p90 2.02 s; 2.01 s–2.02 s) n=5; load 0.09–0.22 | 2.00 s (p90 2.01 s; 1.94 s–2.01 s) n=3; load 0.04–0.16 | 6.63 s |
| `chatlist_scroll_p50` | 17 ms (p90 17 ms; 17 ms–17 ms) n=5; load 0.01–0.30 | 17 ms (p90 17 ms; 17 ms–17 ms) n=5; load 0.09–0.22 | 17 ms (p90 17 ms; 17 ms–17 ms) n=3; load 0.04–0.16 | 32 ms |
| `chatlist_scroll_p90` | 18 ms (p90 18 ms; 18 ms–18 ms) n=5; load 0.01–0.30 | 18 ms (p90 18 ms; 17 ms–18 ms) n=5; load 0.09–0.22 | 18 ms (p90 18 ms; 18 ms–18 ms) n=3; load 0.04–0.16 | 33 ms |
| `chatlist_scroll_jank` | 2.3% (p90 3.2%; 2.3%–3.2%) n=5; load 0.01–0.30 | 0.8% (p90 1.6%; 0.8%–1.6%) n=5; load 0.09–0.22 | 1.5% (p90 2.3%; 1.5%–2.3%) n=3; load 0.04–0.16 | 73.9% |
| `open_chat_1to1` | 509 ms (p90 675 ms; 464 ms–675 ms) n=5; load 0.01–0.30 | 488 ms (p90 882 ms; 453 ms–882 ms) n=5; load 0.09–0.22 | 73 ms (p90 77 ms; 67 ms–77 ms) n=3; load 0.04–0.16 | 582 ms |
| `open_chat_group` | 886 ms (p90 950 ms; 665 ms–950 ms) n=5; load 0.01–0.30 | 815 ms (p90 1.01 s; 755 ms–1.01 s) n=5; load 0.09–0.22 | 118 ms (p90 120 ms; 107 ms–120 ms) n=3; load 0.04–0.16 | 589 ms |
| `scrollback_all` | 70 ms (p90 75 ms; 68 ms–75 ms) n=5; load 0.01–0.30 | 72 ms (p90 76 ms; 65 ms–76 ms) n=5; load 0.09–0.22 | 83 ms (p90 83 ms; 77 ms–83 ms) n=3; load 0.04–0.16 | 1.93 s |
| `switch_teams` | 17 ms (p90 18 ms; 16 ms–27 ms) n=25; load 0.01–0.30 | 17 ms (p90 17 ms; 16 ms–17 ms) n=25; load 0.09–0.22 | 17 ms (p90 17 ms; 16 ms–18 ms) n=15; load 0.04–0.16 | 95 ms |
| `open_channel` | 918 ms (p90 2.53 s; 507 ms–2.53 s) n=5; load 0.01–0.30 | 1.20 s (p90 2.22 s; 699 ms–2.22 s) n=5; load 0.09–0.22 | 170 ms (p90 183 ms; 167 ms–183 ms) n=3; load 0.04–0.16 | 422 ms |
| `open_thread` | 178 ms (p90 181 ms; 176 ms–181 ms) n=5; load 0.01–0.30 | 178 ms (p90 185 ms; 169 ms–185 ms) n=5; load 0.09–0.22 | 209 ms (p90 225 ms; 208 ms–225 ms) n=3; load 0.04–0.16 | 398 ms |
| `search_people` | 63 ms (p90 64 ms; 15 ms–64 ms) n=5; load 0.01–0.30 | 53 ms (p90 818 ms; 50 ms–818 ms) n=5; load 0.09–0.22 | 49 ms (p90 51 ms; 49 ms–51 ms) n=3; load 0.04–0.16 | 477 ms |
| `search_messages` | 584 ms (p90 1.00 s; 516 ms–1.00 s) n=5; load 0.01–0.30 | 659 ms (p90 1.04 s; 597 ms–1.04 s) n=5; load 0.09–0.22 | 626 ms (p90 674 ms; 560 ms–674 ms) n=3; load 0.04–0.16 | 732 ms |
| `calendar_week` | 18 ms (p90 31 ms; 18 ms–31 ms) n=5; load 0.01–0.30 | 17 ms (p90 30 ms; 16 ms–30 ms) n=5; load 0.09–0.22 | 25 ms (p90 29 ms; 18 ms–29 ms) n=3; load 0.04–0.16 | 255 ms |
| `onedrive_root` | 106 ms (p90 146 ms; 100 ms–146 ms) n=5; load 0.01–0.30 | 170 ms (p90 208 ms; 168 ms–208 ms) n=5; load 0.09–0.22 | 197 ms (p90 203 ms; 188 ms–203 ms) n=3; load 0.04–0.16 | 445 ms |
| `onedrive_folder300` | 100 ms (p90 101 ms; 99 ms–101 ms) n=5; load 0.01–0.30 | 100 ms (p90 100 ms; 99 ms–100 ms) n=5; load 0.09–0.22 | 100 ms (p90 101 ms; 83 ms–101 ms) n=3; load 0.04–0.16 | 464 ms |
| `call_cpu_pct` | 4.2% (p90 4.5%; 3.6%–4.5%) n=5; load 0.01–0.30 | 4.3% (p90 4.6%; 3.8%–4.6%) n=5; load 0.09–0.22 | 4.4% (p90 4.4%; 3.9%–4.4%) n=3; load 0.04–0.16 | 26.2% |
| `join_meeting` | 506 ms (p90 559 ms; 495 ms–559 ms) n=5; load 0.01–0.30 | 489 ms (p90 543 ms; 476 ms–543 ms) n=5; load 0.09–0.22 | 512 ms (p90 520 ms; 473 ms–520 ms) n=3; load 0.04–0.16 | 1.24 s |

- **Faster:** start-up (−470 ms to the chat list: the views no longer made at start), chat-list jank.
- **Slower, still a win:** `onedrive_root` +64 ms (OneDrive is now made on the click; Teams: 445 ms) and `search_messages` +75 ms (the results page is made on the first search; network-bound, p90 1.00 against 1.04 s; Teams: 732 ms).
- **The timeline cache:** each build reads only the timeline cache it wrote, so alternating launches wait for the service in `open_chat_*` and `open_channel` for both builds. Three launches of the after build in a row (its own cache) give the scoreboard's conditions: 73, 118 and 170 ms.
- **After the away trim** (`final2-after-trim`: 6 minutes idle, so the trim has run, then the opens; the second and third launches, with the cache warm): the 1:1 85 and 66 ms, the group chat 134 and 124 ms, the channel 206 and 206 ms, the thread 179 and 174 ms. The code pages come back from the page cache: about 10–35 ms on the first opens after the user returns. The first launch had a cold timeline cache (2.50 s, 1.02 s, 937 ms).
- **`call_connect`:** the echo bot's test call connected within 60 s in only half the attempts today, with either build (the rest have no time). With the call window made just after the call's start (`final2`, two alternating batches of 5 rounds, 04:33–04:43 and 06:34–06:47 UTC, load 0.00–0.20): after 2.57 s (1.39–3.34 s, 5 calls connected), main 3.35 s (2.80–4.00 s, 3 connected); Teams desktop's scoreboard value is 2.68 s. Before that fix the call window was made inside the call's start, ahead of the connect: 2.94 s (2.37–3.42 s, n=5) against main's 2.55 s (2.19–9.18 s, n=5) in the speed batch. `call_cpu_pct` 4.2% → 4.3% (Teams 26.2%).
- **RAM after the same 20 chats** (`send,chats20`, alternating, n=3 each, linuxlt load 0.04–0.17): PSS 644.5 → **449.3 MB**, RSS 682.3 → 486.6, private 624.7 → 430.2, committed 651.4 → 480.4 (Teams desktop on 2026-12-05: private working set 1600, working set 2168, private bytes 1879). `send_delivered` 240 → 222 ms (n=15 each).

### Not done, and why

- **The type loader's compiled type data, 36 MB:** Qt loads the type data of every QML file Main.qml references, the lazily made views' too. Loading a view by URL instead defers it: for the call window that saved 3.8 MB (measured, then dropped). Doing it means moving each view's bindings to Main.qml's ids into a file of its own, where each becomes an unqualified access: 189 new qmllint findings for the call window alone, which the lint baseline doesn't allow.
- **Calendar made on first use** saved 9.8 MB more (what the preloaded Calendar held, by the probe), but its first open took 115 ms in the one launch of that build before it was stopped, against 18 ms (still under Teams' 255 ms). The task's rule is not to trade speed for RAM, so it stays made ahead of use.
- **Trimming again while away** (each time the resident set grew back by 32 MB): each minute's idle work brings the same 42 MB of code pages back, so it trimmed every minute (247 → 205 MB), and the 10-minute sample would catch it just after a trim (230 MB RSS, 220 MB private: `final3-paced-trim-*`). That flatters the sample's moment without lowering what OST holds between trims, so it was dropped: the trim runs once per idle stretch, and what comes back after it is what idle OST uses.
- **Fewer allocator arenas** (2 instead of 4): 189 against 191 MB resident right after the trim. Not worth the lock contention.
- **`QQuickWindow::releaseResources()` at idle:** under 2 MB, and it came back within 20 s. `QQmlEngine::trimComponentCache()`: nothing.
- **What's left at idle** (heaptrack of `exp3`, both PRs' first rounds with Calendar preloaded, SIGKILL at 200 s; `exp3-heap-by-thread.txt`): 137 MB of live heap. The GUI thread's QML objects (the conversation pane, the chat list, Calendar, the title bar) 67 MB, the QML type loader's type data 36 MB, the scene graph's render thread about 20 MB (8.8 MB of it Mesa's compiled pipelines), the Rust side 12 MB (JSON values, regex caches, TLS contexts); then the JS heap (13 MB) and the code pages idle timers bring back. (`exp4-heap-by-thread.txt` is the same without Calendar made ahead and with the call window loaded by URL: 127 MB.)

## Release scoreboard (0.5.0): 2026-12-05

Every metric of the scoreboard below, measured again on one day for the 0.5.0 release gate, OST against Teams desktop on Windows 11. TASK-0560.

**Builds and clients:**
- **OST:** main `6685bdc4`, a release + `test-harness` build (`cargo build --release -p ost-desktop --features test-harness`, Ubuntu 26.04 on testpc2's WSL, sha256 `8b6f9e03…`), with `teams-cli` from the same commit for the receive pings.
  - It ran on linuxlt as ost-test1 in profile `spatest`.
  - Microphone: a silent virtual one (`OST_MIC_DEVICE`, a null sink's monitor); during the call runs `pactl` showed OST's stream on it. Camera: `OST_CAMERA_DEVICE=/dev/video99`, which doesn't exist. Teams on testpc1 has no microphone and no camera, so neither client captured anything.
  - Main moved during the day (#259, app-bar overflow). Every OST row is `6685bdc4`, except where a row names its fix build.
- **Teams desktop:** 26334.1702.5446.5646, WebView2 158.0.4370.61, Windows 11 Pro 26200.9711, on testpc1, signed in as ost-test1. Its DevTools port was set only for this run.
- **Teams web:** not measured in this run. Its column stays in the earlier tables.

**How it ran:**
- Method and runners as above (`tools/perf/README.md`).
  - OST: 5 cold launches per row with the page cache dropped, and 5 warm launches.
  - Teams: cold means every Teams process was stopped 65 s before the launch.
- `~/.local/share/ost-remaining/bench.lock` asked other agents to keep builds, OST runs and Teams sessions off both machines at 18:18–18:43 and 18:47–22:02 UTC, and off linuxlt at 22:20–23:29 for the memory batch and at 02:35–04:16 UTC on 2026-12-06 for the committed-memory rerun. Builds during the run went to testpc2.
- **Load:** every OST run started with linuxlt's 1-minute load under 1.5 (the highest was 0.39), and every Teams run with testpc1's CPU under 15% over 10 s (the highest was 7.0%). Each cell gives its range. Teams' idle lines say "forced" because that runner reads the load after the 10 idle minutes without checking it: it was 2.7%.
- The two clients' batches ran one after the other, except Teams' RAM after 20 chats (18:48–19:01), which overlapped OST's warm-start batch (18:47–18:49). Both only read.
- Raw runs: `docs/perf/results/2026-12-05-release/`, one JSON line per run with its time and load. The table comes from `tools/perf/release_table.py` (below).

**The machines differ** (as in the baseline): linuxlt is a Core i7-10510U laptop (4 cores, 8 threads, 15 W, 31 GB, KDE Plasma Wayland 1920x1080). testpc1 is a Core i5-10500T desktop (6 cores, 12 threads, 35 W, 16 GB, 1024x768). Teams' PC has more cores and a higher power limit; linuxlt's single-core boost is higher (4.9 GHz against 3.8 GHz).

### Result

**Every speed metric is won by OST**, `open_thread` only after its fix (#260, merged at 21:45 UTC; see below). It was the only speed row OST lost. Idle CPU and call CPU are won too, and so are both packages' download and install sizes.

**Memory, Randy's rule:** reported in every unit, and it doesn't block the release.
- Idle: OST loses on working set. Its resident memory is 652 MB, against Teams' working set of 398 MB, and its private resident memory is 549 MB, against Teams' private working set of 264 MB.
- Idle: OST wins on committed memory, 655 MB against 1694 MB. Only 381 MB of OST's is touched.
- After 20 chats: OST wins in every unit.

**Table:** the scoreboard's rows as measured, `open_thread` with its loss and, under it, main with the fix (details in the section after the notes).

| Metric | OST | Teams desktop | Winner | OST against Teams |
|---|---|---|---|---|
| `startup_cold_chatlist` | 2.22 s (p90 2.25 s; 2.20 s–2.25 s) n=5; load 0.00–0.30 | 6.16 s (p90 6.60 s; 5.88 s–6.60 s) n=5; CPU 2.3–7.0% | OST | −3.94 s (−64%) |
| `startup_cold_interactive` | 2.30 s (p90 2.31 s; 2.29 s–2.31 s) n=5; load 0.00–0.30 | 6.63 s (p90 6.91 s; 6.57 s–6.91 s) n=5; CPU 2.3–7.0% | OST | −4.33 s (−65%) |
| `startup_warm_chatlist` | 1.43 s (p90 1.45 s; 1.41 s–1.45 s) n=5; load 0.05–0.16 | 5.84 s (p90 6.37 s; 5.82 s–6.37 s) n=5; CPU 4.7–5.8% | OST | −4.41 s (−76%) |
| `startup_warm_interactive` | 1.50 s (p90 1.51 s; 1.46 s–1.51 s) n=5; load 0.05–0.16 | 6.56 s (p90 6.58 s; 6.52 s–6.58 s) n=5; CPU 4.7–5.8% | OST | −5.06 s (−77%) |
| `chatlist_scroll_p50` | 17 ms (p90 17 ms; 17 ms–17 ms) n=5; load 0.00–0.30 | 32 ms (p90 32 ms; 31 ms–32 ms) n=5; CPU 1.8–4.3% | OST | −15 ms (−47%) |
| `chatlist_scroll_p90` | 18 ms (p90 18 ms; 18 ms–18 ms) n=5; load 0.00–0.30 | 33 ms (p90 49 ms; 32 ms–49 ms) n=5; CPU 1.8–4.3% | OST | −15 ms (−45%) |
| `chatlist_scroll_jank` | 0.8% (p90 0.8%; 0.0%–0.8%) n=5; load 0.00–0.30 | 73.9% (p90 81.0%; 58.3%–81.0%) n=5; CPU 1.8–4.3% | OST | −73.1% (−99%) |
| `open_chat_1to1` | 73 ms (p90 91 ms; 70 ms–91 ms) n=5; load 0.00–0.30 | 582 ms (p90 612 ms; 530 ms–612 ms) n=5; CPU 2.7–4.4% | OST | −509 ms (−87%) |
| `open_chat_group` | 111 ms (p90 114 ms; 101 ms–114 ms) n=5; load 0.00–0.30 | 589 ms (p90 881 ms; 521 ms–881 ms) n=5; CPU 4.3–4.9% | OST | −478 ms (−81%) |
| `send_delivered` | 250 ms (p90 305 ms; 179 ms–326 ms) n=25; load 0.13–0.38 | 794 ms (p90 921 ms; 782 ms–921 ms) n=5; CPU 3.9–4.5% | OST | −544 ms (−69%) |
| `receive_latency` | 1.52 s (p90 2.73 s; 255 ms–4.17 s) n=18; load 0.00–0.02 | 1.66 s (p90 2.42 s; 402 ms–4.55 s) n=18; CPU 2.5–3.0% | OST | −144 ms (−9%) |
| `switch_teams` | 18 ms (p90 22 ms; 16 ms–26 ms) n=25; load 0.00–0.30 | 95 ms (p90 269 ms; 46 ms–269 ms) n=5; CPU 1.9–3.2% | OST | −77 ms (−81%) |
| `open_channel` | 224 ms (p90 1.02 s; 172 ms–1.02 s) n=5; load 0.00–0.30 | 422 ms (p90 807 ms; 374 ms–807 ms) n=5; CPU 2.4–4.5% | OST | −198 ms (−47%) |
| `open_thread` | 527 ms (p90 530 ms; 483 ms–530 ms) n=5; load 0.00–0.30 | 398 ms (p90 644 ms; 378 ms–644 ms) n=5; CPU 2.3–6.7% | Teams desktop | +129 ms (+32%) |
| `open_thread` after #260 (main `42cf9547`, 21:57–22:01) | **221 ms** (p90 227 ms; 203 ms–227 ms) n=5; load 0.11–0.32 | 398 ms (as above) | OST | −177 ms (−44%) |
| `search_people` | 48 ms (p90 463 ms; 48 ms–463 ms) n=5; load 0.00–0.30 | 477 ms (p90 582 ms; 447 ms–582 ms) n=5; CPU 2.3–5.3% | OST | −429 ms (−90%) |
| `search_messages` | 468 ms (p90 796 ms; 450 ms–796 ms) n=5; load 0.00–0.30 | 732 ms (p90 1.06 s; 705 ms–1.06 s) n=5; CPU 2.8–4.3% | OST | −264 ms (−36%) |
| `calendar_week` | 31 ms (p90 31 ms; 24 ms–31 ms) n=5; load 0.00–0.30 | 255 ms (p90 483 ms; 238 ms–483 ms) n=5; CPU 3.8–6.6% | OST | −224 ms (−88%) |
| `join_meeting` | 483 ms (p90 645 ms; 464 ms–645 ms) n=5; load 0.00–0.39 | 1.24 s (p90 1.69 s; 1.15 s–1.69 s) n=5; CPU 2.2–2.8% | OST | −756 ms (−61%) |
| `call_connect` | 2.21 s (p90 3.13 s; 1.54 s–3.13 s) n=5; load 0.00–0.30 | 2.68 s (p90 4.64 s; 2.34 s–4.64 s) n=5; CPU 2.8–5.0% | OST | −471 ms (−18%) |
| `onedrive_root` | 148 ms (p90 159 ms; 131 ms–159 ms) n=5; load 0.00–0.30 | 445 ms (p90 1.04 s; 371 ms–1.04 s) n=5; CPU 2.7–3.4% | OST | −297 ms (−67%) |
| `onedrive_folder300` | 114 ms (p90 117 ms; 99 ms–117 ms) n=5; load 0.00–0.30 | 464 ms (p90 840 ms; 454 ms–840 ms) n=5; CPU 2.3–3.8% | OST | −350 ms (−75%) |
| `idle_ram_mb` | 565 MB (p90 567 MB; 563 MB–567 MB) n=5; load 0.00–0.21 | 264 MB (p90 289 MB; 248 MB–289 MB) n=5; CPU 2.7–2.7% | Teams desktop | +301 MB (+114%) |
| `idle_cpu_pct` | 0.1% (p90 0.1%; 0.1%–0.1%) n=5; load 0.00–0.21 | 2.8% (p90 2.9%; 2.4%–2.9%) n=5; CPU 2.7–2.7% | OST | −2.7% (−97%) |
| `ram_20chats_mb` | 818 MB (p90 837 MB; 799 MB–837 MB) n=5; load 0.13–0.38 | 1600 MB (p90 1718 MB; 1440 MB–1718 MB) n=5; CPU 3.0–3.0% | OST | −782 MB (−49%) |
| `ram_20chats_mb` after TASK-0575 (2026-12-06, 06:40–06:54 UTC, alternating with main `c5d9b390`, which measured 878 MB) | **647 MB** (p90 651 MB; 642 MB–651 MB) n=5; load 0.10–0.20 | 1600 MB (as above) | OST | −953 MB (−60%) |
| `call_cpu_pct` | 4.7% (p90 5.1%; 4.3%–5.1%) n=5; load 0.00–0.30 | 26.2% (p90 36.6%; 21.4%–36.6%) n=5; CPU 2.0–3.3% | OST | −21.5% (−82%) |
| `install_mb (.deb)` | 179 MB (p90 179 MB; 179 MB–179 MB) n=1 | 372 MB (p90 372 MB; 372 MB–372 MB) n=1 | OST | −193 MB (−52%) |
| `install_mb (AppImage)` | 245 MB (p90 245 MB; 245 MB–245 MB) n=1 | 372 MB (p90 372 MB; 372 MB–372 MB) n=1 | OST | −128 MB (−34%) |
| `download_mb (.deb)` | 46 MB (p90 46 MB; 46 MB–46 MB) n=1 | 274 MB (p90 274 MB; 274 MB–274 MB) n=1 | OST | −228 MB (−83%) |
| `download_mb (AppImage)` | 245 MB (p90 245 MB; 245 MB–245 MB) n=1 | 274 MB (p90 274 MB; 274 MB–274 MB) n=1 | OST | −29 MB (−11%) |
| `first_frame (cold)` | 2.10 s (p90 2.15 s; 2.09 s–2.15 s) n=5; load 0.00–0.30 | – | – | – |
| `first_frame (warm)` | 1.30 s (p90 1.32 s; 1.29 s–1.32 s) n=5; load 0.05–0.16 | – | – | – |
| `qml_ready (cold)` | 1.81 s (p90 1.84 s; 1.80 s–1.84 s) n=5; load 0.00–0.30 | – | – | – |
| `qml_ready (warm)` | 1.10 s (p90 1.12 s; 1.09 s–1.12 s) n=5; load 0.05–0.16 | – | – | – |
| `scrollback_all` | 59 ms (p90 61 ms; 47 ms–61 ms) n=5; load 0.00–0.30 | 1.93 s (p90 1.95 s; 1.91 s–1.95 s) n=5; CPU 3.5–4.3% | OST | −1.87 s (−97%) |

How to read it:
- Each cell is the median, then the p90 (nearest rank), the spread (fastest–slowest run) and the number of runs, then the load range of those runs: linuxlt's 1-minute load average for OST, testpc1's CPU % over the 10 s before the run for Teams.
- Lower is better in every row. "OST against Teams" is OST's median minus Teams'.
- OST's `send_delivered` and `switch_teams` time 5 per launch (n=25), Teams' one per run.

**Notes on single rows:**
- **`join_meeting`:** Teams' runner reaches the pre-join screen through search, and search shows a Join button only for a meeting that is on now. Friday's "OST perf meeting" (below) was past, so both clients joined a second "OST perf meeting" scheduled from 19:37 to 22:09 UTC: Teams at 19:43–19:46, OST at 19:47–19:51.
  - An earlier OST batch joined Friday's meeting (median 550 ms, in `ost-cold.jsonl`). It's left out of the table, so that both clients joined the same meeting.
- **`calendar_week`:** the run was on a Saturday, and both clients' work-week view shows Monday to Friday. Teams' stop condition needs "OST perf meeting" on screen, so that meeting was scheduled on Friday 4 December, 20:00–21:00 UTC. Both clients showed the same week.
- **`call_connect`, `call_cpu_pct`:** the echo bot's test call, camera off on both, a silent microphone on both.
  - OST's CPU is averaged over 15 s from 2–3 s after connect, Teams' over 20 s from 3 s after connect (the bot hangs up after about 25 s).
  - 100% is one core, summed over each client's process tree.
- **`scrollback_200`:** still no ost-test1 chat has 200 messages, so the row is `scrollback_all`, scrolling the 1:1 with OST Test 2 (55 messages) back to its first message. OST's first page holds all 55; Teams pages them in.
- **`receive_latency`:** one sender (OST Test 2 on linuxlt, `ping.sh`) served both clients at once, as in the rerun above: 3 sessions of 6 pings. Compare the same pings, not session medians.
- **Startup:** "interactive" for OST is the chat list, because no chat is open at its start (`open_at_start 0`). For Teams it includes the chat it reopens.
- **Opening chats right after sign-in:** OST's `open_chat_*` rows open the chats about 10 s after launch, after the chat-list scroll, with the conversation's timeline kept on disk from the last launch, as Teams keeps its own.
  - In the open_thread A/B, the two builds alternated, and each build reads only the timeline cache it wrote. There, the same chats took 0.39–1.07 s to open (both builds alike), because every open waited for the service.

**Memory in every unit** (MB = 2^20 bytes, median and range of the 5 runs):
- OST's tree is ost-desktop plus any QtWebEngine helpers, read from `/proc/<pid>/smaps_rollup`:
  - "working set" is RSS (shared pages included);
  - "private resident" is Private_Clean + Private_Dirty;
  - "accountable mappings" is the size of every mapping the kernel charges to the commit limit (VmFlags `ac`: private writable memory, touched or not).
  - "committed", the counterpart of Windows' private bytes, is the accountable mappings plus the touched pages of private mappings the kernel doesn't charge (`MAP_NORESERVE`).
    - `ost_bench.py` records it since Codex's second finding on #261. The touched `MAP_NORESERVE` pages add about 31 MB at idle and 33 MB after 20 chats.
  - "anonymous" is Anonymous + Swap: the part of that memory OST has touched.
- Teams' tree is `ms-teams` plus its WebView2 processes:
  - working set is `WorkingSet64`;
  - private working set is `WorkingSetPrivate`;
  - committed is `PrivateMemorySize64` (private bytes).
- The scoreboard row above uses OST's PSS and Teams' private working set, as before.
- **This table is from a later batch,** taken with `ost_bench.py`'s final committed count, after Codex's two findings on #261: Anonymous + Swap leaves out committed pages never touched, and the accountable size leaves out touched `MAP_NORESERVE` pages.
  - The batch ran on main `f3636a19` on 2026-12-06, 02:35–04:03 UTC, linuxlt load 0.00–0.36: 5 launches of `send,chats20` and 5 of `idle`. Raw runs are in `ost-mem2-send20.jsonl` and `ost-mem2-idle.jsonl`.
  - Its PSS matches the scoreboard's first batch (idle 565 against 565 MB; after 20 chats 825 against 818 MB) and the 2026-12-05 evening batch on `42cf9547` (`ost-mem-*.jsonl`, which recorded the accountable size only).
  - Teams' columns are the 2026-12-05 runs.
  - The earlier reruns below give "committed" as anonymous + swap. Read those as touched memory, an undercount against Teams' private bytes.

| RAM metric, MB (2^20 bytes), median (min–max) | OST working set (RSS) | OST private resident (USS) | OST committed | OST accountable mappings | OST anonymous, touched (+ swap) | OST PSS | Teams working set | Teams private working set | Teams committed (private bytes) |
|---|---|---|---|---|---|---|---|---|---|
| `idle_ram_mb` | 652 (651–653) n=5 | 549 (548–550) n=5 | **655** (654–661) n=5 | 624 (622–630) n=5 | 381 (380–383) n=5 | 565 (564–566) n=5 | 398 (376–426) n=5 | 264 (248–289) n=5 | 1694 (1694–1696) n=5 |
| `ram_20chats_mb` | 912 (892–944) n=5 | 810 (790–841) n=5 | **916** (896–943) n=5 | 883 (864–910) n=5 | 641 (621–672) n=5 | 825 (805–857) n=5 | 2168 (2157–2219) n=5 | 1600 (1440–1718) n=5 | 1879 (1829–1931) n=5 |
| `ram_20chats_mb`, main `c5d9b390` (TASK-0575's before) | 907 (884–924) n=5 | 863 (840–880) n=5 | **907** (884–924) n=5 | 877 (854–894) n=5 | 634 (612–651) n=5 | 878 (856–896) n=5 | 2168 (as above) | 1600 | 1879 |
| `ram_20chats_mb` after TASK-0575 | 676 (670–680) n=5 | 632 (626–636) n=5 | **680** (678–684) n=5 | 648 (648–653) n=5 | 403 (398–408) n=5 | 647 (642–651) n=5 | 2168 (as above) | 1600 | 1879 |

What the memory rows say:
- **Idle** (after ten idle minutes: OST from its launch, Teams in its running session, then five 60 s samples):
  - Teams' working set is the smaller: its private working set is 264 MB, against OST's 549 MB of private resident memory.
  - Teams has committed 1694 MB of private memory, though, and Windows has trimmed most of it out of its working set. OST has committed 655 MB, of which it has touched 381 MB and keeps that resident.
  - Linux doesn't trim a running app's resident set, so OST's resident numbers are what it uses.
  - TASK-0492 has the breakdown of OST's idle memory: QML objects and their bindings, the compiled QML, decoded pictures, the binary's pages.
- **After the same 20 chats:** OST is below Teams in every unit:
  - working set 912 MB against 2168 MB;
  - private resident 810 MB against Teams' private working set of 1600 MB;
  - committed 916 MB against 1879 MB.
  - After TASK-0575 (the last two rows, alternating launches on linuxlt, load 0.04–0.27): working set 676 MB, private resident 632 MB, committed 680 MB, PSS 647 MB, down from 907, 863, 907 and 878 MB on main.

**RAM after 20 chats: 584 MB on the morning of 2026-12-05, about 820 MB since. Not a code regression.**
- **#253's own build measures the same as main now.** On 2026-12-06 (02:49–02:59 UTC, linuxlt load 0.03–0.27), main `2d60c6ff` (#253 merged) and main `f3636a19` alternated launch by launch with the morning's suite (`teams,chats20`), the same 20 chat ids and the same profile (`spatest`).
  - #253's build: 807, 793 and 853 MB PSS (median 807).
  - Main: 840, 814 and 810 MB (median 814).
  - Three more launches of main alone, just before (02:43–02:47): 812–844 MB.
  - So nothing merged between `2d60c6ff` and `f3636a19` raised it, and there's nothing to bisect.
- **Where the extra memory is:** almost all of it comes from opening `OST group test`.
  - Opening only that chat leaves OST at 801–826 MB PSS (4 launches).
  - Opening only the 1:1 with OST Test 2 leaves it at 570–576 MB.
  - Opening only the 18 `OST perf chat` chats leaves it at 566 MB, the same as idle.
  - After `OST group test`, six blocks of 39–64 MB hold about 335 MB, against one 48 MB block after the 1:1. These are glibc malloc arenas, not mapped pictures.
  - glibc's own counters (`malloc_stats` through gdb) show them live, not free space: a worker thread's arena holds 152 MB in use of 176 MB, and the main arena 306 of 340 MB. 40 s later, after OST's idle trim, PSS was 751 MB.
- **What held it (TASK-0575): the app catalog, downloaded for bots' pictures.**
  - The chat has messages from two bots. Each bot's picture asks `app_for_bot` for the bot's app, and that searched the middle tier's whole app catalog (`definitionsv2`: 4229 definitions in this tenant, many pages).
  - The catalog was kept for the session as JSON values, and every picture asked while it downloaded started a download and a copy of its own.
  - heaptrack, attached just before the chat opened, with OST killed (SIGKILL) 20 s later: 168 MB still live from the open, 151 MB of it under `app_details::catalog` ← `app_for_bot` ← `photo_for` (the pages' JSON values and their copies). The next site was 2 MB of the timeline's compiled QML.
- **Why it varied by launch:** when the downloads ran, against when the sample was taken.
  - PSS every 2 s after the open (main `c5d9b390`, 3 launches): it rose by 220–260 MB within 4–6 s in two launches, and by 330 MB only between 6 and 12 s in the third. A sample 6 s after the open caught anywhere from part of it to all of it.
  - The plateau differed too (865–905 MB): the copies were built on different worker threads' arenas, and freed copies left free memory that only the idle trim returned. With one arena (`OST_MALLOC_DEFAULTS=1 MALLOC_ARENA_MAX=1`, a diagnostic only) the plateau was 828–829 MB.
  - After the idle trim (about 30 s after the open) every launch settled at 809–818 MB: the kept catalog.
  - The morning's 584 MB fits a launch where the catalog hadn't downloaded yet when RAM was sampled.
- **The fix (TASK-0575):**
  - Bots' apps come from a bot-to-app map, read straight from the catalog's pages into the four fields it needs (about 0.8 MB for 2127 bots). One download serves every caller at once, and the map is kept for the session.
  - The full catalog (the store's More like this, App permissions, the compose bar's apps) is still kept once asked for, but callers at the same time share one download. The link-app index is built page by page and doesn't keep it.
  - GIFs and stickers play from OST's disk cache with AnimatedImage's frame cache off. They still animate and loop; once played, the 5 in this chat used to keep 155 MB of decoded frames, and now keep 1 MB (PerfTest `gifs`).
- **After the fix** (alternating launches, linuxlt load 0.04–0.30, n=5 each; fix build `b75cd660` on main `c5d9b390`; the same code is `ec259c2b` after the rebase):
  - `OST group test` alone, 6 s after it shows: 649 MB PSS (647–655), against 882 MB (829–900) on main. The 1:1 alone measures 633–636 MB on both builds, so this chat now holds about 15 MB more than it.
  - RAM after the 20 chats: 647 MB PSS (642–651), against 878 MB (856–896) on main. The spread fell from 40 MB to 10 MB.
  - heaptrack, as above: 11 MB live from the open, 0.8 MB of it the bot map.
  - Raw runs: `docs/perf/results/2026-12-06-task0575/`.

**`receive_latency`, ping by ping** (one sender, 18 pings, 21:40–21:52 UTC; OST's time is on the sender's own machine):

| Session | OST faster on | OST − Teams per ping (ms) |
|---|---|---|
| 1 (21:40) | 4 of 6 | −375, −181, −241, +352, +142, −133 |
| 2 (21:44) | 5 of 6 | +416, −375, −147, −282, −155, −264 |
| 3 (21:49) | 6 of 6 | −169, −372, −62, −152, −146, −250 |

- OST was faster on 15 of the 18 pings, by a median 162 ms. The three it lost were by 142–416 ms.
- **Clock error:** Teams' times put testpc1's page clock and linuxlt's clock on this laptop's clock. The laptop-to-linuxlt offset moved by 95–232 ms within each session; this morning it moved by at most 2 ms.
  - The runner uses the mean of the before and after offsets, so the error is up to about half that: 116, 74 and 47 ms for the three sessions.
  - Every one of OST's 15 wins is larger than its session's error.
- Pings deleted afterwards as OST Test 2 (`--delete-test-messages`, 18 of 18).
- `ost-receive-nopings.jsonl` is a first session in which no ping was sent: the chat id was passed with its quotes. It has no receive numbers.

### The speed row OST lost: `open_thread`, fixed by #260

| | OST | Teams desktop |
|---|---|---|
| Scoreboard, main `6685bdc4` (19:0x UTC) | 527 ms (p90 530; 483–530) n=5, load 0.00–0.30 | 398 ms (p90 644; 378–644) n=5, CPU 2.3–6.7% |
| A/B, 20:33–20:38 UTC, alternating launches: before (`6685bdc4`) | 514 ms (p90 531; 496–531) n=5, load 0.15–0.77 | |
| A/B: after (#260 at `fccbfd54`, on main `950dec4d`) | **211 ms** (p90 222; 203–222) n=5, load 0.34–0.61 | |
| **Main `42cf9547` with #260 merged** (21:57–22:01 UTC) | **221 ms** (p90 227; 203–227) n=5, load 0.11–0.32 | 398 ms (above) |

**OST now wins by 177 ms (−44%).**

**Cause.** A qmlprofiler trace of the cold open showed 328 ms of GUI-thread QML in `openPostView` before the thread's first frame:
- 121 ms built the web views of the Loop components in two of the thread's replies.
- Most of the rest built every row's hover bar: 296 tooltips, 524 shadowed surfaces, 158 popups and 850 icons.

None of this is visible when the thread opens. Bars appear only on hover, and the view opens at the newest reply, far from those Loop cards.

**Fix (#260, TASK-0561):**
- The post's and each reply's hover bar is built the first time it's wanted (hover, its menu or the keyboard), then kept, as the chat's bars already were.
- A Loop component in a timeline builds its web view, asynchronously, once a frame has drawn its card on screen.
- A first version built the web views right after the thread's first frame. They then blocked the GUI thread there, and the open measured about 410 ms (`ab-thread-first-*.jsonl`).
- `--thread-open-test` covers it: it fails on main before #260 (14 bars built at the open) and passes after.
- A real (uinput) pointer showed the bar on hover and kept it while on the bar.

**Main with #260 merged changes nothing else.** The same launches, against the scoreboard build: cold start to chat list 2.21 s (2.22 s); chats 66 and 106 ms (73 and 111 ms); channel 209 ms (224 ms); people search 50 ms (48 ms); message search 473 ms (468 ms); calendar 32 ms (31 ms); OneDrive 136 and 116 ms (148 and 114 ms); scroll back 76 ms (59 ms). Raw runs: `ost-main-42cf9547.jsonl`.

### Regenerating the table

```sh
R=docs/perf/results/2026-12-05-release
tools/perf/release_table.py \
  <(jq -c 'select(.metric!="join_meeting")' $R/ost-cold.jsonl) $R/ost-warm.jsonl \
  <(jq -c 'select(.metric=="join_meeting")' $R/ost-join.jsonl) \
  <(jq -c 'select(.metric=="send_delivered" or .metric=="ram_20chats_mb")' $R/ost-send20.jsonl) \
  <(jq -c 'select(.metric|startswith("idle"))' $R/ost-idle.jsonl) \
  <(jq -c 'select(.metric=="receive_latency")' $R/ost-receive.jsonl) \
  $R/sizes.jsonl $R/teams.jsonl
# The RAM table in every unit (its second table), from the committed-memory batch:
tools/perf/release_table.py \
  <(jq -c 'select(.metric=="ram_20chats_mb")' $R/ost-mem2-send20.jsonl) \
  <(jq -c 'select(.metric|startswith("idle"))' $R/ost-mem2-idle.jsonl) \
  <(jq -c 'select(.metric|test("_mb$|idle_cpu"))' $R/teams.jsonl)
```

What is in each file, and what's left out of the table:
- **OST,** every line tagged with its build:
  - `ost-cold.jsonl`: the 5 cold launches of the full suite. Its `join_meeting` is Friday's past meeting, so it's left out (see `join_meeting`).
  - `ost-warm.jsonl`: the 5 warm launches. Their chat opens aren't scoreboard rows.
  - `ost-join.jsonl`: the 5 joins of today's meeting.
  - `ost-send20.jsonl`: 5 launches of `send,chats20`.
  - `ost-idle.jsonl`: 5 launches of `idle`.
  - `ost-receive.jsonl`: 3 sessions.
  - `ost-main-42cf9547.jsonl`: the rerun on main after #260.
  - `ost-mem2-send20.jsonl`, `ost-mem2-idle.jsonl`: the committed-memory batch on main `f3636a19` (2026-12-06), the RAM table's source.
  - `ost-mem2-teams20-main.jsonl`, `ab-ram20-pr253.jsonl`, `ab-ram20-main.jsonl`: the RAM-after-20-chats comparison with #253's build (below the RAM table).
  - `ost-mem-send20.jsonl`, `ost-mem-idle.jsonl`: the memory batch on main `42cf9547`. Its `mem.accountable` is the accountable mappings; it was first recorded as `committed` and renamed (Codex's second finding). In the first batch's files (`ost-send20.jsonl`, `ost-idle.jsonl`), `mem.anon` is Anonymous + Swap; it was first recorded as `committed` and renamed.
  - `ab-thread-*.jsonl`: the A/B runs.
  - TASK-0575's before/after runs are in `../2026-12-06-task0575/`: `chats20-main-c5d9b390.jsonl` and `chats20-fix-b75cd660.jsonl` (`chats20`, cold), `single-chat.jsonl` (one chat alone, 6 s after it shows), `pss-curves.txt` (PSS every 2 s after the open) and `gifs-check.txt` (PerfTest `gifs`).
- **Teams:** `teams.jsonl`, every Teams desktop run, including the 5 `join_meeting` attempts on Friday's past meeting, which found no Join button and have no time. `teams-calendar-saturday-trial.jsonl` is the trial that found Saturday outside the work week.
- **Sizes:**
  - `sizes.jsonl` holds OST's packages from the reproducible-build run `47551407301` of main `6685bdc4`:
    - the `.deb`: 47,907,074 bytes to download, Installed-Size 183,553 KiB;
    - the AppImage: 256,883,192 bytes.
  - Teams' sizes are in `teams.jsonl`:
    - the MSIX `teamsbootstrapper` downloads: 274.2 MB;
    - the MSTeams package folder: 372.5 MB, without the shared WebView2 runtime.
  - The `.deb`'s sizes leave out the Qt 6, QtWebEngine and FFmpeg packages it depends on. With them, on a bare Ubuntu 26.04, it downloads 312 MB and uses 1069 MB of disk (measured this morning, `../2026-12-05/sizes.jsonl`).
  - The AppImage brings its own Qt and runs in place from its one file, 753 MB unpacked (this morning).

## Scoreboard

**Baseline of 2026-12-03:**
- OST release harness build of main `ccfd737f`, before #171 and #182. The `idle`, `send` and `chats20` rows used the same main plus this branch's harness changes, so the same app code.
- Teams desktop 26334.1702.5446.5646 on testpc1.
- Teams web in Chrome 156 on linuxlt.
- Raw runs: `docs/perf/results/2026-12-03/` (one JSON line per run, each with its load).
- Table: `tools/perf/summarize.py docs/perf/results/2026-12-03/*.jsonl`.

| Metric | OST median (p90) | Teams desktop median (p90) | Teams web median (p90) | Winner | OST gap |
|---|---|---|---|---|---|
| `startup_cold_chatlist` | 30.48 s (30.48 s) n=1 | 9.57 s (12.35 s) n=8 † | 18.01 s (22.05 s) n=5 † | Teams desktop | +20.91 s (+219%) |
| `startup_cold_interactive` | 33.78 s (33.78 s) n=1 | 11.13 s (14.04 s) n=8 † | 20.29 s (25.50 s) n=5 † | Teams desktop | +22.65 s (+203%) |
| `startup_warm_chatlist` | 29.45 s (30.53 s) n=4 | 9.64 s (11.18 s) n=10 † | 5.26 s (5.61 s) n=5 † | Teams web | +24.18 s (+459%) |
| `startup_warm_interactive` | 32.46 s (33.25 s) n=4 | 11.18 s (12.71 s) n=10 † | 6.25 s (6.52 s) n=5 † | Teams web | +26.21 s (+419%) |
| `chatlist_scroll_p50` | 17 ms (17 ms) n=5 † | 26 ms (31 ms) n=5 † | 33 ms (50 ms) n=5 | OST | −9 ms (−35%) |
| `chatlist_scroll_p90` | 19 ms (20 ms) n=5 † | 31 ms (32 ms) n=5 † | 50 ms (67 ms) n=5 | OST | −12 ms (−39%) |
| `chatlist_scroll_jank` | 1.7% (2.5%) n=5 † | 55.6% (87.5%) n=5 † | 80.0% (83.3%) n=5 | OST | −53.9% (−97%) |
| `open_chat_1to1` | 1.39 s (2.32 s) n=5 † | 626 ms (10.01 s) n=5 † | 532 ms (972 ms) n=5 | Teams web | +857 ms (+161%) |
| `open_chat_group` | 1.79 s (2.39 s) n=5 † | 1.02 s (1.79 s) n=5 † | 636 ms (715 ms) n=5 | Teams web | +1.15 s (+181%) |
| `send_delivered` | 623 ms (690 ms) n=5 | 1.07 s (1.31 s) n=5 † | 2.66 s (3.32 s) n=5 | OST | −446 ms (−42%) |
| `receive_latency` | 4.48 s (5.05 s) n=6 † | – | – | – | – |
| `switch_teams` | – | 638 ms (723 ms) n=5 † | 2.10 s (2.60 s) n=5 | Teams desktop | – |
| `open_channel` | 3.00 s (3.94 s) n=5 † | 409 ms (850 ms) n=5 † | 342 ms (784 ms) n=5 | Teams web | +2.66 s (+777%) |
| `open_thread` | 2.46 s (3.13 s) n=5 † | 758 ms (1.09 s) n=5 † | 390 ms (483 ms) n=5 | Teams web | +2.08 s (+532%) |
| `search_people` | 847 ms (2.19 s) n=5 † | 517 ms (648 ms) n=5 † | 460 ms (550 ms) n=5 | Teams web | +387 ms (+84%) |
| `search_messages` | 765 ms (798 ms) n=5 † | 868 ms (971 ms) n=5 † | 661 ms (773 ms) n=5 | Teams web | +104 ms (+16%) |
| `calendar_week` | 171 ms (251 ms) n=5 † | 370 ms (1.33 s) n=5 † | 258 ms (297 ms) n=5 | OST | −87 ms (−34%) |
| `join_meeting` | 4.07 s (8.82 s) n=5 † | 1.56 s (12.11 s) n=5 † | 3.22 s (4.08 s) n=5 | Teams desktop | +2.52 s (+162%) |
| `call_connect` | 15.01 s (17.26 s) n=6 † | 6.07 s (6.47 s) n=5 † | 9.27 s (10.26 s) n=5 | Teams desktop | +8.95 s (+147%) |
| `onedrive_root` | 1.72 s (1.90 s) n=4 | 516 ms (546 ms) n=5 † | 591 ms (1.36 s) n=5 | Teams desktop | +1.20 s (+233%) |
| `onedrive_folder300` | 2.57 s (3.50 s) n=4 | 631 ms (753 ms) n=5 † | 1.08 s (1.16 s) n=5 | Teams desktop | +1.94 s (+307%) |
| `idle_ram_mb` | 2542 MB (2542 MB) n=1 † | 734 MB (740 MB) n=5 † | 1590 MB (1596 MB) n=4 † | Teams desktop | +1808 MB (+246%) |
| `idle_cpu_pct` | 2.3% (2.3%) n=1 † | 1.4% (5.4%) n=5 † | 2.8% (3.9%) n=4 † | Teams desktop | +0.9% (+62%) |
| `ram_20chats_mb` | 2558 MB (2558 MB) n=1 | 1139 MB (1243 MB) n=5 † | 2131 MB (2163 MB) n=5 † | Teams desktop | +1418 MB (+124%) |
| `call_cpu_pct` | 31.5% (42.4%) n=6 † | 26.4% (31.2%) n=5 † | 50.5% (64.5%) n=5 † | Teams desktop | +5.1% (+19%) |
| `install_mb` (.deb) | 179 MB (179 MB) n=1 | 372 MB (372 MB) n=1 | – | OST | −193 MB (−52%) |
| `install_mb` (AppImage) | 245 MB (245 MB) n=1 | 372 MB (372 MB) n=1 | – | OST | −127 MB (−34%) |
| `download_mb` (.deb) | 45 MB (45 MB) n=1 | 274 MB (274 MB) n=1 | – | OST | −229 MB (−83%) |
| `download_mb` (AppImage) | 245 MB (245 MB) n=1 | 274 MB (274 MB) n=1 | – | OST | −29 MB (−11%) |
| `first_frame` | 20.61 s (22.50 s) n=5 | – | – | – | – |
| `qml_ready` | 19.67 s (21.42 s) n=5 | – | – | – | – |
| `scrollback_all` | 696 ms (696 ms) n=1 † | 2.33 s (2.35 s) n=5 † | 2.28 s (2.78 s) n=5 † | OST | −1.58 s (−69%) |

How to read it:
- Each cell is the median, then the p90 in brackets, then the number of runs. Lower is better.
- "Gap" is OST minus the faster Teams client.
- **† means every run in the cell was taken on a loaded machine.** Neither machine was quiet enough to meet the load rule all day: linuxlt's load was 4–19 (other agents' builds and OST runs), and testpc1's CPU was 23–100% (WSL builds). A cell uses clean runs wherever a client has any, and loaded runs only where it has none.
- **OST's loaded runs:** the cold batch ran at load 6–8, and the receive and call run at 13.9.
- **Teams' loaded runs:** Teams web's first pass ran at load 7–9. Every Teams desktop batch was loaded; its startup ran during a WSL build at 85–97% CPU. Two cold starts taken at 30–48% CPU came out at 5.3 s and 6.2 s to the chat list.
- **Use the gaps as orders of magnitude, not as exact numbers.** Both sides lose about the same to load: Teams web's interaction metrics were 1.5–3x slower in its loaded pass than in its clean one.

Environment:

| | OST | Teams desktop | Teams web |
|---|---|---|---|
| Machine | linuxlt: Core i7-10510U (4 cores, 8 threads), 31 GB, Ubuntu 26.04, kernel 7.0, KDE Plasma Wayland, 1920x1080 | testpc1: Core i5-10500T (6 cores, 12 threads), 16 GB, Windows 11 Pro 26200, 1024x768 (window 1024x720). WSL holds 12 GB, so free RAM was often under 1.5 GB. | linuxlt, as OST |
| Client | `ost-desktop` 0.4.2 release + `test-harness`, Qt 6.10.2, profile `spatest` (ost-test1) | new Teams 26334.1702.5446.5646, WebView2 158 | Chrome 156.0.8078.79, its own profile, window 1600x1000, https://teams.cloud.microsoft |
| Driven by | `tools/perf/ost_bench.py` (PerfTest.qml) | `tools/perf/teams_desktop.sh` + `teams_cdp.mjs` (WebView2 DevTools) | `tools/perf/teams_web.sh` + `teams_cdp.mjs` |

Not measured, or measured differently:
- **`scrollback_200`:** no ost-test1 chat has 200 messages. The 1:1 with OST Test 2 had its history removed in November and holds 55. Teams' `scrollback_all` times scrolling back to that chat's first message. OST loads all 55 with the chat (its first page is 200 messages), so its scroll back costs no request: one run took 0.70 s, at load 18.
- **`switch_teams`:** both clients show channels inside Chat in this tenant (the unified view). Teams' number here times Calendar → Chat until the "Teams and channels" section is laid out. OST's harness measured the Teams app only in the separate-view layout, so it logged "n/a unified". Since 2026-12-05 the metric is choosing a team until its channels are shown, on both clients: see "Rerun: receive latency, switching teams and RAM after 20 chats".
- **`receive_latency`:** OST only, and loaded (load 13.9). Teams' side wasn't measured. Both are measured since 2026-12-05 (same rerun).
- **`ram_20chats_mb`:** each client opened the first 20 chats in its own list, and Teams desktop found only 18 chats with messages. Since 2026-12-05 both open the same 20 chats (same rerun).
- **`call_cpu_pct`:**
  - The echo bot hangs up after about 25 s, so CPU is averaged over 15 s (OST) or 20 s (Teams), starting 2–3 s after connect.
  - Neither PC uses a real camera: Teams desktop has none on testpc1, Teams web used Chrome's fake devices, and OST's camera stays off.
  - OST on linuxlt used the real microphone, which linuxlt allows.
- **`install_mb`, `download_mb`** (remeasured 2026-12-05 after TASK-0550, from the main build in PR #249's reproducible-build run; MB here are 2^20 bytes, as on Teams' side; raw lines in `docs/perf/results/2026-12-05/sizes.jsonl`):
  - **.deb** (Ubuntu 26.04): 45 MB to download, 179 MB installed (dpkg's Installed-Size). Both leave out the distribution's Qt 6, QtWebEngine and FFmpeg packages it depends on. On a bare `ubuntu:26.04` container, installing it with its dependencies downloads 312 MB and uses 1069 MB of disk, more than Teams. On a desktop that already has Qt 6 (KDE Plasma) most of that is already installed.
  - **AppImage** (self-contained, any distribution): 245 MB to download. It runs in place from that one file, so it also takes 245 MB on disk. Unpacked (the tarball's install script, or `--appimage-extract`), it takes 753 MB.
  - Before TASK-0550 the AppImage was 277 MB (0.4.2), bigger than Teams' 274 MB. It now leaves out Qt parts OST never loads (QtTest, three unused Controls styles, five unused QML modules, the NMEA position plugin and Chromium's DevTools front end: 21 MB unpacked, while main's own binary grew by about 5 MB since 0.4.2). It also uses zstd level 22 with 1 MiB blocks instead of level 15 with 128 KiB, which saves most of the 32 MB. The AppImage runtime reads only zlib and zstd. Reading the five largest files through the mounted image took the same time as before (about 1.0 s for both, linuxlt at load 2–3).
  - Teams' installed size leaves out the shared WebView2 runtime.
- **`chatlist_scroll_*`:** the chat lists are only about 830–920 px taller than their viewports, so each run covers few frames. OST scrolled 5 times, Teams once.
- **OST under WSL on testpc1:** not run. testpc1 was building all day, and WSLg's software rendering would only add a handicap. The linuxlt rows are the OST numbers.

### Rows that need a rerun after in-flight work

| PR / task | Changes | Rows |
|---|---|---|
| #171 TASK-0455 chat list speed (merged after this baseline) | names and presence batching, one chat-list parse, no wait on the sign-in renewal | `startup_*`, `chatlist_scroll_*`, `ram_*` |
| #182 TASK-0457 conversation open speed (merged) | one request round per open | `open_chat_*`, `open_channel`, `open_thread` and the searches: rerun below. `scrollback_*`, `send_delivered`: not yet |
| TASK-0470 OneDrive speed (in progress) | OneDrive loading | `onedrive_root`, `onedrive_folder300` |
| #173 TASK-0468 caching and downloads (open) | follows Graph's nextLink | `onedrive_folder300`: OST lists only the first 200 of the 300 items today |
| #176 TASK-0467 Trouter lifecycle (open) | the push channel | `receive_latency` |
| #178 TASK-0473 call lifecycle (open) | call setup | `call_connect`, `join_meeting` |

Rerun with `tools/perf/README.md`'s commands once they merge.

### Rerun: opening conversations and search (2026-12-03 afternoon, TASK-0493 to TASK-0496)

The six interaction rows OST lost, measured again on main after #171, #182, #187 and #189, then with the fixes of TASK-0493 to TASK-0496.

| Metric | OST before | OST after | Teams desktop | Teams web | Winner |
|---|---|---|---|---|---|
| `open_chat_1to1` | 531 ms (2.02 s) | **272 ms** (304 ms) | 626 ms (704 ms) | 462 ms (581 ms) | OST, −190 ms (−41%) |
| `open_chat_group` | 609 ms (1.00 s) | **119 ms** (126 ms) | 551 ms (822 ms) | 444 ms (558 ms) | OST, −325 ms (−73%) |
| `open_channel` | 962 ms (1.24 s) | **206 ms** (238 ms) | 368 ms (668 ms) | 395 ms (478 ms) | OST, −162 ms (−44%) |
| `open_thread` | 1.25 s (1.37 s) | **333 ms** (423 ms) | 394 ms (416 ms) | 449 ms (667 ms) | OST, −61 ms (−15%) |
| `search_people` | 463 ms (640 ms) | **50 ms** (52 ms) | 529 ms (717 ms) | 472 ms (713 ms) | OST, −422 ms (−89%) |
| `search_messages` | 707 ms (7.46 s) | **499 ms** (635 ms) | 583 ms (731 ms) | 740 ms (1.21 s) | OST, −84 ms (−14%) |

How it was measured:
- Each cell is the median of 5 runs, then the p90 (the slowest run).
- **OST before** is main `1beddc40` (release + `test-harness`). **OST after** is this branch.
- Each OST run is a cold launch (page cache dropped) on linuxlt as ost-test1 (`spatest`), with `--perf-suite=chats,channel,thread,search`.
- Before and after ran in alternation, one launch each, so both saw the same load. linuxlt's 1-minute load was 0.45–0.99 (batch `ab3`, 12:25 UTC), under the 1.5 limit.
- The after build had one unmeasured launch first. It filled the new timeline cache, as any earlier session of a returning user does. Teams' own caches were warm too.
- **Teams desktop:** testpc1, Windows 11, 5 runs per metric at 18–24% CPU, 09:57–10:07 UTC.
- **Teams web:** Chrome on linuxlt, 5 runs per metric at load 1.0–2.3, 11:05 UTC. The same day it was 0.44–1.2 s at load 2–8, and 0.8–2.3 s at load 11–17.
- **`search_messages`:** the search itself is one Substrate query (`searchservice/api/v2/query`, 470–670 ms), the same one Teams sends.
- **Two more A/B batches agree** (same before and after builds, except where noted):

  | Metric | `ab1`, load 1.1–2.6: main → branch | `ab2`, load 2.3–8.6: main → branch |
  |---|---|---|
  | `open_chat_1to1` | 690 → 203 ms | 811 → 266 ms |
  | `open_chat_group` | 757 → 165 ms | 825 → 318 ms |
  | `open_channel` | 1.07 s → 234 ms | 1.05 s → 510 ms |
  | `open_thread` | 1.44 s → 339 ms | 1.28 s → 732 ms |
  | `search_people` | 511 → 51 ms | 576 → 122 ms |
  | `search_messages` | 753 → 688 ms (built before the search request moved ahead of the view switch) | 651 → 567 ms |
- Raw runs, each with its load: `docs/perf/results/2026-12-03-opens/`.

The behaviour harnesses gave the same results before and after:
- `--open-perf` with `--open-perf-keyed --open-perf-own`: delegates kept, the reaction shown and the scrolled view kept, your message sent, edited and deleted, and the "Last read" line in view.
- `--post-view-test`: the post view and its pop-out.
- `--search-test=ost te`: the same suggestions. Only the service's order of two files differed.
- `--search-steps=focus|type:perf|enter|esc`: the same states.

### Rerun after TASK-0491, TASK-0492 and TASK-0505: start-up, memory and idle CPU (2026-12-03, evening)

**Builds and runs:**
- **Before** is main `294dd1b9`, which already has #171, #185, #189 and #190.
- **After** is #203.
- Both are release + `test-harness` builds.
- They ran on linuxlt, profile `spatest` (ost-test1), with linuxlt's build lock held for the start-up and RAM batches.
- **Start-up:** the two builds alternated run by run, 5 runs each.
- **RAM after 20 chats:** 5 runs each.
- **Idle:** 5 runs each, from the first pass (below). The two builds idled side by side; an idle app's own CPU and RAM aren't changed by another idle app.
- **The first pass** used an earlier build of #203 that still made the sign-in view (with its web view) at start, alternating with the same main. Its idle rows are in the table; the final build only makes less at start. The rest of that pass agrees with the table: cold 8.05 s → 2.18 s, warm 15.4 s → 1.70 s, 20 chats 1206 → 1040 MB.
- **The final build's own idle runs were dropped:** they ran during its start-up batch, and the batch's other ost-test1 instances sent it pushes.

**Teams desktop:** 26334 on testpc1, the same day.
- Startup ran at 19–75% CPU, because WSL builds were running.
- Idle was measured in two passes.
- Every Teams cell is loaded (†).

**Raw runs:** `docs/perf/results/2026-12-03-evening/`.

| Metric | OST before | OST after | Teams desktop | Winner |
|---|---|---|---|---|
| `startup_cold_chatlist` | 8.24 s (11.52 s) n=5 | 1.99 s (2.04 s) n=5 | 6.11 s (8.67 s) n=5 † | OST |
| `startup_cold_interactive` | 8.27 s (11.59 s) n=5 | 2.06 s (2.11 s) n=5 | 7.06 s (9.84 s) n=5 † | OST |
| `startup_warm_chatlist` | 12.88 s (18.09 s) n=5 | 1.56 s (1.60 s) n=5 | 8.19 s (14.58 s) n=5 † | OST |
| `startup_warm_interactive` | 12.93 s (18.16 s) n=5 | 1.62 s (1.66 s) n=5 | 9.21 s (15.49 s) n=5 † | OST |
| `qml_ready (cold)` | 4.21 s (4.24 s) n=5 | 1.57 s (1.64 s) n=5 | – | – |
| `first_frame (cold)` | 4.55 s (4.58 s) n=5 | 1.86 s (1.92 s) n=5 | – | – |
| `qml_ready (warm)` | 3.62 s (3.69 s) n=5 | 1.23 s (1.25 s) n=5 | – | – |
| `first_frame (warm)` | 3.88 s (3.96 s) n=5 | 1.45 s (1.47 s) n=5 | – | – |
| `idle_ram_mb` | 889 MB (1140 MB) n=5 | 667 MB (683 MB) n=5 | 232 MB (759 MB) n=10 † | Teams desktop |
| `ram_20chats_mb` | 1206 MB (1269 MB) n=5 | 1081 MB (1096 MB) n=5 | 1139 MB (1243 MB) n=5 † (baseline) | OST |
| `idle_cpu_pct` | 1.24% (2.06%) n=5 | 0.13% (0.42%) n=5 | 2.20% (10.93%) n=10 † | OST |

Loads (linuxlt 1-minute load average): before cold 0.2–0.3, warm 0.2–0.6, 20 chats 0.3–0.9, idle 0.1–7.1; after cold 0.2–0.4, warm 0.1–0.4, 20 chats 0.1–0.5, idle 0.2–6.2.

How the numbers moved, and why:
- **Start-up: from 8.2 s (cold) and 12.9 s (warm) to the chat list, down to 2.0 s and 1.6 s.** Teams desktop takes 6.1 s and 8.2 s.
  - **Main.qml is made in 1.6 s instead of 4.2 s** (`qml_ready`, cold), which meets TASK-0491's 3 s goal. The qmlprofiler of main showed creation of views nobody sees at start: SettingsView (236 ms), CalendarView and its MeetingForm (209 ms), the two PostThreads (184 ms), the call window (112 ms), the sign-in web view (90 ms), NewChat, ManageTeam, ManageChannel and the Store; and in every conversation view, 14 message popups and 4 attach pickers. They are now made on first use (`LazyView` in Main.qml, `<name>Now()` in MessageHost and CloudAttach). The call and pre-join windows and Calendar are made in the background 3 s after the chat list is in, so a call, a join and Calendar still open at once.
  - **The chat list shows right after the first frame** (0.1 s later). The list kept from the last run (`chat-list.json`, the same account only) shows until the service's list replaces it, as Teams shows its cached list. Before, the list came 3–14 s after the first frame: 13 conversation pages, then about 30 group-chat member reads, 4 at a time (60 `threads/…` requests in a warm run, about 5 s; the after build made none). Those members and their names are now kept by roster version (`chat-names.json`), so a start whose rosters haven't changed makes none of those reads.
  - **"Interactive" equals "chat list" for OST** because no chat is open at start in these runs (`open_at_start 0`). For Teams, it includes the chat it reopens.
- **Idle CPU:**
  - **Most of OST's old idle number was the benchmark itself.** PerfTest's 10 ms wait poll ran for the whole 10-minute idle measurement, 100 wake-ups a second plus the JS garbage collection they caused. Its pauses are now one-shot timers.
  - **The app's own idle cost was the account hub,** which re-read and re-parsed every account's files every 5 s (about 40 ms of GUI thread each time, with other accounts on the device). The account list did the same every 10 s. Both now read only when those files change.
  - **What's left at idle:** Calendar's 30 s clock, presence and chat pushes, and QtWebEngine's helpers.
- **Idle RAM and RAM after 20 chats:**
  - The baseline's 2.5 GB was gone before this work: #189 and #190 had made menus, pickers and secondary conversations lazy and closed leaks.
  - The views and popups made on first use, and the media players now made on their first sound (a media player opens the media backend and its file when it's made), take the rest off the start.
  - On linuxlt, ost-desktop's heap at idle is mostly QML objects and decoded pictures (heaptrack: 278 MB and 114 MB at 150 s, before).
- **Idle RAM: still a loss on this metric, and why.** Teams desktop's idle number is its private working set, and Windows trims that. Over the two idle passes it swung between 130 and 760 MB (median 232 MB) while its private bytes, the memory it holds, stayed at 1.2–1.3 GB. Windows and Teams trim an idle app's working set (testpc1's WSL held 12 GB). OST's number is PSS (resident memory). Linux doesn't trim a running app's resident set, so the two aren't the same kind of number:
  - Against Teams' untrimmed working set (630–760 MB in pass 2) and the baseline's 734 MB, OST's 667 MB is about level.
  - Against what Teams holds (private bytes, 1.2–1.3 GB), OST's anonymous memory (about 430 MB in ost-desktop, plus about 60 MB in its QtWebEngine helpers) is under half.
  - Getting under a trimmed 230 MB would take OST paging its own heap out. That isn't a saving, so it isn't done. TASK-0492's first criterion stays open until the metric compares like with like (private memory on both sides).
  - The sample now logs Teams' private bytes too.
- **Teams' RAM after 20 chats wasn't re-measured.** `teams_cdp.mjs open20` opened only 18 of ost-test1's chats with messages: most rows in the list now show no message nodes in Teams. The cell uses the baseline's 1139 MB (the same Teams version).

What the harness does differently now (see `tools/perf/README.md`):
- A benchmark run (only `--perf-*` flags) doesn't make the harness's ~400 timers. A release build has none of them.
- PERF `chatlist` counts the kept list's rows once they're drawn.
- PERF `lazy_made` lists the views made on first use that exist at that moment: `[]` in every run after the change.

### Rerun after TASK-0515 and TASK-0492 (part 2): message rows and idle memory (2026-12-03, night)

**Builds and runs:**
- **Before** is main `672581a6` (#203 merged) plus the new PerfTest steps; **after** is the TASK-0515/0492 branch. Both are release + `test-harness` builds.
- linuxlt, ost-test1 (`spatest` and the default profile). Loads are given with each batch.
- **Rows and scrolling:** the two builds alternated, 3 launches each, `--perf-suite=switches,convscroll` (PerfTest's new steps; `tools/perf/rows_report.py` reads their logs). Load 0.2–0.6.
- **Idle memory:** the two builds idled side by side for 10 minutes, 3 times (900x900 windows, visible; the two profiles swapped each time), then `tools/perf/mem_breakdown.py`. Load 0.0–0.3. Single runs at 1400x1000 agree: 752 MB PSS before, 631 MB after.
- **Teams desktop:** 26334 on testpc1, signed in since 12:40 that day, sampled at 00:24 and 02:31 UTC (`teams_desktop.ps1 -Action sample`, which now logs the whole working set too). testpc1's CPU was at 18% from builds.
- **Raw runs:** on linuxlt in `~/ost-build-rowmem/runs` (not kept in git; the numbers below are all of them).

**Message rows (TASK-0515):**

| Metric | Before | After |
|---|---|---|
| One message row (delegate) made, ms (ost_perf, 3 x 51 switches, 1617 rows) | 5.77 overall; median switch 6.83, p90 7.36 | 2.13 overall; median switch 1.93, p90 3.50 |
| A switch's rows made (14 rows, median) | 70 ms | 22 ms |
| From the rows to their first frame (median) | 19 ms | 11 ms |
| Chat switch to its messages shown (`switch_p50` / p90, 50 a launch) | 124 / 159–163 ms | 81 / 101–105 ms |
| Scrolling the 1:1 with OST Test 2 (55 messages, 10 passes at 4 px/ms): p50 / p90 / p99 frame | 17 / 20 / 26–27 ms | 17 / 20 / 23 ms |
| Frames over 25 ms while scrolling | 1.0–1.8% | 0.3–0.4% |

Why a row cost 6 ms, and what changed:
- **A row made every part a message can have, then hid most of them.** qmlprofiler of 20 switches (`OST_QML_DEBUG=1`, `tools/perf/qtd_summary.py`) showed per row: MessageStatusIcons twice, each with two ToolTips (popups) on shadowed FluentSurfaces; a QuoteCard with two RectangularShadow effects; the suggested-actions row, the agent statements and command cards (each read ECS settings; OdslCards parsed the people-names JSON once a row); two avatars (the sender's and the thread line's); the selection layer, the see-more box and about 15 FluentIcons that each rendered their SVG.
- **Now a row makes what it shows.** Each of those parts is made by a Loader only for rows that show it, the tooltips on hover. The delegate's own QML time over the 20 switches fell from 575 to 270 ms. Most of what is left is the message text itself: its TextEdit and rich-text binding, about 0.35 ms a row.
- **Behaviour is the same.** Captures of the 1:1 and group chats, light and dark, two launches of each build: every before/after pair matches within the noise between two launches of the same build (presence badges, the pointer's hover bar). The conversation harnesses (`--open-perf` with `--open-perf-keyed --open-perf-own`, `--find-test`, `--kb-dialog-test`, `--menu-keys-test`, `--calendar-test`) print the same lines with both builds.

**Idle memory (TASK-0492), medians of the 3 side-by-side runs, MB:**

| | OST before | OST after | Teams desktop |
|---|---|---|---|
| Processes | ost-desktop, 2 zygotes, 2 renderers | ost-desktop, 2 zygotes | ms-teams x2, WebView2 x8 |
| Resident, shared pages included (RSS; Teams: working set) | 1069 | 892 | 210–304 |
| PSS (Teams: n/a) | 704 | 628 | – |
| Private resident (USS; Teams: private working set) | 583 | 553 | 110–162 |
| Private, committed (anonymous + swap; Teams: private bytes) | 495 | 446 | 988–999 |

Where OST's idle memory goes (after, ost-desktop at 10 min, one run): the malloc heap 255 MB (`[heap]`) and other anonymous mappings 107 MB; the binary's pages 108 MB and Qt WebEngine's library 32 MB (file-backed, clean); the QML JS heap 33 MB; the two WebEngine zygotes 29 MB PSS together. heaptrack (an idle run killed at 6 min) counts 161 MB of live heap allocations: mostly QML objects and bindings, compiled QML units, and 23 MB of decoded pictures. The rest of the heap is free space glibc can't return, because live blocks sit in the same pages: `malloc_trim` at 10 minutes returns only 10–20 MB.

What was freed:
- **The web pages nobody sees (their two renderers held 68 MB PSS, 160 MB RSS).** Every start made the sign-in view, web page included, before the backend had read the stored credentials (its LazyView saw "not signed in" for a moment); it now waits for the start. The silent renewal's web view was kept after each renewal; it now closes 5 s after the renewal ends. With neither, no renderer process runs at idle. The shared web profile is made when the first view takes it.
- **glibc's free pages and arenas (about 30 MB).** Large blocks (256 KB and up: decoded pictures, network buffers, message pages) are always mapped on their own, so freeing one returns it; at most 4 arenas instead of 8 a core. 30 s after the start or the last switch, and when the window is hidden or minimized, the JS heap is collected and the free pages are returned (`malloc_trim`, off the GUI thread; `OST_MALLOC_DEFAULTS=1` turns the limits off for comparison).
- **Smaller rows:** fewer objects alive for the open conversation (above).

How it compares with Teams:
- **Teams' working set is trimmed; its committed memory isn't.** After hours idle, Windows has trimmed Teams to 110–160 MB of private working set while it holds 990 MB of private bytes. Linux doesn't trim a running app's resident set, so OST's resident numbers stay at what it uses.
- **Like with like, committed private memory:** OST holds 446 MB, under half of Teams' 990 MB. OST's whole resident set (892 MB, its shared libraries included) is also below what Teams holds privately.
- **On the scoreboard's metric (PSS against Teams' private working set) OST still loses:** 628 MB against 110–160 MB here, 232 MB in the evening rerun. The remaining resident memory is the QML objects and heap OST uses, its binary and libraries' code, and Qt WebEngine's zygotes (started by the silent renewal at every start). Matching a trimmed working set would take paging OST's own memory out, which saves nothing. TASK-0492's first criterion stays open until the metric compares committed private memory.

### Rerun after TASK-0492 (part 3) and TASK-0518: no web engine at idle, pictures, the heap (2026-12-04, night)

**Builds and runs:**
- **Before** is main `cb9a3db5` (#213 merged); **after** is the TASK-0492/0518 branch. Both are release + `test-harness` builds.
- **Idle memory, measured as #213 did:** the two builds idled side by side for 10 minutes, 3 times (900x900 windows, visible; ost-test1 in the default profile and `spatest`, swapped each round), then `tools/perf/mem_breakdown.py`. Before each round the branch ran once on its profile if that profile's config lacked the refresh token's end (main's saves drop the new field), as any start after a sign-in records it. linuxlt, load 3.8–7.7 (1-minute averages at the rounds' starts and ends: other agents' builds).
- **Teams desktop:** testpc1, ost-test1, signed in since 12:40 the day before, sampled 6 times between 05:02 and 06:40 UTC with `teams_desktop.ps1 -Action sample`. Two samples saw 31–32% CPU in Teams (another session was using it).

**Idle memory, medians of the 3 rounds (MB; the process tree):**

| | OST before | OST after | Teams desktop |
|---|---|---|---|
| Processes | ost-desktop, 2 zygotes | ost-desktop | ms-teams x2, WebView2 x8 |
| Resident, shared pages included (RSS; Teams: working set) | 909 | 677 | 153–568 (median 273) |
| PSS (Teams: n/a) | 613 | 522 | – |
| Private resident (USS; Teams: private working set) | 559 | 494 | 62–359 (median 136) |
| Private, committed (anonymous + swap; Teams: private bytes) | 454 | 396 | 1132–1154 (median 1143) |

Each round on its own (before → after, RSS / PSS / private / committed): 900 / 602 / 548 / 445 → 677 / 522 / 494 / 388; 1082 / 786 / 733 / 630 → 668 / 514 / 486 / 396 (main's `spatest` round, a larger heap); 909 / 613 / 559 / 454 → 683 / 529 / 502 / 396.

Where it went (ost-desktop's mappings, before → after): `[heap]` 221–227 → 217–221 MB, other anonymous mappings 131–137 → 101–106 MB (pictures and the web engine), libQt6WebEngineCore 24 → 6.5 MB; the binary (108–111 MB) and the QML JS heap (33–43 MB) as before.

What changed:
- **No Qt WebEngine at idle (its two zygotes: 26 MB PSS, 125 MB RSS, 20 MB committed; and 18 MB of libQt6WebEngineCore's pages in ost-desktop).** Every start ran the silent renewal of the browser sign-in in a web view, which started Qt WebEngine and its zygote processes for the session. A single-page app's refresh token lasts 24 hours and redeeming it doesn't extend it, so Teams on the web renews over HTTPS with it and only falls back to its hidden frame when it has ended or Azure AD wants an interaction. OST does the same now: it keeps when the token ends (Azure AD's `refresh_token_expires_in`), renews over HTTPS until an hour before then, and only then, or when a refresh is refused, signs in again silently in the web view; the sign-in page shows only when that needs the user. Making the shared web profile's `WebEngineProfilePrototype` alone started the zygotes too, so it's made by the first view that takes it. Chromium's zygotes stay for the rest of the session once a web page has been opened (they can't be stopped while the web engine may make another page).
- **Pictures nobody sees (20 MB decoded).** A run with every Image logging its decodes found 47 pictures of 200x200 px or more, all in hidden items: empty-state illustrations of views made at start or by the preload, dialogs' artwork, and the share tray's 13 background thumbnails, of which it shows one. Those Images now load their source only while shown.
- **The heap isn't fragmented.** glibc's own counters (`malloc_stats` through gdb) after the 10 minutes: the main arena holds 229–239 MB with 0.1–3 MB free in both builds; all arenas 13–15 MB free of 340–380 MB (4%). #213's "half the heap is free space" came from heaptrack's count of a run stopped with SIGTERM: OST closes its window and frees its QML first, so "leaked" was what survived that teardown. A run killed with SIGKILL counts 319 MB live at 60 s (peak 322 MB). What the heap holds is QML objects, bindings and their captures, the compiled QML type data, and decoded pictures. `ost_mem` debug lines now log the heap in use, its free space and the mapped blocks at each trim.

How it compares with Teams:
- **Committed private memory:** OST 396 MB against Teams' 1143 MB, about a third.
- **OST's whole resident set (677 MB) is below Teams' private bytes alone.**
- **On the scoreboard's metric (PSS against Teams' private working set) OST still loses:** 522 MB against a working set Windows trims to 62–359 MB. TASK-0492's first criterion stays open until the metric compares committed private memory.

### Rerun after TASK-0497 and TASK-0498: starting a call, joining a meeting, call CPU (2026-12-04)

| Metric | OST before | OST after | Teams desktop | Winner |
|---|---|---|---|---|
| `call_connect` | 11.98 s (12.94 s) n=5 | **2.22 s** (2.89 s) n=5 | 3.20 s (4.86 s) n=6 | OST, −0.98 s (−31%) |
| `call_cpu_pct` | 8.4% (9.3%) n=5 | **6.5%** (10.0%) n=5 | 13.5% (18.0%) n=5 | OST, −7.1 points (−52%) |
| `join_meeting` | 835 ms (1.16 s) n=5 | **608 ms** (1.04 s) n=5 | 1.80 s (4.63 s) n=5 | OST, −1.19 s (−66%) |

Each cell is the median, then the p90 (nearest rank), then the number of runs. Every cell is loaded (†): neither machine met the load rule.

**Builds and runs:**
- **Before** is main `333457b6`; **after** is the TASK-0497 branch on the same code plus main's test-only fix `708b890c`. Both are release + `test-harness` builds.
- **OST:** linuxlt, profile `spatest` (ost-test1), cold launches. Before and after alternated launch by launch.
  - Call rows: 23:16–23:41 UTC, suite `chats,channel,calendar,onedrive,call`, so the push channel is up when the call starts, as for a user. Load 4.6–7.5 (before) and 3.0–8.1 (after), from other agents' builds and OST runs.
  - Join row: 23:43–23:55 UTC, suite `chats,channel,calendar,onedrive,join`, with no test call before it (see the harness fix below). The pre-join screen is open 8 s before Join now, so the preheat is up. Load 2.3–6.4 and 1.6–6.3.
- **Teams desktop:** 26334.1702.5446.5646 on testpc1, ost-test1, the same evening. Calls 22:20–22:44 UTC, join 23:56–00:00 UTC. Windows CPU was 17.6–28.3% before each run, with no WSL build running (Teams itself and the Windows desktop). One call run never connected and isn't counted. The CDP driver found Teams' call UI already connected when it first looked, so its call times are upper bounds by up to one poll.
- **No camera on either side.** Teams' test call and OST's both start with the camera on when there is one. testpc1 has no camera, and linuxlt has one, so OST ran with `OST_CAMERA_DEVICE=/dev/video99` (a camera that isn't there). With linuxlt's camera on, OST's call CPU was 20.3% in one run: the camera's capture, colour conversion, denoising and H.264 encoding. That can't be compared with Teams on this PC.
- Raw runs: `docs/perf/results/2026-12-04-calls/`.

**Where the 12 s went, and the fixes (TASK-0497).** The calling log of a before run (times from the call button):

| Step | Before | After |
|---|---|---|
| Echo chat looked up (`GET threads/…`) | 0.17 s, before anything else | alongside the call's media preparation |
| `POST …/epconv` sent | 0.41 s | 0.22 s |
| 201 Created; the bot invited | 1.22 s | 1.29 s (the service's own 1.07 s) |
| `callAcceptance` through the push channel | 1.78 s | 1.69 s |
| Invite's HTTP answer (202) | **10.04 s; the call waited for it** | 2.48 s, logged only |
| Acceptance acknowledged (`POST …/acknowledgement`, 0.35 s) | before the media | alongside the media |
| Microphone, then speaker opened (0.1 s each) | one after the other | together |
| ICE: the first path answered → "connected" | **+0.60 s, a fixed wait for a better path** | at once when the best-ranked path answered |
| DTLS-SRTP | 0.29 s | 0.23 s |
| Participants (`getAllParticipants`) | waited for, under the call lock | after the call shows connected |
| Connected | 11.76 s | 2.08 s |

- **The invite's answer:** the echo bot's acceptance comes through the push channel about 0.4 s after the invite, but the invite's own `202 Accepted` takes up to 8.8 s. The invite is now sent as its own task. The call goes on when the acceptance comes. If the invite fails before an answer, the call fails with its error and leaves the conversation. If it fails after the bot answered, that is logged: the acceptance is the service's word, and the call's own events end it if the service ends it.
- **ICE:** when the processor offers relay candidates, OST waited 600 ms after the first answer in case a better-ranked path answered. It now stops as soon as the path that answered is the best-ranked one.

**Joining a meeting (TASK-0498).** From Join now, OST sends the preheated call's endpoint state (0.22 s) and shows the meeting. It used to wait for two more requests first: the endpoint metadata `PUT` (now sent without waiting for it, still after the join) and `getAllParticipants` (now asked for once the call is shown, and applied if it's still the same call). The baseline's 4.07 s was taken at load 7–19, when the preheat often wasn't up by Join now. Today's main took 835 ms.

**Call CPU (TASK-0497).** Camera-less, OST's call is the microphone's audio processing (WebRTC AEC3, noise suppression) and Opus encoding (`perf record`: `celt_encode_with_ec`, `silk_*`, `MatchedFilter`), about 6% of one core. The baseline's 31.5% included the camera.

**The harness:**
- A new `meeting` step schedules "OST perf meeting" (no invitees, starting in 5 minutes) unless this week has one, and logs its join link (`PERF meeting_url`) for `--perf-meeting` and the Teams runs. `unmeeting` deletes it.
- After the test call, the call isn't over until its device-check report is closed, so a `join` after a `call` in the same launch was refused (`join_meeting timeout state ended`, on main too). The harness now closes the report as its Close button does.

### Rerun: receive latency, switching teams and RAM after 20 chats (2026-12-05, TASK-0546 to TASK-0549)

These three rows had holes:
- `receive_latency` had one loaded OST sample and no Teams number.
- `switch_teams` was "n/a unified" for OST.
- Teams' `ram_20chats_mb` couldn't open 20 chats.

The harness now measures all three on both clients (`tools/perf/README.md`), and the metric table above has the new definitions.

**Builds:**
- **OST before** is main `1d69fc30` plus this harness (PerfTest.qml only), a release + `test-harness` build.
- **OST after** adds #252 (TASK-0546: a pushed message is shown from the push), built the same way:
  - two sessions at `e99fb63a`, after its first review fixes;
  - one session at `16a8007d`, after its second review round. The fixes after it (`5e55fe90`) only recount the "Last read" line and keep the Seen marks when a pushed message is drawn, a pass over the timeline in memory.

  The receive path is the same in both.
- The `switch_teams` and `ram_20chats_mb` rows ran on the after build only: #252 doesn't change either.
- Both ran on linuxlt as ost-test1 (profile `spatest`), with linuxlt's build lock held.
- **Teams desktop** is 26334.1702.5446.5646 (WebView2 158) on testpc1, as ost-test1.

**Load:**
- linuxlt's 1-minute load was 0.00–0.45 for every OST run, and 1.44 for the final session (rule: under 1.5).
- testpc1 never got under the 15% CPU rule. Two `sshd` processes there each used a whole thread all day (12 threads: 17%). They had run for days and weren't ours to stop.
- So every Teams run was forced at 17.5–22% CPU, with no WSL build running (vmmemWSL used 0.0 s of CPU in each 10 s check). Its cells are marked †.

**Raw runs:** `docs/perf/results/2026-12-05/`, one file per build. Each line says its session.
- `ost-after.jsonl` and `teams.jsonl`: the after column and Teams' column. `tools/perf/summarize.py ost-after.jsonl teams.jsonl` gives them; Teams' receive pings there are the same 18 OST timed.
- `ost-before.jsonl` and `teams-receive-with-before.jsonl`: the before column, and Teams' 6 pings from the before session it shared.
- `ost-after-first.jsonl` and `teams-ram20-same-session.jsonl`: runs left out (see below).

| Metric | OST before | OST after | Teams desktop | Winner |
|---|---|---|---|---|
| `receive_latency` | 1.96 s (3.12 s) n=18 | **1.25 s** (1.94 s) n=18 | 1.44 s (1.98 s) n=18 †, the same pings as OST after | OST: faster on 15 of the 18 pings, by a median 268 ms (−13% on the medians) |
| `switch_teams` (unified: a team chosen to its channels shown) | – | **17 ms** (19 ms) n=25 | 89 ms (262 ms) n=5 † | OST, −72 ms (−81%) |
| `ram_20chats_mb` (the same 20 chats) | – | **584 MB** (587 MB) n=5 | 1579 MB (1716 MB) n=5 † | OST, −995 MB (−63%) |

**`receive_latency`:**
- **Method:** one sender, OST Test 2 on linuxlt (`ping.sh`, 6 pings 15 s apart a session), so OST and Teams desktop timed the same messages at the same time.
  - Before: 3 sessions with the before build, Teams in the third.
  - After: 3 sessions with the after build, Teams in all three.
  - Teams' clocks were put on the laptop's with round trips of 2–3 ms (error at most ±3 ms). Over a session the offsets drifted by at most 2 ms; testpc1's clock was 1.16 s behind.
- **Compare the same pings, not medians across sessions.** The service's speed changes from session to session by more than the gap between the clients.
- **Where the time goes:** a message's id is the time the service stored it, on the service's own clock, so these splits are good to a few tens of ms.
  - From the sender's start to the service storing the message took 0.2–2.9 s (median 0.9–1.0 s). Most of that is `teams-cli` starting up and getting its tokens. Both clients pay it alike, and it is why the totals vary so much from ping to ping.
  - After the service stored the message:
    - OST before (the push, then a fetch of the chat's page): median 1.17 s.
    - Teams desktop: median 0.41 s in the after sessions (n=18) and 0.66 s in the before session (n=6).
    - OST after: median 0.15 s. The push reaches OST about 0.1–0.4 s after the store; showing it takes about 25 ms (`shown from the push` in the log).
- **Same pings, before:** OST was slower on all 6 pings Teams also timed, by a median 0.52 s. On those 6: OST 1.96 s, Teams 1.68 s.
- **Same pings, after:** OST was faster on 15 of 18, by a median 268 ms. The three it lost were by 16–85 ms.
- **A first build of #252,** before its review fixes, timed 6 pings alone at a median 0.89 s. The service was quicker in that session. Those runs are left out of the table.

**`switch_teams`:**
- Both clients show channels inside Chat in this tenant. So the honest equivalent of "switch to a team" is choosing a team in "Teams and channels": its header row, collapsed first, until its channel rows are shown. The team is OST Test Team, with 5 channels.
- Neither client fetches anything for this: both keep the channel list. So it times the UI.
- Teams' click is a real input event, timed from the `pointerdown` the page saw. OST's harness sets the team's open state directly, as its other steps call the backend directly (`selectChat`), timed to the next presented frame.
- **The old Teams number isn't comparable:** 638 ms, timed from Calendar → Chat until the section was laid out.

**`ram_20chats_mb`:**
- **The same 20 chats:** both clients now open the 20 chats in `targets.json` `chats20`, by id. They are:
  - the 1:1 with OST Test 2;
  - `OST group test`;
  - `OST perf chat 1` to `18`: group chats with OST Test 2 and OST Test 3, one message each, made with `--suite seedchats`.

  Before this, Teams desktop found only 18 chats with messages in ost-test1's list, and OST opened the first 20 in its own list.
- **One run is one fresh launch.** OST ran 5 cold launches. Teams was restarted before each of its 5 passes (`FRESH=1`) and given 90 s to settle.
- **The same Teams session gives more.** Opening the 20 chats 5 times over in one long-running Teams session gave 1423–1707 MB, growing with each pass (private bytes 1.9–2.2 GB).
- **The units aren't the same:** OST's number is PSS over its process tree. Teams' is the private working set over `ms-teams` and its WebView2 tree. See TASK-0492 for how they compare. Teams' private bytes after a fresh pass were 1767–1942 MB (median 1805 MB).

## Where OST wins

On the release scoreboard of 2026-12-05, OST (linuxlt) against Teams desktop 26334 (testpc1), medians of 5 runs unless noted:

- **Start-up.**
  - Cold, to the chat list: 2.22 s against 6.16 s.
  - Warm: 1.43 s against 5.84 s.
  - To interactive: 2.30 s and 1.50 s, against 6.63 s and 6.56 s.
- **Chat-list scrolling:** a frame every 17 ms (p90 18 ms) with 0.8% of frames over 25 ms. Teams: 32 ms (p90 33 ms) with 74% over 25 ms.
- **Opening conversations:**
  - a 1:1 chat 73 ms against 582 ms;
  - a group chat 111 ms against 589 ms;
  - a channel 224 ms against 422 ms;
  - a post's thread 221 ms against 398 ms, since #260 (TASK-0561); it was 527 ms before.
- **Scrolling back to a chat's first message:** 59 ms against 1.93 s. OST's first page holds the chat's 55 messages.
- **Sending:** delivered in 250 ms (n=25) against 794 ms.
- **Receiving:** on the same 18 messages, OST showed 15 sooner, by a median 162 ms. Medians 1.52 s against 1.66 s.
- **Choosing a team:** 18 ms against 95 ms.
- **Search:** people suggestions in 48 ms against 477 ms; message results in 468 ms against 732 ms.
- **Calendar:** the week in 31 ms against 255 ms.
- **Calls and meetings:**
  - the echo-bot test call connects in 2.21 s against 2.68 s;
  - Join now connects in 483 ms against 1.24 s (the same meeting);
  - a call uses 4.7% of a core against 26.2%.
- **OneDrive:** My files in 148 ms against 445 ms; the 300-item folder in 114 ms against 464 ms.
- **Idle CPU:** 0.07% of a core against 2.8%.
- **Memory after the same 20 chats, in every unit:**
  - working set 912 MB against 2168 MB;
  - private resident 810 MB against a private working set of 1600 MB;
  - committed 916 MB against 1879 MB.
- **Committed memory at idle:** 655 MB against 1694 MB.
- **Download and install size:**
  - The `.deb` is 46 MB to download and 179 MB installed, without the distribution's Qt.
  - The self-contained AppImage is 245 MB to download, and it runs in place.
  - Teams' installer is 274 MB, and Teams takes 372 MB installed, without WebView2.

## Where OST loses and why

**On the release scoreboard (2026-12-05), OST loses no speed metric.**
- The one it lost there, opening a post's thread (527 ms against 398 ms), was fixed by #260 and measured again on main: 221 ms. See the release scoreboard.

**Memory at idle, on working-set units (doesn't block the release):**
- OST holds 652 MB resident (549 MB private) after ten minutes idle. Windows had trimmed Teams to a 398 MB working set (264 MB private).
- Teams has committed 1694 MB to OST's 655 MB, so on committed memory OST wins.
- Linux doesn't trim a running app's resident set, so OST's resident number is what it uses. Section 2 below and TASK-0492 have where it goes.

The sections below are the baseline's losses (2026-12-03) and what was done about each. Each has the evidence behind it and a backlog task ("Perf: beat Teams on …", TASK-0491 to TASK-0499). Request timings come from `RUST_LOG=…,ost_net=debug`. `tools/perf/explain.py <run log>` lists each measurement's requests, slowest first.

### 1. Startup: 30 s to the chat list, against Teams' 5–10 s (cold and warm) (TASK-0491): now won

**Now 2.0 s cold and 1.6 s warm, against Teams desktop's 6.1 s and 8.2 s.** See the rerun above for the before and after. The baseline's analysis follows.

- **Most of the start is creating Main.qml.** It takes 19.7 s on a quiet machine (`qml_ready`, median of 5) and 30–60 s on a loaded one.
- **The profile is all QML object creation.** `perf record` of a start (2026-12-03, release build) puts 53% of CPU in `libQt6Qml` (`QQmlObjectCreator::createInstance`, `setupBindings`, `setPropertyBinding`, and the V4 interpreter), 10% in QtCore and 6% in QtQuick. OST's own Rust code takes 0.6%.
- **Main.qml builds the whole app up front.** It is 24,361 lines with 712 top-level objects, 438 of them Timers, mostly the harness's. Every dialog, view and test timer is created at start, not when first used. During start, FunPicker already fetches a remote GIF (`perfect.gif` errors in the log), and about 19 QtWebEngine renderer processes are running before the chat list shows.
- **The baseline then needed about 10 more seconds for the chat list,** with 156 requests logged before it showed. #171 (TASK-0455, merged after this baseline) targets that part, and these rows need a rerun.
- **Cold and warm starts take the same time.** OST's start is CPU-bound in QML, not bound by disk or network.
- **The QML is compiled ahead of time.** qt-build-utils runs qmlcachegen on every .qml file (bytecode, plus C++ for the functions it can type), and the app loads Main.qml from the module's resource path, where those compiled units are found. Only the `.mjs` modules are compiled at run time, and they're cached on disk after the first start.

### 2. Memory: 2.5 GB at idle, against 0.73 GB (Teams desktop) and 1.6 GB (Teams web) (TASK-0492): working set now won, private memory close

**Since 2026-12-07 (#300, #301; "Idle memory against Teams desktop: 2026-12-07" above), after 10 minutes idle:**
- Working set 244 MB against Teams desktop's 359 MB the same day: won.
- Committed 432 MB against Teams' 1060 MB of private bytes: won.
- Private 226 MB against Teams' private working set of 216 MB (143–230 MB over its five samples), and PSS (the scoreboard's `idle_ram_mb`) 231 MB against the same 216 MB: still lost, by 10 and 15 MB. What remains is the QML that idle OST shows or keeps ready (the conversation pane, the chat list, the preloaded Calendar), Qt's compiled type data for every QML file Main.qml references, the scene graph, and the code pages idle timers touch.
- After the same 20 chats: 449 MB PSS, 487 MB working set.

**On the release scoreboard (2026-12-05):**
- At idle: 565 MB PSS, 652 MB resident (549 MB private) and 655 MB committed (381 MB of it touched), against Teams desktop's working set of 398 MB (264 MB private) and 1694 MB committed.
- After the same 20 chats: 818 MB PSS, against Teams' private working set of 1600 MB.

Earlier: 522 MB PSS at idle and 1081 MB after 20 chats; see the reruns above, including how Teams desktop's own number moves with Windows' working-set trimming. The baseline's analysis follows.

- Ten minutes idle, the ost-desktop process alone holds 2.41 GB PSS, 2.22 GB of it anonymous memory (`/proc/<pid>/smaps_rollup`).
- The 19 QtWebEngine children add 9–14 MB each.
- This is the same cause as the startup: the whole QML tree and its JS heap are alive whether used or not.
- After 20 chats OST is at 2.56 GB, against Teams desktop's 1.14 GB.
- Idle CPU is a small loss: 2.3% against 1.4%.

### 3–6. Opening a chat, a channel and a post's thread; people and message search (TASK-0493 to TASK-0496): now won

The baseline lost these rows by 0.4–2.7 s. #182, #187 and #189 brought them to 0.48–1.4 s. TASK-0493 to TASK-0496 then won them all; the rerun above has the numbers.

On the release scoreboard, opening a post's thread had slipped back to 527 ms against Teams' 398 ms. Every row made its hover bar, and the thread's Loop components made their web views, before the first frame. #260 (TASK-0561) makes both when they're needed: 221 ms on main. What was still slow on main, from `RUST_LOG=ost_net=debug,ost_perf=debug` and `qmlprofiler` (`OST_QML_DEBUG=1`):

- **Every first open of a session waited for the service.** The benchmark opens each conversation once per launch. #182 shows a conversation's messages from its last visit at once, but only within one session. So each open still waited for the newest page (`…/messages`, 380–780 ms, sometimes behind 429s on `threads/…`), and for its event names (about 100 ms in the group chat).
  - **Fix:** each conversation's newest 100 messages are kept on disk (`timeline_cache.rs`), and a first open shows them at once while the page loads again, as Teams shows what it keeps in IndexedDB.
  - The files are per account and profile, owner-only and atomic. They hold at most 64 conversations and are deleted on every sign-out path. A file is only read by the account and the exact build that wrote it.
- **A posts channel built the chat layout's rows too.** Conversation's hidden `ListView` ran `annotate()` and made 18 message delegates for every posts channel, about 180 ms. The Threads pane worked out thread starters for every chat and channel (about 50 ms). Neither is made now outside its own layout.
- **A post's thread fetched its replies again before showing them.** It made the request rounds one after another: replies, then saved marks and pins, then pictures one at a time.
  - **Fix:** the post and its replies that came with the channel's page (or the thread kept on disk) show at once.
  - The thread loads in one round, with pictures 8 at a time.
- **Drafts on the critical path.** The open chat's scheduled messages (`users/ME/drafts`, 330–390 ms) are now asked for once its messages are in.
- **People search waited for the service.** It needed the 150 ms debounce plus the suggestions request.
  - **Fix:** your top people whose name or address starts with the typed words show at once, as Teams' local people store answers first. The service's groups replace them.
- **Message search had a second request round.** After the Substrate query, every result's whole message was read from its conversation (6 at a time) before anything showed.
  - **Fix:** the service's rows show at once, then again with whole messages.
  - The query also starts before the view switches to the results page.
- **What was already fine:**
  - The connection and the Substrate token were warm before Enter: the focused box's zero-query suggestions use the same host and token.
  - The first page size made no difference once the kept messages show first, so `PAGE_SIZE` stays 200 (scroll-back needs no request for most chats).

### 7. Starting a 1:1 call (echo bot): 15 s, against Teams desktop's 6 s (TASK-0497): now won

**Now 2.22 s, against Teams desktop's 3.20 s the same day; call CPU 6.5% against 13.5%, both without a camera.** See the rerun above. The baseline's analysis follows.

The calling log of the run with `teams_cli::calling=info` (12:03 UTC):
- **12:03:31.79:** `POST …/epconv`.
- **12:03:32.52:** 201 Created. OST invites the echo bot (`POST …/conv/…`).
- **12:03:32.92:** the `callAcceptance` event arrives through the push channel.
- **12:03:41.06:** OST receives the invite POST's `202 Accepted`. Only then does it log "call placed; waiting for the answer" and, 5 ms later, "callee answered".

**OST waits 8.1 s for the invite's HTTP response, although the call was accepted 0.4 s after the invite.**

Call CPU is a small loss too: 31% against 26% (one core = 100%).

### 8. Joining a meeting: 4.1 s, against Teams desktop's 1.6 s and Teams web's 3.2 s (TASK-0498): now won

**Now 608 ms, against Teams desktop's 1.80 s the same day.** See the rerun above. The baseline's analysis follows.

From Join now to connected, OST makes 27 requests. Among them are several `flightproxy … userstore` lookups (about 220 ms each) and an Outlook token mint (211 ms), on top of the media setup.

This hasn't been profiled beyond the request log. #178 (TASK-0473, call lifecycle) touches this path.

### 9. OneDrive: My files 1.7 s, against 0.52 s; the 300-item folder 2.6 s, against 0.63 s (TASK-0499): now won

**On the release scoreboard (2026-12-05): My files in 148 ms against Teams desktop's 445 ms, and the 300-item folder in 114 ms against 464 ms** (TASK-0470, TASK-0499 and #173). The baseline's analysis follows.

- My files is a chain of sequential Graph requests: `/me/drive`, then `/me/drive/root` twice, then `root/children`, often after a SharePoint token mint. That adds up to about 1 s of round trips before any row.
- Another 0.7–2.5 s passes between the last response and `drive_busy` clearing, which is client time.
- **OST lists only the first 200 items of the 300-item folder:** it doesn't follow `@odata.nextLink`. #173 (TASK-0468) fixes that, and TASK-0470 is speeding up OneDrive.

### Receive latency: 4.5 s, and Teams not measured (TASK-0546, TASK-0547): now won

**Now 1.25 s, against Teams desktop's 1.44 s on the same 18 messages.** OST was faster on 15 of them, by a median 268 ms. After the service stored a message, OST showed it in a median 0.15 s, against Teams' 0.41 s. See the rerun above. The baseline's analysis follows.

- A message from OST Test 2 reached OST's model 3.0–5.0 s after the send (median 4.5 s, at load 13.9).
- The push itself arrived 1.2 s after the send (`chat push chats=1 new=1`).
- OST then fetched the chat's newest page again (`…/messages`, 290–560 ms) and rebuilt the timeline, which took another 3.4 s. The pushed message wasn't applied directly.
- **The fix (TASK-0546, #252):** a new message the push carries whole is parsed as a page's is and added to the open chat's timeline, without a fetch. The push's `resource` is the message exactly as a page lists it. Edits, deletes, read receipts and anything else still fetch.

## Rerunning

See `tools/perf/README.md`.
