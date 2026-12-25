// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! The Activity feed: Teams' `48:notifications` stream (a personal
//! account's is a thread of its own, see [`feed`]). Each message
//! carries a `properties.activity` record (what happened, who did it,
//! where, and a preview), which Teams words as "Randy reacted to your
//! message", "Missed call from Randy", and so on.
//!
//! Apps' activities (`msGraph`, Teams 26304's GraphActivityProcessor) are
//! worded by the app: its manifest's `activities.activityItems` entry for
//! the activity's subtype gives `templateText`, whose `{name}`s are filled
//! from the activity's `templateParameters` and `{actor}` with who did it;
//! the second line is the activity's `location` (custom text, a chat's
//! name or a channel), the picture the app's icon.

use anyhow::{Context, Result};

use super::client::TeamsClient;

/// One notification, ready to show.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct ActivityItem {
    pub id: String,
    /// "reaction", "mention", "tagMention", "reply", "missedCall", "voicemail",
    /// "addedToTeam", "teamShare", "app" (an app's activity), or the
    /// service's own type for anything else.
    pub kind: String,
    /// The headline, as Teams words it.
    pub title: String,
    /// Message preview (may be empty).
    pub preview: String,
    /// The message was deleted: the preview is Teams' "This message has
    /// been deleted.", which it shows in italics.
    pub deleted: bool,
    /// "In chat with you", "OST call", a chat's or team's name, an app's own
    /// text (which can hold Teams' `<DateTimeRange>…` markup: Theme.qml's
    /// activityPlace words it) …
    pub context: String,
    /// A channel's name after its team (`context`), Teams' "Team > Channel".
    pub channel: String,
    pub time: String,
    pub unread: bool,
    /// Who did it (MRI) and their name, for the picture.
    pub actor_mri: String,
    pub actor_name: String,
    /// Where to go: the chat or channel thread, and the message in it.
    pub thread_id: String,
    pub message_id: String,
    /// A channel's activity: the post it belongs to (its reply chain, or
    /// the message itself when that is the post), which Teams opens beside
    /// the feed as the post view (its channel L2, the message deep-linked).
    /// Empty elsewhere.
    pub reply_chain: String,
    /// The channel is in the threads layout (chatModalityType
    /// Conversational): the post view shows the thread as a chat.
    pub threaded: bool,
    /// For reactions: the emoji as text (for plain-text places).
    pub emoji: String,
    /// For reactions: Teams' emoticon (its client id: the service's `like`
    /// is the thumbs-up `yes`), which Teams shows on the picture.
    pub reaction: String,
    /// An app's activity: the app and its icon (Teams' picture for it).
    pub app_id: String,
    pub icon: String,
    /// An app's activity's link (its `customTapAction`).
    pub link: String,
    /// The service's `activityType` and `activitySubtype` (Teams' item
    /// menu turns notifications off by them: "Turn off all likes and
    /// reactions", "Turn off all channel and team mentions").
    pub activity_type: String,
    pub activity_subtype: String,
    /// An app's activity: the app's name (its "Turn off Calendar").
    pub app_name: String,
    /// `sourceThreadType`: "chat", "space" (a channel), "topic" …
    pub thread_type: String,
    /// The service's say on a banner (activityContext `displayBanner` /
    /// `displayBannerV2`: "true", "false", or "GNS" for your settings).
    pub display_banner: String,
    pub display_banner_v2: String,
    /// An app's activity: its `templateParameters` and `location`, as the
    /// service sent them (null when it has none). Kept whole: what a page
    /// opened from the item needs can be there and nowhere else (the
    /// calendar's update and its old time, TASK-0863).
    pub template_params: serde_json::Value,
    pub location: serde_json::Value,
    /// An app's activity: its whole `activityContext`, as the service sent
    /// it (null for anything else), for what the fields above don't name.
    pub activity_context: serde_json::Value,
    /// What the second pass (`resolve`) still needs.
    #[serde(skip)]
    pending: Option<Pending>,
}

/// The parts of an activity that need the app's manifest or the thread.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Pending {
    /// msGraph: the subtype, its `templateParameters` and `location`.
    app_subtype: Option<String>,
    params: serde_json::Value,
    location: serde_json::Value,
    /// A bot's app (its icon).
    source_app: String,
    /// A channel's activity: its team's name from the activity, and the
    /// thread to read the channel's name from.
    channel_thread: Option<String>,
    /// An @team or @channel mention: its title names the team or channel,
    /// known once the thread is read ("team" / "channel", in a thread).
    group_mention: Option<(&'static str, bool)>,
    /// Added to a team's thread: the channel wording and the thread's
    /// name, should the thread be a private channel's.
    added_to_channel: Option<(String, String)>,
    /// Made an owner, in a team's thread: Teams' private-channel wording
    /// (PromotedToAdminPrivateChannel), should the thread be a private
    /// channel's.
    promoted_private: Option<String>,
}

/// The newest notifications, newest first.
pub async fn feed(client: &TeamsClient, limit: usize) -> Result<Vec<ActivityItem>> {
    Ok(feed_page(client, limit, None).await?.0)
}

/// Teams keeps 30 days of Activity (its feed's retention): older
/// notifications aren't shown, and paging stops there.
pub const RETENTION_DAYS: i64 = 30;

/// One page of the feed, newest first, and the token of the page before
/// it (the chat service's `_metadata.backwardLink` syncState), while
/// there is one within Teams' 30 days. `sync`: the token of the page to
/// read (None: the newest).
pub async fn feed_page(
    client: &TeamsClient,
    limit: usize,
    sync: Option<&str>,
) -> Result<(Vec<ActivityItem>, Option<String>)> {
    let personal = client.is_personal();
    let sync_param = sync
        .map(|t| {
            format!(
                "&syncState={}",
                url::form_urlencoded::byte_serialize(t.as_bytes()).collect::<String>()
            )
        })
        .unwrap_or_default();
    let url = if personal {
        // Teams free keeps the feed in a thread of its own (`19:stream01_…`,
        // threadType streamofnotifications), made when the first activity
        // comes; its chat service serves it as `streams/notifications`
        // (teams.live.com's worker, 2026-11-28).
        format!(
            "{}/v1/users/ME/streams/notifications/messages?view=msnp24Equivalent|supportsMessageProperties|supportsExtendedHistory&pageSize={}&startTime=1{sync_param}",
            client.chat_service_url(),
            limit
        )
    } else {
        format!(
            "{}/v1/users/ME/conversations/48:notifications/messages?pageSize={}&view=msnp24Equivalent{sync_param}",
            client.chat_service_url(),
            limit
        )
    };
    let resp = if personal {
        // (no stream yet: nothing has happened to you)
        match client.chat_get(&url).await {
            Ok(r) => r,
            Err(e)
                if e.chain().any(|c| {
                    c.downcast_ref::<super::client::HttpError>()
                        .is_some_and(|h| h.status == 404)
                }) =>
            {
                return Ok((Vec::new(), None));
            }
            Err(e) => return Err(e),
        }
    } else {
        client.chat_get(&url).await?
    };
    let text = resp.text().await.context("Activity reply")?;
    if personal && let Some(id) = stream_of(&text) {
        note_personal_stream(&id);
    }
    let mut items = parse_feed_for(&text, client.self_mri().as_deref());
    let raw_count = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| v.get("messages").and_then(|m| m.as_array()).map(Vec::len))
        .unwrap_or(0);
    let more = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| v.get("_metadata").and_then(super::messages::backward_token));
    let cutoff = retention_cutoff(&crate::clock::now_iso_ms());
    let (kept, older) = within_retention(items, &cutoff);
    items = kept;
    if personal {
        name_personal_chats(&mut items);
    }
    resolve(client, &mut items).await;
    // (An empty page, or one that reached past the 30 days, is the end.)
    Ok((items, more.filter(|_| raw_count > 0 && !older)))
}

/// The oldest time Teams' feed shows: `RETENTION_DAYS` before `now` (ISO).
pub fn retention_cutoff(now_iso: &str) -> String {
    now_iso
        .parse::<jiff::Timestamp>()
        .map(|t| t - jiff::SignedDuration::from_hours(24 * RETENTION_DAYS))
        .map(|t| t.to_string())
        .unwrap_or_default()
}

/// The items within the 30 days, and whether any were older (the feed
/// reached its end there).
pub fn within_retention(items: Vec<ActivityItem>, cutoff: &str) -> (Vec<ActivityItem>, bool) {
    if cutoff.is_empty() {
        return (items, false);
    }
    let before = items.len();
    let kept: Vec<ActivityItem> = items
        .into_iter()
        .filter(|i| i.time.is_empty() || instant_at_or_after(&i.time, cutoff))
        .collect();
    let older = kept.len() < before;
    (kept, older)
}

/// `t` is at or after `cutoff` (both ISO instants; text that won't parse
/// counts as within).
fn instant_at_or_after(t: &str, cutoff: &str) -> bool {
    match (
        t.parse::<jiff::Timestamp>(),
        cutoff.parse::<jiff::Timestamp>(),
    ) {
        (Ok(a), Ok(b)) => a >= b,
        _ => true,
    }
}

/// A personal account's Activity thread, once known (from its feed or a
/// push about it).
static PERSONAL_STREAM: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// Remember a personal account's Activity thread.
pub fn note_personal_stream(id: &str) {
    if id.starts_with("19:") {
        *PERSONAL_STREAM.write().unwrap_or_else(|e| e.into_inner()) = Some(id.to_string());
    }
}

/// The conversation that holds the Activity feed: `48:notifications`, or a
/// personal account's own thread (None until it is known).
pub fn feed_conversation(client: &TeamsClient) -> Option<String> {
    if client.is_personal() {
        PERSONAL_STREAM
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    } else {
        Some("48:notifications".to_string())
    }
}

/// Whether a pushed conversation is the Activity feed (work's
/// `48:notifications` or the personal account's thread).
pub fn is_feed_conversation(id: &str) -> bool {
    id == "48:notifications"
        || PERSONAL_STREAM
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .as_deref()
            == Some(id)
}

/// The Activity thread a `streams/notifications` reply came from (each
/// message names its conversation).
fn stream_of(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    v.get("messages")?
        .as_array()?
        .iter()
        .find_map(|m| m.get("conversationid")?.as_str())
        .map(str::to_string)
}

/// Teams free names where a chat activity happened "Chat with <name>"
/// (its activity string `Chat with {displayName}` with the person's short
/// name, seen 2026-11-28); its records don't carry the thread type that
/// work's "In chat with you" goes by.
fn name_personal_chats(items: &mut [ActivityItem]) {
    for it in items.iter_mut() {
        if !it.context.is_empty() || !it.thread_id.starts_with("19:") || it.actor_name.is_empty() {
            continue;
        }
        let short = it.actor_name.split_whitespace().next().unwrap_or_default();
        it.context = crate::i18n::tr_id("Chat with %1", "activity:k7dq4zo7i").replace("%1", short);
    }
}

/// What a thread tells the feed: its topic, the team and channel names
/// of a channel, and a meeting chat's backroom kind. `None`: the thread
/// can't be read (gone, or not yours).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThreadFacts {
    pub topic: String,
    pub team: String,
    pub channel: String,
    pub backroom: String,
    /// A private channel's own thread (Teams' getChannelType: a space
    /// with a substrateGroupId whose threadSubType is a private
    /// channel's, else Private in its spaceTypes bits).
    pub private_channel: bool,
}

impl ThreadFacts {
    /// From a conversation's `threadProperties` or a thread's
    /// `properties`. A channel's name is its topic; a team's first
    /// channel's is `topicThreadTopic`, else "General".
    pub fn from_props(p: &serde_json::Value) -> Self {
        let s = |k: &str| {
            p.get(k)
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string()
        };
        let map: std::collections::HashMap<String, serde_json::Value> = p
            .as_object()
            .map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        let topic = s("topic");
        let space = matches!(s("threadType").as_str(), "space" | "topic");
        let channel = if !space {
            String::new()
        } else if !topic.is_empty() {
            topic.clone()
        } else if !s("topicThreadTopic").is_empty() {
            s("topicThreadTopic")
        } else {
            "General".to_string()
        };
        let space_types = p
            .get("spaceTypes")
            .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()))
            .unwrap_or(0);
        let private_channel = s("threadType") == "space"
            && if s("substrateGroupId").is_empty() {
                space_types & 1 == 1
            } else {
                s("threadSubType").eq_ignore_ascii_case("privatechannel")
            };
        Self {
            team: s("spaceThreadTopic"),
            channel,
            backroom: super::chat::backroom_kind(&map).to_string(),
            topic,
            private_channel,
        }
    }
}

