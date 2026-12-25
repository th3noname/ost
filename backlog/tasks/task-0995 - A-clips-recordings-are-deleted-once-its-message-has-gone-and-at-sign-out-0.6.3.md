---
id: TASK-0995
title: >-
  A clip's recordings are deleted once its message has gone and at sign-out
  (0.6.3)
status: To Do
assignee: []
created_date: '2026-12-22T15:17:00Z'
updated_date: '2026-12-24T06:10:00Z'
labels:
  - compose
  - privacy
  - 0.6.3
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A rendered clip (clip-<ms>.mp4) and its recordings stay in ~/.cache/ost/recordings after the message with it has gone, and after Sign out; the folder is shared by every OST profile on the device (since 0.1.0; the folder is owner-only, 0700, since then). Another account signed in later on the same OS user, or another OST profile, can find them. First list everything that writes to that folder (clip recorder, call or meeting recordings, a clip the user saved on purpose) and delete only what the clip recorder made that no draft or outbox entry names.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Everything that writes to ~/.cache/ost/recordings is listed in the task notes, with which of it may be deleted
- [ ] #2 Recordings go to a per-profile folder, owner-only (0700), its files owner-only (0600)
- [ ] #3 A clip's rendered file and recordings are deleted once its message has really gone (out of the outbox), not when Send is pressed
- [x] #4 Sign out deletes the profile's recordings folder
- [x] #5 Deleting never follows a symbolic link, and never leaves the recordings folder
- [ ] #6 Each deletion path has a test with its red drill (sent, sign-out, sweep, a named file kept, a symlink not followed)
- [x] #7 Sign out deletes what can be fetched again for every profile (message pictures, videos, previews, thumbnails, avatars, custom emoji, stickers, banners, tenant settings, app index, hub.json, topn-people.json), with no new paths; a running second profile copes with them disappearing (test)
- [ ] #8 ~/.cache/OST, ~/.config/OST and ~/.cache/ost are made 0700 at every start; OST's own cache files are written 0600
- [ ] #9 The application-menu entry's Up next actions come out at sign-out and at quit once the meetings are over, come only from a signed-in account's calendar, and the file is 0600 if GNOME and KDE still read it so (tested on both)
- [x] #10 downloads.json goes at sign-out; the user's own files in Downloads are never touched (test)
- [x] #11 The log holds no message text, names or links beyond what redact.rs allows (checked; any found is fixed)
- [x] #12 The one-time clean-up runs once per version, deletes only names and folders OST made, never follows a link, and logs counts, not names
- [x] #13 At every start until the old shared folders are gone, recordings and pasted pictures left there by earlier versions that OST named, that no profile's draft or outbox names and that are older than 7 days (an earlier OST may still run in another profile) are deleted; nothing else in them is touched
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Closing sweep 2026-12-24: on main: #4 1cc87ffd1 (account_files.rs::sign_out_never_deletes_an_edited_copy_it_couldnt_move); #5 9913019aa (private_fs.rs::removing_a_folder_never_follows_a_link_in_it, ::only_a_file_right_inside_is_removed, ::the_sweep_takes_only_ours_old_and_unneeded); #7 1cc87ffd1, 1834da202 (account_files.rs::sign_out_takes_what_can_be_fetched_again_and_nothing_of_yours, disk_cache.rs::a_fetched_file_the_sweeper_removed_is_fetched_again); #10 same sign-out test; #11 9dfaf0b58 (log_lint_tests.rs::log_lines_carry_no_account_content); #12, #13 117887baa (account_files.rs::earlier_versions_leftovers_go_once_and_only_those, ::an_unreadable_state_file_deletes_nothing). Not proven: #1 nothing lists what writes to the recordings folder; #2 recorder files are made 0600 only at upload or render (backend_chat.rs:4736-4742), edit parts and frames never, no test; #3 no test that a clip's files go into local_files at Send; #6 no recorded red drills; #8 no test of the 0700 folders at start (main.rs:414) or 0600 cache files; #9 no recorded GNOME and KDE check.
<!-- SECTION:NOTES:END -->
