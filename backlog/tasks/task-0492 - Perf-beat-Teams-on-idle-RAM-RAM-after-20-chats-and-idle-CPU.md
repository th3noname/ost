---
id: TASK-0492
title: 'Perf: beat Teams on idle RAM, RAM after 20 chats and idle CPU'
status: In Progress
assignee:
  - '@idle-ram-agent'
created_date: '2026-12-03T12:07:00Z'
updated_date: '2026-12-08T10:28:00Z'
labels:
  - perf
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Benchmark TASK-0476 (docs/perf/benchmarks.md, 2026-12-03, release harness build of main ccfd737f on linuxlt; Teams desktop 26334 on testpc1, Teams web in Chrome on linuxlt; medians). OST: idle_ram_mb 2542 MB, ram_20chats_mb 2558 MB, idle_cpu_pct 2.3%. Teams desktop: 734 MB, 1139 MB, 1.4%. Teams web: 1590 MB, 2131 MB, 2.8%.

Suspected cause: the ost-desktop process alone holds 2.41 GB PSS, 2.22 GB anonymous (smaps_rollup), right after start and still after 10 min idle; its ~19 QtWebEngine renderers add 9-14 MB each. Same root as the startup loss (TASK-0491): the whole Main.qml tree (712 top-level objects) and its JS heap exist whether used or not. Related: TASK-0486 (desktop leaks, polling, GUI-thread I/O) and TASK-0484 (lazy views).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 idle_ram_mb median below Teams desktop's on the same day's scoreboard
- [x] #2 ram_20chats_mb median below Teams desktop's
- [x] #3 idle_cpu_pct median at or below Teams desktop's
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Re-measure idle RAM, RAM after 20 chats and idle CPU (5 runs) for main and Teams desktop.
2. Break RAM down per process and by heap (smaps, heaptrack); idle CPU with perf and qmlprofiler.
3. Fix: lazy views (fewer QML objects), idle polling (account hub, harness pauses).
4. Re-measure; update docs/perf/benchmarks.md.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
## Findings (2026-12-03 evening, linuxlt)
- Current main's idle RAM is far below the baseline's 2.5 GB already (#189, #190): a release harness build of 294dd1b9 holds ~790 MB PSS in ost-desktop and ~850 MB for the tree 75 s after start.
- smaps of ost-desktop: [heap] ~335 MB, anonymous mappings ~205 MB, the binary's pages ~110 MB, the V4 JS heap 45 MB. heaptrack (live at 150 s): QML object creation 278 MB, decoded pictures 114 MB, scene graph 26 MB, V4 9 MB.
- Idle CPU (qmlprofiler over 60 s of an idle window): PerfTest's 10 ms wait poll ran for the whole idle measurement (110 ms of JS a minute plus 100 wake-ups a second and the GC they cause), the account hub re-read every account's files every 5 s (77 ms a minute), Calendar's 30 s clock 19 ms. perf of the same window: V4 GC marking and JS lookups on top.
- Teams desktop's private working set on testpc1 swings 130-760 MB while idle (Windows trims it; private bytes stay 1.2-1.3 GB): the sample now records private bytes too.

## Result (2026-12-03 evening; docs/perf/benchmarks.md, rerun section)
- idle_ram_mb: 889 MB before, 667 MB after, against Teams desktop 232 MB (median of 10 samples, 130-760 MB, private working set; private bytes 1.2-1.3 GB).
- ram_20chats_mb: 1206 MB before, 1081 MB after, against Teams desktop 1139 MB (the baseline's: today's open20 couldn't open 20 chats with messages).
- idle_cpu_pct: 1.24% before, 0.13% after, against Teams desktop 2.20%.
- AC #1 not met on this metric. Teams' idle working set is trimmed by Windows and by Teams itself, while its private bytes stay at 1.2-1.3 GB. OST's number is PSS, and Linux doesn't trim a running app's resident set. Against Teams' untrimmed working set (630-760 MB) OST is about level. Against its private bytes, OST's anonymous memory (about 490 MB for the tree) is under half. Getting under a trimmed 230 MB would mean paging OST's own heap out, which isn't a saving. Next: compare like with like (private memory on both sides), or measure Teams' working set before Windows trims it.
- AC #2 met against the baseline's Teams number (same Teams version). It wasn't re-measured today: open20 found 18 of 20 chats with messages.

Built so far: #203. Idle CPU 1.24% to 0.13%, below Teams desktop's 2.2% (AC #3). RAM after 20 chats 1206 to 1081 MB, below the baseline's 1139 MB for Teams desktop (AC #2). Idle RAM 889 to 667 MB PSS, above Teams desktop's trimmed private working set (median 232 MB). AC #1 stays open until the metric compares private memory on both sides.

## TASK-0492 continued (rowmem agent, 2026-12-03 night)
- Plan: break idle RSS down per process (tools/perf/mem_breakdown.py: RSS, PSS, shared, private, anonymous, swap; ost-desktop's largest mappings) and the heap (heaptrack); free what idle doesn't need (glibc free pages, arenas, the web profile made at start), then compare like with like against Teams (private working set and private bytes).

## Result, part 2 (2026-12-03 night; docs/perf/benchmarks.md, "Rerun after TASK-0515 and TASK-0492 (part 2)")
- Breakdown (mem_breakdown.py, 10 min idle): before, ost-desktop + 2 zygotes + 2 renderers; the renderers were the sign-in view (made at every start: its LazyView saw "not signed in" before the backend's start read the credentials) and the silent renewal's view (kept after each renewal): 68 MB PSS / 160 MB RSS. ost-desktop: malloc heap 225-255 MB, other anonymous 107-150 MB, binary 108 MB and WebEngine library 32-61 MB (file-backed), JS heap 29-33 MB. heaptrack: 161 MB live allocations (QML objects and bindings, compiled units, 23 MB decoded pictures); the rest of the heap is fragmentation malloc_trim can't return (10-20 MB at 10 min).
- Freed: no web page at idle (sign-in view waits for the start; renewal view closed 5 s after each renewal; web profile made on first use); glibc limits (mmap threshold 256 KB, 4 arenas) and an idle/hidden trim (gc + malloc_trim off the GUI thread, releaseResources when hidden); smaller message rows (TASK-0515).
- Medians of 3 side-by-side 10-min idles (MB, tree): RSS 1069 -> 892, PSS 704 -> 628, private resident 583 -> 553, anonymous 495 -> 446. Teams desktop on testpc1 (same night, idle for hours): working set 210-304, private working set 110-162, private bytes 988-999.
- Fair comparison: committed private memory, OST 446 MB against Teams' 990 MB (under half), and OST's whole resident set 892 MB is below Teams' private bytes. On the scoreboard's metric (PSS against a trimmed private working set) OST still loses (628 against 110-160 MB): Linux doesn't trim a running app, and what remains is memory OST uses (QML objects and heap, code pages, WebEngine zygotes started by the renewal at every start). AC #1 stays open until the metric compares committed private memory; the coordinator/Randy decides.

## TASK-0492 continued (preload agent, 2026-12-04)
- Heap "fragmentation" re-measured: it isn't there. glibc's own counters (malloc_stats / malloc_info through gdb, release main cb9a3db5, ost-test1, 900x900, linuxlt) after 3 and 13.6 min idle: arena 0 (the GUI thread's [heap]) 260-268 MB, of which 3-5 MB free (1-2%); all arenas 415 MB with 17 MB free (4%). The earlier "161 MB live of a 255 MB heap" came from heaptrack's count at exit: the run was stopped with SIGTERM, OST closed its window and freed its QML first, so "leaked" was what survived the teardown. A heaptrack run killed with SIGKILL at 60 s counts 319 MB live (peak 322 MB), in line with the arenas.
- What the heap holds (that SIGKILL run): QML objects, bindings and their captures, compiled QML type data (QmlUnitGenerator regenerates every qmlcachegen unit's type data at load: ~7.5 MB, a Qt behaviour), and 39 MB of decoded pictures (QImageData).
- Decoded pictures nobody sees: a run with every Image logging decodes of 200x200 px or more found 47 pictures, 20 MB, all in hidden items (empty-state illustrations of views made at start or by the preload, dialogs' artwork, the share tray's 13 background thumbnails of which it shows one). Those Images now load their source only while visible (Item.visible is the effective visibility); Qt's pixmap cache drops an unreferenced picture after 30 s.
- Rust-side temporary allocations (i18n catalogue rows, regex, bigint) are small; the large short-lived buffers (>= 256 KB) are mapped on their own since #213, so they don't stay in the heap.
- Silent renewal: QtWebEngine started at every launch only because start() always ran the web view renewal; a SPA refresh token's remaining life (refresh_token_expires_in) is now kept and the web view only renews within an hour of its end (or once a refresh is refused), otherwise the HTTPS refresh-token grant does, as MSAL.js does.

## Result, part 3 (2026-12-04 night; docs/perf/benchmarks.md, "Rerun after TASK-0492 (part 3) and TASK-0518")
- Measured as #213 did: 3 side-by-side 10-minute idles, main cb9a3db5 against the branch (release + test-harness, 900x900, ost-test1 default/spatest swapped), mem_breakdown.py, linuxlt load 3.8-7.7.
- Medians of the process tree (MB), main -> branch: RSS 909 -> 677, PSS 613 -> 522, private resident 559 -> 494, committed private 454 -> 396.
- Teams desktop on testpc1, the same night (6 samples, 05:02-06:40 UTC): working set median 273 (153-568), private working set median 136 (62-359), private bytes median 1143 (1132-1154).
- Live checks of the renewal:
  - A restart stays signed in with no web view and no QtWebEngineProcess.
  - A refresh token within an hour of its end renews in the web view, and its new end is about 24 h later.
  - A refused refresh token (own OST Test 3 profile, refresh token replaced, access tokens expired) logs "the refresh token was refused: renewing the sign-in silently", then "browser sign-in renewed", and the chat list shows.
- Not done: Chromium's zygotes stay for the rest of a session once a web page has been opened. Qt WebEngine can't shut its context down while it may make another page.
- AC #1 is still open: 522 MB PSS against Teams' trimmed private working set of 62-359 MB. On committed private memory, OST holds 396 MB against Teams' 1143 MB.

- 2026-12-05 release scoreboard (TASK-0560, main 6685bdc4, linuxlt, ost-test1): RAM after the same 20 chats measured 818 MB PSS (799-837, n=5; RSS 905, private 802, committed 633 MB), against 584 MB PSS in the morning's TASK-0549 rerun with #252's build. Not investigated; idle was 565 MB PSS, 382 MB committed (Teams desktop: working set 398 MB, private working set 264 MB, private bytes 1694 MB).

- 2026-12-06 (TASK-0560 follow-up): the RAM-after-20-chats rise (584 MB in the morning of 12-05 -> ~820 MB) is not a code regression: #253's build 2d60c6ff and main f3636a19 alternating (teams,chats20, same ids and profile, n=3 each) gave 807 vs 814 MB median. Nearly all of it is opening "OST group test" (801-826 MB alone vs 566-576 MB for the other chats): ~335 MB in six 39-64 MB glibc arena blocks, live per malloc_stats. What differed from the morning is not known (logs not kept; chat cache unchanged since 11-20). Follow-up: TASK-0575.
- Committed memory (accountable mappings + touched MAP_NORESERVE pages), main f3636a19, n=5: idle 655 MB, after 20 chats 916 MB, against Teams' private bytes 1694 / 1879 MB.

- 2026-12-06 (TASK-0575): the extra RAM after 20 chats was the app catalog that bots' pictures downloaded (one copy per picture asked at once, the whole catalog kept as JSON values). Fixed: bot-to-app map from a lean read, one shared download. Alternating launches on linuxlt, n=5, main c5d9b390 against the fix: RAM after 20 chats 878 -> 647 MB PSS (committed 907 -> 680 MB); OST group test alone 882 -> 649 MB. GIFs now play from the disk cache without keeping frames (155 -> 1 MB once played).

Built so far (#300, the QML side): views, dialogs and rows made when first shown (55,247 -> 17,859 objects at idle); the call and pre-join windows no longer made ahead (Calendar still is); icons at the screen's scale. Results and the open AC #1 in #303's notes.

Built so far (#301, the native side): the working set goes back to the system when nobody uses OST (5 minutes without input, outside calls) and when the window is hidden: malloc_trim plus the clean read-only code and constant pages; packed relative relocations. Results and the open AC #1 in #303's notes.

## TASK-0492 part 4 (idle-ram agent, 2026-12-07): #300, #301, results PR

- Profile of main `1faa910e` (release harness build, linuxlt, ost-test1/spatest; details in docs/perf/benchmarks.md "Idle memory against Teams desktop: 2026-12-07" and docs/perf/results/2026-12-07-task0492/):
  - QML tree: 55,247 objects; 36,085 of 55,445 (each counted once, in a rerun) inside closed popups. The idle preload's call window (26.6 MB), Calendar (28.5 MB) and pre-join (10.2 MB), and hidden eager views (OneDrive 14.1 MB and others) held most of the heap.
  - heaptrack (SIGKILL at 150 s): 283 MB live; QML creation ~200 MB, type data 36 MB, icons at 2x 18 MB, scene graph 15 MB, Rust 15 MB.
  - Mappings: 273 MB of clean read-only file pages (binary code and constants 106 MB incl. 11 MB .rela.dyn, libLLVM 39, WebEngine 17, Qt) counted in RSS and private.
- #300 (QML): views, dialogs and rows made when first shown; icons at the screen's scale; the call and pre-join windows no longer made ahead (the call window made just after the call's start); Calendar still preloaded but its meeting form lazy. Objects at idle 55,247 → 17,859.
- #301 (native): after 5 min without input and outside calls, and when hidden: malloc_trim + MADV_DONTNEED on clean read-only file pages of the binary and libraries (they stay in the page cache); packed relative relocations.
- Tried and dropped: Calendar made on first use (−9.8 MB, but calendar_week 18 → 115 ms: speed for RAM); the call window from a file of its own (−3.8 MB type data, but +189 qmllint findings); a paced re-trim while away (trimmed every minute, sawtooth 205–247 MB; flatters the sample, dropped); 2 allocator arenas (no gain); releaseResources/trimComponentCache (nothing).

- Result after 10 min idle (linuxlt, release harness builds on main 1faa910e, 5 cold launches each, no other OST running; Teams desktop on testpc1 the same day, its usual idle runner):
  - working set: main 647.0 MB -> 244.4 MB, Teams 359.4 MB: won;
  - private: 589.3 -> 226.0 MB, Teams private working set 216.0 MB (143-230 over its samples): lost by 10 MB;
  - PSS (the scoreboard's idle_ram_mb): 609.2 -> 231.4 MB against Teams' 216.0 MB: lost by 15 MB;
  - committed: 615.3 -> 432.3 MB, Teams private bytes 1059.9 MB: won; idle CPU 0.03% (Teams 1.77%).
- RAM after the same 20 chats: PSS 645 -> 449 MB, RSS 682 -> 487 MB.
- Speed: every row stays a win. Start-up 2.41 -> 1.94 s; slower but still winning: onedrive_root 106 -> 170 ms (Teams 445), search_messages 584 -> 659 ms (Teams 732); call_connect 2.57 s (5 connected) vs main 3.35 s (3 connected) in the same batches (Teams 2.68 s), the echo bot failing half the calls for both builds. The opens right after the away trim: +10-35 ms.
- AC #1 stays open: the scoreboard's idle_ram_mb compares OST's PSS with Teams' private working set, 231 against 216 MB today. Working set and committed memory are won; private is within 10 MB. What's left: the QML that idle OST shows or keeps ready (conversation pane, chat list, preloaded Calendar), Qt's type data for every QML file Main.qml references (36 MB; deferring it needs each lazy view's bindings moved to files of their own, with qmllint findings the baseline doesn't allow), the scene graph (~20 MB), the code pages idle timers touch (~40 MB after the trim).

- (The calendar_week 115 ms above is one launch of that build, which was then stopped.)
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Idle CPU is now 0.13% against Teams desktop's 2.2%. RAM after 20 chats is 1081 MB against Teams' 1139 MB. Idle RAM went from 889 to 667 MB but stays above Teams' trimmed working set, so AC #1 is open (see the notes).

Causes found:
- Idle CPU:
  - The benchmark's PerfTest polled every 10 ms during the 10-minute idle measurement.
  - The account hub re-read and re-parsed every account's files every 5 s, and the account list every 10 s.
- RAM: heaptrack shows QML objects (278 MB) and decoded pictures (114 MB) as the largest heap users, from views made at start (TASK-0505).

Changes:
- PerfTest's pauses are one-shot timers.
- The hub and the account list read only when their files change (backend.hubStamp()).
- Lazy views and popups, and media players made on first use (TASK-0505).
- Teams' private bytes are now logged in its idle sample.

Measured on linuxlt, release builds, 5 runs each: idle 889 → 667 MB and 1.24% → 0.13%; 20 chats 1206 → 1081 MB.

Part 3 (TASK-0518's PR) brought the idle tree from 613 to 522 MB PSS, 909 to 677 MB RSS and 454 to 396 MB committed. Teams desktop that night held 1143 MB of private bytes, with a median private working set of 136 MB.
- No Qt WebEngine at idle. A browser sign-in renews over HTTPS with its refresh token until an hour before the token's 24 hours end (`refresh_token_expires_in`). The web view signs in silently only then, or when a refresh is refused. The shared web profile is made by the first view that needs it.
- 20 MB of pictures in hidden items are decoded only while shown.
- The heap isn't fragmented: glibc shows 0.1-3 MB free in the main arena. #213's figure came from heaptrack counting after a SIGTERM teardown. Trim debug lines now log the heap in use, its free space and the mapped blocks.
- AC #1 stays open: PSS is still compared against Teams' trimmed working set.

Part 4 (2026-12-07; #300, #301; docs/perf/benchmarks.md "Idle memory against Teams desktop: 2026-12-07"):
- Views, dialogs and rows made when first shown (55,247 -> 17,859 QML objects at idle), icons at the screen scale, the call and pre-join windows no longer made ahead; after 5 idle minutes and when hidden, the clean read-only code and constant pages go back to the page cache; packed relocations.
- After 10 min idle: working set 647 -> 244 MB (Teams desktop the same day 359: won), committed 615 -> 432 MB (Teams 1060: won), private 589 -> 226 MB and PSS 609 -> 231 MB against Teams private working set of 216 MB: still lost, by 10 and 15 MB. AC #1 (the scoreboard row, PSS against Teams private working set) stays open.
- RAM after 20 chats 645 -> 449 MB PSS; every speed row still a win; start-up 2.41 -> 1.94 s.
<!-- SECTION:FINAL_SUMMARY:END -->
