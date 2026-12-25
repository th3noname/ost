#!/usr/bin/env python3
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
"""Changelog fragments: each change brings its own file in changelog.d/
instead of a line in CHANGELOG.md's Unreleased section, which every pull
request used to edit at the same spot (the biggest source of merge
conflicts, 2026-12-17).

A fragment is changelog.d/<id>.<section>.md:
  <id>       the pull request's number or the task's id (123, TASK-0827);
             letters, digits and "-"
  <section>  added, changed, deprecated, removed, fixed or security (Keep a
             Changelog's sections)
Its text is the entry as CHANGELOG.md writes it: a Markdown list item
("- Calls: ..."), its further lines indented two spaces, wrapped at 76
columns; several items are several entries. Text without the "- " becomes
one item.

Usage:
  tools/ci/changelog.py check [--base REV]
      CI (a pull request into main): the fragments are well formed; the
      pull request adds nothing to CHANGELOG.md's Unreleased section (it adds
      a fragment instead); and a pull request that changes the version has
      assembled the fragments. REV defaults to the pull request's base: the
      first parent of the merge commit CI tests, else the merge base with
      origin/main.
  tools/ci/changelog.py preview [VERSION]
      print the section the fragments (and anything still in Unreleased)
      would make, changing nothing
  tools/ci/changelog.py assemble VERSION [--date YYYY-MM-DD]
      at release: write CHANGELOG.md's "## [VERSION] - DATE" section under
      Unreleased from the fragments and Unreleased's own entries (each
      section in Keep a Changelog's order; entries already in Unreleased
      first, then the fragments by pull request number, then by task;
      duplicates once), empty Unreleased, and delete the fragments
  tools/ci/changelog.py released [--warn]
      release.yml's version job: a tag's tree has no fragments left (its
      release assembled them all). Names each file left in changelog.d/
      and fails; with --warn (a dry run on a branch) only warns. (check
      lets a version whose section already exists keep fragments, for a
      release branch merged back into main; a fragment that reached a
      release's tree after its bump was assembled is caught here instead.)
"""

import argparse
import datetime
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CHANGELOG = "CHANGELOG.md"
FRAGMENTS = "changelog.d"
# Keep a Changelog's sections, in its order.
SECTIONS = ("added", "changed", "deprecated", "removed", "fixed", "security")
NAME = re.compile(r"^(?P<id>[A-Za-z0-9][A-Za-z0-9-]*)\.(?P<section>[a-z]+)\.md$")
UNRELEASED = "## [Unreleased]"
VERSION_HEADING = re.compile(r"^## \[")
SECTION_HEADING = re.compile(r"^### (?P<name>.+?)\s*$")
VERSION = re.compile(r"^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$")
HOW = (
    "Add a fragment instead: changelog.d/<pull request or task>.<added|changed|deprecated|removed|"
    "fixed|security>.md holding the entry (changelog.d/README.md); the release assembles them."
)


class Problem(Exception):
    pass


def entries(lines):
    """The list items in lines, each as its text (lines joined by "\\n"):
    an item starts at "- " and takes the indented lines after it. Text
    outside an item becomes one item of its own."""
    out, cur = [], None
    for line in lines:
        if line.startswith("- "):
            cur = [line.rstrip()]
            out.append(cur)
        elif not line.strip():
            continue
        elif cur is not None and line[0] in " \t":
            cur.append(line.rstrip())
        else:
            cur = ["- " + line.strip()]
            out.append(cur)
    return ["\n".join(e) for e in out]


def normalize(entry):
    """The entry as an item: "- " first, further lines indented two spaces."""
    lines = [ln.rstrip() for ln in entry.strip("\n").split("\n") if ln.strip()]
    if not lines:
        return ""
    first = lines[0].strip()
    if not first.startswith("- "):
        first = "- " + first
    return "\n".join([first] + ["  " + ln.strip() for ln in lines[1:]])


def key(entry):
    """What makes two entries the same: their words, whatever the wrapping."""
    return " ".join(entry.replace("\n", " ").split())


def fragment_order(ident):
    """Pull requests by number, then tasks by number, then anything else."""
    if ident.isdigit():
        return (0, int(ident), ident)
    m = re.fullmatch(r"(?i)task-(\d+)(-.*)?", ident)
    if m:
        return (1, int(m.group(1)), ident.lower())
    return (2, 0, ident.lower())


def read_fragments(folder):
    """{section: [(id, entry), ...]} from the folder's fragments, and the
    problems with any file there that isn't one."""
    found, problems = {s: [] for s in SECTIONS}, []
    folder = Path(folder)
    if not folder.is_dir():
        return found, problems
    for path in sorted(folder.iterdir()):
        if path.name == "README.md" or path.name.startswith("."):
            continue
        m = NAME.match(path.name)
        if not m or not path.is_file():
            problems.append(f"{FRAGMENTS}/{path.name}: not <id>.<section>.md (id: letters, digits, -)")
            continue
        if m.group("section") not in SECTIONS:
            problems.append(f"{FRAGMENTS}/{path.name}: section must be one of {', '.join(SECTIONS)}")
            continue
        text = path.read_text(encoding="utf-8")
        if any(ln.startswith("#") for ln in text.splitlines()):
            problems.append(f"{FRAGMENTS}/{path.name}: no headings in a fragment, only the entry")
            continue
        items = [normalize(e) for e in entries(text.splitlines())]
        items = [e for e in items if e]
        if not items:
            problems.append(f"{FRAGMENTS}/{path.name}: empty")
            continue
        found[m.group("section")].extend((m.group("id"), e) for e in items)
    return found, problems


