// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// After a message goes, the box's delivery option (Important, Urgent) is
// cleared for the next one, in a chat's own window as in the main window:
// since 0.6.4 a pop-out's send carries the delivery option, so one left set
// made every later message there Important or Urgent too (Codex on #913).
// The test runs Conversation.qml's own composeWent (its source, taken from
// the file) against a stand-in box and view. A send Send refuses never
// reaches composeWent (ComposeSend.go returns why before `sent`): the box
// keeps its option then (tst_compose_send.qml). `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const CONV = readFileSync(new URL("../qml/Conversation.qml", import.meta.url), "utf8");

// Conversation.qml's composeWent, as a function of the view (`root`), its
// box (`compose`) and the backend.
function composeWent() {
    const at = CONV.indexOf("    function composeWent(path) {");
    assert.ok(at >= 0, "composeWent not found");
    const open = CONV.indexOf("{", at) + 1;
    const end = CONV.indexOf("\n    }\n", at);
    return new Function("root", "compose", "backend", "path", CONV.slice(open, end));
}

function view(popout, hasFiles) {
    const calls = [];
    const compose = {
        importance: "urgent", scheduleAt: 0, formatting: true, loop: null, videoClip: null,
        clear() { calls.push("clear") }, loopSent() {}, resetPost() { calls.push("resetPost") },
    };
    const root = {
        popout, hasFiles, threadsLayout: false, pane: false, quoting: { id: "1" }, posting: false,
        clearFiles() { calls.push("clearFiles") }, dropInflightLinks() {}, composeSent() { calls.push("composeSent") },
    };
    return { root, compose, calls, backend: { recordEngagementAction() {} } };
}

test("an Urgent message sent from a chat's own window leaves its box back to normal", () => {
    const went = composeWent();
    for (const [hasFiles, path] of [[false, "rich"], [true, "files"], [true, "filesHtml"], [false, "message"]]) {
        const v = view(true, hasFiles);
        went(v.root, v.compose, v.backend, path);
        assert.equal(v.compose.importance, "", `${path}: the pop-out's box keeps Urgent for the next message`);
        assert.ok(v.calls.includes("clear"), path);
        assert.equal(v.calls.includes("clearFiles"), hasFiles, path);
        // (The main window's own steps aren't a pop-out's.)
        assert.ok(!v.calls.includes("composeSent") && !v.calls.includes("resetPost"), path);
    }
});

test("an Urgent message sent from the main window leaves its box back to normal, as before", () => {
    const went = composeWent();
    const v = view(false, true);
    went(v.root, v.compose, v.backend, "files");
    assert.equal(v.compose.importance, "");
    assert.ok(v.calls.includes("composeSent") && v.calls.includes("resetPost"));
});
