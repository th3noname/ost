// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// Write with Copilot (CopilotPopover.qml) reading its compose box untyped
// (TASK-0782: typed as ComposeBox, which holds the popup, the module had a
// cyclic dependency). What it reads from the box: whether there's text,
// the editor (selected all when nothing is, and a selection rewrites only
// itself), the draft's HTML or the selection escaped, and the box's focus
// when it closes. Rewrite asks the chat backend with the draft; only this
// popup's answers count; Replace hands the answer back. Offscreen
// (tools/ci/qml-tests.sh).
Item {
    id: top
    width: 900
    height: 700

    // What the popup reads: the theme from Main.qml's context and its chat
    // backend as Backends.chat (TASK-0846; the stand-in registry's member
    // is this test's).
    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ regionalFormatsJson: "{}" }) }
    ChatBackend {
        id: chatBackend
        Component.onCompleted: Backends.chat = chatBackend
    }

    // ComposeBox's part: its editor and the functions the popup calls.
    Item {
        id: compose
        y: 500; width: 700; height: 120
        property int focused: 0
        readonly property alias editor: input
        function plainText() { return input.getText(0, input.length) }
        function focusEditor() { focused++ }
        function escapeHtml(t) { return t.replace(/&/g, "&amp;").replace(/</g, "&lt;") }
        function formattedText() { return "<p>" + compose.plainText() + "</p>" }
        TextEdit { id: input; width: parent.width; height: parent.height }
    }

    SignalSpy { id: replacedSpy; signalName: "replaced" }

    TestCase {
        name: "CopilotPopover"
        when: windowShown

        function popover() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/CopilotPopover.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const p = createTemporaryObject(c, top, { compose: compose, box: compose, threadId: "19:abc@thread.v2" })
            verify(p)
            replacedSpy.target = p; replacedSpy.clear()
            return p
        }

        function rewrites() {
            return chatBackend.mockCalls.filter(c => c[0] === "composeCopilotRewrite").map(c => [c[1], JSON.parse(c[2])])
        }

        function test_rewrite_asks_with_the_draft_and_replaces() {
            failOnWarning(/CopilotPopover\.qml.*(ReferenceError|TypeError|is not defined|Cannot read)/)
            chatBackend.mockCalls = []
            input.text = "see you <soon> & bye"
            compose.focused = 0
            const p = popover()
            verify(p.hasText)
            p.openFor()
            verify(!p.empty)
            // Nothing was selected: Teams selects the draft.
            compare(input.selectedText, "see you <soon> & bye")
            // The whole draft goes as the box's HTML.
            p.ask("Rewrite", "default", "medium")
            let r = rewrites()
            compare(r.length, 1)
            verify(r[0][0].indexOf(p.tag) === 0)
            compare(r[0][1].user_text, "<p>see you <soon> & bye</p>")
            compare(r[0][1].thread_id, "19:abc@thread.v2")
            // Another popup's answer doesn't count; this one's does.
            chatBackend.composeCopilotUpdate("copilot-other:1", "<p>no</p>", "no", true, "")
            compare(p.shown.done, false)
            chatBackend.composeCopilotUpdate(r[0][0], "<GENERATED_MESSAGE><p>See you soon.</p>", "See you soon.", true, "")
            compare(p.shown.text, "See you soon.")
            p.replace()
            compare(replacedSpy.count, 1)
            compare(replacedSpy.signalArguments[0][0], "<p>See you soon.</p>")
            // Closing gives the box its keyboard back.
            tryVerify(() => compose.focused >= 1, 2000, "the box has the keyboard again")
        }

        function test_a_selection_rewrites_only_itself_escaped() {
            failOnWarning(/CopilotPopover\.qml.*(ReferenceError|TypeError|is not defined|Cannot read)/)
            chatBackend.mockCalls = []
            input.text = "one <two> three"
            input.select(4, 9)
            const p = popover()
            p.openFor()
            compare(input.selectedText, "<two>", "a selection stays")
            p.ask("Rewrite", "default", "medium")
            compare(rewrites()[0][1].user_text, "<p>&lt;two></p>")
            p.close()
        }

        function test_an_empty_box_asks_nothing() {
            failOnWarning(/CopilotPopover\.qml.*(ReferenceError|TypeError|is not defined|Cannot read)/)
            chatBackend.mockCalls = []
            input.text = "   "
            const p = popover()
            verify(!p.hasText)
            p.openFor()
            verify(p.empty)
            p.ask("Rewrite", "default", "medium")
            compare(rewrites().length, 0)
            p.close()
        }
    }
}
