// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The call window (CallWindow.qml) with its backends read through the
// Backends registry (lint round 3c): the consult banner reads its call's
// state and name through its id (consultBanner), not parent.parent, and the
// dial pad's keys and the banner's buttons their key through their own ids.
// Made offscreen with the backends' stand-ins and what it reads from
// Main.qml (window, videoEffects, avatarHost), it draws with no name that
// doesn't resolve, no required property left unset and no undefined
// assignment, which is how a wrong read shows.
Item {
    id: top
    width: 400; height: 300
    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ regionalFormatsJson: JSON.stringify({ shortTime: "h:mm AP", longTime: "h:mm:ss AP", shortDate: "M/d/yyyy", shortDateNoYear: "M/d", longDate: "dddd, MMMM d, yyyy", longDateNoYear: "dddd, MMMM d" }), shareGate: JSON.stringify({ enabled: true, tip: "" }) }) }
    ChatBackend { id: chatBackend }
    CallBackend { id: callBackend; mockReturns: ({ phoneNumberCheck: JSON.stringify({ enabled: false }) }) }
    SettingsBackend { id: settingsBackend }
    FilesBackend { id: filesBackend }
    AppHostBackend { id: appHostBackend }
    CalendarBackend { id: calendarBackend }
    QtObject { id: window; property var appTheme: theme; property bool callsDark: false; property var syncedProps: ({}); property bool zoomShortcuts: false }
    Ost.VideoEffectsState { id: videoEffects }
    QtObject { id: avatarHost; property var app: ({}) }
    Component.onCompleted: {
        Backends.core = backend; Backends.chat = chatBackend; Backends.call = callBackend
        Backends.settings = settingsBackend; Backends.files = filesBackend; Backends.appHost = appHostBackend; Backends.calendar = calendarBackend
    }
    TestCase {
        name: "CallWindowBoundRows"
        when: windowShown

        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign|Unable to assign \[undefined\]|is not a function|Cannot read property/
        function texts(item, out) {
            if (!item) return out
            if (typeof item.text === "string") out.push(item.text)
            for (let i = 0; i < item.children.length; ++i) texts(item.children[i], out)
            return out
        }

        function test_the_consult_banner_and_the_dial_pad_through_their_ids() {
            failOnWarning(bad)
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/CallWindow.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const w = createTemporaryObject(c, top, {})
            verify(w)
            // (The window isn't shown: its content item has no parent; the
            // dial pad, a popup, is in its overlay.)
            const all = () => texts(w.contentItem, texts(w.Overlay.overlay, []))
            // The consult banner: its line and its three buttons.
            w.consultCall = { name: "OST Test 3", state: "calling" }
            tryVerify(() => all().indexOf("Calling OST Test 3\u2026") >= 0, 3000, "the banner's line")
            w.consultCall = { name: "OST Test 3", state: "transferring" }
            tryVerify(() => all().indexOf("Transferring to OST Test 3") >= 0, 3000, "the banner's line, transferring")
            for (const b of ["Transfer", "Merge Calls", "End consult"])
                verify(all().indexOf(b) >= 0, b + " in " + JSON.stringify(all().filter(t => t.length < 30)))
            w.consultCall = null
            // The dial pad's keys, their digit and letters.
            w.dialPadForTest()
            tryVerify(() => all().indexOf("PQRS") >= 0, 3000, "the dial pad's keys")
            verify(all().indexOf("#") >= 0)
        }
    }
}
