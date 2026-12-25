// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// OneDrive's selection by mouse (TASK-0118, TASK-1053): a click selects an
// item alone, Ctrl+click adds it to the selection or takes it out, in a
// folder's list, in Home's list and on the tiles, and Ctrl+click on a
// folder's tile selects it without opening it. (The rows' TapHandlers read
// Ctrl from their own point: the tapped QEventPoint has no modifiers.)
Item {
    id: top
    width: 1200
    height: 800

    Ost.Theme { id: theme }
    Backend { id: backend }
    SettingsBackend { id: settingsBackend }
    FilesBackend { id: filesBackend }
    // (Its Copilot pane still reads Main.qml's appHostBackend by name.)
    AppHostBackend { id: appHostBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.settings = settingsBackend
        Backends.files = filesBackend
        Backends.appHost = appHostBackend
    }

    TestCase {
        name: "OneDriveCtrlClick"
        when: windowShown

        readonly property var files: [
            { id: "f1", name: "Budget.xlsx", kind: "xlsx", is_folder: false, size: 2048, modified_text: "Dec 20", modified_by: "Ada", drive_id: "d1", web_url: "" },
            { id: "f2", name: "Plans", kind: "folder", is_folder: true, child_count: 3, modified_text: "Dec 21", modified_by: "Bo", drive_id: "d1", web_url: "" },
            { id: "f3", name: "Notes.docx", kind: "docx", is_folder: false, size: 4096, modified_text: "Dec 22", modified_by: "Ada", drive_id: "d1", web_url: "" }
        ]

        function view(open, data) {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/OneDriveView.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const v = createTemporaryObject(c, top, { width: 1200, height: 800 })
            verify(v)
            // It opens Home when made: open the place as its navigation
            // does, then hand it the backend's answer.
            open(v)
            v.driveData = data
            return v
        }
        // The drawn row or tile of the file named `name`.
        function item(scope, name) {
            if (!scope.visible) return null
            if (scope.modelData && scope.modelData.name === name && scope.sel !== undefined && scope.hot !== undefined) return scope
            for (const k of scope.children) { const f = item(k, name); if (f) return f }
            return null
        }
        function click(v, name, mods) {
            let it = null
            tryVerify(() => !!(it = item(v, name)), 2000, name + " drawn")
            // Clear of the name (a link) and the row's buttons.
            mouseClick(it, it.width > 400 ? 420 : it.width / 2, it.height > 150 ? it.height - 30 : it.height / 2, Qt.LeftButton, mods || Qt.NoModifier)
            // (Past the double click's time, so the next click is its own.)
            wait(450)
        }
        function inFolder(v) { v.open("myfiles"); v.openFolder("Work", "d1", "w") }

        function test_folder_list() {
            const v = view(inFolder, { view: "folder", drive_id: "d1", item_id: "w", items: files })
            click(v, "Budget.xlsx")
            compare(v.selectedIds, ["f1"])
            click(v, "Notes.docx", Qt.ControlModifier)
            compare(v.selectedIds.slice().sort(), ["f1", "f3"])
            click(v, "Budget.xlsx", Qt.ControlModifier)
            compare(v.selectedIds, ["f3"])
            click(v, "Budget.xlsx")
            compare(v.selectedIds, ["f1"])
        }

        function test_home_list() {
            const v = view(v => v.open("recent"), { view: "recent", items: files })
            click(v, "Budget.xlsx")
            compare(v.selectedIds, ["f1"])
            click(v, "Notes.docx", Qt.ControlModifier)
            compare(v.selectedIds.slice().sort(), ["f1", "f3"])
            click(v, "Notes.docx", Qt.ControlModifier)
            compare(v.selectedIds, ["f1"])
        }

        function test_tiles() {
            const v = view(inFolder, { view: "folder", drive_id: "d1", item_id: "w", items: files })
            v.setViewForTest("tiles")
            tryVerify(() => v.tilesShown, 1000)
            click(v, "Budget.xlsx")
            compare(v.selectedIds, ["f1"])
            // A folder's tile with Ctrl: selected, not opened.
            click(v, "Plans", Qt.ControlModifier)
            compare(v.selectedIds.slice().sort(), ["f1", "f2"])
            compare(v.trail.length, 2)
            compare(v.trail[1].name, "Work")
            click(v, "Plans", Qt.ControlModifier)
            compare(v.selectedIds, ["f1"])
        }
    }
}
