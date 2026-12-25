// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The Store (StoreView.qml) with its component behaviour bound and its
// backends read through the Backends registry (TASK-0782): the home feed's
// sections and their app cards (with a certified app's mark), and the
// Featured menu's entries, each draw their own model data, with no name
// that doesn't resolve and no required property left unset.
Item {
    id: top
    width: 1300
    height: 900

    // What the Store reads from Main.qml's context: the theme and the
    // backends (the registry's members are this test's stand-ins).
    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ appPicture: "", picture: "" }) }
    SettingsBackend { id: settingsBackend; mockReturns: ({ setting: "" }) }
    AppHostBackend { id: appHostBackend }
    ChatBackend { id: chatBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.settings = settingsBackend
        Backends.appHost = appHostBackend
        Backends.chat = chatBackend
    }

    // Main.qml's chat list, which the Store's dialogs read.
    QtObject { id: chatStore; property var list: [] }

    Component { id: viewC; Ost.StoreView { width: 1300; height: 900 } }

    TestCase {
        name: "StoreViewRows"
        when: windowShown
        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign/

        // The visible text under `item`, popups' content included.
        function texts(item, out, seen) {
            if (!item || seen.has(item) || item.visible === false) return out
            seen.add(item)
            if (typeof item.text === "string" && item.text !== "") out.push(item.text)
            for (const c of (item.data || [])) texts(c, out, seen)
            if (item.contentItem) texts(item.contentItem, out, seen)
            return out
        }
        function shown(v) { return texts(v, [], new Set()) }
        function marks(item, out, seen) {
            if (!item || seen.has(item)) return out
            seen.add(item)
            if (item.name === "shield-checkmark-20") out.push(item)
            for (const c of (item.data || [])) marks(c, out, seen)
            if (item.contentItem) marks(item.contentItem, out, seen)
            return out
        }

        function test_feed_and_menu_draw_their_rows() {
            failOnWarning(bad)
            const v = createTemporaryObject(viewC, top)
            verify(v)
            v.reply = {
                feed: [
                    { title: "Popular apps", description: "", apps: [
                        { id: "p1", name: "Polls", short: "Quick polls", icon: "", features: ["Certified"], count: 0 },
                        { id: "w1", name: "Whiteboard", short: "Draw together", icon: "", features: [], count: 0 }] },
                    { title: "Made for meetings", description: "", apps: [{ id: "m1", name: "Agenda", short: "Plan it", icon: "", features: [], count: 0 }] }
                ],
                featured: [[{ id: "top", title: "Top picks", icon: "" }], [{ id: "new", title: "New this week", icon: "" }]],
                categories: [{ id: "prod", title: "Productivity", icon: "" }]
            }
            tryVerify(() => shown(v).indexOf("Whiteboard") >= 0, 2000, "a section draws its app cards")
            const t = shown(v)
            verify(t.indexOf("Popular apps") >= 0, "a section draws its title")
            verify(t.indexOf("Made for meetings") >= 0, "the second section draws its title")
            verify(t.indexOf("Polls") >= 0 && t.indexOf("Agenda") >= 0, "every app card draws its name")
            compare(marks(v, [], new Set()).length, 1, "the certified app's card draws its mark")
            v.menuForTest("featured")
            tryVerify(() => shown(v).indexOf("New this week") >= 0, 2000, "the Featured menu lists its entries")
            verify(shown(v).indexOf("Top picks") >= 0)
            v.closeDeviceDialogsForTest()
        }
    }
}
