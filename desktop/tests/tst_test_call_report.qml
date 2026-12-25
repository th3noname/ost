// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The test call's report (TestCallReport.qml) with its component
// behaviour bound (TASK-0782): one row per device, each named for its
// device and listing its problems in red, or "Connected" in the text
// colour, with the device's glyph.
Item {
    id: top
    width: 1000
    height: 800

    Ost.Theme { id: theme }
    Backend { id: backend }
    SettingsBackend { id: settingsBackend }
    CallBackend { id: callBackend }
    Ost.VideoEffectsState { id: videoEffects }
    Component.onCompleted: {
        Backends.core = backend
        Backends.settings = settingsBackend
        Backends.call = callBackend
    }

    TestCase {
        name: "TestCallReport"
        when: windowShown

        function find(item, pred, out) {
            for (let i = 0; i < item.children.length; i++) {
                const k = item.children[i]
                if (pred(k)) out.push(k)
                find(k, pred, out)
            }
            return out
        }

        function test_rows_name_their_device_and_problems() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/TestCallReport.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const r = createTemporaryObject(c, top, {
                width: 1000, height: 800,
                rows: [
                    { kind: "microphone", title: "Microphone - Headset", problems: [] },
                    { kind: "camera", title: "Camera - Webcam", problems: ["No camera found", "Camera in use"] }
                ]
            })
            verify(r)
            const rows = find(r, k => k.modelData !== undefined && k.problems !== undefined, [])
            compare(rows.length, 2)
            compare(rows[0].Accessible.name, "Microphone - Headset, Connected")
            compare(rows[1].Accessible.name, "Camera - Webcam, No camera found, Camera in use")

            const texts = row => find(row, k => k.text !== undefined && k.font !== undefined, []).map(t => [t.text, t.color])
            const mic = texts(rows[0])
            compare(mic[0][0], "Microphone - Headset")
            compare(mic[1][0], "Connected")
            verify(Qt.colorEqual(mic[1][1], r.th.text), "Connected in the text colour")
            const cam = texts(rows[1])
            compare(cam.map(t => t[0]), ["Camera - Webcam", "No camera found", "Camera in use"])
            for (const t of cam.slice(1)) verify(Qt.colorEqual(t[1], r.th.redForeground1), t[0] + " in red")

            const icons = row => find(row, k => k.size !== undefined && k.name !== undefined, []).map(i => i.name)
            compare(icons(rows[0]), ["echo-mic-speaking", "echo-check-20"])
            compare(icons(rows[1]), ["echo-video-20", "echo-error-16"])
        }
    }
}
