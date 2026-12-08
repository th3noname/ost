import QtQuick
import QtCore
import QtQuick.Window
import QtQuick.Controls.Basic
import QtWebEngine
import QtWebChannel
import com.ost.desktop

// A web app Teams embeds (Whiteboard, Clipchamp, Help), shown in place as
// Teams shows it: the app's header (Teams' entity header when the app's id
// is known; else icon and name, Reload, Open in browser), then the page. Pages keep their sign-in in OST's own web profile (one for the
// whole app, in Main.qml; stored on disk, like Teams'), only https pages load, and pop-ups (sign-in)
// open in a window of their own.
Item {
    id: root
    property string appName
    property string appIcon
    property color appColor: theme.brand
    property url home
    /// The app's own header (icon, name, Reload, Open in browser); off for
    /// a channel tab, which Teams shows bare under the channel's tabs.
    property bool showHeader: true
    /// A channel's Page: show only the Loop page itself (its toolbar and
    /// canvas), as Teams draws it, without the Loop app around it.
    property bool pageOnly: false
    readonly property alias view: web
    // ---- Personal apps (docs/spec/app-host.md "Personal apps") ---------
    // An app opened from the app bar (Whiteboard, Shifts, Clipchamp,
    // Copilot, the Office apps): Teams frames the app's personal tab (its
    // definition's staticTabs) in its host, with Teams' app header unless
    // the app is full screen.
    property bool personalApp: false
    /// The personal tab to open (else the app's first).
    property string personalEntity: ""
    /// The personal tab's subEntityId (a deep link's context).
    property string personalSubEntity: ""
    /// The tab Teams opens (from the definition): entity_id, content_url…
    property var personalTab: null
    property bool personalFullScreen: false
    /// Server-rendered app (Copilot): Teams posts its first page a form
    /// with the app's token (app_host.js).
    property bool ssr: false
    /// The frame's `allow` list when it differs from Teams' default.
    property string frameAllow: ""
    /// Capabilities Teams adds to its runtime answer for this app.
    property var runtimeSupports: null
    /// The host's shortcuts for shortcutRelay.getHostShortcuts, where the
    /// window's differ from the main window's (the meeting window's).
    property var hostShortcuts: null
    /// TeamsJS hostClientType ("desktop", as Teams desktop).
    property string hostClientType: "desktop"
    /// An Office file's page: "<serviceName>.<ctx>" of who opened it.
    property string officeSource: ""
    readonly property bool headerShown: showHeader && !personalFullScreen

    /// A see-through page (Annotate: ink over the shared screen).
    property bool transparentPage: false
    Rectangle { anchors.fill: parent; color: root.transparentPage ? "transparent" : theme.surface }

    /// The app's Teams id: Teams' own app header (entity-header) then,
    /// with the app's tile from its definition and its "…" menu.
    property string appId: ""
    // The tile and name from the app's definition (kept once read: other
    // About dialogs share the backend's slot).
    property string tileUrl: ""
    /// Teams' "Present now" in a personal app's header
    /// (personal_app_header_present_button_title; ECS
    /// enablePersonalAppsSimplifiedHeaderPresentButton, on): share the app
    /// in the call, or start a meeting and share it.
    property bool presentNow: personalApp && appId.length > 0
    signal presentRequested()
    Connections {
        target: backend
        enabled: root.appId.length > 0 && root.tileUrl.length === 0
        function onAppAboutJsonChanged() {
            const r = backend.appAboutJson ? JSON.parse(backend.appAboutJson) : null
            if (r && r.app === root.appId && r.about && r.about.icon) root.tileUrl = r.about.icon
        }
    }
    onAppIdChanged: if (appId.length > 0) backend.appAboutLoad(appId)
    function moreMenuForTest() { teamsMore.openMenu() }
    /// Test hook: the page's visibility and size as Chromium sees them.
    function stateForTest(cb) { web.runJavaScript("JSON.stringify({v: document.visibilityState, w: innerWidth, h: innerHeight, f: !!document.querySelector('iframe')})", r => cb(String(r))) }
    /// Make the page draw a new frame. The view's last picture goes black
    /// when the call window's video tiles go away (seen with the Avatars
    /// panel when the last other person left: the page itself was still
    /// visible and drawn, and its next frame showed again).
    function refreshFrame() { web.runJavaScript("document.body.style.opacity = '0.999'; setTimeout(() => document.body.style.opacity = '', 200)") }
    /// Reload the page (Teams' Reload tab): a hosted app is framed again.
    function reload() { markMedia(); if (root.teamsHost) root.startHost(); else whenMediaReady(() => web.reload()) }
    // The app's Media permission is on: its pages may ask for a camera
    // (src/media_gate.js refuses video requests otherwise, before Chromium
    // opens any camera device). This view's own script opens the gate in its
    // frames, with a key the page never sees (no global the page could set
    // itself). Read again whenever the page loads anew, so a permission
    // turned on in App permissions holds from the next load. The script
    // runs in every frame of the view and opens the gate only in those on
    // the app's own pages (its valid domains; Q25), so the app's definition
    // is read before the view's page loads (whenMediaReady).
    function markMedia() {
        for (const old of web.userScripts.find("ost-media-app")) web.userScripts.remove(old)
        if (!root.appId || !backend.appPermission(root.appId, "media")) return
        const media = WebEngine.script()
        media.name = "ost-media-app"
        media.sourceCode = backend.mediaAllowScript(root.appId)
        media.injectionPoint = WebEngineScript.DocumentCreation
        media.worldId = WebEngineScript.MainWorld
        media.runsOnSubFrames = true
        web.userScripts.insert(media)
    }
    /// Run `load` once the view's media script can name the app's pages:
    /// at once, or when the app's definition has been read (or failed).
    property var mediaWaiting: null
    function whenMediaReady(load) {
        if (root.appId && backend.appPermission(root.appId, "media") && !backend.appFactsReady(root.appId)) {
            root.mediaWaiting = load
            return
        }
        root.mediaWaiting = null
        markMedia()
        load()
    }
    Connections {
        target: backend
        enabled: root.mediaWaiting !== null
        function onAppFactsVersionChanged() { if (root.mediaWaiting) root.whenMediaReady(root.mediaWaiting) }
    }

    // ---- Teams' app host (TeamsJS), docs/spec/app-host.md --------------
    // Teams frames an embedded app's page in its own page and answers its
    // TeamsJS calls (initialize, getContext, nestedAppAuth…) by
    // postMessage, from Teams' origin. With teamsHost OST does the same: it
    // loads a host page with Teams' origin (https://teams.cloud.microsoft),
    // frames `home` in it as Teams' hwc-iframe, and answers from a script
    // in an isolated world (app_host.js), which calls OST through this
    // web channel for tokens and for saving the tab.
    /// Host `home` as a TeamsJS app.
    property bool teamsHost: false
    /// The tab's (or dialog's) part of the app's context: entityId,
    /// subEntityId…; OST adds the user's, the channel's and the team's.
    property var hostContext: ({})
    /// A tab's current settings, for its Settings page's settings.getSettings
    /// (Teams answers with the tab's entityId, contentUrl, websiteUrl and
    /// name).
    property var hostTabSettings: null
    /// TeamsJS frameContext: content (a tab), settings (its configuration
    /// page), remove, task (a dialog), sidePanel, meetingStage.
    property string frameContext: "content"
    /// Whether frames nested in the app may use NAA (Teams' runtime
    /// isDeeplyNestedAuthSupported: on for Notes and Storyline, off for
    /// meeting Q&A and Whiteboard). Off unless the app's context says it
    /// is on Teams' allow list, so a failed context call leaves it off.
    property bool deepNaa: false
    /// Where the tab lives: its channel (or chat) thread, its team's thread
    /// and its id (the app saving its settings rewrites it there).
    property string hostThread: ""
    property string hostTeamThread: ""
    property string hostTabId: ""
    /// What the hosted app did (TeamsJS initialize, appLoaded, success,
    /// failure, settings, validity, openLink…), as (name, JSON).
    signal hostEvent(string name, string json)
    readonly property string hostId: "h" + Math.floor(Math.random() * 1e9).toString(36) + Date.now().toString(36)
    /// The app's session (getContext's appSessionId, the frame's
    /// data-sessionid): new for each host unless given (Teams' Workflows
    /// dialog uses the channel's id).
    property string hostSessionId: ""
    readonly property string appSessionId: hostSessionId || newGuid()
    /// A meeting chat's Whiteboard: {organizer, title, params}. Teams opens
    /// the meeting's own board (its fluidboard address, with Teams'
    /// parameters) and keeps the board Whiteboard reports.
    property var meetingBoard: null
    /// A video app (Avatars): its frames' socket and origin (app_host.js).
    property var videoApp: null
    /// Excel Live: the context Teams answers getExtensibleAppContext with.
    property string extensibleAppContext: ""
    /// The device store's cart (TeamsJS marketplace, for the checkout
    /// app), or null.
    property var marketplaceCart: null
    /// A script for the app's own frames (in their world, from the start).
    property string frameScript: ""
    /// Ask the hosted configuration page to save (Teams' Save).
    function requestSave() { hostBridge.saveRequested() }
    /// Answer a dialog this app opened (tasks.startTask): `error` (null, or
    /// Teams' "User cancelled/closed the task module.") and its result.
    function finishTask(callId, error, result) { hostBridge.taskFinished(callId, JSON.stringify({ error: error, result: result })) }
    /// Post Teams' event `func` with `args` to the app's frame.
    function sendFrameMessage(func, args) { hostBridge.frameMessage(func, JSON.stringify(args || [])) }
    // The dialog this app has open (tasks.startTask), if any.
    property var openTask: null
    Connections {
        target: root
        function onHostEvent(name, json) { root.taskEvent(name, json); root.cacheEvent(name, json) }
    }
    // ---- Teams' app caching (docs/spec/app-host.md "App caching") -----
    // A hidden app's page is kept only when the app opted in (its page
    // registered TeamsJS load and beforeUnload handlers) and answers
    // beforeUnload with readyToUnload in time; any other is unloaded and
    // starts afresh when shown again, as in Teams desktop.
    /// Whether the app's page opted in to caching.
    property bool hostCacheable: false
    /// "" while shown, "suspending" (asked to unload), "cached" (kept).
    property string hostCacheState: ""
    /// Teams' caching limits (api::app_caching::Limits), or null for its
    /// defaults.
    property var cachingLimits: null
    /// The page can't be kept (it didn't opt in, didn't answer in time or
    /// called too often while hidden): its holder unloads it.
    signal cacheDropped(string reason)
    /// The page answered readyToUnload and is kept hidden.
    signal cacheKept()
    /// Ask the hidden app's page to unload into the cache (Teams'
    /// beforeUnload); cacheKept or cacheDropped follows.
    function suspendHost() {
        if (!root.teamsHost || root.hostCacheState !== "") return
        if (!root.hostCacheable) { root.cacheDropped("AppDidNotRegisterForCaching"); return }
        root.hostCacheState = "suspending"
        unloadTimer.interval = root.cachingLimits && root.cachingLimits.unloadTimeoutMs >= 0 ? root.cachingLimits.unloadTimeoutMs : 15000
        unloadTimer.restart()
        const l = root.cachingLimits
        hostBridge.suspendRequested(l ? JSON.stringify({ allowed: l.allowedWhenCached, requests: l.requests, violations: l.violations,
                                                         windowMs: l.requestWindowMs, auditMs: l.auditMs }) : "")
    }
    /// The kept page is shown again (Teams' load with its entity and address).
    function resumeHost() {
        unloadTimer.stop()
        if (root.hostCacheState === "") return
        root.hostCacheState = ""
        hostBridge.resumeRequested()
    }
    Timer {
        id: unloadTimer
        onTriggered: if (root.hostCacheState === "suspending") { root.hostCacheState = ""; root.cacheDropped("UnloadTimeout") }
    }
    function cacheEvent(name, json) {
        if (name === "initialize") root.hostCacheable = false
        else if (name === "caching") { const c = JSON.parse(json); root.hostCacheable = !!(c.load && c.beforeUnload) }
        else if (name === "cached" && root.hostCacheState === "suspending") { unloadTimer.stop(); root.hostCacheState = "cached"; root.cacheKept() }
        else if (name === "notCacheable" || name === "cacheEvict") { unloadTimer.stop(); root.hostCacheState = ""; root.cacheDropped(name === "cacheEvict" ? "RequestsWhenCached" : "AppDidNotRegisterForCaching") }
    }
    function taskEvent(name, json) {
        if (name === "startTask") {
            const r = JSON.parse(json)
            const info = r.taskInfo || {}
            // A page (dialog.url); adaptive-card dialogs aren't drawn.
            if (!info.url || String(info.url).indexOf("https://") !== 0) { root.finishTask(r.callId, "User cancelled/closed the task module.", null); return }
            // (Made at run time: the dialog hosts a WebApp itself.)
            const c = Qt.createComponent("TaskModuleDialog.qml")
            if (c.status !== Component.Ready) { console.warn("APPHOST dialog", c.errorString()); root.finishTask(r.callId, "User cancelled/closed the task module.", null); return }
            const d = c.createObject(root, { opener: root, callId: r.callId, taskInfo: info, appId: root.appId, appName: root.appName, appIcon: root.tileUrl,
                                             hostThread: root.hostThread, hostTeamThread: root.hostTeamThread })
            d.finished.connect((callId, error, result) => { root.finishTask(callId, error, result); if (root.openTask === d) root.openTask = null; Qt.callLater(() => d.destroy()) })
            d.messageForParent.connect(m => root.sendFrameMessage("messageForParent", [m]))
            root.openTask = d
            d.open()
        } else if (name === "messageForChild" && root.openTask) {
            root.openTask.sendToPage(JSON.parse(json).message)
        }
    }
    property var hostEvents: []
    /// TeamsJS's theme names.
    readonly property string hostTheme: theme.highContrast ? "contrast" : theme.dark ? "dark" : "default"
    property bool hostLoading: false
    property string channelJs: ""
    function newGuid() {
        return "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, c => {
            const r = Math.random() * 16 | 0
            return (c === "x" ? r : (r & 3 | 8)).toString(16)
        })
    }
    // The address the frame loads: `home`, or the meeting's board.
    property string hostUrl: ""
    /// A hosted app's address as stored, placeholders kept (a `url`
    /// property can't hold `https://{teamSiteDomain}{teamSitePath}/…`,
    /// Lists' address); else `home`.
    property string homeTemplate: ""
    readonly property string hostAddress: homeTemplate || home.toString()
    function startHost() {
        markMedia()
        // A personal app: its personal tab from the app's definition first.
        if (root.personalApp && !root.personalTab) {
            backend.appHostRequest(root.appId, "", "", "", "personalTab", root.hostId + ":tab", JSON.stringify({ entity: root.personalEntity }))
            return
        }
        const address = root.personalTab && !root.homeTemplate ? root.personalTab.content_url : root.hostAddress
        if (!address) return
        root.hostUrl = address
        if (root.meetingBoard)
            backend.appHostRequest(root.appId, root.hostThread, root.hostTeamThread, root.hostTabId, "board", root.hostId + ":board",
                                   JSON.stringify({ organizer: root.meetingBoard.organizer || "", title: root.meetingBoard.title || "", message: root.meetingBoard.message || "" }))
        else
            backend.appHostRequest(root.appId, root.hostThread, root.hostTeamThread, root.hostTabId, "context", root.hostId + ":ctx", JSON.stringify({ mySite: root.ssr }))
    }
    /// Valid domains the launch itself names (Teams passes `validDomains`
    /// and `isMicrosoftOwned` with a task module it launches, as for the
    /// workflow suggestion's Workflows dialog): its NAA broker trusts them.
    property var launchDomains: []
    property bool launchMicrosoftOwned: false
    /// The first address must be on the app's valid domains, as Teams
    /// frames an app's address only then: a tab's address (it may come from
    /// outside the app, e.g. a tab made with Graph) and a stage view's.
    property bool validFirst: false
    function loadHostPage(ctx) {
        // A personal app's context: its tab's entity, full screen or not;
        // the server-rendering host feature for Copilot (measured).
        const personal = root.personalTab ? { entityId: root.personalTab.entity_id, subEntityId: root.personalSubEntity, isFullScreen: root.personalFullScreen } : {}
        const c = Object.assign({}, ctx, personal, root.hostContext, {
            appSessionId: root.appSessionId, appLaunchId: newGuid(), theme: hostBridge.theme,
            appId: root.appId, hostClientType: root.hostClientType })
        if (root.ssr) c.hostFeatures = Object.assign({}, c.hostFeatures || {}, { serverSideRendering: true })
        // An Office file's page: Teams names who opened it (measured
        // `source=TEAMS-WEB.teamsSdk_<app>_ns.rwc.content` on the web; Teams
        // desktop's platform is TEAMS-ELECTRON) and the app session.
        let url = root.hostUrl || root.hostAddress
        if (root.officeSource && url.indexOf("source=") < 0)
            url += (url.indexOf("?") < 0 ? "?" : "&") + "source=" + encodeURIComponent("TEAMS-ELECTRON." + root.officeSource + ".content") + "&appSessionId=" + c.appSessionId
        hostBridge.config = JSON.stringify({ hostId: root.hostId, url: url, appId: root.appId, title: root.appName,
                                             frameContext: root.frameContext, hostClientType: root.hostClientType, deepNaa: root.deepNaa, context: c,
                                             ssr: root.ssr, allow: root.frameAllow, supports: root.runtimeSupports, shortcuts: root.hostShortcuts,
                                             meetingBoard: root.meetingBoard ? { organizer: root.meetingBoard.organizer || "", message: root.meetingBoard.message || "" } : null,
                                             video: root.videoApp, extensibleAppContext: root.extensibleAppContext, cart: root.marketplaceCart, tabSettings: root.hostTabSettings,
                                             launchDomains: root.launchDomains, launchMicrosoftOwned: root.launchMicrosoftOwned,
                                             validFirst: root.validFirst })
        root.hostLoading = true
        // (A new page: it opts in to caching afresh.)
        root.hostCacheable = false; root.hostCacheState = ""; unloadTimer.stop()
        whenMediaReady(() => web.loadHtml(backend.appHostPage(root.appName), "https://teams.cloud.microsoft/"))
    }
    /// The TeamsJS context the frame was given (its keys and the values
    /// that name no one), for comparing with Teams'.
    function contextForTest() {
        let c = {}
        try { c = JSON.parse(hostBridge.config || "{}").context || {} } catch (e) { c = {} }
        const out = {}
        for (const k in c) out[k] = ["userObjectId", "loginHint", "userPrincipalName", "upn", "tid", "subEntityId"].indexOf(k) >= 0 ? "<" + k + ">" : c[k]
        return out
    }
    function hostStateForTest() {
        // The frame's address without its values (they may hold links).
        const full = root.hostUrl || root.hostAddress
        const q = full.indexOf("?")
        const u = { frame: q < 0 ? full : full.slice(0, q), params: q < 0 ? [] : full.slice(q + 1).split("&").map(p => p.split("=")[0]) }
        return JSON.stringify({ events: root.hostEvents, url: web.url.toString(), frame: u.frame || "", params: u.params || [] })
    }
    /// Point the hosted frame at another entity and address, as Teams
    /// moves its cached frame (beforeUnload, then load).
    function relaunchHost(entityId, template) { hostBridge.relaunchRequested(entityId, template) }
    QtObject {
        id: hostBridge
        WebChannel.id: "ost"
        property string config: ""
        readonly property string theme: root.hostTheme
        signal reply(string id, string json)
        signal relaunchRequested(string entityId, string template)
        signal saveRequested()
        signal taskFinished(string callId, string json)
        signal frameMessage(string func, string json)
        signal suspendRequested(string json)
        signal resumeRequested()
        function request(kind, id, json) {
            if (id.indexOf(root.hostId + ":") !== 0) return
            backend.appHostRequest(root.appId, root.hostThread, root.hostTeamThread, root.hostTabId, kind, id, json)
        }
        function event(name, json) {
            // A frame's print (window.print in it or in a child frame, as
            // Outlook's print dialog prints its PrintableIframe): printed here.
            if (name === "printHtml") { root.printHtml(json); return }
            root.hostEvents = root.hostEvents.concat([name])
            console.info("APPHOST " + root.appName + " " + name)
            root.hostEvent(name, json)
        }
        function log(text) { console.info("APPHOST " + root.appName + " " + text) }
    }
    WebChannel { id: hostChannel; registeredObjects: [hostBridge] }
    Connections {
        target: backend
        enabled: root.teamsHost
        function onAppHostReply(id, json) {
            if (id === root.hostId + ":tab") {
                let r = {}
                try { r = JSON.parse(json) } catch (e) {}
                if (!r.tab) {
                    console.warn("APPHOST " + root.appName + " personal tab: " + (r.error || "none"))
                    root.hostEvents = root.hostEvents.concat(["failure"])
                    return
                }
                // (The address without its values: placeholders only.)
                console.info("APPHOST " + root.appName + " personal tab " + r.tab.entity_id + " " + String(r.tab.content_url).split("?")[0] + (r.fullScreen ? " full screen" : ""))
                root.personalFullScreen = !!r.fullScreen
                root.personalTab = r.tab
                root.startHost()
            } else if (id === root.hostId + ":ctx") {
                let ctx = {}
                let blocked = false
                try {
                    const r = JSON.parse(json)
                    ctx = r.context || {}
                    // Teams' allow list for deeply nested NAA, when known.
                    if (typeof r.deepNaa === "boolean") root.deepNaa = r.deepNaa
                    // An app the organization's policy blocks: its page
                    // isn't loaded at all.
                    blocked = r.blocked === true
                } catch (e) {}
                if (blocked) {
                    console.warn("APPHOST " + root.appName + " blocked by your organization")
                    root.hostEvents = root.hostEvents.concat(["failure"])
                    return
                }
                root.loadHostPage(ctx)
            } else if (id === root.hostId + ":board") {
                // The meeting's board, with Teams' parameters (else the
                // address OST was given, where Whiteboard makes one).
                let r = {}
                try { r = JSON.parse(json) } catch (e) {}
                if (r.url) root.hostUrl = backend.meetingBoardFrameUrl(r.url, JSON.stringify(root.meetingBoard.params || {}))
                console.info("APPHOST " + root.appName + " board " + (r.url ? "meeting's" : "none: " + (r.error || "")))
                backend.appHostRequest(root.appId, root.hostThread, root.hostTeamThread, root.hostTabId, "context", root.hostId + ":ctx", "{}")
            } else if (id.indexOf(root.hostId + ":") === 0) hostBridge.reply(id, json)
        }
    }

    Rectangle {
        id: header
        visible: root.headerShown
        width: parent.width
        height: !root.headerShown ? 0 : root.appId.length > 0 ? 61 : 52
        color: theme.surface
        // OST's header for apps it hosts without a Teams id.
        Row {
            visible: root.appId.length === 0
            x: 20; anchors.verticalCenter: parent.verticalCenter; spacing: 10
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: root.appIcon || "apps"; size: 22; color: root.appColor }
            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: root.appName; font.family: theme.font; font.pixelSize: 18; font.weight: Font.Bold; color: theme.text }
        }
        Row {
            visible: root.appId.length === 0
            anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
            spacing: 4
            HeaderButton { icon: "arrow-clockwise-20"; label: qsTr("Reload"); onClicked: web.reload() }
            HeaderButton { icon: "open-20"; label: qsTr("Open in browser"); onClicked: backend.openExternal(String(web.url)) }
        }
        // Teams' app header (entity-header, measured on winpc for Help,
        // 2026-11-09): 61 tall with a 0.67 #E0E0E0 line; the app's tile
        // (32, round, on #FAFAFA) 20 in and 14.17 down; its name (18/25.71
        // bold) at 72; "More <app> actions" (32 x 31.33, 7 from the right,
        // 14.5 down): Reload app (About and Share app: TASK-0072).
        Item {
            visible: root.appId.length > 0
            anchors.fill: parent
            Rectangle {
                x: 20; y: 14.17; width: 32; height: 32; radius: 16
                color: theme.pick("#FAFAFA", "#1F1F1F", "#000000")
                // The tile, clipped round as Teams' image is; painted at twice
                // the size so it stays sharp on scaled screens.
                Canvas {
                    id: tile
                    width: 64; height: 64; scale: 0.5
                    anchors.centerIn: parent
                    // (Through the engine's checked fetch, as an app icon
                    // Image is: TASK-0583.)
                    readonly property string src: { backend.emoticonsVersion; return backend.appPicture(root.tileUrl || "") }
                    onSrcChanged: if (src) loadImage(src)
                    onImageLoaded: requestPaint()
                    onPaint: {
                        const c = getContext("2d")
                        c.reset()
                        if (!src || !isImageLoaded(src)) return
                        c.beginPath(); c.arc(32, 32, 32, 0, 2 * Math.PI); c.clip()
                        c.drawImage(src, 0, 0, 64, 64)
                    }
                }
                Accessible.role: Accessible.Graphic
                Accessible.name: root.appName
            }
            Text {
                x: 72; y: 17.31; height: 25.71
                verticalAlignment: Text.AlignVCenter
                textFormat: Text.PlainText
                text: root.appName
                font.family: theme.font; font.pixelSize: 18; font.weight: Font.Bold
                color: theme.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            // Present now (measured on Teams desktop, the Avatars app,
            // 2026-11-17): 116.4 x 32 against the menu (its left corners
            // rounded 4), the share glyph (20) 6 in and "Present now"
            // (14/600 #424242) at 32.
            Rectangle {
                id: presentButton
                visible: root.presentNow
                anchors.right: teamsMore.left; y: 14.2
                width: 116.4; height: 32
                topLeftRadius: 4; bottomLeftRadius: 4
                color: presentHover.hovered ? theme.menuHover : "transparent"
                FluentIcon { x: 6; anchors.verticalCenter: parent.verticalCenter; name: "share-screen-start-20"; size: 20; color: theme.onFill(presentButton, presentHover.hovered ? theme.brand : theme.textStrong) }
                Text {
                    x: 32; anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Present now")
                    font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold
                    color: theme.onFill(presentButton, presentHover.hovered ? theme.brand : theme.textStrong)
                }
                HoverHandler { id: presentHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.presentRequested() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Present now")
            }
            Rectangle {
                id: teamsMore
                anchors.right: parent.right; anchors.rightMargin: 7; y: 14.5
                width: 32; height: 31.33; radius: 4
                color: tmHover.hovered || appMenu.opened ? theme.menuHover : "transparent"
                // Under the button, its right edge on the button's (Teams'
                // placement), bound to the menu's width: the menu measures
                // its rows again as it opens (MenuPopup), and a width that
                // grew then left it hanging past the window's right edge.
                function openMenu() {
                    appMenu.x = Qt.binding(() => teamsMore.width - appMenu.width)
                    appMenu.y = teamsMore.height + 0.17
                    appMenu.open()
                }
                FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20
                             color: theme.onFill(teamsMore, appMenu.opened ? theme.brand : theme.textStrong) }
                HoverHandler { id: tmHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: teamsMore.openMenu() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("More %1 actions").arg(root.appName)
                // Teams' order: Reload app, a divider, About, Share app.
                MenuPopup {
                    id: appMenu
                    // Never past the window's edges, however small it is.
                    margins: 4
                    items: [{ label: qsTr("Reload app"), icon: "arrow-clockwise-20" }, { separator: true },
                            { label: qsTr("About"), icon: "info-20" }, { label: qsTr("Share app"), icon: "share-20" }]
                    onPicked: i => {
                        if (i === 0) root.reload()
                        else if (i === 2) aboutDialog.show(root.appId)
                        else if (i === 3) shareForm.start(root.appId)
                    }
                }
            }
        }
        Rectangle {
            anchors.bottom: parent.bottom; width: parent.width
            height: root.appId.length > 0 ? 0.67 : 1
            color: root.appId.length > 0 ? theme.pick("#E0E0E0", "#3D3D3D", "#000000") : theme.dividerSoft
        }
    }

    property bool ready: false
    // Page tabs: hide the Loop app's frame (its top bar, side panel, help
    // button and first-run tour) on Loop's own pages only, so the page
    // shows as Teams draws it.
    readonly property string pageOnlyScript: "if (location.hostname === 'loop.cloud.microsoft') {"
        + " const s = document.createElement('style');"
        + " s.textContent = 'header:not(main header), aside, [role=\"banner\"], [role=\"complementary\"], button[aria-label=\"Help\"],"
        + " [role=\"dialog\"][aria-label=\"Loop Introductory Tour\"] { display: none !important }"
        // The page's own toolbar stays laid out but unseen (a strip at
        // the top right), so its panels (sharing) still have an anchor.
        + " main header { position: absolute !important; top: 0 !important; right: 0 !important; height: 1px !important;"
        + " overflow: hidden !important; opacity: 0 !important; pointer-events: none !important }"
        // The page fills the tab, edge to edge, as in Teams.
        + " main, [role=\"main\"] { position: fixed !important; inset: 0 !important; margin: 0 !important; width: auto !important;"
        + " max-width: none !important; height: auto !important; border-radius: 0 !important; box-shadow: none !important; border: 0 !important; z-index: 10 }';"
        + " document.documentElement.appendChild(s);"
        // Close the recent-pages panel and the first-run tour as a person
        // would (Loop keeps both closed afterwards), and hide Loop's
        // template gallery (Teams offers its insert row instead).
        + " const hideUp = (el, keep) => { let a = el; while (a.parentElement && !a.parentElement.contains(keep)) a = a.parentElement; a.style.display = 'none'; };"
        + " let n = 0; const t = setInterval(() => {"
        + "  document.querySelector('button[aria-label=\"Close sidebar\"][aria-expanded=\"true\"]')?.click();"
        + "  document.querySelector('[role=\"dialog\"] button[aria-label=\"Close Dialog\"]')?.click();"
        + "  const canvas = document.querySelector('[role=\"textbox\"][aria-label=\"Canvas\"]');"
        + "  if (canvas) for (const b of document.querySelectorAll('button')) {"
        + "   const label = b.textContent.trim();"
        + "   if (label === 'Template Gallery' || label.startsWith('Blank page')) hideUp(b, canvas); }"
        + "  if (++n > 40) clearInterval(t); }, 500); }"
    // Insert at the end of the page what Teams' row offers, through
    // Loop's own "/" commands, typed as real keys (Loop answers only
    // real typing). The "..." button just opens Loop's insert menu.
    function insertOnPage(command) {
        web.runJavaScript("(() => { const c = document.querySelector('[role=\"textbox\"][aria-label=\"Canvas\"]');"
            + " if (!c) return false; c.focus(); return true; })()", ok => {
                if (!ok) return
                web.forceActiveFocus()
                // To the end of the page, a new line, and Loop's insert menu.
                typer.typeText("\u0001\n/")
                insertTimer.command = command
                insertTimer.step = 0
                insertTimer.restart()
            })
    }
    KeyTyper { id: typer }
    function typeForTest(t) { typer.typeText(t) }
    Timer {
        id: insertTimer
        property string command
        property int step: 0
        interval: 600
        onTriggered: {
            if (!command) return
            if (step === 0) { typer.typeText(command); step = 1; restart() }
            else { typer.typeText("\n"); step = 0 }
        }
    }
    /// Where the page is shared (for Shared locations), e.g. "General · Team".
    property string location: ""
    /// Teams desktop prints an app's page with WebView2's print; OST prints
    /// it to a PDF in Downloads and offers to open it. `json`: {html, base}
    /// of the document a frame asked to print (app_host.js passes only the
    /// app's own pages' prints, a few seconds apart, with the sending
    /// page's origin as the base).
    function printHtml(json) {
        let d = {}
        try { d = JSON.parse(json) } catch (e) { return }
        if (!d.html || (printer && printer.pending)) return
        printerLoader.active = true
        console.info("APPHOST " + root.appName + " print " + d.html.length)
        // The document is a frame's snapshot: it prints without running
        // its scripts (javascriptEnabled false), under an https base only,
        // in a profile of its own that keeps nothing and holds no sign-in
        // (no site's cookies go with what it loads), and it can't go to
        // another page (printer's onNavigationRequested).
        const base = String(d.base || "")
        printer.useOwnProfile()
        printer.pending = true
        printer.expectLoad = true
        printWatchdog.restart()
        printer.loadHtml(d.html, /^https:\/\//.test(base) ? base : String(root.home))
    }
    signal pagePrinted(string filePath, bool success)
    function printed(filePath, success) {
        console.warn("WEBAPP printed", filePath, success)
        root.pagePrinted(filePath, success)
        // Offered, not opened: a page can't make OST open a file by itself.
        if (success && !root.printQuietly) printedBar.offer(filePath)
    }
    /// Tests: print without offering the PDF.
    property bool printQuietly: false
    // The printer's own profile: off the record (no storage name), so
    // nothing it loads carries the apps' sign-in or keeps anything. Made
    // at the view's first print only.
    Component { id: printProfileMaker; WebEngineProfilePrototype {} }
    // A print that never finished loading doesn't block the next ones.
    Timer { id: printWatchdog; interval: 60000; onTriggered: if (printer) { printer.pending = false; printer.expectLoad = false } }
    // The printing view, made at the first print (TASK-0484).
    readonly property var printer: printerLoader.item
    Loader {
        id: printerLoader
        active: false
        visible: false
        sourceComponent: Component {
            WebEngineView {
                id: printer
                property bool pending: false
                property var ownProfile: null
                function useOwnProfile() {
                    if (ownProfile) return
                    ownProfile = printProfileMaker.createObject(root)
                    profile = ownProfile.instance()
                }
                // The one load printHtml started may begin; nothing after it.
                property bool expectLoad: false
                visible: false
                settings.javascriptEnabled: false
                settings.javascriptCanOpenWindows: false
                settings.localContentCanAccessRemoteUrls: false
                settings.localContentCanAccessFileUrls: false
                width: 816; height: 1056
                onLoadingChanged: req => {
                    if (req.status === WebEngineView.LoadSucceededStatus || req.status === WebEngineView.LoadFailedStatus) expectLoad = false
                    if (pending && req.status === WebEngineView.LoadSucceededStatus) { pending = false; printToPdf(web.printTo()) }
                    else if (pending && req.status === WebEngineView.LoadFailedStatus) pending = false
                }
                // The snapshot itself only: no refresh to another page, no frames
                // loading other sites.
                onNavigationRequested: req => {
                    if (req.isMainFrame && expectLoad) { expectLoad = false; return }
                    if (!req.isMainFrame && /^about:(blank|srcdoc)$/.test(req.url.toString())) return
                    req.reject()
                }
                onNewWindowRequested: req => {}
                onPermissionRequested: p => p.deny()
                onPdfPrintingFinished: (filePath, success) => root.printed(filePath, success)
            }
        }
    }
    // "Saved to Downloads" with Open, after a print (the PDF is never
    // opened without a click).
    Rectangle {
        id: printedBar
        property string filePath: ""
        function offer(path) { filePath = path; visible = true; printedHide.restart() }
        visible: false
        z: 20
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 24 }
        width: Math.min(parent.width - 32, printedRow.implicitWidth + 32)
        height: 48; radius: 8
        color: theme.menu; border.color: theme.dividerSoft
        Timer { id: printedHide; interval: 15000; onTriggered: printedBar.visible = false }
        Row {
            id: printedRow
            anchors.centerIn: parent
            spacing: 12
            Text {
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, printedBar.parent.width - 240)
                elide: Text.ElideMiddle
                textFormat: Text.PlainText
                text: qsTr("Saved %1 to Downloads").arg(printedBar.filePath.replace(/^.*\//, ""))
                font.family: theme.font; font.pixelSize: theme.base; color: theme.text
            }
            HeaderButton { anchors.verticalCenter: parent.verticalCenter; icon: "open-20"; label: qsTr("Open")
                onClicked: { printedBar.visible = false; backend.openLocalPath(printedBar.filePath) } }
            HeaderButton { anchors.verticalCenter: parent.verticalCenter; icon: "dismiss-20"; label: qsTr("Dismiss")
                onClicked: printedBar.visible = false }
        }
    }
    function printedOfferForTest() { return printedBar.visible ? printedBar.filePath : "" }
    // Catches window.print in every frame and in the child frames they make
    // (a same-origin iframe they fill and print), and hands the document to
    // the host page, which passes it to OST (printHtml).
    // A frame's document, sent to the host page's print gate (app_host.js).
    readonly property string printSendSource: "doc => { try { window.top.postMessage({ ostPrint: '<!DOCTYPE html>' + doc.documentElement.outerHTML, base: doc.baseURI && doc.baseURI !== 'about:blank' ? doc.baseURI : location.href }, '*') } catch (e) {} }"
    readonly property string printHookScript: "(() => { if (window.__ostPrintHook) return; window.__ostPrintHook = true;"
        + " const send = " + printSendSource + ";"
        + " window.print = () => send(document);"
        + " const d = Object.getOwnPropertyDescriptor(HTMLIFrameElement.prototype, 'contentWindow');"
        + " if (d && d.get) Object.defineProperty(HTMLIFrameElement.prototype, 'contentWindow', { configurable: true, enumerable: d.enumerable, get() { const w = d.get.call(this);"
        + "  try { if (w && w.__ostPrint !== w.print) { w.__ostPrint = () => send(w.document); w.print = w.__ostPrint } } catch (e) {} return w } }); })()"
    Component.onCompleted: {
        web.profile = webAppsProfile.shared()
        if (root.teamsHost) {
            const hook = WebEngine.script()
            hook.name = "ost-print-hook"
            hook.sourceCode = root.printHookScript
            hook.injectionPoint = WebEngineScript.DocumentCreation
            hook.worldId = WebEngineScript.MainWorld
            hook.runsOnSubFrames = true
            web.userScripts.insert(hook)
        }
        markMedia()
        if (root.frameScript) {
            const script = WebEngine.script()
            script.name = "ost-app-frame"
            script.sourceCode = root.frameScript
            script.injectionPoint = WebEngineScript.DocumentCreation
            script.worldId = WebEngineScript.MainWorld
            script.runsOnSubFrames = true
            web.userScripts.insert(script)
        }
        if (root.teamsHost) {
            // Qt's web channel client, from Qt's own resources.
            const x = new XMLHttpRequest()
            x.onreadystatechange = () => {
                if (x.readyState !== XMLHttpRequest.DONE) return
                root.channelJs = x.responseText
                root.startHost()
            }
            x.open("GET", "qrc:///qtwebchannel/qwebchannel.js")
            x.send()
        } else whenMediaReady(() => web.url = root.home)
        ready = true
    }
    // Another page for the same view (a different channel's Page).
    onHomeChanged: if (ready) { if (root.teamsHost) { if (root.channelJs && !root.homeTemplate) root.startHost() } else whenMediaReady(() => web.url = root.home) }
    onHomeTemplateChanged: if (ready && root.teamsHost && root.channelJs) root.startHost()

    // A channel's Page, as Teams heads it: the Loop page's icon and name
    // (which opens it in Loop), then Shared locations, Copy component and
    // See who has access.
    Rectangle {
        id: pageHeader
        visible: root.pageOnly
        anchors { top: header.bottom; left: parent.left; right: parent.right }
        height: root.pageOnly ? 48 : 0; color: theme.surface
        Row {
            x: 20; anchors.verticalCenter: parent.verticalCenter; spacing: 8
            Image { anchors.verticalCenter: parent.verticalCenter; width: 20; height: 20; source: web.icon; sourceSize: Qt.size(40, 40) }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: web.title && web.title !== "Microsoft Loop" ? web.title.replace(/ - Loop$/, "") : root.appName
                font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: theme.text
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: backend.openExternal(String(root.home)) }
            }
        }
        Row {
            anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
            spacing: 4
            PageButton { icon: "apps"; tip: qsTr("Shared locations"); onClicked: locations.open() }
            PageButton { icon: "select-object-20"; tip: qsTr("Copy component"); onClicked: { copier.text = root.home; copier.selectAll(); copier.copy() } }
            PageButton { icon: "people-checkmark-20"; tip: qsTr("See who has access")
                onClicked: accessPop.openFor(this, root.home) }
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: theme.dividerSoft }
        TextEdit { id: copier; visible: false }
        LoopAccessPopover { id: accessPop }
        Popup {
            id: locations
            x: parent.width - width - 16; y: parent.height
            padding: 12
            background: Rectangle { radius: 8; color: theme.menu; border.color: theme.dividerSoft }
            contentItem: Column {
                spacing: 6
                Text { text: qsTr("Shared locations"); font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: theme.text }
                Text { textFormat: Text.PlainText; text: root.location; font.family: theme.font; font.pixelSize: theme.base; color: theme.textStrong }
            }
        }
    }
    // Teams' insert row at the foot of a Page.
    Row {
        visible: root.pageOnly && web.loadProgress === 100
        z: 2
        anchors { left: parent.left; leftMargin: 40; bottom: parent.bottom; bottomMargin: 24 }
        spacing: 12
        InsertButton { icon: "table-20"; label: qsTr("Table"); onClicked: root.insertOnPage("table") }
        InsertButton { icon: "text-bullets-20"; label: qsTr("Bulleted list"); onClicked: root.insertOnPage("bulleted list") }
        InsertButton { icon: "task-list-square-20"; label: qsTr("Checklist"); onClicked: root.insertOnPage("checklist") }
        InsertButton { icon: "checkmark-circle-20"; label: qsTr("Task list"); onClicked: root.insertOnPage("task list") }
        InsertButton { icon: "vote-20"; label: qsTr("Voting table"); onClicked: root.insertOnPage("voting table") }
        InsertButton { icon: "more-20"; label: ""; onClicked: root.insertOnPage("") }
    }
    // A page Teams won't frame (an address outside the app's valid
    // domains, TASK-0574): Teams' "There was a problem reaching this app"
    // with Retry (measured on testpc1 2026-12-07: the picture 245 x 202,
    // 29 px above the 32/40 px semibold title, Retry 96 x 32 56 px below).
    property bool addressRefused: false
    Connections {
        target: root
        function onHostEvent(name, json) { if (name === "failure") { try { root.addressRefused = JSON.parse(json).reason === "address" } catch (e) {} } }
    }
    Rectangle {
        id: refusedView
        visible: root.addressRefused
        z: 2
        anchors.fill: web
        color: theme.surface
        Column {
            anchors.centerIn: parent
            width: Math.min(parent.width - 32, 640)
            Image {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 245; height: 202; sourceSize: Qt.size(490, 404); fillMode: Image.PreserveAspectFit
                source: refusedView.visible ? "../assets/illustrations/app-unreachable.svg" : ""
            }
            Item { width: 1; height: 29 }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; textFormat: Text.PlainText
                text: qsTr("There was a problem reaching this app")
                lineHeight: 40; lineHeightMode: Text.FixedHeight
                font.family: theme.font; font.pixelSize: 32; font.weight: Font.DemiBold; color: theme.text
                Accessible.role: Accessible.Heading; Accessible.name: text
            }
            Item { width: 1; height: 56 }
            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 96; height: 32; radius: 4
                color: retryHover.hovered ? theme.hover : "transparent"
                Row {
                    anchors.centerIn: parent
                    spacing: 6
                    FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "arrow-clockwise-20"; size: 20; color: theme.text }
                    Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: qsTr("Retry"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.text }
                }
                HoverHandler { id: retryHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { root.addressRefused = false; root.reload() } }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Retry")
                Accessible.onPressAction: { root.addressRefused = false; root.reload() }
            }
        }
    }
    WebEngineView {
        id: web
        backgroundColor: root.transparentPage ? "transparent" : "white"
        anchors { top: pageHeader.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
        // The profile and first page are set once everything is complete:
        // the prototype's instance() isn't ready while bindings first run.
        settings.javascriptCanOpenWindows: true
        settings.localContentCanAccessRemoteUrls: false
        settings.localContentCanAccessFileUrls: false
        // A video app (the Avatars renderer) runs out of sight and never
        // gets a click: its Web Audio runs without one, as in Teams'
        // WebView2 (its Unity player's clock stops with a suspended
        // AudioContext).
        settings.playbackRequiresUserGesture: !root.videoApp
        // The host's channel lives in the isolated world its script runs
        // in; app frames never see it.
        webChannel: root.teamsHost ? hostChannel : null
        webChannelWorld: WebEngineScript.ApplicationWorld
        onLoadingChanged: req => {
            if (root.pageOnly && req.status === WebEngineView.LoadSucceededStatus) web.runJavaScript(root.pageOnlyScript)
            if (root.teamsHost && root.hostLoading && req.status === WebEngineView.LoadSucceededStatus) {
                root.hostLoading = false
                web.runJavaScript(root.channelJs + "\n" + backend.appHostScript(), WebEngineScript.ApplicationWorld)
            }
        }
        // https only (and the host page OST itself loads); frames inside a
        // hosted app may also be about:, blob: or data: documents. Like
        // Teams desktop (measured 2026-11-27, Teams 26304 on Windows 11: a
        // script or a clicked link took the app's frame to another site,
        // in the frame), the app's frame may go to another site; such a
        // page gets no TeamsJS answers, events or tokens (app_host.js).
        onNavigationRequested: req => {
            const u = req.url.toString()
            if (root.teamsHost && root.hostLoading && req.isMainFrame) return
            if (root.teamsHost && !req.isMainFrame && /^(about:|blob:|data:)/.test(u)) return
            if (u.indexOf("https://") !== 0 && u !== "about:blank") req.reject()
        }
        // Sign-in and other pop-ups get a window of their own.
        // A page's Print (window.print(), as Outlook's print dialog calls
        // it): the page as a PDF in Downloads, opened for printing.
        property string printPath: ""
        function printTo() {
            const dir = String(StandardPaths.writableLocation(StandardPaths.DownloadLocation)).replace(/^file:\/\//, "")
            printPath = dir + "/" + (root.appName || "Page").replace(/[^A-Za-z0-9 _-]/g, "") + " " + Qt.formatDateTime(new Date(), "yyyy-MM-dd hhmmss") + ".pdf"
            return printPath
        }
        // A print the page asks Chromium for itself (past OST's print hook:
        // document.execCommand("print"), a frame's own print) goes through
        // the same gate as the hook's (Q25, TASK-0572): in a hosted app the
        // frame sends its document to app_host.js, which prints only the
        // app's own pages (valid domains), a few seconds apart and up to a
        // size; the host page itself never prints. A plain page prints
        // itself, or a frame on its own origin, over https, a few seconds
        // apart.
        property real lastPrint: -1e15
        function printAllowed(frame) {
            const origin = u => { const m = /^https:\/\/[^/?#]+/i.exec(String(u)); return m ? m[0].toLowerCase() : "" }
            const page = origin(web.url)
            if (!page || (frame && origin(frame.url) !== page)) return false
            const t = Date.now()
            if (t - lastPrint < 3000) return false
            lastPrint = t
            return true
        }
        onPrintRequested: {
            if (!root.teamsHost && printAllowed(null)) printToPdf(printTo())
            else console.info("WEBAPP print refused", root.appName)
        }
        onPrintRequestedByFrame: frame => {
            if (root.teamsHost && !frame.isMainFrame) frame.runJavaScript("(" + root.printSendSource + ")(document)", WebEngineScript.ApplicationWorld)
            else if (!root.teamsHost && printAllowed(frame)) frame.printToPdf(printTo())
            else console.info("WEBAPP print refused", root.appName)
        }
        onPdfPrintingFinished: (filePath, success) => root.printed(filePath, success)
        onNewWindowRequested: req => {
            const w = popup.createObject(null, {})
            req.openIn(w.view)
        }
        // Camera, microphone, location, notifications: as the app's App
        // permissions allow (Teams' device permissions, kept on this
        // device), and only for the app's own pages (its valid domains);
        // anything else, a page from another site, or an app OST doesn't
        // know, refused.
        onPermissionRequested: p => root.decidePermission(p)
    }
    property var pendingPermissions: []
    function decidePermission(p) {
        const kind = ({ [WebEnginePermission.PermissionType.MediaAudioCapture]: "media",
                        [WebEnginePermission.PermissionType.MediaVideoCapture]: "media",
                        [WebEnginePermission.PermissionType.MediaAudioVideoCapture]: "media",
                        [WebEnginePermission.PermissionType.Geolocation]: "geolocation",
                        [WebEnginePermission.PermissionType.Notifications]: "notifications" })[p.permissionType] || ""
        const verdict = root.appId && kind ? backend.appPermissionFor(root.appId, kind, p.origin.toString()) : "deny"
        console.info("WEBAPP permission", root.appName, kind || p.permissionType, p.origin.toString(), verdict)
        if (verdict === "grant") p.grant()
        else if (verdict === "pending") root.pendingPermissions = root.pendingPermissions.concat([p])
        else p.deny()
    }
    Connections {
        target: backend
        enabled: root.pendingPermissions.length > 0
        function onAppFactsVersionChanged() {
            const list = root.pendingPermissions
            root.pendingPermissions = []
            for (const p of list) root.decidePermission(p)
        }
    }

    Component {
        id: popup
        Window {
            id: pw
            readonly property alias view: pv
            width: 520; height: 680
            visible: true
            title: pv.title || root.appName
            color: theme.surface
            WebEngineView {
                id: pv
                anchors.fill: parent
                profile: web.profile
                onNavigationRequested: req => {
                    if (req.url.toString().indexOf("https://") !== 0 && req.url.toString() !== "about:blank") req.reject()
                }
                onWindowCloseRequested: pw.destroy()
                onPermissionRequested: p => p.deny()
            }
            onClosing: destroy()
        }
    }

    component PageButton: Rectangle {
        id: pb
        property string icon
        property string tip
        signal clicked()
        width: 32; height: 32; radius: theme.radius
        color: pbh.hovered ? theme.rowHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: pb.icon; size: 20; color: theme.onFill(pb, theme.textStrong) }
        HoverHandler { id: pbh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: pb.clicked() }
        ToolTip.visible: pbh.hovered; ToolTip.text: tip; ToolTip.delay: 500
        Accessible.role: Accessible.Button
        Accessible.name: tip
    }
    component InsertButton: Rectangle {
        id: ib
        property string icon
        property string label
        signal clicked()
        width: ibRow.implicitWidth + 32; height: 40; radius: 6
        color: ibh.hovered ? theme.rowHover : theme.surface; border.color: theme.stroke
        Row { id: ibRow; anchors.centerIn: parent; spacing: 8
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: ib.icon; size: 20; color: theme.onFill(ib, theme.textStrong) }
            Text { visible: !!ib.label; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: ib.label; font.family: theme.font; font.pixelSize: theme.base + 1; color: theme.onFill(ib, theme.text) }
        }
        HoverHandler { id: ibh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: ib.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: label || qsTr("More")
    }
    component HeaderButton: Rectangle {
        id: hb
        property string icon
        property string label
        signal clicked()
        width: hbRow.implicitWidth + 16; height: 32; radius: theme.radius
        color: hbh.hovered ? theme.rowHover : "transparent"
        Row { id: hbRow; anchors.centerIn: parent; spacing: 6
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: hb.icon; size: 18; color: theme.onFill(hb, theme.textStrong) }
            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: hb.label; font.family: theme.font; font.pixelSize: theme.base; color: theme.onFill(hb, theme.text) }
        }
        HoverHandler { id: hbh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: hb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: label
    }
    // The app header's About and Share app (in this app's window, as Teams).
    AppDetailsDialog { id: aboutDialog; onShareApp: id => shareForm.start(id) }
    ShareForm { id: shareForm }
    function aboutForTest() { return aboutDialog }
    function shareFormForTest() { return shareForm }
}
