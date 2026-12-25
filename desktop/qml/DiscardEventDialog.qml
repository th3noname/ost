// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls

// Outlook's "Discard event", as Teams' event forms ask it before a form
// with changes closes (Teams on the web 2026-12-09; Teams desktop 26334's
// New event, 2026-12-23): 600 x 174, radius 8; "Discard event" 20/600 at
// 25,25; "Are you sure you want to discard this event?" (14/20) at 25,75;
// OK (brand) and Cancel (white, a #D1D1D1 line), 96 x 32, radius 4, 8
// apart, at 117 from the right edge 25 in; OK has the focus. OK:
// discarded once it has closed; Cancel or Esc: dismissed.
Popup {
    id: root
    /// The window's theme.
    required property Theme th
    signal discarded()
    signal dismissed()
    property bool okPressed: false
    function ok() { root.okPressed = true; root.close() }
    parent: Overlay.overlay
    modal: true; dim: true; focus: true
    x: Math.round((parent.width - width) / 2); y: Math.round((parent.height - height) / 2)
    width: 600; height: 174; padding: 0
    closePolicy: Popup.CloseOnEscape
    Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
    onOpened: { root.okPressed = false; okButton.forceActiveFocus() }
    onClosed: {
        const discard = root.okPressed
        root.okPressed = false
        if (discard) root.discarded()
        else root.dismissed()
    }
    background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
    contentItem: Item {
        Text { x: 25; y: 25; text: qsTr("Discard event"); font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.th.text; Accessible.role: Accessible.Heading; Accessible.name: text }
        Text { x: 25; y: 75; width: 550; wrapMode: Text.Wrap; text: qsTr("Are you sure you want to discard this event?"); font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text }
        Row {
            anchors.right: parent.right; anchors.rightMargin: 25; y: 117
            spacing: 8
            DialogButton { id: okButton; label: qsTr("OK"); primary: true; onClicked: root.ok() }
            DialogButton { label: qsTr("Cancel"); onClicked: root.close() }
        }
        Accessible.role: Accessible.Dialog
        Accessible.name: qsTr("Discard event")
    }
    // The event form's button (MeetingForm's FormButton): a Tab stop, Enter
    // or Space presses it, a 2 px ring while it has the focus.
    component DialogButton: Rectangle {
        id: btn
        property string label
        property bool primary: false
        signal clicked()
        width: 96; height: 32; radius: 4
        color: primary ? (btnHover.hovered ? root.th.brandHover : root.th.brandFill)
            : (btnHover.hovered ? root.th.rowHover : root.th.surface)
        border.color: primary ? "transparent" : root.th.stroke
        Text {
            anchors.centerIn: parent
            textFormat: Text.PlainText
            text: btn.label
            font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
            color: root.th.onFill(btn, btn.primary ? "white" : root.th.text)
        }
        HoverHandler { id: btnHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: btn.clicked() }
        activeFocusOnTab: true
        Keys.onReturnPressed: clicked()
        Keys.onEnterPressed: clicked()
        Keys.onSpacePressed: clicked()
        Rectangle { visible: btn.activeFocus; anchors.fill: parent; anchors.margins: -2; radius: btn.radius + 2; color: "transparent"; border.width: 2; border.color: root.th.text }
        Accessible.role: Accessible.Button
        Accessible.name: btn.label
    }
}
