// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A full compose box stays in its window (TASK-0994): Teams 26334 keeps the
// message list at least 7.5rem tall and scrolls the box inside its border.
// 0.6.1–0.6.2 capped only the text, so with a clip, files, a quote and a
// cloud card the box grew past the window's top, its Urgent, schedule line
// and quote out of reach. Here a 1000x720 window's room (the host's
// maxHeight) caps it; everything in it is reached by the wheel and by the
// caret's ends. Offscreen (tools/ci/qml-tests.sh).
Item {
    // The views read their backends through the Backends registry
    // (TASK-0846): its members are these stand-ins.
    Component.onCompleted: { Backends.core = backend; Backends.chat = chatBackend; Backends.settings = settingsBackend }

    id: root
    width: 1000; height: 720

    QtObject {
        id: backend
        function regionalFormatsJson() { return JSON.stringify({ shortTime: "h:mm AP", longTime: "h:mm:ss AP", shortDate: "M/d/yyyy" }) }
    }
    Ost.Theme { id: theme }
    // (What the box reads from Main's context: Enter sends; no Slack keys.)
    QtObject {
        id: settingsBackend
        function setting() { return "" }
        function editorSettingsJson() { return "{}" }
    }
    QtObject { id: window; property bool slackShortcuts: false }
    QtObject {
        id: chatBackend
        function sendRefusal() { return "" }
        function editorClose() {}
        function editorSetText() {}
    }
    // Conversation's room for it at 1000x720: under its 108 of title and
    // header, over 6 at the bottom, 75 left for messages.
    readonly property real room: root.height - 6 - 108 - 75
    Ost.ComposeBox {
        id: box
        width: 640
        y: root.height - height - 6
        maxHeight: root.room
    }
    readonly property var quote: ({ message_id: "1797900000001", sender_mri: "8:orgid:a", sender_name: "OST Test 1", preview: "0.6.2 B9 plain 143256 (test accounts only)" })

    TestCase {
        name: "ComposeBoxCap"
        when: windowShown
        function init() {
            box.maxHeight = root.room
            box.clear(); box.importance = ""; box.scheduleAt = 0; box.quote = null
            box.videoClip = null; box.files = []; box.cloudFiles = []
            box.setDraftState({ text: "C4 A text" })
        }
        // The C4 picture's box: Urgent, a schedule, a quote, a clip, a
        // file, two cloud cards and some lines of text.
        function fill() {
            box.importance = "urgent"
            box.scheduleAt = Date.UTC(2026, 11, 23, 16, 0)
            box.quote = root.quote
            box.videoClip = { path: "/nonexistent/c4-clip.mp4", duration: 22000, width: 1280, height: 720 }
            box.files = ["/nonexistent/c4-local.txt"]
            box.cloudFiles = [{ key: "k1", name: "ost-open-test.docx", kind: "docx", loading: false, file: { link_description: "Specific people with the link can edit" } },
                              { key: "k2", name: "ost-open-test-2.docx", kind: "docx", loading: false, file: { link_description: "Specific people with the link can edit" } }]
            box.setDraftState({ text: "C4 A text\none\ntwo\nthree" })
            waitForRendering(box)
        }
        function find(item, test) {
            if (test(item)) return item
            for (let i = 0; i < item.children.length; ++i) {
                const f = find(item.children[i], test)
                if (f) return f
            }
            return null
        }
        function byText(re) { return find(box, i => i.visible && i instanceof Text && re.test(i.text)) }
        function editor() { return find(box, i => i instanceof TextEdit && i.visible) }
        function viewport() { return editor().parent.parent }
        // Whether `item` shows whole inside the viewport (and the window).
        function inView(item) {
            const v = viewport(), r = item.mapToItem(v, 0, 0, item.width, item.height)
            const w = item.mapToItem(root, 0, 0, item.width, item.height)
            return r.y >= -0.5 && r.y + r.height <= v.height + 0.5 && w.y >= 0 && w.y + w.height <= root.height
        }

        function test_full_box_stays_in_the_window() {
            box.maxHeight = Infinity
            fill()
            verify(box.height > root.room, "the content is taller than the room (" + box.height + ")")
            box.maxHeight = root.room
            waitForRendering(box)
            verify(box.height <= root.room + 0.5, "the box " + box.height + " passes its room " + root.room)
            verify(box.mapToItem(root, 0, 0).y >= 0, "the box's top is in the window")
            // Its header row stays put and in view, outside the scroll.
            const urgent = byText(/^URGENT!$/), sched = byText(/deliver on/)
            verify(urgent && sched)
            verify(urgent.mapToItem(root, 0, 0).y >= 0 && sched.mapToItem(root, 0, 0).y >= 0)
        }
        function test_wheel_reaches_all_of_it() {
            fill()
            const v = viewport()
            verify(box.maxAreaScroll > 0, "the viewport scrolls")
            // Up to the quote.
            for (let k = 0; k < 40 && box.areaScroll > 0; ++k) mouseWheel(v, v.width / 2, v.height / 2, 0, 120)
            compare(box.areaScroll, 0)
            verify(inView(byText(/0\.6\.2 B9 plain/)), "the quote shows")
            // Down to the last card.
            for (let k = 0; k < 40 && box.areaScroll < box.maxAreaScroll; ++k) mouseWheel(v, v.width / 2, v.height / 2, 0, -120)
            fuzzyCompare(box.areaScroll, box.maxAreaScroll, 0.5)
            verify(inView(byText(/^ost-open-test-2\.docx$/).parent.parent), "the last cloud card shows whole")
            // And back up.
            for (let k = 0; k < 40 && box.areaScroll > 0; ++k) mouseWheel(v, v.width / 2, v.height / 2, 0, 120)
            compare(box.areaScroll, 0)
            verify(inView(byText(/0\.6\.2 B9 plain/)))
        }
        function test_ctrl_home_and_end_reach_both_ends() {
            fill()
            const ed = editor()
            ed.forceActiveFocus()
            keyClick(Qt.Key_End, Qt.ControlModifier)
            wait(0)
            compare(ed.cursorPosition, ed.length)
            verify(box.areaScroll > 0)
            verify(inView(byText(/^ost-open-test\.docx$/).parent.parent), "Ctrl+End: the card under the text shows")
            keyClick(Qt.Key_Home, Qt.ControlModifier)
            wait(0)
            compare(ed.cursorPosition, 0)
            compare(box.areaScroll, 0)
            verify(inView(byText(/0\.6\.2 B9 plain/)), "Ctrl+Home: the quote shows")
        }
        function test_caret_stays_in_view_typing() {
            fill()
            const ed = editor()
            ed.forceActiveFocus()
            ed.cursorPosition = ed.length
            const before = ed.lineCount
            for (let k = 0; k < 30; ++k) { keyClick(Qt.Key_Return, Qt.ShiftModifier); keyClick(Qt.Key_A, Qt.ShiftModifier) }
            verify(ed.lineCount >= before + 30, "Shift+Enter made new lines (" + ed.lineCount + ")")
            wait(0)
            const v = viewport(), c = ed.cursorRectangle
            const p = ed.mapToItem(v, c.x, c.y)
            verify(p.y >= -0.5 && p.y + c.height <= v.height + 0.5, "the caret at " + p.y + " is out of the viewport (" + v.height + ")")
            verify(box.height <= root.room + 0.5)
        }
        // The window shortened while you write at the end of a long box:
        // the viewport shrinks under the caret, and scrolls to keep it in
        // view (Codex on #884: it stayed clipped until the caret moved).
        function test_caret_stays_in_view_when_the_window_shrinks() {
            fill()
            const ed = editor()
            ed.forceActiveFocus()
            ed.cursorPosition = ed.length
            for (let k = 0; k < 12; ++k) { keyClick(Qt.Key_Return, Qt.ShiftModifier); keyClick(Qt.Key_A, Qt.ShiftModifier) }
            wait(0)
            const v = viewport()
            const at = () => ed.mapToItem(v, ed.cursorRectangle.x, ed.cursorRectangle.y).y
            verify(at() + ed.cursorRectangle.height <= v.height + 0.5, "the caret shows before")
            const tall = v.height
            box.maxHeight = root.room - 120
            waitForRendering(box)
            wait(0)
            verify(v.height < tall - 60, "the viewport shrank (" + tall + " to " + v.height + ")")
            verify(at() >= -0.5 && at() + ed.cursorRectangle.height <= v.height + 0.5,
                   "the caret at " + at() + " is out of the viewport (" + v.height + ")")
        }
        // Long text alone scrolls inside its 270 and is clipped there: its
        // lines never paint over the URGENT!/schedule row above (C3, 101 KB
        // pasted with Urgent and a schedule).
        function test_scrolled_text_stays_under_the_header() {
            box.importance = "urgent"
            box.scheduleAt = Date.UTC(2026, 11, 23, 16, 0)
            box.setDraftState({ text: Array(200).fill("0.6.2 C3 oversize test, test accounts only.").join(" ") })
            waitForRendering(box)
            verify(box.maxTextScroll > 0, "the text scrolls")
            const v = viewport()
            verify(v.clip, "the viewport clips its scrolled text")
            const urgent = byText(/^URGENT!$/)
            verify(urgent.mapToItem(box, 0, 0).y + urgent.height <= v.mapToItem(box, 0, 0).y + 0.5, "the header row is above the viewport")
        }
        // A box that fits doesn't scroll, and nothing moves (the text alone
        // still stops at its own 270).
        function test_small_box_does_not_scroll() {
            box.setDraftState({ text: "short" })
            box.quote = root.quote
            waitForRendering(box)
            compare(box.maxAreaScroll, 0)
            compare(box.areaScroll, 0)
        }
        // A box given two lines and emptied before its deferred growth
        // runs (a draft loaded, then replaced on a quick switch of chats)
        // stays small: the growth counts its lines again (TASK-1037).
        function test_emptied_before_it_grows_stays_small() {
            box.clear()
            waitForRendering(box)
            verify(!box.grown, "starts small")
            const ed = editor()
            let emptied = false
            const empty = () => { if (ed.lineCount > 1 && !emptied) { emptied = true; box.setDraftState({ text: "" }) } }
            ed.lineCountChanged.connect(empty)
            box.setDraftState({ text: "one\ntwo\nthree" })
            tryVerify(() => emptied, 2000, "the lines were counted")
            ed.lineCountChanged.disconnect(empty)
            wait(50)
            compare(ed.length, 0)
            verify(!box.grown, "an empty box grown")
            // (Two lines kept: it grows.)
            box.setDraftState({ text: "one\ntwo" })
            tryVerify(() => box.grown, 2000, "two lines grow it")
        }
    }
}
