// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// Every button in the calendar's toolbar (CalendarView.qml) has a name a
// screen reader reads: Teams 26334 names each of its own (cal62b, the
// coordinator 2026-12-24: "a nameless button is a defect in OST"). The
// toolbar is walked at a wide window, where Teams shows every item with its
// label, and at a narrow one, where the labels go and the items move into
// "More options"; a button without an Accessible.name fails, named by its
// objectName and place (TASK-1117).
Item {
    id: top
    width: 1600
    height: 900

    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ regionalFormatsJson: "{}" }) }
    ChatBackend { id: chatBackend }
    CalendarBackend { id: calendarBackend }
    CallBackend { id: callBackend }
    SettingsBackend { id: settingsBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatBackend
        Backends.calendar = calendarBackend
        Backends.call = callBackend
        Backends.settings = settingsBackend
    }

    TestCase {
        name: "CalendarToolbarNames"
        when: windowShown

        // Teams' toolbar is 61 px tall, under the view's top edge.
        readonly property int toolbarBottom: 61

        function view(w) {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/CalendarView.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const v = createTemporaryObject(c, top, { width: w, height: 900 })
            verify(v)
            return v
        }
        // What a screen reader offers as a control to press or open: a
        // button, the view picker (a combo box, as Teams' aria-haspopup
        // button), a menu button, a check box.
        readonly property var pressable: [Accessible.Button, Accessible.ComboBox, Accessible.ButtonMenu, Accessible.CheckBox]
        // The visible controls whose top is in the toolbar's band: "name@x,y"
        // for each, and the nameless ones by objectName (or type) and place.
        function toolbarButtons(v) {
            const named = [], nameless = []
            const walk = (it, d) => {
                if (!it || !it.visible || d > 80) return
                if (it.width > 0 && it.height > 0 && it.Accessible && pressable.indexOf(it.Accessible.role) >= 0) {
                    const p = it.mapToItem(v, 0, 0)
                    if (p.y >= 0 && p.y < toolbarBottom) {
                        const n = (it.Accessible.name || "").trim()
                        const where = "@" + Math.round(p.x) + "," + Math.round(p.y)
                        if (n) named.push(n + where)
                        else nameless.push((it.objectName || String(it).replace(/\(.*$/, "")) + where)
                    }
                }
                for (const k of it.children) walk(k, d + 1)
            }
            walk(v, 0)
            return { named: named, nameless: nameless }
        }

        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign|TypeError/
        function check(w, atLeast) {
            failOnWarning(bad)
            const v = view(w)
            waitForRendering(v)
            const b = toolbarButtons(v)
            compare(b.nameless.join(" | "), "", w + " px: toolbar buttons without a name (named: " + b.named.join(" | ") + ")")
            // (A walk that finds nothing tests nothing.)
            verify(b.named.length >= atLeast, w + " px: " + b.named.length + " named toolbar buttons, want at least " + atLeast + ": " + b.named.join(" | "))
        }

        // Wide (1600 px): the pane toggle, Today, previous and next, the
        // range, the view, Filter, More options, Meet now and its options,
        // New and its options.
        function test_wide_toolbar_buttons_are_named() { check(1600, 12) }
        // Narrow (560 px): the range, the view and Filter go into "More
        // options".
        function test_narrow_toolbar_buttons_are_named() { check(560, 9) }
    }
}
