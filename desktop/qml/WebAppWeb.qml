// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtCore
import QtQuick.Window
import QtWebEngine

// A web app's page view (WebApp.qml loads it by its address as the app is
// made, so Qt WebEngine is loaded only once a web page is first shown;
// TASK-0492).
WebEngineView {
    id: web
    /// The app (WebApp.qml), OST's shared web profile (Main's
    /// webAppsProfile), the app host backend and the app's web channel.
    required property var app
    required property var webProfile
    required property var appHost
    required property var hostChannel
    // The page's user scripts (Qt WebEngine doesn't describe their
    // collection's type to qmllint).
    // qmllint disable unresolved-type
    readonly property var scripts: web.userScripts
    // qmllint enable unresolved-type
    Component.onCompleted: web.profile = web.webProfile.shared()
    /// A script in every document and frame (WebEngineScript's
    /// DocumentCreation, the main world), by name.
    function addScript(name, source) {
        const script = WebEngine.script()
        script.name = name
        script.sourceCode = source
        script.injectionPoint = WebEngineScript.DocumentCreation
        script.worldId = WebEngineScript.MainWorld
        script.runsOnSubFrames = true
        scripts.insert(script)
    }
    /// The app's media gate key script (WebApp.markMedia), or none.
    function setMediaScript(source) {
        for (const old of scripts.find("ost-media-app")) scripts.remove(old)
        if (source) addScript("ost-media-app", source)
    }
    /// What a permission request asks for, as App permissions name it ("" for
    /// anything else).
    function permissionKind(p) {
        return ({ [WebEnginePermission.PermissionType.MediaAudioCapture]: "media",
                  [WebEnginePermission.PermissionType.MediaVideoCapture]: "media",
                  [WebEnginePermission.PermissionType.MediaAudioVideoCapture]: "media",
                  [WebEnginePermission.PermissionType.Geolocation]: "geolocation",
                  [WebEnginePermission.PermissionType.Notifications]: "notifications" })[p.permissionType] || ""
    }
    backgroundColor: web.app.transparentPage ? "transparent" : "white"
    // The profile and first page are set once everything is complete:
    // the prototype's instance() isn't ready while bindings first run.
    settings.javascriptCanOpenWindows: true
    settings.localContentCanAccessRemoteUrls: false
    settings.localContentCanAccessFileUrls: false
    // A video app (the Avatars renderer) runs out of sight and never
    // gets a click: its Web Audio runs without one, as in Teams'
    // WebView2 (its Unity player's clock stops with a suspended
    // AudioContext).
    settings.playbackRequiresUserGesture: !web.app.videoApp
    // The host's channel lives in the isolated world its script runs
    // in; app frames never see it.
    webChannel: web.app.teamsHost ? web.hostChannel : null
    webChannelWorld: WebEngineScript.ApplicationWorld
    onLoadingChanged: req => {
        if (web.app.pageOnly && req.status === WebEngineView.LoadSucceededStatus) web.runJavaScript(web.app.pageOnlyScript)
        if (web.app.teamsHost && web.app.hostLoading && req.status === WebEngineView.LoadSucceededStatus) {
            web.app.hostLoading = false
            web.runJavaScript(web.app.channelJs + "\n" + web.appHost.appHostScript(), WebEngineScript.ApplicationWorld)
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
        if (web.app.teamsHost && web.app.hostLoading && req.isMainFrame) return
        if (web.app.teamsHost && !req.isMainFrame && /^(about:|blob:|data:)/.test(u)) return
        if (u.indexOf("https://") !== 0 && u !== "about:blank") req.reject()
    }
    // Sign-in and other pop-ups get a window of their own.
    // A page's Print (window.print(), as Outlook's print dialog calls
    // it): the page as a PDF in Downloads, opened for printing.
    property string printPath: ""
    function printTo() {
        const dir = String(StandardPaths.writableLocation(StandardPaths.DownloadLocation)).replace(/^file:\/\//, "")
        printPath = dir + "/" + (web.app.appName || "Page").replace(/[^A-Za-z0-9 _-]/g, "") + " " + Qt.formatDateTime(new Date(), "yyyy-MM-dd hhmmss") + ".pdf"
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
        const origin = u => { var m = /^https:\/\/[^/?#]+/i.exec(String(u)); return m ? m[0].toLowerCase() : "" }
        const page = origin(web.url)
        if (!page || (frame && origin(frame.url) !== page)) return false
        const t = Date.now()
        if (t - lastPrint < 3000) return false
        lastPrint = t
        return true
    }
    onPrintRequested: {
        if (!web.app.teamsHost && printAllowed(null)) printToPdf(printTo())
        else console.info("WEBAPP print refused", web.app.appName)
    }
    onPrintRequestedByFrame: frame => {
        if (web.app.teamsHost && !frame.isMainFrame) frame.runJavaScript("(" + web.app.printSendSource + ")(document)", WebEngineScript.ApplicationWorld)
        else if (!web.app.teamsHost && printAllowed(frame)) frame.printToPdf(printTo())
        else console.info("WEBAPP print refused", web.app.appName)
    }
    onPdfPrintingFinished: (filePath, success) => web.app.printed(filePath, success)
    // Closing the page as a browser tab closes (WebApp.requestPageClose):
    // its beforeunload handlers run; a page that asks first (a form with
    // changes, after the user typed in it) reaches the holder's own
    // dialog, and a page that may close says so (window.close() too).
    function requestClose() { web.triggerWebAction(WebEngineView.RequestClose) }
    // Whether keys were pressed (or text put in) in any of the page's
    // documents since it loaded: a script in OST's own world of every
    // frame notes the browser's own key and input events (a page can't
    // make those, nor see or clear the note).
    function watchKeys() {
        const script = WebEngine.script()
        script.name = "ost-key-watch"
        script.sourceCode = "(() => { const note = e => { if (e.isTrusted) window.__ostKeyed = true }; "
            + "window.addEventListener('keydown', note, true); window.addEventListener('input', note, true) })()"
        script.injectionPoint = WebEngineScript.DocumentCreation
        script.worldId = WebEngineScript.ApplicationWorld
        script.runsOnSubFrames = true
        scripts.insert(script)
    }
    /// Calls back with whether any frame noted keys (once every frame has
    /// answered; a frame that never answers leaves it to the caller's own
    /// time limit).
    function typedIn(callback) {
        const frames = []
        const walk = f => { if (!f || !f.isValid) return; frames.push(f); for (var c of f.children) walk(c) }
        walk(web.mainFrame)
        let left = frames.length, typed = false
        if (!left) { callback(false); return }
        for (const f of frames)
            f.runJavaScript("!!window.__ostKeyed", WebEngineScript.ApplicationWorld, r => {
                typed = typed || r === true
                if (--left === 0) callback(typed)
            })
    }
    onWindowCloseRequested: web.app.pageCloseAllowed()
    onJavaScriptDialogRequested: req => {
        if (req.type !== JavaScriptDialogRequest.DialogTypeBeforeUnload || !web.app.asksBeforeClose) return
        req.accepted = true
        web.app.pageLeaveAsked(req)
    }
    onNewWindowRequested: req => {
        const w = popup.createObject(null, {})
        // (createObject gives a QObject; the pop-up window has its view.)
        // qmllint disable missing-property
        req.openIn(w.view)
        // qmllint enable missing-property
    }
    // Camera, microphone, location, notifications: as the app's App
    // permissions allow (Teams' device permissions, kept on this
    // device), and only for the app's own pages (its valid domains);
    // anything else, a page from another site, or an app OST doesn't
    // know, refused.
    onPermissionRequested: p => web.app.decidePermission(p)
Component {
    id: popup
    Window {
        id: pw
        readonly property alias view: pv
        width: 520; height: 680
        visible: true
        title: pv.title || web.app.appName
        color: web.app.surfaceColor
        WebEngineView {
            id: pv
            anchors.fill: parent
            profile: web.profile
            onNavigationRequested: req => {
                if (req.url.toString().indexOf("https://") !== 0 && req.url.toString() !== "about:blank") req.reject()
            }
            onWindowCloseRequested: pw.destroy()
            onPermissionRequested: p => p.deny()
            // (A passkey on Microsoft's sign-in in the popup: OST's dialog,
            // as in the page above; issue #402.)
            onWebAuthUxRequested: request => popupWebAuth.show(request)
            WebAuthDialog {
                id: popupWebAuth
                th: web.webProfile.theme
            }
        }
        onClosing: destroy()
    }
}
    // A passkey or security key asked for on Microsoft's sign-in in this
    // page (issue #402): OST's dialog, as on OST's own sign-in (Qt shows
    // none, so the page would wait with nothing on screen). Its Cancel
    // gives the page Microsoft's other ways to sign in.
    onWebAuthUxRequested: request => pageWebAuth.show(request)
    WebAuthDialog {
        id: pageWebAuth
        th: web.webProfile.theme
    }
}
