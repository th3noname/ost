// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml/focus_within.mjs" as FocusWithin

// focus_within.mjs as LoopCard binds it (TASK-0936): a plain Item holding
// a focusable child, like the card's Loader holding its Loop page and that
// page's web view. The Item's own activeFocus stays false while the child
// has the keyboard; the window's active focus item, walked up, finds it.
// Real focus, offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 320
    height: 240

    Item {
        id: loader
        width: 200; height: 100
        Item {
            id: page
            anchors.fill: parent
            TextInput { id: web; anchors.fill: parent; text: "page" }
        }
    }
    TextInput { id: elsewhere; y: 120; width: 200; height: 40; text: "header" }

    readonly property bool focusInside: FocusWithin.within(root.Window.activeFocusItem, loader)

    TestCase {
        name: "FocusWithin"
        when: windowShown

        function test_inside_and_outside() {
            web.forceActiveFocus()
            tryCompare(web, "activeFocus", true)
            compare(page.activeFocus, false, "a plain Item's own activeFocus stays false")
            compare(root.focusInside, true)
            elsewhere.forceActiveFocus()
            tryCompare(elsewhere, "activeFocus", true)
            compare(root.focusInside, false)
            web.forceActiveFocus()
            tryCompare(root, "focusInside", true)
        }
    }
}
