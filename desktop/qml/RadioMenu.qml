pragma ComponentBehavior: Bound
// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls.Basic

// Teams' pick-one menus beside the caption settings (Meeting spoken
// language ▸, Position ▸; Fluent MenuList of menuitemradio, measured on
// winpc, 2026-11-09): rows 32 tall with 2 between, the chosen one's 16 px
// check 6 in and 8 down, labels at 26 (14/20, NeutralForeground2); a list
// longer than 270 scrolls. `dividerAfterFirst` sets the current choice
// apart (the spoken language list leads with it, then a divider, then
// every language).
Popup {
    id: root
    /// The window's theme, typed: read it as root.th.<token> (TASK-0666).
    readonly property Theme th: theme
    /// [{label, checked}]
    property var items: []
    property bool dividerAfterFirst: false
    signal picked(int index)
    padding: 4
    implicitWidth: Math.ceil(widest.value) + 2 * padding
    implicitHeight: Math.min(270, column.implicitHeight) + 2 * padding
    background: FluentSurface { depth: 16; radius: 4 }
    QtObject {
        id: widest
        readonly property real value: root.items.reduce((w, i) => Math.max(w, 26 + metrics.advanceWidth(i.label || "") + 6), 0)
            + (column.implicitHeight > 270 ? 14 : 0)
    }
    FontMetrics { id: metrics; font.family: root.th.font; font.pixelSize: root.th.base }
    /// Scroll the chosen row into view (as the list opens on it).
    function ensureCheckedVisible() { flick.contentY = 0 }

    contentItem: Flickable {
        id: flick
        clip: true
        contentHeight: column.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: column.implicitHeight > 270 ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded }
        Column {
            id: column
            width: flick.width - (column.implicitHeight > 270 ? 14 : 0)
            spacing: 2
            Repeater {
                model: root.items
                Column {
                    id: entry
                    required property var modelData
                    required property int index
                    width: column.width
                    spacing: 0
                    Rectangle {
                        id: hcFill1
                        width: parent.width; height: 32; radius: 4
                        color: rowHover.hovered ? root.th.menuHover : "transparent"
                        FluentIcon {
                            visible: entry.modelData.checked === true
                            x: 6; y: 8; size: 16
                            name: "view-check-16"; color: root.th.onFill(hcFill1, rowHover.hovered ? root.th.text : root.th.textStrong)
                        }
                        Text {
                            x: 26; width: parent.width - 32
                            anchors.verticalCenter: parent.verticalCenter
                            elide: Text.ElideRight
                            textFormat: Text.PlainText
                            text: entry.modelData.label || ""
                            font.family: root.th.font; font.pixelSize: root.th.base
                            color: root.th.onFill(hcFill1, rowHover.hovered ? root.th.text : root.th.textStrong)
                        }
                        HoverHandler { id: rowHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: { root.close(); root.picked(entry.index) } }
                        Accessible.role: Accessible.RadioButton
                        Accessible.name: entry.modelData.label || ""
                        Accessible.checked: entry.modelData.checked === true
                    }
                    // A divider 6 below the row, then 6 to the next.
                    Item {
                        visible: root.dividerAfterFirst && entry.index === 0
                        width: parent.width; height: visible ? 10.67 : 0
                        Rectangle { y: 6; x: -root.padding; width: root.width; height: root.th.tableBorder; color: root.th.divider }
                    }
                }
            }
        }
    }
}
