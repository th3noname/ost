// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// What a screen reader hears at the stops Tab and F6 land on (TASK-1109,
// test-infra's walk on 2026-12-24): a system row read its rich text as its
// name ('<a href="ost:person:0" ...>Ada</a> added ...'), and the
// conversation header's picture, the chat list's buttons, the title bar's
// Search and the calendar's side pane had no name or no role (role 0).
// Every name is words, every stop has a role. Offscreen
// (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 1200
    height: 800

    // What these read from Main.qml's context.
    Ost.Theme { id: theme }
    // (Theme reads the regional formats from it: a call row's time.)
    Backend { id: backend; mockReturns: ({ regionalFormatsJson: JSON.stringify({ shortTime: "h:mm AP", longTime: "h:mm:ss AP", shortDate: "M/d/yyyy", shortDateNoYear: "M/d", longDate: "dddd, MMMM d, yyyy", longDateNoYear: "dddd, MMMM d" }) }) }
    ChatBackend { id: chatBackend }
    SettingsBackend { id: settingsBackend }
    CalendarBackend { id: calendarBackend }
    AppHostBackend { id: appHostBackend }
    // (The Backends registry, as Main.qml fills it: Theme reads the regional
    // formats through it, a call row's time.)
    Component.onCompleted: {
        Backends.core = backend; Backends.chat = chatBackend; Backends.settings = settingsBackend
        Backends.calendar = calendarBackend; Backends.appHost = appHostBackend
    }

    Ost.QuickMessageSender { id: sender; chats: chatBackend; me: "8:orgid:me" }

    TestCase {
        name: "AccessibleNames"
        when: windowShown

        function find(item, pred) {
            if (!item) return null
            if (pred(item)) return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; i++) {
                const f = find(kids[i], pred)
                if (f) return f
            }
            return null
        }
        function noMarkup(name, what) {
            verify(!/<\/?[A-Za-z][^>]*>/.test(name), what + " reads no tags: " + name)
            verify(!/&(#?[A-Za-z0-9]+);/.test(name), what + " reads no character references: " + name)
        }
        function aStop(item, what) {
            verify(item, what)
            verify(String(item.Accessible.name).trim() !== "", what + " has a name")
            verify(item.Accessible.role !== 0, what + " has a role (" + item.Accessible.role + ")")
            noMarkup(String(item.Accessible.name), what)
        }

        function conversation(messages) {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/Conversation.qml"))
            compare(c.status, Component.Ready, c.errorString())
            return createTemporaryObject(c, root, { width: 900, height: 700, chatId: "19:group@thread.v2",
                                                    chatName: "Project night", isGroup: false, messages: messages })
        }
        // Each shown row's name by its message id.
        function rowNames(conv) {
            const list = conv.listForTest()
            const out = {}
            for (let i = 0; i < list.count; i++) {
                const it = list.itemAtIndex(i)
                if (it && it.isRow) out[it.modelData.id] = String(it.Accessible.name)
            }
            return out
        }

        function test_a_system_row_reads_its_words_not_its_markup() {
            const now = Date.now() / 1000
            const conv = conversation([
                { id: "1", kind: "event", text: "Ada Lovelace added Grace Hopper to the chat.", time: now - 60, sender: "",
                  event: { kind: "MembersAdded", people: [{ name: "Ada Lovelace", mri: "8:orgid:a" }, { name: "Grace Hopper", mri: "8:orgid:g" }] } },
                { id: "2", kind: "event", text: "Notes have been created in this chat.", time: now - 50, sender: "",
                  event: { kind: "NotesCreated" } },
                { id: "3", kind: "event", text: "Bea added Planner here.", time: now - 40, sender: "",
                  event: { kind: "AddCustomApp", value: "Planner" } },
                { id: "4", kind: "message", text: "See you there", time: now - 30, sender: "Bea", sender_mri: "8:orgid:b" },
                // "Call ended&nbsp;<b>1h 2m</b>" on screen.
                { id: "5", kind: "call", text: "", call_state: "ended", call_seconds: 3720, time: now - 20, sender: "Bea", sender_mri: "8:orgid:b" }
            ])
            const list = conv.listForTest()
            tryVerify(() => list.count === 5 && Object.keys(rowNames(conv)).length === 4, 3000, "the rows are shown")
            const names = rowNames(conv)
            for (const id in names) noMarkup(names[id], "system row " + id)
            compare(names["1"], "Ada Lovelace added Grace Hopper to the chat.")
            compare(names["2"], "Notes have been created in this chat.")
            compare(names["3"], "Bea added Planner here.")
            verify(names["5"].indexOf("Call ended") === 0, names["5"])
        }

        // Text that isn't markup comes back whole: only text shown as markup
        // (escaped before) goes through theme.plain.
        function test_a_name_that_looks_like_markup_is_read_whole() {
            const now = Date.now() / 1000, odd = "R&D <Test>"
            const conv = conversation([
                // Shown as plain text (no people to link).
                { id: "1", kind: "event", text: odd + " renamed the chat.", time: now - 60, sender: "", event: { kind: "ThreadRenamed" } },
                // Shown as rich text (the person a link).
                { id: "2", kind: "event", text: odd + " added Grace Hopper to the chat.", time: now - 50, sender: "",
                  event: { kind: "MembersAdded", people: [{ name: odd, mri: "8:orgid:t" }, { name: "Grace Hopper", mri: "8:orgid:g" }] } },
                // A call row (styled text).
                { id: "3", kind: "call", text: "", call_state: "started", call_huddle: true, time: now - 40, sender: odd, sender_mri: "8:orgid:t" }
            ])
            conv.chatName = odd
            const list = conv.listForTest()
            tryVerify(() => list.count === 3 && Object.keys(rowNames(conv)).length === 3, 3000, "the rows are shown")
            const names = rowNames(conv)
            compare(names["1"], odd + " renamed the chat.")
            compare(names["2"], odd + " added Grace Hopper to the chat.")
            verify(names["3"].indexOf(odd + " started a meeting.") >= 0, names["3"])
            conv.focusHeader()
            tryVerify(() => !!conv.Window.activeFocusItem, 1000, "the header's picture has the keyboard")
            compare(String(conv.Window.activeFocusItem.Accessible.name), "Profile picture of " + odd + ".")
        }

        function test_the_conversation_headers_picture_is_a_named_stop() {
            const conv = conversation([])
            conv.focusHeader()
            tryVerify(() => !!conv.Window.activeFocusItem, 1000, "the header's picture has the keyboard")
            aStop(conv.Window.activeFocusItem, "the conversation header's picture")
            verify(String(conv.Window.activeFocusItem.Accessible.name).indexOf("Project night") >= 0)
        }

        function test_the_chat_lists_header_buttons_are_buttons() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/ChatList.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const list = createTemporaryObject(c, root, { width: 420, height: 700 })
            list.focusHeader()
            tryVerify(() => !!list.Window.activeFocusItem, 1000, "··· has the keyboard")
            aStop(list.Window.activeFocusItem, "More list options")
        }

        function test_the_title_bars_search_is_an_editable_text() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/TitleBar.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const bar = createTemporaryObject(c, root, { width: 1200, quickSender: sender })
            verify(bar.searchFieldItem)
            aStop(bar.searchFieldItem, "Search")
            compare(bar.searchFieldItem.Accessible.role, Accessible.EditableText)
        }

        function test_the_calendars_side_pane_is_a_named_stop() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/CalendarView.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const cal = createTemporaryObject(c, root, { width: 1200, height: 800, events: [] })
            const pane = find(cal, x => x instanceof Flickable && x.anchors.rightMargin === 1)
            verify(pane, "the side pane")
            aStop(pane, "the calendar's side pane")
        }
    }
}
