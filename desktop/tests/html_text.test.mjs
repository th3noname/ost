// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// QML's edits of sanitized HTML work on its text or on whole tags (Q25
// audit, release candidate 3 L-5). `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { tokens, rewriteTags, replaceInText, indexInText, afterNames, escape, escapeMarked, plainText } from "../qml/html_text.mjs";


test("tokens are tags, entities and text, in order, covering the whole HTML", () => {
    const html = '<p class="a">R&amp;D &lt;x&gt; & more</p><img src="b"';
    const t = tokens(html);
    assert.deepEqual(t.slice(0, 3), [{ tag: '<p class="a">' }, { text: "R" }, { entity: "&amp;" }]);
    assert.equal(t.map(x => x.tag ?? x.entity ?? x.text).join(""), html);
    assert.deepEqual(t.at(-1), { tag: '<img src="b"' });
});

test("a tag is rewritten whole; text that reads like one stays", () => {
    const html = '<h1>Title</h1><p>&lt;h1&gt; src="ost-contact-card"</p><img src="ost-contact-card" alt="c">';
    const out = rewriteTags(html, tag => {
        if (/^<img\s/.test(tag)) return tag.replace(/(\s)src="ost-contact-card"/, '$1src="icon.svg"');
        const h = /^<(\/?)h([123])>$/.exec(tag);
        return h ? (h[1] ? "</p>" : `<p class="h${h[2]}">`) : tag;
    });
    assert.equal(out, '<p class="h1">Title</p><p>&lt;h1&gt; src="ost-contact-card"</p><img src="icon.svg" alt="c">');
});

test("search terms are marked in text only, never in a tag or an entity", () => {
    const re = /(^|[^A-Za-z0-9_])(amp|ost)/gi;
    const out = replaceInText('<a href="https://ost.example/amp">OST &amp; amp</a>', re, "$1<mark>$2</mark>");
    assert.equal(out, '<a href="https://ost.example/amp"><mark>OST</mark> &amp; <mark>amp</mark></a>');
});

test("a separator is found in the text, not in a link", () => {
    const html = '<p>Agenda <a href="https://x.example/________/y">doc</a></p><div>________________</div><p>Join</p>';
    const at = indexInText(html, "________");
    assert.equal(html.slice(0, at), '<p>Agenda <a href="https://x.example/________/y">doc</a></p><div>');
    assert.equal(indexInText("<p>none</p>", "________"), -1);
});

test("a badge goes after each name, found in the text before escaping", () => {
    const badge = '&nbsp;<img src="badge-16.svg" width="16">';
    // "16" would be found in an earlier badge's markup by a search of the
    // escaped result.
    const out = afterNames("Ann <x> added 16 and Bo", ["Ann <x>", "16", "Bo", "", "missing"], escape, badge);
    assert.equal(out, `Ann &lt;x&gt;${badge} added 16${badge} and Bo${badge}`);
    assert.equal(afterNames("a & b", [], escape, badge), "a &amp; b");
});

test("escape: ampersands, angle brackets and quotes become entities, nothing else changes", () => {
    assert.equal(escape(`a & b < c > d "e" it's`), "a &amp; b &lt; c &gt; d &quot;e&quot; it's");
    assert.equal(escape("&amp;"), "&amp;amp;");
    assert.equal(escape("plain text"), "plain text");
    assert.equal(escape(""), "");
    assert.equal(escape(null), "");
    assert.equal(escape(undefined), "");
    assert.equal(escape(0), "0");
    assert.equal(escape(42), "42");
    // As an attribute value: the value can't end the attribute or open a tag.
    const attr = `<a href="${escape('x" onclick="alert(1)')}">${escape("<img src=x>")}</a>`;
    assert.equal(attr, '<a href="x&quot; onclick=&quot;alert(1)">&lt;img src=x&gt;</a>');
    assert.deepEqual(tokens(attr).map(t => t.tag ?? t.entity ?? t.text).filter(x => x.startsWith("<")), ['<a href="x&quot; onclick=&quot;alert(1)">', "</a>"]);
});

