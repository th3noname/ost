// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// tools/ci/changelog-summary.mjs: a release page starts with its version's
// summary from CHANGELOG.md, and a release without one stops (TASK-1009).
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { changelogSummary, headingAnchor, pageOpening } from "../../tools/ci/changelog-summary.mjs";

const LOG = `# Changelog

## [Unreleased]

- Something not out yet.

## [0.6.3] - 2026-12-23

A hotfix release. Files sent with a clip stay in the box,
and a scheduled clip keeps its time.

Second paragraph of the summary.

- **First item.** Not part of the summary.

## [0.6.2] - 2026-12-22

### Security

- An item under a subsection.

## [0.6.1] - 2026-12-20

- Only items, no summary.
`;

test("the summary is the lines between the heading and the first item", () => {
  const s = changelogSummary(LOG, "0.6.3");
  assert.equal(s.ok, true);
  assert.equal(
    s.summary,
    "A hotfix release. Files sent with a clip stay in the box,\nand a scheduled clip keeps its time.\n\nSecond paragraph of the summary.",
  );
  assert.equal(s.anchor, "063---2026-12-23");
});

test("a pre-release or dry run reads its version's section", () => {
  assert.equal(changelogSummary(LOG, "0.6.3-rc1").ok, true);
  assert.equal(changelogSummary(LOG, "0.6.3-dryrun42").summary, changelogSummary(LOG, "0.6.3").summary);
});

test("a missing section or an empty summary is refused, naming the version", () => {
  const missing = changelogSummary(LOG, "0.6.4");
  assert.equal(missing.ok, false);
  assert.match(missing.error, /no section for 0\.6\.4/);
  // A subsection right after the heading: no summary.
  const sub = changelogSummary(LOG, "0.6.2");
  assert.equal(sub.ok, false);
  assert.match(sub.error, /0\.6\.2 section has no summary/);
  // Only items: no summary.
  assert.match(changelogSummary(LOG, "0.6.1").error, /0\.6\.1 section has no summary/);
  // "0.6" is not "0.6.3": the heading must be the exact version.
  assert.equal(changelogSummary("## [0.6.30] - x\n\nSummary.\n", "0.6.3").ok, false);
});

test("the page opens with the summary and a link to the section at the ref", () => {
  const p = pageOpening(LOG, "0.6.3", "v0.6.3");
  assert.equal(p.ok, true);
  assert.ok(p.text.startsWith("A hotfix release."));
  assert.ok(
    p.text.endsWith(
      "\n\n[What's new in 0.6.3](https://github.com/RandyNorthrup/ost/blob/v0.6.3/CHANGELOG.md#063---2026-12-23)",
    ),
  );
  assert.equal(pageOpening(LOG, "0.6.4", "v0.6.4").ok, false);
});

test("anchors are GitHub's heading ids", () => {
  assert.equal(headingAnchor("[0.6.2] - 2026-12-22"), "062---2026-12-22");
  assert.equal(headingAnchor("[Unreleased]"), "unreleased");
});

test("CHANGELOG.md's 0.6 releases each have a summary", () => {
  // (0.5.0 and earlier have only items: their pages were written by hand.)
  const log = readFileSync(new URL("../../CHANGELOG.md", import.meta.url), "utf8");
  for (const v of ["0.6.0", "0.6.1", "0.6.2"]) assert.equal(changelogSummary(log, v).ok, true, v);
});

test("the script's error goes to stderr, nothing to stdout", () => {
  // release.yml sends stdout to the notes file or /dev/null: an error
  // there would leave the failed release without a reason.
  const dir = mkdtempSync(join(tmpdir(), "changelog-summary-"));
  const file = join(dir, "CHANGELOG.md");
  writeFileSync(file, LOG);
  const script = new URL("../../tools/ci/changelog-summary.mjs", import.meta.url).pathname;
  const run = (v) => spawnSync(process.execPath, [script, v, `v${v}`, file], { encoding: "utf8" });
  const bad = run("0.6.4");
  assert.equal(bad.status, 1);
  assert.equal(bad.stdout, "");
  assert.match(bad.stderr, /^::error::CHANGELOG\.md has no section for 0\.6\.4/);
  const good = run("0.6.3");
  assert.equal(good.status, 0);
  assert.equal(good.stderr, "");
  assert.ok(good.stdout.startsWith("A hotfix release."));
});
