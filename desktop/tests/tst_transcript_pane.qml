// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The in-meeting Transcript pane (TranscriptPane.qml) draws its rows with
// the file's component behaviour bound (TASK-0782): its list's header and
// rows read the pane's own properties through `root` and the typed theme.
// A start, two lines from the same speaker and one from another: the first
// line of a run has the name and time, the next one doesn't, an event row
// is 31 tall, and nothing warns while they're drawn.
Item {
    // The views read their backends through the Backends registry
    // (TASK-0846): its members are these stand-ins.
    Component.onCompleted: { Backends.core = backend }

    id: top
    width: 360
    height: 700

    // What TranscriptPane and its avatars read from Main.qml's context (the
    // backend's QML stand-in).
    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ regionalFormatsJson: JSON.stringify({ shortTime: "h:mm AP", longTime: "h:mm:ss AP", shortDate: "M/d/yyyy" }) }) }

    TestCase {
        name: "TranscriptPaneRows"
        when: windowShown

        function pane(entries) {
            // Made here, so its type loads inside the test, where a warning
            // fails it.
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/TranscriptPane.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const p = createTemporaryObject(c, top, {
                width: 360, height: 700, meId: "8:orgid:me", meName: "Me",
                roster: [{ id: "8:orgid:a", name: "Ada" }, { id: "8:teamsvisitor:b", name: "Bo", guest: true }],
                entries: entries
            })
            verify(p)
            return p
        }
        function find(item, pred) {
            if (pred(item)) return item
            for (const k of item.children) { const f = find(k, pred); if (f) return f }
            return null
        }
        function rows(p) {
            const list = find(p, i => i.toString().indexOf("ListView") === 0 || (i.contentItem !== undefined && i.count !== undefined && i.delegate !== undefined))
            verify(list, "the transcript list")
            return list
        }

        function test_rows_draw_with_names_and_times() {
            failOnWarning(/ReferenceError|TypeError|is not defined|Cannot read/)
            const t = Date.UTC(2026, 11, 24, 3, 30)
            const p = pane([
                { id: "1", kind: "start", userId: "8:orgid:a", name: "", text: "", atMs: t },
                { id: "2", kind: "speech", userId: "8:orgid:a", name: "", text: "Hello", atMs: t + 1000, isFinal: true },
                { id: "3", kind: "speech", userId: "8:orgid:a", name: "", text: "Again", atMs: t + 2000, isFinal: true },
                { id: "4", kind: "speech", userId: "8:teamsvisitor:b", name: "", text: "Hi", atMs: t + 3000, isFinal: true }
            ])
            const list = rows(p)
            tryCompare(list, "count", 4)
            list.forceLayout()
            const items = []
            for (let i = 0; i < 4; i++) {
                const r = list.itemAtIndex(i)
                verify(r, "row " + i)
                items.push(r)
            }
            // A start or stop: 9 + 20 + 2.
            compare(items[0].height, 31)
            compare(items[0].speech, false)
            // Ada's first line has the header; her next one doesn't; Bo's does.
            compare(items[1].first, true)
            compare(items[2].first, false)
            compare(items[3].first, true)
            compare(items[1].textTop, 30.53)
            compare(items[2].textTop, 9.2)
            // The names come from the roster through the pane (root.nameOf).
            compare(p.nameOf(items[1].modelData), "Ada")
            verify(p.isGuest("8:teamsvisitor:b"))
            // The list's header ("AI-generated content may be incorrect") shows with rows.
            verify(list.headerItem && list.headerItem.visible)
        }
    }
}
