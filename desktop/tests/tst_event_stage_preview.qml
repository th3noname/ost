// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// The town hall's attendee-view preview (EventStagePreview.qml) with the
// file's component behaviour bound (TASK-0782): the meeting bar's buttons
// and devices read their own entries (barButton/deviceButton.modelData)
// and the stage's tiles their grid's size (stageGrid.tileW/H). Made hidden,
// so its tiles stream nothing (their source is empty while it's hidden):
// Q&A off isn't offered, each button has its own icon, the chat-less preview greys Chat, the camera
// and mic labels show, and the tiles are 190 x 100 (148 with a side pane).
Item {
    id: top
    width: 700
    height: 500

    // What EventStagePreview reads from Main.qml's context.
    Ost.Theme { id: theme }

    TestCase {
        name: "EventStagePreviewBound"
        when: windowShown

        function all(item, pred, out) {
            if (pred(item)) out.push(item)
            for (const k of item.children) all(k, pred, out)
            return out
        }
        function preview(props) {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/EventStagePreview.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const p = createTemporaryObject(c, top, Object.assign({ visible: false }, props))
            verify(p)
            return p
        }
        function texts(p) {
            return all(p, i => typeof i.text === "string" && i.font !== undefined, []).map(t => t.text)
        }

        function test_bar_and_tiles_without_a_side_pane() {
            failOnWarning(/ReferenceError|TypeError|is not defined|Cannot read/)
            const p = preview({ chat: false, qna: false })
            const buttons = all(p, i => i.modelData !== undefined && i.modelData.length === 6, [])
            compare(buttons.length, 4)
            // Q&A off: not offered (hidden previews have every button 0
            // wide, so its entry says so).
            compare(buttons.map(b => b.modelData[5]), [true, false, true, true])
            // Each button's icon is its own entry's.
            compare(buttons.map(b => all(b, i => i.name !== undefined && i.size === 14, [])[0].name),
                    ["chat-20", "chat-bubbles-question-20", "hand", "emoji-20"])
            // Chat greyed (no chat): its label's colour.
            const chatLabel = all(buttons[0], i => i.text === "Chat", [])[0]
            verify(chatLabel && Qt.colorEqual(chatLabel.color, "#BDBDBD"), "Chat greyed")
            const devices = all(p, i => i.modelData !== undefined && i.modelData.length === 3, [])
            compare(devices.map(d => d.modelData[1]), ["Camera", "Mic"])
            // Camera and mic on: their icons in brand.
            const camIcon = all(devices[0], i => i.name === "video-20", [])[0]
            verify(camIcon && Qt.colorEqual(camIcon.color, "#5B5FC7"), "camera icon")
            const t = texts(p)
            verify(t.indexOf("Camera") >= 0 && t.indexOf("Mic") >= 0, JSON.stringify(t))
            const tiles = all(p, i => i.modelData !== undefined && i.index !== undefined && i.radius === 4, [])
            compare(tiles.length, p.people.length)
            compare(tiles[0].width, 190)
            compare(tiles[0].height, 100)
            verify(t.indexOf("Allan") >= 0, "the first tile's name")
        }

        function test_tiles_narrow_with_a_side_pane() {
            failOnWarning(/ReferenceError|TypeError|is not defined|Cannot read/)
            const p = preview({ chat: true })
            const tiles = all(p, i => i.modelData !== undefined && i.index !== undefined && i.radius === 4, [])
            verify(tiles.length > 0)
            compare(tiles[0].width, 148)
        }
    }
}
