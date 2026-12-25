// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// Manage apps (ManageAppsView.qml) with its component behaviour bound and
// its backends read through the Backends registry (TASK-0782): each app's
// row and, opened, each place it's installed in draw their own model data
// (an app's name, a team's name, "Personal app"), with no name that doesn't
// resolve and no required property left unset.
Item {
    id: top
    width: 1000
    height: 700

    // What the view reads from Main.qml's context: the theme and the
    // backends (the registry's members are this test's stand-ins).
    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ appPicture: "" }) }
    AppHostBackend { id: appHostBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.appHost = appHostBackend
    }

    Component { id: viewC; Ost.ManageAppsView { width: 1000; height: 700 } }

    TestCase {
        name: "ManageAppsViewRows"
        when: windowShown
        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign/

        function texts(item, out) {
            if (item.visible === false) return out
            if (item.text !== undefined && typeof item.text === "string" && item.text !== "") out.push(item.text)
            for (const c of item.children) texts(c, out)
            if (item.contentItem && item.contentItem !== item) texts(item.contentItem, out)
            return out
        }

        function test_rows_and_places_draw() {
            failOnWarning(bad)
            const v = createTemporaryObject(viewC, top)
            verify(v)
            v.apps = [
                { id: "a1", name: "Polls", icon: "", link: "https://example.invalid/polls", personal: true, teams: [{ thread: "19:t1@thread.tacv2", name: "Design Team" }] },
                { id: "a2", name: "Whiteboard", icon: "", link: "", personal: false, teams: [{ thread: "19:t2@thread.tacv2", name: "Ops" }] }
            ]
            compare(v.rowsForTest(), ["Polls", "Whiteboard"])
            verify(v.expandForTest("Polls"))
            tryVerify(() => texts(v, []).indexOf("Design Team") >= 0, 2000, "an opened app lists the team it's in")
            const t = texts(v, [])
            verify(t.indexOf("Polls") >= 0, "the app's row draws its name")
            verify(t.indexOf("Whiteboard") >= 0, "the second app's row draws its name")
            verify(t.indexOf("Personal app") >= 0, "a personal app lists Personal app")
        }
    }
}
