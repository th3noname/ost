// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// The meeting Apps pane's "Add a new app" order (desktop/qml/
// meeting_apps.mjs, TASK-1093): `node --test desktop/tests/`. Teams lists
// the apps by name by character code: capitals before small letters. OST
// sorted them by the locale, which put AccureMD and Achievers before
// AI Producer.
import { test } from "node:test";
import assert from "node:assert/strict";
import { addableApps, byName } from "../qml/meeting_apps.mjs";

const app = (id, name) => ({ id, name });

test("the add list is in Teams' order, capitals before small letters", () => {
    // The ten Teams showed, given out of order.
    const teams = [
        "123 Notetaker AI", "123 Polls & Surveys", "123 Timer and Clock by BlueSky",
        "AI Meeting Notes TeamsMaestro", "AI Producer", "AIrepoto", "AMN Interpreting",
        "ASC Live View", "AccureMD", "Achievers",
    ];
    const given = [...teams].reverse().map((n, i) => app(`a${i}`, n));
    const names = addableApps([{ apps: given }], []).map(a => a.name);
    assert.deepEqual(names, teams);
});

test("names that differ only by case sort capitals first", () => {
    const names = addableApps([{ apps: [app("1", "abc"), app("2", "ABC"), app("3", "Abc"), app("4", "aBc")] }], [])
        .map(a => a.name);
    assert.deepEqual(names, ["ABC", "Abc", "aBc", "abc"]);
    assert.equal(byName(app("x", "Same"), app("y", "Same")), 0);
    assert.equal(byName({}, app("y", "A")), -1);
});

test("letters with an umlaut sort by their character code, after z", () => {
    // Where a locale's order and Teams' part ways: a locale puts "Äpfel"
    // beside "apple" and "Zebra" last; by character code capitals come
    // first and "Ä" (U+00C4) after every ASCII letter.
    const names = addableApps([{ apps: [app("1", "Äpfel"), app("2", "apple"), app("3", "Zebra"), app("4", "Öl"), app("5", "zoo")] }], [])
        .map(a => a.name);
    assert.deepEqual(names, ["Zebra", "apple", "zoo", "Äpfel", "Öl"]);
});

test("each app once, and none the meeting already has as a tab", () => {
    const polls = app("polls", "Polls");
    const names = addableApps(
        [{ apps: [polls, app("b", "Board")] }, { apps: [app("b", "Board"), app("c", "Cards")] }, {}],
        [{ app_id: "c" }],
    ).map(a => a.name);
    assert.deepEqual(names, ["Board", "Polls"]);
    assert.deepEqual(addableApps(undefined, undefined), []);
});
