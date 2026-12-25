// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import "call_after_open.js" as CallAfterOpen

// Call someone in their chat (TASK-0946): Call back on a toast or a missed
// call, Call on a person, Activity's Call back, a profile or hover card's
// Call, the Calls app's Call, the harness's rc call. Placed at once when
// that chat is already the open one, else right after the switch to it; a
// chat still to be made only on the backend's answer for that person
// (new_chat_answered). Never in a different chat, nothing waits for a later
// switch, and a call that can't be placed says so (`failed`), never
// silently nothing (Main.qml; desktop/tests/tst_call_in_one_on_one.qml).
QtObject {
    id: root
    // chatBackend: oneOnOneChatId(oid), currentChatId, openChatWith(oid, name),
    // selectChat(id, name), startExternalChat(mri, name), newChatAnswered
    required property var chats
    // callBackend: startCall(), startVideoCall()
    required property var calls
    // A call waiting for a chat still to be made: {mri, at, video, name}.
    property var pending: null
    // The call for `name` couldn't be placed: no chat with them opened (not
    // signed in, the open refused or failed, Teams refused the new chat, or
    // the user moved on first).
    signal failed(string name)

    function place(video) {
        if (video) root.calls.startVideoCall()
        else root.calls.startCall()
    }

    // Call someone (a work account's object id) in your 1:1 chat with them.
    function call(oid, name, video) {
        if (!oid) return
        root.pending = null
        const r = CallAfterOpen.request(root.chats.oneOnOneChatId(oid), root.chats.currentChatId, Date.now())
        if (r.now) { root.place(video); return }
        if (!r.pending) { root.failed(name); return }
        // (select_chat switches synchronously: open now, or refused.)
        root.chats.openChatWith(oid, name)
        if (CallAfterOpen.opened(r.pending, root.chats.currentChatId)) root.place(video)
        else root.failed(name)
    }

    // Call in the chat `id` (a call row's or a card's existing chat).
    function callChat(id, name, video) {
        if (!id) return
        root.pending = null
        root.chats.selectChat(id, name)
        if (root.chats.currentChatId === id) root.place(video)
        else root.failed(name)
    }

    // Call someone (`mri`) whose chat is still to be made (a Teams free
    // contact, or anyone on a personal account): placed on the answer for
    // them, once their chat is made and open.
    function callNewChat(mri, name, video) {
        const r = CallAfterOpen.requestNew(mri, Date.now())
        if (!r.pending) return
        root.pending = Object.assign(r.pending, { video: !!video, name: name })
        root.chats.startExternalChat(mri, name)
    }

    function drop() { root.pending = null }

    property Connections answers: Connections {
        target: root.chats
        function onNewChatAnswered(asked, id, outcome) {
            const verdict = CallAfterOpen.answered(root.pending, asked, id, outcome, root.chats.currentChatId, Date.now())
            if (!verdict) return
            const p = root.pending
            root.pending = null
            if (verdict === "place") root.place(p.video)
            else root.failed(p.name)
        }
    }
}
