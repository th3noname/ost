// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! `RichText`: the compose box's formatting, as Teams' formatting bar
//! applies it. A QML item placed inside a TextEdit; it edits that
//! TextEdit's QTextDocument (src/richtext.cpp) and writes it out as clean
//! HTML for `teams_html_with_media`.
//!
//! In received messages it finds inline code's place in the laid-out text,
//! for QML to draw Teams' box behind it (`code_boxes`).

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QtQuick/QQuickItem>);
        type QQuickItem;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[base = QQuickItem]
        type RichText = super::RichTextRust;
    }

    unsafe extern "RustQt" {
        /// Apply a command to the text from `a` to `b` (bold, italic,
        /// underline, strike, bg/fg/size with a value or "", code, clear,
        /// heading 0-3, indent, outdent, hr, quote, codeblock, lang, reset:
        /// an empty box back to a plain paragraph).
        #[qinvokable]
        fn apply(self: Pin<&mut RichText>, a: i32, b: i32, op: &QString, arg: &QString);
        /// What applies at `pos`, as JSON.
        #[qinvokable]
        fn state(self: Pin<&mut RichText>, pos: i32) -> QString;
        /// The word Ctrl+B/I/U takes with nothing selected, "a,b", or ""
        /// when the format is for the next text typed (Teams' word rule).
        #[qinvokable]
        #[cxx_name = "caretWord"]
        fn caret_word(self: Pin<&mut RichText>, pos: i32) -> QString;
        /// Teams' Markdown autoformat after a character typed just before
        /// `pos`: JSON {pos, off} (the cursor's place, the inline format
        /// the next text leaves off), or {} when nothing matched.
        #[qinvokable]
        fn autoformat(self: Pin<&mut RichText>, pos: i32) -> QString;
        /// The text as clean HTML.
        #[qinvokable]
        #[cxx_name = "exportHtml"]
        fn export_html(self: Pin<&mut RichText>) -> QString;
        /// Put HTML this item exported back in the (empty) box with every
        /// format it had: quotes, code blocks, tables, lists, headings,
        /// inline code, links, and mentions in `mention_color` (a draft
        /// coming back).
        #[qinvokable]
        #[cxx_name = "importHtml"]
        fn import_html(self: Pin<&mut RichText>, html: &QString, mention_color: &QString);
        /// The quote and code runs, as JSON, for QML to draw behind.
        #[qinvokable]
        fn regions(self: Pin<&mut RichText>) -> QString;
        /// Received inline code (the runs set in `family`): room beside
        /// each run, and its boxes, as JSON {border, dpr, settled, boxes:
        /// [{x, y, w, h, open_start, open_end}]}, for QML to draw behind
        /// the text. Not settled: ask again once the text is laid out anew.
        #[qinvokable]
        #[cxx_name = "codeBoxes"]
        fn code_boxes(self: Pin<&mut RichText>, family: &QString) -> QString;
        /// Chips (Intelligent call delegation's Custom instructions): fill
        /// the box with JSON parts [{text} | {kind, name, mri, tenantId, w,
        /// h}].
        #[qinvokable]
        #[cxx_name = "chipsLoad"]
        fn chips_load(self: Pin<&mut RichText>, parts: &QString);
        /// Put a chip (JSON {kind, name, mri, tenantId, w, h}) in place of
        /// `from`..`to`, a space after it; the position after the space.
        #[qinvokable]
        #[cxx_name = "chipInsert"]
        fn chip_insert(self: Pin<&mut RichText>, from: i32, to: i32, chip: &QString) -> i32;
        /// The text with each chip as Teams' `<route|contact …>` tag.
        #[qinvokable]
        #[cxx_name = "chipsRaw"]
        fn chips_raw(self: Pin<&mut RichText>) -> QString;
        /// Where the chips sit, as JSON [{pos, kind, name, x, base, w, h}].
        #[qinvokable]
        #[cxx_name = "chipBoxes"]
        fn chip_boxes(self: Pin<&mut RichText>) -> QString;
        /// Where a spelling mark's wavy line runs under the text at each
        /// of `positions` (JSON numbers): its centre below the top of the
        /// position's line, as JSON (null where the text isn't laid out).
        #[qinvokable]
        #[cxx_name = "spellingMarkLines"]
        fn spelling_mark_lines(self: Pin<&mut RichText>, positions: &QString) -> QString;
    }

    impl cxx_qt::Constructor<()> for RichText {}
}

