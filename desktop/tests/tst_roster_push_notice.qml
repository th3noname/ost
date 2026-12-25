// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The meeting-updates notice (RosterPushNotice.qml, TASK-0876): shown in a
// connected meeting whose updates are missing, never in a 1:1 or group
// call or the lobby; gone by itself when an update comes; told to a screen
// reader once each time it turns on, not again while it stays. A recording
// notice already showing stays, and this one goes below it, never over it
// (placed as CallWindow.qml places both). Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 400
    height: 200

    Ost.Theme { id: theme }
    // RecordingConsent reads its call backend as Backends.call (TASK-0846):
    // the stand-in registry's member is this test's.
    CallBackend {
        id: callBackend
        Component.onCompleted: Backends.call = callBackend
    }

    Ost.RecordingConsent {
        id: recordingConsent
        y: 10.7
    }

    Ost.RosterPushNotice {
        id: notice
        th: theme
        topY: 10.7
        underHeight: recordingConsent.noticeHeight
        property var told: []
        onAnnounce: text => told = told.concat([text])
    }

    TestCase {
        name: "RosterPushNotice"
        when: windowShown
        readonly property string wording: "OST isn't getting updates about this meeting, so it can't show whether it's being recorded."

        function init() {
            notice.missing = false
            notice.meeting = false
            notice.connected = false
            notice.dismissedNow = false
            notice.told = []
            callBackend.callRecordingNotice = ""
        }

        function test_a_recording_notice_showing_stays_and_this_one_goes_below_it() {
            notice.meeting = true
            notice.connected = true
            callBackend.callRecordingNotice = JSON.stringify({ key: "r1", title: "Recording has started.", text: "Joining this meeting means you agree to it being recorded." })
            tryVerify(() => recordingConsent.noticeHeight > 0)
            const recordingY = recordingConsent.y
            compare(recordingConsent.stateForTest().notice, true)
            // The updates stop: the recording notice stays where it was,
            // and this one shows below it.
            notice.missing = true
            verify(notice.visible)
            compare(recordingConsent.stateForTest().notice, true)
            compare(recordingConsent.y, recordingY)
            verify(notice.y >= recordingConsent.y + recordingConsent.noticeHeight)
            // An update came: this one goes, the recording notice stays.
            notice.missing = false
            verify(!notice.visible)
            compare(recordingConsent.stateForTest().notice, true)
            // No recording notice: this one sits where that one would.
            callBackend.callRecordingNotice = ""
            tryCompare(recordingConsent, "noticeHeight", 0)
            notice.missing = true
            compare(notice.y, 10.7)
        }

        function test_a_meeting_without_updates_shows_it_and_says_it_once() {
            notice.meeting = true
            notice.connected = true
            verify(!notice.visible)
            notice.missing = true
            verify(notice.visible)
            compare(notice.Accessible.name, wording)
            compare(notice.Accessible.role, Accessible.AlertMessage)
            compare(notice.told, [wording])
            // Still missing: nothing more is said.
            notice.connected = true
            notice.missing = true
            compare(notice.told, [wording])
        }

        function test_an_update_takes_it_away_by_itself() {
            notice.meeting = true
            notice.connected = true
            notice.missing = true
            verify(notice.visible)
            notice.missing = false
            verify(!notice.visible)
            compare(notice.told.length, 1)
            // Missing again later (the push address lost): shown and said again.
            notice.missing = true
            verify(notice.visible)
            compare(notice.told.length, 2)
        }

        function test_never_in_a_one_to_one_call() {
            notice.meeting = false
            notice.connected = true
            notice.missing = true
            verify(!notice.visible)
            compare(notice.told, [])
        }

        function test_never_while_the_lobby_holds_us() {
            notice.meeting = true
            notice.connected = false
            notice.missing = true
            verify(!notice.visible)
            compare(notice.told, [])
            // Let in: now it shows.
            notice.connected = true
            verify(notice.visible)
            compare(notice.told, [wording])
        }

        function test_dismissed_it_stays_away_until_it_turns_on_again() {
            notice.meeting = true
            notice.connected = true
            notice.missing = true
            const close = findChild(notice, "rosterPushNoticeDismiss")
            verify(close)
            mouseClick(close)
            verify(!notice.visible)
            compare(notice.told.length, 1)
            notice.missing = false
            notice.missing = true
            verify(notice.visible)
            compare(notice.told.length, 2)
        }
    }
}
