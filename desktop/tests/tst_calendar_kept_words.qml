// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// CalendarView's part of the event form's words for a series' kept repeat
// (TASK-1065): it asks its keptRepeatSource (Main's calendarBackend) with
// the rule as read, what changed, the rule a save sends (as onSubmit sends
// it: Graph's pattern and range, the range from the series' start day) and
// the start; without a source the form keeps its own words. Offscreen
// (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 1200
    height: 900

    Ost.Theme { id: theme }

    // The calendar backend's part: what it was asked.
    QtObject {
        id: backend
        readonly property var log: ({ args: "" })
        function keptRepeatText(argsJson) {
            log.args = argsJson
            return "Occurs on the second Monday of every month"
        }
    }

    Ost.CalendarView {
        id: view
        anchors.fill: parent
    }

    SignalSpy {
        id: actions
        target: view
        signalName: "calendarAction"
    }

    TestCase {
        name: "CalendarKeptWords"
        when: windowShown

        readonly property var graph: ({
            pattern: { type: "relativeMonthly", interval: 1, daysOfWeek: ["monday"], index: "second" },
            range: { type: "numbered", startDate: "2027-01-11", numberOfOccurrences: 12 }
        })

        function test_the_backend_is_asked_with_the_rule_a_save_sends() {
            view.keptRepeatSource = backend
            const start = new Date(2027, 0, 11, 9, 0)
            const sent = { patternType: 3, monthly: { interval: 2, dayOfMonth: 11 }, range: { startDate: start, endDate: null } }
            compare(view.keptRepeatText({ read: graph, marks: [true, false, false] }, sent, start),
                    "Occurs on the second Monday of every month")
            const a = JSON.parse(backend.log.args)
            compare(a.read, graph)
            compare(a.marks, [true, false, false])
            compare(a.recurrence, view.sentRecurrence(sent, start), "as onSubmit sends it")
            compare(a.recurrence.pattern.monthly.interval, 2)
            compare(a.recurrence.range.startDate, view.isoLocal(new Date(2027, 0, 11)))
            compare(a.start, start.toISOString())
        }

        function test_the_form_is_given_the_view_as_its_source() {
            view.keptRepeatSource = backend
            backend.log.args = ""
            const form = view.needForm()
            verify(form, "the form")
            compare(form.keptRepeatSource, view)
            // The form's repeat box, a series' rule as read: the backend's words.
            form.startAt = new Date(2027, 0, 11, 9, 0)
            form.recurrence = form.fromGraph(graph, form.startAt)
            compare(form.summary(form.recurrence), "Occurs on the second Monday of every month")
            compare(JSON.parse(backend.log.args).read, graph)
        }

        // O1's series: the fourth Thursday, 12 times from Thu 2026-12-24.
        readonly property var fourthThursday: ({
            pattern: { type: "relativeMonthly", interval: 1, daysOfWeek: ["thursday"], index: "fourth" },
            range: { type: "numbered", startDate: "2026-12-24", numberOfOccurrences: 12 }
        })

        // The form's save through CalendarView (TASK-1065): what of a
        // series' rule as read changed reaches calendarAction("update"), the
        // flags Rust keeps the rule by. (PR 2's CalendarView once forwarded
        // recurrenceChanged without them, and the rule went out as the
        // form's "day 24".)
        function sentUpdate(change) {
            const form = view.needForm()
            form.openEvent({
                id: "AAMkSeriesMaster=", subject: "Plan", event_type: "seriesMaster", is_organizer: true,
                start_utc: "2026-12-24T18:00:00Z", end_utc: "2026-12-24T18:30:00Z", recurrence: fourthThursday
            }, true, "series")
            compare(form.recurrence.read, true, "the rule as read")
            compare(JSON.stringify(form.recurrence.graph), JSON.stringify(fourthThursday), "the rule kept as read")
            const r = form.recurrence
            change(form, r)
            form.markDirty()
            verify(form.recurrenceEdited, "the repeat changed")
            actions.clear()
            form.primaryAction()
            // (Outlook's "Edit series" asks first; its Save sends.)
            form.sendNow()
            const sent = []
            for (let i = 0; i < actions.count; i++)
                if (actions.signalArguments[i][0] === "update")
                    sent.push(JSON.parse(actions.signalArguments[i][1]))
            compare(sent.length, 1, "one update")
            return sent[0].form
        }

        function test_a_new_interval_reaches_the_update_with_the_rule_kept() {
            const f = sentUpdate((form, r) => form.recurrence = form.repeatTo(r.unit, 2, r.days, r.start, r.end))
            compare(f.recurrenceChanged, true, "recurrenceChanged")
            compare(f.recurrenceKept, true, "recurrenceKept")
            compare(f.recurrenceIntervalSet, true, "recurrenceIntervalSet")
            compare(f.recurrenceRangeSet, false, "recurrenceRangeSet")
            compare(f.recurrenceStartSet, false, "recurrenceStartSet")
        }

        function test_a_moved_start_reaches_the_update_with_the_rule_kept() {
            const f = sentUpdate((form, r) => form.recurrence = form.repeatTo(r.unit, 1, r.days, new Date(2026, 11, 18), r.end))
            compare(f.recurrenceChanged, true, "recurrenceChanged")
            compare(f.recurrenceKept, true, "recurrenceKept")
            compare(f.recurrenceStartSet, true, "recurrenceStartSet")
            compare(f.recurrenceIntervalSet, false, "recurrenceIntervalSet")
            compare(f.recurrenceRangeSet, false, "recurrenceRangeSet")
        }

        // A count changed in the series' rule, then its Start date moved
        // (main's TASK-1015 moves the range with it): the rule is still the
        // one read, with its changed count and its Graph rule; the move adds
        // no new start of its own (merge of 0.6.5 into main).
        function test_a_changed_count_stays_when_the_start_date_then_moves() {
            let graphAfter = null
            const f = sentUpdate((form, r) => {
                form.recurrence = form.repeatTo(r.unit, 2, r.days, r.start, r.end)
                form.startAt = new Date(2026, 11, 31, 10, 0)
                compare(form.recurrence.start.getDate(), 31, "the series moved with the Start date")
                graphAfter = form.recurrence.graph
            })
            compare(JSON.stringify(graphAfter), JSON.stringify(fourthThursday), "the rule as read still")
            compare(f.recurrenceKept, true, "recurrenceKept")
            compare(f.recurrenceIntervalSet, true, "recurrenceIntervalSet: the count kept")
            compare(f.recurrence.pattern.monthly.interval, 2, "the count sent")
            compare(f.recurrenceStartSet, false, "recurrenceStartSet: the move is no new start")
            compare(f.recurrenceRangeSet, false, "recurrenceRangeSet")
        }

        function test_without_a_source_there_are_no_words() {
            view.keptRepeatSource = null
            backend.log.args = ""
            const start = new Date(2027, 0, 11, 9, 0)
            compare(view.keptRepeatText({ read: graph, marks: [false, false, false] }, { patternType: 3, monthly: { interval: 1, dayOfMonth: 11 } }, start), "")
            compare(backend.log.args, "")
        }
    }
}
