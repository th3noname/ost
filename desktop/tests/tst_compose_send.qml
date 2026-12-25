// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// A chat's compose box at Send (ComposeSend.qml, 0.6.2): the backend's
// check (ChatBackend::send_refusal) is asked for the very message and path
// before anything goes, and a refusal sends and stages nothing, so the box
// keeps it all and its autosaved draft with it. One test per send path.
// The fake backend refuses what `refuse` names (by kind) with Teams' words
// and records every call. Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root

    QtObject {
        id: chats
        // kind -> reason; "*" refuses every kind.
        property var refuse: ({})
        // [name, args...] for every call but the check.
        property var calls: []
        // [kind, body, media, quote, schedule] for each check (and the
        // clip, when there is one).
        property var asked: []
        function rec(name, args) { calls = calls.concat([[name].concat(Array.from(args))]) }
        // (kind, body) -> reason or "": a refusal by what is asked.
        property var refuseIf: null
        function sendRefusal(kind, body, media, quote, schedule, clip) {
            asked = asked.concat([clip ? [kind, body, media, quote, schedule, clip] : [kind, body, media, quote, schedule]])
            return refuse["*"] || refuse[kind] || (refuseIf ? refuseIf(kind, body) : "")
        }
        function setNextUrlPreview() { rec("setNextUrlPreview", arguments) }
        function setNextAppCard() { rec("setNextAppCard", arguments) }
        function setNextLoop() { rec("setNextLoop", arguments) }
        function setReplyQuoteFromBox() { rec("setReplyQuoteFromBox", arguments) }
        function setNextImportance() { rec("setNextImportance", arguments) }
        function setNextSchedule() { rec("setNextSchedule", arguments) }
        function setNextPost() { rec("setNextPost", arguments) }
        // false: refused at the send itself (its time passed since the check).
        property bool clipGoes: true
        function sendWithClip() { rec("sendWithClip", arguments); return clipGoes }
        function sendFiles() { rec("sendFiles", arguments) }
        function sendFilesHtml() { rec("sendFilesHtml", arguments) }
        function sendRich() { rec("sendRich", arguments) }
        function sendRichMedia() { rec("sendRichMedia", arguments) }
        function sendChatWindowFiles() { rec("sendChatWindowFiles", arguments) }
        function sendChatWindowFilesHtml() { rec("sendChatWindowFilesHtml", arguments) }
        function sendChatWindowMessage() { rec("sendChatWindowMessage", arguments) }
        // keepDraftOptions: [chat, options] kept; false when the chat has
        // no draft (`hasDraft`).
        property bool hasDraft: true
        property var kept: []
        function keepDraftOptions(chat, json) { kept = kept.concat([[chat, JSON.parse(json)]]); return hasDraft }
    }
    Ost.ComposeSend {
        id: sender
        chats: chats
        property var texts: []
        onSendText: text => texts = texts.concat([text])
    }
    // A compose box as the autosave stores it (Conversation.saveDraft: the
    // text, HTML and pictures, and the quote, delivery option and schedule),
    // emptied only when told its message went.
    QtObject {
        id: box
        property var st: ({})
        property int emptied: 0
        // The path each send went by, as the box is told it.
        property var paths: []
        function current() { return st }
        function sent(path) { emptied += 1; paths = paths.concat([path]); st = ({ text: "" }) }
        function draft() { return JSON.stringify({ text: st.text, html: st.formatted, media: st.media, quote: st.quoting, importance: st.importance, scheduleAt: st.scheduleAt }) }
    }

    readonly property string tooLarge: "Message is too large to send."
    readonly property string past: "This message was scheduled for a time in the past."
    readonly property var quote: ({ message_id: "1797900000001", sender_mri: "8:orgid:a", sender_name: "Ay", preview: "quoted" })
    readonly property var picture: ({ kind: "pasted", src: "file:///tmp/p.png", path: "file:///tmp/p.png", title: "image" })
    function boxState(extra) {
        return Object.assign({ popout: false, chatId: "19:c@thread.v2", hasFiles: false, fileLines: "", text: "hello", formatted: "<p>hello</p>", editorHtml: "<html><body>hello</body></html>",
                               media: [], loop: false, loopJson: "", appCardFromApp: false, preview: "", appCard: "", clip: null, quoting: null, importance: "", scheduleAt: 0, post: "" }, extra || {})
    }
    function names() { return chats.calls.map(c => c[0]) }

    TestCase {
        name: "ComposeSend"
        function init() { chats.refuse = ({}); chats.refuseIf = null; chats.clipGoes = true; chats.calls = []; chats.asked = []; chats.kept = []; chats.hasDraft = true; sender.texts = []; box.emptied = 0; box.paths = [] }

        // Refused: nothing sent or staged, the reason given back.
        function refusedKeepsAll(st, kind, why) {
            chats.refuse = ({ [kind]: why })
            box.st = st
            compare(sender.sendFrom(box), why)
            compare(chats.calls, [])
            compare(sender.texts, [])
            compare(box.emptied, 0)
            compare(box.st, st)
        }

        // 0.6.4: files can't carry a new post's subject, headline, banner,
        // reply setting or other channels, nor a clip's message while files
        // are attached, so with any of them set Send says so and nothing
        // goes; the box keeps it all. An untouched post composer's files go
        // as before; a post's fields without files go with it.
        function test_files_dont_go_without_a_posts_fields_unannounced() {
            const post = { subject: "", title: "", theme: "", image: "", imageWidth: 0, imageHeight: 0, replyPermission: "", crossPost: [] }
            const withFiles = q => boxState({ chatId: "19:p@thread.tacv2", hasFiles: true, fileLines: "/tmp/a.txt", postKept: q })
            for (const [k, v] of [["subject", "Plans"], ["title", "Headline"], ["theme", "0"], ["image", "/tmp/banner.png"],
                                  ["replyPermission", "AuthorAndOwners"], ["crossPost", [{ id: "19:o@thread.tacv2" }]]]) {
                const q = Object.assign({}, post); q[k] = v
                const st = withFiles(q)
                box.st = st
                compare(sender.sendFrom(box), sender.filesWithPost, k)
                compare(chats.calls, [], k)
                compare(box.emptied, 0, k)
                compare(box.st, st, k)
                // With a clip too (with files attached the box gives it
                // no post fields).
                box.st = Object.assign({}, st, { clip: { id: "c1", url: "https://x/c1", duration: 3000, width: 640, height: 360 } })
                compare(sender.sendFrom(box), sender.filesWithPost, k + " clip")
                compare(chats.calls, [], k + " clip")
            }
            // An untouched post composer (a blank subject): the files go.
            box.st = withFiles(Object.assign({}, post, { subject: "  " }))
            compare(sender.sendFrom(box), "")
            verify(names().indexOf("sendFiles") >= 0, JSON.stringify(names()))
            compare(box.emptied, 1)
            // A post's fields without files go with it as before.
            chats.calls = []
            box.st = boxState({ chatId: "19:p@thread.tacv2", postKept: Object.assign({}, post, { subject: "Plans" }), post: JSON.stringify(Object.assign({}, post, { subject: "Plans" })) })
            compare(sender.sendFrom(box), "")
            verify(chats.calls.some(c => c[0] === "setNextPost" && c[1].indexOf("Plans") >= 0), JSON.stringify(chats.calls))
        }
        // TASK-1079 (F7): a Threads channel's new message with a subject
        // and files. The files message can't carry the subject (it takes
        // no post fields), so it went without it, unannounced: Send says
        // so before anything goes and the box keeps it all. A clip's
        // message carries the subject; a blank subject, or no files, goes.
        function test_files_with_a_threads_subject_are_refused_and_kept() {
            const threads = subj => JSON.stringify({ threads: true, subject: subj })
            const st = boxState({ chatId: "19:t@thread.tacv2", hasFiles: true, fileLines: "/tmp/a.txt", post: threads("Plans") })
            box.st = st
            compare(sender.sendFrom(box), sender.filesWithSubject)
            compare(chats.calls, [])
            compare(box.emptied, 0)
            compare(box.st, st)
            // A blank subject: the files go.
            box.st = boxState({ chatId: "19:t@thread.tacv2", hasFiles: true, fileLines: "/tmp/a.txt", post: threads("  ") })
            compare(sender.sendFrom(box), "")
            verify(names().indexOf("sendFiles") >= 0, JSON.stringify(names()))
            // A clip with files: its message takes the subject.
            init()
            box.st = Object.assign({}, st, { clip: { id: "c1", url: "https://x/c1", duration: 3000, width: 640, height: 360 } })
            compare(sender.sendFrom(box), "")
            verify(chats.calls.some(c => c[0] === "setNextPost" && c[1].indexOf("Plans") >= 0), JSON.stringify(chats.calls))
            verify(names().indexOf("sendWithClip") >= 0, JSON.stringify(names()))
            // No files: the subject goes with the message.
            init()
            box.st = boxState({ chatId: "19:t@thread.tacv2", post: threads("Plans") })
            compare(sender.sendFrom(box), "")
            verify(chats.calls.some(c => c[0] === "setNextPost" && c[1].indexOf("Plans") >= 0), JSON.stringify(chats.calls))
        }
        function test_plain_text_is_checked_as_a_message_and_kept_when_refused() {
            refusedKeepsAll(boxState({ text: "too much", formatted: "<p>too much</p>", quoting: root.quote }), "message", root.tooLarge)
            // (The message path measures the text, not its quote.)
            compare(chats.asked, [["message", "too much", "[]", JSON.stringify(root.quote), ""]])
            chats.refuse = ({})
            compare(sender.sendFrom(box), "")
            compare(sender.texts, ["too much"])
            compare(box.emptied, 1)
        }
        function test_formatted_text_is_checked_as_rich_and_kept_when_refused() {
            const st = boxState({ formatted: "<p><b>bold</b></p>", quoting: root.quote })
            refusedKeepsAll(st, "rich", root.tooLarge)
            compare(chats.asked, [["rich", "<p><b>bold</b></p>", "[]", JSON.stringify(root.quote), ""]])
            chats.refuse = ({})
            compare(sender.sendFrom(box), "")
            verify(names().indexOf("sendRich") >= 0)
            compare(chats.calls.find(c => c[0] === "sendRich"), ["sendRich", "<p><b>bold</b></p>"])
        }
        // (RichText's export, as without pictures: TASK-1020.)
        function test_pictures_are_checked_with_the_formatted_html_and_kept_when_refused() {
            const st = boxState({ media: [root.picture] })
            refusedKeepsAll(st, "rich", root.tooLarge)
            compare(chats.asked, [["rich", st.formatted, JSON.stringify([root.picture]), "", ""]])
            chats.refuse = ({})
            compare(sender.sendFrom(box), "")
            compare(chats.calls.find(c => c[0] === "sendRichMedia"), ["sendRichMedia", st.formatted, JSON.stringify([root.picture])])
        }
        // TASK-1020: inline code, a quote and a code block go in RichText's
        // export with a picture, with a clip and with neither (Qt's own HTML,
        // which the picture and clip paths sent, has none of them).
        function test_each_format_goes_formatted_with_a_picture_a_clip_or_neither() {
            const formats = {
                code: "<p>run <code>cargo test</code></p>",
                quote: "<blockquote><p>quoted line</p></blockquote>",
                codeblock: "<p itemtype=\"http://schema.skype.com/CodeBlockEditor\" id=\"codeBlockEditor-1\">&nbsp;</p><pre class=\"language-rust\" itemid=\"codeBlockEditor-1\"><code>fn main() {}</code></pre>"
            }
            const clip = { id: "c1", url: "u", duration: 3, width: 1, height: 1 }
            for (const f in formats) {
                const html = formats[f] + "<p><img src=\"file:///tmp/p.png\" width=\"64\" height=\"48\"></p>"
                const plain = "<html><body><p>" + f + " as plain lines</p></body></html>"
                init()
                box.st = boxState({ text: f, formatted: formats[f], editorHtml: plain })
                compare(sender.sendFrom(box), "", f)
                compare(chats.calls.find(c => c[0] === "sendRich"), ["sendRich", formats[f]], f)
                init()
                box.st = boxState({ text: f, formatted: html, editorHtml: plain, media: [root.picture] })
                compare(sender.sendFrom(box), "", f)
                compare(chats.calls.find(c => c[0] === "sendRichMedia"), ["sendRichMedia", html, JSON.stringify([root.picture])], f)
                init()
                box.st = boxState({ text: f, formatted: formats[f], editorHtml: plain, clip: clip })
                compare(sender.sendFrom(box), "", f)
                compare(chats.asked, [["html", formats[f], "[]", "", "", JSON.stringify(clip)]], f)
                compare(chats.calls.find(c => c[0] === "sendWithClip"), ["sendWithClip", JSON.stringify(clip), formats[f], "[]"], f)
                verify(!chats.calls.some(c => c.indexOf(plain) >= 0), f)
            }
        }
        function test_a_loop_component_is_checked_as_rich_and_kept_when_refused() {
            const st = boxState({ text: "", formatted: "", loop: true, loopJson: "{\"itemId\":\"x\"}", scheduleAt: 1 })
            refusedKeepsAll(st, "rich", root.past)
            compare(chats.asked, [["rich", "", "[]", "", "1"]])
            chats.refuse = ({})
            compare(sender.sendFrom(box), "")
            compare(chats.calls.find(c => c[0] === "setNextLoop"), ["setNextLoop", "{\"itemId\":\"x\"}"])
            compare(chats.calls.find(c => c[0] === "sendRich"), ["sendRich", ""])
        }
        function test_a_scheduled_message_is_checked_with_its_time_and_kept_when_refused() {
            const at = Date.now() - 60000
            const st = boxState({ scheduleAt: at, importance: "high", quoting: root.quote })
            refusedKeepsAll(st, "message", root.past)
            compare(chats.asked[0][4], String(Math.round(at)))
            chats.refuse = ({})
            compare(sender.sendFrom(box), "")
            compare(chats.calls.find(c => c[0] === "setNextSchedule"), ["setNextSchedule", String(Math.round(at))])
            // The quote goes as the box holds it, for the backend to rebuild
            // from the stored message (quote_from_view, TASK-0642): a quote
            // back from the chat's draft may be of a message no longer
            // loaded, which an id alone would lose (TASK-0978).
            compare(chats.calls.find(c => c[0] === "setReplyQuoteFromBox"), ["setReplyQuoteFromBox", JSON.stringify(root.quote)])
        }
        // A reply's box is ComposeBox.sendAsReply's; its check's kind and
        // measure are ChatBackend's (backend_chat_refusal_tests.rs). A chat
        // window's message:
        function test_a_chat_window_message_is_checked_and_kept_when_refused() {
            const st = boxState({ popout: true, quoting: root.quote, importance: "urgent" })
            refusedKeepsAll(st, "window", root.tooLarge)
            // (Its quote is measured and checked, as it goes with it.)
            compare(chats.asked, [["window", "<p>hello</p>", "[]", JSON.stringify(root.quote), ""]])
            chats.refuse = ({})
            compare(sender.sendFrom(box), "")
            compare(chats.calls.find(c => c[0] === "sendChatWindowMessage"), ["sendChatWindowMessage", "19:c@thread.v2", "<p>hello</p>", "[]", JSON.stringify(root.quote)])
            // Its delivery option goes with it, set just before its send.
            compare(chats.calls.find(c => c[0] === "setNextImportance"), ["setNextImportance", "urgent"])
            verify(names().indexOf("setNextImportance") < names().indexOf("sendChatWindowMessage"), JSON.stringify(names()))
            // The window's files too.
            chats.calls = []
            box.st = boxState({ popout: true, hasFiles: true, fileLines: "/tmp/a.txt", importance: "high" })
            compare(sender.sendFrom(box), "")
            compare(chats.calls.find(c => c[0] === "setNextImportance"), ["setNextImportance", "high"])
            verify(names().indexOf("setNextImportance") < names().indexOf("sendChatWindowFiles"), JSON.stringify(names()))
        }
        // After an Urgent message from a chat's own window its box is back
        // to normal (Conversation.composeWent clears it, the pop-out's too:
        // compose_went.test.mjs), so the next message goes with no delivery
        // option; a send Send refuses keeps Urgent in the box, files and all.
        function test_a_chat_windows_next_message_goes_without_the_last_ones_option() {
            for (const files of [false, true]) {
                chats.calls = []; box.emptied = 0
                const extra = files ? { hasFiles: true, fileLines: "/tmp/a.txt" } : {}
                box.st = boxState(Object.assign({ popout: true, importance: "urgent" }, extra))
                compare(sender.sendFrom(box), "")
                // (Set for this send; cleared after it.)
                compare(chats.calls.filter(c => c[0] === "setNextImportance")[0], ["setNextImportance", "urgent"])
                compare(box.emptied, 1)
                // The next, from the box as composeWent leaves it.
                chats.calls = []
                box.st = boxState(Object.assign({ popout: true, importance: "" }, extra))
                compare(sender.sendFrom(box), "")
                verify(chats.calls.filter(c => c[0] === "setNextImportance").every(c => c[1] === ""), JSON.stringify(chats.calls))
                // Refused (a schedule a chat's window can't send): nothing
                // goes, the box isn't emptied and keeps Urgent.
                chats.calls = []; box.emptied = 0
                const refused = boxState(Object.assign({ popout: true, importance: "urgent", scheduleAt: 1900000000000 }, extra))
                box.st = refused
                compare(sender.sendFrom(box), sender.windowSchedule)
                compare(chats.calls, [])
                compare(box.emptied, 0)
                compare(box.st.importance, "urgent")
            }
        }
        function test_files_are_checked_and_kept_when_refused() {
            const st = boxState({ hasFiles: true, fileLines: "/tmp/a.txt" })
            refusedKeepsAll(st, "html", root.tooLarge)
            compare(chats.asked, [["html", "<p>hello</p>", "[]", "", ""]])
            chats.refuse = ({})
            compare(sender.sendFrom(box), "")
            compare(chats.calls.find(c => c[0] === "sendFiles"), ["sendFiles", "/tmp/a.txt", "hello"])
            compare(chats.calls.find(c => c[0] === "setNextSchedule"), ["setNextSchedule", ""])
        }
        // 0.6.4: a schedule a send can't take (files without a clip, a
        // chat's own window, one from the chat's draft there too) went at
        // once, without a word. Now Send says so, nothing goes or is staged,
        // and the box keeps it all.
        function test_a_schedule_files_or_a_window_cant_take_is_refused_and_kept() {
            const at = Date.now() + 3600000
            const clip = { id: "c1", url: "u", duration: 3, width: 1, height: 1 }
            const cases = [[boxState({ hasFiles: true, fileLines: "/tmp/a.txt", scheduleAt: at }), sender.filesWithSchedule],
                           [boxState({ hasFiles: true, fileLines: "/tmp/a.txt", formatted: "<p><b>hello</b></p>", scheduleAt: at }), sender.filesWithSchedule],
                           [boxState({ popout: true, scheduleAt: at }), sender.windowSchedule],
                           [boxState({ popout: true, hasFiles: true, fileLines: "/tmp/a.txt", scheduleAt: at }), sender.windowSchedule],
                           [boxState({ popout: true, clip: clip, scheduleAt: at }), sender.windowSchedule]]
            verify(sender.filesWithSchedule.length > 0 && sender.windowSchedule.length > 0)
            for (const [st, why] of cases) {
                init()
                box.st = st
                compare(sender.sendFrom(box), why, JSON.stringify(st))
                compare(chats.calls, [], JSON.stringify(st))
                compare(chats.asked, [], JSON.stringify(st))
                compare(box.emptied, 0)
                compare(box.st, st)
            }
            // Without the schedule, the same boxes go.
            init()
            box.st = boxState({ hasFiles: true, fileLines: "/tmp/a.txt" })
            compare(sender.sendFrom(box), "")
            compare(chats.calls.find(c => c[0] === "sendFiles"), ["sendFiles", "/tmp/a.txt", "hello"])
            box.st = boxState({ popout: true })
            compare(sender.sendFrom(box), "")
            verify(names().indexOf("sendChatWindowMessage") >= 0)
        }
        // TASK-1079: a post for other channels too can't be scheduled (a
        // scheduled post would reach this channel alone, and Teams 26334
        // offers no schedule then): Send says so, nothing goes, the box keeps
        // it all; a kept draft from 0.6.4 holding both is caught the same way.
        // Without the time, or without other channels, it goes.
        function test_a_scheduled_post_for_other_channels_is_refused_and_kept() {
            const at = Date.now() + 3600000
            const post = { subject: "Plans", title: "", theme: "", image: "", imageWidth: 0, imageHeight: 0, replyPermission: "", crossPost: ["19:other0123456789abcdef0123456789@thread.tacv2"] }
            const st = boxState({ chatId: "19:p@thread.tacv2", postKept: post, post: JSON.stringify(post), scheduleAt: at })
            verify(sender.channelsSchedule.length > 0)
            box.st = st
            compare(sender.sendFrom(box), sender.channelsSchedule)
            compare(chats.calls, [])
            compare(chats.asked, [])
            compare(box.emptied, 0)
            compare(box.st, st)
            // Now, not scheduled: it goes with its channels.
            init()
            box.st = Object.assign({}, st, { scheduleAt: 0 })
            compare(sender.sendFrom(box), "")
            verify(chats.calls.some(c => c[0] === "setNextPost" && c[1].indexOf("19:other") >= 0), JSON.stringify(chats.calls))
            compare(box.emptied, 1)
            // Scheduled for this channel alone: it goes with its time.
            init()
            const one = Object.assign({}, post, { crossPost: [] })
            box.st = boxState({ chatId: "19:p@thread.tacv2", postKept: one, post: JSON.stringify(one), scheduleAt: at })
            compare(sender.sendFrom(box), "")
            verify(chats.calls.some(c => c[0] === "setNextSchedule" && c[1] === String(Math.round(at))), JSON.stringify(chats.calls))
        }
        // plan() never turns a set schedule into "now": on every path it is
        // carried to the check and the send, or Send refuses it.
        function test_every_path_carries_a_set_schedule_or_refuses_it() {
            const at = Date.now() + 3600000
            const clip = { id: "c1", url: "u", duration: 3, width: 1, height: 1 }
            const boxes = {
                window: boxState({ popout: true }),
                files: boxState({ hasFiles: true, fileLines: "/tmp/a.txt" }),
                filesHtml: boxState({ hasFiles: true, fileLines: "/tmp/a.txt", formatted: "<p><b>hello</b></p>" }),
                clip: boxState({ clip: clip }),
                clipFiles: boxState({ clip: clip, hasFiles: true, fileLines: "/tmp/a.txt" }),
                rich: boxState({ formatted: "<p><b>hello</b></p>" }),
                richMedia: boxState({ media: [root.picture] }),
                loop: boxState({ text: "", formatted: "", loop: true, loopJson: "{}" }),
                message: boxState({})
            }
            const go = ["clip", "clipFiles", "rich", "richMedia", "loop", "message"]
            for (const k in boxes) {
                const st = Object.assign({}, boxes[k], { scheduleAt: at })
                compare(sender.plan(st).scheduleAt, at, k + " plan")
                init()
                box.st = st
                const why = sender.sendFrom(box)
                compare(!why, go.indexOf(k) >= 0, k + ": " + why)
                if (why) {
                    compare(chats.calls, [], k)
                    compare(box.emptied, 0, k)
                } else {
                    compare(chats.asked.length, 1, k)
                    compare(chats.asked[0][4], String(Math.round(at)), k + " check")
                    compare(chats.calls.find(c => c[0] === "setNextSchedule"), ["setNextSchedule", String(Math.round(at))], k + " send")
                }
            }
        }
        // Its schedule passed between the check and the send: the send
        // refuses it, and the box keeps it all with the reason.
        function test_a_clip_message_refused_at_its_send_is_kept() {
            const st = boxState({ clip: { id: "c1", url: "u", duration: 3, width: 1, height: 1 }, scheduleAt: Date.now() + 1000 })
            box.st = st
            chats.clipGoes = false
            compare(sender.sendFrom(box), root.past)
            verify(names().indexOf("sendWithClip") >= 0)
            compare(box.emptied, 0)
            compare(box.st, st)
        }
        function test_a_clip_message_is_checked_and_kept_when_refused() {
            const st = boxState({ clip: { id: "c1", url: "u", duration: 3, width: 1, height: 1 } })
            refusedKeepsAll(st, "html", root.tooLarge)
            // (Its card counts: the clip goes to the check.)
            compare(chats.asked, [["html", st.formatted, "[]", "", "", JSON.stringify(st.clip)]])
            chats.refuse = ({})
            compare(sender.sendFrom(box), "")
            compare(names().filter(n => n.startsWith("send")), ["sendWithClip"])
            compare(box.paths, ["clip"])
        }
        // A clip's message carries no files: the box is told the clip went,
        // so it keeps its attached files (Conversation.composeWent).
        function test_a_clip_with_files_sends_only_the_clip_and_says_so() {
            box.st = boxState({ clip: { id: "c1", url: "u", duration: 3, width: 1, height: 1 }, hasFiles: true, fileLines: "/tmp/a.pdf" })
            compare(sender.sendFrom(box), "")
            compare(names().filter(n => n.startsWith("send")), ["sendWithClip"])
            compare(box.paths, ["clip"])
            box.st = boxState({ hasFiles: true, fileLines: "/tmp/a.pdf" })
            compare(sender.sendFrom(box), "")
            compare(box.paths, ["clip", "files"])
        }
        // A scheduled clip with files in the box: the clip goes at its time
        // (the files, not sent with it, don't take its schedule away).
        function test_a_scheduled_clip_with_files_keeps_its_time() {
            const at = Date.now() + 3600000
            const st = boxState({ clip: { id: "c1", url: "u", duration: 3, width: 1, height: 1 }, hasFiles: true, fileLines: "/tmp/a.pdf", scheduleAt: at })
            box.st = st
            compare(sender.sendFrom(box), "")
            compare(chats.asked, [["html", st.formatted, "[]", "", String(Math.round(at)), JSON.stringify(st.clip)]])
            verify(chats.calls.some(c => c[0] === "setNextSchedule" && c[1] === String(Math.round(at))))
            compare(box.paths, ["clip"])
        }
        // F2: a box with files sends its pictures (emoticons, GIFs,
        // stickers, pasted pictures: the backend uploads those first) and
        // its quote with them, as HTML; plain text alone as before.
        function test_files_go_with_the_boxs_pictures_and_quote() {
            const pic = { kind: "pasted", src: "file:///tmp/p.png", path: "file:///tmp/p.png", title: "image" }
            const withPic = "<p>hello <img src=\"file:///tmp/p.png\"></p>"
            for (const [extra, body] of [[{ media: [pic], formatted: withPic }, withPic],
                                         [{ media: [pic], text: "", formatted: "<p><img src=\"file:///tmp/p.png\"></p>" }, "<p><img src=\"file:///tmp/p.png\"></p>"],
                                         [{ quoting: root.quote }, "<p>hello</p>"],
                                         [{ quoting: root.quote, text: "", formatted: "" }, ""]]) {
                init()
                const st = boxState(Object.assign({ hasFiles: true, fileLines: "/tmp/a.txt" }, extra))
                box.st = st
                compare(sender.plan(st).path, "filesHtml", JSON.stringify(extra))
                compare(sender.sendFrom(box), "")
                compare(chats.calls.find(c => c[0] === "sendFilesHtml"), ["sendFilesHtml", "/tmp/a.txt", body, JSON.stringify(st.media)], JSON.stringify(extra))
                compare(chats.calls.find(c => c[0] === "setReplyQuoteFromBox"), ["setReplyQuoteFromBox", st.quoting ? JSON.stringify(st.quoting) : ""])
                verify(names().indexOf("setReplyQuoteFromBox") < names().indexOf("sendFilesHtml"))
                compare(names().indexOf("sendFiles"), -1)
            }
            // Plain text alone: the plain-text files send, as before.
            init()
            box.st = boxState({ hasFiles: true, fileLines: "/tmp/a.txt" })
            compare(sender.sendFrom(box), "")
            compare(chats.calls.find(c => c[0] === "sendFiles"), ["sendFiles", "/tmp/a.txt", "hello"])
        }
        // F3: a chat window's files go with its formatting, mentions,
        // pictures and quote (0.6.4: plain text only).
        function test_a_chat_windows_files_go_with_all_its_box_shows() {
            const pic = { kind: "pasted", src: "file:///tmp/p.png", path: "file:///tmp/p.png", title: "image" }
            for (const extra of [{ formatted: "<p><b>hello</b></p>" },
                                 { formatted: "<p>hi <a href=\"mention:8:orgid:a#p1\">Ay</a></p>" },
                                 { media: [pic], formatted: "<p>hello <img src=\"file:///tmp/p.png\"></p>" },
                                 { quoting: root.quote }]) {
                init()
                const st = boxState(Object.assign({ popout: true, hasFiles: true, fileLines: "/tmp/a.txt", importance: "high" }, extra))
                box.st = st
                compare(sender.sendFrom(box), "")
                compare(chats.calls.find(c => c[0] === "sendChatWindowFilesHtml"),
                        ["sendChatWindowFilesHtml", "19:c@thread.v2", "/tmp/a.txt", st.formatted, JSON.stringify(st.media), st.quoting ? JSON.stringify(st.quoting) : ""], JSON.stringify(extra))
                compare(names().indexOf("sendChatWindowFiles"), -1)
                verify(names().indexOf("setNextImportance") < names().indexOf("sendChatWindowFilesHtml"))
            }
            init()
            box.st = boxState({ popout: true, hasFiles: true, fileLines: "/tmp/a.txt" })
            compare(sender.sendFrom(box), "")
            compare(chats.calls.find(c => c[0] === "sendChatWindowFiles"), ["sendChatWindowFiles", "19:c@thread.v2", "/tmp/a.txt", "hello"])
        }
        // Every thing the box shows (a quote, Important, a picture,
        // formatting), on every path (main box and chat window, with and
        // without files, with a clip): it goes with the send that Send
        // makes, or Send says why not and nothing goes.
        function test_every_thing_the_box_shows_goes_or_is_refused() {
            const pic = { kind: "pasted", src: "file:///tmp/p.png", path: "file:///tmp/p.png", title: "image" }
            const clip = { id: "c1", url: "u", duration: 3, width: 1, height: 1 }
            const paths = {
                message: {}, files: { hasFiles: true, fileLines: "/tmp/a.txt" }, clip: { clip: clip },
                window: { popout: true }, windowFiles: { popout: true, hasFiles: true, fileLines: "/tmp/a.txt" }
            }
            const things = {
                quote: { quoting: root.quote },
                importance: { importance: "urgent" },
                picture: { media: [pic], formatted: "<p>hello <img src=\"file:///tmp/p.png\"></p>" },
                formatting: { formatted: "<p><b>hello</b></p>" }
            }
            const sends = ["sendWithClip", "sendFiles", "sendFilesHtml", "sendRich", "sendRichMedia", "sendChatWindowFiles", "sendChatWindowFilesHtml", "sendChatWindowMessage"]
            for (const pk in paths) for (const tk in things) {
                init()
                const st = boxState(Object.assign({}, paths[pk], things[tk]))
                box.st = st
                const why = sender.sendFrom(box)
                const where = pk + "/" + tk
                if (why) { compare(chats.calls, [], where); compare(box.emptied, 0, where); continue }
                const n = names()
                const at = n.findIndex(x => sends.indexOf(x) >= 0)
                verify(at >= 0 || sender.texts.length > 0, where + " " + JSON.stringify(n))
                const send = at >= 0 ? chats.calls[at] : ["sendText"].concat(sender.texts)
                // (A plain message goes last, through sendText.)
                const before = at >= 0 ? chats.calls.slice(0, at) : chats.calls
                const set = (name, v) => before.some(c => c[0] === name && c[1] === v)
                const has = v => JSON.stringify(send).indexOf(JSON.stringify(v).slice(1, -1)) >= 0
                if (tk === "quote") verify(set("setReplyQuoteFromBox", JSON.stringify(root.quote)) || has(JSON.stringify(root.quote)), where + " " + JSON.stringify(chats.calls))
                if (tk === "importance") verify(set("setNextImportance", "urgent"), where + " " + JSON.stringify(chats.calls))
                if (tk === "picture") verify(has(JSON.stringify(st.media)) && has(st.formatted), where + " " + JSON.stringify(send))
                if (tk === "formatting") verify(has(st.formatted), where + " " + JSON.stringify(send))
            }
        }
        // A picture the box shows that lost its picture (Conversation's
        // composeState.picturesLost, ComposeBox.picturesLost: 0.6.5's live
        // check, where such a message went without it, unsaid) is refused
        // on every path before anything is asked or sent; the box keeps it.
        function test_a_lost_picture_is_refused_on_every_path() {
            const clip = { id: "c1", url: "u", duration: 3, width: 1, height: 1 }
            const paths = {
                message: {}, rich: { formatted: "<p><b>hello</b> \ufffc</p>" },
                files: { hasFiles: true, fileLines: "/tmp/a.txt" }, clip: { clip: clip },
                window: { popout: true }, windowFiles: { popout: true, hasFiles: true, fileLines: "/tmp/a.txt" }
            }
            for (const pk in paths) {
                init()
                const st = boxState(Object.assign({ text: "hello \ufffc", formatted: "<p>hello \ufffc</p>", media: [], picturesLost: true }, paths[pk]))
                box.st = st
                compare(sender.sendFrom(box), sender.pictureLost, pk)
                compare(chats.asked, [], pk)
                compare(chats.calls, [], pk)
                compare(sender.texts, [], pk)
                compare(box.emptied, 0, pk)
                // (The same text with no picture lost goes.)
                init()
                box.st = boxState(Object.assign({ text: "hello \ufffc", formatted: "<p>hello \ufffc</p>", media: [], picturesLost: false }, paths[pk]))
                compare(sender.sendFrom(box), "", pk)
            }
        }
        // The document still shows a picture while the box's list of them
        // is empty (0.6.5's live check: a message went with U+FFFC in its
        // text and no picture): its HTML goes to the check on every path,
        // never the plain text, and the check's refusal keeps it all.
        function test_a_picture_with_no_item_goes_to_the_check_as_html() {
            const clip = { id: "c1", url: "u", duration: 3, width: 1, height: 1 }
            const html = '<p>hello <img src="file:///p.png" width="64" height="48"></p>'
            const paths = {
                message: {}, files: { hasFiles: true, fileLines: "/tmp/a.txt" }, clip: { clip: clip },
                window: { popout: true }, windowFiles: { popout: true, hasFiles: true, fileLines: "/tmp/a.txt" }
            }
            for (const pk in paths) {
                init()
                // (What the backend's lost_pictures says of an <img> no item names.)
                chats.refuseIf = (kind, body) => /<img\b/.test(body) ? "lost" : ""
                box.st = boxState(Object.assign({ text: "hello \ufffc", formatted: html, media: [], picturesLost: false }, paths[pk]))
                compare(sender.plan(box.st).body, html, pk)
                compare(sender.sendFrom(box), "lost", pk)
                verify(chats.asked.length > 0, pk)
                compare(chats.calls.filter(c => c[0] !== "setReplyQuoteFromBox"), [], pk)
                compare(sender.texts, [], pk)
                compare(box.emptied, 0, pk)
            }
        }
        // F1: an app's card alone (a poll, no text) goes, from the main
        // box (rich, its card set first) and from a chat window.
        function test_an_apps_card_alone_goes() {
            for (const popout of [false, true]) {
                init()
                box.st = boxState({ popout: popout, text: "", formatted: "", appCardFromApp: true, appCard: "{\"appId\":\"polls\"}" })
                compare(sender.sendFrom(box), "")
                const n = names()
                const send = popout ? "sendChatWindowMessage" : "sendRich"
                verify(n.indexOf(send) >= 0, JSON.stringify(n))
                compare(chats.calls.find(c => c[0] === "setNextAppCard"), ["setNextAppCard", "{\"appId\":\"polls\"}"])
                verify(n.indexOf("setNextAppCard") < n.indexOf(send))
            }
        }
        // F4: an app's own card beside files can't go (the files message
        // can't carry it): Send says so and nothing goes; with a clip it
        // goes with the clip's message (the box keeps the files).
        function test_an_apps_card_beside_files_is_refused_and_kept() {
            const card = "{\"appId\":\"polls\"}"
            for (const popout of [false, true]) {
                init()
                const st = boxState({ popout: popout, hasFiles: true, fileLines: "/tmp/a.txt", appCardFromApp: true, appCard: card })
                box.st = st
                compare(sender.sendFrom(box), sender.filesWithAppCard)
                compare(chats.calls, [])
                compare(box.emptied, 0)
                compare(box.st, st)
            }
            verify(sender.filesWithAppCard.length > 0)
            init()
            box.st = boxState({ hasFiles: true, fileLines: "/tmp/a.txt", appCardFromApp: true, appCard: card, clip: { id: "c1", url: "u", duration: 3, width: 1, height: 1 } })
            compare(sender.sendFrom(box), "")
            const n = names()
            verify(n.indexOf("setNextAppCard") < n.indexOf("sendWithClip"))
            compare(chats.calls.find(c => c[0] === "setNextAppCard"), ["setNextAppCard", card])
        }
        // F10: whatever go() set for its message and the send didn't take
        // (a link preview, an app's card, a Loop component) is cleared
        // after it on every path, so no later send (a smart reply, in this
        // chat or another) takes it.
        function test_what_a_send_didnt_take_is_cleared_after_it() {
            const clip = { id: "c1", url: "u", duration: 3, width: 1, height: 1 }
            const pic = { kind: "pasted", src: "file:///tmp/p.png", path: "file:///tmp/p.png", title: "image" }
            const paths = {
                message: {}, rich: { formatted: "<p><b>hello</b></p>" }, richMedia: { media: [pic] },
                files: { hasFiles: true, fileLines: "/tmp/a.txt" }, filesHtml: { hasFiles: true, fileLines: "/tmp/a.txt", formatted: "<p><b>hello</b></p>" },
                clip: { clip: clip }, window: { popout: true }, windowFiles: { popout: true, hasFiles: true, fileLines: "/tmp/a.txt" },
                loopAfterFiles: { hasFiles: true, fileLines: "/tmp/a.txt", loop: true, loopJson: "{}" }
            }
            for (const k in paths) {
                init()
                // (With files a Threads subject is refused at Send, TASK-1079:
                // those paths take a blank one.)
                const post = paths[k].hasFiles ? "{\"threads\":true,\"subject\":\"\"}" : "{\"threads\":true,\"subject\":\"S\"}"
                box.st = boxState(Object.assign({ preview: "fetch", appCard: "{\"url\":\"https://x\"}", quoting: root.quote, importance: "high", post: post }, paths[k]))
                compare(sender.sendFrom(box), "", k)
                for (const set of ["setNextUrlPreview", "setNextAppCard", "setNextLoop", "setReplyQuoteFromBox", "setNextImportance", "setNextSchedule", "setNextPost"]) {
                    const last = chats.calls.filter(c => c[0] === set).pop()
                    compare(last, [set, ""], k + " " + set)
                    const n = names()
                    verify(n.lastIndexOf(set) > Math.max(...["sendWithClip", "sendFiles", "sendFilesHtml", "sendRich", "sendRichMedia", "sendChatWindowFiles", "sendChatWindowFilesHtml", "sendChatWindowMessage"].map(x => n.lastIndexOf(x))), k + " " + set + " " + JSON.stringify(n))
                }
            }
        }
        // A clip message refused at its send: what go() set for it is
        // cleared too (F7's subject among it), and the box keeps it all.
        function test_a_clip_refused_at_its_send_leaves_nothing_set() {
            chats.clipGoes = false
            box.st = boxState({ clip: { id: "c1", url: "u", duration: 3, width: 1, height: 1 }, quoting: root.quote, importance: "high", post: "{\"threads\":true}", preview: "fetch" })
            compare(sender.sendFrom(box), root.past)
            for (const set of ["setNextUrlPreview", "setNextAppCard", "setNextLoop", "setReplyQuoteFromBox", "setNextImportance", "setNextSchedule", "setNextPost"])
                compare(chats.calls.filter(c => c[0] === set).pop(), [set, ""], set)
            compare(box.emptied, 0)
        }
        // What the autosave stores (Conversation.saveDraft) is all still
        // there after a refusal: text, HTML, pictures, quote, delivery
        // option and schedule; and no send went (a send clears the chat's
        // draft in the backend).
        function test_the_autosaved_draft_is_complete_after_a_refusal() {
            const at = Date.now() + 3600000
            box.st = boxState({ text: "all of it", formatted: "<p><b>all</b> of it</p>", media: [root.picture], quoting: root.quote, importance: "urgent", scheduleAt: at })
            const before = box.draft()
            chats.refuse = ({ "*": root.tooLarge })
            compare(sender.sendFrom(box), root.tooLarge)
            compare(box.draft(), before)
            const d = JSON.parse(box.draft())
            compare(d.text, "all of it"); compare(d.media.length, 1); compare(d.quote.message_id, root.quote.message_id)
            compare(d.importance, "urgent"); compare(d.scheduleAt, at)
            compare(chats.calls, [])
        }

        // TASK-0978: a refused message's quote, delivery option and schedule
        // go into its chat's draft, so switching chats or a restart keeps
        // them; one with none sets nothing; a chat window's isn't kept here.
        function test_a_refused_messages_options_are_kept_in_its_draft() {
            const q = { message_id: "1797900000008", sender_mri: "8:orgid:bbbb", sender_name: "Bee", preview: "q" }
            compare(sender.keepOptions("19:a@thread.v2", boxState({ quoting: q, importance: "urgent", scheduleAt: 1900000000000 })), "")
            compare(chats.kept, [["19:a@thread.v2", { quote: q, importance: "urgent", scheduleAt: 1900000000000, post: null }]])
            chats.kept = []
            compare(sender.keepOptions("19:a@thread.v2", boxState()), "")
            compare(sender.keepOptions("19:a@thread.v2", boxState({ popout: true, scheduleAt: 1900000000000 })), "")
            compare(sender.keepOptions("", boxState({ scheduleAt: 1900000000000 })), "")
            compare(chats.kept, [])
        }
        // TASK-1024: an open post composer's fields are kept with its
        // channel's draft, alone too (no quote, flag or schedule).
        function test_a_posts_composer_fields_are_kept_in_its_draft() {
            const post = { subject: "Quarterly plan", title: "All hands", theme: "3", image: "/tmp/b.png", imageWidth: 1200, imageHeight: 300, replyPermission: "AuthorAndOwners", crossPost: [] }
            compare(sender.keepOptions("19:p@thread.tacv2", boxState({ postKept: post })), "")
            compare(chats.kept, [["19:p@thread.tacv2", { quote: null, importance: "", scheduleAt: 0, post: post }]])
        }
        // With no draft to keep it in, a schedule can't be kept: the box
        // says so (it's never sent at once without you seeing it); a quote
        // or delivery option alone says nothing.
        function test_a_schedule_with_no_draft_to_keep_it_is_said() {
            chats.hasDraft = false
            verify(sender.keepOptions("19:a@thread.v2", boxState({ scheduleAt: 1900000000000 })).length > 0)
            compare(sender.keepOptions("19:a@thread.v2", boxState({ importance: "urgent" })), "")
        }
    }
}
