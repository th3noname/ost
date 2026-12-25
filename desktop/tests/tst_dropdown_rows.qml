// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls
import QtTest
import "../qml" as Ost

// Dropdown.qml with its component behaviour bound (TASK-0782): each option
// row reads its option as a required property; the list draws every
// option's label and a tap on a row picks its value.
Item {
    id: top
    width: 400
    height: 400

    Ost.Theme { id: theme }

    TestCase {
        name: "DropdownRows"
        when: windowShown

        function rows(item, out) {
            if (item.Accessible.role === Accessible.ListItem && item.visible) out.push(item)
            for (let i = 0; i < item.children.length; ++i) rows(item.children[i], out)
            return out
        }

        function test_the_list_draws_each_option_and_picks_one() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/Dropdown.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const dd = createTemporaryObject(c, top, {
                x: 20, y: 20, width: 200, label: "Alpha", accessibleName: "Language",
                options: [["a", "Alpha"], ["b", "Beta"], ["c", "Gamma"]]
            })
            verify(dd)
            const picks = []
            dd.picked.connect(v => picks.push(v))
            mouseClick(dd)
            let found = []
            tryVerify(() => (found = rows(top.Overlay.overlay, [])).length === 3, 2000, "three rows")
            compare(found.map(r => r.Accessible.name), ["Alpha", "Beta", "Gamma"])
            mouseClick(found[1])
            compare(picks, ["b"])
        }
    }
}
