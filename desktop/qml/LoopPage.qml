// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtWebChannel
import com.ost.desktop

// A Loop page as Teams hosts it (docs/spec/loop-host.md): Loop's own page
// container (Microsoft's, from res.cdn.office.net) in a same-origin frame
// of a host page that has Teams' origin, loaded with Fluid's container
// loader and Teams' host services (loop_host.js, in the page's main world),
// its tokens Teams' own from OST's sign-in through a bridge in an isolated
// world (loop_bridge.js). Used by a chat's Notes, a channel's Pages and
// the call window's meeting notes.
Item {
    id: root
    /// The window's theme, typed: read it as root.th.<token> (TASK-0666).
    readonly property Theme th: theme
    /// "fluidThread" (a chat's Notes), "channelPages" (a channel's Page),
    /// "meetingNotes" (the call window's Notes), "calendarNotes" (a
    /// meeting's notes on its invitation's page), "compose" (a Loop
    /// component made in the compose box; `channel` is the conversation)
    /// or "message" (a Loop component in a message).
    property string kind: "fluidThread"
    /// The component's title as Loop reports it (Loop components).
    property string componentTitle: ""
    /// The component's app icon (its ComponentProperties.iconUrl, for a
    /// host header) and whether it is known yet: "pending", "known" (the
    /// address, or "" for none) or "failed".
    property string iconUrl: ""
    property string iconState: "pending"
    /// The page's link (its `nav` names the file); empty with `create`.
    property string componentUrl: ""
    /// Make a new page in `channel`'s folder (a channel's New page) and
    /// report its link (created).
    property bool create: false
    /// A new compose component made from a code block ({text, lang}: Make
    /// this collaborative).
    property var createCode: null
    property string channel: ""
    /// A meeting's notes made here are named after the meeting (`title`).
    property string title: ""
    /// "loading", "ready" (rendered) or "error".
    property string state_: "loading"
    property string error: ""
    readonly property string hostId: "loop" + Math.floor(Math.random() * 1e9).toString(36) + Date.now().toString(36)
    /// What the host did (framed, code, rendered, created, connected,
    /// closed, error…), for the harness.
    property var events: []
    signal created(string componentUrl)
    /// The component's title as Teams reads it when it is sent
    /// (requestTitle; "" when it has none or isn't drawn).
    signal titleText(string title)
    function requestTitle() { if (root.state_ === "ready") bridge.askTitle(); else root.titleText("") }
    /// The component's serialized content (Teams' getSerializedContentRef:
    /// ComponentSerializable.serialize()), as an event's highlights are
    /// published; ok false when it has none or isn't drawn.
    signal serialized(bool ok, string content)
    function requestSerialized() { if (root.state_ === "ready") bridge.askSerialized(); else root.serialized(false, "") }
    signal failed(string message)
    /// Make this collaborative: whether the code went into the new
    /// component ("appendContent") or not.
    signal codeInserted(string how)
    readonly property string hostTheme: root.th.highContrast ? "contrast" : root.th.dark ? "dark" : "default"
    property string channelJs: ""
    property bool hostLoading: false
    property bool started: false
    /// The made page (a new one): componentUrl, driveId, itemId.
    property var createdInfo: null

    function reload() {
        surface.hide()
        state_ = "loading"; error = ""; events = []
        started = false
        web.loadHtml("", "about:blank")
        // A page this host made loads as the page it now is.
        if (create && createdInfo && createdInfo.componentUrl) { create = false; componentUrl = createdInfo.componentUrl }
        start()
    }
    function start() {
        if (started || !channelJs || (!componentUrl && !create)) return
        started = true
        appHostBackend.loopHostRequest("config", hostId + ":cfg", JSON.stringify({ kind: root.kind, mode: root.create ? "create" : "load", channel: root.channel, title: root.title, code: root.createCode }))
    }
    function stateForTest() {
        // (What the cover waits for while the state isn't "ready": the
        // channel script, the start, the host page, the "rendered" event.)
        const w = webLoader.item as Item
        return JSON.stringify({ state: root.state_, error: root.error, events: root.events, url: root.componentUrl.split("?")[0],
                                started: root.started, hostLoading: root.hostLoading, channel: !!root.channelJs, create: root.create,
                                cover: root.state_ !== "ready", web: w ? [Math.round(w.width), Math.round(w.height), w.visible, w.opacity] : null })
    }
    // The harness types into the page as a person would (real keys), at
    // the end of its canvas, and reads its text back (--loop-test).
    KeyTyper { id: typer }
    function typeForTest(text) {
        web.runJavaScript("(() => { const f = document.querySelector('iframe'); const d = f && f.contentDocument;"
            + " const c = d && ([...d.querySelectorAll('[contenteditable=true]')].pop() || d.querySelector('.scriptor-edit-context, [role=textbox]')); if (!c) return false; c.focus(); return true })()", ok => {
                if (!ok) { console.warn("LOOPHOST type: no canvas"); return }
                web.forceActiveFocus()
                typer.typeText("\u0001" + text)
            })
    }
    // The keyboard into the page, as a click in its first editable line
    // would put it, nothing typed (the harness, for the card's glow while
    // the keyboard is inside it). cb(true) once the page and the web view
    // have it, cb(false) with no editable line.
    function focusForTest(cb) {
        web.runJavaScript("(() => { const f = document.querySelector('iframe'); const d = f && f.contentDocument;"
            + " const c = d && d.querySelector('[contenteditable=true]'); if (!c) return false; c.focus(); return true })()", ok => {
                if (ok) web.forceActiveFocus()
                cb(!!ok)
            })
    }
    // The component's title ("Add a title": Loop's first editable line).
    function typeTitleForTest(text) {
        web.runJavaScript("(() => { const f = document.querySelector('iframe'); const d = f && f.contentDocument;"
            + " const c = d && d.querySelector('[contenteditable=true]'); if (!c) return false; c.focus(); return true })()", ok => {
                if (!ok) { console.warn("LOOPHOST type: no title"); return }
                web.forceActiveFocus()
                typer.typeText(text)
            })
    }
    // Keys as they are typed, where the page's focus is (no Ctrl+End).
    function keysForTest(keys) { web.forceActiveFocus(); typer.typeText(keys) }
    // A link pasted where the page's cursor is, as the browser hands a
    // paste to the page (text and HTML), without the system clipboard.
    function pasteForTest(url) {
        web.runJavaScript("(() => { const f = document.querySelector('iframe'); const d = f && f.contentDocument; const a = d && d.activeElement;"
            + " if (!a) return 'no focus'; const t = new f.contentWindow.DataTransfer(); const u = " + JSON.stringify(url) + ";"
            + " t.setData('text/plain', u); t.setData('text/html', " + JSON.stringify("<a href=\"" + root.th.esc(url) + "\">" + root.th.esc(url) + "</a>") + ");"
            + " const e = new f.contentWindow.ClipboardEvent('paste', { clipboardData: t, bubbles: true, cancelable: true }); a.dispatchEvent(e); return 'pasted ' + e.defaultPrevented })()",
            r => console.warn("LOOPHOST paste", r))
    }
    // `text` selected with the mouse, as a person drags across it (from its
    // end to its start with `backwards`: a press outside a selection, as
    // one inside it would drag the selected text).
    function selectByMouseForTest(text, backwards) {
        web.runJavaScript("(() => { const f = document.querySelector('iframe'); const d = f && f.contentDocument; if (!d) return null;"
            + " const w = d.createTreeWalker(d.body, NodeFilter.SHOW_TEXT); let n; const t = " + JSON.stringify(text) + ";"
            + " while ((n = w.nextNode())) { const i = n.nodeValue.indexOf(t); if (i >= 0) { const r = d.createRange(); r.setStart(n, i); r.setEnd(n, i + t.length);"
            + " const b = r.getBoundingClientRect(), o = f.getBoundingClientRect(); return [o.left + b.left, o.top + b.top, b.width, b.height] } } return null })()", r => {
                if (!r) { console.warn("LOOPHOST select: text not found"); return }
                var z = web.zoomFactor, y = (r[1] + r[3] / 2) * z
                web.forceActiveFocus()
                if (backwards) typer.drag((r[0] + r[2]) * z + 3, y, r[0] * z, y)
                else typer.drag(r[0] * z + 1, y, (r[0] + r[2]) * z + 2, y)
            })
    }
    // A script of the harness's in the page (its answer to `cb`).
    function runForTest(js, cb) { web.runJavaScript(js, cb) }
    // Bold text in the page holding `text` (the harness's check).
    function boldForTest(text, cb) {
        web.runJavaScript("(() => { const f = document.querySelector('iframe'); const d = f && f.contentDocument; if (!d) return 'no page';"
            + " const w = d.createTreeWalker(d.body, NodeFilter.SHOW_TEXT); let n; const t = " + JSON.stringify(text) + ";"
            + " while ((n = w.nextNode())) if (n.nodeValue.indexOf(t) >= 0) { const el = n.parentElement; return el.tagName + ' ' + f.contentWindow.getComputedStyle(el).fontWeight } return 'not found' })()", cb)
    }
    // What the page shows as text (the harness's check): the text of every
    // same-origin frame, nested ones too, as drawn (innerText). When none
    // shows, a note of what the frames hold, so an empty read says why.
    function textForTest(cb) {
        web.runJavaScript("(() => { const out = [], seen = [];"
            + " const walk = (d, depth) => { if (!d || !d.body || depth > 4) return; const t = d.body.innerText.trim();"
            + " seen.push(d.location.pathname.split('/').pop() + ':' + t.length + ':' + d.querySelectorAll('[contenteditable=true]').length); if (t) out.push(t);"
            + " for (const f of d.querySelectorAll('iframe')) { let c = null; try { c = f.contentDocument } catch (e) {} walk(c, depth + 1) } };"
            + " walk(document, 0); const s = out.join('\\n'); return (s || '(nothing shown: ' + seen.join(' ') + ')').slice(0, 2000) })()", cb)
    }

    QtObject {
        id: bridge
        WebChannel.id: "ost"
        property string config: ""
        readonly property string theme: root.hostTheme
        signal reply(string id, string json)
        signal askTitle()
        signal askSerialized()
        /// To the host's commanding surface: {op: "exec", key, seq} or
        /// {op: "dismiss", seq}.
        signal commanding(string json)
        function request(kind, id, json) {
            // Only what the Loop host may ask.
            if (["token", "people"].indexOf(kind) < 0) return
            appHostBackend.loopHostRequest(kind, root.hostId + ":" + id, json)
        }
        function event(name, json) {
            root.events = root.events.concat([name])
            let d = {}
            try { d = JSON.parse(json) } catch (e) {}
            if (name === "error") console.warn("LOOPHOST", root.kind, "error", d.stage || "", (d.message || "").slice(0, 200))
            else if (name !== "commanding" && name !== "commandingDismiss") console.info("LOOPHOST", root.kind, name, name === "nested" || name === "code" || name === "codeInserted" || name === "commandingExecuted" ? json.slice(0, 200) : "")
            // Loop's formatting toolbar, drawn by OST over the page.
            if (name === "commanding") { surface.show(d, d.x * web.zoomFactor, d.y * web.zoomFactor); return }
            if (name === "commandingDismiss") { surface.hide(); return }
            if (name === "title") { root.componentTitle = d.title || ""; return }
            if (name === "icon") { console.info("LOOPHOST", root.kind, "icon", d.url ? d.url.split("?")[0].slice(0, 200) : d.failed ? "failed" : "none"); if (d.url || root.iconUrl === "") { root.iconUrl = d.url || ""; root.iconState = d.failed ? "failed" : "known" } return }
            if (name === "titleText") { root.titleText(String(d.title || "")); return }
            if (name === "codeInserted") { root.codeInserted(String(d.how || "")); return }
            if (name === "serialized") { if (!d.ok) console.warn("LOOPHOST serialize", d.message || "nothing"); root.serialized(!!d.ok, String(d.content || "")); return }
            if (name === "rendered") root.state_ = "ready"
            else if (name === "error" || (name === "closed" && d.errorType)) { root.error = d.message || d.errorType || "error"; root.state_ = "error"; root.failed(root.error) }
            else if (name === "created" && d.componentUrl) { root.createdInfo = d; root.created(d.componentUrl) }
        }
    }
    WebChannel { id: channel; registeredObjects: [bridge] }
    Connections {
        target: appHostBackend
        function onLoopHostReply(id, json) {
            if (id === root.hostId + ":cfg") {
                let c = {}
                try { c = JSON.parse(json) } catch (e) {}
                if (c.error) { root.error = c.error; root.state_ = "error"; root.failed(c.error); return }
                c.mode = root.create ? "create" : "load"
                c.componentUrl = root.componentUrl
                c.theme = root.hostTheme
                // Teams titles a Loop component's frame "Loop component".
                c.iframeTitle = root.kind === "compose" || root.kind === "message" ? qsTr("Loop component") : ""
                bridge.config = JSON.stringify(c)
                root.hostLoading = true
                web.loadHtml(appHostBackend.loopHostPage(), "https://teams.cloud.microsoft/")
            } else if (id.indexOf(root.hostId + ":") === 0) {
                bridge.reply(id.slice(root.hostId.length + 1), json)
            }
        }
    }

    // The page's view (LoopPageWeb.qml), by its address: Qt WebEngine is
    // loaded once a web page is first shown (TASK-0492).
    readonly property var web: webLoader.item
    Loader {
        id: webLoader
        anchors.fill: parent
        Component.onCompleted: setSource("LoopPageWeb.qml", { page: root, channel: channel, webProfile: webAppsProfile, appHost: appHostBackend, backend: backend })
    }

    // Loop's formatting toolbar ("commanding surface"), as Teams draws it
    // over the frame (LoopCommandingSurface.qml).
    LoopCommandingSurface {
        id: surface
        view: webLoader.item as Item
        onExec: (key, seq) => bridge.commanding(JSON.stringify({ op: "exec", key: key, seq: seq }))
        onDismissed: seq => bridge.commanding(JSON.stringify({ op: "dismiss", seq: seq }))
    }
    function commandingForTest() { return surface.stateForTest() }
    function commandingPickForTest(id) { return surface.pickForTest(id) }

    // Covered until the page is drawn (Teams shows its loading page
    // meanwhile); the view itself stays shown so it keeps rendering.
    Rectangle { anchors.fill: parent; color: root.th.surface; visible: root.state_ !== "ready" }
    // The web channel's script, read once the page is made. A page closed
    // before it arrives (a compose box's card replaced at once) drops the
    // request, so its answer never reaches a page that's gone.
    property var channelRequest: null
    Component.onCompleted: {
        const x = new XMLHttpRequest()
        x.onreadystatechange = () => {
            if (x.readyState !== XMLHttpRequest.DONE || root.channelRequest !== x) return
            root.channelRequest = null
            root.channelJs = x.responseText
            root.start()
        }
        root.channelRequest = x
        x.open("GET", "qrc:///qtwebchannel/qwebchannel.js")
        x.send()
    }
    Component.onDestruction: {
        const x = channelRequest
        channelRequest = null
        if (x) { x.onreadystatechange = null; x.abort() }
    }
    onComponentUrlChanged: start()
}
