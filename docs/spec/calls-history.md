# Calls app: header and History

What the Calls app's header and its History list show, and how a call with
a phone number appears there. OST draws them in `desktop/qml/CallsView.qml`.
The rows come from Teams' call history service, read by
`src/api/chat.rs` (`call_history_service`, `call_records`); the call log
stream (`48:calllogs`, `call_history`) is the fallback when the service
can't be read.

## Where the history comes from (TASK-0606, Teams 26304 read 2026-12-09)

- **The service.** Teams' worker reads `GET https://teams.microsoft.com/api/csa/<region>/api/v1/calling/users/me/callhistory?pageSize=100`
  (the chat service aggregator, an AAD token for chatsvcagg; Teams' `Rpr`,
  `callHistorySyncSettings.historicalSyncFetchSize` 100). Older pages: the
  reply's `_metadata.backwardSyncContinuationToken` in `x-ms-continuation`.
  Each message is a call log as the stream has it (`properties.call-log`,
  `messageType` instead of `messagetype`), plus `properties.recordings`
  and, for a call the caller left a voicemail on,
  `properties.voicemail {messageId, voicemailCallId,
  voicemailInternetMessageId, voicemailGroupType, startTime, endTime,
  isDeleted}` (Teams' `voicemailMetadata`; a deleted one is left out).
- **How many.** ECS `callHistoryItemLimits.personal` (100 unless set;
  ost-test1 gets 3000, ost-test3 100 on 2026-12-09), as Teams'
  `hasMoreCallLogsToFetchFromServer`. MC1485056 ("Upgraded call history":
  up to 3,000 records or 6 months; GA by late January 2027).
- **A missed call and its voicemail are one row** (MC1485056): the missed
  call's row carries the voicemail. Its second line stays Teams' label for
  the call ("Missed incoming", 519822 `ie`: a missed row with
  voicemailMetadata keeps calling_history_label_for_missed_regular_call; a
  row with a voicemail that wasn't missed says "Forwarded to voicemail");
  the row's extra-info cell (287061 `ql`, before the date) shows the
  Voicemail glyph (20, red on a missed call). The Voicemail filter keeps
  rows with a voicemail (`isOwnVoicemail || voicemailMetadata`); Missed
  keeps missed calls, with or without one.
- Seen in Teams on the web as ost-test3 (2026-12-09, not yet on the
  upgraded history): its two voicemails from 2026-12-03 still show as two
  rows each, "Missed incoming" and a separate own-voicemail row "Forwarded
  to voicemail" with the voicemail's length (45 s, 15 s). OST follows the
  upgraded (consolidated) history.

The figures were measured in Teams 26304 with ost-test1, on 2026-11-29: the
desktop app on winpc (at 1.5x), and the same build's web client read over
CDP. Sizes are px at 1x.

## Calling several people from the dial box (TASK-0630)

Teams on the web 26304 (ost-test3, 2026-12-09): the dial box takes each person picked as a chip (124.2 × 26 for "OST Test 1": a 24 px picture 2 in, the name 14/16 #424242 8 after it, a 12 px dismiss 4 after the name, 6 to the edge; chips 8 apart, the box #F0F0F0) and the input after them; once the chips fill the line the box grows and the keypad moves down. Call with OST Test 1 and OST Test 2 picked sent one `POST epconv`: a `groupCall` (`isMultiParty`, hostless) on `groupChat.threadId` = ost-test3's existing chat with exactly those two (no chat was created), `participants.to` = both, so both rang (calls-main-app `onStartCall`: every chip's MRI a participant, digits typed as well a `4:` number). OST (`CallsDialPane`, `callBackend.callPeople`): one person calls them as before; several find the group chat of exactly them and you (`picked_conversation`: an existing chat, else a new one through the chat service, as New chat and Forward do) and start its call ringing them (`GroupCallKind::Ring`). A number typed next to chips isn't added (PSTN pending, TASK-0354).

## Header

- The emblem: 28 x 28, radius 3, brand fill (#5B5FC7), with the 20 px filled
  call glyph in white. It sits 20 in and 16 down in the 61 px header (Teams'
  `--vr-header-avatar-size`).
- "Calls": 18/700, line height 24, starting 16 after the emblem (a 12 gap,
  then the title's 4 padding).
- The **Personal** tab: a box 75 wide from 127. Its text is centred, and the
  3 px indicator (51 wide) sits at the header's bottom.

## History heading

- An accordion button 17 in from the pane, 36 tall. In its 20 px icon slot,
  CaretDown 20 filled (open) or CaretRight 20 filled (closed) is drawn at
  12. The triangle starts 25 into the pane.
- "History": 14/700, its text 44 into the pane.

## A row

- 51 tall in the desktop app (48 in the web client), with a 32 px picture, the name (14) and, under
  it, the direction (12, NeutralForeground3). The time or date and the
  duration are on the right.
- The name is Teams' `resolvedDisplayName`:
  - a group call: its chat's topic, else its people;
  - a 1:1 call: the other person.
- On hover the time is replaced by ··· (More actions) and, when you can call
  the person back, **Call**.

### A call with a phone number

The call log names the person by a `4:` MRI (`targetParticipant`
`{"id": "4:+18055550100", "displayName": null}`). Teams treats the person
as PSTN (`isPstn`), with trust level UNFAMILIAR, reason PSTN.

- **Name.** The number as Teams shows a number it holds: "+1 805-555-0100"
  for a North American number, else the number as given
  (`phone_audio::phone_display`). A caller-ID name in the log is kept.
- **Picture.** Teams' picture for a number: the Person 20 glyph, white, on
  mediumturquoise (#48D1CC). The picture is the same for every number and
  theme. The glyph is 20/32 of the circle (a `data:` SVG, viewBox
  -6 -6 32 32).
- **Trust indicator.** The filled person-warning 16 glyph
  (`people-error-16-filled`) in NeutralForeground3, 4 after the name and
  centred on it. The row's accessible name reads "+1 805-555-0100 External
  unfamiliar, Outgoing, …".
- **Call** on hover only with PSTN calling (Teams' `isPstnCallingAllowed`).
  Call and Call back dial the number as the dial pad does
  (`backend.callPhoneNumber`).

## The row's ··· menu

Teams' order (call history row menu `jt`):

1. Call back: a 1:1 call, not yourself. A phone number needs PSTN calling.
2. Chat: not on a phone number (no SMS chats).
3. Remove from view.
4. Add to speed dial: a 1:1 call, not yourself.
5. Add contact: when they aren't a contact.
6. Block, or Unblock once the number is on your block list: phone numbers
   only.
7. Report call.

So a phone number's menu is Call back | Remove from view | Add to speed dial
| Add contact | Block | Report call.

Add contact on a phone number opens the Add contact form with the number
in Phone ("+1 805-555-0100"), as Teams' contact editor does.

Block and Unblock change Teams' block list, the same one as Settings ▸
Privacy ▸ Blocked contacts: `POST {mt}/beta/userSettings/blocklist/manage`
with `{"add": [mri]}` or `{"remove": [mri]}`. OST reads the list when the
app shows. After an accepted change it updates its own copy, as Teams does
(the service can return the old list for a while). A failure is only
logged, as in Teams. Teams and OST share the list: a number blocked in one
reads as blocked in the other (checked live in both directions).

## Details

A row's Details pane (Teams' history item summary) has:

- The picture: 70, at 20, 61.
- The name: 14/700, 23 after the picture, centred on it with whatever is
  under it.
- For a phone number, the **External** badge 4 under the name and 4 in:
  - 24 tall, radius 4, filled NeutralForeground3;
  - the 16 px glyph 4 in, "External" 12/600 4 after it, 6 after the text;
  - its accessible name is "External unfamiliar".
- The buttons, 32 x 32 from 20, 141: Show conversation, View organization (a
  1:1 call), Video call and Audio call. A phone number has only Audio call
  enabled. The others are drawn disabled (#BDBDBD).
- Send a quick message: 183 down, the box 285 wide, Send at its end. A phone
  number has none.
- The divider: 22 under the quick message box, or 21 under the buttons
  without one. The call's timeline card is 23 under the divider.

## Report a concern

For a phone number not yet blocked (Teams' `showBlockCheckbox`), the dialog
adds a **Block** checkbox:

- 24 under the character counter, 32 tall.
- The 16 px box is 8 in, with a 1 px NeutralForeground3 border and radius 2.
- The label is 14, NeutralForeground3, with its text 12 after the box.
- The notice is 28 under the checkbox.

With Block ticked, Report sends the report (middle tier `beta/reports`) and
then blocks the number. The call card names the number with its trust
glyph.

## Harness

`--calls-pstn-test --shots=<dir>` logs `CALLS pstn` lines:

- the header's geometry;
- the phone row and its menu;
- Details' name, badge and buttons;
- the report dialog's Block.

It captures `pstn-*.png` and never sends a report. Further options:

- `--calls-pstn-block` also blocks the number from the menu, checks that
  the menu reads Unblock, and unblocks it.
- `--calls-pstn-block-only` stops once the number is blocked.
- `--calls-pstn-unblock` only unblocks it.
- `--calls-pstn-contact` captures the Add contact form.
