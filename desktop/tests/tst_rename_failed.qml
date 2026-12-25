// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A chat rename that wasn't saved (TASK-1013): ChatBackend puts the old
// name back in the header and says renameFailed(chat, typed, why, named); the
// rename box opens again with the name typed, saying why, for the person to
// save again. A box open again with another name being typed keeps it and
// says which name didn't go. Only the window that sent the rename, showing
// that chat, answers. Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 1000
    height: 700

    QtObject {
        id: chatBackend
        property string currentChatId: "19:group@thread.v2"
        property var renamed: []
        function renameChat(t) { renamed = renamed.concat([t]) }
        signal renameFailed(string chat, string typed, string why, string named)
    }
    // The pane reads its backends through the Backends registry (TASK-0846).
    Component.onCompleted: Backends.chat = chatBackend
    readonly property string chat: "19:group@thread.v2"
    Ost.Conversation { id: pane; anchors.fill: parent; chatId: root.chat }

    TestCase {
        name: "RenameFailed"
        when: windowShown

        function test_a_rename_not_saved_opens_the_box_again_with_the_name_typed() {
            compare(pane.renameBoxForTest().open, false)
            // Not sent from this window: another window's rename, or
            // another chat's, leaves this one alone.
            chatBackend.renameFailed(root.chat, "Elsewhere", "Couldn't rename the chat: No network", "Couldn't rename the chat to \u201cElsewhere\u201d: No network")
            compare(pane.renameBoxForTest().open, false, "a rename this window didn't send")
            pane.openRenameForTest()
            tryVerify(() => pane.Window.activeFocusItem && pane.Window.activeFocusItem.selectAll !== undefined, 1000, "the name field has the keyboard")
            pane.Window.activeFocusItem.selectAll()
            for (const k of [Qt.Key_P, Qt.Key_N])
                keyClick(k)
            keyClick(Qt.Key_Return)
            compare(chatBackend.renamed, ["pn"])
            compare(pane.renameBoxForTest().open, false)
            chatBackend.renameFailed("19:other@thread.v2", "pn", "Couldn't rename the chat: No network", "Couldn't rename the chat to \u201cpn\u201d: No network")
            compare(pane.renameBoxForTest().open, false, "another chat's rename")
            // This window on another chat by the time it fails: left alone
            // (the status line says it, ChatBackend).
            pane.chatId = "19:other@thread.v2"
            chatBackend.renameFailed(root.chat, "pn", "Couldn't rename the chat: No network", "Couldn't rename the chat to \u201cpn\u201d: No network")
            compare(pane.renameBoxForTest().open, false, "this window shows another chat now")
            pane.chatId = root.chat

            chatBackend.renameFailed(root.chat, "Project night", "Couldn't rename the chat: The service is busy (too many requests)",
                                     "Couldn't rename the chat to \u201cProject night\u201d: The service is busy (too many requests)")
            let box = pane.renameBoxForTest()
            compare(box.open, true)
            compare(box.text, "Project night")
            compare(box.notice, "Couldn't rename the chat: The service is busy (too many requests)")

            // Untouched, it takes the next failed name (an earlier rename
            // answered late).
            chatBackend.renameFailed(root.chat, "Project nights", "Couldn't rename the chat: No network", "Couldn't rename the chat to \u201cProject nights\u201d: No network")
            box = pane.renameBoxForTest()
            compare(box.text, "Project nights")
            compare(box.notice, "Couldn't rename the chat: No network")

            // Another name being typed: it stays, and the notice names the
            // one that didn't go.
            tryVerify(() => pane.Window.activeFocusItem && pane.Window.activeFocusItem.selectAll !== undefined, 1000, "the name field has the keyboard")
            pane.Window.activeFocusItem.selectAll()
            for (const k of [Qt.Key_T, Qt.Key_E, Qt.Key_A, Qt.Key_M])
                keyClick(k)
            compare(pane.renameBoxForTest().text, "team")
            chatBackend.renameFailed(root.chat, "Project nights 2", "Couldn't rename the chat: No network", "Couldn't rename the chat to \u201cProject nights 2\u201d: No network")
            box = pane.renameBoxForTest()
            compare(box.open, true)
            compare(box.text, "team", "what's being typed stays")
            compare(box.notice, "Couldn't rename the chat to \u201cProject nights 2\u201d: No network")
        }
    }
}
