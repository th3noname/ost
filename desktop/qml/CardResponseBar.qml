// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls.Basic

// Teams' bar under a bot's card after one of its actions (measured on winpc
// 2026-11-13, OST TEST 126's "Submit Vote"): 28 tall plus a 0.67 #E0E0E0
// line on top, #E6E6E6 (NeutralBackground6), the card's bottom corners;
// a 20 px info icon at 16, the text (14 px #424242) at 41.33 and a 20 px
// dismiss 8 from the right. "Your response was sent to the app" when the
// bot answers with nothing, else its message or error. While the action
// runs, a small spinner stands where the icon goes.
Item {
    id: root
    /// The window's theme, typed: read it as root.th.<token> (TASK-0666).
    readonly property Theme th: theme
    property string text: ""
    property bool busy: false
    property bool error: false
    signal dismissed()
    height: 28.67
    Rectangle {
        anchors.fill: parent
        anchors.topMargin: 0.67
        color: root.th.pick("#E6E6E6", "#2E2E2E", "#000000")
        bottomLeftRadius: 6; bottomRightRadius: 6
    }
    Rectangle { width: parent.width; height: root.th.tableBorder; color: root.th.pick("#E0E0E0", "#3D3D3D", "#000000") }
    BusyIndicator {
        visible: root.busy
        running: root.busy
        x: 14; y: 0.67 + 4; width: 20; height: 20
    }
    FluentIcon {
        visible: !root.busy
        x: 16; y: 0.67 + 4; size: 20
        name: root.error ? "error-circle-20-filled" : "info-20"
        color: root.error ? root.th.redForeground1 : root.th.textStrong
    }
    Text {
        x: 41.33; y: 0.67; height: 28
        width: parent.width - x - 36
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
        textFormat: Text.PlainText
        text: root.text
        font.family: root.th.font; font.pixelSize: 14
        color: root.th.textStrong
        Accessible.role: Accessible.StaticText
        Accessible.name: text
    }
    Rectangle {
        id: hcFill1
        visible: !root.busy
        anchors.right: parent.right; anchors.rightMargin: 8
        y: 0.67 + 4; width: 20; height: 20; radius: 4
        color: dh.hovered ? root.th.menuHover : "transparent"
        FluentIcon { anchors.centerIn: parent; size: 20; name: "dismiss-20"; color: root.th.onFill(hcFill1, root.th.textStrong) }
        HoverHandler { id: dh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.dismissed() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Close")
    }
}
