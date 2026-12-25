// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --outer-win-test
//
// A test-harness mode (TASK-0866). Only test-harness builds have it
// (desktop/build.rs). HarnessTimers.qml makes it when the run has one of
// the flags above, in its own context: harness.<name>, HarnessTimers.qml's
// ids and Main.qml's (window, backend, ...) are in scope here.
// tools/harness/harness_modes.py check keeps that line in step with the
// blocks' own running conditions.

import QtQuick
// The names this file reads unqualified are HarnessTimers.qml's and
// Main.qml's (its context), which the linter can't see from here:
// qmllint disable unqualified
QtObject {
    property list<QtObject> timers: [

    // --outer-win-test (TASK-0972, no account needed): a channel reply's
    // edit box (PostThread.qml's editComponent, made in an unbound Component
    // under the view's id win) reads its own view's channel and team, not
    // Main's window. The call window's chat pane and the lobby's chat pane
    // (CallWindow and PreJoin are Bound) are logged too, as controls.
    // Logs OUTERWIN chat / lobby / edit, then quits.
    Timer {
        running: Qt.application.arguments.indexOf("--outer-win-test") >= 0
        interval: 1500; repeat: true
        property int step: 0
        property var post: null
        function find(item, test) {
            if (!item) return null
            if (test(item)) return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; i++) { const f = find(kids[i], test); if (f) return f }
            return null
        }
        onTriggered: {
            if (step === 0) {
                // The call window's chat pane (CallWindow.qml's chatPaneLoader).
                const w = needCallWindow()
                w.chatPaneMessages = [{ id: "ow1", kind: "message", text: "OST TASK-0972 pane check", sender: "OST Test 2", mine: false }]
                w.chatPaneIsGroup = true
                w.side = "chat"
            } else if (step === 1) {
                const w = needCallWindow()
                const c = find(w.contentItem, x => x.pane === true && x.paneLoop === true && x.chatId !== undefined)
                console.warn("OUTERWIN chat made", !!c, "messages", c ? JSON.stringify((c.messages || []).map(m => m.id)) : "-",
                    "isGroup", c ? c.isGroup : "-", "pane title", c ? c.paneTitle : "-")
                // The lobby's chat pane (PreJoin.qml).
                const p = needPreJoin()
                p.lobby = true
                p.lobbyPaneOpen = true
            } else if (step === 2) {
                const p = needPreJoin()
                const c = find(p.contentItem || p, x => x.readOnly === true && x.noAvatars === true && x.chatId !== undefined)
                console.warn("OUTERWIN lobby made", !!c, "messages", c ? JSON.stringify(c.messages) : "-", "own", c ? JSON.stringify(p.lobbyMessages) : "-")
                p.lobbyPaneOpen = false
                p.lobby = false
                // A channel reply's edit box (PostThread.qml's editComponent).
                post = Qt.createComponent("PostThread.qml").createObject(window.contentItem, {
                    width: 800, height: 600, channelId: "19:outerwin@thread.tacv2", rootId: "1",
                    channelName: "OST harness channel", teamId: "outerwin-team", teamName: "OST harness team",
                    threadForTest: [
                        { id: "1", kind: "message", text: "OST TASK-0972 post", sender: "OST Test 2", mine: false, time: "2026-12-22T05:00:00Z" },
                        { id: "2", kind: "message", text: "OST TASK-0972 reply", sender: "Me", mine: true, time: "2026-12-22T05:01:00Z" }
                    ]
                })
                if (post) post.hostForTest().editingId = "2"
            } else if (step === 3) {
                const b = post ? find(post, x => x.editing === true && x.editTeamId !== undefined) : null
                console.warn("OUTERWIN edit made", !!b, "chatId", b ? b.chatId : "-", "chatTitle", b ? b.chatTitle : "-",
                    "team", b ? b.editTeamId : "-", b ? b.editTeamName : "-")
                if (post) post.destroy()
                Qt.quit()
            }
            step++
        }
    }
    ]
}
