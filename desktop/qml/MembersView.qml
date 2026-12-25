// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Manage team ▸ Members (Teams' tab, measured on winpc 2026-11-09;
// docs/spec/chat-list-and-header.md §5.6.4). Offsets from the tab area:
// - Add member (transparent, the add glyph, 14/20 semibold #424242) at 20,
//   20.6; Search members (280 x 32, outlined) 20 from the right (re-measured
//   2026-11-09 from Teams' DOM: the first pass put the left side 20 too far
//   in).
// - Sections (44 tall headers, chevron at 10, label 14/20 at 38) 22 in,
//   74.3 down: Owners (n) and Members and guests (n).
// - Their grids 12 further in: a 48.7 header (12/16: Name, Title, Location,
//   Tags with an info glyph, Team role; 146.8 wide columns, padding 0 8),
//   rows 44.7 with a #EBEBEB line: the picture (32, presence) and name; the
//   title; the location; the person's tags as chips (12 bold #4F52B2, a
//   #DCE0FA border, radius 4); the role (Owner / Member, a transparent
//   dropdown; Guest stays); Remove from team for members.
// Role changes and removals are Teams' membership updates (Promoted,
// Demoted, Left).
Item {
    id: view
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property string teamId: ""
    property string teamThread: ""
    property bool owner: false
    property string myPresence: ""
    property var members: []
    property bool ownersOpen: true
    property bool othersOpen: true
    signal addMember()
    readonly property string myMri: (Backends.core.userMri || "").toLowerCase()
    readonly property string query: search.text.trim().toLowerCase()
    readonly property var shown: members.filter(m => !query || (m.name || "").toLowerCase().indexOf(query) >= 0)
    readonly property var owners: shown.filter(m => m.role === "Admin")
    readonly property var others: shown.filter(m => m.role !== "Admin")

    function load() { if (teamThread) Backends.chat.channelAction("team-roster", teamId, teamThread, "") }
    onTeamThreadChanged: { members = []; search.text = ""; load() }
    Component.onCompleted: load()
    Connections {
        target: Backends.chat
        function onChannelActionResultChanged() {
            const r = JSON.parse(Backends.chat.channelActionResult || "{}")
            if (r.channel !== view.teamThread) return
            if (r.op === "team-roster" && r.ok) view.members = r.data.members || []
            else if (r.op === "team-membership") {
                if (!r.ok || r.data.code) Backends.core.showToast(qsTr("Something went wrong on our end. Please try again."), "error")
                view.load()
            } else if (r.op === "add-members") view.load()
        }
    }

    Rectangle {
        id: hcFill1
        x: 20; y: 20.6; width: 134.8; height: 31.3; radius: 4
        color: addHover.hovered ? view.th.menuHover : "transparent"
        FluentIcon { x: 12.7; anchors.verticalCenter: parent.verticalCenter; name: "add-20"; size: 20; color: view.th.onFill(hcFill1, view.th.textStrong) }
        Text { x: 38.7; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Add member"); font.family: view.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: view.th.onFill(hcFill1, view.th.textStrong) }
        HoverHandler { id: addHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: view.addMember() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Add member")
    }
    Rectangle {
        x: parent.width - 20 - width; y: 20.6; width: 280; height: 32; radius: 4
        color: view.th.surface
        border.color: view.th.stroke; border.width: 0.67
        Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: search.activeFocus ? 2 : view.th.tableBorder; color: search.activeFocus ? view.th.brand : view.th.textSecondary }
        TextInput {
            id: search
            x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
            font.family: view.th.font; font.pixelSize: 14
            color: view.th.text
            clip: true
            selectByMouse: true
            Text { visible: !search.text; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Search members"); font: search.font; color: view.th.textSecondary }
            Accessible.role: Accessible.EditableText
            Accessible.name: qsTr("Search members")
        }
    }

    Flickable {
        x: 22; y: 74.3; width: parent.width - 44; height: parent.height - y
        contentHeight: sections.implicitHeight + 24
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        Column {
            id: sections
            width: parent.width
            Section {
                label: qsTr("Owners") + " (" + view.owners.length + ")"
                open: view.ownersOpen; onToggled: view.ownersOpen = !view.ownersOpen
                Grid_ { people: view.owners }
            }
            Section {
                label: qsTr("Members and guests") + " (" + view.others.length + ")"
                open: view.othersOpen && view.others.length > 0; onToggled: view.othersOpen = !view.othersOpen
                Grid_ { people: view.others }
            }
        }
    }

    component Section: Column {
        id: sec
        property string label
        property bool open: false
        default property alias body: bodyCol.data
        signal toggled()
        width: parent ? parent.width : 0
        Rectangle {
            id: hcFill2
            width: parent.width; height: 44; radius: 4
            color: secHover.hovered ? view.th.menuHover : "transparent"
            FluentIcon { x: 10; anchors.verticalCenter: parent.verticalCenter; name: sec.open ? "chevron-down-20" : "chevron-right-20"; size: 20; color: view.th.onFill(hcFill2, view.th.text) }
            Text { x: 38; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: sec.label; font.family: view.th.font; font.pixelSize: 14; color: view.th.onFill(hcFill2, view.th.text) }
            HoverHandler { id: secHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: sec.toggled() }
            Accessible.role: Accessible.Button
            Accessible.name: sec.label
        }
        Column { id: bodyCol; visible: sec.open; width: parent.width }
    }

    component Grid_: Item {
        id: grid
        property var people: []
        readonly property real col: 146.8
        x: 12; width: parent ? parent.width - 24 : 0
        height: people.length ? 48.7 + people.length * 44.7 + 4 : 0
        Repeater {
            model: grid.people.length ? [qsTr("Name"), qsTr("Title", "teamsAndChannels:kdeyny7h8"), qsTr("Location", "teamsAndChannels:k8j1emyc5"), qsTr("Tags"), qsTr("Team role")] : []
            Row {
                id: headCell
                required property string modelData
                required property int index
                x: 8 + index * grid.col + 10; y: 16
                spacing: 10
                Text { textFormat: Text.PlainText; text: headCell.modelData; font.family: view.th.font; font.pixelSize: 12; color: view.th.text }
                FluentIcon { visible: headCell.index === 3; y: -1.7; name: "info-16-regular"; size: 16; color: view.th.text }
            }
        }
        Column {
            y: 52.7; x: 4; width: parent.width - 22
            Repeater {
                model: grid.people
                Rectangle {
                    id: row
                    required property var modelData
                    readonly property bool me: modelData.mri.toLowerCase() === view.myMri
                    width: parent.width; height: 44.7
                    color: rowHover.hovered ? view.th.menuHover : "transparent"
                    HoverHandler { id: rowHover }
                    Avatar {
                        x: 14; y: 6; size: 32
                        name: row.modelData.name || "?"
                        photoId: row.modelData.mri
                        presence: row.me ? view.myPresence : ""
                    }
                    Text {
                        x: 56; width: grid.col - 52; elide: Text.ElideRight
                        anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: row.modelData.name || ""
                        font.family: view.th.font; font.pixelSize: 14
                        color: view.th.onFill(row, view.th.text)
                    }
                    Text {
                        x: 4 + grid.col + 10; width: grid.col - 20; elide: Text.ElideRight
                        anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: row.modelData.title || ""
                        font.family: view.th.font; font.pixelSize: 14
                        color: view.th.onFill(row, view.th.text)
                    }
                    Text {
                        x: 4 + grid.col * 2 + 10; width: grid.col - 20; elide: Text.ElideRight
                        anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: row.modelData.location || ""
                        font.family: view.th.font; font.pixelSize: 14
                        color: view.th.onFill(row, view.th.text)
                    }
                    Row {
                        x: 4 + grid.col * 3 + 12; anchors.verticalCenter: parent.verticalCenter
                        spacing: 4
                        Repeater {
                            model: (row.modelData.tags || []).slice(0, 2)
                            Rectangle {
                                id: tagChip
                                required property string modelData
                                width: chip.implicitWidth + 16; height: 23.3; radius: 4
                                color: "transparent"
                                border.color: view.th.pick("#DCE0FA", "#3D3E78", "#FFFFFF"); border.width: 0.67
                                Text { id: chip; anchors.centerIn: parent; textFormat: Text.PlainText; text: tagChip.modelData; font.family: view.th.font; font.pixelSize: 12; font.weight: Font.Bold; color: view.th.brandForeground1 }
                            }
                        }
                    }
                    // Team role.
                    Item {
                        id: role
                        x: 4 + grid.col * 4 + 15; y: 7.3; width: roleRow.implicitWidth; height: 30
                        readonly property bool changeable: view.owner && row.modelData.role !== "Guest"
                        Row {
                            id: roleRow
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 5
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: row.modelData.role === "Admin" ? qsTr("Owner") : row.modelData.role === "Guest" ? qsTr("Guest") : qsTr("Member")
                                font.family: view.th.font; font.pixelSize: 14
                                color: view.th.onFill(row, view.th.text)
                            }
                            FluentIcon { visible: role.changeable; name: "chevron-down-20"; size: 20; color: view.th.onFill(row, view.th.textSecondary) }
                        }
                        HoverHandler { enabled: role.changeable; cursorShape: Qt.PointingHandCursor }
                        TapHandler { enabled: role.changeable; onTapped: roleMenu.open() }
                        Accessible.role: Accessible.ComboBox
                        Accessible.name: qsTr("Current role for %1 is %2. Open the change role dropdown.").arg(row.modelData.name || "").arg(row.modelData.role === "Admin" ? qsTr("Owner") : qsTr("Member"))
                        Popup {
                            id: roleMenu
                            y: role.height + 2; width: 127.6; height: 74; padding: 4
                            background: FluentSurface { depth: 16; radius: 4; color: view.th.surface }
                            Column {
                                spacing: 2
                                Repeater {
                                    model: [[qsTr("Owner"), "Admin"], [qsTr("Member"), "User"]]
                                    Rectangle {
                                        id: opt
                                        required property var modelData
                                        readonly property bool chosen: row.modelData.role === modelData[1]
                                        width: 119.6; height: 32; radius: 4
                                        color: optHover.hovered ? view.th.menuHover : "transparent"
                                        FluentIcon { visible: opt.chosen; x: 8; anchors.verticalCenter: parent.verticalCenter; name: "checkmark-16"; size: 16; color: view.th.onFill(opt, view.th.text) }
                                        Text { x: 32; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: opt.modelData[0]; font.family: view.th.font; font.pixelSize: 14; color: view.th.onFill(opt, view.th.text) }
                                        HoverHandler { id: optHover; cursorShape: Qt.PointingHandCursor }
                                        TapHandler {
                                            onTapped: {
                                                roleMenu.close()
                                                if (!opt.chosen) Backends.chat.channelAction("team-membership", view.teamId, view.teamThread, JSON.stringify({ mri: row.modelData.mri, update: opt.modelData[1] === "Admin" ? "Promoted" : "Demoted" }))
                                            }
                                        }
                                        Accessible.role: Accessible.ListItem
                                        Accessible.name: opt.modelData[0]
                                    }
                                }
                            }
                        }
                    }
                    // Remove from team (owners, for others).
                    Rectangle {
                        visible: view.owner && !row.me && rowHover.hovered
                        x: 4 + grid.col * 5 + 10; y: 6.7; width: 32; height: 31.3; radius: 4
                        color: "transparent"
                        FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: rmHover.hovered ? view.th.brand : view.th.textStrong }
                        HoverHandler { id: rmHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: Backends.chat.channelAction("team-membership", view.teamId, view.teamThread, JSON.stringify({ mri: row.modelData.mri, update: "Left" })) }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Remove from team")
                    }
                    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: view.th.tableBorder; color: view.th.pick("#EBEBEB", "#333333", "#000000") }
                }
            }
        }
    }
}
