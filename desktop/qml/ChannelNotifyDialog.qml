// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Manage notifications ▸ Customize (Teams' channel notification dialog,
// measured on winpc 2026-11-09): 656 wide, padding 32, radius 8.
// - The team's picture (32, radius 4) beside the channel's name (14/20
//   bold) and "Manage notifications" (12/16 #424242).
// - "Select what content notifies you" (14/20 bold), what it counts (12/16
//   #424242), then three cards (radius 8, a 0.67 px #D1D1D1 line, 8
//   apart): the radio (16) at 24.6, the icon (20) at 56, the name (14/20)
//   and what it means (12/16) at 84.6; unchosen ones in #616161. Under
//   "@mentions and replies" (when chosen): Follow all new threads, Tag
//   mentions, Channel and team mentions (32 rows, the box at 58.6).
// - "Set a desktop notification preference" (14/20 bold) and its note with
//   the link to every channel's settings; "Set a preference for this
//   channel" with Match settings used for all channels / Get notified for
//   selected content / Don't get desktop notifications.
// - Cancel and Save (96 x 31.3, 8 apart); Save once something changed.
// Saving writes channelNotificationSettings, alerts and followAllRc as
// Teams does.
// With `chat` (a group chat's Manage notifications ▸ Customize, Teams'
// granular chat settings): the chat's picture and name, two cards (All new
// messages, with Follow all new threads and Everyone mentions under it;
// Mute), the desktop texts for chats; Save writes the chat's
// conversationNotificationSettings, followAllRc and alerts.
Popup {
    id: dlg
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property bool chat: false
    property bool everyone: true
    property string teamId: ""
    property string teamName: ""
    property string newestPost: ""
    property var channel: ({})
    // What the channel has, and what's chosen.
    property var loaded: null
    property string mode: "mentions"
    property bool followAll: false
    property bool tag: true
    property bool channelTeam: true
    property string dsk: ""
    property bool saving: false
    readonly property bool changed: !!loaded && (chat
        ? (mode !== loaded.preset || followAll !== loaded.follow_threads || everyone !== loaded.everyone || dsk !== (loaded.dsk || ""))
        : (mode !== loaded.mode || followAll !== loaded.follow_all
           || tag !== loaded.tag || channelTeam !== loaded.channel_team || dsk !== (loaded.dsk || "")))
    signal openNotificationSettings()

    function start(c) {
        channel = c; loaded = null; saving = false
        if (chat) { mode = c.muted ? "mute" : "all"; followAll = false; dsk = "" }
        Backends.chat.channelAction(chat ? "chat-notify-load" : "notify-load", teamId, c.id, "")
        open()
    }
    Connections {
        target: Backends.chat
        function onChannelActionResultChanged() {
            const r = JSON.parse(Backends.chat.channelActionResult || "{}")
            if (r.channel !== dlg.channel.id) return
            if (r.op === "chat-notify-load" && dlg.chat && r.ok && r.data) {
                dlg.loaded = r.data
                dlg.mode = r.data.preset; dlg.followAll = r.data.follow_threads
                dlg.everyone = r.data.everyone; dlg.dsk = r.data.dsk || ""
            } else if (r.op === "chat-notify-customize") {
                dlg.saving = false
                if (r.ok) dlg.close()
            } else if (r.op === "notify-load" && !dlg.chat && r.ok && r.data) {
                dlg.loaded = r.data
                dlg.mode = r.data.mode; dlg.followAll = r.data.follow_all
                dlg.tag = r.data.tag; dlg.channelTeam = r.data.channel_team; dlg.dsk = r.data.dsk || ""
            } else if (r.op === "customize") {
                dlg.saving = false
                if (r.ok) dlg.close()
            }
        }
    }
    function save() {
        saving = true
        if (chat) {
            Backends.chat.channelAction("chat-notify-customize", "", channel.id, JSON.stringify({
                preset: mode, follow: followAll, everyone: everyone, dsk: dsk || null }))
            return
        }
        Backends.chat.channelAction("customize", teamId, channel.id, JSON.stringify({
            mode: mode, tag: tag, channel_team: channelTeam, dsk: dsk || null,
            follow_all: followAll, newest: newestPost }))
    }

    anchors.centerIn: Overlay.overlay
    modal: true; width: 656
    padding: 32
    // Teams' chat dialog keeps 656 tall (its buttons at the bottom).
    height: Math.min(chat ? Math.max(implicitHeight, 656) : implicitHeight, (Overlay.overlay ? Overlay.overlay.height : 680) - 24)
    background: FluentSurface { depth: 64; radius: 8; color: dlg.th.surface }

    component Card: Rectangle {
        id: card
        property string key
        property string icon
        property string label
        property string hint
        default property alias extra: extraCol.data
        readonly property bool chosen: dlg.mode === key
        width: parent.width
        height: 12 + 40 + (chosen && extraCol.height > 0 ? extraCol.height + 8 : 0) + 9.3
        radius: 8
        color: cardHover.hovered && !chosen ? dlg.th.pick("#E8EBFA", "#2F2F4A", "#1AEBFF") : "transparent"
        border.color: dlg.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
        readonly property color ink: chosen ? dlg.th.text : dlg.th.textSecondary
        Rectangle {
            x: 24.6; y: 22.6 - 7.6; width: 16; height: 16; radius: 8
            color: "transparent"
            border.color: card.chosen ? dlg.th.brand : dlg.th.textSecondary; border.width: 0.67
            Rectangle { visible: card.chosen; anchors.centerIn: parent; width: 10; height: 10; radius: 5; color: dlg.th.brand }
        }
        FluentIcon { x: 56; y: 12.6; size: 20; name: card.icon; color: dlg.th.onFill(card, card.ink) }
        Column {
            x: 84.6; y: 12.6; width: parent.width - 84.6 - 16
            Text { textFormat: Text.PlainText; text: card.label; font.family: dlg.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: dlg.th.onFill(card, card.ink) }
            Text { width: parent.width; wrapMode: Text.Wrap; textFormat: Text.PlainText; text: card.hint; font.family: dlg.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: dlg.th.onFill(card, card.ink) }
        }
        HoverHandler { id: cardHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: dlg.mode = card.key }
        Column {
            id: extraCol
            visible: card.chosen
            x: 50.6; y: 60.7
        }
        Accessible.role: Accessible.RadioButton
        Accessible.checked: chosen
        Accessible.name: label
    }
    component Check: Item {
        id: chk
        property string label
        property bool checked
        signal toggled()
        width: 400; height: 32
        Rectangle {
            id: hcFill1
            x: 8; y: 8; width: 16; height: 16; radius: 2
            color: chk.checked ? dlg.th.brand : "transparent"
            border.color: chk.checked ? dlg.th.brand : dlg.th.textSecondary; border.width: 0.67
            FluentIcon { visible: chk.checked; anchors.centerIn: parent; size: 12; name: "checkmark-12"; color: dlg.th.onFill(hcFill1, "white") }
        }
        Text {
            x: 36; anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            text: chk.label
            font.family: dlg.th.font; font.pixelSize: 14
            color: chk.checked ? dlg.th.text : dlg.th.textSecondary
        }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: chk.toggled() }
        Accessible.role: Accessible.CheckBox
        Accessible.checked: checked
        Accessible.name: label
    }

    contentItem: Item {
        implicitHeight: body.implicitHeight + 24 + 31.3
        Flickable {
            id: flick
            width: parent.width; height: parent.height - 24 - 31.3
            contentHeight: body.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            Column {
                id: body
                width: flick.width
                spacing: 0
                Item {
                    width: parent.width; height: 32 + 32
                    Avatar {
                        x: 0.7; y: 3.7; size: 32; square: !dlg.chat
                        name: dlg.chat ? (dlg.channel.name || "") : dlg.teamName
                        initialsText: dlg.chat ? "" : dlg.teamName.split(/\s+/).filter(w => w).slice(0, 2).map(w => w[0]).join("").toUpperCase()
                        photoId: dlg.chat ? "chat:" + (dlg.channel.id || "") : dlg.teamId ? "team:" + dlg.teamId : ""
                    }
                    Text { x: 44.7; y: 0.7; textFormat: Text.PlainText; text: dlg.channel.name || ""; font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.Bold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: dlg.th.text }
                    Text { x: 44.7; y: 22.7; text: qsTr("Manage notifications"); font.family: dlg.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: dlg.th.textStrong }
                }
                Text { text: qsTr("Select what content notifies you"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.Bold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: dlg.th.text }
                Text {
                    width: parent.width; topPadding: 4; wrapMode: Text.Wrap
                    text: qsTr("Your notification count will include this content, even when device notifications are off. Personal @mentions and replies to followed threads are always included.")
                    font.family: dlg.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: dlg.th.textStrong
                }
                Item { width: 1; height: 20 }
                Column {
                    width: parent.width; spacing: 8
                    Card {
                        key: "all"; icon: "alert-on-20"; label: qsTr("All new messages"); hint: qsTr("New messages, all @mentions, and replies to followed threads")
                        Check { visible: dlg.chat; label: qsTr("Follow all new threads"); checked: dlg.followAll; onToggled: dlg.followAll = !dlg.followAll }
                        Check { visible: dlg.chat; label: qsTr("Everyone mentions"); checked: dlg.everyone; onToggled: dlg.everyone = !dlg.everyone }
                    }
                    Card {
                        visible: !dlg.chat
                        key: "mentions"; icon: "alert-20"; label: qsTr("@mentions and replies"); hint: qsTr("All @mentions and replies to followed threads")
                        Check { label: qsTr("Follow all new threads"); checked: dlg.followAll; onToggled: dlg.followAll = !dlg.followAll }
                        Check { label: qsTr("Tag mentions"); checked: dlg.tag; onToggled: dlg.tag = !dlg.tag }
                        Check { label: qsTr("Channel and team mentions"); checked: dlg.channelTeam; onToggled: dlg.channelTeam = !dlg.channelTeam }
                    }
                    Card { key: "mute"; icon: "alert-off-20"; label: qsTr("Mute"); hint: qsTr("You'll still be notified for personal mentions and replies to followed threads") }
                }
                Item { width: 1; height: 20 }
                Text { text: qsTr("Set a desktop notification preference"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.Bold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: dlg.th.text }
                Text {
                    width: parent.width; topPadding: 4; wrapMode: Text.Wrap
                    textFormat: Text.StyledText
                    text: (dlg.chat ? ((dlg.loaded && dlg.loaded.desktop_off) ? qsTr("Desktop notifications are off for all chats. Go to") : qsTr("Desktop notifications are on for all chats. Go to"))
                           : qsTr("Desktop notifications are on for all channels. Go to"))
                          + " <a href=\"settings\">" + (dlg.chat ? qsTr("notifications settings for all chats") : qsTr("notifications settings for all channels")) + "</a>"
                    font.family: dlg.th.font; font.pixelSize: 12; color: dlg.th.textStrong
                    linkColor: dlg.th.brandForeground1
                    onLinkActivated: { dlg.close(); dlg.openNotificationSettings() }
                    HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
                }
                Item { width: 1; height: 8 }
                Item {
                    width: parent.width; height: 31.3
                    Text { anchors.verticalCenter: parent.verticalCenter; text: dlg.chat ? qsTr("Set a preference for this chat") : qsTr("Set a preference for this channel"); font.family: dlg.th.font; font.pixelSize: 14; color: dlg.th.text }
                    Dropdown {
                        x: parent.width - width; width: 294; height: 31.3
                        options: [["", dlg.chat ? qsTr("Match settings used for all chats") : qsTr("Match settings used for all channels")], ["On", qsTr("Get notified for selected content")], ["Off", qsTr("Don't get desktop notifications")]]
                        label: options.find(o => o[0] === dlg.dsk)[1]
                        onPicked: code => dlg.dsk = code
                        accessibleName: dlg.chat ? qsTr("Set a preference for this chat") : qsTr("Set a preference for this channel")
                    }
                }
            }
        }
        Row {
            anchors.right: parent.right; anchors.bottom: parent.bottom
            spacing: 8
            Rectangle {
                id: hcFill2
                width: 96; height: 31.3; radius: 4
                color: cancelHover.hovered ? dlg.th.rowHover : dlg.th.surface
                border.color: dlg.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
                Text { anchors.centerIn: parent; text: qsTr("Cancel"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.onFill(hcFill2, dlg.th.text) }
                HoverHandler { id: cancelHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: dlg.close() }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Cancel")
            }
            Rectangle {
                id: hcFill3
                readonly property bool on: dlg.changed && !dlg.saving
                width: 96; height: 31.3; radius: 4
                color: !on ? dlg.th.pick("#F0F0F0", "#141414", "#000000") : saveHover.hovered ? dlg.th.brandHover : dlg.th.checkedFill
                Text { anchors.centerIn: parent; text: qsTr("Save"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.onFill(hcFill3, parent.on ? "white" : dlg.th.disabled) }
                HoverHandler { id: saveHover; cursorShape: parent.on ? Qt.PointingHandCursor : Qt.ArrowCursor }
                TapHandler { enabled: parent.on; onTapped: dlg.save() }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Save")
            }
        }
    }
}
