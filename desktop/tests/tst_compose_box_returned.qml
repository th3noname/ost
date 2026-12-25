// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A message with files that couldn't go, back in its box (TASK-1014): the
// draft the backend hands back (files_back_draft's form) is read through
// RichText's importer, so a second Send sends the very message again, field
// by field: its HTML (code blocks, quotes and inline code are the
// importer's to rebuild; backend_chat_files_back_tests.rs and rich_text.rs
// check the real one), pictures, quote, a delivery option set back to
// normal, no schedule and no clip. What the box held since stays after it,
// through the importer too. The fake RichText (the mocks) remembers what it
// imported and exports it again; the fake backend records every call.
// Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 800; height: 600
    // The box reads its backends through the Backends registry (TASK-0846):
    // its members are these stand-ins.
    Component.onCompleted: { Backends.chat = chatBackend }

    Ost.Theme { id: theme }
    QtObject {
        id: chatBackend
        property var calls: []
        function rec(name, args) { calls = calls.concat([[name].concat(Array.from(args))]) }
        function sendRefusal() { return "" }
        function editorClose() {}
        function editorSetText() {}
        function setDraft() { rec("setDraft", arguments) }
        function setNextUrlPreview() { rec("setNextUrlPreview", arguments) }
        function setNextAppCard() { rec("setNextAppCard", arguments) }
        function setNextLoop() { rec("setNextLoop", arguments) }
        function setNextImportance() { rec("setNextImportance", arguments) }
        function setNextSchedule() { rec("setNextSchedule", arguments) }
        function sendThreadReply() { rec("sendThreadReply", arguments) }
        function sendThreadFilesHtml() { rec("sendThreadFilesHtml", arguments) }
        function sendThreadClip() { rec("sendThreadClip", arguments) }
    }
    Ost.ComposeBox {
        id: box
        width: 600
    }
    readonly property string channel: "19:0123456789abcdef0123456789abcdef@thread.tacv2"
    readonly property var picture: ({ src: "file:///tmp/ost-returned-p.png", kind: "pasted" })
    readonly property var quote: ({ message_id: "1797900000001", sender_mri: "8:orgid:a", sender_name: "Ay", preview: "quoted" })
    // RichText's export of the box at the first Send.
    readonly property string sent: "<p>run <code>ls -l</code> first</p><blockquote><p>the quoted words</p></blockquote>"
        + "<p itemtype=\"http://schema.skype.com/CodeBlockEditor\" id=\"codeBlockEditor-1\">&nbsp;</p>"
        + "<pre class=\"language-rust\" itemid=\"codeBlockEditor-1\"><code>let a = 1;</code></pre>"
        + "<p><img src=\"file:///tmp/ost-returned-p.png\"></p>"
    readonly property var files: ["/tmp/a.txt", "uploaded:{\"path\":\"/tmp/b.txt\",\"record\":{\"fileName\":\"b.txt\"},\"size\":5,\"mtime\":\"1797900000123456789\"}"]

    TestCase {
        name: "ComposeBoxReturned"
        when: windowShown
        // What the fake RichText holds (as its export).
        property string doc: ""
        function init() {
            chatBackend.calls = []
            const r = box.richForTest()
            r.mockCalls = []
            // (The importer rebuilds the document; here the box's text gets
            // the HTML so it isn't empty and its pictures are in use.)
            r.mockReturns = {
                importHtml: (h) => { doc = h; box.setHtml(h) },
                exportHtml: () => doc,
            }
            doc = ""
            box.clear(); box.videoClip = null; box.quote = null; box.importance = ""; box.scheduleAt = 0
            r.mockCalls = []
        }
        function imports() { return box.richForTest().mockCalls.filter(c => c[0] === "importHtml").map(c => c[1]) }
        function returned() {
            // files_back_draft's form: Important was set back to normal.
            return { text: "run ls -l first", html: root.sent, richExport: true, media: [root.picture], quote: root.quote, scheduleAt: 0, importance: "" }
        }

        function test_a_second_send_sends_the_same_field_by_field() {
            const d = returned()
            box.setDraftState(d)
            // (Conversation.restoreSendOptions: the quote; "" sets nothing.)
            box.quote = d.quote
            // Read by the importer, as it was exported.
            compare(imports(), [root.sent])
            compare(box.media, [root.picture])
            compare(box.videoClip, null)
            compare(box.importance, "")
            compare(box.sendAsReply(root.channel, "1797900000000", root.files, false), true)
            const s = chatBackend.calls.find(c => c[0] === "sendThreadFilesHtml")
            verify(!!s, JSON.stringify(chatBackend.calls))
            compare(s[1], root.channel)
            compare(s[2], "1797900000000")
            compare(s[3], root.files.join("\n"))
            compare(s[4], root.sent)
            compare(s[5], JSON.stringify([root.picture]))
            compare(s[6], JSON.stringify(root.quote))
            // Normal again, no schedule, no clip.
            compare(chatBackend.calls.find(c => c[0] === "setNextImportance"), ["setNextImportance", ""])
            compare(chatBackend.calls.find(c => c[0] === "setNextSchedule"), ["setNextSchedule", ""])
            verify(!chatBackend.calls.some(c => c[0] === "sendThreadClip"))
        }
        // Typed since: the message first, then what's there now, both
        // through the importer (Conversation.returnToBox).
        function test_what_was_typed_since_stays_after_it() {
            box.richForTest().mockReturns.importHtml("<p>typed <code>since</code></p>")
            box.richForTest().mockCalls = []
            box.prependHtml(root.sent, false)
            compare(imports(), [root.sent + "<p>typed <code>since</code></p>"])
        }
        // TASK-1020: a message with pictures (rich_back) or one that couldn't
        // be scheduled (back_draft) is RichText's export too, as it went:
        // back through the importer, so its code block, quote and inline
        // code are there again, and a second Send sends the same HTML.
        function test_a_message_with_a_picture_comes_back_through_the_importer() {
            const d = { text: "run ls -l first", html: root.sent, richExport: true, media: [root.picture], quote: null, scheduleAt: 0, importance: "" }
            box.setDraftState(d)
            compare(imports(), [root.sent])
            compare(box.formattedText(), root.sent)
            compare(box.media, [root.picture])
            compare(box.sendAsReply(root.channel, "1797900000000", [], false), true)
            const s = chatBackend.calls.find(c => c[0] === "sendThreadReply")
            verify(!!s, JSON.stringify(chatBackend.calls))
            compare(s[3], root.sent)
            compare(s[4], JSON.stringify([root.picture]))
        }
        // A message in Qt's own HTML (one with pictures or a clip kept from
        // before TASK-1020, sent as the box's editorHtml) goes in as it is,
        // ahead of what's there: the importer, which reads RichText's
        // export, never sees it.
        function test_qt_html_goes_in_as_it_is() {
            box.setHtml("<b>typed since</b>")
            const since = box.editorHtml()
            box.richForTest().mockCalls = []
            box.prependHtml("<b>back</b> ", true)
            compare(imports(), [])
            verify(box.editorHtml().indexOf("back") >= 0, box.editorHtml())
            verify(box.plainText().indexOf("back") === 0, box.plainText())
            verify(box.plainText().indexOf("typed since") > 0, box.plainText())
            verify(since !== box.editorHtml())
        }
        // TASK-1024: a channel post that came back (or was kept as a draft)
        // opens its composer again as it was: subject, an announcement's
        // headline, banner colour and picture, who can reply and the other
        // channels, so a second Post sends the same fields.
        function test_a_post_comes_back_with_its_composer_fields() {
            box.post = true
            const fields = { subject: "Quarterly plan", title: "All hands on Friday", theme: "3",
                image: "/tmp/ost-1024-banner.png", imageWidth: 1200, imageHeight: 300,
                replyPermission: "AuthorAndOwners", crossPost: ["19:other0123456789abcdef0123456789@thread.tacv2"] }
            box.restorePost(fields)
            compare(box.subject, "Quarterly plan")
            compare(box.headline, "All hands on Friday")
            verify(box.announcement)
            compare(box.bannerTheme, "3")
            compare(box.bannerImage, "file:///tmp/ost-1024-banner.png")
            compare([box.bannerImageW, box.bannerImageH], [1200, 300])
            compare(box.replyPermission, "AuthorAndOwners")
            verify(box.crossPost)
            compare(JSON.parse(box.postFields()), fields)
            // A plain post (no announcement, everyone replies, this channel
            // only) comes back plain, over whatever the composer held.
            const plain = { subject: "Just a subject", title: "", theme: "", image: "", imageWidth: 0, imageHeight: 0, replyPermission: "", crossPost: [] }
            box.restorePost(plain)
            verify(!box.announcement)
            compare(box.bannerImage, "")
            verify(!box.crossPost)
            compare(JSON.parse(box.postFields()), plain)
            box.resetPost(); box.post = false
        }
    }
}