def left_over(folder):
    """The files in the folder a release should have assembled: every
    fragment, and any file that isn't a well-formed one (read_fragments'
    definition), by name."""
    found, problems = read_fragments(folder)
    names = {f"{i}.{section}.md" for section, items in found.items() for i, _ in items}
    names |= {p.split(": ", 1)[0].split("/", 1)[1] for p in problems}
    return sorted(names)


def split_changelog(text):
    """(head through the Unreleased heading, Unreleased's body lines, the
    rest from the next version heading)."""
    lines = text.split("\n")
    try:
        start = next(i for i, ln in enumerate(lines) if ln.strip() == UNRELEASED)
    except StopIteration:
        raise Problem(f"{CHANGELOG} has no '{UNRELEASED}' heading") from None
    end = next((i for i in range(start + 1, len(lines)) if VERSION_HEADING.match(lines[i])), len(lines))
    return lines[: start + 1], lines[start + 1 : end], lines[end:]


def unreleased_entries(body):
    """{section: [entry, ...]} of Unreleased's body; entries under a heading
    that isn't one of the sections (or under none) are returned as "other"."""
    out, section, block = {}, "other", []

    def flush():
        if block:
            out.setdefault(section, []).extend(normalize(e) for e in entries(block))

    for line in body:
        m = SECTION_HEADING.match(line)
        if m:
            flush()
            block = []
            name = m.group("name").strip().lower()
            section = name if name in SECTIONS else "other"
            continue
        block.append(line)
    flush()
    return {s: [e for e in es if e] for s, es in out.items() if any(es)}


def build_section(version, date, fragments, legacy):
    """The "## [version] - date" section's lines, or [] when there is
    nothing to release."""
    lines = []
    for section in SECTIONS:
        seen, items = set(), []
        ordered = list(legacy.get(section, []))
        ordered += [e for _, e in sorted(fragments.get(section, []), key=lambda f: fragment_order(f[0]))]
        for e in ordered:
            if key(e) not in seen:
                seen.add(key(e))
                items.append(e)
        if items:
            lines += [f"### {section.capitalize()}", ""] + items + [""]
    if legacy.get("other"):
        raise Problem("Unreleased has entries outside its sections; move them under ### Added, Fixed, ...")
    if not lines:
        return []
    return [f"## [{version}] - {date}", ""] + lines


def has_section(line, version):
    """Whether `line` is version's "## [version]" heading."""
    return line.strip() == f"## [{version}]" or line.startswith(f"## [{version}] ")


def assemble(root, version, date, write=True):
    """CHANGELOG.md with the new section; when write, saved, and the
    fragments deleted. Returns the section's text."""
    root = Path(root)
    if write and not VERSION.match(version):
        raise Problem(f"version '{version}' isn't X.Y.Z or X.Y.Z-pre")
    fragments, problems = read_fragments(root / FRAGMENTS)
    if problems:
        raise Problem("\n".join(problems))
    path = root / CHANGELOG
    head, body, rest = split_changelog(path.read_text(encoding="utf-8"))
    if any(has_section(ln, version) for ln in rest):
        raise Problem(f"{CHANGELOG} already has a {version} section")
    section = build_section(version, date, fragments, unreleased_entries(body))
    if not section:
        raise Problem(f"nothing to release: no fragments in {FRAGMENTS}/ and nothing in Unreleased")
    if write:
        path.write_text("\n".join(head + [""] + section + rest), encoding="utf-8")
        for f in sorted((root / FRAGMENTS).iterdir()):
            if NAME.match(f.name):
                f.unlink()
    return "\n".join(section)


def summary_reminder(version, date):
    """What assemble says when it's done. The section it writes has no
    summary yet, and the release can't go without one: release.yml's version
    job stops it (tools/ci/changelog-summary.mjs), since the release page
    opens with that paragraph (TASK-1009)."""
    return (
        f"\nwrote {CHANGELOG}'s {version} section and deleted the fragments.\n"
        f"NEXT, REQUIRED: write the release's summary, one paragraph right under \"## [{version}] - {date}\" "
        "and above its first list or ### heading, then read the section through and commit.\n"
        "The release page opens with that paragraph, and without it release.yml stops the release. "
        f"Check it with: node tools/ci/changelog-summary.mjs {version} HEAD"
    )


def git(root, *args):
    return subprocess.run(
        ["git", "-c", "safe.directory=*", "-C", str(root), *args], capture_output=True, text=True, check=False
    )


