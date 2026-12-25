#!/usr/bin/env python3
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
"""Tests for tools/ci/changelog.py (changelog fragments): the fragments it
reads, the section it assembles, and what its CI check refuses.

    python3 -m unittest tools/ci/test_changelog.py
"""

import contextlib
import io
import os
import subprocess
import sys
import tempfile
import unittest
import unittest.mock
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import changelog as cl  # noqa: E402

HEAD = """# Changelog

Notable changes to OST, newest first.

## [Unreleased]

{unreleased}
## [0.6.0] - 2026-12-15

### Fixed

- An old fix.
"""

CARGO = """[package]
name = "teams-cli"
version = "{version}"

[dependencies]
version_check = "0.9"
"""


class Repo:
    """A scratch checkout: CHANGELOG.md, Cargo.toml and changelog.d/."""

    def __init__(self, unreleased="", version="0.6.0"):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        (self.root / "changelog.d").mkdir()
        (self.root / "changelog.d" / "README.md").write_text("How fragments work.\n")
        self.write_changelog(unreleased)
        self.set_version(version)

    def write_changelog(self, unreleased):
        (self.root / "CHANGELOG.md").write_text(HEAD.format(unreleased=unreleased))

    def set_version(self, version):
        (self.root / "Cargo.toml").write_text(CARGO.format(version=version))

    def fragment(self, name, text):
        (self.root / "changelog.d" / name).write_text(text)

    def changelog(self):
        return (self.root / "CHANGELOG.md").read_text()

    def git(self, *args):
        subprocess.run(["git", "-C", str(self.root), *args], check=True, capture_output=True)

    def commit_base(self):
        self.git("init", "-q", "-b", "main")
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "add", "-A")
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "base")

    def close(self):
        self.tmp.cleanup()


class Entries(unittest.TestCase):
    def test_items_and_their_indented_lines(self):
        text = "- One, which\n  wraps.\n- Two.\n\n- Three.\n"
        self.assertEqual(cl.entries(text.splitlines()), ["- One, which\n  wraps.", "- Two.", "- Three."])

    def test_text_without_a_dash_becomes_an_item(self):
        self.assertEqual(cl.normalize("Calls: a fix\nthat wraps."), "- Calls: a fix\n  that wraps.")

    def test_wrapping_doesnt_make_a_different_entry(self):
        self.assertEqual(cl.key("- A fix\n  that wraps."), cl.key("- A fix that\n  wraps."))


class Fragments(unittest.TestCase):
    def setUp(self):
        self.repo = Repo()

    def tearDown(self):
        self.repo.close()

    def test_good_fragments_by_section(self):
        self.repo.fragment("123.fixed.md", "- Calls: a fix.\n")
        self.repo.fragment("TASK-0827.added.md", "- A feature.\n- Another.\n")
        found, problems = cl.read_fragments(self.repo.root / "changelog.d")
        self.assertEqual(problems, [])
        self.assertEqual(found["fixed"], [("123", "- Calls: a fix.")])
        self.assertEqual(found["added"], [("TASK-0827", "- A feature."), ("TASK-0827", "- Another.")])

    def test_bad_names_sections_headings_and_empty_ones(self):
        self.repo.fragment("notes.md", "- x\n")
        self.repo.fragment("12.improved.md", "- x\n")
        self.repo.fragment("13.fixed.md", "### Fixed\n- x\n")
        self.repo.fragment("14.fixed.md", "\n\n")
        self.repo.fragment("a_b.fixed.md", "- x\n")
        _, problems = cl.read_fragments(self.repo.root / "changelog.d")
        self.assertEqual(len(problems), 5, problems)
        for name in ("notes.md", "12.improved.md", "13.fixed.md", "14.fixed.md", "a_b.fixed.md"):
            self.assertTrue(any(name in p for p in problems), name)

    def test_the_readme_isnt_a_fragment(self):
        found, problems = cl.read_fragments(self.repo.root / "changelog.d")
        self.assertEqual((problems, sum(map(len, found.values()))), ([], 0))


