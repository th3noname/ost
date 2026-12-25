// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// The start of a release page (release.yml, TASK-1009): the version's own
// summary from CHANGELOG.md, then a link to its section there.
//
//   node tools/ci/changelog-summary.mjs <version> <ref> [CHANGELOG.md]
//
// <version> is the release's (0.6.3; a pre-release or dry-run suffix,
// 0.6.3-rc1 or 0.6.3-dryrun12, reads 0.6.3's section). <ref> is what the
// link points at: the tag, or a dry run's commit. It prints the summary and
// the link on stdout, or exits 1 with a GitHub error on stderr naming the
// version when CHANGELOG.md has no section for it or the section has no
// summary. The
// extraction is changelogSummary, tested in
// desktop/tests/changelog_summary.test.mjs.

import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const REPO = "https://github.com/RandyNorthrup/ost";

/// GitHub's id for a Markdown heading's text: lower case, punctuation but
/// "-" and "_" dropped, each space a "-" ("[0.6.2] - 2026-12-22" is
/// "062---2026-12-22").
export function headingAnchor(text) {
  return text
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N} _-]/gu, "")
    .replace(/ /g, "-");
}

/// The summary of `version`'s section in `changelog` (CHANGELOG.md's text):
/// the lines between its "## [<version>]" heading and the section's first
/// list item, subsection or the next version, blank lines at either end
/// dropped. Returns { ok: true, summary, anchor } or { ok: false, error }.
export function changelogSummary(changelog, version) {
  const base = String(version).split("-")[0];
  const lines = changelog.split(/\r?\n/);
  const head = `## [${base}]`;
  const at = lines.findIndex((l) => l === head || l.startsWith(`${head} `));
  if (at < 0) return { ok: false, error: `CHANGELOG.md has no section for ${base}` };
  const body = [];
  for (const line of lines.slice(at + 1)) {
    if (/^(- |\* |#{2,} )/.test(line)) break;
    body.push(line);
  }
  while (body.length && !body[0].trim()) body.shift();
  while (body.length && !body[body.length - 1].trim()) body.pop();
  if (!body.length) {
    return { ok: false, error: `CHANGELOG.md's ${base} section has no summary before its first item` };
  }
  return { ok: true, summary: body.join("\n"), anchor: headingAnchor(lines[at].slice(3)) };
}

/// The page's opening: the summary, then the link to the section at `ref`.
export function pageOpening(changelog, version, ref) {
  const s = changelogSummary(changelog, version);
  if (!s.ok) return s;
  const base = String(version).split("-")[0];
  const link = `[What's new in ${base}](${REPO}/blob/${ref}/CHANGELOG.md#${s.anchor})`;
  return { ok: true, text: `${s.summary}\n\n${link}` };
}

if (import.meta.url === pathToFileURL(process.argv[1] || "").href) {
  const [version, ref, file = "CHANGELOG.md"] = process.argv.slice(2);
  if (!version || !ref) {
    console.error("usage: changelog-summary.mjs <version> <ref> [CHANGELOG.md]");
    process.exit(2);
  }
  const r = pageOpening(readFileSync(file, "utf8"), version, ref);
  if (!r.ok) {
    // (On stderr: the callers send stdout to the notes file or /dev/null,
    // and GitHub reads workflow commands from stderr too.)
    console.error(`::error::${r.error}: a release page starts with it (TASK-1009)`);
    process.exit(1);
  }
  console.log(r.text);
}
