// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

import com.ost.desktop
// Teams' CallHandoffScreen (components-calling-call-handoff-screen bundle,
// Teams 26304; TASK-0408): what the meeting window shows when this
// account's other device took the meeting over with "Transfer to this
// device" (the call ends with code 0 / subCode 5027, Teams'
// isMeetingTransferred). Under the title row, on the window's #F5F5F5:
// the CallTransfer glyph (40 tall in an 80 wide box), then "This device is
// no longer in the meeting." ("... in the call."; with ECS
// enableEndCallOnUserEndpoints off "Meeting has been transferred" / "Call
// has been transferred") at 20/28 regular #252423, centred, 8 apart; after
// 3 s the window goes (onScreenCompleted). Seen on winpc 2026-11-30 when
// OST transferred the meeting from Teams.
Rectangle {
    id: hs
    /// The window's theme, typed: read it as hs.th.<token> (TASK-0666).
    readonly property Theme th: theme
    property bool meeting: true
    signal done()
    color: hs.th.pane
    readonly property color ink: hs.th.pick("#252423", "#FFFFFF", "#FFFFFF")

    // (Teams' default is on, and live it said "This device is no longer in
    // the meeting.".)
    readonly property bool endOnUserEndpoints: Backends.core.ecsSetting("calling", "enableEndCallOnUserEndpoints") !== "false"
    readonly property string text: endOnUserEndpoints
        ? (meeting ? qsTr("This device is no longer in the meeting.") : qsTr("This device is no longer in the call."))
        : (meeting ? qsTr("Meeting has been transferred") : qsTr("Call has been transferred"))

    Timer { running: hs.visible; interval: 3000; onTriggered: hs.done() }

    Column {
        anchors.centerIn: parent
        width: Math.min(implicitWidth, hs.width - 40)
        spacing: 8
        Item {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 80; height: 40
            FluentIcon { anchors.centerIn: parent; name: "call-transfer-20"; size: 40; color: hs.ink }
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            width: Math.min(implicitWidth, hs.width - 40)
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: hs.text
            font.family: hs.th.font; font.pixelSize: 20
            lineHeight: 28; lineHeightMode: Text.FixedHeight
            color: hs.ink
            Accessible.role: Accessible.AlertMessage
            Accessible.name: text
        }
    }
}
