// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// A card's quick message (QuickMessageSender.qml, TASK-0951): sent to that
// person only, whatever chat is open or opens next; a failed send comes back
// with its text. The fake chat backend switches synchronously, as
// ChatBackend::select_chat does. Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root

    QtObject {
        id: chats
        property string currentChatId: ""
        property bool refuse: false
        // What went where: [target, text] for a quick send, ["open chat", id, text] for a send into the open chat.
        property var sent: []
        function oneOnOneChatId(oid) { return "19:me_" + oid + "@unq.gbl.spaces" }
        function openChatWith(oid, name) { if (!refuse) currentChatId = oneOnOneChatId(oid) }
        function select(id) { currentChatId = id }
        function selectChat(id, name) { currentChatId = id }
        // ChatBackend refuses one too large before it goes, answering at once.
        property bool tooLarge: false
        // The backend's check (sendRefusal) refuses it.
        property string checkSays: ""
        function sendRefusal(kind, body, media, quote, schedule, clip) { return kind === "message" && body ? checkSays : "unexpected check" }
        function sendQuickMessage(target, text) {
            if (tooLarge) { quickMessageDone(target, text, false); return }
            sent = sent.concat([[target, text]])
        }
        function sendMessage(text) { sent = sent.concat([["open chat", currentChatId, text]]) }
        // ChatBackend's answer for one send (target as given, text trimmed).
        signal quickMessageDone(string target, string text, bool ok)
    }
    Ost.QuickMessageSender {
        id: sender
        chats: chats
        me: "8:orgid:me"
        property var gaveBack: []
        onFailed: (mri, name, text) => gaveBack = gaveBack.concat([[mri, text]])
        property var refusedWith: []
        onRefused: (mri, name, text, why) => refusedWith = refusedWith.concat([[mri, text, why]])
    }

    TestCase {
        name: "QuickMessageSender"
        function init() { chats.currentChatId = ""; chats.refuse = false; chats.tooLarge = false; chats.checkSays = ""; sender.refusedWith = []; chats.sent = []; sender.sending = []; sender.unsent = []; sender.gaveBack = [] }

        function test_sent_to_that_person_and_their_chat_shown() {
            chats.select(chats.oneOnOneChatId("t1"))
            sender.send("8:orgid:t2", "OST Test 2", " hi ")
            compare(chats.sent, [["8:orgid:t2", "hi"]])
            compare(chats.currentChatId, chats.oneOnOneChatId("t2"))
        }
        // The case that sent to the wrong person: their chat isn't opened
        // (refused), and the user opens someone else's.
        function test_a_refused_open_never_sends_elsewhere() {
            chats.select(chats.oneOnOneChatId("t3"))
            chats.refuse = true
            sender.send("8:orgid:t2", "OST Test 2", "for test2 only")
            chats.refuse = false
            chats.select(chats.oneOnOneChatId("t1"))
            compare(chats.sent, [["8:orgid:t2", "for test2 only"]])
        }
        function test_switching_chats_after_sends_nothing_more() {
            sender.send("8:orgid:t2", "OST Test 2", "once")
            chats.select(chats.oneOnOneChatId("t1"))
            chats.select(chats.oneOnOneChatId("t2"))
            compare(chats.sent, [["8:orgid:t2", "once"]])
        }
        function test_a_failed_send_gives_the_text_back() {
            sender.send("8:orgid:t2", "OST Test 2", "keep me")
            chats.quickMessageDone("8:orgid:t2", "keep me", false)
            compare(sender.gaveBack, [["8:orgid:t2", "keep me"]])
            compare(sender.sending, [])
        }
        // Refused before it goes (too large, 0.6.2: ChatBackend answers at
        // once): kept in the unsent list, given back, nothing sent.
        function test_a_refused_message_is_kept_as_unsent() {
            chats.tooLarge = true
            sender.send("8:orgid:t2", "OST Test 2", "far too long")
            compare(chats.sent, [])
            compare(sender.sending, [])
            compare(sender.unsent.map(u => [u.mri, u.text]), [["8:orgid:t2", "far too long"]])
            compare(sender.gaveBack, [["8:orgid:t2", "far too long"]])
        }
        // The check refuses it before anything goes: kept as unsent, with
        // why; nothing sent, their chat not opened.
        function test_a_message_the_check_refuses_is_kept_with_why() {
            chats.select(chats.oneOnOneChatId("t1"))
            chats.checkSays = "Message is too large to send."
            sender.send("8:orgid:t2", "OST Test 2", " far too long ")
            compare(chats.sent, [])
            compare(chats.currentChatId, chats.oneOnOneChatId("t1"))
            compare(sender.sending, [])
            compare(sender.unsent.map(u => [u.mri, u.text]), [["8:orgid:t2", "far too long"]])
            compare(sender.refusedWith, [["8:orgid:t2", "far too long", "Message is too large to send."]])
            compare(sender.gaveBack, [])
        }
        function test_a_sent_message_gives_nothing_back() {
            sender.send("8:orgid:t2", "OST Test 2", "fine")
            chats.quickMessageDone("8:orgid:t2", "fine", true)
            compare(sender.gaveBack, [])
            compare(sender.sending, [])
        }
        // Two quick messages in flight (Codex on #848): each answer is its
        // own send's; the first's failure gives back the first's text only.
        function test_overlapping_sends_each_take_their_own_answer() {
            sender.send("8:orgid:t1", "OST Test 1", "for test1")
            sender.send("8:orgid:t2", "OST Test 2", "for test2")
            chats.quickMessageDone("8:orgid:t1", "for test1", false)
            compare(sender.gaveBack, [["8:orgid:t1", "for test1"]])
            chats.quickMessageDone("8:orgid:t2", "for test2", false)
            compare(sender.gaveBack, [["8:orgid:t1", "for test1"], ["8:orgid:t2", "for test2"]])
            compare(sender.sending, [])
        }
        // Yourself (Codex on #848): your notes chat, never a 1:1 with
        // yourself; the notes chat open stays open.
        function test_a_quick_message_to_yourself_stays_in_notes() {
            chats.select("48:notes")
            sender.send("8:orgid:me", "OST Test 1", "note to self")
            compare(chats.currentChatId, "48:notes")
            chats.select(chats.oneOnOneChatId("t2"))
            sender.send("8:orgid:ME", "OST Test 1", "another")
            compare(chats.currentChatId, "48:notes")
            compare(chats.sent, [["8:orgid:me", "note to self"], ["8:orgid:ME", "another"]])
        }
        // Codex on #848: every message that didn't send is kept until sent
        // again or deleted (two to one person, one to someone else).
        function test_every_unsent_message_is_kept_until_retried_or_deleted() {
            sender.send("8:orgid:t2", "OST Test 2", "first")
            sender.send("8:orgid:t2", "OST Test 2", "second")
            sender.send("8:orgid:t3", "OST Test 3", "other")
            chats.quickMessageDone("8:orgid:t2", "first", false)
            chats.quickMessageDone("8:orgid:t2", "second", false)
            chats.quickMessageDone("8:orgid:t3", "other", false)
            compare(sender.unsentFor("8:orgid:t2").map(u => u.text), ["first", "second"])
            compare(sender.unsentFor("8:orgid:t3").map(u => u.text), ["other"])
            chats.sent = []
            sender.retry(sender.unsentFor("8:orgid:t2")[0])
            compare(chats.sent, [["8:orgid:t2", "first"]])
            compare(sender.unsentFor("8:orgid:t2").map(u => u.text), ["second"])
            sender.drop(sender.unsentFor("8:orgid:t3")[0])
            compare(sender.unsentFor("8:orgid:t3"), [])
            // The retry fails again: kept again.
            chats.quickMessageDone("8:orgid:t2", "first", false)
            compare(sender.unsentFor("8:orgid:t2").map(u => u.text), ["second", "first"])
        }
        // Codex on #848: the card's Retry and Delete hand back a copy (a
        // Repeater's modelData), never the kept object: each still takes
        // only its own message, even two with the same text.
        function test_retry_and_delete_take_a_copy_of_the_message() {
            sender.send("8:orgid:t2", "OST Test 2", "same")
            sender.send("8:orgid:t2", "OST Test 2", "same")
            chats.quickMessageDone("8:orgid:t2", "same", false)
            chats.quickMessageDone("8:orgid:t2", "same", false)
            compare(sender.unsent.length, 2)
            const copy = u => JSON.parse(JSON.stringify(u))
            sender.drop(copy(sender.unsent[0]))
            compare(sender.unsent.length, 1)
            chats.sent = []
            sender.retry(copy(sender.unsent[0]))
            compare(sender.unsent, [])
            compare(chats.sent, [["8:orgid:t2", "same"]])
        }
        // Another sender's answer (the Calls app's quick message) isn't this one's.
        function test_another_senders_answer_is_left_alone() {
            sender.send("8:orgid:t2", "OST Test 2", "mine")
            chats.quickMessageDone("19:call-thread@thread.v2", "theirs", false)
            compare(sender.gaveBack, [])
            compare(sender.sending.length, 1)
        }
        function test_a_personal_contact_is_sent_by_person_without_an_open() {
            chats.select(chats.oneOnOneChatId("t1"))
            sender.send("8:live:friend", "Friend", "hello")
            compare(chats.sent, [["8:live:friend", "hello"]])
            compare(chats.currentChatId, chats.oneOnOneChatId("t1"))
        }
        function test_no_person_or_no_text_sends_nothing() {
            sender.send("", "", "x")
            sender.send("8:orgid:t2", "OST Test 2", "   ")
            compare(chats.sent, [])
        }
    }
}
