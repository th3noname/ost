// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The Activity feed (ActivityView.qml) with its component behaviour bound
// and its theme read through the root's typed th (lint round 3b): the
// filter chips, a message's row and a missed call's row with its Call and
// Chat buttons draw from their own data, with no name that doesn't resolve
// and no required property left unset, which is how binding the
// components wrongly shows.
Item {
    id: top
    width: 900
    height: 800

    Ost.Theme { id: theme }
    // (Theme reads the regional formats from it.)
    Backend { id: backend; mockReturns: ({ regionalFormatsJson: "{}" }) }
    ChatBackend { id: chatBackend }
    SettingsBackend { id: settingsBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatBackend
        Backends.settings = settingsBackend
    }

    TestCase {
        name: "ActivityViewBoundRows"
        when: windowShown

        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign/
        function view(props) {
            // Made here, so its type loads inside the test, where a warning
            // fails it.
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/ActivityView.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const v = createTemporaryObject(c, top, Object.assign({ width: 900, height: 800 }, props))
            verify(v)
            return v
        }
        // The visible Text items drawn (their text, depth first).
        function texts(item) {
            const out = []
            const walk = it => {
                if (!it.visible) return
                if (it.text !== undefined && typeof it.text === "string" && it.text.length) out.push(it.text.replace(/<[^>]*>/g, ""))
                for (const k of it.children) walk(k)
            }
            walk(item)
            return out
        }

        function test_chips_and_rows_draw_through_their_ids() {
            failOnWarning(bad)
            const v = view({ items: [
                { id: "a1", kind: "mention", title: "Ada Lovelace", preview: "OST ships today", time: "2026-12-23T10:00:00Z", unread: true, context: "OST chat", channel: "", emoji: "" },
                { id: "a2", kind: "missedCall", title: "Bo Chen", preview: "", time: "2026-12-23T09:00:00Z", unread: false, context: "", channel: "", emoji: "" }
            ] })
            waitForRendering(v)
            const t = texts(v)
            for (const want of ["Unread", "@Mentions", "Tag mentions", "Ada Lovelace", "OST ships today", "Bo Chen", "Call", "Chat"])
                verify(t.some(x => x.indexOf(want) >= 0), want + " drawn: " + t)
        }
    }
}
