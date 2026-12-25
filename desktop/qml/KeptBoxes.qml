// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick

// What a compose box holds besides its draft, kept for each chat while
// another is open, back when you return to it (TASK-0978): its files from
// this device with their name-taken answers, whether it has cloud files
// (CloudAttach.kept holds those), and an app's card picked there (`card`,
// TASK-0956: box_card.mjs). Only while OST runs, and only for the
// account signed in as they were left: signing out (sign_out clears your
// name), another account signed in here, and a chat you leave or delete
// take theirs with them (`forgotten`, "" for all), so nothing of one
// account's or chat's shows up elsewhere. A session that ends (its sign-in
// asked again) keeps them until it's known who signs in: still the same
// person, whose files would otherwise be gone without a word.
// A chat's key is its draft's (a thread's is "{channel};messageid={post}").
// - chats: chatLeft(chat), chatRemoved(chat) (deleted for you).
// - session: userMri, userName.
QtObject {
    id: kb
    required property var chats
    required property var session
    readonly property string account: kb.session ? kb.session.userMri : ""
    readonly property string userName: kb.session ? kb.session.userName : ""
    property string keptName: ""
    property bool signedOut: false
    property var boxes: ({})
    property string keptAccount: ""
    signal forgotten(string chat)
    /// `chat` was deleted for you, or left: a box open on it (or one of
    /// its threads) drops what it holds before it's left, so nothing is
    /// kept.
    signal removed(string chat)

    /// (Left as you sign out: not kept, for no account.)
    function keep(chat, k) {
        if (signedOut) { kb.forgotten(chat); return }
        const all = Object.assign({}, boxes); all[chat] = k; boxes = all
    }
    /// `chat`'s, taken out (null when none).
    function take(chat) {
        const k = boxes[chat]
        if (!k) return null
        const all = Object.assign({}, boxes); delete all[chat]; boxes = all
        return k
    }
    function belongs(key, chat) { return key === chat || key.startsWith(chat + ";messageid=") }
    /// `chat`'s and its threads', gone.
    function forget(chat) {
        const all = {}
        for (const key in boxes) if (!kb.belongs(key, chat)) all[key] = boxes[key]
        boxes = all
        kb.forgotten(chat)
    }
    function forgetAll() { boxes = ({}); kb.forgotten("") }
    onUserNameChanged: {
        if (userName) { keptName = userName; signedOut = false }
        else if (keptName) { keptName = ""; signedOut = true; forgetAll() }
    }
    onAccountChanged: {
        if (account && keptAccount && account !== keptAccount) forgetAll()
        if (account) keptAccount = account
    }
    Component.onCompleted: { keptAccount = account; keptName = userName }
    property Connections left: Connections {
        target: kb.chats
        function onChatLeft(chat) { kb.removed(chat); kb.forget(chat) }
        function onChatRemoved(chat) { kb.removed(chat); kb.forget(chat) }
    }
}
