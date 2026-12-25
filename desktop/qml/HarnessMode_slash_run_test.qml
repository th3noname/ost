// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --slash-run-test
//
// A test-harness mode (TASK-0866), moved out of HarnessTimers.qml. Only
// test-harness builds have it (desktop/build.rs). HarnessTimers.qml makes
// it when the run has one of the flags above ("always": in every harness
// run), in its own context: harness.<name>, HarnessTimers.qml's ids and
// Main.qml's (window, backend, ...) are in scope here as they were there.
// tools/harness/harness_modes.py check keeps that line in step with the
// blocks' own running conditions.

import QtQuick
// The names this file reads unqualified are HarnessTimers.qml's and
// Main.qml's (its context), which the linter can't see from here:
// qmllint disable unqualified
QtObject {
    property list<QtObject> timers: [

    // --slash-run-test (TASK-0632): Teams' commands as they run: /goto
    // enters go-to mode; /busy and /available reach the presence service
    // (the status pushed back), then Reset status. SLASHRUN lines.
    // --slash-run-test=full also runs /away, /dnd, /brb and /offline the
    // same way, then /chat and /call with the person --slash-to=<name>
    // (default "OST Test 3", a test account): /chat picks them from the
    // box's people as typed and sends one test message (then deletes it from
    // their chat), /call rings them and hangs up once it rings (at most
    // 20 s). It ends with Reset status, read back. --slash-run-test=reset
    // only resets the status and reads it back.
    Timer {
        id: slashRun
        running: Qt.application.arguments.some(a => a.startsWith("--slash-run-test")) && backend.signedIn && backend.userMail.length > 0
        interval: 1000; repeat: true
        property int step: 0
        property int at: 0
        property int waited: 0
        property string sent: ""
        function find(item, name) {
            if (!item) return null
            if (item.objectName === name) return item
            var kids = item.children || []
            for (var i = 0; i < kids.length; i++) { var f = find(kids[i], name); if (f) return f }
            return null
        }
        readonly property bool reset: Qt.application.arguments.indexOf("--slash-run-test=reset") >= 0
        readonly property bool full: Qt.application.arguments.indexOf("--slash-run-test=full") >= 0
        readonly property string to: (Qt.application.arguments.find(function (a) { return a.startsWith("--slash-to=") }) || "--slash-to=OST Test 3").slice(11)
        onTriggered: {
            var t = slashRun
            var st = step++
            var log = function () { console.warn("SLASHRUN", Array.prototype.slice.call(arguments).map(function (x) { return typeof x === "string" ? x : JSON.stringify(x) }).join(" ")) }
            var cmd = function (name) { return titleBar.slashBuiltins.find(function (c) { return c.name === name }) }
            // (Every 2 s as before, for the first part.)
            if (st % 2 && st < 26 && !t.reset) return
            var s2 = st / 2
            // =reset: only Reset status, read back (a slot's cleanup).
            if (t.reset) { if (st === 0) backend.setMyStatus("Reset"); else if (st === 6) { log("reset", titleBar.presence); log("done"); Qt.quit() } return }
            if (s2 === 0) { if (t.full) window.requestActivate(); titleBar.showCommands(); log("commands", titleBar.slashMatches.map(function (m) { return m.name || m.title || "" })) }
            else if (s2 === 1) titleBar.runSlash(cmd("goto"))
            else if (s2 === 2) { log("goto", titleBar.gotoOn); titleBar.leaveGoto() }
            else if (s2 === 3) { log("before", titleBar.presence); titleBar.runSlash(cmd("busy")) }
            else if (s2 === 6) { log("busy", titleBar.presence, "line", titleBar.slashDone); titleBar.leaveSlash() }
            else if (s2 === 7) titleBar.runSlash(cmd("available"))
            else if (s2 === 10) { log("available", titleBar.presence, "line", titleBar.slashDone); titleBar.leaveSlash(); if (!t.full) backend.setMyStatus("Reset") }
            else if (s2 === 13 && !t.full) { log("reset", titleBar.presence); log("done"); Qt.quit() }
            if (!t.full || st < 26) return
            // full: one status command every 3 s from step 26.
            var statuses = ["away", "dnd", "brb", "offline"]
            var k = st - 26
            if (k < statuses.length * 3) {
                var c = statuses[Math.floor(k / 3)]
                if (k % 3 === 0) titleBar.runSlash(cmd(c))
                else if (k % 3 === 2) { log(c, titleBar.presence, "line", titleBar.slashDone); titleBar.leaveSlash() }
                return
            }
            k -= statuses.length * 3
            // /chat: the person as typed (typeSearch: as typing does, it starts
            // the people search; setting the text alone doesn't), then the message.
            if (t.at === 0 && k === 0) { titleBar.runSlash(cmd("chat")); return }
            if (t.at === 0 && k === 1) { var f1 = t.find(titleBar, "searchField"); log("chat cmd", titleBar.slashCmd, "field", !!f1); titleBar.typeSearch(t.to); return }
            if (t.at === 0 && k >= 2) {
                var p = titleBar.slashPeople.find(function (x) { return (x.plain_name || x.name) === t.to })
                if (!p && t.waited++ < 8) return
                log("chat people", titleBar.slashPeople.map(function (x) { return x.plain_name || x.name }))
                if (!p) { log("chat no person"); t.at = 3; t.waited = 0; return }
                titleBar.pickSlashPerson(p)
                t.sent = "OST slash check " + new Date().toISOString() + " (test, deleted next)"
                var f2 = t.find(titleBar, "slashMessage"); if (f2) f2.text = t.sent
                titleBar.sendSlashMessage()
                log("chat sent", p.mri, "cmd after", titleBar.slashCmd)
                t.at = 1; t.waited = 0; return
            }
            if (t.at === 1) {
                // Its chat's row shows the message; open it, delete ours.
                var row = chatList.chats.find(function (c) { return c.name === t.to })
                if (!row && t.waited++ < 10) return
                log("chat row", row ? { id: row.id, preview: (row.preview || row.last_message || "").slice(0, 80) } : null)
                if (row) chatBackend.selectChat(row.id, row.name)
                t.at = 2; t.waited = 0; return
            }
            if (t.at === 2) {
                var mine = conversation.messages.filter(function (m) { return m.mine && !m.deleted && (m.text || "").indexOf(t.sent) >= 0 })
                if (!mine.length && t.waited++ < 12) return
                log("chat landed", mine.length, mine.map(function (m) { return m.id }))
                mine.forEach(function (m) { chatBackend.deleteMessage(String(m.id)) })
                t.at = 3; t.waited = 0; return
            }
            // /call: the same person, rung, then hung up.
            if (t.at === 3) { titleBar.runSlash(cmd("call")); t.at = 4; return }
            if (t.at === 4) { titleBar.typeSearch(t.to); t.at = 5; return }
            if (t.at === 5) {
                var q = titleBar.slashPeople.find(function (x) { return (x.plain_name || x.name) === t.to })
                if (!q && t.waited++ < 8) return
                if (!q) { log("call no person"); t.at = 7; t.waited = 0; return }
                titleBar.pickSlashPerson(q)
                log("call started", q.mri)
                t.at = 6; t.waited = 0; return
            }
            if (t.at === 6) {
                // (Up to 5 s for the call to start, then up to 8 s of
                // ringing; hung up then, or as soon as it connects.)
                var cs = callBackend.callState
                log("call state", cs)
                t.waited++
                if (cs === "" && t.waited < 5) return
                if (cs !== "" && cs !== "connected" && cs !== "ended" && t.waited < 13) return
                if (cs !== "" && cs !== "ended") callBackend.hangUp()
                log("call hung up from", cs)
                t.at = 7; t.waited = 0; return
            }
            if (t.at === 7) { backend.setMyStatus("Reset"); t.at = 8; return }
            if (t.at === 8) { if (t.waited++ < 4) return; log("reset", titleBar.presence, "call", callBackend.callState); log("done"); Qt.quit() }
        }
    }
    ]
}
