// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --external-start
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
    id: root
    /// The window's theme, typed: read it as root.th.<token> (TASK-0666).
    readonly property Theme th: theme
    property list<QtObject> timers: [

    // --external-start=<8:live: MRI> --external-start-name=<name>
    // --external-start-text=<text> with --shots=<dir>: start the 1:1 chat
    // with someone on Teams free the way the new chat form does once it has
    // found them (startExternalChat, the first message sent into the chat
    // made; EXTSTART lines, external-start.png), then quits.
    Timer {
        running: Qt.application.arguments.some(a => a.startsWith("--external-start=")) && backend.signedIn && chatList.chats.length > 1
        interval: 2500; repeat: true
        property int step: 0
        onTriggered: {
            const arg = k => (Qt.application.arguments.find(a => a.startsWith(k + "=")) || "").slice(k.length + 1)
            const log = (...a) => console.warn("EXTSTART", ...a.map(x => typeof x === "string" ? x : JSON.stringify(x)))
            const dir = (arg("--shots") || ".") + "/"
            const mri = decodeURIComponent(arg("--external-start")), text = decodeURIComponent(arg("--external-start-text"))
            if (step === 0) {
                rail.current = "chat"
                log("existing", needNewChat().chatWith(mri))
                newChatMessages.ask(mri, [], "", JSON.stringify({ text: text, html: "<p>" + root.th.esc(text) + "</p>", media: [], importance: "", files: [], cloud: [], clip: null }))
                chatBackend.startExternalChat(mri, decodeURIComponent(arg("--external-start-name")))
            }
            else if (step === 6) { const c = conversation; log("chat", c.chatId, c.chatName, c.isGroup, c.externalOneOnOne, c.chatRequest, c.messages.filter(m => m.kind === "message").map(m => (m.sender || "") + ": " + m.text)); window.contentItem.grabToImage(r => r.saveToFile(dir + "external-start.png")) }
            else if (step === 7) Qt.quit()
            step++
        }
    }
    ]
}
