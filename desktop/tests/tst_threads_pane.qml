// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A Threads channel's list of threads (ThreadsPane.qml) with its component
// behaviour bound and its backends read through the Backends registry
// (TASK-0782): each thread's row draws its own root message, its replies'
// count, its last reply's time and its repliers, with no name that doesn't
// resolve and no required property left unset.
Item {
    id: top
    width: 500
    height: 700

    // What the pane reads from Main.qml's context: the theme and the
    // backends (the registry's members are this test's stand-ins).
    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ picture: "" }) }
    ChatBackend { id: chatBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatBackend
    }

    // The channel's conversation, as far as the list reads it.
    Item {
        id: convo
        property bool threadsLayout: true
        property var messages: [
            { id: "m1", text: "Release plan\nwith details", thread_replies: 2, thread_last: "2026-12-23T10:00:00Z", thread_last_sender: "Ana",
              thread_repliers: [{ mri: "8:orgid:a", name: "Ana Lee" }, { mri: "8:orgid:b", name: "Bo Chen" }] },
            { id: "m2", text: "Lunch?", thread_replies: 1, thread_last: "2026-12-22T10:00:00Z", thread_last_sender: "Bo",
              thread_repliers: [{ mri: "8:orgid:b", name: "Bo Chen" }] },
            { id: "m3", text: "No replies here", thread_replies: 0 }
        ]
        function threadStarters(m) { return m }
        function stamp(s) { return "stamp " + s.slice(5, 10) }
    }

    Component { id: paneC; Ost.ThreadsPane { width: 500; height: 700; host: convo } }

    TestCase {
        name: "ThreadsPaneRows"
        when: windowShown
        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign/

        function texts(item, out, seen) {
            if (!item || seen.has(item) || item.visible === false) return out
            seen.add(item)
            if (typeof item.text === "string" && item.text !== "") out.push(item.text)
            for (const c of (item.data || [])) texts(c, out, seen)
            if (item.contentItem) texts(item.contentItem, out, seen)
            return out
        }
        function avatars(item, out, seen) {
            if (!item || seen.has(item) || item.visible === false) return out
            seen.add(item)
            if (item.photoId !== undefined && item.name !== undefined && item.size !== undefined) out.push(item.name)
            for (const c of (item.data || [])) avatars(c, out, seen)
            if (item.contentItem) avatars(item.contentItem, out, seen)
            return out
        }

        function test_rows_draw_their_threads() {
            failOnWarning(bad)
            const p = createTemporaryObject(paneC, top)
            verify(p)
            compare(p.threads.length, 2, "only threads with replies are listed")
            tryVerify(() => texts(p, [], new Set()).indexOf("Release plan") >= 0, 2000, "a row draws its root message's first line")
            const t = texts(p, [], new Set())
            verify(t.indexOf("Lunch?") >= 0, "the second row draws its message")
            verify(t.indexOf("stamp 12-23") >= 0 && t.indexOf("stamp 12-22") >= 0, "each row draws its last reply's time")
            const a = avatars(p, [], new Set())
            verify(a.indexOf("Ana Lee") >= 0 && a.indexOf("Bo Chen") >= 0, "the repliers are drawn: " + JSON.stringify(a))
        }
    }
}
