// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Workflows (a channel's menu ▸ Workflows; Teams' dialog, measured on winpc
// 2026-11-09): 900 x 634.4, radius 8. Teams' own header: the Workflows
// app's icon (32, squircle) at (32, 38.7), "Workflows" (20/28.6 bold) at
// 76, Close (32 x 55.4) at 836, 27 down; under it, 90.4 down, the Workflows
// web app Teams embeds (automations.teams.cloud.microsoft, channel
// workflows in its modal mode), 544 tall.
Popup {
    id: dlg
    /// The window's theme, typed: read it as dlg.th.<token> (TASK-0666).
    readonly property Theme th: theme
    // (No meeting's people: workflows; what is typed in it stays when a
    // meeting's masking tightens. TASK-0642.)
    property bool keepOnMasking: true
    readonly property string appId: "c3a1996d-db0f-4857-a6ea-7aabf0266b00"
    property string channelId: ""
    property string channelName: ""
    property string teamId: ""
    property string teamName: ""
    /// A chat's Set workflows (Teams' chatworkflows with the chat's name
    /// and id, measured 2026-11-09).
    property string chatId: ""
    property string chatName: ""
    property var about: null
    readonly property string url: {
        if (!channelId && !chatId) return ""
        const q = (chatId ? [
            ["renderMode", "modal"], ["subContext", "chatworkflows"],
            ["chatName", chatName], ["chatId", chatId]
        ] : [
            ["renderMode", "modal"], ["subContext", "channelworkflows"],
            ["channelName", channelName], ["channelId", channelId],
            ["teamId", teamId], ["teamName", teamName]
        ]).concat([
            ["theme", dlg.th.dark ? "dark" : "default"], ["locale", "en-us"], ["ringId", Backends.call.clientRing()],
            ["userId", Backends.core.userOid], ["tenantId", Backends.core.tenantId()],
            ["clientType", "desktop"]
        ]).map(p => p[0] + "=" + encodeURIComponent(p[1])).join("&")
        return "https://automations.teams.cloud.microsoft/webapps/workflows/prod/home?" + q
    }
    function startChat(id, name) {
        chatId = id; chatName = name; channelId = ""
        takeAbout()
        if (!about) Backends.appHost.appAboutLoad(appId)
        open()
    }
    function start(cid, cname, tid, tname) {
        chatId = ""; channelId = cid; channelName = cname; teamId = tid; teamName = tname
        takeAbout()
        if (!about) Backends.appHost.appAboutLoad(appId)
        open()
    }
    function takeAbout() {
        const r = Backends.appHost.appAboutJson ? JSON.parse(Backends.appHost.appAboutJson) : null
        if (r && r.app === dlg.appId && r.about) dlg.about = r.about
    }
    Connections { target: Backends.appHost; enabled: !dlg.about; function onAppAboutJsonChanged() { dlg.takeAbout() } }

    anchors.centerIn: Overlay.overlay
    modal: true; width: 900; height: 634.4; padding: 0
    background: FluentSurface { depth: 64; radius: 8; color: dlg.th.surface }
    onClosed: page.active = false
    onOpened: page.active = true
    contentItem: Item {
        AppIcon {
            x: 32; y: 38.7; width: 32; height: 32
            source: dlg.about ? dlg.about.icon : ""
        }
        Text {
            x: 76; y: 40.4
            text: qsTr("Workflows")
            font.family: dlg.th.font; font.pixelSize: 20; font.weight: Font.Bold
            lineHeight: 28.6; lineHeightMode: Text.FixedHeight
            color: dlg.th.text
        }
        Rectangle {
            id: hcFill1
            x: 836; y: 27; width: 32; height: 55.4; radius: 4
            color: closeHover.hovered ? dlg.th.rowHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: dlg.th.onFill(hcFill1, dlg.th.textStrong) }
            HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: dlg.close() }
            Accessible.role: Accessible.Button; Accessible.name: qsTr("Close")
        }
        Loader {
            id: page
            active: false
            x: 0; y: 90.4; width: parent.width; height: parent.height - 90.4
            // Teams' task module: the Workflows page in its TeamsJS host
            // (frameContext task, no deeply nested NAA; the session is the
            // conversation's id, measured 2026-11-16).
            sourceComponent: WebApp { showHeader: false; appName: "Workflows"; appId: dlg.appId; home: dlg.url
                teamsHost: true; frameContext: "task"; deepNaa: false
                hostThread: dlg.chatId || dlg.channelId; hostSessionId: dlg.chatId || dlg.channelId
                hostContext: ({ entityId: "", subEntityId: "", dialogParameters: {} }) }
        }
    }
}
