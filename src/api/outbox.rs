// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Teams' chat send pipeline (docs/spec/send-pipeline.md):
//! - the optimistic message (Teams' "client lie");
//! - the POST, with its transport retries;
//! - error classification and Teams' failure texts;
//! - the per-conversation offline queue that replays failed sends.

use super::client::TeamsClient;
use super::messages::MessageView;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// An own message's send state (worker 18823 `rI`, as the UI sees it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SendState {
    Sending,
    Retrying,
    Error,
    Delivered,
}

/// A message being sent: the lie shown in the timeline and its queue entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Outgoing {
    /// The conversation, with `;messageid=<post>` for a channel reply.
    pub conversation_id: String,
    pub client_message_id: String,
    /// Teams HTML.
    pub content: String,
    pub display_name: String,
    pub sender_mri: String,
    pub compose_time: String,
    /// The lie's arrival time (epoch ms): `max(now, last message + 1)`.
    pub arrival_ms: i64,
    /// When it was first queued (the 48 h expiry counts from here).
    pub created_ms: i64,
    pub state: SendState,
    /// Teams' sendPipelineStatus (worker 16163 `Df`); drives the texts.
    pub pipeline_status: Option<String>,
    /// numberOfCrossSessionFailures.
    pub failures: u32,
    /// In the offline queue. A manual Retry is sent outside it.
    pub queued: bool,
    pub server_id: Option<String>,
    /// The message this one quotes (its card is already in `content`).
    #[serde(default)]
    pub quote: Option<super::messages::Quote>,
    /// Teams' delivery option: "" (standard), "high" or "urgent".
    #[serde(default)]
    pub importance: String,
    /// `properties.mentions` as Teams sends it (a JSON string, "[]" when
    /// none).
    #[serde(default)]
    pub mentions: String,
    /// A channel post's subject (an announcement's subheading).
    #[serde(default)]
    pub subject: String,
    /// An announcement's headline.
    #[serde(default)]
    pub title: String,
    /// An announcement's colour scheme ("0".."11"); none for other posts.
    #[serde(default)]
    pub banner_theme: Option<String>,
    /// An announcement's picture: the cropped PNG to upload, then its AMS
    /// object.
    #[serde(default)]
    pub banner_image: Option<BannerImage>,
    /// A Threads-layout reply sent to "Thread and channel": it also shows
    /// in the channel's conversation (Teams' `isSharedInMain`).
    #[serde(default)]
    pub shared_in_main: bool,
    /// A new message in a Threads-layout channel: the post fields without
    /// a post type (measured on winpc 2026-11-10, "OST TEST 85").
    #[serde(default)]
    pub threads_layout: bool,
    /// Media-store objects the message carries (Teams' `amsreferences`):
    /// a video clip's.
    #[serde(default)]
    pub ams_references: Vec<String>,
    /// Pasted pictures' BlurHash (Teams' `properties.blurHash`,
    /// `[{blurhash, imageId}]`); empty for none.
    #[serde(default)]
    pub blur_hash: Vec<(String, String)>,
    /// The first link's preview (Teams' `properties.links`), shown or
    /// removed in compose; None when there is none.
    #[serde(default)]
    pub url_preview: Option<super::url_preview::UrlPreview>,
    /// Compose had no preview yet for the message's first link: Teams
    /// fetches one as it sends (within 3 s), when previews are allowed.
    #[serde(default)]
    pub url_preview_on_send: bool,
    /// The first link's app card (Teams' app link unfurling), with its card
    /// id; sent as the card, or as its preview when collapsed.
    #[serde(default)]
    pub app_card: Option<(super::link_unfurl::AppCard, String)>,
    /// A card's messageBack text (Teams' BotMessageBack): sent as a `Text`
    /// message that isn't fanned out to bots (`skipfanouttobots`).
    #[serde(default)]
    pub bot_message_back: bool,
    /// A Loop component made in the compose box (Teams' FluidEmbedCard).
    #[serde(default)]
    pub loop_component: Option<LoopEmbed>,
    /// A channel post's Change permissions: "AuthorAndOwners" (You and
    /// moderators); "" for everyone (Teams then sends none).
    #[serde(default)]
    pub reply_permission: String,
    /// Post in other channels: the other channels the post goes to too
    /// (Teams then posts through its cross-post call).
    #[serde(default)]
    pub cross_post_channels: Vec<String>,
    /// A post or reply in a team's channel, as the desktop found it from
    /// the teams list: a legacy `@thread.skype` channel's id alone can't be
    /// told from a group chat's (`@thread.tacv2` ones need no mark).
    #[serde(default)]
    pub in_channel: bool,
    /// The device's own copies of what the message carries (a clip's
    /// recordings, its pasted pictures): deleted once it has gone, sent or
    /// out of the outbox, and never before (TASK-0995). Only files right
    /// in this profile's own folders for them are ever deleted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub local_files: Vec<String>,
}

/// The device copies of `gone` (messages sent or out of the outbox) that
/// no message still in it (`left`) names: deleted, each only when it is a
/// file right in one of this profile's folders for them.
fn release_local_files<'a>(gone: impl IntoIterator<Item = &'a Outgoing>, left: &[Outgoing]) {
    release_local_files_with(gone, left, &|p| {
        crate::private_fs::remove_account_file(p);
    });
}

fn release_local_files_with<'a>(
    gone: impl IntoIterator<Item = &'a Outgoing>,
    left: &[Outgoing],
    remove: &dyn Fn(&std::path::Path),
) {
    let named = |p: &str| {
        left.iter()
            .any(|o| o.state != SendState::Delivered && o.local_files.iter().any(|f| f == p))
    };
    for f in gone.into_iter().flat_map(|o| o.local_files.iter()) {
        if !named(f) {
            remove(std::path::Path::new(f.strip_prefix("file://").unwrap_or(f)));
        }
    }
}

/// A compose Loop component as the message carries it: its link (the
/// organization edit link with the component's `nav`) and the card's id.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LoopEmbed {
    pub component_url: String,
    pub card_client_id: String,
}

/// The message's FluidEmbedCard span (as Teams writes it after the text,
/// captured 2026-11-20, "OST TEST 85 loop component from Teams").
pub fn loop_embed_span(card_client_id: &str) -> String {
    format!(
        " \n        <span itemtype=\"http://schema.skype.com/FluidEmbedCard\" itemid=\"{card_client_id}\"></span>"
    )
}

/// `properties.cards` for a compose Loop component.
pub fn loop_embed_cards(l: &LoopEmbed) -> String {
    serde_json::json!([{
        "appId": "FluidEmbedCard",
        "cardClientId": l.card_client_id,
        "contentType": "application/vnd.microsoft.card.fluidEmbedCard",
        "content": { "componentUrl": l.component_url, "sourceType": "Compose" },
    }])
    .to_string()
}

/// An announcement banner's picture.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BannerImage {
    /// The local file (until it is uploaded).
    pub path: String,
    pub width: u32,
    pub height: u32,
    /// The AMS object and its view URL, once uploaded.
    pub id: String,
    pub src: String,
}

/// A new post in a channel (not a reply): Teams sends its post fields.
fn is_channel_post(o: &Outgoing) -> bool {
    let c = &o.conversation_id;
    (c.ends_with("@thread.tacv2") || o.in_channel) && !c.contains(";messageid=")
}

/// Teams' announcement banner card (`announcement-card-` and 32 hex): a
/// colour scheme, or a picture (Teams sends the crop as both images, with
/// appName "AnnouncementBanner").
fn banner_card(theme: &str, image: Option<&BannerImage>) -> String {
    let mut b = [0u8; 16];
    if getrandom::fill(&mut b).is_err() {
        b = (crate::clock::now_ns() as u128).to_le_bytes();
    }
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    let card = match image.filter(|i| !i.id.is_empty()) {
        Some(i) => {
            let img = serde_json::json!({ "src": i.src, "imageWidth": i.width, "imageHeight": i.height, "imageAltText": "", "id": i.id });
            serde_json::json!({
                "appId": "announcement-card",
                "appName": "AnnouncementBanner",
                "cardClientId": format!("announcement-card-{hex}"),
                "contentType": super::messages::ANNOUNCEMENT_BANNER,
                "content": { "imageData": { "origImage": img, "croppedImage": img } },
            })
        }
        None => serde_json::json!({
            "appId": "announcement-card",
            "cardClientId": format!("announcement-card-{hex}"),
            "contentType": super::messages::ANNOUNCEMENT_BANNER,
            "content": { "colorTheme": theme },
        }),
    };
    serde_json::json!([card]).to_string()
}

/// offlineActionsManagerDefaultCrossSessionRetries.
pub const MAX_CROSS_SESSION_RETRIES: u32 = 10;
/// offlineActionsManagerDefaultActionExpirationInMs (48 h).
pub const ACTION_EXPIRATION_MS: i64 = 172_800_000;
/// offlineActionsSyncStrategyRefreshIntervalInMs.
pub const REPLAY_INTERVAL: Duration = Duration::from_secs(600);
/// maxMessageContentSize: the composer refuses larger HTML (UTF-8 bytes).
pub const MAX_MESSAGE_CONTENT_SIZE: usize = 90_112;
/// The composer's text when content is over the limit.
pub const TOO_LARGE_TO_SEND: &str = "Message is too large to send.";
/// Where "Teams standards" in the spam failure text links (module 92099 `ne`).
pub const TEAMS_STANDARDS_URL: &str = "https://go.microsoft.com/fwlink/?linkid=2186905";

