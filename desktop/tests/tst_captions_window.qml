// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The live captions strip (CaptionsWindow.qml) draws its captions and its
// buttons with the file's component behaviour bound (TASK-0782): the rows
// read the strip's own functions through `root`, and the inline CapButton
// reads the strip's background through `root` too. Two captions from two
// people and the RTT intro draw, named from the roster, and the buttons
// draw on a light background too, with nothing warning (a `root` the
// inline component couldn't reach would be a ReferenceError).
Item {
    id: top
    width: 900
    height: 400

    // What CaptionsWindow, its avatars and its RTT box read: the theme and
    // Avatar's backend from Main.qml's context, and the backends as Backends'
    // members (TASK-0846; the stand-in registry's members are this test's).
    Ost.Theme { id: theme }
    CallBackend {
        id: callBackend
        Component.onCompleted: Backends.call = callBackend
    }
    Backend {
        id: backend
        mockReturns: ({ regionalFormatsJson: JSON.stringify({ shortTime: "h:mm AP", longTime: "h:mm:ss AP", shortDate: "M/d/yyyy" }) })
        Component.onCompleted: Backends.core = backend
    }

    TestCase {
        name: "CaptionsWindowRows"
        when: windowShown

        function strip(props) {
            // Made here, so its type loads inside the test, where a warning
            // fails it.
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/CaptionsWindow.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const s = createTemporaryObject(c, top, Object.assign({
                width: 900, height: 300, meId: "8:orgid:me", meName: "Me",
                roster: [{ id: "8:orgid:a", name: "Ada" }, { id: "8:teamsvisitor:b", name: "Bo", guest: true }]
            }, props))
            verify(s)
            return s
        }
        function all(item, pred, out) {
            if (pred(item)) out.push(item)
            for (const k of item.children) all(k, pred, out)
            return out
        }

        function test_captions_draw_named_with_their_buttons() {
            failOnWarning(/ReferenceError|TypeError|is not defined|Cannot read/)
            const s = strip({
                rttOn: true,
                captions: [
                    { id: "0", kind: "realTimeTextIntro", userId: "", text: "" },
                    { id: "1", kind: "speech", userId: "8:orgid:a", text: "Hello there", isFinal: true },
                    { id: "2", kind: "speech", userId: "8:teamsvisitor:b", text: "Hi", isFinal: true }
                ]
            })
            const list = all(s, i => i.delegate !== undefined && i.count !== undefined, [])[0]
            verify(list, "the captions list")
            tryCompare(list, "count", 3)
            list.forceLayout()
            const texts = all(s, i => i.text !== undefined && i.visible && typeof i.text === "string", []).map(t => t.text)
            verify(texts.indexOf("Ada") >= 0, "Ada's name: " + JSON.stringify(texts))
            verify(texts.indexOf("Bo") >= 0, "Bo's name")
            verify(texts.indexOf("Hello there") >= 0, "Ada's words")
            // The rows' accessible names come through root.nameOf and root.wordsOf.
            const row = list.itemAtIndex(1)
            verify(row && !row.intro)
            compare(s.nameOf(row.modelData), "Ada")
            // The inline buttons are drawn, and read the strip's background.
            const buttons = all(s, i => i.icon !== undefined && i.tip !== undefined, [])
            verify(buttons.length >= 2, "the strip's buttons")
        }

        function test_buttons_follow_a_light_background() {
            failOnWarning(/ReferenceError|TypeError|is not defined|Cannot read/)
            const s = strip({ styles: { backgroundColor: "White", fontColor: "Black" }, captions: [] })
            verify(s.lightBackground)
            const buttons = all(s, i => i.icon !== undefined && i.tip !== undefined, [])
            verify(buttons.length >= 2)
        }
    }
}
