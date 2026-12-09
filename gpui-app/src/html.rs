//! Teams message HTML (the engine's sanitised subset) → GPUI elements.
//!
//! The HTML is parsed once with html5ever into a small block model
//! (`Block`/`Inline`) which is cached by the hash of the HTML; `render`
//! builds elements from the model on every repaint, which is cheap. The
//! model also gives `plain_text` for previews and notifications.

#![allow(dead_code)] // the public API is consumed by the views as they land

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::{Rc, Weak};

use gpui_kit::*;
use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::tree_builder::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::{Attribute, ExpandedName, QualName, local_name, ns, parse_fragment};

use gpui_kit::base::SelectableText;

use crate::theme::{self, c};

// ---------------------------------------------------------------------------
// The block model

/// A run of text with one style.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Inline {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub code: bool,
    /// A link target (http, https or mailto only).
    pub href: Option<String>,
    /// An @mention; `Some(true)` when it mentions you.
    pub mention: Option<bool>,
    /// An inline emoji (Teams' `<emoji>` / `<img itemtype=…/Emoji>`): its
    /// emoticon key; `text` is the Unicode alt text.
    pub emoji: Option<String>,
}

impl Inline {
    fn same_style(&self, o: &Inline) -> bool {
        self.bold == o.bold
            && self.italic == o.italic
            && self.underline == o.underline
            && self.strike == o.strike
            && self.code == o.code
            && self.href == o.href
            && self.mention == o.mention
            && self.emoji.is_none()
            && o.emoji.is_none()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableCell {
    pub header: bool,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Paragraph(Vec<Inline>),
    Heading { level: u8, runs: Vec<Inline> },
    /// `lang` is as in `class="language-…"`, empty when absent.
    Code { lang: String, text: String },
    Quote(Vec<Block>),
    List { ordered: bool, start: u32, items: Vec<Vec<Block>> },
    Rule,
    Table { rows: Vec<Vec<TableCell>> },
}

// ---------------------------------------------------------------------------
// Parsing: html5ever into a tiny DOM, then the DOM into blocks

/// More than this is cut off (Teams' messages are far smaller).
const MAX_HTML: usize = 256 * 1024;
/// Deeper nesting is flattened to its text.
const MAX_DEPTH: usize = 40;

#[derive(PartialEq, Clone, Copy)]
enum Kind {
    Document,
    Element,
    Text,
    Other,
}

struct Node {
    kind: Kind,
    name: QualName,
    attrs: RefCell<Vec<Attribute>>,
    text: RefCell<String>,
    children: RefCell<Vec<Rc<Node>>>,
    parent: RefCell<Weak<Node>>,
}

impl Node {
    fn new(kind: Kind, name: QualName) -> Rc<Node> {
        Rc::new(Node {
            kind,
            name,
            attrs: RefCell::new(Vec::new()),
            text: RefCell::new(String::new()),
            children: RefCell::new(Vec::new()),
            parent: RefCell::new(Weak::new()),
        })
    }

    fn tag(&self) -> &str {
        if self.kind == Kind::Element { &self.name.local } else { "" }
    }

    fn attr(&self, name: &str) -> Option<String> {
        self.attrs
            .borrow()
            .iter()
            .find(|a| &*a.name.local == name)
            .map(|a| a.value.to_string())
    }
}

impl Drop for Node {
    // Iterative, so a deeply nested document can't overflow the stack.
    fn drop(&mut self) {
        let mut stack = std::mem::take(self.children.get_mut());
        while let Some(n) = stack.pop() {
            if let Ok(mut n) = Rc::try_unwrap(n) {
                stack.append(n.children.get_mut());
            }
        }
    }
}

fn dummy_name() -> QualName {
    QualName::new(None, ns!(html), local_name!("div"))
}

struct Dom {
    doc: Rc<Node>,
}

impl Dom {
    fn append_child(parent: &Rc<Node>, child: NodeOrText<Rc<Node>>) {
        match child {
            NodeOrText::AppendNode(n) => {
                *n.parent.borrow_mut() = Rc::downgrade(parent);
                parent.children.borrow_mut().push(n);
            }
            NodeOrText::AppendText(t) => {
                let mut kids = parent.children.borrow_mut();
                if let Some(last) = kids.last()
                    && last.kind == Kind::Text
                {
                    last.text.borrow_mut().push_str(&t);
                    return;
                }
                let n = Node::new(Kind::Text, dummy_name());
                n.text.borrow_mut().push_str(&t);
                *n.parent.borrow_mut() = Rc::downgrade(parent);
                kids.push(n);
            }
        }
    }
}

impl TreeSink for Dom {
    type Handle = Rc<Node>;
    type Output = Rc<Node>;
    type ElemName<'a> = ExpandedName<'a>;

    fn finish(self) -> Rc<Node> {
        self.doc
    }
    fn parse_error(&self, _msg: std::borrow::Cow<'static, str>) {}
    fn get_document(&self) -> Rc<Node> {
        self.doc.clone()
    }
    fn elem_name<'a>(&'a self, target: &'a Rc<Node>) -> ExpandedName<'a> {
        target.name.expanded()
    }
    fn create_element(&self, name: QualName, attrs: Vec<Attribute>, _flags: ElementFlags) -> Rc<Node> {
        let n = Node::new(Kind::Element, name);
        *n.attrs.borrow_mut() = attrs;
        n
    }
    fn create_comment(&self, _text: StrTendril) -> Rc<Node> {
        Node::new(Kind::Other, dummy_name())
    }
    fn create_pi(&self, _target: StrTendril, _data: StrTendril) -> Rc<Node> {
        Node::new(Kind::Other, dummy_name())
    }
    fn append(&self, parent: &Rc<Node>, child: NodeOrText<Rc<Node>>) {
        Dom::append_child(parent, child);
    }
    fn append_based_on_parent_node(
        &self,
        element: &Rc<Node>,
        prev_element: &Rc<Node>,
        child: NodeOrText<Rc<Node>>,
    ) {
        if element.parent.borrow().upgrade().is_some() {
            self.append_before_sibling(element, child);
        } else {
            Dom::append_child(prev_element, child);
        }
    }
    fn append_doctype_to_document(&self, _name: StrTendril, _public: StrTendril, _system: StrTendril) {}
    fn get_template_contents(&self, target: &Rc<Node>) -> Rc<Node> {
        target.clone()
    }
    fn same_node(&self, x: &Rc<Node>, y: &Rc<Node>) -> bool {
        Rc::ptr_eq(x, y)
    }
    fn set_quirks_mode(&self, _mode: QuirksMode) {}
    fn append_before_sibling(&self, sibling: &Rc<Node>, new_node: NodeOrText<Rc<Node>>) {
        let Some(parent) = sibling.parent.borrow().upgrade() else {
            return;
        };
        let mut kids = parent.children.borrow_mut();
        let Some(at) = kids.iter().position(|k| Rc::ptr_eq(k, sibling)) else {
            return;
        };
        match new_node {
            NodeOrText::AppendNode(n) => {
                *n.parent.borrow_mut() = Rc::downgrade(&parent);
                kids.insert(at, n);
            }
            NodeOrText::AppendText(t) => {
                if at > 0 && kids[at - 1].kind == Kind::Text {
                    kids[at - 1].text.borrow_mut().push_str(&t);
                    return;
                }
                let n = Node::new(Kind::Text, dummy_name());
                n.text.borrow_mut().push_str(&t);
                *n.parent.borrow_mut() = Rc::downgrade(&parent);
                kids.insert(at, n);
            }
        }
    }
    fn add_attrs_if_missing(&self, target: &Rc<Node>, attrs: Vec<Attribute>) {
        let mut have = target.attrs.borrow_mut();
        for a in attrs {
            if !have.iter().any(|h| h.name == a.name) {
                have.push(a);
            }
        }
    }
    fn remove_from_parent(&self, target: &Rc<Node>) {
        let parent = target.parent.borrow_mut().upgrade();
        if let Some(p) = parent {
            p.children.borrow_mut().retain(|k| !Rc::ptr_eq(k, target));
        }
        *target.parent.borrow_mut() = Weak::new();
    }
    fn reparent_children(&self, node: &Rc<Node>, new_parent: &Rc<Node>) {
        let moved: Vec<_> = node.children.borrow_mut().drain(..).collect();
        for k in moved {
            *k.parent.borrow_mut() = Rc::downgrade(new_parent);
            new_parent.children.borrow_mut().push(k);
        }
    }
}

fn parse_dom(html: &str) -> Vec<Rc<Node>> {
    let mut html = html;
    if html.len() > MAX_HTML {
        let mut end = MAX_HTML;
        while !html.is_char_boundary(end) {
            end -= 1;
        }
        html = &html[..end];
    }
    let sink = Dom { doc: Node::new(Kind::Document, dummy_name()) };
    let ctx = QualName::new(None, ns!(html), local_name!("body"));
    let doc = parse_fragment(sink, Default::default(), ctx, Vec::new(), false)
        .one(StrTendril::from_slice(html));
    // The fragment sits in one `html` element under the document.
    let top = doc.children.borrow().clone();
    if top.len() == 1 && top[0].tag() == "html" {
        let kids = top[0].children.borrow().clone();
        return kids;
    }
    top
}

/// Only these schemes are links.
fn safe_href(h: &str) -> bool {
    let l = h.trim().to_ascii_lowercase();
    l.starts_with("http://") || l.starts_with("https://") || l.starts_with("mailto:")
}

fn is_ws(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c')
}

/// Where blocks and inline runs are collected while walking.
#[derive(Default)]
struct Builder {
    blocks: Vec<Block>,
    cur: Vec<Inline>,
}

impl Builder {
    fn push_inline(&mut self, text: &str, style: &Inline) {
        if text.is_empty() {
            return;
        }
        match self.cur.last_mut() {
            Some(l) if l.same_style(style) => l.text.push_str(text),
            _ => {
                let mut i = style.clone();
                i.text = text.to_string();
                self.cur.push(i);
            }
        }
    }

    /// An emoji with its alt text (a run of its own: never merged).
    fn emoji(&mut self, key: String, alt: &str, style: &Inline) {
        let mut i = style.clone();
        i.text = if alt.is_empty() { format!(":{key}:") } else { alt.to_string() };
        i.emoji = Some(key);
        self.cur.push(i);
    }

    fn last_char(&self) -> Option<char> {
        self.cur.iter().rev().find_map(|i| i.text.chars().next_back())
    }

    /// Text as HTML shows it: runs of white space become one space, and
    /// none leads a line.
    fn text(&mut self, raw: &str, style: &Inline) {
        let mut s = String::with_capacity(raw.len());
        let mut prev_space = matches!(self.last_char(), None | Some(' ') | Some('\n'));
        for ch in raw.chars() {
            if is_ws(ch) {
                if !prev_space {
                    s.push(' ');
                }
                prev_space = true;
            } else {
                s.push(ch);
                prev_space = false;
            }
        }
        self.push_inline(&s, style);
    }

    fn line_break(&mut self, style: &Inline) {
        // No space before a break.
        if let Some(l) = self.cur.last_mut()
            && l.text.ends_with(' ')
        {
            l.text.pop();
        }
        self.push_inline("\n", style);
    }

    /// Ends the current paragraph (dropped when it holds nothing visible).
    fn flush(&mut self) {
        let mut runs = std::mem::take(&mut self.cur);
        trim_runs(&mut runs);
        if !runs.is_empty() {
            self.blocks.push(Block::Paragraph(runs));
        }
    }

    fn finish(mut self) -> Vec<Block> {
        self.flush();
        self.blocks
    }
}

/// Trims white space (and no-break spaces) off both ends of a run list.
fn trim_runs(runs: &mut Vec<Inline>) {
    while let Some(f) = runs.first_mut() {
        let t = f.text.trim_start();
        if t.len() != f.text.len() {
            f.text = t.to_string();
        }
        if f.text.is_empty() {
            runs.remove(0);
        } else {
            break;
        }
    }
    while let Some(l) = runs.last_mut() {
        let t = l.text.trim_end();
        if t.len() != l.text.len() {
            l.text = t.to_string();
        }
        if l.text.is_empty() {
            runs.pop();
        } else {
            break;
        }
    }
}

/// All the text under a node, iteratively (`br` as newline).
fn flat_text(node: &Rc<Node>, out: &mut String) {
    let mut stack = vec![node.clone()];
    while let Some(n) = stack.pop() {
        match n.kind {
            Kind::Text => out.push_str(&n.text.borrow()),
            Kind::Element => match n.tag() {
                "br" => out.push('\n'),
                "script" | "style" | "head" | "title" => {}
                _ => stack.extend(n.children.borrow().iter().rev().cloned()),
            },
            Kind::Document => stack.extend(n.children.borrow().iter().rev().cloned()),
            Kind::Other => {}
        }
    }
}

const BLOCKISH: &[&str] = &[
    "p", "div", "section", "article", "header", "footer", "main", "nav", "aside", "figure",
    "figcaption", "details", "summary", "address", "form", "fieldset", "li", "dd", "dt", "dl",
    "center",
];

fn walk_children(node: &Rc<Node>, b: &mut Builder, style: &Inline, depth: usize) {
    let kids = node.children.borrow().clone();
    for k in &kids {
        walk(k, b, style, depth);
    }
}

fn blocks_of(node: &Rc<Node>, style: &Inline, depth: usize) -> Vec<Block> {
    let mut b = Builder::default();
    walk_children(node, &mut b, style, depth + 1);
    b.finish()
}

fn walk(node: &Rc<Node>, b: &mut Builder, style: &Inline, depth: usize) {
    match node.kind {
        Kind::Text => {
            let t = node.text.borrow();
            b.text(&t, style);
        }
        Kind::Document => walk_children(node, b, style, depth),
        Kind::Other => {}
        Kind::Element => {
            if depth > MAX_DEPTH {
                let mut t = String::new();
                flat_text(node, &mut t);
                b.text(&t, style);
                return;
            }
            walk_element(node, b, style, depth);
        }
    }
}

fn walk_element(node: &Rc<Node>, b: &mut Builder, style: &Inline, depth: usize) {
    let tag = node.tag();
    let inline_with = |b: &mut Builder, st: Inline| walk_children(node, b, &st, depth + 1);
    match tag {
        "script" | "style" | "head" | "title" | "template" | "noscript" => {}
        "br" => b.line_break(style),
        "hr" => {
            b.flush();
            b.blocks.push(Block::Rule);
        }
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            b.flush();
            let mut sub = Builder::default();
            walk_children(node, &mut sub, style, depth + 1);
            let mut runs = std::mem::take(&mut sub.cur);
            // Anything block-level inside is kept as paragraphs before.
            b.blocks.append(&mut sub.blocks);
            trim_runs(&mut runs);
            if !runs.is_empty() {
                let level = tag.as_bytes()[1] - b'0';
                b.blocks.push(Block::Heading { level: level.min(3), runs });
            }
        }
        "blockquote" => {
            b.flush();
            let inner = blocks_of(node, style, depth);
            if !inner.is_empty() {
                b.blocks.push(Block::Quote(inner));
            }
        }
        "ul" | "ol" => {
            b.flush();
            let kids = node.children.borrow().clone();
            let mut items: Vec<Vec<Block>> = Vec::new();
            for k in &kids {
                let item = if k.tag() == "li" {
                    blocks_of(k, style, depth)
                } else {
                    // Stray content in a list still shows, as an item.
                    let mut sb = Builder::default();
                    walk(k, &mut sb, style, depth + 1);
                    sb.finish()
                };
                if !item.is_empty() {
                    items.push(item);
                }
            }
            if !items.is_empty() {
                let start = node.attr("start").and_then(|s| s.trim().parse().ok()).unwrap_or(1);
                b.blocks.push(Block::List { ordered: tag == "ol", start, items });
            }
        }
        "pre" => {
            b.flush();
            let mut text = String::new();
            flat_text(node, &mut text);
            if text.ends_with('\n') {
                text.pop();
            }
            let lang = pre_lang(node);
            b.blocks.push(Block::Code { lang, text });
        }
        "table" => {
            b.flush();
            let mut rows = Vec::new();
            collect_rows(node, style, depth, &mut rows);
            if !rows.is_empty() {
                b.blocks.push(Block::Table { rows });
            }
        }
        "a" => {
            let mut st = style.clone();
            if let Some(h) = node.attr("href").filter(|h| safe_href(h)) {
                st.href = Some(h.trim().to_string());
            }
            inline_with(b, st);
        }
        "b" | "strong" => inline_with(b, Inline { bold: true, ..style.clone() }),
        "i" | "em" | "cite" | "var" | "dfn" => inline_with(b, Inline { italic: true, ..style.clone() }),
        "u" | "ins" => inline_with(b, Inline { underline: true, ..style.clone() }),
        "s" | "strike" | "del" => inline_with(b, Inline { strike: true, ..style.clone() }),
        "code" | "tt" | "kbd" | "samp" => inline_with(b, Inline { code: true, ..style.clone() }),
        "span" => {
            let class = node.attr("class").unwrap_or_default();
            let itemtype = node.attr("itemtype").unwrap_or_default();
            let mut st = style.clone();
            if class.split_whitespace().any(|c| c == "mention-me") {
                st.mention = Some(true);
            } else if class.split_whitespace().any(|c| c == "mention")
                || itemtype.ends_with("schema.skype.com/Mention")
            {
                st.mention = Some(false);
            }
            inline_with(b, st);
        }
        "emoji" => {
            let alt = node.attr("alt").unwrap_or_default();
            match node.attr("id").or_else(|| node.attr("itemid")).filter(|k| !k.trim().is_empty()) {
                Some(key) => b.emoji(key.trim().to_string(), &alt, style),
                None => b.text(&alt, style),
            }
        }
        "img" => {
            let alt = node.attr("alt");
            let is_emoji = node.attr("itemtype").is_some_and(|t| t.ends_with("schema.skype.com/Emoji"));
            match node.attr("itemid").filter(|k| is_emoji && !k.trim().is_empty()) {
                Some(key) => b.emoji(key.trim().to_string(), alt.as_deref().unwrap_or(""), style),
                None => {
                    if let Some(alt) = alt {
                        b.text(&alt, style);
                    }
                }
            }
        }
        t if BLOCKISH.contains(&t) => {
            b.flush();
            walk_children(node, b, style, depth + 1);
            b.flush();
        }
        // Unknown tags (and tbody, td... outside a table): their content.
        _ => inline_with(b, style.clone()),
    }
}

/// A code block's language from `class="language-…"` on the `pre` or its `code`.
fn pre_lang(pre: &Rc<Node>) -> String {
    let from = |n: &Rc<Node>| {
        n.attr("class").and_then(|c| {
            c.split_whitespace()
                .find_map(|w| w.strip_prefix("language-").map(str::to_string))
        })
    };
    let lang = from(pre).or_else(|| {
        pre.children
            .borrow()
            .iter()
            .filter(|k| k.tag() == "code")
            .find_map(from)
    });
    lang.filter(|l| l.len() <= 40 && l.chars().all(|c| c.is_ascii_alphanumeric() || "+#-._".contains(c)))
        .unwrap_or_default()
}

fn collect_rows(node: &Rc<Node>, style: &Inline, depth: usize, rows: &mut Vec<Vec<TableCell>>) {
    let kids = node.children.borrow().clone();
    for k in &kids {
        match k.tag() {
            "tr" => {
                let mut cells = Vec::new();
                for c in k.children.borrow().iter() {
                    if matches!(c.tag(), "td" | "th") {
                        cells.push(TableCell {
                            header: c.tag() == "th",
                            blocks: blocks_of(c, style, depth),
                        });
                    }
                }
                if !cells.is_empty() {
                    rows.push(cells);
                }
            }
            "tbody" | "thead" | "tfoot" if depth < MAX_DEPTH => collect_rows(k, style, depth + 1, rows),
            _ => {}
        }
    }
}

/// Parses message HTML into blocks (uncached).
pub fn parse(html: &str) -> Vec<Block> {
    let nodes = parse_dom(html);
    let mut b = Builder::default();
    let style = Inline::default();
    for n in &nodes {
        walk(n, &mut b, &style, 0);
    }
    b.finish()
}

thread_local! {
    static CACHE: RefCell<HashMap<(u64, usize), Rc<Vec<Block>>>> = RefCell::new(HashMap::new());
    static NEXT_ID: Cell<usize> = const { Cell::new(0) };
}

const CACHE_MAX: usize = 2048;

fn key_of(html: &str) -> (u64, usize) {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    html.hash(&mut h);
    (h.finish(), html.len())
}

/// The block model of `html`, parsed once and cached (bounded).
pub fn model(html: &str) -> Rc<Vec<Block>> {
    let key = key_of(html);
    if let Some(m) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return m;
    }
    let m = Rc::new(parse(html));
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= CACHE_MAX {
            c.clear();
        }
        c.insert(key, m.clone());
    });
    m
}

