# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT

"""Tests for tools/lint/asi_paren.py (TASK-1106)."""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(__file__))
import asi_paren  # noqa: E402

# SearchView.qml as #929 first had it (Codex's P2): the cast's line joined
# the assignment before it, so the prompt was never sent.
SEARCH_VIEW_929 = """    function sendCopilotPrompt() {
        if (!copilotLaunch || !copilotHost.item || copilotSent) return
        copilotSent = true
        (copilotHost.item as WebApp).sendFrameMessage("updatePromptInputData", [copilotLaunch.prompt])
    }
"""

# The same as merged: the cast in a local first.
SEARCH_VIEW_FIXED = """    function sendCopilotPrompt() {
        const app = copilotHost.item as WebApp
        if (!copilotLaunch || !app || copilotSent) return
        copilotSent = true
        app.sendFrameMessage("updatePromptInputData", [copilotLaunch.prompt])
    }
"""


class AsiParen(unittest.TestCase):
    def test_the_929_line_is_found(self):
        found = asi_paren.hazards(SEARCH_VIEW_929)
        self.assertEqual([n for n, _, _ in found], [4])
        self.assertEqual(found[0][1], "copilotSent = true")

    def test_the_fix_is_clean(self):
        self.assertEqual(asi_paren.hazards(SEARCH_VIEW_FIXED), [])

    def test_brackets_and_backticks_too(self):
        self.assertEqual(len(asi_paren.hazards("const a = b\n[1, 2].forEach(f)\n")), 1)
        self.assertEqual(len(asi_paren.hazards("const a = b\n`x`.length\n")), 1)

    def test_lines_that_go_on_are_not_hazards(self):
        for prev in ("const a = b;", "f(", "x = [", "a ? b :", "const s = a +", "items.map(x =>",
                     "if (on)", "} else if (x)", "for (const k of keys)", "while (i < n)", "return",
                     "} else", "foo({", "x = y ||"):
            self.assertEqual(asi_paren.hazards(prev + "\n(z).f()\n"), [], prev)

    def test_a_value_ending_in_a_brace_joins(self):
        # Codex on #943: an object literal or a function expression ends the
        # line, and the next one calls it.
        for src in ("const options = {}\n(console).log(\"sent\")\n",
                    "const options = { a: 1,\n    b: 2 }\n(x).f()\n",
                    "x = cond ? {} : { a: 1 }\n(x).f()\n",
                    "const f = function () {\n    return 1\n}\n(x).f()\n",
                    "const g = function named(a) { return a }\n[1, 2].forEach(g)\n",
                    "function make() {\n    return {\n        a: 1\n    }\n    (x).f()\n}\n",
                    "const o = { f() {\n    return 1\n} }\n(x).f()\n",
                    "list.push({ a: 1 }); y = { b: 2 }\n`t`.length\n"):
            self.assertEqual(len(asi_paren.hazards(src)), 1, src)

    def test_a_block_ending_in_a_brace_does_not(self):
        for src in ("if (a) {\n    b()\n}\n(x).f()\n",
                    "} else {\n    b()\n}\n(x).f()\n",
                    "function f(a) {\n    return a\n}\n(x).f()\n",
                    "const h = () => {\n    b()\n}\n(x).f()\n",
                    "try {\n    b()\n} catch (e) {\n    c()\n}\n(x).f()\n",
                    "onClicked: {\n    b()\n}\n(x).f()\n",
                    "Item {\n    id: a\n}\n(x).f()\n",
                    "for (const k of keys) {\n    b(k)\n}\n[1].forEach(f)\n",
                    "const s = \"{\"\nif (a) {\n}\n(x).f()\n"):
            self.assertEqual(asi_paren.hazards(src), [], src)

    def test_a_block_end_and_comments(self):
        # A "}" ends a statement; comments between don't count as the line before.
        self.assertEqual(asi_paren.hazards("}\n(x).f()\n"), [])
        self.assertEqual(len(asi_paren.hazards("a = b\n// a note\n(x).f()\n")), 1)
        self.assertEqual(asi_paren.hazards("a = b;\n/* a\n note */\n(x).f()\n"), [])
        self.assertEqual(asi_paren.hazards("a = b // why\n// more\n"), [])


if __name__ == "__main__":
    unittest.main()
