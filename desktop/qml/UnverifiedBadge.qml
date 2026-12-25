// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

// Teams' trust badge for a screened guest (measured on winpc in the
// meeting People pane, the lobby toast and the admit dialog): a dark pill,
// 24 tall, with the person-question glyph and "Unverified" in 12/600 white.
Rectangle {
    id: hcFill1
    /// The window's theme, typed: read it as hcFill1.th.<token> (TASK-0666).
    readonly property Theme th: theme
    width: badgeRow.x + badgeRow.implicitWidth + 6
    height: 24; radius: 4
    color: hcFill1.th.pick("#242424", "#FFFFFF", "#000000")
    Row {
        id: badgeRow
        x: 4; anchors.verticalCenter: parent.verticalCenter
        spacing: 4
        FluentIcon { name: "person-unverified-16-filled"; size: 16; color: hcFill1.th.onFill(hcFill1, hcFill1.th.pick("#FFFFFF", "#242424", "#FFFFFF")); anchors.verticalCenter: parent.verticalCenter }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: qsTr("Unverified")
            font.family: hcFill1.th.font; font.pixelSize: 12; font.weight: Font.DemiBold
            color: hcFill1.th.onFill(hcFill1, hcFill1.th.pick("#FFFFFF", "#242424", "#FFFFFF"))
        }
    }
    Accessible.role: Accessible.StaticText
    Accessible.name: qsTr("Unverified")
}