class Assemble(unittest.TestCase):
    def setUp(self):
        self.repo = Repo(unreleased="### Fixed\n\n- Already in Unreleased.\n")

    def tearDown(self):
        self.repo.close()

    def test_section_order_entry_order_and_duplicates(self):
        r = self.repo
        r.fragment("10.fixed.md", "- Fix from #10.\n")
        r.fragment("2.fixed.md", "- Fix from #2.\n")
        r.fragment("TASK-0700.fixed.md", "- Fix from a task,\n  wrapped.\n")
        r.fragment("TASK-0701.fixed.md", "- Fix from a task, wrapped.\n")  # the same words: once
        r.fragment("5.security.md", "- A security fix.\n")
        r.fragment("6.added.md", "- A feature.\n")
        section = cl.assemble(r.root, "0.6.1", "2026-12-20")
        self.assertEqual(
            section.split("\n"),
            [
                "## [0.6.1] - 2026-12-20",
                "",
                "### Added",
                "",
                "- A feature.",
                "",
                "### Fixed",
                "",
                "- Already in Unreleased.",
                "- Fix from #2.",
                "- Fix from #10.",
                "- Fix from a task,",
                "  wrapped.",
                "",
                "### Security",
                "",
                "- A security fix.",
                "",
            ],
        )

    def test_writes_the_section_empties_unreleased_and_deletes_the_fragments(self):
        r = self.repo
        r.fragment("7.changed.md", "- A change.\n")
        cl.assemble(r.root, "0.6.1", "2026-12-20")
        text = r.changelog()
        self.assertIn("## [Unreleased]\n\n## [0.6.1] - 2026-12-20\n\n### Changed\n\n- A change.\n", text)
        self.assertLess(text.index("## [0.6.1]"), text.index("## [0.6.0]"))
        self.assertNotIn("Already in Unreleased.\n\n## [0.6.1]", text)
        self.assertEqual(text.count("- Already in Unreleased."), 1)
        self.assertEqual(sorted(p.name for p in (r.root / "changelog.d").iterdir()), ["README.md"])

    def test_preview_changes_nothing(self):
        r = self.repo
        r.fragment("7.changed.md", "- A change.\n")
        before = r.changelog()
        self.assertIn("- A change.", cl.assemble(r.root, "X.Y.Z", "2026-12-20", write=False))
        self.assertEqual(r.changelog(), before)
        self.assertTrue((r.root / "changelog.d" / "7.changed.md").exists())

    def test_refuses_a_released_version_a_bad_one_and_nothing_to_release(self):
        with self.assertRaises(cl.Problem):
            cl.assemble(self.repo.root, "0.6.0", "2026-12-20")
        with self.assertRaises(cl.Problem):
            cl.assemble(self.repo.root, "six", "2026-12-20")
        empty = Repo()
        try:
            with self.assertRaises(cl.Problem):
                cl.assemble(empty.root, "0.6.1", "2026-12-20")
        finally:
            empty.close()

    def test_refuses_bad_fragments(self):
        self.repo.fragment("8.improved.md", "- x\n")
        with self.assertRaises(cl.Problem):
            cl.assemble(self.repo.root, "0.6.1", "2026-12-20")

    def test_assemble_says_the_summary_is_still_to_write(self):
        # The section it writes starts with its first ### heading: no summary
        # yet, which release.yml refuses (changelog-summary.mjs). It says so,
        # where the paragraph goes, and how to check it.
        self.repo.fragment("7.changed.md", "- A change.\n")
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = cl.main(["assemble", "0.6.1", "--date", "2026-12-20", "--root", str(self.repo.root)])
        self.assertEqual(code, 0)
        self.assertIn("## [0.6.1] - 2026-12-20\n\n### Changed", self.repo.changelog())
        said = err.getvalue()
        self.assertIn("REQUIRED: write the release's summary", said)
        self.assertIn('right under "## [0.6.1] - 2026-12-20"', said)
        self.assertIn("release.yml stops the release", said)
        self.assertIn("node tools/ci/changelog-summary.mjs 0.6.1 HEAD", said)
        self.assertNotIn("if it needs one", said)


