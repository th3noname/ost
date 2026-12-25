// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// The New event page's Close (PageCloseGuard.qml, TASK-0740), as Teams
// desktop 26334's New event closes (testpc2, OST Test 2, 2026-12-23): with
// nothing typed it closes at once, with no dialog; with a title typed it
// asks "Discard event" / "Are you sure you want to discard this event?"
// with OK and Cancel; Cancel keeps the form and what was typed, OK closes
// it. A fake page stands in for the WebApp: it answers Close as the page's
// beforeunload would (pageCloseAllowed, or pageLeaveAsked with a request)
// and says whether keys were pressed in it (pageTyped). What someone typed
// is never lost without the question: a page that says it may go although
// keys were pressed in it, one that doesn't answer in time and one that
// can't say whether anyone typed all get it.
Item {
    id: root
    width: 900
    height: 600

    Ost.Theme { id: theme }

    QtObject {
        id: page
        property int closeRequests: 0
        /// Keys were pressed in the page.
        property bool typed: false
        /// pageTyped never answers (a hung page).
        property bool typedHangs: false
        signal pageCloseAllowed()
        signal pageLeaveAsked(var request)
        function requestPageClose() { closeRequests++ }
        function pageTyped(callback) { if (!typedHangs) callback(typed) }
    }
    Component {
        id: requestComponent
        QtObject {
            property string answer: ""
            function dialogAccept() { answer = "accept" }
            function dialogReject() { answer = "reject" }
        }
    }

    Ost.PageCloseGuard {
        id: guard
        th: theme
        page: page
        answerMs: 200
    }
    SignalSpy { id: closedSpy; target: guard; signalName: "closed" }

    TestCase {
        name: "PageCloseGuard"
        when: windowShown

        function init() {
            guard.reset()
            guard.page = page
            page.closeRequests = 0
            page.typed = false
            page.typedHangs = false
            closedSpy.clear()
        }
        function texts(item, out) {
            if (item.text !== undefined && typeof item.text === "string" && item.visible) out.push(item.text)
            for (let i = 0; i < item.children.length; i++) texts(item.children[i], out)
            return out
        }
        function dialogTexts() {
            const d = guard.dialogForTest()
            compare(d.width, 600)
            compare(d.height, 174)
            return texts(d.contentItem, [])
        }
        function askedWithRequest() {
            const req = requestComponent.createObject(root)
            guard.requestClose()
            page.pageLeaveAsked(req)
            tryVerify(() => guard.asking)
            return req
        }

        function test_untouched_closes_at_once() {
            guard.requestClose()
            compare(page.closeRequests, 1)
            page.pageCloseAllowed()
            compare(closedSpy.count, 1)
            verify(!guard.asking)
            compare(guard.phase, "")
        }
        function test_typed_asks_discard_event_ok_closes() {
            const req = askedWithRequest()
            compare(closedSpy.count, 0)
            const t = dialogTexts()
            verify(t.indexOf("Discard event") >= 0, JSON.stringify(t))
            verify(t.indexOf("Are you sure you want to discard this event?") >= 0, JSON.stringify(t))
            verify(t.indexOf("OK") >= 0 && t.indexOf("Cancel") >= 0, JSON.stringify(t))
            guard.okForTest()
            tryVerify(() => !guard.asking)
            compare(req.answer, "accept")
            // (Chromium then lets the page go: no second question.)
            page.typed = true
            page.pageCloseAllowed()
            compare(closedSpy.count, 1)
            verify(!guard.asking)
        }
        function test_after_ok_a_page_that_doesnt_let_go_still_closes() {
            askedWithRequest()
            guard.okForTest()
            tryCompare(closedSpy, "count", 1, 2000)
        }
        function test_cancel_keeps_the_form() {
            const req = askedWithRequest()
            guard.cancelForTest()
            tryVerify(() => !guard.asking)
            compare(req.answer, "reject")
            compare(guard.phase, "")
            // Nothing closes later either.
            wait(400)
            compare(closedSpy.count, 0)
            // Close again asks again.
            guard.requestClose()
            compare(page.closeRequests, 2)
        }
        function test_escape_is_cancel() {
            const req = askedWithRequest()
            keyClick(Qt.Key_Escape)
            tryVerify(() => !guard.asking)
            compare(req.answer, "reject")
            compare(closedSpy.count, 0)
        }
        // The page said it may go, but keys were pressed in it: the question.
        function test_typed_but_the_page_never_asked() {
            page.typed = true
            guard.requestClose()
            page.pageCloseAllowed()
            tryVerify(() => guard.asking)
            compare(closedSpy.count, 0)
            verify(dialogTexts().indexOf("Discard event") >= 0)
            guard.cancelForTest()
            tryVerify(() => !guard.asking)
            wait(400)
            compare(closedSpy.count, 0)
            // Close again, then OK: it closes.
            guard.requestClose()
            page.pageCloseAllowed()
            tryVerify(() => guard.asking)
            guard.okForTest()
            tryCompare(closedSpy, "count", 1)
        }
        // No answer at all from the page in time: the question, not a close.
        function test_a_page_that_never_answers_asks() {
            guard.requestClose()
            tryVerify(() => guard.asking, 2000)
            compare(closedSpy.count, 0)
            guard.cancelForTest()
            tryVerify(() => !guard.asking)
            // (Its close, arriving late after Cancel, doesn't close it.)
            page.pageCloseAllowed()
            wait(400)
            compare(closedSpy.count, 0)
            guard.requestClose()
            tryVerify(() => guard.asking, 2000)
            guard.okForTest()
            tryCompare(closedSpy, "count", 1)
        }
        // The page may go but can't say whether anyone typed: the question.
        function test_a_page_that_cant_say_whether_typed_asks() {
            page.typedHangs = true
            guard.requestClose()
            page.pageCloseAllowed()
            tryVerify(() => guard.asking, 2000)
            compare(closedSpy.count, 0)
            guard.okForTest()
            tryCompare(closedSpy, "count", 1)
        }
        function test_a_page_asking_on_its_own_stays_quietly() {
            const req = requestComponent.createObject(root)
            page.pageLeaveAsked(req)
            compare(req.answer, "reject")
            verify(!guard.asking)
            compare(closedSpy.count, 0)
        }
        function test_a_page_closing_itself_stays() {
            page.pageCloseAllowed()
            compare(closedSpy.count, 0)
        }
        function test_no_page_closes_at_once() {
            guard.page = null
            guard.requestClose()
            compare(closedSpy.count, 1)
        }
        function test_a_second_close_while_asking_is_ignored() {
            askedWithRequest()
            guard.requestClose()
            compare(page.closeRequests, 1)
            guard.cancelForTest()
            tryVerify(() => !guard.asking)
        }
    }
}
