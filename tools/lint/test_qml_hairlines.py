# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
"""tools/lint/qml_hairlines.py: what counts as a sub-pixel size, its exemption,
and the rewrite to the theme's tableBorder (TASK-0731)."""

import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import qml_hairlines as h  # noqa: E402


def found(text):
    return [(i, m.group(1), m.group(3), why) for i, m, why in h.findings(text.split("\n"))]


class Findings(unittest.TestCase):
    def test_a_bare_sub_pixel_size_is_one(self):
        self.assertEqual(found("Rectangle { width: parent.width; height: 0.67; color: root.th.divider }"),
                         [(0, "height", "0.67", None)])
        self.assertEqual(found("Rectangle { width: .5 }"), [(0, "width", ".5", None)])
        self.assertEqual(found("implicitHeight: 0.67"), [(0, "implicitHeight", "0.67", None)])

    def test_borders_sums_and_whole_sizes_are_not(self):
        for t in ("border.width: 0.67", "height: 0.67 + 8 + headerH", "height: 1", "width: 10.67",
                  "opacity: 0.67", "height: 0.67 * dpr", "radius: 0.48", "// height: 0.67",
                  'text: "height: 0.67"'):
            self.assertEqual(found(t), [], t)

    def test_a_sub_pixel_branch_of_a_choice_is_one(self):
        self.assertEqual(found("Rectangle { height: field.activeFocus ? 2 : 0.67; radius: 1 }"),
                         [(0, "height", "0.67", None)])
        self.assertEqual(found("height: rename ? 0 : (focused ? 2 : 0.67)"), [(0, "height", "0.67", None)])
        self.assertEqual(found("height: header + (grid ? 0.67 : 0)"), [(0, "height", "0.67", None)])
        for t in ("x: (row.checked ? 20.67 : 0.67) + 9", "height: wide ? 33 : 32", "border.width: hc ? 0.67 : 0",
                  "height: a ? 2 : 0.67 * dpr", "width: open ? 1 : 0; opacity: busy ? 1 : 0.5"):
            self.assertEqual(found(t), [], t)

    def test_an_exemption_needs_its_reason(self):
        self.assertEqual(found("Item { width: 0.1; height: 1 } // hairline: a spacer, not a line"),
                         [(0, "width", "0.1", "a spacer, not a line")])
        self.assertEqual(found("// hairline: a drawn glyph's stroke\nRectangle { width: 0.95 }"),
                         [(1, "width", "0.95", "a drawn glyph's stroke")])
        self.assertEqual(found("Rectangle { width: 0.95 } // hairline:"), [(0, "width", "0.95", "")])


class Fix(unittest.TestCase):
    def run_fix(self, text):
        with tempfile.NamedTemporaryFile("w", suffix=".qml", delete=False, encoding="utf-8") as f:
            f.write(text)
        try:
            n, left = h.fix(f.name)
            return open(f.name, encoding="utf-8").read(), n, left
        finally:
            os.unlink(f.name)

    def test_it_reads_the_theme_as_its_scope_does(self):
        src = ("Item {\n    id: root\n    readonly property Theme th: theme\n"
               "    Rectangle { height: 0.67; color: root.th.divider }\n"
               "    component Row: Item {\n        id: row\n        readonly property Theme th: theme\n"
               "        Rectangle { width: 0.67; color: row.th.stroke }\n    }\n}\n")
        out, n, left = self.run_fix(src)
        self.assertEqual((n, left), (2, []))
        self.assertIn("Rectangle { height: root.th.tableBorder; color: root.th.divider }", out)
        self.assertIn("Rectangle { width: row.th.tableBorder; color: row.th.stroke }", out)

    def test_it_fixes_a_choice_and_a_bare_size_on_one_line(self):
        src = ("Item {\n    id: root\n    readonly property Theme th: theme\n"
               "    Rectangle { width: 0.67; height: f.activeFocus ? 2 : 0.67; color: root.th.stroke }\n}\n")
        out, n, left = self.run_fix(src)
        self.assertEqual((n, left), (2, []))
        self.assertIn("Rectangle { width: root.th.tableBorder; height: f.activeFocus ? 2 : root.th.tableBorder;", out)

    def test_an_untyped_file_reads_the_bare_theme(self):
        out, n, _ = self.run_fix("Item {\n    Rectangle { height: 0.67; color: theme.divider }\n}\n")
        self.assertEqual(n, 1)
        self.assertIn("height: theme.tableBorder", out)

    def test_it_leaves_what_it_cant_place_and_what_isnt_a_line(self):
        src = ("Item {\n    Rectangle { height: 0.67; color: \"red\" }\n"
               "    Item { width: 0.1 } // hairline: a spacer\n    Rectangle { width: 0.5 }\n}\n")
        out, n, left = self.run_fix(src)
        self.assertEqual(n, 0)
        self.assertEqual(len(left), 1)
        self.assertEqual(out, src)

    def test_it_can_run_again(self):
        src = ("Item {\n    id: root\n    readonly property Theme th: theme\n"
               "    Rectangle { height: 0.67; color: root.th.divider }\n}\n")
        once, _, _ = self.run_fix(src)
        twice, n, left = self.run_fix(once)
        self.assertEqual((twice, n, left), (once, 0, []))


class Baseline(unittest.TestCase):
    def test_the_tree_is_within_its_baseline(self):
        self.assertEqual(h.main([]), 0)


if __name__ == "__main__":
    unittest.main()
