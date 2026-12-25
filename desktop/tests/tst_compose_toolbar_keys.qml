// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost
import "../qml/roving.mjs" as Roving

// The compose box's toolbars by keyboard (TASK-0857), as Teams desktop
// 26334.1703 has them (measured on testpc1 on 2026-12-17): Tab from the
// message goes to the tools (Show Formatting options first), Left / Right
// move along them and stop at either end, Home and End go to the ends, Esc
// stays; Tab again is Send, a toolbar of its own where Left and Right do
// nothing; Shift+Tab goes back to the tool left, then to the message. Enter
// or Space presses a tool as a click does. The single-line box (the tools
// beside the message) and the multiline one (under it). Real key events on
// the real ComposeBox, offscreen with the backends' stand-ins
// (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 900
    height: 400

    // What the compose box reads from Main.qml's context.
    Ost.Theme { id: theme }
    Backend { id: backend }
    ChatBackend { id: chatBackend }
    CallBackend { id: callBackend }
    AppHostBackend { id: appHostBackend }
    SettingsBackend { id: settingsBackend }
    // The compose box reads its backends through Backends (round 3c).
    Component.onCompleted: {
        Backends.core = backend; Backends.chat = chatBackend; Backends.call = callBackend
        Backends.appHost = appHostBackend; Backends.settings = settingsBackend
    }

    // A new box for each test (its toolbars remember the tool left).
    Component {
        id: boxComponent
        Ost.ComposeBox {
            y: 100
            width: 800
        }
    }
    property Ost.ComposeBox box: null
    SignalSpy { id: emoji; target: root.box; signalName: "emojiRequested" }
    SignalSpy { id: removed; target: root.box; signalName: "fileRemoved" }

    TestCase {
        name: "ComposeToolbarKeys"
        when: windowShown

        function init() {
            root.box = createTemporaryObject(boxComponent, root)
            backend.networkOffline = false
            emoji.clear()
            removed.clear()
            root.box.focusEditor()
        }
        function focused() { return root.Window.activeFocusItem }
        function nameOf(it) { return it === null ? "nothing" : String(it.Accessible.name) }
        /// The tools' names in the toolbar's order (the box's own model).
        function tools() { return root.box.toolModel.map(t => t.label) }

        function walk() {
            const names = tools()
            verify(names.length >= 3)
            verify(names[0].startsWith("Show Formatting options"), names[0])
            compare(names[names.length - 1], "Actions and apps")
            keyClick(Qt.Key_Tab)
            compare(nameOf(focused()), names[0], "Tab from the message: the first tool")
            for (let i = 1; i < names.length; i++) {
                keyClick(Qt.Key_Right)
                compare(nameOf(focused()), names[i])
            }
            keyClick(Qt.Key_Right)
            compare(nameOf(focused()), names[names.length - 1], "the tools stop at their end")
            keyClick(Qt.Key_Home)
            compare(nameOf(focused()), names[0])
            keyClick(Qt.Key_Left)
            compare(nameOf(focused()), names[0], "and at their start")
            keyClick(Qt.Key_End)
            compare(nameOf(focused()), "Actions and apps")
            keyClick(Qt.Key_Left)
            compare(nameOf(focused()), names[names.length - 2])
            keyClick(Qt.Key_Escape)
            compare(nameOf(focused()), names[names.length - 2], "Esc stays")
            keyClick(Qt.Key_Tab)
            compare(nameOf(focused()), "Send (Ctrl+Enter)", "Tab: Send, a toolbar of its own")
            keyClick(Qt.Key_Right)
            keyClick(Qt.Key_Left)
            compare(nameOf(focused()), "Send (Ctrl+Enter)", "Left and Right stay on Send")
            keyClick(Qt.Key_Tab, Qt.ShiftModifier)
            compare(nameOf(focused()), names[names.length - 2], "Shift+Tab: back on the tool left")
            keyClick(Qt.Key_Tab, Qt.ShiftModifier)
            compare(focused().Accessible.role, Accessible.EditableText, "then the message")
        }

        function test_single_line() {
            verify(!root.box.multiline)
            walk()
        }

        function test_multiline() {
            root.box.compact = true
            verify(root.box.multiline)
            walk()
        }

        function test_tab_puts_no_tab_character_in() {
            const message = focused()
            keyClick(Qt.Key_Tab)
            compare(nameOf(focused()), tools()[0], "Tab: the toolbar")
            // Shift+Tab back to what comes before the message, as Backtab or
            // as Tab with Shift.
            const shiftTabs = [[Qt.Key_Backtab, Qt.NoModifier], [Qt.Key_Tab, Qt.ShiftModifier]]
            for (let i = 0; i < shiftTabs.length; i++) {
                root.box.focusEditor()
                const before = message.nextItemInFocusChain(false)
                keyClick(shiftTabs[i][0], shiftTabs[i][1])
                verify(focused() !== message && before.activeFocus, "Shift+Tab " + i + ": the focus is on " + nameOf(focused()) + ", not in " + before)
            }
            compare(message.length, 0)
        }

        function test_a_files_remove_button_is_a_tab_stop() {
            // Not in a toolbar: a Tab stop of its own, Enter or Space press it.
            root.box.files = ["/home/me/report.pdf"]
            let found = false
            for (let i = 0; i < 12 && !found; i++) {
                keyClick(Qt.Key_Tab, Qt.ShiftModifier)
                found = nameOf(focused()) === "Remove report.pdf"
            }
            verify(found, "Shift+Tab from the message reaches Remove report.pdf")
            keyClick(Qt.Key_Return)
            keyClick(Qt.Key_Space)
            compare(removed.count, 2)
            compare(removed.signalArguments[0][0], "/home/me/report.pdf")
        }

        function test_a_disabled_tool_is_passed_over() {
            // Offline, Attach files is greyed (its own `disabled`): the arrows
            // pass over it.
            backend.networkOffline = true
            const names = tools()
            const attach = names.findIndex(n => n.startsWith("Attach files"))
            verify(attach > 0, names.join(", "))
            keyClick(Qt.Key_Tab)
            for (let i = 1; i < attach; i++) keyClick(Qt.Key_Right)
            compare(nameOf(focused()), names[attach - 1])
            keyClick(Qt.Key_Right)
            compare(nameOf(focused()), names[attach + 1], "Attach files, greyed, is passed over")
            backend.networkOffline = false
        }

        function test_enter_and_space_press_a_tool() {
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Right)
            compare(nameOf(focused()), "Emoji, GIFs and Stickers")
            keyClick(Qt.Key_Return)
            compare(emoji.count, 1)
            root.box.funOpen = false
            root.box.focusEditor()
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Space)
            compare(emoji.count, 2, "Space on Emoji, where the focus was left")
            root.box.funOpen = false
        }

        // A held Enter or Space on a tool presses it once (TASK-0857): the
        // key's repeats are taken by the toolbar, not pressed. (TestCase
        // can't send an auto-repeated key, so the repeats go through the
        // toolbar's own handler, roving.mjs, as its Keys.onPressed passes
        // them; the app's filter for every other item is in glue_test.qml.)
        function test_a_held_key_presses_a_tool_once() {
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Right)
            const tool = focused()
            compare(nameOf(tool), "Emoji, GIFs and Stickers")
            let row = tool
            while (row && row.wrap === undefined) row = row.parent
            verify(row, "the tool's RovingRow")
            for (const k of [Qt.Key_Return, Qt.Key_Return, Qt.Key_Space]) {
                const repeat = { key: k, modifiers: Qt.NoModifier, isAutoRepeat: true }
                verify(Roving.keyPressed(row, repeat, tool, false, false, it => it.Accessible.pressAction()), "a repeat is taken")
            }
            compare(emoji.count, 0, "repeats press nothing")
            keyClick(Qt.Key_Return)
            compare(emoji.count, 1, "the press itself does")
            root.box.funOpen = false
        }
    }
}
