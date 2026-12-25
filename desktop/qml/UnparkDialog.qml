pragma ComponentBehavior: Bound
// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Pick up a parked call (Teams' unpark-call dialog, from its
// `unpark-call-dialog` bundle): a small notification dialog with a code
// field and Cancel / Pick up. Strings from the bundle:
// - Title "Pick up a parked call" (`unpark_call_enter_pickup_code`).
// - Field placeholder / aria "Enter park code" (`aria_label_text_for_park_code`).
// - "Cancel" (secondary) and "Pick up" (primary, disabled while the field
//   is empty; `unpark_call_pickup_button_text`), which calls
//   `startUnparkCall(code, ParkContext.Team)`.
// OST retrieves with `callBackend.unparkCall(code)` (a call to the team park
// server, 4:*11, carrying the pickup code).
Popup {
    id: dlg
    // (No meeting's people: a parked call's code; what is typed in it stays when a
    // meeting's masking tightens. TASK-0642.)
    property bool keepOnMasking: true
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme

    function start() { field.text = ""; open(); Qt.callLater(() => field.forceActiveFocus()) }

    anchors.centerIn: Overlay.overlay
    modal: true; width: 360; padding: 24
    background: FluentSurface { depth: 64; radius: 8; color: dlg.th.surface }

    contentItem: Column {
        spacing: 16
        Text {
            text: qsTr("Pick up a parked call")
            font.family: dlg.th.font; font.pixelSize: 20; font.weight: Font.DemiBold
            color: dlg.th.text
        }
        Rectangle {
            width: parent.width; height: 32; radius: 4
            color: dlg.th.input; border.color: field.activeFocus ? dlg.th.brand : dlg.th.stroke
            TextField {
                id: field
                anchors.fill: parent; leftPadding: 12; rightPadding: 12
                verticalAlignment: Text.AlignVCenter
                font.family: dlg.th.font; font.pixelSize: dlg.th.base; color: dlg.th.text
                placeholderText: qsTr("Enter park code")
                placeholderTextColor: dlg.th.disabled
                background: null
                inputMethodHints: Qt.ImhDigitsOnly
                Accessible.name: qsTr("Enter park code")
                onAccepted: if (text.trim()) pickUp.go()
            }
        }
        Row {
            anchors.right: parent.right
            spacing: 8
            component Btn: Rectangle {
                id: btn
                property string label: ""
                property bool primary: false
                signal go()
                width: Math.max(96, lbl.implicitWidth + 24); height: 31.33; radius: dlg.th.radius
                opacity: enabled ? 1 : 0.5
                color: primary ? (bh.hovered && enabled ? dlg.th.brandHover : dlg.th.brand)
                               : (bh.hovered ? dlg.th.rowHover : dlg.th.input)
                border.color: primary ? "transparent" : dlg.th.stroke
                Text {
                    id: lbl; anchors.centerIn: parent; textFormat: Text.PlainText; text: btn.label
                    font.family: dlg.th.font; font.pixelSize: dlg.th.base; font.weight: Font.DemiBold
                    color: btn.primary ? "white" : dlg.th.text
                }
                HoverHandler { id: bh; enabled: btn.enabled; cursorShape: Qt.PointingHandCursor }
                TapHandler { enabled: btn.enabled; onTapped: btn.go() }
                Accessible.role: Accessible.Button
                Accessible.name: btn.label
            }
            Btn { label: qsTr("Cancel"); onGo: dlg.close() }
            Btn {
                id: pickUp
                label: qsTr("Pick up"); primary: true; enabled: field.text.trim().length > 0
                onGo: { Backends.call.unparkCall(field.text.trim()); dlg.close() }
            }
        }
    }
}