// ---------------------------------------------------------------------------
// Plain text

/// The message as readable plain text (for previews and notifications).
/// Blocks are separated by newlines; list items get "•" or numbers.
pub fn plain_text(html: &str) -> String {
    let blocks = model(html);
    let mut out = String::new();
    plain_blocks(&blocks, &mut out, "");
    out.trim().to_string()
}

fn runs_text(runs: &[Inline]) -> String {
    runs.iter().map(|r| r.text.as_str()).collect()
}

fn plain_blocks(blocks: &[Block], out: &mut String, indent: &str) {
    for b in blocks {
        let start_line = |out: &mut String| {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(indent);
        };
        match b {
            Block::Paragraph(r) | Block::Heading { runs: r, .. } => {
                start_line(out);
                out.push_str(&runs_text(r).replace('\n', &format!("\n{indent}")));
            }
            Block::Code { text, .. } => {
                start_line(out);
                out.push_str(&text.replace('\n', &format!("\n{indent}")));
            }
            Block::Quote(inner) => plain_blocks(inner, out, indent),
            Block::List { ordered, start, items } => {
                for (i, item) in items.iter().enumerate() {
                    start_line(out);
                    if *ordered {
                        out.push_str(&format!("{}. ", *start as usize + i));
                    } else {
                        out.push_str("• ");
                    }
                    let mut inner = String::new();
                    plain_blocks(item, &mut inner, "  ");
                    out.push_str(inner.trim_start());
                }
            }
            Block::Rule => {}
            Block::Table { rows } => {
                for row in rows {
                    start_line(out);
                    let cells: Vec<String> = row
                        .iter()
                        .map(|c| {
                            let mut s = String::new();
                            plain_blocks(&c.blocks, &mut s, "");
                            s.trim().replace('\n', " ")
                        })
                        .collect();
                    out.push_str(&cells.join(" | "));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Rendering

/// Renders a message body. Links open in the browser. The model is cached,
/// so this is cheap to call on every repaint.
pub fn render(html: &str, cx: &mut App) -> AnyElement {
    let key = key_of(html);
    let blocks = model(html);
    let mut ids = Ids { base: key.0 as usize, n: 0 };
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .w_full()
        .min_w_0()
        .children(blocks.iter().map(|b| block(b, &mut ids, cx)).collect::<Vec<_>>())
        .into_any_element()
}

struct Ids {
    base: usize,
    n: usize,
}

impl Ids {
    fn next(&mut self) -> ElementId {
        self.n += 1;
        ElementId::from((SharedString::from("html-text"), self.base.wrapping_add(self.n)))
    }
}

fn block(b: &Block, ids: &mut Ids, cx: &mut App) -> AnyElement {
    match b {
        Block::Paragraph(runs) => text(runs, ids, cx),
        Block::Heading { level, runs } => {
            let size = match level {
                1 => 16.,
                2 => 14.,
                _ => 13.,
            };
            div()
                .w_full()
                .text_size(px(size))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text(runs, ids, cx))
                .into_any_element()
        }
        Block::Code { text: code, .. } => div()
            .w_full()
            .min_w_0()
            .bg(c::surface())
            .border_1()
            .border_color(c::border())
            .rounded(px(5.))
            .px(px(10.))
            .py(px(8.))
            .font_family(theme::MONO)
            .text_size(px(12.))
            .child(SelectableText::new(ids.next(), code.clone()))
            .into_any_element(),
        Block::Quote(inner) => div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .w_full()
            .min_w_0()
            .border_l_2()
            .border_color(c::border_strong())
            .pl(px(10.))
            .text_color(c::text_muted())
            .children(inner.iter().map(|x| block(x, ids, cx)).collect::<Vec<_>>())
            .into_any_element(),
        Block::List { ordered, start, items } => div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .w_full()
            .min_w_0()
            .children(
                items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| {
                        let marker = if *ordered {
                            format!("{}.", *start as usize + i)
                        } else {
                            "•".to_string()
                        };
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.))
                            .w_full()
                            .min_w_0()
                            .child(
                                div()
                                    .flex_none()
                                    .w(px(20.))
                                    .flex()
                                    .justify_end()
                                    .text_color(c::text_muted())
                                    .child(marker),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .flex_1()
                                    .min_w_0()
                                    .children(item.iter().map(|x| block(x, ids, cx)).collect::<Vec<_>>()),
                            )
                    })
                    .collect::<Vec<_>>(),
            )
            .into_any_element(),
        Block::Rule => div().w_full().h(px(1.)).my(px(4.)).bg(c::border()).into_any_element(),
        Block::Table { rows } => {
            let last_row = rows.len().saturating_sub(1);
            div()
                .flex()
                .flex_col()
                .border_1()
                .border_color(c::border())
                .rounded(px(4.))
                .max_w_full()
                .children(
                    rows.iter()
                        .enumerate()
                        .map(|(ri, row)| {
                            let last_cell = row.len().saturating_sub(1);
                            let mut r = div().flex().flex_row();
                            if ri != last_row {
                                r = r.border_b_1().border_color(c::border());
                            }
                            r.children(
                                row.iter()
                                    .enumerate()
                                    .map(|(ci, cell)| {
                                        let mut d = div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .flex_1()
                                            .min_w_0()
                                            .px(px(8.))
                                            .py(px(4.));
                                        if cell.header {
                                            d = d.bg(c::surface()).font_weight(FontWeight::SEMIBOLD);
                                        }
                                        if ci != last_cell {
                                            d = d.border_r_1().border_color(c::border());
                                        }
                                        d.children(
                                            cell.blocks.iter().map(|x| block(x, ids, cx)).collect::<Vec<_>>(),
                                        )
                                    })
                                    .collect::<Vec<_>>(),
                            )
                        })
                        .collect::<Vec<_>>(),
                )
                .into_any_element()
        }
    }
}

/// A paragraph of runs. With inline emoji it is a wrapping row of words
/// and pictures; otherwise one text element.
fn text(runs: &[Inline], ids: &mut Ids, cx: &mut App) -> AnyElement {
    if runs.iter().any(|r| r.emoji.is_some()) {
        return flow(runs, ids, cx);
    }
    flat(runs, ids)
}

/// Words and emoji pictures in a wrapping row. A paragraph of nothing but
/// emoji draws them large, as Teams does.
fn flow(runs: &[Inline], ids: &mut Ids, cx: &mut App) -> AnyElement {
    let only_emoji = runs.iter().all(|r| r.emoji.is_some() || r.text.trim().is_empty());
    let size = if only_emoji { 32. } else { 20. };
    let mut row = div().flex().flex_row().flex_wrap().items_center().gap_x(px(0.)).w_full().min_w_0();
    let space = || div().flex_none().w(px(4.));
    for r in runs {
        if let Some(key) = &r.emoji {
            row = row.child(div().flex_none().mx(px(1.)).child(crate::ui::emoji::image_with(key, Some(&r.text), size, cx)));
            continue;
        }
        for (li, line) in r.text.split('\n').enumerate() {
            if li > 0 {
                row = row.child(div().w_full().h(px(0.)));
            }
            if line.starts_with(' ') {
                row = row.child(space());
            }
            for word in line.split(' ').filter(|w| !w.is_empty()) {
                let run = Inline { text: word.to_string(), ..r.clone() };
                row = row.child(div().flex_none().child(flat(std::slice::from_ref(&run), ids)));
                row = row.child(space());
            }
        }
    }
    row.into_any_element()
}

/// A paragraph of runs: one `StyledText`, clickable where it has links and
/// selectable with the mouse where it has neither links nor code.
fn flat(runs: &[Inline], ids: &mut Ids) -> AnyElement {
    let mut s = String::new();
    let mut highlights: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
    let mut fonts: Vec<(std::ops::Range<usize>, SharedString)> = Vec::new();
    let mut link_ranges = Vec::new();
    let mut hrefs: Vec<String> = Vec::new();
    for r in runs {
        if r.text.is_empty() {
            continue;
        }
        let range = s.len()..s.len() + r.text.len();
        s.push_str(&r.text);
        let mut h = HighlightStyle::default();
        let mut styled = false;
        if r.bold || r.mention.is_some() {
            h.font_weight = Some(FontWeight::SEMIBOLD);
            styled = true;
        }
        if r.italic {
            h.font_style = Some(FontStyle::Italic);
            styled = true;
        }
        if r.underline {
            h.underline = Some(UnderlineStyle { thickness: px(1.), color: None, wavy: false });
            styled = true;
        }
        if r.strike {
            h.strikethrough = Some(StrikethroughStyle { thickness: px(1.), color: None });
            styled = true;
        }
        if r.code {
            h.background_color = Some(c::surface());
            fonts.push((range.clone(), theme::MONO.into()));
            styled = true;
        }
        if let Some(me) = r.mention {
            h.color = Some(c::accent());
            if me {
                h.background_color = Some(rgb(0x2B3A66).into());
            }
            styled = true;
        }
        if let Some(href) = &r.href {
            h.color = Some(c::link());
            link_ranges.push(range.clone());
            hrefs.push(href.clone());
            styled = true;
        }
        if styled {
            highlights.push((range, h));
        }
    }
    if hrefs.is_empty() && fonts.is_empty() {
        return SelectableText::new(ids.next(), s).highlights(highlights).into_any_element();
    }
    let mut st = StyledText::new(s);
    if !highlights.is_empty() {
        st = st.with_highlights(highlights);
    }
    if !fonts.is_empty() {
        st = st.with_font_family_overrides(fonts);
    }
    if hrefs.is_empty() {
        st.into_any_element()
    } else {
        InteractiveText::new(ids.next(), st)
            .on_click(link_ranges, move |i, _w, cx| {
                if let Some(h) = hrefs.get(i) {
                    cx.open_url(h);
                }
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    // (not `super::*`: gpui_kit exports its own `test` macro)
    use super::{Block, Inline, model, parse, plain_text, runs_text};
    use std::rc::Rc;

    fn p(blocks: &[Block]) -> Vec<String> {
        blocks
            .iter()
            .map(|b| match b {
                Block::Paragraph(r) => format!("P:{}", runs_text(r)),
                Block::Heading { level, runs } => format!("H{level}:{}", runs_text(runs)),
                Block::Code { lang, text } => format!("C[{lang}]:{text}"),
                Block::Quote(i) => format!("Q({})", p(i).join("|")),
                Block::List { ordered, items, .. } => format!(
                    "{}({})",
                    if *ordered { "OL" } else { "UL" },
                    items.iter().map(|i| p(i).join("|")).collect::<Vec<_>>().join(",")
                ),
                Block::Rule => "HR".into(),
                Block::Table { rows } => format!(
                    "T({})",
                    rows.iter()
                        .map(|r| r
                            .iter()
                            .map(|c| p(&c.blocks).join("|"))
                            .collect::<Vec<_>>()
                            .join(";"))
                        .collect::<Vec<_>>()
                        .join("/")
                ),
            })
            .collect()
    }

    fn runs(html: &str) -> Vec<Inline> {
        match parse(html).into_iter().next() {
            Some(Block::Paragraph(r)) => r,
            other => panic!("not a paragraph: {other:?}"),
        }
    }

    #[test]
    fn paragraphs() {
        assert_eq!(p(&parse("<p>a</p><p>b</p>")), ["P:a", "P:b"]);
        assert_eq!(p(&parse("plain")), ["P:plain"]);
        assert_eq!(p(&parse("a<br>b")), ["P:a\nb"]);
        assert_eq!(p(&parse("<p>a</p>tail")), ["P:a", "P:tail"]);
        assert_eq!(p(&parse("<p>&nbsp;</p><p>x</p>")), ["P:x"]);
        assert!(parse("").is_empty());
        assert!(parse("   \n ").is_empty());
    }

    #[test]
    fn whitespace_collapses() {
        assert_eq!(p(&parse("<p>  a \n  b  </p>")), ["P:a b"]);
        assert_eq!(p(&parse("<p>a <b> b</b></p>")), ["P:a b"]);
        assert_eq!(p(&parse("<p>a <br> b</p>")), ["P:a\nb"]);
    }

    #[test]
    fn inline_styles() {
        let r = runs("<p>a <b>b</b><i>i</i><u>u</u><s>s</s><code>c</code></p>");
        assert_eq!(r.len(), 6);
        assert!(r[1].bold && !r[1].italic);
        assert!(r[2].italic);
        assert!(r[3].underline);
        assert!(r[4].strike);
        assert!(r[5].code);
        let r = runs("<strong><em>x</em></strong>");
        assert!(r[0].bold && r[0].italic);
        let r = runs("<del>x</del>");
        assert!(r[0].strike);
    }

    #[test]
    fn links() {
        let r = runs("<p><a href=\"https://a.b/?x=1&amp;y=2\">t</a> <a href=\"javascript:alert(1)\">j</a></p>");
        assert_eq!(r[0].href.as_deref(), Some("https://a.b/?x=1&y=2"));
        assert_eq!(r[0].text, "t");
        assert_eq!(r[1].href, None);
        let r = runs("<a href=\"mailto:a@b.c\">m</a>");
        assert_eq!(r[0].href.as_deref(), Some("mailto:a@b.c"));
    }

    #[test]
    fn mentions() {
        let r = runs("<p>hi <span class=\"mention\">Ann</span> <span class=\"mention-me\">Me</span> <span>x</span></p>");
        assert_eq!(r[1].mention, Some(false));
        assert_eq!(r[3].mention, Some(true));
        assert_eq!(r[4].mention, None);
    }

    #[test]
    fn headings_and_rule() {
        assert_eq!(p(&parse("<h1>a</h1><h2>b</h2><h3>c</h3><h5>d</h5><hr>")), ["H1:a", "H2:b", "H3:c", "H3:d", "HR"]);
    }

    #[test]
    fn code_blocks() {
        let html = "<p itemtype=\"http://schema.skype.com/CodeBlockEditor\" id=\"x\">&nbsp;</p><pre class=\"language-rust\"><code>fn a() {\n    b();\n}\n</code></pre>";
        let b = parse(html);
        assert_eq!(b.len(), 1, "{b:?}");
        assert_eq!(b[0], Block::Code { lang: "rust".into(), text: "fn a() {\n    b();\n}".into() });
        assert_eq!(p(&parse("<pre>a  b\n\n c</pre>")), ["C[]:a  b\n\n c"]);
        assert_eq!(p(&parse("<pre class=\"language-x&quot; onclick=\">q</pre>")), ["C[]:q"]);
        assert_eq!(p(&parse("<pre><code>&lt;b&gt;</code></pre>")), ["C[]:<b>"]);
    }

    #[test]
    fn quote() {
        assert_eq!(p(&parse("<blockquote><p>a</p><p>b</p></blockquote>c")), ["Q(P:a|P:b)", "P:c"]);
        assert_eq!(p(&parse("<blockquote>a<blockquote>b</blockquote></blockquote>")), ["Q(P:a|Q(P:b))"]);
    }

    #[test]
    fn lists() {
        assert_eq!(p(&parse("<ul><li>a</li><li>b</li></ul>")), ["UL(P:a,P:b)"]);
        assert_eq!(p(&parse("<ol><li>a</li></ol>")), ["OL(P:a)"]);
        assert_eq!(p(&parse("<ul><li>a<ul><li>b</li></ul></li><li>c</li></ul>")), ["UL(P:a|UL(P:b),P:c)"]);
        assert_eq!(p(&parse("<ul><li>a<li>b</ul>")), ["UL(P:a,P:b)"]);
        match &parse("<ol start=\"3\"><li>a</li></ol>")[0] {
            Block::List { start, .. } => assert_eq!(*start, 3),
            o => panic!("{o:?}"),
        }
    }

    #[test]
    fn tables() {
        let html = "<table><tbody><tr><td><p>a</p></td><td>b</td></tr><tr><td>c</td><td><p>d</p><p>e</p></td></tr></tbody></table>";
        assert_eq!(p(&parse(html)), ["T(P:a;P:b/P:c;P:d|P:e)"]);
        let b = parse("<table><tr><th>h</th></tr><tr><td>x</td></tr></table>");
        match &b[0] {
            Block::Table { rows } => {
                assert!(rows[0][0].header);
                assert!(!rows[1][0].header);
            }
            o => panic!("{o:?}"),
        }
        assert!(parse("<table></table>").is_empty());
    }

    #[test]
    fn unknown_tags_keep_their_text() {
        assert_eq!(p(&parse("<p>a <foo>b <bar>c</bar></foo> d</p>")), ["P:a b c d"]);
        assert_eq!(p(&parse("<div>x</div><section><div>y</div></section>")), ["P:x", "P:y"]);
        assert_eq!(p(&parse("<script>evil()</script><p>ok</p><style>p{}</style>")), ["P:ok"]);
        assert_eq!(p(&parse("<p>a<img src=\"x\" alt=\"😀\">b</p>")), ["P:a😀b"]);
    }

    #[test]
    fn malformed_input() {
        for s in [
            "<p>unclosed <b>bold",
            "</p></b></div>",
            "<<>>",
            "<a href=",
            "<table><td>x",
            "<ul><li><ul><li>",
            "<p><b><i>x</b></i></p>",
            "&amp",
            "&#xFFFFFFFF;&#0;",
            "<pre>",
            "<!-- c --><?pi?>x",
        ] {
            let _ = parse(s);
            let _ = plain_text(s);
        }
        assert_eq!(p(&parse("<p>unclosed <b>bold")), ["P:unclosed bold"]);
        assert_eq!(p(&parse("<p>a &lt;b&gt; &amp; c</p>")), ["P:a <b> & c"]);
        let r = runs("<p><b><i>x</b>y</i></p>");
        assert!(r[0].bold);
    }

    #[test]
    fn deep_nesting_does_not_overflow() {
        let deep = "<b>".repeat(20_000) + "x" + &"</b>".repeat(20_000);
        assert_eq!(plain_text(&deep), "x");
        let deep = "<div>".repeat(5_000) + "y";
        assert_eq!(plain_text(&deep), "y");
        let deep = "<blockquote>".repeat(5_000) + "z";
        assert_eq!(plain_text(&deep), "z");
        let deep = "<ul><li>".repeat(3_000) + "w";
        assert!(plain_text(&deep).contains('w'));
    }

    #[test]
    fn plain_text_readable() {
        assert_eq!(plain_text("<p>Hello <b>world</b></p><p>second</p>"), "Hello world\nsecond");
        assert_eq!(plain_text("<ul><li>a</li><li>b</li></ul>"), "• a\n• b");
        assert_eq!(plain_text("<ol start=\"2\"><li>a</li><li>b</li></ol>"), "2. a\n3. b");
        assert_eq!(plain_text("<blockquote><p>q</p></blockquote>after"), "q\nafter");
        assert_eq!(plain_text("<pre>x\ny</pre>"), "x\ny");
        assert_eq!(plain_text("<table><tr><td>a</td><td>b</td></tr></table>"), "a | b");
        assert_eq!(plain_text("<h1>T</h1>t"), "T\nt");
        assert_eq!(plain_text(""), "");
        assert_eq!(plain_text("a<br>b"), "a\nb");
    }

    // The Markdown converter's output must read back as the same structure.
    fn rt(md: &str) -> Vec<String> {
        p(&parse(&crate::markdown::to_teams_html(md)))
    }

    #[test]
    fn round_trip() {
        assert_eq!(rt("a **b**\nc\n\nd"), ["P:a b\nc", "P:d"]);
        assert_eq!(rt("# T\n\ntext"), ["H1:T", "P:text"]);
        assert_eq!(rt("- a\n  - b\n- c"), ["UL(P:a|UL(P:b),P:c)"]);
        assert_eq!(rt("1. a\n2. b"), ["OL(P:a,P:b)"]);
        assert_eq!(rt("> q\n\nr"), ["Q(P:q)", "P:r"]);
        assert_eq!(rt("```rust\nfn a() {}\n```\nafter"), ["C[rust]:fn a() {}", "P:after"]);
        assert_eq!(rt("---"), ["HR"]);
        assert_eq!(rt("| a | b |\n|---|---|\n| 1 | 2 |"), ["T(P:a;P:b/P:1;P:2)"]);
        assert_eq!(rt("1 < 2 & <b>x</b>"), ["P:1 < 2 & <b>x</b>"]);
        let r = runs(&crate::markdown::to_teams_html("**b** *i* ~~s~~ `c` [l](https://a.b) https://c.d"));
        assert!(r.iter().any(|x| x.bold && x.text == "b"));
        assert!(r.iter().any(|x| x.italic && x.text == "i"));
        assert!(r.iter().any(|x| x.strike && x.text == "s"));
        assert!(r.iter().any(|x| x.code && x.text == "c"));
        assert!(r.iter().any(|x| x.href.as_deref() == Some("https://a.b") && x.text == "l"));
        assert!(r.iter().any(|x| x.href.as_deref() == Some("https://c.d")));
    }

    #[test]
    fn model_is_cached() {
        let a = model("<p>cached</p>");
        let b = model("<p>cached</p>");
        assert!(Rc::ptr_eq(&a, &b));
    }
}
