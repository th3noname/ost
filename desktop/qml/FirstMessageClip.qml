// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

// A new chat's first message with a recorded clip (TASK-0953): it waits in
// its chat's compose box until the clip is stored, then goes from that box.
// Leave that chat meanwhile and the message is held for it, as its box held
// it when you left (clip, text, pictures, quote, delivery option and
// schedule; the box lets go of the clip). Each chat's is its own: several
// can wait at once, and each goes to its own chat whichever is stored first.
// Stored, exactly that message is sent into its chat by
// ChatBackend::send_with_clip_to; nothing is read from the draft. Its chat's
// draft (this message, saved when you left) is cleared then only if it's
// still that one: a draft that came from another device meanwhile stays,
// and isn't sent. Back in its chat before then, the held message is back in
// the box (ahead of a newer draft from another device) and goes from there.
// If the send is refused, as its box's Send would refuse it (a schedule in
// the past, too large), or the clip can't be stored, it stays held and is
// back in the box when you return. The chat you moved to is never sent to
// and its draft never touched. It's the account's that held it: signed out,
// or signed in as another account, it isn't stored or sent, and another
// account opening that chat doesn't get it. (Before, the clip was sent when
// stored from whichever chat's box was open: that chat's own unsent draft
// went with someone else's clip. Conversation.qml; tst_first_message_clip.qml.)
QtObject {
    id: root
    // chatBackend: videoClipUpload(chat, path, thumb), sendWithClipTo(chat,
    // clipJson, html, mediaJson, optionsJson), keepDraftOptions(chat,
    // optionsJson), draftJson(chat), setDraft(chat, text),
    // videoClipUploaded(path, json), chatLeft(chat)
    required property var chats
    // backend: clipRendered(json), renderClip(specJson),
    // removeRecorderFile(path), signedIn, userMri (the account a message is
    // held for)
    required property var renderer
    // The chat whose first message waits in its box for the clip ("" none).
    property string waitingIn: ""
    // Messages held for their chats while you're elsewhere, by chat id:
    // {send (a first message, sent once its clip is stored), clip, html,
    // media, quote, importance, scheduleAt, draft (its chat's draft as saved
    // when you left, draftJson's form), account (userMri)}.
    property var held: ({})

    // A first message with a clip waits in `chat`'s box.
    function started(chat) { root.waitingIn = chat || "" }
    // Nothing waits any more (the clip was removed from the box).
    function cancel() { root.waitingIn = "" }
    // The box's clip was stored in `chat`: true when it's the first
    // message's, to send from the box now.
    function storedIn(chat) {
        if (!root.waitingIn || root.waitingIn !== chat) return false
        root.waitingIn = ""
        return true
    }
    function heldFor(chat) { return root.held[chat] || null }
    // The account now: true when it's `account`, signed in.
    function signedInAs(account) { return !!root.renderer.signedIn && String(root.renderer.userMri || "") === account }
    function hold(chat, message) {
        const h = Object.assign({}, root.held)
        if (message) h[chat] = message
        else delete h[chat]
        root.held = h
    }
    // Leaving `chat` (its draft just saved) with `box` (a ComposeBox:
    // videoClip, formattedText(), mediaInUse(), importance, scheduleAt) and
    // its `quote`: true when its box's clip is held for it (the box lets go
    // of the clip). Any clip in the box stays its chat's, never the next
    // chat's box: one back there after its send was refused or its upload
    // failed, too. Only a first message waiting for its clip (`send`) goes
    // by itself once stored; any other is back in its box when you return.
    function leaving(chat, box, quote) {
        const clip = box.videoClip
        if (!chat || !clip) return false
        const send = root.waitingIn === chat
        // (Its quote, delivery option and schedule in its chat's draft too,
        // before the draft is noted: after a restart they come back with
        // its text, TASK-0978.)
        if (quote || box.importance || box.scheduleAt > 0)
            root.chats.keepDraftOptions(chat, JSON.stringify({ quote: quote || null, importance: box.importance || "", scheduleAt: box.scheduleAt > 0 ? box.scheduleAt : 0 }))
        root.hold(chat, {
            send: send,
            // (RichText's export, as the box sends it: TASK-1020.)
            clip: clip, html: box.formattedText(), richExport: true, media: box.mediaInUse(),
            quote: quote || null, importance: box.importance || "", scheduleAt: box.scheduleAt || 0,
            draft: root.chats.draftJson(chat) || "", account: String(root.renderer.userMri || "")
        })
        if (send) root.waitingIn = ""
        return true
    }
    // Back in `chat`: its held message for the box (null for none), with
    // `draftKept` when its chat's draft is still the one saved when you left
    // (the box loaded this same message: put it in its place), else a newer
    // one from another device is in the box (put it ahead of that). A clip
    // still being stored waits to be sent from the box again (waitingIn).
    function arriving(chat) {
        const m = root.heldFor(chat)
        if (!m) return null
        root.hold(chat, null)
        // (Another account's: never in this one's box; its recordings go.)
        if (String(root.renderer.userMri || "") !== m.account) { root.removeRecordings(m.clip); return null }
        const c = m.clip
        if (m.send && !c.error && (c.uploading || c.rendering)) root.waitingIn = chat
        return Object.assign({}, m, { draftKept: (root.chats.draftJson(chat) || "") === m.draft })
    }
    // A held message back in its box (`m`, from arriving): whether the box
    // waits for its clip (ClipBoxes.clipWaitingFor), so the clip's render
    // or upload, no longer held, finishes in the box: while it's still
    // rendering or uploading, sent by itself or not, whichever box last
    // recorded.
    function boxWaits(m) { return !!m && !!m.clip && !m.clip.error && (!!m.clip.uploading || !!m.clip.rendering) }

    // A clip's own recordings (its file, or an edited clip's parts).
    function removeRecordings(c) {
        if (!c) return
        if (c.path) root.renderer.removeRecorderFile(c.path)
        if (c.spec && c.spec.segments) for (const sg of c.spec.segments) root.renderer.removeRecorderFile(sg.path)
    }
    // `chat`'s held message gone, with its recordings (its chat left,
    // another account's, OST quitting).
    function drop(chat) {
        const m = root.heldFor(chat)
        if (!m) return
        root.hold(chat, null)
        root.removeRecordings(m.clip)
    }
    // OST quits (its box's text already saved as its draft): the held
    // clips' recordings go, except a first message's you pressed Send on
    // (its recording stays for the next start: TASK-0973); their text
    // stays in their chats' drafts.
    function discardAll() {
        for (const chat in root.held) if (!root.held[chat].send) root.removeRecordings(root.held[chat].clip)
        root.held = ({})
        root.waitingIn = ""
    }
    // A clip recorded for `chat` finished after you'd moved to another
    // chat (a toast opens one over the recorder): it's that chat's, held
    // for its box there and stored for it, never in this chat's box
    // (in place of one held there already, as the box's would be).
    function holdRecorded(chat, clip) {
        if (!chat || !clip) return
        const c = Object.assign({}, clip, { uploading: true, id: "", url: "", rendering: !!clip.spec })
        const m = root.heldFor(chat)
        if (m) root.removeRecordings(m.clip)
        root.hold(chat, m ? Object.assign({}, m, { clip: c })
                          : { send: false, clipOnly: true, clip: c, account: String(root.renderer.userMri || "") })
        if (c.rendering) root.renderer.renderClip(JSON.stringify(c.spec))
        else root.chats.videoClipUpload(root.storedFor(chat), c.path, c.thumb)
    }
    // What a held clip is stored for: its chat, or for a thread's message
    // (held as "<channel>;messageid=<post>", as its draft) the channel, as
    // ClipBoxes stores a thread pane's (clipChat): its AMS read permission
    // is the conversation's, never the reply chain's.
    function storedFor(chat) { return String(chat).split(";messageid=")[0] }

    function failed(chat, error) {
        const m = root.heldFor(chat)
        root.hold(chat, Object.assign({}, m, { clip: Object.assign({}, m.clip, { uploading: false, rendering: false, error: error }) }))
    }
    function sendHeld(chat, r) {
        const m = root.heldFor(chat)
        const c = Object.assign({}, m.clip, { uploading: false, id: r.id, url: r.url })
        const options = { quote: m.quote, importance: m.importance, scheduleAt: m.scheduleAt }
        // (Only as the account that held it.)
        const sent = root.signedInAs(m.account) && root.chats.sendWithClipTo(chat, JSON.stringify({ id: c.id, url: c.url, duration: c.duration, width: c.width, height: c.height, path: c.path || "", thumb: c.thumb || "" }), m.html, JSON.stringify(m.media), JSON.stringify(options))
        // (Refused: held, its clip stored, for its box.)
        if (!sent) { root.hold(chat, Object.assign({}, m, { clip: c })); return }
        root.hold(chat, null)
        // (This message's own draft goes; a newer one from elsewhere stays.)
        if ((root.chats.draftJson(chat) || "") === m.draft) root.chats.setDraft(chat, "")
    }
    // The chat whose held clip is `test(clip)`'s ("" none).
    function chatOf(test) {
        for (const chat in root.held)
            if (test(root.held[chat].clip)) return chat
        return ""
    }

    property Connections uploads: Connections {
        target: root.chats
        // (Left: what waited to go there goes with it, never elsewhere.)
        function onChatLeft(chat) {
            root.drop(chat)
            if (root.waitingIn === chat) root.waitingIn = ""
        }
        function onVideoClipUploaded(path, json) {
            const chat = root.chatOf(c => !c.rendering && c.path === path)
            if (!chat) return
            const r = JSON.parse(json)
            if (r.error) root.failed(chat, r.error)
            else if (root.heldFor(chat).send) root.sendHeld(chat, r)
            // (Not one to send by itself: stored, for its box.)
            else root.hold(chat, Object.assign({}, root.heldFor(chat), { clip: Object.assign({}, root.heldFor(chat).clip, { uploading: false, id: r.id, url: r.url }) }))
        }
    }
    property Connections renders: Connections {
        target: root.renderer
        function onClipRendered(json) {
            const r = JSON.parse(json)
            const first = c => c.spec && c.spec.segments && c.spec.segments.length ? String(c.spec.segments[0].path) : ""
            const chat = root.chatOf(c => c.rendering && (!r.source || first(c) === r.source))
            if (!chat) return
            const c = root.heldFor(chat).clip
            if (r.error) { root.failed(chat, r.error); return }
            // (Stored only by the account that held it.)
            if (!root.signedInAs(root.heldFor(chat).account)) { root.failed(chat, "signed out"); return }
            // (The parts' recordings are no longer needed.)
            for (const sg of c.spec.segments) root.renderer.removeRecorderFile(sg.path)
            root.hold(chat, Object.assign({}, root.heldFor(chat), { clip: Object.assign({}, c, { rendering: false, path: r.path, duration: r.duration }) }))
            // (Stored for its own chat.)
            root.chats.videoClipUpload(root.storedFor(chat), r.path, c.thumb)
        }
    }
}
