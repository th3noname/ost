---
id: TASK-1012
title: >-
  What a person typed survives a failed send: the chat message, Meet now's
  title, an edit
status: Done
assignee:
  - '@claude-coverage'
created_date: '2026-12-22T23:24:00Z'
updated_date: '2026-12-24T07:17:00Z'
labels:
  - messaging
  - bug
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A few things a person types were dropped when the request carrying them failed: a throttled chat service (its gate holds every call for up to the service's Retry-After), no network, any error. Found by the closed-gate audit on 2026-12-22, present in 0.6.2.

- The title bar's "/chat <person>" message: the box was cleared and closed, and a failed send was only logged; nothing told the person and the text was gone.
- Meet now's title: set once the meeting connects; a failure was only logged, so the meeting ran untitled without a word.
- Editing a message: the edit box closed at once and the edited text was gone if the edit failed; only a generic error line said anything.
- Files with a message: the compose box and the file list were cleared at once; a failed send left no failed message and no retry, only a generic error line.

Fixed for 0.6.3, each in its own commit.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A /chat message that fails is kept as an unsent message the person is told about and can retry, through the same path as the profile card's quick message, the size refusal included; /chat still doesn't open the chat
- [x] #2 When Meet now's title isn't saved the person is told the meeting started without it, with the title they typed in the notice
- [x] #3 Each fix has a test that fails without it, with the service answering 429 and with no network
- [x] #4 A failed edit (a chat message, a channel post or reply) is kept as that message's edit draft, in memory only, and the person is told "Couldn't save your edit. Choose Edit on the message to get it back."; Edit then opens with the draft, even if the message changed elsewhere since; a saved edit or a cancel clears it; never shown in another chat, for another message or for another account
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built so far (the /chat message and Meet now's title, for 0.6.3):
- /chat: TitleBar.qml's sendSlashMessage sends through Main.qml's QuickMessageSender (send(..., stay): their chat isn't opened, as before; kept with the message so a retry doesn't open it either). A failed send is kept in that person's card with Send again and Delete, and Main.qml's onFailed opens the card and says it didn't send; one refused before it went (too long) is kept with why. desktop/tests/tst_title_bar_slash_chat.qml; the API's answer to a 429, to a held gate and to no network in chat_net_tests (a_quick_message_throttled_or_without_a_network_is_an_error).
- Meet now's title: ChatBackend::set_meeting_topic answers meetingTopicNotSaved(thread, topic) on any failure, and for a title over 250 characters, which was dropped silently; MeetNowTitle.qml (Main.qml's window.meetNowTopic, moved so it can be tested) gives back only its own titles, and Main.qml says the meeting started but its title "…" wasn't saved. desktop/tests/tst_meet_now_title.qml; msgactions_net_tests (a_meeting_title_throttled_or_without_a_network_is_an_error).
- Red drills: TitleBar's old direct send fails 2 of the /chat tests; MeetNowTitle without its notice fails the not-saved test.
Still to do: the edit and files-with-a-message parts (criteria 3 and 4), on #887's Conversation.qml and ComposeSend.qml once it's merged.

- Scope change (coordinator, 2026-12-22): files with a message that fail to send (the old criterion 4) moved to the compose agent's 0.6.3 work on the existing return path (rich_failed / returned_draft / compose_returned / returnToBox), so one path returns every unsent message; findings on send_files_in sent to them. A failed edit is kept as a draft rather than reopening the edit box, since the person may be typing elsewhere by then.

Built so far (part 3, the edit draft): a failed edit of a chat message, channel post or reply is kept in memory as that message's edit draft (desktop/src/edit_drafts.rs), keyed by its own chat and message id and guarded by the sign-in session, so an edit still on its way at sign-out keeps nothing and shows nothing; sign-out clears them all. The person sees "Couldn't save your edit. Choose Edit on the message to get it back." and the status line shows no raw request line. Edit opens with the draft: its text, quote, attachments, importance, a recorded clip, local files, removed files and a post's subject come back; cloud files, a Loop component, who may reply and other channels have to be chosen again. A saved edit or a cancel clears it. Tests: edit_drafts (429, saved, cancelled, cleared, another chat or message, a late failure after sign-out) and tst_compose_edit_draft.qml, each red-drilled.
- The title bar's quickSender is now required and its silent fallback to ChatBackend is gone (tst_title_bar_slash_chat.qml makes one without it: none is made).

Codex on #892: the edit draft now puts back the whole edit state as Done left it (importance, the clip and removed clips, removed Loop components, removed files, local files, a post's subject and who may reply; a rich edit's text through RichText's importHtml). tst_compose_edit_draft.qml's round-trip test compares a second Done with the first, field by field; still chosen again by hand: cloud files, a new Loop component, other channels.

Closing sweep 2026-12-24: on main since #890 (152bba02d, fcff69bb4) and #892 (e0f8e2461, f3cc5791f, b79bca095, a2d5bd257), with the 0.6.3 merge-back b766517c5. Proved by desktop/tests/tst_title_bar_slash_chat.qml (test_a_failed_message_is_kept_in_their_card_and_you_are_told, test_one_refused_before_it_went_is_kept_with_why, test_the_sender_is_required), tst_meet_now_title.qml (test_a_title_not_saved_is_given_back_to_tell_the_person), src/api/chat_net_tests.rs and msgactions_net_tests.rs (429 and no network), tst_compose_edit_draft.qml and desktop/src/edit_drafts_tests.rs.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
What a person typed survives a failed send: the chat message, Meet now's title, an edit (field by field) and files with a message are kept or given back with why (#890, #892, merged back from 0.6.3). Proved by the QML tests for the title bar's slash chat, Meet now's title and edit drafts, and by the chat and message-action net tests.
<!-- SECTION:FINAL_SUMMARY:END -->
