// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import com.ost.desktop

// OneDrive's Copilot pane (Home ▸ For you ▸ Summarize / Recap this
// meeting), as Teams' OneDrive app opens it (measured on winpc 2026-11-26,
// TASK-0340): OneDrive's own chat page (`{your OneDrive}/_layouts/15/
// chat.aspx?app=OneDriveForBusiness&chatodsp={…}`) in a 400 px card at the
// files' right (12 from the top and bottom, 16 from the right), over the
// files. The page draws everything itself: its header ("Copilot", ···,
// Close), the file's chip, the prompt and Copilot's answer, the suggested
// prompts, "Message Copilot" and "AI-generated content may be incorrect".
//
// Teams' OneDrive is the page's host, as OST is here: a page of
// SharePoint's origin frames chat.aspx, and they talk over OneDrive's SDK
// messenger (identify-parent, initialize with a port, activate; then
// command / acknowledge / result). The host tells the page which file and
// prompt (showView, updateInstruction, updateHeader, updateDataSources,
// updateChatInput, updateCustomPrompts, setPrompt with autoSubmit), and
// answers its fetchAuthToken with tokens OST gets for Microsoft's
// services (backend "odspToken"). The host script runs in an isolated
// world and reaches OST through console lines carrying a nonce the page
// can't read; tokens go back through runJavaScript and are never logged.
FluentSurface {
    id: pane
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    radius: 12; depth: 16; color: pane.th.surface
    visible: open
    property bool open: false
    /// The page's state: "", "loading", "ready" (messenger up), "asked"
    /// (the prompt sent), "failed".
    property string state_: ""
    property var source: null
    property string prompt: ""
    property string fileName: ""
    property string mySite: ""
    property string webUrl: ""
    /// Teams' configure options (chat settings, Fluent theme), from the backend.
    property var configure: ({})
    property var commandsSeen: []
    property bool framed: false
    property int asks: 0
    property string askTag: ""
    readonly property string tag: "odspchat" + Math.floor(Math.random() * 1e9).toString(36)
    /// The prefix of the console lines the host's isolated world sends:
    /// from the OS's random source, so the page's own code can't guess it
    /// and forge them (overall #17.2).
    readonly property string nonce: "ostodsp" + Backends.core.randomToken()
    property string channelId: ""
    /// OneDrive's knowledge agent (TASK-0379), when your OneDrive enables
    /// it: {state, tools} from the backend, else null.
    property var ka: null
    /// The backend's part of it (state less the page context, tools).
    property var kaBase: null
    property bool kaStateSent: false
    /// execute_plan runs in flight: backend tag -> the page's toolId.
    property var kaRuns: ({})
    property int kaRunCount: 0
    /// The last plan's outcome (success, outcome, calls), for the harness.
    property var kaLast: null
    signal closed()

    /// Summarize / Recap: ask for the file's data source, then open the
    /// page (or, already open, tell it the new file and prompt).
    function ask(driveId, itemId, name, text) {
        // (A new file: nothing is asked until its own source arrives.)
        fileName = name; prompt = text; question = false; open = true; source = null; promptSent = false
        askSource(driveId, itemId)
        console.info("ODSPCHAT ask")
    }
    /// Ask the backend for the data source of a file (none: your files).
    function askSource(driveId, itemId) {
        askTag = tag + "-" + (++asks)
        Backends.core.eventsRequest("odspChatSource", askTag, JSON.stringify({ drive_id: driveId, item_id: itemId }))
    }
    /// Copilot ▾ ▸ Ask a question (a folder's header): the chat about your
    /// files with none picked, as OneDrive opens it (captured on testpc1
    /// 2026-11-27): an empty input, its zero-query prompts, nothing asked.
    property bool question: false
    function askQuestion() {
        fileName = ""; prompt = ""; question = true; open = true; source = null; promptSent = false
        askSource("", "")
        console.info("ODSPCHAT ask a question")
    }
    function close() { open = false; closed() }
    /// The host page's address (OST's own page on your OneDrive's origin).
    function hostPageUrl() { return "https://" + mySite + "/_layouts/15/ostchathost.aspx" }

    // OneDrive's instruction and prompts as its host sends them (captured
    // 2026-11-26).
    readonly property string instruction: "Copilot can assist by generating content in chat, such as text, outlines, tables, summaries, drafts, or slide content. Copilot does not create, upload, send, download, or modify files, and does not provide downloadable artifacts or direct file links. When users ask to create or update a file (such as a Word document, Excel spreadsheet, PowerPoint presentation, or PDF), Copilot should provide the requested content inline in the conversation and can include brief guidance on how the user may create or apply it within their own apps. If users ask to send emails, Copilot can generate a draft (subject and body) for copy and paste. If users ask to combine or edit file content, Copilot can present the revised or combined content inline for the user to apply manually. For tabular or slide‑based requests, Copilot may present structured tables or slide outlines that are ready to paste into their respective apps. When users ask about deleting files: Files must be deleted from the \"My files\" view rather than the \"Home\" view. Shared files can only be deleted by their owner. Users may hide shared files from their own view if needed."
    function prompts() {
        const s = (t, icon) => ({ suggestionText: t, inputAreaText: t, iconRegular: { name: icon, style: "Regular" }, iconHover: { name: icon, style: "Regular" } })
        const cat = (text, icon, items, extra) => Object.assign({ nodeType: "Category", text: text, iconRegular: { name: icon, style: "Regular" }, iconHover: { name: icon, style: "Filled" },
                                                                  children: items.map(t => ({ nodeType: "ActionSet", text: t })) }, extra || {})
        return {
            zeroQueryPrompts: { headerText: "Ask a question or get started with one of these examples:",
                                promptSuggestionList: [s("Summarize this file", "Notepad"), s("Create an FAQ from this file", "ChatBubblesQuestion"), s("Suggest next steps from this file ", "ChatBubblesQuestion")] },
            promptGuide: { promptGuideMenuData: { nodeType: "Root", text: "Prompt guide", children: [
                cat("Summarize", "Notepad", ["Summarize this file", "List the 3 key points from this file", "Draft an email based on a summary of this file"], { promptCategory: "Summarize" }),
                cat("Ask", "ChatBubblesQuestion", ["Create an FAQ from this file", "Compare the differences between these files", "Suggest ways to improve the content in this file",
                                                   "Suggest the next steps from this file", "Create an FAQ in the style of a podcast from this file",
                                                   "What does this file say about [roles and responsibilities?]"])] } }
        }
    }
    // OneDrive's zero-query prompts for Ask a question (no file picked).
    function questionPrompts() {
        const p = prompts()
        const s = (t, input, icon, extra) => Object.assign({ suggestionText: t, inputAreaText: input, iconRegular: { name: icon, style: "Regular" }, iconHover: { name: icon, style: "Regular" } }, extra || {})
        p.zeroQueryPrompts = { headerText: "I can help you get info from files, find files on a topic, or summarize files. Try one of the examples below or enter your own prompt.",
                               promptSuggestionList: [s("Summarize (file)", "Summarize ", "Notepad", { inputAreaTextWithFileShortcut: "Summarize #", shouldLaunchCIQOnSelection: true }),
                                                      s("Tell me about [a topic from my files]", "Tell me about ", "ChatBubblesQuestion"),
                                                      s("Find recent files on [a project]", "Find recent files on ", "Search")] }
        return p
    }
    function telemetry() {
        if (question)
            return { ChatODSPLaunchOrigin: "askQuestion", ChatODSPScenarios: "UserInputPrompt", ChatODSPUserClickTimestamp: Date.now(),
                     ChatODSPCurrentView: "Files", ChatODSPLaunchOriginScenario: "UserInputPrompt", ChatODSPChatType: "AppChat" }
        return { ChatODSPLaunchOrigin: "summarize", ChatODSPScenarios: "SummarizeAction", ChatODSPUserClickTimestamp: Date.now(),
                 ChatODSPCurrentView: "Home", ChatODSPLaunchOriginScenario: "SummarizeAction", ChatODSPChatType: "AppChat" }
    }
    function chatUrl() {
        const opts = {
            sdk: "1.0.0",
            messaging: { origin: "https://" + mySite, channelId: channelId, identifyParent: true, waitForConfiguration: true },
            authentication: { enabled: true, claimsChallenge: { enabled: true },
                              tokens: { augloop: true, msGraph: true, sharePoint: true, powerPlatform: true, ocps: true, msSubstrateTenantFeedback: true, msSubstrate: true } },
            telemetry: { sessionId: Qt.md5(String(Math.random())).slice(0, 8) + "-" + Qt.md5(String(Date.now())).slice(0, 4), hostApp: "TeamsFile.Teams.File.FileBrowser", timestamp: Date.now() }
        }
        if (webUrl) opts.webAbsoluteUrl = webUrl
        return "https://" + mySite + "/_layouts/15/chat.aspx?app=OneDriveForBusiness&chatodsp=" + encodeURIComponent(JSON.stringify(opts))
    }
    // Your OneDrive's host signs this profile in the way Teams' OneDrive
    // frames are signed in (SharePoint's SPOIDCRL cookie for a bearer
    // token, isolated world, same origin): chat.aspx then comes with your
    // own page context (isKnowledgeAgentEnabled and the rest) instead of
    // the signed-out one. The token stays in this world and is never logged.
    function signInScript(token) {
        return "(() => { const done = ok => console.log(" + JSON.stringify(nonce) + " + JSON.stringify({ event: 'signedIn', ok }));"
            + " fetch(location.origin + '/_api/SP.OAuth.NativeClient/Authenticate', { method: 'POST', credentials: 'include', headers: { Authorization: 'Bearer ' + " + JSON.stringify(token) + " } })"
            + ".then(r => done(r.ok), () => done(false)); })()"
    }
    // The host's side of OneDrive's messenger (isolated world).
    function hostScript() {
        return "(() => { if (window.__ostOdsp) return; const nonce = " + JSON.stringify(nonce) + ", channelId = " + JSON.stringify(channelId) + ";"
            + " const toHost = o => console.log(nonce + JSON.stringify(o));"
            + " const f = document.createElement('iframe'); f.title = 'Copilot'; f.allow = 'clipboard-read; clipboard-write; microphone';"
            + " f.style.cssText = 'display:block;border:0;width:100%;height:100%;';"
            + " let port = null, next = 0, identify = null;"
            // OneDrive's page context (the chat page's own, same origin):
            // the knowledge agent's switch and where its tools are, as
            // Teams' OneDrive host reads them from its page (OneDrive's
            // pages don't take OST's token). Read only.
            + " const readCtx = () => { try { const h = f.contentDocument.documentElement.innerHTML, Q = String.fromCharCode(34), B = String.fromCharCode(92);"
            + "  const after = k => { const i = h.indexOf(k + B + Q + ':'), j = h.indexOf(k + Q + ':'); const at = i >= 0 ? i + k.length + 3 : (j >= 0 ? j + k.length + 2 : -1); return at < 0 ? '' : h.slice(at, at + 2000); };"
            + "  const urls = after('kaToolsUrls').split(']')[0].split(Q).map(x => x.endsWith(B) ? x.slice(0, -1) : x).filter(x => x.startsWith('https://'));"
            + "  return { on: after('isKnowledgeAgentEnabled').startsWith('true'), dev: after('kaToolsDevMode').startsWith('true'), urls }; } catch (e) { return { on: false, dev: false, urls: [] }; } };"
            + " const send = data => { if (port) port.postMessage({ type: 'command', id: 'h' + (++next), data }); };"
            + " window.__ostOdsp = { send, reply: (id, data) => { if (port) port.postMessage({ type: 'result', id, data }); } };"
            + " const onPort = m => { const d = m.data; if (!d || typeof d !== 'object') return;"
            + "  if (d.type === 'command') { port.postMessage({ type: 'acknowledge', id: d.id }); const c = d.data || {};"
            // (As Teams' OneDrive: the query goes on as it is; the
            // refresh token needs nothing from the host.)
            + "   if (c.command === 'preProcessQuery') port.postMessage({ type: 'result', id: d.id, data: { result: 'success', preProcessedQuery: c.query } });"
            + "   else if (c.command === 'hydrateAadRefreshToken') port.postMessage({ type: 'result', id: d.id, data: { result: 'success' } });"
            + "   toHost({ event: 'command', id: d.id, command: c.command || '', kind: c.type || '', resource: c.resource || '' }); }"
            // (The knowledge agent's notifications carry their payload.)
            + "  else if (d.type === 'notification') { const n = d.data || {}; const name = n.notification || '';"
            + "   toHost({ event: 'notification', name, data: /^(request-tool-|complete-code-mode-)/.test(name) ? n : undefined }); } };"
            // (Only chat.aspx's own messages, from your OneDrive's origin;
            // the first initialize binds the port and no later one can
            // take it over, review H-08.b.)
            + " addEventListener('message', e => { if (e.source !== f.contentWindow || e.origin !== location.origin) return; const d = e.data;"
            + "  if (d && d.type === 'initialize' && !port && d.channelId === channelId && d.replyTo) { clearInterval(identify); port = d.replyTo;"
            + "   port.onmessage = onPort; port.postMessage({ type: 'activate' }); toHost(Object.assign({ event: 'kaContext' }, readCtx())); toHost({ event: 'ready' }); }"
            + "  else if (d && d.type === 'chat-pane-ready') toHost({ event: 'paneReady' }); });"
            + " f.addEventListener('load', () => { clearInterval(identify); identify = setInterval(() => { if (port) return clearInterval(identify);"
            + "  try { f.contentWindow.postMessage({ type: 'identify-parent', channelId }, location.origin); } catch (e) {} }, 250); });"
            + " f.src = " + JSON.stringify(chatUrl()) + "; document.body.appendChild(f); toHost({ event: 'framed' }); })()"
    }
    function send(data) { if (web) web.runInApp("window.__ostOdsp && window.__ostOdsp.send(" + JSON.stringify(data) + ")") }
    function reply(id, data) { if (web) web.runInApp("window.__ostOdsp && window.__ostOdsp.reply(" + JSON.stringify(id) + ", " + JSON.stringify(data) + ")") }
    // As Teams' OneDrive: the view, the instruction and the header first;
    // the file, the input's words, the prompts and the prompt itself once
    // the chat says it is ready.
    function sendStart() {
        send({ command: "showView", view: "chat" })
        send({ command: "updateInstruction", instruction: instruction })
        send({ command: "updateHeader", header: { hideIcon: false, showCloseButton: true, showCopilotPickerMenu: false } })
        send({ command: "updateTelemetryExtraData", telemetryExtraData: telemetry() })
        send({ command: "updateTelemetryManagerContext", context: { context: { Scenario: "ChatPane" } } })
    }
    property bool promptSent: false
    /// A file's data source went to the page (Summarize, Recap).
    property bool fileSent: false
    function sendPrompt() {
        if (promptSent || (!source && !question) || state_ === "" || state_ === "loading") return
        promptSent = true
        if (question) {
            // (No file: a chat Summarize opened before drops its file;
            // OneDrive's fresh pane sends no data sources at all.)
            if (fileSent) { send({ command: "updateDataSources", dataSources: [] }); fileSent = false }
            send({ command: "updateChatInput" })
            send({ command: "updateCustomPrompts", customPrompts: questionPrompts() })
            send({ command: "clearInputAreaText", force: true })
            state_ = "asked"
            console.info("ODSPCHAT question ready")
            return
        }
        send({ command: "updateDataSources", dataSources: [source] })
        fileSent = true
        send({ command: "updateChatInput", chatInput: { placeholder: "Ask a question about \"" + fileName + "\"", isDisabled: false } })
        send({ command: "updateCustomPrompts", customPrompts: prompts() })
        send({ command: "setPrompt", prompt: prompt, autoSubmit: true })
        state_ = "asked"
        console.info("ODSPCHAT prompt sent")
    }
    Timer { id: readyWait; interval: 15000; onTriggered: pane.sendPrompt() }
    function restartReadyWait() { readyWait.restart() }

    Connections {
        target: Backends.core
        function onEventsReply(id, json) {
            // Copilot's execute_plan: progress, then the result.
            if (id.indexOf(pane.tag + "-run-") === 0) { pane.kaReply(id, json); return }
            // (Only the latest Summarize: an earlier file's late answer is dropped.)
            if (id !== pane.askTag) return
            let v = {}
            try { v = JSON.parse(json) } catch (e) { v = { error: "bad reply" } }
            if (v.error || (!v.source && !pane.question) || !v.my_site) { pane.state_ = "failed"; console.warn("ODSPCHAT source: " + (v.error || "none")); return }
            pane.source = v.source
            pane.promptSent = false
            pane.kaBase = v.ka && v.ka.available && v.ka.state ? v.ka : null
            // Already up: the new file and prompt go to the same chat.
            if (pane.state_ === "ready" || pane.state_ === "asked") { pane.state_ = "ready"; pane.sendStart(); pane.sendPrompt(); return }
            pane.mySite = v.my_site; pane.webUrl = v.web_url || ""; pane.configure = v.configure || ({})
            pane.channelId = "ChatODSP-" + Qt.md5(String(Math.random()) + Date.now()).replace(/^(.{8})(.{4})(.{4})(.{4})(.{12}).*$/, "$1-$2-$3-$4-$5")
            pane.state_ = "loading"; pane.framed = false; pane.fileSent = false; pane.kaStateSent = false
            webLoader.active = true
            pane.web.loadHtml("<!doctype html><html lang=\"en-us\"><head><meta charset=\"utf-8\"><title>Copilot</title>"
                         + "<style>html,body{margin:0;padding:0;width:100%;height:100%;overflow:hidden;background:transparent}</style></head><body></body></html>",
                         pane.hostPageUrl())
        }
    }
    Connections {
        target: Backends.appHost
        function onAppHostReply(id, json) {
            if (id.indexOf(pane.tag + ":") !== 0) return
            const cid = id.slice(pane.tag.length + 1)
            let v = {}
            try { v = JSON.parse(json) } catch (e) { v = {} }
            if (cid === "spsignin") {
                if (v.token) pane.web.runInApp(pane.signInScript(v.token))
                else { console.warn("ODSPCHAT OneDrive sign-in: no token"); pane.web.runInApp(pane.hostScript()) }
                return
            }
            pane.reply(cid, v.token ? { result: "success", authToken: v.token }
                                    : { result: "error", isExpected: false, error: { code: "tokenFailed", message: v.error || "No token" } })
        }
    }

    // The page fills the card (its own header and Close included); the
    // view is made the first time the pane loads it (TASK-0484).
    readonly property var web: webLoader.item
    Loader {
        id: webLoader
        active: false
        anchors.fill: parent
        anchors.margins: 1
        // (OdspCopilotWeb.qml, by its address: Qt WebEngine is loaded once
        // a web page is first shown; TASK-0492.)
        // (Unset when it goes: a Loader's initial properties serve one load.)
        onActiveChanged: if (active && !item) setSource("OdspCopilotWeb.qml", { pane: pane, webProfile: webAppsProfile, appHost: Backends.appHost, backend: Backends.core }); else if (!active) source = ""
    }
    BusyIndicator { anchors.centerIn: parent; running: pane.open && (pane.state_ === "" || pane.state_ === "loading"); visible: running }
    Text {
        visible: pane.state_ === "failed"
        anchors.centerIn: parent; width: parent.width - 48; wrapMode: Text.Wrap; horizontalAlignment: Text.AlignHCenter
        text: qsTr("Something went wrong. Please try again.")
        font.family: pane.th.font; font.pixelSize: pane.th.base; color: pane.th.text
    }
    // ---- OneDrive's knowledge agent (TASK-0379; OneDrive chunks 740/2003).
    function kaSendState() {
        if (!ka || kaStateSent) return
        kaStateSent = true
        send({ command: "updateKnowledgeAgentState", knowledgeAgentState: ka.state })
        console.info("ODSPCHAT knowledge agent state sent")
    }
    function kaRegister(n) {
        if (!ka) return
        const off = (n.availability && n.availability.disabledToolIdentifiers) || []
        const tools = (ka.tools || []).filter(t => { try { return off.indexOf(JSON.parse(t).function.name) < 0 } catch (e) { return false } })
        // As Teams' host (2003 _publishActiveToolSnapshot): the knowledge
        // agent's own tools, execute_plan among them, go in the AugLoop-
        // registered list. Sent as one of the host's own tools instead,
        // Copilot never called it and planned on Microsoft's side (OST,
        // 2026-11-29); registered, its plans come here as in Teams.
        send({ command: "registerRemoteTools", toolSchemaJSONStrings: [], registeredToolSchemaJSONStrings: tools, noOrchestrationRegisteredToolSchemaJSONStrings: [] })
        console.info("ODSPCHAT knowledge agent tools registered: " + tools.length)
    }
    function kaInvoke(n) {
        const toolId = String(n.toolId || "")
        if (!toolId) return
        if (!ka || n.toolName !== "execute_plan") {
            // As Teams' host answers a tool it doesn't have.
            send({ command: "completeToolInvocation", toolId: toolId, resultJSON: "",
                   error: "Tool not found: '" + n.toolName + "'. " + (ka ? "Registered tools: [execute_plan]" : "No tools are registered") })
            return
        }
        const t = tag + "-run-" + (++kaRunCount)
        const runs = Object.assign({}, kaRuns); runs[t] = toolId; kaRuns = runs
        console.info("ODSPCHAT execute_plan " + kaRunCount)
        Backends.core.eventsRequest("odspKaRun", t, JSON.stringify({ args: String(n.argsJSONString || "{}"), conversationId: String(n.conversationId || "") }))
    }
    function kaReply(id, json) {
        const progress = id.endsWith("#progress")
        const t = progress ? id.slice(0, -9) : id
        const toolId = kaRuns[t]
        if (!toolId) return
        let v = {}
        try { v = JSON.parse(json) } catch (e) { v = { error: "bad reply" } }
        if (progress) { if (v.command === "codeModePrimitiveProgress") send(v); return }
        const runs = Object.assign({}, kaRuns); delete runs[t]; kaRuns = runs
        try { const r = JSON.parse(v.resultJSON || "{}"); kaLast = { success: !!(r.result && r.result.success), outcome: r.result ? r.result.outcome : "", errorCode: r.result ? r.result.errorCode : "", calls: (r.primitiveCalls || []).map(c => c.path + (c.errorCode ? "!" + c.errorCode : "")) } } catch (e) {}
        if (v.resultJSON) send({ command: "completeToolInvocation", toolId: toolId, resultJSON: v.resultJSON })
        else send({ command: "completeToolInvocation", toolId: toolId, resultJSON: "", error: String(v.error || "The plan could not run") })
        console.info("ODSPCHAT execute_plan done" + (v.resultJSON ? "" : ": " + v.error))
    }
    function stateForTest() { return { state: state_, commands: commandsSeen, ka: !!ka, kaStateSent: kaStateSent, kaPlans: kaRunCount, kaRunning: Object.keys(kaRuns).length, kaLast: kaLast } }
}
