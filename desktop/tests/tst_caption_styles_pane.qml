// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The caption styles panel (CaptionStylesPane.qml) with the file's
// component behaviour bound (TASK-0782): each colour swatch reads its own
// name (swatch.modelData) for its fill, its ring and its accessible name.
// Both rows draw seven swatches in their colours, the chosen one ringed
// 2 px, and clicking Red in the font row reports fontColor Red.
Item {
    id: top
    width: 400
    height: 600

    // What CaptionStylesPane reads from Main.qml's context.
    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ regionalFormatsJson: "{}" }) }

    Component { id: spyC; SignalSpy {} }

    TestCase {
        name: "CaptionStylesSwatches"
        when: windowShown

        function all(item, pred, out) {
            if (pred(item)) out.push(item)
            for (const k of item.children) all(k, pred, out)
            return out
        }

        function test_swatches_draw_and_pick() {
            failOnWarning(/ReferenceError|TypeError|is not defined|Cannot read/)
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/CaptionStylesPane.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const p = createTemporaryObject(c, top, { width: 360, height: 560, styles: { fontColor: "Yellow", backgroundColor: "Blue" } })
            verify(p)
            const changed = createTemporaryObject(spyC, top, { target: p, signalName: "changed" })
            const sw = all(p, i => i.modelData !== undefined && i.Accessible.role === Accessible.RadioButton, [])
            compare(sw.length, 14)
            compare(sw.slice(0, 7).map(s => s.modelData), ["White", "Black", "Red", "Green", "Blue", "Yellow", "Aqua"])
            compare(sw.slice(7).map(s => s.modelData), ["Black", "White", "Red", "Green", "Blue", "Yellow", "Aqua"])
            // Fills from the panel's colours.
            verify(Qt.colorEqual(sw[2].color, "#FE0000"), "Red's fill " + sw[2].color)
            // The chosen ones: Yellow in the font row, Blue in the background row.
            compare(sw.filter(s => s.border.width === 2).map(s => s.modelData), ["Yellow", "Blue"])
            compare(sw[5].Accessible.checked, true)
            compare(sw[0].Accessible.name, "Captions font color: White")
            mouseClick(sw[2])
            compare(changed.count, 1)
            compare(changed.signalArguments[0][0].fontColor, "Red")
        }
    }
}