def default_base(root):
    """The pull request's base: the first parent of a merge commit (CI checks
    out the pull request merged onto its base), else the merge base with
    origin/main, else the parent commit (as tools/lint/task_refs.py)."""
    parents = git(root, "rev-list", "--parents", "-n", "1", "HEAD").stdout.split()
    if len(parents) > 2:
        return parents[1]
    mb = git(root, "merge-base", "HEAD", "origin/main")
    return mb.stdout.strip() if mb.returncode == 0 and mb.stdout.strip() else "HEAD^"


def version_of(cargo_toml_text):
    """The [package] version in a Cargo.toml's text."""
    in_package = False
    for line in cargo_toml_text.splitlines():
        s = line.strip()
        if s.startswith("["):
            in_package = s == "[package]"
        elif in_package:
            m = re.match(r'version\s*=\s*"([^"]+)"', s)
            if m:
                return m.group(1)
    return None


def check(root, base):
    """The problems with this change against base (a list; empty when fine)."""
    root = Path(root)
    fragments, problems = read_fragments(root / FRAGMENTS)
    old = git(root, "show", f"{base}:{CHANGELOG}")
    if old.returncode != 0:
        return problems + [f"can't read {CHANGELOG} at {base}: {old.stderr.strip()}"]
    try:
        _, old_body, _ = split_changelog(old.stdout)
        _, new_body, _ = split_changelog((root / CHANGELOG).read_text(encoding="utf-8"))
    except Problem as e:
        return problems + [str(e)]
    before = {key(e) for es in unreleased_entries(old_body).values() for e in es}
    added = [e for es in unreleased_entries(new_body).values() for e in es if key(e) not in before]
    if added:
        first = added[0].split("\n")[0]
        problems.append(
            f"this pull request adds {len(added)} entr{'y' if len(added) == 1 else 'ies'} to {CHANGELOG}'s "
            f'Unreleased section (first: "{first[:80]}"). {HOW}'
        )
    old_cargo = git(root, "show", f"{base}:Cargo.toml")
    new_version = version_of((root / "Cargo.toml").read_text(encoding="utf-8"))
    if old_cargo.returncode == 0 and new_version and version_of(old_cargo.stdout) != new_version:
        # A release branch merged back (release/0.6.1 into main) brings its
        # version with its section, assembled there: the fragments left are
        # the next release's.
        _, _, rest = split_changelog((root / CHANGELOG).read_text(encoding="utf-8"))
        assembled = any(has_section(ln, new_version) for ln in rest)
        if any(fragments.values()) and not assembled:
            problems.append(
                f"this pull request changes the version to {new_version} but {FRAGMENTS}/ still has fragments: "
                f"run tools/ci/changelog.py assemble {new_version} and commit the result"
            )
    return problems


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    # (--root: the checkout to work on; the tests point it at a scratch one.)
    common = argparse.ArgumentParser(add_help=False)
    common.add_argument("--root", default=str(ROOT), help=argparse.SUPPRESS)
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("check", parents=[common])
    c.add_argument("--base", help="the revision to compare with (default: the pull request's base)")
    p = sub.add_parser("preview", parents=[common])
    p.add_argument("version", nargs="?", default="X.Y.Z")
    a = sub.add_parser("assemble", parents=[common])
    a.add_argument("version")
    a.add_argument("--date", default=datetime.date.today().isoformat())
    r = sub.add_parser("released", parents=[common])
    r.add_argument("--warn", action="store_true", help="only warn (a dry run on a branch)")
    args = ap.parse_args(argv)
    try:
        if args.cmd == "check":
            problems = check(args.root, args.base or default_base(args.root))
            for problem in problems:
                print(f"::error::{problem}" if os.environ.get("GITHUB_ACTIONS") == "true" else problem)
            if problems:
                return 1
            print(f"changelog: fine ({sum(1 for _ in Path(args.root, FRAGMENTS).glob('*.*.md'))} fragments)")
        elif args.cmd == "released":
            left = left_over(Path(args.root, FRAGMENTS))
            kind = "warning" if args.warn else "error"
            if left:
                msg = (
                    f"{len(left)} changelog fragment{'' if len(left) == 1 else 's'} left in {FRAGMENTS}/, "
                    f"not in any release's section: {', '.join(left)}. Run tools/ci/changelog.py assemble "
                    "VERSION on the release's bump and commit it"
                )
                print(f"::{kind}::{msg}" if os.environ.get("GITHUB_ACTIONS") == "true" else f"{kind}: {msg}")
                return 0 if args.warn else 1
            print(f"changelog: no fragments left in {FRAGMENTS}/")
        elif args.cmd == "preview":
            print(assemble(args.root, args.version, datetime.date.today().isoformat(), write=False))
        else:
            if not re.fullmatch(r"\d{4}-\d{2}-\d{2}", args.date):
                raise Problem(f"date '{args.date}' isn't YYYY-MM-DD")
            print(assemble(args.root, args.version, args.date))
            print(summary_reminder(args.version, args.date), file=sys.stderr)
    except Problem as e:
        print(f"changelog: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