// chatService transport retry settings (prod defaults).
const MAX_RETRY_COUNT: u32 = 4;
const MIN_RETRY_INTERVAL_MS: u64 = 1000;
const EXPONENTIAL_DELAY_FACTOR: u64 = 2;
const MAX_RETRY_TIME_MS: u64 = 300_000;
const MAX_ENDPOINT_FALLBACK_COUNT: u32 = 3;
const MAX_NOT_AUTHORIZED_COUNT: u32 = 1;
/// Delivered lies are kept until the server copy shows, at most this long.
const DELIVERED_KEEP_MS: i64 = 600_000;

/// Teams' clientmessageid (770328 `sN`): two random 32-bit numbers in
/// decimal, joined and cut to 19 characters.
pub fn new_client_message_id() -> String {
    let mut b = [0u8; 8];
    if getrandom::fill(&mut b).is_err() {
        let n = crate::clock::now_ns() as u64;
        b = n.to_le_bytes();
    }
    let a = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let c = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
    format!("{a}{c}").chars().take(19).collect()
}

/// A lie's arrival time: never before the conversation's last message, so
/// it always sorts last.
pub fn lie_arrival(now_ms: i64, last_ms: Option<i64>) -> i64 {
    last_ms.map_or(now_ms, |l| now_ms.max(l + 1))
}

/// Retry counters across one POST's attempts.
#[derive(Debug, Default)]
pub struct Counts {
    endpoint_fallback: u32,
    not_authorized: u32,
}

/// A `Retry-After` header's seconds in milliseconds (a huge one
/// overflowed `s * 1000`, TASK-0456).
fn retry_after_ms(header: &str) -> Option<u64> {
    header
        .trim()
        .parse::<u64>()
        .ok()
        .map(|s| s.saturating_mul(1000))
}

/// Whether the transport tries again after attempt `attempt` (0-based) got
/// `status` (None: no reply), and after how long (worker 66704 `P`).
pub fn transport_retry(
    attempt: u32,
    status: Option<u16>,
    counts: &mut Counts,
    retry_after_ms: Option<u64>,
) -> Option<Duration> {
    if attempt >= MAX_RETRY_COUNT || retry_after_ms.is_some_and(|r| r > MAX_RETRY_TIME_MS) {
        return None;
    }
    let retry = match status {
        None | Some(429) => true,
        Some(502 | 503) => {
            counts.endpoint_fallback += 1;
            counts.endpoint_fallback <= MAX_ENDPOINT_FALLBACK_COUNT
        }
        Some(401) => {
            counts.not_authorized += 1;
            counts.not_authorized <= MAX_NOT_AUTHORIZED_COUNT
        }
        // Sends carry no If-Match, so 412 is retried.
        Some(412) => true,
        Some(404) => false,
        Some(s) => (500..=599).contains(&s),
    };
    if !retry {
        return None;
    }
    let delay =
        (MIN_RETRY_INTERVAL_MS * EXPONENTIAL_DELAY_FACTOR.pow(attempt)).min(MAX_RETRY_TIME_MS);
    Some(Duration::from_millis(
        delay.max(retry_after_ms.unwrap_or(0)),
    ))
}

/// Whether a failure ends the send or leaves it for a replay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Retryable,
    Terminal,
}

/// The inner error code of a chat-service error body
/// (`{"message":"<json>"}` with errorCode / errorSubCode / subCode).
fn sub_code(body: &str) -> Option<String> {
    let outer: serde_json::Value = serde_json::from_str(body).ok()?;
    let inner = match outer.get("message").and_then(|m| m.as_str()) {
        Some(s) => serde_json::from_str(s).unwrap_or(serde_json::Value::Null),
        None => outer.clone(),
    };
    ["subCode", "errorSubCode", "errorCode"]
        .iter()
        .find_map(|k| inner.get(*k).or_else(|| outer.get(*k)))
        .and_then(|v| v.as_str().map(str::to_string))
}

/// How a failed send ends, and its sendPipelineStatus (worker 16163 `E2`,
/// `Df`). `status` is None when no reply came.
pub fn classify(
    status: Option<u16>,
    body: &str,
    content_has_url: bool,
) -> (Failure, Option<String>) {
    let retryable_status = |s: u16| {
        matches!(
            s,
            429 | 401 | 412 | 500 | 502 | 503 | 504 | 507 | 509 | 511 | 599
        )
    };
    let Some(s) = status else {
        return (Failure::Retryable, Some("REJECT_HTTP_ERROR".into()));
    };
    let mut failure = if retryable_status(s) {
        Failure::Retryable
    } else {
        Failure::Terminal
    };
    let pipeline = match s {
        400 => match sub_code(body).as_deref() {
            Some("MessageSizeExceeded") => Some("MessageTooLong"),
            Some("InvalidQuotedMessage") => Some("QUOTED_MESSAGE_VALIDATION_FAILED"),
            Some("TenantExceedMessageLimit") => Some("TENANT_MESSAGE_SEND_LIMIT_EXCEEDED"),
            Some("MoeraOnlyTenantExceedMessageLimit") => {
                Some("MOERA_TENANT_MESSAGE_SEND_LIMIT_EXCEEDED")
            }
            Some("ThreadedChatNotEligibleForConversion") => {
                failure = Failure::Terminal;
                Some("THREADED_CHAT_NOT_ELIGIBLE_FOR_CONVERSION")
            }
            _ => None,
        },
        429 => Some("SERVICE_THROTTLED"),
        455 => Some("THREAD_READ_ONLY"),
        403 if content_has_url || body.contains("QuarantineURLsBlocked") => {
            Some("QUARANTINE_URLS_BLOCKED")
        }
        403 => Some("SPAM_MESSAGE_DETECTED"),
        404 => Some("CONVERSATION_DELETED"),
        s if s >= 500 && retryable_status(s) => Some("SERVICE_ISSUE_GENERIC"),
        _ => None,
    };
    (failure, pipeline.map(str::to_string))
}

/// The failed message's text (533020 `v`, send variant), in the app
/// language (the desktop adds "Report a problem" to the 404 text, which it
/// knows by the same translation).
pub fn failure_text(pipeline: Option<&str>) -> String {
    use crate::i18n::tr_id;
    match pipeline {
        Some("MessageTooLong") => {
            tr_id("Failed to send. Message too large.", "messaging:kcem7052n")
        }
        Some("CONVERSATION_DELETED") => tr_id(
            "Message didn't send. Check your connection or try again later.",
            "messaging:k15klm2m",
        ),
        Some("TENANT_MESSAGE_SEND_LIMIT_EXCEEDED" | "MOERA_TENANT_MESSAGE_SEND_LIMIT_EXCEEDED") => {
            tr_id("Message limit reached", "messaging:kbk4x8bad")
        }
        Some("SPAM_MESSAGE_DETECTED") => {
            "This message might not meet Teams standards. Edit it, and try again.".into()
        }
        Some("QUARANTINE_URLS_BLOCKED") => tr_id(
            "You can't send links in this message until the invite is accepted.",
            "messaging:ksqxfhn0",
        ),
        Some("THREADED_CHAT_NOT_ELIGIBLE_FOR_CONVERSION") => tr_id(
            "This chat doesn't support threading yet.",
            "messaging:kqnrat5b",
        ),
        _ => tr_id("Failed to send.", "messaging:kmkig6iv"),
    }
}

/// The pending icon's tooltip (533020 `u`), in the app language.
pub fn pending_tooltip(state: SendState, pipeline: Option<&str>) -> String {
    use crate::i18n::tr_id;
    if state == SendState::Sending {
        return tr_id("Sending...", "messaging:kcoyozfhd");
    }
    match pipeline {
        Some("REJECT_HTTP_ERROR") => tr_id(
            "Retrying... Message delayed due to connection issues. Please check your network.",
            "messaging:k39ouat4l",
        ),
        Some("DEPENDENT_OAM_ACTION") => tr_id(
            "Waiting for another message action to complete. We'll send this soon.",
            "messaging:k892tawaq",
        ),
        Some("SERVICE_THROTTLED") => tr_id(
            "Retrying... You've reached the current limit. Please wait a moment.",
            "messaging:k3nvk42ug",
        ),
        Some("SERVICE_ISSUE_GENERIC") => tr_id(
            "The service is temporarily unavailable. We'll retry when it's back.",
            "messaging:k9evf3jg0",
        ),
        _ => tr_id("Retrying...", "messaging:k87q18ol3"),
    }
}

/// Whether a failed message offers Retry (318259 `canRetry`).
pub fn can_retry(pipeline: Option<&str>) -> bool {
    !matches!(
        pipeline,
        Some(
            "TENANT_MESSAGE_SEND_LIMIT_EXCEEDED"
                | "MOERA_TENANT_MESSAGE_SEND_LIMIT_EXCEEDED"
                | "THREAD_READ_ONLY"
                | "FILE_UPLOAD_FAILED"
                | "THREADED_CHAT_NOT_ELIGIBLE_FOR_CONVERSION"
        )
    )
}

fn iso(ms: i64) -> String {
    crate::clock::iso_ms(crate::clock::from_ms(ms).unwrap_or_default())
}