use core::pin::Pin;
use cxx_qt_lib::QString;
use std::ffi::{CStr, CString};

/// A string richtext.cpp made for Rust: null, or `malloc`ed, NUL-terminated
/// UTF-8 that only `ost_rich_free` may release. Only the declarations
/// below produce one (its pointer is private to this module), so [`take`]
/// can be safe: it never sees a pointer from anywhere else.
#[repr(transparent)]
struct RichOwned(*mut core::ffi::c_char);

unsafe extern "C" {
    fn ost_rich_apply(
        helper: *mut core::ffi::c_void,
        a: i32,
        b: i32,
        op: *const core::ffi::c_char,
        arg: *const core::ffi::c_char,
    );
    fn ost_rich_state(helper: *mut core::ffi::c_void, pos: i32) -> RichOwned;
    fn ost_rich_caret_word(helper: *mut core::ffi::c_void, pos: i32) -> RichOwned;
    fn ost_rich_autoformat(helper: *mut core::ffi::c_void, pos: i32) -> RichOwned;
    fn ost_rich_export(helper: *mut core::ffi::c_void) -> RichOwned;
    fn ost_rich_regions(helper: *mut core::ffi::c_void) -> RichOwned;
    fn ost_rich_import(
        helper: *mut core::ffi::c_void,
        blocks_json: *const core::ffi::c_char,
        mention_color: *const core::ffi::c_char,
    );
    fn ost_rich_free(s: *mut core::ffi::c_char);
    fn ost_rich_chips_load(helper: *mut core::ffi::c_void, parts: *const core::ffi::c_char);
    fn ost_rich_chip_insert(
        helper: *mut core::ffi::c_void,
        from: i32,
        to: i32,
        chip: *const core::ffi::c_char,
    ) -> i32;
    fn ost_rich_chips_raw(helper: *mut core::ffi::c_void) -> RichOwned;
    fn ost_rich_chip_boxes(helper: *mut core::ffi::c_void) -> RichOwned;
    fn ost_rich_dpr(helper: *mut core::ffi::c_void) -> f64;
    fn ost_rich_line_ascents(
        helper: *mut core::ffi::c_void,
        positions: *const core::ffi::c_char,
    ) -> RichOwned;
    fn ost_rich_code_runs(
        helper: *mut core::ffi::c_void,
        family: *const core::ffi::c_char,
        room: f64,
    ) -> RichOwned;
}

#[derive(Default)]
pub struct RichTextRust;

impl cxx_qt::Constructor<()> for qobject::RichText {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = ();

    fn route_arguments(_: ()) -> ((), (), ()) {
        ((), (), ())
    }

    fn new(_: ()) -> RichTextRust {
        RichTextRust
    }
}

/// A C string from richtext.cpp, copied and freed (once: `p` is moved in).
fn take(p: RichOwned) -> QString {
    let p = p.0;
    if p.is_null() {
        return QString::default();
    }
    // SAFETY: a RichOwned is null (checked) or a NUL-terminated string
    // richtext.cpp allocated for us, alive until freed below.
    let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    // SAFETY: freed once, with richtext.cpp's own free, and not used after
    // (`s` is a copy).
    unsafe { ost_rich_free(p) };
    QString::from(s.as_str())
}

impl qobject::RichText {
    /// This item for richtext.cpp, which uses it only during the call that
    /// passes it (as the QQuickItem it is, on the GUI thread QML calls
    /// from) and keeps no pointer to it.
    fn this(self: Pin<&mut Self>) -> *mut core::ffi::c_void {
        crate::ffi::item_ptr::<_, qobject::QQuickItem>(self)
    }

    pub fn apply(self: Pin<&mut Self>, a: i32, b: i32, op: &QString, arg: &QString) {
        let (Ok(op), Ok(arg)) = (CString::new(op.to_string()), CString::new(arg.to_string()))
        else {
            return;
        };
        let me = self.this();
        // SAFETY: `me` is this live item; the strings outlive the call.
        unsafe { ost_rich_apply(me, a, b, op.as_ptr(), arg.as_ptr()) };
    }

    pub fn state(self: Pin<&mut Self>, pos: i32) -> QString {
        let me = self.this();
        // SAFETY: `me` is this live item.
        take(unsafe { ost_rich_state(me, pos) })
    }

