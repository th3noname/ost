#!/usr/bin/env python3
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT

"""A line that starts with "(", "[" or a backtick after a line that ends an
expression belongs to that line: JavaScript adds no semicolon there.

    copilotSent = true
    (copilotHost.item as WebApp).sendFrameMessage(...)

is `copilotSent = true(...)`: no qmllint finding, no syntax error, and the
call never happens (Codex on #929, 2026-12-24: the Copilot pane's prompt and
capabilities were never sent). A cast belongs in a local first:
`const app = copilotHost.item as WebApp`.

A line ending in "}" goes on only if its "{" opened a block (a statement's,
a declaration's, an arrow function's body, a QML object or binding): after an
object literal or a function expression the next line joins it too
(`const options = {}` then `(x).f()` calls the object; Codex on #943).

    tools/lint/asi_paren.py [folder ...]   # default: desktop/qml

prints each such line as file:line and exits 1 if there is any.
"""
import glob
import os
import re
import sys

# A line ending in one of these goes on into the next one by itself: an
# operator, an opening bracket, a comma, a statement's end. (A "}" is
# decided by its "{": see brace_kinds.)
CONTINUES = re.compile(r"(?:[;{(\[,:?=&|+\-*/<>!%^~]|=>|\breturn|\belse)$")
# Before a "{" that opens a value (an object literal), not a block.
VALUE_BEFORE = re.compile(r"(?:[=(\[,?&|!+\-*/%<>~^]|\breturn|\bcase|\byield|\bawait|\bnew"
                          r"|\bin|\bof|\btypeof|\bvoid|\bdelete)$")
# A QML binding or a JavaScript label: "name: {" opens a block.
BINDING = re.compile(r"(?:^|[;{}])\s*[A-Za-z_$][\w.$]*\s*:$")
# A control statement's head: the next line is its body.
HEAD = re.compile(r"^(?:\}\s*)?(?:else\s+)?(?:if|for|while|switch|catch|with)\b.*\)$")


def opens_value(before, stack):
    """Whether a "{" after `before` (the code before it, stripped) opens a
    value: an object literal, or a function expression's body. Else it opens
    a block: a statement's, a declaration's, an arrow function's body or a
    QML object's, after which a line starting with "(" is a statement."""
    if before.endswith("=>"):
        return False
    if before.endswith(")"):
        # The head before its "(": `function f(a)` in a value position is a
        # function expression; `if (x)`, `function f() {` as a statement, a
        # method or a handler opens a block.
        depth, i = 0, len(before) - 1
        while i >= 0:
            depth += {")": 1, "(": -1}.get(before[i], 0)
            if depth == 0:
                break
            i -= 1
        head = before[:i].rstrip()
        m = re.search(r"\bfunction\s*\*?\s*[\w$]*$", head)
        if not m:
            return False
        lead = head[:m.start()].rstrip()
        return bool(VALUE_BEFORE.search(lead)) or lead.endswith(":")
    if before.endswith(":"):
        # Inside an object literal, or a ternary's second value; a QML
        # binding's or a label's "name: {" is a block.
        if stack and stack[-1]:
            return True
        return not BINDING.search(before)
    return bool(VALUE_BEFORE.search(before)) or not before


def brace_kinds(lines):
    """For each line of code (comments already out): whether the last "}"
    on it closed a value ("{" opened an object literal or a function
    expression), so that a line after it can join it. Strings are skipped."""
    out, stack, seen = [], [], ""
    for code in lines:
        last, i, n = None, 0, len(code)
        while i < n:
            c = code[i]
            if c in "\"'`":
                j = i + 1
                while j < n and code[j] != c:
                    j += 2 if code[j] == "\\" else 1
                seen += code[i:j + 1]
                i = j + 1
                continue
            if c == "{":
                before = seen.rstrip()
                stack.append(opens_value(before, stack))
            elif c == "}":
                last = stack.pop() if stack else False
            seen += c
            i += 1
        seen = seen[-400:] + " "
        out.append(last)
    return out


def hazards(text):
    """[(line number, previous code, this line's code)] for each line of
    QML or JavaScript `text` that starts with "(", "[" or "`" right after a
    line that ends an expression."""
    codes = []
    in_comment = False
    for line in text.split("\n"):
        code = line.strip()
        if in_comment:
            if "*/" in code:
                in_comment = False
                code = code.split("*/", 1)[1].strip()
            else:
                code = ""
        elif code.startswith("/*"):
            in_comment = "*/" not in code
            code = ""
        code = re.sub(r"\s+//.*$", "", code)
        codes.append("" if code.startswith("//") else code)
    value_end = brace_kinds(codes)
    found, prev, prev_value = [], "", False
    for n, code in enumerate(codes, 1):
        if not code:
            continue
        if code[0] in "([`" and prev and not HEAD.match(prev) and (
                (prev.endswith("}") and prev_value) or (not prev.endswith("}") and not CONTINUES.search(prev))):
            found.append((n, prev, code))
        prev, prev_value = code, value_end[n - 1]
    return found


def main(argv):
    folders = argv or ["desktop/qml"]
    hits = []
    for folder in folders:
        for ext in ("qml", "js", "mjs"):
            for path in sorted(glob.glob(os.path.join(folder, "**", "*." + ext), recursive=True)):
                with open(path, encoding="utf-8", errors="replace") as f:
                    for n, prev, code in hazards(f.read()):
                        hits.append(f"{path}:{n}: {code[:70]!r} joins {prev[-50:]!r}")
    if hits:
        print("\n".join(hits))
        print(f"asi_paren: {len(hits)} line(s) that JavaScript joins to the line before; "
              "put the cast or the bracket in a local first (const app = x as T)")
        return 1
    print(f"asi_paren: no line joins the one before it ({', '.join(folders)})")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
