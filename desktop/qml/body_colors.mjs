// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// A read-only event body's own colours in Dark and High contrast, as Teams
// adapts a received body (TASK-0829; Teams' calendar body container,
// adjustAccToTheme). A body's HTML may set colours inline: Teams' meeting
// template writes #242424 text, and a body can set its own white paper
// (`background-color:#ffffff;color:#000000`). Teams goes through every
// element, parents first:
// - Dark: the element's text colour (its own, or the one it inherits) that
//   reads under 4.5:1 on #333333 has its lightness moved to the light end,
//   its hue kept; then its own background that reads under 4.5:1 with that
//   text has its lightness moved away from the text's. Text and background
//   are adapted together, so a white paper with black text becomes a dark
//   paper with light text, and its children's text stands on it.
// - High contrast: every element black, its text and border white; a link
//   and what is in it yellow.
// Light keeps every colour. Tested by desktop/tests/body_colors.test.mjs.

const NAMED = {
    black: "#000000", white: "#ffffff", gray: "#808080", grey: "#808080", silver: "#c0c0c0",
    maroon: "#800000", red: "#ff0000", purple: "#800080", green: "#008000", navy: "#000080",
    blue: "#0000ff", teal: "#008080", olive: "#808000", darkgray: "#a9a9a9", darkgrey: "#a9a9a9",
    dimgray: "#696969", dimgrey: "#696969", darkblue: "#00008b", darkred: "#8b0000", darkgreen: "#006400",
    yellow: "#ffff00", orange: "#ffa500", lightgray: "#d3d3d3", lightgrey: "#d3d3d3", whitesmoke: "#f5f5f5",
};

