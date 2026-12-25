// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// TASK-0972: PostThread.qml is id: win and makes a reply's edit box (a
// ComposeBox) in a Component of its own. Its components aren't Bound, so
// there the object's own properties are found before the outer component's
// ids: while ComposeBox had a property named win (Main's window), the box's
// chatId: win.channelId and the rest read Main's window (undefined). Made
// here the same way, under an outer id win, a ComposeBox and a Conversation
// read that one. (CallWindow and PreJoin are Bound: their id wins there.)
Item {
    id: root
    width: 800
    height: 600

    // Main's window, as Conversation and ComposeBox find it in Main's context.
    QtObject { id: window; property string tag: "main" }

    Item {
        id: win
        property string tag: "call"
        anchors.fill: parent
        Loader {
            id: paneLoader
            anchors.fill: parent
            active: false
            sourceComponent: Component { Ost.Conversation { property string seen: win.tag } }
        }
        Loader {
            id: boxLoader
            active: false
            sourceComponent: Component { Ost.ComposeBox { property string seen: win.tag } }
        }
    }

    TestCase {
        name: "OuterWinId"
        when: windowShown

        function test_a_chat_pane_in_a_windows_component_reads_that_window() {
            paneLoader.active = true
            verify(paneLoader.item, "the Conversation is made")
            compare(paneLoader.item.seen, "call")
        }
        function test_an_edit_box_in_a_windows_component_reads_that_window() {
            boxLoader.active = true
            verify(boxLoader.item, "the ComposeBox is made")
            compare(boxLoader.item.seen, "call")
        }
    }
}
