---
id: TASK-1070
title: >-
  Share this file sends to every chat, channel and person picked, not only the
  first chat
status: To Do
assignee: []
created_date: '2026-12-24T06:21:00Z'
updated_date: '2026-12-24T21:23:00Z'
labels:
  - files
  - sharing
  - 0.6.5
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the send-path audit (2026-12-24, at 14861816f). The Share dialog's picker takes several chats, channels and people (ShareFileDialog.qml:133; Share sends targets: picked, :164), but picked_conversation returns the first picked chat and ignores the rest (desktop/src/backend.rs:5663-5665 at 14861816f, :5947 on main 3de05e601; reached from backend_files.rs:1996). Chat A and chat B picked: only A gets the file. Chat A and a person picked: the person gets nothing. The dialog closes as if all got it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every picked chat, channel and person gets the file's message, each in its own conversation (people alone together as Teams does it), or the dialog refuses the mix before anything goes, with a word
- [x] #2 When some targets fail, the person is told which ones did not get it; none is sent twice on a retry
- [x] #3 Tests: two chats; a chat and a person; a channel and a chat (each red without the fix); a failed share stays open and is sent once on Share again
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Confirmed in the code (coordinator, 2026-12-24); not yet reproduced live.

0.6.5 list (on main with the 0.6.5 merge-back; not Done until then). Callbar's note, 2026-12-24: Fixed in e3e135a10 (callbar, 2026-12-24), as Teams does it. Teams 26334's share dialog (chat-app, the quick share's submit) sends to one destination thread. A single group chat or channel is used as it is. People go together to their 1:1 or group chat ('This file will be shared to a group chat.'). Once anything is picked, the picker offers no more group chats. In OST's dialog, a chat or channel is now offered only while nothing is picked, and nothing more can be picked after one. The backend refuses a chat with anything else ('A chat or channel can only be shared to by itself') instead of sending to the chat alone. AC #1 is met by its 'or the dialog refuses the mix' branch. AC #2: with one send there is no partial failure. A failed share keeps the dialog open with its error, and Share again sends once (tested). AC #3: two chats, a chat and a person, and a channel and a chat are tested in tst_share_file_dialog.qml and the unit test share_targets_refused, red without the fix. The 'one target failing' case is the single send, which was already right before the fix, so its test can't be red without it. A follow-up task covers a picked chat's members without access.

- sh070 slot (2026-12-24 16:00-16:35 UTC, testpc2, OST Test 2, build 6fadc508): aborted at the teams-window gate before any leg. Teams' main window did not appear within 120 s (the tool: "RESULT 4 no Teams main window", work area 1600x852). Nothing was sent or made; cleanup ran and the backstop found only the mute to redo (testpc2 ALL-MUTED). The share and line-break checks still need a slot.

- sh070e slot (2026-12-24 16:45-16:56 UTC, testpc2, OST Test 2, build 6fadc508 = the 0.6.5 share path and teams-cli): Share this file to the chat OST TEST 908, the channel OST test channel (OST Test Team) and two people (OST Test 1 + OST Test 3, which went to the existing group chat of exactly test1/test2/test3, as Teams does) each posted, the dialog closed, the pick was no longer offered after it was picked, and the chat service read each message back with its file. teams-cli's three-line message read back as <p>line one<br />line two<br />line three</p>. Everything was deleted and read back gone (4 messages, 3 OneDrive files); testpc2 muted.
- Not verified in that run: Teams desktop's own view of the shares (the checking tool, tdsee.mjs, exited 0 on NOT SEEN, its screenshots were blank, and the channel check failed at its navigation). A Teams-side recheck is planned for the 20:47 UTC window.

- sh070 slot (2026-12-24 20:47-20:57 UTC, testpc2, OST Test 2, build 6fadc508): Share this file to the chat OST TEST 908, the channel OST test channel and two people (OST Test 1 + OST Test 3, their existing group chat) each posted. In each case the dialog closed after the post, the chat service read the message back with its file, and Teams desktop (test2's own view on testpc2) showed the share. AC #1 ticked on these three legs and the tests; AC #2 and #3 are left for the coordinator, since the legs don't cover them.
- Correction to the 16:45 note: its three OneDrive files were not proven gone. The deletes answered, but the read-back came out empty, so it showed nothing either way; the same holds for the 20:47 run's three files. The 20:47 run's "two people" message (1798145595393) read back 1 in OST's own list 4 s after its delete. Read on the server, deleted by id if still there, and LEFTOVER logged: slot tidy0845, 2026-12-25 08:45-09:00 UTC. The 16:44 run's files have no ids left; they are listed read-only by name there. From now on sh070 counts a delete only once the server says so, and an empty read-back is NOT PROVEN.

- AC #2 ticked (coordinator, 2026-12-24): a share now has exactly one destination, so "some targets fail" can't happen any more. A failed share keeps the dialog open with its error, and Share again sends once (tst_share_file_dialog.qml).
- AC #3: text changed by the coordinator (2026-12-24), then ticked. The old "each red without the fix" can't hold for the failing-target case, which was right before the fix. Now: the three mixes, each red without the fix, plus a failed share staying open and sent once on Share again. Status stays To Do until the 0.6.5 merge-back is on main, as the notes say; then Done.
<!-- SECTION:NOTES:END -->
