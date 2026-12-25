// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The search results page's All tab with the real SearchView (TASK-0671), its
// backends the test stand-ins: given a page in the service's order (meetings
// first), the rows follow Teams' order with "Send feedback" on a row of its
// own; the People, Group chats and Channels carousels load (SearchCarousel.qml
// through the list's Loader), with no "Cannot …" or "is not a type" on the
// way; the tabs and results start at Teams' x for the page's width.
// Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 984
    height: 780

    // What SearchView reads: the theme from the window's context, the
    // backends through the Backends registry (TASK-0846), whose members are
    // these stand-ins.
    Ost.Theme { id: theme }
    Backend { id: backend }
    ChatBackend { id: chatBackend }
    SettingsBackend { id: settingsBackend }
    FilesBackend { id: filesBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatBackend
        Backends.settings = settingsBackend
        Backends.files = filesBackend
    }

    Component { id: viewC; Ost.SearchView { x: 68; width: 916; height: 732 } }

    function page() {
        const people = [], chats = [], channels = []
        for (let i = 0; i < 5; i++) people.push({ name: "OST Test " + i, mri: "8:orgid:" + i, mail: "ost-test" + i + "@example.com" })
        for (let i = 0; i < 3; i++) chats.push({ name: "OST chat " + i, thread: "19:c" + i + "@thread.v2", members: ["OST Test 2", "OST Test 3"], last_message: "2026-12-20T20:40:00Z" })
        for (let i = 0; i < 3; i++) channels.push({ name: "OST channel " + i, team: "OST Test Team", thread: "19:ch" + i + "@thread.tacv2", group: "" })
        // A meeting card: drawn with the page's Card (one row below the carousels).
        const events = [{ subject: "OST meeting", start: "2026-12-21T19:00:00Z", end: "2026-12-21T19:30:00Z", id: "e1" }]
        return { order: ["meetings", "people", "messages", "groupchats", "channels", "files"], terms: ["ost"],
                 people: people, chats: chats, channels: channels, events: events, communities: [],
                 messages: { hits: [], total: 0 }, files: { hits: [] }, images: { hits: [] } }
    }

    TestCase {
        name: "SearchViewAll"
        when: windowShown

        function init() {
            failOnWarning(/Cannot (override|assign|create|find)/)
            failOnWarning(/is not a type/)
            failOnWarning(/SearchCarousel\.qml.*(TypeError|ReferenceError)/)
        }

        function test_all_tab_teams_order_and_carousels() {
            const v = createTemporaryObject(viewC, root)
            verify(v)
            v.query = "ost"
            chatBackend.searchPageJson = JSON.stringify({ key: v.key, loading: false, page: root.page() })
            compare(v.rowsForTest().map(r => r.t), ["feedback", "carousel", "more", "carousel", "more", "carousel", "more", "heading", "event", "more"])
            compare(v.rowsForTest().filter(r => r.t === "carousel").map(r => r.kind), ["people", "groupchats", "channels"])
            tryVerify(() => findChild(v, "carousel-card") !== null, 3000, "the carousels' cards load")
            verify(findChild(v, "carousel-strip"))
        }

        // Teams 26334's search cards: white, #292929 on the #1F1F1F page in
        // Dark, black in High contrast (sampled 2026-12-21): the page's own
        // cards and the carousels' alike.
        function test_card_colours_per_theme() {
            const v = createTemporaryObject(viewC, root, { height: 2400 })
            v.query = "ost"
            chatBackend.searchPageJson = JSON.stringify({ key: v.key, loading: false, page: root.page() })
            tryVerify(() => findChild(v, "search-card") !== null && findChild(v, "carousel-card") !== null, 3000, "a page card and a carousel card")
            const want = [[false, false, "#ffffff"], [true, false, "#292929"], [true, true, "#000000"]]
            for (const [dark, hc, colour] of want) {
                theme.dark = dark; theme.highContrast = hc
                const name = hc ? "high contrast" : dark ? "dark" : "light"
                compare(String(findChild(v, "search-card").color), colour, "page card, " + name)
                compare(String(findChild(v, "carousel-card").color), colour, "carousel card, " + name)
            }
            theme.dark = false; theme.highContrast = false
        }

        // A message card too (it sets its own colour for the selected one): the
        // Dark re-shot of 2026-12-21 found it still the page's colour.
        function test_message_card_colour_per_theme() {
            const v = createTemporaryObject(viewC, root)
            v.query = "ost"
            const p = root.page()
            p.people = []; p.chats = []; p.channels = []; p.events = []
            p.messages = { total: 1, hits: [{ id: "1", thread: "19:a@thread.v2", sender_name: "OST Test 2", sender_mri: "8:orgid:2",
                                              text: "OST message", created: "2026-12-07T20:52:00Z", subject: "" }] }
            chatBackend.searchPageJson = JSON.stringify({ key: v.key, loading: false, page: p })
            tryVerify(() => findChild(v, "search-card") !== null, 3000, "a message card")
            const want = [[false, false, "#ffffff"], [true, false, "#292929"], [true, true, "#000000"]]
            for (const [dark, hc, colour] of want) {
                theme.dark = dark; theme.highContrast = hc
                compare(String(findChild(v, "search-card").color), colour, "message card, " + (hc ? "high contrast" : dark ? "dark" : "light"))
            }
            theme.dark = false; theme.highContrast = false
        }

        function test_column_starts_at_teams_x() {
            const v = createTemporaryObject(viewC, root)
            v.query = "ost"
            chatBackend.searchPageJson = JSON.stringify({ key: v.key, loading: false, page: root.page() })
            const g = v.geometryForTest()
            compare(g.tabsX, 141)
            compare(g.resultsX, 141)
            compare(g.resultsWidth, 778)
        }
    }
}
