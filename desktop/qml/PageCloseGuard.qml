// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick

// A hosted form's Close (TASK-0740), as Teams 26334's New event closes:
// a form nobody has typed in closes at once; one with changes asks
// Outlook's "Discard event" first (OK closes it, Cancel keeps it as it
// is). The page (a WebApp with asksBeforeClose) answers as a closing
// browser tab does: its beforeunload asks when it holds changes. Losing
// what someone typed is worse than one question too many, so the
// question is asked too when the page says it may go but keys were
// pressed in it since it loaded, when it doesn't answer in time, and
// when it can't say in time whether anyone typed.
Item {
    id: root
    /// The page (WebApp): requestPageClose, then pageCloseAllowed or
    /// pageLeaveAsked(request); pageTyped(callback). Null: Close closes
    /// at once.
    property var page: null
    /// The window's theme (the dialog's).
    required property Theme th
    /// How long the page has for each answer.
    property int answerMs: 5000
    /// The page may go: its holder hides it.
    signal closed()
    /// "" (open), "asking" (the page's beforeunload runs), "checking"
    /// (whether anyone typed), "question" (Discard event shown),
    /// "discarding" (OK'd: the page lets go).
    property string phase: ""
    property var leaveRequest: null
    readonly property bool asking: discard.visible
    function requestClose() {
        if (root.phase !== "") return
        if (!root.page) { root.closed(); return }
        root.phase = "asking"
        wait.restart()
        root.page.requestPageClose()
    }
    /// The page is gone another way (its own Save): any Close in hand ends.
    function reset() {
        wait.stop()
        root.phase = ""
        root.leaveRequest = null
        discard.close()
    }
    function finish() {
        wait.stop()
        root.phase = ""
        root.closed()
    }
    function ask(req) {
        wait.stop()
        root.phase = "question"
        root.leaveRequest = req
        discard.open()
    }
    // The page may go (its beforeunload didn't ask, or OK let it): unless
    // keys were pressed in it, it closes.
    function allowed() {
        if (root.phase === "discarding") { root.finish(); return }
        // (Not after a Close: a page closing itself, or one whose Close was
        // cancelled, stays.)
        if (root.phase !== "asking") return
        root.phase = "checking"
        wait.restart()
        root.page.pageTyped(typed => {
            if (root.phase !== "checking") return
            if (typed) root.ask(null)
            else root.finish()
        })
    }
    function leaveAsked(req) {
        // (Only a Close asks here: a page leaving for itself stays.)
        if (root.phase !== "asking") { req.dialogReject(); return }
        root.ask(req)
    }
    Connections {
        target: root.page
        ignoreUnknownSignals: true
        function onPageCloseAllowed() { root.allowed() }
        function onPageLeaveAsked(req) { root.leaveAsked(req) }
    }
    // No answer in time: the question (the page may hold a typed event);
    // after OK, the page goes whatever it says.
    Timer {
        id: wait
        interval: root.answerMs
        onTriggered: {
            if (root.phase === "discarding") root.finish()
            else if (root.phase === "asking" || root.phase === "checking") root.ask(null)
        }
    }
    DiscardEventDialog {
        id: discard
        th: root.th
        onDiscarded: {
            const r = root.leaveRequest
            root.leaveRequest = null
            if (!r) { root.finish(); return }
            root.phase = "discarding"
            wait.restart()
            r.dialogAccept()
        }
        onDismissed: {
            const r = root.leaveRequest
            root.leaveRequest = null
            if (root.phase === "question") root.phase = ""
            if (r) r.dialogReject()
        }
    }
    function okForTest() { discard.ok() }
    function cancelForTest() { discard.close() }
    function dialogForTest() { return discard }
}
