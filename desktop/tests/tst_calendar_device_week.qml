// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// CalendarView's start from the device's copy of the week (TASK-0799): the
// week is taken at once, its weather isn't. The forecast waits for this
// run's settings, whose weather went through this run's gate, so a copy an
// earlier run saved can't ask for it; this run's settings then ask once.
// (The view writes the week into the runner's calendar.ini, which other
// calendar tests read: the test puts back what was there.) Offscreen
// (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 1200
    height: 900

    Ost.Theme { id: theme }

    Ost.CalendarView {
        id: view
        anchors.fill: parent
    }

    SignalSpy {
        id: actions
        target: view
        signalName: "calendarAction"
    }

    TestCase {
        name: "CalendarDeviceWeek"
        when: windowShown

        readonly property string saved: JSON.stringify({
            weekStart: 1, workDays: [1, 2, 3, 4], workStart: 540, workEnd: 1020,
            weather: { enabled: true, unit: 1, locations: [{ Name: "Seattle" }] }
        })

        function test_the_devices_copy_gives_the_week_but_not_the_weather() {
            const w = view.deviceWeek(saved)
            compare(w.weekStart, 1)
            compare(w.workDays, [1, 2, 3, 4])
            verify(!("weather" in w), "the weather waits for this run's settings")
            compare(view.deviceWeek(""), {})
        }

        // The view's calendar.ini (Settings, category "calendar").
        function ini() {
            for (const o of view.data) if (o && o.category === "calendar" && o.weekPrefs !== undefined) return o
            return null
        }
        function asked(op) {
            const out = []
            for (let i = 0; i < actions.count; i++) if (actions.signalArguments[i][0] === op) out.push(JSON.parse(actions.signalArguments[i][1]))
            return out
        }

        // A start in order: the device's copy first (nothing asked), then
        // this run's settings with the weather on: one request, with the
        // place; the same settings again ask nothing more.
        function test_a_start_asks_for_the_weather_once_this_runs_settings_have_it() {
            const local = ini()
            verify(local, "the view's calendar.ini")
            const kept = local.weekPrefs
            try {
                actions.clear()
                view.applyWeek(view.deviceWeek(saved))
                compare(view.workDays, [1, 2, 3, 4])
                compare(asked("weather").length, 0, "nothing asked from the device's copy")
                const prefs = JSON.stringify({ week: JSON.parse(saved) })
                view.actionDone("prefs", prefs, "")
                const w = asked("weather")
                compare(w.length, 1, "this run's settings ask once")
                compare(w[0].weather.enabled, true)
                compare(w[0].weather.locations[0].Name, "Seattle")
                view.actionDone("prefs", prefs, "")
                compare(asked("weather").length, 1, "the same settings ask nothing more")
            } finally {
                local.weekPrefs = kept
            }
        }
    }
}
