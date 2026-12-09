//! Cards under a message body: Adaptive Cards (1.5 subset), Hero and
//! Thumbnail cards and Office 365 connector cards.
//!
//! The engine hands over each card's content type and raw JSON
//! (`model::CardJson`). Hero, thumbnail and connector cards are first
//! turned into Adaptive Card JSON (`to_adaptive`), so one renderer draws
//! them all. The pure parts (conversion, previews, width / colour / size
//! decisions, text markup) are plain functions with unit tests.
//!
//! Cards from the wire are already filled in (`${...}` templating happens
//! on the author's side), so nothing is expanded here.
//!
//! Not wired: `Action.Submit` / `Action.Execute` / `Input.*` (they need the
//! engine's bot invoke with the card's input state) are drawn disabled with
//! "In Teams öffnen". Pictures are fetched anonymously, through the engine's
//! card-image cache (https only, raster only); in `--demo` there is no
//! network and a placeholder is shown.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use gpui_kit::*;
use serde_json::Value;
use teams_cli::api::emoticons;

use crate::model::{CardJson, Message};
use crate::theme::{self, c};

/// Widest a card gets.
pub const MAX_W: f32 = 520.;
/// Deeper nesting is ignored (the engine bounds it too).
const MAX_DEPTH: usize = 16;

const ADAPTIVE: &str = "application/vnd.microsoft.card.adaptive";
const HERO: &str = "application/vnd.microsoft.card.hero";
const THUMBNAIL: &str = "application/vnd.microsoft.card.thumbnail";
const O365: &str = "application/vnd.microsoft.teams.card.o365connector";

// ---------------------------------------------------------------- state

/// Which cards' `Action.ShowCard`s are open, and `isVisible` overrides
/// (`Action.ToggleVisibility`), keyed by message and card.
#[derive(Default)]
struct UiState {
    open: HashSet<String>,
    visible: HashMap<String, bool>,
}

fn ui_state() -> std::sync::MutexGuard<'static, UiState> {
    static S: OnceLock<Mutex<UiState>> = OnceLock::new();
    S.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

static EPOCH: AtomicU64 = AtomicU64::new(0);

/// Changes whenever a card toggles something: the chat list re-measures
/// rows that carry cards when it does.
pub fn epoch() -> u64 {
    EPOCH.load(Ordering::Relaxed)
}

fn bump(cx: &mut App) {
    EPOCH.fetch_add(1, Ordering::Relaxed);
    cx.refresh_windows();
}

// ---------------------------------------------------------------- pure helpers

/// Any JSON string value as `&str` ("" if absent).
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

