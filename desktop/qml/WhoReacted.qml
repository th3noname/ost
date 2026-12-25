// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Teams' who-reacted list (diverse-reaction-user-list-popover, measured on
// winpc): a Fluent MenuPopover centred under the pill, 4.3 below it, 198
// wide for short names (min 138, rows at most 290), radius 4, shadow 8,
// padding 4 / 0 / 8.
// - The reaction's name as its header: 12 px light, NeutralForeground3,
//   padding 8 / 16 (32 tall).
// - The list (padding 4, at most 236 tall, scrolling): 32 px rows 2 apart,
//   radius 4, padding 6 / 6 / 6 / 12; a 20 px avatar, the name (14 px,
//   NeutralForeground2) at 38; the emoji at the end when the pill mixes skin
//   tones. Newest first.
// - A row opens a 1:1 chat ("Chat with {name}"); Delete or Backspace on your
//   own row removes your reaction.
// Hovering opens it after 300 ms; right-clicking opens it with focus.
Popup {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property string messageId
    // One pill's reaction, or null for the overflow list ("More reactions"),
    // which lists everyone hidden behind "+N" with their emoji.
    property var reaction: null
    property var overflowUsers: []
    signal removeMine(string messageId, string key)
    // A busy message lists only some of who reacted: the rest are paged in
    // from the service while the list is open (Teams' Unlimited Reactions,
    // 763654 `xt`: fetched first, then the ones the message lists).
    property var fetched: []
    property string fetchedFor: ""
    // (Keyed by the count too: a change to the pill fetches it again; agy
    // on #359.)
    readonly property string listFor: reaction ? messageId + "\n" + reaction.key + "\n" + reaction.count : ""
    readonly property bool partial: !!reaction && reaction.count > reaction.users.length
    readonly property var users: {
        if (!reaction) return overflowUsers
        if (!fetched.length || fetchedFor !== listFor) return reaction.users
        const known = Array.from(reaction.users)
        const out = fetched.map(f => known.find(k => k.mri === f.mri) || f)
        for (const k of known) if (!out.some(u => u.mri === k.mri)) out.push(k)
        return out
    }
    /// Asks its host for the whole list (chatBackend.loadReactionUsers),
    /// which answers with usersLoaded.
    signal usersWanted(string messageId, string key)
    function usersLoaded(id, key, json) {
        if (root.reaction && id === root.messageId && key === root.reaction.key) { root.fetched = JSON.parse(json); root.fetchedFor = root.listFor; root.incompleteFor = "" }
    }
    // The list couldn't be had in full (chatBackend.reactionUsersIncomplete:
    // the first page failed, or a later one after usersLoaded gave the
    // people before it). Teams shows nothing then: its list stays empty
    // while it asks for the page again (763654 `xt` keeps hasNext after an
    // error and the pill's `dt` lists only once it's false). OST keeps
    // whom it has and says the list isn't everyone, rather than look as if
    // fewer people reacted; opening it again asks again.
    property string incompleteFor: ""
    readonly property bool incomplete: !!reaction && incompleteFor === listFor
    function usersIncomplete(id, key) {
        if (root.reaction && id === root.messageId && key === root.reaction.key) root.incompleteFor = root.listFor
    }
    readonly property bool diverse: reaction ? reaction.variants.length > 1 : true
    // The overflow list can remove our own reactions (a Dismiss16 button at
    // the row's end, the emoji 14.7 before it; measured).
    /// Whether your reactions can be taken off here (Teams' canReact).
    property bool canRemove: true
    readonly property bool removable: !reaction && canRemove
    readonly property string title: reaction ? Backends.core.emoticonName(reaction.key) : qsTr("More reactions")
    // Rows size to the longest name, within Fluent's limits.
    property real nameWidth: 0
    width: Math.min(290, Math.max(189.7, 38 + nameWidth + 4 + (diverse ? 26 : 0) + 15.7)) + 8 + 1.3
    height: 4.7 + 32 + listH + noteH + 8 + 0.7
    readonly property real listH: Math.min(236, 8 + users.length * 32 + Math.max(0, users.length - 1) * 2)
    readonly property real noteH: incomplete ? note.implicitHeight + 8 : 0
    padding: 0
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    background: FluentSurface { depth: 8; radius: 4; color: root.th.surface }
    readonly property bool hovered: surfaceHover.hovered
    onUsersChanged: {
        let w = 0
        for (const u of users) { metrics.text = u.name; w = Math.max(w, metrics.advanceWidth) }
        nameWidth = w
    }
    onOpened: {
        if (focus) list.forceActiveFocus()
        if (partial && (fetchedFor !== listFor || incomplete)) usersWanted(messageId, reaction.key)
    }
    TextMetrics { id: metrics; font.family: root.th.font; font.pixelSize: root.th.base }
    HoverHandler { id: surfaceHover }

    Text {
        x: 16.7; y: 12.7; height: 16; verticalAlignment: Text.AlignVCenter
        textFormat: Text.PlainText
        text: root.title
        font.family: root.th.font; font.pixelSize: root.th.small; font.weight: Font.Light
        color: root.th.textSecondary
    }
    ListView {
        id: list
        x: 4.7; y: 40.7
        width: root.width - 9.4; height: root.listH - 8
        clip: true
        spacing: 2
        boundsBehavior: Flickable.StopAtBounds
        model: root.users
        keyNavigationEnabled: true
        currentIndex: 0
        delegate: Rectangle {
            id: row
            required property var modelData
            required property int index
            readonly property bool own: modelData.me
            width: list.width; height: 32; radius: 4
            color: rowHover.hovered || (list.activeFocus && ListView.isCurrentItem) ? root.th.menuHover : root.th.surface
            Avatar { x: 12; y: 6; size: 20; name: row.modelData.name; photoId: row.modelData.mri }
            Text {
                x: 38; y: 6; height: 20; verticalAlignment: Text.AlignVCenter
                width: row.width - 38 - 6 - (root.diverse ? 26 : 0) - (root.removable ? 30.7 : 0)
                elide: Text.ElideRight
                textFormat: Text.PlainText
                text: row.modelData.name
                font.family: root.th.font; font.pixelSize: root.th.base
                color: root.th.onFill(row, rowHover.hovered ? root.th.text : root.th.textStrong)
            }
            Emoticon {
                visible: root.diverse
                x: row.width - 6 - 20 - (root.removable ? 30.7 : 0); y: 6; key: row.modelData.key; named: "small"; size: 20
            }
            Item {
                visible: root.removable && row.own
                x: row.width - 6 - 16; y: 8; width: 16; height: 16
                FluentIcon { anchors.centerIn: parent; name: "dismiss-16"; size: 16; color: root.th.onFill(row, removeHover.hovered ? root.th.text : root.th.textStrong) }
                HoverHandler { id: removeHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { root.removeMine(root.messageId, row.modelData.key); root.close() } }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Remove reaction")
            }
            HoverHandler { id: rowHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: (point) => { if (!(root.removable && row.own && point.position.x > row.width - 28)) root.chatWith(row.modelData) } }
            Accessible.role: Accessible.MenuItem
            Accessible.name: root.diverse ? qsTr("Chat with %1, %2.").arg(modelData.name).arg(Backends.core.emoticonName(modelData.key)) : qsTr("Chat with %1").arg(modelData.name)
            Accessible.description: own ? qsTr("Delete your reaction (Delete)") : ""
        }
        Keys.onReturnPressed: root.chatWith(root.users[currentIndex])
        Keys.onEnterPressed: root.chatWith(root.users[currentIndex])
        Keys.onPressed: event => {
            if (event.key !== Qt.Key_Delete && event.key !== Qt.Key_Backspace) return
            const u = root.users[currentIndex]
            if (u && u.me && root.canRemove) { root.removeMine(root.messageId, u.key); root.close() }
            event.accepted = true
        }
    }
    // (In the header's text style, under the list.)
    Text {
        id: note
        visible: root.incomplete
        x: 16.7; y: 40.7 + root.listH - 4
        width: root.width - 33.4
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
        text: qsTr("Couldn't load everyone who reacted.")
        font.family: root.th.font; font.pixelSize: root.th.small; font.weight: Font.Light
        color: root.th.textSecondary
        Accessible.role: Accessible.StaticText
        Accessible.name: text
    }
    function chatWith(u) {
        if (!u) return
        close()
        Backends.chat.openChatWith(u.mri.replace(/^8:orgid:/, ""), u.name)
    }
    contentItem: Item {
        Accessible.role: Accessible.PopupMenu
        Accessible.name: root.title
    }
}
