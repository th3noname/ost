# The desktop backend's domain objects (TASK-0589)

The QML-facing backend was one cxx-qt QObject, `Backend` (desktop/src/backend.rs
for its bridge and helpers, backend_qobject.rs for its invokables), with every
property, invokable and signal of the app on it: about 240 properties, 590
invokables and 80 signals in 45,000 lines. This note says how it is split, in
what order, and what the split does and doesn't buy.

## Design

**One QObject per domain, each a QML object of its own in Main.qml, reached by
its id as `backend` is.**

```qml
CalendarBackend { id: calendarBackend }
Backend { id: backend; … }
```

QML reads `calendarBackend.calendarJson` where it read `backend.calendarJson`.

- **Why separate ids, not `backend.calendar.x`:** a sub-object property adds a
  property read to every binding and call that goes through it. Chat-list rows,
  message delegates and the call window's controls evaluate such bindings
  constantly. A sibling id costs the same lookup as `backend` does today: the
  view files reach both through Main.qml's context.
- **Names:** `<domain>Backend`, a name no QML file used before. A delegate's
  `calendar` or `settings` property can't shadow it.
- **Rust:** each domain is a `#[cxx_qt::bridge]` file,
  desktop/src/backend_<domain>.rs, listed in desktop/build.rs (cxx-qt-build
  takes a QML module's bridges from one folder only, so they sit beside
  backend.rs), with its tested logic in backend_<domain>_logic.rs. It holds
  its properties, invokables and signals, the private state only it uses,
  and its invokables' code. It is a child module of `backend`, so it shares the
  engine helpers (`runtime()`, the HTTP client, the caches) as the invokables
  did.
- **Reaching another domain** (backend_domain.rs): each object registers
  itself in a slot when QML makes it (its cxx-qt constructor) and leaves it in
  its Rust half's `Drop`.
  - `CALENDAR.with(|c| …)` runs code on the object, on the Qt thread.
  - `CALENDAR.queue(move |c| …)` queues code to it from any thread, as the
    domain's own async calls do with `qt_thread()`.
  - The core `Backend` has a slot too (`with_core`, `set_status`).
  - The objects are opaque C++ types, so a `Pin<&mut T>` from a slot overlaps
    no Rust memory. A domain's Rust struct is borrowed (`rust()`,
    `rust_mut()`) only for a statement at a time, never across a call into
    another domain.
