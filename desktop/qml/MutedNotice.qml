// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Effects

// Teams' "You've been muted" notification (ufd_MicMutedRemotely, measured
// on Teams web 2026-11-08; the same notice family as RoomNotice on winpc):
// 320 wide on NeutralBackground2 with a NeutralStroke3 edge and radius 8.
// The filled mic-off glyph (20) and a 12 px title at 12/12, dismiss (16,
// NeutralForeground3) at the right; "You have been muted." 14/20
// NeutralForeground3 at 12, 41; a full-width primary Unmute button (32
// tall, radius 4, 14/600) at 12, 73. Text that wraps makes it taller.
Item {
    id: root
    /// The window's theme, typed: read it as root.th.<token> (TASK-0666).
    readonly property Theme th: theme
    signal dismissed()
    signal unmute()
    /// The family's other alerts reuse this card: the icon, title and text,
    /// with or without the action button (e.g. Teams' MeetingLocked:
    /// "This meeting is locked." / "No one else can join.").
    property string icon: "mic-off-20-filled"
    property string title: qsTr("You've been muted")
    property string text: qsTr("You have been muted.")
    property string action: qsTr("Unmute")
    // A second line of text (Teams' "Your microphone is muted" hint)
    // makes the card 20 taller.
    readonly property real extra: Math.max(0, body.height - 20)
    width: 320; height: (action.length > 0 ? 117.3 : 69.33) + extra
    RectangularShadow { anchors.fill: surface; radius: 8; offset.y: 0.6; blur: 1.8; color: Qt.rgba(0, 0, 0, 0.11) }
    RectangularShadow { anchors.fill: surface; radius: 8; offset.y: 3.2; blur: 7.2; color: Qt.rgba(0, 0, 0, 0.13) }
    Rectangle {
        id: surface
        anchors.fill: parent
        radius: 8
        color: root.th.quoteFill
        border.color: root.th.quoteBorder; border.width: 0.67
    }
    FluentIcon { x: 12.7; y: 12.7; name: root.icon; size: 20; color: root.th.text }
    Text {
        x: 40.7; y: 12.7; height: 20; verticalAlignment: Text.AlignVCenter
        textFormat: Text.PlainText
        text: root.title
        font.family: root.th.font; font.pixelSize: 12
        color: root.th.text
    }
    Item {
        x: 290.7; y: 14.7; width: 16; height: 16
        FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.textSecondary }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.dismissed() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Dismiss")
    }
    Text {
        id: body
        x: 12.7; y: 40.7; width: root.width - 25.3
        wrapMode: Text.Wrap
        lineHeight: 20; lineHeightMode: Text.FixedHeight
        textFormat: Text.PlainText
        text: root.text
        font.family: root.th.font; font.pixelSize: 14
        color: root.th.textSecondary
    }
    Rectangle {
        id: hcFill1
        visible: root.action.length > 0
        x: 12.7; y: 72.7 + root.extra; width: parent.width - 25.3; height: 32
        radius: 4
        color: unmuteHover.hovered ? root.th.brandHover : root.th.brandFill
        Text {
            anchors.centerIn: parent
            textFormat: Text.PlainText
            text: root.action
            font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
            color: root.th.onFill(hcFill1, root.th.textOnBrand)
        }
        HoverHandler { id: unmuteHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.unmute() }
        Accessible.role: Accessible.Button
        Accessible.name: root.action
    }
    Accessible.role: Accessible.AlertMessage
    Accessible.name: root.title
}
