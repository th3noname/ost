# Benchmarks: OST against Teams

These scripts rerun the measurements behind `docs/perf/benchmarks.md`. The metric definitions are there. The shared test data (chats, channel, meeting, search words) is in `targets.json`.

## OST

You need a test-harness build: `cargo build -p ost-desktop --features test-harness`, plus `cargo build --bin teams-cli` for the receive pings. Run it on linuxlt, signed in as ost-test1:

```sh
T=tools/perf/targets.json
chats="$(jq -r '.chat_1to1 + "|" + .group_chat' $T | tr ' ' '~')"
chan="$(jq -r .channel $T | tr ' ' '~')"
meet="$(jq -r .meeting $T)"
# Startup, the opens, search, calendar, OneDrive, calls: 5 cold launches.
tools/perf/ost_bench.py target/debug/ost-desktop ost.jsonl --runs 5 --mode cold \
  --suite scroll,chats,older,teams,channel,thread,search,calendar,onedrive,call,join \
  -- --perf-chats="$chats" --perf-channel="$chan" --perf-meeting="$meet"
# Warm starts.
tools/perf/ost_bench.py target/debug/ost-desktop ost.jsonl --runs 5 --mode warm --suite chats -- --perf-chats="$chats"
# Send to delivered (5 per launch), and RAM after 20 chats.
tools/perf/ost_bench.py target/debug/ost-desktop ost.jsonl --runs 1 --suite send,chats20 -- --perf-chats="$chats"
# Idle RAM and CPU (10 minutes).
tools/perf/ost_bench.py target/debug/ost-desktop ost.jsonl --runs 1 --suite idle --timeout 1000
```

