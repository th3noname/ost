// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// The meeting timer's duration box (TimerSpin.qml) with its Increment and
// Decrement buttons reading nothing from outside their inline component
// (TASK-0782): the theme comes in as a required property and a tap says
// `stepped`, which the box turns into one up or one down, kept in range.
Item {
    id: top
    width: 300
    height: 200

    Ost.Theme { id: theme }

    TestCase {
        name: "TimerSpin"
        when: windowShown

        function steps(box) {
            const found = []
            for (let i = 0; i < box.children.length; ++i) {
                const c = box.children[i]
                if (c.Accessible.role === Accessible.Button) found.push(c)
            }
            return found
        }

        function test_steps_move_the_value_within_range() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/TimerSpin.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const box = createTemporaryObject(c, top, { value: 5, max: 6 })
            verify(box)
            const edits = []
            // (As the timer strip does: the new length comes back as the value.)
            box.edited.connect(v => { edits.push(v); box.value = v })
            const [up, down] = steps(box)
            verify(up && down, "two step buttons")
            compare(up.Accessible.name, "Increment value")
            compare(down.Accessible.name, "Decrement value")
            compare(up.th, box.th)
            mouseClick(up)
            mouseClick(up)
            mouseClick(down)
            compare(edits, [6, 6, 5])
        }
    }
}
