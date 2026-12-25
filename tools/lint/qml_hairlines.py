#!/usr/bin/env python3
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
"""Hairlines drawn thinner than a device pixel (TASK-0731).

Most of OST's dividers are filled Rectangles 0.67 tall (or wide): one device
pixel at 150 %, where they were measured. At 100 % a 0.67 rectangle at a y
whose fraction lies between .5 and .83 covers no pixel centre and is not
drawn at all (Settings > App permissions showed one of its fifteen row
dividers). Theme's `tableBorder` is the shared value: one device pixel at any
scale (`Math.max(0.67, 1 / devicePixelRatio)`).

A finding is a size property (`width`, `height`, `implicitWidth`,
`implicitHeight`, not `border.width`) given a bare literal between 0 and 1
(`height: 0.67`, not `height: 0.67 + 8`), or given one as a branch of a
choice (`height: field.activeFocus ? 2 : 0.67`, an input's line at rest). A size that is meant to be sub-pixel
(a spacer, a drawn glyph) is exempt with a comment on its line or the line
above it:

    // hairline: <why it isn't a line>

A few 0.67 lines stay for now (the baseline's): all of PostThread.qml's
and SearchSuggest.qml's, and one each in ChatList.qml and MeetingForm.qml.
They sit in delegates that still read the theme unqualified, so a
tableBorder read there would add a qmllint finding. Each file's qmllint
round (typed, Bound delegates) moves them to tableBorder and lowers this
baseline.

The count per file may only shrink: tools/lint/qml-hairlines-baseline.json
holds each file's count, and a file above it (or a file not in it with any)
fails. A file below it only gets a notice (`--update` lowers the baseline), so
a PR that removes some doesn't turn main's Lint red for the next one.

--fix rewrites each `0.67` finding to the theme's `tableBorder`, read the way
the same scope (the file's root, or an inline component) already reads its
theme (`root.th.tableBorder`, `dlg.ui.tableBorder`; a file that reads the bare
`theme` gets `theme.tableBorder`), and lists those it can't place. It can be
run again on a newer tree; it changes nothing else.

Usage: tools/lint/qml_hairlines.py            check against the baseline
       tools/lint/qml_hairlines.py --report   every finding, and the count by file
       tools/lint/qml_hairlines.py --update   write the baseline from the tree
       tools/lint/qml_hairlines.py --fix [files...]
"""

import argparse
import collections
import glob
import json
import os
import re
import sys

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
QML = os.path.join(ROOT, "desktop", "qml")
BASELINE = os.path.join(ROOT, "tools", "lint", "qml-hairlines-baseline.json")

# `height: 0.67` and the like: a bare literal under 1, not part of a sum.
SIZE = re.compile(r"(?<![\w.])(implicitHeight|implicitWidth|height|width)(\s*:\s*)(0?\.\d+)(?![\d.])(?!\s*[-+*/%?])")
# `height: field.activeFocus ? 2 : 0.67`: a literal under 1 as a branch of a
# choice in a size property (after its `?` or `:`, in the same statement).
CHOICE = re.compile(
    r"(?<![\w.])(implicitHeight|implicitWidth|height|width)(\s*:[^;{}]*?[?:]\s*\(?\s*)"
    r"(0?\.\d+)(?![\d.])(?!\s*[-+*/%?])"
)
EXEMPT = re.compile(r"//\s*hairline:\s*(\S.*)?$")
INLINE = re.compile(r"^(\s*)component\s+\w+\s*:\s*[A-Z][\w.]*\s*\{\s*$")
THEME_DECL = re.compile(r"\bproperty\s+Theme\s+(\w+)\b")


def code_part(line):
    """The line with string contents blanked and a trailing // comment cut
    (the same length up to the comment, so match offsets stay the line's)."""
    out, quote, i = [], None, 0
    while i < len(line):
        ch = line[i]
        if quote:
            if ch == "\\" and i + 1 < len(line):
                out.append("  ")
                i += 2
                continue
            if ch == quote:
                quote = None
                out.append(ch)
            else:
                out.append(" ")
        elif ch in "\"'`":
            quote = ch
            out.append(ch)
        elif line.startswith("//", i):
            break
        else:
            out.append(ch)
        i += 1
    return "".join(out)


def findings(lines):
    """[(line index, match, exempt reason or None)] for a file's lines."""
    out = []
    for i, ln in enumerate(lines):
        code = code_part(ln)
        seen = set()
        for m in [*SIZE.finditer(code), *CHOICE.finditer(code)]:
            if not 0 < float(m.group(3)) < 1 or m.start(3) in seen:
                continue
            seen.add(m.start(3))
            above = lines[i - 1].strip() if i > 0 else ""
            ex = EXEMPT.search(ln) or (EXEMPT.search(above) if above.startswith("//") else None)
            out.append((i, m, ex.group(1) if ex and ex.group(1) else ("" if ex else None)))
    # In the line's order, so --fix can rewrite from the end of each line.
    out.sort(key=lambda f: (f[0], f[1].start(3)))
    return out


def qml_files():
    return sorted(glob.glob(os.path.join(QML, "**", "*.qml"), recursive=True))


def rel(path):
    return os.path.relpath(path, ROOT).replace(os.sep, "/")


