// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The call's Share tray (ShareTray.qml) with its component behaviour bound
// and its backends read through the Backends registry (TASK-0782): the four
// presenter layouts (the chosen one checked), PowerPoint Live's recent files
// and the content camera's three kinds each draw from their own model data,
// with no name that doesn't resolve and no required property left unset.
Item {
    id: top
    width: 1000
    height: 800

    // What the tray reads from its window's context: the theme and the
    // backends (the registry's members are this test's stand-ins).
    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ picture: "" }) }
    Component.onCompleted: Backends.core = backend

    Component {
        id: trayC
        Ost.ShareTray {
            x: 100; y: 100
            cameraOn: true
            mode: "SideBySide"
            pptFiles: [{ name: "Quarterly review.pptx" }, { name: "Roadmap.pptx" }, { name: "Third.pptx" }]
        }
    }

    TestCase {
        name: "ShareTrayRows"
        when: windowShown
        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign/

        function all(item, pred, out, seen) {
            if (!item || seen.has(item) || item.visible === false) return out
            seen.add(item)
            if (pred(item)) out.push(item)
            const d = item instanceof Item || item.contentItem !== undefined ? (item.data || []) : []
            for (let k = 0; k < d.length; k++) all(d[k], pred, out, seen)
            if (item.contentItem) all(item.contentItem, pred, out, seen)
            return out
        }
        function texts(t) { return all(t, i => typeof i.text === "string" && i.text !== "", [], new Set()).map(i => i.text) }

        function test_layouts_files_and_camera_kinds() {
            failOnWarning(bad)
            const t = createTemporaryObject(trayC, top)
            verify(t)
            t.open()
            tryVerify(() => t.opened, 2000)
            const modes = all(t, i => i.modelData !== undefined && i.modelData && i.modelData.key !== undefined && i.checked !== undefined && i.usable !== undefined, [], new Set())
            compare(modes.map(m => m.modelData.key), ["ContentOnly", "Weatherperson", "SideBySide", "NewsAnchor"], "the four layouts")
            compare(modes.filter(m => m.checked).map(m => m.modelData.key), ["SideBySide"], "the chosen layout is checked")
            const shown = texts(t)
            verify(shown.indexOf("Quarterly review.pptx") >= 0 && shown.indexOf("Roadmap.pptx") >= 0, "PowerPoint Live lists two recent files")
            verify(shown.indexOf("Third.pptx") < 0, "and only two")
            t.drill = "camera"
            tryVerify(() => texts(t).indexOf("Whiteboard") >= 0, 2000, "the content camera lists its kinds")
            verify(texts(t).indexOf("Document") >= 0 && texts(t).indexOf("Video") >= 0)
            t.close()
        }
    }
}
