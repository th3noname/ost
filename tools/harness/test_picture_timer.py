#!/usr/bin/env python3
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
"""The harness's picture timer and the modes that take their own pictures.

HarnessMode_see_more_test.qml's shotTimer runs whenever a harness run has a
picture path (the first positional argument). Once signed in, it opens the
first chat, and 15 s later it saves the picture and quits. A mode that saves
its own pictures over a longer run must be left out of the timer's `running:`,
or the timer cuts the run short in a chat the run never asked for
(TASK-0671: --search-page-test runs 32 steps 3.5 s apart, but quit after
about 30 s).

    python3 -m unittest tools/harness/test_picture_timer.py
"""

import os
import re
import unittest

QML = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), "desktop", "qml")


def shot_timer():
    """The picture timer's first interval (ms) and its `running:` expression."""
    with open(os.path.join(QML, "HarnessMode_see_more_test.qml"), encoding="utf-8") as f:
        text = f.read()
    m = re.search(r"id: shotTimer\s*\n\s*interval: (\d+)\s*\n\s*running: ([^\n]*)", text)
    assert m, "shotTimer not found in HarnessMode_see_more_test.qml"
    return int(m.group(1)), m.group(2)


def left_out(running, flag):
    """True when the timer doesn't run for a run with `flag` (the forms the file uses: indexOf,
    startsWith, or a /^--(a|b)-test/ pattern)."""
    if (
        f'!Qt.application.arguments.some(a => a.startsWith("{flag}"))' in running
        or f'Qt.application.arguments.indexOf("{flag}") < 0' in running
    ):
        return True
    pattern = r"!Qt\.application\.arguments\.some\(a => /\^--\(([a-z0-9|-]+)\)(-test)?/\.test\(a\)\)"
    for names, tail in re.findall(pattern, running):
        if any(flag == f"--{n}{tail}" or flag.startswith(f"--{n}{tail}=") for n in names.split("|")):
            return True
    return False


def timer_text():
    """The picture timer's block, from its id to the end of the file."""
    with open(os.path.join(QML, "HarnessMode_see_more_test.qml"), encoding="utf-8") as f:
        text = f.read()
    return text[text.index("id: shotTimer") :]


def run_length(mode_file):
    """How long a stepping mode runs (ms): its timer's interval times its last step."""
    with open(os.path.join(QML, mode_file), encoding="utf-8") as f:
        text = f.read()
    interval = int(re.search(r"interval: (\d+)", text).group(1))
    last = max(int(n) for n in re.findall(r"step === (\d+)", text))
    return interval * last


class PictureTimer(unittest.TestCase):
    def test_the_search_page_run_outlasts_the_timer(self):
        # Why the next test matters: the run is longer than the timer's two rounds.
        interval, _ = shot_timer()
        self.assertGreater(run_length("HarnessMode_search_page_test.qml"), 2 * interval)

    def test_the_search_page_run_is_left_out(self):
        _, running = shot_timer()
        self.assertTrue(
            left_out(running, "--search-page-test"),
            "--search-page-test runs with a picture path; the picture timer must skip it",
        )

    def test_the_slot_runs_modes_are_left_out(self):
        # TASK-1046: each ran with a picture path in a live slot (2026-12-23) and was cut off
        # about 30 s in: --slash-run-test and --hide-bots-test at 18:35 UTC, --search-box-test's
        # Back step at 20:30 UTC.
        _, running = shot_timer()
        for flag in ("--slash-run-test", "--hide-bots-test", "--search-box-test"):
            self.assertTrue(left_out(running, flag), f"{flag} runs with a picture path; the picture timer must skip it")

    def test_a_test_run_the_timer_ends_says_so_and_fails(self):
        # TASK-1046: every end the timer makes goes through endRun, which says so in the log and
        # exits 3 when the run has a --*-test flag (its mode didn't end it), with the flags only.
        block = timer_text()
        self.assertNotIn(
            "Qt.quit()", block.replace(block[block.index("function endRun()") : block.index("onTriggered:")], "")
        )
        self.assertEqual(block.count("r.saveToFile(window.shotPath); endRun() })"), 2)
        end_run = block[block.index("function endRun()") : block.index("onTriggered:")]
        self.assertIn("HARNESS-SHOT-TIMER", end_run)
        self.assertIn("Qt.exit(3)", end_run)
        self.assertIn('a.split("=")[0]', end_run)

    def test_left_out_reads_the_pattern_form(self):
        running = "!Qt.application.arguments.some(a => /^--(search-box|hide-bots)-test/.test(a))"
        self.assertTrue(left_out(running, "--search-box-test"))
        self.assertTrue(left_out(running, "--hide-bots-test=x"))
        self.assertFalse(left_out(running, "--search-test"))

    def test_left_out_reads_both_forms(self):
        self.assertTrue(left_out('x && Qt.application.arguments.indexOf("--cal-test") < 0', "--cal-test"))
        self.assertTrue(left_out('!Qt.application.arguments.some(a => a.startsWith("--search-test"))', "--search-test"))
        self.assertFalse(
            left_out('!Qt.application.arguments.some(a => a.startsWith("--search-test"))', "--search-page-test")
        )


if __name__ == "__main__":
    unittest.main()
