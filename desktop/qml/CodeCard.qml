// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Teams' code block (code-block-editor-deserialized), in a message: a 32 px
// header (code icon, the language 12/16 #616161, Copy), then the code in
// Cascadia Mono 14/24 with line numbers, 8/12 in; rounded 8.
// A <pre> that didn't come from Teams' code block editor (no marker, so no
// header; TASK-0711) is Teams' plain box instead, measured on Teams desktop
// 26334: as wide as its longest line, NeutralBackground1 in a 1 px
// NeutralStroke1 border, radius 0 0 8 8, the code 8 down and flush left
// (padding 8 0 4), Cascadia Mono 14/24, no line numbers.
Item {
    id: codeCard
    /// The window's theme (Main.qml's), read once.
    readonly property Theme th: theme
    /// The flow's code part ({name, lang, header, text}).
    property var code: ({})
    /// The widest a plain box may be (the bubble's text width).
    property real maxWidth: 640
    readonly property bool plain: code.header === false
    readonly property var lines: String(code.text || "").split("\n")
    FontMetrics { id: monoMetrics; font.family: codeCard.th.mono; font.pixelSize: 14 }
    readonly property real plainTextW: lines.reduce((w, l) => Math.max(w, monoMetrics.advanceWidth(l)), 0)
    implicitWidth: plain ? Math.min(maxWidth, Math.ceil(plainTextW) + 2) : maxWidth
    implicitHeight: plain ? 1 + 8 + lines.length * 24 + 4 + 1 : 32 - 0.8 + codeBody.height
    Rectangle {
        visible: codeCard.plain
        width: parent.width; height: parent.height
        topLeftRadius: 0; topRightRadius: 0; bottomLeftRadius: 8; bottomRightRadius: 8
        color: codeCard.th.pick("#FFFFFF", "#292929", "#000000")
        border.color: codeCard.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 1
        Column {
            x: 1; y: 9
            Repeater {
                model: codeCard.plain ? codeCard.lines : []
                Text {
                    required property var modelData
                    width: codeCard.width - 2; height: 24; verticalAlignment: Text.AlignVCenter
                    text: modelData
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    font.family: codeCard.th.mono; font.pixelSize: 14; color: codeCard.th.text
                }
            }
        }
    }
    Rectangle {
        visible: !codeCard.plain
        width: parent.width; height: 40
        radius: 8
        color: codeCard.th.surface
        border.color: codeCard.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
        FluentIcon { x: 10.7; y: 6; name: "code-block-20"; size: 20; color: codeCard.th.textSecondary }
        Text {
            x: 36.7; y: 8.7; height: 16; verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
            text: codeCard.code.name || qsTr("Plain Text")
            font.family: codeCard.th.font; font.pixelSize: 12; color: codeCard.th.textSecondary
        }
        Rectangle {
            id: hcFill6
            x: parent.width - 6.2 - 24; y: 5.5; width: 24; height: 23.3; radius: 4
            color: copyHover.hovered ? codeCard.th.menuHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "copy-20"; size: 20; color: codeCard.th.onFill(hcFill6, codeCard.th.textStrong) }
            HoverHandler { id: copyHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: Backends.core.copyText(codeCard.code.text || "") }
            ToolTip.visible: copyHover.hovered
            ToolTip.text: qsTr("Copy")
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Copy code")
        }
    }
    Rectangle {
        id: codeBody
        visible: !codeCard.plain
        y: 32 - 0.8
        width: parent.width
        height: 8 + 4 + codeCard.lines.length * 24 + 4 + 8 + 1.3
        radius: 8
        color: codeCard.th.surface
        border.color: codeCard.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
        // Square top corners where it meets the header.
        Rectangle { x: 0.67; y: 0.67; width: parent.width - 1.3; height: 8; color: codeCard.th.surface }
        Column {
            x: 12; y: 12
            Repeater {
                model: codeCard.lines
                Item {
                    required property var modelData
                    required property int index
                    width: codeBody.width - 24; height: 24
                    Text {
                        width: 30; height: 24; horizontalAlignment: Text.AlignRight; verticalAlignment: Text.AlignVCenter
                        textFormat: Text.PlainText
                        text: index + 1
                        font.family: codeCard.th.mono; font.pixelSize: 14; color: codeCard.th.pick("#8A8886", "#ADADAD", "#FFFFFF")
                    }
                    Text {
                        x: 42.7; width: parent.width - 42.7; height: 24; verticalAlignment: Text.AlignVCenter
                        text: parent.modelData
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        font.family: codeCard.th.mono; font.pixelSize: 14; color: codeCard.th.text
                    }
                }
            }
        }
    }
}