/// A conversation's facts from what the teams and chat lists last read:
/// a channel's team and name, or a chat's topic and backroom kind.
pub fn listed_facts(id: &str) -> Option<ThreadFacts> {
    if let Some(c) = super::teams::listed_channel(id) {
        return Some(ThreadFacts {
            topic: c.channel.clone(),
            team: c.team,
            channel: c.channel,
            backroom: String::new(),
            private_channel: c.private,
        });
    }
    // (A channel the chat list also had is named only from the teams list:
    // its topic alone isn't its team and channel.)
    if id.ends_with("@thread.tacv2") || id.ends_with("@thread.skype") {
        return None;
    }
    let topic = super::chat::listed_chat_topic(id)?;
    Some(ThreadFacts {
        topic,
        backroom: super::chat::backroom_of(id)
            .map(|(kind, _)| kind)
            .unwrap_or_default(),
        ..Default::default()
    })
}

/// How long Activity waits for the start's teams list to name its channels.
const TEAMS_LIST_WAIT: std::time::Duration = std::time::Duration::from_secs(8);

/// A thread that didn't answer (throttled, the network) isn't asked again
/// before this (TASK-0728: each refresh asked every one again).
const THREAD_RETRY: std::time::Duration = std::time::Duration::from_secs(120);

/// A thread's facts, asked once per thread and session; one that didn't
/// answer, again after [`THREAD_RETRY`] at the soonest.
pub async fn thread_facts(client: &TeamsClient, id: &str) -> Option<ThreadFacts> {
    static KNOWN: std::sync::Mutex<Option<std::collections::HashMap<String, Option<ThreadFacts>>>> =
        std::sync::Mutex::new(None);
    // (What a thread that didn't answer gave meanwhile, and until when.)
    type Retry = (std::time::Instant, Option<ThreadFacts>);
    static RETRY_AT: std::sync::Mutex<Option<std::collections::HashMap<String, Retry>>> =
        std::sync::Mutex::new(None);
    if let Some(k) = KNOWN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|m| m.get(id).cloned())
    {
        return k;
    }
    // What the teams and chat lists already hold, as Teams names an
    // activity's place from its own store: no thread read (TASK-0728;
    // Teams desktop 26304 makes no per-item thread reads for Activity).
    if let Some(known) = listed_facts(id) {
        return Some(known);
    }
    // A one-to-one chat has no topic, team or backroom kind to read
    // (TASK-0873: a start read six of them; Teams reads none).
    if id.starts_with("19:") && id.ends_with("@unq.gbl.spaces") {
        return Some(ThreadFacts::default());
    }
    // (One read of a thread at a time: Activity loads side by side asked
    // for the same thread at once, and each read it; TASK-0873.)
    let one = {
        static READING: std::sync::Mutex<
            Option<std::collections::HashMap<String, std::sync::Arc<tokio::sync::Mutex<()>>>>,
        > = std::sync::Mutex::new(None);
        READING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert_with(Default::default)
            .entry(id.to_string())
            .or_default()
            .clone()
    };
    let _one = one.lock().await;
    // (What the read just waited for found, or left to ask again later.)
    if let Some(k) = KNOWN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|m| m.get(id).cloned())
    {
        return k;
    }
    if let Some((_, meanwhile)) = RETRY_AT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|m| m.get(id))
        .filter(|(at, _)| std::time::Instant::now() < *at)
    {
        return meanwhile.clone();
    }
    let base = client.chat_service_url();
    // The thread itself has a meeting chat's backroom facts; your
    // conversation of it the channel's names (and is there when the
    // thread's own roster isn't readable).
    let get = |url: String| async move {
        match client.chat_get(&url).await {
            Ok(r) => Ok(r.json::<serde_json::Value>().await.ok()),
            Err(e) => Err(e.to_string()),
        }
    };
    let seg = super::path_segment(id);
    let conv = get(format!(
        "{base}/v1/users/ME/conversations/{seg}?view=msnp24Equivalent"
    ))
    .await;
    // (Shared with the thread's other readers asking meanwhile, TASK-0881.)
    let thread = super::thread_read::thread_view(client, id)
        .await
        .map(|v| Some((*v).clone()))
        .map_err(|e| e.to_string());
    let gone = |r: &Result<Option<serde_json::Value>, String>| matches!(r, Err(e) if e.contains("HTTP 404") || e.contains("HTTP 403"));
    let failed_at = |meanwhile: Option<ThreadFacts>| {
        // (Not before the service's own wait, when it throttled.)
        let wait = THREAD_RETRY.max(super::client::chat_gate::remaining(&base));
        RETRY_AT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert_with(Default::default)
            .insert(
                id.to_string(),
                (std::time::Instant::now() + wait, meanwhile),
            );
    };
    let facts = match (&conv, &thread) {
        (Ok(Some(c)), t) => {
            let mut f = ThreadFacts::from_props(&c["threadProperties"]);
            if let Ok(Some(t)) = t {
                let tf = ThreadFacts::from_props(&t["properties"]);
                f.backroom = tf.backroom;
                if f.topic.is_empty() {
                    f.topic = tf.topic;
                }
            }
            Some(f)
        }
        (_, Ok(Some(t))) => Some(ThreadFacts::from_props(&t["properties"])),
        _ if gone(&conv) && gone(&thread) => None,
        // (a network failure: nothing known, asked again later)
        _ => {
            failed_at(Some(ThreadFacts::default()));
            return Some(ThreadFacts::default());
        }
    };
    // A meeting chat's backroom kind as the chat list worked it out, when
    // the thread itself didn't say.
    let facts = facts.map(|mut f| {
        if f.backroom.is_empty()
            && let Some((kind, _)) = super::chat::backroom_of(id)
        {
            f.backroom = kind;
        }
        f
    });
    // A thread that didn't answer for another reason (throttled) is asked
    // again later.
    if let Err(e) = &thread
        && !gone(&thread)
    {
        failed_at(facts.clone());
        tracing::info!(
            "activity: thread {} not read: {}",
            crate::text::truncate_utf8(id, 24),
            e.chars().take(80).collect::<String>()
        );
        return facts;
    }
    KNOWN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(Default::default)
        .insert(id.to_string(), facts.clone());
    facts
}

/// Apps' definitions, asked once per app and session.
async fn app_definitions(
    client: &TeamsClient,
    ids: &[String],
) -> std::collections::HashMap<String, serde_json::Value> {
    static KNOWN: std::sync::Mutex<Option<std::collections::HashMap<String, serde_json::Value>>> =
        std::sync::Mutex::new(None);
    let known = |id: &str| {
        KNOWN
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .and_then(|m| m.get(id).cloned())
    };
    let missing: Vec<String> = ids
        .iter()
        .filter(|i| known(&i.to_lowercase()).is_none())
        .cloned()
        .collect();
    if !missing.is_empty() {
        match super::app_details::definitions(client, &missing).await {
            Ok(defs) => {
                let mut g = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
                let m = g.get_or_insert_with(Default::default);
                for d in defs {
                    if let Some(id) = d["id"].as_str() {
                        m.insert(id.to_lowercase(), d.clone());
                    }
                }
            }
            Err(e) => tracing::warn!("activity: app definitions: {e}"),
        }
    }
    ids.iter()
        .filter_map(|i| known(&i.to_lowercase()).map(|d| (i.to_lowercase(), d)))
        .collect()
}

/// The second pass: apps' activities worded from their manifests (those
/// Teams can't word aren't shown, as Teams' isMessageValid drops them),
/// chats' and channels' names from their threads.
async fn resolve(client: &TeamsClient, items: &mut Vec<ActivityItem>) {
    let mut app_ids: Vec<String> = Vec::new();
    let mut threads: Vec<String> = Vec::new();
    for it in items.iter() {
        let Some(p) = &it.pending else { continue };
        for id in [&it.app_id, &p.source_app] {
            if !id.is_empty() && !app_ids.contains(id) {
                app_ids.push(id.clone());
            }
        }
        let thread = if p.app_subtype.is_some() || p.promoted_private.is_some() {
            Some(&it.thread_id)
        } else {
            p.channel_thread.as_ref()
        };
        if let Some(t) = thread.filter(|t| !t.is_empty() && !threads.contains(t)) {
            threads.push(t.clone());
        }
    }
    if app_ids.is_empty() && threads.is_empty() {
        // (Nothing to read: a group mention still gets its title, from
        // the names it carried.)
        for it in items.iter_mut() {
            if let Some(p) = it.pending.take()
                && let Some((what, in_thread)) = p.group_mention
            {
                let carried = it.context.clone();
                it.title = group_mention_title_or(
                    &it.actor_name,
                    what,
                    in_thread,
                    &carried,
                    &it.channel,
                    &carried,
                );
            }
        }
        return;
    }
    let defs = app_definitions(client, &app_ids).await;
    // A channel the teams list will name: the start reads it alongside
    // Activity (TASK-0873), so its first read is waited for (8 s at most)
    // rather than each channel's thread read.
    if threads.iter().any(|t| {
        (t.ends_with("@thread.tacv2") || t.ends_with("@thread.skype"))
            && super::teams::listed_channel(t).is_none()
    }) {
        super::teams::teams_list_read(TEAMS_LIST_WAIT).await;
    }
    // (two at a time: the chat service throttles a burst, and once it has,
    // the rest wait behind its shared gate rather than ask; TASK-0728)
    let mut facts: std::collections::HashMap<String, Option<ThreadFacts>> =
        std::collections::HashMap::new();
    for chunk in threads.chunks(2) {
        let got = futures::future::join_all(chunk.iter().map(|t| thread_facts(client, t))).await;
        facts.extend(chunk.iter().cloned().zip(got));
    }
    items.retain_mut(|it| {
        let Some(p) = it.pending.take() else {
            return true;
        };
        let thread = facts.get(&it.thread_id).cloned().flatten();
        if let Some(sub) = &p.app_subtype {
            let Some(def) = defs.get(&it.app_id.to_lowercase()) else {
                return false;
            };
            it.app_name = def["name"].as_str().unwrap_or_default().to_string();
            // (a chat it names that can't be read: Teams drops it too)
            if !it.thread_id.is_empty() && facts.get(&it.thread_id).is_some_and(|f| f.is_none()) {
                return false;
            }
            match graph_text(def, sub, &p.params, &it.actor_name) {
                Some(t) => it.title = t,
                None => return false,
            }
            if it.icon.is_empty() {
                it.icon = app_icon(def);
            }
            let loc = |k: &str| {
                p.location
                    .get(k)
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
            };
            if let Some(c) = loc("Custom") {
                it.context = c.to_string();
            } else if loc("GroupChatId").is_some() {
                it.context = thread.as_ref().map(chat_place).unwrap_or_default();
            } else if loc("TeamId").is_some() {
                (it.context, it.channel) = channel_place(thread.as_ref(), "");
            }
            return true;
        }
        if !p.source_app.is_empty()
            && let Some(def) = defs.get(&p.source_app.to_lowercase())
        {
            it.icon = app_icon(def);
        }
        if let Some(words) = p.promoted_private
            && thread.as_ref().is_some_and(|f| f.private_channel)
        {
            it.title = words;
        }
        let mut team = it.context.clone();
        if let Some((words, name)) = p.added_to_channel {
            // (A private channel's thread is a space of its own: its name
            // is its space's, and it doesn't name its team, which the
            // app fills in from your teams.)
            if let Some(f) = thread.as_ref().filter(|f| f.private_channel) {
                it.title = words;
                it.context = String::new();
                it.channel = [&f.topic, &f.team, &name]
                    .into_iter()
                    .find(|n| !n.is_empty())
                    .cloned()
                    .unwrap_or_default();
            }
        } else if p.channel_thread.is_some() {
            team = std::mem::take(&mut it.context);
            (it.context, it.channel) = channel_place(thread.as_ref(), &team);
        }
        if let Some((what, in_thread)) = p.group_mention {
            it.title = group_mention_title_or(
                &it.actor_name,
                what,
                in_thread,
                &it.context,
                &it.channel,
                &team,
            );
        }
        true
    });
}

/// A group mention's title, with the names the item carried when its
/// channel can't be read (no thread, or one OST may not read).
fn group_mention_title_or(
    actor: &str,
    what: &str,
    in_thread: bool,
    team: &str,
    channel: &str,
    carried: &str,
) -> String {
    let unreadable = crate::i18n::tr_id("Unavailable conversation", "activity:ktczwse8");
    let known = |s: &str| !s.is_empty() && s != unreadable;
    let team = if known(team) { team } else { carried };
    let channel = if known(channel) { channel } else { team };
    group_mention_title(actor, what, in_thread, team, channel)
}

/// An app's icon (its largeImageUrl; one on Teams' own client path, like
/// the Channel Agent's, from the assets' CDN).
fn app_icon(def: &serde_json::Value) -> String {
    super::tabs::https_only(&super::app_details::evergreen_asset_url(
        def["largeImageUrl"].as_str().unwrap_or_default(),
    ))
}

