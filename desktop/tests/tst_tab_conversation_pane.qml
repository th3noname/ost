// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A channel tab's conversation pane (TabConversationPane.qml) with the file's
// component behaviour bound (TASK-0782): the thread's Conversation, made in
// the pane's inline component, reads the pane's tab, channel, team and name
// through its id. A tab with a conversation opens the thread (the backend
// keeps it live) and shows it as a chat: its key, root, channel, team, the
// name and the channel's tabs, with the thread's messages; one without
// starts it (Start conversation) and shows the post it made. Closing it and
// a linked tab go out as the pane's signals. Offscreen
// (tools/ci/qml-tests.sh).
Item {
    id: top
    width: 800
    height: 700

    // What the pane reads: the theme from Main.qml's context, its chat and
    // app host backends from the Backends registry (TASK-0846; the stand-in
    // registry's members are this test's), and Avatar's backend from the
    // context.
    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ regionalFormatsJson: "{}" }) }
    ChatBackend {
        id: chatBackend
        Component.onCompleted: Backends.chat = chatBackend
    }
    AppHostBackend {
        id: appHostBackend
        Component.onCompleted: Backends.appHost = appHostBackend
    }
    // Conversation.qml reads these through the registry too (lint round
    // 3c, TASK-0782); `window` and Mri's functions still warn (Main's
    // window, and a singleton this folder import doesn't load as one).
    CallBackend { id: callBackend }
    SettingsBackend { id: settingsBackend }
    FilesBackend { id: filesBackend }
    QtObject { id: chatStore; property var list: []; property var byId: ({}) }
    Component.onCompleted: {
        Backends.core = backend
        Backends.call = callBackend
        Backends.settings = settingsBackend
        Backends.files = filesBackend
    }

    readonly property string channel: "19:channel@thread.v2"

    SignalSpy { id: closedSpy; signalName: "closed" }
    SignalSpy { id: openTabSpy; signalName: "openTab" }

    TestCase {
        name: "TabConversationPane"
        when: windowShown

        function pane(tab) {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/TabConversationPane.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const p = createTemporaryObject(c, top, {
                width: 360, height: 700, tab: tab, teamId: "team-1", teamName: "OST Test Team",
                channelId: top.channel, myName: "OST Test Three",
                channelTabs: [{ id: "tab-1", name: "Plan" }, { id: "tab-2", name: "Wiki" }]
            })
            verify(p)
            closedSpy.target = p; closedSpy.clear()
            openTabSpy.target = p; openTabSpy.clear()
            return p
        }

        function init() {
            chatBackend.mockCalls = []
            appHostBackend.mockCalls = []
            chatBackend.threadWindowsJson = ""
            appHostBackend.channelTabResult = ""
        }

        function test_a_tab_with_a_conversation_shows_its_thread() {
            failOnWarning(/TabConversationPane\.qml.*(ReferenceError|TypeError|is not defined|Cannot read)/)
            const key = top.channel + ";messageid=1700000000001"
            chatBackend.threadWindowsJson = JSON.stringify({ [key]: [{ id: "1700000000001", text: "The tab's post" }, { id: "1700000000002", text: "A reply" }] })
            const p = pane({ id: "tab-1", name: "Plan", conversation: "1700000000001" })
            // The thread opened, kept live by the backend.
            verify(chatBackend.mockCalls.some(c => c[0] === "openThreadWindow" && c[1] === top.channel && c[2] === "1700000000001"),
                   JSON.stringify(chatBackend.mockCalls))
            const t = p.conversationForTest()
            verify(t, "the conversation is made")
            // What the inline component reads through the pane's id.
            compare(t.chatId, key)
            compare(t.threadRoot, "1700000000001")
            compare(t.threadChannel, top.channel)
            compare(t.teamId, "team-1")
            compare(t.teamName, "OST Test Team")
            compare(t.myName, "OST Test Three")
            compare(t.linkedTabs.map(x => x.name), ["Plan", "Wiki"])
            compare(t.messages.map(m => m.text), ["The tab's post", "A reply"])
            // Its Close and a linked tab are the pane's.
            t.closePane()
            compare(closedSpy.count, 1)
            t.openLinkedTab("tab-2")
            compare(openTabSpy.count, 1)
            compare(openTabSpy.signalArguments[0][0], "tab-2")
        }

        function test_starting_a_conversation_shows_the_post_it_made() {
            failOnWarning(/TabConversationPane\.qml.*(ReferenceError|TypeError|is not defined|Cannot read)/)
            const p = pane({ id: "tab-2", name: "Wiki", conversation: "" })
            compare(p.conversationForTest(), null, "nothing to show before it starts")
            p.startForTest()
            verify(appHostBackend.mockCalls.some(c => c[0] === "channelTabChange" && c[1] === "converse" && c[2] === "team-1" && c[3] === top.channel && c[4] === "tab-2"),
                   JSON.stringify(appHostBackend.mockCalls))
            // Another tab's answer doesn't count.
            appHostBackend.channelTabResult = JSON.stringify({ op: "converse", tab: "tab-1", ok: true, root: "1700000000009" })
            compare(p.conversationForTest(), null)
            appHostBackend.channelTabResult = JSON.stringify({ op: "converse", tab: "tab-2", ok: true, root: "1700000000005" })
            tryVerify(() => p.conversationForTest() !== null, 2000, "the started conversation shows")
            compare(p.conversationForTest().threadRoot, "1700000000005")
            compare(p.conversationForTest().chatId, top.channel + ";messageid=1700000000005")
            verify(chatBackend.mockCalls.some(c => c[0] === "openThreadWindow" && c[2] === "1700000000005"))
        }
    }
}
