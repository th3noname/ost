//! Composer Markdown → Teams message HTML.
//!
//! CommonMark plus GFM strikethrough, tables and bare-URL autolinks, with
//! chat semantics: a single newline is a line break, a blank line starts a
//! new paragraph. The output is the HTML Teams' own composer sends (see
//! `teams_cli::api::compose_blocks`): `p`, `b`, `i`, `s`, `code`, `h1`-`h3`,
//! `hr`, `blockquote`, `ul`/`ol`/`li`, `a`, tables of `td`, and code blocks
//! as a CodeBlockEditor marker paragraph followed by
//! `<pre class="language-…">`. Raw HTML in the Markdown is shown as text.

#![allow(dead_code)]

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, LinkType, Options, Parser, Tag, TagEnd};
use std::hash::{Hash, Hasher};

/// Converts the composer's Markdown into the HTML body Teams expects.
/// Empty or whitespace-only input gives an empty string.
pub fn to_teams_html(md: &str) -> String {
    if md.trim().is_empty() {
        return String::new();
    }
    let opts = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES;
    let mut w = Writer::new(md);
    for ev in Parser::new_ext(md, opts) {
        w.event(ev);
    }
    w.out
}

#[derive(PartialEq, Clone, Copy)]
enum Ctx {
    Item,
    Other,
}

struct Writer {
    out: String,
    seed: u64,
    code_blocks: u32,
    ctx: Vec<Ctx>,
    /// Per open list item: whether it already holds content.
    item_filled: Vec<bool>,
    in_code: bool,
    code_buf: String,
    code_lang: String,
    in_html_block: bool,
    html_pending_br: bool,
    /// Open links: what to write when each closes ("" = a real `</a>`).
    links: Vec<String>,
    /// Open images: whether any alt text was seen, and the destination.
    images: Vec<(bool, String)>,
    /// Inside a link or image, bare URLs aren't linked again.
    link_depth: usize,
    in_table_head: bool,
    /// Closing tags of open headings and lists.
    tails: Vec<&'static str>,
}

impl Writer {
    fn new(md: &str) -> Self {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        md.hash(&mut h);
        Writer {
            out: String::with_capacity(md.len() * 2),
            seed: h.finish(),
            code_blocks: 0,
            ctx: Vec::new(),
            item_filled: Vec::new(),
            in_code: false,
            code_buf: String::new(),
            code_lang: String::new(),
            in_html_block: false,
            html_pending_br: false,
            links: Vec::new(),
            images: Vec::new(),
            link_depth: 0,
            in_table_head: false,
            tails: Vec::new(),
        }
    }

    fn in_item(&self) -> bool {
        self.ctx.last() == Some(&Ctx::Item)
    }

    /// Blocks inside a list item are written inline (Teams' `<li>` holds
    /// its text directly); a second one is separated by a break.
    fn item_block(&mut self) {
        if self.in_item()
            && let Some(f) = self.item_filled.last_mut()
        {
            if *f {
                self.out.push_str("<br>");
            }
            *f = true;
        }
    }

    fn event(&mut self, ev: Event<'_>) {
        match ev {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(t) => {
                if self.in_code {
                    self.code_buf.push_str(&t);
                } else if self.in_html_block {
                    self.html_text(&t);
                } else {
                    if let Some(img) = self.images.last_mut() {
                        img.0 = true;
                    }
                    if self.link_depth == 0 {
                        self.linkified(&t);
                    } else {
                        escape_into(&mut self.out, &t);
                    }
                }
            }
            Event::Code(c) => {
                if let Some(img) = self.images.last_mut() {
                    img.0 = true;
                }
                self.out.push_str("<code>");
                escape_into(&mut self.out, &c);
                self.out.push_str("</code>");
            }
            Event::Html(t) | Event::InlineHtml(t) => {
                if self.in_html_block {
                    self.html_text(&t);
                } else {
                    escape_into(&mut self.out, &t);
                }
            }
            Event::SoftBreak | Event::HardBreak => self.out.push_str("<br>"),
            Event::Rule => {
                self.item_block();
                self.out.push_str("<hr>");
            }
            // Not enabled, but never lose text.
            Event::FootnoteReference(t) | Event::InlineMath(t) | Event::DisplayMath(t) => {
                escape_into(&mut self.out, &t)
            }
            Event::TaskListMarker(done) => self.out.push_str(if done { "[x] " } else { "[ ] " }),
        }
    }