/// An app's activity's headline (Teams' getFirstLineReasonString and
/// doTitleTranslation): its type's templateText, each `{name}` replaced
/// by that template parameter, then `{actor}` by who did it. `None` when
/// the app has no such type or a parameter is missing (Teams' isMessageValid).
pub fn graph_text(
    def: &serde_json::Value,
    subtype: &str,
    params: &serde_json::Value,
    actor: &str,
) -> Option<String> {
    let template = def
        .pointer("/activities/activityItems")?
        .as_array()?
        .iter()
        .find(|i| {
            i["type"]
                .as_str()
                .is_some_and(|t| t.eq_ignore_ascii_case(subtype))
        })?
        .get("templateText")
        .and_then(|t| t.as_str())
        .unwrap_or_default();
    let mut text = template.to_string();
    for name in template_names(template) {
        if name == "actor" {
            continue;
        }
        let value = match params.get(&name)? {
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        text = text.replacen(&format!("{{{name}}}"), &value, 1);
    }
    Some(text.replacen("{actor}", actor, 1))
}

/// A template's `{name}`s (Teams' /\{\w+\}/g), in order.
fn template_names(t: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = t;
    while let Some(i) = rest.find('{') {
        let after = &rest[i + 1..];
        let word: String = after
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if !word.is_empty() && after[word.len()..].starts_with('}') {
            out.push(word.clone());
            rest = &after[word.len() + 1..];
        } else {
            rest = after;
        }
    }
    out
}

/// A chat's name as the feed's second line (Teams' B5 for a named chat):
/// an event's or meeting's backroom chat with Teams' prefix.
fn chat_place(f: &ThreadFacts) -> String {
    use crate::i18n::{fill, tr_id};
    if f.topic.is_empty() {
        return String::new();
    }
    match f.backroom.as_str() {
        "event" => fill(
            &tr_id("Event Group Chat: %1", "activity:k2gijpv1u"),
            &[&f.topic],
        ),
        "meeting" => fill(
            &tr_id("Planning Group: %1", "activity:kav8nwl3t"),
            &[&f.topic],
        ),
        _ => f.topic.clone(),
    }
}

/// A channel's place (Teams' MM): its team and channel ("General" for the
/// General channel, in the app language); "Unavailable conversation"
/// when the thread can't be read.
fn channel_place(f: Option<&ThreadFacts>, team_hint: &str) -> (String, String) {
    use crate::i18n::tr_id;
    let Some(f) = f else {
        return (
            tr_id("Unavailable conversation", "activity:ktczwse8"),
            String::new(),
        );
    };
    // (not read this time: the team as the activity names it)
    let team = Some(f.team.clone())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| team_hint.to_string());
    let channel = f.channel.clone();
    let channel = if channel == "General" {
        tr_id("General", "activity:k1y1nokmp")
    } else {
        channel
    };
    (team, channel)
}

/// Mark one notification read (Teams does this when it is opened).
pub async fn mark_item_read(client: &TeamsClient, id: &str) -> Result<()> {
    set_item_read(client, id, true).await
}

/// Mark one notification read or unread (the item's ··· Mark as read /
/// Mark as unread: its `isread` property).
pub async fn set_item_read(client: &TeamsClient, id: &str, read: bool) -> Result<()> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        anyhow::bail!("Not a message id");
    }
    let feed = feed_conversation(client).context("No Activity feed yet")?;
    let url = format!(
        "{}/v1/users/ME/conversations/{}/messages/{}/properties?name=isread",
        client.chat_service_url(),
        super::path_segment(&feed),
        super::path_segment(id)
    );
    client
        .chat_request(
            reqwest::Method::PUT,
            &url,
            &serde_json::json!({ "isread": if read { "true" } else { "false" } }),
        )
        .await?;
    Ok(())
}

/// The item's ··· Remove: Teams deletes the notification's message from
/// the feed (its DeleteActivityFeedItemMessageJob, the chat service's
/// delete).
pub async fn remove_item(client: &TeamsClient, id: &str) -> Result<()> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        anyhow::bail!("Not a message id");
    }
    let feed = feed_conversation(client).context("No Activity feed yet")?;
    super::messages::delete_message(client, &feed, id).await
}

/// Mark the feed read up to its newest item (Teams does this when the
/// Activity view is shown).
pub async fn mark_read(client: &TeamsClient, newest_id: &str) -> Result<()> {
    let feed = feed_conversation(client).context("No Activity feed yet")?;
    super::messages::mark_read(client, &feed, newest_id, newest_id).await
}

/// Parse a `48:notifications/messages` reply.
pub fn parse_feed(json: &str) -> Vec<ActivityItem> {
    parse_feed_for(json, None)
}

/// `parse_feed`, knowing whose feed it is (`me`, your MRI): what only
/// concerns you is worded so only when it's about you (`dlp_mine`).
pub fn parse_feed_for(json: &str, me: Option<&str>) -> Vec<ActivityItem> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let mut items: Vec<ActivityItem> = v
        .get("messages")
        .and_then(|m| m.as_array())
        .into_iter()
        .flatten()
        .filter_map(|m| item_of(m, me))
        .collect();
    items.sort_by(|a, b| b.time.cmp(&a.time));
    items
}

/// Log, once per run, an activity type and subtype OST has no words
/// for (ids only, never the item's text or names).
fn note_unworded_type(kind: &str, sub: &str) {
    use std::collections::HashSet;
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let key: String = format!("{kind}_{sub}")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(80)
        .collect();
    let new = SEEN
        .get_or_init(Default::default)
        .lock()
        .map(|mut s| s.insert(key.clone()))
        .unwrap_or(false);
    if new {
        tracing::info!("activity: no words for type {key}; shown plain");
    }
}

/// Whether an activity is by one of the two admin apps Teams words
/// without a name (its e9p: a `28:app:…_<id>` source).
fn aad_app(mri: &str) -> bool {
    const APPS: [&str; 2] = [
        "62b732f7-fc71-40bc-b27d-35efcb0509de",
        "b55b276d-2b09-4ad2-8de5-f09cf24ffba9",
    ];
    mri.starts_with("28:app:") && APPS.iter().any(|a| mri.ends_with(&format!("_{a}")))
}

/// Whether a policy notice (dLP) is about a message of yours: its source
/// is you, or names no person. One naming someone else (or a person when
/// whose feed it is isn't known) isn't worded as "Your message".
fn dlp_mine(source: &str, me: Option<&str>) -> bool {
    if !crate::identity::is_person_mri(source) {
        return true;
    }
    me.is_some_and(|me| me.eq_ignore_ascii_case(source))
}

