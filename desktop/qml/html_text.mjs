// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// QML's edits of sanitized HTML, made on its text or on whole tags, never
// on the markup as one string (Q25 audit, release candidate 3 L-5): a
// search term, a separator or a name is looked for only in the text, so it
// can't match inside a tag, an attribute or an entity, and a tag is only
// ever rewritten whole. Tested by desktop/tests/html_text.test.mjs.

const ENTITY = { "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;" }
const SPECIAL = /[&<>"]/
const SPECIALS = /[&<>"]/g

/// Plain text as HTML text or a double-quoted attribute value: & < > "
/// as entities, so text from anyone never becomes markup and never ends
/// an attribute (theme.esc; the same set as Qt's toHtmlEscaped, which
/// richtext.cpp uses, and html_safe's). Attribute values are always
/// written in double quotes. null and undefined are "".
export function escape(t) {
    const s = t === undefined || t === null ? "" : String(t)
    return SPECIAL.test(s) ? s.replace(SPECIALS, c => ENTITY[c]) : s
}

/// Plain `text` as HTML (`escape`), with each match of `re` (a global
/// pattern, matched against the plain text) written as `replacement`,
/// whose $1…$9 are the match's groups, escaped: a term is found in the
/// text as typed (an "&" or a quote in it too), and markup can only come
/// from `replacement`.
export function escapeMarked(text, re, replacement) {
    const s = text === undefined || text === null ? "" : String(text)
    let out = "", from = 0, m
    re.lastIndex = 0
    while ((m = re.exec(s)) !== null) {
        if (m[0] === "") { re.lastIndex++; continue }
        const groups = m
        out += escape(s.slice(from, m.index)) + replacement.replace(/\$([1-9])/g, (_, d) => escape(groups[d]))
        from = m.index + m[0].length
    }
    re.lastIndex = 0
    return out + escape(s.slice(from))
}

/// The HTML's tokens in order: `{tag}` for a tag ("<...>"), `{entity}` for
/// a character reference ("&amp;"), `{text}` for the text between them.
export function tokens(html) {
    const out = []
    const re = /(<[^>]*>?)|(&#?[A-Za-z0-9]+;)|([^<&]+|&)/g
    const s = String(html || "")
    let m
    while ((m = re.exec(s)) !== null) {
        if (m[1] !== undefined) out.push({ tag: m[1] })
        else if (m[2] !== undefined) out.push({ entity: m[2] })
        else out.push({ text: m[3] })
    }
    return out
}

const NAMED = { amp: "&", lt: "<", gt: ">", quot: "\"", apos: "'", nbsp: " " };
// Tags that end a line or a block: a space where they were, so words on
// either side don't run together.
const BREAKS = /^<\/?(br|p|div|li|tr|td|th|h[1-6]|blockquote|ul|ol|table|hr)\b/i;

/// The text the HTML shows, as a screen reader should read it: no tags
/// (a line or block break as one space), character references as their
/// characters (&nbsp; as a space), runs of white space as one, trimmed.
/// Plain text without markup comes back as it is, trimmed and with its
/// white space collapsed. The one place QML turns markup into an
/// accessible name (TASK-1109): theme.plain.
export function plainText(html) {
    let out = "";
    for (const t of tokens(html)) {
        // (A "<" that starts no tag, "a < b", is the text's own.)
        if (t.tag !== undefined && !/^<[/!A-Za-z]/.test(t.tag)) out += t.tag;
        else if (t.tag !== undefined) out += BREAKS.test(t.tag) ? " " : "";
        else if (t.entity !== undefined) out += decodeEntity(t.entity);
        else out += t.text;
    }
    return out.replace(/\s+/g, " ").trim();
}

function decodeEntity(e) {
    const name = e.slice(1, -1);
    if (Object.prototype.hasOwnProperty.call(NAMED, name)) return NAMED[name];
    const m = /^#(x[0-9a-f]+|[0-9]+)$/i.exec(name);
    if (m) {
        const n = m[1][0] === "x" || m[1][0] === "X" ? parseInt(m[1].slice(1), 16) : parseInt(m[1], 10);
        if (n > 0 && n <= 0x10ffff && !(n >= 0xd800 && n <= 0xdfff)) return String.fromCodePoint(n);
        return "";
    }
    return e;
}

/// The HTML with each tag replaced by `rewrite(tag)` (the tag itself when
/// it gives nothing back); text and entities stay as they are. (One pass;
/// sanitized text holds no "<", only "&lt;".)
export function rewriteTags(html, rewrite) {
    return String(html || "").replace(/<[^>]*>?/g, tag => rewrite(tag) || tag)
}

/// The HTML with `re` (a global pattern) replaced by `replacement` in its
/// text runs only: never inside a tag or an entity.
export function replaceInText(html, re, replacement) {
    return String(html || "").replace(/(<[^>]*>?)|(&#?[A-Za-z0-9]+;)|([^<&]+|&)/g,
                                      (m, tag, entity, text) => text !== undefined ? text.replace(re, replacement) : m)
}

/// Where `needle` first appears in the HTML's text (not in a tag or an
/// entity), as an index into the HTML; -1 when it doesn't.
export function indexInText(html, needle) {
    let at = 0
    for (const t of tokens(html)) {
        const part = t.tag !== undefined ? t.tag : t.entity !== undefined ? t.entity : t.text
        if (t.text !== undefined) {
            const i = part.indexOf(needle)
            if (i >= 0) return at + i
        }
        at += part.length
    }
    return -1
}

/// Plain `text` as HTML (`escape`), with `markup` (OST's own fixed
/// markup) after the first place each of `names` appears in the text.
/// Names are found in the text before it is escaped, so one can never
/// land inside markup already put in.
export function afterNames(text, names, escape, markup) {
    const s = String(text || "")
    const ends = []
    for (const n of names || []) {
        const name = String(n || "")
        if (!name) continue
        const i = s.indexOf(name)
        if (i >= 0 && ends.indexOf(i + name.length) < 0) ends.push(i + name.length)
    }
    ends.sort((a, b) => a - b)
    let out = "", from = 0
    for (const e of ends) {
        out += escape(s.slice(from, e)) + markup
        from = e
    }
    return out + escape(s.slice(from))
}

/// A control row's plain `text` as HTML (`escape`) with each of `people`
/// ({name}) a link `ost:person:{i}` in `style` where its name first appears
/// (Teams' persona buttons: the initiator and the people added or removed),
/// and `after(name)` (OST's own fixed markup, or "") after it. Overlapping
/// names (one inside another) keep the first found; the longer name is
/// looked for first.
export function personLinks(text, people, escape, style, after) {
    const s = String(text || "")
    const order = (people || []).map((p, i) => ({ i, name: String((p && p.name) || "") }))
        .filter(p => p.name).sort((a, b) => b.name.length - a.name.length)
    const spans = []
    for (const p of order) {
        let at = s.indexOf(p.name)
        while (at >= 0 && spans.some(r => at < r.end && at + p.name.length > r.start)) at = s.indexOf(p.name, at + 1)
        if (at >= 0) spans.push({ start: at, end: at + p.name.length, i: p.i, name: p.name })
    }
    spans.sort((a, b) => a.start - b.start)
    let out = "", from = 0
    for (const r of spans) {
        out += escape(s.slice(from, r.start)) + "<a href=\"ost:person:" + r.i + "\" style=\"" + style + "\">" + escape(r.name) + "</a>" + (after ? after(r.name) : "")
        from = r.end
    }
    return out + escape(s.slice(from))
}
