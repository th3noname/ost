// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// The compose box's format bar (FormatBar.qml) with its component behaviour
// bound (TASK-0782): the bar's buttons, the overflow's groups, the table
// grid's cells and the colour swatches each draw from their own model data,
// with no name that doesn't resolve and no required property left unset.
Item {
    id: top
    width: 900
    height: 600

    // What the bar reads from the window's context: the theme.
    Ost.Theme { id: theme }

    Component { id: barC; Ost.FormatBar { y: 300 } }

    TestCase {
        name: "FormatBarRows"
        when: windowShown
        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign/

        // Every object under `item` (children, popups and their content)
        // that a Repeater made from a model.
        function delegates(item, out, seen) {
            if (!item || seen.has(item)) return out
            seen.add(item)
            if (item.modelData !== undefined) out.push(item)
            for (const c of (item.data || [])) delegates(c, out, seen)
            if (item.contentItem) delegates(item.contentItem, out, seen)
            return out
        }
        function count(b) { return delegates(b, [], new Set()).length }
        // The table grid's cells (each knows its column, row and whether
        // it's in the table being picked).
        function cells(b) {
            const out = [], seen = new Set()
            const walk = it => { if (!it || seen.has(it)) return; seen.add(it); if (it.c !== undefined && it.r !== undefined && it.on !== undefined) out.push(it); for (const x of (it.data || [])) walk(x); if (it.contentItem) walk(it.contentItem) }
            walk(b)
            return out
        }

        function test_bar_and_popups_draw_their_rows() {
            failOnWarning(bad)
            const b = createTemporaryObject(barC, top, { width: 320 })
            verify(b)
            tryVerify(() => count(b) > 0, 2000, "the bar draws its buttons")
            const bar = count(b)
            b.openOverflowForTest()
            tryVerify(() => count(b) > bar, 2000, "the overflow draws the buttons that didn't fit")
            const withOverflow = count(b)
            b.closeTablePopupsForTest()
            const closed = count(b)
            b.openColorsForTest(false)
            tryVerify(() => count(b) >= closed + 8, 2000, "the colour menu draws its swatches")
            b.closeTablePopupsForTest()
            b.tableGridForTest(3, 2)
            tryVerify(() => cells(b).length === 35, 2000, "the table grid draws its 35 cells")
            compare(cells(b).filter(c => c.on).length, 6, "3 × 2 cells are lit, each from its own index")
            b.closeTablePopupsForTest()
            verify(withOverflow > bar)
        }
    }
}
