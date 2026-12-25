// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls
import QtTest
import "../qml" as Ost

// PlainToolTips.qml (TASK-0459, security review H-05) makes the tooltip the
// app shares show its text plain, now through the style's text item typed
// as a Text (TASK-0782): a name with markup shows as typed, no <img> loads.
Item {
    id: top
    width: 300
    height: 200

    TestCase {
        name: "PlainToolTips"
        when: windowShown

        function test_the_shared_tooltip_is_plain_text() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/PlainToolTips.qml"))
            compare(c.status, Component.Ready, c.errorString())
            verify(createTemporaryObject(c, top))
            const label = ToolTip.toolTip.contentItem as Text
            verify(label, "the style's tooltip text is a Text")
            compare(label.textFormat, Text.PlainText)
        }
    }
}