    /// Raw HTML shown as text, its lines kept (a break is written only
    /// when more text follows).
    fn html_text(&mut self, t: &str) {
        let body = t.strip_suffix('\n').unwrap_or(t);
        if self.html_pending_br {
            self.out.push_str("<br>");
            self.html_pending_br = false;
        }
        for (i, line) in body.split('\n').enumerate() {
            if i > 0 {
                self.out.push_str("<br>");
            }
            escape_into(&mut self.out, line.trim_end_matches('\r'));
        }
        self.html_pending_br = body.len() != t.len();
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => {
                if self.in_item() {
                    self.item_block();
                } else {
                    self.out.push_str("<p>");
                }
            }
            Tag::Heading { level, .. } => {
                self.item_block();
                let (open, close) = match level {
                    HeadingLevel::H1 => ("<h1>", "</h1>"),
                    HeadingLevel::H2 => ("<h2>", "</h2>"),
                    _ => ("<h3>", "</h3>"),
                };
                self.out.push_str(open);
                self.tails.push(close);
            }
            Tag::BlockQuote(_) => {
                self.item_block();
                self.out.push_str("<blockquote>");
                self.ctx.push(Ctx::Other);
            }
            Tag::CodeBlock(kind) => {
                self.in_code = true;
                self.code_buf.clear();
                self.code_lang = match kind {
                    CodeBlockKind::Fenced(info) => teams_language(&info),
                    CodeBlockKind::Indented => "plaintext".into(),
                };
            }
            Tag::HtmlBlock => {
                self.in_html_block = true;
                if self.in_item() {
                    self.item_block();
                } else {
                    self.out.push_str("<p>");
                }
            }
            Tag::List(start) => {
                self.item_block();
                match start {
                    None => {
                        self.out.push_str("<ul>");
                        self.tails.push("</ul>");
                    }
                    Some(1) => {
                        self.out.push_str("<ol>");
                        self.tails.push("</ol>");
                    }
                    Some(n) => {
                        self.out.push_str(&format!("<ol start=\"{n}\">"));
                        self.tails.push("</ol>");
                    }
                }
                self.ctx.push(Ctx::Other);
            }
            Tag::Item => {
                self.out.push_str("<li>");
                self.ctx.push(Ctx::Item);
                self.item_filled.push(false);
            }
            Tag::Table(_) => self.out.push_str("<table><tbody>"),
            Tag::TableHead => {
                self.in_table_head = true;
                self.out.push_str("<tr>");
            }
            Tag::TableRow => self.out.push_str("<tr>"),
            Tag::TableCell => {
                self.out.push_str("<td><p>");
                if self.in_table_head {
                    self.out.push_str("<b>");
                }
            }
            Tag::Emphasis => self.out.push_str("<i>"),
            Tag::Strong => self.out.push_str("<b>"),
            Tag::Strikethrough => self.out.push_str("<s>"),
            Tag::Link { link_type, dest_url, .. } => {
                let dest = if link_type == LinkType::Email {
                    format!("mailto:{dest_url}")
                } else {
                    dest_url.to_string()
                };
                self.open_link(&dest, true);
            }
            Tag::Image { dest_url, .. } => {
                let dest = dest_url.to_string();
                self.open_link(&dest, false);
                self.images.push((false, dest));
            }
            // Not enabled.
            _ => {}
        }
    }

    /// `<a>` for a safe URL; otherwise the text, then the URL in brackets
    /// (links only; an image with an unsafe URL is just its alt text).
    fn open_link(&mut self, dest: &str, show_dest: bool) {
        self.link_depth += 1;
        if safe_url(dest) {
            self.out.push_str("<a href=\"");
            escape_into(&mut self.out, dest);
            self.out.push_str("\">");
            self.links.push(String::new());
        } else {
            let mut tail = String::new();
            if show_dest {
                tail.push_str(" (");
                escape_into(&mut tail, dest);
                tail.push(')');
            }
            // A marker so closing knows no `<a>` was written.
            tail.insert(0, '\u{0}');
            self.links.push(tail);
        }
    }

    fn close_link(&mut self) {
        self.link_depth = self.link_depth.saturating_sub(1);
        match self.links.pop() {
            Some(tail) if tail.is_empty() => self.out.push_str("</a>"),
            Some(tail) => self.out.push_str(&tail[1..]),
            None => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                if !self.in_item() {
                    self.out.push_str("</p>");
                }
            }
            TagEnd::Heading(_) | TagEnd::List(_) => {
                if matches!(tag, TagEnd::List(_)) {
                    self.ctx.pop();
                }
                if let Some(t) = self.tails.pop() {
                    self.out.push_str(t);
                }
            }
            TagEnd::BlockQuote(_) => {
                self.ctx.pop();
                self.out.push_str("</blockquote>");
            }
            TagEnd::CodeBlock => {
                self.in_code = false;
                self.code_blocks += 1;
                let id = format!("codeBlockEditor-{:x}-{}", self.seed & 0xffff_ffff, self.code_blocks);
                let mut code = std::mem::take(&mut self.code_buf);
                if code.ends_with('\n') {
                    code.pop();
                }
                self.item_block();
                self.out.push_str(&format!(
                    "<p itemtype=\"http://schema.skype.com/CodeBlockEditor\" id=\"{id}\">&nbsp;</p><pre class=\"language-{}\" itemid=\"{id}\"><code>",
                    self.code_lang
                ));
                escape_into(&mut self.out, &code);
                self.out.push_str("</code></pre>");
            }
            TagEnd::HtmlBlock => {
                self.in_html_block = false;
                self.html_pending_br = false;
                if !self.in_item() {
                    self.out.push_str("</p>");
                }
            }
            TagEnd::Item => {
                self.ctx.pop();
                self.item_filled.pop();
                self.out.push_str("</li>");
            }
            TagEnd::Table => self.out.push_str("</tbody></table>"),
            TagEnd::TableHead => {
                self.in_table_head = false;
                self.out.push_str("</tr>");
            }
            TagEnd::TableRow => self.out.push_str("</tr>"),
            TagEnd::TableCell => {
                if self.in_table_head {
                    self.out.push_str("</b>");
                }
                self.out.push_str("</p></td>");
            }
            TagEnd::Emphasis => self.out.push_str("</i>"),
            TagEnd::Strong => self.out.push_str("</b>"),
            TagEnd::Strikethrough => self.out.push_str("</s>"),
            TagEnd::Link => self.close_link(),
            TagEnd::Image => {
                if let Some((seen, dest)) = self.images.pop()
                    && !seen
                {
                    escape_into(&mut self.out, &dest);
                }
                self.close_link();
            }
            _ => {}
        }
    }

    /// Text with bare http(s) URLs turned into links (as Teams' AutoLink).
    fn linkified(&mut self, t: &str) {
        let mut rest = t;
        while let Some(at) = find_url_start(rest) {
            let (before, tail) = rest.split_at(at);
            escape_into(&mut self.out, before);
            let end = url_end(tail);
            let (url, after) = tail.split_at(end);
            if url.len() > "https://".len() {
                self.out.push_str("<a href=\"");
                escape_into(&mut self.out, url);
                self.out.push_str("\">");
                escape_into(&mut self.out, url);
                self.out.push_str("</a>");
            } else {
                escape_into(&mut self.out, url);
            }
            rest = after;
        }
        escape_into(&mut self.out, rest);
    }
}