fn truthy(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

/// The card's content as an object: Teams sometimes sends it as a JSON string.
fn content_value(c: &CardJson) -> Option<Value> {
    match &c.content {
        Value::String(t) => serde_json::from_str(t).ok().filter(Value::is_object),
        v if v.is_object() => Some(v.clone()),
        _ => None,
    }
}

fn lower(t: &str) -> String {
    t.to_ascii_lowercase()
}

/// Any supported card as Adaptive Card JSON; `None` for a type we don't draw.
pub fn to_adaptive(card: &CardJson) -> Option<Value> {
    let v = content_value(card)?;
    match lower(&card.content_type).as_str() {
        ADAPTIVE => Some(v),
        t if t == HERO || t == THUMBNAIL => Some(from_hero(&v)),
        O365 => Some(from_o365(&v)),
        _ => None,
    }
}

fn text_block(text: &str, extra: Value) -> Value {
    let mut b = serde_json::json!({"type": "TextBlock", "text": text, "wrap": true});
    if let (Some(o), Some(e)) = (b.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    b
}

fn from_hero(v: &Value) -> Value {
    let mut body = Vec::new();
    for im in v.get("images").and_then(Value::as_array).into_iter().flatten() {
        body.push(serde_json::json!({"type": "Image", "url": s(im, "url"), "altText": s(im, "alt"), "size": "stretch"}));
    }
    if !s(v, "title").is_empty() {
        body.push(text_block(s(v, "title"), serde_json::json!({"size": "medium", "weight": "bolder"})));
    }
    if !s(v, "subtitle").is_empty() {
        body.push(text_block(s(v, "subtitle"), serde_json::json!({"isSubtle": true, "spacing": "none"})));
    }
    if !s(v, "text").is_empty() {
        body.push(text_block(s(v, "text"), Value::Null));
    }
    let mut actions = Vec::new();
    for b in v.get("buttons").and_then(Value::as_array).into_iter().flatten() {
        let title = if s(b, "title").is_empty() { s(b, "text") } else { s(b, "title") };
        let value = match b.get("value") {
            Some(Value::String(t)) => t.clone(),
            _ => String::new(),
        };
        actions.push(match lower(s(b, "type")).as_str() {
            "openurl" | "signin" if !value.is_empty() => {
                serde_json::json!({"type": "Action.OpenUrl", "title": title, "url": value})
            }
            _ => serde_json::json!({"type": "Action.Submit", "title": title}),
        });
    }
    serde_json::json!({"type": "AdaptiveCard", "body": body, "actions": actions})
}

fn from_o365(v: &Value) -> Value {
    let mut body = Vec::new();
    let head = if s(v, "title").is_empty() { s(v, "summary") } else { s(v, "title") };
    if !head.is_empty() {
        body.push(text_block(head, serde_json::json!({"size": "medium", "weight": "bolder"})));
    }
    if !s(v, "text").is_empty() {
        body.push(text_block(s(v, "text"), Value::Null));
    }
    for sec in v.get("sections").and_then(Value::as_array).into_iter().flatten() {
        let mut items = Vec::new();
        if !s(sec, "title").is_empty() {
            items.push(text_block(s(sec, "title"), serde_json::json!({"weight": "bolder"})));
        }
        let mut head = Vec::new();
        if !s(sec, "activityImage").is_empty() {
            head.push(serde_json::json!({"type": "Column", "width": "auto", "items": [
                {"type": "Image", "url": s(sec, "activityImage"), "size": "small", "style": "person"}]}));
        }
        let mut titles = Vec::new();
        if !s(sec, "activityTitle").is_empty() {
            titles.push(text_block(s(sec, "activityTitle"), serde_json::json!({"weight": "bolder"})));
        }
        if !s(sec, "activitySubtitle").is_empty() {
            titles.push(text_block(s(sec, "activitySubtitle"), serde_json::json!({"isSubtle": true, "spacing": "none"})));
        }
        if !titles.is_empty() {
            head.push(serde_json::json!({"type": "Column", "width": "stretch", "items": titles}));
        }
        if !head.is_empty() {
            items.push(serde_json::json!({"type": "ColumnSet", "columns": head}));
        }
        if !s(sec, "activityText").is_empty() {
            items.push(text_block(s(sec, "activityText"), Value::Null));
        }
        if !s(sec, "text").is_empty() {
            items.push(text_block(s(sec, "text"), Value::Null));
        }
        for im in sec.get("images").and_then(Value::as_array).into_iter().flatten() {
            items.push(serde_json::json!({"type": "Image", "url": s(im, "image"), "altText": s(im, "title")}));
        }
        if let Some(f) = sec.get("facts").and_then(Value::as_array).filter(|f| !f.is_empty()) {
            let facts: Vec<Value> = f
                .iter()
                .map(|f| serde_json::json!({"title": s(f, "name"), "value": s(f, "value")}))
                .collect();
            items.push(serde_json::json!({"type": "FactSet", "facts": facts}));
        }
        if !items.is_empty() {
            body.push(serde_json::json!({"type": "Container", "separator": true, "items": items}));
        }
    }
    let actions = potential_actions(v.get("potentialAction"));
    serde_json::json!({"type": "AdaptiveCard", "body": body, "actions": actions})
}

/// A connector card's `potentialAction`s: OpenUri becomes a link button,
/// the others (HttpPOST, ActionCard) a disabled one.
fn potential_actions(v: Option<&Value>) -> Vec<Value> {
    let mut out = Vec::new();
    for a in v.and_then(Value::as_array).into_iter().flatten() {
        let name = if s(a, "name").is_empty() { "Öffnen" } else { s(a, "name") };
        let uri = a
            .get("targets")
            .and_then(Value::as_array)
            .and_then(|t| t.iter().find_map(|t| t.get("uri").and_then(Value::as_str)));
        out.push(match (s(a, "@type"), uri) {
            ("OpenUri", Some(u)) => serde_json::json!({"type": "Action.OpenUrl", "title": name, "url": u}),
            _ => serde_json::json!({"type": "Action.Submit", "title": name}),
        });
    }
    out
}

/// The first non-empty TextBlock (depth first) of an Adaptive Card.
fn first_text(v: &Value, depth: usize) -> Option<String> {
    if depth > MAX_DEPTH {
        return None;
    }
    if s(v, "type") == "TextBlock" && !s(v, "text").trim().is_empty() {
        return Some(strip_markup(s(v, "text")));
    }
    for k in ["body", "items", "columns"] {
        for child in v.get(k).and_then(Value::as_array).into_iter().flatten() {
            if let Some(t) = first_text(child, depth + 1) {
                return Some(t);
            }
        }
    }
    None
}

/// A card-only message's one-line preview: its first TextBlock or "Karte".
pub fn preview(cards: &[CardJson]) -> String {
    cards
        .iter()
        .filter_map(to_adaptive)
        .find_map(|v| first_text(&v, 0))
        .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| "Karte".to_string())
}

/// Markdown-lite without its markers: `**a** [b](u)` → `a b`.
fn strip_markup(t: &str) -> String {
    crate::html::plain_text(&markup_html(t))
}

fn esc(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Adaptive Card text (bold `**`, italic `_` / `*`, `[text](https://…)`,
/// line breaks) as the Teams HTML subset `crate::html` draws.
pub fn markup_html(t: &str) -> String {
    let mut out = String::from("<p>");
    for (i, line) in t.replace("\r\n", "\n").split('\n').enumerate() {
        if i > 0 {
            out.push_str("<br>");
        }
        out.push_str(&inline_html(line));
    }
    out.push_str("</p>");
    out
}

fn inline_html(line: &str) -> String {
    let ch: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let (mut bold, mut ital) = (false, false);
    let mut i = 0;
    while i < ch.len() {
        let rest: String = ch[i..].iter().collect();
        if rest.starts_with("**") {
            // A closing marker, or an opening one with a closer ahead.
            if bold || rest[2..].contains("**") {
                bold = !bold;
                out.push_str(if bold { "<b>" } else { "</b>" });
                i += 2;
                continue;
            }
        } else if ch[i] == '[' {
            if let Some(close) = rest.find("](") {
                if let Some(end) = rest[close + 2..].find(')') {
                    let label = &rest[1..close];
                    let url = &rest[close + 2..close + 2 + end];
                    if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:") {
                        out.push_str(&format!("<a href=\"{}\">{}</a>", esc(url), esc(label)));
                        i += rest[..close + 2 + end + 1].chars().count();
                        continue;
                    }
                }
            }
        } else if (ch[i] == '_' || ch[i] == '*')
            && (ital || ch[i + 1..].contains(&ch[i]))
            && (ital || i == 0 || !ch[i - 1].is_alphanumeric())
        {
            ital = !ital;
            out.push_str(if ital { "<i>" } else { "</i>" });
            i += 1;
            continue;
        }
        out.push_str(&esc(&ch[i].to_string()));
        i += 1;
    }
    if ital {
        out.push_str("</i>");
    }
    if bold {
        out.push_str("</b>");
    }
    out
}

/// A TextBlock `size` in pixels (relative to the 13 px body text).
pub fn text_px(size: &str) -> f32 {
    match lower(size).as_str() {
        "small" => theme::TEXT_SM,
        "medium" => 15.,
        "large" => 18.,
        "extralarge" => 22.,
        _ => theme::TEXT,
    }
}

/// A TextBlock colour on the dark theme.
fn text_color(color: &str, subtle: bool) -> Hsla {
    match lower(color).as_str() {
        "accent" => c::accent(),
        "good" => c::ok(),
        "warning" => c::live(),
        "attention" => c::danger(),
        "light" => c::text_muted(),
        _ if subtle => c::text_faint(),
        _ => c::text(),
    }
}

/// A Container's `style` background.
fn style_bg(style: &str) -> Option<Hsla> {
    match lower(style).as_str() {
        "emphasis" => Some(c::hover()),
        "good" => Some(rgb(0x15291F).into()),
        "attention" => Some(c::danger_bg()),
        "warning" => Some(c::live_bg()),
        "accent" => Some(rgb(0x1A2340).into()),
        _ => None,
    }
}

fn spacing_px(sp: &str) -> f32 {
    match lower(sp).as_str() {
        "none" => 0.,
        "small" => 4.,
        "medium" => 12.,
        "large" => 16.,
        "extralarge" => 24.,
        "padding" => 12.,
        _ => 8.,
    }
}

/// How a Column takes its width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Width {
    Auto,
    Stretch,
    Weight(f32),
    Px(f32),
}

pub fn column_width(col: &Value) -> Width {
    match col.get("width") {
        Some(Value::Number(n)) => n.as_f64().map_or(Width::Stretch, |w| Width::Weight(w.max(0.) as f32)),
        Some(Value::String(t)) => {
            let t = t.trim().to_ascii_lowercase();
            if t == "auto" {
                Width::Auto
            } else if t == "stretch" || t.is_empty() {
                Width::Stretch
            } else if let Some(px) = t.strip_suffix("px").and_then(|n| n.trim().parse::<f32>().ok()) {
                Width::Px(px)
            } else if let Ok(w) = t.parse::<f32>() {
                Width::Weight(w)
            } else {
                Width::Stretch
            }
        }
        _ => Width::Stretch,
    }
}

/// An Image's size in pixels: `(width, height)`, `None` = take what the
/// column offers (stretch / unspecified).
pub fn image_px(img: &Value) -> (Option<f32>, Option<f32>) {
    let px = |k: &str| {
        img.get(k)
            .and_then(Value::as_str)
            .and_then(|t| t.trim().strip_suffix("px").unwrap_or(t.trim()).parse::<f32>().ok())
    };
    let (w, h) = (px("width"), px("height"));
    if w.is_some() || h.is_some() {
        return (w, h);
    }
    match lower(s(img, "size")).as_str() {
        "small" => (Some(40.), Some(40.)),
        "medium" => (Some(80.), Some(80.)),
        "large" => (Some(160.), Some(160.)),
        _ => (None, None),
    }
}

/// An element's `isVisible`, with the user's toggles on top.
fn visible(card_key: &str, el: &Value) -> bool {
    let default = el.get("isVisible").and_then(Value::as_bool).unwrap_or(true);
    let id = s(el, "id");
    if id.is_empty() {
        return default;
    }
    ui_state().visible.get(&format!("{card_key}#{id}")).copied().unwrap_or(default)
}

/// `id → isVisible` of every element and action of a card.
fn visibility_defaults(v: &Value, out: &mut HashMap<String, bool>, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    if !s(v, "id").is_empty() {
        out.insert(s(v, "id").to_string(), v.get("isVisible").and_then(Value::as_bool).unwrap_or(true));
    }
    for k in ["body", "items", "columns", "actions", "images", "inlines"] {
        for child in v.get(k).and_then(Value::as_array).into_iter().flatten() {
            visibility_defaults(child, out, depth + 1);
        }
    }
    if let Some(card) = v.get("card") {
        visibility_defaults(card, out, depth + 1);
    }
}

// ---------------------------------------------------------------- pictures

enum Pic {
    Loading,
    Ready(PathBuf),
    Failed,
}

fn pics() -> std::sync::MutexGuard<'static, HashMap<String, Pic>> {
    static S: OnceLock<Mutex<HashMap<String, Pic>>> = OnceLock::new();
    S.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

fn offline() -> bool {
    static OFF: OnceLock<bool> = OnceLock::new();
    *OFF.get_or_init(|| std::env::args().any(|a| a == "--demo"))
}

fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("ost-cards")
            .enable_all()
            .build()
            .expect("cards runtime")
    })
}

