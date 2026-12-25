// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The Avatars panel (AvatarPanel.qml) with its component behaviour bound
// (TASK-0782): the app's own page, a WebApp made from a component, reads
// the panel's frame address through the loader's id. It opens on the
// avatar and background chosen, and the app's choice (Teams'
// onLastEffectSelected) becomes the meeting's video effect.
Item {
    id: top
    width: 400
    height: 700

    Ost.Theme { id: theme }
    Backend { id: backend; signedIn: true }
    CallBackend { id: callBackend }
    ChatBackend { id: chatBackend }
    AppHostBackend { id: appHostBackend }
    SettingsBackend { id: settingsBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.call = callBackend
        Backends.chat = chatBackend
        Backends.appHost = appHostBackend
        Backends.settings = settingsBackend
    }
    // (Main.qml's, which the panel reads by id.)
    Ost.VideoEffectsState { id: videoEffects }
    QtObject {
        id: avatarHost
        property var app: ({ name: "Avatars", appId: "a1", url: "https://example.invalid/avatars" })
        property string thread: ""
        function select(avatar, background) {}
    }

    TestCase {
        name: "AvatarPanelPage"
        when: windowShown

        function test_the_apps_page_opens_on_the_choice_and_sets_it() {
            videoEffects.avatarBackground = "bg1"
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/AvatarPanel.qml"))
            compare(c.status, Component.Ready, c.errorString())
            // (Made hidden and then shown, as the video effects pane does.)
            const panel = createTemporaryObject(c, top, { width: 400, height: 700, visible: false })
            verify(panel)
            panel.visible = true
            tryVerify(() => !!panel.pageForTest(), 3000, "the app's page is made")
            const page = panel.pageForTest()
            compare(page.homeTemplate, "https://example.invalid/avatars?uiOnly=true&avatarId=&backgroundId=bg1")
            page.hostEvent("videoEffectChanged", JSON.stringify(["EffectEnabled", "av2", "bg2"]))
            compare(videoEffects.avatarBackground, "bg2")
            compare(videoEffects.avatarId, "av2")
        }
    }
}
