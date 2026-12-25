// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// Discover (DiscoverView.qml) with its component behaviour bound and its
// backends read through the Backends registry (TASK-0782): a feed page's
// posts become cards, each card's "Is this useful?" buttons draw from their
// own model data, and No asks for the reason with "Tell us why", with no
// name that doesn't resolve and no required property left unset.
Item {
    id: top
    width: 1100
    height: 900

    // What Discover reads from Main.qml's context: the theme and the
    // backends (the registry's members are this test's stand-ins).
    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ picture: "", numericDate: "" }) }
    ChatBackend { id: chatBackend; mockReturns: ({ sendRefusal: "" }) }
    AppHostBackend { id: appHostBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatBackend
        Backends.appHost = appHostBackend
    }
    // Main.qml's chat list, which the cards' menus read.
    QtObject { id: chatStore; property var list: [] }

    Component { id: viewC; Ost.DiscoverView { width: 1100; height: 900; visible: false } }

    TestCase {
        name: "DiscoverViewRows"
        when: windowShown
        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign/

        function find(item, pred, seen) {
            if (!item || seen.has(item) || item.visible === false) return null
            seen.add(item)
            if (pred(item)) return item
            const d = item instanceof Item || item.contentItem !== undefined ? (item.data || []) : []
            for (let k = 0; k < d.length; k++) { const r = find(d[k], pred, seen); if (r) return r }
            if (item.contentItem) return find(item.contentItem, pred, seen)
            return null
        }
        function button(v, label) { return find(v, i => i.modelData !== undefined && i.modelData && i.modelData.label === label && i.text === label, new Set()) }

        function test_cards_and_feedback_buttons() {
            failOnWarning(bad)
            const v = createTemporaryObject(viewC, top)
            verify(v)
            v.visible = true
            tryVerify(() => v.loading, 2000, "showing Discover loads its feed")
            chatBackend.channelActionResult = JSON.stringify({ op: "discover-feed", req: v.feedReq, ok: true, data: { req: v.feedReq, items: [
                { feedback_id: "f1", channel_id: "19:c1@thread.tacv2", post_id: "p1", team_thread: "", team_group_id: "" },
                { feedback_id: "f2", channel_id: "19:c2@thread.tacv2", post_id: "p2", team_thread: "", team_group_id: "" }
            ] } })
            tryCompare(v.itemsForTest(), "length", 2)
            tryVerify(() => !!button(v, "Yes") && !!button(v, "No"), 2000, "a card draws its Yes and No from their model data")
            const no = button(v, "No")
            mouseClick(no)
            tryVerify(() => !!button(v, "Tell us why"), 2000, "No turns into Tell us why")
            verify(chatBackend.mockCalls.some(c => c[0] === "channelAction" && c[1] === "discover-feedback"), "No sends the feedback")
        }
    }
}
