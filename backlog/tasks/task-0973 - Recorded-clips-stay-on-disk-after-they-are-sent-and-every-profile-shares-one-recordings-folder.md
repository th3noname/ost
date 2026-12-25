---
id: TASK-0973
title: >-
  Recorded clips stay on disk after they are sent, and every profile shares one
  recordings folder
status: To Do
assignee: []
created_date: '2026-12-22T06:41:00Z'
updated_date: '2026-12-24T06:10:00Z'
labels:
  - compose
  - clips
  - privacy
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found while tabulating TASK-0953 (a compose box clip: state x event) for 0.6.2. The recorder writes to ~/.cache/ost/recordings (desktop/src/backend.rs recordings_dir), one folder for every OST profile and account. A clip sent from the box (Conversation sendCompose, sendWithClip) or held and sent for a new chat keeps its local recording there: nothing removes it once the clip is stored and sent, so camera and screen recordings pile up on disk, readable by every other profile on the device (another account added to OST, a second person who signs in). 0.6.0 also left behind the recordings of every clip it ever sent or dropped at a crash. Make the recordings folder per profile, remove a clip's recordings once its message is sent (or the clip is removed), and clean up what earlier versions left. Privacy and disk space: high, right after the compose agent's held work for main.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each OST profile records into its own folder under its profile's cache, owner-only (0700), and remove_recorder_file / save_recording accept only that profile's folder
- [ ] #2 A clip's local recordings (its file, or an edited clip's parts) are removed once its message is sent, from the box or as a held first message
- [ ] #3 At start, recordings left in the old shared ~/.cache/ost/recordings by earlier versions, and recordings in the profile's own folder older than a day that no box or held message uses, are removed
- [ ] #4 Tests for each, with a red drill that leaves the files
- [ ] #5 A clip whose Send was pressed while it was still being stored keeps its recording at a normal quit (TASK-0953, 0.6.2): at the next start it is back in its chat's box (the message's text is that chat's draft), or removed when its chat or account is gone; this needs a record of which chat and account each kept recording belongs to, written when it is kept
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Closing sweep 2026-12-24: #1 on main (beb312363, 9913019aa): src/private_fs.rs::each_profile_has_its_own_folder, ::its_folders_are_made_owner_only_and_old_open_ones_closed. Not proven: #2, no test that a sent clip's files go into its outbox entry's local_files (backend_chat.rs:4847, :9166); #3, the start sweep (117887baa) takes the profile's own unnamed recordings from 1 h old (account_files.rs OWN_MIN_AGE), not a day, and the old shared folder's only from 7 days; #4, no recorded red drill; #5, no record of a kept recording's chat and account and nothing restores it, so the start sweep deletes it (reported to the coordinator 2026-12-24).
<!-- SECTION:NOTES:END -->
