// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import "sign_in_sso.mjs" as SignInSso

// Sign-in, as Teams: Microsoft's sign-in page (Teams on the web's sign-in,
// in OST's web profile so embedded apps share the session). Its return
// address is caught before it loads and the code is redeemed; the app loads
// once that's done. A failure shows under the page's own header area.
Rectangle {
    id: root
    /// Microsoft's sign-in page, while a sign-in is running.
    property string page
    property var webProfile
    property bool busy
    /// The app's theme (Main's appTheme).
    required property var theme
    property string error
    signal signIn()
    color: root.theme.pane
    // Straight to Microsoft's page, as Teams: after signing out (at start-up
    // the backend begins it once it knows nobody is signed in).
    onVisibleChanged: if (visible && !page && !busy && !Backends.core.hasCredentials) Qt.callLater(root.signIn)

    // Microsoft's page (SignInWeb.qml), by its address: Qt WebEngine is
    // loaded once a web page is first shown (TASK-0492).
    Loader {
        id: signInView
        anchors.fill: parent
        visible: root.page.length > 0
        // The identity broker is looked for ahead of the page (TASK-0773),
        // and the page waits for that look (3 s at most), so its first
        // request carries the device's sign-in when there is one.
        property bool shown: false
        function show() {
            if (shown) return
            shown = true
            setSource("SignInWeb.qml", { signIn: root, backend: Backends.core, window_: window, theme: root.theme })
        }
        Component.onCompleted: SignInSso.whenLookedUp(root.webProfile ? root.webProfile.prepareSso() : null, show, ssoWait)
        Timer { id: ssoWait; interval: 3000 }
    }

    // While the sign-in is redeemed, or after it failed: OST's card.
    Rectangle {
        visible: root.page.length === 0
        anchors.centerIn: parent
        width: 440
        height: content.implicitHeight + 88
        radius: 8
        color: root.theme.surface
        border.color: root.theme.dividerSoft
        Column {
            id: content
            x: 44; y: 44
            width: parent.width - 88
            spacing: 16
            Image {
                source: "../assets/logo.png"
                width: 56; height: 56
                fillMode: Image.PreserveAspectFit
                smooth: true
            }
            Text {
                text: root.busy ? qsTr("Signing in…") : qsTr("Sign in to OST")
                font.family: root.theme.font; font.pixelSize: 24; font.weight: Font.DemiBold
                color: root.theme.text
            }
            Text {
                visible: root.error.length > 0
                width: parent.width
                wrapMode: Text.WordWrap
                textFormat: Text.PlainText
                text: root.error
                font.family: root.theme.font; font.pixelSize: root.theme.small
                color: root.theme.danger
            }
            Rectangle {
                visible: !root.busy
                width: parent.width; height: 32; radius: root.theme.radius
                color: tryHover.hovered ? root.theme.brandHover : root.theme.brandFill
                Text { anchors.centerIn: parent; text: qsTr("Sign in"); color: root.theme.onFill(parent, root.theme.textOnBrand); font.family: root.theme.font; font.pixelSize: root.theme.base; font.weight: Font.DemiBold }
                HoverHandler { id: tryHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.signIn() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Sign in")
            }
        }
    }
}
