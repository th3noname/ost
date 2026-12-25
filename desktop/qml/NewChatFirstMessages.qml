// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

// A new chat's first message (its text, files and clip; NewChat.message()),
// waiting while the chat is made (TASK-0952): bound to what was asked
// (a Teams free person's mri for start_external_chat, the oids for
// create_group_chat) and sent only on ChatBackend's new_chat_answered for
// it, into the chat it made. A refused or failed chat gives it back
// (`givenBack`: the New chat form shows it again), never kept for a later
// chat. (Before, one window-wide value, newGroupMessage, was sent into
// whichever new chat was made next, and kept after a failure: a later Teams
// free chat with someone else got it. Main.qml;
// desktop/tests/tst_new_chat_first_messages.qml.)
QtObject {
    id: root
    // chatBackend: currentChatId, newChatAnswered(asked, id, outcome),
    // oneOnOneChatId(oid), openChatWith(oid, name), selectChat(id, name)
    required property var chats
    // What waits: [{asked, people, topic, message}], one per request, in
    // the order asked (the backend answers each request once).
    property var waiting: []
    // Send `message` (NewChat.message()'s JSON) in the open chat, the one made for it.
    signal send(string message)
    // No chat for `people` (and `topic`): `refused` by Teams, or it failed.
    signal givenBack(var people, string topic, string message, bool refused)

    // Requests for people a waiting one is already for: [{..., start}].
    property var held: []

    // A chat asked for as `asked` (the mri or oids given to the backend),
    // with `message` to send in it once made.
    function ask(asked, people, topic, message) { root.request(asked, people, topic, message, null) }

    // The same, asking the backend with `start()`. One request per `asked`
    // at a time: the backend's answer names only what was asked, so a
    // second for the same people (another topic or message) is asked once
    // the first is answered, and can't take the first's chat when the two
    // are answered out of order (Codex on #849).
    function request(asked, people, topic, message, start) {
        if (!asked) return
        const r = { asked: asked, people: people || [], topic: topic || "", message: message || "", start: start || null }
        if (root.waiting.some(x => x.asked === asked)) { root.held = root.held.concat([r]); return }
        root.waiting = root.waiting.concat([r])
        if (start) start()
    }

    function next(asked) {
        const r = root.held.find(x => x.asked === asked)
        if (!r) return
        root.held = root.held.filter(x => x !== r)
        root.waiting = root.waiting.concat([r])
        const start = r["start"]
        if (start) start()
    }

    // A person whose chat needs no making (`existing`, a chat you have with
    // a Teams free contact or on a personal account; else a work account's
    // 1:1, oid): their chat opened and `message` sent there, or given back
    // when it didn't open (TASK-0954: a person a meeting masks, or not
    // signed in), never sent into the chat that was open.
    function sendInChatWith(oid, name, existing, people, message) {
        const want = existing || (oid ? root.chats.oneOnOneChatId(oid) : "")
        if (want && existing) root.chats.selectChat(existing, name)
        else if (want) root.chats.openChatWith(oid, name)
        // (select_chat switches at once: open now, or refused.)
        if (want && root.chats.currentChatId === want) { if (message) root.send(message); return true }
        if (message) root.givenBack(people || [], "", message, false)
        return false
    }

    property Connections answers: Connections {
        target: root.chats
        function onNewChatAnswered(asked, id, outcome) {
            const w = root.waiting.find(x => x.asked === asked)
            if (!w) return
            root.waiting = root.waiting.filter(x => x !== w)
            if (outcome === "made" && id && root.chats.currentChatId === id) { if (w.message) root.send(w.message) }
            else root.givenBack(w.people, w.topic, w.message, outcome === "refused")
            root.next(asked)
        }
    }
}
