// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The Avatars app's host (AvatarHost.qml) with its component behaviour bound
// (TASK-0782): the WebApp it makes reads the host through its id. The
// app's events (its avatars and backgrounds listed, registered for frames,
// the effect's readiness) land on the host, and send() reaches the app as
// a typed WebApp.
Item {
    id: top
    width: 400
    height: 300

    Ost.Theme { id: theme }
    Backend { id: backend; signedIn: true }
    CallBackend { id: callBackend }
    ChatBackend { id: chatBackend }
    AppHostBackend { id: appHostBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.call = callBackend
        Backends.chat = chatBackend
        Backends.appHost = appHostBackend
    }

    TestCase {
        name: "AvatarHostEvents"
        when: windowShown

        function test_the_apps_events_land_on_the_host() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/AvatarHost.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const host = createTemporaryObject(c, top, {
                width: 400, height: 300, wanted: true,
                app: { name: "Avatars", appId: "a1", url: "https://example.invalid/avatars" }
            })
            verify(host)
            verify(host.running)
            const loader = host.children.find(i => i instanceof Loader)
            tryVerify(() => !!loader.item, 3000, "the app is made")
            const seen = []
            host.hostEvent.connect(n => seen.push(n))
            loader.item.hostEvent("personalizedEffects", JSON.stringify([
                { id: "av1", type: "avatar", name: "Me" }, { id: "bg1", type: "background", name: "Office" }
            ]))
            verify(host.listed)
            compare(host.avatars.map(a => a.name), ["Me"])
            compare(host.backgrounds.map(b => b.id), ["bg1"])
            loader.item.hostEvent("videoRegistered", "{}")
            verify(host.registered)
            loader.item.hostEvent("videoEffectReadiness", "[true]")
            verify(host.applied)
            compare(seen, ["personalizedEffects", "videoRegistered", "videoEffectReadiness"])
        }
    }
}
