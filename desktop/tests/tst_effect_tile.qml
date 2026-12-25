// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A background tile's Remove menu (EffectTile.qml): one of your own
// backgrounds (an upload, or one Style my room made, TASK-0778) has it on
// a right click, as Teams 26334 does, and by the keyboard (the menu key or
// Shift+F10, then Enter on Remove); Remove asks nothing. Escape closes it
// without removing; a tile that isn't yours has no menu. Offscreen
// (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 300
    height: 200

    Ost.Theme { id: theme }
    Backend { id: backend }

    Ost.EffectTile {
        id: mine
        x: 20; y: 20
        thumb: ""
        label: "Fancy-1b7136b3"
        removable: true
    }
    Ost.EffectTile {
        id: stock
        x: 140; y: 20
        label: "In the zone 1"
    }
    SignalSpy { id: removed; target: mine; signalName: "removeRequested" }
    SignalSpy { id: picked; target: mine; signalName: "picked" }

    TestCase {
        name: "EffectTileMenu"
        when: windowShown

        function menuOf(tile) {
            for (const o of tile.data) if (o.objectName === "effectTileMenu") return o
            return null
        }
        function init() {
            failOnWarning(/^(?![\s\S]*Invalid image provider: image:\/\/fluent)/)
            removed.clear()
            picked.clear()
            menuOf(mine).close()
            tryVerify(() => !menuOf(mine).visible)
        }

        function test_a_right_click_opens_remove_and_remove_asks_nothing() {
            mouseClick(mine, 30, 20, Qt.RightButton)
            tryVerify(() => menuOf(mine).opened)
            compare(picked.count, 0, "a right click doesn't choose the background")
            keyClick(Qt.Key_Return)
            compare(removed.count, 1)
            tryVerify(() => !menuOf(mine).visible)
        }

        function test_the_menu_key_and_shift_f10_open_it() {
            mine.forceActiveFocus()
            keyClick(Qt.Key_Menu)
            tryVerify(() => menuOf(mine).opened)
            keyClick(Qt.Key_Escape)
            tryVerify(() => !menuOf(mine).visible)
            compare(removed.count, 0, "Escape removes nothing")
            verify(mine.activeFocus, "the focus goes back to the tile")
            keyClick(Qt.Key_F10, Qt.ShiftModifier)
            tryVerify(() => menuOf(mine).opened)
            keyClick(Qt.Key_Space)
            compare(removed.count, 1)
        }

        function test_enter_on_the_tile_chooses_it() {
            mine.forceActiveFocus()
            keyClick(Qt.Key_Return)
            compare(picked.count, 1)
            compare(removed.count, 0)
        }

        function test_a_tile_not_yours_has_no_menu() {
            mouseClick(stock, 30, 20, Qt.RightButton)
            stock.forceActiveFocus()
            keyClick(Qt.Key_Menu)
            wait(50)
            verify(!menuOf(stock).visible)
        }
    }
}
