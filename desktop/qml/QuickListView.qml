// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import com.ost.desktop

// Quick views ▸ Followed threads and Saved, as Teams desktop lays them out
// (measured on winpc 2026-11-09): a 380 px list beside the conversation's
// place.
// - The title (16/22 bold) at 32, 19; the filter pills (12/16, 23.3 tall,
//   4 apart) 69.5 down: Unread, Channels, Chats (Followed threads) or
//   Channels, Chats (Saved).
// - Rows are Teams' message-slice-cards (TASK-0405, Teams web 2026-11-30):
//   the list 101 down, its first card 2 under that, cards 16 in and 348
//   wide with no gap; the place's picture (36, 14 down: a channel's team,
//   radius 4; a 1:1 chat's person; a group chat's merged picture) at 32
//   and, 48 after it:
//   - Followed threads: the channel (14/20) and "· N replies" (12/16
//     #424242), the time at the right (12, #424242); the root post's line
//     (12/16 #424242: its subject, else its preview; a deleted post's or a
//     channel meeting's after Teams' 16 px delete / calendar glyph, 6
//     before the text; an unread thread's channel and root line bold
//     (700) with a 4 px #242424 dot 22 in, its bottom on the root line's top;
//     TASK-0272); then the newest reply: its writer's 20 px picture,
//     "Name: text" (14/20, up to two lines).
//   - Saved: the chat or channel (14/20) and the time; then the writer's
//     picture and "Name: text" (14/20, up to two lines; a 1:1 chat's
//     message from the other person without them, Teams' DIRECT_MESSAGE).
//   The time is Teams' slice time (Theme.sliceStamp: today's time, else
//   month/day). On hover, and on the row with the keyboard while the list
//   has focus (the first one when it opens), Unsave this message or
//   Unfollow thread and More options take the time's place.
// - Until something is picked: Teams' picture (192, centred in the rest)
//   and "When you select a thread, it'll show up here" / "When you select a
//   saved item, it'll show up here." (16 bold) 212 under its top.
// Picking a row opens its chat or channel beside the list; a channel's
// post opens as Teams' single-thread view there (Main's PostThread,
// TASK-0265). With that view's Copilot open the list takes the chat list's
// place (`compact`, measured on winpc 2026-11-24): 320 wide, "Return to
// list" (32 x 31.3, 20 in, 14.3 down) before the title (at 64) and a line
// under the header (4 in, 60 down).
// Reminders (Teams' REMINDERS slice over 48:reminders; measured on Teams
// on the web 2026-11-27): the pills Due / Upcoming / Completed (any
// together; none picked shows all). A chat message's row: the sender's
// picture (36, round) at 32, 14 down; their name (14/20) 12 down and the
// message (14/20, up to two lines) 34 down at 80; 4 under it the due chip.
// A channel message's row is a Followed threads row (TASK-0380, Teams web
// 2026-11-27): the team's picture (36, radius 4) and the channel (14/20,
// 12 down); a reply's post (its subject, else its preview; 12/16 #424242)
// 33 down; then the sender's 20 px picture and "Name: text" (up to two
// lines) 34 down, 56 under a post line; 5.3 under it the chip. The chip
// (20 tall, radius 4, the 16 px icon 4 in, 12/600 text 24 in: the time
// today or month/day else, "Due …" once due, "Completed"): due in brand
// tint (brandBackground2, brandStroke2 edge), upcoming in a neutral
// outline (#E0E0E0 edge, #616161), completed in green with a checkmark;
// rows end 15 under the chip;
// on hover Mark as completed (a circle check) and More options (Edit
// reminder ▸, Remove reminder, Save / Unsave this message, Go to
// conversation, Open in new window, each with its icon; Teams desktop
// 26304, 2026-11-27) at the end, 10 down;
// "You have no new reminders." with none.
Rectangle {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// "followed", "saved" or "reminders".
    property string kind: "followed"
    property var items: []
    property bool loaded: false
    property string selectedKey: ""
    property string chip: ""
    signal openItem(var item)
    /// A reminder's More options ▸ Open in new window: its chat, or its
    /// post's conversation, in a window of its own.
    signal openInWindow(var item)
    property bool compact: false
    readonly property real paneWidth: compact ? 320 : 380
    signal backRequested()
    readonly property bool followed: kind === "followed"
    readonly property bool reminders: kind === "reminders"
    /// The Reminders pills turned on.
    property var pills: []
    readonly property var reminderItems: { try { return JSON.parse(Backends.chat.remindersJson || "[]") } catch (e) { return [] } }
    function reminderState(r) { return r.completed > 0 ? "completed" : r.is_due ? "due" : "upcoming" }
    function dueLabel(r) {
        if (r.completed > 0) return qsTr("Completed")
        const d = new Date(r.due)
        const t = d.toDateString() === new Date().toDateString() ? root.th.time(d) : (d.getMonth() + 1) + "/" + d.getDate()
        return r.is_due ? qsTr("Due %1").arg(t) : t
    }
    readonly property var teams: Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []
    // (Teams drops a thread whose conversation it doesn't know — its slice
    // item needs one — so a followed thread of a channel you're no longer
    // in, or one that was deleted, isn't listed.)
    readonly property var shown: reminders ? reminderItems.filter(r => !pills.length || pills.indexOf(reminderState(r)) >= 0) : items.filter(i => (!chip
        || (chip === "unread" ? i.unread : chip === "channels" ? i.channel : !i.channel))
        && (!followed || !i.channel || !teams.length || !!channelOf(i.thread_id)))
    color: root.th.surface
    // Up / Down / Home / End through the rows, as Teams' (ListKeys).
    property alias enterToOpen: keys.enterToOpen
    ListKeys {
        id: keys
        owner: root
        view: list
        items: root.shown
        keyOf: i => root.key(i)
        onOpen: item => { root.selectedKey = root.key(item); root.openItem(item) }
    }
    Keys.onPressed: e => keys.handle(e, root.selectedKey)
    function keysForTest() { return keys }

    // (kind, not followed: kind's change handler runs before followed
    // is updated.)
    function load() {
        if (kind === "reminders") { Backends.chat.loadReminders(); return }
        Backends.chat.channelAction(kind === "followed" ? "quick-followed" : "quick-saved", "", "", "")
    }
    onVisibleChanged: if (visible) { selectedKey = ""; load(); forceActiveFocus() }
    onKindChanged: { items = []; loaded = false; chip = ""; pills = []; selectedKey = ""; if (visible) load() }
    Connections {
        target: Backends.chat
        function onChannelActionResultChanged() {
            const r = JSON.parse(Backends.chat.channelActionResult || "{}")
            if (r.op === (root.kind === "followed" ? "quick-followed" : "quick-saved")) { root.loaded = true; root.items = r.ok ? r.data || [] : [] }
            else if ((r.op === "quick-unsave" && !root.followed) || (r.op === "quick-unfollow" && root.followed)) root.load()
        }
    }
    function key(i) { return i.thread_id + "|" + (followed ? i.reply_chain : i.message_id) }
    // A reminder's ··· ▸ Edit reminder presets (as the message menu's).
    ReminderPresets { id: presets }
    // A channel's name and its team (picture) from the team list.
    function channelOf(id) {
        for (const t of teams) { const c = (t.channels || []).find(c => c.id === id); if (c) return { team: t, name: c.general ? qsTr("General") : c.name } }
        return null
    }
    /// The chat list's chats (names, pictures, presence).
    property var chats: []
    function chatOf(id) { return (root.chats || []).find(c => c.id === id) || null }
    function isMeeting(id) { const c = chatOf(id); return !!c && !!c.meeting || (id || "").indexOf("19:meeting_") === 0 }
    // A 1:1 chat (Teams' DIRECT_MESSAGE card).
    function direct(i) { if (i.channel) return false; const c = chatOf(i.thread_id); return c ? !!c.peerMri && c.isGroup !== true : (i.thread_id || "").endsWith("@unq.gbl.spaces") }
    // The card's place: the channel, the chat's name (a 1:1 chat's is the
    // person's), else the record's topic or sender.
    function titleOf(i) {
        if (i.channel) { const c = channelOf(i.thread_id); return c ? c.name : i.topic }
        const chat = chatOf(i.thread_id)
        return chat && chat.name ? chat.name : i.topic || (direct(i) ? i.sender : "")
    }
    // Teams' slice time: today's time, else month/day (Theme.sliceStamp).
    function stamp(t) { return root.th.sliceStamp(t) }

    Rectangle {
        id: pane
        width: root.paneWidth; height: parent.height
        color: root.th.surface
        Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: root.th.dividerSoft }
        Rectangle {
            id: backButton
            visible: root.compact
            x: 20; y: 14.3; width: 32; height: 31.3; radius: 4
            color: backHover.hovered ? root.th.hover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "arrow-left-20"; size: 20; color: root.th.onFill(backButton, backHover.hovered ? root.th.brand : root.th.textStrong) }
            HoverHandler { id: backHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.backRequested() }
            ToolTip.visible: backHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Return to list")
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Return to list")
        }
        Rectangle { visible: root.compact; x: 4; y: 60; width: parent.width - 4; height: root.th.tableBorder; color: root.th.divider }
        Text {
            x: root.compact ? 64 : 32; y: 19
            text: root.followed ? qsTr("Followed threads") : root.reminders ? qsTr("Reminders") : qsTr("Saved")
            font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold
            lineHeight: 22; lineHeightMode: Text.FixedHeight
            color: root.th.text
        }
        Row {
            x: 32; y: 69.5
            spacing: 4
            Repeater {
                model: root.followed ? [{ key: "unread", label: qsTr("Unread") }, { key: "channels", label: qsTr("Channels") }, { key: "chats", label: qsTr("Chats") }]
                    : root.reminders ? [{ key: "due", label: qsTr("Due") }, { key: "upcoming", label: qsTr("Upcoming") }, { key: "completed", label: qsTr("Completed") }]
                    : [{ key: "channels", label: qsTr("Channels") }, { key: "chats", label: qsTr("Chats") }]
                delegate: Rectangle {
                    id: qchip
                    required property var modelData
                    readonly property bool on: root.reminders ? root.pills.indexOf(modelData.key) >= 0 : root.chip === modelData.key
                    height: 23.3; radius: height / 2
                    width: chipText.implicitWidth + 16
                    color: on ? root.th.hc(root.th.brandTint, root.th.hcHighlight) : (qch.hovered ? root.th.rowHover : "transparent")
                    border.color: on ? root.th.brand : root.th.stroke; border.width: 0.67
                    HoverHandler { id: qch; cursorShape: Qt.PointingHandCursor }
                    TapHandler {
                        onTapped: {
                            if (!root.reminders) { root.chip = qchip.on ? "" : qchip.modelData.key; return }
                            const p = root.pills.filter(k => k !== qchip.modelData.key)
                            root.pills = qchip.on ? p : p.concat([qchip.modelData.key])
                        }
                    }
                    Text { id: chipText; anchors.centerIn: parent; textFormat: Text.PlainText; text: qchip.modelData.label; font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(qchip, qchip.on ? root.th.brand : root.th.textStrong) }
                    Accessible.role: Accessible.CheckBox
                    Accessible.name: modelData.label
                    Accessible.checked: on
                }
            }
        }
        ListView {
            id: list
            // (Teams' list starts 101 down and its first card 2 under that;
            // the rows below are its cards, their offsets the card's.)
            y: 101 + 2
            width: parent.width - 1; height: parent.height - y
            clip: true
            // (No rows while the list is hidden: its delegates held ~1,600
            // objects at idle, TASK-0492.)
            model: root.visible ? root.shown : []
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            delegate: Item {
                id: row
                required property var modelData
                required property int index
                readonly property bool sel: root.selectedKey === root.key(modelData)
                readonly property var ch: modelData.channel ? root.channelOf(modelData.thread_id) : null
                readonly property real bodyY: root.followed ? 54 : 32
                // Teams' layout of a chat's card (its gridLayoutType): a 1:1
                // chat's (DIRECT_MESSAGE) shows the person, and someone
                // else's message there has no "Name: ".
                readonly property bool dm: root.direct(modelData)
                readonly property var chat: root.chatOf(modelData.thread_id)
                readonly property bool meetingChat: !modelData.channel && !dm && root.isMeeting(modelData.thread_id)
                // Teams shows the actions on hover and on the row the
                // keyboard is on while the list has focus (its focused
                // row: the first one when the view opens).
                readonly property bool actions: rh.hovered || rowMenu.opened
                    || root.activeFocus && (keys.focusKey ? keys.focusKey === root.key(modelData) : index === 0)
                readonly property bool rem: root.reminders
                // A channel message's reminder: laid out as a Followed
                // threads row (the channel, a reply's post, the sender line).
                readonly property bool remCh: rem && !!modelData.channel
                readonly property bool remPost: remCh && !!modelData.reply_chain && modelData.reply_chain !== modelData.message_id
                    && !!(modelData.parent_subject || modelData.parent_preview)
                // The message text's top, and the due chip's under it (Teams
                // web 2026-11-27: 4 under a chat's text, 5.3 under a channel
                // message's line, which the 20 px picture makes taller).
                readonly property real remTextY: remPost ? 56 : 34
                readonly property real chipY: remTextY + (remCh ? body.lineCount * 20 + 5.3 : Math.max(1, remText.lineCount) * 20 + 4)
                function toggle() {
                    if (root.followed) Backends.chat.channelAction("quick-unfollow", "", "", JSON.stringify({ thread: row.modelData.thread_id, chain: row.modelData.reply_chain }))
                    else Backends.chat.channelAction("quick-unsave", "", "", JSON.stringify({ thread: row.modelData.thread_id, chain: row.modelData.reply_chain, message: row.modelData.message_id }))
                }
                width: list.width; height: rem ? chipY + 20 + 15 + 4 : bodyY + body.height + 15.3
                Rectangle {
                    id: hcFill1
                    x: 16; width: parent.width - 32; height: parent.height; radius: root.th.radius
                    color: row.sel ? root.th.selected : rh.hovered ? root.th.pane : "transparent"
                }
                Rectangle {
                    visible: keys.ringOn(row.modelData)
                    z: 2
                    x: 16; width: parent.width - 32; height: parent.height; radius: root.th.radius
                    color: "transparent"; border.width: 2; border.color: root.th.text
                }
                // Followed threads: an unread thread's 4 px dot left of the
                // picture (Teams' unread indicator).
                Rectangle {
                    objectName: "followedUnreadDot"
                    visible: root.followed && row.modelData.unread === true
                    x: 22; y: 30; width: 4; height: 4; radius: 2
                    color: root.th.onFill(hcFill1, root.th.text)
                }
                // The place's picture: a channel's team (square), a 1:1 chat's
                // person, a group chat's merged picture as the chat list
                // shows it (a meeting chat's glyph).
                Avatar {
                    objectName: "quickPlacePicture"
                    visible: !row.rem || row.remCh
                    x: 32; y: 14; size: 36; square: !!row.modelData.channel; squareRadius: 4
                    name: row.ch ? row.ch.team.name : (root.titleOf(row.modelData) || "?")
                    initialsText: row.ch ? (row.ch.team.name || "").split(/\s+/).filter(w => w).slice(0, 2).map(w => w[0]).join("").toUpperCase() : ""
                    photoId: row.ch ? "team:" + row.ch.team.id
                        : row.dm ? (row.chat && row.chat.peerMri ? row.chat.peerMri : "")
                        : !row.modelData.channel && !row.meetingChat ? "chat:" + row.modelData.thread_id : ""
                    group: !row.modelData.channel && !row.dm
                    meeting: row.meetingChat
                    presence: row.dm && row.chat ? row.chat.presence || "" : ""
                }
                Row {
                    visible: !row.rem || row.remCh
                    x: 80; y: 12; spacing: 6
                    Text { objectName: "quickPlace"; textFormat: Text.PlainText; text: root.titleOf(row.modelData); font.weight: root.followed && row.modelData.unread ? Font.Bold : Font.Normal; width: Math.min(implicitWidth, root.paneWidth - 190, root.paneWidth - 80 - 32 - 64 - (repliesLabel.visible ? repliesLabel.implicitWidth + 6 : 0)); elide: Text.ElideRight; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.onFill(hcFill1, root.th.text) }
                    Text {
                        id: repliesLabel
                        visible: root.followed
                        anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: "· " + row.modelData.replies + (row.modelData.replies === 1 ? " reply" : " replies")
                        font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(hcFill1, root.th.textStrong)
                    }
                }
                // The time (Theme.sliceStamp), where the actions go.
                Text {
                    objectName: "quickTime"
                    visible: !row.rem && !row.actions
                    anchors.right: parent.right; anchors.rightMargin: 32; y: 13
                    textFormat: Text.PlainText
                    text: root.stamp(row.modelData.time)
                    font.family: root.th.font; font.pixelSize: 12; lineHeight: 19; lineHeightMode: Text.FixedHeight; color: root.th.onFill(hcFill1, root.th.textStrong)
                }
                // The root post's line: its subject, else its preview, after
                // Teams' glyph for a deleted post or a channel meeting's.
                Item {
                    id: parentLine
                    objectName: "followedParentLine"
                    visible: root.followed || row.remPost
                    readonly property string iconName: row.modelData.parent_icon === "meeting" ? "calendar-20" : row.modelData.parent_icon === "deleted" ? "delete-20" : ""
                    readonly property string lineText: row.modelData.parent_subject || row.modelData.parent_preview || ""
                    readonly property Item iconItem: parentIcon
                    readonly property Item textItem: parentText
                    x: 80; y: 33; width: parent.width - 80 - 32; height: 16
                    FluentIcon {
                        id: parentIcon
                        visible: parentLine.iconName !== ""
                        size: 16; name: parentLine.iconName
                        color: root.th.onFill(hcFill1, root.th.textStrong)
                    }
                    Text {
                        id: parentText
                        x: parentIcon.visible ? 16 + 6 : 0; width: parent.width - x
                        textFormat: Text.PlainText
                        text: parentLine.lineText
                        elide: Text.ElideRight; maximumLineCount: 1
                        font.weight: root.followed && row.modelData.unread ? Font.Bold : Font.Normal
                        font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.onFill(hcFill1, root.th.textStrong)
                    }
                }
                Avatar { visible: (!row.rem || row.remCh) && !(row.dm && !row.rem && row.modelData.sender_mri !== Backends.core.userMri); x: 80; y: row.rem ? row.remTextY - 0.7 : row.bodyY + 1.3; size: 20; name: row.modelData.sender || "?"; photoId: row.modelData.sender_mri || "" }
                // A chat message's reminder: who wrote it, the message (up to
                // two lines) and the due chip.
                Avatar { visible: row.rem && !row.remCh; x: 32; y: 14; size: 36; name: row.modelData.sender || "?"; photoId: row.modelData.sender_mri || "" }
                Text {
                    visible: row.rem && !row.remCh
                    x: 80; y: 12; width: parent.width - 80 - 100
                    textFormat: Text.PlainText
                    text: row.modelData.sender || ""
                    elide: Text.ElideRight
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.onFill(hcFill1, root.th.text)
                }
                Text {
                    id: remText
                    visible: row.rem && !row.remCh
                    x: 80; y: 34; width: parent.width - 80 - 36
                    textFormat: Text.PlainText
                    text: row.modelData.preview || ""
                    wrapMode: Text.Wrap; elide: Text.ElideRight; maximumLineCount: 2
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.onFill(hcFill1, root.th.text)
                }
                // The due chip (Teams' Fluent badge): a due reminder's brand tint,
                // an upcoming one's neutral outline, a completed one's green
                // tint with a checkmark (Teams web 2026-11-27); icon 4 in,
                // text 24 in, 6 after it.
                Rectangle {
                    id: dueChip
                    readonly property string remState: row.rem ? root.reminderState(row.modelData) : ""
                    visible: row.rem
                    x: 80; y: row.chipY; height: 20; radius: 4
                    width: 24 + dueText.implicitWidth + 6
                    color: remState === "due" ? root.th.pick("#E8EBFA", "#3D3E78", "#000000")
                        : remState === "completed" ? root.th.pick("#F1FAF1", "#052505", "#000000")
                        : root.th.pick("#FFFFFF", "#292929", "#000000")
                    border.width: 1
                    border.color: root.th.highContrast ? root.th.text
                        : remState === "due" ? root.th.pick("#C5CBFA", "#444791", "#FFFFFF")
                        : remState === "completed" ? root.th.pick("#9FD89F", "#107C10", "#FFFFFF")
                        : root.th.divider
                    readonly property color ink: remState === "due" ? root.th.brandLink
                        : remState === "completed" ? root.th.pick("#0E700E", "#54B054", "#FFFFFF")
                        : root.th.textSecondary
                    FluentIcon { x: 4; anchors.verticalCenter: parent.verticalCenter; name: dueChip.remState === "completed" ? "checkmark-16" : "clock-alarm-16"; size: 16; color: root.th.onFill(dueChip, dueChip.ink) }
                    Text { id: dueText; x: 24; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: row.rem ? root.dueLabel(row.modelData) : ""; font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.onFill(dueChip, dueChip.ink) }
                }
                Row {
                    visible: row.rem && rh.hovered
                    x: parent.width - 16 - 8 - width; y: 10; spacing: 8
                    Rectangle {
                        id: hcFillDone
                        visible: row.rem && !(row.modelData.completed > 0)
                        width: 24; height: 24; radius: 4
                        color: doneHover.hovered ? root.th.menuHover : "transparent"
                        FluentIcon { anchors.centerIn: parent; name: doneHover.hovered ? "checkmark-circle-20-filled" : "checkmark-circle-20"; size: 20; color: root.th.onFill(hcFillDone, root.th.text) }
                        HoverHandler { id: doneHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: Backends.chat.completeReminder(row.modelData.thread_id, row.modelData.message_id, row.modelData.reply_chain || "") }
                        ToolTip.visible: doneHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Mark as completed")
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Mark as completed")
                    }
                    Rectangle {
                        id: hcFillRemMore
                        width: 24; height: 24; radius: 4
                        color: remMoreHover.hovered ? root.th.menuHover : "transparent"
                        FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: root.th.onFill(hcFillRemMore, root.th.text) }
                        HoverHandler { id: remMoreHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler {
                            onTapped: {
                                const t = presets.times(new Date())
                                remMenu.times = t
                                // (Teams desktop 26304, OST Test 2, 2026-11-27:
                                // with icons; Save or Unsave this message as
                                // the message is; Open in new window last.)
                                remMenu.items = [{ key: "edit", label: qsTr("Edit reminder"), icon: "edit-20", submenu: presets.submenu(t, false) },
                                                 { key: "remove", label: qsTr("Remove reminder"), icon: "delete-20" },
                                                 row.modelData.saved
                                                     ? { key: "unsave", label: qsTr("Unsave this message"), icon: "bookmark-20" }
                                                     : { key: "save", label: qsTr("Save this message"), icon: "bookmark-20" },
                                                 { key: "open", label: qsTr("Go to conversation"), icon: "chat-20" },
                                                 { key: "window", label: qsTr("Open in new window"), icon: "window-new-20" }]
                                remMenu.open()
                            }
                        }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("More options")
                        MenuPopup {
                            id: remMenu
                            property var times: null
                            // End-aligned under the button.
                            x: parent.width - width; y: parent.height + 2
                            chevronSize: 20; chevronMargin: 5.6
                            labelInset: 32
                            submenuMinWidth: 162
                            onPicked: i => {
                                const m = row.modelData, k = items[i].key
                                if (k === "remove") Backends.chat.removeReminderAt(m.thread_id, m.message_id, m.reply_chain || "")
                                else if (k === "save" || k === "unsave") Backends.chat.setSavedAt(m.thread_id, m.message_id, m.reply_chain || "", k === "save")
                                else if (k === "open") { root.selectedKey = root.key(m); root.openItem(m) }
                                else if (k === "window") root.openInWindow(m)
                            }
                            onSubPicked: (i, j) => {
                                const m = row.modelData, k = items[i].submenu[j].key, t = remMenu.times
                                const at = presets.at(k, t)
                                if (at) Backends.chat.setReminderAt(m.thread_id, m.message_id, m.reply_chain || "", at.getTime())
                                else if (k === "custom") { remCustom.item = m; remCustom.open() }
                            }
                        }
                    }
                }
                Text {
                    id: body
                    visible: !row.rem || row.remCh
                    x: 80; y: row.rem ? row.remTextY : row.bodyY + 2; width: parent.width - 80 - (row.rem ? 36 : 52)
                    // The writer's picture sits at the start of the first line
                    // (the name 28 in, as in Teams web 2026-11-27).
                    text: row.dm && !row.rem && row.modelData.sender_mri !== Backends.core.userMri ? root.th.esc(row.modelData.preview)
                        : "<span>&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;</span>" + root.th.esc(row.modelData.sender) + ": " + root.th.esc(row.modelData.preview)
                    textFormat: Text.StyledText
                    wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: root.th.onFill(hcFill1, root.th.text)
                }
                // On hover (and the focused row): Unsave this message or
                // Unfollow thread, and More options.
                Row {
                    visible: !row.rem && row.actions
                    x: root.paneWidth - 88; y: 10; spacing: 8
                    Rectangle {
                        id: hcFill2
                        width: 24; height: 23.3; radius: 4
                        color: actHover.hovered ? root.th.menuHover : "transparent"
                        FluentIcon { anchors.centerIn: parent; name: root.followed ? "followed-threads-20" : "bookmark-20-filled"; size: 20; color: root.th.onFill(hcFill2, root.th.text) }
                        HoverHandler { id: actHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: row.toggle() }
                        Accessible.role: Accessible.Button
                        Accessible.name: root.followed ? qsTr("Unfollow thread") : qsTr("Unsave this message")
                    }
                    Rectangle {
                        id: hcFill3
                        width: 24; height: 23.3; radius: 4
                        color: moreHover.hovered ? root.th.menuHover : "transparent"
                        FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: root.th.onFill(hcFill3, root.th.text) }
                        HoverHandler { id: moreHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: rowMenu.openFor(hcFill3) }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("More options")
                        MenuPopup {
                            id: rowMenu
                            // End-aligned under the button (Teams' card menu).
                            alignEnd: true
                            items: [{ key: "open", label: root.followed ? qsTr("Go to thread") : qsTr("Go to message") }, { key: "toggle", label: root.followed ? qsTr("Unfollow thread") : qsTr("Unsave this message") }]
                            onPicked: i => items[i].key === "open" ? root.openItem(row.modelData) : row.toggle()
                        }
                    }
                }
                HoverHandler { id: rh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { keys.clicked(row.modelData); root.selectedKey = root.key(row.modelData); root.openItem(row.modelData) } }
                Accessible.role: Accessible.Button
                Accessible.name: row.rem ? (row.modelData.sender || "") + ": " + (row.modelData.preview || "") + ", " + root.dueLabel(row.modelData)
                    : root.titleOf(row.modelData) + ", " + (row.modelData.sender || "") + ": " + (row.modelData.preview || "")
            }
        }
        Text {
            visible: root.reminders && root.shown.length === 0
            x: 32; y: 120; width: parent.width - 64
            wrapMode: Text.Wrap
            text: qsTr("You have no new reminders.")
            font.family: root.th.font; font.pixelSize: 14; color: root.th.textSecondary
        }
    }
    CustomReminderDialog {
        id: remCustom
        property var item: null
        due: item && item.due > Date.now() ? new Date(item.due) : null
        onAdded: when => Backends.chat.setReminderAt(item.thread_id, item.message_id, item.reply_chain || "", when.getTime())
    }

    Item {
        id: hint
        visible: !root.selectedKey
        anchors { left: pane.right; right: parent.right; top: parent.top; bottom: parent.bottom }
        Image {
            x: (parent.width - 192) / 2; y: 220; width: 192; height: 192
            source: visible ? root.followed ? "../assets/illustrations/followed-threads.png" : root.reminders ? "../assets/illustrations/reminders.svg" : "../assets/illustrations/saved-items.png" : ""
            sourceSize: Qt.size(384, 384)
            fillMode: Image.PreserveAspectFit
        }
        Text {
            width: parent.width; y: 432; horizontalAlignment: Text.AlignHCenter
            text: root.followed ? qsTr("When you select a thread, it'll show up here") : root.reminders ? qsTr("When you select a reminder, it'll show up here.") : qsTr("When you select a saved item, it'll show up here.")
            font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold; lineHeight: 24; lineHeightMode: Text.FixedHeight
            color: root.th.text
        }
    }

    // Test hooks.
    function itemsForTest() { return root.items }
}