fn cache_base() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir)
        .join("ost")
}

/// Whether a card picture address is fetched at all: https, no `data:`.
fn fetchable(url: &str) -> bool {
    url.len() > 8 && url[..8].eq_ignore_ascii_case("https://")
}

/// The picture's file once it is on disk; starts the download otherwise.
fn picture(url: &str, cx: &mut App) -> Option<PathBuf> {
    if offline() || !fetchable(url) {
        return None;
    }
    if let Some(p) = pics().get(url) {
        return match p {
            Pic::Ready(p) => Some(p.clone()),
            _ => None,
        };
    }
    if let Some(p) = emoticons::kept_remote_image(url, &cache_base(), false) {
        pics().insert(url.to_string(), Pic::Ready(p.clone()));
        return Some(p);
    }
    pics().insert(url.to_string(), Pic::Loading);
    let (tx, rx) = futures::channel::oneshot::channel();
    let u = url.to_string();
    runtime().spawn(async move {
        let r = emoticons::remote_image_file(&u, &cache_base(), None, false).await;
        let ok = r.is_ok();
        pics().insert(
            u,
            match r {
                Ok(p) => Pic::Ready(p),
                Err(e) => {
                    tracing::debug!("card picture failed: {e}");
                    Pic::Failed
                }
            },
        );
        let _ = tx.send(ok);
    });
    cx.spawn(async move |cx| {
        if rx.await.unwrap_or(false) {
            cx.update(|cx| cx.refresh_windows());
        }
    })
    .detach();
    None
}

