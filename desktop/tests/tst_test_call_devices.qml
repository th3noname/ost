// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The test call's Device settings pane (TestCallDevices.qml), bound
// (TASK-0782): its Mirror my video, Adjust brightness and Soft focus
// switches show the window's video effects and set them when toggled.
Item {
    id: top
    width: 400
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
        name: "TestCallDevices"
        when: windowShown

        // The switch row with this label.
        function line(item, label) {
            for (let i = 0; i < item.children.length; i++) {
                const k = item.children[i]
                if (k.label === label && k.on !== undefined && k.toggled !== undefined) return k
                const r = line(k, label)
                if (r) return r
            }
            return null
        }

        function test_the_video_switches_follow_the_windows_effects() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/TestCallDevices.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const p = createTemporaryObject(c, top, { width: 350 })
            verify(p)
            verify(p.effects === videoEffects, "the window's video effects")
            for (const [label, prop] of [["Mirror my video", "mirror"], ["Adjust brightness", "brightness"], ["Soft focus", "softFocus"]]) {
                const l = line(p, label)
                verify(l, label)
                videoEffects[prop] = false
                compare(l.on, false, label + " off")
                videoEffects[prop] = true
                compare(l.on, true, label + " on")
                l.toggled(false)
                compare(videoEffects[prop], false, label + " toggled off")
            }
        }
    }
}
