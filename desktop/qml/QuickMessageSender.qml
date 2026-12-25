// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

// A profile or hover card's quick message (TASK-0951): sent to that person
// only (ChatBackend::send_quick_message: their 1:1 chat, made if there's
// none), whatever chat is open or opens next. Their chat is opened to show
// it, as before. A send that fails gives the text back (`failed`): the card
// shows it again with an error, never dropped, never sent elsewhere.
// (Before, when their chat wasn't the open one, the text waited in a
// window-wide value and was sent into whichever chat opened next: a refused
// or slow open sent it to someone else. Main.qml;
// desktop/tests/tst_quick_message_sender.qml.)
QtObject {
    id: root
    // chatBackend: sendQuickMessage(target, text), openChatWith(oid, name),
    // quickMessageDone(target, text, ok): each send's own answer
    required property var chats
    // Your own MRI: a quick message to yourself goes to your notes chat.
    property string me: ""
    // The sends waiting for their answers: [{mri, name, text}], in order.
    property var sending: []
    // The ones that didn't send, kept until sent again or deleted (each
    // shown in its person's profile card): [{key, mri, name, text}]. (Named
    // by `key`: a card's Repeater hands back a copy, never the same object.)
    property var unsent: []
    property int lastKey: 0
    signal failed(string mri, string name, string text)
    // One refused before it went (too large, 0.6.2): kept as unsent, with
    // why (Teams' words), instead of advice about the connection.
    signal refused(string mri, string name, string text, string why)

    // `stay`: send without opening their chat (the title bar's "/chat
    // <person>", which never opened it, TASK-1012); kept with the message,
    // so a retry does the same.
    function send(mri, name, text, stay) {
        const t = String(text || "").trim()
        if (!mri || !t) return
        const s = { mri: mri, name: name, text: t, stay: !!stay }
        // (The backend's check, the one its quick send makes.)
        const why = root.chats.sendRefusal ? root.chats.sendRefusal("message", t, "[]", "", "", "") : ""
        if (why) { root.keep(s); root.refused(mri, name, t, why); return }
        // (Shown in their chat, as the card did; the message itself goes by
        // person, so an open that's refused or slow can't redirect it.
        // Yourself: your notes chat, where it goes.)
        if (!s.stay) {
            if (root.isMe(mri)) { if (root.chats.currentChatId !== "48:notes") root.chats.selectChat("48:notes", name) }
            else if (String(mri).startsWith("8:orgid:")) root.chats.openChatWith(String(mri).slice(8), name)
        }
        root.sending = root.sending.concat([s])
        root.chats.sendQuickMessage(mri, t)
    }

    function isMe(mri) {
        const bare = m => String(m || "").toLowerCase().replace(/^8:orgid:/, "")
        return !!root.me && bare(mri) === bare(root.me)
    }
    // `mri`'s messages that didn't send, oldest first.
    function unsentFor(mri) { return root.unsent.filter(u => u.mri === mri) }
    // Send one that didn't send again (it's kept again if it fails again).
    function retry(u) { root.drop(u); root.send(u.mri, u.name, u.text, u.stay) }
    // Keep one that didn't send (in its person's card).
    function keep(s) {
        root.lastKey += 1
        root.unsent = root.unsent.concat([Object.assign({ key: root.lastKey }, s)])
    }
    // Delete one that didn't send.
    function drop(u) { root.unsent = root.unsent.filter(x => x.key !== u.key) }

    // (Only this send's answer: another send, a second card message or the
    // Calls app's, answers for itself.)
    property Connections answers: Connections {
        target: root.chats
        function onQuickMessageDone(target, text, ok) {
            const s = root.sending.find(x => x.mri === target && x.text === text)
            if (!s) return
            root.sending = root.sending.filter(x => x !== s)
            if (ok) return
            root.keep(s)
            root.failed(s.mri, s.name, s.text)
        }
    }
}
