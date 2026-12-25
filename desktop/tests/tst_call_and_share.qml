// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// Call and share (CallAndShare.qml, TASK-0955): the share belongs to the call
// it placed. The fake call backend refuses a start while a call is ringing,
// connecting or on, as start_call_with does, and a placed call's state
// changes at once ("calling"). Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root

    QtObject {
        id: calls
        property string callState: ""
        property bool callCanShare: true
        property bool callSharing: false
        // The open chat, the chat of the call that's on (placed here or
        // already ringing), each placed call's chat, and the call each
        // share picker opened in.
        property string openChat: ""
        property string callChat: ""
        property var placed: []
        property var shared: []
        property bool chatCallable: true
        function startCall() {
            if (callState !== "" || !chatCallable) return
            placed = placed.concat([openChat])
            callChat = openChat
            callState = "calling"
        }
        function toggleShare() { callSharing = !callSharing; if (callSharing) shared = shared.concat([callChat]) }
        // The call ends (hung up, declined, failed).
        function end() { callState = "ended"; callSharing = false; callState = "" }
    }
    Ost.CallAndShare { id: share; calls: calls }

    TestCase {
        name: "CallAndShare"
        function init() { calls.callState = ""; calls.callSharing = false; calls.callCanShare = true; calls.openChat = "19:me_t1@unq.gbl.spaces"; calls.callChat = ""; calls.placed = []; calls.shared = []; calls.chatCallable = true; share.armed = false }

        function test_shares_once_its_call_connects() {
            share.start()
            compare(calls.placed, ["19:me_t1@unq.gbl.spaces"])
            compare(calls.shared, [])
            calls.callState = "connected"
            compare(calls.shared, ["19:me_t1@unq.gbl.spaces"])
            verify(!share.armed)
        }
        function test_a_refused_start_shares_in_no_later_call() {
            // test1's call is still ringing: the share's call (in test2's chat) is refused.
            calls.callChat = "19:me_t1@unq.gbl.spaces"
            calls.callState = "calling"
            calls.openChat = "19:me_t2@unq.gbl.spaces"
            share.start()
            compare(calls.placed, [])
            // test1 answers: their call isn't the one asked to share.
            calls.callState = "connected"
            compare(calls.shared, [])
            verify(!share.armed)
        }
        function test_a_refused_start_while_connected_shares_nothing() {
            calls.callChat = "19:me_t1@unq.gbl.spaces"
            calls.callState = "connected"
            share.start()
            calls.callState = "onhold"
            calls.callState = "connected"
            compare(calls.shared, [])
        }
        function test_its_call_ending_unconnected_shares_in_no_later_call() {
            share.start()
            calls.end()
            verify(!share.armed)
            calls.openChat = "19:me_t2@unq.gbl.spaces"
            calls.startCall()
            calls.callState = "connected"
            compare(calls.shared, [])
        }
        function test_a_start_that_places_nothing_shares_in_no_later_call() {
            // ("Calls are available in 1:1 chats": nothing placed, callState stays "".)
            calls.chatCallable = false
            share.start()
            compare(calls.placed, [])
            calls.chatCallable = true
            calls.openChat = "19:me_t2@unq.gbl.spaces"
            calls.startCall()
            calls.callState = "connected"
            compare(calls.shared, [])
            verify(!share.armed)
        }
        function test_no_share_when_the_call_cannot_share_or_already_shares() {
            share.start()
            calls.callCanShare = false
            calls.callState = "connected"
            compare(calls.shared, [])
            verify(!share.armed)
        }
    }
}
