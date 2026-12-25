// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --box-options-test
//
// A test-harness mode (TASK-0866), moved out of HarnessTimers.qml. Only
// test-harness builds have it (desktop/build.rs). HarnessTimers.qml makes
// it when the run has one of the flags above ("always": in every harness
// run), in its own context: harness.<name>, HarnessTimers.qml's ids and
// Main.qml's (window, backend, ...) are in scope here as they were there.
// tools/harness/harness_modes.py check keeps that line in step with the
// blocks' own running conditions.

import QtQuick
// The names this file reads unqualified are HarnessTimers.qml's and
// Main.qml's (its context), which the linter can't see from here:
// qmllint disable unqualified
QtObject {
    property list<QtObject> timers: [

    // --box-options-test (TASK-0978, no account needed): what a box holds
    // is its chat's. A (a chat) gets text, a quote, Urgent, a schedule, a
    // file, a picture, a clip, an edit and the formatting bar; B (a chat
    // with its own draft), C (a channel) and a thread pane's second thread
    // must show none of them, and A (and the first thread) them again.
    // Then two cloud files still being read as you leave A for B: B shows
    // neither, their answers come while in B (one read, one failed) and
    // are A's when you're back; once A is deleted (in B, or while it's
    // open), nothing of it comes back.
    // (Every way to open a chat, by keyboard, a
    // notification or a search result, is chatBackend.selectChat, as here.)
    // Logs BOXOPT <step> <box state>, then BOXOPT verdict {ok, fails}:
    // anything of A's elsewhere (a leak) or not back in A (a loss) fails.
    // Nothing is sent (no account), and the drafts made are removed.
    Timer {
        running: Qt.application.arguments.indexOf("--box-options-test") >= 0
        interval: 1500; repeat: true
        property int step: 0
        // Each step's state by its tag, for the verdict.
        property var seen: Object.create(null)
        readonly property string a: "19:ost-boxopt-a@thread.v2"
        readonly property string b: "19:ost-boxopt-b@thread.v2"
        readonly property string ch: "19:ost-boxopt-c@thread.tacv2"
        readonly property var quote: ({ message_id: "1797900000009", sender_mri: "8:orgid:00000000-0000-0000-0000-0000000009a1", sender_name: "OST Test 2", preview: "quoted in A" })
        readonly property real at: Date.now() + 7 * 86400000
        function state(conv) {
            const c = conv.composeForTest()
            return { text: c.plainText(), quote: conv.quoting ? conv.quoting.preview : null, importance: c.importance, scheduleAt: c.scheduleAt,
                     files: conv.pendingFiles.length, media: (c.media || []).length, clip: !!c.videoClip, editing: conv.editingId, formatting: c.formatting,
                     cloud: conv.pendingCloud.map(x => x.name + (x.loading ? " (reading)" : x.file ? " (read)" : "")), banner: c.bannerText }
        }
        function set(conv, text) {
            const c = conv.composeForTest()
            c.clearForTest(); c.insertText(text)
            conv.quoting = quote; c.importance = "urgent"; c.scheduleAt = at
        }
        onTriggered: {
            const log = (tag, x) => { seen[tag] = x; console.warn("BOXOPT", tag, JSON.stringify(x)) }
            const c = conversation.composeForTest()
            if (step === 0) {
                chatBackend.saveDraft(b, "B's own draft", "", "[]")
                chatBackend.selectChat(a, "A")
            } else if (step === 1) {
                set(conversation, "A's message")
                conversation.pendingFiles = ["/tmp/ost-boxopt.txt"]
                c.media = [{ src: "https://example.invalid/p.png" }]
                c.videoClip = { path: "/tmp/ost-boxopt.mp4", uploading: false, id: "clip-boxopt", url: "https://example.invalid/c" }
                conversation.editingId = "1797900000010"
                c.formatting = true
                conversation.saveDraft(a)
                log("A set", state(conversation))
            } else if (step === 2) chatBackend.selectChat(b, "B")
            else if (step === 3) { log("B", state(conversation)); chatBackend.selectChat(a, "A") }
            else if (step === 4) { log("A again", state(conversation)); chatBackend.selectChat(ch, "C") }
            else if (step === 5) { log("C channel", state(conversation)); chatBackend.selectChat(a, "A") }
            else if (step === 6) {
                log("A after C", state(conversation))
                threadsPane.channelId = ch; threadsPane.openThread("1797900000011")
            } else if (step === 7) {
                const t = threadsPane.threadForTest()
                if (!t) { log("no thread pane", null); Qt.quit(); return }
                set(t, "thread 1's reply")
                t.saveDraft(ch + ";messageid=1797900000011")
                log("thread 1 set", state(t))
                threadsPane.openThread("1797900000012")
            } else if (step === 8) {
                log("thread 2", state(threadsPane.threadForTest()))
                threadsPane.openThread("1797900000011")
            } else if (step === 9) {
                log("thread 1 again", state(threadsPane.threadForTest()))
                log("main box meanwhile", state(conversation))
                threadsPane.rootId = ""
                chatBackend.selectChat(a, "A")
            } else if (step === 10) {
                // One read for real (no account: it fails), one answered here.
                const ca = conversation.cloudAttachForTest()
                conversation.attachCloud([{ web_url: "https://example.invalid/failing.docx", name: "failing.docx" }])
                ca.pending = ca.pending.concat([{ key: "https://example.invalid/read.docx", name: "read.docx", kind: "", loading: true, seq: 9999 }])
                log("A files", state(conversation))
                chatBackend.selectChat(b, "B")
            } else if (step === 11) {
                const ca = conversation.cloudAttachForTest()
                filesBackend.driveActionDone(ca.tag + "9999|" + encodeURIComponent("https://example.invalid/read.docx") + ":attach_prepare",
                    JSON.stringify({ file: { name: "read.docx", kind: "docx", object_url: "https://example.invalid/read.docx" } }), "")
                c.insertText(" B's text")
                log("B while A's files answered", state(conversation))
                chatBackend.selectChat(a, "A")
            } else if (step === 12) {
                log("A back", state(conversation))
                // A deleted while you're in B: what it kept goes with it.
                conversation.pendingFiles = ["/tmp/ost-boxopt-2.txt"]
                chatBackend.selectChat(b, "B")
            } else if (step === 13) {
                chatBackend.chatRemoved(a)
                chatBackend.selectChat(a, "A")
            } else if (step === 14) {
                log("A after it was deleted", state(conversation))
                // A deleted while it's open (the next chat opens after the
                // signal): its box keeps nothing for it either.
                conversation.pendingFiles = ["/tmp/ost-boxopt-3.txt"]
                chatBackend.chatRemoved(a)
                chatBackend.selectChat(b, "B")
            } else if (step === 15) {
                chatBackend.selectChat(a, "A")
            } else if (step === 16) {
                log("A deleted while open", state(conversation))
                // The verdict: anything of A's elsewhere fails (a leak), and so
                // does anything of A's not back in A (a loss).
                const fails = []
                const want = (tag, ok, what) => { if (!seen[tag] || !ok(seen[tag])) fails.push(tag + ": " + what) }
                const none = x => !x.quote && !x.importance && !x.scheduleAt && !x.files && !x.clip && !(x.cloud || []).length
                const all = x => x.text === "A's message" && x.quote === "quoted in A" && x.importance === "urgent" && x.scheduleAt > 0 && x.files === 1 && x.clip
                want("B", x => none(x) && x.text === "B's own draft", "has something of A's, or not its own draft")
                want("C channel", x => none(x) && !x.text, "has something of A's")
                for (const t of ["A again", "A after C", "main box meanwhile"]) want(t, all, "not all of A's is back")
                want("thread 2", x => !x.text && !x.quote && !x.importance, "has thread 1's reply")
                want("thread 1 again", x => x.text === "thread 1's reply" && x.quote === "quoted in A" && x.importance === "urgent", "thread 1's reply isn't back")
                want("B while A's files answered", x => !x.files && !(x.cloud || []).length && x.text.indexOf("A's") < 0, "has A's files")
                want("A back", x => (x.cloud || []).indexOf("read.docx (read)") >= 0 && x.files === 1, "A's files aren't back, or the one read in B isn't read")
                want("A after it was deleted", x => !x.files && !(x.cloud || []).length, "a deleted chat's files came back")
                want("A deleted while open", x => !x.files && !(x.cloud || []).length, "a chat deleted while open kept its files")
                log("verdict", { ok: fails.length === 0, fails: fails })
                conversation.clearFiles(); c.clearForTest()
                for (const k of [a, b, ch + ";messageid=1797900000011", ch + ";messageid=1797900000012"]) chatBackend.setDraft(k, "")
            } else if (step === 17) Qt.quit()
            step++
        }
    }
    ]
}
