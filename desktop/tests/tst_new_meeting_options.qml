// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A new meeting's Options pane through CalendarView's onSubmit (TASK-1091):
// what the user picked in "Who can bypass the lobby?" and "Record and
// transcribe automatically" reaches calendarAction("schedule") as the
// meeting options to set, only what was picked; both lists open at
// "Organization default", which sends nothing, and every real value picked
// ("Off" too) is sent; a meeting without Teams offers none; the
// schedule answer's options that weren't set are said until the notice is
// closed. Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 1200
    height: 900

    Ost.Theme { id: theme }

    // (The form's bodies go through the backend's sanitizer: as given.)
    Backend { id: backend; mockReturns: ({ safeRichHtml: h => h, regionalFormatsJson: "{}" }) }
    ChatBackend { id: chatBackend }
    SettingsBackend { id: settingsBackend }
    FilesBackend { id: filesBackend }
    AppHostBackend { id: appHostBackend }

    Ost.CalendarView {
        id: view
        anchors.fill: parent
    }

    SignalSpy {
        id: actions
        target: view
        signalName: "calendarAction"
    }

    TestCase {
        name: "NewMeetingOptions"
        when: windowShown

        function newForm() {
            view.newAgentMeeting(null, "Plan", "2027-01-11T09:00:00", 30, "")
            const form = view.form
            verify(form, "the form")
            // (A Teams meeting, whatever the organization's default for new
            // events: the pane is offered with one.)
            form.online = true
            return form
        }
        function drop(name) {
            const d = findChild(view, name)
            verify(d, name)
            return d
        }
        // The one schedule the save sent.
        function scheduled(form) {
            actions.clear()
            form.primaryAction()
            const sent = []
            for (let i = 0; i < actions.count; i++)
                if (actions.signalArguments[i][0] === "schedule")
                    sent.push(JSON.parse(actions.signalArguments[i][1]))
            compare(sent.length, 1, "one schedule")
            return sent[0]
        }

        function test_the_picks_reach_the_schedule() {
            const form = newForm()
            drop("lobbyBypassDropdown").chosen("Only organizers and co-organizers")
            drop("recordAutoDropdown").chosen("On")
            const a = scheduled(form)
            compare(a.options, { AutoAdmittedUsers: "OrganizerOnly", AutoRecordAndTranscribeMode: "AutoRecordingAndTranscription" })
            compare(a.form.subject, "Plan")
        }

        // Both lists open at "Organization default", which claims no value
        // and sends nothing; every real value is a pick and is sent, "Off"
        // too; going back to the default takes the pick away.
        function test_the_organizations_default_sends_nothing_and_off_is_sent() {
            let form = newForm()
            const rec = drop("recordAutoDropdown")
            const lobby = drop("lobbyBypassDropdown")
            compare(rec.value, "Organization default")
            compare(lobby.value, "Organization default")
            compare(scheduled(form).options, {}, "untouched: nothing sent")
            form = newForm()
            drop("recordAutoDropdown").chosen("Off")
            drop("lobbyBypassDropdown").chosen("People in my org and guests")
            compare(scheduled(form).options, { AutoRecordAndTranscribeMode: "Off", AutoAdmittedUsers: "EveryoneInCompany" }, "Off chosen: sent")
            form = newForm()
            drop("recordAutoDropdown").chosen("On")
            drop("recordAutoDropdown").chosen("Organization default")
            compare(drop("recordAutoDropdown").value, "Organization default")
            compare(scheduled(form).options, {}, "back to the default: nothing sent")
            // A new form forgets the last one's picks.
            form = newForm()
            drop("lobbyBypassDropdown").chosen("Everyone")
            form = newForm()
            compare(drop("lobbyBypassDropdown").value, "Organization default")
            compare(scheduled(form).options, {})
        }

        // A virtual appointment's recording starts at the default too.
        function test_a_virtual_appointment_claims_no_recording_value() {
            view.openVirtualAppointment()
            verify(view.form.virtualAppointment, "a virtual appointment")
            compare(drop("recordAutoDropdown").value, "Organization default")
            compare(view.form.optionPicks, {})
        }

        function test_an_event_without_teams_offers_no_options() {
            const form = newForm()
            drop("lobbyBypassDropdown").chosen("Everyone")
            form.online = false
            verify(!drop("lobbyBypassDropdown").visible, "no lobby option")
            verify(!drop("recordAutoDropdown").visible, "no record option")
            compare(scheduled(form).options, {})
        }

        function failed(subject, names) {
            return JSON.stringify({ id: subject, meetingOptions: { set: [], failed: names, error: "500", subject: subject } })
        }
        function fine(subject) {
            return JSON.stringify({ id: subject, meetingOptions: { set: ["AutoAdmittedUsers"], failed: [], error: "", subject: subject } })
        }

        function test_options_not_set_are_said_until_closed() {
            const notice = findChild(view, "optionsNotSetNotice")
            verify(notice, "the notice")
            view.optionsNotSet = []
            view.actionDone("schedule", failed("Plan", ["AutoAdmittedUsers"]), "")
            verify(notice.visible, "said")
            compare(view.optionsNotSet, [{ subject: "Plan", options: "\u201cWho can bypass the lobby?\u201d" }])
            wait(200)
            verify(notice.visible, "still said")
            // Every pick set, or none picked: nothing more said, nothing taken back.
            view.actionDone("schedule", fine("Other"), "")
            view.actionDone("schedule", JSON.stringify({ id: "E" }), "")
            compare(view.optionsNotSet.length, 1)
            verify(notice.visible)
            view.optionsNotSet = []
            verify(!notice.visible, "closed")
        }

        // Two saves close together, answered in reverse order: the first
        // one's options not set, the second's all set. The notice names the
        // first meeting, and stays.
        function test_answers_in_any_order_name_their_own_meeting() {
            view.optionsNotSet = []
            view.actionDone("schedule", fine("Second"), "")
            view.actionDone("schedule", failed("First", ["AutoRecordAndTranscribeMode"]), "")
            compare(view.optionsNotSet, [{ subject: "First", options: "\u201cRecord and transcribe automatically\u201d" }])
            view.actionDone("schedule", fine("Third"), "")
            compare(view.optionsNotSet.length, 1, "kept after a later fine answer")
            // Two failures: both lines.
            view.actionDone("schedule", failed("Fourth", ["AutoAdmittedUsers"]), "")
            compare(view.optionsNotSet.map(x => x.subject), ["First", "Fourth"])
            view.optionsNotSet = []
        }
    }
}