/// The POST body: the whole lie, as Teams sends it (§7).
pub fn post_body(o: &Outgoing) -> serde_json::Value {
    let mut body = serde_json::json!({
        "id": "-1",
        "type": "Message",
        "conversationid": o.conversation_id,
        "conversationLink": format!("blah/{}", o.conversation_id),
        "from": o.sender_mri,
        "fromUserId": o.sender_mri,
        "composetime": o.compose_time,
        "originalarrivaltime": iso(o.arrival_ms),
        "content": match &o.app_card {
            Some((c, id)) if !c.collapsed => format!("{}{}", o.content, super::link_unfurl::inline_span(id)),
            _ => o.content.clone(),
        },
        "messagetype": "RichText/Html",
        "contenttype": "Text",
        "imdisplayname": o.display_name,
        "clientmessageid": o.client_message_id,
        "callId": "",
        "state": 0,
        "version": "0",
        "amsreferences": o.ams_references,
        "properties": {
            "importance": o.importance,
            "cards": "[]",
            "links": super::url_preview::links_property(o.url_preview.as_ref()),
            "mentions": if o.mentions.is_empty() { "[]".to_string() } else { o.mentions.clone() },
            "onbehalfof": null,
            "files": "[]",
            "formatVariant": "TEAMS",
        },
    });
    if !o.blur_hash.is_empty() {
        let list: Vec<serde_json::Value> = o
            .blur_hash
            .iter()
            .map(|(h, id)| serde_json::json!({ "blurhash": h, "imageId": id }))
            .collect();
        body["properties"]["blurHash"] = serde_json::Value::Array(list).to_string().into();
    }
    if let Some(l) = &o.loop_component {
        body["content"] = format!(
            "{}{}",
            body["content"].as_str().unwrap_or_default(),
            loop_embed_span(&l.card_client_id)
        )
        .into();
        body["properties"]["cards"] = loop_embed_cards(l).into();
    }
    if o.bot_message_back {
        body["messagetype"] = "Text".into();
        body["properties"]["skipfanouttobots"] = true.into();
    }
    // An app's link card (OST TEST 168a/b): the card in `cards` with the
    // preview turned off, or, collapsed, only its preview.
    if let Some((c, id)) = &o.app_card {
        let p = &mut body["properties"];
        let preview = c.preview.clone().map(|pv| super::url_preview::UrlPreview {
            enabled: c.collapsed,
            ..pv
        });
        p["links"] = super::url_preview::links_property(preview.as_ref()).into();
        if !c.collapsed {
            p["cards"] = super::link_unfurl::cards_property(c, id).into();
        }
    }
    // qtdMsgs goes only with a quote (Teams adds it when quotedMessages is
    // not empty).
    if let Some(q) = &o.quote {
        body["properties"]["qtdMsgs"] = super::messages::quoted_messages_property(q).into();
    }
    // A channel post (Teams' post composer): subject, title, the banner
    // card for an announcement, policyViolation, and the post's type.
    if is_channel_post(o) {
        let p = &mut body["properties"];
        p["subject"] = o.subject.clone().into();
        p["title"] = if o.banner_theme.is_some() {
            o.title.clone()
        } else {
            String::new()
        }
        .into();
        p["policyViolation"] = serde_json::Value::Null;
        if !o.reply_permission.is_empty() && o.reply_permission != "Everyone" {
            p["replyPermission"] = o.reply_permission.clone().into();
        }
        if let Some(theme) = &o.banner_theme {
            p["cards"] = banner_card(theme, o.banner_image.as_ref()).into();
        }
        if let Some(i) = o.banner_image.as_ref().filter(|i| !i.id.is_empty()) {
            body["amsreferences"] = serde_json::json!([i.id]);
        }
        if !o.threads_layout {
            body["postType"] = if o.banner_theme.is_some() {
                "Announcement"
            } else {
                "Standard"
            }
            .into();
        }
        body["crossPostChannels"] = serde_json::json!([]);
    }
    // A channel reply (measured on winpc 2026-12-01, Teams 26304, "OST TEST
    // 420"): the channel as its conversation, the post fields, and the
    // thread it's in (replyChainId); the drafts service delivers a
    // scheduled reply by these. A Threads-layout reply also sent to the
    // channel (2026-11-10) adds isSharedInMain.
    if let Some((channel, root)) = o.conversation_id.split_once(";messageid=")
        && (channel.ends_with("@thread.tacv2") || o.in_channel)
    {
        body["conversationid"] = channel.into();
        let p = &mut body["properties"];
        p["subject"] = "".into();
        p["title"] = "".into();
        p["policyViolation"] = serde_json::Value::Null;
        if o.shared_in_main {
            p["isSharedInMain"] = true.into();
        }
        body["replyChainId"] = root.into();
        body["crossPostChannels"] = serde_json::json!([]);
    }
    body
}

/// One run of the POST, with the transport's retries.
#[derive(Debug, Clone, PartialEq)]
pub enum PostResult {
    /// `url_preview`: the preview found as it went (a send-time preview,
    /// `url_preview_on_send`), for the message shown until the service's
    /// copy is read.
    Delivered {
        id: String,
        arrival_ms: i64,
        url_preview: Option<super::url_preview::UrlPreview>,
    },
    Failed {
        status: Option<u16>,
        body: String,
    },
}

/// Whether `client` is signed in as the account that wrote `o` (its
/// `sender_mri`, as [`crate::identity::AccountIdentity::same_account`]
/// tells: case aside, MRI or bare object ID, a personal account's cid form
/// or Skype ID). Only a sure yes sends; a message with no sender recorded,
/// or a sign-in whose identity isn't known, goes as before.
/// `Some(true)` sends; `Some(false)` is another account's; `None` can't be
/// told yet (a personal account whose Skype ID this sign-in doesn't know).
pub fn sent_as_writer(client: &TeamsClient, o: &Outgoing) -> Option<bool> {
    match client.identity() {
        Some(me) if !o.sender_mri.trim().is_empty() && !me.object_id.trim().is_empty() => {
            me.same_account(&o.sender_mri)
        }
        _ => Some(true),
    }
}

/// Why `o` isn't posted under this sign-in, if it isn't: another account's
/// is shown as not sent in its chat (Retry sends it once its own account
/// is signed in); one that can't be told yet waits, queued, for a replay
/// once the identity is known.
fn writer_refusal(client: &TeamsClient, o: &Outgoing) -> Option<PostResult> {
    let body = match sent_as_writer(client, o) {
        Some(true) => return None,
        Some(false) => {
            tracing::warn!("a message written under another account: not sent");
            NOT_THE_WRITER
        }
        None => {
            tracing::info!("a message whose writer can't be told yet: it waits");
            WRITER_NOT_TOLD_YET
        }
    };
    Some(PostResult::Failed {
        status: None,
        body: body.into(),
    })
}

/// The failure body of a message another account wrote.
pub const NOT_THE_WRITER: &str = "not the signed-in account's message";
/// The failure body of a message whose writer can't be told yet.
pub const WRITER_NOT_TOLD_YET: &str = "the signed-in account isn't known well enough yet";

impl Outbox {
    /// The senders of the messages kept here (queued, failed or sent), for
    /// a sign-in to tell whether they are another account's.
    pub fn senders(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .entries
            .lock()
            .unwrap()
            .iter()
            .map(|o| o.sender_mri.clone())
            .filter(|s| !s.trim().is_empty())
            .collect();
        v.sort();
        v.dedup();
        v
    }
}

/// The server id from the reply's `Location` (`…/messages/{id}`).
fn location_id(resp: &reqwest::Response) -> Option<String> {
    let loc = resp.headers().get("location")?.to_str().ok()?;
    let id = loc.trim_end_matches('/').rsplit('/').next()?;
    (!id.is_empty()).then(|| id.split('?').next().unwrap_or(id).to_string())
}

