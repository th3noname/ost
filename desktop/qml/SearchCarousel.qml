// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound

import QtQuick
import "search_layout.mjs" as SearchLayout

// All's People, Group chats and Channels on the search results page (Teams
// 26334, TASK-0671; search_layout.mjs), a row of SearchView's list:
// - the heading (14/700), with Previous and Next at its right end when the
//   cards don't all fit (16 px chevrons, brand (white in High contrast),
//   disabled at either end (#BDBDBD / #5C5C5C / #3FF23F);
//   their centres 36.5 and 12 in from the column's right);
// - the cards 35 under the heading, 80 tall: People 246 wide and 10 apart
//   (the 48 px picture with presence at 16, the name at 72, 14 with the terms
//   bold, the mail under it, 12), group chats and channels 294 and 8 (a
//   chat's 40 px picture, name, people and last message's date; a channel's
//   team picture, 32 px square, the channel and its team);
// - 15 under them, the row ends ("More …" follows). A carousel after
//   another section starts 8 lower.
// Previous and Next page by whole cards; a card the keyboard focus lands on
// scrolls into view (carouselReveal). The cards open as Teams': a person's
// profile chat, the group chat, the channel.
Item {
    id: cr
    required property var row          // {kind: people|groupchats|channels, title, items, first}
    // The page: its th, bold(), isMe(), presenceOf(), membersLine(), chatDate()
    // and openPerson/openChat/openChannel (SearchView; a stand-in in tests).
    required property var view
    readonly property Theme th: view.th
    readonly property var spec: SearchLayout.CAROUSELS[row.kind]
    readonly property real topPad: row.first ? 0 : 8
    readonly property var paging: SearchLayout.carouselPage(strip.width, row.items.length, spec, strip.contentX)
    // The chevrons' model changes only when the cards stop or start fitting:
    // paging is a new object on every frame of a page's scroll, and a model
    // bound to it could rebuild the buttons and drop the keyboard focus.
    readonly property bool overflows: paging.overflows
    readonly property var chevrons: [{ to: "prev", icon: "chevron-left-16", name: qsTr("Previous"), right: 36.5 },
                                     { to: "next", icon: "chevron-right-16", name: qsTr("Next"), right: 12 }]
    height: topPad + 35 + 80 + 15

    // The keyboard focus outline (2 px, black / white / the contrast highlight).
    component KeyRing: Rectangle {
        property color ringColor: "#000000"
        anchors.fill: parent; anchors.margins: -2; color: "transparent"; border.width: 2; border.color: ringColor
    }
    readonly property color ring: th.pick("#000000", "#FFFFFF", th.hcHighlight)

    Text {
        x: 16; y: cr.topPad; height: 20
        textFormat: Text.PlainText
        text: cr.row.title; font.family: cr.th.font; font.pixelSize: 14; font.weight: Font.Bold; color: cr.th.text
        Accessible.role: Accessible.Heading
        Accessible.name: text
    }
    Repeater {
        model: cr.overflows ? cr.chevrons : []
        Rectangle {
            id: chev
            required property var modelData
            objectName: "carousel-" + modelData.to
            readonly property bool can: cr.paging[modelData.to] !== null
            function go() { if (can) strip.contentX = cr.paging[modelData.to] }
            x: cr.width - 16 - modelData.right - 12; y: cr.topPad - 2
            width: 24; height: 24; radius: 4
            color: can && chh.hovered ? cr.th.hover : "transparent"
            activeFocusOnTab: true
            Keys.onReturnPressed: go()
            Keys.onEnterPressed: go()
            Keys.onSpacePressed: go()
            FluentIcon { anchors.centerIn: parent; size: 16; name: chev.modelData.icon; color: !chev.can ? cr.th.disabled : cr.th.highContrast ? "#FFFFFF" : cr.th.brand }
            KeyRing { visible: chev.activeFocus; radius: 6; ringColor: cr.ring }
            HoverHandler { id: chh; enabled: chev.can; cursorShape: Qt.PointingHandCursor }
            TapHandler { enabled: chev.can; onTapped: chev.go() }
            Accessible.role: Accessible.Button
            Accessible.name: modelData.name
            Accessible.onPressAction: go()
        }
    }
    Flickable {
        id: strip
        objectName: "carousel-strip"
        // 2 px of room each side and above for the cards' shadow.
        x: 14; y: cr.topPad + 35 - 2; width: cr.width - 28; height: 84
        clip: true; interactive: false
        contentWidth: 2 * cr.spec.inset + cr.row.items.length * cr.spec.card + Math.max(0, cr.row.items.length - 1) * cr.spec.gap
        contentHeight: height
        Behavior on contentX { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
        Row {
            x: cr.spec.inset; y: 2; spacing: cr.spec.gap
            Repeater {
                model: cr.row.kind === "people" ? cr.row.items : []
                Tile {
                    id: pt
                    required property var modelData
                    width: 246
                    onActivated: cr.view.openPerson(modelData.mri, modelData.name)
                    Accessible.name: modelData.name
                    Avatar { x: 16; y: 16; size: 48; name: pt.modelData.name; photoId: pt.modelData.mri; presence: cr.view.presenceOf(pt.modelData.mri); opensProfile: true }
                    Text {
                        x: 72; y: 17.5; width: pt.width - 88; height: 20; elide: Text.ElideRight; textFormat: Text.StyledText
                        text: cr.view.isMe(pt.modelData.mri) ? ("%1 " + qsTr("(You)", "autosuggest:k9m83y")).arg(cr.view.bold(pt.modelData.name)) : cr.view.bold(pt.modelData.name)
                        font.family: cr.th.font; font.pixelSize: 14; color: cr.th.text
                    }
                    Text { x: 72; y: 40; width: pt.width - 88; height: 16; elide: Text.ElideRight; textFormat: Text.PlainText; text: pt.modelData.mail || pt.modelData.title || ""; font.family: cr.th.font; font.pixelSize: 12; color: cr.th.textSecondary }
                }
            }
            Repeater {
                model: cr.row.kind === "groupchats" ? cr.row.items : []
                Tile {
                    id: ct
                    required property var modelData
                    onActivated: cr.view.openChat(modelData.thread, modelData.name, "", [])
                    Accessible.name: qsTr("Group chat %1").arg(modelData.name)
                    Avatar { x: 16; y: 20; size: 40; name: ct.modelData.name; group: true; meeting: String(ct.modelData.thread).indexOf("meeting_") >= 0 }
                    Text { x: 68; y: 18; width: ct.width - 84; height: 20; elide: Text.ElideRight; textFormat: Text.StyledText; text: cr.view.bold(ct.modelData.name); font.family: cr.th.font; font.pixelSize: 14; color: cr.th.text }
                    Text { x: 68; y: 43; width: ct.width - 84 - dateText.implicitWidth - 8; height: 16; elide: Text.ElideRight; textFormat: Text.PlainText; text: cr.view.membersLine(ct.modelData); font.family: cr.th.font; font.pixelSize: 12; color: cr.th.textSecondary }
                    Text { id: dateText; x: ct.width - 16 - implicitWidth; y: 43; height: 16; textFormat: Text.PlainText; text: cr.view.chatDate(ct.modelData.last_message); font.family: cr.th.font; font.pixelSize: 12; color: cr.th.textSecondary }
                }
            }
            Repeater {
                model: cr.row.kind === "channels" ? cr.row.items : []
                Tile {
                    id: cht
                    required property var modelData
                    onActivated: cr.view.openChannel(modelData.thread, modelData.name, "", "", [])
                    Accessible.name: qsTr("%1 channel in %2 team. Press enter to select the card.").arg(modelData.name).arg(modelData.team)
                    Avatar { x: 16; y: 24; size: 32; square: true; squareRadius: 4; name: cht.modelData.team; photoId: cht.modelData.group ? "team:" + cht.modelData.group : "" }
                    Text { x: 60; y: 18; width: cht.width - 76; height: 20; elide: Text.ElideRight; textFormat: Text.StyledText; text: cr.view.bold(cht.modelData.name); font.family: cr.th.font; font.pixelSize: 14; color: cr.th.text }
                    Text { x: 60; y: 40; width: cht.width - 76; height: 16; elide: Text.ElideRight; textFormat: Text.PlainText; text: cht.modelData.team; font.family: cr.th.font; font.pixelSize: 12; color: cr.th.textSecondary }
                }
            }
        }
    }

    // A card: white, radius 8, Fluent shadow 2; Tab reaches it (and scrolls
    // it into view), and a click, Enter or Space opens it.
    component Tile: FluentSurface {
        id: t
        signal activated()
        objectName: "carousel-card"
        width: 294; height: 80; depth: 2; radius: 8; color: cr.th.pick("#FFFFFF", "#292929", "#000000")   // SearchView.cardFill
        activeFocusOnTab: true
        Keys.onReturnPressed: activated()
        Keys.onEnterPressed: activated()
        Keys.onSpacePressed: activated()
        // Tab onto a card the strip clips: scroll it into view first.
        onActiveFocusChanged: if (activeFocus) strip.contentX = SearchLayout.carouselReveal(strip.width, cr.row.items.length, cr.spec, strip.contentX, Math.round(x / (cr.spec.card + cr.spec.gap)))
        KeyRing { visible: t.activeFocus; radius: 10; ringColor: cr.ring }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: t.activated() }
        Accessible.role: Accessible.ListItem
        Accessible.onPressAction: activated()
    }
}
