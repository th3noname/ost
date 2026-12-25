// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Edit {team} team details (Manage team ▸ Settings ▸ Team details ▸ Edit;
// Teams' dialog, measured on winpc 2026-11-09): 600 x 600, padding 24,
// radius 8.
// - "Edit {team} team details" (20/28 semibold); "Collaborate closely with a
//   group of people inside your organization based on project, initiative,
//   or common interest." and "Learn more about teams and channels" (link)
//   36.6 down.
// - "Team name" * 86 down and its filled field (550.7 x 32, "Give your team
//   a name", a check at its end while the name is good) 106.6 down.
// - "Description" 152 down and its 77.3 tall field ("Let people know what
//   this team is all about") 172.6 down.
// - "Privacy" 274 down and its dropdown (327.6 x 30) 298.6 down: Private -
//   Only team owners can add members / Public - Anyone in your organization
//   can join.
// - Cancel / Done (96 x 31.3) at the bottom; Done once something changed.
// Done sends Teams' PATCH of the changed fields.
Popup {
    id: dlg
    // (No meeting's people: a team; what is typed in it stays when a
    // meeting's masking tightens. TASK-0642.)
    property bool keepOnMasking: true
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property string teamId: ""
    property string teamThread: ""
    property var team: ({})
    property bool isPublic: false
    property bool saving: false
    readonly property bool changed: nameField.text.trim() !== (team.name || "") || descField.text !== (team.description || "") || isPublic !== !!team["public"]
    readonly property bool valid: nameField.text.trim().length > 0 && nameField.text.trim().length <= 256

    function start(t) {
        team = t; isPublic = !!t["public"]; saving = false
        nameField.text = t.name || ""; descField.text = t.description || ""
        open(); nameField.forceActiveFocus()
    }
    function done() {
        if (!changed || !valid) return
        const a = {}
        if (nameField.text.trim() !== (team.name || "")) a.name = nameField.text.trim()
        if (descField.text !== (team.description || "")) a.description = descField.text
        if (isPublic !== !!team["public"]) a["public"] = isPublic
        saving = true
        Backends.chat.channelAction("team-edit", teamId, teamThread, JSON.stringify(a))
    }
    Connections {
        target: Backends.chat
        function onChannelActionResultChanged() {
            const r = JSON.parse(Backends.chat.channelActionResult || "{}")
            if (r.op !== "team-edit" || r.channel !== dlg.teamThread || !dlg.saving) return
            dlg.saving = false
            if (r.ok) dlg.close()
            else Backends.core.showToast(qsTr("Something went wrong on our end. Please try again."), "error")
        }
    }

    anchors.centerIn: Overlay.overlay
    modal: true; width: 600; height: 600; padding: 24
    closePolicy: Popup.CloseOnEscape
    background: FluentSurface { depth: 64; radius: 8; color: dlg.th.surface }
    Overlay.modal: Rectangle { color: dlg.th.pick(Qt.rgba(0, 0, 0, 0.4), Qt.rgba(0, 0, 0, 0.5)) }

    Item {
        anchors.fill: parent
        Text {
            y: 0.7; width: parent.width; elide: Text.ElideRight
            textFormat: Text.PlainText
            text: qsTr("Edit %1 team details").arg(dlg.team.name || "")
            font.family: dlg.th.font; font.pixelSize: 20; font.weight: Font.DemiBold
            lineHeight: 28; lineHeightMode: Text.FixedHeight
            color: dlg.th.text
        }
        Text {
            y: 36.6; width: 525.5; wrapMode: Text.Wrap
            textFormat: Text.StyledText
            text: qsTr("Collaborate closely with a group of people inside your organization based on project, initiative, or common interest.") + " <a href=\"https://go.microsoft.com/fwlink/?linkid=2275168\">" + qsTr("Learn more about teams and channels") + "</a>"
            linkColor: dlg.th.brandForeground1
            font.family: dlg.th.font; font.pixelSize: 14
            lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: dlg.th.text
            onLinkActivated: link => Backends.core.openExternal(link)
            HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
        }
        Row {
            y: 86; spacing: 4
            Text { text: qsTr("Team name"); font.family: dlg.th.font; font.pixelSize: 12; color: dlg.th.text }
            Text { text: "*"; font.family: dlg.th.font; font.pixelSize: 12; color: dlg.th.redForeground3 }
        }
        Rectangle {
            y: 106.6; width: 550.7; height: 32; radius: 4
            color: dlg.th.inputFilled; border.color: dlg.th.transparentStroke
            TextInput {
                id: nameField
                x: 12; width: parent.width - 52; anchors.verticalCenter: parent.verticalCenter
                maximumLength: 256
                font.family: dlg.th.font; font.pixelSize: 14
                color: dlg.th.text
                clip: true
                selectByMouse: true
                Text { visible: !nameField.text; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Give your team a name"); font: nameField.font; color: dlg.th.textSecondary }
                Accessible.role: Accessible.EditableText
                Accessible.name: qsTr("Team name")
            }
            FluentIcon { visible: dlg.valid; x: parent.width - 32; anchors.verticalCenter: parent.verticalCenter; name: "checkmark-circle-20"; size: 20; color: dlg.th.textStrong }
            Rectangle { visible: nameField.activeFocus; anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1; color: dlg.th.brand }
        }
        Text { y: 152; text: qsTr("Description"); font.family: dlg.th.font; font.pixelSize: 12; color: dlg.th.text }
        Rectangle {
            y: 172.6; width: 550.7; height: 77.3; radius: 4
            color: dlg.th.inputFilled; border.color: dlg.th.transparentStroke
            TextEdit {
                id: descField
                x: 12; y: 6; width: parent.width - 24; height: parent.height - 12
                wrapMode: TextEdit.Wrap
                font.family: dlg.th.font; font.pixelSize: 14
                color: dlg.th.text
                clip: true
                selectByMouse: true
                Text { visible: !descField.text; text: qsTr("Let people know what this team is all about"); font: descField.font; color: dlg.th.textSecondary }
                Accessible.role: Accessible.EditableText
                Accessible.name: qsTr("Description")
            }
            Rectangle { visible: descField.activeFocus; anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1; color: dlg.th.brand }
        }
        Text { y: 274; text: qsTr("Privacy"); font.family: dlg.th.font; font.pixelSize: 12; color: dlg.th.text }
        Rectangle {
            id: privacy
            y: 298.6; width: 327.6; height: 30; radius: 4
            color: dlg.th.inputFilled; border.color: dlg.th.transparentStroke
            Text {
                x: 12; anchors.verticalCenter: parent.verticalCenter
                text: dlg.isPublic ? qsTr("Public - Anyone in your organization can join") : qsTr("Private - Only team owners can add members")
                font.family: dlg.th.font; font.pixelSize: 14
                color: dlg.th.text
            }
            FluentIcon { x: parent.width - 30; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 20; color: dlg.th.textSecondary }
            Rectangle { visible: privacyMenu.opened; anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1; color: dlg.th.brand }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: privacyMenu.open() }
            Accessible.role: Accessible.ComboBox
            Accessible.name: qsTr("Privacy")
            Popup {
                id: privacyMenu
                y: privacy.height + 2; width: 328.9; height: 74; padding: 4
                background: FluentSurface { depth: 16; radius: 4; color: dlg.th.surface }
                Column {
                    spacing: 2
                    Repeater {
                        model: [[false, qsTr("Private - Only team owners can add members")], [true, qsTr("Public - Anyone in your organization can join")]]
                        Rectangle {
                            id: popt
                            required property var modelData
                            width: 320.9; height: 32; radius: 4
                            color: poptHover.hovered ? dlg.th.menuHover : "transparent"
                            FluentIcon { visible: dlg.isPublic === popt.modelData[0]; x: 8; anchors.verticalCenter: parent.verticalCenter; name: "checkmark-16"; size: 16; color: dlg.th.onFill(popt, dlg.th.text) }
                            Text { x: 32; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: popt.modelData[1]; font.family: dlg.th.font; font.pixelSize: 14; color: dlg.th.onFill(popt, dlg.th.text) }
                            HoverHandler { id: poptHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: { privacyMenu.close(); dlg.isPublic = popt.modelData[0] } }
                            Accessible.role: Accessible.ListItem
                            Accessible.name: popt.modelData[1]
                        }
                    }
                }
            }
        }
        Row {
            anchors.right: parent.right; anchors.bottom: parent.bottom
            spacing: 8
            Btn { text: qsTr("Cancel"); onClicked: dlg.close() }
            Btn { text: qsTr("Done"); primary: true; enabled: dlg.changed && dlg.valid && !dlg.saving; onClicked: dlg.done() }
        }
    }

    component Btn: Rectangle {
        id: btn
        property string text
        property bool primary: false
        signal clicked()
        width: 96; height: 31.3; radius: 4
        color: !enabled ? dlg.th.bgDisabled : primary ? (btnHover.hovered ? dlg.th.brandHover : dlg.th.brandFill) : (btnHover.hovered ? dlg.th.menuHover : dlg.th.surface)
        border.color: primary || !enabled ? "transparent" : dlg.th.stroke; border.width: 0.67
        Text { anchors.centerIn: parent; textFormat: Text.PlainText; text: btn.text; font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.onFill(btn, !btn.enabled ? dlg.th.disabled : btn.primary ? dlg.th.textOnBrand : dlg.th.text) }
        HoverHandler { id: btnHover; enabled: btn.enabled; cursorShape: Qt.PointingHandCursor }
        TapHandler { enabled: btn.enabled; onTapped: btn.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: text
    }

    // Test hooks.
    function setDescriptionForTest(d) { descField.text = d }
}
