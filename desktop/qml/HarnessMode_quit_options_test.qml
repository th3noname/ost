// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --quit-options-test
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

    // --quit-options-test=<phase> (TASK-0997, no account needed): a quote,
    // Urgent and a schedule set in the chat that's open are kept when OST
    // quits right after (within the first second), with the chat still
    // open; cleared there, they stay cleared. Run the phases in order in
    // the same home: set (A gets a draft, then its options, quit at once;
    // set-later: quit 3 s after),
    // kept (A's box has them: then they're cleared, quit at once), cleared
    // (A's box has none; A's draft removed). Logs QUITOPT <phase> <state>
    // and QUITOPT verdict {ok, fails}.
    Timer {
        readonly property string phase: {
            const arg = Qt.application.arguments.find(x => x.startsWith("--quit-options-test="))
            return arg ? arg.split("=")[1] : ""
        }
        running: Qt.application.arguments.some(a => a.startsWith("--quit-options-test=")) && phase !== ""
        interval: 1000; repeat: true
        property int step: 0
        readonly property string a: "19:ost-quitopt-a@thread.v2"
        readonly property var quote: ({ message_id: "1797900000019", sender_mri: "8:orgid:00000000-0000-0000-0000-0000000009a1", sender_name: "OST Test 2", preview: "quoted in A" })
        // A week ahead, on a whole minute (as the box's picker sets it).
        readonly property real at: Math.floor((Date.now() + 7 * 86400000) / 60000) * 60000
        function state(conv) {
            const c = conv.composeForTest()
            return { text: c.plainText(), quote: conv.quoting ? conv.quoting.preview : null, importance: c.importance, scheduleAt: c.scheduleAt }
        }
        onTriggered: {
            const c = conversation.composeForTest()
            if (step === 0) {
                if (phase === "set" || phase === "set-later") chatBackend.saveDraft(a, "A's message", "", "[]")
                chatBackend.selectChat(a, "A")
            } else if (step === 1) {
                const s = state(conversation)
                console.warn("QUITOPT", phase, JSON.stringify(s))
                const fails = []
                if (phase === "set" || phase === "set-later") {
                    if (s.text !== "A's message") fails.push("A's draft not in its box")
                    // Set in the open chat, and OST quits at once.
                    conversation.quoting = quote; c.importance = "urgent"; c.scheduleAt = at
                } else if (phase === "kept") {
                    if (s.quote !== "quoted in A") fails.push("quote lost at quit")
                    if (s.importance !== "urgent") fails.push("Urgent lost at quit")
                    if (!(s.scheduleAt > Date.now())) fails.push("schedule lost at quit")
                    conversation.quoting = null; c.importance = ""; c.scheduleAt = 0
                } else if (phase === "cleared") {
                    if (s.quote !== null || s.importance !== "" || s.scheduleAt > 0) fails.push("a cleared option came back")
                    chatBackend.setDraft(a, "")
                }
                console.warn("QUITOPT verdict", JSON.stringify({ ok: fails.length === 0, fails: fails }))
                // (set-later: OST quits a few seconds after, the chat still open.)
                if (phase !== "set-later") Qt.quit()
            } else if (step === 4) Qt.quit()
            step++
        }
    }
    ]
}
