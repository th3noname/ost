// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// tools/qml/remap_rich_text_ids.mjs moves rich-text allowlist entries to the
// ids of bindings the theme generator rewrote (TASK-0666).

import { test } from "node:test";
import assert from "node:assert/strict";
import { applyMoves, pair, untyped } from "../../tools/qml/remap_rich_text_ids.mjs";

test("untyped reads a typed theme back as the window's", () => {
  assert.equal(untyped("root.th.fg + self.thm.bg"), "theme.fg + theme.bg");
  assert.equal(untyped("f(card.th)"), "f(theme)");
  assert.equal(untyped("a.b.th.fg"), "a.b.th.fg");
});

test("untyped reads the Backends registry back as Main.qml's backend names", () => {
  assert.equal(untyped("Backends.core.userMail + Backends.chat.x(Backends.appHost)"), "backend.userMail + chatBackend.x(appHostBackend)");
  assert.equal(untyped("MyBackends.core.a + o.Backends.core.b + Backends.coreX"), "MyBackends.core.a + o.Backends.core.b + Backends.coreX");
});

test("pair moves an entry only to the same binding apart from the typed theme", () => {
  const stale = ["A.qml#old1", "A.qml#old2"];
  const oldTexts = new Map([["A.qml#old1", "theme.link + x"], ["A.qml#old2", "theme.fg + y"]]);
  const fresh = [
    { file: "A.qml", id: "new1", text: "root.th.link + x" },
    { file: "A.qml", id: "new2", text: "root.th.fg + z" },
  ];
  const { moves, left, unpaired } = pair(stale, oldTexts, fresh);
  assert.deepEqual(moves, [["A.qml", "old1", "new1", "root.th.link + x"]]);
  assert.deepEqual(left, ["A.qml#old2"]);
  assert.deepEqual(unpaired.map((f) => f.id), ["new2"]);
});

const allow = [
  "export default [",
  '  { file: "AxB.qml", id: "aaaa", why: "kept" }, // theme.fg',
  '  { file: "A.B(1)+.qml", id: "aaaa", why: "reason" }, // theme.link + x',
  '  { file: "A.qml", id: "bbbb", why: "other" }, // y',
  "];",
].join("\n");

test("applyMoves moves the id and the quoted start, and keeps the reason", () => {
  const out = applyMoves(allow, [["A.qml", "bbbb", "cccc", "root.th.fg + y"]]);
  assert.equal(out.split("\n")[3], '  { file: "A.qml", id: "cccc", why: "other" }, // root.th.fg + y');
  assert.equal(out.split("\n").filter((l, i) => i !== 3).join("\n"), allow.split("\n").filter((l, i) => i !== 3).join("\n"));
});

test("applyMoves reads a file name as text, not as a pattern", () => {
  const out = applyMoves(allow, [["A.B(1)+.qml", "aaaa", "dddd", "root.th.link + x"]]).split("\n");
  assert.equal(out[1], '  { file: "AxB.qml", id: "aaaa", why: "kept" }, // theme.fg');
  assert.equal(out[2], '  { file: "A.B(1)+.qml", id: "dddd", why: "reason" }, // root.th.link + x');
  assert.throws(() => applyMoves(allow, [["A.B.qml", "aaaa", "eeee", "t"]]), /no allowlist line for A\.B\.qml#aaaa/);
  assert.throws(() => applyMoves(allow, [["AxB.qml", "zzzz", "eeee", "t"]]), /no allowlist line/);
});
