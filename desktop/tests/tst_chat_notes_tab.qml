// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A chat's Notes tab (ChatNotesTab.qml) with the file's component behaviour
// bound, its backend read from the Backends registry and Loop's page typed
// (TASK-0782): the tab's state reads its page as
// a LoopPage (root.page), which is null until the page loads. Opening the
// tab asks for the chat's notes (made when there are none), and while the
// file is being made, or is there without a page to show, the tab says
// "preparing"; a file that couldn't be made says so. (Loop's page itself
// needs the network, so it isn't loaded here.)
Item {
    id: top
    width: 600
    height: 500

    // What ChatNotesTab reads: the theme from Main.qml's context, its chat
    // backend as Backends.chat (TASK-0846; the stand-in registry's member is
    // this test's), and Avatar's backend from the context.
    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ regionalFormatsJson: "{}" }) }
    ChatBackend {
        id: chatBackend
        Component.onCompleted: Backends.chat = chatBackend
    }

    TestCase {
        name: "ChatNotesTabState"
        when: windowShown

        function tab() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/ChatNotesTab.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const t = createTemporaryObject(c, top, { width: 600, height: 500, chat: "19:abc@thread.v2", location: "OST chat" })
            verify(t)
            return t
        }

        function test_states_before_the_page() {
            failOnWarning(/ReferenceError|TypeError|is not defined|Cannot read/)
            chatBackend.mockCalls = []
            chatBackend.chatNotesJson = ""
            const t = tab()
            // Opening it asks for the notes, made if there are none.
            verify(chatBackend.mockCalls.some(c => c[0] === "chatNotesLoad" && c[1] === "19:abc@thread.v2" && c[2] === true && c[3] === false),
                   JSON.stringify(chatBackend.mockCalls))
            compare(t.state_, "preparing")
            compare(t.page, null)
            // Another chat's notes don't count.
            chatBackend.chatNotesJson = JSON.stringify({ chat: "19:other@thread.v2", state: "ready", url: "" })
            compare(t.state_, "preparing")
            // The file's there but there's no page to show yet: still preparing, no page.
            chatBackend.chatNotesJson = JSON.stringify({ chat: "19:abc@thread.v2", state: "ready", url: "" })
            compare(t.fileState, "ready")
            compare(t.page, null)
            compare(t.state_, "preparing")
            // The file's own state otherwise.
            chatBackend.chatNotesJson = JSON.stringify({ chat: "19:abc@thread.v2", state: "failed" })
            compare(t.state_, "failed")
            chatBackend.chatNotesJson = ""
        }
    }
}
