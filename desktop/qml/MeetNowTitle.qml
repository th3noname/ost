// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

// A Meet now's title edited in its pre-join: the meeting's chat is named
// with it once we're in (Teams: "<you> named the meeting …"). One that isn't
// saved (refused, a throttled chat service, no network) is given back with
// `notSaved`, so the person is told the meeting started untitled, with the
// title they typed (TASK-1012; before, it was only logged). Main.qml;
// desktop/tests/tst_meet_now_title.qml.
QtObject {
    id: root
    // callBackend: callState, callThreadId
    required property var calls
    // chatBackend: setMeetingTopic(thread, topic), meetingTopicNotSaved(thread, topic)
    required property var chats
    // The title to set once connected ("": none).
    property string topic: ""
    // The meeting chats whose titles are on their way.
    property var naming: []
    signal notSaved(string topic)

    property Connections joined: Connections {
        target: root.calls
        enabled: root.topic !== ""
        function onCallStateChanged() {
            if (root.calls.callState === "connected" && root.calls.callThreadId) {
                root.naming = root.naming.concat([root.calls.callThreadId])
                root.chats.setMeetingTopic(root.calls.callThreadId, root.topic)
                root.topic = ""
            } else if (root.calls.callState === "" || root.calls.callState === "ended") root.topic = ""
        }
    }
    // (Only a title this asked for: another chat's rename answers for itself.)
    property Connections answers: Connections {
        target: root.chats
        function onMeetingTopicNotSaved(thread, topic) {
            if (!root.naming.includes(thread)) return
            root.naming = root.naming.filter(t => t !== thread)
            root.notSaved(topic)
        }
    }
}
