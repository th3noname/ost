// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// Share this file sends to one conversation, as Teams' share dialog does
// (chat-app's quick share submits one destination): a chat or channel is a
// pick of its own, offered only while nothing is picked, and once picked
// nothing more can be; people add up and go together. Before, a chat with
// more picks went only to the chat. Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 800
    height: 800

    Ost.Theme { id: theme }
    Backend { id: backend }
    FilesBackend { id: filesBackend }
    RichText { id: richText }
    Component.onCompleted: { Backends.core = backend; Backends.files = filesBackend }

    Ost.ShareFileDialog { id: dialog }

    readonly property var ann: ({ kind: "person", oid: "0e1a0000-0000-4000-8000-0000000e0a01", name: "Ann Lee", sub: "", upn: "" })
    readonly property var ben: ({ kind: "person", oid: "0e1a0000-0000-4000-8000-0000000e0b02", name: "Ben Ito", sub: "", upn: "" })
    readonly property var design: ({ kind: "chat", id: "19:design@thread.v2", name: "Design review", sub: "", thread_type: "chat" })
    readonly property var general: ({ kind: "chat", id: "19:general@thread.tacv2", name: "General", sub: "Contoso", thread_type: "channel", group: "g1" })

    TestCase {
        name: "ShareFileDialog"
        when: windowShown

        function init() {
            dialog.openFor({ site: "s", list: "l", item: "i" }, "Plan.docx", "docx", "https://contoso.sharepoint.com/Plan.docx")
            tryCompare(dialog, "opened", true)
        }
        function cleanup() { dialog.close(); tryCompare(dialog, "opened", false) }
        // Teams' picker answers `q` with `items`.
        function answer(q, items) {
            dialog.typeForTest(q)
            filesBackend.shareDone("sf:recipients", JSON.stringify({ query: q, items: items }), "")
        }
        function picked() { return dialog.stateForTest().picked }
        function offered() { return dialog.stateForTest().suggestions.map(s => s.split(" | ")[0]) }

        function test_a_chat_is_offered_only_while_nothing_is_picked() {
            answer("a", [root.ann, root.design, root.general])
            compare(offered(), ["Ann Lee", "Design review", "General"])
            verify(dialog.pickForTest("Ann Lee"))
            answer("e", [root.ben, root.design, root.general])
            compare(offered(), ["Ben Ito"], "only people once someone is picked")
            verify(!dialog.pickForTest("Design review"))
            verify(dialog.pickForTest("Ben Ito"))
            compare(picked(), ["Ann Lee", "Ben Ito"], "people add up")
        }

        function test_nothing_more_once_a_chat_is_picked() {
            answer("d", [root.design, root.ann])
            verify(dialog.pickForTest("Design review"))
            answer("a", [root.ann, root.general])
            compare(offered(), [])
            dialog.pick(root.ann)
            dialog.pick(root.general)
            compare(picked(), ["Design review"])
            // Taking the chat off opens the picker again.
            dialog.unpick(0)
            answer("g", [root.general, root.ann])
            compare(offered(), ["General", "Ann Lee"])
        }

        function test_share_posts_the_one_conversation() {
            answer("g", [root.general])
            verify(dialog.pickForTest("General"))
            filesBackend.mockCalls = []
            dialog.share()
            // Existing access (the dialog's start) posts at once.
            const calls = filesBackend.mockCalls.filter(c => c[0] === "shareAction")
            const post = calls.find(c => c[1] === "sf:post")
            verify(post, JSON.stringify(calls))
            compare(JSON.parse(post[3]).targets.map(t => t.id), ["19:general@thread.tacv2"])
        }

        // The one send failing: the dialog stays open and says so, and
        // nothing went, so Share again sends it once.
        function test_a_failed_share_stays_open_and_says_so() {
            answer("a", [root.ann])
            verify(dialog.pickForTest("Ann Lee"))
            dialog.share()
            filesBackend.shareDone("sf:post", "", "Couldn't reach the chat service")
            compare(dialog.opened, true)
            compare(dialog.stateForTest().error, "Couldn't reach the chat service")
            compare(dialog.stateForTest().sharing, false)
            compare(picked(), ["Ann Lee"])
            filesBackend.mockCalls = []
            dialog.share()
            compare(filesBackend.mockCalls.filter(c => c[0] === "shareAction" && c[1] === "sf:post").length, 1)
        }
    }
}
