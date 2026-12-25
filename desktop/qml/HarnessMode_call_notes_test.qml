// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --call-notes-test --join-notes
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

    // --call-notes-test: a solo Teams meeting of your own (a calendar
    // event "OST TEST 212 notes OST" with nobody invited, made now for 30
    // minutes; OST has no calendar Meet now), joined with camera, mic and
    // audio off, then the call window's Notes: the meeting's notes as Teams
    // gets or makes them (MEETINGNOTES lines: the pane's state every 5 s),
    // captured as call-notes-{open,ready,end}.png; then it leaves, logs the
    // call state and deletes the event. --call-notes-stay keeps the call
    // two minutes longer (to open the notes from another client).
    Timer {
        running: Qt.application.arguments.indexOf("--call-notes-test") >= 0 && backend.signedIn
        interval: 5000; repeat: true
        property int step: 0
        property int held: 0
        property var ev: null
        // --call-notes-meetnow: a Meet now of your own instead (Calendar's
        // Meet now, nobody invited): Teams makes its notes by claiming the
        // collab leader (no calendar entry to delete).
        readonly property bool meetNow: Qt.application.arguments.indexOf("--call-notes-meetnow") >= 0
        // --call-notes-subject=<title> (~ for spaces): that title instead (e.g. a
        // Facilitator test meeting, TASK-0246).
        readonly property string subject: (Qt.application.arguments.find(a => a.startsWith("--call-notes-subject=")) || "").slice(21).replace(/~/g, " ") || (meetNow ? "OST TEST 212 notes meet now" : "OST TEST 212 notes OST")
        onTriggered: {
            const capCall = tag => needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-call-notes-" + tag + ".png")))
            const log = tag => console.warn("MEETINGNOTES", tag, callBackend.callState, needCallWindow().meetingNotesPaneForTest.stateForTest())
            const stay = Qt.application.arguments.some(a => a === "--call-notes-stay" || a.startsWith("--call-notes-stay="))
            if (step === 0 && meetNow) {
                needCalendar().meetNowForTest.link = ""; needCalendar().meetNowForTest.sentIn = needCalendar().meetNowForTest.panel
                calendarBackend.calendarAction("meetNow", JSON.stringify({ subject: subject, start: false }))
            } else if (step >= 1 && step <= 8 && !ev && meetNow) {
                const link = needCalendar().meetNowForTest.link
                if (!link) { step++; return }
                ev = { join_url: link }
                console.warn("MEETINGNOTES meet now made", link)
                window.muteOnJoin = true; window.noAudioOnJoin = true; window.cameraOnJoin = false
                callBackend.joinMeeting(link, subject)
                step = 9; return
            } else if (step === 0) {
                // One left from an earlier run is reused (and deleted after).
                const old = (calendarBackend.calendarJson ? JSON.parse(calendarBackend.calendarJson) : []).find(x => x.subject === subject && x.join_url)
                const s = new Date(); s.setSeconds(0, 0); const e = new Date(s.getTime() + 30 * 60000)
                if (!old && Qt.application.arguments.indexOf("--call-notes-cleanup") < 0) backend.createEvent(subject, s.toISOString(), e.toISOString(), "", true)
            } else if (step >= 1 && step <= 8 && !ev) {
                ev = (calendarBackend.calendarJson ? JSON.parse(calendarBackend.calendarJson) : []).find(x => x.subject === subject && x.join_url) || null
                // The calendar's view may not hold today (a work week on a
                // weekend): load the day around now.
                if (!ev) { calendarBackend.loadCalendar(new Date(Date.now() - 86400000).toISOString().slice(0, 19) + "Z", new Date(Date.now() + 86400000).toISOString().slice(0, 19) + "Z"); step++; return }
                // --call-notes-cleanup: only delete the meeting (made by an
                // earlier --call-notes-keep run) and its notes.
                if (Qt.application.arguments.indexOf("--call-notes-cleanup") >= 0) { console.warn("MEETINGNOTES cleanup only", ev.subject); step = 33; return }
                // Its link, for a second test account to join (--join-url).
                console.warn("MEETINGNOTES event made", ev.join_url || "")
                // --call-notes-unmuted: mic and audio on (e.g. test speech
                // for a transcript, TASK-0247).
                const unmuted = Qt.application.arguments.indexOf("--call-notes-unmuted") >= 0
                window.muteOnJoin = !unmuted; window.noAudioOnJoin = !unmuted; window.cameraOnJoin = false
                callBackend.joinMeeting(ev.join_url, subject)
                step = 9; return
            } else if (step === 9 && !ev) { console.warn("MEETINGNOTES no event"); Qt.quit() }
            else if (step === 12) { log("joined"); needCallWindow().runControl("MeetingDetailsButton") }
            else if (step === 13) { log("open"); capCall("open") }
            else if (step > 13 && step < 30) {
                const pane = needCallWindow().meetingNotesPaneForTest
                log("t" + step)
                if (step === 22) capCall("ready")
                // More actions: its items, Shared locations, See who has access
                // (Manage access) and Add to Loop workspace's address.
                if (step === 23) { console.warn("MEETINGNOTES menu", JSON.stringify(pane.menuForTest())); pane.locationsForTest(true) }
                if (step === 24) { capCall("locations"); pane.locationsForTest(false); pane.accessForTest(); pane.workspaceForTest() }
                if (step === 26) capCall("access")
                if (step === 27) pane.closeAccessForTest()
            }
            // --call-notes-stay[=<s>]: stay that long (default 72 s) before leaving.
            else if (step === 30 && stay && held++ < Math.round(parseInt((Qt.application.arguments.find(a => a.startsWith("--call-notes-stay=")) || "--call-notes-stay=72").slice(18)) / 3)) return
            else if (step === 31) { capCall("end"); callBackend.hangUp() }
            // --call-notes-keep: leave the meeting and its notes in place
            // (e.g. to make an audio recap of it; --call-notes-cleanup later).
            else if (step === 33 && Qt.application.arguments.indexOf("--call-notes-keep") >= 0) { console.warn("MEETINGNOTES after", callBackend.callState, "kept"); step = 36 }
            else if (step === 33) { console.warn("MEETINGNOTES after", callBackend.callState); if (ev && ev.id) backend.deleteEvent(ev.id) }
            else if (step === 35) backend.callNotesRequest("cleanup", "notescleanup", JSON.stringify({ prefix: subject.split(" ").slice(0, 3).join(" ") }))
            else if (step === 34) calendarBackend.loadCalendar(new Date(Date.now() - 86400000).toISOString().slice(0, 19) + "Z", new Date(Date.now() + 86400000).toISOString().slice(0, 19) + "Z")
            else if (step === 37) { console.warn("MEETINGNOTES event still there", (calendarBackend.calendarJson ? JSON.parse(calendarBackend.calendarJson) : []).some(x => x.subject === subject)); Qt.quit() }
            step++
        }
    },

    Connections {
        target: backend
        enabled: Qt.application.arguments.indexOf("--call-notes-test") >= 0 || Qt.application.arguments.indexOf("--join-notes") >= 0
        function onCallNotesReply(id, json) { if (id === "notescleanup") console.warn("MEETINGNOTES cleanup", json) }
    }
    ]
}
