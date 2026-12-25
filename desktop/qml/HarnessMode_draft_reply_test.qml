// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --draft-reply-test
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

    // --draft-reply-test[=<channel>] (TASK-1014): a reply's draft in an OST
    // Test Team channel (default "OST threads test"; its first thread, or a
    // posts channel's first post) as a message with files that
    // couldn't go leaves it, from another chat: what Drafts shows for it
    // (its name, under Channels), then the row opened as a click does: its
    // channel, its thread and the text in the thread's box. Logs DRAFTREPLY
    // lines and dr-*.png shots; nothing is sent, the draft is cleared.
    Timer {
        readonly property var args: Qt.application.arguments
        readonly property string want: (args.find(a => a.startsWith("--draft-reply-test")) || "").replace(/^--draft-reply-test=?/, "") || "OST threads test"
        running: args.some(a => a.startsWith("--draft-reply-test")) && backend.signedIn && chatList.chats.length > 1
        interval: 2000; repeat: true
        property int step: 0
        property var channel: null
        property string key: ""
        readonly property string text: "OST draft reply test, not sent (TASK-1014)"
        onTriggered: {
            const dir = (args.find(a => a.startsWith("--shots=")) || "--shots=/tmp/draftreply").slice(8) + "/"
            const shot = tag => window.contentItem.grabToImage(r => r.saveToFile(dir + "dr-" + tag + ".png"))
            const log = (tag, x) => console.warn("DRAFTREPLY", tag, JSON.stringify(x))
            const row = () => (chatBackend.draftsJson ? JSON.parse(chatBackend.draftsJson) : []).find(d => d.id === key) || null
            if (step === 0) {
                const t = JSON.parse(chatBackend.teamsJson || "[]").find(t => t.name === "OST Test Team")
                channel = t ? (t.channels || []).find(c => c.name === want) || null : null
                if (!channel) return
                rail.current = "chat"; chatBackend.selectChat(channel.id, channel.name)
            } else if (step === 4) {
                const root = conversation.threadsLayout ? conversation.threadStarters(conversation.messages)[0]
                    : conversation.messages.filter(m => m.kind === "message" && !m.event).slice(-1)[0]
                if (!root) { log("no thread", channel.id); Qt.quit(); return }
                key = channel.id + ";messageid=" + root.id
                log("layout", conversation.channelLayout)
                chatBackend.setDraft(key, text)
                const other = chatList.chats.find(c => !c.id.endsWith("@thread.tacv2"))
                chatBackend.selectChat(other.id, other.name)
            } else if (step === 6) {
                chatList.openDrafts()
            } else if (step === 7) {
                log("row", row())
                draftsView.chip = "channels"
            } else if (step === 8) {
                log("under channels", draftsView.shown.some(d => d.id === key))
                shot("drafts")
                draftsView.chip = ""
            } else if (step === 9) {
                const r = row()
                draftsView.openDraft(r.id, r.name)
            } else if (step === 14) {
                const box = threadsPane.thread, post = conversation.postViewForTest()
                log("opened", { chat: chatBackend.currentChatId === channel.id, drafts: chatList.draftsOpen, pane: threadsPane.shown, thread: threadsPane.threadKey === key,
                                box: box ? box.composeText() : null, postView: post ? post.threadKey === key : false,
                                postBox: post ? post.composeForTest().plainText() : null, kept: !!chatBackend.draftJson(key), mainBox: conversation.composeText() })
                shot("opened")
            } else if (step === 15) {
                if (threadsPane.thread) threadsPane.thread.setComposeText("")
                const post = conversation.postViewForTest()
                if (post) post.composeForTest().clear()
                chatBackend.setDraft(key, "")
            } else if (step === 17) {
                log("cleared", row())
                Qt.quit()
            }
            step++
        }
    }
    ]
}