fn item_of(m: &serde_json::Value, me: Option<&str>) -> Option<ActivityItem> {
    let props = m.get("properties")?;
    // A removed notification (its message deleted: the item's ··· Remove)
    // is gone from the feed, as Teams leaves out deleted messages.
    if props
        .get("deletetime")
        .is_some_and(|t| !t.is_null() && t.as_str() != Some("") && t.as_i64() != Some(0))
    {
        return None;
    }
    // `activity` (and its `activityContext`, and some of that's values)
    // is JSON text, sometimes already an object.
    let json_of = |v: Option<&serde_json::Value>| match v {
        Some(serde_json::Value::String(s)) => {
            serde_json::from_str::<serde_json::Value>(s).unwrap_or_default()
        }
        Some(v) => v.clone(),
        None => serde_json::Value::Null,
    };
    let act = json_of(Some(props.get("activity")?));
    if !act.is_object() {
        return None;
    }
    let ctx = json_of(act.get("activityContext"));
    // (ids can come as numbers)
    let text_of = |v: Option<&serde_json::Value>| match v {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    let s = |k: &str| text_of(act.get(k));
    let c = |k: &str| text_of(ctx.get(k));
    let kind_raw = s("activityType");
    let sub = s("activitySubtype");
    let mut actor_mri = s("sourceUserId");
    let mut actor = s("sourceUserImDisplayName");
    let topic = s("sourceThreadTopic");
    let thread_type = s("sourceThreadType");
    let is_app = actor_mri.starts_with("28:");
    let graph = kind_raw == "msGraph";
    let mut pending = Pending::default();
    if graph {
        // Who it's attributed to stands for the app (Teams' getProfiles).
        let by = json_of(ctx.get("attributedToActor"));
        if let Some(id) = by
            .get("Id")
            .and_then(|v| v.as_str())
            .filter(|v| !v.is_empty())
        {
            actor_mri = id.to_string();
            actor = by
                .get("DisplayName")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
        }
        // Teams drops an app's activity without a valid link.
        if reqwest::Url::parse(&s("customTapAction")).is_err() {
            return None;
        }
        pending.app_subtype = Some(sub.clone());
        pending.params = json_of(ctx.get("templateParameters"));
        pending.location = json_of(ctx.get("location"));
    } else if is_app {
        // A bot shows as its app's name ("<channel> Agent").
        if !s("sourceAppDisplayName").is_empty() {
            actor = s("sourceAppDisplayName");
        }
        pending.source_app = s("sourceAppId");
    }
    let message_id = s("sourceMessageId");
    let reply_chain = s("sourceReplyChainId");
    // A reply in a threads-layout conversation (Teams' J2 / eFe: a
    // threaded conversation and not the thread's first post).
    let in_thread = c("chatModalityType") == "Conversational"
        && !reply_chain.is_empty()
        && reply_chain != message_id;
    let channel = matches!(thread_type.as_str(), "space" | "topic");
    // Teams words an addition by its admin apps without a name ("A team
    // owner added you to …", "A channel owner added you to a channel"):
    // for those two apps (its e9p); anyone else by name. (An app that
    // came without a name keeps the nameless words, as read live
    // 2026-11-05, rather than "Someone".)
    let aad = aad_app(&actor_mri) || (is_app && actor.is_empty());
    use crate::i18n::{fill, tr_id};
    let who = if actor.is_empty() {
        "Someone".to_string()
    } else {
        actor.clone()
    };
    let (kind, title, context) = match (kind_raw.as_str(), sub.as_str()) {
        ("msGraph", _) => ("app", String::new(), String::new()),
        // Added to a channel of a team (a private channel's own thread):
        // Teams words it as a channel (its UC(): AddedToChannelTitle when
        // the source thread is a channel), in Team > Channel.
        ("teamMembershipChange", "addedToTeam") if thread_type == "topic" => (
            "addedToTeam",
            if aad {
                tr_id(
                    "A channel owner added you to a channel",
                    "activity:kah43o5g2",
                )
            } else {
                fill(
                    &tr_id("%1 added you to a channel", "activity:k9jx411fx"),
                    &[&who],
                )
            },
            in_where(&thread_type, &topic),
        ),
        ("teamMembershipChange", "addedToTeam") => (
            "addedToTeam",
            if aad {
                fill(
                    &tr_id("A team owner added you to %1", "activity:kblxnh5e8"),
                    &[&topic],
                )
            } else {
                fill(
                    &tr_id("%1 added you to %2", "activity:kd00tkje3"),
                    &[&who, &topic],
                )
            },
            String::new(),
        ),
        // Made an owner of a team (teamMembershipChange_promotedToTeamAdmin:
        // "{name} made you an owner of {team}").
        ("teamMembershipChange", "promotedToTeamAdmin") => {
            // (A private channel's own thread: Teams' wording for a
            // channel, once the thread is read.)
            if thread_type == "space" {
                pending.promoted_private = Some(fill(
                    &tr_id("%1 made you an owner of a channel", "activity:kdz7gu0zb"),
                    &[&who],
                ));
            }
            (
                "addedToTeam",
                fill(
                    &tr_id("%1 made you an owner of %2", "activity:k1l1ie1fd"),
                    &[&who, &topic],
                ),
                String::new(),
            )
        }
        // Added to a shared channel (AddedToChannelTitle, "A channel owner
        // added you to a channel" when an app or no one is named).
        ("teamMembershipChange", "addedToSharedChannel") => (
            "addedToTeam",
            if aad {
                tr_id(
                    "A channel owner added you to a channel",
                    "activity:kah43o5g2",
                )
            } else {
                fill(
                    &tr_id("%1 added you to a channel", "activity:k9jx411fx"),
                    &[&who],
                )
            },
            in_where(&thread_type, &topic),
        ),
        // A new post in a channel you follow (follow_channelNewMessage:
        // FollowMessageTitle); its replies read as replies.
        ("follow", "channelNewMessage") => (
            "reply",
            fill(
                &tr_id("%1 posted a new message", "activity:k7f5hfmo"),
                &[&who],
            ),
            in_where(&thread_type, &topic),
        ),
        ("follow", "channelReplyMessage") => (
            "reply",
            if in_thread {
                fill(
                    &tr_id("%1 replied to message in a thread", "activity:k4jighc2y"),
                    &[&who],
                )
            } else {
                fill(
                    &tr_id("%1 replied to message", "activity:k9smm0t7z"),
                    &[&who],
                )
            },
            in_where(&thread_type, &topic),
        ),
        // A channel shared with a team you own (Teams'
        // TeamShareTeamOwnerNotifyTitle), in the team's channel.
        ("teamMembershipChange", "teamShareTeamOwnerNotify") => (
            "teamShare",
            fill(
                &tr_id("%1 shared a channel with your team", "activity:kaa2vlwgg"),
                &[&who],
            ),
            in_where(&thread_type, &topic),
        ),
        ("reactionInChat" | "reaction", _) => (
            "reaction",
            if in_thread {
                fill(
                    &tr_id(
                        "%1 reacted to your message in a thread",
                        "activity:kd5bl809d",
                    ),
                    &[&who],
                )
            } else {
                fill(
                    &tr_id("%1 reacted to your message", "activity:ku1d8rgk"),
                    &[&who],
                )
            },
            in_where(&thread_type, &topic),
        ),
        // A tag you are in (Teams' mention_tag processor: "{name}
        // mentioned {tag}", the tag from activityContext.tagname; only the
        // Tag mentions filter shows it).
        ("mention", "tag") => (
            "tagMention",
            if in_thread {
                fill(
                    &tr_id("%1 mentioned %2 in a thread", "activity:k11bvhxkm"),
                    &[&who, &c("tagname")],
                )
            } else {
                fill(
                    &tr_id("%1 mentioned %2", "activity:k20ny01cj"),
                    &[&who, &c("tagname")],
                )
            },
            in_where(&thread_type, &topic),
        ),
        // @team / @channel (Teams' mention_team / mention_channel
        // processors: "{name} mentioned {team or channel}", "… mentioned
        // General" for a team's General channel; the name once the thread
        // is read).
        ("mention", "team" | "channel") => {
            pending.group_mention =
                Some((if sub == "team" { "team" } else { "channel" }, in_thread));
            ("mention", String::new(), in_where(&thread_type, &topic))
        }
        // @Everyone in a chat (mention_everyone).
        ("mention" | "mentionInChat", "everyone") => (
            "mention",
            if in_thread {
                fill(
                    &tr_id("%1 mentioned Everyone in a thread", "activity:kanlfh0sy"),
                    &[&who],
                )
            } else {
                fill(
                    &tr_id("%1 mentioned Everyone", "activity:kdmrx0muf"),
                    &[&who],
                )
            },
            in_where(&thread_type, &topic),
        ),
        // @Nearby in a chat (mentionInChat_nearby).
        ("mentionInChat", "nearby") => (
            "mention",
            fill(&tr_id("%1 mentioned Nearby", "activity:k18csqr3v"), &[&who]),
            in_where(&thread_type, &topic),
        ),
        ("mention" | "mentionInChat", _) => (
            "mention",
            if in_thread {
                fill(
                    &tr_id("%1 mentioned you in a thread", "activity:k4748rov2"),
                    &[&who],
                )
            } else {
                fill(&tr_id("%1 mentioned you", "activity:k75li603v"), &[&who])
            },
            in_where(&thread_type, &topic),
        ),
        // A reply in a channel (Teams' ChannelActivityProcessor `Pd`: "in
        // a thread" in a threads-layout channel, its `mo`), or in a threaded
        // chat (ChatActivityProcessor's ReplyInChat: always in a thread).
        ("reply" | "replyToReply" | "replyInChat", _) => (
            "reply",
            if in_thread || kind_raw == "replyInChat" {
                fill(
                    &tr_id("%1 replied to message in a thread", "activity:k4jighc2y"),
                    &[&who],
                )
            } else {
                fill(
                    &tr_id("%1 replied to message", "activity:k9smm0t7z"),
                    &[&who],
                )
            },
            in_where(&thread_type, &topic),
        ),
        // Your reminder came due (Teams' dueReminder / dueReminderInChat
        // processors, behind enableReminderFeedItems): "Reminder due",
        // the message, and where it is.
        ("dueReminder" | "dueReminderInChat", _) => (
            "reminder",
            tr_id("Reminder due", "activity:k90ftcegy"),
            in_where(&thread_type, &topic),
        ),
        ("call", "missedCall") => (
            "missedCall",
            fill(&tr_id("Missed call from %1", "activity:kdp1gq3h3"), &[&who]),
            tr_id("OST call", "activity:kcgixikhw"),
        ),
        ("call", "voicemail") => (
            "voicemail",
            fill(&tr_id("Voicemail from %1", "activity:k8rphovyq"), &[&who]),
            String::new(),
        ),
        // A meeting you weren't in, its organizer asking you to join
        // (Teams' missed-meeting nudge): the meeting's name is the place.
        ("call", "missedMeetingNudge") => (
            "call",
            fill(
                &tr_id("%1 asked you to join a meeting", "activity:k90mmdqye"),
                &[&who],
            ),
            topic.clone(),
        ),
        // An urgent message (Teams' priority processor, UrgentTitle).
        ("priority", _) => (
            "priority",
            fill(&tr_id("%1 - URGENT!", "activity:k7wb7ywo4"), &[&who]),
            in_where(&thread_type, &topic),
        ),
        // Your message blocked or flagged by your organization's policy
        // (DLPActivityProcessor: Warning flagged, NotifySender and the
        // rest blocked), in its chat or channel. Only about a message of
        // yours (`dlp_mine`); else it stays the plain fallback.
        ("dLP", _) if dlp_mine(&actor_mri, me) && !s("sourceThreadId").is_empty() => (
            "dlp",
            if sub == "warning" {
                tr_id("Your message has been flagged", "activity:kx7rbzqg")
            } else {
                tr_id("Your message has been blocked", "activity:k8okp7iux")
            },
            in_where(&thread_type, &topic),
        ),
        // Messages moved from a chat to a channel (threadActivity
        // messageMoveCompleted; no preview).
        ("threadActivity", "messageMoveCompleted") => (
            "threadActivity",
            fill(
                &tr_id(
                    "%1 moved messages from a chat to a channel",
                    "activity:k5u5nnog",
                ),
                &[&who],
            ),
            in_where(&thread_type, &topic),
        ),
        _ => {
            let k = if kind_raw.is_empty() {
                "activity"
            } else {
                kind_raw.as_str()
            };
            // (Teams drops a type it has no processor for, but which
            // types it has one for depends on its service's settings: its
            // enabledGenericActivities adds any. So OST keeps the item, in
            // plain words, and notes the type once.) Teams has no words for
            // such a type, so these are OST's own: the person and the
            // chat, never the type's internal name; Teams' date markup is
            // the last thing taken out.
            note_unworded_type(&kind_raw, &sub);
            (
                k,
                without_date_markup(&fill(&crate::i18n::tr("%1 sent you an update"), &[&who])),
                without_date_markup(&in_where(&thread_type, &topic)),
            )
        }
    };
    // A channel's place is its team and channel (read from the thread);
    // being added to a channel too (Teams: "Team › Channel").
    if channel
        && (matches!(
            kind,
            "mention" | "tagMention" | "reaction" | "reply" | "teamShare"
        ) || (kind == "addedToTeam" && thread_type == "topic"))
    {
        pending.channel_thread = Some(s("sourceThreadId"));
    }
    // Added to a private channel: its own thread is a space too (live,
    // 2026-12-11), so the thread tells (Teams' UC() reads it as well);
    // a team's keeps its words and no place.
    if kind_raw == "teamMembershipChange" && sub == "addedToTeam" && thread_type == "space" {
        pending.channel_thread = Some(s("sourceThreadId"));
        let words = if aad {
            tr_id(
                "A channel owner added you to a channel",
                "activity:kah43o5g2",
            )
        } else {
            fill(
                &tr_id("%1 added you to a channel", "activity:k9jx411fx"),
                &[&who],
            )
        };
        pending.added_to_channel = Some((words, topic.clone()));
    }
    // `isread` is a JSON boolean until the item is opened, then "true".
    let unread = match props.get("isread") {
        Some(serde_json::Value::Bool(b)) => !b,
        Some(serde_json::Value::String(r)) => r.eq_ignore_ascii_case("false"),
        _ => false,
    };
    let time = {
        let t = s("activityTimestamp");
        if t.is_empty() {
            m.get("composetime")
                .and_then(|t| t.as_str())
                .unwrap_or_default()
                .to_string()
        } else {
            t
        }
    };
    let needs_more = pending != Pending::default();
    // The message is gone: Teams' preview template "deleted"
    // (messagePreviewTemplateOption: activity_feed_message_deleted).
    let deleted = s("messagePreviewTemplateOption") == "deleted";
    Some(ActivityItem {
        id: m
            .get("id")
            .and_then(|i| i.as_str())
            .unwrap_or_default()
            .to_string(),
        kind: kind.to_string(),
        title,
        preview: if deleted {
            tr_id("This message has been deleted.", "activity:kcscpvgph")
        } else if kind == "dlp" {
            // (Teams' DLPMessagePreview template, not the message.)
            tr_id("Message violates organization policy", "activity:k8sii2ck6")
        } else if kind == "threadActivity" {
            String::new()
        } else {
            s("messagePreview")
        },
        deleted,
        context,
        channel: String::new(),
        time,
        unread,
        actor_mri,
        actor_name: actor,
        thread_id: s("sourceThreadId"),
        reply_chain: if channel && !reply_chain.is_empty() {
            reply_chain
        } else if channel {
            message_id.clone()
        } else {
            String::new()
        },
        threaded: channel && c("chatModalityType") == "Conversational",
        message_id,
        emoji: if kind == "reaction" {
            super::messages::reaction_emoji(super::emoticons::client_key(&sub)).to_string()
        } else {
            String::new()
        },
        reaction: if kind == "reaction" {
            super::emoticons::client_key(&sub).to_string()
        } else {
            String::new()
        },
        // (As the feed has it: the manifests are asked for by it. Settings
        // keys apps in lowercase, which banner_wanted and Activity's Turn
        // off use.)
        app_id: if graph {
            c("teamsAppId")
        } else {
            String::new()
        },
        icon: if graph {
            super::tabs::https_only(&super::app_details::evergreen_asset_url(&c("iconUrl")))
        } else {
            String::new()
        },
        link: if graph {
            s("customTapAction")
        } else {
            String::new()
        },
        activity_type: kind_raw.clone(),
        activity_subtype: sub.clone(),
        app_name: String::new(),
        thread_type: thread_type.clone(),
        display_banner: c("displayBanner"),
        display_banner_v2: c("displayBannerV2"),
        template_params: if graph {
            json_of(ctx.get("templateParameters"))
        } else {
            serde_json::Value::Null
        },
        location: if graph {
            json_of(ctx.get("location"))
        } else {
            serde_json::Value::Null
        },
        activity_context: if graph {
            ctx.clone()
        } else {
            serde_json::Value::Null
        },
        pending: needs_more.then_some(pending),
    })
}

/// An @team or @channel mention's headline, as Teams words it.
fn group_mention_title(
    actor: &str,
    what: &str,
    in_thread: bool,
    team: &str,
    channel: &str,
) -> String {
    use crate::i18n::{fill, tr_id};
    let who = if actor.is_empty() { "Someone" } else { actor };
    let general = what == "channel" && channel == tr_id("General", "activity:k1y1nokmp");
    if general {
        return if in_thread {
            fill(
                &tr_id("%1 mentioned General in a thread", "activity:k5ix78utd"),
                &[who],
            )
        } else {
            fill(&tr_id("%1 mentioned General", "activity:k5apar6z8"), &[who])
        };
    }
    let name = if what == "team" { team } else { channel };
    if in_thread {
        fill(
            &tr_id("%1 mentioned %2 in a thread", "activity:k11bvhxkm"),
            &[who, name],
        )
    } else {
        fill(
            &tr_id("%1 mentioned %2", "activity:k20ny01cj"),
            &[who, name],
        )
    }
}

/// Teams' toast settings where you haven't saved one (its defaults:
/// shared worker `ue`).
fn toast_default(key: &str) -> bool {
    matches!(
        key,
        "Mention_Person"
            | "Mention_Channel"
            | "Mention_Team"
            | "Mention_Tag"
            | "Like"
            | "LikeInChat_v2"
            | "Reply"
            | "ReplyToReply"
            | "Visible_ChannelMention_v2"
            | "MentionInChat_Person_v2"
            | "MentionInChat_Everyone"
            | "MentionInChat_Nearby"
            | "Chat"
            | "DLP_NotifySender"
            | "DLP_Warning"
            | "TeamMembershipChange_AddedToTeam"
            | "TeamMembershipChange_PromotedToTeamAdmin"
    )
}

/// Teams drops a toast for an activity older than five minutes (`SB`).
pub const BANNER_MAX_AGE_MS: i64 = 5 * 60 * 1000;

/// What makes an Activity item new for a banner: its id and the time of its
/// latest activity (the service's `activityTimestamp`). Teams folds a second
/// reply to your post, or a second reaction to your message, into the same
/// feed item (same id, a newer time) and banners each one (Teams 26304 on
/// testpc2, 2026-12-12), so the id alone isn't enough. Only those service
/// fields: the headline and preview are words OST resolves (a channel's name
/// once its thread reads, an edited or deleted message's text), which can
/// change on a later read with no new activity.
pub fn banner_key(item: &ActivityItem) -> String {
    format!("{}\u{1f}{}", item.id, item.time)
}

/// Whether a new Activity item raises Teams' banner (its toast resolvers'
/// filters, shared worker 26304 `X1t`/`vTe`/`JUt` for channels, `Ext`/`GJ`
/// for chats, `r1t`/`HUt` for apps): `toast` is userPersonalSettings'
/// `toastSettings`, `apps` userGraphSettings (per app), `now_ms` the time,
/// `conversational`: the channel is in the threads layout.
///
/// Chat messages and personal @mentions banner from the message itself
/// (OST's message path, as Teams' chat path), so they're not counted here.
pub fn banner_wanted(
    item: &ActivityItem,
    toast: &serde_json::Value,
    apps: &serde_json::Value,
    now_ms: i64,
) -> bool {
    if !item.unread || item.deleted {
        return false;
    }
    let ms = |t: &str| t.parse::<jiff::Timestamp>().ok().map(crate::clock::millis);
    let at = ms(&item.time).unwrap_or(now_ms);
    if now_ms - at > BANNER_MAX_AGE_MS {
        return false;
    }
    // Notifications paused (Teams' "Pause notifications" until a time).
    if toast["temporarilyPauseUntil"]
        .as_str()
        .and_then(ms)
        .is_some_and(|until| until > now_ms)
    {
        return false;
    }
    let set = |k: &str| toast[k].as_bool().unwrap_or_else(|| toast_default(k));
    let sub = item.activity_subtype.as_str();
    let kind = item.activity_type.as_str();
    if kind == "msGraph" {
        // An app's: its own settings by subtype, else its default (Teams'
        // defaultAppSettings: Calendar's and Recap's OnlyFeed, no banner;
        // any other BannerAndFeed). App ids in any case.
        let id = item.app_id.to_ascii_lowercase();
        // (The lowercase key, as Settings writes it, before any other
        // casing an older write left.)
        let app = apps
            .as_object()
            .and_then(|m| {
                m.get(&id).or_else(|| {
                    m.iter()
                        .find(|(k, _)| k.eq_ignore_ascii_case(&id))
                        .map(|(_, v)| v)
                })
            })
            .unwrap_or(&serde_json::Value::Null);
        if app["appNotificationEnabled"].as_bool() == Some(false) {
            return false;
        }
        // (The subtype as Settings saved it: the manifest's spelling,
        // which may differ in case from the feed's.)
        let saved = app["toastSettings"].as_object().and_then(|m| {
            m.get(sub).or_else(|| {
                m.iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(sub))
                    .map(|(_, v)| v)
            })
        });
        return saved.and_then(|v| v.as_bool()).unwrap_or_else(|| {
            super::app_notifications::default_app_setting(&id) == "BannerAndFeed"
        });
    }
    // (A personal account's chat items carry no sourceThreadType: a chat
    // reaction is one all the same.)
    if item.thread_type == "chat" || (item.thread_type.is_empty() && kind == "reactionInChat") {
        // Chat: reactions (LikeInChat_v2). Mentions and messages come
        // from the message itself.
        return kind == "reactionInChat" && !sub.is_empty() && set("LikeInChat_v2");
    }
    // A channel's.
    match item.display_banner_v2.as_str() {
        "true" => return true,
        "false" => return false,
        _ => {}
    }
    if item.display_banner_v2 != "GNS" {
        match item.display_banner.as_str() {
            "true" => return true,
            "false" => return false,
            _ => {}
        }
    }
    let first_up = |s: &str| {
        let mut c = s.chars();
        c.next()
            .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
            .unwrap_or_default()
    };
    match kind {
        // (A personal one comes from the message.)
        "mention" => match sub {
            "team" => set("Mention_Team"),
            "channel" => set("Visible_ChannelMention_v2"),
            "tag" => set("Mention_Tag"),
            _ => false,
        },
        "reaction" => !sub.is_empty() && set("Like"),
        "reply" => set("Reply"),
        "replyToReply" => set("ReplyToReply"),
        "follow" => match sub {
            "channelNewMessage" => item.threaded || set("Visible_ChannelNewMessage_v2"),
            "channelReplyMessage" => set("Visible_ChannelReplyMessage_v2"),
            _ => false,
        },
        "teamMembershipChange" => {
            matches!(
                sub,
                "addedToSharedChannel"
                    | "channelOwnerUnshareTeamOwnerNotify"
                    | "promotedToSharedChannelOwner"
                    | "teamShareTeamOwnerNotify"
                    | "teamOwnerUnshareChannelOwnerNotify"
            ) && set(&format!("TeamMembershipChange_{}", first_up(sub)))
        }
        "dLP" => match sub {
            "notifySender" => set("DLP_NotifySender"),
            "warning" => set("DLP_Warning"),
            _ => false,
        },
        _ => false,
    }
}

