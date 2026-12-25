// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Effects

// A meeting whose updates don't reach OST (TASK-0876): who joins or
// leaves, mutes and a recorder's state come only as pushes, so without
// them OST can't show whether the meeting is being recorded, and says so.
// The backend sets `missing` when none has come since the meeting let us
// in, or the call's push address stopped being the live one
// (roster_push_watch.rs); a push clears it, and the notice goes with it.
// Shown only in a meeting we're in (never a 1:1 or group call, never in
// the lobby). A screen reader is told once each time it turns on. The
// call notices' card (MutedNotice.qml's look: 320 wide, the 20 px icon at
// 12.7, dismiss at 290.7), with the text wrapped beside the icon.
Item {
    id: root
    /// The window's theme (handed in: the card reads no globals of its own).
    property var th
    /// The meeting's updates are missing (callBackend.callRosterPushesMissing).
    property bool missing: false
    /// The call shown is a meeting (not a 1:1 or group call).
    property bool meeting: false
    /// The call is connected (not held in the lobby, not joining).
    property bool connected: false
    /// Dismissed while it showed; it comes back the next time it turns on.
    property bool dismissedNow: false
    /// Where it sits: under the call bar, and below the recording notice
    /// while that shows (its height, else 0), so it comes in addition to
    /// it, never over it.
    property real topY: 0
    property real underHeight: 0
    y: topY + (underHeight > 0 ? underHeight + 8 : 0)
    /// Told (to the window's screen reader announcer) each time it turns on.
    signal announce(string text)
    readonly property bool shown: missing && meeting && connected
    readonly property string message: qsTr("OST isn't getting updates about this meeting, so it can't show whether it's being recorded.")
    onShownChanged: {
        if (shown) announce(message)
        else dismissedNow = false
    }
    visible: shown && !dismissedNow
    width: 320
    height: Math.max(45.33, body.height + 25.4)
    RectangularShadow { anchors.fill: surface; radius: 8; offset.y: 0.6; blur: 1.8; color: Qt.rgba(0, 0, 0, 0.11) }
    RectangularShadow { anchors.fill: surface; radius: 8; offset.y: 3.2; blur: 7.2; color: Qt.rgba(0, 0, 0, 0.13) }
    Rectangle {
        id: surface
        anchors.fill: parent
        radius: 8
        color: root.th.quoteFill
        border.color: root.th.quoteBorder; border.width: 0.67
    }
    FluentIcon { x: 12.7; y: 12.7; name: "alert-warning-16-filled"; size: 20; color: root.th.text }
    Text {
        id: body
        x: 40.7; y: 12.7; width: 290.7 - 8 - x
        wrapMode: Text.Wrap
        lineHeight: 20; lineHeightMode: Text.FixedHeight
        textFormat: Text.PlainText
        text: root.message
        font.family: root.th.font; font.pixelSize: 14
        color: root.th.text
    }
    Item {
        objectName: "rosterPushNoticeDismiss"
        x: 290.7; y: 14.7; width: 16; height: 16
        FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.textSecondary }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.dismissedNow = true }
        // (By keyboard too: a Tab stop, Enter or Space dismisses it.)
        activeFocusOnTab: true
        Keys.onReturnPressed: root.dismissedNow = true
        Keys.onEnterPressed: root.dismissedNow = true
        Keys.onSpacePressed: root.dismissedNow = true
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Dismiss")
        Accessible.onPressAction: root.dismissedNow = true
    }
    Accessible.role: Accessible.AlertMessage
    Accessible.name: root.message
}
