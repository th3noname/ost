// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// Search's Copilot (SearchView.qml): once the app is up, the search's
// context and capabilities and then its prompt reach the app as frame
// messages, each once. Round 2 of TASK-0782 began two of these calls with a
// parenthesised cast, which JavaScript joined to the line before
// (copilotSent = true(...)), so neither reached the app.
Item {
    id: top
    width: 1200
    height: 900

    Ost.Theme { id: theme }
    Backend { id: backend }
    ChatBackend { id: chatBackend }
    SettingsBackend { id: settingsBackend }
    FilesBackend { id: filesBackend }
    CallBackend { id: callBackend }
    AppHostBackend { id: appHostBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatBackend
        Backends.settings = settingsBackend
        Backends.files = filesBackend
        Backends.call = callBackend
        Backends.appHost = appHostBackend
    }

    Component { id: viewComponent; Ost.SearchView { width: 1200; height: 900 } }

    SignalSpy { id: frames; signalName: "frameMessage" }

    TestCase {
        name: "SearchCopilotSend"
        when: windowShown

        // The first object under `item` (depth first, visual children and
        // resources) for which `test` holds.
        function find(item, test) {
            if (!item) return null
            if (test(item)) return item
            const kids = [].concat(item.children ? Array.from(item.children) : [], item.resources ? Array.from(item.resources) : [])
            for (const k of kids) { const r = find(k, test); if (r) return r }
            return null
        }

        function test_context_then_prompt_reach_the_app() {
            const view = createTemporaryObject(viewComponent, top)
            verify(view)
            view.copilotLaunch = { url: "", context: {}, contextualChat: { chat: "c" }, capabilities: { cap: 1 }, prompt: { text: "q" } }
            view.copilotOpen = true
            const app = find(view, o => typeof o.sendFrameMessage === "function" && o.hostEvent !== undefined)
            verify(app, "the Copilot app is made")
            const bridge = find(app, o => o.frameMessage !== undefined && o.config !== undefined)
            verify(bridge, "the app's host bridge")
            frames.target = bridge
            frames.clear()
            view.sendCopilotContext()
            compare(frames.count, 2)
            compare(frames.signalArguments[0][0], "contextualChatChanged")
            compare(JSON.parse(frames.signalArguments[0][1])[0].chat, "c")
            compare(frames.signalArguments[1][0], "updateCapabilities")
            compare(JSON.parse(frames.signalArguments[1][1])[0].cap, 1)
            view.sendCopilotPrompt()
            compare(frames.count, 3)
            compare(frames.signalArguments[2][0], "updatePromptInputData")
            compare(JSON.parse(frames.signalArguments[2][1])[0].text, "q")
            verify(view.copilotSent)
            view.sendCopilotPrompt()
            compare(frames.count, 3, "the prompt goes once")
        }
    }
}
