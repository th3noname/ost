// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// OST's Loop page host (desktop/src/loop_host.js, TASK-0591): in the host
// page's main world it talks to OST's bridge (loop_bridge.js) by window
// messages from this same window only, takes only the first config, and
// takes a reply only for a request it made. Node's own test runner, no
// packages: `node --test desktop/tests/`.
//
// The script runs in a sandbox standing in for the host page, with a
// stand-in Fluid loader whose dependency container keeps what the host
// registers (Teams' host services: tokens, @mentions, the theme, the
// commanding surface). The frame it makes never loads, so the start stops
// there.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const SOURCE = readFileSync(new URL("../src/loop_host.js", import.meta.url), "utf8");
const ORIGIN = "https://teams.cloud.microsoft";
const CONFIG = JSON.stringify({ kind: "chat", mode: "load", audience: "Production", hostName: "Teams", user: { tid: "t", oid: "o" } });
// The sandbox's objects as plain ones (another realm's prototypes).
const plain = x => JSON.parse(JSON.stringify(x));
const settle = () => new Promise(r => setImmediate(r));

function page({ fluid = true, pre = "" } = {}) {
    const posted = [];
    const listeners = [];
    const containers = [];
    const element = () => ({
        style: {}, setAttribute() {}, addEventListener() {},
        getBoundingClientRect: () => ({ left: 10, top: 20 })
    });
    class DependencyContainer {
        constructor() { this.services = new Map(); containers.push(this) }
        register(name, p) { this.services.set(name, p) }
        has(name) { return this.services.has(name) }
    }
    const sandbox = {
        location: { origin: ORIGIN },
        crypto: { randomUUID: () => "00000000-0000-4000-8000-000000000000" },
        console: { warn() {}, info() {}, log() {} },
        fetch: () => new Promise(() => {}),
        setTimeout, URL, URLSearchParams,
        scrollX: 0, scrollY: 0,
        MouseEvent: function (type) { this.type = type; this.defaultPrevented = false; this.preventDefault = () => { this.defaultPrevented = true } },
        document: {
            createElement: element,
            body: { appendChild() {} },
            documentElement: { setAttribute() {}, style: {} }
        },
        addEventListener: (type, f) => { if (type === "message") listeners.push(f) },
        postMessage: (data, origin) => posted.push({ data, origin })
    };
    if (fluid) sandbox.OstFluid = { DependencyContainer };
    vm.createContext(sandbox);
    const run = code => vm.runInContext(code, sandbox);
    run("var window = globalThis;");
    if (pre) run(pre);
    run(SOURCE);
    const win = run("window");
    // A message as the bridge (or another window) posts it.
    const send = (data, source = win) => { for (const f of listeners) f({ data, source, origin: ORIGIN }) };
    const bridge = data => send(Object.assign({ ostLoop: true }, data));
    // What the host posted to the bridge: its requests and events.
    const sent = dir => posted.filter(p => p.data.dir === dir).map(p => plain(p.data));
    const events = name => sent("event").filter(e => e.name === name).map(e => JSON.parse(e.json));
    // A host service the start registered.
    const service = name => containers[0].services.get(name);
    return { posted, listeners, containers, send, bridge, sent, events, service, win, run };
}

async function started(config = CONFIG, pre = "") {
    const p = page({ pre });
    p.bridge({ dir: "config", json: config });
    await settle();
    return p;
}

test("the host says hello to its own window's origin when it starts", () => {
    const p = page();
    assert.deepEqual(plain(p.posted), [{ data: { ostLoop: true, dir: "hello" }, origin: ORIGIN }]);
});

test("only this window's first readable config starts the host", async () => {
    const p = page();
    p.send({ ostLoop: true, dir: "config", json: CONFIG }, {});
    p.send({ ostLoop: true, dir: "config", json: CONFIG }, null);
    p.send({ dir: "config", json: CONFIG });
    p.bridge({ dir: "config", json: "{not json" });
    await settle();
    assert.equal(p.containers.length, 0);
    p.bridge({ dir: "config", json: CONFIG });
    p.bridge({ dir: "config", json: CONFIG });
    await settle();
    assert.equal(p.containers.length, 1);
});

test("without the Fluid loader the start fails with an error event", async () => {
    const p = page({ fluid: false });
    p.bridge({ dir: "config", json: CONFIG });
    await settle();
    assert.deepEqual(p.events("error").map(e => e.stage), ["start"]);
});

