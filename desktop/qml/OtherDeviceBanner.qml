// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Teams' cross-device banner (TASK-0399; Teams 26304 on winpc, 2026-11-29,
// while OST was in a meeting as the same account): "You're in <title> on
// another device. Want to join on this one?" with Join call and Close, in
// every window (the main window under its title bar, each pop-out and the
// pre-join and meeting windows under their title row), one call at a time
// (callBackend.otherDeviceCallJson; Close shows the next).
// Teams' MessageBar (intent Live), measured in the Calls pop-out: 36 tall,
// full width, colorBrandBackground2 (#E8EBFA) with a 0.67
// colorBrandStroke2 (#C5CBFA) line above and below; the PhoneDesktopAdd
// glyph (20, colorBrandForeground2 #4F52B2) 12 in; the text 14/20 in
// #4F52B2 at 40; Join call (64 x 23.33, white, 0.67 #D1D1D1, radius 4,
// 12 px #242424, padded 3 8) 12 before Close (24 x 23.33, Dismiss 20
// #424242) 12 from the right edge.
// Titles as Teams' ActiveCallsOnEndpointsService makes them: a meeting's
// own title ("a meeting" when unknown), a group call "a call with <the
// chat's people>", a 1:1 call "a call with <them>" ("a call" when
// unknown). Join call opens the meeting's pre-join (a chat's call: joins
// it), and like Close, dismisses the banner for the session.
Rectangle {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// The call (api::active_calls::UserCall), or null.
    readonly property var call: { try { return Backends.call.otherDeviceCallJson ? JSON.parse(Backends.call.otherDeviceCallJson) : null } catch (e) { return null } }
    /// (Gone the moment this device is in that call.)
    readonly property bool shown: !!call && Backends.core.hasCredentials
        && !(Backends.call.callState !== "" && !!call.thread && Backends.call.callThreadId === call.thread)
    /// The call's chat, from the chat list (null when it isn't there).
    readonly property var chat: {
        if (!shown) return null
        const chats = chatStore.list
        if (call.thread) return chats.find(c => c.id === call.thread) || null
        const me = Backends.core.userMri
        const other = (call.participants || []).find(p => p !== me)
        return other ? chats.find(c => !c.isGroup && c.peerMri === other) || null : null
    }
    /// "a call with" names, Teams' Intl.ListFormat: "A and B", "A, B, and C".
    function listNames(names) {
        const n = names.filter(x => !!x)
        if (n.length < 2) return n.join("")
        if (n.length === 2) return qsTr("%1 and %2").arg(n[0]).arg(n[1])
        return qsTr("%1, and %2").arg(n.slice(0, -1).join(", ")).arg(n[n.length - 1])
    }
    readonly property bool meeting: !!call && !!call.thread && (call.thread.indexOf("19:meeting_") === 0 || !chat || !chat.isGroup)
    readonly property string text: {
        if (!shown) return ""
        const want = qsTr("You're in %1 on another device. Want to join on this one?")
        if (meeting) {
            const t = chat ? (chat.topic || chat.name || "") : ""
            return t ? want.arg(t) : qsTr("You're in a meeting on another device. Want to join on this one?")
        }
        const who = chat ? (chat.isGroup && (chat.memberNames || []).length ? listNames(chat.memberNames) : chat.name || "") : ""
        return who ? want.arg(qsTr("a call with %1").arg(who)) : qsTr("You're in a call on another device. Want to join on this one?")
    }
    signal joinCall(var call)
    function join() {
        const c = call
        if (!c) return
        // (Read before dismissing: that clears call, chat and meeting.)
        const ch = chat
        const title = meeting && ch ? ch.topic || ch.name || "" : ""
        Backends.call.dismissOtherDeviceCall(c.id)
        if (typeof window !== "undefined" && window.joinOtherDeviceCall) window.joinOtherDeviceCall(c, ch, title)
        joinCall(c)
    }
    function dismiss() { if (call) Backends.call.dismissOtherDeviceCall(call.id) }

    visible: shown
    height: shown ? 36 : 0
    color: root.th.pick("#E8EBFA", "#2F2F4A", "#000000")
    Rectangle { width: parent.width; height: root.th.tableBorder; color: root.th.pick("#C5CBFA", "#3D3E78", "#FFFFFF") }
    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.th.pick("#C5CBFA", "#3D3E78", "#FFFFFF") }
    FluentIcon {
        x: 12; anchors.verticalCenter: parent.verticalCenter
        name: "phone-desktop-add-20"; size: 20
        color: root.th.pick("#4F52B2", "#AAB1FA", "#FFFFFF")
    }
    Text {
        id: label
        x: 40; anchors.verticalCenter: parent.verticalCenter
        width: joinButton.x - 12 - x
        elide: Text.ElideRight
        textFormat: Text.PlainText
        text: root.text
        font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
        color: root.th.pick("#4F52B2", "#AAB1FA", "#FFFFFF")
        Accessible.role: Accessible.StaticText
        Accessible.name: text
    }
    Rectangle {
        id: joinButton
        anchors.right: closeButton.left; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
        width: Math.max(64, joinText.implicitWidth + 16.67); height: 23.33; radius: 4
        color: joinHover.hovered ? root.th.pick("#F5F5F5", "#3D3D3D", "#000000") : root.th.pick("#FFFFFF", "#292929", "#000000")
        border.width: 0.67
        border.color: joinHover.hovered ? root.th.strokeHover : root.th.stroke
        Text {
            id: joinText
            anchors.centerIn: parent
            text: qsTr("Join call")
            font.family: root.th.font; font.pixelSize: 12
            color: root.th.onFill(joinButton, root.th.text)
        }
        HoverHandler { id: joinHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.join() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Join call")
        Accessible.onPressAction: root.join()
    }
    Rectangle {
        id: closeButton
        anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
        width: 24; height: 23.33; radius: 4
        color: "transparent"
        FluentIcon {
            anchors.centerIn: parent
            name: closeHover.hovered ? "dismiss-20-filled" : "dismiss-20"; size: 20
            color: root.th.onFill(closeButton, closeHover.hovered ? root.th.text : root.th.textStrong)
        }
        HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.dismiss() }
        ToolTip.visible: closeHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Close")
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Close")
        Accessible.onPressAction: root.dismiss()
    }
}
