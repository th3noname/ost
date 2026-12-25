// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// A Meet now's title (MeetNowTitle.qml, TASK-1012): set on the meeting's
// chat once connected; one that isn't saved (ChatBackend's
// meetingTopicNotSaved: a throttled chat service, no network, refused) is
// given back with the title, so the person is told. Offscreen
// (tools/ci/qml-tests.sh).
Item {
    id: root

    QtObject {
        id: calls
        property string callState: ""
        property string callThreadId: ""
    }
    QtObject {
        id: chats
        property var named: []
        function setMeetingTopic(thread, topic) { named = named.concat([[thread, topic]]) }
        signal meetingTopicNotSaved(string thread, string topic)
    }
    Ost.MeetNowTitle {
        id: title
        calls: calls
        chats: chats
        property var told: []
        onNotSaved: topic => told = told.concat([topic])
    }

    TestCase {
        name: "MeetNowTitle"
        function init() { calls.callState = ""; calls.callThreadId = ""; chats.named = []; title.topic = ""; title.naming = []; title.told = [] }

        function connect(thread) { calls.callThreadId = thread; calls.callState = "connected" }

        function test_named_once_connected() {
            title.topic = "Budget review"
            calls.callState = "connecting"
            compare(chats.named, [])
            connect("19:meeting_a@thread.v2")
            compare(chats.named, [["19:meeting_a@thread.v2", "Budget review"]])
            compare(title.topic, "")
        }

        function test_a_title_not_saved_is_given_back_to_tell_the_person() {
            title.topic = "Budget review"
            connect("19:meeting_a@thread.v2")
            // The chat service answered 429, or there was no network.
            chats.meetingTopicNotSaved("19:meeting_a@thread.v2", "Budget review")
            compare(title.told, ["Budget review"])
            // (Told once.)
            chats.meetingTopicNotSaved("19:meeting_a@thread.v2", "Budget review")
            compare(title.told, ["Budget review"])
        }

        function test_another_chats_rename_is_not_this_ones() {
            chats.meetingTopicNotSaved("19:other@thread.v2", "Other")
            compare(title.told, [])
        }

        function test_a_call_that_ends_first_names_nothing() {
            title.topic = "Budget review"
            calls.callState = "ended"
            compare(title.topic, "")
            connect("19:meeting_b@thread.v2")
            compare(chats.named, [])
        }
    }
}
