// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import QtQuick.Window

// The title row of Teams' child windows (title-bar of the Help window and
// the captions pop-out; measured on winpc, 2026-11-09): 32 tall on the
// window chrome (#EBEBEB), a 0.67
// rgba(0,0,0,0.06) line under it; the title (12/16) 8 in, 7.67 down; at
// the right "Settings and more" (24 x 23.33, 4.42 down, radius 4).
// Its menu (every pop-out's, the pre-join's and the meeting window's;
// Teams 26304 on winpc, 2026-11-29): "Pin window on top" / "Unpin window"
// (Ctrl+Shift+T), a divider, the Zoom row (Zoom out, "(100)%", Zoom in,
// Reset zoom), a divider, "Report a problem" (Ctrl+Alt+Shift+R), which
// here opens OST's feedback form (to its GitHub). The rows are 245.4 wide
// in a 4.67 padded surface, centred under the button (kept in the
// window), as Teams' Fluent menu sits.
// Zoom is the app's one level (Teams' windowcontrols zoom: a pop-out's
// Zoom in zooms the main window and every pop-out alike, 5% steps, kept by
// the main window's `zoomPercent`); this row applies it to its window
// (the window's root item drawn scaled, as the main window's) and takes
// Ctrl+= / Ctrl++ / Ctrl+- / Ctrl+0 there too.
// `leading` holds buttons before the title (the captions' Pop in);
// `trailing` buttons go before Settings and more (the captions' pin).
// Under the row, while this account is in a call on another device, Teams'
// "You're in <title> on another device" banner (OtherDeviceBanner, 36
// tall): the row's height takes it in, so what's anchored under the row
// moves down for it, as Teams' notification area pushes the page down.
Rectangle {
    id: root
    /// The window's theme, typed: read it as root.th.<token> (TASK-0666).
    readonly property Theme th: theme
    property string title: ""
    /// The window kept on top.
    property bool pinned: false
    /// The meeting and pre-join windows' title (Teams' title-bar-title
    /// there): 12 px semibold, 16 in, 8 down (26304 on testpc1 and 26334
    /// on testpc2, 2026-12-12); other child windows keep 8 in, regular.
    property bool meetingTitle: false
    property alias leading: lead.data
    property alias trailing: trail.data
    readonly property real leadingWidth: lead.width
    signal togglePin()
    /// The menu, for tests.
    readonly property var settingsMenu: menu
    function settingsMenuForTest() {
        menu.parent = more
        // Centred under the button, kept 4 inside the window's right edge.
        const w = menu.implicitWidth
        const right = root.width - more.x - 4
        menu.x = Math.min(more.width / 2 - w / 2, right - w)
        menu.y = more.height + 0.33
        menu.open()
    }
    width: parent ? parent.width : 0
    implicitHeight: 32 + otherDevice.height
    height: implicitHeight
    // Teams' window chrome (#EBEBEB, measured).
    color: root.th.chrome

    // The app's zoom (the main window's), applied to this window.
    readonly property var app: typeof window !== "undefined" ? window : null
    readonly property int zoomPercent: app && app.zoomPercent ? app.zoomPercent : 100
    readonly property real zoom: zoomPercent / 100
    readonly property var hostWindow: Window.window
    function applyZoom() {
        const w = hostWindow
        if (!w || !w.contentItem || w === app) return
        const c = w.contentItem
        c.transformOrigin = Item.TopLeft
        c.scale = zoom
        c.width = w.width / zoom
        c.height = w.height / zoom
    }
    onZoomChanged: applyZoom()
    onHostWindowChanged: applyZoom()
    Component.onCompleted: applyZoom()
    Connections {
        target: root.hostWindow
        function onWidthChanged() { Qt.callLater(root.applyZoom) }
        function onHeightChanged() { Qt.callLater(root.applyZoom) }
        function onVisibleChanged() { Qt.callLater(root.applyZoom) }
    }
    function zoomAction(a) {
        if (!app) return
        if (a === "in") app.zoomIn()
        else if (a === "out") app.zoomOut()
        else app.zoomReset()
    }

    Row { id: lead; height: 32 }
    Text {
        x: lead.width + (root.meetingTitle ? 16 : 8); y: root.meetingTitle ? 8 : 7.67; height: 16
        width: Math.min(implicitWidth, trail.x - x - 8)
        elide: Text.ElideRight
        textFormat: Text.PlainText
        text: root.title
        font.family: root.th.font; font.pixelSize: 12
        font.weight: root.meetingTitle ? Font.DemiBold : Font.Normal
        // Teams greys the title while its window is inactive (#BDBDBD).
        color: root.hostWindow && !root.hostWindow.active ? root.th.disabled : root.th.text
    }
    Row {
        id: trail
        anchors.right: more.left; y: 4.42
        height: 23.33
    }
    Rectangle {
        id: more
        anchors.right: parent.right; anchors.rightMargin: 8; y: 4.42
        width: 24; height: 23.33; radius: 4
        color: moreHover.hovered || menu.opened ? root.th.hover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: root.th.onFill(more, root.th.textSecondary) }
        HoverHandler { id: moreHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.settingsMenuForTest() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Settings and more")
    }
    MenuPopup {
        id: menu
        padding: 4.67
        separatorHeight: 8.67
        // Teams' rows are 245.4 wide (its keys fit them).
        implicitWidth: 245.4 + 2 * padding
        items: [{ label: root.pinned ? qsTr("Unpin window") : qsTr("Pin window on top"), icon: "pin-20", keys: "Ctrl+Shift+T" },
                { separator: true },
                { zoom: true, label: qsTr("Zoom"), percent: root.zoomPercent },
                { separator: true },
                { label: qsTr("Report a problem"), icon: "bug-20", keys: "Ctrl+Alt+Shift+R" }]
        onPicked: i => i === 0 ? root.togglePin() : Backends.core.requestFeedback("problem", root.title, "")
        onZoomPicked: a => root.zoomAction(a)
    }
    Shortcut { sequence: "Ctrl+Shift+T"; onActivated: root.togglePin() }
    Shortcut { sequence: "Ctrl+Alt+Shift+R"; onActivated: Backends.core.requestFeedback("problem", root.title, "") }
    Shortcut { sequences: ["Ctrl+=", "Ctrl++"]; onActivated: root.zoomAction("in") }
    Shortcut { sequence: "Ctrl+-"; onActivated: root.zoomAction("out") }
    Shortcut { sequence: "Ctrl+0"; onActivated: root.zoomAction("reset") }
    Rectangle { y: 31.33; width: parent.width; height: root.th.tableBorder; color: Qt.rgba(0, 0, 0, 0.06) }
    readonly property Item otherDeviceBanner: otherDevice
    OtherDeviceBanner { id: otherDevice; y: 32; width: parent.width }
}
