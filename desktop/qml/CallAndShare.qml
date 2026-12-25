// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

// A chat's Share screen (Ctrl+Shift+E, a chat window's Share): call the
// open chat, and share once that call connects (Teams' share picker).
// The share belongs to the call `start` placed (TASK-0955): a start the
// backend refuses (a call already ringing, connecting or on) arms nothing,
// and the call ending disarms it, so no later call starts sharing. (Before,
// one window-wide flag stayed set after a refused start, and the next call
// that connected, another person's, opened the share picker. The desktop's
// picker still asked first, so nothing was shared without a choice.
// Main.qml; desktop/tests/tst_call_and_share.qml.)
QtObject {
    id: root
    // callBackend: callState, startCall(), callCanShare, callSharing, toggleShare()
    required property var calls
    // The call `start` placed shares when it connects.
    property bool armed: false

    function start() {
        root.armed = false
        // (start_call_with places only with no call: callState goes from ""
        // to "calling" or "connecting" at once, or stays as it was.)
        if (root.calls.callState !== "") return
        root.calls.startCall()
        root.armed = root.calls.callState !== ""
    }

    property Connections states: Connections {
        target: root.calls
        function onCallStateChanged() {
            if (!root.armed) return
            const s = root.calls.callState
            if (s === "connected") {
                root.armed = false
                if (root.calls.callCanShare && !root.calls.callSharing) root.calls.toggleShare()
            } else if (s === "ended" || s === "") root.armed = false
        }
    }
}
