// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Messages as the Teams clients show them: formatted text, reactions,
//! edits and deletions, and call events in the timeline.

use anyhow::{Context, Result};

use super::client::TeamsClient;

/// One reaction pill on a message: the reactions sharing an emoji whatever
/// their skin tone (Teams' `diverseEmotions` item).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Reaction {
    /// Teams' common key, e.g. `like`, `heart` (`-tone{n}` dropped).
    pub key: String,
    /// The emoji to show.
    pub emoji: String,
    pub count: usize,
    /// Whether we reacted with this one.
    pub mine: bool,
    /// The exact keys the pill shows, at most three (Teams' `Ne`).
    pub variants: Vec<String>,
    /// How many exact keys there are (for Teams' width estimate).
    pub kinds: usize,
    /// The exact key we reacted with, if any (removing deletes that one).
    pub my_key: String,
    /// Who reacted, newest first.
    pub users: Vec<Reactor>,
}

/// Someone who reacted with an emoji.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Reactor {
    pub mri: String,
    /// Their display name, once known.
    pub name: String,
    /// The exact key, with its skin tone.
    pub key: String,
    /// When, in epoch milliseconds.
    pub time: i64,
    /// Whether this is us.
    pub me: bool,
}

/// The variants a pill shows (Teams' `Ne`): the first three in arrival
/// order; when there are more and ours has a skin tone, the first one
/// without a tone gives way.
fn shown_variants(all: &[String], mine: &str) -> Vec<String> {
    let toned = |k: &str| common_key(k) != k;
    let mut out = all.to_vec();
    if all.len() > 3
        && !mine.is_empty()
        && toned(mine)
        && let Some(i) = all.iter().position(|k| !toned(k))
        && i < 3
    {
        out.remove(i);
    }
    out.truncate(3);
    out
}

/// Teams' common key of an emoticon id: without a final `-tone{digit}`,
/// with 1 to 40 characters before it (`/^(.{1,40})-tone\d$/`).
pub fn common_key(key: &str) -> &str {
    match key
        .strip_suffix(|c: char| c.is_ascii_digit())
        .and_then(|k| k.strip_suffix("-tone"))
    {
        Some(base) if !base.is_empty() && base.chars().count() <= 40 => base,
        _ => key,
    }
}

/// One card in a message: its content type (Teams' supported set, e.g.
/// `application/vnd.microsoft.card.adaptive`) and its JSON content.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Card {
    pub content_type: String,
    pub content: serde_json::Value,
    #[serde(default)]
    pub app_id: String,
    /// An app's link card (Teams' `app-preview-card` ids): drawn with the
    /// app's name and icon over it.
    #[serde(default)]
    pub link_card: bool,
    #[serde(default)]
    pub app_name: String,
    #[serde(default)]
    pub app_icon: String,
}

/// The person a bot message was sent for (`properties.onbehalfof`, an
/// array or its JSON text): the first entry's displayName.
pub fn on_behalf_of_name(v: Option<&serde_json::Value>) -> String {
    on_behalf_of_field(v, "displayName")
}

/// The person a bot message was sent for: the first entry's MRI, which the
/// views mask their name by (a meeting that hides attendees' names;
/// TASK-0642, Codex).
pub fn on_behalf_of_mri(v: Option<&serde_json::Value>) -> String {
    on_behalf_of_field(v, "mri")
}

fn on_behalf_of_field(v: Option<&serde_json::Value>, key: &str) -> String {
    let list = match v {
        Some(serde_json::Value::String(t)) => {
            serde_json::from_str::<serde_json::Value>(t).unwrap_or_default()
        }
        Some(other) => other.clone(),
        None => return String::new(),
    };
    list.as_array()
        .and_then(|a| a.first())
        .and_then(|e| e.get(key))
        .and_then(|d| d.as_str())
        .unwrap_or_default()
        .to_string()
}

/// The SWIFT payload of a `RichText/Media_Card` message: `<Swift b64="…"/>`
/// (base64 UTF-8 JSON), else the first text child of `<URIObject>` when it
/// is JSON (Teams 49385). Element and attribute names match case-
/// insensitively.
pub fn swift_payload(content: &str) -> Option<serde_json::Value> {
    use base64::Engine;
    let lower = content.to_ascii_lowercase();
    if let Some(i) = lower.find("<swift") {
        let tag_end = lower[i..].find('>').map(|e| i + e)?;
        let tag = &content[i..tag_end];
        let tag_lower = &lower[i..tag_end];
        if let Some(a) = tag_lower.find("b64=") {
            let rest = &tag[a + 4..];
            let quote = rest.chars().next()?;
            if quote == '"' || quote == '\'' {
                let value = &rest[1..];
                let end = value.find(quote)?;
                let b64: String = value[..end]
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(b64.as_bytes())
                    .or_else(|_| {
                        base64::engine::general_purpose::STANDARD_NO_PAD
                            .decode(b64.trim_end_matches('=').as_bytes())
                    })
                    .ok()?;
                return serde_json::from_slice(&bytes).ok();
            }
        }
    }
    // The fallback: <URIObject …>{json}</URIObject> (escaped or URI-encoded).
    let start = lower.find("<uriobject")?;
    let open_end = lower[start..].find('>').map(|e| start + e + 1)?;
    let close = lower[open_end..]
        .find('<')
        .map(|e| open_end + e)
        .unwrap_or(content.len());
    let text = super::strip_html(content[open_end..close].trim());
    if text.trim_start().starts_with('{') {
        return serde_json::from_str(&text).ok();
    }
    let decoded = crate::text::percent_decode(&text);
    decoded
        .trim_start()
        .starts_with('{')
        .then(|| serde_json::from_str(&decoded).ok())
        .flatten()
}

/// How deep a card's JSON may nest (objects and arrays) before the rest is
/// left out: about 24 levels of containers or columns inside each other,
/// well past what a card's designer makes, and a bound for the card
/// renderer, which builds an item per level (Q25 preview #29).
pub const MAX_CARD_JSON_DEPTH: usize = 48;

/// A card's content with anything nested past [`MAX_CARD_JSON_DEPTH`]
/// emptied (an object or array that deep keeps its place, empty).
pub fn bounded_card(mut card: serde_json::Value) -> serde_json::Value {
    fn prune(v: &mut serde_json::Value, depth: usize) {
        match v {
            serde_json::Value::Array(a) if depth >= MAX_CARD_JSON_DEPTH => a.clear(),
            serde_json::Value::Object(o) if depth >= MAX_CARD_JSON_DEPTH => o.clear(),
            serde_json::Value::Array(a) => a.iter_mut().for_each(|x| prune(x, depth + 1)),
            serde_json::Value::Object(o) => o.values_mut().for_each(|x| prune(x, depth + 1)),
            _ => {}
        }
    }
    prune(&mut card, 0);
    card
}

/// The cards of a SWIFT payload, its text, and whether it is a carousel.
pub fn swift_cards(swift: &serde_json::Value) -> (Vec<Card>, String, bool) {
    let cards = swift
        .get("attachments")
        .and_then(|a| a.as_array())
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let content_type = a.get("contentType")?.as_str()?.to_string();
            let content = match a.get("content")? {
                serde_json::Value::String(s) => serde_json::from_str(s).unwrap_or_default(),
                v => v.clone(),
            };
            Some(Card {
                content_type,
                content: bounded_card(content),
                app_id: a
                    .get("appId")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                ..Default::default()
            })
        })
        .collect();
    let text = swift
        .get("text")
        .and_then(|t| t.as_str())
        .unwrap_or_default()
        .to_string();
    let carousel = swift.get("type").and_then(|t| t.as_str()) == Some("message/card.carousel");
    (cards, text, carousel)
}

/// The announcement banner card's content type.
pub const ANNOUNCEMENT_BANNER: &str =
    "application/vnd.microsoft.teams.messaging-announcementBanner";

/// A channel announcement's banner (Teams' announcementBanner card with the
/// post's `title`): the headline over a colour scheme ("0".."11") or a
/// picture.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Announcement {
    pub title: String,
    pub color_theme: String,
    /// The cropped picture (AMS) and its size, when it has one.
    pub image_url: String,
    pub image_width: u32,
    pub image_height: u32,
    pub image_alt: String,
    /// The picture's cached file (file://), filled in by the client.
    #[serde(default)]
    pub image_local: String,
}

/// The announcement of a post, as Teams reads it (async-entry `Jt`/`fn`):
/// the banner card's `content.imageData.colorTheme` or `content.colorTheme`,
/// `content.imageData.croppedImage` for a picture, and `properties.title`.
pub fn announcement_from(props: Option<&serde_json::Value>) -> Option<Announcement> {
    let props = props?;
    let raw = props.get("cards")?;
    let list: serde_json::Value = match raw {
        serde_json::Value::String(s) => serde_json::from_str(s).ok()?,
        other => other.clone(),
    };
    let card = list
        .as_array()?
        .iter()
        .find(|c| c.get("contentType").and_then(|t| t.as_str()) == Some(ANNOUNCEMENT_BANNER))?;
    let content = match card.get("content") {
        Some(serde_json::Value::String(s)) => serde_json::from_str(s).unwrap_or_default(),
        Some(v) => v.clone(),
        None => serde_json::Value::Null,
    };
    let str_at = |p: &str| {
        content
            .pointer(p)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let num_at = |p: &str| {
        content
            .pointer(p)
            .and_then(|v| {
                v.as_u64()
                    .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
            })
            .unwrap_or(0) as u32
    };
    let theme = {
        let t = str_at("/imageData/colorTheme");
        if t.is_empty() {
            str_at("/colorTheme")
        } else {
            t
        }
    };
    Some(Announcement {
        title: props
            .get("title")
            .and_then(|t| t.as_str())
            .unwrap_or_default()
            .to_string(),
        color_theme: if theme.is_empty() { "0".into() } else { theme },
        image_url: str_at("/imageData/croppedImage/src"),
        image_width: num_at("/imageData/croppedImage/imageWidth"),
        image_height: num_at("/imageData/croppedImage/imageHeight"),
        image_alt: str_at("/imageData/croppedImage/imageAltText"),
        image_local: String::new(),
    })
}

/// Cards inside a `RichText/Html` message (`properties.cards`, a JSON string
/// of `[{cardClientId, contentType, content, appId?}]`). The announcement
/// banner isn't one: it is the post's header (`announcement_from`).
pub fn property_cards(props: Option<&serde_json::Value>) -> Vec<Card> {
    let Some(raw) = props.and_then(|p| p.get("cards")) else {
        return Vec::new();
    };
    let parsed;
    let list = match raw {
        serde_json::Value::String(s) => {
            parsed = serde_json::from_str::<serde_json::Value>(s).unwrap_or_default();
            &parsed
        }
        other => other,
    };
    list.as_array()
        .into_iter()
        .flatten()
        .filter(|c| c.get("contentType").and_then(|t| t.as_str()) != Some(ANNOUNCEMENT_BANNER))
        .filter_map(|c| {
            Some(Card {
                content_type: c.get("contentType")?.as_str()?.to_string(),
                content: match c.get("content")? {
                    serde_json::Value::String(s) => serde_json::from_str(s).unwrap_or_default(),
                    v => v.clone(),
                },
                app_id: c
                    .get("appId")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                link_card: super::link_unfurl::is_link_card(
                    c.get("cardClientId")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default(),
                ),
                app_name: c
                    .get("appName")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                app_icon: super::tabs::https_only(
                    c.get("appIcon")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default(),
                ),
            })
        })
        .collect()
}

/// A quoted message at the top of a reply (Teams' Reply with quote): the
/// `<blockquote itemtype="http://schema.skype.com/Reply">` card.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Quote {
    /// The quoted message's id (also its arrival time in ms).
    pub message_id: String,
    pub sender_mri: String,
    pub sender_name: String,
    /// Plain text of the quoted message.
    pub preview: String,
}

/// A forwarded message inside a message (Teams' forward card): the
/// `<blockquote itemtype="http://schema.skype.com/Forward">` and its
/// `properties.originalMessageContext`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Forwarded {
    pub sender_mri: String,
    /// Filled in from the person's name when known.
    pub sender_name: String,
    pub arrival_ms: i64,
    pub message_id: String,
    pub thread_id: String,
    pub parent_id: String,
    /// The original's sanitised HTML and plain text.
    pub html: String,
    pub text: String,
    pub deleted: bool,
}

/// Split Teams' forward blockquote off a message's HTML, using the
/// message's `originalMessageContext` (the card needs the original's id,
/// sender and time; without them the blockquote stays ordinary HTML).
pub fn split_forward(
    content: &str,
    props: Option<&serde_json::Value>,
) -> (Option<Forwarded>, String) {
    const START: &str = "<blockquote itemtype=\"http://schema.skype.com/Forward\">";
    let Some(start) = content.find(START) else {
        return (None, content.to_string());
    };
    let inner_start = start + START.len();
    let Some(end) = content[inner_start..]
        .rfind("</blockquote>")
        .map(|i| inner_start + i)
    else {
        return (None, content.to_string());
    };
    let ctx: serde_json::Value = match props.and_then(|p| p.get("originalMessageContext")) {
        Some(serde_json::Value::String(s)) => serde_json::from_str(s).unwrap_or_default(),
        Some(v) => v.clone(),
        None => serde_json::Value::Null,
    };
    let get = |k: &str| {
        ctx.get(k)
            .map(|v| {
                v.as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| v.to_string())
            })
            .unwrap_or_default()
    };
    let (sender, message_id) = (get("originalSender"), get("messageId"));
    let arrival_ms = ctx
        .get("originalSentTime")
        // Epoch ms, or (as the service writes it) an ISO time.
        .and_then(|t| {
            t.as_i64().or_else(|| {
                let s = t.as_str()?;
                s.parse()
                    .ok()
                    .or_else(|| crate::clock::parse_instant(s).map(crate::clock::millis))
            })
        })
        .unwrap_or(0);
    if sender.is_empty() || message_id.is_empty() || arrival_ms == 0 {
        return (None, content.to_string());
    }
    let inner = &content[inner_start..end];
    let fwd = Forwarded {
        sender_mri: sender.clone(),
        sender_name: cached_name(&sender).unwrap_or_default(),
        arrival_ms,
        message_id,
        thread_id: get("originalThreadId"),
        parent_id: get("parentMessageId"),
        html: sanitize_html(inner),
        text: super::strip_html(inner).trim().to_string(),
        deleted: ctx
            .get("isDeleted")
            .and_then(|d| d.as_bool())
            .unwrap_or(false),
    };
    let rest = format!(
        "{}{}",
        &content[..start],
        &content[end + "</blockquote>".len()..]
    );
    (Some(fwd), rest)
}

/// Split a Teams quote card off the start of a message's HTML.
pub fn split_quote(content: &str) -> (Option<Quote>, String) {
    let Some(start) = content.find("<blockquote") else {
        return (None, content.to_string());
    };
    let Some(open_end) = content[start..].find('>').map(|i| start + i + 1) else {
        return (None, content.to_string());
    };
    let open = &content[start..open_end];
    if !open.contains("schema.skype.com/Reply") {
        return (None, content.to_string());
    }
    let Some(close) = content[open_end..]
        .find("</blockquote>")
        .map(|i| open_end + i)
    else {
        return (None, content.to_string());
    };
    let inner = &content[open_end..close];
    let message_id = attr(open, "itemid").unwrap_or_default();
    let (sender_mri, sender_name) = match inner.find("<strong") {
        Some(i) => {
            let tag_end = inner[i..]
                .find('>')
                .map(|j| i + j + 1)
                .unwrap_or(inner.len());
            let name_end = inner[tag_end..]
                .find("</strong>")
                .map(|j| tag_end + j)
                .unwrap_or(tag_end);
            (
                attr(&inner[i..tag_end], "itemid").unwrap_or_default(),
                super::strip_html(&inner[tag_end..name_end])
                    .trim()
                    .to_string(),
            )
        }
        None => (String::new(), String::new()),
    };
    let preview = match inner.find("itemprop=\"preview\"") {
        Some(i) => {
            let body = inner[i..]
                .find('>')
                .map(|j| i + j + 1)
                .unwrap_or(inner.len());
            let end = inner[body..]
                .find("</p>")
                .map(|j| body + j)
                .unwrap_or(inner.len());
            super::strip_html(&inner[body..end]).trim().to_string()
        }
        None => String::new(),
    };
    let rest = format!(
        "{}{}",
        &content[..start],
        content[close + "</blockquote>".len()..].trim_start_matches('\n')
    );
    (
        Some(Quote {
            message_id,
            sender_mri,
            sender_name,
            preview,
        }),
        rest,
    )
}

/// Teams' quote card HTML for a reply, as the client sends it: the reply's
/// paragraphs follow directly (the service puts a newline between them).
pub fn quote_html(q: &Quote) -> String {
    format!(
        "<blockquote itemscope itemtype=\"http://schema.skype.com/Reply\" itemid=\"{id}\"><strong itemprop=\"mri\" itemid=\"{mri}\">{name}</strong><span itemprop=\"time\" itemid=\"{id}\"></span><p itemprop=\"preview\">{preview}</p></blockquote>",
        id = escape(&q.message_id.replace('&', "&amp;")),
        mri = escape(&q.sender_mri.replace('&', "&amp;")),
        name = escape(&q.sender_name.replace('&', "&amp;")),
        preview = escape(&q.preview.replace('&', "&amp;"))
    )
}

/// Teams' `properties.qtdMsgs` for a reply: the quoted references as a
/// JSON string.
pub fn quoted_messages_property(q: &Quote) -> String {
    let time: serde_json::Value = q
        .message_id
        .parse::<i64>()
        .map(serde_json::Value::from)
        .unwrap_or(serde_json::Value::Null);
    serde_json::json!([{ "messageId": q.message_id, "sender": q.sender_mri, "time": time, "replyChainId": null }]).to_string()
}

/// An inline image in a message.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InlineImage {
    /// AMS object id (safe for a file name).
    pub id: String,
    /// The AMS view URL (needs the Skype token).
    pub url: String,
    pub width: u32,
    pub height: u32,
    /// Filled in by the client once cached locally.
    pub local_path: String,
}

/// A GIF or sticker in a message (Teams' fun picker sends both as a plain
/// `<img>`: GIFs straight from GIPHY's media hosts, stickers from Teams'
/// public CDN with `itemtype=".../Sticker"`). They load without our token.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MessageMedia {
    /// "gif" or "sticker".
    pub kind: String,
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub alt: String,
}

/// A video clip in a message (Teams' `<video itemtype="…/AMSVideo">`: a
/// clip recorded in Teams, stored in the media store and transcoded there).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VideoClip {
    /// The media-store object id (safe for a file name).
    pub id: String,
    /// Its playable MP4 (`…/views/video`; needs the Skype token).
    pub url: String,
    /// Its poster picture (`…/views/thumbnail`).
    pub thumb_url: String,
    /// Its length in seconds (`data-duration`, ISO 8601).
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    /// The poster once cached locally (filled in by the client).
    pub thumb_local: String,
}

/// One part of a message's flow: a picture (`pic`, its index in `images`
/// followed by `media`), a video clip (`video`, its index in `videos`) or
/// text (`html`).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FlowPart {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pic: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<usize>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub html: String,
    /// A quote (`<blockquote>`): its HTML, drawn in Teams' quote box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote: Option<String>,
    /// A code block (`<pre class="language-…">`): its text, drawn as
    /// Teams' code card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<CodeBlock>,
    /// A Loop link Teams unfurls in place (an agent's answer:
    /// `<a itemtype="http://schema.skype.com/FluidAutoEmbedLink" href=…>`,
    /// Teams' FluidEmbedDeserializer `_unfurlAutoEmbedLink`): the
    /// component's link, drawn as the Loop card where the link was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_url: Option<String>,
}

/// A code block in a message.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CodeBlock {
    /// The language id (`plaintext`, `javascript`, …).
    pub lang: String,
    /// Teams' code block header (language, Copy) shows: the <pre> came
    /// right after Teams' code block editor marker. A bare <pre> is Teams'
    /// plain box (TASK-0711).
    #[serde(default)]
    pub header: bool,
    /// Its name as Teams shows it ("Plain Text", "JavaScript", …).
    #[serde(default)]
    pub name: String,
    pub text: String,
}

/// Teams' code block languages: (`language-` id, the name shown), as its
/// code block editor lists them (125961).
pub const CODE_LANGUAGES: [(&str, &str); 44] = [
    ("plaintext", "Plain Text"),
    ("bash", "Bash"),
    ("c", "C"),
    ("cpp", "C++"),
    ("csharp", "C#"),
    ("css", "CSS"),
    ("dart", "Dart"),
    ("dockerfile", "DockerFile"),
    ("dos", "DOS"),
    ("go", "Go"),
    ("graphql", "GraphQL"),
    ("html", "HTML"),
    ("http", "HTTP"),
    ("java", "Java"),
    ("javascript", "JavaScript"),
    ("json", "JSON"),
    ("jsp", "JSP"),
    ("jsx", "JSX"),
    ("kotlin", "Kotlin"),
    ("kql", "KQL"),
    ("latex", "LaTeX"),
    ("lisp", "Lisp"),
    ("markdown", "Markdown"),
    ("objectivec", "Objective-C"),
    ("octave", "Octave"),
    ("perl", "Perl"),
    ("php", "PHP"),
    ("powershell", "PowerShell"),
    ("python", "Python"),
    ("r", "R"),
    ("ruby", "Ruby"),
    ("rust", "Rust"),
    ("scala", "Scala"),
    ("scss", "SCSS"),
    ("shell", "Shell"),
    ("sql", "SQL"),
    ("swift", "Swift"),
    ("typescript", "TypeScript"),
    ("vbnet", "VB.NET"),
    ("vbscript", "VBScript"),
    ("verilog", "Verilog"),
    ("vhdl", "VHDL"),
    ("xml", "XML"),
    ("yaml", "YAML"),
];

/// The name Teams shows for a code block's language ("Plain Text" when
/// unknown).
pub fn code_language_name(lang: &str) -> &'static str {
    CODE_LANGUAGES
        .iter()
        .find(|(id, _)| id.eq_ignore_ascii_case(lang))
        .map(|(_, n)| *n)
        .unwrap_or("Plain Text")
}

/// A timeline item.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct MessageView {
    /// The message's version as the chat service gave it (`version`), to
    /// tell a delayed push of an older copy from the one shown (Codex on
    /// #726). Not shown, not kept on disk.
    #[serde(skip)]
    pub version: Option<u64>,
    /// Its link preview was removed (`previewenabled: false`): a pushed
    /// copy doesn't take the preview shown before (Codex on #726).
    #[serde(skip)]
    pub preview_removed: bool,
    pub id: String,
    /// The sender's own id for the message (read receipts refer to it).
    pub client_message_id: String,
    /// "message" or "call".
    pub kind: String,
    pub sender: String,
    pub sender_mri: String,
    /// A bot message Teams marks with its "AI agent" tag (properties.
    /// botPoweredByAI, e.g. a Channel Agent's).
    #[serde(default)]
    pub ai_agent: bool,
    /// The app a bot speaks for (properties.fromAppMetadata.id, a Channel
    /// Agent's own app): Teams draws that app's icon for the sender.
    #[serde(default)]
    pub sender_app: String,
    /// A bot message's suggested actions Teams draws under its text
    /// (properties.suggestedActions, at most 3; Action.Compose with a
    /// Teams.chatMessage: {title, html, mentions [{id, name, mri}]}).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suggested: Vec<serde_json::Value>,
    /// A bot message that asks for feedback (properties.botFeedbackLoopEnabled):
    /// Teams' like / dislike under it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub feedback_loop: bool,
    /// A bot message's kind as Teams logs it (properties.botMetadata's
    /// botTelemetryMessageType, e.g. the Facilitator's "QuestionsSummarization"):
    /// Teams cuts some of them with "see more".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bot_kind: String,
    pub time: String,
    pub mine: bool,
    /// Sanitised HTML for display (a subset Qt renders), "" when deleted.
    pub html: String,
    /// Plain text (search, notifications, accessibility).
    pub text: String,
    pub edited: bool,
    /// Teams' delivery option: "" (standard), "high" (Important) or
    /// "urgent".
    #[serde(default)]
    pub importance: String,
    pub deleted: bool,
    /// Deleted by an admin (properties.adminDelete) or hard-deleted for
    /// data spillage (hardDeleteReason "DataSpillageDeleteMessage" with a
    /// hardDeleteTime): Teams draws it with no picture and never groups it
    /// (318259 `_p`, 212529 `En`; TASK-0615).
    #[serde(default)]
    pub admin_deleted: bool,
    /// When it was last edited (properties.edittime, ms; 0 when not or
    /// unknown): Teams' tooltip "Edited Today at 3:04 PM" (TASK-0616).
    #[serde(default)]
    pub edit_time: i64,
    pub reactions: Vec<Reaction>,
    /// Inline images (Teams' AMS objects), in order.
    pub images: Vec<InlineImage>,
    /// Video clips, in order (shown where they were written, in `flow`).
    #[serde(default)]
    pub videos: Vec<VideoClip>,
    /// GIFs and stickers, shown animated.
    #[serde(default)]
    pub media: Vec<MessageMedia>,
    /// What follows the message's first picture, in order: pictures and
    /// the text between them (Teams keeps each picture where it was
    /// written); `html` then holds the text before it. Empty when the
    /// pictures simply follow the text.
    #[serde(default)]
    pub flow: Vec<FlowPart>,
    /// Your own message as the edit box takes it: its HTML with each
    /// emoticon, custom emoji and picture as an `<img>`, and what each is.
    #[serde(default)]
    pub edit_html: String,
    #[serde(default)]
    pub edit_media: Vec<ComposeMedia>,
    /// Teams' mention highlight: "me", "everyone", "channel", "team" or "".
    #[serde(default)]
    pub mention_kind: String,
    /// The text a quoted reply to this message carries, as Teams builds it.
    #[serde(default)]
    pub quote_text: String,
    /// For call events: "ended" (with duration), "missed" or "started".
    pub call_state: String,
    pub call_seconds: u64,
    /// The call's id (`<callId>`), linking its started and ended events.
    #[serde(default)]
    pub call_id: String,
    /// A Meet now call (`conversationType` "huddleGroupCall"); its end shows
    /// as "Meeting ended".
    #[serde(default)]
    pub call_huddle: bool,
    /// Who started the call (a started event's participant).
    #[serde(default)]
    pub call_initiator: String,
    /// A started call with no end in the loaded timeline (Teams' Join).
    #[serde(default)]
    pub call_active: bool,
    /// A channel meeting's post (its callStarted root): the join link,
    /// title (empty for Meet now: Teams shows `Meeting in "<channel>"`),
    /// when this conversation started (RFC 3339) and its conversation (to
    /// watch who's in it).
    #[serde(default)]
    pub meeting_join_url: String,
    #[serde(default)]
    pub meeting_title: String,
    #[serde(default)]
    pub call_started_at: String,
    #[serde(default)]
    pub call_conversation_url: String,
    /// A channel meeting's scheduled post (`properties.meeting` with its
    /// `scheduledMeetingInfo`): Teams' calendar card over the post's text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheduled_meeting: Option<ScheduledMeeting>,
    /// The meeting's recap card on its ended row (Teams' recap chiclet):
    /// the call's recordings and transcript folded in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recap: Option<Recap>,
    /// A rejoin's start posted as a new root that Teams folds into the
    /// meeting's post (`properties.linkedRootMessageId`).
    #[serde(default)]
    pub linked_root: String,
    /// Your message, and the other person has read up to it (Teams' "Seen").
    pub seen: bool,
    /// The first message that arrived after you last read the chat (Teams
    /// draws its "Last read" line above it).
    #[serde(default)]
    pub first_unread: bool,
    /// Attached files (Teams' file cards).
    #[serde(default)]
    pub files: Vec<super::files::FileAttachment>,
    /// Cards (bot, connector, workflow and message-extension cards).
    #[serde(default)]
    pub cards: Vec<Card>,
    /// Several cards shown as Teams' carousel (`message/card.carousel`).
    #[serde(default)]
    pub carousel: bool,
    /// Immersive Reader's HTML for a message with cards (its raw content
    /// with each card as text, as Teams sends it); empty otherwise.
    #[serde(default)]
    pub reader_html: String,
    /// Whether the message @mentions you (Teams marks it with an "@").
    #[serde(default)]
    pub mentions_me: bool,
    /// The people it mentions (`{mri, name}`, from properties.mentions):
    /// what the meeting masking reads, so a hidden person's name is known
    /// and taken out of the text where the mention draws it (TASK-0642).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mentioned_people: Vec<serde_json::Value>,
    /// In a channel, the post this message belongs to: its own id for a
    /// post, the post's id for a reply. Empty in chats.
    #[serde(default)]
    pub root_id: String,
    /// A Threads-layout reply also sent to the channel (Teams'
    /// `isSharedInMain`): the conversation shows it with "Replied in
    /// thread", the thread with "Also sent to channel".
    #[serde(default)]
    pub shared_in_main: bool,
    /// A Threads-layout thread's first message: its read state (rcmetadata
    /// `ch`, and `chb` while Mark as unread's bookmark is set; 0 if none).
    #[serde(default)]
    pub thread_read_to: i64,
    #[serde(default)]
    pub thread_bookmark: i64,
    /// A bot message sent for someone (`properties.onbehalfof`): their name,
    /// which Teams shows as "{name} via {bot}".
    #[serde(default)]
    pub on_behalf_of: String,
    /// Their MRI ("" when the service gave none): the masking's handle on
    /// `on_behalf_of` (its name key).
    #[serde(default)]
    pub on_behalf_of_mri: String,
    /// For system events (kind "event"): what happened, as Teams' control
    /// message renderer reads it; `text` then holds Teams' sentence.
    #[serde(default)]
    pub event: Option<ChatEvent>,
    /// An own message still being sent: "sending", "retrying" or "failed"
    /// (Teams' Sending / Retrying / Error); "" once delivered.
    #[serde(default)]
    pub send_state: String,
    /// The pending icon's tooltip, or the failed message's text.
    #[serde(default)]
    pub send_note: String,
    /// A failed message offers Retry.
    #[serde(default)]
    pub can_retry: bool,
    /// The message it quotes (Reply with quote).
    #[serde(default)]
    pub quote: Option<Quote>,
    /// Saved by you (Teams' Save this message).
    #[serde(default)]
    pub saved: bool,
    /// Your reminder's due time (ms since the epoch; 0 = none), Teams'
    /// Remind me.
    #[serde(default)]
    pub reminder_due: i64,
    /// Pinned for everyone in the chat.
    #[serde(default)]
    pub pinned: bool,
    /// A channel post we follow (Teams' Follow thread).
    #[serde(default)]
    pub following: bool,
    /// Our explicit follow choice from the post's emotions, if any.
    #[serde(default)]
    pub follow_explicit: Option<bool>,
    /// The message it forwards (Teams' forward card).
    #[serde(default)]
    pub forward: Option<Forwarded>,
    /// Shown translated (Teams' on-demand translation); `translated_from`
    /// is the source language when known.
    #[serde(default)]
    pub translated: bool,
    #[serde(default)]
    pub translated_from: String,
    /// Translation was asked for and failed (Teams: "Failed to translate").
    #[serde(default)]
    pub translation_failed: bool,
    /// Teams' language stamp (properties.languageStamp): the detected
    /// languages that decide automatic translation (api::translation).
    #[serde(default)]
    pub language_stamp: String,
    /// Teams offers "Translate | Never translate …" for this language
    /// (its translator code; set by the client from your settings).
    #[serde(default)]
    pub suggest_translation: String,
    /// That language's name ("German").
    #[serde(default)]
    pub suggest_translation_name: String,
    /// A channel post's subject (Teams' subject line; an announcement's
    /// subheading).
    #[serde(default)]
    pub subject: String,
    /// Who may reply to a channel post (Teams' `properties.replyPermission`:
    /// "AuthorAndOwners" for "You and moderators"; "" or "Everyone" for
    /// everyone).
    #[serde(default)]
    pub reply_permission: String,
    /// A post Teams cross-posted to other channels (`properties.crossPostId`).
    #[serde(default)]
    pub cross_post_id: String,
    /// Deleted here and still restorable: Teams' Undo after the tombstone
    /// (deletionInfo.canBeUndeleted, TASK-0418).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub undoable: bool,
    /// Teams offers no Edit on it (633231 `T`): a voice message, a Loop
    /// component, or a message with app deep links (TASK-0645).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_edit: bool,
    /// Its language, code and name, when it isn't one you read (the
    /// Translation menu's Turn on auto-translation and Never translate
    /// {language}; TASK-0645).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub foreign_language: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub foreign_language_name: String,
    /// A channel announcement's banner.
    #[serde(default)]
    pub announcement: Option<Announcement>,
    /// The sender's link preview for the message's first link (Teams'
    /// properties.links), when it is shown.
    #[serde(default)]
    pub url_preview: Option<super::url_preview::UrlPreview>,
}

/// A channel meeting's calendar card (Teams' pre-state schedule meeting
/// banner, TASK-0265): `properties.meeting` (a JSON string) with its
/// `scheduledMeetingInfo` — the times (UTC, RFC 3339), whether it repeats
/// or was cancelled — the join link and the organizer's id.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ScheduledMeeting {
    pub title: String,
    pub start: String,
    pub end: String,
    pub recurring: bool,
    pub cancelled: bool,
    pub join_url: String,
    pub organizer_id: String,
}

/// `properties.meeting` (a JSON string, or an object) of a message.
fn meeting_prop(m: &serde_json::Value) -> serde_json::Value {
    match m.pointer("/properties/meeting") {
        Some(serde_json::Value::String(s)) => serde_json::from_str(s).unwrap_or_default(),
        Some(v @ serde_json::Value::Object(_)) => v.clone(),
        _ => serde_json::Value::Null,
    }
}

/// The meeting's title as Teams' post header takes it (`meetingtitle`).
fn meeting_title_of(meeting: &serde_json::Value) -> String {
    ["meetingtitle", "meetingTitle"]
        .iter()
        .find_map(|k| {
            meeting
                .get(*k)
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_default()
        .to_string()
}

/// A time as the service writes it (RFC 3339, or a bare UTC date-time, or
/// milliseconds).
fn utc_instant(v: Option<&serde_json::Value>) -> Option<jiff::Timestamp> {
    match v {
        Some(serde_json::Value::Number(n)) => n.as_i64().and_then(crate::clock::from_ms),
        Some(serde_json::Value::String(s)) => crate::clock::parse_instant(s).or_else(|| {
            crate::clock::parse_naive(s.trim_end_matches('Z'), "%Y-%m-%dT%H:%M:%S%.f")
                .and_then(crate::clock::as_utc)
        }),
        _ => None,
    }
}

/// `utc_instant` in RFC 3339 UTC ("" when there is none).
fn utc_time(v: Option<&serde_json::Value>) -> String {
    utc_instant(v)
        .map(crate::clock::rfc3339)
        .unwrap_or_default()
}

fn scheduled_meeting(meeting: &serde_json::Value) -> Option<ScheduledMeeting> {
    // (The chat service writes `scheduledmeetinginfo`; Teams' model calls
    // it scheduledMeetingInfo.)
    let info = meeting
        .get("scheduledmeetinginfo")
        .or_else(|| meeting.get("scheduledMeetingInfo"))?;
    let info = match info {
        serde_json::Value::String(s) => serde_json::from_str(s).ok()?,
        v => v.clone(),
    };
    if !info.is_object() {
        return None;
    }
    // Teams shows the card only for a real start (554704 `H`:
    // `new Date(startTime).getTime() > 1`). A Meet now in a channel
    // (TASK-0378) carries the meeting with no title and the .NET zero date
    // ("0001-01-01T00:00:00"): its post is the call's "Meeting in … ended",
    // without a card.
    if utc_instant(info.get("startTime")).is_none_or(|t| crate::clock::millis(t) <= 1) {
        return None;
    }
    let flag = |k: &str| {
        info.get(k)
            .is_some_and(|v| v.as_bool() == Some(true) || v.as_str() == Some("true"))
    };
    let s = |v: &serde_json::Value, k: &str| {
        v.get(k)
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let recurring = info
        .get("eventRecurrencePattern")
        .is_some_and(|p| !p.is_null() && p.as_str() != Some(""))
        || matches!(
            info.get("eventType").and_then(|v| v.as_str()),
            Some("RecurringMaster" | "Occurrence" | "Exception")
        );
    Some(ScheduledMeeting {
        title: meeting_title_of(meeting),
        start: utc_time(info.get("startTime")),
        end: utc_time(info.get("endTime")),
        recurring,
        cancelled: flag("isCancelled"),
        join_url: s(meeting, "meetingJoinUrl"),
        organizer_id: s(meeting, "organizerId"),
    })
}

/// A meeting's recap card (Teams' recap chiclet, meeting-recap-chiclet-app,
/// measured on winpc 2026-11-20): built from the call-end XML (subject,
/// start, end, iCalUid) and the call's recording and transcript messages
/// (by callId).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Recap {
    pub subject: String,
    pub start: String,
    pub end: String,
    pub ical_uid: String,
    pub recordings: Vec<RecapRecording>,
    pub transcript: bool,
    /// A recording still being saved ("Saving...").
    pub saving: bool,
    /// The meeting's organizer (object id) and tenant, as its cards name
    /// them (`MeetingOrganizerId`, `MeetingOrganizerTenantId`): who the
    /// call's Copilot is asked about. Empty on a 1:1 call's cards.
    #[serde(default)]
    pub organizer_id: String,
    #[serde(default)]
    pub organizer_tenant_id: String,
    /// A transcript card's file (its drive item, as Teams' copilotDataInput
    /// takes it: transcriptDriveId / transcriptDriveItemId, else driveId /
    /// driveItemId): a transcript-only call's recap is that file.
    #[serde(default)]
    pub transcript_drive_id: String,
    #[serde(default)]
    pub transcript_item_id: String,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RecapRecording {
    /// The AMS thumbnail (`URIObject@url_thumbnail`) and its cached copy.
    pub thumbnail_url: String,
    #[serde(default)]
    pub thumb_local: String,
    pub duration_seconds: u64,
    /// Days left before it expires (Teams' policy, 120 from its start), or
    /// None when it can't expire.
    pub expires_days: Option<i64>,
    pub odb_url: String,
    pub drive_id: String,
    pub item_id: String,
    #[serde(skip)]
    doc_id: String,
    #[serde(skip)]
    timestamp: String,
    /// The recording's title ("Call with OST Test 3"): a 1:1 call's card.
    #[serde(skip)]
    title: String,
    /// Who recorded it (`RecordingInitiatorId`, an MRI): the older
    /// recording tile's subtitle names them.
    #[serde(default)]
    pub initiator_id: String,
}

fn xml_attr(content: &str, tag: &str, name: &str) -> Option<String> {
    let start = content.find(&format!("<{tag} "))?;
    let head = &content[start..start + content[start..].find('>')?];
    let key = format!(" {name}=\"");
    let i = head.find(&key)? + key.len();
    Some(head[i..i + head[i..].find('"')?].to_string())
}

fn xml_text(content: &str, tag: &str) -> String {
    content
        .split(&format!("<{tag}>"))
        .nth(1)
        .and_then(|r| r.split('<').next())
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// A recording's `RecordingContent@duration` ("0:47:40.1234") in seconds.
pub fn recording_seconds(d: &str) -> u64 {
    // "d.hh:mm:ss.fffffff": days only before the first ":".
    let (days, rest) = match d.split_once('.') {
        Some((a, b)) if !a.contains(':') => (a.parse::<u64>().unwrap_or(0), b),
        _ => (0, d),
    };
    let hms = rest.split('.').next().unwrap_or_default();
    let parts: Vec<u64> = hms.split(':').map(|x| x.parse().unwrap_or(0)).collect();
    let s = parts.iter().fold(0u64, |acc, x| acc * 60 + x);
    days * 86_400 + s
}

/// The id a recording or transcript message names its call by.
fn call_id_of(content: &str) -> String {
    content
        .split("<Id type=\"callId\" value=\"")
        .nth(1)
        .and_then(|r| r.split('"').next())
        .unwrap_or_default()
        .to_string()
}

/// A call's recap (its recordings and transcript) for the Calls app's
/// History details (TASK-0630), from its chat's raw messages: the cards
/// that carry its call id. A meeting's or group call's end gives its
/// subject and times, as on its ended row. A 1:1 call's chat has no end
/// of the call, so its card is the recording's (Teams' Details on testpc1,
/// 2026-12-12: "Call with OST Test 3" over the recording's span).
pub fn recap_of_call(
    raw: &[serde_json::Value],
    call_id: &str,
    now: jiff::Timestamp,
) -> Option<Recap> {
    if call_id.is_empty() {
        return None;
    }
    let mut chat = chat_recaps(raw, now);
    let end = chat.ends.remove(call_id);
    let mut r = finish_recap(chat.recaps.remove(call_id)?, end.as_ref())?;
    if end.is_none() {
        let span = |rec: &RecapRecording| {
            crate::clock::parse_instant(&rec.timestamp).map(|t| {
                let secs = i64::try_from(rec.duration_seconds).unwrap_or(i64::MAX);
                (t, t + jiff::SignedDuration::from_secs(secs))
            })
        };
        let subject = r.recordings.first().map(|x| x.title.clone());
        let start = r.recordings.first().and_then(span).map(|(t, _)| t);
        let stop = r.recordings.last().and_then(span).map(|(_, e)| e);
        if let Some(subject) = subject {
            r.subject = subject;
        }
        r.start = start.map(crate::clock::iso_secs).unwrap_or_default();
        r.end = stop.map(crate::clock::iso_secs).unwrap_or_default();
    }
    Some(r)
}

/// How many pages (200 messages each) of a chat History details read back
/// through for an older call's recording.
pub const CALL_RECAP_PAGES: usize = 10;

/// A call's recap, read from its chat: the newest page, then older ones
/// while they still hold the call's cards (a transcript can be a page
/// newer than its recording, a recording's chunks span pages), until the
/// page after its oldest card, the history's end or the page cap.
pub async fn call_recap(
    client: &TeamsClient,
    chat_id: &str,
    call_id: &str,
) -> Result<Option<Recap>> {
    let base = client.chat_service_url();
    let mut raw: Vec<serde_json::Value> = Vec::new();
    let mut older: Option<String> = None;
    let mut seen = false;
    for _ in 0..CALL_RECAP_PAGES {
        let url = messages_url(&base, chat_id, 200, older.as_deref());
        let v: serde_json::Value = client
            .chat_get(&url)
            .await?
            .json()
            .await
            .context("Messages reply")?;
        let page = v
            .get("messages")
            .and_then(|m| m.as_array())
            .cloned()
            .unwrap_or_default();
        let has = page.iter().any(|m| is_call_card(m, call_id));
        raw.extend(page);
        // (The page past its oldest card is read too: a meeting's end,
        // which names its card, comes before its cards.)
        if seen && !has {
            break;
        }
        seen |= has;
        older = v.get("_metadata").and_then(backward_token);
        if older.is_none() {
            break;
        }
    }
    Ok(recap_of_call(&raw, call_id, jiff::Timestamp::now()))
}

/// Whether a chat message is one of a call's recording or transcript cards.
fn is_call_card(m: &serde_json::Value, call_id: &str) -> bool {
    let kind = m
        .get("messagetype")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    (kind == "RichText/Media_CallRecording" || kind == "RichText/Media_CallTranscript")
        && m.get("content").and_then(|v| v.as_str()).is_some_and(|c| {
            !call_id.is_empty()
                && (call_id_of(c) == call_id
                    || transcript_card(kind, c)
                        .is_some_and(|t| t["callId"].as_str() == Some(call_id)))
        })
}

/// A transcript card's JSON (`RichText/Media_CallTranscript`), read as Teams
/// does (963821 `Gb`): as is, else with its escaped quotes undone.
fn transcript_card(kind: &str, content: &str) -> Option<serde_json::Value> {
    if kind != "RichText/Media_CallTranscript" {
        return None;
    }
    let text = content.replace('\u{200b}', "");
    serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .or_else(|| serde_json::from_str(&text.replace("&quot;", "\"")).ok())
        .filter(|v| v.is_object())
}

/// A chat's recordings and transcript cards by call id, and each call's
/// end (subject, start, end, iCalUid) where the chat has it.
struct ChatRecaps {
    recaps: std::collections::HashMap<String, Recap>,
    ends: std::collections::HashMap<String, (String, String, String, String)>,
}

/// Fold each call's recordings and transcript into its ended row as
/// Teams' recap card (only calls that have either get one).
pub fn attach_recaps(raw: &[serde_json::Value], out: &mut [MessageView], now: jiff::Timestamp) {
    let chat = chat_recaps(raw, now);
    for m in out
        .iter_mut()
        .filter(|m| m.kind == "call" && m.call_state == "ended")
    {
        let Some(r) = chat.recaps.get(&m.call_id).cloned() else {
            continue;
        };
        if let Some(r) = finish_recap(r, chat.ends.get(&m.call_id)) {
            m.recap = Some(r);
        }
    }
}

fn chat_recaps(raw: &[serde_json::Value], now: jiff::Timestamp) -> ChatRecaps {
    use std::collections::HashMap;
    let mut recaps: HashMap<String, Recap> = HashMap::new();
    let mut ends: HashMap<String, (String, String, String, String)> = HashMap::new();
    for m in raw {
        let kind = m
            .get("messagetype")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let content = m
            .get("content")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if kind == "Event/Call" && content.contains("<ended/>") {
            let id = xml_text(content, "callId");
            // The end's meetingDetails (camelCase on the wire: startTime, endTime,
            // subject, iCalUid; Teams' parser reads either case).
            let either = |a: &str, b: &str| {
                let v = xml_text(content, a);
                if v.is_empty() {
                    xml_text(content, b)
                } else {
                    v
                }
            };
            ends.insert(
                id,
                (
                    either("subject", "Subject"),
                    either("startTime", "StartTime"),
                    either("endTime", "EndTime"),
                    either("iCalUid", "ICalUid"),
                ),
            );
            continue;
        }
        if kind != "RichText/Media_CallRecording" && kind != "RichText/Media_CallTranscript" {
            continue;
        }
        // A transcript card in JSON (Teams' 963821 `Gb`): the call's
        // transcript, its file and organizer.
        if let Some(t) = transcript_card(kind, content) {
            let id = t["callId"].as_str().unwrap_or_default().to_string();
            if id.is_empty() {
                continue;
            }
            let field = |a: &str, b: &str| {
                [a, b]
                    .iter()
                    .find_map(|k| t[*k].as_str().filter(|v| !v.is_empty()))
                    .unwrap_or_default()
                    .to_string()
            };
            let r = recaps.entry(id).or_default();
            r.transcript = true;
            if r.transcript_item_id.is_empty() {
                r.transcript_drive_id = field("transcriptDriveId", "driveId");
                r.transcript_item_id = field("transcriptDriveItemId", "driveItemId");
            }
            let organizer = field("organizerId", "organizerId");
            if r.organizer_id.is_empty() && !organizer.is_empty() {
                r.organizer_id = organizer.rsplit(':').next().unwrap_or_default().to_string();
                r.organizer_tenant_id = field("organizerTenantId", "organizerTenantId");
            }
            continue;
        }
        let id = call_id_of(content);
        if id.is_empty() {
            continue;
        }
        let r = recaps.entry(id).or_default();
        if r.organizer_id.is_empty() {
            // ("8:orgid:{oid}" or the bare id; Teams keeps the last part)
            let organizer = xml_attr(content, "MeetingOrganizerId", "value").unwrap_or_default();
            let organizer = organizer.rsplit(':').next().unwrap_or_default().to_string();
            if !organizer.is_empty() {
                r.organizer_tenant_id =
                    xml_attr(content, "MeetingOrganizerTenantId", "value").unwrap_or_default();
            }
            r.organizer_id = organizer;
        }
        let status = xml_attr(content, "RecordingStatus", "status").unwrap_or_default();
        let types = xml_attr(content, "RecordingContent", "contentTypes").unwrap_or_default();
        if status != "Success" {
            if types.contains("Recording") && status != "Failure" {
                r.saving = true;
            }
            continue;
        }
        if types.contains("Transcript") || kind == "RichText/Media_CallTranscript" {
            r.transcript = true;
        }
        if !types.contains("Recording") {
            continue;
        }
        let doc = content
            .split("<Id type=\"AMSDocumentID\" value=\"")
            .nth(1)
            .and_then(|x| x.split('"').next())
            .unwrap_or_default()
            .to_string();
        if !doc.is_empty() && r.recordings.iter().any(|x| x.doc_id == doc) {
            continue;
        }
        let item = content
            .split("type=\"onedriveForBusinessVideo\"")
            .nth(1)
            .unwrap_or_default();
        let item_attr = |name: &str| {
            let key = format!("{name}=\"");
            item.split('>')
                .next()
                .and_then(|h| h.split(&key).nth(1))
                .and_then(|x| x.split('"').next())
                .unwrap_or_default()
                .replace("&amp;", "&")
        };
        let timestamp = xml_attr(content, "RecordingContent", "timestamp").unwrap_or_default();
        let can_expire = xml_attr(content, "RecordingContent", "canVideoExpire")
            .is_some_and(|v| v.eq_ignore_ascii_case("true"));
        let expires_days = can_expire
            .then(|| crate::clock::parse_instant(&timestamp))
            .flatten()
            .map(|t| ((t + crate::clock::days(120) - now).as_secs() + 86_399) / 86_400)
            .map(|d| d.max(0));
        let thumb = xml_attr(content, "URIObject", "url_thumbnail")
            .filter(|u| u.starts_with("https://"))
            .unwrap_or_default();
        r.recordings.push(RecapRecording {
            thumbnail_url: thumb.replace("&amp;", "&"),
            thumb_local: String::new(),
            duration_seconds: recording_seconds(
                &xml_attr(content, "RecordingContent", "duration").unwrap_or_default(),
            ),
            expires_days,
            odb_url: item_attr("uri"),
            drive_id: item_attr("driveId"),
            item_id: item_attr("driveItemId"),
            doc_id: doc,
            timestamp,
            title: crate::api::url_preview::unescape(&xml_text(content, "Title")),
            initiator_id: xml_attr(content, "RecordingInitiatorId", "value").unwrap_or_default(),
        });
    }
    ChatRecaps { recaps, ends }
}

/// A call's gathered recap as its card shows it: its recordings in order,
/// its meeting's subject and times from its end. None without a recording
/// or a transcript.
fn finish_recap(mut r: Recap, end: Option<&(String, String, String, String)>) -> Option<Recap> {
    if r.recordings.is_empty() && !r.transcript {
        return None;
    }
    r.recordings.sort_by(|a, b| a.timestamp.cmp(&b.timestamp));
    if let Some((subject, start, end, ical)) = end {
        r.subject = subject.clone();
        // Teams reads these times as UTC (it appends " +00:00").
        // On the wire: "11/19/2026 04:40:00" (or ISO without a zone).
        let utc = |t: &str| {
            if let Some(d) = crate::clock::parse_naive(t.trim(), "%m/%d/%Y %H:%M:%S")
                .and_then(crate::clock::as_utc)
            {
                return crate::clock::iso_secs(d);
            }
            if t.is_empty() || t.ends_with('Z') || t.contains('+') {
                t.to_string()
            } else {
                format!("{t}Z")
            }
        };
        r.start = utc(start);
        r.end = utc(end);
        r.ical_uid = ical.clone();
    }
    Some(r)
}

/// A chat's system event (ThreadActivity/*), as Teams parses it (module
/// 75579): who did it, to whom, and the value (a new name).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChatEvent {
    /// Teams' control type: AddMember, DeleteMember, TopicUpdate,
    /// PictureUpdate, MemberJoined, MemberLeft, MemberRenamed,
    /// MeetingPolicyUpdated; SelfJoined is an AddMember of only its
    /// initiator. Its icon is Teams' (module 349533 `ir`).
    pub kind: String,
    pub actor: String,
    pub targets: Vec<String>,
    pub value: String,
    /// Shared history, in days (Teams' shareHistoryDaysCount); none when
    /// no history was shared.
    pub history_days: Option<i64>,
    /// Names given in the event itself (`friendlyName`), by MRI.
    #[serde(skip)]
    pub names: std::collections::HashMap<String, String>,
    /// A link the row offers (a saved recording's "Remove expiration").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub link: String,
    /// AddMember: the one who added was among those added (Teams' `p` in
    /// module 121919: an event's group chat says "{them} and {others}
    /// joined…" only then).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub actor_added: bool,
    /// The names in the row that belong to unverified visitors
    /// (`8:teamsvisitor:`), which Teams follows with its Unverified badge.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unverified: Vec<String>,
    /// The people the row names, as Teams draws them: each a persona button
    /// that opens their profile card (the initiator and the people added or
    /// removed; TASK-0616, Teams desktop's control rows).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<EventPerson>,
}

/// Someone a control row names.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EventPerson {
    pub mri: String,
    pub name: String,
}

impl ChatEvent {
    /// The people `text` names: the initiator, and the people added,
    /// removed, joining or leaving (not a new group name or display name),
    /// each once and only if the text holds their name.
    pub fn people_in(&self, text: &str, name: &dyn Fn(&str) -> String) -> Vec<EventPerson> {
        let persons = matches!(
            self.kind.as_str(),
            "AddMember"
                | "SelfJoined"
                | "DeleteMember"
                | "MemberJoined"
                | "MemberLeft"
                | "LobbyJoined"
        );
        let mut out: Vec<EventPerson> = Vec::new();
        let ids = std::iter::once(&self.actor).chain(self.targets.iter().filter(|_| persons));
        for mri in ids {
            if mri.is_empty() || out.iter().any(|p| &p.mri == mri) {
                continue;
            }
            let n = name(mri);
            if !n.is_empty() && text.contains(&n) {
                out.push(EventPerson {
                    mri: mri.clone(),
                    name: n,
                });
            }
        }
        out
    }
}

/// A meeting recording message (`RichText/Media_CallRecording`) as Teams'
/// control rows show it (seen in OST calendar test on winpc, 2026-11-10;
/// docs/spec/message-types.md §17):
/// - RecordingStarted: "{initiator} started recording." (Record icon);
/// - RecordingStopped: "{terminator} stopped recording." (RecordStop);
/// - RecordingSaved: "Recording has been saved to {owner}'s OneDrive and
///   will expire in {N} days." with "Remove expiration" (CloudArrowUp).
///
/// Transcript-only messages, and a recording's paired transcript start and
/// stop, show nothing (Teams keeps them in the meeting's recap).
pub fn recording_event(content: &str, now: jiff::Timestamp) -> Option<ChatEvent> {
    let attr = |tag: &str, name: &str| -> Option<String> {
        let start = content.find(&format!("<{tag} "))?;
        let head = &content[start..start + content[start..].find('>')?];
        let key = format!("{name}=\"");
        let i = head.find(&key)? + key.len();
        Some(head[i..i + head[i..].find('"')?].to_string())
    };
    let types = attr("RecordingContent", "contentTypes")?;
    if !types.contains("Recording") {
        return None;
    }
    let status = attr("RecordingStatus", "status").unwrap_or_default();
    let mri = |v: Option<String>| v.map(|v| crate::identity::user_mri(&v)).unwrap_or_default();
    let event = |kind: &str, actor: String| ChatEvent {
        kind: kind.into(),
        actor,
        ..ChatEvent::default()
    };
    match status.as_str() {
        "Initial" => {
            let auto = attr("RecordingInitiatorId", "isAutoRecording").as_deref() == Some("True");
            let mut e = event(
                "RecordingStarted",
                if auto {
                    String::new()
                } else {
                    mri(attr("RecordingInitiatorId", "value"))
                },
            );
            if auto {
                e.value = "auto".into();
            }
            Some(e)
        }
        "ChunkFinished" => Some(event(
            "RecordingStopped",
            mri(attr("RecordingTerminatorId", "value")),
        )),
        "Success" => {
            let mut e = event("RecordingSaved", mri(attr("RecordingStorage", "userId")));
            // Recordings expire 120 days after they start (Teams' default
            // policy); Teams counts the days left up.
            if attr("RecordingContent", "canVideoExpire").as_deref() == Some("True")
                && let Some(start) = attr("RecordingContent", "timestamp")
                    .and_then(|t| crate::clock::parse_instant(&t))
            {
                let left = (start + crate::clock::days(120) - now).as_secs();
                e.value = ((left + 86_399) / 86_400).max(0).to_string();
            }
            e.link = content
                .split("type=\"onedriveForBusinessVideo\" uri=\"")
                .nth(1)
                .and_then(|r| r.split('"').next())
                .or_else(|| {
                    content
                        .split("<a href=\"")
                        .nth(1)
                        .and_then(|r| r.split('"').next())
                })
                .unwrap_or_default()
                .replace("&amp;", "&");
            Some(e)
        }
        _ => None,
    }
}

/// Every `<tag>…</tag>` value of `tag` in a control message, in order.
fn tag_values(xml: &str, tag: &str) -> Vec<String> {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        let Some(j) = after.find(&close) else { break };
        out.push(super::strip_html(&after[..j]).trim().to_string());
        rest = &after[j + close.len()..];
    }
    out
}

/// A ThreadActivity message as Teams reads it: the parts its sentence
/// needs, or none for types Teams doesn't show.
pub fn chat_event(message_type: &str, content: &str) -> Option<ChatEvent> {
    let kind = message_type.strip_prefix("ThreadActivity/")?;
    // A message pinned or unpinned (PinnedItemsUpdate): Teams has a
    // renderer for it ("{name} pinned a message.") but its timeline's
    // message types leave it out, and Teams desktop shows no row when a
    // message is pinned, only the pinned banner (testpc1, OST perf chat 18,
    // 2026-12-09; TASK-0616). None here either.
    // Meeting chats send members joining and leaving as JSON
    // ({"initiator", "members": [{"id", "friendlyname"}]}), seen in OST
    // calendar test for its guests.
    if content.trim_start().starts_with('{')
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(content)
        && let Some(members) = v["members"].as_array()
    {
        let mut names = std::collections::HashMap::new();
        let targets: Vec<String> = members
            .iter()
            .filter_map(|m| {
                let id = m["id"].as_str()?.to_string();
                if let Some(n) = m["friendlyname"].as_str().filter(|n| !n.is_empty()) {
                    names.insert(id.clone(), n.to_string());
                }
                Some(id)
            })
            .collect();
        let actor = v["initiator"].as_str().unwrap_or_default().to_string();
        // A lobby chat's people waiting join as temporary members
        // (meetingMemberType "temp"): Teams says they're in the lobby.
        let lobby = kind == "MemberJoined"
            && !members.is_empty()
            && members
                .iter()
                .all(|m| m["meetingMemberType"].as_str() == Some("temp"));
        return (matches!(
            kind,
            "MemberJoined" | "MemberLeft" | "AddMember" | "DeleteMember"
        ) && !targets.is_empty())
        .then(|| ChatEvent {
            kind: if lobby {
                "LobbyJoined".into()
            } else {
                kind.into()
            },
            actor_added: targets.contains(&actor),
            actor,
            targets,
            names,
            ..ChatEvent::default()
        });
    }
    let first = |t: &str| {
        tag_values(content, t)
            .into_iter()
            .next()
            .unwrap_or_default()
    };
    let actor = first("initiator");
    let mut names = std::collections::HashMap::new();
    // Each <detailedtargetinfo>: <id>, then an optional <friendlyName>.
    for block in content.split("<detailedtargetinfo>").skip(1) {
        let b = block
            .split("</detailedtargetinfo>")
            .next()
            .unwrap_or_default();
        if let (Some(id), Some(name)) = (
            tag_values(b, "id").pop(),
            tag_values(b, "friendlyName").pop(),
        ) && !name.is_empty()
        {
            names.insert(id, name);
        }
    }
    let mut targets: Vec<String> = tag_values(content, "target");
    // A bot joining or leaving with its app: Teams shows the app's own
    // event (AddCustomApp / DeleteCustomApp) instead.
    if kind == "AddMember" || kind == "DeleteMember" {
        targets.retain(|t| !t.starts_with("28:"));
        if targets.is_empty()
            && tag_values(content, "target")
                .iter()
                .any(|t| t.starts_with("28:"))
        {
            return None;
        }
    }
    let ev = |kind: &str, targets: Vec<String>, value: String, history_days| ChatEvent {
        kind: kind.into(),
        actor: actor.clone(),
        targets,
        value,
        history_days,
        names: names.clone(),
        link: String::new(),
        unverified: Vec::new(),
        actor_added: false,
        people: Vec::new(),
    };
    match kind {
        "AddMember" => {
            if actor.is_empty() {
                return None;
            }
            let joined = targets.iter().all(|t| *t == actor);
            let actor_added = targets.contains(&actor);
            targets.retain(|t| *t != actor);
            // Someone adding only themselves: Teams' self-join (module
            // 121919 `ma`: isSelfJoin, tmp_messages_memberJoinedOneMember
            // with the AddMember icon), "… joined the conversation." even
            // in a meeting chat (a Meet now's organizer, winpc
            // 2026-11-29), unlike a meeting's own MemberJoined ("… was
            // invited to the meeting.").
            if joined {
                return Some(ev("SelfJoined", vec![actor.clone()], String::new(), None));
            }
            let event_time: i64 = first("eventtime").parse().unwrap_or(-1);
            let share: i64 = first("sharehistorytime").parse().unwrap_or(-1);
            let days = (share >= 0 && event_time >= 0)
                .then(|| ((event_time - share) as f64 / 86_400_000.0).round() as i64);
            Some(ChatEvent {
                actor_added,
                ..ev("AddMember", targets, String::new(), days)
            })
        }
        "DeleteMember" => {
            (!targets.is_empty()).then(|| ev("DeleteMember", targets, String::new(), None))
        }
        "TopicUpdate" => Some(ev("TopicUpdate", Vec::new(), first("value"), None)),
        // A channel's layout changed (<value>Conversational or PostReply):
        // Teams' "The layout was changed to threads." / "… to posts."
        "ModalityUpdate" => Some(ev("ModalityUpdate", Vec::new(), first("value"), None)),
        "PictureUpdate" => Some(ev("PictureUpdate", Vec::new(), String::new(), None)),
        "MemberJoined" | "MemberLeft" => {
            if targets.is_empty() && !actor.is_empty() {
                targets.push(actor.clone());
            }
            (!targets.is_empty()).then(|| ev(kind, targets, String::new(), None))
        }
        "MemberRenamed" => Some(ev("MemberRenamed", Vec::new(), first("value"), None)),
        // A meeting chat's chat setting (<value>ChatEnabled, ChatDisabled,
        // InMeeting, …): Teams' "Chat has been turned on for this
        // meeting." and the like (module 121919 `da`/`ba`).
        "MeetingPolicyUpdated" => {
            Some(ev("MeetingPolicyUpdated", Vec::new(), first("value"), None))
        }
        // An app added to or removed from the chat (its name in
        // <targetName>).
        "AddCustomApp" | "DeleteCustomApp" => {
            let app = first("targetName");
            (!actor.is_empty() && !app.is_empty()).then(|| ev(kind, targets, app, None))
        }
        // The chat's Notes were made (Teams' FileAdd row, module 75579
        // `Pa`: only for a Loop thread file): "Notes have been created in
        // this chat.", its "Notes" opening the Notes tab.
        "FileAdd" => (first("type") == "loop"
            && first("subtype").eq_ignore_ascii_case("loopthread"))
        .then(|| ev("NotesCreated", Vec::new(), String::new(), None)),
        _ => None,
    }
}

/// Teams' sentence for an event (module 75579's strings, in the app
/// language), with names. Teams picks the sentence by how many people it
/// names: one, two, or the first and "N others".
/// People joining an event's or meeting's group chat (Teams' backroom
/// chat), as Teams words it: "{name} joined the Event Group Chat: {title}
/// for organizers, presenters, and people helping with the event." (a
/// meeting's: "…the Planning Group: … helping with the meeting."), or
/// "{initiator} and {target} joined …" when someone added them. None for
/// other events.
pub fn backroom_event_text(
    e: &ChatEvent,
    name: &dyn Fn(&str) -> String,
    kind: &str,
    title: &str,
) -> Option<String> {
    use crate::i18n::{fill, tr_id, tr_id_n};
    // (Only AddMember events, as Teams' `ma`: a meeting's own MemberJoined
    // reads there as in any meeting chat, module 121919 `za`.)
    if !matches!(e.kind.as_str(), "AddMember" | "SelfJoined") || e.targets.is_empty() {
        return None;
    }
    let event = kind == "event";
    let ts = &e.targets;
    let self_join = e.kind == "SelfJoined" || (ts.len() == 1 && ts[0] == e.actor);
    // Someone added by another (not adding themselves too): Teams' plain
    // meeting-chat line, without shared history ("OST Test 1 added OST
    // Test 3 to the chat.", seen on winpc 2026-11-20).
    if !self_join && !e.actor_added {
        let plain = ChatEvent {
            history_days: None,
            ..e.clone()
        };
        return Some(event_text(&plain, name, true));
    }
    // Teams' module 121919 `Ma` shows the rich sentence (its Aria twin is
    // only read aloud): tmp_messages_memberJoinedOneMember{Event,Meeting}
    // Backroom, else addMemberSystemMessage{OneTarget,TwoTargets,
    // ManyTargets}{Event,Meeting}Backroom by how many were added.
    if self_join {
        let text = if event {
            tr_id(
                "%1 joined the Event Group Chat: %2 for organizers, presenters, and people helping with the event.",
                "messaging:kc2rbbia0",
            )
        } else {
            tr_id(
                "%1 joined the Planning Group: %2 for organizers, presenters, and people helping with the meeting.",
                "messaging:k8tfy1qp9",
            )
        };
        return Some(fill(&text, &[&name(&ts[0]), title]));
    }
    let actor = name(&e.actor);
    Some(match (ts.len(), event) {
        (1, true) => fill(
            &tr_id(
                "%1 and %2 joined the Event Group Chat: %3 for organizers, presenters, and people helping with the event.",
                "messaging:kd2pf534f",
            ),
            &[&actor, &name(&ts[0]), title],
        ),
        (1, false) => fill(
            &tr_id(
                "%1 and %2 joined the Planning Group: %3 for organizers, presenters, and people helping with the meeting.",
                "messaging:kd4z24g30",
            ),
            &[&actor, &name(&ts[0]), title],
        ),
        (2, true) => fill(
            &tr_id(
                "%1 and %2 and %3 joined the Event Group Chat: %4 for organizers, presenters, and people helping with the event.",
                "messaging:kcux3ubsg",
            ),
            &[&actor, &name(&ts[0]), &name(&ts[1]), title],
        ),
        (2, false) => fill(
            &tr_id(
                "%1 and %2 and %3 joined the Planning Group: %4 for organizers, presenters, and people helping with the meeting.",
                "messaging:k5hlqlh91",
            ),
            &[&actor, &name(&ts[0]), &name(&ts[1]), title],
        ),
        // {{otherTargets}}: everyone after the first, as
        // tmp_messages_otherTargets_mf counts them.
        (n, event) => {
            let others = tr_id_n("%n others", "messaging:k7xsi91tl_mf", (n - 1) as i64);
            let text = if event {
                tr_id(
                    "%1 and %2 and %3 joined the Event Group Chat: %4 for organizers, presenters, and people helping with the event.",
                    "messaging:k69ip80jz",
                )
            } else {
                tr_id(
                    "%1 and %2 and %3 joined the Planning Group: %4 for organizers, presenters, and people helping with the meeting.",
                    "messaging:kajtcnui4",
                )
            };
            fill(&text, &[&actor, &name(&ts[0]), &others, title])
        }
    })
}

pub fn event_text(e: &ChatEvent, name: &dyn Fn(&str) -> String, meeting: bool) -> String {
    use crate::i18n::{fill, tr_id, tr_id_n};
    let ts = &e.targets;
    let n = ts.len();
    let t = |i: usize| ts.get(i).map(|m| name(m)).unwrap_or_default();
    // Teams' {{otherTargets}}: everyone after the first.
    let others = || {
        tr_id_n(
            "%n others",
            "messaging:k7xsi91tl_mf",
            n.saturating_sub(1) as i64,
        )
    };
    let actor = name(&e.actor);
    // A sentence naming the targets, (one, two, many) as Teams words them,
    // after `lead` (the initiator) when given.
    let targets = |one: String, two: String, many: String, lead: Option<&str>| -> String {
        let mut args: Vec<String> = lead.map(str::to_string).into_iter().collect();
        let text = match n {
            0 | 1 => {
                args.push(t(0));
                one
            }
            2 => {
                args.extend([t(0), t(1)]);
                two
            }
            _ => {
                args.extend([t(0), others()]);
                many
            }
        };
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        fill(&text, &refs)
    };
    match e.kind.as_str() {
        "AddMember" => {
            let a = Some(actor.as_str());
            match (e.history_days, meeting) {
                (None, false) => targets(
                    tr_id("%1 added %2 to the chat.", "messaging:k1xbadgkh"),
                    tr_id("%1 added %2 and %3 to the chat.", "messaging:ke0fw4e3g"),
                    tr_id("%1 added %2 and %3 to the chat.", "messaging:kcbe2kbc1"),
                    a,
                ),
                (None, true) => targets(
                    tr_id("%1 added %2 to the chat.", "messaging:kb6s4fm2d"),
                    tr_id("%1 added %2 and %3 to the chat.", "messaging:k6s8xcc48"),
                    tr_id("%1 added %2 and %3 to the chat.", "messaging:k5kbme8np"),
                    a,
                ),
                (Some(d), false) => targets(
                    tr_id_n(
                        "%1 added %2 to the chat and shared chat history from the past %n days.",
                        "messaging:k792viyfy_mf",
                        d,
                    ),
                    tr_id_n(
                        "%1 added %2 and %3 to the chat and shared chat history from the past %n days.",
                        "messaging:kdmtgu1af_mf",
                        d,
                    ),
                    tr_id_n(
                        "%1 added %2 and %3 to the chat and shared chat history from the past %n days.",
                        "messaging:k4nx62cv2_mf",
                        d,
                    ),
                    a,
                ),
                (Some(d), true) => targets(
                    tr_id_n(
                        "%1 added %2 to the chat and shared chat history from the past %n days.",
                        "messaging:k2pmdi3ui_mf",
                        d,
                    ),
                    tr_id_n(
                        "%1 added %2 and %3 to the chat and shared chat history from the past %n days.",
                        "messaging:k84c6snrv_mf",
                        d,
                    ),
                    tr_id_n(
                        "%1 added %2 and %3 to the chat and shared chat history from the past %n days.",
                        "messaging:kc0p2glne_mf",
                        d,
                    ),
                    a,
                ),
            }
        }
        "DeleteMember" => {
            if n == 1 && ts[0] == e.actor {
                let text = if meeting {
                    tr_id("%1 left the chat.", "messaging:k9cj8pww5")
                } else {
                    tr_id("%1 left the chat.", "messaging:kdqyjg7h6")
                };
                fill(&text, &[&actor])
            } else if !e.actor.starts_with("8:") {
                targets(
                    tr_id("%1 was removed from the chat.", "messaging:k7brep05k"),
                    tr_id(
                        "%1 and %2 were removed from the chat.",
                        "messaging:k60k3ka6p",
                    ),
                    tr_id(
                        "%1 and %2 were removed from the chat.",
                        "messaging:k30qn5jeo",
                    ),
                    None,
                )
            } else if meeting {
                targets(
                    tr_id("%1 removed %2 from the chat.", "messaging:k4d5lvwtt"),
                    tr_id("%1 removed %2 and %3 from the chat.", "messaging:k3u7d9nyw"),
                    tr_id("%1 removed %2 and %3 from the chat.", "messaging:kbujpbm7d"),
                    Some(&actor),
                )
            } else {
                targets(
                    tr_id("%1 removed %2 from the chat.", "messaging:k7cu8ni8u"),
                    tr_id("%1 removed %2 and %3 from the chat.", "messaging:k89lpmj2b"),
                    tr_id("%1 removed %2 and %3 from the chat.", "messaging:kdw0r96u"),
                    Some(&actor),
                )
            }
        }
        "TopicUpdate" if e.value.is_empty() => fill(
            &tr_id(
                "%1 removed the group name for this conversation.",
                "messaging:k15gdmlel",
            ),
            &[&actor],
        ),
        "TopicUpdate" if meeting => fill(
            &tr_id("%1 named the meeting %2.", "messaging:k1lv3xtga"),
            &[&actor, &e.value],
        ),
        "TopicUpdate" => fill(
            &tr_id("%1 changed the group name to %2.", "messaging:k3gjqxx0p"),
            &[&actor, &e.value],
        ),
        "ModalityUpdate" if e.value == "Conversational" => {
            tr_id("The layout was changed to threads.", "channels:k3wdxw87c")
        }
        "ModalityUpdate" => tr_id("The layout was changed to posts.", "channels:k2aqdncie"),
        "PictureUpdate" => fill(
            &tr_id(
                "%1 changed the group profile picture.",
                "messaging:k73iwuyt6",
            ),
            &[&actor],
        ),
        "MemberJoined" if meeting => targets(
            tr_id("%1 was invited to the meeting.", "messaging:kvs1jklf"),
            tr_id(
                "%1 and %2 were invited to the meeting.",
                "messaging:kamffwoum",
            ),
            tr_id(
                "%1 and %2 were invited to the meeting.",
                "messaging:k6bdhq3p5",
            ),
            None,
        ),
        // Teams' self-join: tmp_messages_memberJoinedOneMember in every
        // chat (key 3 of each row of its table `es`), the one who joined.
        "SelfJoined" => fill(
            &tr_id("%1 joined the conversation.", "messaging:k6pfb94o4"),
            &[&t(0)],
        ),
        "MeetingPolicyUpdated" => meeting_policy_text(&e.value),
        "MemberJoined" => targets(
            tr_id("%1 joined the conversation.", "messaging:k6pfb94o4"),
            tr_id("%1 and %2 joined the conversation.", "messaging:k8x71szs5"),
            tr_id("%1 and %2 joined the conversation.", "messaging:k1gpt16py"),
            None,
        ),
        "LobbyJoined" => targets(
            tr_id("%1 is in the lobby.", "messaging:kcidl3hga"),
            tr_id("%1 and %2 are in the lobby.", "messaging:kbm1m6zlz"),
            tr_id("%1 and %2 are in the lobby.", "messaging:k34873eb0"),
            None,
        ),
        "MemberLeft" if meeting => targets(
            tr_id("%1 left the chat.", "messaging:k6453g69"),
            tr_id("%1 and %2 left the chat.", "messaging:k1f3u8vqg"),
            tr_id("%1 and %2 left the chat.", "messaging:k7bi3v5xj"),
            None,
        ),
        "MemberLeft" => targets(
            tr_id("%1 no longer has access to the chat.", "messaging:k7zr2lj2"),
            tr_id(
                "%1 and %2 no longer have access to the chat.",
                "messaging:k1c3c454j",
            ),
            tr_id(
                "%1 and %2 no longer have access to the chat.",
                "messaging:k3ux2uy0g",
            ),
            None,
        ),
        "MemberRenamed" => fill(
            &tr_id(
                "%1 changed their display name to %2.",
                "messaging:k4yt96aoj",
            ),
            &[&actor, &e.value],
        ),
        "AddCustomApp" => fill(
            &tr_id("%1 added %2 here.", "messaging:k4xrrdiu9"),
            &[&actor, &e.value],
        ),
        "AgentAdded" => fill(
            &tr_id("%1 has been added to the channel.", "messaging:k5zwsygs5"),
            &[&e.value],
        ),
        "DeleteCustomApp" => fill(
            &tr_id("%1 removed %2 from the chat.", "messaging:k7cu8ni8u"),
            &[&actor, &e.value],
        ),
        "NotesCreated" => tr_id(
            "Notes have been created in this chat.",
            "messaging:kb4iz28jx",
        ),
        "Transcript" => tr_id("Transcript", "messaging:k42649b7m"),
        "RecordingStarted" if e.value == "auto" => tr_id(
            "Recording started automatically per the organizer's setting.",
            "messaging:k31yglod4",
        ),
        "RecordingStarted" if e.actor.is_empty() => {
            tr_id("Recording has started", "messaging:k8xknh78u")
        }
        "RecordingStarted" => fill(
            &tr_id("%1 started recording.", "messaging:k200fm25m"),
            &[&actor],
        ),
        "RecordingStopped" if e.actor.is_empty() => {
            tr_id("Recording stopped.", "messaging:k264iktk2")
        }
        "RecordingStopped" => fill(
            &tr_id("%1 stopped recording.", "messaging:k5nuhgy7r"),
            &[&actor],
        ),
        "RecordingSaved" => {
            let saved = if e.actor.is_empty() {
                tr_id(
                    "Recording has been saved to OneDrive",
                    "messaging:k109bb8vc",
                )
            } else {
                fill(
                    &tr_id(
                        "Recording has been saved to %1's OneDrive",
                        "messaging:k6nyvxe9l",
                    ),
                    &[&actor],
                )
            };
            // Teams follows it with its expiry as it stands
            // (calling_recording_saved_message_will_expire_mf, whose forms
            // start with a space: module 102719 appends it as is).
            match e.value.parse::<i64>() {
                Ok(d) => format!(
                    "{saved} {}",
                    tr_id_n("and will expire in %n days.", "messaging:ktajw8v_mf", d)
                ),
                Err(_) => saved,
            }
        }
        _ => String::new(),
    }
}

/// A duration as Teams writes it, in the app language (its duration
/// formatter's messages, whose counts are ICU `#`: Arabic-Indic digits in
/// Arabic, "11Min." in German):
/// - "call": a chat's call and meeting rows (module 75579 `us`,
///   tmp_calling_duration_mf: hours, minutes, seconds; whole days left
///   out, as Teams shows a 25h 28m meeting as "1h 28m");
/// - "history": the Calls app's history (call_history_call_duration_long_mf
///   from an hour, else _short_mf);
/// - "attendance": the attendance report (meetingAnalytics'
///   calling_duration_mf: days, hours, minutes, seconds).
pub fn duration_text(kind: &str, seconds: i64) -> String {
    use crate::i18n::tr_id_counts;
    let s = seconds.max(0);
    let (h, m, sec) = (s / 3600, s / 60 % 60, s % 60);
    let text = match kind {
        "history" if h > 0 => tr_id_counts(
            "{totalHour}h {min}m",
            "calling:kc0xcnca0_mf",
            &[("totalHour", h), ("min", m)],
        ),
        "history" => tr_id_counts(
            "{totalMin}m {sec}s",
            "calling:k1yau8i0o_mf",
            &[("totalMin", s / 60), ("sec", sec)],
        ),
        "attendance" => tr_id_counts(
            "{day}d {hour}h {min}m {sec}s",
            "meetingAnalytics:k31vmww9a_mf",
            &[
                ("day", s / 86_400),
                ("hour", h % 24),
                ("min", m),
                ("sec", sec),
            ],
        ),
        // A call row's screen reader text (Teams' framework
        // duration_full_mf, whole days left out as on the row).
        "full" => tr_id_counts(
            "{day} days {hour} hours {min} minutes {sec} seconds",
            "framework:k33no5ehu_mf",
            &[
                ("negative", 0),
                ("day", 0),
                ("hour", h % 24),
                ("min", m),
                ("sec", sec),
                ("ms", 0),
            ],
        ),
        _ => tr_id_counts(
            "{hour}h {min}m {sec}s",
            "messaging:k5gsf29bb_mf",
            &[("hour", h % 24), ("min", m), ("sec", sec)],
        ),
    };
    // the empty parts' spaces (Teams' HTML collapses them)
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Teams' reaction keys and their emoji.
pub fn reaction_emoji(key: &str) -> &'static str {
    match key {
        // The service's like is the client's yes.
        "like" | "yes" => "👍",
        "heart" => "❤️",
        "laugh" => "😆",
        "surprised" => "😮",
        "sad" => "😢",
        "angry" => "😠",
        _ => "🙂",
    }
}

/// One page of a chat's history, oldest first, and the token for the
/// page before it (none at the start of the chat).
#[derive(Debug, Default)]
pub struct TimelinePage {
    pub messages: Vec<MessageView>,
    pub older: Option<String>,
}

/// One message by id (for a pinned message that isn't loaded).
pub async fn read_message(
    client: &TeamsClient,
    chat_id: &str,
    message_id: &str,
) -> Result<MessageView> {
    let url = format!(
        "{}/v1/users/ME/conversations/{}/messages/{}",
        client.chat_service_url(),
        super::path_segment(chat_id),
        super::path_segment(message_id)
    );
    let m: serde_json::Value = client.chat_get(&url).await?.json().await?;
    let me = client.self_mri().unwrap_or_default();
    let name = client.display_name().unwrap_or_default();
    view_of(&m, &me, &name).ok_or_else(|| anyhow::anyhow!("not a message Teams shows"))
}

/// Teams' page size for a conversation's messages (its chat service cap).
pub const PAGE_SIZE: usize = 200;

/// The `syncState` of a chat service `_metadata.backwardLink` (the token
/// Teams sends for the page before).
pub fn backward_token(metadata: &serde_json::Value) -> Option<String> {
    let link = metadata.get("backwardLink")?.as_str()?;
    let url = reqwest::Url::parse(link).ok()?;
    url.query_pairs()
        .find(|(k, _)| k == "syncState")
        .map(|(_, v)| v.into_owned())
        .filter(|v| !v.is_empty())
}

/// The URL Teams asks for a conversation's messages with (worker module
/// `ne`: view msnp24Equivalent, plus supportsMessageProperties for chats;
/// pageSize; syncState for an older page; startTime=1, the start of time).
pub fn messages_url(
    base: &str,
    chat_id: &str,
    page_size: usize,
    sync_state: Option<&str>,
) -> String {
    let enc = |v: &str| url::form_urlencoded::byte_serialize(v.as_bytes()).collect::<String>();
    let channel = chat_id.ends_with("@thread.tacv2") || chat_id.ends_with("@thread.skype");
    let mut url = format!(
        "{base}/v1/users/ME/conversations/{}/messages?view=msnp24Equivalent{}&pageSize={page_size}",
        enc(chat_id),
        if channel {
            ""
        } else {
            "|supportsMessageProperties"
        }
    );
    if let Some(t) = sync_state {
        url.push_str(&format!("&syncState={}", enc(t)));
    }
    url.push_str("&startTime=1");
    url
}

/// Load a chat's timeline, oldest first (its newest page).
pub async fn read_timeline(
    client: &TeamsClient,
    chat_id: &str,
    limit: usize,
) -> Result<Vec<MessageView>> {
    Ok(read_timeline_page(client, chat_id, limit, None)
        .await?
        .messages)
}

/// Load one page of a chat's history: the newest (`sync_state` none), or
/// the page before the one whose token is given, as Teams pages back.
pub async fn read_timeline_page(
    client: &TeamsClient,
    chat_id: &str,
    page_size: usize,
    sync_state: Option<&str>,
) -> Result<TimelinePage> {
    let url = messages_url(&client.chat_service_url(), chat_id, page_size, sync_state);
    let resp = match client.chat_get(&url).await {
        Ok(r) => r,
        // A 1:1 chat nobody has written in yet, or your own notes chat
        // before its first note, does not exist; the first message creates
        // it, so it opens empty.
        Err(e)
            if e.to_string().contains("HTTP 404")
                && (chat_id.ends_with("@unq.gbl.spaces") || chat_id == "48:notes") =>
        {
            return Ok(TimelinePage::default());
        }
        Err(e) => return Err(e),
    };
    let body_start = std::time::Instant::now();
    let v: serde_json::Value = resp.json().await.context("Messages reply")?;
    let body_ms = body_start.elapsed().as_secs_f64() * 1000.0;
    let views_start = std::time::Instant::now();
    let me = client.self_mri().unwrap_or_default();
    let own_name = client.display_name().unwrap_or_default();
    // A channel keeps everyone's deleted messages as tombstones: Teams'
    // post view (a post's reply chain, TASK-0409) and a posts channel's
    // list (TASK-0410) show "This message has been deleted." for each; a
    // chat shows only its sender's. (A threads channel is shown as a chat,
    // so the app drops them there again, by the channel's layout.)
    let tombstones = keeps_tombstones(chat_id);
    let mut out: Vec<MessageView> = v
        .get("messages")
        .and_then(|m| m.as_array())
        .into_iter()
        .flatten()
        .filter_map(|m| {
            view_of(m, &me, &own_name).or_else(|| tombstones.then(|| tombstone_of(m)).flatten())
        })
        .filter(|m| !hidden_control(chat_id, m))
        .collect();
    sort_by_arrival(&mut out);
    drop_resends(&mut out);
    if let Some(raw) = v.get("messages").and_then(|m| m.as_array()) {
        attach_recaps(raw, &mut out, jiff::Timestamp::now());
    }
    let views_ms = views_start.elapsed().as_secs_f64() * 1000.0;
    let names_start = std::time::Instant::now();
    name_events(client, chat_id, &mut out).await;
    // Timing of a conversation's open (TASK-0457): counts and times only.
    tracing::debug!(
        target: "ost_perf",
        body_ms,
        views_ms,
        names_ms = names_start.elapsed().as_secs_f64() * 1000.0,
        messages = out.len(),
        "page: body read and parsed, messages viewed, event names"
    );
    let older = v.get("_metadata").and_then(backward_token);
    Ok(TimelinePage {
        messages: out,
        older,
    })
}

/// How long Teams offers Undo after a delete (its `KE`: a day from the
/// delete time).
pub const UNDO_DELETE_FOR: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// Whether Teams offers Undo on a deleted message (deletionInfo.
/// canBeUndeleted, set when this client deleted it): deleted here less
/// than a day ago (`deleted_for`, how long ago), and not Urgent or
/// cross-posted (Teams' updateMessageDeletionInfo and the channel
/// tombstone's own checks, 395276).
pub fn undoable(m: &MessageView, deleted_for: Option<std::time::Duration>) -> bool {
    m.deleted
        && deleted_for.is_some_and(|d| d < UNDO_DELETE_FOR)
        && !m.importance.eq_ignore_ascii_case("urgent")
        && m.cross_post_id.is_empty()
}

/// Whether a conversation's page keeps others' deleted messages as
/// tombstones: a channel (its thread) and a post's reply chain
/// (`<channel>;messageid=<post>`), not a chat.
pub fn keeps_tombstones(chat_id: &str) -> bool {
    chat_id.contains(";messageid=")
        || chat_id.ends_with("@thread.tacv2")
        || chat_id.ends_with("@thread.skype")
}

/// Someone else's deleted message as its tombstone: the view its sender
/// would get (deleted, no content), not yours.
fn tombstone_of(m: &serde_json::Value) -> Option<MessageView> {
    m.pointer("/properties/deletetime")?;
    let sender = m
        .get("from")
        .and_then(|f| f.as_str())
        .unwrap_or_default()
        .rsplit("/contacts/")
        .next()
        .unwrap_or_default()
        .to_string();
    if sender.is_empty() {
        return None;
    }
    let mut v = view_of(m, &sender, "")?;
    if !v.deleted {
        return None;
    }
    v.mine = false;
    Some(v)
}

/// Control messages Teams doesn't show in a chat: in a 1:1, the members
/// being added (the service records both when the chat is created; worker
/// `getCtrlMsgFilter(isOneOnOneChat, [AddMember])`). A chat a Teams free
/// user starts is a 1:1 with a thread's id (`productThreadType`
/// OneToOneChat): Teams shows no "… added … to the chat." there either
/// (testpc2, 2026-11-27).
pub fn hidden_control(chat_id: &str, m: &MessageView) -> bool {
    (chat_id.ends_with("@unq.gbl.spaces") || super::chat::known_one_on_one_thread(chat_id))
        && m.event
            .as_ref()
            .is_some_and(|e| e.kind == "AddMember" || e.kind == "SelfJoined")
}

/// Teams' sentence for a meeting chat's chat setting changing (module
/// 121919 `ba`, by the event's <value>). The anonymous forms are the V2
/// ones Teams' work config turns on
/// (enableMeetingChatEnabledExceptAnonymousModeV2).
pub fn meeting_policy_text(value: &str) -> String {
    use crate::i18n::tr_id;
    match value {
        "ChatEnabled" => tr_id(
            "Chat has been turned on for this meeting.",
            "messaging:k26w21lg5",
        ),
        "ChatDisabled" => tr_id(
            "Chat has been turned off for this meeting.",
            "messaging:kdk7w5x90",
        ),
        "InMeetingRestrictOrganizer" => tr_id(
            "Chat has been turned on for the duration of the meeting due to org policy.",
            "messaging:khq4h0ve",
        ),
        "ChatEnabledAnonymousDisabled" => tr_id(
            "Due to org policy, external people might not have access to the meeting chat.",
            "messaging:kd83bbcs",
        ),
        "InMeetingAnonymousDisabled" => tr_id(
            "Due to org policy, external people might not have access to the meeting chat.",
            "messaging:kca28i0jv",
        ),
        "InMeetingAnonymousDisabledRestrictOrganizer" => tr_id(
            "Due to org policy, external people might not have access to the meeting chat, and chat has been turned on for the duration of the meeting.",
            "messaging:k5uvpkgkc",
        ),
        // InMeeting, and Teams' default for any other value.
        _ => tr_id(
            "Chat has been turned on for the duration of the meeting.",
            "messaging:kluxap89",
        ),
    }
}

/// People's display names by MRI, learnt from messages, events and Graph
/// and kept for the session (Teams resolves names from its person store).
fn names() -> &'static std::sync::Mutex<std::collections::HashMap<String, String>> {
    use std::sync::{Mutex, OnceLock};
    static NAMES: OnceLock<Mutex<std::collections::HashMap<String, String>>> = OnceLock::new();
    NAMES.get_or_init(Default::default)
}

/// A person's display name if already known.
pub fn cached_name(mri: &str) -> Option<String> {
    names().lock().unwrap().get(mri).cloned()
}

/// Remember a person's display name (learnt from a lookup, or from where
/// the app shows it: TASK-0853).
pub fn remember_name(mri: &str, name: &str) {
    names()
        .lock()
        .unwrap()
        .insert(mri.to_string(), name.to_string());
}

/// A person's display name: known, else looked up (their short profile,
/// else Graph for `8:orgid:` users). A person no lookup found isn't asked
/// for again for a while.
pub async fn person_name(client: &TeamsClient, mri: &str) -> Option<String> {
    if let Some(n) = cached_name(mri) {
        return Some(n);
    }
    let oid = crate::identity::work_object_id(mri)?;
    uuid::Uuid::parse_str(oid).ok()?;
    let n = super::chat::people_names(client, &[mri.to_string()])
        .await
        .remove(&mri.to_ascii_lowercase())?;
    remember_name(mri, &n);
    Some(n)
}

/// Fill in system events' sentences, resolving people's names (from the
/// event, else Graph; remembered for the session).
pub async fn name_events(client: &TeamsClient, chat_id: &str, out: &mut [MessageView]) {
    let cache = names();
    let mut wanted: Vec<String> = Vec::new();
    {
        let mut c = cache.lock().unwrap();
        for m in out.iter() {
            if !m.sender_mri.is_empty() && !m.sender.is_empty() {
                c.entry(m.sender_mri.clone())
                    .or_insert_with(|| m.sender.clone());
            }
        }
    }
    for e in out.iter().filter_map(|m| m.event.as_ref()) {
        let mut c = cache.lock().unwrap();
        for (id, n) in &e.names {
            c.entry(id.clone()).or_insert_with(|| n.clone());
        }
        for id in std::iter::once(&e.actor).chain(e.targets.iter()) {
            if crate::identity::work_object_id(id).is_some()
                && !c.contains_key(id)
                && !wanted.contains(id)
            {
                wanted.push(id.clone());
            }
        }
    }
    // Forwarded messages' original senders too.
    for f in out.iter().filter_map(|m| m.forward.as_ref()) {
        if f.sender_name.is_empty()
            && !wanted.contains(&f.sender_mri)
            && cached_name(&f.sender_mri).is_none()
        {
            wanted.push(f.sender_mri.clone());
        }
    }
    // And who reacted (Teams' who-reacted list names them).
    for u in out
        .iter()
        .flat_map(|m| m.reactions.iter())
        .flat_map(|r| r.users.iter())
    {
        if !wanted.contains(&u.mri) && cached_name(&u.mri).is_none() {
            wanted.push(u.mri.clone());
        }
    }
    // (All at once, in batches; people no lookup found lately are skipped.)
    if !wanted.is_empty() {
        let found = super::chat::people_names(client, &wanted).await;
        let mut c = cache.lock().unwrap();
        for id in &wanted {
            if let Some(n) = found.get(&id.to_ascii_lowercase()) {
                c.insert(id.clone(), n.clone());
            }
        }
    }
    for u in out
        .iter_mut()
        .flat_map(|m| m.reactions.iter_mut())
        .flat_map(|r| r.users.iter_mut())
    {
        u.name = cached_name(&u.mri)
            .unwrap_or_else(|| crate::i18n::tr_id("Unknown user", "messaging:kmddh5x4"));
    }
    for f in out.iter_mut().filter_map(|m| m.forward.as_mut()) {
        if f.sender_name.is_empty() {
            f.sender_name = cached_name(&f.sender_mri).unwrap_or_else(|| "Unknown user".into());
        }
    }
    let meeting = chat_id.starts_with("19:meeting_");
    let name = |id: &str| {
        cached_name(id).unwrap_or_else(|| crate::i18n::tr_id("Unknown user", "messaging:kmddh5x4"))
    };
    let backroom = super::chat::backroom_of(chat_id);
    mark_agent_adds(out);
    for m in out.iter_mut() {
        if let Some(e) = &mut m.event {
            m.text = backroom
                .as_ref()
                .and_then(|(kind, title)| backroom_event_text(e, &name, kind, title))
                .unwrap_or_else(|| event_text(e, &name, meeting));
            e.people = e.people_in(&m.text, &name);
            e.unverified = e
                .targets
                .iter()
                .filter(|t| t.starts_with("8:teamsvisitor:"))
                .map(|t| name(t))
                .collect();
        }
    }
}

/// A bot message's botTelemetryMessageType (properties.botMetadata, a JSON
/// string; Teams 26304 r_data-resolvers-chat reads it the same way).
pub fn bot_kind_of(v: Option<&serde_json::Value>) -> String {
    let parsed = match v {
        Some(serde_json::Value::String(t)) => serde_json::from_str::<serde_json::Value>(t).ok(),
        Some(o @ serde_json::Value::Object(_)) => Some(o.clone()),
        _ => None,
    };
    parsed
        .and_then(|p| {
            p.get("botTelemetryMessageType")
                .and_then(|x| x.as_str())
                .map(str::to_string)
        })
        .unwrap_or_default()
}

/// An Action.ODSL's statements as Teams' suggested-action-odsl chunk reads
/// them (Teams 26304, 50945 `Q`): the value is JSON
/// `{actions: {odsl: {statements: [{name, arguments}]}}}`; the
/// bookkeeping statements (proactiveDiagnostics, orchestratorMetadata,
/// CustomizationMetadata) are left out. Each comes back as
/// `{name, group}`, `group` being its "group" argument (Teams then shows
/// the first statement with a menu of all of them). Not JSON: none.
pub fn odsl_statements(value: &str) -> Vec<serde_json::Value> {
    const HIDDEN: [&str; 3] = [
        "proactiveDiagnostics",
        "orchestratorMetadata",
        "CustomizationMetadata",
    ];
    let v: serde_json::Value = match serde_json::from_str(&value.replace("&quot;", "\"")) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    let arg = |st: &serde_json::Value, name: &str| odsl_arg(st, name);
    v.pointer("/actions/odsl/statements")
        .and_then(|s| s.as_array())
        .into_iter()
        .flatten()
        .filter_map(|st| {
            let name = st["name"].as_str()?;
            if HIDDEN.contains(&name) {
                return None;
            }
            let mut out = serde_json::json!({ "name": name, "group": arg(st, "group") });
            if name == "reasoning" {
                out["reasoning"] = reasoning_view(|n| arg(st, n));
            }
            let command = odsl_command(name, |n| arg(st, n));
            if !command.is_null() {
                out["command"] = command;
                // What goes back to the bot when it is acted on
                // (odsl/statementExecuted's `statement`).
                out["raw"] = st.clone();
            }
            Some(out)
        })
        .collect()
}

/// A statement's argument as Teams' ODSL processor reads it (r_data-
/// resolvers-chat `nt` / `Ms`): a list of `{name, value}`, or an object
/// keyed by the argument's name whose entries are typed (`{type: "string",
/// string}`, `number`, `boolean`, `jsonGrid` with `json` parsed).
pub fn odsl_arg(st: &serde_json::Value, name: &str) -> serde_json::Value {
    use serde_json::Value;
    match &st["arguments"] {
        Value::Array(a) => a
            .iter()
            .find(|x| x["name"].as_str() == Some(name))
            .map(|x| x["value"].clone())
            .unwrap_or(Value::Null),
        Value::Object(o) => {
            let Some(x) = o.get(name) else {
                return Value::Null;
            };
            match x["type"].as_str() {
                Some("number") => x["number"].clone(),
                Some("boolean") => x["boolean"].clone(),
                Some("string") => match &x["string"] {
                    Value::String(t) if !t.is_empty() => Value::String(t.clone()),
                    _ => Value::Null,
                },
                Some("jsonGrid") => x["json"]
                    .as_str()
                    .and_then(|t| serde_json::from_str(t).ok())
                    .unwrap_or(Value::Null),
                // The older form: `{name, value}` under any key.
                _ => x.get("value").cloned().unwrap_or(Value::Null),
            }
        }
        _ => Value::Null,
    }
}

/// The service's localized strings (nested lists of `{KEY: {value}}`),
/// keyed in upper case.
fn odsl_strings(v: &serde_json::Value) -> serde_json::Map<String, serde_json::Value> {
    fn collect(v: &serde_json::Value, out: &mut serde_json::Map<String, serde_json::Value>) {
        match v {
            serde_json::Value::Array(a) => a.iter().for_each(|x| collect(x, out)),
            serde_json::Value::Object(o) if !o.contains_key("key") => {
                for (k, x) in o {
                    if let Some(t) = x.get("value").and_then(|t| t.as_str()) {
                        out.insert(k.to_uppercase(), serde_json::json!(t));
                    }
                }
            }
            serde_json::Value::Object(o) => {
                // `{key, value}` pairs (LocalizedStringKeyValue).
                if let (Some(k), Some(t)) = (
                    o.get("key").and_then(|k| k.as_str()),
                    o.get("value").and_then(|t| t.as_str()),
                ) {
                    out.insert(k.to_uppercase(), serde_json::json!(t));
                }
            }
            serde_json::Value::String(t) => {
                if let Ok(inner) = serde_json::from_str::<serde_json::Value>(t) {
                    collect(&inner, out);
                }
            }
            _ => {}
        }
    }
    let mut out = serde_json::Map::new();
    collect(v, &mut out);
    out
}

/// An ODSL statement as the command Teams' renderer draws (the augloop
/// resolver's statement → command map, `rt`, then 541316's renderers), for
/// the commands OST draws; Null for the rest:
/// - `plan` (PlanCommand, `kc`): a plan's title, its tasks (a hierarchy
///   when any has a parent or is a summary task), DRAFT or SAVED, the
///   save status and the service's strings;
/// - `tasks` (TasksCommand, `qm`): Planner tasks with their status,
///   due date and assignees;
/// - `createMeeting` (CreateMeetingCommand, `$n` / 212672): the meeting a
///   Schedule Meeting button creates;
/// - `genericBotMention` (`Xu`): a button that mentions the bot with a text;
/// - `questionsList` (QuestionsListCommand, `td`): the meeting's questions
///   grouped by topic;
/// - `agendaTimer` (AgendaTimerCommand, `jt`): start / stop the meeting's
///   agenda timer (only in its call).
pub fn odsl_command(name: &str, arg: impl Fn(&str) -> serde_json::Value) -> serde_json::Value {
    use serde_json::{Value, json};
    let parse = |v: Value| -> Value {
        match v {
            Value::String(t) => serde_json::from_str(&t).unwrap_or(Value::String(t)),
            other => other,
        }
    };
    let text = |v: &Value| -> String {
        match v {
            Value::String(t) => t.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        }
    };
    let truthy = |v: &Value| v.as_bool() == Some(true) || v.as_str() == Some("true");
    let task = |t: &Value| -> Value {
        json!({
            "title": text(&t["title"]),
            "task_id": text(&t["taskId"]),
            "plan_id": text(&t["planId"]),
            "percent": t["percentComplete"].as_f64().unwrap_or(0.0),
            "due": text(&t["dueDate"]),
            "start": text(&t["startDate"]),
            "link": text(&t["link"]),
            "plan_link": text(&t["planLink"]),
            "parent": text(&t["parentId"]),
            "summary": truthy(&t["isSummaryTask"]),
            "ai": truthy(&t["aiAssistedTask"]),
            "assignments": t["assignments"].as_array().map(|a| a.iter().map(text).collect::<Vec<_>>()).unwrap_or_default(),
        })
    };
    match name {
        "plan" => {
            let tasks: Vec<Value> = parse(arg("tasks"))
                .as_array()
                .map(|a| a.iter().map(task).collect())
                .unwrap_or_default();
            if tasks.is_empty() {
                return Value::Null;
            }
            let plan = parse(arg("planData"));
            let hierarchical = tasks.iter().any(|t| {
                !t["parent"].as_str().unwrap_or_default().is_empty() || t["summary"] == json!(true)
            });
            json!({
                "kind": "plan",
                "title": text(&plan["title"]),
                "plan_link": text(&plan["planLink"]),
                "state": text(&arg("state")).to_uppercase(),
                "action_status": text(&arg("actionStatus")).to_uppercase(),
                "status_message": text(&arg("statusMessage")),
                "hierarchical": hierarchical,
                "tasks": tasks,
                "strings": odsl_strings(&arg("localizedStrings")),
            })
        }
        "tasks" => {
            let tasks: Vec<Value> = parse(arg("tasks"))
                .as_array()
                .map(|a| a.iter().map(task).collect())
                .unwrap_or_default();
            json!({
                "kind": "tasks",
                "tasks": tasks,
                "initiator": text(&arg("initiatorUserId")),
                "assign_executed": truthy(&arg("assignToFacilitatorExecuted")),
                "saved_to_plan": truthy(&arg("saveToPlanExecuted")),
            })
        }
        "createMeeting" => {
            let attendees: Vec<Value> = match parse(arg("attendees")) {
                Value::Array(a) => a
                    .iter()
                    .filter_map(|x| {
                        // `[{name: "userId", value}]` pairs or `{userId, email}`.
                        if let Some(n) = x["name"].as_str() {
                            let v = text(&x["value"]);
                            return (!v.is_empty()).then(|| {
                                if n == "email" {
                                    json!({ "email": v })
                                } else {
                                    json!({ "user_id": v })
                                }
                            });
                        }
                        let (u, e) = (text(&x["userId"]), text(&x["email"]));
                        (!u.is_empty() || !e.is_empty())
                            .then(|| json!({ "user_id": u, "email": e }))
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let duration = arg("durationInMinutes");
            json!({
                "kind": "createMeeting",
                "subject": text(&arg("subject")),
                "start": text(&arg("startTime")),
                "duration": duration.as_f64().or_else(|| duration.as_str().and_then(|s| s.parse().ok())).unwrap_or(30.0),
                "body": text(&arg("body")),
                "location": text(&arg("location")),
                "attendees": attendees,
                "status": text(&arg("meetingStatus")).to_uppercase(),
                "schedule_only": truthy(&arg("renderScheduleButtonOnly")),
                "strings": odsl_strings(&arg("localizedStrings")),
            })
        }
        "genericBotMention" => {
            let label = text(&arg("displayText"));
            if label.is_empty() {
                return Value::Null;
            }
            json!({
                "kind": "genericBotMention",
                "title": label,
                "content": text(&arg("messageContent")),
                "line_break": truthy(&arg("forceLineBreak")),
            })
        }
        "questionsList" => {
            let questions: Vec<Value> = parse(arg("questions"))
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|q| {
                            json!({
                                "id": text(&q["id"]),
                                "topic": text(&q["topic"]),
                                "question": text(&q["question"]),
                                "timestamp": text(&q["timestamp"]),
                                "from": q["from"].as_array().map(|f| f.iter().map(text).collect::<Vec<_>>()).unwrap_or_default(),
                                "reactions": q["reactionsCount"].as_i64().unwrap_or(0),
                                "citations": q["citations"].as_array().map(|c| c.iter().map(|c| json!({ "title": text(&c["title"]), "link": text(&c["link"]) })).collect::<Vec<_>>()).unwrap_or_default(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            json!({ "kind": "questionsList", "questions": questions })
        }
        "agendaTimer" => json!({
            "kind": "agendaTimer",
            "action": text(&arg("action")),
            "call_id": text(&arg("callId")),
            "status": text(&arg("status")),
        }),
        _ => Value::Null,
    }
}

/// A "reasoning" ODSL statement as Teams' ReasoningCommandRenderer reads it
/// (Teams 26304, 541316 `Ru` / `Eu` / `xu`), from its arguments: the time
/// it took (`duration`, ms), whether it's still going (`active`), the
/// service's own strings (`localizedStrings`: [[{KEY: {value}}]], keys in
/// capitals), and `iterations`, a JSON list of steps grouped by
/// iterationNumber. Out:
/// - `duration` (ms or null), `active`, `strings` {KEY: text};
/// - `steps`: each iteration's chain of thought (Teams' natural-language
///   view): {title, active, substeps: [{title, link}]} (`link`, a
///   workflow trigger step's messageLink);
/// - `iterations`: the other view (enableChainOfThoughtNaturalLanguage
///   off): {number, seconds (the longest step, whole), intents
///   "intent (type), …"}.
///
/// Null when there are no iterations and no goals (Teams draws nothing).
pub fn reasoning_view(arg: impl Fn(&str) -> serde_json::Value) -> serde_json::Value {
    use serde_json::{Value, json};
    let parse = |v: Value| -> Value {
        match v {
            Value::String(t) => serde_json::from_str(&t).unwrap_or(Value::Null),
            other => other,
        }
    };
    let iterations = parse(arg("iterations"));
    let goals = parse(arg("goals"));
    let list = iterations.as_array().cloned().unwrap_or_default();
    if list.is_empty() && goals.as_array().is_none_or(|g| g.is_empty()) {
        return Value::Null;
    }
    // Grouped by iterationNumber, in first-seen order (Teams' Map).
    let mut groups: Vec<(i64, Vec<Value>)> = Vec::new();
    for it in list {
        let n = it["iterationNumber"].as_i64().unwrap_or(0);
        match groups.iter_mut().find(|(k, _)| *k == n) {
            Some((_, g)) => g.push(it),
            None => groups.push((n, vec![it])),
        }
    }
    let truthy = |v: &Value| v.as_bool() == Some(true) || v.as_str() == Some("true");
    let mut steps = Vec::new();
    let mut iters = Vec::new();
    for (n, items) in &groups {
        for it in items {
            let cot = &it["intentResponse"]["chainOfThought"];
            if cot.is_object() {
                let subs: Vec<Value> = cot["substeps"].as_array().into_iter().flatten().map(|s| {
                    let trigger = matches!(s["type"].as_str(), Some("TriggerStep") | Some("RoutineTriggerStep"));
                    json!({ "title": s["title"].as_str().unwrap_or_default(), "link": if trigger { s.pointer("/arguments/messageLink").cloned().unwrap_or(Value::Null) } else { Value::Null } })
                }).collect();
                steps.push(json!({ "title": cot["title"].as_str().unwrap_or_default(), "active": truthy(&it["active"]), "substeps": subs }));
            }
        }
        let longest = items
            .iter()
            .filter_map(|i| i["responseDurationMs"].as_f64())
            .fold(0.0_f64, f64::max);
        let intents: Vec<String> = items
            .iter()
            .map(|i| {
                let ir = &i["intentResponse"];
                format!(
                    "{} ({})",
                    ir["intent"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("Unknown"),
                    ir["intentType"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("Unknown")
                )
            })
            .collect();
        iters.push(json!({ "number": n, "seconds": (longest / 1000.0).floor() as i64, "intents": intents.join(", "), "active": items.iter().any(|i| truthy(&i["active"])) }));
    }
    // The service's strings: nested lists of {KEY: {value}} objects.
    let mut strings = serde_json::Map::new();
    fn collect(v: &Value, out: &mut serde_json::Map<String, Value>) {
        match v {
            Value::Array(a) => a.iter().for_each(|x| collect(x, out)),
            Value::Object(o) => {
                for (k, x) in o {
                    if let Some(t) = x.get("value").and_then(|t| t.as_str()) {
                        out.insert(k.to_uppercase(), json!(t));
                    }
                }
            }
            _ => {}
        }
    }
    collect(&parse(arg("localizedStrings")), &mut strings);
    let duration = arg("duration");
    json!({
        "duration": duration.as_f64().or_else(|| duration.as_str().and_then(|s| s.parse().ok())),
        "active": truthy(&arg("active")),
        "strings": strings,
        "steps": steps,
        "iterations": iters,
    })
}

/// A bot message's suggested actions as Teams parses them (Teams 26304's
/// suggested-actions parser, r_data-resolvers-chat `Es`): the first 3 that
/// parse (Teams allows 4 for its own Copilot apps), by type, without case:
/// - `imBack` with a value: a button that sends "@bot {value}" (`text`, the
///   value as JSON when it isn't text);
/// - `Action.Compose` whose value is a Teams.chatMessage with body.content:
///   its text and mentions go to the compose box;
/// - `Action.Submit` with an object value: an invoke named its `name`
///   ("suggestedActions/submit" by default) with its `value` (else the
///   whole value) as JSON;
/// - `openUrl` with an http(s) address;
/// - `Action.ODSL`: Copilot's own statements (kind "odsl"; counted, not
///   drawn by OST).
///
/// Whether a suggested action's mention id is an MRI as Teams writes them
/// (`8:orgid:<guid>`, `28:<app id>`, `8:live:.cid.…`): a type prefix and
/// only letters, digits and `:._-@`, never quotes or markup.
fn compose_mention_id_ok(mri: &str) -> bool {
    mri.split_once(':').is_some_and(|(kind, rest)| {
        !kind.is_empty()
            && kind.bytes().all(|b| b.is_ascii_digit())
            && !rest.is_empty()
            && rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '.' | '_' | '-' | '@'))
    })
}

/// An action whose title or type isn't text makes Teams drop them all.
pub fn suggested_actions(v: Option<&serde_json::Value>) -> Vec<serde_json::Value> {
    use serde_json::{Value, json};
    const MAX: usize = 3;
    let v = match v {
        Some(Value::String(t)) => serde_json::from_str(t).unwrap_or_default(),
        Some(o) => o.clone(),
        None => return Vec::new(),
    };
    let s = |v: &Value, p: &str| {
        v.pointer(p)
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let text_of = |v: &Value| match v {
        Value::String(t) => t.clone(),
        other => other.to_string(),
    };
    let Some(list) = v["actions"].as_array() else {
        return Vec::new();
    };
    if list
        .iter()
        .any(|a| !a["title"].is_string() || !a["type"].is_string())
    {
        return Vec::new();
    }
    let compose = |a: &Value, title: &str| -> Option<Value> {
        if !s(a, "/value/type").eq_ignore_ascii_case("Teams.chatMessage") {
            return None;
        }
        let html = s(a, "/value/data/body/content");
        if html.is_empty() {
            return None;
        }
        let mut mentions = Vec::new();
        for m in a
            .pointer("/value/data/mentions")
            .and_then(|m| m.as_array())
            .into_iter()
            .flatten()
        {
            // Teams drops the action when a mention isn't well formed.
            let id = match &m["id"] {
                Value::Number(n) => n.to_string(),
                Value::String(t) => t.clone(),
                _ => return None,
            };
            let mri = m.pointer("/mentioned/user/id").and_then(|x| x.as_str())?;
            let app = if mri.starts_with("28:") {
                s(m, "/mentioned/user/appId")
            } else {
                String::new()
            };
            // The id and app id go into the compose box's link markup:
            // only what an MRI or an app id can be.
            if !compose_mention_id_ok(mri)
                || !app.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
            {
                return None;
            }
            mentions.push(json!({ "id": id.parse::<i64>().unwrap_or(0), "name": s(m, "/mentionText"), "mri": mri, "appId": app }));
        }
        Some(json!({ "title": title, "kind": "compose", "html": html, "mentions": mentions }))
    };
    let mut out = Vec::new();
    for a in list {
        if out.len() >= MAX {
            break;
        }
        let title = a["title"].as_str().unwrap_or_default();
        let parsed = match a["type"]
            .as_str()
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "imback" => (!a["value"].is_null() && a["value"] != json!(""))
                .then(|| json!({ "title": title, "kind": "imBack", "text": text_of(&a["value"]) })),
            "action.compose" => compose(a, title),
            "action.odsl" => {
                let value = if a["value"].is_null() {
                    String::new()
                } else {
                    text_of(&a["value"])
                };
                Some(
                    json!({ "title": title, "kind": "odsl", "statements": odsl_statements(&value), "value": value }),
                )
            }
            "action.submit" => a["value"].as_object().map(|o| {
                let name = o
                    .get("name")
                    .and_then(|n| n.as_str())
                    .filter(|n| !n.is_empty())
                    .unwrap_or("suggestedActions/submit");
                let value = o
                    .get("value")
                    .filter(|x| !x.is_null())
                    .unwrap_or(&a["value"]);
                json!({ "title": title, "kind": "invoke", "name": name, "value": text_of(value) })
            }),
            "openurl" => {
                let url = text_of(&a["value"]);
                let lower = url.to_lowercase();
                (lower.starts_with("http://") || lower.starts_with("https://"))
                    .then(|| json!({ "title": title, "kind": "openUrl", "url": url }))
            }
            _ => None,
        };
        if let Some(p) = parsed {
            out.push(p);
        }
    }
    out
}

/// A Channel Agent's own app added to a channel (Teams 26304, module 75579
/// `cn` with isProjectAgent): its AddCustomApp names the agent's app
/// instance, the same id its messages carry as fromAppMetadata.id. Teams
/// words that row "{agent} has been added to the channel." (posts layout);
/// in a threads-layout channel it shows no row (seen on winpc 2026-11-21,
/// "OST TEST 206 agent G"). Such events become `AgentAdded`.
pub fn mark_agent_adds(out: &mut [MessageView]) {
    let agents: std::collections::HashSet<String> = out
        .iter()
        .filter(|m| m.ai_agent && !m.sender_app.is_empty())
        .map(|m| m.sender_app.to_ascii_lowercase())
        .collect();
    if agents.is_empty() {
        return;
    }
    for e in out.iter_mut().filter_map(|m| m.event.as_mut()) {
        if e.kind == "AddCustomApp"
            && e.targets
                .iter()
                .any(|t| agents.contains(&t.to_ascii_lowercase()))
        {
            e.kind = "AgentAdded".into();
        }
    }
}

/// The service lists by last change (a reaction or edit moves a message
/// up), so order by arrival time; ids are arrival milliseconds.
/// A message sent twice (a retried send: the same sender and
/// clientmessageid under two ids) shows once, as Teams keys its messages
/// by clientmessageid (seen in OST threads test, 2026-11-30: OST Test 1's
/// "Looks good…" stored as 1795757982126 and 1795757986832, shown once).
/// The last to arrive stays (the copy the service's notifications name:
/// ost-test1's Activity item for that reply links 1795757986832).
pub fn drop_resends(out: &mut Vec<MessageView>) {
    let mut seen = std::collections::HashSet::new();
    let keep: Vec<bool> = out
        .iter()
        .rev()
        .map(|m| {
            m.client_message_id.is_empty()
                || m.kind != "message"
                || seen.insert((m.sender_mri.clone(), m.client_message_id.clone()))
        })
        .collect();
    let mut keep = keep.into_iter().rev();
    out.retain(|_| keep.next().unwrap_or(true));
}

pub fn sort_by_arrival(out: &mut [MessageView]) {
    out.sort_by(|a, b| {
        let key = |m: &MessageView| m.id.parse::<u64>().unwrap_or(0);
        key(a).cmp(&key(b)).then_with(|| a.time.cmp(&b.time))
    });
    link_calls(out);
}

/// What a call start says about a channel meeting.
#[derive(Default, Debug, PartialEq)]
struct ChannelMeeting {
    join_url: String,
    title: String,
    started_at: String,
    conversation_url: String,
    linked_root: String,
}

/// A call start's meeting details: `properties.meeting` (a JSON string:
/// `meetingJoinUrl`, `meetingtitle`), `properties.linkedRootMessageId`, and
/// the content's `<conversationStartTime>` (UTC, "MM/DD/YYYY HH:MM:SS") and
/// `<conversationUrl>`.
fn channel_meeting(m: &serde_json::Value, content: &str) -> ChannelMeeting {
    let props = m.get("properties");
    let meeting: serde_json::Value = props
        .and_then(|p| p.get("meeting"))
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let tag = |t: &str| {
        content
            .split(&format!("<{t}>"))
            .nth(1)
            .and_then(|r| r.split('<').next())
            .unwrap_or_default()
            .trim()
            .replace("&amp;", "&")
    };
    let started_at = crate::clock::parse_naive(&tag("conversationStartTime"), "%m/%d/%Y %H:%M:%S")
        .and_then(crate::clock::as_utc)
        .map(crate::clock::rfc3339)
        .unwrap_or_default();
    let s = |v: &serde_json::Value, k: &str| {
        v.get(k)
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string()
    };
    ChannelMeeting {
        join_url: s(&meeting, "meetingJoinUrl"),
        title: s(&meeting, "meetingtitle"),
        started_at,
        conversation_url: tag("conversationUrl"),
        linked_root: props
            .map(|p| s(p, "linkedRootMessageId"))
            .unwrap_or_default(),
    }
}

/// Pair calls' started and ended events by call id: an end of a Meet now
/// call is a meeting end, and a start with no end is still going on.
pub fn link_calls(out: &mut [MessageView]) {
    let huddles: std::collections::HashSet<String> = out
        .iter()
        .filter(|m| m.call_state == "started" && m.call_huddle && !m.call_id.is_empty())
        .map(|m| m.call_id.clone())
        .collect();
    let ended: std::collections::HashSet<String> = out
        .iter()
        .filter(|m| m.kind == "call" && m.call_state != "started" && !m.call_id.is_empty())
        .map(|m| m.call_id.clone())
        .collect();
    for m in out.iter_mut().filter(|m| m.kind == "call") {
        if m.call_state == "started" {
            m.call_active = !m.call_id.is_empty() && !ended.contains(&m.call_id);
        } else if huddles.contains(&m.call_id) {
            m.call_huddle = true;
        }
    }
}

/// Older pages loaded so far followed by the newest page, each message
/// once (the newest page's copy wins: it has the latest edits and
/// reactions), oldest first.
pub fn merge_pages(older: &[MessageView], newest: Vec<MessageView>) -> Vec<MessageView> {
    let ids: std::collections::HashSet<&str> = newest.iter().map(|m| m.id.as_str()).collect();
    let mut all: Vec<MessageView> = older
        .iter()
        .filter(|m| !ids.contains(m.id.as_str()))
        .cloned()
        .collect();
    all.extend(newest);
    sort_by_arrival(&mut all);
    // A retried send can land its two copies on different pages.
    drop_resends(&mut all);
    all
}

/// A message from the chat service as OST shows it (for streams outside a
/// chat's timeline, such as scheduled drafts).
pub fn message_view(m: &serde_json::Value, me: &str, own_name: &str) -> Option<MessageView> {
    view_of(m, me, own_name)
}

/// Whether Teams leaves Edit off a message whatever else (633231 `T`): a
/// voice message (`RichText/Media_AudioMsg`), a Loop component (Fluid), or
/// one carrying deep links (`properties.deeplinks`, a list, maybe as JSON
/// text).
pub fn edit_excluded(m: &serde_json::Value) -> bool {
    let kind = m["messagetype"].as_str().unwrap_or_default();
    let content = m["content"].as_str().unwrap_or_default();
    let fluid = content.contains("schema.skype.com/FluidEmbedCard")
        || content.contains("schema.skype.com/FluidAutoEmbedLink")
        || m.pointer("/properties/cards")
            .and_then(|c| c.as_str())
            .is_some_and(|c| c.contains("application/vnd.microsoft.card.fluidEmbedCard"));
    let deeplinks = match m.pointer("/properties/deeplinks") {
        Some(serde_json::Value::Array(a)) => !a.is_empty(),
        Some(serde_json::Value::String(t)) => {
            serde_json::from_str::<Vec<serde_json::Value>>(t).is_ok_and(|a| !a.is_empty())
        }
        _ => false,
    };
    kind == "RichText/Media_AudioMsg" || fluid || deeplinks
}

fn view_of(m: &serde_json::Value, me: &str, own_name: &str) -> Option<MessageView> {
    let s = |p: &str| {
        m.pointer(p)
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let kind = s("/messagetype");
    let sender_mri = s("/from")
        .rsplit("/contacts/")
        .next()
        .unwrap_or_default()
        .to_string();
    let mine = !me.is_empty() && sender_mri == me;
    let mut sender = s("/imdisplayname");
    if sender.is_empty() && mine {
        sender = own_name.to_string();
    }
    // A bot speaking as an app instance (a Channel Agent: imdisplayname
    // "Project-Agent-Prod") is named as Teams names it, after the app
    // (properties.fromAppMetadata.name, "<channel> Agent").
    let bot = sender_mri.starts_with("28:");
    let app_name = s("/properties/fromAppMetadata/name");
    if bot && !app_name.is_empty() {
        sender = app_name;
    }
    let ai_agent = bot
        && m.pointer("/properties/botPoweredByAI")
            .is_some_and(|v| v.as_bool() == Some(true) || v.as_str() == Some("true"));
    let time = {
        let t = s("/originalarrivaltime");
        if t.is_empty() { s("/composetime") } else { t }
    };
    let base = MessageView {
        version: m.get("version").and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        }),
        no_edit: edit_excluded(m),
        importance: s("/properties/importance"),
        subject: s("/properties/subject"),
        reply_permission: s("/properties/replyPermission"),
        cross_post_id: s("/properties/crossPostId"),
        language_stamp: s("/properties/languageStamp"),
        announcement: announcement_from(m.pointer("/properties")),
        id: s("/id"),
        client_message_id: s("/clientmessageid"),
        kind: "message".into(),
        sender,
        sender_mri,
        ai_agent,
        sender_app: if bot {
            s("/properties/fromAppMetadata/id")
        } else {
            String::new()
        },
        suggested: if bot {
            suggested_actions(m.pointer("/properties/suggestedActions"))
        } else {
            Vec::new()
        },
        feedback_loop: bot
            && m.pointer("/properties/botFeedbackLoopEnabled")
                .is_some_and(|v| v.as_bool() == Some(true) || v.as_str() == Some("true")),
        bot_kind: if bot {
            bot_kind_of(m.pointer("/properties/botMetadata"))
        } else {
            String::new()
        },
        time,
        mine,
        html: String::new(),
        text: String::new(),
        edited: false,
        deleted: false,
        reactions: Vec::new(),
        images: Vec::new(),
        call_state: String::new(),
        call_seconds: 0,
        seen: false,
        first_unread: false,
        files: Vec::new(),
        root_id: s("/rootMessageId"),
        on_behalf_of: on_behalf_of_name(m.pointer("/properties/onbehalfof")),
        on_behalf_of_mri: on_behalf_of_mri(m.pointer("/properties/onbehalfof")),
        shared_in_main: matches!(
            m.pointer("/properties/isSharedInMain"),
            Some(serde_json::Value::Bool(true))
        ) || m
            .pointer("/properties/isSharedInMain")
            .and_then(|v| v.as_str())
            == Some("true"),
        mentions_me: false,
        event: None,
        meeting_title: meeting_title_of(&meeting_prop(m)),
        scheduled_meeting: scheduled_meeting(&meeting_prop(m)),
        ..Default::default()
    };
    // Teams shows a legacy transcript message only in a 1:1 chat (as its
    // "Transcript" card); in group and meeting chats it goes with the
    // call's ended row. Meeting objects have no row at all
    // (docs/spec/message-types.md §19, §20).
    if kind == "RichText/Media_MeetingObjects" {
        return None;
    }
    if kind == "RichText/Media_CallTranscript" {
        let conv = s("/conversationid");
        if !conv.ends_with("@unq.gbl.spaces") {
            return None;
        }
        return Some(MessageView {
            kind: "event".into(),
            event: Some(ChatEvent {
                kind: "Transcript".into(),
                ..ChatEvent::default()
            }),
            ..base
        });
    }
    if kind == "RichText/Media_CallRecording" {
        let event = recording_event(&s("/content"), jiff::Timestamp::now())?;
        return Some(MessageView {
            kind: "event".into(),
            event: Some(event),
            ..base
        });
    }
    if kind.starts_with("ThreadActivity/") {
        let event = chat_event(&kind, &s("/content"))?;
        return Some(MessageView {
            kind: "event".into(),
            event: Some(event),
            ..base
        });
    }
    if kind == "Event/Call" {
        let content = s("/content");
        let call_id = content
            .split("<callId>")
            .nth(1)
            .and_then(|r| r.split('<').next())
            .unwrap_or_default()
            .to_string();
        // A start: Teams shows Meet now's ("… started a meeting."); other
        // starts only tell that a call is going on.
        if content.contains("callStarted") && !content.contains("<ended/>") {
            // Starts name the initiator only by MRI (`<name>8:orgid:…`);
            // a display name, when one is there, is the person's name.
            let initiator = content
                .split("<displayName>")
                .nth(1)
                .and_then(|r| r.split('<').next())
                .unwrap_or_default()
                .trim()
                .to_string();
            let meeting = channel_meeting(m, &content);
            return Some(MessageView {
                kind: "call".into(),
                call_state: "started".into(),
                call_huddle: content.contains("\"huddleGroupCall\""),
                call_initiator: initiator,
                call_id,
                meeting_join_url: meeting.join_url,
                meeting_title: meeting.title,
                call_started_at: meeting.started_at,
                call_conversation_url: meeting.conversation_url,
                linked_root: meeting.linked_root,
                ..base
            });
        }
        // Otherwise only the end of a call goes in the timeline, as in Teams.
        if !content.contains("<ended/>") {
            return None;
        }
        let seconds = content
            .split("<duration>")
            .nth(1)
            .and_then(|r| r.split('<').next())
            .and_then(|d| d.trim().parse().ok())
            .unwrap_or(0);
        let state = if seconds == 0 { "missed" } else { "ended" };
        return Some(MessageView {
            kind: "call".into(),
            call_state: state.into(),
            call_seconds: seconds,
            call_id,
            ..base
        });
    }
    if !(kind == "Text" || kind.starts_with("RichText")) {
        return None;
    }
    let props = m.get("properties");
    let deleted = props.and_then(|p| p.get("deletetime")).is_some();
    let admin_deleted = props.is_some_and(deleted_by_admin);
    let edited = props
        .and_then(|p| p.get("edittime"))
        .is_some_and(|e| !e.is_null() && e != "");
    // When (ms): Teams' "Edited" tooltip, "Edited {{editTime}}" (436560).
    let edit_time = props
        .and_then(|p| p.get("edittime"))
        .and_then(|e| {
            e.as_i64()
                .or_else(|| e.as_str().and_then(|s| s.trim().parse().ok()))
        })
        .unwrap_or(0);
    // Card messages: the SWIFT payload's cards, with its text as the body.
    let (cards, carousel, content) = if kind == "RichText/Media_Card" {
        match swift_payload(&s("/content")) {
            Some(swift) => {
                let (cards, text, carousel) = swift_cards(&swift);
                (cards, carousel, text)
            }
            None => (Vec::new(), false, s("/content")),
        }
    } else {
        (property_cards(props), false, s("/content"))
    };
    let (quote, content) = split_quote(&content);
    let (forward, content) = split_forward(&content, m.get("properties"));
    // (A busy message's counts come in its annotationsSummary: the
    // emotions property lists only some of who reacted.)
    let reactions = props
        .and_then(|p| p.get("emotions"))
        .map(|e| reactions_counted(e, m.pointer("/annotationsSummary/emotions"), me))
        .unwrap_or_default();
    let follow_explicit = props
        .and_then(|p| p.get("emotions"))
        .and_then(|e| follow_of(e, me));
    // From the sanitised HTML, so Teams emoticons count as their character
    // and custom emoji as Teams' text form `:name:`.
    let text = super::strip_html(&custom_emoji_as_text(&sanitize_html(&content)))
        .trim()
        .to_string();
    // Teams shows "This message has been deleted" to its sender only (and
    // only right after deleting; the app decides that); for everyone else
    // the message just disappears from a chat (a channel and a post's
    // thread keep it as a tombstone: `tombstone_of`).
    let images = if deleted {
        Vec::new()
    } else {
        inline_images(&content)
    };
    let media = if deleted {
        Vec::new()
    } else {
        message_media(&content)
    };
    let videos = if deleted {
        Vec::new()
    } else {
        inline_videos(&content)
    };
    let files = if deleted {
        Vec::new()
    } else {
        props
            .and_then(|p| p.get("files"))
            .map(super::files::parse_files)
            .unwrap_or_default()
    };
    // A forward with no note of its own still shows (its card), with its
    // reactions, cards and media like any other message.
    if (deleted && !mine)
        || (!deleted
            && forward.is_none()
            && text.is_empty()
            && images.is_empty()
            && media.is_empty()
            && videos.is_empty()
            && files.is_empty()
            && cards.is_empty())
    {
        return None;
    }
    let text = if text.is_empty() && !videos.is_empty() {
        // Teams' default text for a clip (videoMessage.video_preview_default_text).
        "Video Clip".to_string()
    } else if text.is_empty() && (!images.is_empty() || !media.is_empty()) {
        "Image".to_string()
    } else if text.is_empty() && !cards.is_empty() {
        // Teams' preview of a message that is only cards.
        "Sent a card".to_string()
    } else {
        text
    };
    // Which mention ids (`itemid`) are you, from properties.mentions.
    let mentions = mentions_of(props);
    let my_mentions = my_mention_ids(&mentions, me);
    let cards = if deleted { Vec::new() } else { cards };
    // What Immersive Reader reads: the raw message with each card's
    // placeholder replaced by the card as text (Teams' reader content).
    let reader_html = if cards.is_empty() {
        String::new()
    } else {
        let list: Vec<(String, serde_json::Value)> = cards
            .iter()
            .map(|c| (c.content_type.clone(), c.content.clone()))
            .collect();
        super::reader_text::reader_html(&s("/content"), &kind, &list)
    };
    // Files, cards, pictures, GIFs and stickers keep emoticons small (as in
    // Teams, where any other image counts).
    let may_be_big = files.is_empty()
        && cards.is_empty()
        && images.is_empty()
        && media.is_empty()
        && videos.is_empty();
    let (marked, pic_tags) = if deleted {
        (String::new(), Vec::new())
    } else {
        let (m, p) = sanitize_core(&content, &my_mentions, true, false);
        (sized_lines(&m), p)
    };
    // Pictures stay where they were written (Teams keeps the order).
    let (head, flow) = split_flow(&marked, &pic_tags, |tag| {
        if is_loop_link(tag) {
            return attr(tag, "href").map(FlowRef::Loop);
        }
        let src = attr(tag, "src")?;
        if tag.starts_with("video") {
            return videos.iter().position(|v| v.url == src).map(FlowRef::Video);
        }
        images
            .iter()
            .position(|i| i.url == src)
            .or_else(|| {
                media
                    .iter()
                    .position(|m| m.url == src)
                    .map(|k| images.len() + k)
            })
            .map(FlowRef::Pic)
    });
    let head = if flow.is_empty() && !images.is_empty() {
        // Text with its pictures after it: Teams draws no line for the
        // break that ends its last paragraph.
        let t = trailing_breaks_dropped(&without_empty_paragraphs(&head));
        t.trim_end()
            .strip_suffix("<p>")
            .map(|s| s.trim_end().to_string())
            .unwrap_or(t)
    } else if flow.is_empty() {
        without_empty_paragraphs(&head)
    } else {
        flow_text(&head)
    };
    let (edit_html, edit_media) = if mine && !deleted {
        edit_form(&marked, &pic_tags, &mention_list(&mentions))
    } else {
        (String::new(), Vec::new())
    };
    Some(MessageView {
        quote,
        forward,
        images,
        media,
        videos,
        files,
        cards,
        carousel,
        reader_html,
        mentions_me: !my_mentions.is_empty() && !deleted,
        mentioned_people: mentioned_people(&mentions),
        mention_kind: if deleted {
            String::new()
        } else {
            mention_kind(!my_mentions.is_empty(), &mention_types(&mentions), mine).to_string()
        },
        html: if deleted {
            String::new()
        } else if may_be_big && big_emoticons(&head) {
            head.replace("width=\"20\" height=\"20\"", "width=\"50\" height=\"50\"")
        } else {
            head
        },
        flow,
        edit_html,
        edit_media,
        quote_text: if deleted {
            String::new()
        } else {
            quote_preview(&content)
        },
        text: if deleted { String::new() } else { text },
        edited,
        deleted,
        admin_deleted,
        edit_time,
        reactions,
        follow_explicit,
        url_preview: if deleted {
            None
        } else {
            super::url_preview::from_message(props, &content)
        },
        preview_removed: super::url_preview::preview_removed(props),
        ..base
    })
}

/// Teams' follow state of each channel post: an explicit choice wins (the
/// thread's rcmetadata `f`: 1 follows, 3 unfollowed; else the post's
/// `follow` emotion); otherwise posts we wrote or replied to are followed
/// (autoFollowAuthoredThreads / autoFollowParticipatedThreads).
pub fn apply_following(
    timeline: &mut [MessageView],
    rc_follow: &std::collections::HashMap<String, i64>,
) {
    let mut participated: std::collections::HashSet<String> = std::collections::HashSet::new();
    for m in timeline.iter() {
        if m.mine && !m.root_id.is_empty() {
            participated.insert(m.root_id.clone());
        }
    }
    for m in timeline.iter_mut() {
        let is_post = m.root_id.is_empty() || m.root_id == m.id;
        if !is_post {
            continue;
        }
        m.following = match rc_follow.get(&m.id) {
            Some(1) => true,
            Some(3) => false,
            _ => m
                .follow_explicit
                .unwrap_or(m.mine || participated.contains(&m.id)),
        };
    }
}

/// Put each thread's read state on its first message.
pub fn apply_thread_horizons(
    timeline: &mut [MessageView],
    horizons: &std::collections::HashMap<String, super::msgactions::ThreadHorizon>,
) {
    for m in timeline.iter_mut() {
        if let Some(h) = horizons.get(&m.id) {
            m.thread_read_to = h.read_to;
            m.thread_bookmark = h.bookmark;
        }
    }
}

/// Emotion keys that are not reactions: acknowledgements, a thread's follow
/// state and the service's star (Teams' `OS` set).
const HIDDEN_EMOTIONS: [&str; 3] = ["acks", "follow", "star"];

/// Our explicit follow state of a channel thread from its emotions: the
/// `follow` key's value for us ("1" follows, "0" unfollowed).
fn follow_of(e: &serde_json::Value, me: &str) -> Option<bool> {
    let parsed;
    let list = match e {
        serde_json::Value::String(s) => {
            parsed = serde_json::from_str::<serde_json::Value>(s).unwrap_or_default();
            &parsed
        }
        other => other,
    };
    let entry = list
        .as_array()?
        .iter()
        .find(|r| r.get("key").and_then(|k| k.as_str()) == Some("follow"))?;
    let user = entry
        .get("users")?
        .as_array()?
        .iter()
        .find(|u| u.get("mri").and_then(|m| m.as_str()) == Some(me))?;
    let v = user.get("value")?;
    Some(
        v.as_str()
            .map(|s| s == "1")
            .or_else(|| v.as_i64().map(|n| n == 1))
            .unwrap_or(false),
    )
}

/// Your reaction changed at once, before the service answers (Teams'
/// optimistic toggle, 573742; TASK-0616): the pills rebuilt as the service
/// will send them back, with yours (`key`, one per emoticon: another skin
/// tone replaces it) added or taken off. Names already known are kept.
pub fn with_my_reaction(
    pills: &[Reaction],
    key: &str,
    on: bool,
    me: &str,
    now_ms: i64,
) -> Vec<Reaction> {
    let common = common_key(key);
    let mut raw: Vec<serde_json::Value> = Vec::new();
    let mut push = |k: &str, mri: &str, time: i64| {
        let wire = super::emoticons::server_key(k);
        let user = serde_json::json!({ "mri": mri, "time": time });
        match raw.iter_mut().find(|e| e["key"] == wire) {
            Some(e) => {
                if let Some(users) = e["users"].as_array_mut() {
                    users.push(user);
                }
            }
            None => raw.push(serde_json::json!({ "key": wire, "users": [user] })),
        }
    };
    for p in pills {
        for u in &p.users {
            if !(u.me && p.key == common) {
                push(&u.key, &u.mri, u.time);
            }
        }
    }
    if on {
        push(key, me, now_ms);
    }
    let mut out = reactions_of(&serde_json::Value::Array(raw), me);
    // (Who the message's emotions didn't list still count, a pill they
    // alone hold too: agy on #359.)
    for p in out.iter_mut() {
        if let Some(old) = pills.iter().find(|o| o.key == p.key) {
            p.count += old.count.saturating_sub(old.users.len());
        }
    }
    for old in pills {
        let hidden = old.count.saturating_sub(old.users.len());
        if hidden > 0 && !out.iter().any(|p| p.key == old.key) {
            out.push(Reaction {
                count: hidden,
                mine: false,
                my_key: String::new(),
                users: Vec::new(),
                ..old.clone()
            });
        }
    }
    for u in out.iter_mut().flat_map(|p| p.users.iter_mut()) {
        if let Some(known) = pills
            .iter()
            .flat_map(|p| &p.users)
            .find(|o| o.mri == u.mri && !o.name.is_empty())
        {
            u.name = known.name.clone();
        }
    }
    out
}

fn reactions_of(e: &serde_json::Value, me: &str) -> Vec<Reaction> {
    reactions_counted(e, None, me)
}

/// The pills, counted as Teams counts them: by the message's
/// `annotationsSummary.emotions` (`{key: count}`) where it has more than
/// the emotions property lists (Teams' `emotionsSummary`; the rest are in
/// [`reaction_users`]).
fn reactions_counted(
    e: &serde_json::Value,
    summary: Option<&serde_json::Value>,
    me: &str,
) -> Vec<Reaction> {
    // Sent either as a JSON array or as a string holding one.
    let parsed;
    let list = match e {
        serde_json::Value::String(s) => {
            parsed = serde_json::from_str::<serde_json::Value>(s).unwrap_or_default();
            &parsed
        }
        other => other,
    };
    let mut pills: Vec<Reaction> = Vec::new();
    for r in list.as_array().into_iter().flatten() {
        let Some(raw) = r.get("key").and_then(|k| k.as_str()) else {
            continue;
        };
        // Not reactions: Teams keeps these in emotions too (719107).
        if HIDDEN_EMOTIONS.contains(&raw) {
            continue;
        }
        // Teams works in client ids (its summary maps the service's keys).
        let key = super::emoticons::client_key(raw);
        let users: Vec<Reactor> = r
            .get("users")
            .and_then(|u| u.as_array())
            .into_iter()
            .flatten()
            .filter_map(|u| {
                Some(Reactor {
                    mri: u.get("mri")?.as_str()?.to_string(),
                    me: u.get("mri")?.as_str()? == me,
                    name: String::new(),
                    key: key.to_string(),
                    time: u
                        .get("time")
                        .and_then(|t| t.as_i64().or_else(|| t.as_str()?.parse().ok()))
                        .unwrap_or_default(),
                })
            })
            .collect();
        if users.is_empty() {
            continue;
        }
        let common = common_key(key);
        let i = match pills.iter().position(|p| p.key == common) {
            Some(i) => i,
            None => {
                pills.push(Reaction {
                    key: common.to_string(),
                    emoji: reaction_emoji(common).to_string(),
                    ..Default::default()
                });
                pills.len() - 1
            }
        };
        let pill = &mut pills[i];
        if users.iter().any(|u| u.me) {
            pill.mine = true;
            pill.my_key = key.to_string();
        }
        if !pill.variants.iter().any(|k| k == key) {
            pill.variants.push(key.to_string());
        }
        pill.users.extend(users);
    }
    for p in &mut pills {
        let summed: usize = summary
            .and_then(|s| s.as_object())
            .into_iter()
            .flatten()
            .filter(|(k, _)| common_key(super::emoticons::client_key(k)) == p.key)
            .filter_map(|(_, n)| n.as_u64().or_else(|| n.as_str()?.parse().ok()))
            .map(|n| n as usize)
            .sum();
        p.count = p.users.len().max(summed);
        p.users.sort_by_key(|u| std::cmp::Reverse(u.time));
        p.kinds = p.variants.len();
        p.variants = shown_variants(&p.variants, &p.my_key);
    }
    // Teams' order: pills with our reaction first, by count; then the rest
    // as listed.
    let (mut mine, rest): (Vec<_>, Vec<_>) = pills.into_iter().partition(|p| p.mine);
    // Equal counts: the one we reacted to first (Teams' `at`).
    let my_time = |p: &Reaction| {
        p.users
            .iter()
            .find(|u| u.me)
            .map(|u| u.time)
            .unwrap_or_default()
    };
    mine.sort_by(|a, b| b.count.cmp(&a.count).then(my_time(a).cmp(&my_time(b))));
    mine.extend(rest);
    mine
}

/// Reduce Teams message HTML to the subset Qt's rich text renders safely:
/// paragraphs, line breaks, emphasis, lists, code, quotes and links. Emoji
/// images become their alt text, other tags and all attributes except a
/// link's href are dropped. A web address that isn't in a link stays text,
/// as Teams draws it: its message renderer only links `<a>` elements (its
/// TextDeserializer, 721466, passes text through), and links come from the
/// compose box's AutoLink when the message is written.
pub fn sanitize_html(html: &str) -> String {
    sanitize_html_marking(html, &[])
}

/// A message's `properties.mentions` (a JSON array, usually sent as a
/// string), read once for the helpers below; null when it has none.
fn mentions_of(props: Option<&serde_json::Value>) -> serde_json::Value {
    match props.and_then(|p| p.get("mentions")) {
        Some(serde_json::Value::String(s)) => serde_json::from_str(s).unwrap_or_default(),
        Some(v) => v.clone(),
        None => serde_json::Value::Null,
    }
}

/// The people a message's mentions (`mentions_of`) name, each with its MRI
/// (a tag or a channel isn't one): `[{mri, name}]`.
fn mentioned_people(list: &serde_json::Value) -> Vec<serde_json::Value> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let mri = m
                .get("mri")
                .and_then(|x| x.as_str())
                .filter(|x| x.starts_with("8:"))?;
            let name = m
                .get("displayName")
                .and_then(|x| x.as_str())
                .unwrap_or_default();
            Some(serde_json::json!({ "mri": mri, "name": name }))
        })
        .collect()
}

/// The `itemid`s of a message's mentions that name `me`, from
/// its mentions (`mentions_of`).
fn my_mention_ids(list: &serde_json::Value, me: &str) -> Vec<String> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter(|m| {
            // Sharing your contact doesn't mention you (Teams).
            m.get("mentionType").and_then(|t| t.as_str()) != Some("share-contact")
        })
        .filter(|m| {
            let mri = m.get("mri").and_then(|x| x.as_str());
            (!me.is_empty() && mri.is_some_and(|x| x.eq_ignore_ascii_case(me)))
                // A tag you are in mentions you (Teams' currentUserTagIds).
                || (m.get("mentionType").and_then(|t| t.as_str()) == Some("tag")
                    && mri.is_some_and(super::teams::is_my_tag))
        })
        .filter_map(|m| match m.get("itemid")? {
            serde_json::Value::Number(n) => Some(n.to_string()),
            serde_json::Value::String(s) => Some(s.clone()),
            _ => None,
        })
        .collect()
}

/// The kinds of mention in a message (`mentionType`s), each once.
fn mention_types(list: &serde_json::Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in list.as_array().into_iter().flatten() {
        if let Some(t) = m.get("mentionType").and_then(|t| t.as_str())
            && !out.iter().any(|o| o == t)
        {
            out.push(t.to_string());
        }
    }
    out
}

/// Which of Teams' mention highlights a message gets (Teams' post
/// indicator, 763654 `L`, before importance and your own posts): "me"
/// when it @mentions you, "everyone" for @Everyone from someone else,
/// "channel" or "team" for a channel or team mention; "" otherwise.
fn mention_kind(me_mentioned: bool, types: &[String], mine: bool) -> &'static str {
    let has = |t: &str| types.iter().any(|x| x == t);
    if me_mentioned {
        "me"
    } else if has("everyone") && !mine {
        "everyone"
    } else if has("channel") {
        "channel"
    } else if has("team") {
        "team"
    } else {
        ""
    }
}

/// As `sanitize_html`, keeping Teams' mention spans as
/// `<span class="mention">`, or `class="mention-me"` for the `itemid`s in
/// `mine`, so the client can colour them as Teams does.
pub fn sanitize_html_marking(html: &str, mine: &[String]) -> String {
    sanitize_core(html, mine, false, false).0
}

/// A status note's HTML (the profile card and flyout), sanitised as a
/// message is, with bare http(s) addresses made links.
pub fn sanitize_note_html(html: &str) -> String {
    sanitize_core(html, &[], false, true).0
}

/// Where the sanitised HTML had a picture (an AMS image, GIF or sticker):
/// `<img src="ost-pic:N">`, N counting from 0 in document order.
const PIC_SRC: &str = "ost-pic:";

fn pic_marker(n: usize) -> String {
    format!("<img src=\"{PIC_SRC}{n}\">")
}

/// The sanitiser; with `mark_pics`, pictures leave a marker (`PIC_SRC`)
/// and their tags are returned in order; with `link_bare`, bare http(s)
/// addresses outside links become links (status notes only).
fn sanitize_core(
    html: &str,
    mine: &[String],
    mark_pics: bool,
    link_bare: bool,
) -> (String, Vec<String>) {
    let mut pics: Vec<String> = Vec::new();
    const KEEP: [&str; 24] = [
        "h1",
        "h2",
        "h3",
        "hr",
        "table",
        "tbody",
        "tr",
        "td",
        "th",
        "p",
        "br",
        "b",
        "strong",
        "i",
        "em",
        "u",
        "s",
        "a",
        "ul",
        "ol",
        "li",
        "code",
        "pre",
        "blockquote",
    ];
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    let mut in_link = 0usize;
    // Open spans, and whether each is a mention (others are dropped).
    let mut spans: Vec<bool> = Vec::new();
    // How many of them are kept (true): counted, not rescanned per tag.
    let mut open_spans = 0usize;
    // Kept elements open now (by name, innermost last), tables among
    // them, and the opening tags dropped for nesting too deep (by name:
    // their closing tags go too), as html_safe limits nesting: Qt's rich
    // text has no limit of its own. Only a closing tag that matches an
    // open element closes anything (a stray `</b>` can't make room for
    // more nesting, release candidate 3 M-5).
    let mut open: Vec<String> = Vec::new();
    let mut tables = 0usize;
    let mut too_deep: std::collections::HashMap<String, usize> = Default::default();
    // Teams' code block editor's marker (`<p itemtype=…CodeBlockEditor>`)
    // was just seen: the <pre> right after it gets Teams' code block header
    // (CodeBlockEditorDeserializer, TASK-0711); a bare <pre> doesn't.
    let mut code_header = false;
    while let Some(start) = rest.find('<') {
        out.push_str(&linkify(&rest[..start], !link_bare || in_link > 0));
        let Some(end) = rest[start..].find('>') else {
            out.push_str(&escape(&rest[start..]));
            return (out, pics);
        };
        let tag = &rest[start + 1..start + end];
        rest = &rest[start + end + 1..];
        let closing = tag.starts_with('/');
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();
        // Any element opened between Teams' code block editor marker and a
        // <pre> means the <pre> isn't the marker's next sibling: no header
        // (the marker sets it again below; Codex review on #466).
        if !closing && name != "pre" {
            code_header = false;
        }
        // Script and style elements are dropped with their content.
        if !closing && (name == "script" || name == "style") {
            let close = format!("</{name}");
            match rest.to_ascii_lowercase().find(&close) {
                Some(i) => {
                    rest = &rest[i..];
                    if let Some(e) = rest.find('>') {
                        rest = &rest[e + 1..];
                    }
                }
                None => rest = "",
            }
            continue;
        }
        // A video clip is shown by the client from `videos`; its fallback
        // text ("Video-Clip") goes with it.
        if name == "video" {
            if !closing {
                if mark_pics
                    && attr(tag, "itemtype")
                        .is_some_and(|t| t.ends_with("schema.skype.com/AMSVideo"))
                {
                    out.push_str(&pic_marker(pics.len()));
                    pics.push(tag.to_string());
                }
                if !tag.ends_with('/') {
                    match rest.to_ascii_lowercase().find("</video") {
                        Some(i) => {
                            rest = &rest[i..];
                            if let Some(e) = rest.find('>') {
                                rest = &rest[e + 1..];
                            }
                        }
                        None => rest = "",
                    }
                }
            }
            continue;
        }
        if name == "img" {
            // Inline pictures, GIFs and stickers are shown by the client
            // from `images` and `media`.
            if tag.contains("AMSImage") || media_kind(tag).is_some() {
                if mark_pics {
                    out.push_str(&pic_marker(pics.len()));
                    pics.push(tag.to_string());
                }
                continue;
            }
            // A custom emoji, rebuilt from its itemid alone (as Teams does):
            // a 20 px picture whose src the client fills in
            // (CUSTOM_EMOJI_SRC + document id).
            if attr(tag, "itemtype").is_some_and(|t| t.ends_with("schema.skype.com/CustomEmoji"))
                && let Some(e) = attr(tag, "itemid")
                    .and_then(|id| super::custom_emoji::CustomEmoji::from_id(&id))
                && e.document_id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-')
            {
                out.push_str(&format!(
                    "<img src=\"{CUSTOM_EMOJI_SRC}{}\" width=\"20\" height=\"20\" alt=\"{}\">",
                    e.document_id,
                    escape(&e.shortcut)
                ));
                continue;
            }
            // A shared contact's card icon (Teams draws its contact-card
            // icon in brand colour, not the emoticon).
            if attr(tag, "itemid").as_deref() == Some("idcard") {
                let at = html.len() - rest.len() - end - 1;
                let span = html[..at.min(html.len())]
                    .rfind("<span")
                    .map(|i| &html[i..at.min(html.len())])
                    .unwrap_or("");
                if span.contains("Share_Contact_Card") {
                    out.push_str(&format!(
                        "<img src=\"{CONTACT_CARD_SRC}\" width=\"20\" height=\"20\" alt=\"{}\">",
                        escape(&attr(tag, "alt").unwrap_or_default())
                    ));
                    continue;
                }
            }
            // A Teams emoticon: its Fluent picture, 20 px in the line, whose
            // src the client fills in (EMOTICON_SRC + emoticon id).
            if attr(tag, "itemtype").is_some_and(|t| t.ends_with("schema.skype.com/Emoji"))
                && let Some(id) = attr(tag, "itemid").filter(|id| {
                    !id.is_empty()
                        && id.len() <= 80
                        && id
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                })
            {
                out.push_str(&format!(
                    "<img src=\"{EMOTICON_SRC}{id}\" width=\"20\" height=\"20\" alt=\"{}\" title=\"{}\">",
                    escape(&attr(tag, "alt").unwrap_or_default()),
                    escape(&attr(tag, "title").unwrap_or_default())
                ));
                continue;
            }
            if let Some(alt) = attr(tag, "alt") {
                out.push_str(&escape(&alt));
            }
            continue;
        }
        if name == "span" {
            if closing {
                if spans.pop() == Some(true) {
                    open_spans -= 1;
                    out.push_str("</span>");
                }
            } else if !tag.ends_with('/') {
                let mention =
                    attr(tag, "itemtype").is_some_and(|t| t.ends_with("schema.skype.com/Mention"));
                if open.len() + open_spans >= crate::html_safe::MAX_DEPTH {
                    spans.push(false);
                } else if mention {
                    let me = attr(tag, "itemid").is_some_and(|id| mine.contains(&id));
                    out.push_str(if me {
                        "<span class=\"mention-me\">"
                    } else {
                        "<span class=\"mention\">"
                    });
                    spans.push(true);
                    open_spans += 1;
                } else if let Some(style) = attr(tag, "style").and_then(|s| text_style(&s)) {
                    // Teams' highlight, font colour and size.
                    out.push_str(&format!("<span style=\"{style}\">"));
                    spans.push(true);
                    open_spans += 1;
                } else {
                    spans.push(false);
                }
            }
            continue;
        }
        // Teams' code block editor leaves an empty paragraph before the
        // block; Teams doesn't show it, but it gives the <pre> after it the
        // code block header.
        if name == "p"
            && !closing
            && attr(tag, "itemtype")
                .is_some_and(|t| t.ends_with("schema.skype.com/CodeBlockEditor"))
        {
            code_header = true;
            match rest.find("</p>") {
                Some(e) => rest = &rest[e + 4..],
                None => rest = "",
            }
            continue;
        }
        // A code block keeps its language.
        if name == "pre" && !closing {
            // (Nesting as for the other kept elements below.)
            if open.len() + open_spans >= crate::html_safe::MAX_DEPTH {
                *too_deep.entry(name.clone()).or_default() += 1;
                continue;
            }
            open.push(name.clone());
            let header = if std::mem::take(&mut code_header) {
                " data-ost-header=\"1\""
            } else {
                ""
            };
            match attr(tag, "class")
                .and_then(|c| c.strip_prefix("language-").map(str::to_string))
                .filter(|l| {
                    !l.is_empty()
                        && l.len() <= 40
                        && l.chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '+' || c == '#')
                }) {
                Some(lang) => out.push_str(&format!("<pre class=\"language-{lang}\"{header}>")),
                None => out.push_str(&format!("<pre{header}>")),
            }
            continue;
        }
        if !KEEP.contains(&name.as_str()) {
            continue;
        }
        // A Loop link Teams unfurls where it is (FluidAutoEmbedLink): a
        // marker, its text dropped (the card names the page).
        if name == "a"
            && !closing
            && mark_pics
            && attr(tag, "itemtype")
                .is_some_and(|t| t.ends_with("schema.skype.com/FluidAutoEmbedLink"))
            && attr(tag, "href")
                .is_some_and(|h| h.trim().to_ascii_lowercase().starts_with("https://"))
        {
            out.push_str(&pic_marker(pics.len()));
            pics.push(tag.to_string());
            match rest.to_ascii_lowercase().find("</a") {
                Some(i) => {
                    rest = &rest[i..];
                    if let Some(e) = rest.find('>') {
                        rest = &rest[e + 1..];
                    }
                }
                None => rest = "",
            }
            continue;
        }
        // Nesting past html_safe's limits: the tag is dropped (its text
        // stays), and so is its closing tag.
        if name != "br" && name != "hr" {
            if closing {
                if let Some(n) = too_deep.get_mut(&name).filter(|n| **n > 0) {
                    *n -= 1;
                    continue;
                }
                // It closes the innermost open element of its name and
                // those inside it (each closed here, innermost first); one
                // with none open is dropped.
                let Some(at) = open.iter().rposition(|n| *n == name) else {
                    continue;
                };
                for inner in open.drain(at..).skip(1).rev() {
                    if inner == "table" {
                        tables -= 1;
                    }
                    if inner != "a" {
                        out.push_str(&format!("</{inner}>"));
                    } else if in_link > 0 {
                        in_link -= 1;
                        out.push_str("</a>");
                    }
                }
                if name == "table" {
                    tables -= 1;
                }
            } else {
                // A list item, paragraph, row or cell closes the one before
                // it left open, as HTML does (`<li>a<li>b`).
                let sibling = |top: &str| match name.as_str() {
                    "li" | "p" | "tr" => top == name,
                    "td" | "th" => top == "td" || top == "th",
                    _ => false,
                };
                if let Some(top) = open.pop_if(|t| sibling(t)) {
                    out.push_str(&format!("</{top}>"));
                }
                if open.len() + open_spans >= crate::html_safe::MAX_DEPTH
                    || (name == "table" && tables >= crate::html_safe::MAX_TABLE_DEPTH)
                {
                    *too_deep.entry(name.clone()).or_default() += 1;
                    continue;
                }
                open.push(name.clone());
                if name == "table" {
                    tables += 1;
                }
            }
        }
        if name == "a" {
            if closing {
                if in_link > 0 {
                    in_link -= 1;
                    out.push_str("</a>");
                }
            } else if let Some(href) = attr(tag, "href").filter(|h| safe_url(h)) {
                in_link += 1;
                out.push_str(&format!("<a href=\"{}\">", escape(&href)));
            }
            continue;
        }
        // Tables as Teams draws them in messages (measured on winpc
        // 2026-11-12): collapsed 0.67 px #D1D1D1 borders, auto width, cells
        // padded 0 5 and centred vertically.
        if !closing && name == "table" {
            out.push_str("<table border=\"0.67\" cellspacing=\"0\" cellpadding=\"0\" style=\"border-collapse:collapse;border-color:#D1D1D1;border-style:solid\">");
            continue;
        }
        if !closing && (name == "td" || name == "th") {
            out.push_str(&format!(
                "<{name} style=\"padding-left:5px;padding-right:5px;vertical-align:middle\">"
            ));
            continue;
        }
        out.push('<');
        if closing {
            out.push('/');
        }
        out.push_str(&name);
        if name == "br" {
            out.push_str(" /");
        }
        out.push('>');
    }
    out.push_str(&linkify(rest, !link_bare || in_link > 0));
    for open in spans {
        if open {
            out.push_str("</span>");
        }
    }
    while in_link > 0 {
        out.push_str("</a>");
        in_link -= 1;
    }
    // Elements still open close here, innermost first (links above).
    for name in open.iter().rev().filter(|n| *n != "a") {
        out.push_str(&format!("</{name}>"));
    }
    (out, pics)
}

/// The part of a span's style Teams' formatting bar sets, made safe:
/// `background-color` and `color` (hex or rgb), and `font-size` (Teams'
/// sizes are CSS keywords; they become pixels as a browser draws them).
/// None when nothing is left.
fn text_style(style: &str) -> Option<String> {
    let color_ok = |v: &str| {
        (v.starts_with('#')
            && (4..=9).contains(&v.len())
            && v[1..].chars().all(|c| c.is_ascii_hexdigit()))
            || (v.starts_with("rgb(")
                && v.ends_with(')')
                && v[4..v.len() - 1]
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == ',' || c == ' '))
    };
    let mut out: Vec<String> = Vec::new();
    for decl in style.split(';') {
        let Some((k, v)) = decl.split_once(':') else {
            continue;
        };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim().to_ascii_lowercase());
        match k.as_str() {
            "background-color" | "color" if color_ok(&v) => out.push(format!("{k}:{v}")),
            "font-size" => {
                let px = match v.as_str() {
                    "xx-small" => Some(9),
                    "x-small" => Some(10),
                    "small" => Some(13),
                    "medium" => Some(16),
                    "large" => Some(18),
                    "x-large" => Some(24),
                    "xx-large" => Some(32),
                    _ => v
                        .strip_suffix("px")
                        .and_then(|n| n.trim().parse::<f32>().ok())
                        .filter(|n| n.is_finite())
                        .map(|n| n.clamp(8.0, 48.0).round() as i32),
                };
                if let Some(px) = px {
                    out.push(format!("font-size:{px}px"));
                }
            }
            _ => {}
        }
    }
    (!out.is_empty()).then(|| out.join("; "))
}

/// The largest font size a line's line height follows (px): above
/// `text_style`'s own limit, so only a bug could reach it.
const MAX_LINE_FONT_PX: f32 = 96.0;

/// The font sizes (px) set by the formatting in sanitised HTML: the
/// `font-size` in its tags' style attributes, never text between tags
/// (the sanitiser leaves no `<` in text, so every `<` starts a tag).
fn styled_font_sizes(html: &str) -> impl Iterator<Item = f32> + '_ {
    html.split('<')
        .skip(1)
        .filter_map(|t| t.split_once('>').map(|(tag, _)| tag))
        .filter(|tag| !tag.starts_with('/'))
        .filter_map(|tag| attr(tag, "style"))
        .flat_map(|style| {
            style
                .split(';')
                .filter_map(|decl| {
                    let (k, v) = decl.split_once(':')?;
                    if !k.trim().eq_ignore_ascii_case("font-size") {
                        return None;
                    }
                    v.trim().strip_suffix("px")?.trim().parse::<f32>().ok()
                })
                .collect::<Vec<_>>()
        })
        .filter(|n| n.is_finite() && *n > 0.0)
        .map(|n| n.min(MAX_LINE_FONT_PX))
}

/// Paragraphs holding Teams' bigger text get their taller line (Teams'
/// lines are 1.4286 × the size: 20 for 14, 34.3 for 24).
fn sized_lines(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find("<p>") {
        out.push_str(&rest[..i]);
        let body = &rest[i + 3..];
        let end = body.find("</p>").unwrap_or(body.len());
        let biggest = styled_font_sizes(&body[..end]).fold(0.0f32, f32::max);
        if biggest > 14.0 {
            out.push_str(&format!(
                "<p style=\"line-height:{}px\">",
                (biggest * 20.0 / 14.0).round()
            ));
        } else {
            out.push_str("<p>");
        }
        rest = body;
    }
    out.push_str(rest);
    out
}

/// Whether sanitised HTML has text to show (emoticons count).
fn has_visible_text(html: &str) -> bool {
    !super::strip_html(&custom_emoji_as_text(html))
        .trim()
        .is_empty()
}

/// Text between pictures as Teams shows it: blank paragraphs stay (Teams
/// draws `<p>&nbsp;</p>` as an empty line), but text that is only blank
/// is dropped.
fn flow_text(html: &str) -> String {
    // A paragraph with nothing in it has no height in Teams.
    let t = html.replace("<p></p>", "");
    // A line break that ends a paragraph draws no line in a browser (Teams
    // sends one before a picture: "…<br />\r\n</p>"); nor does a paragraph
    // left open before the picture.
    let mut t = trailing_breaks_dropped(&t);
    while let Some(s) = t.trim_end().strip_suffix("<p>") {
        t = s.to_string();
    }
    let t = t.trim();
    if has_visible_text(t) {
        t.to_string()
    } else {
        String::new()
    }
}

/// HTML with one `<br />` (and the white space after it) dropped where it
/// ends a paragraph, as a browser draws it.
fn trailing_breaks_dropped(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find("<br />") {
        let after = &rest[i + "<br />".len()..];
        // `<p><br /></p>` is a blank line and stays.
        let alone = rest[..i].trim_end().ends_with("<p>")
            || (out.is_empty() && rest[..i].trim().is_empty());
        if after.trim_start().starts_with("</p>") && !alone {
            out.push_str(&rest[..i]);
            rest = after.trim_start();
        } else {
            out.push_str(&rest[..i + "<br />".len()]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// Marked HTML (`sanitize_core` with `mark_pics`) as the text before the
/// first picture and the flow after it. `index` maps a picture's tag to
/// its place in `images` + `media`. When nothing but blank text follows
/// the first picture (pictures after the text, the usual case), the flow
/// is empty and the text is returned as before.
fn split_flow(
    marked: &str,
    pics: &[String],
    index: impl Fn(&str) -> Option<FlowRef>,
) -> (String, Vec<FlowPart>) {
    let lead = format!("<img src=\"{PIC_SRC}");
    // The next picture marker, quote or code block.
    let next = |s: &str| -> Option<usize> {
        [s.find(&lead), s.find("<blockquote>"), s.find("<pre")]
            .into_iter()
            .flatten()
            .min()
    };
    let Some(first) = next(marked) else {
        return (marked.to_string(), Vec::new());
    };
    let text_part = |html: String| FlowPart {
        html,
        ..Default::default()
    };
    let mut flow = Vec::new();
    // Teams draws a clip's empty paragraphs before it (Teams' recorder
    // sends `<p>&nbsp;</p><video …>`): one blank 20 px line.
    let is_video = |at: &str| -> bool {
        let end = at.find('>').unwrap_or(at.len());
        at[lead.len().min(end)..end]
            .split('"')
            .next()
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| pics.get(n))
            .is_some_and(|t| t.starts_with("video"))
    };
    let blank_before = |before: &str, at: &str| {
        at.starts_with(&lead)
            && is_video(at)
            && before.contains("<p")
            && flow_text(before).is_empty()
    };
    if blank_before(&marked[..first], &marked[first..]) {
        flow.push(text_part("<p>&nbsp;</p>".to_string()));
    }
    let mut rest = &marked[first..];
    while let Some(j) = next(rest) {
        let text = flow_text(&rest[..j]);
        if !text.is_empty() {
            flow.push(text_part(text));
        } else if j > 0 && blank_before(&rest[..j], &rest[j..]) {
            flow.push(text_part("<p>&nbsp;</p>".to_string()));
        }
        let at = &rest[j..];
        if at.starts_with("<blockquote>") {
            let end = block_end(at, "blockquote");
            // A quote nobody closed runs to the end of the message: keep
            // all of it (cutting a closing tag's length off its end split
            // a character and panicked, TASK-0456).
            let body = &at["<blockquote>".len()..end];
            let inner = body.strip_suffix("</blockquote>").unwrap_or(body);
            let inner = without_pic_markers(inner);
            flow.push(FlowPart {
                quote: Some(without_empty_paragraphs(&inner)),
                ..Default::default()
            });
            rest = &at[end..];
        } else if at.starts_with("<pre") {
            let open_end = at.find('>').map(|e| e + 1).unwrap_or(at.len());
            let lang = attr(&at[..open_end], "class")
                .and_then(|c| c.strip_prefix("language-").map(str::to_string))
                .unwrap_or_default();
            let header = attr(&at[..open_end], "data-ost-header").is_some();
            let close = at.find("</pre>").unwrap_or(at.len());
            let text = super::strip_html(
                &at[open_end..close]
                    .replace("<br />", "\n")
                    .replace("<br>", "\n"),
            );
            flow.push(FlowPart {
                code: Some(CodeBlock {
                    name: code_language_name(&lang).to_string(),
                    lang,
                    header,
                    text: text.trim_end_matches('\n').to_string(),
                }),
                ..Default::default()
            });
            rest = &at[(close + "</pre>".len()).min(at.len())..];
        } else {
            let end = at.find('>').map(|e| e + 1).unwrap_or(at.len());
            let n = at[lead.len()..end]
                .split('"')
                .next()
                .and_then(|n| n.parse::<usize>().ok());
            match n.and_then(|n| pics.get(n)).and_then(|t| index(t)) {
                Some(FlowRef::Pic(k)) => flow.push(FlowPart {
                    pic: Some(k),
                    ..Default::default()
                }),
                Some(FlowRef::Video(k)) => flow.push(FlowPart {
                    video: Some(k),
                    ..Default::default()
                }),
                Some(FlowRef::Loop(url)) => flow.push(FlowPart {
                    loop_url: Some(url),
                    ..Default::default()
                }),
                None => {}
            }
            rest = &at[end..];
        }
    }
    let text = flow_text(rest);
    if !text.is_empty() {
        flow.push(text_part(text));
    }
    if flow.iter().all(|p| p.pic.is_some()) {
        flow.clear();
    }
    (marked[..first].to_string(), flow)
}

/// What a picture marker stands for: a picture (its index in `images` +
/// `media`) or a video clip (its index in `videos`).
enum FlowRef {
    Pic(usize),
    Video(usize),
    /// A Loop link unfurled in place (its URL).
    Loop(String),
}

/// A marked tag that is a FluidAutoEmbedLink (`sanitize_core`).
fn is_loop_link(tag: &str) -> bool {
    tag.starts_with("a ") || tag.starts_with("A ")
}

/// Where an element opened at the start of `html` ends (after its closing
/// tag), counting nested ones.
fn block_end(html: &str, name: &str) -> usize {
    let (open, close) = (format!("<{name}"), format!("</{name}>"));
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < html.len() {
        let rest = &html[i..];
        if rest.starts_with(&close) {
            depth = depth.saturating_sub(1);
            i += close.len();
            if depth == 0 {
                return i;
            }
        } else if rest.starts_with(&open) {
            depth += 1;
            i += open.len();
        } else {
            i += rest.chars().next().map(char::len_utf8).unwrap_or(1);
        }
    }
    html.len()
}

/// HTML without picture markers (pictures inside a quote aren't shown).
fn without_pic_markers(html: &str) -> String {
    let lead = format!("<img src=\"{PIC_SRC}");
    let mut out = String::new();
    let mut rest = html;
    while let Some(i) = rest.find(&lead) {
        out.push_str(&rest[..i]);
        let end = rest[i..].find('>').map(|e| i + e + 1).unwrap_or(rest.len());
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The editor's stand-in for a GIF it doesn't load (connected experiences
/// off by the organization's policy), numbered as the message's pictures.
pub const BLOCKED_GIF_SRC: &str = "ost-blocked-gif:";

/// A received message as the edit box takes it (Teams keeps every
/// emoticon, custom emoji, GIF, sticker and picture when you edit): the
/// marked HTML with each one as an `<img>` the box shows, and what each is,
/// keyed by that `src`. Emoticons, custom emoji and AMS pictures keep
/// placeholder srcs (`ost-emoticon:`, `ost-custom-emoji:`, `ost-image:`)
/// that the client swaps for its cached files.
pub fn edit_form(
    marked: &str,
    pics: &[String],
    mentions: &[(String, String)],
) -> (String, Vec<ComposeMedia>) {
    let tokens = mentions_as_tokens(marked, mentions);
    let marked = tokens.as_str();
    let mut media: Vec<ComposeMedia> = Vec::new();
    let mut add = |m: ComposeMedia| {
        if !media.iter().any(|x| x.src == m.src) {
            media.push(m);
        }
    };
    let mut out = String::new();
    let mut rest = marked;
    while let Some(i) = rest.find("<img src=\"ost-") {
        out.push_str(&rest[..i]);
        let end = rest[i..].find('>').map(|e| i + e + 1).unwrap_or(rest.len());
        let tag = &rest[i..end];
        rest = &rest[end..];
        let src = attr(tag, "src").unwrap_or_default();
        let alt = attr(tag, "alt").unwrap_or_default();
        if let Some(n) = src
            .strip_prefix(PIC_SRC)
            .and_then(|n| n.parse::<usize>().ok())
        {
            let Some(pic) = pics.get(n) else { continue };
            // A Loop link unfurled in the message: back to its link.
            if is_loop_link(pic) {
                if let Some(href) = attr(pic, "href") {
                    out.push_str(&format!("<a href=\"{0}\">{0}</a>", escape(&href)));
                }
                continue;
            }
            let num = |k: &str| attr(pic, k).and_then(|v| v.parse().ok()).unwrap_or(0u32);
            let title = attr(pic, "alt").unwrap_or_default();
            // A GIF or sticker keeps its address as QML may load it.
            let (kind, (w, h), url) = match media_kind(pic) {
                Some(("gif", u)) => ("gif", fit(num("width"), num("height"), 444, 250), u),
                Some((_, u)) => ("sticker", (180, 180), u),
                None => (
                    "image",
                    fit(num("width"), num("height"), 240, 180),
                    attr(pic, "src").unwrap_or_default(),
                ),
            };
            let id = if kind == "image" {
                attr(pic, "itemid").unwrap_or_default()
            } else {
                String::new()
            };
            // AMS objects need our token: the client shows its cached copy.
            let shown = if kind == "image" {
                if id.is_empty()
                    || !id
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                {
                    continue;
                }
                format!("{IMAGE_SRC}{id}")
            } else if kind == "gif" && !crate::policy::current().connected_experiences_allowed() {
                // Giphy's picture isn't loaded while the organization's
                // policy turns optional connected experiences off: the
                // editor shows a stand-in (no network), and the GIF is
                // kept as it was when the message is saved (`url`).
                format!("{BLOCKED_GIF_SRC}{n}")
            } else {
                url.clone()
            };
            out.push_str(&format!(
                "<img src=\"{}\" width=\"{w}\" height=\"{h}\">",
                escape(&shown)
            ));
            add(ComposeMedia {
                src: shown,
                kind: kind.to_string(),
                id,
                title: match kind {
                    "gif" => title.trim_end_matches(" (GIF Image)").to_string(),
                    _ => title,
                },
                url,
                width: num("width"),
                height: num("height"),
                ..Default::default()
            });
        } else if let Some(doc) = src.strip_prefix(CUSTOM_EMOJI_SRC) {
            out.push_str(tag);
            add(ComposeMedia {
                src: src.clone(),
                kind: "custom".into(),
                id: format!("{alt};{doc}"),
                title: alt,
                ..Default::default()
            });
        } else if src == CONTACT_CARD_SRC {
            // A shared contact's icon: shown in the box; the contact's
            // token sends the card again.
            out.push_str(tag);
        } else if let Some(id) = src.strip_prefix(EMOTICON_SRC) {
            out.push_str(tag);
            add(ComposeMedia {
                src: src.clone(),
                kind: "emoji".into(),
                id: id.to_string(),
                title: attr(tag, "title").unwrap_or_default(),
                unicode: alt,
                ..Default::default()
            });
        }
    }
    out.push_str(rest);
    (between_tags_trimmed(&without_empty_paragraphs(&out)), media)
}

/// The message's mentions in order (`itemid`), as (mri, mentionType).
fn mention_list(list: &serde_json::Value) -> Vec<(String, String)> {
    let mut out: Vec<(i64, String, String)> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let id = match m.get("itemid")? {
                serde_json::Value::Number(n) => n.as_i64()?,
                serde_json::Value::String(s) => s.parse().ok()?,
                _ => return None,
            };
            Some((
                id,
                m.get("mri")?.as_str()?.to_string(),
                m.get("mentionType")
                    .and_then(|t| t.as_str())
                    .unwrap_or("person")
                    .to_string(),
            ))
        })
        .collect();
    out.sort_by_key(|m| m.0);
    out.into_iter().map(|(_, mri, t)| (mri, t)).collect()
}

/// Sanitised HTML with each mention span (in order, matching `mentions`)
/// as the edit box's mention token: a link to `mention:{mri}` (or
/// `mention-everyone:`, `-channel:`, `-team:`, `-tag:`, `-contact:`), so an
/// edit sends them again. A team, channel, tag or person is one link per
/// word, each `{scheme}:{id}#e{n}` (Teams' edit box, TASK-0428, TASK-0435).
fn mentions_as_tokens(html: &str, mentions: &[(String, String)]) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    let mut k = 0;
    // Whether the last mention was a word of a person mentioned one span
    // per word (the older form, as OST and Teams sent a person before
    // Teams 26304): those words are edited, and sent, as they were.
    let mut in_word_run = false;
    while let Some(i) = rest.find("<span class=\"mention") {
        out.push_str(&rest[..i]);
        let open_end = rest[i..].find('>').map(|e| i + e + 1).unwrap_or(rest.len());
        let close = rest[open_end..]
            .find("</span>")
            .map(|e| open_end + e)
            .unwrap_or(rest.len());
        let text = &rest[open_end..close];
        let after = &rest[(close + "</span>".len()).min(rest.len())..];
        // One word each, the same person, only a space between (a person
        // picked twice in the new form has whole names, not words).
        let one_word = |t: &str| {
            let t = t.replace("&nbsp;", " ");
            !t.trim().is_empty() && !t.trim().contains(char::is_whitespace)
        };
        let next_word = mentions.get(k).is_some_and(|m| {
            let next = after.trim_start().trim_start_matches("&nbsp;").trim_start();
            let next_text = next
                .strip_prefix("<span class=\"mention")
                .and_then(|s| s.find('>').map(|e| &s[e + 1..]))
                .and_then(|s| s.find("</span>").map(|e| &s[..e]));
            m.1 == "person"
                && mentions.get(k + 1) == Some(m)
                && one_word(text)
                && next_text.is_some_and(one_word)
        });
        let word_run = std::mem::replace(&mut in_word_run, next_word) || next_word;
        match mentions.get(k) {
            Some((mri, _)) if word_run => {
                out.push_str(&format!("<a href=\"mention:{}\">{text}</a>", escape(mri)));
            }
            Some((mri, kind)) => {
                let scheme = match kind.as_str() {
                    "everyone" => "mention-everyone",
                    "channel" => "mention-channel",
                    "team" => "mention-team",
                    "tag" => "mention-tag",
                    "share-contact" => "mention-contact",
                    _ => "mention",
                };
                let words = matches!(kind.as_str(), "team" | "channel" | "tag" | "person");
                if words && !text.contains('<') {
                    // One link per word, as Teams' edit box shows them,
                    // marked as one pick so they go out as one mention.
                    let words: Vec<String> = text
                        .replace("&nbsp;", " ")
                        .split_whitespace()
                        .map(|w| format!("<a href=\"{scheme}:{}#e{k}\">{w}</a>", escape(mri)))
                        .collect();
                    out.push_str(&words.join("&nbsp;"));
                } else if kind == "person" {
                    // (A person's name with markup in it: one link, still
                    // a pick, so it goes out in Teams' wrapper.)
                    out.push_str(&format!(
                        "<a href=\"{scheme}:{}#e{k}\">{text}</a>",
                        escape(mri)
                    ));
                } else {
                    out.push_str(&format!("<a href=\"{scheme}:{}\">{text}</a>", escape(mri)));
                }
            }
            None => out.push_str(text),
        }
        k += 1;
        rest = &rest[(close + "</span>".len()).min(rest.len())..];
    }
    out.push_str(rest);
    out
}

/// HTML without the line breaks and spaces between its tags (Qt's editor
/// would keep them as a space, sent back as `<p> </p>`).
fn between_tags_trimmed(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find('>') {
        out.push_str(&rest[..=i]);
        rest = &rest[i + 1..];
        let ws = rest.len() - rest.trim_start().len();
        if rest[ws..].starts_with('<') {
            rest = &rest[ws..];
        }
    }
    out.push_str(rest);
    out
}

/// What a quoted reply to a message shows of it, as Teams' quoted-reply
/// preview (QuotedReplyContent) builds it: the text, with emoticons as
/// their character, custom emoji as `:name:`, any picture (GIF, sticker,
/// AMS image) as " 📷 ", an AMS video as " 🎥 " and list items numbered or
/// bulleted; whitespace collapsed. Teams stops taking parts once it has
/// more than 200 characters.
pub fn quote_preview(content: &str) -> String {
    const ENOUGH: usize = 200;
    let mut out = String::new();
    let mut rest = content;
    // Open lists: Some(count) for <ol>, None for <ul>.
    let mut lists: Vec<Option<usize>> = Vec::new();
    let mut skip_until: Option<String> = None;
    let push = |out: &mut String, piece: &str| {
        if out.chars().count() <= ENOUGH {
            out.push_str(piece);
        }
    };
    while let Some(lt) = rest.find('<') {
        if skip_until.is_none() {
            push(&mut out, &super::strip_html(&rest[..lt]));
        }
        let Some(gt) = rest[lt..].find('>') else {
            // The text before it is in already: only the rest is read
            // below (a `<` that opens no tag, as in "a < b", stays text).
            rest = &rest[lt..];
            break;
        };
        let tag = &rest[lt + 1..lt + gt];
        rest = &rest[lt + gt + 1..];
        let closing = tag.starts_with('/');
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();
        if let Some(until) = &skip_until {
            if closing && &name == until {
                skip_until = None;
            }
            continue;
        }
        let itemtype = attr(tag, "itemtype").unwrap_or_default();
        if !closing && (itemtype.ends_with("schema.skype.com/AMSVideo") || name == "video") {
            push(&mut out, " \u{1F3A5} ");
            if !tag.ends_with('/') {
                skip_until = Some(name);
            }
            continue;
        }
        match (name.as_str(), closing) {
            ("img", _) => {
                let alt = attr(tag, "alt").unwrap_or_default();
                if itemtype.ends_with("schema.skype.com/Emoji") {
                    push(&mut out, &alt);
                } else if itemtype.ends_with("schema.skype.com/CustomEmoji") {
                    push(&mut out, &format!(":{alt}:"));
                } else {
                    push(&mut out, " \u{1F4F7} ");
                }
            }
            ("ol", false) => lists.push(Some(0)),
            ("ul", false) => lists.push(None),
            ("ol" | "ul", true) => {
                lists.pop();
            }
            ("li", false) => match lists.last_mut() {
                Some(Some(n)) => {
                    *n += 1;
                    let n = *n;
                    push(&mut out, &format!(" {n}. "));
                }
                Some(None) => push(&mut out, " \u{2022} "),
                None => {}
            },
            ("p" | "div" | "br" | "li", _) => push(&mut out, " "),
            _ => {}
        }
    }
    if skip_until.is_none() {
        push(&mut out, &super::strip_html(rest));
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Where a shared contact's card icon goes in message HTML; the client
/// draws its contact-card icon there.
pub const CONTACT_CARD_SRC: &str = "ost-contact-card";

/// Teams' picture for the ID card emoticon it sends before a shared
/// contact (a 64 px PNG, sent inline exactly as Teams sends it).
const SHARE_CONTACT_IDCARD_PNG: &str = include_str!("share_contact_idcard.b64");

/// Where an AMS picture goes in the edit box until the client puts its
/// cached file there.
pub const IMAGE_SRC: &str = "ost-image:";

/// Where a custom emoji's picture goes in message HTML until the client
/// puts its cached file there.
pub const CUSTOM_EMOJI_SRC: &str = "ost-custom-emoji:";

/// The custom emoji pictures (document ids) a message's HTML needs.
pub fn custom_emoji_docs(html: &str) -> Vec<String> {
    marker_ids(html, CUSTOM_EMOJI_SRC)
}

/// The ids in sanitized HTML's `<img>` sources that are `prefix` and an id
/// (letters, digits, `-` and `_`, as the cleaner writes them): only an
/// `<img>`'s own `src`, never the same text in a message's words or
/// another attribute (release candidate 3 M-5, round 6 M-04).
fn marker_ids(html: &str, prefix: &str) -> Vec<String> {
    let mut ids = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find("<img") {
        let end = rest[i..].find('>').map_or(rest.len(), |e| i + e + 1);
        if let Some(id) = super::tag_attr(&rest[i..end], "src")
            .and_then(|v| v.strip_prefix(prefix))
            .filter(|id| {
                !id.is_empty()
                    && id.len() <= 200
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            })
        {
            ids.push(id.to_string());
        }
        rest = &rest[end..];
    }
    ids
}

/// Sanitised HTML with each custom emoji as `:name:` (Teams' plain-text
/// form, as in previews and notifications) and each emoticon as its
/// character.
fn custom_emoji_as_text(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(i) = rest.find("<img src=\"ost-") {
        out.push_str(&rest[..i]);
        let end = rest[i..].find('>').map(|e| i + e + 1).unwrap_or(rest.len());
        let tag = &rest[i..end];
        let alt = attr(tag, "alt").unwrap_or_default();
        if tag.contains(CUSTOM_EMOJI_SRC) {
            out.push_str(&format!(":{alt}:"));
        } else {
            out.push_str(&alt);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// Where a Teams emoticon's picture goes in message HTML until the client
/// puts its cached file there.
pub const EMOTICON_SRC: &str = "ost-emoticon:";

/// The emoticon ids a message's HTML shows.
pub fn emoticon_ids(html: &str) -> Vec<String> {
    marker_ids(html, EMOTICON_SRC)
}

/// Teams' big emoticons (async-entry BigEmoticonPreprocessor): a message of
/// only one to three emoticons or custom emoji, without other text,
/// pictures or line breaks, shows them at 50 px instead of 20.
pub fn big_emoticons(html: &str) -> bool {
    let markers = html.matches("<img src=\"ost-").count();
    if markers == 0 || markers > 3 || html.contains("<br") {
        return false;
    }
    let mut rest = html;
    let mut others = String::new();
    while let Some(i) = rest.find("<img") {
        others.push_str(&rest[..i]);
        let end = rest[i..].find('>').map(|e| i + e + 1).unwrap_or(rest.len());
        if !rest[i..end].starts_with("<img src=\"ost-") {
            return false;
        }
        rest = &rest[end..];
    }
    others.push_str(rest);
    super::strip_html(&others)
        .replace(
            ['\u{a0}', '\u{200b}', '\u{200c}', '\u{200d}', '\u{feff}'],
            "",
        )
        .trim()
        .is_empty()
}

/// The message HTML without the empty paragraphs Teams puts around GIFs,
/// stickers and pictures (`<p>&nbsp;</p>`), which show as nothing there.
fn without_empty_paragraphs(html: &str) -> String {
    let mut out = html.to_string();
    for empty in ["<p>&nbsp;</p>", "<p>\u{a0}</p>", "<p> </p>", "<p></p>"] {
        out = out.replace(empty, "");
    }
    out.trim().to_string()
}

/// Whether an `<img>` tag is a GIF or sticker from the fun picker, which,
/// and its address as QML may load it (`qt_picture_url`: Teams' sticker
/// CDN or Giphy's media hosts only, however Qt reads it).
fn media_kind(tag: &str) -> Option<(&'static str, String)> {
    let src = attr(tag, "src")?;
    let sticker = attr(tag, "itemtype").is_some_and(|t| t.ends_with("schema.skype.com/Sticker"));
    if sticker
        && let Some(u) =
            super::qt_picture_url(&src, |h| h == "teams.public.onecdn.static.microsoft")
    {
        Some(("sticker", u))
    } else {
        gif_picture_url(&src).map(|u| ("gif", u))
    }
}

/// A GIF's address as QML may load it: Giphy's media hosts only, however
/// Qt reads it (`qt_picture_url`); None for any other address.
pub fn gif_picture_url(src: &str) -> Option<String> {
    super::qt_picture_url(src, |h| h.starts_with("media") && h.ends_with(".giphy.com"))
}

/// GIFs and stickers in a message's HTML.
fn message_media(html: &str) -> Vec<MessageMedia> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find("<img") {
        let end = rest[i..].find('>').map(|e| i + e).unwrap_or(rest.len());
        let tag = &rest[i..end];
        rest = &rest[end..];
        let Some((kind, src)) = media_kind(tag) else {
            continue;
        };
        let num = |k: &str| attr(tag, k).and_then(|v| v.parse().ok()).unwrap_or(0);
        out.push(MessageMedia {
            kind: kind.to_string(),
            // A GIF comes from Giphy: not fetched while the organization's
            // policy turns optional connected experiences off (its place
            // stays, empty, with its description).
            url: if kind == "gif" && !crate::policy::current().connected_experiences_allowed() {
                String::new()
            } else {
                src
            },
            width: num("width"),
            height: num("height"),
            alt: attr(tag, "alt")
                .map(|a| super::strip_html(&a))
                .unwrap_or_default(),
        });
    }
    out
}

/// A message's inline pictures (as [`inline_images`]), for other views of
/// its HTML (the message search's answers).
pub(crate) fn inline_images_of(html: &str) -> Vec<InlineImage> {
    inline_images(html)
}

/// Teams inline images: `<img itemtype="…/AMSImage" src="https://*.asm.skype.com/…">`.
/// Only AMS hosts are accepted, since fetching them sends our token.
fn inline_images(html: &str) -> Vec<InlineImage> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find("<img") {
        let end = rest[i..].find('>').map(|e| i + e).unwrap_or(rest.len());
        let tag = &rest[i..end];
        rest = &rest[end..];
        if !tag.contains("AMSImage") {
            continue;
        }
        let Some(url) = attr(tag, "src") else {
            continue;
        };
        if !is_ams_url(&url) {
            continue;
        }
        let id = attr(tag, "itemid").unwrap_or_default();
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            continue;
        }
        let num = |k: &str| attr(tag, k).and_then(|v| v.parse().ok()).unwrap_or(0);
        out.push(InlineImage {
            id,
            url,
            width: num("width"),
            height: num("height"),
            local_path: String::new(),
        });
    }
    out
}

/// Teams video clips: `<video itemtype="…/AMSVideo" src="https://*.asm.skype.com/v1/objects/{id}/views/video" data-duration="PT16.3S">`.
/// Only media-store addresses are accepted, since fetching them sends our token.
fn inline_videos(html: &str) -> Vec<VideoClip> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find("<video") {
        let end = rest[i..].find('>').map(|e| i + e).unwrap_or(rest.len());
        let tag = &rest[i..end];
        rest = &rest[end..];
        if !attr(tag, "itemtype").is_some_and(|t| t.ends_with("schema.skype.com/AMSVideo")) {
            continue;
        }
        let Some(url) = attr(tag, "src").filter(|u| is_ams_url(u)) else {
            continue;
        };
        let Some(base) = url.strip_suffix("/views/video") else {
            continue;
        };
        let id = base.rsplit('/').next().unwrap_or_default().to_string();
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            continue;
        }
        let num = |k: &str| attr(tag, k).and_then(|v| v.parse().ok()).unwrap_or(0);
        out.push(VideoClip {
            thumb_url: format!("{base}/views/thumbnail"),
            duration: attr(tag, "data-duration")
                .map(|d| iso_seconds(&d))
                .unwrap_or_default(),
            width: num("width"),
            height: num("height"),
            id,
            url,
            thumb_local: String::new(),
        });
    }
    out
}

/// An ISO 8601 duration ("PT1M16.309S") in seconds.
fn iso_seconds(d: &str) -> f64 {
    let Some(t) = d
        .trim()
        .strip_prefix("PT")
        .or_else(|| d.trim().strip_prefix("pt"))
    else {
        return 0.0;
    };
    let (mut total, mut num) = (0.0, String::new());
    for c in t.chars() {
        match c.to_ascii_uppercase() {
            'H' => total += num.parse::<f64>().unwrap_or(0.0) * 3600.0,
            'M' => total += num.parse::<f64>().unwrap_or(0.0) * 60.0,
            'S' => total += num.parse::<f64>().unwrap_or(0.0),
            c => {
                num.push(c);
                continue;
            }
        }
        num.clear();
    }
    total
}

/// Whether a URL is on Teams' media store (where our token may go).
pub fn is_ams_url(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| {
        // AMS, or its v2 gateway (asyncgw), where recording thumbnails live.
        u.scheme() == "https"
            && u.host_str().is_some_and(|h| {
                h.ends_with(".asm.skype.com") || h.ends_with(".asyncgw.teams.microsoft.com")
            })
    })
}

/// Download an inline image (AMS object view).
/// The most an inline picture may weigh (a full-size photo is well under).
pub const INLINE_IMAGE_MAX_BYTES: usize = 64 * 1024 * 1024;

/// (Up to [`INLINE_IMAGE_MAX_BYTES`], and only a raster picture: the
/// sender chose the object, and QML shows the file with Qt's loaders.)
pub async fn fetch_image(client: &TeamsClient, url: &str) -> Result<Vec<u8>> {
    anyhow::ensure!(is_ams_url(url), "Not a Teams media URL");
    let bytes = client.ams_get_capped(url, INLINE_IMAGE_MAX_BYTES).await?;
    anyhow::ensure!(
        super::emoticons::is_raster(&bytes),
        "Not a picture OST shows inline"
    );
    Ok(bytes)
}

fn safe_url(u: &str) -> bool {
    let l = u.trim().to_ascii_lowercase();
    l.starts_with("https://") || l.starts_with("http://") || l.starts_with("mailto:")
}

/// (By its whole name: `super::tag_attr`, never a `data-` marker's.)
fn attr(tag: &str, name: &str) -> Option<String> {
    super::tag_attr(tag, name).map(super::strip_html)
}

/// Escape text that is going into HTML. Input text is already entity
/// encoded by Teams, so only stray `<` / `>` / `"` need it.
pub(crate) fn escape(t: &str) -> String {
    t.replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Turn bare http(s) URLs in a text run into links (`keep`: leave the
/// run as it is).
fn linkify(text: &str, keep: bool) -> String {
    if keep {
        return text.to_string();
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest
        .find("http://")
        .into_iter()
        .chain(rest.find("https://"))
        .min()
    {
        out.push_str(&rest[..i]);
        let url_len = rest[i..]
            .find(|c: char| c.is_whitespace() || c == '<' || c == '"')
            .unwrap_or(rest.len() - i);
        let mut url = &rest[i..i + url_len];
        // Trailing punctuation belongs to the sentence.
        while url.ends_with(['.', ',', ')', '!', '?', ';', ':']) {
            url = &url[..url.len() - 1];
        }
        out.push_str(&format!("<a href=\"{0}\">{0}</a>", url));
        rest = &rest[i + url.len()..];
    }
    out.push_str(rest);
    out
}

/// How many people one page of [`reaction_users_page`] asks for (Teams'
/// pageSizeForFetchAnnotations default).
const REACTION_USERS_PAGE: usize = 100;
/// At most this many pages for one list (10,000 people).
const REACTION_USERS_PAGES: usize = 100;

/// One page of who reacted: their MRIs, and the cursor for the next page
/// when there is one.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ReactionUsersPage {
    pub mris: Vec<String>,
    pub has_next: bool,
    pub cursor: String,
}

/// A page of the annotations answer: `{annotations: [{mri, …}], hasNext,
/// cursor}` (Teams' messageAnnotations resolver).
fn reaction_users_page_of(v: &serde_json::Value) -> ReactionUsersPage {
    ReactionUsersPage {
        mris: v["annotations"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| a["mri"].as_str())
            .filter(|m| !m.is_empty())
            .map(|m| m.rsplit("/contacts/").next().unwrap_or(m).to_string())
            .collect(),
        has_next: v["hasNext"].as_bool().unwrap_or(false),
        cursor: v["cursor"].as_str().unwrap_or_default().to_string(),
    }
}

/// One page of who reacted with `key` to a message (Teams' Unlimited
/// Reactions: `GET v1/threads/{conv}/messages/{id}/annotations
/// ?filter=Type&value={key}&pageSize=100`, the next page asked for with a
/// `cursor` header).
pub async fn reaction_users_page(
    client: &TeamsClient,
    chat_id: &str,
    message_id: &str,
    key: &str,
    cursor: &str,
) -> Result<ReactionUsersPage> {
    let url = format!(
        "{}/v1/threads/{}/messages/{}/annotations?filter=Type&value={}&pageSize={}",
        client.chat_service_url(),
        super::path_segment(chat_id),
        super::path_segment(message_id),
        super::path_segment(key),
        REACTION_USERS_PAGE
    );
    let headers: Vec<(&str, &str)> = if cursor.is_empty() {
        Vec::new()
    } else {
        vec![("cursor", cursor)]
    };
    let v: serde_json::Value = client.chat_get_with(&url, &headers).await?.json().await?;
    let page = reaction_users_page_of(&v);
    tracing::debug!(
        "who reacted page: fields {:?}, {} people, more {}",
        v.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()),
        page.mris.len(),
        page.has_next
    );
    Ok(page)
}

/// Who reacted with one key ([`reaction_users`]).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Reactors {
    /// The people, named, in the service's order.
    pub people: Vec<Reactor>,
    /// Whether that is everyone: false when a later page couldn't be had
    /// (throttled, offline, refused) or the service said there was more and
    /// gave no way to it, so the list is shown as not complete rather than
    /// as if fewer people had reacted.
    pub complete: bool,
}

/// Everyone who reacted with `key` (a pill's common key), page after page
/// as Teams' list fetches them while it's open, named, in the service's
/// order. Fails only when the first page does: a later page that fails
/// keeps the people already had, marked not complete.
pub async fn reaction_users(
    client: &TeamsClient,
    chat_id: &str,
    message_id: &str,
    key: &str,
    me: &str,
) -> Result<Reactors> {
    let mut mris: Vec<String> = Vec::new();
    let mut cursor = String::new();
    let mut complete = false;
    for _ in 0..REACTION_USERS_PAGES {
        let page = match reaction_users_page(client, chat_id, message_id, key, &cursor).await {
            Ok(page) => page,
            Err(e) if !mris.is_empty() => {
                tracing::warn!(
                    "who reacted: a later page failed, {} people kept: {e:#}",
                    mris.len()
                );
                break;
            }
            Err(e) => return Err(e),
        };
        for m in page.mris {
            if !mris.contains(&m) {
                mris.push(m);
            }
        }
        if !page.has_next {
            complete = true;
            break;
        }
        if page.cursor.is_empty() || page.cursor == cursor {
            break;
        }
        cursor = page.cursor;
    }
    let wanted: Vec<String> = mris
        .iter()
        .filter(|m| cached_name(m).is_none())
        .cloned()
        .collect();
    if !wanted.is_empty() {
        let found = super::chat::people_names(client, &wanted).await;
        for id in &wanted {
            if let Some(n) = found.get(&id.to_ascii_lowercase()) {
                remember_name(id, n);
            }
        }
    }
    let people = mris
        .into_iter()
        .map(|mri| Reactor {
            name: cached_name(&mri)
                .unwrap_or_else(|| crate::i18n::tr_id("Unknown user", "messaging:kmddh5x4")),
            me: mri == me,
            key: key.to_string(),
            time: 0,
            mri,
        })
        .collect();
    Ok(Reactors { people, complete })
}

/// Add (`on`) or remove our reaction `key` on a message.
pub async fn set_reaction(
    client: &TeamsClient,
    chat_id: &str,
    message_id: &str,
    key: &str,
    on: bool,
) -> Result<()> {
    let url = format!(
        "{}/v1/users/ME/conversations/{}/messages/{}/properties?name=emotions",
        client.chat_service_url(),
        super::path_segment(chat_id),
        super::path_segment(message_id)
    );
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default();
    let (method, body) = if on {
        (
            reqwest::Method::PUT,
            serde_json::json!({ "emotions": { "key": key, "value": now } }),
        )
    } else {
        (
            reqwest::Method::DELETE,
            serde_json::json!({ "emotions": { "key": key } }),
        )
    };
    client.chat_request(method, &url, &body).await?;
    Ok(())
}

/// The body of Teams' edit (`PUT …/messages/{id}`), built from the
/// original as Teams does: the new content, the original's client message
/// id and properties (importance, files, cards, links, mentions), the
/// quote's `qtdMsgs` when the quote stays, and `edittime`.
pub fn edit_body(
    original: &serde_json::Value,
    content: &str,
    quote: Option<&Quote>,
    edit_ms: i64,
) -> serde_json::Value {
    let props = original.get("properties").cloned().unwrap_or_default();
    let keep = |k: &str, default: &str| -> serde_json::Value {
        match props.get(k) {
            Some(serde_json::Value::String(s)) => s.clone().into(),
            Some(v) if !v.is_null() => v.to_string().into(),
            _ => default.into(),
        }
    };
    let content = match quote {
        Some(q) => format!("{}{}", quote_html(q), content),
        None => content.to_string(),
    };
    // As Teams' edit PUT (captured on winpc 2026-11-24, TASK-0265: a chat
    // message, a channel post): the message's subject and title, who may
    // reply and its cross-post kept, its media-store objects, and an empty
    // crossPostChannels.
    let mut body = serde_json::json!({
        "id": original.get("id").cloned().unwrap_or_default(),
        "type": "Message",
        "conversationid": original.get("conversationid").cloned().unwrap_or_default(),
        "content": content,
        "messagetype": "RichText/Html",
        "contenttype": "Text",
        "imdisplayname": original.get("imdisplayname").cloned().unwrap_or_default(),
        "clientmessageid": original.get("clientmessageid").cloned().unwrap_or_default(),
        "amsreferences": original.get("amsreferences").filter(|a| a.is_array()).cloned().unwrap_or_else(|| serde_json::json!([])),
        "properties": {
            "importance": keep("importance", ""),
            "subject": keep("subject", ""),
            "title": keep("title", ""),
            "cards": keep("cards", "[]"),
            "links": keep("links", "[]"),
            "mentions": keep("mentions", "[]"),
            "onbehalfof": props.get("onbehalfof").cloned().unwrap_or(serde_json::Value::Null),
            "files": keep("files", "[]"),
            "policyViolation": serde_json::Value::Null,
            "formatVariant": "TEAMS",
            "edittime": edit_ms,
        },
        "crossPostChannels": [],
    });
    for k in ["replyPermission", "crossPostId"] {
        if let Some(v) = props
            .get(k)
            .and_then(|v| v.as_str())
            .filter(|v| !v.is_empty())
        {
            body["properties"][k] = v.into();
        }
    }
    if let Some(q) = quote {
        body["properties"]["qtdMsgs"] = quoted_messages_property(q).into();
    }
    body
}

/// Edit one of our messages as Teams does: `content` is Teams HTML (the
/// editor's, formatting kept) and `quote` the quote it keeps, if any.
pub async fn edit_message_html(
    client: &TeamsClient,
    chat_id: &str,
    message_id: &str,
    content: &str,
    quote: Option<&Quote>,
    mentions: Option<&[OutMention]>,
) -> Result<()> {
    let url = format!(
        "{}/v1/users/ME/conversations/{}/messages/{}",
        client.chat_service_url(),
        super::path_segment(chat_id),
        super::path_segment(message_id)
    );
    let original: serde_json::Value = client.chat_get(&url).await?.json().await?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default();
    let mut body = edit_body(&original, content, quote, now);
    // The edited text's own mentions (an edit can add or remove them).
    if let Some(m) = mentions {
        body["properties"]["mentions"] = serde_json::to_string(m)
            .unwrap_or_else(|_| "[]".into())
            .into();
    }
    client
        .chat_request(reqwest::Method::PUT, &url, &body)
        .await?;
    Ok(())
}

/// What an edit changes besides its text: Teams' edit box keeps Attach
/// files and Actions and apps (Collaborate with Loop, Set delivery
/// options, Record video clip), measured on winpc 2026-11-23 (TASK-0263).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EditExtras {
    /// The delivery option chosen in the edit ("high", "urgent", "" for
    /// Standard); None keeps the message's.
    pub importance: Option<String>,
    /// The message's files taken out (their objectUrl).
    pub removed_files: Vec<String>,
    /// Files added (`properties.files` entries, as a send makes them).
    pub added_files: Vec<serde_json::Value>,
    /// A Loop component made in the edit.
    pub loop_component: Option<super::outbox::LoopEmbed>,
    /// Media-store objects the new content refers to (a recorded clip).
    pub ams_references: Vec<String>,
    /// The message's own Loop components taken out in the edit (their
    /// componentUrl): span and card go (Teams deletes the file as the
    /// component is discarded).
    pub removed_loops: Vec<String>,
    /// The message's own video clips taken out (their media-store ids).
    pub removed_clips: Vec<String>,
    /// A channel post's edit (Teams' post composer): its subject, who may
    /// reply ("Everyone" / "AuthorAndOwners"), and the post's type.
    pub subject: Option<String>,
    pub reply_permission: Option<String>,
    pub post: bool,
    /// Post in other channels: the post's channels besides its own, as
    /// chosen in the edit (None: unchanged), and the team's thread.
    pub cross_channels: Option<Vec<String>>,
    pub team_id: String,
}

/// The message object Teams' cross-post calls carry: the edit's body with
/// the message's own fields (link, sender, times) and the edit time as its
/// version (captured 2026-11-24).
pub fn cross_post_message(
    body: &serde_json::Value,
    original: &serde_json::Value,
) -> serde_json::Value {
    let mut m = body.clone();
    let o = |k: &str| original.get(k).cloned().unwrap_or_default();
    let conv = original
        .get("conversationid")
        .and_then(|c| c.as_str())
        .unwrap_or_default();
    let id = original
        .get("id")
        .and_then(|c| c.as_str())
        .unwrap_or_default();
    m["conversationLink"] = format!("conversation/{conv};messageid={id}").into();
    m["from"] = o("from");
    m["fromUserId"] = o("fromUserId");
    if m["fromUserId"].is_null() {
        m["fromUserId"] = original
            .get("from")
            .and_then(|f| f.as_str())
            .and_then(|f| f.rsplit("/contacts/").next())
            .unwrap_or_default()
            .into();
    }
    m["composetime"] = o("composetime");
    m["originalarrivaltime"] = o("originalarrivaltime");
    m["state"] = 0.into();
    m["version"] = m["properties"]["edittime"]
        .as_i64()
        .unwrap_or_default()
        .to_string()
        .into();
    if let Some(o) = m.as_object_mut() {
        o.remove("crossPostChannels");
    }
    m
}

/// The channels a cross-post went to (Teams' `GET {csa}/v1/teams/users/me/
/// crossposts/{id}` → successfulChannelIds: the others first, then the
/// post's own).
pub async fn cross_post_channels(client: &TeamsClient, cross_post_id: &str) -> Result<Vec<String>> {
    anyhow::ensure!(
        cross_post_id.chars().all(|c| c.is_ascii_alphanumeric()),
        "Not a cross-post"
    );
    let (base, token) = super::teams::csa(client).await?;
    let v: serde_json::Value = client
        .http()
        .get(format!(
            "{base}/v1/teams/users/me/crossposts/{cross_post_id}"
        ))
        .bearer_auth(token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(v.get("successfulChannelIds")
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|c| c.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default())
}

/// One CSA cross-post request; its reply's JSON.
async fn cross_post_request(
    client: &TeamsClient,
    method: reqwest::Method,
    path: &str,
    body: &serde_json::Value,
) -> Result<serde_json::Value> {
    let (base, token) = super::teams::csa(client).await?;
    let resp = client
        .http()
        .request(method, format!("{base}/v1/teams/{path}"))
        .bearer_auth(token)
        .json(body)
        .send()
        .await?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    anyhow::ensure!(
        status.is_success(),
        "Cross-post: {status} {}",
        text.chars().take(200).collect::<String>()
    );
    Ok(serde_json::from_str(&text).unwrap_or(serde_json::Value::Null))
}

/// Post a new post in its channel and others (Teams' Post in other
/// channels: `POST {csa}/v1/teams/users/me/crossposts` {message,
/// parentChannelId, channelIds (the others), amsStorageLocations}).
/// Returns the post's id in its channel.
pub async fn new_cross_post(
    client: &TeamsClient,
    message: &serde_json::Value,
    channel: &str,
    others: &[String],
) -> Result<String> {
    let v = cross_post_request(
        client,
        reqwest::Method::POST,
        "users/me/crossposts",
        &serde_json::json!({ "message": message, "parentChannelId": channel, "channelIds": others, "amsStorageLocations": {} }),
    )
    .await?;
    Ok(v.get("parentMessageId")
        .and_then(|p| p.as_str())
        .unwrap_or_default()
        .to_string())
}

/// Edit a post (as Teams' post composer saves it): a cross-posted post
/// through its cross-post (`PUT {csa}/v1/teams/users/me/crossposts/{id}`,
/// its channels then the ones still chosen, the post's own included); a
/// post given other channels through `POST {csa}/v1/teams/{team}/channels/
/// {channel}/posts/{post}/crosspost`; else the chat service's PUT.
async fn save_post_edit(
    client: &TeamsClient,
    url: &str,
    chat_id: &str,
    message_id: &str,
    original: &serde_json::Value,
    body: serde_json::Value,
    x: &EditExtras,
) -> Result<()> {
    let cross_id = original
        .pointer("/properties/crossPostId")
        .and_then(|c| c.as_str())
        .unwrap_or_default();
    if !cross_id.is_empty() && cross_id.chars().all(|c| c.is_ascii_alphanumeric()) {
        let others = match &x.cross_channels {
            Some(c) => c.clone(),
            None => cross_post_channels(client, cross_id)
                .await?
                .into_iter()
                .filter(|c| c != chat_id)
                .collect(),
        };
        let mut channels: Vec<String> = others.into_iter().filter(|c| c != chat_id).collect();
        channels.push(chat_id.to_string());
        cross_post_request(
            client,
            reqwest::Method::PUT,
            &format!("users/me/crossposts/{}", super::path_segment(cross_id)),
            &serde_json::json!({ "message": cross_post_message(&body, original), "originatingChannelId": chat_id, "channelIds": channels,
                                 "messageId": message_id, "amsStorageLocations": {}, "isAmsResourcesUpdated": false }),
        )
        .await?;
        return Ok(());
    }
    let others: Vec<String> = x
        .cross_channels
        .clone()
        .unwrap_or_default()
        .into_iter()
        .filter(|c| c != chat_id)
        .collect();
    if !others.is_empty() && !x.team_id.is_empty() {
        let m = cross_post_message(&body, original);
        cross_post_request(
            client,
            reqwest::Method::POST,
            &format!("{}/channels/{}/posts/{}/crosspost", super::path_segment(&x.team_id), super::path_segment(chat_id), super::path_segment(message_id)),
            &serde_json::json!({ "message": m, "parentChannelId": chat_id, "channelIds": others, "messageId": message_id, "amsStorageLocations": {} }),
        )
        .await?;
        return Ok(());
    }
    client
        .chat_request(reqwest::Method::PUT, url, &body)
        .await?;
    Ok(())
}

/// The `<video itemtype="…/AMSVideo">…</video>` elements of `html`, in
/// order, each with its media-store id.
pub fn ams_video_elements(html: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let lower = html.to_ascii_lowercase();
    let mut at = 0;
    while let Some(i) = lower[at..].find("<video").map(|i| at + i) {
        let Some(tag_end) = html[i..].find('>').map(|e| i + e + 1) else {
            break;
        };
        let tag = &html[i..tag_end];
        let end = match lower[tag_end..].find("</video>") {
            Some(e) if !tag.ends_with("/>") => tag_end + e + "</video>".len(),
            _ => tag_end,
        };
        at = end;
        if !attr(tag, "itemtype").is_some_and(|t| t.ends_with("schema.skype.com/AMSVideo")) {
            continue;
        }
        let id = attr(tag, "src")
            .and_then(|s| {
                s.split("/v1/objects/")
                    .nth(1)
                    .map(|r| r.split('/').next().unwrap_or_default().to_string())
            })
            .unwrap_or_default();
        out.push((html[i..end].to_string(), id));
    }
    out
}

/// Apply `x` to an edit's body (from [`edit_body`]), as Teams' PUT carries
/// them: `importance`, the files list (the message's less those removed,
/// then the new ones, in a send's form), a Loop component's FluidEmbedCard
/// span after the content with its card, the message's own Loop cards kept
/// (their spans written back when the editor dropped them), and
/// `amsreferences`.
pub fn apply_edit_extras(
    body: &mut serde_json::Value,
    original: &serde_json::Value,
    x: &EditExtras,
) {
    let props = original.get("properties").cloned().unwrap_or_default();
    let list = |k: &str| -> Vec<serde_json::Value> {
        match props.get(k) {
            Some(serde_json::Value::String(s)) => serde_json::from_str(s).unwrap_or_default(),
            Some(serde_json::Value::Array(a)) => a.clone(),
            _ => Vec::new(),
        }
    };
    if let Some(i) = &x.importance {
        body["properties"]["importance"] = i.clone().into();
    }
    if !x.removed_files.is_empty() || !x.added_files.is_empty() {
        // (Both sides as parse_files gives a file's address: a channel
        // record's decoded path, encoded.)
        let url_of = |f: &serde_json::Value| {
            super::files::web_address(
                f.get("objectUrl")
                    .and_then(|u| u.as_str())
                    .or_else(|| f.pointer("/fileInfo/fileUrl").and_then(|u| u.as_str()))
                    .unwrap_or_default(),
            )
        };
        let removed: Vec<String> = x
            .removed_files
            .iter()
            .map(|u| super::files::web_address(u))
            .collect();
        let mut files: Vec<serde_json::Value> = list("files")
            .into_iter()
            .filter(|f| !removed.contains(&url_of(f)))
            .collect();
        files.extend(x.added_files.iter().cloned());
        body["properties"]["files"] = serde_json::Value::String(
            serde_json::to_string(&files).unwrap_or_else(|_| "[]".into()),
        );
    }
    let mut content = body["content"].as_str().unwrap_or_default().to_string();
    // The message's own video clips (Teams' edit box shows them over the
    // text): those kept go back before it, as the message had them; one
    // taken out leaves its empty paragraph (captured 2026-11-24: "<p>&nbsp;
    // </p><p>text</p>").
    let original_content = original
        .get("content")
        .and_then(|c| c.as_str())
        .unwrap_or_default();
    let videos = ams_video_elements(original_content);
    if !videos.is_empty() {
        let kept: String = videos
            .iter()
            .filter(|(_, id)| !x.removed_clips.contains(id))
            .map(|(h, _)| h.as_str())
            .collect();
        // (A clip recorded in the edit already brought its paragraph.)
        let rest = content
            .strip_prefix("<p>&nbsp;</p>")
            .unwrap_or(&content)
            .to_string();
        content = format!("<p>&nbsp;</p>{kept}{rest}");
    }
    let mut cards: Vec<serde_json::Value> = list("cards");
    let fluid =
        |c: &serde_json::Value| c["contentType"] == "application/vnd.microsoft.card.fluidEmbedCard";
    // Loop components taken out: their card and span go.
    let removed: Vec<String> = cards
        .iter()
        .filter(|c| {
            fluid(c)
                && c.pointer("/content/componentUrl")
                    .and_then(|u| u.as_str())
                    .is_some_and(|u| x.removed_loops.iter().any(|r| r == u))
        })
        .filter_map(|c| c["cardClientId"].as_str().map(str::to_string))
        .collect();
    for id in &removed {
        content = content.replace(&super::outbox::loop_embed_span(id), "");
        content = content.replace(
            &format!(
                "<span itemtype=\"http://schema.skype.com/FluidEmbedCard\" itemid=\"{id}\"></span>"
            ),
            "",
        );
    }
    let cards_changed = !removed.is_empty() || x.loop_component.is_some();
    cards.retain(|c| {
        !(fluid(c)
            && c["cardClientId"]
                .as_str()
                .is_some_and(|id| removed.iter().any(|r| r == id)))
    });
    // The others stay, span and card.
    for c in cards.iter().filter(|c| fluid(c)) {
        let id = c["cardClientId"].as_str().unwrap_or_default();
        if !id.is_empty() && !content.contains(&format!("itemid=\"{id}\"")) {
            content.push_str(&super::outbox::loop_embed_span(id));
        }
    }
    if let Some(l) = &x.loop_component {
        content.push_str(&super::outbox::loop_embed_span(&l.card_client_id));
        let new: Vec<serde_json::Value> =
            serde_json::from_str(&super::outbox::loop_embed_cards(l)).unwrap_or_default();
        cards.extend(new);
    }
    if cards_changed {
        body["properties"]["cards"] = serde_json::Value::String(
            serde_json::to_string(&cards).unwrap_or_else(|_| "[]".into()),
        );
    }
    body["content"] = content.into();
    // The media-store objects still in it, and new ones.
    let mut ams: Vec<serde_json::Value> = body["amsreferences"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|a| {
            !a.as_str()
                .is_some_and(|a| x.removed_clips.iter().any(|r| r == a))
        })
        .collect();
    for a in &x.ams_references {
        if !ams.iter().any(|v| v.as_str() == Some(a.as_str())) {
            ams.push(a.clone().into());
        }
    }
    body["amsreferences"] = serde_json::Value::Array(ams);
    // A post's subject, who may reply, its type.
    if let Some(s) = &x.subject {
        body["properties"]["subject"] = s.clone().into();
    }
    if let Some(r) = x.reply_permission.as_ref().filter(|r| !r.is_empty()) {
        body["properties"]["replyPermission"] = r.clone().into();
    }
    if x.post {
        let announcement = list("cards")
            .iter()
            .any(|c| c["contentType"] == ANNOUNCEMENT_BANNER);
        body["postType"] = if announcement {
            "Announcement"
        } else {
            "Standard"
        }
        .into();
    }
}

/// Edit one of our messages as Teams' edit box does: the text (Teams HTML),
/// its quote and mentions, and what [`EditExtras`] adds or takes out.
pub async fn edit_message_with(
    client: &TeamsClient,
    chat_id: &str,
    message_id: &str,
    content: &str,
    quote: Option<&Quote>,
    mentions: Option<&[OutMention]>,
    extras: &EditExtras,
) -> Result<()> {
    let url = format!(
        "{}/v1/users/ME/conversations/{}/messages/{}",
        client.chat_service_url(),
        super::path_segment(chat_id),
        super::path_segment(message_id)
    );
    let original: serde_json::Value = client.chat_get(&url).await?.json().await?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default();
    let mut body = edit_body(&original, content, quote, now);
    if let Some(m) = mentions {
        body["properties"]["mentions"] = serde_json::to_string(m)
            .unwrap_or_else(|_| "[]".into())
            .into();
    }
    apply_edit_extras(&mut body, &original, extras);
    save_post_edit(client, &url, chat_id, message_id, &original, body, extras).await
}

/// Edit one of our messages to plain text, keeping its quote.
pub async fn edit_message(
    client: &TeamsClient,
    chat_id: &str,
    message_id: &str,
    text: &str,
) -> Result<()> {
    let url = format!(
        "{}/v1/users/ME/conversations/{}/messages/{}",
        client.chat_service_url(),
        super::path_segment(chat_id),
        super::path_segment(message_id)
    );
    let original: serde_json::Value = client.chat_get(&url).await?.json().await?;
    let (quote, _) = split_quote(original["content"].as_str().unwrap_or_default());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default();
    let content = format!("<p>{}</p>", html_escape(text));
    let body = edit_body(&original, &content, quote.as_ref(), now);
    client
        .chat_request(reqwest::Method::PUT, &url, &body)
        .await?;
    Ok(())
}

/// Delete one of our messages.
pub async fn delete_message(client: &TeamsClient, chat_id: &str, message_id: &str) -> Result<()> {
    // Teams' deleteMessage: a soft delete, so it can be undone.
    let url = format!(
        "{}/v1/users/ME/conversations/{}/messages/{}?behavior=softDelete",
        client.chat_service_url(),
        super::path_segment(chat_id),
        super::path_segment(message_id)
    );
    client
        .chat_request(reqwest::Method::DELETE, &url, &serde_json::json!({}))
        .await?;
    Ok(())
}

/// Undo a delete, as Teams' undeleteMessage does: remove the message's
/// `deletetime` property.
pub async fn undelete_message(client: &TeamsClient, chat_id: &str, message_id: &str) -> Result<()> {
    let url = format!(
        "{}/v1/users/ME/conversations/{}/messages/{}/properties?name=deletetime",
        client.chat_service_url(),
        super::path_segment(chat_id),
        super::path_segment(message_id)
    );
    client
        .chat_request(
            reqwest::Method::DELETE,
            &url,
            &serde_json::json!({ "deletetime": null }),
        )
        .await?;
    Ok(())
}

/// Escape plain text for a message body (line breaks become <br>).
fn html_escape(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\n', "<br>")
}

/// Mark a chat read up to `last_message_id` (our consumption horizon; the
/// other side sees it as a read receipt, other clients clear the unread).
pub async fn mark_read(
    client: &TeamsClient,
    chat_id: &str,
    last_message_id: &str,
    last_client_message_id: &str,
) -> Result<()> {
    let url = format!(
        "{}/v1/users/ME/conversations/{}/properties?name=consumptionhorizon",
        client.chat_service_url(),
        super::path_segment(chat_id)
    );
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default();
    let body = serde_json::json!({
        "consumptionhorizon": format!("{last_message_id};{now};{last_client_message_id}")
    });
    client
        .chat_request(reqwest::Method::PUT, &url, &body)
        .await?;
    if let Ok(id) = last_message_id.parse::<u64>() {
        remember_read_position(chat_id, id);
    }
    Ok(())
}

/// How far the other members of a chat have read (Teams' Seen rule over
/// `/threads/{id}/consumptionhorizons` and the chat's members). Teams only
/// publishes horizons for members who have read receipts on, so a member
/// without one means "not shared": `None`, as Teams has it.
pub async fn peer_read_horizon(client: &TeamsClient, chat_id: &str) -> Result<Option<SeenRule>> {
    use super::missing::{What, asked, found_missing, known_missing};
    // (Refused once, "You don't have access to this": no read receipts in
    // this chat, and not asked again until a push names it; TASK-0916.)
    if known_missing(client, What::ReadHorizons(chat_id)) {
        return Ok(None);
    }
    let at = asked(What::ReadHorizons(chat_id));
    let url = format!(
        "{}/v1/threads/{}/consumptionhorizons",
        client.chat_service_url(),
        super::path_segment(chat_id)
    );
    let resp = match client.chat_get(&url).await {
        Ok(r) => r,
        Err(e) if format!("{e:#}").contains("HTTP 403") => {
            tracing::debug!(chat = chat_id, "read horizons refused: none in this chat");
            found_missing(client, What::ReadHorizons(chat_id), at);
            return Ok(None);
        }
        Err(e) => return Err(e),
    };
    let text = resp.text().await.context("Consumption horizons reply")?;
    let me = client.self_mri().unwrap_or_default();
    let members = chat_member_ids(client, chat_id).await?;
    rosters()
        .lock()
        .unwrap()
        .insert(chat_id.to_string(), members.len());
    let rule = peer_horizon(&text, &me, &members);
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
        kept_horizons()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(chat_id.to_string(), (v, me, members));
    }
    Ok(rule)
}

/// Each chat's members' read horizons as last read (the reply, you, its
/// members): a read receipt pushed later moves one of them (TASK-0849).
type KeptHorizons = std::collections::HashMap<String, (serde_json::Value, String, Vec<String>)>;
fn kept_horizons() -> &'static std::sync::Mutex<KeptHorizons> {
    static KEPT: std::sync::OnceLock<std::sync::Mutex<KeptHorizons>> = std::sync::OnceLock::new();
    KEPT.get_or_init(Default::default)
}

/// Keep `chat_id`'s horizons as a read of them would (tests only).
#[cfg(any(test, feature = "test-support"))]
#[cfg_attr(ost_coverage, coverage(off))]
pub fn keep_horizons_for_tests(
    chat_id: &str,
    horizons: serde_json::Value,
    me: &str,
    members: Vec<String>,
) {
    kept_horizons()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(chat_id.to_string(), (horizons, me.to_string(), members));
}

/// The chat's Seen rule from its horizons as last read, with any read
/// receipt pushed since (None when they weren't read): what a load applies,
/// so a receipt that came while it ran isn't lost (Codex on #726).
pub fn kept_seen_rule(chat_id: &str) -> Option<Option<SeenRule>> {
    let kept = kept_horizons().lock().unwrap_or_else(|e| e.into_inner());
    let (v, me, members) = kept.get(chat_id)?;
    Some(peer_horizon(&v.to_string(), me, members))
}

/// The chat's Seen rule after a member's pushed read receipt (`user`'s
/// horizon and visibility time), from its horizons as last read with that
/// one moved, as Teams applies the push without reading them again
/// (TASK-0849). None when they weren't read yet (read them then);
/// Some(None) when receipts don't apply to the chat.
///
/// A receipt without a visibility time (Teams free's) keeps the one kept
/// for the member; a receipt older than the member's kept horizon (its read
/// time, the horizon's second part, is earlier: an older batch applied
/// after a newer one) changes nothing (Codex on #726).
pub fn seen_after_receipt(
    chat_id: &str,
    user: &str,
    horizon: &str,
    visibility_time: Option<u64>,
) -> Option<Option<SeenRule>> {
    let mut kept = kept_horizons().lock().unwrap_or_else(|e| e.into_inner());
    let (v, me, members) = kept.get_mut(chat_id)?;
    let list = v
        .as_object_mut()?
        .entry("consumptionhorizons")
        .or_insert_with(|| serde_json::json!([]))
        .as_array_mut()?;
    let read_at = |h: &str| h.split(';').nth(1).and_then(|t| t.parse::<u64>().ok());
    let found = list.iter_mut().find(|h| {
        h.get("id")
            .and_then(|i| i.as_str())
            .is_some_and(|i| i.eq_ignore_ascii_case(user))
    });
    let stale = found.as_ref().is_some_and(|h| {
        let was = h
            .get("consumptionhorizon")
            .and_then(|c| c.as_str())
            .and_then(read_at);
        matches!((read_at(horizon), was), (Some(new), Some(was)) if new < was)
    });
    if !stale {
        let mut entry = serde_json::json!({ "id": user, "consumptionhorizon": horizon });
        let visibility = visibility_time.map(serde_json::Value::from).or_else(|| {
            found
                .as_ref()
                .and_then(|h| h.get("messageVisibilityTime").cloned())
        });
        if let Some(t) = visibility {
            entry["messageVisibilityTime"] = t;
        }
        match found {
            Some(h) => *h = entry,
            None => list.push(entry),
        }
    }
    Some(peer_horizon(&v.to_string(), me, members))
}

/// A chat's members' MRIs: a 1:1 chat's two from its id, else the ones read
/// last, else from the chat service.
pub async fn chat_member_ids(client: &TeamsClient, chat_id: &str) -> Result<Vec<String>> {
    // (A work account's: a personal account's 1:1 ids don't spell MRIs.)
    if !client.is_personal()
        && let Some(pair) = one_on_one_members(chat_id)
    {
        return Ok(pair);
    }
    match super::chat::known_member_ids(chat_id) {
        Some(m) if !m.is_empty() => Ok(m),
        _ => super::chat::thread_member_ids(client, chat_id).await,
    }
}

/// A 1:1 chat's members from its id (`19:{a}_{b}@unq.gbl.spaces`).
pub fn one_on_one_members(chat_id: &str) -> Option<Vec<String>> {
    let inner = chat_id
        .strip_prefix("19:")?
        .strip_suffix("@unq.gbl.spaces")?;
    let ids: Vec<String> = inner
        .split('_')
        .filter(|id| !id.is_empty())
        .map(crate::identity::user_mri)
        .collect();
    (ids.len() == 2).then_some(ids)
}

fn rosters() -> &'static std::sync::Mutex<std::collections::HashMap<String, usize>> {
    use std::sync::{Mutex, OnceLock};
    static ROSTERS: OnceLock<Mutex<std::collections::HashMap<String, usize>>> = OnceLock::new();
    ROSTERS.get_or_init(Default::default)
}

/// How many members a chat had when its read horizons were last read.
pub fn roster_size(chat_id: &str) -> Option<usize> {
    rosters().lock().unwrap().get(chat_id).copied()
}

/// Teams' group-chat roster limit for typing indicators and read receipts
/// (`maxRosterSizeInGroupChatChatServiceLimit`, live 20).
pub const MAX_ROSTER: usize = 20;

/// When a message counts as Seen, by Teams' rule (module 434910 `Ln`):
/// `arrival ≤ read_to` (the lowest of the other members' horizons) and
/// `arrival ≥ visible_from` (the latest time any of them could see it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeenRule {
    pub read_to: u64,
    pub visible_from: u64,
}

/// A consumption horizon's arrival time as Teams parses one (298781 `p`
/// and `r`): "arrivalMs;timestampMs;clientMsgId", all three present and the
/// first two numbers, else 0.
pub fn horizon_arrival(h: &str) -> u64 {
    match h.split(';').collect::<Vec<_>>().as_slice() {
        [a, t, c] if !a.is_empty() && !c.is_empty() && t.parse::<f64>().is_ok() => {
            a.parse::<u64>().unwrap_or(0)
        }
        _ => 0,
    }
}

/// A member's `messageVisibilityTime` (a number, or one in a string).
fn visibility_time(h: &serde_json::Value) -> u64 {
    h.get("messageVisibilityTime")
        .and_then(|t| {
            t.as_u64()
                .or_else(|| t.as_str().and_then(|s| s.parse().ok()))
        })
        .unwrap_or(0)
}

/// The other current members' horizons (298781 `a`): `None` unless every
/// other member has one (Teams logs "consumption horizons mismatch with
/// members" and shows no Seen), as when someone has read receipts off.
pub fn others_horizons<'a>(
    v: &'a serde_json::Value,
    me: &str,
    members: &[String],
) -> Option<Vec<&'a serde_json::Value>> {
    let all = v.get("consumptionhorizons")?.as_array()?;
    let member = |id: &str| members.iter().any(|m| m.eq_ignore_ascii_case(id));
    let others: Vec<&serde_json::Value> = all
        .iter()
        .filter(|h| {
            h.get("id")
                .and_then(|i| i.as_str())
                .is_some_and(|i| !i.eq_ignore_ascii_case(me) && member(i))
        })
        .collect();
    let expected = members
        .iter()
        .filter(|m| !m.eq_ignore_ascii_case(me))
        .count();
    (others.len() == expected).then_some(others)
}

/// Teams' Seen rule from a `/threads/{id}/consumptionhorizons` reply and the
/// chat's members (298781 `a` and `c`). None when receipts don't apply:
/// fewer than 2 or more than 20 members, or another member has no horizon.
/// Like Teams, a horizon counts only with a `messageVisibilityTime` (and
/// with none that counts, nothing is Seen).
pub fn peer_horizon(json: &str, me: &str, members: &[String]) -> Option<SeenRule> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if !(2..=MAX_ROSTER).contains(&members.len()) {
        return None;
    }
    let others = others_horizons(&v, me, members)?;
    if others.is_empty() {
        return None;
    }
    let mut read_to = u64::MAX;
    let mut visible_from = 0u64;
    for h in others {
        let vis = visibility_time(h);
        let ch = h
            .get("consumptionhorizon")
            .and_then(|c| c.as_str())
            .unwrap_or_default();
        if vis == 0 || ch.is_empty() {
            continue;
        }
        read_to = read_to.min(horizon_arrival(ch));
        visible_from = visible_from.max(vis);
    }
    // (None counted: Teams' sentinels would call everything Seen; nothing
    // is, as with no horizons at all.)
    (read_to != u64::MAX).then_some(SeenRule {
        read_to,
        visible_from,
    })
}

/// How far you had read a chat: the message id in your consumption horizon.
/// What the chat service says of a conversation that the lists don't
/// always carry.
#[derive(Debug, Default, PartialEq)]
pub struct ConversationFacts {
    /// When you removed its history (Teams' `clearHistoryTime`, ms):
    /// messages up to then aren't shown.
    pub cleared_ms: Option<u64>,
    /// A channel's layout (`threadProperties.chatModalityType`:
    /// "Conversational" or "PostReply"); the teams list leaves it out for
    /// some members.
    pub modality: Option<String>,
}

impl ConversationFacts {
    pub fn from_reply(v: &serde_json::Value) -> Self {
        Self {
            cleared_ms: v
                .pointer("/properties/clearHistoryTime")
                .and_then(|h| {
                    h.as_str()
                        .and_then(|s| s.parse().ok())
                        .or_else(|| h.as_u64())
                })
                .filter(|t| *t > 0),
            modality: v
                .pointer("/threadProperties/chatModalityType")
                .and_then(|m| m.as_str())
                .filter(|m| !m.is_empty())
                .map(str::to_string),
        }
    }
}

/// A channel's layout from its thread (`/v1/threads/{id}`,
/// `properties.chatModalityType`), which members can read before they've
/// opened the channel (their own conversation of it doesn't exist yet).
pub async fn thread_modality(client: &TeamsClient, thread_id: &str) -> Result<Option<String>> {
    let v = super::thread_read::thread_view(client, thread_id).await?;
    Ok(v.pointer("/properties/chatModalityType")
        .and_then(|m| m.as_str())
        .filter(|m| !m.is_empty())
        .map(str::to_string))
}

pub async fn conversation_facts(client: &TeamsClient, chat_id: &str) -> Result<ConversationFacts> {
    let v = super::thread_read::conversation_view(client, chat_id).await?;
    Ok(ConversationFacts::from_reply(&v))
}

pub async fn my_read_horizon(client: &TeamsClient, chat_id: &str) -> Result<Option<u64>> {
    Ok(conversation_state(client, chat_id).await?.1)
}

/// A conversation's facts and your read position, from one read of it
/// (the same reply carries both: a chat's open asks once, TASK-0457; and
/// its suggested replies share it, TASK-0916).
pub async fn conversation_state(
    client: &TeamsClient,
    chat_id: &str,
) -> Result<(ConversationFacts, Option<u64>)> {
    let v = super::thread_read::conversation_view(client, chat_id).await?;
    let position = read_position(
        v.pointer("/properties/consumptionhorizon")
            .and_then(|h| h.as_str()),
        v.pointer("/properties/consumptionHorizonBookmark")
            .and_then(|h| h.as_str()),
    );
    Ok((ConversationFacts::from_reply(&v), position))
}

/// The read position this run last knew for each chat: the chat list's
/// (its loads) and our own (mark_read), whichever is later. Teams keeps its
/// own horizon until it opens a chat, so another device reading the chat
/// meanwhile doesn't take its "Last read" line away (Teams desktop 26334,
/// 278429 `y` / 982756 `_`; TASK-0770).
static KNOWN_READ: std::sync::Mutex<Option<std::collections::HashMap<String, u64>>> =
    std::sync::Mutex::new(None);

/// Note a read position for `chat_id` (kept only if it's later than the
/// one known).
pub fn remember_read_position(chat_id: &str, position: u64) {
    let mut known = KNOWN_READ.lock().unwrap_or_else(|e| e.into_inner());
    let entry = known
        .get_or_insert_with(Default::default)
        .entry(chat_id.to_string())
        .or_insert(position);
    *entry = (*entry).max(position);
}

/// Note your own Mark as unread (its bookmark): the read position known
/// for `chat_id` becomes `position`, even if an earlier one was later, so
/// the chat opens with the line where you put it.
pub fn bookmark_read_position(chat_id: &str, position: u64) {
    KNOWN_READ
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(Default::default)
        .insert(chat_id.to_string(), position);
}

/// The read position this run knew for `chat_id`, if any.
pub fn known_read_position(chat_id: &str) -> Option<u64> {
    KNOWN_READ
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|m| m.get(chat_id).copied())
}

/// The read position a chat opens with (its "Last read" line goes after
/// it): the server's, or the one this run knew if that is earlier.
pub fn opening_read_position(server: Option<u64>, known: Option<u64>) -> Option<u64> {
    match (server, known) {
        (Some(s), Some(k)) => Some(s.min(k)),
        (s, k) => s.or(k),
    }
}

/// Your read position: the consumption horizon, unless Mark as unread
/// set the bookmark after it (both "{id};{time};{clientMessageId}"), as
/// Teams reads them: then the bookmark's.
pub fn read_position(horizon: Option<&str>, bookmark: Option<&str>) -> Option<u64> {
    let parse = |s: &str| {
        let mut it = s.split(';');
        let id = it.next()?.parse::<u64>().ok()?;
        let time = it.next().and_then(|t| t.parse::<u64>().ok()).unwrap_or(0);
        Some((id, time))
    };
    let h = horizon.and_then(parse);
    match (h, bookmark.and_then(parse)) {
        (Some((_, ht)), Some((bid, bt))) if bt >= ht => Some(bid),
        (None, Some((bid, _))) => Some(bid),
        (Some((hid, _)), _) => Some(hid),
        (None, None) => None,
    }
}

/// Teams' "deleted by admin" (properties.adminDelete, any truthy value)
/// or a hard delete for data spillage (`hardDeleteReason`
/// "DataSpillageDeleteMessage" with a `hardDeleteTime`).
pub fn deleted_by_admin(props: &serde_json::Value) -> bool {
    let truthy = |v: &serde_json::Value| match v {
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::String(s) => !s.is_empty() && !s.eq_ignore_ascii_case("false"),
        serde_json::Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        _ => false,
    };
    props.get("adminDelete").is_some_and(truthy)
        || (props.get("hardDeleteReason").and_then(|r| r.as_str())
            == Some("DataSpillageDeleteMessage")
            && props.get("hardDeleteTime").is_some_and(truthy))
}

/// Flag the first message from someone else after `horizon` (your read
/// position when the chat was opened): Teams' "Last read" line goes above
/// it (212529 `sn`: not a control message, call or event; none when the
/// horizon is 0, a chat never read).
pub fn mark_first_unread(timeline: &mut [MessageView], horizon: Option<u64>) {
    for m in timeline.iter_mut() {
        m.first_unread = false;
    }
    let Some(h) = horizon.filter(|h| *h > 0) else {
        return;
    };
    if let Some(m) = timeline
        .iter_mut()
        .find(|m| !m.mine && m.kind == "message" && m.id.parse::<u64>().is_ok_and(|id| id > h))
    {
        m.first_unread = true;
    }
}

/// Mark your messages up to `horizon` as seen.
pub fn apply_seen(timeline: &mut [MessageView], rule: Option<SeenRule>) {
    let Some(r) = rule else { return };
    for m in timeline.iter_mut().filter(|m| m.mine) {
        m.seen =
            m.id.parse::<u64>()
                .is_ok_and(|id| id <= r.read_to && id >= r.visible_from);
    }
}

/// A chat's newest message: its id and client message id.
async fn latest_message(client: &TeamsClient, chat_id: &str) -> Result<(String, String)> {
    let url = format!(
        "{}/v1/users/ME/conversations/{}?view=msnp24Equivalent",
        client.chat_service_url(),
        super::path_segment(chat_id)
    );
    let v: serde_json::Value = client
        .chat_get(&url)
        .await?
        .json()
        .await
        .context("Conversation reply")?;
    let listed = v
        .get("lastMessage")
        .and_then(|l| Some((l, l.get("id")?.as_str().filter(|i| !i.is_empty())?)));
    let Some((last, id)) = listed else {
        // A chat listed without its last message (only the AddMember that
        // made it, TASK-0707): the one OST keeps from a push or a sync.
        return super::quiet_chats::newest_of(client, chat_id).context("Chat has no messages");
    };
    let client_id = last
        .get("clientmessageid")
        .and_then(|i| i.as_str())
        .unwrap_or(id);
    Ok((id.to_string(), client_id.to_string()))
}

/// Mark a chat read up to its newest message (for "Mark all as read").
pub async fn mark_chat_read_to_latest(client: &TeamsClient, chat_id: &str) -> Result<()> {
    let (id, client_id) = latest_message(client, chat_id).await?;
    mark_read(client, chat_id, &id, &client_id).await
}

/// Mark a chat unread from its newest message, as the chat list's Mark as
/// unread does (Teams' consumption-horizon bookmark).
pub async fn mark_chat_unread_from_latest(client: &TeamsClient, chat_id: &str) -> Result<()> {
    let (id, client_id) = latest_message(client, chat_id).await?;
    let arrival = id.parse::<i64>().context("Message id is not a time")?;
    super::msgactions::mark_unread(client, chat_id, arrival, &client_id).await
}

/// Whether read receipts are on (the `readReceiptsEnabled` user property;
/// Teams treats a missing value as on).
pub async fn read_receipts_enabled(client: &TeamsClient) -> Result<bool> {
    let v = super::user_props::user_properties(client).await?;
    Ok(v.get("readReceiptsEnabled")
        .and_then(|r| r.as_str())
        .is_none_or(|r| !r.eq_ignore_ascii_case("false")))
}

/// Turn read receipts on or off, as Teams' Settings toggle does.
pub async fn set_read_receipts_enabled(client: &TeamsClient, on: bool) -> Result<()> {
    let url = format!(
        "{}/v1/users/ME/properties?name=readReceiptsEnabled",
        client.chat_service_url()
    );
    client
        .chat_request(
            reqwest::Method::PUT,
            &url,
            &serde_json::json!({ "readReceiptsEnabled": if on { "true" } else { "false" } }),
        )
        .await?;
    Ok(())
}

/// Turn the rich text Qt's editor produces (`getFormattedText`: a full HTML
/// document with styled spans) into the small, safe HTML Teams sends:
/// paragraphs, line breaks, b/i/u/s, lists and http(s) links. Everything
/// else (head, styles, fonts, colours, scripts) is dropped; text keeps the
/// escaping Qt gave it.
pub fn teams_html_from_editor(qt: &str) -> String {
    teams_html_and_mentions(qt).0
}

/// A mention in a message we send (Teams' `properties.mentions` entry).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct OutMention {
    #[serde(rename = "@type")]
    pub kind: &'static str,
    /// Sent as a string, as Teams sends it (`"itemid":"0"`).
    #[serde(serialize_with = "serialize_itemid")]
    pub itemid: usize,
    pub mri: String,
    #[serde(rename = "mentionType")]
    pub mention_type: &'static str,
    #[serde(rename = "displayName")]
    pub display_name: String,
    /// A bot's app (Teams sends `mentionType: "bot"` with the agent's app
    /// id; a Channel Agent answers only mentions that carry it).
    #[serde(rename = "appId", skip_serializing_if = "String::is_empty")]
    pub app_id: String,
}

/// What lies between two links of one pick, when it is only spaces or
/// nothing, maybe in formatting opened and closed there (Qt puts a
/// formatted space between a bold mention's words in `<b>&nbsp;</b>`, or
/// in a style span of its own): whether there is a space (two words) or
/// not (one word in two runs, part of it formatted). None for anything
/// else.
fn spaces_between(html: &str) -> Option<bool> {
    let mut text = String::new();
    let mut open: Vec<String> = Vec::new();
    let mut rest = html;
    while let Some(lt) = rest.find('<') {
        text.push_str(&rest[..lt]);
        let gt = rest[lt..].find('>')?;
        let tag = &rest[lt + 1..lt + gt];
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        if !matches!(name.as_str(), "span" | "b" | "i" | "u" | "s") {
            return None;
        }
        if tag.starts_with('/') {
            if open.pop().as_deref() != Some(name.as_str()) {
                return None;
            }
        } else {
            open.push(name);
        }
        rest = &rest[lt + gt + 1..];
    }
    text.push_str(rest);
    let text = text.replace("&nbsp;", " ");
    (open.is_empty() && text.chars().all(char::is_whitespace)).then_some(!text.is_empty())
}

fn serialize_itemid<S: serde::Serializer>(itemid: &usize, s: S) -> Result<S::Ok, S::Error> {
    s.collect_str(itemid)
}

/// Editor HTML to Teams HTML, with the editor's mention tokens (links to
/// `mention:{mri}`) turned into Teams' mention spans
/// (`<span itemtype="http://schema.skype.com/Mention" itemscope="" itemid="N">`)
/// and listed for `properties.mentions`.
/// Something the fun picker put in the compose box as an `<img>` (keyed by
/// that image's `src`), sent as Teams sends it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ComposeMedia {
    /// The `src` the compose box shows it with.
    pub src: String,
    /// "emoji", "gif" or "sticker".
    pub kind: String,
    /// Emoji: the emoticon id; its description and unicode character.
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub unicode: String,
    /// GIF or sticker: what's sent, and its size.
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    /// "image": the local PNG to upload first.
    #[serde(default)]
    pub path: String,
    /// "pasted": the picture file's size in bytes.
    #[serde(default)]
    pub file_size: u64,
}

/// Teams' HTML for a picked emoticon, GIF or sticker (captured from Teams'
/// own messages). Emoticons sit in the line; GIFs and stickers get their own
/// block between empty paragraphs.
pub fn compose_media_html(m: &ComposeMedia) -> String {
    match m.kind.as_str() {
        "emoji" => format!(
            "<span title=\"{t}\" type=\"({id})\" class=\"animated-emoticon-20-{id}\" itemscope=\"\"><img itemscope=\"\" itemtype=\"http://schema.skype.com/Emoji\" itemid=\"{id}\" src=\"https://statics.teams.cdn.office.net/evergreen-assets/personal-expressions/v2/assets/emoticons/{id}/default/20_f.png\" title=\"{t}\" alt=\"{u}\" style=\"width:20px; height:20px\"></span>",
            t = attr_escaped(&m.title),
            id = attr_escaped(&m.id),
            u = attr_escaped(&m.unicode),
        ),
        "gif" => {
            // Teams fits a GIF into 444 x 250 (480 x 270 went out as 444 x 250).
            let (w, h) = fit(m.width, m.height, 444, 250);
            format!(
                "</p><p>&nbsp;</p>\n<img src=\"{}\" width=\"{w}\" height=\"{h}\" alt=\"{} (GIF Image)\" style=\"height:auto; margin-top:4px; max-width:100%\">\n<p>&nbsp;</p><p>",
                attr_escaped(&m.url),
                attr_escaped(&m.title)
            )
        }
        // A picture uploaded to AMS (a captioned sticker): `url` is the
        // object's imgo view and `id` its object id, as Teams sends it (the
        // service prefixes the element id with "x_" itself).
        "image" => {
            let (w, h) = fit(m.width, m.height, 240, 180);
            format!(
                "</p><p>&nbsp;</p>\n<img src=\"{u}\" width=\"{w}\" height=\"{h}\" itemscope=\"image/png\" itemtype=\"http://schema.skype.com/AMSImage\" alt=\"{t}\" id=\"{id}\" itemid=\"{id}\">\n<p>&nbsp;</p><p>",
                u = attr_escaped(&m.url),
                t = attr_escaped(&m.title),
                id = attr_escaped(&m.id),
            )
        }
        // A picture pasted into the box (measured on winpc 2026-11-20, "OST
        // TEST 203 pasted picture"): in its own paragraph at its own size,
        // uploaded to AMS (`id` the object, `url` its imgo view), with
        // Teams' inline-image attributes and the file's size.
        "pasted" => format!(
            "</p><p><img src=\"{u}\" itemtype=\"http://schema.skype.com/AMSImage\" itemscope=\"png\" data-loading-state=\"success\" data-inline-image=\"true\" data-file-size=\"{size}\" width=\"{w}\" height=\"{h}\" alt=\"image\" aria-description=\"has context menu\" id=\"{id}\" itemid=\"{id}\" href=\"{u}\" target-src=\"{u}\"></p><p>",
            u = attr_escaped(&m.url),
            id = attr_escaped(&m.id),
            size = m.file_size,
            w = m.width,
            h = m.height,
        ),
        // A custom emoji (CustomEmojiSerializer): `id` "{name};{documentId}",
        // `url` its imgt2_anim view, `title` its name.
        "custom" => format!(
            "<span contenteditable=\"false\"><img alt=\"{n}\" itemid=\"{id}\" itemtype=\"http://schema.skype.com/CustomEmoji\" src=\"{u}\" style=\"width:20px;height:20px;\"></span>",
            n = attr_escaped(&m.title),
            id = attr_escaped(&m.id),
            u = attr_escaped(&m.url),
        ),
        "sticker" => format!(
            "</p><p>&nbsp;</p>\n<img src=\"{}\" height=\"180\" alt=\"{}\" width=\"180\" itemtype=\"http://schema.skype.com/Sticker\">\n<p>&nbsp;</p><p>",
            attr_escaped(&m.url),
            attr_escaped(&m.title)
        ),
        _ => String::new(),
    }
}

/// The highlight, font colour and size of a compose span (`style`, lower
/// case without spaces) as Teams writes them: `background-color:#FDD472;
/// color:#B6424C; font-size:x-large` (Large 24 px, Small 13 px).
fn teams_text_style(style: &str) -> Option<String> {
    let get = |k: &str| {
        style
            .split(';')
            .find_map(|d| d.strip_prefix(k))
            .map(|v| v.trim().to_string())
    };
    let hex = |v: String| {
        (v.starts_with('#') && v.len() == 7 && v[1..].chars().all(|c| c.is_ascii_hexdigit()))
            .then(|| v.to_ascii_uppercase())
    };
    let mut out: Vec<String> = Vec::new();
    if let Some(c) = get("background-color:").and_then(hex) {
        out.push(format!("background-color:{c}"));
    }
    if let Some(c) = get("color:").and_then(hex) {
        out.push(format!("color:{c}"));
    }
    if let Some(px) = get("font-size:").and_then(|v| v.trim_end_matches("px").parse::<u32>().ok()) {
        out.push(format!(
            "font-size:{}",
            match px {
                24 => "x-large".to_string(),
                13 => "small".to_string(),
                n => format!("{n}px"),
            }
        ));
    }
    (!out.is_empty()).then(|| out.join("; "))
}

/// `w` x `h` scaled down to fit `max_w` x `max_h`, rounded.
fn fit(w: u32, h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if w == 0 || h == 0 {
        return (max_w.min(w.max(1)), max_h.min(h.max(1)));
    }
    let scale = (max_w as f64 / w as f64)
        .min(max_h as f64 / h as f64)
        .min(1.0);
    (
        (w as f64 * scale).floor() as u32,
        (h as f64 * scale).round() as u32,
    )
}

pub fn teams_html_and_mentions(qt: &str) -> (String, Vec<OutMention>) {
    teams_html_with_media(qt, &[])
}

/// The compose box's HTML as Teams HTML, with mentions, and the picker's
/// emoticons, GIFs and stickers in Teams' own form.
pub fn teams_html_with_media(qt: &str, media: &[ComposeMedia]) -> (String, Vec<OutMention>) {
    let mut mentions: Vec<OutMention> = Vec::new();
    // For each open <a>: whether it is a mention (closed as </span>).
    let mut anchors: Vec<bool> = Vec::new();
    let mut mention_text: Option<String> = None;
    // Where the open mention's span content starts (it is sent as plain text).
    let mut mention_start = 0usize;
    // A team, channel, tag or person is in the compose box one link per
    // word, as Teams' editor puts it (TASK-0428, TASK-0435), each link
    // `{scheme}:{id}#{pick}` for the pick it came from; Teams sends a pick's
    // words as one mention. The open mention's words before this link, the
    // open mention's link, whether it is in Teams' read-only wrapper, and
    // the last such mention closed (its link, where its name starts in
    // `out`, and where it ended).
    let mut mention_prefix = String::new();
    let mut open_group: Option<String> = None;
    let mut open_wrapped = false;
    let mut last_group: Option<(String, usize, usize)> = None;
    // A space typed right after a mention goes as the no-break space
    // Teams' editor holds there ("…</readonly>&nbsp;end", TASK-0435; the
    // editor puts no space after a pick, only word joiners, TASK-0449),
    // once something follows it on the line: at a line's end Teams sends
    // nothing for it ("…</readonly></p>", its draft on winpc 2026-12-02).
    // Whether a mention just closed with no text after it yet, and where
    // such a space is in `out` while only spaces and the text's own
    // formatting have come after it.
    let mut after_mention = false;
    let mut pending_space: Option<usize> = None;
    let body = match (qt.find("<body"), qt.rfind("</body>")) {
        (Some(b), Some(e)) if b < e => {
            let start = qt[b..].find('>').map(|i| b + i + 1).unwrap_or(b);
            &qt[start..e]
        }
        _ => qt,
    };
    let mut out = String::new();
    // For each open <span>, the tags it opened (closed in reverse).
    let mut spans: Vec<Vec<&'static str>> = Vec::new();
    // Inside a code block, line breaks are the code's.
    let mut in_pre = false;
    let mut rest = body;
    while let Some(lt) = rest.find('<') {
        // (The word joiner the picker puts after a bot's mention, TASK-0427,
        // isn't sent.)
        let joined = rest[..lt].replace('\u{2060}', "");
        if after_mention && !in_pre && joined.starts_with(' ') {
            pending_space = Some(out.len());
        }
        if !joined.is_empty() {
            after_mention = false;
        }
        let text = joined.as_str();
        if in_pre {
            out.push_str(text);
        } else {
            out.push_str(&text.replace(['\n', '\r'], ""));
        }
        if !text.trim().is_empty()
            && let Some(at) = pending_space.take()
        {
            out.replace_range(at..at + 1, "&nbsp;");
        }
        if let Some(t) = mention_text.as_mut() {
            t.push_str(text);
        }
        let Some(gt) = rest[lt..].find('>') else {
            // The text before it is out already: only the rest follows.
            rest = &rest[lt..];
            break;
        };
        let tag = &rest[lt + 1..lt + gt];
        rest = &rest[lt + gt + 1..];
        let closing = tag.starts_with('/');
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();
        // (Only the text's own formatting may come between. Another
        // mention, a link or a picture after the space makes it the
        // no-break space; a line's end leaves it a plain one.)
        if !matches!(
            name.as_str(),
            "span" | "b" | "strong" | "i" | "em" | "u" | "s" | "strike" | "del"
        ) {
            after_mention = false;
            if let Some(at) = pending_space.take()
                && !closing
                && matches!(name.as_str(), "a" | "img")
            {
                out.replace_range(at..at + 1, "&nbsp;");
            }
        }
        let style = editor_attr(tag, "style")
            .unwrap_or_default()
            .to_ascii_lowercase()
            .replace(' ', "");
        match (name.as_str(), closing) {
            // Teams' code block editor's paragraph before the block.
            ("p", false)
                if editor_attr(tag, "itemtype").as_deref()
                    == Some("http://schema.skype.com/CodeBlockEditor") =>
            {
                out.push_str(&format!(
                    "<p itemtype=\"http://schema.skype.com/CodeBlockEditor\" id=\"{}\">",
                    escape(&editor_attr(tag, "id").unwrap_or_default())
                ));
            }
            // An indented paragraph (the formatting bar's Increase indent).
            ("p", false) if style.starts_with("margin-left:") => {
                let px: u32 = style["margin-left:".len()..]
                    .trim_end_matches(';')
                    .trim_end_matches("px")
                    .parse()
                    .unwrap_or(0);
                if px > 0 {
                    out.push_str(&format!("<p style=\"margin-left:{px}px\">"));
                } else {
                    out.push_str("<p>");
                }
            }
            ("p", false) => out.push_str("<p>"),
            ("p", true) => out.push_str("</p>"),
            ("h1" | "h2" | "h3" | "blockquote" | "code", _) => {
                out.push('<');
                if closing {
                    out.push('/');
                }
                out.push_str(&name);
                out.push('>');
            }
            ("hr", false) => out.push_str("<hr>"),
            // A table, as Teams' editor sends it (no attributes).
            ("table" | "tbody" | "tr" | "td", _) => {
                out.push('<');
                if closing {
                    out.push('/');
                }
                out.push_str(&name);
                out.push('>');
            }
            // A code block (its language and the editor's id).
            ("pre", false) => {
                let lang = editor_attr(tag, "class")
                    .and_then(|c| c.strip_prefix("language-").map(str::to_string))
                    .filter(|l| l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
                    .unwrap_or_else(|| "plaintext".into());
                out.push_str(&format!("<pre class=\"language-{lang}\""));
                if let Some(id) = editor_attr(tag, "itemid") {
                    out.push_str(&format!(" itemid=\"{}\"", escape(&id)));
                }
                out.push('>');
                in_pre = true;
            }
            ("pre", true) => {
                out.push_str("</pre>");
                in_pre = false;
            }
            ("br", _) => out.push_str("<br>"),
            ("ul" | "ol" | "li", false) => {
                out.push('<');
                out.push_str(&name);
                out.push('>');
            }
            ("ul" | "ol" | "li", true) => {
                out.push_str("</");
                out.push_str(&name);
                out.push('>');
            }
            ("b" | "strong", _) => out.push_str(if closing { "</b>" } else { "<b>" }),
            ("i" | "em", _) => out.push_str(if closing { "</i>" } else { "<i>" }),
            ("u", _) => out.push_str(if closing { "</u>" } else { "<u>" }),
            ("s" | "strike" | "del", _) => out.push_str(if closing { "</s>" } else { "<s>" }),
            ("span", false) => {
                let mut opened = Vec::new();
                let weight = style
                    .split(';')
                    .find_map(|d| d.strip_prefix("font-weight:"))
                    .and_then(|w| w.parse::<u32>().ok())
                    .unwrap_or(400);
                if weight >= 600 || style.contains("font-weight:bold") {
                    opened.push("b");
                }
                if style.contains("font-style:italic") {
                    opened.push("i");
                }
                if style.contains("underline") {
                    opened.push("u");
                }
                if style.contains("line-through") {
                    opened.push("s");
                }
                for t in &opened {
                    out.push('<');
                    out.push_str(t);
                    out.push('>');
                }
                // Highlight, font colour and size, as Teams writes them (a
                // link's own colour isn't one).
                if anchors.is_empty()
                    && let Some(css) = teams_text_style(&style)
                {
                    out.push_str(&format!("<span style=\"{css}\">"));
                    opened.push("span");
                }
                spans.push(opened);
            }
            ("span", true) => {
                for t in spans.pop().unwrap_or_default().iter().rev() {
                    out.push_str("</");
                    out.push_str(t);
                    out.push('>');
                }
            }
            ("a", false) => {
                let href = editor_attr(tag, "href").unwrap_or_default();
                let target = href
                    .strip_prefix("mention-everyone:")
                    .map(|c| (c, "everyone"))
                    // A channel or a team (its General channel's thread id),
                    // as Teams' channel picker sends them.
                    .or_else(|| {
                        href.strip_prefix("mention-channel:")
                            .map(|c| (c, "channel"))
                    })
                    .or_else(|| href.strip_prefix("mention-team:").map(|t| (t, "team")))
                    // A team tag (its tagId).
                    .or_else(|| href.strip_prefix("mention-tag:").map(|t| (t, "tag")))
                    // A shared contact (Share someone's contact info).
                    .or_else(|| {
                        href.strip_prefix("mention-contact:")
                            .map(|m| (m, "share-contact"))
                    })
                    // A bot with its app (`mention-bot:{mri}|{app id}`).
                    .or_else(|| href.strip_prefix("mention-bot:").map(|m| (m, "bot")))
                    .or_else(|| href.strip_prefix("mention:").map(|m| (m, "person")));
                // A pick's words: a team, channel or tag (also an old link
                // for the whole name), or a person picked one link per word
                // (`mention:{mri}#{pick}`; a link without a pick is one
                // mention of its own, as status notes and older drafts have
                // them).
                let grouped = target.is_some_and(|(_, t)| {
                    matches!(t, "team" | "channel" | "tag") || (t == "person" && href.contains('#'))
                });
                // The next word of the pick the last mention came from (only
                // spaces between): it joins that mention.
                let joins = target
                    .filter(|_| grouped)
                    .and_then(|_| last_group.clone())
                    .filter(|(h, _, _)| *h == href && h.contains('#'))
                    .and_then(|(_, name_start, end)| {
                        spaces_between(&out[end..]).map(|space| (name_start, space))
                    });
                if let Some((name_start, space)) = joins {
                    out.truncate(name_start);
                    // (A space only where the words had one: a word with
                    // part of it formatted comes in two runs.)
                    mention_prefix = mentions
                        .last()
                        .map(|m| format!("{}{}", m.display_name, if space { " " } else { "" }))
                        .unwrap_or_default();
                    open_group = Some(href.clone());
                    open_wrapped = true;
                    anchors.push(true);
                    mention_text = Some(String::new());
                    mention_start = name_start;
                } else if let Some((target_mri, mention_type)) = target {
                    let target_mri = match target_mri.split_once('#') {
                        Some((m, _)) if grouped => m,
                        _ => target_mri,
                    };
                    mention_prefix.clear();
                    open_group = (grouped && href.contains('#')).then(|| href.clone());
                    let (mri, app_id) = match target_mri.split_once('|') {
                        Some((m, a)) if mention_type == "bot" => (m, a.to_string()),
                        _ => (target_mri, String::new()),
                    };
                    let itemid = mentions.len();
                    let scope = if mention_type == "share-contact" {
                        // Teams' ID card emoticon goes first.
                        out.push_str(&format!(
                            "<span title=\"ID card\" type=\"(idcard)\" class=\"animated-emoticon-20-idcard\" itemscope=\"Share_Contact_Card\"><img itemscope=\"\" itemtype=\"http://schema.skype.com/Emoji\" itemid=\"idcard\" src=\"data:image/png;base64,{}\" title=\"ID card\" alt=\"\u{1FAAA}\" style=\"width:20px; height:20px\"></span>",
                            SHARE_CONTACT_IDCARD_PNG.trim()
                        ));
                        "Share_Contact_Card"
                    } else {
                        ""
                    };
                    open_wrapped = grouped;
                    if grouped {
                        // As Teams 26304 posts a team, channel, tag or
                        // person mention ("OST TEST 428", OST Test Team and
                        // OST Test 3, on winpc): its editor's read-only
                        // wrapper stays.
                        out.push_str(&format!(
                            "<readonly class=\"skipProofing\" itemtype=\"http://schema.skype.com/Mention\" spellcheck=\"false\"><span itemtype=\"http://schema.skype.com/Mention\" itemscope itemid=\"{itemid}\">"
                        ));
                    } else {
                        out.push_str(&format!(
                            "<span itemtype=\"http://schema.skype.com/Mention\" itemscope=\"{scope}\" itemid=\"{itemid}\">"
                        ));
                    }
                    mentions.push(OutMention {
                        kind: "http://schema.skype.com/Mention",
                        itemid,
                        mri: mri.to_string(),
                        mention_type,
                        display_name: String::new(),
                        app_id,
                    });
                    anchors.push(true);
                    mention_text = Some(String::new());
                    mention_start = out.len();
                } else if href.starts_with("https://") || href.starts_with("http://") {
                    // As Teams' compose writes a link.
                    let h = href.replace('"', "&quot;");
                    out.push_str(&format!(
                        "<a href=\"{h}\" rel=\"noreferrer noopener\" target=\"_blank\" title=\"{h}\">"
                    ));
                    anchors.push(false);
                } else {
                    out.push_str("<a>");
                    anchors.push(false);
                }
            }
            ("img", false) => {
                if let Some(src) = editor_attr(tag, "src")
                    && let Some(m) = named_media(&src, media)
                {
                    out.push_str(&compose_media_html(m));
                }
            }
            ("a", true) => {
                if anchors.pop().unwrap_or(false) {
                    let word = super::strip_html(&mention_text.take().unwrap_or_default());
                    let name = format!("{}{}", std::mem::take(&mut mention_prefix), word.trim())
                        .trim()
                        .to_string();
                    out.truncate(mention_start);
                    out.push_str(&escape(&name));
                    out.push_str("</span>");
                    if std::mem::take(&mut open_wrapped) {
                        out.push_str("</readonly>");
                    }
                    last_group = open_group.take().map(|h| (h, mention_start, out.len()));
                    if let Some(m) = mentions.last_mut() {
                        m.display_name = name;
                    }
                    after_mention = true;
                } else {
                    out.push_str("</a>");
                }
            }
            _ => {}
        }
    }
    out.push_str(&rest.replace(['\n', '\r'], ""));
    let html = out
        .replace("<p></p>", "")
        .replace("<p><br></p>", "")
        .trim()
        .to_string();
    (html, mentions)
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod pushed_receipt_tests {
    use super::*;

    /// Codex on #726: a pushed receipt without a visibility time (Teams
    /// free's) keeps the member's, and an older receipt applied after a
    /// newer one doesn't move the horizon back.
    #[test]
    fn a_pushed_receipt_keeps_visibility_and_never_goes_back() {
        let chat = "19:receipt-keep@thread.v2";
        let (me, other) = ("8:orgid:me".to_string(), "8:orgid:other".to_string());
        kept_horizons().lock().unwrap().insert(
            chat.into(),
            (
                serde_json::json!({"consumptionhorizons": [
                    {"id": me, "consumptionhorizon": "300;3000;c3", "messageVisibilityTime": 100},
                    {"id": other, "consumptionhorizon": "100;1000;c1", "messageVisibilityTime": 50}
                ]}),
                me.clone(),
                vec![me.clone(), other.clone()],
            ),
        );
        // No visibility time: the member's 50 stays, the horizon moves.
        let rule = seen_after_receipt(chat, &other, "200;2000;c2", None);
        assert_eq!(
            rule,
            Some(Some(SeenRule {
                read_to: 200,
                visible_from: 50
            }))
        );
        // An older receipt (read at 1500, before 2000): nothing moves back.
        let rule = seen_after_receipt(chat, &other, "150;1500;c15", Some(60));
        assert_eq!(rule.unwrap().unwrap().read_to, 200);
        // A newer one with its own visibility time: taken.
        let rule = seen_after_receipt(chat, &other, "250;2500;c25", Some(70));
        assert_eq!(
            rule,
            Some(Some(SeenRule {
                read_to: 250,
                visible_from: 70
            }))
        );
        kept_horizons().lock().unwrap().remove(chat);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod compose_media_tests {
    use super::*;

    #[test]
    fn formatting_bar_output_is_sent_as_teams_sends_it() {
        // What the compose box's RichText exports for "OST TEST 66"…
        let ours = r#"<blockquote><p><span style="background-color:#FDD472">OST TEST 66 highlighted</span></p></blockquote><p><span style="background-color:#FDD472; color:#B6424C">red text</span></p><p><span style="font-size:24px">large text</span></p>"#;
        let (html, _) = teams_html_and_mentions(ours);
        // …goes out as Teams sent it (its line breaks aside; Teams' reset
        // of the colours to inherit isn't needed).
        assert_eq!(
            html,
            r#"<blockquote><p><span style="background-color:#FDD472">OST TEST 66 highlighted</span></p></blockquote><p><span style="background-color:#FDD472; color:#B6424C">red text</span></p><p><span style="font-size:x-large">large text</span></p>"#
        );
        // A code block keeps its lines, language and the editor's id.
        let code = "<p>see</p><p itemtype=\"http://schema.skype.com/CodeBlockEditor\" id=\"codeBlockEditor-1\">&nbsp;</p><pre class=\"language-rust\" itemid=\"codeBlockEditor-1\"><code>let x = 1;\nlet y = x &lt; 2;</code></pre>";
        assert_eq!(teams_html_and_mentions(code).0, code);
        // Headings, rules, inline code and indents pass through.
        let rest = r#"<h2>Plan</h2><hr><p>run <code>cargo</code></p><p style="margin-left:40px">later</p>"#;
        assert_eq!(teams_html_and_mentions(rest).0, rest);
    }

    #[test]
    fn picked_items_are_sent_as_teams_sends_them() {
        let emoji = ComposeMedia {
            src: "file:///c/surprised.png".into(),
            kind: "emoji".into(),
            id: "surprised".into(),
            title: "Surprised".into(),
            unicode: "😮".into(),
            ..Default::default()
        };
        let gif = ComposeMedia {
            src: "https://media3.giphy.com/x/200w.gif".into(),
            kind: "gif".into(),
            url: "https://media3.giphy.com/x/giphy.gif".into(),
            title: "Pedro Pascal Laughing GIF by Crafture".into(),
            width: 480,
            height: 270,
            ..Default::default()
        };
        let editor = r#"<html><body><p>hi <img src="file:///c/surprised.png" width="20" height="20" /><img src="https://media3.giphy.com/x/200w.gif" width="200" height="113" /></p></body></html>"#;
        let (html, _) = teams_html_with_media(editor, &[emoji, gif]);
        // As Teams' own surprised emoticon and GIF messages read.
        assert!(html.starts_with(r#"<p>hi <span title="Surprised" type="(surprised)" class="animated-emoticon-20-surprised" itemscope=""><img itemscope="" itemtype="http://schema.skype.com/Emoji" itemid="surprised" src="https://statics.teams.cdn.office.net/evergreen-assets/personal-expressions/v2/assets/emoticons/surprised/default/20_f.png" title="Surprised" alt="😮" style="width:20px; height:20px"></span></p>"#), "{html}");
        assert!(html.contains(r#"<p>&nbsp;</p>
<img src="https://media3.giphy.com/x/giphy.gif" width="444" height="250" alt="Pedro Pascal Laughing GIF by Crafture (GIF Image)" style="height:auto; margin-top:4px; max-width:100%">
<p>&nbsp;</p>"#), "{html}");
        // A captioned sticker, once uploaded, reads as Teams' own did.
        let img = ComposeMedia {
            src: "file:///t/s.png".into(),
            kind: "image".into(),
            id: "0-wus-d8-6d53".into(),
            url: "https://us-api.asm.skype.com/v1/objects/0-wus-d8-6d53/views/imgo".into(),
            title: "Sticker image, OST TEST 56".into(),
            width: 320,
            height: 240,
            ..Default::default()
        };
        let (h2, _) = teams_html_with_media(r#"<p><img src="file:///t/s.png" /></p>"#, &[img]);
        assert_eq!(
            h2,
            "<p>&nbsp;</p>\n<img src=\"https://us-api.asm.skype.com/v1/objects/0-wus-d8-6d53/views/imgo\" width=\"240\" height=\"180\" itemscope=\"image/png\" itemtype=\"http://schema.skype.com/AMSImage\" alt=\"Sticker image, OST TEST 56\" id=\"0-wus-d8-6d53\" itemid=\"0-wus-d8-6d53\">\n<p>&nbsp;</p>"
        );
        // Images the picker didn't put there are left out, as before.
        assert_eq!(
            teams_html_and_mentions(r#"<p>a<img src="x.png" /></p>"#).0,
            "<p>a</p>"
        );
    }
}

/// The picked or pasted item (`media`) an `<img>`'s `src` (as the box's
/// HTML has it, escaped: `&amp;`) names; its own `src` is unescaped.
fn named_media<'a>(src: &str, media: &'a [ComposeMedia]) -> Option<&'a ComposeMedia> {
    let plain = attr_unescaped(src);
    media.iter().find(|m| m.src == src || m.src == plain)
}

/// A value written into an attribute of Teams' HTML as a browser writes it
/// (`&`, `<`, `>` and `"` escaped; Teams' own GIF addresses carry `&amp;`),
/// decoded once first so a value already escaped (`&amp;`) isn't escaped
/// twice. (0.6.4 and 0.6.5's first commits sent a bare `&`.)
fn attr_escaped(v: &str) -> String {
    escape(&attr_unescaped(v).replace('&', "&amp;"))
}

/// An attribute's value as it was before the export escaped it (`&amp;`,
/// `&lt;`, `&gt;`, `&quot;`, `&#39;`), in one pass.
fn attr_unescaped(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut rest = v;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let (c, n) = [
            ("&amp;", '&'),
            ("&lt;", '<'),
            ("&gt;", '>'),
            ("&quot;", '"'),
            ("&#39;", '\''),
        ]
        .iter()
        .find(|(e, _)| rest.starts_with(e))
        .map_or(('&', 1), |(e, c)| (*c, e.len()));
        out.push(c);
        rest = &rest[n..];
    }
    out.push_str(rest);
    out
}

/// OST's own icons in a box that carry no picture of their own: a shared
/// contact's card icon (ComposeBox's contact-card-inline file, or the
/// message view's [`CONTACT_CARD_SRC`] in an edit), sent as the contact's
/// mention. By its exact file, never by its kind.
fn ost_own_icon(src: &str) -> bool {
    src == CONTACT_CARD_SRC
        || [
            "contact-card-inline-dark.svg",
            "contact-card-inline-light.svg",
        ]
        .iter()
        .any(|f| {
            src.strip_suffix(f).is_some_and(|dir| {
                dir.ends_with("/assets/icons/")
                    && (dir.starts_with("qrc:/") || dir.starts_with("file:///"))
            })
        })
}

/// The pictures a compose box's HTML (`qt`: RichText's export or Qt's)
/// shows that wouldn't go with it: an `<img>` that no picked or pasted
/// item of `media` names (teams_html_with_media leaves it out), but OST's
/// own icons ([`ost_own_icon`]). Every send refuses a message with any: it
/// would go without them and say nothing (0.6.5's live check,
/// 2026-12-24). (A picture's place left as text, U+FFFC, is the box's to
/// judge: only it knows its pictures no longer in use, ComposeBox's
/// picturesLost.)
pub fn lost_pictures(qt: &str, media: &[ComposeMedia]) -> usize {
    let lower = qt.to_ascii_lowercase();
    let mut lost = 0;
    let mut at = 0;
    while let Some(i) = lower[at..].find("<img").map(|i| at + i) {
        let end = lower[i..].find('>').map_or(qt.len(), |e| i + e);
        let tag = &qt[i + 1..end];
        let kept = editor_attr(tag, "src").is_some_and(|src| {
            named_media(&src, media).is_some() || ost_own_icon(&attr_unescaped(&src))
        });
        if !kept {
            lost += 1;
        }
        at = end.max(i + 4);
    }
    lost
}

/// An attribute's value from a tag's text (`name="value"`).
fn editor_attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let key = format!("{name}=\"");
    let i = lower.find(&key)? + key.len();
    let end = tag[i..].find('"')? + i;
    Some(tag[i..end].to_string())
}

/// Whether editor HTML carries any formatting worth sending as rich text.
pub fn editor_has_formatting(qt: &str) -> bool {
    let h = teams_html_from_editor(qt);
    ["<b>", "<i>", "<u>", "<s>", "<ul>", "<ol>", "<a href"]
        .iter()
        .any(|t| h.contains(t))
}

/// Your favourite chats, in Teams' order: the `favorites` user property
/// (`{"48:notes":1, "19:…":2}`), sorted by its values.
pub async fn favorites(client: &TeamsClient) -> Result<Vec<String>> {
    let v = super::user_props::user_properties(client).await?;
    Ok(favorites_from_value(&v))
}

/// The favourites list from a `/users/ME/properties` reply; its
/// `favorites` value is itself JSON text.
pub fn favorites_from_properties(json: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    favorites_from_value(&v)
}

/// [`favorites_from_properties`] of the properties already parsed.
pub fn favorites_from_value(v: &serde_json::Value) -> Vec<String> {
    let Some(map) = v
        .get("favorites")
        .and_then(|f| f.as_str())
        .and_then(|f| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(f).ok())
    else {
        return Vec::new();
    };
    let mut list: Vec<(f64, String)> = map
        .into_iter()
        .map(|(id, order)| (order.as_f64().unwrap_or(f64::MAX), id))
        .collect();
    list.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    list.into_iter().map(|(_, id)| id).collect()
}

/// Chats with messages from someone else newer than our read horizon:
/// every one of them, as Teams' full sync knows them (TASK-0707: a chat
/// past the service's latest hundred, OST TEST 348 invite or "Event
/// group: Quarterly all-hands", was read in OST and unread in Teams).
pub async fn unread_chat_ids(client: &TeamsClient) -> Result<Vec<String>> {
    Ok(chat_unread_pages(client, ALL_CONVERSATION_PAGES, None)
        .await?
        .into_iter()
        .filter_map(|(id, unread)| unread.then_some(id))
        .collect())
}

/// The slices of conversations an unread read follows (a hundred each;
/// Teams' list holds a few hundred chats).
const ALL_CONVERSATION_PAGES: usize = 20;

/// The latest-changed conversations (the chat service's first hundred) and
/// whether each is unread by Teams' rule (`is_unread`): what a change
/// pushed for some chats needs (they're among the latest).
pub async fn chat_unread_states(client: &TeamsClient) -> Result<Vec<(String, bool)>> {
    chat_unread_pages(client, 1, None).await
}

/// [`chat_unread_states`] read on through older slices until every chat in
/// `wanted` has come (at most [`ALL_CONVERSATION_PAGES`]): for chats that
/// needn't be among the latest hundred, as one a message loss's resync read
/// back after more than a hundred others changed while OST was closed
/// (Codex on #486).
pub async fn chat_unread_states_covering(
    client: &TeamsClient,
    wanted: &std::collections::HashSet<String>,
) -> Result<Vec<(String, bool)>> {
    chat_unread_pages(client, ALL_CONVERSATION_PAGES, Some(wanted)).await
}

/// [`chat_unread_states`] over up to `pages` slices: the service hands the
/// conversations out latest-changed first, its `_metadata.backwardLink`
/// the older ones; with `wanted`, no further than the slice that brings
/// the last of those chats. The first slice failing is an error; a later
/// one ends the read with what came.
async fn chat_unread_pages(
    client: &TeamsClient,
    pages: usize,
    wanted: Option<&std::collections::HashSet<String>>,
) -> Result<Vec<(String, bool)>> {
    let mut url = format!(
        "{}/v1/users/ME/conversations?view=msnp24Equivalent&pageSize=100",
        client.chat_service_url()
    );
    let me = client.self_mri().unwrap_or_default();
    // (The sign-in this read is for: a sign-out meanwhile keeps nothing.)
    let session = client.session();
    let mut convs: Vec<serde_json::Value> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for page in 0..pages.max(1) {
        let v: serde_json::Value = match async {
            client
                .chat_get(&url)
                .await?
                .json::<serde_json::Value>()
                .await
                .context("Conversations reply")
        }
        .await
        {
            Ok(v) => v,
            Err(e) if page == 0 => return Err(e),
            Err(e) => {
                tracing::warn!("unread states, older conversations: {e:#}");
                break;
            }
        };
        for c in v
            .get("conversations")
            .and_then(|c| c.as_array())
            .into_iter()
            .flatten()
        {
            if let Some(id) = c.get("id").and_then(|i| i.as_str())
                && seen.insert(id.to_string())
            {
                convs.push(c.clone());
            }
        }
        if wanted.is_some_and(|w| w.iter().all(|id| seen.contains(id))) {
            break;
        }
        let back = v
            .pointer("/_metadata/backwardLink")
            .and_then(|l| l.as_str())
            .unwrap_or_default();
        if back.is_empty() {
            break;
        }
        url = if back.contains("pageSize=") {
            back.to_string()
        } else {
            format!("{back}&pageSize=100")
        };
    }
    // A chat listed without its last message (a group chat made for you
    // that only holds its AddMember): the one OST knows (TASK-0707).
    super::quiet_chats::fill(&mut convs, &me, session);
    let mut out = Vec::new();
    for c in &convs {
        let id = c.get("id").and_then(|i| i.as_str()).unwrap_or_default();
        let unread = is_unread(c, &me);
        // OST_DEBUG_UNREAD=1: what decided each chat (TASK-0707).
        if std::env::var_os("OST_DEBUG_UNREAD").is_some() {
            let s = |p: &str| {
                c.pointer(p)
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string()
            };
            tracing::info!(
                "UNREAD-SERVICE {id} unread={unread} last.id={} type={} from={} horizon={:?} bookmark={:?}",
                s("/lastMessage/id"),
                s("/lastMessage/messagetype"),
                s("/lastMessage/from")
                    .rsplit('/')
                    .next()
                    .unwrap_or_default(),
                s("/properties/consumptionhorizon"),
                s("/properties/consumptionHorizonBookmark"),
            );
        }
        out.push((id.to_string(), unread));
    }
    Ok(out)
}

/// Teams' control messages (shared worker 43546 `KAU`): their author is
/// the `<initiator>` in their content, not the thread that sends them.
const CONTROL_MESSAGES: &[&str] = &[
    "ThreadActivity/AddMember",
    "ThreadActivity/DeleteMember",
    "ThreadActivity/RoleUpdate",
    "ThreadActivity/ThreadShared",
    "ThreadActivity/TopicTopicUpdated",
    "ThreadActivity/TopicUpdate",
    "ThreadActivity/TopicDeleted",
    "ThreadActivity/SpaceTopicUpdated",
    "ThreadActivity/SpaceThreadChannelAdded",
    "ThreadActivity/SpaceThreadChannelDeleted",
    "ThreadActivity/SpaceThreadChannelRenamed",
    "ThreadActivity/SpaceDescriptionUpdated",
    "ThreadActivity/TopicDescriptionUpdated",
    "ThreadActivity/SharedInSpacesUpdated",
    "ThreadActivity/PictureUpdate",
    "ThreadActivity/HistoryDisclosedUpdate",
    "ThreadActivity/JoiningEnabledUpdate",
    "ThreadActivity/LegacyMemberAdded",
    "ThreadActivity/LegacyMemberUpgraded",
    "ThreadActivity/AddCustomApp",
    "ThreadActivity/FileAdd",
    "ThreadActivity/DeleteCustomApp",
    "ThreadActivity/UpgradeCustomApp",
    "ThreadActivity/UpdateFavDefault",
    "ThreadActivity/MemberJoined",
    "ThreadActivity/MemberLeft",
    "ThreadActivity/ThreadArchivalUpdate",
    "ThreadActivity/RetentionDeleted",
    "ThreadActivity/TabUpdated",
    "ThreadActivity/MeetingPolicyUpdated",
    "ThreadActivity/PinnedItemsUpdate",
    "ThreadActivity/MessageMoveStarted",
    "ThreadActivity/MessageMoveCompleted",
];

/// Who wrote a conversation's last message as Teams reads it (shared
/// worker 37184 `j`/`H`): a control message's `<initiator>`, else the
/// sender at the end of `from`.
fn last_author(last: &serde_json::Value) -> String {
    let kind = last
        .get("messagetype")
        .and_then(|k| k.as_str())
        .unwrap_or_default();
    if CONTROL_MESSAGES.contains(&kind) {
        let content = last
            .get("content")
            .and_then(|c| c.as_str())
            .unwrap_or_default();
        let lower = content.to_ascii_lowercase();
        return lower
            .find("<initiator>")
            .and_then(|i| {
                let from = i + "<initiator>".len();
                let len = lower[from..].find("</initiator>")?;
                Some(content[from..from + len].trim().to_string())
            })
            .unwrap_or_default();
    }
    last.get("from")
        .and_then(|f| f.as_str())
        .and_then(|f| f.rsplit('/').next())
        .unwrap_or_default()
        .to_string()
}

/// Teams' unread rule for a conversation (a `/users/ME/conversations`
/// row), as its shared worker reads it (37184 `V`/`j`, read 2026-11-29):
/// the last message, of any kind, arrived after your consumption horizon
/// and someone else wrote it (for a control message such as AddMember,
/// whoever did it) or it's your own but not a control message, or you
/// marked the chat unread. So a group chat you
/// were added to and never opened stays unread after you leave it, as
/// Teams shows it.
pub fn is_unread(conv: &serde_json::Value, me: &str) -> bool {
    let id = conv.get("id").and_then(|i| i.as_str()).unwrap_or_default();
    if !id.starts_with("19:") {
        return false;
    }
    // (Teams: a chat with no last message is read.)
    let Some(last) = conv
        .get("lastMessage")
        .filter(|l| l.as_object().is_some_and(|o| !o.is_empty()))
    else {
        return false;
    };
    let last_id: u64 = last
        .get("id")
        .and_then(|i| i.as_str())
        .and_then(|i| i.parse().ok())
        .unwrap_or(0);
    let field = |name: &str, i: usize| -> u64 {
        conv.pointer(&format!("/properties/{name}"))
            .and_then(|h| h.as_str())
            .and_then(|h| h.split(';').nth(i))
            .and_then(|h| h.parse().ok())
            .unwrap_or(0)
    };
    let horizon = field("consumptionhorizon", 0);
    // Mark as unread writes a bookmark behind the horizon
    // ("{arrival-1};{when};{clientmessageid}"); it holds until the chat is
    // read again (a later horizon).
    let bookmark = field("consumptionHorizonBookmark", 0);
    let marked_unread = bookmark > 0
        && bookmark < last_id
        && field("consumptionHorizonBookmark", 1) > field("consumptionhorizon", 1);
    if marked_unread {
        return true;
    }
    if last_id <= horizon {
        return false;
    }
    let author = last_author(last).to_ascii_lowercase();
    let mine = !me.is_empty() && !author.is_empty() && author.ends_with(&me.to_ascii_lowercase());
    if !mine {
        return true;
    }
    // Your own message past the horizon: read when it's a control message;
    // any other (a call recording, a card) is read only by the horizon
    // since Teams' minBackCompatMessageTimestampMs, with
    // enableRemoveCustomMsgFromMeBolding (live on, ECS 2026-11-29; "Event
    // group: Quarterly all-hands" is bold for OST Test 2 on Teams web).
    let kind = last
        .get("messagetype")
        .and_then(|k| k.as_str())
        .unwrap_or_default();
    !CONTROL_MESSAGES.contains(&kind) && last_id >= MIN_BACK_COMPAT_MESSAGE_MS
}

/// Teams' minBackCompatMessageTimestampMs (live ECS, 2026-11-29): your own
/// messages from before it count as read whatever the horizon says.
const MIN_BACK_COMPAT_MESSAGE_MS: u64 = 1_748_895_600_000;

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod quote_tests {
    use super::*;

    #[test]
    fn the_word_joiner_after_a_picked_bot_isnt_sent() {
        // A bot picked from @ and one of its commands (TASK-0427): the
        // mention, the joiner the picker puts after it, " Help ".
        let qt = "<p><a href=\"mention-bot:28:f|81fe\">Forms</a>\u{2060}&nbsp;Help&nbsp;</p>";
        let (html, m) = teams_html_and_mentions(qt);
        assert!(!html.contains('\u{2060}'), "{html}");
        assert!(html.ends_with("</span>&nbsp;Help&nbsp;</p>"), "{html}");
        assert_eq!((m[0].mri.as_str(), m[0].mention_type), ("28:f", "bot"));
    }

    #[test]
    fn a_pick_ends_without_a_space_as_teams_sends_it() {
        // TASK-0449: Teams' editor puts no space after a picked person,
        // only word joiners, and sends a message ending in the mention as
        // "…</readonly></p>" ("OST TEST 449", winpc 2026-12-02). The compose
        // box puts one joiner after the pick.
        let mri = "8:orgid:01c4860d-5776-4b16-8736-6a739fcc8b34";
        let words = |pick: &str| {
            ["OST", "Test", "3"]
                .iter()
                .map(|w| format!("<a href=\"mention:{mri}#{pick}\">{w}</a>"))
                .collect::<Vec<_>>()
                .join("&nbsp;")
        };
        let wrapped = r#"<readonly class="skipProofing" itemtype="http://schema.skype.com/Mention" spellcheck="false"><span itemtype="http://schema.skype.com/Mention" itemscope itemid="0">OST Test 3</span></readonly>"#;
        let (html, m) = teams_html_and_mentions(&format!(
            "<p>OST TEST 449 ends with {}\u{2060}</p>",
            words("p1")
        ));
        assert_eq!(html, format!("<p>OST TEST 449 ends with {wrapped}</p>"));
        assert_eq!((m.len(), m[0].display_name.as_str()), (1, "OST Test 3"));
        // A space typed after it is the only one, and goes as the no-break
        // space Teams' editor holds there ("…</readonly>&nbsp;end",
        // TASK-0435's capture); later spaces stay plain.
        let (html, _) =
            teams_html_and_mentions(&format!("<p>x {}\u{2060} end of it</p>", words("p2")));
        assert_eq!(html, format!("<p>x {wrapped}&nbsp;end of it</p>"));
        // Text typed straight after it: nothing between.
        let (html, _) = teams_html_and_mentions(&format!("<p>{}\u{2060}y</p>", words("p3")));
        assert_eq!(html, format!("<p>{wrapped}y</p>"));
        // The space then bold text, or another pick: still the no-break
        // space. A space and nothing more on the line stays a space.
        let (html, _) =
            teams_html_and_mentions(&format!("<p>{}\u{2060} <b>bold</b></p>", words("p4")));
        assert_eq!(html, format!("<p>{wrapped}&nbsp;<b>bold</b></p>"));
        let (html, m) = teams_html_and_mentions(&format!(
            "<p>{}\u{2060} {}\u{2060}</p>",
            words("p5"),
            words("p6")
        ));
        assert_eq!(
            html,
            format!(
                "<p>{wrapped}&nbsp;{}</p>",
                wrapped.replace("itemid=\"0\"", "itemid=\"1\"")
            )
        );
        assert_eq!(m.len(), 2);
        let (html, _) = teams_html_and_mentions(&format!("<p>{}\u{2060} </p>", words("p7")));
        assert_eq!(html, format!("<p>{wrapped} </p>"));
        // A team, channel or tag the same way.
        let (html, _) = teams_html_and_mentions(
            "<p><a href=\"mention-tag:tmu3aacUko#t1\">OST</a>&nbsp;<a href=\"mention-tag:tmu3aacUko#t1\">test</a>&nbsp;<a href=\"mention-tag:tmu3aacUko#t1\">tag</a>\u{2060} ok</p>",
        );
        assert!(
            html.ends_with("OST test tag</span></readonly>&nbsp;ok</p>"),
            "{html}"
        );
    }

    #[test]
    fn editor_mentions_become_teams_mentions() {
        let qt = r#"<html><body><p>Hi <a href="mention:8:orgid:abc"><span style=" font-weight:600;">Randy Northrup</span></a>, see <a href="https://x.y">this</a></p></body></html>"#;
        let (html, m) = teams_html_and_mentions(qt);
        assert_eq!(
            html,
            r#"<p>Hi <span itemtype="http://schema.skype.com/Mention" itemscope="" itemid="0">Randy Northrup</span>, see <a href="https://x.y" rel="noreferrer noopener" target="_blank" title="https://x.y">this</a></p>"#
        );
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].mri, "8:orgid:abc");
        assert_eq!(m[0].display_name, "Randy Northrup");
        let j = serde_json::to_value(&m).unwrap();
        let (_, e) = teams_html_and_mentions(
            r#"<p><a href="mention-everyone:19:x@thread.v2">Everyone</a></p>"#,
        );
        assert_eq!(
            (
                e[0].mri.as_str(),
                e[0].mention_type,
                e[0].display_name.as_str()
            ),
            ("19:x@thread.v2", "everyone", "Everyone")
        );
        assert_eq!(j[0]["@type"], "http://schema.skype.com/Mention");
        assert_eq!(j[0]["mentionType"], "person");
        // A team, a channel, a tag and General picked in @, one link per
        // word as the compose box has them (Qt's export), go out as Teams
        // 26304 posted them ("OST TEST 428", OST Test Team > OST test
        // channel, on winpc): one mention each, in its read-only wrapper.
        let team = "19:ekCPvoD9glVOIeBqbQQXdfV-vTnBPkGFtas97c_IYnA1@thread.tacv2";
        let ch2 = "19:e1974817d2fe48858ad1cb8f9df219bb@thread.tacv2";
        let words = |scheme: &str, id: &str, pick: &str, name: &str| {
            name.split(' ')
                .map(|w| format!(r#"<a href="{scheme}:{id}#{pick}"><span style=" text-decoration: none; color:#5b5fc7;">{w}</span></a>"#))
                .collect::<Vec<_>>()
                .join("&nbsp;")
        };
        let qt = format!(
            "<p>Team {}&nbsp;channel {}&nbsp;tag {}&nbsp;general {}&nbsp;end</p>",
            words("mention-team", team, "a1", "OST Test Team"),
            words("mention-channel", ch2, "a2", "OST test channel 2"),
            words("mention-tag", "tmu3aacUko", "a3", "OST test tag"),
            words("mention-channel", team, "a4", "General"),
        );
        let (html, m) = teams_html_and_mentions(&qt);
        assert_eq!(
            html,
            r#"<p>Team <readonly class="skipProofing" itemtype="http://schema.skype.com/Mention" spellcheck="false"><span itemtype="http://schema.skype.com/Mention" itemscope itemid="0">OST Test Team</span></readonly>&nbsp;channel <readonly class="skipProofing" itemtype="http://schema.skype.com/Mention" spellcheck="false"><span itemtype="http://schema.skype.com/Mention" itemscope itemid="1">OST test channel 2</span></readonly>&nbsp;tag <readonly class="skipProofing" itemtype="http://schema.skype.com/Mention" spellcheck="false"><span itemtype="http://schema.skype.com/Mention" itemscope itemid="2">OST test tag</span></readonly>&nbsp;general <readonly class="skipProofing" itemtype="http://schema.skype.com/Mention" spellcheck="false"><span itemtype="http://schema.skype.com/Mention" itemscope itemid="3">General</span></readonly>&nbsp;end</p>"#
        );
        assert_eq!(
            serde_json::to_string(&m).unwrap(),
            format!(
                r#"[{{"@type":"http://schema.skype.com/Mention","itemid":"0","mri":"{team}","mentionType":"team","displayName":"OST Test Team"}},{{"@type":"http://schema.skype.com/Mention","itemid":"1","mri":"{ch2}","mentionType":"channel","displayName":"OST test channel 2"}},{{"@type":"http://schema.skype.com/Mention","itemid":"2","mri":"tmu3aacUko","mentionType":"tag","displayName":"OST test tag"}},{{"@type":"http://schema.skype.com/Mention","itemid":"3","mri":"{team}","mentionType":"channel","displayName":"General"}}]"#
            )
        );
        // The same team picked twice in a row stays two mentions; text
        // between a pick's words splits it; a whole-name link (an older
        // draft) is one mention.
        let twice = format!(
            "<p>{}&nbsp;{}</p>",
            words("mention-team", team, "b1", "OST Test Team"),
            words("mention-team", team, "b2", "OST Test Team")
        );
        let names: Vec<String> = teams_html_and_mentions(&twice)
            .1
            .into_iter()
            .map(|m| m.display_name)
            .collect();
        assert_eq!(names, ["OST Test Team", "OST Test Team"]);
        let split =
            r#"<p><a href="mention-tag:t#c1">OST</a> and <a href="mention-tag:t#c1">tag</a></p>"#;
        let names: Vec<String> = teams_html_and_mentions(split)
            .1
            .into_iter()
            .map(|m| m.display_name)
            .collect();
        assert_eq!(names, ["OST", "tag"]);
        // A bold pick: the compose box exports each word as
        // `<a href><b>word</b></a>` and the spaces between as `<b>&nbsp;</b>`
        // (richtext.cpp fragmentHtml); it is still one mention.
        let bold = format!(
            "<p>{}&nbsp;x</p>",
            ["OST", "Test", "Team"]
                .map(|w| format!(r#"<a href="mention-team:{team}#d1"><b>{w}</b></a>"#))
                .join("<b>&nbsp;</b>")
        );
        let (html, m) = teams_html_and_mentions(&bold);
        assert_eq!(
            m.iter()
                .map(|m| m.display_name.as_str())
                .collect::<Vec<_>>(),
            ["OST Test Team"],
            "{html}"
        );
        // Part of a word bold: that word comes in two runs with nothing
        // between them, and stays one word.
        let part = format!(
            r#"<p><a href="mention-team:{team}#e1">O</a><a href="mention-team:{team}#e1"><b>ST</b></a>&nbsp;<a href="mention-team:{team}#e1">Test</a>&nbsp;<a href="mention-team:{team}#e1">Team</a></p>"#
        );
        let (html, m) = teams_html_and_mentions(&part);
        assert_eq!(
            m.iter()
                .map(|m| m.display_name.as_str())
                .collect::<Vec<_>>(),
            ["OST Test Team"],
            "{html}"
        );
        assert!(html.contains(">OST Test Team</span>"), "{html}");
        let (html, m) = teams_html_and_mentions(&format!(
            r#"<p><a href="mention-team:{team}">OST Test Team</a>&nbsp;x</p>"#
        ));
        assert_eq!(
            (m.len(), m[0].mri.as_str(), m[0].display_name.as_str()),
            (1, team, "OST Test Team")
        );
        assert!(html.starts_with("<p><readonly "), "{html}");
    }

    #[test]
    fn person_picks_go_out_as_one_mention_in_teams_wrapper() {
        // A person picked in @, one link per word with the pick, as the
        // compose box exports it, goes out byte for byte as Teams 26304
        // posted "OST TEST 435 person capture" (OST Test Team > OST test
        // channel, on winpc, read over CDP, then deleted): one mention with
        // the whole name, in the read-only wrapper, `itemscope` bare and
        // `itemid` a string.
        let mri = "8:orgid:01c4860d-5776-4b16-8736-6a739fcc8b34";
        let words = |pick: &str, name: &str| {
            name.split(' ')
                .map(|w| format!(r#"<a href="mention:{mri}#{pick}"><span style=" text-decoration: none; color:#5b5fc7;">{w}</span></a>"#))
                .collect::<Vec<_>>()
                .join("&nbsp;")
        };
        let qt = format!(
            "<html><body><p>OST TEST 435 person capture {}&nbsp;end</p></body></html>",
            words("p1", "OST Test 3")
        );
        let (html, m) = teams_html_and_mentions(&qt);
        assert_eq!(
            html,
            r#"<p>OST TEST 435 person capture <readonly class="skipProofing" itemtype="http://schema.skype.com/Mention" spellcheck="false"><span itemtype="http://schema.skype.com/Mention" itemscope itemid="0">OST Test 3</span></readonly>&nbsp;end</p>"#
        );
        assert_eq!(
            serde_json::to_string(&m).unwrap(),
            format!(
                r#"[{{"@type":"http://schema.skype.com/Mention","itemid":"0","mri":"{mri}","mentionType":"person","displayName":"OST Test 3"}}]"#
            )
        );
        // Picked twice in a row: two mentions. Bold: still one.
        let twice = format!(
            "<p>{}&nbsp;{}</p>",
            words("p2", "OST Test 3"),
            words("p3", "OST Test 3")
        );
        let names: Vec<String> = teams_html_and_mentions(&twice)
            .1
            .into_iter()
            .map(|m| m.display_name)
            .collect();
        assert_eq!(names, ["OST Test 3", "OST Test 3"]);
        let bold = format!(
            "<p>{}</p>",
            ["OST", "Test", "3"]
                .map(|w| format!(r#"<a href="mention:{mri}#p4"><b>{w}</b></a>"#))
                .join("<b>&nbsp;</b>")
        );
        let (html, m) = teams_html_and_mentions(&bold);
        assert_eq!(m.len(), 1, "{html}");
        assert_eq!(m[0].display_name, "OST Test 3");
        assert!(html.contains("<readonly "), "{html}");
        // A person and a channel picked side by side stay apart.
        let both = format!(
            r#"<p>{}&nbsp;<a href="mention-channel:19:c@thread.tacv2#p6">General</a></p>"#,
            words("p5", "OST Test 3")
        );
        let got: Vec<_> = teams_html_and_mentions(&both)
            .1
            .into_iter()
            .map(|m| (m.mention_type, m.display_name))
            .collect();
        assert_eq!(
            got,
            [
                ("person", "OST Test 3".into()),
                ("channel", "General".into())
            ]
        );
        // Links without a pick (the status editor's, older drafts) are one
        // span each, without the wrapper, as before.
        let (html, m) = teams_html_and_mentions(&format!(
            r#"<p><a href="mention:{mri}">OST</a>&nbsp;<a href="mention:{mri}">Test</a></p>"#
        ));
        assert_eq!(m.len(), 2);
        assert_eq!(
            html,
            r#"<p><span itemtype="http://schema.skype.com/Mention" itemscope="" itemid="0">OST</span>&nbsp;<span itemtype="http://schema.skype.com/Mention" itemscope="" itemid="1">Test</span></p>"#
        );
        // A bot keeps its own mention (no pick, no wrapper).
        let (html, m) =
            teams_html_and_mentions(r#"<p><a href="mention-bot:28:b|app">Agent</a>&nbsp;hi</p>"#);
        assert_eq!((m[0].mention_type, m[0].app_id.as_str()), ("bot", "app"));
        assert!(!html.contains("readonly"), "{html}");
    }

    #[test]
    fn resent_messages_show_once() {
        let m = |id: &str, from: &str, cmid: &str| MessageView {
            id: id.into(),
            kind: "message".into(),
            sender_mri: from.into(),
            client_message_id: cmid.into(),
            ..Default::default()
        };
        let mut out = vec![
            m("1795757982126", "8:orgid:a", "2479893561361502643"),
            m("1795757986832", "8:orgid:a", "2479893561361502643"),
            m("1795757990000", "8:orgid:b", "2479893561361502643"),
            m("1795757991000", "8:orgid:a", ""),
            m("1795757992000", "8:orgid:a", ""),
        ];
        drop_resends(&mut out);
        let ids: Vec<_> = out.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "1795757986832",
                "1795757990000",
                "1795757991000",
                "1795757992000"
            ]
        );
    }

    /// A deleted message: gone from someone else's chat, but a tombstone in
    /// a channel post's thread (Teams' post view), never yours to undo.
    #[test]
    fn others_deleted_messages_are_post_thread_tombstones() {
        // OST Test 3's deleted reply in OST Test Team > General, as the
        // chat service gave it to ost-test1 (2026-11-30).
        let m = serde_json::json!({"id": "1795831348390", "messagetype": "RichText/Html", "content": "",
            "from": "https://x/contacts/8:orgid:c3", "imdisplayname": "OST Test 3",
            "originalarrivaltime": "2026-11-28T02:02:45.000Z",
            "properties": {"deletetime": "1795831400000"}});
        assert!(view_of(&m, "8:orgid:me", "Me").is_none());
        let t = tombstone_of(&m).unwrap();
        assert!(t.deleted && !t.mine);
        assert_eq!(
            (t.id.as_str(), t.text.as_str(), t.html.as_str()),
            ("1795831348390", "", "")
        );
        // A message that isn't deleted is no tombstone.
        let mut kept = m.clone();
        kept["properties"] = serde_json::json!({});
        kept["content"] = serde_json::json!("<p>Hi</p>");
        assert!(tombstone_of(&kept).is_none());
    }

    /// Teams' Undo (TASK-0418): a message deleted here within the day, not
    /// Urgent or cross-posted; never one deleted elsewhere.
    #[test]
    fn undo_only_for_a_recent_delete_made_here() {
        let hour = std::time::Duration::from_secs(3600);
        let gone = MessageView {
            deleted: true,
            mine: true,
            ..Default::default()
        };
        assert!(undoable(&gone, Some(hour)));
        assert!(!undoable(&gone, None));
        assert!(!undoable(&gone, Some(UNDO_DELETE_FOR + hour)));
        let urgent = MessageView {
            importance: "urgent".into(),
            ..gone.clone()
        };
        assert!(!undoable(&urgent, Some(hour)));
        let crossed = MessageView {
            cross_post_id: "x".into(),
            ..gone.clone()
        };
        assert!(!undoable(&crossed, Some(hour)));
        let kept = MessageView {
            deleted: false,
            ..gone
        };
        assert!(!undoable(&kept, Some(hour)));
    }

    /// Channels (a posts channel's list, TASK-0410) and post threads keep
    /// others' deleted messages; chats and meeting chats don't.
    #[test]
    fn channels_and_post_threads_keep_tombstones_chats_dont() {
        assert!(keeps_tombstones("19:G@thread.tacv2"));
        assert!(keeps_tombstones("19:old@thread.skype"));
        assert!(keeps_tombstones(
            "19:G@thread.tacv2;messageid=1795643454739"
        ));
        assert!(!keeps_tombstones("19:group@thread.v2"));
        assert!(!keeps_tombstones("19:meeting_x@thread.v2"));
        assert!(!keeps_tombstones("19:a_b@unq.gbl.spaces"));
        assert!(!keeps_tombstones("48:notes"));
    }

    #[test]
    fn tag_mentions_send_and_highlight_as_teams() {
        // As Teams posted "OST TEST 69 tag mention: @OST test tag check" in
        // OST Test Team's General channel.
        let (html, m) = teams_html_and_mentions(
            r#"<p>OST TEST 69 tag mention: <a href="mention-tag:tmu3aacUko">OST test tag</a>&nbsp;check</p>"#,
        );
        assert_eq!(
            html,
            r#"<p>OST TEST 69 tag mention: <readonly class="skipProofing" itemtype="http://schema.skype.com/Mention" spellcheck="false"><span itemtype="http://schema.skype.com/Mention" itemscope itemid="0">OST test tag</span></readonly>&nbsp;check</p>"#
        );
        assert_eq!(
            serde_json::to_value(&m).unwrap(),
            serde_json::json!([{"@type": "http://schema.skype.com/Mention", "itemid": "0", "mri": "tmu3aacUko", "mentionType": "tag", "displayName": "OST test tag"}])
        );
        // Received: a tag you are in mentions you; your own post stays
        // editable with the tag kept, one link per word as Teams' edit box.
        let mentions = r#"[{"@type":"http://schema.skype.com/Mention","itemid":"0","mri":"tmu3aacUko","mentionType":"tag","displayName":"OST test tag"}]"#;
        let msg = |from: &str| serde_json::json!({"id": "1", "messagetype": "RichText/Html", "content": html, "from": format!("https://x/contacts/{from}"), "imdisplayname": "X", "properties": {"mentions": mentions}});
        let v = view_of(&msg("8:orgid:x"), "8:orgid:me", "Me").unwrap();
        assert!(v.html.contains("OST test tag") && !v.html.contains("readonly"));
        let tag = |mine| crate::api::teams::TeamTag {
            id: "tmu3aacUko".into(),
            name: "OST test tag".into(),
            count: 1,
            mine,
        };
        crate::api::teams::note_tags_for_test(&[tag(true)]);
        let v = view_of(&msg("8:orgid:x"), "8:orgid:me", "Me").unwrap();
        assert!(v.mentions_me && v.mention_kind == "me" && v.html.contains("mention-me"));
        let own = view_of(&msg("8:orgid:me"), "8:orgid:me", "Me").unwrap();
        assert!(
            own.edit_html.contains(r#"<a href="mention-tag:tmu3aacUko#e0">OST</a>&nbsp;<a href="mention-tag:tmu3aacUko#e0">test</a>&nbsp;<a href="mention-tag:tmu3aacUko#e0">tag</a>"#),
            "{}",
            own.edit_html
        );
        // Sent again, it is the same one mention.
        assert_eq!(
            teams_html_and_mentions(&own.edit_html),
            (html.clone(), m.clone())
        );
        crate::api::teams::note_tags_for_test(&[tag(false)]);
    }

    #[test]
    fn channel_and_team_mentions_highlight_posts() {
        let team = "19:ekCPvoD9glVOIeBqbQQXdfV-vTnBPkGFtas97c_IYnA1@thread.tacv2";
        // As Teams posted "OST TEST 60" (a channel and a team mention).
        let mentions = serde_json::json!([
            {"@type": "http://schema.skype.com/Mention", "itemid": 0, "mri": team, "mentionType": "channel", "displayName": "General"},
            {"@type": "http://schema.skype.com/Mention", "itemid": 1, "mri": team, "mentionType": "team", "displayName": "OST Test Team"}
        ]).to_string();
        let m = |mentions: &str, from: &str| serde_json::json!({"id": "1", "messagetype": "RichText/Html", "content": "<p>x</p>", "from": format!("https://x/contacts/{from}"), "imdisplayname": "X", "properties": {"mentions": mentions}});
        let v = view_of(&m(&mentions, "8:orgid:me"), "8:orgid:me", "Me").unwrap();
        assert_eq!(v.mention_kind, "channel");
        let only_team =
            serde_json::json!([{"itemid": 0, "mri": team, "mentionType": "team"}]).to_string();
        assert_eq!(
            view_of(&m(&only_team, "8:orgid:x"), "8:orgid:me", "Me")
                .unwrap()
                .mention_kind,
            "team"
        );
        // You, before anything else; Everyone only from someone else.
        let me_and_channel = serde_json::json!([{"itemid": 0, "mri": team, "mentionType": "channel"}, {"itemid": 1, "mri": "8:orgid:me", "mentionType": "person"}]).to_string();
        assert_eq!(
            view_of(&m(&me_and_channel, "8:orgid:x"), "8:orgid:me", "Me")
                .unwrap()
                .mention_kind,
            "me"
        );
        let everyone =
            serde_json::json!([{"itemid": 0, "mri": "19:g@thread.v2", "mentionType": "everyone"}])
                .to_string();
        assert_eq!(
            view_of(&m(&everyone, "8:orgid:x"), "8:orgid:me", "Me")
                .unwrap()
                .mention_kind,
            "everyone"
        );
        assert_eq!(
            view_of(&m(&everyone, "8:orgid:me"), "8:orgid:me", "Me")
                .unwrap()
                .mention_kind,
            ""
        );
    }

    #[test]
    fn shared_contacts_read_and_send_as_teams_does() {
        let png = SHARE_CONTACT_IDCARD_PNG.trim();
        // As Teams sent "OST TEST 64" (Share someone's contact info).
        let wire = format!(
            "<p><span title=\"ID card\" type=\"(idcard)\" class=\"animated-emoticon-20-idcard\" itemscope=\"Share_Contact_Card\"><img itemscope=\"\" itemtype=\"http://schema.skype.com/Emoji\" itemid=\"idcard\" src=\"data:image/png;base64,{png}\" title=\"ID card\" alt=\"\u{1FAAA}\" style=\"width:20px; height:20px\"></span><span itemtype=\"http://schema.skype.com/Mention\" itemscope=\"Share_Contact_Card\" itemid=\"0\">Randy Northrup</span>&nbsp; OST TEST 64 shared contact</p>"
        );
        let randy = "8:orgid:5050c9d6-b8a7-41f2-830a-0c51777b7dc3";
        let mentions = serde_json::json!([{"@type": "http://schema.skype.com/Mention", "itemid": 0, "mri": randy, "mentionType": "share-contact", "displayName": "Randy Northrup"}]).to_string();
        let m = serde_json::json!({"id": "1", "messagetype": "RichText/Html", "content": wire, "from": "https://x/contacts/8:orgid:me", "imdisplayname": "Me", "properties": {"mentions": mentions}});
        // Read by Randy: the card icon and the name, not a mention of him.
        let v = view_of(&m, randy, "Randy Northrup").unwrap();
        assert!(
            v.html.starts_with(&format!(
                "<p><img src=\"{CONTACT_CARD_SRC}\" width=\"20\" height=\"20\""
            )),
            "{}",
            v.html
        );
        assert!(
            v.html
                .contains("<span class=\"mention\">Randy Northrup</span>"),
            "{}",
            v.html
        );
        assert!(!v.mentions_me && v.mention_kind.is_empty());
        assert!(emoticon_ids(&v.html).is_empty());
        // Sent from the compose box: byte for byte Teams' own (the itemid
        // a string, as Teams 26304 sends every mention's, TASK-0428).
        let (html, out) = teams_html_and_mentions(&format!(
            "<p><a href=\"mention-contact:{randy}\">Randy Northrup</a>&nbsp; OST TEST 64 shared contact</p>"
        ));
        assert_eq!(html, wire);
        assert_eq!(
            serde_json::to_string(&out).unwrap(),
            format!(
                "[{{\"@type\":\"http://schema.skype.com/Mention\",\"itemid\":\"0\",\"mri\":\"{randy}\",\"mentionType\":\"share-contact\",\"displayName\":\"Randy Northrup\"}}]"
            )
        );
    }

    #[test]
    fn odsl_commands_read_as_teams_draws_them() {
        // Captured from a Channel Agent on winpc (2026-11-22, "OST TEST 246
        // agent"): a draft plan (typed object arguments), a Planner task, a
        // meeting to schedule and two bot-mention buttons.
        let plan = &super::odsl_statements(
            "{\"actions\":{\"odsl\":{\"statements\":[{\"name\":\"plan\",\"arguments\":{\"rawPlanData\":{\"type\":\"string\",\"name\":\"rawPlanData\",\"string\":\"{\\\"goal\\\":{\\\"title\\\":\\\"OST Test Project Launch\\\",\\\"dueDate\\\":\\\"2026-12-31\\\",\\\"description\\\":\\\"Launch the OST Test Project (OST TEST 246) by completing all required preparation, validation, and go-live activities within the available timeline.\\\"},\\\"tasks\\\":[{\\\"id\\\":\\\"m1\\\",\\\"title\\\":\\\"Project Launch Preparation\\\",\\\"startDateTime\\\":\\\"2026-11-23\\\",\\\"dueDateTime\\\":\\\"2026-12-04\\\",\\\"isMilestone\\\":true},{\\\"id\\\":\\\"t1\\\",\\\"title\\\":\\\"Define OST TEST 246 launch scope and objectives\\\",\\\"startDateTime\\\":\\\"2026-11-23\\\",\\\"dueDateTime\\\":\\\"2026-12-04\\\",\\\"parentId\\\":\\\"m1\\\"},{\\\"id\\\":\\\"m2\\\",\\\"title\\\":\\\"Validation and Readiness Review\\\",\\\"startDateTime\\\":\\\"2026-12-07\\\",\\\"dueDateTime\\\":\\\"2026-12-18\\\",\\\"isMilestone\\\":true},{\\\"id\\\":\\\"t2\\\",\\\"title\\\":\\\"Validate OST TEST 246 readiness against launch criteria\\\",\\\"startDateTime\\\":\\\"2026-12-07\\\",\\\"dueDateTime\\\":\\\"2026-12-18\\\",\\\"parentId\\\":\\\"m2\\\"},{\\\"id\\\":\\\"m3\\\",\\\"title\\\":\\\"Go-Live Execution\\\",\\\"startDateTime\\\":\\\"2026-12-21\\\",\\\"dueDateTime\\\":\\\"2026-12-31\\\",\\\"isMilestone\\\":true},{\\\"id\\\":\\\"t3\\\",\\\"title\\\":\\\"Execute OST TEST 246 go-live and confirm launch success\\\",\\\"startDateTime\\\":\\\"2026-12-21\\\",\\\"dueDateTime\\\":\\\"2026-12-31\\\",\\\"parentId\\\":\\\"m3\\\"}],\\\"taskDependencies\\\":[{\\\"predecessorId\\\":\\\"t1\\\",\\\"successorId\\\":\\\"t2\\\"},{\\\"predecessorId\\\":\\\"t2\\\",\\\"successorId\\\":\\\"t3\\\"}]}\"},\"planData\":{\"type\":\"string\",\"name\":\"plan\",\"string\":\"{\\\"title\\\":\\\"OST Test Project Launch\\\"}\"},\"tasks\":{\"type\":\"string\",\"name\":\"tasks\",\"string\":\"[{\\\"title\\\":\\\"Project Launch Preparation\\\",\\\"taskId\\\":\\\"m1\\\",\\\"planId\\\":\\\"\\\",\\\"percentComplete\\\":0,\\\"dueDate\\\":\\\"2026-12-04\\\",\\\"startDate\\\":\\\"2026-11-23\\\",\\\"link\\\":\\\"\\\",\\\"planLink\\\":\\\"\\\",\\\"isSummaryTask\\\":true},{\\\"title\\\":\\\"Define OST TEST 246 launch scope and objectives\\\",\\\"taskId\\\":\\\"t1\\\",\\\"planId\\\":\\\"\\\",\\\"percentComplete\\\":0,\\\"dueDate\\\":\\\"2026-12-04\\\",\\\"startDate\\\":\\\"2026-11-23\\\",\\\"link\\\":\\\"\\\",\\\"planLink\\\":\\\"\\\",\\\"parentId\\\":\\\"m1\\\"},{\\\"title\\\":\\\"Validation and Readiness Review\\\",\\\"taskId\\\":\\\"m2\\\",\\\"planId\\\":\\\"\\\",\\\"percentComplete\\\":0,\\\"dueDate\\\":\\\"2026-12-18\\\",\\\"startDate\\\":\\\"2026-12-07\\\",\\\"link\\\":\\\"\\\",\\\"planLink\\\":\\\"\\\",\\\"isSummaryTask\\\":true},{\\\"title\\\":\\\"Validate OST TEST 246 readiness against launch criteria\\\",\\\"taskId\\\":\\\"t2\\\",\\\"planId\\\":\\\"\\\",\\\"percentComplete\\\":0,\\\"dueDate\\\":\\\"2026-12-18\\\",\\\"startDate\\\":\\\"2026-12-07\\\",\\\"link\\\":\\\"\\\",\\\"planLink\\\":\\\"\\\",\\\"parentId\\\":\\\"m2\\\"},{\\\"title\\\":\\\"Go-Live Execution\\\",\\\"taskId\\\":\\\"m3\\\",\\\"planId\\\":\\\"\\\",\\\"percentComplete\\\":0,\\\"dueDate\\\":\\\"2026-12-31\\\",\\\"startDate\\\":\\\"2026-12-21\\\",\\\"link\\\":\\\"\\\",\\\"planLink\\\":\\\"\\\",\\\"isSummaryTask\\\":true},{\\\"title\\\":\\\"Execute OST TEST 246 go-live and confirm launch success\\\",\\\"taskId\\\":\\\"t3\\\",\\\"planId\\\":\\\"\\\",\\\"percentComplete\\\":0,\\\"dueDate\\\":\\\"2026-12-31\\\",\\\"startDate\\\":\\\"2026-12-21\\\",\\\"link\\\":\\\"\\\",\\\"planLink\\\":\\\"\\\",\\\"parentId\\\":\\\"m3\\\"}]\"},\"localizedStrings\":{\"type\":\"jsonGrid\",\"name\":\"localizedStrings\",\"json\":\"[[{\\\"ODSL_OPEN_IN_PLANNER_LABEL\\\":{\\\"value\\\":\\\"Open in Planner\\\",\\\"isLocalized\\\":true},\\\"ODSL_DUE_ON_LABEL\\\":{\\\"value\\\":\\\"Due on {0}\\\",\\\"isLocalized\\\":true},\\\"ODSL_NO_DUE_DATE_LABEL\\\":{\\\"value\\\":\\\"No due date\\\",\\\"isLocalized\\\":true},\\\"ODSL_SET_DUE_DATE_IN_PLANNER\\\":{\\\"value\\\":\\\"Set due date in Planner\\\",\\\"isLocalized\\\":true},\\\"ODSL_DRAFTWORKBACKPLAN_CREATE_LABEL\\\":{\\\"value\\\":\\\"Save to Planner\\\",\\\"isLocalized\\\":true},\\\"ODSL_DRAFTWORKBACKPLAN_DISCARD_LABEL\\\":{\\\"value\\\":\\\"Discard\\\",\\\"isLocalized\\\":true},\\\"ODSL_ASK_FOR_CHANGES_LABEL\\\":{\\\"value\\\":\\\"Ask for changes\\\",\\\"isLocalized\\\":true},\\\"ODSL_MAKES_THESE_CHANGES_LABEL\\\":{\\\"value\\\":\\\"make these changes:\\\",\\\"isLocalized\\\":true},\\\"ODSL_VIEW_IN_PLANNER_LABEL\\\":{\\\"value\\\":\\\"View in Planner\\\",\\\"isLocalized\\\":true},\\\"ODSL_STATUS_INDICATOR_COMMIT_PLAN_INPROGRESS_LABEL\\\":{\\\"value\\\":\\\"Saving to Planner...\\\",\\\"isLocalized\\\":true},\\\"ODSL_STATUS_INDICATOR_COMMIT_PLAN_ERROR_LABEL\\\":{\\\"value\\\":\\\"Failed to save tasks to Planner. Please try again.\\\",\\\"isLocalized\\\":true},\\\"ODSL_STATUS_INDICATOR_GOALS_EXHAUSTED_ERROR_LABEL\\\":{\\\"value\\\":\\\"You’ve hit the goal limit. Remove a goal to make space for this plan.\\\",\\\"isLocalized\\\":true}}]]\"},\"state\":{\"type\":\"string\",\"name\":\"state\",\"string\":\"DRAFT\"},\"locale\":{\"type\":\"string\",\"name\":\"locale\",\"string\":\"en-US\"}}}]},\"entities\":[\"chat\"]}}",
        )[0];
        let c = &plan["command"];
        assert_eq!(c["kind"], "plan");
        assert_eq!(c["title"], "OST Test Project Launch");
        assert_eq!(c["state"], "DRAFT");
        assert_eq!(c["hierarchical"], true);
        assert_eq!(c["tasks"].as_array().unwrap().len(), 6);
        assert_eq!(c["tasks"][0]["summary"], true);
        assert_eq!(c["tasks"][1]["parent"], "m1");
        assert_eq!(c["tasks"][1]["due"], "2026-12-04");
        assert_eq!(
            c["strings"]["ODSL_DRAFTWORKBACKPLAN_CREATE_LABEL"],
            "Save to Planner"
        );
        assert_eq!(
            c["strings"]["ODSL_ASK_FOR_CHANGES_LABEL"],
            "Ask for changes"
        );
        assert_eq!(plan["raw"]["name"], "plan");
        let tasks = &super::odsl_statements(
            "{\"actions\":{\"odsl\":{\"statements\":[{\"name\":\"tasks\",\"arguments\":{\"tasks\":{\"type\":\"string\",\"name\":\"tasks\",\"string\":\"[{\\\"title\\\":\\\"Review the OST test project launch plan\\\",\\\"taskId\\\":\\\"adgwnAeVFUS6bhX0Fhf0nWUALIfg\\\",\\\"planId\\\":\\\"LzKNuPa0xEm6rfyRZ-A8E2UAHAXk\\\",\\\"percentComplete\\\":0,\\\"dueDate\\\":\\\"2026-11-27T00:00:00.000Z\\\",\\\"assignments\\\":[\\\"4287e791-1b98-4963-8b94-281c50472683\\\"],\\\"aiAssistedTask\\\":false,\\\"link\\\":\\\"https://teams.microsoft.com/l/entity/com.microsoft.teamspace.tab.planner/mytasks?webUrl=https://tasks.teams.microsoft.com/teamsui/personalApp/alltasklists&context={\\\\\\\"subEntityId\\\\\\\":\\\\\\\"/v1/plan/LzKNuPa0xEm6rfyRZ-A8E2UAHAXk/view/board/task/adgwnAeVFUS6bhX0Fhf0nWUALIfg\\\\\\\"}\\\",\\\"planLink\\\":\\\"https://teams.microsoft.com/l/entity/com.microsoft.teamspace.tab.planner/mytasks?webUrl=https://tasks.teams.microsoft.com/teamsui/personalApp/alltasklists&context={\\\\\\\"subEntityId\\\\\\\":\\\\\\\"/v1/plan/LzKNuPa0xEm6rfyRZ-A8E2UAHAXk/view/board\\\\\\\"}\\\",\\\"requestedLanguage\\\":\\\"\\\",\\\"userQueryLanguage\\\":\\\"\\\"}]\"}}}]},\"entities\":[\"chat\"]}}",
        )[0]["command"];
        assert_eq!(tasks["kind"], "tasks");
        assert_eq!(
            tasks["tasks"][0]["title"],
            "Review the OST test project launch plan"
        );
        assert_eq!(tasks["tasks"][0]["percent"], 0.0);
        assert_eq!(tasks["tasks"][0]["due"], "2026-11-27T00:00:00.000Z");
        assert_eq!(
            tasks["tasks"][0]["assignments"][0],
            "4287e791-1b98-4963-8b94-281c50472683"
        );
        assert!(
            tasks["tasks"][0]["link"]
                .as_str()
                .unwrap()
                .starts_with("https://teams.microsoft.com/l/entity/")
        );
        let meet = &super::odsl_statements(
            "{\"actions\":{\"odsl\":{\"statements\":[{\"name\":\"createMeeting\",\"arguments\":[{\"name\":\"subject\",\"value\":\"OST Test Project Launch\"},{\"name\":\"startTime\",\"value\":\"2026-11-23T18:00:00Z\"},{\"name\":\"durationInMinutes\",\"value\":30},{\"name\":\"body\",\"value\":\"Discuss the launch of the OST test project, review the plan, and align on next steps.\"},{\"name\":\"localizedStrings\",\"value\":[[{\"PROJECT_AGENT_SCHEDULE_MEETING_TEXT\":{\"value\":\"Schedule Meeting\",\"isLocalized\":true},\"PROJECT_AGENT_EDIT_MEETING_TEXT\":{\"value\":\"Edit\",\"isLocalized\":true},\"PROJECT_AGENT_DISCARD_MEETING_TEXT\":{\"value\":\"Discard meeting\",\"isLocalized\":true}}]]},{\"name\":\"locale\",\"value\":\"en-US\"},{\"name\":\"attendees\",\"value\":[{\"name\":\"userId\",\"value\":\"8:orgid:4287e791-1b98-4963-8b94-281c50472683\"}]}]}]},\"entities\":[\"meeting\"]}}",
        )[0]["command"];
        assert_eq!(meet["kind"], "createMeeting");
        assert_eq!(meet["subject"], "OST Test Project Launch");
        assert_eq!(meet["start"], "2026-11-23T18:00:00Z");
        assert_eq!(meet["duration"], 30.0);
        assert_eq!(
            meet["attendees"][0]["user_id"],
            "8:orgid:4287e791-1b98-4963-8b94-281c50472683"
        );
        assert_eq!(
            meet["strings"]["PROJECT_AGENT_SCHEDULE_MEETING_TEXT"],
            "Schedule Meeting"
        );
        assert_eq!(
            meet["strings"]["PROJECT_AGENT_DISCARD_MEETING_TEXT"],
            "Discard meeting"
        );
        let gbm = super::odsl_statements(
            "{\"actions\":{\"odsl\":{\"statements\":[{\"name\":\"genericBotMention\",\"arguments\":[{\"name\":\"displayText\",\"value\":\"Provide answers\"},{\"name\":\"messageContent\",\"value\":\"here are my answers:\"},{\"name\":\"forceLineBreak\",\"value\":\"false\"}]},{\"name\":\"genericBotMention\",\"arguments\":[{\"name\":\"displayText\",\"value\":\"Draft a plan\"},{\"name\":\"messageContent\",\"value\":\"draft a plan using the available information\"},{\"name\":\"forceLineBreak\",\"value\":\"true\"}]}]}}}",
        );
        assert_eq!(gbm.len(), 2);
        assert_eq!(gbm[0]["command"]["title"], "Provide answers");
        assert_eq!(gbm[0]["command"]["content"], "here are my answers:");
        assert_eq!(gbm[0]["command"]["line_break"], false);
        assert_eq!(gbm[1]["command"]["title"], "Draft a plan");
        assert_eq!(gbm[1]["command"]["line_break"], true);
        // From Teams' schema (not triggered live: the Facilitator's).
        let more = super::odsl_statements(
            "{\"actions\": {\"odsl\": {\"statements\": [{\"name\": \"questionsList\", \"arguments\": [{\"name\": \"questions\", \"value\": \"[{\\\"id\\\": \\\"q1\\\", \\\"topic\\\": \\\"Launch\\\", \\\"question\\\": \\\"When do we ship?\\\", \\\"timestamp\\\": \\\"2026-11-22T10:00:00Z\\\", \\\"from\\\": [\\\"8:orgid:a\\\"], \\\"reactionsCount\\\": 2, \\\"citations\\\": [{\\\"id\\\": 1, \\\"title\\\": \\\"Transcript\\\", \\\"link\\\": \\\"https://example.com/t\\\"}]}, {\\\"id\\\": \\\"q2\\\", \\\"topic\\\": \\\"Launch\\\", \\\"question\\\": \\\"Who signs off?\\\", \\\"timestamp\\\": \\\"2026-11-22T10:01:00Z\\\", \\\"from\\\": [\\\"8:orgid:b\\\"], \\\"reactionsCount\\\": 0, \\\"citations\\\": []}]\"}]}, {\"name\": \"agendaTimer\", \"arguments\": [{\"name\": \"action\", \"value\": \"start\"}, {\"name\": \"callId\", \"value\": \"call-1\"}, {\"name\": \"status\", \"value\": \"\"}]}]}}}",
        );
        assert_eq!(
            more[0]["command"]["questions"][1]["question"],
            "Who signs off?"
        );
        assert_eq!(more[0]["command"]["questions"][0]["reactions"], 2);
        assert_eq!(
            more[0]["command"]["questions"][0]["citations"][0]["title"],
            "Transcript"
        );
        assert_eq!(more[1]["command"]["kind"], "agendaTimer");
        assert_eq!(more[1]["command"]["action"], "start");
        // Unknown commands carry none.
        assert!(
            super::odsl_statements(
                r#"{"actions":{"odsl":{"statements":[{"name":"whiteboard","arguments":[]}]}}}"#
            )[0]["command"]
                .is_null()
        );
    }

    #[test]
    fn agent_loop_link_unfurls_in_place() {
        // A Channel Agent's answer with a Loop page (captured 2026-11-22,
        // "OST TEST 206 agent I"): the FluidAutoEmbedLink becomes a Loop
        // part where the link was; the emoticon before it stays in the text.
        let content = "<p>\n<blockquote itemscope itemtype=\"http://schema.skype.com/Reply\" itemid=\"1795382862995\"><strong itemprop=\"mri\" itemid=\"8:orgid:4287e791-1b98-4963-8b94-281c50472683\">OST Test 1</strong><span itemprop=\"time\" itemid=\"1795382862995\"></span><p itemprop=\"preview\">OST TEST channel Agent OST TEST 206: create a weekly status report for this channel</p></blockquote>\n\n\n<p>Hi <span itemscope itemtype=\"http://schema.skype.com/Mention\" itemid=\"0\">OST Test 1</span>, here's this week's status report — since the channel launched today, it's a quiet note:</p>\n\n\n<p><span title=\"Page\" type=\"(1f4c4_pagefacingup)\" class=\"animated-emoticon-20-1f4c4_pagefacingup\" itemscope><img itemscope itemtype=\"http://schema.skype.com/Emoji\" itemid=\"1f4c4_pagefacingup\" src=\"https://statics.teams.cdn.office.net/evergreen-assets/personal-expressions/v2/assets/emoticons/1f4c4_pagefacingup/default/20_f.png\" title=\"Page\" alt=\"📄\" style=\"width:20px;height:20px\" /></span> <a href=\"https://scnetsolutions.sharepoint.com/:fl:/r/sites/OSTTEST206agentI/Shared%20Documents/OST%20TEST%20channel/Generated%20Docs/Weekly%20Status%20Report%20%E2%80%94%20Week%20of%20Nov%2017%E2%80%9322,%202026.loop?d=w84f81467346c4a1e868204716bccb9e1&amp;csf=1&amp;web=1&amp;nav=cz0lMkZzaXRlcyUyRk9TVFRFU1QyMDZhZ2VudEkmZD1iIWtVbnUwSkVJMmtHV0FKclFzWjZxRkx4ZnpqTUp0ZUpDaHRGZERXaGtIRE9EWFZhdnZCWXNSTE82THU5MlhadkUmZj0wMVI0RUFLQ1RIQ1Q0SUkzQlVEWkZJTkFRRU9GVjRaT1BCJmM9JTJGJmZsdWlkPTEmcD0lNDBmbHVpZHglMkZsb29wLXBhZ2UtY29udGFpbmVy\" itemtype=\"http://schema.skype.com/FluidAutoEmbedLink\" title=\"https://scnetsolutions.sharepoint.com/:fl:/r/sites/osttest206agenti/shared%20documents/ost%20test%20channel/generated%20docs/weekly%20status%20report%20%e2%80%94%20week%20of%20nov%2017%e2%80%9322,%202026.loop?d=w84f81467346c4a1e868204716bccb9e1&amp;csf=1&amp;web=1&amp;nav=cz0lmkzzaxrlcyuyrk9tvfrfu1qymdzhz2vudekmzd1iiwtvbnuwskvjmmthv0fkclfzwjzxrkx4znpqtup0zupdahrgzerxagtire9ewfzhdnzcwxnste82thu5mlhadkumzj0wmvi0ruflq1riq1q0sukzqlvewkzjtkfrru9gvjrat1bcjmm9jtjgjmzsdwlkptemcd0lndbmbhvpzhglmkzsb29wlxbhz2uty29udgfpbmvy\">Weekly Status Report — Week of Nov 17–22, 2026</a></p>\n\n\n<p>To set up a recurring weekly routine, what day and time would you like the report posted? (e.g., \"every Monday at 9 AM\")</p>\n\n</p>";
        let m = serde_json::json!({"id": "1795382871609", "messagetype": "RichText/Html", "content": content, "from": "https://x/contacts/28:3cf96df7-3ecf-460a-a065-d1ca251969e4", "imdisplayname": "Project-Agent-Prod"});
        let v = view_of(
            &m,
            "8:orgid:4287e791-1b98-4963-8b94-281c50472683",
            "OST Test 1",
        )
        .unwrap();
        let loops: Vec<&FlowPart> = v.flow.iter().filter(|p| p.loop_url.is_some()).collect();
        assert_eq!(loops.len(), 1, "{:?}", v.flow);
        let url = loops[0].loop_url.as_deref().unwrap();
        assert!(
            url.starts_with("https://scnetsolutions.sharepoint.com/:fl:/r/sites/OSTTEST206agentI/"),
            "{url}"
        );
        assert!(url.contains("&csf=1&web=1&nav=cz0l"), "{url}");
        // The page's title (the link text) isn't left in the text.
        let all: String = std::iter::once(v.html.clone())
            .chain(v.flow.iter().map(|p| p.html.clone()))
            .collect();
        assert!(!all.contains("Weekly Status Report"), "{all}");
        assert!(all.contains("what day and time would you like"), "{all}");
        // The text before it (the message's first text) ends with the page
        // emoticon; the text after it follows the card.
        let at = v.flow.iter().position(|p| p.loop_url.is_some()).unwrap();
        assert_eq!(at, 0, "{:?}", v.flow);
        assert!(
            v.html.contains("1f4c4_pagefacingup") && v.html.contains("it's a quiet note"),
            "{}",
            v.html
        );
        assert!(
            v.flow[at + 1].html.contains("recurring weekly routine"),
            "{:?}",
            v.flow
        );
        // Without the marker (previews, search) it stays a link.
        assert!(
            sanitize_html(content).contains("<a href=\"https://scnetsolutions.sharepoint.com/")
        );
    }

    #[test]
    fn an_unclosed_quote_keeps_its_text() {
        // Any chat member can send a `<blockquote>` that is never closed:
        // its body was cut a closing tag's length (13 bytes) short of the
        // end, inside the "é" here, and the panic stopped the chat's
        // messages from loading (TASK-0456).
        let m = |c: &str| serde_json::json!({"id": "1", "messagetype": "RichText/Html", "content": c, "from": "https://x/contacts/8:orgid:them", "imdisplayname": "Them"});
        for (content, want) in [
            (format!("<blockquote>{}", "é".repeat(10)), "é".repeat(10)),
            (
                format!("<p>before</p><blockquote><p>{}x</p>", "é".repeat(12)),
                format!("{}x", "é".repeat(12)),
            ),
            ("<blockquote>é".to_string(), "é".to_string()),
        ] {
            let v = view_of(&m(&content), "8:orgid:me", "Me").unwrap();
            let quote = v
                .flow
                .iter()
                .find_map(|f| f.quote.clone())
                .unwrap_or_default();
            assert!(quote.contains(&want), "{content:?} -> {quote:?}");
        }
        let _ = view_of(&m("<blockquote>"), "8:orgid:me", "Me");
        // A closed quote still loses only its closing tag.
        let v = view_of(
            &m("<blockquote>ééé</blockquote><p>after</p>"),
            "8:orgid:me",
            "Me",
        )
        .unwrap();
        assert_eq!(v.flow[0].quote.as_deref(), Some("ééé"));
    }

    #[test]
    fn teams_formatting_reads_as_teams_shows_it() {
        let m = |c: &str| serde_json::json!({"id": "1", "messagetype": "RichText/Html", "content": c, "from": "https://x/contacts/8:orgid:them", "imdisplayname": "Them"});
        // As Teams sent "OST TEST 66": a quote, highlight, colour, size.
        let fmt = "<blockquote>\r\n<p><span style=\"background-color:#FDD472\">OST TEST 66 highlighted</span></p>\r\n</blockquote>\r\n<p><span style=\"background-color:#FDD472; color:#B6424C\">red text</span></p>\r\n<p><span style=\"background-color:inherit; color:inherit; font-size:x-large\">large text</span></p>\r\n<p>&nbsp;</p>";
        let v = view_of(&m(fmt), "8:orgid:me", "Me").unwrap();
        assert_eq!(v.html, "");
        assert_eq!(
            v.flow[0].quote.as_deref(),
            Some("<p><span style=\"background-color:#fdd472\">OST TEST 66 highlighted</span></p>")
        );
        assert_eq!(
            v.flow[1].html,
            "<p><span style=\"background-color:#fdd472; color:#b6424c\">red text</span></p>\r\n<p style=\"line-height:34px\"><span style=\"font-size:24px\">large text</span></p>\r\n<p>&nbsp;</p>"
        );
        // As Teams sent "OST TEST 68": text, then a code block.
        let code = "<p>OST TEST 68 code block:</p>\r\n<p></p>\r\n<p itemtype=\"http://schema.skype.com/CodeBlockEditor\" id=\"x_codeBlockEditor-1b8c\">\r\n&nbsp;</p>\r\n<pre class=\"language-plaintext\" itemid=\"codeBlockEditor-1b8c\"><code>let x = 1;\nlet y = x &lt; 2;</code></pre>";
        let v = view_of(&m(code), "8:orgid:me", "Me").unwrap();
        assert_eq!(v.html, "<p>OST TEST 68 code block:</p>");
        assert_eq!(
            v.flow,
            [FlowPart {
                code: Some(CodeBlock {
                    lang: "plaintext".into(),
                    name: "Plain Text".into(),
                    header: true,
                    text: "let x = 1;\nlet y = x < 2;".into()
                }),
                ..Default::default()
            }]
        );
        // A <pre> without Teams' code block editor marker is Teams' plain
        // box: no header (CodeBlockEditorDeserializer, TASK-0711).
        let bare =
            "<p>OST audit r2: code block</p><pre class=\"language-rust\">fn main() {\n}</pre>";
        let v = view_of(&m(bare), "8:orgid:me", "Me").unwrap();
        assert_eq!(v.flow.len(), 1);
        let block = v.flow[0].code.as_ref().unwrap();
        assert!(!block.header);
        assert_eq!(block.lang, "rust");
        // The marker gives only the <pre> right after it a header.
        let two = "<p itemtype=\"http://schema.skype.com/CodeBlockEditor\">&nbsp;</p><pre class=\"language-c\">a</pre><pre class=\"language-c\">b</pre>";
        let v = view_of(&m(two), "8:orgid:me", "Me").unwrap();
        let headers: Vec<bool> = v
            .flow
            .iter()
            .filter_map(|f| f.code.as_ref().map(|c| c.header))
            .collect();
        assert_eq!(headers, [true, false]);
        // Any element between the marker and the <pre> (a span, a picture)
        // means it isn't the marker's next sibling.
        let between = "<p itemtype=\"http://schema.skype.com/CodeBlockEditor\">&nbsp;</p><span>x</span><pre class=\"language-c\">a</pre>";
        let v = view_of(&m(between), "8:orgid:me", "Me").unwrap();
        let block = v.flow.iter().find_map(|f| f.code.as_ref()).unwrap();
        assert!(!block.header);
        // Unsafe styles go.
        assert_eq!(
            text_style("color:red; background-color:url(x); font-size:x-large"),
            Some("font-size:24px".into())
        );
        assert_eq!(text_style("background-color:inherit; color:inherit"), None);
        assert_eq!(text_style("font-size:NaNpx"), None);
        assert_eq!(text_style("font-size:infpx"), None);
    }

    /// A line's height follows only the formatting's font size, never
    /// text that reads like one, and is bounded.
    #[test]
    fn line_height_follows_only_formatting() {
        let m = |c: &str| serde_json::json!({"id": "1", "messagetype": "RichText/Html", "content": c, "from": "https://x/contacts/8:orgid:them", "imdisplayname": "Them"});
        for text in [
            "<p>font-size: 99999999px</p>",
            "<p>font-size:99999999px and font-size:NaNpx</p>",
            "<p>style=\"font-size:500px\"</p>",
        ] {
            let v = view_of(&m(text), "8:orgid:me", "Me").unwrap();
            let all = format!("{}{:?}", v.html, v.flow);
            assert!(!all.contains("line-height"), "{text:?} -> {all}");
        }
        // Formatting is clamped by the sanitiser (48 px at most).
        let big = "<p><span style=\"font-size:99999999px\">big</span></p>";
        let v = view_of(&m(big), "8:orgid:me", "Me").unwrap();
        let all = format!("{}{:?}", v.html, v.flow);
        assert!(all.contains("line-height:69px"), "{all}");
        // And the line itself is bounded whatever reaches it.
        assert_eq!(
            sized_lines("<p><span style=\"font-size:100000px\">x</span></p>"),
            "<p style=\"line-height:137px\"><span style=\"font-size:100000px\">x</span></p>"
        );
        assert_eq!(
            sized_lines("<p><span style=\"font-size:infpx\">x</span>font-size:90px</p>"),
            "<p><span style=\"font-size:infpx\">x</span>font-size:90px</p>"
        );
    }

    /// Message HTML nests no deeper than html_safe allows; the text inside
    /// stays.
    #[test]
    fn message_html_nesting_is_bounded() {
        use crate::html_safe::{MAX_DEPTH, MAX_TABLE_DEPTH};
        let deep = format!("{}deep{}", "<b>".repeat(500), "</b>".repeat(500));
        let out = sanitize_html_marking(&deep, &[]);
        assert_eq!(out.matches("<b>").count(), MAX_DEPTH);
        assert_eq!(out.matches("</b>").count(), MAX_DEPTH);
        assert!(out.contains("deep"));
        let tables = format!(
            "{}x{}",
            "<table><tr><td>".repeat(30),
            "</td></tr></table>".repeat(30)
        );
        let out = sanitize_html_marking(&tables, &[]);
        assert_eq!(out.matches("<table").count(), MAX_TABLE_DEPTH);
        assert_eq!(out.matches("</table>").count(), MAX_TABLE_DEPTH);
        let spans = format!(
            "{}x{}",
            "<span style=\"color:#ff0000\">".repeat(200),
            "</span>".repeat(200)
        );
        let out = sanitize_html_marking(&spans, &[]);
        assert_eq!(out.matches("<span").count(), MAX_DEPTH);
        assert_eq!(out.matches("</span>").count(), MAX_DEPTH);
        // A closing tag with nothing of its name open makes no room
        // (release candidate 3 M-5: `<ul><li></b>` repeated nested past
        // the limit).
        // How deep the output nests, closing tags matched by name.
        let nesting = |html: &str| {
            let (mut stack, mut most) = (Vec::<String>::new(), 0);
            for t in html.split('<').skip(1) {
                let t = t.split('>').next().unwrap_or_default();
                let name: String = t
                    .trim_start_matches('/')
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect();
                if t.starts_with('/') {
                    if let Some(at) = stack.iter().rposition(|n| *n == name) {
                        stack.truncate(at);
                    }
                } else if !t.ends_with('/') && name != "br" && name != "hr" && name != "img" {
                    stack.push(name);
                    most = most.max(stack.len());
                }
            }
            most
        };
        let stray = format!("{}x", "<ul><li></b></i>".repeat(500));
        let out = sanitize_html_marking(&stray, &[]);
        assert!(nesting(&out) <= MAX_DEPTH, "{}", nesting(&out));
        assert!(!out.contains("</b>") && !out.contains("</i>"), "{out}");
        // A list's items left open are siblings, not nesting.
        let items = format!("<ul>{}</ul>", "<li>x".repeat(100));
        assert_eq!(
            sanitize_html_marking(&items, &[]).matches("<li>").count(),
            100
        );
        // Closing an outer element closes what was left open inside it.
        let out = sanitize_html_marking(&"<ol><li><b>x</ol>".repeat(100), &[]);
        assert_eq!(out.matches("<ol>").count(), 100, "{out}");
        // Siblings aren't nesting: a long flat message keeps every tag.
        let flat = "<p><b>x</b></p>".repeat(500);
        assert_eq!(
            sanitize_html_marking(&flat, &[]).matches("<b>").count(),
            500
        );
        // Tags past the limit cost no more than the rest: a message of very
        // many nested spans is sanitised in linear time (a scan of the
        // span stack per tag would take minutes).
        let n = 200_000;
        let many = format!(
            "{}x{}",
            "<span style=\"color:#ff0000\">".repeat(n),
            "</span>".repeat(n)
        );
        let started = std::time::Instant::now();
        let out = sanitize_html_marking(&many, &[]);
        assert_eq!(out.matches("<span").count(), MAX_DEPTH);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(20),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn card_messages_parse_as_teams_reads_them() {
        use base64::Engine;
        let swift = serde_json::json!({"type": "message/card", "attachments": [
            {"contentType": "application/vnd.microsoft.card.adaptive", "content": {"type": "AdaptiveCard", "version": "1.5", "body": [{"type": "TextBlock", "text": "Hi"}]}}
        ]});
        let b64 = base64::engine::general_purpose::STANDARD.encode(swift.to_string());
        let m = serde_json::json!({
            "id": "1", "messagetype": "RichText/Media_Card", "from": "https://x/contacts/28:bot",
            "content": format!("<URIObject type=\"SWIFT.1\"><Swift b64=\"{b64}\"/></URIObject>"),
        });
        let v = view_of(&m, "8:orgid:me", "Me").unwrap();
        assert_eq!(v.cards.len(), 1);
        assert_eq!(v.cards[0].content["body"][0]["text"], "Hi");
        assert_eq!(v.text, "Sent a card");
        let fallback = format!(
            "<URIObject type=\"SWIFT.1\">{}</URIObject>",
            escape(&swift.to_string())
        );
        assert!(swift_payload(&fallback).is_some());
        let enc = format!(
            "<uriobject type=\"SWIFT.1\">{}</uriobject>",
            swift
                .to_string()
                .replace('{', "%7B")
                .replace('}', "%7D")
                .replace('"', "%22")
        );
        assert!(swift_payload(&enc).is_some());
        // A `%` before a multi-byte character in the fallback text
        // panicked in the percent decoder (TASK-0456).
        assert!(swift_payload("<URIObject type=\"SWIFT.1\">%aé</URIObject>").is_none());
        let m = serde_json::json!({
            "id": "1", "messagetype": "RichText/Media_Card",
            "from": "https://x/contacts/8:orgid:them", "imdisplayname": "Them",
            "content": "<URIObject type=\"SWIFT.1\">%aé %é</URIObject>",
        });
        let _ = view_of(&m, "8:orgid:me", "Me");
        let props = serde_json::json!({"cards": "[{\"cardClientId\":\"c1\",\"contentType\":\"application/vnd.microsoft.card.hero\",\"content\":{\"title\":\"T\"}}]"});
        let c = property_cards(Some(&props));
        assert_eq!(c[0].content["title"], "T");
    }

    #[test]
    fn follow_state_as_teams_derives_it() {
        let post = |id: &str, mine: bool, explicit: Option<bool>| MessageView {
            id: id.into(),
            root_id: id.into(),
            mine,
            follow_explicit: explicit,
            ..Default::default()
        };
        let mut t = vec![
            post("1", true, None),
            post("2", false, None),
            post("3", false, Some(true)),
            post("4", true, Some(false)),
            post("5", false, None),
            MessageView {
                id: "6".into(),
                root_id: "5".into(),
                mine: true,
                ..Default::default()
            },
        ];
        let mut rc = std::collections::HashMap::new();
        rc.insert("2".to_string(), 1);
        rc.insert("1".to_string(), 3);
        apply_following(&mut t, &rc);
        let f: Vec<bool> = t.iter().take(5).map(|m| m.following).collect();
        assert_eq!(f, vec![false, true, true, false, true]);
        let e = serde_json::json!([{"key": "follow", "users": [{"mri": "me", "value": "1"}]}, {"key": "like", "users": [{"mri": "a"}]}]);
        assert_eq!(follow_of(&e, "me"), Some(true));
        let r = reactions_of(&e, "me");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].key, "yes");
    }

    #[test]
    fn meet_now_events_pair_as_teams_shows_them() {
        let started = serde_json::json!({"id": "1", "messagetype": "Event/Call", "from": "https://x/contacts/8:orgid:me",
            "content": "<partlist type=\"started\" alt=\"\"><part identity=\"8:orgid:me\"><name>8:orgid:me</name></part></partlist><conversationType>\"huddleGroupCall\"</conversationType><callEventType>callStarted</callEventType><callId>c1</callId>"});
        let ended = serde_json::json!({"id": "2", "messagetype": "Event/Call", "from": "https://x/contacts/8:orgid:me",
            "content": "<ended/><partlist alt=\"\" count=\"1\"><part identity=\"8:orgid:me\"><duration>134</duration></part></partlist><callEventType>callEnded</callEventType><callId>c1</callId>"});
        let other = serde_json::json!({"id": "3", "messagetype": "Event/Call", "from": "https://x/contacts/8:orgid:me",
            "content": "<partlist alt=\"\"></partlist><callEventType>callStarted</callEventType><callId>c2</callId>"});
        let mut v: Vec<MessageView> = [started, ended, other]
            .iter()
            .filter_map(|m| view_of(m, "8:orgid:me", "Me"))
            .collect();
        sort_by_arrival(&mut v);
        assert_eq!(
            (
                v[0].call_state.as_str(),
                v[0].call_huddle,
                v[0].call_active,
                v[0].call_initiator.as_str()
            ),
            ("started", true, false, "")
        );
        assert_eq!(
            (
                v[1].call_state.as_str(),
                v[1].call_huddle,
                v[1].call_seconds
            ),
            ("ended", true, 134)
        );
        assert_eq!(
            (v[2].call_state.as_str(), v[2].call_huddle, v[2].call_active),
            ("started", false, true)
        );
    }

    #[test]
    fn edit_body_keeps_teams_properties() {
        let original = serde_json::json!({
            "id": "1794037612096", "conversationid": "19:x@thread.v2", "imdisplayname": "OST Test 1",
            "clientmessageid": "757156935902784764",
            "content": "<p>old</p>",
            "properties": {"importance": "high", "files": "[]", "mentions": "[]", "cards": "[]", "links": "[]",
                           "qtdMsgs": [{"messageId": 1}], "edittime": 1}
        });
        let q = Quote {
            message_id: "1794032815852".into(),
            sender_mri: "8:orgid:r".into(),
            sender_name: "R".into(),
            preview: "hi".into(),
        };
        let b = edit_body(&original, "<p>new <b>bold</b></p>", Some(&q), 42);
        assert_eq!(b["clientmessageid"], "757156935902784764");
        assert_eq!(b["properties"]["importance"], "high");
        assert_eq!(b["properties"]["edittime"], 42);
        assert!(
            b["content"]
                .as_str()
                .unwrap()
                .starts_with("<blockquote itemscope")
        );
        assert!(
            b["content"]
                .as_str()
                .unwrap()
                .ends_with("<p>new <b>bold</b></p>")
        );
        assert!(
            b["properties"]["qtdMsgs"]
                .as_str()
                .unwrap()
                .contains("1794032815852")
        );
        let b = edit_body(&original, "<p>new</p>", None, 42);
        assert!(b["properties"].get("qtdMsgs").is_none());
        assert_eq!(b["content"], "<p>new</p>");
    }

    #[test]
    fn edit_extras_as_teams_edit_box() {
        // Shaped as Teams' edit PUTs captured on winpc 2026-11-23 (OST TEST
        // 95 in ost-test1's own chat): delivery option, a file added then
        // taken out, a Loop component.
        let kept =
            serde_json::json!({"objectUrl": "https://x/Documents/a.txt", "fileName": "a.txt"});
        let gone = serde_json::json!({"fileInfo": {"fileUrl": "https://x/Documents/b.loop"}, "fileName": "b.loop"});
        let original = serde_json::json!({
            "id": "1", "conversationid": "48:notes", "content": "<p>OST TEST 95 from the TUI</p>",
            "properties": {"importance": "", "files": serde_json::to_string(&vec![kept.clone(), gone]).unwrap(), "cards": "[]"}
        });
        let mut b = edit_body(&original, "<p>OST TEST 95 from the TUI</p>", None, 7);
        let added = serde_json::json!({"objectUrl": "https://x/Documents/c.docx"});
        apply_edit_extras(
            &mut b,
            &original,
            &EditExtras {
                importance: Some("high".into()),
                removed_files: vec!["https://x/Documents/b.loop".into()],
                added_files: vec![added.clone()],
                loop_component: Some(super::super::outbox::LoopEmbed {
                    component_url: "https://x/:fl:/p/l".into(),
                    card_client_id: "54be7bb7".into(),
                }),
                ..Default::default()
            },
        );
        assert_eq!(b["properties"]["importance"], "high");
        let files: Vec<serde_json::Value> =
            serde_json::from_str(b["properties"]["files"].as_str().unwrap()).unwrap();
        assert_eq!(files, vec![kept.clone(), added]);
        // A channel file names its decoded path (Teams' record); the edit
        // box removes it by the encoded address parse_files gives it.
        let channel_file = serde_json::json!({"objectUrl": "https://x/sites/T/Shared Documents/C/n#1.txt", "fileName": "n#1.txt"});
        let in_channel = serde_json::json!({
            "id": "2", "content": "<p>x</p>",
            "properties": {"importance": "", "files": serde_json::to_string(&vec![kept.clone(), channel_file]).unwrap(), "cards": "[]"}
        });
        let mut c = edit_body(&in_channel, "<p>x</p>", None, 7);
        apply_edit_extras(
            &mut c,
            &in_channel,
            &EditExtras {
                removed_files: vec!["https://x/sites/T/Shared%20Documents/C/n%231.txt".into()],
                ..Default::default()
            },
        );
        let left: Vec<serde_json::Value> =
            serde_json::from_str(c["properties"]["files"].as_str().unwrap()).unwrap();
        assert_eq!(left, vec![kept]);
        assert_eq!(
            b["content"],
            "<p>OST TEST 95 from the TUI</p> \n        <span itemtype=\"http://schema.skype.com/FluidEmbedCard\" itemid=\"54be7bb7\"></span>"
        );
        let cards: serde_json::Value =
            serde_json::from_str(b["properties"]["cards"].as_str().unwrap()).unwrap();
        assert_eq!(cards[0]["content"]["sourceType"], "Compose");
        assert_eq!(b["amsreferences"], serde_json::json!([]));
        assert_eq!(b["crossPostChannels"], serde_json::json!([]));
        assert!(b.get("postType").is_none());
        // Nothing chosen: the message's own option and files stay; its Loop
        // keeps its span.
        let with_loop = serde_json::json!({
            "content": "<p>x</p> \n        <span itemtype=\"http://schema.skype.com/FluidEmbedCard\" itemid=\"c1\"></span>",
            "properties": {"importance": "high", "files": "[]", "cards": serde_json::json!([{"cardClientId": "c1", "contentType": "application/vnd.microsoft.card.fluidEmbedCard"}]).to_string()}
        });
        let mut b = edit_body(&with_loop, "<p>y</p>", None, 7);
        apply_edit_extras(&mut b, &with_loop, &EditExtras::default());
        assert_eq!(b["properties"]["importance"], "high");
        assert_eq!(b["properties"]["files"], "[]");
        assert!(
            b["content"]
                .as_str()
                .unwrap()
                .starts_with("<p>y</p> \n        <span")
                && b["content"].as_str().unwrap().contains("itemid=\"c1\"")
        );
    }

    #[test]
    fn edit_keeps_or_drops_clips_and_loops_as_teams() {
        // "OST TEST 263 edit tools" (ost-test1's own chat, 2026-11-24): a
        // clip over the text and a Loop component; Teams' PUTs after taking
        // out the clip, then the Loop component.
        let video = "<video src=\"https://us-api.asm.skype.com/v1/objects/0-wus-d10-abc/views/video\" cardId=\"3fa8\" itemscope itemtype=\"http://schema.skype.com/AMSVideo\" data-duration=\"PT3S\" width=\"1280\" height=\"720\">Video-Clip</video>";
        let span = super::super::outbox::loop_embed_span("a2e1");
        let card = serde_json::json!([{"appId": "FluidEmbedCard", "cardClientId": "a2e1", "contentType": "application/vnd.microsoft.card.fluidEmbedCard",
                                       "content": {"componentUrl": "https://x/:fl:/p/l?nav=1", "sourceType": "Compose"}}]);
        let original = serde_json::json!({
            "id": "1795469892557", "conversationid": "48:notes",
            "content": format!("<p>&nbsp;</p>{video}<p>OST TEST 263 edit tools</p>{span}"),
            "amsreferences": ["0-wus-d10-abc"],
            "properties": {"importance": "", "files": "[]", "cards": card.to_string()}
        });
        assert_eq!(
            ams_video_elements(original["content"].as_str().unwrap()),
            vec![(video.to_string(), "0-wus-d10-abc".to_string())]
        );
        // Nothing taken out: clip and Loop stay where they were.
        let mut b = edit_body(&original, "<p>OST TEST 263 edit tools</p>", None, 1);
        apply_edit_extras(&mut b, &original, &EditExtras::default());
        assert_eq!(
            b["content"],
            format!("<p>&nbsp;</p>{video}<p>OST TEST 263 edit tools</p>{span}")
        );
        assert_eq!(b["amsreferences"], serde_json::json!(["0-wus-d10-abc"]));
        // The clip taken out: its empty paragraph stays.
        let mut b = edit_body(&original, "<p>OST TEST 263 edit tools</p>", None, 1);
        apply_edit_extras(
            &mut b,
            &original,
            &EditExtras {
                removed_clips: vec!["0-wus-d10-abc".into()],
                ..Default::default()
            },
        );
        assert_eq!(
            b["content"],
            format!("<p>&nbsp;</p><p>OST TEST 263 edit tools</p>{span}")
        );
        assert_eq!(b["amsreferences"], serde_json::json!([]));
        assert_eq!(b["properties"]["cards"], card.to_string());
        // Both taken out.
        let mut b = edit_body(&original, "<p>OST TEST 263 edit tools</p>", None, 1);
        apply_edit_extras(
            &mut b,
            &original,
            &EditExtras {
                removed_clips: vec!["0-wus-d10-abc".into()],
                removed_loops: vec!["https://x/:fl:/p/l?nav=1".into()],
                ..Default::default()
            },
        );
        assert_eq!(b["content"], "<p>&nbsp;</p><p>OST TEST 263 edit tools</p>");
        assert_eq!(b["properties"]["cards"], "[]");
    }

    #[test]
    fn post_edit_as_teams_post_composer() {
        // "OST TEST 265 plain post" (OST test channel, 2026-11-24): Change
        // permissions to You and moderators, saved with Post.
        let original = serde_json::json!({
            "id": "1795481657152", "conversationid": "19:782662e702f14fa7b33f95096b357dd8@thread.tacv2",
            "from": "https://x/v1/users/ME/contacts/8:orgid:me", "composetime": "2026-11-24T00:54:17.152Z",
            "originalarrivaltime": "2026-11-24T00:54:17.152Z", "content": "<p>Plain post for the edit test.</p>",
            "properties": {"importance": "", "subject": "OST TEST 265 plain post", "title": "", "files": "[]", "cards": "[]"}
        });
        let mut b = edit_body(
            &original,
            "<p>Plain post for the edit test.</p>",
            None,
            1795481734982,
        );
        assert_eq!(b["properties"]["subject"], "OST TEST 265 plain post");
        apply_edit_extras(
            &mut b,
            &original,
            &EditExtras {
                subject: Some("OST TEST 265 plain post (edited)".into()),
                reply_permission: Some("AuthorAndOwners".into()),
                post: true,
                ..Default::default()
            },
        );
        assert_eq!(
            b["properties"]["subject"],
            "OST TEST 265 plain post (edited)"
        );
        assert_eq!(b["properties"]["replyPermission"], "AuthorAndOwners");
        assert_eq!(b["properties"]["policyViolation"], serde_json::Value::Null);
        assert_eq!(b["postType"], "Standard");
        assert_eq!(b["crossPostChannels"], serde_json::json!([]));
        // Its cross-post form (the message in Teams' crosspost calls).
        let m = cross_post_message(&b, &original);
        assert_eq!(
            m["conversationLink"],
            "conversation/19:782662e702f14fa7b33f95096b357dd8@thread.tacv2;messageid=1795481657152"
        );
        assert_eq!(m["version"], "1795481734982");
        assert_eq!(m["fromUserId"], "8:orgid:me");
        assert!(m.get("crossPostChannels").is_none());
        // A cross-posted post keeps its cross-post and permission.
        let mut crossed = original.clone();
        crossed["properties"]["crossPostId"] = "3ab611bfee5f4f9e8d127c572640c7a7".into();
        crossed["properties"]["replyPermission"] = "AuthorAndOwners".into();
        let b = edit_body(&crossed, "<p>x</p>", None, 2);
        assert_eq!(
            b["properties"]["crossPostId"],
            "3ab611bfee5f4f9e8d127c572640c7a7"
        );
        assert_eq!(b["properties"]["replyPermission"], "AuthorAndOwners");
    }

    #[test]
    fn reactions_group_skin_tones_and_order() {
        let e = serde_json::json!([
            {"key": "heart", "users": [{"mri": "a", "time": 1}]},
            {"key": "yes-tone2", "users": [{"mri": "me", "time": 5}]},
            {"key": "like", "users": [{"mri": "b", "time": 9}, {"mri": "c", "time": 3}]},
            {"key": "fire", "users": []}
        ]);
        let r = reactions_of(&e, "me");
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].key, "yes");
        assert_eq!(r[0].emoji, "👍");
        assert!(r[0].mine);
        assert_eq!(r[0].my_key, "yes-tone2");
        assert_eq!(r[0].count, 3);
        assert_eq!(r[0].variants, vec!["yes-tone2", "yes"]);
        assert_eq!(r[0].kinds, 2);
        let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            shown_variants(
                &v(&["yes", "yes-tone1", "yes-tone3", "yes-tone4"]),
                "yes-tone4"
            ),
            v(&["yes-tone1", "yes-tone3", "yes-tone4"])
        );
        assert_eq!(
            shown_variants(&v(&["yes", "yes-tone1", "yes-tone3", "yes-tone4"]), "yes"),
            v(&["yes", "yes-tone1", "yes-tone3"])
        );
        let order: Vec<_> = r[0].users.iter().map(|u| u.mri.as_str()).collect();
        assert_eq!(order, vec!["b", "me", "c"]);
        assert_eq!(r[1].key, "heart");
        let e = serde_json::json!([
            {"key": "heart", "users": [{"mri": "me", "time": 9}]},
            {"key": "fire", "users": [{"mri": "me", "time": 2}]},
            {"key": "cry", "users": [{"mri": "a", "time": 1}, {"mri": "b", "time": 1}]}
        ]);
        let keys: Vec<_> = reactions_of(&e, "me").into_iter().map(|r| r.key).collect();
        assert_eq!(keys, vec!["fire", "heart", "cry"]);
        assert_eq!(common_key("like-tone5"), "like");
        assert_eq!(common_key("handsinair-tone"), "handsinair-tone");
    }

    #[test]
    fn quotes_round_trip_as_teams_writes_them() {
        let wire = "<blockquote itemscope itemtype=\"http://schema.skype.com/Reply\" itemid=\"1794032815852\"><strong itemprop=\"mri\" itemid=\"8:orgid:5050\">Randy Northrup</strong><span itemprop=\"time\" itemid=\"1794032815852\"></span><p itemprop=\"preview\">OST test 43: typing clears on send</p></blockquote>\n<p>OST test 47: quoted reply</p>";
        let (q, rest) = split_quote(wire);
        let q = q.unwrap();
        assert_eq!(q.message_id, "1794032815852");
        assert_eq!(q.sender_mri, "8:orgid:5050");
        assert_eq!(q.sender_name, "Randy Northrup");
        assert_eq!(q.preview, "OST test 43: typing clears on send");
        assert_eq!(rest, "<p>OST test 47: quoted reply</p>");
        // The client sends no newline after the card; the service adds one.
        assert_eq!(format!("{}\n{}", quote_html(&q), rest), wire);
        let qtd: serde_json::Value = serde_json::from_str(&quoted_messages_property(&q)).unwrap();
        assert_eq!(qtd[0]["time"], 1794032815852i64);
        assert_eq!(split_quote("<p>hi</p>").0, None);
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    /// A card nests no deeper than MAX_CARD_JSON_DEPTH: what is deeper is
    /// emptied, what is shallower kept (Q25 preview #29).
    #[test]
    fn card_nesting_is_bounded() {
        let mut deep = serde_json::json!({"type": "TextBlock", "text": "bottom"});
        for _ in 0..60 {
            deep = serde_json::json!({"type": "Container", "items": [deep]});
        }
        let swift = serde_json::json!({"attachments": [
            {"contentType": "application/vnd.microsoft.card.adaptive",
             "content": {"type": "AdaptiveCard", "body": [deep.clone()]}}
        ]});
        let (cards, _, _) = swift_cards(&swift);
        fn depth(v: &serde_json::Value) -> usize {
            match v {
                serde_json::Value::Array(a) => 1 + a.iter().map(depth).max().unwrap_or(0),
                serde_json::Value::Object(o) => 1 + o.values().map(depth).max().unwrap_or(0),
                _ => 0,
            }
        }
        assert!(depth(&cards[0].content) <= MAX_CARD_JSON_DEPTH + 1);
        assert!(!cards[0].content.to_string().contains("bottom"));
        // An ordinary card is unchanged.
        let card = serde_json::json!({"type": "AdaptiveCard", "body": [
            {"type": "ColumnSet", "columns": [{"type": "Column", "items": [{"type": "TextBlock", "text": "hi"}]}]}
        ]});
        assert_eq!(bounded_card(card.clone()), card);
    }

    #[test]
    fn channel_agent_is_named_after_its_app() {
        // The Channel Agent's welcome in "OST TEST 206 agent F2" (2026-11-21):
        // Teams shows "OST TEST channel Agent" with its "AI agent" tag.
        let m = serde_json::json!({"id": "1795280517037", "messagetype": "RichText/Html", "content": "<p>Hi, I'm your Channel Agent</p>",
            "from": "https://x/v1/users/ME/contacts/28:3cf96df7-3ecf-460a-a065-d1ca251969e4", "imdisplayname": "Project-Agent-Prod",
            "originalarrivaltime": "2026-11-21T17:01:57.0370000Z",
            "properties": {"botPoweredByAI": true, "fromAppMetadata": {"id": "0dfe1f3c-38f8-4dc6-bcae-a1275ca828b6", "name": "OST TEST channel Agent"}}});
        let v = super::view_of(&m, "8:orgid:me", "Me").unwrap();
        assert_eq!(v.sender, "OST TEST channel Agent");
        assert!(v.ai_agent);
        assert_eq!(v.sender_app, "0dfe1f3c-38f8-4dc6-bcae-a1275ca828b6");
        // Its welcome's "@agent" (captured 2026-11-21, shortened).
        let sa = serde_json::json!({"actions": [{"title": "@agent", "type": "Action.Compose", "value": {"type": "Teams.chatMessage", "data": {
            "body": {"content": "<at id=\"0\">OST TEST channel Agent</at>"},
            "mentions": [{"id": 0, "mentionText": "OST TEST channel Agent", "mentioned": {"user": {"appId": "87daf61a", "displayName": "OST TEST channel Agent", "id": "28:3cf96df7"}}}]}}},
            {"title": "x", "type": "imBack", "value": "x"}]});
        let a = super::suggested_actions(Some(&sa));
        assert_eq!(a.len(), 2);
        assert_eq!(
            (a[0]["title"].as_str(), a[0]["mentions"][0]["mri"].as_str()),
            (Some("@agent"), Some("28:3cf96df7"))
        );
        assert_eq!(
            a[1],
            serde_json::json!({"title": "x", "kind": "imBack", "text": "x"})
        );
        // Teams' other kinds: an Action.Submit invoke (its name and value,
        // or the default name and the whole value), an http(s) openUrl, an
        // ODSL statement; three at most; a bad title drops them all.
        let more = serde_json::json!({"actions": [
            {"title": "Approve", "type": "Action.Submit", "value": {"name": "task/approve", "value": {"id": 1}}},
            {"title": "Open", "type": "openUrl", "value": "ftp://x"},
            {"title": "Docs", "type": "OPENURL", "value": "https://learn.microsoft.com"},
            {"title": "Send", "type": "action.submit", "value": {"k": "v"}},
            {"title": "Fourth", "type": "imBack", "value": "4"}]});
        let a = super::suggested_actions(Some(&more));
        assert_eq!(
            a,
            vec![
                serde_json::json!({"title": "Approve", "kind": "invoke", "name": "task/approve", "value": "{\"id\":1}"}),
                serde_json::json!({"title": "Docs", "kind": "openUrl", "url": "https://learn.microsoft.com"}),
                serde_json::json!({"title": "Send", "kind": "invoke", "name": "suggestedActions/submit", "value": "{\"k\":\"v\"}"}),
            ]
        );
        let odsl = serde_json::json!({"actions": [{"title": "Report", "type": "Action.ODSL", "value": {"actions": {}}}]});
        assert_eq!(super::suggested_actions(Some(&odsl))[0]["kind"], "odsl");
        // A compose action's mention whose id or app id isn't one (it would
        // go into the compose box's link markup) isn't offered (Q25).
        for (id, app) in [
            ("28:x\" onmouseover=\"y", "87daf61a"),
            ("28:x><img src=https://e/p>", "87daf61a"),
            ("28:3cf96df7", "87daf61a\"><img"),
            ("nokind", ""),
        ] {
            let bad = serde_json::json!({"actions": [{"title": "@agent", "type": "Action.Compose", "value": {"type": "Teams.chatMessage", "data": {
                "body": {"content": "<at id=\"0\">Agent</at>"},
                "mentions": [{"id": 0, "mentionText": "Agent", "mentioned": {"user": {"appId": app, "id": id}}}]}}}]});
            assert!(
                super::suggested_actions(Some(&bad))
                    .iter()
                    .all(|a| a["kind"] != "compose"),
                "{id} {app}"
            );
        }
        for good in [
            "8:orgid:0a1b2c3d-0000-4000-8000-00000000000a",
            "28:3cf96df7",
            "8:live:.cid.12ab",
        ] {
            assert!(super::compose_mention_id_ok(good), "{good}");
        }
        // Its statements, the bookkeeping ones left out.
        let st = super::odsl_statements(
            r#"{"actions":{"odsl":{"statements":[{"name":"orchestratorMetadata","arguments":[]},{"name":"tasks","arguments":[{"name":"group","value":"g1"}]},{"name":"statusReportConfiguration","arguments":{"a":{"name":"x","value":1}}}]}}}"#,
        );
        let names: Vec<(serde_json::Value, serde_json::Value)> = st
            .iter()
            .map(|s| (s["name"].clone(), s["group"].clone()))
            .collect();
        assert_eq!(
            names,
            vec![
                (serde_json::json!("tasks"), serde_json::json!("g1")),
                (
                    serde_json::json!("statusReportConfiguration"),
                    serde_json::Value::Null
                )
            ]
        );
        // "tasks" is a command OST draws (an empty task list here).
        assert_eq!(st[0]["command"]["kind"], "tasks");
        assert!(st[1]["command"].is_null());
        assert!(super::odsl_statements("not json").is_empty());
        // A Channel Agent's reasoning (captured in "OST TEST 206 agent I",
        // 2026-11-22; trimmed): its steps' chain of thought, the service's
        // header text.
        let iterations = serde_json::json!([
            {"iterationNumber": 0, "responseDurationMs": 142.8, "intentResponse": {"intent": "GetContext", "chainOfThought": {"title": "Gathering info", "substeps": null}}},
            {"iterationNumber": 3, "responseDurationMs": 3585.1, "intentResponse": {"intent": "create_loop", "intentType": null, "chainOfThought": {"title": "Creating Loop page", "substeps": [{"title": "Channel is brand new"}]}}}
        ]).to_string();
        let value = serde_json::json!({"actions": {"odsl": {"statements": [{"name": "reasoning", "arguments": [
            {"name": "duration", "value": 69447.39},
            {"name": "iterations", "value": iterations},
            {"name": "localizedStrings", "value": [[{"REASONING_HEADER": {"value": "Reasoned for 1 minute 9 seconds", "isLocalized": true}, "REASONING_ACTIVE_STATE": {"value": "Reasoning", "isLocalized": true}}]]}
        ]}]}}}).to_string();
        let r = &super::odsl_statements(&value)[0]["reasoning"];
        assert_eq!(r["duration"], 69447.39);
        assert_eq!(r["active"], false);
        assert_eq!(
            r["strings"]["REASONING_HEADER"],
            "Reasoned for 1 minute 9 seconds"
        );
        assert_eq!(
            r["steps"],
            serde_json::json!([
                {"title": "Gathering info", "active": false, "substeps": []},
                {"title": "Creating Loop page", "active": false, "substeps": [{"title": "Channel is brand new", "link": null}]}
            ])
        );
        assert_eq!(
            r["iterations"][1],
            serde_json::json!({"number": 3, "seconds": 3, "intents": "create_loop (Unknown)", "active": false})
        );
        // No iterations and no goals: nothing.
        assert!(
            super::odsl_statements(
                r#"{"actions":{"odsl":{"statements":[{"name":"reasoning","arguments":[]}]}}}"#
            )[0]["reasoning"]
                .is_null()
        );
        // paMetrics carries no statements: nothing to draw.
        assert!(super::odsl_statements(r#"{"tca":{"alDurationMs":1}}"#).is_empty());
        assert_eq!(
            super::odsl_statements(
                "{&quot;actions&quot;:{&quot;odsl&quot;:{&quot;statements&quot;:[{&quot;name&quot;:&quot;reasoning&quot;}]}}}"
            )[0]["name"],
            "reasoning"
        );
        let bad = serde_json::json!({"actions": [{"title": "ok", "type": "imBack", "value": "a"}, {"title": 1, "type": "imBack", "value": "b"}]});
        assert!(super::suggested_actions(Some(&bad)).is_empty());
        // botMetadata is a JSON string; its botTelemetryMessageType names
        // the bot message's kind (the Facilitator's see-more rule).
        let meta = serde_json::json!(
            "{\"replyToId\":\"1\",\"botTelemetryMessageType\":\"QuestionsSummarization\"}"
        );
        assert_eq!(super::bot_kind_of(Some(&meta)), "QuestionsSummarization");
        assert_eq!(super::bot_kind_of(Some(&serde_json::json!("not json"))), "");
        assert_eq!(super::bot_kind_of(None), "");
        // Its AddCustomApp ("OST TEST 206 agent G", 2026-11-21): the agent's
        // app instance as the target.
        let add = serde_json::json!({"id": "1795280500000", "messagetype": "ThreadActivity/AddCustomApp",
            "content": "<AddCustomApp><eventtime>1</eventtime><initiator>8:orgid:me</initiator><target>0dfe1f3c-38f8-4dc6-bcae-a1275ca828b6</target><DeprecatedTargetName></DeprecatedTargetName><targetName>OST TEST channel Agent</targetName><initiatorType>User</initiatorType></AddCustomApp>",
            "from": "https://x/contacts/19:c@thread.tacv2", "originalarrivaltime": "2026-11-21T17:01:40Z", "properties": {}});
        let mut out = vec![super::view_of(&add, "8:orgid:me", "Me").unwrap(), v];
        super::mark_agent_adds(&mut out);
        let e = out[0].event.as_ref().unwrap();
        assert_eq!(e.kind, "AgentAdded");
        assert_eq!(
            super::event_text(e, &|_: &str| String::new(), false),
            "OST TEST channel Agent has been added to the channel."
        );
        let plain = serde_json::json!({"id": "2", "messagetype": "RichText/Html", "content": "<p>x</p>", "from": "https://x/contacts/28:bot", "imdisplayname": "Workflows", "properties": {}});
        let v = super::view_of(&plain, "8:orgid:me", "Me").unwrap();
        assert_eq!((v.sender.as_str(), v.ai_agent), ("Workflows", false));
    }

    #[test]
    fn polls_cards_name_who_sent_them() {
        // OST TEST 126: the Polls bot's card, sent for OST Test 1.
        let v = serde_json::json!([{ "displayName": "OST Test 1", "itemid": 0, "mentionType": "person", "mri": "8:orgid:4287e791" }]);
        assert_eq!(super::on_behalf_of_name(Some(&v)), "OST Test 1");
        assert_eq!(super::on_behalf_of_mri(Some(&v)), "8:orgid:4287e791");
        assert_eq!(
            super::on_behalf_of_name(Some(&serde_json::json!(v.to_string()))),
            "OST Test 1"
        );
        assert_eq!(super::on_behalf_of_name(None), "");
    }

    #[test]
    fn conversation_facts_read_clear_time_and_layout() {
        let v = serde_json::json!({"properties": {"clearHistoryTime": "1794433826361"}, "threadProperties": {"chatModalityType": "Conversational"}});
        let f = super::ConversationFacts::from_reply(&v);
        assert_eq!(f.cleared_ms, Some(1794433826361));
        assert_eq!(f.modality.as_deref(), Some("Conversational"));
        assert_eq!(
            super::ConversationFacts::from_reply(&serde_json::json!({})),
            super::ConversationFacts::default()
        );
    }

    #[test]
    fn editor_html_becomes_teams_html() {
        let qt = r#"<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.0//EN"><html><head><meta name="qrichtext" content="1" /><style type="text/css">p, li { white-space: pre-wrap; }</style></head><body style=" font-family:'Selawik'; font-size:14px;">
<p style=" margin-top:0px;">Hello <span style=" font-weight:700;">bold</span> and <span style=" font-style:italic; text-decoration: underline;">both</span> &lt;tag&gt;</p>
<ul style="margin-top: 0px;"><li style=" margin-top:0px;">one</li></ul>
<p><a href="https://example.com/x"><span style=" text-decoration: underline; color:#5b5fc7;">link</span></a> <a href="javascript:alert(1)">bad</a><script>evil()</script></p></body></html>"#;
        let h = super::teams_html_from_editor(qt);
        assert_eq!(
            h,
            "<p>Hello <b>bold</b> and <i><u>both</u></i> &lt;tag&gt;</p><ul><li>one</li></ul><p><a href=\"https://example.com/x\" rel=\"noreferrer noopener\" target=\"_blank\" title=\"https://example.com/x\"><u>link</u></a> <a>bad</a>evil()</p>"
        );
        assert!(super::editor_has_formatting(qt));
        let plain = r#"<html><body><p>just text</p></body></html>"#;
        assert!(!super::editor_has_formatting(plain));
    }

    #[test]
    fn favorites_come_in_teams_order() {
        let json = r#"{"favorites":"{\"19:b@unq.gbl.spaces\":2,\"48:notes\":1}","locale":"en-us"}"#;
        assert_eq!(
            super::favorites_from_properties(json),
            ["48:notes", "19:b@unq.gbl.spaces"]
        );
        assert!(super::favorites_from_properties(r#"{"locale":"en-us"}"#).is_empty());
        assert!(super::favorites_from_properties("nope").is_empty());
    }

    #[test]
    fn mark_as_unread_moves_the_read_position_back() {
        use super::read_position;
        assert_eq!(read_position(Some("200;1000;x"), None), Some(200));
        // Marked unread after the last read: the bookmark wins.
        assert_eq!(
            read_position(Some("200;1000;x"), Some("149;2000;y")),
            Some(149)
        );
        // Read again since: the horizon wins.
        assert_eq!(
            read_position(Some("300;3000;x"), Some("149;2000;y")),
            Some(300)
        );
    }

    #[test]
    fn a_chat_opens_with_the_read_position_this_run_knew_if_earlier() {
        // (TASK-0770: Teams keeps its own horizon, so another device reading
        // the chat after this run last knew it doesn't take the line away.)
        assert_eq!(
            super::opening_read_position(Some(300), Some(200)),
            Some(200)
        );
        assert_eq!(
            super::opening_read_position(Some(200), Some(300)),
            Some(200)
        );
        assert_eq!(super::opening_read_position(Some(200), None), Some(200));
        assert_eq!(super::opening_read_position(None, Some(200)), Some(200));
        assert_eq!(super::opening_read_position(None, None), None);
        // What this run knows only moves forward (the list's loads, our reads).
        super::remember_read_position("19:known-read-test@thread.v2", 500);
        super::remember_read_position("19:known-read-test@thread.v2", 400);
        assert_eq!(
            super::known_read_position("19:known-read-test@thread.v2"),
            Some(500)
        );
        super::remember_read_position("19:known-read-test@thread.v2", 600);
        assert_eq!(
            super::known_read_position("19:known-read-test@thread.v2"),
            Some(600)
        );
        assert_eq!(
            super::known_read_position("19:never-listed@thread.v2"),
            None
        );
        // Your own Mark as unread moves it back (its bookmark).
        super::bookmark_read_position("19:known-read-test@thread.v2", 450);
        assert_eq!(
            super::known_read_position("19:known-read-test@thread.v2"),
            Some(450)
        );
    }

    #[test]
    fn first_unread_is_the_first_message_from_others_after_the_horizon() {
        let mk = |id: &str, mine: bool| super::MessageView {
            id: id.into(),
            client_message_id: String::new(),
            kind: "message".into(),
            sender: String::new(),
            sender_mri: String::new(),
            time: String::new(),
            mine,
            html: String::new(),
            text: String::new(),
            edited: false,
            deleted: false,
            reactions: vec![],
            images: vec![],
            call_state: String::new(),
            call_seconds: 0,
            seen: false,
            first_unread: false,
            files: vec![],
            root_id: String::new(),
            mentions_me: false,
            event: None,
            ..Default::default()
        };
        let mut t = vec![
            mk("100", false),
            mk("200", true),
            mk("300", false),
            mk("400", false),
        ];
        super::mark_first_unread(&mut t, Some(150));
        assert_eq!(
            t.iter().map(|m| m.first_unread).collect::<Vec<_>>(),
            [false, false, true, false]
        );
        super::mark_first_unread(&mut t, Some(400));
        assert!(t.iter().all(|m| !m.first_unread));
        super::mark_first_unread(&mut t, None);
        assert!(t.iter().all(|m| !m.first_unread));
        // A chat never read (horizon 0): no line.
        super::mark_first_unread(&mut t, Some(0));
        assert!(t.iter().all(|m| !m.first_unread));
        // Calls and control messages don't count (Teams' `sn`).
        let mut t = vec![mk("100", false), mk("200", false), mk("300", false)];
        t[1].kind = "call".into();
        t[0].kind = "event".into();
        super::mark_first_unread(&mut t, Some(50));
        assert_eq!(
            t.iter().map(|m| m.first_unread).collect::<Vec<_>>(),
            [false, false, true]
        );
    }

    #[test]
    fn deleted_by_admin_reads_teams_properties() {
        use super::deleted_by_admin;
        use serde_json::json;
        assert!(deleted_by_admin(&json!({"adminDelete": true})));
        assert!(deleted_by_admin(&json!({"adminDelete": "true"})));
        assert!(!deleted_by_admin(&json!({"adminDelete": "false"})));
        assert!(!deleted_by_admin(&json!({"deletetime": "1"})));
        assert!(deleted_by_admin(&json!({
            "hardDeleteReason": "DataSpillageDeleteMessage", "hardDeleteTime": "1733700000000"
        })));
        // Retention deletes aren't an admin's.
        assert!(!deleted_by_admin(&json!({
            "hardDeleteReason": "RetentionDeleteMessage", "hardDeleteTime": "1733700000000"
        })));
    }

    #[test]
    fn edit_is_left_off_voice_loop_and_deeplink_messages() {
        let plain = serde_json::json!({"messagetype": "RichText/Html", "content": "<p>hi</p>"});
        assert!(!edit_excluded(&plain));
        let voice = serde_json::json!({"messagetype": "RichText/Media_AudioMsg", "content": ""});
        assert!(edit_excluded(&voice));
        let looped = serde_json::json!({"messagetype": "RichText/Html",
            "content": "<span itemtype=\"http://schema.skype.com/FluidEmbedCard\" itemid=\"1\"></span>"});
        assert!(edit_excluded(&looped));
        let links = serde_json::json!({"messagetype": "RichText/Html", "content": "<p>x</p>",
            "properties": {"deeplinks": "[{\"url\":\"https://teams.microsoft.com/l/x\"}]"}});
        assert!(edit_excluded(&links));
        let none = serde_json::json!({"messagetype": "RichText/Html", "content": "<p>x</p>",
            "properties": {"deeplinks": "[]"}});
        assert!(!edit_excluded(&none));
    }

    #[test]
    fn a_busy_message_counts_its_reactions_from_the_annotations_summary() {
        let e = serde_json::json!([
            {"key": "heart", "users": [{"mri": "8:orgid:a", "time": 1}]},
            {"key": "laugh", "users": [{"mri": "8:orgid:b", "time": 2}]}
        ]);
        let summary = serde_json::json!({"heart": 150, "laugh": 1});
        let pills = reactions_counted(&e, Some(&summary), "me");
        let count = |k: &str| pills.iter().find(|p| p.key == k).unwrap().count;
        assert_eq!((count("heart"), count("laugh")), (150, 1));
        // Toggling yours keeps the unlisted 149.
        let after = with_my_reaction(&pills, "heart", true, "me", 3);
        assert_eq!(after.iter().find(|p| p.key == "heart").unwrap().count, 151);
        // No summary: the listed users.
        assert_eq!(reactions_counted(&e, None, "me")[0].count, 1);
        // Only you listed of 150: taking yours off leaves the other 149.
        let mine = serde_json::json!([{"key": "heart", "users": [{"mri": "me", "time": 1}]}]);
        let busy = reactions_counted(&mine, Some(&serde_json::json!({"heart": 150})), "me");
        let off = with_my_reaction(&busy, "heart", false, "me", 2);
        let heart = off.iter().find(|p| p.key == "heart").unwrap();
        assert_eq!((heart.count, heart.mine), (149, false));
    }

    #[test]
    fn my_reaction_shows_at_once_and_comes_off_again() {
        use super::{reactions_of, with_my_reaction};
        let me = "8:orgid:me";
        let pills = reactions_of(
            &serde_json::json!([{"key": "heart", "users": [{"mri": "8:orgid:a", "time": 5}]}]),
            me,
        );
        // Adding a like: a new pill, ours first.
        let on = with_my_reaction(&pills, "yes", true, me, 9);
        assert_eq!(on.len(), 2);
        assert_eq!(
            (on[0].key.as_str(), on[0].mine, on[0].count),
            ("yes", true, 1)
        );
        // Adding a heart too: the heart's count goes up.
        let two = with_my_reaction(&on, "heart", true, me, 10);
        let heart = two.iter().find(|p| p.key == "heart").unwrap();
        assert_eq!((heart.count, heart.mine), (2, true));
        // Another skin tone replaces ours on the same emoticon.
        let tone = with_my_reaction(&two, "yes-tone2", true, me, 11);
        let like = tone.iter().find(|p| p.key == "yes").unwrap();
        assert_eq!((like.count, like.my_key.as_str()), (1, "yes-tone2"));
        // Taking it off removes the pill when nobody else has it.
        let off = with_my_reaction(&tone, "yes-tone2", false, me, 12);
        assert!(off.iter().all(|p| p.key != "yes"));
        let heart = off.iter().find(|p| p.key == "heart").unwrap();
        assert_eq!(heart.count, 2);
    }

    #[test]
    fn seen_follows_teams_rule() {
        use super::{SeenRule, horizon_arrival, peer_horizon};
        let ids = |l: &[&str]| l.iter().map(|m| format!("8:orgid:{m}")).collect::<Vec<_>>();
        // 1:1: the other member's horizon.
        let one = r#"{"consumptionhorizons":[
            {"id":"8:orgid:me","consumptionhorizon":"900;1;a","messageVisibilityTime":10},
            {"id":"8:orgid:peer","consumptionhorizon":"500;1;b","messageVisibilityTime":20}]}"#;
        assert_eq!(
            peer_horizon(one, "8:orgid:me", &ids(&["me", "peer"])),
            Some(SeenRule {
                read_to: 500,
                visible_from: 20
            })
        );
        // Group: the lowest horizon among the others, the latest visibility.
        let group = r#"{"consumptionhorizons":[
            {"id":"8:orgid:me","consumptionhorizon":"900;1;a"},
            {"id":"8:orgid:b","consumptionhorizon":"800;1;b","messageVisibilityTime":100},
            {"id":"8:orgid:c","consumptionhorizon":"300;1;c","messageVisibilityTime":200}]}"#;
        assert_eq!(
            peer_horizon(group, "8:orgid:me", &ids(&["me", "b", "c"])),
            Some(SeenRule {
                read_to: 300,
                visible_from: 200
            })
        );
        // A member who left doesn't count.
        assert_eq!(
            peer_horizon(group, "8:orgid:me", &ids(&["me", "b"])),
            Some(SeenRule {
                read_to: 800,
                visible_from: 100
            })
        );
        // A member with no horizon (read receipts off), as in "Release
        // planning" on 2026-11-30 (3 members, 2 horizons): Teams says Sent,
        // not Seen by everyone.
        let release = r#"{"consumptionhorizons":[
            {"consumptionhorizon":"1795762637521;1796017061018;1795762637495","id":"8:orgid:me","messageVisibilityTime":1795624330010},
            {"consumptionhorizon":"1795762637521;1795796485921;1795762637495","id":"8:orgid:b","messageVisibilityTime":1795624330010}]}"#;
        assert_eq!(
            peer_horizon(release, "8:orgid:me", &ids(&["me", "b", "c"])),
            None
        );
        // A horizon without messageVisibilityTime is skipped (298781 `c`).
        let novis = r#"{"consumptionhorizons":[
            {"id":"8:orgid:b","consumptionhorizon":"800;1;b","messageVisibilityTime":100},
            {"id":"8:orgid:c","consumptionhorizon":"300;1;c"}]}"#;
        assert_eq!(
            peer_horizon(novis, "8:orgid:me", &ids(&["me", "b", "c"])),
            Some(SeenRule {
                read_to: 800,
                visible_from: 100
            })
        );
        // No horizon with a messageVisibilityTime: nothing is Seen.
        let unusable = r#"{"consumptionhorizons":[
            {"id":"8:orgid:b","consumptionhorizon":"800;1;b"},
            {"id":"8:orgid:c","consumptionhorizon":""}]}"#;
        assert_eq!(
            peer_horizon(unusable, "8:orgid:me", &ids(&["me", "b", "c"])),
            None
        );
        // Only me, or more than 20 members: no receipts.
        assert_eq!(
            peer_horizon(
                r#"{"consumptionhorizons":[{"id":"8:orgid:me","consumptionhorizon":"900;1;a"}]}"#,
                "8:orgid:me",
                &ids(&["me"])
            ),
            None
        );
        let big: Vec<String> = (0..21)
            .map(|k| format!(r#"{{"id":"8:orgid:{k}","consumptionhorizon":"1;1;x","messageVisibilityTime":1}}"#))
            .collect();
        let big_ids: Vec<String> = (0..21).map(|k| format!("8:orgid:{k}")).collect();
        assert_eq!(
            peer_horizon(
                &format!(r#"{{"consumptionhorizons":[{}]}}"#, big.join(",")),
                "8:orgid:0",
                &big_ids
            ),
            None
        );
        assert_eq!(
            peer_horizon("nonsense", "8:orgid:me", &ids(&["me", "b"])),
            None
        );
        // A 1:1 chat's members from its id.
        assert_eq!(
            super::one_on_one_members(
                "19:4287e791-1b98-4963-8b94-281c50472683_9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5@unq.gbl.spaces"
            ),
            Some(vec![
                "8:orgid:4287e791-1b98-4963-8b94-281c50472683".to_string(),
                "8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5".to_string()
            ])
        );
        assert_eq!(
            super::one_on_one_members("19:5c155aaf37e04601a3ab020b4c73fa29@thread.v2"),
            None
        );
        // Teams' horizon parsing: three fields, the first two numbers.
        assert_eq!(horizon_arrival("500;1;b"), 500);
        assert_eq!(horizon_arrival("500;1"), 0);
        assert_eq!(horizon_arrival("500;x;b"), 0);
        assert_eq!(horizon_arrival("500;1;"), 0);
    }

    use super::*;

    /// A 1:1 call's recording as Teams posted it (testpc1, 2026-12-12; ids
    /// and links replaced): its card is the recording's, found by the
    /// call id in its Identifiers.
    const ONE_TO_ONE_RECORDING: &str = r#"<URIObject format_version="1.1" type="Video.2/CallRecording.1" url_thumbnail="https://us-prod.asyncgw.teams.microsoft.com/v1/objects/0-ams-doc/views/thumbnail_small" uri="" version="1.0"><RecordingStatus status="Success" code="200" shortChunk="False" isOrgRecording="False"><amsErrorResult /></RecordingStatus><SessionEndReason value="RecordingStopCommand" /><ChunkEndReason value="SessionEnded" /><Title>Call with OST Test 3</Title><a href="https://contoso-my.sharepoint.com/:v:/p/user/rec">Play</a><OriginalName v="Call with OST Test 3-20261212_012218-Meeting Recording.mp4" /><MeetingOrganizerId value="" /><MeetingOrganizerTenantId value="" /><RecordingInitiatorId value="8:orgid:aaaaaaaa-0000-0000-0000-000000000001" isAutoRecording="False" /><CallProcessingId value="eeeeeeee-0000-0000-0000-000000000001" /><ICalUid value="" /><RecordingStorage type="RecordingInitiatorOneDrive" userId="aaaaaaaa-0000-0000-0000-000000000001" /><Identifiers><Id type="callId" value="cccccccc-0000-0000-0000-000000000001" /><Id type="callLegId" value="dddddddd-0000-0000-0000-000000000001" /><Id type="chunkIndex" value="0" /><Id type="AMSDocumentID" value="0-ams-doc" /><Id type="StreamVideoId" value="" /><Id type="OriginatorParticipantId" value="ffffffff-0000-0000-0000-000000000001" /><Id type="destinationListContainsOnlyMTR" value="False" /></Identifiers><RecordingContent contentTypes="Recording+Transcript" timestamp="2026-12-12T09:22:20.8227421Z" duration="0:00:57.6" canVideoExpire="True"><item type="video" uri="" /><item type="amsVideo" uri="https://us-prod.asyncgw.teams.microsoft.com/v1/objects/0-ams-doc/views/video" /><item type="amsTranscript" uri="https://us-prod.asyncgw.teams.microsoft.com/v1/objects/0-ams-doc/views/transcript" /><item type="rosterevents" uri="https://us-prod.asyncgw.teams.microsoft.com/v1/objects/0-ams-doc/views/rosterevents" /><item type="onedriveForBusinessVideo" uri="https://contoso-my.sharepoint.com/:v:/p/user/rec" driveId="b!drive" driveItemId="01ITEM" /></RecordingContent><RequestedExports><ExportResult type="ExportToOnedriveForBusiness" /></RequestedExports></URIObject>"#;

    /// History details' recap (TASK-0630): a 1:1 call's chat has no end of
    /// the call, so the recording names the card and gives its span.
    #[test]
    fn a_one_to_one_calls_recap_is_its_recordings() {
        let raw = vec![
            serde_json::json!({"messagetype": "Text", "content": "hi"}),
            serde_json::json!({"messagetype": "RichText/Media_CallRecording", "content": ONE_TO_ONE_RECORDING}),
        ];
        let now = crate::clock::parse_instant("2026-12-12T09:30:00Z").unwrap();
        let r = recap_of_call(&raw, "cccccccc-0000-0000-0000-000000000001", now).unwrap();
        assert_eq!(r.subject, "Call with OST Test 3");
        // (a 1:1 call's cards name no organizer: Copilot asks as you)
        assert_eq!(
            (r.organizer_id.as_str(), r.organizer_tenant_id.as_str()),
            ("", "")
        );
        assert_eq!(r.start, "2026-12-12T09:22:20Z");
        assert_eq!(r.end, "2026-12-12T09:23:17Z");
        assert!(r.transcript);
        assert_eq!(r.recordings.len(), 1);
        let rec = &r.recordings[0];
        assert_eq!(
            rec.initiator_id,
            "8:orgid:aaaaaaaa-0000-0000-0000-000000000001"
        );
        assert_eq!(rec.duration_seconds, 57);
        assert_eq!(rec.expires_days, Some(120));
        assert_eq!(rec.drive_id, "b!drive");
        assert_eq!(rec.item_id, "01ITEM");
        assert_eq!(
            rec.odb_url,
            "https://contoso-my.sharepoint.com/:v:/p/user/rec"
        );
        assert!(
            rec.thumbnail_url
                .ends_with("/0-ams-doc/views/thumbnail_small")
        );
        // Another call, or none, has no recap here.
        assert!(recap_of_call(&raw, "other", now).is_none());
        assert!(recap_of_call(&raw, "", now).is_none());
    }

    /// A transcript-only call (transcribed, not recorded): its JSON
    /// transcript card (fields as Teams' 963821 reads them; this card is
    /// made up) gives the call its transcript, the transcript's file (the
    /// recap, Copilot's vroom) and its organizer, as is or HTML-quoted.
    #[test]
    fn a_transcript_only_calls_recap_is_its_transcripts_file() {
        let card = r#"{"callId":"cccccccc-0000-0000-0000-000000000009","organizerId":"8:orgid:aaaaaaaa-0000-0000-0000-000000000001","organizerTenantId":"tttttttt-0000-0000-0000-000000000001","driveId":"b!rec","driveItemId":"01REC","transcriptDriveId":"b!t","transcriptDriveItemId":"01T","contentTypes":"Transcript"}"#;
        let now = crate::clock::parse_instant("2026-12-13T09:30:00Z").unwrap();
        for content in [card.to_string(), card.replace('"', "&quot;")] {
            let raw = vec![
                serde_json::json!({"messagetype": "RichText/Media_CallTranscript", "content": content}),
            ];
            let r = recap_of_call(&raw, "cccccccc-0000-0000-0000-000000000009", now).unwrap();
            assert!(r.transcript && r.recordings.is_empty());
            assert_eq!(
                (
                    r.transcript_drive_id.as_str(),
                    r.transcript_item_id.as_str()
                ),
                ("b!t", "01T")
            );
            assert_eq!(r.organizer_id, "aaaaaaaa-0000-0000-0000-000000000001");
            assert_eq!(
                r.organizer_tenant_id,
                "tttttttt-0000-0000-0000-000000000001"
            );
            assert!(is_call_card(
                &raw[0],
                "cccccccc-0000-0000-0000-000000000009"
            ));
            assert!(recap_of_call(&raw, "other", now).is_none());
        }
        // Without the transcript's own ids: the card's drive item.
        let plain = r#"{"callId":"c8","driveId":"b!d","driveItemId":"01D"}"#;
        let raw = vec![
            serde_json::json!({"messagetype": "RichText/Media_CallTranscript", "content": plain}),
        ];
        let r = recap_of_call(&raw, "c8", now).unwrap();
        assert_eq!(
            (
                r.transcript_drive_id.as_str(),
                r.transcript_item_id.as_str()
            ),
            ("b!d", "01D")
        );
    }

    /// A meeting's (or group call's) recap takes its subject and times
    /// from the call's end in the chat, as its ended row's card does.
    #[test]
    fn a_meetings_recap_takes_its_end() {
        let end = "<ended/><callId>cccccccc-0000-0000-0000-000000000001</callId><meetingDetails><subject>OST TEST</subject><startTime>12/12/2026 09:00:00</startTime><endTime>12/12/2026 10:00:00</endTime></meetingDetails>";
        // (a meeting's cards name its organizer)
        let rec = ONE_TO_ONE_RECORDING
            .replace(
                r#"<MeetingOrganizerId value="" />"#,
                r#"<MeetingOrganizerId value="8:orgid:bbbbbbbb-0000-0000-0000-000000000002" />"#,
            )
            .replace(
                r#"<MeetingOrganizerTenantId value="" />"#,
                r#"<MeetingOrganizerTenantId value="tttttttt-0000-0000-0000-000000000001" />"#,
            );
        let raw = vec![
            serde_json::json!({"messagetype": "RichText/Media_CallRecording", "content": rec}),
            serde_json::json!({"messagetype": "Event/Call", "content": end}),
        ];
        let now = crate::clock::parse_instant("2026-12-12T09:30:00Z").unwrap();
        let r = recap_of_call(&raw, "cccccccc-0000-0000-0000-000000000001", now).unwrap();
        assert_eq!(r.subject, "OST TEST");
        assert_eq!(r.start, "2026-12-12T09:00:00Z");
        assert_eq!(r.end, "2026-12-12T10:00:00Z");
        assert_eq!(r.organizer_id, "bbbbbbbb-0000-0000-0000-000000000002");
        assert_eq!(
            r.organizer_tenant_id,
            "tttttttt-0000-0000-0000-000000000001"
        );
    }

    #[test]
    fn sanitizer_keeps_formatting_and_drops_the_rest() {
        assert_eq!(
            sanitize_html(
                r#"<p>Hi <b>there</b> <span style="x">you</span><script>bad()</script></p>"#
            ),
            "<p>Hi <b>there</b> you</p>"
        );
        assert_eq!(
            sanitize_html(
                r#"<a href="javascript:alert(1)">x</a><a href="https://ok.example">ok</a>"#
            ),
            r#"x<a href="https://ok.example">ok</a>"#
        );
        assert_eq!(
            sanitize_html(
                r#"<p><img itemtype="http://schema.skype.com/Emoji" alt="🎉" src="x"></p>"#
            ),
            "<p>🎉</p>"
        );
        assert_eq!(sanitize_html("line<br>two"), "line<br />two");
    }

    #[test]
    fn unread_compares_the_last_message_with_the_horizon() {
        let conv = |from: &str, last: &str, horizon: Option<&str>| {
            let mut c = serde_json::json!({"id": "19:a_b@unq.gbl.spaces",
                "lastMessage": {"id": last, "messagetype": "RichText/Html", "from": format!("https://x/contacts/{from}")},
                "properties": {}});
            if let Some(h) = horizon {
                c["properties"]["consumptionhorizon"] = serde_json::json!(format!("{h};1;{h}"));
            }
            c
        };
        assert!(is_unread(
            &conv("8:orgid:them", "200", Some("100")),
            "8:orgid:me"
        ));
        assert!(!is_unread(
            &conv("8:orgid:them", "200", Some("200")),
            "8:orgid:me"
        ));
        assert!(!is_unread(
            &conv("8:orgid:me", "200", Some("100")),
            "8:orgid:me"
        ));
        assert!(is_unread(&conv("8:orgid:them", "200", None), "8:orgid:me"));
    }

    #[test]
    fn unread_counts_any_message_by_someone_else_as_teams_does() {
        // OST TEST 348 invite (ost-test1, 2026-11-29): Randy added ost-test1,
        // who never opened the chat and then left it. Teams lists it as
        // unread (the Unread filter, bold, the Chat badge).
        let added = |by: &str| {
            serde_json::json!({"id": "19:e201a9bbafb941039539cddc43c16d5c@thread.v2",
                "properties": {"isemptyconversation": "False"},
                "lastMessage": {"id": "1795779617343", "messagetype": "ThreadActivity/AddMember",
                    "from": "https://amer.ng.msg.teams.microsoft.com/v1/users/ME/contacts/19:e201a9bbafb941039539cddc43c16d5c@thread.v2",
                    "content": format!("<addmember><eventtime>1795779617343</eventtime><initiator>{by}</initiator><target>8:orgid:me</target></addmember>")}})
        };
        assert!(is_unread(&added("8:orgid:Randy"), "8:orgid:me"));
        // Your own control message (you added someone): read.
        assert!(!is_unread(&added("8:orgid:ME"), "8:orgid:me"));
        // Read past it: read.
        let mut seen = added("8:orgid:randy");
        seen["properties"]["consumptionhorizon"] =
            serde_json::json!("1795779617343;1795779700000;1795779617343");
        assert!(!is_unread(&seen, "8:orgid:me"));
        // Your own call recording past the horizon (OST Test 2's "Event
        // group: Quarterly all-hands", never opened): unread, as Teams
        // shows it; the same from before minBackCompat: read.
        let recording = |id: &str| {
            serde_json::json!({"id": "19:meeting_MzQ3@thread.v2", "properties": {},
                "lastMessage": {"id": id, "messagetype": "RichText/Media_CallRecording",
                    "from": "https://x/contacts/8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5"}})
        };
        assert!(is_unread(
            &recording("1795637831994"),
            "8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5"
        ));
        assert!(!is_unread(
            &recording("1700000000000"),
            "8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5"
        ));
        // A call ended by someone else (Event/Call) counts as well.
        let call = serde_json::json!({"id": "19:x@thread.v2",
            "properties": {"consumptionhorizon": "100;1;100"},
            "lastMessage": {"id": "200", "messagetype": "Event/Call", "from": "https://x/contacts/8:orgid:them"}});
        assert!(is_unread(&call, "8:orgid:me"));
        // Marked unread holds even when you wrote the last message.
        let marked = serde_json::json!({"id": "19:x@thread.v2",
            "properties": {"consumptionhorizon": "300;5;300", "consumptionHorizonBookmark": "199;9;0"},
            "lastMessage": {"id": "200", "messagetype": "RichText/Html", "from": "https://x/contacts/8:orgid:me"}});
        assert!(is_unread(&marked, "8:orgid:me"));
        // No last message, or not a 19: thread: read.
        assert!(!is_unread(
            &serde_json::json!({"id": "19:x@thread.v2", "lastMessage": {}}),
            "8:orgid:me"
        ));
        assert!(!is_unread(
            &serde_json::json!({"id": "48:notes", "lastMessage": {"id": "5", "messagetype": "Text", "from": "https://x/contacts/8:orgid:them"}}),
            "8:orgid:me"
        ));
    }

    #[test]
    fn text_after_a_picture_stays_after_it_and_edits_keep_pictures() {
        // As OST's compose sends text, an emoticon, a GIF and more text.
        let c = r#"<p>Look <span title="Surprised" type="(surprised)" class="animated-emoticon-20-surprised" itemscope=""><img itemscope="" itemtype="http://schema.skype.com/Emoji" itemid="surprised" src="https://statics.teams.cdn.office.net/x/20_f.png" title="Surprised" alt="😮" style="width:20px; height:20px"></span></p><p>&nbsp;</p>
<img src="https://media1.giphy.com/media/abc/giphy.gif" width="444" height="250" alt="Cat Dance (GIF Image)" style="height:auto; margin-top:4px; max-width:100%">
<p>&nbsp;</p><p>after it</p>"#;
        let m = |c: &str, from: &str| serde_json::json!({"id": "1", "messagetype": "RichText/Html", "content": c, "from": format!("https://x/contacts/{from}"), "imdisplayname": "X"});
        let v = view_of(&m(c, "8:orgid:me"), "8:orgid:me", "Me").expect("shows");
        // Teams draws the blank paragraphs around the GIF as empty lines.
        assert!(
            v.html.contains("Look") && v.html.ends_with("<p>&nbsp;</p>"),
            "{}",
            v.html
        );
        assert_eq!(
            v.flow,
            [
                FlowPart {
                    pic: Some(0),
                    ..Default::default()
                },
                FlowPart {
                    html: "<p>&nbsp;</p><p>after it</p>".into(),
                    ..Default::default()
                }
            ]
        );
        assert_eq!(v.media.len(), 1);
        // Your own message: the edit box gets everything back, in place.
        assert_eq!(
            v.edit_html,
            "<p>Look <img src=\"ost-emoticon:surprised\" width=\"20\" height=\"20\" alt=\"😮\" title=\"Surprised\"></p><img src=\"https://media1.giphy.com/media/abc/giphy.gif\" width=\"444\" height=\"250\"><p>after it</p>"
        );
        let kinds: Vec<_> = v
            .edit_media
            .iter()
            .map(|m| (m.kind.as_str(), m.title.as_str()))
            .collect();
        assert_eq!(kinds, [("emoji", "Surprised"), ("gif", "Cat Dance")]);
        // Sent again, the GIF goes out as Teams' own (444 x 250, its title).
        let (html, _) = teams_html_with_media(&v.edit_html, &v.edit_media);
        assert!(html.contains("alt=\"Cat Dance (GIF Image)\""), "{html}");
        assert!(html.contains("itemid=\"surprised\""), "{html}");
        assert!(html.find("Look").unwrap() < html.find("giphy").unwrap());
        assert!(html.find("giphy").unwrap() < html.find("after it").unwrap());
        // A reply quotes it as Teams does, the GIF as a camera.
        assert_eq!(v.quote_text, "Look 😮 📷 after it");
        assert_eq!(v.mention_kind, "");
        // Mentions come back as the edit box's tokens, sent again as
        // Teams' mentions.
        let with_mention = r#"<p>Hi <span itemtype="http://schema.skype.com/Mention" itemscope="" itemid="0">Randy</span>&nbsp;<span itemtype="http://schema.skype.com/Mention" itemscope="" itemid="1">Northrup</span>&nbsp;and <readonly class="skipProofing" itemtype="http://schema.skype.com/Mention" spellcheck="false"><span itemtype="http://schema.skype.com/Mention" itemscope itemid="2">OST test channel</span></readonly></p>"#;
        let mentions = serde_json::json!([
            {"@type": "http://schema.skype.com/Mention", "itemid": 0, "mri": "8:orgid:r", "mentionType": "person", "displayName": "Randy"},
            {"@type": "http://schema.skype.com/Mention", "itemid": 1, "mri": "8:orgid:r", "mentionType": "person", "displayName": "Northrup"},
            {"@type": "http://schema.skype.com/Mention", "itemid": 2, "mri": "19:c@thread.tacv2", "mentionType": "channel", "displayName": "OST test channel"}
        ]).to_string();
        let mm = serde_json::json!({"id": "1", "messagetype": "RichText/Html", "content": with_mention, "from": "https://x/contacts/8:orgid:me", "imdisplayname": "Me", "properties": {"mentions": mentions}});
        let v2 = view_of(&mm, "8:orgid:me", "Me").unwrap();
        assert_eq!(
            v2.edit_html,
            r#"<p>Hi <a href="mention:8:orgid:r">Randy</a>&nbsp;<a href="mention:8:orgid:r">Northrup</a>&nbsp;and <a href="mention-channel:19:c@thread.tacv2#e2">OST</a>&nbsp;<a href="mention-channel:19:c@thread.tacv2#e2">test</a>&nbsp;<a href="mention-channel:19:c@thread.tacv2#e2">channel</a></p>"#
        );
        let (again, out) = teams_html_and_mentions(&v2.edit_html);
        assert_eq!(again, with_mention);
        let got: Vec<_> = out
            .iter()
            .map(|m| {
                (
                    m.itemid,
                    m.mri.as_str(),
                    m.mention_type,
                    m.display_name.as_str(),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                (0, "8:orgid:r", "person", "Randy"),
                (1, "8:orgid:r", "person", "Northrup"),
                (2, "19:c@thread.tacv2", "channel", "OST test channel")
            ]
        );
        // A person as Teams 26304 sends one (one span in the read-only
        // wrapper): the edit box gets one link per word, as Teams' edit box
        // shows them, and an edit sends the same mention again.
        let person = r#"<p>Hi <readonly class="skipProofing" itemtype="http://schema.skype.com/Mention" spellcheck="false"><span itemtype="http://schema.skype.com/Mention" itemscope itemid="0">OST Test 3</span></readonly>&nbsp;and <readonly class="skipProofing" itemtype="http://schema.skype.com/Mention" spellcheck="false"><span itemtype="http://schema.skype.com/Mention" itemscope itemid="1">Ann</span></readonly>&nbsp;bye</p>"#;
        let mentions = serde_json::json!([
            {"@type": "http://schema.skype.com/Mention", "itemid": "0", "mri": "8:orgid:t3", "mentionType": "person", "displayName": "OST Test 3"},
            {"@type": "http://schema.skype.com/Mention", "itemid": "1", "mri": "8:orgid:ann", "mentionType": "person", "displayName": "Ann"}
        ])
        .to_string();
        let mm = serde_json::json!({"id": "1", "messagetype": "RichText/Html", "content": person, "from": "https://x/contacts/8:orgid:me", "imdisplayname": "Me", "properties": {"mentions": mentions}});
        let v3 = view_of(&mm, "8:orgid:me", "Me").unwrap();
        assert_eq!(
            v3.edit_html,
            r#"<p>Hi <a href="mention:8:orgid:t3#e0">OST</a>&nbsp;<a href="mention:8:orgid:t3#e0">Test</a>&nbsp;<a href="mention:8:orgid:t3#e0">3</a>&nbsp;and <a href="mention:8:orgid:ann#e1">Ann</a>&nbsp;bye</p>"#
        );
        let (again, out) = teams_html_and_mentions(&v3.edit_html);
        assert_eq!(again, person);
        assert_eq!(
            serde_json::to_string(&out).unwrap(),
            r#"[{"@type":"http://schema.skype.com/Mention","itemid":"0","mri":"8:orgid:t3","mentionType":"person","displayName":"OST Test 3"},{"@type":"http://schema.skype.com/Mention","itemid":"1","mri":"8:orgid:ann","mentionType":"person","displayName":"Ann"}]"#
        );
        // The same person picked twice in a row (whole names, so not the
        // older per-word form): two mentions again.
        let twice = r#"<p><readonly class="skipProofing" itemtype="http://schema.skype.com/Mention" spellcheck="false"><span itemtype="http://schema.skype.com/Mention" itemscope itemid="0">OST Test 3</span></readonly>&nbsp;<readonly class="skipProofing" itemtype="http://schema.skype.com/Mention" spellcheck="false"><span itemtype="http://schema.skype.com/Mention" itemscope itemid="1">OST Test 3</span></readonly></p>"#;
        let mentions = serde_json::json!([
            {"@type": "http://schema.skype.com/Mention", "itemid": "0", "mri": "8:orgid:t3", "mentionType": "person", "displayName": "OST Test 3"},
            {"@type": "http://schema.skype.com/Mention", "itemid": "1", "mri": "8:orgid:t3", "mentionType": "person", "displayName": "OST Test 3"}
        ])
        .to_string();
        let mm = serde_json::json!({"id": "1", "messagetype": "RichText/Html", "content": twice, "from": "https://x/contacts/8:orgid:me", "imdisplayname": "Me", "properties": {"mentions": mentions}});
        let v4 = view_of(&mm, "8:orgid:me", "Me").unwrap();
        assert!(v4.edit_html.contains("#e1\">3</a>"), "{}", v4.edit_html);
        assert_eq!(teams_html_and_mentions(&v4.edit_html).0, twice);
        // Someone else's message has no edit form.
        let theirs = view_of(&m(c, "8:orgid:them"), "8:orgid:me", "Me").unwrap();
        assert!(theirs.edit_html.is_empty() && theirs.edit_media.is_empty());
        // A picture first and text after: nothing above it.
        let pic_first = r#"<p>&nbsp;</p><img src="https://media1.giphy.com/media/abc/giphy.gif" width="480" height="270" alt="Cat (GIF Image)"><p>&nbsp;</p><p>caption</p>"#;
        let v = view_of(&m(pic_first, "8:orgid:me"), "8:orgid:me", "Me").unwrap();
        assert_eq!(v.html, "");
        assert_eq!(v.flow[1].html, "<p>&nbsp;</p><p>caption</p>");
        // Text, then only a picture: nothing after.
        let text_first = r#"<p>hi</p><p>&nbsp;</p><img src="https://media1.giphy.com/media/abc/giphy.gif" width="480" height="270" alt="Cat (GIF Image)"><p>&nbsp;</p>"#;
        let v = view_of(&m(text_first, "8:orgid:me"), "8:orgid:me", "Me").unwrap();
        assert_eq!((v.html.as_str(), v.flow.len()), ("<p>hi</p>", 0));
        // A sticker, an emoticon line, then a GIF (as OST's fun picker test
        // sent them): each in its place.
        let mixed = r#"<p>&nbsp;</p><img src="https://us-api.asm.skype.com/v1/objects/0-wus-d1-abc/views/imgo" width="240" height="180" itemtype="http://schema.skype.com/AMSImage" alt="Sticker image, hi" itemid="0-wus-d1-abc"><p>&nbsp;</p><p>wow</p><p>&nbsp;</p><img src="https://media1.giphy.com/media/abc/giphy.gif" width="444" height="250" alt="Cat (GIF Image)"><p>&nbsp;</p>"#;
        let v = view_of(&m(mixed, "8:orgid:them"), "8:orgid:me", "Me").unwrap();
        let parts: Vec<_> = v.flow.iter().map(|p| (p.pic, p.html.as_str())).collect();
        assert_eq!(
            parts,
            [
                (Some(0), ""),
                (None, "<p>&nbsp;</p><p>wow</p><p>&nbsp;</p>"),
                (Some(1), "")
            ]
        );
        // An AMS picture keeps its object id for the edit box.
        let ams = r#"<p>&nbsp;</p><img src="https://us-api.asm.skype.com/v1/objects/0-wus-d1-abc/views/imgo" width="240" height="180" itemscope="image/png" itemtype="http://schema.skype.com/AMSImage" alt="Sticker image, hi" id="x_0-wus-d1-abc" itemid="0-wus-d1-abc"><p>&nbsp;</p>"#;
        let v = view_of(&m(ams, "8:orgid:me"), "8:orgid:me", "Me").unwrap();
        assert_eq!(
            v.edit_html,
            "<img src=\"ost-image:0-wus-d1-abc\" width=\"240\" height=\"180\">"
        );
        assert_eq!(
            (v.edit_media[0].kind.as_str(), v.edit_media[0].id.as_str()),
            ("image", "0-wus-d1-abc")
        );
    }

    #[test]
    fn gifs_and_stickers_are_media() {
        // As Teams sent them from its fun picker.
        let gif = r#"<p>&nbsp;</p>
<img src="https://media3.giphy.com/media/v1.Y2lk/YRPBhd3vscg5Fxx1DQ/giphy.gif" width="444" height="250" alt="Pedro Pascal Laughing GIF by Crafture (GIF Image)" style="height:auto; margin-top:4px; max-width:100%">
<p>&nbsp;</p>"#;
        let sticker = r#"<p>&nbsp;</p>
<img src="https://teams.public.onecdn.static.microsoft/evergreen-assets/stickerassets/clippy-250x250/en-us/Clippy_HelloThere.gif?v=5" height="180" alt="Clippy says &quot;Hello there&quot;" width="180" itemtype="http://schema.skype.com/Sticker">
<p>&nbsp;</p>"#;
        let m = |c: &str| serde_json::json!({"id": "1", "messagetype": "RichText/Html", "content": c, "from": "https://x/contacts/8:orgid:them", "imdisplayname": "Them"});
        let g = view_of(&m(gif), "8:orgid:me", "Me").expect("a GIF message shows");
        assert_eq!(
            (g.media.len(), g.media[0].kind.as_str(), g.media[0].width),
            (1, "gif", 444)
        );
        assert!(!g.html.contains("GIF Image"));
        let st = view_of(&m(sticker), "8:orgid:me", "Me").expect("a sticker message shows");
        assert_eq!(st.media[0].kind, "sticker");
        assert_eq!(st.media[0].alt, "Clippy says \"Hello there\"");
        // Other hosts aren't media (an untagged sticker host, a random site).
        assert!(
            message_media(r#"<img src="https://teams.public.onecdn.static.microsoft/x.gif">"#)
                .is_empty()
        );
        assert!(message_media(r#"<img src="https://evil.example/giphy.gif">"#).is_empty());
        // QML loads the address through Qt, which reads the host after a
        // `\@`, user info or a port differently from this check: none of
        // those is media, and an address that is goes as parsed.
        for src in [
            r"https://teams.public.onecdn.static.microsoft\@evil.example/x.gif",
            r"https://media0.giphy.com\@127.0.0.1:8443/x.gif",
            "https://u@media0.giphy.com/x.gif",
            "https://media0.giphy.com:8443/x.gif",
            "https://media0.giphy.com/x\t.gif",
        ] {
            let tag = format!(r#"<img src="{src}" itemtype="http://schema.skype.com/Sticker">"#);
            assert!(message_media(&tag).is_empty(), "{src}");
        }
        // A data-src (a marker the sanitizer keeps) is not the picture's
        // address, before or after its src.
        assert!(
            message_media(r#"<img data-src="https://teams.public.onecdn.static.microsoft/x.gif" src="https://evil.example/x.gif" itemtype="http://schema.skype.com/Sticker">"#)
                .is_empty()
        );
        let sticker_at = |src: &str| {
            message_media(&format!(
                r#"<img src="{src}" itemtype="http://schema.skype.com/Sticker">"#
            ))
            .first()
            .map(|m| m.url.clone())
        };
        assert_eq!(
            sticker_at("https://teams.public.onecdn.static.microsoft/a b.gif"),
            None
        );
        assert_eq!(
            sticker_at("https://TEAMS.public.onecdn.static.microsoft/x/hi.gif?v=5").as_deref(),
            Some("https://teams.public.onecdn.static.microsoft/x/hi.gif?v=5")
        );
        // An emoticon on its own is a message (its character).
        let emoji = r#"<p><span title="Surprised" type="(surprised)" class="animated-emoticon-20-surprised" itemscope=""><img itemscope="" itemtype="http://schema.skype.com/Emoji" itemid="surprised" src="https://statics.teams.cdn.office.net/x/20_f.png" title="Surprised" alt="😮" style="width:20px; height:20px"></span></p>"#;
        assert_eq!(
            view_of(&m(emoji), "8:orgid:me", "Me")
                .expect("an emoticon shows")
                .text,
            "😮"
        );
        // Emoticons keep their place as pictures; one to three on their own
        // are big (50 px), as in Teams.
        let one = view_of(&m(emoji), "8:orgid:me", "Me").unwrap();
        assert_eq!(emoticon_ids(&one.html), ["surprised"]);
        assert!(
            one.html
                .contains(r#"<img src="ost-emoticon:surprised" width="50" height="50" alt="😮" title="Surprised">"#),
            "{}",
            one.html
        );
        let with_text = view_of(
            &m(&emoji.replace("<p><span", "<p>wow <span")),
            "8:orgid:me",
            "Me",
        )
        .unwrap();
        assert!(
            with_text.html.contains(r#"width="20" height="20""#) && with_text.text == "wow 😮",
            "{} / {}",
            with_text.html,
            with_text.text
        );
        let four = emoji.replace("</span></p>", "</span>").repeat(4) + "</p>";
        assert!(!big_emoticons(
            &view_of(&m(&four), "8:orgid:me", "Me").unwrap().html
        ));
        // A custom emoji keeps its place, its picture filled in later.
        let ce = r#"<p>hi <span contenteditable="false"><img alt="ost-test" itemid="ost-test;0-wus-d1-ab" itemtype="http://schema.skype.com/CustomEmoji" src="https://gw/v1/objects/0-wus-d1-ab/views/imgt2_anim" style="width:20px;height:20px;"></span></p>"#;
        let v = view_of(&m(ce), "8:orgid:me", "Me").unwrap();
        assert_eq!(custom_emoji_docs(&v.html), ["0-wus-d1-ab"]);
        // Marker text in a message's words, or in another attribute, is no
        // picture to fetch (round 6 M-04, release candidate 3 M-5).
        let words = view_of(
            &m("<p>ost-custom-emoji:zz-1 and ost-emoticon:smile and <a href=\"https://x.example/ost-emoticon:cool\">x</a></p>"),
            "8:orgid:me",
            "Me",
        )
        .unwrap();
        assert!(custom_emoji_docs(&words.html).is_empty(), "{}", words.html);
        assert!(emoticon_ids(&words.html).is_empty(), "{}", words.html);
        let other_attr = r#"<img alt="x" data-src="ost-emoticon:cool" src="ost-emoticon:smile">"#;
        assert_eq!(emoticon_ids(other_attr), ["smile"]);
        assert!(custom_emoji_docs(r#"<img src="ost-custom-emoji:a/../b">"#).is_empty());
        assert_eq!(v.text, "hi :ost-test:");
        assert!(
            v.html.contains(
                r#"<img src="ost-custom-emoji:0-wus-d1-ab" width="20" height="20" alt="ost-test">"#
            ),
            "{}",
            v.html
        );
        // The empty paragraphs around a GIF show as nothing.
        assert!(
            !g.html.contains("<p>") || !g.html.contains("&nbsp;"),
            "{}",
            g.html
        );
    }

    #[test]
    fn video_clips_show_where_teams_put_them() {
        // OST TEST 135, recorded in Teams on winpc.
        let m = serde_json::json!({
            "id": "1", "messagetype": "RichText/Html", "from": "8:orgid:x", "imdisplayname": "OST Test 1",
            "composetime": "2026-11-14T06:03:08.930Z", "originalarrivaltime": "2026-11-14T06:03:08.930Z",
            "content": "<p>&nbsp;</p><video src=\"https://us-api.asm.skype.com/v1/objects/0-wus-d12-8635/views/video\" cardId=\"3fa8\" itemscope itemtype=\"http://schema.skype.com/AMSVideo\" data-duration=\"PT16.309S\" width=\"1280\" height=\"720\">Video-Clip</video><p>OST TEST 135: video clip</p>"
        });
        let v = message_view(&m, "8:orgid:me", "Me").unwrap();
        assert_eq!(v.videos.len(), 1);
        let c = &v.videos[0];
        assert_eq!(
            (c.id.as_str(), c.width, c.height),
            ("0-wus-d12-8635", 1280, 720)
        );
        assert_eq!(
            c.thumb_url,
            "https://us-api.asm.skype.com/v1/objects/0-wus-d12-8635/views/thumbnail"
        );
        assert!((c.duration - 16.309).abs() < 1e-9);
        assert_eq!(v.flow.len(), 3);
        assert_eq!(v.flow[0].html, "<p>&nbsp;</p>");
        assert_eq!(v.flow[1].video, Some(0));
        assert!(v.flow[2].html.contains("OST TEST 135"));
        assert!(!v.text.contains("Video-Clip") && v.text.contains("OST TEST 135"));
        // A clip alone still shows, with Teams' default text.
        let mut alone = m.clone();
        alone["content"] = serde_json::json!(
            "<video src=\"https://us-api.asm.skype.com/v1/objects/0-wus-d12-8635/views/video\" itemtype=\"http://schema.skype.com/AMSVideo\" data-duration=\"PT1M2S\">Video-Clip</video>"
        );
        let a = message_view(&alone, "8:orgid:me", "Me").unwrap();
        assert_eq!(
            (a.text.as_str(), a.flow.len(), a.videos[0].duration),
            ("Video Clip", 1, 62.0)
        );
        // Only Teams' media store is fetched with our token.
        assert!(inline_videos("<video src=\"https://evil.example/v1/objects/x/views/video\" itemtype=\"http://schema.skype.com/AMSVideo\">").is_empty());
    }

    #[test]
    fn inline_images_only_from_teams_media() {
        let html = r#"<p><img src="https://us-api.asm.skype.com/v1/objects/0-wus-d5-02b/views/imgo" itemtype="http://schema.skype.com/AMSImage" width="320" height="180" alt="image" itemid="0-wus-d5-02b"></p>"#;
        let imgs = inline_images(html);
        assert_eq!(imgs.len(), 1);
        assert_eq!((imgs[0].width, imgs[0].height), (320, 180));
        assert_eq!(imgs[0].id, "0-wus-d5-02b");
        // Dropped from the HTML (rendered separately).
        assert_eq!(sanitize_html(html), "<p></p>");
        let evil = html.replace("us-api.asm.skype.com", "evil.example");
        assert!(inline_images(&evil).is_empty());
        let traversal = html.replace(r#"itemid="0-wus-d5-02b""#, r#"itemid="../../x""#);
        assert!(inline_images(&traversal).is_empty());
        assert!(!is_ams_url("https://asm.skype.com.evil.example/x"));
    }

    #[test]
    fn picture_between_text_keeps_teams_lines() {
        // As "OST TEST 246 image post" went out (2026-11-22): six lines,
        // the picture, three lines. Teams draws no line for the break that
        // ends the first paragraph nor for the paragraph left open before
        // the picture; the second run keeps its leading blank line.
        let content = "<p>OST TEST 246 image post<br />\r\nline two<br />\r\nline six, the picture follows<br />\r\n</p>\r\n<p><img src=\"https://us-api.asm.skype.com/v1/objects/0-wus-d8-d40/views/imgo\" itemtype=\"http://schema.skype.com/AMSImage\" width=\"800\" height=\"450\" alt=\"image\" itemid=\"0-wus-d8-d40\"></p>\r\n<p><br />\r\nline seven after the picture<br />\r\nline nine</p>";
        let m = serde_json::json!({"id": "1795393674811", "messagetype": "RichText/Html", "content": content, "from": "https://x/contacts/8:orgid:me", "imdisplayname": "Me"});
        let v = message_view(&m, "8:orgid:me", "Me").unwrap();
        assert_eq!(v.images.len(), 1);
        assert!(
            v.html.ends_with("line six, the picture follows</p>"),
            "{}",
            v.html
        );
        assert_eq!(v.flow[0].pic, Some(0));
        assert!(
            v.flow[1].html.contains("<p><br />\r\nline seven"),
            "{}",
            v.flow[1].html
        );
        // A blank line of its own stays.
        assert_eq!(
            trailing_breaks_dropped("<p><br /></p><p>a<br /> </p>"),
            "<p><br /></p><p>a</p>"
        );
    }

    #[test]
    fn edit_text_is_escaped() {
        assert_eq!(
            html_escape("a < b & \"c\"\nd"),
            "a &lt; b &amp; &quot;c&quot;<br>d"
        );
    }

    #[test]
    fn tables_go_out_as_teams_sends_them_and_show_as_teams_draws_them() {
        // OST's export of a 3x2 table ("OST TEST 111", as Teams sent it on
        // 2026-11-12 less its CRLFs).
        let qt = "<p>&nbsp;</p><table><tbody><tr><td><p>OST TEST 111</p></td><td><p>b</p></td></tr></tbody></table><p>&nbsp;</p>";
        let (html, _) = teams_html_and_mentions(qt);
        assert_eq!(html, qt);
        let shown = sanitize_html(
            "<table>\r\n<tbody>\r\n<tr>\r\n<td>\r\n<p>1</p>\r\n</td>\r\n</tr>\r\n</tbody>\r\n</table>",
        );
        assert!(shown.starts_with("<table border=\"0.67\" cellspacing=\"0\" cellpadding=\"0\" style=\"border-collapse:collapse;border-color:#D1D1D1;border-style:solid\">"), "{shown}");
        assert!(
            shown.contains(
                "<td style=\"padding-left:5px;padding-right:5px;vertical-align:middle\">"
            ),
            "{shown}"
        );
        assert!(
            shown.contains("</td>") && shown.ends_with("</table>"),
            "{shown}"
        );
    }

    #[test]
    fn bare_urls_stay_text_in_messages_as_teams_draws_them() {
        // Teams' message renderer links only <a> elements (audit A-04: a
        // message whose HTML has no anchor shows its URL as plain text).
        assert_eq!(
            sanitize_html("<p>Here's the guide: https://example.com/docs/install/fedora-45</p>"),
            "<p>Here's the guide: https://example.com/docs/install/fedora-45</p>"
        );
        // A link the compose box made stays a link.
        assert_eq!(
            sanitize_html(r#"<p><a href="https://a.example">https://a.example</a></p>"#),
            r#"<p><a href="https://a.example">https://a.example</a></p>"#
        );
        // Status notes still link bare addresses, outside existing links.
        assert_eq!(
            sanitize_note_html("<p>see https://example.com.</p>"),
            r#"<p>see <a href="https://example.com">https://example.com</a>.</p>"#
        );
        assert_eq!(
            sanitize_note_html(r#"<a href="https://a.example">https://a.example</a>"#),
            r#"<a href="https://a.example">https://a.example</a>"#
        );
    }

    #[test]
    fn mentions_are_marked_and_yours_stand_out() {
        let m = serde_json::json!({
            "id": "9", "messagetype": "RichText/Html",
            "content": "<p>hi <span itemtype=\"http://schema.skype.com/Mention\" itemscope=\"\" itemid=\"0\">Me</span> and <span itemtype=\"http://schema.skype.com/Mention\" itemid=\"1\">Bo</span> <span style=\"x\">plain</span></p>",
            "from": "https://x/v1/users/ME/contacts/8:orgid:them",
            "originalarrivaltime": "2026-11-05T18:58:00Z",
            "properties": { "mentions": "[{\"itemid\":0,\"mri\":\"8:orgid:ME\"},{\"itemid\":1,\"mri\":\"8:orgid:bo\"}]" }
        });
        let v = view_of(&m, "8:orgid:me", "Me").unwrap();
        assert!(v.mentions_me);
        assert_eq!(
            v.html,
            "<p>hi <span class=\"mention-me\">Me</span> and <span class=\"mention\">Bo</span> plain</p>"
        );
        // Unclosed mention spans are closed; stray closings are ignored.
        assert_eq!(
            sanitize_html("<span itemtype=\"http://schema.skype.com/Mention\">x</span></span>"),
            "<span class=\"mention\">x</span>"
        );
    }

    #[test]
    fn channel_replies_name_their_post() {
        let reply = serde_json::json!({
            "id": "1793905132592", "rootMessageId": "1793889784763",
            "messagetype": "RichText/Html", "content": "<p>a reply</p>",
            "from": "https://x/v1/users/ME/contacts/8:orgid:them", "imdisplayname": "Them",
            "originalarrivaltime": "2026-11-05T18:58:00Z"
        });
        let v = view_of(&reply, "8:orgid:me", "me").unwrap();
        assert_eq!(v.root_id, "1793889784763");
        assert_ne!(v.root_id, v.id);
        let chat = serde_json::json!({
            "id": "5", "messagetype": "Text", "content": "hi",
            "from": "https://x/v1/users/ME/contacts/8:orgid:them",
            "originalarrivaltime": "2026-11-05T18:58:00Z"
        });
        assert_eq!(view_of(&chat, "8:orgid:me", "me").unwrap().root_id, "");
    }

    #[test]
    fn reactions_and_call_events() {
        let m = serde_json::json!({
            "id": "1", "messagetype": "RichText/Html", "content": "<p>hello</p>",
            "from": "https://x/v1/users/ME/contacts/8:orgid:me", "imdisplayname": "",
            "originalarrivaltime": "2026-11-05T03:55:00Z",
            "properties": {"emotions": [{"key": "like", "users": [{"mri": "8:orgid:them"}, {"mri": "8:orgid:me"}]}],
                           "edittime": "1793858969344"}
        });
        let v = view_of(&m, "8:orgid:me", "OST Test 1").unwrap();
        assert!(v.mine && v.edited);
        assert_eq!(v.sender, "OST Test 1");
        assert_eq!(
            v.reactions,
            vec![Reaction {
                key: "yes".into(),
                emoji: "👍".into(),
                count: 2,
                mine: true,
                variants: vec!["yes".into()],
                kinds: 1,
                my_key: "yes".into(),
                users: vec![
                    Reactor {
                        mri: "8:orgid:them".into(),
                        key: "yes".into(),
                        ..Default::default()
                    },
                    Reactor {
                        mri: "8:orgid:me".into(),
                        key: "yes".into(),
                        me: true,
                        ..Default::default()
                    },
                ],
            }]
        );

        let call = serde_json::json!({
            "id": "2", "messagetype": "Event/Call", "from": "https://x/contacts/8:orgid:me",
            "content": "<ended/><partlist><part><duration>189</duration></part></partlist>",
            "originalarrivaltime": "2026-11-05T04:00:00Z"
        });
        let c = view_of(&call, "8:orgid:me", "me").unwrap();
        assert_eq!(
            (c.kind.as_str(), c.call_state.as_str(), c.call_seconds),
            ("call", "ended", 189)
        );
        let started = serde_json::json!({"messagetype": "Event/Call", "content": "<partlist/>"});
        assert!(view_of(&started, "x", "y").is_none());
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod paging_and_event_tests {
    use super::*;

    #[test]
    fn durations_as_teams_writes_them() {
        assert_eq!(duration_text("call", 660), "11m");
        assert_eq!(duration_text("call", 354), "5m 54s");
        assert_eq!(
            duration_text("call", 25 * 3600 + 28 * 60 + 28),
            "1h 28m 28s"
        );
        assert_eq!(duration_text("history", 3900), "1h 5m");
        assert_eq!(duration_text("history", 3600), "1h");
        assert_eq!(duration_text("history", 65), "1m 5s");
        assert_eq!(duration_text("history", 3), "3s");
        assert_eq!(duration_text("attendance", 90061), "1d 1h 1m 1s");
        // A call row's screen reader text.
        assert_eq!(duration_text("full", 126), "2 minutes 6 seconds");
        assert_eq!(duration_text("full", 3661), "1 hour 1 minute 1 second");
        assert_eq!(duration_text("full", 25 * 3600 + 7200), "3 hours");
    }

    #[test]
    fn event_group_join_lines_as_teams() {
        let names = |m: &str| match m {
            "8:orgid:a" => "Ann".to_string(),
            "8:orgid:b" => "Bo".to_string(),
            "8:orgid:c" => "Cy".to_string(),
            _ => "Di".to_string(),
        };
        let t = "OST TEST 217 town hall 2";
        let joined = chat_event(
            "ThreadActivity/AddMember",
            "<addmember><initiator>8:orgid:a</initiator><target>8:orgid:a</target></addmember>",
        )
        .unwrap();
        assert_eq!(
            backroom_event_text(&joined, &names, "event", t).unwrap(),
            "Ann joined the Event Group Chat: OST TEST 217 town hall 2 for organizers, presenters, and people helping with the event."
        );
        // A meeting's own MemberJoined isn't one of these (Teams' `za`).
        let invited = ChatEvent {
            kind: "MemberJoined".into(),
            ..joined.clone()
        };
        assert_eq!(backroom_event_text(&invited, &names, "event", t), None);
        // added together with the one who added them (Teams' `p`)
        let with = ChatEvent {
            kind: "AddMember".into(),
            actor: "8:orgid:a".into(),
            targets: vec!["8:orgid:b".into()],
            actor_added: true,
            ..Default::default()
        };
        assert_eq!(
            backroom_event_text(&with, &names, "meeting", t).unwrap(),
            "Ann and Bo joined the Planning Group: OST TEST 217 town hall 2 for organizers, presenters, and people helping with the meeting."
        );
        let many = ChatEvent {
            targets: vec!["8:orgid:b".into(), "8:orgid:c".into(), "8:orgid:d".into()],
            ..with.clone()
        };
        assert_eq!(
            backroom_event_text(&many, &names, "event", t).unwrap(),
            "Ann and Bo and 2 others joined the Event Group Chat: OST TEST 217 town hall 2 for organizers, presenters, and people helping with the event."
        );
        // added by someone else: the chat's plain line, no shared history
        // (winpc: "OST Test 1 added OST Test 3 to the chat.")
        let added = ChatEvent {
            actor_added: false,
            history_days: Some(0),
            ..with
        };
        assert_eq!(
            backroom_event_text(&added, &names, "event", t).unwrap(),
            "Ann added Bo to the chat."
        );
    }

    #[test]
    fn a_one_on_one_does_not_show_its_members_being_added() {
        let add = MessageView {
            event: Some(ChatEvent {
                kind: "AddMember".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let text = MessageView::default();
        assert!(hidden_control("19:a_b@unq.gbl.spaces", &add));
        assert!(!hidden_control("19:a_b@unq.gbl.spaces", &text));
        assert!(!hidden_control("19:abc@thread.v2", &add));
        // (A self-join is an AddMember too: Teams filters by message type.)
        let joined = MessageView {
            event: Some(ChatEvent {
                kind: "SelfJoined".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert!(hidden_control("19:a_b@unq.gbl.spaces", &joined));
        assert!(!hidden_control("19:meeting_x@thread.v2", &joined));
    }

    /// TASK-0400 (D-11, D-12): a Meet now chat as Teams desktop showed
    /// "OST AUDITD 1" (winpc, 2026-11-29): the organizer's own join reads
    /// "joined the conversation." (an AddMember of only themselves, Teams'
    /// self-join), a meeting's MemberJoined still "was invited to the
    /// meeting.", and the chat setting's control message.
    #[test]
    fn meet_now_chat_rows_read_as_teams() {
        let names = |id: &str| match id {
            "8:orgid:a" => "OST Test 1".to_string(),
            _ => "OST Guest 1".to_string(),
        };
        let joined = chat_event(
            "ThreadActivity/AddMember",
            "<addmember><eventtime>1795410780000</eventtime><initiator>8:orgid:a</initiator><target>8:orgid:a</target></addmember>",
        )
        .unwrap();
        assert_eq!(joined.kind, "SelfJoined");
        assert_eq!(
            event_text(&joined, &names, true),
            "OST Test 1 joined the conversation."
        );
        assert_eq!(
            event_text(&joined, &names, false),
            "OST Test 1 joined the conversation."
        );
        let invited = chat_event(
            "ThreadActivity/MemberJoined",
            r#"{"initiator":"8:orgid:a","members":[{"id":"8:orgid:b","friendlyname":"OST Guest 1"}]}"#,
        )
        .unwrap();
        assert_eq!(
            event_text(&invited, &names, true),
            "OST Guest 1 was invited to the meeting."
        );
        let policy = chat_event(
            "ThreadActivity/MeetingPolicyUpdated",
            "<meetingpolicyupdated><eventtime>1795410780100</eventtime><initiator>8:orgid:a</initiator><value>ChatEnabled</value></meetingpolicyupdated>",
        )
        .unwrap();
        assert_eq!(
            (policy.kind.as_str(), policy.value.as_str()),
            ("MeetingPolicyUpdated", "ChatEnabled")
        );
        assert_eq!(
            event_text(&policy, &names, true),
            "Chat has been turned on for this meeting."
        );
        for (value, text) in [
            ("ChatDisabled", "Chat has been turned off for this meeting."),
            (
                "InMeeting",
                "Chat has been turned on for the duration of the meeting.",
            ),
            (
                "Unknown",
                "Chat has been turned on for the duration of the meeting.",
            ),
            (
                "InMeetingAnonymousDisabled",
                "Due to org policy, external people might not have access to the meeting chat.",
            ),
        ] {
            assert_eq!(meeting_policy_text(value), text, "{value}");
        }
    }

    #[test]
    fn system_events_read_as_teams_says_them() {
        let add = "<addmember><eventtime>1793904854879</eventtime><initiator>8:orgid:a</initiator><target>8:orgid:a</target><detailedtargetinfo><id>8:orgid:a</id></detailedtargetinfo><target>8:orgid:b</target><detailedtargetinfo><id>8:orgid:b</id><friendlyName>Bo</friendlyName></detailedtargetinfo></addmember>";
        let e = chat_event("ThreadActivity/AddMember", add).unwrap();
        assert_eq!(
            (e.kind.as_str(), e.targets.clone()),
            ("AddMember", vec!["8:orgid:b".to_string()])
        );
        assert_eq!(e.names.get("8:orgid:b").map(String::as_str), Some("Bo"));
        let names = |id: &str| match id {
            "8:orgid:a" => "Ann".to_string(),
            "8:orgid:b" => "Bo".to_string(),
            "8:orgid:c" => "Cy".to_string(),
            _ => "Di".to_string(),
        };
        assert_eq!(event_text(&e, &names, false), "Ann added Bo to the chat.");
        let many = ChatEvent {
            kind: "AddMember".into(),
            actor: "8:orgid:a".into(),
            targets: vec!["8:orgid:b".into(), "8:orgid:c".into(), "8:orgid:d".into()],
            history_days: Some(3),
            ..Default::default()
        };
        assert_eq!(
            event_text(&many, &names, false),
            "Ann added Bo and 2 others to the chat and shared chat history from the past 3 days."
        );
        // Teams' plural message: its =0 and =1 forms, and one other
        let all = ChatEvent {
            targets: many.targets[..2].to_vec(),
            history_days: Some(0),
            ..many.clone()
        };
        assert_eq!(
            event_text(&all, &names, false),
            "Ann added Bo and Cy to the chat and shared all chat history."
        );
        let day = ChatEvent {
            history_days: Some(1),
            ..many.clone()
        };
        assert_eq!(
            event_text(&day, &names, true),
            "Ann added Bo and 2 others to the chat and shared chat history from the past day."
        );
        let removed = ChatEvent {
            kind: "DeleteMember".into(),
            targets: vec!["8:orgid:b".into(), "8:orgid:c".into()],
            history_days: None,
            ..many.clone()
        };
        assert_eq!(
            event_text(&removed, &names, false),
            "Ann removed Bo and Cy from the chat."
        );
        let other = ChatEvent {
            kind: "MemberLeft".into(),
            targets: vec!["8:orgid:b".into(), "8:orgid:c".into()],
            ..removed.clone()
        };
        assert_eq!(
            event_text(&other, &names, false),
            "Bo and Cy no longer have access to the chat."
        );
        let one_other = ChatEvent {
            kind: "MemberJoined".into(),
            targets: vec!["8:orgid:b".into(), "8:orgid:c".into(), "8:orgid:d".into()],
            ..removed.clone()
        };
        assert_eq!(
            event_text(
                &ChatEvent {
                    targets: one_other.targets[..2].to_vec(),
                    ..one_other.clone()
                },
                &names,
                false
            ),
            "Bo and Cy joined the conversation."
        );
        assert_eq!(
            event_text(&one_other, &names, false),
            "Bo and 2 others joined the conversation."
        );
        let topic = chat_event(
            "ThreadActivity/TopicUpdate",
            "<topicupdate><eventtime>1</eventtime><initiator>8:orgid:a</initiator><value>OST group test</value></topicupdate>",
        )
        .unwrap();
        assert_eq!(
            event_text(&topic, &names, false),
            "Ann changed the group name to OST group test."
        );
        let left = ChatEvent {
            kind: "DeleteMember".into(),
            actor: "8:orgid:a".into(),
            targets: vec!["8:orgid:a".into()],
            ..Default::default()
        };
        assert_eq!(event_text(&left, &names, false), "Ann left the chat.");
        let joined = chat_event(
            "ThreadActivity/AddMember",
            "<addmember><initiator>8:orgid:a</initiator><target>8:orgid:a</target></addmember>",
        )
        .unwrap();
        assert_eq!(
            event_text(&joined, &names, false),
            "Ann joined the conversation."
        );
        assert!(chat_event("ThreadActivity/PinnedItemsUpdate", "<x/>").is_none());
        // Teams shows no row for a pin, whatever its body.
        assert!(
            chat_event(
                "ThreadActivity/PinnedItemsUpdate",
                r#"{"userId":"8:orgid:a","eventtime":1,"operation":"pinned"}"#
            )
            .is_none()
        );
        // The people a row names are the initiator and the people added,
        // not a new group name.
        let added = chat_event(
            "ThreadActivity/AddMember",
            "<addmember><initiator>8:orgid:a</initiator><target>8:orgid:b</target></addmember>",
        )
        .unwrap();
        let added_text = event_text(&added, &names, false);
        assert_eq!(
            added
                .people_in(&added_text, &names)
                .iter()
                .map(|p| p.mri.as_str())
                .collect::<Vec<_>>(),
            ["8:orgid:a", "8:orgid:b"]
        );
        // OST layout test's conversion to threads (Teams, 2026-11-11).
        let layout = "<modalityupdate><eventtime>1</eventtime><initiator>8:orgid:a</initiator><value>Conversational</value></modalityupdate>";
        let e = chat_event("ThreadActivity/ModalityUpdate", layout).unwrap();
        assert_eq!(
            event_text(&e, &names, false),
            "The layout was changed to threads."
        );
        let back = layout.replace("Conversational", "PostReply");
        let e = chat_event("ThreadActivity/ModalityUpdate", &back).unwrap();
        assert_eq!(
            event_text(&e, &names, false),
            "The layout was changed to posts."
        );
        // Adding Polls to OST group test (OST, 2026-11-09): the bot's
        // AddMember is hidden; the app events read as Teams words them.
        let bot = "<addmember><eventtime>1794234644843</eventtime><initiator>8:orgid:a</initiator><target>28:fd931076-bbfb-4a38-a85c-1f0fb5b61bee</target><detailedtargetinfo><id>28:fd931076-bbfb-4a38-a85c-1f0fb5b61bee</id></detailedtargetinfo></addmember>";
        assert!(chat_event("ThreadActivity/AddMember", bot).is_none());
        let add = "<AddCustomApp><eventtime>1794234645103</eventtime><initiator>8:orgid:a</initiator><target>0e3bedea-4720-48b5-9e13-5a1ce1387d45</target><DeprecatedTargetName></DeprecatedTargetName><targetName>Polls</targetName><initiatorType>User</initiatorType></AddCustomApp>";
        let e = chat_event("ThreadActivity/AddCustomApp", add).unwrap();
        assert_eq!(event_text(&e, &names, false), "Ann added Polls here.");
        let del = add.replace("AddCustomApp", "DeleteCustomApp");
        let e = chat_event("ThreadActivity/DeleteCustomApp", &del).unwrap();
        assert_eq!(
            event_text(&e, &names, false),
            "Ann removed Polls from the chat."
        );
        // Opening OST group test's Notes in Teams (2026-11-16, shortened).
        let notes = "<fileadd><eventtime>1794824035822</eventtime><initiator>8:orgid:a</initiator><target><id>fd75f050</id><uri>https://x.sharepoint.com/contentstorage/CSP_b2c9/Document%20Library/19_ef21_thread_v2/loop_loopThread.loop?nav=cz0</uri><type>loop</type><subtype>loopthread</subtype><creator>8:orgid:a</creator><createdAt>1794824028156</createdAt></target></fileadd>";
        let e = chat_event("ThreadActivity/FileAdd", notes).unwrap();
        assert_eq!(e.kind, "NotesCreated");
        assert_eq!(
            event_text(&e, &names, false),
            "Notes have been created in this chat."
        );
        assert!(
            chat_event(
                "ThreadActivity/FileAdd",
                &notes.replace("<type>loop</type>", "<type>file</type>")
            )
            .is_none()
        );
    }

    #[test]
    fn pages_back_as_teams_does() {
        let meta = serde_json::json!({"backwardLink": "https://emea.ng.msg.teams.microsoft.com/v1/users/ME/conversations/19%3Ax%40thread.v2/messages?startTime=1&syncState=abc%2B%3D&pageSize=200&view=msnp24Equivalent"});
        assert_eq!(backward_token(&meta).as_deref(), Some("abc+="));
        assert_eq!(backward_token(&serde_json::json!({})), None);
        assert_eq!(
            messages_url("https://cs", "19:x@thread.v2", 200, Some("abc+=")),
            "https://cs/v1/users/ME/conversations/19%3Ax%40thread.v2/messages?view=msnp24Equivalent|supportsMessageProperties&pageSize=200&syncState=abc%2B%3D&startTime=1"
        );
        assert!(
            !messages_url("https://cs", "19:c@thread.tacv2", 200, None)
                .contains("supportsMessageProperties")
        );
    }

    #[test]
    fn threads_layout_replies_also_sent_to_the_channel() {
        // As Teams sent "OST TEST 82" (Send to: thread and channel).
        let m = serde_json::json!({"id": "1794313462721", "messagetype": "RichText/Html", "content": "<p>OST TEST 82 thread and channel</p>", "from": "https://x/contacts/8:orgid:me", "imdisplayname": "Me", "rootMessageId": "1794312901896", "properties": {"isSharedInMain": true}});
        let v = view_of(&m, "8:orgid:me", "Me").unwrap();
        assert!(v.shared_in_main);
        assert_eq!(v.root_id, "1794312901896");
        let mut thread_only = m.clone();
        thread_only["properties"] = serde_json::json!({});
        assert!(
            !view_of(&thread_only, "8:orgid:me", "Me")
                .unwrap()
                .shared_in_main
        );
    }

    #[test]
    fn thread_read_state_from_rcmetadata() {
        // As the service returned it for "OST threads test" after Teams'
        // Mark as unread and OST reading the thread.
        let v = serde_json::json!({"rcMetadataList": [{"rcMetadata": {"ch": 1794315486744_i64, "chb": 1794313462719_i64, "chbv": 1794313949207_i64, "f": 2, "sl2": []}, "rootMessageId": 1794312901896_i64}]});
        let h = super::super::msgactions::horizons_from(&v);
        let t = h["1794312901896"];
        assert_eq!(
            t.unread_after(),
            1794313462719,
            "the bookmark wins while set"
        );
        let mut tl = vec![MessageView {
            id: "1794312901896".into(),
            ..Default::default()
        }];
        apply_thread_horizons(&mut tl, &h);
        assert_eq!(
            (tl[0].thread_read_to, tl[0].thread_bookmark),
            (1794315486744, 1794313462719)
        );
        let cleared = serde_json::json!({"rcMetadataList": [{"rcMetadata": {"ch": 7, "chb": 0}, "rootMessageId": 5}]});
        assert_eq!(
            super::super::msgactions::horizons_from(&cleared)["5"].unread_after(),
            7
        );
        use super::super::msgactions::HorizonChange;
        assert_eq!(
            HorizonChange::UnreadFrom(1794313462720).body(),
            serde_json::json!({"chb": 1794313462719_i64})
        );
        assert_eq!(
            HorizonChange::ClearBookmark.body(),
            serde_json::json!({"chb": 0})
        );
        assert_eq!(
            HorizonChange::ReadTo(9).body(),
            serde_json::json!({"ch": 9})
        );
    }

    #[test]
    fn recap_folds_recordings_into_the_ended_row() {
        assert_eq!(recording_seconds("0:47:40.1234"), 2860);
        assert_eq!(recording_seconds("1:00:01"), 3601);
        let rec = r#"<URIObject type="Video.2/CallRecording.1" url_thumbnail="https://ams/v1/objects/0-x/views/thumbnail"><RecordingStatus status="Success" code="0"></RecordingStatus><RecordingContent contentTypes="RecordingAndTranscript" timestamp="2026-11-19T04:44:00Z" duration="0:47:40.1" canVideoExpire="True"><item type="onedriveForBusinessVideo" uri="https://x-my.sharepoint.com/rec.mp4" driveId="b!d" driveItemId="01I" /></RecordingContent><Identifiers><Id type="callId" value="c1"/><Id type="AMSDocumentID" value="0-x"/></Identifiers></URIObject>"#;
        let end = "<ended/><callId>c1</callId><meetingDetails><subject>OST TEST</subject><startTime>11/19/2026 04:40:00</startTime><endTime>11/19/2026 05:40:00</endTime></meetingDetails>";
        let raw = vec![
            serde_json::json!({"messagetype": "RichText/Media_CallRecording", "content": rec}),
            serde_json::json!({"messagetype": "Event/Call", "content": end}),
        ];
        let mut out = vec![MessageView {
            kind: "call".into(),
            call_state: "ended".into(),
            call_id: "c1".into(),
            ..Default::default()
        }];
        let now = crate::clock::parse_instant("2026-11-20T16:00:00Z").unwrap();
        attach_recaps(&raw, &mut out, now);
        let r = out[0].recap.as_ref().unwrap();
        assert_eq!(r.subject, "OST TEST");
        assert_eq!(r.start, "2026-11-19T04:40:00Z");
        assert!(r.transcript);
        assert_eq!(r.recordings.len(), 1);
        assert_eq!(r.recordings[0].duration_seconds, 2860);
        assert_eq!(r.recordings[0].expires_days, Some(119));
        assert_eq!(r.recordings[0].drive_id, "b!d");
    }

    #[test]
    fn recordings_are_teams_control_rows() {
        let now = crate::clock::parse_instant("2026-11-10T16:40:00Z").unwrap();
        let rec = |status: &str, types: &str, extra: &str| {
            format!(
                "<URIObject type=\"Video.2/CallRecording.1\"><RecordingStatus status=\"{status}\" code=\"0\"></RecordingStatus><RecordingContent contentTypes=\"{types}\" timestamp=\"2026-11-08T23:57:07.8493222Z\" duration=\"0:07:23.8\" canVideoExpire=\"True\"><item type=\"onedriveForBusinessVideo\" uri=\"https://x-my.sharepoint.com/rec.mp4\" /></RecordingContent><RecordingInitiatorId value=\"8:orgid:me\" isAutoRecording=\"False\" /><RecordingTerminatorId value=\"8:orgid:me\" /><RecordingStorage type=\"MeetingOrganizerOneDrive\" userId=\"me\" />{extra}</URIObject>"
            )
        };
        let names = |_: &str| "OST Test 1".to_string();
        let started = recording_event(&rec("Initial", "Recording", ""), now).unwrap();
        assert_eq!(
            event_text(&started, &names, true),
            "OST Test 1 started recording."
        );
        let stopped = recording_event(&rec("ChunkFinished", "Recording", ""), now).unwrap();
        assert_eq!(
            event_text(&stopped, &names, true),
            "OST Test 1 stopped recording."
        );
        // As Teams showed Sunday 4:07 PM's on Tuesday morning.
        let saved = recording_event(&rec("Success", "Recording+Transcript", ""), now).unwrap();
        assert_eq!(saved.actor, "8:orgid:me");
        assert_eq!(
            event_text(&saved, &names, true),
            "Recording has been saved to OST Test 1's OneDrive and will expire in 119 days."
        );
        assert_eq!(saved.link, "https://x-my.sharepoint.com/rec.mp4");
        // Legacy transcript messages: nothing in a meeting chat.
        let legacy = serde_json::json!({"id": "1", "messagetype": "RichText/Media_CallTranscript", "conversationid": "19:meeting_x@thread.v2",
            "content": "{\\\"scopeId\\\":\\\"f74ff03b\\\"}", "from": "https://x/contacts/8:orgid:me"});
        assert!(view_of(&legacy, "8:orgid:me", "Me").is_none());
        // Transcript-only messages show nothing.
        assert!(recording_event(&rec("Success", "Transcript", ""), now).is_none());
        assert!(recording_event(&rec("Initial", "Transcript", ""), now).is_none());
    }

    #[test]
    fn meeting_chat_members_from_json_events() {
        // As OST calendar test holds its guests leaving and joining.
        let left = chat_event("ThreadActivity/MemberLeft", r#"{"eventtime":1794200002535,"initiator":"8:orgid:me","members":[{"id":"8:teamsvisitor:dfeeb0b8","friendlyname":"OST Guest 1"}]}"#).unwrap();
        let names = |id: &str| {
            if id == "8:teamsvisitor:dfeeb0b8" {
                "OST Guest 1".to_string()
            } else {
                "Unknown user".to_string()
            }
        };
        assert_eq!(
            event_text(&left, &names, true),
            "OST Guest 1 left the chat."
        );
        assert_eq!(
            left.names
                .get("8:teamsvisitor:dfeeb0b8")
                .map(String::as_str),
            Some("OST Guest 1")
        );
        let joined = chat_event("ThreadActivity/MemberJoined", r#"{"initiator":"8:orgid:me","members":[{"id":"8:teamsvisitor:dfeeb0b8","friendlyname":"OST Guest 1"}]}"#).unwrap();
        // A lobby chat's waiting person (as the lobby thread has it, 2026-11-11).
        let lobby = chat_event("ThreadActivity/MemberJoined", r#"{"eventtime":1794413917998,"initiator":"8:orgid:4287","members":[{"id":"8:teamsvisitor:e928","friendlyname":"Attendee","meetingMemberType":"temp"}]}"#).unwrap();
        assert_eq!(lobby.kind, "LobbyJoined");
        assert_eq!(
            event_text(
                &lobby,
                &|id| lobby.names.get(id).cloned().unwrap_or_default(),
                true
            ),
            "Attendee is in the lobby."
        );
        assert_eq!(
            event_text(&joined, &names, true),
            "OST Guest 1 was invited to the meeting."
        );
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod channel_meeting_tests {
    use super::channel_meeting;

    #[test]
    fn reads_a_channel_meetings_start() {
        let m = serde_json::json!({"properties": {"meeting": "{\"meetingtitle\":null,\"organizerId\":\"o\",\"meetingJoinUrl\":\"https://teams.microsoft.com/l/meetup-join/19%3ax%40thread.tacv2/179?context=x\"}"}});
        let content = "<partlist alt =\"\"></partlist><callEventType>callStarted</callEventType>\n<conversationStartTime>11/11/2026 06:38:08</conversationStartTime>\n<conversationUrl>https://api.example/conv/d?i=1&amp;e=2</conversationUrl>\n<callId>bc</callId>";
        let c = channel_meeting(&m, content);
        assert_eq!(
            c.join_url,
            "https://teams.microsoft.com/l/meetup-join/19%3ax%40thread.tacv2/179?context=x"
        );
        assert_eq!(c.title, "");
        assert_eq!(c.started_at, "2026-11-11T06:38:08+00:00");
        assert_eq!(c.conversation_url, "https://api.example/conv/d?i=1&e=2");
        assert_eq!(c.linked_root, "");
        let linked = serde_json::json!({"properties": {"linkedRootMessageId": "1794373384701"}});
        assert_eq!(channel_meeting(&linked, "").linked_root, "1794373384701");
    }

    /// A scheduled channel meeting's post (as the chat service sent "OST
    /// TEST 265 channel meeting", ids shortened): its calendar card and
    /// the header's title; a cancelled one.
    #[test]
    fn reads_a_scheduled_meetings_post() {
        let meeting = serde_json::json!({
            "@type": "http://schema.skype.com/ScheduledMeetingCreated", "itemid": "1795503875866",
            "meetingJoinUrl": "https://teams.microsoft.com/l/meetup-join/19%3ax%40thread.tacv2/1795503865770?context=x",
            "meetingtitle": "OST TEST 265 channel meeting", "organizerId": "4287e791",
            "scheduledmeetinginfo": {"endTime": "2026-11-24T18:30:00+00:00", "eventType": "Single", "iCalUid": "0400", "location": "Microsoft Teams Meeting",
                                     "meetingType": 1, "startTime": "2026-11-24T18:00:00+00:00", "templateDetails": null},
            "tenantId": "t"
        });
        let m = serde_json::json!({"id": "1795503865770", "messagetype": "RichText/Html", "content": "<p>Channel meeting</p>",
                                   "properties": {"meeting": meeting.to_string()}});
        let v = super::message_view(&m, "8:orgid:me", "Me").unwrap();
        assert_eq!(v.meeting_title, "OST TEST 265 channel meeting");
        let s = v.scheduled_meeting.unwrap();
        assert_eq!(
            (s.title.as_str(), s.start.as_str(), s.end.as_str()),
            (
                "OST TEST 265 channel meeting",
                "2026-11-24T18:00:00+00:00",
                "2026-11-24T18:30:00+00:00"
            )
        );
        assert!(!s.cancelled && !s.recurring);
        assert_eq!(
            (
                s.organizer_id.as_str(),
                s.join_url
                    .starts_with("https://teams.microsoft.com/l/meetup-join/")
            ),
            ("4287e791", true)
        );
        let mut cancelled = meeting.clone();
        cancelled["scheduledmeetinginfo"]["isCancelled"] = serde_json::json!(true);
        cancelled["scheduledmeetinginfo"]["eventType"] = serde_json::json!("RecurringMaster");
        let m = serde_json::json!({"id": "1", "messagetype": "RichText/Html", "content": "<p>Cancelled</p>", "properties": {"meeting": cancelled.to_string()}});
        let s = super::message_view(&m, "", "")
            .unwrap()
            .scheduled_meeting
            .unwrap();
        assert!(s.cancelled && s.recurring);
        // A message without one has neither.
        let plain = super::message_view(
            &serde_json::json!({"id": "2", "messagetype": "RichText/Html", "content": "<p>x</p>"}),
            "",
            "",
        )
        .unwrap();
        assert!(plain.scheduled_meeting.is_none() && plain.meeting_title.is_empty());
    }

    /// A Meet now in a channel (as the chat service sent it in OST test
    /// channel, 2026-11-27, ids shortened): the call's root carries
    /// `properties.meeting` as ScheduledMeetingCreated with no title and
    /// the .NET zero date. Teams shows "Meeting in … ended" and no calendar
    /// card (its card needs a start after 1970), so OST has no card either
    /// (it showed "No title, Sunday, December 31, -0001").
    #[test]
    fn a_meet_now_posts_zero_date_has_no_meeting_card() {
        let meeting = serde_json::json!({
            "itemid": "1795757836944", "@type": "http://schema.skype.com/ScheduledMeetingCreated", "meetingtitle": null,
            "scheduledmeetinginfo": {"startTime": "0001-01-01T00:00:00", "endTime": "0001-01-01T00:00:00", "meetingType": 0,
                                     "isCopyRestrictionEnforced": false, "templateDetails": null},
            "tenantId": "t", "organizerId": "01c4860d",
            "meetingJoinUrl": "https://teams.microsoft.com/l/meetup-join/19%3ax%40thread.tacv2/1795757834064?context=x",
            "mcoIdentifier": null
        });
        let m = serde_json::json!({"id": "1795757834064", "messagetype": "Event/Call", "contenttype": "application/user+xml",
                                   "content": "<partlist alt =\"\"></partlist><callEventType>callStarted</callEventType>\n<callId>d407bb5e</callId>\n",
                                   "properties": {"meeting": meeting.to_string()}});
        let v = super::message_view(&m, "8:orgid:me", "Me").unwrap();
        assert!(v.scheduled_meeting.is_none(), "{:?}", v.scheduled_meeting);
        assert!(v.meeting_title.is_empty());
        // The epoch itself, a start Teams can't read, or none: no card.
        for start in [
            serde_json::json!("1970-01-01T00:00:00Z"),
            serde_json::json!("not a date"),
            serde_json::Value::Null,
        ] {
            let mut x = meeting.clone();
            x["scheduledmeetinginfo"]["startTime"] = start;
            assert!(super::scheduled_meeting(&x).is_none());
        }
        // A real start keeps it.
        let mut x = meeting.clone();
        x["scheduledmeetinginfo"]["startTime"] = serde_json::json!("2026-11-27T05:37:10");
        let s = super::scheduled_meeting(&x).unwrap();
        assert_eq!(
            (s.title.as_str(), s.start.as_str()),
            ("", "2026-11-27T05:37:10+00:00")
        );
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod time_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn service_times_read_as_utc_rfc3339() {
        let t = |v: serde_json::Value| utc_time(Some(&v));
        assert_eq!(t(json!(1795190400000i64)), "2026-11-20T16:00:00+00:00");
        assert_eq!(t(json!(1795190400123i64)), "2026-11-20T16:00:00.123+00:00");
        assert_eq!(t(json!(-1i64)), "1969-12-31T23:59:59.999+00:00");
        assert_eq!(
            t(json!("2026-11-20T17:00:00+01:00")),
            "2026-11-20T16:00:00+00:00"
        );
        assert_eq!(
            t(json!("2026-11-20T11:00:00.5-05:00")),
            "2026-11-20T16:00:00.500+00:00"
        );
        assert_eq!(
            t(json!("2026-11-20T16:00:00.1234567Z")),
            "2026-11-20T16:00:00.123456700+00:00"
        );
        assert_eq!(
            t(json!("2026-11-20T16:00:00.123456Z")),
            "2026-11-20T16:00:00.123456+00:00"
        );
        // Bare UTC date-times, as some services write them.
        assert_eq!(
            t(json!("2026-11-20T16:00:00.1234567")),
            "2026-11-20T16:00:00.123456700+00:00"
        );
        assert_eq!(t(json!("2026-11-20T16:00:00")), "2026-11-20T16:00:00+00:00");
        assert_eq!(
            t(json!("2026-11-20T16:00:00.0Z")),
            "2026-11-20T16:00:00+00:00"
        );
        assert_eq!(t(json!("Nov 20")), "");
        assert_eq!(t(json!(true)), "");
        assert_eq!(utc_time(None), "");
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod review_m9_tests {
    use super::*;

    #[test]
    fn forward_without_note_keeps_reactions() {
        // M9a: a forward with no note of its own came back as a bare card,
        // dropping its reactions (and cards, media and edits).
        let m = serde_json::json!({
            "id": "1795000000001",
            "messagetype": "RichText/Html",
            "from": "https://x/contacts/8:orgid:x",
            "imdisplayname": "X",
            "content": "<blockquote itemtype=\"http://schema.skype.com/Forward\"><p>The original</p></blockquote>",
            "properties": {
                "originalMessageContext": {"originalSender": "8:orgid:y", "messageId": "1794000000000", "originalSentTime": 1794000000000_i64},
                "emotions": [{"key": "like", "users": [{"mri": "8:orgid:z", "time": 1, "value": "1"}]}],
            },
        });
        let v = view_of(&m, "8:orgid:me", "Me").unwrap();
        let f = v.forward.as_ref().unwrap();
        assert_eq!(f.text, "The original");
        assert_eq!(v.reactions.len(), 1);
        assert!(v.text.is_empty());
        // Nothing at all is still nothing.
        let mut empty = m.clone();
        empty["content"] = "".into();
        assert!(view_of(&empty, "8:orgid:me", "Me").is_none());
    }

    #[test]
    fn merge_pages_drops_resends_across_pages() {
        // M9b: a retried send whose two copies fall on different pages.
        let msg = |id: &str, cmid: &str| MessageView {
            id: id.into(),
            kind: "message".into(),
            sender_mri: "8:orgid:x".into(),
            client_message_id: cmid.into(),
            ..Default::default()
        };
        let older = vec![msg("100", "a"), msg("200", "b")];
        let newest = vec![msg("300", "b"), msg("400", "c")];
        let ids: Vec<String> = merge_pages(&older, newest)
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(ids, ["100", "300", "400"]);
    }

    #[test]
    fn ids_in_paths_are_encoded() {
        // M9c: chat, thread and message ids go into URL paths encoded.
        assert_eq!(
            crate::api::path_segment("19:a@thread.v2"),
            "19%3Aa%40thread.v2"
        );
        assert_eq!(crate::api::path_segment("1/2?x#y"), "1%2F2%3Fx%23y");
    }
}

#[cfg(test)]
#[path = "messages_net_tests.rs"]
mod net_tests;

#[cfg(test)]
#[path = "messages_event_text_tests.rs"]
mod event_text_tests;

#[cfg(test)]
#[path = "messages_names_net_tests.rs"]
mod names_net_tests;

#[cfg(test)]
#[path = "messages_more_text_tests.rs"]
mod more_text_tests;

#[cfg(test)]
#[path = "messages_compose_media_tests.rs"]
mod compose_media_kinds_tests;

#[cfg(test)]
#[path = "messages_edit_form_tests.rs"]
mod edit_form_tests;

#[cfg(test)]
#[path = "messages_sanitize_tests.rs"]
mod sanitize_tests;

#[cfg(test)]
#[path = "messages_reactors_net_tests.rs"]
mod reactors_net_tests;

/// A chat's newest messages as the chat service gives them (its first
/// page, newest first): what Teams reads for a chat it was told of while
/// pushes were lost (TASK-0707), so they can be handled as the pushes
/// would have been.
pub async fn first_page(client: &TeamsClient, chat_id: &str) -> Result<Vec<serde_json::Value>> {
    let url = messages_url(&client.chat_service_url(), chat_id, 20, None);
    let page: serde_json::Value = client
        .chat_get(&url)
        .await?
        .json()
        .await
        .context("Failed to parse messages response")?;
    Ok(page["messages"].as_array().cloned().unwrap_or_default())
}

/// A message from a chat's page as the chat service's `NewMessage` push
/// for it (the event Trouter would have brought), marked as read back
/// rather than pushed, in sign-in `session` ([`recovered_push_session`]).
pub fn as_new_message_push(chat_id: &str, message: &serde_json::Value, session: u64) -> String {
    let id = message["id"].as_str().unwrap_or_default();
    serde_json::json!({
        "type": "EventMessage",
        "resourceType": "NewMessage",
        "resourceLink": format!("https://notifications.skype.net/v1/users/ME/conversations/{chat_id}/messages/{id}"),
        "time": message["originalarrivaltime"].clone(),
        "resource": message,
        RECOVERED: session,
    })
    .to_string()
}

/// A chat's first page, read back after a message loss in sign-in
/// `session`, as the pushes the push handling takes (oldest first,
/// [`as_new_message_push`]). Their quiet messages (the AddMember the
/// chat service's lists leave out) are kept at once
/// ([`super::quiet_chats::note_pushed_in`]): the push handling keeps them
/// too, but later, and OST may close before then, once the chat no longer
/// counts as pending (Codex on #486).
pub fn recovered_pushes(
    chat_id: &str,
    messages: &[serde_json::Value],
    me: &str,
    session: u64,
) -> Vec<String> {
    let pushes: Vec<String> = messages
        .iter()
        .rev()
        .map(|m| as_new_message_push(chat_id, m, session))
        .collect();
    for push in &pushes {
        for (chat, m) in crate::event_hub::ChatPush::parse(push).quiet_messages() {
            super::quiet_chats::note_pushed_in(&chat, &m, me, session);
        }
    }
    pushes
}

/// The field [`as_new_message_push`] marks its pushes with (no push from
/// the service has it).
const RECOVERED: &str = "ostRecovered";

/// The sign-in session a push was read back in after a message loss
/// ([`as_new_message_push`]); None for a push from the service.
pub fn recovered_push_session(json: &str) -> Option<u64> {
    serde_json::from_str::<serde_json::Value>(json)
        .ok()
        .and_then(|v| v.get(RECOVERED).and_then(|r| r.as_u64()))
}
