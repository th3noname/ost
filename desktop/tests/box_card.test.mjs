// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// An app's card in a compose box stays with its chat
// (desktop/qml/box_card.mjs, TASK-0956). `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { leave, arrive, place } from "../qml/box_card.mjs";

const poll = { app_id: "polls", content_type: "application/vnd.microsoft.card.adaptive", content: { body: [] }, fromApp: true };
const box = (extra) => Object.assign({ appCard: null, urlPreview: null, previewUrl: "" }, extra || {});

test("an app's card leaves with the box and comes back with it", () => {
    const b = box({ appCard: poll });
    const kept = leave(b);
    assert.deepEqual(kept, poll);
    assert.equal(b.appCard, null);
    arrive(b, null);
    assert.equal(b.appCard, null, "the next chat's box has none");
    arrive(b, kept);
    assert.deepEqual(b.appCard, poll);
});

test("a link's preview and card go with the box, and aren't kept", () => {
    const b = box({ appCard: { url: "https://example.com/x", app_id: "a" }, urlPreview: { url: "https://example.com/x" }, previewUrl: "https://example.com/x" });
    assert.equal(leave(b), null);
    assert.deepEqual([b.appCard, b.urlPreview, b.previewUrl], [null, null, ""]);
});

test("an app's card removed with its X isn't kept", () => {
    const b = box({ appCard: Object.assign({}, poll, { removed: true }) });
    assert.equal(leave(b), null);
    assert.equal(b.appCard, null);
});

test("an app's answer goes only to the chat it was picked in", () => {
    assert.equal(place("19:a@thread.v2", "19:a@thread.v2"), "box");
    assert.equal(place("19:a@thread.v2", "19:b@thread.v2"), "kept");
    assert.equal(place("19:a@thread.v2", ""), "kept");
    assert.equal(place("", "19:b@thread.v2"), "drop");
});
