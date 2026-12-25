---
id: TASK-1079
title: >-
  Channel posts and thread replies go where the box said: scheduled posts to the
  other channels, thread-and-channel replies with files, a Threads subject with
  files
status: In Progress
assignee: []
created_date: '2026-12-24T06:39:00Z'
updated_date: '2026-12-24T09:09:00Z'
labels:
  - channels
  - compose
  - 0.6.5
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the send-path audit (2026-12-24, at 14861816f; code traces, not yet reproduced). F6: a new channel post with Post in other channels, then Schedule message: Schedule stays offered after channels are picked (ComposeBox.qml:3022) and the chips stay shown (:716), but the scheduled body is built on post_body, which writes crossPostChannels = [] for every channel post (src/api/outbox.rs:565, via src/api/scheduled.rs:31-40); cross-posting happens only in the immediate path (outbox.rs:717-743). The post goes to one channel. F5: the thread pane's Send to thread and channel with files: sendThreadFilesHtml has no also-channel argument (ComposeBox.qml:2764), the Loop message after it goes with false (:2769), and send_files_in never sets shared_in_main (backend_chat.rs:12852-12935). The reply never shows in the channel. F7: in a Threads-layout channel, Add a subject is offered with files (ComposeBox.qml:122); composeState passes it (Conversation.qml:7453), the files check looks only at postKept (ComposeSend.qml:110), and the files path doesn't take next_post (backend_chat.rs:1701-1709). The new thread has no subject, which can ride on a later message instead.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 F6: a scheduled post with other channels picked goes to all of them as Teams does it (read in Teams' code), or Send refuses the mix with a word and the box keeps everything
- [ ] #2 F5: a thread-and-channel reply with files shows in the channel as Teams does it, or Send refuses it with a word and the box keeps everything
- [ ] #3 F7: a Threads-layout message with a subject and files starts its thread with the subject, or Send refuses it with a word and the box keeps everything; the subject never rides on another message
- [ ] #4 Tests for each, each with a red drill
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-24 (test-infra): F5, F6 and F7 fixed on the 0.6.5 list, each on compose's send batch (4dc63716c), each with a test reproduced or proven red first; on main with the 0.6.5 merge-back, not Done until then.
- F6, a scheduled channel post for other channels: the Schedule item is hidden once other channels are picked (as Teams 26334's schedule hook, module 520280), Send refuses a post with both (a 0.6.4 draft included) and keeps the box, and api::scheduled refuses it before any request. Tests: tst_compose_post_schedule.qml, tst_compose_send.qml test_a_scheduled_post_for_other_channels_is_refused_and_kept, scheduled_net_tests.rs a_post_for_other_channels_is_never_scheduled. QML red drill: both QML tests fail without the ComposeBox and ComposeSend lines. Rust drill by bin/drill-verdict: base run 51543589087 "BASE OK: 1 ran, 0 failed"; drill run 51538866514 (both ensure_one_channel calls taken out) "RED: api::scheduled::net_tests::a_post_for_other_channels_is_never_scheduled (2 of 2)".
- F5, a thread reply with files for thread and channel: the files message reaches the thread only (sendThreadFilesHtml takes no channel flag), and Teams' code doesn't settle how it carries files to the channel too, so Send refuses ("Files can't go to the channel too yet...") and the box keeps everything. Test: tst_compose_box_refusal.qml test_a_reply_with_files_for_the_channel_too_is_refused_and_kept, failing before the fix.
- F7, files with a Threads subject: the files message takes no post fields, so the subject was dropped; Send refuses (filesWithSubject) unless the subject is blank or a clip carries it. Test: tst_compose_send.qml test_files_with_a_threads_subject_are_refused_and_kept, failing before the fix and again in the red drill. A chat's own window has no Threads layout, and a channel window's post box has no files path, so neither can drop a subject.
- Commits: on the 0.6.5 list 7cfbdc4ff (F6), 830a520fd (F5), 34f580398 (F7) with the formatting commit 3166e60b7; for main and the merge-back aa383e163, 7c3a13587, 8c558bad6 (branch task-1079-channel-posts). QML suite 263 passed, 0 failed.
<!-- SECTION:NOTES:END -->
