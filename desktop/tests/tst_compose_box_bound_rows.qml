// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The compose box (ComposeBox.qml) with its backends read through the
// Backends registry (lint round 3c): a file's chip reads its path and its
// video flag through its own id (fileChip), not parent.parent. Teams free's
// chips (a picture, a video, a file with a label) each draw their name,
// with no name that doesn't resolve and no required property left unset,
// which is how a wrong read shows under Bound.
Item {
    id: top
    width: 1000; height: 720

    QtObject {
        id: backend
        property bool personalAccount: false
        function regionalFormatsJson() { return JSON.stringify({ shortTime: "h:mm AP", longTime: "h:mm:ss AP", shortDate: "M/d/yyyy" }) }
    }
    Ost.Theme { id: theme }
    QtObject {
        id: settingsBackend
        function setting() { return "" }
        function editorSettingsJson() { return "{}" }
    }
    QtObject { id: window; property bool slackShortcuts: false }
    QtObject {
        id: chatBackend
        function sendRefusal() { return "" }
        function editorClose() {}
        function editorSetText() {}
    }
    Component.onCompleted: { Backends.core = backend; Backends.chat = chatBackend; Backends.settings = settingsBackend }

    TestCase {
        name: "ComposeBoxBoundRows"
        when: windowShown

        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign|Cannot read property/
        function box() {
            // Made here, so its type loads inside the test, where a warning
            // fails it.
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/ComposeBox.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const b = createTemporaryObject(c, top, { width: 640 })
            verify(b)
            return b
        }
        function texts(item, out) {
            if (item.text !== undefined && item.visible && typeof item.text === "string") out.push(item.text)
            for (let i = 0; i < item.children.length; ++i) texts(item.children[i], out)
            return out
        }
        function chips(b) {
            b.files = ["/nonexistent/photo.png", "/nonexistent/clip.mp4", "/nonexistent/notes.txt"]
            b.fileLabels = { "/nonexistent/notes.txt": "Notes for the call.txt" }
            waitForRendering(b)
            return texts(b, [])
        }

        // (Teams free's chips: a work account's chip, min(300, its name +
        // 80) wide with the name as wide as the chip, warns of a binding
        // loop on its width, as it did before this round; reported.)
        function test_teams_free_chips_draw_through_their_ids() {
            failOnWarning(bad)
            backend.personalAccount = true
            const t = chips(box())
            verify(t.indexOf("Notes for the call.txt") >= 0, JSON.stringify(t))
            // The picture's and the file's chips say who can edit; the
            // video's (fileChip.video) doesn't.
            compare(t.filter(s => s === "Anyone with the link can edit").length, 2, JSON.stringify(t))
        }
    }
}
