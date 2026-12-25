// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The voice profile dialog (VoiceCaptureDialog.qml) with its component
// behaviour bound (TASK-0782): its level meter's 13 bars are drawn from
// the dialog's level, filled left to right in the brand colour, the rest
// in Teams' grey.
Item {
    id: top
    width: 800
    height: 600

    Ost.Theme { id: theme }
    Backend { id: backend }
    SettingsBackend { id: settingsBackend }
    CallBackend { id: callBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.settings = settingsBackend
        Backends.call = callBackend
    }

    TestCase {
        name: "VoiceCaptureDialog"
        when: windowShown

        function bars(item) {
            for (let i = 0; i < item.children.length; i++) {
                const k = item.children[i]
                if (k.model === 13 && k.count !== undefined) return k
                const r = bars(k)
                if (r) return r
            }
            return null
        }

        function test_the_meter_fills_with_the_level() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/VoiceCaptureDialog.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const d = createTemporaryObject(c, top)
            verify(d)
            d.show()
            tryVerify(() => d.opened, 2000)
            d.level = 50
            const rep = bars(d.contentItem)
            verify(rep, "the meter")
            compare(rep.count, 13)
            const grey = d.th.pick("#BDBDBD", "#5C5C5C", "#000000")
            for (let i = 0; i < 13; i++) {
                const want = (i + 1) / 13 <= 0.5 + 0.0001 ? d.th.brandFill : grey
                verify(Qt.colorEqual(rep.itemAt(i).color, want), "bar " + i + ": " + rep.itemAt(i).color)
            }
            d.level = 0
            for (let i = 0; i < 13; i++) verify(Qt.colorEqual(rep.itemAt(i).color, grey), "bar " + i + " at 0")
            d.close()
        }
    }
}
