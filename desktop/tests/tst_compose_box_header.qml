// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The compose box's header row (TASK-0993): with Important or Urgent and a
// scheduled time both set, Teams 26334 shows the label and "Select Send to
// deliver on …" side by side in one row (one flex row: the label padded 16
// in, the line padded 5px 12px 0). 0.5.0–0.6.2 drew one over the other.
// Offscreen (tools/ci/qml-tests.sh).
Item {
    // The views read their backends through the Backends registry
    // (TASK-0846): its members are these stand-ins.
    Component.onCompleted: { Backends.core = backend; Backends.chat = chatBackend }

    id: root
    width: 1000; height: 720

    QtObject {
        id: backend
        function regionalFormatsJson() { return JSON.stringify({ shortTime: "h:mm AP", longTime: "h:mm:ss AP", shortDate: "M/d/yyyy" }) }
    }
    Ost.Theme { id: theme }
    QtObject {
        id: chatBackend
        function sendRefusal() { return "" }
        function editorClose() {}
        function editorSetText() {}
    }
    Ost.ComposeBox {
        id: box
        width: 640
        anchors.bottom: parent.bottom
    }

    TestCase {
        name: "ComposeBoxHeader"
        when: windowShown
        function init() {
            box.width = 640; box.clear(); box.importance = ""; box.scheduleAt = 0
            box.setDraftState({ text: "C4 A text" })
        }
        // The visible Text showing `label`, and the visible schedule line
        // (the row holding "Select Send to deliver on …" and its chevron).
        function find(item, test) {
            if (test(item)) return item
            for (let i = 0; i < item.children.length; ++i) {
                const f = find(item.children[i], test)
                if (f) return f
            }
            return null
        }
        function header(label) { return find(box, i => i.visible && i.text === label && i instanceof Text) }
        function scheduleLine() { const t = find(box, i => i.visible && i instanceof Text && /deliver on/.test(i.text)); return t ? t.parent : null }
        function rect(i) { return i.mapToItem(box, 0, 0, i.width, i.height) }
        // The drawn text's extent: the label's glyphs, not its item box.
        function textRect(t) { return t.mapToItem(box, 0, 0, t.implicitWidth, t.height) }
        function overlaps(a, b) { return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height }

        function test_label_and_schedule_side_by_side_data() {
            return [{ tag: "urgent", importance: "urgent", label: "URGENT!" },
                    { tag: "important", importance: "high", label: "IMPORTANT!" }]
        }
        function test_label_and_schedule_side_by_side(data) {
            box.importance = data.importance
            box.scheduleAt = Date.UTC(2026, 11, 23, 16, 0)
            waitForRendering(box)
            const label = header(data.label), line = scheduleLine()
            verify(label, "the " + data.label + " header shows")
            verify(line, "the schedule line shows")
            const l = textRect(label), s = rect(line)
            verify(!overlaps(l, s), data.label + " " + JSON.stringify(l) + " is drawn over the schedule line " + JSON.stringify(s))
            // One row: the line 12 after the label (Teams' 5px 12px 0).
            fuzzyCompare(s.x, l.x + l.width + 12, 1)
            verify(Math.abs((s.y + s.height / 2) - (l.y + l.height / 2)) <= 2, "same row")
            // Still inside the box.
            verify(s.x + s.width <= box.width, "the line fits the box")
        }
        // The narrowest box a conversation gives: the search preview, 40 %
        // of the search view in an 800-wide window (800 - the 68 app bar),
        // less the pane's 14 on each side: 265 (the meeting chat pane's,
        // 320 less 28, is 292). With the longest weekday, a two-digit day
        // and 12:45 PM, the line ends in "…" in the room left after the
        // label, its chevron after it and inside the box, as Teams' label
        // (max-width 100%, truncate, no wrap). Not cut at the usual width.
        function test_a_narrow_box_elides_the_line_data() {
            return [{ tag: "urgent 265", importance: "urgent", label: "URGENT!", w: 265 },
                    { tag: "important 265", importance: "high", label: "IMPORTANT!", w: 265 },
                    { tag: "important 292", importance: "high", label: "IMPORTANT!", w: 292 },
                    { tag: "none 265", importance: "", label: "", w: 265 }]
        }
        function test_a_narrow_box_elides_the_line(data) {
            box.width = data.w
            box.importance = data.importance
            box.scheduleAt = new Date(2026, 11, 30, 12, 45).getTime()
            waitForRendering(box)
            const line = scheduleLine()
            verify(line, "the schedule line shows")
            const text = find(line, i => i instanceof Text && /deliver on/.test(i.text))
            verify(/Wednesday/.test(text.text), text.text)
            const chevron = find(line, i => i.visible && i.name === "chevron-down-12")
            verify(chevron, "the chevron shows")
            const s = rect(line), c = rect(chevron)
            verify(s.x + s.width <= box.width - 12 + 0.5, "the line " + JSON.stringify(s) + " ends 12 inside the " + box.width + " box")
            verify(c.x >= s.x && c.x + c.width <= box.width - 12 + 0.5, "the chevron " + JSON.stringify(c) + " is inside the box")
            verify(text.truncated, "the line ends in an ellipsis")
            fuzzyCompare(c.x, rect(text).x + text.width + 4, 0.5)
            if (data.label) {
                const l = textRect(header(data.label))
                verify(!overlaps(l, s), "the label isn't drawn over the line")
            }
            // At the usual width, the whole line.
            box.width = 640
            waitForRendering(box)
            verify(!text.truncated, "the line is whole at 640")
            fuzzyCompare(text.width, text.implicitWidth, 0.5)
        }
        // Without a label, the line keeps its place 12 in.
        function test_schedule_alone_keeps_its_place() {
            box.scheduleAt = Date.UTC(2026, 11, 23, 16, 0)
            waitForRendering(box)
            const line = scheduleLine()
            verify(line)
            fuzzyCompare(rect(line).x, 12, 0.5)
        }
    }
}
