// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic

// Teams free's chat requests beside the chat list (the chat list's
// "Requests" row; measured on Teams 26304 for OST Personal 2 on testpc2,
// 2026-11-28):
// - a 380 px pane: "Requests" (16/22 bold) at 32, 19 and a hairline 60
//   down; one 60 px row per request from 72: the sender's picture (36) at
//   32, their name (14/20, bold while unread) at 80, the time (12/16,
//   NeutralForeground2) 32 from the right, and a 4 px dot 22 in while
//   unread; the open one on a selected fill (16 in, radius 4);
// - until one is picked, the rest of the window shows Teams' picture and
//   "Select a chat request item to accept or block." (16/22 bold) under
//   it; a picked request opens beside the pane as Teams' request
//   (ChatRequestView: "… wants to chat with you", Block and Accept).
// In a narrow window (Teams 26304, a 944 px window, 2026-11-29) the pane
// takes the chat list's place instead (`inPlace`, as wide as the list):
// a back arrow (Teams' ArrowBack, 20) 28 in before "Requests" at 65, which
// goes back to the list (Teams 26304 on testpc2, 2026-11-29: in the list's
// place at 960 to 1000 px, beside it from 1024).
Rectangle {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    color: root.th.surface
    /// The requests (chat list entries with `request`), newest first.
    property var requests: []
    property string selectedId: ""
    /// The pane in the chat list's place (narrow window), `listWidth` wide.
    property bool inPlace: false
    property real listWidth: 280
    readonly property real paneWidth: inPlace ? listWidth : 380
    signal openRequest(string id, string name)
    /// The back arrow (in the list's place): back to the chat list.
    signal back()

    readonly property var ordered: requests.slice().sort((a, b) => String(b.time || "").localeCompare(String(a.time || "")))
    function stamp(t) {
        if (!t) return ""
        const d = new Date(t), n = new Date()
        if (isNaN(d.getTime())) return ""
        if (d.toDateString() === n.toDateString()) return root.th.time(d)
        return d.getFullYear() === n.getFullYear() ? root.th.dateNoYear(d) : root.th.dateShortYear(d)
    }

    Item {
        id: pane
        width: root.paneWidth; height: parent.height
        BarButton {
            visible: root.inPlace
            x: 20; y: 14.5
            icon: "arrow-left-20"; tip: qsTr("Back")
            onClicked: root.back()
            Accessible.role: Accessible.Button
            Accessible.name: tip
        }
        Text {
            x: root.inPlace ? 65 : 32; y: 19
            text: qsTr("Requests")
            font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold
            lineHeight: 22; lineHeightMode: Text.FixedHeight
            color: root.th.text
            Accessible.role: Accessible.Heading
            Accessible.name: text
        }
        Rectangle { y: 60; width: parent.width; height: root.th.tableBorder; color: root.th.divider }
        ListView {
            id: list
            y: 72; width: parent.width; height: parent.height - y
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: root.ordered
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            delegate: Item {
                id: row
                required property var modelData
                readonly property bool sel: modelData.id === root.selectedId
                width: list.width; height: 60
                Rectangle {
                    id: fill
                    x: 16; width: parent.width - 32; height: parent.height; radius: root.th.radius
                    color: row.sel ? root.th.selected : rh.hovered ? root.th.rowHover : "transparent"
                }
                Rectangle {
                    visible: row.modelData.unread === true && !row.sel
                    x: 22; y: 28; width: 4; height: 4; radius: 2
                    color: root.th.onFill(fill, root.th.text)
                }
                // (A group's request: its merged picture, under the name of
                // whoever added you.)
                Avatar {
                    x: 32; y: 12; size: 36
                    name: row.modelData.name || ""
                    photoId: row.modelData.peerMri || (row.modelData.isGroup ? "chat:" + row.modelData.id : "")
                    group: row.modelData.isGroup === true && !row.modelData.peerMri
                    presence: row.modelData.presence || ""
                }
                Text {
                    x: 80; anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - x - 32 - timeText.implicitWidth - 12
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: row.modelData.inviterName || row.modelData.name || ""
                    font.family: root.th.font; font.pixelSize: 14
                    font.weight: row.modelData.unread === true && !row.sel ? Font.Bold : Font.Normal
                    lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: root.th.onFill(fill, root.th.text)
                }
                Text {
                    id: timeText
                    anchors.right: parent.right; anchors.rightMargin: 32
                    anchors.verticalCenter: parent.verticalCenter
                    textFormat: Text.PlainText
                    text: root.stamp(row.modelData.time)
                    font.family: root.th.font; font.pixelSize: 12
                    color: root.th.onFill(fill, root.th.textStrong)
                }
                HoverHandler { id: rh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.openRequest(row.modelData.id, row.modelData.name || "") }
                Accessible.role: Accessible.ListItem
                Accessible.name: (row.modelData.inviterName || row.modelData.name || "") + ", " + timeText.text + (row.modelData.unread === true ? ", " + qsTr("Unread") : "")
            }
        }
    }
    Rectangle { x: root.paneWidth; width: root.th.tableBorder; height: parent.height; color: root.th.divider }
    // Nothing picked yet: Teams free's picture (192, light or dark) and the
    // line 6 under it, centred under a header's height (61) in the rest.
    Item {
        visible: !root.selectedId
        x: root.paneWidth + 1; width: parent.width - x; height: parent.height
        Image {
            id: pic
            anchors.horizontalCenter: parent.horizontalCenter
            y: Math.max(16, (61 + parent.height - (192 + 6 + 22)) / 2)
            source: root.th.dark ? "../assets/illustrations/tfl-requests-select-d.png" : "../assets/illustrations/tfl-requests-select-l.png"
            width: 192; height: 192
            smooth: true
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            y: pic.y + pic.height + 6
            width: Math.min(parent.width - 48, 480)
            horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
            text: qsTr("Select a chat request item to accept or block.")
            font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold
            lineHeight: 22; lineHeightMode: Text.FixedHeight
            color: root.th.text
        }
    }
}
