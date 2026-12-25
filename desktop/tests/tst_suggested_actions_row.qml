// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A bot message's suggested actions (SuggestedActionsRow.qml) with its
// component behaviour bound, its backends read through the Backends
// registry and each button's entry read from its typed Loader (TASK-0782):
// a plain action, a bot mention after a line break and the Like/Dislike
// thumbs each draw their own entry, and a press hands the host that entry,
// with no name that doesn't resolve and no required property left unset.
Item {
    id: top
    width: 800
    height: 400

    // What the row reads from Main.qml's context: the theme and the
    // backends (the registry's members are this test's stand-ins).
    Ost.Theme { id: theme }
    Backend { id: backend }
    ChatBackend { id: chatBackend }
    CallBackend { id: callBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatBackend
        Backends.call = callBackend
    }

    // The conversation the row reports to.
    QtObject {
        id: convo
        property var botFeedback: ({})
        property var got: []
        function suggestedAction(message, what) { got = got.concat([what]) }
    }

    Component {
        id: rowC
        Ost.SuggestedActionsRow {
            host: convo
            message: ({ id: "m1", feedback_loop: true, suggested: [
                { kind: "imBack", title: "Show my tasks" },
                { kind: "odsl", statements: [{ raw: "s0", command: { kind: "genericBotMention", title: "Ask the bot", content: "@bot help", line_break: true } }] }
            ] })
        }
    }

    TestCase {
        name: "SuggestedActionsRowRows"
        when: windowShown
        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign/

        function all(item, pred, out, seen) {
            if (!item || seen.has(item) || item.visible === false) return out
            seen.add(item)
            if (pred(item)) out.push(item)
            const d = item instanceof Item ? (item.data || []) : []
            for (let k = 0; k < d.length; k++) all(d[k], pred, out, seen)
            return out
        }

        function test_buttons_draw_their_entries() {
            failOnWarning(bad)
            const r = createTemporaryObject(rowC, top)
            verify(r)
            compare(r.lines.length, 2, "the mention's line break starts a second line")
            const labels = () => all(r, i => typeof i.label === "string" && i.e !== undefined, [], new Set()).map(i => i.label)
            tryVerify(() => labels().indexOf("Ask the bot") >= 0, 2000, "the mention draws its own title")
            verify(labels().indexOf("Show my tasks") >= 0, "the action draws its own title")
            const thumbs = all(r, i => i.modelData !== undefined && i.modelData && i.picked !== undefined, [], new Set())
            compare(thumbs.map(t => t.modelData.k), ["compliment", "problem"], "the thumbs draw Like and Dislike")
            const mention = all(r, i => i.label === "Ask the bot" && i.e !== undefined, [], new Set())[0]
            mention.clicked()
            compare(convo.got.length, 1)
            compare(convo.got[0].text, "@bot help", "the mention hands over its own content")
        }
    }
}
