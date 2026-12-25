// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import com.ost.desktop

// Teams for personal use's "Share meeting invite" (after New meeting's Save
// and from the event page's Share; measured on teams.live.com 2026-11-29):
// 600 x 400, radius 8, padding 24: the title 20/28 semibold with Close,
// "Send the meeting link, date, and time to invite others.", "Invitation
// preview:" (12) and the preview in a box (#E0E0E0 line, radius 4, 20 in):
// "<first name> invited you to a Teams Meeting:" (semibold), the title, the
// day, the times and the link "<title> | Microsoft Teams | Meetup-Join";
// then Copy (brand, the copy icon) at the bottom right.
Popup {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property string subject: ""
    property string start: ""
    property string end: ""
    property bool allDay: false
    property string joinUrl: ""
    property string organizer: ""
    parent: Overlay.overlay
    anchors.centerIn: Overlay.overlay
    modal: true; focus: true
    padding: 0
    width: 600; height: 400
    closePolicy: Popup.CloseOnEscape
    background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
    Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }

    readonly property string firstName: String(organizer || "").split(" ")[0]
    // (An all-day event's dates are floating: its own day, not the UTC
    // midnight's local time.)
    function floating(t) { const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(String(t || "")); return m ? new Date(+m[1], +m[2] - 1, +m[3]) : new Date(t) }
    readonly property date s: allDay ? floating(start) : new Date(start)
    readonly property date e: allDay ? floating(end) : new Date(end)
    readonly property string dayLine: isNaN(s) ? "" : s.toLocaleDateString(Qt.locale(), "dddd, MMMM d, yyyy")
    readonly property string timeLine: allDay || isNaN(s) ? "" : root.th.time(s) + " - " + root.th.time(e)
    readonly property string linkText: qsTr("%1 | Microsoft Teams | Meetup-Join").arg(subject)
    function inviteText() {
        return [qsTr("%1 invited you to a Teams Meeting:").arg(firstName), subject, dayLine, timeLine].filter(x => !!x).join("\n") + "\n" + joinUrl
    }
    function inviteHtml() {
        return "<b>" + root.th.esc(qsTr("%1 invited you to a Teams Meeting:").arg(firstName)) + "</b><br><br>" + root.th.esc(subject) + "<br>" + root.th.esc(dayLine)
            + (timeLine ? "<br>" + root.th.esc(timeLine) : "") + "<br><br><a href=\"" + root.th.esc(joinUrl) + "\">" + root.th.esc(linkText) + "</a>"
    }
    function copy() {
        Backends.core.copyText(inviteText())
        root.close()
    }

    Text {
        x: 24; y: 24; width: parent.width - 24 - 64
        text: qsTr("Share meeting invite")
        font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold
        color: root.th.text
    }
    Rectangle {
        id: closeBtn
        x: parent.width - 24 - 32; y: 22; width: 32; height: 32; radius: 4
        color: closeHover.hovered ? root.th.menuHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(closeBtn, root.th.textStrong) }
        HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.close() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Close")
    }
    Text { x: 24; y: 64; text: qsTr("Send the meeting link, date, and time to invite others."); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
    Text { x: 24; y: 98; text: qsTr("Invitation preview:"); font.family: root.th.font; font.pixelSize: 12; color: root.th.text }
    Rectangle {
        x: 24; y: 126; width: parent.width - 48; height: 186; radius: 4
        color: root.th.surface
        border.color: root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF"); border.width: 1
        Column {
            x: 20; y: 20; width: parent.width - 40; spacing: 8
            Text { width: parent.width; textFormat: Text.PlainText; text: qsTr("%1 invited you to a Teams Meeting:").arg(root.firstName); elide: Text.ElideRight; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
            Item { width: 1; height: 6 }
            Text { width: parent.width; textFormat: Text.PlainText; text: root.subject; elide: Text.ElideRight; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
            Text { textFormat: Text.PlainText; text: root.dayLine; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
            Text { visible: !!root.timeLine; textFormat: Text.PlainText; text: root.timeLine; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
            Item { width: 1; height: 6 }
            Text {
                width: parent.width
                textFormat: Text.PlainText
                text: root.linkText
                elide: Text.ElideRight
                font.family: root.th.font; font.pixelSize: 14; font.underline: true
                color: root.th.pick("#4F52B2", "#7F85F5", "#FFFF00")
            }
        }
    }
    Rectangle {
        id: copyBtn
        x: parent.width - 24 - width; y: parent.height - 24 - height
        width: copyRow.implicitWidth + 32; height: 32; radius: 4
        color: copyHover.hovered ? root.th.brandHover : root.th.brandFill
        Row {
            id: copyRow
            anchors.centerIn: parent; spacing: 6
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 20; name: "copy-20"; color: root.th.textOnBrand }
            Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Copy"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(copyBtn, root.th.textOnBrand) }
        }
        HoverHandler { id: copyHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.copy() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Copy")
    }
}