test("a token request takes only the reply to its own id, from this window, once", async () => {
    const p = await started();
    const tokens = await p.service("TokenProvider");
    let got = null;
    tokens.getToken(["https://x.sharepoint.com/.default"]).then(t => { got = plain(t) });
    const [req] = p.sent("request");
    assert.equal(req.kind, "token");
    assert.deepEqual(JSON.parse(req.payload).scopes, ["https://x.sharepoint.com/.default"]);
    assert.ok(p.posted.every(x => x.origin === ORIGIN));
    // Another window, another id, an id that isn't a string, no marker.
    p.send({ ostLoop: true, dir: "reply", id: req.id, json: '{"token":"other"}' }, {});
    p.bridge({ dir: "reply", id: "l999", json: '{"token":"other"}' });
    p.bridge({ dir: "reply", id: { toString: () => req.id }, json: '{"token":"other"}' });
    p.send({ dir: "reply", id: req.id, json: '{"token":"other"}' });
    await settle();
    assert.equal(got, null);
    p.bridge({ dir: "reply", id: req.id, json: '{"token":"t1","fromCache":true}' });
    await settle();
    assert.deepEqual(got, { token: "t1", fromCache: true });
    // Its id is used up: a second reply changes nothing.
    p.bridge({ dir: "reply", id: req.id, json: '{"token":"t2"}' });
    await settle();
    assert.deepEqual(got, { token: "t1", fromCache: true });
});

test("a token reply without a token, or unreadable, fails the request", async () => {
    const p = await started();
    const tokens = await p.service("TokenProvider");
    const failed = [];
    tokens.getToken("a").catch(e => failed.push(e.errorType));
    tokens.getToken("b").catch(e => failed.push(e.errorType));
    const [a, b] = p.sent("request");
    p.bridge({ dir: "reply", id: a.id, json: '{"error":"no"}' });
    p.bridge({ dir: "reply", id: b.id, json: "{not json" });
    await settle();
    assert.deepEqual(failed, ["authorizationError", "authorizationError"]);
});

test("@mention suggestions take only an array of people", async () => {
    const p = await started();
    const people = await p.service("PeopleService");
    const got = [];
    people.searchForMention("@ad").then(r => got.push(plain(r)));
    people.searchForMention("x").then(r => got.push(plain(r)));
    const [a, b] = p.sent("request");
    assert.equal(JSON.parse(a.payload).query, "ad");
    p.bridge({ dir: "reply", id: a.id, json: '{"people":[{"id":"1"}]}' });
    p.bridge({ dir: "reply", id: b.id, json: '{"people":"x"}' });
    await settle();
    assert.deepEqual(got, [[{ id: "1" }], []]);
});

test("the theme changes only for this window's message naming one", async () => {
    const p = await started();
    const styling = await p.service("StylingProvider");
    const names = [];
    styling.on("themeNameChanged", t => names.push(t));
    p.send({ ostLoop: true, dir: "theme", theme: "contrast" }, {});
    p.bridge({ dir: "theme", theme: { toString: () => "contrast" } });
    p.bridge({ dir: "theme" });
    p.bridge({ dir: "theme", theme: "dark" });
    assert.deepEqual(names, ["dark"]);
    assert.equal(styling.currentThemeName, "dark");
});

test("the title and the serialized content answer this window only", async () => {
    const p = await started();
    p.send({ ostLoop: true, dir: "titleText" }, {});
    p.send({ ostLoop: true, dir: "serialize" }, {});
    await settle();
    assert.deepEqual(p.events("titleText"), []);
    assert.deepEqual(p.events("serialized"), []);
    p.bridge({ dir: "titleText" });
    p.bridge({ dir: "serialize" });
    await settle();
    assert.deepEqual(p.events("titleText"), [{ title: "" }]);
    assert.deepEqual(p.events("serialized"), [{ ok: false, content: "" }]);
});

test("the commanding surface runs only the shown display's own commands", async () => {
    const p = await started();
    const surface = await p.service("CommandingSurfaceTreeViewProvider");
    const ran = [];
    const command = id => ({ id, displayName: id, execute: ev => ran.push([id, ev.type, ev.nativeEvent.type]) });
    let dismissed = 0;
    surface.display({ coordinates: { clientX: 5, clientY: 6 }, mainBodyCommands: [command("bold"), command("italic")], onDismiss: () => dismissed++ });
    const [shown] = p.events("commanding");
    assert.deepEqual([shown.x, shown.y], [15, 26]);
    const [bold, italic] = shown.main;
    const commanding = m => p.bridge({ dir: "commanding", json: JSON.stringify(m) });
    // Another window, an earlier display, a key it didn't show.
    p.send({ ostLoop: true, dir: "commanding", json: JSON.stringify({ seq: shown.seq, op: "exec", key: bold.key }) }, {});
    commanding({ seq: shown.seq - 1, op: "exec", key: bold.key });
    commanding({ seq: shown.seq, op: "exec", key: "k99" });
    commanding({ seq: shown.seq, op: "run", key: bold.key });
    assert.deepEqual(ran, []);
    assert.equal(dismissed, 0);
    commanding({ seq: shown.seq, op: "exec", key: italic.key });
    assert.deepEqual(ran, [["italic", "click", "click"]]);
    assert.equal(dismissed, 1);
    assert.deepEqual(p.events("commandingExecuted"), [{ id: "italic" }]);
    // The display is closed: its commands don't run again.
    commanding({ seq: shown.seq, op: "exec", key: bold.key });
    assert.deepEqual(ran, [["italic", "click", "click"]]);
});

