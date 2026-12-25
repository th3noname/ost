// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The chat list's section headers and link rows hovered and pressed, as
// Teams 26334's (TASK-0759; testpc2, 2026-12-22): a section header hovers in
// the tree rows' fill (Theme.listRowFill: white at 0.7 in Light, #232323 in
// Dark, #1AEBFF in High contrast) and presses in theirs, and its text and
// chevron, like a quick view's text, go from NeutralForeground3 to its hover
// (#616161 to #424242 in Light; black on High contrast's fill). A ChatList
// with no chats (its own Quick views, Favorites, Chats, Teams and channels),
// the backends' com.ost.desktop stand-ins and Main.qml's ids here; real
// mouse moves and presses, offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 420
    height: 800

    // What the list reads from Main.qml's context.
    QtObject {
        id: backend
        function regionalFormatsJson() { return "{}" }
        function rtlFlipIconsJson() { return "[]" }
        property int emoticonsVersion: 0
        function picture(p) { return "" }
        property bool personalAccount: false
        property bool signedIn: true
    }
    Ost.Theme { id: theme }
    SettingsBackend { id: settingsBackend }
    ChatBackend { id: chatBackend }
    Item { id: window }
    // ChatList reads the backends through the Backends registry.
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatBackend
        Backends.settings = settingsBackend
    }

    Ost.ChatList { id: chatList; width: 420; height: 800 }

    TestCase {
        name: "ChatListHover"
        when: windowShown

        function init() {
            failOnWarning(/^(?![\s\S]*Invalid image provider: image:\/\/fluent)/)
        }
        function cleanup() {
            mouseMove(root, 410, 795)
            theme.dark = false
            theme.highContrast = false
        }
        function setMode(mode) {
            theme.dark = mode !== "light"
            theme.highContrast = mode === "highContrast"
        }
        function row(id) {
            const r = chatList.rowsForTest[id]
            verify(r, id + " is in the list")
            return r
        }
        function same(got, want, what) {
            verify(Qt.colorEqual(got, want), what + ": " + got + ", want " + want)
        }

        function test_a_section_header_hovers_and_presses_as_a_row_data() {
            return [{ tag: "light", mode: "light", rest: "#616161", hover: "#424242" },
                    { tag: "dark", mode: "dark", rest: "#ADADAD", hover: "#D6D6D6" },
                    { tag: "highContrast", mode: "highContrast", rest: "#FFFFFF", hover: "#000000" }]
        }
        function test_a_section_header_hovers_and_presses_as_a_row(data) {
            setMode(data.mode)
            const sh = row("sec:Favorites")
            const fill = sh.fillForTest, label = sh.labelForTest
            mouseMove(root, 410, 795)
            same(fill.color, "transparent", "at rest")
            same(label.color, data.rest, "its text at rest")
            mouseMove(sh, 120, 14)
            tryVerify(() => sh.rowHovered, 1000, "hovered")
            same(fill.color, theme.listRowHover, "hovered")
            same(fill.color, theme.listRowFill(false, true, false), "hovered as a chat row")
            same(label.color, data.hover, "its text hovered")
            mousePress(sh, 120, 14)
            same(fill.color, theme.listRowPressed, "pressed")
            // (Let go away from it: the press cancelled, the section left open.)
            mouseMove(root, 410, 795)
            mouseRelease(root, 410, 795)
            verify(sh.open, "still open")
            same(fill.color, "transparent", "left")
            same(label.color, data.rest, "its text left")
            compare(fill.radius, theme.radius)
            compare([fill.x, fill.width, fill.height], [16, sh.width - 32, 28])
        }

        function test_a_quick_views_text_darkens_hovered_data() {
            return test_a_section_header_hovers_and_presses_as_a_row_data()
        }
        function test_a_quick_views_text_darkens_hovered(data) {
            setMode(data.mode)
            const lr = row("slice:drafts")
            mouseMove(root, 410, 795)
            same(lr.nameForTest.color, data.rest, "at rest")
            mouseMove(lr, 120, 16)
            tryVerify(() => Qt.colorEqual(lr.fillForTest.color, theme.listRowHover), 1000, "hovered")
            same(lr.nameForTest.color, data.hover, "hovered")
            mouseMove(root, 410, 795)
            same(lr.nameForTest.color, data.rest, "left")
        }
    }
}
