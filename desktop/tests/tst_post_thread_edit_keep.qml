// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A reply being edited in a post's thread (PostThread.qml) keeps its edit
// box, and what was typed in it, while the thread changes (TASK-0918): a new
// reply comes, someone reacts to a reply, the scheduled replies are read
// again. The replies were a plain array as the Repeater's model, so each
// change made every reply's delegate again, and the edit box came back with
// the message as it was sent. Offscreen, with the backends' stand-ins
// (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 900
    height: 800

    // What PostThread reads from Main.qml's context.
    Ost.Theme { id: theme }
    Backend { id: backend }
    ChatBackend { id: chatBackend }
    CallBackend { id: callBackend }
    SettingsBackend { id: settingsBackend }
    CalendarBackend { id: calendarBackend }
    FilesBackend { id: filesBackend }
    AppHostBackend { id: appHostBackend }
    // The thread reads them through the Backends registry (TASK-0846).
    Component.onCompleted: {
        Backends.core = backend; Backends.chat = chatBackend; Backends.call = callBackend
        Backends.settings = settingsBackend; Backends.calendar = calendarBackend
        Backends.files = filesBackend; Backends.appHost = appHostBackend
    }

    readonly property string channel: "19:edit-keep@thread.tacv2"
    readonly property string key: channel + ";messageid=100"

    function msg(id, text, extra) {
        return Object.assign({ id: id, kind: "message", text: text, html: "<p>" + text + "</p>", sender: "OST Test 2",
                               sender_mri: "8:orgid:me", mine: true, time: "2026-12-20T10:00:0" + (Number(id) % 10) + ".000Z",
                               root_id: "100", reactions: [], files: [] }, extra || {})
    }
    function setThread(rows) {
        const all = {}
        all[root.key] = rows
        chatBackend.setThreadWindowsJson(JSON.stringify(all))
    }

    Ost.PostThread {
        id: pt
        width: 900
        height: 800
        channelId: root.channel
        rootId: "100"
    }

    /// The edit box open in reply row `i` (its Loader's item), if any.
    function editBox(i) {
        const rep = pt.replyRowForTest(i)
        if (!rep) return null
        for (const c of rep.children)
            if (c.item && c.item.editing === true) return c.item
        return null
    }

    TestCase {
        name: "PostThreadEditKeep"
        when: windowShown

        function init() {
            chatBackend.setWindowScheduledJson("[]")
            chatBackend.setScheduledJson("[]")
            root.setThread([root.msg("100", "the post"), root.msg("101", "first reply"), root.msg("102", "second reply")])
            pt.hostForTest().editingId = "101"
            tryVerify(() => root.editBox(0) !== null, 2000, "the edit box opens")
        }

        function cleanup() { pt.hostForTest().editingId = "" }

        function test_a_new_reply_keeps_the_edit() {
            const box = root.editBox(0)
            box.objectName = "typed in"
            root.setThread([root.msg("100", "the post"), root.msg("101", "first reply"), root.msg("102", "second reply"),
                            root.msg("103", "someone else's reply", { mine: false, sender: "OST Test 3", sender_mri: "8:orgid:other" })])
            compare(pt.replyRowForTest(2) !== null, true)
            compare(root.editBox(0), box)
            compare(root.editBox(0).objectName, "typed in")
        }

        function test_a_reaction_keeps_the_edit() {
            const box = root.editBox(0)
            box.objectName = "typed in"
            root.setThread([root.msg("100", "the post"), root.msg("101", "first reply"),
                            root.msg("102", "second reply", { reactions: [{ key: "like", count: 1, mine: false, users: [] }] })])
            compare(root.editBox(0), box)
            // (The reacted reply's row reads its message again.)
            compare(pt.replyRowForTest(1).modelData.reactions.length, 1)
        }

        function test_the_scheduled_list_read_again_keeps_the_edit() {
            const box = root.editBox(0)
            box.objectName = "typed in"
            const sched = [{ id: "7001", conversation: root.key, send_at_ms: 1797800000000,
                             message: root.msg("7001", "later", { root_id: "100" }) }]
            chatBackend.setWindowScheduledJson(JSON.stringify(sched))
            compare(root.editBox(0), box)
            // The same list again (another window opened, a roamed draft).
            chatBackend.setWindowScheduledJson(JSON.stringify(sched.slice()))
            chatBackend.setScheduledJson(JSON.stringify(sched))
            compare(root.editBox(0), box)
            compare(root.editBox(0).objectName, "typed in")
        }
    }
}
