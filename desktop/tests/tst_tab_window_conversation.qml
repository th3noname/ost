// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A channel tab's window (TabWindow.qml) reads its conversation pane typed
// (TASK-0782): the pane it loads is a TabConversationPane, and its Close
// (`closed`) hides the tab conversation again.
Item {
    id: top
    width: 300
    height: 200

    Ost.Theme { id: theme }
    Backend { id: backend }
    ChatBackend { id: chatBackend }
    AppHostBackend { id: appHostBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatBackend
        Backends.appHost = appHostBackend
    }

    TestCase {
        name: "TabWindowConversation"
        when: windowShown

        function loaders(item, out) {
            if (item instanceof Loader) out.push(item)
            for (let i = 0; i < item.children.length; ++i) loaders(item.children[i], out)
            return out
        }

        function test_the_panes_close_hides_the_conversation() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/TabWindow.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const win = createTemporaryObject(c, top, {
                tab: { id: "t1", name: "Notes", kind: "Website", can_converse: true, menu: [] },
                teamId: "team1", channelId: "19:c@thread.tacv2", teamName: "Contoso"
            })
            verify(win)
            win.act("conversation")
            verify(win.conversationOpen)
            const pane = loaders(win.contentItem, []).find(l => String(l.source).endsWith("TabConversationPane.qml"))
            verify(pane, "the conversation pane's loader")
            tryVerify(() => !!pane.item, 3000, "the conversation pane loads")
            verify(pane.item instanceof Ost.TabConversationPane)
            pane.item.closed()
            verify(!win.conversationOpen)
        }
    }
}
