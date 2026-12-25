// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// An accessible name that could hold markup goes through the one shared
// helper, theme.plain (html_text.mjs plainText; TASK-1109): no name strips
// tags with its own regular expression, which left character references
// ("&amp;", "&nbsp;") and ran words together. `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const qml = join(import.meta.dirname, "..", "qml");

test("no accessible name strips markup by itself", () => {
    const found = [];
    for (const f of readdirSync(qml).filter(f => f.endsWith(".qml")).sort()) {
        readFileSync(join(qml, f), "utf8").split("\n").forEach((line, i) => {
            const at = line.search(/Accessible\.(name|description)\s*:/);
            if (at >= 0 && /\.replace\(\/<\[\^>\]|&nbsp;/.test(line.slice(at))) found.push(`${f}:${i + 1}`);
        });
    }
    assert.deepEqual(found, [], "use theme.plain(html) for these names");
});
