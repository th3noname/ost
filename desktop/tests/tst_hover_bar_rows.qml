// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A message's hover bar (HoverBar.qml) with its component behaviour bound
// (TASK-0782): the quick reactions and the action buttons are delegates
// that read their row as a required property and the host through the
// bar. Each quick reaction draws and reacts (or takes back a reaction of
// ours), and each action calls its host function on the bar's message.
Item {
    id: top
    width: 600
    height: 200

    Ost.Theme { id: theme }
    Backend { id: backend }
    Component.onCompleted: Backends.core = backend

    QtObject {
        id: fakeHost
        property var quickReactions: ["like", "heart", "laugh"]
        property int reactionLimit: 20
        property string limitText: "limit"
        property var calls: []
        function react(id, key, add) { calls.push(["react", id, key, add]) }
        function startEdit(m) { calls.push(["edit", m.id]) }
        function replyWithQuote(m) { calls.push(["reply", m.id]) }
        function openReactionPicker(id) { calls.push(["picker", id]) }
        function openMessageMenu(m) { calls.push(["menu", m.id]) }
    }

    TestCase {
        name: "HoverBarRows"
        when: windowShown

        function find(item, pred, out) {
            if (pred(item)) out.push(item)
            for (let i = 0; i < item.children.length; ++i) find(item.children[i], pred, out)
            return out
        }

        function test_quick_reactions_and_actions_act_on_the_message() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/HoverBar.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const bar = createTemporaryObject(c, top, {
                x: 10, y: 50, host: fakeHost,
                message: { id: "m1", reactions: [{ mine: true, my_key: "heart" }] },
                acts: [{ key: "edit", icon: "edit-20", tip: "Edit" }, { key: "reply", icon: "arrow-reply-20", tip: "Reply" }]
            })
            verify(bar)
            const quick = find(bar, i => i.objectName === "" && i.width === 32 && i.Accessible.role === Accessible.Button && i.hasOwnProperty("mineAlready"), [])
            compare(quick.length, 3)
            compare(quick.map(q => q.modelData), ["like", "heart", "laugh"])
            compare(quick.map(q => !!q.mineAlready), [false, true, false])
            mouseClick(quick[0])
            mouseClick(quick[1])
            const acts = find(bar, i => i.hasOwnProperty("tip") && i.hasOwnProperty("modelData") && i.visible, [])
            compare(acts.map(a => a.tip), ["Edit", "Reply"])
            mouseClick(acts[0])
            mouseClick(acts[1])
            compare(fakeHost.calls, [["react", "m1", "like", true], ["react", "m1", "heart", false], ["edit", "m1"], ["reply", "m1"]])
        }
    }
}
