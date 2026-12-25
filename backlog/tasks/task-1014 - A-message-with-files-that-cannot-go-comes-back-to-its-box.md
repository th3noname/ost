---
id: TASK-1014
title: A message with files that cannot go comes back to its box
status: In Progress
assignee:
  - '@compose-agent'
created_date: '2026-12-23T00:21:00Z'
updated_date: '2026-12-23T02:44:00Z'
labels:
  - chat
  - compose
  - reliability
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
When a message with files (from a chat box, a chat window, the Shared tab or a channel reply) could not be sent (HTTP 429, no network, a failed upload, a full OneDrive), the client only showed a cut-off raw error: the text, quote, delivery option and file list were gone, with no failed bubble and no Retry. Teams keeps such a message. It should come back the way a rich message that cannot go does.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A message with files that cannot be sent comes back into its chat box: text or formatted text, quote, delivery option and files, after anything typed since; never into another chat or under another sign-in
- [ ] #2 When another chat is open, the text goes into that chat draft and the files into that chat kept box, back when the chat is opened
- [ ] #3 A clear sentence replaces the raw error; a full OneDrive keeps its banner and the message still comes back
- [ ] #4 A file already uploaded before the failure is not uploaded a second time on the next Send
- [ ] #5 When the server may have taken the message (a timeout or a 5xx after the post), the text and files still come back and the client says to check the chat before sending again; HTTP 429 and no network count as not sent
- [ ] #6 Chat box, chat window, Shared tab and both channel-reply paths use the same return
- [ ] #7 Tests fail without the fix: HTTP 429, no network, a lost answer, a failure part-way through the uploads
- [ ] #8 A channel reply's draft shows in Drafts under Channels with its channel's name and opens its post in its channel; the status sends people to Drafts only where that shows the text (a threads channel's reply)
- [ ] #9 The status names up to three files, then the first three and how many more
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. send_files_in: keep each file line; on any failure hand the message back through give_back (the path a scheduled message that Teams refused takes): text or formatted text, pictures, quote, delivery option, and the files, those uploaded already as "uploaded:" lines with their records.
2. A box showing the chat claims it (take_returned now says whether it won, so one box only; a window's box when the main window isn't showing that chat). Otherwise the text goes to the chat's kept draft and the files are kept per chat (only while OST runs, under that sign-in) for the box that arrives there next (take_returned_files).
3. Classify the failure: before the post, 429 or refusals, and no network (no connection) count as not sent; a timeout, a dropped connection or a 5xx after the post may have gone, so the message still comes back and the status says to check the chat first.
4. QML: returned_files.mjs merges returned lines into the box (local, uploaded, reshare, cloud) and gives the line each path sends.
5. Tests: Rust (classification with real reqwest errors, records, draft, kept files, a source check of every caller) and Node (merge, lineFor, Conversation wiring); a red drill for each.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- A channel reply's uploaded pictures are now removed only once the message has gone; on failure they come back with it (a one-line move).
- Cloud files are shared again on the next Send (no copy is made); only files from this device keep their upload record.
- A chat window's box takes a returned message only when the main window isn't showing that chat; the Shared tab has no box, so its files go to the chat's box or are kept for it.
- Kept files are memory-only and cleared at sign-out (seal_signed_out_drafts).
- The failure log line carries no error text (it can name a file): posted and throttled only.

- Review round 1:
  - An uploaded record carries the file's size and modification time as uploaded. At the next Send a file changed since, gone, or unreadable is uploaded again.
  - A channel post's reply box (ChannelPosts, PostThread) doesn't take a returned message: only a thread view or pane showing that post does. Otherwise the status says what is true: its text is in Drafts, and it names the files to attach again. Files aren't kept for a reply key. Having the reply boxes take it back would need their own uploaded/record handling, and reopening a closed reply box: left for later.
  - A file removed from the box loses its record (ReturnedFiles.only), so adding it again uploads it again. Going to another chat keeps the record with the chat it was kept for.

Round 2 (coordinator review):
- An upload's time (ns, above 2^53) goes to the box and back as a string: as a number JavaScript rounded it (1797900000123456789 to ...800), so the record never matched and every retry uploaded again. A time that isn't a string is dropped in the box (uploaded again). Node test with "1797900000123456789" through merge, lineFor and leave/arrive (JSON both ways); Rust test with that exact file time (set_modified) and the number form refused.
- Drafts: a reply's draft (channel;messageid=post) had no name ("Chat"), sat under Chats, and a click selected a chat of that key. Now named "Team > Channel" (draft_row_name), under Channels (draft_keys.mjs), and opened as a message link (its channel, then its thread: a threads channel's thread pane keeps the reply's draft, so the text is in its box). A posts channel's reply box keeps no draft, so the status says "Its text is in Drafts." only for a threads channel's reply.
- Names: more than three files name the first three "and N more".
- --draft-reply-test harness mode checks Drafts live (row, Channels chip, opened thread with the text).

Round 3 (coordinator review): a posts channel's reply boxes (ChannelPosts, PostThread) keep no drafts, so a reply's text would still have been lost there. A reply box opening empty now takes its post's kept draft (DraftKeys.takeKept: setDraftState with draftJson); the draft stays kept until the box is empty again (sent or emptied: ComposeBox onEmptyChanged -> DraftKeys.boxEmptied), so a box closed by accident gets it back next time. PostThread skips it for a threads channel (its Conversation keeps the draft) and forgets the key when it switches posts. "Its text is in Drafts." is now said for any reply with text. --draft-reply-test=<channel> covers a posts channel too.

Box fixes (2026-12-23 UTC): the first commit did not compile (send_files_in moved editor_html before files_back_draft borrowed it; now editor_html.as_ref().filter). Round 3 added one unqualified chatBackend access in ChannelPosts, PostThread and ComposeBox each; each offsets it by reading a context JSON property once where it read it twice (same behaviour). no_network_means_not_sent kept its listener bound (the request timed out instead of being refused); it closes the port first now.
<!-- SECTION:NOTES:END -->
