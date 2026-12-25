// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --card-quick-test
//
// A test-harness mode (TASK-0866), moved out of HarnessTimers.qml. Only
// test-harness builds have it (desktop/build.rs). HarnessTimers.qml makes
// it when the run has one of the flags above ("always": in every harness
// run), in its own context: harness.<name>, HarnessTimers.qml's ids and
// Main.qml's (window, backend, ...) are in scope here as they were there.
// tools/harness/harness_modes.py check keeps that line in step with the
// blocks' own running conditions.

import QtQuick
// The names this file reads unqualified are HarnessTimers.qml's and
// Main.qml's (its context), which the linter can't see from here:
// qmllint disable unqualified
QtObject {
    property list<QtObject> timers: [

    // --card-quick-test (TASK-0951, no account needed): a profile card's
    // quick message through Main.qml's own wiring. The card made by Main's
    // component gets Main's sender (logs CARD quick wired true), the send
    // goes to that sender, and with no account it fails and is kept on the
    // card with Retry and Delete (CARD quick unsent ... shown true).
    Timer {
        running: Qt.application.arguments.indexOf("--card-quick-test") >= 0
        interval: 1500; repeat: true
        property int step: 0
        readonly property string who: "8:orgid:00000000-0000-0000-0000-0000000009a1"
        readonly property string text: "OST TASK-0951 card quick check"
        function shown(item) {
            if (!item || !item.visible) return false
            if (item.text === text) return true
            for (let i = 0; i < item.children.length; i++) if (shown(item.children[i])) return true
            return false
        }
        onTriggered: {
            const c = window.needProfileCard()
            if (step === 0) {
                c.show(who)
                console.warn("CARD quick wired", c.quickSender === cardQuickSender, "sender", !!c.quickSender)
            } else if (step === 1) {
                // The card's Send, as its box sends: Main's onQuickMessage.
                c.quickMessage(who, "OST Test 2", text)
                console.warn("CARD quick sending", JSON.stringify(cardQuickSender.sending.map(x => x.text)))
            } else if (step >= 3) {
                const kept = cardQuickSender.unsent.map(x => x.text)
                console.warn("CARD quick unsent", JSON.stringify(kept), "shown", shown(c.contentItem))
                if (kept.length || step >= 10) Qt.quit()
            }
            step++
        }
    }
    ]
}
