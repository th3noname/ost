// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Get email address (Teams' channel email dialog, measured on winpc
// 2026-11-09): 600 wide, padding 24, radius 8.
// - "Get email address" (20/28 semibold); the address as "{channel} -
//   {team} <{address}>" in a read-only field (32, #F5F5F5, radius 4,
//   padding 0 12), selected.
// - "Remove email address" (the delete icon) and "Advanced settings" (a
//   chevron), subtle buttons 31.3 tall.
// - Advanced settings: Anyone can send emails to this address / Only
//   members of this team / Only email sent from these domains: with the
//   domains field ("e.g. microsoft.com, gmail.com", 490.7 wide, 60 in).
// - Close and Copy (Save while the settings are open), 96 x 31.3.
// The address comes from the middle tier (made when the channel has none).
Popup {
    id: dlg
    // (No meeting's people: a channel's email; what is typed in it stays when a
    // meeting's masking tightens. TASK-0642.)
    property bool keepOnMasking: true
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property string teamId: ""
    property string teamName: ""
    property var channel: ({})
    property var email: null
    property bool advanced: false
    property string allowed: "members"
    property string domains: ""
    property bool busy: false
    property string failure: ""
    readonly property string shown: email ? (channel.name || "") + " - " + teamName + " <" + email.address + ">" : ""

    function start(c) {
        channel = c; email = null; advanced = false; busy = true; failure = ""
        Backends.chat.channelAction("email", teamId, c.id, "")
        open()
    }
    Connections {
        target: Backends.chat
        function onChannelActionResultChanged() {
            const r = JSON.parse(Backends.chat.channelActionResult || "{}")
            if (r.channel !== dlg.channel.id) return
            if (r.op === "email" || r.op === "email-senders") {
                dlg.busy = false
                if (r.ok && r.data) {
                    if (r.op === "email") dlg.email = r.data
                    else { const e = Object.assign({}, dlg.email || {}); e.allowed = r.data.allowed; e.domains = r.data.domains; dlg.email = e; dlg.advanced = false }
                    dlg.allowed = dlg.email.allowed || "members"
                    dlg.domains = (dlg.email.domains || []).join(", ")
                    Qt.callLater(() => { field.selectAll(); field.forceActiveFocus() })
                } else dlg.failure = qsTr("Something went wrong on our end. Please try again.")
            } else if (r.op === "email-remove") {
                dlg.busy = false
                if (r.ok) dlg.close(); else dlg.failure = qsTr("Something went wrong on our end. Please try again.")
            }
        }
    }

    anchors.centerIn: Overlay.overlay
    modal: true; width: 600; padding: 24
    background: FluentSurface { depth: 64; radius: 8; color: dlg.th.surface }

    component Subtle: Rectangle {
        id: sb
        property string icon
        property string label
        signal clicked()
        width: sbRow.implicitWidth + 24; height: 31.3; radius: 4
        color: sbHover.hovered ? dlg.th.rowHover : "transparent"
        Row {
            id: sbRow
            x: 12; anchors.verticalCenter: parent.verticalCenter; spacing: 6
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 20; name: sb.icon; color: dlg.th.onFill(sb, dlg.th.textStrong) }
            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: sb.label; font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.onFill(sb, dlg.th.textStrong) }
        }
        HoverHandler { id: sbHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { enabled: sb.enabled; onTapped: sb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: label
    }
    component Radio: Item {
        id: rb
        property string key
        property string label
        readonly property bool chosen: dlg.allowed === key
        width: 300; height: 32
        Rectangle {
            x: 8; y: 8; width: 16; height: 16; radius: 8
            color: "transparent"
            border.color: rb.chosen ? dlg.th.brandForeground1 : dlg.th.textSecondary; border.width: 0.67
            Rectangle { visible: rb.chosen; anchors.centerIn: parent; width: 10; height: 10; radius: 5; color: dlg.th.brandForeground1 }
        }
        Text { x: 36; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: rb.label; font.family: dlg.th.font; font.pixelSize: 14; color: rb.chosen ? dlg.th.text : dlg.th.textSecondary }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: dlg.allowed = rb.key }
        Accessible.role: Accessible.RadioButton
        Accessible.checked: chosen
        Accessible.name: label
    }

    contentItem: Column {
        spacing: 0
        Text { text: qsTr("Get email address"); font.family: dlg.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; lineHeight: 28; lineHeightMode: Text.FixedHeight; color: dlg.th.text }
        Item { width: 1; height: 23 }
        Rectangle {
            width: parent.width; height: 32; radius: 4
            color: dlg.th.pick("#F5F5F5", "#1F1F1F", "#000000")
            TextInput {
                id: field
                anchors.fill: parent; leftPadding: 12; rightPadding: 12
                verticalAlignment: TextInput.AlignVCenter
                readOnly: true
                selectByMouse: true
                text: dlg.busy && !dlg.email ? "" : dlg.shown
                font.family: dlg.th.font; font.pixelSize: 14
                color: dlg.th.text
                selectionColor: dlg.th.selectionFill
                selectedTextColor: dlg.th.text
                clip: true
                Accessible.name: qsTr("Email address")
            }
            Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: field.activeFocus ? 2 : 0; color: dlg.th.brand }
        }
        Item { width: 1; height: 10 }
        Subtle { icon: "delete-20"; label: qsTr("Remove email address"); enabled: !!dlg.email && !dlg.busy; onClicked: { dlg.busy = true; Backends.chat.channelAction("email-remove", dlg.teamId, dlg.channel.id, "") } }
        Item { width: 1; height: 10 }
        Subtle { icon: dlg.advanced ? "chevron-down-20" : "chevron-right-20"; label: qsTr("Advanced settings"); onClicked: dlg.advanced = !dlg.advanced }
        Column {
            visible: dlg.advanced
            x: 30; width: parent.width - 30
            Item { width: 1; height: 4 }
            Radio { key: "anyone"; label: qsTr("Anyone can send emails to this address") }
            Radio { key: "members"; label: qsTr("Only members of this team") }
            Radio { key: "domains"; label: qsTr("Only email sent from these domains:") }
            Item { width: 1; height: 10 }
            Rectangle {
                x: 30; width: 490.7; height: 32; radius: 4
                color: dlg.th.surface
                border.color: dlg.th.divider; border.width: 0.67
                TextInput {
                    id: domainField
                    anchors.fill: parent; leftPadding: 12; rightPadding: 12
                    verticalAlignment: TextInput.AlignVCenter
                    enabled: dlg.allowed === "domains"
                    text: dlg.domains
                    onTextEdited: dlg.domains = text
                    font.family: dlg.th.font; font.pixelSize: 14
                    color: enabled ? dlg.th.text : dlg.th.disabled
                    clip: true
                    Text { visible: !domainField.text; x: 12; anchors.verticalCenter: parent.verticalCenter; text: qsTr("e.g. microsoft.com, gmail.com"); font: domainField.font; color: dlg.th.disabled }
                    Accessible.name: qsTr("Domains")
                }
            }
        }
        Text {
            visible: !!dlg.failure
            topPadding: 8
            textFormat: Text.PlainText
            text: dlg.failure
            font.family: dlg.th.font; font.pixelSize: 12; color: dlg.th.danger
        }
        Item { width: 1; height: 24 }
        Row {
            anchors.right: parent.right
            spacing: 8
            Rectangle {
                id: hcFill1
                width: 96; height: 31.3; radius: 4
                color: closeHover.hovered ? dlg.th.rowHover : dlg.th.surface
                border.color: dlg.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
                Text { anchors.centerIn: parent; text: qsTr("Close"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.onFill(hcFill1, dlg.th.text) }
                HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: dlg.close() }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Close")
            }
            Rectangle {
                id: hcFill2
                readonly property bool on: !!dlg.email && !dlg.busy
                width: 96; height: 31.3; radius: 4
                color: !on ? dlg.th.pick("#F0F0F0", "#141414", "#000000") : primaryHover.hovered ? dlg.th.brandHover : dlg.th.brandFill
                Text { anchors.centerIn: parent; text: dlg.advanced ? qsTr("Save") : qsTr("Copy"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.onFill(hcFill2, parent.on ? "white" : dlg.th.disabled) }
                HoverHandler { id: primaryHover; cursorShape: parent.on ? Qt.PointingHandCursor : Qt.ArrowCursor }
                TapHandler {
                    enabled: parent.on
                    onTapped: {
                        if (dlg.advanced) {
                            dlg.busy = true
                            Backends.chat.channelAction("email-senders", dlg.teamId, dlg.channel.id, JSON.stringify({ allowed: dlg.allowed, domains: dlg.domains.split(/[,;\s]+/).filter(d => d) }))
                        } else {
                            Backends.core.copyText(dlg.shown)
                            dlg.close()
                        }
                    }
                }
                Accessible.role: Accessible.Button; Accessible.name: dlg.advanced ? qsTr("Save") : qsTr("Copy")
            }
        }
    }
}
