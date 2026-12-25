// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// A read-only event body's colours in Dark and High contrast, as Teams adapts
// a received body (desktop/qml/body_colors.mjs, TASK-0829).
// `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import * as B from "../qml/body_colors.mjs";

const DARK_CARD = [0x29, 0x29, 0x29], HC_CARD = [0, 0, 0], LIGHT_CARD = [255, 255, 255];
const PAGE_TEXT = "#ffffff";

// The text colour and the background each text run ends up on: a small
// walk of the output (own style, else inherited; the background the
// nearest element sets, else the card).
function runs(html, card, pageText = PAGE_TEXT) {
    const stack = [{ name: "", fg: B.parseColor(pageText), bg: card }];
    const out = [];
    const re = /<(\/?)([a-zA-Z][\w:-]*)((?:"[^"]*"|'[^']*'|[^'">])*)>|([^<]+)/g;
    let m;
    while ((m = re.exec(html))) {
        if (m[4] !== undefined) { if (m[4].trim()) out.push({ text: m[4].trim(), fg: stack.at(-1).fg, bg: stack.at(-1).bg }); continue; }
        const name = m[2].toLowerCase();
        if (m[1]) { const i = stack.map(e => e.name).lastIndexOf(name); if (i > 0) stack.length = i; continue; }
        if (name === "br") continue;
        const style = (/\sstyle\s*=\s*"([^"]*)"/i.exec(m[3]) || [])[1] || "";
        const val = n => { let v = null; for (const d of style.split(";")) { const x = /^\s*([a-z-]+)\s*:\s*(.*)$/i.exec(d); if (x && x[1].toLowerCase() === n) v = x[2]; } return v; };
        const font = (/\scolor\s*=\s*"([^"]*)"/i.exec(m[3]) || [])[1];
        const bgAttr = (/\sbgcolor\s*=\s*"([^"]*)"/i.exec(m[3]) || [])[1];
        stack.push({ name, fg: B.parseColor(val("color")) || B.parseColor(font) || stack.at(-1).fg, bg: B.parseColor(val("background-color")) || B.parseColor(val("background")) || B.parseColor(bgAttr) || stack.at(-1).bg });
    }
    return out;
}
function assertReadable(html, card, what, pageText) {
    const r = runs(html, card, pageText);
    assert.ok(r.length, what + ": no text");
    for (const t of r) assert.ok(B.contrast(t.fg, t.bg) >= 4.5, `${what}: "${t.text}" ${t.fg} on ${t.bg} is ${B.contrast(t.fg, t.bg).toFixed(2)}:1 in ${html}`);
}

const CASES = {
    "its own background": '<p style="background-color:#ffffff;color:#000000">Meeting agenda</p>',
    "an ancestor's background": '<div style="background-color:#ffffff"><p><span style="color:#000000">Meeting agenda</span></p></div>',
    "a background without a colour": '<p style="background-color:#ffffff">Meeting agenda</p>',
    "a colour without a background": '<p><span style="color:#242424">Microsoft Teams meeting</span></p>',
    "a font tag on a table cell's bgcolor": '<table><tr><td bgcolor="#FFFFFF"><font color="#000000">Agenda</font></td></tr></table>',
};

for (const [what, html] of Object.entries(CASES)) {
    test(`Dark: ${what} reads`, () => assertReadable(B.adaptBody(html, "dark", PAGE_TEXT), DARK_CARD, what));
    test(`High contrast: ${what} reads`, () => assertReadable(B.adaptBody(html, "contrast", PAGE_TEXT), HC_CARD, what));
    test(`Light: ${what} stays as written`, () => {
        assert.equal(B.adaptBody(html, "light", PAGE_TEXT), html);
        assertReadable(html, LIGHT_CARD, what, "#242424");
    });
}

