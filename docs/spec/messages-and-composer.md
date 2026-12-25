# Message timeline, hover bar, message menu, reactions and compose box — Teams desktop behaviour (spec)

Source: the Teams client itself (build 26276.513, Windows desktop). Its
modules were read from the published client bundles and from the data-layer
web worker (`precompiled-web-worker-inner_*.worker.js`). Module ids are given
so this can be re-checked against later builds. Strings are the en-us texts.
They were resolved from Teams' obfuscated string keys
(`k` + base36(poly131(`"ns:key"`) mod 2^40), module 263249), using the
locale store of the running app.

"Live" values are tenant settings read read-only from the running Windows app
on winpc (signed in as ost-test1) through `coreSettings.get(category)`. Every
setting is named so the defaults can be compared. The running window showed a
channel Page tab during this work, so no message list, hover bar or compose box
was in the DOM. All layout numbers therefore come from the code and its
Griffel CSS (Teams sets `1rem = 10px`), not from measuring the live window.

---

## Components (module index)
| area | module(s) |
|---|---|
| Timeline item pipeline: grouping, dividers, read-receipt status | 434910 (`Vt` → `wt` → `jt`), item types 991060, type→item 117701, control test 770846, message types 201110 |
| Chat message renderer (avatar, header, bubble, tombstone, hover popover) | 318259 |
| Comfy message layouts | 299246 (others, `ChatMessage`), 299320 + styles 213860 (own, `ChatMyMessage`); compact 268752 |
| Timestamp formatting | 221891, formats 494393, constants 59423 |
| "Last read" divider, jump buttons | 497560, 210311 |
| Control/system message strings | 75579 |
| Message states (edited, failed, important) | 436560, 533020, 924964, 4584 (undo delete), 317519 (failed-message actions) |
| Typing indicator | 866494, 924321; worker inner_c / inner_d |
| Channel post reply summary | 693292, 661183 |
| Hover toolbar | chat 318259 (`qc`/`Vl`), channel 456275, action list 344274, buttons 706871, quick reactions 547607/585676/348213 |
| Right-click menu | 736982 |
| Message ··· menu | 629737 (registry `Ui`, `$i`/`Mt`/`Wt`), context 185439, chat permissions 263162, channel permissions 236668 |
| Reactions | summary 226455, channel wrapper 1975, mutation 21117, toggle 573742, limits 217146, who-reacted 833469, picker 940673/205928 |
| Compose box | 266342 (simplified compose), 899468 (classic toolbar), 111774 (formatting bar), 332416 (send/post), 930874 ("+" flyout), 916609 (attach), 505584 (fun picker), 648927/871091 (delivery options), 920642 (schedule send), 198077 (pre-send checks), 930187 (@mentions) |
| Keyboard shortcuts | 504800 (Windows keymap class `P`), lookup hook 714901 |

---

## 1. Timeline: what gets rendered (434910)
- Messages are de-duplicated by `from + (clientMessageId || id)`. When
  `enableContentHashAsMessageDedupeKey` is on, `_contentHash` is added to the key.
- The array is processed **newest first**. The list renders
  `orientation:"bottom-up"` (324895).
- Item types (991060):
  `ConsumptionHorizon=0, Control=1, Divider=2, Message=3, RecordingMessage=4, TranscriptMessage=5, LocalRecordingMessage=6, SmartCard=7, MeetingOrientationSmartCard=8, FollowedMeetingTopicsCard=9`.
- Any `messageType` matching `/^(Event|Control|ThreadActivity)/` is a control
  message (770846).
- **Visible message types** (`Lt`, wire names from 201110):

| chat kind | visible types |
|---|---|
| 1:1 (`st`) | `Text, RichText, RichText/Html, RichText/Contacts, RichText/Files, RichText/Sms, RichText/Location, RichText/Media_Card, Collaborate, ThreadActivity/ConsentInvites, Embed, ThreadActivity/FileAdd, RichText/Media_AudioMsg, RichText/UriObject, RichText/Media_GenericFile, RichText/Media_Video, Poll, RichText/ScheduledCallInvite, SmartCard, Event/Call, RichText/Media_CallRecording, RichText/Media_LocalRecording, RichText/Media_CallTranscript, ThreadActivity/MessageMoveStarted, ThreadActivity/MessageMoveCompleted` |
| group (`Ke`) | the 1:1 set plus `ThreadActivity/AddMember, CreateThread, DeleteMember, TopicUpdate, PictureUpdate, ThreadShared, ImmersiveStarted` |
| meeting (`bt`) | the group set plus `ThreadActivity/MemberJoined, MemberLeft, MemberRenamed, OriginalDisplayNamesRestored, MeetingPolicyUpdated, RichText/Media_MeetingObjects` |
| threaded (ConvUX) channel | also `ThreadActivity/ModalityUpdate` |
| any | `ThreadActivity/ShowChatHistory`; `AddCustomApp/DeleteCustomApp` when `enableAppControlMessages` is on |

- **Always hidden**:
  - `ThreadActivity/PinnedItemsUpdate`: 75579 has a renderer for it (JSON `{userId, eventtime, operation}`, "<0> pinned a message."), but the visible types leave it out; pinning a message shows only the pinned banner on Teams desktop (testpc1, 2026-12-09).
  - Messages that are only whitespace and have no files.
  - A deleted message, unless one of these is true: `deletionInfo.canBeUndeleted`, `isDeletedByAdmin`, it was hard-deleted for data spillage, `deletionInfo.showMessageAsDeleted`, it has replies, or it is the open reply-chain root.
  - A deleted targeted message.
