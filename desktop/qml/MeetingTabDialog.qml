// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import com.ost.desktop

// A channel meeting's added tab: Teams' Rename and Remove dialogs (the
// platform dialog the channel tabs use, Conversation.qml's TabDialog: 600
// wide, padding 24, radius 8, shadow 64; the title row with About and
// Close). Measured on winpc 2026-11-29 on "Design review" (OST Test Team >
// General): Remove reads "Want to remove this tab?" and "The Website (Link)
// tab will be permanently removed." with one Remove button. The change goes
// to the meeting's channel post (`home`, api::tab_add::meeting_post).
Popup {
    id: root
    // (No meeting's people: a tab; what is typed in it stays when a
    // meeting's masking tightens. TASK-0642.)
    property bool keepOnMasking: true
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// "rename" or "remove".
    property string kind: "remove"
    property var tab: null
    property string home: ""
    /// The other tabs' names (a new name must differ).
    property var names: []
    property bool busy: false
    property string failure: ""
    signal about(var tab)
    readonly property string error: {
        if (kind !== "rename") return ""
        const v = field.text, t = v.trim()
        if (t === "") return qsTr("Name is required")
        if (v.length > 128) return qsTr("Tab name cannot exceed %1 characters.").arg(128)
        if (names.map(n => String(n).trim().toLowerCase()).indexOf(t.toLowerCase()) >= 0) return qsTr("You already have a tab with that name. Try a different one.")
        return ""
    }
    function start(k, t, h, others) {
        kind = k; tab = t; home = h; names = others || []; busy = false; failure = ""
        field.text = t ? t.name : ""
        open()
    }
    function setNameForTest(n) { field.text = n }
    readonly property string titleForTest: kind === "rename" ? qsTr("Rename %1").arg(tab ? tab.name : "") : qsTr("Want to remove this tab?")
    function commit() {
        if (busy || error || !tab) return
        busy = true
        Backends.appHost.channelTabChange(kind, "", home, tab.id, kind === "rename" ? field.text.trim() : "")
    }
    Connections {
        target: Backends.appHost
        enabled: root.opened && root.busy
        function onChannelTabResultChanged() {
            const r = JSON.parse(Backends.appHost.channelTabResult || "{}")
            if (r.op !== root.kind || !root.tab || r.tab !== root.tab.id) return
            root.busy = false
            if (r.ok) root.close()
            else root.failure = root.kind === "rename" ? qsTr("Unable to save %1 tab configuration.").arg(root.tab.name) : qsTr("We couldn't remove your tab. Please try later.")
        }
    }
    onOpened: if (kind === "rename") { field.forceActiveFocus(); field.cursorPosition = field.text.length }

    anchors.centerIn: Overlay.overlay
    modal: true; padding: 24; width: 600
    background: FluentSurface { depth: 64; radius: 8 }
    contentItem: Column {
        Item { width: 1; height: 19.4 }
        Item {
            width: parent.width; height: 31.3
            Text {
                anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: root.kind === "rename" ? qsTr("Rename %1").arg(root.tab ? root.tab.name : "") : qsTr("Want to remove this tab?")
                font.family: root.th.font; font.pointSize: 12.285; font.weight: Font.DemiBold; color: root.th.text // 16.38 px
            }
            Row {
                anchors.right: parent.right
                Rectangle {
                    id: aboutButton
                    width: 96; height: 31.3; radius: 4
                    color: aboutHover.hovered ? root.th.menuHover : "transparent"
                    Text { anchors.centerIn: parent; text: qsTr("About"); font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.onFill(aboutButton, root.th.brandLink) }
                    HoverHandler { id: aboutHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.about(root.tab) }
                    Accessible.role: Accessible.Button; Accessible.name: qsTr("About")
                }
                Rectangle {
                    id: closeButton
                    width: 32; height: 31.3; radius: 4
                    color: closeHover.hovered ? root.th.menuHover : "transparent"
                    FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(closeButton, root.th.textStrong) }
                    HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.close() }
                    Accessible.role: Accessible.Button; Accessible.name: qsTr("Close")
                }
            }
        }
        Item { width: 1; height: 20 }
        // Rename: "Tab name", its error at the row's end, the field.
        Item {
            visible: root.kind === "rename"
            width: parent.width; height: 20
            Text { text: qsTr("Tab name"); font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text }
            Text { anchors.right: parent.right; textFormat: Text.PlainText; text: root.error; font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.danger; Accessible.role: Accessible.AlertMessage }
        }
        Item { visible: root.kind === "rename"; width: 1; height: 10 }
        Rectangle {
            visible: root.kind === "rename"
            width: parent.width; height: 32; radius: 4; color: root.th.inputFilled; border.color: root.th.transparentStroke
            TextInput {
                id: field
                x: 12; width: parent.width - 12 - 40; anchors.verticalCenter: parent.verticalCenter
                font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text; clip: true
                selectByMouse: true
                Keys.onReturnPressed: root.commit()
                Keys.onEnterPressed: root.commit()
                Accessible.name: qsTr("Tab name")
            }
            Rectangle { visible: field.activeFocus; anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1; color: root.th.brand }
            FluentIcon {
                anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter
                name: root.error ? "error-circle-20-filled" : "presence-available-20-regular"; size: 20
                color: root.error ? root.th.danger : root.th.brandLink
            }
        }
        // Remove: what goes.
        Text {
            visible: root.kind === "remove"
            width: parent.width; wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: qsTr("The %1 tab will be permanently removed.").arg(root.tab ? root.tab.name : "")
            font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text
        }
        Text {
            width: parent.width; wrapMode: Text.Wrap
            visible: !!root.failure
            textFormat: Text.PlainText
            text: root.failure
            font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.danger
        }
        Item { width: 1; height: 20 }
        Item {
            width: parent.width; height: 31.3
            Rectangle {
                id: primary
                anchors.right: parent.right
                readonly property bool on: !root.busy && !root.error
                width: 96; height: 31.3; radius: 4
                color: !on ? root.th.disabled : ph.hovered ? root.th.brandHover : root.th.brandFill
                Text {
                    anchors.centerIn: parent
                    text: root.kind === "rename" ? qsTr("Save") : root.busy ? qsTr("Removing") : qsTr("Remove")
                    color: root.th.onFill(primary, "white"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold
                }
                HoverHandler { id: ph; cursorShape: primary.on ? Qt.PointingHandCursor : Qt.ArrowCursor }
                TapHandler { enabled: primary.on; onTapped: root.commit() }
                Accessible.role: Accessible.Button
                Accessible.name: root.kind === "rename" ? qsTr("Save") : qsTr("Remove")
            }
        }
    }
}
