// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// SearchCarousel.qml (TASK-0671): All's People, Group chats and Channels on
// the search results page, as Teams 26334 draws them at 984 x 780 (the 778
// column; the row is the list's width, 16 more each side). It loads; its
// height is Teams' (8 more after another section); Previous and Next show
// only when the cards don't all fit, page by whole cards and stop at the
// ends; Tab onto a clipped card scrolls it into view; a card opens by click
// and by Enter. Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 900
    height: 600

    Ost.Theme { id: theme }
    Backend { id: backend }   // what Avatar asks for pictures and names (a stand-in)
    QtObject {
        id: page
        property var th: theme
        property string opened: ""
        function bold(t) { return t }
        function isMe(mri) { return false }
        function presenceOf(mri) { return "" }
        function membersLine(c) { return "OST Test 3 and OST" }
        function chatDate(iso) { return "8:40 PM" }
        function openPerson(mri, name) { opened = "person " + mri }
        function openChat(id, name, messageId, terms) { opened = "chat " + id }
        function openChannel(id, name, messageId, postId, terms) { opened = "channel " + id }
    }
    function people(n) {
        const out = []
        for (let i = 0; i < n; i++) out.push({ name: "OST Test " + i, mri: "8:orgid:" + i, mail: "ost-test" + i + "@example.com" })
        return out
    }
    Component {
        id: carousel
        Ost.SearchCarousel { width: 778 + 32; view: page }
    }

    TestCase {
        name: "SearchCarousel"
        when: windowShown

        function make(row) {
            const c = createTemporaryObject(carousel, root, { row: row })
            verify(c, "SearchCarousel.qml loads")
            return c
        }

        function test_height_is_teams() {
            compare(make({ kind: "people", title: "People", first: true, items: people(3) }).height, 130)
            compare(make({ kind: "channels", title: "Channels", first: false, items: [] }).height, 138)
        }

        function test_people_page_by_whole_cards() {
            const c = make({ kind: "people", title: "People", first: true, items: people(8) })
            const prev = findChild(c, "carousel-prev"), next = findChild(c, "carousel-next")
            verify(prev && next, "Previous and Next shown: 8 cards don't fit")
            verify(!prev.can, "Previous disabled at the start")
            verify(next.can)
            mouseClick(next)
            const strip = findChild(c, "carousel-strip")
            tryCompare(strip, "contentX", 768, 2000)       // three whole people cards (246 + 10)
            compare(c.paging.prev, 0)                      // Previous enabled again
            compare(findChild(c, "carousel-next").can, true)
            const end = 3 + 8 * 246 + 7 * 10 + 3 - strip.width
            compare(c.paging.next, end)                    // a page would pass the end: only to it
            mouseClick(findChild(c, "carousel-next"))
            tryCompare(strip, "contentX", end, 2000)
            compare(findChild(c, "carousel-next").can, false)
        }

        // Codex on #841: the chevrons outlive a page's scroll, so Next keeps
        // the keyboard focus and Enter pages again. (Qt 6.11's Repeater
        // already keeps its delegates when the new array equals the old;
        // SearchCarousel's model no longer relies on that.)
        function test_keyboard_pages_on_with_the_same_button() {
            const c = make({ kind: "people", title: "People", first: true, items: people(8) })
            const strip = findChild(c, "carousel-strip")
            const next = findChild(c, "carousel-next")
            next.forceActiveFocus()
            keyClick(Qt.Key_Return)
            tryCompare(strip, "contentX", 768, 2000)
            compare(findChild(c, "carousel-next"), next, "the same Next after the scroll")
            verify(next.activeFocus, "Next keeps the focus")
            keyClick(Qt.Key_Space)
            tryCompare(strip, "contentX", 3 + 8 * 246 + 7 * 10 + 3 - strip.width, 2000)
            verify(next.activeFocus)
        }

        function test_tab_scrolls_a_clipped_card_into_view() {
            const c = make({ kind: "people", title: "People", first: true, items: people(8) })
            const strip = findChild(c, "carousel-strip")
            const cards = []
            const row = strip.contentItem.children[0]
            for (let i = 0; i < row.children.length; i++) if (row.children[i].objectName === "carousel-card") cards.push(row.children[i])
            compare(cards.length, 8)
            cards[2].forceActiveFocus()
            compare(strip.contentX, 0)                     // the third card is whole in view
            keyClick(Qt.Key_Tab)
            verify(cards[3].activeFocus, "Tab moves to the fourth card")
            tryCompare(strip, "contentX", 3 + 3 * 256 + 246 + 3 - strip.width, 2000)   // now whole in view
            const end = 3 + 8 * 246 + 7 * 10 + 3 - strip.width
            cards[7].forceActiveFocus()
            tryCompare(strip, "contentX", end, 2000)
            keyClick(Qt.Key_Backtab)
            verify(cards[6].activeFocus)
            compare(strip.contentX, end)                   // already in view: no scroll
            cards[0].forceActiveFocus()
            tryCompare(strip, "contentX", 0, 2000)
        }

        function test_no_chevrons_when_all_fit() {
            const c = make({ kind: "groupchats", title: "Group chats", first: false, items: [{ name: "a", thread: "19:a" }, { name: "b", thread: "19:b" }] })
            compare(findChild(c, "carousel-next"), null)
            compare(findChild(c, "carousel-prev"), null)
        }

        // Teams 26334's search cards: white, #292929 on the #1F1F1F page in
        // Dark, black in High contrast (sampled 2026-12-21).
        function test_card_colour_per_theme() {
            const c = make({ kind: "people", title: "People", first: true, items: people(2) })
            const card = findChild(c, "carousel-card")
            const want = [[false, false, "#ffffff"], [true, false, "#292929"], [true, true, "#000000"]]
            for (const [dark, hc, colour] of want) {
                theme.dark = dark; theme.highContrast = hc
                compare(String(card.color), colour, (hc ? "high contrast" : dark ? "dark" : "light"))
            }
            theme.dark = false; theme.highContrast = false
        }

        function test_cards_open_by_click_and_enter() {
            const c = make({ kind: "groupchats", title: "Group chats", first: true, items: [{ name: "a", thread: "19:a@thread.v2" }, { name: "b", thread: "19:b@thread.v2" }] })
            const card = findChild(c, "carousel-card")
            verify(card)
            page.opened = ""
            mouseClick(card)
            compare(page.opened, "chat 19:a@thread.v2")
            page.opened = ""
            card.forceActiveFocus()
            keyClick(Qt.Key_Return)
            compare(page.opened, "chat 19:a@thread.v2")
        }
    }
}
