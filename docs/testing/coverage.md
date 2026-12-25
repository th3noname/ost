# Test coverage

OST's target is **80% of statements** in the Rust code (CONTRIBUTING.md,
"Test"; the OpenSSF Best Practices silver criterion
`test_statement_coverage80`), and for gold **90% of statements and 80% of
branches** (`test_statement_coverage90`, `test_branch_coverage80`). Every
figure is of **app code**: the tests themselves aren't measured.

## How it's measured

The [Coverage workflow](../../.github/workflows/coverage.yml) runs the unit
tests of the engine (`teams-cli`), the desktop backend (`ost-desktop`) and
the video effects (`ost-vfx`) under
[cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov), with the
features CI tests (`teams-cli/audio,video,screencast`), in the same Ubuntu
26.04 container and distribution Rust as CI. Statement coverage is
llvm-cov's **line** coverage: the share of source lines with code that ran
at least once.

**Test code isn't measured.** A cargo-llvm-cov report counts the
`#[cfg(test)]` modules compiled into the crates unless told not to. Test
code runs almost whole, so counting it lifts the line figure (by about 2.9
points on 2026-12-11), and its `assert!`s' failure arms, which a passing
test never takes, lower the branch figure (by about 1.5 points). Neither is
coverage of OST, so both are left out:

- Every `#[cfg(test)]` module, function and `impl` (and the
  `#[cfg(any(test, feature = "test-support"))]` ones: the test server's
  hooks) carries `#[cfg_attr(ost_coverage, coverage(off))]`, and the crate
  roots turn the attribute on under the same cfg. The workflow sets
  `--cfg ost_coverage` in `RUSTFLAGS`; no other build does, so the
  attribute is inert everywhere else. `coverage(off)` is still unstable:
  the nightly branch job has it, and the line job's stable distribution
  rustc takes it for OST's own crates only through
  `RUSTC_BOOTSTRAP=teams_cli,ost_desktop,ost_vfx` (dependencies build as
  stable Rust). A new test module, test function or test `impl` needs the
  attribute too: CI's Lint job (`tools/lint/lint.sh cov`, which runs
  [`tools/lint/coverage_off.py`](../../tools/lint/coverage_off.py) and its
  tests) fails on one without it and says what to add, and
  `python3 tools/lint/coverage_off.py --fix` adds it. A
  `cfg(any(test, <another build>))` item is app code in that build and
  stays measured.
- Code behind a feature no release build enables counts as test code the
  same way: `test-support`, the desktop's `test-harness` and the
  `dev-hooks` it turns on, and `fuzzing`. Every release path builds
  ost-desktop with its default features and teams-cli with `audio`:
  release.yml, `build-deb.sh` (debian/rules), the rpm spec, the AppImage
  and tarball (built from the .deb build), the Flatpak manifest and the
  AUR PKGBUILD. A feature that ever reaches a release build is app code and
  stays measured.
- A program built only with such a feature is test code as a whole:
  [`tools/mock-services`](../../tools/mock-services/main.rs), the
  integration flows' mock services (`ost-mock-services`, a `[[bin]]` with
  `required-features = ["test-support"]`). `COVERAGE_TEST_CODE` leaves its
  folder out by name, and `coverage_off.py` checks both ways: every Rust
  file outside the measured sources that the pattern leaves out must belong
  to a `[[bin]]` whose `required-features` are all test-only features.
- Files that hold only tests are left out by name (`COVERAGE_TEST_CODE`):
  the `*_tests.rs` files, the engine's test server (`src/test_support.rs`),
  the desktop's call-slot lint (`desktop/src/call_slot_scopes.rs`, a
  test-only module) and the QML cache key (`desktop/src/qml_cache_key.rs`:
  build.rs's own code, compiled into the desktop only for the tests that
  recompute it), and the test harness's own checks
  (`desktop/src/net_guard_test.rs`, `desktop/src/video_item_test.rs`,
  `desktop/src/websso_redirect_test.rs`, `desktop/src/backend_identity_mask_walk.rs`: `test-harness` builds only). The same check fails on a test-only module in a file
  of its own (`#[cfg(test)] mod x;`) that the pattern doesn't match.

It runs on every push to `main`, every Monday, by hand, and on pull
requests that change the workflow. The run's summary has the totals and a
per-file table; the `coverage-lcov` artifact has `lcov.info` for editors and
other tools.

**The floor.** The run fails when line coverage is below
`COVERAGE_FLOOR` in the workflow. Raise the floor as coverage grows; never
lower it to make a run pass: add tests instead.