fn find_url_start(s: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(i) = s[from..].find("http") {
        let at = from + i;
        let tail = &s[at..];
        let boundary = s[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        if boundary && (tail.starts_with("http://") || tail.starts_with("https://")) {
            return Some(at);
        }
        from = at + 4;
    }
    None
}

/// Length of the URL at the start of `s`, minus trailing punctuation.
fn url_end(s: &str) -> usize {
    let mut end = s
        .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"'))
        .unwrap_or(s.len());
    loop {
        let url = &s[..end];
        let Some(last) = url.chars().next_back() else { break };
        let strip = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '*' | '_' | '~' => true,
            ')' => url.matches(')').count() > url.matches('(').count(),
            _ => false,
        };
        if !strip {
            break;
        }
        end -= last.len_utf8();
    }
    end
}

/// Only these schemes become links.
fn safe_url(u: &str) -> bool {
    let l = u.trim().to_ascii_lowercase();
    l.starts_with("http://") || l.starts_with("https://") || l.starts_with("mailto:")
}

/// A code fence's info string as the language name Teams uses.
fn teams_language(info: &str) -> String {
    let word = info
        .split(|c: char| c.is_whitespace() || c == '{' || c == ',')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let mapped = match word.as_str() {
        "" | "text" | "txt" | "plain" | "plaintext" => "plaintext",
        "rs" => "rust",
        "js" | "node" => "javascript",
        "ts" => "typescript",
        "py" | "python3" => "python",
        "sh" | "shell" | "zsh" | "console" => "bash",
        "c++" | "cc" | "cxx" => "cpp",
        "c#" | "cs" => "csharp",
        "yml" => "yaml",
        "golang" => "go",
        "rb" => "ruby",
        "kt" => "kotlin",
        "ps1" | "pwsh" => "powershell",
        "objc" => "objective-c",
        other => other,
    };
    if mapped.len() <= 32
        && mapped
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '#' | '-' | '.' | '_'))
    {
        mapped.to_string()
    } else {
        "plaintext".to_string()
    }
}

