#!/usr/bin/env python3
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT

"""Tests that read QML as text, checked against a rename.

About 50 Rust tests (include_str!, .contains) and many node tests
(readFileSync, indexOf, includes) read QML files as text. A rename that
changes no behaviour makes them fail: #929 renamed backend reads to the
Backends registry and two account_files.rs asserts went red; lint round 3c
did the same to four node tests. qmllint and the QML tests don't see it;
only harness-tests or the node tests do, late.

For each .rs, .mjs or .js test that names QML files, this lists every string
literal (8 characters or more) that one of those QML files had at the base
and no longer has. A literal still in another QML file the test names is
only a notice: it may be that file's (backend_identity_mask_tests.rs lists
Main.qml's names next to CallWindow.qml's).

    tools/lint/qml_text_strings.py            # against the merge base with origin/main
    tools/lint/qml_text_strings.py --base REV # against REV

A string the test checks is ABSENT (`!card.contains(..)`, `!s.includes(..)`,
assert.doesNotMatch, `indexOf(..) < 0`, `.find(..).is_none()`) is skipped: the
rename that removed it makes that test pass. One in a check with another "!"
is a notice, not a hit.

Exit 1 when a literal is gone, else 0. Fix such a test by the new spelling,
never by a looser check.
"""
import argparse
import glob
import os
import re
import subprocess
import sys
import warnings

warnings.simplefilter("ignore", DeprecationWarning)  # a \d in a test's regular expression literal

def unescape(raw):
    """A literal's text with its escapes read, or as written if they don't read."""
    if "\\" not in raw:
        return raw
    try:
        return raw.encode().decode("unicode_escape")
    except UnicodeDecodeError:
        return raw


def line_end(src, i):
    """The offset of the newline at or after i, or the end of src."""
    j = src.find("\n", i)
    return len(src) if j < 0 else j


def comment_end(src, i):
    """The offset after the block comment that starts at i."""
    j = src.find("*/", i + 2)
    return len(src) if j < 0 else j + 2


def rust_literals(src):
    """(offset, text) of each Rust string literal; skips comments, char literals and lifetimes,
    and reads raw strings, so a quote in a doc comment cannot shift the pairing."""
    i, n = 0, len(src)
    while i < n:
        c = src[i]
        if src.startswith("//", i):
            i = line_end(src, i)
        elif src.startswith("/*", i):
            i = comment_end(src, i)
        elif c == "r" and (i == 0 or not (src[i - 1].isalnum() or src[i - 1] == "_")) and re.match(r'r#*"', src[i:]):
            hashes = re.match(r'r(#*)"', src[i:]).group(1)
            start = i + 2 + len(hashes)
            end = src.find('"' + hashes, start)
            end = n if end < 0 else end
            yield start, src[start:end]
            i = end + 1 + len(hashes)
        elif c == '"':
            j = i + 1
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            # A line continuation (a backslash at a line's end) vanishes in Rust.
            yield i + 1, unescape(re.sub(r"\\\n\s*", "", src[i + 1:j]))
            i = j + 1
        elif c == "'":
            m = re.match(r"'(?:\\.[^']*|[^'\\])'", src[i:])
            i += m.end() if m else 1
        else:
            i += 1


# Where a "/" starts a regular expression literal rather than dividing: after
# one of these, or after a keyword that takes an operand.
REGEX_AFTER = "(,=:[!&|?{};+-*%<>~^"
REGEX_KEYWORD = re.compile(r"(?:return|typeof|case|in|of)\s*$")


def js_quoted(src, i):
    """(text, end) of the quoted string that starts at i."""
    j = i + 1
    while j < len(src) and src[j] != src[i] and src[j] != "\n":
        j += 2 if src[j] == "\\" else 1
    return unescape(src[i + 1:j]), j + 1


def js_template(src, i):
    """([(offset, text)] of the literal parts, end) of the template that starts at i."""
    n, parts = len(src), []
    j = seg = i + 1
    while j < n and src[j] != "`":
        if src[j] == "\\":
            j += 2
        elif src.startswith("${", j):
            parts.append((seg, src[seg:j]))
            depth, j = 1, j + 2
            while j < n and depth:
                depth += {"{": 1, "}": -1}.get(src[j], 0)
                j += 1
            seg = j
        else:
            j += 1
    parts.append((seg, src[seg:j]))
    return parts, j + 1


def js_regex_end(src, i):
    """The offset after the regular expression literal that starts at i."""
    j, in_class = i + 1, False
    while j < len(src) and src[j] != "\n":
        if src[j] == "\\":
            j += 2
            continue
        if src[j] == "[":
            in_class = True
        elif src[j] == "]":
            in_class = False
        elif src[j] == "/" and not in_class:
            break
        j += 1
    return j + 1


def js_literals(src):
    """(offset, text) of each string literal and template segment in JavaScript; skips comments and
    regular expression literals (a / where an operand starts)."""
    i, n, prev = 0, len(src), "("
    while i < n:
        c = src[i]
        if src.startswith("//", i):
            i = line_end(src, i)
        elif src.startswith("/*", i):
            i = comment_end(src, i)
        elif c in "\"'":
            text, end = js_quoted(src, i)
            yield i + 1, text
            i, prev = end, "a"
        elif c == "`":
            parts, i = js_template(src, i)
            yield from parts
            prev = "a"
        elif c == "/" and (prev in REGEX_AFTER or REGEX_KEYWORD.search(src[max(0, i - 8):i])):
            i, prev = js_regex_end(src, i), "a"
        else:
            if not c.isspace():
                prev = "a" if (c.isalnum() or c in "_$)]") else c
            i += 1


