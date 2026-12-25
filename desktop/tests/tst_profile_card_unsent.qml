// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// A profile card's unsent quick messages (UnsentQuickMessages.qml,
// TASK-0951): kept on the card of the person they were for, with Retry and
// Delete, on a work account's card and on a personal account's (its own
// overview, with no quick message box). Real mouse clicks, offscreen
// (tools/ci/qml-tests.sh). (The card's `tfl` reads the Mri singleton, which
// qmltestrunner's plain directory import doesn't make a singleton, so each
// test shows the overview that card shows, as `tfl` does in the app.)
Item {
    id: root
    width: 900
    height: 1000

    // What ProfileCard reads from Main.qml's context.
    Ost.Theme { id: theme }
    QtObject {
        id: backend
        property bool personalAccount: false
        property string profileCardJson: ""
        function loadProfileCard(id) {}
        function openExternal(url) {}
        function copyText(text) {}
        function knownPersonName(id) { return "" }
    }
    QtObject {
        id: chatBackend
        function contactsOp() {}
    }
    // ChatBackend's quick sends: what went where, each answered by the test.
    QtObject {
        id: chats
        property string currentChatId: ""
        property var sent: []
        function openChatWith(oid, name) { currentChatId = "19:me_" + oid + "@unq.gbl.spaces" }
        function selectChat(id, name) { currentChatId = id }
        function sendQuickMessage(target, text) { sent = sent.concat([[target, text]]) }
        signal quickMessageDone(string target, string text, bool ok)
    }
    // Main.qml's quick message sender, as the card is given it.
    Ost.QuickMessageSender { id: sender; chats: chats; me: "8:orgid:me" }

    Ost.ProfileCard { id: card; quickSender: sender }

    // Main.qml's own arrangement (Codex P1 on #848): the card made by a
    // LazyObject's Component, its sender an id outside that component.
    // There the card's own properties are found before outer ids, so the
    // sender goes by another name than the card's property.
    Ost.QuickMessageSender { id: cardQuickSender; chats: chats; me: "8:orgid:me" }
    Ost.LazyObject {
        id: mainLike
        parentItem: root
        component: Component {
            Ost.ProfileCard {
                quickSender: cardQuickSender
                onQuickMessage: (mri, name, text) => cardQuickSender.send(mri, name, text)
            }
        }
    }
    // The same with the name Main.qml had: the card's property, bound to itself.
    Ost.QuickMessageSender { id: quickSender; chats: chats; me: "8:orgid:me" }
    Ost.LazyObject {
        id: shadowed
        parentItem: root
        component: Component {
            Ost.ProfileCard { quickSender: quickSender }
        }
    }

    TestCase {
        name: "ProfileCardUnsent"
        when: windowShown

        function find(item, text) {
            if (item.text === text && item.visible)
                return item
            for (let i = 0; i < item.children.length; i++) {
                const found = find(item.children[i], text)
                if (found)
                    return found
            }
            return null
        }
        function shown(item) {
            for (let i = item; i; i = i.parent) if (!i.visible) return false
            return item.width > 0
        }
        // The row holding `text`'s Retry or Delete.
        function button(text, label) {
            const t = find(card.contentItem, text)
            verify(t, text + " shown")
            for (const c of t.parent.children) if (c.text === label) return c
            return null
        }

        function init() {
            backend.personalAccount = false
            chats.sent = []; sender.sending = []; sender.unsent = []
        }
        function cleanup() { card.close() }

        function named(item, name) {
            if (item.objectName === name)
                return item
            for (let i = 0; i < item.children.length; i++) {
                const found = named(item.children[i], name)
                if (found)
                    return found
            }
            return null
        }
        // The card's overview for a work person (`tfl` false) or a Teams
        // free person / a personal account's card (`tfl` true).
        function showOverview(tfl) {
            named(card.contentItem, "overview").visible = !tfl
            named(card.contentItem, "tflOverview").visible = tfl
        }
        function check(who, tfl) {
            // Two to this card's person and one to someone else, none sent.
            for (const [m, t] of [[who, "for test2 one"], [who, "for test2 two"], ["8:orgid:t1", "for test1"]]) {
                sender.send(m, "", t)
                chats.quickMessageDone(m, t, false)
            }
            compare(sender.unsent.length, 3)
            card.show(who)
            tryVerify(() => card.opened)
            showOverview(tfl)
            tryVerify(() => { const t = find(card.contentItem, "for test2 one"); return t && shown(t) }, 1000, "test2's unsent message shown")
            verify(find(card.contentItem, "for test2 two"), "both kept")
            verify(!find(card.contentItem, "for test1"), "not another person's")
            // Retry: sent again to test2, and no longer shown as unsent.
            const retry = button("for test2 one", qsTr("Retry", "calling:kacnl7fw9"))
            verify(retry && shown(retry))
            // (Laid out: the rows' places are set when the window polishes.)
            tryVerify(() => !isPolishScheduled(retry.Window.window), 1000, "laid out")
            chats.sent = []
            mouseClick(retry)
            compare(chats.sent, [[who, "for test2 one"]])
            tryVerify(() => !find(card.contentItem, "for test2 one"))
            // Delete: gone, nothing sent; test1's still kept.
            const del = button("for test2 two", qsTr("Delete", "settings:k77lelyx4"))
            verify(del && shown(del))
            tryVerify(() => !isPolishScheduled(del.Window.window), 1000, "laid out")
            mouseClick(del)
            tryVerify(() => !find(card.contentItem, "for test2 two"))
            compare(chats.sent, [[who, "for test2 one"]])
            compare(sender.unsent.map(u => u.text), ["for test1"])
        }

        // The card Main's component makes gets Main's sender: its Send goes
        // there, and a failed one is kept on that card.
        function test_the_card_made_like_mains_sends_through_mains_sender() {
            const c = mainLike.get()
            verify(c.quickSender === cardQuickSender, "the card has Main's sender")
            cardQuickSender.sending = []; cardQuickSender.unsent = []
            c.quickMessage("8:orgid:t2", "OST Test 2", "from the card")
            compare(chats.sent, [["8:orgid:t2", "from the card"]])
            chats.quickMessageDone("8:orgid:t2", "from the card", false)
            compare(cardQuickSender.unsent.map(u => u.text), ["from the card"])
            c.show("8:orgid:t2")
            tryVerify(() => c.opened)
            named(c.contentItem, "overview").visible = true
            named(c.contentItem, "tflOverview").visible = false
            tryVerify(() => { const t = find(c.contentItem, "from the card"); return t && shown(t) }, 1000, "kept on the card")
            c.close()
        }
        // (Why: by the card's own property's name, the binding finds that
        // property, not the id outside, and the card has no sender.)
        function test_by_the_cards_own_name_the_outer_sender_is_never_reached() {
            verify(shadowed.get().quickSender === null)
        }
        function test_a_work_cards_unsent_messages() {
            check("8:orgid:t2", false)
        }
        // A personal account's card (Teams free's overview): no quick
        // message box, the unsent messages still there to retry or delete.
        function test_a_personal_accounts_card_keeps_them_too() {
            backend.personalAccount = true
            check("8:live:test2", true)
        }
    }
}