- **Synthetic rows**:
  - `retention_deleted` → "We've deleted older messages due to your org's retention policy. Learn more" (Learn more: https://go.microsoft.com/fwlink/?linkid=2099839; "Older messages were deleted due to an org's retention policy." in a federated chat), the Chat icon: at the top once the oldest page is in (or with no messages) while the thread's `retentionHorizonV2` is above 0 (212529 `an`, TASK-0614).
  - `partial_history` → "You won't see messages that were sent before you joined the chat." (Info icon): only in a chat's **reply chain** (threading in chats) when the chat's history was partly shared and the chain's root is older than your `shareHistoryTime` (212529 `rn`); the main chat says it in the AddMember control message instead.
  - Smart card at the "Last read" position.
  - Meeting orientation card.
  - Followed-topics card.

## 2. Grouping ("attached") (434910 `mn`, `En`, `Tn`)
- **Threshold: 5 minutes** (`Ot = 5` × `Kv = 60000` ms). A message joins the
  previous one when
  `cur.originalArrivalTime − prev.originalArrivalTime ≤ 5 min`.
  The check is between **consecutive messages**, not against the first message
  of the group, so a group can go on indefinitely.
- **A group breaks** when any of these is true:
  - the current message is pending (Sending/Retrying), unless auto-send is on (`enableAutoSendV2`, live true);
  - the sender (`from`) differs;
  - either message is a control message;
  - a bot sends on behalf of a different person (`onBehalfOf` with `mentionType:"person"`);
  - `appMetaData.id` differs;
  - either message is `RichText/Media_CallRecording`;
  - `sharedFromMessageId`/`sharedToMessageId` is set;
  - either arrival time is missing;
  - in chats (and in threaded channels with `enableReplySummaryPostDetachmentInThreadedChannels`, live true), either message has replies;
  - **a date divider or the "Last read" divider falls between them** (`isShortIntervalSend: !dividerPresent && mn(...)`).
- **`attached` value** (`En`):

| value | meaning |
|---|---|
| `false` | standalone. Also forced when this message or its neighbour was deleted by an admin or for data spillage |
| `"top"` | first message of a group |
| `true` | middle of a group (rendered as `"center"`, 318259 `ni`) |
| `"bottom"` | last message of a group |

  `bubbleAttached` also splits a group where a single image without a bubble
  sits next to a normal bubble (`Dt`).
- **Header visibility**:
  - **Author name**: shown only when `attached` is `false` or `"top"` (299246). On **own messages it is always screen-reader only**, so no name is visible (299320).
  - **Avatar** (others only, 318259 `_p`): shown when `attached ∉ {true, "bottom"}`. In comfy density it is never shown on own messages. Also hidden for admin- or spillage-deleted messages, in multiselect mode, and in a lobby chat for non-admins.
  - **Timestamp**, with `enableChatRefreshPersistentTimestamp` (live true): on the name line, visible only on `!attached || "top"`, and screen-reader only otherwise. With the flag off it sits beside the message and appears on hover/focus.

## 3. Layout and responsive widths (299246, 299320/213860, 318259; container queries)
- **Alignment**: others are left-aligned with an avatar column. Own messages
  are right-aligned (`justify-content:flex-end`) and have no avatar.
- **Vertical gap**: 12px padding-top at the start of a group, 2px inside a group.
- **Bubble**: radius `--borderRadiusLarge`, border `1px solid --colorTransparentStroke`,
  padding `6px 15px 8px`.
  - Others: `--colorNeutralBackground3`.
  - Own: `--colorBrandBackground2` (light), `#2B2B40` (dark).
  - Grouped corners: only the **inner** side is squared where grouped bubbles meet (the left for others, the right for yours): `top` → the inner bottom corner 0; `center` → both inner corners 0; `bottom` → the inner top corner 0. Measured on the web 2026-12-09 (others: pixel rows at the join; yours: `border-radius` 6 6 0 6 then 6 0 6 6), TASK-0615; the code read earlier suggested all four.
- **Text**:
  - Body: `--fontSizeBase300` (14px), `word-break:break-word`.
  - Name and time: `--fontSizeBase200`; time colour `--colorNeutralForeground3`.
  - Name line: flex, baseline-aligned, `column-gap:8px`, `margin-bottom:2px`.
  - Details ("Edited"): `--fontSizeBase100`, line-height 12px, gap 6px.
- **Max width** (by the width of the message-pane slot container):

| | root | body ≥480px | body ≥720px | without avatar/status: <480 / ≥480 / ≥720 |
|---|---|---|---|---|
| others | `calc(100% − 70px)` | `calc(100% − 142px)` | `calc(100% − 198px)` | `calc(100% − 54px)` / `−118px` / `−158px` |
| own | `calc(100% − 66px)` | `calc(100% − 142px)` | `calc(100% − 160px)` | `calc(100% − 52px)` / `−124px` / `−140px` |

- **Side margins**:
  - Others without an avatar: 16px / 24px (≥480) / 40px (≥720).
  - Own without a status icon: 14 / 18 / 58px; own with status: 38px at ≥720.
  - Avatar: 32×32 at ≥480; avatar column 16 / 24 / 40px.
- **Body `--width` variable**, by container width (rem ×10 = px):

| container | 0 | 240 | 290 | 320 | 360 | 375 | 414 | 480 | 640 | 720 | 768 | 834 | 947 | 1000 | 1024 | 1280 | 1350 | 1440 | 1500 | 1680 | 1920 | 2048 | 2560 | 3840 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `--width` (rem) | 11.3 | 11.4 | 16.4 | 19.4 | 23.4 | 24.9 | 28.8 | 26 | 42 | 44.4 | 49.2 | 55.8 | 67.1 | 72.4 | 74.8 | 100.4 | 107.4 | 116.4 | 122.4 | 140.4 | 164.4 | 177.2 | 228.4 | 356.4 |

  The values follow (breakpoint − offset)/10 with offsets 126 / 220 / 276
  (574122, 7260).
- **Measured** (Teams on the web, 2026-12-09, TASK-0615; panes 440, 680, 840, 1012, 1160 and 1372 px):
  - The list keeps 14 px for its scroll bar; its runway is at most **1042** wide with 32 px padding (14 under 480), centred in a wider pane, so every message, control row and button moves in by half the rest. The message "root" (W) is the runway's content width, `min(pane − 14, 1042) − 32` (− 14 under 480).
  - Others: picture column 40 (≥720), 24 (480–719) or 16 (< 480): the 32 px picture (28 under 480) then overlaps the bubble by 8 / 12 px. The picture sits 1.8 under the bubble's top. Body max width W − 198 / − 142 / − 70; without a picture W − 158 / − 118 / − 54.
  - Yours: the bubble's right edge is 72 / 32 / 28 from the pane's edge, with or without the status icon (root margin 38 with it, 58 without, at ≥720; 0 / 18 and 0 / 14 below); max width W − 198 / − 142 / − 66.
  - Control and call rows: the icon 6 in from the column's edge at ≥720 (at the edge below), the text 40 in (32 below).
  - **1:1 chats hide others' pictures below 720 px** (`mi` is live): the bubbles start at the column's edge (pane 680: x 32, max W − 118).

## 4. Timestamps (221891; formats 494393)
- Formats:
  - `Hw` = hour:minute.
  - `yf` = weekday long.
  - `YQ` = day/month numeric.
  - `Gv` = d/m/yy.
  - `oJ` = day + month long.
  - `zc` = day + month long + year.
- **Date part `Yq`**:
  - today: "Today" only when `isTodayVisible`, otherwise empty (aria: "Today at");
  - yesterday: "Yesterday" (aria: "Yesterday at");
  - less than 7 days ago (`ZQ=7`): the weekday. The days are whole days (date-fns `differenceInDays` in Teams 26304's 866788 `r`, unless `isAvoidingAmbiguousWeekday`, which counts calendar days), so a week ago at a later hour than now is still the weekday: on winpc at 3:35 AM on 12/2, a post from 11/25 8:07 AM is "Wednesday 8:07 AM" (TASK-0450);
  - same year: `YQ` (`oJ` when long);
  - otherwise `Gv` (`zc` when long).
- **`r6`** = `"<date> <time>"`.

| where | format |
|---|---|
| message header (comfy, persistent-timestamp flag on, live) | `r6`: "10:32 AM", "Yesterday 10:32 AM", "Monday 10:32 AM", "11/6 10:32 AM", "11/6/25 10:32 AM". Compact, or flag off: time only |
| header tooltip (`<time title>`) / aria-label | `r6` with `isAriaLabel`: "Today at 10:32 AM", "Yesterday at 10:32 AM", else the long date with the weekday, "Friday, December 4, 2026 11:25 PM" (`zc`); the aria-label adds a full stop. A grouped message's time is screen-reader only, with the same aria-label (measured on the web 2026-12-09, TASK-0614; OST `Theme.messageStampLong`) |
| control-message time | `r6` |

- **A post's thread** (the post view and thread windows, Teams 26304 on winpc, 2026-12-02, TASK-0450): the post's and each reply's header and each call row use `r6` alike, so yesterday's call rows read "Yesterday 9:23 AM   Meeting started" and "Yesterday 2:20 PM   Meeting ended: 31s" (aria "Meeting started at Yesterday 9:23 AM"). OST: `MessageHost.conversationStamp` for all three in PostThread, ChannelPosts and DiscoverView.
- **Where each place's date comes from** (Teams' web bundles as loaded on winpc, 2026-12-02, TASK-0451). None of Teams' callers sets `isAvoidingAmbiguousWeekday`, so every weekday below counts whole days. OST keeps the rule in `desktop/qml/message_date.mjs` (`dayKind`, tested by `desktop/tests/message_date.test.mjs`) and the `r6` text in `Theme.messageStamp`.

| where | Teams | OST |
|---|---|---|
| chat message header (453026 `timestamp`) and chat call / control rows (624860) | `r6` | `Conversation.stamp` = `MessageHost.conversationStamp` = `Theme.messageStamp` |
| date divider (893740 `timestamp-divider`) | `Yq` with `isTodayVisible`, `isLongDate`, from the message under it | `MessageHost.dayLabel` |
| search results, message card time (70312 `cY`) | `r6` with `isTodayVisible:false` | `SearchView.when` |
| search results, group chat card's last message (70312 `V5`) | time today, M/d, M/d/yy: no weekday | `SearchView.shortDate` |
| Find in chat (contextual search, 252223 `tz`) | time today, "Yesterday, 3:05 PM", then M/d with no year even for older years; no weekday | `FindPane.when` |
| chat list, activity feed (slice items' `formatTimestamp`; 854603) | time today, M/d, M/d/yy; no "Yesterday", no weekday | `ChatList.stamp`, `ActivityView.when` (`Theme.sliceStamp`) |

## 5. Dividers and jump buttons
- **Date divider** (`date_divider_<key>`, 434910 `yn`/`gn`; renderer 318259 `Wu`):
  - Placement: above the first message of each new local day (`toDateString()` changes).
  - With comfy density and persistent timestamps on (live), there is **no divider at the top of the list**. The between-groups divider (gap ≥ 1h, `qD = 3600000`) is also off; it is only added when persistent timestamps are off.
  - Text: `Yq`, i.e. "Today", "Yesterday", "Monday", "November 6", "November 6, 2025".
  - Style: Fluent Divider, NeutralForeground3, margin-top 12px. In comfy density both lines are transparent, so only the text shows.
- **"Last read"** (`ch_divider_<key>`, 434910 `pn`/`sn`; renderer 497560):
  - Placement: above the oldest message newer than the user's consumption horizon that is not a control message and not the user's own (unless the horizon is bookmarked). None when the horizon time is 0.
  - Rendering: Fluent Divider `appearance:"brand"`, `role=heading aria-level=3`, `data-tid="last-read-line"`, text **"Last read"**, bold, margin-top 12px.
  - Measured (web and testpc1, 2026-12-09, TASK-0614): the item is 28 tall right under the message above (12 margin, 12/16 bold BrandForeground1 text), its 1 px BrandStroke1 rules 20 under that message's bubble and 20.5 short of the text; the next message's bubble is 58 under the bubble above. It sits **above** a date divider that falls at the same place (434910 pushes the date divider, then the horizon divider, newest first). High contrast: text and rules #FFFFFF.
  - An open that lands on it (Settings ▸ Chats ▸ "When I open a chat, take me to: Last read message", the default) puts the line in the **middle** of the view (scroll target alignment "center").
  - Teams desktop 26334 (TASK-0770, read from its bundles 2026-12-13):
    - Placement is the same rule. The list builder (491160 `eT` / `e$` / `eH`) walks messages newest first and takes the oldest one later than the horizon that isn't a control message and isn't yours (unless the horizon is a bookmark). It puts a `ConsumptionHorizon` item (`ch_divider_<key>`) above it.
    - The horizon it uses is kept per visit (278429 `y` → `T` → 982756 `_`): the first non-null value when the conversation opens, replaced only by a bookmark or when the conversation changes. The read the pane makes on opening (251215, CHV2 `conv_switch_flow (pane_render)`) therefore doesn't remove the line, and neither does another device reading the chat meanwhile.
    - Renderer 211369 `j`: Fluent Divider, `appearance:"brand"`, `role="heading"`, `aria-level=3`, `data-tid="last-read-line"`, the text `messages_watermarkText`. Measured live at a 1600 x 852 window: margin-top 12, the text 12/16 700 #5B5FC7 centred (50.97 wide), 1 px #5B5FC7 lines 20 from it, the item 40 in from the message column's left and 58 from its right. OST's line lands on the same place (y and centre); its text is 0.95 px wider (Selawik Bold).
    - Live (testpc2, 2026-12-14): an ordinary unread message shows the line in both clients. With test2 open in Teams and OST at once, Teams kept its line after OST had read the chat, while OST, opening after Teams had read it, showed none. OST takes the horizon from the server at open (`read_at_open`), and Teams from what it last knew this session.
- **Reply-summary divider** (threaded channel side pane): "{{replyCount}} reply" / "{{replyCount}} replies".
- **Floating buttons** (210311; Teams 26304's message pane 74041 `Ya`; checked live on the web as OST Test 3 and on testpc1, 2026-12-09, TASK-0614). All are small primary Fluent buttons: 28 tall, radius 4, a 1 px NeutralStrokeAlpha2 edge (rgba(255,255,255,0.2); High contrast #000000), padding 0 8 1 5, the 20 px ArrowDown / ArrowUp (regular) 6 before 14 px semibold text; BrandBackground (#5B5FC7; dark #4F52B2; High contrast #FFFFFF with black text), hover BrandBackgroundHover (#4F52B2; dark #5B5FC7; High contrast #1AEBFF), pressed #383966. Right-aligned 74 in from 720 px (32 from 360, 20 under; 30 in compact density) inside the message column (at most 1060 wide, centred). Tooltip: the label and the shortcut, "Jump to newest (Ctrl+J)" (Alt+J on the web); `aria-keyshortcuts` the same.
  - **"Jump to newest"** (`jump-to-newest-button`, at the bottom of the message list, 32 over the compose box): after an open lands on the last read message, until the newest message comes into view (the newest or the one above it is the lowest on show), then not again that visit. `enableJumpToNewestMessageButton` (show it whenever the newest is off screen) is off live: scrolling up in a read chat shows nothing.
  - **"Jump to last read"** (`jump-to-last-read-button`, ArrowUp, 16 under the top of the message list or the pinned banner): with "take me to: Newest message", in a chat that opened unread, while the "Last read" line is off screen; once the line has been on screen, not again that visit. Clicking it deep-links to the last read message (the one under the line): centred and highlighted.
  - **"New messages"** (`new-messages-button`, at the bottom like Jump to newest, never with it): others' messages that arrive while the view isn't at the newest; it goes once the lowest message on show is as new as they are, or on a click (to the newest). It shows no count (the count is telemetry only).
  - **"Recent"** (`messages_jumpToLatestButton`): only in a channel post's reply chain (`enableJumpToLatestInL2`).
  - **Ctrl+J** (`UnreadThreadNavigation`, Windows `ctrl+j`, web `alt+j`): with no "Last read" line, the newest; when the newest is on show, the last read message; when everything on show is older than the line, the newest; otherwise the last read message with "take me to: Newest message", else the newest.
  - A deep-linked message (a quote, the pinned banner, Find, a forward's original, Jump to last read) is centred and highlighted for `deeplinkMessageHighlightDuration` (live 4 s): an animation from `box-shadow: inset 0 0 0 0.1rem colorPaletteDarkOrangeBorderActive` (#DA3B01; dark #E9835E; High contrast #1AEBFF) to transparent, CSS ease.

## 6. Message states
| state | en-us text | condition / module |
|---|---|---|
| edited | **Edited** in the details slot; tooltip "Edited {{editTime}}", the time as the message time's aria form ("Edited Today at 3:04 PM", "Edited Friday, December 4, 2026 11:25 PM"; 763654 `V`: `Cg` with isAriaLabel and isTodayVisible) | `editTime` set (436560) |
| bot/card updated | Updated / "Updated {{updateTime}}" | 436560 |
| deleted | **This message has been deleted.** (`data-tid="message-tombstone"`, muted, margin 1.2rem) | 318259 `_renderTombstone` |
| undo delete | **Undo** (transparent button `message-undo-delete-btn`) | only if `deletionInfo.canBeUndeleted` and the message is not scheduled, not targeted, and not Urgent (4584) |
| delete failed | Delete failed: small (12 px) text in PaletteRedForeground1 after an ErrorCircle icon, its tooltip "Delete failed" (`message-delete-failed-title`) | 436560 `Q` |
| sending | Sending... / Retrying... (`message-sending-title`) | status Sending/Retrying and auto-send off (318259 `Rd`) |
| failed | "Failed to send." / "Failed to edit." / "Failed to send. Message too large." / "Message didn't send. Check your connection or try again later." | status Error/Undeliverable. Bubble `--colorPaletteRedBackground1`, border `--colorPaletteRedBorder1`, red icon (533020, 213860) |
| failed actions | Retry and Delete (`message-failed-retry`, `message-failed-delete`). Edit (`edit-restricted-message-button`) appears only for a pasted image blocked by policy. See docs/spec/send-pipeline.md §5 | 317519 |
| retry tooltips | "Retrying... Message delayed due to connection issues. Please check your network." / "Retrying... You've reached the current limit. Please wait a moment." | `enableSendPipelineEnhancedRetryTooltips` (live true) |
| importance | **IMPORTANT** / **URGENT** (CSS uppercase), semibold base200, `--colorPaletteRedForeground3`, plus an icon decoration | `importance ≠ "Standard"` (924964, 318259 `Yc`) |

## 7. Read receipts and delivery state (434910 `cn`/`un`/`fn`/`Ln`; 318259 `bc`; 298781)
- **Only one or two own messages carry a status icon**:
  - the newest own non-deleted message with status Delivered → `sent`;
  - the newest own message that has been seen → `seen` (1:1) or `seenByEveryone` (group).
  - Every other own message gets `none`, meaning **no icon**.
  - Pending messages show `sending`/`retrying`, scheduled ones `scheduled`, failed ones `failed`.
- **Seen rule**: `arrival ≤ min(other members' consumptionhorizon first field) && arrival ≥ max(their messageVisibilityTime)`. It is evaluated only once every other member has a horizon (298781 `a`): the horizons are those of the chat's current members other than you, and when there are fewer of them than the other members ("consumption horizons mismatch with members"), nothing is Seen. A member with read receipts off publishes no horizon, so such a group chat shows Sent, never Seen by everyone (TASK-0405, audit C-16: "Release planning" has 3 members and 2 horizons). A horizon counts only with a `messageVisibilityTime` and is parsed as Teams does (three fields, the first two numbers, else 0); with none that counts OST shows no Seen (Teams' sentinels would call everything Seen). OST reads the members from the chat service (`/v1/threads/{id}`) or its last copy of them.

| status | tooltip | icon (12px; 16px ≥480; `--colorBrandForeground1`, white in High contrast on Teams desktop 26304/26334, TASK-0705) |
|---|---|---|
| sending / retrying | Sending... / Retrying... | Circle |
| sent | Sent | CheckmarkCircle |
| seen | Seen | EyeFilled (animates when it changes from sent) |
| seenByEveryone | Seen by everyone | EyeFilled |
| failed | Failed | WarningFilled (red) |
| scheduled | Scheduled | Clock |

- Icon box: 12×12 (16×16 at ≥480), margin 2px (4px at ≥720), `align-self:flex-end`,
  tooltip below. Measured on the web 2026-12-09 (TASK-0616): 16 wide with a 4 px margin-left at panes 840–1160, 16 with 2 at 680, 12 with 2 at 440; the glyphs are Fluent's 16 px drawings (CheckmarkCircle16Regular, EyeFilled16, Circle16, Clock16, WarningFilled16), not the 12 px ones scaled.
- **Enabled when** (worker inner_d `je`):
  - `enableReadReceipts` (live true);
  - `receiptsEnabledType ≠ "None"`;
  - **member count 2..20** (`maxRosterSizeInGroupChatChatServiceLimit`, live 20);
  - user preference `readReceiptsEnabled ≠ "false"`.
- Endpoint: `GET {chatsvc}/v1/threads/{id}/consumptionhorizons` →
  `consumptionhorizons[{id, consumptionhorizon:"arrivalMs;timestampMs;clientMsgId", messageVisibilityTime}]`.
  Live updates come as `ThreadActivity/MemberConsumptionHorizonUpdate`.

## 8. Typing indicator (866494, 924321; worker inner_c `DP`, inner_d `mS`)
- **Text** (`tmp_messages_typingIndicator_mf`):
  - 1 typer: "X is typing"
  - 2: "X and Y are typing"
  - 3: "X, Y, and Z are typing"
  - more than 3: "X, Y, and N others are typing", where N = count − 2
  - Every variant starts with a leading space.
- **UI**: `data-tid="typing-indicator"`, small text with an animated ellipsis, fades in and out.
  - It stays **3000 ms** after the typer list empties.
  - It lives in the chat-pane gutter box (`data-tid="chat-pane-gutter-box"`) above the compose box.
  - **Avatar**: the typer's avatar (`avatarUrl` from the `typingUsers` query, which is their photo) sits 16 px into the compose box and 24 px above it. The compose box covers its bottom 8 px.
  - **Label** (`typingUsersLabel`): size small (12 px), one line with an ellipsis, margin `0 0 4px 12px`.
    - In a **1:1** chat the label is screen-reader-only (`avatarOnlyTypingIndicator` = one-on-one, `isGroup: !oneOnOne`), so the indicator is the avatar plus dots.
    - In a group chat the label shows between the avatar and the dots.
  - **Dots**: 6 px dots on a 9 px pitch, starting about 6 px after the label (or after the avatar in a 1:1). They sit roughly on the avatar's centre line.
  - All of this was measured in Teams web (same client) for "OST Test 1 is typing" in a 2-person group chat on 2026-11-06.
  - The typer's name comes from their MRI (`from`). Group-chat typing events carry no `imdisplayname`.
  - Hidden in thread panes, in channels (except bots in L1 with a flag), when `disableTypingIndicator` is set, and above 20 members.
- **Receive**: `Control/Typing` adds the user until
  `originalarrivaltime + typingIndicator.userTimeout` (live **22000 ms**). Any
  other message from that user (for example `Control/ClearTyping` or a real
  message) removes them.
- **Send**: `sendTypingIndicator(convId)` → `POST …/conversations/{id}/messages`
  with `{content:"", contenttype:"Application/Message", messagetype:"Control/Typing"}`.
  - Throttled per conversation, leading edge only, once per `typingIndicator.notificationFrequency` (live **20000 ms**; default 6000).
  - Not sent while editing, in reply chains, or when members are ≤1 or >20 (924321 `U`: the chat's `memberIds`, `maxRosterSizeInGroupChatChatServiceLimit` else 20; also not to a chat not made yet, `preview-…` / `newchat`). A channel has no member list there, so nothing is sent in channels either. OST checks the same since TASK-0616 (its edits happen in the message's own box, which sends none).
  - The body has no `imdisplayname` (OST matches it exactly since TASK-0616).

## 9. System / control messages (75579)
`<0>` is the actor; `<1>`/`<2>` are targets. The actor and the people
added or removed are persona buttons (`lpcCommonWeb`, keyboard-focusable,
opening the person's card), drawn in the row's own weight and colour, not
bold (Teams desktop, OST perf chat 18, 2026-12-09: "OST Test 1 added OST
Test 2 and OST Test 3 to the chat." has three buttons; a new group name is
plain text). OST since TASK-0616. With three or more targets the text reads `<1> and {{otherTargets}}`,
where `{{otherTargets}}` = "# other" / "# others" and n = targets − 1.

| wire type | en-us text |
|---|---|
| AddMember | `<0> added <1> to the chat.` / `<0> added <1> and <2> to the chat.` / `… and {{otherTargets}} …` |
| AddMember with history | `… to the chat and shared all chat history.` (days = 0) / `…from the past day.` / `…from the past # days.` (days = round((eventTime − shareHistoryTime)/86400000)) |
| DeleteMember (self) | `<0> left the chat.` |
| DeleteMember | `<0> removed <1> from the chat.` (plus the two- and many-target forms) |
| DeleteMember by the system | `<0> was removed from the chat.` / `<0> and <1> were removed…` |
| TopicUpdate | `<0> changed the group name to <1>.`; empty name: `<0> removed the group name for this conversation.`; meeting: `<0> named the meeting <1>.` |
| PictureUpdate | `<0> changed the group profile picture.` |
| MemberJoined | `<0> joined the conversation.` (meeting: `was invited to the meeting.`, `has temporarily joined the chat.`, lobby `is in the lobby.`); an AddMember self-join is `<0> joined the conversation.` everywhere |
| MemberLeft | `<0> no longer has access to the chat.` (meeting: `left the chat.`) |
| pin / unpin | `ThreadActivity/PinnedItemsUpdate`, content JSON `{userId, eventtime, operation: "pinned" \| "unpinned"}` (Teams `ay`/`aM`): `<0> pinned a message.` / `<0> unpinned a message.`; **not shown**: the type isn't a visible one (above), and Teams desktop draws no row when a message is pinned |
| ConsentInvites | `<0> won't be added to the chat until the message is accepted.` |
| MemberRenamed | `<0> changed their display name to <1>.` |
| ThreadShared | `<0> invited <1> people to the group. Invited members will not see any history until they join Teams.` |
| ShowChatHistory | Synthetic (the client makes it): a chat whose `historyHiddenTime` (Hide) is later than some loaded message keeps the messages up to then out of the timeline and shows, at that time, a transparent button "Show hidden chat history" (`chat_pane_show_hidden_chat_history_text`, `show-hidden-chat-history-btn`); clicking it runs `showHiddenChatHistory(convId)`, refetches the messages and focuses the compose box Teams' rule (26334, shared worker `eQ4`, read 2026-12-12, TASK-0706): the item (`ThreadActivity/ShowChatHistory`, id and time the hiding time, content `<showchathistory><sharehistorytime>{t}</sharehistorytime></showchathistory>`) is appended only when the reply chains the client just loaded and filtered out include one at or before the hiding time. The sync never pages back past that time (`messageVisibilityStartTime` = max(retention, clearHistoryTime, historyHiddenTime, the member's shareHistoryTime)), so the row shows only when the client already had the earlier messages, cached from before the chat was hidden. A client that meets the chat after the hiding shows neither the row nor the hidden history ("OST group test", testpc2, 2026-12-11). OST: the history before the hiding time is cut, and the row shows only if this session loaded the chat's messages before the hiding time. |
| MeetingPolicyUpdated | Chat has been turned on/off for this meeting. |
| ModalityUpdate | The layout was changed to posts. / …threads. |
| ReplyChainCreated | `<0> started a thread.` |
| Event/Call, started | Call started / Meeting started / Screen share started; huddle: `<0> started a meeting.` / You started a meeting. |
| Event/Call, ended | Call ended / Call missed / Meeting ended: / Screen share ended |
| recording / transcript | "Recording has started", "{{initiator}} started recording.", "Recording stopped. Saving recording…", "Recording has been saved to {{owner}}'s OneDrive", "Recording stopped and wasn't saved as it was too short.", "Transcription has started", "Transcript has been saved to OneDrive" |

- **Call-ended row** (75579 `$a`): `<time>` + EM SPACE + text + NBSP + **bold duration**.
  - The duration is `{h}h {m}m {s}s` with zero parts dropped.
  - There is no duration for a missed call (ended, not a meeting, fewer than 2 participants in `<partlist>`).
  - The row is not rendered when there is no duration or no participants.
  - aria (121919 `$a`): "{{msg}} at {{time}} after {{fullDuration}}" (`calling_call_ended_aria_label`), the row's own text ("Call ended", a meeting chat's "Meeting ended:", an event group's "{title} has ended.") then the time and the long duration (framework `duration_full_mf`: "2 minutes 6 seconds", "1 hour 1 minute 1 second", whole days left out as on the row); an ad hoc meeting's row "Meeting ended at {{time}} after {{fullDuration}}"; a missed call its text alone. OST since TASK-0616.
- Recording rows read "{{message}} at {{time}}".
- An Event/Call row counts as ended when the content has `<ended/>` or `partlist type="ended"` (197100).

### Verified on the live client (winpc, OST group test, 2026-11-06)
- **Rows**: a control row is 28 px tall and a call row 36 px. Both are flush with the rows around them (no top padding).
- **Icon**: 20×20 at row x 6, y 8, in NeutralForeground3 (#616161).
- **Text**: 12/20 #616161 at x 40, y 10.
- **Names**: regular weight (clickable personas), *not* bold. The spec above says "bold persona"; the live client shows weight 400.
- **Call row**: the time, then an EM space (12 px), "Call ended", a no-break space, and the duration at weight **700**.
- **Icons**, from table `ir` in module 349533, resolved to Fluent names:

  | type | icon | type | icon | type | icon |
  |---|---|---|---|---|---|
  | AddMember | PersonAdd | DeleteMember | PersonArrowLeft | TopicUpdate | Edit |
  | ModalityUpdate | Edit | PictureUpdate | PersonCircle | ThreadShared | PersonAdd |
  | Call | Call | CallMissed | CallMissed | Meeting | Video |
  | ScreenShare | ShareScreenStart | MemberJoined | CalendarAdd | MemberLeft | PersonArrowLeft |
  | MemberRenamed | PersonEdit | RetentionDeleted | Chat | EscalationUpdate | AlertUrgent |
  | MeetingPolicyUpdated | ErrorCircle | ShowHiddenChatHistory | Eye | Recording | Record |
  | StopRecording | RecordStop | TrashCan | Delete | PinMessage | Pin |
  | UnpinMessage | PinOff | ConsentInvites | PersonAdd | ReplyChainCreated | ChatMultiple |
  | UploadedRecording | CloudArrowUp | Transcript | SlideTextEdit | MeetingScheduled | Calendar |
  | MessageMoveCompleted | ChatCursor | CreateThread | Channel | AddCustomApp, DeleteCustomApp | Apps |
  | GroupCopilot | Sparkle | | | | |

  Each icon is a CompoundIcon: regular normally, filled on hover. Its appearance is the default, brand or red class.
- **AddMember parsing** (75579 `ma`):
  - The targets are the `<target>`s minus the initiator; bot ids are skipped.
  - If no target is left, it is a self-join ("joined the conversation"), in every chat, a meeting's too (table `es`, key 3 of each row: `tmp_messages_memberJoinedOneMember`), with the AddMember icon (PersonAdd). A Meet now's chat opens with one for its organizer: "OST Test 1 joined the conversation." (TASK-0400, "OST AUDITD 1" on winpc, 2026-11-29). OST keeps it apart as `SelfJoined`.
  - A meeting's own `ThreadActivity/MemberJoined` (JSON members) is a different message (121919 `za`): "was invited to the meeting." in a meeting chat, with CalendarAdd. Event and meeting group (backroom) sentences come only from AddMember.
  - Each `<detailedtargetinfo>` gives `<id>` and an optional `<friendlyName>`.
  - `<sharehistorytime>` gives days = round((eventtime − sharehistorytime) / 86400000).
- **MeetingPolicyUpdated** (121919 `da`/`ba`, by `<value>`): ChatEnabled "Chat has been turned on for this meeting.", ChatDisabled "Chat has been turned off for this meeting.", InMeeting (and any other value) "Chat has been turned on for the duration of the meeting.", InMeetingRestrictOrganizer "… for the duration of the meeting due to org policy.", the anonymous ones "Due to org policy, external people might not have access to the meeting chat." (the V2 texts, `enableMeetingChatEnabledExceptAnonymousModeV2` on in Teams' work config). The ErrorCircle icon. A Meet now's chat has "Chat has been turned on for this meeting." after its name (TASK-0400).
- **Missed call** (75579 `rs`): ended, not a meeting, fewer than 2 participants, and not the third flag.
- **"Call started" rows** (121919 `Ga`): "Call started", "Meeting started" in a meeting chat (`calling_meeting_started`), "Screen share started" for a screen-sharing call; `<time>` + EM SPACE + text, video icon in a meeting chat. Teams' message list drops a start when its call's end (same callId) comes next to it (212529 `$t`), so a meeting chat shows "9:13 PM  Meeting started" while the meeting runs and only "Meeting ended: …" afterwards (TASK-0400). OST shows the start in meeting chats while no end with its call id is loaded (`Conversation.meetingStartRow`); in other chats only Meet now's own start ("… started a meeting.") as before.
- **Attendance card under a meeting chat's call end** (591536 `It`, `Oe`): only when `enableMeetingChatAttendance`, `allowedReportDelayInMs` (300000: five minutes after the end) has passed, and the thread's `hasAttendanceReport`, which services-meeting-artifacts `S` sets for the organizer or a co-organizer, not for a town hall (Broadcast), with the engagement report policy on, and not when the chat has one or two members (the call-end card asks with `hideOneOnOneMeetingReport: true`, and `enableHidingOneOnOneMeetingAttendanceReportEntrances` is on). So a solo Meet now has no card (TASK-0400). OST: `Conversation.showsAttendanceCard`.

## 10. Channel posts and replies
- **Subject**: `h2 data-tid="subject-line"`, 18px semibold, max-width 1028px,
  padding-bottom 16px (8px in the threaded view). The subject field in compose
  allows 250 characters.
- **Reply summary on classic (post/reply) channels** (693292 `Fs`, `response-summary-button`):
  - Text: "Open {repliesCount} replies from {user1}[, {user2}][ and {user3}][, and # others]", naming at most 3 repliers.
  - There is **no singular form**: one reply reads "Open 1 replies from …".
  - The current user is named "you", unknown users "Unknown", and names are cut at 50 chars + "...".
  - The names and count come from the reply chain summary CSA sends with the posts (`includeReplySummary=true`, `rcLiteSummary`; enableRCLiteSync): `recentSendersWithMessageIds` sorted by newest message, the others counted from `sendersWithMessageCount`. A sender whose replies were all deleted drops out; deleted replies still count in N. Checked on every post in OST Test Team > General (TASK-0388, 2026-11-29): the summaries, Teams web and OST agree (eight "Open 5 replies from OST Test 3", one "Open 4 replies from you and OST Test 2"). Teams desktop on winpc still says "from you" for the last one: its own stored copy of that chain has no summary and missed OST Test 2's reply, which the server's summary has.
  - Bold when there are unread replies (hidden text "New replies").
  - What the hidden replies hold (733522 `Qs`, after the button): a mention of you or the channel, or an important reply, draws the compact indicator bar (4 x 20, 4 in, centred in the 40 px row, radius 2; DarkOrangeForeground3 for a mention, RedForeground3 for importance) and the post's nubbin badge ("{displayName} mentioned you.", "Channel message", "Important badge"); a reply with files adds the Attach icon (20 px NeutralForeground3, 12 from the right, "Has attachments").
- **Bottom of a classic post**: the current user's avatar plus a collapsed
  **"Reply"** compose. The threaded variant reads "Reply in thread". When
  replying is blocked it shows a disabled text instead, e.g. "You've been
  muted, so you can't reply."
- **Threaded (ConvUX) channels** (318259 `nl`/`sl`):
  - Avatars of the recent repliers.
  - A link "# reply" / "# replies" in `--colorBrandForegroundLink`, bold when unread.
  - Mention, important and urgent badges.
  - "Last reply {{timestamp}}": time only if under 24h ago, otherwise the date.
- **New post**: the button reads **"Post in channel"** ("Start a new
  announcement" for guardians). See §16 for the post compose.
- **Announcements** are rendered only in threaded channels
  (`enableConvUXAnnouncementsAndTitle`, title or `croppedImageUrl`, component 598599).
  Measured 2026-11-09 in a Posts channel, Teams desktop draws them anyway. The
  `announcement-header-box` is the card's width less 36 (680 at a 716 card),
  64 down, 244 tall, radius 4, in its colour scheme. The headline is 32/40
  semibold, centred, in the scheme's text colour. The subject `h2` follows
  12 under it, then the body.
- **Wire** (captured from Teams, OST TEST 74/75): a new post carries
  `properties.subject`, `properties.title` ("" unless it's an announcement),
  `properties.policyViolation: null`, and top-level `postType` ("Standard" or
  "Announcement") and `crossPostChannels: []`.
  - An announcement's `properties.cards` is
    `[{appId:"announcement-card", cardClientId:"announcement-card-<32 hex>",
    contentType:"application/vnd.microsoft.teams.messaging-announcementBanner",
    content:{colorTheme:"0".."11"}}]`.
  - A picture banner adds `content.imageData {origImage{src},
    croppedImage{src, imageWidth, imageHeight, imageAltText},
    isTeamsIllustration, colorTheme}`.
- **Colour schemes** (module 8196): "0".."5" use the Blue, Lavender, Pink,
  DarkOrange, Gold and Forest palettes' Background2 with Foreground2 text;
  "6".."11" use the same palettes the other way round. Light theme:
  #A9D3F2/#004377, #D2CCF8/#3F3682, #F7C0E3/#80215D, #F4BFAB/#7A2101,
  #ECDFA5/#6C5700, #BDD99B/#294903; the dark theme swaps the two tokens.
  Names (light / dark): Periwinkle Blue / Aegean blue, Lavender / Midnight
  purple, Rose / Sangria, Orange sherbet / Espresso, Flax yellow / Gothic
  gold, Teal / Space green, Navy blue / Cornflower blue, Indigo / Thistle
  purple, Mulberry red / Pink, Fire orange / Coral, Raw umber / Mellow
  yellow, Ocean green / Jade.
- **Post composer** (Post in channel; measured 2026-11-09). It is a card
  like the post cards: radius 6, a #E0E0E0 line, shadow 0 0 2 / 0 4 8, and
  27.7 above the bottom. Post in channel hides while it is open.
  - **Author row** (56.7 tall, 16.7 in): avatar 32, name 14/20 semibold,
    and **Close** (empty) or **Discard** (the delete icon; asks "Discard
    draft" when there's text).
  - **Add a subject**: 18 px with a #707070 placeholder, padding 15 0 16,
    10.7 in. Its underline is 0.67 #616161, or 2 px brand when focused. It
    takes 250 characters and has the focus when the composer opens.
  - **Formatting bar**, always open. Announcement (megaphone) comes after
    Code block, and there's no Discard.
  - **Editor**: at least 104 tall.
  - **Tools**, 16 under the editor from 8.7: Emoji, GIFs and Stickers;
    Attach files; Loop components; Actions and apps; ···.
  - **Post**: brand, 96 × 31.3, 16.7 from the right.
  - **Announcement** inserts a banner 12.7 in and 69.3 down (244 tall,
    radius 4) in Periwinkle Blue. Its headline is "Type a headline" (40/52
    semibold, centred, 44 characters). Color scheme (a 16 px swatch) and
    Upload an image sit in a white group 12.8 from the banner's bottom
    right. The scheme picker shows 12 swatches (16, radius 4, 28 apart, two
    rows) above the button. The subject becomes "Add a subheading", 12
    under the banner.
  - **Upload an image** opens "Add a background image": 918 wide, padding
    27 32 32, radius 8, a 18/25.7 bold title, and Close.
    - Empty: a 854 × 360 dashed #D1D1D1 drop area with "To get the best
      result, choose an image that's at least 848x244 px." and an outline
      Upload an image button; the hint again (info 12) and Cancel.
    - With a picture: react-easy-crop across the dialog (344.3 tall,
      contained), a 848 × 244 frame (2 px white, 50 % white shade), drag
      and wheel, a 320-wide zoom slider (1 to 4, step 0.05), Cancel and
      Done.
    - After Done the composer's banner is 200 tall with the crop, a white
      headline, and **Delete background image** (32 × 33.3, 80 % white,
      radius 6, 12.7 from the top right).
    - Post uploads the crop to AMS (`pish/image`, view `imgpsh_fullsize`),
      lists it in `amsreferences`, and sends `imageData` with the crop as
      both `origImage` and `croppedImage` (`src`, `imageWidth`,
      `imageHeight`, `imageAltText` "", `id`) and `appName:
      "AnnouncementBanner"`.
    - Teams draws a picture banner 16 in and 64 down, the card's width
      less 32, at a fixed 684 × 190.08 ratio (cropped to fill), with a
      white headline and the body 16 under it.

### Long messages: "see more" (Teams 26304; measured on winpc, 2026-11-22)
- **Posts channels, the posts list** (395276 `nn`, thresholds `fn`):
  - A post's text is cut at 200 px (`channels.seeMoreThresholdValueForPost`; none with `channels.enableDefaultExpandedPostMessage`), a reply's at 80 (`channels.channelPaneSeeMoreTruncationThreshold`), a Channel Agent's reply at 140 (`messaging.projectAgentReplyTruncationThreshold`).
  - The subject stays out of the cut. A message with cards keeps its text whole (`extensibility.enableSeeMoreExperienceForCardsInChannels`).
  - Under the cut, on a 20 px row at the text's start: the link "see more" / "see less" (14 px, colorBrandForegroundLink #4F52B2; underlined in #444791 on hover). Clicking the cut text opens it too. The reactions sit 17 under the row.
  - Opened, the text grows upward: the link stays where it was on the screen (scroll compensation).
  - Opening the post (its reply chain) shows everything; the cut is only in the list.
  - Measured with "OST TEST 206 long post" (a subject and 14 lines: 10 shown) and a 7-line reply (4 shown).
- **Chats and threads channels** (349533 `_getSeeMoreEligibility` / `cs`): only an agent's messages are cut, at 220 px (`messaging.chatPaneSeeMoreTruncationThreshold`):
  - a Channel Agent's (bot in `messaging.projectAgentBotIds`, or the app `teamAgentGlobalAppId`; `enableSeeMoreForChannelAgentMessages`), a Copilot app's in a channel (`copilotAppsIds`), a chat agent's (`chatAgentCopilotBotIds`; `enableSeeMoreForChatAgentMessages`);
  - the Facilitator's answers in a meeting chat (`meetingConversation.enableSeeMoreForFacilitatorMessages`: QuestionsSummarization, MeetingsQnA, ChatQnA, WebSearch, ProactiveQnA from `properties.botMetadata`; every one with `enableSeeMoreForAllFacilitatorMessages`);
  - any bot's with `enableSeeMoreForBotMessages`, every top-level message of a threads channel with `channels.enableSeeMoreButtonThreadedChannels` (both off here).
  - Only the text is cut; the actions (@agent, thumbs) follow the box. Cut: an 80 px fade from clear to the bubble's colour at the bottom and, over it, a 39.3 box in the bubble's colour with "See more" 8 down. Open: the same box under the text with "See less".
  - The button is a transparent Fluent button: at least 96 × 31.3, 14/20 regular #5B5FC7, no side padding; its 14 px chevron (down / up) shows 6 after the text on hover. Opening keeps the button in place.
  - Measured on a Channel Agent's welcome ("OST TEST 206 agent I"): whole at 1280 (212 tall), cut once the thread pane narrowed the conversation.
- **OST:** SeeMoreRules (the rules above, from ECS over Teams' defaults), SeeMoreLink (posts), Conversation's bubble (chats and threads). Harness `--see-more-test`.

---

## 11. Hover toolbar (chat 318259; channel 456275; actions 344274/706871)
- **Chat**: a Fluent Popover per message (`data-tid="message-actions-container"`).
  - Opens on hover (`openOnHover`). `mouseLeaveDelay: 0` with a 1500 ms pointer safe zone (`Xc`).
  - Position: above, aligned end, pinned, no autosize (compact density: mainAxis −4). Closes on scroll.
  - Content: a small Fluent Toolbar with aria "Reactions and message actions". Right-click on it is swallowed.
- **Channel**: popover `channel-message-action-menu`, `mouseLeaveDelay: 100`,
  opened by `onMouseMove` or focus.
- **Shown only when**:
  - the user is a member and the message type is allowed;
  - not deleted, not in a pending or blocked chat;
  - status Delivered (or failed with offline actions on);
  - not mid-move;
  - not in a lobby chat for non-admins;
  - the right-click menu is not open, no other popover is open, and multiselect is off.
  - Channels also need the message not to be pending (`id === clientMessageId`).
- **Order, left to right**:

| # | data-tid | label | shown when |
|---|---|---|---|
| 1..n | `message-actions-{key}` | emoji title, e.g. "Like" | `canReact`, reactions not disabled, not a targeted message |
| n+1 | `expanded-reactions-picker-entry` | More reactions | same |
| — | vertical divider | — | after the reactions |
| a | `message-hover-action-edit` | Edit (tooltip shows E) | action list contains `edit` |
| a | `message-hover-action-quoted-reply` | Reply with quote | list contains `reply` and `canReply` |
| a | `message-hover-action-threaded-reply` | Reply in thread (disabled tooltip "A thread can’t be started from this chat.") | list contains `threaded-reply` |
| b | `message-hover-action-send-to-copilot` | Ask Copilot | `enableSendToCopilotInHoverToolbar` (live absent, so off) |
| c | `message-actions-more` | More options | always; opens the ··· menu (§13) |

  The action buttons (rows a and b) need `enableActionsInHoverMenu` (chat, live
  true) or `enableActionsInHoverMenuInChannels` (live true).
- **Action list** (344274). T = threading available (445473; in channels ConvUX
  only; in chats `enableThreadCreationChat`, live false, or the chat is
  threaded):

| case | own message | someone else's |
|---|---|---|
| no threading (classic channels, normal chats) | Edit | Reply with quote |
| thread pane (L2) | Reply in thread + Edit | Reply with quote |
| threaded channel | Reply in thread + Edit | Reply in thread |
| threaded chat | Reply in thread + Edit | Reply in thread + Reply with quote |

- **Quick reactions** (547607):
  - The list comes from user preference `defaultMessageReactions`. If unset, the ECS `defaultMessageReactions` is used (live `["like","heart","laugh","surprised"]`; the code fallback is the same four).
  - While the preference loads, the legacy six are shown: like, heart, laugh, surprised, sad, angry.
  - "like" takes the preferred skin tone (`yes-tone{N}`).
- **Customising reactions** (249154; needs `enableCustomizeReactions`, live true):
  - The dialog has 5 slots. Title "Customize your reactions & appearance in Teams", with a skin-tone radio and Save/Cancel.
  - Saved with `updateUserPreferences(category:"defaultMessageReactions")`.
  - Entry point: "Customize default reactions" in the picker header.
- **Reaction button state** (348213):
  - The button is `aria-pressed` (underlined) when the user already reacted with it.
  - At the 20-reaction limit the tooltip becomes "You’ve reached the {{limit}}-reaction limit. Remove one to add another." and the click is refused.
  - A click toggles the reaction and closes the popover.
- **Keyboard**:
  - Focusing a message opens the popover. Enter moves to the first reaction; Esc closes.
  - The hidden button "More message options" toggles the popover.
  - Measured (TASK-0599): every row takes the focus, control and call rows
    too (role group, named by sender, text and time). Shift+Tab from the
    message box lands on the newest message (or on a "Jump to newest"
    button that shows); Up / Down move, Home / End go to the oldest /
    newest loaded, Tab goes back to the message box. The focused message
    shows its bar and Fluent's ring: a 2 px solid #000000 `::after`, inset
    −2 px, radius 4. Enter puts the focus on Like, Left / Right move along
    the bar (Tab stays in it), Esc comes back to the message with the bar
    still up; Esc on the message goes to the chat list's open row.

## 12. Right-click (736982, 629737 `ft`)
- The message is wrapped in a context menu. It is not offered for lobby chats
  (non-admin), pending channel messages, deleted messages or locked messages.
- When text is selected, the **native** context menu is used instead.
- Opened with the right mouse button, the menu sits at the pointer; otherwise
  it is anchored to the message.
- It shows the same items as the ··· menu, with these differences:
  - When `enableRightClickReaction` (live true) and `canReact`, the reaction strip (`message-reactions-on-menu`) is added on top, followed by a divider.
  - It does **not** remove the hover-bar actions, so Edit, Reply with quote and Reply in thread stay in the list (see §13).

## 13. The message ··· menu (629737; context 185439; permissions 263162 chat, 236668 channel)

### Where the item list comes from
- The context provider (185439 `rX`) gets a `messageContext`: `Chat`,
  `FlyoutInlineChat`, `ChannelPost`, `ChannelReply`, `DiscoverSurfacePost` or
  `PinnedPostCard`. It reads `core` and `secondary` id lists from the setting
  `msgActionsMenuActionsConfig` (Messaging), with a built-in default `w` in
  185439. **Live** value:

| context | core (configured) | secondary (configured) |
|---|---|---|
| Chat | edit, threaded-reply, reply, copy-link, save, reminder, delete, unshare-message, read-receipt, pin, forward, delete-bot-message, ask-copilot, thread-summarization | share-to-outlook, report-a-concern, report, immersive-reader, translate, unread, escalate, refresh |
| ChannelPost | edit, threaded-reply, reply, follow, forward, copy-link, save, reminder, pop-out, delete, unshare-message, pin, highlights, mute-post, thread-summarization, delete-bot-message, ask-copilot | share-to-outlook, report-a-concern, report, immersive-reader, translate, unread, refresh |
| ChannelReply | edit, reply, forward, copy-link, save, reminder, delete, delete-bot-message, ask-copilot | same as ChannelPost |
| FlyoutInlineChat | edit, threaded-reply, unshare-message, reply, delete | unread, translate, report |

- **The on-screen order is the registry order, not the configured order.**
  `Qo(config, registry) = registry.filter(a => config.includes(a.id))`. The
  registry `Ui` (629737) is:
  `threaded-reply, bypass-stuck-action, reply, edit, forward, follow, copy-link, reply-with-copilot, save, reminder, delete, unshare-message, delete-bot-message, pin, mute-post, unread, send-to-copilot, ask-copilot, share-to-outlook, report-a-concern, translate, immersive-reader, read-receipt, debug, refresh, pop-out, discover-surface-block-post(-user,-channel), highlights, report, remove-member, thread-summarization`.
  Configured ids that are not in the registry (such as `escalate`) are dropped.
- Each item component checks its own condition and renders `null` when it
  fails: the item is **hidden, not disabled**, unless the table below says
  disabled.

### Menu layout (`$i` → `Mt` → `Wt`)
1. **Reaction strip**: right-click only (`isOpenedFromRightClick` and `enableRightClickReaction`).
2. **Core items** in registry order. In a lobby chat only `edit` and `delete` are kept.
   - Opened from the hover bar's ··· (`isRenderFromMoreActionsMenu`) with `enableActionsInHoverMenu` on, the actions already on the hover bar (§11 table) are **removed**.
   - The right-click menu keeps them.
   - `highlights` is removed when there isn't enough content for a summary.
3. **Divider** (`l1-secondary-divider`, only when there are both core items and L1 secondary items), then the **first 3 secondary items** (`msgActionsL1MenuSecondaryActionsCount`, live 3; code default `ji = 3`).
   - With `enableAppActionsUsageRendering` (live true), the secondary list (1st-party items passing `shouldRender`, plus app/message-extension actions) is **sorted by the user's recent action usage**.
   - The sort is a stable `sortBy` on the usage index (944309 `q$`), so items never used keep registry order. `report-a-concern` is excluded from sorting.
   - Every click is recorded with a GraphQL usage mutation (`enableAppActionsUsageRecording`).
   - Where it lives (TASK-0405, audit C-15): the worker's apps usage manager keeps an LRU of actions and syncs it to the middle tier's apps usage (`GET/POST {mt}/beta/users/apps/usage`, `value.appActions`, most recent first, 75 kept): Teams' own actions as `{"actionId": "share-to-outlook"}`, an app's with its `appId` (sort key `appId/actionId`). Every item click records its registry id (core items too: "delete", "pin", "forward", "save", "reminder" for Remind me's submenu, "report-a-concern"…). ost-test1's list on 2026-11-30 began with share-to-outlook, so its menus show **Share to Outlook, Mark as unread**; OST Test 2's (reminder, save) keeps Mark as unread first. OST reads the list at sign-in, sorts the same way and records its own picks there (MessageHost `sortByUsage` / `recordAction`), so both clients agree. In chats, Translate's slot moves with it (it shows nothing; the Translation submenu follows the L1 items), and what falls past the first three goes under More actions.
4. **Chats only**: when `allowUserTranslation` and (`enableTranslationOverflowMenuV2` with the message already translated, or `enableTranslationIntelligentSuggestions`; both live true), a **"Translation"** submenu (opens on hover) replaces the plain Translate item. Its items (339225), in order:
   - "Translate" or "See original message ({{originalLanguage}})"
   - "Turn on auto-translation" (chat, auto off, message not in the preferred language)
   - "Never translate {{language}}"
   - "Settings"
   - "Give feedback" (behind a flag; **on** live: Teams desktop on testpc1 lists Translate, Settings, Give feedback for an English message, 2026-12-09)
   - Turn on auto-translation sets your mode to Auto-translate all messages (`translationMode` ALWAYS_TRANSLATE) and translates the message; Never translate goes back to the original and adds the language to the ones you never translate; Settings opens General ▸ Translation (827430 `L`, its handlers in the same chunk). OST since TASK-0645 (not Give feedback).
5. **Divider** (`report-concern-option-divider`), then **"Report this message"** (report-a-concern, raised to the top level by `enableReportAConcernOnTopLevel`, live true).
6. **Divider** (`more-option-divider`), then **"More actions"**, a submenu that opens on hover.
   - Contents: the rest of the secondary items (L2), then app actions: each installed app's message-extension action commands whose `context` holds "message", by the command's title (Teams desktop for ost-test1: Immersive Reader, then "Create a Polly", "Create Planner task", "Create workflows"). Picking one sends `composeExtension/fetchTask` with `commandContext` "message" and the message as `messagePayload`. OST since TASK-0645.
   - Shown when `canHaveL2Menu && canShowApps`. Not shown in the simplified flyout chat, with `disableContextMenuMoreAction`, or in a lobby chat.
   - **Disabled** (not hidden) when L2 is empty.
7. Developer mode only: Copy Message ID / Copy CDL Key / Copy User ID / Copy Message Content.

### Items
| id | label (en-us) | data-tid | shown when | action / service |
|---|---|---|---|---|
| threaded-reply | Reply in thread | message-actions-threaded-reply | threading on and not in the thread pane (445473 `R`), plus `canThreadedReply`. **Disabled** (tooltip "A thread can’t be started from this chat.") when `disableThreadedReply` | opens the thread pane. **T** |
| reply | **Reply with quote** (`enableNewQuotedReplyIcon`, live true); else "Reply" | message-actions-quoted-reply | `canReply`, not `isReplyDisabled`, not a meeting object in a threaded group chat (435636). Chat: member, not a Copilot chat, not a system message, reply policy not Disabled. Channel: ConvUX channels with `enableConversationalChannelsQuotedReply` only | quotes the message into the compose box (777538). **Q** |
| edit | Edit | message-actions-edit | **own message only**. `allowUserEditMessage` and `canEdit`; not audio, Fluid/Loop, deleted, **Urgent**, a message with deeplinks, a failed file upload, a message being moved, or a meeting/call message in a channel; no inline `<video>`; not shared from a thread (579903 `O`). Channel: team/space `editMessagesEnabled` (null = allowed), team not archived, user not muted, not an email post (236668 `x`). Chat: status Delivered, or offline edit allowed. **No time limit anywhere.** **Disabled** when offline without offline edit | edit in place. **E** |
| forward | Forward. With multiselect it is a split button ▸ "This message" / "Multiple messages" (aria "Forward options") | message-actions-forward… | `canForward`, `enableForwardMessage` (live true), forwardable content. **Disabled** above `maxForwardMessageImageCount` (live 5) images, with tooltip "Forwarded messages have a combined image limit of {{maxForwardMessageImageCount}}. This message would exceed that limit." Multiselect: chat yes (live), channel no (live) | forward dialog; `POST …/conversations/{target}/messages/forward`. **F** |
| follow | "Follow thread" / "Unfollow thread" (ConvUX channels + SimpleCollab on, live); otherwise "Turn on notifications" / "Turn off notifications". "New" badge until seen | — | channel post, `canFollow` (`enableThreadedChannelFollowUnfollow` / `enablePostReplyChannelFollowUnfollow`, live true), follow state known, not shared from a thread | follow/unfollow the reply chain |
| copy-link | text always **"Copy link"**; title/aria "Copy message link" / "Copy reply link" / "Copy post link" | message-actions-copy-link | not sending, `canCopyLink` (chat: member, not pending, copying not blocked; private/shared channels need their flags, live true). Hidden for scheduled chat messages and in meeting chats on `thread.tacv2`/`thread.skype` | copies the deep link; announces "Copied to clipboard" |
| save | "Save this message" / "Unsave this message" (tooltip when saved: "Saved by you. Others won't see that it was saved.") | message-actions-save | `canSave` (member), saving enabled, not the notes-to-self chat. **Disabled** offline | `setReplyChainSaveState` → `PUT /v1/users/ME/conversations/{conv}/rcmetadata/{replyChainId‖messageId}` with body `{s, mid}`; announces "Message saved"/"Message unsaved". **S** |
| reminder | Remind me ▸ Now / Later today / Tomorrow / Next week / Custom (or Edit reminder, with Remove reminder) | message-actions-reminder | `enableRemindersSlice` (live **true** since 2026-11) | `createOrUpdateMessageReminder` (message-actions.md §13) |
| delete | Delete (title "Delete this message") | message-actions-delete | `canDelete`, not unshareable (862660 `P`). Chat: own message with `allowUserDeleteMessage` and not Sending, or chat-admin/owner delete rules (263162). Channel: own message with `deleteMessagesEnabled` (null = allowed), or team Admin with `adminDeleteEnabled`; never in archived teams or for muted users (236668 `j`). **Disabled** offline unless auto-delete is on | **deletes at once with no confirmation dialog**; the row becomes the tombstone with **Undo**. `DELETE …/messages/{id}?behavior=softDelete`. Undo: `DELETE …/messages/{id}/properties?name=deletetime`. Cross-posts open the cross-post delete dialog instead. **Del** |
| unshare-message | "Remove from chat" / "Remove from channel" | message-actions-unshare-message | `enableShareThreadRepliesToL1` (live true) and the message is a thread reply shared to the main view | `unshareThreadReplyMessage` |
| delete-bot-message | Delete | — | sender is a bot or agent | delete + feedback prompt |
| pin | **"Pin for everyone" / "Unpin for everyone"** | message-actions-pin | `canPin`; not 2-way SMS; not shared from a thread; ChannelReply only with the CSA API (987814). Channel: `enablePinPost`, moderation allows it, nothing archived (236668 `i`). **Disabled** offline | `setPinnedItemsThreadProperty` / `chatPinUnpinPinbarMessage`; opens the chat info pane. **P** |
| mute-post | "Turn off notifications" / "Turn on notifications" | post-actions-mute | `enableMutePostInChannel` and not `enablePostReplyChannelFollowUnfollow`. **Live: hidden** (follow replaces it) | — |
| unread | Mark as unread | message-actions-unread | Chat: always (thread pane only with a flag, live off). Channel: L1 post with `enableL1MarkAsUnread` (live true) | `markMessageAsUnread(convId, replyChainId, messageId)`; announces "Message marked as unread". **U** |
| ask-copilot | Ask Copilot | message-actions-ask-copilot | Copilot license; delivered text/HTML/card with text | — |
| share-to-outlook | Share to Outlook | message-share-to-outlook | copying not blocked, `shareToOutlookConfig.enabled` (live true, app `40517485-2262-4135-b174-401da4aa6f0f`), no inline video | opens the Outlook app ("Outlook" / "Share conversation over email"); 20 s load timeout |
| report-a-concern | **Report this message** (else "Report a concern") | message-report-a-concern | someone else's message, member, not federated, no DLP violation, and one of: inappropriate (`reportAConcernConfig` + `allowCommunicationComplianceEndUserReporting`), security risk (`enableReportingAsSecurityRisk` + `allowSecurityEndUserReporting`, live on), wrong detection | report dialog |
| translate | Translate / See original message | message-actions-translate | `allowUserTranslation`, `msgEnableMessageTranslate`, on-demand V1/V2; not audio, Fluid, card or inline video. **In chats replaced by the Translation submenu** | middle tier `POST chats/{id}/messages/languages/{lang}` |
| immersive-reader | Immersive Reader | — | `allowImmersiveReaderV2` (live true), has content, not audio/Fluid/video/DLP, sender not a bot | Immersive Reader |
| read-receipt | "Read by {{membersCount}} of {{total}}" ("No receipt info available") ▸ list of readers (click opens a 1:1 chat) | — | **own message in a group chat** (not 1:1, not a meeting, not in the thread pane, not Fluid). **Disabled** when nobody has read it | — |
| refresh | Refresh card | — | MediaCard messages | — |
| pop-out | "Open conversation in new window" / "Open thread in new window" (threaded) / "Open in new window" (unified flag) | pop-out | `allowPostPopout` (live true), not the web client | new window |
| highlights | Highlights from this conversation | — | Copilot; only when thread summarization is off | — |
| report | Report a concern (own divider) | message-actions-report | `customerAdHocAbuseReport` (live **false**) | — |
| thread-summarization | Summarize thread | message-actions-thread-summarization | reply chain long enough, flags on | thread pane with summary |

### Effective menus on this tenant (live flags; Copilot and app items left out)
- **Chat, own message, ··· from the hover bar** (threading off; Edit is on the bar):
  - Core: Reply with quote, Forward, Copy link, Save this message, Delete, Pin for everyone, Read by N of M (group chats).
  - Then a divider and the L1 secondary items, then Translation ▸, then a divider and **More actions ▸**.
- **Chat, someone else's message, ···** (Reply with quote is on the bar):
  - Core: Forward, Copy link, Save this message, Pin for everyone.
  - Then a divider and the L1 secondary items, then Translation ▸, then a divider and Report this message, then a divider and More actions ▸.
- **L1 secondary for a user with no usage history**:
  - The ids that pass `shouldRender`, in registry order, are `unread, share-to-outlook, translate, immersive-reader[, refresh]`, and the first 3 go to L1.
  - **In chats `translate` takes a slot but renders nothing**, because the Translation submenu replaces it. So chat L1 shows only **Mark as unread, Share to Outlook**, and **Immersive Reader moves into More actions**.
  - In channels L1 shows Mark as unread, Share to Outlook, Translate.
- **Classic channel post, ···**:
  - Core: Forward, Follow thread, Copy link, Save this message, Delete (own post or admin), Pin for everyone, Open conversation in new window. "Reply in thread" never appears (threading is ConvUX-only in channels); Edit (own post) and Reply are on the hover bar.
  - Then the L1 secondary items, Report this message, More actions ▸.
  - Seen on Teams web as OST Test 2 (2026-11-27, TASK-0380): someone else's post shows Mark as unread, Share to Outlook, Translate | Report this message | More actions ▸ (Immersive Reader, then apps' actions). A reply has no Mark as unread, so its L1 is Share to Outlook, Translate, Immersive Reader, and More actions ▸ holds only apps' actions. Your own post or reply has Delete in the core items and no Report this message.
- **Right-click**: the same menus with the reaction strip on top, and Edit / Reply with quote / Reply in thread kept in their registry slots.

## 14. Reactions under a message (226455, 1975, 21117, 573742, 217146, 833469)
- **Data**: `diverseEmotions.items[] {commonKey, count, emojiIdList, currentUserReaction, users[{userId, emotionKey, time}]}`.
  - `commonKey` drops `-tone\d`.
  - Server key "like" corresponds to the emoji asset "yes".
  - Names: Like / Heart / Laugh / Surprised / Sad / Angry, otherwise the emoji metadata description.
- **Summary**: `diverse-reaction-summary`, aria "Reaction summary". Chat: only if
  there are reactions and the message is not deleted. Channel: 1975.
- **Pill** (`diverse-reaction-pill-button`):
  - A small circular secondary ToggleButton, `checked` when the user reacted.
  - Up to 3 emoji variants (skin tones, the user's own first).
  - The count shows only when > 1, bold when it includes the user's reaction.
  - aria "{n} {reactionName} reaction(s)."
  - Click toggles: it removes the user's exact id, or adds it with the user's skin tone.
  - Right-click opens the who-reacted list.
- **Order**: pills with the user's reaction first, by count descending, then
  the rest in item order.
- **Overflow** (`Ze`):
  - Slot count is `overflowAfter` (chat live 5; classic channel 100; ConvUX channel uses the chat value) when width ≥480, otherwise 3; one fewer below 360 when the add button is present.
  - The width budget is slots × 36px. Pill width estimate: n_emoji×20 + 4 + digits×8 + 14 (a single pill is 34px).
  - The overflow button `diverse-reaction-overflow-button` reads **"+N", where N = the sum of the hidden counts (people), not the number of emoji**. It opens a hover menu "More reactions".
- **Who reacted**:
  - A hover menu (300 ms delay, below, offset 4) with **no per-emoji tabs**, titled with the reaction name.
  - Rows are 32px, list height min(n×32, 236)px.
  - Each row: avatar, name, and the emoji (for diverse or overflow lists); newest first.
  - Clicking a row opens a 1:1 chat.
  - On your own row, Delete/Backspace removes your reaction ("Delete your reaction (Delete)").
  - If the count doesn't match the loaded users, more are paged in through `messageAnnotations`.
- **Add-reaction button** (`add-reaction-picker-entry-point-button`, tooltip "More reactions"):
  - Chat: after the pills when `enableMultipleReactionsPerUser` (live true).
  - Channel: on posts only (not replies) when `enableAddReactionInReactionSummary` (live true); it shows even with zero reactions.
- **Limits**:
  - With multiple reactions per user, a user can add up to **20 distinct reactions**. Picking another skin tone of an emoji replaces the old tone.
  - With the flag off, a user has one reaction (`replace=true`).
  - HTTP 413/400 → banner "Current message size limit reached. We can't add any more reactions."
  - `canReact` is false in archived teams, for scheduled messages and for targeted messages.
- **Picker** (940673/205928):
  - Search "Find something fun".
  - Tabs: Recent (roams via `recentReactions`), Smilies, Hand gestures, People, Animals, Food, Travel and places, Objects, Activities, Symbols (+ Custom).
  - Metadata: `{statics}/evergreen-assets/personal-expressions/v1/metadata/{emoticonAssetVersion}/{locale}.json`.
  - Right-click a diverse emoji for 6 skin tones. Emoji tooltips appear after 1500 ms.
- **Service**:
  - GraphQL `updateMessageEmotion(convId, messageId, key, action:"add"|"remove")`.
  - Add: `PUT {chatsvc}/v1/users/ME/conversations/{conv}/messages/{id}/properties?name=emotions[&replace=true]` with body `{"emotions":{"key":"<key>","value":<epoch ms>}}`.
  - Remove: `DELETE` on the same URL with body `{"emotions":{"key":"<key>"}}`.
  - Who reacted: `GET v1/threads/{conv}/messages/{id}/annotations?filter=Type&value={key}&pageSize=100`, the next page asked for with a `cursor` request header; the answer is `{annotations: [{mri, …}], hasNext, cursor}` (Teams' Unlimited Reactions, 763654 `xt`). A busy message's `emotions` property lists only some of who reacted and its `annotationsSummary.emotions` (`{key: count}`) has the counts: the pill counts from the summary, and while its list is open Teams pages in everyone (`hasNext`), listing the fetched people first, then the ones the message lists. OST since TASK-0616. A page that fails (throttled, offline, refused): Teams logs "Unlimited Reactions: Error handling users fetch" and keeps `hasNext`, and the pill's list (`dt`) is filled only once `hasNext` is false, so the list stays empty while the hook asks for the page again (read in 26304's 763654 `xt` and `dt`; the list component has no loading or error state). OST keeps whom it has (the message's own when the first page fails) and adds "Couldn't load everyone who reacted." under the list rather than look as if fewer people reacted; opening the list again asks again.
- Note: the `expandedReactionsConfigs.summaryStyle` value ("bubble"/"flat") is
  read only by an unexported hook in 185439, so it has **no visible effect** in
  this build.

---

### Measured in the client (winpc, 2026-11-07; CSS px with the DPR 1.5 factored out)
**Hover bar** (`message-actions-container`)
- 246 × 32 for 4 reactions plus one action (Teams desktop 26334 on testpc2, DPR 1, 2026-12-13, TASK-0785; winpc's DPR 1.5 read it as 245 × 32 with 31 px buttons and 6 px at the end); white, radius 4, Fluent shadow16 (a drop-shadow on the PopoverSurface).
- It sits **end-aligned on the bubble's top edge**: its right edge is the bubble's right edge, and its bottom is the bubble's top.
- Contents, left to right:
  - 7 px in, the reactions: 32 × 32 buttons, each with a 20 px emoticon at (6, 6). On hover the emoticon scales to 1.2 (24 px) and the button gets no background.
  - More reactions (EmojiAdd20).
  - A vertical Fluent Divider: 8 wide, padding 0 4, with a 1 px NeutralStroke2 line 21 px tall at y 5.
  - The action (Edit20 on yours, the quote glyph on others').
  - More (MoreHorizontal20, 32 × 32).
  - 7 px of padding at the end (buttons at 7, 39, 71, 103, More reactions at 135, the divider at 167, the action at 175, More at 207).
- Icons are Fluent transparent buttons: #424242 at rest; on hover the filled glyph in brand.

**Emoticons** are Teams' images, not system emoji:
- Image: `{statics}/evergreen-assets/personal-expressions/v2/assets/emoticons/{id}/default/{size}[_anim]_f[_s{tone+1}].png?v={etag}`.
- Metadata: `/evergreen-assets/personal-expressions/v1/metadata/{emoticonAssetVersion}/{locale}.json`, live version `ec4576179210cde40ce5494513213583`. It holds the categories, with `id`, `description`, `shortcuts`, `unicode`, `etag`, `diverse` and `keywords` for each emoticon.
- Sizes (401251 `b`): extra-small 16/20, small 20/50, medium 30/60, medium-large 40/100, large 50/100 and extra-large 100, normal/hi-DPI.
- The hover bar's reactions are medium and the reaction pills are small.
- The server key `like` is drawn with the `yes` asset.

**Reaction summary**
- Pills are 34 × 26 and fully round, 2 px apart.
- The row overlaps the bubble's bottom edge by 4 px. It sits 15.7 in from the bubble's start on others' messages, and at the bubble's **end** on your own.
- A pill holds a 20 px emoticon at (7, 3); its count shows only when it is over 1.
- Your pill has a brand border; others have NeutralStroke2.
- The add-reaction button (34 × 26) has a 1 px NeutralStroke2 border and EmojiAdd16 at (9, 5).

**Who reacted** (`diverse-reaction-user-list-popover`, hovering a Fire pill reacted by one person)
- A Fluent MenuPopover centred under the pill, its top 4.3 below the pill's bottom.
  - 198 wide for a short name; min-width 138, and rows have max-width 290.
  - White, radius 4, shadow8, padding 4 / 0 / 8; 85.3 tall for one row.
- Header: the reaction's name ("Fire"), 12 px weight 300, NeutralForeground3, padding 8 / 16 (32 tall, at y 4.7).
- The list (`diverse-reaction-user-list`, role menu): at y 36.7, padding 4, min-height 32, max-height 236, scrolling; items 2 apart.
- A row (`diverse-reaction-user-list-item`, aria "Chat with {name}"):
  - 32 tall, radius 4, padding 6 / 6 / 6 / 12;
  - the 20 px round avatar at (12, 6);
  - the name at 38 (a 2 px padded span), 14 px, weight 400, NeutralForeground2, clipped.

**Reaction picker** (`reaction-picker-root`, 317 × 372)
- Search: 242 × 32 at (16, 16), NeutralBackground3, radius 4. The placeholder is "Find something fun"; the aria label is "Search for emoji, GIFs or stickers".
- Customize default reactions: 32 × 32 at (270, 16).
- One scrolling list runs from 56 to 320:
  - A heading (14/20, weight 500) 10 px down for the first section and 2 px for the rest.
  - The grid 22 px under the heading: 290 wide, with 15 px top and 20 px bottom padding, of 46 × 46 buttons, six a row. Each holds a 30 px emoticon at (8, 8).
  - Emoticons with skin tones carry a 5 × 5 #B9B9B9 dot at (40.3, 0.6).
- A divider at y 320, then the tabs: 27.3 × 43.3 each, from x 8.7.
  - The selected tab is #EBEBEB.
  - Each tab icon is the top half of `/evergreen-assets/personal-expressions/v2/assets/categories/{categoryId}/thumbnail.svg` (a 20 × 40 single-colour sprite) at (3.6, 11.7): brand when selected, NeutralForeground3 otherwise.
- **Recent** is the user property `recentReactions`: a JSON string of ids, newest first, capped at 36. Reacting moves the id to the front, and Teams writes the property back.
- Without that property, Recent is `recentReactions.defaultReactions` (live: surprised, cry, angry, hearteyes, cool, handsinair, fistbump, fire, … rock).
- **Quick reactions** are the user property `defaultMessageReactions`; without it, like, heart, laugh and surprised.

**Channel posts and replies** (OST Test Team › General, a classic channel)
- Card (`channel-pane-message`): 716 wide, white, radius 4, shadow 0 0 2 rgba(0,0,0,.12) + 0 1 2 rgba(0,0,0,.14), no border.
  - The post: a 32 px avatar at (18, 16) with a 10 px presence badge at (40, 38). The name (14 px) is at (60, 21.8), with the time (12 px #616161) 10 after it.
  - The text is at (18, 64), 680 wide. The reaction summary (`channel-message-reaction-summary`) sits 17 under the text; the add button always shows.
  - Replies (`response-surface`): a 0.67 px #F0F0F0 line on top, 8.7 padding. Each reply has a 20 px avatar at 18 with a 6 px badge at (14, 14), the name and time (12 px, 8 apart) at 50, and the text 20 down (646 wide). Replies are 56 apart.
  - "Reply in thread" (`quick-reply-placeholder-reply`, 14 px semibold #616161) sits in a 48 px row under a #F0F0F0 line, with your 20 px avatar at 18 (with your presence badge).
  - Every person's picture carries their presence (rechecked in OST test channel 2 and General, 2026-11-29/30: Away clock, Available tick). OST asks the presence service for the posts' and replies' authors (`loadPresences`) and the backend's minute poll keeps them current (TASK-0406).
- Member changes (AddMember, DeleteMember and the like) aren't posts. The org-wide team's General, whose only messages are the service adding OST Test 2 and OST Test 3 (initiator unknown), shows Teams' empty-channel welcome (winpc, 2026-11-29/30); Teams draws member changes in the channel's info pane (`channel-info-pane-add-delete-member-renderer`). OST skips them in a posts channel, as it skips layout changes and Channel Agent adds.
- **A channel with no posts** (`channel-empty-state`, measured on winpc 2026-11-30 in Secure Coast Network Solutions ▸ General): Teams' channel picture (`evergreen-assets/illustrations/v2/channel-{l,d}-standard.svg`, 256 × 256), centred in the posts area; 10 under it the title (18/24 bold, centred, 450 wide), 10 under that the description (14/20).
  - Title (module 118491 `tt`): for the channel's owner "Welcome to your new team!" (General), "Welcome to your new channel", "… private channel", "… shared channel"; for a member "Welcome to the {team} team!" (General), "Welcome to the {channel} channel", "… private channel", "… shared channel".
  - Description (`at`): the channel's description for a member when it has one (the org-wide General: "Secure Coast Network Solutions"), else "You got the group together. Go do things!" for General's owner and "Let's start the conversation." otherwise.
- Hover bar (`channel-message-action-menu`, 241.3 × 32): Like, Heart, Laugh, Surprised, More reactions | Edit (yours), More options.
  - On a post it sits inside the card, 10 from the end and 11 down.
  - On a reply it sits at the card's end, its bottom 3.7 above the reply.
- ··· on a post: Forward, Follow thread / Unfollow thread ("New" badge), Copy link, Save this message, Delete, Pin for everyone, Open conversation in new window | Mark as unread, Share to Outlook, Translate | More actions. 260 wide.
- **Open conversation in new window** (measured on winpc, 2026-11-09):
  - A child window, 588 x 493, titled "<team> | <channel>", with the child-window title row.
  - Header (61, #FAFAFA, a #E0E0E0 line under it, padding 0 7 0 20):
    - the team's picture (32, radius 2) at 20;
    - the channel (14/20 semibold) at 62, 9.7 down, and "Post by {author}" (12/16 #616161) at 31.7;
    - at the right, a 1 px #F0F0F0 line from 18 down, then More channel options (32 x 31.3): Find in post (Ctrl+F) | Follow / Unfollow thread;
    - while finding, Find in post's toggle (32, brand) comes before it, and the find pane fills the window.
  - The thread on #FAFAFA (runway padding 7 16 3), as one 526-wide card (radius 8, shadow 4):
    - the post: the avatar 32 at (18, 16), the name (14/20) at 60, 13.4 down, the time (12/17.14 #616161) under it at 33.4 then "Edited" 8 after, the text at (18, 64), the reaction summary 17 under it;
    - a 0.67 px #F0F0F0 line;
    - each reply in a 70.3 block: the avatar 20 at (18, 8), the name (12/17.14) at 50, 8 down, the time under it at 25.1, the text at (50, 42.2), 8 below;
    - where the day changes, a 16 px timestamp-divider ("Today", 12/16 #424242, centred).
  - Hover bars: on the post, 10 from the card's end and 11 down. On a reply, flush with the card's end, 28 above the block (its bottom 4 into it).
  - "Reply in thread": Teams' compose (Format, Emoji, Attach, Loop, Actions and apps | Send), 28 in and 30 from the right, 26.7 above the bottom.
  - Messages come from the reply chain, `GET {chatsvc}/v1/users/ME/conversations/{channel};messageid={post}/messages` (the post first, then its replies). Replies go to the same conversation.
- **Follow thread** (seen on the wire while toggling it in Teams):
  - `PUT {chatsvc}/v1/users/{me}/conversations/{conv}/rcmetadata/{root}` with `{"f":1}` to follow, `{"f":3}` to unfollow;
  - then `PUT …/messages/{root}/properties?name=emotions` with `{"emotions":{"key":"follow","value":1|0}}`.
  - The menu shows "Unfollow thread" (ChatMultipleMinus20) when following and "Follow thread" (ChatMultiple20) otherwise.
  - A post you wrote shows "Unfollow thread" with neither record (auto-follow of authored threads).
- Emotion keys `acks`, `follow` and `star` are not reactions; the summary skips them (719107 `OS`).
- ··· on a reply: Forward, Copy link, Save this message, Delete | Share to Outlook, Translate, Immersive Reader | More actions. Content-sized (166.6).
- Edit in place uses the multiline compose (always, even for one plain line). It spans the card in the item's place, from the line above it; the hint sits under it, then 11.4 to the next reply.

**Reaction overflow and pressed state** (live, with seven reactions from the test account)
- Teams showed five pills plus `diverse-reaction-overflow-button` "+3" (aria "3 overflow reactions."). The button is 28 × 26 (padding 0 6, min-width 26) with a 0.67 px #E0E0E0 border and 12 px text.
- The overflow hover list is titled "More reactions" and is 198 wide.
  - Each row shows the reaction's emoji (20 px).
  - Our own rows end in a Dismiss16 remove button 6 from the row end, with the emoji 14.7 before it. Its aria is "Remove reaction".
  - Pill lists have no remove button.
- Pill borders are 1.33 px in brand when the reaction is ours.
- Hover-bar reactions we gave with exactly that id get a 14 × 2 #444791 underline (BrandForeground2), centred, 27 down; a toned Like does not press the plain one. More reactions is underlined when we reacted with something outside the quick reactions.
- Teams' estimate (`xe`): a single-count pill is 34; otherwise emoji × 20 + 4 + digits × 8 (× 1.0676 when ours) + 14. Room is five slots × 36 (three under 480 wide).
- Own pills sort by count, with ties going to the one we reacted to first; then the rest follow in arrival order.
- A pill shows its first three variants in arrival order. When there are more and ours is toned, the first untoned one gives way (`Ne`).

**Reaction keys** (77708, verified live)
- Teams works in emoticon (client) ids and maps three to the service's keys: client `yes` is the service's `like`; client `like` is `likeWithFaceMSER`; client `star` is `starMSER`. Every other id is the same on both sides.
- The summary groups by common key: the client id without a final `-tone{digit}` (at most 40 characters before it).
- A toned reaction is sent as `{id}-tone{n}`; a toned thumbs-up from Teams is `yes-tone2` on the wire (seen live).

**Skin tone** (user property `preferredSkinToneIndex`, a string "0"–"5": none, light, medium light, medium, medium dark, dark)
- With a tone set, emoticons with tones show in it in the picker, and the hover bar's Like becomes `yes-tone{n}`.
- Clicking a pill we have not reacted with adds the emoticon in our tone. Picking another tone of an emoticon we reacted with replaces our old one.
- Picker cells of reactions we gave read "Undo {name}". Toned cells read "{name} with {tone} skin tone", e.g. "Hands celebrating with no skin tone".
- Right-clicking a cell with tones opens the six tones: a 309.3 × 79.3 surface, padding 16, radius 4, 7.6 right of the cell and 65.4 above its top. It holds 46 px cells (`emoticon-button-{id}-tone{n}`).
- Saving a tone in OST was picked up live by the desktop client: its hover-bar Like became `yes/default/60_f_s3.png`.

**Customize default reactions** (`customize-reactions-trigger`, EmojiEdit20 at (269.7, 15.7) of the picker)
- `customize-reactions-dialog`: 600 × 392.7, radius 4. The title is "Customize your reactions & appearance in Teams" (20/28 semibold, at 24.7, 24.7). Under it, "Click on a reaction below, then choose an emoji to replace it with." (14/20, at y 61.3).
- Five slots (`customize-reaction-picker-entrypoint`), 46 × 46 with 15 px gaps, centred at y 116.7.
  - Each slot has a 1 px NeutralStroke1 border and radius 4, with the 30 px emoticon at 8. While its picker is open the slot is NeutralBackground1Hover with border #C7C7C7.
  - An empty slot is "Choose an emoji" with Add24.
  - Clicking a slot opens the reaction picker centred under it. That picker has no customize button, and its search is 256.7 wide.
  - Backspace or Delete removes a slot (the hint "Use backspace or delete to remove reaction" is read out).
- Below the slots, "Choose a skin tone. After selection, reactions and emoji will appear with this skin tone." (470 wide, at y 198.7). Under it, `skin-tone-radio-group` at y 258.7:
  - six 42 × 50 radios, 15 apart and centred, each a 30 px circle at 6;
  - the circles are radial gradients from 26.4 % to 100 %, centre (8.86, 22.5), radius 23.19: #FCD53F→#FFB02E, #F4BFAA→#B77C6C, #E8B192→#A0685B, #B28876→#794E54, #875D59→#4E2C32, #26131B→#503B3B;
  - the selected radio has a 30 × 4 brand bar with radius 2 at y 40.
  - Choosing a tone re-tones the slots that have tones.
- Cancel and Save are 96 × 31.3 at (375.3, 336.7) and (479.3, 336.7). Save is disabled (#F0F0F0 with #BDBDBD text) until something changes.
- Save writes `defaultMessageReactions`: a JSON string of service keys (live: `["yes-tone2","heart","laugh","surprised"]`; `yes` saves as `like`). It also writes `preferredSkinToneIndex` when the tone changed.

**Quoted reply** (verified by sending one from Teams and reading it back)
- **Preview text** (443282 `QuotedReplyContent`, constants 572771). The preview walks the quoted message's nodes:
  - text as it is;
  - an Emoji img as its `alt`, and a CustomEmoji as `:alt:`;
  - any other `img` or AMSImage (GIF, sticker, picture) as " 📷 ";
  - an AMSVideo as " 🎥 ";
  - `li` as "n." in an `ol` or "•" in a `ul`.

  Teams stops taking nodes once the text is longer than 200 characters. Verified on Teams web: quoting "OST TEST 58 before the GIF" + GIF + "and after it…" gave "OST TEST 58 before the GIF 📷 and after it …". OST sent a reply quoting a sticker with preview `📷`, and Teams web rendered it.
- Wire format: `<blockquote itemscope itemtype="http://schema.skype.com/Reply" itemid="{id}"><strong itemprop="mri" itemid="{mri}">{name}</strong><span itemprop="time" itemid="{id}"></span><p itemprop="preview">{text}</p></blockquote>` followed by the reply's `<p>`.
- The service puts one `\n` between the card and the reply. `properties.qtdMsgs` is the JSON-stringified references and is sent only when quoting; the service adds `validationResult`.
- Card, both in a bubble and in the compose box:
  - NeutralBackground2, a 1 px NeutralStroke3 border, radius 4, shadow2;
  - a 2 px #C7C7C7 bar 4 in;
  - from 18 in, the name and `M/D/YYYY h:mm A` in 12 px NeutralForeground3, 8 apart, then the text in 14/20;
  - 8 px at the end.
- In a bubble the card is at (15.7, 10.7), 52 tall, and the reply text sits 4 below it. Clicking it goes to the quoted message.
- In the compose box the card is 56 tall, at (12, 14) of the editor. The header row is 20 tall and ends with a 20 px "Remove Reference" button.

## 15. Compose box (266342 simplified compose; 899468 classic)
- `enableSimplifiedCompose` (live **true**) → the **simplified** compose (`rr`) is used.
- **Single-line state**: the editor sits in a row with a **side toolbar** on its right (`sendMessageCommands-*`).
- **Multiline state**: the side toolbar goes away and a **bottom toolbar** appears under the editor (`simplified-compose-bottom-toolbar`, `newMessageCommands-*`).
  - It switches to multiline when the formatting bar is expanded, there are files or cards, there is block content, or the text wraps (IntersectionObserver / chars-per-line estimate, 461103).
  - It switches back when the editor is empty and has no files or cards (458473).
- **Toolbar buttons, in order** (the same list feeds the side and bottom toolbars):

| # | id (data-tid suffix) | label | shown when |
|---|---|---|---|
| 1 | `expand-compose` | Show Formatting options / Hide Formatting options (Ctrl+Shift+X) | always |
| 2 | `UnifiedFunPicker` | Emoji, GIFs and Stickers | `enableUnifiedFunPicker` (live true) and emoji, Giphy or stickers allowed. Flag off: separate "Emoji", "Giphy", "Sticker" buttons |
| 3 | `FilePicker` | Attach files (tooltip "{{title}} (Alt+Shift+O)") | `enableAttachFilesInSimplifiedCompose` (live true). Flag off: Attach moves to the end group before Send |
| 4 | `open-compose-copilot` | Write with Copilot | Copilot compose gate passes |
| 5 | Loop | Loop components; with text present "Make this collaborative" | `enableStrategicAppsForSimplifiedCompose` (live true), Loop allowed, not editing |
| 6 | `message-extension-flyout-command` | Actions and apps ("+") | `enableMEFlyoutButton` (live true), not anonymous |
| end | `send` | **Send**; **Done** while editing (preceded by `discard-draft` "Cancel"); "Send with Copilot assistance" button before it when that feature applies | always |

- **No auto-overflow in the simplified compose**: only the empty `main`
  placeholder group has autoOverflow (410660), so these buttons never collapse.
- The **classic toolbar** (simplified compose off) is a different set, with auto-overflow titled "Messaging extensions":
  - Main group: Format, "Set delivery options", Emoji/Giphy/Sticker, Attach, Loop, Copilot, "Schedule a meeting", "Meet Now" (channel reply), message extensions.
  - Then the video clip camera.
  - End group: [Cancel edit], Send.

### Measured (winpc, 2026-11-07)
- **Chat compose, single-line**:
  - The box is 748 × 45.3 at 72 in on each side, white, with a 0.67 px #E0E0E0 border and radius 6. The footer keeps 2 + 16 px for the hint and 6 more under it.
  - The editor's padding is 10 16 8 12 (14/20, min-height 38). The placeholder is #616161.
  - The side toolbar has 32 px buttons, 6.7 down: Format, Emoji/GIFs/Stickers, Attach, Loop, Actions and apps. Then the send group (40.7 wide): a 24 px divider 4 in, then Send 8.7 in, ending 6.7 from the box's end.
  - Focused, a 2 px brand line runs along the bottom.
- **Formatting bar open**:
  - The box grows to 193.3: the bar is 43, the editor at least 104, then the 44.7 bottom toolbar.
  - Bar buttons start at (6.7, 9.7), in groups 8.6 apart with a divider. Buttons that don't fit go to "More options" (···). Discard (Delete20) sits at the end, 6.7 in.
- **In-place edit** (Edit on your message):
  - The compose replaces the bubble, its name line and its reactions. It is 172 in from the list's start and 72 from its end (648 wide in an 892 pane), 12 below the item's top.
  - Top part: border on all sides but the bottom, radius 6 6 0 0. The editor holds the quote card (with Remove Reference) at (13.3, 14.7), then the text.
  - Bottom toolbar (`simplified-compose-bottom-toolbar`, 44.7 tall, 0.67 px #E0E0E0 bottom border, radius 0 0 4 4):
    - buttons 6 down: Format, Emoji, Attach, Actions and apps;
    - then the send group: the divider at 4, Cancel (`newMessageCommands-discard-draft`, Dismiss20) at 8.7, Done (`newMessageCommands-send`, Checkmark20) at 40.7, ending 6.7 in.
  - Under it, right-aligned 17 in (12/16): the link "Shift+Enter" (BrandForeground1 #4F52B2, aria "Select Shift+Enter to open settings"), 4 px, then "starts a new line." (#242424).
  - **Escape does nothing while editing.** **Cancel always asks** with `messagedraft-discard-dialog`:
    - 600 × 156, radius 8; the title "Discard draft" (20/28 semibold) at 24.7 and Close;
    - "You can discard your draft or cancel to keep editing" at (22.7, 62);
    - Cancel and Discard (brand), 96 × 31.3, at y 100.
  - A Teams edit (seen live) keeps the quote's blockquote and `qtdMsgs` and sends the full property set. The service then stores `edittime` (ms) and `version` = `edittime`; `clientmessageid` and `composetime` are unchanged.
  - **Edit box tools** (winpc 2026-11-23, TASK-0263, ost-test1's own chat, OST TEST 95; edit PUTs captured read-only):
    - The toolbar is Format, Emoji, Attach files, Write with Copilot, Actions and apps (32 apart), then the divider, Cancel and Done. There is no Loop button.
    - Attach files opens the compose box's popover (305 wide, centred on the button, bottom on the toolbar): the recent-file suggestions, Attach cloud files, Upload from this device. A picked file shows as its attachment card in the edit box, and the message's own files show the same way with Remove attachment. Done sends the message's files less those removed, then the new ones, as `properties.files` in a send's form.
    - Actions and apps opens the short menu: 234.3 wide, rows 218 × 36 from (7.7, 12.7), ending 2.7 before the button's right edge, its bottom on the toolbar. The rows are Collaborate with Loop, Set delivery options and Record video clip. A channel post's edit (the post composer) adds Change permissions and Post in other channels.
      - Collaborate with Loop puts a Loop paragraph in the edit box, as the compose box's Loop button does. Done appends the FluidEmbedCard span to the content and its card (`sourceType` "Compose") to `properties.cards`. The component's trash asks "Discard draft message / The Loop component will be deleted." and Teams then deletes the file (Graph DELETE).
      - Set delivery options lists Standard and Important (217.3 × 113.3, right on top of the button, kept 16.7 inside the window; no Urgent). Important shows the IMPORTANT! row in the edit box. Done sends `importance` "high"; Standard sends "".
      - Record video clip opens the recorder. Its clip goes into the edit box. (Not recorded on winpc: the camera is used only in test calls.)
  - **A message's own clip and Loop component** (winpc 2026-11-24, TASK-0265, "OST TEST 263 edit tools" in ost-test1's own chat; PUTs captured):
    - The clip shows in the editor as the compose box's clip card: 400 × 225 (`video-placeholder`, radius 4) 14 in and 32 down, the play button (48, 40 % black) and the duration (46 × 32, 40 % black, 12 from the corner), the text 2 under it. On hover Remove video clip (a 33.3 × 32.7 white group, 0.67 #D1D1D1, radius 4) overlaps its top right corner (4 out, 3 up).
    - The Loop component shows under the editor as the compose box's: 614.7 wide (16.7 in), 372 tall, the header with the file's name, the link's description ("People in your organization with the link can edit") and Discard. Discard asks "Discard draft message / The Loop component will be deleted." (Close / Discard) and Teams deletes the file at once (`DELETE graph/v1.0/drives/{d}/items/{i}`), before Done.
    - Done without them: the AMSVideo element goes (its empty paragraph stays: `<p>&nbsp;</p><p>text</p>`), `amsreferences` loses its object; the FluidEmbedCard span goes and `properties.cards` becomes "[]". Kept, they are sent as they were.
    - Every edit PUT (chat or channel) carries `amsreferences`, `properties` importance, subject, title, cards, links, mentions, onbehalfof, files, policyViolation null, formatVariant, edittime, and top-level `crossPostChannels: []`.
  - **A channel post's edit is the post composer** (winpc 2026-11-24, TASK-0265, "OST TEST 265 post edit" / "OST TEST 265 plain post" in OST test channel): the post card is replaced by the composer (716 wide, radius 6): the author row with **Close** (dismiss, not Discard), the cross-post row when the post went to other channels, the subject, the formatting bar **without Announcement**, the editor, then Emoji, Attach files, Write with Copilot, Loop components and Actions and apps (no ···), and **Post** (96 × 31.3). "Enter starts a new line." under it.
    - Actions and apps: Collaborate with Loop, Set delivery options, Record video clip, Change permissions, Post in other channels (234.3 wide, centred over the button).
    - Saving: a post that isn't cross-posted: the chat service PUT with `subject`, `title`, `replyPermission` (once set), `postType` "Standard", `crossPostChannels: []`. A post given other channels: `POST {csa}/v1/teams/{team thread}/channels/{channel}/posts/{post}/crosspost` {message, parentChannelId, channelIds (the others), messageId, amsStorageLocations {}}. A cross-posted post (`properties.crossPostId`): `PUT {csa}/v1/teams/users/me/crossposts/{id}` {message (with crossPostId), originatingChannelId, channelIds (the ones kept and its own), messageId, amsStorageLocations {}, isAmsResourcesUpdated false}; its channels come from `GET …/crossposts/{id}` (successfulChannelIds: the others, then its own). The message in these calls has the message's link, sender and times, and its `version` is the edit time.

### "+" and delivery options (measured, winpc)
- "+" (`sendMessageCommands-message-extension-flyout-command`) opens a 341.3-wide surface:
  - the search box (`extensibility-app-picker-search-input`) at (14.7, 17.3), 310 × 30.7, "Search for apps";
  - `SECTION_firstPartyMessageExtensions`: Schedule message, Set delivery options, Schedule meeting, Record video clip. Rows are 36 tall with a 20 px icon 8 in and the label at 40, 14/20;
  - then a separator, `SECTION_recent` (installed apps, e.g. Clipchamp, Approvals, Power BI, Praise, Updates, Viva Learning, Workflows), "Add a new app" with store suggestions (90 px rows with Add buttons), and "Get more apps".
- Set delivery options opens a 317.3 × 161.3 listbox:
  - `standard-delivery-option` (Chat20Regular), `important-delivery-option` (Important20Regular, #C4314B), `urgent-delivery-option` (AlertUrgent20Regular, #C4314B, 4 further in);
  - rows are 48 tall; the title is 14/18.7 and the description 12/16, at 40.7;
  - the selected row is #F5F5F5 with Checkmark20 at 284.
- With Important chosen, the compose shows an "IMPORTANT!" row above the editor: 26 tall, 14/20, weight 700, uppercase, #DA3B01. The box grows to 71.3.

## 16. Formatting bar (111774, `simplified-formatting-toolbar`; shown when expanded)
Groups are separated by dividers; empty groups are skipped.

| group | items |
|---|---|
| 1 | Bold, Italic, Underline, Strikethrough |
| 2 | Bulleted list, Numbered list |
| 3 | Text highlight color, Font color, Font size |
| 4 | Quote, Insert link, Code block (`enableCodeBlockTopToolBarButton` live 1; "Code snippet" only when `disableCodeSnippet` is off) |
| 5 | [Announcement: new channel post only, not editing], Rich style, Code (inline), Clear all formatting |
| 6 | Decrease indent, Increase indent |
| 7 | Insert horizontal rule |
| 8 | Insert table, Insert column or row, Delete column, row, or table |
| 9 | Undo typing, Repeat typing |
| end | Cancel (editing only) |

- **Popups**:
  - Rich style: Heading 1/2/3, Paragraph.
  - Font size: Large/Medium/Small.
  - Font color: "Automatic" + palette.
  - Highlight: "No highlight" + palette.
- **Overflow**:
  - Overflowing items go into "More options" (`newMessageCommands-more-options`), taken **from the end** first. A divider left at the cut is dropped (751803).
  - Fit is measured by the Fluent toolbar; there are no fixed widths.
  - Container-query CSS sets the slot column gap to `calc(100% − 28rem)` (≥240px), `− 38.5rem` (≥480px) and `− 49rem` (≥640px; threaded channel `− 52.7rem`). The bar has max-width 940px.

### Measured (winpc, 2026-11-07)
- **Bar.** `simplified-formatting-toolbar` is 43 tall. Buttons are 32 px from x 6, y 9. Groups are 8.7 apart with a divider (9 on Teams desktop 26304/26334, where the bar sits inside the compose box's 1 px border, at (1, 1) and 850 wide in 852, the editor 44 under the box's top). The glyphs are Fluent's 20 px icons cut to their 16 px middle (viewBox 2 2 16 16) and drawn at 16; Text highlight color's whole 20 px icon at 18, Code block's at 20 (its button 2 lower), all NeutralForeground2 (TASK-0703). At 746.7 wide it shows Bold … Code block, then More options at 416 (no divider), with Discard at the end.
  - The width tiers (490 / 385 / 280) follow the conversation's width, not the box's. A 468 px box in a 532 px conversation (1280 with the threads pane open) shows B I U S | lists | Highlight, Font color, Font size | ···.
  - The bar is a flex row with `column-gap: calc(100% − 49rem)` (rem = 10 px; 38.5rem from 480 wide, 28rem from 240). So the buttons' toolbar is 490 − 32 = 458 wide from 640 up (measured 458 at 746.7); items that don't fit, with More options, go to the menu.
  - Every button's icon was copied from Teams' DOM into `fmt-*.svg` (Teams draws Fluent 20 px icons in a "2 2 16 16" viewBox).
- **More options menu.** 247 wide, max 306 tall (it scrolls), padding 8/0, radius 4, shadow 16.
  - Rows are 32 tall with a 16 px icon at 15.7 and the label at 41.7. Rich style is 34.3 tall with a 20 px icon and its label at 45.7.
  - Dividers are 16.7. Rich style shows the current style ("Paragraph") and opens its menu beside it.
  - Labels: "Code (Ctrl+Shift+C)", "Clear all formatting", "Decrease indent", "Increase indent", "Insert horizontal rule", "Insert table", "Insert column or row", "Delete column, row, or table", "Undo typing", "Repeat typing".
- **Highlight and Font color.** A 125.3 × 101.7 popover centred over the button, its bottom at the button.
  - "No highlight" / "Automatic": 100 × 24.3 at (12.7, 8.7), with a #D1D1D1 hairline.
  - Eight 16 px swatches, 28 apart, from (12.7, 45), radius 4, border rgba(37,36,36,.2).
  - Highlight colours: Kobi red #DF9299, Rose bud #F4A593, Goldenrod #FDD472, Primrose #E5F18F, Mantis #82CDA8, Regent St. blue #9DD9DB, Periwinkle gray #C7D4E8, Pale rose #EBD3E1.
  - Font colours: Red #B6424C, Tuscan orange #CD5937, Sunglow #FDC030, Pear #BDCB4C, Eucalyptus #2B9B62, Faded jade #37797B, Fun blue #1E53A3, Tyrian purple #A5397A.
- **Font size** (`compose-font-size`). 104.8 × 113.3, padding 8/4. Large / Medium / Small rows are 91.5 × 28, 32 apart, label at 12. Large sends `font-size:x-large`, Small `small`; Medium removes the size.
- **Rich style.** 130.4 × 150.3. Heading 1 is 18/300 (row 33), Heading 2 14/700, Heading 3 12/700, Paragraph 14/400 (rows 28), all #424242. They send `<h1>`–`<h3>`.
- **Insert link.** A 303.3 × 262.7 popover over the button: "Insert link", "Text to display" and "Address" inputs (270 × 32, #F5F5F5, radius 4, placeholders "Text to display" / "Link to an existing file or web page"), then Cancel and Insert (96 × 31.3) at 208.7. Insert is disabled until there is an address.
  - Links go out as `<a href rel="noreferrer noopener" target="_blank" title>`.
- **Code block.** An embedded editor with a "Plain Text ⌄" language menu (Teams' 44 languages), line numbers and a ··· menu. It sends the CodeBlockEditor paragraph plus `<pre class="language-…" itemid>`.
  - Header (measured 2026-11-10): the icon, language and chevron in #424242, and More options (32 × 31.3, 3.7 px from the right).
  - The menu is 195 px wide:
    - "Make this collaborative" (converts the block to a Loop component), then a divider;
    - a "Display option" header (#616161);
    - the "Auto-detect language" check item, on for new blocks.
  - With auto-detect on, the block takes the language its words point to as you type (highlight.js `highlightAuto`): a few lines of Rust become Rust, while "let x = 1; // hi" stays Plain Text. Picking a language turns auto-detect off.
  - Syntax colours exist only in the compose box; sent messages show plain code. highlight.js classes fold into five colours:

    | Colour | Classes |
    |---|---|
    | #237B4B | strings and numbers |
    | #4F52B2 | keywords, types, meta, tag names |
    | #C4314B | function and class titles, built-ins, attributes, and calls in Rust/JS/TS/C++ |
    | #707070 | comments |
    | #242424 | everything else |

  - The received card has the header (language and Copy), line numbers, and a horizontal scrollbar for long lines.
- **Headings and inline code as received** ("OST TEST 70"):
  - h1 is 18/300 on a 25.7 line, h2 14/700 on 20, h3 12/700 on 17.1, each with margin 3/0;
  - `code` is Cascadia Mono 14, white, 0.67 #D1D1D1, radius 4, padding 4, margin 0/2.
    - The font is Teams' `--fontFamilyMonospace` ('Cascadia Mono', Consolas, ui-monospace, Menlo, Monaco, monospace). winpc has no Cascadia Mono, so Teams there draws Consolas.
    - The box (measured on winpc 2026-11-15, DPR 1.5) is 4.67 out from the glyphs' content area (16 tall: the font's ascent and descent in whole device pixels), so 25.33 tall and 1.33 above the 20 px line. Its glyphs start 6.67 after the text before it (2 at a paragraph's start). Dark: #292929 with #666666 (NeutralBackground1 / NeutralStroke1); High contrast: black with white.
    - Code that wraps gets a box per line, open where the line breaks (box-decoration-break: slice): no border, padding or margin there, and the break's spaces left out.
- **OST.** `RichText` (src/richtext.cpp) edits the compose box's QTextDocument and exports clean HTML, which `teams_html_with_media` turns into Teams' HTML.
  - Quotes and code blocks are marked paragraphs. QML draws the quote box and code card behind them, because QQuickTextEdit crashes on frames added while it shows the document.
  - "OST TEST 69", sent from OST with every format, matched Teams' wire format, and Teams web drew it exactly as its own messages.
  - Received inline code: `CodeBoxes` (qml/CodeBoxes.qml) draws Teams' box behind a message's TextEdit. RichText's `codeBoxes` gives each run the room the box's sides take as letter spacing (after the character before it, or as the first line's indent, and after its last character), then reads the run's place on each laid-out line. Borders are whole device pixels, at least one, as Chromium draws them. A run that starts a wrapped line (or follows a `<br>`) has no room before it there: the room after the character before it hangs at the end of the line above.
- **Tables** (measured on winpc 2026-11-12, "OST TEST 111"; OST sent "OST TEST 112"):
  - **Insert table** (More options) opens a grid under its row, 15.33 in: 201.33 wide, white, radius 4, shadow 16, padding 16. "Insert {columns}x{rows} table" (14 px #242424) at 31.67, 16.67, then 7 x 5 cells of 24 px from 16.67, 36.67 (it doesn't grow). Cells up to the pointer are #5B5FC7 with a white 0.67 line, the rest white with #424242. Teams also has an "Allow edits" checkbox under the grid (a Loop table; not in OST until Loop components, AC4).
  - The table takes the box's full width with columns sized by their text: collapsed 0.67 #616161 borders, cells padded 0 5, rows 20.67. The cursor goes into the first cell, and the hint under the box reads "Enter starts a new line." Enter makes a new line in the cell; Tab goes to the next cell (from the last it adds a row), Shift+Tab back.
  - **Insert column or row ▸**: Insert column to the right, Insert column to the left, Insert row above, Insert row below. **Delete column, row, or table ▸**: Delete column, Delete row, Delete table. Both are Fluent menus (32 px rows 2 apart, padding 4, no icons; 174 and 106 wide), centred on their row, 9 above it.
  - Sent as `<p>&nbsp;</p><table><tbody><tr><td><p>…</p></td>…</tr></tbody></table><p>&nbsp;</p>` with no attributes (the service adds CRLF between the tags).
  - Received: auto width, collapsed 0.67 #D1D1D1 borders, cells padded 0 5, 14/20, centred vertically. OST draws borders at least one device pixel wide, as a browser does.
- **Make this collaborative** (Teams web 2026-12-09, TASK-0617): the code card's ··· menu starts with it, then a divider. It replaces the block with a Loop component (header "Loop code block", the code in Loop's code block with its language) made like a Loop paragraph in the chat's files; the component's trash asks "Discard draft message / The Loop component will be deleted." as a paragraph's does. Teams makes the component with Loop's `collaborativeCode` blueprint (its compose-action-to-blueprint map) and appends the code through the component's `ComponentEditable` (`createComponentRange`, then `appendContent` of `<pre><code class="language-…">` with &, <, > and line breaks escaped); the compose code block goes only once that worked (`removeCodeBlockFromComposeCallback`). OST does the same (`loop_host.js`, `cfg.create.code`).
- **Not done yet.** The table grid's "Allow edits" (a Loop table).

- **Schedule message** (measured on winpc 2026-11-10, "OST TEST 90"–"92"):
  - Where it's offered: "+" ▸ Schedule message (SendClock icon), first in the list, in chats and channels. It isn't offered in your own chat.
  - The popover:
    - 245.3 px wide, radius 4, shadow16, padding 16 / 12; it opens above the "+", its end 8 px past it.
    - "Send this message on" (14 px, #616161).
    - The date: filled #F5F5F5, "Tuesday, November 10", a calendar icon.
    - The time: filled, 48 half-hour slots; earlier slots are greyed for today.
    - Both fields are 220 px wide and 8 px apart; then Continue (brand, 31.3 px).
    - The default is the next 8:00 AM (seen as today 8:00 AM at 6:40 AM; the rule wasn't found in Teams' code).
  - The compose then shows "Select **Send** to deliver on {Tuesday, Nov 10} at {8:00 AM} ⌄".
    - It is 12 px brand in a 25 px row, 12 px in. Channel posts say **Post** instead of Send, and editing says **Done**.
    - The chevron reopens the popover with "Cancel scheduled time" under Continue.
  - Sending: `POST {chatsvc}/v1/users/ME/drafts` with:
    - `draftType: "ScheduledDraft"`, `draftDetails.sendAt` (epoch ms, as a string), and `innerThreadId` (the chat);
    - `message`: the usual message body plus `properties.draftId` (its clientmessageid), `draftDetails.sendAt` (ISO), `threadtype: "streamofdrafts"` and `innerThreadId`.
  - Listing: `GET {chatsvc}/v1/users/ME/drafts` returns `{"drafts": [...]}`, with each draft's type, chat and send time at its top level. The `48:drafts` stream can't be read as a conversation.
  - A scheduled message shows after the chat's messages:
    - a #FAFAFA bubble with a 0.67 px #D1D1D1 border, radius 6, and no time line;
    - "Sending on {day} at {time}" (12 px, #616161, 17.1 px line), with the text 21.1 px lower than usual;
    - a brand Clock 12 icon ("Scheduled");
    - hover: Edit and More, with no reactions; More holds Delete (Del) and Translation.
  - Delete cancels it: `DELETE {chatsvc}/v1/users/ME/drafts/{id}`.
  - A channel reply's scheduled row (Teams 26304 on winpc, 2026-12-02, TASK-0448): the row is #FAFAFA, padded 8 18 inside a 0.67 px #D1D1D1 line above and below. In a 588 wide post window it is 71.6 tall: the picture at (18, 8.7), the name at (50, 8.7), "Sending on …" under it at 25.8, the text at 42.9. From 720 wide "Sending on …" follows the name on its line (57.3 tall).
  - A deleted scheduled reply leaves "This message has been deleted." in its thread, where the draft was made (its draft id is that time), with no Undo: in the posts list, the post view and post windows (TASK-0442). The thread on the service never has it (Teams keeps its own copy, a ReplyChainMessage with `draftId` and `deleteTime`; read as ost-test1 and OST Test 3, the reply chain and the channel have no such message). OST keeps it for the session.
  - Errors: "Failed to schedule.", "Failed to schedule. Message too large.", "This message was scheduled for a time in the past."
  - Right-clicking Send opens the same popover ("Schedule send"), its end on Send's end and its bottom on Send's top (Teams web 2026-12-09, TASK-0618). Send's tooltip reads "Send (Ctrl+Enter)".
  - The date picker offers today and the next 119 days (from Wednesday, December 9, April 7 is the last; earlier days are greyed).
  - Edit ("OST TEST 93"/"94"): inline, with "Select **Done** to deliver on …" above the box (its chevron changes the time).
    - Saving sends `PUT {chatsvc}/v1/users/ME/drafts/{id}` with the same envelope. The message carries the draft's id as `id` and `properties.draftId`, plus `properties.edittime` (ms) and an ISO `version`.
    - The clock hides while editing. Teams' edit toolbar here also has Attach and "+" (OST shows Format and Emoji).
  - Not built yet: the scheduled message's Translation item, and Record video clip.

## 17. "+" Actions and apps, Attach, fun picker
- **"+" flyout** (930874; native apps first in list view, `simplifiedComposeViewType` live "list"):

| item | shown when |
|---|---|
| Collaborate with Loop | removed when strategic apps are on (live) |
| Attach file | removed when Attach is in the toolbar (live) |
| Schedule message | `scheduleMessageEntrypoint` = "appAndContext" (live) |
| Set delivery options | always |
| Record audio clip | video disabled and audio enabled |
| Record video clip | `enableVideoMessaging` |
| Schedule meeting | not a channel post compose |
| Meet Now | channel reply and `allowMeetNowPolicy` |
| Edit in Markdown / Edit in rich text | `enableMarkdownUiInCompose` (live false) |
| Change permissions | new channel post |
| Post in other channels | `enableCrossPost` (live true), new channel post, not scheduled |

- **Change permissions and Post in other channels** (winpc 2026-11-24, TASK-0265; new posts and post edits): Fluent radio menus (padding 4, radius 4, shadow 16) 20 left of "+", their bottom on its top: "Who can reply" (12/20 600 #616161, 32 tall) over Everyone / You and moderators (rows 161.2 × 32, the 16 px check 6 in, the label at 26), and "Post in" over This channel / Multiple channels (144.8 wide). You and moderators sends `properties.replyPermission` "AuthorAndOwners" (Everyone: none on a new post).
  - Multiple channels adds the cross-post row under the author row: a 24 px "+" (white, 0.67 #D1D1D1, radius 4) 16.7 in and 10.3 under the row, then the channels as 95 × 24 chips (#F5F5F5, radius 4, 100 apart from 49.7): the team's picture (24), the channel's name (14 px at 29, cut), and on the other channels a 20 px remove button at the end. The subject moves 43.4 down.
  - "+" opens **Choose channels**: 600 wide (padding 28 0 32, radius 8); "Choose channels" (20/28 600), "Pick the channels where you want this message posted. Replies to the original post won't be included." (14/20), a Search box (506.7 × 31.3, the glyph at its end), your teams (40 tall: the picture 28, the name at 43 with a chevron; the first open) and their standard channels (32 tall: the name at 43, a 16 px checkbox 12 after it, radius 2, brand when ticked); the post's own reads "{name} (Source)" in #BDBDBD, ticked and fixed. "N channel(s) selected", Cancel and Update (96 × 32; Update grey until the choice changes).
  - A new post for several channels goes as `POST {csa}/v1/teams/users/me/crossposts` {message (the post, without crossPostChannels), parentChannelId, channelIds (the others), amsStorageLocations {}}; the reply names `crossPostId` and the post (`parentMessageId`).

  Then installed apps, then suggestions (sort "Recent"/"A-Z"). Layout
  breakpoints: Small <480px, Medium <720px wide.
- **Attach menu** (916609):
  - "Search cloud files" box, then a "Recent cloud files" list.
  - Items: "Attach cloud files", "Browse Teams and Channels" (channels), "Upload from this device", "Upload from your mobile device" (conditional).
  - Disabled offline. OST: Attach (and Alt+Shift+O) is off while the machine is offline (`backend.networkOffline`, NetworkManager's state, TASK-0633; Teams goes by the browser's onLine).
- **Attach menu, measured** (winpc 2026-11-12, OST group test):
  - A popover centred on the Attach button, its bottom at the button's top: 306.3 x 438.3, white, radius 4, shadow 16.
  - The search box (padding 7 10 5): 285 x 32, #F5F5F5, radius 4, a 14 px #616161 search glyph at 13.7, "Search cloud files" (14 px) at 42.7.
  - With no recent files: Teams' `document-clock-l-standard.svg` illustration (120 px at 92.6, 117.2) over "Your recent files suggestions will show up here soon." (14 px #424242, 200 wide, centred).
  - A full-width 0.67 line at 358.3, then the items (283 x 28, 32 apart, from 11 in; a 14 px glyph at 19, the label 14/600 #424242 at 46): "Attach cloud files" (cloud), "Upload from this device" (arrow up). A chat has no "Browse Teams and Channels".
  - **Attach cloud files** opens OneDrive's file picker in a dialog: `{OneDrive}/_layouts/15/FilePicker.aspx?app=Teams.Chat&scenario=FilesPersonalPicker&filePicker={"sdk":"8.0","title":"OneDrive","entry":{"oneDrive":{"recent":true}},"typesAndSources":{"mode":"files","pivots":{"teamsCloudStorage":false,"sharedLibraries":true}},"tray":{"commands":[{"key":"Attach","label":"Attach","action":"pick","primary":true},{"key":"Cancel","label":"Cancel","action":"close"}]},"selection":{"mode":"multiple"},"leftNav":{"enabled":true},"search":{"enabled":false},…}`.
    - Places: "OneDrive" title (the Navigation Pane button), Home, My files, Shared, Favorites, Browse by (People, Meetings, Media), Quick access, More places…. Home lists recent files: Name (with its place under it), Opened, Owner, Activity.
    - Rows have selection circles; "{n} selected ✕" at the bottom left; Attach (primary) and Cancel at the bottom right. My files has New folder and the view switch.
  - **Captured 2026-11-13** ("OST TEST 117/120" in OST group test, "OST TEST 118" in the OST layout test channel):
    - **The popover's files.** Opening it asks substrate `POST /search/api/v1/recommendations?setflight=recDisableExchangeAttachments,…` (Scenario `teamsDesktop.AttachFile`, the conversation's last 3 messages as `Microsoft.OutlookServices.Message` context: Id, Body, Sender/ToRecipients ExternalId, times).
      - Typing searches with `POST /search/api/v1/suggestions?scenario=slimpicker.compose&setflight=TurnOffMPLSuppressionTeams&domain=File` (`EntityType` File, Size 25).
      - Both were empty for ost-test1, so the result rows are unmeasured.
      - Nothing found shows `search-exclamation-l-standard` (120 at 92.3, 116.2) over "We couldn't find any results" (16/22 600 at 244.2) and "Check for spelling or try another search keyword" (12/16 #424242 at 274.2). Under them are two centred buttons, "Upload from this device" and "Attach cloud files" (12 px, 23.3 tall, padding 1 8, 0.67 #D1D1D1, radius 4, 12 apart from 306.2). The item list is hidden.
      - The box is 285 x 32 at 10, 7, with a 2 px brand underline while focused. Clear search is 24 x 23.3 at 260.3, 11.3.
    - **A channel** adds "Browse Teams and Channels" (people-team) between the two items, so the line and rows move up 32. It opens the same picker with `entry.sharePoint.byPath` at the channel's folder, whose trail reads `{team} › Documents › {channel}`. An empty folder shows "This folder is empty" (20/600 at 207.7) over `empty_files_v3` (256).
    - **The picker** is a 972.8 x 557.6 dialog (76% x 82% of the window), radius 8, over rgba(37,36,36,.75). It is #F5F5F5, with white content from x 82.
      - The rail is 68 wide; Navigation Pane widens it to 210 over the content ("OneDrive" 20/600, labels 14 at 52, "Browse by" / "Quick access" 14/600 headers, More places… 12/600 #115EA3). The open item is #115EA3 on #EBEBEB (36 x 36), with a 4 x 16 bar at x 4.
      - Home (`sp.RecentFileCollection.DeltaSync?top=500`, the files you opened) is a card (radius 12, 0.67 #F0F0F0) at 98, 78. Its columns Name / Opened / Owner / Activity (12/600 #424242) sit at 143.7 / 468.2 / 622.7 / 797.2. Its rows are 56: icon 32, name 14 over the site's title 12 #616161, the time as OneDrive's activity time, then "You edited this · Nov 6".
      - My files and folders have a #F5F5F5 header 43.7 (Name / Modified / Modified By / Activity 14/600 #616161) and 59 px rows: the name 14 #616161 over "{n} items" or the size (12 #8A8A8A), the cells #8A8A8A. A selected row is #CFE4FA.
      - Shared, Favorites and Meetings (`sp.OneDriveItemCollection.GetSmartCacheData` {"names":["calendarevents","sharedmeetingfiles"]}) were empty: 20/600 text at 119.7 over a 256 picture (`empty_shared_v3`, `empty_favorites_v3`, `empty_meeting_v3`).
      - People (`sp.PeopleCollection.GetCollaboratorsAsStream`) lists each collaborator with chips of their files (198 x 41.3, radius 6; 16 px icon, the name 12, a #F5F5F5 "18m ago" pill).
      - Media shows 265.8 x 149.5 pictures under date headings ("Nov 8 - Nov 9, 2026", 18/600).
      - The footer is 80: "{n} selected ✕" (radius 18, 0.67 #605E5C) at 24, 24; Attach (80 x 32, brand, radius 2; #F5F5F5 / #BDBDBD while nothing is picked) and Cancel.
    - **The compose box.** The picked file reads `{host}/_api/v2.0/shares/u!{url}?expand=site,driveItem(select=…,sharepointIds,publication,viewpoint/sharing,mainlink)` and `{site}/_api/v2.0/sites/root/items/{uniqueId}/driveItem/commands`, whose `invite.defaultLinkDescription` the card shows.
      - The card goes under the text (file-well, 13 in): 320 x 237.3, radius 6, 0.67 #E0E0E0 and a soft shadow.
      - Its #FAFAFA header is 56.7 tall: a 32 px icon at 16, 12; the name 14/600 at 60, 10.3 over the description (12 #424242, a button that opens Link settings with "People currently in this chat"); Remove attachment 32 x 30 at 274.7, 13.
      - Below the header is the `thumbnails/0/c960x540` picture (179.3 tall, #F5F5F5).
    - **Send, in a chat.** Teams finds the members (users/fetch), then `POST …/driveItem/invite` {"recipients":[{"email"}],"roles":["write"]} with `prefer: ReturnSpecificErrorCode,getDefaultLink`, `scenario: TeamsFiles` and `application: Teams_Maglev`. Without that prefer, SharePoint answers 400 "RequireSignIn and SendInvitation cannot both be false".
      - The reply's `value[0]` is the default link: `id`, and `link.webUrl`. On this tenant it is the Anyone edit link, created by the first such invite.
      - The `properties.files` entry has itemid = the list item's GUID, `fileInfo` (itemId = Graph's id, fileUrl, siteUrl, shareUrl and shareId from the invite), `fileChicletState` {serviceName "p2p", state "reference"}, state "reference", `chicletBreadcrumbs` from the site path ("personal" / "ost-test1_scnetsolutions_com"), permissionScope "Anyone", `sharepointIds` {driveId, listId, listItemUniqueId, siteId, siteUrl, webId}, and null publication/site values.
      - A "You've shared {name}" toast follows.
    - **Send, in a channel.** There is no invite. shareUrl and shareId are "", and serviceName is "teams".
- **Attach, measured 2026-11-16** (OST group test, OST Test Team > OST layout test; TASK-0130):
  - **Suggestions.** ost-test1 now has one (ost-open-test.docx, opened Nov 12): substrate `recommendations` answers `EntitySets[].ResultSets[].Results[].Source` with FileName, FileExtension, `Url` (the file; `WebUrl` is its Doc.aspx page), SiteTitle and `UserRelationship.LastAccessDateTime` (ProviderNames "MostRecentFiles").
    - The popover shows "Recent cloud files" (14/20 600 at 8.2, 44.7), then a `role=menu` list at 69.7 (padding 5 4 8) of 52 px rows from 12.2, 74.7, 282.2 wide (radius 4; #F5F5F5 on hover, the name turning #5B5FC7).
    - A row: the 20 px file-type icon at 4.5, 15; the name (14/17 #242424) at 34.5, 7.6; under it "Opened {lastAccessedTime} ago" (12/18 #616161, `files_lastAccessedTimeLabel`) at 34.5, 23.6.
    - The time is Teams' date wrapper `getDuration`: date-fns' `formatDistanceStrict` in the app's locale ("4 days", "1 hour", "30 seconds").
    - Picking a row reads the file as Attach cloud files does (`shares`, `driveItem/commands`) and puts the card in the box.
  - **A post's thread view** (Threads > a post, Reply in thread) has the same Attach popover, with Browse Teams and Channels (a channel), its bottom on the Attach button's top.
  - **The card's Link settings.** The link description is a button (`file-permission-trigger`, 12 px #424242; #4F52B2 and underlined on hover). It opens OneDrive's `sharedialog.aspx` in mode 4 (link settings only) with the chat's members as `defaultRecipients` and `customLabeledAudienceConfig {audienceType: "chat"}`, which adds "People currently in this chat" third (see `share-this-file.md`).
    - Apply makes the link at once: `ShareLink` with `{"linkKind":6,"role":2,"restrictShareMembership":true,"scope":2,…}` and `peoplePickerInput` naming every member, you too (`i:0#.f|membership|{upn}` entries). Teams then checks access (`shares/u!{link}/permission/checkAccess` with the members' object ids).
    - The card reads "People currently in this chat with the link can edit".
    - Send ("OST TEST 172") sends no invite: the record's `shareUrl` / `shareId` are that link's, `permissionScope` "specificPeople".
  - **The picker's command bar** (a folder: My files, a library, a channel's folder): 285.6 x 44 at the top right (y 20), a Fabric command bar.
    - New folder (108.2; MDL2 NewFolder 16 px #5B5FC7 at 8, the label 14 #424242 at 32) opens "Create a folder": the title 20/28 600, Name (14/600) over a 390.7 x 32 box ("Enter your folder name"), Folder color (14/600) over 16 swatches (24 px, 51 apart, two rows: Yellow, Dark red, Dark orange, Dark green, Dark teal, Dark blue, Dark purple, Dark pink; Grey and the light ones), the chosen one ringed white and #0078D4. Create (off until there is a name) and Cancel.
      - Create sends `POST {site}/_api/foldercoloring/createfolder(DecodedUrl=@a1,overwrite=@a2)?@a1='{folder path}'&@a2=false&$Expand=ListItemAllFields/PermMask` with `{"coloringInformation":{"__metadata":{"type":"SP.FolderColoringInformation"},"ColorHex":"5"}}` (the colour's code; "OST TEST 174 folder color", Dark blue). The picker then opens the new folder and shows a dark toast, "Created folder {name} in My files" (OST shows the folder; the toast is not built).
    - Upload (100.8, an 8 px #8A8A8A chevron) opens Files (`document_arrow_up_20`) and Folder (`folder_arrow_up_20`), 180 wide, 36 px rows.
    - A 0.67 x 20 #D2D0CE line, then the view switch (48): List, Compact List, Tiles (`menuitemradio`, a check at 8).
      - Compact List: 32 px rows, 20 px icons, Name 300, Modified 150, Modified By 150, File Size 150, Sharing 170 ("Private" / "Shared"), Activity.
      - Tiles: 159.5 x 135 cells 12 apart; a folder is OneDrive's 72 x 52 drawing with its item count (12 px #8F3900) and the shared mark, the name (12 #616161) at 90 and the date (12 #8A8A8A) at 107.
  - **Shared folders** (Meetings, Recordings) carry MDL2's People glyph in #8F3900 over the folder: 12 px at 15, 12 on a 32 px folder, Contact 7 px at 10, 6.7 on a 20 px one, 16 px on a tile.
  - **People** is OneDrive's shared-with-me data for the People view, sorted by `sp.PeopleCollection.GetCollaboratorsAsStream?top=100` (substrate's people suggestions: OST Test 2, Randy, the guests), loaded in the picker's web worker and kept a day. It also lists files you shared (OST Test 2 with ost-share-test, "Replied Thu").
    - A row is 65 tall from 110: a 40 px picture at 20, the name (14) at 76, chips from 268 (41.3 tall, radius 6, the 2 px shadow, padding 0 8): a 16 px icon, the name 12, a #F5F5F5 pill (radius 20) with the activity glyph and when (10 px).
  - **Media**'s bar: Select layout (View as River / Waterfall / Square; Inline dates; Show file names), Toggle Compact View and Zoom controls (32 x 31.3 each, a line before Zoom). A #F5F5F5 64 px heading per date range ("Nov 8 - Nov 9, 2026", 18/600) and a 44 px timeline at the right (years, 4 px dots).
    - Measured 2026-11-20 (OneDrive Photos' AllPhotosView in the picker, ODSP 2026-11-06.005): the query is `{my site}/_api/v2.1/drives/me/items/root/items?$filter=photo ne null and photo/takenDateTime ge 1900-01-01…&orderby=photo/takenDateTime desc` (100). Select layout: "View as" River (default) / Waterfall / Square, then Inline dates (off) and Show file names (on). Compact View is on to start (tiles 2 apart; off: 20). Zoom: a popover with Zoom out, a 100 px slider 6..20 (x 25 = 150..500 px, 200 to start) and Zoom in. River rows are at most the zoom tall; Waterfall columns at most the zoom wide; Square cells at most the zoom. File names add a 44 px block. The heading names the pictures in view, oldest to newest ("Nov 17 - Nov 20, 2026": short - long; one day: long; years apart: long - long); with Inline dates it goes and each day gets its own date ("Nov 20") over its first picture in a 40 px band. A video shows its length ("1:54") beside the play mark on hover or when picked.
    - **OST** (TASK-0130): CloudPicker's Media does the same (api::drive::photos; the layouts computed in QML). The timeline draws its dots and year without scrubbing.
- **Write with Copilot** (compose Copilot, measured 2026-11-16 with ost-test1's Microsoft 365 Copilot licence; TASK-0164):
  - **Where.** `open-compose-copilot` (`penSparkle`), the toolbar's 4th: Format, Emoji, Attach files, Write with Copilot, Loop components, Actions and apps, Send. Also in a new channel post's tools and a thread's reply box. Tooltip "Write with Copilot (Alt+A)", `aria-keyshortcuts` Alt+A.
  - **Who.** Teams' rule (`useAIFeatureLicense`, ComposeChat and ComposeChannels*): Compose `enableComposeCopilot` and Augloop `enableAugLoopService` on, and (`enableCiFxTestsForCopilot` or `enableLicenseCheckForCopilot` with the user's `userLicenseDetails.isCopilot`). `isCopilot` comes from the authz `licenseDetails` (ost-test1: true; OST Test 2: false). Proofread needs Compose `enableComposeRewriteProofread` (on).
  - **The popover** (a Fluent PopoverSurface, 602 wide, #FAFAFA, radius 4, padding 16, `drop-shadow(0 0 2 .12) drop-shadow(0 8 16 .14)`). In a chat its right edge is the box's and its bottom 6 above it; in a new post it sits 8.7 into the card with its bottom on the toolbar's top.
    - The command row at 16.7, 16.7: Rewrite (99), Proofread (114.1), Adjust (108.1, a 12 px chevron at 83.4), 31.3 tall, 10 apart: white, 0.67 #D1D1D1, radius 4, padding 5 12, a 20 px icon, 14/20 600 #242424. Hover #F5F5F5 / #C7C7C7, the icon filled; disabled #F0F0F0 / #E0E0E0 / #BDBDBD. Close (32 x 31.3, 20 px dismiss #424242) at the right.
    - A white card at 16.7, 58 (radius 4, shadow 0 0 2 .12, 0 2 4 .14): with an empty box "Copilot can rewrite and adjust your messages to make them even better. Type a message to get started." (the buttons off; 138.7 tall), with text "Choose an option above for Copilot to improve your message." (118.7). Opening selects the whole draft when nothing is selected.
    - Asking: the card goes; "Generating a response" (12/16 #616161) and Teams' typing balls, centred at 64.4; 108 tall. The buttons stay off while the answer streams.
    - The answer card (padding 12 16): what was asked (12/16, weight 300: "Rewrite", "Proofread this message", "Make it concise", "Make it longer", "Make it sound casual", … or the Custom words), the answer (14/20) 12 under it, then 16 under that Replace (96 x 31.3, #5B5FC7, white 14/600). With more than one answer: Previous (32), "n of m" (12/16), Next at 111 from the card's padding. At the right "AI-generated content may be incorrect" (10/14 #707070), then 20 px thumbs (16 px glyphs, `copilot-feedback-like-button` / `-dislike-button`). 196 tall for a one-line answer.
    - Adjust's menu (a Fluent menu, 180 wide, padding 4, its bottom on the button's top, left-aligned): Custom (pen glyph, 38 tall), a line (8.67), "Make it" (12/32 700 #616161), Concise, Longer, a line, "Make it sound", Casual, Professional, Confident, Enthusiastic (14/32 #424242, rows 38 tall, 2 apart).
    - Custom turns the three buttons into 32 px icons (at 16.7, 58.7, 100.7) and puts a "Make it..." box (400.7 x 32, `compose-copilot-custom-input`, placeholder #707070, 2 px brand line when focused) at 142.7 with Custom rewrite (a 16 px arrow) at its end. Enter asks; the box empties.
    - Replace puts the answer in the box (as HTML: `isCopilotDraftWithHtml`), focuses it and closes. Closing (Close or the button again) forgets the answers; reopening starts over.
    - The thumbs open Microsoft's own feedback form (OCV, `admin.microsoft.com/centrohost?appname=ocvfeedback`: "Submit feedback to Microsoft", What did you like?, Share relevant prompts…). OST marks the thumb only.
  - **The requests** go over AugLoop (`wss://augloop.office.com/`, the Editor's token audience), a session of its own opened on the first ask: SessionInit (appName Teams, appPlatform "Web", Teams' AugLoop flights from ECS `augloop.runtimeFlights` and `experimentationRuntimeFlights`, `returnWorkflowInputTypes` true), the "doc" document (Seed), the activation of `AugLoop_TeamsCopilot_TeamsCopilotComposeRewriteStreamingAnnotation`, the token.
    - Each ask is one SyncMessage adding `{userText, tone, length, requestContext: {threadId, contextType: "Chat" | "Channel", tenantId}, streamResponse: true}` (`AugLoop_TeamsCopilot_TeamsCopilotComposeRewriteSignal`) under `["session","doc","teams_compose_copilot_streaming_<uuid>","<uuid>"]`.
    - `userText` is the draft's HTML (`<p>…</p>`) as it was at the first ask; every later ask rewrites the same draft.
    - tone / length: Rewrite default / medium, Proofread "proofread_scenario" / medium, Concise default / short, Longer default / long, Casual / Professional / Confident / Enthusiastic their names in lower case / medium, Custom the typed words / medium.
    - The answer streams as AnnotationResultsMessages under the signal: `answerPart` pieces of HTML ("<p", ">", "Hey", " team", …), then `{status: 0, answer: "<p>…</p>", isCompleted: true}`. Server messages with "s…" ids are acked.
- **Loop components** (measured on winpc 2026-11-20, OST group test, "OST TEST 85 loop component from Teams"; TASK-0085):
  - The toolbar's 5th button (`popup-semo`, "Loop components") puts Loop's paragraph in the box at once (no menu: Loop's own insert row offers Table, Bulleted list, Checklist, Task list and more). It is shown where messaging's fluid settings allow compose (`composeEnabledComponents` has paragraph; `composeInChannelEnabled` in channels).
  - Also in the in-meeting chat pane's compose and a chat's pop-out window (Teams 26304: Format, Emoji, Attach, Write with Copilot, Loop components, Actions and apps, Send; TASK-0400, winpc 2026-11-29). OST: `Conversation.paneLoop` on the call window's chat pane; a chat window sends its component through `sendChatWindowMessage` (next_loop), also with no text.
  - The card goes under the text: 16.7 in, 20.5 under its line, as wide as the box less 33.3, white, radius 12, 372 tall (a 48 px header; Loop's frame, title "Loop component", 2.67 in and 50.7 down, 320 tall: messaging.fluid `viewProperties {layoutMode growHeight, maxHeight 20rem, viewType Large}`). The box ends 10 under it. A brand glow edge shows while you are in it.
  - The header: "Loop paragraph" (the 20 px Loop icon, 12/16 600 #424242, a 28 px button at 22, 12), a line, the link's description (12 #424242), and Discard (trash, 32 x 31.3, 18 from the right).
  - Teams makes the component at once: `POST {OneDrive}/_api/v2.1/drives/{d}/items/root:%2FMicrosoft%20Teams%20Chat%20Files/Loop%20paragraph.loop:/opStream/snapshots/snapshot` (no share link), then `createLink {"type":"edit","scope":"organization"}`; the description is the link's `localizedDescription` ("People in your organization with the link can edit").
  - Discard asks "Discard draft message" / "The Loop component will be deleted." (600 wide; Close, Discard) and deletes the file (`DELETE graph /drives/{d}/items/{i}`).
  - Send: `content` = `<p>{text}</p> \n        <span itemtype="http://schema.skype.com/FluidEmbedCard" itemid="{uuid}"></span>`; `properties.cards` = `[{"appId":"FluidEmbedCard","cardClientId":"{uuid}","contentType":"application/vnd.microsoft.card.fluidEmbedCard","content":{"componentUrl":"{createLink webUrl}?nav={the component's nav}","sourceType":"Compose"}}]`. Then the file is named after the title: `PATCH graph /drives/{d}/items/{i}?@microsoft.graph.conflictBehavior=rename {"name":"{title}.loop"}`.
  - Pre-send: "Syncing... Please wait." until it exists (fluidComponentSyncingEvaluator), "Checking permissions... Please wait." while its link is made (FluidPermissionsEvaluator).
  - In the message: a 616.7 card in a 648 bubble (15.7 in), the same frame, the header naming the file with Shared locations, Copy component and See who has access (32 x 31.3, the last 18 from the right).
  - The file's name at send (fluid compose 997266 `lt`): the component's title (ComponentWithTitle.getTitleText(), else the canvas component's), its first 60 characters; without a title, "{chat title} {kind}" ("OST group test Loop paragraph"); then ".loop" and ODSP's rules (no `~"#%&*:<>?/\{|}`, "_vti_" as "vti", trimmed, no reserved names), renamed with conflictBehavior rename ("… 1.loop"). Checked 2026-11-20: Teams' "OST TEST 85 loop without title" and OST's both became "OST group test Loop paragraph[ 1].loop".
  - Link settings (the header's link description): Teams opens SharePoint's share dialog (sharedialog.aspx, Link settings) on the component's file ("Loop paragraph 1.loop") with three choices only: People in {tenant}, People currently in this chat, Only people with existing access; Apply makes the link (ShareLink), the component's link becomes it (nav kept) and the old one is deleted (deleteShareLink); the header then reads "People currently in this chat with the link can edit" / "People in Secure Coast Network Solutions with the link can edit".
  - Drafts: a box holding a Loop component isn't kept: leaving the chat drops the whole draft (its text too); the file stays in your chat files.
  - OST: `LoopCard.qml` (compose and message) on `LoopPage` (kinds compose / message), `api::loop_page::{compose_target, compose_link, compose_file_ref, compose_relink, compose_discard, compose_rename, compose_file_name}`, `api::outbox::LoopEmbed`, `--loop-compose-test` (`--loop-compose-title`, `--loop-compose-link`, `--loop-compose-switch`).
- **Installed apps in "+"** (measured 2026-11-20): after Teams' own items, a line, then your installed apps with compose commands as 36 px rows (the 20 px icon 8 in), your apps and the conversation's (Teams' `Be`: a personal or in-context installed entitlement with compose commands), sorted ["MRU", "Alphabetical"] (shared worker `sortExtensibilityAppPickerCategory`): MRU is the middle tier's apps usage (`GET/POST beta/users/apps/usage`, `appsMru[{appId, lastUsedTimeStamp}]`), shared with Teams, so unused apps go by name; then "Add a new app" store suggestions (90 px rows: 36 px icon, name 14/600, description 12 #616161, an Add button, the rating, Privacy | Terms of use | Permissions 10 px). The menu is 340 x 480 and scrolls; "Get more apps" (144.8 x 32) sits in a 48 px footer.
  - Every call is `POST {chatsvc}/v1/agents/28:{bot}/invoke` `{name, appId, value, imdisplayname, userAadToken, conversation: {id}}`.
  - An action command with `fetchTask` (Polls: `composeExtension/fetchTask {commandId: "collectFormData", commandContext: "compose", context: {theme: "default"}}` → `{task: {type: "continue", value: {url: forms.office.com/…TeamsBotMessageExtensionConfigPage.aspx…, width 600, height 600, title}}}`; Polly the same with its authoring page) opens Teams' task module ("Polls / Powered by Microsoft Forms" header). Praise and Clipchamp open their command's own page.
  - A search command (Power BI) replaces the menu with a 340 x 434 panel: the 32 px icon (round, #FAFAFA) at 16, 17 and the name 14/700 at 60, 23; "Search here" (308 x 32 at 16, 60, #F5F5F5, radius 4 4 2 2); results under it. It asks `composeExtension/query {commandId, parameters: [{name: "initialRun", value: "true"}], queryOptions: {count: 25, skip: 0}}`; an error reads "Unable to reach app. Please try again." (Power BI answered 1008 Unauthorized for ost-test1).
  - Workflows and Updates ask `composeExtension/fetchCommands {commandContext: "Compose"}` (Workflows lists "Create workflows", a Search box and its commands).
  - OST: `api::compose_apps`, `ComposeAppPanel.qml`, the "+" list in ComposeBox, task modules in TaskModuleDialog, a picked result as Teams' InputExtension card.
- **Fun picker** (505584):
  - Popover above the button, aligned to its end.
  - Tabs All | Emoji | GIFs | Stickers, each only when its policy allows.
  - Search "Find something fun", label "GIFs powered by GIPHY".
  - GIF categories: Trending, Reactions, Greetings, Perfect, Welcome, Congratulations, Thank you, Excited.
- **Fun picker, measured live** (winpc, `unified-picker-content`, 2026-11-07; placement and themes from Teams 26304 on testpc2, 2026-12-12, TASK-0700):
  - **Placement**: the dialog (318 × 487: a 1 px border round the frame) has its right edge on the Emoji, GIFs and Stickers button's right edge and its bottom on the button's top, on whole pixels; that button shows its pressed state (the filled glyph in brand: #5B5FC7, Dark #7F85F5; High contrast a #1AEBFF fill) while the picker is open.
  - **Themes**: Dark: frame #242424, body #292929, search field #1F1F1F, unselected tabs #D6D6D6 and the open one white. High contrast: black throughout, a 1 px white border round the dialog.
  - **Frame**: 316 × 485, background #FAFAFA.
    - Tabs at y 2, 50 tall: All (x 19.1, 40.7 wide), Emoji (78, 59.3), GIFs (155.5, 50.9), Stickers (224.6, 72.4). Labels are 14 px at +10; the open one is 600 #242424, the rest 400 #424242.
    - A white body from y 53 (radius 6 6 0 0).
  - **Search**: 286 × 32 at (15, 68), #F5F5F5, radius 4. With a back button (32, at 15) it shrinks to 242 at x 59.
    - It has the focus when the picker opens, and while focused shows a 2 px underline along its rounded bottom (its `::after`): #5B5FC7 (Dark #7579EB; High contrast #1AEBFF, with a 1 px #1AEBFF border round the field). The placeholder is NeutralForeground4 (#707070; Dark #999999).
  - **All**:
    - headings "Emoji", "GIFs" and "Stickers" (14/500) at y 122.7 / 217.3 / 352.3, each with "See all ›" (`titlerow-end-button`, 83.2 × 31.3 at x 224.8, which opens that tab);
    - six recent emoticons (46 px cells from x 15, y 150.3);
    - three trending GIFs (89.3 × 86.3 at x 17.5 / 113.3 / 209.2, y 245; image 88 × 85, radius 6);
    - four recent stickers (69 px tiles, 3 apart, at y 380).
  - **Footer** (All and GIFs): at y 449, 36 tall. "GIFs powered by GIPHY" (12 px) at x 111.5, "View Terms" (12 px brand) at 241.4.
    - View Terms opens a popover: "When you search for images, your search terms are sent to GIPHY. To learn more, see GIPHY's Privacy Policy and Terms of Service."
    - Its links go to support.giphy.com/hc/{locale}/articles/360032872931-GIPHY-Privacy-Policy and …/360020027752-GIPHY-User-Terms-of-Service.
  - **Emoji**: the reaction picker's panel, 432.3 tall from y 52.7, with Customize; the org's "Custom" section is last (see `custom-emoji.md`).
  - **GIFs**:
    - categories: 139.5 × 76 tiles at x 15 / 160.5, 81 apart from y 115. The picture is `…/evergreen-assets/funstuff/giphy/assets/categories_bg/{name}.gif` under `rgba(0,0,0,.3)`, with the name 14/600 white at (15.7, 28).
    - results: two 140-wide columns (x 15 and 161, 6 apart), each item 140 × (140·h/w), radius 6; the title shows as a tooltip.
  - **Stickers**:
    - Recent: eight 69 px tiles, 4 a row, 3 apart, #F5F5F5, radius 6, the picture 59.7 inset 4.7. Editable stickers get an 18 px #575757 badge with a 12 px pencil at +43.6.
    - "Sticker Packs" with See all: 138 × 46 tiles (#F5F5F5, radius 6), the name 14/600 at +10 and a 26 px icon at +102.
    - Default recents: Clippy_HelloThere, OfficeDrama_HighFive, WordArt_Awesome, Octocorn_Coffee, Teamsquatch_Yes, grumpycat, Bee_Angry, Devs_Works_On_My_Machine.
  - **Caption editor** (editable stickers, inline in Stickers):
    - the captioned template centred at y 130, 195.3 wide;
    - a "Caption" box (286 × 94.7, #F5F5F5) at y 288, pre-filled with the default caption;
    - Cancel and **Done** (138 × 31.3) at y 395.3.
- **Where the content comes from**:
  - **GIFs**: `POST {middleTier}/beta/commands/com.microsoft.teamspace.inputextension.giphy/execute?version=1.0` with `[{name:"query"},{name:"rating"},{name:"limit","27"},{name:"lang"}]` (services-giphy 757304).
    - An empty query is trending.
    - The result is `[{result:[{composeValue, fieldValues:[title, image, previewImage, previewImageFW, width, height, …]}]}]`.
    - Rating by the tenant's `giphyRatingType`: Strict → y, Moderate → g, NoRestriction → pg-13.
  - **Stickers**: Teams' own catalogue (components-compose-extensions; names in `funstuff` strings), 41 packs and 674 stickers, the EDU packs only for Teacher/Student licences.
    - Pictures come from `teams.public.onecdn.static.microsoft/evergreen-assets`:
      - previews `funstuff/stickers/{locale}/assets/{pack}/Preview/{file}?v=5` (memes: `funstuff/meme/assets/Preview/…`);
      - sent files `stickerassets/{pack}-250x250[/en-us]/{file}?v=5` (memes `-500x500`).
- **What's sent** (each captured from Teams' own messages):
  - **Emoticon**: `<span title="Surprised" type="(surprised)" class="animated-emoticon-20-surprised" itemscope=""><img itemscope="" itemtype="http://schema.skype.com/Emoji" itemid="surprised" src="https://statics.teams.cdn.office.net/evergreen-assets/personal-expressions/v2/assets/emoticons/surprised/default/20_f.png" title="Surprised" alt="😮" style="width:20px; height:20px"></span>`.
  - **GIF**: `<p>&nbsp;</p>` + `<img src="{giphy.gif}" width height alt="{title} (GIF Image)" style="height:auto; margin-top:4px; max-width:100%">` + `<p>&nbsp;</p>`. The size fits 444 × 250 (480 × 270 went as 444 × 250).
  - **Sticker**: the same frame, with `<img src="{stickerassets URL}" height="180" alt="{name}" width="180" itemtype="http://schema.skype.com/Sticker">`.
  - **Captioned sticker**: drawn by the client, uploaded to AMS, and sent as `<img src="{ams}/v1/objects/{id}/views/imgo" width="240" height="180" itemscope="image/png" itemtype="http://schema.skype.com/AMSImage" alt="Sticker image, {caption}" id="{id}" itemid="{id}">`.
    - The service prefixes the element id with `x_`.
    - The AMS calls need a User-Agent with `Teams/{version}/{platform}` (Teams desktop sends …/49), or they fail with 400 "platform id could not be created".

### A file in a message (measured on winpc, 2026-11-13, OST TEST 121)
- **Card.** 320 x 229.33, radius 6, a 0.67 #E0E0E0 edge and the shadow (0 0 2 rgba(0,0,0,.12), 0 1 2 rgba(0,0,0,.14)), 16 in from the bubble's edge. A 48.67 #FAFAFA head with a 0.67 #E0E0E0 line under it, then the preview: 318.67 x 179.33 (16:9) on #F5F5F5, the c960x540 thumbnail top-aligned.
- **Head.** "Main actions" is 238.67 x 44 at 8, 2, radius 8, and turns white on hover. Inside it:
  - the 32 px file-type icon at 4, 6;
  - the name (14/20 semibold) at 44, 4, cut at the end;
  - the location under it (12/16 #616161), from `chicletBreadcrumbs`: "{team} > {channel}" ("personal > ost-test1_…" for a OneDrive file). A SharePoint list (splist) shows its team alone unless the team is "personal". The line is hidden unless both names are set. While a file uploads, or for an external file, Teams shows status text here instead.
  - Clicking the head or the preview opens the file in Teams' viewer (below).
- **Share** (`quick-share-action-button`): 32 x 31.33 at 246.67, 8.33, with a 20 px #616161 glyph. It opens Share this file. The card in that dialog starts from the file's default link, the `driveItem/commands` description ("Anyone with the link can edit" for ost-share-test.txt), and the box hints "Add a message (optional)".
- **More actions (···):** the same size, radius 6. Its Fluent menu is 180 wide, padding 4, radius 4, with rows 32 tall and 2 apart. The label is 14/20 #424242 at 30; the menu's top-right sits under the button. Its items:
  - **Open in Browser:** opens the file's link in the browser.
  - **Download:** downloads the file.
  - **Share:** as the Share button.
  - **Copy link:** OneDrive's share dialog in copy mode, which goes straight to "Link copied" with what the link does ("Anyone with the link can edit") and Settings. It reuses the file's existing link.
  - **Favorite / Unfavorite** (star / filled star): `POST {tenant}-my.sharepoint.com/_api/v2.1/favorites/followedListItems/oneDrive.add` (or `.remove`) with `{"value":[{"siteUrl":"<site>/","url":"<file>"}]}`. The toast reads `Added "{name}" to OneDrive Favorites`, or "Removed from OneDrive Favorites" with Undo. The menu then reads Unfavorite, and Graph's `/me/drive/following` agrees.
- **The viewer.** It fills the app's area right of the app bar, over the chat list and the conversation, below the title bar.
  - Its header is 61 tall, white, with a 0.67 #E0E0E0 line under it. The 20 px type icon is at 20, 20 and the name (16.38/23.4 bold) at 60.
  - Close (96 x 32, white, a 0.67 #D1D1D1 edge, radius 4, 14 semibold) is 39 from the right. "More attachment options" (32 x 32, a 16 px ···) is 2 from the right. It opens the card's menu 4 under the button.
  - The file shows in OneDrive's `embed.aspx` on #FAF9F8. A text file gets a white name strip (30 tall, 20 in, the name 14 px at 10, 6) over Monaco: line numbers right-aligned in 38 (Consolas 14/19; the current line's #0B216F, others #237893), the text at 64, and the current line framed 2 px #EEEEEE. Monaco's minimap is not drawn.
  - Office files are Word / Excel / PowerPoint for the web inside the embed. OST shows them as PDF pages (Graph's conversion), as its Preview does.
- **Toast.** Teams' in-app toast is 288 wide. The title (14/20 semibold) wraps in 202.67 at 36.67, 12.67. Undo (14 px #4F52B2) sits 11 under it, and the card is then 12.67 deeper: 46 tall for one line, 65.33 for two, 96.33 with Undo.

### Cards in a message (measured on winpc, 2026-11-13, OST TEST 122–125)
- **Several cards** in one message stack 8 apart, each 452 wide (hero, thumbnail, list and connector cards). A hero card with a title, subtitle, text and one row of buttons is 161.33 tall; its buttons sit 8 under the text.
- **List card item icons:** 32 x 32 (stretched) at the item's start, 0.4 below its title's top. The text sits 12 after the icon (44 in). Rows keep their height (60 for a result item).
- **Connector card:**
  - The chat service stores its markdown as HTML (`<p>`, `<strong>`, `<em>`, `<a>`, `<ul><li>`). Links are #4F52B2 without an underline. Lists are indented 40, with 14 above and below.
  - The body is a column 8 apart: title, text, sections. The frame ends 16.6 under the last item.
  - A section is a column 10 apart, in this order:
    - its title;
    - the activity row, which stays (0 tall) in a section without an activity. The activityImage is 52 x 52, stretched, and the three lines sit 62 in, 30 apart;
    - its text;
    - its images (160 x 120, stretched, 10 apart);
    - its facts, with 10 more under the last.
  - potentialAction (OpenUri, ActionCard) shows no buttons.
- **Adaptive Card Carousel** (`enableAdaptiveCardCarousel`): one page at a time, at the tallest page's height. 12 lower comes a 24 px row, centred, with 6 between its parts: Previous (‹ 20 px #424242), the dots, and Next (›). Each dot is a 24 x 24 button: the current one a 16 x 8 pill, the others 8 x 8 at 65% opacity, #242424. The element ends 16 under the row. Previous and Next wrap around.

### Bot card actions (captured on winpc, 2026-11-13, OST TEST 126: a Polls poll)
- **Invoke.** `POST {chat service}/v1/agents/{bot MRI}/invoke` with the skype token. The body is `{name?, appId?, messageType, value, imdisplayname, userAadToken, serverMessageId, clientMessageId, conversation: {id}}`.
  - Nulls are dropped.
  - `appId` is the bot's app from the catalog (definitionsv2 `bots[].id`).
  - `userAadToken` is the middle tier's token (api.spaces.skype.com).
  - An automatic refresh adds `X-MS-AutoRefreshRequestInThread: {thread}`.
- **Action.Submit with `msteams.type: "invoke"`.** There is no name. The value is the action's data without `msteams`, with the card's inputs merged over it (the poll: `{data: {Type: "QuickPoll.SubmitVote", …}, choice: "1"}`).
  - The reply is an empty 200.
  - The card then gets Teams' response bar: 28 tall, #E6E6E6, a 0.67 #E0E0E0 line on top, an info icon at 16, "Your response was sent to the app" (14 px #424242) at 41.33, and Close.
  - The bot edits its results message, which then shows "Edited".
- **Action.Execute and `refresh`.** The name is `adaptiveCard/action` and the value is `{action: {type: "Action.Execute", verb, data, title?}, trigger: "automatic" | "manual"}`. The reply is `{statusCode, type, value}`:
  - `application/vnd.microsoft.card.adaptive`: a card that replaces the message's. The meta line then adds "Updated".
  - `…activity.message`: text for the bar.
  - `…error`: an error for the bar.
- **When a card refreshes.** It refreshes once a session, for the users in `refresh.userIds` (everyone when it lists none). The Polls card lists only its author, who gets `fetchAuthorVoteCard`.
- **How the message looks.**
  - The sender line reads "{onbehalfof name} via {bot}" ("OST Test 1 via Polls").
  - The bot's picture is its app's icon in a 32 px square with 4 px corners.
  - A bot's card alone has no bubble: just the 448-wide card (#FAFAFA, radius 6, a soft shadow).
  - A grouped message that was edited shows "Edited" (12 px #616161) above its bubble.
- **Plain Action.Submit and messageBack** (read 2026-11-16 from adaptivecard-react `Ne`/`De`, 455054 `UF`, 730589 `SQ`/`le`, 924759 `uu` and the chat worker's sendMessageInConv and postInvoke):
  - A submit with no `msteams` is a messageBack. When its data is a string, that string is the text, the value and the text shown in the chat. When its data is an object (with the card's inputs merged in), the object is the value, with no text.
  - A submit with `msteams.type: "messageBack"` uses its `text` and `displayText`. Its value is the data without `msteams`, filled in from `msteams.value` (lodash `defaults`). A hero card's `messageBack` button uses its own `text`, `displayText` and `value`.
  - First, when there is a `displayText`, Teams posts it to the chat as the user's message: `messagetype` `Text` (Teams' BotMessageBack) with `properties.skipfanouttobots: true`, so the bot doesn't get it twice.
  - Then it invokes the bot: `name` `messageback`, `text` (when there is one), and `value`. Teams JSON-parses the value and sends `{}` when it isn't an object. The rest is the same body as the invoke above. The bot answers with a message in the chat.
  - Sign-in (`signin`) and task modules (`task/fetch`) aren't built yet.
  - *Not verified live:* none of ost-test1's bots sends a card with these buttons. The Workflows bot answers in plain text, and Polly's private chat sent no poll card.
- **Not yet in OST:** Action.Submit/Execute from a task module, and sign-in buttons.

### Suggested replies (read 2026-11-13: live data plus Teams' code and CSS)
- **Where they come from.** Cortana (`28:30005246-…`) writes them to the conversation's `quickReplyAugmentation` property, a few seconds after a message lands. The property holds `{suggestedActivities: [{id, timestamp, replyToId, suggestedActions: {actions: [{type: "imBack" | "custom", title, value, channelData: {type: "reply" | "file_sharing", utcTime, targetMessageId}}]}}]}`.
- **Who gets them.** OST Test 2 gets them for questions from OST or Teams alike. OST Test 1, the account Teams runs as on winpc, gets none, so Teams' chips couldn't be measured live. Request headers make no difference (tested OST TEST 130–132).
- **When Teams shows them** (142420 `q` / `ie` / `oe`):
  - It takes the newest set that has a "reply" suggestion.
  - Only while its target is the chat's newest message, not deleted and not edited after the suggestion's time.
  - Only in chats, with Settings ▸ Chats ▸ Suggested replies on (`suggestedRepliesSettings.suggestionsEnabled`) and the messaging policy's allowSmartReply.
  - Clicking one sends it.
- **The row** ("smart-replies-renderer"): right-aligned, one row, as many chips as fit, 3 at most.
  - Each chip is a small Fluent Button: 24 tall, radius 4, a 1 px BrandForeground1 edge, 12 px semibold brand text, padding 0 14, margin 0 4.
  - Hover: NeutralBackground3Hover, with NeutralForeground2BrandHover text and a BrandBackgroundHover edge. Pressed: BrandBackground2.
  - OST draws the row 8 above the compose box.
- **Which set** (701487 `Li`): the newest with a suggestion Teams shows. That is a reply, or, when their features are on, a file, meeting, workflow, call-summary, Viva Topics or app suggestion.
- **Features** (ECS; the commercial defaults from config-prod, which ost-test1's ECS doesn't override):
  - `messaging.enableSmartFilesSuggestions`: on.
  - `messaging.enableSmartSchedulingSuggestions` (meetings): off.
  - `extensibility.enableProactiveSuggestionPrompt` (workflows): off.
  - `messaging.enableSmartAppSuggestions`: off.
  - `messaging.enableSmartRepliesFeedback`: on.
  - So in this tenant Teams shows replies, "Share a file" and the feedback button, but no meeting or workflow chips.
- **Which message** (701487 `E6`/`W`/`Zw`):
  - Replies are for the newest message, someone else's.
  - In a 1:1, a file or meeting suggestion may be for any of the newest three, but there is no file suggestion if you shared a file among them. File suggestions show only in 1:1 chats.
  - A workflow suggestion shows only on the newest message and only for the person in its `toolExecutorName`.
  - A message edited after the suggestion's `utcTime` drops it.
- **The row** (79624 `pr`): the file chip, the workflow chip or the meeting chips come first, then up to three replies, then the feedback button.
  - Chips with an icon have a 20 px icon 4 before the text: Document for files, CalendarAdd for meetings, the Workflows app's 16 px icon for workflows.
  - **Share a file** opens the attach menu above the chip, at its end ("above-end").
  - **A meeting chip** shows its `value`. It opens the scheduling form with the chat's members and the suggestion's `startTime`/`endTime`.
  - **A workflow chip** reads "Would you like to schedule a meeting?", "…to create a Planner task?" or "…a reminder to follow up?" for `schedule_meeting`, `create_planner_task` or `remind_me`. Its tooltip is the prefilled title or message (12 px, padding 6 12). It opens the Workflows dialog at `automations.teams.cloud.microsoft/webapps/workflows/prod/suggestedAction/{findmeetingtime|createaplanner|remindme}` (800 × 600).
- **Feedback** (`sr-feedback-trigger`):
  - It is a 24 px transparent icon button (LightbulbFilament) at the row's end, with the tooltip "Suggested reply feedback".
  - It opens a popover above it, at its end. The popover holds "Help us improve our suggestions" (14/20), then 8 under it "How would you describe the suggestions we provided?" (12/16, 250 wide at most).
  - Below are round checkboxes for Teams' categories. The list depends on the kinds shown: text; text and files; text and meetings; files; or meetings (`api::smart_replies::feedback_categories`).
  - Then a textarea, "What else can you tell us?", 14 under, at least 74 tall, 14 px.
  - Then "Your feedback will be sent to Microsoft.", the square checkbox "Attach my last message to help Microsoft analyze my feedback." (12 px), and Send (primary, small, 16 under, at the end). Send stays off until a category is picked or something is typed.
  - Teams sends `sendSmartRepliesOCVFeedback` to Microsoft: the comment, the categories, the suggestion kinds and the survey strings. The suggestions and the last message (tags stripped) go only when the checkbox is ticked. A toast then says "Feedback has been sent" for 3 s.
  - **OST** keeps the same form. Nothing goes to Microsoft: Send opens the repo's Report a problem issue form, filled in as `feedback-and-help.md` describes (a Give a compliment form when only "They're great…" or "The suggestion is great!" is picked), with area "Suggested replies". The suggestions and the message go only when the checkbox is ticked.
  - OST's note reads "Your feedback opens as a public issue on GitHub ({repo})." The checkbox reads "Attach my last message to help OST analyze my feedback. It will be public." The toast reads "Finish on GitHub: select Create to send your feedback."
- *Not measured live:* OST Test 1, the account Teams runs as on winpc, gets no suggestions, so the chips and the popover come from Teams' code and Griffel CSS, not from its DOM. The data is live: OST TEST 170a ("could you send me the file with the report?", sent from Teams to OST Test 2) got Cortana's `file_sharing` suggestion, and OST, signed in as OST Test 2, showed "Share a file" and the feedback button.

### An agent's ODSL actions and its reasoning (Teams 26304; measured on winpc, 2026-11-22)
- **ODSL** (suggested-action-odsl, 50945): an `Action.ODSL` action's value is `{actions: {odsl: {statements: [{name, arguments: [{name, value}]}]}}}`.
  - Teams draws them only for agents it knows: Copilot apps (`copilotAppsIds`, the Facilitator), Channel Agents (`projectAgentBotIds`), chat agents (`chatAgentBotIds`), agentic users. ODSL must be on (`extensibility.enableSuggestedActionODSLProcessing`) with its command list set (`enableSuggestedActionODSLCommandNames`, plus avTechSupport, teamsChatAgentPreview, channelAgentPreferencesAndSkills, stopPowerAutomateFlow, openModeratorHub from their flags).
  - Otherwise, and for a statement whose command isn't enabled: "Some interactions may not be available because of your Teams setup." (the first action only; the Facilitator gets its own note).
  - proactiveDiagnostics, orchestratorMetadata and CustomizationMetadata statements are left out. An action without statements (a Channel Agent's "paMetrics") draws nothing.
- **Reasoning** (541316 `Ru` / `Eu` / `xu`; a Channel Agent's answer to "create a weekly status report", "OST TEST 206 agent I"):
  - The statement's arguments: `duration` (ms), `active`, `iterations` (JSON: steps grouped by iterationNumber, each with `intentResponse.chainOfThought {title, substeps}`), `localizedStrings` ([[{KEY: {value}}]]: the service's own texts, e.g. REASONING_HEADER "Reasoned for 1 minute 9 seconds").
  - 8 under the actions: a header (transparent button, padding 5 12 5 0, 14/20 #707070, wrapping, a 16 px chevron 6 after the text). Its text: the service's REASONING_HEADER, else "Reasoned for {n} seconds"; "Reasoning" while active (up to `projectAgentReasoningTimeoutMinutes`, 10, after the message); "Reasoning Results" without a duration.
  - Opened, 1 under it: a card (#FAFAFA, 0.67 #E0E0E0, radius 12, padding 16) whose list scrolls within 208 (2 in), shown scrolled to its end. Steps 8 apart: a 20 px check circle, the title 12 after it (14/20 #424242, wrapping, rows at least 28), a 14 px chevron 4 from the end when it has substeps. A step opens to its substeps: 14/20 #616161, 44 in, 12 from the end, 8 apart.
  - With `extensibility.enableChainOfThoughtNaturalLanguage` off, each iteration is titled "Step N (Xs):" in bold with its intents.
  - The bubble ends 8.7 under it.
- **OST:** `api::messages::odsl_statements` / `reasoning_view`, OdslBlock, ReasoningBlock. Not drawn yet: the other commands' renderers (tasks, plan, createMeeting, agendaTimer, questionsList, …).

### A video clip in a message (measured on winpc, 2026-11-14, OST TEST 135)
Teams' "+" ▸ Record video clip embeds Microsoft Stream's recorder
(`{OneDrive}/_layouts/15/StreamCameraEmbed.aspx?channelId=…&referrerScenario=Chat-Compose&captureMode=camera`).
It hands the recording (WebM) to Teams, which stores it in the media store and sends it.
- **Storing it:**
  - `POST {asyncgw}/v1/objects/` `{type: "sharing/videototranscode", permissions: {<chat>: ["read"]}, sharingMode: "Unknown"}`;
  - then `PUT …/content/thumbnail` (JPEG), `…/content/original` (the WebM) and `…/content/transcript_info` (the body is the text `transcript_info`).
  - The store transcodes the clip. `…/views/video` becomes an H.264 MP4, and `…/views/video.mpd` a DASH manifest with renditions `video_original` (720p), `video_480p`, `video_360p` and `video_cellular`. Each rendition is `…/views/{rendition}/videoSegment/0` (init) followed by segments 1…n.
  - `…/views/thumbnail` is the poster, and `…/views/video/status` reports readiness.
- **The message:** `<p>&nbsp;</p><video src="https://us-api.asm.skype.com/v1/objects/{id}/views/video" cardId="…" itemscope itemtype="http://schema.skype.com/AMSVideo" data-duration="PT16.309S" width="1280" height="720">Video-Clip</video>` followed by the text, with `amsreferences: [id]`.
- **Card** (`video-placeholder`):
  - It has the clip's shape, 400 wide at most (400 × 225), rounded 4, with 2 px margins at top, bottom and start. The empty first paragraph is drawn as a 20 px line above it.
  - Play circle: 48 px, black at 40 %, 12 in from left and bottom (aria "Play video. 16 seconds long").
  - Length pill: 14 px white on black at 40 %, padding 5/8, rounded 4, 12 in from right and bottom.
  - Hovering adds Options (32 × 30, black at 40 %, 12 in at the top right). Its menu is "Download video", which saves `…/views/video` as "MicrosoftTeams-video".
- **Player** (Teams' media player, inline):
  - Progress bar: 384 × 12, 8 in, 4 above the buttons.
  - Buttons: 32 px, 8 from the bottom.
    - From the left: Play/Pause, Skip 10 seconds backward, Skip 10 seconds forward, and sound ("This video has no sound" when it has none).
    - From the right, 8 in: closed captions ("This video doesn't contain closed captions."), Playback speed ("1x"), Playback options, Full screen.
  - Menus: #292827 at 80 %, rounded 2, padding 3, 32 px rows of white 14 px text, 20 above the buttons, no taller than the room above (the rest scrolls; Speed is 88.7 × 157).
    - Speed: 2x, 1.8x, 1.5x, 1.2x, 1x, 0.8x.
    - Playback options (269 wide): Quality ▸ (Auto and the renditions) and Keyboard shortcuts.
  - Keyboard shortcuts: a white panel ("Keyboard shortcuts", Close) with a two-column table (Alt + K play/pause, Esc, Alt + Enter full screen, Alt + M mute, Alt + ↑/↓ volume, Alt + X/Z speed, Alt + L/J ±10 s, Alt + →/← ±15 s, Alt + 0–9, Alt + G, and the captions, audio-track and noise-suppression rows).
- **End screen:** the poster dimmed and blurred, then "Reply with a video clip" (brand, 31.3 tall) and, 10 under it, "Play again" with the replay icon.

### Record video clip: the recorder (measured on winpc, 2026-11-14)
Teams' recorder is Microsoft Stream's `StreamCameraEmbed.aspx`. Its frame-ancestors allow only Microsoft's own sites, so OST builds it natively (VideoClipRecorder.qml; clipframes.cpp).
- **Dialog:** 800 × 584, rounded 8.
  - Header 56: the title (16/600 at 16, 17) and Close (32 × 31.3 at 756, 12.3).
  - Picture: 760.9 × 428 at (19.6, 56), rounded 8.
  - Tools: a 64 px band under the picture.
  - Consent strip: #FAFAFA, 36 tall, with info 16, "Only people in this chat can view your clip. By creating a clip, you're consenting to be recorded." and "Privacy statement" (https://go.microsoft.com/fwlink/p/?linkid=857875).
- **Modes:**
  - Camera: "Record a video clip".
  - Camera off with the mic on: "Record audio", a 108 px white circle with the microphone on #E6E6E6.
  - Screen pressed, or nothing on: "Screen recording", with Stream's screen picture (70 px) and "You'll pick a screen, window, or tab. Recording will start automatically. For optimal quality, ensure this tab is in view while recording."
  - A big soft shadow lies under the start button and the pill (box-shadow −5 −5 250 #4D4D4D).
- **Tools** (51.3 tall, a 20 px icon over a 10 px label, centred):
  - Camera (59 wide, plus a 24 px settings chevron) and Mic (56 + 24), then Screen; then a separator and Backdrop, Script, Effects (Screen mode: Script, Draw, Effects).
  - Camera's menu: None, the cameras and Mirror video.
  - Mic's menu: None and the microphones (Settings > Devices' list). Rows are 32 tall, 52 for two-line names. The clip records from the microphone picked here, else OST_MIC_DEVICE's, else the one chosen in Settings > Devices (the system default only when none is named), never another; with the mic off no microphone opens and the clip's sound is silence.
- **Recording:** "Start recording" (156.6 × 50, brand, round, a 4.67 white ring, at 321.7, 411) starts at once, with no countdown.
  - The pill: 211.3 × 60 at (294.3, 406), #D6D6D6 at 65 % with the white ring. It holds Stop and review (40, brand), Pause Video Recording / Resume (brand while paused), the time left of 5:00 (16 px) and, after a 30 px line, Record again.
  - Record again (32 × 31.3) sits at (16, 500.3) and "Next. Continue to review step." (brand) at (752, 500.3).
  - Mic and Screen are greyed while recording.
  - Titles: "Recording in progress" and "Recording paused".
- **Review your clips:**
  - The clip at 647.1 × 364 (76.4, 57.1), rounded 8.
  - Play/Pause (32) and the filmstrip (563.1 × 32, rounded 10) at y 442.9, with the playhead's time above it ("0:02:95", m:ss:cc) and "0:02 / 0:21" (16/600) at 482.9.
  - Download recording (beside Close, after a 12 px separator).
  - Along the bottom: Back (16, 536.3), Trim, Split, Delete clip ("Delete this clip. Your recording will be lost."), Record more, separator, Music, and Continue (brand, 752).
  - Trim: "Trim your clip", with brand start and end handles, Delete and Confirm trim.
  - Music: tabs Chill, Energetic, Fun, High Tech, Inspiring, each with its tracks.
- **Editing** (measured 2026-11-14):
  - Split (at the playhead, inside a part; disabled while playing) makes two parts, the second selected.
  - Parts sit side by side on the strip in proportion to their length, 3 apart, rounded 10, with a 2.67 border: dark when selected, grey otherwise.
  - Clicking a part selects it and seeks there.
  - Delete clip removes the selected part.
  - Rearrange (shown with two or more parts) opens Move left / Move right.
  - Trim ("Trim your clip") shows the selected part's whole recording with brand handles (18.6 × 41.3), Delete at the left and Confirm trim at the right.
  - Record more goes back to recording, and its clip joins as the last part. The 5:00 counts across all parts.
- **Music:** a 496 × 323.3 panel with tabs Chill, Energetic, Fun, High Tech and Inspiring over sections of 207 × 55 songs.
  - Each song has its category's cover with Play (preview), its name and artist, and "+" to add it.
  - Picking one closes the panel, starts playing with the music, and the tool then shows the song's name with a waveform.
  - Its footer: the song, "Active song volume" (default 15) and Remove.
  - The tracks are Stream's (`…/streamcameraembed/audio/*.aac` on res.public.onecdn.static.microsoft), looped under the clip at their level.
- **Sending an edit:** Teams uploads the finished clip, not the parts. OST renders the parts, cut and joined, with the music, to one 1280 × 720 H.264/AAC MP4 (clipedit.cpp, FFmpeg) before it stores it, so no cut footage reaches the chat.
- **Script** (Stream's teleprompter; measured 2026-11-14): it sits over the picture and isn't recorded.
  - The panel: 701.3 × 345.3 at (49.3, 100), white at 80 %, a 0.67 #D1D1D1 border, rounded 6.
  - A move handle (18 px dots) at the top centre. Along the top right, 32 px buttons: Play/Pause, Decrease font size, Increase font size (24–64 in steps of 2, 48 at first), Change scroll speed, a separator and Close.
  - Scroll speed: a 32 × 196 round popover with a vertical slider of 50–400 words a minute (100 at first), + at the top and − at the bottom.
  - The script: "Type or paste your script here", at the font size, lines twice as tall, 1em in. Resize from the bottom-right corner (at least 400 wide).
  - Playing scrolls the whole script linearly in (words ÷ speed) minutes. The word being read is marked (#242424 behind, white text) and moves on after (its letters + 1) × (one minute's share per letter), five more after punctuation.
  - The font size and speed are kept on the device.
- **Backdrop and Effects** (Stream's OneCamera; measured on winpc 2026-11-20 with Chromium's fake camera, plus Stream's bundles). Everything is drawn into the recorded picture, bottom to top: the backdrop and you (or the screen), the board, the filter, then text, drawings, stickers and photos, and the frame. Drawers, docks and selection handles are not recorded. OST: ClipEffectsState, ClipEffectPanels, ClipDrawer, ClipCanvasItems, ClipEditOverlay, ClipCatalog, the shaders in desktop/shaders, ClipMask (clip_mask.rs, clipmask.cpp) and api::hubble.
  - **The bar:** in camera mode, Backdrop (66.9 wide), Script and Effects; in screen mode, Script, Draw and Effects. Screen mode's Draw and Effects stay disabled until the screen is picked, and Record audio disables Backdrop and Effects.
  - **The Effects menu** is a Fluent menu (138 wide, 32-px rows, padding 4) that opens above the button. Camera mode lists Text, Draw, Stickers, Filter, Frame, Board and Photo. Screen mode lists Text, Backdrop (disabled), Stickers, Filter, Frame, Board and Photo.
  - **Drawers:** white at 95 %, rounded 8, padded 8 16 20, with a 40 px header (the title 20/600 centred, Close 32 × 40). Each is centred over the 800-wide dialog, and its foot sits at y 507.5 plus a quarter of its height, so the tall ones run past the dialog and are clipped. Widths: Backdrops and Stickers 720 (390 tall), Filter, Frame and Board 608, Draw 480, Photo 680, the text menus 528. Only one drawer is open at a time.
  - **Backdrops:** a Search box, the Images and Videos tabs, then None, Upload and Blur (96 × 60). Under them come the sections Images and Videos, 24 each, with See more (all 50) and Back. Pictures are 70 tall, in rows justified to the width.
    - The list is Microsoft's stock content (Hubble) over AugLoop. The client opens `wss://augloop.svc.cloud.microsoft/` without a token, sends SessionInit with appName "Testing", activates `AugLoop_Hubble_ProviderContentAnnotation` and seeds a document `doc`.
    - Each search is an `AugLoop_Hubble_ContentSearchSignal` with pivot `f8218404-…` (images) or `32318599-…` (videos), `orderBy=modifiedDate`, `filter=tags/any(p: p eq 'background')` and pageSize 50.
    - A stock image (its "Image" part) is stretched over the picture. A stock video plays looped and silent. Upload takes PNG, JPEG, SVG, WebP, GIF, WebM or MP4: a picture is fitted inside the frame over a 33 % copy that covers it. Blur blurs everything the person mask leaves out.
    - With an image or video behind you, you are cut out by the mask, a = smoothstep(0.3, 0.8, mask), as bg·(1 − a) + cam·a². You can then be moved and scaled.
  - **Stickers:** a Search box, the category strip (Smilies, Animals, Food, Objects, People, Hand gestures, Travel and places, Activities, Symbols) with Previous/Next and page dots, then a section per category, 33 each, with See more.
    - These are Hubble's Fluent emoji: pivot `84e04d41-…`, `select=svg3D, skins/svg3D, thumbnailInfo/size100`, `filter=pivotNames/any(p: p eq '<category>')` and `app=1010`.
    - A picked sticker (its "SVG" part) is placed 100 px wide at the picture's centre and selected, and the drawer closes.
  - **Filter / Frame / Board:** a carousel of 72 × 48 tiles after Clear, with Previous/Next (18 wide) and page dots. There are 18 filters (Stream's LUTs, animated sprite overlays, two-tone, exposure, contrast and image overlays), 31 frames (full-picture PNGs, sampled nearest, over everything) and 16 boards.
    - A board splits the picture: the camera's middle strip on the left and the board's left part on the right, 50/50 at first, with the "Split screen" slider.
    - The filter colours the board, the backdrop and the screen, but not the items or the frame.
  - **Draw:** Color picker (black, the hue wheel from 360 to 0, then white; 0.45 at first, #00B3FF) and Thickness (1–60, 4 at first, on the 1280 canvas). Strokes are drawn only while the drawer is open, and they are recorded as they are drawn. In screen mode, Draw sits on the bar, so you can draw over the screen recording.
  - **Text:** Effects ▸ Text shows an input centred on the picture: 384 × 66 at 57.6 px, with "Start typing...". The first key creates the text: 68 px on the 1280 canvas (about 40 px shown), Classic style (white Arial), centred.
    - While text is selected, the right-hand dock shows Font (six styles), Color, Stroke (or Shadow, for Personal) and Background. The colours are Gray white, Black, Blue, Red, Gold, Maroon and Custom.
  - **Canvas items:** a selected item has a 2 px #974CFF frame 4 px out, round handles at the corners and the sides' middles, and a turn handle above. While recording, the handles hide.
    - Drawings, stickers and photos show the right-hand dock (33.3 wide, rgba(177,177,177,.48), rounded 12): Delete, Flip, Duplicate, Forward and Backward.
    - The header gains Clear video canvas, Undo last item and Redo last item (32 × 31.3), placed after the title once there is any history.
  - **Photo:** "Add photo", "Drop an image file or click to browse." and "(PNG, JPG, and GIF formats supported)". A photo is placed like a sticker, 225 px wide on the 1280 canvas.
- **Close** (anything recorded): "Close your recording?" / "This will delete your recording clips." with Close recording (brand) and Cancel, over the recorder whitened at 95 %.
- **Continue:**
  - The clip goes into the compose box (`video-placeholder` 400 × 225, 14 in and 32 down in the editor, the text 2 under it), with "Processing..." (`video-loader-wrapper`, black at 40 %, a 62 px spinner at the bottom left).
  - Teams stores it at once: `sharing/videototranscode`, then PUT thumbnail, original and transcript_info.
  - Hovering shows Remove video clip at the top right.
  - Send carries the AMSVideo element before the text, and `amsreferences: [id]`.

## 17a. Formatting shortcuts, caret formatting, Markdown, emoji, slash commands, drops and uploads (Teams web 26110100726 as OST Test 3, 2026-12-09; TASK-0617/0618)
- **Caret formatting.** Bold, Italic, Underline, Strikethrough and Code (keys or the bar) with nothing selected:
  - when the cursor is inside its paragraph's text (not at its start or end) and touches a word, the whole white-space-delimited word ("alpha," with its comma) is selected and formatted;
  - otherwise the format is for the next text typed there (pressing again takes it back; at the end of bold text, Ctrl+B makes the next text plain).
- **Shortcuts.** Ctrl+K opens Insert link (over the bar's Insert link button; with the bar closed centred 217 in from the box's start, its bottom on the box), its Text to display the selection or the word at the cursor. Ctrl+Alt+4 Quote (a quote that ends the box gets an empty paragraph after it, sent as `<p>&nbsp;</p>`), Ctrl+Alt+1/2/3 Heading 1-3 (again: Paragraph), Ctrl+Alt+P Paragraph. Ctrl+Alt+5 and Ctrl+Shift+7/8 do nothing. Alt+Shift+E opens Record a video clip.
- **Markdown autoformat**, at once when the closing mark is typed:
  - inline: `*text*` bold (not italic), `_text_` italic, `~text~` strikethrough, `` `text` `` inline code; the opening mark at the paragraph's start or after a space, the text inside not starting or ending with a space; `**`, `__`, `~~`, ` `` ` and marks inside a word stay as typed; the next text is plain;
  - at a paragraph's start: `# `, `## `, `### ` (more #: Heading 3) headings, `>` a quote (no space needed), `1. ` a numbered list, `- ` or `* ` a bulleted list, ` ``` ` a code block (what follows goes into it); `1) ` and `2. ` stay as typed;
  - `[text](https://…)` a link once `)` is typed (the text two characters or more);
  - Ctrl+Z gives the marks back.
- **`:` emoji suggestions** (EmoticonColon): a word of ":" and two or more letters (one once the list is open), at the start or after a space. The list ("Emoji", 12 px #424242 at (20, 9) in a 36 px header; 300 wide, at most 300 of 38 px rows, left edge on the ":", bottom on the line; the emoticon (20) at 21 and ":name:" (14, the typed part bold) at 49; the picked row #E6E6E6) holds up to 40, ranked as Teams' emoji search worker (module 127739): an exact shortcut 200, the best of a shortcut's prefix (2 per letter), a word's prefix (1.5) and a match inside (1, two letters or more), plus how much and how early it matched, 1000 for any shortcut match, a keyword's prefix (1 per letter), the ones recently put in on this device (Teams' stored recent items, not the roamed recentReactions) a tenth more, popularity (1549 / rank / 100); ties by id. A row's label is its first shortcut holding the letters (parentheses and a Unicode id's number left out), else its first word shortcut (":sob:"). Enter or Tab picks; a closing ":" on an exact name, or a text emoticon (`:)`, `;)`, `:(`, `:D`, `<3`, four characters at most) typed as a word of its own, turns at once.
- **Slash commands** (SlashCommands autocomplete): "/" at the start of the message. With no letters, "Recently used": the commands used last first, then the rest in Teams' order (`slashCommandsInComposeConfig`); with letters, "Suggestions": those whose name holds them, in Teams' order. A space or text before the "/" closes it. The list is 378 wide (at most 400), 14 in from the box, its bottom on the line; 57 px rows (Teams desktop 26304, 2026-12-11; 53 on Teams web): a 32 px icon square (#FAFAFA, #E0E0E0 line, radius 4) at (20, 12.5), "/name" (14/20) at (64, 8.5) and what it does (12/16) at 30.5.
  - Your own chat: /apps /available /away /brb /busy /code /dnd /gif /goto /loop /offline /record /reset /settings /shortcuts.
  - A 1:1 adds /hide /mute (/unmute) /participants /removehistory /schedulemessage /workflows; a group chat /hide /leavechat /meetnow /mute /participants /schedulemessage /workflows; a channel /notifications /participants /remindchannel /schedulemessage /workflows. (OST has every one but /remindchannel, which opens a Workflows reminder template OST doesn't have.)
  - A status command sets your status and shows the toast "Your status is set to available." (/reset: "Your presence status is reset."); /goto puts a pill in the box ("/goto" with "Type a chat or channel", 334 x 32 at (8, 6), #EBEBEB, radius 4, X to drop it) with the go-to list over it (334 wide, 46 px rows 48 apart: the 32 px picture at 12, the title with the typed words bold, the members or team under it).
- **Drop zone.** Files dragged over a chat (`compose-drop-zone`): the conversation under its header covered by a 2 px #C5CBFA frame and white at 90 %, the 52 px picture and "Share in this chat" (20/28.6 semibold) 8 under it ("Share in this meeting chat", "Share in this thread"). A channel's posts take no drop. Dropped, pictures go into the message (hosted, as a paste) and files attach.
- **Uploads.** A file attached from this device uploads at once: its card shows `file-upload-progress-bar` (2 px under the header, #E6E6E6 with the brand fill) until the upload ends. Remove attachment cancels an upload in progress (`…/CancelUpload(uploadId=…)`) or sends the uploaded file to the recycle bin (`GetFileById(…)/recycle`). Sending while one uploads shows "Uploading... Please wait.". OST keeps a chat's attached files, and their uploads, when you switch chats.

## 18. Delivery options, schedule send, Enter, limits
- **Delivery options** (648927, 871091):

| option | description | rule |
|---|---|---|
| Standard | "Message will be sent as usual" | — |
| Important | "Message will be marked as important" | Ctrl+Shift+I. The compose shows "Important!" |
| Urgent | "Recipients notified every 2 min for 20 min" | **disabled above 20 members**, with "Unavailable in chats with more than 20 people". Not offered in channels, meetings (unless flagged), plain-text or bot 1:1 chats |

  Choosing an option clears any scheduled send time.
- **Schedule send**:
  - Opened by **right-clicking Send**, from "+" › Schedule message, or from the scheduled-time label.
  - Popover "Schedule send" / "Send this message on": date picker up to today + `scheduleMessageDayLimit` (live 120), 30-minute time slots, "Continue", "Cancel scheduled time".
  - Unavailable before the first message in a chat ("You'll be able to schedule messages after you send your first message.") and for cross-posts.
- **Enter** (332416 `$e`):
  - **Ctrl+Enter always sends.**
  - **Plain Enter sends only when the Enter setting is "Default" and the formatting bar is collapsed**; otherwise it inserts a new line. Shift+Enter is always a new line.
  - The setting is user preference `composeUserSettings.enterKeyBehavior` = `Default` | `CreateNewLine` ("When writing a message, press Enter to: Send the message / Start a new line (to send, select Send or use {{hotkey}}).").
  - Saving it (captured on Teams web 2026-12-09): `PUT {chatsvc}/v1/users/ME/properties?name=composeUserSettings` with `{"composeUserSettings": "{\"enterKeyBehavior\":\"CreateNewLine\"}"}`. OST writes it the same way from Settings and reads it with the other user properties (TASK-0617), so the choice follows the account between devices.
- **Hint under the compose** when it isn't empty: "**Shift+Enter** starts a new line."
  (or "**Enter** starts a new line." when the bar is expanded or the setting is
  CreateNewLine). The first word links to Settings. The hint is not shown for
  a new channel post.
- **A chat that takes no messages** (Teams web 2026-12-09, OST Test 3 with the Polls bot, a notification-only bot): the box is #F0F0F0 with its #E0E0E0 line, "You cannot send messages to this bot" (14, #616161, `compose-disabled-placeholder-text`) in place of the placeholder, and every tool greyed. OST reads a bot's `isNotificationOnly` from the app catalog (`app_details::bot_is_notification_only`).
- **Placeholders** (checked live on Teams web 2026-12-09 as OST Test 3: your own chat, a 1:1 and a group chat all show "Type a message"; the "…to this group." / "…to {{name}}." strings sit with the SMS strings and their code isn't in the chat bundles, so they belong to SMS chats, which need a Teams Phone licence), first match wins:
  1. Copilot chat
  2. "Reply in thread" (and the "…and channel"/"…and chat" variants)
  3. "Type a message" (bot)
  4. "Type a new message or / to see a list of commands" (behind a flag)
  5. "Type a message to this group." / "Type a message to {{name}}." (private chats)
  6. otherwise "**Type a message**"
- **Channel compose**:
  - Thread reply: a collapsed "Reply" (threaded: "Reply in thread").
  - New post: subject "Add a subject" (250 chars; Ctrl+Enter in it sends), announcement headline "Type a headline" + "Add a background image" + "Color scheme".
  - Footer: [fun picker, Attach, Copilot, Loop, +] … ["Also notify via email"] **Post**.
  - A draft shows "Continue your draft" (expand-post-compose-draft-message, Teams web 2026-12-09): in Post in channel's place, a card 16 in from the posts' sides (56 tall, radius 6, shadow 8): the pencil (Edit 20) at (18, 18); the draft's text (14 semibold, brand #5B5FC7) at 57 and "Continue your draft" (12 italic, brand) 8 after it, in a 32 px button from 44; Discard (Delete 20, #424242) 32 px, 16 from the end. Clicking the text opens the post composer with the draft; Discard asks "Discard draft / You can discard your draft or cancel to keep editing" (Cancel, Discard).
- **Pre-send checks** (read in Teams 26288's code, module 198077 "draft validation", and measured on winpc 2026-11-16):
  - Send, Enter and Ctrl+Enter all run them, even on an empty box. The first that fails puts its text in a compose banner, the screen reader announces it, and the message stays in the box. Teams' Send button is never disabled by them: spaces alone light it up.
  - The banner is Teams' DefaultBanner, measured with "Please type a message to continue." (spaces, then Send, and an empty box with Enter or Send): 28 tall including its 0.67 px #E0E0E0 border, the box's width, #E6E6E6, radius 4 4 0 0, padding 0 16; the text 14/20 #424242, 4 px down. It has no Close button and goes after 3.0 s (measured 3014 and 3038 ms).
  - The checks, in Teams' order. The compose box's own come first (uploads), then Teams' list:

| # | evaluator | when | text |
|---|---|---|---|
| 1 | FileEvaluatorId | a file still uploading | "Uploading... Please wait." |
| 2 | fluidComponentSyncingEvaluator | a Loop component still syncing | "Syncing... Please wait." |
| 3 | EmptyContentEvaluator | no content (spaces count as none), files, Loop card or forward | "Please type a message to continue." |
| 4 | InlineImageContentEvaluator | a pasted picture still loading / initialising / failed | "The images are being loaded... Please wait." / "The images are being initialized... Please wait." / "Cannot paste this image. Try different source." |
| 5 | AnnouncementPostEvaluator | an announcement with a colour scheme, no headline and no picture | "You'll need to add a headline to post your announcement." |
| 6 | noRecipientEvaluator | a new chat with nobody in To: | "The contact info doesn't look right. Enter the info again, then select from the list." |
| 7 | notEnoughGroupParticipantsEvaluator | a new chat with a group name and one person | "You need to add at least 2 people to start group chat." |
| 8 | exceedsMaxSizeEvaluator | the HTML (cards taken out) past `maxMessageContentSize` bytes: 90112 (built-in; not in ECS) | "Message is too large to send." (a comment stream: 500 per ECS, "Message is too large to send." in its own banner) |
| 9 | scheduledSendTimeInThePastEvaluator | a scheduled time more than 10 s ago | "This message was scheduled for a time in the past." |
| 10 | scheduledMessageWithNearbyMentionEvaluator | a scheduled message with the Nearby @mention | "Scheduled messages can't include the Nearby @mention." |
| 11 | enforceGroupNameForChatWithTflOffNetworkUsersEvaluator | a new chat with people invited by email or phone and no name | Teams for life only |
| 12 | exceedsMaxChatRosterSizeEvaluator | a new chat past the roster limit | "There's a {n}-person limit in group chats. You'll need to remove some people before you send your message." (exactly at it: "You've hit the {n}-person limit…") |
| — | (no 200-at-once check) | — | Microsoft's article says 200 people can be added at once; Teams 26304's client has no such check, string or setting (searched its bundles and live config 2026-12-09, TASK-0608: the add-people limits are maxRosterSizeInGroupChat 250 and, for the Add people staging area, maxAddToThreadStagingAreaPeopleCount 20), so OST adds none |
| 13 | ContainsNonTextInTflChatRequestBanner, ContainsUnsupportedDataInTflInviteMessageBanner | Teams for life chat requests and invitations | Teams for life only |
| 14 | FluidPermissionsEvaluator | a Loop component's permissions still loading or being granted | "Checking permissions... Please wait." / "Granting permissions... Please wait." |
| 15 | VideoMessageEvaluator | a video clip still uploading; a clip older than 7 days | "Uploading... Please wait." / "The video clip might not exist or is no longer available." |
| 16 | ShareToL1WithBotMentionEvaluator | a reply also sent to the channel that @mentions a bot | "Remove the bot mention or switch to thread only to proceed." |

  - Elsewhere, not in this list: the recorder's own "This video is too big to send…" (VideoMessageMaxSizeEvaluator), the mention picker's "You can @mention up to {{atMentionCountLimit}} people at a time.", the Everyone banner ("{n} people will be notified", §19), and the service's own refusals after sending (DLP shows as the message's policy violation; external chats blocked by policy fail with the chat service's 403 codes).
  - Teams has no dialog before sending for external or guest members or for large @mentions: those show as the chat's banners and the mention picker's limits.
  - **OST.** ComposeBox.preSendCheck runs them in Teams' order with Teams' words and the DefaultBanner: files uploading, a Loop component syncing, empty, pasted pictures (hooks only: OST does not paste pictures inline yet), the announcement headline, the new chat's recipients and group name (NewChat.recipientCheck), the size, the scheduled time, the roster limit (Teams' maxRosterSizeInGroupChat, 250), the Loop component's link ("Checking permissions..."), the clip, and the bot mention in a reply sent to the channel too. Nearby needs Teams' @Nearby mention (People.enableAtNearbyMention, off here; OST has no @Nearby). The compose text stops at Teams' 27rem viewport and scrolls (TASK-0203). `--presend-test` checks the chat cases.
- **Editor and paste limits**: editor content 3072000; paste 1536000; plain-text paste 40000; table paste 200000 bytes; long link text 100.
- **Drafts** (read in Teams 26288's code and checked against the chat service and Teams on winpc, 2026-11-16):
  - **On the device.** Teams keeps each unsent draft in its local `48:drafts` stream (IndexedDB `streams-replychain-manager`, store `drafts`), in reply chain `-4.{chat id}` (`-4.{post id}` for a channel reply). It is a message as it would be sent: `content` is the message HTML (`<p>OST draft probe A</p>`), `messageType` RichText/Html, `threadType` streamofdrafts, `draftType` RegularDraft, `source` 5 (local), and `properties` holds `mentions`, `cards`, `files`, `links`, `importance`, `subject` and `formatVariant` TEAMS, as a sent message's do. So formatting and mentions are kept as Teams sends them: the HTML with its `<span itemtype="http://schema.skype.com/Mention" itemid="n">` tokens and the mentions JSON. `draftDetails.clientDraftProperties` holds the compose state: `clientDraftId` `draft.{chat}.-4.{chat}`, `lastEditTimestamp`, `versioningTimestamp`, `isExpanded`, `offlineAssets`, `urlPreview`, `fluidProperties`, the forward fields, `scheduledSendTime`, `shareToL1`, `crossPostChannels`. Saving is debounced 400 ms (`composeDebounceDraftSyncDuration`).
  - **Roaming.** Only when `messaging.enableRoamMessageDraft` is on does Teams also send the draft to the chat service (RoamMessageDraftWorkflow; `roamMessageDraftDebounceConfig` can debounce it, 60 s / 120 s by default when enabled, and `roamDraftToServerUIConfig` can hold it until the compose box asks):
    - new: `POST {chatsvc}/v1/users/ME/drafts` with `{draftType: "RegularDraft", innerThreadId: "{chat}" or "{chat};messageid={post}", message}`. The message is the local one with `conversationid` 48:drafts, `threadtype` streamofdrafts, `innerThreadId` and `draftType`. Unlike a scheduled message there is no `draftDetails.sendAt`. The reply is 201 with `Location: …/drafts/{id}` and `{"OriginalArrivalTime": …}`; the id goes into `properties.draftId`.
    - changed: `PUT …/drafts/{id}` with the same envelope and the message's `id`. Sent or cleared: `DELETE …/drafts/{id}`. A Loop component, files or a video can block roaming (`enableRoamMessageDraftFilesLoopsBlocking`, with the banner "Drafts with attached files won't show up on other devices.").
    - other devices read them with `GET {chatsvc}/v1/users/ME/drafts?view=msnp24Equivalent|supportsMessageProperties&pageSize=200&syncState=…&startTime=1` (Teams' startup request, captured). A RegularDraft without a send time lands in the same `-4.{chat}` reply chain. The service keeps the message's content, `properties` (`mentions`, `cards`, `files`, `links`, `formatVariant`, plus its own `languageStamp`), `clientmessageid`, `innerThreadId`, `draftType`, `id` and `version`. It drops `draftDetails`; Teams puts `innerThreadIdForRoamedDraftsFromAnotherClient` there on arrival.
    - conflicts (routeDraftsConflicts): the device's own unsynced draft stays the active one. Another device's newer draft for the same chat becomes the conflict, and the compose box shows RoamingDraftConflictBanner "There's a draft saved from another platform" with "View draft". That link opens RoamingDraftConflictDialog: "Saved draft" with Close, "Saved on {date}", the draft (subject and announcement too), then Discard (deletes it on the service) and "Use this version" (it replaces the draft; the old one is deleted). A delete from another device clears the draft unless it changed here since. With roaming on, the Drafts quick view's empty state adds "Drafts with certain files or complex formatting won't be shown on your other devices."
  - **This tenant.** `enableRoamMessageDraft` is false in every cloud's built-in config, and Teams' own ECS reply on winpc (captured at startup 2026-11-16: experienceBuild 26110100710, desktop 26288.2004.5269.3420, TeamsRing ring3_6, teamsAddOnPlan Copilot) doesn't set it. So Teams keeps drafts on the device:
    - typing "OST draft probe A" in OST group test and leaving the chat made no drafts request in 75 s (only the typing indicator);
    - a RegularDraft OST put on the service ("OST draft probe B", accepted with 201) did not show in Teams, not even after a restart. Its startup drafts sync read it, but Teams left it out of the compose box, the Drafts view and its local stream.
    - Drafts can't move between Teams and any other client for these accounts until Microsoft's rollout turns the setting on.
  - "Discard" asks for confirmation (619123).
  - **OST.** The box is saved as the chat's draft 400 ms after its last change (Teams' compose debounce; it was 1000 ms). A draft keeps its formatting, as Teams' does: drafts.json holds the compose box's text (the Drafts list's preview), RichText's HTML export and the fun picker's pictures. Switching back or restarting reads that HTML into blocks (`teams_cli::api::compose_blocks`), which richtext.cpp builds back into the document with its quote, code block, heading, list, table, inline code, link and mention formats. Plain drafts from older versions still load. Only a compose box changed since it loaded the draft writes it back, so another view of the same chat (a call window's chat pane) can't overwrite it with an older or empty copy.
    - Roaming follows Teams (`teams_cli::api::drafts`), behind the same `enableRoamMessageDraft` (`OST_ROAM_DRAFTS=1` or `0` overrides it for testing). 400 ms after a save the draft goes in Teams' sent form (the same HTML and mentions JSON as sending) with Teams' POST, PUT or DELETE. Its id and clientmessageid are kept in drafts.json.
    - At startup, and each time a chat opens, OST reads the drafts list. Another device's draft for a chat with none here becomes its draft, loaded in a sent message's edit form. A change or delete of the shared draft replaces or clears it unless it was edited here since. A different draft next to OST's own shows Teams' conflict banner and "Saved draft" dialog. The dialog's frame is the Discard draft dialog's, since Teams' can't be opened on this tenant.
    - `--draft-roam-test` checks it with OST on both sides.
- **Send**: `ComponentsChatUtilsSendMessageMutation` → `POST {chatsvc}/v1/users/ME/conversations/{conv[;messageid=replyChainId]}/messages`.
  **Edit**: `PUT …/messages/{id}`.

## 19. @mentions (930187)
- Search is debounced 200 ms (max wait 1000 ms) via `SearchMentionsV3`
  (users, tags, channels/teams, apps). Chats over 1000 members use
  `largeRosterChatMentions`.
- **Everyone** ("Everyone — Notify everyone in the chat"):
  - group chats: only when `enableAtMentionEveryoneInGroupChat` and (members − 1) ≤ 250;
  - meetings: ≤ 1000 members;
  - otherwise disabled with "Not available for chats over 1,000 users."
  - More than 50 people adds the banner "# people will be notified".
- **Channels**:
  - Team and channel results are labelled "Team" / "Channel"; "@Channel — Notify everyone who's joined the channel".
  - Tags show as "Channel tag | # people" / "Team tag | # people".
  - At most 20 channel results.
- **People's labels** (Teams' people-picker postfix, `shouldAddExternalTag`): someone federated, an org contact or extended-directory user, or on Teams free or Skype gets " (External)" after their name; you get " (You)". Live as OST Test 3 (2026-12-09), a group chat's and a channel's "@" never list you.
- **Extra rows**: "Add agent to the chat / channel" (opens the in-context Store, store.md §3), "Add someone to the chat" (group chats), "Share someone's contact info". Name suffixes "(You)" and "(External)". Rows sit 5 apart; Everyone, Add agent and Share are 49.3 tall, Add someone 48.7, people 47.3 (measured on winpc, 2026-11-09).
- **Everyone row rules** (worker `getEveryoneActionItem`):
  - It is offered when (members − 1) fits the chat's limit, whatever is typed: getChatMentionResults adds it after the people and bots without matching the query (930187 `so`/`uo`). Measured on winpc (TASK-0437): "@d", "@zz" and "@x y" list Everyone in a group chat and in a meeting chat.
  - When it would only fit the larger (meeting) limit, it is shown disabled, with the tooltip "Not available for chats over 1,000 users." (peoplePicker).
  - Above People `atMentionEveryoneBannerThreshold` it carries the banner `AtMentionEveryoneOverThreshold`: messaging `tmp_at_mention_everyone_over_threshold_banner_message_mf`, "{n, plural, =1{1 person will be notified} other{# people will be notified}}".
  - Not built yet: the banner's look couldn't be measured, because no test chat has that many members.

### Measured (winpc, 2026-11-07)
- Typing "@" opens `AutocompletePopup-Mentions`: 300 wide, white, radius 4, a drop-shadow, its bottom at the caret line.
  - "Suggestions" (14/20, #424242) sits at (20.7, 10.7).
  - Person rows (`autocomplete-picker-item-{name}`, option) are 47.3 tall: a 32 px avatar at 20.3, the name 14/20 and email 12/16 at 60.3. The active row is #E6E6E6.
  - Then Everyone ("Notify everyone in the chat"), Add agent to the chat, Add someone to the chat (`chat-add-members`) and Share someone's contact info.
  - In a group chat, "@Ran" suggested only chat members.
- A picked person goes in as **one mention token per word**: `<mention mri="…" type="person">Randy</mention>&nbsp;<mention …>Northrup</mention>`, coloured #4F52B2, weight 400. Teams 26304's editor puts the words in one `<readonly class="skipProofing" itemtype="http://schema.skype.com/Mention" spellcheck="false">` wrapper, as for a team, channel or tag, and its edit box shows them one per word again.
- **Wire format** (Teams 26304 as sent, read over CDP: "OST TEST 428 person itemid", OST Test Team > OST test channel, winpc, 2026-12-01):
  - the content has the person as **one** mention inside that wrapper: `<readonly …><span itemtype="http://schema.skype.com/Mention" itemscope itemid="0">OST Test 3</span></readonly>&nbsp;` (the `&nbsp;` is a space typed after the pick; a message ending in the mention ends `</readonly></p>`, TASK-0449);
  - `properties.mentions` is a JSON string with a single entry for it: `{"@type":"http://schema.skype.com/Mention","itemid":"0","mri":"8:orgid:…","mentionType":"person","displayName":"OST Test 3"}`. `itemid` is a **string**, as for a team, channel and tag. Teams' IndexedDB copy drops the wrapper and turns `itemid` into a number.
  - Older messages (from OST and earlier Teams) have one span per word (`itemscope=""`, itemid 0 "Randy", 1 "Northrup"), one entry per span.
- **OST** (TASK-0435): ComposeBox.insertMention puts one link per word, each `mention:{mri}#{pick}`, and `teams_html_with_media` sends a pick's words as one mention in the wrapper, as above. The edit form (`mentions_as_tokens`) gives a person's words back one link per word (`#e{n}`), so an edit sends the same mention. An older message's per-word spans are edited and sent as they were. A bot keeps its own mention (`mention-bot:`), and a link without a pick (the status editor's) is one span.
- **No space after a pick** (Teams 26304 on winpc, 2026-12-02, TASK-0449; the compose box, a reply box and the status note alike): picking a person, team, channel, tag or Everyone leaves the caret right after the mention with nothing there but seven word joiners (`…</readonly>⁠×7`; a joiner also goes before the mention), so a typed space is the only space; the editor holds it as `&nbsp;` (`…</readonly>⁠×7&nbsp;x`). Sent, the joiners are gone: "OST TEST 449 ends with @OST Test 3" went as `<p>OST TEST 449 ends with <readonly …><span itemtype="http://schema.skype.com/Mention" itemscope itemid="0">OST Test 3</span></readonly></p>`, with a typed space as `</readonly>&nbsp;end`. The status note's count leaves the joiners out ("s OST Test 2" is 12 / 280). Its note goes the same way: "OST TEST 449 note @OST Test 2 and x" was published as `<p>OST TEST 449 note <span … data-itemprops="…">OST Test 2</span>&nbsp;and x</p>` (then cleared). Backspace that takes a pick's last word takes the joiners with it.
  - OST: every pick ends in one word joiner (ComposeBox `afterPick`, the status note's pickMention), so what's typed after it is plain text; it isn't sent, and `teams_html_with_media` sends a space typed right after a mention as `&nbsp;` once something follows it on the line (at a line's end Teams' draft has nothing there). A message being edited gets a joiner after a mention that ends a line. Backspace (`MentionQuery.mentionBackspace`) takes the joiner with a pick's last word, except a bot's (TASK-0445). The status note counts without joiners.
- **Backspace after a mention** (Teams 26304 on winpc, OST test channel's reply box, 2026-12-02, TASK-0446): with the caret right after a picked person, team, channel, tag or bot, each Backspace removes the mention's last whole word and the space before it ("OST test channel 2", "OST test channel", "OST test", "OST", gone), never a single letter. A space typed after the mention goes first, as plain text. OST: ComposeBox.backspaceMention (a caret inside a word takes the whole word).
- **A bot's command menu** (TASK-0427; winpc 2026-12-02, TASK-0444 and TASK-0445): picking a command puts in a plain space, the title and a no-break space at the caret ("He" then Help: `He Help&nbsp;`). Deleting the bot's mention keeps the menu open with its commands, still filtered by what's typed where the mention ended; deleting further (the space before where it was) closes it. With nothing left before it, Backspace does nothing while the menu is open. OST counts the query from the word joiner after the bot's mention, which stays when the mention goes.
- **The @ query** (Teams 26304: AtMentionsExtension and the compose Autocomplete; checked on winpc in OST test channel, typing key by key, TASK-0430):
  - An "@" at a word start opens the picker: after the line start or a space, maybe behind punctuation (`atMentionRegex` `(?:^|\s)[-([{<>}\])"'/\\*+=|~_:=.,^]*@`, so "(@OST" works and "a@O" doesn't). It must be within the last 4 words before the caret (the extension's `prevWordLookup: 4`): after Escape or a close, the next key opens it again while "@OST test channel 2" is still within reach, but not after "@OST test channel 2 x".
  - While open, the picker follows what is typed, with no limit on length or words: "@OST test channel 2" (three spaces) still lists OST test channel 2.
  - Add-people mode: after a key, when "@" and the query are over 12 characters (`maxAddPeopleSearchQueryLength`) or have more than 2 space-separated parts (`maxAddPeopleSearchQuerySpacesNumber`), and only the fixed rows match (Everyone, Add agent, Add someone, Share), the mode goes off. From the next key the picker closes whenever only those rows match. Measured: "@zzzzzzzzzzzz" is open (Share only) and one more z closes it; "@zz zz " is open and "@zz zz z" closed; "@OST test channel 2 x" is open (Share only) and "…xy" closed.
  - Before add-people mode goes off, a list of only fixed rows stays open, even Share alone: the chat and channel providers always add Share (930187 `ao`, getChannelMentionResults `It`) and only `_shouldHideAutoComplete` with add-people mode off hides such a list (270952). Measured on winpc (TASK-0437): "@d", "@zz" and "@q" leave only Share and stay open in a 1:1 chat, in OST test channel and in OST layout test. A group chat with a Teams personal (consumer) or SMS member offers no Share and no Add agent (`co`), so there "@d" lists Everyone and Add someone.
  - **Which chats offer Add agent, Share and Copilot** (930187 `ao`, `co`, `qn`, `B`; measured on winpc, TASK-0440 and TASK-0441):
    - Add agent (for an "@" alone) in every chat, 1:1s included, but not in your own chat, not in a chat with a Teams free member (`hasTflConsumerUser`) and not in an external chat (`isExternalChat`). Share in every chat but one with a Teams free or SMS member (`hasTflSmsVerifiedUser`/`…Unverified`).
    - The chat's Copilot (the chat agent, `chatAgentCopilotBotIds`, app 4046041d…) is offered whatever its install state, but not in an external chat and not in a meeting's chat while `disableChatAgentInMeetingChats` is on (live true). A 1:1 has it PreConsented in its chat entitlements. For an "@" alone only the apps in `botZeroMentionInclusionList` show (config-prod: the Copilot app); with a query, any matching bot.
    - Order (`B`): for an "@" alone the people, then the bots; once something is typed the Copilot first, then the people, then the other bots. Then Everyone, Add agent, Add someone, Share.
    - Measured: 1:1 with OST Test 2 or OST Test 3, "@": OST Test 2, Copilot, Add agent to the chat, Share; "@c": Copilot, OST Test 2, Share. 1:1 with OST Personal 2: only OST Personal 2. "OST Personal 2, +2": the people, Everyone, Add someone. Your own chat: only Share. A group chat without the Copilot app: Everyone, Add agent, Add someone, Share.
    - A chat's people come from its members only, a 1:1's too (`Zn`: searchUsersByConversation; the worker's filter `l2`): with nothing typed every member, else those whose name, then whose address, has the query at the start or after a non-letter (`(?:^|\P{L})(query)`, case and accents ignored), at most 5. So "@c", "@co" and "@2" list OST Test 2 in a 1:1 with them (its address ends in ".com"), and "@ost" there lists only them, no one from the directory.
    - OST: Conversation gives ComposeBox `canAddAgent`, `canShareContact` and `externalChat` by these rules for a work account (a personal account's picker is unchanged), and a 1:1's bots come from its chat entitlements (`mention_chat_bots`). A list with no rows at all closes, as Teams' Autocomplete does.
  - OST's ComposeBox.checkMention follows these rules (`qml/mention_query.mjs`, shared with the status-note editor). `--mention-query-test` logs OST's steps for the same queries; `--mention-query-in=<chat>` and `--mention-queries=<q>|<q>` run it in a chat with other queries.

### Share someone's contact info (measured on winpc, 2026-11-07, "OST TEST 64")
- **Picker row.** It is always last: the contact-card icon (20) at 20.3, text at 59.7, 49.3 tall.
- **Dialog** (`chat-share-contact-popup`). 402 wide, radius 4, 16.7 padding.
  - Title "Share someone's contact info in the message" (14/20).
  - A tag picker at (16.7, 46.7): 368.7 × 33.3, #F5F5F5, radius 4, 12 in, a brand underline while focused, placeholder "Enter name". With a tag it is 38.7 tall.
  - The hint "They won't be @mentioned or notified" at 24.7.
  - Cancel and OK (96 × 31.3) at (177.3 / 281.3, picker bottom + 54). OK is disabled (#F0F0F0 / #BDBDBD) until someone is picked.
- **Results.**
  - A white list under the picker: 368.7 wide, radius 4, menu shadow.
  - Rows are 346.7 × 50, starting 4 in, 2 apart, with the active row #F5F5F5.
  - Each row has a 32 px avatar at (12, 9), the name 14/20 #424242 at (60, 6.5) and a second line 12/16 #616161 at 27.5, with the typed part bold.
- **Tags.** A white pill 25.3 tall holding a 24 px avatar, the name and a 12 px dismiss. Several people can be picked.
- **Wire format.** For each contact:
  - `<span title="ID card" type="(idcard)" class="animated-emoticon-20-idcard" itemscope="Share_Contact_Card">`;
  - inside it, an Emoji img with `itemid="idcard"`, Teams' fixed 64 px PNG as a `data:` src, `alt` "🪪";
  - then `<span itemtype="http://schema.skype.com/Mention" itemscope="Share_Contact_Card" itemid="N">{name}</span>`;
  - its mention has `mentionType` "share-contact".

  It never counts as mentioning that person. OST's "OST TEST 65" matched it byte for byte.
- **Rendering.** The contact-card-20 icon in brand #4F52B2, then the name as a mention (#4F52B2, opens the profile card).
- **Mention colour.** Received mentions are BrandForeground1 #4F52B2 (measured), not #5B5FC7.

### Channels (measured on winpc, 2026-11-07, OST Test Team > General)
- **The picker in a channel.**
  - "Suggestions" shows even with a query.
  - "@" alone offers only "Add agent to the channel" and "Share someone's contact info".
  - Typing matches the team ("OST Test Team", subtitle "Team") and the channel ("General", subtitle "Channel"). Both rows show the team's square picture (32, radius 4).
  - The typed part of a name is bold (700). "@cha" matches the current channel through the word "channel".
  - Only team members are suggested. "@Ran" found nobody, since Randy isn't in the team.
- **Wire format** (Teams 26304 as sent, read over CDP: "OST TEST 428", OST Test Team > OST test channel, 2026-12-01, TASK-0428).
  - The editor holds a team, channel or tag as one `<mention type="team|channel|tag" mri="…">` per word, with a pick's words inside one `<readonly class="skipProofing" itemtype="http://schema.skype.com/Mention" spellcheck="false">`. Teams' edit box shows them the same way.
  - Sent, each pick is one span inside that wrapper: `<readonly …><span itemtype="http://schema.skype.com/Mention" itemscope itemid="0">OST Test Team</span></readonly>&nbsp;`, with one mention entry per pick and `itemid` a string.
  - A channel mention has `mentionType` "channel", `mri` = the channel's thread id and `displayName` = the channel name. General's `mri` is the team's thread id.
  - A team mention has `mentionType` "team", `mri` = the team's thread id (the General channel's id) and `displayName` = the team name.
  - The older captures ("OST TEST 60" to "OST TEST 63") were read from Teams' IndexedDB copy, which drops the wrapper.
  - OST puts one link per word, each marked with its pick (`mention-{kind}:{id}#{pick}`), and sends a pick's words as one mention, as above.
- **Post highlight** (763654 `L`). The first match wins:
  - pinned: green, pin icon;
  - mentions you: orange, mention icon. Important or Urgent replace it when the message has them;
  - @Everyone from someone else: orange;
  - Important: red, "!" icon;
  - Urgent: red;
  - a channel mention: orange, channel icon, aria "Channel message";
  - a team mention: orange, team icon;
  - your own post: a brand #4F52B2 bar with no badge.
- **Highlight geometry.**
  - The bar is a 4 × 32 rect at (4, 16) in the card, rx 2. A reply's bar is 4 × 20 beside its avatar.
  - The badge (`channel-badge` and the like) is a 24 px circle centred on the card's right edge, 20 down, with shadow 0 0 2 / 0 2 4. It holds a white 16 px icon: Fluent's 20 px icon drawn with viewBox "2 2 16 16".
  - Orange is #DA3B01.

### Tags (measured on winpc, 2026-11-09, OST Test Team > General, "OST TEST 69")
- **Source.** The picker reads the team's tags from `GET {csa}/api/v1/teams/{teamThreadId}/tagCards?tagType=any` (chatsvcagg token): `tagCards[] {tagId, tagName, memberIds, memberCount, tagType, currentMemberIsPartOfTag}`.
- **Picker row.** After the team and channel rows, matched by a word of the tag's name. 47.3 tall like a person row: a 32 px circle #C5CBFA holding the Tag 20 icon in #444791, the name 14/20 with the typed part bold, and "1 person" / "N people" (12/16) under it. (The code's "Channel tag | # people" label did not show on this build.)
- **Compose.** The tag is one token per word in BrandForeground1, as for a team (Teams 26304, TASK-0428).
- **Wire format** (Teams-sent "OST TEST 69"; OST-sent "OST TEST 70" rendered the same):
  - the content keeps the editor's wrapper: `<readonly class="skipProofing" itemtype="http://schema.skype.com/Mention" spellcheck="false"><span itemtype="http://schema.skype.com/Mention" itemscope itemid="0">OST test tag</span></readonly>`. The service stores it without the wrapper;
  - its mention has `mentionType` "tag", `mri` = the `tagId` and `displayName` = the tag name.
- **Rendering.** A mention of a tag you are in (Teams' `currentUserTagIds`, from `currentMemberIsPartOfTag`) mentions you: the name in the mention-me orange bold, and the post gets the orange @ badge. Other tags render as ordinary mentions.
- **Activity.** Its feed item has `activityType` "mention" and `activitySubtype` "tag" (the `mention_tag` processor). The title is "{name} mentioned {tag}", the tag from `activityContext.tagname`. Only the Tag mentions filter shows it.

## 20. Keyboard shortcuts (504800, Windows class `P`; per-flag, all live on unless noted)
| key | command | key | command |
|---|---|---|---|
| E | Edit focused message | Ctrl+Enter | send (compose) / focus message content (list) |
| Del | Delete focused message | Shift+Enter | new line |
| P | Pin | Ctrl+Shift+X | expand/collapse formatting |
| S | Save | Alt+Shift+O | attach file |
| U | Mark as unread | Ctrl+K | insert link |
| F | Forward | Ctrl+B / I / U | bold / italic / underline |
| T | Open thread | Ctrl+Alt+X | strikethrough |
| R | Focus reactions bar | Ctrl+Shift+C / Ctrl+Shift+B | inline code / code block |
| Q | Reply with quote | Ctrl+Alt+4 | quote |
| Alt+Shift+R | Reply to message | Ctrl+Alt+1/2/3, Ctrl+Alt+P | Heading 1/2/3, Paragraph |
| Ctrl+Alt+R | React to last message | Ctrl+Shift+I | mark Important |
| Shift+Up/Down | multiselect previous/next in the keymap; did nothing on Teams 26304 (measured below) | Ctrl+Up | edit last message (`enableEditLastMessageShortcut`, unset) |
| Alt+T | thread list pane | Ctrl+Shift+7/8 | numbered/bulleted list (`enableComposeListShortcuts`, unset) |
| Ctrl+J | next unread thread | Alt+A | Copilot in compose |
| Shift+Esc | mark all as read | Alt+Shift+E | audio/video recorder |
| Ctrl+O | pop out conversation | Ctrl+Alt+= / Ctrl+Alt+- | insert / delete table row or column |

Menu items show the shortcut text; hover-bar buttons expose it through `aria-keyshortcuts` instead.

**Measured (TASK-0599: Teams web 2026-12-09 as OST Test 3, Teams desktop
26304 on testpc2 as OST Test 2 through WebView2 CDP).** The letter keys act
on the focused message (763654 `k`), each only where its menu item would
show: E edit in place (yours), Del delete (yours; Backspace too on macOS;
the focus stays, "Message deleted. Press enter to activate the undo button
section." is announced), P pin / unpin, S save / unsave (the toast "Your
item has been saved" with View, which opens Saved), U mark as unread ("Message
marked as unread" announced, the focus stays), F Forward (its dialog, not
while picking messages), T open thread (only with a reply chain, so a
threaded channel; nothing in a chat), R the first quick reaction, Q quote
into the message box (which takes the focus). Shift+F10 opens the
right-click menu (reaction strip on top, the focus on Like), placed on the
message. Shift+Up / Down did nothing on either client: no text selection
grew from a focused or a triple-clicked message, and in Forward ▸ Multiple
messages the list is a listbox where Up / Down move and Space picks.
Alt+Shift+R (ReplyToMessage; Alt+R on the web) quotes the chat's last
message, yours too, unless it was deleted or is a control message.

## 21. Services (chat service `{chatsvc}/v1/users/ME/conversations` unless noted; worker `inner_services_i`)
| action | GraphQL (client) | REST |
|---|---|---|
| send | `sendMessage` | `POST …/{conv}/messages` |
| edit | — | `PUT …/{conv}/messages/{id}` |
| delete / undo | `deleteMessage` / `undeleteMessage` | `DELETE …/messages/{id}?behavior=softDelete` / `DELETE …/messages/{id}/properties?name=deletetime` |
| react | `updateMessageEmotion` | `PUT`/`DELETE …/messages/{id}/properties?name=emotions` |
| who reacted | `messageAnnotations` | `GET v1/threads/{conv}/messages/{id}/annotations?filter=Type&value={key}` |
| save | `setReplyChainSaveState` | `PUT …/{conv}/rcmetadata/{rcId}` with body `{s, mid}` |
| mark unread | `markMessageAsUnread` | consumption horizon (`…/{conv}/properties?name=consumptionhorizon`) |
| forward | — | `POST …/{target}/messages/forward` |
| pin | `setPinnedItemsThreadProperty`, `chatPinUnpinPinbarMessage` | thread property |
| typing | `sendTypingIndicator` | `POST …/{conv}/messages` (`Control/Typing`) |
| read receipts | — | `GET v1/threads/{id}/consumptionhorizons` |
| drafts | `SaveMessageDraft`, `RemoveMessageDraft` | `v1/users/ME/drafts` |
| translate | translate mutation | middle tier `POST chats/{id}/messages/languages/{lang}` |

### 21a. When the chat service throttles (issue #671)
- Teams' HTTP layer retries a throttled request (429) after `max(Retry-After, nextDelay)`. Its `nextDelay` is `0.5·4^n + random·2^n` s, capped at 144 s (TASK-0728). A `Retry-After` over 300 s isn't retried at all (§ send pipeline, 6209). A chat being opened therefore waits and loads; it doesn't fail.
- OST holds every chat-service call behind one gate after a 429 (`client::chat_gate`, TASK-0728). Since issue #671:
  - **Cap:** the gate stays closed at most 144 s (`MAX_HOLD`). A longer `Retry-After`, such as the 180 s test2 got on 2026-12-15, is clipped, with a warning in the log.
  - **Loading through a throttle:** a chat's timeline page and its conversation read wait out a throttle and ask again (`retry_throttled`, Teams' HttpThrottleHandler: up to 30 s, three times).
  - **Failed load:** the pane keeps what it shows (a timeline kept from an earlier visit). It says why, and asks again by itself: as the gate opens (its wait and a second) after a throttle, otherwise after 5, 15 and 30 s, then every 60 s. **Retry** asks at once.
  - **Error text:** an error naming a URL shows its cause first (a throttle and its wait, a timeout, a refused connection, an HTTP status), then where it happened. The URL is shortened to its host and path, with conversation and person ids redacted (`19:…`, `8:orgid:…`).

## → TODO
- Check every number in §3, §11 and §15–16 against the live DOM once a chat
  with messages and a compose box is open on winpc. Nothing was mounted during
  this read.
- Pill and hover-toolbar emoji pixel sizes and colours (Griffel hashes in
  226455/348213 not resolved).
- Meeting started/ended cards and the meeting-object chiclet (318259
  meeting-object code), and the announcement card layout (598599).
- Fluent icon names for control rows (698714 re-exports).
- The schedule-send default time (332491 `w()` returns the next 08:00;
  not confirmed as the default).
- The discard-draft dialog strings (619123) and the final @mention result ordering.
- The compose box's maximum height. OST's grows with its text, so 91 KB of text pushes the "Message is too large to send." banner out of view. Teams' box stops growing and scrolls; its limit isn't measured yet.
- The roamed-draft conflict dialog's measurements (needs a tenant where `enableRoamMessageDraft` is on).

## OST status against this spec
- [ ] Message grouping: 5 minutes between consecutive messages; breaks on sender, control message, call recording, shared message, a message with replies (chat), and any date or "Last read" divider.
- [ ] Name only on the first message of a group and never on own messages; avatar only on the first message from others; persistent timestamp on the name line.
- [ ] Bubble colours, corner squaring by top/center/bottom position, 12px/2px gaps, and max widths per the §3 container breakpoints.
- [ ] Timestamp formats (Today hidden, Yesterday, weekday under 7 days, d/m, d/m/yy) and their tooltips.
- [ ] Date divider only on day change (none at the top in comfy); bold brand "Last read" divider; Jump to last read / New messages buttons.
- [ ] Edited label with "Edited {{editTime}}" tooltip; deleted tombstone with Undo; Sending/Failed states with Retry/Edit/Delete; IMPORTANT/URGENT labels.
- [ ] Read receipt icon only on the newest sent and newest seen own message; seen rule from consumption horizons; only for 2–20 members. (Seen only when every other member has a horizon: TASK-0405.)
- [ ] Typing indicator text forms, 22 s timeout, sending throttled to once per 20 s, hidden above 20 members and in channels.
- [ ] Every control-message template in §9, including the bold call duration and the missed-call rule.
- [ ] Channel post: subject, "Open N replies from …" summary (no singular), collapsed "Reply" compose, "Post in channel".
- [ ] Hover bar: 4 default reactions (from user preference), More reactions, divider, contextual Edit / Reply with quote / Reply in thread, More options.
- [ ] Right-click menu with the reaction strip, keeping the hover-bar actions; native menu when text is selected.
- [ ] ··· menu in registry order; hover-bar actions removed; first 3 secondary items by usage; Translation submenu in chats; Report this message; More actions submenu.
- [ ] Edit and Delete with no time limit; Delete with no confirmation plus Undo; Edit hidden for Urgent messages.
- [ ] Pin/Unpin "for everyone", Save/Unsave, Mark as unread, Copy link (text vs title), Forward (image limit, multiselect split), Share to Outlook, Immersive Reader, Read by N of M.
- [ ] Reactions: pills ordered with own first, toggling, a 20-per-user limit, "+N" overflow counted in people, who-reacted hover list, add-reaction button.
- [ ] Reaction REST calls (`properties?name=emotions` PUT/DELETE) and the annotations fetch.
- [ ] Simplified compose: single-line side toolbar vs multiline bottom toolbar; button order Format, Emoji/GIF/Stickers, Attach, Loop, +, Send.
- [ ] Formatting bar groups and order; overflow taken from the end into "More options".
- [ ] "+" flyout items; fun picker tabs.
- [x] Write with Copilot (2026-11-16, TASK-0164): the button for licensed users, the popover's states, Rewrite / Proofread / Adjust / Custom over AugLoop with Teams' signals, the answers' pager and Replace. The thumbs only mark the answer (Teams opens Microsoft's OCV form).
- [x] Attach menu (2026-11-13): the popover, the cloud file picker, the compose card, and the send in chats and channels, all as Teams. OST TEST 119 and 121 store the same records as Teams' 120 and 118. 2026-11-16 (TASK-0130): the suggestion rows, the card's Link settings (OST TEST 173 stores Teams' 172 record), the same popover in a post's thread view, the picker's command bar (New folder with colours, Upload, List / Compact List / Tiles) and shared-folder marks; People sorted by OneDrive's collaborators. Not yet: Media's layout menu, compact toggle, zoom and date headings; People's own shared files; the Create a folder toast.
- [x] A file in a message (2026-11-13): Teams' card with the location and preview, Share (Share this file from the default link), and the ··· menu (Open in Browser, Download, Share, Copy link, Favorite / Unfavorite with Teams' toasts and Undo). Opening the file shows Teams' viewer: the header with Close and ···, and OneDrive's embedded text view. Office files show as PDF pages, not Office for the web.
- [ ] Delivery options (Urgent disabled above 20 members), schedule send on right-click of Send, Enter behaviour and setting, hint text.
- [x] Pre-send checks (2026-11-16): Teams' list, order, words and DefaultBanner, measured on winpc (§18). Loop, pasted pictures, Nearby, Teams for life and the new-chat form's checks are not in OST.
- [x] Drafts (2026-11-16): kept with their formatting; roamed with Teams' protocol behind enableRoamMessageDraft, which is off for this tenant (§18), so Teams and OST can't exchange drafts here yet.
- [ ] @mention rules: Everyone limits (channel, team and tag mentions done).
- [ ] Message and compose keyboard shortcuts in §20. (Compose: Ctrl+K, Ctrl+Alt+1/2/3/4/P, caret formatting, Markdown, `:` emoji, slash commands and Alt+Shift+E as §17a, TASK-0617/0618.)
