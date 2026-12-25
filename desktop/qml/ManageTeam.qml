// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Manage team (a team's menu ▸ Manage team), in the conversation's place as
// Teams shows it (measured on winpc, 2026-11-09):
// - Header (61, white, a #E0E0E0 line under it, padding 0 7 0 20): the
//   team's picture (32, radius 4), its name (18/24 bold) at 60, then the
//   tabs Channels, Members, Pending requests, Settings, Analytics, Apps and
//   Tags (14/20 with 8 each side; the chosen one 600 with a 3 px brand pill
//   under its name); More options (32 x 24) at the right.
// - Channels: the filter pills All / Shown for you / 4 more (Hidden, Shared
//   from other teams, Archived, Deleted), Sort (A-Z, Z-A, Recommended first,
//   By activity, Channel type) and Add channel 24 under the header; Search
//   channels (280 x 32, #F5F5F5) under them; then a row per channel (60.7,
//   a #F0F0F0 line): its name (14/20 semibold, General with a home icon),
//   "Last active: …" and the description (10/14 #616161), Hide / Show and
//   the channel's menu at the end.
// - Analytics: the team's dashboard (AnalyticsView, team scope).
// - Members: MembersView.
// - Pending requests: PendingRequestsView.
// - Settings: TeamSettingsView.
// - Apps: TeamAppsView.
// - Tags: TagsView.
Rectangle {
    id: page
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property string teamId: ""
    property string tab: "channels"
    readonly property var team: {
        const teams = Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []
        return teams.find(t => t.id === page.teamId) || ({ id: page.teamId, name: "", channels: [] })
    }
    readonly property var general: (team.channels || []).find(c => c.general) || null
    signal openChannel(string channelId, string name)
    signal manageChannel(string channelId)
    signal openChannelWindow(string channelId)
    signal channelWorkflows(string channelId)
    signal acrossTeams()
    color: page.th.pick("#FFFFFF", "#292929", "#000000")
    onTeamIdChanged: { tab = "channels"; filter = "all"; sort = "az"; search.text = "" }

    readonly property var tabs: [["channels", qsTr("Channels")], ["members", qsTr("Members")], ["pending", qsTr("Pending requests")], ["settings", qsTr("Settings")], ["analytics", qsTr("Analytics")], ["apps", qsTr("Apps")], ["tags", qsTr("Tags")]]

    // Header.
    Rectangle {
        id: header
        width: parent.width; height: 61
        color: page.th.pick("#FFFFFF", "#292929", "#000000")
        Avatar {
            x: 20; y: 14.2
            size: 32; square: true; squareRadius: 4
            name: page.team.name || ""
            initialsText: (page.team.name || "").split(/\s+/).filter(w => w).slice(0, 2).map(w => w[0]).join("").toUpperCase()
            photoId: page.teamId ? "team:" + page.teamId : ""
        }
        Text {
            id: title
            x: 60; y: 17.2
            width: Math.min(implicitWidth, parent.width * 0.3); elide: Text.ElideRight
            textFormat: Text.PlainText
            text: page.team.name || ""
            font.family: page.th.font; font.pixelSize: 18; font.weight: Font.Bold
            lineHeight: 24; lineHeightMode: Text.FixedHeight
            color: page.th.text
        }
        Row {
            x: title.x + title.width + 2; y: 2; height: 56.3
            Repeater {
                model: page.tabs
                Item {
                    id: tabItem
                    required property var modelData
                    readonly property bool sel: page.tab === modelData[0]
                    width: tabText.implicitWidth + 16; height: parent.height
                    Text {
                        id: tabText
                        x: 8; y: 16.2
                        textFormat: Text.PlainText
                        text: tabItem.modelData[1]
                        font.family: page.th.font; font.pixelSize: 14; font.weight: tabItem.sel ? Font.DemiBold : Font.Normal
                        lineHeight: 20; lineHeightMode: Text.FixedHeight
                        color: tabItem.sel ? page.th.text : page.th.textStrong
                    }
                    Rectangle {
                        visible: tabItem.sel
                        x: 8; width: tabText.implicitWidth; height: 3; radius: 1.5
                        anchors.bottom: parent.bottom
                        color: page.th.brand
                    }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: page.tab = tabItem.modelData[0] }
                    Accessible.role: Accessible.PageTab
                    Accessible.name: modelData[1]
                    Accessible.selected: sel
                }
            }
        }
        Rectangle {
            id: moreButton
            x: parent.width - 39; y: 18.2; width: 32; height: 24; radius: 4
            color: moreHover.hovered ? page.th.hover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: page.th.onFill(moreButton, teamMenu.menu.opened ? page.th.brand : page.th.textStrong) }
            HoverHandler { id: moreHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: teamMenu.show(moreButton, moreButton.width - teamMenu.menu.implicitWidth, moreButton.height) }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("More options")
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: page.th.tableBorder; color: page.th.divider }
    }
    TeamMenu {
        id: teamMenu
        team: page.team
        onManageTeam: page.tab = "channels"
        onManageTags: page.tab = "tags"
        onChannelCreated: (id, name) => page.openChannel(id, name)
    }
    CreateChannelDialog { id: createChannel; onCreated: (id, name) => page.openChannel(id, name) }

    // ---- Channels ----
    property string filter: "all"
    property string sort: "az"
    readonly property var filterNames: ({ all: qsTr("All"), shown: qsTr("Shown for you"), hidden: qsTr("Hidden"), shared: qsTr("Shared from other teams"), archived: qsTr("Archived"), deleted: qsTr("Deleted") })
    readonly property var sortNames: ({ az: qsTr("A-Z"), za: qsTr("Z-A"), recommended: qsTr("Recommended first"), activity: qsTr("By activity"), type: qsTr("Channel type") })
    readonly property var rows: {
        const all = (team.channels || []).concat(filter === "deleted" ? (team.deleted_channels || []) : [])
        let out = all.filter(c => {
            switch (page.filter) {
            case "shown": return c.shown !== false
            case "hidden": return c.shown === false
            case "shared": return !!c.shared_in
            case "archived": return !!c.archived
            case "deleted": return (team.deleted_channels || []).some(d => d.id === c.id)
            default: return !c.archived
            }
        })
        const q = search.text.trim().toLowerCase()
        if (q) out = out.filter(c => (c.name || "").toLowerCase().indexOf(q) >= 0)
        const name = c => (c.general ? "General" : c.name || "").toLowerCase()
        const t = c => Date.parse(c.last_active || "") || 0
        out.sort((a, b) => {
            if (page.sort !== "za" && page.sort !== "activity" && page.sort !== "type") {
                // General first (Teams' A-Z and Recommended first).
                if (a.general !== b.general) return a.general ? -1 : 1
            }
            if (page.sort === "za") return name(b).localeCompare(name(a))
            if (page.sort === "activity") return t(b) - t(a)
            if (page.sort === "type") return (a.channel_type - b.channel_type) || name(a).localeCompare(name(b))
            return name(a).localeCompare(name(b))
        })
        return out
    }
    // date-fns formatDistance (en-US), as Teams words "Last active".
    function distance(iso) {
        const ms = Date.now() - (Date.parse(iso) || Date.now())
        const s = Math.round(Math.abs(ms) / 1000), m = Math.round(s / 60)
        const minutes = n => qsTr("%n minutes", "", n), hours = n => qsTr("%n hours", "", n), days = n => qsTr("%n days", "", n)
        const months = n => n === 1 ? qsTr("1 month") : qsTr("%1 months").arg(n)
        const years = n => n === 1 ? qsTr("1 year") : qsTr("%1 years").arg(n)
        let txt
        if (m < 1) txt = qsTr("less than a minute")
        else if (m < 45) txt = minutes(m)
        else if (m < 90) txt = qsTr("about 1 hour")
        else if (m < 1440) txt = qsTr("about %1").arg(hours(Math.round(m / 60)))
        else if (m < 2520) txt = qsTr("1 day")
        else if (m < 43200) txt = days(Math.round(m / 1440))
        else if (m < 86400) txt = qsTr("about %1").arg(months(Math.round(m / 43200)))
        else if (m < 525600) txt = months(Math.round(m / 43200))
        else {
            const y = Math.floor(m / 525600), rest = m % 525600
            txt = rest < 131400 ? qsTr("about %1").arg(years(y)) : rest < 394200 ? qsTr("over %1").arg(years(y)) : qsTr("almost %1").arg(years(y + 1))
        }
        return qsTr("%1 ago").arg(txt)
    }

    component Pill: Rectangle {
        id: pill
        property string label
        property bool chosen: false
        property bool chevron: false
        signal clicked()
        width: pillRow.implicitWidth + 24; height: chosen ? 31.3 : 30; radius: height / 2
        y: chosen ? 0 : 0.7
        color: chosen ? page.th.pick("#E8EBFA", "#2F2F4A", "#000000") : pillHover.hovered ? page.th.pick("#EBEBEB", "#3D3D3D", "#1AEBFF") : page.th.pick("#F5F5F5", "#333333", "#000000")
        border.color: chosen ? page.th.pick("#C5CBFA", "#444791", "#FFFFFF") : "transparent"; border.width: 0.67
        Row {
            id: pillRow
            anchors.centerIn: parent; spacing: 4
            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: pill.label; font.family: page.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: page.th.onFill(pill, pill.chosen ? page.th.brandForeground1 : page.th.text) }
            FluentIcon { visible: pill.chevron; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: page.th.onFill(pill, page.th.text) }
        }
        HoverHandler { id: pillHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: pill.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: label
        Accessible.checked: chosen
    }
    Item {
        id: channelsTab
        visible: page.tab === "channels"
        anchors { top: header.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
        Row {
            x: 28; y: 24; spacing: 12
            Pill { label: qsTr("All"); chosen: page.filter === "all"; width: 96; onClicked: page.filter = "all" }
            Pill { label: qsTr("Shown for you"); chosen: page.filter === "shown"; onClicked: page.filter = "shown" }
            Pill {
                id: morePill
                readonly property bool inMore: ["hidden", "shared", "archived", "deleted"].indexOf(page.filter) >= 0
                label: inMore ? page.filterNames[page.filter] : qsTr("%1 more").arg(4); chevron: true; chosen: inMore
                width: Math.max(96, implicitWidth)
                onClicked: moreMenu.open()
                MenuPopup {
                    id: moreMenu
                    y: parent.height + 5
                    items: [{ key: "hidden", label: qsTr("Hidden") }, { key: "shared", label: qsTr("Shared from other teams") }, { key: "archived", label: qsTr("Archived") }, { key: "deleted", label: qsTr("Deleted") }]
                    onPicked: i => page.filter = items[i].key
                }
            }
        }
        // Sort.
        Rectangle {
            id: sortButton
            x: 372.5; y: 24; width: sortRow.implicitWidth + 24; height: 31.3; radius: 4
            color: sortHover.hovered ? page.th.rowHover : "transparent"
            Row {
                id: sortRow
                anchors.centerIn: parent; spacing: 4
                Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: qsTr("Sort: %1", "teamsAndChannels:k9bigtxd6").arg(page.sortNames[page.sort]); font.family: page.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: page.th.onFill(sortButton, page.th.textStrong) }
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: page.th.onFill(sortButton, page.th.textStrong) }
            }
            HoverHandler { id: sortHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: sortMenu.open() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("%1 is selected", "teamsAndChannels:kcu55c7ro").arg(qsTr("Sort: %1", "teamsAndChannels:k9bigtxd6").arg(page.sortNames[page.sort]))
            MenuPopup {
                id: sortMenu
                y: parent.height + 5
                items: [{ key: "az", label: qsTr("A-Z") }, { key: "za", label: qsTr("Z-A") }, { key: "recommended", label: qsTr("Recommended first") }, { key: "activity", label: qsTr("By activity") }, { key: "type", label: qsTr("Channel type") }]
                    .map(i => Object.assign({}, i, { checked: i.key === page.sort }))
                onPicked: i => page.sort = items[i].key
            }
        }
        // Add channel (subtle, the add icon; 40 from the right).
        Rectangle {
            id: hcFill1
            x: parent.width - 40 - width; y: 24; width: addRow.implicitWidth + 24; height: 31.3; radius: 4
            color: addHover.hovered ? page.th.rowHover : "transparent"
            Row {
                id: addRow
                anchors.centerIn: parent; spacing: 6
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: addHover.hovered ? "add-20-filled" : "add-20"; size: 20; color: page.th.onFill(hcFill1, addHover.hovered ? page.th.brand : page.th.textStrong) }
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Add channel"); font.family: page.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: page.th.onFill(hcFill1, page.th.textStrong) }
            }
            HoverHandler { id: addHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: createChannel.start(page.teamId, page.team.name || "") }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Add channel")
        }
        // Search channels.
        Rectangle {
            x: 28; y: 55.3; width: 280; height: 32; radius: 4
            color: page.th.pick("#F5F5F5", "#333333", "#000000")
            Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: search.activeFocus ? 2 : 0; color: page.th.brand }
            TextInput {
                id: search
                x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
                font.family: page.th.font; font.pixelSize: 14; color: page.th.text; clip: true
                Text { visible: !search.text; text: qsTr("Search channels"); font: search.font; color: page.th.pick("#707070", "#ADADAD", "#FFFFFF") }
                Accessible.role: Accessible.EditableText
                Accessible.name: qsTr("Search channels")
            }
        }
        // The channels.
        ListView {
            id: channelList
            x: 20; y: 91.3; width: parent.width - 54; height: parent.height - y
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            model: page.rows
            delegate: Rectangle {
                id: row
                required property var modelData
                width: channelList.width; height: 60.7
                color: rowHover.hovered ? page.th.pick("#F5F5F5", "#2E2E2E", "#1AEBFF") : "transparent"
                readonly property bool menuOpen: rowMenu.menu.opened && rowMenu.channel.id === row.modelData.id
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: page.th.tableBorder; color: page.th.pick("#F0F0F0", "#333333", "#000000") }
                HoverHandler { id: rowHover }
                Row {
                    x: 20; y: 12; spacing: 14
                    Text {
                        textFormat: Text.PlainText
                        text: row.modelData.general ? qsTr("General") : row.modelData.name
                        font.family: page.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                        lineHeight: 20; lineHeightMode: Text.FixedHeight
                        color: page.th.onFill(row, page.th.text)
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: page.openChannel(row.modelData.id, row.modelData.name) }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Go to channel")
                    }
                    FluentIcon { visible: !!row.modelData.general; anchors.verticalCenter: parent.verticalCenter; name: "home-20"; size: 16; color: page.th.onFill(row, page.th.text) }
                    // Recommended (14 after the name): #F5F5F5, a #E0E0E0
                    // line, radius 4, 10/16 semibold #616161.
                    Rectangle {
                        visible: !!row.modelData.recommended
                        anchors.verticalCenter: parent.verticalCenter
                        width: recText.implicitWidth + 14; height: 20; radius: 4
                        color: page.th.pick("#F5F5F5", "#333333", "#000000")
                        border.color: page.th.divider; border.width: 0.67
                        Text { id: recText; x: 7; y: 1; text: qsTr("Recommended"); font.family: page.th.font; font.pixelSize: 10; font.weight: Font.DemiBold; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: page.th.textSecondary }
                    }
                    FluentIcon { visible: row.modelData.channel_type === 1; anchors.verticalCenter: parent.verticalCenter; name: "lock-closed-20"; size: 16; color: page.th.onFill(row, page.th.textSecondary) }
                }
                Row {
                    x: 20; y: 33; spacing: 8
                    Text {
                        id: lastActive
                        visible: !!row.modelData.last_active
                        textFormat: Text.PlainText
                        text: qsTr("Last active: %1").arg(page.distance(row.modelData.last_active))
                        font.family: page.th.font; font.pixelSize: 10; lineHeight: 14; lineHeightMode: Text.FixedHeight
                        color: page.th.onFill(row, page.th.textSecondary)
                    }
                    Rectangle { visible: lastActive.visible && desc.text.length > 0; anchors.verticalCenter: parent.verticalCenter; width: 1; height: 14; color: page.th.divider }
                    Text {
                        id: desc
                        width: Math.min(implicitWidth, row.width - 380)
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: row.modelData.general ? (page.team.description || "") : (row.modelData.description || "")
                        font.family: page.th.font; font.pixelSize: 10; lineHeight: 14; lineHeightMode: Text.FixedHeight
                        color: page.th.onFill(row, page.th.textSecondary)
                    }
                }
                // Hide / Show (Teams' small button, 64 x 24).
                Rectangle {
                    id: hcFill2
                    visible: page.filter !== "deleted"
                    x: parent.width - 32 - 12 - width; y: 18
                    width: Math.max(64, hideText.implicitWidth + 16); height: 24; radius: 4
                    color: hideHover.hovered ? page.th.rowHover : page.th.surface
                    border.color: page.th.stroke; border.width: 0.67
                    Text { id: hideText; anchors.centerIn: parent; text: row.modelData.shown === false ? qsTr("Show") : qsTr("Hide"); font.family: page.th.font; font.pixelSize: 12; color: page.th.onFill(hcFill2, page.th.text) }
                    HoverHandler { id: hideHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: Backends.chat.channelAction(row.modelData.shown === false ? "show" : "hide", page.teamId, row.modelData.id, "") }
                    Accessible.role: Accessible.Button
                    Accessible.name: hideText.text
                }
                Rectangle {
                    id: rowMore
                    visible: page.filter !== "deleted"
                    x: parent.width - 12 - 32; y: 18; width: 32; height: 24; radius: 4
                    color: rowMoreHover.hovered ? page.th.hover : "transparent"
                    FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: page.th.onFill(rowMore, row.menuOpen ? page.th.brand : page.th.textStrong) }
                    HoverHandler { id: rowMoreHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler {
                        onTapped: {
                            rowMenu.channel = row.modelData
                            rowMenu.show(rowMore, rowMore.width - rowMenu.menu.implicitWidth, rowMore.height + 5)
                        }
                    }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("More section options")
                }
            }
        }
    }
    // A row's channel menu (Teams: the channel menu without posts order or
    // Hide, which the row has).
    ChannelMenu {
        id: rowMenu
        teamId: page.teamId; teamName: page.team.name || ""
        postsOrder: false
        rowMode: true
        onOpenInNewWindow: page.openChannelWindow(channel.id)
        onManageChannel: page.manageChannel(channel.id)
        onWorkflows: page.channelWorkflows(channel.id)
    }

    // ---- Analytics ----
    Flickable {
        visible: page.tab === "analytics"
        anchors { top: header.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
        contentWidth: width; contentHeight: analytics.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        AnalyticsView {
            id: analytics
            width: parent.width
            teamScope: true
            teamId: page.teamId
            channelId: page.tab === "analytics" && page.general ? page.general.id : ""
            channels: page.team.channels || []
            onPickChannel: id => page.manageChannelAnalytics(id)
            onAcrossTeams: page.acrossTeams()
        }
    }
    signal manageChannelAnalytics(string channelId)

    // ---- Members ----
    MembersView {
        id: membersView
        visible: page.tab === "members"
        anchors { top: header.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
        teamId: page.teamId
        teamThread: page.tab === "members" ? (page.team.thread_id || "") : ""
        owner: !!page.team.owner
        myPresence: page.myPresence
        onAddMember: teamMenu.addMember()
    }

    // ---- Settings ----
    TeamSettingsView {
        id: settingsView
        visible: page.tab === "settings"
        anchors { top: header.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
        teamId: page.teamId
        teamThread: page.tab === "settings" ? (page.team.thread_id || "") : ""
        team: page.team
    }

    // ---- Apps ----
    signal getMoreApps()
    TeamAppsView {
        id: appsView
        visible: page.tab === "apps"
        anchors { top: header.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
        teamId: page.teamId
        teamThread: page.tab === "apps" ? (page.team.thread_id || "") : ""
        owner: !!page.team.owner
        onGetMoreApps: page.getMoreApps()
    }

    // ---- Pending requests ----
    PendingRequestsView {
        id: pendingView
        visible: page.tab === "pending"
        anchors { top: header.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
        teamId: page.teamId
        teamThread: page.tab === "pending" ? (page.team.thread_id || "") : ""
        teamName: page.team.name || ""
    }

    // ---- Tags ----
    property string myPresence: ""
    signal chatWithPeople(var mris)
    TagsView {
        id: tagsView
        visible: page.tab === "tags"
        anchors { top: header.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
        teamId: page.teamId
        teamThread: page.tab === "tags" ? (page.team.thread_id || "") : ""
        owner: !!page.team.owner
        myPresence: page.myPresence
        onChatWithGroup: people => page.chatWithPeople(people)
    }

    // Test hooks.
    function analyticsForTest() { return analytics }
    function rowsForTest() { return page.rows }
    function createChannelForTest() { return createChannel }
    function tagsForTest() { return tagsView }
    function membersForTest() { return membersView }
    function pendingForTest() { return pendingView }
    function settingsForTest() { return settingsView }
    function appsForTest() { return appsView }
}
