---
id: TASK-1074
title: teams-cli keeps a multi-line message's line breaks
status: To Do
assignee: []
created_date: '2026-12-24T06:29:00Z'
updated_date: '2026-12-24T16:59:00Z'
labels:
  - cli
  - 0.6.5
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the send-path audit (2026-12-24, at 14861816f). The TUI offers Ctrl+Enter for a new line (src/tui/compose.rs:208, src/tui/app.rs:326-328) and the CLI send takes newlines, but send_message_with_client wraps the text in <p> without turning newlines into <br> (src/api/chat.rs:2382-2384), unlike the desktop's plain_html (src/api/outbox.rs:863-867). A multi-line message arrives as one run-on line.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A multi-line message from the TUI and from teams-cli send arrives with its line breaks, as the desktop sends it
- [ ] #2 A test of the HTML sent for a three-line message, red without the fix
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
A code trace (send-path audit, 2026-12-24); not yet confirmed or reproduced.

- sh070 slot (2026-12-24 16:00-16:35 UTC, testpc2, OST Test 2, build 6fadc508): aborted at the teams-window gate before any leg. Teams' main window did not appear within 120 s (the tool: "RESULT 4 no Teams main window", work area 1600x852). Nothing was sent or made; cleanup ran and the backstop found only the mute to redo (testpc2 ALL-MUTED). The share and line-break checks still need a slot.

- sh070e slot (2026-12-24 16:45-16:56 UTC, testpc2, OST Test 2, build 6fadc508 = the 0.6.5 share path and teams-cli): Share this file to the chat OST TEST 908, the channel OST test channel (OST Test Team) and two people (OST Test 1 + OST Test 3, which went to the existing group chat of exactly test1/test2/test3, as Teams does) each posted, the dialog closed, the pick was no longer offered after it was picked, and the chat service read each message back with its file. teams-cli's three-line message read back as <p>line one<br />line two<br />line three</p>. Everything was deleted and read back gone (4 messages, 3 OneDrive files); testpc2 muted.
- Not verified in that run: Teams desktop's own view of the shares (the checking tool, tdsee.mjs, exited 0 on NOT SEEN, its screenshots were blank, and the channel check failed at its navigation). A Teams-side recheck is planned for the 20:47 UTC window.
<!-- SECTION:NOTES:END -->
