pragma ComponentBehavior: Bound
// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// A Threads-layout channel's threads pane beside it (Teams', measured on
// winpc 2026-11-10): 360 wide, a 0.67 px line on its left, 61 tall headers.
// - The list (Open threads): "Threads" (14/600, 25 in) and Close (57.7 from
//   the right); a row per thread with replies, newest reply first, 82.5
//   tall and 2 in: the first message's author (32, 24 in, 10 down), its
//   text (14 NeutralForeground2, 70 in, 8 down) with the newest reply's
//   time (12, 14 from the right), "{who}: {newest reply}" (14 #616161, 26
//   down), then the repliers (20 in a 24 slot, 50.5 down) and "{N}
//   replies" (12), with the followed mark (14, brand) at the end.
// - A thread: "Threads" (Go to thread list, 20 in) › the first message
//   (14/600, 100 in), then Follow / Unfollow thread, More (Mark as unread,
//   Copy link, Jump to original message, Open thread in new window) and
//   Close, 32 apart and 16.7 from the right; the thread as a chat (its
//   first message, "{N} replies", the replies) and the "Send to:" compose.
Rectangle {
    id: threadsPane
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property string channelId: ""
    property string rootId: ""
    property string title: ""
    property string teamId: ""
    property string teamName: ""
    property string myName: ""
    /// The channel's conversation (its threads and time stamps).
    property Item host: null
    /// Threads with replies, newest reply first (only a Threads channel
    /// has them: a chat or posts channel opens without working them out).
    readonly property var threads: {
        if (!host || !host.threadsLayout) return []
        return host.threadStarters(host.messages).filter(t => t.thread_replies > 0)
            .sort((a, b) => (b.thread_last || "").localeCompare(a.thread_last || ""))
    }
    readonly property var rootMessage: messageById(threadsPane.rootId)
    /// A message of the channel by id, or null.
    function messageById(id) { return host ? host.messages.find(m => m.id === id) || null : null }
    signal closed()
    /// The thread's bots' actions, agents' meetings and pictures, handled
    /// as the conversation's.
    signal suggestedAction(var message, var action)
    signal agentMeeting(string op, var message, var entry, var command)
    signal openImageViewer(var images, int index, var message)
    signal jumpTo(string id)
    signal popOut(string rootId)
    /// A link Copilot's pane opened (its Sources).
    signal openLink(string url)
    // Open Copilot in a thread's header (Teams' CopilotFromChannelsL2Header,
    // TASK-0260; measured on winpc 2026-11-23): before More, Follow moving
    // one place left. Open, the thread takes the conversation's place (a
    // 61 tall header across: Back at 20.7, "Thread: {first message}"
    // 14/600 at 68.7, then Follow, Close Copilot and More, 32 apart and 16
    // from the right) with Copilot's pane (CopilotPane) at its right under
    // that header; closing Copilot puts the thread back in this pane.
    readonly property bool copilotAvailable: { try { return !!JSON.parse(Backends.chat.composeCopilotJson || "{}").channel } catch (e) { return false } }
    property bool copilotOpen: false
    onRootIdChanged: copilotOpen = false
    onChannelIdChanged: copilotOpen = false
    onCopilotAvailableChanged: if (!copilotAvailable) copilotOpen = false
    /// The thread as Copilot's pane names it: the team's thread, the
    /// channel, the thread's first message, the team's group.
    readonly property var copilotRequest: {
        if (!copilotOpen || !rootId) return null
        const teams = Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []
        const t = teams.find(t => t.id === threadsPane.teamId) || teams.find(t => (t.channels || []).some(c => c.id === threadsPane.channelId)) || {}
        return { kind: "channel", thread: { teamId: t.thread_id || "", channelId: threadsPane.channelId, replyChainId: threadsPane.rootId, groupId: t.id || threadsPane.teamId, tenantId: Backends.core.tenantId() } }
    }
    color: threadsPane.th.surface
    // The header's 32 px icon buttons (the conversation header's).
    component PaneAction: Rectangle {
        id: pa
        property alias icon: paIcon.name
        property color iconColor: threadsPane.th.textStrong
        signal clicked()
        width: 32; height: 32; radius: threadsPane.th.radius
        anchors.verticalCenter: parent.verticalCenter
        color: paHover.hovered ? threadsPane.th.hover : "transparent"
        HoverHandler { id: paHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: pa.clicked() }
        FluentIcon { id: paIcon; anchors.centerIn: parent; size: 20; color: threadsPane.th.onFill(pa, pa.iconColor) }
        Accessible.role: Accessible.Button
    }
    readonly property string threadKey: rootId ? channelId + ";messageid=" + rootId : ""
    // The backend keeps the thread loaded and live while the pane shows it.
    property string openedChannel: ""
    property string openedRoot: ""
    onThreadKeyChanged: {
        if (openedRoot) Backends.chat.closeThreadWindow(openedChannel, openedRoot)
        openedChannel = channelId; openedRoot = rootId
        threadLastReadAfter = 0
        if (rootId) {
            Backends.chat.openThreadWindow(channelId, rootId)
            // Opening it, Teams keeps "Last read" where it was, clears a
            // Mark as unread bookmark (chb 0) and reads to the newest
            // reply (ch) if it wasn't already.
            const t = threads.find(t => t.id === rootId)
            if (t) {
                const after = t.thread_bookmark > 0 ? t.thread_bookmark : (t.thread_read_to || 0)
                if (t.thread_unread > 0) threadLastReadAfter = after
                if (t.thread_bookmark > 0) Backends.chat.setThreadRead(rootId, "clear", "")
                if (t.thread_last_id && Number(t.thread_last_id) > (t.thread_read_to || 0)) Backends.chat.setThreadRead(rootId, "read", t.thread_last_id)
            }
        }
    }
    Component.onDestruction: if (openedRoot) Backends.chat.closeThreadWindow(openedChannel, openedRoot)
    /// A suggested action's text in the open thread's reply box (once the
    /// thread's compose is there).
    function applySuggestion(action) { pendingSuggestion = action; suggestionTimer.restart() }
    property var pendingSuggestion: null
    /// The open thread's "Last read" (the reply it was read to).
    property real threadLastReadAfter: 0
    function threadForTest() { return thread }
    function copilotForTest() { return copilot }
    Timer {
        id: suggestionTimer; interval: 150; repeat: true
        property int tries: 0
        onTriggered: {
            if (threadsPane.thread && threadsPane.thread.visible && threadsPane.thread.composeReady()) { stop(); tries = 0; threadsPane.thread.applySuggestion(threadsPane.pendingSuggestion); threadsPane.pendingSuggestion = null }
            else if (++tries > 40) { stop(); tries = 0 }
        }
    }
    function openThread(id) {
        const m = messageById(id)
        title = m ? (m.text || "").split("\n")[0] : ""
        rootId = id
    }
    Rectangle { z: 3; visible: !threadsPane.copilotOpen; width: threadsPane.th.tableBorder; height: parent.height; color: threadsPane.th.pick("#E0E0E0", "#3D3D3D", "#000000") }

    // The thread's conversation, made the first time a thread opens (a
    // Conversation is thousands of objects; TASK-0484).
    readonly property var thread: threadLoader.item
    Loader {
        id: threadLoader
        readonly property bool wanted: !!threadsPane.rootId
        property bool made: false
        onWantedChanged: if (wanted) made = true
        visible: wanted
        active: made || wanted
        anchors.fill: parent
        anchors.leftMargin: threadsPane.copilotOpen ? 0 : 0.67
        anchors.rightMargin: threadsPane.copilotOpen ? copilot.width : 0
        sourceComponent: Component {
            Conversation {
                id: thread
                anchors.fill: parent
                threadLastReadAfter: threadsPane.threadLastReadAfter
                pane: true
                threadPane: true
                paneTitle: ""
                chatName: threadsPane.title
                chatId: threadsPane.threadKey
                threadRoot: threadsPane.rootId
                threadChannel: threadsPane.channelId
                isGroup: true
                teamId: threadsPane.teamId; teamName: threadsPane.teamName
                myName: threadsPane.myName
                messages: {
                    const all = Backends.chat.threadWindowsJson ? JSON.parse(Backends.chat.threadWindowsJson) : {}
                    return all[threadsPane.threadKey] || []
                }
                onClosePane: threadsPane.closed()
                onSuggestedAction: (m, a) => threadsPane.suggestedAction(m, a)
                onAgentMeeting: (op, m, e, c) => threadsPane.agentMeeting(op, m, e, c)
                onOpenImageViewer: (l, i, m) => threadsPane.openImageViewer(l, i, m)
                onReact: (id, key, on) => Backends.chat.toggleReaction(id, key, on)
                onDeleteMessage: id => Backends.chat.deleteMessage(id)
                onEditMessage: (id, text) => Backends.chat.editMessage(id, text)
                // Ask Copilot in the thread (Teams' channel L2: the thread's
                // Copilot opens with the prompt, openThreadsCopilot).
                askCopilotHere: threadsPane.copilotAvailable && !!threadsPane.rootId
                onAskCopilotElsewhere: m => threadsPane.askCopilot(m, thread.askableTextFor(m))
            }
        }
    }
    property var copilotAsk: null
    function askCopilot(m, text) {
        if (!text || !copilotAvailable || !rootId) return
        const prompt = qsTr("Search for more context and explain this in more detail")
        const brief = text.split(/\s+/).filter(w => w).length <= 3 && text.length <= 40
        const teams = Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []
        const t = teams.find(t => t.id === threadsPane.teamId) || teams.find(t => (t.channels || []).some(c => c.id === threadsPane.channelId)) || {}
        copilotAsk = { id: Date.now(), promptText: brief ? prompt + " \"" + text + "\"" : prompt, text: text, chatId: threadsPane.channelId,
                       channel: { channelId: threadsPane.channelId, teamId: t.thread_id || "", groupId: t.id || threadsPane.teamId, replyChainId: threadsPane.rootId, tenantId: Backends.core.tenantId() } }
        copilotOpen = true
        console.info("COPILOT ask on thread message", m.id)
    }

    // The header (over the conversation's own).
    Rectangle {
        z: 2
        x: 0.67; width: parent.width - 0.67; height: threadsPane.th.headerHeight
        color: threadsPane.th.surface
        // The list's.
        Text {
            visible: !threadsPane.rootId
            x: 25 - 0.67; anchors.verticalCenter: parent.verticalCenter
            text: qsTr("Threads")
            font.family: threadsPane.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: threadsPane.th.text
            Accessible.role: Accessible.Heading
        }
        PaneAction {
            visible: !threadsPane.rootId
            x: parent.width - 57.7 + 0.67; icon: "dismiss-20"; Accessible.name: qsTr("Close threads")
            onClicked: threadsPane.closed()
        }
        // A thread's.
        Item {
            id: threadHead
            visible: !!threadsPane.rootId
            anchors.fill: parent
            readonly property bool following: !!threadsPane.rootMessage && threadsPane.rootMessage.following === true
            // (Copilot open: Back and "Thread: …" in the breadcrumb's place.)
            PaneAction {
                visible: threadsPane.copilotOpen
                x: 20 - 0.67; height: 31.3
                icon: "arrow-left-20"; Accessible.name: qsTr("Back")
                onClicked: threadsPane.copilotOpen = false
            }
            Text {
                visible: threadsPane.copilotOpen
                x: 68.7 - 0.67; anchors.verticalCenter: parent.verticalCenter
                width: followButton.x - x - 12; elide: Text.ElideRight
                textFormat: Text.PlainText
                text: qsTr("Thread: %1").arg(threadsPane.title)
                font.family: threadsPane.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: threadsPane.th.text
                Accessible.role: Accessible.Heading
            }
            Text {
                visible: !threadsPane.copilotOpen
                x: 20 - 0.67; anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Threads")
                font.family: threadsPane.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: threadsPane.th.text
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: threadsPane.rootId = "" }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Go to thread list")
            }
            FluentIcon { visible: !threadsPane.copilotOpen; x: 80 - 0.67; anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-16"; size: 16; color: threadsPane.th.text }
            Text {
                visible: !threadsPane.copilotOpen
                x: 100 - 0.67; anchors.verticalCenter: parent.verticalCenter
                width: followButton.x - x - 12; elide: Text.ElideRight
                textFormat: Text.PlainText
                text: threadsPane.title
                font.family: threadsPane.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: threadsPane.th.text
            }
            PaneAction {
                id: followButton
                x: threadsPane.copilotOpen ? parent.width - 112 : parent.width - (threadsPane.copilotAvailable ? 144.7 : 112.7) + 0.67; height: 31.3
                icon: threadHead.following ? "chat-multiple-minus-20" : "chat-multiple-20"
                Accessible.name: threadHead.following ? qsTr("Unfollow thread") : qsTr("Follow thread")
                onClicked: Backends.chat.setThreadFollowing(threadsPane.rootId, !threadHead.following)
                ToolTip.visible: followHover.hovered; ToolTip.delay: 500
                ToolTip.text: Accessible.name
                HoverHandler { id: followHover }
            }
            PaneAction {
                id: copilotButton
                visible: threadsPane.copilotAvailable
                x: threadsPane.copilotOpen ? parent.width - 80 : parent.width - 112.7 + 0.67; height: 31.3
                icon: threadsPane.copilotOpen ? "copilot-filled-48" : "ai-copilot"
                iconColor: threadsPane.copilotOpen ? threadsPane.th.brand : threadsPane.th.textStrong
                Accessible.name: threadsPane.copilotOpen ? qsTr("Close Copilot") : qsTr("Open Copilot")
                onClicked: { threadsPane.copilotOpen = !threadsPane.copilotOpen; console.info("COPILOT thread pane", threadsPane.copilotOpen) }
                ToolTip.visible: copilotHover.hovered; ToolTip.delay: 500
                ToolTip.text: Accessible.name + " (Alt+C)"
                HoverHandler { id: copilotHover }
            }
            Shortcut { sequence: "Alt+C"; enabled: threadsPane.visible && threadsPane.copilotAvailable && !!threadsPane.rootId; onActivated: copilotButton.clicked() }
            PaneAction {
                id: threadMore
                x: threadsPane.copilotOpen ? parent.width - 48 : parent.width - 80.7 + 0.67; height: 31.3
                icon: "more-horizontal-20"
                iconColor: threadMenu.opened ? threadsPane.th.brand : threadsPane.th.textStrong
                Accessible.name: qsTr("More thread options")
                onClicked: threadMenu.open()
                MenuPopup {
                    id: threadMenu
                    x: parent.width - width; y: parent.height + 4
                    items: [
                        { key: "unread", label: qsTr("Mark as unread"), icon: "glasses-off-20" },
                        { key: "link", label: qsTr("Copy link"), icon: "link-20" },
                        { key: "jump", label: qsTr("Jump to original message"), icon: "arrow-enter-20" },
                        { key: "window", label: qsTr("Open thread in new window"), icon: "window-new-20" }
                    ]
                    onPicked: i => {
                        const k = items[i].key, m = threadsPane.rootMessage
                        const t = threadsPane.threads.find(t => t.id === threadsPane.rootId)
                        if (k === "unread") { if (t && t.thread_last_id) Backends.chat.setThreadRead(threadsPane.rootId, "unread", t.thread_last_id) }
                        else if (k === "link" && m) Backends.chat.copyMessageLink(JSON.stringify({ id: m.id, sender: m.sender || "", text: m.text || "", root_id: m.id }), JSON.stringify({ team_id: threadsPane.teamId, team_name: threadsPane.teamName, channel_name: threadsPane.host ? threadsPane.host.chatName : "" }))
                        else if (k === "jump") threadsPane.jumpTo(threadsPane.rootId)
                        else if (k === "window") threadsPane.popOut(threadsPane.rootId)
                    }
                }
            }
            PaneAction {
                visible: !threadsPane.copilotOpen
                x: parent.width - 48.7 + 0.67; height: 31.3
                icon: "dismiss-20"; Accessible.name: qsTr("Close threads")
                onClicked: threadsPane.closed()
            }
        }
        Rectangle { visible: threadsPane.copilotOpen; anchors.bottom: parent.bottom; width: parent.width; height: threadsPane.th.tableBorder; color: threadsPane.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF") }
    }
    CopilotPane {
        id: copilot
        z: 1
        open: threadsPane.copilotOpen && !!threadsPane.rootId
        request: threadsPane.copilotRequest
        ask: threadsPane.copilotAsk
        x: parent.width - width; y: threadsPane.th.headerHeight
        width: open ? 360 : 0; height: parent.height - y
        onClosed: threadsPane.copilotOpen = false
        onOpenLink: url => threadsPane.openLink(url)
    }

    // The list.
    ListView {
        id: list
        visible: !threadsPane.rootId
        x: 2; y: threadsPane.th.headerHeight + 4
        width: parent.width - 4; height: parent.height - y
        clip: true
        model: threadsPane.threads
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        delegate: Rectangle {
            id: row
            required property var modelData
            width: list.width; height: 82.5; radius: 4
            color: rowHover.hovered ? threadsPane.th.menuHover : "transparent"
            readonly property var repliers: {
                const seen = {}, out = []
                for (const r of (modelData.thread_repliers || []).slice().reverse()) {
                    const k = r.mri || r.name
                    if (seen[k]) continue
                    seen[k] = true; out.push(r)
                }
                return out.slice(0, 3)
            }
            Avatar { x: 22; y: 10; size: 32; name: row.modelData.sender || ""; photoId: row.modelData.sender_mri || "" }
            Text {
                x: 68; y: 8; width: stamp.x - x - 8; height: 20
                verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight
                textFormat: Text.PlainText
                text: (row.modelData.text || "").split("\n")[0]
                font.family: threadsPane.th.font; font.pixelSize: 14; color: threadsPane.th.onFill(row, threadsPane.th.textStrong)
            }
            Text {
                id: stamp
                anchors.right: parent.right; anchors.rightMargin: 12; y: 10; height: 16
                verticalAlignment: Text.AlignVCenter
                textFormat: Text.PlainText
                text: threadsPane.host ? threadsPane.host.stamp(row.modelData.thread_last) : ""
                font.family: threadsPane.th.font; font.pixelSize: 12; color: threadsPane.th.onFill(row, threadsPane.th.textStrong)
            }
            Text {
                x: 68; y: 26; width: parent.width - x - 12; height: 20
                verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight
                textFormat: Text.PlainText
                text: (row.modelData.thread_last_mine ? qsTr("You") : row.modelData.thread_last_sender || "") + ": " + (row.modelData.thread_last_text || "").replace(/\n/g, " ")
                font.family: threadsPane.th.font; font.pixelSize: 14; color: threadsPane.th.onFill(row, threadsPane.th.textSecondary)
            }
            Row {
                x: 68; y: 50.5; height: 24
                spacing: 7
                Row {
                    Repeater {
                        model: row.repliers
                        Item {
                            required property var modelData
                            width: 24; height: 24
                            Avatar { anchors.centerIn: parent; size: 20; name: parent.modelData.name || ""; photoId: parent.modelData.mri || "" }
                        }
                    }
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    textFormat: Text.PlainText
                    text: row.modelData.thread_replies + (row.modelData.thread_replies === 1 ? " reply" : " replies")
                    font.family: threadsPane.th.font; font.pixelSize: 12; color: threadsPane.th.onFill(row, threadsPane.th.textStrong)
                }
            }
            FluentIcon {
                visible: row.modelData.following === true
                anchors.right: parent.right; anchors.rightMargin: 12
                y: 55.3; name: "chat-multiple-checkmark-20-filled"; size: 14; color: threadsPane.th.onFill(row, threadsPane.th.brand)
            }
            HoverHandler { id: rowHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: threadsPane.openThread(row.modelData.id) }
            Accessible.role: Accessible.ListItem
            Accessible.name: (row.modelData.text || "") + ", " + qsTr("%n replies", "", row.modelData.thread_replies) + (row.modelData.following === true ? ", " + qsTr("Followed", "simpleCollab:k4vha2p5n") : "")
        }
    }
}