/// POST the message, retrying as Teams' transport does.
pub async fn post(o: &Outgoing) -> PostResult {
    let mut client = match TeamsClient::new().await {
        Ok(c) => c,
        Err(_) => {
            return PostResult::Failed {
                status: None,
                body: String::new(),
            };
        }
    };
    // Only as the account that wrote it (0.6.1): a message queued or failed
    // under another sign-in waits for that account (a Retry too).
    if let Some(refused) = writer_refusal(&client, o) {
        return refused;
    }
    // Teams' send-time preview (URLPreviewSerializer): the first link,
    // within postSendTimeoutInMs (3 s).
    let filled;
    let o = if o.url_preview.is_none() && o.url_preview_on_send {
        let found = match super::url_preview::first_link(&o.content) {
            Some(link) => tokio::time::timeout(
                std::time::Duration::from_secs(3),
                super::url_preview::fetch(&client, &link),
            )
            .await
            .ok()
            .and_then(|r| r.ok())
            .flatten(),
            None => None,
        };
        filled = Outgoing {
            url_preview: found,
            ..o.clone()
        };
        &filled
    } else {
        o
    };
    // Teams unmutes and resurfaces a meeting chat you send in (TASK-0894):
    // its time taken now, its writes once this post is over (whichever way
    // it returns), never in the message's way.
    let mut wake = super::meeting_wake::SendWake::before(&o.conversation_id)
        .map(|w| w.start_when_dropped(&client));
    let body = post_body(o);
    // A post for other channels too (captured 2026-11-24, "OST TEST 265
    // post edit"): Teams' cross-post call with the same message, less its
    // crossPostChannels; the reply names the post in its channel.
    if !o.cross_post_channels.is_empty() && is_channel_post(o) {
        let mut m = body.clone();
        if let Some(obj) = m.as_object_mut() {
            obj.remove("crossPostChannels");
        }
        return match super::messages::new_cross_post(
            &client,
            &m,
            &o.conversation_id,
            &o.cross_post_channels,
        )
        .await
        {
            Ok(id) if !id.is_empty() => PostResult::Delivered {
                id,
                arrival_ms: o.arrival_ms,
                url_preview: o.url_preview.clone(),
            },
            Ok(_) => PostResult::Failed {
                status: Some(500),
                body: "InvalidResponse".into(),
            },
            Err(e) => PostResult::Failed {
                status: None,
                body: format!("{e:#}"),
            },
        };
    }
    let mut counts = Counts::default();
    let mut attempt = 0;
    let mut created = false;
    loop {
        // (Again before each POST: a 401's renewal takes the tokens signed
        // in now, which may be another account's. Then the meeting chat's
        // writes don't go either.)
        if let Some(refused) = writer_refusal(&client, o) {
            if let Some(w) = wake.as_mut() {
                w.cancel();
            }
            return refused;
        }
        let url = format!(
            "{}/v1/users/ME/conversations/{}/messages",
            client.chat_service_url(),
            super::path_segment(&o.conversation_id)
        );
        let reply = client
            .chat_post_unchecked(&url, &body, &[("x-ms-request-priority", "0")])
            .await;
        let (status, retry_after, text) = match reply {
            Ok(resp) if resp.status().is_success() => {
                let id = location_id(&resp);
                let v: serde_json::Value = resp.json().await.unwrap_or_default();
                let arrival_ms = v
                    .get("OriginalArrivalTime")
                    .and_then(|t| t.as_i64())
                    .unwrap_or(o.arrival_ms);
                return match id {
                    Some(id) => PostResult::Delivered {
                        id,
                        arrival_ms,
                        url_preview: o.url_preview.clone(),
                    },
                    // No id: Teams' InvalidResponse.
                    None => PostResult::Failed {
                        status: Some(500),
                        body: "InvalidResponse".into(),
                    },
                };
            }
            Ok(resp) => {
                let status = resp.status().as_u16();
                let retry_after = resp
                    .headers()
                    .get("retry-after")
                    .and_then(|h| h.to_str().ok())
                    .and_then(retry_after_ms);
                (
                    Some(status),
                    retry_after,
                    resp.text().await.unwrap_or_default(),
                )
            }
            Err(_) => (None, None, String::new()),
        };
        // A new 1:1 chat (opened with someone you've never chatted with)
        // doesn't exist until its first message: Teams creates it then
        // (createThread with a fixed, unique roster) and sends into it.
        if status == Some(404)
            && !created
            && let Some(other) = one_on_one_other(&o.conversation_id, &o.sender_mri)
        {
            created = true;
            match super::chat::ensure_one_on_one_chat(&client, &o.sender_mri, &other).await {
                Ok(_) => {
                    tracing::info!("created the new 1:1 chat for its first message");
                    continue;
                }
                Err(e) => tracing::warn!("new 1:1 chat not created: {e:#}"),
            }
        }
        let Some(wait) = transport_retry(attempt, status, &mut counts, retry_after) else {
            return PostResult::Failed { status, body: text };
        };
        tokio::time::sleep(wait).await;
        if status == Some(401) {
            // The chat service refused the token: the one retry 401 gets
            // goes with a renewed one. TeamsClient::new alone renews only
            // a token near its expiry, so a token refused early (a session
            // rotated, the clock off) would be sent again as it was.
            if let Err(e) = crate::auth::oauth::refresh().await {
                tracing::warn!("token refresh after a refused send failed: {e:#}");
            }
            if let Ok(c) = TeamsClient::new().await {
                client = c;
                // (The meeting chat's writes with the renewed token too; the
                // writer check above comes first, before any of them.)
                if let Some(w) = wake.as_mut() {
                    w.renewed(&client);
                }
            }
        }
        attempt += 1;
    }
}

/// On a replay, whether the message already arrived (worker 68245 `Ko`):
/// its server id and arrival time.
async fn delivered_copy(o: &Outgoing) -> Option<(String, i64)> {
    let client = TeamsClient::new().await.ok()?;
    let url = format!(
        "{}/v1/users/ME/conversations/{}/messages?view=msnp24Equivalent&pageSize=50&startTime=1",
        client.chat_service_url(),
        super::path_segment(&o.conversation_id)
    );
    let v: serde_json::Value = client.chat_get(&url).await.ok()?.json().await.ok()?;
    v.get("messages")?.as_array()?.iter().find_map(|m| {
        let cmid = m.get("clientmessageid")?.as_str()?;
        let from = m.get("from")?.as_str()?;
        (cmid == o.client_message_id && from.ends_with(&o.sender_mri)).then(|| {
            let id = m.get("id")?.as_str()?.to_string();
            let at = id.parse().unwrap_or(o.arrival_ms);
            Some((id, at))
        })?
    })
}

/// The other person of a 1:1 chat the sender is in (`8:orgid:<oid>`), from
/// its id (`19:<oid>_<oid>@unq.gbl.spaces`).
fn one_on_one_other(conversation_id: &str, sender_mri: &str) -> Option<String> {
    let me = crate::identity::work_object_id(sender_mri)?;
    super::chat::other_member_oid(conversation_id, me).map(|o| crate::identity::work_user_mri(&o))
}

/// Plain text as Teams sends it: one paragraph, line breaks as `<br>`.
pub fn plain_html(text: &str) -> String {
    format!(
        "<p>{}</p>",
        super::chat::html_escape(text).replace('\n', "<br>")
    )
}

/// Whether HTML contains a link (Teams' URL check for 403s).
fn has_url(html: &str) -> bool {
    html.contains("http://") || html.contains("https://") || html.contains("www.")
}

/// The lie as a timeline item.
pub fn lie_view(o: &Outgoing) -> MessageView {
    let (quote, rest) = super::messages::split_quote(&o.content);
    let html = super::messages::sanitize_html(&rest);
    let (send_state, send_note) = match o.state {
        SendState::Sending | SendState::Retrying => (
            if o.state == SendState::Sending {
                "sending"
            } else {
                "retrying"
            },
            pending_tooltip(o.state, o.pipeline_status.as_deref()),
        ),
        SendState::Error => ("failed", failure_text(o.pipeline_status.as_deref())),
        SendState::Delivered => ("", String::new()),
    };
    MessageView {
        id: o
            .server_id
            .clone()
            .unwrap_or_else(|| o.client_message_id.clone()),
        client_message_id: o.client_message_id.clone(),
        kind: "message".into(),
        sender: o.display_name.clone(),
        sender_mri: o.sender_mri.clone(),
        time: iso(o.arrival_ms),
        mine: true,
        text: super::strip_html(&rest).trim().to_string(),
        quote,
        html,
        importance: o.importance.clone(),
        send_state: send_state.into(),
        send_note,
        can_retry: o.state == SendState::Error && can_retry(o.pipeline_status.as_deref()),
        subject: o.subject.clone(),
        announcement: o
            .banner_theme
            .as_ref()
            .map(|t| super::messages::Announcement {
                title: o.title.clone(),
                color_theme: t.clone(),
                image_url: o
                    .banner_image
                    .as_ref()
                    .map(|i| i.src.clone())
                    .unwrap_or_default(),
                image_width: o.banner_image.as_ref().map_or(0, |i| i.width),
                image_height: o.banner_image.as_ref().map_or(0, |i| i.height),
                image_local: o
                    .banner_image
                    .as_ref()
                    .map(|i| format!("file://{}", i.path))
                    .unwrap_or_default(),
                ..Default::default()
            }),
        // A channel reply goes under its post.
        root_id: o
            .conversation_id
            .split_once(";messageid=")
            .map(|(_, post)| post.to_string())
            .unwrap_or_default(),
        // Its link preview (from compose, or found as it went), as the
        // service's copy will carry it.
        url_preview: o.url_preview.clone().filter(|p| p.enabled && p.is_valid()),
        ..Default::default()
    }
}

/// Put a conversation's lies into its timeline, in arrival order. Lies the
/// server already has (same clientmessageid) are left out; their ids are
/// returned so the outbox can drop them.
pub fn merge_lies(timeline: &mut Vec<MessageView>, lies: &[Outgoing]) -> Vec<String> {
    let on_server: HashSet<String> = timeline
        .iter()
        .filter(|m| m.mine && !m.client_message_id.is_empty())
        .map(|m| m.client_message_id.clone())
        .collect();
    let mut arrived = Vec::new();
    for o in lies {
        if on_server.contains(&o.client_message_id) {
            arrived.push(o.client_message_id.clone());
            continue;
        }
        let at = o
            .server_id
            .as_deref()
            .and_then(|i| i.parse::<i64>().ok())
            .unwrap_or(o.arrival_ms);
        let pos = timeline
            .iter()
            .position(|m| m.id.parse::<i64>().is_ok_and(|id| id > at))
            .unwrap_or(timeline.len());
        timeline.insert(pos, lie_view(o));
    }
    arrived
}

/// Teams' offline action queue for sends, persisted to a file: a FIFO per
/// conversation, replayed at startup, on reconnect and every 10 minutes.
pub struct Outbox {
    entries: Mutex<Vec<Outgoing>>,
    path: Option<PathBuf>,
    running: Mutex<HashSet<String>>,
    /// Held while a snapshot is taken and written: saves land in the order
    /// their snapshots were taken, so the file never goes back to an
    /// older one.
    persist: Mutex<()>,
    changed: tokio::sync::watch::Sender<u64>,
}

