// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// Settings ▸ Notifications and activity ▸ Meetings' meeting-chat controls
// (MeetingChatCard.qml, TASK-0931; Codex on #839): a checkbox toggled with
// Space stays the same row and keeps the focus while the saved values come
// back (the rows follow the layout alone), and RSVP flags that arrive late
// (ECS loading after Settings opened: rsvpFlagsJson) switch the layout.
// Settings' backend is the com.ost.desktop stand-in: its meetingChatCardJson
// gives the layout for the test's flags and values.
// Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 900
    height: 700

    // What the card reads from Main.qml's context.
    Ost.Theme { id: theme }
    SettingsBackend { id: settingsBackend }

    // What the stand-in gives back: kept in one object changed in place,
    // so the card's binding depends on it no more than on the Rust
    // backend's answer (only on settingsJson and rsvpFlagsJson, as in the
    // app).
    property var state: ({ v2: true, fallback: false, failSaves: false, values: {} })
    property var saves: []
    function cardJson() {
        return JSON.stringify({ layout: root.state.v2 ? "checkboxes" : "two", declined: false, followFallback: root.state.fallback, values: root.state.values })
    }

    Ost.MeetingChatCard {
        id: card
        width: 800
        th: theme
        settings: settingsBackend
        pageShown: true
        // As Settings has it: the save shown at once (its settings JSON
        // changes, and the card reads the values again).
        onSave: cs => {
            root.saves = root.saves.concat([cs])
            const before = root.state.values
            root.state.values = cs
            settingsBackend.settingsJson = JSON.stringify({ saves: root.saves.length })
            // A save that fails: Settings puts the values back
            // (backend_settings' change_setting).
            if (root.state.failSaves && root.saves.length < 10) {
                root.state.values = before
                settingsBackend.settingsJson = JSON.stringify({ saves: root.saves.length, back: true })
            }
        }
    }

    TestCase {
        name: "MeetingChatCard"
        when: windowShown

        function init() {
            // (Any warning fails it but the icons' provider, which only the
            // app registers.)
            failOnWarning(/^(?![\s\S]*Invalid image provider: image:\/\/fluent)/)
            root.saves = []
            root.state.v2 = true
            root.state.fallback = false
            root.state.failSaves = false
            card.fallbackTried = Object.create(null)
            root.state.values = ({
                meetingChatNotification: "MeetingsUserParticipatesIn",
                meetingChatNotificationForAcceptedMeetings: "MeetingsUserIsInvitedTo",
                meetingChatNotificationForTentativeMeetings: "MeetingsUserParticipatesIn",
                meetingChatNotificationRSVPv2Accepted: true,
                meetingChatNotificationRSVPv2Tentative: true,
                meetingChatNotificationRSVPv2Follow: true,
                meetingChatNotificationRSVPv2NoResponse: false,
                meetingChatNotificationRSVPv2Declined: false
            })
            settingsBackend.mockReturns = ({ meetingChatCardJson: () => root.cardJson() })
            settingsBackend.rsvpFlagsJson = JSON.stringify({ v2: true, n: Math.random() })
            settingsBackend.settingsJson = JSON.stringify({ n: Math.random() })
        }

        function test_space_keeps_the_row_and_its_focus() {
            compare(card.layout, "checkboxes")
            const rows = card.checkRowsForTest()
            const row = card.rowForTest(0)
            verify(row !== null, "the Accepted row")
            row.forceActiveFocus()
            verify(row.activeFocus, "focused")
            verify(row.checked, "Accepted on")
            keyClick(Qt.Key_Space)
            compare(root.saves.length, 1)
            compare(root.saves[0].meetingChatNotificationRSVPv2Accepted, false)
            compare(Object.keys(root.saves[0]).length, 8)
            verify(card.checkRowsForTest() === rows, "the rows' model unchanged by the save")
            verify(card.rowForTest(0) === row, "the same row after the save")
            verify(row.activeFocus, "still focused")
            verify(!row.checked, "Accepted off")
            // Space again: the same row toggles back.
            keyClick(Qt.Key_Space)
            compare(root.saves.length, 2)
            compare(root.saves[1].meetingChatNotificationRSVPv2Accepted, true)
            verify(card.rowForTest(0) === row, "the same row after the second save")
            verify(row.activeFocus, "still focused after the second save")
        }

        function test_the_follow_sync_is_tried_once_even_when_the_save_fails() {
            // The Follow fallback with Follow off and Tentative on: Teams'
            // card saves Follow as Tentative's. The save fails (the values
            // come back): no second try.
            root.state.fallback = true
            root.state.failSaves = true
            root.state.values = Object.assign({}, root.state.values, { meetingChatNotificationRSVPv2Follow: false })
            settingsBackend.settingsJson = JSON.stringify({ n: Math.random() })
            compare(card.layout, "checkboxes")
            tryVerify(() => root.saves.length === 1, 2000, "one save")
            compare(root.saves[0].meetingChatNotificationRSVPv2Follow, true)
            wait(100)
            compare(root.saves.length, 1, "no retry after the failed save")
        }

        function test_late_flags_switch_the_layout() {
            // Settings open with the flags it had (no v2): the dropdowns.
            root.state.v2 = false
            settingsBackend.rsvpFlagsJson = JSON.stringify({ v2: false })
            compare(card.layout, "two")
            compare(card.controlsForTest().map(c => c.kind), ["dropdown", "dropdown"])
            // ECS loads later with v2 on: the checkboxes, with no settings
            // change in between.
            root.state.v2 = true
            settingsBackend.rsvpFlagsJson = JSON.stringify({ v2: true })
            compare(card.layout, "checkboxes")
            compare(card.controlsForTest().map(c => c.kind), ["checkbox", "checkbox", "checkbox", "checkbox"])
        }
    }
}
