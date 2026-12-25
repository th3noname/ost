---
id: TASK-0996
title: Pasted pictures are kept owner-only and deleted after sending and at sign-out
status: To Do
assignee: []
created_date: '2026-12-22T15:18:00Z'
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
A pasted picture (and Attach media's) is written to ~/.cache/ost/pasted/<uuid>.png (since 0.2.0) with default rights (the folder is not made owner-only; files 0644 under the usual umask; temp_dir when neither XDG_CACHE_HOME nor HOME is set) and never deleted: not after its message has gone, not at Sign out. Same treatment as a clip's recordings.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The pasted folder is per profile, owner-only (0700), its files 0600; never the shared temp folder
- [x] #2 Sign out deletes the profile's pasted folder; at start, unnamed leftovers older than 7 days are deleted; deleting never follows a symbolic link
- [x] #3 A pasted picture still comes back with its draft after a restart
- [ ] #4 Tests with red drills for each deletion path and for the rights
- [ ] #5 Per-profile and owner-only, deleted at sign-out, the same way: documents copied for Open in app/Preview, calendar attachments opened with Preview, Report a problem screenshots, Recognition photos of a cancelled capture, the last voicemail audio (scope decided 2026-12-22)
- [x] #6 A test shows another signed-in profile's drafts and unsent outbox messages keep their files when one profile signs out
- [ ] #7 A pasted picture's file is deleted once its message has gone (out of the outbox); one taken out of the box goes at the next start once no draft or outbox entry names it (undo and an upload in flight may still need it), and at sign-out
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Closing sweep 2026-12-24: on main: #1 9913019aa, beb312363 (private_fs.rs::each_profile_has_its_own_folder, ::a_new_file_is_owner_only_and_never_over_a_link); #2 1cc87ffd1, 117887baa (account_files.rs::its_own_unnamed_files_go_at_start, private_fs.rs::the_sweep_takes_only_ours_old_and_unneeded); #3 117887baa (::its_own_unnamed_files_go_at_start); #6 1834da202 (::drawn_pictures_are_the_profiles_own). Not proven: #4 no recorded red drills; #5 calendar attachments, Recognition capture and the voicemail folder untested (ab9bc897e tests feedback and open/ only); #7 no test that a sent message's pasted files go into local_files (backend_chat.rs:14281, :9258).
<!-- SECTION:NOTES:END -->
