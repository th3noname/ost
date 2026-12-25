// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// Which calendar a calendar action's answer belongs to
// (desktop/qml/calendar_place.mjs, TASK-0414): the main window's calendar
// and the Calendar window's (Open in new window) share one backend, whose
// answers come back in any order. `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import * as P from "../qml/calendar_place.mjs";

test("a window's actions carry its key, the rest of the args untouched", () => {
    const key = P.windowKey(3);
    assert.equal(key, "calwin:3");
    assert.deepEqual(JSON.parse(P.tag(JSON.stringify({ id: "AAMk", patch: { showAs: "free" } }), key)),
                     { id: "AAMk", patch: { showAs: "free" }, _from: "calwin:3" });
    // Args that aren't an object become one.
    assert.deepEqual(JSON.parse(P.tag("", key)), { _from: "calwin:3" });
    assert.deepEqual(JSON.parse(P.tag("[1]", key)), { _from: "calwin:3" });
    assert.deepEqual(JSON.parse(P.tag("not json", key)), { _from: "calwin:3" });
});

test("an answer goes to the calendar that asked, whatever order answers come in", () => {
    const win = P.windowKey(1);
    // The main window's own (and Main's Meet now, an agent's meeting, …).
    assert.equal(P.route("", win), "main");
    assert.equal(P.route("", ""), "main");
    // The window's, while it's open.
    assert.equal(P.route(win, win), "window");
    // A window that has closed (or an older one): nobody's.
    assert.equal(P.route(win, ""), "none");
    assert.equal(P.route(P.windowKey(2), win), "none");
});

// TASK-1091: a closed Calendar window's new meeting whose options weren't
// set is still said (in the main window's calendar, Main.qml); its other
// answers go nowhere.
test("a new meeting's options not set outlive its window", () => {
    const failed = JSON.stringify({ id: "E", meetingOptions: { set: [], failed: ["AutoAdmittedUsers"], error: "500", subject: "Plan" } });
    assert.equal(P.outlivesWindow("schedule", failed), true);
    assert.equal(P.outlivesWindow("schedule", JSON.stringify({ id: "E", meetingOptions: { set: ["AutoAdmittedUsers"], failed: [] } })), false);
    assert.equal(P.outlivesWindow("schedule", JSON.stringify({ id: "E" })), false);
    assert.equal(P.outlivesWindow("update", failed), false);
    assert.equal(P.outlivesWindow("schedule", "not json"), false);
    assert.equal(P.outlivesWindow("schedule", ""), false);
});
