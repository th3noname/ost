// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Immersive Reader (a message's ··· ▸ More actions ▸ Immersive Reader), as
// Teams launches it (measured on Teams on the web 2026-11-16, docs/spec/
// app-host.md "Immersive Reader"): Microsoft's Immersive Reader SDK 0.8.0
// in Teams' window — a full-window white layer (position fixed, 100vw x
// 100vh, z-index 1000) framing learningtools.onenote.com's reader
// (`reader?exitCallback=ImmersiveReader-Exit&sdkPlatform=js&sdkVersion=0.8.0
// &cookiePolicy=disable&cognitiveAppId=Teams`, allow "autoplay;
// microphone"); when the reader posts ImmersiveReader-ReadyForContent the
// host posts it the content and Teams' own token for
// immersivereader.cloud.microsoft; ImmersiveReader-Exit (its back arrow)
// closes it. OST's host page has Teams' origin, as the reader's parent does
// in Teams; the script runs in an isolated world.
Popup {
    id: root
    parent: Overlay.overlay
    x: 0; y: 0
    width: parent ? parent.width : 0; height: parent ? parent.height : 0
    padding: 0; modal: true; focus: true
    closePolicy: Popup.CloseOnEscape
    background: Rectangle { color: "white" }
    property var chunks: []
    property string state_: ""
    readonly property string requestId: "ir" + Math.floor(Math.random() * 1e9).toString(36)
    function launch(c) {
        chunks = c
        state_ = "token"
        Backends.appHost.appHostRequest("", "", "", "", "irToken", requestId, "{}")
    }
    function stateForTest() { return state_ }
    /// The message it shows (or is about to) goes: closed (onClosed empties
    /// its page), and a token still on its way opens nothing. (A meeting's
    /// masking changed: the message may now name someone hidden; Codex.)
    function invalidate() {
        chunks = []
        state_ = ""
        pendingToken = ""
        close()
    }
    Connections {
        target: Backends.appHost
        function onAppHostReply(id, json) {
            if (id !== root.requestId || root.state_ !== "token") return
            const token = JSON.parse(json).token || "anonymous"
            root.state_ = "loading"
            root.pendingToken = token
            root.made = true
            root.open()
            root.web.loadHtml("<!doctype html><html lang=\"en-us\"><head><meta charset=\"utf-8\"><title>Immersive Reader</title></head><body style=\"margin:0\"></body></html>",
                         "https://teams.cloud.microsoft/")
        }
    }
    property string pendingToken: ""
    /// The reader's origin: the content and token go to it only, and only
    /// its messages are taken (review H-08.a).
    readonly property string readerOrigin: "https://learningtools.onenote.com"
    // The SDK's launch (launchAsync), from the token and content.
    function launchScript(token, chunks) {
        return "(() => { const token = " + JSON.stringify(token) + ", chunks = " + JSON.stringify(chunks) + ", start = Date.now(), READER = " + JSON.stringify(readerOrigin) + ";"
            + " const box = document.createElement('div');"
            + " box.style.cssText = 'position: fixed; width: 100vw; height: 100vh; left: 0px; top: 0px; border-width: 0px; perspective: 1px; z-index: 1000; background: white; overflow: hidden;';"
            + " const f = document.createElement('iframe'); f.allow = 'autoplay; microphone'; f.title = 'Immersive Reader Frame';"
            + " f.setAttribute('aria-modal', 'true'); f.setAttribute('allowfullscreen', '');"
            + " f.style.cssText = 'position: static; width: 100%; height: 100%; left: 0px; top: 0px; border-width: 0px;';"
            + " addEventListener('message', e => { if (e.source !== f.contentWindow || e.origin !== READER || typeof e.data !== 'string') return;"
            + "  if (e.data === 'ImmersiveReader-ReadyForContent') f.contentWindow.postMessage(JSON.stringify({ messageType: 'Content', messageValue: {"
            + "   cogSvcsAccessToken: token, request: { chunks }, launchToPostMessageSentDurationInMs: Date.now() - start, sendPreferences: false,"
            + "   internalSdkUseAADBearerTokenForGcmCall: true } }), READER);"
            + "  else if (e.data === 'ImmersiveReader-Exit') document.title = 'ost-ir-exit';"
            + "  else if (e.data.indexOf('ImmersiveReader-LaunchResponse:') === 0) document.title = JSON.parse(e.data.slice(31)).success ? 'ost-ir-launched' : 'ost-ir-failed'; });"
            + " f.src = READER + '/learningtoolsapp/cognitive/reader?exitCallback=ImmersiveReader-Exit&sdkPlatform=js&sdkVersion=0.8.0&cookiePolicy=disable&cognitiveAppId=Teams';"
            + " box.appendChild(f); document.body.appendChild(box);"
            + " const st = document.createElement('style'); st.innerText = 'body{height:100%;overflow:hidden;}'; document.head.appendChild(st); })()"
    }
    onClosed: { if (web) web.loadHtml("", "about:blank"); state_ = ""; pendingToken = "" }
    // The view is made the first time the reader opens (TASK-0484: one per
    // conversation's message host was made at start-up).
    property bool made: false
    readonly property var web: viewLoader.item
    // The reader's web view (ImmersiveReaderWeb.qml), loaded by its
    // address the first time the reader opens: Qt WebEngine is loaded only
    // when something first shows a web page (TASK-0492).
    contentItem: Loader {
        id: viewLoader
    }
    onMadeChanged: if (made) viewLoader.setSource("ImmersiveReaderWeb.qml", { reader: root, webProfile: webAppsProfile, backend: Backends.core })
}