**The meeting and the calls (TASK-0497, TASK-0498).** `--suite meeting` schedules "OST perf meeting" as the signed-in account (no invitees, starting in 5 minutes) unless this week has one, and logs `PERF meeting_url <join link>`: pass it as `--perf-meeting` and search for the meeting in Teams. `--suite unmeeting` deletes it. Run `call` and `join` after other steps (the push channel must be up when the call starts). Both test calls start with the camera on when there is one, and testpc1 has none, so measure OST without one too: `OST_CAMERA_DEVICE=/dev/video99` (a camera that isn't there).

**Message rows and a long chat's scrolling (TASK-0515).** `--suite switches,convscroll` switches between the `--perf-chats` chats 50 times (`--perf-switches=`) and then scrolls the first one, all its messages loaded, 10 times at 4 px/ms. Run it with `RUST_LOG=warn,ost_perf=debug`; `tools/perf/rows_report.py <run log>` gives each row's cost (ms per delegate), the rows' first frame and the PERF switch and scroll lines. For where a row's time goes, record 20 switches with `OST_QML_DEBUG=1 /usr/lib/qt6/bin/qmlprofiler -o out.qtd <binary> --perf-test --perf-suite=switches …` and read it with `tools/perf/qtd_summary.py out.qtd --file Conversation.qml`.

**What playing GIFs keeps (TASK-0575).** `--perf-suite=gifs --perf-chats=<chat name>` walks the chat's timeline from the top and plays each GIF and sticker until it starts over (30 s at most). Each gets a `gif_each` line: its frames, how many were shown, its size, what all its frames take decoded, the allocator's memory in use after less before (`kept_mb`) and whether it looped. A `gif_kept_mb` line totals them. In `OST group test` (5 pictures, 175 MB of frames decoded) it was 155 MB before TASK-0575 and 1 MB after, all 5 looping both times. A heap check while OST group test opens: attach heaptrack just before the open (`heaptrack -p <pid>`, after `--perf-suite=idle,chats20 --perf-idle-secs=20` logs `idle_sample`; attaching needs `kernel.yama.ptrace_scope=0` for the run), kill OST with SIGKILL some seconds after `chats20_incomplete`, and read what's still live with `heaptrack_print -F stacks --flamegraph-cost-type leaked`. That file is a few MB and takes under a second, where a whole-run recording took over 50 minutes.

**The first web app (TASK-0492).** `--suite webapp` opens Whiteboard as View more apps does, the first web page of the run, and logs `webapp_view` (from the open to its view made, with a frame: Qt WebEngine is loaded then) `webapp_host` (to OST's host page loaded) and `webapp_load` (to the app telling TeamsJS it has loaded: appLoaded or success). With `--perf-hover-ms=<ms>` the pointer rests on the app's row that long first (OST loads Qt WebEngine then).

**Memory by process (TASK-0492).** `tools/perf/mem_breakdown.py <ost-desktop pid> [--maps 12]` lists RSS, PSS, shared, private and anonymous memory for ost-desktop and each QtWebEngine helper, and ost-desktop's largest mappings. Private resident memory compares with a Windows process's private working set. Anonymous memory (resident or swapped) is only what the process has touched; the counterpart of Windows' private bytes, the private memory committed whether touched or not, is the size of its accountable mappings (VmFlags `ac`) plus the touched pages of the private mappings the kernel doesn't charge (`MAP_NORESERVE`). `ost_bench.py` records that as `committed`, and the first part alone as `accountable` (Codex on #261).

**What the QML tree holds (TASK-0492).** `tools/perf/memprobe.cpp` is an LD_PRELOAD library (its header has the build and run lines): at a set time it counts the QML objects under each of the main window's children, lists the closed popups, and can delete chosen subtrees one at a time to log what each held (the allocator's bytes in use, RSS, anonymous memory), drop the clean read-only file pages as the away trim does, or try `releaseResources()` and `trimComponentCache()`. Deleting live QML can make the app misbehave: it's for measuring only.

**Popups opened for the first time (TASK-0492).** Popups and dialogs build what they show when they first open. `--suite popups` times the title bar's, the chat list's and the open chat's menus and flyouts, the emoji picker, your profile card and a Calendar event's card, each opened twice: `popup_open <ms> name <popup> open 1|2`, from the call that opens it to the first frame presented after it. `memprobe.cpp`'s `MEMPROBE_POPUPS=1 MEMPROBE_KILLPOPUPS=1` deletes every closed popup and logs what they held.

**The allocator's own counters.** With `RUST_LOG=…,ost_mem=debug` each idle trim logs the heap in use (`heap_used_mb`, chunk headers included), the free space inside it (`heap_free_mb`, what fragmentation holds) and the blocks mapped on their own (`mapped_mb`). For a running build without that log, `sudo gdb -p <pid> -batch -ex 'call (void)malloc_stats()'` prints each arena's size and use to OST's stderr. Count heaptrack's live allocations from a run ended with `kill -KILL`: one ended with SIGTERM closes the window and frees its QML first, so its "leaked" total is only what survived that teardown (TASK-0492).

**Receive latency (TASK-0547).** One sender serves both clients, so they time the same messages: OST on linuxlt and Teams desktop on testpc1 both watch the `OST perf chat 18` chat (`targets.json` `receive_chat`) as ost-test1, and OST Test 2 sends the pings from linuxlt. Every member of that chat is an OST test account: `OST group test`, the chat used before, has a real person in it since 2026-12-15, and the pings reached him. OST's send and receive steps refuse a chat with any other member (`send_delivered refused` / `receive_latency refused`, with its member names). Start both receivers first, then the sender:

```sh
# 1. OST (linuxlt): opens the chat and times each ping for 150 s.
OST_PROFILE=spatest tools/perf/ost_bench.py target/release/ost-desktop ost.jsonl --runs 1 --suite receive \
  --timeout 400 -- --perf-receive-chat="OST~perf~chat~18" --perf-receive-secs=150
# 2. Teams desktop (from the laptop, CDP tunnel up): the same chat, 150 s.
TDHOST=testpc1 tools/perf/teams_desktop.sh receive 150
# 3. The sender (linuxlt), once both are watching: 6 pings, 15 s apart, to the id step 1 logged
#    (receive_chat, with its members: all OST test accounts).
OST_PROFILE=test2 tools/perf/ping.sh target/release/teams-cli '<receive_chat id>' 6 15
```

- Each ping's text carries the sender's clock (`OST perf ping <epoch ms>`), taken just before `teams-cli send` starts.
- OST's step times each ping to the first frame that shows it. The `model` detail is the time to the timeline that has it.
- Teams' side (`teams_cdp.mjs receive`) times each ping to its message node in the open chat, plus one frame. The page's clock and the sender's are both put on the laptop's clock. Each offset is measured over 15 round trips before and after the batch, using the sample with the shortest round trip. Each result's note gives the offsets, their error bound and their drift.
- The receive step logs the chat's id and member names (`receive_chat`) and, at the end, the ids of the pings it saw (`receive_ids`). Delete the pings as OST Test 2 with `--delete-test-messages=<ids>`.

**switch_teams (TASK-0548).** Both clients show teams and channels inside Chat in this tenant (the unified view), so the metric is choosing a team in "Teams and channels" until its channels are shown. The team is `targets.json` `switch_team` (default: the channel's team). It is collapsed first and expanded again by the timed click, 5 times. OST: `--suite teams` (`--perf-switch-team=<name>`, `--perf-switch-runs=5`). Teams: `TDHOST=testpc1 teams_desktop.sh metrics 5 switch_teams`.

**RAM after 20 chats (TASK-0549).** Both clients open the same 20 chats, the ids in `targets.json` `chats20`: chats with messages, opened only (nothing is sent). All were test accounts only until 2026-12-15, when `OST group test` got a real person in it. Pass them to OST with `--perf-chats20="$(jq -r '.chats20 | join("|")' $T)"`. Teams' `open20` finds each row by its id. They are the 1:1 with OST Test 2, `OST group test`, and 18 group chats with OST Test 2 and OST Test 3, `OST perf chat 1` to `18`, made for this with one message each. `--suite seedchats --perf-seed-chats=18 --perf-seed-oids=<OST Test 2's object id>,<OST Test 3's object id>` makes any that are missing. The 1:1 with OST Test 3 isn't one of them: it's Teams' neutral chat (`teams_cdp.mjs`), already open before the first.

**OneDrive data.** The 300-item folder is set up once with `--suite seed300` and removed with `--suite unseed300`, which deletes it and empties it from the recycle bin.

**The harness in a benchmark run.** A run with only `--perf-*` flags doesn't make the harness's timers (Main.qml's `perfOnlyRun`: no `HarnessTimers.qml`; `HarnessTests.qml`, with the `PerfTest.qml` loader, only for `--perf-test` or `--open-perf`), and PerfTest's pauses are one-shot timers, not a poll, so the idle numbers are the app's own (TASK-0492).

**Rules.** The runner checks the 1-minute load average and drops the page cache for cold runs (`sudo -n`). Hold the build-box lock while you measure on a build box. Use `flock -n ~/.local/share/ost-remaining/wslbuild.linuxlt.lock` on the coordinating laptop, and only while measuring, so no build starts on linuxlt in the middle.

## Teams desktop and Teams web

`teams_cdp.mjs` drives Teams over the DevTools protocol:
- Teams desktop on testpc1 through WebView2's debugging port (`teams_desktop.ps1`, which sets the port only while measuring);
- Teams web in a Chrome of its own on linuxlt (`teams_web.sh`).

Their headers explain how to run them.

## Scoreboard

```sh
tools/perf/summarize.py ost.jsonl teams.jsonl > table.md
```

This prints the median and p90 per client, the winner and OST's gap to the faster Teams client. Paste the table into `docs/perf/benchmarks.md`, along with the environment and the load of each batch.

For a release scoreboard (OST against Teams desktop only), `tools/perf/release_table.py` gives each cell its median, p90, spread, n and the load range of its runs. It counts loaded runs too, so check the load column. A second table gives the RAM rows in every unit both clients have: working set, private resident or private working set, committed memory and OST's PSS. `ost_bench.py` records them in each RAM line's `mem`, and `teams_desktop.sh` records them in the note. `docs/perf/benchmarks.md` ("Regenerating the table") has the command for the 2026-12-05 release run.

## CI guard

`ci_guard.sh` runs in CI's "Build and test" job (`.github/workflows/ci.yml`). It starts the harness build headless three times with `--perf-test --perf-startup`, and fails when the median time to Main.qml created (`qml_ready`) or to the first frame is over a generous limit: 60 s and 65 s, about 2.5 times what CI measured on 2026-12-03 (23.3 s and 24.2 s). Override the limits with `PERF_GUARD_QML_READY_MS` and `PERF_GUARD_FIRST_FRAME_MS`.
