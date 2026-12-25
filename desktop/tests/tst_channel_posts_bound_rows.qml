// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A posts channel (ChannelPosts.qml) with its backends read through the
// Backends registry (lint round 3c): a card's badges read their mark through
// the rows' own ids (postTop, summaryRow), not parent, and See more's rules
// through root. A post that mentions you and its hidden replies that do
// draw both badges, with no name that doesn't resolve and no required
// property left unset, which is how a wrong read shows.
Item {
    id: top
    width: 1000
    height: 900

    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ regionalFormatsJson: JSON.stringify({ shortTime: "h:mm AP", longTime: "h:mm:ss AP", shortDate: "M/d/yyyy" }) }) }
    ChatBackend { id: chatBackend }
    CallBackend { id: callBackend }
    SettingsBackend { id: settingsBackend }
    AppHostBackend { id: appHostBackend }
    FilesBackend { id: filesBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatBackend
        Backends.call = callBackend
        Backends.settings = settingsBackend
        Backends.appHost = appHostBackend
        Backends.files = filesBackend
    }

    // The Conversation's part ChannelPosts asks of its host: post 200
    // mentions you.
    QtObject {
        id: host
        property string editingId: ""
        property string chatId: "19:posts-bound@thread.tacv2"
        property var quickReactions: ["like", "heart"]
        function replyAttached(list, i) { return false }
        function dayLabel(t) { return "" }
        function conversationStamp(t) { return "" }
        function highlight(m) { return m && m.id === "200" ? { color: "#E97548", icon: "badge-mention-16", tip: "OST Test 1 mentioned you." } : null }
        function menuOpenFor(id) { return false }
        function splitReactions(reactions) { return { main: reactions || [], overflow: [] } }
    }

    function msg(id, text, extra) {
        return Object.assign({ id: id, kind: "message", text: text, html: "<p>" + text + "</p>", sender: "OST Test 1",
                               sender_mri: "8:orgid:a", mine: false, time: "2026-12-20T10:00:00.000Z",
                               reactions: [], files: [] }, extra || {})
    }

    TestCase {
        name: "ChannelPostsBoundRows"
        when: windowShown

        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign|Unable to assign \[undefined\]|is not a function|Cannot read property/
        function find(item, test, out) {
            if (!item) return out
            if (test(item)) out.push(item)
            for (let i = 0; i < item.children.length; ++i) find(item.children[i], test, out)
            return out
        }

        function test_a_cards_badges_draw_through_their_ids() {
            failOnWarning(bad)
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/ChannelPosts.qml"))
            compare(c.status, Component.Ready, c.errorString())
            // Five replies: the first two hidden under the summary, the
            // first of them mentioning you; a long one for See more.
            const longText = "See more " + "word ".repeat(400)
            const messages = [msg("200", "a post that mentions you"),
                              msg("201", "hidden, mentions you", { root_id: "200", mention_kind: "me" }),
                              msg("202", "hidden", { root_id: "200" }),
                              msg("203", longText, { root_id: "200" }),
                              msg("204", "shown", { root_id: "200" }),
                              msg("205", "shown", { root_id: "200" })]
            const cp = createTemporaryObject(c, top, { width: 1000, height: 900, host: host, messages: messages })
            verify(cp)
            tryVerify(() => !!cp.postSlotForTest(0), 3000, "the post's card")
            waitForRendering(cp)
            const slot = cp.postSlotForTest(0)
            const badges = find(slot, o => o.name === "badge-mention-16" && o.size === 16, [])
            // The post's badge (postTop.mark) and the summary's (summaryRow.mark).
            compare(badges.length, 2, "the post's and the summary's badges")
            const summary = find(slot, o => o.objectName === "repliesSummary", [])[0]
            verify(summary && summary.visible, "the replies' summary")
        }
    }
}
