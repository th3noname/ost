// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// Teams' search results page layout (desktop/qml/search_layout.mjs,
// TASK-0671), against Teams desktop 26334 measured at 984 x 780 on
// 2026-12-21. `node --test desktop/tests/*.test.mjs`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { column, ALL_ORDER, CAROUSELS, shownTabs, hiddenTabs, carouselPage, carouselReveal } from "../qml/search_layout.mjs";

const APP_BAR = 68;

test("at 984 the tabs and results start at 141, as Teams'", () => {
    const all = column(984 - APP_BAR, "all");
    assert.equal(APP_BAR + all.x, 141);
    assert.equal(all.width, 778);
    assert.equal(all.tabsWidth, 726);
    for (const t of ["messages", "people", "channels", "groupchats", "meetings"]) {
        const c = column(984 - APP_BAR, t);
        assert.equal(APP_BAR + c.x, 141, t);
        assert.equal(c.width, 760, t);
    }
    assert.equal(APP_BAR + column(984 - APP_BAR, "files").x, 143);
});

test("wider, the 816 column stays centred left of the scrollbar gutter", () => {
    const w = 1600 - APP_BAR;
    const c = column(w, "all");
    assert.equal(c.x, (w - 14 - 816) / 2 + 30);
    assert.equal(c.width, 778);
    assert.equal(c.tabsWidth, 726);
});

test("narrower than the column, it fills the page and keeps its padding", () => {
    const c = column(600, "all");
    assert.equal(c.x, 30);
    assert.equal(c.width, 600 - 14 - 38);
    assert.equal(column(600, "messages").width, 600 - 14 - 38);
    assert.equal(column(0, "all").width, 0);
});

test("All's sections in Teams' order", () => {
    assert.deepEqual(ALL_ORDER, ["people", "messages", "groupchats", "channels", "files", "meetings"]);
    assert.deepEqual(Object.keys(CAROUSELS).sort(), ["channels", "groupchats", "people"]);
    assert.equal(CAROUSELS.people.card, 246);
    assert.equal(CAROUSELS.groupchats.card, 294);
});

test("Meetings is a main tab; Images and Communities are behind +2", () => {
    assert.deepEqual(shownTabs("all"), ["all", "messages", "files", "people", "channels", "groupchats", "meetings"]);
    assert.deepEqual(hiddenTabs("all"), ["images", "communities"]);
    assert.deepEqual(shownTabs("images"), ["all", "messages", "files", "people", "channels", "groupchats", "images"]);
    assert.deepEqual(hiddenTabs("images"), ["meetings", "communities"]);
});

test("a carousel pages by whole cards and stops at its ends", () => {
    const view = 778 + 4;   // the strip, 2 px of shadow room each side
    const p = CAROUSELS.people;
    const s0 = carouselPage(view, 8, p, 0);
    assert.equal(s0.overflows, true);
    assert.equal(s0.prev, null);
    assert.equal(s0.next, 3 * 256);           // three whole cards fit
    const content = 3 + 8 * 246 + 7 * 10 + 3;
    const end = carouselPage(view, 8, p, content - view);
    assert.equal(end.next, null);
    assert.equal(end.prev, content - view - 3 * 256);
    assert.equal(carouselPage(view, 2, CAROUSELS.groupchats, 0).overflows, false);
    const g = carouselPage(view, 3, CAROUSELS.groupchats, 0);
    assert.equal(g.overflows, true);
    assert.equal(g.next, 4 + 3 * 294 + 2 * 8 + 4 - view);   // only to the end
});

test("a focused card scrolls into view, by the least, never past the ends", () => {
    const view = 778 + 4;
    const p = CAROUSELS.people;
    const content = 3 + 8 * 246 + 7 * 10 + 3;
    assert.equal(carouselReveal(view, 8, p, 0, 0), 0);                 // in view: unchanged
    assert.equal(carouselReveal(view, 8, p, 0, 2), 0);
    assert.equal(carouselReveal(view, 8, p, 0, 3), 3 + 3 * 256 + 246 + 3 - view);   // its right edge at the end
    assert.equal(carouselReveal(view, 8, p, 0, 7), content - view);    // the last card: the end
    assert.equal(carouselReveal(view, 8, p, content - view, 1), 256);  // left of the view: at the start
    assert.equal(carouselReveal(view, 8, p, content - view, 0), 0);
    assert.equal(carouselReveal(view, 2, CAROUSELS.groupchats, 0, 1), 0);   // all fit: never moves
});
