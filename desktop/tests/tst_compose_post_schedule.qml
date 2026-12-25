// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// A new channel post's "+" menu (TASK-1079): Schedule message and Post in
// other channels exclude each other, as in Teams 26334 (its schedule hook
// wants no other channels; its post settings offer other channels only
// without a time). A scheduled post can't reach other channels, so it is
// never offered both. Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 800; height: 600

    Ost.Theme { id: theme }
    QtObject {
        id: chatBackend
        function sendRefusal() { return "" }
        function editorClose() {}
        function editorSetText() {}
        function setDraft() {}
    }
    Ost.ComposeBox {
        id: box
        width: 600
        post: true
        scheduleAllowed: true
    }

    TestCase {
        name: "ComposePostSchedule"
        when: windowShown
        function init() { box.crossPost = false; box.crossChannels = []; box.scheduleAt = 0 }
        function keys() { return box.plusFlyoutForTest().items.map(i => i.key) }

        function test_schedule_is_offered_until_other_channels_are_picked() {
            verify(keys().indexOf("schedule") >= 0, JSON.stringify(keys()))
            verify(keys().indexOf("crosspost") >= 0, JSON.stringify(keys()))
            // "Multiple channels" with none picked yet: still offered.
            box.crossPost = true
            verify(keys().indexOf("schedule") >= 0, JSON.stringify(keys()))
            box.crossChannels = [{ id: "19:other0123456789abcdef0123456789@thread.tacv2", name: "Other" }]
            compare(keys().indexOf("schedule"), -1, JSON.stringify(keys()))
            verify(box.otherChannelsPicked)
            // Back to this channel alone: offered again.
            box.crossPost = false; box.crossChannels = []
            verify(keys().indexOf("schedule") >= 0, JSON.stringify(keys()))
        }
        function test_other_channels_are_not_offered_with_a_time() {
            box.scheduleAt = Date.now() + 3600000
            compare(keys().indexOf("crosspost"), -1, JSON.stringify(keys()))
            verify(keys().indexOf("schedule") >= 0, JSON.stringify(keys()))
        }
        function test_a_reply_box_is_untouched() {
            box.post = false
            box.crossPost = true; box.crossChannels = [{ id: "19:x@thread.tacv2", name: "X" }]
            verify(!box.otherChannelsPicked)
            verify(keys().indexOf("schedule") >= 0, JSON.stringify(keys()))
            box.post = true
        }
    }
}