fn now_ms() -> i64 {
    crate::clock::now_ms()
}

impl Outbox {
    /// Open the outbox stored at `path` (None: memory only). Messages that
    /// were in flight when OST stopped are replayed like Retrying ones.
    pub fn open(path: Option<PathBuf>) -> Arc<Self> {
        let mut entries: Vec<Outgoing> = path.as_deref().map(load).unwrap_or_default();
        let now = now_ms();
        let (old, kept): (Vec<Outgoing>, Vec<Outgoing>) = entries.into_iter().partition(|o| {
            o.state == SendState::Delivered && now - o.arrival_ms > DELIVERED_KEEP_MS
        });
        entries = kept;
        // (Sent messages' copies: deleted when they were sent, and again
        // here in case OST stopped first.)
        release_local_files(
            entries
                .iter()
                .filter(|o| o.state == SendState::Delivered)
                .chain(&old),
            &entries,
        );
        Arc::new(Self {
            entries: Mutex::new(entries),
            path,
            running: Mutex::new(HashSet::new()),
            persist: Mutex::new(()),
            changed: tokio::sync::watch::channel(0).0,
        })
    }

    /// Bumped on every change (watch it to redraw the timeline).
    pub fn changes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.changed.subscribe()
    }

    fn save_and_notify(&self) {
        if let Some(p) = &self.path {
            let _order = self.persist.lock().unwrap_or_else(|e| e.into_inner());
            let entries = self.entries.lock().unwrap().clone();
            let write = || -> Result<()> {
                // (Owner-only, atomic: a unique temporary file, synced and
                // renamed, so a crash or a second save never tears it.)
                crate::private_fs::write_private(p, &serde_json::to_vec(&entries)?)
                    .context("outbox write")
            };
            if let Err(e) = write() {
                tracing::warn!("outbox not saved: {e:#}");
            }
        }
        self.changed.send_modify(|n| *n += 1);
    }

    /// A conversation's lies, oldest first.
    pub fn for_conversation(&self, conversation_id: &str) -> Vec<Outgoing> {
        let mut v: Vec<Outgoing> = self
            .entries
            .lock()
            .unwrap()
            .iter()
            .filter(|o| {
                o.conversation_id == conversation_id
                    || o.conversation_id
                        .starts_with(&format!("{conversation_id};"))
            })
            .cloned()
            .collect();
        v.sort_by_key(|o| o.arrival_ms);
        v
    }

    fn update(&self, cmid: &str, f: impl FnOnce(&mut Outgoing)) {
        if let Some(o) = self
            .entries
            .lock()
            .unwrap()
            .iter_mut()
            .find(|o| o.client_message_id == cmid)
        {
            f(o);
        }
    }

    /// Send a new message: it shows at once (Sending) and is queued.
    pub fn submit(self: &Arc<Self>, o: Outgoing) {
        let conv = o.conversation_id.clone();
        self.entries.lock().unwrap().push(o);
        self.save_and_notify();
        self.run(conv);
    }

    /// Replay every conversation's queue (startup, reconnect, interval).
    pub fn replay(self: &Arc<Self>) {
        let convs: HashSet<String> = self
            .entries
            .lock()
            .unwrap()
            .iter()
            .filter(|o| o.queued && matches!(o.state, SendState::Sending | SendState::Retrying))
            .map(|o| o.conversation_id.clone())
            .collect();
        for c in convs {
            self.run(c);
        }
    }

    /// Retry a failed message (318259 `Ug`): same clientmessageid, arrival
    /// raised to last + 1, sent outside the offline queue.
    pub fn retry(self: &Arc<Self>, cmid: &str, last_ms: Option<i64>) {
        let mut found = None;
        self.update(cmid, |o| {
            if o.state == SendState::Error {
                o.state = SendState::Sending;
                o.pipeline_status = None;
                o.queued = false;
                o.arrival_ms = lie_arrival(now_ms(), last_ms);
                found = Some(o.clone());
            }
        });
        let Some(o) = found else { return };
        self.save_and_notify();
        let me = Arc::clone(self);
        tokio::spawn(async move {
            let result = post(&o).await;
            // Outside the queue, so a failure is final: back to Error,
            // where Retry is offered again. (Retrying, the queue's state,
            // would leave it where neither the queue nor Retry takes it.)
            me.settle(&o, result, true, false);
        });
    }

    /// Delete a failed message: local only (Teams makes no network call).
    pub fn delete(&self, cmid: &str) {
        if !self.remove_where(|o| o.client_message_id == cmid && o.state != SendState::Delivered) {
            self.save_and_notify();
        }
    }

    /// A message that went another way than the outbox (scheduled in
    /// Teams' drafts, or failed there for good): its device copies are
    /// deleted unless a message still in the outbox names them.
    pub fn release_files_of(&self, o: &Outgoing) {
        let left = self.entries.lock().unwrap().clone();
        release_local_files([o], &left);
    }

    /// Take the messages `gone` picks out of the outbox: saved without
    /// them first, then their device copies deleted, so a stop in between
    /// never leaves a message on disk whose files are gone. Whether any
    /// went (nothing is saved when none did).
    fn remove_where(&self, gone: impl Fn(&Outgoing) -> bool) -> bool {
        let (out, left) = {
            let mut entries = self.entries.lock().unwrap();
            let (out, kept): (Vec<Outgoing>, Vec<Outgoing>) = std::mem::take(&mut *entries)
                .into_iter()
                .partition(|o| gone(o));
            *entries = kept;
            (out, entries.clone())
        };
        if out.is_empty() {
            return false;
        }
        self.save_and_notify();
        release_local_files(&out, &left);
        true
    }

    /// Signing out: every message goes, queued, failed or sent, from
    /// memory and from the file, so nothing of this account is shown or
    /// sent again under the next one. A run already posting finds its
    /// message gone and stops (the account's tokens went first).
    pub fn clear(&self) {
        if !self.remove_where(|_| true) {
            self.save_and_notify();
        }
    }

    /// The server copies of these messages are in the timeline: drop them.
    pub fn arrived(&self, cmids: &[String]) {
        if cmids.is_empty() {
            return;
        }
        self.remove_where(|o| cmids.contains(&o.client_message_id));
    }

    /// Record a run's outcome. Returns whether the queue may go on.
    fn settle(&self, o: &Outgoing, result: PostResult, final_retry: bool, expired: bool) -> bool {
        match result {
            PostResult::Delivered {
                id,
                arrival_ms,
                url_preview,
            } => {
                self.update(&o.client_message_id, |e| {
                    e.state = SendState::Delivered;
                    e.server_id = Some(id);
                    e.arrival_ms = arrival_ms;
                    // A preview found as it went shows at once (a notes
                    // chat gets no push of your own message to reload it).
                    if url_preview.is_some() {
                        e.url_preview = url_preview;
                    }
                    e.queued = false;
                    e.pipeline_status = None;
                });
                // Sent: its device copies are done with, once it's saved
                // as sent (a stop in between never leaves it to be sent
                // again without them).
                self.save_and_notify();
                let left = self.entries.lock().unwrap().clone();
                release_local_files(
                    left.iter()
                        .filter(|e| e.client_message_id == o.client_message_id),
                    &left,
                );
                true
            }
            PostResult::Failed { status, body }
                if status.is_none() && body == WRITER_NOT_TOLD_YET =>
            {
                // Not a failure: queued as it was, for a replay once the
                // identity is known (not counted, not shown as failed).
                self.update(&o.client_message_id, |e| {
                    e.state = SendState::Retrying;
                    e.queued = true;
                });
                self.save_and_notify();
                false
            }
            PostResult::Failed { status, body } => {
                let (mut failure, pipeline) = classify(status, &body, has_url(&o.content));
                // Not this account's: not sent, shown so (not retried behind
                // the user's back).
                if status.is_none() && body == NOT_THE_WRITER {
                    failure = Failure::Terminal;
                }
                tracing::info!(
                    ?status,
                    ?pipeline,
                    terminal = failure == Failure::Terminal,
                    "message send failed"
                );
                self.update(&o.client_message_id, |e| {
                    e.failures += 1;
                    e.pipeline_status = pipeline;
                    // An expired action is not replayed again: it fails
                    // (so Retry, which takes failed messages, can send it).
                    if failure == Failure::Terminal || final_retry || expired {
                        e.state = SendState::Error;
                        e.queued = false;
                    } else {
                        e.state = SendState::Retrying;
                    }
                });
                self.save_and_notify();
                failure == Failure::Terminal || final_retry || expired
            }
        }
    }

    /// Run a conversation's queue head-first until it empties or a
    /// message must wait for a replay.
    fn run(self: &Arc<Self>, conv: String) {
        if !self.running.lock().unwrap().insert(conv.clone()) {
            return;
        }
        let me = Arc::clone(self);
        tokio::spawn(async move {
            // Frees the conversation however the run ends, a panic or a
            // cancelled task included, so its queue isn't stuck behind a
            // run that is gone.
            let mut guard = RunGuard {
                outbox: Arc::clone(&me),
                conv: conv.clone(),
                armed: true,
            };
            loop {
                // The queue is found empty and the run ends under one lock
                // on `running`: a message submitted meanwhile either is
                // seen here or starts a run of its own (no lost wakeup).
                let head = {
                    let mut running = me.running.lock().unwrap();
                    let head = me.queue_head(&conv);
                    if head.is_none() {
                        running.remove(&conv);
                        guard.armed = false;
                    }
                    head
                };
                let Some(head) = head else { return };
                if head.failures > MAX_CROSS_SESSION_RETRIES {
                    // (Failed for good: Retry takes it from here.)
                    me.update(&head.client_message_id, |e| {
                        e.queued = false;
                        e.state = SendState::Error;
                    });
                    me.save_and_notify();
                    continue;
                }
                let final_retry = head.failures == MAX_CROSS_SESSION_RETRIES;
                let expired = now_ms() - head.created_ms > ACTION_EXPIRATION_MS;
                me.update(&head.client_message_id, |e| e.state = SendState::Sending);
                me.save_and_notify();
                // A replay first checks whether the message already arrived.
                let copy = if head.failures > 0 {
                    delivered_copy(&head).await
                } else {
                    None
                };
                let result = match copy {
                    Some((id, arrival_ms)) => PostResult::Delivered {
                        id,
                        arrival_ms,
                        url_preview: None,
                    },
                    None => post(&head).await,
                };
                let delivered = matches!(result, PostResult::Delivered { .. });
                let go_on = me.settle(&head, result, final_retry, expired);
                if !delivered && !go_on {
                    break;
                }
            }
            // (The guard frees the conversation.)
            drop(guard);
        });
    }

    /// A conversation's next queued message, oldest first.
    fn queue_head(&self, conv: &str) -> Option<Outgoing> {
        self.entries
            .lock()
            .unwrap()
            .iter()
            .filter(|o| {
                o.conversation_id == conv
                    && o.queued
                    && matches!(o.state, SendState::Sending | SendState::Retrying)
            })
            .min_by_key(|o| o.arrival_ms)
            .cloned()
    }
}

