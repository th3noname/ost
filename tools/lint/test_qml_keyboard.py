# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
"""Tests for tools/lint/qml_keyboard.py (TASK-0857): which pointer-only
buttons it flags, what it accepts as keyboard access, and its baseline."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import qml_keyboard as qk  # noqa: E402

KEYS = """
    activeFocusOnTab: true
    Keys.onPressed: e => {
        if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) b.clicked()
    }
    Accessible.role: Accessible.Button
    Accessible.name: "Call"
"""


def run(files):
    tree = qk.Tree({f"desktop/qml/{name}.qml": src for name, src in files.items()})
    return [(os.path.basename(p), line, detail) for p, line, _kind, detail in qk.findings(tree)]


class Flags(unittest.TestCase):
    def test_a_tap_handler_button_without_keyboard_access(self):
        found = run(
            {
                "A": "import QtQuick\nItem {\n    Rectangle {\n        id: b\n"
                "        TapHandler { onTapped: b.clicked() }\n    }\n}\n"
            }
        )
        self.assertEqual(found, [("A.qml", 3, "Rectangle with a TapHandler: no focus, keys, role, name")])

    def test_a_mouse_area_button(self):
        found = run({"A": "import QtQuick\nRectangle {\n    MouseArea { anchors.fill: parent; onClicked: go() }\n}\n"})
        self.assertEqual(len(found), 1)
        self.assertIn("MouseArea with a MouseArea: no focus, keys, role, name", found[0][2])

    def test_each_part_is_named(self):
        src = (
            'import QtQuick\nRectangle {\n    Accessible.role: Accessible.Button\n    Accessible.name: "x"\n'
            "    TapHandler { onTapped: go() }\n}\n"
        )
        self.assertEqual(run({"A": src})[0][2], "Rectangle with a TapHandler: no focus, keys")

    def test_enter_without_space_is_not_enough(self):
        src = (
            "import QtQuick\nRectangle {\n    activeFocusOnTab: true\n    Keys.onReturnPressed: go()\n"
            '    Accessible.role: Accessible.Button\n    Accessible.name: "x"\n    TapHandler { onTapped: go() }\n}\n'
        )
        self.assertEqual(run({"A": src})[0][2], "Rectangle with a TapHandler: no keys")

    def test_active_focus_on_tab_false_is_no_focus(self):
        src = (
            "import QtQuick\nRectangle {\n"
            + KEYS.replace("activeFocusOnTab: true", "activeFocusOnTab: false")
            + "    TapHandler { onTapped: go() }\n}\n"
        )
        self.assertEqual(run({"A": src})[0][2], "Rectangle with a TapHandler: no focus")

    def test_one_finding_per_item_with_two_handlers(self):
        src = (
            "import QtQuick\nRectangle {\n    TapHandler { onTapped: a() }\n    TapHandler { onSingleTapped: b() }\n}\n"
        )
        self.assertEqual(len(run({"A": src})), 1)


class Accepts(unittest.TestCase):
    def test_full_keyboard_access(self):
        self.assertEqual(
            run({"A": "import QtQuick\nRectangle {\n" + KEYS + "    TapHandler { onTapped: go() }\n}\n"}), []
        )

    def test_separate_key_handlers_and_key_navigation(self):
        src = (
            "import QtQuick\nRectangle {\n    KeyNavigation.right: next\n    Keys.onEnterPressed: go()\n"
            '    Keys.onSpacePressed: go()\n    Accessible.role: Accessible.Button\n    Accessible.name: "x"\n'
            "    TapHandler { onTapped: go() }\n}\n"
        )
        self.assertEqual(run({"A": src}), [])

    def test_controls_and_handlers_that_are_not_buttons(self):
        src = (
            "import QtQuick\nimport QtQuick.Controls\nItem {\n"
            "    Button { TapHandler { onTapped: go() } }\n"
            "    Rectangle { TapHandler { enabled: false; onTapped: go() } }\n"
            "    Rectangle { TapHandler { acceptedButtons: Qt.RightButton; onTapped: menu.open() } }\n"
            "    Rectangle { TapHandler { onDoubleTapped: zoom() } }\n"
            "    Rectangle { MouseArea { anchors.fill: parent; hoverEnabled: true } }\n"
            "}\n"
        )
        self.assertEqual(run({"A": src}), [])

    def test_an_exemption_with_a_reason(self):
        src = (
            "import QtQuick\nItem {\n    Rectangle {\n"
            "        // keyboard: the dimmed backdrop; Esc closes the dialog\n"
            "        TapHandler { onTapped: close() }\n    }\n}\n"
        )
        self.assertEqual(run({"A": src}), [])

    def test_an_exemption_without_a_reason_is_a_finding(self):
        src = (
            "import QtQuick\nItem {\n    Rectangle {\n        TapHandler { onTapped: close() } // keyboard:\n    }\n}\n"
        )
        self.assertEqual(run({"A": src}), [("A.qml", 4, "a `// keyboard:` exemption without a reason")])

    def test_a_component_gives_its_instances_the_keyboard(self):
        files = {
            "Chip": "import QtQuick\nRectangle {\n    id: chip\n" + KEYS + "}\n",
            "A": "import QtQuick\nItem {\n    Chip { TapHandler { onTapped: go() } }\n}\n",
        }
        self.assertEqual(run(files), [])

    def test_every_instance_naming_it_names_the_component(self):
        inline = (
            "import QtQuick\nItem {\n    component Act: Rectangle {\n        id: act\n        signal clicked()\n"
            "        activeFocusOnTab: true\n        Keys.onReturnPressed: act.clicked()\n"
            "        Keys.onSpacePressed: act.clicked()\n"
            "        Accessible.role: Accessible.Button\n        TapHandler { onTapped: act.clicked() }\n    }\n"
            '    Act { Accessible.name: "Video call" }\n'
        )
        self.assertEqual(run({"A": inline + '    Act { Accessible.name: "Audio call" }\n}\n'}), [])
        found = run({"A": inline + "    Act {}\n}\n"})
        self.assertEqual(found, [("A.qml", 3, "Rectangle (component Act) with a TapHandler: no name")])

    def test_a_marked_group_that_keeps_the_keyboard(self):
        # MenuPopup's handler calls a function the check can't read: a marker says
        # the menu keeps the keyboard for its rows.
        src = (
            "import QtQuick\nFocusScope {\n    // keyboard-group: the arrows move the row, Enter activates it\n"
            "    Keys.onPressed: e => root.keyPressed(e)\n    Column {\n"
            "        Rectangle {\n            Accessible.role: Accessible.MenuItem\n"
            '            Accessible.name: "Copy"\n'
            "            TapHandler { onTapped: copy() }\n        }\n    }\n}\n"
        )
        self.assertEqual(run({"A": src}), [])

    def test_a_focused_parent_with_another_key_handler_is_not_a_group(self):
        # A shortcut or Escape handler moves no focus among the items.
        for handler in (
            "Keys.onPressed: e => { if (e.key === Qt.Key_Escape) close() }",
            "Keys.onEscapePressed: close()",
        ):
            src = (
                "import QtQuick\nFocusScope {\n    " + handler + "\n    Rectangle {\n"
                '        Accessible.role: Accessible.Button\n        Accessible.name: "x"\n'
                "        TapHandler { onTapped: go() }\n    }\n}\n"
            )
            self.assertEqual(run({"A": src}), [("A.qml", 4, "Rectangle with a TapHandler: no focus, keys")], handler)

    def test_an_instance_turning_tab_focus_off_loses_it(self):
        files = {
            "Chip": "import QtQuick\nRectangle {\n    id: chip\n" + KEYS + "}\n",
            "A": "import QtQuick\nItem {\n    Chip {\n        activeFocusOnTab: false\n"
            "        TapHandler { onTapped: go() }\n    }\n}\n",
        }
        self.assertEqual(run(files), [("A.qml", 3, "Chip with a TapHandler: no focus")])

    def test_a_roving_group_gives_its_items_focus_and_keys(self):
        # One Tab stop for the toolbar, arrows within it: its buttons need no
        # Tab stop of their own, only their role and name.
        src = (
            "import QtQuick\nRovingRow {\n    Row {\n        Rectangle {\n"
            '            Accessible.role: Accessible.Button\n            Accessible.name: "Bold"\n'
            "            TapHandler { onTapped: bold() }\n        }\n        Rectangle {\n"
            "            TapHandler { onTapped: italic() }\n        }\n    }\n}\n"
        )
        self.assertEqual(run({"A": src}), [("A.qml", 9, "Rectangle with a TapHandler: no role, name")])

    def test_a_roving_column_is_a_group_too(self):
        src = (
            "import QtQuick\nRovingColumn {\n    Rectangle {\n"
            '        Accessible.role: Accessible.Button\n        Accessible.name: "Chat"\n'
            "        TapHandler { onTapped: go() }\n    }\n}\n"
        )
        self.assertEqual(run({"A": src}), [])

    def test_a_component_used_as_delegates_lives_where_it_is_used(self):
        # ComposeBox's toolDelegate: one Component, made by the Repeaters of
        # its toolbars; its buttons are in a group when every toolbar is.
        def src(second):
            return (
                "import QtQuick\nItem {\n    RovingRow { Row { Repeater { model: 3; delegate: tool } } }\n"
                f"    {second} {{ Row {{ Repeater {{ model: 2; delegate: tool }} }} }}\n"
                "    Component {\n        id: tool\n        Rectangle {\n"
                '            Accessible.role: Accessible.Button\n            Accessible.name: "Bold"\n'
                "            TapHandler { onTapped: go() }\n        }\n    }\n}\n"
            )

        self.assertEqual(run({"A": src("RovingRow")}), [])
        self.assertEqual(run({"A": src("Item")}), [("A.qml", 7, "Rectangle with a TapHandler: no focus, keys")])

    def test_a_component_also_made_another_way_is_where_it_is_declared(self):
        # (tool.createObject() could put its objects anywhere: the
        # Component's own place decides, as for any object.)
        src = (
            "import QtQuick\nItem {\n    RovingRow { Repeater { model: 3; delegate: tool } }\n"
            "    function more() { tool.createObject(root) }\n"
            "    Component {\n        id: tool\n        Rectangle {\n"
            '            Accessible.role: Accessible.Button\n            Accessible.name: "Bold"\n'
            "            TapHandler { onTapped: go() }\n        }\n    }\n}\n"
        )
        self.assertEqual(run({"A": src}), [("A.qml", 7, "Rectangle with a TapHandler: no focus, keys")])

    def test_a_component_repeating_itself_inside_its_own_objects(self):
        # A tree's row making its children's rows: that use is the row's own.
        src = (
            "import QtQuick\nRovingRow {\n    Repeater { model: 3; delegate: row }\n"
            "    Component {\n        id: row\n        Rectangle {\n"
            '            Accessible.role: Accessible.Button\n            Accessible.name: "Row"\n'
            "            TapHandler { onTapped: go() }\n"
            "            Column { Repeater { model: 2; delegate: row } }\n        }\n    }\n}\n"
        )
        self.assertEqual(run({"A": src}), [])

    def test_two_components_making_each_others_objects(self):
        src = (
            "import QtQuick\nRovingRow {\n    Repeater { model: 1; delegate: a }\n"
            "    Component { id: a; Rectangle { Column { Repeater { model: 1; delegate: b } } } }\n"
            "    Component {\n        id: b\n        Rectangle {\n"
            '            Accessible.role: Accessible.Button\n            Accessible.name: "B"\n'
            "            TapHandler { onTapped: go() }\n"
            "            Column { Repeater { model: 1; delegate: a } }\n        }\n    }\n}\n"
        )
        # (No endless walk; b's buttons can't be placed for sure, so they need their own keys.)
        self.assertEqual(run({"A": src}), [("A.qml", 7, "Rectangle with a TapHandler: no focus, keys")])

    def test_an_object_moving_focus_with_the_arrows_is_a_group(self):
        src = (
            "import QtQuick\nItem {\n    activeFocusOnTab: true\n    Keys.onLeftPressed: prev()\n"
            "    Keys.onRightPressed: next()\n    Rectangle {\n        Accessible.role: Accessible.Button\n"
            '        Accessible.name: "x"\n        TapHandler { onTapped: go() }\n    }\n}\n'
        )
        self.assertEqual(run({"A": src}), [])

    def test_arrows_without_focus_are_not_a_group(self):
        src = (
            "import QtQuick\nItem {\n    Keys.onLeftPressed: prev()\n    Rectangle {\n"
            '        Accessible.role: Accessible.Button\n        Accessible.name: "x"\n'
            "        TapHandler { onTapped: go() }\n    }\n}\n"
        )
        self.assertEqual(run({"A": src}), [("A.qml", 4, "Rectangle with a TapHandler: no focus, keys")])

    def test_a_button_mask_bound_to_a_property_is_not_exempt(self):
        # root.buttons may hold the left button: only a literal mask without it exempts.
        src = (
            "import QtQuick\nItem {\n    property int buttons: Qt.LeftButton\n    Rectangle {\n"
            "        TapHandler { acceptedButtons: root.buttons; onTapped: go() }\n    }\n"
            "    Rectangle {\n"
            "        TapHandler { acceptedButtons: Qt.RightButton | Qt.MiddleButton; onTapped: menu() }\n"
            "    }\n}\n"
        )
        self.assertEqual(run({"A": src}), [("A.qml", 4, "Rectangle with a TapHandler: no focus, keys, role, name")])

    def test_a_handler_whose_expression_starts_on_the_next_line(self):
        src = (
            "import QtQuick\nRectangle {\n    activeFocusOnTab: true\n    Keys.onPressed:\n"
            "        e => { if (e.key === Qt.Key_Return || e.key === Qt.Key_Space) go() }\n"
            '    Accessible.role: Accessible.Button\n    Accessible.name: "x"\n'
            "    TapHandler { onTapped: go() }\n}\n"
        )
        self.assertEqual(run({"A": src}), [])

    def test_a_local_component_named_like_a_control_is_not_a_control(self):
        src = (
            "import QtQuick\nItem {\n    component Button: Rectangle {}\n"
            "    Button { TapHandler { onTapped: go() } }\n}\n"
        )
        self.assertEqual(run({"A": src}), [("A.qml", 4, "Button with a TapHandler: no focus, keys, role, name")])

    def test_a_focus_policy_counts_only_when_tab_can_reach_it(self):
        for policy, found in (
            ("Qt.NoFocus", True),
            ("Qt.ClickFocus", True),
            ("Qt.StrongFocus", False),
            ("Qt.TabFocus", False),
        ):
            src = "import QtQuick\nRectangle {\n" + KEYS.replace("activeFocusOnTab: true", "focusPolicy: " + policy)
            src += "    TapHandler { onTapped: go() }\n}\n"
            want = [("A.qml", 2, "Rectangle with a TapHandler: no focus")] if found else []
            self.assertEqual(run({"A": src}), want, policy)

    def test_comment_marks_and_braces_inside_strings(self):
        # A URL's "//" is no comment, and a "}" in a logged string doesn't end the handler.
        src = (
            'import QtQuick\nRectangle {\n    property string help: "https://example.com"; activeFocusOnTab: true\n'
            '    Keys.onPressed: e => { console.log("}");\n'
            "        if (e.key === Qt.Key_Return || e.key === Qt.Key_Space) go() }\n"
            '    Accessible.role: Accessible.Button\n    Accessible.name: "x"\n'
            "    TapHandler { onTapped: go() }\n}\n"
        )
        self.assertEqual(run({"A": src}), [])

    def test_grouped_attached_properties(self):
        src = (
            "import QtQuick\nRectangle {\n    activeFocusOnTab: true\n"
            "    Keys { onReturnPressed: go(); onSpacePressed: go() }\n"
            '    Accessible { role: Accessible.Button; name: "Call" }\n'
            "    TapHandler { onTapped: go() }\n}\n"
        )
        self.assertEqual(run({"A": src}), [])

    def test_key_navigation_priority_is_no_way_in(self):
        src = "import QtQuick\nRectangle {\n" + KEYS.replace(
            "activeFocusOnTab: true", "KeyNavigation.priority: KeyNavigation.BeforeItem"
        )
        src += "    TapHandler { onTapped: go() }\n}\n"
        self.assertEqual(run({"A": src}), [("A.qml", 2, "Rectangle with a TapHandler: no focus")])

    def test_keys_turned_off_give_no_keys(self):
        files = {
            "Chip": "import QtQuick\nRectangle {\n    id: chip\n" + KEYS + "}\n",
            "A": "import QtQuick\nItem {\n    Rectangle {\n" + KEYS + "        Keys.enabled: false\n"
            "        TapHandler { onTapped: go() }\n    }\n"
            "    Chip {\n        Keys.enabled: false\n        TapHandler { onTapped: go() }\n    }\n}\n",
        }
        self.assertEqual(
            run(files),
            [("A.qml", 3, "Rectangle with a TapHandler: no keys"), ("A.qml", 14, "Chip with a TapHandler: no keys")],
        )

    def test_a_qualified_inline_component_of_another_file(self):
        files = {
            "Parts": "import QtQuick\nItem {\n    component Chip: Rectangle {\n        id: chip\n"
            "        signal clicked()\n" + KEYS.replace("b.clicked()", "chip.clicked()") + "    }\n}\n",
            "A": "import QtQuick\nItem {\n    Parts.Chip { TapHandler { onTapped: go() } }\n"
            "    Parts.Other { TapHandler { onTapped: go() } }\n}\n",
        }
        self.assertEqual(run(files), [("A.qml", 4, "Parts.Other with a TapHandler: no focus, keys, role, name")])

    def test_a_control_through_an_import_qualifier(self):
        src = "import QtQuick\nimport QtQuick.Controls as QQC2\nItem {\n"
        src += "    QQC2.Button { TapHandler { onTapped: go() } }\n}\n"
        self.assertEqual(run({"A": src}), [])

    def test_enter_from_the_component_and_space_from_the_instance(self):
        files = {
            "Act": "import QtQuick\nRectangle {\n    id: act\n    activeFocusOnTab: true\n"
            "    Keys.onReturnPressed: act.go()\n    Accessible.role: Accessible.Button\n"
            '    Accessible.name: "Go"\n}\n',
            "A": "import QtQuick\nItem {\n    Act {\n        Keys.onSpacePressed: go()\n"
            "        TapHandler { onTapped: go() }\n    }\n}\n",
        }
        self.assertEqual(run(files), [])

    def test_qualified_instances_naming_an_exported_component(self):
        parts_qml = (
            "import QtQuick\nItem {\n    component Chip: Rectangle {\n        id: chip\n"
            "        activeFocusOnTab: true\n"
            "        Keys.onReturnPressed: go()\n        Keys.onSpacePressed: go()\n"
            "        Accessible.role: Accessible.Button\n        TapHandler { onTapped: go() }\n    }\n}\n"
        )
        named = 'import QtQuick\nItem {\n    Parts.Chip { Accessible.name: "Call" }\n}\n'
        self.assertEqual(run({"Parts": parts_qml, "A": named}), [])
        unnamed = "import QtQuick\nItem {\n    Parts.Chip {}\n}\n"
        self.assertEqual(
            run({"Parts": parts_qml, "A": named, "B": unnamed}),
            [("Parts.qml", 3, "Rectangle (component Chip) with a TapHandler: no name")],
        )

    def test_a_handler_body_whose_brace_starts_on_the_next_line(self):
        src = (
            "import QtQuick\nRectangle {\n    activeFocusOnTab: true\n    Keys.onPressed: e =>\n"
            "    {\n        if (e.key === Qt.Key_Return || e.key === Qt.Key_Space) go()\n    }\n"
            '    Accessible.role: Accessible.Button\n    Accessible.name: "x"\n'
            "    TapHandler { onTapped: go() }\n}\n"
        )
        self.assertEqual(run({"A": src}), [])

    def test_a_component_whose_every_instance_is_in_a_keyboard_group(self):
        chip = (
            "import QtQuick\nRectangle {\n    id: chip\n    Accessible.role: Accessible.Button\n"
            '    Accessible.name: "Chip"\n    TapHandler { onTapped: go() }\n}\n'
        )
        grouped = "import QtQuick\nRovingRow {\n    Row { Chip {} Chip {} }\n}\n"
        self.assertEqual(run({"Chip": chip, "A": grouped}), [])
        loose = "import QtQuick\nItem {\n    Chip {}\n}\n"
        self.assertEqual(
            run({"Chip": chip, "A": grouped, "B": loose}),
            [("Chip.qml", 2, "Rectangle with a TapHandler: no focus, keys")],
        )

    def test_an_instance_turning_off_its_button_components_keyboard(self):
        chip = "import QtQuick\nRectangle {\n    id: chip\n" + KEYS + "    TapHandler { onTapped: go() }\n}\n"
        uses = (
            "import QtQuick\nItem {\n    Chip {}\n    Chip { activeFocusOnTab: false; Keys.enabled: false }\n"
            "    RovingRow { Chip { activeFocusOnTab: false } }\n}\n"
        )
        self.assertEqual(run({"Chip": chip, "A": uses}), [("A.qml", 4, "Chip (its TapHandler): no focus, keys")])

    def test_a_mouse_area_made_into_a_local_component(self):
        src = (
            "import QtQuick\nItem {\n    component HitArea: MouseArea {}\n"
            "    Rectangle { HitArea { anchors.fill: parent; onClicked: go() } }\n"
            "    Rectangle { HitArea { anchors.fill: parent; hoverEnabled: true } }\n}\n"
        )
        self.assertEqual(run({"A": src}), [("A.qml", 4, "HitArea with a HitArea: no focus, keys, role, name")])

    def test_an_inline_component_declared_inside_a_group_but_used_outside(self):
        parts_qml = (
            "import QtQuick\nFocusScope {\n    // keyboard-group: arrows move between the chips\n"
            "    Keys.onPressed: e => root.keys(e)\n    component Chip: Rectangle {\n"
            '        Accessible.role: Accessible.Button\n        Accessible.name: "Chip"\n'
            "        TapHandler { onTapped: go() }\n    }\n}\n"
        )
        loose = "import QtQuick\nItem {\n    Parts.Chip {}\n}\n"
        self.assertEqual(
            run({"Parts": parts_qml, "A": loose}),
            [("Parts.qml", 5, "Rectangle (component Chip) with a TapHandler: no focus, keys")],
        )
        grouped = "import QtQuick\nRovingRow {\n    Parts.Chip {}\n}\n"
        self.assertEqual(run({"Parts": parts_qml, "A": grouped}), [])

    def test_an_instance_enabling_its_components_click_handler(self):
        src = (
            "import QtQuick\nItem {\n    component HitArea: MouseArea { enabled: false; onClicked: go() }\n"
            "    Rectangle { HitArea { anchors.fill: parent; enabled: true } }\n"
            "    Rectangle { HitArea { anchors.fill: parent } }\n}\n"
        )
        self.assertEqual(run({"A": src}), [("A.qml", 4, "HitArea with a HitArea: no focus, keys, role, name")])

    def test_a_comment_between_a_type_and_its_brace(self):
        for src in (
            "import QtQuick\nRectangle {\n    TapHandler /* click target */ { onTapped: go() }\n}\n",
            "import QtQuick\nRectangle {\n    TapHandler // click target\n    {\n        onTapped: go()\n    }\n}\n",
        ):
            self.assertEqual(run({"A": src}), [("A.qml", 2, "Rectangle with a TapHandler: no focus, keys, role, name")])

    def test_a_trailing_exemption_covers_only_its_own_button(self):
        src = (
            "import QtQuick\nItem {\n"
            "    Rectangle { TapHandler { onTapped: close() } } // keyboard: the backdrop; Esc closes the dialog\n"
            "    Rectangle { TapHandler { onTapped: go() } }\n}\n"
        )
        self.assertEqual(run({"A": src}), [("A.qml", 4, "Rectangle with a TapHandler: no focus, keys, role, name")])

    def test_a_url_before_a_handler_on_the_same_line(self):
        src = (
            "import QtQuick\nItem {\n"
            '    Rectangle { property string help: "https://example.com"; TapHandler { onTapped: go() } }\n}\n'
        )
        self.assertEqual(run({"A": src}), [("A.qml", 3, "Rectangle with a TapHandler: no focus, keys, role, name")])

    def test_an_owner_with_its_keys_off_is_no_group(self):
        src = (
            "import QtQuick\nItem {\n    activeFocusOnTab: true\n    Keys.onLeftPressed: prev()\n"
            "    Keys.enabled: false\n    Rectangle {\n        Accessible.role: Accessible.Button\n"
            '        Accessible.name: "x"\n        TapHandler { onTapped: go() }\n    }\n}\n'
        )
        self.assertEqual(run({"A": src}), [("A.qml", 6, "Rectangle with a TapHandler: no focus, keys")])

    def test_handlers_through_a_qtquick_import_qualifier(self):
        src = (
            "import QtQuick as QQ\nQQ.Item {\n    QQ.Rectangle { QQ.TapHandler { onTapped: go() } }\n"
            "    QQ.MouseArea { onClicked: go() }\n}\n"
        )
        self.assertEqual(
            run({"A": src}),
            [
                ("A.qml", 3, "QQ.Rectangle with a QQ.TapHandler: no focus, keys, role, name"),
                ("A.qml", 4, "QQ.MouseArea with a QQ.MouseArea: no focus, keys, role, name"),
            ],
        )

    def test_an_instance_switching_its_components_keys_back_on(self):
        chip = "import QtQuick\nRectangle {\n    id: chip\n" + KEYS + "    Keys.enabled: false\n}\n"
        uses = "import QtQuick\nItem {\n    Chip {\n        Keys.enabled: true\n"
        uses += "        TapHandler { onTapped: go() }\n    }\n}\n"
        self.assertEqual(run({"Chip": chip, "A": uses}), [])

    def test_a_keyboard_group_made_into_a_component(self):
        group = (
            "import QtQuick\nFocusScope {\n    // keyboard-group: the arrows move between the buttons\n"
            "    Keys.onPressed: e => root.keys(e)\n}\n"
        )
        uses = (
            "import QtQuick\nItem {\n    Group {\n        Rectangle {\n"
            '            Accessible.role: Accessible.Button\n            Accessible.name: "Bold"\n'
            "            TapHandler { onTapped: bold() }\n        }\n    }\n}\n"
        )
        self.assertEqual(run({"Group": group, "A": uses}), [])

    def test_a_button_mask_continued_on_the_next_line(self):
        src = (
            "import QtQuick\nRectangle {\n    TapHandler {\n        acceptedButtons: Qt.RightButton\n"
            "            | Qt.LeftButton\n        onTapped: go()\n    }\n}\n"
        )
        self.assertEqual(run({"A": src}), [("A.qml", 2, "Rectangle with a TapHandler: no focus, keys, role, name")])

    def test_a_mouse_areas_keys_need_its_own_focus(self):
        # Tab focuses the Rectangle; its child MouseArea's key handlers never see the keys.
        src = (
            "import QtQuick\nRectangle {\n    activeFocusOnTab: true\n    Accessible.role: Accessible.Button\n"
            '    Accessible.name: "x"\n    MouseArea {\n        anchors.fill: parent\n'
            "        Keys.onReturnPressed: go()\n        Keys.onSpacePressed: go()\n        onClicked: go()\n    }\n}\n"
        )
        self.assertEqual(run({"A": src}), [("A.qml", 6, "MouseArea with a MouseArea: no keys")])

    def test_a_reusable_tap_handler_is_checked_where_it_is_used(self):
        files = {
            "Tapper": 'import QtQuick\nTapHandler { onTapped: console.log("clicked") }\n',
            "A": "import QtQuick\nItem {\n    Rectangle { Tapper {} }\n}\n",
        }
        self.assertEqual(run(files), [("A.qml", 3, "Rectangle with a Tapper: no focus, keys, role, name")])

    def test_a_reusable_tap_handler_turned_off_where_it_is_used(self):
        files = {
            "Tapper": "import QtQuick\nTapHandler { onTapped: go() }\n",
            "A": "import QtQuick\nItem {\n    Rectangle { Tapper { enabled: false } }\n"
            "    Rectangle { Tapper { acceptedButtons: Qt.RightButton } }\n}\n",
        }
        self.assertEqual(run(files), [])

    def test_keys_forwarded_to_a_child_mouse_area(self):
        src = (
            "import QtQuick\nRectangle {\n    activeFocusOnTab: true\n    Keys.forwardTo: [hit]\n"
            '    Accessible.role: Accessible.Button\n    Accessible.name: "x"\n    MouseArea {\n        id: hit\n'
            "        anchors.fill: parent\n        Keys.onReturnPressed: go()\n        Keys.onSpacePressed: go()\n"
            "        onClicked: go()\n    }\n}\n"
        )
        self.assertEqual(run({"A": src}), [])

    def test_an_inline_tap_handler_definition_is_no_button_where_declared(self):
        src = (
            "import QtQuick\nItem {\n    component Tapper: TapHandler { onTapped: go() }\n"
            "    Rectangle {\n" + KEYS + "        Tapper {}\n    }\n}\n"
        )
        self.assertEqual(run({"A": src}), [])

    def test_an_instance_narrowing_the_focus_policy_to_clicks(self):
        files = {
            "Chip": "import QtQuick\nRectangle {\n    id: chip\n"
            + KEYS.replace("activeFocusOnTab: true", "focusPolicy: Qt.StrongFocus")
            + "}\n",
            "A": "import QtQuick\nItem {\n    Chip {\n        focusPolicy: Qt.ClickFocus\n"
            "        TapHandler { onTapped: go() }\n    }\n}\n",
        }
        self.assertEqual(run(files), [("A.qml", 3, "Chip with a TapHandler: no focus")])

    def test_strings_comments_and_code_braces_are_not_objects(self):
        src = (
            'import QtQuick\nItem {\n    property string s: "Rectangle { TapHandler { onTapped: x() } }"\n'
            "    /* Rectangle { TapHandler { onTapped: x() } } */\n"
            "    function f() { if (Rectangle) { return { a: 1 } } }\n}\n"
        )
        self.assertEqual(run({"A": src}), [])


class Baseline(unittest.TestCase):
    def test_above_fails_and_below_is_a_notice(self):
        self.assertEqual(qk.compare({"a.qml": 2}, {"a.qml": 2}), ("", ""))
        over, under = qk.compare({"a.qml": 2, "b.qml": 1}, {"a.qml": 1, "b.qml": 3, "c.qml": 1})
        self.assertEqual(over, "a.qml: 2 pointer-only buttons, the baseline allows 1")
        self.assertIn("b.qml: 1 pointer-only buttons, the baseline can drop to 1 (it has 3)", under)
        self.assertIn("c.qml: 0 pointer-only buttons, the baseline can drop to 0 (it has 1)", under)

    def test_main_passes_below_the_baseline_and_fails_above(self):
        import contextlib
        import io
        import json
        import tempfile

        current = qk.counts(qk.findings(qk.load_tree()))
        path = next(iter(current))
        keep = qk.BASELINE
        try:
            with tempfile.TemporaryDirectory() as d:
                for bump, rc in ((1, 0), (-1, 1)):
                    qk.BASELINE = os.path.join(d, "baseline.json")
                    with open(qk.BASELINE, "w", encoding="utf-8") as f:
                        json.dump(dict(current, **{path: current[path] + bump}), f)
                    out = io.StringIO()
                    with contextlib.redirect_stdout(out):
                        self.assertEqual(qk.main([]), rc, out.getvalue())
                    self.assertIn("can drop" if bump > 0 else "the baseline allows", out.getvalue())
        finally:
            qk.BASELINE = keep

    def test_the_tree_is_within_its_baseline(self):
        import json

        with open(qk.BASELINE, encoding="utf-8") as f:
            baseline = json.load(f)
        # Nothing above it (below is allowed: a stale PR merged after a button
        # was fixed elsewhere must not turn main red).
        self.assertEqual(qk.compare(qk.counts(qk.findings(qk.load_tree())), baseline)[0], "")


if __name__ == "__main__":
    unittest.main()