/// Where a banner says an activity happened, as Teams' toast words it
/// (its toast resolvers, not the feed's rows): a reaction in a chat is in
/// "Chat with <who reacted>" (Teams desktop 26334.1703.5459.7547 on
/// testpc2, 2026-12-19, and 26304 on 2026-12-12: "Chat with OST Test 3",
/// where the feed says "In chat with you"); a channel's is "Team > Channel";
/// anything else keeps the feed's place. `actor_shown`: the reactor's name
/// as the banner may show it (identity_mask's, in a meeting that hides
/// names).
pub fn toast_place(item: &ActivityItem, actor_shown: &str) -> String {
    if item.kind == "reaction" && item.thread_type == "chat" && !actor_shown.is_empty() {
        return crate::i18n::fill(
            &crate::i18n::tr_id("Chat with %1", "toastNotifications:k7wywxy5"),
            &[actor_shown],
        );
    }
    if item.channel.is_empty() {
        item.context.clone()
    } else {
        format!("{} > {}", item.context, item.channel)
    }
}

/// A banner's headline, as Teams' toast words it where it differs from the
/// feed's (Teams desktop 26334.1703.5459.7547 on testpc2, 2026-12-19, its
/// toastNotifications strings): a reply in a channel "<who> replied in a
/// thread" (the feed: "replied to message"); an @team mention "<who>
/// @mentioned <team> in <channel>", or "in a thread" in a reply (the feed:
/// "mentioned <team>"). Anything else keeps the feed's headline
/// (`title_shown`, as the banner may show it). `actor_shown`: who did it,
/// as the banner may show it.
pub fn toast_title(item: &ActivityItem, actor_shown: &str, title_shown: &str) -> String {
    use crate::i18n::{fill, tr_id};
    let in_channel = matches!(item.thread_type.as_str(), "space" | "topic");
    let in_reply = !item.reply_chain.is_empty() && item.reply_chain != item.message_id;
    if actor_shown.is_empty() || !in_channel {
        return title_shown.to_string();
    }
    match (item.activity_type.as_str(), item.activity_subtype.as_str()) {
        ("reply" | "replyToReply", _) => fill(
            &tr_id("%1 replied in a thread", "toastNotifications:karcmegxi"),
            &[actor_shown],
        ),
        ("mention", "team") if !item.context.is_empty() => {
            if in_reply || item.channel.is_empty() {
                fill(
                    &tr_id(
                        "%1 @mentioned %2 in a thread",
                        "toastNotifications:k4169e21w",
                    ),
                    &[actor_shown, &item.context],
                )
            } else {
                fill(
                    &tr_id("%1 @mentioned %2 in %3", "toastNotifications:k219fz4wt"),
                    &[actor_shown, &item.context, &item.channel],
                )
            }
        }
        _ => title_shown.to_string(),
    }
}

/// The badge Teams' toast puts on the sender's picture for an activity,
/// besides a reaction's own emoticon: "team" (a red team glyph in a white
/// circle) for an @team mention; "" for none (Teams 26334 on testpc2,
/// 2026-12-19: none on a reply).
pub fn toast_badge(item: &ActivityItem) -> &'static str {
    match (item.activity_type.as_str(), item.activity_subtype.as_str()) {
        ("mention", "team") => "team",
        _ => "",
    }
}

