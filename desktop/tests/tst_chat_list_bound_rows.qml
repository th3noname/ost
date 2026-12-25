// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The chat list (ChatList.qml) with its component behaviour bound and its
// backends read through the Backends registry (lint round 3b): its rows
// reach their data through their own ids and the typed row Loader. Chats,
// a team with its channel, the quick views and Chats' See more each draw
// their row with no name that doesn't resolve and no required property
// left unset, which is how binding the components wrongly shows.
Item {
    id: top
    width: 420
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
        name: "ChatListBoundRows"
        when: windowShown

        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign|RowLoader/
        function chat(i) {
            return { id: "19:c" + i + "@thread.v2", title: "Chat " + i, kind: "group", time: "2026-12-23T10:0" + (i % 10) + ":00Z", unread: i === 1, preview: "Hello " + i }
        }
        function list(props) {
            // Made here, so its type loads inside the test, where a warning
            // fails it.
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/ChatList.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const l = createTemporaryObject(c, top, Object.assign({ width: 420, height: 900 }, props))
            verify(l)
            return l
        }

        function test_rows_draw_through_their_ids() {
            failOnWarning(bad)
            const chats = []
            for (let i = 1; i <= 60; i++) chats.push(chat(i))
            const team = { id: "t1", name: "OST Team", thread_id: "19:t1@thread.tacv2", channels: [{ id: "19:ch1@thread.tacv2", name: "General", unread: true, shown: true }] }
            const l = list({ chats: chats, teams: [team] })
            waitForRendering(l)
            // A chat's row (its id), a channel's (ch:) and the team's header.
            tryVerify(() => !!l.rowsForTest[chats[0].id], 3000, "a chat's row")
            const row = l.rowsForTest[chats[0].id]
            compare(row.chat.title, "Chat 1", "the row's chat, handed through the row Loader")
            verify(Object.keys(l.rowsForTest).some(k => k.startsWith("ch:")), "a channel's row: " + Object.keys(l.rowsForTest))
            verify(Object.keys(l.rowsForTest).some(k => k.startsWith("team")), "the team's header: " + Object.keys(l.rowsForTest))
            // The quick views (slices) and Chats' See more.
            verify(Object.keys(l.rowsForTest).some(k => k.startsWith("slice:")), "a quick view: " + Object.keys(l.rowsForTest))
            verify(Object.keys(l.rowsForTest).some(k => k.startsWith("seeMore:")), "See more: " + Object.keys(l.rowsForTest))
        }
    }
}