test("Dark adapts the text and its own background together, as Teams does", () => {
    const out = B.adaptBody(CASES["its own background"], "dark", PAGE_TEXT);
    const [run] = runs(out, DARK_CARD);
    // Light text on a dark paper; the background is kept, not dropped.
    assert.ok(B.toLab(run.fg)[0] > 70 && B.toLab(run.bg)[0] < 50, JSON.stringify(run));
    assert.match(out, /background-color:#[0-9a-f]{6}/);
});

test("Dark keeps colours that read on #333333, and their backgrounds when the pair reads", () => {
    const html = '<span style="color:#FFB900">Due</span><span style="color: white !important">x</span><font color="#ffffff">y</font>';
    assert.equal(B.adaptBody(html, "dark", PAGE_TEXT), html);
    const pair = '<p style="background-color:#000080;color:#ffffff">a</p>';
    assert.equal(B.adaptBody(pair, "dark", PAGE_TEXT), pair);
});

test("the meeting template's text reads in Dark, its sizes and links kept", () => {
    const TEMPLATE = '<div style="margin-bottom:24px"><span style="font-size:24px;font-weight:700;color:#242424">Microsoft Teams meeting</span></div>'
        + '<div><span style="font-size:14px;color:#242424">Join: </span><a href="https://teams.microsoft.com/meet/1" style="font-size:14px;color:#5B5FC7">https://teams.microsoft.com/meet/1</a></div>'
        + '<div><span style="font-size:14px;color:#616161">Meeting ID: </span><span style="color:rgb(36, 36, 36)">123 456</span></div>';
    const out = B.adaptBody(TEMPLATE, "dark", PAGE_TEXT);
    assertReadable(out, DARK_CARD, "template");
    assert.match(out, /style="font-size:24px;font-weight:700;color:#[0-9a-f]{6}"/);
    assert.match(out, /style="margin-bottom:24px"/);
    assert.match(out, /href="https:\/\/teams.microsoft.com\/meet\/1"/);
});

test("High contrast: white on black, links and what is in them yellow", () => {
    const out = B.adaptBody('<p style="color:#242424;background:#fff">a <a href="x"><span>b</span></a></p>', "contrast", PAGE_TEXT);
    const r = runs(out, HC_CARD);
    assert.deepEqual(r.map(t => [t.text, t.fg, t.bg]), [["a", [255, 255, 255], [0, 0, 0]], ["b", [255, 255, 1], [0, 0, 0]]]);
});

test("single-quoted styles, self-closing and unclosed tags", () => {
    assert.equal(B.adaptBody("<p style='color:#242424;margin:0'>a</p>", "dark", PAGE_TEXT).replace(/#[0-9a-f]{6}/, "X"), "<p style='margin:0;color:X'>a</p>");
    const out = B.adaptBody('<p style="color:#000">a<br/><img src="i.png"/>b', "dark", PAGE_TEXT);
    assert.match(out, /<br\/>/);
    assertReadable(out, DARK_CARD, "unclosed");
    // A data-style attribute isn't a style.
    assert.equal(B.adaptBody('<p data-style="color:#000">a</p>', "dark", PAGE_TEXT), '<p data-style="color:#000">a</p>');
});

test("contrast is WCAG's; Lab goes there and back", () => {
    assert.equal(Math.round(B.contrast([0, 0, 0], [255, 255, 255])), 21);
    assert.equal(B.contrast([41, 41, 41], [41, 41, 41]), 1);
    assert.deepEqual(B.parseColor("#abc"), [170, 187, 204]);
    assert.deepEqual(B.parseColor("rgba(1, 2, 3, 0.5)"), [1, 2, 3]);
    assert.equal(B.parseColor("currentColor"), null);
    for (const c of [[0, 0, 0], [255, 255, 255], [91, 95, 199], [36, 36, 36]]) assert.deepEqual(B.fromLab(B.toLab(c)), c);
    assert.ok(Math.abs(B.toLab([0x33, 0x33, 0x33])[0] - 21.25) < 0.1);
});

// The work grows with the body, not faster: characters read and stack frames
// looked at, counted (not timed, so it can't flake).
test("a deep, an unclosed and a mismatched body take linear work", () => {
    const bodies = {
        deep: "<div>".repeat(2900) + "x" + "</div>".repeat(2900),
        unclosed: '<div style="color:#000">'.repeat(1300) + "x",
        "raw <": "<a ".repeat(10000),
        "raw < then >": "<a ".repeat(10000) + ">",
        mismatched: "<div>".repeat(2400) + "</span>".repeat(2400) + "x",
        "unclosed quotes": '<a title="x'.repeat(2500) + "<p>y</p>",
        "past the depth cap": "<p>".repeat(B.MAX_DEPTH + 300) + "x" + "</p>".repeat(B.MAX_DEPTH + 300),
    };
    for (const [what, html] of Object.entries(bodies)) {
        assert.ok(html.length <= B.MAX_ADAPT, what);
        for (const mode of ["dark", "contrast"]) {
            const count = { steps: 0 };
            B.adaptBody(html, mode, PAGE_TEXT, count);
            assert.ok(count.steps <= 3 * html.length, `${what} (${mode}): ${count.steps} steps for ${html.length} characters`);
        }
    }
});

test("a body over the size limit only loses its colours and backgrounds, in one pass", () => {
    const big = '<p style="color:#000000;margin:0;background-color:#ffffff">a</p><font color=#000 size=2>b</font><td bgcolor="#fff">c</td>'.repeat(Math.ceil(B.MAX_ADAPT / 100));
    assert.ok(big.length > B.MAX_ADAPT);
    const count = { steps: 0 };
    const out = B.adaptBody(big, "dark", PAGE_TEXT, count);
    assert.ok(!/color|bgcolor|background/i.test(out), out.slice(0, 200));
    assert.match(out, /^<p style="margin:0">a<\/p><font size=2>b<\/font><td>c<\/td>/);
    assert.ok(count.steps <= 2 * big.length);
    assertReadable(out.slice(0, 2000), DARK_CARD, "big");
});

test("a big picture kept as a data address doesn't count toward the limit", () => {
    const pic = '<img width="729" height="400" src="data:image/png;base64,' + "A".repeat(200 * 1024) + '">';
    const html = '<p><span style="color:#242424">Microsoft Teams meeting</span></p>' + pic + '<p title="a<b" style="color:#000000">x</p>';
    assert.ok(html.length > B.MAX_ADAPT && B.adaptLength(html) < 1024, String(B.adaptLength(html)));
    const count = { steps: 0 };
    const out = B.adaptBody(html, "dark", PAGE_TEXT, count);
    // Still adapted element by element: the coloured lines lightened, not dropped.
    assertReadable(out.replace(/src="[^"]*"/, ""), DARK_CARD, "picture body");
    assert.match(out, /<span style="color:#[0-9a-f]{6}">Microsoft Teams meeting/);
    assert.match(out, /<p title="a<b" style="color:#[0-9a-f]{6}">x<\/p>/);
    assert.ok(out.includes("base64," + "A".repeat(200 * 1024) + '"'));
    assert.ok(count.steps <= 2 * html.length, String(count.steps));
});