    pub fn caret_word(self: Pin<&mut Self>, pos: i32) -> QString {
        let me = self.this();
        // SAFETY: `me` is this live item.
        take(unsafe { ost_rich_caret_word(me, pos) })
    }

    pub fn autoformat(self: Pin<&mut Self>, pos: i32) -> QString {
        let me = self.this();
        // SAFETY: `me` is this live item.
        take(unsafe { ost_rich_autoformat(me, pos) })
    }

    pub fn regions(self: Pin<&mut Self>) -> QString {
        let me = self.this();
        // SAFETY: `me` is this live item.
        take(unsafe { ost_rich_regions(me) })
    }

    pub fn code_boxes(self: Pin<&mut Self>, family: &QString) -> QString {
        let Ok(family) = CString::new(family.to_string()) else {
            return QString::default();
        };
        let me = self.this();
        // SAFETY: `me` is this live item.
        let dpr = unsafe { ost_rich_dpr(me) };
        let border = code_border(dpr);
        // SAFETY: `me` is this live item; `family` outlives the call.
        let runs = take(unsafe { ost_rich_code_runs(me, family.as_ptr(), code_room(border)) });
        QString::from(code_boxes_json(&runs.to_string(), dpr).as_str())
    }

    pub fn chips_load(self: Pin<&mut Self>, parts: &QString) {
        let Ok(parts) = CString::new(parts.to_string()) else {
            return;
        };
        let me = self.this();
        // SAFETY: `me` is this live item; `parts` outlives the call.
        unsafe { ost_rich_chips_load(me, parts.as_ptr()) };
    }

    pub fn chip_insert(self: Pin<&mut Self>, from: i32, to: i32, chip: &QString) -> i32 {
        let Ok(chip) = CString::new(chip.to_string()) else {
            return -1;
        };
        let me = self.this();
        // SAFETY: `me` is this live item; `chip` outlives the call.
        unsafe { ost_rich_chip_insert(me, from, to, chip.as_ptr()) }
    }

    pub fn chips_raw(self: Pin<&mut Self>) -> QString {
        let me = self.this();
        // SAFETY: `me` is this live item.
        take(unsafe { ost_rich_chips_raw(me) })
    }

    pub fn chip_boxes(self: Pin<&mut Self>) -> QString {
        let me = self.this();
        // SAFETY: `me` is this live item.
        take(unsafe { ost_rich_chip_boxes(me) })
    }

    pub fn spelling_mark_lines(self: Pin<&mut Self>, positions: &QString) -> QString {
        let Ok(positions) = CString::new(positions.to_string()) else {
            return QString::from("[]");
        };
        let me = self.this();
        // SAFETY: `me` is this live item.
        let dpr = unsafe { ost_rich_dpr(me) };
        // SAFETY: `me` is this live item; `positions` outlives the call.
        let ascents = take(unsafe { ost_rich_line_ascents(me, positions.as_ptr()) });
        let lines: Vec<serde_json::Value> =
            serde_json::from_str::<Vec<Option<f64>>>(&ascents.to_string())
                .unwrap_or_default()
                .into_iter()
                .map(|a| {
                    a.map_or(serde_json::Value::Null, |a| {
                        serde_json::json!(spelling_mark_centre(a, dpr))
                    })
                })
                .collect();
        QString::from(serde_json::Value::Array(lines).to_string().as_str())
    }

    pub fn export_html(self: Pin<&mut Self>) -> QString {
        let me = self.this();
        // SAFETY: `me` is this live item.
        take(unsafe { ost_rich_export(me) })
    }

    pub fn import_html(self: Pin<&mut Self>, html: &QString, mention_color: &QString) {
        // The blocks are read here (teams-cli's compose_blocks); richtext.cpp
        // builds them into the document.
        let blocks = teams_cli::api::compose_blocks::compose_blocks_json(&html.to_string());
        let (Ok(blocks), Ok(color)) = (
            CString::new(blocks),
            CString::new(mention_color.to_string()),
        ) else {
            return;
        };
        let me = self.this();
        // SAFETY: `me` is this live item; the strings outlive the call.
        unsafe { ost_rich_import(me, blocks.as_ptr(), color.as_ptr()) };
    }
}

