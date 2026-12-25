// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls.Basic

// A hover-bar action: Fluent's transparent button, 32 x 32 (Teams desktop
// 26334); #424242 at rest, brand with the filled glyph on hover.
Item {
    id: bb
    /// The window's theme, typed: read it as bb.th.<token> (TASK-0666).
    readonly property Theme th: theme
    property string icon
    property string tip
    property bool pressed: false
    signal clicked()
    /// Fluent's keyboard outline (strokeFocus2, 2 px). It only gets the
    /// focus from the keyboard (a menu it opened gives it back on Esc, as
    /// Teams' ··· More options), so by default whenever it has it.
    property bool focusRingShown: activeFocus
    width: 32; height: 32
    FluentIcon { x: 6; y: 6; size: 20; name: bbHover.hovered ? bb.icon + "-filled" : bb.icon; color: bbHover.hovered ? bb.th.brand : bb.th.textStrong }
    PressedLine { visible: bb.pressed }
    Rectangle {
        visible: bb.focusRingShown
        anchors.fill: parent; radius: 4; color: "transparent"
        border.width: 2; border.color: bb.th.pick("#000000", "#FFFFFF", "#FFFFFF")
    }
    HoverHandler { id: bbHover; cursorShape: Qt.PointingHandCursor }
    TapHandler { onTapped: bb.clicked() }
    // Focused: Enter / Space press it (its menu opens again).
    Keys.onPressed: e => {
        if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return
        if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) { e.accepted = true; bb.clicked() }
    }
    // Teams shows the tooltip on keyboard focus too ("More options" after
    // its menu's Esc).
    ToolTip {
        visible: bbHover.hovered || bb.focusRingShown; delay: 500
        y: -height - 4; padding: 8
        background: FluentSurface { depth: 16; radius: 4 }
        contentItem: Text { textFormat: Text.PlainText; text: bb.tip; font.family: bb.th.font; font.pixelSize: bb.th.small; color: bb.th.text }
    }
    Accessible.role: Accessible.Button
    Accessible.name: tip
}
