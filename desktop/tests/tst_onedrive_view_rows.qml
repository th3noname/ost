// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// OneDrive (OneDriveView.qml) with its component behaviour bound and its
// backends read through the Backends registry (TASK-0782): its rows read
// their model data through their own ids. A folder's files as a list and as
// tiles, with its breadcrumb and a column filter's chip; Home's list; the
// shared libraries; and a person's files as chips: each draws its rows from
// the data, with no name that doesn't resolve and no required property left
// unset, which is how binding the components wrongly shows. (The stand-in
// backends answer their reads with nothing, so the view's own TypeErrors
// about missing data aren't checked.)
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
        name: "OneDriveViewRows"
        when: windowShown

        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign/
        readonly property var files: [
            { id: "f1", name: "Budget.xlsx", kind: "xlsx", is_folder: false, size: 2048, modified_text: "Dec 20", modified_by: "Ada", drive_id: "d1", web_url: "" },
            { id: "f2", name: "Plans", kind: "folder", is_folder: true, child_count: 3, modified_text: "Dec 21", modified_by: "Bo", drive_id: "d1", web_url: "" }
        ]

        // The view opens Home when it's made; `go` opens a place as the
        // view's own navigation does, then hands it the backend's answer.
        function go(v, open, data) {
            open(v)
            v.driveData = data
            return v
        }
        function view(props) {
            // Made here, so its type loads inside the test, where a warning
            // fails it.
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/OneDriveView.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const v = createTemporaryObject(c, top, Object.assign({ width: 1200, height: 800 }, props))
            verify(v)
            return v
        }
        // The visible items drawn for a model entry whose `key` is `value`.
        function drawn(item, key, value) {
            let n = 0
            const walk = it => {
                if (!it.visible) return
                if (it.modelData !== undefined && it.modelData !== null && it.modelData[key] === value) n++
                for (const k of it.children) walk(k)
            }
            walk(item)
            return n
        }

        function test_folder_list_and_tiles() {
            failOnWarning(bad)
            const v = go(view({}), v => { v.open("myfiles"); v.openFolder("Work", "d1", "w") },
                { view: "folder", drive_id: "d1", item_id: "w", items: files,
                  filters: [{ field: "Editor", values: ["Ada"], labels: ["Ada"] }] })
            // The breadcrumb (crumb), the rows (frow) and the filter's chip.
            tryVerify(() => drawn(v, "name", "Work") > 0, 2000, "the breadcrumb's Work")
            verify(drawn(v, "name", "My files") > 0, "the breadcrumb's My files")
            tryVerify(() => drawn(v, "name", "Budget.xlsx") > 0, 2000, "Budget.xlsx's row")
            verify(drawn(v, "name", "Plans") > 0, "Plans's row")
            verify(!!findChip(v, "Ada"), "the Editor filter's Ada chip")
            v.setViewForTest("tiles")
            tryVerify(() => v.tilesShown, 1000)
            tryVerify(() => drawn(v, "name", "Budget.xlsx") > 0, 2000, "Budget.xlsx's tile")
        }
        function findChip(item, label) {
            if (item.visible && item.label === label && item.person !== undefined) return item
            for (const k of item.children) { const f = findChip(k, label); if (f) return f }
            return null
        }

        function test_home_list() {
            failOnWarning(bad)
            const v = go(view({}), v => v.open("recent"), { view: "recent", items: files })
            tryVerify(() => drawn(v, "name", "Budget.xlsx") > 0, 2000, "Home's Budget.xlsx")
        }

        function test_libraries() {
            failOnWarning(bad)
            const v = go(view({}), v => v.open("libraries"), { view: "libraries",
                libraries: [{ name: "Documents", site: "Contoso", drive_id: "d9" }] })
            tryVerify(() => drawn(v, "name", "Documents") > 0, 2000, "the Documents library")
        }

        function test_people_chips() {
            failOnWarning(bad)
            const v = go(view({}), v => v.open("people"), { view: "people",
                people: [{ id: "p1", name: "Ada", items: files }] })
            // FileChips' entries are {f, max}: the chip for Budget.xlsx.
            tryVerify(() => {
                let n = 0
                const walk = it => { if (it.visible && it.f !== undefined && it.f && it.f.name === "Budget.xlsx") n++; for (const k of it.children) walk(k) }
                walk(v)
                return n > 0
            }, 2000, "Ada's Budget.xlsx chip")
        }
    }
}
