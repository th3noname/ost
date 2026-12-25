pragma ComponentBehavior: Bound
// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

import com.ost.desktop
// What Teams draws under a shared app's card in a chat (measured on winpc
// 2026-11-09, scratchpad ab/chatcard-dump.txt): "Privacy | Terms of use |
// Permissions" (10/14, NeutralForeground2, 1 x 10 dividers 8 either side),
// then Open (brand, 60 wide), View details (outline) and a share button,
// 31 tall. The links come from the app's definition.
Item {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property string appId
    signal details()
    signal permissions()
    signal share()
    signal openApp()
    width: parent ? parent.width : 324
    height: 72

    readonly property var links: { const m = Backends.appHost.appLinksJson ? JSON.parse(Backends.appHost.appLinksJson) : ({}); return m[appId] || null }
    Component.onCompleted: if (!links && appId) Backends.appHost.appLinksLoad(appId)

    component SmallLink: Text {
        id: sl
        property string url
        signal activated()
        height: 14
        font.family: root.th.font; font.pixelSize: 10; color: root.th.textStrong
        font.underline: slHover.hovered
        HoverHandler { id: slHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: { if (sl.url) Backends.core.openExternal(sl.url); sl.activated() } }
        Accessible.role: Accessible.Link
        Accessible.name: text
    }
    Row {
        y: 10; height: 14; spacing: 8
        SmallLink { visible: !!root.links && !!root.links.privacy; text: qsTr("Privacy"); url: root.links ? root.links.privacy : "" }
        Rectangle { visible: !!root.links && !!root.links.privacy; y: 2; width: 1; height: 10; color: root.th.stroke }
        SmallLink { visible: !!root.links && !!root.links.terms; text: qsTr("Terms of use"); url: root.links ? root.links.terms : "" }
        Rectangle { visible: !!root.links && !!root.links.terms; y: 2; width: 1; height: 10; color: root.th.stroke }
        SmallLink { text: qsTr("Permissions"); onActivated: root.permissions() }
    }
    Row {
        y: 41; spacing: 8
        Rectangle {
            id: hcFill1
            width: 60; height: 31.33; radius: 4
            color: openHover.hovered ? root.th.brandHover : root.th.brandFill
            Text { anchors.centerIn: parent; text: qsTr("Open"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill1, root.th.textOnBrand) }
            HoverHandler { id: openHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.openApp() }
            Accessible.role: Accessible.Button; Accessible.name: qsTr("Open")
        }
        Row {
            spacing: 0
            Rectangle {
                id: hcFill2
                width: 101; height: 31.33; radius: 4
                color: vdHover.hovered ? root.th.menuHover : "transparent"
                border.width: 0.67; border.color: vdHover.hovered ? root.th.strokeHover : root.th.stroke
                Text { anchors.centerIn: parent; text: qsTr("View details"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill2, root.th.text) }
                HoverHandler { id: vdHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.details() }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("View details")
            }
            Rectangle {
                id: hcFill3
                width: 32; height: 31.33; radius: 4
                color: shHover.hovered ? root.th.menuHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "share-20"; size: 20; color: root.th.onFill(hcFill3, root.th.textStrong) }
                HoverHandler { id: shHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.share() }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Share")
            }
        }
    }
}
