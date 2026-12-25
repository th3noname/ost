// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// The meeting-chat card's harness (--meeting-chat-card-test, TASK-0931) runs
// read-only on a real test account: it hands the card's saves to itself
// before Settings' Notifications page opens, so the page's Follow-fallback
// sync can't reach Teams (Codex on #839), and keeps them until it quits, so
// your own card's deferred Follow sync can't either (Codex on #839).
// `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const src = readFileSync(new URL("../qml/HarnessMode_meeting_chat_card_test.qml", import.meta.url), "utf8");

/** The body of `if (step === <expr>) {` or `} else if (step === <expr>) {`, up to the next step. */
function step(expr) {
    const start = src.indexOf("if (step === " + expr + ") {");
    assert.ok(start >= 0, "step " + expr);
    const next = src.indexOf("} else", start + 1);
    return src.slice(start, next < 0 ? undefined : next);
}

test("the saves are the harness's before the page opens", () => {
    const first = step("0");
    const intercept = first.indexOf("m.savesToTest = true");
    const collect = first.indexOf("m.saveForTest.connect(addSave)");
    const opens = first.indexOf("pageForTest(");
    const rail = first.indexOf('rail.current = "settings"');
    assert.ok(intercept >= 0 && collect >= 0 && opens >= 0 && rail >= 0, first);
    assert.ok(intercept < opens && intercept < rail, "savesToTest before the page opens");
    assert.ok(collect < opens && collect < rail, "the collector connected before the page opens");
});

test("they stay the harness's until it quits, and nothing else saves", () => {
    // Your own card is shown with the saves still intercepted: a Follow sync
    // it defers (Qt.callLater) lands in the harness, not in Teams.
    assert.equal((src.match(/savesToTest = false/g) || []).length, 0, "the saves never go back");
    assert.ok(!/saveForTest\.disconnect/.test(src), "the collector stays connected");
    const own = step("2 * n + 9");
    assert.ok(own.indexOf("m.valuesForTest = null") >= 0 && own.indexOf("m.flagsForTest = null") >= 0, own);
    assert.ok(/would-save/.test(step("2 * n + 10")), "the own line shows what it would have saved");
    // The harness never saves through Settings itself.
    assert.ok(!/setProp|changeSetting|setPropForTest/.test(src), "no save of its own");
});