/// "In chat with you" for chats, the channel or team name otherwise.
/// `text` without Teams' date markup (`<DateTimeRange>…</DateTimeRange>`,
/// `<DateRange>`, `<DateTime>`, `<Date>`, each with what it holds): the
/// last net for an item OST has no words for, whose text is shown as it
/// comes. Any other `<…>` stays: a chat can be called "Plan <v2>".
fn without_date_markup(text: &str) -> String {
    let mut out = text.to_string();
    for tag in ["DateTimeRange", "DateRange", "DateTime", "Date"] {
        let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
        while let Some(i) = out.find(&open) {
            let Some(j) = out[i..].find(&close) else {
                break;
            };
            out.replace_range(i..i + j + close.len(), "");
        }
    }
    if out == text {
        return out;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn in_where(thread_type: &str, topic: &str) -> String {
    match thread_type {
        "chat" => crate::i18n::tr_id("In chat with you", "activity:k39mhg4c0"),
        _ if !topic.is_empty() => topic.to_string(),
        _ => String::new(),
    }
}

#[cfg(test)]
#[cfg_attr(ost_coverage, coverage(off))]
mod tests {

    #[test]
    fn activities_banner_by_teams_settings_per_type() {
        let now = "2026-12-09T05:00:00Z".parse::<jiff::Timestamp>().unwrap();
        let now_ms = crate::clock::millis(now);
        let item = |kind: &str, sub: &str, thread: &str| ActivityItem {
            unread: true,
            time: "2026-12-09T04:58:00Z".into(),
            activity_type: kind.into(),
            activity_subtype: sub.into(),
            thread_type: thread.into(),
            ..Default::default()
        };
        let none = serde_json::json!({});
        let on = |i: &ActivityItem, t: &serde_json::Value| banner_wanted(i, t, &none, now_ms);
        // Teams' defaults: likes, replies and team/channel/tag mentions
        // banner; new posts in a channel don't.
        for (k, s, t, want) in [
            ("reaction", "like", "space", true),
            ("reactionInChat", "heart", "chat", true),
            ("reply", "", "space", true),
            ("replyToReply", "", "space", true),
            ("mention", "team", "space", true),
            ("mention", "channel", "space", true),
            ("mention", "tag", "space", true),
            // (a personal @mention and chat messages banner from the message)
            ("mention", "person", "space", false),
            ("mentionInChat", "person", "chat", false),
            ("follow", "channelNewMessage", "space", false),
            ("follow", "channelReplyMessage", "space", false),
            ("teamMembershipChange", "addedToTeam", "space", false),
            (
                "teamMembershipChange",
                "addedToSharedChannel",
                "space",
                false,
            ),
            ("missedCall", "", "chat", false),
        ] {
            assert_eq!(on(&item(k, s, t), &none), want, "{k}/{s}");
        }
        // Each setting turned to "Only show in Activity" (toast false).
        for (k, s, t, key) in [
            ("reaction", "like", "space", "Like"),
            ("reactionInChat", "like", "chat", "LikeInChat_v2"),
            ("reply", "", "space", "Reply"),
            ("replyToReply", "", "space", "ReplyToReply"),
            ("mention", "team", "space", "Mention_Team"),
            ("mention", "channel", "space", "Visible_ChannelMention_v2"),
            ("mention", "tag", "space", "Mention_Tag"),
        ] {
            let off = serde_json::json!({ key: false });
            assert!(!on(&item(k, s, t), &off), "{key} off");
        }
        // Turned on: channel posts and shared-channel changes.
        let all = serde_json::json!({"Visible_ChannelNewMessage_v2": true, "Visible_ChannelReplyMessage_v2": true,
            "TeamMembershipChange_AddedToSharedChannel": true});
        assert!(on(&item("follow", "channelNewMessage", "space"), &all));
        assert!(on(&item("follow", "channelReplyMessage", "space"), &all));
        assert!(on(
            &item("teamMembershipChange", "addedToSharedChannel", "space"),
            &all
        ));
        // A threads-layout channel's new posts always do.
        let mut threaded = item("follow", "channelNewMessage", "space");
        threaded.threaded = true;
        assert!(on(&threaded, &none));
        // The service's own say wins (displayBannerV2, then displayBanner).
        let mut forced = item("reaction", "like", "space");
        forced.display_banner = "false".into();
        assert!(!on(&forced, &none));
        forced.display_banner_v2 = "true".into();
        assert!(on(&forced, &none));
        forced.display_banner_v2 = "GNS".into();
        assert!(on(&forced, &none));
        // Read, older than five minutes, or notifications paused: none.
        let mut read = item("reaction", "like", "space");
        read.unread = false;
        assert!(!on(&read, &none));
        let mut old = item("reaction", "like", "space");
        old.time = "2026-12-09T04:54:59Z".into();
        assert!(!on(&old, &none));
        let paused = serde_json::json!({"temporarilyPauseUntil": "2026-12-09T06:00:00Z"});
        assert!(!on(&item("reaction", "like", "space"), &paused));
        let over = serde_json::json!({"temporarilyPauseUntil": "2026-12-09T04:00:00Z"});
        assert!(on(&item("reaction", "like", "space"), &over));
        // An app's: on unless its subtype's toast or the app is off.
        let mut app = item("msGraph", "taskAssigned", "chat");
        app.app_id = "a1".into();
        assert!(banner_wanted(&app, &none, &none, now_ms));
        let apps = serde_json::json!({"a1": {"toastSettings": {"taskAssigned": false}}});
        assert!(!banner_wanted(&app, &none, &apps, now_ms));
        let apps = serde_json::json!({"a1": {"appNotificationEnabled": false}});
        assert!(!banner_wanted(&app, &none, &apps, now_ms));
        // (Saved under another case, the app's settings still count.)
        let apps = serde_json::json!({"A1": {"toastSettings": {"taskAssigned": false}}});
        assert!(!banner_wanted(&app, &none, &apps, now_ms));
        // Saved under the manifest's spelling of the subtype.
        let apps = serde_json::json!({"a1": {"toastSettings": {"TaskAssigned": false}}});
        assert!(!banner_wanted(&app, &none, &apps, now_ms));
        // Calendar and Recap are OnlyFeed until you choose: no banner;
        // turned to "Show in Activity and banner", one.
        let mut cal = item("msGraph", "privateMeetingCreated", "");
        cal.app_id = "EF56C0DE-36FC-4EF8-B417-3D82BA9D073C".into();
        assert!(!banner_wanted(&cal, &none, &none, now_ms));
        let apps = serde_json::json!({"ef56c0de-36fc-4ef8-b417-3d82ba9d073c": {"toastSettings": {"privateMeetingCreated": true}}});
        assert!(banner_wanted(&cal, &none, &apps, now_ms));
        // An older upper-case "off" beside Settings' lower-case "on": the
        // lower-case key wins.
        let apps = serde_json::json!({
            "EF56C0DE-36FC-4EF8-B417-3D82BA9D073C": {"appNotificationEnabled": false},
            "ef56c0de-36fc-4ef8-b417-3d82ba9d073c": {"appNotificationEnabled": true, "toastSettings": {"privateMeetingCreated": true}}
        });
        assert!(banner_wanted(&cal, &none, &apps, now_ms));
        let mut recap = item("msGraph", "recapIsReadyV2", "");
        recap.app_id = "981bbfd0-5eb8-4393-8158-bfff69d2d6b5".into();
        assert!(!banner_wanted(&recap, &none, &none, now_ms));
        // A personal account's chat reaction (no sourceThreadType) is one.
        assert!(on(&item("reactionInChat", "like", ""), &none));
        assert!(!on(
            &item("reactionInChat", "like", ""),
            &serde_json::json!({"LikeInChat_v2": false})
        ));
    }
    use super::*;

    #[test]
    fn a_banner_names_a_chat_reaction_chat_with_whoever_reacted() {
        // Teams 26334's toast for OST Test 3's like in the 1:1 chat: "Chat with OST Test 3"
        // (the feed row: "In chat with you").
        let like = ActivityItem {
            kind: "reaction".into(),
            title: "OST Test 3 reacted to your message".into(),
            context: "In chat with you".into(),
            thread_type: "chat".into(),
            actor_name: "OST Test 3".into(),
            reaction: "yes".into(),
            ..Default::default()
        };
        assert_eq!(toast_place(&like, "OST Test 3"), "Chat with OST Test 3");
        // In a channel it's Team > Channel, as the feed's.
        let in_channel = ActivityItem {
            thread_type: "space".into(),
            context: "OST Test Team".into(),
            channel: "General".into(),
            ..like.clone()
        };
        assert_eq!(
            toast_place(&in_channel, "OST Test 3"),
            "OST Test Team > General"
        );
        // Other chat activity keeps the feed's place until Teams' toast for it is read; so does a
        // reaction whose reactor isn't named.
        let reply = ActivityItem {
            kind: "reply".into(),
            ..like.clone()
        };
        assert_eq!(toast_place(&reply, "OST Test 3"), "In chat with you");
        assert_eq!(toast_place(&like, ""), "In chat with you");
        // The name is the one the banner may show (a meeting that hides who's who).
        assert_eq!(
            toast_place(&like, "Participant 2"),
            "Chat with Participant 2"
        );
    }

    #[test]
    fn banners_word_channel_replies_and_team_mentions_as_teams_toasts() {
        // Teams 26334's toasts for OST Test 3's activity in OST Test Team > General (2026-12-19).
        let reply = ActivityItem {
            kind: "reply".into(),
            activity_type: "reply".into(),
            title: "OST Test 3 replied to message".into(),
            context: "OST Test Team".into(),
            channel: "General".into(),
            thread_type: "topic".into(),
            message_id: "1797691626227".into(),
            reply_chain: "1797691485740".into(),
            ..Default::default()
        };
        assert_eq!(
            toast_title(&reply, "OST Test 3", &reply.title),
            "OST Test 3 replied in a thread"
        );
        assert_eq!(toast_badge(&reply), "");
        let team = ActivityItem {
            kind: "mention".into(),
            activity_type: "mention".into(),
            activity_subtype: "team".into(),
            title: "OST Test 3 mentioned OST Test Team".into(),
            message_id: "1797691597252".into(),
            reply_chain: "1797691597252".into(),
            ..reply.clone()
        };
        assert_eq!(
            toast_title(&team, "OST Test 3", &team.title),
            "OST Test 3 @mentioned OST Test Team in General"
        );
        assert_eq!(toast_badge(&team), "team");
        // In a reply: "in a thread".
        let team_in_reply = ActivityItem {
            message_id: "1797691626227".into(),
            reply_chain: "1797691597252".into(),
            ..team.clone()
        };
        assert_eq!(
            toast_title(&team_in_reply, "OST Test 3", &team.title),
            "OST Test 3 @mentioned OST Test Team in a thread"
        );
        // The name the banner may show (a meeting that hides names) is the one used.
        assert_eq!(
            toast_title(&reply, "Participant 2", &reply.title),
            "Participant 2 replied in a thread"
        );
        // A chat's reply, a followed post's reply and anything unnamed keep the feed's headline.
        let in_chat = ActivityItem {
            thread_type: "chat".into(),
            ..reply.clone()
        };
        assert_eq!(toast_title(&in_chat, "OST Test 3", "feed"), "feed");
        let followed = ActivityItem {
            activity_type: "follow".into(),
            activity_subtype: "channelReplyMessage".into(),
            ..reply.clone()
        };
        assert_eq!(toast_title(&followed, "OST Test 3", "feed"), "feed");
        assert_eq!(toast_title(&reply, "", "feed"), "feed");
    }

    #[test]
    fn a_second_reaction_or_reply_on_the_same_item_is_new_for_a_banner() {
        let first = ActivityItem {
            id: "1797038470979".into(),
            kind: "reply".into(),
            title: "OST Test 3 replied in a thread".into(),
            preview: "first reply".into(),
            time: "2026-12-12T02:05:59Z".into(),
            ..Default::default()
        };
        let mut again = first.clone();
        again.time = "2026-12-12T02:08:05Z".into();
        again.preview = "second reply".into();
        assert_ne!(banner_key(&first), banner_key(&again));
        // A re-read of the same activity isn't.
        assert_eq!(banner_key(&first), banner_key(&first.clone()));
        // A newer time alone is (a second reaction keeps the message's preview).
        let mut heart = first.clone();
        heart.time = "2026-12-12T02:08:45Z".into();
        assert_ne!(banner_key(&first), banner_key(&heart));
        // A headline or preview worded again with no newer activity isn't: the
        // channel's name read after a failed thread read, an edited message.
        let mut reworded = first.clone();
        reworded.title = "OST Test 3 replied in General".into();
        reworded.preview = "first reply (edited)".into();
        assert_eq!(banner_key(&first), banner_key(&reworded));
    }

    fn msg(id: &str, activity: serde_json::Value, read: bool) -> serde_json::Value {
        serde_json::json!({
            "id": id,
            "properties": {
                "activity": activity.to_string(),
                "isread": read
            }
        })
    }

    #[test]
    fn urgent_nearby_policy_and_moved_items_read_as_teams() {
        let item =
            |a: serde_json::Value, me: Option<&str>| item_of(&msg("1", a, false), me).unwrap();
        let base = |kind: &str, sub: &str| {
            serde_json::json!({"activityType": kind, "activitySubtype": sub,
                "sourceUserId": "8:orgid:a", "sourceUserImDisplayName": "Ann",
                "sourceThreadType": "chat", "sourceThreadId": "19:c@unq.gbl.spaces",
                "sourceThreadTopic": "Design", "sourceMessageId": "5",
                "messagePreview": "secret words"})
        };
        assert_eq!(item(base("priority", ""), None).title, "Ann - URGENT!");
        assert_eq!(
            item(base("mentionInChat", "nearby"), None).title,
            "Ann mentioned Nearby"
        );
        let moved = item(base("threadActivity", "messageMoveCompleted"), None);
        assert_eq!(
            (moved.title.as_str(), moved.preview.as_str()),
            ("Ann moved messages from a chat to a channel", "")
        );
        // A tag mentioned in a thread.
        let mut tag = base("mention", "tag");
        tag["sourceThreadType"] = "space".into();
        tag["sourceReplyChainId"] = "4".into();
        let ctx = serde_json::json!({"chatModalityType": "Conversational", "tagname": "Leads"});
        tag["activityContext"] = ctx;
        let t = item(tag, None);
        assert!(t.title.ends_with(" in a thread"), "{}", t.title);
        // A policy notice is "Your message" only about a message of yours,
        // with Teams' preview in place of the message.
        let mine = item(base("dLP", "notifySender"), Some("8:orgid:A"));
        assert_eq!(
            (
                mine.kind.as_str(),
                mine.title.as_str(),
                mine.preview.as_str()
            ),
            (
                "dlp",
                "Your message has been blocked",
                "Message violates organization policy"
            )
        );
        assert_eq!(
            item(base("dLP", "warning"), Some("8:orgid:a")).title,
            "Your message has been flagged"
        );
        let mut system = base("dLP", "notifySender");
        system["sourceUserId"] = "28:app:x".into();
        assert_eq!(item(system, None).kind, "dlp");
        // Someone else's (or whose feed isn't known): not "Your message".
        let other = item(base("dLP", "notifySender"), Some("8:orgid:b"));
        assert_ne!(other.kind, "dlp");
        assert!(!other.title.contains("Your message"));
        assert_ne!(item(base("dLP", "notifySender"), None).kind, "dlp");
        // Made an owner in a private channel's thread: its words wait
        // for the thread to say it is one.
        let mut owner = base("teamMembershipChange", "promotedToTeamAdmin");
        owner["sourceThreadType"] = "space".into();
        let o = item(owner, None);
        assert_eq!(
            o.pending.as_ref().unwrap().promoted_private.as_deref(),
            Some("Ann made you an owner of a channel")
        );
        assert_eq!(o.title, "Ann made you an owner of Design");
    }

    #[test]
    fn group_mentions_owners_shared_channels_and_followed_posts_read_as_teams() {
        let item = |a: serde_json::Value| item_of(&msg("1", a, false), None).unwrap();
        let base = |kind: &str, sub: &str| {
            serde_json::json!({"activityType": kind, "activitySubtype": sub,
                "sourceUserId": "8:orgid:a", "sourceUserImDisplayName": "Ann",
                "sourceThreadType": "space", "sourceThreadId": "19:c@thread.tacv2",
                "sourceThreadTopic": "Design", "sourceMessageId": "5"})
        };
        // @team / @channel: named once the thread is read.
        let team = item(base("mention", "team"));
        assert_eq!(team.kind, "mention");
        assert_eq!(
            team.pending.as_ref().unwrap().group_mention,
            Some(("team", false))
        );
        assert_eq!(
            group_mention_title("Ann", "team", false, "Design", "Specs"),
            "Ann mentioned Design"
        );
        assert_eq!(
            group_mention_title("Ann", "channel", false, "Design", "Specs"),
            "Ann mentioned Specs"
        );
        assert_eq!(
            group_mention_title("Ann", "channel", true, "Design", "Specs"),
            "Ann mentioned Specs in a thread"
        );
        assert_eq!(
            group_mention_title("Ann", "channel", false, "Design", "General"),
            "Ann mentioned General"
        );
        assert_eq!(
            group_mention_title("Ann", "channel", true, "Design", "General"),
            "Ann mentioned General in a thread"
        );
        // A channel that can't be read: the names the item carried, never
        // a blank or "Unavailable conversation".
        assert_eq!(
            group_mention_title_or(
                "Ann",
                "channel",
                false,
                "Unavailable conversation",
                "",
                "Design"
            ),
            "Ann mentioned Design"
        );
        assert_eq!(
            group_mention_title_or("Ann", "team", false, "", "", "Design"),
            "Ann mentioned Design"
        );
        assert_eq!(
            group_mention_title("", "team", false, "Design", ""),
            "Someone mentioned Design"
        );
        // @Everyone in a chat.
        let mut everyone = base("mentionInChat", "everyone");
        everyone["sourceThreadType"] = "chat".into();
        assert_eq!(item(everyone).title, "Ann mentioned Everyone");
        // Made an owner; added to a shared channel (by someone, or not).
        let owner = item(base("teamMembershipChange", "promotedToTeamAdmin"));
        assert_eq!(
            (owner.kind.as_str(), owner.title.as_str()),
            ("addedToTeam", "Ann made you an owner of Design")
        );
        assert_eq!(
            item(base("teamMembershipChange", "addedToSharedChannel")).title,
            "Ann added you to a channel"
        );
        let mut by_app = base("teamMembershipChange", "addedToSharedChannel");
        by_app["sourceUserId"] = "28:bot".into();
        by_app["sourceUserImDisplayName"] = "".into();
        assert_eq!(item(by_app).title, "A channel owner added you to a channel");
        // (A named app other than Teams' two admin apps: by name.)
        let mut named = base("teamMembershipChange", "addedToSharedChannel");
        named["sourceUserId"] = "28:app:x_00000000-0000-0000-0000-000000000001".into();
        named["sourceUserImDisplayName"] = "Bot".into();
        assert_eq!(item(named).title, "Bot added you to a channel");
        let mut admin = base("teamMembershipChange", "addedToSharedChannel");
        admin["sourceUserId"] = "28:app:x_62b732f7-fc71-40bc-b27d-35efcb0509de".into();
        admin["sourceUserImDisplayName"] = "Bot".into();
        assert_eq!(item(admin).title, "A channel owner added you to a channel");
        // A followed channel's new post, and its replies.
        assert_eq!(
            item(base("follow", "channelNewMessage")).title,
            "Ann posted a new message"
        );
        assert_eq!(
            item(base("follow", "channelReplyMessage")).title,
            "Ann replied to message"
        );
    }

    #[test]
    fn items_carry_their_type_for_the_item_menu_and_removed_ones_are_gone() {
        let removed = {
            let mut m = msg(
                "2",
                serde_json::json!({"activityType":"reactionInChat","activitySubtype":"like",
                "sourceUserId":"8:orgid:a","sourceUserImDisplayName":"A","sourceThreadType":"chat"}),
                false,
            );
            m["properties"]["deletetime"] = serde_json::json!("1796789000000");
            m
        };
        let feed = serde_json::json!({ "messages": [
            msg("1", serde_json::json!({"activityType":"mention","activitySubtype":"channel",
                "sourceUserId":"8:orgid:a","sourceUserImDisplayName":"A","sourceThreadType":"space",
                "activityTimestamp":"2026-12-01T10:00:00Z"}), false),
            removed,
        ]});
        let items = parse_feed(&feed.to_string());
        assert_eq!(items.len(), 1);
        assert_eq!(
            (
                items[0].activity_type.as_str(),
                items[0].activity_subtype.as_str()
            ),
            ("mention", "channel")
        );
        assert_eq!(items[0].app_name, "");
    }

    #[test]
    fn the_feed_keeps_teams_30_days() {
        let item = |t: &str| ActivityItem {
            time: t.into(),
            ..Default::default()
        };
        let cutoff = retention_cutoff("2026-12-31T00:00:00.000Z");
        assert_eq!(cutoff, "2026-12-01T00:00:00Z");
        let (kept, older) = within_retention(
            vec![item("2026-12-30T00:00:00Z"), item("2026-12-01T00:00:00Z")],
            &cutoff,
        );
        assert_eq!((kept.len(), older), (2, false));
        let (kept, older) = within_retention(
            vec![item("2026-12-30T00:00:00Z"), item("2026-11-30T23:59:59Z")],
            &cutoff,
        );
        assert_eq!((kept.len(), older), (1, true));
        // (No time, or one that won't parse: kept.)
        let (kept, _) = within_retention(vec![item(""), item("soon")], &cutoff);
        assert_eq!(kept.len(), 2);
    }

    /// TASK-1128: a missed-meeting nudge in Teams' words (activity
    /// k90mmdqye), the meeting's name as its place; never its type name.
    #[test]
    fn a_missed_meeting_nudge_reads_as_teams() {
        let feed = serde_json::json!({ "messages": [
            msg("1", serde_json::json!({"activityType":"call","activitySubtype":"missedMeetingNudge",
                "activityTimestamp":"2026-12-25T00:10:00Z","sourceUserId":"8:orgid:a",
                "sourceUserImDisplayName":"Ann","sourceThreadType":"meeting",
                "sourceThreadTopic":"Plan review"}), false),
        ]});
        let items = parse_feed(&feed.to_string());
        assert_eq!(
            (items[0].title.as_str(), items[0].context.as_str()),
            ("Ann asked you to join a meeting", "Plan review")
        );
    }

    /// TASK-1128: an activity type OST has no words for reads as a
    /// neutral sentence with the person and the chat: never the type's
    /// internal name, never Teams' date markup.
    #[test]
    fn an_unknown_type_reads_neutrally() {
        let feed = serde_json::json!({ "messages": [
            msg("1", serde_json::json!({"activityType":"someNewType","activitySubtype":"someNewSubtype",
                "activityTimestamp":"2026-12-25T00:10:00Z","sourceUserId":"8:orgid:a",
                "sourceUserImDisplayName":"Ann","sourceThreadType":"meeting",
                "sourceThreadTopic":"Plan <DateTimeRange><StartDateTime>2026-12-25T03:12:52Z</StartDateTime><EndDateTime>2026-12-25T03:42:52Z</EndDateTime></DateTimeRange> review"}), false),
            // No person named: "Someone", as every "%1 …" wording here.
            msg("2", serde_json::json!({"activityType":"someNewType","activitySubtype":"someNewSubtype",
                "activityTimestamp":"2026-12-25T00:09:00Z","sourceThreadType":"meeting",
                "sourceThreadTopic":"Plan review"}), false),
        ]});
        let items = parse_feed(&feed.to_string());
        let nameless = items
            .iter()
            .find(|i| i.id == "2")
            .expect("the nameless item kept");
        assert_eq!(nameless.title, "Someone sent you an update");
        let it = items.iter().find(|i| i.id == "1").unwrap();
        assert_eq!(
            (it.title.as_str(), it.context.as_str()),
            ("Ann sent you an update", "Plan review")
        );
        for text in [&it.title, &it.context] {
            assert!(!text.contains("someNew"), "{text}");
            assert!(!text.contains('<'), "{text}");
        }
    }

    /// TASK-1128: the last net takes out only Teams' date markup, with what
    /// it holds; a name with other angle brackets stays as it is.
    #[test]
    fn only_teams_date_markup_is_taken_out() {
        assert_eq!(without_date_markup("Plan <v2>"), "Plan <v2>");
        assert_eq!(
            without_date_markup("Plan <v2> <Date>2026-12-25</Date>"),
            "Plan <v2>"
        );
        assert_eq!(
            without_date_markup(
                "<DateRange><StartDate>x</StartDate></DateRange>Week <DateTime>y</DateTime>off"
            ),
            "Week off"
        );
        // An open tag without its end stays (nothing to know where it ends).
        assert_eq!(without_date_markup("a <Date> b"), "a <Date> b");
        // Untouched text keeps its own spacing.
        assert_eq!(without_date_markup("a  b"), "a  b");
    }

    #[test]
    fn words_items_like_teams() {
        let feed = serde_json::json!({ "messages": [
            msg("1", serde_json::json!({"activityType":"call","activitySubtype":"missedCall",
                "activityTimestamp":"2026-11-05T04:42:03Z","sourceUserId":"8:orgid:a",
                "sourceUserImDisplayName":"Randy Northrup"}), true),
            msg("2", serde_json::json!({"activityType":"reactionInChat","activitySubtype":"like",
                "activityTimestamp":"2026-11-05T06:09:29Z","messagePreview":"OST test 5",
                "sourceThreadType":"chat","sourceThreadId":"19:x@unq.gbl.spaces",
                "sourceMessageId":"17","sourceUserId":"8:orgid:a",
                "sourceUserImDisplayName":"Randy Northrup"}), false),
            msg("3", serde_json::json!({"activityType":"teamMembershipChange","activitySubtype":"addedToTeam",
                "activityTimestamp":"2026-11-05T06:54:31Z","sourceThreadTopic":"Secure Coast",
                "sourceUserId":"28:app:x"}), false),
        ]});
        let items = parse_feed(&feed.to_string());
        let titles: Vec<_> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "A team owner added you to Secure Coast",
                "Randy Northrup reacted to your message",
                "Missed call from Randy Northrup",
            ]
        );
        assert!(items[0].unread && items[1].unread && !items[2].unread);
        assert_eq!(items[1].context, "In chat with you");
        assert_eq!(items[1].thread_id, "19:x@unq.gbl.spaces");
        assert_eq!(items[2].context, "OST call");
        assert!(parse_feed("not json").is_empty());
    }

    #[test]
    fn added_to_a_private_channel_reads_as_a_channel() {
        let feed = serde_json::json!({"messages": [
            msg("4", serde_json::json!({"activityType":"teamMembershipChange","activitySubtype":"addedToTeam",
                "activityTimestamp":"2026-12-09T20:40:00Z","sourceThreadTopic":"OST leave check private",
                "sourceThreadType":"topic","sourceThreadId":"19:p@thread.tacv2",
                "sourceUserId":"8:orgid:a","sourceUserImDisplayName":"OST Test 1"}), false),
            msg("5", serde_json::json!({"activityType":"teamMembershipChange","activitySubtype":"addedToTeam",
                "activityTimestamp":"2026-12-09T20:41:00Z","sourceThreadTopic":"OST Test Team",
                "sourceThreadType":"space","sourceThreadId":"19:t@thread.tacv2",
                "sourceUserId":"8:orgid:a","sourceUserImDisplayName":"OST Test 1"}), false),
        ]});
        let items = parse_feed(&feed.to_string());
        let mut titles: Vec<_> = items.iter().map(|i| i.title.as_str()).collect();
        titles.sort();
        assert_eq!(
            titles,
            [
                "OST Test 1 added you to OST Test Team",
                "OST Test 1 added you to a channel"
            ]
        );
    }

    #[test]
    fn personal_feed_names_its_thread_and_chats() {
        // teams.live.com's `streams/notifications` reply (2026-11-28).
        let reply = serde_json::json!({ "messages": [{
            "conversationid": "19:stream01_t3u@thread.v2",
            "id": "1795869616309",
            "properties": {
                "activity": {"activityType":"reactionInChat","activitySubtype":"like",
                    "activityTimestamp":"2026-11-28T12:40:15.294Z",
                    "sourceThreadId":"19:uni01_ru6@thread.v2","sourceMessageId":1795869453021_i64,
                    "sourceUserId":"8:live:.cid.ca2738c364862c6",
                    "sourceUserImDisplayName":"OST Personal 2",
                    "messagePreview":"OST TEST 294 read receipt check 1"},
                "isread": false
            }
        }]})
        .to_string();
        assert_eq!(
            stream_of(&reply).as_deref(),
            Some("19:stream01_t3u@thread.v2")
        );
        assert_eq!(stream_of(r#"{"messages":[]}"#), None);
        let mut items = parse_feed(&reply);
        name_personal_chats(&mut items);
        assert_eq!(items[0].title, "OST Personal 2 reacted to your message");
        assert_eq!(items[0].context, "Chat with OST");
        assert_eq!(items[0].thread_id, "19:uni01_ru6@thread.v2");
        assert!(items[0].unread);
        note_personal_stream("19:stream01_t3u@thread.v2");
        assert!(is_feed_conversation("19:stream01_t3u@thread.v2"));
        assert!(is_feed_conversation("48:notifications"));
        assert!(!is_feed_conversation("19:uni01_ru6@thread.v2"));
    }

    #[test]
    fn due_reminders_read_reminder_due() {
        let feed = serde_json::json!({ "messages": [
            msg("9", serde_json::json!({"activityType":"dueReminderInChat","sourceThreadType":"chat",
                "sourceUserImDisplayName":"OST Test 3","messagePreview":"Also, lunch is at 12:30"}), false)
        ]});
        let items = parse_feed(&feed.to_string());
        assert_eq!(items[0].kind, "reminder");
        assert_eq!(items[0].title, "Reminder due");
        assert_eq!(items[0].preview, "Also, lunch is at 12:30");
        assert_eq!(items[0].context, "In chat with you");
    }

    #[test]
    fn tag_mentions_name_the_tag() {
        let feed = serde_json::json!({ "messages": [
            msg("4", serde_json::json!({"activityType":"mention","activitySubtype":"tag",
                "activityTimestamp":"2026-11-09T13:03:45Z","sourceThreadTopic":"General",
                "sourceThreadType":"topic","sourceUserId":"8:orgid:a",
                "sourceUserImDisplayName":"Randy Northrup",
                "activityContext":{"tagname":"OST test tag"}}), false),
        ]});
        let items = parse_feed(&feed.to_string());
        assert_eq!(items[0].kind, "tagMention");
        assert_eq!(items[0].title, "Randy Northrup mentioned OST test tag");
    }

    /// Apps' activities as Teams words them (ost-test1's feed, 2026-11-22,
    /// and the apps' manifests).
    #[test]
    fn app_activities_use_their_templates() {
        let qna = serde_json::json!({"activities": {"activityItems": [
            {"type": "teamsQnAEnabledForMeeting", "templateText": "Q&A is enabled for this event. Ask your questions!"},
            {"type": "newTeamsQnAQuestionPosted", "templateText": "{actor} {actors_count}asked a question"}]}});
        assert_eq!(
            graph_text(
                &qna,
                "teamsQnAEnabledForMeeting",
                &serde_json::json!({}),
                "Q&A"
            )
            .as_deref(),
            Some("Q&A is enabled for this event. Ask your questions!")
        );
        // A parameter the template needs and the activity lacks: not shown.
        assert_eq!(
            graph_text(
                &qna,
                "newTeamsQnAQuestionPosted",
                &serde_json::json!({}),
                "A"
            ),
            None
        );
        assert_eq!(
            graph_text(
                &qna,
                "newTeamsQnAQuestionPosted",
                &serde_json::json!({"actors_count": ""}),
                "Ann"
            )
            .as_deref(),
            Some("Ann asked a question")
        );
        assert_eq!(
            graph_text(&qna, "unknown", &serde_json::json!({}), "A"),
            None
        );
        // The type matches whatever its case (Audio Recap's "RecapPodcastReady").
        let recap = serde_json::json!({"activities": {"activityItems": [{"type": "RecapPodcastReady", "templateText": "{title}"}]}});
        assert_eq!(
            graph_text(
                &recap,
                "recapPodcastReady",
                &serde_json::json!({"title": "Audio recap ready: X"}),
                "Audio Recap"
            )
            .as_deref(),
            Some("Audio recap ready: X")
        );
        let cal = serde_json::json!({"activities": {"activityItems": [{"type": "privateMeetingUpdated", "templateText": "{actor} updated"}]}});
        assert_eq!(
            graph_text(
                &cal,
                "privateMeetingUpdated",
                &serde_json::json!({}),
                "OST Test 1"
            )
            .as_deref(),
            Some("OST Test 1 updated")
        );
        assert_eq!(
            template_names("Recap ready: {subject} {x y} {a_b}"),
            ["subject", "a_b"]
        );

        let feed = serde_json::json!({ "messages": [
            msg("5", serde_json::json!({"activityType":"msGraph","activitySubtype":"recapIsReadyV2",
                "activityTimestamp":"2026-11-21T04:48:55Z","sourceUserId":"28:x","sourceUserImDisplayName":"Meeting Recaps",
                "customTapAction":"https://teams.microsoft.com/l/entity/x","messagePreview":"Review AI notes and tasks",
                "activityContext":{"teamsAppId":"981bbfd0-5eb8-4393-8158-bfff69d2d6b5","templateParameters":"{\"subject\":\"OST TEST 73 agenda\"}",
                    "location":"{\"Custom\":\"<DateTimeRange><StartDateTime>2026-11-21T01:00:00Z</StartDateTime><EndDateTime>2026-11-21T01:30:00Z</EndDateTime></DateTimeRange>\"}",
                    "attributedToActor":"{\"Id\":\"8:orgid:a\",\"DisplayName\":\"Ann\"}"}}), false),
            // No valid link: Teams doesn't show it.
            msg("6", serde_json::json!({"activityType":"msGraph","activitySubtype":"x","activityContext":{"teamsAppId":"y"}}), false),
        ]});
        let items = parse_feed(&feed.to_string());
        assert_eq!(items.len(), 1);
        assert_eq!(
            (
                items[0].kind.as_str(),
                items[0].app_id.as_str(),
                items[0].actor_name.as_str()
            ),
            ("app", "981bbfd0-5eb8-4393-8158-bfff69d2d6b5", "Ann")
        );
        // (Kept on the item too, whole.)
        assert_eq!(items[0].template_params["subject"], "OST TEST 73 agenda");
        assert_eq!(
            items[0].activity_context["teamsAppId"],
            "981bbfd0-5eb8-4393-8158-bfff69d2d6b5"
        );
        assert!(
            items[0].location["Custom"]
                .as_str()
                .unwrap()
                .contains("<StartDateTime>2026-11-21T01:00:00Z</StartDateTime>")
        );
        let p = items[0].pending.as_ref().unwrap();
        assert_eq!(p.params["subject"], "OST TEST 73 agenda");
        assert!(
            p.location["Custom"]
                .as_str()
                .unwrap()
                .starts_with("<DateTimeRange>")
        );
    }

    /// A bot's mention in a threads-layout channel (ost-test1's Channel
    /// Agent): its app's name, "in a thread", the channel to read.
    #[test]
    fn replies_worded_as_teams() {
        // ost-test1's feed (2026-11-29): a reply in a post channel whose
        // message is gone, a reply in a threads channel, a threaded chat's.
        let feed = serde_json::json!({ "messages": [
            msg("1", serde_json::json!({"activityType":"reply","activityTimestamp":"2026-11-28T02:02:45Z",
                "sourceUserId":"8:orgid:c","sourceUserImDisplayName":"OST Test 3","sourceThreadType":"space",
                "sourceThreadId":"19:G@thread.tacv2","sourceMessageId":1795831348390u64,"sourceReplyChainId":1795643454739u64,
                "messagePreview":"","messagePreviewTemplateOption":"deleted",
                "activityContext":{"chatModalityType":"PostReply"}}), false),
            msg("2", serde_json::json!({"activityType":"replyToReply","activityTimestamp":"2026-11-27T05:39:46Z",
                "sourceUserId":"8:orgid:a","sourceUserImDisplayName":"OST Test 1","sourceThreadType":"topic",
                "sourceThreadId":"19:T@thread.tacv2","sourceMessageId":1795757986832u64,"sourceReplyChainId":1795757942761u64,
                "messagePreview":"Looks good. Two small fixes in the shortcuts paragraph.","messagePreviewTemplateOption":"hasText",
                "activityContext":"{\"chatModalityType\":\"Conversational\"}"}), true),
            msg("3", serde_json::json!({"activityType":"replyInChat","activityTimestamp":"2026-11-26T05:39:46Z",
                "sourceUserId":"8:orgid:b","sourceUserImDisplayName":"OST Test 2","sourceThreadType":"chat",
                "sourceThreadId":"19:c@unq.gbl.spaces","sourceMessageId":3u64,"sourceReplyChainId":2u64,
                "messagePreview":"Sure"}), true),
        ]});
        let items = parse_feed(&feed.to_string());
        let titles: Vec<_> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "OST Test 3 replied to message",
                "OST Test 1 replied to message in a thread",
                "OST Test 2 replied to message in a thread",
            ]
        );
        assert!(items.iter().all(|i| i.kind == "reply"));
        assert_eq!(items[0].preview, "This message has been deleted.");
        assert!(items[0].deleted && !items[1].deleted && !items[2].deleted);
        assert_eq!(
            items[1].preview,
            "Looks good. Two small fixes in the shortcuts paragraph."
        );
        assert_eq!(items[2].context, "In chat with you");
    }

    /// A channel's item names the post Teams opens beside the feed (its
    /// reply chain; a post's own mention or reaction is the post), and
    /// whether the channel is in the threads layout; a chat's names none.
    #[test]
    fn channel_items_name_their_post() {
        let feed = serde_json::json!({ "messages": [
            msg("1", serde_json::json!({"activityType":"reply","activityTimestamp":"2026-11-28T02:02:45Z",
                "sourceUserImDisplayName":"OST Test 3","sourceThreadType":"space",
                "sourceThreadId":"19:G@thread.tacv2","sourceMessageId":1795831348390u64,"sourceReplyChainId":1795643454739u64,
                "activityContext":{"chatModalityType":"PostReply"}}), false),
            msg("2", serde_json::json!({"activityType":"mention","activitySubtype":"person","activityTimestamp":"2026-11-27T02:02:45Z",
                "sourceUserImDisplayName":"OST Test 2","sourceThreadType":"topic",
                "sourceThreadId":"19:C@thread.tacv2","sourceMessageId":"1795700000000"}), false),
            msg("3", serde_json::json!({"activityType":"reaction","activitySubtype":"like","activityTimestamp":"2026-11-26T02:02:45Z",
                "sourceUserImDisplayName":"OST Test 2","sourceThreadType":"topic",
                "sourceThreadId":"19:T@thread.tacv2","sourceMessageId":"1795757986832","sourceReplyChainId":"1795757942761",
                "activityContext":"{\"chatModalityType\":\"Conversational\"}"}), true),
            msg("4", serde_json::json!({"activityType":"replyInChat","activityTimestamp":"2026-11-25T02:02:45Z",
                "sourceUserImDisplayName":"OST Test 2","sourceThreadType":"chat",
                "sourceThreadId":"19:c@unq.gbl.spaces","sourceMessageId":3u64,"sourceReplyChainId":2u64}), true),
        ]});
        let items = parse_feed(&feed.to_string());
        let posts: Vec<_> = items
            .iter()
            .map(|i| (i.reply_chain.as_str(), i.message_id.as_str(), i.threaded))
            .collect();
        assert_eq!(
            posts,
            [
                ("1795643454739", "1795831348390", false),
                ("1795700000000", "1795700000000", false),
                ("1795757942761", "1795757986832", true),
                ("", "3", false),
            ]
        );
    }

    #[test]
    fn thread_mentions_and_channel_places() {
        let feed = serde_json::json!({ "messages": [
            msg("7", serde_json::json!({"activityType":"mention","activitySubtype":"person",
                "activityTimestamp":"2026-11-22T21:28:59Z","sourceUserId":"28:3cf9","sourceUserImDisplayName":"Project-Agent-Prod",
                "sourceAppDisplayName":"OST TEST channel Agent","sourceAppId":"3372a6f1","sourceMessageId":1795382871609u64,
                "sourceReplyChainId":1795382685197u64,"sourceThreadId":"19:M@thread.tacv2","sourceThreadType":"space",
                "sourceThreadTopic":"OST TEST 206 agent I","activityContext":{"chatModalityType":"Conversational"}}), true),
        ]});
        let items = parse_feed(&feed.to_string());
        assert_eq!(
            items[0].title,
            "OST TEST channel Agent mentioned you in a thread"
        );
        assert_eq!(items[0].message_id, "1795382871609");
        let p = items[0].pending.as_ref().unwrap();
        assert_eq!(
            (p.channel_thread.as_deref(), p.source_app.as_str()),
            (Some("19:M@thread.tacv2"), "3372a6f1")
        );

        // A team's first channel is named by topicThreadTopic.
        let f = ThreadFacts::from_props(
            &serde_json::json!({"threadType":"space","spaceThreadTopic":"OST TEST 0195 teams team","topicThreadTopic":"OST TEST channel"}),
        );
        assert_eq!(
            channel_place(Some(&f), ""),
            (
                "OST TEST 0195 teams team".to_string(),
                "OST TEST channel".to_string()
            )
        );
        let g = ThreadFacts::from_props(
            &serde_json::json!({"threadType":"space","spaceThreadTopic":"T"}),
        );
        assert_eq!(channel_place(Some(&g), "").1, "General");
        assert_eq!(channel_place(None, "T").0, "Unavailable conversation");
        // Meeting chats by their topic; an event's or meeting's backroom
        // chat with Teams' prefix.
        let m = ThreadFacts::from_props(
            &serde_json::json!({"threadType":"meeting","topic":"OST TEST 212 recap long"}),
        );
        assert_eq!(chat_place(&m), "OST TEST 212 recap long");
        // A private channel's thread: by its group and sub-type, or (no
        // group) Private in its space types; a team's isn't one.
        let pc = |v: serde_json::Value| ThreadFacts::from_props(&v).private_channel;
        assert!(pc(
            serde_json::json!({"threadType":"space","substrateGroupId":"g","threadSubType":"privatechannel"})
        ));
        assert!(!pc(
            serde_json::json!({"threadType":"space","substrateGroupId":"g","threadSubType":"SharedChannel"})
        ));
        assert!(pc(
            serde_json::json!({"threadType":"space","spaceTypes":"1"})
        ));
        assert!(pc(serde_json::json!({"threadType":"space","spaceTypes":3})));
        assert!(!pc(
            serde_json::json!({"threadType":"space","spaceTypes":"0"})
        ));
        assert!(!pc(
            serde_json::json!({"threadType":"topic","spaceTypes":"1"})
        ));
        let ev = ThreadFacts {
            topic: "OST TEST 217 town hall".into(),
            backroom: "event".into(),
            ..Default::default()
        };
        assert_eq!(chat_place(&ev), "Event Group Chat: OST TEST 217 town hall");
        let pl = ThreadFacts {
            topic: "X".into(),
            backroom: "meeting".into(),
            ..Default::default()
        };
        assert_eq!(chat_place(&pl), "Planning Group: X");
    }
}

#[cfg(test)]
#[path = "activity_net_tests.rs"]
mod net_tests;

#[cfg(test)]
#[path = "activity_kinds_tests.rs"]
mod kinds_tests;
