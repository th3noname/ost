// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

// Teams' External badge (a person outside your org on Teams free, a phone
// number): 24 tall, radius 4, NeutralForeground3 (#616161) filled, the
// people-error 16 glyph 4 in and "External" 12/600 4 after it, white on the
// fill (measured on testpc2's Teams 26304 beside "OST Personal 2", 2026-11-27);
// 6 after the text (Fluent's badge padding, the glyph pulled 2 in), as the
// Calls app's Details shows a phone number's (2026-11-29). Its accessible
// name is Teams' aria label for the trust level, "External unfamiliar".
Rectangle {
    id: badge
    /// The window's theme, typed: read it as badge.th.<token> (TASK-0666).
    readonly property Theme th: theme
    width: row.width + 10; height: 24; radius: 4
    color: badge.th.pick("#616161", "#ADADAD", "#FFFFFF")
    Row {
        id: row
        x: 4; anchors.verticalCenter: parent.verticalCenter; spacing: 4
        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "people-error-16-filled"; size: 16; color: badge.th.pick("#FFFFFF", "#000000", "#000000") }
        Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("External"); font.family: badge.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: badge.th.pick("#FFFFFF", "#000000", "#000000") }
    }
    Accessible.role: Accessible.StaticText
    Accessible.name: qsTr("External unfamiliar", "people:kgtydtx")
}
