// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

// A Fluent button as the Store's dialogs draw it: 31.3 tall, radius 4,
// 14 semibold; primary in brand, else outline (#D1D1D1) on white.
Rectangle {
    id: b
    /// The window's theme, typed: read it as b.th.<token> (TASK-0666).
    readonly property Theme th: theme
    property string label
    property bool primary: false
    property string icon: ""
    signal clicked()
    implicitWidth: row.implicitWidth + 24
    width: implicitWidth; height: 31.3; radius: 4
    color: !enabled ? b.th.bgDisabled : primary ? (bh.hovered ? b.th.brandHover : b.th.brandFill) : (bh.hovered ? b.th.menuHover : b.th.surface)
    border.width: primary || !enabled ? 0 : 0.67; border.color: b.th.stroke
    Row {
        id: row
        anchors.centerIn: parent; spacing: 6
        FluentIcon { visible: !!b.icon; anchors.verticalCenter: parent.verticalCenter; name: b.icon || "add-20"; size: 20; color: b.th.onFill(b, b.primary ? b.th.textOnBrand : b.th.text) }
        Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: b.label; font.family: b.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: b.th.onFill(b, !b.enabled ? b.th.disabled : b.primary ? b.th.textOnBrand : b.th.text) }
    }
    HoverHandler { id: bh; cursorShape: b.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor }
    TapHandler { enabled: b.enabled; onTapped: b.clicked() }
    Accessible.role: Accessible.Button; Accessible.name: label
}
