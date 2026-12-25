// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// "Open the 1:1 chat, then call" (desktop/qml/call_after_open.js, TASK-0946),
// with Node's own test runner: `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const SOURCE = readFileSync(new URL("../qml/call_after_open.js", import.meta.url), "utf8")
    .replace(/^\.pragma library\s*$/m, "");
const lib = {};
vm.runInNewContext(SOURCE + "\nObject.assign(out, { request, opened, requestNew, answered, MAX_NEW_MS });", { out: lib });
const { request, opened, requestNew, answered, MAX_NEW_MS } = lib;

const A = "19:a_b@unq.gbl.spaces", B = "19:a_c@unq.gbl.spaces";
const FRIEND = "8:live:friend", NEW = "19:new@thread.v2";

test("a call asked for in the chat already open is placed at once", () => {
    assert.deepEqual({ ...request(A, A, 0) }, { now: true });
});

test("a call for another chat is placed only if that chat is open after the switch", () => {
    const r = request(A, B, 1000);
    assert.equal(r.now, undefined);
    assert.equal(r.pending.chat, A);
    assert.equal(opened(r.pending, A), true);
    assert.equal(opened(r.pending, B), false);
    assert.equal(opened(null, A), false);
});

test("no chat id (not signed in): nothing to place", () => {
    assert.deepEqual({ ...request("", B, 0) }, {});
});

test("a new chat's call is placed only on the answer for that person, with their chat open", () => {
    const p = requestNew(FRIEND, 1000).pending;
    assert.equal(answered(p, FRIEND, NEW, "made", NEW, 2000), "place");
    assert.equal(answered(p, "8:live:other", "19:other@thread.v2", "made", "19:other@thread.v2", 2000), "");
    assert.equal(answered(null, FRIEND, NEW, "made", NEW, 2000), "");
});

test("a new chat's call that can't be placed fails, never waits", () => {
    const p = requestNew(FRIEND, 1000).pending;
    assert.equal(answered(p, FRIEND, "", "failed", A, 2000), "fail");
    assert.equal(answered(p, FRIEND, NEW, "made", A, 2000), "fail");
    assert.equal(answered(p, FRIEND, NEW, "made", NEW, 1000 + MAX_NEW_MS + 1), "fail");
    assert.equal(answered(p, FRIEND, "", "refused", A, 2000), "refused");
});

test("no person: nothing waits", () => {
    assert.deepEqual({ ...requestNew("", 0) }, {});
});
