// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls.Basic
import "meeting_apps.mjs" as MeetingApps

// Teams' in-meeting Apps pane (the bar's Apps, "Find apps and more": the
// extensibility app picker's right rail, ECS meetingAddTabPanelConfig;
// measured in Teams 26304's web client 2026-12-09, a Meet now, 360 wide):
// - the header "Apps" (16 semibold, 16 in) and Close;
// - "Search for apps" (32 high, 16 in);
// - the meeting's apps ("recent": the meeting's tab apps, a 3-column grid
//   of 52 px icons with their names; See all past 9), or, when there are
//   none and you may add apps, the illustration and "Add some apps for this
//   meeting.";
// - "Add a new app" between rules, then the apps you can add as a list:
//   the 36 px icon, the name (14 bold), the short description (12), the
//   rating, "Privacy | Terms of use | Permissions" and Add;
// - the footer: Manage apps (20 px glyph) and "Get more apps" (outlined,
//   the Add glyph).
// A meeting app opens its meeting side panel; Add sets its tab up first.
Rectangle {
    id: root
    /// The window's theme and app host (handed in: the pane reads no
    /// globals of its own).
    property var th
    property var host
    color: root.th.surface
    /// The meeting chat's thread (the meeting's apps are its tabs).
    property string thread: ""
    /// The picker kind: "meetingPanel", or "channelMeetingPanel" on a
    /// channel meeting's post with its `team` thread (apps with a meeting
    /// side panel tab, Teams' Se/ze).
    property string kind: "meetingPanel"
    property string team: ""
    // (Another conversation: a breakout room, a call that became a
    // meeting: its apps afresh. Not while the pane is being made: its
    // first open() loads once, as Teams fetches once.)
    property bool opened: false
    onThreadChanged: if (opened) open()
    signal closed()
    signal openApp(var tab)
    signal addApp(var app)
    /// The app's details ("permissions": on its Permissions page).
    signal appDetails(string appId, string view)
    /// A link to open in the browser (an app's privacy or terms page).
    signal openLink(string url)
    signal getMoreApps()
    signal manageApps()

    /// The meeting's tabs that are apps (not Teams' own tabs): the call
    /// window's, kept for this conversation (another conversation's tabs
    /// loading in the main window don't replace them).
    property var appTabs: []
    readonly property var meetingApps: appTabs
    /// The top grid (Teams' "recent" section, meetingAddTabPanelConfig;
    /// its shared worker's He.recent and Se/ze, spec §1.10): the apps
    /// installed here with a meeting side panel tab, MRU first (Polls for
    /// ost-test1 in a new Meet now; the chat's own Website, PDF, Word…
    /// tabs have none): the tab store's `installed` that are `meeting`.
    readonly property var recentApps: store && store.installed ? store.installed.filter(a => a.meeting) : []
    /// A recent app the meeting already has as a tab opens it; another
    /// sets its tab up first.
    function openRecent(app) {
        var tab = meetingApps.find(t => t.app_id === app.id)
        if (tab) openApp(tab); else addApp(app)
    }
    /// The tab store for this pane's conversation and kind: the backend's
    /// answer is shared with the main window's Add a tab (another kind of
    /// picker for the same chat), so the pane keeps its own once it comes.
    property var store: null
    function takeStore() {
        var s = root.host.agentStoreJson ? JSON.parse(root.host.agentStoreJson) : null
        if (s && s.conversation === root.thread && s.mode === "tab" && s.kind === root.kind) root.store = s
    }
    property var found: null
    function takeFound() {
        var r = root.host.agentSearchJson ? JSON.parse(root.host.agentSearchJson) : null
        if (r && r.query === root.query && r.mode === "tab" && r.kind === root.kind) root.found = r
    }
    Connections {
        target: root.host
        function onAgentStoreJsonChanged() { root.takeStore() }
        function onAgentSearchJsonChanged() { root.takeFound() }
    }
    onQueryChanged: found = null
    /// "Add a new app": every app the meeting can take as a tab, once each,
    /// by name in Teams' order (meeting_apps.mjs: by character code,
    /// TASK-1093).
    readonly property var addable: MeetingApps.addableApps(store && store.collections ? store.collections : [], meetingApps)
    readonly property string query: search.text.trim()
    property bool showAll: false
    function open() {
        opened = true
        search.text = ""; showAll = false
        store = null; found = null
        // (No conversation, as a call to a phone number has none: nothing
        // to load.)
        if (thread) {
            root.host.meetingTabsLoad(thread)
            root.host.tabStoreLoad(thread, team, kind)
        }
        search.forceActiveFocus()
    }
    function reload() { if (thread) root.host.meetingTabsLoad(thread) }
    Timer { id: searchDelay; interval: 300; onTriggered: if (root.query && root.thread) root.host.tabStoreSearch(root.thread, root.kind, root.query) }

    // Header.
    Item {
        id: header
        width: parent.width; height: 60
        Text {
            x: 16; anchors.verticalCenter: parent.verticalCenter
            text: qsTr("Apps"); textFormat: Text.PlainText
            font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.th.text
            Accessible.role: Accessible.Heading; Accessible.name: text
        }
        Rectangle {
            id: closeB
            x: parent.width - 13 - width; anchors.verticalCenter: parent.verticalCenter
            width: 32; height: 32; radius: 4
            color: closeHover.hovered ? root.th.rowHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: closeHover.hovered ? "dismiss-20-filled" : "dismiss-20"; size: 20; color: root.th.textStrong }
            HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.closed() }
            Accessible.role: Accessible.Button; Accessible.name: qsTr("Close")
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: root.th.divider }
    }
    // "Search for apps".
    Rectangle {
        id: searchBox
        x: 16; y: header.height + 26; width: parent.width - 32; height: 32; radius: 4
        color: root.th.pick("#F5F5F5", "#1F1F1F", "#000000")
        border.width: root.th.highContrast ? 1 : 0; border.color: "#FFFFFF"
        FluentIcon { x: 10; anchors.verticalCenter: parent.verticalCenter; name: "search-20"; size: 16; color: root.th.textStrong }
        TextField {
            id: search
            x: 30; width: parent.width - 30 - (search.text ? 32 : 8); height: parent.height
            background: null; padding: 0; leftPadding: 4
            placeholderText: qsTr("Search for apps"); placeholderTextColor: root.th.textSecondary
            font.family: root.th.font; font.pixelSize: 14; color: root.th.text
            verticalAlignment: TextInput.AlignVCenter
            onTextChanged: searchDelay.restart()
            Accessible.name: qsTr("Search for apps")
        }
        Rectangle {
            visible: search.text.length > 0
            x: parent.width - 30; anchors.verticalCenter: parent.verticalCenter; width: 24; height: 24; radius: 4
            color: clearHover.hovered ? root.th.rowHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 16; color: root.th.textStrong }
            HoverHandler { id: clearHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { search.text = ""; search.forceActiveFocus() } }
            Accessible.role: Accessible.Button; Accessible.name: qsTr("Clear search")
        }
        // Teams' focus line.
        Rectangle { visible: search.activeFocus; anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1; color: root.th.brand }
    }

    Flickable {
        id: body
        anchors { top: searchBox.bottom; topMargin: 8; left: parent.left; right: parent.right; bottom: footer.top }
        contentHeight: content.height + 16
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}
        Column {
            id: content
            width: body.width
            spacing: 0
            // The meeting's apps.
            Grid {
                visible: !root.query && root.recentApps.length > 0
                x: 16; columns: 3; columnSpacing: 0; rowSpacing: 8
                topPadding: 16; bottomPadding: 8
                Repeater {
                    model: root.showAll ? root.recentApps : root.recentApps.slice(0, 9)
                    onItemAdded: (i, it) => {
                        it.th = root.th
                        it.cellWidth = Qt.binding(() => (content.width - 32) / 3)
                        it.opened.connect(() => root.openRecent(it.modelData))
                    }
                    Item {
                        id: tile
                        required property var modelData
                        property var th
                        property real cellWidth
                        signal opened()
                        width: tile.cellWidth; height: 96
                        Rectangle { anchors.fill: parent; radius: 4; color: tileHover.hovered ? tile.th.rowHover : "transparent" }
                        // Teams desktop 26334: the 52 px icon itself, in the
                        // app squircle (border-radius 50%, corner-shape
                        // superellipse(2)), on no tile of its own.
                        AppIcon { x: (parent.width - 52) / 2; y: 6; width: 52; height: 52; source: tile.modelData.icon || "" }
                        Text {
                            y: 64; width: parent.width - 8; x: 4
                            horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; maximumLineCount: 2; wrapMode: Text.Wrap
                            textFormat: Text.PlainText; text: tile.modelData.name
                            font.family: tile.th.font; font.pixelSize: 12; color: tile.th.text
                        }
                        HoverHandler { id: tileHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: tile.opened() }
                        Accessible.role: Accessible.Button; Accessible.name: tile.modelData.name
                    }
                }
            }
            Text {
                visible: !root.query && root.recentApps.length > 9
                x: 16; height: 32; verticalAlignment: Text.AlignVCenter
                text: root.showAll ? qsTr("See less") : qsTr("See all")
                font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.brand
                TapHandler { onTapped: root.showAll = !root.showAll }
                Accessible.role: Accessible.Button; Accessible.name: text
            }
            // None yet: Teams' empty state.
            Column {
                visible: !root.query && !!root.store && !root.store.loading && root.recentApps.length === 0
                width: content.width; topPadding: 32; bottomPadding: 24; spacing: 20
                Image {
                    // Teams' picture for it (light, dark and high contrast).
                    anchors.horizontalCenter: parent.horizontalCenter; width: 160; height: root.th.pick(131.2, 160, 160)
                    source: "../assets/illustrations/meeting-apps-empty-" + root.th.pick("light", "dark", "hc") + ".svg"
                    fillMode: Image.PreserveAspectFit; sourceSize: Qt.size(320, 320)
                }
                Text {
                    width: parent.width - 32; x: 16; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
                    text: qsTr("Add some apps for this meeting."); textFormat: Text.PlainText
                    font.family: root.th.font; font.pixelSize: 14; color: root.th.text
                }
            }
            // "Add a new app" between rules.
            Item {
                visible: !root.query
                width: content.width; height: 48
                Rectangle { x: 14; anchors.verticalCenter: parent.verticalCenter; width: (parent.width - addHead.width) / 2 - 22; height: 1; color: root.th.divider }
                Text { id: addHead; anchors.centerIn: parent; text: qsTr("Add a new app"); font.family: root.th.font; font.pixelSize: 14; color: root.th.textSecondary }
                Rectangle { x: parent.width - 14 - width; anchors.verticalCenter: parent.verticalCenter; width: (parent.width - addHead.width) / 2 - 22; height: 1; color: root.th.divider }
            }
            Repeater {
                model: root.query ? (root.found && root.found.results ? root.found.results : []) : root.addable
                AppRow { required property var modelData; app: modelData }
                onItemAdded: (i, it) => {
                    it.th = root.th
                    it.rowWidth = Qt.binding(() => content.width)
                    it.details.connect(() => root.appDetails(it.app.id, ""))
                    it.permissions.connect(() => root.appDetails(it.app.id, "permissions"))
                    it.link.connect(u => root.openLink(u))
                    it.add.connect(() => root.addApp(it.app))
                }
            }
            Column {
                visible: !!root.query && !!root.found && !root.found.loading && (root.found.results || []).length === 0
                width: content.width - 32; x: 16; topPadding: 24; spacing: 4
                Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: qsTr("No results found"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
                Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; text: qsTr("Results include only apps that can be used from here. Check your spelling and spacing or try searching for another app."); font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
            }
        }
    }
    // Footer.
    Item {
        id: footer
        anchors.bottom: parent.bottom; width: parent.width; height: 56
        Rectangle { width: parent.width; height: 1; color: root.th.divider }
        Rectangle {
            x: 16; anchors.verticalCenter: parent.verticalCenter; width: 32; height: 32; radius: 4
            color: manageHover.hovered ? root.th.rowHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: manageHover.hovered ? "apps-settings-20-filled" : "apps-settings-20"; size: 20; color: root.th.textStrong }
            HoverHandler { id: manageHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.manageApps() }
            ToolTip.visible: manageHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Manage apps")
            Accessible.role: Accessible.Button; Accessible.name: qsTr("Manage apps")
        }
        Rectangle {
            x: parent.width - 16 - width; anchors.verticalCenter: parent.verticalCenter
            width: moreRow.implicitWidth + 24; height: 32; radius: 4
            color: moreHover.hovered ? root.th.rowHover : root.th.surface
            border.width: 1; border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF")
            Row {
                id: moreRow; anchors.centerIn: parent; spacing: 6
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "add-square-20"; size: 20; color: root.th.textStrong }
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Get more apps"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
            }
            HoverHandler { id: moreHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.getMoreApps() }
            Accessible.role: Accessible.Button; Accessible.name: qsTr("Get more apps")
        }
    }

    // An app you can add: icon, name, description, rating, its links, Add.
    component LinkRun: Text {
        id: lr
        property string label
        property var th
        signal picked()
        textFormat: Text.PlainText; text: lr.label
        font.family: lr.th.font; font.pixelSize: 10; font.underline: lrHover.hovered; color: lr.th.text
        HoverHandler { id: lrHover; cursorShape: Qt.PointingHandCursor }
        // (A MouseArea takes the press, so the row's own tap, its details,
        // doesn't fire as well.)
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: lr.picked() }
        Accessible.role: Accessible.Link; Accessible.name: lr.label
        Accessible.onPressAction: lr.picked()
    }
    component AppRow: Item {
        id: row
        property var app
        property var th
        property real rowWidth
        signal details()
        signal add()
        signal permissions()
        signal link(string url)
        width: row.rowWidth; height: 90
        Rectangle { anchors.fill: parent; color: rowHover.hovered ? row.th.rowHover : "transparent" }
        HoverHandler { id: rowHover }
        TapHandler { onTapped: row.details() }
        // The 36 px icon in the app squircle (Teams desktop 26334).
        AppIcon { x: 24; y: 10; width: 36; height: 36; source: row.app.icon || "" }
        Column {
            x: 72; y: 8; width: row.width - 72 - 64
            Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: row.app.name; font.family: row.th.font; font.pixelSize: 14; font.weight: Font.Bold; color: row.th.text }
            Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: row.app.short || ""; font.family: row.th.font; font.pixelSize: 12; color: row.th.textSecondary }
            Row {
                visible: (row.app.count || 0) > 0
                spacing: 4; height: 18
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "star-16-filled"; size: 12; color: row.th.brand }
                // Teams' "<b>4.7</b> (12 ratings)", in two plain runs.
                Row {
                    anchors.verticalCenter: parent.verticalCenter
                    Text { textFormat: Text.PlainText; text: row.app.average_text || ""; font.family: row.th.font; font.pixelSize: 12; font.weight: Font.Bold; color: row.th.text }
                    Text { textFormat: Text.PlainText; text: " " + (row.app.count === 1 ? qsTr("(%1 rating)") : qsTr("(%1 ratings)")).arg(row.app.count_text || ""); font.family: row.th.font; font.pixelSize: 12; color: row.th.text }
                }
            }
            // Teams' "Privacy | Terms of use | Permissions" under each app:
            // the app's privacy and terms pages, and its details' Permissions.
            Row {
                spacing: 4; height: 16
                LinkRun { th: row.th; visible: !!row.app.privacy_url; label: qsTr("Privacy"); onPicked: row.link(row.app.privacy_url) }
                Text { visible: !!row.app.privacy_url; text: "|"; font.family: row.th.font; font.pixelSize: 10; color: row.th.textSecondary }
                LinkRun { th: row.th; visible: !!row.app.terms_url; label: qsTr("Terms of use"); onPicked: row.link(row.app.terms_url) }
                Text { visible: !!row.app.terms_url; text: "|"; font.family: row.th.font; font.pixelSize: 10; color: row.th.textSecondary }
                LinkRun { th: row.th; label: qsTr("Permissions"); onPicked: row.permissions() }
            }
        }
        Rectangle {
            x: row.width - 22 - width; y: 12; width: Math.max(40, addLabel.implicitWidth + 16); height: 24; radius: 4
            color: addHover.hovered ? row.th.rowHover : row.th.surface
            border.width: 1; border.color: row.th.pick("#D1D1D1", "#666666", "#FFFFFF")
            Text { id: addLabel; anchors.centerIn: parent; text: qsTr("Add"); font.family: row.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: row.th.text }
            HoverHandler { id: addHover; cursorShape: Qt.PointingHandCursor }
            // (Taking the press: Add doesn't open the details too.)
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: row.add() }
            Accessible.role: Accessible.Button; Accessible.name: qsTr("Add") + " " + row.app.name
        }
    }
    function searchForTest(t) { search.text = t }
    function stateForTest() { return JSON.stringify({ recent: recentApps.map(a => a.name), apps: meetingApps.map(t => t.name), addable: addable.slice(0, 12).map(a => a.name), query: query, found: found && found.results ? found.results.slice(0, 12).map(a => a.name) : null }) }
}
