// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import QtQuick.Window
import com.ost.desktop
import "../qml" as Ost

// A banner takes the keyboard only when asked (TASK-0802). Ctrl+Alt+T's
// path (focusNewest) asks for it to be held (bannerWindowKeys(true, true):
// an exclusive layer surface on wlroots compositors) and shows a ring; a
// click in Send a quick reply asks for it without the hold (on-demand). The
// hold ends on Escape's dismiss, a sent quick reply, OST's main window
// opened from the banner or given the keyboard, 5 s without a key while no
// quick reply holds text, and the banner's expiry. A banner that comes up by
// itself never asks. Offscreen (tools/ci/qml-tests.sh).
Item {
    id: top
    width: 400
    height: 300

    Ost.Theme { id: theme }
    Backend { id: backend }
    ChatBackend { id: chatBackend }
    SettingsBackend { id: settingsBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatBackend
        Backends.settings = settingsBackend
    }

    Component { id: bannersComponent; Ost.NotificationBanners { } }
    Component { id: otherWindow; Window { width: 200; height: 200 } }

    TestCase {
        name: "BannerKeys"
        when: windowShown

        function toast(id, seconds) {
            return { id: id, kind: "standard", title: "OST Test", text: "Banner keys", chatId: "19:bannerkeys@unq.gbl.spaces", messageId: "1",
                     senderMri: "", senderName: "OST Test", quickReply: true, seconds: seconds || 120, silent: true }
        }
        function banners() {
            backend.mockCalls = []
            const b = createTemporaryObject(bannersComponent, top)
            verify(b)
            b.add(toast("bk-1"))
            tryVerify(() => b.visible, 2000, "the banner shows")
            return b
        }
        function keyCalls() { return backend.mockCalls.filter(c => c[0] === "bannerWindowKeys").map(c => c.slice(1).join()) }
        function reply(b) {
            var find = function(it) {
                if (!it) return null
                if (it.Accessible && it.Accessible.name === "Send a quick reply" && it.visible && it.text !== undefined) return it
                for (var i = 0; i < it.children.length; i++) { var f = find(it.children[i]); if (f) return f }
                return null
            }
            return find(b.contentItem)
        }
        function held(b) {
            verify(b.focusNewest(), "Ctrl+Alt+T finds the banner")
            tryVerify(() => b.takesKeys && b.byKeyboard, 2000)
            compare(keyCalls().pop(), "true,true", "held: exclusive")
            tryVerify(() => b.active && !!b.activeFocusItem, 3000, "the banner has the keyboard")
        }
        function letGo(b, why, ms) {
            tryVerify(() => !b.takesKeys && !b.byKeyboard, ms || 3000, why)
            compare(keyCalls().pop(), "false,false", why + ": given back")
        }

        function test_a_banner_that_comes_up_by_itself_never_asks() {
            const b = banners()
            wait(300)
            verify(keyCalls().every(c => c.indexOf("true") !== 0), JSON.stringify(keyCalls()))
            compare(b.takesKeys, false)
        }
        function test_ctrl_alt_t_holds_with_a_ring_and_lets_go_after_5_s() {
            const b = banners()
            held(b)
            verify(b.holdsFocus(b.activeFocusItem), "the focus is in the banner")
            wait(3000)
            compare(b.takesKeys, true, "still held at 3 s")
            letGo(b, "5 s without a key")
        }
        function test_the_hold_stays_while_a_quick_reply_holds_text() {
            const b = banners()
            held(b)
            const f = reply(b)
            verify(f, "the quick reply")
            f.forceActiveFocus()
            f.text = "on my way"
            wait(5600)
            compare(b.takesKeys, true, "someone is writing")
            compare(b.byKeyboard, true)
            f.text = ""
            letGo(b, "the text gone, 5 s on", 7000)
        }
        function test_dismissed_lets_go() {
            const b = banners()
            b.add(toast("bk-2"))
            held(b)
            // (The newest has it; the other stays on screen.)
            b.dismiss("bk-2")
            letGo(b, "dismissed (Escape)")
            verify(b.visible, "the other banner still shows")
        }
        function test_a_sent_quick_reply_lets_go() {
            const b = banners()
            held(b)
            const f = reply(b)
            f.forceActiveFocus()
            f.text = "thanks"
            f.parent.send()
            compare(chatBackend.mockCalls.filter(c => c[0] === "bannerReply").length, 1)
            letGo(b, "sent")
        }
        function test_the_main_window_opened_from_the_banner_lets_go() {
            const b = banners()
            held(b)
            b.openChat("19:bannerkeys@unq.gbl.spaces", "OST Test")
            letGo(b, "a chat opened")
        }
        function test_another_window_given_the_keyboard_lets_go() {
            const b = banners()
            held(b)
            const w = createTemporaryObject(otherWindow, top)
            w.show(); w.requestActivate()
            letGo(b, "OST's main window clicked")
        }
        function test_a_click_in_send_a_quick_reply_takes_it_without_the_hold() {
            const b = banners()
            const f = reply(b)
            b.takeKeys(f)
            tryVerify(() => b.takesKeys, 2000)
            compare(keyCalls().pop(), "true,false", "on-demand")
            compare(b.byKeyboard, false)
            wait(5600)
            compare(b.takesKeys, true, "no 5 s rule for a click")
        }
        function test_the_banners_expiry_lets_go() {
            backend.mockCalls = []
            const b = createTemporaryObject(bannersComponent, top)
            b.add(toast("bk-stays"))
            b.add(toast("bk-x", 1))
            tryVerify(() => b.visible, 2000)
            held(b)
            // (Held while focused, as Teams', for Teams' brief 2 s when it
            // came up under the pointer's watch; then its second runs out
            // and the keyboard goes with it, before 5 s without a key.)
            tryVerify(() => !b.toasts["bk-x"], 6000, "expired")
            letGo(b, "expired")
            verify(b.visible, "the other banner still shows")
        }
    }
}
