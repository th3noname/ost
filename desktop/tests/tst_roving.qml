// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../qml" as Ost

// RovingRow.qml and RovingColumn.qml (roving.mjs), Teams' keyboard for its
// toolbars and its app bar (TASK-0857), measured in Teams desktop
// 26334.1703 on testpc1 on 2026-12-17: one Tab stop for the group, the
// arrow keys along it (Left / Right for a toolbar, Up / Down for the app
// bar), Home and End, Enter or Space pressing the item, Tab and Shift+Tab
// out, and back in on the item you left. The formatting toolbar stops at its
// ends; the app bar goes round. Send, a Tab stop of its own beside the
// toolbar's tools, takes no arrows. Real key events, offscreen
// (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 400
    height: 300

    /// The app bar's apps after Activity (made anew when it changes).
    property var apps: ["Chat", "Teams", "Calendar"]
    /// The items pressed, by name, in order.
    property var pressed: []
    /// Keys that reached the window's root unhandled (not the modifier
    /// keys' own presses).
    property var unhandled: []
    readonly property var modifierKeys: [Qt.Key_Control, Qt.Key_Alt, Qt.Key_Meta, Qt.Key_Shift]

    Keys.onPressed: e => {
        if (!root.modifierKeys.includes(e.key)) root.unhandled = root.unhandled.concat([e.key])
    }

    // A plain button as OST's are: an Item with a tap, a role, a name and a
    // press action, and no Tab focus of its own.
    component Plain: Rectangle {
        id: plain
        required property string name
        width: 32
        height: 32
        border.width: activeFocus ? 2 : 0
        TapHandler { onTapped: plain.Accessible.pressAction() }
        Accessible.role: Accessible.Button
        Accessible.name: plain.name
        Accessible.onPressAction: root.pressed = root.pressed.concat([plain.name])
    }

    Column {
        spacing: 8

        Rectangle { id: before; objectName: "before"; width: 32; height: 32; activeFocusOnTab: true }

        // The compose box's toolbar: Left / Right along the tools, no wrap;
        // Send after them, a Tab stop of its own.
        Ost.RovingRow {
            id: toolbar
            spacing: 4
            items: [bold, italic, hidden, off, button, more]
            Plain { id: bold; name: "Bold" }
            Plain { id: italic; name: "Italic" }
            Plain { id: hidden; name: "Hidden"; visible: false }
            Plain { id: off; name: "Off"; enabled: false }
            // A Control's button: clicked by Enter (Space it takes itself).
            Button {
                id: button
                text: "Link"
                focusPolicy: Qt.NoFocus
                onClicked: root.pressed = root.pressed.concat(["Link"])
            }
            Plain { id: more; name: "More" }
            Plain { id: send; name: "Send"; activeFocusOnTab: true }
        }

        Rectangle { id: between; objectName: "between"; width: 32; height: 32; activeFocusOnTab: true }

        // The app bar: Up / Down, round from the last to the first.
        Ost.RovingColumn {
            id: bar
            wrap: true
            items: [activity, appRepeater]
            Plain { id: activity; name: "Activity" }
            Repeater {
                id: appRepeater
                model: root.apps
                Plain { required property string modelData; name: modelData }
            }
        }

        Rectangle { id: after; objectName: "after"; width: 32; height: 32; activeFocusOnTab: true }
    }

    // A tool's menu, as OST's give the focus back to the button they were
    // opened from when Esc closes them.
    Popup {
        id: menu
        property Item opener: null
        width: 100
        height: 60
        focus: true
        Rectangle { id: menuRow; objectName: "menu row"; width: 80; height: 20; focus: true }
        onClosed: if (opener) opener.forceActiveFocus(Qt.TabFocusReason)
    }

    TestCase {
        name: "Roving"
        when: windowShown

        function init() {
            menu.close()
            menu.opener = null
            before.forceActiveFocus()
            hidden.visible = false
            root.apps = ["Chat", "Teams", "Calendar"]
            // (Each test starts with the groups on their first items.)
            toolbar.current = bold
            bar.current = activity
            root.pressed = []
            root.unhandled = []
        }
        function focused() { return root.Window.activeFocusItem }
        function nameOf(it) { return it === null ? "nothing" : it.objectName || it.Accessible.name }
        /// The focus is on `it` (by identity: compare() would walk two
        /// items' properties).
        function on(it, why) {
            verify(focused() === it, (why ? why + ": " : "") + "the focus is on " + nameOf(focused()) + ", not " + nameOf(it))
        }

        function test_one_tab_stop() {
            keyClick(Qt.Key_Tab)
            on(bold, "Tab into the toolbar: its first item")
            keyClick(Qt.Key_Tab)
            on(send, "Tab again: Send")
            keyClick(Qt.Key_Tab)
            on(between, "then out")
            keyClick(Qt.Key_Tab)
            on(activity, "the app bar's first app")
            keyClick(Qt.Key_Tab)
            on(after)
            keyClick(Qt.Key_Tab, Qt.ShiftModifier)
            on(activity)
            keyClick(Qt.Key_Tab, Qt.ShiftModifier)
            on(between)
            keyClick(Qt.Key_Tab, Qt.ShiftModifier)
            on(send)
            keyClick(Qt.Key_Tab, Qt.ShiftModifier)
            on(bold, "Shift+Tab from Send: the tool left")
            keyClick(Qt.Key_Backtab)
            on(before, "Backtab out")
        }

        function test_arrows_along_the_toolbar() {
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Right)
            on(italic)
            keyClick(Qt.Key_Right)
            on(button, "hidden and disabled items are passed over")
            keyClick(Qt.Key_Right)
            on(more)
            keyClick(Qt.Key_Right)
            on(more, "the toolbar stops at its end")
            keyClick(Qt.Key_Left)
            keyClick(Qt.Key_Left)
            keyClick(Qt.Key_Left)
            on(bold)
            keyClick(Qt.Key_Left)
            on(bold, "and at its start")
            keyClick(Qt.Key_End)
            on(more)
            keyClick(Qt.Key_Home)
            on(bold)
            compare(root.unhandled, [], "the toolbar's keys stay in it")
            // Up and Down aren't the toolbar's; nor is Ctrl+Right.
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Up)
            keyClick(Qt.Key_Right, Qt.ControlModifier)
            on(bold)
            compare(root.unhandled, [Qt.Key_Down, Qt.Key_Up, Qt.Key_Right])
        }

        function test_send_takes_no_arrows() {
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Right)
            keyClick(Qt.Key_Tab)
            on(send)
            keyClick(Qt.Key_Right)
            keyClick(Qt.Key_Left)
            keyClick(Qt.Key_Home)
            on(send, "Left, Right and Home stay on Send")
            keyClick(Qt.Key_Return)
            compare(root.pressed, ["Send"], "Enter presses it")
            keyClick(Qt.Key_Tab, Qt.ShiftModifier)
            on(italic, "Shift+Tab: the tool left")
        }

        function test_enter_and_space_press() {
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Return)
            keyClick(Qt.Key_Right)
            keyClick(Qt.Key_Space)
            keyClick(Qt.Key_Right)
            keyClick(Qt.Key_Enter)
            keyClick(Qt.Key_Space)
            compare(root.pressed, ["Bold", "Italic", "Link", "Link"])
            on(button, "the focus stays on the item")
        }

        function test_back_in_on_the_item_left() {
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Right)
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Tab)
            on(between)
            keyClick(Qt.Key_Tab, Qt.ShiftModifier)
            keyClick(Qt.Key_Tab, Qt.ShiftModifier)
            on(italic, "Shift+Tab back: the item left")
            verify(toolbar.current === italic)
            keyClick(Qt.Key_Tab, Qt.ShiftModifier)
            keyClick(Qt.Key_Tab)
            on(italic, "Tab back: the item left")
        }

        function test_the_current_item_hidden_meanwhile() {
            hidden.visible = true
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Right)
            keyClick(Qt.Key_Right)
            on(hidden)
            menu.close()
            menu.opener = null
            before.forceActiveFocus()
            hidden.visible = false
            keyClick(Qt.Key_Tab)
            on(bold, "the item left is hidden: the first")
        }

        function test_current_set_from_outside() {
            toolbar.current = more
            keyClick(Qt.Key_Tab)
            on(more, "Tab in lands on the item set (a tab list's selected tab)")
        }

        function test_focus_given_to_an_item() {
            // As a menu gives the focus back to its button on Esc: the arrows
            // go on from there.
            italic.forceActiveFocus()
            keyClick(Qt.Key_Right)
            on(button)
            verify(toolbar.current === button)
        }

        function test_back_in_on_the_tool_a_menu_gave_the_focus_back_to() {
            // On Bold by the arrows; More's menu (opened from the keyboard,
            // a shortcut say) gives the focus back to More on Esc.
            keyClick(Qt.Key_Tab)
            on(bold)
            menu.opener = more
            menu.open()
            tryVerify(() => focused() === menuRow, 1000, "the menu has the focus, not " + nameOf(focused()))
            keyClick(Qt.Key_Escape)
            tryVerify(() => focused() === more, 1000, "Esc: back on More, not " + nameOf(focused()))
            keyClick(Qt.Key_Tab)
            on(send)
            keyClick(Qt.Key_Tab, Qt.ShiftModifier)
            on(more, "Shift+Tab back: More, where the focus was")
            keyClick(Qt.Key_Left)
            keyClick(Qt.Key_Tab, Qt.ShiftModifier)
            on(before)
            keyClick(Qt.Key_Tab)
            on(button, "Tab back: the tool left")
        }

        function test_items_made_anew_keep_their_place() {
            // As the compose box's buttons are when one changes: back in, the
            // new item in the old one's place.
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Tab)
            on(activity)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Down)
            compare(nameOf(focused()), "Calendar")
            keyClick(Qt.Key_Tab)
            on(after)
            root.apps = ["Chat", "Teams", "Calendar", "Files"]
            keyClick(Qt.Key_Tab, Qt.ShiftModifier)
            compare(nameOf(focused()), "Calendar", "the new Calendar, in the old one's place")
            keyClick(Qt.Key_End)
            compare(nameOf(focused()), "Files")
        }

        function test_the_app_bar_goes_round() {
            for (let i = 0; i < 4; i++) keyClick(Qt.Key_Tab)
            on(activity)
            const names = []
            for (let i = 0; i < 5; i++) {
                keyClick(Qt.Key_Down)
                names.push(nameOf(focused()))
            }
            compare(names, ["Chat", "Teams", "Calendar", "Activity", "Chat"])
            keyClick(Qt.Key_Up)
            keyClick(Qt.Key_Up)
            compare(nameOf(focused()), "Calendar", "Up from the first: the last")
            keyClick(Qt.Key_Home)
            on(activity)
            keyClick(Qt.Key_End)
            compare(nameOf(focused()), "Calendar")
            // Left and Right do nothing in the app bar.
            keyClick(Qt.Key_Left)
            keyClick(Qt.Key_Right)
            compare(nameOf(focused()), "Calendar")
            compare(root.unhandled, [Qt.Key_Left, Qt.Key_Right])
        }
    }
}