class Check(unittest.TestCase):
    """The CI check, against a scratch Git repository's base commit."""

    def setUp(self):
        self.repo = Repo(unreleased="### Fixed\n\n- Already in Unreleased.\n")
        self.repo.commit_base()

    def tearDown(self):
        self.repo.close()

    def problems(self):
        return cl.check(self.repo.root, "HEAD")

    def test_a_fragment_is_fine(self):
        self.repo.fragment("123.fixed.md", "- A fix.\n")
        self.assertEqual(self.problems(), [])

    def test_an_entry_added_to_unreleased_is_refused_with_the_way_out(self):
        self.repo.write_changelog("### Fixed\n\n- Already in Unreleased.\n- A new fix.\n")
        problems = self.problems()
        self.assertEqual(len(problems), 1)
        self.assertIn("A new fix", problems[0])
        self.assertIn("changelog.d/", problems[0])

    def test_rewrapping_or_removing_an_entry_is_fine(self):
        self.repo.write_changelog("### Fixed\n\n- Already\n  in Unreleased.\n")
        self.assertEqual(self.problems(), [])
        self.repo.write_changelog("")
        self.assertEqual(self.problems(), [])

    def test_editing_a_released_section_is_fine(self):
        text = self.repo.changelog().replace("- An old fix.", "- An old fix, backported.")
        (self.repo.root / "CHANGELOG.md").write_text(text)
        self.assertEqual(self.problems(), [])

    def test_a_version_change_must_assemble_the_fragments_first(self):
        r = self.repo
        r.fragment("123.fixed.md", "- A fix.\n")
        r.set_version("0.6.1")
        problems = self.problems()
        self.assertEqual(len(problems), 1)
        self.assertIn("assemble 0.6.1", problems[0])
        cl.assemble(r.root, "0.6.1", "2026-12-20")
        self.assertEqual(self.problems(), [])

    def test_a_released_branch_merged_back_keeps_the_next_releases_fragments(self):
        # (release/0.6.1 into main: its version and its section, assembled
        # on the release branch; main's fragments are for its next release.)
        r = self.repo
        r.fragment("123.fixed.md", "- A fix for the next release.\n")
        r.set_version("0.6.1")
        text = r.changelog().replace(
            "## [Unreleased]\n", "## [Unreleased]\n\n## [0.6.1] - 2026-12-22\n\n### Fixed\n\n- A 0.6.1 fix.\n", 1
        )
        (r.root / "CHANGELOG.md").write_text(text)
        self.assertEqual(self.problems(), [])

    def test_bad_fragments_are_reported(self):
        self.repo.fragment("x.y.md", "- x\n")
        self.assertEqual(len(self.problems()), 1)


class Released(unittest.TestCase):
    """release.yml's version job: no fragment left in a tag's tree."""

    def setUp(self):
        self.repo = Repo(unreleased="")

    def tearDown(self):
        self.repo.close()

    def run_released(self, *args):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), unittest.mock.patch.dict(os.environ, {"GITHUB_ACTIONS": ""}):
            code = cl.main(["released", "--root", str(self.repo.root), *args])
        return code, out.getvalue()

    def test_none_left_is_fine(self):
        self.assertEqual(cl.left_over(self.repo.root / "changelog.d"), [])
        self.assertEqual(self.run_released()[0], 0)

    def test_a_fragment_left_fails_a_tag_and_warns_a_dry_run(self):
        self.repo.fragment("123.fixed.md", "- A fix.\n")
        self.repo.fragment("TASK-0001.added.md", "- A thing.\n- Another.\n")
        self.repo.fragment("bad name.md", "- x\n")
        self.assertEqual(
            cl.left_over(self.repo.root / "changelog.d"), ["123.fixed.md", "TASK-0001.added.md", "bad name.md"]
        )
        code, out = self.run_released()
        self.assertEqual(code, 1)
        self.assertIn("error: 3 changelog fragments left", out)
        self.assertIn("123.fixed.md, TASK-0001.added.md, bad name.md", out)
        code, out = self.run_released("--warn")
        self.assertEqual(code, 0)
        self.assertIn("warning: 3 changelog fragments left", out)

    def test_the_readme_isnt_left_over(self):
        (self.repo.root / "changelog.d").mkdir(exist_ok=True)
        (self.repo.root / "changelog.d" / "README.md").write_text("# Fragments\n")
        self.assertEqual(self.run_released()[0], 0)


if __name__ == "__main__":
    unittest.main()