/// A CSS colour's red, green and blue (0-255), or null when it isn't one
/// this reads (#rgb, #rrggbb, rgb()/rgba(), a few names).
const parsed = new Map();
export function parseColor(value) {
    const key = String(value || "");
    if (parsed.has(key)) return parsed.get(key);
    const rgb = parseOnce(key);
    if (parsed.size < 4096) parsed.set(key, rgb);
    return rgb;
}
function parseOnce(value) {
    const v = String(value || "").replace(/!important/i, "").trim().toLowerCase();
    const hex = NAMED[v] || v;
    let m = /^#([0-9a-f]{3})$/.exec(hex);
    if (m) return [...m[1]].map(c => parseInt(c + c, 16));
    m = /^#([0-9a-f]{6})$/.exec(hex);
    if (m) return [0, 2, 4].map(i => parseInt(m[1].slice(i, i + 2), 16));
    m = /^rgba?\(\s*(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(\d{1,3})\s*(?:,\s*[\d.]+\s*)?\)$/.exec(v);
    if (m) return [m[1], m[2], m[3]].map(n => Math.min(255, Number(n)));
    return null;
}

const lums = new Map();
function luminance(rgb) {
    const key = rgb[0] * 65536 + rgb[1] * 256 + rgb[2];
    let v = lums.get(key);
    if (v === undefined) { v = luminanceOnce(rgb); if (lums.size < 4096) lums.set(key, v); }
    return v;
}
function luminanceOnce(rgb) {
    const [r, g, b] = rgb.map(c => {
        const s = c / 255;
        return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/// WCAG's contrast ratio of two colours (1 to 21).
export function contrast(a, b) {
    const la = luminance(a), lb = luminance(b);
    return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}

// CIE Lab (D65), as the colour library Teams uses converts.
const XN = 0.95047, YN = 1, ZN = 1.08883, T0 = 4 / 29, T1 = 6 / 29, T2 = 3 * T1 * T1, T3 = T1 * T1 * T1;
const toLinear = c => { c /= 255; return c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4); };
const fromLinear = c => 255 * (c <= 0.00304 ? 12.92 * c : 1.055 * Math.pow(c, 1 / 2.4) - 0.055);
const f = t => t > T3 ? Math.cbrt(t) : t / T2 + T0;
const fInv = t => t > T1 ? t * t * t : T2 * (t - T0);

export function toLab(rgb) {
    const [r, g, b] = rgb.map(toLinear);
    const x = f((0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / XN);
    const y = f((0.2126729 * r + 0.7151522 * g + 0.0721750 * b) / YN);
    const z = f((0.0193339 * r + 0.1191920 * g + 0.9503041 * b) / ZN);
    return [Math.max(0, 116 * y - 16), 500 * (x - y), 200 * (y - z)];
}

export function fromLab(lab) {
    const fy = (lab[0] + 16) / 116, fx = fy + lab[1] / 500, fz = fy - lab[2] / 200;
    const x = XN * fInv(fx), y = YN * fInv(fy), z = ZN * fInv(fz);
    return [3.2404542 * x - 1.5371385 * y - 0.4985314 * z,
            -0.9692660 * x + 1.8760108 * y + 0.0415560 * z,
            0.0556434 * x - 0.2040259 * y + 1.0572252 * z].map(c => Math.round(Math.min(255, Math.max(0, fromLinear(c)))));
}

const MIN_CONTRAST = 4.5;
const DARK_BASE = [0x33, 0x33, 0x33];

/// Teams' lightness move: `rgb`'s lightness mapped above the dark base's,
/// then to the far side of the middle from `against` (dark when `against`
/// is light, light when it's dark), its hue kept.
const adapted = new Map();
export function adapt(rgb, against) {
    const key = rgb.join(",") + "/" + against.join(",");
    let v = adapted.get(key);
    if (!v) { v = adaptOnce(rgb, against); if (adapted.size < 4096) adapted.set(key, v); }
    return v;
}
function adaptOnce(rgb, against) {
    const base = toLab(DARK_BASE)[0], lab = toLab(rgb), ref = toLab(against)[0];
    const lo = 50, hi = 50 + base, mid = (hi + lo) / 2;
    let l = lab[0] * ((100 - base) / 100) + base;
    if (ref > mid) {
        l = Math.min(l, 2 * mid - l);
        l = (l - base) * (lo - base) / (mid - base) + base;
    } else {
        l = Math.max(l, 2 * mid - l);
        l = 100 - (100 - l) * (100 - hi) / (100 - mid);
    }
    return fromLab([l, lab[1], lab[2]]);
}

const hex = rgb => "#" + rgb.map(c => c.toString(16).padStart(2, "0")).join("");

// Elements that hold no text of their own (nothing to adapt) or aren't drawn.
const SKIP = new Set(["html", "head", "meta", "title", "style", "script", "link", "base", "br", "wbr"]);
const VOID = new Set(["br", "wbr", "img", "hr", "meta", "link", "input", "col", "area", "base", "source", "embed", "param", "track"]);

function styleOf(attrs) {
    const m = /\sstyle\s*=\s*(?:"([^"]*)"|'([^']*)')/i.exec(attrs);
    return m ? (m[1] !== undefined ? m[1] : m[2]) : null;
}
const ATTR = {};
function attrOf(attrs, name) {
    if (attrs.toLowerCase().indexOf(name) < 0) return null;
    const re = ATTR[name] || (ATTR[name] = new RegExp("\\s" + name + "\\s*=\\s*(?:\"([^\"]*)\"|'([^']*)'|([^\\s>]+))", "i"));
    const m = re.exec(attrs);
    return m ? (m[1] !== undefined ? m[1] : m[2] !== undefined ? m[2] : m[3]) : null;
}
function decl(style, names) {
    let v = null;
    for (const d of String(style || "").split(";")) {
        const m = /^\s*([a-z-]+)\s*:\s*(.*)$/i.exec(d);
        if (m && names.includes(m[1].toLowerCase())) v = m[2];
    }
    return v;
}
// The element's attributes with `props` set in its style (earlier
// declarations of them dropped) and the attributes in `attrs` replaced.
function rewrite(attrs, props, set) {
    let out = attrs;
    for (const [name, value] of Object.entries(set))
        if (attrOf(out, name) !== null)
            out = out.replace(new RegExp("(\\s" + name + "\\s*=\\s*)(?:\"[^\"]*\"|'[^']*'|[^\\s>/]+)", "i"), "$1\"" + value + "\"");
    const keys = Object.keys(props);
    const add = keys.map(k => k + ":" + props[k]).join(";");
    const st = styleOf(out);
    if (st === null) return out.replace(/\s*\/?$/, m => " style=\"" + add + "\"" + m);
    const kept = st.split(";").filter(d => {
        const m = /^\s*([a-z-]+)\s*:/i.exec(d);
        return d.trim() && !(m && keys.includes(m[1].toLowerCase()));
    });
    const q = /\sstyle\s*=\s*"/i.test(out) ? "\"" : "'";
    return out.replace(/(\sstyle\s*=\s*)(?:"[^"]*"|'[^']*')/i, (all, head) => head + q + kept.concat([add]).join(";") + q);
}

// Above this size (characters) a body isn't adapted element by element on
// the window's thread: its own colours and backgrounds are dropped instead,
// so it takes the page's (readable in Dark and High contrast alike). Qt's
// engine adapts a dense 32 KB body (every paragraph and cell coloured) in
// about 30 ms, 57 ms on a loaded laptop (2026-12-24, Qt 6.11.2); a normal
// invitation takes 2-3 ms.
export const MAX_ADAPT = 32 * 1024;

const COLOR_DECL = /^\s*(color|background-color|background)\s*:/i;
/// The simple rule for a big body: every tag's colour and background
/// declarations, and its color and bgcolor attributes, dropped. One pass;
/// a tag is read to its first ">" or "<", so nothing is read twice.
export function plainColors(html, count) {
    count = count || { steps: 0 };
    html = String(html);
    count.steps += html.length;
    const out = [];
    let pos = 0, from = 0, end = -1;
    while (true) {
        const at = html.indexOf("<", from);
        if (at < 0) break;
        // (The next ">" is looked for again only once the last one is passed.)
        if (end <= at) end = html.indexOf(">", at + 1);
        if (end < 0) break;
        const next = html.indexOf("<", at + 1);
        if (next >= 0 && next < end) { from = next; continue; }
        from = end + 1;
        const tag = html.slice(at, end + 1);
        if (!/^<[a-zA-Z]/.test(tag) || !/olor|ackground/i.test(tag)) continue;
        out.push(html.slice(pos, at), tag
            .replace(/(\sstyle\s*=\s*)(?:"([^"]*)"|'([^']*)')/gi, (all, head, dq, sq) => {
                const q = dq !== undefined ? "\"" : "'";
                return head + q + (dq !== undefined ? dq : sq).split(";").filter(d => !COLOR_DECL.test(d)).join(";") + q;
            })
            .replace(/\s(?:color|bgcolor)\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>"']+)/gi, ""));
        pos = end + 1;
    }
    out.push(html.slice(pos));
    return out.join("");
}

// A browser stops nesting at 512 elements; deeper ones inherit from the
// last level and aren't stacked (OST's sanitizer already caps bodies at 64).
export const MAX_DEPTH = 512;

// One start or end tag at `at` (html[at] is "<"): its end (after ">"),
// whether it closes, its name and its attributes; null when there's none
// there. It reads up to the first ">" outside quotes and gives up at any
// "<" on the way, so no character is read by two attempts.
function tagAt(html, at, count) {
    let i = at + 1;
    const close = html.charCodeAt(i) === 47;  // "/"
    if (close) i++;
    const start = i;
    for (;;) {
        const c = html.charCodeAt(i) | 32;  // (lower case for letters)
        const letter = c >= 97 && c <= 122;
        if (!(letter || (i > start && ((c >= 48 && c <= 58) || c === 95 || c === 45 || c === 127)))) break;
        i++;
    }
    if (i === start) return null;
    const name = html.slice(start, i);
    for (let j = i; j < html.length; j++) {
        count.steps++;
        const c = html.charCodeAt(j);
        if (c === 60) return { abort: j };                           // "<"
        if (c === 62) return { end: j + 1, close, name, attrs: html.slice(i, j) };  // ">"
        if (c === 34 || c === 39) {                                   // " '
            // A quoted value is jumped over whole (a data address can be
            // hundreds of KB; a "<" in it is the value's). The next quote is
            // looked for again only once the last one found is passed.
            const q = c === 34 ? "dq" : "sq";
            if (!(count[q] >= j + 1)) {
                const e = html.indexOf(c === 34 ? "\"" : "'", j + 1);
                count.steps += (e < 0 ? html.length : e) - j;
                count[q] = e < 0 ? Infinity : e;
            }
            if (count[q] === Infinity) {
                // Never closed: no tag here; on from the next "<".
                const n = html.indexOf("<", j + 1);
                return { abort: n < 0 ? html.length : n };
            }
            j = count[q];
        }
    }
    return { abort: html.length };
}

/// A body's length as the size limit counts it: without its data addresses
/// (a picture kept as data: in a quoted value), which hold no colours.
export function adaptLength(html) {
    let n = html.length, i = 0;
    while ((i = html.indexOf("data:", i)) >= 0) {
        const q = html[i - 1];
        if (q === "\"" || q === "'") {
            const e = html.indexOf(q, i);
            if (e < 0) break;
            n -= e - i; i = e + 1;
        } else i += 5;
    }
    return n;
}

/// The body `html` with its colours adapted as Teams adapts a received
/// body: `mode` "dark" or "contrast" ("light" leaves it as written);
/// `pageText` the colour its text takes where it sets none. `count`, when
/// given, has `steps` added: the characters read and stack frames looked at
/// (a test checks the work stays linear).
export function adaptBody(html, mode, pageText, count) {
    html = String(html || "");
    count = count || { steps: 0 };
    if (mode !== "dark" && mode !== "contrast") return html;
    count.dq = count.sq = undefined;  // (tagAt's quote finds, for this body)
    if (adaptLength(html) > MAX_ADAPT) return plainColors(html, count);
    const root = parseColor(pageText) || [255, 255, 255];
    const stack = [{ name: "", text: root, link: false }];
    const open = new Map();     // name -> frames of that name on the stack
    let unstacked = 0;          // elements opened beyond MAX_DEPTH, not yet closed
    const out = [];
    let pos = 0, from = 0;
    while (true) {
        const at = html.indexOf("<", from);
        if (at < 0) break;
        count.steps++;
        const t = tagAt(html, at, count);
        if (!t || t.abort !== undefined) { from = t ? t.abort : at + 1; continue; }
        from = t.end;
        const name = t.name.toLowerCase();
        if (t.close) {
            if (unstacked > 0) { unstacked--; continue; }
            if (!open.get(name)) continue;  // nothing of that name open: ignored, as a browser does
            // From the top down; what's above the match is closed with it.
            while (stack.length > 1) {
                count.steps++;
                const e = stack.pop();
                open.set(e.name, open.get(e.name) - 1);
                if (e.name === name) break;
            }
            continue;
        }
        const parent = stack[stack.length - 1];
        const attrs = t.attrs;
        const selfClosing = /\/\s*$/.test(attrs);
        let rewritten = null;
        let text = parent.text, link = parent.link;
        if (!SKIP.has(name)) {
            count.steps += attrs.length;
            const st = styleOf(attrs);
            if (mode === "contrast") {
                // A link, and what is in one, yellow; everything else white on black.
                link = name === "a" || parent.link;
                const fg = link ? "rgb(255, 255, 1)" : "#ffffff";
                const props = link ? { "background-color": "#000000", color: fg } : { "background-color": "#000000", "border-color": "#ffffff", color: fg };
                rewritten = "<" + t.name + rewrite(attrs, props, { color: link ? "#ffff01" : "#ffffff", bgcolor: "#000000" }) + ">";
                text = parseColor(fg);
            } else {
                const props = {}, set = {};
                const own = parseColor(decl(st, ["color"])) || parseColor(attrOf(attrs, "color"));
                text = own || parent.text;
                if (contrast(text, DARK_BASE) < MIN_CONTRAST) {
                    text = adapt(text, DARK_BASE);
                    props.color = hex(text); set.color = hex(text);
                }
                const bg = parseColor(decl(st, ["background-color", "background"])) || parseColor(attrOf(attrs, "bgcolor"));
                if (bg && contrast(bg, text) < MIN_CONTRAST) {
                    const nb = adapt(bg, text);
                    props["background-color"] = hex(nb); set.bgcolor = hex(nb);
                }
                if (Object.keys(props).length) rewritten = "<" + t.name + rewrite(attrs, props, set) + ">";
            }
        }
        if (rewritten !== null) { out.push(html.slice(pos, at), rewritten); pos = t.end; }
        if (VOID.has(name) || selfClosing) continue;
        if (stack.length > MAX_DEPTH) { unstacked++; continue; }
        stack.push({ name, text, link });
        open.set(name, (open.get(name) || 0) + 1);
    }
    out.push(html.slice(pos));
    return out.join("");
}
