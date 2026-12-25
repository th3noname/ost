// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Edit channel (Teams' edit-channel dialog, measured on winpc 2026-11-09):
// 600 wide, padding 24, radius 8.
// - "Edit the <b>{name}</b> channel" (20/28 semibold, the name black).
// - General: "This is the first-created channel in the team. …" with
//   "Learn about first-created channels"; the name stays General ("Using
//   General will display the channel at the top of the team instead of
//   alphabetically."). Other channels: the name and a Description.
// - "Channel name" with its red *, the field (32, #F5F5F5, radius 4, 50
//   characters, "Letters, numbers, and spaces are allowed"), Teams' name
//   rules under it.
// - Layout ("Channel owners can change this at any time"): two cards
//   (157.3 x 167.3, 12 apart, radius 6, a 0.67 px #D1D1D1 line, padding
//   6 8): the 140 x 80 picture, the name (14/20) with the radio (16) at the
//   card's end, what it is (10/14); Threads carries "New".
// - Cancel and Save (96 x 31.3); Save once something changed.
// Saving patches the channel through the middle tier (displayName,
// description, chatModalityType), as Teams does.
Popup {
    id: dlg
    // (No meeting's people: a channel; what is typed in it stays when a
    // meeting's masking tightens. TASK-0642.)
    property bool keepOnMasking: true
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property string teamId: ""
    property var channel: ({})
    property string name: ""
    property string description: ""
    property string layout: "PostReply"
    property bool saving: false
    property string failure: ""
    readonly property bool general: channel.general === true
    readonly property string nameError: {
        const n = name.trim()
        if (general || !n) return ""
        if (n.startsWith("_") || n.startsWith(".")) return qsTr("Channel name cannot start with an underscore (_) or a period (.)")
        if (/[~#%&*{}+\/\\:<>?|'"]/.test(n) || n.indexOf("..") >= 0) return qsTr("We don't support these characters: ~#%&*{}+/\\:<>?|'\"..")
        if (n.endsWith(".")) return qsTr("Channel name cannot end with a period (.)")
        if (/https?:\/\/|www\./i.test(n)) return qsTr("Links are not allowed in the channel name")
        if (n.toLowerCase() === "general") return qsTr("General can only be used for the first-created channel in a team. Try another name.")
        return ""
    }
    readonly property string descriptionError: /https?:\/\/|www\./i.test(description) ? qsTr("Links are not allowed in the channel description") : ""
    readonly property bool changed: (!general && name.trim() !== (channel.name || ""))
        || (!general && description !== (channel.description || ""))
        || layout !== (channel.layout || "PostReply")
    readonly property bool canSave: changed && !saving && !nameError && !descriptionError && (general || name.trim().length > 0)

    function start(c) {
        channel = c; name = c.name || ""; description = c.description || ""
        layout = c.layout || "PostReply"; saving = false; failure = ""
        open()
    }
    function save() {
        const change = {}
        if (!general && name.trim() !== channel.name) change.displayName = name.trim()
        if (!general && description !== (channel.description || "")) change.description = description
        if (layout !== (channel.layout || "PostReply")) change.chatModalityType = layout
        saving = true; failure = ""
        Backends.chat.channelAction("edit", teamId, channel.id, JSON.stringify(change))
    }
    Connections {
        target: Backends.chat
        function onChannelActionResultChanged() {
            const r = JSON.parse(Backends.chat.channelActionResult || "{}")
            if (r.op !== "edit" || r.channel !== dlg.channel.id) return
            dlg.saving = false
            if (r.ok) dlg.close()
            else dlg.failure = /409|conflict|already/i.test(r.error || "") ? qsTr("Channel name is already taken.") : qsTr("Something went wrong on our end. Please try again.")
        }
    }

    anchors.centerIn: Overlay.overlay
    modal: true; width: 600; padding: 24
    height: Math.min(implicitHeight, (Overlay.overlay ? Overlay.overlay.height : 680))
    background: FluentSurface { depth: 64; radius: 8; color: dlg.th.surface }

    component LayoutCard: Rectangle {
        id: lc
        property string key
        property string picture
        property string label
        property string hint
        property bool isNew: false
        readonly property bool chosen: dlg.layout === key
        width: 157.3; height: 167.3; radius: 6
        color: "transparent"
        border.color: lcHover.hovered ? dlg.th.textSecondary : dlg.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
        Image {
            x: 8.6; y: 6.6; width: 140; height: 80
            source: visible ? "../assets/illustrations/channel-layout-" + lc.picture + (dlg.th.dark ? "-dark" : "") + ".svg" : ""
            sourceSize: Qt.size(280, 160)
        }
        Rectangle {
            id: hcFill1
            visible: lc.isNew
            x: 17; y: 2; height: 20; radius: 10
            width: newText.implicitWidth + 12
            color: dlg.th.brandFill
            Text { id: newText; anchors.centerIn: parent; text: qsTr("New"); font.family: dlg.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: dlg.th.onFill(hcFill1, "white") }
        }
        Text { x: 8.6; y: 92.6; textFormat: Text.PlainText; text: lc.label; font.family: dlg.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: lc.chosen ? dlg.th.text : dlg.th.textSecondary }
        Rectangle {
            x: 133.3; y: 92; width: 16; height: 16; radius: 8
            color: "transparent"
            border.color: lc.chosen ? dlg.th.brand : dlg.th.textSecondary; border.width: 0.67
            Rectangle { visible: lc.chosen; anchors.centerIn: parent; width: 10; height: 10; radius: 5; color: dlg.th.brand }
        }
        Text {
            x: 8.6; y: 118.6; width: 140; wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: lc.hint
            font.family: dlg.th.font; font.pixelSize: 10; lineHeight: 14; lineHeightMode: Text.FixedHeight
            color: lc.chosen ? dlg.th.text : dlg.th.textSecondary
        }
        HoverHandler { id: lcHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: dlg.layout = lc.key }
        Accessible.role: Accessible.RadioButton
        Accessible.checked: chosen
        Accessible.name: label
    }

    contentItem: Column {
        spacing: 0
        Text {
            width: parent.width
            textFormat: Text.StyledText
            text: qsTr("Edit the <b>%1</b> channel").arg(dlg.th.esc(dlg.channel.name || ""))
            font.family: dlg.th.font; font.pixelSize: 20; font.weight: Font.DemiBold
            lineHeight: 28; lineHeightMode: Text.FixedHeight
            color: dlg.th.text
        }
        Item { width: 1; height: 10.6 }
        Text {
            visible: dlg.general
            width: parent.width - 30; wrapMode: Text.Wrap
            textFormat: Text.StyledText
            text: qsTr("This is the first-created channel in the team. It uses the team description, and it’s automatically shown for all members in their lists") + " <a href=\"https://go.microsoft.com/fwlink/?linkid=2275168\">" + qsTr("Learn about first-created channels") + "</a>"
            font.family: dlg.th.font; font.pixelSize: 14; color: dlg.th.text
            linkColor: dlg.th.brandForeground1
            onLinkActivated: link => Backends.core.openExternal(link)
        }
        Item { width: 1; height: 4 }
        Row {
            spacing: 0
            Text { text: qsTr("Channel name"); font.family: dlg.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: dlg.th.text }
            Text { leftPadding: 4; text: "*"; font.family: dlg.th.font; font.pixelSize: 12; color: dlg.th.pick("#D13438", "#DC626D", "#FFFFFF") }
        }
        Item { width: 1; height: 3 }
        Rectangle {
            width: parent.width; height: 32; radius: 4
            color: dlg.th.pick("#F5F5F5", "#1F1F1F", "#000000")
            TextInput {
                id: nameField
                anchors.fill: parent; leftPadding: 12; rightPadding: 12
                verticalAlignment: TextInput.AlignVCenter
                text: dlg.name
                readOnly: dlg.general
                maximumLength: 50
                onTextEdited: dlg.name = text
                font.family: dlg.th.font; font.pixelSize: 14
                color: dlg.th.text
                clip: true
                Text { visible: !nameField.text; x: 12; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Letters, numbers, and spaces are allowed"); font: nameField.font; color: dlg.th.textTertiary }
                Accessible.name: qsTr("Channel name")
            }
            Rectangle {
                anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: nameField.activeFocus ? 2 : 0
                color: dlg.nameError ? dlg.th.danger : dlg.th.brand
            }
        }
        Text {
            width: parent.width; wrapMode: Text.Wrap
            visible: text.length > 0
            textFormat: Text.PlainText
            text: dlg.nameError || (dlg.general ? qsTr("Using General will display the channel at the top of the team instead of alphabetically.") : "")
            font.family: dlg.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
            color: dlg.nameError ? dlg.th.danger : dlg.th.text
        }
        // Other channels: a description.
        Column {
            visible: !dlg.general
            width: parent.width
            Item { width: 1; height: 20 }
            Text { text: qsTr("Description"); font.family: dlg.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: dlg.th.text }
            Item { width: 1; height: 3 }
            Rectangle {
                width: parent.width; height: Math.max(64, descField.contentHeight + 12); radius: 4
                color: dlg.th.pick("#F5F5F5", "#1F1F1F", "#000000")
                TextEdit {
                    id: descField
                    x: 12; y: 6; width: parent.width - 24
                    text: dlg.description
                    onTextChanged: if (text !== dlg.description) dlg.description = text
                    wrapMode: TextEdit.Wrap
                    font.family: dlg.th.font; font.pixelSize: 14
                    color: dlg.th.text
                    Text { visible: !descField.text; text: qsTr("Help others find the right channel by providing a description"); font: descField.font; color: dlg.th.textTertiary }
                    Accessible.name: qsTr("Description")
                }
            }
            Text {
                visible: !!dlg.descriptionError
                textFormat: Text.PlainText
                text: dlg.descriptionError
                font.family: dlg.th.font; font.pixelSize: 12; color: dlg.th.danger
            }
        }
        Item { width: 1; height: 24 }
        Text { text: qsTr("Layout"); font.family: dlg.th.font; font.pixelSize: 12; font.weight: Font.Bold; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: dlg.th.text }
        Text { text: qsTr("Channel owners can change this at any time"); font.family: dlg.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: dlg.th.text }
        Item { width: 1; height: 10 }
        Row {
            x: 2; spacing: 12
            LayoutCard { key: "Conversational"; picture: "conversational"; label: qsTr("Threads"); hint: qsTr("Looks like chat with replies on the side in threads. Good for back-and-forth discussions."); isNew: true }
            LayoutCard { key: "PostReply"; picture: "post-reply"; label: qsTr("Posts"); hint: qsTr("Posts reorder by most recent reply. Good for forums and announcements.") }
        }
        Text {
            visible: !!dlg.failure
            topPadding: 12
            textFormat: Text.PlainText
            text: dlg.failure
            font.family: dlg.th.font; font.pixelSize: 12; color: dlg.th.danger
        }
        Item { width: 1; height: 32 }
        Row {
            anchors.right: parent.right
            spacing: 8
            Rectangle {
                id: hcFill2
                width: 96; height: 31.3; radius: 4
                color: cancelHover.hovered ? dlg.th.rowHover : dlg.th.surface
                border.color: dlg.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
                Text { anchors.centerIn: parent; text: qsTr("Cancel"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.onFill(hcFill2, dlg.th.text) }
                HoverHandler { id: cancelHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: dlg.close() }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Cancel")
            }
            Rectangle {
                id: hcFill3
                width: 96; height: 31.3; radius: 4
                color: !dlg.canSave ? dlg.th.pick("#F0F0F0", "#141414", "#000000") : saveHover.hovered ? dlg.th.brandHover : dlg.th.brandFill
                Text { anchors.centerIn: parent; text: qsTr("Save"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.onFill(hcFill3, dlg.canSave ? "white" : dlg.th.disabled) }
                HoverHandler { id: saveHover; cursorShape: dlg.canSave ? Qt.PointingHandCursor : Qt.ArrowCursor }
                TapHandler { enabled: dlg.canSave; onTapped: dlg.save() }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Save")
            }
        }
    }
}
