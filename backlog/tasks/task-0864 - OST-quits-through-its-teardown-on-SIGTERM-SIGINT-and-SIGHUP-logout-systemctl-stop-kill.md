---
id: TASK-0864
title: >-
  OST quits through its teardown on SIGTERM, SIGINT and SIGHUP (logout,
  systemctl stop, kill)
status: Done
assignee: []
created_date: '2026-12-17T06:36:00Z'
updated_date: '2026-12-24T03:09:00Z'
labels:
  - desktop
  - reliability
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
OST has no handler for SIGTERM, SIGINT or SIGHUP, so a session logging out, systemctl stopping its scope, kill <pid> or Ctrl+C ends it at once and skips the teardown after the event loop: web views and profiles closed while QML can take Chromium's replies (TASK-0510), a signed-out account's web storage wiped, an added account's profile removed, the single-instance socket released, and Qt WebEngine shutting down its zygote and renderers and writing its cookies and storage. Found while investigating TASK-0826 (not its cause: SIGTERM and SIGKILL there left nothing).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 SIGTERM, SIGINT and SIGHUP end OST's event loop as Quit does, so the teardown runs; a second signal while quitting ends OST at once
- [x] #2 The handler is async-signal-safe (a byte to a non-blocking, close-on-exec pipe; the GUI thread quits)
- [x] #3 A CI check sends SIGTERM to a test-harness OST with a web page open and requires exit 0, the teardown's log line and no QtWebEngineProcess left
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- native.cpp ost_quit_on_signals(): sigaction handlers for SIGTERM, SIGINT and SIGHUP write a byte to a pipe2(O_CLOEXEC|O_NONBLOCK); a QSocketNotifier on the GUI thread drains it and calls QGuiApplication::exit(0), the tray Quit's call. A second signal restores the default action and re-raises it. main.rs installs it once the QGuiApplication exists. Helpers OST starts exec (handlers reset), so they don't inherit it.
- --quit-signal-test (test-harness only; release builds refuse it, release_builds_take_only_ost_and_qt_options covers it): --check-web's page, staying open. tools/ci/quit-signal-test.sh plus a CI step run it offscreen, SIGTERM it, and require exit 0, the 'quit: web views and profiles closed' line and its QtWebEngineProcess children gone.
- 2026-12-17 winpc (Qt 6.10.2, test-harness debug build): the script passed (views=1 left=0, exit 0, zygote and renderer ended); clippy -p ost-desktop --all-targets --features test-harness clean.

Built so far: SIGTERM, SIGINT and SIGHUP quit OST through its teardown (native.cpp ost_quit_on_signals, a self-pipe to QGuiApplication::exit(0); a second signal ends it at once), --quit-signal-test (test-harness only), and tools/ci/quit-signal-test.sh in CI (SIGTERM to a page-open OST: exit 0, the teardown line, its Chromium processes ended; unreaped zombies in CI's container count as ended). Still open: a live check that a desktop logout (systemd stopping OST's scope) runs the teardown, on linuxlt.

- 2026-12-24 (test-infra, closing check on main c086318e5): ost_quit_on_signals, the teardown line and the CI step (ci.yml, quit-signal-test.sh) are on main. The live logout check named above is not one of the criteria.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
SIGTERM, SIGINT and SIGHUP quit OST through its teardown, as the tray's Quit does.

- native.cpp ost_quit_on_signals(): sigaction handlers write a byte to a pipe2(O_CLOEXEC|O_NONBLOCK); a QSocketNotifier on the GUI thread calls QGuiApplication::exit(0). A second signal ends OST at once.
- CI: tools/ci/quit-signal-test.sh SIGTERMs a test-harness OST with a web page open and requires exit 0, the "quit: web views and profiles closed" line and no QtWebEngineProcess left.
- Not part of the criteria: a live desktop logout (systemd stopping OST's scope) on linuxlt.
<!-- SECTION:FINAL_SUMMARY:END -->
