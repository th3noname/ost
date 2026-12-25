// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick

// A profile card's quick messages to its person that didn't send
// (QuickMessageSender's `unsent`, TASK-0951): "Failed to send." with Retry
// and Delete, as a chat's failed message has, each kept until sent again or
// deleted. One list, shown by both of the card's overviews (a work card's
// and a Teams free or personal account's), so a kept message is never out
// of reach (ProfileCard.qml; desktop/tests/tst_profile_card_unsent.qml).
Column {
    id: root
    required property Theme th
    // Main.qml's QuickMessageSender: unsent, retry(u), drop(u).
    property var sender: null
    // The card's person.
    property string mri: ""
    readonly property var messages: sender && mri ? sender.unsent.filter(u => u.mri === root.mri) : []

    Repeater {
        model: root.messages
        delegate: Row {
            id: unsentRow
            required property var modelData
            spacing: 12
            height: 28
            Text {
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, 520); elide: Text.ElideRight
                text: unsentRow.modelData.text
                textFormat: Text.PlainText
                font.family: root.th.font; font.pixelSize: 14; color: root.th.text
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Failed to send.", "messaging:kmkig6iv")
                font.family: root.th.font; font.pixelSize: 12; color: root.th.redForeground1
                Accessible.role: Accessible.StaticText; Accessible.name: text
            }
            LinkButton { text: qsTr("Retry", "calling:kacnl7fw9"); onClicked: root.sender.retry(unsentRow.modelData) }
            LinkButton { text: qsTr("Delete", "settings:k77lelyx4"); onClicked: root.sender.drop(unsentRow.modelData) }
        }
    }

    component LinkButton: Text {
        id: lb
        signal clicked()
        anchors.verticalCenter: parent.verticalCenter
        height: 20; verticalAlignment: Text.AlignVCenter
        font.family: root.th.font; font.pixelSize: 14
        // (Which of Retry or Delete has the keyboard.)
        font.underline: lbh.hovered || lb.activeFocus
        color: lbh.hovered ? root.th.brandHover : root.th.brandForeground1
        HoverHandler { id: lbh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: lb.clicked() }
        // (By keyboard too, as main's buttons are: TASK-0857.)
        activeFocusOnTab: true
        Keys.onReturnPressed: lb.clicked()
        Keys.onEnterPressed: lb.clicked()
        Keys.onSpacePressed: lb.clicked()
        Accessible.role: Accessible.Button
        Accessible.name: text
    }
}
