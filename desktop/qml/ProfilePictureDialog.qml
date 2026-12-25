// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic
import QtQuick.Dialogs

// A personal account's Your profile ▸ Change profile picture (Teams for
// personal use's edit-avatar dialog, measured on teams.live.com
// 2026-11-29, TASK-0386): 638 x 504, radius 8, padding 27 32 32;
// "Profile picture" (18 bold); your 196 px picture in the middle (y 124);
// Upload (102 x 32, its upload glyph) and Remove (108 x 32, a bin) under
// it (y 336, 14 apart, subtle buttons); then "Changes will be reflected in
// your Microsoft account." (14) with Close and Save (96 x 32 each) at the
// bottom (y 432). A chosen PNG or JPEG (at most 4 MB) shows in place of
// the picture and Remove greys out; Remove shows your initials; Save sends
// it (PATCH or DELETE {mt}/beta/users/profilePicture), Close drops it.
Popup {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    parent: Overlay.overlay
    modal: true; focus: true
    padding: 0
    width: 638; height: 504
    anchors.centerIn: Overlay.overlay
    closePolicy: Popup.CloseOnEscape
    background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
    Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }

    /// A work account's (the profile flyout's avatar, measured on Teams
    /// desktop 2026-12-09): "Change your profile picture", "It’ll be updated
    /// for all of your Microsoft 365 apps.", Upload 98 and Remove 104 wide
    /// at 211, Close and Save at 358 and 472.
    property bool work: false
    /// The chosen picture (file URL), or "" for none.
    property string chosen: ""
    /// Remove pressed: Save takes the picture away.
    property bool removing: false
    property bool saving: false
    /// "", "tooBig", "format", "resolution" or "save".
    property string error: ""
    property int seq: 0
    readonly property string reqId: "profilePicture" + seq
    property string pending: ""
    readonly property bool dirty: chosen.length > 0 || removing

    onAboutToShow: { chosen = ""; removing = false; saving = false; error = "" }
    function choose(url) {
        error = ""
        pending = "check"; seq++
        Backends.core.eventsRequest("tflCheckPicture", reqId, JSON.stringify({ path: String(url) }))
        candidate = String(url)
    }
    property string candidate: ""
    function save() {
        if (!dirty || saving) return
        saving = true; error = ""
        pending = "save"; seq++
        if (removing) Backends.core.eventsRequest("tflRemovePicture", reqId, "{}")
        else Backends.core.eventsRequest("tflSetPicture", reqId, JSON.stringify({ path: chosen }))
    }
    Connections {
        target: Backends.core
        function onEventsReply(id, json) {
            if (id !== root.reqId) return
            let v = {}
            try { v = JSON.parse(json) } catch (e) { v = { error: "Bad reply" } }
            if (root.pending === "check") {
                if (v.ok) { root.chosen = root.candidate; root.removing = false }
                else root.error = v.code || "format"
            } else if (root.pending === "save") {
                root.saving = false
                if (v.ok) root.close()
                else root.error = v.code || "save"
            }
            root.pending = ""
        }
    }
    readonly property string errorText: error === "tooBig" ? qsTr("The image is too big. Please choose an image smaller than 4 MB.")
        : error === "format" ? qsTr("Please use a valid photo file format.")
        : error === "resolution" ? qsTr("The image resolution is too low. Please choose a different image.")
        : error ? qsTr("There was a problem saving the photo. Please try again.") : ""
    function stateForTest() { return { open: root.opened, chosen: chosen, removing: removing, saving: saving, error: error, canSave: dirty && !saving } }

    FileDialog {
        id: files
        title: qsTr("Upload")
        nameFilters: [qsTr("Images") + " (*.png *.jpg *.jpeg)"]
        onAccepted: root.choose(selectedFile)
    }

    contentItem: Item {
        Text {
            x: 32; y: 27
            text: root.work ? qsTr("Change your profile picture") : qsTr("Profile picture")
            font.family: root.th.font; font.pixelSize: 18; font.bold: true; lineHeight: 26; lineHeightMode: Text.FixedHeight; color: root.th.text
            Accessible.role: Accessible.Heading; Accessible.name: text
        }
        // Your picture, the chosen one, or your initials after Remove.
        Item {
            x: (parent.width - 196) / 2; y: 124; width: 196; height: 196
            Avatar {
                anchors.fill: parent; size: 196
                visible: !root.chosen
                name: Backends.core.userName
                photoId: root.removing ? "" : Backends.core.userMri
            }
            Rectangle {
                visible: !!root.chosen
                anchors.fill: parent; radius: width / 2; clip: true
                color: root.th.pick("#E6E6E6", "#3D3D3D", "#000000")
                Image {
                    id: chosenImage
                    anchors.fill: parent
                    source: root.chosen
                    fillMode: Image.PreserveAspectCrop
                    sourceSize: Qt.size(392, 392)
                    asynchronous: true
                    visible: false
                }
                // (Clipped round, as Avatar draws pictures.)
                Canvas {
                    id: chosenCanvas
                    anchors.fill: parent
                    onPaint: {
                        const ctx = getContext("2d"); ctx.reset()
                        if (chosenImage.status !== Image.Ready) return
                        ctx.save(); ctx.beginPath(); ctx.arc(width / 2, height / 2, width / 2, 0, 2 * Math.PI); ctx.clip()
                        const iw = chosenImage.implicitWidth, ih = chosenImage.implicitHeight
                        const s = Math.max(width / iw, height / ih)
                        ctx.drawImage(chosenImage, (width - iw * s) / 2, (height - ih * s) / 2, iw * s, ih * s)
                        ctx.restore()
                    }
                    Connections { target: chosenImage; function onStatusChanged() { chosenCanvas.requestPaint() } }
                }
            }
            Accessible.role: Accessible.Graphic
            Accessible.name: qsTr("Profile picture")
        }
        Row {
            x: root.work ? 211 : 207; y: 336; spacing: 14
            SubtleButton { width: root.work ? 98 : 102; icon: "arrow-upload-20"; label: qsTr("Upload"); enabled: !root.saving; onClicked: files.open() }
            SubtleButton { width: root.work ? 104 : 108; icon: "delete-20"; label: qsTr("Remove"); enabled: !root.saving && !root.removing && !root.chosen; onClicked: { root.removing = true; root.error = "" } }
        }
        Text {
            visible: root.errorText.length > 0
            x: 32; y: 380; width: parent.width - 64
            horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: root.errorText
            font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.redForeground1
            Accessible.role: Accessible.AlertMessage; Accessible.name: text
        }
        Text {
            x: 32; y: 438; width: root.work ? 307 : 330; elide: Text.ElideRight
            text: root.work ? qsTr("It’ll be updated for all of your Microsoft 365 apps.") : qsTr("Changes will be reflected in your Microsoft account.")
            font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
        }
        Rectangle {
            id: closeBtn
            x: root.work ? 358 : 372; y: 432; width: 96; height: 32; radius: 4
            color: closeHover.hovered ? root.th.rowHover : root.th.surface
            border.width: 1; border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF")
            Text { anchors.centerIn: parent; text: qsTr("Close"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(closeBtn, root.th.text) }
            HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.close() }
            Accessible.role: Accessible.Button; Accessible.name: qsTr("Close")
        }
        Rectangle {
            id: saveBtn
            readonly property bool on: root.dirty && !root.saving
            x: root.work ? 472 : 486; y: 432; width: 96; height: 32; radius: 4
            color: !on ? root.th.pick("#F0F0F0", "#404040", "#000000") : saveHover.hovered ? root.th.brandHover : root.th.brandFill
            border.width: root.th.highContrast ? 1 : 0; border.color: "#FFFFFF"
            Text {
                anchors.centerIn: parent
                text: root.saving ? qsTr("Saving...") : qsTr("Save")
                font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                color: saveBtn.on ? root.th.onFill(saveBtn, "white") : root.th.pick("#BDBDBD", "#5C5C5C", "#3FF23F")
            }
            HoverHandler { id: saveHover; enabled: saveBtn.on; cursorShape: Qt.PointingHandCursor }
            TapHandler { enabled: saveBtn.on; onTapped: root.save() }
            Accessible.role: Accessible.Button; Accessible.name: qsTr("Save")
        }
    }

    component SubtleButton: Rectangle {
        id: sb
        property string icon
        property string label
        signal clicked()
        height: 32; radius: 4
        color: sbHover.hovered && sb.enabled ? root.th.rowHover : "transparent"
        opacity: enabled ? 1 : 0.45
        Row {
            anchors.centerIn: parent; spacing: 6
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: sb.icon; size: 20; color: root.th.onFill(sb, root.th.textStrong) }
            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: sb.label; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(sb, root.th.textStrong) }
        }
        HoverHandler { id: sbHover; cursorShape: sb.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor }
        TapHandler { enabled: sb.enabled; onTapped: sb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: sb.label
    }
}