// ---------------------------------------------------------------- rendering

/// Where an element sits: which card of which message (state keys) and
/// the card's `id → isVisible` defaults.
struct Ctx<'a> {
    key: String,
    defaults: &'a HashMap<String, bool>,
}

/// The cards of a message, one bordered surface each; `None` without cards
/// we can draw.
pub fn render(m: &Message, cx: &mut App) -> Option<AnyElement> {
    let cards: Vec<(usize, Value)> = m.cards.iter().filter_map(to_adaptive).enumerate().collect();
    if cards.is_empty() {
        return None;
    }
    let mut col = div().flex().flex_col().gap(px(6.)).mt(px(4.)).w_full().max_w(px(MAX_W)).min_w_0();
    for (i, v) in &cards {
        col = col.child(card(&format!("{}#{i}", m.id), v, cx));
    }
    Some(col.into_any_element())
}

/// Whether a message's body is only the engine's "Sent a card" stand-in
/// (or nothing) while there are cards to show.
pub fn body_is_placeholder(m: &Message) -> bool {
    if m.cards.is_empty() {
        return false;
    }
    let t = crate::html::plain_text(&m.html);
    matches!(t.trim(), "" | "Sent a card")
}

fn card(key: &str, v: &Value, cx: &mut App) -> AnyElement {
    let mut defaults = HashMap::new();
    visibility_defaults(v, &mut defaults, 0);
    let ctx = Ctx { key: key.to_string(), defaults: &defaults };
    let mut col = div()
        .flex()
        .flex_col()
        .min_w_0()
        .w_full()
        .p(px(12.))
        .rounded(px(8.))
        .border_1()
        .border_color(c::border_strong())
        .bg(c::surface());
    col = col.child(elements(v.get("body"), &ctx, 0, cx));
    if let Some(a) = actions(v.get("actions"), &ctx, key, cx) {
        col = col.child(a);
    }
    wrap_select(v, col, key, cx)
}

/// A card or container with `selectAction: Action.OpenUrl` opens its link
/// when clicked.
fn wrap_select(v: &Value, el: Div, id: &str, _cx: &mut App) -> AnyElement {
    let sel = v.get("selectAction");
    let url = sel.filter(|a| s(a, "type") == "Action.OpenUrl").map(|a| s(a, "url").to_string()).filter(|u| safe_url(u));
    match url {
        Some(u) => el
            .id(SharedString::from(format!("card-select-{id}")))
            .cursor_pointer()
            .on_click(move |_, _, cx| cx.open_url(&u))
            .into_any_element(),
        None => el.into_any_element(),
    }
}

