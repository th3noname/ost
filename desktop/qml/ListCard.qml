// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

import com.ost.desktop
// Teams' list card (application/vnd.microsoft.teams.card.list), measured on
// winpc 2026-11-12 ("OST TEST 115"): a white frame (0.67 #E0E0E0, radius
// 4), 452 wide; the title 16/22 semibold NeutralForeground2 at 16.7, 26.7;
// the items 4 further in, from 26.7 under the title:
// - a result item: its title 14/18.67 semibold, then 2 lower its subtitle
//   12/16 (both NeutralForeground2); its tap opens its link;
// - a section: 12/16 bold #616161;
// items are 19.7 apart; the buttons (as the hero card's) 26.7 under the
// last, 16.6 above the bottom.
// An item's icon ("OST TEST 123", 2026-11-13): 32 x 32 at the item's
// start, 0.4 below its title's top, the text 12 after it (44 in); rows
// keep their height.
Rectangle {
    id: card
    /// The window's theme, typed: read it as card.th.<token> (TASK-0666).
    readonly property Theme th: theme
    property var content: ({})
    property real cardWidth: 452
    /// An imBack button (as the view shows it: Conversation sends it as the
    /// bot gave it, chatBackend.itemAsSent).
    signal imBack(var button)
    readonly property var items: content && content.items ? content.items : []
    readonly property var buttons: content && content.buttons ? content.buttons.slice(0, 6) : []
    width: cardWidth
    height: buttonRow.visible ? buttonRow.y + buttonRow.height + 16.6 : col.y + col.height + 16.6
    radius: 4
    color: card.th.surface
    border.color: card.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF"); border.width: 0.67

    function act(b) {
        if (!b) return
        const t = String(b.type || "").toLowerCase()
        if (t === "openurl" || t === "signin") Backends.core.openExternal(b.value)
        else if (t === "imback") card.imBack(b)
    }

    Text {
        id: title
        visible: !!card.content.title
        x: 16.7; y: 26.7; width: card.cardWidth - 33.4; wrapMode: Text.Wrap
        textFormat: Text.PlainText
        text: card.content.title || ""
        lineHeight: 22; lineHeightMode: Text.FixedHeight
        font.family: card.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: card.th.textStrong
    }
    Column {
        id: col
        x: 16.7 + 4; y: title.visible ? title.y + title.height + 26.7 : 26.7
        width: card.cardWidth - 33.4 - 8
        spacing: 19.7
        Repeater {
            model: card.items
            Item {
                id: item
                required property var modelData
                readonly property bool section: String(modelData.type || "") === "section"
                readonly property string icon: !section && modelData.icon ? String(modelData.icon) : ""
                width: col.width
                height: Math.max(texts.height, icon ? 32.4 : 0)
                // An item's icon: 32 x 32, stretched, its text 12 after it.
                Image {
                    visible: item.icon !== ""
                    y: 0.4; width: 32; height: 32
                    source: { Backends.core.emoticonsVersion; return item.icon ? Backends.core.cardImage(item.icon) : "" }
                    fillMode: Image.Stretch
                    asynchronous: true
                    Accessible.role: Accessible.Graphic
                    Accessible.name: item.modelData.title || ""
                }
                Column {
                    id: texts
                    x: item.icon ? 44 : 0
                    width: parent.width - x
                    spacing: 2
                    Text {
                        width: parent.width; wrapMode: Text.Wrap
                        textFormat: Text.PlainText
                        text: item.modelData.title || ""
                        lineHeight: item.section ? 16 : 18.67; lineHeightMode: Text.FixedHeight
                        font.family: card.th.font; font.pixelSize: item.section ? 12 : 14
                        font.weight: item.section ? Font.Bold : Font.DemiBold
                        color: item.section ? card.th.pick("#616161", "#ADADAD", "#FFFFFF") : card.th.textStrong
                    }
                    Text {
                        visible: !item.section && !!item.modelData.subtitle
                        width: parent.width; wrapMode: Text.Wrap
                        textFormat: Text.PlainText
                        text: item.modelData.subtitle || ""
                        lineHeight: 16; lineHeightMode: Text.FixedHeight
                        font.family: card.th.font; font.pixelSize: 12; color: card.th.textStrong
                    }
                }
                HoverHandler { enabled: !!item.modelData.tap; cursorShape: Qt.PointingHandCursor }
                TapHandler { enabled: !!item.modelData.tap; onTapped: card.act(item.modelData.tap) }
                Accessible.role: item.modelData.tap ? Accessible.Link : Accessible.StaticText
                Accessible.name: (item.modelData.title || "") + " " + (item.modelData.subtitle || "")
            }
        }
    }
    Flow {
        id: buttonRow
        visible: card.buttons.length > 0
        x: 16.7; y: col.y + col.height + 26.7
        width: card.cardWidth - 33.4
        spacing: 8
        Repeater {
            model: card.buttons
            Rectangle {
                id: btn
                required property var modelData
                width: Math.min(buttonRow.width, label.implicitWidth + 40); height: 32; radius: 4
                color: bh.hovered ? card.th.menuHover : card.th.surface
                border.color: card.th.pick("#C5CBFA", "#4F52B2", "#FFFFFF"); border.width: 0.67
                Text {
                    id: label
                    anchors.centerIn: parent
                    width: Math.min(implicitWidth, buttonRow.width - 40); elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: btn.modelData.title || ""
                    font.family: card.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: card.th.onFill(btn, card.th.brand)
                }
                HoverHandler { id: bh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: card.act(btn.modelData) }
                Accessible.role: Accessible.Button
                Accessible.name: modelData.title || ""
            }
        }
    }
    Accessible.role: Accessible.Grouping
    Accessible.name: content.title || ""
}
