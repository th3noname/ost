// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// After tools/qml/type_theme.py: the rich-text lint's allowlist
// (desktop/tests/qml_rich_text_allow.mjs) names each reviewed binding by a hash
// of its text, so a binding the generator rewrote (theme. -> <root id>.th.)
// has a new id. This moves each such entry to its binding's new id, keeping
// its reason, when the binding is the same one apart from that rewrite
// (TASK-0666), or apart from the backends read through the Backends registry
// (TASK-0846). Anything else stays for a person to review.
//
//   node tools/qml/remap_rich_text_ids.mjs [git ref the files were typed from, default HEAD]
//
// Exit status: 0 when every stale entry was moved (or none was stale), 1 when
// some stale entry or unlisted rich binding is left (listed), 2 on an error.

import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { lintDir } from "../../desktop/tests/qml_text_format.mjs";

const ROOT = fileURLToPath(new URL("../..", import.meta.url));
const QML = join(ROOT, "desktop/qml");
const ALLOW = join(ROOT, "desktop/tests/qml_rich_text_allow.mjs");

/// The Backends registry's members (TASK-0846) and the names Main.qml gives
/// the same backends.
const BACKENDS = { core: "backend", chat: "chatBackend", call: "callBackend", settings: "settingsBackend",
  files: "filesBackend", appHost: "appHostBackend", calendar: "calendarBackend" };

/// A binding's text with the typed theme read back as the window's, and the
/// backends read through the Backends registry back as Main.qml's names:
/// what it was before the typing, for one written either way.
export function untyped(text) {
  return text
    .replace(/(?<![\w.$])\w+\.thm?\.(?=\w)/g, "theme.")
    .replace(/(?<![\w.$])\w+\.thm?(?![\w.$])/g, "theme")
    .replace(/(?<![\w.$])Backends\.(core|chat|call|settings|files|appHost|calendar)(?![\w$])/g, (_, m) => BACKENDS[m]);
}

/// [[file, old id, new id, new text]] for the stale entries whose binding is in
/// `fresh` (unlisted rich bindings now) the same apart from the typed theme,
/// paired in order; and the stale keys and fresh findings left unpaired.
export function pair(stale, oldTexts, fresh) {
  const moves = [];
  const used = new Set();
  const left = [];
  for (const key of stale) {
    const [file, id] = key.split("#");
    const was = oldTexts.get(key);
    const i = was === undefined ? -1
      : fresh.findIndex((f, j) => !used.has(j) && f.file === file && untyped(f.text) === untyped(was));
    if (i < 0) { left.push(key); continue; }
    used.add(i);
    moves.push([file, id, fresh[i].id, fresh[i].text]);
  }
  return { moves, left, unpaired: fresh.filter((_, j) => !used.has(j)) };
}

/// The allowlist's source with each move applied (the id, and the comment
/// that quotes the binding's start). Plain text matching: a file name is
/// never read as a pattern.
export function applyMoves(src, moves) {
  const lines = src.split("\n");
  for (const [file, from, to, text] of moves) {
    const head = `{ file: "${file}", id: "${from}"`;
    const i = lines.findIndex((l) => l.trimStart().startsWith(head) && l.includes("}, // ", l.indexOf(head)));
    if (i < 0) throw new Error(`no allowlist line for ${file}#${from}`);
    const l = lines[i];
    const at = l.indexOf(head);
    const end = l.indexOf("}, // ", at) + "}, // ".length;
    lines[i] = `${l.slice(0, at)}{ file: "${file}", id: "${to}"${l.slice(at + head.length, end)}${text.slice(0, 70)}`;
  }
  return lines.join("\n");
}

function main() {
  const ref = process.argv[2] || "HEAD";
  const now = lintDir(QML);
  if (!now.stale.length) {
    console.log("remap_rich_text_ids: no stale allowlist entry");
    return now.findings.some((f) => f.kind === "rich-unlisted") ? 1 : 0;
  }
  // The same bindings as they were at `ref`, unlisted (an empty allowlist): their ids and texts.
  const dir = mkdtempSync(join(tmpdir(), "rich-ids-"));
  try {
    const tar = execFileSync("git", ["-C", ROOT, "archive", ref, "desktop/qml"], { maxBuffer: 1 << 30 });
    execFileSync("tar", ["-x", "-C", dir], { input: tar, maxBuffer: 1 << 30 });
    const old = lintDir(join(dir, "desktop/qml"), new Map());
    const oldTexts = new Map(old.findings.filter((f) => f.id).map((f) => [`${f.file}#${f.id}`, f.text]));
    const fresh = now.findings.filter((f) => f.kind === "rich-unlisted");
    const { moves, left, unpaired } = pair(now.stale, oldTexts, fresh);
    writeFileSync(ALLOW, applyMoves(readFileSync(ALLOW, "utf8"), moves));
    for (const [file, from, to] of moves) console.log(`moved ${file}#${from} -> ${to}`);
    for (const k of left) console.log(`left for review: stale entry ${k} (no binding the same apart from the theme)`);
    for (const f of unpaired) console.log(`left for review: unlisted rich binding ${f.file}:${f.line} (${f.id})`);
    console.log(`remap_rich_text_ids: ${moves.length} moved, ${left.length + unpaired.length} left for review`);
    return left.length + unpaired.length ? 1 : 0;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

if (import.meta.url === `file://${process.argv[1]}`) {
  try {
    process.exitCode = main();
  } catch (e) {
    console.error(`remap_rich_text_ids: ${e.message}`);
    process.exitCode = 2;
  }
}
