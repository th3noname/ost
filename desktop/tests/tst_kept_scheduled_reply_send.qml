// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A post's kept reply draft (one that couldn't go: TASK-1014) with a quote,
// Urgent and a time a week ahead, taken into the post's reply box when it
// opens, as each of the two boxes does: a posts channel's
// (ChannelPosts.openReply) and a post's thread view (PostThread.reopen).
// Send passes the quote, Urgent and the time on (sendThreadReply's quote,
// setNextImportance, setNextSchedule, both before the reply), so the reply
// waits for its time and nothing goes at once; with the time already passed
// the send check refuses it and the box keeps it all (TASK-1033).
// Offscreen, with the backends' stand-ins (tools/ci/qml-tests.sh): the mock
// ChatBackend records every call; its draftJson gives the kept draft and its
// sendRefusal refuses a time already passed, as the backend's send_refusal.
Item {
    id: root
    width: 1000
    height: 900

    // What ChannelPosts and PostThread read from Main.qml's context.
    Ost.Theme { id: theme }
    Backend { id: backend }
    ChatBackend { id: chatBackend }
    CallBackend { id: callBackend }
    SettingsBackend { id: settingsBackend }
    CalendarBackend { id: calendarBackend }
    FilesBackend { id: filesBackend }
    AppHostBackend { id: appHostBackend }
    // (What the reply boxes read from Main: no Slack keys.)
    QtObject { id: window; property bool slackShortcuts: false }
    // The views read their backends through Backends (round 3c).
    Component.onCompleted: {
        Backends.core = backend; Backends.chat = chatBackend; Backends.call = callBackend
        Backends.settings = settingsBackend; Backends.calendar = calendarBackend
        Backends.files = filesBackend; Backends.appHost = appHostBackend
    }

    readonly property string channel: "19:kept-reply@thread.tacv2"
    readonly property string past: "This message was scheduled for a time in the past."
    readonly property var quote: ({ message_id: "1797900000001", sender_mri: "8:orgid:a", sender_name: "Ay", preview: "the quoted line" })

    // The Conversation's part ChannelPosts asks of its host.
    QtObject {
        id: postsHost
        property var quickReactions: ["like", "heart"]
        property string editingId: ""
        property string chatId: root.channel
        function replyAttached(list, i) { return false }
        function dayLabel(t) { return "" }
        function conversationStamp(t) { return "" }
        function highlight(id) {}
        function menuOpenFor(id) { return false }
        function splitReactions(reactions) { return { main: reactions || [], overflow: [] } }
    }
    function msg(id, text, extra) {
        return Object.assign({ id: id, kind: "message", text: text, html: "<p>" + text + "</p>", sender: "OST Test 3",
                               sender_mri: "8:orgid:other", mine: false, time: "2026-12-20T10:00:00.000Z",
                               reactions: [], files: [] }, extra || {})
    }

    Component {
        id: postsComponent
        Ost.ChannelPosts {
            width: 1000
            height: 900
            host: postsHost
            messages: [root.msg("200", "a post")]
        }
    }
    Component {
        id: threadComponent
        Ost.PostThread {
            width: 900
            height: 800
            channelId: root.channel
            rootId: "100"
        }
    }

    TestCase {
        name: "KeptScheduledReplySend"
        when: windowShown

        property var view: null

        // The kept draft of the reply to `post`, sent for `at`; the send
        // check refuses a time already passed.
        function keep(post, at) {
            const key = root.channel + ";messageid=" + post
            chatBackend.mockReturns = ({
                draftJson: k => k === key ? JSON.stringify({ text: "the kept reply", quote: root.quote, importance: "urgent", scheduleAt: at }) : "",
                sendRefusal: (kind, body, media, quote, schedule) => schedule !== "" && Number(schedule) < Date.now() ? root.past : ""
            })
            chatBackend.mockCalls = []
        }
        function cleanup() {
            if (view) view.destroy()
            view = null
            chatBackend.mockReturns = ({})
            chatBackend.mockCalls = []
        }
        function calls(name) { return chatBackend.mockCalls.filter(c => c[0] === name) }
        function indexOf(name, arg) { return chatBackend.mockCalls.findIndex(c => c[0] === name && c[1] === arg) }

        // The box took the kept draft whole.
        function took(box, at) {
            verify(box, "the reply box")
            compare(box.plainText(), "the kept reply")
            compare(box.quote, root.quote)
            compare(box.importance, "urgent")
            compare(box.scheduleAt, at)
        }
        // Send gave the reply its quote, Urgent and time, before it, and
        // cleared them after: it waits for its time.
        function wentScheduled(post, at, html) {
            const sent = calls("sendThreadReply")
            compare(sent.length, 1, "one reply")
            compare(sent[0][1], root.channel)
            compare(sent[0][2], post)
            compare(sent[0][3], html)
            compare(JSON.parse(sent[0][5]), root.quote)
            compare(sent[0][6], false)
            const r = indexOf("sendThreadReply", root.channel)
            const s = indexOf("setNextSchedule", String(Math.round(at)))
            const u = indexOf("setNextImportance", "urgent")
            verify(s >= 0 && s < r, "its time set before the reply: " + JSON.stringify(chatBackend.mockCalls))
            verify(u >= 0 && u < r, "Urgent set before the reply")
            verify(indexOf("setNextSchedule", "") > r, "the time cleared after it")
            // Nothing else went: no files message, no clip.
            compare(calls("sendThreadFilesHtml").length, 0)
            compare(calls("sendThreadClip").length, 0)
        }
        // Refused before anything went; the box keeps it all, with why.
        function refusedAndKept(box, at) {
            compare(calls("sendThreadReply").length, 0)
            compare(calls("setNextSchedule").length, 0)
            compare(calls("setNextImportance").length, 0)
            took(box, at)
            compare(box.bannerText, root.past)
        }

        function test_a_posts_channel_reply_box_sends_the_kept_reply_at_its_time() {
            const at = Date.now() + 7 * 864e5
            keep("200", at)
            view = postsComponent.createObject(root)
            const box = view.openReplyForTest("200")
            took(box, at)
            const html = box.formattedText()
            box.submit()
            wentScheduled("200", at, html)
            // (A scheduled reply leaves its box open, as Teams.)
            compare(view.replyBoxForTest("200"), box)
        }
        function test_a_posts_channel_reply_box_refuses_a_passed_time_and_keeps_it() {
            const at = Date.now() - 60000
            keep("200", at)
            view = postsComponent.createObject(root)
            const box = view.openReplyForTest("200")
            took(box, at)
            box.submit()
            refusedAndKept(box, at)
            compare(view.replyBoxForTest("200"), box)
        }
        function test_a_threads_reply_box_sends_the_kept_reply_at_its_time() {
            const at = Date.now() + 7 * 864e5
            keep("100", at)
            view = threadComponent.createObject(root)
            const box = view.composeForTest()
            took(box, at)
            const html = box.formattedText()
            box.submit()
            wentScheduled("100", at, html)
        }
        function test_a_threads_reply_box_refuses_a_passed_time_and_keeps_it() {
            const at = Date.now() - 60000
            keep("100", at)
            view = threadComponent.createObject(root)
            const box = view.composeForTest()
            took(box, at)
            box.submit()
            refusedAndKept(box, at)
        }
    }
}
