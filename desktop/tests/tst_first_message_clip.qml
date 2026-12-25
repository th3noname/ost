// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// A new chat's first message with a clip (FirstMessageClip.qml, TASK-0953):
// sent only into the chat it was written in, exactly as its box held it when
// you left (text, pictures, quote, delivery option, schedule), each chat's
// its own; the chat you moved to is never sent to and its draft never
// touched; a draft that came from another device meanwhile stays and isn't
// sent; a clip that can't be stored stays with its chat. `conv` is the
// compose box and does what Conversation.qml does around it (the draft
// saved, then the message held, on a switch; the draft loaded, then the held
// message put back, on arrival; the box sent when its clip is stored).
// Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root

    QtObject {
        id: chats
        signal videoClipUploaded(string path, string json)
        signal chatLeft(string chat)
        // By chat: {text, html, media} saved from the box, or another
        // device's {text: "", html: "", editHtml, editMedia}.
        property var drafts: ({})
        // [chat, clip id, html] sent with send_with_clip_to, with the
        // pictures and options of each; uploads [chat, path]
        property var sentTo: []
        property var sentMedia: []
        property var sentOptions: []
        property var uploads: []
        // send_with_clip_to's answer: false as its box's Send refuses (a
        // schedule in the past, too large).
        property bool accepts: true
        property var sentClipFiles: []
        function draftJson(chat) { return drafts[chat] ? JSON.stringify(drafts[chat]) : "" }
        function setDraft(chat, text) { const d = Object.assign({}, drafts); if (text) d[chat] = { text: text, html: "<p>" + text + "</p>", media: [] }; else delete d[chat]; drafts = d }
        function sendWithClipTo(chat, clip, html, media, options) {
            if (!accepts) return false
            sentTo = sentTo.concat([[chat, JSON.parse(clip).id, html]])
            sentClipFiles = sentClipFiles.concat([[JSON.parse(clip).path, JSON.parse(clip).thumb]])
            sentMedia = sentMedia.concat([JSON.parse(media)])
            sentOptions = sentOptions.concat([JSON.parse(options)])
            return true
        }
        function videoClipUpload(chat, path, thumb) { uploads = uploads.concat([[chat, path]]) }
        // keepDraftOptions: the options into the chat's draft, if it has one;
        // [chat, options] for each.
        property var keptOptions: []
        function keepDraftOptions(chat, json) {
            keptOptions = keptOptions.concat([[chat, JSON.parse(json)]])
            if (!drafts[chat]) return false
            const d = Object.assign({}, drafts); d[chat] = Object.assign({}, d[chat], JSON.parse(json)); drafts = d
            return true
        }
    }
    QtObject {
        id: renderer
        signal clipRendered(string json)
        property var removed: []
        // The account signed in (Backend's).
        property bool signedIn: true
        property string userMri: "8:orgid:me"
        function removeRecorderFile(path) { removed = removed.concat([path]) }
        // Edited clips made into one file ([first part's path]).
        property var renders: []
        function renderClip(spec) { renders = renders.concat([JSON.parse(spec).segments[0].path]) }
    }
    Ost.FirstMessageClip { id: first; chats: chats; renderer: renderer }

    // The compose box and Conversation.qml's part.
    QtObject {
        id: conv
        property string chat: ""
        property string text: ""
        // The box's pictures ([{src}]).
        property var media: []
        property var videoClip: null
        property string importance: ""
        property real scheduleAt: 0
        property var quoting: null
        property bool sendAfterClip: false
        // ClipBoxes.clipWaitingFor(the box), as restoreFirstMessage asks.
        property bool boxWaits: false
        // [chat, text, clip id, importance] sent from the box (sendCompose:
        // the open chat).
        property var sentFromBox: []
        // ComposeBox's.
        // (RichText's export, as the box sends it: TASK-1020.)
        function formattedText() { return (conv.text ? "<p>" + conv.text + "</p>" : "") + conv.media.map(m => "<img src=\"" + m.src + "\" />").join("") }
        function mediaInUse() { return conv.media }
        function textOf(html) { const m = /<p>(.*?)<\/p>/.exec(html || ""); return m ? m[1] : "" }
        function adopt(chat, text, clip, media) { conv.chat = chat; conv.text = text; conv.media = media || []; conv.videoClip = clip; conv.sendAfterClip = true; first.started(chat) }
        function switchTo(chat) {
            // saveDraft: a draft keeps its pictures with its text; with no
            // text there's none (ComposeBox.draftState).
            chats.setDraft(conv.chat, conv.text)
            if (conv.text) chats.drafts[conv.chat].media = conv.media
            if (first.leaving(conv.chat, conv, conv.quoting)) { conv.videoClip = null; conv.sendAfterClip = false }
            conv.chat = chat
            // loadDraft (nothing set by hand in the chat opened).
            const d = chats.drafts[chat]
            conv.text = d ? (d.text || conv.textOf(d.editHtml)) : ""; conv.media = d ? (d.media || d.editMedia || []) : []
            conv.importance = ""; conv.scheduleAt = 0; conv.quoting = null; conv.boxWaits = false
            // restoreFirstMessage: in place of its own draft, or ahead of a
            // newer one from another device.
            const m = first.arriving(chat)
            if (!m) return
            // (A clip recorded here while elsewhere: only the clip.)
            if (m.clipOnly) { conv.videoClip = m.clip; conv.boxWaits = first.boxWaits(m); return }
            const t = conv.textOf(m.html)
            if (m.draftKept) { conv.text = t; conv.media = m.media }
            else { conv.text = [t, conv.text].filter(x => !!x).join("\n"); conv.media = m.media.concat(conv.media) }
            conv.importance = m.importance; conv.scheduleAt = m.scheduleAt; conv.quoting = m.quote
            conv.videoClip = m.clip
            conv.boxWaits = first.boxWaits(m)
            if (first.waitingIn === chat) conv.sendAfterClip = true
        }
        // ClipBoxes: an upload's result goes to the box whose clip it is.
        property Connections boxUploads: Connections {
            target: chats
            function onVideoClipUploaded(path, json) {
                const r = JSON.parse(json)
                if (conv.videoClip && conv.videoClip.path === path && !r.error) conv.boxStored(r.id)
            }
        }
        // ClipBoxes: the box's clip stored.
        function boxStored(id) {
            conv.videoClip = Object.assign({}, conv.videoClip, { id: id, uploading: false })
            if (conv.sendAfterClip && first.storedIn(conv.chat)) { conv.sendAfterClip = false; conv.sentFromBox = conv.sentFromBox.concat([[conv.chat, conv.text, conv.videoClip.id, conv.importance]]); conv.text = ""; conv.videoClip = null }
        }
    }
    readonly property string t2: "19:new-test2@thread.v2"
    readonly property string t3: "19:new-test3@thread.v2"
    readonly property string t1: "19:me_t1@unq.gbl.spaces"
    function clip(n) { const p = "/rec/clip" + (n || 1); return { path: p + ".mp4", thumb: p + ".jpg", uploading: true, id: "", url: "" } }
    function stored(n) { const k = n || 1; chats.videoClipUploaded("/rec/clip" + k + ".mp4", JSON.stringify({ id: "clip-" + k, url: "https://ams/clip-" + k })) }
    readonly property var quote: ({ message_id: "1797900000001", sender_mri: "8:orgid:aaaa", sender_name: "Ay", preview: "for test2" })

    TestCase {
        name: "FirstMessageClip"
        function init() {
            chats.drafts = ({}); chats.keptOptions = []; chats.sentTo = []; chats.sentClipFiles = []; chats.sentMedia = []; chats.sentOptions = []; chats.uploads = []; chats.accepts = true; renderer.removed = []; renderer.renders = []; renderer.signedIn = true; renderer.userMri = "8:orgid:me"
            first.waitingIn = ""; first.held = ({})
            conv.chat = ""; conv.text = ""; conv.media = []; conv.videoClip = null; conv.sendAfterClip = false; conv.boxWaits = false; conv.sentFromBox = []
            conv.importance = ""; conv.scheduleAt = 0; conv.quoting = null
        }
        function test_stored_in_its_own_chat_goes_from_the_box() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.boxStored("clip-1")
            compare(conv.sentFromBox, [[root.t2, "hi test2", "clip-1", ""]])
            compare(chats.sentTo, [])
        }
        // The case that sent to the wrong person: test2's first message with
        // a clip, test1's chat opened (with test1's own unsent draft) before
        // the clip was stored.
        function test_stored_after_moving_on_goes_to_its_own_chat_only() {
            chats.setDraft(root.t1, "not yet for test1")
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.switchTo(root.t1)
            root.stored()
            compare(conv.sentFromBox, [])
            compare(chats.sentTo, [[root.t2, "clip-1", "<p>hi test2</p>"]])
            // Its files go with it, for the backend to delete once it has
            // gone (TASK-0995).
            compare(chats.sentClipFiles, [["/rec/clip1.mp4", "/rec/clip1.jpg"]])
            // test1's draft is untouched; test2's, this message, is done.
            compare(chats.drafts[root.t1].text, "not yet for test1")
            compare(conv.text, "not yet for test1")
            compare(chats.drafts[root.t2], undefined)
            compare(conv.videoClip, null)
        }
        // Its quote, Urgent and schedule, set in its box, go with it (an
        // ordinary first message's draft keeps none of them); the chat you
        // moved to sets its own, which stay its own.
        function test_its_quote_urgent_and_schedule_go_with_it() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.quoting = root.quote; conv.importance = "urgent"; conv.scheduleAt = 1900000000000
            conv.switchTo(root.t1)
            conv.importance = "high"; conv.scheduleAt = 1950000000000
            root.stored()
            compare(chats.sentOptions, [{ quote: root.quote, importance: "urgent", scheduleAt: 1900000000000 }])
            compare(conv.importance, "high")
            compare(conv.scheduleAt, 1950000000000)
        }
        // TASK-0978: a held message's quote, delivery option and schedule go
        // into its chat's draft as you leave (after a restart they come back
        // with its text); once it's sent, that draft goes, as before. One
        // that set none keeps nothing.
        function test_a_held_messages_options_are_kept_in_its_draft() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.quoting = root.quote; conv.importance = "urgent"; conv.scheduleAt = 1900000000000
            conv.switchTo(root.t1)
            compare(chats.keptOptions, [[root.t2, { quote: root.quote, importance: "urgent", scheduleAt: 1900000000000 }]])
            compare(chats.drafts[root.t2].scheduleAt, 1900000000000)
            compare(chats.drafts[root.t2].quote, root.quote)
            root.stored()
            compare(chats.sentTo.length, 1)
            compare(chats.drafts[root.t2], undefined)
            conv.chat = root.t3; conv.text = "plain"; conv.videoClip = root.clip(3)
            conv.switchTo(root.t1)
            compare(chats.keptOptions.length, 1)
        }
        // Two new chats' first messages waiting at once: each goes to its own
        // chat with its own text and settings, whichever is stored first.
        function twoWaiting() {
            conv.adopt(root.t2, "hi test2", root.clip(2))
            conv.importance = "urgent"
            conv.switchTo(root.t3)
            conv.adopt(root.t3, "hi test3", root.clip(3))
            conv.quoting = root.quote
            conv.switchTo(root.t1)
        }
        function test_two_waiting_the_first_stored_first() {
            twoWaiting()
            root.stored(2); root.stored(3)
            compare(chats.sentTo, [[root.t2, "clip-2", "<p>hi test2</p>"], [root.t3, "clip-3", "<p>hi test3</p>"]])
            compare(chats.sentOptions, [{ quote: null, importance: "urgent", scheduleAt: 0 }, { quote: root.quote, importance: "", scheduleAt: 0 }])
        }
        function test_two_waiting_the_second_stored_first() {
            twoWaiting()
            root.stored(3); root.stored(2)
            compare(chats.sentTo, [[root.t3, "clip-3", "<p>hi test3</p>"], [root.t2, "clip-2", "<p>hi test2</p>"]])
            compare(chats.sentOptions, [{ quote: root.quote, importance: "", scheduleAt: 0 }, { quote: null, importance: "urgent", scheduleAt: 0 }])
        }
        // A draft from another device that arrived meanwhile isn't sent (its
        // content is in its edit form) and stays; the message goes as held.
        function test_a_draft_from_another_device_stays_and_isnt_sent() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.switchTo(root.t1)
            const roamed = { text: "", html: "", editHtml: "<p>from my phone</p>", editMedia: [] }
            const d = Object.assign({}, chats.drafts); d[root.t2] = roamed; chats.drafts = d
            root.stored()
            compare(chats.sentTo, [[root.t2, "clip-1", "<p>hi test2</p>"]])
            compare(chats.drafts[root.t2], roamed)
        }
        // Back before it's stored with such a draft there: both are in the
        // box, the held message ahead of it.
        function test_back_with_a_draft_from_another_device_keeps_both() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.switchTo(root.t1)
            const d = Object.assign({}, chats.drafts); d[root.t2] = { text: "", html: "", editHtml: "<p>from my phone</p>", editMedia: [] }; chats.drafts = d
            conv.switchTo(root.t2)
            compare(conv.text, "hi test2\nfrom my phone")
            compare(conv.videoClip.path, "/rec/clip1.mp4")
            compare(conv.sendAfterClip, true)
        }
        function test_a_clip_that_cant_be_stored_stays_with_its_chat() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.importance = "urgent"; conv.quoting = root.quote
            conv.switchTo(root.t1)
            chats.videoClipUploaded("/rec/clip1.mp4", JSON.stringify({ error: "offline" }))
            compare(chats.sentTo, [])
            compare(conv.videoClip, null)
            conv.switchTo(root.t2)
            compare(conv.text, "hi test2")
            compare(conv.videoClip.error, "offline")
            compare(conv.importance, "urgent")
            compare(conv.quoting, root.quote)
            // Nothing sends it by itself: it's there to send again or remove.
            compare(conv.sendAfterClip, false)
            compare(conv.sentFromBox, [])
        }
        // Its send refused (its schedule has passed meanwhile): its draft
        // stays as it was, and the message is back in its box with its
        // stored clip, to send from there; nothing sends it by itself.
        function test_a_refused_send_leaves_its_draft_and_clip_to_its_chat() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.switchTo(root.t1)
            chats.accepts = false
            root.stored()
            compare(chats.sentTo, [])
            compare(chats.drafts[root.t2].text, "hi test2")
            compare(conv.text, "")
            conv.switchTo(root.t2)
            compare(conv.text, "hi test2")
            compare(conv.videoClip.id, "clip-1")
            compare(conv.videoClip.uploading, false)
            compare(conv.sendAfterClip, false)
            compare(first.waitingIn, "")
            compare(conv.sentFromBox, [])
        }
        // Text written in its chat after the clip was held (back there,
        // more typed, left again before it was stored) goes with it.
        function test_text_written_since_goes_with_the_clip() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.switchTo(root.t1)
            conv.switchTo(root.t2)
            conv.text = "hi test2, and one more thing"
            conv.switchTo(root.t1)
            root.stored()
            compare(chats.sentTo, [[root.t2, "clip-1", "<p>hi test2, and one more thing</p>"]])
            compare(chats.drafts[root.t2], undefined)
            compare(conv.sentFromBox, [])
        }
        // Text removed there since stays removed: the clip goes alone.
        function test_text_removed_since_stays_removed() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.switchTo(root.t1)
            conv.switchTo(root.t2)
            conv.text = ""
            conv.switchTo(root.t1)
            root.stored()
            compare(chats.sentTo, [[root.t2, "clip-1", ""]])
            compare(chats.sentMedia, [[]])
        }
        // The same with a picture: one removed there stays removed.
        function test_a_picture_removed_since_stays_removed() {
            const pic = { src: "file:///tmp/first-pic.png", kind: "pasted" }
            conv.adopt(root.t2, "", root.clip(), [pic])
            conv.switchTo(root.t1)
            conv.switchTo(root.t2)
            conv.media = []
            conv.switchTo(root.t1)
            root.stored()
            compare(chats.sentTo, [[root.t2, "clip-1", ""]])
            compare(chats.sentMedia, [[]])
        }
        // Left with only its picture (no text, so no draft): it goes.
        function test_a_picture_kept_goes_with_the_clip() {
            const pic = { src: "file:///tmp/first-pic.png", kind: "pasted" }
            conv.adopt(root.t2, "", root.clip(), [pic])
            conv.switchTo(root.t1)
            root.stored()
            compare(chats.sentTo, [[root.t2, "clip-1", "<img src=\"file:///tmp/first-pic.png\" />"]])
            compare(chats.sentMedia, [[pic]])
        }
        function test_back_before_it_is_stored_it_goes_from_its_box() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.importance = "urgent"
            conv.switchTo(root.t1)
            conv.switchTo(root.t2)
            compare(conv.videoClip.path, "/rec/clip1.mp4")
            compare(conv.importance, "urgent")
            conv.boxStored("clip-1")
            compare(conv.sentFromBox, [[root.t2, "hi test2", "clip-1", "urgent"]])
            compare(chats.sentTo, [])
        }
        // An edited clip, made into one file after you've moved on: stored
        // for its own chat.
        function test_a_rendered_clip_is_stored_for_its_own_chat() {
            conv.adopt(root.t2, "hi test2", { spec: { segments: [{ path: "/rec/a.webm" }] }, thumb: "/rec/a.jpg", rendering: true, uploading: true, id: "", url: "" })
            conv.switchTo(root.t1)
            renderer.clipRendered(JSON.stringify({ source: "/rec/a.webm", path: "/rec/a.mp4", duration: 3000 }))
            compare(chats.uploads, [[root.t2, "/rec/a.mp4"]])
            compare(renderer.removed, ["/rec/a.webm"])
            chats.videoClipUploaded("/rec/a.mp4", JSON.stringify({ id: "clip-2", url: "https://ams/clip-2" }))
            compare(chats.sentTo, [[root.t2, "clip-2", "<p>hi test2</p>"]])
        }
        // A thread's message (held as "<channel>;messageid=<post>") is
        // stored for its channel, as its box would store it, and stays
        // held for its thread.
        function test_a_threads_clip_is_stored_for_its_channel() {
            const thread = "19:chan@thread.tacv2;messageid=1700000000000"
            conv.chat = thread; conv.text = "in the thread"
            conv.videoClip = { spec: { segments: [{ path: "/rec/t.webm" }] }, thumb: "/rec/t.jpg", rendering: true, uploading: true, id: "", url: "" }
            conv.switchTo(root.t1)
            renderer.clipRendered(JSON.stringify({ source: "/rec/t.webm", path: "/rec/t.mp4", duration: 3000 }))
            compare(chats.uploads, [["19:chan@thread.tacv2", "/rec/t.mp4"]])
            compare(first.heldFor(thread).clip.path, "/rec/t.mp4")
            first.holdRecorded(thread, { path: "/rec/u.mp4", thumb: "/rec/u.jpg" })
            compare(chats.uploads, [["19:chan@thread.tacv2", "/rec/t.mp4"], ["19:chan@thread.tacv2", "/rec/u.mp4"]])
        }
        // Another box's clip (yours, recorded in test1) is not the first message's.
        function test_another_chats_clip_is_left_alone() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.switchTo(root.t1)
            chats.videoClipUploaded("/rec/other.mp4", JSON.stringify({ id: "clip-9", url: "https://ams/clip-9" }))
            compare(chats.sentTo, [])
            conv.videoClip = { path: "/rec/mine.mp4", uploading: true, id: "" }
            chats.videoClipUploaded("/rec/mine.mp4", JSON.stringify({ id: "clip-8", url: "https://ams/clip-8" }))
            compare(conv.sentFromBox, [])
        }
        // Signed out while it's held: it isn't sent; signed in again as
        // the same account, it's back in its box with its stored clip.
        function test_signed_out_it_isnt_sent() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.switchTo(root.t1)
            renderer.signedIn = false
            root.stored()
            compare(chats.sentTo, [])
            renderer.signedIn = true
            conv.switchTo(root.t2)
            compare(conv.text, "hi test2")
            compare(conv.videoClip.id, "clip-1")
            compare(conv.sendAfterClip, false)
            compare(conv.sentFromBox, [])
        }
        // Signed in as another account meanwhile (the same chat id can be
        // that account's too): never sent or stored as it, nor in its box.
        function test_another_account_never_sends_or_gets_it() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.switchTo(root.t1)
            renderer.userMri = "8:orgid:other"
            root.stored()
            compare(chats.sentTo, [])
            conv.adopt(root.t3, "hi test3", { spec: { segments: [{ path: "/rec/b.webm" }] }, thumb: "/rec/b.jpg", rendering: true, uploading: true, id: "", url: "" })
            renderer.userMri = "8:orgid:me"
            conv.switchTo(root.t1)
            renderer.userMri = "8:orgid:other"
            renderer.clipRendered(JSON.stringify({ source: "/rec/b.webm", path: "/rec/b.mp4", duration: 3000 }))
            compare(chats.uploads, [])
            chats.drafts = ({})
            conv.switchTo(root.t2)
            compare(conv.videoClip, null)
            compare(conv.text, "")
            compare(conv.sentFromBox, [])
            compare(first.heldFor(root.t2), null)
            // (Its recordings go, not left for the other account.)
            compare(renderer.removed.indexOf("/rec/clip1.mp4") >= 0, true)
        }
        // Its send refused, back in its box, then left again: the clip
        // stays test2's, never in test1's box (where Send would take it).
        function test_a_refused_message_left_again_keeps_its_clip() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.switchTo(root.t1)
            chats.accepts = false
            root.stored()
            conv.switchTo(root.t2)
            compare(conv.videoClip.id, "clip-1")
            conv.switchTo(root.t1)
            compare(conv.videoClip, null)
            compare(chats.sentTo, [])
            conv.switchTo(root.t2)
            compare(conv.videoClip.id, "clip-1")
            compare(conv.text, "hi test2")
            compare(conv.sendAfterClip, false)
        }
        // A clip that couldn't be stored, back in its box, then left again.
        function test_a_failed_clip_left_again_stays_with_its_chat() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.switchTo(root.t1)
            chats.videoClipUploaded("/rec/clip1.mp4", JSON.stringify({ error: "offline" }))
            conv.switchTo(root.t2)
            conv.switchTo(root.t1)
            compare(conv.videoClip, null)
            conv.switchTo(root.t2)
            compare(conv.videoClip.error, "offline")
        }
        // A clip in a chat's box that isn't a first message: held for its
        // chat when you leave, stored meanwhile but not sent by itself,
        // and back in its box when you return.
        function test_another_messages_clip_stays_with_its_chat_unsent() {
            conv.chat = root.t1; conv.text = "for test1"; conv.videoClip = root.clip()
            conv.switchTo(root.t3)
            compare(conv.videoClip, null)
            root.stored()
            compare(chats.sentTo, [])
            conv.switchTo(root.t1)
            compare(conv.videoClip.id, "clip-1")
            compare(conv.text, "for test1")
            compare(conv.sendAfterClip, false)
            compare(conv.sentFromBox, [])
        }
        // Another message's clip back in its box while still uploading: the
        // box waits for it (whichever box recorded last), so its upload
        // ends in the box, stored there and not sent by itself.
        function test_a_box_clip_back_while_uploading_waits_in_its_box() {
            conv.chat = root.t1; conv.text = "for test1"; conv.videoClip = root.clip()
            conv.switchTo(root.t3)
            compare(conv.boxWaits, false)
            conv.switchTo(root.t1)
            compare(conv.videoClip.uploading, true)
            compare(conv.boxWaits, true)
            compare(conv.sendAfterClip, false)
            root.stored()
            compare(conv.videoClip.id, "clip-1")
            compare(conv.sentFromBox, [])
            compare(chats.sentTo, [])
        }
        // Back once stored, or failed: nothing to wait for. A first
        // message's, or a clip recorded here meanwhile, still uploading: it
        // waits.
        function test_only_a_clip_still_on_its_way_waits_in_its_box() {
            conv.chat = root.t1; conv.text = "for test1"; conv.videoClip = root.clip()
            conv.switchTo(root.t3)
            root.stored()
            conv.switchTo(root.t1)
            compare(conv.boxWaits, false)
            compare(first.boxWaits({ clip: { uploading: true, error: "failed" } }), false)
            compare(first.boxWaits({ clip: { rendering: true } }), true)
            compare(first.boxWaits({ clipOnly: true, clip: { uploading: true } }), true)
            compare(first.boxWaits(null), false)
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.switchTo(root.t3)
            conv.switchTo(root.t2)
            compare(conv.boxWaits, true)
            compare(conv.sendAfterClip, true)
        }
        // A chat left while its first message waits elsewhere: it never
        // goes (there or anywhere), and its recordings go.
        function test_a_chat_left_gets_nothing_and_its_recordings_go() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.switchTo(root.t1)
            chats.chatLeft(root.t2)
            root.stored()
            compare(chats.sentTo, [])
            compare(conv.sentFromBox, [])
            compare(first.heldFor(root.t2), null)
            compare(renderer.removed, ["/rec/clip1.mp4"])
        }
        // Left while its first message waits in its own box: the wait ends.
        function test_a_chat_left_while_its_box_waits_sends_nothing() {
            conv.adopt(root.t2, "hi test2", root.clip())
            chats.chatLeft(root.t2)
            compare(first.waitingIn, "")
            root.stored()
            compare(conv.sentFromBox, [])
            compare(chats.sentTo, [])
        }
        // Another chat left: nothing of this one's changes.
        function test_another_chat_left_leaves_it_alone() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.switchTo(root.t1)
            chats.chatLeft(root.t3)
            root.stored()
            compare(chats.sentTo, [[root.t2, "clip-1", "<p>hi test2</p>"]])
        }
        // OST quits: a held clip's recordings go, except a first message's
        // you pressed Send on (kept for the next start, TASK-0973); the
        // text stays each chat's draft.
        function test_quitting_removes_held_recordings_but_a_sent_ones() {
            conv.adopt(root.t2, "hi test2", root.clip())
            conv.switchTo(root.t1)
            conv.text = "for test1"; conv.videoClip = root.clip(3)
            conv.switchTo(root.t3)
            first.discardAll()
            compare(first.held, ({}))
            compare(first.waitingIn, "")
            compare(renderer.removed, ["/rec/clip3.mp4"])
            compare(chats.drafts[root.t2].text, "hi test2")
            compare(chats.drafts[root.t1].text, "for test1")
            root.stored()
            compare(chats.sentTo, [])
        }
        // A clip recorded for test3 that finished after you'd opened
        // test1: test3's, stored for it, not sent, back in its box there;
        // test1's box never gets it.
        function test_a_clip_recorded_for_a_chat_you_left_is_its_own() {
            chats.setDraft(root.t3, "draft for test3")
            conv.chat = root.t1; conv.text = "for test1"
            first.holdRecorded(root.t3, { path: "/rec/r.mp4", thumb: "/rec/r.jpg" })
            compare(conv.videoClip, null)
            compare(chats.uploads, [[root.t3, "/rec/r.mp4"]])
            chats.videoClipUploaded("/rec/r.mp4", JSON.stringify({ id: "clip-r", url: "https://ams/clip-r" }))
            compare(chats.sentTo, [])
            conv.switchTo(root.t3)
            compare(conv.videoClip.id, "clip-r")
            compare(conv.text, "draft for test3")
            compare(conv.sentFromBox, [])
        }
        // An edited one: made into one file, then stored for its chat.
        function test_an_edited_clip_recorded_for_a_chat_you_left_is_its_own() {
            conv.chat = root.t1
            first.holdRecorded(root.t3, { spec: { segments: [{ path: "/rec/e.webm" }] }, thumb: "/rec/e.jpg" })
            compare(renderer.renders, ["/rec/e.webm"])
            renderer.clipRendered(JSON.stringify({ source: "/rec/e.webm", path: "/rec/e.mp4", duration: 2000 }))
            compare(chats.uploads, [[root.t3, "/rec/e.mp4"]])
        }
        // Recorded for a chat that holds a clip already: it takes that
        // clip's place (as a new recording replaces a box's), whose
        // recordings go; the held message keeps its text.
        function test_a_clip_recorded_for_a_chat_holding_one_takes_its_place() {
            conv.chat = root.t1; conv.text = "for test1"; conv.videoClip = Object.assign(root.clip(), { uploading: false, id: "clip-1" })
            conv.switchTo(root.t3)
            first.holdRecorded(root.t1, { path: "/rec/r.mp4", thumb: "/rec/r.jpg" })
            compare(renderer.removed, ["/rec/clip1.mp4"])
            compare(first.heldFor(root.t1).clip.path, "/rec/r.mp4")
            compare(first.heldFor(root.t1).html, "<p>for test1</p>")
            // (Read back by the importer: TASK-1020.)
            compare(first.heldFor(root.t1).richExport, true)
        }
        function test_a_removed_clip_waits_for_nothing() {
            conv.adopt(root.t2, "hi test2", root.clip())
            // (ComposeBox's clipRemoved: Conversation drops the box's clip.)
            first.cancel(); conv.videoClip = null
            conv.switchTo(root.t1)
            compare(first.held, ({}))
            root.stored()
            compare(chats.sentTo, [])
        }
    }
}
