// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The title bar search's suggestions (SearchSuggest.qml) with their
// component behaviour bound and the backends read through the Backends
// registry (lint round 3b): the scope pills, the People row's cells, a
// recent image, and each kind of row (a person, a chat, a message, an
// event, Ask Copilot, a slash command, More apps) draw from the data their
// Loader hands them, with no name that doesn't resolve and no required
// property left unset, which is how binding the components wrongly shows.
Item {
    id: top
    width: 700
    height: 900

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
        name: "SearchSuggestBoundRows"
        when: windowShown

        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign/
        function suggest(props) {
            // Made here, so its type loads inside the test, where a warning
            // fails it.
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/SearchSuggest.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const s = createTemporaryObject(c, top, Object.assign({ width: 664, maxHeight: 900 }, props))
            verify(s)
            return s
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

        function test_cells_and_pills_with_nothing_typed() {
            failOnWarning(bad)
            const s = suggest({ local: [
                { id: "PEOPLE", title: "People", items: [{ kind: "person", name: "Ada Lovelace", plain_name: "Ada Lovelace", mri: "8:orgid:a" }] },
                { id: "IMAGES", title: "Recent images", items: [{ kind: "image", src: "", title: "Whiteboard" }] }
            ] })
            waitForRendering(s)
            const t = texts(s)
            verify(t.indexOf("Messages") >= 0, "the scope pills: " + t)
            verify(t.some(x => x.indexOf("Ada") >= 0), "the person's cell: " + t)
            verify(t.indexOf("Recent images") >= 0, "the images group: " + t)
        }

        function test_every_kind_of_row_when_typed() {
            failOnWarning(bad)
            const s = suggest({ query: "ost", local: [
                { id: "TOPHITS", title: "", items: [
                    { kind: "chat", title: "OST chat", thread: "19:a@thread.v2" },
                    { kind: "copilot", title: "ost plans" }] },
                { id: "MESSAGES", title: "Recent messages", items: [
                    { kind: "message", title: "OST is here", sender: "Bo", sender_mri: "8:orgid:b", thread: "19:a@thread.v2", time: "2026-12-23T10:00:00Z", topic: "", channel: "" }] },
                { id: "MEETINGS", title: "Meetings", items: [
                    { kind: "event", title: "OST sync", who: "Ada", start: "2026-12-23T10:00:00Z", end: "2026-12-23T10:30:00Z" }] },
                { id: "SLASH", title: "", items: [
                    { kind: "slash", name: "available", title: "Set your status to Available" },
                    { kind: "moreapps", title: "More apps" }] }
            ] })
            waitForRendering(s)
            const t = texts(s)
            for (const want of ["OST chat", "OST is here", "OST sync", "/available", "More apps", "Ask Copilot about ost plans"])
                verify(t.some(x => x.indexOf(want) >= 0), want + " drawn: " + t)
            verify(t.indexOf("Recent messages") >= 0, "a group's heading: " + t)
        }
    }
}
