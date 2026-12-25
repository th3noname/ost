// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// A video tile's ··· menu draws its real rows (its delegate is Bound,
// TASK-0782): someone else's as a presenter in a meeting and your own, in
// Teams' order, a disabled Mute for someone muted, the divider before
// Report, and a row's tap choosing its action. Offscreen
// (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 640
    height: 480

    Ost.Theme { id: theme }

    // The call window's state the menu reads.
    QtObject {
        id: fakeCall
        property bool presenterRole: true
        property bool presenterLimited: false
        property bool oneOnOne: false
        property bool meeting: true
        property var pinnedIds: []
        property string selfId: "8:orgid:me"
        property var spotlighted: []
        property int maxSpotlights: 7
        property var liveEvent: null
        property bool pinningFull: false
        property var videoKeys: ({ "8:orgid:them": "them-video" })
        property bool incomingVideoOff: false
        property bool roomRemoteOn: false
        property bool canReportPeople: true
        property bool lowerHandsOffered: true
        property bool cameraOn: false
        property bool handRaised: false
        property string layout: "gallery"
        property bool meOverlayShown: false
        property bool meInGallery: true
        function fitted(id) { return false }
        function cameraCount() { return 1 }
    }

    Rectangle { id: dots; x: 200; y: 300; width: 24; height: 24 }

    Ost.VideoTileMenu { id: menu; call: fakeCall }

    TestCase {
        name: "VideoTileMenu"
        when: windowShown

        // The drawn rows: the Repeater's items in the menu's column.
        function rows() {
            const col = menu.contentItem
            const out = []
            for (let i = 0; i < col.children.length; i++) {
                const r = col.children[i]
                if (r.modelData !== undefined) out.push(r)
            }
            return out
        }
        function labels() { return rows().map(r => r.sep ? "—" : r.modelData.t) }
        // Open, and wait until the column has placed its rows (a click
        // before that lands on whatever row is still at the top).
        function openFor(person) {
            menu.openFor(dots, person)
            tryCompare(menu, "opened", true)
            tryVerify(() => !isPolishScheduled(menu.contentItem))
            const r = rows()
            for (let i = 1; i < r.length; i++) verify(r[i].y > r[i - 1].y, "row " + i + " below row " + (i - 1))
        }

        function cleanup() { menu.close(); tryCompare(menu, "visible", false) }

        function test_someone_elses_rows() {
            openFor({ id: "8:orgid:them", muted: true })
            compare(labels(), ["Mute participant", "Pin for me", "Spotlight for everyone", "Fit to frame", "—", "Report"])
            const r = rows()
            verify(r[0].off, "Mute participant is disabled for someone muted")
            verify(!r[1].off)
            fuzzyCompare(r[4].height, 8.67, 0.01)
            compare(r[1].height, 32)
            verify(r[1].width >= 134)
        }

        function test_a_rows_tap_chooses_its_action() {
            openFor({ id: "8:orgid:them", muted: false })
            let got = null
            const take = (action, person) => { got = [action, person.id] }
            menu.chosen.connect(take)
            mouseClick(rows()[1])
            tryVerify(() => got !== null)
            menu.chosen.disconnect(take)
            compare(got, ["pin", "8:orgid:them"])
            tryCompare(menu, "visible", false)
        }

        function test_a_disabled_row_chooses_nothing() {
            openFor({ id: "8:orgid:them", muted: true })
            let got = null
            const take = action => { got = action }
            menu.chosen.connect(take)
            mouseClick(rows()[0])
            wait(200)
            menu.chosen.disconnect(take)
            compare(got, null)
            verify(menu.opened)
        }

        function test_your_own_rows() {
            openFor({ self: true })
            compare(labels(), ["Pin for me", "Hide me", "Remove me from gallery", "Spotlight for everyone"])
            compare(menu.forId, "me")
        }
    }
}