def counts():
    """{file: count of findings not exempt}, and the exemptions without a reason."""
    c, bad = {}, []
    for f in qml_files():
        lines = open(f, encoding="utf-8").read().split("\n")
        n = 0
        for i, _m, why in findings(lines):
            if why is None:
                n += 1
            elif why == "":
                bad.append(f"{rel(f)}:{i + 1}: a `// hairline:` exemption needs its reason")
        if n:
            c[rel(f)] = n
    return c, bad


def scopes(lines):
    """[(first, last)] of the file's inline components, and the line ranges
    each one's own code covers (innermost scopes win)."""
    out = []
    for i, ln in enumerate(lines):
        m = INLINE.match(ln)
        if not m:
            continue
        end = re.compile(rf"^{m.group(1)}\}}\s*$")
        close = next((j for j in range(i + 1, len(lines)) if end.match(lines[j])), None)
        if close is not None:
            out.append((i, close))
    return out


def scope_of(i, comps):
    """The innermost inline component holding line i, else None (the root)."""
    best = None
    for a, b in comps:
        if a < i <= b and (best is None or a > best[0]):
            best = (a, b)
    return best


def accessor(lines, i, comps, names, untyped):
    """How line i's scope reads its theme: the most used `<id>.<alias>` there."""
    sc = scope_of(i, comps)
    a, b = sc if sc else (0, len(lines) - 1)
    inner = [c for c in comps if c != sc and a < c[0] and c[1] <= b]
    pat = re.compile(r"(?<![\w.$])((?:\w+\.)?(?:" + "|".join(map(re.escape, names)) + r"))\.\w")
    seen = collections.Counter()
    for j in range(a, b + 1):
        if any(x <= j <= y for x, y in inner):
            continue
        for m in pat.finditer(code_part(lines[j])):
            seen[m.group(1)] += 1
    if seen:
        return seen.most_common(1)[0][0]
    if untyped and re.search(r"(?<![\w.])theme\.\w", "\n".join(code_part(x) for x in lines[a:b + 1])):
        return "theme"
    return None


def fix(path):
    """Rewrite a file's 0.67 findings; returns (changed, [lines it couldn't place])."""
    text = open(path, encoding="utf-8").read()
    lines = text.split("\n")
    comps = scopes(lines)
    names = sorted(set(THEME_DECL.findall(text)) | {"th", "thm"})
    untyped = bool(re.search(r"(?<![\w.])theme\.\w", text))
    left, changed = [], 0
    for i, m, why in reversed(findings(lines)):
        if why is not None or m.group(3).lstrip("0") != ".67":
            continue
        acc = accessor(lines, i, comps, names, untyped)
        if not acc:
            left.append(f"{rel(path)}:{i + 1}: no theme read in its scope to follow")
            continue
        ln = lines[i]
        lines[i] = ln[:m.start(3)] + f"{acc}.tableBorder" + ln[m.end(3):]
        changed += 1
    if changed:
        with open(path, "w", encoding="utf-8") as f:
            f.write("\n".join(lines))
    return changed, list(reversed(left))


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    g = ap.add_mutually_exclusive_group()
    g.add_argument("--report", action="store_true")
    g.add_argument("--update", action="store_true")
    g.add_argument("--fix", action="store_true")
    ap.add_argument("files", nargs="*")
    a = ap.parse_args(argv)
    if a.fix:
        total, left = 0, []
        for f in (a.files or qml_files()):
            n, cant = fix(os.path.abspath(f))
            total += n
            left += cant
        print(f"qml_hairlines: {total} hairlines now read the theme's tableBorder")
        for x in left:
            print(f"  left as is: {x}")
        return 0
    c, bad = counts()
    if a.update:
        with open(BASELINE, "w", encoding="utf-8") as f:
            json.dump(c, f, indent=1, sort_keys=True)
            f.write("\n")
        print(f"qml_hairlines: baseline written, {sum(c.values())} in {len(c)} files")
        return 0
    if a.report:
        for f in qml_files():
            lines = open(f, encoding="utf-8").read().split("\n")
            for i, m, why in findings(lines):
                if why is None:
                    print(f"{rel(f)}:{i + 1}: {m.group(1)}: {m.group(3)}")
        for f, n in sorted(c.items(), key=lambda x: -x[1]):
            print(f"{n:4} {f}")
        print(f"qml_hairlines: {sum(c.values())} in {len(c)} files")
        return 0
    base = json.load(open(BASELINE, encoding="utf-8")) if os.path.exists(BASELINE) else {}
    fails = list(bad)
    for f, n in sorted(c.items()):
        if n > base.get(f, 0):
            fails.append(f"{f}: {n} sub-pixel sizes (baseline {base.get(f, 0)}): use the theme's tableBorder "
                         "for a line, or mark a size that isn't one `// hairline: <why>`")
    lower = [f"{f}: {c.get(f, 0)} (baseline {n})" for f, n in sorted(base.items()) if c.get(f, 0) < n]
    if lower:
        more = f"; and {len(lower) - 10} more" if len(lower) > 10 else ""
        print("qml_hairlines: notice: fewer than the baseline (tools/lint/qml_hairlines.py --update lowers it): "
              + "; ".join(lower[:10]) + more)
    for x in fails:
        print(f"qml_hairlines: {x}")
    if fails:
        return 1
    print(f"qml_hairlines: {sum(c.values())} in {len(c)} files, none above the baseline")
    return 0


if __name__ == "__main__":
    sys.exit(main())
