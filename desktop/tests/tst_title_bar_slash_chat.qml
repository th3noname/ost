// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The title bar's "/chat <person>" message (TitleBar.qml, TASK-1012): it
// goes through the cards' QuickMessageSender, so one that doesn't send (a
// throttled chat service, no network: ChatBackend answers ok=false) is kept
// in that person's card and you're told, never dropped. Their chat still
// isn't opened. Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 1400
    height: 200

    // What TitleBar reads: the theme from Main.qml's context, the
    // backends through the Backends registry (their stand-ins record the
    // calls: no chat may be opened).
    Ost.Theme { id: theme }
    Backend { id: backend; userMri: "8:orgid:me" }  // (Avatar still reads it by name.)
    ChatBackend { id: chatMock; currentChatId: "19:open@thread.v2" }
    AppHostBackend { id: hostMock }
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatMock
        Backends.appHost = hostMock
    }
    // The cards' sender's chat backend: the quick sends, each answered by
    // the test.
    QtObject {
        id: chatBackend
        property string currentChatId: "19:open@thread.v2"
        property string suggestJson: ""
        property var sent: []
        property var opened: []
        function openChatWith(oid, name) { opened = opened.concat([oid]) }
        function selectChat(id, name) { opened = opened.concat([id]) }
        function sendQuickMessage(target, text) { sent = sent.concat([[target, text]]) }
        function sendRefusal(kind, body, media, quote, schedule, clip) { return body.length > 20 ? "Your message is too long." : "" }
        function searchSuggest(q) {}
        signal quickMessageDone(string target, string text, bool ok)
    }
    Ost.QuickMessageSender {
        id: sender
        chats: chatBackend
        me: "8:orgid:me"
        property var told: []
        onFailed: (mri, name, text) => told = told.concat([["failed", mri, text]])
        onRefused: (mri, name, text, why) => told = told.concat([["refused", mri, text, why]])
    }
    Ost.TitleBar { id: bar; width: root.width; quickSender: sender }

    TestCase {
        name: "TitleBarSlashChat"
        when: windowShown
        function init() { chatBackend.sent = []; chatBackend.opened = []; chatMock.mockCalls = []; sender.sending = []; sender.unsent = []; sender.told = [] }
        // Chats the title bar opened (through the registry's chat backend).
        function opened() { return chatMock.mockCalls.filter(c => c[0] === "openChatWith" || c[0] === "selectChat").map(c => c[1]) }

        function slashTo(mri, name, text) {
            bar.slashPerson = { mri: mri, name: name }
            const box = findChild(bar, "slashMessage")
            verify(box)
            box.text = text
            bar.sendSlashMessage()
            return box
        }

        function test_a_failed_message_is_kept_in_their_card_and_you_are_told() {
            const box = slashTo("8:orgid:t2", "OST Test 2", " hello ")
            compare(chatBackend.sent, [["8:orgid:t2", "hello"]])
            compare(box.text, "")
            // (Not opened, as before.)
            compare(chatBackend.opened, [])
            compare(opened(), [])
            // The chat service refused it (429) or there was no network.
            chatBackend.quickMessageDone("8:orgid:t2", "hello", false)
            compare(sender.unsent.length, 1)
            compare(sender.unsent[0].text, "hello")
            compare(sender.unsent[0].mri, "8:orgid:t2")
            compare(sender.told, [["failed", "8:orgid:t2", "hello"]])
            // Send again from the card: still without opening their chat.
            sender.retry(sender.unsent[0])
            compare(chatBackend.sent, [["8:orgid:t2", "hello"], ["8:orgid:t2", "hello"]])
            compare(chatBackend.opened, [])
            compare(opened(), [])
            chatBackend.quickMessageDone("8:orgid:t2", "hello", true)
            compare(sender.unsent, [])
            compare(sender.sending, [])
        }

        function test_one_that_sent_is_not_kept() {
            slashTo("8:orgid:t3", "OST Test 3", "hi")
            chatBackend.quickMessageDone("8:orgid:t3", "hi", true)
            compare(sender.unsent, [])
            compare(sender.told, [])
        }

        // A title bar without the sender isn't made at all: no "/chat"
        // message can go around it and be dropped when it fails.
        function test_the_sender_is_required() {
            const c = Qt.createComponent("../qml/TitleBar.qml")
            compare(c.status, Component.Ready)
            ignoreWarning(/Required property quickSender was not initialized/)
            compare(c.createObject(root, { width: 400 }), null)
            const made = c.createObject(root, { width: 400, quickSender: sender })
            verify(made)
            made.destroy()
        }

        function test_one_refused_before_it_went_is_kept_with_why() {
            slashTo("8:orgid:t2", "OST Test 2", "a message far too long to go")
            compare(chatBackend.sent, [])
            compare(sender.unsent.length, 1)
            compare(sender.told, [["refused", "8:orgid:t2", "a message far too long to go", "Your message is too long."]])
        }
    }
}
