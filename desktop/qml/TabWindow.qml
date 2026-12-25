// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Window
import QtQuick.Controls

// A channel tab in a window of its own: Teams' "Open tab in new window"
// (measured on winpc, 2026-11-09).
// - The window opens 946 x 593 with Teams' child-window title row; the
//   title is "<team> / <channel>".
// - An app tab gets Teams' tab header (entity-header, 61 tall, white, a
//   0.67 px #E0E0E0 line under it, padding 0 7 0 20): the app's icon (32,
//   round) at 20, its name (18/25.7 bold) 20 after it, and at the right the
//   header actions (30 x 44, 20 px icons, in this order): Reload tab, Go to
//   website (when the tab has a website), Copy link, About this tab, App
//   permissions (when the app asks for device permissions), after "Show
//   tab conversation" (32 x 20) for tabs that have one; it opens the tab's
//   conversation beside the tab, in this window.
// - A channel Page (popOutChannelPage) has no tab header: the page fills
//   the window under the title row, which reads the app's own name.
Window {
    id: win
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// The tab, as the backend lists it (Tab: id, name, app_id, kind,
    /// content_url, website_url, menu).
    property var tab: ({})
    property string teamId: ""
    property string channelId: ""
    property string teamName: ""
    property string channelName: ""
    property bool pinned: false
    readonly property bool isPage: tab.kind === "ChannelPage"
    /// The header's text and icons: black in the window of its own (as
    /// measured; the channel's header uses #242424).
    readonly property color ink: win.th.pick("#000000", "#FFFFFF", "#FFFFFF")
    /// The app's About (name, icon), once loaded.
    property var about: null
    signal aboutRequested()
    title: isPage ? Qt.application.name : teamName + " / " + channelName
    width: 946; height: 593
    color: win.th.surface
    flags: Qt.Window | (pinned ? Qt.WindowStaysOnTopHint : 0)

    function takeAbout() {
        const r = Backends.appHost.appAboutJson ? JSON.parse(Backends.appHost.appAboutJson) : null
        if (r && r.app === win.tab.app_id && r.about) win.about = r.about
    }
    Component.onCompleted: { takeAbout(); if (tab.app_id && !about) Backends.appHost.appAboutLoad(tab.app_id) }
    Connections {
        target: Backends.appHost
        enabled: !win.about
        function onAppAboutJsonChanged() { win.takeAbout() }
    }

    /// The tab's menu keys (what Teams offers for this tab).
    readonly property var keys: (tab.menu || []).map(e => e.key)
    property bool conversationOpen: false
    function act(key) {
        if (key === "conversation") win.conversationOpen = !win.conversationOpen
        else if (key === "reloadTab") win.reload()
        else if (key === "goToWebsite") { if (tab.website_url) Backends.core.openExternal(tab.website_url) }
        else if (key === "copyLink") Backends.appHost.copyTabLink(win.teamId, win.channelId, JSON.stringify(win.tab))
        else if (key === "aboutTab") aboutDialog.start(win.tab)
        else if (key === "devicePermissions") appPermissions.show(win.tab.app_id)
    }
    function reload() { const p = pageLoader.item as LoopPage; if (p) p.reload(); const h = hostLoader.item as WebApp; if (h) h.reload() }
    function actionsForTest() { return headerActions.model.map(a => a.key) }
    function startConversationForTest() { (convPane.item as TabConversationPane)?.startForTest() }

    ChildWindowTitleBar {
        id: titleRow
        title: win.title
        pinned: win.pinned
        onTogglePin: win.pinned = !win.pinned
    }

    Rectangle {
        id: header
        visible: !win.isPage
        anchors.top: titleRow.bottom
        width: parent.width; height: visible ? 61 : 0
        color: win.th.surface
        AppIcon {
            x: 20; anchors.verticalCenter: parent.verticalCenter
            width: 32; height: 32
            source: win.tab.icon || (win.about ? win.about.icon : "")
        }
        Text {
            x: 72; anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, actionsRow.x - x - 8)
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: win.about ? win.about.name : ""
            font.family: win.th.font; font.pixelSize: 18; font.weight: Font.Bold
            lineHeight: 25.7; lineHeightMode: Text.FixedHeight
            color: win.ink
        }
        Row {
            id: actionsRow
            anchors.right: parent.right; anchors.rightMargin: 7
            anchors.verticalCenter: parent.verticalCenter
            Repeater {
                id: headerActions
                model: [
                    { key: "conversation", icon: win.conversationOpen ? "chat-20-filled" : "chat-20", tip: win.conversationOpen ? qsTr("Hide tab conversation") : qsTr("Show tab conversation"), show: win.tab.can_converse === true, w: 32, h: 20 },
                    { key: "reloadTab", icon: "arrow-clockwise-20", tip: qsTr("Reload tab") },
                    { key: "goToWebsite", icon: "globe-20", tip: qsTr("Go to website"), show: !!win.tab.website_url },
                    { key: "copyLink", icon: "link-20", tip: "" },
                    { key: "aboutTab", icon: "info-20", tip: qsTr("About this tab") },
                    { key: "devicePermissions", icon: "shield-keyhole-20", tip: qsTr("App permissions"), show: win.keys.indexOf("devicePermissions") >= 0 }
                ].filter(a => a.show !== false)
                Rectangle {
                    id: hcFill1
                    required property var modelData
                    width: modelData.w || 30; height: modelData.h || 44; radius: 4
                    anchors.verticalCenter: parent ? parent.verticalCenter : undefined
                    color: ah.hovered ? win.th.hover : "transparent"
                    FluentIcon { anchors.centerIn: parent; name: parent.modelData.icon; size: 20; color: win.th.onFill(hcFill1, parent.modelData.key === "conversation" && win.conversationOpen ? win.th.brand : win.ink) }
                    HoverHandler { id: ah; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: win.act(parent.modelData.key) }
                    ToolTip.visible: ah.hovered && modelData.tip.length > 0
                    ToolTip.delay: 500
                    ToolTip.text: modelData.tip
                    Accessible.role: Accessible.Button
                    Accessible.name: modelData.tip || qsTr("Copy link")
                }
            }
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: win.th.tableBorder; color: win.th.divider }
    }

    // The tab's content: a Page is OST's web view of it; an app tab OST
    // can't host yet says so, as it does in the channel.
    Loader {
        id: pageLoader
        active: win.isPage && !!win.tab.content_url
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: convPane.left }
        // The page in Loop's own page container, as the channel shows it.
        sourceComponent: LoopPage { kind: "channelPages"; componentUrl: win.tab.content_url }
    }
    // An app tab: its page in OST's TeamsJS host, as in the channel.
    property string teamThread: ""
    readonly property bool hosted: !win.isPage && (win.tab.kind === "Extension" || win.tab.kind === "OneNote") && !!win.tab.content_template
    function hostedForTest() { return hostLoader.item }
    Loader {
        id: hostLoader
        active: win.hosted
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: convPane.left }
        sourceComponent: WebApp {
            showHeader: false; teamsHost: true
            // (The tab's address must be the app's own, TASK-0574.)
            validFirst: true
            appName: win.tab.name || ""; appId: win.tab.app_id || ""
            hostContext: ({ entityId: win.tab.entity_id || "", subEntityId: "", isMultiWindow: true })
            hostThread: win.channelId; hostTeamThread: win.teamThread; hostTabId: win.tab.id || ""
            location: win.channelName + (win.teamName ? " · " + win.teamName : "")
            homeTemplate: win.tab.content_template || ""
        }
    }
    Column {
        visible: !win.isPage && !win.hosted
        x: (convPane.x - width) / 2; anchors.verticalCenter: parent.verticalCenter
        spacing: 8
        FluentIcon { anchors.horizontalCenter: parent.horizontalCenter; name: "info-16"; size: 32; color: win.th.textSecondary }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            textFormat: Text.PlainText
            text: qsTr("%1 isn't available in OST yet.").arg(win.tab.name || "")
            font.family: win.th.font; font.pixelSize: win.th.base; color: win.th.textSecondary
        }
    }

    // The tab's conversation, beside it. Loaded by its URL: the pane holds
    // a Conversation, which opens this window, and QML can't compile a type
    // that (through others) contains itself.
    Loader {
        id: convPane
        active: win.conversationOpen
        visible: active
        anchors { top: header.bottom; bottom: parent.bottom; right: parent.right }
        width: active ? 360 : 0
        source: Qt.resolvedUrl("TabConversationPane.qml")
        onLoaded: {
            item.tab = Qt.binding(() => win.tab)
            item.teamId = Qt.binding(() => win.teamId)
            item.teamName = Qt.binding(() => win.teamName)
            item.channelId = Qt.binding(() => win.channelId)
            item.myName = Qt.binding(() => Backends.core.userName)
            item.channelTabs = Qt.binding(() => [win.tab])
            const pane = item as TabConversationPane
            pane.closed.connect(() => win.conversationOpen = false)
        }
    }
    TabAboutDialog { id: aboutDialog }
    AppPermissionsDialog { id: appPermissions }
}