fn safe_url(u: &str) -> bool {
    let l = u.to_ascii_lowercase();
    l.starts_with("https://") || l.starts_with("http://") || l.starts_with("mailto:")
}

/// A stack of elements with their `spacing` / `separator`.
fn elements(list: Option<&Value>, ctx: &Ctx, depth: usize, cx: &mut App) -> Div {
    let mut col = div().flex().flex_col().min_w_0().w_full();
    if depth > MAX_DEPTH {
        return col;
    }
    let mut first = true;
    for el in list.and_then(Value::as_array).into_iter().flatten() {
        if !visible(&ctx.key, el) {
            continue;
        }
        let Some(built) = element(el, ctx, depth, cx) else { continue };
        let mut wrap = div().min_w_0().w_full();
        if !first {
            let sp = spacing_px(s(el, "spacing"));
            if truthy(el, "separator") {
                wrap = wrap
                    .mt(px(sp / 2.))
                    .pt(px(sp / 2.))
                    .border_t_1()
                    .border_color(c::border_strong());
            } else {
                wrap = wrap.mt(px(sp));
            }
        }
        first = false;
        col = col.child(wrap.child(built));
    }
    col
}

fn element(el: &Value, ctx: &Ctx, depth: usize, cx: &mut App) -> Option<AnyElement> {
    Some(match s(el, "type") {
        "TextBlock" => text_el(el, cx),
        "RichTextBlock" => rich_text(el, cx),
        "Container" => {
            let mut d = elements(el.get("items"), ctx, depth + 1, cx);
            if let Some(bg) = style_bg(s(el, "style")) {
                d = d.bg(bg).rounded(px(6.)).p(px(8.));
            }
            wrap_select(el, d, &format!("{}-{}", ctx.key, depth), cx)
        }
        "ColumnSet" => column_set(el, ctx, depth, cx),
        "FactSet" => fact_set(el, cx),
        "Image" => image_el(el, cx),
        "ImageSet" => {
            let size = s(el, "imageSize");
            let mut row = div().flex().flex_wrap().gap(px(6.));
            for im in el.get("images").and_then(Value::as_array).into_iter().flatten() {
                let mut im = im.clone();
                if let Some(o) = im.as_object_mut() {
                    if !o.contains_key("size") && !size.is_empty() {
                        o.insert("size".into(), Value::String(size.to_string()));
                    } else if !o.contains_key("size") {
                        o.insert("size".into(), Value::String("medium".into()));
                    }
                }
                row = row.child(image_el(&im, cx));
            }
            row.into_any_element()
        }
        "ActionSet" => return actions(el.get("actions"), ctx, &ctx.key, cx).map(|a| a.into_any_element()),
        // Inputs need the bot invoke; unknown elements show their fallback.
        _ => {
            let fb = el.get("fallback").and_then(Value::as_str).unwrap_or("");
            let fb = if fb.is_empty() || fb == "drop" { s(el, "fallbackText") } else { fb };
            if fb.is_empty() {
                return None;
            }
            div().text_color(c::text_faint()).child(fb.to_string()).into_any_element()
        }
    })
}

fn text_el(el: &Value, cx: &mut App) -> AnyElement {
    let t = s(el, "text");
    let mut html = markup_html(t);
    if matches!(lower(s(el, "weight")).as_str(), "bolder") {
        html = html.replacen("<p>", "<p><b>", 1).replacen("</p>", "</b></p>", 1);
    }
    let mut d = div()
        .min_w_0()
        .w_full()
        .text_size(px(text_px(s(el, "size"))))
        .text_color(text_color(s(el, "color"), truthy(el, "isSubtle")));
    if lower(s(el, "weight")) == "lighter" {
        d = d.text_color(c::text_muted());
    }
    d = match lower(s(el, "horizontalAlignment")).as_str() {
        "center" => d.text_center(),
        "right" => d.text_right(),
        _ => d,
    };
    if !truthy(el, "wrap") {
        d = d.whitespace_nowrap().overflow_hidden().text_ellipsis();
    } else if let Some(n) = el.get("maxLines").and_then(Value::as_u64).filter(|n| *n > 0) {
        d = d.line_clamp(n as usize).overflow_hidden();
    }
    d.child(crate::html::render(&html, cx)).into_any_element()
}

