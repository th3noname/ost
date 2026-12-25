// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

// What a chat's compose box sends at Send (Conversation.sendCompose; a
// thread's reply is ComposeBox.sendAsReply's), and the backend's check
// before any of it goes (0.6.2): `go(box)` asks ChatBackend::send_refusal
// for the very message it would send, down the very path, and on a refusal
// sends and stages nothing, so the box keeps it all (text, pictures, files,
// quote, delivery option, schedule) and its autosaved draft with it. (Before,
// the box set its options going and cleared, and a send path that then
// refused, too large or scheduled in the past, lost the message.)
// desktop/tests/tst_compose_send.qml.
QtObject {
    id: root
    // chatBackend: sendRefusal, setNext*, setReplyQuoteFromBox and the send
    // invokables.
    required property var chats
    // A plain-text message: Conversation's `send`, which its owner sends
    // (sendMessage; the new chat form's first message).
    signal sendText(string text)

    /// Formatting in the box's HTML: it goes as Teams HTML (sendRich);
    /// plain text as before (sendText). A picture counts: one the box's
    /// list of them doesn't name goes to the check as HTML, which refuses
    /// it, never as plain text with U+FFFC in its place (0.6.5's live
    /// check).
    readonly property var formattedHtml: /<(b|i|u|s|ul|ol|h[123]|hr|blockquote|pre|code|span|a|table|img)[ >]|margin-left/

    /// The box (`box`: Conversation.composeState) as it goes: down which
    /// way (`path`), and what the backend's check measures (`kind`, `body`,
    /// `media`, `quote`, `scheduleAt`).
    function plan(box) {
        const media = box.media || []
        const text = String(box.text || "").trim().length > 0
        // A set schedule is carried on every path, never turned into "now"
        // here: one a path can't take is refused in go() before anything
        // goes (files without a clip, a chat's own window: 0.6.4 sent
        // those at once, without a word).
        const scheduleAt = box.scheduleAt > 0 ? box.scheduleAt : 0
        if (box.popout)
            // (Its quote goes with it, measured and checked as the main
            // window's: one that can't be read is refused, never dropped.)
            return { path: "window", kind: "window", body: text || media.length > 0 ? box.formatted : "", media: media, quote: box.quoting || null, scheduleAt: scheduleAt }
        const p = (path, kind, body, m) => ({ path: path, kind: kind, body: body, media: m, quote: box.quoting || null, scheduleAt: scheduleAt, clip: null })
        // (Its card counts: the clip's message is its card, then the text.)
        // With a clip or pictures, the text goes in RichText's export as
        // without them: Qt's own HTML has no code blocks, quotes or inline
        // code (the box keeps them as its own properties), so they went as
        // plain lines and a white span (TASK-1020). The export writes the
        // pictures in their places, at their sizes.
        if (box.clip) return Object.assign(p("clip", "html", box.formatted, media), { clip: box.clip })
        if (box.hasFiles) return p(root.filesAsHtml(box, text) ? "filesHtml" : "files", "html", box.formatted, media)
        // Picked emoticons, GIFs and stickers go in Teams' own form.
        if (media.length > 0) return p("rich", "rich", box.formatted, media)
        // A Loop component goes as Teams' HTML (the text, then the
        // FluidEmbedCard span), even with no text.
        if (box.loop || box.appCardFromApp) return p("rich", "rich", text ? box.formatted : "", [])
        if (!text) return p("", "html", "", [])
        return root.formattedHtml.test(box.formatted) ? p("rich", "rich", box.formatted, []) : p("message", "message", box.text, [])
    }

    /// Whether a box's files go with its HTML (`text`: it has text): its
    /// formatting or mentions, pictures (emoticons, GIFs, stickers, pasted
    /// pictures: uploaded first) or a quote, which the plain-text files
    /// send can't carry (0.6.4 dropped them).
    function filesAsHtml(box, text) {
        return !!box.quoting || (box.media || []).length > 0 || (text && root.formattedHtml.test(box.formatted))
    }

    /// Whether a new channel post's fields (`p`: Conversation.postKept)
    /// hold any the writer set: a subject, headline, banner, reply setting
    /// or other channels (the backend's post_set).
    function postFieldsSet(p) {
        if (!p) return false
        const set = k => String(p[k] || "").trim().length > 0
        return set("subject") || set("title") || set("theme") || set("image") || set("replyPermission") || (p.crossPost || []).length > 0
    }
    /// Files can't carry a post's fields yet, nor a clip's message while
    /// files are attached (the box gives a post's fields only without
    /// files; a clip alone goes with them): said at Send, before anything
    /// goes, so a post doesn't go without them unannounced (0.6.4); the box
    /// keeps it all.
    readonly property string filesWithPost: qsTr("Files can't go with a post's subject, headline, banner or reply setting yet. Remove the files or clear those, then send.")
    /// A scheduled message can't carry files yet (a clip's message carries
    /// none: it keeps its time, and the box keeps the files), and a chat's
    /// own window can't schedule (its sends take no schedule): said at
    /// Send, before anything goes; the box keeps it all (0.6.4: sent at
    /// once, without a word).
    readonly property string filesWithSchedule: qsTr("Files can't go with a scheduled message yet. Remove the files or the schedule, then send.")
    /// An app's own card (a poll) can't go with files yet: the files
    /// message can't carry it (0.6.4 showed it and dropped it).
    readonly property string filesWithAppCard: qsTr("An app's card can't go with files yet. Remove the files or the card, then send.")
    /// A Threads channel's new message with a subject (`post`: the box's
    /// {threads, subject}) and files: the files message can't carry the
    /// subject (TASK-1079; a clip's message does), so Send says so before
    /// anything goes and the box keeps it all.
    readonly property string filesWithSubject: qsTr("Files can't go with a subject yet. Remove the files or the subject, then send.")
    function threadsSubject(post) { try { const o = JSON.parse(post || "{}"); return !!o.threads && String(o.subject || "").trim().length > 0 } catch (e) { return false } }
    readonly property string pictureLost: qsTr("A picture in this message can't be sent. Remove it and add it again.")
    readonly property string windowSchedule: qsTr("A chat in its own window can't schedule messages yet. Send it from the main window, or clear the schedule.")
    /// A post for other channels too can't be scheduled, as in Teams 26334
    /// (no schedule once other channels are picked; a scheduled post would
    /// reach this channel alone): said at Send, the box keeps it all, a
    /// kept draft from 0.6.4 that has both included (TASK-1079).
    readonly property string channelsSchedule: qsTr("A post for other channels can't be scheduled. Post it now, or remove the other channels.")
    function otherChannels(p) { return !!p && (p.crossPost || []).length > 0 }

    /// Why the backend would refuse `p` (Teams' words), or "".
    function refusal(p) {
        return root.chats.sendRefusal(p.kind, p.body || "", JSON.stringify(p.media || []), p.quote ? JSON.stringify(p.quote) : "", p.scheduleAt > 0 ? String(Math.round(p.scheduleAt)) : "", p.clip ? JSON.stringify(p.clip) : "")
    }

    /// A message kept in its box (refused at Send): its quote, delivery
    /// option and schedule (`box`: Conversation.composeState) kept in its
    /// chat's draft (`chat`, saved first), so switching chats or a restart
    /// doesn't lose them: a lost schedule would send it at once
    /// (TASK-0978). "" when kept, or it set none; else what the box says,
    /// for a schedule the draft can't keep.
    function keepOptions(chat, box) {
        if (!chat || box.popout) return ""
        const quote = box.quoting || null
        const importance = box.importance || ""
        const scheduleAt = box.scheduleAt > 0 ? box.scheduleAt : 0
        // (A channel post's composer fields, TASK-1024.)
        const post = box.postKept || null
        if (!quote && !importance && !scheduleAt && !post) return ""
        if (root.chats.keepDraftOptions(chat, JSON.stringify({ quote: quote, importance: importance, scheduleAt: scheduleAt, post: post }))) return ""
        return scheduleAt ? qsTr("Its scheduled time stays only while this chat is open.") : ""
    }

    /// Send from `box` ({current(), sent(path)}): emptied (`sent`) only once
    /// its message went, told which way it went (plan's `path`: a clip's
    /// message carries no files, so the box keeps them); refused, it keeps
    /// everything, its autosaved draft too. "" when it went, else why.
    function sendFrom(box) {
        const st = box.current()
        const why = root.go(st)
        if (!why) box.sent(root.plan(st).path)
        return why
    }

    /// Send the box's message (`box`: its state) unless the backend
    /// refuses it: "" when it went, else why (nothing sent or staged).
    function go(box) {
        // A picture the box shows that lost its picture (Conversation's
        // composeState, ComposeBox.picturesLost): nothing goes.
        if (box.picturesLost) return root.pictureLost
        if (box.hasFiles && root.postFieldsSet(box.postKept)) return root.filesWithPost
        if (box.popout && box.scheduleAt > 0) return root.windowSchedule
        if (box.hasFiles && !box.clip && box.scheduleAt > 0) return root.filesWithSchedule
        if (box.hasFiles && !box.clip && box.appCardFromApp && box.appCard) return root.filesWithAppCard
        if (box.hasFiles && !box.clip && root.threadsSubject(box.post)) return root.filesWithSubject
        if (box.scheduleAt > 0 && root.otherChannels(box.postKept)) return root.channelsSchedule
        const p = root.plan(box)
        const why = root.refusal(p)
        if (why) return why
        const c = root.chats
        // The first link's preview goes with the message (Teams'
        // properties.links), shown or removed.
        c.setNextUrlPreview(box.preview || "")
        c.setNextAppCard(box.appCard || "")
        c.setNextLoop(box.loopJson || "")
        if (p.path === "window") {
            // A chat window sends to its own chat, with its delivery option
            // (taken by the window's send).
            c.setNextImportance(box.importance || "")
            if (box.hasFiles) {
                // (Its formatting, mentions, pictures and quote go too.)
                if (root.filesAsHtml(box, String(box.text || "").trim().length > 0))
                    c.sendChatWindowFilesHtml(box.chatId, box.fileLines, p.body, JSON.stringify(p.media), box.quoting ? JSON.stringify(box.quoting) : "")
                else c.sendChatWindowFiles(box.chatId, box.fileLines, box.text)
                // (The file message can't carry it: a Loop component in
                // the box goes after the files, on its own.)
                if (box.loopJson) c.sendChatWindowMessage(box.chatId, "", "[]", "")
            } else if (p.body || box.loop || box.appCardFromApp) {
                // (A Loop component or an app's card goes even with no
                // text, as Teams'; 0.6.4 sent nothing for a card alone.)
                c.sendChatWindowMessage(box.chatId, p.body, JSON.stringify(p.media), box.quoting ? JSON.stringify(box.quoting) : "")
            }
            root.clearNext()
            return ""
        }
        c.setReplyQuoteFromBox(box.quoting ? JSON.stringify(box.quoting) : "")
        c.setNextImportance(box.importance || "")
        // A scheduled message goes to Teams' drafts instead (files with one
        // were refused above; a clip's message keeps it).
        c.setNextSchedule(p.scheduleAt > 0 ? String(Math.round(p.scheduleAt)) : "")
        // A new channel post: Teams' subject, headline and banner colour.
        c.setNextPost(box.post || "")
        if (p.path === "clip") {
            // (Refused at its send after all, its time passed since the
            // check: nothing went, and the box keeps it.)
            if (!c.sendWithClip(JSON.stringify(box.clip), p.body, JSON.stringify(p.media))) {
                root.clearNext()
                return root.refusal(p) || qsTr("This message was scheduled for a time in the past.")
            }
        } else if (p.path === "filesHtml" || p.path === "files") {
            // Formatted text (or a mention) goes with the files as Teams
            // HTML, as without files.
            if (p.path === "filesHtml") c.sendFilesHtml(box.fileLines, p.body, JSON.stringify(p.media))
            else c.sendFiles(box.fileLines, box.text)
            // (The file message can't carry it: a Loop component in the
            // box goes after the files, on its own.)
            if (box.loopJson) c.sendRich("")
        } else if (p.path === "rich") {
            if (p.media.length > 0) c.sendRichMedia(p.body, JSON.stringify(p.media))
            else c.sendRich(p.body)
        } else if (p.path === "message") {
            root.sendText(p.body)
        }
        root.clearNext()
        return ""
    }
    /// What go() set for its message and the send didn't take (a files
    /// message takes no link preview, app card, Loop component, schedule
    /// or post fields, a Threads subject among them; a send refused at
    /// its send takes nothing): cleared, so no later send takes it, in
    /// this chat or another (0.6.4: a smart reply took a pop-out's).
    function clearNext() {
        const c = root.chats
        c.setNextUrlPreview("")
        c.setNextAppCard("")
        c.setNextLoop("")
        c.setReplyQuoteFromBox("")
        c.setNextImportance("")
        c.setNextSchedule("")
        c.setNextPost("")
    }
}
