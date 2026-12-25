// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The Sharing control bar's menus draw their real rows (its delegates are
// Bound, TASK-0782): Layout's four modes in Teams' order with the current
// one checked, a mode's tap choosing it; Give control's people who can take
// control, a person's tap giving it to them; and its Dragger (an inline
// component given the bar as its host) moving the bar. Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 400
    height: 200

    Ost.Theme { id: theme }
    // The bar prepares and places its window through Backends.call: the
    // stand-in registry's member is this test's, set before the bar is made
    // (its Component.onCompleted reads it).
    CallBackend { id: callBackend }
    // Give control's rows draw Avatars, which read Main's `backend` by name.
    Backend { id: backend }

    // The call window's state and actions the bar reads.
    QtObject {
        id: fakeCall
        property var presentingState: ({ mode: "ContentOnly", optimize: false, control: { controllable: ["8:orgid:ann", "8:orgid:ben"], state: "" } })
        property var roster: [{ id: "8:orgid:ann", name: "Ann Lee" }, { id: "8:orgid:ben", name: "Ben Ito" }]
        property bool cameraOn: true
        property bool canVideo: true
        property bool hasAudio: true
        property bool muted: true
        property bool shareIncludeSound: false
        property bool annotating: false
        property bool annotationBusy: false
        property string controlAlert: ""
        property int seconds: 5
        property var modes: []
        property var gave: null
        function clock(s) { return "00:05" }
        function setPresenterMode(k) { modes = modes.concat([k]) }
        function screenControl(action, id) { gave = [action, id] }
        function pressMic(fromBar) {}
        function toggleCamera() {}
        function setShareOptimize(on) {}
        function showSidePane(which) {}
        function toggleAnnotation() {}
        function toggleShare() {}
    }

    property var bar: null
    Component { id: barMaker; Ost.SharingControlBar { call: fakeCall; pinned: true } }

    TestCase {
        name: "SharingControlBar"
        when: windowShown

        function find(item, pred, out) {
            if (pred(item)) out.push(item)
            for (let i = 0; i < item.children.length; i++) find(item.children[i], pred, out)
            return out
        }
        // A menu's rows, once its column has placed them (a click before
        // that lands on whatever row is still at the top).
        function rows(pred) {
            let r = []
            tryVerify(() => { r = find(root.bar.contentItem, pred, []); return r.length > 0 })
            tryVerify(() => !isPolishScheduled(r[0].parent))
            for (let i = 1; i < r.length; i++) verify(r[i].y > r[i - 1].y, "row " + i + " below row " + (i - 1))
            return r
        }
        function initTestCase() {
            Backends.call = callBackend
            root.bar = barMaker.createObject(root)
            tryCompare(root.bar, "visible", true)
        }

        function test_layout_rows() {
            root.bar.openLayoutMenuForTest()
            const r = rows(it => it.modelData !== undefined && it.modelData.key !== undefined)
            compare(r.map(x => x.modelData.label), ["Content only", "Standout", "Side-by-side", "Reporter"])
            const checked = r.filter(x => find(x, c => c.name === "view-check-16" && c.visible, []).length > 0)
            compare(checked.map(x => x.modelData.key), ["ContentOnly"])
            mouseClick(r[1])
            tryCompare(fakeCall, "modes", ["Weatherperson"])
        }

        function test_give_control_rows() {
            const give = find(root.bar.contentItem, it => it.icon === "scb-give-control" && it.label === "Give control", [])
            compare(give.length, 1)
            verify(give[0].enabled, "people can take control")
            mouseClick(give[0])
            const r = rows(it => it.modelData !== undefined && it.modelData.name !== undefined && it.modelData.key === undefined)
            compare(r.map(x => x.modelData.name), ["Ann Lee", "Ben Ito"])
            mouseClick(r[1])
            tryCompare(fakeCall, "gave", ["give", "8:orgid:ben"])
        }

        function test_the_dragger_moves_the_bar() {
            const d = find(root.bar.contentItem, it => it.leftRadius === true && it.visible, [])
            compare(d.length, 1)
            compare(root.bar.dragX, -1)
            mouseDrag(d[0], d[0].width / 2, d[0].height / 2, 40, 0)
            tryVerify(() => root.bar.dragX >= 0, 2000, "dragged")
        }
    }
}
