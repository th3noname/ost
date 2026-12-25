// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A compose box asks the backend's check (ChatBackend::send_refusal) before
// it lets go of anything (0.6.2): Teams' checks before Send (preSendCheck,
// trySubmit) and a reply's send (sendAsReply: thread panes, a post's reply
// boxes, the activity feed's thread) keep the box whole on a refusal, with
// why in its banner. The fake backend (`chatBackend`, the name the box
// uses) refuses with `refuse` and records every call. Offscreen
// (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 800; height: 600
    // The box reads its backends through the Backends registry (TASK-0846):
    // its members are these stand-ins.
    Component.onCompleted: { Backends.chat = chatBackend }

    Ost.Theme { id: theme }
    QtObject {
        id: chatBackend
        property string refuse: ""
        property var calls: []
        property var asked: []
        function rec(name, args) { calls = calls.concat([[name].concat(Array.from(args))]) }
        function sendRefusal(kind, body, media, quote, schedule, clip) { asked = asked.concat([[kind, body, media, quote, schedule, clip]]); return refuse }
        function editorClose() {}
        function editorSetText() {}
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
        property int submits: 0
        onSubmit: submits += 1
    }
    readonly property string tooLarge: "Message is too large to send."
    readonly property string past: "This message was scheduled for a time in the past."
    readonly property var quote: ({ message_id: "1797900000001", sender_mri: "8:orgid:a", sender_name: "Ay", preview: "quoted" })
    readonly property string channel: "19:0123456789abcdef0123456789abcdef@thread.tacv2"

    TestCase {
        name: "ComposeBoxRefusal"
        when: windowShown
        function init() {
            chatBackend.refuse = ""; chatBackend.calls = []; chatBackend.asked = []
            box.clear(); box.videoClip = null; box.quote = null; box.importance = ""; box.scheduleAt = 0; box.sendPlan = null; box.submits = 0; box.bannerText = ""
            box.setDraftState({ text: "my reply" })
        }
        function kept(at) {
            compare(box.plainText(), "my reply")
            compare(box.quote, root.quote)
            compare(box.importance, "urgent")
            compare(box.scheduleAt, at)
        }

        function test_a_refused_reply_keeps_the_box_whole() {
            const at = Date.now() - 1000
            box.quote = root.quote; box.importance = "urgent"; box.scheduleAt = at
            chatBackend.refuse = root.past
            compare(box.sendAsReply(root.channel, "1797900000000", [], false), false)
            compare(chatBackend.calls, [])
            kept(at)
            compare(box.bannerText, root.past)
            // Asked as a reply, with its HTML and its time.
            compare(chatBackend.asked.length, 1)
            compare(chatBackend.asked[0][0], "reply")
            compare(chatBackend.asked[0][1], box.formattedText())
            compare(chatBackend.asked[0][4], String(Math.round(at)))
        }
        // A picture the box shows that lost its picture (its character left
        // as text while the box's picture is no longer in the text, as a
        // message given back in Qt's HTML can be) is refused before the
        // backend is asked, and the box keeps it (0.6.5's live check). The
        // same character pasted as text, with no picture gone, goes.
        function test_a_picture_that_lost_its_picture_is_refused_and_kept() {
            const pic = { kind: "pasted", src: "file:///tmp/ost-test-p1.png", path: "file:///tmp/ost-test-p1.png", title: "image", width: 64, height: 48 }
            box.setDraftState({ qtHtml: true, html: "<p>my reply \ufffc</p>", media: [pic] })
            verify(box.picturesLost())
            compare(box.sendAsReply(root.channel, "1797900000000", [], false), false)
            compare(chatBackend.calls, [])
            compare(chatBackend.asked, [])
            compare(box.bannerText, box.pictureLostText)
            compare(box.plainText(), "my reply \ufffc")
            compare(box.media, [pic])
            // Only text: it goes.
            init()
            box.setDraftState({ qtHtml: true, html: "<p>my reply \ufffc</p>", media: [] })
            verify(!box.picturesLost())
            compare(box.sendAsReply(root.channel, "1797900000000", [], false), true)
            // A picture in the text, and one deleted from it: none lost.
            init()
            box.pictureForTest(pic.src, 64, 48)
            verify(!box.picturesLost())
            box.setDraftState({ text: "my reply", media: [pic] })
            verify(!box.picturesLost())
            // One of two pictures deleted, the other in the text: none lost.
            const other = Object.assign({}, pic, { src: "file:///tmp/ost-test-p2.png", path: "file:///tmp/ost-test-p2.png" })
            box.setDraftState({ qtHtml: true, html: "<p>my reply <img src=\"" + pic.src + "\" width=\"64\" height=\"48\"></p>", media: [pic, other] })
            compare(box.mediaInUse().length, 1)
            verify(!box.picturesLost())
        }
        // An address with "&" (Qt's HTML has "&amp;"): still in use.
        function test_a_picture_whose_address_has_an_ampersand_is_in_use() {
            box.pictureForTest("file:///tmp/ost-test-a&b.png", 64, 48)
            compare(box.mediaInUse().length, 1)
            verify(!box.picturesLost())
        }
        function test_an_allowed_reply_goes_and_the_box_empties() {
            compare(box.sendAsReply(root.channel, "1797900000000", [], false), true)
            const r = chatBackend.calls.find(c => c[0] === "sendThreadReply")
            verify(!!r)
            compare(r[1], root.channel)
            compare(box.plainText(), "")
        }
        // A reply with files can't take a schedule (its files would go at
        // once): Send says so before anything goes, with a clip too, and
        // the box keeps it all (0.6.4 sent it at once, without a word).
        function test_a_scheduled_reply_with_files_is_refused_and_kept() {
            const at = Date.now() + 3600000
            const clip = { id: "0-wus-d10-0123", url: "https://us-api.asm.skype.com/v1/objects/0-wus-d10-0123/views/video", duration: 3000, width: 1280, height: 720 }
            for (const c of [null, clip]) {
                init()
                box.videoClip = c
                box.quote = root.quote; box.importance = "urgent"; box.scheduleAt = at
                compare(box.sendAsReply(root.channel, "1797900000000", ["/tmp/a.txt"], false), false)
                compare(chatBackend.calls, [])
                compare(chatBackend.asked, [])
                kept(at)
                compare(box.videoClip, c)
                compare(box.bannerText, "Files can't go with a scheduled message yet. Remove the files or the schedule, then send.")
            }
            box.videoClip = null
            // Without files it goes at its time.
            init()
            box.scheduleAt = at
            compare(box.sendAsReply(root.channel, "1797900000000", [], false), true)
            compare(chatBackend.asked[0][4], String(Math.round(at)))
            compare(chatBackend.calls.find(c => c[0] === "setNextSchedule"), ["setNextSchedule", String(Math.round(at))])
            // Without the schedule the files go.
            init()
            compare(box.sendAsReply(root.channel, "1797900000000", ["/tmp/a.txt"], false), true)
            verify(chatBackend.calls.some(c => c[0] === "sendThreadFilesHtml"))
        }
        // TASK-1079 (F5): "Send to: thread and channel" with files. The files
        // message reaches the thread only (sendThreadFilesHtml takes no
        // channel flag), so the channel never showed the reply: Send says
        // so before anything goes, with a clip too, and the box keeps it
        // all. The thread alone takes the files; the channel too takes a
        // reply without files.
        function test_a_reply_with_files_for_the_channel_too_is_refused_and_kept() {
            const clip = { id: "0-wus-d10-0123", url: "https://us-api.asm.skype.com/v1/objects/0-wus-d10-0123/views/video", duration: 3000, width: 1280, height: 720 }
            for (const c of [null, clip]) {
                init()
                box.videoClip = c
                box.quote = root.quote; box.importance = "urgent"
                compare(box.sendAsReply(root.channel, "1797900000000", ["/tmp/a.txt"], true), false, JSON.stringify(c))
                compare(chatBackend.calls, [])
                compare(chatBackend.asked, [])
                kept(0)
                compare(box.videoClip, c)
                compare(box.bannerText, "Files can't go to the channel too yet. Send to the thread only, or remove the files, then send.")
            }
            box.videoClip = null
            // The thread only: the files go.
            init()
            compare(box.sendAsReply(root.channel, "1797900000000", ["/tmp/a.txt"], false), true)
            verify(chatBackend.calls.some(c => c[0] === "sendThreadFilesHtml"))
            // The channel too, without files: it goes there.
            init()
            compare(box.sendAsReply(root.channel, "1797900000000", [], true), true)
            const r = chatBackend.calls.find(c => c[0] === "sendThreadReply")
            verify(!!r)
            compare(r[r.length - 1], true)
        }
        // A box that can't schedule (a chat in its own window) still shows
        // a schedule it was given (from the chat's draft) and lets you
        // clear it: Send would refuse it.
        function test_a_schedule_where_scheduling_isnt_offered_can_be_cleared() {
            compare(box.scheduleAllowed, false)
            // (Room on the left for the popup, which opens left of the row.)
            box.width = 400; box.x = 400
            box.scheduleAt = Date.now() + 3600000
            const row = box.scheduleRowForTest()
            verify(row.visible, "the schedule row shows")
            mouseClick(row)
            tryVerify(() => !!box.cancelScheduleForTest() && box.cancelScheduleForTest().visible, 2000, "the popup offers Cancel scheduled time")
            const cancel = box.cancelScheduleForTest()
            mouseClick(cancel)
            compare(box.scheduleAt, 0)
            box.x = 0; box.width = 600
        }
        // F4: a reply with files and an app's own card: Send says the card
        // can't go with files, nothing goes, and the box keeps it all.
        function test_a_reply_with_files_and_an_apps_card_is_refused_and_kept() {
            const card = { app_id: "polls", fromApp: true, content: {} }
            box.appCard = card
            compare(box.sendAsReply(root.channel, "1797900000000", ["/tmp/a.txt"], false), false)
            compare(chatBackend.calls, [])
            compare(box.appCard, card)
            compare(box.plainText(), "my reply")
            compare(box.bannerText, "An app's card can't go with files yet. Remove the files or the card, then send.")
            // Without files it goes with the reply.
            init()
            box.appCard = card
            compare(box.sendAsReply(root.channel, "1797900000000", [], false), true)
            verify(chatBackend.calls.some(c => c[0] === "setNextAppCard" && c[1].indexOf("polls") >= 0), JSON.stringify(chatBackend.calls))
            box.appCard = null
        }
        // F4: what the box shows beside files is what goes: no link preview
        // or link card (a files message carries none), an app's own card
        // (refused at Send).
        function test_beside_files_the_box_shows_only_what_can_go() {
            box.previewsAllowed = true
            box.previewUrl = "https://example.com/"
            box.urlPreview = { enabled: true, url: "https://example.com/", title: "Example" }
            verify(box.previewShown)
            box.files = ["/tmp/a.txt"]
            verify(!box.previewShown)
            box.files = []
            box.urlPreview = null
            box.appCard = { app_id: "links", content: {} }
            verify(box.appCardShown)
            box.files = ["/tmp/a.txt"]
            verify(!box.appCardShown)
            box.appCard = { app_id: "polls", fromApp: true, content: {} }
            verify(box.appCardShown)
            box.files = []; box.appCard = null; box.previewUrl = ""
        }
        // The reply's rows of ComposeSend's test_every_thing_the_box_shows…
        // (tst_compose_send.qml): a thread reply alone, with files and with
        // a recorded clip; each thing the box shows (a quote, Important, a
        // schedule, an app's own card) goes with the send it makes, or Send
        // says why not and nothing goes.
        function test_every_thing_the_reply_box_shows_goes_or_is_refused() {
            const clip = { id: "0-wus-d10-0123", url: "https://us-api.asm.skype.com/v1/objects/0-wus-d10-0123/views/video", duration: 3000, width: 1280, height: 720 }
            const at = Date.now() + 3600000
            const rows = { reply: [[], null], replyFiles: [["/tmp/a.txt"], null], replyClip: [[], clip] }
            const things = {
                quote: () => { box.quote = root.quote },
                importance: () => { box.importance = "urgent" },
                schedule: () => { box.scheduleAt = at },
                appCard: () => { box.appCard = { app_id: "polls", fromApp: true, content: {} } }
            }
            const sends = ["sendThreadReply", "sendThreadFilesHtml", "sendThreadClip"]
            for (const rk in rows) for (const tk in things) {
                init()
                const [files, c] = rows[rk]
                box.videoClip = c
                things[tk]()
                const where = rk + "/" + tk
                const went = box.sendAsReply(root.channel, "1797900000000", files, false)
                if (!went) {
                    compare(chatBackend.calls, [], where)
                    verify(box.bannerText.length > 0, where)
                    continue
                }
                const n = chatBackend.calls.map(x => x[0])
                const at0 = n.findIndex(x => sends.indexOf(x) >= 0)
                verify(at0 >= 0, where + " " + JSON.stringify(n))
                const send = chatBackend.calls[at0]
                const before = chatBackend.calls.slice(0, at0)
                const set = (name, ok) => before.some(x => x[0] === name && ok(x[1]))
                if (tk === "quote") verify(JSON.stringify(send).indexOf("1797900000001") >= 0, where + " " + JSON.stringify(send))
                if (tk === "importance") verify(set("setNextImportance", v => v === "urgent"), where)
                if (tk === "schedule") verify(set("setNextSchedule", v => v === String(Math.round(at))), where)
                if (tk === "appCard") verify(set("setNextAppCard", v => v.indexOf("polls") >= 0), where + " " + JSON.stringify(chatBackend.calls))
            }
            // Refused, as said: files with a schedule or an app's card.
            for (const tk of ["schedule", "appCard"]) {
                init(); things[tk]()
                compare(box.sendAsReply(root.channel, "1797900000000", ["/tmp/a.txt"], false), false, tk)
            }
            box.videoClip = null; box.appCard = null
        }
        // Teams' checks before Send: the backend's answer, in their place.
        function test_send_is_held_with_the_backends_reason() {
            const at = Date.now() + 3600000
            box.quote = root.quote; box.importance = "urgent"; box.scheduleAt = at
            chatBackend.refuse = root.tooLarge
            compare(box.preSendCheck(), root.tooLarge)
            box.trySubmit()
            compare(box.submits, 0)
            compare(box.bannerText, root.tooLarge)
            kept(at)
            chatBackend.refuse = ""
            compare(box.preSendCheck(), "")
            box.trySubmit()
            compare(box.submits, 1)
        }
        // A box whose owner sends otherwise (a channel's new post, a chat's
        // box) is checked as that send.
        function test_the_owners_plan_is_what_is_checked() {
            box.sendPlan = () => ({ kind: "post", body: "<p>post</p>", media: [], quote: null, scheduleAt: 0 })
            box.preSendCheck()
            compare(chatBackend.asked, [["post", "<p>post</p>", "[]", "", "", ""]])
        }
        // A reply with a stored clip: its card counts.
        function test_a_replys_clip_goes_to_the_check() {
            const c = { id: "0-wus-d10-0123", url: "https://us-api.asm.skype.com/v1/objects/0-wus-d10-0123/views/video", duration: 3000, width: 1280, height: 720 }
            box.videoClip = c
            chatBackend.refuse = root.tooLarge
            compare(box.sendAsReply(root.channel, "1797900000000", [], false), false)
            compare(chatBackend.asked[0][5], JSON.stringify(c))
            compare(box.videoClip, c)
            compare(chatBackend.calls, [])
            box.videoClip = null
        }
    }
}
