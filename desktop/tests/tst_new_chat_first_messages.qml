// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// A new chat's first message (NewChatFirstMessages.qml, TASK-0952): sent
// only into the chat made for the people it was written for, and given back
// when that chat is refused or fails, never kept for a later chat. The fake
// chat backend answers in ChatBackend's order (NEW_CHAT_MADE_ORDER: select,
// group_chat_created, new_chat_answered, the chat list reload;
// backend_chat_new_chat_tests.rs checks it). Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root

    QtObject {
        id: chats
        property string currentChatId: ""
        property var rows: ({})
        signal groupChatCreated(string id)
        signal newChatAnswered(string asked, string id, string outcome)
        readonly property var madeOrder: ["select", "groupChatCreated", "newChatAnswered", "reloadChats"]
        function select(id) { currentChatId = id }
        // A work account's 1:1s (TASK-0954). openChatWith refuses, as
        // ChatBackend::open_chat_with does, a person the meeting masks
        // (`masked`) or with no signed-in account (`signedIn` false).
        property var masked: []
        property bool signedIn: true
        function oneOnOneChatId(oid) { return signedIn ? "19:me_" + oid + "@unq.gbl.spaces" : "" }
        function openChatWith(oid, name) { if (signedIn && masked.indexOf(oid) < 0) currentChatId = oneOnOneChatId(oid) }
        function selectChat(id, name) { currentChatId = id }
        // ChatBackend's answer for `asked`: made as `id`, or "refused"/"failed".
        function answer(asked, id, outcome) {
            if (outcome !== "made") { newChatAnswered(asked, "", outcome); return }
            for (const step of madeOrder) {
                if (step === "select") currentChatId = id
                else if (step === "groupChatCreated") groupChatCreated(id)
                else if (step === "newChatAnswered") newChatAnswered(asked, id, "made")
                else { const r = Object.assign({}, rows); r[id] = asked; rows = r }
            }
        }
    }
    Ost.NewChatFirstMessages {
        id: first
        chats: chats
        // [chat it went into, text]
        property var sent: []
        // [names, topic, text, refused]
        property var back: []
        onSend: message => sent = sent.concat([[chats.currentChatId, JSON.parse(message).text]])
        onGivenBack: (people, topic, message, refused) => back = back.concat([[people.map(p => p.name).join(","), topic, JSON.parse(message).text, refused]])
    }
    readonly property var test1: [{ id: "t1", name: "OST Test 1" }]
    readonly property var test2: [{ id: "8:live:test2", name: "OST Test 2" }]
    function msg(text) { return JSON.stringify({ text: text, html: "", media: [], importance: "", files: ["/tmp/a.png"], cloud: [], clip: null }) }

    TestCase {
        name: "NewChatFirstMessages"
        function init() { chats.currentChatId = "19:me_t3@unq.gbl.spaces"; chats.rows = ({}); chats.masked = []; chats.signedIn = true; first.waiting = []; first.held = []; first.sent = []; first.back = [] }

        function test_sent_into_the_chat_made_for_it() {
            first.ask("8:live:test2", root.test2, "", root.msg("for test2"))
            compare(first.sent, [])
            chats.answer("8:live:test2", "19:new2@thread.v2", "made")
            compare(first.sent, [["19:new2@thread.v2", "for test2"]])
            compare(first.waiting, [])
        }
        // The case that sent to the wrong person: test2's chat failed, and
        // a later new chat with test1 was made.
        function test_a_failed_chat_gives_the_message_back_and_nothing_waits() {
            first.ask("8:live:test2", root.test2, "", root.msg("for test2 only"))
            chats.answer("8:live:test2", "", "failed")
            chats.answer("t1", "19:new1@thread.v2", "made")
            compare(first.sent, [])
            compare(first.back, [["OST Test 2", "", "for test2 only", false]])
        }
        function test_a_refused_chat_gives_the_message_back_as_refused() {
            first.ask("8:live:test2", root.test2, "", root.msg("refused"))
            chats.answer("8:live:test2", "", "refused")
            compare(first.back, [["OST Test 2", "", "refused", true]])
            compare(first.sent, [])
        }
        // Two new chats asked for at once: each message goes into its own.
        function test_overlapping_new_chats_each_get_their_own_message() {
            first.ask("t1,t2", root.test1.concat(root.test2), "OST TEST", root.msg("for the group"))
            first.ask("8:live:test2", root.test2, "", root.msg("for test2"))
            chats.answer("8:live:test2", "19:new2@thread.v2", "made")
            chats.answer("t1,t2", "19:group@thread.v2", "made")
            compare(first.sent, [["19:new2@thread.v2", "for test2"], ["19:group@thread.v2", "for the group"]])
        }
        // A new chat nobody wrote for here (a call's, the perf test's): nothing sent.
        function test_another_new_chat_gets_nothing() {
            first.ask("8:live:test2", root.test2, "", root.msg("for test2"))
            chats.answer("8:live:friend", "19:friend@thread.v2", "made")
            compare(first.sent, [])
            compare(first.waiting.length, 1)
        }
        // The same people asked for twice: one message per answer, in order.
        function test_the_same_people_twice_get_both_in_order() {
            first.ask("t1", root.test1, "", root.msg("one"))
            first.ask("t1", root.test1, "", root.msg("two"))
            chats.answer("t1", "", "failed")
            chats.answer("t1", "19:new1@thread.v2", "made")
            compare(first.back, [["OST Test 1", "", "one", false]])
            compare(first.sent, [["19:new1@thread.v2", "two"]])
        }
        function test_a_chat_made_but_not_open_gives_the_message_back() {
            first.ask("8:live:test2", root.test2, "", root.msg("for test2"))
            chats.newChatAnswered("8:live:test2", "19:new2@thread.v2", "made")
            compare(first.sent, [])
            compare(first.back, [["OST Test 2", "", "for test2", false]])
        }
        // Codex on #849: two groups with the same people (other topics)
        // asked at once, the second made first. The backend's answer names
        // only the people, so the second is asked only once the first is
        // answered, and each message goes into its own group.
        function test_two_groups_with_the_same_people_each_get_their_own_message() {
            const asked = []
            const both = root.test1.concat(root.test2)
            first.request("t1,t2", both, "Topic A", root.msg("for group A"), () => asked.push("A"))
            first.request("t1,t2", both, "Topic B", root.msg("for group B"), () => asked.push("B"))
            // The backend makes the latest group asked first (B's, when both
            // were asked at once), then the other.
            const made = []
            while (made.length < asked.length) {
                const g = asked.filter(x => made.indexOf(x) < 0).pop()
                made.push(g)
                chats.answer("t1,t2", "19:group" + g + "@thread.v2", "made")
            }
            compare(first.sent, [["19:groupA@thread.v2", "for group A"], ["19:groupB@thread.v2", "for group B"]])
            compare(made, ["A", "B"])
            compare(first.waiting, [])
            compare(first.held, [])
        }
        // A held request is asked when the one before fails, and the
        // failed one's message comes back.
        function test_a_held_request_is_asked_after_a_failure() {
            const asked = []
            first.request("t1,t2", [], "Topic A", root.msg("for group A"), () => asked.push("Topic A"))
            first.request("t1,t2", [], "Topic B", root.msg("for group B"), () => asked.push("Topic B"))
            chats.answer("t1,t2", "", "failed")
            compare(first.back.map(b => b[2]), ["for group A"])
            compare(asked, ["Topic A", "Topic B"])
            chats.answer("t1,t2", "19:groupB@thread.v2", "made")
            compare(first.sent, [["19:groupB@thread.v2", "for group B"]])
        }
        // A work account's 1:1 (TASK-0954): opened, and the message sent in it.
        function test_a_persons_chat_opened_gets_the_message() {
            verify(first.sendInChatWith("t1", "OST Test 1", "", root.test1, root.msg("for test1")))
            compare(first.sent, [["19:me_t1@unq.gbl.spaces", "for test1"]])
            compare(first.back, [])
        }
        // The case that sent to the wrong person: test1's chat is open and
        // test2 is someone a meeting masks, so their chat's open is refused.
        function test_a_refused_open_gives_the_message_back_not_into_the_open_chat() {
            chats.currentChatId = "19:me_t1@unq.gbl.spaces"
            chats.masked = ["t2"]
            const opened = first.sendInChatWith("t2", "OST Test 2", "", root.test2, root.msg("for test2 only"))
            compare(first.sent, [])
            verify(!opened)
            compare(first.back, [["OST Test 2", "", "for test2 only", false]])
            compare(chats.currentChatId, "19:me_t1@unq.gbl.spaces")
        }
        function test_not_signed_in_gives_the_message_back() {
            chats.signedIn = false
            const opened = first.sendInChatWith("t2", "OST Test 2", "", root.test2, root.msg("for test2 only"))
            compare(first.sent, [])
            verify(!opened)
            compare(first.back, [["OST Test 2", "", "for test2 only", false]])
        }
        // A chat you have already (Teams free, a personal account): selected, sent there.
        function test_an_existing_chat_is_selected_and_gets_the_message() {
            verify(first.sendInChatWith("8:live:test2", "OST Test 2", "19:old2@thread.v2", root.test2, root.msg("for test2")))
            compare(first.sent, [["19:old2@thread.v2", "for test2"]])
        }
        // No message: the chat opens, nothing is sent or given back.
        function test_no_message_only_opens() {
            verify(first.sendInChatWith("t1", "OST Test 1", "", root.test1, ""))
            compare(chats.currentChatId, "19:me_t1@unq.gbl.spaces")
            compare(first.sent, [])
            compare(first.back, [])
        }
        function test_nothing_asked_nothing_waits() {
            first.ask("", root.test2, "", root.msg("x"))
            compare(first.waiting, [])
        }
    }
}
