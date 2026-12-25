---
id: TASK-1059
title: >-
  Search: a channel card's Copy link and Open in new window work, and a
  meeting's Chat button is named Chat
status: Done
assignee:
  - '@ci'
created_date: '2026-12-24T04:02:00Z'
updated_date: '2026-12-24T04:05:00Z'
labels:
  - desktop
  - search
dependencies: []
references:
  - desktop/qml/SearchView.qml
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Two of Search's result cards (SearchView.qml) read their data through parent chains that land on the wrong object:
- A channel card's hover actions, Copy link and Open chat in new window, read `parent.parent.parent.parent.c`, which is the row's Loader and not the card. Both throw TypeError (Cannot read property 'thread' of undefined) and do nothing.
- A meeting card's Chat/Edit button has `Accessible.name: parent.chat ? …`, where `parent` is the button's Row and not the button. A screen reader hears "Edit <subject>" on a button that shows Chat.

Found while binding SearchView's components (TASK-0782) and confirmed in a QML test on main's SearchView on 2026-12-24 UTC.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Copy link on a channel card copies that channel's link (thread, name and group id)
- [x] #2 Open chat in new window on a channel card opens that channel
- [x] #3 A meeting card's button that shows Chat is named Chat with participants and the subject; one that shows Edit is named Edit and the subject
- [x] #4 A QML test covers all three and is red on the code before the change
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A channel card's Copy link and Open chat in new window read the card's channel (channelCardItem.c) instead of `parent.parent.parent.parent.c`, which was the row's Loader: both threw a TypeError and did nothing. A meeting card's Chat/Edit button names itself from its own `chat` (hcFill12.chat) instead of its Row's, so a screen reader hears "Chat with participants" on the Chat button.

Test: tst_search_view_rows (test_channel_card_actions: the copied link and the opened channel; test_meeting_chat_button). On the old code both fail (copyText is never called, with "Cannot read property 'thread' of undefined"; the name is "Edit Plan review").
<!-- SECTION:FINAL_SUMMARY:END -->
