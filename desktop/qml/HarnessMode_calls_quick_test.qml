// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --calls-quick-test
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

    // --calls-quick-test=<person> (TASK-0355): with that person's 1:1 chat
    // already open, Send a quick message from their call's Details goes
    // into it at once (logs CALLS quick ...).
    Timer {
        readonly property string who: (Qt.application.arguments.find(a => a.startsWith("--calls-quick-test=")) || "").slice(19)
        running: who.length > 0 && backend.signedIn && chatList.chats.length > 1
        interval: 3000; repeat: true
        property int step: 0
        onTriggered: {
            const c = chatList.chats.find(x => x.name === who && !!x.peerMri)
            if (step === 0) { if (!c) { console.warn("CALLS quick no chat", who); Qt.quit(); return } chatBackend.selectChat(c.id, c.name) }
            else if (step === 1) {
                console.warn("CALLS quick open", chatBackend.currentChatId === c.id)
                // A draft in the chat's compose box stays put.
                conversation.composeForTest().clear(); conversation.composeForTest().insertText("OST TASK-0355 draft kept")
                rail.current = "calls"
            }
            else if (step === 2) {
                const i = needCalls().findForTest("^" + who + " \\| (Incoming|Outgoing)$")
                needCalls().detailsForTest(i)
                needCalls().setQuickForTest("OST TASK-0355 quick message check " + new Date().toISOString())
                needCalls().sendQuickForTest()
                console.warn("CALLS quick sent from row", i, "now on", rail.current, chatBackend.currentChatId === c.id)
            }
            else if (step === 4) {
                console.warn("CALLS quick pending left", JSON.stringify(cardQuickSender.sending), "rail", rail.current, "draft", JSON.stringify(conversation.composeForTest().plainText()))
                conversation.composeForTest().clear(); chatBackend.setDraft(c.id, "")
                Qt.quit()
            }
            step++
        }
    }
    ]
}
