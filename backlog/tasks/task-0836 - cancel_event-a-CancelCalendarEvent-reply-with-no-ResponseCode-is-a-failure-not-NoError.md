---
id: TASK-0836
title: >-
  cancel_event: a CancelCalendarEvent reply with no ResponseCode is a failure,
  not NoError
status: Done
assignee:
  - '@claude'
created_date: '2026-12-15T15:40:00Z'
updated_date: '2026-12-24T06:19:00Z'
labels:
  - calendar
  - outlook
  - bug
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
cancel_event reads the reply's ResponseCode at /Body/ResponseMessages/Items/0/ResponseCode or /Body/ResponseCode and treats a missing one as NoError. So a 200 whose body is empty, HTML or another shape would report the meeting cancelled when Outlook never confirmed it. The release check of 2026-12-15 found the cancel working (200, ResponseClass Success, ResponseCode NoError at /Body), but nothing would catch a reply without a code. The same default is in send_event_update (calendar.rs) and in event_form.rs (save_now's UpdateCalendarEvent, attach_file's CreateAttachmentFromLocalFile, delete_attachment's DeleteAttachment).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 cancel_event fails with a clear message (Outlook didn't confirm the cancel) when the reply has no ResponseCode at either place
- [x] #2 A reply with ResponseCode NoError still succeeds, and one with an error code still fails with that code
- [x] #3 The other owa_action callers that default a missing ResponseCode to NoError (send_event_update, save_now, attach_file, delete_attachment) are treated the same, or the task notes say why one isn't
- [x] #4 Net tests in calendar_net_tests.rs cover each case: no ResponseCode (empty body, HTML, an object without it), NoError, and an error code
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-23 (calendar agent), commit ee222d351 on owa-confirm-0836, main only (no hotfix, agreed with the coordinator):
- owa_confirmed() reads the code at /Body/ResponseMessages/Items/0, /Body, /ResponseMessages/Items/0 and the top. NoError succeeds; any other code fails with that code; no code fails with "Outlook didn't confirm that it could <cancel the event / update the event / save the event / attach the file / remove the attachment>".
- All five callers use it: cancel_event, send_event_update, save_now, attach_file, delete_attachment.
- The one assumption: a reply with no code but ResponseClass "Success" counts as done. DeleteAttachment's test reply has that shape and no live capture exists yet; cal56's leg 7 captures one real DeleteAttachment reply (Teams' own form).
- Not changed: the category check (it reads WasSuccessful, a different answer), left as it is.
- Tests: calendar_net_tests a_cancel_outlook_doesnt_confirm_is_a_failure (an empty 200, an HTML page, JSON without a code: each fails; NoError at /Body and in Items succeeds; ErrorItemNotFound fails with the code). The update, save, attach and remove tests each gained a reply without a code.
- ghbuild harness-tests "net_tests" (run 51281252884): 1421 passed, 0 failed. Red drill (no code taken as success again, run 51285801763): exactly the five tests failed (a_cancel_outlook_doesnt_confirm_is_a_failure, an_event_update_goes_to_outlook_as_its_form_sends_it, a_file_is_attached_with_outlooks_upload, an_attachment_is_removed_and_read, save_now_sends_one_update_without_telling_attendees).

cal56 (2026-12-23 19:19 UTC, Teams desktop 26334.1708.5530.6563, test2, New event, nobody invited): attaching a file saves the event at once, before any Save. Outlook sent CreateCalendarEvent with IsDraft true, SendMeetingInvitations SendToNone, the typed subject, and a SavedItemFolderId, then CreateAttachmentFromLocalFile. It follows that a form someone discards after attaching may leave a draft event in their calendar, unless Teams removes it on Discard. cal56 didn't measure that, because its Close met a prompt it didn't name. cal59 (2026-12-24 03:31 UTC) leg A reads the requests sent on Discard and whether the draft is still in the calendar afterwards. If Teams removes the draft on Discard, OST must do the same.

#918 merged into main (9953e13df, 2026-12-24 06:18 UTC); every criterion holds there.
<!-- SECTION:NOTES:END -->