// Teams' inline code as received ("OST TEST 70", measured on winpc): a box
// with padding 4, a 0.67 border and margin 0 2 around the glyphs. Chromium
// draws it 4.67 out from the glyphs' content area (the font's ascent and
// descent, in whole device pixels) and leaves the margin outside it; a
// box broken over lines is open where the line breaks (box-decoration-break
// slice), one box per line.
const CODE_PADDING: f64 = 4.0;
const CODE_MARGIN: f64 = 2.0;
const CODE_BORDER: f64 = 0.67;

/// The border as Chromium draws it: whole device pixels, at least one.
fn code_border(dpr: f64) -> f64 {
    let dpr = if dpr > 0.0 { dpr } else { 1.0 };
    (CODE_BORDER * dpr + 1e-6).floor().max(1.0) / dpr
}

/// The room beside a run: margin, border and padding.
fn code_room(border: f64) -> f64 {
    CODE_MARGIN + border + CODE_PADDING
}

/// One line's piece of a run (richtext.cpp's `ost_rich_code_runs`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct CodeRun {
    /// Where the glyphs start.
    x0: f64,
    /// Where the room after the run ends (or, broken, its last glyph).
    x1: f64,
    base: f64,
    ascent: f64,
    descent: f64,
    open_start: bool,
    open_end: bool,
}

/// The box (x, y, w, h) around a run's piece, its edges on device pixels.
fn code_box(r: &CodeRun, dpr: f64) -> (f64, f64, f64, f64) {
    let dpr = if dpr > 0.0 { dpr } else { 1.0 };
    let snap = |v: f64| (v * dpr).round() / dpr;
    let out = CODE_PADDING + code_border(dpr);
    let left = if r.open_start { r.x0 } else { r.x0 - out };
    let right = if r.open_end { r.x1 } else { r.x1 - CODE_MARGIN };
    let top = r.base - snap(r.ascent) - out;
    let bottom = r.base + snap(r.descent) + out;
    let (l, t) = (snap(left), snap(top));
    (l, t, snap(right) - l, snap(bottom) - t)
}

fn code_boxes_json(runs: &str, dpr: f64) -> String {
    let all: serde_json::Value = serde_json::from_str(runs).unwrap_or_default();
    let settled = all
        .get("settled")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true);
    let runs = all
        .get("runs")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    let num = |v: &serde_json::Value, k: &str| {
        v.get(k).and_then(serde_json::Value::as_f64).unwrap_or(0.0)
    };
    let flag = |v: &serde_json::Value, k: &str| {
        v.get(k)
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
    };
    let boxes: Vec<serde_json::Value> = runs
        .iter()
        .map(|v| {
            let r = CodeRun {
                x0: num(v, "x0"),
                x1: num(v, "x1"),
                base: num(v, "base"),
                ascent: num(v, "ascent"),
                descent: num(v, "descent"),
                open_start: flag(v, "open_start"),
                open_end: flag(v, "open_end"),
            };
            let (x, y, w, h) = code_box(&r, dpr);
            serde_json::json!({ "x": x, "y": y, "w": w, "h": h, "open_start": r.open_start, "open_end": r.open_end })
        })
        .collect();
    serde_json::json!({ "border": code_border(dpr), "boxes": boxes, "dpr": dpr, "settled": settled }).to_string()
}