fn rich_text(el: &Value, cx: &mut App) -> AnyElement {
    let mut html = String::from("<p>");
    for run in el.get("inlines").and_then(Value::as_array).into_iter().flatten() {
        let (text, mut r) = match run {
            Value::String(t) => (t.as_str(), String::new()),
            o => (s(o, "text"), String::new()),
        };
        let mut piece = esc(text).replace('\n', "<br>");
        let url = run.get("selectAction").map(|a| s(a, "url")).unwrap_or("");
        if truthy(run, "italic") {
            piece = format!("<i>{piece}</i>");
        }
        if lower(s(run, "weight")) == "bolder" {
            piece = format!("<b>{piece}</b>");
        }
        if truthy(run, "strikethrough") {
            piece = format!("<s>{piece}</s>");
        }
        if truthy(run, "underline") {
            piece = format!("<u>{piece}</u>");
        }
        if safe_url(url) {
            piece = format!("<a href=\"{}\">{piece}</a>", esc(url));
        }
        r.push_str(&piece);
        html.push_str(&r);
    }
    html.push_str("</p>");
    div()
        .min_w_0()
        .w_full()
        .text_size(px(text_px(s(el, "size"))))
        .child(crate::html::render(&html, cx))
        .into_any_element()
}

fn column_set(el: &Value, ctx: &Ctx, depth: usize, cx: &mut App) -> AnyElement {
    let cols: Vec<&Value> = el
        .get("columns")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|c| visible(&ctx.key, c))
        .collect();
    let total: f32 = cols.iter().filter_map(|c| if let Width::Weight(w) = column_width(c) { Some(w) } else { None }).sum();
    let mut row = div().flex().flex_row().gap(px(10.)).min_w_0().w_full();
    if let Some(bg) = style_bg(s(el, "style")) {
        row = row.bg(bg).rounded(px(6.)).p(px(8.));
    }
    for col in cols {
        let mut d = elements(col.get("items"), ctx, depth + 1, cx).min_w_0();
        if let Some(bg) = style_bg(s(col, "style")) {
            d = d.bg(bg).rounded(px(6.)).p(px(8.));
        }
        d = match column_width(col) {
            Width::Auto => d.flex_none().w_auto(),
            Width::Px(p) => d.flex_none().w(px(p)),
            Width::Stretch => d.flex_1(),
            Width::Weight(w) if total > 0. => d.w(relative(w / total)).flex_shrink(1.),
            Width::Weight(_) => d.flex_1(),
        };
        row = row.child(wrap_select(col, d, &format!("{}-c{}", ctx.key, depth), cx));
    }
    row.into_any_element()
}

