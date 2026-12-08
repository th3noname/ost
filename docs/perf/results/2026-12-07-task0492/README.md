# TASK-0492: idle memory, 2026-12-07

Raw runs and profiles behind "Idle memory against Teams desktop: 2026-12-07" in `docs/perf/benchmarks.md`. OST ran on linuxlt as ost-test1 (profile `spatest`) with `tools/perf/ost_bench.py` (one JSON line per metric and run, with its time, load and memory units); each line also carries `build` and `others_at_end` (how many other `ost-desktop` processes were running when the run ended: another OST shares library pages, which lowers "private" and PSS).

Builds (release + `test-harness`):
- `main 1faa910e`: main before TASK-0492.
- `exp2`, `exp3`: intermediate builds of the two PRs (exp2: #300's first round with packed relocations; exp3: both PRs' first rounds).
- `final`: both PRs on `1faa910e` before the call-window and lobby fixes; `final2`: with them; `final3`: `final2` plus a paced away trim that was tried and dropped (`final3-paced-trim-*`: it trimmed every minute, as each minute's timers brought the same 42 MB back). `final2` is the PRs' code; the idle numbers in the docs are its.

OST runs:
- `idle-base.jsonl` (its 02:53 UTC run had another OST running when it ended), `idle-base5.jsonl`, `ab-idle1.jsonl` (another agent's OST ran meanwhile: its private and PSS are low), `ab-idle2.jsonl`, `final2-idle.jsonl`: `--suite idle` (10 minutes idle, then the RAM sample and 60 s of CPU).
- `final-speed-ab.jsonl`: the scoreboard's speed suite, `main` and `final` alternating, 5 launches each. Alternating builds don't share the timeline cache, so `open_chat_*`, `open_channel` and `scrollback_all` wait for the service in both.
- `final-speed-seq.jsonl`: the same suite, `final` 3 launches in a row (its own cache).
- `final-chats20.jsonl`: `send,chats20`, alternating, 3 launches each.
- `final2-call.jsonl`: `--suite call` (the echo bot), alternating. Many echo-bot calls didn't connect within 60 s on 2026-12-07 for either build; those have no `call_connect` line.
- `final2-after-trim.jsonl`: `idle,chats,channel,thread` with `--perf-idle-secs=380`: the opens right after the away trim.

Teams desktop (testpc1): `teams-idle.jsonl`, `tools/perf/teams_desktop.sh idle`.

Profiles of `main 1faa910e` (2-2.5 minutes idle unless noted):
- `base-count.probe`, `base-drill.probe`, `base-pop.probe`: `tools/perf/memprobe.cpp`'s object counts by subtree, the large subtrees' insides, and the closed popups. `base-pop.probe`'s total adds up each popup's subtree, so popups inside closed popups count twice (42,215); `base-pop2.probe`, a rerun with the fixed probe, counts each object once (36,085 of 55,445).
- `base-kill.probe`: what each subtree held (heap, RSS, anonymous), deleted one at a time.
- `base-trim.probe`: the clean read-only file pages dropped, and RSS every 10 s after.
- `base-tc.probe`: `trimComponentCache()`.
- `base-heap.agg`: heaptrack's live bytes (SIGKILL at 150 s) by function, inclusive.
- `base-maps.maps`, `exp2-maps.maps`: the largest mappings at 90 s.

Later builds: `exp3-kill.probe`, `exp3-rel.probe` (`releaseResources()`), `exp3-deep2.breakdown` and `.threadnames` (7 minutes, after the away trim), `exp4-a4.breakdown` and `exp4-a2.breakdown` (4 against 2 allocator arenas, after the trim).
- `exp3-heap-by-thread.txt`, `exp4-heap-by-thread.txt`: heaptrack's live bytes (SIGKILL at 200 s) by the thread's entry point, for `exp3` and for `exp4` (Calendar made on first use, the call window loaded by URL: both dropped).
- `final2-after-trim.jsonl`: see above.