/// A conversation's run in [`Outbox::running`]: removed when the run's
/// task ends unless the run already removed it itself (then a newer run
/// may hold the entry).
struct RunGuard {
    outbox: Arc<Outbox>,
    conv: String,
    armed: bool,
}

impl Drop for RunGuard {
    fn drop(&mut self) {
        if self.armed {
            let mut running = match self.outbox.running.lock() {
                Ok(r) => r,
                Err(poisoned) => poisoned.into_inner(),
            };
            running.remove(&self.conv);
        }
    }
}

/// The outbox stored at `path`. A file that can't be read as one (cut short
/// by a crash in an older OST) is kept aside as `<name>.bad` rather than
/// overwritten by the next save, and the outbox starts empty.
fn load(path: &std::path::Path) -> Vec<Outgoing> {
    let Ok(bytes) = std::fs::read(path) else {
        return Vec::new();
    };
    match serde_json::from_slice(&bytes) {
        Ok(v) => v,
        Err(e) => {
            let aside = path.with_extension("json.bad");
            tracing::warn!("outbox unreadable ({e}); kept as {}", aside.display());
            let _ = std::fs::rename(path, &aside);
            crate::private_fs::make_private(&aside);
            Vec::new()
        }
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn a_message_being_sent_shows_its_link_preview() {
        let mut o = Outgoing {
            conversation_id: "48:notes".into(),
            client_message_id: "1".into(),
            content: "<p><a href=\"https://example.com/a\">https://example.com/a</a></p>".into(),
            display_name: "Me".into(),
            sender_mri: "8:live:.cid.x".into(),
            compose_time: "2026-01-01T00:00:00.000Z".into(),
            arrival_ms: 1_767_225_600_000,
            created_ms: 0,
            state: SendState::Delivered,
            pipeline_status: None,
            failures: 0,
            queued: false,
            server_id: Some("1767225600000".into()),
            quote: None,
            importance: String::new(),
            mentions: String::new(),
            subject: String::new(),
            title: String::new(),
            banner_theme: None,
            banner_image: None,
            shared_in_main: false,
            threads_layout: false,
            ams_references: Vec::new(),
            blur_hash: Vec::new(),
            url_preview: None,
            url_preview_on_send: true,
            app_card: None,
            bot_message_back: false,
            loop_component: None,
            reply_permission: String::new(),
            cross_post_channels: Vec::new(),
            in_channel: false,
            local_files: Vec::new(),
        };
        assert!(lie_view(&o).url_preview.is_none());
        o.url_preview = Some(super::super::url_preview::UrlPreview {
            url: "https://example.com/a".into(),
            title: "Example".into(),
            description: "An example page".into(),
            enabled: true,
            ..Default::default()
        });
        assert_eq!(
            lie_view(&o).url_preview.map(|p| p.title).as_deref(),
            Some("Example")
        );
    }

    #[test]
    fn a_new_one_on_one_is_created_with_the_other_person() {
        let t2 = "9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5";
        let t3 = "01c4860d-5776-4b16-8736-6a739fcc8b34";
        let chat = format!("19:{t3}_{t2}@unq.gbl.spaces");
        assert_eq!(
            one_on_one_other(&chat, &format!("8:orgid:{t2}")),
            Some(format!("8:orgid:{t3}"))
        );
        assert_eq!(
            one_on_one_other(&chat, &format!("8:orgid:{t3}")),
            Some(format!("8:orgid:{t2}"))
        );
        // Not a 1:1, or not the sender's.
        assert_eq!(
            one_on_one_other("19:abc@thread.v2", &format!("8:orgid:{t2}")),
            None
        );
        assert_eq!(
            one_on_one_other(&chat, "8:orgid:4287e791-1b98-4963-8b94-281c50472683"),
            None
        );
    }

    #[test]
    fn client_message_ids_are_teams_shape() {
        for _ in 0..50 {
            let id = new_client_message_id();
            assert!(id.len() <= 19 && id.len() >= 2, "{id}");
            assert!(id.bytes().all(|b| b.is_ascii_digit()), "{id}");
        }
    }

    #[test]
    fn lies_sort_last() {
        assert_eq!(lie_arrival(1000, None), 1000);
        assert_eq!(lie_arrival(1000, Some(5000)), 5001);
        assert_eq!(lie_arrival(9000, Some(5000)), 9000);
    }

    #[test]
    fn transport_retries_as_teams() {
        let mut c = Counts::default();
        let d: Vec<u64> = (0..5)
            .map(|a| {
                transport_retry(a, None, &mut c, None)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0)
            })
            .collect();
        assert_eq!(d, vec![1000, 2000, 4000, 8000, 0]);
        let mut c = Counts::default();
        assert!(transport_retry(0, Some(404), &mut c, None).is_none());
        assert!(transport_retry(0, Some(413), &mut c, None).is_none());
        assert!(transport_retry(0, Some(500), &mut c, None).is_some());
        assert_eq!(
            transport_retry(0, Some(429), &mut c, Some(5000)),
            Some(Duration::from_millis(5000))
        );
        assert!(transport_retry(0, Some(429), &mut c, Some(400_000)).is_none());
        // A Retry-After too large to count in milliseconds (TASK-0456).
        assert_eq!(retry_after_ms(" 5 "), Some(5000));
        assert_eq!(retry_after_ms("18446744073709551615"), Some(u64::MAX));
        assert_eq!(retry_after_ms("18446744073709552"), Some(u64::MAX));
        assert!(
            transport_retry(0, Some(429), &mut c, retry_after_ms("18446744073709552")).is_none()
        );
        let mut c = Counts::default();
        assert!(transport_retry(0, Some(401), &mut c, None).is_some());
        assert!(transport_retry(1, Some(401), &mut c, None).is_none());
        let mut c = Counts::default();
        assert!((0..3).all(|a| transport_retry(a, Some(503), &mut c, None).is_some()));
        assert!(transport_retry(3, Some(502), &mut c, None).is_none());
    }

    #[test]
    fn failures_read_as_teams_words_them() {
        let big = r#"{"message":"{\"subCode\":\"MessageSizeExceeded\"}"}"#;
        let (f, p) = classify(Some(400), big, false);
        assert_eq!(
            (f, failure_text(p.as_deref()).as_str()),
            (Failure::Terminal, "Failed to send. Message too large.")
        );
        let (f, p) = classify(Some(413), "", false);
        assert_eq!(
            (f, failure_text(p.as_deref()).as_str()),
            (Failure::Terminal, "Failed to send.")
        );
        let (f, p) = classify(Some(404), "", false);
        assert_eq!(
            (f, failure_text(p.as_deref()).as_str()),
            (
                Failure::Terminal,
                "Message didn't send. Check your connection or try again later."
            )
        );
        let (f, p) = classify(None, "", false);
        assert_eq!(f, Failure::Retryable);
        assert_eq!(
            pending_tooltip(SendState::Retrying, p.as_deref()),
            "Retrying... Message delayed due to connection issues. Please check your network."
        );
        let (f, p) = classify(Some(503), "", false);
        assert_eq!(
            (f, p.as_deref()),
            (Failure::Retryable, Some("SERVICE_ISSUE_GENERIC"))
        );
        let (_, p) = classify(Some(403), "", true);
        assert_eq!(p.as_deref(), Some("QUARANTINE_URLS_BLOCKED"));
        let (_, p) = classify(Some(455), "", false);
        assert!(!can_retry(p.as_deref()));
    }

    #[test]
    fn the_post_body_is_teams_lie() {
        let o = Outgoing {
            conversation_id: "19:a_b@unq.gbl.spaces".into(),
            client_message_id: "123".into(),
            content: "<p>hi</p>".into(),
            display_name: "Me".into(),
            sender_mri: "8:orgid:x".into(),
            compose_time: "2026-01-01T00:00:00.000Z".into(),
            arrival_ms: 1_767_225_600_000,
            created_ms: 0,
            state: SendState::Sending,
            pipeline_status: None,
            failures: 0,
            queued: true,
            server_id: None,
            quote: None,
            importance: "high".into(),
            mentions: String::new(),
            subject: String::new(),
            title: String::new(),
            banner_theme: None,
            banner_image: None,
            shared_in_main: false,
            threads_layout: false,
            ams_references: Vec::new(),
            blur_hash: Vec::new(),
            url_preview: None,
            url_preview_on_send: false,
            app_card: None,
            bot_message_back: false,
            loop_component: None,
            reply_permission: String::new(),
            cross_post_channels: Vec::new(),
            in_channel: false,
            local_files: Vec::new(),
        };
        // An app's link card as Teams sent it (OST TEST 168a), and collapsed
        // as its preview (OST TEST 168b).
        let card = super::super::link_unfurl::AppCard {
            url: "https://en.wikipedia.org/wiki/Lighthouse".into(),
            app_id: "25492237-70ef-4c56-a36e-dd3405edd40e".into(),
            app_name: "Wikipedia Search".into(),
            content_type: "application/vnd.microsoft.card.thumbnail".into(),
            content: serde_json::json!({ "title": "Lighthouse" }),
            preview: Some(super::super::url_preview::UrlPreview {
                url: "https://en.wikipedia.org/wiki/Lighthouse".into(),
                title: "Lighthouse".into(),
                description: "A lighthouse is a tower".into(),
                thumbnail: "https://us-prod.asyncgw.teams.microsoft.com/urlp/v1/url/content?url=x"
                    .into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let id = "app-preview-card-ps45fbccde1d5f4f9ab44e0e070576b49f".to_string();
        let with = Outgoing {
            app_card: Some((card.clone(), id.clone())),
            ..o.clone()
        };
        let b = post_body(&with);
        assert!(
            b["content"]
                .as_str()
                .unwrap()
                .ends_with(&super::super::link_unfurl::inline_span(&id))
        );
        let cards: serde_json::Value =
            serde_json::from_str(b["properties"]["cards"].as_str().unwrap()).unwrap();
        assert_eq!(cards[0]["cardClientId"], id.as_str());
        let links: serde_json::Value =
            serde_json::from_str(b["properties"]["links"].as_str().unwrap()).unwrap();
        assert_eq!(links[0]["previewenabled"], false);
        assert_eq!(links[0]["preview"]["title"], "Lighthouse");
        let folded = Outgoing {
            app_card: Some((
                super::super::link_unfurl::AppCard {
                    collapsed: true,
                    ..card
                },
                id,
            )),
            ..o.clone()
        };
        let b = post_body(&folded);
        assert_eq!(b["content"], "<p>hi</p>");
        assert_eq!(b["properties"]["cards"], "[]");
        let links: serde_json::Value =
            serde_json::from_str(b["properties"]["links"].as_str().unwrap()).unwrap();
        assert_eq!(links[0]["previewenabled"], true);
        let b = post_body(&o);
        assert!(b.get("postType").is_none(), "chats have no post type");
        assert_eq!(b["properties"]["importance"], "high");
        assert_eq!(b["id"], "-1");
        assert_eq!(b["state"], 0);
        assert_eq!(b["contenttype"], "Text");
        assert_eq!(b["conversationLink"], "blah/19:a_b@unq.gbl.spaces");
        assert_eq!(b["originalarrivaltime"], "2026-01-01T00:00:00.000Z");
        assert_eq!(b["properties"]["formatVariant"], "TEAMS");
        assert!(b["properties"].get("isSharedInMain").is_none());
        assert!(b["properties"].get("qtdMsgs").is_none());
        // A Threads-layout reply sent to "Thread and channel".
        let shared = Outgoing {
            conversation_id: "19:c@thread.tacv2;messageid=1794312901896".into(),
            shared_in_main: true,
            ..o.clone()
        };
        let b = post_body(&shared);
        assert_eq!(b["properties"]["isSharedInMain"], true);
        assert_eq!(b["replyChainId"], "1794312901896");
        assert_eq!(b["crossPostChannels"], serde_json::json!([]));
        assert_eq!(b["properties"]["subject"], "");
        assert!(b.get("postType").is_none(), "a reply is not a post");
        // Any channel reply, as Teams sends it ("OST TEST 420"): the channel
        // as its conversation (the link keeps the thread), its thread,
        // the post fields, and not shared in the channel.
        let reply = Outgoing {
            shared_in_main: false,
            ..shared.clone()
        };
        let b = post_body(&reply);
        assert_eq!(b["conversationid"], "19:c@thread.tacv2");
        assert_eq!(
            b["conversationLink"],
            "blah/19:c@thread.tacv2;messageid=1794312901896"
        );
        assert_eq!(b["replyChainId"], "1794312901896");
        assert_eq!(b["crossPostChannels"], serde_json::json!([]));
        assert_eq!(b["properties"]["title"], "");
        assert_eq!(b["properties"]["policyViolation"], serde_json::Value::Null);
        assert!(b["properties"].get("isSharedInMain").is_none());
        // A new message in a Threads-layout channel ("OST TEST 85").
        let root = Outgoing {
            conversation_id: "19:c@thread.tacv2".into(),
            threads_layout: true,
            ams_references: Vec::new(),
            blur_hash: Vec::new(),
            url_preview: None,
            url_preview_on_send: false,
            app_card: None,
            bot_message_back: false,
            loop_component: None,
            reply_permission: String::new(),
            cross_post_channels: Vec::new(),
            in_channel: false,
            local_files: Vec::new(),
            ..o.clone()
        };
        let b = post_body(&root);
        assert!(
            b.get("postType").is_none(),
            "Threads-layout messages have no post type"
        );
        assert_eq!(b["properties"]["subject"], "");
        assert_eq!(b["properties"]["title"], "");
        assert_eq!(b["properties"]["policyViolation"], serde_json::Value::Null);
        assert_eq!(b["crossPostChannels"], serde_json::json!([]));
        assert_eq!(
            crate::api::path_segment("19:a@thread.v2;messageid=1"),
            "19%3Aa%40thread.v2%3Bmessageid%3D1"
        );

        let mut timeline = vec![MessageView {
            id: "100".into(),
            mine: false,
            ..Default::default()
        }];
        let arrived = merge_lies(&mut timeline, std::slice::from_ref(&o));
        assert!(arrived.is_empty());
        assert_eq!(timeline.last().unwrap().send_state, "sending");
        let mut with_copy = vec![MessageView {
            id: "200".into(),
            mine: true,
            client_message_id: "123".into(),
            ..Default::default()
        }];
        assert_eq!(merge_lies(&mut with_copy, &[o]), vec!["123".to_string()]);
        assert_eq!(with_copy.len(), 1);
    }

    #[test]
    fn channel_posts_carry_teams_post_fields() {
        // Teams' captured posts (OST TEST 74 / 75 on winpc, 2026-11-09).
        let mut o = Outgoing {
            conversation_id: "19:x@thread.tacv2".into(),
            client_message_id: "1".into(),
            content: "<p>OST TEST 75 body</p>".into(),
            display_name: "Me".into(),
            sender_mri: "8:orgid:x".into(),
            compose_time: "2026-01-01T00:00:00.000Z".into(),
            arrival_ms: 0,
            created_ms: 0,
            state: SendState::Sending,
            pipeline_status: None,
            failures: 0,
            queued: true,
            server_id: None,
            quote: None,
            importance: String::new(),
            mentions: String::new(),
            subject: "OST TEST 75 subject".into(),
            title: String::new(),
            banner_theme: None,
            banner_image: None,
            shared_in_main: false,
            threads_layout: false,
            ams_references: Vec::new(),
            blur_hash: Vec::new(),
            url_preview: None,
            url_preview_on_send: false,
            app_card: None,
            bot_message_back: false,
            loop_component: None,
            reply_permission: String::new(),
            cross_post_channels: Vec::new(),
            in_channel: false,
            local_files: Vec::new(),
        };
        let b = post_body(&o);
        assert_eq!(b["properties"]["subject"], "OST TEST 75 subject");
        assert_eq!(b["properties"]["title"], "");
        assert_eq!(b["properties"]["cards"], "[]");
        assert!(b["properties"]["policyViolation"].is_null());
        assert_eq!(b["postType"], "Standard");
        assert_eq!(b["crossPostChannels"], serde_json::json!([]));
        assert!(
            b["properties"].get("replyPermission").is_none(),
            "Everyone sends none"
        );
        // Change permissions ▸ You and moderators (OST TEST 265, captured
        // 2026-11-24).
        o.reply_permission = "AuthorAndOwners".into();
        assert_eq!(
            post_body(&o)["properties"]["replyPermission"],
            "AuthorAndOwners"
        );
        o.reply_permission = String::new();

        o.subject = "OST test subheading".into();
        o.title = "OST TEST 74 announcement".into();
        o.banner_theme = Some("0".into());
        let b = post_body(&o);
        assert_eq!(b["postType"], "Announcement");
        assert_eq!(b["properties"]["title"], "OST TEST 74 announcement");
        let cards: serde_json::Value =
            serde_json::from_str(b["properties"]["cards"].as_str().unwrap()).unwrap();
        assert_eq!(cards[0]["appId"], "announcement-card");
        assert_eq!(
            cards[0]["contentType"],
            "application/vnd.microsoft.teams.messaging-announcementBanner"
        );
        assert_eq!(
            cards[0]["content"],
            serde_json::json!({ "colorTheme": "0" })
        );
        let id = cards[0]["cardClientId"].as_str().unwrap();
        assert!(id.starts_with("announcement-card-") && id.len() == 18 + 32);
        // The lie shows the banner and the subheading.
        let v = lie_view(&o);
        assert_eq!(v.subject, "OST test subheading");
        assert_eq!(v.announcement.unwrap().title, "OST TEST 74 announcement");
        // What the server sends back reads the same.
        let props = serde_json::json!({ "subject": "OST test subheading", "title": "OST TEST 74 announcement",
            "cards": "[{\"appId\":\"announcement-card\",\"cardClientId\":\"announcement-card-4562c853dc2742fbb3759fa5ad7186d5\",\"contentType\":\"application/vnd.microsoft.teams.messaging-announcementBanner\",\"content\":{\"colorTheme\":\"0\"}}]" });
        let a = super::super::messages::announcement_from(Some(&props)).unwrap();
        assert_eq!(
            (a.title.as_str(), a.color_theme.as_str()),
            ("OST TEST 74 announcement", "0")
        );
        assert!(super::super::messages::property_cards(Some(&props)).is_empty());

        // A picture banner (Teams' OST TEST 78): the crop as both images,
        // appName, and the object in amsreferences.
        o.banner_image = Some(BannerImage {
            path: "/tmp/a.png".into(),
            width: 1317,
            height: 366,
            id: "0-wus-d12-9b36".into(),
            src: "https://us-api.asm.skype.com/v1/objects/0-wus-d12-9b36/views/imgpsh_fullsize"
                .into(),
        });
        let b = post_body(&o);
        assert_eq!(b["amsreferences"], serde_json::json!(["0-wus-d12-9b36"]));
        let cards: serde_json::Value =
            serde_json::from_str(b["properties"]["cards"].as_str().unwrap()).unwrap();
        assert_eq!(cards[0]["appName"], "AnnouncementBanner");
        let img = &cards[0]["content"]["imageData"]["croppedImage"];
        assert_eq!(img["imageWidth"], 1317);
        assert_eq!(img["id"], "0-wus-d12-9b36");
        assert_eq!(cards[0]["content"]["imageData"]["origImage"], *img);
        let a = super::super::messages::announcement_from(Some(
            &serde_json::json!({ "title": "t", "cards": b["properties"]["cards"] }),
        ))
        .unwrap();
        assert_eq!((a.image_width, a.image_height), (1317, 366));
        assert!(a.image_url.ends_with("/imgpsh_fullsize"));
    }

    #[test]
    fn a_messages_device_copies_go_only_once_nothing_unsent_names_them() {
        let with = |cmid: &str, state: SendState, files: &[&str]| {
            let mut o = queued("c", cmid);
            o.state = state;
            o.local_files = files.iter().map(|f| f.to_string()).collect();
            o
        };
        let gone = [with(
            "1",
            SendState::Delivered,
            &["/r/clip-1.mp4", "file:///p/a.png", "/p/shared.png"],
        )];
        let left = [
            with("2", SendState::Error, &["/p/shared.png"]),
            // (A sent one still shown names nothing that must stay.)
            with("3", SendState::Delivered, &["/r/clip-1.mp4"]),
        ];
        let removed = std::cell::RefCell::new(Vec::new());
        release_local_files_with(&gone, &left, &|p| {
            removed.borrow_mut().push(p.display().to_string())
        });
        assert_eq!(*removed.borrow(), ["/r/clip-1.mp4", "/p/a.png"]);
    }

    fn queued(conv: &str, cmid: &str) -> Outgoing {
        Outgoing {
            conversation_id: conv.into(),
            client_message_id: cmid.into(),
            content: "<p>hi</p>".into(),
            display_name: "Me".into(),
            sender_mri: "8:orgid:x".into(),
            compose_time: "2026-01-01T00:00:00.000Z".into(),
            arrival_ms: now_ms(),
            created_ms: now_ms(),
            state: SendState::Retrying,
            pipeline_status: None,
            failures: 0,
            queued: true,
            server_id: None,
            quote: None,
            importance: String::new(),
            mentions: String::new(),
            subject: String::new(),
            title: String::new(),
            banner_theme: None,
            banner_image: None,
            shared_in_main: false,
            threads_layout: false,
            ams_references: Vec::new(),
            blur_hash: Vec::new(),
            url_preview: None,
            url_preview_on_send: false,
            app_card: None,
            bot_message_back: false,
            loop_component: None,
            reply_permission: String::new(),
            cross_post_channels: Vec::new(),
            in_channel: false,
            local_files: Vec::new(),
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "ost-outbox-{name}-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4().simple()
        ));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// Saves from many threads at once (per-conversation runs, Retry and
    /// new sends) leave a whole file holding every message, owner-only.
    #[test]
    fn concurrent_saves_keep_every_message() {
        let dir = scratch("concurrent");
        let path = dir.join("outbox.json");
        let ob = Outbox::open(Some(path.clone()));
        let threads: Vec<_> = (0..8)
            .map(|t| {
                let ob = Arc::clone(&ob);
                std::thread::spawn(move || {
                    for i in 0..25 {
                        ob.entries
                            .lock()
                            .unwrap()
                            .push(queued(&format!("19:c{t}"), &format!("{t}-{i}")));
                        ob.save_and_notify();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let saved: Vec<Outgoing> = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved.len(), 200);
        assert_eq!(
            Outbox::open(Some(path.clone()))
                .entries
                .lock()
                .unwrap()
                .len(),
            200
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode =
                |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&path), 0o600);
            assert_eq!(mode(&dir), 0o700);
        }
        // No temporary file is left next to it.
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A file cut short isn't wiped by the next save: it's kept aside.
    #[test]
    fn an_unreadable_outbox_is_kept_aside() {
        let dir = scratch("torn");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("outbox.json");
        std::fs::write(&path, b"[{\"conversation_id\":\"19:a").unwrap();
        let ob = Outbox::open(Some(path.clone()));
        assert!(ob.entries.lock().unwrap().is_empty());
        let aside = dir.join("outbox.json.bad");
        assert_eq!(
            std::fs::read(&aside).unwrap(),
            b"[{\"conversation_id\":\"19:a"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Signing out empties the queue in memory and on disk: a replay
    /// then has nothing to send, and the file reopens empty.
    #[test]
    fn clear_forgets_every_message() {
        let dir = scratch("clear");
        let path = dir.join("outbox.json");
        let ob = Outbox::open(Some(path.clone()));
        ob.entries.lock().unwrap().push(queued("19:a", "1"));
        let mut failed = queued("19:b", "2");
        failed.state = SendState::Error;
        failed.queued = false;
        ob.entries.lock().unwrap().push(failed);
        ob.save_and_notify();
        let reopened = Outbox::open(Some(path.clone()));
        assert_eq!(reopened.entries.lock().unwrap().len(), 2);
        ob.clear();
        assert!(ob.for_conversation("19:a").is_empty());
        assert!(ob.for_conversation("19:b").is_empty());
        let reopened = Outbox::open(Some(path.clone()));
        assert!(reopened.entries.lock().unwrap().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// An expired message fails (Error, out of the queue) rather than
    /// staying Retrying where neither the queue nor Retry would take it.
    #[test]
    fn an_expired_message_fails_so_retry_takes_it() {
        let ob = Outbox::open(None);
        let o = queued("19:a", "1");
        ob.entries.lock().unwrap().push(o.clone());
        let failed = || PostResult::Failed {
            status: Some(503),
            body: String::new(),
        };
        // Not expired: it waits for a replay.
        assert!(!ob.settle(&o, failed(), false, false));
        assert_eq!(ob.for_conversation("19:a")[0].state, SendState::Retrying);
        assert!(ob.for_conversation("19:a")[0].queued);
        // Expired: it fails, and the queue goes on.
        assert!(ob.settle(&o, failed(), false, true));
        let e = &ob.for_conversation("19:a")[0];
        assert_eq!(e.state, SendState::Error);
        assert!(!e.queued);
    }

    /// One failed in more sessions than Teams retries also ends in Error,
    /// and the run ends (the conversation is free for the next send).
    #[tokio::test]
    async fn a_message_past_its_retries_fails_and_the_run_ends() {
        let ob = Outbox::open(None);
        let mut o = queued("19:a", "1");
        o.failures = MAX_CROSS_SESSION_RETRIES + 1;
        ob.entries.lock().unwrap().push(o);
        ob.run("19:a".into());
        for _ in 0..100 {
            if !ob.running.lock().unwrap().contains("19:a") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(!ob.running.lock().unwrap().contains("19:a"));
        let e = &ob.for_conversation("19:a")[0];
        assert_eq!(e.state, SendState::Error);
        assert!(!e.queued);
    }
}

#[cfg(test)]
#[path = "outbox_net_tests.rs"]
mod net_tests;

#[cfg(test)]
#[path = "outbox_more_tests.rs"]
mod more_tests;

#[cfg(test)]
#[path = "outbox_body_tests.rs"]
mod body_tests;
