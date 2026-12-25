// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Window
import com.ost.desktop
import "web_auth.mjs" as WebAuth
import "rc_eval.mjs" as RcEval

// The desktop test harness's timers (the --*-test launch flags and the
// harness runs docs/desktop.md describes), moved out of Main.qml: built in
// only with the test-harness feature (desktop/build.rs), and created by
// Main.qml (harnessTimers) in its own context, so the ids, properties and
// functions they use are Main.qml's window's, as they were there. Release
// builds have none of this code.
// The names this file reads unqualified are Main.qml's (its context),
// which the linter can't see from here:
// qmllint disable unqualified
QtObject {
    id: harness
    /// The window's theme, typed: read it as harness.th.<token> (TASK-0666).
    readonly property Theme th: theme

    // The harness's modes (TASK-0866): each mode's timers, connections and
    // loaders are in a file of their own, HarnessMode_<flag>.qml
    // (--edit-test: HarnessMode_edit_test.qml), which HarnessModes.qml
    // lists with the flags it runs for (generated from each file's
    // harness-flags line by tools/harness/harness_modes.py). A mode file is
    // made when the run has one of its flags (an empty list: in every
    // harness run), here, in this file's context: its blocks read
    // harness.<name>, this file's ids and Main.qml's as they did when they
    // were in this file. This file keeps the shared state and helpers and
    // the blocks the modes share (tools/harness/harness_modes.py check).
    // --harness-modes-check makes every mode file and quits: 0 when all of
    // them loaded, 1 (with each one's error) when one didn't.
    property HarnessModes modeList: HarnessModes {}
    property list<QtObject> modeObjects
    function loadModes() {
        var args = Qt.application.arguments
        var all = args.indexOf("--harness-modes-check") >= 0
        var modes = harness.modeList.modes
        var made = 0
        var failed = []
        for (var i = 0; i < modes.length; i++) {
            var file = modes[i][0]
            var flags = modes[i][1]
            if (!all && flags.length > 0 && !flags.some(f => args.some(a => a === f || a.startsWith(f))))
                continue
            var c = Qt.createComponent(file)
            var o = c.status === Component.Ready ? c.createObject(harness) : null
            if (o) {
                harness.modeObjects.push(o)
                made++
            } else {
                failed.push(file)
                console.warn(file + ":", c.errorString())
            }
        }
        if (all) {
            console.warn("HARNESS-MODES", failed.length ? "FAILED" : "ok", made + "/" + modes.length, failed.join(" "))
            Qt.exit(failed.length ? 1 : 0)
        }
    }

    // --webauthn-auto-pin-test=<pin> or =@<file> (issue #402): every
    // WebAuthn dialog (web_auth.mjs reports each state it shows) answers as
    // a person would, a moment after the state shows: the key's PIN (set,
    // when it asks for a new one) and the first account. @<file> reads the
    // PIN from that file (ost-signin's file mode writes it; the run shreds
    // it), so a real PIN is never on the command line. Logs WEBAUTHN-AUTO
    // lines (never the PIN) and pictures each state
    // (*-autopin-<n>-<state>.png). Harness builds only.
    readonly property string autoPinArg: (Qt.application.arguments.find(a => a.startsWith("--webauthn-auto-pin-test=")) || "").slice(25)
    property string autoPin: ""
    property int autoStep: 0
    property var autoDialog: null
    property Timer autoAnswer: Timer {
        interval: 1500
        onTriggered: {
            const d = harness.autoDialog
            if (!d || !d.opened || !d.view || !d.request) return
            const n = ++harness.autoStep
            console.warn("WEBAUTHN-AUTO", n, d.stateName, d.view.kind, d.view.title || "")
            if (window.shotPath) {
                const w = d.parent ? d.parent.Window.window : window
                const item = w && w.contentItem ? w.contentItem : window.contentItem
                item.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-autopin-" + n + "-" + d.stateName + ".png")))
            }
            if (d.view.kind === "pin") {
                if (!harness.autoPin.length) { console.warn("WEBAUTHN-AUTO no PIN to answer with"); return }
                d.pinField.text = harness.autoPin
                d.confirmField.text = harness.autoPin
                Qt.callLater(d.primary)
            } else if (d.view.kind === "account") {
                d.chosen = 0
                Qt.callLater(d.primary)
            }
        }
    }
    Component.onCompleted: {
        loadModes()
        if (!autoPinArg.length) return
        WebAuth.watch(dialog => { harness.autoDialog = dialog; harness.autoAnswer.restart() })
        if (autoPinArg.indexOf("@") !== 0) { autoPin = autoPinArg; return }
        const x = new XMLHttpRequest()
        x.onreadystatechange = () => {
            if (x.readyState !== XMLHttpRequest.DONE) return
            harness.autoPin = String(x.responseText || "").trim()
            console.warn("WEBAUTHN-AUTO pin", harness.autoPin.length ? "read" : "missing")
        }
        x.open("GET", "file://" + autoPinArg.slice(1))
        x.send()
    }

    // Moved from Main.qml (TASK-0589): the harness runs' own state and
    // helpers. Harness code reads them as harness.<name>.
    // --app-details=<appId>: Teams' app details dialog for an app: the page,
    // scrolled (sticky header), languages, All reviews (Sort), Permissions,
    // Write a review and Report review (never submitted), then an app from
    // More like this and Back. --share-app: the Share form for the app,
    // the test group chat picked; --share-app-send then shares it there.
    // --open-chat: the test group chat, where shared apps' cards are.
    readonly property string appDetailsTest: (Qt.application.arguments.find(a => a.startsWith("--app-details=")) || "").slice(14)
    property var findTestWindow: null
    // OST_SCREENSHOT=<file.png>: render, optionally open a chat, save, quit.
    // Used for pixel comparison against the reference client.
    property bool sentTest: false
    property bool jumped: false
    property bool signInShot: false
    // --join-ai: the bar with the AI indicator, then its menu, captured
    // whenever the meeting's AI state changes (named by state).
    property string aiLogged: ""
    // --call-test: capture the toast, answer, capture the call, hang up.
    readonly property bool callOut: Qt.application.arguments.indexOf("--call-out") >= 0 || callPersonOid !== ""
    // --call-person=<oid>: call that person (as the Calls app does: open the
    // 1:1 chat with them and call), then behave as --call-out.
    readonly property string callPersonOid: (Qt.application.arguments.find(a => a.startsWith("--call-person=")) || "").slice(14)
    // The harness reaches only OST test accounts (2026-12-15: "OST group
    // test" has a real person's account in it, and a Meet now there rang
    // him). testOnlyChat: a group chat whose members are all "OST ..." test
    // accounts (not a meeting's chat), or a 1:1 chat with one.
    function testOnlyChat(c) {
        if (!c) return false
        // Every member named, and each an OST test account: memberNames
        // leaves out members whose profiles aren't known, so fewer names
        // than memberCount fails closed.
        if (c.isGroup) return !c.meeting && (c.memberNames || []).length >= 2 && c.memberNames.length === c.memberCount && c.memberNames.every(n => /^OST /.test(n))
        return /^OST /.test(c.name || "")
    }
    // The group chat the harness's calls, Meet nows, posts and drafts use:
    // --test-call-chat=<name> (refused unless its members are all test
    // accounts), else "OST group test (test accounts)", else the first group
    // chat of test accounts only. Null (and a HARNESS line saying why) when
    // there is none: such a test then doesn't run or stops.
    function testGroupChat() {
        const asked = (Qt.application.arguments.find(a => a.startsWith("--test-call-chat=")) || "").slice(17)
        const named = chatList.chats.find(c => c.name === (asked || "OST group test (test accounts)"))
        if (named && testOnlyChat(named)) return named
        if (named && asked) { refuse("--test-call-chat " + asked + ": not all its members are OST test accounts"); return null }
        const any = chatList.chats.find(c => c.isGroup && testOnlyChat(c)) || null
        if (!any && chatList.chats.length > 0) refuse("no group chat of OST test accounts only")
        return any
    }
    function testGroupChatId() { const c = testGroupChat(); return c ? c.id : "" }
    function testGroupChatName() { const c = testGroupChat(); return c ? c.name : "" }
    function selectTestGroupChat() { const c = testGroupChat(); if (!c) { stopNoTestChat(); return false } chatBackend.selectChat(c.id, c.name); return true }
    // No test group chat: the mode stops here (the app quits), so none of
    // its later steps types, posts or calls in whatever chat was open.
    function stopNoTestChat() { console.warn("HARNESS stopped: no group chat of OST test accounts only"); Qt.quit() }
    // Each refusal is logged once (kept in a plain object: no binding
    // depends on it).
    property var refusals: Object.create(null)
    function refuse(why) { if (!refusals[why]) { refusals[why] = true; console.warn("HARNESS refused:", why) } }
    // A picture for upload tests, made here (a blue gradient, w x h) and
    // saved to `path` (the format from its extension).
    function makeTestPicture(path, w, h) {
        const r = Qt.createQmlObject('import QtQuick; Rectangle { x: -4000; gradient: Gradient { GradientStop { position: 0; color: "#2b4c8c" } GradientStop { position: 1; color: "#9cc8ee" } } }', window.contentItem)
        r.width = w; r.height = h
        r.grabToImage(res => { res.saveToFile(path); r.destroy() })
    }
    readonly property bool callTest: callOut || Qt.application.arguments.indexOf("--call-test") >= 0 || Qt.application.arguments.indexOf("--hold-test") >= 0 || Qt.application.arguments.some(a => a.indexOf("--transfer-test=") === 0) || Qt.application.arguments.indexOf("--call-panes") >= 0
    property string favName: ""
    readonly property bool callPanes: Qt.application.arguments.indexOf("--call-panes") >= 0
    // --remote-hangup: stay in the call until the caller ends it.
    readonly property bool remoteHangup: Qt.application.arguments.indexOf("--remote-hangup") >= 0 || Qt.application.arguments.indexOf("--hold-test") >= 0 || Qt.application.arguments.some(a => a.indexOf("--transfer-test=") === 0) || harness.inviteQuery.length > 0
    // (A Loader's item is a QObject to the linter: HarnessScript and WebApp
    // here.)
    function loopJs(code) { if (harnessScript.item) harnessScript.item.runInPage(loopTest.item.view, code, r => console.warn("LOOP", JSON.stringify(r))) } // qmllint disable missing-property
    function loopShot(name) { window.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + name + ".png"))) }
    // --share-test: once connected, share a screen (the desktop's picker
    // asks what), keep it up for 30 s, then stop.
    readonly property bool shareTest: Qt.application.arguments.indexOf("--share-test") >= 0
    property bool outStarted: false
    // --rc-commands=<file> (live checks of calls and remote control, run
    // with QML_XHR_ALLOW_FILE_READ=1): every second, run each new line
    // "<n> <command> [arg]" of the file, n counting up: call <oid> | accept |
    // acceptwaiting [video] | declinewaiting |
    // hangup | hold | share screen|window | stopshare | request | release |
    // acceptcontrol | deny | give <source> | takeback | control <name> |
    // appsearch <text> | meetnow [subject] | joinmeetnow [subject] |
    // shot <name> | js <expression> | rxshots <name> | hand | mic |
    // tone <n> | layout <name> | videosfirst on|off | react <name>. Logs
    // "RC" lines, and the call's give / take control state as it changes.
    readonly property string rcCommands: (Qt.application.arguments.find(a => a.startsWith("--rc-commands=")) || "").slice(14)
    readonly property string tlCommands: (Qt.application.arguments.find(a => a.startsWith("--tl-commands=")) || "").slice(14)
    property int rcDone: 0
    property string rcRxName: ""
    property int rcRxStep: 0
    property Connections rcRxConnections: Connections {
        target: harness.rcRxName && typeof callWindow !== "undefined" ? callWindow : null
        function onReactionFloated() { harness.rcRxStep = 0; rcRxTimer.restart() }
    }
    property Timer rcRxTimer: Timer {
        id: rcRxTimer
        interval: 700; repeat: true
        onTriggered: {
            harness.rcRxStep++
            const n = harness.rcRxName + "-" + harness.rcRxStep
            callWindow.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + n + ".png")))
            console.warn("RC shot", n, callWindow.handRaised)
            if (harness.rcRxStep >= (interval > 1000 ? 5 : 4)) stop()
        }
    }
    property string rcLastState: ""
    function rcRun(cmd, arg) {
        if (cmd === "call") { rail.current = "chat"; window.callInOneOnOne(arg, "") }
        else if (cmd === "accept") callBackend.acceptCall(false)
        else if (cmd === "acceptwaiting") window.acceptWaitingCall(arg === "video")
        else if (cmd === "declinewaiting") callBackend.declineWaitingCall()
        else if (cmd === "hangup") callBackend.hangUp()
        else if (cmd === "hold") callBackend.toggleHold()
        // transfer <oid> <audio|voicemail> [topic…] (TASK-0622): as the
        // dialog's Transfer; transferdialog / consultdialog open the
        // dialogs over the call (which holds it), closedialog closes them.
        else if (cmd === "transfer") { var p = arg.split(" "); callWindow.transferringTo = p[0]; callBackend.transferCall(p[0], p[1] || "audio", p.slice(2).join(" "), false) }
        // merge: Merge Calls with the call held for this one (TASK-0631)
        else if (cmd === "merge") callBackend.mergeHeldCall(arg || "")
        else if (cmd === "resumeheld") callBackend.resumeHeldCall(arg || (callWindow.heldCalls.length ? callWindow.heldCalls[callWindow.heldCalls.length - 1].callId : ""))
        else if (cmd === "transferdialog") callWindow.runControl("CallTransferButtonV2")
        else if (cmd === "consultdialog") callWindow.runControl("CallConsultativeTransferButtonV2")
        else if (cmd === "closedialog") callWindow.transferDialogForTest().close()
        else if (cmd === "share") { callWindow.runControl("ShareButton"); callWindow.shareTrayForTest().share(arg || "screen") }
        else if (cmd === "stopshare") { if (callBackend.callSharing) callBackend.toggleShare() }
        else if (cmd === "request") callWindow.screenControl("request", "")
        else if (cmd === "release") callWindow.screenControl("release", "")
        else if (cmd === "acceptcontrol") callWindow.screenControl("accept", callWindow.controlAlert && callWindow.controlAlert.mri || "")
        else if (cmd === "deny") callWindow.screenControl("deny", callWindow.controlAlert && callWindow.controlAlert.mri || "")
        else if (cmd === "give") callWindow.screenControl("give", arg)
        else if (cmd === "takeback") callWindow.screenControl("takeBack", "")
        else if (cmd === "control") { callWindow.runControl(arg); console.warn("RC control", arg, callWindow.side); var ap = callWindow.appsPaneForTest(); if (ap) Qt.callLater(() => console.warn("RC apps", ap.stateForTest())) }
        // A Meet now of your own (nobody invited): "meetnow" makes it,
        // "joinmeetnow" joins it, camera, mic and audio off.
        else if (cmd === "meetnow") { const d = needCalendar().meetNowForTest; d.link = ""; d.sentIn = d.panel; calendarBackend.calendarAction("meetNow", JSON.stringify({ subject: arg || "OST TEST meet now", start: false })) }
        // Calendar > Meet now's own panel (TASK-0976): "meetnowpanel" opens it
        // and presses Get a link to share; "meetnowstart" presses Start
        // meeting (with a link: that meeting). RC meetnow-panel lines.
        else if (cmd === "meetnowpanel") { const d = needCalendar().meetNowForTest; d.openFresh(); if (arg && d.meetNameRef) d.meetNameRef.text = arg; console.warn("RC meetnow-panel get-link", d.pressGetLink()) }
        else if (cmd === "meetnowstart") { const d = needCalendar().meetNowForTest; console.warn("RC meetnow-panel start", d.link ? "with link" : "no link", d.pressStart()) }
        else if (cmd === "joinmeetnow") {
            var link = needCalendar().meetNowForTest.link
            console.warn("RC joinmeetnow", link ? "link" : "no link")
            if (link) { window.muteOnJoin = true; window.noAudioOnJoin = true; window.cameraOnJoin = false; callBackend.joinMeeting(link, arg || "OST TEST meet now") }
        }
        else if (cmd === "appsearch") { var p = callWindow.appsPaneForTest(); if (p) p.searchForTest(arg); console.warn("RC appsearch", arg, p ? p.stateForTest() : "no pane") }
        else if (cmd === "shot") callWindow.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + arg + ".png")))
        // rxshots <name>: capture the call window 0.7, 1.4 and 2.8 s after
        // the next meeting reaction arrives (TASK-0604 checks).
        else if (cmd === "rxshots") { rcRxName = arg || "rx" }
        // Stage checks (TASK-0601/0604/0621/0624): raise or lower your hand
        // as the bar does, open the mic, set your skin tone, choose a
        // layout or Videos first, send a reaction.
        else if (cmd === "hand") callWindow.toggleMyHand()
        // handshots: raise your hand, then capture the window every 3 s for
        // 15 s (the auto-lower prompt's timeline).
        else if (cmd === "handshots") { rcRxName = "hand"; rcRxStep = 0; rcRxTimer.interval = 3000; callWindow.toggleMyHand(); rcRxTimer.restart() }
        else if (cmd === "mic") callWindow.pressMic(true)
        else if (cmd === "tone") backend.skinTone = parseInt(arg) || 0
        else if (cmd === "layout") callWindow.layout = arg
        else if (cmd === "videosfirst") callWindow.videosFirst = arg === "on"
        else if (cmd === "react") callWindow.sendReaction(arg)
        // watch <backend> <signal>[,<signal>...]: log each time one of
        // those signals of a backend (its QML id) is emitted, as "RC signal
        // <backend>.<signal> <its arguments as JSON>", for as long as the app
        // runs (the integration flows wait on them: tools/coverage/flows).
        else if (cmd === "watch") {
            const parts = arg.split(" ")
            const backends = { backend: backend, chatBackend: chatBackend, filesBackend: filesBackend, calendarBackend: calendarBackend,
                               settingsBackend: settingsBackend, callBackend: callBackend, appHostBackend: appHostBackend }
            const target = backends[parts[0]]
            for (const s of (parts[1] || "").split(",").filter(x => x)) {
                if (!target || !target[s] || typeof target[s].connect !== "function") { console.warn("RC watch: no signal", parts[0] + "." + s); continue }
                target[s].connect(function () { console.warn("RC signal", parts[0] + "." + s, JSON.stringify(Array.prototype.slice.call(arguments))) })
            }
        }
        // js <expression>: evaluate in the harness (callWindow, window,
        // callBackend in scope) and log the result as JSON (stage checks).
        else if (cmd === "js") {
            try {
                // The expression run once, when a throwaway object in the
                // harness's context (its ids and context properties in
                // scope) is made: rc_eval.mjs's source. (Not a binding: one
                // re-ran whenever what it read changed, and an expression that
                // opens a chat opened it again while it loaded; TASK-0916.)
                const o = Qt.createQmlObject(RcEval.source(arg), harness, "rc-js")
                const r = RcEval.result(o.objectName)
                o.destroy()
                if (r.error) console.warn("RC js error", r.text)
                else console.warn("RC js", r.text)
            } catch (e) { console.warn("RC js error", e) }
        }
        // zoom in|out|reset|up|down|left|right (TASK-0626): the viewed
        // share's zoom as its Alt+Shift keys do it; logs RC zoom.
        else if (cmd === "zoom") {
            const z = callWindow.viewedZoom
            if (z) {
                const pan = { up: [0, -1], down: [0, 1], left: [-1, 0], right: [1, 0] }[arg]
                if (arg === "in") z.zoomIn(); else if (arg === "out") z.zoomOut(); else if (arg === "reset") z.reset(); else if (pan) z.panBy(pan[0], pan[1])
            }
            console.warn("RC zoom", arg, z ? z.levels[z.level] + "% origin " + z.originX.toFixed(1) + "," + z.originY.toFixed(1) : "none")
        }
        // tip <control>: show a call bar control's tooltip (for a shot).
        else if (cmd === "tip") { const b = callWindow.barItem(arg); if (b && b.tipForTest) b.tipForTest(); console.warn("RC tip", arg, b ? b.tip : "none") }
        // TASK-0627: minimize the call window (its compact view shows),
        // click the compact view's Minimize, pop the Notes out.
        else if (cmd === "minimize") callWindow.minimizeForTest()
        else if (cmd === "restore") { callWindow.showNormal(); callWindow.raise() }
        else if (cmd === "cmclick") { callWindow.compactViewForTest().minimizeClicked(); console.warn("RC cmclick suggestion", !!callWindow.monitorSuggestionForTest()) }
        else if (cmd === "notes") callWindow.runControl("MeetingDetailsButton")
        else if (cmd === "notespop") { callWindow.popOutNotes(); console.warn("RC notespop", !!callWindow.notesWindowForTest()) }
        // overlap <name> [json options] | size <W>x<H> | view <app> (the
        // overlap scan, below)
        else if (harness.overlapCommand(cmd, arg)) {}
        else console.warn("RC unknown", cmd)
    }
    // The whole-window overlap scan (OverlapScan.qml, over the one detector,
    // overlap_check.mjs findOverlaps): overlapScan(name, options) checks
    // the main window as it is now and logs "OVERLAP <name> <json>";
    // pictures overlap-<name>.png and overlap-<name>-marked.png go to
    // --overlap-out=<dir> (or --shots=). The rc and tl command files take
    // "overlap <name> [json options]", "size <W>x<H>" and "view <app>";
    // --overlap-test sweeps views and sizes (overlapTest below). Options:
    // findOverlaps' cuts, layouts, layers (true by default) and limit.
    property var overlapScanner: null
    readonly property string overlapDir: ((Qt.application.arguments.find(a => a.startsWith("--overlap-out=")) || "").slice(14)
        || (Qt.application.arguments.find(a => a.startsWith("--shots=")) || "").slice(8))
    function overlapScan(name, options) {
        if (!overlapScanner) overlapScanner = createHarness("OverlapScan.qml")
        var o = Object.assign({ theme: harness.th.mode }, options || {})
        return overlapScanner ? overlapScanner.scan(window, name, overlapDir, o) : null
    }
    function overlapCommand(cmd, arg) {
        if (cmd === "overlap") {
            var sp = arg.indexOf(" ")
            var name = sp < 0 ? arg : arg.slice(0, sp)
            var opts = sp < 0 ? {} : JSON.parse(arg.slice(sp + 1))
            var r = overlapScan(name || "scan", opts)
            console.warn("RC overlap", name, r ? JSON.stringify(r.counts) : "no scanner")
        } else if (cmd === "size") {
            var wh = arg.split("x").map(Number)
            window.width = wh[0]; window.height = wh[1]
        } else if (cmd === "view") {
            // view <app> | chat:<chat or channel id> (that chat open) | chat-unnamed[:<chat id>] (a chat
            // opened with an empty name, as a call, a toast or a link opens it; the first chat
            // in the list when no id is given)
            var c = arg.indexOf(":"), app = c < 0 ? arg : arg.slice(0, c), id = c < 0 ? "" : arg.slice(c + 1)
            if (app === "chat-unnamed" || (app === "chat" && id)) {
                rail.current = "chat"
                var row = id ? chatList.chats.find(x => x.id === id) : chatList.chats[0]
                // (a channel isn't in the chat list: its team's entry in teamsJson names it)
                if (!row && id) {
                    var vteams = []
                    try { vteams = JSON.parse(chatBackend.teamsJson || "[]") } catch (e) {}
                    for (var vt = 0; vt < vteams.length && !row; vt++) row = (vteams[vt].channels || []).find(ch => ch.id === id) || null
                }
                if (row) chatBackend.selectChat(row.id, app === "chat" ? row.name : "")
                console.warn("RC view", app, row ? row.id : "no chat")
            } else rail.current = app
        } else if (cmd === "overlap-scroll") {
            // overlap-scroll <name> <json>: scroll the list under "scroll.at" and scan
            // (OverlapScan.qml scanScrolled: to, dy, by, v, after)
            if (!overlapScanner) overlapScanner = createHarness("OverlapScan.qml")
            var sp2 = arg.indexOf(" ")
            var o2 = Object.assign({ theme: harness.th.mode }, sp2 < 0 ? {} : JSON.parse(arg.slice(sp2 + 1)))
            var st = overlapScanner ? overlapScanner.scanScrolled(window, sp2 < 0 ? arg : arg.slice(0, sp2), overlapDir, o2) : null
            console.warn("RC overlap-scroll", arg.split(" ")[0], st ? JSON.stringify(st) : "skipped")
        } else if (cmd === "overlap-transition") {
            // overlap-transition <what> <name>: open what (as overlap-open), scan 40, 120 and 450 ms
            // later, close it, scan again as often (the moments a popup, pane or dialog opens and
            // closes: <name>-open40 ... <name>-close450)
            if (!overlapScanner) overlapScanner = createHarness("OverlapScan.qml")
            var tw = arg.split(" ")
            if (overlapScanner) overlapScanner.transition(window, tw[1] || tw[0], overlapDir, { theme: harness.th.mode },
                () => harness.overlapCommand("overlap-open", tw[0]), () => harness.overlapCommand("overlap-open", "close"))
        } else if (cmd === "overlap-lists") {
            // overlap-lists: log the lists on show (OVERLAP-LISTS <json>) for a sweep to scroll
            if (!overlapScanner) overlapScanner = createHarness("OverlapScan.qml")
            if (overlapScanner) overlapScanner.lists(window)
        } else if (cmd === "overlap-fixture") {
            // overlap-fixture translucent|opaque|alpha|none: the scan's own test popup (alpha: a
            // patch that writes alpha 0.5 into the window's frame)
            if (!overlapScanner) overlapScanner = createHarness("OverlapScan.qml")
            if (overlapScanner) overlapScanner.fixture(window, arg)
        } else if (cmd === "overlap-hovercard") {
            // overlap-hovercard fixture | close: the people hover card with a made-up person
            // (name, email, presence; no account or network needed), under the window's top left
            // quarter, as the pointer resting on a name opens it (TASK-0877); close closes it
            var hc = harness.th.hoverCard
            if (hc && arg === "fixture") {
                var anchor = Qt.createQmlObject("import QtQuick; Item { x: 400; y: 70; width: 10; height: 10 }", window.contentItem, "overlap-hc-anchor")
                hc.showCardForTest({ id: "00000000-0000-4000-8000-000000000877", displayName: "Fixture Person", mail: "fixture.person@example.com",
                                     presence: { availability: "Available" }, jobTitle: "Overlap fixture" }, anchor)
                anchor.destroy()
            } else if (hc) { hc.close(); hc.cardForTest = null }
            console.warn("RC overlap-hovercard", arg, hc ? (hc.visible ? "open" : "closed") : "no hover card")
        } else if (cmd === "overlap-hover") {
            // overlap-hover <x> <y> | email: the pointer resting at window point (x, y), logical
            // pixels, or on the open hover card's email row (TASK-0877: hovered, it wrote window
            // alpha 0); a move with no button, so hovered states follow as for a real pointer
            if (!overlapScanner) overlapScanner = createHarness("OverlapScan.qml")
            var hp = null
            if (arg === "email") {
                var er = harness.th.hoverCard && harness.th.hoverCard.visible ? harness.th.hoverCard.emailRowForTest : null
                if (er && er.visible) hp = er.mapToItem(window.contentItem, er.width / 2, er.height / 2)
            } else {
                var hxy = arg.split(" ").map(Number)
                if (hxy.length === 2 && hxy.every(v => isFinite(v))) hp = Qt.point(hxy[0], hxy[1])
            }
            var hok = !!hp && overlapScanner && overlapScanner.hoverAt(window, hp.x, hp.y)
            console.warn("RC overlap-hover", arg, hp ? Math.round(hp.x) + "," + Math.round(hp.y) : "nothing to hover", hok ? "ok" : "not hovered")
        } else if (cmd === "overlap-open") {
            // overlap-open hoverbar|msgmenu|rightmenu|reactions|chatmenu|emoji|hovercard|railtip|
            // participants|dialog|notify|close:
            // a popup or bar over the open chat, on the message nearest the middle of its list
            var ml = conversation.listForTest(), mid = null, best = 1e9
            for (var mi = 0; ml && mi < ml.count; mi++) {
                var md = ml.itemAtIndex(mi)
                if (!md || !md.visible || md.isRow || !md.modelData || !md.modelData.id) continue
                var mc = md.mapToItem(ml, 0, md.height / 2).y
                if (mc > 0 && mc < ml.height && Math.abs(mc - ml.height / 2) < best) { best = Math.abs(mc - ml.height / 2); mid = md }
            }
            var mid2 = mid ? mid.modelData.id : ""
            if (arg === "hoverbar") conversation.forceBarId = mid2
            else if (arg === "msgmenu" && mid) {
                conversation.forceBarId = mid2
                Qt.callLater(() => { var b = conversation.hoverBarForTest(mid2); conversation.openMessageMenu(mid.modelData, b && b.moreButtonForTest ? b.moreButtonForTest : mid, false, 0, 0, "chat") })
            } else if (arg === "rightmenu" && mid) conversation.openMessageMenu(mid.modelData, mid, true, mid.width / 2, mid.height / 2, "chat")
            else if (arg === "reactions" && mid) {
                conversation.forceBarId = mid2
                Qt.callLater(() => conversation.openReactionPicker(mid2, conversation.hoverBarForTest(mid2) || mid))
            } else if (arg === "chatmenu") conversation.openChatMenuForTest()
            else if (arg === "emoji") conversation.openEmojiForTest()
            else if (arg === "hovercard") conversation.hoverTitleForTest(true)
            else if (arg === "railtip") { var rt = rail.itemForTest(1); if (rt) rt.tipShownForTest = true }
            else if (arg === "participants") conversation.openParticipantsForTest()
            else if (arg === "dialog") conversation.leaveAskForTest().open()
            else if (arg === "notify") { var cm = conversation.chatMenuForTest(); cm.open(); conversation.showChatNotify(cm.contentItem) }
            else if (arg === "close") {
                conversation.forceBarId = ""
                try { conversation.closeChatMenuForTest() } catch (e) {}
                try { conversation.closeMessageMenuForTest() } catch (e) {}
                try { conversation.closePickerForTest() } catch (e) {}
                try { conversation.funPickerForTest().close() } catch (e) {}
                try { conversation.hoverTitleForTest(false) } catch (e) {}
                try { conversation.closeParticipantsForTest() } catch (e) {}
                try { if (conversation.leaveAskForTest().opened) conversation.leaveAskForTest().close() } catch (e) {}
                try { conversation.chatNotifyForTest().close() } catch (e) {}
                for (var rk = 0; rk < 12; rk++) { var ri = rail.itemForTest(rk); if (ri) ri.tipShownForTest = false }
            }
            console.warn("RC overlap-open", arg, mid2 || "no message")
        } else return false
        return true
    }
    // --overlap-test: once signed in, for each --overlap-views (rail apps,
    // chat:<id>, chat-unnamed[:<id>]; default chat,calendar) at each
    // --overlap-sizes (default
    // 1280x800,1000x720,820x600), an overlap scan named
    // <view>-<W>x<H>-<theme> (the theme is --theme's, one per run), then
    // "OVERLAP-DONE <findings> in <scans> scans of <planned>" (a scan that
    // could not run logs OVERLAP-SKIP) and quit (--overlap-stay
    // keeps the window). --overlap-wait=<steps of 1.5 s> before each scan
    // (default 2) lets a view finish loading.
    property Timer overlapTest: Timer {
        readonly property var args: Qt.application.arguments
        function arg(k, d) { var a = args.find(x => x.startsWith("--" + k + "=")); return a ? a.slice(k.length + 3) : d }
        readonly property var views: arg("overlap-views", "chat,calendar").split(",").filter(Boolean)
        readonly property var sizes: arg("overlap-sizes", "1280x800,1000x720,820x600").split(",").filter(Boolean)
        readonly property int wait: parseInt(arg("overlap-wait", "2")) || 2
        running: args.indexOf("--overlap-test") >= 0 && backend.signedIn
        interval: 1500; repeat: true
        // a few seconds for the signed-in window to load before the first scan
        property int step: -4
        property int total: 0
        property int scans: 0
        onTriggered: {
            if (step < 0) { step++; return }
            var per = wait + 1, k = Math.floor(step / per), phase = step % per
            if (step === 0) console.warn("OVERLAP-START", JSON.stringify({ views: views, sizes: sizes, theme: harness.th.mode }))
            if (k >= views.length * sizes.length) {
                console.warn("OVERLAP-DONE", total, "in", scans, "scans of", views.length * sizes.length)
                stop()
                if (args.indexOf("--overlap-stay") < 0) Qt.quit()
                return
            }
            var view = views[Math.floor(k / sizes.length)], size = sizes[k % sizes.length]
            if (phase === 0) { harness.overlapCommand("view", view); harness.overlapCommand("size", size) }
            else if (phase === wait) {
                var name = (view + "-" + size + "-" + harness.th.mode).replace(/[^A-Za-z0-9_.-]+/g, "_")
                var r = harness.overlapScan(name, {})
                if (r) { total += r.findings.length; scans++ } else console.warn("OVERLAP-SKIP", name, "the scan did not run (OverlapScan.qml failed to load?)")
            }
            step++
        }
    }
    // --cancel-ring: with --call-out, hang up while the callee is still ringing.
    readonly property bool cancelRing: Qt.application.arguments.indexOf("--cancel-ring") >= 0
    // --edit-test: send two messages, edit the first and delete the second,
    // capture when both show.
    readonly property bool editTest: Qt.application.arguments.indexOf("--edit-test") >= 0
    property int editStep: 0
    // --new-chat-test: search "OST Test 2", capture the picker, open the chat.
    readonly property bool newChatTest: Qt.application.arguments.indexOf("--new-chat-test") >= 0
    property int newChatStep: 0
    property string nmcWas: ""
    readonly property bool joinRaise: Qt.application.arguments.indexOf("--join-raise") >= 0
    property bool speechShot: false
    property bool deniedOne: false
    property var admitted: null
    property int retryShotAt: 0
    property bool rejoined: false
    property int admittedAt: 0
    property int shareTrayShared: 0
    // --join-content-camera (TASK-0214).
    property int ccamDetected: 0
    property int ccamShared: 0
    // --join-present / --join-take-control (TASK-0210).
    property int presentStarted: 0
    /// --join-preview-attendee: steps spent waiting for the event's facts.
    property int previewWait: 0
    /// --join-connecting: the pre-join captures taken while it connects.
    property int connectingShots: 0
    property int presentAccepted: 0
    property int presentGiven: 0
    property int controlAsked: 0
    property int controlGot: 0
    // --join-lobby-camera[=<ms>] (with --join-lobby-wait, TASK-0349): turn
    // the camera on the moment the lobby lets us in, or <ms> later (the
    // call is moved to the meeting's leg within a second or two of the
    // admission), then log the camera and the status line each second for
    // ten seconds (JOIN lobby-camera lines).
    property bool lobbyHeld: false
    property int lobbyCameraLogs: 0
    readonly property string lobbyCameraArg: Qt.application.arguments.find(a => a === "--join-lobby-camera" || a.startsWith("--join-lobby-camera=")) || ""
    property var controlKeys: []
    property int controlTypedAt: 0
    property var muteTest: ({ phase: 0, at: 0 })
    readonly property int controlWait: parseInt((Qt.application.arguments.find(a => a.startsWith("--join-control-wait=")) || "--join-control-wait=0").slice(20)) || 0
    readonly property int joinStay: Math.round(parseInt((Qt.application.arguments.find(a => a.startsWith("--join-stay=")) || "--join-stay=0").slice(12)) / 2)
    // --join-url=<link>: the test meeting's link when it isn't in the
    // calendar's loaded week.
    readonly property string joinUrl: (Qt.application.arguments.find(a => a.startsWith("--join-url=")) || "").slice(11)
    // --join-subject=<title start> ("~" for spaces): the calendar's meeting
    // to join instead of "OST calendar test".
    readonly property string joinSubject: (Qt.application.arguments.find(a => a.startsWith("--join-subject=")) || "").slice(15).replace(/~/g, " ") || "OST calendar test"
    // --invite-test=<name> (TASK-0345, with --call-person or --call-test):
    // once the call connects, open People, type <name> in Teams' "Invite
    // someone or dial a number", pick the suggestion named exactly <name>,
    // and capture the pane and the stage while they're rung and after;
    // stays until the call ends.
    readonly property string inviteQuery: decodeURIComponent((Qt.application.arguments.find(a => a.startsWith("--invite-test=")) || "").slice(14))
    // --call-number=<text>: once signed in, dial <text> as the Calls app's
    // dial pad does (callBackend.callPhoneNumber), log the call's states
    // (DIALNUM lines), hang up 20 s after it connects or 60 s after it was
    // placed, and quit.
    readonly property string callNumber: decodeURIComponent((Qt.application.arguments.find(a => a.startsWith("--call-number=")) || "").slice(14))
    // --transfer-test=<oid>: once a call connects, transfer it to that
    // person and log what happens; stays until the call ends.
    readonly property string transferTarget: {
        const a = Qt.application.arguments.find(x => x.indexOf("--transfer-test=") === 0)
        return a ? a.split("=")[1] : ""
    }
    // --consult: consult first (hold, chat with them), then Transfer from
    // the consult banner.
    readonly property bool consultFirst: Qt.application.arguments.indexOf("--consult") >= 0
    property string tflTarget: ""
    property var tflSync: null
    property bool preheatOpened: false
    property int preheatOpenedAt: 0
    property bool preheatEventAsked: false
    property int preheatEventAt: 0
    // --react-test: open the first chat, add a heart to the newest message
    // from someone else, capture once it shows.
    readonly property bool reactTest: Qt.application.arguments.indexOf("--react-test") >= 0
    property bool reacted: false
    // --typing-test: open the first chat, send typing for 12 s, then
    // capture the first incoming typing indicator.
    readonly property bool typingTest: Qt.application.arguments.indexOf("--typing-test") >= 0
    property int typingTicks: 0
    // --send-test=<text> with --open-chat=<id>: send <text> once the chat
    // is open, then log (and capture as send-<n>.png in --shots=<dir>) each
    // send-state change of that message; with --delete-failed,
    // delete it once it has failed. Quits 45 s after sending.
    readonly property string sendTestText: (Qt.application.arguments.find(a => a.startsWith("--send-test=")) || "").slice(12)
    property string sendTestCmid: ""
    property string sendTestLast: "-"
    property int sendTestShots: 0
    property int meetingTabWait: 0
    // --typing-watch[=<dir>]: log each change of the typing line (and
    // capture it there as typing-<n>.png) while someone types live.
    readonly property string typingWatch: {
        const a = Qt.application.arguments.find(a => a.startsWith("--typing-watch"))
        return a === undefined ? "" : (a.indexOf("=") > 0 ? a.slice(a.indexOf("=") + 1) : ".")
    }
    property int typingShots: 0
    // --cast-test (TASK-0228): Settings and more ▸ Cast once signed in;
    // the wizard's steps logged every 2 s (CAST lines, -cast-<step>.png):
    // the first room heard is picked (or waits for one), Next, "Just cast"
    // (or --cast-meeting=<n>, the nth meeting listed), then the content:
    // --cast-ppt=<n> PowerPoint Live's nth recent file, else --cast-content=
    // screen|window (the desktop's picker asks which); Cast. In the call:
    // CAST call lines (state, sharing, content, who is in) until
    // --cast-stay=<s> (default 60) after it connects, then it leaves.
    // --tile-menu-test (TASK-0278), in any call harness (--join-test,
    // --room-remote-test): once connected and someone else (not a room)
    // is in, the video tile ··· menus every 2 s (TILE lines with the items,
    // -tile-<name>.png): the other person's (hovered ···, then the menu),
    // the room's, yours; Fit / Fill on theirs; Spotlight for everyone (the
    // ask, confirmed) and Stop spotlighting; Pin for me / Unpin on theirs
    // and yours; Hide me; the right-click menu; as an attendee
    // (--tile-attendee) only the menus. --tile-lower-hand: Lower hand on
    // the first raised hand. Then tileTestDone (the room remote checks
    // go on from there).
    property bool tileTestDone: Qt.application.arguments.indexOf("--tile-menu-test") < 0

    // (A list, not a default property: a document's root can't take
    // children through a default property it declares itself.)
    property list<QtObject> timers: [

    Timer { id: capEmoji; interval: 1500; onTriggered: window.contentItem.grabToImage(r => { r.saveToFile(window.shotPath.replace(".png", "-emoji.png")); Qt.quit() }) },

    Timer {
        id: aiShot
        property string tag: ""
        property int phase: 0
        interval: 700; repeat: true
        onTriggered: {
            const grab = n => needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-ai-" + tag + "-" + n + ".png")))
            if (phase === 0) grab("bar")
            else if (phase === 1) needCallWindow().aiPopoverForTest()
            else if (phase === 2) grab("menu")
            else { needCallWindow().aiPopoverCloseForTest(); stop() }
            phase++
        }
    },

    Timer { id: nsiPopShot; interval: 600; onTriggered: needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-nsi-popover.png"))) },

    Timer {
        id: captureTimer; interval: 1200
        onTriggered: { window.contentItem.grabToImage(r => { r.saveToFile(window.shotPath.replace(".png", "-unpark-dialog.png")); Qt.quit() }) }
    },

    // --calls-app-test: the Calls app's controls (TASK-0354), each captured
    // (`-ca-<n>.png`) with CALLSAPP lines: the dial pad, keys typed into
    // the box, the forwarding and audio device menus, Parked calls' dialog,
    // the Intelligent call delegation banner's pane through its steps
    // (nothing saved: Back and Close only), and speed dial; then quits.
    // --calls-app-dial=<text>: also call <text> from the dial pad at the
    // end (a real PSTN call; give only a test number).
    Timer {
        id: callsAppTest
        running: Qt.application.arguments.indexOf("--calls-app-test") >= 0 && backend.signedIn
        interval: 2500; repeat: true
        property int step: 0
        property var popout: null
        readonly property string dial: (Qt.application.arguments.find(a => a.startsWith("--calls-app-dial=")) || "").slice(17)
        function shot(n) { window.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-ca-" + n + ".png"))) }
        onTriggered: {
            const d = needCalls().dialPaneForTest(), pa = needCalls().paPaneForTest()
            const log = tag => console.warn("CALLSAPP", tag, JSON.stringify({ policy: needCalls().mt.callingPolicy, pa: { eligible: needCalls().paEligible, ecs: backend.ecsSetting("calling", "enablePersonalAttendant"), copilot: needCalls().mt.copilot, policy: needCalls().mt.attendantPolicy, on: (needCalls().mt.attendant || {}).isEnabled, status: needCalls().paStatus, open: needCalls().paOpen, step: pa.stepNow }, fwd: d.forwardLabel, fwdItems: d.forwardItemsForTest.map(i => i.label), dev: d.deviceLabel, devItems: d.deviceItemsForTest.map(i => i.label), groups: d.audio.groups, canCall: d.canCall }))
            if (step === 0) rail.current = "calls"
            else if (step === 2) { log("loaded"); shot("1-dial") }
            else if (step === 3) { "425".split("").forEach(k => d.pressForTest(k)); log("typed") ; shot("2-typed") }
            else if (step === 4) { d.typeForTest(""); d.openForwardingForTest(); log("forward-menu"); shot("3-forward-menu") }
            else if (step === 5) { d.closeMenusForTest(); d.openDevicesForTest(); log("device-menu"); shot("4-device-menu") }
            else if (step === 6) { d.closeMenusForTest(); needCalls().openUnparkForTest(); shot("5-unpark") }
            else if (step === 7) { needCalls().closeUnparkForTest(); needCalls().paOpen = true; log("pa-open"); shot("6-pa-splash") }
            else if (step === 8) { pa.stepForTest("voice"); log("pa-voice"); shot("7-pa-voice") }
            else if (step === 9) {
                pa.stepForTest("exceptions"); shot("8-pa-exceptions")
                // Exemptions' Continue with a VIP save that fails, then
                // succeeds (results handed in: nothing reaches the account).
                pa.dryForTest = true
                const m = "8:orgid:00000000-0000-0000-0000-0000000000a1"
                pa.addVipForTest(m, "Harness VIP"); pa.continueVipsForTest()
                console.warn("CALLSAPP vip-saving", JSON.stringify(pa.vipStateForTest))
                pa.vipResultForTest(m, false)
                console.warn("CALLSAPP vip-failed", JSON.stringify(pa.vipStateForTest))
                shot("8b-pa-vip-failed")
            }
            else if (step === 10) {
                const m = "8:orgid:00000000-0000-0000-0000-0000000000a1"
                pa.continueVipsForTest(); pa.vipResultForTest(m, true)
                console.warn("CALLSAPP vip-saved", JSON.stringify(pa.vipStateForTest))
                pa.dryForTest = false
                pa.stepForTest("review"); shot("9-pa-review")
            }
            else if (step === 11) { needCalls().paOpen = false; log("pa-closed"); shot("10-speed-dial") }
            // The Calls pop-out's Device settings opens Settings ▸ Devices
            // in this window.
            else if (step === 12) { const w = window.popOutCore("calls"); callsAppTest.popout = w; console.warn("CALLSAPP popout", !!w) }
            else if (step === 13) {
                const v = callsAppTest.popout ? callsAppTest.popout.callsViewForTest() : null
                const pd = v ? v.dialPaneForTest() : null
                if (pd) { pd.refreshDevices(); pd.pickDeviceForTest(pd.deviceItemsForTest.length - 1) }
                console.warn("CALLSAPP popout-settings", !!pd, rail.current, needSettings().page)
                shot("10b-popout-settings")
            }
            else if (step === 14) { if (callsAppTest.popout) callsAppTest.popout.close(); callsAppTest.popout = null; rail.current = "calls" }
            else if (step === 15 && dial) { d.typeForTest(dial); d.callForTest(); console.warn("CALLSAPP dialing", callBackend.callState, callBackend.callPeer) }
            else if (step === 21 && dial) { console.warn("CALLSAPP call", callBackend.callState, callBackend.callPeer, backend.statusText); shot("11-call"); callBackend.hangUp() }
            else if (step >= (dial ? 23 : 16)) { stop(); Qt.quit() }
            step++
        }
    },

    Timer {
        id: encryptionShot
        interval: 800
        onTriggered: {
            const card = needCallWindow().encryptionCardItemForTest()
            console.warn("ENCRYPTION card", card.x, card.y, card.width, card.height)
            needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-encryption.png")))
        }
    },

    // --call-out: open the first chat and call it.
    Timer {
        running: harness.callPersonOid !== "" && backend.signedIn && !callBackend.callState && !harness.outStarted
        interval: 4000
        onTriggered: {
            harness.outStarted = true
            rail.current = "chat"
            window.callInOneOnOne(harness.callPersonOid, "")
        }
    },

    Timer { id: cancelRingTimer; interval: 8000; onTriggered: callBackend.hangUp() },

    Timer {
        running: harness.editTest && backend.signedIn
        interval: 3000; repeat: true
        onTriggered: {
            const chats = chatBackend.chatsJson ? JSON.parse(chatBackend.chatsJson) : []
            if (!chatBackend.currentChatId && chats.length > 0) { chatBackend.selectChat(chats[0].id, chats[0].name); return }
            const msgs = chatBackend.messagesJson ? JSON.parse(chatBackend.messagesJson) : []
            const find = t => msgs.filter(m => m.mine && m.text.indexOf(t) >= 0).pop()
            if (harness.editStep === 0) { chatBackend.sendMessage("OST test 14: this will be edited"); harness.editStep = 1; return }
            if (harness.editStep === 1) { const m = find("OST test 14"); if (m) { chatBackend.editMessage(m.id, "OST test 14: edited from OST"); harness.editStep = 2 } return }
            if (harness.editStep === 2) { chatBackend.sendMessage("OST test 15: this will be deleted"); harness.editStep = 3; return }
            if (harness.editStep === 3) { const m = find("OST test 15"); if (m) { chatBackend.deleteMessage(m.id); harness.editStep = 4 } return }
            const edited = msgs.find(m => m.mine && m.edited && m.text.indexOf("edited from OST") >= 0)
            const deleted = msgs.find(m => m.mine && m.deleted)
            console.warn("EDIT-STATE", !!edited, !!deleted)
            if (edited && deleted) { window.contentItem.grabToImage(r => { r.saveToFile(window.shotPath); Qt.quit() }); stop() }
        }
    },

    Timer {
        running: harness.newChatTest && backend.signedIn
        interval: 3000; repeat: true
        onTriggered: {
            if (harness.newChatStep === 0) { window.composing = true; chatBackend.searchPeople("OST Test 2"); harness.newChatStep = 1; return }
            const people = chatBackend.peopleJson ? JSON.parse(chatBackend.peopleJson) : []
            if (harness.newChatStep === 1 && people.length > 0) {
                console.warn("PEOPLE", people.map(p => p.name + " <" + p.mail + ">").join(", "))
                const p = people.find(p => (p.mail || "").toLowerCase() === "ost-test2@scnetsolutions.com") || people[0]
                harness.newChatStep = 2
                window.contentItem.grabToImage(r => {
                    r.saveToFile(window.shotPath.replace(".png", "-picker.png"))
                    window.composing = false
                    chatBackend.openChatWith(p.id, p.name)
                })
                return
            }
            if (harness.newChatStep === 2 && chatBackend.messagesJson && chatBackend.messagesJson.length > 2) {
                console.warn("OPENED", chatBackend.currentChatId)
                window.contentItem.grabToImage(r => { r.saveToFile(window.shotPath); Qt.quit() })
                stop()
            }
        }
    },

    Timer { id: quitLater; interval: 2000; onTriggered: Qt.quit() },

    Timer {
        id: controlKeyTimer
        interval: 100; repeat: true
        onTriggered: {
            if (harness.controlKeys.length === 0) { stop(); return }
            const k = harness.controlKeys[0]
            harness.controlKeys = harness.controlKeys.slice(1)
            callBackend.controlKey(k[0], k[1], k[2], false)
        }
    },

    // --prejoin-narrow: resize the pre-join to 700, capture it and its
    // More audio options, then back to its width.
    Timer {
        id: narrowShot
        interval: 900; repeat: true
        property int phase: 0
        property int wide: 0
        onRunningChanged: if (running) phase = 0
        onTriggered: {
            const pj = needPreJoin()
            const grab = n => pj.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + n + ".png")))
            if (phase === 0) { wide = pj.width; pj.width = 700 }
            else if (phase === 1) { grab("narrow"); console.warn("JOIN narrow", pj.narrow, pj.narrowW, pj.compositeDevice) }
            else if (phase === 2) pj.narrowAudioMenuForTest(true)
            else if (phase === 3) grab("narrow-menu")
            else if (phase === 4) { pj.narrowAudioMenuForTest(false); pj.width = wide }
            else stop()
            phase++
        }
    },

    // --join-connecting's captures of the pre-join while it connects.
    Timer {
        id: connectingShot
        interval: 150; repeat: true
        onTriggered: {
            const pj = needPreJoin()
            const n = harness.connectingShots++
            console.warn("JOIN connecting", n, "visible", pj.visible, "connecting", pj.connecting, "state", callBackend.callState, "callWindow", window.prejoinConnecting)
            if (pj.visible) pj.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-connecting-" + n + ".png")))
            if (!pj.visible || n >= 40) stop()
        }
    },

    // The avatar's own video four times a second for 6 s after each
    // reaction (-self-<epoch ms>.png), only while the avatar is the camera.
    Timer {
        id: selfBurst
        interval: 250; repeat: true
        property double until: 0
        onTriggered: {
            if (Date.now() > until || !callBackend.avatarCamera()) { stop(); return }
            backend.saveVideoFrame("self", window.shotPath.replace(".png", "-self-" + Date.now() + ".png"))
        }
    },

    // --avatar-likes=<n>: n Likes 3 s apart from the call's step 33 (to see
    // which of them the avatar plays).
    Timer {
        id: likeLoop
        interval: 3000; repeat: true
        property int left: 0
        property int n: 0
        onTriggered: {
            if (left <= 0) { stop(); return }
            left--; n++
            needCallWindow().reactForTest("like")
            console.warn("AVATAR reacted like#" + n + " " + Date.now())
        }
    },

    // --app-bar-test[=<ops>]: the app bar and View more apps from your apps
    // (TASK-0238). Ops, comma separated, one every 4 s (each logged as an
    // APPBAR line with the bar's apps and their orders afterwards):
    // menus (every bar tile's and flyout row's menu), shot:<app> (that
    // tile's menu open, app-bar-<app>.png), flyout (View more apps open,
    // app-bar-flyout.png), pin:<app> / unpin:<app> / up:<app> / down:<app>
    // / uninstall:<app> (picked from the app's menu, Uninstall confirmed),
    // move:<app>:<order> (Teams' reorder to that order), storeunpin /
    // storepin, customize (Activity ▸ Customize app bar, app-bar-
    // customize.png), block:<app> / unblock:<app> (Block / Unblock bot
    // conversation), botchat:<app> (the bot's 1:1 chat and its state),
    // open:<app> / go:<key> / rail:<app> / search:<text> / height:<px> /
    // flyoutstate / clear / instore (below), tip:<app> (its tooltip, an APPBAR tip line and
    // app-bar-tip-<app>.png). <app> is the app's name as the bar or the flyout
    // shows it. Quits unless --app-bar-stay.
    // --app-bar-test's tip:<app>: 600 ms after showing it (past Fluent's
    // 250 ms delay), where the tooltip is and what is under it.
    Timer {
        id: tipCheck
        property var target: null
        property string key: ""
        interval: 600
        onTriggered: if (target) {
            const tip = target.tipForTest(), box = tip.background
            const p = box.mapToItem(window.contentItem, 0, 0), b = target.mapToItem(window.contentItem, 0, 0)
            // A popup sits in the window's overlay, above every pane, not
            // inside the bar (whose neighbours are drawn over it).
            let inOverlay = true
            for (let it = box; it; it = it.parent) if (it === rail) { inOverlay = false; break }
            console.warn("APPBAR tip", key, JSON.stringify({ text: tip.text, opened: tip.opened, x: p.x, y: p.y, w: box.width, h: box.height,
                gapFromBar: p.x - (rail.mapToItem(window.contentItem, 0, 0).x + rail.width), centreOffset: (p.y + box.height / 2) - (b.y + target.height / 2), inOverlay: inOverlay }))
            window.contentItem.grabToImage(g => g.saveToFile(window.shotPath.replace(".png", "-app-bar-tip-" + key + ".png")))
        }
    },

    Timer {
        id: pickerShot
        property var target: null
        property string key: ""
        interval: 2000
        onTriggered: if (target) {
            const p = target.tabPickerForTest()
            console.warn("APPBAR wplus picker", JSON.stringify({ opened: p.opened, apps: (p.store && p.store.installed ? p.store.installed.length : -1), pos: [p.x, p.y, p.width, p.height] }))
            target.contentItem.grabToImage(g => g.saveToFile(window.shotPath.replace(".png", "-app-window-" + key + "-picker.png")))
        }
    },

    // (The handoff screen captured once it has drawn.)
    Timer {
        id: handoffShot
        property bool done: false
        interval: 700
        onTriggered: { done = true; if (needCallWindow().handoff) needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-handoff.png"))) }
    },

    Timer {
        running: harness.reactTest && backend.signedIn
        interval: 3000; repeat: true
        onTriggered: {
            const chats = chatBackend.chatsJson ? JSON.parse(chatBackend.chatsJson) : []
            if (!chatBackend.currentChatId && chats.length > 0) { chatBackend.selectChat(chats[0].id, chats[0].name); return }
            const msgs = chatBackend.messagesJson ? JSON.parse(chatBackend.messagesJson) : []
            const target = msgs.filter(m => !m.mine && m.kind === "message").pop()
            if (!target) return
            const heart = (target.reactions || []).find(r => r.key === "heart" && r.mine)
            if (heart) {
                console.warn("REACT-SHOWN", target.text)
                window.contentItem.grabToImage(r => { r.saveToFile(window.shotPath); Qt.quit() })
                stop()
            } else if (!harness.reacted) {
                harness.reacted = true
                chatBackend.toggleReaction(target.id, "heart", true)
            }
        }
    },

    Timer {
        running: harness.typingTest && backend.signedIn
        interval: 2000; repeat: true
        onTriggered: {
            const chats = chatBackend.chatsJson ? JSON.parse(chatBackend.chatsJson) : []
            if (!chatBackend.currentChatId && chats.length > 0) { chatBackend.selectChat(chats[0].id, chats[0].name); return }
            if (harness.typingTicks++ < 6) { chatBackend.userTyping(); console.warn("TYPING-SENT") }
        }
    },

    Timer { id: sendTestQuit; interval: 45000; onTriggered: Qt.quit() },

    // The harness's script runners (HarnessScript.qml, harness builds
    // only, as this file is): what runs a --cal-page-steps or --loop-steps
    // run's script.
    Loader {
        id: harnessScript
        source: "HarnessScript.qml"
    },

    // (KeyTyper is com.ost.desktop's, which the Rust side registers and the
    // linter can't import: the disable comments on the key typers.)
    KeyTyper { id: draftTyper; parent: window.contentItem }, // qmllint disable import unresolved-type missing-property

    // --pointer-script="cmd;cmd;…" with --shots=<dir>: drive this window
    // with its own mouse events (nothing else on the screen is touched),
    // one command every 400 ms: hover:X,Y | click:X,Y (window
    // coordinates) | wait:MS | shot:NAME (NAME.png) | open:<chat id>.
    KeyTyper { id: pointerTyper; parent: window.contentItem; anchors.fill: parent }, // qmllint disable import unresolved-type missing-property

    Timer { id: bubbleShot; interval: 600; onTriggered: needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-bubble.png"))) },

    Timer { id: reactionShot; interval: 400; onTriggered: needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-their-reaction.png"))) },

    Timer {
        id: callTestTimer
        property string step
        interval: 4000
        onTriggered: {
            if (step === "ring") {
                // --accept-video: answer with video when it's offered.
                const answer = () => callBackend.acceptCall(Qt.application.arguments.indexOf("--accept-video") >= 0 && callBackend.callVideoOffered)
                // (A Teams Rooms console rings on its home screen: no toast
                // to capture, so it answers at once.)
                if (!(banners.callCardItem() || banners.contentItem).grabToImage(r => {
                    r.saveToFile(window.shotPath.replace(".png", "-toast.png"))
                    answer()
                })) answer()
            } else if (step === "talk" && harness.callPanes) {
                // --call-panes: open Chat, then People, capturing each.
                needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-call.png")))
                needCallWindow().side = "chat"; needCallWindow().openChat()
                step = "chat"; interval = 5000; restart()
            } else if (step === "chat") {
                needCallWindow().contentItem.grabToImage(r => {
                    r.saveToFile(window.shotPath.replace(".png", "-chatpane.png"))
                    needCallWindow().side = "people"
                    callTestTimer.step = "people"; callTestTimer.interval = 1500; callTestTimer.restart()
                })
            } else if (step === "people") {
                needCallWindow().contentItem.grabToImage(r => {
                    r.saveToFile(window.shotPath.replace(".png", "-people.png"))
                    callBackend.hangUp()
                    quitTimer.start()
                })
            } else if (step === "talk") {
                console.warn("CALL video frame shown", needCallWindow().remoteVideoShown, "can video", callBackend.callCanVideo, "camera", callBackend.callCameraOn)
                needCallWindow().contentItem.grabToImage(r => {
                    r.saveToFile(window.shotPath.replace(".png", "-call.png"))
                    if (!harness.remoteHangup) {
                        callBackend.hangUp()
                        quitTimer.start()
                    }
                })
            }
        }
    },

    Timer { id: quitTimer; interval: 3000; onTriggered: Qt.quit() },

    // --park-test: the parked view captured (`-parked.png`), then closed.
    Timer {
        id: parkedShot
        interval: 3000
        onTriggered: needCallWindow().contentItem.grabToImage(r => { r.saveToFile(window.shotPath.replace(".png", "-parked.png")); callBackend.hangUp() })
    },

    // --unpark: 25 s in the retrieved call, capture it and hang up.
    Timer {
        id: unparkHang
        interval: 25000
        onTriggered: needCallWindow().contentItem.grabToImage(r => { r.saveToFile(window.shotPath.replace(".png", "-unparked.png")); callBackend.hangUp() })
    },

    // In a test call, capture the stage once someone's shared screen shows.
    Connections {
        target: window.callWindow
        enabled: harness.callTest
        function onShareShownChanged() {
            console.warn("CALL share shown", needCallWindow().shareShown)
            if (needCallWindow().shareShown) shareShot.start()
        }
    },

    // --loop-test --loop-steps=<file>: a Page view (Loop, page only), run
    // through the steps in the file, to test the Page tab's insert row on
    // a scratch page of the test account's own.
    Loader {
        id: loopTest
        active: Qt.application.arguments.indexOf("--loop-test") >= 0 && backend.signedIn
        // (Over the window's content, as in Main.qml.)
        parent: window.contentItem
        z: 100
        anchors.fill: parent
        sourceComponent: WebApp { pageOnly: true; showHeader: false; home: "https://loop.cloud.microsoft/" }
    },

    Connections {
        target: callBackend
        enabled: harness.shareTest
        function onCallStateChanged() { if (callBackend.callState === "connected") shareStart.start() }
        function onCallSharingChanged() {
            console.warn("CALL sharing", callBackend.callSharing)
            if (callBackend.callSharing) shareStop.start()
        }
        function onCallCanShareChanged() { console.warn("CALL can share", callBackend.callCanShare) }
    },

    Timer { id: shareStart; interval: 5000; onTriggered: { console.warn("SHARE start, can share", callBackend.callCanShare); callBackend.toggleShare() } },

    Timer {
        id: shareStop; interval: 30000
        onTriggered: {
            needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-sharing.png")))
            console.warn("SHARE stop"); callBackend.toggleShare()
        }
    },

    Timer { id: shareShot; interval: 3000; onTriggered: needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-share.png"))) },

    // --tl-commands=<file> (TASK-0614 live checks of the timeline's jump
    // buttons; run with QML_XHR_ALLOW_FILE_READ=1): every second, run each
    // new line "<n> <command> [arg]" of the file: open <chat id> | scroll
    // <dy> | oldest | newest | ctrlj | click lastread|newest|new | show <id>
    // | nav | shot <name> | quit. Logs "TL" lines.
    Timer {
        running: harness.tlCommands !== ""
        interval: 1000; repeat: true
        property int done: 0
        onTriggered: {
            const x = new XMLHttpRequest()
            x.open("GET", "file://" + harness.tlCommands, false)
            try { x.send() } catch (e) { return }
            for (const line of String(x.responseText).split("\n")) {
                const f = line.trim().split(/\s+/)
                const n = parseInt(f[0])
                if (!(n > done)) continue
                done = n
                const cmd = f[1], arg = f.slice(2).join(" ")
                console.warn("TL run", n, cmd, arg)
                const l = conversation.listForTest()
                if (cmd === "open") { rail.current = "chat"; const c = chatList.chats.find(c => c.id === arg); chatBackend.selectChat(arg, c ? c.name : "") }
                else if (cmd === "scroll") l.contentY = l.contentY + Number(arg)
                else if (cmd === "oldest") l.positionViewAtEnd()
                else if (cmd === "newest") conversation.jumpToNewest()
                else if (cmd === "ctrlj") conversation.unreadNavigation()
                else if (cmd === "click") conversation.jumpButtonForTest(arg).clicked()
                else if (cmd === "show") conversation.showMessage(arg)
                else if (cmd === "nav") console.warn("TL nav", JSON.stringify(conversation.navForTest()))
                else if (cmd === "shot") window.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + arg + ".png")))
                else if (cmd === "quit") Qt.quit()
                // overlap <name> [json] | size <W>x<H> | view <app>
                else if (harness.overlapCommand(cmd, arg)) {}
                // TASK-0613: openchannel <team> / <channel>, card, header.
                else if (cmd === "openchannel") { const [tn, cn] = arg.split(" / "); const t = JSON.parse(chatBackend.teamsJson || "[]").find(t => t.name === tn); const c = t && (t.channels || []).find(c => c.name === cn); console.warn("TL channel", c ? c.id : "none"); if (c) { rail.current = "chat"; chatBackend.selectChat(c.id, c.name) } }
                else if (cmd === "chatflags") console.warn("TL chatflags", JSON.stringify(chatList.chats.filter(c => c.bot || c.alone || c.disabled || c.readOnly || c.messagingDisabled).map(c => ({ id: c.id, name: c.name, bot: !!c.bot, alone: !!c.alone, disabled: !!c.disabled, readOnly: !!c.readOnly }))))
                // TASK-0646: meetnow, rec <command> <lang>, captlang <code>,
                // mismatch, nsi, callshot <tag>, hangup.
                else if (cmd === "meetnow") callBackend.meetNow()
                else if (cmd === "rec") { var a = arg.split(" "); callBackend.recorderCommand(a[0], a[1] || "", false) }
                else if (cmd === "captlang") callBackend.setCaptionsLanguage(arg)
                else if (cmd === "mismatch") { var w = window.callWindow; console.warn("TL mismatch", callBackend.callLanguageMismatch, w ? JSON.stringify({ shown: w.mismatchShown, locale: w.mismatchLocale, transcribing: w.transcribing, role: w.myRole, lang: w.captionsLanguage }) : "no window") }
                else if (cmd === "nsi") { var w = window.callWindow; console.warn("TL nsi", callBackend.callNetworkStrength, w ? JSON.stringify(w.roster.map(p => [p.name, p.network])) : "no window") }
                else if (cmd === "callshot") { var w = window.callWindow; if (w) w.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + arg + ".png"))) }
                else if (cmd === "hangup") callBackend.hangUp()
                else if (cmd === "header") console.warn("TL header", JSON.stringify(conversation.headerForTest()))
                // chatmenu: the header's More chat options (opened, listed);
                // notify: its Manage notifications flyout; closemenu.
                else if (cmd === "chatmenu") { const m = conversation.chatMenuForTest(); m.open(); console.warn("TL chatmenu", JSON.stringify(m.items.map(i => i.separator ? "|" : i.label))) }
                else if (cmd === "notify") { const m = conversation.chatMenuForTest(); m.open(); conversation.showChatNotify(m.contentItem); const f = conversation.chatNotifyForTest(); console.warn("TL notify", f.x, f.width, f.current) }
                else if (cmd === "leaveask") { conversation.leaveAskForTest().open(); console.warn("TL leaveask") }
                else if (cmd === "closemenu") { conversation.chatMenuForTest().close(); if (conversation.leaveAskForTest().opened) conversation.leaveAskForTest().close() }
                else if (cmd === "card") { const c = conversation.channelCardForTest(); console.warn("TL card", JSON.stringify({ x: c.x, y: c.y, w: c.width, h: c.height, channel: c.channel, people: c.people, activity: c.activity, description: c.description })) }
                // TASK-0616's message states: delete <id> (Delete failed on
                // someone else's), react <id> <key> <0|1>, states <id>.
                else if (cmd === "delete") chatBackend.deleteMessage(arg)
                else if (cmd === "edit") { const a = arg.split(" "); chatBackend.editMessageWith(a[0], "<p>" + a.slice(1).join(" ") + "</p>", "", "[]", "{}") }
                else if (cmd === "react") { const a = arg.split(" "); chatBackend.toggleReaction(a[0], a[1], a[2] === "1") }
                else if (cmd === "states") { const m = (conversation.messages || []).find(m => m.id === arg) || {}; console.warn("TL states", JSON.stringify({ edited: m.edited, edit_time: m.edit_time, editedTip: conversation.editedTip(m), deleteFailed: conversation.deleteFailedIds[arg] === true, reactions: (m.reactions || []).map(r => ({ key: r.key, count: r.count, mine: r.mine })) })) }
                // whoreacted <id> <key>: the service's full list (TASK-0616).
                else if (cmd === "whoreacted") { const a = arg.split(" "); chatBackend.reactionUsersLoaded.connect((id, key, json) => console.warn("TL whoreacted", id, key, json)); chatBackend.loadReactionUsers(a[0], a[1]) }
                // hide <id> / showhistory: a hidden chat's Show hidden chat
                // history row, and its click (TASK-0616).
                else if (cmd === "hide") chatBackend.setChatHidden(arg, true)
                else if (cmd === "pin") { const a = arg.split(" "); chatBackend.setMessagePinned(a[0], a[1] === "1") }
                else if (cmd === "showhistory") { console.warn("TL showhistory", conversation.historyCut, conversation.chatHistoryHidden); conversation.showHiddenHistory() }
                else if (cmd === "rows") console.warn("TL rows", JSON.stringify(conversation.listRows.slice(-6).map(r => [r.kind, r.event ? r.event.kind : "", (r.text || "").slice(0, 40), r.event && r.event.people ? r.event.people.length : 0])))
                // TASK-0645: msgmenu <id> (right-click menu items), moreitems
                // <id>, transitems <id>, canedit <id>, msgapps.
                else if (cmd === "msgmenu" || cmd === "moreitems" || cmd === "transitems" || cmd === "canedit") {
                    const h = conversation.msgHostForTest(); const m = (conversation.messages || []).find(x => x.id === arg) || {}
                    const brief = it => it.separator ? "|" : [it.label || it.key, it.title || "", it.enabled === false ? "off" : ""].filter(x => x).join(" / ")
                    if (cmd === "msgmenu") console.warn("TL msgmenu", JSON.stringify(h.messageMenuItems(m, true, "chat").map(brief)))
                    else if (cmd === "moreitems") { const it = h.messageMenuItems(m, false, "chat").find(i => i.key === "more"); console.warn("TL moreitems", JSON.stringify(((it && it.more) || []).concat(h.appActionItems()).map(brief)), "enabled", it ? it.enabled : null) }
                    else if (cmd === "transitems") console.warn("TL transitems", JSON.stringify(h.translationItems(m).map(brief)))
                    else console.warn("TL canedit", h.canEdit(m), "forwardBlocked", h.forwardBlocked(m), "canReact", h.canReact, "member", conversation.userMember, conversation.chatMembers.length)
                }
                else if (cmd === "msgapps") console.warn("TL msgapps", JSON.stringify(conversation.msgHostForTest().messageApps.map(a => [a.name, (a.commands || []).map(c => c.title)])))
                else if (cmd === "callaria") { const out = []; const walk = it => { if (it.objectName === "callRow" && it.visible) out.push(it.Accessible.name); for (var c of it.children) walk(c) }; walk(conversation); console.warn("TL callaria", JSON.stringify(out)) }
                else if (cmd === "find") { const m = (conversation.messages || []).filter(m => (m.text || "").indexOf(arg) >= 0).pop(); console.warn("TL find", arg, m ? m.id : "none", m ? m.mine : "") }
                else console.warn("TL unknown", cmd)
            }
        }
    },

    Timer {
        running: harness.rcCommands !== ""
        interval: 1000; repeat: true
        onTriggered: {
            var state = callBackend.callState + " peer=" + callBackend.callPeer + " sharing=" + callBackend.callSharing + " held=" + callBackend.callHeld + " waiting=" + callBackend.callWaitingJson + " presenting=" + callBackend.callPresentingJson + " heldcall=" + callBackend.callHeldCallJson + " heldcalls=" + (callBackend.callHeldCallsJson ? JSON.parse(callBackend.callHeldCallsJson).map(h => h.name).join("|") : "") + " toasts=" + banners.onScreen.join(",") + " otherdevice=" + (callBackend.otherDeviceCallJson ? "yes" : "")
            if (state !== harness.rcLastState) { harness.rcLastState = state; console.warn("RC state", state) }
            const x = new XMLHttpRequest()
            x.open("GET", "file://" + harness.rcCommands, false)
            try { x.send() } catch (e) { return }
            for (const line of String(x.responseText).split("\n")) {
                const f = line.trim().split(/\s+/)
                const n = parseInt(f[0])
                if (!(n > harness.rcDone)) continue
                harness.rcDone = n
                console.warn("RC run", n, f[1], f.slice(2).join(" "))
                harness.rcRun(f[1], f.slice(2).join(" "))
            }
        }
    },

    Connections {
        target: harness.lobbyCameraArg ? callBackend : null
        function onCallStateChanged() {
            if (callBackend.callState === "lobby") harness.lobbyHeld = true
            else if (callBackend.callState === "connected" && harness.lobbyHeld && harness.lobbyCameraLogs === 0) {
                harness.lobbyCameraLogs = 1
                lobbyCameraDelay.interval = Math.max(1, parseInt(harness.lobbyCameraArg.split("=")[1] || "1"))
                console.warn("JOIN lobby-camera admitted; camera on in", lobbyCameraDelay.interval, "ms")
                lobbyCameraDelay.start()
            }
        }
    },

    Timer {
        id: lobbyCameraDelay
        onTriggered: { console.warn("JOIN lobby-camera toggling"); callBackend.toggleCamera() }
    },

    Timer {
        running: harness.lobbyCameraLogs > 0 && harness.lobbyCameraLogs <= 10
        interval: 1000; repeat: true
        onTriggered: {
            console.warn("JOIN lobby-camera", harness.lobbyCameraLogs, "camera", callBackend.callCameraOn, "status", JSON.stringify(backend.statusText))
            harness.lobbyCameraLogs++
        }
    },

    // --about-test: About OST after a real update check, then with an
    // update shown (set locally): ABOUT lines and pictures.
    // --link-preview-test[=<text>]: in the test group chat, type a link into
    // compose as keys (Teams' AutoLink on Space), log the preview (LINKPREVIEW)
    // and the card's place, capture it; with --link-preview-send, send it and
    // log the sent message's preview, then remove it from the sent message
    // with --link-preview-remove. Pictures in /tmp/act.
    KeyTyper { id: linkTyper; parent: window.contentItem }, // qmllint disable import unresolved-type missing-property

    // --reorder-test=<section name> --reorder-drag=<from>:<to> with
    // --shots=<dir>: a drag with the mouse, as a hand does it (a press on
    // row <from> of that section, moves, a release over row <to>, sent to
    // the window as mouse events, so the row's own drag handler runs);
    // REORDER lines with the order shown, then the one the server keeps.
    // Then it drags the row back the same way, unless --reorder-leave
    // (to look at Teams; the same run with <to>:<from> moves it back).
    KeyTyper { id: reorderTyper; parent: window.contentItem; x: 0; y: 0; width: 1; height: 1 }, // qmllint disable import unresolved-type missing-property

    // --everyone-test[=<chat>]: in a big group chat ("OST large chat test",
    // 54 people), type "@Everyone" as keys, log the picker, pick it with
    // Return and log and capture Teams' "# people will be notified" banner,
    // then clear compose. Pictures in /tmp/act.
    KeyTyper { id: everyoneTyper; parent: window.contentItem }, // qmllint disable import unresolved-type missing-property

    // --rooms-test: Teams' tenant rooms in Room audio (TASK-0161). Opens a
    // pre-join screen (Meet now, not joined, `--rooms-join=<channel id>`
    // to join one in that channel), picks Room audio and logs ROOMS lines
    // (Other Suggestions, Nearby and the Bluetooth hint) with the picker
    // open (/tmp/act/rooms-picker.png), searches "--rooms-query=<text>"
    // (default "OST") (/tmp/act/rooms-search.png), picks the first result
    // (/tmp/act/rooms-picked.png); with --rooms-join it joins, logs the
    // room being added (ROOM lines), stays --rooms-stay=<s> (default 40)
    // and leaves (--rooms-end: ends the meeting for everyone). --rooms-nearby
    // picks the Nearby room instead. --rooms-meeting=<minutes> (TASK-0226)
    // joins a scheduled meeting of yours instead of a Meet now: the
    // calendar event "OST TEST 226 room <hh:mm>" from now for that long,
    // with nobody invited; after leaving it waits --rooms-after=<s>
    // (default 30) and deletes the event.
    Timer {
        id: roomsTest
        readonly property bool on: Qt.application.arguments.indexOf("--rooms-test") >= 0
        readonly property string joinChannel: (Qt.application.arguments.find(a => a.startsWith("--rooms-join=")) || "").slice(13)
        readonly property string query: (Qt.application.arguments.find(a => a.startsWith("--rooms-query=")) || "--rooms-query=OST").slice(14)
        readonly property int stay: parseInt((Qt.application.arguments.find(a => a.startsWith("--rooms-stay=")) || "=40").split("=")[1])
        running: on && backend.signedIn
        interval: 2500; repeat: true
        property int step: 0
        property int joinedAt: -1
        readonly property int meetingMin: parseInt((Qt.application.arguments.find(a => a.startsWith("--rooms-meeting=")) || "=0").split("=")[1])
        readonly property int after: parseInt((Qt.application.arguments.find(a => a.startsWith("--rooms-after=")) || "=30").split("=")[1])
        property string subject: ""
        property var ev: null
        property int leftAt: -1
        function shot(n) { needPreJoin().contentItem.grabToImage(r => r.saveToFile("/tmp/act/rooms-" + n + ".png")) }
        onTriggered: {
            if (meetingMin > 0 && !ev) {
                const evs = calendarBackend.calendarJson ? JSON.parse(calendarBackend.calendarJson) : []
                if (!subject) {
                    subject = "OST TEST 226 room " + Qt.formatTime(new Date(), "hh:mm")
                    const s = new Date(); const e = new Date(s.getTime() + meetingMin * 60000)
                    backend.createEvent(subject, s.toISOString(), e.toISOString(), "", true)
                    console.warn("ROOM meeting", subject, "until", e.toISOString())
                    return
                }
                ev = evs.find(x => x.subject === subject && x.join_url) || null
                if (!ev) { if (step++ > 20) { console.warn("ROOM no meeting"); Qt.quit() } return }
                needPreJoin().openFor(ev.join_url, subject, ev.start_utc, ev.end_utc)
                step = 1
                return
            }
            const st = step++
            const log = () => console.warn("ROOMS", st, "suggested", JSON.stringify(needPreJoin().suggestedRooms), "nearby", JSON.stringify(needPreJoin().nearby), "query", JSON.stringify(needPreJoin().roomQuery), "searched", JSON.stringify(needPreJoin().searchedRooms), "room", JSON.stringify(needPreJoin().room), "canJoin", needPreJoin().canJoin)
            if (st === 0) needPreJoin().openMeetNow(joinChannel, "OST rooms test")
            else if (st === 1) needPreJoin().audio = "room"
            else if (st === 4) { log(); needPreJoin().roomPickerForTest() }
            else if (st === 5) shot("picker")
            else if (st === 6) needPreJoin().searchRooms(query)
            else if (st === 8) { log(); needPreJoin().roomPickerForTest() }
            else if (st === 9) shot("search")
            // --rooms-nearby: pick the room heard over Bluetooth (its
            // proximity code goes with the invitation).
            else if (st === 10) {
                const near = Qt.application.arguments.indexOf("--rooms-nearby") >= 0 ? (needPreJoin().nearby.rooms || [])[0] : null
                const r = near || needPreJoin().searchedRooms[0] || needPreJoin().suggestedRooms[0]
                if (r) needPreJoin().pickTenantRoom(r, !!near)
                log()
            }
            else if (st === 11) shot("picked")
            else if (st === 12 && !joinChannel && !ev) Qt.quit()
            else if (st === 12) { needPreJoin().close(); needPreJoin().join(false, false, false); interval = 4000 }
            else if (st > 12) {
                console.warn("ROOM call", callBackend.callState, "muted", callBackend.callMuted)
                if (callBackend.callState === "connected" && joinedAt < 0) joinedAt = st
                // --rooms-end: End meeting (for everyone, the room too).
                if (joinedAt >= 0 && (st - joinedAt) * 4 >= stay && callBackend.callState === "connected") {
                    const end = Qt.application.arguments.indexOf("--rooms-end") >= 0
                    console.warn("ROOM leaving", end ? "(end meeting)" : "")
                    if (end) callBackend.endMeeting(); else callBackend.hangUp()
                }
                if (joinedAt >= 0 && callBackend.callState !== "connected" && leftAt < 0) {
                    console.warn("ROOM left", callBackend.callState)
                    if (!ev) Qt.quit()
                    leftAt = st
                }
                if (ev && leftAt >= 0 && (st - leftAt) * 4 >= after) {
                    console.warn("ROOM deleting the meeting", subject)
                    backend.deleteEvent(ev.id)
                    ev = null; joinedAt = -1; leftAt = -1; step = 1000
                }
                if (st >= 1002) Qt.quit()
                if (st > 200 && st < 1000) Qt.quit()
            }
        }
    },

    Connections {
        target: callBackend
        enabled: roomsTest.on
        function onRoomAddResult(ok, text) { console.warn("ROOM added", ok, text) }
    },

    // --headset-test: Teams' headset call controls (TASK-0156). Opens
    // Settings ▸ Devices (picture /tmp/act/headset-devices.png), then keeps
    // logging HEADSET lines (the headset service's status, the call's
    // state and mute, the pre-join mic) every 2 s, so a script can press
    // the emulated headset's buttons and watch; it never answers, mutes or
    // hangs up by itself. `--headset-test=prejoin` opens a pre-join screen
    // (Meet now, not joined) for its mic. Quits 10 s after a call ends, or
    // after `--headset-stay=<s>` (default 600).
    Timer {
        id: headsetTest
        readonly property string mode: (Qt.application.arguments.find(a => a.startsWith("--headset-test")) || "").replace("--headset-test", "").replace("=", "")
        readonly property bool on: Qt.application.arguments.some(a => a.startsWith("--headset-test"))
        readonly property int stay: parseInt((Qt.application.arguments.find(a => a.startsWith("--headset-stay=")) || "=600").split("=")[1])
        running: on && backend.signedIn
        interval: 2000; repeat: true
        property int step: 0
        property int ended: -1
        property bool hadCall: false
        onTriggered: {
            const st = step++
            if (st === 0) { rail.current = "settings"; needSettings().pageForTest("devices") }
            else if (st === 2) window.contentItem.grabToImage(r => r.saveToFile("/tmp/act/headset-devices.png"))
            else if (st === 3 && mode === "prejoin") needPreJoin().openMeetNow("", "OST headset test")
            if (st === 0) console.warn("HEADSET me", backend.userMri)
            // --headset-transfer-at=<step>: Teams' transfer prompt, if it's
            // up then, captured and answered "Transfer controls";
            // --headset-take-at=<step>: Devices' "Transfer controls to this
            // app". Pictures go to <--headset-shots prefix>-….png.
            const shots = (Qt.application.arguments.find(a => a.startsWith("--headset-shots=")) || "=/tmp/act/headset").split("=")[1]
            const at = name => parseInt((Qt.application.arguments.find(a => a.startsWith(name + "=")) || "=-1").split("=")[1])
            if (st === at("--headset-transfer-at")) {
                console.warn("HEADSET-PROMPT", hidTransferDialog.visible ? "shown" : "not shown", JSON.stringify(hidTransferDialog.title), JSON.stringify(hidTransferDialog.body), JSON.stringify(hidTransferDialog.confirmText))
                if (hidTransferDialog.visible) window.contentItem.grabToImage(r => {
                    r.saveToFile(shots + "-prompt.png")
                    hidTransferDialog.close(); hidTransferDialog.confirmed()
                    console.warn("HEADSET-PROMPT answered Transfer controls")
                })
            }
            if (st === at("--headset-take-at")) {
                window.contentItem.grabToImage(r => {
                    r.saveToFile(shots + "-before-take.png")
                    console.warn("HEADSET-TAKE", needSettings().transferControlsForTest() ? "transferred" : "button disabled")
                })
            }
            if (st > 0 && st % 5 === 0) console.warn("HEADSET-BUTTON usable", needSettings().transferButtonUsableForTest())
            // --headset-mute-steps=<n>,<n>…: OST's own mute toggled at
            // those steps of a connected call (the headset follows it).
            const muteSteps = (Qt.application.arguments.find(a => a.startsWith("--headset-mute-steps=")) || "=").split("=")[1].split(",").filter(s => s !== "").map(Number)
            if (muteSteps.indexOf(st) >= 0 && callBackend.callState === "connected") { callBackend.toggleMute(); console.warn("HEADSET-APP-MUTE toggled") }
            if (st === at("--headset-transfer-at") + 3 || st === at("--headset-take-at") + 3) window.contentItem.grabToImage(r => r.saveToFile(shots + "-after-" + st + ".png"))
            console.warn("HEADSET", st, callBackend.headsetStatus(), "call", JSON.stringify(callBackend.callState), "muted", callBackend.callMuted, "held", callBackend.callHeld, "prejoin", (!!preJoin && preJoin.visible), "prejoinMic", needPreJoin().micOn)
            if (callBackend.callState !== "" && callBackend.callState !== "ended") hadCall = true
            if (hadCall && ended < 0 && (callBackend.callState === "ended" || callBackend.callState === "")) ended = st
            if ((ended >= 0 && st > ended + 5) || st * 2 > stay) { console.warn("HEADSET done"); Qt.quit() }
        }
    },

    Connections {
        target: callBackend
        enabled: headsetTest.on
        function onHeadsetTeamsButton(what) { console.warn("HEADSET-TEAMS-BUTTON", what, "rail", rail.current) }
    },

    Connections {
        target: callBackend
        enabled: headsetTest.on
        function onCallStateChanged() { console.warn("HEADSET-CALL", callBackend.callState, "muted", callBackend.callMuted) }
        function onCallMutedChanged() { console.warn("HEADSET-MUTE", callBackend.callMuted) }
    },

    Timer {
        id: liveBannerTimer
        property string chat
        property string message
        property string banner
        interval: 4000
        onTriggered: {
            const text = (Qt.application.arguments.find(a => a.startsWith("--notif-banner-live-test=")) || "").slice(25) || "OST quick reply"
            chatBackend.bannerReact(chat, message, "heart")
            chatBackend.bannerReply(chat, text)
            banners.dismiss(banner)
            console.warn("BANNER-LIVE answered", chat, message)
        }
    },

    // --content-camera-test[=whiteboard|document|video] (TASK-0214):
    // Teams' Content from camera setup dialog over the main window, no
    // call: its info (Don't show again left alone), Got it, the preview
    // while it looks for the board ("Looking for a whiteboard"), once the
    // edges are found (the processed frame saved), Overlay presenter off
    // and on, Rotate (and three more back), Scan Again, Detect edges off,
    // then closed. Run with OST_CAMERA_DEVICE=<test camera>. CCAM lines;
    // pictures -ccam-*.png. --content-camera-fail: wait for the 11 s
    // "Couldn't detect edges" path instead (a camera without a board).
    Loader {
        id: ccamTest
        parent: window.contentItem
        active: Qt.application.arguments.some(a => a.startsWith("--content-camera-test"))
        sourceComponent: Component { ContentCameraDialog { } }
    },

    Timer {
        id: holdTest
        interval: 3000; repeat: true
        property int step: 0
        onTriggered: {
            const cap = tag => needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + tag + ".png")))
            // --hold-newcontrols: the new meeting controls' bar (TASK-0622),
            // its controls logged before and while held.
            const nmc = Qt.application.arguments.indexOf("--hold-newcontrols") >= 0
            if (step === 0 && nmc) needCallWindow().newControls = true
            if (step === 0) { console.warn("HOLD bar", JSON.stringify(needCallWindow().barDumpForTest())); cap("before") }
            else if (step === 1) { console.warn("HOLD can dtmf", callBackend.callCanDtmf); callBackend.toggleHold() }
            else if (step === 2) { console.warn("HOLD held", callBackend.callHeld, backend.statusText); console.warn("HOLD bar held", JSON.stringify(needCallWindow().barDumpForTest())); cap("held") }
            else if (step === 7) { callBackend.toggleHold() }
            else if (step === 8) { console.warn("HOLD resumed", !callBackend.callHeld, backend.statusText) }
            else if (step === 9) { needCallWindow().dialPadForTest(); needCallWindow().pressForTest("123#") }
            else if (step === 10) { cap("dialpad"); needCallWindow().closeDialPadForTest(); console.warn("HOLD tones sent") }
            step++
        }
    },

    Connections {
        target: callBackend
        enabled: harness.inviteQuery.length > 0
        function onCallStateChanged() {
            console.warn("INVITE state", callBackend.callState)
            if (callBackend.callState === "connected" && inviteTimer.step === 0) inviteTimer.start()
            if (callBackend.callState === "ended") quitTimer.start()
        }
        function onCallInvitesJsonChanged() { console.warn("INVITE invites", callBackend.callInvitesJson) }
        function onCallGroupChanged() { console.warn("INVITE group", callBackend.callGroup, "meeting", callBackend.callMeeting, "thread", callBackend.callThreadId, "peer", callBackend.callPeer) }
        function onCallRosterJsonChanged() {
            try { console.warn("INVITE roster", JSON.stringify(JSON.parse(callBackend.callRosterJson).map(p => p.name + (p.active === false ? "(gone)" : "")))) } catch (e) {}
        }
    },

    Timer {
        id: inviteTimer
        interval: 4000
        repeat: true
        property int step: 0
        onTriggered: {
            const cap = tag => needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + tag + ".png")))
            step++
            if (step === 1) { needCallWindow().side = "people"; cap("people") }
            else if (step === 2) { needCallWindow().inviteTypeForTest(harness.inviteQuery) }
            else if (step === 3) {
                console.warn("INVITE options", JSON.stringify(needCallWindow().inviteOptionsForTest()))
                console.warn("INVITE rows", JSON.stringify(needCallWindow().inviteRowsForTest()), "placeholder", needCallWindow().invitePlaceholderForTest(), "peer", callBackend.callPeerId, "thread", callBackend.callThreadId)
                cap("picker")
                // --invite-probe=<a>|<b>|…: the number row each text gives
                // (TASK-0347), logged and not picked; then <name> again.
                const probe = Qt.application.arguments.find(a => a.startsWith("--invite-probe="))
                if (probe) {
                    for (const t of decodeURIComponent(probe.slice(15)).split("|")) {
                        needCallWindow().inviteTypeForTest(t)
                        console.warn("INVITE probe", JSON.stringify(t), JSON.stringify(needCallWindow().inviteRowsForTest()[0] || ""))
                    }
                    needCallWindow().inviteTypeForTest(harness.inviteQuery)
                }
            }
            else if (step === 4) {
                // --invite-all: everyone suggested, picked at once;
                // --invite-first: the first suggestion (a number's row).
                const i = Qt.application.arguments.indexOf("--invite-first") >= 0 ? 0 : needCallWindow().inviteOptionsForTest().indexOf(harness.inviteQuery)
                if (Qt.application.arguments.indexOf("--invite-all") >= 0) needCallWindow().invitePickAllForTest()
                else if (i >= 0) needCallWindow().invitePickForTest(i)
                else console.warn("INVITE no exact match")
            }
            // Captures while they're rung and after; then hang up
            // (--invite-stay: stay until the call ends).
            else if (step <= 16) cap("ring" + (step - 4))
            else { stop(); if (Qt.application.arguments.indexOf("--invite-stay") < 0) callBackend.hangUp() }
        }
    },

    Timer {
        id: callNumberTimer
        running: harness.callNumber.length > 0 && backend.signedIn
        interval: 4000
        repeat: true
        property int step: 0
        property int connectedAt: 0
        onTriggered: {
            step++
            if (step === 1) { console.warn("DIALNUM dialing"); callBackend.callPhoneNumber(harness.callNumber); return }
            console.warn("DIALNUM state", callBackend.callState, callBackend.callPeer, callBackend.callPeerId, backend.statusText, callBackend.callEndReason)
            if (callBackend.callState === "connected" && !connectedAt) connectedAt = step
            if ((connectedAt && step - connectedAt >= 5) || step >= 16) { stop(); console.warn("DIALNUM hang up"); callBackend.hangUp(); quitTimer.start() }
            else if (step > 2 && (callBackend.callState === "ended" || !callBackend.callState)) { stop(); console.warn("DIALNUM ended", callBackend.callEndReason); quitTimer.start() }
        }
    },

    Connections {
        target: backend
        enabled: harness.transferTarget.length > 0
        function onStatusTextChanged() { console.warn("XFER status", backend.statusText) }
    },

    Connections {
        target: callBackend
        enabled: harness.transferTarget.length > 0
        function onCallStateChanged() {
            console.warn("XFER state", callBackend.callState)
            if (callBackend.callState === "connected") xferTimer.start()
            if (callBackend.callState === "ended") quitTimer.start()
        }
    },

    Timer {
        id: xferTimer
        interval: 5000
        property int step: 0
        onTriggered: {
            const cap = tag => needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + tag + ".png")))
            if (!harness.consultFirst) { cap("before"); callBackend.transferCall(harness.transferTarget); return }
            if (step === 0) { needCallWindow().consultForTest(harness.transferTarget, "OST Test 1"); step = 1; restart() }
            else if (step === 1) { console.warn("XFER consulting", !!needCallWindow().consulting, "held", callBackend.callHeld, "chat", chatBackend.currentChatName); cap("consult"); step = 2; restart() }
            else if (step === 2) { needCallWindow().transferFromConsultForTest() }
        }
    },

    Connections {
        target: backend
        enabled: Qt.application.arguments.some(a => /^--events-test=(invite|uninvite)$/.test(a))
        function onEventsReply(id, json) { if (id.indexOf("uninvite") === 0) console.warn("EVENTS reply", id, json.slice(0, 300)) }
    },

    Connections {
        target: chatBackend
        enabled: harness.typingTest
        function onTypingTextChanged() {
            if (!chatBackend.typingText) return
            console.warn("TYPING-SHOWN", chatBackend.typingText)
            window.contentItem.grabToImage(r => { r.saveToFile(window.shotPath); Qt.quit() })
        }
    },

    Timer {
        id: deleteFailedLater; interval: 4000
        onTriggered: { console.warn("SEND-TEST deleting", harness.sendTestCmid); chatBackend.deleteFailedMessage(harness.sendTestCmid) }
    },

    /// --add-meeting-app's tab: the tabs before it, then its id.
    QtObject { id: appTab; property var before: []; property string id: "" },

    TextInput { id: clipProbe; parent: window.contentItem; visible: false },

    Connections {
        target: chatBackend
        enabled: harness.typingWatch.length > 0
        function onTypingTextChanged() {
            const n = harness.typingShots++
            console.warn("TYPING-WATCH", n, new Date().toISOString(), JSON.stringify(chatBackend.typingText))
            window.contentItem.grabToImage(r => r.saveToFile(harness.typingWatch + "/typing-" + n + ".png"))
        }
    }
    ]
}