Run it locally (it needs `llvm-cov`/`llvm-profdata` matching rustc's LLVM;
on Ubuntu 26.04 that's the `llvm-21` package):

```bash
RUSTFLAGS="--cfg ost_coverage" RUSTC_BOOTSTRAP=teams_cli,ost_desktop,ost_vfx \
LLVM_COV=/usr/bin/llvm-cov-21 LLVM_PROFDATA=/usr/bin/llvm-profdata-21 \
cargo llvm-cov --lib --bins -p teams-cli -p ost-desktop -p ost-vfx \
  --features teams-cli/audio,teams-cli/video,teams-cli/screencast --summary-only \
  --ignore-filename-regex '(_tests|/src/test_support|desktop/src/call_slot_scopes|desktop/src/qml_cache_key|desktop/src/net_guard_test|desktop/src/video_item_test|desktop/src/websso_redirect_test|desktop/src/backend_identity_mask_walk)\.rs$'
```

## Branch coverage

OpenSSF's gold level also asks for 80% branch coverage
(`test_branch_coverage80`). cargo-llvm-cov measures branches only with
nightly Rust (`--branch`, which builds with `-Zcoverage-options=branch`),
so the Coverage workflow's **branch-coverage** job runs the same tests,
packages and features as the line job with a dated nightly
(`BRANCH_TOOLCHAIN`, moved forward by hand with the sanitizers' and
fuzzing's) and that nightly's own `llvm-cov` and `llvm-profdata`. It runs
every night, by hand, and on pull requests that change the workflow; the
run's summary has the branch figure with the files below left out and with
nothing left out, and the `coverage-branch` artifact has its
`branch-lcov.info` and per-file summaries. A branch is each way out of a condition (`if`,
`match` arms, `&&`/`||`) that llvm-cov instruments; a line can be covered
while one of its branches never runs, so the branch figure sits below the
line figure. It has no floor yet.

First measured on 2026-12-10, with test code counted (the Coverage run
48456006372 of PR #366, on main 860e977): **72.02%** of branches with the files below left out (7,104
of 25,388 missed), **60.19%** with nothing left out (12,421 of 31,203). That
is below gold's 80%; the largest gaps are the call engine's handlers in
`backend.rs` (1,429 branches missed), `src/api/messages.rs` (341),
`src/calling/webrtc_audio.rs` (290), `call_waiting.rs` (218) and
`room_remote.rs` (186).

**App code only** (test code left out, 2026-12-11, the Coverage run
48889669143 of PR #415 on main e37ded6): **76.56%** of branches with the
files below left out (5,512 of 23,514 missed), **61.41%** of all app code
(11,601 of 30,065). Gold's bar is 80% of the first figure.

Run it locally with a nightly that has the `llvm-tools` component:

```bash
RUSTFLAGS="--cfg ost_coverage" \
cargo +nightly llvm-cov --lib --bins -p teams-cli -p ost-desktop -p ost-vfx \
  --features teams-cli/audio,teams-cli/video,teams-cli/screencast --branch --summary-only \
  --ignore-filename-regex '(_tests|/src/test_support|desktop/src/call_slot_scopes|desktop/src/qml_cache_key|desktop/src/net_guard_test|desktop/src/video_item_test|desktop/src/websso_redirect_test|desktop/src/backend_identity_mask_walk)\.rs$'
```

## Testing network code

Most of the engine talks to Microsoft's services. Its tests run the real
request code against a local HTTPS server instead
([`src/test_support.rs`](../../src/test_support.rs), test builds only):

- `MockServer::start()` starts a server with its own certificate authority
  and points the test thread's shared HTTP clients
  (`token_hosts::http_client`, `transfer_client`, `plain_client`) at it.
  They keep every production setting (https only, the redirect policy, the
  timeouts) but resolve every host to the server and trust only its
  authority, which signs a certificate for whatever host is asked for.
- `server.sign_in()` gives the thread a signed-in test configuration in
  place of the user's profile and keyring (`Config::shared`/`load` return
  it, `Config::save` replaces it) and returns a `TeamsClient` over it.
- Routes answer by method and URL prefix (`server.json`, `server.on`,
  `server.sequence`); unmatched requests get a 404 naming them.
  `server.requests()` returns what was sent (method, URL, headers, body)
  for the test to check.

Tests that use it run on one thread (plain `#[tokio::test]`). Nothing they
do reaches the network, the keyring or the real configuration.

The desktop's tests use the same server (`desktop/src/backend_net_tests.rs`,
`work_location_net_tests.rs`): ost-desktop's dev-dependency on the engine
turns on its `test-support` feature, which compiles `test_support` and the
hooks above into test builds only (a release build never has them, and
without a server started on the thread they do nothing). The engine's own
`#[cfg(test)]` stand-ins for files on disk don't apply there, so desktop
tests use it only for code that keeps nothing on disk.

## Device fixtures

Device code is tested against real system services too, private to the
test run: [`tools/coverage/fixtures.sh`](../../tools/coverage/fixtures.sh)
starts a D-Bus session bus, a PipeWire server and WirePlumber in a
directory of their own (their sockets in its `run/`, never a desktop
session's), and adds what the tests use:

- a camera: SPA's `videotestsrc` as a PipeWire Video/Source node in the
  Camera role, `node.name` `ost-fixture-camera` (`OST_FIXTURE_CAMERA_NODE`);
- the desktop portal's Camera interface on that bus
  ([`tools/coverage/mock_portal.py`](../../tools/coverage/mock_portal.py)):
  access granted, and a PipeWire remote to the server above. The Coverage
  job runs the camera tests twice, straight from PipeWire and with
  `OST_CAMERA_PORTAL=1` through the portal (as the Flatpak does).
  Its host app registry (`org.freedesktop.host.portal.Registry.Register`,
  what `ashpd::register_host_app` calls) takes OST's app ID,
  `io.github.RandyNorthrup.ost`, once per bus connection and before any
  portal call, as xdg-desktop-portal does; another ID, a second
  registration or a late one is an error. Started with
  `OST_MOCK_PORTAL_REQUIRE_REGISTRATION=1`, it refuses Camera calls from a
  connection that hasn't registered, so a missing registration fails the
  test. [`tools/coverage/test_mock_portal.py`](../../tools/coverage/test_mock_portal.py)
  checks those rules in the Coverage job.

The tests that need them are in `*_fixture_tests.rs` modules
(`fixture_tests` in the test names) and are `#[ignore]`d, with the reason
"needs the device fixtures", unless built with `--cfg ost_coverage`. The
Coverage workflow installs the fixtures' packages (cached between runs),
runs every other test first with `--skip fixture_tests`, then starts the
fixtures and runs only `fixture_tests` with them, so no other test sees
them; both runs count. To run them anywhere:

```sh
eval "$(tools/coverage/fixtures.sh start /tmp/ost-fixtures)"
cargo test --features video --lib fixture_tests -- --include-ignored
tools/coverage/fixtures.sh stop /tmp/ost-fixtures
```

A file left out below (`COVERAGE_IGNORE`) comes back into the measurement
once its fixtures and unit tests together cover it as well as the
measured app code is covered (the line figure the floor applies to); the
pull request that takes it off the list shows its figures before and
after.
## Integration coverage

The desktop's QObject glue (the `backend_*.rs` domains) runs only in the
app, on its Qt thread. The Coverage workflow runs it there, against
stand-ins for Microsoft's services, and checks what it does: the
integration flows in [`tools/coverage/flows`](../../tools/coverage/flows).

- **The services.** `ost-mock-services` (`tools/mock-services`, a teams-cli
  binary built only with its `test-support` feature) serves each flow's
  answers with the unit tests' `MockServer`: HTTPS for every host, from its
  own certificate authority, with every request recorded. It also seeds a
  throwaway profile with the unit tests' synthetic account
  (`signed_in_config`): example.test addresses, placeholder ids, and tokens
  that say `ost-mock-…-not-a-real-token`. No real tenant, person or token
  is in any flow.
- **Teams' push channel.** The mock services include a mock Trouter
  (`tools/mock-services/trouter.rs`): the negotiate and socket.io session
  replies, then the socket itself, its frames as captured from OST's own
  socket and Teams' (cited in the file): `trouter.connected`, one
  `trouter.message_loss` per tag (a socket.io client gets no stored
  notifications at a reconnect, even under the same endpoint id), acks of
  the activity reports, echoed heartbeats. A flow's `push <secs> <file>`
  step has it send a notification (`{"path": "messaging", "body": …}`) as
  Trouter does, an HTTP request on the socket, and fails unless the app
  confirms its delivery (200) in time.
- **The route.** In a `test-support` build only (compiled in, not switched
  by an environment variable alone), `OST_MOCK_SERVICES` (a loopback
  address) and `OST_MOCK_SERVICES_CA` point every shared HTTP client at the
  mock services, trusting only their authority; WebSockets
  (`trouter::websocket::connect_with_timeout`) go there too, over TLS with
  the built-in roots off and only that authority added, certificates still
  checked against the host asked for. Any other client goes
  through a proxy that doesn't exist, so it fails rather than reaching the
  network. No release has the route: CI unpacks every package and fails
  if any file names `OST_MOCK_SERVICES` (`tools/ci/no-test-support.sh`,
  self-tested in Lint and checked against a real test-support build in the
  Coverage job).
- **A flow** is `routes.json` (the answers) and `steps.txt` (what to do and
  check). The runner (`run.py`) starts the mock services, then the app
  offscreen (`ost-desktop` with `test-harness`, under `cargo llvm-cov run`),
  works through the steps, and quits the app through its harness. Steps
  drive the app with harness commands (`rc js …`), wait for log lines,
  check values the app shows (`expect … == <JSON>`) and check the requests
  the services got (`request`; `norequest` for one that must not be sent,
  `nolog` for a log line that must not appear). `rc watch <backend>
  <signal>,…` logs a backend's signals (an action's answer) for a wait.
  Any miss fails the flow, and any failed flow fails the job; the job
  keeps each failed flow's app log, the mock services' log, the requests
  they got and the pushes they sent (the `flow-logs` artifact, 7 days).
- **Starts.** `restart` quits the app through its harness and starts it
  again on the same profile and mock services, as a user reopening it, so
  a flow can check what one start keeps for the next. `phase <name>`
  changes the services' answers from then on: a route that names that
  phase (`"phase": "<name>"`) answers in place of the others for its
  method and prefix, as when something changed while the app was closed.
  A route that names a header (`"header": {"name": …, "value": …}`)
  answers only requests with it (Teams' sync token, say). `samequery
  <METHOD> <url> <name>` checks that every such request had the same
  value for that query parameter (Trouter's endpoint id across a
  restart), and a flow's `log <targets>` adds to the app's log for it.
- **Time.** Each flow names its own limit (`timeout <secs>`, its first
  step; 120 s when it names none) and fails past it. The workflow gives
  all the flows 10 minutes together (`run.py --budget 600`): a flow that
  would start after that fails instead. The job's summary reports the time
  spent building and running them.
- **Files.** The app's downloads go to the flow's own folder
  (`XDG_DOWNLOAD_DIR`), and `{work}` in a step names that folder, so a
  flow can check a downloaded file's bytes or upload one. Graph's JSON
  batching (`$batch`) is answered request by request from a `batch`
  route.
- **One build.** The unit tests are built with the same features as the
  flows' app (`COVERAGE_FEATURES` adds `teams-cli/test-support` and
  `ost-desktop/test-harness`, test code by the rule above), so the app and
  `ost-mock-services` compile only their own binaries on top of the tests'
  build instead of a second build of everything.
- **Flows so far:** Settings' read receipts (read, then changed and saved);
  the calendar's week (Graph's calendarView, its events shown); and
  OneDrive and Files: every OneDrive view (My files and a folder in it,
  Home, Shared with you and by you, Favorites, Photos and videos,
  Meetings, People, Libraries, the recycle bin), the actions on a file
  (new folder, rename, delete, favorite, restore and delete for good,
  download, upload, who has access, a new link) and a channel's Files tab;
  and chats: the chat list, a chat opened and read, a message sent, pushes
  on the push channel (a new message in the open chat, one in another chat
  that turns it unread, someone typing) and the open chat's menus (a
  reaction, Pin, Rename, Mute, Delete); a chat the chat service fails to
  load (issue #671: its pane says why, and the app-wide error line stays
  down); and a chat made for you while OST was closed (TASK-0707): at the
  next start, the push channel's report of lost pushes, the chat sync
  read from the token the last start kept, the new chat's first page read
  and the chat shown unread, under the same push endpoint.

## Left out of the measurement

Besides the tests (above), only app code that can't run in CI is left
out: it needs hardware (cameras, audio devices, HID telephony headsets,
Bluetooth), a desktop portal, a live Microsoft service, or the Qt thread of
the running app with a signed-in account. These are whole files, matched by
`COVERAGE_IGNORE` in the workflow. Whatever in them
can run without the device (parsers, state) is still tested; the lines
those tests reach just don't count.

**What may be left out.** A file is left out only when it can't run in a
unit test (hardware, a desktop portal, a live service, a Qt scene graph),
or when, after its decisions have moved into a measured and unit-tested
`*_logic.rs` file, what's left is QObject or Qt-thread glue (as
`backend_calling.rs`, `content_share.rs`, `other_device.rs`,
`call_waiting.rs` and `presenting.rs`). A file that is glue mixed with
logic or I/O a test can reach stays measured. The rule doesn't widen to
reach a figure: if coverage lands at 89.x%, 89.x% is reported.

**Both figures are reported.** Every Coverage run prints the line coverage
of app code with these files left out (the figure the floor applies to)
and of all app code (none of them left out), side by side in the run's
summary, and the branch job does the same for branches. Quote both.

| File | Lines (llvm-cov) | Why it can't run in CI |
|------|-----------------:|------------------------|
| `desktop/src/backend_qobject.rs` | ~3,800 | The core desktop backend QObject's QML-facing invokables (the cxx-qt `impl qobject::Backend` block): the account, its sign-in and renewal, start-up and the push channel, other accounts, your status and work location, the window, tray and banners, links and the security-checked calls, feedback and help. Each runs on the Qt thread of the running app with the signed-in account (or the sign-in's web view); a unit test has neither a Qt event loop nor an account. The helpers they call stay in `backend.rs` and are measured; the link, sanitizer and picture checks they wrap are tested by desktop/tests (qml_*) and the engine's tests. It stays excluded for that reason: TASK-0589 moved every domain's code out of it (23,005 lines before the split). |
| `desktop/src/backend_app_host.rs` | ~1,800 | The App host domain's QObject (`AppHostBackend`): its bridge and invokables, which serve OST's app pages (the TeamsJS and Loop hosts' scripts and requests, the media gate), the Store, apps' details and permissions and tabs on the Qt thread against the account's app services. It moved from backend_qobject.rs as it was, checks included; the host's page-side checks are tested by desktop/tests (app_host, media_gate, loop host) and its URL and permission rules by the engine's tests. |
| `desktop/src/backend_calendar.rs` | ~1,700 | The Calendar domain's QObject (`CalendarBackend`, docs/desktop-backend.md): its cxx-qt bridge and invokables, which run on the Qt thread and call the account's calendar services. The decisions they make (which calendar asked, the status line, when to reload, the windows' events, the attendance view's state) are in `backend_calendar_logic.rs`, measured and unit-tested. |
| `desktop/src/backend_calling.rs` | ~7,200 | The Calling domain's QObject (`CallBackend`): its bridge and invokables, which place, answer, join and run calls and meetings over the live calling services (Trouter, the conversation and media services) and drive the real cameras, microphones and speakers (PipeWire, V4L2), the audio test, video backgrounds and filters, avatars and voice and face recognition on the Qt thread. The call engine's handlers in backend.rs stay measured, and so do the decisions of call waiting, presenting, content sharing and other-device calls (call_waiting_logic.rs, presenting_logic.rs, content_share_logic.rs and other_device_logic.rs); device and media code that can run without the devices is tested in the engine (src/calling), and spatial audio's placements in `backend_calling_logic.rs`. |
| `desktop/src/backend_chat.rs` | ~7,900 | The Chat domain's QObject (`ChatBackend`): its bridge and invokables, which load and show the chat list, the open chat's messages, compose, drafts, scheduled messages, chat, channel and thread windows, channels and teams, activity, reminders, search, people pickers and contacts, and handle Trouter's chat pushes, on the Qt thread against the account's chat, search and directory services. The helpers they call stay in `backend.rs` and are measured (the timelines kept and pushed, read marks, unread chats, drafts' parsing, the chat list kept on disk); the suggestions' and results' arranging is in the engine (src/api/autosuggest.rs, search.rs), and the chat list's mark-all-read and compose decisions in `backend_chat_logic.rs`, measured and unit-tested. |
| `desktop/src/backend_files.rs` | ~1,500 | The Files domain's QObject (`FilesBackend`): its bridge and invokables, which list, change, share, upload and download the account's OneDrive and channel files on the Qt thread and hand files to the desktop. An action's kind, a zip's name and where Save as saves are in `backend_files_logic.rs`, measured and unit-tested. |
| `desktop/src/backend_settings.rs` | ~700 | The Settings domain's QObject (`SettingsBackend`): its bridge and invokables, which read and save this device's settings and the account's through Teams' settings services on the Qt thread. What a change touches and how a change is shown before the service answers are in `backend_settings_logic.rs`, measured and unit-tested. |
| `desktop/src/content_share.rs` | ~650 | Presenting content (Whiteboard, PowerPoint Live, Excel Live, Annotate) in a meeting: the Calling domain's QObject (`CallBackend`) invokables and the closures they queue to the Qt thread, and `start_content`, which finds the board or deck and adds the session to the live meeting (it needs a meeting joined over the live calling services, as `backend_calling.rs` does). Excluded with the coordinator's approval (TASK-0657, 2026-12-10): 865 lines, none of them covered, before its decisions moved out. Those decisions (which meeting's content a reply is for, the call window's JSON, how a start, a takeover, a state update or the roster changes the sessions, the boards' and PowerPoint Live's addresses and form) are in `content_share_logic.rs`, measured and unit-tested. |
| `desktop/src/other_device.rs` | ~85 | "You're in this meeting on another device" (TASK-0399): the Calling domain's QObject (`CallBackend`) invokables that read the account's calls on its other devices from Teams' call store on the runtime and publish the banner on the Qt thread. Excluded with the coordinator's approval (TASK-0657, 2026-12-10): 95 lines, none of them covered. Which calls are this device's is in `other_device_logic.rs`, and which store call the banner offers and whether a join is a call elsewhere are in the engine (`api::active_calls`), measured and unit-tested. |
| `desktop/src/call_waiting.rs` | ~690 | Call waiting (TASK-0502): the Calling domain's QObject (`CallBackend`) invokables that accept and decline the second call and bring the held call's window back on the Qt thread, and the code that holds, re-offers, hangs up and restores the live calls in the call slot (a call answered or placed over the live calling services, as `backend_calling.rs` needs). Excluded with the coordinator's approval (TASK-0657, 2026-12-10): 788 lines, 700 of them not covered, before its decisions moved out. Those decisions (when a second call can wait, what keeps the window from turning to it, the first call's hold and taking it back, whose a signaling event is, which ends are the second call's, the held call's roster and raised hand when it comes back) are in `call_waiting_logic.rs`, measured and unit-tested. |
| `desktop/src/presenting.rs` | ~330 | Presenting (TASK-0210): the Calling domain's QObject (`CallBackend`) invokables for presenter modes, sharing's start and stop and give / take control on the Qt thread, the remote control portal's injector session (the RemoteDesktop portal, as `remote_input.rs`), and the queue that sends control commands on the live call's data channel. Excluded with the coordinator's approval (TASK-0657, 2026-12-10): 656 lines, 492 of them not covered, before its decisions moved out. Those decisions (what the call window shows, who a data source is, what a control action or a control plane event does to the control state, which input reaches our screen and which keys are held, how commands wait for their call, the screen a share reports, a presenter's layout) are in `presenting_logic.rs`, measured and unit-tested. |
| `desktop/src/video_item.rs` | 190 | The `VideoFrame` QML item: a scene-graph item that uploads each decoded frame as a texture, so it needs a QQuickWindow on a GPU. |
| `desktop/src/camera_feed.rs` | 133 | The `CameraFeed` QML item: opens a real camera (PipeWire, the Camera portal or V4L2) for the clip recorder and face capture. |
| `desktop/src/clip_mask.rs` | 124 | The `ClipMask` QML item: segments frames from the clip recorder's camera video sink and paints the mask on the Qt scene graph. |
| `desktop/src/lock_watch.rs` | 38 | The machine's lock state from logind on the system bus (`LockedHint`, suspend and resume). |
| `desktop/src/hfp_calls.rs` | ~420 | A Bluetooth headset's answer and hang-up (TASK-0223): OST's calls offered as ModemManager's modem and call objects under its name on the system and session buses, for PipeWire's HFP gateway (`hfp.rs`'s side), and the bus I/O around them: taking and releasing the name, asking the bus who a caller is and who holds the name, and the call objects' signals. Left out under the hardware and system-bus rule, as `hfp.rs` and `lock_watch.rs` are, with the coordinator's approval (TASK-0657, 2026-12-10): 523 lines, 354 of them not covered, before its decisions moved out. Those decisions (whose commands count, the caller id, the modem the gateway reads, how OST's call becomes ModemManager's call states, what asking for the name came to and why the buttons aren't offered) are in `hfp_calls_logic.rs`, measured and unit-tested; `hfp_calls_bus_tests.rs` still runs the objects over a private D-Bus connection. |
| `desktop/src/room_ble.rs` | ~190 | Room audio's Bluetooth discovery and a Teams Rooms device's beacon: BlueZ (org.bluez on the system bus) asked for its objects, discovery started and stopped on the adapter, and the beacon registered as an LE advertisement. Left out under the hardware and system-bus rule, with the coordinator's approval (TASK-0657, 2026-12-10): 344 lines, 211 of them not covered, before its decisions moved out. Those decisions (who wants a scan and when the scan task starts or stops, the rooms and phones heard and for how long, BlueZ's adapters, their power, a device's signal and manufacturer data, the beacon's data) are in `room_ble_logic.rs`, measured and unit-tested. |
| `desktop/src/window_tool.rs` | 27 | The `WindowTool` QML item: asks the compositor (through Qt's native window) whether its window is shown and places it in a layer-shell layer. |
| `desktop/src/key_typer.rs` | 20 | The `KeyTyper` QML item: sends real key events into its own window. |
| `src/calling/call_test.rs` | 1,169 | The Test call: a real call to Microsoft's echo service (live Trouter session and media relays). Its parsing is tested. |
| `src/calling/camera.rs` | 852 | V4L2 camera capture and the camera list. |
| `src/calling/camera_controls.rs` | 361 | V4L2 camera controls (zoom, pan, exposure ioctls). |
| `src/calling/content_camera.rs` | 136 | Frames from a real camera for the content camera. |
| `src/calling/hid_telephony.rs` | 1,213 | USB/Bluetooth headsets' call buttons and lights over hidraw/hiddev, and its device thread. Its report parsing is tested. |
| `src/calling/hfp.rs` | 395 | Bluetooth hands-free audio through PipeWire. |
| `src/calling/audio.rs` | 925 | Microphone capture and speaker playback through cpal. |
| `src/calling/audio_test.rs` | 199 | Settings' speaker and microphone test: plays on the speaker, records the microphone. |
| `src/calling/ringtone.rs` | 103 | Plays the ringtone on the speaker. |
| `src/calling/pw_defaults.rs` | 277 | PipeWire's default audio devices. |
| `src/calling/system_sound.rs` | 318 | Capture of the computer's sound through PipeWire (Include computer sound). |
| `src/calling/screencast.rs` | 500 | Screen capture through the ScreenCast portal and its PipeWire stream. |
| `src/calling/remote_input.rs` | 178 | Remote control input through the RemoteDesktop portal. |
| `src/calling/vaapi.rs` | ~270 | libva loaded at run time and a VA-API display on the machine's GPU render node, shared by the GPU video decoders and encoders. CI's runners have no GPU. The decoders' and encoders' own parsing and bitstream writing are in their files, measured and unit-tested; their GPU tests skip without a VA-API device. |

Line counts are llvm-cov's (lines with code) when the file was left out.

**Measured, but run only with a GPU.** The VA-API decoders and encoder
stay measured (they aren't left out): what they decide from a stream,
a camera frame or the encoder's state runs in unit tests without a GPU
(slice headers, parameter sets, the picture buffer, the parameters each
driver call is given, JPEG headers, NV12 and other surface layouts). What
is left is the GPU session itself, which needs a VA-API device: CI's
runners have none, so these lines count as missed. Their tests (bit-exact
against OpenH264 and the CPU JPEG decoder) run where a device is and skip
without one.

| File | What needs the GPU |
|------|--------------------|
| `src/calling/vaapi_h264_dec.rs` | `Decoder`'s methods: opening it on a render node, `decode` and `decode_nals` (the NAL units handed to a decoder that holds a VA display), `slice`, `start_at_i_picture`, `start_picture` and `activate` (a session of surfaces and a context), `finish_picture` and `render` (the buffers given to the driver), `read` (a surface mapped back), `emit`, `end_session` and `Drop`. |
| `src/calling/vaapi_h264.rs` | `Encoder::new` (its config, surfaces, context and coded buffer), `encode`, `upload` (the frame copied into a mapped surface), `parameters`' driver calls (what they are given is `frame_parameters`, tested), `set_bitrate` and `Drop`. |
| `src/calling/vaapi_jpeg.rs` | `Decoder`'s session, `decode` (the driver calls; what they are given is `parameters`, tested), `read` and `Drop`, and `decode`'s per-thread decoder. |

## The figures

| Date | Nothing left out (app code only from the bold row) | With the files above left out | Floor |
|------|-----------------:|------------------------------:|------:|
| 2026-12-03 (before the tests in TASK-0529..0537) | 51.5% | 51.5% (nothing listed) | none |
| 2026-12-05 (#222, #226, #227, #228, #236 merged, the files above left out (#234); CI run 47451514406) | 72.53% (52,997 of 192,932 lines missed) | 84.37% (25,310 of 161,976 lines missed) | 84% |
| 2026-12-05 (TASK-0536 and TASK-0537's tests (#244), six more desktop files left out; CI run 47480550148) | 75.28% (47,717 of 193,015 lines missed) | 87.93% (19,498 of 161,527 lines missed) | 87% |
| 2026-12-05 (main after #244 merged, head c68981dc; CI run 47500796279) | 75.27% (47,726 of 193,019 lines missed) | 87.92% (19,509 of 161,531 lines missed) | 87% |
| 2026-12-10 (main 860e977 after TASK-0589's split, with PR #366's workflow; CI run 48456006372) | 75.01% (51,114 of 204,568 lines missed) | 87.55% (21,337 of 171,365 lines missed) | 87% |
| 2026-12-11 (main e37ded6 after TASK-0657's tests through #397, test code counted; CI run 48853376941) | 76.04% (50,734 of 211,782 lines missed) | 90.15% (17,206 of 174,680 lines missed) | 87% |
| **2026-12-11, app code only** (test code left out, PR #415 on main e37ded6; Coverage run 48889669143) | **69.88%** (50,102 of 166,330 lines missed) | **87.27%** (16,623 of 130,588 lines missed) | 87.2% |
| 2026-12-21 (main df4d46e60, before TASK-0657's calling tests; Coverage run 50793101129) | 73.78% (48,817 of 186,189 lines missed) | 88.95% (16,221 of 146,781 lines missed) | 87.2% |
| 2026-12-21 (TASK-0657's calling tests, PR #844 on main d96e44fb4; Coverage run 50815030483) | 73.88% (48,687 of 186,433 lines missed) | 89.06% (16,090 of 147,020 lines missed) | 88.9% |

Until 2026-12-11 the figures counted test code too (cargo-llvm-cov's
default); from the row in bold on, only app code is counted ("How it's
measured"). The same run's figures differ by about 2.9 points of lines:
90.15% with test code counted, 87.27% without. The files left out hold
35,742 of the 166,330 lines of app code (21%). Quote the two figures
together, as in the table: line coverage is 87.27% of the app code that can
run in CI and 69.88% of all of it (PR #415's run 48889669143); gold's bar is
90% of the first.

## QML

**No QML coverage figure is quoted: the one FLOSS tool can't measure
OST's QML reliably.** The figures above are the Rust code's only; the QML
(desktop/qml, 362 files, 171,801 lines) is tested by CI's JavaScript tests
of the logic it imports (desktop/tests) and by the app's own checks, but its
line coverage isn't known.

### What was tried (TASK-0553, 2026-12-05)

[qoverage](https://github.com/SanderVocke/qoverage) 0.1.14 (GPL-3.0,
"pre-alpha", line coverage only) is the only maintained FLOSS QML coverage
tool. It rewrites each QML file through Qt's `qmldom` so that object
creation, binding evaluation and JavaScript blocks report to a tracker, and
the app prints the counts when its QML singleton is destroyed. The run used
a test-harness build of ost-desktop, which loads QML from a folder
(`OST_QML_DIR`), on linuxlt (Ubuntu 26.04, Qt 6.10), against CI's two QML
checks: the startup guard (`tools/perf/ci_guard.sh`'s run: start, no
account, the sign-in page) and the video tile test (`--video-item-test`).

What happened, file by file:

| Step | Result on desktop/qml |
|------|-----------------------|
| Instrument, as released | 68 of 362 files skipped ("Failed to parse"): 102,222 lines (59%), Main.qml among them. qmldom's AST dump doesn't escape string literals and regular expressions (QTBUG-116618), and qoverage's workaround covers only some cases: a regex with `<`, `>` or `&`, a string ending in `\"`, a multi-line string, a control character, a template literal or a quoted property name breaks it. |
| Instrument, with a stricter escape of those values (a local patch, not upstream) | All 362 files instrumented (2 minutes; 21 minutes as released, which also stalls for minutes when it searches for qmldom without `--qmldom`). |
| Load the instrumented QML | 19 instrumented files are no longer valid QML: 62,484 lines (36%), among them Main.qml, CallWindow.qml, Conversation.qml, SettingsView.qml, MeetingForm.qml and HarnessTimers.qml. The rewrite breaks arrow functions with expression bodies inside other expressions (`[() => openCalendar(), null]`); OST's QML has 7,464 of those. With Main.qml broken the app doesn't start at all. |
| Run CI's checks with those 19 files left uninstrumented | Both pass. Startup to the first frame takes 49.6 s, against 14.9 s for the same QML uninstrumented from a folder and 1.4 s compiled in (same build, linuxlt idle): every constant binding (`width: 600`) becomes a JavaScript block that reports to the tracker, so the QML measured doesn't run as the shipped, compiled QML does. |
| The figure | 5,711 of the 67,405 lines qoverage tracks in the other 343 files ran (8.47%); 134 of those files ran at all. The 19 broken files can't be measured, and signal handlers written as arrow functions (`onPicked: i => …`, 1,536 in OST's QML) aren't tracked in any file. |

So the only number it gives covers 64% of the QML, counts declarations as
covered when objects are created, misses handler bodies, and changes how
the measured QML runs. It doesn't support a whole-project figure, and
OpenSSF's `test_most` stays unmet: CI's automated runs exercise little of
the QML beyond start-up (the harness's other checks need a signed-in test
account, so they run on the test machines, not in CI).

The other options weren't tried. igouss/qmlcoverage is a prototype
superseded by igouss/qtdeclarative-coverage, a fork of Qt's qtdeclarative
that adds a coverage debug service (QTBUG-151755, last changed 2026-11):
using it means building a patched Qt for CI, so it's a path for later if
the service lands in Qt itself. mutaphysis/qml-tools last changed in
January 2023 and uses Qt's private APIs.

To repeat the trial: `pip install qoverage`; copy desktop/qml; `qoverage
instrument --qmldom <its bundled qmldom> --in-place --glob './**/*.qml'` in
the copy; run a test-harness ost-desktop with `OST_QML_DIR=<copy>`,
`QML_IMPORT_PATH=$(qoverage --importpath)`, `QT_QPA_PLATFORM=offscreen` and
CI's arguments; then `qoverage collect --files-path <copy> --input <log>
--report report.xml`. qmlformat finds the files the instrumentation broke.
