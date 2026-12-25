// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Settings ▸ People ▸ Synced contacts ▸ From your mobile device (Teams for
// personal use's MobileSyncContactsDialog, measured on teams.live.com
// 2026-11-29, TASK-0386): a 600 x 519 dialog (radius 8) with Close (32) at
// its top end; "Sync or import your device contacts using Teams mobile
// app" (14/20 bold, centred, y 79), "Scan the QR code below to get the
// mobile app and follow the steps" (14/20, 320 wide, centred, y 128); the
// 213 px QR code (y 198; #5B5FC7 modules, error correction Q, 4 modules
// of quiet zone, Teams' logo 32 px over the middle with the modules under
// it cleared) of the contact-sync link (`teams.live.com/l/contact-sync/
// <you>?claimCode=…`); and Copy Link (primary, 120 x 32, y 426; its link
// glyph turns into a checkmark once copied). The claim code lasts five
// minutes: then "Your QR code has expired, click Refresh to generate a new
// code." with Refresh.
Popup {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    parent: Overlay.overlay
    modal: true; focus: true
    padding: 0
    width: 600; height: 519
    anchors.centerIn: Overlay.overlay
    closePolicy: Popup.CloseOnEscape
    background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
    Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }

    property string rows: ""
    property string link: ""
    property string error: ""
    property bool copied: false
    property bool expired: false
    property bool loading: false
    property int seq: 0
    readonly property string reqId: "contactSyncQr" + seq

    function load() {
        seq++; rows = ""; link = ""; error = ""; copied = false; expired = false; loading = true
        Backends.core.eventsRequest("tflContactSyncQr", reqId, "{}")
    }
    onAboutToShow: load()
    onClosed: { expiry.stop(); loading = false }
    Connections {
        target: Backends.core
        function onEventsReply(id, json) {
            if (id !== root.reqId) return
            root.loading = false
            let v = {}
            try { v = JSON.parse(json) } catch (e) { v = { error: "Bad reply" } }
            if (v.error) { root.error = v.error; return }
            root.rows = v.rows || ""; root.link = v.link || ""
            expiry.restart()
        }
    }
    // (Teams' claim code lasts five minutes.)
    Timer { id: expiry; interval: 300000; onTriggered: root.expired = true }
    function stateForTest() { return { open: root.opened, modules: rows ? rows.split("\n").length : 0, link: link, expired: expired, copied: copied, error: error } }

    contentItem: Item {
        Rectangle {
            id: closeBtn
            x: 543; y: 25; width: 32; height: 32; radius: 4
            color: closeHover.hovered ? root.th.menuHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(closeBtn, root.th.textStrong) }
            HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.close() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Close")
        }
        Text {
            x: 40; y: 79; width: parent.width - 80
            horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
            text: qsTr("Sync or import your device contacts using Teams mobile app")
            font.family: root.th.font; font.pixelSize: 14; font.bold: true; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
            Accessible.role: Accessible.Heading; Accessible.name: text
        }
        Text {
            x: (parent.width - 320) / 2; y: 128; width: 320
            horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
            text: qsTr("Scan the QR code below to get the mobile app and follow the steps")
            font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
        }
        Item {
            id: codeBox
            x: (parent.width - 213) / 2; y: 198; width: 213; height: 213
            Canvas {
                id: qrCanvas
                anchors.fill: parent
                visible: !root.expired && root.rows.length > 0
                onPaint: {
                    const ctx = getContext("2d")
                    ctx.reset()
                    ctx.fillStyle = "#FFFFFF"; ctx.fillRect(0, 0, width, height)
                    const rows = root.rows ? root.rows.split("\n") : []
                    const n = rows.length
                    if (!n) return
                    const m = width / n
                    // The logo's cleared square (qrcode.react's excavate).
                    const logo = 32, lo = Math.floor((width - logo) / 2 / m), hi = Math.ceil((width + logo) / 2 / m)
                    ctx.fillStyle = "#5B5FC7"
                    for (let y = 0; y < n; y++)
                        for (let x = 0; x < rows[y].length; x++)
                            if (rows[y][x] === "1" && !(x >= lo && x < hi && y >= lo && y < hi)) ctx.fillRect(x * m, y * m, Math.ceil(m), Math.ceil(m))
                }
                Connections { target: root; function onRowsChanged() { qrCanvas.requestPaint() } }
            }
            Image {
                visible: qrCanvas.visible
                anchors.centerIn: parent; width: 32; height: 32; sourceSize: Qt.size(64, 64)
                source: { Backends.core.emoticonsVersion; return Backends.core.picture("https://tflteams.public.onecdn.static.microsoft/evergreen-assets/tfl-onboarding/teams_icon.svg") }
                asynchronous: true
            }
            BusyIndicator { anchors.centerIn: parent; running: root.loading; visible: running }
            Column {
                visible: root.expired || (!!root.error && !root.loading)
                anchors.centerIn: parent; width: parent.width; spacing: 12
                Text {
                    width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                    text: root.expired ? qsTr("Your QR code has expired, click %1 to generate a new code.").arg(qsTr("Refresh"))
                        : qsTr("We've run into an issue")
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
                }
                Rectangle {
                    id: refreshBtn
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: Math.max(96, refreshLabel.implicitWidth + 24); height: 32; radius: 4
                    color: refreshHover.hovered ? root.th.rowHover : root.th.surface
                    border.width: 1; border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF")
                    Text { id: refreshLabel; anchors.centerIn: parent; text: qsTr("Refresh"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(refreshBtn, root.th.text) }
                    HoverHandler { id: refreshHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.load() }
                    Accessible.role: Accessible.Button
                    Accessible.name: refreshLabel.text
                }
            }
        }
        Rectangle {
            id: copyBtn
            x: (parent.width - width) / 2; y: 426
            width: Math.max(120, copyRow.implicitWidth + 24); height: 32; radius: 4
            enabled: root.link.length > 0 && !root.expired
            opacity: enabled ? 1 : 0.5
            color: copyHover.hovered ? root.th.brandHover : root.th.brandFill
            Row {
                id: copyRow
                anchors.centerIn: parent; spacing: 6
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: root.copied ? "checkmark-20" : "link-20"; size: 20; color: root.th.onFill(copyBtn, "white") }
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Copy Link"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(copyBtn, "white") }
            }
            HoverHandler { id: copyHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { Backends.core.copyHtml("", root.link); root.copied = true } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Copy Link")
        }
    }
}
