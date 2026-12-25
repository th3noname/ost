// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Teams' "Report this message" dialog (chat-report-a-concern-v2-dialog,
// measured on this tenant, where only security reporting applies):
// - 600 x 349, radius 8, content 25 in;
// - "Report a security concern" (20/28 semibold), with a Close button;
// - the message as a quote card (name only);
// - "Enter an explanation (optional)": 551 x 52, NeutralStroke2 border,
//   at most 250 characters, with "{n}/250 maximum characters" under it;
// - Teams' notice about sharing with your IT admin and Microsoft, with
//   Learn more;
// - Cancel and Report (96 x 32); "Reporting" while it sends. A failure shows
//   "Report didn't send. Try again.".
Popup {
    id: root
    // (Closed when a meeting's masking tightens: it shows the message and its sender as copied. TASK-0642.)
    property bool keepOnMasking: false
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property var message: null
    modal: true; focus: true
    width: 600; height: 349 + (failed ? 28 : 0)
    padding: 0
    anchors.centerIn: Overlay.overlay
    closePolicy: Popup.CloseOnEscape
    background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
    Overlay.modal: Rectangle { color: root.th.hc("#66000000", "#80000000") }
    readonly property bool sending: Backends.chat.reportResult === "sending"
    readonly property bool failed: Backends.chat.reportResult === "error"
    onOpened: { why.text = ""; why.forceActiveFocus() }
    Connections {
        target: Backends.chat
        function onReportResultChanged() { if (root.opened && Backends.chat.reportResult === "ok") root.close() }
    }

    Text { x: 25; y: 25; height: 28; verticalAlignment: Text.AlignVCenter; text: qsTr("Report a security concern"); font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.th.text }
    Rectangle {
        id: hcFill1
        x: 543; y: 25; width: 32; height: 32; radius: 4
        color: closeHover.hovered ? root.th.menuHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(hcFill1, root.th.textStrong) }
        HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.close() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Close")
    }
    QuoteCard {
        x: 25; y: 68
        showTime: false
        maxWidth: 551
        quote: root.message ? { message_id: root.message.id, sender_mri: root.message.sender_mri, sender_name: root.message.sender, preview: root.message.quote_text || root.message.text } : null
    }
    Rectangle {
        x: 25; y: 139; width: 551; height: 52; radius: 4
        color: root.th.surface; border.color: why.activeFocus ? root.th.brand : root.th.divider
        TextInput {
            id: why
            x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
            maximumLength: 250
            clip: true
            font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text
            Text { visible: !why.text; text: qsTr("Enter an explanation (optional)"); font: why.font; color: root.th.textSecondary }
            Accessible.role: Accessible.EditableText
            Accessible.name: qsTr("Enter an explanation (optional)")
        }
    }
    Text { x: 25; y: 199; height: 16; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: qsTr("%1/%2 maximum characters").arg(why.text.length).arg(250); font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
    Text {
        x: 25; y: 230; width: 551
        wrapMode: Text.Wrap; textFormat: Text.StyledText
        lineHeight: 20; lineHeightMode: Text.FixedHeight
        text: qsTr("Information about this message will be shared with your IT admin and Microsoft. Microsoft may use the information to improve the accuracy of detection. <0>%1</0>").arg(qsTr("Learn more")).replace("<0>", "<a href=\"https://learn.microsoft.com\">").replace("</0>", "</a>")
        linkColor: root.th.brandForeground2
        font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text
        onLinkActivated: link => Backends.core.openExternal(link)
        HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
    }
    Row {
        visible: root.failed
        x: 25; y: 274; spacing: 6
        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "warning-12-filled"; size: 16; color: root.th.redForeground1 }
        Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Report didn't send. Try again."); font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.redForeground1 }
    }
    Row {
        x: 375; y: 293 + (root.failed ? 28 : 0); spacing: 8
        Rectangle {
            id: hcFill2
            width: 96; height: 32; radius: 4
            color: cancelHover.hovered && !root.sending ? root.th.menuHover : root.th.surface; border.color: root.th.stroke
            Text { anchors.centerIn: parent; text: qsTr("Cancel"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(hcFill2, root.sending ? root.th.disabled : root.th.text) }
            HoverHandler { id: cancelHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { enabled: !root.sending; onTapped: root.close() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Cancel")
        }
        Rectangle {
            id: hcFill3
            width: 96; height: 32; radius: 4
            color: root.sending ? root.th.bgDisabled : reportHover.hovered ? root.th.brandHover : root.th.brandFill
            Text { anchors.centerIn: parent; text: root.sending ? qsTr("Reporting") : qsTr("Report"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(hcFill3, root.sending ? root.th.disabledStrong : "white") }
            HoverHandler { id: reportHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { enabled: !root.sending; onTapped: Backends.chat.reportMessage(root.message.id, why.text) }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Report")
        }
    }
}
