// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls
import QtTest
import com.ost.desktop
import "../qml" as Ost

// JoinTeamPage.qml's "Join a team with a code" card (TASK-0792): a code
// typed and Add team pressed asks to join; when Teams accepts it the field
// empties and the page goes to the joined team (joined); a private team's
// code (its owners must approve) is said to be one, by name, and the page
// stays with the code; and when Teams refuses the code its dialog says so
// and the code stays to correct. Real key and mouse events, offscreen
// (tools/ci/qml-tests.sh).
Item {
    // The views read their backends through the Backends registry
    // (TASK-0846): its members are these stand-ins.
    Component.onCompleted: { Backends.chat = chatBackend }

    id: root
    width: 1200
    height: 800

    // What JoinTeamPage reads from Main.qml's context: the theme, and the
    // chat backend's stand-in (TASK-0818), which records each call.
    Ost.Theme { id: theme }
    ChatBackend { id: chatBackend }

    Ost.JoinTeamPage { id: page; anchors.fill: parent }
    SignalSpy { id: joined; target: page; signalName: "joined" }

    TestCase {
        name: "JoinTeamByCode"
        when: windowShown

        function find(item, test) {
            if (test(item))
                return item
            for (let i = 0; i < item.children.length; i++) {
                const found = find(item.children[i], test)
                if (found)
                    return found
            }
            return null
        }
        function codeField() {
            return find(page, it => it.cursorPosition !== undefined && it.Accessible.name === qsTr("Enter join code."))
        }
        function addTeam() {
            return find(page, it => it.text === qsTr("Add team") && it.clicked !== undefined)
        }
        // Types the code and presses Add team, as a person would.
        function ask(code) {
            const field = codeField()
            verify(field, "the code field")
            mouseClick(field)
            for (const c of code)
                keyClick(c)
            compare(field.text, code)
            const button = addTeam()
            verify(button && button.enabled, "Add team, enabled once there's a code")
            mouseClick(button)
            const calls = chatBackend.mockCalls.filter(c => c[0] === "channelAction")
            compare(calls.length, 1)
            compare(calls[0][1], "team-join-code")
            compare(JSON.parse(calls[0][4]).code, code)
            verify(page.codeBusy, "busy while Teams answers")
            return field
        }
        function answer(reply) {
            chatBackend.channelActionResult = JSON.stringify(Object.assign({ op: "team-join-code" }, reply))
        }
        function shown(text) {
            return !!find(root.Overlay.overlay, it => it.visible && it.text === text)
        }
        function errorShown() {
            return shown(qsTr("Couldn't join this team with that code. Double-check the code or try another one."))
        }

        function init() {
            chatBackend.mockCalls = []
            chatBackend.channelActionResult = ""
            joined.clear()
            const field = codeField()
            if (field)
                field.text = ""
        }

        function test_accepted() {
            const field = ask("ab3cd7x")
            answer({ ok: true, data: { siteInfo: { groupId: "group-1" }, skypeThreadId: "19:general@thread.tacv2" } })
            compare(joined.count, 1, "the page goes to the joined team")
            compare(joined.signalArguments[0][0], "group-1")
            compare(joined.signalArguments[0][1], "19:general@thread.tacv2")
            compare(field.text, "", "the code field empties")
            verify(!page.codeBusy)
            verify(!errorShown())
        }

        function test_privateTeam() {
            const field = ask("ab3cd7x")
            answer({ ok: true, data: { isTeamOwnerApprovalRequired: true, displayName: "OST TEST private", accessType: "Private", siteInfo: { groupId: "group-2" } } })
            compare(joined.count, 0, "nothing to open until an owner approves")
            const said = qsTr("%1 is a private team. Joining it with a code needs a team owner's approval, which OST can't ask for yet.").arg("OST TEST private")
            tryVerify(() => shown(said), 1000, "the private team, by name")
            verify(!errorShown(), "not the generic failure")
            compare(field.text, "ab3cd7x", "the code stays")
            verify(!page.codeBusy)
            const ok = find(root.Overlay.overlay, it => it.visible && it.text === qsTr("OK") && it.clicked !== undefined)
            mouseClick(ok)
            tryVerify(() => !shown(said), 1000, "OK closes it")
        }

        function test_refused() {
            const field = ask("zz00000")
            answer({ ok: false, error: "Not found" })
            compare(joined.count, 0)
            tryVerify(() => errorShown(), 1000, "Teams' unable-to-join dialog")
            compare(field.text, "zz00000", "the code stays to correct")
            verify(!page.codeBusy)
            const ok = find(root.Overlay.overlay, it => it.visible && it.text === qsTr("OK") && it.clicked !== undefined)
            verify(ok, "the dialog's OK")
            mouseClick(ok)
            tryVerify(() => !errorShown(), 1000, "OK closes the dialog")
        }
    }
}