- **What stays on `Backend`: the account and the app's core.** Who is signed
  in (`signedIn`, the user, the organization, a personal account), the
  sign-in and its renewal, start-up and refresh, the window, the status line
  and toasts. Every other domain depends on these, so they stay on the one
  object the others reach with `with_core`, and the 400 QML reads of
  `backend.signedIn` stay as they are. Also on it: the generic request
  channel (`eventsRequest`/`eventsReply`, which every domain's pages use) and
  the security-checked calls QML is held to by tests (`picture`,
  `appPicture`, `cardImage`, `funImage`, `photoFor`, `emoticonUrl`,
  `fileThumbnail`, `linkHref`, `safeCardHtml`, `safeRichHtml`,
  `randomToken`; desktop/tests/qml_*). Code that is security-sensitive (the
  app host, the sanitizer, tokens) moves as it is, checks included.
- **Native code** that calls Backend by method name (src/native.cpp's link
  handler: `openWebLink`, `refuseLink`) keeps calling the core object.

## Order

One domain per PR, each built, tested and checked live on its own. The smallest
and least shared domains go first, so the pattern settles before the big ones:

1. **Calendar** (`calendarBackend`): the calendar's events and windows, its
   actions, live meetings, attendance reports.
2. **Settings** (`settingsBackend`): this device's and the account's
   settings, policies shown with them, theme, read receipts, translation and
   Editor settings, the update check.
3. **Files** (`filesBackend`): OneDrive, channel files and sharing them,
   downloads, Save as, opening files.
4. **App host** (`appHostBackend`): the TeamsJS and Loop hosts and their
   scripts, the media gate, the Store, apps' details and permissions, tabs.
5. **Chat** (`chatBackend`): chats, messages, compose, channels and teams,
   activity, search, people.
6. **Calling** (`callBackend`): calls and meetings, the pre-join, devices,
   captions, rooms. The largest (about 120 properties and 160 invokables),
   so it may take two PRs.

**Account** is what stays on `Backend` (above).

**Status (this branch):** every domain is an object of its own. Calendar,
settings, files and app host moved first. Chat is all of it now: search,
people, activity and reminders, and the chat list, the open chat's
messages, compose and drafts, scheduled messages, chat, channel and thread
windows, channels and teams, the chat list's sections and communities,
and the chat pushes Trouter brings (`chatBackend`; its state is
`ChatRust`'s). Calling is whole: your devices and media, the call's and
the pre-join's properties, and the code that runs calls and meetings: its
invokables and signals (placing, answering and leaving calls, joins and
the pre-join, mute, hold, sharing and presenting, content sharing,
recording and captions, RTT, the lobby, breakout rooms, transfer and
park, the dial pad, rooms, headsets, Better Together, call waiting, the
Calls app's history) are on `callBackend`, its state (the roster,
presenting, content, captions, the call ids, …) is `CallRust`'s, and the
call engine's handlers in backend.rs (the call events, the roster's
updates, the lobby, consult and transfer, the interpreter) take
`CallBackend`'s thread. OneDrive's sharing (`share_action`, `share_done`)
went to `filesBackend` on the way.

**What `Backend` keeps** is the account and the app's shell: who is signed
in, the sign-in and its renewal, start-up and refresh, the push channel
(it hands chat pushes to `chatBackend` and call events to `callBackend`),
other accounts and their hub, your status, status message and work
location, the window, tray, banners and taskbar badge, the status line
and toasts, links and the security-checked calls (above), feedback and
help, regional formats, Teams Premium's trial, people's names and
presence asked for by MRI, and the emoticon and picture caches every
view shares.

**How the domains reach each other.** Calling and chat read the account
through a few functions in backend.rs (`core_user_mri`, `core_user_name`,
`core_signed_in`, `core_personal_account`, `core_tenant_id`,
`core_window_active`, `core_people_names_json`, `my_mri`), and write to it
with `with_core` only for what the core shows (the status line, toasts,
people's names, the busy spinner, banners). Calling reads the open chat
through chat's accessors (`chat::current_chat_id`, `chat::chats_json`,
`chat::chat_name`) and reloads the chat list with `CHAT.with`. The core
reaches the domains through their slots: `CALL.with`/`CALL.queue` (a
notification's Join, the screen lock turning media off, the headset's
buttons, the Trouter call events) and `CHAT.with`/`CHAT.queue` (the chat
list at start-up and refresh, the chat pushes, a notification's chat).

Each domain PR also moves the logic in its invokables that isn't Qt glue into
plain functions with unit tests (`backend_<domain>_logic.rs`; AC #2, see
docs/testing/coverage.md).

## What the split does to build time

Measured on testpc2 (WSL, 12 threads, `-j 6`, sccache), a debug
`test-harness` build of ost-desktop: one `bool` property added to the
object (its bridge line and its field), built, removed, built, added again,
built. Seconds, median of the three (min–max).

| Change | Whole build | Build script (cxx-qt, Qt's tools, the C++) | rustc (ost-desktop) |
|---|---|---|---|
| Before: a property on `Backend` (main `016be461`) | 396 (395–416) | 284.5 (281.2–300.5) | 111.3 (108.0–112.6) |
| After: a property on `CalendarBackend` | 380 (379–387) | 271.8 (271.6–275.3) | 104.8 (104.5–108.0) |
| main with the qmlcachegen change (below): a property on `Backend` | 240 (238–243) | 125.2 (125.2–127.0) | 112.6 (108.4–112.7) |

## Findings

**The split alone takes about 4% off.** A property on its own domain object
recompiles a smaller generated QObject (cxx-qt's C++ for it and its moc
output), so the build script and rustc each save a few seconds. Everything
else still runs, because any bridge change reruns desktop/build.rs.

**Most of the rebuild is qmlcachegen, which doesn't depend on the backend
at all.** Timing Qt's tools during the same rebuild (a `QMAKE` wrapper that
times each tool; two runs, the "after" tree):

| Step | Runs | Seconds |
|---|---|---|
| qmlcachegen (every QML and JS file, one after another) | 741 | 169–187 |
| rcc | 11 | 6.5–7.3 |
| moc | 23 | 1.8–1.9 |
| qmltyperegistrar | 3 | 0.0–0.1 |
| The rest of the build script (cxx-qt's code generation, the C++ compile, mostly sccache hits) | | about 100 |
| rustc, ost-desktop | | 104–113 |

qt-build-utils reruns qmlcachegen over every QML file, one at a time, each
time the build script runs. Its output can't depend on the Rust objects:
desktop/build.rs deletes the previous plugin.qmltypes first, so the QML is
always compiled without the backend's types. A Backend change therefore
spends about three minutes compiling QML that is byte for byte the same.
**The build change.** qt-build-utils is vendored (vendor/qt-build-utils,
the root Cargo.toml says why) with its QML step changed: one qmlcachegen
check instead of one per file, the outputs kept when a fingerprint of
qmlcachegen's inputs (the tool, the qmldir and the type information beside
it, the module's resource list, every QML/JS file) is unchanged, and the
files compiled on cargo's jobs at once when it isn't. A Rust-side change of
any domain, Backend included, now rebuilds in 240 s instead of 396 s (−39%;
the build script 125 s instead of 285 s). A QML change compiles all of the
QML again, but in parallel.
**A memory limit per QML file (TASK-1017).** The same step reads each
qmlcachegen's own peak memory (from its own wait4, on Linux and macOS) and
names any QML file that needed more than `OST_QMLCACHEGEN_LIMIT_MB` (default
2048) in a cargo warning. Qt 6.10.2's ahead-of-time compiler took 8.9 GB,
every time, for the release branches' single 1.7 MB HarnessTimers.qml
(TASK-0991; `--only-bytecode` 0.09 GB) and a 10 GB build box OOM-killed it;
main is fine since TASK-0866 split that file (the largest is now about
0.7 GB). A build at home only warns, whatever its Qt; CI sets
`OST_QMLCACHEGEN_LIMIT_FAIL=1`, which turns a file over the limit into a
failed build that names it. Each file's measured peak is kept with the
outputs, so a build that reuses them (no QML changed) checks them against the
current limit and switch as well. A qmlcachegen killed by a signal says so,
with the memory it had reached. The vendored crate isn't a workspace member, and
cargo won't build it in place from its own manifest (it sees the OST
workspace above it), so its own tests run from a copy outside the tree:
`cp -r vendor/qt-build-utils /tmp/qbu && cp Cargo.lock /tmp/qbu/ && (cd /tmp/qbu && cargo test ost_)` (its four tests).

## What the split does to start-up and idle memory

Spreading the backend over seven objects spread the code idle OST runs
over more of the binary: 10–15 MB more of its pages came back after the
idle trim, and a cold start took 10–33 ms longer. Release builds now link
with one codegen unit and an order profiled with Intel PT
(desktop/link-order.txt.gz; build.rs gives it to lld when the link takes
it): the functions idle OST runs come first in .text, then the start-up's.
Against the pre-split build that is 128 ms faster to the chat list cold
and lower at idle (docs/perf/benchmarks.md, "The Backend split").
Regenerate the order with tools/perf/link_order_profile.sh when the idle
or start-up path changes a lot; names it no longer finds only lose their
place.