test("a commanding message that isn't an object is ignored", async () => {
    const p = await started();
    const surface = await p.service("CommandingSurfaceTreeViewProvider");
    surface.display({ mainBodyCommands: [] });
    for (const json of ["null", "5", '"exec"', "[]", "{not json"])
        p.bridge({ dir: "commanding", json });
    assert.deepEqual(p.events("commandingDismiss"), []);
    p.bridge({ dir: "commanding", json: JSON.stringify({ seq: 1, op: "dismiss" }) });
    assert.equal(p.events("commandingDismiss").length, 1);
});

test("a second copy of the script adds nothing", () => {
    const p = page();
    p.run(SOURCE);
    assert.equal(p.listeners.length, 1);
    assert.equal(p.posted.length, 1);
});

// Teams' theme properties as OST builds them (backend_app_host.rs): the
// dumped light set, and the dark and high-contrast ones.
const THEMES = "window.__ostLoopTeamsTheme = " + readFileSync(new URL("../src/loop_theme_light.json", import.meta.url), "utf8")
    + ";\nwindow.__ostLoopTeamsThemes = { dark: " + readFileSync(new URL("../src/loop_theme_dark.json", import.meta.url), "utf8")
    + ", contrast: " + readFileSync(new URL("../src/loop_theme_contrast.json", import.meta.url), "utf8") + " };";
const config = (kind, theme) => JSON.stringify({ kind, theme, mode: "load", audience: "Production", hostName: "Teams", user: { tid: "t", oid: "o" } });
const props = styling => Object.fromEntries(styling.themeProperties);
const backgrounds = p => [1, 2, 3].map(n => p["--colorNeutralBackground" + n]);

test("a calendar card's Loop page gets Teams' calendar colours; a chat's keeps the dumped ones", async () => {
    for (const [theme, card, chat] of [
        ["default", ["#ffffff", "#fafafa", "#f5f5f5"], ["#fff", "#fafafa", "#ffffff"]],
        ["dark", ["#292929", "#242424", "#1f1f1f"], ["#1f1f1f", "#242424", "#292929"]],
    ]) {
        const cal = props(await (await started(config("calendarNotes", theme), THEMES)).service("StylingProvider"));
        const own = props(await (await started(config("chat", theme), THEMES)).service("StylingProvider"));
        assert.deepEqual(backgrounds(cal), card, theme);
        assert.deepEqual(backgrounds(own), chat, theme);
        // The chat page's layout values aren't handed to the card.
        assert.equal(cal["--scriptor-canvasLeftMargin"], undefined, theme);
        assert.equal(cal["--scriptor-paragraphContentWidth"], undefined, theme);
        assert.equal(own["--scriptor-canvasLeftMargin"], "40px", theme);
        assert.equal(cal["--ms-themeColorWarningIcon"], "var(--colorNeutralForeground1)", theme);
        // Every other token is the dumped one.
        const changed = Object.keys(own).filter(k => cal[k] !== own[k]).sort();
        assert.deepEqual(changed, ["--colorNeutralBackground1", "--colorNeutralBackground3",
            "--scriptor-canvasLeftMargin", "--scriptor-paragraphContentWidth"], theme);
        assert.equal(cal["--ms-themeColorThemeName"], theme);
    }
});

test("the calendar card's colours follow a theme change", async () => {
    const p = await started(config("calendarNotes", "default"), THEMES);
    const styling = await p.service("StylingProvider");
    p.bridge({ dir: "theme", theme: "dark" });
    assert.deepEqual(backgrounds(props(styling)), ["#292929", "#242424", "#1f1f1f"]);
    p.bridge({ dir: "theme", theme: "default" });
    assert.deepEqual(backgrounds(props(styling)), ["#ffffff", "#fafafa", "#f5f5f5"]);
});
