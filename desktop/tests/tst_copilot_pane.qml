// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// Copilot beside a chat (CopilotPane.qml) with the file's component behaviour
// bound (TASK-0782): the app's inline component reads the pane's launch
// through its id and answers the app's events through its own id. Opening
// the pane for a conversation asks the backend for "chatCopilot" in the
// window's theme; only its own answer counts, a failed one leaves the pane
// waiting. Once the app is up, ChatReady tells it the conversation and the
// pane is ready (an ask waiting for it goes then), and a link it opens goes
// out as the pane's openLink. Its header's Close closes it. Offscreen
// (tools/ci/qml-tests.sh).
Item {
    id: top
    width: 500
    height: 700

    // What the pane reads: the theme from Main.qml's context and its backend
    // as Backends.core (TASK-0846; the stand-in registry's member is this
    // test's).
    Ost.Theme { id: theme }
    Backend {
        id: backend
        mockReturns: ({ regionalFormatsJson: "{}" })
        Component.onCompleted: Backends.core = backend
    }
    ChatBackend {
        id: chatBackend
        Component.onCompleted: Backends.chat = chatBackend
    }
    AppHostBackend {
        id: appHostBackend
        Component.onCompleted: Backends.appHost = appHostBackend
    }

    SignalSpy { id: closedSpy; signalName: "closed" }
    SignalSpy { id: linkSpy; signalName: "openLink" }

    TestCase {
        name: "CopilotPane"
        when: windowShown

        function pane() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/CopilotPane.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const p = createTemporaryObject(c, top, { width: 360, height: 700 })
            verify(p)
            closedSpy.target = p; closedSpy.clear()
            linkSpy.target = p; linkSpy.clear()
            return p
        }

        function test_open_asks_for_the_app_and_takes_only_its_answer() {
            failOnWarning(/CopilotPane\.qml.*(ReferenceError|TypeError|is not defined|Cannot read)/)
            backend.mockCalls = []
            const p = pane()
            p.request = { kind: "chat", chat: "19:abc@thread.v2" }
            p.open = true
            const asked = backend.mockCalls.filter(c => c[0] === "eventsRequest")
            compare(asked.length, 1, JSON.stringify(backend.mockCalls))
            compare(asked[0][1], "chatCopilot")
            compare(asked[0][2], p.tag)
            compare(JSON.parse(asked[0][3]), { theme: "default", kind: "chat", chat: "19:abc@thread.v2" })
            // Another pane's answer, and a failure, leave it waiting.
            backend.eventsReply("copilotpane-other", JSON.stringify({ url: "about:blank" }))
            compare(p.launch, null)
            backend.eventsReply(p.tag, JSON.stringify({ error: "no licence" }))
            compare(p.launch, null)
            compare(p.appForTest(), null)
            // Close in its header (32 x 31.3, 56 from the right, 14.5 down).
            mouseClick(p, p.width - 56 + 16, 14.5 + 15)
            compare(closedSpy.count, 1)
        }

        function test_the_app_hears_the_conversation_and_opens_links() {
            failOnWarning(/CopilotPane\.qml.*(ReferenceError|TypeError|is not defined|Cannot read)/)
            const p = pane()
            p.request = { kind: "chat", chat: "19:abc@thread.v2" }
            p.open = true
            backend.eventsReply(p.tag, JSON.stringify({ url: "about:blank", context: {}, contextualChat: { id: "19:abc@thread.v2" }, capabilities: {} }))
            verify(p.launch)
            tryVerify(() => p.appForTest() !== null, 5000, "the app is made")
            const app = p.appForTest()
            compare(app.home, "about:blank")
            verify(!p.appReady)
            // An ask on a message waits for the app; one from another chat never goes.
            p.ask = { id: "1700000000003", promptText: "Explain this", text: "The message", chatId: "19:other@thread.v2" }
            wait(0)
            compare(p.askSent, null)
            app.hostEvent("ChatReady", "{}")
            verify(p.appReady)
            compare(p.askSent, null, "another chat's ask")
            p.ask = { id: "1700000000004", promptText: "Explain this", text: "The message", chatId: "19:abc@thread.v2" }
            tryCompare(p, "askSent", "1700000000004")
            app.hostEvent("openLink", JSON.stringify({ url: "https://teams.microsoft.com/l/message/19:abc@thread.v2/1700000000001" }))
            compare(linkSpy.count, 1)
            compare(linkSpy.signalArguments[0][0], "https://teams.microsoft.com/l/message/19:abc@thread.v2/1700000000001")
            app.hostEvent("openLink", "not json")
            compare(linkSpy.count, 1, "nothing to open")
        }
    }
}