fn fact_set(el: &Value, cx: &mut App) -> AnyElement {
    let mut rows = div().flex().flex_col().gap(px(3.)).w_full();
    for f in el.get("facts").and_then(Value::as_array).into_iter().flatten() {
        rows = rows.child(
            div()
                .flex()
                .gap(px(12.))
                .child(
                    div()
                        .flex_none()
                        .min_w(px(90.))
                        .max_w(px(180.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(crate::html::render(&markup_html(s(f, "title")), cx)),
                )
                .child(div().flex_1().min_w_0().child(crate::html::render(&markup_html(s(f, "value")), cx))),
        );
    }
    rows.into_any_element()
}

fn image_el(el: &Value, cx: &mut App) -> AnyElement {
    let url = s(el, "url");
    let (w, h) = image_px(el);
    let person = lower(s(el, "style")) == "person";
    let radius = |d: Div, size: f32| if person { d.rounded(px(size / 2.)) } else { d.rounded(px(4.)) };
    let side = w.or(h);
    let stretch = side.is_none();
    let mut frame = div().flex_none().overflow_hidden();
    frame = match (w, h) {
        (Some(w), Some(h)) => frame.w(px(w)).h(px(h)),
        (Some(w), None) => frame.w(px(w)),
        (None, Some(h)) => frame.h(px(h)),
        (None, None) => frame.w_full().flex_shrink(1.),
    };
    frame = radius(frame, side.unwrap_or(40.));
    frame = match lower(s(el, "horizontalAlignment")).as_str() {
        "center" => frame.mx_auto(),
        "right" => frame.ml_auto(),
        _ => frame,
    };
    match picture(url, cx) {
        Some(path) => {
            let mut i = img(path);
            i = match (w, h) {
                (None, None) => i.w_full().max_h(px(280.)),
                (Some(_), None) => i.w_full(),
                (None, Some(_)) => i.h_full(),
                _ => i.size_full().object_fit(ObjectFit::Cover),
            };
            frame.child(i).into_any_element()
        }
        None => {
            let alt = s(el, "altText");
            let mut ph = frame
                .bg(c::hover())
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(theme::TEXT_XS))
                .text_color(c::text_faint())
                .child(if alt.is_empty() { "Bild".to_string() } else { alt.to_string() });
            if stretch {
                ph = ph.h(px(120.));
            }
            ph.into_any_element()
        }
    }
}

/// A row of buttons; `None` when there are none to show.
fn actions(list: Option<&Value>, ctx: &Ctx, key: &str, cx: &mut App) -> Option<Div> {
    let list: Vec<&Value> = list
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|a| visible(&ctx.key, a))
        .collect();
    if list.is_empty() {
        return None;
    }
    let mut row = div().flex().flex_wrap().gap(px(6.)).mt(px(10.));
    let mut shown = Vec::new();
    for (i, a) in list.iter().enumerate() {
        let id = SharedString::from(format!("card-act-{key}-{i}"));
        let title = {
            let t = s(a, "title");
            if t.is_empty() { "Aktion" } else { t }.to_string()
        };
        let kind = s(a, "type").to_string();
        let mut b = div()
            .id(id.clone())
            .flex_none()
            .px(px(10.))
            .py(px(4.))
            .rounded(px(5.))
            .border_1()
            .border_color(rgb(0x2A2E36))
            .text_size(px(theme::TEXT_SM));
        b = match lower(s(a, "style")).as_str() {
            "positive" => b.bg(c::accent()).text_color(c::on_accent()).border_color(c::accent()),
            "destructive" => b.text_color(c::danger()),
            _ => b.text_color(c::link()),
        };
        match kind.as_str() {
            "Action.OpenUrl" if safe_url(s(a, "url")) => {
                let url = s(a, "url").to_string();
                b = b.cursor_pointer().hover(|s| s.opacity(0.85)).child(title).on_click(move |_, _, cx| cx.open_url(&url));
            }
            "Action.ToggleVisibility" => {
                let targets = toggle_targets(a);
                let defaults = ctx.defaults.clone();
                let card_key = ctx.key.clone();
                b = b.cursor_pointer().hover(|s| s.opacity(0.85)).child(title).on_click(move |_, _, cx| {
                    {
                        let mut st = ui_state();
                        for (id, set) in &targets {
                            let k = format!("{card_key}#{id}");
                            let cur = st.visible.get(&k).copied().unwrap_or_else(|| defaults.get(id).copied().unwrap_or(true));
                            st.visible.insert(k, set.unwrap_or(!cur));
                        }
                    }
                    bump(cx);
                });
            }
            "Action.ShowCard" => {
                let k = format!("{key}#show#{i}");
                let open = ui_state().open.contains(&k);
                b = b
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.85))
                    .child(format!("{title} {}", if open { "▴" } else { "▾" }))
                    .on_click({
                        let k = k.clone();
                        move |_, _, cx| {
                            {
                                let mut st = ui_state();
                                if !st.open.remove(&k) {
                                    st.open.insert(k.clone());
                                }
                            }
                            bump(cx);
                        }
                    });
                if open {
                    if let Some(inner) = a.get("card") {
                        shown.push((k, inner.clone()));
                    }
                }
            }
            // Submit / Execute and anything unknown: needs the bot invoke.
            _ => {
                b = b
                    .opacity(0.5)
                    .cursor_not_allowed()
                    .child(title)
                    .tooltip(|window, cx| component::tooltip::Tooltip::new("In Teams öffnen").build(window, cx));
            }
        }
        row = row.child(b);
    }
    let mut out = div().flex().flex_col().min_w_0().w_full().child(row);
    for (k, inner) in shown {
        let c2 = Ctx { key: ctx.key.clone(), defaults: ctx.defaults };
        let mut box_ = div()
            .mt(px(8.))
            .p(px(8.))
            .rounded(px(6.))
            .bg(c::composer())
            .border_1()
            .border_color(c::border())
            .child(elements(inner.get("body"), &c2, 1, cx));
        if let Some(a) = actions(inner.get("actions"), &c2, &k, cx) {
            box_ = box_.child(a);
        }
        out = out.child(box_);
    }
    Some(out)
}

