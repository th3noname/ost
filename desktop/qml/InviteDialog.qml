// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import QtQuick.Controls

// Teams' "Invite people to join you" (share-meeting-invite-dialog, measured
// on winpc): 400 wide, padding 24, radius 8; a click outside closes it.
// "Copy meeting link" copies the meeting's link and shows "Copied to
// clipboard" for 2 s; "Add participants" (only while People is closed:
// Teams' useShareResources drops it when the roster is open) opens People;
// "Share via default email" opens a mail with Teams' subject and text.
// Opened on landing in your Meet now (Teams' ShareMeetingInviteDialog with
// isOpeningOnLanding, measured on winpc 2026-11-27: 400 x 274 over the
// v0 dialog backdrop, rgba(37, 36, 35, 0.75), the window dimmed).
Popup {
    id: root
    /// The window's theme, typed: read it as root.th.<token> (TASK-0666).
    readonly property Theme th: theme
    property string link: ""
    /// People is open (Teams' isRosterOpen).
    property bool rosterOpen: false
    signal addParticipants()
    readonly property bool showAdd: !rosterOpen
    parent: Overlay.overlay
    // Teams' dialog (a Fluent v0 ui-dialog) has margin-top 50 in its overlay,
    // a full-window flex column centred both ways, so it sits 25 below the
    // centre: y 234 in a 692 tall window (26334 on testpc2, 2026-12-12).
    x: ((parent ? parent.width : 0) - width) / 2
    y: ((parent ? parent.height : 0) - height) / 2 + 25
    width: 400; height: showAdd ? 274 : 218
    padding: 0
    property bool dimmed: false
    modal: dimmed; focus: true
    Overlay.modal: Rectangle { color: Qt.rgba(37 / 255, 36 / 255, 35 / 255, 0.75) }
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    background: FluentSurface { depth: 4; radius: 8; color: root.th.surface }
    property bool copied: false
    Timer { id: copiedTimer; interval: 2000; onTriggered: root.copied = false }
    onClosed: { copied = false; dimmed = false }
    /// Open as Teams does when you land in your Meet now alone.
    function openOnLanding() { dimmed = true; open() }

    Text {
        x: 24; y: 24; height: 22; verticalAlignment: Text.AlignVCenter
        text: qsTr("Invite people to join you")
        font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold
        color: root.th.text
    }
    Text {
        x: 24; y: 46; height: 20; verticalAlignment: Text.AlignVCenter
        text: qsTr("Copy and share the link to invite someone.")
        font.family: root.th.font; font.pixelSize: 14
        color: root.th.text
    }
    Rectangle {
        id: hcFill1
        x: 352; y: 21; width: 32; height: 32; radius: 4
        color: closeHover.hovered ? root.th.menuHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: "dismiss-16"; size: 16; color: root.th.onFill(hcFill1, root.th.text) }
        HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.close() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Close")
    }
    InviteButton {
        y: 90
        icon: root.copied ? "invite-check-16" : "invite-link-16"
        label: root.copied ? qsTr("Copied to clipboard") : qsTr("Copy meeting link")
        onClicked: {
            if (root.copied) return
            Backends.core.copyText(root.link)
            root.copied = true
            copiedTimer.restart()
        }
    }
    InviteButton {
        y: 146
        visible: root.showAdd
        icon: "person-add-16"
        label: qsTr("Add participants")
        onClicked: { root.close(); root.addParticipants() }
    }
    InviteButton {
        y: root.showAdd ? 202 : 146
        icon: "invite-mail-16"
        label: qsTr("Share via default email")
        onClicked: Backends.core.openExternal("mailto:?subject=" + encodeURIComponent(qsTr("Join Teams meeting in progress"))
            + "&body=" + encodeURIComponent(qsTr("You're invited to join a Microsoft Teams meeting\r\n\r\nUse the link below to join\r\n%1").arg(root.link)))
    }

    // Teams' invite options: 352 x 48, white with a 0.67 NeutralStroke1
    // edge and a depth-4 shadow, the 16 px glyph at 17.7, the label at 46.7.
    component InviteButton: Item {
        id: ib
        /// The window's theme, typed: read it as ib.th.<token> (TASK-0666).
        readonly property Theme th: theme
        property string icon
        property string label
        signal clicked()
        x: 24; width: 352; height: 48
        FluentSurface { anchors.fill: parent; depth: 4; radius: 4; color: ibHover.hovered ? ib.th.menuHover : ib.th.surface; borderColor: ib.th.stroke }
        FluentIcon { x: 17.7; anchors.verticalCenter: parent.verticalCenter; name: ib.icon; size: 16; color: ib.th.text }
        Text {
            x: 46.7; anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            text: ib.label
            font.family: ib.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
            color: ib.th.text
        }
        HoverHandler { id: ibHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: ib.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: ib.label
    }
}
