// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// MeetingForm's repeat box (TASK-1065): a series' rule as read is said in
// the words its keptRepeatSource gives for the rule a save sends (Teams'
// "Occurs on the second Monday of every month", not the form's own lossy
// "day 14"); without a source, or for a rule the form made, the form's own
// words. Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 1200
    height: 900

    Ost.Theme { id: theme }

    // CalendarView's part: the words for what it was asked.
    QtObject {
        id: words
        // (A plain object: the form's binding mustn't depend on the count.)
        readonly property var log: ({ asked: 0, last: null })
        function keptRepeatText(kept, r, start) {
            log.asked += 1
            log.last = { kept: kept, r: r, start: start }
            return "Occurs on the second Monday of every month"
        }
    }

    Ost.MeetingForm {
        id: form
        anchors.fill: parent
    }

    TestCase {
        name: "MeetingFormKeptWords"
        when: windowShown

        // A monthly series on the second Monday, as Graph reads it.
        readonly property var graph: ({
            pattern: { type: "relativeMonthly", interval: 1, daysOfWeek: ["monday"], index: "second" },
            range: { type: "numbered", startDate: "2027-01-11", numberOfOccurrences: 12 }
        })

        function find(item, test) {
            if (test(item))
                return item
            for (let i = 0; i < item.children.length; i++) {
                const found = find(item.children[i], test)
                if (found)
                    return found
            }
            return null
        }

        function init() {
            form.keptRepeatSource = null
            words.log.asked = 0
            words.log.last = null
            form.startAt = new Date(2027, 0, 11, 9, 0)
            form.recurrence = null
        }

        function test_a_rule_as_read_is_said_in_the_sources_words() {
            form.keptRepeatSource = words
            form.recurrence = form.fromGraph(graph, form.startAt)
            const box = find(form, it => it.text === "Occurs on the second Monday of every month")
            verify(box, "the repeat box says the source's words")
            verify(words.log.asked > 0, "the source was asked")
            const a = words.log.last
            compare(a.kept.read, graph, "it is asked about the rule as read")
            compare(a.kept.marks, [false, false, false], "nothing changed")
            compare(a.r.patternType, 3, "with the recurrence the form sends")
            compare(a.start.getTime(), form.startAt.getTime(), "from the series' start")
        }

        function test_without_a_source_the_form_says_its_own_words() {
            form.recurrence = form.fromGraph(graph, form.startAt)
            const own = form.summary(form.recurrence)
            verify(own !== "Occurs on the second Monday of every month", own)
            verify(find(form, it => it.text === own), "the repeat box says " + own)
        }

        function test_a_rule_the_form_made_is_not_asked_about() {
            form.keptRepeatSource = words
            form.recurrence = form.makeRecurrence("month", 1, [1], form.startAt, null)
            compare(words.log.asked, 0, "no rule as read: the source isn't asked")
            verify(form.summary(form.recurrence) !== "Occurs on the second Monday of every month")
        }
    }
}
