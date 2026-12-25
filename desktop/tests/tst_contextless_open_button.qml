// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// ContextlessDialog.qml's Open button (TASK-0788), shown for an app with a
// personal place: Teams' primary button. Measured in Teams web (Chrome
// 159, OST Test 6, 2026-12-13) on a Fluent primary button:
// BrandBackground at rest (#5B5FC7 light, #4F52B2 dark),
// BrandBackgroundHover hovered (#4F52B2 light, #5B5FC7 dark) and #383966
// while it is held (BrandBackgroundPressed, the same in light and dark).
// Releasing it opens the app. Real mouse events, offscreen
// (tools/ci/qml-tests.sh).
Item {
    // The views read their backends through the Backends registry
    // (TASK-0846): its members are these stand-ins.
    Component.onCompleted: { Backends.core = backend; Backends.chat = chatBackend; Backends.appHost = appHostBackend }

    id: root
    width: 900
    height: 900

    // What ContextlessDialog reads from Main.qml's context.
    Ost.Theme { id: theme }
    QtObject {
        id: appHostBackend
        property string appDetailsJson: ""
        function appDetailsLoad(id) {
            appDetailsJson = JSON.stringify({ app: id, details: { places: { personal: true } } })
        }
    }
    QtObject {
        id: backend
        property int emoticonsVersion: 0
        signal eventsReply(string id, string json)
        function eventsRequest(kind, tag, json) {}
        function appPicture(url) { return "" }
    }
    QtObject {
        id: chatBackend
        property string teamsJson: "[]"
    }
    QtObject {
        id: chatStore
        property var list: []
    }

    Ost.ContextlessDialog { id: dialog }
    SignalSpy { id: opened; target: dialog; signalName: "openApp" }

    TestCase {
        name: "ContextlessOpenButton"
        when: windowShown

        function find(item, text) {
            if (item.text === text)
                return item
            for (let i = 0; i < item.children.length; i++) {
                const found = find(item.children[i], text)
                if (found)
                    return found
            }
            return null
        }
        function openButton() {
            dialog.show({ id: "test-app", name: "Test app" })
            let label = null
            tryVerify(() => {
                label = find(dialog.contentItem, qsTr("Open"))
                return label !== null && label.parent.visible && label.parent.width > 0
            }, 2000, "the Open button")
            // Where it settles, as a user would see it: its Column places
            // it on the frame after the dialog opens.
            const button = label.parent
            let last = ""
            let steady = 0
            tryVerify(() => {
                const p = button.mapToItem(null, 0, 0)
                const at = p.x + "," + p.y
                steady = at === last ? steady + 1 : 0
                last = at
                return steady >= 3
            }, 2000, "the Open button settled")
            return button
        }

        function init() {
            theme.dark = false
            opened.clear()
        }
        function cleanup() {
            dialog.close()
        }

        function test_lightFills() {
            const button = openButton()
            mouseMove(root, 1, 1)
            tryVerify(() => Qt.colorEqual(button.color, "#5B5FC7"), 1000, "rest: BrandBackground")
            mouseMove(button, button.width / 2, button.height / 2)
            tryVerify(() => Qt.colorEqual(button.color, "#4F52B2"), 1000, "hovered: BrandBackgroundHover")
            mousePress(button, button.width / 2, button.height / 2)
            tryVerify(() => Qt.colorEqual(button.color, "#383966"), 1000, "held: BrandBackgroundPressed")
            mouseRelease(button, button.width / 2, button.height / 2)
            compare(opened.count, 1)
            compare(opened.signalArguments[0][0], "test-app")
        }

        function test_darkFills() {
            theme.dark = true
            const button = openButton()
            mouseMove(root, 1, 1)
            tryVerify(() => Qt.colorEqual(button.color, "#4F52B2"), 1000, "rest: BrandBackground")
            mouseMove(button, button.width / 2, button.height / 2)
            tryVerify(() => Qt.colorEqual(button.color, "#5B5FC7"), 1000, "hovered: BrandBackgroundHover")
            mousePress(button, button.width / 2, button.height / 2)
            tryVerify(() => Qt.colorEqual(button.color, "#383966"), 1000, "held: BrandBackgroundPressed")
            // Released off the button: nothing opens.
            mouseMove(root, 1, 1)
            mouseRelease(root, 1, 1)
            tryVerify(() => Qt.colorEqual(button.color, "#4F52B2"), 1000, "back to rest")
            compare(opened.count, 0)
        }
    }
}
