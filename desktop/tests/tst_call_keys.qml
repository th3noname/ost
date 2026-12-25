// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// What each of Teams' call keys does (CallKeys.qml, TASK-0620), by the id
// the desktop's global shortcuts report it with (the portal's path to that
// id is global_shortcuts_fixture_tests.rs's): answer with audio, with video
// where the caller offered it and the toast allows it, decline, the sharing
// toolbar while sharing, and the "meeting started" card's Join and Message
// (the in-app card first, else the system's, whose chat opens in Chat).
// Nothing happens with nothing to act on, and a repeat of the same key
// within 400 ms (the desktop's key and OST's own shortcut both firing) runs
// once. What the desktop bound (or a portal that went away for good) changes
// nothing here: OST's own shortcuts (Main.qml) still act through it. Offscreen (tools/ci/qml-tests.sh).
Item {
    id: top

    // The call and chat backends as Backends.call and Backends.chat
    // (TASK-0846; the stand-in registry's members are this test's).
    CallBackend {
        id: callBackend
        Component.onCompleted: Backends.call = callBackend
    }
    ChatBackend {
        id: chatBackend
        Component.onCompleted: Backends.chat = chatBackend
    }

    // The in-app cards: whether one takes the key, and what it was asked.
    property bool cardTakes: false
    property var cardAsked: []
    Ost.CallKeys {
        id: keys
        card: Ost.MeetingToastCard {
            function take(kind: string): bool { top.cardAsked = top.cardAsked.concat([kind]); return top.cardTakes }
        }
    }
    SignalSpy { id: toolbarSpy; target: keys; signalName: "sharingToolbar" }
    SignalSpy { id: chatSpy; target: keys; signalName: "showChat" }

    TestCase {
        name: "CallKeys"

        function init() {
            keys.at = Object.create(null)
            callBackend.mockCalls = []
            chatBackend.mockCalls = []
            chatBackend.mockReturns = ({})
            callBackend.callState = ""
            callBackend.callSharing = false
            callBackend.callVideoOffered = false
            callBackend.callToastJson = ""
            top.cardTakes = false
            top.cardAsked = []
            toolbarSpy.clear()
            chatSpy.clear()
        }

        function calls(name) { return callBackend.mockCalls.filter(c => c[0] === name) }

        function test_accept_with_audio() {
            callBackend.callState = "ringing"
            keys.press("accept-audio")
            compare(calls("acceptCall"), [["acceptCall", false]])
        }

        function test_accept_with_video_where_it_was_offered_and_allowed() {
            callBackend.callState = "ringing"
            callBackend.callVideoOffered = true
            keys.press("accept-video")
            compare(calls("acceptCall"), [["acceptCall", true]])
            // The toast doesn't allow video: with audio.
            keys.at = Object.create(null)
            callBackend.callToastJson = JSON.stringify({ videoAllowed: false })
            keys.press("accept-video")
            compare(calls("acceptCall")[1], ["acceptCall", false])
            // Not offered: with audio.
            keys.at = Object.create(null)
            callBackend.callToastJson = JSON.stringify({ videoAllowed: true })
            callBackend.callVideoOffered = false
            keys.press("accept-video")
            compare(calls("acceptCall")[2], ["acceptCall", false])
        }

        function test_decline() {
            callBackend.callState = "ringing"
            keys.press("decline")
            compare(calls("declineCall").length, 1)
            compare(calls("acceptCall").length, 0)
        }

        function test_nothing_rings_nothing_answers() {
            for (const state of ["", "connected", "calling"]) {
                keys.at = Object.create(null)
                callBackend.callState = state
                for (const id of ["accept-audio", "accept-video", "decline"])
                    keys.press(id)
            }
            compare(calls("acceptCall").length, 0)
            compare(calls("declineCall").length, 0)
        }

        function test_sharing_toolbar_only_while_sharing() {
            callBackend.callState = "connected"
            keys.press("sharing-toolbar")
            compare(toolbarSpy.count, 0)
            keys.at = Object.create(null)
            callBackend.callSharing = true
            keys.press("sharing-toolbar")
            compare(toolbarSpy.count, 1)
        }

        function test_meeting_card_keys() {
            // The in-app card takes it: the system's isn't asked, Chat isn't shown.
            top.cardTakes = true
            keys.press("join-from-toast")
            compare(top.cardAsked, ["join"])
            compare(chatBackend.mockCalls.filter(c => c[0] === "meetingToastAction").length, 0)
            compare(chatSpy.count, 0)
            // No in-app card: the system's card's, whose chat opens in Chat.
            top.cardTakes = false
            chatBackend.mockReturns = ({ meetingToastAction: true })
            keys.press("chat-from-toast")
            compare(top.cardAsked, ["join", "chat"])
            compare(chatBackend.mockCalls.filter(c => c[0] === "meetingToastAction"), [["meetingToastAction", "chat"]])
            compare(chatSpy.count, 1)
            // No card at all: nothing.
            keys.at = Object.create(null)
            chatBackend.mockReturns = ({ meetingToastAction: false })
            keys.press("join-from-toast")
            compare(chatSpy.count, 1)
        }

        function test_a_repeat_within_400_ms_runs_once() {
            callBackend.callState = "ringing"
            keys.press("decline")
            keys.press("decline")
            compare(calls("declineCall").length, 1, "the desktop's key and OST's own, together")
            // Another key isn't a repeat.
            keys.press("accept-audio")
            compare(calls("acceptCall").length, 1)
            wait(450)
            keys.press("decline")
            compare(calls("declineCall").length, 2, "after 400 ms it runs again")
        }

        // The portal gone, refused or given up on (CallBackend's
        // globalShortcutsBound "[]"): the in-window keys act all the same.
        function test_the_keys_act_whatever_the_portal_bound() {
            callBackend.callState = "ringing"
            for (const bound of ["", "[]", JSON.stringify(["decline"])]) {
                keys.at = Object.create(null)
                callBackend.globalShortcutsBound = bound
                keys.press("accept-audio")
            }
            compare(calls("acceptCall").length, 3)
            callBackend.globalShortcutsBound = ""
        }

        function test_an_unknown_id_does_nothing() {
            callBackend.callState = "ringing"
            callBackend.callSharing = true
            keys.press("mute")
            compare(callBackend.mockCalls.length, 0)
            compare(toolbarSpy.count, 0)
            compare(chatSpy.count, 0)
        }
    }
}