fn escape_into(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::to_teams_html as h;

    #[test]
    fn empty() {
        assert_eq!(h(""), "");
        assert_eq!(h("  \n\t\n"), "");
    }

    #[test]
    fn inline_styles() {
        assert_eq!(h("a **b** *c* ~~d~~ `e`"), "<p>a <b>b</b> <i>c</i> <s>d</s> <code>e</code></p>");
        assert_eq!(h("__b__ _i_"), "<p><b>b</b> <i>i</i></p>");
        assert_eq!(h("snake_case_name"), "<p>snake_case_name</p>");
    }

    #[test]
    fn newlines() {
        assert_eq!(h("a\nb"), "<p>a<br>b</p>");
        assert_eq!(h("a\n\nb"), "<p>a</p><p>b</p>");
        assert_eq!(h("a  \nb"), "<p>a<br>b</p>");
    }

    #[test]
    fn escaping_and_raw_html() {
        assert_eq!(h("1 < 2 & 3 > 2"), "<p>1 &lt; 2 &amp; 3 &gt; 2</p>");
        assert_eq!(h("<script>alert(1)</script>"), "<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>");
        assert_eq!(h("a <b>x</b> c"), "<p>a &lt;b&gt;x&lt;/b&gt; c</p>");
        assert_eq!(h("<div>\nx\n</div>"), "<p>&lt;div&gt;<br>x<br>&lt;/div&gt;</p>");
        assert_eq!(h("`<b>`"), "<p><code>&lt;b&gt;</code></p>");
    }

    #[test]
    fn links() {
        assert_eq!(h("[x](https://a.b/c?d=1&e=2)"), "<p><a href=\"https://a.b/c?d=1&amp;e=2\">x</a></p>");
        assert_eq!(h("[m](mailto:a@b.c)"), "<p><a href=\"mailto:a@b.c\">m</a></p>");
        assert_eq!(h("<https://a.b>"), "<p><a href=\"https://a.b\">https://a.b</a></p>");
        assert_eq!(h("[x](javascript:alert(1))"), "<p>x (javascript:alert(1))</p>");
        assert_eq!(
            h("see https://a.b/c. ok"),
            "<p>see <a href=\"https://a.b/c\">https://a.b/c</a>. ok</p>"
        );
        assert_eq!(
            h("(https://a.b/x(y))"),
            "<p>(<a href=\"https://a.b/x(y)\">https://a.b/x(y)</a>)</p>"
        );
        assert_eq!(h("`https://a.b`"), "<p><code>https://a.b</code></p>");
        assert_eq!(
            h("[https://a.b](https://c.d)"),
            "<p><a href=\"https://c.d\">https://a.b</a></p>"
        );
    }

    #[test]
    fn images_become_links() {
        assert_eq!(h("![pic](https://a.b/i.png)"), "<p><a href=\"https://a.b/i.png\">pic</a></p>");
        assert_eq!(
            h("![](https://a.b/i.png)"),
            "<p><a href=\"https://a.b/i.png\">https://a.b/i.png</a></p>"
        );
        assert_eq!(h("![x](file:///etc/passwd)"), "<p>x</p>");
    }

    #[test]
    fn headings() {
        assert_eq!(h("# a\n## b\n### c\n#### d"), "<h1>a</h1><h2>b</h2><h3>c</h3><h3>d</h3>");
        assert_eq!(h("---"), "<hr>");
    }

    #[test]
    fn quote() {
        assert_eq!(h("> a\n> b\n\nc"), "<blockquote><p>a<br>b</p></blockquote><p>c</p>");
    }

    #[test]
    fn lists() {
        assert_eq!(h("- a\n- b"), "<ul><li>a</li><li>b</li></ul>");
        assert_eq!(h("1. a\n2. b"), "<ol><li>a</li><li>b</li></ol>");
        assert_eq!(h("3. a\n4. b"), "<ol start=\"3\"><li>a</li><li>b</li></ol>");
        assert_eq!(h("- a\n  - b\n- c"), "<ul><li>a<ul><li>b</li></ul></li><li>c</li></ul>");
        assert_eq!(h("- a\n\n  b\n- c"), "<ul><li>a<br>b</li><li>c</li></ul>");
    }

    #[test]
    fn code() {
        let out = h("```rust\nlet a = \"<b>\";\n\n```");
        assert!(
            out.starts_with("<p itemtype=\"http://schema.skype.com/CodeBlockEditor\" id=\"codeBlockEditor-"),
            "{out}"
        );
        assert!(out.contains("<pre class=\"language-rust\" itemid=\"codeBlockEditor-"), "{out}");
        assert!(out.ends_with("<code>let a = &quot;&lt;b&gt;&quot;;\n</code></pre>"), "{out}");
        assert!(h("```\nx\n```").contains("language-plaintext"));
        assert!(h("```js\nx\n```").contains("language-javascript"));
        let out = h("```x\" onclick=\"y\nz\n```");
        assert!(!out.contains("onclick"), "{out}");
        assert!(h("    indented").contains("language-plaintext"));
        // An unterminated fence still produces a block.
        assert!(h("```\nabc").contains("<code>abc</code>"));
    }

    #[test]
    fn tables() {
        assert_eq!(
            h("| a | b |\n|---|---|\n| 1 | *2* |"),
            "<table><tbody><tr><td><p><b>a</b></p></td><td><p><b>b</b></p></td></tr><tr><td><p>1</p></td><td><p><i>2</i></p></td></tr></tbody></table>"
        );
    }

    #[test]
    fn no_panics_on_junk() {
        for s in [
            "*", "**", "[", "](", "![", "```", "|", "|-|", "> > >", "- - -", "\u{0}", "&#0;", "<", "a\r\nb\rc",
        ] {
            let _ = h(s);
        }
    }
}
