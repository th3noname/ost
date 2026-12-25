// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// Settings (SettingsView.qml) with its component behaviour bound and its
// backends read through the Backends registry (TASK-0782): its rows read
// their model data through their own ids, and a search result is a
// SearchHit. Each page draws, Notifications and activity's three type
// cards are there, and a search lists its results and opens the one picked,
// none of it with a name that doesn't resolve or a required property left
// unset: what binding the components wrongly shows as. (The stand-in
// backends answer their JSON reads with nothing, so the pages' own
// TypeErrors about missing data are expected here and not checked.)
Item {
    id: top
    width: 1100
    height: 800

    // What SettingsView reads from Main.qml's context: the theme, the
    // backends (the registry's members are this test's stand-ins) and the
    // main window's own objects.
    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ ecsSetting: "", numericDate: "", picture: "", appPicture: "" }) }
    SettingsBackend {
        id: settingsBackend
        mockReturns: ({ settingsSearch: JSON.stringify([
            { category: "appearance", id: "theme", section: "theme", label: "Theme", accessible: "Theme, Appearance and accessibility" },
            { category: "notifications", id: "sound", section: "sound", label: "Notification sound", accessible: "Notification sound, Notifications and activity" }
        ]) })
    }
    ChatBackend { id: chatBackend }
    CallBackend { id: callBackend; mockReturns: ({ audioDevices: "{\"inputs\":[],\"outputs\":[]}", betterTogetherDevices: "[]" }) }
    AppHostBackend { id: appHostBackend }
    FilesBackend { id: filesBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.settings = settingsBackend
        Backends.chat = chatBackend
        Backends.call = callBackend
        Backends.appHost = appHostBackend
        Backends.files = filesBackend
    }
    QtObject {
        id: window
        property var copilotState: ({})
        property bool copilotInstalled: false
        property bool darkCallSetting: false
        property bool appBarNames: true
        property bool appBarAutoCollapse: false
        property bool splitView: false
        property bool singlePointReordering: false
        property string plansUrl: ""
        property var md: null
        property Item activeFocusItem: null
    }
    QtObject {
        id: videoEffects
        property real brightness: 0
        property bool denoising: false
        property color detectedColor: "green"
        property bool greenScreen: false
        property color greenScreenColor: "green"
        property bool greenScreenShown: false
        property bool mirror: true
        property bool softFocus: false
        function setBrightness(v) {}
        function setDenoising(v) {}
        function setGreenScreen(v) {}
        function setGreenScreenColor(v) {}
        function setMirror(v) {}
        function setSoftFocus(v) {}
    }
    QtObject { id: callWindow; property var meeting: null; function showMutedNotice() {} }
    QtObject { id: titleBar; property string presence: "Available" }

    TestCase {
        name: "SettingsViewRows"
        when: windowShown

        function view() {
            // Made here, so its type loads inside the test, where a warning
            // fails it.
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/SettingsView.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const v = createTemporaryObject(c, top, { width: 1100, height: 800 })
            verify(v)
            return v
        }
        function find(item, pred) {
            if (pred(item)) return item
            for (const k of item.children) { const f = find(k, pred); if (f) return f }
            return null
        }

        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign/

        function test_pages_draw() {
            failOnWarning(bad)
            const v = view()
            for (const p of v.pages) {
                v.page = p.key
                wait(0)
            }
        }

        function test_notification_type_cards() {
            failOnWarning(bad)
            const v = view()
            v.page = "notifications"
            const titles = ["Replies to followed threads and posts", "Likes and reactions", "Reminders"]
            for (const t of titles)
                tryVerify(() => !!find(v, i => i.visible && i.title === t), 1000, t)
        }

        function test_search_results() {
            failOnWarning(bad)
            const v = view()
            compare(v.searchUiForTest().results.length, 0)
            compare(v.searchForTest("theme").length, 2)
            tryVerify(() => v.searchUiForTest().results.length === 2, 3000, "two results drawn")
            // Each row's label comes from its SearchHit's modelData.
            const ui = v.searchUiForTest()
            compare(ui.results[0][2], "Theme")
            compare(ui.results[1][2], "Notification sound")
            v.pickResultForTest(1)
            compare(v.page, "notifications")
        }
    }
}