/// Where Chromium draws a spelling mark (Windows: a wavy line 1 px thick at
/// the page's zoom, which includes the display scale): the underline sits
/// a gap of max(1, ceil(thickness / 2)) device pixels below the baseline,
/// and the wave's centre thickness + 1 device pixels below that (blink's
/// text_decoration_offset.cc and text_decoration_info.cc). It follows the
/// baseline alone, so a line an inline picture makes taller leaves it
/// where it is (Outlook's event body in Teams on winpc, 2026-11-24: 2.33
/// below the baseline at 150 %). `base`: the baseline below the line's
/// top; the result too, in logical pixels.
fn spelling_mark_centre(base: f64, dpr: f64) -> f64 {
    let dpr = if dpr > 0.0 { dpr } else { 1.0 };
    let thickness = dpr;
    let gap = (thickness / 2.0).ceil().max(1.0);
    base + (gap + thickness + 1.0) / dpr
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    unsafe extern "C" {
        fn ost_rich_blocks_to_html(blocks_json: *const core::ffi::c_char) -> RichOwned;
        fn ost_rich_test_apply(
            text: *const core::ffi::c_char,
            a: i32,
            b: i32,
            op: *const core::ffi::c_char,
            arg: *const core::ffi::c_char,
        ) -> RichOwned;
        fn ost_rich_test_autoformat(text: *const core::ffi::c_char, pos: i32) -> RichOwned;
    }

    /// Teams' autoformat on a document of `text` with the cursor at `pos`
    /// (see ost_rich_test_autoformat).
    fn autoformat(text: &str, pos: i32) -> serde_json::Value {
        let t = CString::new(text).unwrap();
        // SAFETY: a NUL-terminated string; the result is freed by `take`.
        let out = take(unsafe { ost_rich_test_autoformat(t.as_ptr(), pos) });
        serde_json::from_str(&out.to_string()).unwrap()
    }

    fn len16(s: &str) -> i32 {
        s.encode_utf16().count() as i32
    }

    /// (Called from exported_code_blocks: Qt's GUI parts on one thread.)
    fn markdown_autoformat() {
        // Inline marks, formatted when the closing mark is typed (Teams web
        // 2026-12-09): *bold*, _italic_, ~strike~, `code`; the next text
        // leaves the format off.
        for (text, kind) in [
            ("a *bold*", "bold"),
            ("a _it_", "italic"),
            ("a ~st~", "strike"),
            ("a `co`", "code"),
            ("*b c*", "bold"),
        ] {
            let v = autoformat(text, len16(text));
            assert_eq!(v["result"]["off"], kind, "{text}: {v}");
            assert_eq!(v["result"]["pos"], len16(text) - 2, "{text}: {v}");
            let runs = v["runs"].as_array().unwrap();
            let last = runs.last().unwrap();
            assert_eq!(last[kind], true, "{text}: {v}");
            assert_eq!(
                last["text"],
                text.trim_start_matches("a ")
                    .trim_matches(|c| "*_~`".contains(c)),
                "{text}: {v}"
            );
            // One Ctrl+Z gives the marks back.
            assert_eq!(v["undone"][0], text, "{text}: {v}");
        }
        // Not formatted: doubled marks, a space inside the marks, a mark
        // inside a word, a single-character link text.
        for text in [
            "a **bold**",
            "a __it__",
            "a ~~st~~",
            "a * b*",
            "a*b*",
            "a_b_",
            "[t](https://example.com)",
            "x [text](example.com)",
        ] {
            let v = autoformat(text, len16(text));
            assert_eq!(v["result"], serde_json::json!({}), "{text}: {v}");
        }
        // Block marks at a paragraph's start.
        for (text, field, want) in [
            ("# ", "heading", serde_json::json!(1)),
            ("## ", "heading", serde_json::json!(2)),
            ("### ", "heading", serde_json::json!(3)),
            ("##### ", "heading", serde_json::json!(3)),
            (">", "quote", serde_json::json!(true)),
            ("1. ", "list", serde_json::json!("ol")),
            ("- ", "list", serde_json::json!("ul")),
            ("* ", "list", serde_json::json!("ul")),
            ("```", "code", serde_json::json!(true)),
        ] {
            // (The test document reads a leading "```" as a code block;
            // a backslash keeps it a paragraph.)
            let doc = if text == "```" { "\\```" } else { text };
            let v = autoformat(doc, len16(text));
            assert_eq!(v["blocks"][0][field], want, "{text}: {v}");
            assert_eq!(v["blocks"][0]["text"], "", "{text}: {v}");
            assert_eq!(v["result"]["pos"], 0, "{text}: {v}");
            assert_eq!(v["undone"][0], text, "{text}: {v}");
        }
        // ``` before a paragraph's text: a code block after it, the cursor
        // in that block.
        let v = autoformat("\\```hello", 3);
        assert_eq!(v["blocks"][0]["text"], "hello", "{v}");
        assert_eq!(v["blocks"][1]["code"], true, "{v}");
        assert_eq!(v["result"]["pos"], 6, "{v}");
        // A quote that ends the box gets a paragraph after it.
        let v = autoformat(">", 1);
        assert_eq!(v["blocks"].as_array().unwrap().len(), 2, "{v}");
        assert_eq!(v["blocks"][1]["quote"], false, "{v}");
        // Not at a paragraph's start, or with other marks: nothing.
        for text in ["x # ", "1) ", "2. ", "x - "] {
            let v = autoformat(text, len16(text));
            assert_eq!(v["result"], serde_json::json!({}), "{text}: {v}");
        }
        // Nothing inside a code block.
        let v = autoformat("```a *b*", 5);
        assert_eq!(v["result"], serde_json::json!({}), "{v}");
        // [text](address): a link, the cursor after its text.
        let v = autoformat(
            "x [text](https://example.com)",
            len16("x [text](https://example.com)"),
        );
        assert_eq!(v["result"]["pos"], 6, "{v}");
        assert_eq!(v["result"]["off"], "link", "{v}");
        assert_eq!(v["blocks"][0]["text"], "x text", "{v}");
        assert_eq!(v["runs"][1]["link"], "https://example.com", "{v}");
        // The word rule: inside a word (or touching one, not at the
        // paragraph's ends) the whole space-delimited word; else none.
        assert_eq!(
            autoformat("alpha, beta", 3)["word"],
            serde_json::json!([0, 6])
        );
        assert_eq!(
            autoformat("alpha beta", 5)["word"],
            serde_json::json!([0, 5])
        );
        assert_eq!(
            autoformat("alpha beta", 6)["word"],
            serde_json::json!([6, 10])
        );
        assert_eq!(
            autoformat("alpha beta", 0)["word"],
            serde_json::json!([-1, -1])
        );
        assert_eq!(
            autoformat("alpha beta", 10)["word"],
            serde_json::json!([-1, -1])
        );
        assert_eq!(
            autoformat("alpha  beta", 6)["word"],
            serde_json::json!([-1, -1])
        );
    }

    /// richtext.cpp's formatting command on a document of `text` (see
    /// ost_rich_test_apply), then its regions read.
    fn apply(text: &str, a: i32, b: i32, op: &str, arg: &str) -> serde_json::Value {
        let (t, o, g) = (
            CString::new(text).unwrap(),
            CString::new(op).unwrap(),
            CString::new(arg).unwrap(),
        );
        // SAFETY: NUL-terminated strings; the result is freed by `take`.
        let out = take(unsafe { ost_rich_test_apply(t.as_ptr(), a, b, o.as_ptr(), g.as_ptr()) });
        serde_json::from_str(&out.to_string()).unwrap()
    }

    /// (Called from exported_code_blocks: Qt's GUI parts on one thread.)
    fn formatting_commands() {
        // A stale selection past the end (the text shrank under QML's
        // selection) formats the last paragraph, not the first.
        let v = apply("first\nsecond", 1000, 1000, "heading", "1");
        assert_eq!(v["blocks"][0]["heading"], 0, "{v}");
        assert_eq!(v["blocks"][1]["heading"], 1, "{v}");
        // Run by run: each run keeps its other formats, and an emoji's
        // surrogate pair stays whole in its run.
        let v = apply("a**b\u{1F600}c**d", 0, 6, "size", "20");
        let runs: Vec<(String, i64, bool)> = v["runs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r["text"].as_str().unwrap().to_string(),
                    r["size"].as_i64().unwrap(),
                    r["bold"].as_bool().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            runs,
            [
                ("a".to_string(), 20, false),
                ("b\u{1F600}c".to_string(), 20, true),
                ("d".to_string(), 20, false),
            ],
            "{v}"
        );
        // Part of a run: only that part changes.
        let v = apply("abcd", 1, 3, "code", "");
        assert_eq!(v["runs"][0]["text"], "a", "{v}");
        assert_eq!(v["runs"][1]["text"], "bc", "{v}");
        assert_eq!(v["runs"][1]["code"], true, "{v}");
        assert_eq!(v["runs"][2]["code"], false, "{v}");
        // Clear all formatting over two paragraphs.
        let v = apply("**ab**\n**cd**", 0, 5, "clear", "");
        assert!(
            v["runs"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["bold"] == false),
            "{v}"
        );
        // Reading the regions finds an auto-detected code block's language
        // and gives it to every line, in the same undo step as the edit
        // before it (not one more step per line).
        let v = apply(
            "```fn main() { let mut total = 0; println!(\"{}\", total); }\n```impl Drop for Thing { fn drop(&mut self) {} }",
            0,
            2,
            "bold",
            "",
        );
        let lang = v["blocks"][0]["lang"].as_str().unwrap().to_string();
        assert_ne!(lang, "plaintext", "{v}");
        assert_eq!(v["blocks"][1]["lang"], lang.as_str(), "{v}");
        // One undo takes back the bold and the language on both lines.
        for line in v["undone"].as_array().unwrap() {
            assert_eq!(line["lang"], "plaintext", "{v}");
            assert_eq!(line["bold"], false, "{v}");
        }
    }

    /// compose_blocks' JSON through richtext.cpp's importer and exporter.
    fn blocks_to_html(json: &str) -> String {
        let c = CString::new(json).unwrap();
        // SAFETY: a NUL-terminated string; the result is freed by `take`.
        take(unsafe { ost_rich_blocks_to_html(c.as_ptr()) }).to_string()
    }

    #[test]
    fn exported_code_blocks() {
        // One test (one thread) for everything needing Qt's GUI parts.
        formatting_commands();
        markdown_autoformat();
        // A code block right before a table: the table follows the code
        // (its first cell isn't also sent as a paragraph).
        let html = blocks_to_html(
            r#"[{"kind":"code","lang":"rust","text":"let a = 1;"},
                {"kind":"table","rows":[[[{"kind":"p","html":"FirstCell"}],[{"kind":"p","html":"SecondCell"}]]]}]"#,
        );
        assert!(html.contains(r#"<pre class="language-rust""#), "{html}");
        assert_eq!(html.matches("FirstCell").count(), 1, "{html}");
        assert_eq!(html.matches("SecondCell").count(), 1, "{html}");
        let (pre, table) = (html.find("<pre").unwrap(), html.find("<table").unwrap());
        assert!(pre < table, "{html}");
        // A paragraph after a code block still follows it once.
        let html = blocks_to_html(
            r#"[{"kind":"code","lang":"cpp","text":"int a;"},{"kind":"p","html":"After"}]"#,
        );
        assert_eq!(html.matches("After").count(), 1, "{html}");
        assert!(
            html.find("</pre>").unwrap() < html.find("After").unwrap(),
            "{html}"
        );
        // A language that isn't a language name (an imported message's
        // class attribute) goes out as plain text, never into the markup.
        let html =
            blocks_to_html(r#"[{"kind":"code","lang":"x\" onmouseover=\"alert(1)","text":"a"}]"#);
        assert!(html.contains(r#"class="language-plaintext""#), "{html}");
        assert!(!html.contains("onmouseover"), "{html}");
        // Text, a link's address and code go out with & < > " as entities
        // (richtext.cpp's `escaped`, the rule theme.esc follows): nothing
        // typed becomes markup or ends an attribute.
        let html = blocks_to_html(
            r#"[{"kind":"p","html":"a &amp; b &lt;i&gt; &quot;q&quot; <a href=\"https://x.test/?a=1&amp;b=&quot;2&quot;\">l&lt;</a>"},
                {"kind":"code","lang":"cpp","text":"if (a < b && c > \"d\") {}"}]"#,
        );
        assert!(
            html.contains("a &amp; b &lt;i&gt; &quot;q&quot; "),
            "{html}"
        );
        assert!(
            html.contains(r#"<a href="https://x.test/?a=1&amp;b=&quot;2&quot;">l&lt;</a>"#),
            "{html}"
        );
        assert!(
            html.contains("if (a &lt; b &amp;&amp; c &gt; &quot;d&quot;) {}"),
            "{html}"
        );
        assert!(!html.contains("<i>"), "{html}");
        // A message back in its box (a failed send, TASK-1014): its export
        // read by the importer and exported again is the same message, its
        // inline code, quote and code block too.
        let sent = blocks_to_html(&format!(
            r#"[{{"kind":"p","html":"run <span style=\"font-family:'{mark}'\">ls -l</span> first"}},
                {{"kind":"p","quote":true,"html":"the quoted words"}},
                {{"kind":"code","lang":"rust","text":"let a = 1;"}},
                {{"kind":"p","html":"after"}}]"#,
            mark = teams_cli::api::compose_blocks::INLINE_CODE_MARK
        ));
        assert!(sent.contains("<code>ls -l</code>"), "{sent}");
        assert!(sent.contains("<blockquote>"), "{sent}");
        assert!(sent.contains(r#"<pre class="language-rust""#), "{sent}");
        let again = blocks_to_html(&teams_cli::api::compose_blocks::compose_blocks_json(&sent));
        // (Each export names its code block anew.)
        let unnamed = |h: &str| {
            let mut out = String::new();
            for (i, part) in h.split("codeBlockEditor-").enumerate() {
                if i > 0 {
                    out.push_str("codeBlockEditor-");
                    out.push_str(
                        part.trim_start_matches(|c: char| c.is_ascii_hexdigit() || c == '-'),
                    );
                } else {
                    out.push_str(part);
                }
            }
            out
        };
        assert_eq!(unnamed(&again), unnamed(&sent));
        assert_eq!(again.matches("codeBlockEditor-").count(), 2, "{again}");
        for lang in ["csharp", "objective-c", "c++", "f#", "plaintext"] {
            let html = blocks_to_html(&format!(
                r#"[{{"kind":"code","lang":"{lang}","text":"a"}}]"#
            ));
            assert!(
                html.contains(&format!(r#"class="language-{lang}""#)),
                "{html}"
            );
        }
    }

    #[test]
    fn spelling_mark_sits_below_the_baseline_as_chromium_draws_it() {
        // Outlook's body at 150 %: the baseline 15.33 below the line's
        // top, the wave's centre at 17.67 (its rows 16.0 to 19.33).
        assert!(close(spelling_mark_centre(15.333, 1.5), 17.667));
        assert!(close(spelling_mark_centre(15.0, 1.0), 18.0));
        assert!(close(spelling_mark_centre(15.0, 2.0), 17.0));
        assert!(close(spelling_mark_centre(15.0, 3.0), 17.0));
        assert!(close(spelling_mark_centre(15.0, 0.0), 18.0));
    }

    fn run(x0: f64, x1: f64, open_start: bool, open_end: bool) -> CodeRun {
        CodeRun {
            x0,
            x1,
            base: 16.0,
            ascent: 12.99,
            descent: 3.28,
            open_start,
            open_end,
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn border_is_whole_device_pixels() {
        assert!(close(code_border(1.0), 1.0));
        assert!(close(code_border(1.5), 2.0 / 3.0));
        assert!(close(code_border(2.0), 0.5));
        assert!(close(code_border(3.0), 2.0 / 3.0));
    }

    #[test]
    fn box_as_teams_draws_it_at_150_percent() {
        // winpc (DPR 1.5): text after "ab " ending at 19.198 starts at
        // 25.865, the box at 21.198 (margin 2); it is 25.333 tall from
        // 1.333 above the line, around a 16 px content area.
        let room = code_room(code_border(1.5));
        assert!(close(room, 6.667));
        let glyphs = 24.5;
        let r = CodeRun {
            x0: 19.198 + room,
            x1: 19.198 + room + glyphs + room,
            base: 16.0,
            ascent: 12.667,
            descent: 3.333,
            open_start: false,
            open_end: false,
        };
        let (x, y, w, h) = code_box(&r, 1.5);
        assert!(close(x, 21.333), "{x}"); // 21.198 on device pixels
        assert!(close(y, -1.333), "{y}");
        assert!(close(h, 25.333), "{h}");
        // 33.833 in Chromium; on device pixels, within one of it.
        assert!(
            (w - (glyphs + 2.0 * (4.0 + 0.667))).abs() <= 2.0 / 3.0,
            "{w}"
        );
    }

    #[test]
    fn box_at_100_percent() {
        let (x, y, w, h) = code_box(&run(7.0, 50.0, false, false), 1.0);
        // 4 padding + 1 border out from the glyphs; the margin outside.
        assert_eq!((x, y), (2.0, 16.0 - 13.0 - 5.0));
        assert_eq!(w, 48.0 - 2.0);
        assert_eq!(h, 13.0 + 3.0 + 10.0);
    }

    #[test]
    fn wrapped_run_is_open_where_it_breaks() {
        let (x, _, w, _) = code_box(&run(100.0, 180.0, false, true), 1.0);
        assert_eq!((x, x + w), (95.0, 180.0));
        let (x, _, w, _) = code_box(&run(0.0, 60.0, true, false), 1.0);
        assert_eq!((x, x + w), (0.0, 58.0));
    }

    #[test]
    fn json_round_trip() {
        let out = code_boxes_json(
            r#"{"settled":false,"runs":[{"x0":7,"x1":50,"base":16,"ascent":12.99,"descent":3.28,"open_start":false,"open_end":true}]}"#,
            1.0,
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["border"], 1.0);
        assert_eq!(v["boxes"][0]["x"], 2.0);
        assert_eq!(v["boxes"][0]["w"], 48.0);
        assert_eq!(v["boxes"][0]["open_end"], true);
        assert_eq!(v["settled"], false);
        assert_eq!(
            code_boxes_json("garbage", 1.0),
            r#"{"border":1.0,"boxes":[],"dpr":1.0,"settled":true}"#
        );
    }
}
