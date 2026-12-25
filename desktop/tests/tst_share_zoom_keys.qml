// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// Teams' keys for zooming someone's shared screen (TASK-0620 #3; the call
// window's ShareZoomKeys over its viewed ShareZoom): Alt+Shift+= (or +)
// zooms in a step (100, 120, 145, 170, 200 %), Alt+Shift+- (or _) out,
// Alt+Shift+0 back to 100 % and the centre, Alt+Shift+arrows pan 20 px,
// each step announced as Teams does. With no share viewed the keys do
// nothing.
Item {
    id: top
    width: 800
    height: 450

    Rectangle { id: frame; width: 800; height: 450; color: "#336699" }
    Ost.ShareZoom { id: zoom; anchors.fill: parent; target: frame }
    Ost.ShareZoomKeys { id: keys; zoom: zoom }

    SignalSpy { id: said; target: zoom; signalName: "announce" }

    TestCase {
        name: "ShareZoomKeys"
        when: windowShown

        function init() { keys.zoom = zoom; zoom.forget(); said.clear() }
        function press(key, mods) { keyClick(key, mods === undefined ? (Qt.AltModifier | Qt.ShiftModifier) : mods) }

        function test_zoom_in_and_out_by_steps() {
            press(Qt.Key_Equal)
            compare(zoom.level, 1)
            compare(zoom.factor, 1.2)
            press(Qt.Key_Plus)
            press(Qt.Key_Equal)
            press(Qt.Key_Equal)
            compare(zoom.levels[zoom.level], 200)
            press(Qt.Key_Equal)            // (already at 200 %)
            compare(zoom.level, 4)
            press(Qt.Key_Minus)
            compare(zoom.levels[zoom.level], 170)
            press(Qt.Key_Underscore)
            compare(zoom.levels[zoom.level], 145)
            compare(said.signalArguments.map(a => a[0]),
                    ["Zoomed in to 120%", "Zoomed in to 145%", "Zoomed in to 170%", "Zoomed in to 200%",
                     "Zoomed out to 170%", "Zoomed out to 145%"])
        }

        function test_reset_back_to_100_and_the_centre() {
            press(Qt.Key_Equal); press(Qt.Key_Equal)
            press(Qt.Key_Left); press(Qt.Key_Up)
            verify(zoom.originX !== 50 || zoom.originY !== 50, "panned")
            press(Qt.Key_0)
            compare(zoom.level, 0)
            compare(zoom.originX, 50)
            compare(zoom.originY, 50)
            compare(said.signalArguments[said.count - 1][0], "Zoom is reset to 100%")
        }

        function test_arrows_pan_20_px() {
            press(Qt.Key_Equal)
            const x0 = zoom.diffX, y0 = zoom.diffY
            press(Qt.Key_Right)
            compare(zoom.diffX, x0 - 20)
            press(Qt.Key_Left); press(Qt.Key_Left)
            compare(zoom.diffX, x0 + 20)
            press(Qt.Key_Down)
            compare(zoom.diffY, y0 - 20)
            press(Qt.Key_Up)
            compare(zoom.diffY, y0)
            // The origin follows the pan point (Teams' 100 % less its position).
            compare(zoom.originX, 100 - (x0 + 20) / top.width * 100)
        }

        function test_without_alt_shift_or_a_share_nothing() {
            press(Qt.Key_Equal, Qt.ShiftModifier)
            compare(zoom.level, 0)
            keys.zoom = null
            press(Qt.Key_Equal)
            compare(zoom.level, 0)
            compare(said.count, 0)
        }
    }
}
