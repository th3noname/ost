// HTML from QML goes through one escaper (theme.esc, html_text.mjs's
// escape: & < > " as entities), never one written by hand, and attribute
// values QML builds are double-quoted, the quote it escapes (TASK-0590;
// the Q25 audit counted 35+ hand-written escapers, some leaving quotes
// as they were). `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";

const qmlDir = new URL("../qml/", import.meta.url);

/// The lines of desktop/qml's QML and scripts matching `re`, but for the
/// files in `except`.
function lines(re, except = new Set()) {
    const found = [];
    for (const name of readdirSync(qmlDir).filter(n => /\.(qml|mjs|js)$/.test(n) && !except.has(n))) {
        readFileSync(new URL(name, qmlDir), "utf8").split("\n").forEach((line, i) => {
            if (re.test(line)) found.push(`${name}:${i + 1}: ${line.trim().slice(0, 120)}`);
        });
    }
    return found;
}

test("no QML escapes HTML by hand: theme.esc does", () => {
    // A replacement that writes &amp; &lt; &gt; or &quot; (decoders, which
    // replace those entities, are fine).
    const handWritten = /\.replace\(\s*(\/[^/]*[&<>"][^/]*\/g?|"[&<>"]"|'[&<>"]')\s*,\s*["'](&amp;|&lt;|&gt;|&quot;)["']/;
    // (markdown_safe.mjs turns "<" into "&lt;" in Markdown, which isn't
    // HTML: the whole of its job, tested by markdown_safe.test.mjs.)
    assert.deepEqual(lines(handWritten, new Set(["html_text.mjs", "markdown_safe.mjs"])), []);
});

test("no attribute value is built inside single quotes", () => {
    // `<font color='` + x: theme.esc leaves ' as it is, so a value in
    // single quotes could end its attribute.
    assert.deepEqual(lines(/=\s*'["`]\s*\+/), []);
});
