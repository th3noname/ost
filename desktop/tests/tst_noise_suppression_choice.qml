// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The noise suppression choice (NoiseSuppressionChoice.qml) with its
// component behaviour bound (TASK-0782): its two radio rows are drawn as
// wide as the group, in the group's theme, each with the info button the
// pane hands in (bound to the row's tooltip), and none without it.
Item {
    id: top
    width: 400
    height: 200

    Ost.Theme { id: theme }
    Backend { id: backend }
    SettingsBackend { id: settingsBackend }
    CallBackend { id: callBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.settings = settingsBackend
        Backends.call = callBackend
    }

    Component {
        id: infoButton
        Item {
            property string info
            width: 24
            height: 24
        }
    }

    TestCase {
        name: "NoiseSuppressionChoice"
        when: windowShown

        function choice(props) {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/NoiseSuppressionChoice.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const v = createTemporaryObject(c, top, props)
            verify(v)
            return v
        }

        // The rows: the group's children that carry a label.
        function rows(v) {
            const out = []
            for (let i = 0; i < v.children.length; i++)
                if (v.children[i].label !== undefined) out.push(v.children[i])
            return out
        }

        function infoOf(row) {
            const loaders = []
            const walk = item => {
                for (let i = 0; i < item.children.length; i++) {
                    const k = item.children[i]
                    if (k.sourceComponent !== undefined && k.active !== undefined) loaders.push(k)
                    walk(k)
                }
            }
            walk(row)
            compare(loaders.length, 1)
            return loaders[0].item
        }

        function test_rows_drawn_in_the_groups_width_and_theme() {
            callBackend.voiceIsolationJson = JSON.stringify({ profile: true, mode: "Pns" })
            const v = choice({ width: 320, showInfo: true, infoButton: infoButton })
            const r = rows(v)
            compare(r.length, 2)
            compare(r[0].label, "Background noise only")
            compare(r[1].label, "Voice isolation")
            for (const row of r) {
                compare(row.width, 320)
                compare(row.height, 32)
                verify(row.th === v.th, "the group's theme")
                const info = infoOf(row)
                verify(info, "the pane's info button for " + row.label)
                compare(info.info, row.tooltip)
            }
            // Voice isolation picked (a profile, mode Pns).
            verify(r[1].checked)
            verify(!r[0].checked)
        }

        function test_no_info_button_in_the_flyout() {
            const v = choice({ width: 300, showInfo: false, infoButton: infoButton })
            for (const row of rows(v)) compare(infoOf(row), null)
        }
    }
}
