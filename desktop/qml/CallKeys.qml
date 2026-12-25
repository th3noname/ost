// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop

// Teams' call keys, by the id they share with the desktop's global
// shortcuts (TASK-0620, src/calling/global_shortcuts.rs CALL_KEYS): what
// each does, whether it came from OST's own shortcut (Main.qml) or from the
// desktop while another app has the keyboard (CallBackend.globalShortcut).
// - accept-audio (Ctrl+Shift+S): a call ringing in is answered with audio.
// - accept-video (Ctrl+Shift+A): with video, where the caller offered it
//   and the call's toast allows it; else with audio.
// - decline (Ctrl+Shift+D): a call ringing in is declined.
// - sharing-toolbar (Ctrl+Shift+Space): while sharing, the sharing
//   toolbar takes the keyboard.
// - join-from-toast (Ctrl+Shift+J), chat-from-toast (Ctrl+Shift+R): the
//   newest "meeting started" card's Join or Message; the in-app card, else
//   one the system shows (GNOME, or without in-app banners), whose chat
//   opens in Chat.
// Nothing happens when there's nothing to act on. A key the desktop also
// hands to OST's own shortcut runs once: a repeat of the same key within
// 400 ms is dropped.
QtObject {
    id: keys
    /// The in-app "meeting started" card (MeetingToastCard): a key it
    /// takes runs there; with none, or no card, the system notification's.
    property MeetingToastCard card: null
    /// The call window's sharing toolbar should take the keyboard.
    signal sharingToolbar()
    /// A system notification's meeting chat opened: show Chat.
    signal showChat()

    /// When each key last ran (ms), for the repeat guard.
    property var at: Object.create(null)
    function press(id) {
        const now = Date.now()
        if (now - (keys.at[id] || 0) < 400) return
        keys.at[id] = now
        const call = Backends.call
        const ringing = call.callState === "ringing"
        const toast = call.callToastJson ? JSON.parse(call.callToastJson) : null
        if (id === "accept-audio") { if (ringing) call.acceptCall(false) }
        // (with video only where the call's toast allows it)
        else if (id === "accept-video") { if (ringing) call.acceptCall(call.callVideoOffered && (!toast || toast.videoAllowed !== false)) }
        else if (id === "decline") { if (ringing) call.declineCall() }
        else if (id === "sharing-toolbar") { if (call.callSharing) keys.sharingToolbar() }
        else if (id === "join-from-toast") { if (!(keys.card && keys.card.take("join")) && Backends.chat.meetingToastAction("join")) keys.showChat() }
        else if (id === "chat-from-toast") { if (!(keys.card && keys.card.take("chat")) && Backends.chat.meetingToastAction("chat")) keys.showChat() }
    }
}
