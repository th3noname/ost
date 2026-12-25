// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A conversation (Conversation.qml) with its backends read through the
// Backends registry (lint round 3c): a message's cards read their card
// through the card Loader's id (cardLoader.modelData), an agent's line its
// font through its Text's id, the typing dots their index through theirs,
// and the hover bar and the edit box through their Loaders' items, typed.
// A group chat's messages with a hero card, a list card, an agent's message
// and one of mine draw, show their hover bar and open an edit box with no
// name that doesn't resolve and no required property left unset, which is
// how a wrong read shows.
Item {
    id: top
    width: 1000
    height: 760

    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ regionalFormatsJson: JSON.stringify({ shortTime: "h:mm AP", longTime: "h:mm:ss AP", shortDate: "M/d/yyyy", shortDateNoYear: "M/d", longDate: "dddd, MMMM d, yyyy", longDateNoYear: "dddd, MMMM d" }) }) }
    ChatBackend { id: chatBackend }
    CallBackend { id: callBackend }
    SettingsBackend { id: settingsBackend }
    FilesBackend { id: filesBackend }
    AppHostBackend { id: appHostBackend }
    // (What it still reads from Main.qml's context.)
    QtObject { id: chatStore; property var list: []; property var byId: ({}) }
    QtObject { id: window; property bool slackShortcuts: false }
    Component.onCompleted: {
        Backends.core = backend; Backends.chat = chatBackend; Backends.call = callBackend
        Backends.settings = settingsBackend; Backends.files = filesBackend; Backends.appHost = appHostBackend
    }

    readonly property string chat: "19:bound-rows@thread.v2"
    function msg(id, text, extra) {
        return Object.assign({ id: id, kind: "message", text: text, html: "<p>" + text + "</p>", sender: "OST Test 2",
                               sender_mri: "8:orgid:b", mine: false, time: "2026-12-20T10:00:0" + (Number(id) % 10) + ".000Z",
                               reactions: [], files: [], cards: [] }, extra || {})
    }

    TestCase {
        name: "ConversationBoundRows"
        when: windowShown

        // (Not "is not a function": Mri's functions warn so here, a
        // singleton this folder import doesn't load as one.)
        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign|Unable to assign \[undefined\]|Cannot read property/
        function find(item, test) {
            if (!item) return null
            if (test(item)) return item
            for (let i = 0; i < item.children.length; ++i) {
                const f = find(item.children[i], test)
                if (f) return f
            }
            return null
        }

        function test_cards_an_agent_and_the_typing_dots_draw_through_their_ids() {
            failOnWarning(bad)
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/Conversation.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const messages = [
                top.msg("1797900000001", "a hero card", { cards: [{ content_type: "application/vnd.microsoft.card.hero", content: { title: "Hero title", text: "Hero text" } }] }),
                top.msg("1797900000002", "a list card", { cards: [{ content_type: "application/vnd.microsoft.teams.card.list", content: { title: "List title", items: [] } }] }),
                top.msg("1797900000003", "an agent's answer", { ai_agent: true, sender: "OST Agent" }),
                top.msg("1797900000004", "mine", { mine: true, sender: "OST Test 1", sender_mri: "8:orgid:a" })]
            const conv = createTemporaryObject(c, top, { width: 1000, height: 760, chatId: top.chat, isGroup: true, messages: messages,
                                                         typingText: "OST Test 2 is typing" })
            verify(conv)
            waitForRendering(conv)
            tryVerify(() => conv.listForTest().count === 4, 3000, "the messages' rows")
            // The cards (cardLoader.modelData's content).
            tryVerify(() => !!find(conv, o => o.content && o.content.title === "Hero title" && o.visible), 3000, "the hero card")
            verify(!!find(conv, o => o.content && o.content.title === "List title" && o.visible), "the list card")
            // A message's hover bar (actions' item, a HoverBar).
            const bar = conv.hoverBarForTest("1797900000001")
            verify(!!bar && bar.moreButtonForTest !== undefined, "the hover bar")
            // My message's edit box (editLoader's item, a ComposeBox).
            conv.editingId = "1797900000004"
            tryVerify(() => !!conv.editBoxForTest(), 3000, "the edit box")
            conv.editingId = ""
        }
    }
}
