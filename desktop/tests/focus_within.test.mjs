// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// The keyboard inside an item (desktop/qml/focus_within.mjs), and the
// calendar card's glow that follows it (LoopCard.qml, TASK-0936).
// `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { within } from "../qml/focus_within.mjs";

// Items as QML has them: each with its parent.
const item = parent => ({ parent: parent || null });

test("focus inside an item, however deep, counts; focus elsewhere doesn't", () => {
    const window = item(), card = item(window), loader = item(card), page = item(loader), web = item(page);
    const header = item(card), other = item(window);
    assert.equal(within(web, loader), true);
    assert.equal(within(page, loader), true);
    assert.equal(within(loader, loader), true);
    assert.equal(within(header, loader), false);
    assert.equal(within(other, loader), false);
    assert.equal(within(card, loader), false);
    assert.equal(within(null, loader), false);
    assert.equal(within(web, null), false);
});

test("LoopCard's glow shows while hovered or while the keyboard is in its Loop page", () => {
    const qml = readFileSync(new URL("../qml/LoopCard.qml", import.meta.url), "utf8");
    assert.match(qml, /import "focus_within\.mjs" as FocusWithin/);
    assert.match(qml, /readonly property bool focusInside: !!loop\.item && FocusWithin\.within\(root\.Window\.activeFocusItem, loop\)/);
    assert.match(qml, /visible: root\.calendarCard && \(cardHover\.hovered \|\| root\.focusInside\)/);
    // (Not the page's own activeFocus: a plain Item's stays false.)
    assert.doesNotMatch(qml, /loop\.item\.activeFocus/);
});