/// `(elementId, Some(isVisible) | None = toggle)` of a ToggleVisibility.
fn toggle_targets(a: &Value) -> Vec<(String, Option<bool>)> {
    a.get("targetElements")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|t| match t {
            Value::String(id) => Some((id.clone(), None)),
            o => Some((o.get("elementId")?.as_str()?.to_string(), o.get("isVisible").and_then(Value::as_bool))),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    // (not `super::*`: gpui_kit exports its own `test` macro)
    use super::{
        Width, body_is_placeholder, column_width, image_px, markup_html, preview, text_px, to_adaptive, toggle_targets,
    };
    use crate::model::{CardJson, Message};
    use serde_json::json;

    fn adaptive(content: serde_json::Value) -> CardJson {
        CardJson { content_type: "application/vnd.microsoft.card.adaptive".into(), content }
    }

    /// Shaped like a Power Automate workflow post.
    fn workflow() -> CardJson {
        adaptive(json!({"type": "AdaptiveCard", "version": "1.5", "body": [
            {"type": "TextBlock", "text": "**Build** _fertig_", "size": "Medium", "weight": "Bolder", "wrap": true},
            {"type": "FactSet", "facts": [{"title": "Branch", "value": "main"}]},
            {"type": "Image", "url": "https://example.invalid/a.png", "size": "Small", "style": "Person"}
        ], "actions": [{"type": "Action.OpenUrl", "title": "Öffnen", "url": "https://example.invalid/run/1"}]}))
    }

    #[test]
    fn adaptive_passes_through_and_string_content_parses() {
        assert!(to_adaptive(&workflow()).is_some());
        let s = adaptive(json!("{\"type\":\"AdaptiveCard\",\"body\":[]}"));
        assert_eq!(to_adaptive(&s).unwrap()["type"], "AdaptiveCard");
        assert!(to_adaptive(&adaptive(json!(5))).is_none());
        let other = CardJson { content_type: "application/vnd.microsoft.card.signin".into(), content: json!({}) };
        assert!(to_adaptive(&other).is_none());
    }

    #[test]
    fn hero_cards_become_adaptive() {
        let hero = CardJson {
            content_type: "application/vnd.microsoft.card.hero".into(),
            content: json!({"title": "T", "subtitle": "S", "text": "X",
                "images": [{"url": "https://example.invalid/i.png"}],
                "buttons": [{"type": "openUrl", "title": "Go", "value": "https://example.invalid"},
                            {"type": "imBack", "title": "Say", "value": "hi"}]}),
        };
        let a = to_adaptive(&hero).unwrap();
        assert_eq!(a["body"].as_array().unwrap().len(), 4);
        assert_eq!(a["actions"][0]["type"], "Action.OpenUrl");
        assert_eq!(a["actions"][1]["type"], "Action.Submit");
        assert_eq!(preview(&[hero]), "T");
    }

    #[test]
    fn o365_connector_cards_become_adaptive() {
        let card = CardJson {
            content_type: "application/vnd.microsoft.teams.card.o365connector".into(),
            content: json!({"title": "Deploy", "sections": [{"activityTitle": "Jenkins",
                "facts": [{"name": "Env", "value": "prod"}]}],
                "potentialAction": [{"@type": "OpenUri", "name": "Log",
                    "targets": [{"os": "default", "uri": "https://example.invalid/log"}]}]}),
        };
        let a = to_adaptive(&card).unwrap();
        assert_eq!(a["actions"][0]["url"], "https://example.invalid/log");
        assert_eq!(a["body"][1]["items"][1]["type"], "FactSet");
        assert_eq!(preview(&[card]), "Deploy");
    }

    #[test]
    fn previews_use_the_first_text_or_karte() {
        assert_eq!(preview(&[workflow()]), "Build fertig");
        let nested = adaptive(json!({"body": [{"type": "Container", "items": [
            {"type": "ColumnSet", "columns": [{"items": [{"type": "TextBlock", "text": "tief\ndrin"}]}]}]}]}));
        assert_eq!(preview(&[nested]), "tief drin");
        assert_eq!(preview(&[adaptive(json!({"body": [{"type": "Image", "url": "x"}]}))]), "Karte");
        assert_eq!(preview(&[]), "Karte");
    }

    #[test]
    fn markup_lite() {
        assert_eq!(markup_html("a **b** c"), "<p>a <b>b</b> c</p>");
        assert_eq!(markup_html("_x_ y"), "<p><i>x</i> y</p>");
        assert_eq!(markup_html("snake_case_name"), "<p>snake_case_name</p>");
        assert_eq!(markup_html("[l](https://e.invalid/?a=1&b=2)"), "<p><a href=\"https://e.invalid/?a=1&amp;b=2\">l</a></p>");
        assert_eq!(markup_html("[l](javascript:x)"), "<p>[l](javascript:x)</p>");
        assert_eq!(markup_html("<b>&"), "<p>&lt;b&gt;&amp;</p>");
        assert_eq!(markup_html("a\nb"), "<p>a<br>b</p>");
        assert_eq!(markup_html("2 ** 3"), "<p>2 ** 3</p>");
    }

    #[test]
    fn column_widths() {
        assert_eq!(column_width(&json!({"width": "auto"})), Width::Auto);
        assert_eq!(column_width(&json!({"width": "stretch"})), Width::Stretch);
        assert_eq!(column_width(&json!({})), Width::Stretch);
        assert_eq!(column_width(&json!({"width": 2})), Width::Weight(2.));
        assert_eq!(column_width(&json!({"width": "50px"})), Width::Px(50.));
        assert_eq!(column_width(&json!({"width": "3"})), Width::Weight(3.));
    }

    #[test]
    fn sizes() {
        assert_eq!(image_px(&json!({"size": "Small"})), (Some(40.), Some(40.)));
        assert_eq!(image_px(&json!({"size": "stretch"})), (None, None));
        assert_eq!(image_px(&json!({"width": "64px"})), (Some(64.), None));
        assert!(text_px("ExtraLarge") > text_px("Large") && text_px("Large") > text_px("default"));
    }

    #[test]
    fn toggle_visibility_targets() {
        let a = json!({"targetElements": ["a", {"elementId": "b", "isVisible": false}]});
        assert_eq!(toggle_targets(&a), vec![("a".to_string(), None), ("b".to_string(), Some(false))]);
    }

    #[test]
    fn card_only_message_has_no_visible_body() {
        let m = Message { text: "Sent a card".into(), cards: vec![workflow()], ..Default::default() };
        assert!(body_is_placeholder(&m));
        let m2 = Message { html: "<p>Hallo</p>".into(), text: "Hallo".into(), cards: vec![workflow()], ..Default::default() };
        assert!(!body_is_placeholder(&m2));
        assert!(!body_is_placeholder(&Message::default()));
    }
}
