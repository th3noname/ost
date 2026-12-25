// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

// Teams' call retry screen (calling-retry-screen): what the meeting window
// shows when the service ended the call for a reason, measured on winpc
// 2026-11-10 (denied from the lobby, CSS px in a 1266 x 673 window):
// - the page #F5F5F5; one column centred in the window under its title
//   bar: the alert (the title line, then the description 15 under it),
//   30 px, then the buttons;
// - the title line: the icon (24 px, Fluent regular) 15 px before the
//   title, 18/600 #252423, line 25.7;
// - the description (removed from the meeting, measured too): 14/400
//   #252423, line 20;
// - the buttons 8 apart: Dismiss (96 min x 31.3, padding 5/12, 14/600
//   #242424, a 0.67 px #D1D1D1 border, radius 4, transparent), then the
//   retry button when the call can be rejoined (Rejoin: the same size,
//   #5B5FC7, white).
// The texts and buttons per reason are Teams' (calling.* strings):
// - deniedFromLobby: prohibited icon, "Sorry, but you were denied access
//   to the meeting.", Dismiss;
// - notAdmittedForLongTime: "Sorry, no one has responded to your request
//   to join. Please try again.", Rejoin and Dismiss;
// - removed: "Removed from the meeting", "Someone just removed you from
//   the meeting. You can try to rejoin.", Rejoin and Dismiss;
// - notAllowedToJoinBreakoutRoom (a breakout room that refused us, in the
//   room's window): "You don't have access to this room", "The room isn't
//   open yet, or you might have been assigned to a different one.",
//   Dismiss;
// - callDropped / callDroppedMeeting and networkReconnect /
//   networkReconnectMeeting (TASK-0628, docs/spec/call-and-meeting-window.md
//   §12a2): the call's media went, without or after reconnecting;
// - acceptedElsewhere (TASK-0628): Teams' CallAcceptedElsewhereScreen
//   (components-calling-call-accepted-elsewhere-screen, 26304): the filled
//   call-missed glyph (fontSizeBase600, 24) and "Call was answered by
//   <name>" (else "Call was answered elsewhere") as a bold "larger" h1
//   (24/32), centred, then Dismiss alone (focused); Teams' gaps:
//   gap.medium between them.
Rectangle {
    id: rs
    /// The window's theme, typed: read it as rs.th.<token> (TASK-0666).
    readonly property Theme th: theme
    /// "deniedFromLobby", "notAdmittedForLongTime", "removed",
    /// "notAllowedToJoinBreakoutRoom", ... (`spec`'s keys).
    property string reason: ""
    /// Who answered the call elsewhere ("acceptedElsewhere"), if known.
    property string answeredBy: ""
    signal retry()
    signal dismiss()
    color: rs.th.pane

    readonly property var spec: ({
        deniedFromLobby: { icon: "prohibited-20", title: qsTr("Sorry, but you were denied access to the meeting."), description: "", retry: "" },
        notAdmittedForLongTime: { icon: "", title: qsTr("Sorry, no one has responded to your request to join. Please try again."), description: "", retry: qsTr("Rejoin") },
        removed: { icon: "", title: qsTr("Removed from the meeting"), description: qsTr("Someone just removed you from the meeting. You can try to rejoin."), retry: qsTr("Rejoin") },
        // A breakout room that refused us (403 / 5745): no icon, and not
        // rejoinable (Teams' checkBreakoutRoomsConditions), so Dismiss only.
        notAllowedToJoinBreakoutRoom: { icon: "", title: qsTr("You don't have access to this room"), description: qsTr("The room isn't open yet, or you might have been assigned to a different one."), retry: "" },
        // An email-passcode user the meeting doesn't list (403 / 5861,
        // Teams' isEmailNotInvitedToMeeting). (Teams' "Verify my email"
        // isn't built: Dismiss only.)
        emailNotInvited: { icon: "prohibited-20", title: qsTr("You have been denied access to this meeting based on its settings. You may verify your email to get access to the meeting."), description: "", retry: "" },
        // The call's media path went and didn't come back (Teams' CallDrop
        // / callDropped props, TASK-0628): Rejoin call.
        callDropped: { icon: "call-end", title: qsTr("Your call has dropped"), description: qsTr("The connection has been lost, you may need to call again to connect."), retry: qsTr("Rejoin call") },
        callDroppedMeeting: { icon: "call-end", title: qsTr("Oh dear! Your call has dropped. Please try again."), description: "", retry: qsTr("Rejoin call") },
        // Reconnecting failed (Teams' 2pNetworkReconnectError /
        // NetworkReconnectError: the call-missed glyph, "Call back" for a
        // call, "Rejoin" for a meeting).
        networkReconnect: { icon: "call-missed-20", title: qsTr("Call dropped"), description: qsTr("Sorry we couldn't reconnect your call. Make sure you have an internet connection and try calling back."), retry: qsTr("Call back") },
        networkReconnectMeeting: { icon: "call-missed-20", title: qsTr("Call dropped"), description: qsTr("Sorry we couldn't get you back into the meeting. Make sure you have an internet connection and try to rejoin."), retry: qsTr("Rejoin") },
        // Answered on another device or by someone else on the line
        // (Teams' calling_call_answered_by_on_call_end /
        // calling_call_answered_elsewhere_on_call_end): its own sizes.
        acceptedElsewhere: { icon: "call-missed-24-filled", title: rs.answeredBy !== "" ? qsTr("Call was answered by %1").arg(rs.answeredBy) : qsTr("Call was answered elsewhere"), description: "", retry: "", titleSize: 24, titleLine: 32, bold: true, gap: 12 },
        // A meeting over its capacity (413; TASK-0642): Dismiss only.
        meetingFull: { icon: "", title: qsTr("This meeting is full", "calling:k3l1vogvk"), description: qsTr("Try contacting the organizer for help.", "calling:kckz1kmjl"), retry: "" }
    })[reason] || { icon: "", title: "", description: "", retry: "" }

    Column {
        anchors.centerIn: parent
        width: Math.min(parent.width - 40, implicitWidth)
        spacing: rs.spec.gap || 30
        Column {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 15
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: rs.spec.gap || 15
                FluentIcon {
                    visible: rs.spec.icon !== ""
                    anchors.verticalCenter: parent.verticalCenter
                    name: rs.spec.icon; size: 24; color: rs.th.text
                }
                Text {
                    id: title
                    textFormat: Text.PlainText
                    text: rs.spec.title
                    font.family: rs.th.font; font.pixelSize: rs.spec.titleSize || 18; font.weight: rs.spec.bold ? Font.Bold : Font.DemiBold
                    lineHeight: rs.spec.titleLine || 25.7; lineHeightMode: Text.FixedHeight
                    color: rs.th.text
                    wrapMode: Text.Wrap
                    width: Math.min(implicitWidth, rs.width - 80)
                    Accessible.role: Accessible.Heading
                    Accessible.name: text
                }
            }
            Text {
                visible: text !== ""
                anchors.horizontalCenter: parent.horizontalCenter
                textFormat: Text.PlainText
                text: rs.spec.description
                font.family: rs.th.font; font.pixelSize: 14
                lineHeight: 20; lineHeightMode: Text.FixedHeight
                color: rs.th.text
                horizontalAlignment: Text.AlignHCenter
            }
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 8
            RetryButton { text: qsTr("Dismiss"); onClicked: rs.dismiss() }
            RetryButton { visible: rs.spec.retry !== ""; text: rs.spec.retry; primary: true; onClicked: rs.retry() }
        }
    }

    component RetryButton: Rectangle {
        id: btn
        /// The window's theme, typed: read it as btn.th.<token> (TASK-0666).
        readonly property Theme th: theme
        property string text
        property bool primary: false
        signal clicked()
        width: Math.max(96, label.implicitWidth + 24); height: 31.3; radius: 4
        color: primary ? (h.hovered ? btn.th.brandHover : btn.th.brandFill) : (h.hovered ? btn.th.menuHover : "transparent")
        border.color: primary ? "transparent" : btn.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
        Text {
            id: label
            anchors.centerIn: parent
            textFormat: Text.PlainText
            text: btn.text
            font.family: btn.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
            color: btn.th.onFill(btn, btn.primary ? btn.th.textOnBrand : btn.th.pick("#242424", "#FFFFFF", "#FFFFFF"))
        }
        HoverHandler { id: h; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: btn.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: text
    }
}
