// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// TASK-0731: Theme's tableBorder, the app's hairline, is at least one device
// pixel on every screen (a 0.67 line at 100 % isn't drawn at all when it
// falls between two pixel centres, y .5 to .83, as Settings' row dividers
// did on a GPU), and a line that thick is drawn one pixel thick wherever it
// falls. qmltestrunner runs at 100 % with the software renderer, which
// rounds a thinner line to a row instead; the GPU's skipping was seen
// under WSLg (the task's notes).
Item {
    id: top
    width: 40
    height: 60

    Ost.Theme { id: theme }

    // Fifteen lines at Settings' fractional rows: y = 23.7 + 42.7 k, kept
    // to the 0..60 picture by its fraction (the fraction decides).
    // Fifteen lines at Settings' fractional rows: y = 23.7 + 42.7 k, kept
    // to the 0..60 picture by its fraction (the fraction decides).
    Item {
        id: scene
        width: 20
        height: 60
        Rectangle { anchors.fill: parent; color: "white" }
        Repeater {
            id: lines
            model: 15
            Rectangle {
                required property int index
                property real at: 2 + 3.6 * index + (23.7 + 42.7 * index) % 1
                x: 0; y: at; width: 20; height: theme.tableBorder; color: "black"
            }
        }
    }

    TestCase {
        name: "Hairlines"
        when: windowShown

        // The device rows a line at `at` covers in column `x`, from the picture.
        function rowsDrawn(img, x, at) {
            let n = 0
            for (let r = Math.floor(at) - 1; r <= Math.floor(at) + 2; r++)
                if (r >= 0 && r < img.height && img.pixel(x, r).r < 0.5) n++
            return n
        }

        function test_one_device_pixel_on_every_screen_data() {
            return [
                { tag: "100 %", scales: [1], want: 1 },
                { tag: "125 %", scales: [1.25], want: 0.8 },
                { tag: "150 %", scales: [1.5], want: 0.67 },
                { tag: "200 %", scales: [2], want: 0.67 },
                { tag: "150 % and 100 %", scales: [1.5, 1], want: 1 },
                { tag: "no screen yet", scales: [], want: 1 }
            ]
        }
        function test_one_device_pixel_on_every_screen(d) {
            const w = theme.hairlineFor(d.scales)
            fuzzyCompare(w, d.want, 0.001)
            for (const s of d.scales) verify(w * s >= 0.999, "at least one device pixel at " + s)
        }

        function test_every_line_is_drawn_one_pixel_thick() {
            compare(theme.tableBorder, 1, "one device pixel at 100 %")
            waitForRendering(scene)
            const img = grabImage(scene)
            for (let k = 0; k < 15; k++) {
                const at = lines.itemAt(k).at
                compare(rowsDrawn(img, 10, at), 1, "line " + k + " at y " + at.toFixed(2))
            }
        }
    }
}
