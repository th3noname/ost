// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls
import QtTest
import "../qml" as Ost

// RadioMenu.qml with its component behaviour bound (TASK-0782): each row
// reads its item and index as required properties; the menu draws every
// label with the chosen one checked, the divider after the first when
// asked, and a tap picks the row's index.
Item {
    id: top
    width: 400
    height: 500

    Ost.Theme { id: theme }

    TestCase {
        name: "RadioMenuRows"
        when: windowShown

        function rows(item, out) {
            if (item.Accessible.role === Accessible.RadioButton && item.visible) out.push(item)
            for (let i = 0; i < item.children.length; ++i) rows(item.children[i], out)
            return out
        }

        function test_rows_draw_their_items_and_pick_their_index() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/RadioMenu.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const menu = createTemporaryObject(c, top, {
                x: 10, y: 10, dividerAfterFirst: true,
                items: [{ label: "English", checked: true }, { label: "French" }, { label: "German" }]
            })
            verify(menu)
            const picks = []
            menu.picked.connect(i => picks.push(i))
            menu.open()
            tryVerify(() => menu.opened, 2000)
            let found = []
            tryVerify(() => (found = rows(menu.contentItem, [])).length === 3, 2000, "three rows")
            compare(found.map(r => r.Accessible.name), ["English", "French", "German"])
            compare(found.map(r => r.Accessible.checked), [true, false, false])
            // (The divider sets the first apart: the second row starts lower,
            // once the column has laid them out.)
            const top0 = () => found[1].mapToItem(menu.contentItem, 0, 0).y - found[0].mapToItem(menu.contentItem, 0, 0).y
            tryVerify(() => top0() > 40, 2000, "the divider after the first row")
            mouseClick(found[2])
            compare(picks, [2])
        }
    }
}
