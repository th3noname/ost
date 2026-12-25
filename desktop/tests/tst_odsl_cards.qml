// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A Copilot answer's plan, task and question cards (OdslCards.qml) with its
// component behaviour bound, its backends read through the Backends registry
// and each card's entry read from its typed Loader (TASK-0782): the plan
// lists its tasks, the task card its tasks, and the questions their topics
// and numbered questions, each from its own model data, with no name that
// doesn't resolve and no required property left unset.
Item {
    id: top
    width: 800
    height: 1200

    // What the cards read from Main.qml's context: the theme and the
    // backends (the registry's members are this test's stand-ins).
    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ picture: "" }) }
    Component.onCompleted: Backends.core = backend

    Component {
        id: cardsC
        Ost.OdslCards {
            width: 600
            message: ({ id: "m1", suggested: [{ kind: "odsl", statements: [
                { raw: "s0", command: { kind: "plan", title: "Launch plan", tasks: [{ task_id: "t1", title: "Draft the brief" }, { task_id: "t2", title: "Book the room" }] } },
                { raw: "s1", command: { kind: "tasks", tasks: [{ title: "Send the invite", assignments: [] }] } },
                { raw: "s2", command: { kind: "questionsList", questions: [{ topic: "Budget", question: "How much?" }, { topic: "Budget", question: "Who signs?" }, { topic: "Dates", question: "When?" }] } }
            ] }] })
        }
    }

    TestCase {
        name: "OdslCardsRows"
        when: windowShown
        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign/

        function texts(item, out, seen) {
            if (!item || seen.has(item) || item.visible === false) return out
            seen.add(item)
            if (typeof item.text === "string" && item.text !== "") out.push(item.text)
            const d = item instanceof Item ? (item.data || []) : []
            for (let k = 0; k < d.length; k++) texts(d[k], out, seen)
            return out
        }

        function test_cards_draw_their_rows() {
            failOnWarning(bad)
            const c = createTemporaryObject(cardsC, top)
            verify(c)
            compare(c.cards.length, 3)
            tryVerify(() => texts(c, [], new Set()).indexOf("Launch plan") >= 0, 2000, "the plan card draws its title")
            const t = texts(c, [], new Set())
            verify(t.indexOf("Draft the brief") >= 0 && t.indexOf("Book the room") >= 0, "the plan lists its tasks")
            verify(t.indexOf("Send the invite") >= 0, "the task card lists its task")
            verify(t.indexOf("Budget") >= 0 && t.indexOf("Dates") >= 0, "the questions are grouped by topic")
            verify(t.some(x => x.indexOf("2. Who signs?") === 0), "each question is numbered by its own index: " + JSON.stringify(t))
        }
    }
}
