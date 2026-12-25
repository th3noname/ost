// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A busy message lists only some of who reacted; the rest are paged in from
// the service while the who-reacted list is open. When they can't all be had
// (a page throttled, offline or refused), the list keeps whom it has and
// says it isn't everyone, rather than look as if fewer people reacted;
// opening it again asks again. Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 400
    height: 500

    // What the list reads from Main.qml's context.
    Ost.Theme { id: theme }
    Backend { id: backend }
    ChatBackend { id: chatBackend }

    Item { id: pill; x: 100; y: 20; width: 40; height: 24 }
    Ost.WhoReacted { id: who; parent: pill; messageId: "1800" }
    SignalSpy { id: wanted; target: who; signalName: "usersWanted" }

    function person(n) { return { mri: "8:orgid:p" + n, name: "Person " + n, key: "like", me: false } }
    // Five reacted; the message lists two of them.
    function reaction(count) { return { key: "like", count: count, users: [person(1), person(2)], variants: ["like"] } }
    readonly property string note: "Couldn't load everyone who reacted."

    TestCase {
        name: "WhoReactedIncomplete"
        when: windowShown

        function shown(item, out) {
            if (item.visible && item.text !== undefined) out.push(String(item.text))
            for (let i = 0; i < item.children.length; i++) shown(item.children[i], out)
            return out
        }
        function notes() { return shown(who.contentItem.parent, []).filter(t => t === root.note).length }
        function names() { return who.users.map(u => u.name) }

        function init() {
            who.close()
            who.fetched = []
            who.fetchedFor = ""
            who.incompleteFor = ""
            who.reaction = root.reaction(5)
            wanted.clear()
            who.open()
            tryVerify(() => who.opened)
        }

        function test_a_later_page_that_failed_keeps_whom_it_has_and_says_so() {
            compare(wanted.count, 1)
            who.usersLoaded("1800", "like", JSON.stringify([root.person(3), root.person(1), root.person(2)]))
            const whole = who.height
            compare(notes(), 0)
            who.usersIncomplete("1800", "like")
            compare(names(), ["Person 3", "Person 1", "Person 2"])
            verify(who.incomplete)
            compare(notes(), 1)
            verify(who.height > whole, who.height + " after " + whole)
        }

        function test_a_first_page_that_failed_keeps_the_messages_own_and_says_so() {
            who.usersIncomplete("1800", "like")
            compare(names(), ["Person 1", "Person 2"])
            compare(notes(), 1)
        }

        function test_opening_it_again_asks_again_and_a_whole_list_drops_the_note() {
            who.usersLoaded("1800", "like", JSON.stringify([root.person(3), root.person(1), root.person(2)]))
            who.usersIncomplete("1800", "like")
            who.close()
            tryVerify(() => !who.opened)
            who.open()
            tryVerify(() => who.opened)
            compare(wanted.count, 2)
            who.usersLoaded("1800", "like", JSON.stringify([1, 2, 3, 4, 5].map(root.person)))
            verify(!who.incomplete)
            compare(notes(), 0)
            compare(names().length, 5)
            // (A whole list isn't asked for again.)
            who.close()
            tryVerify(() => !who.opened)
            who.open()
            tryVerify(() => who.opened)
            compare(wanted.count, 2)
        }

        function test_only_its_own_list_is_marked() {
            who.usersIncomplete("1801", "like")
            who.usersIncomplete("1800", "heart")
            verify(!who.incomplete)
            compare(notes(), 0)
            // (Marked, then the pill's count changes: a new list.)
            who.usersIncomplete("1800", "like")
            verify(who.incomplete)
            who.reaction = root.reaction(6)
            verify(!who.incomplete)
            compare(notes(), 0)
        }
    }
}