test("escapeMarked marks matches of the plain text and escapes everything else", () => {
    const re = /(^|[^A-Za-z0-9_])(r&d|amp|"q")/gi;
    assert.equal(escapeMarked('R&D <amp> "q" &amp;', re, "$1<b>$2</b>"),
                 "<b>R&amp;D</b> &lt;<b>amp</b>&gt; <b>&quot;q&quot;</b> &amp;<b>amp</b>;");
    // The groups are escaped too: no markup from the text, only from the replacement.
    assert.equal(escapeMarked("<x>", /(<)(x)/g, "$1<i>$2</i>"), "&lt;<i>x</i>&gt;");
    // No match, an empty match, null.
    assert.equal(escapeMarked("a<b", /zz/g, "<b>$&</b>"), "a&lt;b");
    assert.equal(escapeMarked("ab", /x*/g, "[$1]"), "ab");
    assert.equal(escapeMarked(null, /a/g, "<b>a</b>"), "");
    // The pattern is left ready for its next use.
    const g = /(b)/g;
    escapeMarked("abc", g, "<b>$1</b>");
    assert.equal(g.lastIndex, 0);
    assert.equal(escapeMarked("abcb", g, "<b>$1</b>"), "a<b>b</b>c<b>b</b>");
});

test("a control row's people are links, each once, the longer name first", async () => {
    const { personLinks } = await import("../qml/html_text.mjs");
    const esc = t => t.replace(/&/g, "&amp;").replace(/</g, "&lt;");
    const people = [{ name: "OST Test 1" }, { name: "OST Test 10" }, { name: "A<B" }];
    assert.equal(
        personLinks("OST Test 1 added OST Test 10 and A<B to the chat.", people, esc, "s", n => n === "A<B" ? "!" : ""),
        "<a href=\"ost:person:0\" style=\"s\">OST Test 1</a> added <a href=\"ost:person:1\" style=\"s\">OST Test 10</a> and <a href=\"ost:person:2\" style=\"s\">A&lt;B</a>! to the chat.");
    assert.equal(personLinks("Nobody here.", people, esc, "s"), "Nobody here.");
});

// TASK-1109: an accessible name never reads markup. A system row's text
// (a person as a link) read "<a href=\"ost:person:1\">Ada</a> added ..."
// as its name; every name that could hold markup goes through plainText.
test("plainText reads a system row as its words", () => {
    assert.equal(plainText('<a href="ost:person:1" style="color:#5B5FC7">Ada Lovelace</a> added <a href="ost:person:2">Grace</a> to the chat.'),
                 "Ada Lovelace added Grace to the chat.");
    assert.equal(plainText("Meeting ended:&nbsp;<b>1h 2m</b>"), "Meeting ended: 1h 2m");
});

test("plainText decodes character references and keeps text that looks like markup once decoded", () => {
    assert.equal(plainText("R&amp;D &lt;b&gt;bold&lt;/b&gt; &quot;q&quot; &#39;s&#x27; &#8212;"), "R&D <b>bold</b> \"q\" 's' \u2014");
    assert.equal(plainText("&bogus; &#0; &#xD800; &#1114112;"), "&bogus;", "an unknown name stays; no NUL, surrogate or out-of-range character");
});

test("plainText puts a space for a break or block, none inside a word", () => {
    assert.equal(plainText("one<br>two<br/>three"), "one two three");
    assert.equal(plainText("<p>First</p><p>Second</p><ul><li>a</li><li>b</li></ul>"), "First Second a b");
    assert.equal(plainText("bo<b>l</b>d <i>it</i>alic <span>x</span>y"), "bold italic xy");
});

test("plainText leaves plain text as it is, its white space collapsed", () => {
    assert.equal(plainText("  Ada   joined\n the chat.  "), "Ada joined the chat.");
    assert.equal(plainText("a < b and c > d"), "a < b and c > d");
    assert.equal(plainText(""), "");
    assert.equal(plainText(undefined), "");
    assert.equal(plainText(null), "");
});
