// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// Search's results (SearchView.qml) with its component behaviour bound and
// its backends read through the Backends registry (TASK-0782, TASK-0846):
// each result is a ResultRow that loads the card its kind names, and the
// card reads the row from it. Each tab's cards draw from a search page,
// with no name that doesn't resolve and no required property left unset;
// a channel card's Copy link and Open in new window act on its channel,
// and a meeting the user doesn't organize offers Chat, by name too.
Item {
    id: top
    width: 1200
    height: 900

    Ost.Theme { id: theme }
    Backend { id: backend }
    ChatBackend { id: chatBackend }
    SettingsBackend { id: settingsBackend }
    FilesBackend { id: filesBackend }
    CallBackend { id: callBackend }
    AppHostBackend { id: appHostBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatBackend
        Backends.settings = settingsBackend
        Backends.files = filesBackend
        Backends.call = callBackend
        Backends.appHost = appHostBackend
    }

    TestCase {
        name: "SearchViewRows"
        when: windowShown

        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign/
        readonly property var page: ({
            terms: ["plan"],
            messages: { hits: [] },
            people: [{ mri: "8:orgid:a", name: "Ada Plan", mail: "ada@example.com", upn: "ada@example.com" }],
            chats: [{ thread: "19:chat1@thread.v2", name: "Plan chat", members: [], last_message: { time: "2026-12-20T10:00:00Z" } }],
            channels: [{ thread: "19:chan1@thread.tacv2", name: "Planning", team: "Contoso", group: "g1" }],
            events: [{ subject: "Plan review", start: "2026-12-20T10:00:00Z", end: "2026-12-20T11:00:00Z", join_url: "https://teams.microsoft.com/l/meetup-join/x", is_organizer: false }],
            files: { hits: [] }
        })

        function view(tab) {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/SearchView.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const v = createTemporaryObject(c, top, { width: 1200, height: 900, query: "plan", tab: tab })
            verify(v)
            chatBackend.searchPageJson = JSON.stringify({ key: v.key, page: page })
            tryVerify(() => v.rowsForTest().length > 0, 2000, "rows for " + tab)
            return v
        }
        // The drawn card whose `prop` is the row's entry with `name`.
        function card(scope, prop, name) {
            if (!scope.visible) return null
            if (scope[prop] && scope[prop].name === name && scope.row !== undefined) return scope
            for (const k of scope.children) { const f = card(k, prop, name); if (f) return f }
            return null
        }
        function texts(scope, out) {
            out = out || []
            if (scope.visible && typeof scope.text === "string" && scope.text) out.push(scope.text)
            for (const k of scope.children) texts(k, out)
            return out
        }
        function find(scope, pred) {
            if (pred(scope)) return scope
            for (const k of scope.children) { const f = find(k, pred); if (f) return f }
            return null
        }

        function test_channel_card_actions() {
            failOnWarning(bad)
            const v = view("channels")
            let c = null
            tryVerify(() => !!(c = card(v, "c", "Planning")), 2000, "the Planning card")
            backend.mockCalls = []
            const copy = find(c, i => i.label === "Copy link" && i.clicked !== undefined)
            verify(copy, "Copy link")
            copy.clicked()
            const call = backend.mockCalls.find(x => x[0] === "copyText")
            verify(call, "copyText called")
            compare(call[1], "https://teams.microsoft.com/l/channel/" + encodeURIComponent("19:chan1@thread.tacv2") + "/Planning?groupId=g1")
            const opened = []
            v.openChatWindow.connect((id, name) => opened.push([id, name]))
            find(c, i => i.label === "Open chat in new window" && i.clicked !== undefined).clicked()
            compare(opened, [["19:chan1@thread.tacv2", "Planning"]])
        }

        function test_people_chats_and_headings() {
            failOnWarning(bad)
            for (const [tab, prop, name] of [["people", "p", "Ada Plan"], ["groupchats", "c", "Plan chat"]]) {
                const v = view(tab)
                tryVerify(() => !!card(v, prop, name), 2000, name)
            }
            // All: the carousels and their "More …" links, read from their rows.
            const all = view("all")
            tryVerify(() => texts(all).indexOf("More people") >= 0, 2000, "More people")
            verify(texts(all).indexOf("More channels") >= 0, "More channels")
        }

        function test_meeting_chat_button() {
            failOnWarning(bad)
            const v = view("meetings")
            let c = null
            tryVerify(() => !!(c = find(v, i => i.visible && i.e !== undefined && i.e && i.e.subject === "Plan review" && i.row !== undefined)), 2000, "the meeting card")
            const b = find(c, i => i.chat !== undefined && i.Accessible.name !== undefined && i.Accessible.role === Accessible.Button)
            verify(b, "the Chat button")
            compare(b.chat, true)
            compare(b.Accessible.name, "Chat with participants, Plan review")
        }
    }
}