QML_NAME = re.compile(r"([A-Za-z0-9_]+\.(?:qml|mjs))\b")
TESTS = ("desktop/**/*.rs", "src/**/*.rs", "tools/**/*.rs",
         "desktop/tests/**/*.mjs", "desktop/tests/**/*.js", "tools/**/*.mjs", "tools/**/*.js")


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def default_base():
    """The PR's base: the first parent of a merge commit (CI checks out the
    PR merged onto its base), else the merge base with origin/main, else the
    parent commit (as tools/lint/task_refs.py)."""
    parents = git("rev-list", "--parents", "-n", "1", "HEAD").split()
    if len(parents) > 2:
        return parents[1]
    try:
        return git("merge-base", "HEAD", "origin/main").strip()
    except subprocess.CalledProcessError:
        return "HEAD^"


# A test that asserts a string is ABSENT (Codex on #943): a rename that
# removed the old spelling makes it pass, so the string isn't "lost".
NEGATED_CALL = re.compile(r"(?<![\w])!\s*\(?[^!;{}&|,?]*?\.\s*"
                          r"(?:contains|includes|starts_with|ends_with|startsWith|endsWith|is_match|test)\s*\(\s*&?$")
ABSENCE_ASSERT = re.compile(r"\b(?:doesNotMatch|notMatch|doesNotInclude|notInclude|not\.toMatch|not\.toContain)"
                            r"\s*\([^;]*$")
ABSENT_AFTER = re.compile(r"\s*\)\s*(?:<\s*0|={2,3}\s*-1|\.is_none\(\)|,\s*false\b|,\s*-1\b)")


def literal_end(src, offset):
    """The offset after the literal whose text starts at `offset`."""
    d = src[offset - 1:offset]
    if d == "/":
        end = js_regex_end(src, offset - 1)
        return end
    if d == '"':
        hashes = len(src[:offset - 1]) - len(src[:offset - 1].rstrip("#"))
        if hashes or src[offset - 2:offset - 1] == "r":
            close = '"' + "#" * hashes
            j = src.find(close, offset)
            return len(src) if j < 0 else j + len(close)
    j = offset
    while j < len(src) and src[j] != d and src[j] != "\n":
        j += 2 if src[j] == "\\" else 1
    return j + 1


def absence(src, offset):
    """"absent" when the literal at `offset` is inside a check that the
    string is NOT there (`!s.contains(..)`, `!s.includes(..)`,
    assert.doesNotMatch, `indexOf(..) < 0` or `, -1)`, `.find(..).is_none()`), "doubt"
    when its statement holds a "!" otherwise, else None."""
    before = re.sub(r"(?:\br#*)?[\"'`/]$", "", src[max(0, offset - 400):offset])
    stmt = re.split(r"[;{}]", before)[-1]
    if NEGATED_CALL.search(stmt) or ABSENCE_ASSERT.search(stmt):
        return "absent"
    if ABSENT_AFTER.match(src, literal_end(src, offset)):
        return "absent"
    if re.search(r"(?<![\w])!(?!=)", stmt):
        return "doubt"
    return None


def lost(test_path, test_src, now, then):
    """([hits], [notices]) for one test file: `now(name)` and `then(name)`
    give a QML file's text in this tree and at the base."""
    names = sorted(set(QML_NAME.findall(test_src)))
    if not names:
        return [], []
    lexer = rust_literals if test_path.endswith(".rs") else js_literals
    hits, notices = [], []
    for offset, text in lexer(test_src):
        if len(text) < 8:
            continue
        gone = [n for n in names if text in then(n) and text not in now(n)]
        if not gone:
            continue
        kept = [n for n in names if text in now(n)]
        line_no = test_src[:offset].count("\n") + 1
        line = f"{test_path}:{line_no}: {text[:100]!r} (gone from {', '.join(gone)}"
        how = absence(test_src, offset)
        if how == "absent":
            continue
        if kept:
            notices.append(line + f"; still in {', '.join(kept)})")
        elif how == "doubt":
            notices.append(line + "; its check has a \"!\": an absence check? look)")
        else:
            hits.append(line + ")")
    return hits, notices


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--base", help="compare against this revision")
    a = ap.parse_args(argv)
    base = a.base or default_base()
    paths = {os.path.basename(p): p for p in glob.glob("desktop/qml/**/*", recursive=True)
             if p.endswith((".qml", ".mjs"))}
    here, there = {}, {}

    def now(n):
        if n not in here:
            here[n] = open(paths[n], encoding="utf-8", errors="replace").read() if n in paths else ""
        return here[n]

    def then(n):
        if n not in there:
            r = subprocess.run(["git", "show", f"{base}:{paths.get(n, 'desktop/qml/' + n)}"], capture_output=True)
            there[n] = r.stdout.decode(errors="replace") if r.returncode == 0 else ""
        return there[n]

    tests = sorted({p for pattern in TESTS for p in glob.glob(pattern, recursive=True)})
    hits, notices = [], []
    for path in tests:
        with open(path, encoding="utf-8", errors="replace") as f:
            h, n = lost(path, f.read(), now, then)
        hits += h
        notices += n
    for line in notices:
        print("notice: " + line)
    if hits:
        print("\n".join(hits))
        print(f"qml_text_strings: {len(hits)} test string(s) a QML file no longer has (against {base[:12]}); "
              "fix the test by the new spelling")
        return 1
    print(f"qml_text_strings: every QML string the tests read is still there (against {base[:12]})")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
