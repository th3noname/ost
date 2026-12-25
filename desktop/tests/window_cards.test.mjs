// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// Settings > General's window cards by ECS flags, as Teams 26334's General
// page picks them (desktop/qml/window_cards.mjs, TASK-0675):
// `node --test desktop/tests/`.
import { test } from "node:test";
import fs from "node:fs";
import assert from "node:assert/strict";
import { readFlags, windowCards, flagValue, windowPopout, windowSave, windowSearchFlags } from "../qml/window_cards.mjs";

const ecs = (o) => (area, key) => (o[area + "." + key] === undefined ? "" : JSON.stringify(o[area + "." + key]));

test("unset flags take Teams 26334's prod defaults: only Starting chats, and they're named", () => {
    const f = readFlags(ecs({}));
    assert.deepEqual(f.values, { consolidated: false, content: false, pages: false, chats: true, composeByPolicy: false });
    assert.deepEqual(f.unset, ["consolidated", "content", "pages", "chats", "composeByPolicy"]);
    assert.deepEqual(windowCards(f), { consolidated: false, rows: ["chats"] });
});

test("the consolidated card with its rows by their flags", () => {
    const f = readFlags(ecs({ "core.enableConsolidatedWindowModeSetting": true, "core.enableWindowModeLayout": true }));
    assert.deepEqual(windowCards(f), { consolidated: true, rows: ["content", "chats"] });
    assert.deepEqual(f.unset, ["pages", "chats", "composeByPolicy"]);
    const all = readFlags(ecs({ "core.enableConsolidatedWindowModeSetting": true, "core.enableWindowModeLayout": true, "core.enableFCMWindowModeSetting": true }));
    assert.deepEqual(windowCards(all), { consolidated: true, rows: ["content", "pages", "chats"] });
});

test("without the consolidated flag a card each, in Teams' order", () => {
    const f = readFlags(ecs({ "core.enableWindowModeLayout": true, "core.enableFCMWindowModeSetting": true, "chat.enableNewChatPopOut": false }));
    assert.deepEqual(windowCards(f), { consolidated: false, rows: ["content", "pages"] });
    assert.deepEqual(f.unset, ["consolidated", "composeByPolicy"]);
});

test("Starting chats goes when chat is off by policy (enableComposeDisabledBasedOnPolicy), and stays when unknown", () => {
    const off = readFlags(ecs({ "messaging.enableComposeDisabledBasedOnPolicy": true, "messaging.allowUserChat": false }));
    assert.equal(off.chatPolicy, "Disabled");
    assert.deepEqual(windowCards(off).rows, []);
    assert.deepEqual(windowCards(readFlags(ecs({ "messaging.enableComposeDisabledBasedOnPolicy": true }))).rows, ["chats"]);
    assert.deepEqual(windowCards(readFlags(ecs({ "messaging.allowUserChat": false }))).rows, ["chats"]);
    // A consolidated card with no row is none.
    const none = readFlags(ecs({ "core.enableConsolidatedWindowModeSetting": true, "chat.enableNewChatPopOut": false }));
    assert.deepEqual(windowCards(none), { consolidated: false, rows: [] });
});

test("ECS answers read as Teams reads them", () => {
    assert.equal(flagValue(""), null);
    assert.equal(flagValue("true"), true);
    assert.equal(flagValue("false"), false);
    assert.equal(flagValue('"true"'), true);
    assert.equal(flagValue("1"), true);
    assert.equal(flagValue("0"), false);
});

test("each window choice's store: read and saved where Teams keeps it", () => {
    const local = { openContentIn: "" };
    const get = (n) => local[n] ?? "";
    assert.equal(windowPopout("content", get, {}), false);
    assert.equal(windowPopout("pages", get, {}), false);
    assert.equal(windowPopout("chats", get, {}), false);
    assert.deepEqual(windowSave("content", true), ["setSetting", "openContentIn", "popout"]);
    assert.deepEqual(windowSave("content", false), ["setSetting", "openContentIn", "main"]);
    assert.deepEqual(windowSave("pages", true), ["changeSetting", "prop", "userPersonalSettings", '{"messagingSettings":{"shouldOpenFCMInNewWindow":true}}']);
    assert.deepEqual(windowSave("chats", false), ["changeSetting", "prop", "userPersonalSettings", '{"messagingSettings":{"alwaysPopOutNewChat":false}}']);
    local.openContentIn = "popout";
    const props = { userPersonalSettings: { messagingSettings: { shouldOpenFCMInNewWindow: true, alwaysPopOutNewChat: "true" } } };
    assert.equal(windowPopout("content", get, props), true);
    assert.equal(windowPopout("pages", get, props), true);
    // (Only a real true: Teams' own check.)
    assert.equal(windowPopout("chats", get, props), false);
});

test("Find in Settings finds the cards shown and no other, for every set of flags", () => {
    // (Codex on #876: the consolidated card was found with Teams' defaults,
    // which hide it.) Every ECS answer unset, true or false, and chat on,
    // off or unknown by policy.
    const answers = [undefined, true, false];
    const policies = [{}, { "messaging.enableComposeDisabledBasedOnPolicy": true, "messaging.allowUserChat": false },
        { "messaging.enableComposeDisabledBasedOnPolicy": true, "messaging.allowUserChat": true },
        { "messaging.enableComposeDisabledBasedOnPolicy": true }];
    const keys = ["core.enableConsolidatedWindowModeSetting", "core.enableWindowModeLayout", "core.enableFCMWindowModeSetting", "chat.enableNewChatPopOut"];
    const byFlag = { windowConsolidated: "consolidated", windowContent: "content", windowPages: "pages", windowChats: "chats" };
    let n = 0;
    for (let i = 0; i < 3 ** keys.length; i++) {
        for (const policy of policies) {
            const o = { ...policy };
            keys.forEach((k, j) => { const v = answers[Math.floor(i / 3 ** j) % 3]; if (v !== undefined) o[k] = v; });
            const cards = windowCards(readFlags(ecs(o)));
            const shown = cards.consolidated ? ["consolidated"] : cards.rows;
            const found = windowSearchFlags(cards).map((f) => byFlag[f]);
            assert.deepEqual(found, shown, JSON.stringify(o));
            n++;
        }
    }
    assert.equal(n, 324);
    // The index has those flags, on those cards' entries.
    const rs = fs.readFileSync(new URL("../src/settings_search.rs", import.meta.url), "utf8");
    for (const [flag, id] of [["windowConsolidated", "window-mode-section"], ["windowContent", "new-window-section"], ["windowPages", "new-fcm-window-section"], ["windowChats", "new-chat-section"]]) {
        assert.match(rs, new RegExp('e\\("general", "' + id + '", .*Flag\\("' + flag + '"\\)\\),'), flag);
    }
});
