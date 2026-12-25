// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --meeting-chat-card-test
// harness-no-account: --meeting-chat-card-test=layouts => MCC-DONE 0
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

    // --meeting-chat-card-test[=layouts] [--shots=<dir>] (TASK-0931): Settings ▸
    // Notifications and activity ▸ Meetings' meeting-chat controls for each
    // set of RSVP flags (MeetingChatCard's flagsForTest) as Teams 26334's
    // Settings shows them: the two dropdowns (with or without meeting-chat
    // notifications), the one, none, the four checkboxes, with Declined,
    // with the Follow fallback (Tentative/Follow), and v2 without
    // meeting-chat notifications (the dropdowns). "MCC ok|FAIL <case>
    // <controls>" each and a picture (mcc-<case>.png). Then the saves, each
    // handed to the harness until it quits (savesToTest: nothing reaches
    // Teams, not even your own card's later Follow sync): a
    // dropdown's change saves all eight values with it; the fallback's
    // checkbox sets Tentative and Follow; a Follow that differs from
    // Tentative under the fallback is saved as Tentative's, once, and never
    // without the fallback flag; the checkbox rows stay the same while
    // values change. Last, your
    // own card ("MCC own <layout> <controls> flags <flags> would-save
    // <saves>", mcc-own.png: the live check's read). "MCC-DONE <failures>" and quit.
    Timer {
        readonly property var args: Qt.application.arguments
        // (=layouts: the eight flag sets' cards only, with no account: that
        // the card loads from the app's module and shows each layout.)
        readonly property bool layoutsOnly: args.indexOf("--meeting-chat-card-test=layouts") >= 0
        running: layoutsOnly || (args.indexOf("--meeting-chat-card-test") >= 0 && backend.signedIn && settingsBackend.settingsJson.indexOf("\"loaded\":true") >= 0)
        interval: 1500; repeat: true
        readonly property string dir: (args.find(a => a.startsWith("--shots=")) || "--shots=.").slice(8) + "/"
        property int step: 0
        property int fails: 0
        property var saved: []
        property var row0: null
        readonly property string two1: "Meeting chat notifications for meetings I've accepted"
        readonly property string two2: "Meeting chat notifications for meetings marked as tentative or no response"
        // [case, flags, the controls' labels in order ("d:" a dropdown, "c:" a checkbox)]
        readonly property var cases: [
            ["two", { chatNotifications: true, rsvpDropdowns: true, v2: false }, ["d:" + two1, "d:" + two2]],
            ["two-no-notifications", { chatNotifications: false, rsvpDropdowns: true, v2: false }, ["d:" + two1, "d:" + two2]],
            ["one", { chatNotifications: true, rsvpDropdowns: false, v2: false }, ["d:Meeting chat notifications"]],
            ["none", { chatNotifications: false, rsvpDropdowns: false, v2: false }, []],
            ["checkboxes", { chatNotifications: true, rsvpDropdowns: true, v2: true, v2Declined: false, v2FollowFallback: false }, ["c:Accepted", "c:Tentative", "c:Follow", "c:No response"]],
            ["checkboxes-declined", { chatNotifications: true, v2: true, v2Declined: true, v2FollowFallback: false }, ["c:Accepted", "c:Tentative", "c:Follow", "c:No response", "c:Declined"]],
            ["checkboxes-fallback", { chatNotifications: true, v2: true, v2Declined: false, v2FollowFallback: true }, ["c:Accepted", "c:Tentative/Follow", "c:No response"]],
            ["v2-no-notifications", { chatNotifications: false, rsvpDropdowns: true, v2: true }, ["d:" + two1, "d:" + two2]]
        ]
        function sv() { return needSettings() }
        function mcc() { return needSettings().meetingChatCardItemForTest() }
        function addSave(cs) { saved.push(cs) }
        function shot(n) { window.contentItem.grabToImage(r => r.saveToFile(dir + "mcc-" + n + ".png")) }
        function check(name, ok, what) {
            if (!ok) fails++
            console.warn("MCC " + (ok ? "ok  " : "FAIL") + " " + name + " " + what)
        }
        function described(cs) { return JSON.stringify(cs.map(c => c.kind === "dropdown" ? "d:" + c.label + "=" + c.value : "c:" + c.label + "=" + c.checked)) }
        function labels(cs) { return cs.map(c => (c.kind === "dropdown" ? "d:" : "c:") + c.label) }
        onTriggered: {
            const s = sv()
            const m = mcc()
            const n = cases.length
            if (step === 0) {
                // (Saves handed to the harness before the page opens: the
                // page's Follow-fallback sync must not reach Teams either,
                // Codex on #839.)
                m.savesToTest = true
                m.saveForTest.connect(addSave)
                rail.current = "settings"
                s.pageForTest("notifications")
            } else if (step >= 1 && step <= 2 * n) {
                // Odd steps set a case's flags, even ones read it.
                const c = cases[Math.floor((step - 1) / 2)]
                if (step % 2 === 1) { m.flagsForTest = c[1]; s.meetingChatScrollForTest() }
                else {
                    const cs = m.controlsForTest()
                    check(c[0], JSON.stringify(labels(cs)) === JSON.stringify(c[2]), described(cs))
                    shot(c[0])
                }
            } else if (step === 2 * n + 1 && layoutsOnly) {
                // (The saves stay the harness's until it quits.)
                console.warn("MCC layouts-only: no saves, no own card")
                step = 1000
                return
            } else if (step === 2 * n + 1) {
                // A dropdown's change: tentative or no response to Unmute.
                m.flagsForTest = cases[0][1]
                saved = []
                m.pickForTest(1, 1)
            } else if (step === 2 * n + 2) {
                const v = m.card.values
                const cs = saved.length === 1 ? saved[0] : {}
                const want = Object.assign({}, v, { meetingChatNotificationForTentativeMeetings: "MeetingsUserIsInvitedTo" })
                check("save-dropdown", saved.length === 1 && Object.keys(cs).length === 8 && JSON.stringify(Object.keys(want).sort().map(k => [k, cs[k]])) === JSON.stringify(Object.keys(want).sort().map(k => [k, want[k]])), JSON.stringify(saved))
                // The fallback's checkbox off.
                m.flagsForTest = cases[6][1]
                saved = []
            } else if (step === 2 * n + 3) {
                m.toggleForTest(1, false)
            } else if (step === 2 * n + 4) {
                const cs = saved.length === 1 ? saved[0] : {}
                check("save-fallback", saved.length === 1 && Object.keys(cs).length === 8 && cs.meetingChatNotificationRSVPv2Tentative === false && cs.meetingChatNotificationRSVPv2Follow === false, JSON.stringify(saved))
                // Follow differing from Tentative under the fallback: synced once.
                // (The pairs tried so far forgotten: the account's own values
                // may have tried this pair in the layout cases, whose saves
                // were the harness's: Codex on #839.)
                saved = []
                m.fallbackTried = Object.create(null)
                m.valuesForTest = { meetingChatNotificationRSVPv2Tentative: true, meetingChatNotificationRSVPv2Follow: false }
            } else if (step === 2 * n + 5) {
                m.valuesForTest = { meetingChatNotificationRSVPv2Tentative: true, meetingChatNotificationRSVPv2Follow: false, meetingChatNotificationRSVPv2Accepted: true }
            } else if (step === 2 * n + 6) {
                check("fallback-sync", saved.length === 1 && saved[0].meetingChatNotificationRSVPv2Follow === true && saved[0].meetingChatNotificationRSVPv2Tentative === true, JSON.stringify(saved))
                // Never without the fallback flag: the same differing values
                // under the four checkboxes, then the two dropdowns.
                saved = []
                m.flagsForTest = cases[4][1]
            } else if (step === 2 * n + 7) {
                m.flagsForTest = cases[0][1]
            } else if (step === 2 * n + 8) {
                check("no-sync-without-fallback", saved.length === 0, JSON.stringify(saved))
                // The checkbox rows stay the same objects while values change
                // (a toggled one keeps its focus: Codex on #839).
                m.flagsForTest = cases[4][1]
                row0 = m.rowForTest(0)
                m.valuesForTest = { meetingChatNotificationRSVPv2Accepted: false }
            } else if (step === 2 * n + 9) {
                check("rows-kept", row0 !== null && m.rowForTest(0) === row0 && JSON.stringify(labels(m.controlsForTest())) === JSON.stringify(cases[4][2]) && m.controlsForTest()[0].checked === false, described(m.controlsForTest()))
                // Your own card, as it shows for your flags and settings. The
                // saves stay the harness's until it quits: your own values may
                // still sync Follow later (Qt.callLater), and that must not
                // reach Teams either (Codex on #839).
                saved = []
                m.valuesForTest = null
                m.flagsForTest = null
                s.meetingChatScrollForTest()
            } else if (step === 2 * n + 10) {
                const card = m.card
                console.warn("MCC own " + card.layout + " " + described(m.controlsForTest()) + " flags " + backend.rsvpSettingsJson() + " would-save " + JSON.stringify(saved))
                shot("own")
            } else {
                console.warn("MCC-DONE " + fails)
                Qt.quit()
                return
            }
            step++
        }
    }
    ]
}
