// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import com.ost.desktop

// Quick views ▸ Mentions, as Teams lays it out (its Activities_Mentions
// slice; message-slice-card rows measured on Teams web as ost-test1,
// 2026-11-30, the same client as Teams desktop 26304): a 380 px list of
// the messages that @mention you, from your 48:mentions stream, with
// Unread / Channels / Chats filters.
// - The title (16 bold) at 32, 19; the pills 69 down; rows from 101.
// - A row is Teams' card (16 in, 348 wide, radius 4; 12 above and below
//   its text): the place's picture (36) at 32, 14 down: a 1:1 chat's
//   person (with presence), a group chat's merged picture, a channel's
//   team (square). At 80, 12 down, the place (14/20; 700 while unread):
//   the person, the chat's name or the channel. 22 down the message
//   (14/20, up to two lines; your name bold in Teams' mention colour): a
//   1:1 chat's as it is, elsewhere after the sender's 20 px picture and
//   "Name: ". The time (12/19 #424242, Theme.sliceStamp: today's time,
//   else month/day) at the right, 13 down.
// - Unread: a 4 px #242424 dot 22 in, 30 down, and the place bold.
// - On hover, or on the row the keyboard is on while the list has focus
//   (Teams focuses the first row when the view opens), Save this message /
//   Unsave this message and More options (Mark as read / Mark as unread,
//   Go to conversation) take the time's place, 292 and 324 in, 10 down.
// - Picking a row opens its chat and marks the mention read (its
//   48:mentions record and its Activity record, as Teams does); opening
//   the view doesn't.
// - Teams leaves out mentions from conversations it doesn't know (a
//   channel of a team that was deleted or that you left).
// - Until one is picked, Teams' picture (192) and "When you select an
//   @mention, it'll show up here" (16 bold).
Rectangle {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// The Activity feed's items: its mention records are where Teams keeps
    /// a mention's read state in step, and they stand in for the mentions
    /// until 48:mentions is read (or for an account that has none).
    property var items: []
    /// The mentions read from 48:mentions (quick_views::MentionItem rows).
    property var records: []
    property bool loaded: false
    /// The chat list's chats (pictures, names, presence) and your teams.
    property var chats: []
    property var teams: []
    property string myName: ""
    property string selectedId: ""
    signal openMention(var item)
    property string chip: ""
    // An Activity mention as a Mentions row (before 48:mentions is read).
    function fromActivity(a) {
        return { id: a.id, record_id: "", activity_id: a.id, thread_id: a.thread_id || "", message_id: a.message_id || "",
                 reply_chain: "", topic: a.context || "", channel: (a.thread_id || "").endsWith("@thread.tacv2"),
                 sender: a.actor_name || "", sender_mri: a.actor_mri || "", preview: a.preview || "",
                 time: a.time, unread: !!a.unread, saved: false }
    }
    // A conversation Teams knows: any chat, a channel of one of your teams.
    function known(m) { return !m.channel || !teams.length || !!channelOf(m.thread_id) }
    readonly property var mentions: loaded
        ? records.map(r => Object.assign({ id: r.record_id }, r)).filter(m => known(m))
        : items.filter(i => i.kind === "mention").map(a => fromActivity(a)).filter(m => known(m))
    readonly property var shown: mentions.filter(m => !chip
        || (chip === "unread" ? m.unread
            : chip === "channels" ? m.channel
            : !m.channel))
    readonly property real paneWidth: 380
    color: root.th.surface

    // (A personal account's mentions stay the Activity feed's: its
    // 48:mentions stream wasn't checked.)
    function load() { if (Backends.core.signedIn && !Backends.core.personalAccount) Backends.chat.channelAction("quick-mentions", "", "", "") }
    Connections {
        target: Backends.core
        function onSignedInChanged() { if (Backends.core.signedIn) root.load() }
    }
    Connections {
        target: Backends.chat
        function onChannelActionResultChanged() {
            const r = JSON.parse(Backends.chat.channelActionResult || "{}")
            if (r.op === "quick-mentions" && r.ok) { root.records = r.data || []; root.loaded = true }
        }
        function onQuickViewsVersionChanged() { root.load() }
    }
    Connections {
        target: Backends.chat
        function onActivityJsonChanged() { reload.restart() }
    }
    // (A new mention also lands in the Activity feed; read the stream again
    // once that settles.)
    Timer { id: reload; interval: 1500; onTriggered: root.load() }
    Component.onCompleted: load()

    // The Activity record of the same mention (Teams' read coherence).
    function activityFor(m) {
        const a = (items || []).find(i => i.kind === "mention" && i.thread_id === m.thread_id && i.message_id === m.message_id)
        return a ? a.id : (m.activity_id || "")
    }
    /// Mark a mention read or unread: here at once, then where Teams keeps it.
    function setRead(m, read) {
        if (m.record_id) {
            root.records = root.records.map(r => r.record_id === m.record_id ? Object.assign({}, r, { unread: !read }) : r)
            const act = activityFor(m)
            if (read && act) Backends.chat.markActivityItemRead(act)
            // (Both records always: the feed's copy here may be out of date
            // after a Mark as unread, and markActivityItemRead skips an item
            // it has as read.)
            Backends.chat.channelAction("quick-mention-read", "", "", JSON.stringify({ record: m.record_id, activity: act, read: read }))
        } else if (read && m.activity_id) Backends.chat.markActivityItemRead(m.activity_id)
    }
    function pick(m) { selectedId = m.id; if (m.unread) setRead(m, true); openMention(m) }

    // Up / Down / Home / End through the mentions, as Teams' (ListKeys).
    property alias enterToOpen: keys.enterToOpen
    ListKeys {
        id: keys
        owner: root
        view: list
        items: root.shown
        onOpen: item => root.pick(item)
    }
    Keys.onPressed: e => keys.handle(e, root.selectedId)
    function keysForTest() { return keys }
    onVisibleChanged: if (visible) { keys.focusKey = ""; forceActiveFocus() }

    function stamp(t) { return root.th.sliceStamp(t) }
    // Your name, bold in Teams' mention colour.
    function highlighted(text) {
        const t = root.th.esc(text), n = root.th.esc(root.myName)
        if (!n) return t
        return t.split(n).join("<b><font color=\"" + root.th.mentionMe + "\">" + n + "</font></b>")
    }
    function chatOf(id) { return (root.chats || []).find(c => c.id === id) || null }
    function channelOf(id) {
        for (const t of root.teams || []) { const c = (t.channels || []).find(c => c.id === id); if (c) return { team: t, name: c.general ? qsTr("General") : c.name } }
        return null
    }
    // Teams' layout of a card (its gridLayoutType): a 1:1 chat's message
    // (DIRECT_MESSAGE) has no "Name: " and shows the person; a group
    // chat's or a channel's does.
    function direct(m) { const c = chatOf(m.thread_id); return !m.channel && (c ? !!c.peerMri && c.isGroup !== true : (m.thread_id || "").endsWith("@unq.gbl.spaces")) }
    function placeOf(m) {
        if (m.channel) { const ch = channelOf(m.thread_id); return ch ? ch.name : (m.topic || "") }
        const c = chatOf(m.thread_id)
        if (direct(m)) return m.sender || (c ? c.name : "")
        return c && c.name ? c.name : (m.topic || "")
    }
    function isMeeting(id) { const c = chatOf(id); return !!c && !!c.meeting || (id || "").indexOf("19:meeting_") === 0 }

    Rectangle {
        id: pane
        width: root.paneWidth; height: parent.height
        color: root.th.surface
        Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: root.th.dividerSoft }

        Text {
            x: 32; y: 19
            text: qsTr("Mentions")
            font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold
            color: root.th.text
        }
        Row {
            x: 32; y: 69
            spacing: 4
            Repeater {
                model: [{ key: "unread", label: qsTr("Unread") }, { key: "channels", label: qsTr("Channels") }, { key: "chats", label: qsTr("Chats") }]
                delegate: Rectangle {
                    id: mchip
                    required property var modelData
                    readonly property bool on: root.chip === modelData.key
                    height: 24; radius: 12
                    width: chipText.implicitWidth + 16
                    color: on ? root.th.hc(root.th.brandTint, root.th.hcHighlight) : (mch.hovered ? root.th.rowHover : "transparent")
                    border.color: on ? root.th.brand : root.th.stroke
                    HoverHandler { id: mch; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.chip = mchip.on ? "" : mchip.modelData.key }
                    Text {
                        id: chipText
                        anchors.centerIn: parent
                        textFormat: Text.PlainText
                        text: mchip.modelData.label
                        font.family: root.th.font; font.pixelSize: root.th.small
                        color: root.th.onFill(mchip, mchip.on ? root.th.brand : root.th.textStrong)
                    }
                    Accessible.role: Accessible.CheckBox
                    Accessible.name: modelData.label
                    Accessible.checked: on
                }
            }
        }

        ListView {
            id: list
            objectName: "mentionsList"
            y: 101
            width: parent.width - 1; height: parent.height - y
            clip: true
            // (No rows while the view is hidden: they are made when it shows,
            // TASK-0492.)
            model: root.visible ? root.shown : []
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            // (Teams' first card sits 2 under the list's top.)
            header: Item { width: 1; height: 2 }
            delegate: Item {
                id: row
                required property var modelData
                required property int index
                readonly property bool sel: root.selectedId === modelData.id
                readonly property bool dm: root.direct(modelData)
                readonly property var chat: root.chatOf(modelData.thread_id)
                readonly property var ch: modelData.channel ? root.channelOf(modelData.thread_id) : null
                // Teams shows the actions on hover and on the row the
                // keyboard is on (its focused row; the first one at first).
                readonly property bool actions: rh.hovered || rowMenu.opened
                    || root.activeFocus && (keys.focusKey ? keys.focusKey === modelData.id : index === 0)
                objectName: "mentionRow"
                width: list.width
                height: 46 + Math.max(1, preview.lineCount) * 20 + (!dm && preview.lineCount > 1 ? 1.3 : 0)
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
                Rectangle {
                    objectName: "mentionUnreadDot"
                    visible: row.modelData.unread === true
                    x: 22; y: 30; width: 4; height: 4; radius: 2
                    color: root.th.onFill(hcFill1, root.th.textStrong)
                }
                Avatar {
                    objectName: "mentionPlacePicture"
                    x: 32; y: 14
                    size: 36
                    readonly property bool meetingChat: !row.modelData.channel && !row.dm && root.isMeeting(row.modelData.thread_id)
                    name: row.ch ? row.ch.team.name : row.dm ? (row.modelData.sender || "?") : (root.placeOf(row.modelData) || "?")
                    square: !!row.modelData.channel; squareRadius: 4
                    initialsText: row.ch ? (row.ch.team.name || "").split(/\s+/).filter(w => w).slice(0, 2).map(w => w[0]).join("").toUpperCase() : ""
                    photoId: row.ch ? "team:" + row.ch.team.id
                        : row.dm ? (row.modelData.sender_mri || (row.chat ? row.chat.peerMri || "" : ""))
                        : !row.modelData.channel && !meetingChat ? "chat:" + row.modelData.thread_id : ""
                    group: !row.modelData.channel && !row.dm
                    meeting: meetingChat
                    presence: row.dm && row.chat ? row.chat.presence || "" : ""
                }
                Text {
                    objectName: "mentionPlace"
                    x: 80; y: 12
                    width: (row.actions ? 292 : root.paneWidth - 32 - stampText.implicitWidth) - 80
                    textFormat: Text.PlainText
                    text: root.placeOf(row.modelData)
                    elide: Text.ElideRight
                    font.family: root.th.font; font.pixelSize: 14; font.weight: row.modelData.unread ? Font.Bold : Font.Normal
                    lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: root.th.onFill(hcFill1, root.th.text)
                }
                Text {
                    id: stampText
                    objectName: "mentionTime"
                    visible: !row.actions
                    anchors.right: parent.right; anchors.rightMargin: 32; y: 13
                    textFormat: Text.PlainText
                    text: root.stamp(row.modelData.time)
                    font.family: root.th.font; font.pixelSize: 12; lineHeight: 19; lineHeightMode: Text.FixedHeight
                    color: root.th.onFill(hcFill1, root.th.textStrong)
                }
                // The sender's picture before "Name: " (not in a 1:1 chat).
                Avatar {
                    visible: !row.dm
                    x: 80; y: 33.3; size: 20
                    name: row.modelData.sender || "?"; photoId: row.modelData.sender_mri || ""
                }
                Text {
                    id: preview
                    objectName: "mentionPreview"
                    x: 80; y: 34; width: root.paneWidth - 80 - 32
                    text: (row.dm ? "" : "<span>&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;</span>" + root.th.esc(row.modelData.sender) + ": ")
                        + root.highlighted(row.modelData.preview)
                    textFormat: Text.StyledText
                    wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: root.th.onFill(hcFill1, root.th.text)
                }
                Row {
                    visible: row.actions
                    x: 292; y: 10; spacing: 8
                    Rectangle {
                        id: hcFill2
                        objectName: "mentionSave"
                        // (Only a 48:mentions row knows whether it's saved:
                        // an Activity row, before that stream is read or for
                        // a personal account, has no Save, keeping its place.)
                        readonly property bool can: !!row.modelData.record_id
                        opacity: can ? 1 : 0; enabled: can
                        width: 24; height: 24; radius: 4
                        color: saveHover.hovered ? root.th.menuHover : "transparent"
                        FluentIcon { anchors.centerIn: parent; name: row.modelData.saved ? "bookmark-20-filled" : "bookmark-20"; size: 20; color: root.th.onFill(hcFill2, root.th.text) }
                        HoverHandler { id: saveHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.toggleSaved(row.modelData) }
                        ToolTip.visible: saveHover.hovered; ToolTip.delay: 500
                        ToolTip.text: row.modelData.saved ? qsTr("Unsave this message") : qsTr("Save this message")
                        Accessible.role: Accessible.Button
                        Accessible.name: ToolTip.text
                    }
                    Rectangle {
                        id: hcFill3
                        objectName: "mentionMore"
                        width: 24; height: 24; radius: 4
                        color: moreHover.hovered || rowMenu.opened ? root.th.menuHover : "transparent"
                        FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: root.th.onFill(hcFill3, rowMenu.opened ? root.th.brand : root.th.text) }
                        HoverHandler { id: moreHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: { rowMenu.items = root.menuItems(row.modelData); rowMenu.openFor(hcFill3) } }
                        ToolTip.visible: moreHover.hovered && !rowMenu.opened; ToolTip.delay: 500; ToolTip.text: qsTr("More options")
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("More options")
                        MenuPopup {
                            id: rowMenu
                            // End-aligned under the button (Teams' card menu).
                            alignEnd: true
                            labelInset: 32
                            onPicked: i => {
                                const k = items[i].key, m = row.modelData
                                if (k === "read" || k === "unread") root.setRead(m, k === "read")
                                else if (k === "open") root.pick(m)
                            }
                        }
                    }
                }
                HoverHandler { id: rh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { keys.clicked(row.modelData); root.pick(row.modelData) } }
                Accessible.role: Accessible.Button
                Accessible.name: (row.modelData.unread ? qsTr("Unread") + ", " : "") + root.placeOf(row.modelData) + ", "
                    + qsTr("%1 mentioned you: %2").arg(row.modelData.sender || qsTr("Someone")).arg(row.modelData.preview) + ", " + root.stamp(row.modelData.time)
            }
            Text {
                visible: root.shown.length === 0
                x: 32; y: 8
                // Teams' Mentions view empty states (its chats/channels filters' own).
                text: root.chip === "channels" ? qsTr("No new channel mentions") : root.chip === "chats" ? qsTr("No new chat mentions") : qsTr("No new @mentions", "simpleCollab:ka6crawig")
                font.family: root.th.font; font.pixelSize: root.th.base
                color: root.th.textSecondary
            }
        }
    }
    // More options on a card (Teams web 2026-11-30): Mark as unread or
    // Mark as read, Go to conversation, each with its icon.
    // (An Activity row can only be marked read: no Mark as unread there.)
    function menuItems(m) {
        const out = []
        if (m.unread) out.push({ key: "read", label: qsTr("Mark as read"), icon: "glasses-20" })
        else if (m.record_id) out.push({ key: "unread", label: qsTr("Mark as unread"), icon: "glasses-off-20" })
        out.push({ key: "open", label: qsTr("Go to conversation"), icon: "chat-20" })
        return out
    }
    // Save this message / Unsave this message (the message's own save, as
    // the message menu's), shown at once.
    function toggleSaved(m) {
        const now = !m.saved
        root.records = root.records.map(r => r.record_id === m.record_id ? Object.assign({}, r, { saved: now }) : r)
        Backends.chat.setSavedAt(m.thread_id, m.message_id, m.reply_chain || "", now)
    }

    Item {
        id: hint
        visible: !root.selectedId
        anchors { left: pane.right; right: parent.right; top: parent.top; bottom: parent.bottom }
        Image {
            x: (parent.width - 192) / 2; y: 220; width: 192; height: 192
            source: visible ? "../assets/illustrations/mentions.png" : ""
            sourceSize: Qt.size(384, 384)
            fillMode: Image.PreserveAspectFit
        }
        Text {
            width: parent.width; y: 432; horizontalAlignment: Text.AlignHCenter
            text: qsTr("When you select an @mention, it'll show up here")
            font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold; lineHeight: 24; lineHeightMode: Text.FixedHeight
            color: root.th.text
        }
    }
}
