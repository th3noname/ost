// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --handoff-test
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

    // --handoff-test (TASK-0408): a Meet now of this account's own
    // ("OST TEST 408 handoff"), joined with the mic, audio and camera off;
    // then up to --handoff-wait=<s> (600) for another device of this
    // account (Teams) to join it: its "Add this device" leaves us in, its
    // "Transfer to this device" ends our call with Teams' handoff screen
    // (logged, captured as -handoff.png) and the window closes. Not
    // transferred by then, it leaves. Lines HANDOFF (the call store's
    // view of our devices every 15 s).
    Timer {
        running: Qt.application.arguments.indexOf("--handoff-test") >= 0 && backend.signedIn
        interval: 3000; repeat: true
        property int step: 0
        property int joinedAt: -1
        property bool seen: false
        readonly property int wait: parseInt((Qt.application.arguments.find(a => a.startsWith("--handoff-wait=")) || "--handoff-wait=600").slice(15)) || 600
        onTriggered: {
            const log = (...a) => console.warn("HANDOFF", ...a)
            if (step >= 1003 || (step >= 30 && joinedAt < 0)) { if (joinedAt < 0) log("never joined", callBackend.callState); Qt.quit(); return }
            if (step === 0) {
                needCalendar().meetNowForTest.link = ""; needCalendar().meetNowForTest.sentIn = needCalendar().meetNowForTest.panel
                calendarBackend.calendarAction("meetNow", JSON.stringify({ subject: "OST TEST 408 handoff", start: false }))
            } else if (step >= 1 && step <= 10 && joinedAt < 0 && !seen) {
                const link = needCalendar().meetNowForTest.link
                if (!link) { step++; return }
                log("meet now made", link)
                window.muteOnJoin = true; window.noAudioOnJoin = true; window.cameraOnJoin = false
                callBackend.joinMeeting(link, "OST TEST 408 handoff")
                seen = true
            } else if (seen && joinedAt < 0 && step < 30) {
                if (callBackend.callState === "connected") { joinedAt = step; log("joined", callBackend.callThreadId) }
            } else if (joinedAt >= 0 && !needCallWindow().handoff && needCallWindow().visible && step < joinedAt + Math.ceil(wait / 3)) {
                if ((step - joinedAt) % 5 === 0) {
                    callBackend.refreshOtherDeviceCalls()
                    log("waiting", callBackend.callState, "people", needCallWindow().others.length, "store", callBackend.otherDeviceCallJson ? "another call" : "only ours")
                }
            } else if (needCallWindow().handoff && step !== 999) {
                log("handoff", JSON.stringify(needCallWindow().handoffForTest().text), "reason", callBackend.callEndReason, "state", callBackend.callState)
                if (!handoffShot.done) handoffShot.start()
            } else if (joinedAt >= 0 && !needCallWindow().visible && step < 999) {
                log("window closed", "state", JSON.stringify(callBackend.callState), "reason", callBackend.callEndReason)
                step = 999
            } else if (joinedAt >= 0 && step >= joinedAt + Math.ceil(wait / 3) && step < 990) {
                log("not transferred; leaving")
                needCallWindow().leave()
                step = 990
            }
            if (step === 1000 && needCallWindow().visible) { log("window still open after leaving"); step = 1003 }
            step++
        }
    }
    ]
}
