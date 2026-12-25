pragma ComponentBehavior: Bound
// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Teams' tab configuration dialog (platform-modal app-configuration
// dialog), for the Website app, measured on winpc 2026-11-16 (CSS px,
// docs/spec/add-a-tab.md):
// - 600 x 593.3, padding 24, radius 8, Teams' dialog shadow;
// - the header (platform-app-config-header) at (24.7, 32.7): the app's
//   36 px round icon on #FAFAFA, its name 14/20 semibold at 72.7, "About"
//   (96 x 31.3, brand 14) and Close (32 x 31.3, dismiss 20 #424242) at the
//   right;
// - the message bar at 91.9: 550.7 x 32.7, #F0F0F0, a 0.67 #D1D1D1 line,
//   radius 4, the 14 px filled info icon at 5.6, "This site will be added
//   as a tab and open in a browser window." (12/16 semibold) at 27.6, and
//   a close button (32 x 31.3);
// - "Tab name" (14/20) at 140.6, its field (550.7 x 32, #F5F5F5, radius
//   4, text at 12, brand focus line) at 160.6 with a 20 px validity icon 10
//   from its end (the filled check in brand, or the filled error circle in
//   red);
// - "URL*" at 222.6, its field at 242.6 (no icon while empty); an invalid
//   URL shows "That isn't a valid URL." (14/20, #D13438) at the label
//   row's end;
// - the hint (12/16, light) at 284.6;
// - the footer at 526.7: the checkbox (checked, brand) and "Post to the
//   chat (channel) about this tab" (14/20) at 60.7; Back (96 x 32,
//   outline) and Save (96 x 32, brand; #F0F0F0 / #BDBDBD while off).
// A tab's Settings (Teams' updateTab, measured on winpc 2026-11-20 with
// SharePoint's channel tab) is the same dialog for the tab's app: 600 x
// 602.3, the header named "<app> settings dialog", the app's
// configuration page framed 550.7 x 412 at (24.7, 93.9) with the tab's
// context, and a footer (at 520.9) with only Save (96 x 31.3, right). Save
// asks the page to save; its settings replace the tab's address, website
// and entity in the channel's tab property (the tab keeps its name, as
// Teams keeps it), and the tab's page is framed again at the new address.
Popup {
    id: root
    // (No meeting's people: a tab; what is typed in it stays when a
    // meeting's masking tightens. TASK-0642.)
    property bool keepOnMasking: true
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// The app being configured: {id, name, icon}.
    property var app: null
    property bool channel: false
    property string conversationId: ""
    property string teamId: ""
    /// The channel's team thread (the app's context: its team site).
    property string teamThread: ""
    /// A channel meeting's id (its post's; Teams' base64 of
    /// "0#<channel>#<post>") for its configuration page's context, set by
    /// the call window; "" lets the app host fill a chat's.
    property string meetingId: ""
    /// The configuration page's context: an update's tab entity, and a
    /// channel meeting's id.
    readonly property var configContext: {
        var c = update ? { entityId: updating.entity_id || "", subEntityId: "" } : {}
        if (meetingId) c.meetingId = meetingId
        return c
    }
    property bool saving: false
    property string failure: ""
    property bool barShown: true
    /// What another app's configuration page reported (TeamsJS
    /// setValidityState / setSettings).
    property bool appValid: false
    property var appSettings: null
    signal back()
    signal about(var app)
    signal saved(string tabId)
    /// The tab being set up again (its Settings), or null when adding.
    property var updating: null
    /// Added from an event's Manage apps (Teams' dialog there has no Back
    /// and no post to the chat).
    property bool eventApp: false
    /// Added to a channel meeting (its "+"): the tab goes on the meeting's
    /// post ("<channel>;messageid=<post>"); Teams' dialog there has no
    /// "Post to …" (winpc, 2026-11-29: only Back and Save), and the app's
    /// page sees the meeting's channel.
    readonly property bool meetingPost: conversationId.indexOf(";messageid=") > 0
    readonly property string hostConversation: conversationId.split(";")[0]
    readonly property bool update: !!updating
    signal updated(string tabId)
    anchors.centerIn: Overlay.overlay
    modal: true; focus: true
    width: 600; height: root.calendarApp ? 279 : update ? 602.3 : 593.3
    padding: 0
    closePolicy: Popup.CloseOnEscape
    background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
    Overlay.modal: Rectangle { color: root.th.hc("#66000000", "#80000000") }

    readonly property string nameError: {
        const v = nameField.text
        if (v.trim() === "") return qsTr("Name is required")
        if (v.length > 128) return qsTr("Tab name cannot exceed %1 characters.").arg(128)
        return ""
    }
    readonly property string urlError: Backends.core.websiteUrlError(urlField.text)
    /// The Website app is configured here; any other app's configuration
    /// is its own page, which Teams embeds in this dialog (24.7, 75.9,
    /// 550.7 x 452.8) and which turns Save on through TeamsJS
    /// (pages.config.setValidityState). OST hosts that page in its TeamsJS
    /// host (frameContext settings; docs/spec/app-host.md). Save asks the
    /// page to save (settings.save); once it has set its settings and
    /// answered settings.save.success, the tab is added as Teams'
    /// createPlatformTab adds it (api::tab_add::add_app_tab).
    readonly property bool website: !!app && app.id === "com.microsoft.teamspace.tab.web"
    /// The Channel calendar app has no configuration page: Teams' own
    /// dialog names the tab (Teams on the web, 2026-12-09: 600 x 279; "You're
    /// adding a calendar to **<channel>** channel." and "All events created
    /// and shared to the channel will be added to this calendar." (14/20)
    /// from 85; "Tab name" at 149 and its field ("Channel Calendar") at 170;
    /// Back and Save at 222; no post).
    readonly property bool calendarApp: !!app && app.id === "44263ed4-f1ac-4e96-93aa-d24dd50459ea"
    /// The channel's name (the calendar dialog's message).
    property string placeName: ""
    readonly property bool valid: website ? (!nameError && !urlError && urlField.text.length > 0) : calendarApp ? !nameError : (appValid && !!configPage.item)

    /// Opened from the Store's quick-start dialog (its app): Back returns
    /// there rather than to Add a tab.
    property var backTo: null
    function start(a, id, team, isChannel) {
        updating = null; backTo = null
        app = a; conversationId = id; teamId = team || ""; channel = isChannel
        saving = false; failure = ""; barShown = true; appValid = false; appSettings = null
        nameField.text = root.calendarApp ? qsTr("Channel Calendar") : a && a.name ? a.name : qsTr("Website")
        urlField.text = ""
        post.checked = true
        eventApp = false
        open()
    }
    /// Settings on tab `t` (Tab: app_id, icon, config_url, entity_id, id)
    /// of conversation `id`.
    function startUpdate(t, id, team, isChannel) {
        // Teams offers Settings only on tabs whose app can be set up again
        // (api::tabs::menus: the app's configuration page is then known);
        // without that page the dialog would stay empty.
        if (!t || !t.config_url) { console.warn("Tab settings: the tab has no configuration page"); return }
        updating = t; backTo = null
        app = { id: t.app_id, name: "", icon: t.icon || "", config_url: t.config_url || "" }
        conversationId = id; teamId = team || ""; channel = isChannel
        saving = false; failure = ""; appValid = false; appSettings = null
        takeAppName()
        if (!app.name) Backends.appHost.appAboutLoad(t.app_id)
        open()
    }
    // The app's name (the dialog's header) from its definition.
    function takeAppName() {
        const r = Backends.appHost.appAboutJson ? JSON.parse(Backends.appHost.appAboutJson) : null
        if (root.updating && r && r.app === root.app.id && r.about && r.about.name)
            root.app = Object.assign({}, root.app, { name: r.about.name, icon: root.app.icon || r.about.icon || "" })
    }
    Connections {
        target: Backends.appHost
        enabled: root.update && root.opened && !root.app.name
        function onAppAboutJsonChanged() { root.takeAppName() }
    }
    // The tab rewritten with the page's settings (Teams keeps the tab's
    // name: SharePoint's suggested name was left out on winpc).
    readonly property string updateCall: "tabupdate:" + hostIdSeed
    readonly property string hostIdSeed: Math.floor(Math.random() * 1e9).toString(36)
    function appUpdated(settings) {
        const s = Object.assign({}, settings || appSettings || {})
        delete s.suggestedDisplayName
        Backends.appHost.appHostRequest(app.id, conversationId, "", updating.id, "saveTab", updateCall, JSON.stringify({ settings: s }))
    }
    Connections {
        target: Backends.appHost
        enabled: root.update && root.saving
        function onAppHostReply(id, json) {
            if (id !== root.updateCall) return
            const r = JSON.parse(json || "{}")
            root.saving = false
            if (r.ok) { const t = root.updating.id; root.close(); root.updated(t) }
            else root.failure = qsTr("Unable to save %1 tab configuration.").arg(root.app.name)
        }
    }
    function save() {
        if (!valid || saving) return
        saving = true; failure = ""
        if (website) Backends.appHost.addWebsiteTab(teamId, conversationId, nameField.text.trim(), urlField.text, post.checked && !meetingPost)
        else if (root.calendarApp) root.appSaved({ suggestedDisplayName: root.nameField.text.trim() })
        else configPage.item.requestSave()
    }
    function appSaved(settings) {
        Backends.appHost.addAppTab(teamId, conversationId, app.id, app.name || "", JSON.stringify(settings || appSettings || {}), post.checked && !meetingPost)
    }
    onOpened: if (root.calendarApp) nameField.forceActiveFocus(); else urlField.forceActiveFocus()
    Connections {
        target: Backends.appHost
        enabled: root.opened && root.saving
        function onChannelTabResultChanged() {
            const r = JSON.parse(Backends.appHost.channelTabResult || "{}")
            if (r.op !== "add" || r.conversation !== root.conversationId) return
            root.saving = false
            if (r.ok) { root.close(); root.saved(r.tab) }
            else root.failure = qsTr("Unable to save %1 tab configuration.").arg(root.website || root.calendarApp ? nameField.text.trim() : root.app.name)
        }
    }

    // A filled field with Fluent's brand focus line.
    component Field: Rectangle {
        id: fld
        property alias input: ti
        property string a11yName: ""
        property string iconName: ""
        property color iconColor: root.th.brandFill
        width: 550.7; height: 32; radius: 4
        color: root.th.inputFilled; border.width: 0.67; border.color: root.th.transparentStroke
        TextInput {
            id: ti
            x: 12; width: parent.width - 12 - (fld.iconName ? 40 : 12); anchors.verticalCenter: parent.verticalCenter
            font.family: root.th.font; font.pixelSize: 14; color: root.th.text; clip: true
            selectByMouse: true
            Keys.onReturnPressed: root.save()
            Keys.onEnterPressed: root.save()
            Accessible.role: Accessible.EditableText
            Accessible.name: fld.a11yName
        }
        Rectangle { visible: ti.activeFocus; anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1; color: root.th.brand }
        FluentIcon {
            visible: !!fld.iconName
            anchors.right: parent.right; anchors.rightMargin: 10.7; anchors.verticalCenter: parent.verticalCenter
            name: fld.iconName || "dismiss-20"; size: 20; color: fld.iconColor
        }
    }
    component Button96: Rectangle {
        id: b
        property string label
        property bool primary: false
        signal clicked()
        width: 96; height: 32; radius: 4
        color: !enabled ? root.th.bgDisabled : primary ? (bh.hovered ? root.th.brandHover : root.th.brandFill) : (bh.hovered ? root.th.menuHover : root.th.surface)
        border.width: 0.67; border.color: primary || !enabled ? "transparent" : root.th.stroke
        Text { anchors.centerIn: parent; textFormat: Text.PlainText; text: b.label; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(b, !b.enabled ? root.th.disabled : b.primary ? root.th.textOnBrand : root.th.text) }
        HoverHandler { id: bh; cursorShape: b.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor }
        TapHandler { enabled: b.enabled; onTapped: b.clicked() }
        Accessible.role: Accessible.Button; Accessible.name: label
    }

    // Header.
    Item {
        x: 24.7; y: 32.7; width: 550.7; height: 43.2
        Accessible.role: Accessible.Grouping
        Accessible.name: root.update ? qsTr("%1 settings dialog").arg(root.app ? root.app.name : "") : ""
        Rectangle {
            id: iconBox
            y: 3.6; width: 36; height: 36; radius: 18; color: root.th.quoteFill; clip: true
            Image { anchors.fill: parent; source: { Backends.core.emoticonsVersion; return Backends.core.appPicture(root.app && root.app.icon ? root.app.icon : "") }
                sourceSize: Qt.size(72, 72); fillMode: Image.PreserveAspectCrop; asynchronous: true; smooth: true }
            RoundedCorners { anchors.fill: parent; radius: 18; background: root.th.surface }
        }
        Text { x: 48; y: 11.6; height: 20; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: root.app ? root.app.name : ""; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text; Accessible.role: Accessible.Heading; Accessible.name: text }
        Rectangle {
            id: aboutBtn
            x: 422.6; y: 5.9; width: 96; height: 31.3; radius: 4
            color: aboutHover.hovered ? root.th.menuHover : "transparent"
            Text { anchors.centerIn: parent; text: qsTr("About"); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(aboutBtn, root.th.brandLink) }
            HoverHandler { id: aboutHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.about(root.app) }
            Accessible.role: Accessible.Button; Accessible.name: qsTr("About")
        }
        Rectangle {
            id: closeBtn
            x: 518.6; y: 5.9; width: 32; height: 31.3; radius: 4
            color: closeHover.hovered ? root.th.menuHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(closeBtn, root.th.textStrong) }
            HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.close() }
            Accessible.role: Accessible.Button; Accessible.name: qsTr("Close")
        }
    }

    Loader {
        id: configPage
        active: root.opened && !root.website && !!root.app && !!root.app.config_url
        x: 24.7; y: root.update ? 93.9 : 75.9; width: 550.7; height: root.update ? 412 : 452.8
        sourceComponent: WebApp {
            showHeader: false; appName: root.app ? root.app.name : ""; appId: root.app ? root.app.id : ""
            // The page's address filled from the tab's context as Teams
            // fills it (the team's site for SharePoint); Settings adds the
            // tab's own entity.
            homeTemplate: root.app ? root.app.config_url : ""
            hostContext: root.configContext
            // Settings: the page asks for the tab's current settings
            // (settings.getSettings), as Teams answers them.
            hostTabSettings: root.update ? ({ entityId: root.updating.entity_id || "", contentUrl: root.updating.content_url || "", websiteUrl: root.updating.website_url || "", suggestedDisplayName: root.updating.name || "" }) : null
            hostTabId: root.update ? root.updating.id : ""
            teamsHost: true; frameContext: "settings"; hostThread: root.hostConversation; hostTeamThread: root.teamThread
            onHostEvent: (name, json) => {
                if (name === "validity") root.appValid = JSON.parse(json).valid
                else if (name === "settings") root.appSettings = JSON.parse(json)
                else if (name === "saveSuccess" && root.saving && root.update) root.appUpdated(JSON.parse(json))
                else if (name === "saveSuccess" && root.saving) root.appSaved(JSON.parse(json))
                else if (name === "saveFailure" && root.saving) { root.saving = false; root.failure = qsTr("Unable to save %1 tab configuration.").arg(root.app.name) }
            }
        }
    }
    // The Website app's form, and the Channel calendar's own (its message,
    // then the tab's name).
    Column {
        visible: root.website || root.calendarApp
        x: 24.7; y: root.calendarApp ? 85 : 91.9; width: 550.7
        Item {
            visible: root.calendarApp
            width: parent.width; height: 64
            // (Plain texts side by side, the channel's name in bold.)
            Row {
                width: parent.width; height: 20
                Text { id: calPre; textFormat: Text.PlainText; text: qsTr("You're adding a calendar to "); font.family: tabNameLabel.font.family; font.pixelSize: 14; color: tabNameLabel.color }
                Text { width: Math.min(implicitWidth, parent.width - calPre.implicitWidth - calPost.implicitWidth); elide: Text.ElideRight; textFormat: Text.PlainText; text: root.placeName; font.family: calPre.font.family; font.pixelSize: 14; font.weight: Font.Bold; color: calPre.color }
                Text { id: calPost; textFormat: Text.PlainText; text: qsTr(" channel."); font.family: calPre.font.family; font.pixelSize: 14; color: calPre.color }
            }
            Text {
                y: 20; width: parent.width; wrapMode: Text.Wrap
                text: qsTr("All events created and shared to the channel will be added to this calendar.")
                font.family: calPre.font.family; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: calPre.color
            }
            Accessible.role: Accessible.StaticText
            Accessible.name: qsTr("You're adding a calendar to %1 channel.").arg(root.placeName) + " " + qsTr("All events created and shared to the channel will be added to this calendar.")
        }
        // The message bar.
        Rectangle {
            id: bar
            visible: root.barShown && root.website
            width: parent.width; height: 32.7; radius: 4
            color: root.th.inputFilledDark; border.width: 0.67; border.color: root.th.stroke
            FluentIcon { x: 5.6; anchors.verticalCenter: parent.verticalCenter; name: "info-16"; size: 14; color: root.th.onFill(bar, root.th.text) }
            Text { x: 27.6; anchors.verticalCenter: parent.verticalCenter; text: qsTr("This site will be added as a tab and open in a browser window."); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.onFill(bar, root.th.text) }
            Rectangle {
                id: barClose
                x: parent.width - 37.7; y: 0.7; width: 32; height: 31.3; radius: 4
                color: barCloseHover.hovered ? root.th.menuHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(barClose, root.th.textStrong) }
                HoverHandler { id: barCloseHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.barShown = false }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Close")
            }
            Accessible.role: Accessible.AlertMessage
            Accessible.name: qsTr("This site will be added as a tab and open in a browser window.")
        }
        Item { width: 1; height: root.barShown && root.website ? 16 : 0 }
        Item {
            width: parent.width; height: 20
            Text { id: tabNameLabel; text: qsTr("Tab name"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
            Text { anchors.right: parent.right; textFormat: Text.PlainText; text: root.nameError; font.family: root.th.font; font.pixelSize: 14; color: root.th.redForeground3; Accessible.role: Accessible.AlertMessage; Accessible.name: text }
        }
        Field {
            id: nameBox
            a11yName: qsTr("Tab name")
            iconName: root.calendarApp ? "" : root.nameError ? "error-circle-20-filled" : "checkmark-circle-20-filled"
            iconColor: root.nameError ? root.th.redForeground1 : root.th.brandFill
        }
        Item { visible: root.website; width: 1; height: 30 }
        Item {
            visible: root.website
            width: parent.width; height: 20
            Text { text: qsTr("URL*"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
            Text { anchors.right: parent.right; textFormat: Text.PlainText; text: root.urlError; font.family: root.th.font; font.pixelSize: 14; color: root.th.redForeground3; Accessible.role: Accessible.AlertMessage; Accessible.name: text }
        }
        Field {
            id: urlBox
            visible: root.website
            iconName: urlField.text.length === 0 ? "" : root.urlError ? "error-circle-20-filled" : "checkmark-circle-20-filled"
            iconColor: root.urlError ? root.th.redForeground1 : root.th.brandFill
            a11yName: qsTr("URL")
        }
        Item { visible: root.website; width: 1; height: 10 }
        Text {
            visible: root.website
            width: parent.width; wrapMode: Text.Wrap
            text: qsTr("*Make sure you're only linking to sites that start with 'https://' and contain trustworthy web content. That way, you and your team can stay secure.")
            font.family: root.th.font; font.pixelSize: 12; font.weight: Font.Light; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.text
        }
        Item { width: 1; height: 12 }
        Text {
            visible: !!root.failure
            width: parent.width; wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: root.failure
            font.family: root.th.font; font.pixelSize: 14; color: root.th.redForeground3
            Accessible.role: Accessible.AlertMessage; Accessible.name: text
        }
    }
    Text {
        visible: !root.website && !root.calendarApp && !!root.failure
        x: 24.7; y: root.update ? 500.9 : 506.7; width: 550.7
        textFormat: Text.PlainText
        text: root.failure; elide: Text.ElideRight
        font.family: root.th.font; font.pixelSize: 14; color: root.th.redForeground3
        Accessible.role: Accessible.AlertMessage; Accessible.name: text
    }
    readonly property TextInput nameField: nameBox.input
    readonly property TextInput urlField: urlBox.input

    // Footer.
    Item {
        x: 24.7; y: root.calendarApp ? 212 : root.update ? 520.9 : 526.7; width: 550.7; height: 42
        Item {
            id: post
            visible: !root.update && !root.eventApp && !root.meetingPost && !root.calendarApp
            property bool checked: true
            y: 8; width: 56.7 - 24.7 + postLabel.implicitWidth + 12; height: 36
            Rectangle {
                id: box
                x: 8; y: 10; width: 16; height: 16; radius: 2
                color: post.checked ? root.th.checkedFill : "transparent"
                border.width: post.checked ? 0 : 1; border.color: root.th.textStrong
                FluentIcon { visible: post.checked; anchors.centerIn: parent; name: "checkmark-12"; size: 12; color: root.th.onFill(box, root.th.textOnBrand) }
            }
            Text { id: postLabel; x: 36; anchors.verticalCenter: parent.verticalCenter; text: root.channel ? qsTr("Post to the channel about this tab") : qsTr("Post to the chat about this tab"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: post.checked = !post.checked }
            Accessible.role: Accessible.CheckBox; Accessible.name: postLabel.text; Accessible.checked: checked
        }
        Row {
            anchors.right: parent.right; y: 10; spacing: 10
            Button96 { visible: !root.update && !root.eventApp; label: qsTr("Back"); onClicked: { root.close(); root.back() } }
            Button96 { label: qsTr("Save"); primary: true; enabled: root.valid && !root.saving; onClicked: root.save() }
        }
    }

    function setPost(on) { post.checked = on }
    function configPageForTest() { return configPage.item }
    function fillForTest(name, url) { nameField.text = name; urlField.text = url }
    function stateForTest() { return JSON.stringify({ name: nameField.text, url: urlField.text, nameError: nameError, urlError: urlError, valid: valid, saving: saving, failure: failure, appValid: appValid, appSettings: appSettings }) }
}
