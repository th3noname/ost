// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// "Open the 1:1 chat, then call" (CallInOneOnOne.qml, TASK-0946): the right
// person is rung, and when they can't be, nobody is and the user is told.
// The fake chat backend keeps the real order: select_chat switches
// synchronously; a new chat is answered in NEW_CHAT_MADE_ORDER (select, then
// group_chat_created, then new_chat_answered, then the chat list reload), so
// the new chat's row isn't there yet when the answer comes
// (backend_chat_new_chat_tests.rs checks this order against
// ChatBackend's). Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root

    QtObject {
        id: chats
        property string currentChatId: ""
        // Set to refuse the next open (a person the meeting masks, no sign-in).
        property bool refuse: false
        // Not signed in: no 1:1 chat id, and a new chat fails at once.
        property bool signedOut: false
        function oneOnOneChatId(oid) { return oid && !signedOut ? "19:me_" + oid + "@unq.gbl.spaces" : "" }
        function openChatWith(oid, name) { if (!refuse && !signedOut) currentChatId = oneOnOneChatId(oid) }
        function selectChat(id, name) { if (!refuse) currentChatId = id }
        function select(id) { currentChatId = id }
        // The chat list: rows by id with their peer (filled by the reload).
        property var rows: ({})
        signal groupChatCreated(string id)
        signal newChatAnswered(string asked, string id, string outcome)
        readonly property var madeOrder: ["select", "groupChatCreated", "newChatAnswered", "reloadChats"]
        // New chats asked for and not answered yet.
        property var asked: []
        function startExternalChat(mri, name) {
            if (signedOut) { newChatAnswered(mri, "", "failed"); return }
            asked = asked.concat([mri])
        }
        // ChatBackend's answer for `mri`: made as `id`, or "refused"/"failed".
        function answer(mri, id, outcome) {
            asked = asked.filter(a => a !== mri)
            if (outcome !== "made") { newChatAnswered(mri, "", outcome); return }
            for (const step of madeOrder) {
                if (step === "select") currentChatId = id
                else if (step === "groupChatCreated") groupChatCreated(id)
                else if (step === "newChatAnswered") newChatAnswered(mri, id, "made")
                else { const r = Object.assign({}, rows); r[id] = mri; rows = r }
            }
        }
    }
    QtObject {
        id: calls
        property var placed: []
        // The open chat's row when the call is placed ("no row" before the reload).
        property var rowAtCall: []
        function startCall() { placed = placed.concat([chats.currentChatId]); rowAtCall = rowAtCall.concat([chats.rows[chats.currentChatId] || "no row"]) }
        function startVideoCall() { placed = placed.concat(["video " + chats.currentChatId]); rowAtCall = rowAtCall.concat([chats.rows[chats.currentChatId] || "no row"]) }
    }
    Ost.CallInOneOnOne {
        id: one
        chats: chats
        calls: calls
        property var failures: []
        onFailed: name => failures = failures.concat([name])
    }

    TestCase {
        name: "CallInOneOnOne"
        function init() {
            chats.currentChatId = ""; chats.refuse = false; chats.signedOut = false; chats.asked = []; chats.rows = ({})
            calls.placed = []; calls.rowAtCall = []; one.pending = null; one.failures = []
        }

        function test_the_chat_already_open_gets_the_call_at_once() {
            chats.select(chats.oneOnOneChatId("t2"))
            one.call("t2", "OST Test 2")
            compare(calls.placed, [chats.oneOnOneChatId("t2")])
            compare(one.failures, [])
        }
        // A brand-new 1:1 in the tenant (never chatted, not in the chat
        // list) and the first call after sign-in (chat list not loaded): the
        // chat id is known without the list.
        function test_another_or_a_new_chat_in_the_tenant_opens_and_gets_the_call() {
            chats.select(chats.oneOnOneChatId("t3"))
            one.call("t2", "OST Test 2")
            compare(chats.currentChatId, chats.oneOnOneChatId("t2"))
            compare(calls.placed, [chats.oneOnOneChatId("t2")])
            compare(calls.rowAtCall, ["no row"])
        }
        // The case that rang the wrong person: Call back on the chat already
        // open, then the user opens someone else's chat.
        function test_no_call_carries_over_to_the_next_chat() {
            chats.select(chats.oneOnOneChatId("t2"))
            one.call("t2", "OST Test 2")
            chats.select(chats.oneOnOneChatId("t1"))
            chats.select(chats.oneOnOneChatId("t3"))
            compare(calls.placed, [chats.oneOnOneChatId("t2")])
        }
        function test_a_refused_open_rings_no_one_and_says_so() {
            chats.select(chats.oneOnOneChatId("t3"))
            chats.refuse = true
            one.call("t2", "OST Test 2")
            compare(calls.placed, [])
            compare(one.failures, ["OST Test 2"])
            chats.refuse = false
            // The user opens that chat (or any other) later: no call.
            chats.select(chats.oneOnOneChatId("t2"))
            chats.select(chats.oneOnOneChatId("t1"))
            compare(calls.placed, [])
        }
        function test_signed_out_rings_no_one_and_says_so() {
            chats.signedOut = true
            one.call("t2", "OST Test 2")
            one.callNewChat("8:live:friend", "Friend")
            compare(calls.placed, [])
            compare(one.failures, ["OST Test 2", "Friend"])
        }
        // A call in a chat chosen by its id rings only that chat.
        function test_a_call_by_chat_id_rings_that_chat_only() {
            chats.select(chats.oneOnOneChatId("t3"))
            one.callChat("19:group@thread.v2", "OST TEST", false)
            one.callChat(chats.oneOnOneChatId("t2"), "OST Test 2", true)
            compare(calls.placed, ["19:group@thread.v2", "video " + chats.oneOnOneChatId("t2")])
            compare(one.failures, [])
        }
        function test_a_refused_select_rings_no_one_and_says_so() {
            chats.select(chats.oneOnOneChatId("t3"))
            chats.refuse = true
            one.callChat(chats.oneOnOneChatId("t2"), "OST Test 2", false)
            one.callChat("", "", true)
            compare(calls.placed, [])
            compare(one.failures, ["OST Test 2"])
            compare(chats.currentChatId, chats.oneOnOneChatId("t3"))
        }
        function test_video_in_the_open_chat_and_after_the_switch() {
            chats.select(chats.oneOnOneChatId("t2"))
            one.call("t2", "OST Test 2", true)
            one.call("t3", "OST Test 3", true)
            compare(calls.placed, ["video " + chats.oneOnOneChatId("t2"), "video " + chats.oneOnOneChatId("t3")])
        }
        // A Teams free contact's chat, still to be made: the call goes in
        // their chat when the backend answers for them, before the chat list
        // has its row.
        function test_a_new_chat_gets_the_call_on_its_answer() {
            chats.select(chats.oneOnOneChatId("t3"))
            one.callNewChat("8:live:friend", "Friend", true)
            compare(chats.asked, ["8:live:friend"])
            compare(calls.placed, [])
            chats.answer("8:live:friend", "19:new@thread.v2", "made")
            compare(calls.placed, ["video 19:new@thread.v2"])
            compare(calls.rowAtCall, ["no row"])
            compare(one.failures, [])
        }
        // Another new chat (a group the New chat form made, say) answered
        // first: not this call's.
        function test_another_new_chat_never_gets_the_call() {
            chats.select(chats.oneOnOneChatId("t3"))
            one.callNewChat("8:live:friend", "Friend", false)
            chats.answer("19:me_t1@unq.gbl.spaces,t2", "19:group@thread.v2", "made")
            compare(calls.placed, [])
            chats.answer("8:live:friend", "19:new@thread.v2", "made")
            compare(calls.placed, ["19:new@thread.v2"])
        }
        function test_moving_on_before_the_new_chat_is_made_rings_no_one_and_says_so() {
            chats.select(chats.oneOnOneChatId("t3"))
            one.callNewChat("8:live:friend", "Friend", false)
            // (The backend opens the new chat itself; the user opens another after.)
            chats.select(chats.oneOnOneChatId("t1"))
            chats.newChatAnswered("8:live:friend", "19:new@thread.v2", "made")
            compare(calls.placed, [])
            compare(one.failures, ["Friend"])
        }
        function test_a_failed_new_chat_rings_no_one_and_says_so() {
            chats.select(chats.oneOnOneChatId("t3"))
            one.callNewChat("8:live:friend", "Friend", false)
            chats.answer("8:live:friend", "", "failed")
            chats.select(chats.oneOnOneChatId("t1"))
            compare(calls.placed, [])
            compare(one.failures, ["Friend"])
        }
        function test_a_refused_new_chat_rings_no_one_and_says_so() {
            chats.select(chats.oneOnOneChatId("t3"))
            one.callNewChat("8:live:friend", "Friend", false)
            chats.answer("8:live:friend", "", "refused")
            chats.answer("8:live:friend", "19:new@thread.v2", "made")
            compare(calls.placed, [])
            compare(one.failures, ["Friend"])
            compare(one.pending, null)
        }
        function test_no_person_no_call() {
            one.call("", "")
            one.callNewChat("", "")
            chats.select(chats.oneOnOneChatId("t1"))
            compare(calls.placed, [])
        }
    }
}
