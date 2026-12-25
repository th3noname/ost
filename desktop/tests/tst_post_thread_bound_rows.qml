// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A post's thread (PostThread.qml) with its components bound and its
// backends read through the Backends registry (lint round 3c): its replies,
// their hover bars (the Loaders' items as HoverBar) and an edit box in a
// reply and in the post (the Loaders' items as Item) draw with no name that
// doesn't resolve and no required property left unset, which is how binding
// the components wrongly shows.
Item {
    id: top
    width: 900
    height: 800

    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ regionalFormatsJson: JSON.stringify({ shortTime: "h:mm AP", longTime: "h:mm:ss AP", shortDate: "M/d/yyyy" }) }) }
    ChatBackend { id: chatBackend }
    CallBackend { id: callBackend }
    SettingsBackend { id: settingsBackend }
    CalendarBackend { id: calendarBackend }
    FilesBackend { id: filesBackend }
    AppHostBackend { id: appHostBackend }
    // (What the edit box reads from Main: no Slack keys.)
    QtObject { id: window; property bool slackShortcuts: false }
    Component.onCompleted: {
        Backends.core = backend; Backends.chat = chatBackend; Backends.call = callBackend
        Backends.settings = settingsBackend; Backends.calendar = calendarBackend
        Backends.files = filesBackend; Backends.appHost = appHostBackend
    }

    readonly property string channel: "19:bound-rows@thread.tacv2"
    function msg(id, text, extra) {
        return Object.assign({ id: id, kind: "message", text: text, html: "<p>" + text + "</p>", sender: "OST Test 2",
                               sender_mri: "8:orgid:me", mine: true, time: "2026-12-20T10:00:0" + (Number(id) % 10) + ".000Z",
                               root_id: "100", reactions: [], files: [] }, extra || {})
    }

    TestCase {
        name: "PostThreadBoundRows"
        when: windowShown

        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign|Unable to assign \[undefined\]|is not a function|Cannot read property/
        function find(item, test) {
            if (!item) return null
            if (test(item)) return item
            for (let i = 0; i < item.children.length; ++i) {
                const f = find(item.children[i], test)
                if (f) return f
            }
            return null
        }
        function thread() {
            const all = {}
            all[top.channel + ";messageid=100"] = [top.msg("100", "the post"), top.msg("101", "my reply"),
                top.msg("102", "their reply", { mine: false, sender: "OST Test 3", sender_mri: "8:orgid:other" })]
            chatBackend.setWindowScheduledJson("[]")
            chatBackend.setScheduledJson("[]")
            chatBackend.setThreadWindowsJson(JSON.stringify(all))
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/PostThread.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const pt = createTemporaryObject(c, top, { width: 900, height: 800, channelId: top.channel, rootId: "100" })
            verify(pt)
            tryVerify(() => !!pt.replyRowForTest(1), 3000, "the replies' rows")
            return pt
        }

        function test_replies_and_their_hover_bars_draw_through_their_ids() {
            failOnWarning(bad)
            const pt = thread()
            const row = pt.replyRowForTest(1)
            compare(row.modelData.id, "102", "the reply's message, handed to its row")
            verify(row.height > 0, "the reply's row has its height")
            // Hovering the reply makes its bar (repBar's item, a HoverBar).
            const p = row.mapToItem(top, 40, row.height / 2)
            mouseMove(top, p.x, p.y)
            tryVerify(() => !!find(row, o => o.moreButtonForTest !== undefined && o.visible), 3000, "the reply's hover bar")
        }

        // (One edit box a test: an edit box closed while its caret's
        // Qt.callLater is pending warns on its own, as before this round.)
        function test_an_edit_box_in_a_reply() {
            failOnWarning(bad)
            const pt = thread()
            pt.hostForTest().editingId = "101"
            tryVerify(() => !!find(pt.replyRowForTest(0), o => o.editing === true && typeof o.draftState === "function"), 3000, "the reply's edit box")
            tryVerify(() => pt.replyRowForTest(0).height > 8, 3000, "the reply's row as tall as its edit box")
        }

        function test_an_edit_box_in_the_post() {
            failOnWarning(bad)
            const pt = thread()
            pt.hostForTest().editingId = "100"
            tryVerify(() => !!find(pt.postItemForTest(), o => o.editing === true && typeof o.draftState === "function"), 3000, "the post's edit box")
            tryVerify(() => pt.postItemForTest().height > 8, 3000, "the post as tall as its edit box")
        }
    }
}
